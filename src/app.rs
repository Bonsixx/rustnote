use crate::autosave;
use crate::canvas;
use crate::export;
use crate::input::InputTracker;
use crate::model::*;
use crate::render::PageCache;
use crate::settings::AppSettings;
use crate::tools::*;
use crate::ui::dialogs::DialogState;
use crate::ui::sidebar::SidebarTab;
use crate::ui::{dialogs, menubar, sidebar, tabs, toolbar};
use crate::undo::{UndoAction, UndoStack};
use crate::xopp;
use std::path::Path;
use std::time::Instant;

pub struct TextEditState {
    pub page_idx: usize,
    pub x: f64,
    pub y: f64,
    pub content: String,
    pub color: Color,
    pub size: f64,
    pub font: String,
}

pub enum ActiveDrag {
    Draw {
        page_idx: usize,
        points: Vec<Point>,
        tool: StrokeTool,
    },
    Shape {
        page_idx: usize,
        kind: DrawingType,
        start: (f64, f64),
        end: (f64, f64),
        tool: StrokeTool,
    },
    Erase {
        page_idx: usize,
        layer_idx: usize,
        before: Vec<Element>,
        modified: bool,
        whiteout_pts: Vec<Point>,
    },
    SelectRect {
        page_idx: usize,
        start: (f64, f64),
        end: (f64, f64),
    },
    SelectLasso {
        page_idx: usize,
        points: Vec<(f64, f64)>,
    },
    MoveSelection {
        page_idx: usize,
        layer_idx: usize,
        last: (f64, f64),
        before: Vec<Element>,
    },
    ResizeSelection {
        page_idx: usize,
        layer_idx: usize,
        anchor: (f64, f64),
        orig_bbox: Rect,
        before: Vec<Element>,
        corner_mask: (i8, i8),
        keep_aspect: bool,
    },
    RotateSelection {
        page_idx: usize,
        layer_idx: usize,
        center: (f64, f64),
        start_angle: f64,
        before: Vec<Element>,
    },
    VerticalSpace {
        page_idx: usize,
        layer_idx: usize,
        y_start: f64,
        y_cur: f64,
        before: Vec<Element>,
    },
    Pan {
        last_pos: egui::Pos2,
    },
    Laser {
        page_idx: usize,
    },
    MoveRuler {
        last_pt: (f64, f64),
    },
    RotateRuler {
        pivot: (f64, f64),
    },
}

#[derive(Clone, Copy, Debug)]
pub struct LaserPoint {
    pub page_idx: usize,
    pub x: f64,
    pub y: f64,
    pub time: Instant,
}

#[derive(Clone, Debug, Default)]
pub struct LaserTrail {
    pub points: Vec<LaserPoint>,
}

#[derive(Clone, Copy, Debug)]
pub struct RulerState {
    pub visible: bool,
    pub center_x: f64,
    pub center_y: f64,
    pub angle_rad: f64,
    pub length: f64,
}

impl Default for RulerState {
    fn default() -> Self {
        Self {
            visible: false,
            center_x: 300.0,
            center_y: 350.0,
            angle_rad: 0.0,
            length: 340.0,
        }
    }
}

impl RulerState {
    /// Returns the top edge endpoints `(p0, p1)` in page coordinates.
    pub fn top_edge(&self) -> ((f64, f64), (f64, f64)) {
        let half_len = self.length * 0.5;
        let half_h = 17.0;
        let (sin, cos) = self.angle_rad.sin_cos();
        let nx = sin * half_h;
        let ny = -cos * half_h;
        let p0 = (self.center_x - cos * half_len + nx, self.center_y - sin * half_len + ny);
        let p1 = (self.center_x + cos * half_len + nx, self.center_y + sin * half_len + ny);
        (p0, p1)
    }

    /// Snap a point onto the ruler's top edge if within `tol_pt` distance.
    pub fn snap_to_top_edge(&self, x: f64, y: f64, tol_pt: f64) -> Option<(f64, f64)> {
        if !self.visible {
            return None;
        }
        let ((x0, y0), (x1, y1)) = self.top_edge();
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len_sq = dx * dx + dy * dy;
        if len_sq < 1e-6 {
            return None;
        }
        let t = (((x - x0) * dx + (y - y0) * dy) / len_sq).clamp(0.0, 1.0);
        let proj_x = x0 + t * dx;
        let proj_y = y0 + t * dy;
        if (x - proj_x).hypot(y - proj_y) <= tol_pt {
            Some((proj_x, proj_y))
        } else {
            None
        }
    }

    /// Position of the circular rotation handle at the right end of the ruler.
    pub fn rotate_handle(&self) -> (f64, f64) {
        let (sin, cos) = self.angle_rad.sin_cos();
        let offset = self.length * 0.5 + 18.0;
        (self.center_x + cos * offset, self.center_y + sin * offset)
    }

    /// Hit test against the ruler body rectangle in page coordinates.
    pub fn contains_point(&self, x: f64, y: f64) -> bool {
        if !self.visible {
            return false;
        }
        let (sin, cos) = self.angle_rad.sin_cos();
        let dx = x - self.center_x;
        let dy = y - self.center_y;
        let lx = dx * cos + dy * sin;
        let ly = -dx * sin + dy * cos;
        lx.abs() <= self.length * 0.5 && ly.abs() <= 17.0
    }
}

pub struct DocumentTab {
    pub tab_id: u64,
    pub doc: Document,
    pub undo: UndoStack,
    pub current_page: usize,
    pub zoom: f32,
    pub last_zoom: f32,
    pub zoom_fit: bool,
    pub scroll_to_page: Option<usize>,
    pub pending_scroll_offset: Option<egui::Vec2>,
    pub last_scroll_offset: egui::Vec2,
    pub selected_indices: Vec<usize>,
    pub editing_text: Option<TextEditState>,
    pub drag: Option<ActiveDrag>,
    pub active_tool: ToolKind,
    pub last_autosave: Instant,
    pub autosave_rev: u64,
}

impl DocumentTab {
    pub fn new(tab_id: u64, doc: Document, active_tool: ToolKind) -> Self {
        let rev = doc_revision_sum(&doc);
        Self {
            tab_id,
            doc,
            undo: UndoStack::default(),
            current_page: 0,
            zoom: 1.0,
            last_zoom: 1.0,
            zoom_fit: true,
            scroll_to_page: None,
            pending_scroll_offset: None,
            last_scroll_offset: egui::Vec2::ZERO,
            selected_indices: Vec::new(),
            editing_text: None,
            drag: None,
            active_tool,
            last_autosave: Instant::now(),
            autosave_rev: rev,
        }
    }

    pub fn display_title(&self) -> String {
        let base = self
            .doc
            .filename
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .or_else(|| {
                self.doc
                    .pdf_bg_path
                    .as_deref()
                    .and_then(|s| Path::new(s).file_name())
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| format!("Senza titolo {}", self.tab_id));
        if self.doc.dirty {
            format!("*{base}")
        } else {
            base
        }
    }

    pub fn is_pristine_blank(&self) -> bool {
        self.doc.filename.is_none()
            && !self.doc.dirty
            && self.doc.pages.len() == 1
            && self.doc.pages[0].is_empty_blank()
    }
}

pub fn doc_revision_sum(doc: &Document) -> u64 {
    let mut sum = doc.pages.len() as u64;
    for p in &doc.pages {
        sum = sum.wrapping_add(p.revision);
        sum = sum.wrapping_add(p.layers.len() as u64);
    }
    sum
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardKind {
    None,
    Elements,
    Page,
}

pub struct RustnoteApp {
    pub tabs: Vec<DocumentTab>,
    pub active_tab: usize,
    pub next_tab_id: u64,
    pub settings: AppSettings,
    pub cache: PageCache,
    pub input: InputTracker,
    pub dialogs: DialogState,
    pub sidebar_tab: SidebarTab,
    pub fullscreen: bool,
    pub apply_fullscreen: Option<bool>,
    pub apply_theme: bool,
    pub request_quit: bool,
    pub pending_close_tab: Option<usize>,
    pub sidebar_drag_page: Option<usize>,
    pub clipboard: Vec<Element>,
    pub page_clipboard: Option<Page>,
    pub last_copy_kind: ClipboardKind,
    pub pending_clipboard_marker: bool,
    pub closed_tabs: Vec<DocumentTab>,
    pub laser_trails: Vec<LaserTrail>,
    pub ruler: RulerState,
    pub status_msg: Option<(String, Instant)>,
}

impl RustnoteApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_files: Vec<String>) -> Self {
        let settings = AppSettings::load();
        crate::theme::apply_theme(&cc.egui_ctx, settings.theme);

