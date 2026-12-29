use crate::model::*;
use crate::pdf_bg;
use crate::render::render_page_pixmap;
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect as PdfRect, Ref, Str};
use std::fs;
use std::path::Path;

/// Export each page of the document as a PNG file (`<stem>_page_001.png`, ...).
pub fn export_png_dir(doc: &Document, dir: &Path, stem: &str, dpi: f32) -> Result<usize, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let scale = dpi / 72.0;
    for (idx, page) in doc.pages.iter().enumerate() {
        let pdf_path = pdf_bg::resolve_pdf_path(doc, page);
        let pm = render_page_pixmap(page, scale, pdf_path.as_deref())
            .ok_or_else(|| format!("Impossibile renderizzare pagina {}", idx + 1))?;
        let out_path = dir.join(format!("{stem}_page_{:03}.png", idx + 1));
        pm.save_png(&out_path)
            .map_err(|e| format!("Errore salvataggio PNG {}: {e}", out_path.display()))?;
    }
    Ok(doc.pages.len())
}

/// Parse a 1-based page range specification like `"1-3, 5"` into sorted, deduplicated 0-based indices.
pub fn parse_page_range(spec: &str, total: usize) -> Result<Vec<usize>, String> {
    if total == 0 {
        return Err("Il documento non ha pagine".to_string());
    }
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Ok((0..total).collect());
    }
    let mut indices = Vec::new();
    for part in trimmed.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((a_s, b_s)) = part.split_once('-') {
            let a: usize = a_s
                .trim()
                .parse()
                .map_err(|_| format!("Intervallo non valido: '{part}'"))?;
            let b: usize = b_s
                .trim()
                .parse()
                .map_err(|_| format!("Intervallo non valido: '{part}'"))?;
            if a == 0 || b == 0 || a > total || b > total || a > b {
                return Err(format!("Intervallo fuori limite (1–{total}): '{part}'"));
            }
            for p in a..=b {
                indices.push(p - 1);
            }
        } else {
            let p: usize = part
                .parse()
                .map_err(|_| format!("Numero pagina non valido: '{part}'"))?;
            if p == 0 || p > total {
                return Err(format!("Pagina fuori limite (1–{total}): {p}"));
            }
            indices.push(p - 1);
        }
    }
    if indices.is_empty() {
        return Err("Nessuna pagina specificata".to_string());
    }
    indices.sort_unstable();
    indices.dedup();
    Ok(indices)
}

/// Vector PDF export of all pages using `pdf-writer`.
#[allow(dead_code)]
pub fn export_pdf(doc: &Document, path: &Path) -> Result<(), String> {
    let all: Vec<usize> = (0..doc.pages.len()).collect();
    export_pdf_pages(doc, &all, path)
}

