use crate::model::Point;
use std::f64::consts::TAU;

/// Real-time exponential moving average smoothing for incoming pen samples.
/// Preserves raw stylus pressure on the returned sample.
pub fn smooth_point_ema(prev: Point, raw: Point, strength: f32) -> Point {
    let s = strength.clamp(0.0, 0.85) as f64;
    let alpha = (1.0 - s).clamp(0.15, 1.0);
    Point::new(
        prev.x + alpha * (raw.x - prev.x),
        prev.y + alpha * (raw.y - prev.y),
        raw.pressure,
    )
}

/// Gentle interior 3-point weighted smoothing `[0.2, 0.6, 0.2]`, keeping exact
/// endpoints and per-point pressure untouched.
pub fn smooth_stroke_pass(points: &mut [Point], strength: f32) {
    if strength <= 0.05 || points.len() < 4 {
        return;
    }
    let blend = strength.clamp(0.0, 0.85) as f64;
    let orig: Vec<Point> = points.to_vec();
    for i in 1..points.len() - 1 {
        let sx = 0.2 * orig[i - 1].x + 0.6 * orig[i].x + 0.2 * orig[i + 1].x;
        let sy = 0.2 * orig[i - 1].y + 0.6 * orig[i].y + 0.2 * orig[i + 1].y;
        points[i].x = orig[i].x + blend * (sx - orig[i].x);
        points[i].y = orig[i].y + blend * (sy - orig[i].y);
    }
}

/// Lightweight geometric recognizer for single hand-drawn strokes.
/// Returns snapped clean points for line, circle/ellipse, rectangle, or triangle.
pub fn recognize_shape(points: &[Point]) -> Option<Vec<Point>> {
    if points.len() < 6 {
        return None;
    }

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut arc_len = 0.0;

    for (i, p) in points.iter().enumerate() {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
        if i > 0 {
            arc_len += (p.x - points[i - 1].x).hypot(p.y - points[i - 1].y);
        }
    }

    let bw = max_x - min_x;
    let bh = max_y - min_y;
    let max_dim = bw.max(bh);
    if max_dim < 28.0 || arc_len < 32.0 {
        return None;
    }

    let first = points[0];
    let last = points[points.len() - 1];
    let start_end = (last.x - first.x).hypot(last.y - first.y);

    // 1. Straight line detection
    if start_end >= 28.0 && arc_len / start_end <= 1.08 {
        let max_dev = points
            .iter()
            .map(|p| point_to_line_dist(p.x, p.y, first.x, first.y, last.x, last.y))
            .fold(0.0_f64, f64::max);
        let tol = (start_end * 0.055).max(3.5);
        if max_dev <= tol {
            return Some(vec![
                Point::new(first.x, first.y, None),
                Point::new(last.x, last.y, None),
            ]);
        }
    }

    // 2. Closed shapes (circle/ellipse, rectangle, triangle)
    let closed_tol = (max_dim * 0.30).max(16.0);
    if start_end > closed_tol || arc_len < 80.0 {
        return None;
    }

    // Try circle / ellipse first
    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;
    let rx = bw * 0.5;
    let ry = bh * 0.5;
    if rx >= 12.0 && ry >= 12.0 {
        let mut sum_err = 0.0;
        let mut max_err = 0.0_f64;
        for p in points {
            let nx = (p.x - cx) / rx;
            let ny = (p.y - cy) / ry;
            let e = ((nx * nx + ny * ny).sqrt() - 1.0).abs();
            sum_err += e;
            max_err = max_err.max(e);
        }
        let mean_err = sum_err / points.len() as f64;
        if mean_err <= 0.13 && max_err <= 0.28 {
            let (erx, ery) = if (rx - ry).abs() / rx.max(ry) < 0.18 {
                let r = (rx + ry) * 0.5;
                (r, r)
            } else {
                (rx, ry)
            };
            let steps = 48usize;
            let mut out = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let a = (i as f64 / steps as f64) * TAU;
                out.push(Point::new(cx + erx * a.cos(), cy + ery * a.sin(), None));
            }
            return Some(out);
        }
    }

    // Try polygon (rectangle / triangle) using RDP simplification
    let mut closed: Vec<(f64, f64)> = points.iter().map(|p| (p.x, p.y)).collect();
    closed.push((first.x, first.y));
    let eps = max_dim * 0.09;
    let mut simp = rdp_simplify(&closed, eps);
    if simp.len() >= 2 {
        let d = (simp[0].0 - simp[simp.len() - 1].0).hypot(simp[0].1 - simp[simp.len() - 1].1);
        if d < eps * 1.5 {
            simp.pop();
        }
    }

    // Rectangle (4 near-orthogonal corners)
    if simp.len() == 4 {
        let mut orthogonal = true;
        for i in 0..4 {
            let p_prev = simp[(i + 3) % 4];
            let p_cur = simp[i];
            let p_next = simp[(i + 1) % 4];
            let v1 = (p_prev.0 - p_cur.0, p_prev.1 - p_cur.1);
            let v2 = (p_next.0 - p_cur.0, p_next.1 - p_cur.1);
            let l1 = v1.0.hypot(v1.1);
            let l2 = v2.0.hypot(v2.1);
            if l1 < 14.0 || l2 < 14.0 {
                orthogonal = false;
                break;
            }
            let cos = (v1.0 * v2.0 + v1.1 * v2.1) / (l1 * l2);
            if cos.abs() >= 0.32 {
                orthogonal = false;
                break;
            }
        }
        if orthogonal {
            return Some(vec![
                Point::new(min_x, min_y, None),
                Point::new(max_x, min_y, None),
                Point::new(max_x, max_y, None),
                Point::new(min_x, max_y, None),
                Point::new(min_x, min_y, None),
            ]);
        }
    }

    // Triangle (3 vertices with edges >= 20 pt)
    if simp.len() == 3 {
        let mut valid = true;
        for i in 0..3 {
            let a = simp[i];
            let b = simp[(i + 1) % 3];
            if (b.0 - a.0).hypot(b.1 - a.1) < 20.0 {
                valid = false;
                break;
            }
        }
        if valid {
            return Some(vec![
                Point::new(simp[0].0, simp[0].1, None),
                Point::new(simp[1].0, simp[1].1, None),
                Point::new(simp[2].0, simp[2].1, None),
                Point::new(simp[0].0, simp[0].1, None),
            ]);
        }
    }

    None
}

fn point_to_line_dist(px: f64, py: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = dx.hypot(dy);
    if len < 1e-6 {
        return (px - x1).hypot(py - y1);
    }
    ((px - x1) * dy - (py - y1) * dx).abs() / len
}

fn rdp_simplify(pts: &[(f64, f64)], eps: f64) -> Vec<(f64, f64)> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let first = pts[0];
    let last = pts[pts.len() - 1];
    let mut max_d = -1.0_f64;
    let mut idx = 0usize;
    for (i, &p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let d = point_to_line_dist(p.0, p.1, first.0, first.1, last.0, last.1);
        if d > max_d {
            max_d = d;
            idx = i;
        }
    }
    if max_d > eps {
        let mut left = rdp_simplify(&pts[..=idx], eps);
        let right = rdp_simplify(&pts[idx..], eps);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![first, last]
    }
}
