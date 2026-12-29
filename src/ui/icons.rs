use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

/// Crisp Lucide-style vector icon buttons drawn with `egui::Painter` (no external fonts needed).
#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Save,
    New,
    Open,
    ExportPdf,
    Print,
    Cut,
    Copy,
    Paste,
    Undo,
    Redo,
    Delete,
    FirstPage,
    PrevPage,
    NextPage,
    LastPage,
    NextAnnotated,
    NewPage,
    DeletePage,
    Fullscreen,
    Pen,
    Eraser,
    Highlighter,
    Text,
    SelectRect,
    SelectLasso,
    SelectObject,
    VerticalSpace,
    Hand,
    DrawRect,
    DrawEllipse,
    DrawArrow,
    DrawDoubleArrow,
    DrawCoords,
    DrawLine,
    DrawSpline,
    SnapRotation,
    SnapGrid,
    Fill,
    DefaultTool,
    ZoomIn,
    ZoomOut,
    ZoomFit,
    Zoom100,
    GotoPage,
    LayerPrev,
    LayerNext,
    LayerTop,
    Sidebar,
    InsertImage,
    NightPdf,
    Orientation,
    ShapeRec,
    Laser,
    Ruler,
}

pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    active: bool,
    enabled: bool,
    tooltip: &str,
) -> Response {
    let size = Vec2::splat(26.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let painter = ui.painter();

    let bg = if active {
        ui.visuals().selection.bg_fill
    } else if enabled && resp.hovered() {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        Color32::TRANSPARENT
    };
    let fg = if !enabled {
        ui.visuals().weak_text_color().gamma_multiply(0.5)
    } else if active {
        Color32::WHITE
    } else {
        ui.visuals().text_color()
    };

    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, 4.0, bg);
    }
    if active {
        painter.rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, ui.visuals().selection.stroke.color),
            StrokeKind::Inside,
        );
    }

    draw_icon(painter, rect.shrink(5.0), icon, fg);
    resp.on_hover_text(tooltip)
}

pub fn size_dot_button(
    ui: &mut Ui,
    radius: f32,
    active: bool,
    tooltip: &str,
) -> Response {
    let size = Vec2::splat(26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();

    let bg = if active {
        ui.visuals().selection.bg_fill
    } else if resp.hovered() {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        Color32::WHITE
    } else {
        ui.visuals().text_color()
    };
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, 4.0, bg);
    }
    painter.circle_filled(rect.center(), radius, fg);
    resp.on_hover_text(tooltip)
}

