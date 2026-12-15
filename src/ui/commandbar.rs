use crate::config::{Density, ViewMode};
use crate::fs_ops::{FileKind, SortColumn, SortState};
use crate::i18n::Lang;
use crate::ui::theme::AppTheme;
use eframe::egui::{self, CornerRadius, Painter, Rect, Sense, Stroke, Vec2, pos2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeFilter {
    All,
    Folders,
    Images,
    Documents,
    Archives,
}

impl TypeFilter {
    pub fn matches(self, kind: FileKind) -> bool {
        match self {
            Self::All => true,
            Self::Folders => kind == FileKind::Folder,
            Self::Images => kind == FileKind::Image,
            Self::Documents => matches!(
                kind,
                FileKind::Pdf
                    | FileKind::Document
                    | FileKind::Spreadsheet
                    | FileKind::Presentation
                    | FileKind::Text
            ),
            Self::Archives => kind == FileKind::Archive,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::All, Lang::En) => "All",
            (Self::All, Lang::Id) => "Semua",
            (Self::Folders, Lang::En) => "Folders",
            (Self::Folders, Lang::Id) => "Folder",
            (Self::Images, Lang::En) => "Images",
            (Self::Images, Lang::Id) => "Gambar",
            (Self::Documents, Lang::En) => "Documents",
            (Self::Documents, Lang::Id) => "Dokumen",
            (Self::Archives, Lang::En) => "Archives",
            (Self::Archives, Lang::Id) => "Arsip",
        }
    }
}

pub enum CommandBarAction {
    NewFolder,
    NewTextFile,
    Cut,
    Copy,
    Paste,
    Rename,
    ShareCopyPath,
    Delete,
    SetSort(SortColumn, bool),
    SetView(ViewMode),
    ToggleDensity,
    ToggleSplitView,
    TogglePreview,
    SetFilter(TypeFilter),
    ToggleHidden,
    SmartCleanup,
    FindDuplicates,
    GlobalSearch,
    FolderSizes,
    Undo,
    CommandPalette,
}

#[derive(Clone, Copy)]
enum CmdIcon {
    PlusCircle,
    Cut,
    Copy,
    Paste,
    Rename,
    Share,
    Trash,
    Sort,
    View,
    Filter,
    More,
}

