use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Default A4 page size in typographic points (1 pt = 1/72 in), from PageTemplateSettings.cpp
pub const A4_WIDTH: f64 = 595.275591;
pub const A4_HEIGHT: f64 = 841.889764;

/// Tool sizes in typographic points, from ToolHandler.cpp
pub const PEN_SIZES: [f64; 5] = [0.42, 0.85, 1.41, 2.26, 5.67];
pub const ERASER_SIZES: [f64; 5] = [1.0, 2.83, 8.50, 12.0, 18.0];
pub const HIGHLIGHTER_SIZES: [f64; 5] = [1.0, 2.83, 8.50, 19.84, 30.0];

/// Default Xournal palette (palettes/xournal.gpl)
pub const XOURNAL_PALETTE: [(Color, &str); 11] = [
    (Color::rgb(0, 0, 0), "Nero"),
    (Color::rgb(0, 128, 0), "Verde"),
    (Color::rgb(0, 192, 255), "Azzurro"),
    (Color::rgb(0, 255, 0), "Verde chiaro"),
    (Color::rgb(51, 51, 204), "Blu"),
    (Color::rgb(128, 128, 128), "Grigio"),
    (Color::rgb(255, 0, 0), "Rosso"),
    (Color::rgb(255, 0, 255), "Magenta"),
    (Color::rgb(255, 128, 0), "Arancione"),
    (Color::rgb(255, 255, 0), "Giallo"),
    (Color::rgb(255, 255, 255), "Bianco"),
];

/// Background constants from src/core/view/background/* & Color.h
pub mod bg_colors {
    use super::Color;
    pub const DODGERBLUE: Color = Color::rgb(0x40, 0xa0, 0xff);
    pub const DEEPPINK: Color = Color::rgb(0xff, 0x00, 0x80);
    pub const SILVER: Color = Color::rgb(0xbd, 0xbd, 0xbd);
    pub const DARKSLATEGRAY: Color = Color::rgb(0x43, 0x43, 0x43);
    pub const MIDNIGHTBLUE: Color = Color::rgb(0x22, 0x00, 0x80);
    pub const BLACK: Color = Color::rgb(0x00, 0x00, 0x00);
    pub const WHITE: Color = Color::rgb(0xff, 0xff, 0xff);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    #[cfg(test)]
    pub const RED: Self = Self::rgb(255, 0, 0);
    pub const ORANGE: Self = Self::rgb(255, 128, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// BT.709 relative luminance check matching Xournal++ ColorU8::isLight()
    pub fn is_light(self) -> bool {
        let lum = (0.2126 * self.r as f64 + 0.7152 * self.g as f64 + 0.0722 * self.b as f64) / 255.0;
        lum > 0.5
    }

    /// Format as `#rrggbbaa` (lowercase) matching SaveHandler::getColorStr
    pub fn to_xopp_hex(self, alpha_override: Option<u8>) -> String {
        let a = alpha_override.unwrap_or(self.a);
        format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, a)
    }

    /// Parse `#rrggbbaa`, `#rrggbb`, or Xournal v1 named colors
    pub fn parse_xopp(s: &str) -> Self {
        let s = s.trim();
        if let Some(hex) = s.strip_prefix('#') {
            if hex.len() == 8 {
                if let Ok(v) = u32::from_str_radix(hex, 16) {
                    return Self::rgba(
                        ((v >> 24) & 0xff) as u8,
                        ((v >> 16) & 0xff) as u8,
                        ((v >> 8) & 0xff) as u8,
                        (v & 0xff) as u8,
                    );
                }
            } else if hex.len() == 6 {
                if let Ok(v) = u32::from_str_radix(hex, 16) {
                    return Self::rgb(
                        ((v >> 16) & 0xff) as u8,
                        ((v >> 8) & 0xff) as u8,
                        (v & 0xff) as u8,
                    );
                }
            }
        }
        match s.to_ascii_lowercase().as_str() {
            "black" => Self::rgb(0, 0, 0),
            "blue" => Self::rgb(51, 51, 204),
            "red" => Self::rgb(255, 0, 0),
            "green" => Self::rgb(0, 128, 0),
            "gray" | "grey" => Self::rgb(128, 128, 128),
            "lightblue" => Self::rgb(0, 192, 255),
            "lightgreen" => Self::rgb(0, 255, 0),
            "magenta" => Self::rgb(255, 0, 255),
            "orange" => Self::rgb(255, 128, 0),
            "yellow" => Self::rgb(255, 255, 0),
            "white" => Self::rgb(255, 255, 255),
            _ => Self::BLACK,
        }
    }

