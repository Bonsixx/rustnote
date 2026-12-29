use crate::model::{Background, Document, Element, Layer, Page};

const MAX_UNDO: usize = 200;

#[derive(Clone, Debug)]
pub enum UndoAction {
    /// Replace entire layer's elements (simple, rock-solid for add, erase-split, move, delete, vertical space)
    ReplaceLayer {
        page_idx: usize,
        layer_idx: usize,
        before: Vec<Element>,
        after: Vec<Element>,
    },
    /// Fast path: single element appended
    AddElement {
        page_idx: usize,
        layer_idx: usize,
        element: Element,
    },
    InsertPage {
        page_idx: usize,
        page: Page,
    },
    DeletePage {
        page_idx: usize,
        page: Page,
    },
    AppendPages {
        start_idx: usize,
        pages: Vec<Page>,
    },
    MovePage {
        from: usize,
        to: usize,
    },
    ChangePageBackground {
        page_idx: usize,
        before: Background,
        after: Background,
    },
    ChangeAllPageBackgrounds {
        before: Vec<Background>,
        after: Background,
    },
    ChangePageSize {
        page_idx: usize,
        before: (f64, f64),
        after: (f64, f64),
    },
    InsertLayer {
        page_idx: usize,
        layer_idx: usize,
        layer: Layer,
    },
    DeleteLayer {
        page_idx: usize,
        layer_idx: usize,
        layer: Layer,
    },
    RenameLayer {
        page_idx: usize,
        layer_idx: usize,
        before: Option<String>,
        after: Option<String>,
    },
    MergeLayerDown {
        page_idx: usize,
        layer_idx: usize,
        upper: Layer,
        lower_before: Vec<Element>,
    },
}

