use crate::fs_ops::FileKind;
use crate::ui::theme::{AppTheme, pastel};
use eframe::egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, Vec2, pos2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarIcon {
    Home,
    OneDrive,
    Downloads,
    Documents,
    Pictures,
    Music,
    Videos,
    Drive,
}

/// Draws a pastel-styled sidebar icon matching the uploaded design palette.
pub fn draw_sidebar_icon(painter: &Painter, rect: Rect, icon: SidebarIcon, theme: &AppTheme) {
    let c = rect.center();
    let s = rect.width().min(rect.height());

    match icon {
        SidebarIcon::Home => {
            let tone = pastel::PEACH;
            let roof = [
                pos2(c.x, c.y - s * 0.36),
                pos2(c.x + s * 0.38, c.y - s * 0.02),
                pos2(c.x - s * 0.38, c.y - s * 0.02),
            ];
            let body = Rect::from_center_size(
                pos2(c.x, c.y + s * 0.14),
                Vec2::new(s * 0.56, s * 0.42),
            );
            painter.rect_filled(body, CornerRadius::same(2), tone.fill);
            painter.rect_stroke(body, CornerRadius::same(2), Stroke::new(1.3, tone.stroke), eframe::egui::StrokeKind::Inside);
            painter.add(eframe::egui::Shape::convex_polygon(
                roof.to_vec(),
                tone.fill,
                Stroke::new(1.3, tone.stroke),
            ));
        }
        SidebarIcon::Pictures => {
            let tone = pastel::TEAL;
            let box_rect = Rect::from_center_size(c, Vec2::splat(s * 0.78));
            painter.rect_filled(box_rect, CornerRadius::same(3), tone.fill);
            painter.rect_stroke(box_rect, CornerRadius::same(3), Stroke::new(1.3, tone.stroke), eframe::egui::StrokeKind::Inside);
            painter.circle_filled(
                pos2(box_rect.left() + s * 0.22, box_rect.top() + s * 0.24),
                s * 0.08,
                tone.stroke,
            );
            let hill = [
                pos2(box_rect.left() + 2.0, box_rect.bottom() - 2.0),
                pos2(c.x - s * 0.05, c.y + s * 0.04),
                pos2(c.x + s * 0.10, c.y + s * 0.16),
                pos2(c.x + s * 0.24, c.y - s * 0.02),
                pos2(box_rect.right() - 2.0, box_rect.bottom() - 2.0),
            ];
            painter.add(eframe::egui::Shape::line(hill.to_vec(), Stroke::new(1.3, tone.stroke)));
        }
        SidebarIcon::OneDrive => {
            let tone = pastel::SKY_BLUE;
            painter.circle_filled(pos2(c.x - s * 0.12, c.y + s * 0.02), s * 0.21, tone.fill);
            painter.circle_filled(pos2(c.x + s * 0.12, c.y + s * 0.06), s * 0.18, tone.fill);
            painter.circle_filled(pos2(c.x, c.y - s * 0.08), s * 0.20, tone.fill);
            let base = Rect::from_min_max(
                pos2(c.x - s * 0.30, c.y),
                pos2(c.x + s * 0.30, c.y + s * 0.24),
            );
            painter.rect_filled(base, CornerRadius::same(5), tone.fill);
            painter.rect_stroke(base, CornerRadius::same(5), Stroke::new(1.3, tone.stroke), eframe::egui::StrokeKind::Inside);
        }
        SidebarIcon::Downloads => {
            let tone = pastel::TEAL;
            let badge = Rect::from_center_size(c, Vec2::splat(s * 0.78));
            painter.rect_filled(badge, CornerRadius::same(4), tone.fill);
            painter.rect_stroke(badge, CornerRadius::same(4), Stroke::new(1.3, tone.stroke), eframe::egui::StrokeKind::Inside);
            painter.line_segment(
                [pos2(c.x, c.y - s * 0.20), pos2(c.x, c.y + s * 0.16)],
                Stroke::new(1.6, tone.stroke),
            );
            painter.line_segment(
                [pos2(c.x - s * 0.15, c.y + s * 0.02), pos2(c.x, c.y + s * 0.17)],
                Stroke::new(1.6, tone.stroke),
            );
            painter.line_segment(
                [pos2(c.x + s * 0.15, c.y + s * 0.02), pos2(c.x, c.y + s * 0.17)],
                Stroke::new(1.6, tone.stroke),
            );
        }
        SidebarIcon::Documents => {
            let tone = pastel::SLATE_BLUE;
            let doc = Rect::from_center_size(c, Vec2::new(s * 0.64, s * 0.78));
            painter.rect_filled(doc, CornerRadius::same(3), tone.fill);
            painter.rect_stroke(doc, CornerRadius::same(3), Stroke::new(1.3, tone.stroke), eframe::egui::StrokeKind::Inside);
            for dy in [-0.14, 0.0, 0.14] {
                painter.line_segment(
                    [pos2(c.x - s * 0.16, c.y + s * dy), pos2(c.x + s * 0.16, c.y + s * dy)],
                    Stroke::new(1.3, Color32::WHITE),
                );
            }
        }
        SidebarIcon::Music => {
            let tone = pastel::PINK;
            painter.circle_filled(c, s * 0.39, tone.fill);
            painter.circle_stroke(c, s * 0.39, Stroke::new(1.3, tone.stroke));
            painter.circle_filled(pos2(c.x - s * 0.06, c.y + s * 0.13), s * 0.08, tone.stroke);
            painter.line_segment(
                [pos2(c.x + s * 0.02, c.y + s * 0.13), pos2(c.x + s * 0.02, c.y - s * 0.15)],
                Stroke::new(1.5, tone.stroke),
            );
            painter.line_segment(
                [pos2(c.x + s * 0.02, c.y - s * 0.15), pos2(c.x + s * 0.16, c.y - s * 0.09)],
                Stroke::new(1.5, tone.stroke),
            );
        }
        SidebarIcon::Videos => {
            let tone = pastel::LAVENDER;
            let box_rect = Rect::from_center_size(c, Vec2::new(s * 0.80, s * 0.66));
            painter.rect_filled(box_rect, CornerRadius::same(3), tone.fill);
            painter.rect_stroke(box_rect, CornerRadius::same(3), Stroke::new(1.3, tone.stroke), eframe::egui::StrokeKind::Inside);
            let tri = [
                pos2(c.x - s * 0.08, c.y - s * 0.13),
                pos2(c.x + s * 0.15, c.y),
                pos2(c.x - s * 0.08, c.y + s * 0.13),
            ];
            painter.add(eframe::egui::Shape::convex_polygon(
                tri.to_vec(),
                tone.stroke,
                Stroke::NONE,
            ));
        }
        SidebarIcon::Drive => {
            let box_rect = Rect::from_center_size(c, Vec2::new(s * 0.80, s * 0.56));
            painter.rect_stroke(
                box_rect,
                CornerRadius::same(3),
                Stroke::new(1.3, theme.folder_outline),
                eframe::egui::StrokeKind::Inside,
            );
            painter.circle_filled(
                pos2(box_rect.right() - s * 0.16, c.y + s * 0.05),
                1.5,
                theme.folder_outline,
            );
        }
    }
}