    pub fn to_egui(self) -> egui::Color32 {
        egui::Color32::from_rgba_unmultiplied(self.r, self.g, self.b, self.a)
    }

    pub fn to_egui_opaque(self) -> egui::Color32 {
        egui::Color32::from_rgb(self.r, self.g, self.b)
    }

    pub fn to_skia(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(self.r, self.g, self.b, self.a)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ToolSize {
    VeryFine = 0,
    Fine = 1,
    Medium = 2,
    Thick = 3,
    VeryThick = 4,
}

impl ToolSize {
    pub const ALL: [Self; 5] = [
        Self::VeryFine,
        Self::Fine,
        Self::Medium,
        Self::Thick,
        Self::VeryThick,
    ];

    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn pen_width(self) -> f64 {
        PEN_SIZES[self.idx()]
    }

    pub fn eraser_width(self) -> f64 {
        ERASER_SIZES[self.idx()]
    }

    pub fn highlighter_width(self) -> f64 {
        HIGHLIGHTER_SIZES[self.idx()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StrokeTool {
    Pen,
    Highlighter,
    Eraser,
}

impl StrokeTool {
    pub fn as_xopp(self) -> &'static str {
        match self {
            Self::Pen => "pen",
            Self::Highlighter => "highlighter",
            Self::Eraser => "eraser",
        }
    }

    pub fn parse_xopp(s: &str) -> Self {
        match s {
            "highlighter" => Self::Highlighter,
            "eraser" => Self::Eraser,
            _ => Self::Pen,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CapStyle {
    Round,
    Butt,
    Square,
}

impl CapStyle {
    pub fn as_xopp(self) -> &'static str {
        match self {
            Self::Round => "round",
            Self::Butt => "butt",
            Self::Square => "square",
        }
    }

    pub fn parse_xopp(s: &str) -> Self {
        match s {
            "butt" => Self::Butt,
            "square" => Self::Square,
            _ => Self::Round,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LineStyle {
    Plain,
    Dash,
    DashDot,
    Dot,
    Custom(Vec<f64>),
}

impl LineStyle {
    pub fn as_xopp(&self) -> Option<String> {
        match self {
            Self::Plain => None,
            Self::Dash => Some("dash".to_string()),
            Self::DashDot => Some("dashdot".to_string()),
            Self::Dot => Some("dot".to_string()),
            Self::Custom(d) => {
                if d.is_empty() {
                    None
                } else {
                    Some(
                        d.iter()
                            .map(|v| format_f64(*v))
                            .collect::<Vec<_>>()
                            .join(" "),
                    )
                }
            }
        }
    }

    pub fn parse_xopp(s: &str) -> Self {
        let s = s.trim();
        match s {
            "" | "plain" | "solid" => Self::Plain,
            "dash" => Self::Dash,
            "dashdot" => Self::DashDot,
            "dot" => Self::Dot,
            _ => {
                let vals: Vec<f64> = s
                    .split_whitespace()
                    .filter_map(|t| t.parse::<f64>().ok())
                    .collect();
                if vals.is_empty() {
                    Self::Plain
                } else {
                    Self::Custom(vals)
                }
            }
        }
    }

    /// Dash pattern scaled by stroke width, matching Xournal++ StrokeStyle
    pub fn dash_array(&self, width: f64) -> Option<Vec<f32>> {
        let w = width.max(0.5) as f32;
        match self {
            Self::Plain => None,
            Self::Dash => Some(vec![6.0 * w, 3.0 * w]),
            Self::DashDot => Some(vec![6.0 * w, 3.0 * w, 0.5 * w, 3.0 * w]),
            Self::Dot => Some(vec![0.5 * w, 3.0 * w]),
            Self::Custom(v) => {
                let arr: Vec<f32> = v.iter().map(|x| (*x as f32 * w).max(0.2)).collect();
                if arr.is_empty() { None } else { Some(arr) }
            }
        }
    }
}

/// 2D point on a page with optional absolute stroke width for this segment (`pressure`).
/// In `.xopp`, `pressure` stores the absolute width (pt) of the segment starting at this point;
/// `None` means uniform width (`stroke.width`). The last point of a pressure stroke has `None`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub pressure: Option<f64>,
}

impl Point {
    pub fn new(x: f64, y: f64, pressure: Option<f64>) -> Self {
        Self { x, y, pressure }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub tool: StrokeTool,
    pub color: Color,
    /// Nominal width in pt
    pub width: f64,
    pub points: Vec<Point>,
    pub cap_style: CapStyle,
    pub line_style: LineStyle,
    /// `-1` means no fill; `0..=255` means fill alpha
    pub fill: i32,
    pub audio_fn: Option<String>,
    pub audio_ts: Option<u64>,
}

impl Stroke {
    pub fn has_pressure(&self) -> bool {
        if self.points.len() < 2 {
            return false;
        }
        self.points[..self.points.len() - 1]
            .iter()
            .any(|p| p.pressure.is_some())
    }

    pub fn bbox(&self) -> Rect {
        if self.points.is_empty() {
            return Rect::ZERO;
        }
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut max_w = self.width;
        for p in &self.points {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
            if let Some(w) = p.pressure {
                max_w = max_w.max(w);
            }
        }
        let pad = max_w * 0.5 + 0.5;
        Rect {
            min_x: min_x - pad,
            min_y: min_y - pad,
            max_x: max_x + pad,
            max_y: max_y + pad,
        }
    }

    pub fn translate(&mut self, dx: f64, dy: f64) {
        for p in &mut self.points {
            p.x += dx;
            p.y += dy;
        }
    }

    pub fn scale_around(&mut self, ax: f64, ay: f64, sx: f64, sy: f64) {
        let w_scale = ((sx.abs() + sy.abs()) * 0.5).max(0.05);
        self.width = (self.width * w_scale).max(0.2);
        for p in &mut self.points {
            p.x = ax + (p.x - ax) * sx;
            p.y = ay + (p.y - ay) * sy;
            if let Some(pr) = &mut p.pressure {
                *pr = (*pr * w_scale).max(0.1);
            }
        }
    }

    pub fn rotate_around(&mut self, cx: f64, cy: f64, angle_rad: f64) {
        let (sin, cos) = angle_rad.sin_cos();
        for p in &mut self.points {
            let dx = p.x - cx;
            let dy = p.y - cy;
            p.x = cx + dx * cos - dy * sin;
            p.y = cy + dx * sin + dy * cos;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

impl TextAlign {
    pub fn as_xopp(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
        }
    }

    pub fn parse_xopp(s: &str) -> Self {
        match s {
            "center" => Self::Center,
            "right" => Self::Right,
            _ => Self::Left,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextElement {
    pub font: String,
    pub size: f64,
    pub x: f64,
    pub y: f64,
    pub color: Color,
    pub text: String,
    pub wrap: Option<f64>,
    pub align: TextAlign,
    pub justify: bool,
    /// Optional affine matrix from v5 `.xopp` files (`xx yx xy yy tx ty`)
    pub matrix: Option<[f64; 6]>,
    pub audio_fn: Option<String>,
    pub audio_ts: Option<u64>,
}

impl TextElement {
    pub fn bbox(&self) -> Rect {
        let lines: Vec<&str> = if self.text.is_empty() {
            vec![" "]
        } else {
            self.text.lines().collect()
        };
        let max_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) as f64;
        let w = self.wrap.unwrap_or((max_chars * self.size * 0.6).max(self.size * 2.0));
        let h = (lines.len().max(1) as f64) * self.size * 1.3;
        Rect {
            min_x: self.x,
            min_y: self.y,
            max_x: self.x + w,
            max_y: self.y + h,
        }
    }

    pub fn translate(&mut self, dx: f64, dy: f64) {
        self.x += dx;
        self.y += dy;
        if let Some(m) = &mut self.matrix {
            m[4] += dx;
            m[5] += dy;
        }
    }

    pub fn scale_around(&mut self, ax: f64, ay: f64, sx: f64, sy: f64) {
        let f_scale = ((sx.abs() + sy.abs()) * 0.5).max(0.1);
        self.x = ax + (self.x - ax) * sx;
        self.y = ay + (self.y - ay) * sy;
        self.size = (self.size * f_scale).clamp(4.0, 200.0);
    }

    pub fn rotate_around(&mut self, cx: f64, cy: f64, angle_rad: f64) {
        let (sin, cos) = angle_rad.sin_cos();
        let dx = self.x - cx;
        let dy = self.y - cy;
        self.x = cx + dx * cos - dy * sin;
        self.y = cy + dx * sin + dy * cos;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImageElement {
    pub rect: Rect,
    pub data: Vec<u8>,
    pub natural_size: Option<(f64, f64)>,
    pub matrix: Option<[f64; 6]>,
}

impl ImageElement {
    pub fn bbox(&self) -> Rect {
        self.rect
    }

    pub fn translate(&mut self, dx: f64, dy: f64) {
        self.rect.min_x += dx;
        self.rect.max_x += dx;
        self.rect.min_y += dy;
        self.rect.max_y += dy;
        if let Some(m) = &mut self.matrix {
            m[4] += dx;
            m[5] += dy;
        }
    }

    pub fn scale_around(&mut self, ax: f64, ay: f64, sx: f64, sy: f64) {
        let x0 = ax + (self.rect.min_x - ax) * sx;
        let x1 = ax + (self.rect.max_x - ax) * sx;
        let y0 = ay + (self.rect.min_y - ay) * sy;
        let y1 = ay + (self.rect.max_y - ay) * sy;
        let mut r = Rect::from_points(x0, y0, x1, y1);
        if r.width() < 12.0 {
            let cx = (r.min_x + r.max_x) * 0.5;
            r.min_x = cx - 6.0;
            r.max_x = cx + 6.0;
        }
        if r.height() < 12.0 {
            let cy = (r.min_y + r.max_y) * 0.5;
            r.min_y = cy - 6.0;
            r.max_y = cy + 6.0;
        }
        self.rect = r;
    }

    pub fn rotate_around(&mut self, cx: f64, cy: f64, angle_rad: f64) {
        let icx = (self.rect.min_x + self.rect.max_x) * 0.5;
        let icy = (self.rect.min_y + self.rect.max_y) * 0.5;
        let hw = self.rect.width() * 0.5;
        let hh = self.rect.height() * 0.5;
        let (sin, cos) = angle_rad.sin_cos();
        let dx = icx - cx;
        let dy = icy - cy;
        let ncx = cx + dx * cos - dy * sin;
        let ncy = cy + dx * sin + dy * cos;
        self.rect = Rect {
            min_x: ncx - hw,
            min_y: ncy - hh,
            max_x: ncx + hw,
            max_y: ncy + hh,
        };
        let prev_angle = self.rotation_rad();
        let new_angle = prev_angle + angle_rad;
        let (ns, nc) = new_angle.sin_cos();
        self.matrix = Some([nc, ns, -ns, nc, 0.0, 0.0]);
    }

    pub fn rotation_rad(&self) -> f64 {
        self.matrix
            .map(|m| m[1].atan2(m[0]))
            .unwrap_or(0.0)
    }
}

/// Preserved XML node (e.g. `<teximage>`, `<link>`) for lossless `.xopp` round-trip
#[derive(Clone, Debug, PartialEq)]
pub struct RawXmlElement {
    pub tag: String,
    pub raw_xml: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    Stroke(Stroke),
    Text(TextElement),
    Image(ImageElement),
    Raw(RawXmlElement),
}

impl Element {
    pub fn bbox(&self) -> Option<Rect> {
        match self {
            Self::Stroke(s) => Some(s.bbox()),
            Self::Text(t) => Some(t.bbox()),
            Self::Image(i) => Some(i.bbox()),
            Self::Raw(_) => None,
        }
    }

    pub fn translate(&mut self, dx: f64, dy: f64) {
        match self {
            Self::Stroke(s) => s.translate(dx, dy),
            Self::Text(t) => t.translate(dx, dy),
            Self::Image(i) => i.translate(dx, dy),
            Self::Raw(_) => {}
        }
    }

    pub fn scale_around(&mut self, ax: f64, ay: f64, sx: f64, sy: f64) {
        match self {
            Self::Stroke(s) => s.scale_around(ax, ay, sx, sy),
            Self::Text(t) => t.scale_around(ax, ay, sx, sy),
            Self::Image(i) => i.scale_around(ax, ay, sx, sy),
            Self::Raw(_) => {}
        }
    }

    pub fn rotate_around(&mut self, cx: f64, cy: f64, angle_rad: f64) {
        match self {
            Self::Stroke(s) => s.rotate_around(cx, cy, angle_rad),
            Self::Text(t) => t.rotate_around(cx, cy, angle_rad),
            Self::Image(i) => i.rotate_around(cx, cy, angle_rad),
            Self::Raw(_) => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Rect {
    pub const ZERO: Self = Self {
        min_x: 0.0,
        min_y: 0.0,
        max_x: 0.0,
        max_y: 0.0,
    };

    pub fn from_points(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self {
            min_x: x0.min(x1),
            min_y: y0.min(y1),
            max_x: x0.max(x1),
            max_y: y0.max(y1),
        }
    }

    pub fn width(&self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(&self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
    }

    pub fn contains_point(&self, x: f64, y: f64) -> bool {
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }

    pub fn union(&self, other: &Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SolidStyle {
    Plain,
    Ruled,
    Lined,
    Graph,
    Dotted,
    IsoGraph,
    IsoDotted,
    Staves,
    Cornell,
    HexGrid,
    Millimeter,
}

impl SolidStyle {
    pub const ALL: [Self; 11] = [
        Self::Plain,
        Self::Ruled,
        Self::Lined,
        Self::Graph,
        Self::Dotted,
        Self::IsoGraph,
        Self::IsoDotted,
        Self::Staves,
        Self::Cornell,
        Self::HexGrid,
        Self::Millimeter,
    ];

    pub fn as_xopp(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Ruled | Self::Cornell => "ruled",
            Self::Lined => "lined",
            Self::Graph | Self::HexGrid | Self::Millimeter => "graph",
            Self::Dotted => "dotted",
            Self::IsoGraph => "isograph",
            Self::IsoDotted => "isodotted",
            Self::Staves => "staves",
        }
    }

    pub fn xopp_style_and_config(self, existing_config: &str) -> (&'static str, String) {
        let mut parts: Vec<&str> = existing_config
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty() && !p.starts_with("rustnote_tpl="))
            .collect();
        match self {
            Self::Cornell => parts.push("rustnote_tpl=cornell"),
            Self::HexGrid => parts.push("rustnote_tpl=hexgrid"),
            Self::Millimeter => parts.push("rustnote_tpl=millimeter"),
            _ => {}
        }
        (self.as_xopp(), parts.join(","))
    }

    pub fn parse_xopp_with_config(s: &str, config: &str) -> Self {
        let cfg = parse_bg_config(config);
        if let Some(tpl) = cfg.get("rustnote_tpl") {
            match tpl.as_str() {
                "cornell" => return Self::Cornell,
                "hexgrid" => return Self::HexGrid,
                "millimeter" => return Self::Millimeter,
                _ => {}
            }
        }
        match s {
            "ruled" => Self::Ruled,
            "lined" => Self::Lined,
            "graph" => Self::Graph,
            "dotted" => Self::Dotted,
            "isograph" => Self::IsoGraph,
            "isodotted" => Self::IsoDotted,
            "staves" => Self::Staves,
            _ => Self::Plain,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Plain => "Bianco (Plain)",
            Self::Ruled => "A righe",
            Self::Lined => "A righe con margine",
            Self::Graph => "A quadretti",
            Self::Dotted => "A puntini",
            Self::IsoGraph => "Isometrico a linee",
            Self::IsoDotted => "Isometrico a puntini",
            Self::Staves => "Pentagramma",
            Self::Cornell => "Cornell",
            Self::HexGrid => "Esagonale",
            Self::Millimeter => "Millimetrata",
        }
    }
}

/// Parse Xournal++ BackgroundConfig strings like `r1=14.17,m1=36,f1=0xff0000`
pub fn parse_bg_config(config: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in config.split(',') {
        let pair = pair.trim();
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

#[derive(Clone, Debug, PartialEq)]
pub enum Background {
    Solid {
        color: Color,
        style: SolidStyle,
        config: String,
    },
    Pdf {
        /// 1-based page number matching `.xopp` `pageno`
        page_no: usize,
        domain: Option<String>,
        filename: Option<String>,
    },
    Image {
        domain: String,
        filename: String,
    },
}

impl Default for Background {
    fn default() -> Self {
        Self::Solid {
            color: Color::WHITE,
            style: SolidStyle::Lined,
            config: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: Option<String>,
    pub visible: bool,
    pub elements: Vec<Element>,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            name: None,
            visible: true,
            elements: Vec::new(),
        }
    }
}

impl Layer {
    pub fn display_name(&self, idx: usize) -> String {
        match &self.name {
            Some(n) if !n.is_empty() => n.clone(),
            _ => format!("Layer {}", idx + 1),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Page {
    pub id: u64,
    pub width: f64,
    pub height: f64,
    pub background: Background,
    pub bg_name: Option<String>,
    pub layers: Vec<Layer>,
    pub active_layer: usize,
    /// Monotonic counter incremented on every visual mutation to invalidate cached textures
    pub revision: u64,
}

impl Page {
    pub fn new(id: u64, width: f64, height: f64, background: Background) -> Self {
        Self {
            id,
            width,
            height,
            background,
            bg_name: None,
            layers: vec![Layer::default()],
            active_layer: 0,
            revision: 1,
        }
    }

    pub fn mark_dirty(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn is_annotated(&self) -> bool {
        self.layers.iter().any(|l| !l.elements.is_empty())
    }

    pub fn ensure_layer(&mut self) {
        if self.layers.is_empty() {
            self.layers.push(Layer::default());
        }
        if self.active_layer >= self.layers.len() {
            self.active_layer = self.layers.len() - 1;
        }
    }

    pub fn is_empty_blank(&self) -> bool {
        self.layers.iter().all(|l| l.elements.is_empty())
    }
}

#[derive(Clone, Debug)]
pub struct Document {
    pub pages: Vec<Page>,
    pub filename: Option<PathBuf>,
    pub title: String,
    pub creator: String,
    pub file_version: u32,
    pub preview_b64: Option<String>,
    pub pdf_bg_path: Option<String>,
    pub pdf_bg_attached: bool,
    pub dirty: bool,
    pub next_page_id: u64,
}

impl Document {
    #[allow(dead_code)]
    pub fn new_blank(default_style: SolidStyle, default_color: Color) -> Self {
        Self::new_blank_oriented(default_style, default_color, false)
    }

    pub fn new_blank_oriented(
        default_style: SolidStyle,
        default_color: Color,
        landscape: bool,
    ) -> Self {
        let mut doc = Self {
            pages: Vec::new(),
            filename: None,
            title: "Xournal++ document - see https://xournalpp.github.io/".to_string(),
            creator: "Rustnote 0.5.0".to_string(),
            file_version: 4,
            preview_b64: None,
            pdf_bg_path: None,
            pdf_bg_attached: false,
            dirty: false,
            next_page_id: 1,
        };
        let (w, h) = if landscape {
            (A4_HEIGHT, A4_WIDTH)
        } else {
            (A4_WIDTH, A4_HEIGHT)
        };
        let id = doc.alloc_page_id();
        doc.pages.push(Page::new(
            id,
            w,
            h,
            Background::Solid {
                color: default_color,
                style: default_style,
                config: String::new(),
            },
        ));
        doc
    }

    pub fn alloc_page_id(&mut self) -> u64 {
        let id = self.next_page_id;
        self.next_page_id += 1;
        id
    }

    pub fn stats(&self) -> DocStats {
        let mut s = DocStats {
            pages: self.pages.len(),
            ..Default::default()
        };
        for p in &self.pages {
            s.layers += p.layers.len();
            for l in &p.layers {
                for e in &l.elements {
                    match e {
                        Element::Stroke(_) => s.strokes += 1,
                        Element::Text(_) => s.texts += 1,
                        Element::Image(_) => s.images += 1,
                        Element::Raw(_) => s.raw += 1,
                    }
                }
            }
        }
        s
    }
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct DocStats {
    pub pages: usize,
    pub layers: usize,
    pub strokes: usize,
    pub texts: usize,
    pub images: usize,
    pub raw: usize,
}

pub fn format_f64(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let s = format!("{:.6}", v);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Paper format presets (in typographic points)
pub const PAPER_FORMATS: [(&str, f64, f64); 5] = [
    ("A4 (Verticale)", 595.275591, 841.889764),
    ("A4 (Orizzontale)", 841.889764, 595.275591),
    ("A5 (Verticale)", 419.527559, 595.275591),
    ("US Letter", 612.0, 792.0),
    ("16:9 Presentazione", 960.0, 540.0),
];
