use crate::config::{AppConfig, ConflictMode, ViewMode};
use crate::i18n::Lang;
use crate::ui::icons::{NavIcon, draw_nav_icon};
use crate::ui::theme::{AccentColor, AppTheme, ThemeMode, ThemePreset};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Frame, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2,
    pos2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Appearance,
    Behavior,
    Downloads,
    System,
}

impl SettingsTab {
    pub fn title(self, lang: Lang) -> &'static str {
        match self {
            Self::General => lang.tab_general(),
            Self::Appearance => lang.tab_appearance(),
            Self::Behavior => lang.tab_behavior(),
            Self::Downloads => lang.tab_downloads(),
            Self::System => lang.tab_system(),
        }
    }

    pub fn subtitle(self, lang: Lang) -> &'static str {
        let idx = match self {
            Self::General => 0,
            Self::Appearance => 1,
            Self::Behavior => 2,
            Self::Downloads => 3,
            Self::System => 4,
        };
        lang.tab_subtitle(idx)
    }
}

pub enum SettingsAction {
    SetThemePreset(ThemePreset),
    SetAccent(AccentColor),
    SetCustomAccent([u8; 3]),
    SetLanguage(Lang),
    SetCompactDensity(bool),
    SetDefaultView(ViewMode),
    SetShowHidden(bool),
    SetShowPreview(bool),
    SetDownloadsGroupByDate(bool),
    SetVimMode(bool),
    SetSingleClickOpen(bool),
    SetConfirmDelete(bool),
    SetConflictMode(ConflictMode),
    SetAutoSortDownloads(bool),
    SortDownloadsNow,
    OpenDownloadRules,
    SetExplorerContextMenu(bool),
    SetCloseToTray(bool),
    SetWindowsStartup(bool),
    RestartAsAdmin,
    RebuildUsnIndex,
    ClearThumbCache,
    ResetDefaults,
}

#[derive(Debug, Clone, Copy)]
enum SidebarGlyph {
    Sliders,
    Palette,
    Compass,
    Downloads,
    Shield,
}

