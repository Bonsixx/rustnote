use crate::model::*;
use crate::pdf_bg;
use std::collections::HashMap;
use std::path::Path;
use tiny_skia::{
    BlendMode, Color as SkColor, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint,
    Stroke as SkStroke, StrokeDash, Transform,
};

const MAX_TEX_DIM: u32 = 4096;

/// Hue-preserving smart luminance inversion for Night PDF display mode.
/// Maps white PDF paper to comfortable dark slate (~#12141c) while keeping
/// colored annotations, plots, and highlights recognizable.
pub fn smart_invert_pdf_rgba(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let r = px[0] as i32;
        let g = px[1] as i32;
        let b = px[2] as i32;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let l = (max_c + min_c) / 2;
        let inv_l = 255 - l;
        let delta = inv_l - l;
        let nr = (r + delta).clamp(0, 255);
        let ng = (g + delta).clamp(0, 255);
        let nb = (b + delta).clamp(0, 255);
        // Compress [0..255] -> [18..236] for softer dark-room contrast
        px[0] = (18 + (nr * 218) / 255) as u8;
        px[1] = (20 + (ng * 216) / 255) as u8;
        px[2] = (28 + (nb * 208) / 255) as u8;
    }
}

/// Render a page (background + visible layers' strokes & images) to a `tiny_skia::Pixmap`.
/// Text elements are rendered crisply in `canvas.rs` using egui's vector text painter so they stay sharp at any zoom.
pub fn render_page_pixmap(page: &Page, scale: f32, pdf_path: Option<&Path>) -> Option<Pixmap> {
    render_page_pixmap_opts(page, scale, pdf_path, false)
}

pub fn render_page_pixmap_opts(
    page: &Page,
    scale: f32,
    pdf_path: Option<&Path>,
    night_pdf: bool,
) -> Option<Pixmap> {
    let raw_w = (page.width as f32 * scale).ceil().max(1.0);
    let raw_h = (page.height as f32 * scale).ceil().max(1.0);
    let clamp = (MAX_TEX_DIM as f32 / raw_w.max(raw_h)).min(1.0);
    let eff_scale = scale * clamp;
    let pw = (page.width as f32 * eff_scale).ceil().max(1.0) as u32;
    let ph = (page.height as f32 * eff_scale).ceil().max(1.0) as u32;

    let mut pixmap = Pixmap::new(pw, ph)?;
    let tf = Transform::from_scale(eff_scale, eff_scale);

    // 1. Background
    let is_light_bg = draw_background(&mut pixmap, page, tf, pdf_path, night_pdf);

    // 2. Visible layers
    for layer in &page.layers {
        if !layer.visible {
            continue;
        }
        for elem in &layer.elements {
            match elem {
                Element::Stroke(s) => draw_stroke(&mut pixmap, s, tf, is_light_bg),
                Element::Image(img) => draw_image(&mut pixmap, img, tf),
                Element::Text(_) | Element::Raw(_) => {}
            }
        }
    }

    Some(pixmap)
}

pub fn pixmap_to_color_image(pixmap: &Pixmap) -> egui::ColorImage {
    let w = pixmap.width() as usize;
    let h = pixmap.height() as usize;
    let data = pixmap.data();
    // tiny-skia stores premultiplied RGBA; convert to straight RGBA for egui::ColorImage
    let mut pixels = Vec::with_capacity(w * h);
    for chunk in data.chunks_exact(4) {
        let a = chunk[3];
        if a == 0 {
            pixels.push(egui::Color32::TRANSPARENT);
        } else if a == 255 {
            pixels.push(egui::Color32::from_rgb(chunk[0], chunk[1], chunk[2]));
        } else {
            let r = ((chunk[0] as u16 * 255) / a as u16).min(255) as u8;
            let g = ((chunk[1] as u16 * 255) / a as u16).min(255) as u8;
            let b = ((chunk[2] as u16 * 255) / a as u16).min(255) as u8;
            pixels.push(egui::Color32::from_rgba_unmultiplied(r, g, b, a));
        }
    }
    egui::ColorImage::new([w, h], pixels)
}

