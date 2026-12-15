use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    Dark,
    Light,
    Nord,
    Dracula,
    Catppuccin,
}

impl ThemePreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Nord => "Nord",
            Self::Dracula => "Dracula",
            Self::Catppuccin => "Catppuccin",
        }
    }

    pub fn mode(self) -> ThemeMode {
        match self {
            Self::Light => ThemeMode::Light,
            _ => ThemeMode::Dark,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccentColor {
    Blue,
    Teal,
    Lavender,
    Peach,
    Pink,
}

impl AccentColor {
    pub fn next(self) -> Self {
        match self {
            Self::Blue => Self::Teal,
            Self::Teal => Self::Lavender,
            Self::Lavender => Self::Peach,
            Self::Peach => Self::Pink,
            Self::Pink => Self::Blue,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Blue => "Biru",
            Self::Teal => "Teal",
            Self::Lavender => "Lavender",
            Self::Peach => "Peach",
            Self::Pink => "Pink",
        }
    }

    pub fn colors(self, mode: ThemeMode) -> (Color32, Color32) {
        match (self, mode) {
            (Self::Blue, ThemeMode::Light) => (
                Color32::from_rgb(0x16, 0x4e, 0xd8),
                Color32::from_rgb(0x4b, 0x76, 0xd1),
            ),
            (Self::Blue, ThemeMode::Dark) => (
                Color32::from_rgb(0x3b, 0x82, 0xf6),
                Color32::from_rgb(0x78, 0xa2, 0xf7),
            ),
            (Self::Teal, _) => (
                Color32::from_rgb(0x2f, 0x9e, 0x94),
                Color32::from_rgb(0x6c, 0xd0, 0xc6),
            ),
            (Self::Lavender, _) => (
                Color32::from_rgb(0x88, 0x6c, 0xc2),
                Color32::from_rgb(0xcd, 0xbc, 0xf0),
            ),
            (Self::Peach, _) => (
                Color32::from_rgb(0xc3, 0x7e, 0x56),
                Color32::from_rgb(0xff, 0xc9, 0x9e),
            ),
            (Self::Pink, _) => (
                Color32::from_rgb(0xc5, 0x64, 0x82),
                Color32::from_rgb(0xf5, 0xb8, 0xc8),
            ),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PastelTone {
    pub fill: Color32,
    pub stroke: Color32,
}

/// Exact pastel icon palette specified by the user's design mockup.
pub mod pastel {
    use super::PastelTone;
    use eframe::egui::Color32;

    pub const PEACH: PastelTone = PastelTone {
        fill: Color32::from_rgb(0xff, 0xe7, 0xd0),
        stroke: Color32::from_rgb(0xc3, 0x9e, 0x96),
    };
    pub const SKY_BLUE: PastelTone = PastelTone {
        fill: Color32::from_rgb(0xa6, 0xec, 0xff),
        stroke: Color32::from_rgb(0x4f, 0xa6, 0xc2),
    };
    pub const TEAL: PastelTone = PastelTone {
        fill: Color32::from_rgb(0x6c, 0xd0, 0xc6),
        stroke: Color32::from_rgb(0x3f, 0x9c, 0x93),
    };
    pub const SLATE_BLUE: PastelTone = PastelTone {
        fill: Color32::from_rgb(0x8a, 0xa7, 0xb4),
        stroke: Color32::from_rgb(0x57, 0x89, 0x9f),
    };
    pub const ROSE_BROWN: PastelTone = PastelTone {
        fill: Color32::from_rgb(0xc3, 0x9e, 0x96),
        stroke: Color32::from_rgb(0x99, 0x71, 0x6a),
    };
    pub const PINK: PastelTone = PastelTone {
        fill: Color32::from_rgb(0xf5, 0xb8, 0xc8),
        stroke: Color32::from_rgb(0xc5, 0x7f, 0x94),
    };
    pub const LAVENDER: PastelTone = PastelTone {
        fill: Color32::from_rgb(0xcd, 0xbc, 0xf0),
        stroke: Color32::from_rgb(0x93, 0x7c, 0xc4),
    };
}

/// Centralized design tokens so colors, spacing, and typography stay consistent and easy to tweak.
#[derive(Debug, Clone)]
pub struct AppTheme {
    pub mode: ThemeMode,
    pub bg_app: Color32,
    pub bg_tab_strip: Color32,
    pub bg_sidebar: Color32,
    pub bg_surface: Color32,
    pub bg_preview_card: Color32,
    pub bg_hover: Color32,
    pub bg_selected: Color32,
    pub selected_stroke: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub folder_outline: Color32,
    pub danger: Color32,
}

impl AppTheme {
    pub fn from_config(
        preset: ThemePreset,
        accent_choice: AccentColor,
        custom_accent: Option<[u8; 3]>,
    ) -> Self {
        let mut t = Self::from_preset(preset, accent_choice);
        if let Some([r, g, b]) = custom_accent {
            let c = Color32::from_rgb(r, g, b);
            t.accent = c;
            t.folder_outline = c;
            if t.mode == ThemeMode::Dark {
                t.selected_stroke = c;
            }
        }
        t
    }

    pub fn from_preset(preset: ThemePreset, accent_choice: AccentColor) -> Self {
        let mode = preset.mode();
        let (accent, folder_outline) = accent_choice.colors(mode);
        match preset {
            ThemePreset::Light => Self {
                mode,
                bg_app: Color32::from_rgb(0xff, 0xff, 0xff),
                bg_tab_strip: Color32::from_rgb(0xf0, 0xf2, 0xf6),
                bg_sidebar: Color32::from_rgb(0xf8, 0xf9, 0xfb),
                bg_surface: Color32::from_rgb(0xf2, 0xf4, 0xf7),
                bg_preview_card: Color32::from_rgb(0xf1, 0xf3, 0xf6),
                bg_hover: Color32::from_rgb(0xee, 0xf2, 0xf7),
                bg_selected: Color32::from_rgb(0xde, 0xe8, 0xfc),
                selected_stroke: Color32::TRANSPARENT,
                border: Color32::from_rgb(0xe6, 0xe9, 0xf0),
                text_primary: Color32::from_rgb(0x1f, 0x24, 0x30),
                text_secondary: Color32::from_rgb(0x63, 0x6c, 0x7e),
                text_muted: Color32::from_rgb(0x8e, 0x97, 0xa8),
                accent,
                folder_outline,
                danger: Color32::from_rgb(0xdc, 0x26, 0x26),
            },
            ThemePreset::Dark => Self {
                mode,
                bg_app: Color32::from_rgb(0x1e, 0x1e, 0x1e),
                bg_tab_strip: Color32::from_rgb(0x14, 0x14, 0x14),
                bg_sidebar: Color32::from_rgb(0x19, 0x19, 0x19),
                bg_surface: Color32::from_rgb(0x28, 0x28, 0x28),
                bg_preview_card: Color32::from_rgb(0x25, 0x25, 0x26),
                bg_hover: Color32::from_rgb(0x2e, 0x2e, 0x30),
                bg_selected: Color32::from_rgb(0x3a, 0x3b, 0x3e),
                selected_stroke: Color32::from_rgb(0x4e, 0x50, 0x56),
                border: Color32::from_rgb(0x2d, 0x2d, 0x30),
                text_primary: Color32::from_rgb(0xf2, 0xf4, 0xf8),
                text_secondary: Color32::from_rgb(0xa8, 0xb0, 0xbd),
                text_muted: Color32::from_rgb(0x7c, 0x83, 0x90),
                accent,
                folder_outline,
                danger: Color32::from_rgb(0xf8, 0x71, 0x71),
            },
            ThemePreset::Nord => Self {
                mode,
                bg_app: Color32::from_rgb(0x2e, 0x34, 0x40),
                bg_tab_strip: Color32::from_rgb(0x24, 0x29, 0x33),
                bg_sidebar: Color32::from_rgb(0x29, 0x2f, 0x3a),
                bg_surface: Color32::from_rgb(0x3b, 0x42, 0x52),
                bg_preview_card: Color32::from_rgb(0x35, 0x3b, 0x49),
                bg_hover: Color32::from_rgb(0x43, 0x4c, 0x5e),
                bg_selected: Color32::from_rgb(0x4c, 0x56, 0x6a),
                selected_stroke: Color32::from_rgb(0x88, 0xc0, 0xd0),
                border: Color32::from_rgb(0x3b, 0x42, 0x52),
                text_primary: Color32::from_rgb(0xec, 0xef, 0xf4),
                text_secondary: Color32::from_rgb(0xd8, 0xde, 0xe9),
                text_muted: Color32::from_rgb(0x94, 0xa0, 0xb8),
                accent: Color32::from_rgb(0x88, 0xc0, 0xd0),
                folder_outline,
                danger: Color32::from_rgb(0xbf, 0x61, 0x6a),
            },
            ThemePreset::Dracula => Self {
                mode,
                bg_app: Color32::from_rgb(0x28, 0x2a, 0x36),
                bg_tab_strip: Color32::from_rgb(0x1e, 0x1f, 0x29),
                bg_sidebar: Color32::from_rgb(0x21, 0x22, 0x2c),
                bg_surface: Color32::from_rgb(0x34, 0x37, 0x46),
                bg_preview_card: Color32::from_rgb(0x30, 0x32, 0x40),
                bg_hover: Color32::from_rgb(0x3c, 0x3f, 0x51),
                bg_selected: Color32::from_rgb(0x44, 0x47, 0x5a),
                selected_stroke: Color32::from_rgb(0xbd, 0x93, 0xf9),
                border: Color32::from_rgb(0x38, 0x3a, 0x4a),
                text_primary: Color32::from_rgb(0xf8, 0xf8, 0xf2),
                text_secondary: Color32::from_rgb(0xc6, 0xcb, 0xde),
                text_muted: Color32::from_rgb(0x7c, 0x86, 0xa8),
                accent: Color32::from_rgb(0xbd, 0x93, 0xf9),
                folder_outline,
                danger: Color32::from_rgb(0xff, 0x55, 0x55),
            },
            ThemePreset::Catppuccin => Self {
                mode,
                bg_app: Color32::from_rgb(0x1e, 0x1e, 0x2e),
                bg_tab_strip: Color32::from_rgb(0x11, 0x11, 0x1b),
                bg_sidebar: Color32::from_rgb(0x18, 0x18, 0x25),
                bg_surface: Color32::from_rgb(0x31, 0x32, 0x44),
                bg_preview_card: Color32::from_rgb(0x28, 0x28, 0x3b),
                bg_hover: Color32::from_rgb(0x38, 0x3a, 0x50),
                bg_selected: Color32::from_rgb(0x45, 0x47, 0x5a),
                selected_stroke: Color32::from_rgb(0x89, 0xb4, 0xfa),
                border: Color32::from_rgb(0x31, 0x32, 0x44),
                text_primary: Color32::from_rgb(0xcd, 0xd6, 0xf4),
                text_secondary: Color32::from_rgb(0xa6, 0xad, 0xc8),
                text_muted: Color32::from_rgb(0x7f, 0x84, 0x9c),
                accent: Color32::from_rgb(0x89, 0xb4, 0xfa),
                folder_outline,
                danger: Color32::from_rgb(0xf3, 0x8b, 0xa8),
            },
        }
    }

    /// Applies palette and crisp spacing onto `egui::Context`.
    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = match self.mode {
            ThemeMode::Light => egui::Visuals::light(),
            ThemeMode::Dark => egui::Visuals::dark(),
        };
        visuals.panel_fill = self.bg_app;
        visuals.window_fill = self.bg_app;
        visuals.extreme_bg_color = self.bg_surface;
        visuals.faint_bg_color = self.bg_sidebar;
        visuals.override_text_color = Some(self.text_primary);
        visuals.selection.bg_fill = self.bg_selected;
        visuals.selection.stroke = Stroke::new(1.0, self.accent);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.inactive.bg_fill = self.bg_surface;
        visuals.widgets.inactive.weak_bg_fill = self.bg_surface;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
        visuals.widgets.hovered.bg_fill = self.bg_hover;
        visuals.widgets.hovered.weak_bg_fill = self.bg_hover;
        visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
        visuals.widgets.active.bg_fill = self.bg_selected;
        visuals.widgets.active.corner_radius = CornerRadius::same(8);
        visuals.window_corner_radius = CornerRadius::same(10);
        visuals.window_stroke = Stroke::new(1.0, self.border);
        visuals.window_shadow = egui::Shadow::NONE;
        visuals.popup_shadow = egui::Shadow::NONE;
        visuals.menu_corner_radius = CornerRadius::same(8);

        ctx.set_visuals(visuals);
        ctx.all_styles_mut(|style| {
            style.spacing.item_spacing = egui::vec2(8.0, 4.0);
            style.spacing.button_padding = egui::vec2(10.0, 6.0);
            style.spacing.window_margin = Margin::same(12);
        });
    }
}