#[allow(clippy::too_many_arguments)]
pub fn show_command_bar(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    has_selection: bool,
    has_clipboard: bool,
    sort: SortState,
    view_mode: ViewMode,
    density: Density,
    split_active: bool,
    preview_active: bool,
    type_filter: TypeFilter,
    show_hidden: bool,
) -> Option<CommandBarAction> {
    let mut action = None;

    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;

        // + New v
        let new_lbl = match lang {
            Lang::En => "New ▾",
            Lang::Id => "Baru ▾",
        };
        let new_resp = cmd_icon_text_btn(ui, theme, CmdIcon::PlusCircle, new_lbl, true);
        new_resp.context_menu(|ui| {
            if ui.button(lang.new_folder_ctx()).clicked() {
                action = Some(CommandBarAction::NewFolder);
                ui.close();
            }
            let txt_lbl = match lang {
                Lang::En => "New Text File",
                Lang::Id => "File Teks Baru",
            };
            if ui.button(txt_lbl).clicked() {
                action = Some(CommandBarAction::NewTextFile);
                ui.close();
            }
        });
        if new_resp.clicked() {
            action = Some(CommandBarAction::NewFolder);
        }

        bar_divider(ui, theme);

        // Cut, Copy, Paste, Rename, Share, Delete
        if cmd_icon_btn(ui, theme, CmdIcon::Cut, has_selection, lang.cut_ctx()).clicked() {
            action = Some(CommandBarAction::Cut);
        }
        if cmd_icon_btn(ui, theme, CmdIcon::Copy, has_selection, lang.copy_ctx()).clicked() {
            action = Some(CommandBarAction::Copy);
        }
        if cmd_icon_btn(ui, theme, CmdIcon::Paste, has_clipboard, lang.paste_ctx()).clicked() {
            action = Some(CommandBarAction::Paste);
        }
        if cmd_icon_btn(ui, theme, CmdIcon::Rename, has_selection, lang.rename_ctx()).clicked() {
            action = Some(CommandBarAction::Rename);
        }
        if cmd_icon_btn(ui, theme, CmdIcon::Share, has_selection, lang.copy_path()).clicked() {
            action = Some(CommandBarAction::ShareCopyPath);
        }
        if cmd_icon_btn(ui, theme, CmdIcon::Trash, has_selection, lang.delete_ctx()).clicked() {
            action = Some(CommandBarAction::Delete);
        }

        bar_divider(ui, theme);

        // Sort v
        let sort_lbl = match lang {
            Lang::En => "Sort ▾",
            Lang::Id => "Urutkan ▾",
        };
        cmd_menu_btn(ui, theme, Some(CmdIcon::Sort), sort_lbl, false, |ui| {
            for (col, name) in [
                (SortColumn::Name, lang.col_name()),
                (SortColumn::Modified, lang.col_modified()),
                (SortColumn::Size, lang.col_size()),
                (SortColumn::Kind, lang.col_kind()),
            ] {
                let active = sort.column == col;
                if ui.selectable_label(active, name).clicked() {
                    let asc = if active { !sort.ascending } else { true };
                    action = Some(CommandBarAction::SetSort(col, asc));
                    ui.close();
                }
            }
        });

        // View v
        let view_lbl = match lang {
            Lang::En => "View ▾",
            Lang::Id => "Tampilan ▾",
        };
        cmd_menu_btn(
            ui,
            theme,
            Some(CmdIcon::View),
            view_lbl,
            view_mode != ViewMode::List || split_active,
            |ui| {
                if ui
                    .selectable_label(view_mode == ViewMode::List, lang.list_view())
                    .clicked()
                {
                    action = Some(CommandBarAction::SetView(ViewMode::List));
                    ui.close();
                }
                if ui
                    .selectable_label(view_mode == ViewMode::Grid, lang.grid_view())
                    .clicked()
                {
                    action = Some(CommandBarAction::SetView(ViewMode::Grid));
                    ui.close();
                }
                if ui
                    .selectable_label(view_mode == ViewMode::Treemap, lang.treemap_view())
                    .clicked()
                {
                    action = Some(CommandBarAction::SetView(ViewMode::Treemap));
                    ui.close();
                }
                ui.separator();
                if ui
                    .selectable_label(
                        density == Density::Compact,
                        lang.density_label(density == Density::Compact),
                    )
                    .clicked()
                {
                    action = Some(CommandBarAction::ToggleDensity);
                    ui.close();
                }
                if ui.selectable_label(split_active, lang.split_view()).clicked() {
                    action = Some(CommandBarAction::ToggleSplitView);
                    ui.close();
                }
                let det = if preview_active {
                    lang.hide_details()
                } else {
                    lang.show_details()
                };
                if ui.button(det).clicked() {
                    action = Some(CommandBarAction::TogglePreview);
                    ui.close();
                }
            },
        );

        // Filter v
        let filter_lbl = match lang {
            Lang::En => "Filter ▾",
            Lang::Id => "Filter ▾",
        };
        cmd_menu_btn(
            ui,
            theme,
            Some(CmdIcon::Filter),
            filter_lbl,
            type_filter != TypeFilter::All || show_hidden,
            |ui| {
                for f in [
                    TypeFilter::All,
                    TypeFilter::Folders,
                    TypeFilter::Images,
                    TypeFilter::Documents,
                    TypeFilter::Archives,
                ] {
                    if ui.selectable_label(type_filter == f, f.label(lang)).clicked() {
                        action = Some(CommandBarAction::SetFilter(f));
                        ui.close();
                    }
                }
                ui.separator();
                if ui.selectable_label(show_hidden, lang.hidden_label()).clicked() {
                    action = Some(CommandBarAction::ToggleHidden);
                    ui.close();
                }
            },
        );

        // ... More
        cmd_menu_btn(ui, theme, Some(CmdIcon::More), "", false, |ui| {
            if ui.button(lang.smart_cleanup()).clicked() {
                action = Some(CommandBarAction::SmartCleanup);
                ui.close();
            }
            if ui.button(lang.find_duplicates()).clicked() {
                action = Some(CommandBarAction::FindDuplicates);
                ui.close();
            }
            if ui
                .button(format!("{} (Ctrl+Shift+F)", lang.global_search()))
                .clicked()
            {
                action = Some(CommandBarAction::GlobalSearch);
                ui.close();
            }
            if ui.button(lang.disk_usage()).clicked() {
                action = Some(CommandBarAction::FolderSizes);
                ui.close();
            }
            ui.separator();
            if ui.button("Undo (Ctrl+Z)").clicked() {
                action = Some(CommandBarAction::Undo);
                ui.close();
            }
            if ui.button("Command Palette (Ctrl+K)").clicked() {
                action = Some(CommandBarAction::CommandPalette);
                ui.close();
            }
        });

        // Right-aligned Details panel toggle button for 1-click minimize/restore
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let det_lbl = match lang {
                Lang::En => "Details",
                Lang::Id => "Detail",
            };
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(62.0, 26.0), Sense::click());
            if resp.hovered() {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(6), theme.bg_hover);
            } else if preview_active {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(6), theme.bg_selected);
            }
            let col = if preview_active {
                theme.text_primary
            } else {
                theme.text_secondary
            };
            let galley = ui.painter().layout_no_wrap(
                det_lbl.to_owned(),
                egui::FontId::proportional(12.0),
                col,
            );
            ui.painter().galley(
                pos2(
                    rect.center().x - galley.size().x * 0.5,
                    rect.center().y - galley.size().y * 0.5,
                ),
                galley,
                col,
            );
            if resp
                .on_hover_text(if preview_active {
                    lang.hide_details()
                } else {
                    lang.show_details()
                })
                .clicked()
            {
                action = Some(CommandBarAction::TogglePreview);
            }
        });
    });

    action
}

