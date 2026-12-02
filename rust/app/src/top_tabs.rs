//! Full-width 4-tab top navigation bar and clean empty placeholder views.

#![forbid(unsafe_code)]

use crate::fonts::{
    COLOR_BG, COLOR_INK, COLOR_LINE, COLOR_MUTED, COLOR_PANEL, COLOR_PANEL_SUB, COLOR_PRIMARY,
    COLOR_PRIMARY_DARK, COLOR_PRIMARY_SOFT, bold_font, bold_text,
};
use crate::state::{AppTab, StudioState};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke};

pub fn draw_top_tab_bar(ui: &mut egui::Ui, state: &mut StudioState) {
    let bar_w = ui.available_width().max(400.0);
    let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 48.0), Sense::hover());

    ui.painter().rect_filled(bar_rect, 0.0, COLOR_BG);

    let tab_count = AppTab::ALL.len();
    let pad_x = 10.0_f32;
    let pad_y = 6.0_f32;
    let gap_x = 8.0_f32;
    let inner_w = (bar_rect.width() - pad_x * 2.0 - gap_x * (tab_count - 1) as f32).max(200.0);
    let seg_w = inner_w / tab_count as f32;

    for (idx, tab) in AppTab::ALL.iter().copied().enumerate() {
        let left = bar_rect.left() + pad_x + idx as f32 * (seg_w + gap_x);
        let right = if idx + 1 == tab_count {
            bar_rect.right() - pad_x
        } else {
            left + seg_w
        };
        let tab_rect = Rect::from_min_max(
            Pos2::new(left, bar_rect.top() + pad_y),
            Pos2::new(right, bar_rect.bottom() - pad_y),
        );

        let resp = ui.interact(
            tab_rect,
            ui.make_persistent_id(("top_tab", idx)),
            Sense::click(),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            state.set_active_tab(tab);
        }

        let active = state.active_tab == tab;
        let (fill, stroke) = if active {
            (COLOR_PRIMARY_SOFT, Stroke::new(1.5, COLOR_PRIMARY))
        } else if resp.hovered() {
            (COLOR_PANEL, Stroke::new(1.2, COLOR_PRIMARY))
        } else {
            (
                COLOR_PANEL,
                Stroke::new(1.2, Color32::from_rgb(190, 202, 218)),
            )
        };

        let painter = ui.painter();
        painter.rect_filled(tab_rect, CornerRadius::same(7), fill);
        painter.rect_stroke(
            tab_rect,
            CornerRadius::same(7),
            stroke,
            egui::StrokeKind::Inside,
        );

        let label_font = if active {
            bold_font(13.0)
        } else {
            FontId::proportional(13.0)
        };
        let label_color = if active {
            COLOR_PRIMARY_DARK
        } else if resp.hovered() {
            COLOR_PRIMARY
        } else {
            COLOR_INK
        };
        let label_galley = painter.layout_no_wrap(tab.label().to_string(), label_font, label_color);

        let badge_d = 20.0_f32;
        let gap = 8.0_f32;
        let total_w = badge_d + gap + label_galley.size().x;
        let start_x = (tab_rect.center().x - total_w * 0.5).max(tab_rect.left() + 8.0);
        let cy = tab_rect.center().y;

        let badge_rect = Rect::from_center_size(
            Pos2::new(start_x + badge_d * 0.5, cy),
            egui::vec2(badge_d, badge_d),
        );
        let (badge_bg, badge_fg) = if active {
            (COLOR_PRIMARY, Color32::WHITE)
        } else if resp.hovered() {
            (COLOR_PRIMARY_SOFT, COLOR_PRIMARY)
        } else {
            (Color32::from_rgb(226, 232, 240), COLOR_MUTED)
        };
        painter.rect_filled(badge_rect, CornerRadius::same(10), badge_bg);
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            tab.step_index(),
            bold_font(11.0),
            badge_fg,
        );

        let label_pos = Pos2::new(start_x + badge_d + gap, cy - label_galley.size().y * 0.5);
        painter.galley(label_pos, label_galley, label_color);
    }

    ui.painter().hline(
        bar_rect.x_range(),
        bar_rect.bottom() - 0.5,
        Stroke::new(1.0, COLOR_LINE),
    );
}

pub fn draw_empty_tab_view(ui: &mut egui::Ui, tab: AppTab) {
    let avail = ui.available_size();
    let card_outer_w = (avail.x - 48.0).clamp(280.0, 540.0);
    let inner_w = (card_outer_w - 56.0).max(200.0);
    let top_pad = ((avail.y - 210.0) * 0.45).max(32.0);

    ui.add_space(top_pad);
    ui.vertical_centered(|ui| {
        egui::Frame::new()
            .fill(COLOR_PANEL)
            .stroke(Stroke::new(1.0, COLOR_LINE))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(28, 26))
            .show(ui, |ui| {
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.vertical_centered(|ui| {
                    egui::Frame::new()
                        .fill(COLOR_PRIMARY_SOFT)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(10, 3))
                        .show(ui, |ui| {
                            ui.label(
                                bold_text(format!("Tab {} / 4", tab.step_index()), 11.0)
                                    .color(COLOR_PRIMARY),
                            );
                        });
                    ui.add_space(10.0);
                    ui.label(bold_text(tab.label(), 18.0).color(COLOR_INK));
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(tab.placeholder_subtitle())
                            .size(13.0)
                            .color(COLOR_MUTED),
                    );
                    ui.add_space(16.0);
                    egui::Frame::new()
                        .fill(COLOR_PANEL_SUB)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(
                                    "Khung giao diện đã sẵn sàng — chờ thiết lập tính năng",
                                )
                                .size(11.5)
                                .color(COLOR_MUTED),
                            );
                        });
                });
            });
    });
}
