//! Live Horizontal Composite Cross-Section renderer (`drawHorizontalCompositeSection`).

#![forbid(unsafe_code)]

use crate::fonts::{
    COLOR_INK, COLOR_LINE, COLOR_MINI_ACTIVE_BG, COLOR_MINI_ACTIVE_FG, COLOR_PANEL,
    COLOR_PANEL_SUB, bold_font, bold_text, draw_vertical_text,
};
use eframe::egui::{self, Align2, Color32, FontId, Margin, Pos2, Rect, Stroke};
use mn_door_model::DoorParams;

fn round1(v: f64) -> f64 {
    mn_door_model::round1(v)
}

fn fmt_dim(v: f64) -> String {
    let r = round1(v);
    if r.fract() == 0.0 {
        format!("{}", r as i64)
    } else {
        format!("{r:.1}")
    }
}

fn draw_dim_line(
    painter: &egui::Painter,
    p1: Pos2,
    p2: Pos2,
    text: &str,
    offset: f32,
    vertical: bool,
) {
    let stroke = Stroke::new(0.9, Color32::from_rgb(71, 85, 105));
    let font = bold_font(10.0);
    let fg = Color32::from_rgb(15, 23, 42);
    if !vertical {
        let dy = p1.y + offset;
        let tip = if offset >= 0.0 { 4.0 } else { -4.0 };
        painter.line_segment([p1, Pos2::new(p1.x, dy + tip)], stroke);
        painter.line_segment([p2, Pos2::new(p2.x, dy + tip)], stroke);
        painter.line_segment([Pos2::new(p1.x, dy), Pos2::new(p2.x, dy)], stroke);
        painter.text(
            Pos2::new(
                (p1.x + p2.x) * 0.5,
                dy + if offset >= 0.0 { 9.0 } else { -7.0 },
            ),
            Align2::CENTER_CENTER,
            text,
            font,
            fg,
        );
    } else {
        let dx = p1.x + offset;
        let tip = if offset >= 0.0 { 4.0 } else { -4.0 };
        painter.line_segment([p1, Pos2::new(dx + tip, p1.y)], stroke);
        painter.line_segment([p2, Pos2::new(dx + tip, p2.y)], stroke);
        painter.line_segment([Pos2::new(dx, p1.y), Pos2::new(dx, p2.y)], stroke);
        draw_vertical_text(
            painter,
            (p1.y + p2.y) * 0.5,
            dx + if offset >= 0.0 { 13.0 } else { -3.0 },
            text,
            font,
            fg,
        );
    }
}

