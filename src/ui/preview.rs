use crate::fs_ops::FileEntry;
use crate::i18n::Lang;
use crate::ui::icons::draw_file_kind_icon;
use crate::ui::theme::AppTheme;
use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Vec2};
use std::path::PathBuf;

pub enum PreviewContent {
    None,
    Text(String),
    CsvTable(Vec<Vec<String>>),
    ZipList(Vec<String>),
    Image {
        texture: egui::TextureHandle,
        orig_width: u32,
        orig_height: u32,
    },
}

pub enum PreviewAction {
    Collapse,
    Open(PathBuf, bool),
    CopyPath(PathBuf),
    RevealInExplorer(PathBuf),
    ComputeAllHashes(PathBuf),
}

pub fn show_preview_panel(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    selected: Option<&FileEntry>,
    content: &PreviewContent,
) -> Option<PreviewAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let btn = egui::Button::new(
                RichText::new("»").size(14.0).color(theme.text_secondary),
            )
            .frame(false);
            if ui.add(btn).on_hover_text(lang.hide_details()).clicked() {
                action = Some(PreviewAction::Collapse);
            }
        });
    });
    if action.is_some() {
        return action;
    }

    let Some(entry) = selected else {
        ui.add_space(36.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(lang.select_hint())
                    .color(theme.text_muted)
                    .size(13.0),
            );
        });
        return None;
    };

    ui.add_space(6.0);

    // Rounded preview card at top
    let card_w = ui.available_width();
    let card_h = 185.0;
    let card_frame = Frame::new()
        .fill(theme.bg_preview_card)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12));

    card_frame.show(ui, |ui| {
        ui.set_width(card_w - 24.0);
        ui.set_height(card_h - 24.0);

        match content {
            PreviewContent::Image { texture, .. } => {
                ui.centered_and_justified(|ui| {
                    let max_size = Vec2::new(card_w - 32.0, card_h - 32.0);
                    let tex_size = texture.resolution_vec2();
                    let scale = (max_size.x / tex_size.x)
                        .min(max_size.y / tex_size.y)
                        .min(1.0);
                    ui.image((texture.id(), tex_size * scale));
                });
            }
            PreviewContent::CsvTable(rows) => {
                egui::ScrollArea::both()
                    .id_salt("preview_csv_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Grid::new("csv_preview_grid")
                            .striped(true)
                            .show(ui, |ui| {
                                for row in rows {
                                    for cell in row {
                                        ui.label(
                                            RichText::new(cell)
                                                .size(11.0)
                                                .color(theme.text_secondary),
                                        );
                                    }
                                    ui.end_row();
                                }
                            });
                    });
            }
            PreviewContent::ZipList(items) => {
                ui.label(
                    RichText::new(lang.archive_contents())
                        .size(11.5)
                        .strong()
                        .color(theme.text_primary),
                );
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt("preview_zip_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for item in items {
                            ui.label(
                                RichText::new(item)
                                    .monospace()
                                    .size(11.0)
                                    .color(theme.text_secondary),
                            );
                        }
                    });
            }
            PreviewContent::Text(snippet) => {
                egui::ScrollArea::vertical()
                    .id_salt("preview_text_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(snippet)
                                .monospace()
                                .size(11.0)
                                .color(theme.text_secondary),
                        );
                    });
            }
            PreviewContent::None => {
                ui.centered_and_justified(|ui| {
                    let (icon_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                    draw_file_kind_icon(ui.painter(), icon_rect, entry.kind, theme, 2.4);
                });
            }
        }
    });

    ui.add_space(14.0);

    // File name
    ui.label(
        RichText::new(&entry.name)
            .strong()
            .size(15.0)
            .color(theme.text_primary),
    );

    ui.add_space(12.0);

    // Key-value metadata rows
    metadata_row(ui, theme, lang.col_kind(), entry.kind.label(lang));
    ui.add_space(6.0);
    metadata_row(ui, theme, lang.col_size(), &entry.size_label);
    ui.add_space(6.0);
    metadata_row(ui, theme, lang.col_modified(), &entry.modified_label);
    if let Some(target) = &entry.symlink_target {
        ui.add_space(6.0);
        let t_str = target.to_string_lossy();
        metadata_row(
            ui,
            theme,
            if entry.is_broken_symlink { "Broken Link" } else { "Target" },
            &t_str,
        );
    }
    if let PreviewContent::Image {
        orig_width,
        orig_height,
        ..
    } = content
    {
        ui.add_space(6.0);
        let dims = format!("{orig_width} × {orig_height} px");
        metadata_row(ui, theme, lang.dimensions_label(), &dims);
    }

    ui.add_space(18.0);

    // Two action buttons: "Buka" (primary solid blue) & "Bagikan" (secondary bordered)
    let gap = 8.0;
    let btn_w = ((ui.available_width() - gap) * 0.5).max(80.0);
    let btn_h = 36.0;

    ui.horizontal(|ui| {
        let open_btn = egui::Button::new(
            RichText::new(lang.open())
                .size(13.5)
                .strong()
                .color(Color32::WHITE),
        )
        .fill(theme.accent)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(btn_w, btn_h));

        if ui.add(open_btn).clicked() {
            action = Some(PreviewAction::Open(entry.path.clone(), entry.is_dir));
        }

        let share_btn = egui::Button::new(
            RichText::new(lang.share())
                .size(13.5)
                .color(theme.text_primary),
        )
        .fill(theme.bg_app)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(btn_w, btn_h));

        let share_resp = ui.add(share_btn);
        share_resp.context_menu(|ui| {
            if ui.button(lang.copy_path()).clicked() {
                action = Some(PreviewAction::CopyPath(entry.path.clone()));
                ui.close();
            }
            if ui.button(lang.reveal_in_explorer()).clicked() {
                action = Some(PreviewAction::RevealInExplorer(entry.path.clone()));
                ui.close();
            }
        });
        if share_resp.clicked() {
            action = Some(PreviewAction::CopyPath(entry.path.clone()));
        }
    });

    if !entry.is_dir {
        ui.add_space(8.0);
        let hash_btn = egui::Button::new(
            RichText::new("Checksums (MD5 / SHA256 / BLAKE3)")
                .size(12.0)
                .color(theme.text_secondary),
        )
        .fill(theme.bg_surface)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(ui.available_width(), 30.0));
        if ui.add(hash_btn).clicked() {
            action = Some(PreviewAction::ComputeAllHashes(entry.path.clone()));
        }
    }

    action
}

fn metadata_row(ui: &mut egui::Ui, theme: &AppTheme, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).size(12.5).color(theme.text_secondary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(value).size(12.5).color(theme.text_primary));
        });
    });
}
