use crate::i18n::Lang;
use crate::ui::theme::{AccentColor, ThemeMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    List,
    Grid,
    Treemap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Density {
    Comfortable,
    Compact,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub dark_mode: bool,
    pub accent: AccentColor,
    pub compact_density: bool,
    pub lang_override: Option<String>,
    pub show_hidden: bool,
    pub show_preview: bool,
    pub view_mode: ViewMode,
    pub custom_pins: Vec<PathBuf>,
    pub file_tags: BTreeMap<PathBuf, String>,
    pub saved_tabs: Vec<PathBuf>,
    pub saved_active_tab: usize,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            accent: AccentColor::Blue,
            compact_density: false,
            lang_override: None,
            show_hidden: false,
            show_preview: true,
            view_mode: ViewMode::List,
            custom_pins: Vec::new(),
            file_tags: BTreeMap::new(),
            saved_tabs: Vec::new(),
            saved_active_tab: 0,
        }
    }
}

impl AppConfig {
    fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("endfex").join("config.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn resolved_theme(&self) -> ThemeMode {
        if self.dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        }
    }

    pub fn resolved_lang(&self) -> Lang {
        match self.lang_override.as_deref() {
            Some("id") => Lang::Id,
            Some("en") => Lang::En,
            _ => Lang::detect_system(),
        }
    }

    pub fn resolved_density(&self) -> Density {
        if self.compact_density {
            Density::Compact
        } else {
            Density::Comfortable
        }
    }
}
