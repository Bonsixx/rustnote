use crate::app::RustnoteApp;
use crate::autosave::{self, RecoveryEntry};
use crate::export;
use crate::i18n::{self, Language};
use crate::model::{Color, SolidStyle, PAPER_FORMATS};
use crate::print;
use crate::settings::PageLayoutMode;
use crate::theme::{self, ThemeId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintRangeMode {
    All,
    Current,
    Custom,
}

impl Default for PrintRangeMode {
    fn default() -> Self {
        Self::All
    }
}

pub struct DialogState {
    pub goto_page_open: bool,
    pub goto_page_input: String,
    pub rename_layer_open: bool,
    pub rename_layer_input: String,
    pub paper_format_open: bool,
    pub paper_w: f64,
    pub paper_h: f64,
    pub paper_color_open: bool,
    pub paper_color_rgb: [u8; 3],
    pub preferences_open: bool,
    pub about_open: bool,
    pub print_open: bool,
    pub print_mode: PrintRangeMode,
    pub print_range_input: String,
    pub print_dpi: u32,
    pub print_error: Option<String>,
    pub recovery_open: bool,
    pub recoveries: Vec<RecoveryEntry>,
    pub wizard_open: bool,
    pub export_pdf_open: bool,
    pub export_pdf_mode: PrintRangeMode,
    pub export_pdf_range_input: String,
    pub export_pdf_error: Option<String>,
}

impl Default for DialogState {
    fn default() -> Self {
        Self {
            goto_page_open: false,
            goto_page_input: String::new(),
            rename_layer_open: false,
            rename_layer_input: String::new(),
            paper_format_open: false,
            paper_w: 595.28,
            paper_h: 841.89,
            paper_color_open: false,
            paper_color_rgb: [255, 255, 255],
            preferences_open: false,
            about_open: false,
            print_open: false,
            print_mode: PrintRangeMode::All,
            print_range_input: String::new(),
            print_dpi: 300,
            print_error: None,
            recovery_open: false,
            recoveries: Vec::new(),
            wizard_open: false,
            export_pdf_open: false,
            export_pdf_mode: PrintRangeMode::All,
            export_pdf_range_input: String::new(),
            export_pdf_error: None,
        }
    }
}

fn theme_chip(ui: &mut egui::Ui, id: ThemeId, active: bool) -> egui::Response {
    let pal = theme::palette(id);
    let swatches = theme::preview_swatches(id);
    let desired = egui::vec2(146.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let painter = ui.painter();

    let bg = if active {
        pal.accent.gamma_multiply(0.28)
    } else if resp.hovered() {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    let border = if active {
        egui::Stroke::new(1.5, ui.visuals().selection.stroke.color)
    } else {
        egui::Stroke::new(0.8, ui.visuals().widgets.inactive.bg_stroke.color)
    };
    painter.rect_filled(rect, 5.0, bg);
    painter.rect_stroke(rect, 5.0, border, egui::StrokeKind::Inside);

    for (i, c) in swatches.iter().enumerate() {
        let sx = rect.left() + 7.0 + i as f32 * 9.0;
        let sr = egui::Rect::from_center_size(egui::pos2(sx + 4.0, rect.center().y), egui::vec2(8.0, 14.0));
        painter.rect_filled(sr, 2.0, *c);
    }

    painter.text(
        egui::pos2(rect.left() + 38.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        id.label(),
        egui::FontId::proportional(11.5),
        ui.visuals().text_color(),
    );
    resp
}

pub fn draw_dialogs(app: &mut RustnoteApp, ctx: &egui::Context) {
    let lang = app.settings.language;
    let tr = i18n::strings(lang);

    // First-Run Setup Wizard
    if app.dialogs.wizard_open {
        let pal = theme::palette(app.settings.theme);
        let mut finish = false;
        egui::Window::new(tr.wizard_title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .fixed_size(egui::vec2(510.0, 0.0))
            .show(ctx, |ui| {
                ui.label(tr.wizard_subtitle);
                ui.add_space(6.0);
                ui.separator();

                // 1. Language
                ui.strong(tr.wizard_sec_lang);
                ui.horizontal(|ui| {
                    for l in Language::ALL {
                        let active = app.settings.language == l;
                        let btn = egui::Button::new(l.label()).selected(active);
                        if ui.add_sized([110.0, 26.0], btn).clicked() {
                            app.settings.language = l;
                        }
                    }
                });
                ui.add_space(6.0);

                // 2. Theme (10 presets: 6 dark + 4 light)
                ui.strong(tr.wizard_sec_theme);
                ui.small(tr.dark_themes);
                egui::Grid::new("wiz_dark_themes")
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        for (i, t) in ThemeId::DARK.iter().enumerate() {
                            if theme_chip(ui, *t, app.settings.theme == *t).clicked() {
                                app.settings.theme = *t;
                                app.apply_theme = true;
                            }
                            if (i + 1) % 3 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                ui.add_space(4.0);
                ui.small(tr.light_themes);
                egui::Grid::new("wiz_light_themes")
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        for (i, t) in ThemeId::LIGHT.iter().enumerate() {
                            if theme_chip(ui, *t, app.settings.theme == *t).clicked() {
                                app.settings.theme = *t;
                                app.apply_theme = true;
                            }
                            if (i + 1) % 2 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                ui.add_space(6.0);

                // 3. Paper & Page Layout
                ui.strong(tr.wizard_sec_paper);
                ui.horizontal(|ui| {
                    ui.label(tr.prefs_default_paper);
                    egui::ComboBox::from_id_salt("wiz_paper_style")
                        .width(150.0)
                        .selected_text(i18n::solid_style_label(lang, app.settings.default_page_style))
                        .show_ui(ui, |ui| {
                            for s in SolidStyle::ALL {
                                ui.selectable_value(
                                    &mut app.settings.default_page_style,
                                    s,
                                    i18n::solid_style_label(lang, s),
                                );
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(tr.prefs_default_orientation);
                    ui.radio_value(&mut app.settings.default_landscape, false, tr.orientation_portrait);
                    ui.radio_value(&mut app.settings.default_landscape, true, tr.orientation_landscape);
                });
                ui.horizontal(|ui| {
                    ui.label(tr.prefs_layout);
                    for m in PageLayoutMode::ALL {
                        ui.radio_value(
                            &mut app.settings.page_layout,
                            m,
                            i18n::page_layout_label(lang, m),
                        );
                    }
                });
                ui.add_space(6.0);

                // 4. Writing & Study
                ui.strong(tr.wizard_sec_writing);
                ui.add(
                    egui::Slider::new(&mut app.settings.stroke_smoothing, 0.0..=0.8)
                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                        .text(tr.prefs_smoothing),
                );
                ui.checkbox(&mut app.settings.shape_recognizer, tr.prefs_shape_rec);
                ui.checkbox(&mut app.settings.night_pdf_mode, tr.prefs_night_pdf);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut app.settings.autosave_enabled, tr.prefs_autosave);
                    ui.add_enabled(
                        app.settings.autosave_enabled,
                        egui::Slider::new(&mut app.settings.autosave_interval_mins, 1..=60)
                            .suffix(" min"),
                    );
                });
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.small(tr.wizard_reopen_hint);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let start_btn = egui::Button::new(
                            egui::RichText::new(tr.wizard_start)
                                .color(pal.text_on_accent)
                                .strong(),
                        )
                        .fill(pal.accent)
                        .min_size(egui::vec2(170.0, 28.0));
                        if ui.add(start_btn).clicked() {
                            finish = true;
                        }
                    });
                });
            });
        if finish {
            app.settings.onboarding_completed = true;
            app.settings.save();
            app.apply_wizard_defaults_to_pristine_tab();
            app.dialogs.wizard_open = false;
        }
    }

    // Go to page
    if app.dialogs.goto_page_open {
        let mut open = true;
        egui::Window::new(tr.goto_page)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                let max_p = app.tab().doc.pages.len();
                ui.label(format!("{} (1–{max_p}):", tr.page_num_lbl));
                let resp = ui.text_edit_singleline(&mut app.dialogs.goto_page_input);
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    if ui.button(tr.go).clicked() || enter {
                        if let Ok(n) = app.dialogs.goto_page_input.trim().parse::<usize>() {
                            if n >= 1 && n <= max_p {
                                app.goto_page(n - 1);
                            }
                        }
                        app.dialogs.goto_page_open = false;
                    }
                    if ui.button(tr.cancel).clicked() {
                        app.dialogs.goto_page_open = false;
                    }
                });
            });
        if !open {
            app.dialogs.goto_page_open = false;
        }
    }

    // Rename layer
    if app.dialogs.rename_layer_open {
        let mut open = true;
        egui::Window::new(tr.rename_layer)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(tr.new_name_lbl);
                ui.text_edit_singleline(&mut app.dialogs.rename_layer_input);
                ui.horizontal(|ui| {
                    if ui.button(tr.ok).clicked() {
                        let new_name = app.dialogs.rename_layer_input.trim().to_string();
                        app.rename_active_layer(if new_name.is_empty() {
                            None
                        } else {
                            Some(new_name)
                        });
                        app.dialogs.rename_layer_open = false;
                    }
                    if ui.button(tr.cancel).clicked() {
                        app.dialogs.rename_layer_open = false;
                    }
                });
            });
        if !open {
            app.dialogs.rename_layer_open = false;
        }
    }

    // Paper format
    if app.dialogs.paper_format_open {
        let mut open = true;
        egui::Window::new(tr.paper_format)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(tr.preset_lbl);
                for (name, w, h) in PAPER_FORMATS {
                    if ui.button(name).clicked() {
                        app.dialogs.paper_w = w;
                        app.dialogs.paper_h = h;
                    }
                }
                ui.separator();
                if ui.button(tr.swap_orientation).clicked() {
                    std::mem::swap(&mut app.dialogs.paper_w, &mut app.dialogs.paper_h);
                }
                ui.horizontal(|ui| {
                    ui.label(tr.width_pt);
                    ui.add(egui::DragValue::new(&mut app.dialogs.paper_w).range(100.0..=3000.0));
                });
                ui.horizontal(|ui| {
                    ui.label(tr.height_pt);
                    ui.add(egui::DragValue::new(&mut app.dialogs.paper_h).range(100.0..=3000.0));
                });
                ui.horizontal(|ui| {
                    if ui.button(tr.apply).clicked() {
                        app.set_current_page_size(app.dialogs.paper_w, app.dialogs.paper_h);
                        app.dialogs.paper_format_open = false;
                    }
                    if ui.button(tr.cancel).clicked() {
                        app.dialogs.paper_format_open = false;
                    }
                });
            });
        if !open {
            app.dialogs.paper_format_open = false;
        }
    }

    // Paper color
    if app.dialogs.paper_color_open {
        let mut open = true;
        egui::Window::new(tr.paper_color)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(tr.quick_colors);
                ui.horizontal(|ui| {
                    for (rgb, tip) in [
                        ([255, 255, 255], "White"),
                        ([254, 231, 196], "Cream"),
                        ([218, 220, 218], "Light gray"),
                        ([0, 0, 0], "Black"),
                        ([20, 35, 30], "Chalkboard green"),
                    ] {
                        let c = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                        if ui
                            .add(egui::Button::new("  ").fill(c))
                            .on_hover_text(tip)
                            .clicked()
                        {
                            app.dialogs.paper_color_rgb = rgb;
                        }
                    }
                });
                ui.color_edit_button_srgb(&mut app.dialogs.paper_color_rgb);
                ui.horizontal(|ui| {
                    if ui.button(tr.apply).clicked() {
                        let [r, g, b] = app.dialogs.paper_color_rgb;
                        app.set_current_page_bg_color(Color::rgb(r, g, b));
                        app.dialogs.paper_color_open = false;
                    }
                    if ui.button(tr.cancel).clicked() {
                        app.dialogs.paper_color_open = false;
                    }
                });
            });
        if !open {
            app.dialogs.paper_color_open = false;
        }
    }

    // Print
    if app.dialogs.print_open {
        let mut open = true;
        let total = app.tab().doc.pages.len();
        let cur = app.tab().current_page;
        let mut do_native_print = false;
        let mut do_preview = false;

        egui::Window::new(tr.print_title)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(format!("{} ({total})", app.tab().display_title()));
                ui.separator();
                ui.radio_value(&mut app.dialogs.print_mode, PrintRangeMode::All, tr.print_all);
                ui.radio_value(
                    &mut app.dialogs.print_mode,
                    PrintRangeMode::Current,
                    format!("{} ({})", tr.print_current, cur + 1),
                );
                ui.horizontal(|ui| {
                    ui.radio_value(
                        &mut app.dialogs.print_mode,
                        PrintRangeMode::Custom,
                        tr.print_range,
                    );
                    let resp = ui.add_enabled(
                        app.dialogs.print_mode == PrintRangeMode::Custom,
                        egui::TextEdit::singleline(&mut app.dialogs.print_range_input)
                            .hint_text(tr.print_range_hint)
                            .desired_width(110.0),
                    );
                    if resp.clicked() {
                        app.dialogs.print_mode = PrintRangeMode::Custom;
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(tr.print_quality);
                    ui.radio_value(&mut app.dialogs.print_dpi, 150, "150 DPI");
                    ui.radio_value(&mut app.dialogs.print_dpi, 300, "300 DPI");
                });
                if let Some(err) = &app.dialogs.print_error {
                    ui.colored_label(egui::Color32::from_rgb(255, 90, 90), err);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(tr.print_windows).clicked() {
                        do_native_print = true;
                    }
                    if ui.button(tr.print_preview).clicked() {
                        do_preview = true;
                    }
                    if ui.button(tr.cancel).clicked() {
                        app.dialogs.print_open = false;
                    }
                });
            });

        if do_native_print || do_preview {
            let pages_res = match app.dialogs.print_mode {
                PrintRangeMode::All => Ok((0..total).collect()),
                PrintRangeMode::Current => Ok(vec![cur]),
                PrintRangeMode::Custom => {
                    export::parse_page_range(&app.dialogs.print_range_input, total)
                }
            };
            match pages_res {
                Ok(indices) => {
                    app.dialogs.print_error = None;
                    if do_native_print {
                        match print::print_native_dialog(
                            &app.tab().doc,
                            &indices,
                            app.dialogs.print_dpi,
                        ) {
                            Ok(true) => {
                                app.set_status("Sent to printer");
                                app.dialogs.print_open = false;
                            }
                            Ok(false) => {
                                app.set_status("Print cancelled");
                            }
                            Err(e) => {
                                app.dialogs.print_error = Some(e);
                            }
                        }
                    } else if do_preview {
                        match print::open_print_preview_pdf(&app.tab().doc, &indices) {
                            Ok(_) => {
                                app.set_status("PDF preview opened");
                                app.dialogs.print_open = false;
                            }
                            Err(e) => {
                                app.dialogs.print_error = Some(e);
                            }
                        }
                    }
                }
                Err(e) => {
                    app.dialogs.print_error = Some(e);
                }
            }
        }

        if !open {
            app.dialogs.print_open = false;
        }
    }

    // Selective Export PDF
    if app.dialogs.export_pdf_open {
        let mut open = true;
        let total = app.tab().doc.pages.len();
        let cur = app.tab().current_page;
        let mut do_export = false;

        egui::Window::new(tr.export_pdf_title)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(format!("{} ({total})", app.tab().display_title()));
                ui.separator();
                ui.radio_value(&mut app.dialogs.export_pdf_mode, PrintRangeMode::All, tr.print_all);
                ui.radio_value(
                    &mut app.dialogs.export_pdf_mode,
                    PrintRangeMode::Current,
                    format!("{} ({})", tr.print_current, cur + 1),
                );
                ui.horizontal(|ui| {
                    ui.radio_value(
                        &mut app.dialogs.export_pdf_mode,
                        PrintRangeMode::Custom,
                        tr.print_range,
                    );
                    let resp = ui.add_enabled(
                        app.dialogs.export_pdf_mode == PrintRangeMode::Custom,
                        egui::TextEdit::singleline(&mut app.dialogs.export_pdf_range_input)
                            .hint_text(tr.print_range_hint)
                            .desired_width(110.0),
                    );
                    if resp.clicked() {
                        app.dialogs.export_pdf_mode = PrintRangeMode::Custom;
                    }
                });
                if let Some(err) = &app.dialogs.export_pdf_error {
                    ui.colored_label(egui::Color32::from_rgb(255, 90, 90), err);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(tr.export_pdf_btn).clicked() {
                        do_export = true;
                    }
                    if ui.button(tr.cancel).clicked() {
                        app.dialogs.export_pdf_open = false;
                    }
                });
            });

        if do_export {
            let pages_res = match app.dialogs.export_pdf_mode {
                PrintRangeMode::All => Ok((0..total).collect()),
                PrintRangeMode::Current => Ok(vec![cur]),
                PrintRangeMode::Custom => {
                    export::parse_page_range(&app.dialogs.export_pdf_range_input, total)
                }
            };
            match pages_res {
                Ok(indices) => {
                    app.dialogs.export_pdf_error = None;
                    if let Some(mut path) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .set_file_name("rustnote_export.pdf")
                        .save_file()
                    {
                        if path.extension().is_none() {
                            path.set_extension("pdf");
                        }
                        match export::export_pdf_pages(&app.tab().doc, &indices, &path) {
                            Ok(()) => {
                                app.set_status(format!("PDF exported ({} pages)", indices.len()));
                                app.dialogs.export_pdf_open = false;
                            }
                            Err(e) => app.dialogs.export_pdf_error = Some(e),
                        }
                    }
                }
                Err(e) => {
                    app.dialogs.export_pdf_error = Some(e);
                }
            }
        }
        if !open {
            app.dialogs.export_pdf_open = false;
        }
    }

    // Confirm close modified tab
    if let Some(idx) = app.pending_close_tab {
        let title = app
            .tabs
            .get(idx)
            .map(|t| t.display_title())
            .unwrap_or_default();
        let mut choice = 0; // 1=save+close, 2=close, 3=cancel
        egui::Window::new(tr.unsaved_title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(format!("{} \"{title}\"?", tr.unsaved_prompt));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(tr.save_and_close).clicked() {
                        choice = 1;
                    }
                    if ui.button(tr.close_without_saving).clicked() {
                        choice = 2;
                    }
                    if ui.button(tr.cancel).clicked() {
                        choice = 3;
                    }
                });
            });
        match choice {
            1 => {
                if app.save_tab(idx) {
                    app.force_close_tab(idx);
                }
                app.pending_close_tab = None;
            }
            2 => {
                app.force_close_tab(idx);
                app.pending_close_tab = None;
            }
            3 => app.pending_close_tab = None,
            _ => {}
        }
    }

    // Autosave recovery
    if app.dialogs.recovery_open && !app.dialogs.recoveries.is_empty() {
        let mut restore_i: Option<usize> = None;
        let mut discard_i: Option<usize> = None;
        let mut discard_all = false;
        let mut open = true;
        egui::Window::new(tr.recovery_title)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(tr.recovery_found);
                ui.separator();
                for (i, entry) in app.dialogs.recoveries.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(&entry.title);
                        if ui.button(tr.restore).clicked() {
                            restore_i = Some(i);
                        }
                        if ui.button(tr.discard).clicked() {
                            discard_i = Some(i);
                        }
                    });
                }
                ui.separator();
                if ui.button(tr.discard_all).clicked() {
                    discard_all = true;
                }
            });
        if let Some(i) = restore_i {
            let entry = app.dialogs.recoveries.remove(i);
            app.restore_recovery(entry);
        } else if let Some(i) = discard_i {
            let entry = app.dialogs.recoveries.remove(i);
            autosave::discard_recovery(&entry);
        } else if discard_all {
            for e in app.dialogs.recoveries.drain(..) {
                autosave::discard_recovery(&e);
            }
            app.dialogs.recovery_open = false;
        }
        if !open || app.dialogs.recoveries.is_empty() {
            app.dialogs.recovery_open = false;
        }
    }

    // Preferences
    if app.dialogs.preferences_open {
        let mut open = true;
        egui::Window::new(tr.preferences)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr.prefs_language);
                    egui::ComboBox::from_id_salt("pref_lang_cb")
                        .width(140.0)
                        .selected_text(app.settings.language.label())
                        .show_ui(ui, |ui| {
                            for l in Language::ALL {
                                ui.selectable_value(&mut app.settings.language, l, l.label());
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(tr.prefs_theme);
                    let mut changed = false;
                    egui::ComboBox::from_id_salt("pref_theme_cb")
                        .width(160.0)
                        .selected_text(app.settings.theme.label())
                        .show_ui(ui, |ui| {
                            ui.small(tr.dark_themes);
                            for t in ThemeId::DARK {
                                if ui
                                    .selectable_label(app.settings.theme == t, t.label())
                                    .clicked()
                                {
                                    app.settings.theme = t;
                                    changed = true;
                                }
                            }
                            ui.separator();
                            ui.small(tr.light_themes);
                            for t in ThemeId::LIGHT {
                                if ui
                                    .selectable_label(app.settings.theme == t, t.label())
                                    .clicked()
                                {
                                    app.settings.theme = t;
                                    changed = true;
                                }
                            }
                        });
                    if changed {
                        app.apply_theme = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(tr.prefs_default_orientation);
                    ui.radio_value(&mut app.settings.default_landscape, false, tr.orientation_portrait);
                    ui.radio_value(&mut app.settings.default_landscape, true, tr.orientation_landscape);
                });
                ui.horizontal(|ui| {
                    ui.label(tr.prefs_layout);
                    egui::ComboBox::from_id_salt("pref_layout_cb")
                        .width(150.0)
                        .selected_text(i18n::page_layout_label(lang, app.settings.page_layout))
                        .show_ui(ui, |ui| {
                            for m in PageLayoutMode::ALL {
                                ui.selectable_value(
                                    &mut app.settings.page_layout,
                                    m,
                                    i18n::page_layout_label(lang, m),
                                );
                            }
                        });
                });
                ui.separator();
                ui.checkbox(&mut app.settings.pressure_sensitivity, tr.prefs_pressure);
                ui.add(
                    egui::Slider::new(&mut app.settings.min_pressure, 0.01..=0.5)
                        .text(tr.prefs_min_pressure),
                );
                ui.add(
                    egui::Slider::new(&mut app.settings.pressure_multiplier, 0.5..=2.0)
                        .text(tr.prefs_pressure_mult),
                );
                ui.add(
                    egui::Slider::new(&mut app.settings.stroke_smoothing, 0.0..=0.8)
                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                        .text(tr.prefs_smoothing),
                );
                ui.checkbox(&mut app.settings.shape_recognizer, tr.prefs_shape_rec);
                ui.checkbox(&mut app.settings.night_pdf_mode, tr.prefs_night_pdf);
                ui.checkbox(&mut app.settings.empty_last_page_append, tr.prefs_auto_page);
                ui.separator();
                ui.checkbox(&mut app.settings.autosave_enabled, tr.prefs_autosave);
                ui.add_enabled(
                    app.settings.autosave_enabled,
                    egui::Slider::new(&mut app.settings.autosave_interval_mins, 1..=60)
                        .suffix(" min")
                        .text(tr.prefs_autosave_int),
                );
                ui.separator();
                if ui.button(tr.save_and_close).clicked() {
                    app.input.pressure_sensitivity = app.settings.pressure_sensitivity;
                    app.input.min_pressure = app.settings.min_pressure;
                    app.input.pressure_multiplier = app.settings.pressure_multiplier;
                    app.settings.save();
                    app.dialogs.preferences_open = false;
                }
            });
        if !open {
            app.dialogs.preferences_open = false;
        }
    }

    // About
    if app.dialogs.about_open {
        let mut open = true;
        egui::Window::new(tr.about)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.heading("Rustnote 0.5.0");
                ui.label(tr.about_desc);
                ui.separator();
                ui.small("EN / IT / ES · 10 Themes · First-Run Setup Wizard");
                ui.small("Tabs (per-tab tool) · Drag-and-drop · Image Paste & PDF Export");
                ui.small("PDFium · Night PDF Mode · Smoothing · Shape Recognition · Print");
                ui.small(tr.about_tip);
                ui.separator();
                if ui.button(tr.close).clicked() {
                    app.dialogs.about_open = false;
                }
            });
        if !open {
            app.dialogs.about_open = false;
        }
    }
}