fn draw_background(
    pixmap: &mut Pixmap,
    page: &Page,
    tf: Transform,
    pdf_path: Option<&Path>,
    night_pdf: bool,
) -> bool {
    match &page.background {
        Background::Solid {
            color,
            style,
            config,
        } => {
            pixmap.fill(color.with_alpha(255).to_skia());
            let is_light = color.is_light();
            let cfg = parse_bg_config(config);
            let fg_override = cfg.get("f1").map(|s| parse_config_color(s));
            let fg2_override = cfg.get("f2").map(|s| parse_config_color(s));
            let raster_override = cfg.get("r1").and_then(|s| s.parse::<f64>().ok());
            let margin_override = cfg.get("m1").and_then(|s| s.parse::<f64>().ok());
            let line_width_override = cfg.get("lw").and_then(|s| s.parse::<f64>().ok());
            let bold_interval = cfg
                .get("b1")
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or(0);
            let bold_width = cfg
                .get("bw1")
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(1.5);
            let round_margin = cfg
                .get("rm")
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or(0)
                != 0;

            match style {
                SolidStyle::Plain => {}
                SolidStyle::Ruled => {
                    let fg = fg_override.unwrap_or(if is_light {
                        bg_colors::DODGERBLUE
                    } else {
                        bg_colors::DARKSLATEGRAY
                    });
                    let spacing = raster_override.unwrap_or(24.0).max(2.0);
                    let lw = line_width_override.unwrap_or(0.5);
                    draw_ruled(pixmap, page.width, page.height, spacing, lw, fg, tf);
                }
                SolidStyle::Lined => {
                    let fg = fg_override.unwrap_or(if is_light {
                        bg_colors::DODGERBLUE
                    } else {
                        bg_colors::DARKSLATEGRAY
                    });
                    let fg2 = fg2_override.unwrap_or(if is_light {
                        bg_colors::DEEPPINK
                    } else {
                        bg_colors::MIDNIGHTBLUE
                    });
                    let spacing = raster_override.unwrap_or(24.0).max(2.0);
                    let lw = line_width_override.unwrap_or(0.5);
                    let mut margin = margin_override.unwrap_or(72.0);
                    if margin < 0.0 {
                        margin += page.width;
                    }
                    draw_ruled(pixmap, page.width, page.height, spacing, lw, fg, tf);
                    draw_line_single(pixmap, margin, 0.0, margin, page.height, lw, fg2, LineCap::Butt, tf);
                }
                SolidStyle::Graph => {
                    let fg = fg_override.unwrap_or(if is_light {
                        bg_colors::SILVER
                    } else {
                        bg_colors::DARKSLATEGRAY
                    });
                    let sq = raster_override.unwrap_or(14.17).max(2.0);
                    let margin = margin_override.unwrap_or(0.0).max(0.0);
                    let lw = line_width_override.unwrap_or(0.5);
                    draw_graph(
                        pixmap,
                        page.width,
                        page.height,
                        sq,
                        margin,
                        lw,
                        bold_interval,
                        bold_width,
                        round_margin,
                        fg,
                        tf,
                    );
                }
                SolidStyle::Dotted => {
                    let fg = fg_override.unwrap_or(if is_light {
                        bg_colors::SILVER
                    } else {
                        bg_colors::DARKSLATEGRAY
                    });
                    let sq = raster_override.unwrap_or(14.17).max(2.0);
                    let lw = line_width_override.unwrap_or(1.5);
                    draw_dotted(pixmap, page.width, page.height, sq, lw, fg, tf);
                }
                SolidStyle::IsoGraph => {
                    let fg = fg_override.unwrap_or(if is_light {
                        bg_colors::SILVER
                    } else {
                        bg_colors::DARKSLATEGRAY
                    });
                    let tri = raster_override.unwrap_or(14.17).max(3.0);
                    let lw = line_width_override.unwrap_or(1.0);
                    draw_isograph(pixmap, page.width, page.height, tri, lw, fg, tf);
                }
                SolidStyle::IsoDotted => {
                    let fg = fg_override.unwrap_or(if is_light {
                        bg_colors::SILVER
                    } else {
                        bg_colors::DARKSLATEGRAY
                    });
                    let tri = raster_override.unwrap_or(14.17).max(3.0);
                    let lw = line_width_override.unwrap_or(1.5);
                    draw_isodotted(pixmap, page.width, page.height, tri, lw, fg, tf);
                }
                SolidStyle::Staves => {
                    let fg = fg_override.unwrap_or(if is_light {
                        bg_colors::BLACK
                    } else {
                        bg_colors::WHITE
                    });
                    let lw = line_width_override.unwrap_or(0.5);
                    draw_staves(pixmap, page.width, page.height, lw, fg, tf);
                }
                SolidStyle::Cornell => {
                    let fg = fg_override.unwrap_or(if is_light {
                        bg_colors::DODGERBLUE
                    } else {
                        bg_colors::DARKSLATEGRAY
                    });
                    let accent = fg2_override.unwrap_or(if is_light {
                        bg_colors::DEEPPINK
                    } else {
                        bg_colors::MIDNIGHTBLUE
                    });
                    draw_cornell(pixmap, page.width, page.height, fg, accent, tf);
                }
                SolidStyle::HexGrid => {
                    let fg = fg_override.unwrap_or(if is_light {
                        bg_colors::SILVER
                    } else {
                        bg_colors::DARKSLATEGRAY
                    });
                    let rad = raster_override.unwrap_or(16.0).max(6.0);
                    draw_hex_grid(pixmap, page.width, page.height, rad, fg, tf);
                }
                SolidStyle::Millimeter => {
                    let fg = fg_override.unwrap_or(if is_light {
                        Color::rgb(220, 120, 80)
                    } else {
                        bg_colors::DARKSLATEGRAY
                    });
                    draw_millimeter(pixmap, page.width, page.height, fg, tf);
                }
            }
            is_light
        }
        Background::Pdf { page_no, .. } => {
            if let Some(p) = pdf_path {
                let pw = pixmap.width();
                let ph = pixmap.height();
                if let Ok(mut rgba) =
                    pdf_bg::render_pdf_page_rgba(p, page_no.saturating_sub(1), pw, ph)
                {
                    if night_pdf {
                        smart_invert_pdf_rgba(&mut rgba);
                    }
                    let dst = pixmap.data_mut();
                    if dst.len() == rgba.len() {
                        dst.copy_from_slice(&rgba);
                        return !night_pdf;
                    }
                }
            }
            pixmap.fill(SkColor::from_rgba8(248, 248, 250, 255));
            let border = Color::rgb(180, 185, 195);
            let mut pb = PathBuilder::new();
            pb.move_to(12.0, 12.0);
            pb.line_to(page.width as f32 - 12.0, 12.0);
            pb.line_to(page.width as f32 - 12.0, page.height as f32 - 12.0);
            pb.line_to(12.0, page.height as f32 - 12.0);
            pb.close();
            if let Some(path) = pb.finish() {
                let mut paint = Paint::default();
                paint.set_color(border.to_skia());
                paint.anti_alias = true;
                let stroke = SkStroke {
                    width: 1.0,
                    dash: StrokeDash::new(vec![6.0, 4.0], 0.0),
                    ..Default::default()
                };
                pixmap.stroke_path(&path, &paint, &stroke, tf, None);
            }
            true
        }
        Background::Image { .. } => {
            pixmap.fill(SkColor::from_rgba8(248, 248, 250, 255));
            // Subtle dashed frame indicating M2 PDF/Image background placeholder
            let border = Color::rgb(180, 185, 195);
            let mut pb = PathBuilder::new();
            pb.move_to(12.0, 12.0);
            pb.line_to(page.width as f32 - 12.0, 12.0);
            pb.line_to(page.width as f32 - 12.0, page.height as f32 - 12.0);
            pb.line_to(12.0, page.height as f32 - 12.0);
            pb.close();
            if let Some(path) = pb.finish() {
                let mut paint = Paint::default();
                paint.set_color(border.to_skia());
                paint.anti_alias = true;
                let stroke = SkStroke {
                    width: 1.0,
                    dash: StrokeDash::new(vec![6.0, 4.0], 0.0),
                    ..Default::default()
                };
                pixmap.stroke_path(&path, &paint, &stroke, tf, None);
            }
            true
        }
    }
}