pub fn show_settings_modal(
    ctx: &egui::Context,
    theme: &AppTheme,
    lang: Lang,
    config: &AppConfig,
    is_admin: bool,
    explorer_ctx_registered: bool,
    startup_registered: bool,
    active_tab: &mut SettingsTab,
    search_query: &mut String,
) -> (bool, Option<SettingsAction>) {
    let mut keep_open = true;
    let mut action: Option<SettingsAction> = None;

    // Subtle dimmed backdrop behind the modal
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::unique("endfex_settings_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            let alpha = if theme.mode == ThemeMode::Dark { 110 } else { 55 };
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(alpha));
            if resp.clicked() {
                keep_open = false;
            }
        });

    let card_frame = Frame::new()
        .fill(theme.bg_app)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::ZERO)
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(if theme.mode == ThemeMode::Dark { 110 } else { 45 }),
        });

    let modal_w = (screen.width() - 48.0).clamp(620.0, 780.0);
    let modal_h = (screen.height() - 56.0).clamp(420.0, 540.0);

    egui::Window::new("endfex_settings_modal")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .frame(card_frame)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .fixed_size(Vec2::new(modal_w, modal_h))
        .show(ctx, |ui| {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                keep_open = false;
            }

            let sidebar_w = 216.0;
            let content_w = (modal_w - sidebar_w).max(380.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                // -------------------------------------------------------------
                // LEFT SIDEBAR
                // -------------------------------------------------------------
                let sidebar_frame = Frame::new()
                    .fill(theme.bg_sidebar)
                    .corner_radius(CornerRadius {
                        nw: 12,
                        sw: 12,
                        ne: 0,
                        se: 0,
                    })
                    .inner_margin(Margin::symmetric(12, 14));

                sidebar_frame.show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        ui.set_width(sidebar_w - 24.0);
                        ui.set_height(modal_h - 28.0);

                    // Top Search Input
                    let search_frame = Frame::new()
                        .fill(theme.bg_surface)
                        .stroke(Stroke::new(1.0, theme.border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(8, 5));
                    search_frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let (icon_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                            draw_nav_icon(ui.painter(), icon_rect, NavIcon::Search, theme.text_muted);

                            let had_query = !search_query.is_empty();
                            let te = egui::TextEdit::singleline(search_query)
                                .hint_text(
                                    RichText::new(lang.search_settings_hint())
                                        .size(12.5)
                                        .color(theme.text_muted),
                                )
                                .frame(Frame::NONE)
                                .text_color(theme.text_primary)
                                .desired_width(ui.available_width() - if had_query { 20.0 } else { 4.0 });
                            ui.add(te);

                            if !search_query.is_empty() {
                                let clr = ui.add(
                                    egui::Button::new(
                                        RichText::new("×").size(13.0).color(theme.text_muted),
                                    )
                                    .frame(false)
                                    .min_size(Vec2::splat(16.0)),
                                );
                                if clr.clicked() {
                                    search_query.clear();
                                }
                            }
                        });
                    });

                    ui.add_space(16.0);

                    // Sidebar category groups
                    sidebar_group_header(ui, theme, lang.settings_group_options());
                    ui.add_space(4.0);
                    for (tab, glyph, label) in [
                        (SettingsTab::General, SidebarGlyph::Sliders, lang.tab_general()),
                        (SettingsTab::Appearance, SidebarGlyph::Palette, lang.tab_appearance()),
                        (SettingsTab::Behavior, SidebarGlyph::Compass, lang.tab_behavior()),
                        (SettingsTab::Downloads, SidebarGlyph::Downloads, lang.tab_downloads()),
                    ] {
                        if sidebar_nav_item(ui, theme, *active_tab == tab && search_query.trim().is_empty(), glyph, label) {
                            *active_tab = tab;
                            search_query.clear();
                        }
                        ui.add_space(2.0);
                    }

                    ui.add_space(12.0);
                    sidebar_group_header(ui, theme, lang.settings_group_system());
                    ui.add_space(4.0);
                    if sidebar_nav_item(
                        ui,
                        theme,
                        *active_tab == SettingsTab::System && search_query.trim().is_empty(),
                        SidebarGlyph::Shield,
                        lang.tab_system(),
                    ) {
                        *active_tab = SettingsTab::System;
                        search_query.clear();
                    }

                    // Push Reset button to the bottom of sidebar
                    let spacer = (ui.available_height() - 44.0).max(8.0);
                    ui.add_space(spacer);
                    draw_hairline(ui, theme);
                    ui.add_space(10.0);

                    let reset_btn = egui::Button::new(
                        RichText::new(lang.reset_defaults_label())
                            .size(12.5)
                            .color(theme.text_secondary),
                    )
                    .fill(theme.bg_surface)
                    .stroke(Stroke::new(1.0, theme.border))
                    .corner_radius(CornerRadius::same(7))
                    .min_size(Vec2::new(ui.available_width(), 32.0));
                    if ui.add(reset_btn).clicked() {
                        action = Some(SettingsAction::ResetDefaults);
                    }
                    });
                });

                // Vertical divider between sidebar and main content
                let (sep_rect, _) =
                    ui.allocate_exact_size(Vec2::new(1.0, modal_h), Sense::hover());
                ui.painter()
                    .line_segment([sep_rect.center_top(), sep_rect.center_bottom()], Stroke::new(1.0, theme.border));

                // -------------------------------------------------------------
                // RIGHT CONTENT PANE
                // -------------------------------------------------------------
                let right_frame = Frame::new()
                    .fill(theme.bg_app)
                    .corner_radius(CornerRadius {
                        nw: 0,
                        sw: 0,
                        ne: 12,
                        se: 12,
                    })
                    .inner_margin(Margin {
                        left: 26,
                        right: 22,
                        top: 16,
                        bottom: 18,
                    });

                right_frame.show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        ui.set_width(content_w - 49.0);
                        ui.set_height(modal_h - 34.0);

                    let query = search_query.trim().to_ascii_lowercase();
                    let searching = !query.is_empty();

                    // Header row: Category Title + Close [X]
                    ui.horizontal(|ui| {
                        let title_str = if searching {
                            lang.search_results_title()
                        } else {
                            active_tab.title(lang)
                        };
                        ui.label(
                            RichText::new(title_str)
                                .size(19.0)
                                .strong()
                                .color(theme.text_primary),
                        );

                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 28.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if close_icon_button(ui, theme).clicked() {
                                    keep_open = false;
                                }
                            },
                        );
                    });

                    ui.add_space(3.0);
                    let subtitle_str = if searching {
                        lang.search_results_subtitle(search_query.trim())
                    } else {
                        active_tab.subtitle(lang).to_owned()
                    };
                    ui.label(
                        RichText::new(subtitle_str)
                            .size(12.0)
                            .color(theme.text_muted),
                    );
                    ui.add_space(12.0);

                    egui::ScrollArea::vertical()
                        .id_salt(("settings_scroll", *active_tab as u8, searching))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());

                            let matches = |haystack: &str| -> bool {
                                !searching || haystack.to_ascii_lowercase().contains(&query)
                            };
                            let mut any_shown = false;

                            // -------------------------------------------------
                            // GENERAL
                            // -------------------------------------------------
                            if *active_tab == SettingsTab::General || searching {
                                if matches("language display english indonesia japanese korean chinese spanish french german i18n") {
                                    any_shown = true;
                                    setting_row(
                                        ui,
                                        theme,
                                        lang.language_title(),
                                        "Change the display language across menus, sidebar, and tooltips.",
                                        210.0,
                                        |ui| {
                                            let cur_txt = format!("{} — {}", lang.code(), lang.native_name());
                                            styled_combobox(ui, theme, "cfg_lang_combo", &cur_txt, 195.0, |ui| {
                                                for l in Lang::ALL {
                                                    let lbl = format!("{} — {}", l.code(), l.native_name());
                                                    if ui.selectable_label(lang == l, lbl).clicked() {
                                                        action = Some(SettingsAction::SetLanguage(l));
                                                    }
                                                }
                                            });
                                        },
                                    );
                                }

                                if matches("default view mode list grid tree miller columns layout") {
                                    any_shown = true;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Default view mode",
                                        "Choose the initial folder layout when opening new tabs.",
                                        210.0,
                                        |ui| {
                                            let view_lbl = match config.view_mode {
                                                ViewMode::List => "List",
                                                ViewMode::Grid => "Grid",
                                                ViewMode::Tree => "Tree",
                                                ViewMode::Miller => "Miller Columns",
                                                ViewMode::Treemap => "Treemap",
                                            };
                                            styled_combobox(ui, theme, "cfg_view_combo", view_lbl, 195.0, |ui| {
                                                for (vm, lbl) in [
                                                    (ViewMode::List, "List"),
                                                    (ViewMode::Grid, "Grid"),
                                                    (ViewMode::Tree, "Tree"),
                                                    (ViewMode::Miller, "Miller Columns"),
                                                ] {
                                                    if ui.selectable_label(config.view_mode == vm, lbl).clicked() {
                                                        action = Some(SettingsAction::SetDefaultView(vm));
                                                    }
                                                }
                                            });
                                        },
                                    );
                                }

                                if matches("density compact comfortable spacing row height") {
                                    any_shown = true;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Interface density",
                                        "Switch between comfortable spacing and compact high-density rows.",
                                        210.0,
                                        |ui| {
                                            let dens_lbl = lang.density_label(config.compact_density);
                                            styled_combobox(ui, theme, "cfg_density_combo", dens_lbl, 195.0, |ui| {
                                                if ui
                                                    .selectable_label(!config.compact_density, lang.density_label(false))
                                                    .clicked()
                                                {
                                                    action = Some(SettingsAction::SetCompactDensity(false));
                                                }
                                                if ui
                                                    .selectable_label(config.compact_density, lang.density_label(true))
                                                    .clicked()
                                                {
                                                    action = Some(SettingsAction::SetCompactDensity(true));
                                                }
                                            });
                                        },
                                    );
                                }

                                let show_visibility_hdr = !searching
                                    && matches("display visibility show hidden files details preview panel");
                                if show_visibility_hdr {
                                    subsection_header(ui, theme, "Display & Visibility");
                                }

                                if matches("show hidden files dotfiles system files visibility ctrl+h") {
                                    any_shown = true;
                                    let mut val = config.show_hidden;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Show hidden files",
                                        "Display files and folders marked with the Hidden attribute.",
                                        56.0,
                                        |ui| {
                                            if toggle_switch(ui, theme, &mut val).changed() {
                                                action = Some(SettingsAction::SetShowHidden(val));
                                            }
                                        },
                                    );
                                }

                                if matches("details preview panel quick look sidebar right pane") {
                                    any_shown = true;
                                    let mut val = config.show_preview;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Show details panel",
                                        "Keep the right-side inspection and preview pane visible.",
                                        56.0,
                                        |ui| {
                                            if toggle_switch(ui, theme, &mut val).changed() {
                                                action = Some(SettingsAction::SetShowPreview(val));
                                            }
                                        },
                                    );
                                }
                            }

                            // -------------------------------------------------
                            // APPEARANCE
                            // -------------------------------------------------
                            if *active_tab == SettingsTab::Appearance || searching {
                                if matches("theme preset dark light nord dracula catppuccin color palette") {
                                    any_shown = true;
                                    if searching {
                                        subsection_header(ui, theme, "Appearance — Theme");
                                    }
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new("Theme preset")
                                            .size(13.5)
                                            .strong()
                                            .color(theme.text_primary),
                                    );
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new("Select a surface palette applied immediately across all panes.")
                                            .size(11.5)
                                            .color(theme.text_muted),
                                    );
                                    ui.add_space(10.0);

                                    let cur_preset = config.resolved_theme_preset();
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                                        for preset in [
                                            ThemePreset::Dark,
                                            ThemePreset::Light,
                                            ThemePreset::Nord,
                                            ThemePreset::Dracula,
                                            ThemePreset::Catppuccin,
                                        ] {
                                            let preview = AppTheme::from_preset(preset, config.accent);
                                            let selected = cur_preset == preset;
                                            let (r, resp) = ui.allocate_exact_size(
                                                Vec2::new(124.0, 38.0),
                                                Sense::click(),
                                            );
                                            let fill = if selected {
                                                accent_pill_bg(theme)
                                            } else if resp.hovered() {
                                                theme.bg_hover
                                            } else {
                                                theme.bg_surface
                                            };
                                            ui.painter().rect_filled(r, CornerRadius::same(8), fill);
                                            ui.painter().rect_stroke(
                                                r,
                                                CornerRadius::same(8),
                                                Stroke::new(
                                                    if selected { 1.4 } else { 1.0 },
                                                    if selected { theme.accent } else { theme.border },
                                                ),
                                                egui::StrokeKind::Inside,
                                            );

                                            ui.painter().circle_filled(
                                                pos2(r.left() + 15.0, r.center().y),
                                                6.5,
                                                preview.bg_app,
                                            );
                                            ui.painter().circle_stroke(
                                                pos2(r.left() + 15.0, r.center().y),
                                                6.5,
                                                Stroke::new(1.0, preview.border),
                                            );
                                            ui.painter().circle_filled(
                                                pos2(r.left() + 27.0, r.center().y),
                                                6.5,
                                                preview.accent,
                                            );

                                            let g = ui.painter().layout_no_wrap(
                                                preset.label().to_owned(),
                                                egui::FontId::proportional(12.5),
                                                theme.text_primary,
                                            );
                                            ui.painter().galley(
                                                pos2(r.left() + 40.0, r.center().y - g.size().y * 0.5),
                                                g,
                                                theme.text_primary,
                                            );
                                            if resp.clicked() {
                                                action = Some(SettingsAction::SetThemePreset(preset));
                                            }
                                        }
                                    });
                                    ui.add_space(14.0);
                                    draw_hairline(ui, theme);
                                }

                                if matches("accent color blue teal lavender peach pink custom highlight") {
                                    any_shown = true;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Accent color",
                                        "Highlight active tabs, toggles, selections, and focus rings.",
                                        230.0,
                                        |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 7.0;
                                                for acc in [
                                                    AccentColor::Blue,
                                                    AccentColor::Teal,
                                                    AccentColor::Lavender,
                                                    AccentColor::Peach,
                                                    AccentColor::Pink,
                                                ] {
                                                    let (c, _) = acc.colors(theme.mode);
                                                    let selected = config.custom_accent.is_none()
                                                        && config.accent == acc;
                                                    let (r, resp) = ui.allocate_exact_size(
                                                        Vec2::splat(22.0),
                                                        Sense::click(),
                                                    );
                                                    if selected || resp.hovered() {
                                                        ui.painter().circle_stroke(
                                                            r.center(),
                                                            10.5,
                                                            Stroke::new(
                                                                if selected { 1.8 } else { 1.0 },
                                                                if selected {
                                                                    theme.text_primary
                                                                } else {
                                                                    theme.border
                                                                },
                                                            ),
                                                        );
                                                    }
                                                    ui.painter().circle_filled(r.center(), 7.5, c);
                                                    if resp.on_hover_text(acc.name()).clicked() {
                                                        action = Some(SettingsAction::SetAccent(acc));
                                                    }
                                                }
                                                let mut rgb = config.custom_accent.unwrap_or([
                                                    theme.accent.r(),
                                                    theme.accent.g(),
                                                    theme.accent.b(),
                                                ]);
                                                if ui
                                                    .color_edit_button_srgb(&mut rgb)
                                                    .on_hover_text("Custom accent color")
                                                    .changed()
                                                {
                                                    action = Some(SettingsAction::SetCustomAccent(rgb));
                                                }
                                            });
                                        },
                                    );
                                }
                            }

                            // -------------------------------------------------
                            // BEHAVIOR
                            // -------------------------------------------------
                            if *active_tab == SettingsTab::Behavior || searching {
                                if matches("vim navigation keybindings keyboard j k h l") {
                                    any_shown = true;
                                    let mut val = config.vim_mode;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Vim keyboard navigation",
                                        "Use j / k / h / l keys to move through files and parent directories.",
                                        56.0,
                                        |ui| {
                                            if toggle_switch(ui, theme, &mut val).changed() {
                                                action = Some(SettingsAction::SetVimMode(val));
                                            }
                                        },
                                    );
                                }

                                if matches("paste file conflict overwrite keep both ask copy move") {
                                    any_shown = true;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Paste conflict resolution",
                                        "Choose how Endfex handles existing filenames during copy or move.",
                                        210.0,
                                        |ui| {
                                            let lbl = match config.conflict_mode {
                                                ConflictMode::AlwaysAsk => "Always Ask",
                                                ConflictMode::KeepBoth => "Auto Keep Both",
                                                ConflictMode::Overwrite => "Auto Overwrite",
                                            };
                                            styled_combobox(ui, theme, "cfg_conflict_combo", lbl, 195.0, |ui| {
                                                for (mode, name) in [
                                                    (ConflictMode::AlwaysAsk, "Always Ask"),
                                                    (ConflictMode::KeepBoth, "Auto Keep Both"),
                                                    (ConflictMode::Overwrite, "Auto Overwrite"),
                                                ] {
                                                    if ui
                                                        .selectable_label(config.conflict_mode == mode, name)
                                                        .clicked()
                                                    {
                                                        action = Some(SettingsAction::SetConflictMode(mode));
                                                    }
                                                }
                                            });
                                        },
                                    );
                                }

                                if matches("single click open mouse ctrl") {
                                    any_shown = true;
                                    let mut val = config.single_click_open;
                                    setting_row(
                                        ui,
                                        theme,
                                        lang.single_click_title(),
                                        lang.single_click_desc(),
                                        56.0,
                                        |ui| {
                                            if toggle_switch(ui, theme, &mut val).changed() {
                                                action = Some(SettingsAction::SetSingleClickOpen(val));
                                            }
                                        },
                                    );
                                }

                                if matches("confirm delete trash recycle bin prompt") {
                                    any_shown = true;
                                    let mut val = config.confirm_delete;
                                    setting_row(
                                        ui,
                                        theme,
                                        lang.confirm_delete_setting_title(),
                                        lang.confirm_delete_setting_desc(),
                                        56.0,
                                        |ui| {
                                            if toggle_switch(ui, theme, &mut val).changed() {
                                                action = Some(SettingsAction::SetConfirmDelete(val));
                                            }
                                        },
                                    );
                                }

                                if matches("group downloads date today older folder view") {
                                    any_shown = true;
                                    let mut val = config.downloads_group_by_date;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Group Downloads by date",
                                        "Separate recent items under Today and Older headers in Downloads.",
                                        56.0,
                                        |ui| {
                                            if toggle_switch(ui, theme, &mut val).changed() {
                                                action = Some(SettingsAction::SetDownloadsGroupByDate(val));
                                            }
                                        },
                                    );
                                }
                            }

                            // -------------------------------------------------
                            // DOWNLOADS
                            // -------------------------------------------------
                            if *active_tab == SettingsTab::Downloads || searching {
                                if matches("auto sort downloads watcher background rules") {
                                    any_shown = true;
                                    let mut val = config.auto_sort_downloads;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Auto-sort Downloads",
                                        "Automatically organize completed downloads into category subfolders.",
                                        56.0,
                                        |ui| {
                                            if toggle_switch(ui, theme, &mut val).changed() {
                                                action = Some(SettingsAction::SetAutoSortDownloads(val));
                                            }
                                        },
                                    );
                                }

                                if matches("sort downloads now clean organize folder") {
                                    any_shown = true;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Sort Downloads folder now",
                                        "Run sorting immediately on existing completed files in Downloads.",
                                        160.0,
                                        |ui| {
                                            if action_button(ui, theme, lang.sort_downloads_now()).clicked() {
                                                action = Some(SettingsAction::SortDownloadsNow);
                                            }
                                        },
                                    );
                                }

                                if matches("custom download rules extensions folder routing") {
                                    any_shown = true;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Custom extension rules",
                                        "Map specific file extensions (e.g. .aep, .fig) to custom folders.",
                                        160.0,
                                        |ui| {
                                            if action_button(ui, theme, lang.download_rules_menu()).clicked() {
                                                action = Some(SettingsAction::OpenDownloadRules);
                                            }
                                        },
                                    );
                                }
                            }

                            // -------------------------------------------------
                            // SYSTEM & TOOLS
                            // -------------------------------------------------
                            if *active_tab == SettingsTab::System || searching {
                                if matches("version portable config json appdata about") {
                                    any_shown = true;
                                    let ver = env!("CARGO_PKG_VERSION");
                                    let portable_hint = AppConfig::is_portable();
                                    let desc = if portable_hint {
                                        "Portable mode active — config.json stored beside endfex.exe."
                                    } else {
                                        "Standard mode — config stored in %APPDATA%\\endfex."
                                    };
                                    setting_row(
                                        ui,
                                        theme,
                                        &format!("Endfex v{ver}"),
                                        desc,
                                        140.0,
                                        |ui| {
                                            let badge_lbl = if portable_hint { "Portable" } else { "Standard" };
                                            let badge = Frame::new()
                                                .fill(theme.bg_surface)
                                                .stroke(Stroke::new(1.0, theme.border))
                                                .corner_radius(CornerRadius::same(6))
                                                .inner_margin(Margin::symmetric(10, 4));
                                            badge.show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(badge_lbl)
                                                        .size(11.5)
                                                        .color(theme.text_secondary),
                                                );
                                            });
                                        },
                                    );
                                }

                                if matches("close to system tray background minimize") {
                                    any_shown = true;
                                    let mut val = config.close_to_tray;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Close to system tray",
                                        "Keep Endfex running in the background when closing the main window.",
                                        56.0,
                                        |ui| {
                                            if toggle_switch(ui, theme, &mut val).changed() {
                                                action = Some(SettingsAction::SetCloseToTray(val));
                                            }
                                        },
                                    );
                                }

                                if matches("launch on windows startup autostart boot") {
                                    any_shown = true;
                                    let mut val = startup_registered;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Launch on Windows startup",
                                        "Start Endfex automatically when signing in to Windows.",
                                        56.0,
                                        |ui| {
                                            if toggle_switch(ui, theme, &mut val).changed() {
                                                action = Some(SettingsAction::SetWindowsStartup(val));
                                            }
                                        },
                                    );
                                }

                                if matches("explorer context menu windows right click open with endfex") {
                                    any_shown = true;
                                    let mut val = explorer_ctx_registered;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Windows Explorer context menu",
                                        "Add \"Open with Endfex\" to Explorer folder & background menus (HKCU).",
                                        56.0,
                                        |ui| {
                                            if toggle_switch(ui, theme, &mut val).changed() {
                                                action = Some(SettingsAction::SetExplorerContextMenu(val));
                                            }
                                        },
                                    );
                                }

                                if !searching && matches("administrator elevation uac index thumbnail cache") {
                                    subsection_header(ui, theme, "Privileges & Maintenance");
                                }

                                if matches("administrator uac restart elevated program files") {
                                    any_shown = true;
                                    let title = if is_admin {
                                        "Administrator privileges (Active)"
                                    } else {
                                        "Administrator privileges"
                                    };
                                    setting_row(
                                        ui,
                                        theme,
                                        title,
                                        "Elevate the current session to modify protected system folders directly.",
                                        165.0,
                                        |ui| {
                                            if is_admin {
                                                ui.label(
                                                    RichText::new("Elevated")
                                                        .size(12.0)
                                                        .strong()
                                                        .color(theme.accent),
                                                );
                                            } else if action_button(ui, theme, "Restart as Admin").clicked() {
                                                action = Some(SettingsAction::RestartAsAdmin);
                                            }
                                        },
                                    );
                                }

                                if matches("ntfs usn index rebuild global search") {
                                    any_shown = true;
                                    setting_row(
                                        ui,
                                        theme,
                                        "NTFS USN global index",
                                        "Refresh global_index.tsv for instant Ctrl+Shift+F search across drives.",
                                        165.0,
                                        |ui| {
                                            if action_button(ui, theme, "Rebuild Index").clicked() {
                                                action = Some(SettingsAction::RebuildUsnIndex);
                                            }
                                        },
                                    );
                                }

                                if matches("clear thumbnail cache disk blake3 icons") {
                                    any_shown = true;
                                    setting_row(
                                        ui,
                                        theme,
                                        "Thumbnail disk cache",
                                        "Clear cached BLAKE3 image, video, PDF, and executable thumbnails.",
                                        165.0,
                                        |ui| {
                                            if action_button(ui, theme, "Clear Cache").clicked() {
                                                action = Some(SettingsAction::ClearThumbCache);
                                            }
                                        },
                                    );
                                }
                            }

                            if searching && !any_shown {
                                ui.add_space(36.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        RichText::new("No matching settings found")
                                            .size(13.5)
                                            .strong()
                                            .color(theme.text_secondary),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new("Try searching for \"theme\", \"language\", \"downloads\", or \"cache\".")
                                            .size(12.0)
                                            .color(theme.text_muted),
                                    );
                                });
                            }
                        });
                    });
                });
            });
        });

    (keep_open, action)
}

