use crate::fs_ops::FileEntry;
use crate::ui::theme::{AppTheme, pastel};
use eframe::egui::{self, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, pos2};
use std::path::PathBuf;

pub enum TreemapAction {
    Open(PathBuf, bool),
}

/// Renders a proportional slice-and-dice treemap of `visible_indices` using pastel tones.
pub fn show_treemap(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    entries: &[FileEntry],
    visible_indices: &[usize],
) -> Option<TreemapAction> {
    let mut items: Vec<&FileEntry> = visible_indices
        .iter()
        .map(|&i| &entries[i])
        .filter(|e| e.size_bytes > 0)
        .collect();
    items.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    items.truncate(48);

    if items.is_empty() {
        ui.add_space(32.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("No sized items (run Folder Sizes for directories)")
                    .color(theme.text_muted),
            );
        });
        return None;
    }

    let rect = ui.available_rect_before_wrap();
    if rect.width() < 40.0 || rect.height() < 40.0 {
        return None;
    }

    let total: u64 = items.iter().map(|e| e.size_bytes).sum();
    let mut rects = Vec::with_capacity(items.len());
    slice_and_dice(&items, total, rect, true, &mut rects);

    let tones = [
        pastel::SKY_BLUE,
        pastel::TEAL,
        pastel::PEACH,
        pastel::LAVENDER,
        pastel::PINK,
        pastel::SLATE_BLUE,
        pastel::ROSE_BROWN,
    ];

    let mut action = None;
    for (idx, (entry, r)) in items.into_iter().zip(rects).enumerate() {
        let shrunk = r.shrink(2.0);
        if shrunk.width() < 4.0 || shrunk.height() < 4.0 {
            continue;
        }
        let resp = ui.allocate_rect(shrunk, Sense::click());
        let tone = tones[idx % tones.len()];
        let fill = if resp.hovered() {
            tone.fill
        } else {
            tone.fill.linear_multiply(0.82)
        };
        ui.painter().rect_filled(shrunk, CornerRadius::same(6), fill);
        ui.painter().rect_stroke(
            shrunk,
            CornerRadius::same(6),
            Stroke::new(1.0, tone.stroke),
            StrokeKind::Inside,
        );

        if shrunk.width() > 56.0 && shrunk.height() > 26.0 {
            let label = format!("{}\n{}", entry.name, entry.size_label);
            let galley = ui.painter().layout(
                label,
                FontId::proportional(11.5),
                egui::Color32::from_rgb(0x1f, 0x24, 0x30),
                shrunk.width() - 10.0,
            );
            ui.painter().with_clip_rect(shrunk.shrink(3.0)).galley(
                pos2(shrunk.left() + 6.0, shrunk.top() + 5.0),
                galley,
                egui::Color32::from_rgb(0x1f, 0x24, 0x30),
            );
        }

        if resp.clicked() {
            action = Some(TreemapAction::Open(entry.path.clone(), entry.is_dir));
        }
        resp.on_hover_text(format!("{} — {}", entry.name, entry.size_label));
    }

    action
}

fn slice_and_dice(
    items: &[&FileEntry],
    total: u64,
    rect: Rect,
    horizontal: bool,
    out: &mut Vec<Rect>,
) {
    if items.is_empty() || total == 0 {
        return;
    }
    if items.len() == 1 {
        out.push(rect);
        return;
    }

    let half_target = total / 2;
    let mut acc = 0u64;
    let mut split = 1usize;
    for (i, item) in items.iter().enumerate() {
        acc += item.size_bytes;
        if acc >= half_target && i + 1 < items.len() {
            split = i + 1;
            break;
        }
    }

    let left_sum: u64 = items[..split].iter().map(|e| e.size_bytes).sum();
    let ratio = (left_sum as f32 / total as f32).clamp(0.05, 0.95);
    let (r1, r2) = if horizontal {
        let mid = rect.left() + rect.width() * ratio;
        (
            Rect::from_min_max(rect.min, pos2(mid, rect.bottom())),
            Rect::from_min_max(pos2(mid, rect.top()), rect.max),
        )
    } else {
        let mid = rect.top() + rect.height() * ratio;
        (
            Rect::from_min_max(rect.min, pos2(rect.right(), mid)),
            Rect::from_min_max(pos2(rect.left(), mid), rect.max),
        )
    };

    slice_and_dice(&items[..split], left_sum, r1, !horizontal, out);
    slice_and_dice(
        &items[split..],
        total.saturating_sub(left_sum),
        r2,
        !horizontal,
        out,
    );
}