        let initial_doc = Document::new_blank_oriented(
            settings.default_page_style,
            settings.default_page_color,
            settings.default_landscape,
        );
        let recoveries = autosave::scan_recoveries();
        let recovery_open = !recoveries.is_empty();
        let wizard_open = !settings.onboarding_completed;

        let initial_tool = settings.tools.active;
        let mut app = Self {
            tabs: vec![DocumentTab::new(1, initial_doc, initial_tool)],
            active_tab: 0,
            next_tab_id: 2,
            input: InputTracker {
                pressure_sensitivity: settings.pressure_sensitivity,
                min_pressure: settings.min_pressure,
                pressure_multiplier: settings.pressure_multiplier,
                ..Default::default()
            },
            settings,
            cache: PageCache::default(),
            dialogs: DialogState {
                recoveries,
                recovery_open,
                wizard_open,
                ..Default::default()
            },
            sidebar_tab: SidebarTab::Pages,
            fullscreen: false,
            apply_fullscreen: None,
            apply_theme: false,
            request_quit: false,
            pending_close_tab: None,
            sidebar_drag_page: None,
            clipboard: Vec::new(),
            page_clipboard: None,
            last_copy_kind: ClipboardKind::None,
            pending_clipboard_marker: false,
            closed_tabs: Vec::new(),
            laser_trails: Vec::new(),
            ruler: RulerState::default(),
            status_msg: None,
        };

        for f in initial_files {
            app.open_path(Path::new(&f));
        }
        app
    }

    pub fn tab(&self) -> &DocumentTab {
        &self.tabs[self.active_tab]
    }

    pub fn tab_mut(&mut self) -> &mut DocumentTab {
        &mut self.tabs[self.active_tab]
    }

    fn alloc_tab_id(&mut self) -> u64 {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        id
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_msg = Some((msg.into(), Instant::now()));
    }

    fn sync_active_tool(&mut self) {
        if let Some(tab) = self.tabs.get(self.active_tab) {
            self.settings.tools.active = tab.active_tool;
        }
    }

    pub fn set_tool(&mut self, tool: ToolKind) {
        self.tab_mut().active_tool = tool;
        self.settings.tools.active = tool;
        if !tool.is_selection() {
            self.tab_mut().selected_indices.clear();
        }
    }

    // ---- Tab operations ----

    pub fn new_tab(&mut self) {
        let id = self.alloc_tab_id();
        let doc = Document::new_blank_oriented(
            self.settings.default_page_style,
            self.settings.default_page_color,
            self.settings.default_landscape,
        );
        self.tabs.push(DocumentTab::new(id, doc, ToolKind::Pen));
        self.active_tab = self.tabs.len() - 1;
        self.sync_active_tool();
        self.sidebar_drag_page = None;
        self.set_status("Nuova scheda creata");
    }