fn parse_config_color(s: &str) -> Color {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            return Color::rgb(
                ((v >> 16) & 0xff) as u8,
                ((v >> 8) & 0xff) as u8,
                (v & 0xff) as u8,
            );
        }
    }
    Color::parse_xopp(s)
}

fn index_bounds(min: f64, max: f64, step: f64, clearance: f64, page_dim: f64) -> (i32, i32) {
    let mut lo = (min / step).ceil() as i32;
    let mut hi = (max / step).floor() as i32;
    while (lo as f64) * step < clearance {
        lo += 1;
    }
    while (hi as f64) * step > page_dim - clearance {
        hi -= 1;
    }
    (lo, hi)
}

fn draw_line_single(
    pixmap: &mut Pixmap,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    lw: f64,
    color: Color,
    cap: LineCap,
    tf: Transform,
) {
    let mut pb = PathBuilder::new();
    pb.move_to(x0 as f32, y0 as f32);
    pb.line_to(x1 as f32, y1 as f32);
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        let stroke = SkStroke {
            width: lw as f32,
            line_cap: cap,
            ..Default::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, tf, None);
    }
}

fn draw_ruled(
    pixmap: &mut Pixmap,
    w: f64,
    h: f64,
    spacing: f64,
    lw: f64,
    color: Color,
    tf: Transform,
) {
    const HEADER: f64 = 80.0;
    const FOOTER: f64 = 60.0;
    let max_y = h - HEADER - FOOTER;
    let mut pb = PathBuilder::new();
    let mut i = 0;
    loop {
        let dy = i as f64 * spacing;
        if dy > max_y {
            break;
        }
        let y = (HEADER + dy) as f32;
        pb.move_to(0.0, y);
        pb.line_to(w as f32, y);
        i += 1;
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        let stroke = SkStroke {
            width: lw as f32,
            line_cap: LineCap::Butt,
            ..Default::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, tf, None);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_graph(
    pixmap: &mut Pixmap,
    w: f64,
    h: f64,
    sq: f64,
    margin: f64,
    lw: f64,
    bold_interval: i32,
    bold_width: f64,
    round_margin: bool,
    color: Color,
    tf: Transform,
) {
    let mut min_x = if margin > 0.0 { margin } else { 0.0 };
    let mut max_x = if margin > 0.0 { w - margin } else { w };
    let mut min_y = if margin > 0.0 { margin } else { 0.0 };
    let mut max_y = if margin > 0.0 { h - margin } else { h };

    let half_lw = 0.5 * if bold_interval > 0 { bold_width } else { lw };
    let clearance = margin.max(half_lw);
    let (ix0, ix1) = index_bounds(min_x - half_lw, max_x + half_lw, sq, clearance, w);
    let (iy0, iy1) = index_bounds(min_y - half_lw, max_y + half_lw, sq, clearance, h);

    if round_margin && margin > 0.0 {
        min_x = min_x.max(sq * ix0 as f64);
        max_x = max_x.min(sq * ix1 as f64);
        min_y = min_y.max(sq * iy0 as f64);
        max_y = max_y.min(sq * iy1 as f64);
    }

    let mut pb_thin = PathBuilder::new();
    let mut pb_bold = PathBuilder::new();
    for i in ix0..=ix1 {
        let x = (i as f64 * sq) as f32;
        if bold_interval > 0 && i % bold_interval == 0 {
            pb_bold.move_to(x, min_y as f32);
            pb_bold.line_to(x, max_y as f32);
        } else {
            pb_thin.move_to(x, min_y as f32);
            pb_thin.line_to(x, max_y as f32);
        }
    }
    for i in iy0..=iy1 {
        let y = (i as f64 * sq) as f32;
        if bold_interval > 0 && i % bold_interval == 0 {
            pb_bold.move_to(min_x as f32, y);
            pb_bold.line_to(max_x as f32, y);
        } else {
            pb_thin.move_to(min_x as f32, y);
            pb_thin.line_to(max_x as f32, y);
        }
    }

    let mut paint = Paint::default();
    paint.set_color(color.to_skia());
    paint.anti_alias = true;

    if let Some(path) = pb_thin.finish() {
        let stroke = SkStroke {
            width: lw as f32,
            line_cap: LineCap::Square,
            ..Default::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, tf, None);
    }
    if let Some(path) = pb_bold.finish() {
        let stroke = SkStroke {
            width: bold_width as f32,
            line_cap: LineCap::Square,
            ..Default::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, tf, None);
    }
}

fn draw_dotted(
    pixmap: &mut Pixmap,
    w: f64,
    h: f64,
    sq: f64,
    lw: f64,
    color: Color,
    tf: Transform,
) {
    let r = (lw * 0.5) as f32;
    let clearance = 0.5 * lw;
    let (ix0, ix1) = index_bounds(0.0, w, sq, clearance, w);
    let (iy0, iy1) = index_bounds(0.0, h, sq, clearance, h);
    let mut pb = PathBuilder::new();
    for i in ix0..=ix1 {
        let x = (i as f64 * sq) as f32;
        for j in iy0..=iy1 {
            let y = (j as f64 * sq) as f32;
            pb.push_circle(x, y, r);
        }
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tf, None);
    }
}

fn iso_grid_params(w: f64, h: f64, tri: f64) -> (i32, i32, f64, f64, f64, f64) {
    let xstep = (3.0_f64.sqrt() / 2.0) * tri;
    let ystep = tri / 2.0;
    let margin = tri;
    let cols = ((w - 2.0 * margin) / xstep).floor().max(0.0) as i32;
    let rows = ((h - 2.0 * margin) / ystep).floor().max(0.0) as i32;
    let x_off = (w - cols as f64 * xstep) / 2.0;
    let y_off = (h - rows as f64 * ystep) / 2.0;
    (cols, rows, xstep, ystep, x_off, y_off)
}

fn draw_isograph(
    pixmap: &mut Pixmap,
    w: f64,
    h: f64,
    tri: f64,
    lw: f64,
    color: Color,
    tf: Transform,
) {
    let (cols, rows, xstep, ystep, x_off, y_off) = iso_grid_params(w, h, tri);
    if cols <= 0 || rows <= 0 {
        return;
    }
    let cw = cols as f64 * xstep;
    let ch = rows as f64 * ystep;
    let mut pb = PathBuilder::new();
    let mut line = |x1: f64, y1: f64, x2: f64, y2: f64| {
        pb.move_to((x_off + x1) as f32, (y_off + y1) as f32);
        pb.line_to((x_off + x2) as f32, (y_off + y2) as f32);
    };

    line(0.0, 0.0, cw, 0.0);
    line(0.0, ch, cw, ch);
    for col in 0..=cols {
        let x = col as f64 * xstep;
        line(x, 0.0, x, ch);
    }

    let hdiags = cols / 2;
    let vdiags = rows / 2;
    let diags = hdiags + vdiags;
    let hcorr = cols - 2 * hdiags;
    let vcorr = rows - 2 * vdiags;

    for d in 0..(diags + hcorr * vcorr) {
        let (mut x1, mut y1) = (cw, 0.0);
        if d < hdiags {
            x1 = xstep + d as f64 * 2.0 * xstep;
        } else {
            y1 = ystep + (d - hdiags) as f64 * 2.0 * ystep - hcorr as f64 * ystep;
        }
        let (mut x2, mut y2) = (0.0, ch);
        if d < vdiags {
            y2 = ystep + d as f64 * 2.0 * ystep;
        } else {
            x2 = xstep + (d - vdiags) as f64 * 2.0 * xstep - vcorr as f64 * xstep;
        }
        line(x1, y1, x2, y2);
    }

    for d in 0..diags {
        let (mut x1, mut y1) = (0.0, 0.0);
        if d < hdiags {
            x1 = cw - (xstep + d as f64 * 2.0 * xstep) - hcorr as f64 * xstep;
        } else {
            y1 = ystep + (d - hdiags) as f64 * 2.0 * ystep;
        }
        let (mut x2, mut y2) = (cw, ch);
        if d < vdiags {
            y2 = ystep + d as f64 * 2.0 * ystep + hcorr as f64 * ystep;
        } else {
            x2 = cw - (xstep + (d - vdiags) as f64 * 2.0 * xstep) + (vcorr - hcorr) as f64 * xstep;
        }
        line(x1, y1, x2, y2);
    }

    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        let stroke = SkStroke {
            width: lw as f32,
            line_cap: LineCap::Round,
            ..Default::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, tf, None);
    }
}

