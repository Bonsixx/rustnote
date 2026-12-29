use crate::app::RustnoteApp;
use crate::i18n;
use crate::model::{LineStyle, SolidStyle, ToolSize};
use crate::settings::PageLayoutMode;
use crate::theme::ThemeId;
use crate::tools::{DrawingType, EraserMode, ToolKind};
use egui::{MenuBar, Ui};

pub fn draw_menubar(app: &mut RustnoteApp, ui: &mut Ui) {
    let lang = app.settings.language;
    let tr = i18n::strings(lang);

    MenuBar::new().ui(ui, |ui| {
        // FILE
        ui.menu_button(tr.menu_file, |ui| {
            if ui.button(format!("{}\tCtrl+T", tr.new_tab)).clicked() {
                app.new_tab();
                ui.close();
            }
            if ui
                .add_enabled(
                    !app.closed_tabs.is_empty(),
                    egui::Button::new(format!("{}\tCtrl+Shift+T", tr.reopen_tab)),
                )
                .clicked()
            {
                app.reopen_closed_tab();
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+O", tr.open)).clicked() {
                app.open_dialog();
                ui.close();
            }
            if ui.button(tr.annotate_pdf).clicked() {
                app.open_pdf_dialog();
                ui.close();
            }
            if ui.button(tr.merge_files).clicked() {
                app.merge_files_dialog();
                ui.close();
            }
            if ui.button(tr.insert_image).clicked() {
                app.insert_image_dialog();
                ui.close();
            }
            ui.menu_button(tr.recent_docs, |ui| {
                if app.settings.recent_files.is_empty() {
                    ui.label(tr.empty);
                } else {
                    let recents = app.settings.recent_files.clone();
                    for path in recents {
                        let name = std::path::Path::new(&path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or(&path);
                        if ui.button(name).on_hover_text(&path).clicked() {
                            app.open_path(std::path::Path::new(&path));
                            ui.close();
                        }
                    }
                }
            });
            ui.separator();
            if ui.button(format!("{}\tCtrl+S", tr.save)).clicked() {
                app.save();
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+Shift+S", tr.save_as)).clicked() {
                app.save_as_dialog();
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+W", tr.close_tab)).clicked() {
                app.request_close_tab(app.active_tab);
                ui.close();
            }
            ui.separator();
            if ui.button(tr.export_pdf).clicked() {
                app.export_pdf_dialog();
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+E", tr.export_png)).clicked() {
                app.export_png_dialog();
                ui.close();
            }
            ui.separator();
            if ui.button(format!("{}\tCtrl+P", tr.print)).clicked() {
                app.open_print_dialog();
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+Q", tr.quit)).clicked() {
                app.request_quit = true;
                ui.close();
            }
        });

        // EDIT
        ui.menu_button(tr.menu_edit, |ui| {
            let can_undo = app.tab().undo.can_undo();
            let can_redo = app.tab().undo.can_redo();
            if ui
                .add_enabled(can_undo, egui::Button::new(format!("{}\tCtrl+Z", tr.undo)))
                .clicked()
            {
                app.do_undo();
                ui.close();
            }
            if ui
                .add_enabled(can_redo, egui::Button::new(format!("{}\tCtrl+Y", tr.redo)))
                .clicked()
            {
                app.do_redo();
                ui.close();
            }
            ui.separator();
            let has_sel = !app.tab().selected_indices.is_empty();
            if ui
                .add_enabled(has_sel, egui::Button::new(format!("{}\tCtrl+X", tr.cut)))
                .clicked()
            {
                app.cut_selection();
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+C", tr.copy)).clicked() {
                app.smart_copy();
                ui.close();
            }
            if ui
                .add_enabled(
                    !app.clipboard.is_empty() || app.page_clipboard.is_some(),
                    egui::Button::new(format!("{}\tCtrl+V", tr.paste)),
                )
                .clicked()
            {
                app.smart_paste();
                ui.close();
            }
            ui.separator();
            if ui.button(format!("{}\tCtrl+A", tr.select_all)).clicked() {
                app.select_all();
                ui.close();
            }
            if ui
                .add_enabled(has_sel, egui::Button::new(format!("{}\tDel", tr.delete)))
                .clicked()
            {
                app.delete_selection();
                ui.close();
            }
            ui.separator();
            ui.menu_button(tr.selection_order, |ui| {
                if ui.add_enabled(has_sel, egui::Button::new(tr.bring_front)).clicked() {
                    app.reorder_selection_front();
                    ui.close();
                }
                if ui.add_enabled(has_sel, egui::Button::new(tr.send_back)).clicked() {
                    app.reorder_selection_back();
                    ui.close();
                }
            });
            ui.separator();
            if ui
                .checkbox(&mut app.settings.tools.snap_rotation, tr.snap_rotation)
                .clicked()
            {
                app.settings.save();
            }
            if ui
                .checkbox(&mut app.settings.tools.snap_grid, tr.snap_grid)
                .clicked()
            {
                app.settings.save();
            }
            ui.separator();
            if ui.button(tr.preferences).clicked() {
                app.dialogs.preferences_open = true;
                ui.close();
            }
        });

        // VIEW
        ui.menu_button(tr.menu_view, |ui| {
            if ui
                .checkbox(&mut app.fullscreen, format!("{}\tF11", tr.fullscreen))
                .clicked()
            {
                app.apply_fullscreen = Some(app.fullscreen);
                ui.close();
            }
            ui.separator();
            if ui
                .checkbox(&mut app.settings.show_toolbar, format!("{}\tF9", tr.show_toolbars))
                .clicked()
            {
                app.settings.save();
            }
            if ui
                .checkbox(&mut app.settings.show_menubar, format!("{}\tF10", tr.show_menubar))
                .clicked()
            {
                app.settings.save();
            }
            if ui
                .checkbox(&mut app.settings.show_sidebar, format!("{}\tF12", tr.show_sidebar))
                .clicked()
            {
                app.settings.save();
            }
            ui.separator();
            ui.menu_button(tr.theme, |ui| {
                ui.small(tr.dark_themes);
                for t in ThemeId::DARK {
                    if ui
                        .selectable_label(app.settings.theme == t, t.label())
                        .clicked()
                    {
                        app.settings.theme = t;
                        app.apply_theme = true;
                        app.settings.save();
                        ui.close();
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
                        app.apply_theme = true;
                        app.settings.save();
                        ui.close();
                    }
                }
            });
            ui.menu_button(tr.page_layout, |ui| {
                for m in PageLayoutMode::ALL {
                    if ui
                        .selectable_label(
                            app.settings.page_layout == m,
                            i18n::page_layout_label(lang, m),
                        )
                        .clicked()
                    {
                        app.settings.page_layout = m;
                        app.tab_mut().zoom_fit = true;
                        app.settings.save();
                        ui.close();
                    }
                }
            });
            if ui
                .checkbox(
                    &mut app.settings.night_pdf_mode,
                    format!("{}\tCtrl+Shift+I", tr.night_pdf),
                )
                .clicked()
            {
                app.settings.save();
            }
            ui.separator();
            if ui.button(format!("{}\tCtrl++", tr.zoom_in)).clicked() {
                app.zoom_step(1.0);
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+-", tr.zoom_out)).clicked() {
                app.zoom_step(-1.0);
                ui.close();
            }
            if ui.button(tr.zoom_100).clicked() {
                let tab = app.tab_mut();
                tab.zoom = 1.0;
                tab.zoom_fit = false;
                ui.close();
            }
            if ui.button(tr.zoom_fit).clicked() {
                app.tab_mut().zoom_fit = true;
                ui.close();
            }
        });

        // NAVIGATION
        ui.menu_button(tr.menu_nav, |ui| {
            let cur_page = app.tab().current_page;
            let total_pages = app.tab().doc.pages.len();
            if ui.button(format!("{}\tCtrl+Home", tr.first_page)).clicked() {
                app.goto_page(0);
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+PgUp", tr.prev_page)).clicked() {
                app.goto_page(cur_page.saturating_sub(1));
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+G", tr.goto_page)).clicked() {
                app.dialogs.goto_page_open = true;
                app.dialogs.goto_page_input = (cur_page + 1).to_string();
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+PgDn", tr.next_page)).clicked() {
                app.goto_page((cur_page + 1).min(total_pages - 1));
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+End", tr.last_page)).clicked() {
                app.goto_page(total_pages - 1);
                ui.close();
            }
            ui.separator();
            if ui.button(format!("{}\tShift+PgDn", tr.prev_layer)).clicked() {
                app.step_layer(-1);
                ui.close();
            }
            if ui.button(format!("{}\tShift+PgUp", tr.next_layer)).clicked() {
                app.step_layer(1);
                ui.close();
            }
            if ui.button(tr.top_layer).clicked() {
                app.goto_top_layer();
                ui.close();
            }
            ui.separator();
            if ui
                .button(format!("{}\tCtrl+Shift+PgDn", tr.next_annotated))
                .clicked()
            {
                app.goto_annotated_page(true);
                ui.close();
            }
            if ui
                .button(format!("{}\tCtrl+Shift+PgUp", tr.prev_annotated))
                .clicked()
            {
                app.goto_annotated_page(false);
                ui.close();
            }
        });

        // JOURNAL
        ui.menu_button(tr.menu_journal, |ui| {
            let cur_page = app.tab().current_page;
            let total_pages = app.tab().doc.pages.len();
            if ui.button(tr.new_page_before).clicked() {
                app.insert_page(cur_page);
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+D", tr.new_page_after)).clicked() {
                app.insert_page(cur_page + 1);
                ui.close();
            }
            if ui.button(tr.new_page_end).clicked() {
                app.insert_page(total_pages);
                ui.close();
            }
            ui.separator();
            if ui.button(tr.copy_page).clicked() {
                app.copy_page(cur_page);
                ui.close();
            }
            if ui
                .add_enabled(
                    app.page_clipboard.is_some(),
                    egui::Button::new(tr.paste_page_after),
                )
                .clicked()
            {
                app.paste_page_at(cur_page + 1);
                ui.close();
            }
            if ui.button(tr.duplicate_page).clicked() {
                app.duplicate_current_page();
                ui.close();
            }
            if ui.button(tr.move_page_up).clicked() {
                app.move_current_page(-1);
                ui.close();
            }
            if ui.button(tr.move_page_down).clicked() {
                app.move_current_page(1);
                ui.close();
            }
            if ui
                .add_enabled(
                    total_pages > 1,
                    egui::Button::new(format!("{}\tCtrl+Shift+Del", tr.delete_page)),
                )
                .clicked()
            {
                app.delete_current_page();
                ui.close();
            }
            ui.separator();
            if ui.button(format!("{}\tCtrl+L", tr.add_layer_above)).clicked() {
                app.add_layer(true);
                ui.close();
            }
            if ui.button(tr.add_layer_below).clicked() {
                app.add_layer(false);
                ui.close();
            }
            if ui
                .button(format!("{}\tCtrl+Shift+L", tr.delete_layer))
                .clicked()
            {
                app.delete_active_layer();
                ui.close();
            }
            if ui
                .button(format!("{}\tCtrl+M", tr.merge_layer_down))
                .clicked()
            {
                app.merge_layer_down();
                ui.close();
            }
            if ui.button(format!("{}\tCtrl+R", tr.rename_layer)).clicked() {
                app.open_rename_layer_dialog();
                ui.close();
            }
            ui.separator();
            if ui.button(tr.toggle_orientation).clicked() {
                app.toggle_current_page_orientation();
                ui.close();
            }
            if ui.button(tr.paper_format).clicked() {
                app.open_paper_format_dialog();
                ui.close();
            }
            if ui.button(tr.paper_color).clicked() {
                app.open_paper_color_dialog();
                ui.close();
            }
            ui.menu_button(tr.paper_bg, |ui| {
                for style in SolidStyle::ALL {
                    if ui.button(i18n::solid_style_label(lang, style)).clicked() {
                        app.set_current_page_bg_style(style);
                        ui.close();
                    }
                }
                ui.separator();
                if ui.button(tr.chalkboard_green).clicked() {
                    app.apply_chalkboard_preset(crate::model::Color::rgb(20, 35, 30));
                    ui.close();
                }
                if ui.button(tr.chalkboard_black).clicked() {
                    app.apply_chalkboard_preset(crate::model::Color::rgb(18, 20, 23));
                    ui.close();
                }
                ui.separator();
                ui.menu_button(tr.apply_all_pages, |ui| {
                    for style in SolidStyle::ALL {
                        if ui.button(i18n::solid_style_label(lang, style)).clicked() {
                            app.set_all_pages_bg_style(style);
                            ui.close();
                        }
                    }
                });
            });
        });

        // TOOLS
        ui.menu_button(tr.menu_tools, |ui| {
            let active = app.settings.tools.active;
            if ui
                .selectable_label(active == ToolKind::Pen, format!("{}\tCtrl+Shift+P", tr.pen))
                .clicked()
            {
                app.set_tool(ToolKind::Pen);
                ui.close();
            }
            if ui
                .selectable_label(
                    active == ToolKind::Eraser,
                    format!("{}\tCtrl+Shift+E", tr.eraser),
                )
                .clicked()
            {
                app.set_tool(ToolKind::Eraser);
                ui.close();
            }
            if ui
                .selectable_label(
                    active == ToolKind::Highlighter,
                    format!("{}\tCtrl+Shift+H", tr.highlighter),
                )
                .clicked()
            {
                app.set_tool(ToolKind::Highlighter);
                ui.close();
            }
            if ui
                .selectable_label(active == ToolKind::Text, format!("{}\tCtrl+Alt+T", tr.text))
                .clicked()
            {
                app.set_tool(ToolKind::Text);
                ui.close();
            }
            if ui
                .selectable_label(active == ToolKind::Laser, format!("{}\tCtrl+Shift+K", tr.laser))
                .clicked()
            {
                app.set_tool(ToolKind::Laser);
                ui.close();
            }
            ui.checkbox(&mut app.ruler.visible, tr.ruler);
            ui.separator();
            ui.menu_button(tr.drawing_type, |ui| {
                let dt = app.settings.tools.drawing_type;
                for (kind, label) in [
                    (DrawingType::Default, tr.freehand.to_string()),
                    (DrawingType::Rectangle, format!("{}\tCtrl+2", tr.rect)),
                    (DrawingType::Ellipse, format!("{}\tCtrl+3", tr.ellipse)),
                    (DrawingType::Arrow, format!("{}\tCtrl+4", tr.arrow)),
                    (DrawingType::DoubleArrow, format!("{}\tCtrl+5", tr.double_arrow)),
                    (DrawingType::CoordinateSystem, format!("{}\tCtrl+6", tr.coord_system)),
                    (DrawingType::Line, format!("{}\tCtrl+7", tr.line)),
                    (DrawingType::Spline, format!("{}\tCtrl+8", tr.spline)),
                ] {
                    if ui.selectable_label(dt == kind, label).clicked() {
                        app.settings.tools.drawing_type = kind;
                        ui.close();
                    }
                }
            });
            if ui
                .checkbox(&mut app.settings.shape_recognizer, tr.shape_recognition)
                .clicked()
            {
                app.settings.save();
            }
            ui.separator();
            if ui
                .selectable_label(
                    active == ToolKind::SelectRect,
                    format!("{}\tCtrl+Shift+R", tr.select_rect),
                )
                .clicked()
            {
                app.set_tool(ToolKind::SelectRect);
                ui.close();
            }
            if ui
                .selectable_label(
                    active == ToolKind::SelectRegion,
                    format!("{}\tCtrl+Shift+G", tr.select_region),
                )
                .clicked()
            {
                app.set_tool(ToolKind::SelectRegion);
                ui.close();
            }
            if ui
                .selectable_label(
                    active == ToolKind::SelectObject,
                    format!("{}\tCtrl+Shift+O", tr.select_object),
                )
                .clicked()
            {
                app.set_tool(ToolKind::SelectObject);
                ui.close();
            }
            if ui
                .selectable_label(
                    active == ToolKind::VerticalSpace,
                    format!("{}\tCtrl+Shift+V", tr.vertical_space),
                )
                .clicked()
            {
                app.set_tool(ToolKind::VerticalSpace);
                ui.close();
            }
            if ui
                .selectable_label(active == ToolKind::Hand, format!("{}\tCtrl+Shift+A", tr.hand))
                .clicked()
            {
                app.set_tool(ToolKind::Hand);
                ui.close();
            }
            ui.separator();
            ui.menu_button(tr.pen_options, |ui| {
                for s in ToolSize::ALL {
                    if ui
                        .selectable_label(
                            app.settings.tools.pen_size == s,
                            i18n::tool_size_label(lang, s),
                        )
                        .clicked()
                    {
                        app.settings.tools.pen_size = s;
                        ui.close();
                    }
                }
                ui.separator();
                for ls in [
                    LineStyle::Plain,
                    LineStyle::Dash,
                    LineStyle::DashDot,
                    LineStyle::Dot,
                ] {
                    if ui
                        .selectable_label(
                            app.settings.tools.pen_style == ls,
                            i18n::line_style_label(lang, &ls),
                        )
                        .clicked()
                    {
                        app.settings.tools.pen_style = ls;
                        ui.close();
                    }
                }
                ui.separator();
                ui.checkbox(&mut app.settings.tools.pen_fill, tr.fill);
            });
            ui.menu_button(tr.eraser_options, |ui| {
                for s in ToolSize::ALL {
                    if ui
                        .selectable_label(
                            app.settings.tools.eraser_size == s,
                            i18n::tool_size_label(lang, s),
                        )
                        .clicked()
                    {
                        app.settings.tools.eraser_size = s;
                        ui.close();
                    }
                }
                ui.separator();
                for m in [
                    EraserMode::Standard,
                    EraserMode::Whiteout,
                    EraserMode::DeleteStroke,
                ] {
                    if ui
                        .selectable_label(
                            app.settings.tools.eraser_mode == m,
                            i18n::eraser_mode_label(lang, m),
                        )
                        .clicked()
                    {
                        app.settings.tools.eraser_mode = m;
                        ui.close();
                    }
                }
            });
            ui.menu_button(tr.highlighter_options, |ui| {
                for s in ToolSize::ALL {
                    if ui
                        .selectable_label(
                            app.settings.tools.highlighter_size == s,
                            i18n::tool_size_label(lang, s),
                        )
                        .clicked()
                    {
                        app.settings.tools.highlighter_size = s;
                        ui.close();
                    }
                }
                ui.separator();
                ui.checkbox(&mut app.settings.tools.highlighter_fill, tr.fill);
            });
        });

        // HELP
        ui.menu_button(tr.menu_help, |ui| {
            ui.checkbox(&mut app.input.debug_overlay, tr.debug_overlay);
            if ui.button(tr.setup_wizard).clicked() {
                app.dialogs.wizard_open = true;
                ui.close();
            }
            ui.separator();
            if ui.button(tr.about).clicked() {
                app.dialogs.about_open = true;
                ui.close();
            }
        });
    });
}