/// Vector PDF export of selected 0-based page indices using `pdf-writer`.
pub fn export_pdf_pages(doc: &Document, page_indices: &[usize], path: &Path) -> Result<(), String> {
    if page_indices.is_empty() {
        return Err("Nessuna pagina selezionata per l'esportazione PDF".to_string());
    }
    let mut pdf = Pdf::new();
    let mut next_id = 1i32;
    let mut alloc = || {
        let r = Ref::new(next_id);
        next_id += 1;
        r
    };

    let catalog_id = alloc();
    let page_tree_id = alloc();
    let font_id = alloc();

    let mut page_ids = Vec::with_capacity(page_indices.len());
    for &pidx in page_indices {
        let Some(page) = doc.pages.get(pidx) else {
            continue;
        };
        let page_id = alloc();
        let content_id = alloc();
        let gs_hl_id = alloc();
        page_ids.push(page_id);

        let w = page.width as f32;
        let h = page.height as f32;

        // PDF graphics state with alpha=0.5 for highlighter strokes
        let mut gs = pdf.ext_graphics(gs_hl_id);
        gs.non_stroking_alpha(0.5);
        gs.stroking_alpha(0.5);
        gs.finish();

        // Optional rasterized PDF background embedded as JPEG ImageXObject
        let mut bg_xobj_id: Option<Ref> = None;
        if let Background::Pdf { page_no, .. } = &page.background {
            if let Some(pdf_path) = pdf_bg::resolve_pdf_path(doc, page) {
                let scale = (200.0_f64 / 72.0).min(2480.0 / page.width.max(page.height).max(1.0));
                let pw = (page.width * scale).round().max(1.0) as u32;
                let ph = (page.height * scale).round().max(1.0) as u32;
                if let Ok(rgba) =
                    pdf_bg::render_pdf_page_rgba(&pdf_path, page_no.saturating_sub(1), pw, ph)
                {
                    let mut rgb = Vec::with_capacity((pw * ph * 3) as usize);
                    for px in rgba.chunks_exact(4) {
                        rgb.push(px[0]);
                        rgb.push(px[1]);
                        rgb.push(px[2]);
                    }
                    let mut jpeg = Vec::new();
                    let mut enc =
                        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90);
                    if enc
                        .encode(&rgb, pw, ph, image::ExtendedColorType::Rgb8)
                        .is_ok()
                    {
                        let img_id = alloc();
                        let mut xobj = pdf.image_xobject(img_id, &jpeg);
                        xobj.filter(Filter::DctDecode);
                        xobj.width(pw as i32);
                        xobj.height(ph as i32);
                        xobj.color_space().device_rgb();
                        xobj.bits_per_component(8);
                        xobj.finish();
                        bg_xobj_id = Some(img_id);
                    }
                }
            }
        }

        // Build content stream (PDF origin is bottom-left; flip Y as `h - y`)
        let mut c = Content::new();
        if bg_xobj_id.is_some() {
            c.save_state();
            c.transform([w, 0.0, 0.0, h, 0.0, 0.0]);
            c.x_object(Name(b"BG"));
            c.restore_state();
        } else {
            write_pdf_background(&mut c, page, w, h);
        }

        let mut image_xobjs: Vec<(String, Ref)> = Vec::new();
        for layer in &page.layers {
            if !layer.visible {
                continue;
            }
            for elem in &layer.elements {
                match elem {
                    Element::Stroke(s) => write_pdf_stroke(&mut c, s, h),
                    Element::Text(t) => write_pdf_text(&mut c, t, h),
                    Element::Image(img) => {
                        if let Ok(decoded) = image::load_from_memory(&img.data) {
                            let rgba = decoded.to_rgba8();
                            let iw = rgba.width();
                            let ih = rgba.height();
                            if iw > 0 && ih > 0 {
                                let mut rgb = Vec::with_capacity((iw * ih * 3) as usize);
                                for p in rgba.pixels() {
                                    let a = p[3] as u16;
                                    let blend = |ch: u8| ((ch as u16 * a + 255 * (255 - a)) / 255) as u8;
                                    rgb.push(blend(p[0]));
                                    rgb.push(blend(p[1]));
                                    rgb.push(blend(p[2]));
                                }
                                let mut jpeg = Vec::new();
                                let mut enc =
                                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90);
                                if enc
                                    .encode(&rgb, iw, ih, image::ExtendedColorType::Rgb8)
                                    .is_ok()
                                {
                                    let img_id = alloc();
                                    let mut xobj = pdf.image_xobject(img_id, &jpeg);
                                    xobj.filter(Filter::DctDecode);
                                    xobj.width(iw as i32);
                                    xobj.height(ih as i32);
                                    xobj.color_space().device_rgb();
                                    xobj.bits_per_component(8);
                                    xobj.finish();
                                    let name = format!("Im{}", image_xobjs.len());
                                    let iw_pt = img.rect.width() as f32;
                                    let ih_pt = img.rect.height() as f32;
                                    let cx = ((img.rect.min_x + img.rect.max_x) * 0.5) as f32;
                                    let cy = h - ((img.rect.min_y + img.rect.max_y) * 0.5) as f32;
                                    let rot = img.rotation_rad() as f32;
                                    c.save_state();
                                    if rot.abs() > 1e-4 {
                                        let (s, cs) = (-rot).sin_cos();
                                        c.transform([cs, s, -s, cs, cx, cy]);
                                        c.transform([iw_pt, 0.0, 0.0, ih_pt, -iw_pt * 0.5, -ih_pt * 0.5]);
                                    } else {
                                        c.transform([
                                            iw_pt,
                                            0.0,
                                            0.0,
                                            ih_pt,
                                            img.rect.min_x as f32,
                                            h - img.rect.max_y as f32,
                                        ]);
                                    }
                                    c.x_object(Name(name.as_bytes()));
                                    c.restore_state();
                                    image_xobjs.push((name, img_id));
                                }
                            }
                        }
                    }
                    Element::Raw(_) => {}
                }
            }
        }

        let stream_bytes = c.finish();
        pdf.stream(content_id, &stream_bytes);

        let mut p = pdf.page(page_id);
        p.media_box(PdfRect::new(0.0, 0.0, w, h));
        p.parent(page_tree_id);
        p.contents(content_id);
        let mut res = p.resources();
        res.fonts().pair(Name(b"F1"), font_id);
        res.ext_g_states().pair(Name(b"GHL"), gs_hl_id);
        if bg_xobj_id.is_some() || !image_xobjs.is_empty() {
            let mut xobjs = res.x_objects();
            if let Some(bg_id) = bg_xobj_id {
                xobjs.pair(Name(b"BG"), bg_id);
            }
            for (name, id) in &image_xobjs {
                xobjs.pair(Name(name.as_bytes()), *id);
            }
            xobjs.finish();
        }
        res.finish();
        p.finish();
    }

    // Standard Helvetica font
    pdf.type1_font(font_id).base_font(Name(b"Helvetica"));

    // Page tree & catalog
    pdf.pages(page_tree_id)
        .kids(page_ids.iter().copied())
        .count(page_ids.len() as i32);
    pdf.catalog(catalog_id).pages(page_tree_id);

    let bytes = pdf.finish();
    fs::write(path, bytes).map_err(|e| format!("Errore scrittura PDF: {e}"))
}

