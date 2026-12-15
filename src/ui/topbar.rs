use crate::i18n::Lang;
use crate::ui::icons::{NavIcon, draw_folder_outline, draw_nav_icon};
use crate::ui::theme::AppTheme;
use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Vec2};
use std::path::{Path, PathBuf};

pub enum TopbarAction {
    Back,
    Forward,
    JumpBack(usize),
    JumpForward(usize),
    Up,
    Navigate(PathBuf),
    StartEditPath,
    CommitEditPath(String),
    CancelEditPath,
    DeepSearch(String),
    DropInto {
        sources: Vec<PathBuf>,
        target_dir: PathBuf,
    },
}

#[allow(clippy::too_many_arguments)]
pub fn show_topbar(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    current_path: &Path,
    history_back: &[PathBuf],
    history_forward: &[PathBuf],
    can_up: bool,
    editing_path: bool,
    path_input: &mut String,
    search_query: &mut String,
    focus_search: &mut bool,
    internal_drag: &mut Option<Vec<PathBuf>>,
    is_admin: bool,
) -> Option<TopbarAction> {
    let mut action = None;

    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;

        let can_back = !history_back.is_empty();
        let can_forward = !history_forward.is_empty();
        let back_resp = icon_nav_button(ui, theme, NavIcon::Back, can_back, lang.back_tip());
        if can_back {
            back_resp.context_menu(|ui| {
                for (rev_idx, p) in history_back.iter().rev().take(12).enumerate() {
                    let real_idx = history_back.len() - 1 - rev_idx;
                    let label = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(str::to_owned)
                        .unwrap_or_else(|| p.to_string_lossy().into_owned());
                    if ui.button(format!("{label}  ({})", p.display())).clicked() {
                        action = Some(TopbarAction::JumpBack(real_idx));
                        ui.close();
                    }
                }
            });
        }
        if back_resp.clicked() && can_back {
            action = Some(TopbarAction::Back);
        }

        let fwd_resp = icon_nav_button(ui, theme, NavIcon::Forward, can_forward, lang.forward_tip());
        if can_forward {
            fwd_resp.context_menu(|ui| {
                for (rev_idx, p) in history_forward.iter().rev().take(12).enumerate() {
                    let real_idx = history_forward.len() - 1 - rev_idx;
                    let label = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .map(str::to_owned)
                        .unwrap_or_else(|| p.to_string_lossy().into_owned());
                    if ui.button(format!("{label}  ({})", p.display())).clicked() {
                        action = Some(TopbarAction::JumpForward(real_idx));
                        ui.close();
                    }
                }
            });
        }
        if fwd_resp.clicked() && can_forward {
            action = Some(TopbarAction::Forward);
        }

        if icon_nav_button(ui, theme, NavIcon::Up, can_up, lang.up_tip()).clicked() && can_up {
            action = Some(TopbarAction::Up);
        }

        ui.add_space(4.0);

        let total_avail = ui.available_width();
        let admin_w = if is_admin { 58.0 } else { 0.0 };
        let search_width = (total_avail * 0.25).clamp(180.0, 260.0);
        let crumb_width = (total_avail - search_width - admin_w - 12.0).max(160.0);

        // Breadcrumb / Path pill
        let crumb_frame = Frame::new()
            .fill(theme.bg_surface)
            .stroke(Stroke::new(
                1.0,
                if editing_path { theme.accent } else { Color32::TRANSPARENT },
            ))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 6));

        use eframe::egui::Color32;
        crumb_frame.show(ui, |ui| {
            ui.set_width(crumb_width - 20.0);
            ui.set_height(22.0);
            if editing_path {
                let resp = ui.add_sized(
                    [ui.available_width(), 22.0],
                    egui::TextEdit::singleline(path_input)
                        .frame(Frame::NONE)
                        .hint_text(lang.path_placeholder()),
                );
                if !resp.has_focus() {
                    resp.request_focus();
                }
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    action = Some(TopbarAction::CommitEditPath(path_input.clone()));
                } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) || resp.lost_focus() {
                    action = Some(TopbarAction::CancelEditPath);
                }
            } else {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    draw_folder_outline(ui.painter(), icon_rect, theme.folder_outline);

                    let segments = build_breadcrumbs(current_path, lang);
                    let len = segments.len();
                    for (idx, (label, seg_path)) in segments.into_iter().enumerate() {
                        let is_last = idx + 1 == len;
                        let text_color = if is_last {
                            theme.text_primary
                        } else {
                            theme.text_secondary
                        };
                        let btn = ui.add(
                            egui::Button::new(RichText::new(label).size(13.0).color(text_color))
                                .frame(false),
                        );
                        if let Some(sources) = internal_drag.as_ref()
                            && ui.rect_contains_pointer(btn.rect)
                        {
                            ui.painter().rect_stroke(
                                btn.rect.expand(2.0),
                                CornerRadius::same(5),
                                Stroke::new(1.2, theme.accent),
                                egui::StrokeKind::Inside,
                            );
                            if ui.input(|i| i.pointer.any_released()) {
                                action = Some(TopbarAction::DropInto {
                                    sources: sources.clone(),
                                    target_dir: seg_path.clone(),
                                });
                                *internal_drag = None;
                            }
                        }
                        let seg_for_menu = seg_path.clone();
                        btn.context_menu(|ui| {
                            ui.set_min_width(160.0);
                            if let Ok(read) = std::fs::read_dir(&seg_for_menu) {
                                let mut dirs: Vec<(String, PathBuf)> = read
                                    .flatten()
                                    .filter_map(|e| {
                                        let p = e.path();
                                        p.is_dir().then(|| {
                                            (e.file_name().to_string_lossy().into_owned(), p)
                                        })
                                    })
                                    .take(20)
                                    .collect();
                                dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
                                for (name, sub) in dirs {
                                    if ui.button(name).clicked() {
                                        action = Some(TopbarAction::Navigate(sub));
                                        ui.close();
                                    }
                                }
                            }
                        });
                        if btn.clicked() {
                            action = Some(TopbarAction::Navigate(seg_path));
                        }
                        if !is_last {
                            ui.label(RichText::new("/").size(13.0).color(theme.text_muted));
                        }
                    }

                    // Click empty area in breadcrumb bar to edit raw path
                    let rem = ui.available_size();
                    if rem.x > 8.0 {
                        let (_, empty_resp) = ui.allocate_exact_size(
                            Vec2::new(rem.x, 22.0),
                            Sense::click(),
                        );
                        if empty_resp.clicked() {
                            action = Some(TopbarAction::StartEditPath);
                        }
                    }
                });
            }
        });

        // Search box ("Cari di folder ini")
        let search_frame = Frame::new()
            .fill(theme.bg_app)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 6));

        search_frame.show(ui, |ui| {
            ui.set_width(search_width - 20.0);
            ui.set_height(22.0);
            ui.horizontal_centered(|ui| {
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(15.0), Sense::hover());
                draw_nav_icon(ui.painter(), icon_rect, NavIcon::Search, theme.text_muted);

                let resp = ui.add_sized(
                    [ui.available_width(), 20.0],
                    egui::TextEdit::singleline(search_query)
                        .frame(Frame::NONE)
                        .hint_text(
                            RichText::new(lang.search_placeholder())
                                .color(theme.text_muted)
                                .size(13.0),
                        ),
                );
                if *focus_search {
                    resp.request_focus();
                    *focus_search = false;
                }
                if resp.has_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !search_query.trim().is_empty()
                {
                    action = Some(TopbarAction::DeepSearch(search_query.clone()));
                }
            });
        });

        if is_admin {
            Frame::new()
                .fill(theme.danger.linear_multiply(0.18))
                .stroke(Stroke::new(1.0, theme.danger.linear_multiply(0.55)))
                .corner_radius(CornerRadius::same(7))
                .inner_margin(Margin::symmetric(7, 4))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("ADMIN")
                            .size(10.5)
                            .strong()
                            .color(theme.danger),
                    )
                    .on_hover_text("Running elevated as Administrator");
                });
        }
    });

    action
}

