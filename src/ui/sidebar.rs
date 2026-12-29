use crate::app::RustnoteApp;
use crate::i18n;
use crate::model::{Background, SolidStyle};
use crate::theme;
use egui::{Color32, Stroke, StrokeKind, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarTab {
    Pages,
    Layers,
}

enum SidebarAction {
    Jump(usize),
    CopyPage(usize),
    PastePageAt(usize),
    DuplicatePage(usize),
    MovePage(usize, usize),
    DeletePage(usize),
    SetBgStyle(usize, SolidStyle),
    NewPageAfter(usize),
}

pub fn draw_sidebar(app: &mut RustnoteApp, ctx: &egui::Context, ui: &mut Ui) {
    let tr = i18n::strings(app.settings.language);
    ui.horizontal(|ui| {
        ui.selectable_value(&mut app.sidebar_tab, SidebarTab::Pages, tr.pages_tab);
        ui.selectable_value(&mut app.sidebar_tab, SidebarTab::Layers, tr.layers_tab);
    });
    ui.separator();

    match app.sidebar_tab {
        SidebarTab::Pages => draw_pages_tab(app, ctx, ui),
        SidebarTab::Layers => draw_layers_tab(app, ui),
    }
}

fn draw_pages_tab(app: &mut RustnoteApp, ctx: &egui::Context, ui: &mut Ui) {
    let lang = app.settings.language;
    let tr = i18n::strings(lang);
    let pal = theme::palette(app.settings.theme);
    let night_pdf = app.settings.night_pdf_mode;
    let tab_id = app.tab().tab_id;
    let cur = app.tab().current_page;
    let page_count = app.tab().doc.pages.len();
    let has_page_clip = app.page_clipboard.is_some();

    let mut action: Option<SidebarAction> = None;

    // Compact action toolbar
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        if ui.small_button("+").on_hover_text(tr.new_page_after).clicked() {
            action = Some(SidebarAction::NewPageAfter(cur));
        }
        if ui.small_button(tr.btn_copy).on_hover_text(tr.copy_page).clicked() {
            action = Some(SidebarAction::CopyPage(cur));
        }
        if ui
            .add_enabled(has_page_clip, egui::Button::new(tr.btn_paste).small())
            .on_hover_text(tr.paste_page_after)
            .clicked()
        {
            action = Some(SidebarAction::PastePageAt(cur + 1));
        }
        if ui
            .add_enabled(cur > 0, egui::Button::new(tr.btn_up).small())
            .on_hover_text(tr.move_page_up)
            .clicked()
        {
            action = Some(SidebarAction::MovePage(cur, cur - 1));
        }
        if ui
            .add_enabled(cur + 1 < page_count, egui::Button::new(tr.btn_down).small())
            .on_hover_text(tr.move_page_down)
            .clicked()
        {
            action = Some(SidebarAction::MovePage(cur, cur + 1));
        }
        if ui
            .add_enabled(page_count > 1, egui::Button::new(tr.btn_del).small())
            .on_hover_text(tr.delete_page)
            .clicked()
        {
            action = Some(SidebarAction::DeletePage(cur));
        }
    });
    ui.separator();

    let mut drop_target: Option<usize> = None;
    let pointer_pos = ui.input(|i| i.pointer.interact_pos());
    let drag_active = app.sidebar_drag_page.is_some();

    egui::ScrollArea::vertical()
        .id_salt(("sidebar_pages", tab_id))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                for idx in 0..page_count {
                    let is_cur = idx == cur;
                    let is_dragging = app.sidebar_drag_page == Some(idx);
                    let (aspect, style_label) = {
                        let page = &app.tabs[app.active_tab].doc.pages[idx];
                        let asp = (page.height / page.width.max(1.0)) as f32;
                        let lbl = match &page.background {
                            Background::Solid { style, .. } => i18n::solid_style_short(lang, *style),
                            Background::Pdf { .. } => "PDF",
                            Background::Image { .. } => "Img",
                        };
                        (asp, lbl)
                    };

                    let tex = {
                        let doc_ref = &app.tabs[app.active_tab].doc;
                        let page_ref = &doc_ref.pages[idx];
                        let pdf_path = crate::pdf_bg::resolve_pdf_path(doc_ref, page_ref);
                        app.cache.get_or_render_thumb(
                            ctx,
                            tab_id,
                            page_ref,
                            pdf_path.as_deref(),
                            night_pdf,
                        )
                    };

                    let tw = (ui.available_width() - 22.0).clamp(54.0, 130.0);
                    let th = (tw * aspect).clamp(36.0, 185.0);
                    let (rect, resp) =
                        ui.allocate_exact_size(egui::vec2(tw, th), egui::Sense::click_and_drag());

                    // Detect drop target while dragging
                    if drag_active {
                        if let Some(pos) = pointer_pos {
                            if pos.y >= rect.top() - 6.0 && pos.y <= rect.bottom() + 6.0 {
                                drop_target = Some(idx);
                            }
                        }
                    }

                    if let Some(t) = tex {
                        ui.painter().image(
                            t.id(),
                            rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            if is_dragging {
                                Color32::from_white_alpha(150)
                            } else {
                                Color32::WHITE
                            },
                        );
                    } else {
                        ui.painter().rect_filled(rect, 2.0, Color32::WHITE);
                    }

                    let border = if is_cur {
                        Stroke::new(2.0, pal.neon_highlight)
                    } else {
                        Stroke::new(1.0, pal.border_card)
                    };
                    ui.painter().rect_stroke(rect, 1.0, border, StrokeKind::Inside);

                    // Insertion bar when dragging over this thumbnail
                    if let (Some(from), Some(to)) = (app.sidebar_drag_page, drop_target) {
                        if to == idx && from != to {
                            let y = if to < from {
                                rect.top() - 3.0
                            } else {
                                rect.bottom() + 3.0
                            };
                            ui.painter().line_segment(
                                [egui::pos2(rect.left() - 4.0, y), egui::pos2(rect.right() + 4.0, y)],
                                Stroke::new(3.0, pal.neon_highlight),
                            );
                        }
                    }

                    if resp.clicked() {
                        action = Some(SidebarAction::Jump(idx));
                    }
                    if resp.drag_started() {
                        app.sidebar_drag_page = Some(idx);
                    }

                    // Right-click context menu
                    resp.context_menu(|ui| {
                        if ui.button(tr.copy_page).clicked() {
                            action = Some(SidebarAction::CopyPage(idx));
                            ui.close();
                        }
                        if ui
                            .add_enabled(has_page_clip, egui::Button::new(tr.paste_page_before))
                            .clicked()
                        {
                            action = Some(SidebarAction::PastePageAt(idx));
                            ui.close();
                        }
                        if ui
                            .add_enabled(has_page_clip, egui::Button::new(tr.paste_page_after))
                            .clicked()
                        {
                            action = Some(SidebarAction::PastePageAt(idx + 1));
                            ui.close();
                        }
                        if ui.button(tr.duplicate_page).clicked() {
                            action = Some(SidebarAction::DuplicatePage(idx));
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .add_enabled(idx > 0, egui::Button::new(tr.move_page_up))
                            .clicked()
                        {
                            action = Some(SidebarAction::MovePage(idx, idx - 1));
                            ui.close();
                        }
                        if ui
                            .add_enabled(idx + 1 < page_count, egui::Button::new(tr.move_page_down))
                            .clicked()
                        {
                            action = Some(SidebarAction::MovePage(idx, idx + 1));
                            ui.close();
                        }
                        ui.separator();
                        ui.menu_button(tr.paper_bg, |ui| {
                            for style in SolidStyle::ALL {
                                if ui.button(i18n::solid_style_label(lang, style)).clicked() {
                                    action = Some(SidebarAction::SetBgStyle(idx, style));
                                    ui.close();
                                }
                            }
                        });
                        ui.separator();
                        if ui
                            .add_enabled(page_count > 1, egui::Button::new(tr.delete_page))
                            .clicked()
                        {
                            action = Some(SidebarAction::DeletePage(idx));
                            ui.close();
                        }
                    });

                    ui.small(format!("{} · {}", idx + 1, style_label));
                    ui.add_space(6.0);
                }
            });
        });

    // Complete drag-and-drop reorder on mouse release
    if let Some(from) = app.sidebar_drag_page {
        if ui.input(|i| i.pointer.any_released()) {
            app.sidebar_drag_page = None;
            if let Some(to) = drop_target {
                if from != to {
                    action = Some(SidebarAction::MovePage(from, to));
                }
            }
        }
    }

    if let Some(act) = action {
        match act {
            SidebarAction::Jump(i) => app.goto_page(i),
            SidebarAction::CopyPage(i) => app.copy_page(i),
            SidebarAction::PastePageAt(i) => app.paste_page_at(i),
            SidebarAction::DuplicatePage(i) => app.duplicate_page(i),
            SidebarAction::MovePage(from, to) => app.move_page(from, to),
            SidebarAction::DeletePage(i) => app.delete_page(i),
            SidebarAction::SetBgStyle(i, st) => app.set_page_bg_style(i, st),
            SidebarAction::NewPageAfter(i) => app.insert_page(i + 1),
        }
    }
}

fn draw_layers_tab(app: &mut RustnoteApp, ui: &mut Ui) {
    let tr = i18n::strings(app.settings.language);
    let cur = app.tab().current_page;
    if app.tab().doc.pages.get(cur).is_none() {
        return;
    }
    ui.horizontal(|ui| {
        if ui.small_button("+").on_hover_text(tr.new_layer_tip).clicked() {
            app.add_layer(true);
        }
        if ui.small_button("-").on_hover_text(tr.del_layer_tip).clicked() {
            app.delete_active_layer();
        }
        if ui.small_button(tr.btn_rename).clicked() {
            app.open_rename_layer_dialog();
        }
    });
    ui.separator();

    let page = &mut app.tabs[app.active_tab].doc.pages[cur];
    let count = page.layers.len();
    let mut changed = false;
    for i in (0..count).rev() {
        let is_active = i == page.active_layer;
        let name = page.layers[i].display_name(i);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut page.layers[i].visible, "").changed() {
                changed = true;
            }
            if ui.selectable_label(is_active, name).clicked() {
                page.active_layer = i;
            }
        });
    }
    if changed {
        page.mark_dirty();
    }
}
