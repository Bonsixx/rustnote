use egui::{Color32, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeId {
    #[default]
    ClassicDark,
    NeoTokyoRed,
    NordDark,
    Dracula,
    CatppuccinMocha,
    TokyoNight,
    ClassicLight,
    CatppuccinLatte,
    SolarizedLight,
    PaperSepia,
}

impl ThemeId {
    pub const DARK: [ThemeId; 6] = [
        ThemeId::ClassicDark,
        ThemeId::NeoTokyoRed,
        ThemeId::NordDark,
        ThemeId::Dracula,
        ThemeId::CatppuccinMocha,
        ThemeId::TokyoNight,
    ];

    pub const LIGHT: [ThemeId; 4] = [
        ThemeId::ClassicLight,
        ThemeId::CatppuccinLatte,
        ThemeId::SolarizedLight,
        ThemeId::PaperSepia,
    ];

    #[allow(dead_code)]
    pub const ALL: [ThemeId; 10] = [
        ThemeId::ClassicDark,
        ThemeId::NeoTokyoRed,
        ThemeId::NordDark,
        ThemeId::Dracula,
        ThemeId::CatppuccinMocha,
        ThemeId::TokyoNight,
        ThemeId::ClassicLight,
        ThemeId::CatppuccinLatte,
        ThemeId::SolarizedLight,
        ThemeId::PaperSepia,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemeId::ClassicDark => "Classic Dark",
            ThemeId::NeoTokyoRed => "Neo-Tokyo Red",
            ThemeId::NordDark => "Nord",
            ThemeId::Dracula => "Dracula",
            ThemeId::CatppuccinMocha => "Catppuccin Mocha",
            ThemeId::TokyoNight => "Tokyo Night",
            ThemeId::ClassicLight => "Classic Light",
            ThemeId::CatppuccinLatte => "Catppuccin Latte",
            ThemeId::SolarizedLight => "Solarized Light",
            ThemeId::PaperSepia => "Paper Sepia",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(
            self,
            ThemeId::ClassicDark
                | ThemeId::NeoTokyoRed
                | ThemeId::NordDark
                | ThemeId::Dracula
                | ThemeId::CatppuccinMocha
                | ThemeId::TokyoNight
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub canvas_bg: Color32,
    pub panel_strong: Color32,
    pub panel_card: Color32,
    pub sidebar_bg: Color32,
    pub window_fill: Color32,
    pub tab_active: Color32,
    pub tab_inactive: Color32,
    pub widget_inactive: Color32,
    pub widget_hovered: Color32,
    pub accent: Color32,
    pub accent_dim: Color32,
    pub accent_stroke: Color32,
    pub neon_highlight: Color32,
    pub badge_color: Color32,
    pub text_primary: Color32,
    pub text_on_accent: Color32,
    pub border_soft: Color32,
    pub border_card: Color32,
    pub border_strong: Color32,
    pub page_border: Color32,
    pub selection_fill: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn palette(id: ThemeId) -> ThemePalette {
    match id {
        ThemeId::ClassicDark => ThemePalette {
            is_dark: true,
            canvas_bg: rgb(0x1f, 0x22, 0x28),
            panel_strong: rgb(0x23, 0x27, 0x2f),
            panel_card: rgb(0x2b, 0x30, 0x3a),
            sidebar_bg: rgb(0x25, 0x2a, 0x33),
            window_fill: rgb(0x23, 0x27, 0x2f),
            tab_active: rgb(0x33, 0x66, 0xb2),
            tab_inactive: rgb(0x1e, 0x22, 0x29),
            widget_inactive: rgb(0x35, 0x3b, 0x47),
            widget_hovered: rgb(0x41, 0x49, 0x57),
            accent: rgb(0x33, 0x66, 0xb2),
            accent_dim: rgb(0x29, 0x52, 0x8f),
            accent_stroke: rgb(0x5b, 0x9b, 0xf5),
            neon_highlight: rgb(0x40, 0xa0, 0xff),
            badge_color: rgb(0x63, 0xb3, 0xed),
            text_primary: rgb(0xe6, 0xe9, 0xf0),
            text_on_accent: rgb(0xff, 0xff, 0xff),
            border_soft: rgba(0xff, 0xff, 0xff, 0x18),
            border_card: rgba(0xff, 0xff, 0xff, 0x26),
            border_strong: rgba(0xff, 0xff, 0xff, 0x3c),
            page_border: rgb(0x6e, 0x76, 0x85),
            selection_fill: rgba(0x40, 0xa0, 0xff, 40),
        },
        ThemeId::NeoTokyoRed => ThemePalette {
            is_dark: true,
            canvas_bg: rgb(0x0a, 0x0b, 0x10),
            panel_strong: rgb(0x10, 0x0c, 0x13),
            panel_card: rgb(0x14, 0x0f, 0x17),
            sidebar_bg: rgb(0x24, 0x09, 0x12),
            window_fill: rgb(0x10, 0x0c, 0x13),
            tab_active: rgb(0xb8, 0x18, 0x34),
            tab_inactive: rgb(0x1a, 0x07, 0x0d),
            widget_inactive: rgb(0x1f, 0x11, 0x1c),
            widget_hovered: rgb(0x38, 0x10, 0x1d),
            accent: rgb(0xd6, 0x1f, 0x3c),
            accent_dim: rgb(0xb0, 0x17, 0x30),
            accent_stroke: rgb(0xff, 0x5c, 0x77),
            neon_highlight: rgb(0xff, 0x3b, 0x5c),
            badge_color: rgb(0x5c, 0xe1, 0xe6),
            text_primary: rgb(0xe8, 0xea, 0xf2),
            text_on_accent: rgb(0xff, 0xf5, 0xf7),
            border_soft: rgba(0xff, 0x2a, 0x4b, 0x38),
            border_card: rgba(0xff, 0x2a, 0x4b, 0x48),
            border_strong: rgba(0xff, 0x2a, 0x4b, 0x70),
            page_border: rgba(0xff, 0x2a, 0x4b, 0x55),
            selection_fill: rgba(0xd6, 0x1f, 0x3c, 42),
        },
        ThemeId::NordDark => ThemePalette {
            is_dark: true,
            canvas_bg: rgb(0x24, 0x29, 0x33),
            panel_strong: rgb(0x2e, 0x34, 0x40),
            panel_card: rgb(0x3b, 0x42, 0x52),
            sidebar_bg: rgb(0x2b, 0x30, 0x3b),
            window_fill: rgb(0x2e, 0x34, 0x40),
            tab_active: rgb(0x5e, 0x81, 0xac),
            tab_inactive: rgb(0x27, 0x2c, 0x36),
            widget_inactive: rgb(0x43, 0x4c, 0x5e),
            widget_hovered: rgb(0x4c, 0x56, 0x6a),
            accent: rgb(0x5e, 0x81, 0xac),
            accent_dim: rgb(0x4f, 0x6d, 0x94),
            accent_stroke: rgb(0x88, 0xc0, 0xd0),
            neon_highlight: rgb(0x88, 0xc0, 0xd0),
            badge_color: rgb(0x8f, 0xbc, 0xbb),
            text_primary: rgb(0xec, 0xef, 0xf4),
            text_on_accent: rgb(0xff, 0xff, 0xff),
            border_soft: rgba(0xd8, 0xde, 0xe9, 0x1e),
            border_card: rgba(0xd8, 0xde, 0xe9, 0x2a),
            border_strong: rgba(0x88, 0xc0, 0xd0, 0x55),
            page_border: rgba(0x88, 0xc0, 0xd0, 0x45),
            selection_fill: rgba(0x88, 0xc0, 0xd0, 42),
        },
        ThemeId::Dracula => ThemePalette {
            is_dark: true,
            canvas_bg: rgb(0x1e, 0x1f, 0x29),
            panel_strong: rgb(0x21, 0x22, 0x2c),
            panel_card: rgb(0x28, 0x2a, 0x36),
            sidebar_bg: rgb(0x23, 0x25, 0x30),
            window_fill: rgb(0x28, 0x2a, 0x36),
            tab_active: rgb(0x8c, 0x5e, 0xc9),
            tab_inactive: rgb(0x1b, 0x1c, 0x24),
            widget_inactive: rgb(0x34, 0x37, 0x46),
            widget_hovered: rgb(0x44, 0x47, 0x5a),
            accent: rgb(0x9a, 0x67, 0xdf),
            accent_dim: rgb(0x7c, 0x52, 0xb8),
            accent_stroke: rgb(0xbd, 0x93, 0xf9),
            neon_highlight: rgb(0xff, 0x79, 0xc6),
            badge_color: rgb(0x8b, 0xe9, 0xfd),
            text_primary: rgb(0xf8, 0xf8, 0xf2),
            text_on_accent: rgb(0xff, 0xff, 0xff),
            border_soft: rgba(0xbd, 0x93, 0xf9, 0x26),
            border_card: rgba(0xbd, 0x93, 0xf9, 0x38),
            border_strong: rgba(0xff, 0x79, 0xc6, 0x55),
            page_border: rgba(0xbd, 0x93, 0xf9, 0x42),
            selection_fill: rgba(0xff, 0x79, 0xc6, 40),
        },
        ThemeId::CatppuccinMocha => ThemePalette {
            is_dark: true,
            canvas_bg: rgb(0x11, 0x11, 0x1b),
            panel_strong: rgb(0x18, 0x18, 0x25),
            panel_card: rgb(0x1e, 0x1e, 0x2e),
            sidebar_bg: rgb(0x18, 0x18, 0x25),
            window_fill: rgb(0x1e, 0x1e, 0x2e),
            tab_active: rgb(0x78, 0x60, 0xb8),
            tab_inactive: rgb(0x14, 0x14, 0x20),
            widget_inactive: rgb(0x31, 0x32, 0x44),
            widget_hovered: rgb(0x45, 0x47, 0x5a),
            accent: rgb(0x89, 0xb4, 0xfa),
            accent_dim: rgb(0x69, 0x92, 0xd4),
            accent_stroke: rgb(0xcb, 0xa6, 0xf7),
            neon_highlight: rgb(0xcb, 0xa6, 0xf7),
            badge_color: rgb(0x94, 0xe2, 0xd5),
            text_primary: rgb(0xcd, 0xd6, 0xf4),
            text_on_accent: rgb(0x11, 0x11, 0x1b),
            border_soft: rgba(0xcb, 0xa6, 0xf7, 0x22),
            border_card: rgba(0xcb, 0xa6, 0xf7, 0x32),
            border_strong: rgba(0x89, 0xb4, 0xfa, 0x55),
            page_border: rgba(0x89, 0xb4, 0xfa, 0x45),
            selection_fill: rgba(0x89, 0xb4, 0xfa, 42),
        },
        ThemeId::TokyoNight => ThemePalette {
            is_dark: true,
            canvas_bg: rgb(0x16, 0x16, 0x1e),
            panel_strong: rgb(0x1a, 0x1b, 0x26),
            panel_card: rgb(0x20, 0x23, 0x30),
            sidebar_bg: rgb(0x16, 0x16, 0x1e),
            window_fill: rgb(0x1a, 0x1b, 0x26),
            tab_active: rgb(0x3d, 0x59, 0xa1),
            tab_inactive: rgb(0x13, 0x14, 0x1c),
            widget_inactive: rgb(0x29, 0x2e, 0x42),
            widget_hovered: rgb(0x33, 0x39, 0x52),
            accent: rgb(0x7a, 0xa2, 0xf7),
            accent_dim: rgb(0x3d, 0x59, 0xa1),
            accent_stroke: rgb(0x7d, 0xcf, 0xff),
            neon_highlight: rgb(0xbb, 0x9a, 0xf7),
            badge_color: rgb(0x7d, 0xcf, 0xff),
            text_primary: rgb(0xc0, 0xca, 0xf5),
            text_on_accent: rgb(0x11, 0x12, 0x1a),
            border_soft: rgba(0x7a, 0xa2, 0xf7, 0x24),
            border_card: rgba(0x7a, 0xa2, 0xf7, 0x34),
            border_strong: rgba(0x7d, 0xcf, 0xff, 0x58),
            page_border: rgba(0x7a, 0xa2, 0xf7, 0x48),
            selection_fill: rgba(0x7a, 0xa2, 0xf7, 42),
        },
        ThemeId::ClassicLight => ThemePalette {
            is_dark: false,
            canvas_bg: rgb(0xdc, 0xda, 0xd5),
            panel_strong: rgb(0xf0, 0xf1, 0xf3),
            panel_card: rgb(0xf6, 0xf7, 0xf9),
            sidebar_bg: rgb(0xea, 0xed, 0xf1),
            window_fill: rgb(0xf8, 0xf9, 0xfa),
            tab_active: rgb(0x25, 0x63, 0xeb),
            tab_inactive: rgb(0xde, 0xe2, 0xe8),
            widget_inactive: rgb(0xe2, 0xe5, 0xea),
            widget_hovered: rgb(0xd2, 0xd7, 0xe0),
            accent: rgb(0x25, 0x63, 0xeb),
            accent_dim: rgb(0x1d, 0x4e, 0xd8),
            accent_stroke: rgb(0x3b, 0x82, 0xf6),
            neon_highlight: rgb(0x25, 0x63, 0xeb),
            badge_color: rgb(0x1d, 0x4e, 0xd8),
            text_primary: rgb(0x1e, 0x29, 0x3b),
            text_on_accent: rgb(0xff, 0xff, 0xff),
            border_soft: rgba(0x0f, 0x17, 0x2a, 0x1a),
            border_card: rgba(0x0f, 0x17, 0x2a, 0x24),
            border_strong: rgba(0x0f, 0x17, 0x2a, 0x38),
            page_border: rgb(0x88, 0x90, 0x9b),
            selection_fill: rgba(0x25, 0x63, 0xeb, 36),
        },
        ThemeId::CatppuccinLatte => ThemePalette {
            is_dark: false,
            canvas_bg: rgb(0xdc, 0xe0, 0xe8),
            panel_strong: rgb(0xe6, 0xe9, 0xef),
            panel_card: rgb(0xef, 0xf1, 0xf5),
            sidebar_bg: rgb(0xe6, 0xe9, 0xef),
            window_fill: rgb(0xef, 0xf1, 0xf5),
            tab_active: rgb(0x88, 0x39, 0xef),
            tab_inactive: rgb(0xd4, 0xd8, 0xe1),
            widget_inactive: rgb(0xcc, 0xd0, 0xda),
            widget_hovered: rgb(0xbc, 0xc0, 0xcc),
            accent: rgb(0x88, 0x39, 0xef),
            accent_dim: rgb(0x70, 0x2b, 0xc7),
            accent_stroke: rgb(0x1e, 0x66, 0xf5),
            neon_highlight: rgb(0x88, 0x39, 0xef),
            badge_color: rgb(0x1e, 0x66, 0xf5),
            text_primary: rgb(0x4c, 0x4f, 0x69),
            text_on_accent: rgb(0xff, 0xff, 0xff),
            border_soft: rgba(0x4c, 0x4f, 0x69, 0x1f),
            border_card: rgba(0x4c, 0x4f, 0x69, 0x2e),
            border_strong: rgba(0x88, 0x39, 0xef, 0x55),
            page_border: rgba(0x4c, 0x4f, 0x69, 0x45),
            selection_fill: rgba(0x88, 0x39, 0xef, 36),
        },
        ThemeId::SolarizedLight => ThemePalette {
            is_dark: false,
            canvas_bg: rgb(0xe4, 0xdd, 0xc8),
            panel_strong: rgb(0xee, 0xe8, 0xd5),
            panel_card: rgb(0xfd, 0xf6, 0xe3),
            sidebar_bg: rgb(0xee, 0xe8, 0xd5),
            window_fill: rgb(0xfd, 0xf6, 0xe3),
            tab_active: rgb(0x26, 0x8b, 0xd2),
            tab_inactive: rgb(0xe2, 0xdb, 0xc5),
            widget_inactive: rgb(0xe6, 0xdf, 0xca),
            widget_hovered: rgb(0xd7, 0xce, 0xb6),
            accent: rgb(0x26, 0x8b, 0xd2),
            accent_dim: rgb(0x1e, 0x72, 0xad),
            accent_stroke: rgb(0x2a, 0xa1, 0x98),
            neon_highlight: rgb(0x26, 0x8b, 0xd2),
            badge_color: rgb(0x2a, 0xa1, 0x98),
            text_primary: rgb(0x3a, 0x4a, 0x50),
            text_on_accent: rgb(0xff, 0xff, 0xff),
            border_soft: rgba(0x65, 0x7b, 0x83, 0x28),
            border_card: rgba(0x65, 0x7b, 0x83, 0x38),
            border_strong: rgba(0x26, 0x8b, 0xd2, 0x60),
            page_border: rgba(0x65, 0x7b, 0x83, 0x50),
            selection_fill: rgba(0x26, 0x8b, 0xd2, 36),
        },
        ThemeId::PaperSepia => ThemePalette {
            is_dark: false,
            canvas_bg: rgb(0xd8, 0xcc, 0xb8),
            panel_strong: rgb(0xea, 0xe0, 0xce),
            panel_card: rgb(0xf4, 0xec, 0xdd),
            sidebar_bg: rgb(0xe6, 0xda, 0xc6),
            window_fill: rgb(0xf4, 0xec, 0xdd),
            tab_active: rgb(0x9a, 0x4e, 0x28),
            tab_inactive: rgb(0xdd, 0xd0, 0xba),
            widget_inactive: rgb(0xe2, 0xd6, 0xc0),
            widget_hovered: rgb(0xd5, 0xc6, 0xac),
            accent: rgb(0x9a, 0x4e, 0x28),
            accent_dim: rgb(0x7c, 0x3d, 0x1e),
            accent_stroke: rgb(0xc2, 0x6d, 0x3f),
            neon_highlight: rgb(0x9a, 0x4e, 0x28),
            badge_color: rgb(0x9a, 0x4e, 0x28),
            text_primary: rgb(0x3b, 0x2f, 0x26),
            text_on_accent: rgb(0xff, 0xfa, 0xf3),
            border_soft: rgba(0x5c, 0x47, 0x38, 0x24),
            border_card: rgba(0x5c, 0x47, 0x38, 0x34),
            border_strong: rgba(0x9a, 0x4e, 0x28, 0x60),
            page_border: rgba(0x5c, 0x47, 0x38, 0x50),
            selection_fill: rgba(0x9a, 0x4e, 0x28, 36),
        },
    }
}

pub fn preview_swatches(id: ThemeId) -> [Color32; 3] {
    let p = palette(id);
    [p.canvas_bg, p.sidebar_bg, p.accent]
}

pub fn apply_theme(ctx: &egui::Context, id: ThemeId) {
    let p = palette(id);
    let mut v = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    v.panel_fill = p.panel_card;
    v.window_fill = p.window_fill;
    v.extreme_bg_color = p.canvas_bg;
    v.faint_bg_color = p.tab_inactive;
    v.window_stroke = Stroke::new(1.0, p.border_strong);
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.accent_stroke);
    v.hyperlink_color = p.accent_stroke;
    v.override_text_color = Some(p.text_primary);

    v.widgets.noninteractive.bg_fill = p.panel_card;
    v.widgets.noninteractive.weak_bg_fill = p.panel_strong;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border_soft);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);

    v.widgets.inactive.bg_fill = p.widget_inactive;
    v.widgets.inactive.weak_bg_fill = p.tab_inactive;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border_card);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);

    v.widgets.hovered.bg_fill = p.widget_hovered;
    v.widgets.hovered.weak_bg_fill = p.widget_hovered;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.neon_highlight);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, p.text_primary);

    v.widgets.active.bg_fill = p.accent;
    v.widgets.active.weak_bg_fill = p.accent_dim;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent_stroke);
    v.widgets.active.fg_stroke = Stroke::new(1.5, p.text_on_accent);

    v.widgets.open.bg_fill = p.sidebar_bg;
    v.widgets.open.weak_bg_fill = p.panel_strong;
    v.widgets.open.bg_stroke = Stroke::new(1.0, p.accent_stroke);
    v.widgets.open.fg_stroke = Stroke::new(1.0, p.text_primary);

    ctx.set_visuals(v);
}