/// Draws a subtle pin icon on the right side of pinned sidebar items.
pub fn draw_pin_icon(painter: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let head = Rect::from_center_size(pos2(c.x, c.y - s * 0.14), Vec2::new(s * 0.42, s * 0.24));
    painter.rect_stroke(head, CornerRadius::same(1), Stroke::new(1.0, color), eframe::egui::StrokeKind::Inside);
    painter.line_segment(
        [pos2(c.x - s * 0.28, c.y + s * 0.04), pos2(c.x + s * 0.28, c.y + s * 0.04)],
        Stroke::new(1.0, color),
    );
    painter.line_segment(
        [pos2(c.x, c.y + s * 0.04), pos2(c.x, c.y + s * 0.36)],
        Stroke::new(1.0, color),
    );
}

/// Draws a solid pastel-filled folder icon (used in the Home dashboard cards & recent list).
pub fn draw_pastel_folder(painter: &Painter, rect: Rect, tone: crate::ui::theme::PastelTone) {
    let c = rect.center();
    let w = rect.width() * 0.84;
    let h = rect.height() * 0.68;
    let left = c.x - w * 0.5;
    let top = c.y - h * 0.5;
    let tab_w = w * 0.42;
    let tab_h = h * 0.20;

    let tab = Rect::from_min_max(pos2(left, top), pos2(left + tab_w, top + tab_h + 2.0));
    painter.rect_filled(tab, CornerRadius::same(2), tone.stroke);

    let body = Rect::from_min_max(pos2(left, top + tab_h), pos2(left + w, top + h));
    painter.rect_filled(body, CornerRadius::same(3), tone.fill);
    painter.rect_stroke(
        body,
        CornerRadius::same(3),
        Stroke::new(1.0, tone.stroke.linear_multiply(0.8)),
        eframe::egui::StrokeKind::Inside,
    );
}

/// Draws a crisp outline folder icon matching the central file list & breadcrumb bar.
pub fn draw_folder_outline(painter: &Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let w = rect.width() * 0.82;
    let h = rect.height() * 0.66;
    let left = c.x - w * 0.5;
    let top = c.y - h * 0.5;
    let tab_w = w * 0.40;
    let tab_h = h * 0.22;

    let pts = vec![
        pos2(left, top + 2.0),
        pos2(left + tab_w, top + 2.0),
        pos2(left + tab_w + 3.0, top + tab_h + 2.0),
        pos2(left + w, top + tab_h + 2.0),
        pos2(left + w, top + h),
        pos2(left, top + h),
        pos2(left, top + 2.0),
    ];
    painter.add(eframe::egui::Shape::line(pts, Stroke::new(1.4, color)));
}