fn draw_isodotted(
    pixmap: &mut Pixmap,
    w: f64,
    h: f64,
    tri: f64,
    lw: f64,
    color: Color,
    tf: Transform,
) {
    let (cols, rows, xstep, ystep, x_off, y_off) = iso_grid_params(w, h, tri);
    if cols <= 0 || rows <= 0 {
        return;
    }
    let r = (lw * 0.5) as f32;
    let mut pb = PathBuilder::new();
    for col in 0..=cols {
        let x = x_off + col as f64 * xstep;
        let even = col % 2 == 0;
        let y0 = if even { ystep } else { 0.0 };
        let rows_in_col = if even { rows - 2 } else { rows };
        let mut row = 0;
        while row <= rows_in_col {
            let y = y_off + y0 + row as f64 * ystep;
            pb.push_circle(x as f32, y as f32, r);
            row += 2;
        }
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tf, None);
    }
}

fn draw_staves(pixmap: &mut Pixmap, w: f64, h: f64, lw: f64, color: Color, tf: Transform) {
    const HEADER: f64 = 80.0;
    const FOOTER: f64 = 60.0;
    const MARGIN: f64 = 50.0;
    const STAVES_SPACING: f64 = 40.0;
    const LINES_SPACING: f64 = 5.0;

    let staff_h = lw + 4.0 * LINES_SPACING;
    let v_offset = STAVES_SPACING + staff_h + 4.0 * lw;
    let max_y = h - HEADER - FOOTER - staff_h;

    let mut pb = PathBuilder::new();
    let mut idx = 0;
    loop {
        let dy = idx as f64 * v_offset;
        if dy > max_y {
            break;
        }
        let off = HEADER + dy;
        for i in 0..5 {
            let y = (off + i as f64 * LINES_SPACING) as f32;
            pb.move_to(MARGIN as f32, y);
            pb.line_to((w - MARGIN) as f32, y);
        }
        pb.move_to((w - MARGIN) as f32, off as f32);
        pb.line_to((w - MARGIN) as f32, (off + 4.0 * LINES_SPACING) as f32);
        pb.move_to(MARGIN as f32, off as f32);
        pb.line_to(MARGIN as f32, (off + 4.0 * LINES_SPACING) as f32);
        idx += 1;
    }

    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        let stroke = SkStroke {
            width: lw as f32,
            line_cap: LineCap::Square,
            ..Default::default()
        };
        pixmap.stroke_path(&path, &paint, &stroke, tf, None);
    }
}

