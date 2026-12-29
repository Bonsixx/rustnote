use crate::app::RustnoteApp;
use crate::i18n;
use crate::theme;
use egui::{Sense, Stroke, Ui};

/// Horizontal tab bar for keeping multiple `.xopp` / `.pdf` documents open in one window.
pub fn draw_tab_bar(app: &mut RustnoteApp, ui: &mut Ui) {
    let mut switch_to = None;
    let mut close_idx = None;
    let mut open_new = false;
    let pal = theme::palette(app.settings.theme);
    let tr = i18n::strings(app.settings.language);

    egui::ScrollArea::horizontal()
        .id_salt("doc_tab_bar_scroll")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;

                for idx in 0..app.tabs.len() {
                    let is_active = idx == app.active_tab;
                    let title = app.tabs[idx].display_title();
                    let label = if title.chars().count() > 26 {
                        let short: String = title.chars().take(24).collect();
                        format!("{short}…")
                    } else {
                        title
                    };

                    let bg = if is_active {
                        pal.tab_active
                    } else {
                        pal.tab_inactive
                    };
                    let fg = if is_active {
                        pal.text_on_accent
                    } else {
                        pal.text_primary
                    };

                    let frame = egui::Frame::NONE
                        .fill(bg)
                        .corner_radius(egui::CornerRadius {
                            nw: 4,
                            ne: 4,
                            sw: 0,
                            se: 0,
                        })
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .stroke(if is_active {
                            Stroke::new(1.0, pal.accent_stroke)
                        } else {
                            Stroke::new(0.5, pal.border_soft)
                        });

                    let inner = frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let lbl_resp = ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&label).color(fg).size(12.0),
                                )
                                .sense(Sense::click()),
                            );
                            if lbl_resp.clicked() {
                                switch_to = Some(idx);
                            }
                            if lbl_resp.middle_clicked() {
                                close_idx = Some(idx);
                            }
                            let close_resp = ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("×").color(fg.gamma_multiply(0.85)).size(12.0),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text(format!("{} (Ctrl+W)", tr.close_tab));
                            if close_resp.clicked() {
                                close_idx = Some(idx);
                            }
                        });
                    });

                    // Allow clicking the tab background or middle-clicking to close
                    let bg_resp = ui.interact(
                        inner.response.rect,
                        ui.scope_id().with(("tab_bg", app.tabs[idx].tab_id)),
                        Sense::click(),
                    );
                    if bg_resp.clicked() && close_idx.is_none() {
                        switch_to = Some(idx);
                    }
                    if bg_resp.middle_clicked() {
                        close_idx = Some(idx);
                    }
                }

                // New tab button (+)
                if ui
                    .add(egui::Button::new("+").min_size(egui::vec2(24.0, 20.0)))
                    .on_hover_text(format!("{} (Ctrl+T)", tr.new_tab))
                    .clicked()
                {
                    open_new = true;
                }
            });
        });

    if let Some(i) = switch_to {
        app.switch_tab(i);
    }
    if let Some(i) = close_idx {
        app.request_close_tab(i);
    }
    if open_new {
        app.new_tab();
    }
}