pub fn color_swatch_button(
    ui: &mut Ui,
    color: Color32,
    active: bool,
    tooltip: &str,
) -> Response {
    let size = Vec2::splat(22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();

    let inner = rect.shrink(if active { 2.0 } else { 3.5 });
    painter.rect_filled(inner, 3.0, color);
    let border_col = if active {
        ui.visuals().selection.stroke.color
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(90)
    };
    painter.rect_stroke(
        if active { rect.shrink(0.5) } else { inner },
        3.5,
        Stroke::new(if active { 2.0 } else { 1.0 }, border_col),
        StrokeKind::Inside,
    );
    resp.on_hover_text(tooltip)
}

fn draw_icon(p: &Painter, r: Rect, icon: Icon, c: Color32) {
    let st = Stroke::new(1.5, c);
    let st_thin = Stroke::new(1.1, c);
    let pt = |fx: f32, fy: f32| Pos2::new(r.left() + fx * r.width(), r.top() + fy * r.height());
    let line = |a: (f32, f32), b: (f32, f32)| p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], st);

    match icon {
        Icon::Save => {
            p.rect_stroke(Rect::from_min_max(pt(0.1, 0.1), pt(0.9, 0.9)), 1.5, st, StrokeKind::Inside);
            p.rect_stroke(Rect::from_min_max(pt(0.25, 0.1), pt(0.72, 0.4)), 0.5, st_thin, StrokeKind::Inside);
            p.rect_stroke(Rect::from_min_max(pt(0.25, 0.58), pt(0.75, 0.9)), 0.5, st_thin, StrokeKind::Inside);
        }
        Icon::New => {
            p.line_segment([pt(0.2, 0.1), pt(0.65, 0.1)], st);
            p.line_segment([pt(0.65, 0.1), pt(0.85, 0.3)], st);
            p.line_segment([pt(0.85, 0.3), pt(0.85, 0.9)], st);
            p.line_segment([pt(0.85, 0.9), pt(0.2, 0.9)], st);
            p.line_segment([pt(0.2, 0.9), pt(0.2, 0.1)], st);
            line((0.52, 0.42), (0.52, 0.72));
            line((0.37, 0.57), (0.67, 0.57));
        }
        Icon::Open => {
            line((0.1, 0.25), (0.4, 0.25));
            line((0.4, 0.25), (0.5, 0.38));
            line((0.5, 0.38), (0.9, 0.38));
            line((0.9, 0.38), (0.9, 0.85));
            line((0.9, 0.85), (0.1, 0.85));
            line((0.1, 0.85), (0.1, 0.25));
        }
        Icon::ExportPdf => {
            p.rect_stroke(Rect::from_min_max(pt(0.04, 0.14), pt(0.96, 0.86)), 1.5, st_thin, StrokeKind::Inside);
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "PDF",
                egui::FontId::proportional(6.0),
                c,
            );
        }
        Icon::Print => {
            p.rect_stroke(Rect::from_min_max(pt(0.12, 0.38), pt(0.88, 0.75)), 1.0, st, StrokeKind::Inside);
            p.rect_stroke(Rect::from_min_max(pt(0.28, 0.12), pt(0.72, 0.38)), 0.0, st_thin, StrokeKind::Inside);
            p.rect_stroke(Rect::from_min_max(pt(0.28, 0.62), pt(0.72, 0.9)), 0.0, st_thin, StrokeKind::Inside);
        }
        Icon::Cut => {
            p.circle_stroke(pt(0.25, 0.75), r.width() * 0.15, st);
            p.circle_stroke(pt(0.75, 0.75), r.width() * 0.15, st);
            line((0.35, 0.64), (0.78, 0.15));
            line((0.65, 0.64), (0.22, 0.15));
        }
        Icon::Copy => {
            p.rect_stroke(Rect::from_min_max(pt(0.32, 0.32), pt(0.88, 0.88)), 1.5, st, StrokeKind::Inside);
            line((0.12, 0.68), (0.12, 0.12));
            line((0.12, 0.12), (0.68, 0.12));
        }
        Icon::Paste => {
            p.rect_stroke(Rect::from_min_max(pt(0.18, 0.2), pt(0.82, 0.9)), 1.5, st, StrokeKind::Inside);
            p.rect_stroke(Rect::from_min_max(pt(0.34, 0.08), pt(0.66, 0.26)), 1.0, st_thin, StrokeKind::Inside);
        }
        Icon::Undo => {
            line((0.2, 0.42), (0.68, 0.42));
            line((0.68, 0.42), (0.82, 0.56));
            line((0.82, 0.56), (0.82, 0.72));
            line((0.82, 0.72), (0.65, 0.82));
            line((0.2, 0.42), (0.4, 0.22));
            line((0.2, 0.42), (0.4, 0.62));
        }
        Icon::Redo => {
            line((0.8, 0.42), (0.32, 0.42));
            line((0.32, 0.42), (0.18, 0.56));
            line((0.18, 0.56), (0.18, 0.72));
            line((0.18, 0.72), (0.35, 0.82));
            line((0.8, 0.42), (0.6, 0.22));
            line((0.8, 0.42), (0.6, 0.62));
        }
        Icon::Delete => {
            line((0.15, 0.25), (0.85, 0.25));
            line((0.35, 0.25), (0.4, 0.12));
            line((0.4, 0.12), (0.6, 0.12));
            line((0.6, 0.12), (0.65, 0.25));
            p.rect_stroke(Rect::from_min_max(pt(0.24, 0.25), pt(0.76, 0.88)), 1.0, st, StrokeKind::Inside);
        }
        Icon::FirstPage => {
            line((0.22, 0.2), (0.22, 0.8));
            line((0.75, 0.2), (0.4, 0.5));
            line((0.4, 0.5), (0.75, 0.8));
        }
        Icon::PrevPage => {
            line((0.68, 0.2), (0.32, 0.5));
            line((0.32, 0.5), (0.68, 0.8));
        }
        Icon::NextPage => {
            line((0.32, 0.2), (0.68, 0.5));
            line((0.68, 0.5), (0.32, 0.8));
        }
        Icon::LastPage => {
            line((0.78, 0.2), (0.78, 0.8));
            line((0.25, 0.2), (0.6, 0.5));
            line((0.6, 0.5), (0.25, 0.8));
        }
        Icon::NextAnnotated => {
            line((0.22, 0.22), (0.58, 0.5));
            line((0.58, 0.5), (0.22, 0.78));
            p.circle_filled(pt(0.78, 0.5), 2.5, c);
        }
        Icon::NewPage => {
            p.rect_stroke(Rect::from_min_max(pt(0.2, 0.1), pt(0.8, 0.9)), 1.0, st, StrokeKind::Inside);
            line((0.5, 0.34), (0.5, 0.66));
            line((0.34, 0.5), (0.66, 0.5));
        }
        Icon::DeletePage => {
            p.rect_stroke(Rect::from_min_max(pt(0.2, 0.1), pt(0.8, 0.9)), 1.0, st, StrokeKind::Inside);
            line((0.36, 0.36), (0.64, 0.64));
            line((0.64, 0.36), (0.36, 0.64));
        }
        Icon::Fullscreen => {
            line((0.12, 0.35), (0.12, 0.12));
            line((0.12, 0.12), (0.35, 0.12));
            line((0.65, 0.12), (0.88, 0.12));
            line((0.88, 0.12), (0.88, 0.35));
            line((0.88, 0.65), (0.88, 0.88));
            line((0.88, 0.88), (0.65, 0.88));
            line((0.35, 0.88), (0.12, 0.88));
            line((0.12, 0.88), (0.12, 0.65));
        }
        Icon::Pen => {
            line((0.15, 0.85), (0.28, 0.58));
            line((0.28, 0.58), (0.76, 0.1));
            line((0.76, 0.1), (0.9, 0.24));
            line((0.9, 0.24), (0.42, 0.72));
            line((0.42, 0.72), (0.15, 0.85));
        }
        Icon::Eraser => {
            line((0.2, 0.78), (0.66, 0.2));
            line((0.66, 0.2), (0.9, 0.4));
            line((0.9, 0.4), (0.52, 0.86));
            line((0.52, 0.86), (0.12, 0.86));
            line((0.12, 0.86), (0.2, 0.78));
            line((0.38, 0.56), (0.64, 0.76));
        }
        Icon::Highlighter => {
            p.line_segment([pt(0.25, 0.82), pt(0.7, 0.22)], Stroke::new(4.0, c.gamma_multiply(0.55)));
            line((0.15, 0.86), (0.45, 0.86));
        }
        Icon::Text => {
            line((0.2, 0.2), (0.8, 0.2));
            line((0.5, 0.2), (0.5, 0.85));
            line((0.35, 0.85), (0.65, 0.85));
        }
        Icon::SelectRect => {
            let d = Stroke::new(1.3, c);
            for (a, b) in [
                ((0.15, 0.15), (0.38, 0.15)),
                ((0.62, 0.15), (0.85, 0.15)),
                ((0.15, 0.85), (0.38, 0.85)),
                ((0.62, 0.85), (0.85, 0.85)),
                ((0.15, 0.15), (0.15, 0.38)),
                ((0.15, 0.62), (0.15, 0.85)),
                ((0.85, 0.15), (0.85, 0.38)),
                ((0.85, 0.62), (0.85, 0.85)),
            ] {
                p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], d);
            }
        }
        Icon::SelectLasso => {
            p.circle_stroke(pt(0.5, 0.46), r.width() * 0.3, st);
            line((0.36, 0.72), (0.28, 0.9));
        }
        Icon::SelectObject => {
            line((0.25, 0.15), (0.25, 0.85));
            line((0.25, 0.15), (0.78, 0.58));
            line((0.78, 0.58), (0.48, 0.58));
            line((0.48, 0.58), (0.25, 0.85));
        }
        Icon::VerticalSpace => {
            line((0.12, 0.5), (0.88, 0.5));
            line((0.5, 0.12), (0.5, 0.38));
            line((0.38, 0.24), (0.5, 0.12));
            line((0.62, 0.24), (0.5, 0.12));
            line((0.5, 0.88), (0.5, 0.62));
            line((0.38, 0.76), (0.5, 0.88));
            line((0.62, 0.76), (0.5, 0.88));
        }
        Icon::Hand => {
            p.rect_stroke(Rect::from_min_max(pt(0.28, 0.42), pt(0.76, 0.86)), 3.0, st, StrokeKind::Inside);
            line((0.32, 0.42), (0.32, 0.2));
            line((0.48, 0.42), (0.48, 0.14));
            line((0.64, 0.42), (0.64, 0.2));
            line((0.28, 0.64), (0.14, 0.52));
        }
        Icon::DrawRect => {
            p.rect_stroke(Rect::from_min_max(pt(0.14, 0.22), pt(0.86, 0.78)), 1.0, st, StrokeKind::Inside);
        }
        Icon::DrawEllipse => {
            p.circle_stroke(r.center(), r.width().min(r.height()) * 0.38, st);
        }
        Icon::DrawArrow => {
            line((0.15, 0.82), (0.82, 0.18));
            line((0.55, 0.18), (0.82, 0.18));
            line((0.82, 0.18), (0.82, 0.45));
        }
        Icon::DrawDoubleArrow => {
            line((0.18, 0.82), (0.82, 0.18));
            line((0.58, 0.18), (0.82, 0.18));
            line((0.82, 0.18), (0.82, 0.42));
            line((0.18, 0.58), (0.18, 0.82));
            line((0.18, 0.82), (0.42, 0.82));
        }
        Icon::DrawCoords => {
            line((0.2, 0.82), (0.2, 0.15));
            line((0.2, 0.82), (0.88, 0.82));
            line((0.12, 0.27), (0.2, 0.15));
            line((0.28, 0.27), (0.2, 0.15));
            line((0.76, 0.74), (0.88, 0.82));
            line((0.76, 0.9), (0.88, 0.82));
        }
        Icon::DrawLine => {
            line((0.15, 0.85), (0.85, 0.15));
        }
        Icon::DrawSpline => {
            line((0.12, 0.8), (0.35, 0.2));
            line((0.35, 0.2), (0.65, 0.8));
            line((0.65, 0.8), (0.88, 0.2));
        }
        Icon::SnapRotation => {
            p.circle_stroke(r.center(), r.width() * 0.34, st_thin);
            line((0.5, 0.5), (0.82, 0.24));
        }
        Icon::SnapGrid => {
            line((0.33, 0.12), (0.33, 0.88));
            line((0.67, 0.12), (0.67, 0.88));
            line((0.12, 0.33), (0.88, 0.33));
            line((0.12, 0.67), (0.88, 0.67));
        }
        Icon::Fill => {
            p.rect_filled(Rect::from_min_max(pt(0.18, 0.3), pt(0.82, 0.84)), 1.5, c.gamma_multiply(0.45));
            p.rect_stroke(Rect::from_min_max(pt(0.18, 0.3), pt(0.82, 0.84)), 1.5, st, StrokeKind::Inside);
        }
        Icon::DefaultTool => {
            p.circle_stroke(r.center(), r.width() * 0.34, st);
            p.circle_filled(r.center(), 2.2, c);
        }
        Icon::ZoomIn => {
            p.circle_stroke(pt(0.44, 0.44), r.width() * 0.28, st);
            line((0.65, 0.65), (0.9, 0.9));
            line((0.44, 0.3), (0.44, 0.58));
            line((0.3, 0.44), (0.58, 0.44));
        }
        Icon::ZoomOut => {
            p.circle_stroke(pt(0.44, 0.44), r.width() * 0.28, st);
            line((0.65, 0.65), (0.9, 0.9));
            line((0.3, 0.44), (0.58, 0.44));
        }
        Icon::ZoomFit => {
            p.rect_stroke(Rect::from_min_max(pt(0.14, 0.22), pt(0.86, 0.78)), 1.0, st, StrokeKind::Inside);
            line((0.26, 0.5), (0.74, 0.5));
        }
        Icon::Zoom100 => {
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "1:1",
                egui::FontId::proportional(9.0),
                c,
            );
        }
        Icon::GotoPage => {
            p.rect_stroke(Rect::from_min_max(pt(0.18, 0.12), pt(0.82, 0.88)), 1.0, st, StrokeKind::Inside);
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "#",
                egui::FontId::proportional(10.0),
                c,
            );
        }
        Icon::LayerPrev => {
            line((0.2, 0.38), (0.5, 0.68));
            line((0.5, 0.68), (0.8, 0.38));
        }
        Icon::LayerNext => {
            line((0.2, 0.62), (0.5, 0.32));
            line((0.5, 0.32), (0.8, 0.62));
        }
        Icon::LayerTop => {
            line((0.2, 0.25), (0.8, 0.25));
            line((0.2, 0.7), (0.5, 0.4));
            line((0.5, 0.4), (0.8, 0.7));
        }
        Icon::Sidebar => {
            p.rect_stroke(Rect::from_min_max(pt(0.12, 0.18), pt(0.88, 0.82)), 1.0, st, StrokeKind::Inside);
            line((0.36, 0.18), (0.36, 0.82));
        }
        Icon::InsertImage => {
            p.rect_stroke(Rect::from_min_max(pt(0.12, 0.16), pt(0.88, 0.84)), 1.0, st, StrokeKind::Inside);
            p.circle_filled(pt(0.32, 0.36), r.width() * 0.08, c);
            line((0.18, 0.74), (0.44, 0.48));
            line((0.44, 0.48), (0.62, 0.66));
            line((0.62, 0.66), (0.76, 0.52));
            line((0.76, 0.52), (0.84, 0.74));
        }
        Icon::NightPdf => {
            // Crescent moon
            let center = pt(0.50, 0.50);
            p.circle_filled(center, r.width() * 0.32, c);
            let cutout = pt(0.62, 0.40);
            p.circle_filled(cutout, r.width() * 0.25, Color32::from_rgba_unmultiplied(15, 18, 28, 235));
        }
        Icon::Orientation => {
            // Overlapping portrait & landscape page outline
            p.rect_stroke(Rect::from_min_max(pt(0.16, 0.14), pt(0.60, 0.78)), 1.0, st, StrokeKind::Inside);
            p.rect_stroke(Rect::from_min_max(pt(0.34, 0.42), pt(0.88, 0.86)), 1.0, st, StrokeKind::Inside);
        }
        Icon::ShapeRec => {
            // Triangle + spark dot symbolizing shape auto-snap
            line((0.20, 0.78), (0.50, 0.22));
            line((0.50, 0.22), (0.80, 0.78));
            line((0.80, 0.78), (0.20, 0.78));
            p.circle_filled(pt(0.80, 0.22), r.width() * 0.09, c);
        }
        Icon::Laser => {
            p.circle_filled(pt(0.50, 0.50), r.width() * 0.28, Color32::from_rgba_unmultiplied(0xff, 0x3b, 0x5c, 110));
            p.circle_filled(pt(0.50, 0.50), r.width() * 0.14, Color32::from_rgb(0xff, 0x3b, 0x5c));
            p.circle_filled(pt(0.50, 0.50), r.width() * 0.06, Color32::WHITE);
        }
        Icon::Ruler => {
            p.rect_stroke(Rect::from_min_max(pt(0.10, 0.30), pt(0.90, 0.72)), 1.0, st, StrokeKind::Inside);
            for tx in [0.24, 0.38, 0.52, 0.66, 0.80] {
                line((tx, 0.30), (tx, 0.48));
            }
        }
    }
}