fn draw_stroke(pixmap: &mut Pixmap, s: &Stroke, tf: Transform, is_light_bg: bool) {
    if s.points.len() < 2 {
        return;
    }

    let is_hl = s.tool == StrokeTool::Highlighter;
    let blend = if is_hl {
        if is_light_bg {
            BlendMode::Multiply
        } else {
            BlendMode::Screen
        }
    } else {
        BlendMode::SourceOver
    };

    let stroke_color = if is_hl {
        s.color.with_alpha(s.color.a.min(0x7f))
    } else {
        s.color
    };

    // Optional fill polygon
    if s.fill >= 0 && s.points.len() >= 3 {
        let mut pb = PathBuilder::new();
        pb.move_to(s.points[0].x as f32, s.points[0].y as f32);
        for p in &s.points[1..] {
            pb.line_to(p.x as f32, p.y as f32);
        }
        pb.close();
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            let fa = (s.fill.clamp(0, 255)) as u8;
            paint.set_color(s.color.with_alpha(fa).to_skia());
            paint.anti_alias = true;
            paint.blend_mode = blend;
            pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tf, None);
        }
    }

    let cap = match s.cap_style {
        CapStyle::Round => LineCap::Round,
        CapStyle::Butt => LineCap::Butt,
        CapStyle::Square => LineCap::Square,
    };

    let mut paint = Paint::default();
    paint.set_color(stroke_color.to_skia());
    paint.anti_alias = true;
    paint.blend_mode = blend;

    let is_dot = s.points.len() == 2
        && (s.points[0].x - s.points[1].x).hypot(s.points[0].y - s.points[1].y) < 1e-4;
    if is_dot {
        let w = if s.has_pressure() && !is_hl {
            s.points[0].pressure.unwrap_or(s.width)
        } else {
            s.width
        };
        let r = (w.max(0.2) * 0.5) as f32;
        let mut pb = PathBuilder::new();
        pb.push_circle(s.points[0].x as f32, s.points[0].y as f32, r);
        if let Some(path) = pb.finish() {
            pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tf, None);
        }
        return;
    }

    let dash = s
        .line_style
        .dash_array(s.width)
        .and_then(|arr| StrokeDash::new(arr, 0.0));

    if s.has_pressure() && dash.is_none() && !is_hl {
        // Variable width per segment (skipping dash/highlighter for cleanliness)
        for i in 0..s.points.len() - 1 {
            let p0 = s.points[i];
            let p1 = s.points[i + 1];
            let w = p0.pressure.unwrap_or(s.width).max(0.05) as f32;
            let mut pb = PathBuilder::new();
            pb.move_to(p0.x as f32, p0.y as f32);
            pb.line_to(p1.x as f32, p1.y as f32);
            if let Some(path) = pb.finish() {
                let sk = SkStroke {
                    width: w,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                };
                pixmap.stroke_path(&path, &paint, &sk, tf, None);
            }
        }
    } else {
        let mut pb = PathBuilder::new();
        pb.move_to(s.points[0].x as f32, s.points[0].y as f32);
        for p in &s.points[1..] {
            pb.line_to(p.x as f32, p.y as f32);
        }
        if let Some(path) = pb.finish() {
            let sk = SkStroke {
                width: s.width.max(0.1) as f32,
                line_cap: cap,
                line_join: LineJoin::Round,
                dash,
                ..Default::default()
            };
            pixmap.stroke_path(&path, &paint, &sk, tf, None);
        }
    }
}