fn accent_pill_bg(theme: &AppTheme) -> Color32 {
    if theme.mode == ThemeMode::Light {
        theme.bg_selected
    } else {
        Color32::from_rgba_unmultiplied(theme.accent.r(), theme.accent.g(), theme.accent.b(), 44)
    }
}

fn sidebar_group_header(ui: &mut egui::Ui, theme: &AppTheme, text: &str) {
    ui.add_space(2.0);
    ui.label(
        RichText::new(text)
            .size(10.5)
            .strong()
            .color(theme.text_muted),
    );
}

fn sidebar_nav_item(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    active: bool,
    glyph: SidebarGlyph,
    label: &str,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 32.0), Sense::click());
    let fill = if active {
        accent_pill_bg(theme)
    } else if resp.hovered() {
        theme.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
    }

    let icon_col = if active {
        theme.accent
    } else {
        theme.text_secondary
    };
    let text_col = if active {
        theme.text_primary
    } else {
        theme.text_secondary
    };

    let icon_rect = Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(14.0));
    draw_sidebar_glyph(ui.painter(), icon_rect, glyph, icon_col);

    let g = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        text_col,
    );
    ui.painter().galley(
        pos2(rect.left() + 33.0, rect.center().y - g.size().y * 0.5),
        g,
        text_col,
    );

    resp.clicked()
}

