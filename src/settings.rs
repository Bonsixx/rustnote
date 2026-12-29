use crate::i18n::Language;
use crate::model::{Color, SolidStyle};
use crate::theme::ThemeId;
use crate::tools::ToolState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PageLayoutMode {
    #[default]
    SingleVertical,
    TwoPageSpread,
    HorizontalRow,
}

impl PageLayoutMode {
    pub const ALL: [PageLayoutMode; 3] = [
        PageLayoutMode::SingleVertical,
        PageLayoutMode::TwoPageSpread,
        PageLayoutMode::HorizontalRow,
    ];
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub language: Language,
    pub theme: ThemeId,
    pub dark_theme: bool,
    pub onboarding_completed: bool,
    pub default_landscape: bool,
    pub page_layout: PageLayoutMode,
    pub stroke_smoothing: f32,
    pub shape_recognizer: bool,
    pub night_pdf_mode: bool,
    pub show_menubar: bool,
    pub show_toolbar: bool,
    pub show_sidebar: bool,
    pub sidebar_width: f32,
    pub zoom_step_pct: f32,
    pub zoom_step_scroll_pct: f32,
    pub pressure_sensitivity: bool,
    pub min_pressure: f32,
    pub pressure_multiplier: f32,
    pub default_page_style: SolidStyle,
    pub default_page_color: Color,
    pub empty_last_page_append: bool,
    pub autosave_enabled: bool,
    pub autosave_interval_mins: u32,
    pub recent_files: Vec<String>,
    pub tools: ToolState,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: Language::En,
            theme: ThemeId::ClassicDark,
            dark_theme: true,
            onboarding_completed: false,
            default_landscape: false,
            page_layout: PageLayoutMode::SingleVertical,
            stroke_smoothing: 0.30,
            shape_recognizer: false,
            night_pdf_mode: false,
            show_menubar: true,
            show_toolbar: true,
            show_sidebar: true,
            sidebar_width: 170.0,
            zoom_step_pct: 10.0,
            zoom_step_scroll_pct: 2.0,
            pressure_sensitivity: true,
            min_pressure: 0.05,
            pressure_multiplier: 1.0,
            default_page_style: SolidStyle::Lined,
            default_page_color: Color::WHITE,
            empty_last_page_append: true,
            autosave_enabled: true,
            autosave_interval_mins: 3,
            recent_files: Vec::new(),
            tools: ToolState::default(),
        }
    }
}

impl AppSettings {
    /// Portable data directory: `rustnote_data\` next to the executable.
    pub fn data_dir() -> PathBuf {
        let base = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("rustnote_data")
    }

    pub fn autosave_dir() -> PathBuf {
        Self::data_dir().join("autosave")
    }

    pub fn settings_path() -> PathBuf {
        Self::data_dir().join("settings.json")
    }

    pub fn load() -> Self {
        let p = Self::settings_path();
        if let Ok(data) = fs::read_to_string(&p) {
            if let Ok(mut s) = serde_json::from_str::<Self>(&data) {
                s.dark_theme = s.theme.is_dark();
                return s;
            }
        }
        Self::default()
    }

    pub fn save(&mut self) {
        self.dark_theme = self.theme.is_dark();
        let p = Self::settings_path();
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(&p, json);
        }
    }

    pub fn push_recent(&mut self, path: &str) {
        self.recent_files.retain(|x| x != path);
        self.recent_files.insert(0, path.to_string());
        self.recent_files.truncate(10);
    }
}