fn draw_image(pixmap: &mut Pixmap, img: &ImageElement, tf: Transform) {
    let Ok(decoded) = image::load_from_memory(&img.data) else {
        return;
    };
    let rgba = decoded.to_rgba8();
    let iw = rgba.width();
    let ih = rgba.height();
    if iw == 0 || ih == 0 {
        return;
    }
    let Some(mut src_pm) = Pixmap::new(iw, ih) else {
        return;
    };
    let dst = src_pm.data_mut();
    for (p_dst, p_src) in dst.chunks_exact_mut(4).zip(rgba.pixels()) {
        let a = p_src[3] as u16;
        p_dst[0] = ((p_src[0] as u16 * a) / 255) as u8;
        p_dst[1] = ((p_src[1] as u16 * a) / 255) as u8;
        p_dst[2] = ((p_src[2] as u16 * a) / 255) as u8;
        p_dst[3] = p_src[3];
    }
    let sx = img.rect.width() as f32 / iw as f32;
    let sy = img.rect.height() as f32 / ih as f32;
    let mut img_tf =
        Transform::from_row(sx, 0.0, 0.0, sy, img.rect.min_x as f32, img.rect.min_y as f32);
    let rot = img.rotation_rad();
    if rot.abs() > 1e-4 {
        let cx = ((img.rect.min_x + img.rect.max_x) * 0.5) as f32;
        let cy = ((img.rect.min_y + img.rect.max_y) * 0.5) as f32;
        img_tf = img_tf.post_concat(Transform::from_rotate_at(rot.to_degrees() as f32, cx, cy));
    }
    img_tf = img_tf.post_concat(tf);
    let paint = PixmapPaint {
        quality: tiny_skia::FilterQuality::Bilinear,
        ..Default::default()
    };
    pixmap.draw_pixmap(0, 0, src_pm.as_ref(), &paint, img_tf, None);
}