fn pdf_rgb(c: Color) -> (f32, f32, f32) {
    (c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0)
}

fn write_pdf_background(c: &mut Content, page: &Page, w: f32, h: f32) {
    match &page.background {
        Background::Solid {
            color,
            style,
            config,
        } => {
            let (r, g, b) = pdf_rgb(*color);
            c.save_state();
            c.set_fill_rgb(r, g, b);
            c.rect(0.0, 0.0, w, h);
            c.fill_nonzero();
            c.restore_state();

            let is_light = color.is_light();
            let cfg = parse_bg_config(config);
            let raster = cfg.get("r1").and_then(|s| s.parse::<f32>().ok());
            match style {
                SolidStyle::Plain => {}
                SolidStyle::Ruled | SolidStyle::Lined => {
                    let fg = if is_light {
                        bg_colors::DODGERBLUE
                    } else {
                        bg_colors::DARKSLATEGRAY
                    };
                    let (fr, fg_c, fb) = pdf_rgb(fg);
                    let spacing = raster.unwrap_or(24.0).max(2.0);
                    c.save_state();
                    c.set_stroke_rgb(fr, fg_c, fb);
                    c.set_line_width(0.5);
                    let mut y = 80.0_f32;
                    while y <= h - 60.0 {
                        c.move_to(0.0, h - y);
                        c.line_to(w, h - y);
                        y += spacing;
                    }
                    c.stroke();
                    if *style == SolidStyle::Lined {
                        let fg2 = if is_light {
                            bg_colors::DEEPPINK
                        } else {
                            bg_colors::MIDNIGHTBLUE
                        };
                        let (r2, g2, b2) = pdf_rgb(fg2);
                        c.set_stroke_rgb(r2, g2, b2);
                        c.move_to(72.0, 0.0);
                        c.line_to(72.0, h);
                        c.stroke();
                    }
                    c.restore_state();
                }
                SolidStyle::Graph => {
                    let fg = if is_light {
                        bg_colors::SILVER
                    } else {
                        bg_colors::DARKSLATEGRAY
                    };
                    let (fr, fg_c, fb) = pdf_rgb(fg);
                    let sq = raster.unwrap_or(14.17).max(2.0);
                    c.save_state();
                    c.set_stroke_rgb(fr, fg_c, fb);
                    c.set_line_width(0.5);
                    let mut x = sq;
                    while x < w {
                        c.move_to(x, 0.0);
                        c.line_to(x, h);
                        x += sq;
                    }
                    let mut y = sq;
                    while y < h {
                        c.move_to(0.0, h - y);
                        c.line_to(w, h - y);
                        y += sq;
                    }
                    c.stroke();
                    c.restore_state();
                }
                SolidStyle::Dotted | SolidStyle::IsoDotted => {
                    let fg = if is_light {
                        bg_colors::SILVER
                    } else {
                        bg_colors::DARKSLATEGRAY
                    };
                    let (fr, fg_c, fb) = pdf_rgb(fg);
                    let sq = raster.unwrap_or(14.17).max(2.0);
                    c.save_state();
                    c.set_fill_rgb(fr, fg_c, fb);
                    let mut x = sq;
                    while x < w {
                        let mut y = sq;
                        while y < h {
                            c.rect(x - 0.6, h - y - 0.6, 1.2, 1.2);
                            y += sq;
                        }
                        x += sq;
                    }
                    c.fill_nonzero();
                    c.restore_state();
                }
                SolidStyle::IsoGraph => {
                    let fg = if is_light {
                        bg_colors::SILVER
                    } else {
                        bg_colors::DARKSLATEGRAY
                    };
                    let (fr, fg_c, fb) = pdf_rgb(fg);
                    let tri = raster.unwrap_or(14.17).max(3.0);
                    let xstep = (3.0_f32.sqrt() / 2.0) * tri;
                    c.save_state();
                    c.set_stroke_rgb(fr, fg_c, fb);
                    c.set_line_width(0.5);
                    let mut x = tri;
                    while x < w - tri {
                        c.move_to(x, tri);
                        c.line_to(x, h - tri);
                        x += xstep;
                    }
                    c.stroke();
                    c.restore_state();
                }
                SolidStyle::Staves => {
                    let fg = if is_light {
                        bg_colors::BLACK
                    } else {
                        bg_colors::WHITE
                    };
                    let (fr, fg_c, fb) = pdf_rgb(fg);
                    c.save_state();
                    c.set_stroke_rgb(fr, fg_c, fb);
                    c.set_line_width(0.5);
                    let mut off = 80.0_f32;
                    let v_offset = 40.0 + 20.5 + 2.0;
                    while off <= h - 80.5 {
                        for i in 0..5 {
                            let y = h - (off + i as f32 * 5.0);
                            c.move_to(50.0, y);
                            c.line_to(w - 50.0, y);
                        }
                        c.move_to(50.0, h - off);
                        c.line_to(50.0, h - (off + 20.0));
                        c.move_to(w - 50.0, h - off);
                        c.line_to(w - 50.0, h - (off + 20.0));
                        off += v_offset;
                    }
                    c.stroke();
                    c.restore_state();
                }
                SolidStyle::Cornell => {
                    let fg = if is_light {
                        bg_colors::DODGERBLUE
                    } else {
                        bg_colors::DARKSLATEGRAY
                    };
                    let fg2 = if is_light {
                        bg_colors::DEEPPINK
                    } else {
                        bg_colors::MIDNIGHTBLUE
                    };
                    let (r1, g1, b1) = pdf_rgb(fg);
                    let (r2, g2, b2) = pdf_rgb(fg2);
                    let header_y = 68.0_f32;
                    let cue_x = 165.0_f32.min(w * 0.32);
                    let summary_y = (h - 115.0).max(header_y + 80.0);
                    c.save_state();
                    c.set_stroke_rgb(r1, g1, b1);
                    c.set_line_width(0.5);
                    let mut y = header_y + 24.0;
                    while y < summary_y - 4.0 {
                        c.move_to(24.0, h - y);
                        c.line_to(w - 24.0, h - y);
                        y += 24.0;
                    }
                    c.stroke();
                    c.set_stroke_rgb(r2, g2, b2);
                    c.set_line_width(1.1);
                    c.move_to(20.0, h - header_y);
                    c.line_to(w - 20.0, h - header_y);
                    c.move_to(cue_x, h - header_y);
                    c.line_to(cue_x, h - summary_y);
                    c.move_to(20.0, h - summary_y);
                    c.line_to(w - 20.0, h - summary_y);
                    c.stroke();
                    c.restore_state();
                }
                SolidStyle::HexGrid => {
                    let fg = if is_light {
                        bg_colors::SILVER
                    } else {
                        bg_colors::DARKSLATEGRAY
                    };
                    let (r1, g1, b1) = pdf_rgb(fg);
                    let rad = raster.unwrap_or(16.0).max(6.0);
                    let dx = 1.5 * rad;
                    let dy = 3.0_f32.sqrt() * rad;
                    let cols = (w / dx).ceil() as i32 + 1;
                    let rows = (h / dy).ceil() as i32 + 1;
                    c.save_state();
                    c.set_stroke_rgb(r1, g1, b1);
                    c.set_line_width(0.5);
                    for col in 0..=cols {
                        let cx = col as f32 * dx;
                        let y_off = if col % 2 == 0 { 0.0 } else { dy * 0.5 };
                        for row in 0..=rows {
                            let cy = row as f32 * dy + y_off;
                            for k in 0..3 {
                                let a0 = (k as f32) * std::f32::consts::FRAC_PI_3;
                                let a1 = ((k + 1) as f32) * std::f32::consts::FRAC_PI_3;
                                c.move_to(cx + rad * a0.cos(), h - (cy + rad * a0.sin()));
                                c.line_to(cx + rad * a1.cos(), h - (cy + rad * a1.sin()));
                            }
                        }
                    }
                    c.stroke();
                    c.restore_state();
                }
                SolidStyle::Millimeter => {
                    let fg = if is_light {
                        Color::rgb(220, 120, 80)
                    } else {
                        bg_colors::DARKSLATEGRAY
                    };
                    let (r1, g1, b1) = pdf_rgb(fg);
                    let mm = 2.83464567_f32;
                    let nx = (w / mm).floor() as i32;
                    let ny = (h / mm).floor() as i32;
                    c.save_state();
                    c.set_stroke_rgb(r1, g1, b1);
                    c.set_line_width(0.35);
                    for i in 0..=nx {
                        if i % 5 == 0 {
                            let x = i as f32 * mm;
                            c.move_to(x, 0.0);
                            c.line_to(x, h);
                        }
                    }
                    for j in 0..=ny {
                        if j % 5 == 0 {
                            let y = j as f32 * mm;
                            c.move_to(0.0, h - y);
                            c.line_to(w, h - y);
                        }
                    }
                    c.stroke();
                    c.set_line_width(0.8);
                    for i in 0..=nx {
                        if i % 10 == 0 {
                            let x = i as f32 * mm;
                            c.move_to(x, 0.0);
                            c.line_to(x, h);
                        }
                    }
                    for j in 0..=ny {
                        if j % 10 == 0 {
                            let y = j as f32 * mm;
                            c.move_to(0.0, h - y);
                            c.line_to(w, h - y);
                        }
                    }
                    c.stroke();
                    c.restore_state();
                }
            }
        }
        Background::Pdf { .. } | Background::Image { .. } => {
            c.save_state();
            c.set_fill_rgb(1.0, 1.0, 1.0);
            c.rect(0.0, 0.0, w, h);
            c.fill_nonzero();
            c.restore_state();
        }
    }
}