    pub fn switch_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() && idx != self.active_tab {
            self.commit_text_edit();
            self.active_tab = idx;
            self.sync_active_tool();
            self.sidebar_drag_page = None;
        }
    }

    pub fn cycle_tab(&mut self, delta: isize) {
        let n = self.tabs.len();
        if n <= 1 {
            return;
        }
        let next = (self.active_tab as isize + delta).rem_euclid(n as isize) as usize;
        self.switch_tab(next);
    }

    pub fn request_close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs[idx].doc.dirty {
            self.pending_close_tab = Some(idx);
        } else {
            self.force_close_tab(idx);
        }
    }

    pub fn force_close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let removed = self.tabs.remove(idx);
        autosave::clear_autosave(removed.tab_id);
        self.cache.evict_tab(removed.tab_id);
        if !removed.is_pristine_blank() {
            if self.closed_tabs.len() >= 10 {
                self.closed_tabs.remove(0);
            }
            self.closed_tabs.push(removed);
        }
        self.sidebar_drag_page = None;
        if self.tabs.is_empty() {
            let id = self.alloc_tab_id();
            let doc = Document::new_blank_oriented(
                self.settings.default_page_style,
                self.settings.default_page_color,
                self.settings.default_landscape,
            );
            self.tabs.push(DocumentTab::new(id, doc, ToolKind::Pen));
            self.active_tab = 0;
        } else if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        } else if idx < self.active_tab {
            self.active_tab -= 1;
        }
        self.sync_active_tool();
    }

    pub fn reopen_closed_tab(&mut self) {
        if let Some(mut tab) = self.closed_tabs.pop() {
            tab.tab_id = self.alloc_tab_id();
            tab.drag = None;
            tab.editing_text = None;
            self.tabs.push(tab);
            self.active_tab = self.tabs.len() - 1;
            self.sync_active_tool();
            self.set_status("Closed tab reopened");
        }
    }

    pub fn save_tab(&mut self, idx: usize) -> bool {
        if idx >= self.tabs.len() {
            return false;
        }
        let prev = self.active_tab;
        self.active_tab = idx;
        let ok = self.save();
        self.active_tab = prev.min(self.tabs.len().saturating_sub(1));
        ok
    }

    pub fn make_stroke(&self, tool: StrokeTool, points: Vec<Point>) -> Stroke {
        let (color, width, fill_on, fill_alpha, style) = if tool == StrokeTool::Highlighter {
            (
                self.settings.tools.highlighter_color.with_alpha(0x7f),
                self.settings.tools.highlighter_size.highlighter_width(),
                self.settings.tools.highlighter_fill,
                self.settings.tools.highlighter_fill_alpha,
                LineStyle::Plain,
            )
        } else {
            (
                self.settings.tools.pen_color,
                self.settings.tools.pen_size.pen_width(),
                self.settings.tools.pen_fill,
                self.settings.tools.pen_fill_alpha,
                self.settings.tools.pen_style.clone(),
            )
        };
        Stroke {
            tool,
            color,
            width,
            points,
            cap_style: CapStyle::Round,
            line_style: style,
            fill: if fill_on { fill_alpha as i32 } else { -1 },
            audio_fn: None,
            audio_ts: None,
        }
    }

    pub fn apply_eraser_at(&mut self, page_idx: usize, layer_idx: usize, x: f64, y: f64) {
        let mode = self.settings.tools.eraser_mode;
        if mode == EraserMode::Whiteout {
            return;
        }
        let radius = self.settings.tools.eraser_size.eraser_width() * 0.5;
        let tab = self.tab_mut();
        let Some(page) = tab.doc.pages.get_mut(page_idx) else {
            return;
        };
        let Some(layer) = page.layers.get_mut(layer_idx) else {
            return;
        };

        let mut changed = false;
        let mut new_elems: Vec<Element> = Vec::with_capacity(layer.elements.len());
        for el in std::mem::take(&mut layer.elements) {
            match el {
                Element::Stroke(s) => match mode {
                    EraserMode::DeleteStroke => {
                        if stroke_hits_circle(&s, x, y, radius) {
                            changed = true;
                        } else {
                            new_elems.push(Element::Stroke(s));
                        }
                    }
                    EraserMode::Standard => {
                        if let Some(pieces) = split_stroke_with_circle(&s, x, y, radius) {
                            changed = true;
                            for p in pieces {
                                new_elems.push(Element::Stroke(p));
                            }
                        } else {
                            new_elems.push(Element::Stroke(s));
                        }
                    }
                    EraserMode::Whiteout => new_elems.push(Element::Stroke(s)),
                },
                other => new_elems.push(other),
            }
        }
        layer.elements = new_elems;
        if changed {
            page.mark_dirty();
            tab.doc.dirty = true;
            if let Some(ActiveDrag::Erase { modified, .. }) = &mut tab.drag {
                *modified = true;
            }
        }
    }

    pub fn commit_text_edit(&mut self) {
        let tab = self.tab_mut();
        if let Some(te) = tab.editing_text.take() {
            if !te.content.trim().is_empty() {
                let elem = Element::Text(TextElement {
                    font: te.font,
                    size: te.size,
                    x: te.x,
                    y: te.y,
                    color: te.color,
                    text: te.content,
                    wrap: None,
                    align: TextAlign::Left,
                    justify: false,
                    matrix: None,
                    audio_fn: None,
                    audio_ts: None,
                });
                let layer_idx = tab.doc.pages[te.page_idx].active_layer;
                tab.doc.pages[te.page_idx].layers[layer_idx]
                    .elements
                    .push(elem.clone());
                tab.doc.pages[te.page_idx].mark_dirty();
                tab.doc.dirty = true;
                tab.undo.push(UndoAction::AddElement {
                    page_idx: te.page_idx,
                    layer_idx,
                    element: elem,
                });
            }
        }
    }

    pub fn point_in_selection_bbox(&self, page_idx: usize, x: f64, y: f64) -> bool {
        let tab = self.tab();
        let Some(page) = tab.doc.pages.get(page_idx) else {
            return false;
        };
        let Some(layer) = page.layers.get(page.active_layer) else {
            return false;
        };
        let mut union: Option<Rect> = None;
        for &ei in &tab.selected_indices {
            if let Some(el) = layer.elements.get(ei) {
                if let Some(b) = el.bbox() {
                    union = Some(match union {
                        Some(u) => u.union(&b),
                        None => b,
                    });
                }
            }
        }
        union.is_some_and(|u| u.contains_point(x, y))
    }

    // ---- File operations ----

    pub fn open_dialog(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("Documenti supportati", &["xopp", "xoj", "pdf"])
            .add_filter("Xournal++ / Xournal", &["xopp", "xoj"])
            .add_filter("PDF", &["pdf"])
            .pick_files()
        {
            for path in paths {
                self.open_path(&path);
            }
        }
    }

    pub fn open_pdf_dialog(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_files()
        {
            for path in paths {
                self.open_pdf_path(&path);
            }
        }
    }

    pub fn open_path(&mut self, path: &Path) {
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        {
            self.open_pdf_path(path);
            return;
        }

        // Focus existing tab if already open
        if let Some(existing) = self
            .tabs
            .iter()
            .position(|t| t.doc.filename.as_deref() == Some(path))
        {
            self.switch_tab(existing);
            self.set_status("File già aperto in questa scheda");
            return;
        }

        match xopp::load_file(path) {
            Ok(doc) => {
                let stats = doc.stats();
                if self.tab().is_pristine_blank() {
                    let tab_id = self.tab().tab_id;
                    let prev_tool = self.tab().active_tool;
                    self.cache.evict_tab(tab_id);
                    self.tabs[self.active_tab] = DocumentTab::new(tab_id, doc, prev_tool);
                } else {
                    let id = self.alloc_tab_id();
                    self.tabs.push(DocumentTab::new(id, doc, ToolKind::Pen));
                    self.active_tab = self.tabs.len() - 1;
                }
                self.sync_active_tool();
                if let Some(s) = path.to_str() {
                    self.settings.push_recent(s);
                    self.settings.save();
                }
                self.set_status(format!(
                    "Aperto ({} pag., {} tratti, {} testi)",
                    stats.pages, stats.strokes, stats.texts
                ));
            }
            Err(e) => {
                self.set_status(format!("Errore apertura: {e}"));
            }
        }
    }

    pub fn open_pdf_path(&mut self, path: &Path) {
        let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let abs_str = abs.to_string_lossy().to_string();

        // Focus existing tab if this PDF is already open for annotation
        if let Some(existing) = self
            .tabs
            .iter()
            .position(|t| t.doc.pdf_bg_path.as_deref() == Some(abs_str.as_str()))
        {
            self.switch_tab(existing);
            self.set_status("PDF già aperto in questa scheda");
            return;
        }

        match crate::pdf_bg::inspect_pdf(&abs) {
            Ok(sizes) => {
                let count = sizes.len();
                let mut doc = Document {
                    pages: Vec::with_capacity(count),
                    filename: None,
                    title: "Xournal++ document - see https://xournalpp.github.io/".to_string(),
                    creator: "Rustnote 0.4.0".to_string(),
                    file_version: 4,
                    preview_b64: None,
                    pdf_bg_path: Some(abs_str.clone()),
                    pdf_bg_attached: false,
                    dirty: false,
                    next_page_id: 1,
                };
                for (i, (w, h)) in sizes.into_iter().enumerate() {
                    let pid = doc.alloc_page_id();
                    doc.pages.push(Page::new(
                        pid,
                        w,
                        h,
                        Background::Pdf {
                            page_no: i + 1,
                            domain: Some("absolute".to_string()),
                            filename: Some(abs_str.clone()),
                        },
                    ));
                }

                if self.tab().is_pristine_blank() {
                    let tab_id = self.tab().tab_id;
                    let prev_tool = self.tab().active_tool;
                    self.cache.evict_tab(tab_id);
                    self.tabs[self.active_tab] = DocumentTab::new(tab_id, doc, prev_tool);
                } else {
                    let id = self.alloc_tab_id();
                    self.tabs.push(DocumentTab::new(id, doc, ToolKind::Pen));
                    self.active_tab = self.tabs.len() - 1;
                }
                self.sync_active_tool();
                self.settings.push_recent(&abs_str);
                self.settings.save();
                self.set_status(format!("PDF aperto ({count} pagine) — salva come .xopp"));
            }
            Err(e) => {
                self.set_status(format!("Errore PDF: {e}"));
            }
        }
    }

    pub fn toggle_current_page_orientation(&mut self) {
        let cur = self.tab().current_page;
        if let Some(p) = self.tab().doc.pages.get(cur) {
            let (w, h) = (p.width, p.height);
            self.set_current_page_size(h, w);
        }
    }

    pub fn apply_wizard_defaults_to_pristine_tab(&mut self) {
        if self.tabs.len() == 1 && self.tab().is_pristine_blank() {
            let (w, h) = if self.settings.default_landscape {
                (A4_HEIGHT, A4_WIDTH)
            } else {
                (A4_WIDTH, A4_HEIGHT)
            };
            let style = self.settings.default_page_style;
            let color = self.settings.default_page_color;
            let tab = self.tab_mut();
            if let Some(p) = tab.doc.pages.get_mut(0) {
                p.width = w;
                p.height = h;
                p.background = Background::Solid {
                    color,
                    style,
                    config: String::new(),
                };
                p.mark_dirty();
            }
            tab.zoom_fit = true;
        }
    }

    pub fn insert_image_dialog(&mut self) {
        let path = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
            .pick_file();
        if let Some(p) = path {
            self.insert_image_file(&p);
        }
    }

    pub fn insert_image_file(&mut self, path: &Path) {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.set_status(format!("Image error: {e}"));
                return;
            }
        };
        let decoded = match image::load_from_memory(&bytes) {
            Ok(img) => img,
            Err(e) => {
                self.set_status(format!("Image decode error: {e}"));
                return;
            }
        };
        let rgba = decoded.to_rgba8();
        let (iw, ih) = rgba.dimensions();
        let is_png = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("png"));
        let png_bytes = if is_png {
            bytes
        } else {
            let mut out = Vec::new();
            let enc = image::codecs::png::PngEncoder::new(&mut out);
            if let Err(e) = image::ImageEncoder::write_image(
                enc,
                rgba.as_raw(),
                iw,
                ih,
                image::ExtendedColorType::Rgba8,
            ) {
                self.set_status(format!("Image encode error: {e}"));
                return;
            }
            out
        };
        self.insert_image_png_bytes(png_bytes, iw, ih);
    }

    pub fn insert_color_image(&mut self, img: &egui::ColorImage) {
        let [w, h] = img.resolution();
        let iw = w as u32;
        let ih = h as u32;
        if iw == 0 || ih == 0 {
            return;
        }
        let mut raw = Vec::with_capacity((iw * ih * 4) as usize);
        for px in img.pixels() {
            raw.extend_from_slice(&px.to_array());
        }
        let mut out = Vec::new();
        let enc = image::codecs::png::PngEncoder::new(&mut out);
        if let Err(e) = image::ImageEncoder::write_image(
            enc,
            &raw,
            iw,
            ih,
            image::ExtendedColorType::Rgba8,
        ) {
            self.set_status(format!("Clipboard image error: {e}"));
            return;
        }
        self.insert_image_png_bytes(out, iw, ih);
    }

    fn insert_image_png_bytes(&mut self, data: Vec<u8>, iw: u32, ih: u32) {
        if iw == 0 || ih == 0 {
            return;
        }
        let cur = self.tab().current_page;
        let (pw, ph) = self
            .tab()
            .doc
            .pages
            .get(cur)
            .map(|p| (p.width, p.height))
            .unwrap_or((A4_WIDTH, A4_HEIGHT));
        let max_w = pw * 0.65;
        let max_h = ph * 0.65;
        let scale = (max_w / iw as f64).min(max_h / ih as f64).min(1.0);
        let dw = (iw as f64 * scale).max(16.0);
        let dh = (ih as f64 * scale).max(16.0);
        let x0 = (pw - dw) * 0.5;
        let y0 = (ph - dh) * 0.5;
        let elem = Element::Image(ImageElement {
            rect: Rect {
                min_x: x0,
                min_y: y0,
                max_x: x0 + dw,
                max_y: y0 + dh,
            },
            data,
            natural_size: Some((iw as f64, ih as f64)),
            matrix: None,
        });
        let tab = self.tab_mut();
        let layer_idx = tab.doc.pages[cur].active_layer;
        let new_idx = tab.doc.pages[cur].layers[layer_idx].elements.len();
        tab.doc.pages[cur].layers[layer_idx]
            .elements
            .push(elem.clone());
        tab.doc.pages[cur].mark_dirty();
        tab.doc.dirty = true;
        tab.selected_indices.clear();
        tab.selected_indices.push(new_idx);
        tab.undo.push(UndoAction::AddElement {
            page_idx: cur,
            layer_idx,
            element: elem,
        });
        self.set_status(format!("Image inserted ({iw}×{ih})"));
    }

    pub fn restore_recovery(&mut self, entry: autosave::RecoveryEntry) {
        match xopp::load_file(&entry.xopp_path) {
            Ok(mut doc) => {
                doc.filename = entry.original_path.as_ref().map(std::path::PathBuf::from);
                doc.dirty = true;
                if self.tab().is_pristine_blank() {
                    let tab_id = self.tab().tab_id;
                    let prev_tool = self.tab().active_tool;
                    self.cache.evict_tab(tab_id);
                    self.tabs[self.active_tab] = DocumentTab::new(tab_id, doc, prev_tool);
                } else {
                    let id = self.alloc_tab_id();
                    self.tabs.push(DocumentTab::new(id, doc, ToolKind::Pen));
                    self.active_tab = self.tabs.len() - 1;
                }
                self.sync_active_tool();
                autosave::discard_recovery(&entry);
                self.set_status(format!("Ripristinato: {}", entry.title));
            }
            Err(e) => {
                self.set_status(format!("Errore ripristino: {e}"));
            }
        }
    }

    pub fn save(&mut self) -> bool {
        let existing_path = self.tab().doc.filename.clone();
        if let Some(path) = existing_path {
            let tab_id = self.tab().tab_id;
            match xopp::save_file(&self.tab().doc, &path) {
                Ok(()) => {
                    let rev = doc_revision_sum(&self.tab().doc);
                    let tab = self.tab_mut();
                    tab.doc.dirty = false;
                    tab.autosave_rev = rev;
                    tab.last_autosave = Instant::now();
                    autosave::clear_autosave(tab_id);
                    self.set_status("Salvato");
                    true
                }
                Err(e) => {
                    self.set_status(format!("Errore salvataggio: {e}"));
                    false
                }
            }
        } else {
            self.save_as_dialog()
        }
    }

    pub fn save_as_dialog(&mut self) -> bool {
        let suggested = self
            .tab()
            .doc
            .filename
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
            .or_else(|| {
                self.tab()
                    .doc
                    .pdf_bg_path
                    .as_deref()
                    .and_then(|s| Path::new(s).file_stem())
                    .and_then(|s| s.to_str())
                    .map(|s| format!("{s}.xopp"))
            })
            .unwrap_or_else(|| "Nota.xopp".to_string());
        let mut dlg = rfd::FileDialog::new()
            .add_filter("Xournal++", &["xopp"])
            .set_file_name(&suggested);
        if self.tab().doc.filename.is_none() {
            if let Some(pdf_dir) = self
                .tab()
                .doc
                .pdf_bg_path
                .as_deref()
                .and_then(|s| Path::new(s).parent())
            {
                dlg = dlg.set_directory(pdf_dir);
            }
        }
        if let Some(mut path) = dlg.save_file() {
            if path.extension().is_none() {
                path.set_extension("xopp");
            }
            let tab_id = self.tab().tab_id;
            match xopp::save_file(&self.tab().doc, &path) {
                Ok(()) => {
                    if let Some(s) = path.to_str() {
                        self.settings.push_recent(s);
                        self.settings.save();
                    }
                    let rev = doc_revision_sum(&self.tab().doc);
                    let tab = self.tab_mut();
                    tab.doc.filename = Some(path);
                    tab.doc.dirty = false;
                    tab.autosave_rev = rev;
                    tab.last_autosave = Instant::now();
                    autosave::clear_autosave(tab_id);
                    self.set_status("Salvato con nome");
                    true
                }
                Err(e) => {
                    self.set_status(format!("Errore salvataggio: {e}"));
                    false
                }
            }
        } else {
            false
        }
    }

    pub fn export_pdf_dialog(&mut self) {
        self.dialogs.export_pdf_open = true;
        self.dialogs.export_pdf_error = None;
    }

    pub fn merge_files_dialog(&mut self) {
        let paths = rfd::FileDialog::new()
            .add_filter("Notes & PDF", &["xopp", "xoj", "pdf"])
            .pick_files();
        if let Some(ps) = paths {
            self.merge_files(&ps);
        }
    }

    pub fn merge_files(&mut self, paths: &[std::path::PathBuf]) {
        let mut imported_pages: Vec<Page> = Vec::new();
        for path in paths {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "pdf" {
                let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
                let abs_str = abs.to_string_lossy().to_string();
                if let Ok(sizes) = crate::pdf_bg::inspect_pdf(&abs) {
                    for (i, (w, h)) in sizes.into_iter().enumerate() {
                        imported_pages.push(Page::new(
                            0,
                            w,
                            h,
                            Background::Pdf {
                                page_no: i + 1,
                                domain: Some("absolute".to_string()),
                                filename: Some(abs_str.clone()),
                            },
                        ));
                    }
                }
            } else if ext == "xopp" || ext == "xoj" {
                if let Ok(src_doc) = xopp::load_file(path) {
                    let resolved_list: Vec<Option<std::path::PathBuf>> = src_doc
                        .pages
                        .iter()
                        .map(|p| crate::pdf_bg::resolve_pdf_path(&src_doc, p))
                        .collect();
                    for (mut p, resolved) in src_doc.pages.into_iter().zip(resolved_list) {
                        if let Background::Pdf {
                            page_no,
                            filename,
                            domain,
                        } = &p.background
                        {
                            if let Some(rp) = resolved {
                                p.background = Background::Pdf {
                                    page_no: *page_no,
                                    domain: Some("absolute".to_string()),
                                    filename: Some(rp.to_string_lossy().to_string()),
                                };
                            } else {
                                p.background = Background::Pdf {
                                    page_no: *page_no,
                                    domain: domain.clone(),
                                    filename: filename.clone(),
                                };
                            }
                        }
                        imported_pages.push(p);
                    }
                }
            }
        }
        if imported_pages.is_empty() {
            self.set_status("No pages merged");
            return;
        }
        let count = imported_pages.len();
        let tab = self.tab_mut();
        let start_idx = tab.doc.pages.len();
        for p in &mut imported_pages {
            p.id = tab.doc.alloc_page_id();
            p.mark_dirty();
        }
        tab.doc.pages.extend(imported_pages.iter().cloned());
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::AppendPages {
            start_idx,
            pages: imported_pages,
        });
        tab.current_page = start_idx;
        tab.scroll_to_page = Some(start_idx);
        self.set_status(format!("Merged {count} pages"));
    }

    pub fn apply_chalkboard_preset(&mut self, color: Color) {
        self.set_current_page_bg_color(color);
        if !color.is_light() && !self.settings.tools.pen_color.is_light() {
            self.settings.tools.pen_color = Color::WHITE;
        }
        self.set_status("Chalkboard preset applied");
    }

    pub fn export_png_dialog(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
            let stem = self
                .tab()
                .doc
                .filename
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str())
                .unwrap_or("nota")
                .to_string();
            match export::export_png_dir(&self.tab().doc, &dir, &stem, 150.0) {
                Ok(n) => self.set_status(format!("Esportate {n} immagini PNG")),
                Err(e) => self.set_status(format!("Errore export PNG: {e}")),
            }
        }
    }

    pub fn open_print_dialog(&mut self) {
        self.dialogs.print_open = true;
        self.dialogs.print_error = None;
        if self.dialogs.print_range_input.trim().is_empty() {
            self.dialogs.print_range_input = format!("1-{}", self.tab().doc.pages.len());
        }
    }

    // ---- Edit operations ----

    pub fn do_undo(&mut self) {
        let ok = {
            let tab = self.tab_mut();
            tab.selected_indices.clear();
            let done = tab.undo.undo(&mut tab.doc);
            if done {
                tab.current_page = tab.current_page.min(tab.doc.pages.len() - 1);
            }
            done
        };
        if ok {
            self.set_status("Annullato");
        }
    }

    pub fn do_redo(&mut self) {
        let ok = {
            let tab = self.tab_mut();
            tab.selected_indices.clear();
            let done = tab.undo.redo(&mut tab.doc);
            if done {
                tab.current_page = tab.current_page.min(tab.doc.pages.len() - 1);
            }
            done
        };
        if ok {
            self.set_status("Ripetuto");
        }
    }

    pub fn select_all(&mut self) {
        let tab = self.tab_mut();
        if let Some(page) = tab.doc.pages.get(tab.current_page) {
            if let Some(layer) = page.layers.get(page.active_layer) {
                tab.selected_indices = (0..layer.elements.len()).collect();
            }
        }
    }

    pub fn copy_selection(&mut self) {
        let copied = {
            let tab = self.tab();
            tab.doc
                .pages
                .get(tab.current_page)
                .and_then(|p| p.layers.get(p.active_layer))
                .map(|l| {
                    tab.selected_indices
                        .iter()
                        .filter_map(|&i| l.elements.get(i).cloned())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
        let n = copied.len();
        self.clipboard = copied;
        self.last_copy_kind = ClipboardKind::Elements;
        self.pending_clipboard_marker = true;
        self.set_status(format!("Copiati {n} elementi"));
    }

    pub fn smart_copy(&mut self) {
        if !self.tab().selected_indices.is_empty() {
            self.copy_selection();
        } else {
            let cur = self.tab().current_page;
            self.copy_page(cur);
        }
    }

    pub fn smart_paste(&mut self) {
        if self.last_copy_kind == ClipboardKind::Page
            || (self.clipboard.is_empty() && self.page_clipboard.is_some())
        {
            let cur = self.tab().current_page;
            self.paste_page_at(cur + 1);
        } else {
            self.paste_selection();
        }
    }

    pub fn cut_selection(&mut self) {
        self.copy_selection();
        self.delete_selection();
    }

    pub fn paste_selection(&mut self) {
        if self.clipboard.is_empty() {
            return;
        }
        let items = self.clipboard.clone();
        let tab = self.tab_mut();
        let page_idx = tab.current_page;
        let layer_idx = tab.doc.pages[page_idx].active_layer;
        let before = tab.doc.pages[page_idx].layers[layer_idx].elements.clone();
        let start_idx = before.len();
        let mut new_sel = Vec::new();
        for mut el in items {
            el.translate(14.0, 14.0);
            tab.doc.pages[page_idx].layers[layer_idx].elements.push(el);
            new_sel.push(start_idx + new_sel.len());
        }
        let after = tab.doc.pages[page_idx].layers[layer_idx].elements.clone();
        tab.doc.pages[page_idx].mark_dirty();
        tab.doc.dirty = true;
        tab.selected_indices = new_sel;
        tab.undo.push(UndoAction::ReplaceLayer {
            page_idx,
            layer_idx,
            before,
            after,
        });
    }

    pub fn delete_selection(&mut self) {
        let tab = self.tab_mut();
        if tab.selected_indices.is_empty() {
            return;
        }
        let page_idx = tab.current_page;
        let layer_idx = tab.doc.pages[page_idx].active_layer;
        let before = tab.doc.pages[page_idx].layers[layer_idx].elements.clone();
        let sel = tab.selected_indices.clone();
        let after: Vec<Element> = before
            .iter()
            .enumerate()
            .filter(|(i, _)| !sel.contains(i))
            .map(|(_, e)| e.clone())
            .collect();
        tab.doc.pages[page_idx].layers[layer_idx].elements = after.clone();
        tab.doc.pages[page_idx].mark_dirty();
        tab.doc.dirty = true;
        tab.selected_indices.clear();
        tab.undo.push(UndoAction::ReplaceLayer {
            page_idx,
            layer_idx,
            before,
            after,
        });
    }

    pub fn reorder_selection_front(&mut self) {
        let tab = self.tab_mut();
        if tab.selected_indices.is_empty() {
            return;
        }
        let page_idx = tab.current_page;
        let layer_idx = tab.doc.pages[page_idx].active_layer;
        let before = tab.doc.pages[page_idx].layers[layer_idx].elements.clone();
        let mut rest = Vec::new();
        let mut chosen = Vec::new();
        for (i, e) in before.iter().enumerate() {
            if tab.selected_indices.contains(&i) {
                chosen.push(e.clone());
            } else {
                rest.push(e.clone());
            }
        }
        let new_start = rest.len();
        rest.extend(chosen);
        tab.selected_indices = (new_start..rest.len()).collect();
        tab.doc.pages[page_idx].layers[layer_idx].elements = rest.clone();
        tab.doc.pages[page_idx].mark_dirty();
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::ReplaceLayer {
            page_idx,
            layer_idx,
            before,
            after: rest,
        });
    }

    pub fn reorder_selection_back(&mut self) {
        let tab = self.tab_mut();
        if tab.selected_indices.is_empty() {
            return;
        }
        let page_idx = tab.current_page;
        let layer_idx = tab.doc.pages[page_idx].active_layer;
        let before = tab.doc.pages[page_idx].layers[layer_idx].elements.clone();
        let mut rest = Vec::new();
        let mut chosen = Vec::new();
        for (i, e) in before.iter().enumerate() {
            if tab.selected_indices.contains(&i) {
                chosen.push(e.clone());
            } else {
                rest.push(e.clone());
            }
        }
        let count = chosen.len();
        chosen.extend(rest);
        tab.selected_indices = (0..count).collect();
        tab.doc.pages[page_idx].layers[layer_idx].elements = chosen.clone();
        tab.doc.pages[page_idx].mark_dirty();
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::ReplaceLayer {
            page_idx,
            layer_idx,
            before,
            after: chosen,
        });
    }

    pub fn apply_color_to_selection(&mut self, color: Color) {
        let tab = self.tab_mut();
        if tab.selected_indices.is_empty() {
            return;
        }
        let page_idx = tab.current_page;
        let layer_idx = tab.doc.pages[page_idx].active_layer;
        let before = tab.doc.pages[page_idx].layers[layer_idx].elements.clone();
        for &ei in &tab.selected_indices {
            if let Some(el) = tab.doc.pages[page_idx].layers[layer_idx].elements.get_mut(ei) {
                match el {
                    Element::Stroke(s) => {
                        s.color = if s.tool == StrokeTool::Highlighter {
                            color.with_alpha(0x7f)
                        } else {
                            color
                        };
                    }
                    Element::Text(t) => t.color = color,
                    _ => {}
                }
            }
        }
        let after = tab.doc.pages[page_idx].layers[layer_idx].elements.clone();
        if before != after {
            tab.doc.pages[page_idx].mark_dirty();
            tab.doc.dirty = true;
            tab.undo.push(UndoAction::ReplaceLayer {
                page_idx,
                layer_idx,
                before,
                after,
            });
        }
    }

    // ---- View / Navigation ----

    pub fn zoom_step(&mut self, dir: f32) {
        let step = self.settings.zoom_step_pct / 100.0;
        let tab = self.tab_mut();
        tab.zoom = (tab.zoom + dir * step).clamp(0.25, 4.0);
        tab.zoom_fit = false;
    }

    pub fn goto_page(&mut self, idx: usize) {
        let tab = self.tab_mut();
        let clamped = idx.min(tab.doc.pages.len().saturating_sub(1));
        tab.current_page = clamped;
        tab.scroll_to_page = Some(clamped);
        tab.selected_indices.clear();
    }

    pub fn goto_annotated_page(&mut self, forward: bool) {
        let target = {
            let tab = self.tab();
            let n = tab.doc.pages.len();
            if forward {
                ((tab.current_page + 1)..n).find(|&i| tab.doc.pages[i].is_annotated())
            } else {
                (0..tab.current_page).rev().find(|&i| tab.doc.pages[i].is_annotated())
            }
        };
        if let Some(i) = target {
            self.goto_page(i);
        }
    }

    // ---- Journal / Pages (incl. cross-tab copy/paste & move) ----

    pub fn insert_page(&mut self, at_idx: usize) {
        self.insert_page_silent(at_idx);
        let max_i = self.tab().doc.pages.len() - 1;
        self.goto_page(at_idx.min(max_i));
    }

    pub fn insert_page_silent(&mut self, at_idx: usize) {
        let def_col = self.settings.default_page_color;
        let def_style = self.settings.default_page_style;
        let tab = self.tab_mut();
        let idx = at_idx.min(tab.doc.pages.len());
        let (w, h, bg) = if let Some(cur) = tab.doc.pages.get(tab.current_page) {
            (cur.width, cur.height, cur.background.clone())
        } else {
            (
                A4_WIDTH,
                A4_HEIGHT,
                Background::Solid {
                    color: def_col,
                    style: def_style,
                    config: String::new(),
                },
            )
        };
        let id = tab.doc.alloc_page_id();
        let page = Page::new(id, w, h, bg);
        tab.doc.pages.insert(idx, page.clone());
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::InsertPage {
            page_idx: idx,
            page,
        });
    }

    pub fn copy_page(&mut self, page_idx: usize) {
        if let Some(p) = self.tab().doc.pages.get(page_idx) {
            self.page_clipboard = Some(p.clone());
            self.last_copy_kind = ClipboardKind::Page;
            self.pending_clipboard_marker = true;
            self.set_status(format!(
                "Pagina {} copiata (Ctrl+V per incollare dopo la pagina selezionata)",
                page_idx + 1
            ));
        }
    }

    pub fn paste_page_at(&mut self, insert_idx: usize) {
        let Some(src) = self.page_clipboard.clone() else {
            return;
        };
        let target_idx = {
            let tab = self.tab_mut();
            let idx = insert_idx.min(tab.doc.pages.len());
            let mut copy = src;
            copy.id = tab.doc.alloc_page_id();
            copy.mark_dirty();
            tab.doc.pages.insert(idx, copy.clone());
            tab.doc.dirty = true;
            tab.undo.push(UndoAction::InsertPage {
                page_idx: idx,
                page: copy,
            });
            idx
        };
        self.goto_page(target_idx);
        self.set_status(format!("Pagina incollata in posizione {}", target_idx + 1));
    }

    pub fn duplicate_page(&mut self, page_idx: usize) {
        let target_idx = {
            let tab = self.tab_mut();
            if page_idx >= tab.doc.pages.len() {
                return;
            }
            let mut copy = tab.doc.pages[page_idx].clone();
            copy.id = tab.doc.alloc_page_id();
            copy.mark_dirty();
            let idx = page_idx + 1;
            tab.doc.pages.insert(idx, copy.clone());
            tab.doc.dirty = true;
            tab.undo.push(UndoAction::InsertPage {
                page_idx: idx,
                page: copy,
            });
            idx
        };
        self.goto_page(target_idx);
    }

    pub fn duplicate_current_page(&mut self) {
        let cur = self.tab().current_page;
        self.duplicate_page(cur);
    }

    pub fn move_page(&mut self, from: usize, to: usize) {
        let moved = {
            let tab = self.tab_mut();
            if from >= tab.doc.pages.len() || to >= tab.doc.pages.len() || from == to {
                return;
            }
            let p = tab.doc.pages.remove(from);
            tab.doc.pages.insert(to, p);
            tab.doc.dirty = true;
            tab.undo.push(UndoAction::MovePage { from, to });
            to
        };
        self.goto_page(moved);
    }

    pub fn move_current_page(&mut self, dir: isize) {
        let cur = self.tab().current_page;
        let len = self.tab().doc.pages.len();
        let next = cur as isize + dir;
        if next >= 0 && (next as usize) < len {
            self.move_page(cur, next as usize);
        }
    }

    pub fn delete_page(&mut self, idx: usize) {
        let new_cur = {
            let tab = self.tab_mut();
            if tab.doc.pages.len() <= 1 || idx >= tab.doc.pages.len() {
                return;
            }
            let page = tab.doc.pages.remove(idx);
            tab.doc.dirty = true;
            tab.undo.push(UndoAction::DeletePage {
                page_idx: idx,
                page,
            });
            idx.min(tab.doc.pages.len() - 1)
        };
        self.goto_page(new_cur);
    }

    pub fn delete_current_page(&mut self) {
        let cur = self.tab().current_page;
        self.delete_page(cur);
    }

    pub fn set_page_bg_style(&mut self, page_idx: usize, style: SolidStyle) {
        let tab = self.tab_mut();
        if page_idx >= tab.doc.pages.len() {
            return;
        }
        let before = tab.doc.pages[page_idx].background.clone();
        let color = match &before {
            Background::Solid { color, .. } => *color,
            _ => Color::WHITE,
        };
        let after = Background::Solid {
            color,
            style,
            config: String::new(),
        };
        if before == after {
            return;
        }
        tab.doc.pages[page_idx].background = after.clone();
        tab.doc.pages[page_idx].mark_dirty();
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::ChangePageBackground {
            page_idx,
            before,
            after,
        });
    }

    pub fn set_current_page_bg_style(&mut self, style: SolidStyle) {
        let cur = self.tab().current_page;
        self.set_page_bg_style(cur, style);
        self.set_status(format!("Layout pagina: {}", style.label()));
    }

    pub fn set_all_pages_bg_style(&mut self, style: SolidStyle) {
        let tab = self.tab_mut();
        let before: Vec<Background> = tab.doc.pages.iter().map(|p| p.background.clone()).collect();
        let color = before
            .get(tab.current_page)
            .and_then(|bg| match bg {
                Background::Solid { color, .. } => Some(*color),
                _ => None,
            })
            .unwrap_or(Color::WHITE);
        let after = Background::Solid {
            color,
            style,
            config: String::new(),
        };
        for p in &mut tab.doc.pages {
            p.background = after.clone();
            p.mark_dirty();
        }
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::ChangeAllPageBackgrounds { before, after });
        self.set_status(format!("Layout applicato a tutte le pagine: {}", style.label()));
    }

    pub fn open_paper_color_dialog(&mut self) {
        let tab = self.tab();
        let col = match &tab.doc.pages[tab.current_page].background {
            Background::Solid { color, .. } => *color,
            _ => Color::WHITE,
        };
        self.dialogs.paper_color_rgb = [col.r, col.g, col.b];
        self.dialogs.paper_color_open = true;
    }

    pub fn set_current_page_bg_color(&mut self, color: Color) {
        let tab = self.tab_mut();
        let idx = tab.current_page;
        let before = tab.doc.pages[idx].background.clone();
        let (style, config) = match &before {
            Background::Solid { style, config, .. } => (*style, config.clone()),
            _ => (SolidStyle::Plain, String::new()),
        };
        let after = Background::Solid {
            color,
            style,
            config,
        };
        tab.doc.pages[idx].background = after.clone();
        tab.doc.pages[idx].mark_dirty();
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::ChangePageBackground {
            page_idx: idx,
            before,
            after,
        });
    }

    pub fn open_paper_format_dialog(&mut self) {
        let (w, h) = {
            let tab = self.tab();
            let p = &tab.doc.pages[tab.current_page];
            (p.width, p.height)
        };
        self.dialogs.paper_w = w;
        self.dialogs.paper_h = h;
        self.dialogs.paper_format_open = true;
    }

    pub fn set_current_page_size(&mut self, w: f64, h: f64) {
        let tab = self.tab_mut();
        let idx = tab.current_page;
        let before = (tab.doc.pages[idx].width, tab.doc.pages[idx].height);
        let after = (w.max(50.0), h.max(50.0));
        tab.doc.pages[idx].width = after.0;
        tab.doc.pages[idx].height = after.1;
        tab.doc.pages[idx].mark_dirty();
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::ChangePageSize {
            page_idx: idx,
            before,
            after,
        });
    }

    // ---- Layers ----

    pub fn step_layer(&mut self, dir: isize) {
        let tab = self.tab_mut();
        if let Some(p) = tab.doc.pages.get_mut(tab.current_page) {
            let next =
                (p.active_layer as isize + dir).clamp(0, p.layers.len().saturating_sub(1) as isize);
            p.active_layer = next as usize;
            tab.selected_indices.clear();
        }
    }

    pub fn goto_top_layer(&mut self) {
        let tab = self.tab_mut();
        if let Some(p) = tab.doc.pages.get_mut(tab.current_page) {
            p.active_layer = p.layers.len().saturating_sub(1);
            tab.selected_indices.clear();
        }
    }

    pub fn add_layer(&mut self, above: bool) {
        let tab = self.tab_mut();
        let page_idx = tab.current_page;
        let p = &mut tab.doc.pages[page_idx];
        let layer_idx = if above {
            (p.active_layer + 1).min(p.layers.len())
        } else {
            p.active_layer
        };
        let layer = Layer::default();
        p.layers.insert(layer_idx, layer.clone());
        p.active_layer = layer_idx;
        p.mark_dirty();
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::InsertLayer {
            page_idx,
            layer_idx,
            layer,
        });
    }

    pub fn delete_active_layer(&mut self) {
        let tab = self.tab_mut();
        let page_idx = tab.current_page;
        let p = &mut tab.doc.pages[page_idx];
        if p.layers.len() <= 1 {
            return;
        }
        let layer_idx = p.active_layer;
        let layer = p.layers.remove(layer_idx);
        p.ensure_layer();
        p.mark_dirty();
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::DeleteLayer {
            page_idx,
            layer_idx,
            layer,
        });
    }

    pub fn merge_layer_down(&mut self) {
        let tab = self.tab_mut();
        let page_idx = tab.current_page;
        let p = &mut tab.doc.pages[page_idx];
        let layer_idx = p.active_layer;
        if layer_idx == 0 {
            return;
        }
        let upper = p.layers.remove(layer_idx);
        let lower_before = p.layers[layer_idx - 1].elements.clone();
        p.layers[layer_idx - 1]
            .elements
            .extend(upper.elements.iter().cloned());
        p.active_layer = layer_idx - 1;
        p.mark_dirty();
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::MergeLayerDown {
            page_idx,
            layer_idx,
            upper,
            lower_before,
        });
    }

    pub fn open_rename_layer_dialog(&mut self) {
        let name = {
            let tab = self.tab();
            let p = &tab.doc.pages[tab.current_page];
            p.layers[p.active_layer].display_name(p.active_layer)
        };
        self.dialogs.rename_layer_input = name;
        self.dialogs.rename_layer_open = true;
    }

    pub fn rename_active_layer(&mut self, name: Option<String>) {
        let tab = self.tab_mut();
        let page_idx = tab.current_page;
        let layer_idx = tab.doc.pages[page_idx].active_layer;
        let before = tab.doc.pages[page_idx].layers[layer_idx].name.clone();
        tab.doc.pages[page_idx].layers[layer_idx].name = name.clone();
        tab.doc.dirty = true;
        tab.undo.push(UndoAction::RenameLayer {
            page_idx,
            layer_idx,
            before,
            after: name,
        });
    }

    fn tick_autosave(&mut self) {
        if !self.settings.autosave_enabled {
            return;
        }
        let interval_secs = (self.settings.autosave_interval_mins.max(1) as u64) * 60;
        let mut last_notice: Option<String> = None;
        for tab in &mut self.tabs {
            if !tab.doc.dirty {
                continue;
            }
            if tab.last_autosave.elapsed().as_secs() < interval_secs {
                continue;
            }
            let rev = doc_revision_sum(&tab.doc);
            if rev == tab.autosave_rev {
                tab.last_autosave = Instant::now();
                continue;
            }
            match autosave::write_autosave(tab.tab_id, &tab.doc) {
                Ok(_) => {
                    tab.autosave_rev = rev;
                    tab.last_autosave = Instant::now();
                    last_notice = Some(format!("Autosave: {}", tab.display_title()));
                }
                Err(e) => {
                    tab.last_autosave = Instant::now();
                    last_notice = Some(e);
                }
            }
        }
        if let Some(msg) = last_notice {
            self.set_status(msg);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.tab().editing_text.is_some() || ctx.egui_wants_keyboard_input() {
            return;
        }
        let events = ctx.input(|i| {
            (
                i.modifiers.ctrl || i.modifiers.command,
                i.modifiers.shift,
                i.modifiers.alt,
                i.events.clone(),
            )
        });
        let (ctrl, shift, alt, evs) = events;
        for ev in evs {
            match ev {
                egui::Event::Copy => {
                    self.smart_copy();
                    continue;
                }
                egui::Event::Cut => {
                    self.cut_selection();
                    continue;
                }
                egui::Event::Paste(_) => {
                    self.smart_paste();
                    continue;
                }
                egui::Event::PasteImage(img) => {
                    self.insert_color_image(&img);
                    continue;
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    ..
                } => {
                    match (ctrl, shift, key) {
                    (true, false, egui::Key::T) if !alt => self.new_tab(),
                    (true, false, egui::Key::N) => self.new_tab(),
                    (true, true, egui::Key::T) => self.reopen_closed_tab(),
                    (true, false, egui::Key::T) if alt => self.set_tool(ToolKind::Text),
                    (true, false, egui::Key::W) => self.request_close_tab(self.active_tab),
                    (true, false, egui::Key::Tab) => self.cycle_tab(1),
                    (true, true, egui::Key::Tab) => self.cycle_tab(-1),
                    (false, false, egui::Key::ArrowLeft) => self.cycle_tab(-1),
                    (false, false, egui::Key::ArrowRight) => self.cycle_tab(1),
                    (true, false, egui::Key::O) => self.open_dialog(),
                    (true, false, egui::Key::S) => {
                        self.save();
                    }
                    (true, true, egui::Key::S) => {
                        self.save_as_dialog();
                    }
                    (true, true, egui::Key::I) => {
                        self.settings.night_pdf_mode = !self.settings.night_pdf_mode;
                        self.settings.save();
                    }
                    (true, false, egui::Key::E) => self.export_png_dialog(),
                    (true, false, egui::Key::P) => self.open_print_dialog(),
                    (true, false, egui::Key::Q) => self.request_quit = true,
                    (true, false, egui::Key::Z) => self.do_undo(),
                    (true, false, egui::Key::Y) | (true, true, egui::Key::Z) => self.do_redo(),
                    (true, false, egui::Key::X) => self.cut_selection(),
                    (true, false, egui::Key::C) => self.smart_copy(),
                    (true, false, egui::Key::V) => self.smart_paste(),
                    (true, false, egui::Key::A) => self.select_all(),
                    (true, true, egui::Key::Delete) => self.delete_current_page(),
                    (false, _, egui::Key::Delete) => self.delete_selection(),
                    (true, false, egui::Key::D) => self.insert_page(self.tab().current_page + 1),
                    (true, false, egui::Key::G) => {
                        self.dialogs.goto_page_open = true;
                        self.dialogs.goto_page_input = (self.tab().current_page + 1).to_string();
                    }
                    (true, false, egui::Key::L) => self.add_layer(true),
                    (true, true, egui::Key::L) => self.delete_active_layer(),
                    (true, false, egui::Key::M) => self.merge_layer_down(),
                    (true, false, egui::Key::R) => self.open_rename_layer_dialog(),
                    (true, _, egui::Key::Plus) | (true, _, egui::Key::Equals) => {
                        self.zoom_step(1.0)
                    }
                    (true, _, egui::Key::Minus) => self.zoom_step(-1.0),
                    (true, false, egui::Key::Home) => self.goto_page(0),
                    (true, false, egui::Key::End) => self.goto_page(self.tab().doc.pages.len() - 1),
                    (true, false, egui::Key::PageUp) => {
                        let p = self.tab().current_page.saturating_sub(1);
                        self.goto_page(p);
                    }
                    (true, false, egui::Key::PageDown) => {
                        let p = (self.tab().current_page + 1).min(self.tab().doc.pages.len() - 1);
                        self.goto_page(p);
                    }
                    (true, true, egui::Key::PageDown) => self.goto_annotated_page(true),
                    (true, true, egui::Key::PageUp) => self.goto_annotated_page(false),
                    (false, true, egui::Key::PageDown) => self.step_layer(-1),
                    (false, true, egui::Key::PageUp) => self.step_layer(1),
                    (true, true, egui::Key::P) => self.set_tool(ToolKind::Pen),
                    (true, true, egui::Key::E) => self.set_tool(ToolKind::Eraser),
                    (true, true, egui::Key::H) => self.set_tool(ToolKind::Highlighter),
                    (true, true, egui::Key::K) => self.set_tool(ToolKind::Laser),
                    (true, true, egui::Key::R) => self.set_tool(ToolKind::SelectRect),
                    (true, true, egui::Key::G) => self.set_tool(ToolKind::SelectRegion),
                    (true, true, egui::Key::O) => self.set_tool(ToolKind::SelectObject),
                    (true, true, egui::Key::V) => self.set_tool(ToolKind::VerticalSpace),
                    (true, true, egui::Key::A) => self.set_tool(ToolKind::Hand),
                    (true, true, egui::Key::D) => {
                        self.set_tool(ToolKind::Pen);
                        self.settings.tools.drawing_type = DrawingType::Default;
                    }
                    (true, false, egui::Key::Num2) => {
                        self.settings.tools.drawing_type = DrawingType::Rectangle
                    }
                    (true, false, egui::Key::Num3) => {
                        self.settings.tools.drawing_type = DrawingType::Ellipse
                    }
                    (true, false, egui::Key::Num4) => {
                        self.settings.tools.drawing_type = DrawingType::Arrow
                    }
                    (true, false, egui::Key::Num5) => {
                        self.settings.tools.drawing_type = DrawingType::DoubleArrow
                    }
                    (true, false, egui::Key::Num6) => {
                        self.settings.tools.drawing_type = DrawingType::CoordinateSystem
                    }
                    (true, false, egui::Key::Num7) => {
                        self.settings.tools.drawing_type = DrawingType::Line
                    }
                    (true, false, egui::Key::Num8) => {
                        self.settings.tools.drawing_type = DrawingType::Spline
                    }
                    (false, false, egui::Key::F9) => {
                        self.settings.show_toolbar = !self.settings.show_toolbar
                    }
                    (false, false, egui::Key::F10) => {
                        self.settings.show_menubar = !self.settings.show_menubar
                    }
                    (false, false, egui::Key::F11) => {
                        self.fullscreen = !self.fullscreen;
                        self.apply_fullscreen = Some(self.fullscreen);
                    }
                    (false, false, egui::Key::F12) => {
                        self.settings.show_sidebar = !self.settings.show_sidebar
                    }
                    _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

fn apply_visuals(ctx: &egui::Context, theme: crate::theme::ThemeId) {
    crate::theme::apply_theme(ctx, theme);
}

impl eframe::App for RustnoteApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // Install native Win32 WM_POINTER hook once and sync stylus eraser/pressure flags
        crate::win_pen::ensure_installed(frame);
        let events = ctx.input(|i| i.events.clone());
        self.input.process_events(&events);
        self.input.sync_win_pen();

        // Handle drag-and-drop files onto the window
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for f in dropped {
            let path = f.path();
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            match ext.as_str() {
                "xopp" | "xoj" | "pdf" => self.open_path(path),
                "png" | "jpg" | "jpeg" | "webp" | "bmp" => self.insert_image_file(path),
                _ => {}
            }
        }

        if self.apply_theme {
            apply_visuals(&ctx, self.settings.theme);
            self.apply_theme = false;
        }
        if let Some(fs) = self.apply_fullscreen.take() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fs));
        }
        if self.request_quit {
            self.settings.save();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        self.tick_autosave();

        let title = self.tab().display_title();
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{title} — Rustnote")));

        if let Some((_, ts)) = &self.status_msg {
            if ts.elapsed().as_secs() >= 5 {
                self.status_msg = None;
            }
        }

        self.handle_shortcuts(&ctx);

        // Keep system clipboard non-empty after an internal copy so egui-winit always emits Event::Paste on Ctrl+V
        if self.pending_clipboard_marker {
            self.pending_clipboard_marker = false;
            ctx.copy_text("rustnote".to_string());
        }

        let pal = crate::theme::palette(self.settings.theme);
        let bar_frame = |mx: i8, my: i8, fill: egui::Color32, border: egui::Color32| {
            egui::Frame::NONE
                .fill(fill)
                .inner_margin(egui::Margin::symmetric(mx, my))
                .stroke(egui::Stroke::new(1.0, border))
        };
        let frame_strong = bar_frame(6, 2, pal.panel_strong, pal.border_soft);
        let frame_card = bar_frame(4, 2, pal.panel_card, pal.border_soft);
        let frame_sidebar = bar_frame(6, 6, pal.sidebar_bg, pal.border_card);

        // Top menu bar
        if self.settings.show_menubar {
            egui::Panel::top("menubar_panel")
                .exact_size(24.0)
                .frame(frame_strong)
                .show(ui, |ui| {
                    menubar::draw_menubar(self, ui);
                });
        }

        // Top toolbars
        if self.settings.show_toolbar {
            egui::Panel::top("toolbar_top_1")
                .exact_size(32.0)
                .frame(frame_card)
                .show(ui, |ui| {
                    toolbar::draw_top_toolbar_1(self, ui);
                });
            egui::Panel::top("toolbar_top_2")
                .exact_size(32.0)
                .frame(frame_card)
                .show(ui, |ui| {
                    toolbar::draw_top_toolbar_2(self, ui);
                });
        }

        // Document tab bar
        egui::Panel::top("tab_bar_panel")
            .exact_size(26.0)
            .frame(frame_strong)
            .show(ui, |ui| {
                tabs::draw_tab_bar(self, ui);
            });

        // Bottom navigation bar
        egui::Panel::bottom("toolbar_bottom")
            .exact_size(30.0)
            .frame(frame_strong)
            .show(ui, |ui| {
                toolbar::draw_bottom_toolbar(self, ui);
            });

        // Left toolbar
        if self.settings.show_toolbar {
            egui::Panel::left("toolbar_left")
                .exact_size(34.0)
                .frame(frame_card)
                .show(ui, |ui| {
                    toolbar::draw_left_toolbar(self, ui);
                });
        }

        // Sidebar (Pages / Layers)
        if self.settings.show_sidebar {
            egui::Panel::left("sidebar_panel")
                .resizable(true)
                .default_size(self.settings.sidebar_width.max(150.0))
                .min_size(130.0)
                .max_size(320.0)
                .frame(frame_sidebar)
                .show(ui, |ui| {
                    sidebar::draw_sidebar(self, &ctx, ui);
                });
        }

        // Main continuous canvas
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                canvas::draw_canvas(self, &ctx, ui);
            });

        // Drag-and-drop overlay indicator
        if !ctx.input(|i| i.raw.hovered_files.is_empty()) {
            let tr = crate::i18n::strings(self.settings.language);
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("drop_overlay"),
            ));
            let screen = ctx.content_rect();
            painter.rect_filled(screen, 0.0, pal.panel_strong.gamma_multiply(0.75));
            let card = egui::Rect::from_center_size(screen.center(), egui::vec2(420.0, 110.0));
            painter.rect_filled(card, 12.0, pal.panel_card);
            painter.rect_stroke(
                card,
                12.0,
                egui::Stroke::new(2.0, pal.accent_stroke),
                egui::StrokeKind::Inside,
            );
            painter.text(
                card.center(),
                egui::Align2::CENTER_CENTER,
                tr.drop_hint,
                egui::FontId::proportional(16.0),
                pal.text_primary,
            );
        }

        dialogs::draw_dialogs(self, &ctx);
        self.input.draw_debug_overlay(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Clean autosaves for non-dirty tabs; leave dirty tabs for recovery if closed abruptly
        for tab in &self.tabs {
            if !tab.doc.dirty {
                autosave::clear_autosave(tab.tab_id);
            } else if self.settings.autosave_enabled {
                let _ = autosave::write_autosave(tab.tab_id, &tab.doc);
            }
        }
        self.settings.save();
    }
}