fn draw_cornell(pixmap: &mut Pixmap, w: f64, h: f64, fg: Color, accent: Color, tf: Transform) {
    let header_y = 68.0_f32;
    let cue_x = 165.0_f32.min((w * 0.32) as f32);
    let summary_y = (h as f32 - 115.0).max(header_y + 80.0);
    let spacing = 24.0_f32;

    let mut pb_lines = PathBuilder::new();
    let mut y = header_y + spacing;
    while y < summary_y - 4.0 {
        pb_lines.move_to(24.0, y);
        pb_lines.line_to(w as f32 - 24.0, y);
        y += spacing;
    }
    if let Some(path) = pb_lines.finish() {
        let mut paint = Paint::default();
        paint.set_color(fg.with_alpha(150).to_skia());
        paint.anti_alias = true;
        pixmap.stroke_path(
            &path,
            &paint,
            &SkStroke {
                width: 0.55,
                ..Default::default()
            },
            tf,
            None,
        );
    }

    let mut pb_div = PathBuilder::new();
    // Header horizontal rule
    pb_div.move_to(20.0, header_y);
    pb_div.line_to(w as f32 - 20.0, header_y);
    // Cue column vertical rule
    pb_div.move_to(cue_x, header_y);
    pb_div.line_to(cue_x, summary_y);
    // Summary horizontal rule
    pb_div.move_to(20.0, summary_y);
    pb_div.line_to(w as f32 - 20.0, summary_y);
    if let Some(path) = pb_div.finish() {
        let mut paint = Paint::default();
        paint.set_color(accent.to_skia());
        paint.anti_alias = true;
        pixmap.stroke_path(
            &path,
            &paint,
            &SkStroke {
                width: 1.2,
                ..Default::default()
            },
            tf,
            None,
        );
    }
}

fn draw_hex_grid(pixmap: &mut Pixmap, w: f64, h: f64, r: f64, color: Color, tf: Transform) {
    let dx = 1.5 * r;
    let dy = 3.0_f64.sqrt() * r;
    let cols = (w / dx).ceil() as i32 + 1;
    let rows = (h / dy).ceil() as i32 + 1;
    let mut pb = PathBuilder::new();
    for col in 0..=cols {
        let cx = col as f64 * dx;
        let y_off = if col % 2 == 0 { 0.0 } else { dy * 0.5 };
        for row in 0..=rows {
            let cy = row as f64 * dy + y_off;
            for k in 0..6 {
                let a0 = (k as f64) * std::f64::consts::FRAC_PI_3;
                let a1 = ((k + 1) as f64) * std::f64::consts::FRAC_PI_3;
                let x0 = cx + r * a0.cos();
                let y0 = cy + r * a0.sin();
                let x1 = cx + r * a1.cos();
                let y1 = cy + r * a1.sin();
                // Draw only 3 edges per hex to avoid double-stroking interior walls
                if k < 3 {
                    pb.move_to(x0 as f32, y0 as f32);
                    pb.line_to(x1 as f32, y1 as f32);
                }
            }
        }
    }
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color(color.with_alpha(175).to_skia());
        paint.anti_alias = true;
        pixmap.stroke_path(
            &path,
            &paint,
            &SkStroke {
                width: 0.6,
                ..Default::default()
            },
            tf,
            None,
        );
    }
}