fn draw_sidebar_glyph(painter: &egui::Painter, rect: Rect, glyph: SidebarGlyph, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42;
    let stroke = Stroke::new(1.35, color);
    match glyph {
        SidebarGlyph::Sliders => {
            for (dy, kx) in [(-0.55, -0.25), (0.0, 0.35), (0.55, -0.15)] {
                let y = c.y + r * dy;
                painter.line_segment([pos2(c.x - r, y), pos2(c.x + r, y)], stroke);
                painter.circle_filled(pos2(c.x + r * kx, y), 2.1, color);
            }
        }
        SidebarGlyph::Palette => {
            painter.circle_stroke(c, r, stroke);
            painter.circle_filled(pos2(c.x - r * 0.35, c.y - r * 0.2), 1.5, color);
            painter.circle_filled(pos2(c.x + r * 0.3, c.y - r * 0.25), 1.5, color);
            painter.circle_filled(pos2(c.x - r * 0.2, c.y + r * 0.35), 1.5, color);
        }
        SidebarGlyph::Compass => {
            painter.circle_stroke(c, r, stroke);
            painter.line_segment(
                [pos2(c.x - r * 0.35, c.y + r * 0.35), pos2(c.x + r * 0.35, c.y - r * 0.35)],
                stroke,
            );
            painter.circle_filled(c, 1.8, color);
        }
        SidebarGlyph::Downloads => {
            painter.line_segment([pos2(c.x, c.y - r * 0.8), pos2(c.x, c.y + r * 0.35)], stroke);
            painter.add(egui::Shape::line(
                vec![
                    pos2(c.x - r * 0.45, c.y - r * 0.05),
                    pos2(c.x, c.y + r * 0.4),
                    pos2(c.x + r * 0.45, c.y - r * 0.05),
                ],
                stroke,
            ));
            painter.line_segment([pos2(c.x - r * 0.75, c.y + r * 0.8), pos2(c.x + r * 0.75, c.y + r * 0.8)], stroke);
        }
        SidebarGlyph::Shield => {
            let pts = vec![
                pos2(c.x, c.y - r * 0.9),
                pos2(c.x + r * 0.78, c.y - r * 0.55),
                pos2(c.x + r * 0.65, c.y + r * 0.25),
                pos2(c.x, c.y + r * 0.9),
                pos2(c.x - r * 0.65, c.y + r * 0.25),
                pos2(c.x - r * 0.78, c.y - r * 0.55),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
    }
}

fn close_icon_button(ui: &mut egui::Ui, theme: &AppTheme) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), theme.bg_hover);
    }
    let col = if resp.hovered() {
        theme.text_primary
    } else {
        theme.text_muted
    };
    let c = rect.center();
    let d = 4.5;
    let s = Stroke::new(1.4, col);
    ui.painter()
        .line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], s);
    ui.painter()
        .line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], s);
    resp
}