fn cmd_menu_btn(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    icon: Option<CmdIcon>,
    label: &str,
    highlighted: bool,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let text_col = if highlighted {
        theme.accent
    } else {
        theme.text_primary
    };
    let font = egui::FontId::proportional(12.5);
    let galley = if label.is_empty() {
        None
    } else {
        Some(ui.painter().layout_no_wrap(label.to_owned(), font, text_col))
    };
    let icon_w = if icon.is_some() { 20.0 } else { 0.0 };
    let text_w = galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
    let pad = if label.is_empty() { 8.0 } else { 14.0 };
    let w = (icon_w + text_w + pad).max(28.0);

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), theme.bg_hover);
    }
    let mut x = rect.left() + 6.0;
    if let Some(ic) = icon {
        let ic_rect = Rect::from_center_size(
            pos2(
                if label.is_empty() {
                    rect.center().x
                } else {
                    x + 7.0
                },
                rect.center().y,
            ),
            Vec2::splat(14.0),
        );
        draw_cmd_icon(ui.painter(), ic_rect, ic, text_col, theme.folder_outline);
        x += 18.0;
    }
    if let Some(g) = galley {
        ui.painter()
            .galley(pos2(x, rect.center().y - g.size().y * 0.5), g, text_col);
    }
    egui::Popup::menu(&resp).show(add_contents);
}

fn bar_divider(ui: &mut egui::Ui, theme: &AppTheme) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 20.0), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(rect.center().x, rect.top() + 2.0),
            pos2(rect.center().x, rect.bottom() - 2.0),
        ],
        Stroke::new(1.0, theme.border),
    );
}

fn cmd_icon_btn(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    icon: CmdIcon,
    enabled: bool,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
    if enabled && resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), theme.bg_hover);
    }
    let col = if enabled {
        theme.text_primary
    } else {
        theme.text_muted.linear_multiply(0.55)
    };
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(15.0));
    draw_cmd_icon(ui.painter(), icon_rect, icon, col, theme.folder_outline);
    resp.on_hover_text(tooltip)
}

fn cmd_icon_text_btn(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    icon: CmdIcon,
    label: &str,
    enabled: bool,
) -> egui::Response {
    let font = egui::FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, theme.text_primary);
    let w = 28.0 + galley.size().x + 8.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    if enabled && resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), theme.bg_hover);
    }
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), Vec2::splat(15.0));
    draw_cmd_icon(
        ui.painter(),
        icon_rect,
        icon,
        theme.text_primary,
        theme.folder_outline,
    );
    ui.painter().galley(
        pos2(rect.left() + 26.0, rect.center().y - galley.size().y * 0.5),
        galley,
        theme.text_primary,
    );
    resp
}

