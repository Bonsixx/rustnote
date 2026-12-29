use crate::app::{ActiveDrag, LaserPoint, LaserTrail, RustnoteApp, TextEditState};
use crate::i18n;
use crate::model::*;
use crate::settings::PageLayoutMode;
use crate::shape_rec;
use crate::theme;
use crate::tools::*;
use crate::undo::UndoAction;
use egui::{Align2, Color32, FontId, Pos2, Rect as ERect, Sense, Stroke as EStroke, StrokeKind, Ui, Vec2};
use std::time::Instant;

const PAGE_GAP: f32 = 16.0;
const CANVAS_PAD: f32 = 24.0;
const LASER_DURATION_SECS: f32 = 2.0;

pub fn should_erase_drag(
    tool: ToolKind,
    stylus_eraser: bool,
    right_btn: bool,
    middle_btn: bool,
) -> bool {
    stylus_eraser || right_btn || (tool == ToolKind::Eraser && !middle_btn)
}

pub fn should_pan_drag(
    tool: ToolKind,
    stylus_eraser: bool,
    right_btn: bool,
    middle_btn: bool,
) -> bool {
    !should_erase_drag(tool, stylus_eraser, right_btn, middle_btn)
        && (middle_btn || tool == ToolKind::Hand)
}

/// Mask pan delta axes when the document content already fits inside the viewport.
pub fn filter_pan_delta(delta: Vec2, content_size: Vec2, avail: Vec2) -> Vec2 {
    let can_x = content_size.x > (avail.x - 18.0).max(0.0);
    let can_y = content_size.y > (avail.y - 18.0).max(0.0);
    Vec2::new(
        if can_x { delta.x } else { 0.0 },
        if can_y { delta.y } else { 0.0 },
    )
}

/// Returns `(page_rects_local, total_w, total_h, content_w, content_h)`.
fn compute_page_layout(
    pages: &[Page],
    zoom: f32,
    layout: PageLayoutMode,
    avail: Vec2,
) -> (Vec<ERect>, f32, f32, f32, f32) {
    let mut rects: Vec<ERect> = Vec::with_capacity(pages.len());
    let min_w = (avail.x - 16.0).max(1.0);
    let min_h = (avail.y - 16.0).max(1.0);

    match layout {
        PageLayoutMode::SingleVertical => {
            let mut cur_y = CANVAS_PAD;
            let mut max_w = 0.0_f32;
            for p in pages {
                let pw = p.width as f32 * zoom;
                let ph = p.height as f32 * zoom;
                max_w = max_w.max(pw);
                rects.push(ERect::from_min_size(Pos2::new(0.0, cur_y), egui::vec2(pw, ph)));
                cur_y += ph + PAGE_GAP;
            }
            let content_w = max_w + CANVAS_PAD * 2.0;
            let content_h = cur_y + CANVAS_PAD;
            let tw = content_w.max(min_w);
            let th = content_h.max(min_h);
            for r in &mut rects {
                let x = ((tw - r.width()) * 0.5).max(CANVAS_PAD);
                *r = ERect::from_min_size(Pos2::new(x, r.min.y), r.size());
            }
            (rects, tw, th, content_w, content_h)
        }
        PageLayoutMode::TwoPageSpread => {
            let mut rows: Vec<(usize, usize, f32, f32)> = Vec::new();
            let mut max_row_w = 0.0_f32;
            let mut cur_y = CANVAS_PAD;
            let mut i = 0usize;
            while i < pages.len() {
                let w0 = pages[i].width as f32 * zoom;
                let h0 = pages[i].height as f32 * zoom;
                let (end, row_w, row_h) = if i + 1 < pages.len() {
                    let w1 = pages[i + 1].width as f32 * zoom;
                    let h1 = pages[i + 1].height as f32 * zoom;
                    (i + 2, w0 + PAGE_GAP + w1, h0.max(h1))
                } else {
                    (i + 1, w0, h0)
                };
                max_row_w = max_row_w.max(row_w);
                rows.push((i, end, row_w, row_h));
                cur_y += row_h + PAGE_GAP;
                i = end;
            }
            let content_w = max_row_w + CANVAS_PAD * 2.0;
            let content_h = cur_y + CANVAS_PAD;
            let tw = content_w.max(min_w);
            let th = content_h.max(min_h);
            let mut y = CANVAS_PAD;
            for (start, end, row_w, row_h) in rows {
                let mut x = ((tw - row_w) * 0.5).max(CANVAS_PAD);
                for p in &pages[start..end] {
                    let pw = p.width as f32 * zoom;
                    let ph = p.height as f32 * zoom;
                    let py = y + (row_h - ph) * 0.5;
                    rects.push(ERect::from_min_size(Pos2::new(x, py), egui::vec2(pw, ph)));
                    x += pw + PAGE_GAP;
                }
                y += row_h + PAGE_GAP;
            }
            (rects, tw, th, content_w, content_h)
        }
        PageLayoutMode::HorizontalRow => {
            let mut cur_x = CANVAS_PAD;
            let mut max_h = 0.0_f32;
            for p in pages {
                let pw = p.width as f32 * zoom;
                let ph = p.height as f32 * zoom;
                max_h = max_h.max(ph);
                rects.push(ERect::from_min_size(Pos2::new(cur_x, 0.0), egui::vec2(pw, ph)));
                cur_x += pw + PAGE_GAP;
            }
            let content_w = cur_x + CANVAS_PAD;
            let content_h = max_h + CANVAS_PAD * 2.0;
            let tw = content_w.max(min_w);
            let th = content_h.max(min_h);
            for r in &mut rects {
                let y = ((th - r.height()) * 0.5).max(CANVAS_PAD);
                *r = ERect::from_min_size(Pos2::new(r.min.x, y), r.size());
            }
            (rects, tw, th, content_w, content_h)
        }
    }
}

fn selection_union_bbox(page: &Page, selected_indices: &[usize]) -> Option<Rect> {
    let layer = page.layers.get(page.active_layer)?;
    let mut union: Option<Rect> = None;
    for &ei in selected_indices {
        if let Some(el) = layer.elements.get(ei) {
            if let Some(b) = el.bbox() {
                union = Some(match union {
                    Some(u) => u.union(&b),
                    None => b,
                });
            }
        }
    }
    union
}

fn selection_handles_screen(r: ERect) -> ([(Pos2, (i8, i8), (f64, f64)); 4], Pos2) {
    let corners = [
        (r.left_top(), (-1, -1), (1.0, 1.0)),     // TL -> anchor BR
        (r.right_top(), (1, -1), (0.0, 1.0)),     // TR -> anchor BL
        (r.right_bottom(), (1, 1), (0.0, 0.0)),   // BR -> anchor TL
        (r.left_bottom(), (-1, 1), (1.0, 0.0)),   // BL -> anchor TR
    ];
    let rot_pos = Pos2::new(r.center().x, r.top() - 22.0);
    (corners, rot_pos)
}

