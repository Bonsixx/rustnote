use crate::model::*;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ToolKind {
    Pen,
    Eraser,
    Highlighter,
    Text,
    SelectRect,
    SelectRegion,
    SelectObject,
    VerticalSpace,
    Hand,
    Laser,
}

impl ToolKind {
    pub fn is_selection(self) -> bool {
        matches!(self, Self::SelectRect | Self::SelectRegion | Self::SelectObject)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EraserMode {
    Standard,
    Whiteout,
    DeleteStroke,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DrawingType {
    Default,
    Rectangle,
    Ellipse,
    Arrow,
    DoubleArrow,
    CoordinateSystem,
    Line,
    Spline,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolState {
    pub active: ToolKind,
    pub pen_color: Color,
    pub pen_size: ToolSize,
    pub pen_style: LineStyle,
    pub pen_fill: bool,
    pub pen_fill_alpha: u8,
    pub highlighter_color: Color,
    pub highlighter_size: ToolSize,
    pub highlighter_fill: bool,
    pub highlighter_fill_alpha: u8,
    pub eraser_size: ToolSize,
    pub eraser_mode: EraserMode,
    pub text_color: Color,
    pub text_size: f64,
    pub text_font: String,
    pub drawing_type: DrawingType,
    pub snap_rotation: bool,
    pub snap_grid: bool,
    pub snap_grid_size: f64,
}

impl Default for ToolState {
    /// Default pen, highlighter, and eraser tool settings
    fn default() -> Self {
        Self {
            active: ToolKind::Pen,
            pen_color: Color::BLACK,
            pen_size: ToolSize::Fine,
            pen_style: LineStyle::Plain,
            pen_fill: false,
            pen_fill_alpha: 89,
            highlighter_color: Color::ORANGE,
            highlighter_size: ToolSize::Medium,
            highlighter_fill: false,
            highlighter_fill_alpha: 128,
            eraser_size: ToolSize::Fine,
            eraser_mode: EraserMode::DeleteStroke,
            text_color: Color::BLACK,
            text_size: 12.0,
            text_font: "Sans".to_string(),
            drawing_type: DrawingType::Default,
            snap_rotation: true,
            snap_grid: true,
            snap_grid_size: 14.17,
        }
    }
}

impl ToolState {
    pub fn current_color(&self) -> Color {
        match self.active {
            ToolKind::Highlighter => self.highlighter_color,
            ToolKind::Text => self.text_color,
            _ => self.pen_color,
        }
    }

    pub fn set_current_color(&mut self, c: Color) {
        match self.active {
            ToolKind::Highlighter => self.highlighter_color = c,
            ToolKind::Text => self.text_color = c,
            _ => self.pen_color = c,
        }
    }

    pub fn current_size(&self) -> ToolSize {
        match self.active {
            ToolKind::Highlighter => self.highlighter_size,
            ToolKind::Eraser => self.eraser_size,
            _ => self.pen_size,
        }
    }

    pub fn set_current_size(&mut self, s: ToolSize) {
        match self.active {
            ToolKind::Highlighter => self.highlighter_size = s,
            ToolKind::Eraser => self.eraser_size = s,
            _ => self.pen_size = s,
        }
    }

    pub fn current_fill(&self) -> bool {
        match self.active {
            ToolKind::Highlighter => self.highlighter_fill,
            _ => self.pen_fill,
        }
    }

    pub fn set_current_fill(&mut self, f: bool) {
        match self.active {
            ToolKind::Highlighter => self.highlighter_fill = f,
            _ => self.pen_fill = f,
        }
    }

    pub fn snap_point(&self, x: f64, y: f64) -> (f64, f64) {
        if self.snap_grid && self.snap_grid_size > 1.0 {
            let g = self.snap_grid_size;
            ((x / g).round() * g, (y / g).round() * g)
        } else {
            (x, y)
        }
    }

    pub fn snap_line_end(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> (f64, f64) {
        let (mut ex, mut ey) = if self.snap_grid {
            self.snap_point(x1, y1)
        } else {
            (x1, y1)
        };
        if self.snap_rotation {
            let dx = ex - x0;
            let dy = ey - y0;
            let dist = dx.hypot(dy);
            if dist > 4.0 {
                let angle = dy.atan2(dx);
                let step = std::f64::consts::FRAC_PI_4; // 45° increments
                let snapped = (angle / step).round() * step;
                if (angle - snapped).abs() < 0.2 {
                    ex = x0 + snapped.cos() * dist;
                    ey = y0 + snapped.sin() * dist;
                }
            }
        }
        (ex, ey)
    }
}

/// Convert a shape drag (start -> end) into polyline points for a `Stroke`.
pub fn build_shape_points(
    kind: DrawingType,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
) -> Vec<Point> {
    let pt = |x: f64, y: f64| Point::new(x, y, None);
    match kind {
        DrawingType::Rectangle => vec![pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1), pt(x0, y0)],
        DrawingType::Ellipse => {
            let cx = (x0 + x1) * 0.5;
            let cy = (y0 + y1) * 0.5;
            let rx = (x1 - x0).abs() * 0.5;
            let ry = (y1 - y0).abs() * 0.5;
            let steps = 48;
            (0..=steps)
                .map(|i| {
                    let a = TAU * i as f64 / steps as f64;
                    pt(cx + rx * a.cos(), cy + ry * a.sin())
                })
                .collect()
        }
        DrawingType::Arrow => {
            let mut pts = vec![pt(x0, y0), pt(x1, y1)];
            append_arrowhead(&mut pts, x0, y0, x1, y1);
            pts
        }
        DrawingType::DoubleArrow => {
            let mut pts = vec![pt(x1, y1)];
            append_arrowhead(&mut pts, x1, y1, x0, y0);
            pts.push(pt(x1, y1));
            append_arrowhead(&mut pts, x0, y0, x1, y1);
            pts
        }
        DrawingType::CoordinateSystem => {
            // L-shaped axes with arrowheads
            let mut pts = vec![pt(x0, y0)];
            append_arrowhead(&mut pts, x0, y1, x0, y0);
            pts.push(pt(x0, y1));
            pts.push(pt(x1, y1));
            append_arrowhead(&mut pts, x0, y1, x1, y1);
            pts
        }
        DrawingType::Line | DrawingType::Default | DrawingType::Spline => {
            vec![pt(x0, y0), pt(x1, y1)]
        }
    }
}

fn append_arrowhead(pts: &mut Vec<Point>, fx: f64, fy: f64, tx: f64, ty: f64) {
    let dx = tx - fx;
    let dy = ty - fy;
    let len = dx.hypot(dy);
    if len < 1.0 {
        return;
    }
    let head = (len * 0.2).clamp(6.0, 16.0);
    let ang = dy.atan2(dx);
    let a1 = ang + std::f64::consts::PI - 0.45;
    let a2 = ang + std::f64::consts::PI + 0.45;
    pts.push(Point::new(tx + head * a1.cos(), ty + head * a1.sin(), None));
    pts.push(Point::new(tx, ty, None));
    pts.push(Point::new(tx + head * a2.cos(), ty + head * a2.sin(), None));
    pts.push(Point::new(tx, ty, None));
}

/// Shortest squared distance from point `(px, py)` to line segment `(x0, y0)-(x1, y1)`
pub fn dist_sq_to_segment(px: f64, py: f64, x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-12 {
        return (px - x0).powi(2) + (py - y0).powi(2);
    }
    let t = (((px - x0) * dx + (py - y0) * dy) / len_sq).clamp(0.0, 1.0);
    let cx = x0 + t * dx;
    let cy = y0 + t * dy;
    (px - cx).powi(2) + (py - cy).powi(2)
}

pub fn stroke_hits_circle(s: &Stroke, cx: f64, cy: f64, radius: f64) -> bool {
    let eff = radius + s.width * 0.5;
    let eff_sq = eff * eff;
    if !s.bbox().intersects(&Rect {
        min_x: cx - radius,
        min_y: cy - radius,
        max_x: cx + radius,
        max_y: cy + radius,
    }) {
        return false;
    }
    for w in s.points.windows(2) {
        if dist_sq_to_segment(cx, cy, w[0].x, w[0].y, w[1].x, w[1].y) <= eff_sq {
            return true;
        }
    }
    false
}

/// Standard eraser algorithm: splits a stroke into surviving sub-strokes outside the eraser circle.
/// Returns `None` if the stroke was untouched, or `Some(pieces)` if modified (empty = completely erased).
pub fn split_stroke_with_circle(s: &Stroke, cx: f64, cy: f64, radius: f64) -> Option<Vec<Stroke>> {
    if !stroke_hits_circle(s, cx, cy, radius) {
        return None;
    }

    let eff = radius + s.width * 0.5;
    let r_sq = eff * eff;
    let inside = |p: Point| (p.x - cx).powi(2) + (p.y - cy).powi(2) <= r_sq;

    let mut pieces: Vec<Vec<Point>> = Vec::new();
    let mut current: Vec<Point> = Vec::new();

    for i in 0..s.points.len().saturating_sub(1) {
        let a = s.points[i];
        let b = s.points[i + 1];
        let a_in = inside(a);
        let b_in = inside(b);

        if !a_in && !b_in {
            // Check if segment crosses circle cleanly
            if dist_sq_to_segment(cx, cy, a.x, a.y, b.x, b.y) <= r_sq {
                if let Some((t1, t2)) = segment_circle_intersections(a.x, a.y, b.x, b.y, cx, cy, eff) {
                    if current.is_empty() {
                        current.push(a);
                    }
                    let enter = Point::new(a.x + (b.x - a.x) * t1, a.y + (b.y - a.y) * t1, None);
                    current.push(enter);
                    if current.len() >= 2 {
                        pieces.push(std::mem::take(&mut current));
                    } else {
                        current.clear();
                    }
                    let exit = Point::new(
                        a.x + (b.x - a.x) * t2,
                        a.y + (b.y - a.y) * t2,
                        a.pressure,
                    );
                    current.push(exit);
                    current.push(b);
                } else {
                    if current.is_empty() {
                        current.push(a);
                    }
                    current.push(b);
                }
            } else {
                if current.is_empty() {
                    current.push(a);
                }
                current.push(b);
            }
        } else if !a_in && b_in {
            if current.is_empty() {
                current.push(a);
            }
            if let Some((t1, _)) = segment_circle_intersections(a.x, a.y, b.x, b.y, cx, cy, eff) {
                current.push(Point::new(a.x + (b.x - a.x) * t1, a.y + (b.y - a.y) * t1, None));
            }
            if current.len() >= 2 {
                pieces.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
        } else if a_in && !b_in {
            if let Some((_, t2)) = segment_circle_intersections(a.x, a.y, b.x, b.y, cx, cy, eff) {
                current.push(Point::new(
                    a.x + (b.x - a.x) * t2,
                    a.y + (b.y - a.y) * t2,
                    a.pressure,
                ));
            }
            current.push(b);
        }
        // both inside: skip segment
    }
    if current.len() >= 2 {
        pieces.push(current);
    }

    let out = pieces
        .into_iter()
        .map(|mut pts| {
            if let Some(last) = pts.last_mut() {
                last.pressure = None;
            }
            Stroke {
                points: pts,
                ..s.clone()
            }
        })
        .collect();
    Some(out)
}

fn segment_circle_intersections(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    cx: f64,
    cy: f64,
    r: f64,
) -> Option<(f64, f64)> {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let fx = x0 - cx;
    let fy = y0 - cy;
    let a = dx * dx + dy * dy;
    if a < 1e-12 {
        return None;
    }
    let b = 2.0 * (fx * dx + fy * dy);
    let c = fx * fx + fy * fy - r * r;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let sq = disc.sqrt();
    let t1 = ((-b - sq) / (2.0 * a)).clamp(0.0, 1.0);
    let t2 = ((-b + sq) / (2.0 * a)).clamp(0.0, 1.0);
    Some((t1, t2))
}

/// Ray-casting point-in-polygon check for lasso selection
pub fn point_in_polygon(px: f64, py: f64, poly: &[(f64, f64)]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersect = ((yi > py) != (yj > py))
            && (px < (xj - xi) * (py - yi) / ((yj - yi) + 1e-12) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn element_in_rect(e: &Element, r: &Rect) -> bool {
    match e {
        Element::Stroke(s) => s.points.iter().any(|p| r.contains_point(p.x, p.y)),
        Element::Text(t) => t.bbox().intersects(r),
        Element::Image(i) => i.rect.intersects(r),
        Element::Raw(_) => false,
    }
}

pub fn element_in_polygon(e: &Element, poly: &[(f64, f64)]) -> bool {
    match e {
        Element::Stroke(s) => s.points.iter().any(|p| point_in_polygon(p.x, p.y, poly)),
        Element::Text(t) => {
            let b = t.bbox();
            point_in_polygon((b.min_x + b.max_x) * 0.5, (b.min_y + b.max_y) * 0.5, poly)
        }
        Element::Image(i) => point_in_polygon(
            (i.rect.min_x + i.rect.max_x) * 0.5,
            (i.rect.min_y + i.rect.max_y) * 0.5,
            poly,
        ),
        Element::Raw(_) => false,
    }
}

pub fn hit_test_element(e: &Element, px: f64, py: f64, tol: f64) -> bool {
    match e {
        Element::Stroke(s) => stroke_hits_circle(s, px, py, tol),
        Element::Text(t) => t.bbox().contains_point(px, py),
        Element::Image(i) => i.rect.contains_point(px, py),
        Element::Raw(_) => false,
    }
}
