//! Full-width 4-tab top navigation bar and clean empty placeholder views.

#![forbid(unsafe_code)]

use crate::fonts::{
    COLOR_BRAND_RED, COLOR_BRAND_RED_SOFT, COLOR_INK, COLOR_LINE, COLOR_MUTED, COLOR_NAV_BG,
    COLOR_NAV_BORDER, COLOR_NAV_HOVER, COLOR_PANEL, COLOR_PANEL_SUB, bold_font, bold_text,
    brand_font, brand_text,
};
use crate::state::{AppTab, StudioState};
use eframe::egui::{self, Align2, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke};

pub fn draw_top_tab_bar(
    ui: &mut egui::Ui,
    state: &mut StudioState,
    logo_tex: Option<&egui::TextureHandle>,
) {
    let bar_w = ui.available_width().max(480.0);
    let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(bar_w, 52.0), Sense::hover());

    let painter = ui.painter();
    painter.rect_filled(bar_rect, 0.0, COLOR_NAV_BG);

    // Left White Brand Block (matches Chin Huei header lockup)
    let brand_w = (bar_rect.width() * 0.24).clamp(210.0, 236.0);
    let brand_rect = Rect::from_min_max(
        bar_rect.min,
        Pos2::new(bar_rect.left() + brand_w, bar_rect.bottom()),
    );
    painter.rect_filled(brand_rect, 0.0, COLOR_PANEL);

    let cy = brand_rect.center().y;
    if let Some(tex) = logo_tex {
        let logo_rect = Rect::from_min_size(
            Pos2::new(brand_rect.left() + 10.0, cy - 19.0),
            egui::vec2(38.0, 38.0),
        );
        painter.image(
            tex.id(),
            logo_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    let text_x = brand_rect.left() + 56.0;
    painter.text(
        Pos2::new(text_x, cy - 1.0),
        Align2::LEFT_BOTTOM,
        "CHIN HUEI",
        brand_font(14.5),
        COLOR_BRAND_RED,
    );
    painter.text(
        Pos2::new(text_x, cy + 2.0),
        Align2::LEFT_TOP,
        "DOOR STUDIO",
        bold_font(9.5),
        crate::fonts::COLOR_PRIMARY_DARK,
    );

    painter.vline(
        brand_rect.right() - 0.5,
        brand_rect.y_range(),
        Stroke::new(1.0, COLOR_LINE),
    );
    painter.hline(
        brand_rect.x_range(),
        brand_rect.bottom() - 1.0,
        Stroke::new(2.0, COLOR_BRAND_RED),
    );

    // Right Charcoal Navigation Strip with flush #E10009 active tab
    let nav_left = brand_rect.right();
    let nav_w = (bar_rect.right() - nav_left).max(200.0);
    let tab_count = AppTab::ALL.len();
    let seg_w = nav_w / tab_count as f32;

    for (idx, tab) in AppTab::ALL.iter().copied().enumerate() {
        let left = nav_left + idx as f32 * seg_w;
        let right = if idx + 1 == tab_count {
            bar_rect.right()
        } else {
            left + seg_w
        };
        let tab_rect = Rect::from_min_max(
            Pos2::new(left, bar_rect.top()),
            Pos2::new(right, bar_rect.bottom()),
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
        let p = ui.painter();
        if active {
            p.rect_filled(tab_rect, CornerRadius::ZERO, COLOR_BRAND_RED);
        } else if resp.hovered() {
            p.rect_filled(tab_rect, CornerRadius::ZERO, COLOR_NAV_HOVER);
        }

        if idx > 0 && !active {
            p.vline(
                tab_rect.left() + 0.5,
                (tab_rect.top() + 12.0)..=(tab_rect.bottom() - 12.0),
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
            );
        }

        let label_color = if active || resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 224)
        };
        let label_text = tab.label().to_uppercase();
        let label_galley = p.layout_no_wrap(label_text, brand_font(11.8), label_color);

        let badge_d = 20.0_f32;
        let gap = 8.0_f32;
        let total_w = badge_d + gap + label_galley.size().x;
        let start_x = (tab_rect.center().x - total_w * 0.5).max(tab_rect.left() + 8.0);
        let tab_cy = tab_rect.center().y;

        let badge_rect = Rect::from_center_size(
            Pos2::new(start_x + badge_d * 0.5, tab_cy),
            egui::vec2(badge_d, badge_d),
        );
        let (badge_bg, badge_fg) = if active {
            (Color32::WHITE, COLOR_BRAND_RED)
        } else if resp.hovered() {
            (
                Color32::from_rgba_unmultiplied(255, 255, 255, 64),
                Color32::WHITE,
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(255, 255, 255, 38),
                Color32::WHITE,
            )
        };
        p.rect_filled(badge_rect, CornerRadius::same(10), badge_bg);
        p.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            tab.step_index(),
            bold_font(11.0),
            badge_fg,
        );

        let label_pos = Pos2::new(
            start_x + badge_d + gap,
            tab_cy - label_galley.size().y * 0.5,
        );
        p.galley(label_pos, label_galley, label_color);

        if !active {
            p.hline(
                tab_rect.x_range(),
                tab_rect.bottom() - 0.75,
                Stroke::new(1.5, COLOR_NAV_BORDER),
            );
        }
    }
}

#[allow(dead_code)]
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
                        .fill(COLOR_BRAND_RED_SOFT)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(10, 3))
                        .show(ui, |ui| {
                            ui.label(
                                bold_text(format!("Tab {} / 4", tab.step_index()), 11.0)
                                    .color(COLOR_BRAND_RED),
                            );
                        });
                    ui.add_space(10.0);
                    ui.label(brand_text(tab.label().to_uppercase(), 17.5).color(COLOR_INK));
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
