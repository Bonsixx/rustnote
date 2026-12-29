use crate::app::RustnoteApp;
use crate::i18n;
use crate::model::{Background, Color, SolidStyle, ToolSize, XOURNAL_PALETTE};
use crate::settings::PageLayoutMode;
use crate::theme;
use crate::tools::{DrawingType, EraserMode, ToolKind};
use crate::ui::icons::{color_swatch_button, icon_button, size_dot_button, Icon};
use egui::Ui;

pub fn draw_top_toolbar_1(app: &mut RustnoteApp, ui: &mut Ui) {
    let lang = app.settings.language;
    let tr = i18n::strings(lang);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;

        if icon_button(ui, Icon::Save, false, true, &format!("{} (Ctrl+S)", tr.save)).clicked() {
            app.save();
        }
        if icon_button(ui, Icon::New, false, true, &format!("{} (Ctrl+T)", tr.new_tab)).clicked() {
            app.new_tab();
        }
        if icon_button(ui, Icon::Open, false, true, &format!("{} (Ctrl+O)", tr.open)).clicked() {
            app.open_dialog();
        }
        if icon_button(ui, Icon::InsertImage, false, true, tr.insert_image).clicked() {
            app.insert_image_dialog();
        }

        ui.separator();
        let has_sel = !app.tab().selected_indices.is_empty();
        if icon_button(ui, Icon::Cut, false, has_sel, &format!("{} (Ctrl+X)", tr.cut)).clicked() {
            app.cut_selection();
        }
        if icon_button(ui, Icon::Copy, false, true, &format!("{} (Ctrl+C)", tr.copy)).clicked() {
            app.smart_copy();
        }
        if icon_button(
            ui,
            Icon::Paste,
            false,
            !app.clipboard.is_empty() || app.page_clipboard.is_some(),
            &format!("{} (Ctrl+V)", tr.paste),
        )
        .clicked()
        {
            app.smart_paste();
        }

        ui.separator();
        let can_undo = app.tab().undo.can_undo();
        let can_redo = app.tab().undo.can_redo();
        if icon_button(ui, Icon::Undo, false, can_undo, &format!("{} (Ctrl+Z)", tr.undo)).clicked() {
            app.do_undo();
        }
        if icon_button(ui, Icon::Redo, false, can_redo, &format!("{} (Ctrl+Y)", tr.redo)).clicked() {
            app.do_redo();
        }

        ui.separator();
        let cur_page = app.tab().current_page;
        let total_pages = app.tab().doc.pages.len();
        if icon_button(ui, Icon::FirstPage, false, true, &format!("{} (Ctrl+Home)", tr.first_page)).clicked() {
            app.goto_page(0);
        }
        if icon_button(ui, Icon::PrevPage, false, true, tr.prev_page).clicked() {
            app.goto_page(cur_page.saturating_sub(1));
        }
        if icon_button(ui, Icon::NextAnnotated, false, true, tr.next_annotated).clicked() {
            app.goto_annotated_page(true);
        }
        if icon_button(ui, Icon::NextPage, false, true, tr.next_page).clicked() {
            app.goto_page((cur_page + 1).min(total_pages - 1));
        }
        if icon_button(ui, Icon::LastPage, false, true, &format!("{} (Ctrl+End)", tr.last_page)).clicked() {
            app.goto_page(total_pages - 1);
        }
        if icon_button(ui, Icon::NewPage, false, true, &format!("{} (Ctrl+D)", tr.new_page_after)).clicked() {
            app.insert_page(cur_page + 1);
        }
        if icon_button(ui, Icon::DeletePage, false, total_pages > 1, tr.delete_page).clicked() {
            app.delete_current_page();
        }

        ui.separator();
        if icon_button(ui, Icon::Fullscreen, app.fullscreen, true, &format!("{} (F11)", tr.fullscreen)).clicked() {
            app.fullscreen = !app.fullscreen;
            app.apply_fullscreen = Some(app.fullscreen);
        }
        if icon_button(ui, Icon::Sidebar, app.settings.show_sidebar, true, &format!("{} (F12)", tr.show_sidebar)).clicked() {
            app.settings.show_sidebar = !app.settings.show_sidebar;
            app.settings.save();
        }
        if icon_button(ui, Icon::Orientation, false, true, tr.toggle_orientation).clicked() {
            app.toggle_current_page_orientation();
        }
        if icon_button(
            ui,
            Icon::NightPdf,
            app.settings.night_pdf_mode,
            true,
            &format!("{} (Ctrl+Shift+I)", tr.night_pdf),
        )
        .clicked()
        {
            app.settings.night_pdf_mode = !app.settings.night_pdf_mode;
            app.settings.save();
        }

        ui.separator();
        let cur_layout = app.settings.page_layout;
        let layout_short = match cur_layout {
            PageLayoutMode::SingleVertical => tr.layout_1p,
            PageLayoutMode::TwoPageSpread => tr.layout_2p,
            PageLayoutMode::HorizontalRow => tr.layout_horiz,
        };
        let mut new_layout = None;
        egui::ComboBox::from_id_salt("quick_layout_cb")
            .width(56.0)
            .selected_text(layout_short)
            .show_ui(ui, |ui| {
                for m in PageLayoutMode::ALL {
                    if ui
                        .selectable_label(cur_layout == m, i18n::page_layout_label(lang, m))
                        .clicked()
                    {
                        new_layout = Some(m);
                    }
                }
            });
        if let Some(m) = new_layout {
            app.settings.page_layout = m;
            app.tab_mut().zoom_fit = true;
            app.settings.save();
        }

        ui.separator();
        let cur_style = match &app.tab().doc.pages[cur_page].background {
            Background::Solid { style, .. } => *style,
            _ => SolidStyle::Plain,
        };
        ui.label(tr.paper_lbl);
        let mut new_style: Option<SolidStyle> = None;
        let mut apply_all = false;
        let mut chalkboard: Option<Color> = None;
        egui::ComboBox::from_id_salt("quick_paper_style_cb")
            .width(106.0)
            .selected_text(i18n::solid_style_short(lang, cur_style))
            .show_ui(ui, |ui| {
                for s in SolidStyle::ALL {
                    if ui
                        .selectable_label(cur_style == s, i18n::solid_style_label(lang, s))
                        .clicked()
                    {
                        new_style = Some(s);
                    }
                }
                ui.separator();
                if ui.button(tr.chalkboard_green).clicked() {
                    chalkboard = Some(Color::rgb(20, 35, 30));
                }
                if ui.button(tr.chalkboard_black).clicked() {
                    chalkboard = Some(Color::rgb(18, 20, 23));
                }
                ui.separator();
                if ui.button(tr.apply_all_pages).clicked() {
                    apply_all = true;
                }
            });
        if let Some(s) = new_style {
            app.set_current_page_bg_style(s);
        } else if let Some(c) = chalkboard {
            app.apply_chalkboard_preset(c);
        } else if apply_all {
            app.set_all_pages_bg_style(cur_style);
        }

        ui.separator();
        ui.label("Font:");
        let mut sz = app.settings.tools.text_size as f32;
        if ui
            .add(
                egui::DragValue::new(&mut sz)
                    .range(6.0..=96.0)
                    .speed(0.5)
                    .suffix(" pt"),
            )
            .changed()
        {
            app.settings.tools.text_size = sz as f64;
        }
    });
}