fn draw_cmd_icon(
    painter: &Painter,
    rect: Rect,
    icon: CmdIcon,
    color: egui::Color32,
    accent: egui::Color32,
) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.42;
    let stroke = Stroke::new(1.3, color);
    let accent_stroke = Stroke::new(1.3, accent);

    match icon {
        CmdIcon::PlusCircle => {
            painter.circle_stroke(c, r, stroke);
            painter.line_segment([pos2(c.x - r * 0.5, c.y), pos2(c.x + r * 0.5, c.y)], accent_stroke);
            painter.line_segment([pos2(c.x, c.y - r * 0.5), pos2(c.x, c.y + r * 0.5)], accent_stroke);
        }
        CmdIcon::Cut => {
            painter.circle_stroke(pos2(c.x - r * 0.45, c.y + r * 0.45), r * 0.28, accent_stroke);
            painter.circle_stroke(pos2(c.x + r * 0.45, c.y + r * 0.45), r * 0.28, accent_stroke);
            painter.line_segment([pos2(c.x - r * 0.25, c.y + r * 0.25), pos2(c.x + r * 0.5, c.y - r * 0.7)], stroke);
            painter.line_segment([pos2(c.x + r * 0.25, c.y + r * 0.25), pos2(c.x - r * 0.5, c.y - r * 0.7)], stroke);
        }
        CmdIcon::Copy => {
            let back = Rect::from_min_size(pos2(c.x - r * 0.75, c.y - r * 0.75), Vec2::splat(r * 1.1));
            let front = Rect::from_min_size(pos2(c.x - r * 0.25, c.y - r * 0.25), Vec2::splat(r * 1.1));
            painter.rect_stroke(back, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            painter.rect_stroke(front, CornerRadius::same(2), accent_stroke, egui::StrokeKind::Inside);
        }
        CmdIcon::Paste => {
            let board = Rect::from_center_size(pos2(c.x, c.y + r * 0.1), Vec2::new(r * 1.4, r * 1.6));
            painter.rect_stroke(board, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            let clip = Rect::from_center_size(pos2(c.x, c.y - r * 0.7), Vec2::new(r * 0.7, r * 0.35));
            painter.rect_stroke(clip, CornerRadius::same(1), accent_stroke, egui::StrokeKind::Inside);
        }
        CmdIcon::Rename => {
            let box_r = Rect::from_center_size(c, Vec2::new(r * 1.6, r * 1.1));
            painter.rect_stroke(box_r, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            painter.line_segment([pos2(c.x + r * 0.35, c.y - r * 0.8), pos2(c.x + r * 0.35, c.y + r * 0.8)], accent_stroke);
        }
        CmdIcon::Share => {
            let box_r = Rect::from_center_size(pos2(c.x, c.y + r * 0.15), Vec2::splat(r * 1.3));
            painter.rect_stroke(box_r, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            painter.line_segment([pos2(c.x - r * 0.1, c.y + r * 0.1), pos2(c.x + r * 0.75, c.y - r * 0.65)], accent_stroke);
        }
        CmdIcon::Trash => {
            painter.line_segment([pos2(c.x - r * 0.75, c.y - r * 0.55), pos2(c.x + r * 0.75, c.y - r * 0.55)], stroke);
            let bin = Rect::from_min_max(pos2(c.x - r * 0.55, c.y - r * 0.45), pos2(c.x + r * 0.55, c.y + r * 0.8));
            painter.rect_stroke(bin, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
        }
        CmdIcon::Sort => {
            painter.line_segment([pos2(c.x - r * 0.35, c.y - r * 0.7), pos2(c.x - r * 0.35, c.y + r * 0.7)], stroke);
            painter.line_segment([pos2(c.x - r * 0.65, c.y - r * 0.35), pos2(c.x - r * 0.35, c.y - r * 0.7)], stroke);
            painter.line_segment([pos2(c.x + r * 0.35, c.y - r * 0.7), pos2(c.x + r * 0.35, c.y + r * 0.7)], accent_stroke);
            painter.line_segment([pos2(c.x + r * 0.65, c.y + r * 0.35), pos2(c.x + r * 0.35, c.y + r * 0.7)], accent_stroke);
        }
        CmdIcon::View => {
            let dot1 = Rect::from_center_size(pos2(c.x - r * 0.5, c.y - r * 0.35), Vec2::splat(r * 0.45));
            let dot2 = Rect::from_center_size(pos2(c.x - r * 0.5, c.y + r * 0.35), Vec2::splat(r * 0.45));
            painter.rect_stroke(dot1, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            painter.rect_stroke(dot2, CornerRadius::same(2), stroke, egui::StrokeKind::Inside);
            painter.line_segment([pos2(c.x - r * 0.05, c.y - r * 0.35), pos2(c.x + r * 0.75, c.y - r * 0.35)], stroke);
            painter.line_segment([pos2(c.x - r * 0.05, c.y + r * 0.35), pos2(c.x + r * 0.75, c.y + r * 0.35)], stroke);
        }
        CmdIcon::Filter => {
            let pts = vec![
                pos2(c.x - r * 0.75, c.y - r * 0.65),
                pos2(c.x + r * 0.75, c.y - r * 0.65),
                pos2(c.x + r * 0.18, c.y + r * 0.05),
                pos2(c.x + r * 0.18, c.y + r * 0.7),
                pos2(c.x - r * 0.18, c.y + r * 0.7),
                pos2(c.x - r * 0.18, c.y + r * 0.05),
                pos2(c.x - r * 0.75, c.y - r * 0.65),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        CmdIcon::More => {
            for dx in [-0.55, 0.0, 0.55] {
                painter.circle_filled(pos2(c.x + r * dx, c.y), 1.5, color);
            }
        }
    }
}
