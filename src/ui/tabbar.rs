use crate::i18n::Lang;
use crate::ui::icons::{SidebarIcon, draw_folder_outline, draw_sidebar_icon};
use crate::ui::theme::AppTheme;
use eframe::egui::{self, CornerRadius, FontId, RichText, Sense, Stroke, Vec2, pos2};
use std::path::Path;

pub struct TabDescriptor<'a> {
    pub title: &'a str,
    pub is_home: bool,
    pub active: bool,
}

pub enum TabBarAction {
    Select(usize),
    Close(usize),
    NewTab,
    Duplicate(usize),
    Reorder(usize, usize),
}

/// Renders a Windows 11 Explorer-style tab strip with icon, title, close button, and '+' button.
pub fn show_tabbar(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    tabs: &[TabDescriptor<'_>],
) -> Option<TabBarAction> {
    let mut action = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;

        let window_controls_w = 108.0;
        let avail = (ui.available_width() - 36.0 - window_controls_w).max(130.0);
        let tab_w = (avail / tabs.len().max(1) as f32).clamp(120.0, 220.0);
        let tab_h = 34.0;

        let drag_id = ui.scope_id().with("tab_drag_idx");
        let mut dragging_idx: Option<usize> = ui.data(|d| d.get_temp(drag_id));
        let mut tab_rects = Vec::with_capacity(tabs.len());

        for (idx, tab) in tabs.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(tab_w, tab_h), Sense::click_and_drag());
            tab_rects.push(rect);

            if resp.drag_started_by(egui::PointerButton::Primary) {
                dragging_idx = Some(idx);
                ui.data_mut(|d| d.insert_temp(drag_id, idx));
            }

            let close_rect = egui::Rect::from_center_size(
                pos2(rect.right() - 18.0, rect.center().y),
                Vec2::splat(20.0),
            );
            let close_hovered =
                ui.rect_contains_pointer(close_rect) && resp.hovered();

            if tab.active {
                let top_rounded = CornerRadius {
                    nw: 8,
                    ne: 8,
                    sw: 0,
                    se: 0,
                };
                ui.painter().rect_filled(rect, top_rounded, theme.bg_app);
            } else if resp.hovered() {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(7), theme.bg_hover);
            }

            // Tab icon
            let icon_rect = egui::Rect::from_center_size(
                pos2(rect.left() + 18.0, rect.center().y),
                Vec2::splat(16.0),
            );
            if tab.is_home {
                draw_sidebar_icon(ui.painter(), icon_rect, SidebarIcon::Home, theme);
            } else {
                draw_folder_outline(ui.painter(), icon_rect, theme.folder_outline);
            }

            // Tab title (bold when active, matching the screenshot)
            let text_x = rect.left() + 34.0;
            let max_text_w = (close_rect.left() - text_x - 6.0).max(20.0);
            let font = if tab.active {
                FontId::proportional(12.5)
            } else {
                FontId::proportional(12.5)
            };
            let color = if tab.active {
                theme.text_primary
            } else {
                theme.text_secondary
            };
            let label = if tab.active {
                RichText::new(tab.title).strong()
            } else {
                RichText::new(tab.title)
            };
            let _ = label;
            let galley = ui
                .painter()
                .layout(tab.title.to_owned(), font, color, max_text_w);
            let text_pos = pos2(text_x, rect.center().y - galley.size().y * 0.5);
            ui.painter().galley(text_pos, galley.clone(), color);
            if tab.active {
                // Subtle faux-semibold pass matching crisp active tab title
                ui.painter()
                    .galley(pos2(text_pos.x + 0.35, text_pos.y), galley, color);
            }

            // Close ('×') button
            if close_hovered {
                ui.painter().rect_filled(
                    close_rect,
                    CornerRadius::same(5),
                    theme.bg_hover,
                );
            }
            let x_c = close_rect.center();
            let xr = 4.0;
            let x_color = if close_hovered || tab.active {
                theme.text_primary
            } else {
                theme.text_secondary
            };
            ui.painter().line_segment(
                [pos2(x_c.x - xr, x_c.y - xr), pos2(x_c.x + xr, x_c.y + xr)],
                Stroke::new(1.2, x_color),
            );
            ui.painter().line_segment(
                [pos2(x_c.x + xr, x_c.y - xr), pos2(x_c.x - xr, x_c.y + xr)],
                Stroke::new(1.2, x_color),
            );

            if resp.clicked() {
                if close_hovered {
                    action = Some(TabBarAction::Close(idx));
                } else {
                    action = Some(TabBarAction::Select(idx));
                }
            } else if resp.middle_clicked() {
                action = Some(TabBarAction::Close(idx));
            }
            resp.context_menu(|ui| {
                if ui.button("Duplicate Tab").clicked() {
                    action = Some(TabBarAction::Duplicate(idx));
                    ui.close();
                }
                if ui.button("Close Tab").clicked() {
                    action = Some(TabBarAction::Close(idx));
                    ui.close();
                }
            });
        }

        if let Some(from_idx) = dragging_idx {
            if ui.input(|i| i.pointer.primary_down()) {
                if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                    for (j, r) in tab_rects.iter().enumerate() {
                        if j != from_idx && r.contains(pos) {
                            ui.painter().line_segment(
                                [pos2(r.left(), r.top() + 4.0), pos2(r.left(), r.bottom() - 4.0)],
                                Stroke::new(2.0, theme.accent),
                            );
                        }
                    }
                }
            } else {
                if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                    for (j, r) in tab_rects.iter().enumerate() {
                        if j != from_idx && r.contains(pos) {
                            action = Some(TabBarAction::Reorder(from_idx, j));
                            break;
                        }
                    }
                }
                ui.data_mut(|d| d.remove_temp::<usize>(drag_id));
            }
        }

        // '+' New tab button
        let (plus_rect, plus_resp) =
            ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::click());
        if plus_resp.hovered() {
            ui.painter()
                .rect_filled(plus_rect, CornerRadius::same(6), theme.bg_hover);
        }
        let pc = plus_rect.center();
        let pr = 5.0;
        let p_stroke = Stroke::new(1.4, theme.text_primary);
        ui.painter()
            .line_segment([pos2(pc.x - pr, pc.y), pos2(pc.x + pr, pc.y)], p_stroke);
        ui.painter()
            .line_segment([pos2(pc.x, pc.y - pr), pos2(pc.x, pc.y + pr)], p_stroke);

        if plus_resp.on_hover_text(lang.new_tab_tip()).clicked() {
            action = Some(TabBarAction::NewTab);
        }

        // Draggable empty titlebar area + integrated window controls (Min / Max / Close)
        let drag_w = (ui.available_width() - 104.0).max(8.0);
        let (_, drag_resp) = ui.allocate_exact_size(Vec2::new(drag_w, tab_h), Sense::click_and_drag());
        if drag_resp.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag_resp.double_clicked() {
            let is_max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            // Close
            let (c_rect, c_resp) = ui.allocate_exact_size(Vec2::new(32.0, 28.0), Sense::click());
            if c_resp.hovered() {
                ui.painter().rect_filled(c_rect, CornerRadius::same(6), theme.danger);
            }
            let cc = c_rect.center();
            let c_col = if c_resp.hovered() {
                egui::Color32::WHITE
            } else {
                theme.text_secondary
            };
            ui.painter().line_segment(
                [pos2(cc.x - 4.5, cc.y - 4.5), pos2(cc.x + 4.5, cc.y + 4.5)],
                Stroke::new(1.2, c_col),
            );
            ui.painter().line_segment(
                [pos2(cc.x + 4.5, cc.y - 4.5), pos2(cc.x - 4.5, cc.y + 4.5)],
                Stroke::new(1.2, c_col),
            );
            if c_resp.clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }

            // Maximize / Restore
            let (m_rect, m_resp) = ui.allocate_exact_size(Vec2::new(32.0, 28.0), Sense::click());
            if m_resp.hovered() {
                ui.painter()
                    .rect_filled(m_rect, CornerRadius::same(6), theme.bg_hover);
            }
            let box_r = egui::Rect::from_center_size(m_rect.center(), Vec2::splat(9.0));
            ui.painter().rect_stroke(
                box_r,
                CornerRadius::same(1),
                Stroke::new(1.2, theme.text_secondary),
                egui::StrokeKind::Inside,
            );
            if m_resp.clicked() {
                let is_max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
            }

            // Minimize
            let (n_rect, n_resp) = ui.allocate_exact_size(Vec2::new(32.0, 28.0), Sense::click());
            if n_resp.hovered() {
                ui.painter()
                    .rect_filled(n_rect, CornerRadius::same(6), theme.bg_hover);
            }
            let nc = n_rect.center();
            ui.painter().line_segment(
                [pos2(nc.x - 4.5, nc.y), pos2(nc.x + 4.5, nc.y)],
                Stroke::new(1.2, theme.text_secondary),
            );
            if n_resp.clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        });
    });

    action
}

pub fn tab_title_for_path(path: &Path, home_dir: Option<&Path>) -> (String, bool) {
    if home_dir == Some(path) {
        return ("Home".to_owned(), true);
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    (name, false)
}