pub fn draw_top_toolbar_2(app: &mut RustnoteApp, ui: &mut Ui) {
    let lang = app.settings.language;
    let tr = i18n::strings(lang);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let active = app.settings.tools.active;

        if icon_button(ui, Icon::Pen, active == ToolKind::Pen, true, &format!("{} (Ctrl+Shift+P)", tr.pen)).clicked() {
            app.set_tool(ToolKind::Pen);
        }
        let stylus_eraser = app.input.is_stylus_eraser();
        if icon_button(
            ui,
            Icon::Eraser,
            active == ToolKind::Eraser || stylus_eraser,
            true,
            &format!("{} (Ctrl+Shift+E)", tr.eraser),
        )
        .clicked()
        {
            app.set_tool(ToolKind::Eraser);
        }
        if active == ToolKind::Eraser {
            egui::ComboBox::from_id_salt("eraser_mode_cb")
                .width(88.0)
                .selected_text(i18n::eraser_mode_label(lang, app.settings.tools.eraser_mode))
                .show_ui(ui, |ui| {
                    for m in [
                        EraserMode::Standard,
                        EraserMode::Whiteout,
                        EraserMode::DeleteStroke,
                    ] {
                        ui.selectable_value(
                            &mut app.settings.tools.eraser_mode,
                            m,
                            i18n::eraser_mode_label(lang, m),
                        );
                    }
                });
        }
        if icon_button(
            ui,
            Icon::Highlighter,
            active == ToolKind::Highlighter,
            true,
            &format!("{} (Ctrl+Shift+H)", tr.highlighter),
        )
        .clicked()
        {
            app.set_tool(ToolKind::Highlighter);
        }
        if icon_button(ui, Icon::Text, active == ToolKind::Text, true, &format!("{} (Ctrl+Alt+T)", tr.text)).clicked() {
            app.set_tool(ToolKind::Text);
        }
        if icon_button(ui, Icon::Laser, active == ToolKind::Laser, true, &format!("{} (Ctrl+Shift+K)", tr.laser)).clicked() {
            app.set_tool(ToolKind::Laser);
        }
        if icon_button(ui, Icon::Ruler, app.ruler.visible, true, tr.ruler).clicked() {
            app.ruler.visible = !app.ruler.visible;
        }

        ui.separator();
        if icon_button(
            ui,
            Icon::SnapRotation,
            app.settings.tools.snap_rotation,
            true,
            tr.snap_rotation,
        )
        .clicked()
        {
            app.settings.tools.snap_rotation = !app.settings.tools.snap_rotation;
        }
        if icon_button(
            ui,
            Icon::SnapGrid,
            app.settings.tools.snap_grid,
            true,
            tr.snap_grid,
        )
        .clicked()
        {
            app.settings.tools.snap_grid = !app.settings.tools.snap_grid;
        }
        if icon_button(
            ui,
            Icon::ShapeRec,
            app.settings.shape_recognizer,
            true,
            tr.shape_recognition,
        )
        .clicked()
        {
            app.settings.shape_recognizer = !app.settings.shape_recognizer;
            app.settings.save();
        }

        ui.separator();
        if icon_button(
            ui,
            Icon::SelectRect,
            active.is_selection(),
            true,
            &format!("{} (Ctrl+Shift+R)", tr.select_rect),
        )
        .clicked()
        {
            app.set_tool(ToolKind::SelectRect);
        }
        if icon_button(
            ui,
            Icon::VerticalSpace,
            active == ToolKind::VerticalSpace,
            true,
            &format!("{} (Ctrl+Shift+V)", tr.vertical_space),
        )
        .clicked()
        {
            app.set_tool(ToolKind::VerticalSpace);
        }
        if icon_button(ui, Icon::Hand, active == ToolKind::Hand, true, &format!("{} (Ctrl+Shift+A)", tr.hand)).clicked() {
            app.set_tool(ToolKind::Hand);
        }

        ui.separator();
        if icon_button(ui, Icon::DefaultTool, false, true, &format!("{} (Pen)", tr.freehand)).clicked() {
            app.set_tool(ToolKind::Pen);
            app.settings.tools.drawing_type = DrawingType::Default;
        }

        ui.separator();
        let cur_sz = app.settings.tools.current_size();
        for (sz, rad) in [
            (ToolSize::VeryFine, 1.5),
            (ToolSize::Fine, 2.5),
            (ToolSize::Medium, 3.8),
            (ToolSize::Thick, 5.2),
            (ToolSize::VeryThick, 7.0),
        ] {
            if size_dot_button(ui, rad, cur_sz == sz, i18n::tool_size_label(lang, sz)).clicked() {
                app.settings.tools.set_current_size(sz);
            }
        }

        ui.separator();
        let fill_on = app.settings.tools.current_fill();
        if icon_button(ui, Icon::Fill, fill_on, true, tr.fill).clicked() {
            app.settings.tools.set_current_fill(!fill_on);
        }

        ui.separator();
        let cur_col = app.settings.tools.current_color();
        for (col, name) in XOURNAL_PALETTE {
            let is_active = cur_col.r == col.r && cur_col.g == col.g && cur_col.b == col.b;
            if color_swatch_button(ui, col.to_egui_opaque(), is_active, name).clicked() {
                app.settings.tools.set_current_color(col);
                app.apply_color_to_selection(col);
            }
        }
        let mut rgba = [cur_col.r, cur_col.g, cur_col.b];
        if ui
            .color_edit_button_srgb(&mut rgba)
            .on_hover_text("Color")
            .changed()
        {
            let c = Color::rgb(rgba[0], rgba[1], rgba[2]);
            app.settings.tools.set_current_color(c);
            app.apply_color_to_selection(c);
        }
    });
}