fn draw_millimeter(pixmap: &mut Pixmap, w: f64, h: f64, color: Color, tf: Transform) {
    let mm = 2.83464567_f64; // 1 mm in PDF points
    let nx = (w / mm).floor() as i32;
    let ny = (h / mm).floor() as i32;

    let mut pb_1 = PathBuilder::new();
    let mut pb_5 = PathBuilder::new();
    let mut pb_10 = PathBuilder::new();

    for i in 0..=nx {
        let x = (i as f64 * mm) as f32;
        let pb = if i % 10 == 0 {
            &mut pb_10
        } else if i % 5 == 0 {
            &mut pb_5
        } else {
            &mut pb_1
        };
        pb.move_to(x, 0.0);
        pb.line_to(x, h as f32);
    }
    for j in 0..=ny {
        let y = (j as f64 * mm) as f32;
        let pb = if j % 10 == 0 {
            &mut pb_10
        } else if j % 5 == 0 {
            &mut pb_5
        } else {
            &mut pb_1
        };
        pb.move_to(0.0, y);
        pb.line_to(w as f32, y);
    }

    for (pb, alpha, width) in [
        (pb_1, 55u8, 0.25_f32),
        (pb_5, 115u8, 0.45_f32),
        (pb_10, 185u8, 0.85_f32),
    ] {
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(color.with_alpha(alpha).to_skia());
            paint.anti_alias = true;
            pixmap.stroke_path(
                &path,
                &paint,
                &SkStroke {
                    width,
                    ..Default::default()
                },
                tf,
                None,
            );
        }
    }
}

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
struct CacheKey {
    tab_id: u64,
    page_id: u64,
    revision: u64,
    scale_bucket: u32,
    night_pdf: bool,
}

pub struct PageCache {
    textures: HashMap<CacheKey, egui::TextureHandle>,
    thumbs: HashMap<(u64, u64, u64, bool), egui::TextureHandle>,
    max_entries: usize,
}

impl Default for PageCache {
    fn default() -> Self {
        Self {
            textures: HashMap::new(),
            thumbs: HashMap::new(),
            max_entries: 24,
        }
    }
}

impl PageCache {
    pub fn evict_tab(&mut self, tab_id: u64) {
        self.textures.retain(|k, _| k.tab_id != tab_id);
        self.thumbs.retain(|k, _| k.0 != tab_id);
    }

    pub fn get_or_render(
        &mut self,
        ctx: &egui::Context,
        tab_id: u64,
        page: &Page,
        scale: f32,
        pdf_path: Option<&Path>,
        night_pdf: bool,
    ) -> Option<egui::TextureHandle> {
        let bucket = (scale * 100.0).round().max(20.0) as u32;
        let eff_scale = bucket as f32 / 100.0;
        let key = CacheKey {
            tab_id,
            page_id: page.id,
            revision: page.revision,
            scale_bucket: bucket,
            night_pdf,
        };
        if let Some(tex) = self.textures.get(&key) {
            return Some(tex.clone());
        }

        // Evict stale revisions of this same page within the same tab
        self.textures
            .retain(|k, _| k.tab_id != tab_id || k.page_id != page.id || k.revision == page.revision);
        if self.textures.len() >= self.max_entries {
            if let Some(old_key) = self.textures.keys().next().copied() {
                self.textures.remove(&old_key);
            }
        }

        let pm = render_page_pixmap_opts(page, eff_scale, pdf_path, night_pdf)?;
        let img = pixmap_to_color_image(&pm);
        let tex = ctx.load_texture(
            format!(
                "t{}_page_{}_r{}_s{}_n{}",
                tab_id, page.id, page.revision, bucket, night_pdf as u8
            ),
            img,
            egui::TextureOptions::LINEAR,
        );
        self.textures.insert(key, tex.clone());
        Some(tex)
    }

    pub fn get_or_render_thumb(
        &mut self,
        ctx: &egui::Context,
        tab_id: u64,
        page: &Page,
        pdf_path: Option<&Path>,
        night_pdf: bool,
    ) -> Option<egui::TextureHandle> {
        let key = (tab_id, page.id, page.revision, night_pdf);
        if let Some(tex) = self.thumbs.get(&key) {
            return Some(tex.clone());
        }
        self.thumbs
            .retain(|k, _| k.0 != tab_id || k.1 != page.id || k.2 == page.revision);
        if self.thumbs.len() >= 120 {
            if let Some(old_key) = self.thumbs.keys().next().copied() {
                self.thumbs.remove(&old_key);
            }
        }
        let scale = 110.0 / page.width.max(page.height).max(1.0) as f32;
        let pm = render_page_pixmap_opts(page, scale, pdf_path, night_pdf)?;
        let img = pixmap_to_color_image(&pm);
        let tex = ctx.load_texture(
            format!(
                "t{}_thumb_{}_r{}_n{}",
                tab_id, page.id, page.revision, night_pdf as u8
            ),
            img,
            egui::TextureOptions::LINEAR,
        );
        self.thumbs.insert(key, tex.clone());
        Some(tex)
    }
}