pub fn draw_composite_section_panel(ui: &mut egui::Ui, params: &DoorParams) {
    let w = params.width.max(100.0);
    let h = params.height.max(100.0);
    let t = params.thickness.max(0.0);
    let kb = params.frame_depth.max(0.0);
    let dk = params.frame_width.max(0.0);
    let nc = params.casing_width.max(0.0);
    let hc = params.rebate_depth.max(0.0);
    let tg = params.tech_gap.max(0.0);
    let hg = params.hinge_gap.max(0.0);
    let lg = params.lock_gap.max(0.0);

    let (o_cho_w, o_cho_h) = params.opening_dims();
    let visual_o_cho_w = if params.width >= 100.0 {
        o_cho_w
    } else {
        round1(w + params.opening_deductions().0)
    };

    let panel_w = ui.available_width();
    let header_inner_w = (panel_w - 18.0).max(160.0);

    // .section-sim-header (#f1f5f9)
    let hdr_resp = egui::Frame::new()
        .fill(Color32::from_rgb(241, 245, 249))
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.set_min_width(header_inner_w);
            ui.set_max_width(header_inner_w);
            ui.horizontal(|ui| {
                ui.label(
                    bold_text("Mô Phỏng Mặt Cắt Khung Cửa Composite", 11.5)
                        .color(Color32::from_rgb(30, 41, 59)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(COLOR_MINI_ACTIVE_BG)
                        .corner_radius(10)
                        .inner_margin(Margin::symmetric(7, 1))
                        .show(ui, |ui| {
                            ui.label(
                                bold_text(
                                    format!(
                                        "Ô chờ: {} × {} | Cánh: {} × {} × {} mm",
                                        fmt_dim(o_cho_w),
                                        fmt_dim(o_cho_h),
                                        fmt_dim(w),
                                        fmt_dim(h),
                                        fmt_dim(t)
                                    ),
                                    10.5,
                                )
                                .color(COLOR_MINI_ACTIVE_FG),
                            );
                        });
                });
            });
        })
        .response;
    ui.painter().hline(
        hdr_resp.rect.x_range(),
        hdr_resp.rect.bottom(),
        Stroke::new(1.0, COLOR_LINE),
    );

    // .section-box-label (#f8fafc)
    let sub_inner_w = (panel_w - 16.0).max(160.0);
    let sub_resp = egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.set_min_width(sub_inner_w);
            ui.set_max_width(sub_inner_w);
            ui.label(
                bold_text("Mặt Cắt Ngang (Khung Bao & Nẹp Chỉ)", 10.5)
                    .color(Color32::from_rgb(71, 85, 105)),
            );
        })
        .response;
    ui.painter().hline(
        sub_resp.rect.x_range(),
        sub_resp.rect.bottom(),
        Stroke::new(1.0, Color32::from_rgb(226, 232, 240)),
    );

    let avail = ui.available_size();
    let sec_h = avail.y.clamp(92.0, 150.0);
    let desired = egui::vec2(avail.x.max(200.0), sec_h);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 0.0, COLOR_PANEL);

    let cw = rect.width() as f64;
    let ch = rect.height() as f64;
    let total_visual_w = (visual_o_cho_w + nc * 2.0).max(200.0);
    let visual_h = (kb + 40.0).max(80.0);
    let sc = ((cw - 48.0) / total_visual_w)
        .min((ch - 56.0) / visual_h)
        .clamp(0.15, 1.5);

    let cx = rect.center().x as f64;
    let cy = rect.center().y as f64 - 4.0;
    let left_outer = cx - (visual_o_cho_w * sc) * 0.5;
    let right_outer = cx + (visual_o_cho_w * sc) * 0.5;
    let jamb_top = cy - (kb * sc) * 0.5;
    let jamb_h = (kb * sc).max(12.0);
    let jamb_thick = (dk * sc).max(4.0);
    let tech_px = tg * sc;

    // Wall masonry left & right (#e2e8f0)
    let wall_fill = Color32::from_rgb(226, 232, 240);
    let wall_l_min = rect.min.x + 8.0;
    let wall_r_max = rect.max.x - 8.0;
    if left_outer as f32 > wall_l_min {
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(wall_l_min, jamb_top as f32),
                Pos2::new(left_outer as f32, (jamb_top + jamb_h) as f32),
            ),
            0.0,
            wall_fill,
        );
    }
    if (right_outer as f32) < wall_r_max {
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(right_outer as f32, jamb_top as f32),
                Pos2::new(wall_r_max, (jamb_top + jamb_h) as f32),
            ),
            0.0,
            wall_fill,
        );
    }

    // Frame jambs (#dbeafe / #1e3a8a), tech-gap foam/shims, rebate stops (#bfdbfe), L-casings (#fef3c7 / #b45309)
    if dk > 0.0 && kb > 0.0 {
        let jamb_fill = Color32::from_rgb(219, 234, 254);
        let jamb_stroke = Stroke::new(1.3, Color32::from_rgb(30, 58, 138));
        let stop_fill = Color32::from_rgb(191, 219, 254);
        let casing_fill = Color32::from_rgb(254, 243, 199);
        let casing_stroke = Stroke::new(1.1, Color32::from_rgb(180, 83, 9));
        let shim_fill = Color32::from_rgb(254, 249, 195);

        if tech_px >= 1.0 {
            let l_shim = Rect::from_min_size(
                Pos2::new(left_outer as f32, jamb_top as f32),
                egui::vec2(tech_px as f32, jamb_h as f32),
            );
            let r_shim = Rect::from_min_size(
                Pos2::new((right_outer - tech_px) as f32, jamb_top as f32),
                egui::vec2(tech_px as f32, jamb_h as f32),
            );
            painter.rect_filled(l_shim, 0.0, shim_fill);
            painter.rect_filled(r_shim, 0.0, shim_fill);
        }

        let left_jamb_x = left_outer + tech_px;
        let right_jamb_x = right_outer - tech_px - jamb_thick;
        for (idx, jx) in [left_jamb_x, right_jamb_x].into_iter().enumerate() {
            let jrect = Rect::from_min_size(
                Pos2::new(jx as f32, jamb_top as f32),
                egui::vec2(jamb_thick as f32, jamb_h as f32),
            );
            painter.rect_filled(jrect, 0.0, jamb_fill);
            painter.rect_stroke(jrect, 0.0, jamb_stroke, egui::StrokeKind::Inside);

            if hc > 0.0 {
                let stop_w = ((dk - hc) * sc * 0.55).max(2.0);
                let stop_h = (jamb_h - (t * sc).max(6.0)).max(4.0);
                let sx = if idx == 0 {
                    jx + jamb_thick - stop_w
                } else {
                    jx
                };
                let srect = Rect::from_min_size(
                    Pos2::new(sx as f32, (jamb_top + jamb_h - stop_h) as f32),
                    egui::vec2(stop_w as f32, stop_h as f32),
                );
                painter.rect_filled(srect, 0.0, stop_fill);
                painter.rect_stroke(srect, 0.0, jamb_stroke, egui::StrokeKind::Inside);
            }

            if nc > 0.0 {
                let leg = (nc * sc).clamp(5.0, 28.0);
                let nx = if idx == 0 { jx - leg } else { jx + jamb_thick };
                let top_c = Rect::from_min_size(
                    Pos2::new(nx as f32, (jamb_top - 4.0) as f32),
                    egui::vec2((leg + 4.0) as f32, 4.0),
                );
                let bot_c = Rect::from_min_size(
                    Pos2::new(nx as f32, (jamb_top + jamb_h) as f32),
                    egui::vec2((leg + 4.0) as f32, 4.0),
                );
                painter.rect_filled(top_c, 0.0, casing_fill);
                painter.rect_stroke(top_c, 0.0, casing_stroke, egui::StrokeKind::Inside);
                painter.rect_filled(bot_c, 0.0, casing_fill);
                painter.rect_stroke(bot_c, 0.0, casing_stroke, egui::StrokeKind::Inside);
            }
        }
    }

    // Door leaf positioned strictly by opening deductions (tg + dk + lg from left_outer)
    let door_px_w = w * sc;
    let door_px_t = (t * sc).max(4.0);
    let door_x = if dk > 0.0 && kb > 0.0 {
        left_outer + (tg + dk + lg) * sc
    } else if params.width >= 100.0 && (tg > 0.0 || lg > 0.0 || hg > 0.0) {
        left_outer + (tg + lg) * sc
    } else {
        cx - door_px_w * 0.5
    };
    let door_y = jamb_top + 2.0;
    let door_rect = Rect::from_min_size(
        Pos2::new(door_x as f32, door_y as f32),
        egui::vec2(door_px_w as f32, door_px_t as f32),
    );
    painter.rect_filled(door_rect, 0.0, COLOR_PANEL_SUB);
    painter.rect_stroke(
        door_rect,
        0.0,
        Stroke::new(1.5, COLOR_INK),
        egui::StrokeKind::Inside,
    );

    draw_dim_line(
        &painter,
        Pos2::new(door_x as f32, door_y as f32),
        Pos2::new((door_x + door_px_w) as f32, door_y as f32),
        &format!("Cánh: {}", fmt_dim(w)),
        -12.0,
        false,
    );
    draw_dim_line(
        &painter,
        Pos2::new(left_outer as f32, (jamb_top + jamb_h) as f32),
        Pos2::new(right_outer as f32, (jamb_top + jamb_h) as f32),
        &format!("Ô chờ: {}", fmt_dim(o_cho_w)),
        14.0,
        false,
    );
    if kb > 0.0 {
        draw_dim_line(
            &painter,
            Pos2::new((right_outer + 4.0) as f32, jamb_top as f32),
            Pos2::new((right_outer + 4.0) as f32, (jamb_top + jamb_h) as f32),
            &format!("KB {}", fmt_dim(kb)),
            10.0,
            true,
        );
    }
    let _ = FontId::proportional(10.0);
}