pub fn draw_left_toolbar(app: &mut RustnoteApp, ui: &mut Ui) {
    let tr = i18n::strings(app.settings.language);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;

        if icon_button(ui, Icon::ExportPdf, false, true, tr.export_pdf).clicked() {
            app.export_pdf_dialog();
        }
        if icon_button(ui, Icon::Print, false, true, &format!("{} (Ctrl+P)", tr.print)).clicked() {
            app.open_print_dialog();
        }
        if icon_button(
            ui,
            Icon::Delete,
            false,
            !app.tab().selected_indices.is_empty(),
            &format!("{} (Del)", tr.delete),
        )
        .clicked()
        {
            app.delete_selection();
        }

        ui.separator();
        if icon_button(ui, Icon::GotoPage, false, true, &format!("{} (Ctrl+G)", tr.goto_page)).clicked() {
            app.dialogs.goto_page_open = true;
            app.dialogs.goto_page_input = (app.tab().current_page + 1).to_string();
        }

        ui.separator();
        let dt = app.settings.tools.drawing_type;
        for (kind, icon, tip) in [
            (DrawingType::Rectangle, Icon::DrawRect, &format!("{} (Ctrl+2)", tr.rect)),
            (DrawingType::Ellipse, Icon::DrawEllipse, &format!("{} (Ctrl+3)", tr.ellipse)),
            (DrawingType::Arrow, Icon::DrawArrow, &format!("{} (Ctrl+4)", tr.arrow)),
            (DrawingType::DoubleArrow, Icon::DrawDoubleArrow, &format!("{} (Ctrl+5)", tr.double_arrow)),
            (DrawingType::CoordinateSystem, Icon::DrawCoords, &format!("{} (Ctrl+6)", tr.coord_system)),
            (DrawingType::Line, Icon::DrawLine, &format!("{} (Ctrl+7)", tr.line)),
            (DrawingType::Spline, Icon::DrawSpline, &format!("{} (Ctrl+8)", tr.spline)),
        ] {
            if icon_button(ui, icon, dt == kind, true, tip).clicked() {
                app.settings.tools.drawing_type = if dt == kind {
                    DrawingType::Default
                } else {
                    kind
                };
                if app.settings.tools.active != ToolKind::Pen
                    && app.settings.tools.active != ToolKind::Highlighter
                {
                    app.set_tool(ToolKind::Pen);
                }
            }
        }

        ui.separator();
        let active = app.settings.tools.active;
        if icon_button(ui, Icon::SelectLasso, active == ToolKind::SelectRegion, true, &format!("{} (Ctrl+Shift+G)", tr.select_region)).clicked() {
            app.set_tool(ToolKind::SelectRegion);
        }
        if icon_button(ui, Icon::SelectRect, active == ToolKind::SelectRect, true, &format!("{} (Ctrl+Shift+R)", tr.select_rect)).clicked() {
            app.set_tool(ToolKind::SelectRect);
        }
        if icon_button(ui, Icon::SelectObject, active == ToolKind::SelectObject, true, &format!("{} (Ctrl+Shift+O)", tr.select_object)).clicked() {
            app.set_tool(ToolKind::SelectObject);
        }

        ui.separator();
        if icon_button(ui, Icon::LayerPrev, false, true, tr.prev_layer).clicked() {
            app.step_layer(-1);
        }
        if icon_button(ui, Icon::LayerNext, false, true, tr.next_layer).clicked() {
            app.step_layer(1);
        }
        if icon_button(ui, Icon::LayerTop, false, true, tr.top_layer).clicked() {
            app.goto_top_layer();
        }
    });
}