fn subsection_header(ui: &mut egui::Ui, theme: &AppTheme, title: &str) {
    ui.add_space(14.0);
    ui.label(
        RichText::new(title)
            .size(14.5)
            .strong()
            .color(theme.text_primary),
    );
    ui.add_space(6.0);
}

fn draw_hairline(ui: &mut egui::Ui, theme: &AppTheme) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(rect.left(), rect.center().y), Pos2::new(rect.right(), rect.center().y)],
        Stroke::new(1.0, theme.border),
    );
}

fn setting_row(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    title: &str,
    description: &str,
    right_w: f32,
    add_control: impl FnOnce(&mut egui::Ui),
) {
    ui.add_space(11.0);
    let total_w = ui.available_width();
    let left_w = (total_w - right_w - 14.0).max(160.0);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(left_w);
            ui.label(
                RichText::new(title)
                    .size(13.5)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.add_space(2.0);
            ui.label(
                RichText::new(description)
                    .size(11.5)
                    .color(theme.text_muted),
            );
        });
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width().max(right_w), 38.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                add_control(ui);
            },
        );
    });
    ui.add_space(11.0);
    draw_hairline(ui, theme);
}

fn toggle_switch(ui: &mut egui::Ui, theme: &AppTheme, on: &mut bool) -> egui::Response {
    let desired_size = Vec2::new(40.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired_size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }

    let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
    let radius = rect.height() * 0.5;
    let off_bg = theme.bg_surface;
    let track_col = Color32::from_rgb(
        egui::lerp(off_bg.r() as f32..=theme.accent.r() as f32, how_on) as u8,
        egui::lerp(off_bg.g() as f32..=theme.accent.g() as f32, how_on) as u8,
        egui::lerp(off_bg.b() as f32..=theme.accent.b() as f32, how_on) as u8,
    );
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius as u8), track_col);
    if !*on {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(radius as u8),
            Stroke::new(1.0, theme.border),
            egui::StrokeKind::Inside,
        );
    }

    let knob_r = radius - 3.0;
    let circle_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
    let knob_col = if *on { Color32::WHITE } else { theme.text_secondary };
    ui.painter()
        .circle_filled(pos2(circle_x, rect.center().y), knob_r, knob_col);

    resp
}

fn styled_combobox(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    id: &str,
    selected_text: &str,
    width: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.bg_fill = theme.bg_surface;
        visuals.widgets.inactive.weak_bg_fill = theme.bg_surface;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme.border);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
        visuals.widgets.hovered.bg_fill = theme.bg_hover;
        visuals.widgets.hovered.weak_bg_fill = theme.bg_hover;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.accent);
        egui::ComboBox::from_id_salt(id)
            .selected_text(RichText::new(selected_text).size(12.5).color(theme.text_primary))
            .width(width)
            .show_ui(ui, add_contents);
    });
}

fn action_button(ui: &mut egui::Ui, theme: &AppTheme, label: &str) -> egui::Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .size(12.5)
            .strong()
            .color(theme.text_primary),
    )
    .fill(theme.bg_surface)
    .stroke(Stroke::new(1.0, theme.border))
    .corner_radius(CornerRadius::same(7))
    .min_size(Vec2::new(126.0, 29.0));
    ui.add(btn)
}