/// Draws a file or folder icon (scaled cleanly for both 18px list rows and 64px preview cards).
pub fn draw_file_kind_icon(
    painter: &Painter,
    rect: Rect,
    kind: FileKind,
    theme: &AppTheme,
    stroke_width: f32,
) {
    if kind == FileKind::Folder {
        let c = rect.center();
        let w = rect.width() * 0.80;
        let h = rect.height() * 0.66;
        let left = c.x - w * 0.5;
        let top = c.y - h * 0.5;
        let tab_w = w * 0.40;
        let tab_h = h * 0.22;
        let pts = vec![
            pos2(left, top),
            pos2(left + tab_w, top),
            pos2(left + tab_w + w * 0.08, top + tab_h),
            pos2(left + w, top + tab_h),
            pos2(left + w, top + h),
            pos2(left, top + h),
            pos2(left, top),
        ];
        painter.add(eframe::egui::Shape::line(
            pts,
            Stroke::new(stroke_width, theme.folder_outline),
        ));
        return;
    }

    let c = rect.center();
    let w = rect.width() * 0.62;
    let h = rect.height() * 0.78;
    let left = c.x - w * 0.5;
    let right = c.x + w * 0.5;
    let top = c.y - h * 0.5;
    let bottom = c.y + h * 0.5;
    let fold = w * 0.30;

    let (fill, stroke_col) = match kind {
        FileKind::Pdf => (Some(pastel::PINK.fill), pastel::PINK.stroke),
        FileKind::Spreadsheet => (Some(pastel::TEAL.fill), pastel::TEAL.stroke),
        FileKind::Presentation => (Some(pastel::PEACH.fill), pastel::PEACH.stroke),
        FileKind::Text => (Some(pastel::SKY_BLUE.fill), pastel::SKY_BLUE.stroke),
        FileKind::Document => (Some(pastel::SLATE_BLUE.fill), pastel::SLATE_BLUE.stroke),
        FileKind::Archive => (Some(pastel::ROSE_BROWN.fill), pastel::ROSE_BROWN.stroke),
        FileKind::Image => (Some(pastel::TEAL.fill), pastel::TEAL.stroke),
        FileKind::Audio => (Some(pastel::PINK.fill), pastel::PINK.stroke),
        FileKind::Video => (Some(pastel::LAVENDER.fill), pastel::LAVENDER.stroke),
        _ => (None, theme.text_secondary),
    };

    let poly = vec![
        pos2(left, top),
        pos2(right - fold, top),
        pos2(right, top + fold),
        pos2(right, bottom),
        pos2(left, bottom),
    ];
    if let Some(f) = fill {
        painter.add(eframe::egui::Shape::convex_polygon(
            poly.clone(),
            f.linear_multiply(0.85),
            Stroke::NONE,
        ));
    }
    let mut outline = poly;
    outline.push(pos2(left, top));
    painter.add(eframe::egui::Shape::line(
        outline,
        Stroke::new(stroke_width, stroke_col),
    ));
    // Folded corner detail
    painter.add(eframe::egui::Shape::line(
        vec![
            pos2(right - fold, top),
            pos2(right - fold, top + fold),
            pos2(right, top + fold),
        ],
        Stroke::new(stroke_width * 0.9, stroke_col),
    ));
}

#[derive(Debug, Clone, Copy)]
pub enum NavIcon {
    Back,
    Forward,
    Up,
    Search,
}

pub fn draw_nav_icon(painter: &Painter, rect: Rect, kind: NavIcon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.36;
    let stroke = Stroke::new(1.5, color);
    match kind {
        NavIcon::Back => {
            painter.add(eframe::egui::Shape::line(
                vec![
                    pos2(c.x + s * 0.4, c.y - s * 0.8),
                    pos2(c.x - s * 0.5, c.y),
                    pos2(c.x + s * 0.4, c.y + s * 0.8),
                ],
                stroke,
            ));
        }
        NavIcon::Forward => {
            painter.add(eframe::egui::Shape::line(
                vec![
                    pos2(c.x - s * 0.4, c.y - s * 0.8),
                    pos2(c.x + s * 0.5, c.y),
                    pos2(c.x - s * 0.4, c.y + s * 0.8),
                ],
                stroke,
            ));
        }
        NavIcon::Up => {
            painter.line_segment([pos2(c.x, c.y + s * 0.9), pos2(c.x, c.y - s * 0.8)], stroke);
            painter.add(eframe::egui::Shape::line(
                vec![
                    pos2(c.x - s * 0.7, c.y - s * 0.1),
                    pos2(c.x, c.y - s * 0.85),
                    pos2(c.x + s * 0.7, c.y - s * 0.1),
                ],
                stroke,
            ));
        }
        NavIcon::Search => {
            let center = Pos2::new(c.x - s * 0.18, c.y - s * 0.18);
            painter.circle_stroke(center, s * 0.65, stroke);
            painter.line_segment(
                [
                    pos2(center.x + s * 0.45, center.y + s * 0.45),
                    pos2(c.x + s * 0.95, c.y + s * 0.95),
                ],
                stroke,
            );
        }
    }
}
