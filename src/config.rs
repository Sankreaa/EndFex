use crate::fs_ops::SortState;
use crate::i18n::Lang;
use crate::ui::theme::{AccentColor, ThemePreset};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    List,
    Grid,
    Tree,
    Miller,
    Treemap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictMode {
    AlwaysAsk,
    KeepBoth,
    Overwrite,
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
    pub theme_preset: ThemePreset,
    pub accent: AccentColor,
    pub custom_accent: Option<[u8; 3]>,
    pub compact_density: bool,
    pub lang_override: Option<String>,
    pub show_hidden: bool,
    pub show_preview: bool,
    pub auto_sort_downloads: bool,
    pub downloads_group_by_date: bool,
    pub close_to_tray: bool,
    pub conflict_mode: ConflictMode,
    pub download_custom_rules: BTreeMap<String, String>,
    pub view_mode: ViewMode,
    pub custom_pins: Vec<PathBuf>,
    pub pin_groups: BTreeMap<PathBuf, String>,
    pub collapsed_pin_groups: BTreeSet<String>,
    pub file_tags: BTreeMap<PathBuf, String>,
    pub saved_tabs: Vec<PathBuf>,
    pub saved_active_tab: usize,
    pub saved_split_path: Option<PathBuf>,
    pub workspaces: BTreeMap<String, Vec<PathBuf>>,
    pub folder_view_modes: BTreeMap<PathBuf, ViewMode>,
    pub folder_sorts: BTreeMap<PathBuf, SortState>,
    pub folder_colors: BTreeMap<PathBuf, String>,
    pub saved_searches: Vec<(String, String)>,
    pub vim_mode: bool,
    pub single_click_open: bool,
    pub confirm_delete: bool,
    pub list_col_widths: [f32; 3],
    pub window_width: f32,
    pub window_height: f32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            dark_mode: true,
            theme_preset: ThemePreset::Dark,
            accent: AccentColor::Blue,
            custom_accent: None,
            compact_density: false,
            lang_override: None,
            show_hidden: false,
            show_preview: true,
            auto_sort_downloads: true,
            downloads_group_by_date: true,
            close_to_tray: false,
            conflict_mode: ConflictMode::AlwaysAsk,
            download_custom_rules: BTreeMap::new(),
            view_mode: ViewMode::List,
            custom_pins: Vec::new(),
            pin_groups: BTreeMap::new(),
            collapsed_pin_groups: BTreeSet::new(),
            file_tags: BTreeMap::new(),
            saved_tabs: Vec::new(),
            saved_active_tab: 0,
            saved_split_path: None,
            workspaces: BTreeMap::new(),
            folder_view_modes: BTreeMap::new(),
            folder_sorts: BTreeMap::new(),
            folder_colors: BTreeMap::new(),
            saved_searches: Vec::new(),
            vim_mode: false,
            single_click_open: false,
            confirm_delete: false,
            list_col_widths: [138.0, 95.0, 100.0],
            window_width: 1160.0,
            window_height: 720.0,
        }
    }
}

impl AppConfig {
    pub fn is_portable() -> bool {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|d| d.join("portable").exists()))
            .unwrap_or(false)
    }

    fn config_path() -> Option<PathBuf> {
        if Self::is_portable()
            && let Ok(exe) = std::env::current_exe()
            && let Some(exe_dir) = exe.parent()
        {
            return Some(exe_dir.join("config.json"));
        }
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

    pub fn resolved_theme_preset(&self) -> ThemePreset {
        if !self.dark_mode {
            ThemePreset::Light
        } else if self.theme_preset == ThemePreset::Light {
            ThemePreset::Dark
        } else {
            self.theme_preset
        }
    }

    pub fn resolved_lang(&self) -> Lang {
        match self.lang_override.as_deref() {
            Some("id") => Lang::Id,
            Some("ja" | "jp") => Lang::Ja,
            Some("ko" | "kr") => Lang::Ko,
            Some("zh" | "cn") => Lang::Zh,
            Some("es") => Lang::Es,
            Some("fr") => Lang::Fr,
            Some("de") => Lang::De,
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