fn icon_nav_button(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    kind: NavIcon,
    enabled: bool,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    if enabled && resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), theme.bg_hover);
    }
    let color = if enabled {
        theme.text_primary
    } else {
        theme.text_muted.linear_multiply(0.55)
    };
    draw_nav_icon(ui.painter(), rect, kind, color);
    resp.on_hover_text(tooltip)
}

fn build_breadcrumbs(path: &Path, lang: Lang) -> Vec<(String, PathBuf)> {
    let mut crumbs = Vec::new();
    let mut acc = PathBuf::new();

    for comp in path.components() {
        use std::path::Component;
        match comp {
            Component::Prefix(p) => {
                acc.push(p.as_os_str());
                let label = p.as_os_str().to_string_lossy().into_owned();
                crumbs.push((label, acc.clone()));
            }
            Component::RootDir => {
                acc.push(comp.as_os_str());
                if crumbs.is_empty() {
                    crumbs.push((lang.this_pc().to_owned(), acc.clone()));
                } else if let Some(last) = crumbs.last_mut() {
                    last.1 = acc.clone();
                }
            }
            Component::Normal(part) => {
                acc.push(part);
                crumbs.push((part.to_string_lossy().into_owned(), acc.clone()));
            }
            _ => {}
        }
    }

    if crumbs.is_empty() {
        crumbs.push((path.to_string_lossy().into_owned(), path.to_path_buf()));
    }
    crumbs
}