pub fn draw_canvas(app: &mut RustnoteApp, ctx: &egui::Context, ui: &mut Ui) {
    let pal = theme::palette(app.settings.theme);
    let tr = i18n::strings(app.settings.language);
    let layout = app.settings.page_layout;
    let night_pdf = app.settings.night_pdf_mode;
    let avail = ui.available_size();
    let outer_rect = ui.available_rect_before_wrap();
    let tab_id = app.tab().tab_id;

    // 1. Ctrl + Mouse Wheel / pinch zoom using egui 0.38's `zoom_delta()`
    let (zoom_delta, hover_pos) = ui.input(|i| {
        let zd = i.zoom_delta();
        let hp = i.pointer.hover_pos();
        (zd, hp)
    });
    let mut wheel_anchor_vp: Option<Vec2> = None;
    if (zoom_delta - 1.0).abs() > 0.001 && hover_pos.is_some_and(|p| outer_rect.contains(p)) {
        let tab = app.tab_mut();
        tab.zoom = (tab.zoom * zoom_delta).clamp(0.25, 4.0);
        tab.zoom_fit = false;
        if let Some(hp) = hover_pos {
            wheel_anchor_vp = Some(hp - outer_rect.min);
        }
    }

    // 2. Fit calculation according to layout mode
    if app.tab().zoom_fit {
        let pages = &app.tab().doc.pages;
        let target_zoom = match layout {
            PageLayoutMode::SingleVertical => {
                let max_pw = pages
                    .iter()
                    .map(|p| p.width as f32)
                    .fold(A4_WIDTH as f32, f32::max);
                if max_pw > 10.0 && avail.x > 60.0 {
                    (avail.x - CANVAS_PAD * 2.0 - 20.0) / max_pw
                } else {
                    1.0
                }
            }
            PageLayoutMode::TwoPageSpread => {
                let mut max_pair_w = 0.0_f32;
                let mut i = 0usize;
                while i < pages.len() {
                    let w0 = pages[i].width as f32;
                    let w1 = pages.get(i + 1).map(|p| p.width as f32).unwrap_or(0.0);
                    let row_w = if i + 1 < pages.len() { w0 + w1 } else { w0 };
                    max_pair_w = max_pair_w.max(row_w);
                    i += 2;
                }
                if max_pair_w > 10.0 && avail.x > 80.0 {
                    (avail.x - CANVAS_PAD * 2.0 - PAGE_GAP - 20.0) / max_pair_w
                } else {
                    1.0
                }
            }
            PageLayoutMode::HorizontalRow => {
                let max_ph = pages
                    .iter()
                    .map(|p| p.height as f32)
                    .fold(A4_HEIGHT as f32, f32::max);
                if max_ph > 10.0 && avail.y > 60.0 {
                    (avail.y - CANVAS_PAD * 2.0 - 20.0) / max_ph
                } else {
                    1.0
                }
            }
        };
        app.tab_mut().zoom = target_zoom.clamp(0.25, 4.0);
    }

    let zoom = app.tab().zoom;
    let prev_zoom = app.tab().last_zoom;
    let ppp = ctx.pixels_per_point();
    let render_scale = zoom * ppp;
    let total_pages = app.tab().doc.pages.len();

    let (page_rects_local, total_w, total_h, content_w, content_h) =
        compute_page_layout(&app.tab().doc.pages, zoom, layout, avail);

    ui.painter().rect_filled(outer_rect, 0.0, pal.canvas_bg);

    let mut scroll = egui::ScrollArea::both()
        .id_salt(("main_canvas_scroll", tab_id))
        .auto_shrink([false, false])
        .scroll_source(egui::scroll_area::ScrollSource {
            drag: egui::scroll_area::DragScroll::Never,
            ..egui::scroll_area::ScrollSource::ALL
        });

    let current_scroll_offset = app.tab().last_scroll_offset;
    let just_scrolled = app.tab_mut().scroll_to_page.take();
    let content_size = egui::vec2(content_w, content_h);
    let can_pan_x = content_w > (avail.x - 18.0).max(0.0);
    let can_pan_y = content_h > (avail.y - 18.0).max(0.0);
    let mut zoom_anchored = false;

    if let Some(target_idx) = just_scrolled {
        if let Some(tr_rect) = page_rects_local.get(target_idx) {
            scroll = scroll
                .horizontal_scroll_offset((tr_rect.left() - 12.0).max(0.0))
                .vertical_scroll_offset((tr_rect.top() - 12.0).max(0.0));
        }
    } else if (zoom - prev_zoom).abs() > 1e-4 && prev_zoom > 0.01 && !page_rects_local.is_empty() {
        // Keep the current page/point pinned under the cursor (Ctrl+Wheel) or viewport center!
        let (old_rects, _, _, _, _) =
            compute_page_layout(&app.tab().doc.pages, prev_zoom, layout, avail);
        let anchor_vp = wheel_anchor_vp.unwrap_or(avail * 0.5);
        let old_anchor_local = (current_scroll_offset + anchor_vp).to_pos2();
        let mut anchor_idx = app.tab().current_page.min(old_rects.len() - 1);
        for (i, r) in old_rects.iter().enumerate() {
            if r.expand(PAGE_GAP * 0.5).contains(old_anchor_local) {
                anchor_idx = i;
                break;
            }
        }
        let old_r = old_rects[anchor_idx];
        let new_r = page_rects_local[anchor_idx];
        let u = (old_anchor_local.x - old_r.min.x) / prev_zoom;
        let v = (old_anchor_local.y - old_r.min.y) / prev_zoom;
        let new_anchor_local = egui::vec2(new_r.min.x + u * zoom, new_r.min.y + v * zoom);
        let mut next = (new_anchor_local - anchor_vp).max(Vec2::ZERO);
        if !can_pan_x {
            next.x = 0.0;
        }
        if !can_pan_y {
            next.y = 0.0;
        }
        scroll = scroll
            .horizontal_scroll_offset(next.x)
            .vertical_scroll_offset(next.y);
        zoom_anchored = true;
    } else if matches!(app.tab().drag, Some(ActiveDrag::Pan { .. }))
        && !app.input.is_stylus_eraser()
        && !ui.input(|i| i.pointer.button_down(egui::PointerButton::Secondary))
    {
        let raw_delta = ui.input(|i| i.pointer.delta());
        let delta = filter_pan_delta(raw_delta, content_size, avail);
        let mut next = (current_scroll_offset - delta).max(Vec2::ZERO);
        if !can_pan_x {
            next.x = 0.0;
        }
        if !can_pan_y {
            next.y = 0.0;
        }
        scroll = scroll
            .horizontal_scroll_offset(next.x)
            .vertical_scroll_offset(next.y);
    } else if let Some(offset) = app.tab_mut().pending_scroll_offset.take() {
        scroll = scroll
            .horizontal_scroll_offset(if can_pan_x { offset.x.max(0.0) } else { 0.0 })
            .vertical_scroll_offset(if can_pan_y { offset.y.max(0.0) } else { 0.0 });
    }
    app.tab_mut().last_zoom = zoom;

    // Prune expired laser points (> 2s)
    let now = Instant::now();
    app.laser_trails.retain_mut(|trail| {
        trail
            .points
            .retain(|pt| now.duration_since(pt.time).as_secs_f32() < LASER_DURATION_SECS);
        !trail.points.is_empty()
    });
    if !app.laser_trails.is_empty() {
        ctx.request_repaint();
    }

    let mut best_page = app.tab().current_page.min(total_pages.saturating_sub(1));
    let scroll_out = scroll.show(ui, |ui| {
        let (canvas_rect, _) = ui.allocate_exact_size(egui::vec2(total_w, total_h), Sense::hover());
        let vp = ui.clip_rect();

        // Compute page at viewport center
        let vp_center = vp.center() - canvas_rect.min.to_vec2();
        let mut best_dist = f32::INFINITY;
        for (idx, r) in page_rects_local.iter().enumerate() {
            if r.expand(PAGE_GAP * 0.5).contains(vp_center) {
                best_page = idx;
                break;
            }
            let d = (r.center() - vp_center).length_sq();
            if d < best_dist {
                best_dist = d;
                best_page = idx;
            }
        }

        let mut finish_text_edit = false;
        let mut pending_new_page = false;

        for idx in 0..total_pages {
            let page_id = app.tab().doc.pages[idx].id;
            let local_r = page_rects_local[idx];
            let snap = |v: f32| (v * ppp).round() / ppp;
            let px = snap(canvas_rect.left() + local_r.min.x);
            let py = snap(canvas_rect.top() + local_r.min.y);
            let page_rect = ERect::from_min_size(
                Pos2::new(px, py),
                egui::vec2(snap(local_r.width()), snap(local_r.height())),
            );

            if !page_rect.intersects(vp.expand(200.0)) {
                continue;
            }

            let shadow_rect = page_rect.translate(egui::vec2(3.0, 4.0));
            ui.painter()
                .rect_filled(shadow_rect, 1.0, Color32::from_black_alpha(65));

            let (tex, resolved_pdf) = {
                let active_idx = app.active_tab;
                let doc_ref = &app.tabs[active_idx].doc;
                let page_ref = &doc_ref.pages[idx];
                let pdf_path = crate::pdf_bg::resolve_pdf_path(doc_ref, page_ref);
                let t = app.cache.get_or_render(
                    ctx,
                    tab_id,
                    page_ref,
                    render_scale,
                    pdf_path.as_deref(),
                    night_pdf,
                );
                (t, pdf_path)
            };
            if let Some(t) = tex {
                ui.painter().image(
                    t.id(),
                    page_rect,
                    ERect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                ui.painter().rect_filled(page_rect, 0.0, Color32::WHITE);
            }

            // Missing PDF / image background indicator
            match &app.tab().doc.pages[idx].background {
                Background::Pdf {
                    page_no, filename, ..
                } if resolved_pdf.is_none() => {
                    let msg = format!(
                        "{} {}): {}",
                        tr.pdf_missing_prefix,
                        page_no,
                        filename.as_deref().unwrap_or("?")
                    );
                    ui.painter().text(
                        page_rect.left_top() + egui::vec2(20.0, 20.0),
                        Align2::LEFT_TOP,
                        msg,
                        FontId::proportional(13.0 * zoom.clamp(0.7, 1.5)),
                        Color32::from_rgb(180, 60, 60),
                    );
                }
                Background::Image { filename, .. } => {
                    ui.painter().text(
                        page_rect.left_top() + egui::vec2(20.0, 20.0),
                        Align2::LEFT_TOP,
                        format!("{} ({filename})", tr.img_bg_prefix),
                        FontId::proportional(13.0 * zoom.clamp(0.7, 1.5)),
                        Color32::from_rgb(100, 105, 118),
                    );
                }
                _ => {}
            }

            // Crisp vector text elements overlay
            for layer in &app.tab().doc.pages[idx].layers {
                if !layer.visible {
                    continue;
                }
                for elem in &layer.elements {
                    if let Element::Text(t) = elem {
                        let pos = Pos2::new(
                            page_rect.left() + t.x as f32 * zoom,
                            page_rect.top() + t.y as f32 * zoom,
                        );
                        ui.painter().text(
                            pos,
                            Align2::LEFT_TOP,
                            &t.text,
                            FontId::proportional((t.size as f32 * zoom).max(4.0)),
                            t.color.to_egui(),
                        );
                    }
                }
            }

            ui.painter().rect_stroke(
                page_rect,
                0.0,
                EStroke::new(0.8, pal.page_border),
                StrokeKind::Outside,
            );

            let page_sense = if app.input.is_stylus_eraser()
                || !matches!(
                    app.settings.tools.active,
                    ToolKind::Text | ToolKind::SelectObject
                )
            {
                Sense::drag()
            } else {
                Sense::click_and_drag()
            };
            let resp = ui.interact(
                page_rect.expand(36.0),
                ui.scope_id().with(("page_interact", tab_id, page_id)),
                page_sense,
            );

            let to_page = |p: Pos2| -> (f64, f64) {
                (
                    ((p.x - page_rect.left()) / zoom) as f64,
                    ((p.y - page_rect.top()) / zoom) as f64,
                )
            };
            let to_screen = |x: f64, y: f64| -> Pos2 {
                Pos2::new(
                    page_rect.left() + x as f32 * zoom,
                    page_rect.top() + y as f32 * zoom,
                )
            };

            // Selection bounding box + resize & rotate handles
            let sel_bbox_opt = if idx == app.tab().current_page && !app.tab().selected_indices.is_empty() {
                let tab = app.tab();
                selection_union_bbox(&tab.doc.pages[idx], &tab.selected_indices)
            } else {
                None
            };
            let sel_screen_rect_opt = sel_bbox_opt.map(|u| {
                ERect::from_min_max(
                    to_screen(u.min_x - 3.0, u.min_y - 3.0),
                    to_screen(u.max_x + 3.0, u.max_y + 3.0),
                )
            });

            if let Some(r) = sel_screen_rect_opt {
                ui.painter().rect_stroke(
                    r,
                    2.0,
                    EStroke::new(1.5, pal.neon_highlight),
                    StrokeKind::Outside,
                );
                let (corners, rot_pos) = selection_handles_screen(r);
                // Stem + rotate handle
                let top_mid = Pos2::new(r.center().x, r.top());
                ui.painter()
                    .line_segment([top_mid, rot_pos], EStroke::new(1.2, pal.neon_highlight));
                ui.painter().circle_filled(rot_pos, 5.5, Color32::WHITE);
                ui.painter()
                    .circle_stroke(rot_pos, 5.5, EStroke::new(1.5, pal.accent));
                // Corner resize squares
                for (cp, _, _) in corners {
                    let hr = ERect::from_center_size(cp, egui::vec2(8.0, 8.0));
                    ui.painter().rect_filled(hr, 1.5, Color32::WHITE);
                    ui.painter()
                        .rect_stroke(hr, 1.5, EStroke::new(1.5, pal.accent), StrokeKind::Inside);
                }
            }

            // Inline Text editor
            if let Some(te) = &mut app.tab_mut().editing_text {
                if te.page_idx == idx {
                    let tpos = to_screen(te.x, te.y);
                    let area_rect =
                        ERect::from_min_size(tpos, egui::vec2(260.0 * zoom.max(0.8), 90.0));
                    egui::Area::new(ui.scope_id().with("inline_text_editor"))
                        .fixed_pos(area_rect.min)
                        .show(ctx, |ui| {
                            let resp = ui.add(
                                egui::TextEdit::multiline(&mut te.content)
                                    .desired_width(240.0 * zoom.max(0.8))
                                    .desired_rows(2)
                                    .font(FontId::proportional((te.size as f32 * zoom).max(10.0))),
                            );
                            resp.request_focus();
                            ui.horizontal(|ui| {
                                if ui.small_button(tr.ok).clicked() {
                                    finish_text_edit = true;
                                }
                                if ui.small_button(tr.cancel).clicked() {
                                    te.content.clear();
                                    finish_text_edit = true;
                                }
                            });
                        });
                }
            }

            if resp.hovered() {
                let eraser_visual = app.settings.tools.active == ToolKind::Eraser
                    || app.input.is_stylus_eraser();
                let cursor = if eraser_visual {
                    egui::CursorIcon::None
                } else {
                    match app.settings.tools.active {
                        ToolKind::Hand => egui::CursorIcon::Grab,
                        ToolKind::Text => egui::CursorIcon::Text,
                        ToolKind::VerticalSpace => egui::CursorIcon::ResizeVertical,
                        ToolKind::SelectObject => egui::CursorIcon::Default,
                        ToolKind::Laser => egui::CursorIcon::PointingHand,
                        _ => egui::CursorIcon::Crosshair,
                    }
                };
                ctx.set_cursor_icon(cursor);

                if eraser_visual {
                    if let Some(pos) = resp.hover_pos() {
                        let rad = (app.settings.tools.eraser_size.eraser_width() * 0.5 * zoom as f64)
                            .max(4.0) as f32;
                        ui.painter().circle_stroke(
                            pos,
                            rad + 0.8,
                            EStroke::new(1.5, Color32::WHITE),
                        );
                        ui.painter().circle_stroke(
                            pos,
                            rad,
                            EStroke::new(1.2, Color32::from_gray(40)),
                        );
                    }
                } else if app.settings.tools.active == ToolKind::Laser {
                    if let Some(pos) = resp.hover_pos() {
                        ui.painter().circle_filled(
                            pos,
                            8.0,
                            Color32::from_rgba_unmultiplied(0xff, 0x2a, 0x4b, 90),
                        );
                        ui.painter().circle_filled(pos, 3.2, Color32::from_rgb(0xff, 0x5c, 0x77));
                        ui.painter().circle_filled(pos, 1.5, Color32::WHITE);
                    }
                }
            }

            // Click for Text & SelectObject
            if resp.clicked() {
                if let Some(p) = resp.interact_pointer_pos() {
                    if page_rect.contains(p) {
                        let (px_pt, py_pt) = to_page(p);
                        if app.tab().current_page != idx {
                            let tab = app.tab_mut();
                            tab.current_page = idx;
                            tab.selected_indices.clear();
                        }
                        match app.settings.tools.active {
                            ToolKind::Text => {
                                if app.tab().editing_text.is_some() {
                                    finish_text_edit = true;
                                } else {
                                    let color = app.settings.tools.text_color;
                                    let size = app.settings.tools.text_size;
                                    let font = app.settings.tools.text_font.clone();
                                    app.tab_mut().editing_text = Some(TextEditState {
                                        page_idx: idx,
                                        x: px_pt,
                                        y: py_pt,
                                        content: String::new(),
                                        color,
                                        size,
                                        font,
                                    });
                                }
                            }
                            ToolKind::SelectObject => {
                                let tab = app.tab_mut();
                                let page = &tab.doc.pages[idx];
                                tab.selected_indices.clear();
                                if let Some(layer) = page.layers.get(page.active_layer) {
                                    for (ei, elem) in layer.elements.iter().enumerate().rev() {
                                        if hit_test_element(elem, px_pt, py_pt, 6.0 / zoom as f64) {
                                            tab.selected_indices.push(ei);
                                            break;
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }

            // Drag start
            if resp.drag_started() {
                if let Some(p) = resp.interact_pointer_pos() {
                    let (mut px_pt, mut py_pt) = to_page(p);
                    let tool = app.settings.tools.active;
                    let middle_btn =
                        ui.input(|i| i.pointer.button_down(egui::PointerButton::Middle));
                    let right_btn =
                        ui.input(|i| i.pointer.button_down(egui::PointerButton::Secondary));
                    let shift_held = ui.input(|i| i.modifiers.shift);
                    let stylus_eraser = app.input.is_stylus_eraser();

                    // Check virtual ruler interaction first (on current page)
                    let mut handled_ruler = false;
                    if app.ruler.visible && idx == app.tab().current_page && !stylus_eraser && !right_btn && !middle_btn {
                        let (rhx, rhy) = app.ruler.rotate_handle();
                        let rh_screen = to_screen(rhx, rhy);
                        if p.distance(rh_screen) <= 12.0 {
                            app.tab_mut().drag = Some(ActiveDrag::RotateRuler {
                                pivot: (app.ruler.center_x, app.ruler.center_y),
                            });
                            handled_ruler = true;
                        } else if app.ruler.contains_point(px_pt, py_pt)
                            && app.ruler.snap_to_top_edge(px_pt, py_pt, 10.0).is_none()
                        {
                            app.tab_mut().drag = Some(ActiveDrag::MoveRuler {
                                last_pt: (px_pt, py_pt),
                            });
                            handled_ruler = true;
                        }
                    }

                    // Check selection resize/rotate handles (before normal drag)
                    let mut handled_sel_handle = false;
                    if !handled_ruler && !stylus_eraser && !right_btn && !middle_btn {
                        if let (Some(u), Some(sr)) = (sel_bbox_opt, sel_screen_rect_opt) {
                            let (corners, rot_pos) = selection_handles_screen(sr);
                            if p.distance(rot_pos) <= 10.0 {
                                let cx = (u.min_x + u.max_x) * 0.5;
                                let cy = (u.min_y + u.max_y) * 0.5;
                                let start_angle = (py_pt - cy).atan2(px_pt - cx);
                                let tab = app.tab_mut();
                                let li = tab.doc.pages[idx].active_layer;
                                let before = tab.doc.pages[idx].layers[li].elements.clone();
                                tab.drag = Some(ActiveDrag::RotateSelection {
                                    page_idx: idx,
                                    layer_idx: li,
                                    center: (cx, cy),
                                    start_angle,
                                    before,
                                });
                                handled_sel_handle = true;
                            } else {
                                for (cp, mask, anchor_norm) in corners {
                                    if p.distance(cp) <= 9.0 {
                                        let ax = u.min_x + anchor_norm.0 * u.width();
                                        let ay = u.min_y + anchor_norm.1 * u.height();
                                        let tab = app.tab_mut();
                                        let li = tab.doc.pages[idx].active_layer;
                                        let before = tab.doc.pages[idx].layers[li].elements.clone();
                                        let has_image = tab.selected_indices.iter().any(|&ei| {
                                            matches!(
                                                tab.doc.pages[idx].layers[li].elements.get(ei),
                                                Some(Element::Image(_))
                                            )
                                        });
                                        tab.drag = Some(ActiveDrag::ResizeSelection {
                                            page_idx: idx,
                                            layer_idx: li,
                                            anchor: (ax, ay),
                                            orig_bbox: u,
                                            before,
                                            corner_mask: mask,
                                            keep_aspect: has_image || shift_held,
                                        });
                                        handled_sel_handle = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }

                    if !handled_ruler && !handled_sel_handle && page_rect.contains(p) {
                        if app.tab().current_page != idx {
                            let tab = app.tab_mut();
                            tab.current_page = idx;
                            tab.selected_indices.clear();
                        }

                        if should_erase_drag(tool, stylus_eraser, right_btn, middle_btn) {
                            let layer_idx = {
                                let tab = app.tab_mut();
                                let page = &tab.doc.pages[idx];
                                let li = page.active_layer;
                                let before = page
                                    .layers
                                    .get(li)
                                    .map(|l| l.elements.clone())
                                    .unwrap_or_default();
                                tab.drag = Some(ActiveDrag::Erase {
                                    page_idx: idx,
                                    layer_idx: li,
                                    before,
                                    modified: false,
                                    whiteout_pts: vec![Point::new(px_pt, py_pt, None)],
                                });
                                li
                            };
                            app.apply_eraser_at(idx, layer_idx, px_pt, py_pt);
                        } else if should_pan_drag(tool, stylus_eraser, right_btn, middle_btn) {
                            app.tab_mut().drag = Some(ActiveDrag::Pan { last_pos: p });
                        } else if tool == ToolKind::Laser {
                            app.laser_trails.push(LaserTrail {
                                points: vec![LaserPoint {
                                    page_idx: idx,
                                    x: px_pt,
                                    y: py_pt,
                                    time: Instant::now(),
                                }],
                            });
                            app.tab_mut().drag = Some(ActiveDrag::Laser { page_idx: idx });
                        } else if tool == ToolKind::Pen || tool == ToolKind::Highlighter {
                            if let Some((sx, sy)) = app.ruler.snap_to_top_edge(px_pt, py_pt, 14.0) {
                                px_pt = sx;
                                py_pt = sy;
                            }
                            let dt = app.settings.tools.drawing_type;
                            if dt == DrawingType::Default || dt == DrawingType::Spline {
                                let base_w = if tool == ToolKind::Highlighter {
                                    app.settings.tools.highlighter_size.highlighter_width()
                                } else {
                                    app.settings.tools.pen_size.pen_width()
                                };
                                let pr = if tool == ToolKind::Pen && app.input.has_seen_force {
                                    Some(base_w * app.input.effective_pressure())
                                } else {
                                    None
                                };
                                app.tab_mut().drag = Some(ActiveDrag::Draw {
                                    page_idx: idx,
                                    points: vec![Point::new(px_pt, py_pt, pr)],
                                    tool: if tool == ToolKind::Highlighter {
                                        StrokeTool::Highlighter
                                    } else {
                                        StrokeTool::Pen
                                    },
                                });
                            } else {
                                let (sx, sy) = app.settings.tools.snap_point(px_pt, py_pt);
                                app.tab_mut().drag = Some(ActiveDrag::Shape {
                                    page_idx: idx,
                                    kind: dt,
                                    start: (sx, sy),
                                    end: (sx, sy),
                                    tool: if tool == ToolKind::Highlighter {
                                        StrokeTool::Highlighter
                                    } else {
                                        StrokeTool::Pen
                                    },
                                });
                            }
                        } else if tool == ToolKind::SelectRect || tool == ToolKind::SelectRegion {
                            let in_sel = !app.tab().selected_indices.is_empty()
                                && app.point_in_selection_bbox(idx, px_pt, py_pt);
                            let tab = app.tab_mut();
                            if in_sel {
                                let layer_idx = tab.doc.pages[idx].active_layer;
                                let before = tab.doc.pages[idx].layers[layer_idx].elements.clone();
                                tab.drag = Some(ActiveDrag::MoveSelection {
                                    page_idx: idx,
                                    layer_idx,
                                    last: (px_pt, py_pt),
                                    before,
                                });
                            } else if tool == ToolKind::SelectRect {
                                tab.selected_indices.clear();
                                tab.drag = Some(ActiveDrag::SelectRect {
                                    page_idx: idx,
                                    start: (px_pt, py_pt),
                                    end: (px_pt, py_pt),
                                });
                            } else {
                                tab.selected_indices.clear();
                                tab.drag = Some(ActiveDrag::SelectLasso {
                                    page_idx: idx,
                                    points: vec![(px_pt, py_pt)],
                                });
                            }
                        } else if tool == ToolKind::SelectObject {
                            let in_sel = !app.tab().selected_indices.is_empty()
                                && app.point_in_selection_bbox(idx, px_pt, py_pt);
                            if in_sel {
                                let tab = app.tab_mut();
                                let layer_idx = tab.doc.pages[idx].active_layer;
                                let before = tab.doc.pages[idx].layers[layer_idx].elements.clone();
                                tab.drag = Some(ActiveDrag::MoveSelection {
                                    page_idx: idx,
                                    layer_idx,
                                    last: (px_pt, py_pt),
                                    before,
                                });
                            }
                        } else if tool == ToolKind::VerticalSpace {
                            let tab = app.tab_mut();
                            let layer_idx = tab.doc.pages[idx].active_layer;
                            let before = tab.doc.pages[idx].layers[layer_idx].elements.clone();
                            tab.drag = Some(ActiveDrag::VerticalSpace {
                                page_idx: idx,
                                layer_idx,
                                y_start: py_pt,
                                y_cur: py_pt,
                                before,
                            });
                        }
                    }
                }
            }

            // Drag update
            if resp.dragged() {
                if let Some(p) = resp.interact_pointer_pos() {
                    let (mut px_pt, mut py_pt) = to_page(p);
                    let mut erase_call: Option<usize> = None;
                    let mut add_laser_pt = false;
                    let active_idx = app.active_tab;
                    let has_seen_force = app.input.has_seen_force;
                    let eff_press = app.input.effective_pressure();
                    let hl_w = app.settings.tools.highlighter_size.highlighter_width();
                    let pen_w = app.settings.tools.pen_size.pen_width();
                    let tools_ref = &app.settings.tools;
                    let smoothing = app.settings.stroke_smoothing;
                    let ruler_copy = app.ruler;
                    let eraser_override = app.input.is_stylus_eraser()
                        || ui.input(|i| i.pointer.button_down(egui::PointerButton::Secondary));
                    let tab = &mut app.tabs[active_idx];

                    match &mut tab.drag {
                        Some(ActiveDrag::Draw {
                            page_idx,
                            points,
                            tool,
                        }) if *page_idx == idx => {
                            if let Some((sx, sy)) = ruler_copy.snap_to_top_edge(px_pt, py_pt, 14.0) {
                                px_pt = sx;
                                py_pt = sy;
                            }
                            let base_w = if *tool == StrokeTool::Highlighter {
                                hl_w
                            } else {
                                pen_w
                            };
                            let pr = if *tool == StrokeTool::Pen && has_seen_force {
                                Some(base_w * eff_press)
                            } else {
                                None
                            };
                            let push = points
                                .last()
                                .is_none_or(|l| (l.x - px_pt).hypot(l.y - py_pt) >= 0.4);
                            if push {
                                let raw = Point::new(px_pt, py_pt, pr);
                                let next_pt = if smoothing > 0.01 && ruler_copy.snap_to_top_edge(px_pt, py_pt, 1.0).is_none() {
                                    if let Some(&prev) = points.last() {
                                        shape_rec::smooth_point_ema(prev, raw, smoothing)
                                    } else {
                                        raw
                                    }
                                } else {
                                    raw
                                };
                                points.push(next_pt);
                            }
                        }
                        Some(ActiveDrag::Shape {
                            page_idx,
                            start,
                            end,
                            kind,
                            ..
                        }) if *page_idx == idx => {
                            *end = if matches!(
                                kind,
                                DrawingType::Line | DrawingType::Arrow | DrawingType::DoubleArrow
                            ) {
                                tools_ref.snap_line_end(start.0, start.1, px_pt, py_pt)
                            } else {
                                tools_ref.snap_point(px_pt, py_pt)
                            };
                        }
                        Some(ActiveDrag::Erase {
                            page_idx,
                            layer_idx,
                            whiteout_pts,
                            ..
                        }) if *page_idx == idx => {
                            whiteout_pts.push(Point::new(px_pt, py_pt, None));
                            erase_call = Some(*layer_idx);
                        }
                        Some(ActiveDrag::SelectRect { page_idx, end, .. }) if *page_idx == idx => {
                            *end = (px_pt, py_pt);
                        }
                        Some(ActiveDrag::SelectLasso { page_idx, points }) if *page_idx == idx => {
                            if points
                                .last()
                                .is_none_or(|l| (l.0 - px_pt).hypot(l.1 - py_pt) >= 2.0)
                            {
                                points.push((px_pt, py_pt));
                            }
                        }
                        Some(ActiveDrag::MoveSelection {
                            page_idx,
                            layer_idx,
                            last,
                            ..
                        }) if *page_idx == idx => {
                            let dx = px_pt - last.0;
                            let dy = py_pt - last.1;
                            *last = (px_pt, py_pt);
                            if let Some(page) = tab.doc.pages.get_mut(idx) {
                                if let Some(layer) = page.layers.get_mut(*layer_idx) {
                                    for &ei in &tab.selected_indices {
                                        if let Some(el) = layer.elements.get_mut(ei) {
                                            el.translate(dx, dy);
                                        }
                                    }
                                    page.mark_dirty();
                                }
                            }
                        }
                        Some(ActiveDrag::ResizeSelection {
                            page_idx,
                            layer_idx,
                            anchor,
                            orig_bbox,
                            before,
                            corner_mask,
                            keep_aspect,
                        }) if *page_idx == idx => {
                            let ow = orig_bbox.width().max(8.0);
                            let oh = orig_bbox.height().max(8.0);
                            let mut sx = ((px_pt - anchor.0) * corner_mask.0 as f64) / ow;
                            let mut sy = ((py_pt - anchor.1) * corner_mask.1 as f64) / oh;
                            sx = sx.max(0.1);
                            sy = sy.max(0.1);
                            if *keep_aspect {
                                let uni = sx.max(sy);
                                sx = uni;
                                sy = uni;
                            }
                            if let Some(page) = tab.doc.pages.get_mut(idx) {
                                if let Some(layer) = page.layers.get_mut(*layer_idx) {
                                    layer.elements = before.clone();
                                    for &ei in &tab.selected_indices {
                                        if let Some(el) = layer.elements.get_mut(ei) {
                                            el.scale_around(anchor.0, anchor.1, sx, sy);
                                        }
                                    }
                                    page.mark_dirty();
                                }
                            }
                        }
                        Some(ActiveDrag::RotateSelection {
                            page_idx,
                            layer_idx,
                            center,
                            start_angle,
                            before,
                        }) if *page_idx == idx => {
                            let cur_angle = (py_pt - center.1).atan2(px_pt - center.0);
                            let delta_angle = cur_angle - *start_angle;
                            if let Some(page) = tab.doc.pages.get_mut(idx) {
                                if let Some(layer) = page.layers.get_mut(*layer_idx) {
                                    layer.elements = before.clone();
                                    for &ei in &tab.selected_indices {
                                        if let Some(el) = layer.elements.get_mut(ei) {
                                            el.rotate_around(center.0, center.1, delta_angle);
                                        }
                                    }
                                    page.mark_dirty();
                                }
                            }
                        }
                        Some(ActiveDrag::VerticalSpace {
                            page_idx,
                            layer_idx,
                            y_start,
                            y_cur,
                            before,
                        }) if *page_idx == idx => {
                            *y_cur = py_pt;
                            let dy = *y_cur - *y_start;
                            if let Some(page) = tab.doc.pages.get_mut(idx) {
                                if let Some(layer) = page.layers.get_mut(*layer_idx) {
                                    layer.elements = before.clone();
                                    for el in &mut layer.elements {
                                        if let Some(b) = el.bbox() {
                                            if b.min_y >= *y_start {
                                                el.translate(0.0, dy);
                                            }
                                        }
                                    }
                                    page.mark_dirty();
                                }
                            }
                        }
                        Some(ActiveDrag::Pan { last_pos }) => {
                            if eraser_override {
                                let page = &tab.doc.pages[idx];
                                let li = page.active_layer;
                                let before = page
                                    .layers
                                    .get(li)
                                    .map(|l| l.elements.clone())
                                    .unwrap_or_default();
                                tab.drag = Some(ActiveDrag::Erase {
                                    page_idx: idx,
                                    layer_idx: li,
                                    before,
                                    modified: false,
                                    whiteout_pts: vec![Point::new(px_pt, py_pt, None)],
                                });
                                erase_call = Some(li);
                            } else {
                                *last_pos = p;
                            }
                        }
                        Some(ActiveDrag::Laser { page_idx }) if *page_idx == idx => {
                            add_laser_pt = true;
                        }
                        Some(ActiveDrag::MoveRuler { last_pt }) => {
                            let dx = px_pt - last_pt.0;
                            let dy = py_pt - last_pt.1;
                            *last_pt = (px_pt, py_pt);
                            app.ruler.center_x += dx;
                            app.ruler.center_y += dy;
                        }
                        Some(ActiveDrag::RotateRuler { pivot }) => {
                            let mut ang = (py_pt - pivot.1).atan2(px_pt - pivot.0);
                            let step = 15.0_f64.to_radians();
                            let nearest = (ang / step).round() * step;
                            if (ang - nearest).abs() <= 2.5_f64.to_radians() {
                                ang = nearest;
                            }
                            app.ruler.angle_rad = ang;
                        }
                        _ => {}
                    }
                    if add_laser_pt {
                        if let Some(trail) = app.laser_trails.last_mut() {
                            trail.points.push(LaserPoint {
                                page_idx: idx,
                                x: px_pt,
                                y: py_pt,
                                time: Instant::now(),
                            });
                        }
                    }
                    if let Some(li) = erase_call {
                        app.apply_eraser_at(idx, li, px_pt, py_pt);
                    }
                }
            }

            // Live overlay previews
            match &app.tab().drag {
                Some(ActiveDrag::Draw {
                    page_idx,
                    points,
                    tool,
                }) if *page_idx == idx && !points.is_empty() => {
                    let is_hl = *tool == StrokeTool::Highlighter;
                    let col = if is_hl {
                        app.settings.tools.highlighter_color.with_alpha(0x7f).to_egui()
                    } else {
                        app.settings.tools.pen_color.to_egui()
                    };
                    let base_w = if is_hl {
                        app.settings.tools.highlighter_size.highlighter_width()
                    } else {
                        app.settings.tools.pen_size.pen_width()
                    };
                    if points.len() == 1 {
                        let p0 = points[0];
                        let w = p0.pressure.unwrap_or(base_w) as f32 * zoom;
                        ui.painter()
                            .circle_filled(to_screen(p0.x, p0.y), (w * 0.5).max(0.6), col);
                    } else {
                        let p0 = points[0];
                        let w0 = p0.pressure.unwrap_or(base_w) as f32 * zoom;
                        ui.painter()
                            .circle_filled(to_screen(p0.x, p0.y), (w0 * 0.5).max(0.6), col);
                        for pair in points.windows(2) {
                            let w = pair[0].pressure.unwrap_or(base_w) as f32 * zoom;
                            ui.painter().line_segment(
                                [
                                    to_screen(pair[0].x, pair[0].y),
                                    to_screen(pair[1].x, pair[1].y),
                                ],
                                EStroke::new(w.max(0.6), col),
                            );
                        }
                    }
                }
                Some(ActiveDrag::Shape {
                    page_idx,
                    kind,
                    start,
                    end,
                    tool,
                }) if *page_idx == idx => {
                    let pts = build_shape_points(*kind, start.0, start.1, end.0, end.1);
                    let col = if *tool == StrokeTool::Highlighter {
                        app.settings.tools.highlighter_color.with_alpha(0x7f).to_egui()
                    } else {
                        app.settings.tools.pen_color.to_egui()
                    };
                    let w = (if *tool == StrokeTool::Highlighter {
                        app.settings.tools.highlighter_size.highlighter_width()
                    } else {
                        app.settings.tools.pen_size.pen_width()
                    }) as f32
                        * zoom;
                    let screen_pts: Vec<Pos2> = pts.iter().map(|p| to_screen(p.x, p.y)).collect();
                    ui.painter()
                        .add(egui::Shape::line(screen_pts, EStroke::new(w.max(0.8), col)));
                }
                Some(ActiveDrag::SelectRect {
                    page_idx,
                    start,
                    end,
                }) if *page_idx == idx => {
                    let r =
                        ERect::from_two_pos(to_screen(start.0, start.1), to_screen(end.0, end.1));
                    ui.painter().rect_filled(r, 0.0, pal.selection_fill);
                    ui.painter().rect_stroke(
                        r,
                        0.0,
                        EStroke::new(1.2, pal.neon_highlight),
                        StrokeKind::Inside,
                    );
                }
                Some(ActiveDrag::SelectLasso { page_idx, points })
                    if *page_idx == idx && points.len() >= 2 =>
                {
                    let sp: Vec<Pos2> = points.iter().map(|(x, y)| to_screen(*x, *y)).collect();
                    ui.painter().add(egui::Shape::line(
                        sp,
                        EStroke::new(1.2, pal.neon_highlight),
                    ));
                }
                Some(ActiveDrag::VerticalSpace {
                    page_idx,
                    y_start,
                    y_cur,
                    ..
                }) if *page_idx == idx => {
                    let y0 = to_screen(0.0, *y_start).y;
                    let y1 = to_screen(0.0, *y_cur).y;
                    ui.painter().line_segment(
                        [Pos2::new(page_rect.left(), y0), Pos2::new(page_rect.right(), y0)],
                        EStroke::new(1.0, pal.badge_color),
                    );
                    ui.painter().line_segment(
                        [Pos2::new(page_rect.left(), y1), Pos2::new(page_rect.right(), y1)],
                        EStroke::new(1.5, pal.neon_highlight),
                    );
                }
                _ => {}
            }

            // Virtual ruler overlay (on current page)
            if app.ruler.visible && idx == app.tab().current_page {
                let (sin, cos) = app.ruler.angle_rad.sin_cos();
                let hl = app.ruler.length * 0.5;
                let hh = 17.0;
                let pt = |lx: f64, ly: f64| -> Pos2 {
                    to_screen(
                        app.ruler.center_x + lx * cos - ly * sin,
                        app.ruler.center_y + lx * sin + ly * cos,
                    )
                };
                let poly = vec![pt(-hl, -hh), pt(hl, -hh), pt(hl, hh), pt(-hl, hh)];
                ui.painter().add(egui::Shape::convex_polygon(
                    poly.clone(),
                    Color32::from_rgba_unmultiplied(30, 36, 48, 175),
                    EStroke::new(1.4, pal.accent_stroke),
                ));
                // Top edge highlight
                ui.painter()
                    .line_segment([poly[0], poly[1]], EStroke::new(2.0, pal.badge_color));
                // Centimeter ticks along top edge (1 cm = 28.35 pt)
                let cm = 28.346_457;
                let n_ticks = (app.ruler.length / cm).floor() as i32;
                for t in 0..=n_ticks {
                    let lx = -hl + t as f64 * cm;
                    ui.painter()
                        .line_segment([pt(lx, -hh), pt(lx, -hh + 8.0)], EStroke::new(1.0, Color32::WHITE));
                }
                let deg = app.ruler.angle_rad.to_degrees().round() as i32;
                ui.painter().text(
                    to_screen(app.ruler.center_x, app.ruler.center_y + 3.0),
                    Align2::CENTER_CENTER,
                    format!("{deg}°"),
                    FontId::proportional(11.0),
                    Color32::WHITE,
                );
                // Rotation handle
                let (rhx, rhy) = app.ruler.rotate_handle();
                let rh_s = to_screen(rhx, rhy);
                ui.painter().circle_filled(rh_s, 7.0, pal.accent);
                ui.painter()
                    .circle_stroke(rh_s, 7.0, EStroke::new(1.5, Color32::WHITE));
            }

            // Laser pointer fading trails overlay
            let now = Instant::now();
            for trail in &app.laser_trails {
                for pair in trail.points.windows(2) {
                    if pair[0].page_idx == idx && pair[1].page_idx == idx {
                        let age = now.duration_since(pair[1].time).as_secs_f32();
                        let alpha = (1.0 - age / LASER_DURATION_SECS).clamp(0.0, 1.0);
                        if alpha > 0.02 {
                            let a_outer = (alpha * 150.0) as u8;
                            let a_inner = (alpha * 255.0) as u8;
                            let p0 = to_screen(pair[0].x, pair[0].y);
                            let p1 = to_screen(pair[1].x, pair[1].y);
                            ui.painter().line_segment(
                                [p0, p1],
                                EStroke::new(
                                    7.0 * alpha.max(0.4),
                                    Color32::from_rgba_unmultiplied(0xff, 0x2a, 0x4b, a_outer),
                                ),
                            );
                            ui.painter().line_segment(
                                [p0, p1],
                                EStroke::new(
                                    2.4,
                                    Color32::from_rgba_unmultiplied(0xff, 0xf0, 0xf3, a_inner),
                                ),
                            );
                        }
                    }
                }
            }

            // Drag end (commit)
            if resp.drag_stopped() {
                if let Some(drag) = app.tab_mut().drag.take() {
                    match drag {
                        ActiveDrag::Draw {
                            page_idx,
                            mut points,
                            tool,
                        } => {
                            if !points.is_empty() {
                                if points.len() == 1 {
                                    let mut p1 = points[0];
                                    p1.pressure = None;
                                    points.push(p1);
                                } else {
                                    let on_ruler = app.ruler.visible
                                        && points.iter().all(|p| {
                                            app.ruler.snap_to_top_edge(p.x, p.y, 1.5).is_some()
                                        });
                                    if !on_ruler && points.len() >= 4 && app.settings.stroke_smoothing > 0.05 {
                                        shape_rec::smooth_stroke_pass(
                                            &mut points,
                                            app.settings.stroke_smoothing,
                                        );
                                    }
                                    if !on_ruler && tool == StrokeTool::Pen && app.settings.shape_recognizer {
                                        if let Some(shape_pts) = shape_rec::recognize_shape(&points)
                                        {
                                            points = shape_pts;
                                        }
                                    }
                                    if let Some(last) = points.last_mut() {
                                        last.pressure = None;
                                    }
                                }
                                let stroke = app.make_stroke(tool, points);
                                let append = app.settings.empty_last_page_append;
                                let tab = app.tab_mut();
                                let layer_idx = tab.doc.pages[page_idx].active_layer;
                                tab.doc.pages[page_idx].layers[layer_idx]
                                    .elements
                                    .push(Element::Stroke(stroke.clone()));
                                tab.doc.pages[page_idx].mark_dirty();
                                tab.doc.dirty = true;
                                tab.undo.push(UndoAction::AddElement {
                                    page_idx,
                                    layer_idx,
                                    element: Element::Stroke(stroke),
                                });
                                if append && page_idx + 1 == tab.doc.pages.len() {
                                    pending_new_page = true;
                                }
                            }
                        }
                        ActiveDrag::Shape {
                            page_idx,
                            kind,
                            start,
                            end,
                            tool,
                        } => {
                            let pts = build_shape_points(kind, start.0, start.1, end.0, end.1);
                            if pts.len() >= 2 {
                                let stroke = app.make_stroke(tool, pts);
                                let tab = app.tab_mut();
                                let layer_idx = tab.doc.pages[page_idx].active_layer;
                                tab.doc.pages[page_idx].layers[layer_idx]
                                    .elements
                                    .push(Element::Stroke(stroke.clone()));
                                tab.doc.pages[page_idx].mark_dirty();
                                tab.doc.dirty = true;
                                tab.undo.push(UndoAction::AddElement {
                                    page_idx,
                                    layer_idx,
                                    element: Element::Stroke(stroke),
                                });
                            }
                        }
                        ActiveDrag::Erase {
                            page_idx,
                            layer_idx,
                            before,
                            modified,
                            whiteout_pts,
                        } => {
                            let mode = app.settings.tools.eraser_mode;
                            let e_width = app.settings.tools.eraser_size.eraser_width();
                            let tab = app.tab_mut();
                            if mode == EraserMode::Whiteout && whiteout_pts.len() >= 2 {
                                let bg_col = match &tab.doc.pages[page_idx].background {
                                    Background::Solid { color, .. } => *color,
                                    _ => Color::WHITE,
                                };
                                let st = Stroke {
                                    tool: StrokeTool::Pen,
                                    color: bg_col,
                                    width: e_width,
                                    points: whiteout_pts,
                                    cap_style: CapStyle::Round,
                                    line_style: LineStyle::Plain,
                                    fill: -1,
                                    audio_fn: None,
                                    audio_ts: None,
                                };
                                tab.doc.pages[page_idx].layers[layer_idx]
                                    .elements
                                    .push(Element::Stroke(st.clone()));
                                tab.doc.pages[page_idx].mark_dirty();
                                tab.doc.dirty = true;
                                tab.undo.push(UndoAction::AddElement {
                                    page_idx,
                                    layer_idx,
                                    element: Element::Stroke(st),
                                });
                            } else if modified {
                                let after =
                                    tab.doc.pages[page_idx].layers[layer_idx].elements.clone();
                                tab.undo.push(UndoAction::ReplaceLayer {
                                    page_idx,
                                    layer_idx,
                                    before,
                                    after,
                                });
                            }
                        }
                        ActiveDrag::SelectRect {
                            page_idx,
                            start,
                            end,
                        } => {
                            let r = Rect::from_points(start.0, start.1, end.0, end.1);
                            let tab = app.tab_mut();
                            let page = &tab.doc.pages[page_idx];
                            tab.selected_indices.clear();
                            if let Some(layer) = page.layers.get(page.active_layer) {
                                for (ei, el) in layer.elements.iter().enumerate() {
                                    if element_in_rect(el, &r) {
                                        tab.selected_indices.push(ei);
                                    }
                                }
                            }
                        }
                        ActiveDrag::SelectLasso { page_idx, points } => {
                            let tab = app.tab_mut();
                            let page = &tab.doc.pages[page_idx];
                            tab.selected_indices.clear();
                            if let Some(layer) = page.layers.get(page.active_layer) {
                                for (ei, el) in layer.elements.iter().enumerate() {
                                    if element_in_polygon(el, &points) {
                                        tab.selected_indices.push(ei);
                                    }
                                }
                            }
                        }
                        ActiveDrag::MoveSelection {
                            page_idx,
                            layer_idx,
                            before,
                            ..
                        }
                        | ActiveDrag::ResizeSelection {
                            page_idx,
                            layer_idx,
                            before,
                            ..
                        }
                        | ActiveDrag::RotateSelection {
                            page_idx,
                            layer_idx,
                            before,
                            ..
                        }
                        | ActiveDrag::VerticalSpace {
                            page_idx,
                            layer_idx,
                            before,
                            ..
                        } => {
                            let tab = app.tab_mut();
                            let after =
                                tab.doc.pages[page_idx].layers[layer_idx].elements.clone();
                            if before != after {
                                tab.doc.dirty = true;
                                tab.undo.push(UndoAction::ReplaceLayer {
                                    page_idx,
                                    layer_idx,
                                    before,
                                    after,
                                });
                            }
                        }
                        ActiveDrag::Pan { .. }
                        | ActiveDrag::Laser { .. }
                        | ActiveDrag::MoveRuler { .. }
                        | ActiveDrag::RotateRuler { .. } => {}
                    }
                }
            }

            // Ultra-fast same-frame tap (Pressed + Released within one frame) on Sense::drag()
            if app.tab().drag.is_none()
                && !resp.drag_started()
                && !resp.dragged()
                && !resp.drag_stopped()
                && resp.hovered()
            {
                let fast_tap = ui.input(|i| {
                    if i.pointer.primary_pressed() && i.pointer.primary_released() {
                        i.pointer.press_origin().or_else(|| i.pointer.interact_pos())
                    } else {
                        None
                    }
                });
                if let Some(p) = fast_tap {
                    if page_rect.contains(p) {
                        let (px_pt, py_pt) = to_page(p);
                        if app.tab().current_page != idx {
                            let tab = app.tab_mut();
                            tab.current_page = idx;
                            tab.selected_indices.clear();
                        }
                        let tool = app.settings.tools.active;
                        let stylus_eraser = app.input.is_stylus_eraser();
                        if tool == ToolKind::Eraser || stylus_eraser {
                            let (li, before) = {
                                let page = &app.tab().doc.pages[idx];
                                let li = page.active_layer;
                                let before = page
                                    .layers
                                    .get(li)
                                    .map(|l| l.elements.clone())
                                    .unwrap_or_default();
                                (li, before)
                            };
                            app.apply_eraser_at(idx, li, px_pt, py_pt);
                            let tab = app.tab_mut();
                            let after = tab.doc.pages[idx].layers[li].elements.clone();
                            if after != before {
                                tab.undo.push(UndoAction::ReplaceLayer {
                                    page_idx: idx,
                                    layer_idx: li,
                                    before,
                                    after,
                                });
                            }
                        } else if (tool == ToolKind::Pen || tool == ToolKind::Highlighter)
                            && matches!(
                                app.settings.tools.drawing_type,
                                DrawingType::Default | DrawingType::Spline
                            )
                        {
                            let stroke_tool = if tool == ToolKind::Highlighter {
                                StrokeTool::Highlighter
                            } else {
                                StrokeTool::Pen
                            };
                            let base_w = if tool == ToolKind::Highlighter {
                                app.settings.tools.highlighter_size.highlighter_width()
                            } else {
                                app.settings.tools.pen_size.pen_width()
                            };
                            let pr = if tool == ToolKind::Pen && app.input.has_seen_force {
                                Some(base_w * app.input.effective_pressure())
                            } else {
                                None
                            };
                            let p0 = Point::new(px_pt, py_pt, pr);
                            let p1 = Point::new(px_pt, py_pt, None);
                            let stroke = app.make_stroke(stroke_tool, vec![p0, p1]);
                            let append = app.settings.empty_last_page_append;
                            let tab = app.tab_mut();
                            let layer_idx = tab.doc.pages[idx].active_layer;
                            tab.doc.pages[idx].layers[layer_idx]
                                .elements
                                .push(Element::Stroke(stroke.clone()));
                            tab.doc.pages[idx].mark_dirty();
                            tab.doc.dirty = true;
                            tab.undo.push(UndoAction::AddElement {
                                page_idx: idx,
                                layer_idx,
                                element: Element::Stroke(stroke),
                            });
                            if append && idx + 1 == tab.doc.pages.len() {
                                pending_new_page = true;
                            }
                        }
                    }
                }
            }
        }

        if finish_text_edit {
            app.commit_text_edit();
        }
        if pending_new_page {
            let n = app.tab().doc.pages.len();
            app.insert_page_silent(n);
        }
    });

    let new_offset = scroll_out.state.clamped_offset();
    if just_scrolled.is_none()
        && !zoom_anchored
        && app.tab().drag.is_none()
        && (new_offset - current_scroll_offset).length() > 1.5
        && best_page != app.tab().current_page
    {
        let tab = app.tab_mut();
        tab.current_page = best_page;
        tab.selected_indices.clear();
    }
    app.tab_mut().last_scroll_offset = new_offset;

    // Non-intrusive recent files card on pristine blank tab
    if app.tab().is_pristine_blank()
        && !app.settings.recent_files.is_empty()
        && !app.dialogs.wizard_open
    {
        let recents: Vec<String> = app.settings.recent_files.iter().take(4).cloned().collect();
        let mut open_recent: Option<String> = None;
        egui::Area::new(egui::Id::unique("recent_files_card"))
            .fixed_pos(outer_rect.left_bottom() + egui::vec2(14.0, -14.0 - (recents.len() as f32 * 24.0 + 34.0)))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.panel_card.gamma_multiply(0.95))
                    .stroke(EStroke::new(1.0, pal.border_card))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.small(egui::RichText::new(tr.recent_quick_title).strong());
                        for p in &recents {
                            let name = std::path::Path::new(p)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or(p);
                            if ui.small_button(name).on_hover_text(p).clicked() {
                                open_recent = Some(p.clone());
                            }
                        }
                    });
            });
        if let Some(p) = open_recent {
            app.open_path(std::path::Path::new(&p));
        }
    }
}