fn write_pdf_stroke(c: &mut Content, s: &Stroke, h: f32) {
    if s.points.len() < 2 {
        return;
    }
    let (r, g, b) = pdf_rgb(s.color);
    c.save_state();
    if s.tool == StrokeTool::Highlighter {
        c.set_parameters(Name(b"GHL"));
    }
    c.set_stroke_rgb(r, g, b);
    c.set_fill_rgb(r, g, b);
    c.set_line_cap(match s.cap_style {
        CapStyle::Round => pdf_writer::types::LineCapStyle::RoundCap,
        CapStyle::Butt => pdf_writer::types::LineCapStyle::ButtCap,
        CapStyle::Square => pdf_writer::types::LineCapStyle::ProjectingSquareCap,
    });
    c.set_line_join(pdf_writer::types::LineJoinStyle::RoundJoin);

    if let Some(d) = s.line_style.dash_array(s.width) {
        c.set_dash_pattern(d, 0.0);
    }

    if s.fill >= 0 && s.points.len() >= 3 {
        c.move_to(s.points[0].x as f32, h - s.points[0].y as f32);
        for p in &s.points[1..] {
            c.line_to(p.x as f32, h - p.y as f32);
        }
        c.close_path();
        c.fill_nonzero();
    }

    if s.has_pressure() && s.tool != StrokeTool::Highlighter {
        for pair in s.points.windows(2) {
            let w = pair[0].pressure.unwrap_or(s.width).max(0.1) as f32;
            c.set_line_width(w);
            c.move_to(pair[0].x as f32, h - pair[0].y as f32);
            c.line_to(pair[1].x as f32, h - pair[1].y as f32);
            c.stroke();
        }
    } else {
        c.set_line_width(s.width.max(0.1) as f32);
        c.move_to(s.points[0].x as f32, h - s.points[0].y as f32);
        for p in &s.points[1..] {
            c.line_to(p.x as f32, h - p.y as f32);
        }
        c.stroke();
    }
    c.restore_state();
}

fn write_pdf_text(c: &mut Content, t: &TextElement, h: f32) {
    let (r, g, b) = pdf_rgb(t.color);
    let sz = t.size as f32;
    c.save_state();
    c.set_fill_rgb(r, g, b);
    c.begin_text();
    c.set_font(Name(b"F1"), sz);
    let line_h = sz * 1.25;
    for (i, line) in t.text.lines().enumerate() {
        let y = h - t.y as f32 - sz - i as f32 * line_h;
        c.set_text_matrix([1.0, 0.0, 0.0, 1.0, t.x as f32, y]);
        // WinAnsi safe encoding fallback for ASCII/Latin-1
        let bytes: Vec<u8> = line
            .chars()
            .map(|ch| if (ch as u32) < 256 { ch as u8 } else { b'?' })
            .collect();
        c.show(Str(&bytes));
    }
    c.end_text();
    c.restore_state();
}