pub fn draw_bottom_toolbar(app: &mut RustnoteApp, ui: &mut Ui) {
    let tr = i18n::strings(app.settings.language);
    let pal = theme::palette(app.settings.theme);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        ui.label(tr.page_lbl);
        let total = app.tab().doc.pages.len().max(1);
        let cur_page = app.tab().current_page;
        let mut p_num = cur_page + 1;
        if ui
            .add(egui::DragValue::new(&mut p_num).range(1..=total).speed(0.1))
            .changed()
        {
            app.goto_page(p_num - 1);
        }
        ui.label(format!("{} {total}", tr.of_lbl));

        ui.separator();
        let (layer_names, active_layer) = if let Some(p) = app.tab().doc.pages.get(cur_page) {
            let names: Vec<String> = p
                .layers
                .iter()
                .enumerate()
                .map(|(i, l)| l.display_name(i))
                .collect();
            (names, p.active_layer)
        } else {
            (vec!["Layer 1".to_string()], 0)
        };
        let cur_label = layer_names
            .get(active_layer)
            .cloned()
            .unwrap_or_else(|| "Layer 1".to_string());
        ui.label(tr.layer_lbl);
        egui::ComboBox::from_id_salt("bottom_layer_cb")
            .width(110.0)
            .selected_text(cur_label)
            .show_ui(ui, |ui| {
                for (i, name) in layer_names.iter().enumerate().rev() {
                    if ui.selectable_label(i == active_layer, name).clicked() {
                        if let Some(p) = app.tab_mut().doc.pages.get_mut(cur_page) {
                            p.active_layer = i;
                        }
                    }
                }
            });

        if app.input.is_stylus_eraser() {
            ui.separator();
            ui.colored_label(pal.badge_color, tr.stylus_eraser_badge);
        }

        if let Some((msg, _)) = &app.status_msg {
            ui.separator();
            ui.weak(msg);
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if icon_button(ui, Icon::ZoomIn, false, true, &format!("{} (Ctrl++)", tr.zoom_in)).clicked() {
                app.zoom_step(1.0);
            }
            let mut pct = (app.tab().zoom * 100.0).round();
            if ui
                .add(
                    egui::Slider::new(&mut pct, 25.0..=400.0)
                        .show_value(true)
                        .suffix("%")
                        .max_decimals(0),
                )
                .changed()
            {
                let tab = app.tab_mut();
                tab.zoom = (pct / 100.0).clamp(0.25, 4.0);
                tab.zoom_fit = false;
            }
            if icon_button(ui, Icon::ZoomOut, false, true, &format!("{} (Ctrl+-)", tr.zoom_out)).clicked() {
                app.zoom_step(-1.0);
            }
            if icon_button(ui, Icon::ZoomFit, app.tab().zoom_fit, true, tr.zoom_fit).clicked() {
                app.tab_mut().zoom_fit = true;
            }
            if icon_button(ui, Icon::Zoom100, false, true, tr.zoom_100).clicked() {
                let tab = app.tab_mut();
                tab.zoom = 1.0;
                tab.zoom_fit = false;
            }
        });
    });
}