impl UndoAction {
    fn apply_undo(&self, doc: &mut Document) {
        match self {
            Self::ReplaceLayer {
                page_idx,
                layer_idx,
                before,
                ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    if let Some(l) = p.layers.get_mut(*layer_idx) {
                        l.elements = before.clone();
                        p.mark_dirty();
                    }
                }
            }
            Self::AddElement {
                page_idx,
                layer_idx,
                ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    if let Some(l) = p.layers.get_mut(*layer_idx) {
                        l.elements.pop();
                        p.mark_dirty();
                    }
                }
            }
            Self::InsertPage { page_idx, .. } => {
                if *page_idx < doc.pages.len() && doc.pages.len() > 1 {
                    doc.pages.remove(*page_idx);
                }
            }
            Self::DeletePage { page_idx, page } => {
                let idx = (*page_idx).min(doc.pages.len());
                doc.pages.insert(idx, page.clone());
            }
            Self::AppendPages { start_idx, .. } => {
                if *start_idx > 0 && *start_idx <= doc.pages.len() {
                    doc.pages.truncate(*start_idx);
                }
            }
            Self::MovePage { from, to } => {
                if *to < doc.pages.len() && *from < doc.pages.len() {
                    let p = doc.pages.remove(*to);
                    doc.pages.insert(*from, p);
                }
            }
            Self::ChangePageBackground {
                page_idx, before, ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    p.background = before.clone();
                    p.mark_dirty();
                }
            }
            Self::ChangeAllPageBackgrounds { before, .. } => {
                for (p, bg) in doc.pages.iter_mut().zip(before.iter()) {
                    p.background = bg.clone();
                    p.mark_dirty();
                }
            }
            Self::ChangePageSize {
                page_idx, before, ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    p.width = before.0;
                    p.height = before.1;
                    p.mark_dirty();
                }
            }
            Self::InsertLayer {
                page_idx,
                layer_idx,
                ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    if *layer_idx < p.layers.len() && p.layers.len() > 1 {
                        p.layers.remove(*layer_idx);
                        p.ensure_layer();
                        p.mark_dirty();
                    }
                }
            }
            Self::DeleteLayer {
                page_idx,
                layer_idx,
                layer,
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    let idx = (*layer_idx).min(p.layers.len());
                    p.layers.insert(idx, layer.clone());
                    p.active_layer = idx;
                    p.mark_dirty();
                }
            }
            Self::RenameLayer {
                page_idx,
                layer_idx,
                before,
                ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    if let Some(l) = p.layers.get_mut(*layer_idx) {
                        l.name = before.clone();
                    }
                }
            }
            Self::MergeLayerDown {
                page_idx,
                layer_idx,
                upper,
                lower_before,
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    if *layer_idx > 0 && *layer_idx - 1 < p.layers.len() {
                        p.layers[*layer_idx - 1].elements = lower_before.clone();
                        p.layers.insert(*layer_idx, upper.clone());
                        p.active_layer = *layer_idx;
                        p.mark_dirty();
                    }
                }
            }
        }
        doc.dirty = true;
    }

    fn apply_redo(&self, doc: &mut Document) {
        match self {
            Self::ReplaceLayer {
                page_idx,
                layer_idx,
                after,
                ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    if let Some(l) = p.layers.get_mut(*layer_idx) {
                        l.elements = after.clone();
                        p.mark_dirty();
                    }
                }
            }
            Self::AddElement {
                page_idx,
                layer_idx,
                element,
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    if let Some(l) = p.layers.get_mut(*layer_idx) {
                        l.elements.push(element.clone());
                        p.mark_dirty();
                    }
                }
            }
            Self::InsertPage { page_idx, page } => {
                let idx = (*page_idx).min(doc.pages.len());
                doc.pages.insert(idx, page.clone());
            }
            Self::DeletePage { page_idx, .. } => {
                if *page_idx < doc.pages.len() && doc.pages.len() > 1 {
                    doc.pages.remove(*page_idx);
                }
            }
            Self::AppendPages { start_idx, pages } => {
                if *start_idx <= doc.pages.len() {
                    doc.pages.truncate(*start_idx);
                }
                doc.pages.extend(pages.iter().cloned());
            }
            Self::MovePage { from, to } => {
                if *from < doc.pages.len() && *to < doc.pages.len() {
                    let p = doc.pages.remove(*from);
                    doc.pages.insert(*to, p);
                }
            }
            Self::ChangePageBackground {
                page_idx, after, ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    p.background = after.clone();
                    p.mark_dirty();
                }
            }
            Self::ChangeAllPageBackgrounds { after, .. } => {
                for p in &mut doc.pages {
                    p.background = after.clone();
                    p.mark_dirty();
                }
            }
            Self::ChangePageSize {
                page_idx, after, ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    p.width = after.0;
                    p.height = after.1;
                    p.mark_dirty();
                }
            }
            Self::InsertLayer {
                page_idx,
                layer_idx,
                layer,
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    let idx = (*layer_idx).min(p.layers.len());
                    p.layers.insert(idx, layer.clone());
                    p.active_layer = idx;
                    p.mark_dirty();
                }
            }
            Self::DeleteLayer {
                page_idx,
                layer_idx,
                ..
            } => {
                if *page_idx < doc.pages.len() {
                    let p = &mut doc.pages[*page_idx];
                    if *layer_idx < p.layers.len() && p.layers.len() > 1 {
                        p.layers.remove(*layer_idx);
                        p.ensure_layer();
                        p.mark_dirty();
                    }
                }
            }
            Self::RenameLayer {
                page_idx,
                layer_idx,
                after,
                ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    if let Some(l) = p.layers.get_mut(*layer_idx) {
                        l.name = after.clone();
                    }
                }
            }
            Self::MergeLayerDown {
                page_idx,
                layer_idx,
                upper,
                ..
            } => {
                if let Some(p) = doc.pages.get_mut(*page_idx) {
                    if *layer_idx > 0 && *layer_idx < p.layers.len() {
                        p.layers[*layer_idx - 1]
                            .elements
                            .extend(upper.elements.iter().cloned());
                        p.layers.remove(*layer_idx);
                        p.active_layer = *layer_idx - 1;
                        p.mark_dirty();
                    }
                }
            }
        }
        doc.dirty = true;
    }
}

#[derive(Default)]
pub struct UndoStack {
    undo: Vec<UndoAction>,
    redo: Vec<UndoAction>,
}

impl UndoStack {
    pub fn push(&mut self, action: UndoAction) {
        self.redo.clear();
        self.undo.push(action);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, doc: &mut Document) -> bool {
        if let Some(action) = self.undo.pop() {
            action.apply_undo(doc);
            self.redo.push(action);
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self, doc: &mut Document) -> bool {
        if let Some(action) = self.redo.pop() {
            action.apply_redo(doc);
            self.undo.push(action);
            true
        } else {
            false
        }
    }
}
