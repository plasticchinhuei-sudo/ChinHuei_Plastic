//! Left Template Library Pane & Right 6-Tab Parameters / Variables / Guides / CNC Pane.
//! 1:1 visual and functional parity with plugin `door_studio.html` & `door_studio.css`.

#![forbid(unsafe_code)]

use crate::fonts::{
    COLOR_DANGER, COLOR_INK, COLOR_LINE, COLOR_LINE_DARK, COLOR_MUTED, COLOR_PANEL,
    COLOR_PANEL_SUB, COLOR_PRIMARY, COLOR_PRIMARY_BORDER, COLOR_PRIMARY_DARK, COLOR_PRIMARY_SOFT,
    COLOR_SOFT_2, bold_font, bold_text, draw_del_x_button, draw_eye_button, mn_primary_button,
    mn_secondary_button,
};
use crate::state::{RightTab, StudioState, compute_assigned_contour_groups, job_color, job_label};
use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Stroke};
use mn_door_model::{
    DoorTemplate, DoorVariable, Guide, extract_shape_depth, extract_shape_tool, round1,
    shape_group_key,
};
use mn_formula_rs::port::compute_arc_geometry_typed;
use std::collections::{BTreeMap, HashMap};

fn draw_dot_accent(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

fn draw_acc_arrow(ui: &mut egui::Ui, is_open: bool, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    let c = rect.center();
    let pts = if is_open {
        vec![
            Pos2::new(c.x - 4.0, c.y - 2.5),
            Pos2::new(c.x + 4.0, c.y - 2.5),
            Pos2::new(c.x, c.y + 3.5),
        ]
    } else {
        vec![
            Pos2::new(c.x - 2.5, c.y - 4.0),
            Pos2::new(c.x + 3.5, c.y),
            Pos2::new(c.x - 2.5, c.y + 4.0),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn draw_pane_header(ui: &mut egui::Ui, pane_w: f32, title: &str, badge: Option<&str>) {
    let inner_w = (pane_w - 20.0).max(120.0);
    let resp = egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.horizontal(|ui| {
                draw_dot_accent(ui, COLOR_PRIMARY);
                ui.label(bold_text(title, 12.5).color(COLOR_INK));
                if let Some(badge_text) = badge {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(COLOR_PRIMARY_SOFT)
                            .corner_radius(10)
                            .inner_margin(Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.label(bold_text(badge_text, 11.0).color(COLOR_PRIMARY));
                            });
                    });
                }
            });
        })
        .response;
    ui.painter().hline(
        resp.rect.x_range(),
        resp.rect.bottom(),
        Stroke::new(1.0, COLOR_LINE),
    );
}

fn fmt_num_clean(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    if (v - v.round()).abs() < 1e-6 {
        return format!("{}", v.round() as i64);
    }
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn mn_num_box(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    width: f32,
    val: &mut f64,
    step: f64,
    range: std::ops::RangeInclusive<f64>,
) -> bool {
    let mut changed = false;
    let id = ui.make_persistent_id(id_salt);
    let is_focused = ui.memory(|m| m.has_focus(id));
    let mut buf = if is_focused {
        ui.data(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| fmt_num_clean(*val))
    } else {
        fmt_num_clean(*val)
    };

    let resp = ui.add(
        egui::TextEdit::singleline(&mut buf)
            .id(id)
            .align(egui::Align2::CENTER_CENTER)
            .desired_width((width - 2.0).max(24.0)),
    );

    if resp.gained_focus() {
        ui.data_mut(|d| d.insert_temp(id, buf.clone()));
    }

    if resp.changed() {
        ui.data_mut(|d| d.insert_temp(id, buf.clone()));
        if let Ok(parsed) = buf.trim().replace(',', ".").parse::<f64>()
            && parsed.is_finite()
            && range.contains(&parsed)
            && (parsed - *val).abs() > 1e-9
        {
            *val = parsed;
            changed = true;
        }
    }

    if resp.has_focus() {
        let delta = ui.input(|i| {
            if i.key_pressed(egui::Key::ArrowUp) {
                step
            } else if i.key_pressed(egui::Key::ArrowDown) {
                -step
            } else {
                0.0
            }
        });
        if delta != 0.0 {
            let next = ((*val + delta) * 100.0).round() / 100.0;
            let clamped = next.clamp(*range.start(), *range.end());
            if (clamped - *val).abs() > 1e-9 {
                *val = clamped;
                changed = true;
            }
            ui.data_mut(|d| d.insert_temp(id, fmt_num_clean(clamped)));
        }
    }

    if resp.lost_focus() {
        if let Ok(parsed) = buf.trim().replace(',', ".").parse::<f64>()
            && parsed.is_finite()
        {
            let clamped = parsed.clamp(*range.start(), *range.end());
            if (clamped - *val).abs() > 1e-9 {
                *val = clamped;
                changed = true;
            }
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }

    changed
}

fn mn_var_name_box(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    width: f32,
    name: &mut String,
    symbol: &str,
    right_aligned: bool,
) {
    let id = ui.make_persistent_id(id_salt);
    let orig_id = id.with("orig");
    let hov_id = id.with("hov");
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    let was_hovered = ui.data(|d| d.get_temp::<bool>(hov_id)).unwrap_or(false);

    let (fill, stroke) = if !right_aligned {
        let sc = if focused {
            COLOR_PRIMARY
        } else if was_hovered {
            Color32::from_rgb(148, 163, 184)
        } else {
            Color32::from_rgb(203, 213, 225)
        };
        (Color32::WHITE, Stroke::new(1.0, sc))
    } else if focused {
        (Color32::WHITE, Stroke::new(1.0, COLOR_PRIMARY))
    } else if was_hovered {
        (
            Color32::WHITE,
            Stroke::new(1.0, Color32::from_rgb(203, 213, 225)),
        )
    } else {
        (Color32::TRANSPARENT, Stroke::NONE)
    };

    let inner_w = (width - 10.0).max(36.0);
    let te_resp = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(4)
        .inner_margin(Margin::symmetric(5, 3))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            let align = if right_aligned {
                egui::Align2::RIGHT_CENTER
            } else {
                egui::Align2::LEFT_CENTER
            };
            let mut te = egui::TextEdit::singleline(name)
                .id(id)
                .frame(egui::Frame::NONE)
                .margin(Margin::ZERO)
                .align(align)
                .desired_width(inner_w);
            if right_aligned {
                te = te
                    .font(bold_font(11.5))
                    .text_color(Color32::from_rgb(30, 41, 59));
            } else {
                te = te.font(FontId::proportional(11.5)).text_color(COLOR_INK);
            }
            ui.add_sized([inner_w, 18.0], te)
        })
        .inner;

    ui.data_mut(|d| d.insert_temp(hov_id, te_resp.hovered()));

    if te_resp.gained_focus() {
        ui.data_mut(|d| d.insert_temp(orig_id, name.clone()));
    }
    if te_resp.lost_focus() {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            let prev = ui
                .data(|d| d.get_temp::<String>(orig_id))
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| symbol.to_string());
            *name = prev;
        } else if trimmed != *name {
            *name = trimmed;
        }
    }

    let tip = if right_aligned {
        format!("Click để đổi tên hiển thị (mã biến cố định: {symbol})")
    } else {
        format!("Tên hiển thị (mã biến cố định: {symbol})")
    };
    te_resp.on_hover_text(tip);
}

fn draw_mini_add_btn(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let (fill, border, fg) = if active {
        (COLOR_PRIMARY, COLOR_PRIMARY_DARK, Color32::WHITE)
    } else {
        (COLOR_PANEL, COLOR_PRIMARY, COLOR_PRIMARY_DARK)
    };
    let btn = egui::Button::new(bold_text(label, 10.5).color(fg))
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(3))
        .min_size(egui::vec2(0.0, 21.0));
    ui.add(btn)
}

fn draw_template_thumbnail(ui: &mut egui::Ui, tpl: &DoorTemplate) {
    draw_template_thumbnail_sized(ui, tpl, egui::vec2(38.0, 52.0));
}

pub(crate) fn draw_template_thumbnail_sized(
    ui: &mut egui::Ui,
    tpl: &DoorTemplate,
    size: egui::Vec2,
) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, COLOR_PANEL_SUB);
    painter.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0, Color32::from_rgb(203, 213, 225)),
        egui::StrokeKind::Inside,
    );

    let w = tpl.params.width.max(100.0) as f32;
    let h = tpl.params.height.max(100.0) as f32;
    let pad = 4.0;
    let sc = ((rect.width() - pad * 2.0) / w).min((rect.height() - pad * 2.0) / h);
    let dw = w * sc;
    let dh = h * sc;
    let ox = rect.center().x - dw * 0.5;
    let oy = rect.center().y + dh * 0.5;

    let map_pt =
        |wx: f64, wy: f64| -> Pos2 { Pos2::new(ox + (wx as f32) * sc, oy - (wy as f32) * sc) };

    let door_r = Rect::from_min_max(map_pt(0.0, h as f64), map_pt(w as f64, 0.0));
    painter.rect_filled(door_r, 0.0, COLOR_PANEL);
    painter.rect_stroke(
        door_r,
        0.0,
        Stroke::new(1.0, COLOR_INK),
        egui::StrokeKind::Inside,
    );

    for s in &tpl.shapes {
        let stroke = Stroke::new(1.0, job_color(s.job.as_deref()));
        match s.shape_type.as_str() {
            "line" => {
                painter.line_segment(
                    [
                        map_pt(s.x1.unwrap_or(0.0), s.y1.unwrap_or(0.0)),
                        map_pt(s.x2.unwrap_or(0.0), s.y2.unwrap_or(0.0)),
                    ],
                    stroke,
                );
            }
            "rect" => {
                let x = s.x.unwrap_or(0.0);
                let y = s.y.unwrap_or(0.0);
                let rw = s.w.unwrap_or(0.0);
                let rh = s.h.unwrap_or(0.0);
                let r = Rect::from_two_pos(map_pt(x, y), map_pt(x + rw, y + rh));
                painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Inside);
            }
            "circle" => {
                let c = map_pt(s.cx.unwrap_or(0.0), s.cy.unwrap_or(0.0));
                let r = (s.r.unwrap_or(0.0) as f32) * sc;
                painter.circle_stroke(c, r.max(1.0), stroke);
            }
            "arc" => {
                let x1 = s.x1.unwrap_or(0.0);
                let y1 = s.y1.unwrap_or(0.0);
                let x2 = s.x2.unwrap_or(0.0);
                let y2 = s.y2.unwrap_or(0.0);
                if let Some(g) = compute_arc_geometry_typed(x1, y1, x2, y2, s.bulge.unwrap_or(0.0))
                {
                    painter.line_segment([map_pt(x1, y1), map_pt(g.mid_x, g.mid_y)], stroke);
                    painter.line_segment([map_pt(g.mid_x, g.mid_y), map_pt(x2, y2)], stroke);
                } else {
                    painter.line_segment([map_pt(x1, y1), map_pt(x2, y2)], stroke);
                }
            }
            _ => {}
        }
    }
}

pub fn draw_left_panel(ui: &mut egui::Ui, st: &mut StudioState) {
    let pane_w = ui.available_width();
    let count_badge = format!("{} mẫu", st.templates.len());
    draw_pane_header(ui, pane_w, "Mẫu Cửa Composite", Some(&count_badge));

    let inner_w = (pane_w - 18.0).max(150.0);
    let actions_resp = egui::Frame::new()
        .inner_margin(Margin {
            left: 9,
            right: 9,
            top: 7,
            bottom: 7,
        })
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);

            let gap = 6.0;
            let col3 = ((inner_w - gap * 2.0) / 3.0).floor().max(48.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if ui
                    .add(mn_secondary_button("+ Mới", 11.5).min_size(egui::vec2(col3, 26.0)))
                    .clicked()
                {
                    st.new_template();
                }
                if ui
                    .add(mn_secondary_button("Nhập JSON", 11.5).min_size(egui::vec2(col3, 26.0)))
                    .clicked()
                {
                    st.import_json_dialog();
                }
                if ui
                    .add(mn_primary_button("Lưu mẫu", 11.5).min_size(egui::vec2(col3, 26.0)))
                    .clicked()
                {
                    st.save_current_template();
                }
            });

            ui.add_space(5.0);
            let col2 = ((inner_w - gap) / 2.0).floor().max(70.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if ui
                    .add(mn_secondary_button("Xuất JSON", 11.5).min_size(egui::vec2(col2, 26.0)))
                    .clicked()
                {
                    st.export_json_dialog();
                }
                if ui
                    .add(mn_secondary_button("Nhập CAD", 11.5).min_size(egui::vec2(col2, 26.0)))
                    .on_hover_text("Nhập file AutoCAD (.dxf) phân tích thành mẫu cánh")
                    .clicked()
                {
                    st.import_dxf_dialog();
                }
            });

            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut st.search_query)
                    .hint_text("Tìm mẫu cửa Composite...")
                    .desired_width((inner_w - 12.0).max(60.0)),
            );
        })
        .response;
    ui.painter().hline(
        actions_resp.rect.x_range(),
        actions_resp.rect.bottom(),
        Stroke::new(1.0, COLOR_LINE),
    );

    let query = st.search_query.trim().to_lowercase();
    let mut clicked_idx: Option<usize> = None;
    let mut delete_id: Option<String> = None;

    let list_avail_h = (ui.available_height() - 16.0).max(120.0);
    egui::Frame::new()
        .inner_margin(Margin {
            left: 7,
            right: 7,
            top: 6,
            bottom: 10,
        })
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(COLOR_PANEL_SUB)
                .stroke(Stroke::new(1.0, COLOR_LINE_DARK))
                .corner_radius(6)
                .inner_margin(Margin::symmetric(6, 6))
                .show(ui, |ui| {
                    let scroll_h = (list_avail_h - 12.0).max(100.0);
                    egui::ScrollArea::vertical()
                        .id_salt("tpl_scroll")
                        .max_height(scroll_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let card_w = (ui.available_width() - 8.0).max(140.0);
                            for (idx, tpl) in st.templates.iter().enumerate() {
                                if !query.is_empty()
                                    && !tpl.name.to_lowercase().contains(&query)
                                    && !tpl.params.note.to_lowercase().contains(&query)
                                {
                                    continue;
                                }
                                let is_active = tpl.id == st.active_id;
                                let bg = if is_active {
                                    COLOR_PRIMARY_SOFT
                                } else {
                                    COLOR_PANEL
                                };
                                let (border, border_w) = if is_active {
                                    (COLOR_PRIMARY, 1.5)
                                } else {
                                    (COLOR_LINE, 1.0)
                                };
                                let is_user = st.user_ids.contains(&tpl.id);
                                let content_w = (card_w - 16.0).max(120.0);

                                let resp = egui::Frame::new()
                                    .fill(bg)
                                    .stroke(Stroke::new(border_w, border))
                                    .corner_radius(6)
                                    .inner_margin(Margin::symmetric(8, 6))
                                    .show(ui, |ui| {
                                        ui.set_min_width(content_w);
                                        ui.set_max_width(content_w);
                                        ui.horizontal(|ui| {
                                            draw_template_thumbnail(ui, tpl);
                                            let del_w = if is_user { 24.0 } else { 0.0 };
                                            let text_w =
                                                (content_w - 38.0 - 8.0 - del_w).max(60.0);
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(text_w, 48.0),
                                                egui::Layout::top_down(egui::Align::Min),
                                                |ui| {
                                                    ui.set_max_width(text_w);
                                                    ui.add_space(5.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            bold_text(&tpl.name, 12.0)
                                                                .color(COLOR_INK),
                                                        )
                                                        .truncate(),
                                                    );
                                                    ui.add_space(2.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            egui::RichText::new(format!(
                                                                "{}×{} | KB {}",
                                                                tpl.params.width.round() as i64,
                                                                tpl.params.height.round() as i64,
                                                                tpl.params.frame_depth.round()
                                                                    as i64
                                                            ))
                                                            .size(10.5)
                                                            .color(COLOR_MUTED),
                                                        )
                                                        .truncate(),
                                                    );
                                                },
                                            );
                                            if is_user {
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        if ui
                                                            .small_button(
                                                                egui::RichText::new("×")
                                                                    .color(COLOR_DANGER),
                                                            )
                                                            .clicked()
                                                        {
                                                            delete_id = Some(tpl.id.clone());
                                                        }
                                                    },
                                                );
                                            }
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click());

                                if resp.clicked() {
                                    clicked_idx = Some(idx);
                                }
                                ui.add_space(5.0);
                            }
                        });
                });
        });

    if let Some(id) = delete_id {
        st.delete_template(&id);
    } else if let Some(idx) = clicked_idx {
        st.select_template(idx);
    }
}

pub fn draw_right_panel(ui: &mut egui::Ui, st: &mut StudioState) -> bool {
    draw_right_panel_with_action(
        ui,
        st,
        "Thêm Cánh",
        "Thêm cánh hiện tại vào hàng đợi Nesting & Gcode",
    )
}

pub fn draw_right_panel_with_action(
    ui: &mut egui::Ui,
    st: &mut StudioState,
    action_label: &str,
    action_hover: &str,
) -> bool {
    let mut add_door_clicked = false;
    let pane_w = ui.available_width();
    draw_pane_header(ui, pane_w, "Thông Số Cửa Composite", None);
    ui.spacing_mut().item_spacing.y = 0.0;

    let avail_h = ui.available_height();
    let footer_total_h = 88.0;
    let scroll_h = (avail_h - footer_total_h - 12.0).max(120.0);

    let mut next_hl_guide: Option<String> = None;
    let mut next_hl_shape: Option<String> = None;

    egui::Frame::new()
        .inner_margin(Margin::symmetric(9, 6))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("right_params_scroll")
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let card_w = (ui.available_width() - 8.0).max(160.0);

                    // 1. Thông Số Chung
                    let sum_dims = format!(
                        "{}×{}×{}",
                        st.working.params.width.round() as i64,
                        st.working.params.height.round() as i64,
                        st.working.params.thickness.round() as i64
                    );
                    if accordion_section(
                        ui,
                        card_w,
                        st.right_tab == RightTab::Dims,
                        "Thông Số Chung",
                        &sum_dims,
                        |ui, bw| {
                            ui.label(
                                egui::RichText::new("Tên Cửa")
                                    .size(10.5)
                                    .color(COLOR_MUTED),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut st.working.name).desired_width(bw),
                            );
                            ui.add_space(5.0);

                            let col3 = ((bw - 10.0) / 3.0).floor().max(46.0);
                            let mut changed = false;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Rộng (w)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    changed |= mn_num_box(
                                        ui,
                                        "num_w",
                                        col3,
                                        &mut st.working.params.width,
                                        1.0,
                                        100.0..=3000.0,
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Cao (h)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    changed |= mn_num_box(
                                        ui,
                                        "num_h",
                                        col3,
                                        &mut st.working.params.height,
                                        1.0,
                                        100.0..=3000.0,
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Dày (t)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    changed |= mn_num_box(
                                        ui,
                                        "num_t",
                                        col3,
                                        &mut st.working.params.thickness,
                                        0.5,
                                        0.0..=120.0,
                                    );
                                });
                            });
                            if changed {
                                st.apply_formulas();
                            }

                            ui.add_space(4.0);
                            let mut mark_enabled = !st.working.params.mark_lock_edge_disabled();
                            if ui
                                .checkbox(&mut mark_enabled, "Đánh dấu Cạnh Khóa")
                                .changed()
                            {
                                st.working.params.mark_lock_edge = if mark_enabled {
                                    None
                                } else {
                                    Some(serde_json::json!(0))
                                };
                            }
                        },
                    ) {
                        st.right_tab = RightTab::Dims;
                    }

                    ui.add_space(6.0);

                    // 2. Khung Cửa Composite (Value = 0 tắt)
                    let sum_frame = if st.working.params.frame_depth <= 0.0
                        && st.working.params.frame_width <= 0.0
                    {
                        "Tắt khung".to_string()
                    } else {
                        format!(
                            "KB {} · DK {}",
                            st.working.params.frame_depth.round() as i64,
                            st.working.params.frame_width.round() as i64
                        )
                    };
                    if accordion_section(
                        ui,
                        card_w,
                        st.right_tab == RightTab::Frame,
                        "Khung Cửa Composite (0 = Tắt)",
                        &sum_frame,
                        |ui, bw| {
                            let col3 = ((bw - 10.0) / 3.0).floor().max(46.0);
                            let mut frame_changed = false;
                            let mut side_gap_changed = false;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Khung bao (kb)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    frame_changed |= mn_num_box(
                                        ui,
                                        "num_kb",
                                        col3,
                                        &mut st.working.params.frame_depth,
                                        1.0,
                                        0.0..=400.0,
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Dày khuôn (dk)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    frame_changed |= mn_num_box(
                                        ui,
                                        "num_dk",
                                        col3,
                                        &mut st.working.params.frame_width,
                                        1.0,
                                        0.0..=150.0,
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Nẹp chỉ (nc)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    frame_changed |= mn_num_box(
                                        ui,
                                        "num_nc",
                                        col3,
                                        &mut st.working.params.casing_width,
                                        1.0,
                                        0.0..=150.0,
                                    );
                                });
                            });

                            ui.add_space(5.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Hèm (hc)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    frame_changed |= mn_num_box(
                                        ui,
                                        "num_hc",
                                        col3,
                                        &mut st.working.params.rebate_depth,
                                        0.5,
                                        0.0..=60.0,
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Hở bọ (hb)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    frame_changed |= mn_num_box(
                                        ui,
                                        "num_hb",
                                        col3,
                                        &mut st.working.params.tech_gap,
                                        0.5,
                                        0.0..=50.0,
                                    );
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Hở nền (hn)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    frame_changed |= mn_num_box(
                                        ui,
                                        "num_hn",
                                        col3,
                                        &mut st.working.params.floor_gap,
                                        0.5,
                                        0.0..=50.0,
                                    );
                                });
                            });

                            ui.add_space(5.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Hở lề (hl)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    let ch = mn_num_box(
                                        ui,
                                        "num_hl",
                                        col3,
                                        &mut st.working.params.hinge_gap,
                                        0.5,
                                        0.0..=30.0,
                                    );
                                    frame_changed |= ch;
                                    side_gap_changed |= ch;
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Hở khóa (hk)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    let ch = mn_num_box(
                                        ui,
                                        "num_hk",
                                        col3,
                                        &mut st.working.params.lock_gap,
                                        0.5,
                                        0.0..=30.0,
                                    );
                                    frame_changed |= ch;
                                    side_gap_changed |= ch;
                                });
                                ui.vertical(|ui| {
                                    ui.set_width(col3);
                                    ui.label(
                                        egui::RichText::new("Khe hở (kh)")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                    frame_changed |= mn_num_box(
                                        ui,
                                        "num_kh",
                                        col3,
                                        &mut st.working.params.gap,
                                        0.5,
                                        0.0..=30.0,
                                    );
                                });
                            });
                            if side_gap_changed {
                                st.working.params.gap = round1(
                                    (st.working.params.hinge_gap.max(0.0)
                                        + st.working.params.lock_gap.max(0.0))
                                        * 0.5,
                                );
                            }
                            let (dw, dh) = st.working.params.opening_deductions();
                            let (ow, oh) = st.working.params.opening_dims();
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "Trừ R/C: -{} / -{} mm · Ô chờ: {} × {}",
                                    dw.round() as i64,
                                    dh.round() as i64,
                                    ow.round() as i64,
                                    oh.round() as i64,
                                ))
                                .size(10.0)
                                .color(COLOR_MUTED),
                            );
                            if frame_changed {
                                st.apply_formulas();
                            }
                        },
                    ) {
                        st.right_tab = RightTab::Frame;
                    }

                    ui.add_space(6.0);

                    // 3. Thuộc Tính Cánh (Biến & Công thức)
                    let sum_vars = format!("{} biến", st.working.variables.len());
                    if accordion_section(
                        ui,
                        card_w,
                        st.right_tab == RightTab::Props,
                        "Thuộc Tính Cánh",
                        &sum_vars,
                        |ui, bw| {
                            ui.horizontal(|ui| {
                                ui.set_min_width(bw);
                                ui.set_max_width(bw);
                                ui.label(bold_text("Biến & Công Thức", 11.5).color(COLOR_INK));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if draw_mini_add_btn(ui, "+ Biến", false).clicked() {
                                            let mut idx = 1usize;
                                            while st
                                                .working
                                                .variables
                                                .iter()
                                                .any(|v| v.symbol == format!("b{idx}"))
                                            {
                                                idx += 1;
                                            }
                                            st.working.variables.push(DoorVariable {
                                                symbol: format!("b{idx}"),
                                                name: format!("Biến {idx}"),
                                                value: 100.0,
                                            });
                                            st.apply_formulas();
                                        }
                                        if draw_mini_add_btn(ui, "fx", st.formula_mode).clicked() {
                                            st.formula_mode = !st.formula_mode;
                                        }
                                    },
                                );
                            });

                            if st.formula_mode {
                                let sys_vars = [
                                    ("w", st.working.params.width),
                                    ("h", st.working.params.height),
                                    ("t", st.working.params.thickness),
                                    ("kb", st.working.params.frame_depth),
                                    ("dk", st.working.params.frame_width),
                                    ("nc", st.working.params.casing_width),
                                    ("hc", st.working.params.rebate_depth),
                                    ("kh", st.working.params.gap),
                                    ("hb", st.working.params.tech_gap),
                                    ("hn", st.working.params.floor_gap),
                                    ("hl", st.working.params.hinge_gap),
                                    ("hk", st.working.params.lock_gap),
                                ];
                                let mut copied_chip: Option<&str> = None;
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                                    for (sym, val) in sys_vars {
                                        let label = format!("{sym}={}", val.round() as i64);
                                        let chip = egui::Button::new(
                                            egui::RichText::new(label)
                                                .size(10.5)
                                                .color(Color32::from_rgb(30, 58, 138)),
                                        )
                                        .fill(COLOR_PANEL)
                                        .stroke(Stroke::new(
                                            1.0,
                                            Color32::from_rgb(203, 213, 225),
                                        ))
                                        .corner_radius(CornerRadius::same(3))
                                        .min_size(egui::vec2(0.0, 20.0));
                                        if ui
                                            .add(chip)
                                            .on_hover_text("Click để copy mã biến")
                                            .clicked()
                                        {
                                            copied_chip = Some(sym);
                                        }
                                    }
                                });
                                if let Some(sym) = copied_chip {
                                    ui.ctx().copy_text(sym.to_string());
                                    st.notify(format!("Đã copy biến `{sym}`."), false);
                                }
                            }

                            let mut del_var = None;
                            let mut copied_var_sym: Option<String> = None;
                            let mut var_changed = false;
                            let tpl_id = st.working.id.clone();
                            for (vi, v) in st.working.variables.iter_mut().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    if st.formula_mode {
                                        let name_w = (bw - 46.0 - 64.0 - 22.0 - 15.0).max(48.0);
                                        let sym_btn = egui::Button::new(
                                            egui::RichText::new(&v.symbol)
                                                .font(FontId::monospace(11.0))
                                                .color(Color32::from_rgb(30, 58, 138)),
                                        )
                                        .fill(Color32::from_rgb(241, 245, 249))
                                        .stroke(Stroke::new(
                                            1.0,
                                            Color32::from_rgb(203, 213, 225),
                                        ))
                                        .corner_radius(CornerRadius::same(3));
                                        if ui
                                            .add_sized([46.0, 24.0], sym_btn)
                                            .on_hover_text(
                                                "Mã biến cố định (click để copy dùng trong công thức)",
                                            )
                                            .clicked()
                                        {
                                            copied_var_sym = Some(v.symbol.clone());
                                        }
                                        mn_var_name_box(
                                            ui,
                                            ("var_name_adv", &tpl_id, vi),
                                            name_w,
                                            &mut v.name,
                                            &v.symbol,
                                            false,
                                        );
                                        var_changed |= mn_num_box(
                                            ui,
                                            ("num_var_adv", vi),
                                            64.0,
                                            &mut v.value,
                                            1.0,
                                            -10000.0..=10000.0,
                                        );
                                    } else {
                                        let name_w = (bw - 78.0 - 22.0 - 10.0).max(60.0);
                                        mn_var_name_box(
                                            ui,
                                            ("var_name", &tpl_id, vi),
                                            name_w,
                                            &mut v.name,
                                            &v.symbol,
                                            true,
                                        );
                                        var_changed |= mn_num_box(
                                            ui,
                                            ("num_var", vi),
                                            78.0,
                                            &mut v.value,
                                            1.0,
                                            -10000.0..=10000.0,
                                        );
                                    }
                                    if draw_del_x_button(ui).clicked() {
                                        del_var = Some(vi);
                                    }
                                });
                            }
                            if let Some(sym) = copied_var_sym {
                                ui.ctx().copy_text(sym.clone());
                                st.notify(format!("Đã copy biến `{sym}`."), false);
                            }
                            if let Some(vi) = del_var {
                                st.working.variables.remove(vi);
                                var_changed = true;
                            }
                            if var_changed {
                                st.apply_formulas();
                            }
                            if st.formula_mode {
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new("Công thức: tp, w-2*tp, IF(w>800,120,80)")
                                        .size(10.0)
                                        .color(COLOR_MUTED),
                                );
                            }
                        },
                    ) {
                        st.right_tab = RightTab::Props;
                    }

                    ui.add_space(6.0);

                    // 4. Guides
                    let sum_g = format!("{} đường", st.working.guides.len());
                    if accordion_section(
                        ui,
                        card_w,
                        st.right_tab == RightTab::Guides,
                        "Guides",
                        &sum_g,
                        |ui, bw| {
                            ui.horizontal(|ui| {
                                ui.set_min_width(bw);
                                ui.set_max_width(bw);
                                ui.checkbox(&mut st.show_all_guides, "Hiện tất cả");
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if draw_mini_add_btn(ui, "+ HLine", false).clicked() {
                                            let gid = st.next_id("g");
                                            let gname = st.next_guide_name("hline");
                                            let pos = round1(st.working.params.height * 0.5);
                                            st.push_undo();
                                            st.working.guides.push(Guide {
                                                id: gid,
                                                kind: "hline".into(),
                                                name: gname,
                                                formula: Some("h/2".into()),
                                                pos: Some(pos),
                                                ..Default::default()
                                            });
                                        }
                                        if draw_mini_add_btn(ui, "+ VLine", false).clicked() {
                                            let gid = st.next_id("g");
                                            let gname = st.next_guide_name("vline");
                                            let pos = round1(st.working.params.width * 0.5);
                                            st.push_undo();
                                            st.working.guides.push(Guide {
                                                id: gid,
                                                kind: "vline".into(),
                                                name: gname,
                                                formula: Some("w/2".into()),
                                                pos: Some(pos),
                                                ..Default::default()
                                            });
                                        }
                                    },
                                );
                            });

                            if !st.working.guides.is_empty() {
                                ui.horizontal(|ui| {
                                    ui.set_min_width(bw);
                                    ui.add_sized(
                                        [54.0, 16.0],
                                        egui::Label::new(bold_text("Tên", 10.0).color(COLOR_MUTED)),
                                    );
                                    ui.label(
                                        bold_text("Công thức / Tọa độ (mm)", 10.0)
                                            .color(COLOR_MUTED),
                                    );
                                });
                            }

                            let mut del_g = None;
                            let vars = st.variables_map();
                            let _ = &vars;
                            for (gi, g) in st.working.guides.iter_mut().enumerate() {
                                let (badge_bg, badge_fg) = match g.kind.as_str() {
                                    "vline" => (
                                        Color32::from_rgb(220, 252, 231),
                                        Color32::from_rgb(21, 128, 61),
                                    ),
                                    "hline" => (
                                        Color32::from_rgb(254, 226, 226),
                                        Color32::from_rgb(185, 28, 28),
                                    ),
                                    _ => (
                                        Color32::from_rgb(224, 242, 254),
                                        Color32::from_rgb(3, 105, 161),
                                    ),
                                };
                                let pos_num = round1(g.pos.unwrap_or(0.0));
                                let f_str = g
                                    .formula
                                    .as_deref()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(String::from)
                                    .unwrap_or_else(|| fmt_num_clean(pos_num));
                                let show_eval = g.kind != "measure"
                                    && f_str != fmt_num_clean(pos_num);
                                let eval_w = if show_eval { 44.0 } else { 0.0 };
                                let inp_w = (bw - 54.0 - eval_w - 44.0 - 16.0).max(52.0);

                                let row_resp = ui
                                    .horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        egui::Frame::new()
                                            .fill(badge_bg)
                                            .corner_radius(3)
                                            .inner_margin(Margin::symmetric(4, 3))
                                            .show(ui, |ui| {
                                                ui.set_min_width(46.0);
                                                ui.set_max_width(46.0);
                                                ui.add(
                                                    egui::Label::new(
                                                        bold_text(&g.name, 11.0).color(badge_fg),
                                                    )
                                                    .truncate(),
                                                );
                                            });
                                        if g.kind == "measure" {
                                            let len = round1(
                                                (g.x2.unwrap_or(0.0) - g.x1.unwrap_or(0.0))
                                                    .hypot(g.y2.unwrap_or(0.0) - g.y1.unwrap_or(0.0)),
                                            );
                                            ui.add_sized(
                                                [inp_w, 22.0],
                                                egui::Label::new(
                                                    egui::RichText::new(format!("{len:.1} mm"))
                                                        .size(11.5)
                                                        .color(COLOR_INK),
                                                ),
                                            );
                                        } else {
                                            let formula_buf =
                                                g.formula.get_or_insert_with(|| fmt_num_clean(pos_num));
                                            let inp_resp = ui.add(
                                                egui::TextEdit::singleline(formula_buf)
                                                    .align(egui::Align2::CENTER_CENTER)
                                                    .desired_width(inp_w),
                                            );
                                            if inp_resp.has_focus() {
                                                next_hl_guide = Some(g.id.clone());
                                            }
                                            if show_eval {
                                                ui.add_sized(
                                                    [eval_w, 20.0],
                                                    egui::Label::new(
                                                        egui::RichText::new(format!(
                                                            "= {}",
                                                            fmt_num_clean(pos_num)
                                                        ))
                                                        .size(10.0)
                                                        .color(COLOR_MUTED),
                                                    )
                                                    .truncate(),
                                                );
                                            }
                                        }
                                        if draw_eye_button(ui, g.hidden)
                                            .on_hover_text("Ẩn / Hiện guide")
                                            .clicked()
                                        {
                                            g.hidden = !g.hidden;
                                        }
                                        if draw_del_x_button(ui).on_hover_text("Xóa guide").clicked() {
                                            del_g = Some(gi);
                                        }
                                    })
                                    .response;

                                if row_resp.hovered() {
                                    next_hl_guide = Some(g.id.clone());
                                }
                            }
                            if let Some(gi) = del_g {
                                st.working.guides.remove(gi);
                            }
                            st.apply_formulas();
                        },
                    ) {
                        st.right_tab = RightTab::Guides;
                    }

                    ui.add_space(6.0);

                    // 5. Line Vẽ
                    let sum_lines = format!("{} nét", st.working.shapes.len());
                    if accordion_section(
                        ui,
                        card_w,
                        st.right_tab == RightTab::Lines,
                        "Line Vẽ",
                        &sum_lines,
                        |ui, bw| {
                            ui.checkbox(&mut st.show_all_lines, "Hiện tất cả");
                            ui.horizontal(|ui| {
                                ui.set_min_width(bw);
                                ui.label(bold_text("Tên", 10.5).color(COLOR_INK));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add_space(48.0);
                                        ui.label(bold_text("Kiểu", 10.5).color(COLOR_INK));
                                    },
                                );
                            });
                            ui.separator();

                            let mut select_req = None;
                            let mut del_req = None;
                            for (si, s) in st.working.shapes.iter_mut().enumerate() {
                                let is_sel = st.selected_ids.contains(&s.id);
                                let is_hidden = s.hidden == Some(true);
                                let row_bg = if is_sel {
                                    Color32::from_rgb(254, 243, 199)
                                } else {
                                    COLOR_PANEL
                                };
                                let row_stroke = if is_sel {
                                    Stroke::new(1.0, Color32::from_rgb(245, 158, 11))
                                } else {
                                    Stroke::new(1.0, Color32::from_rgb(226, 232, 240))
                                };
                                let type_vn = match s.shape_type.as_str() {
                                    "line" => "Line",
                                    "rect" => "Chữ nhật",
                                    "circle" => "Tròn",
                                    "arc" => "Cung",
                                    "point" => "Điểm",
                                    other => other,
                                };
                                let row_inner_w = (bw - 10.0).max(110.0);
                                let row_resp = egui::Frame::new()
                                    .fill(row_bg)
                                    .stroke(row_stroke)
                                    .corner_radius(4)
                                    .inner_margin(Margin::symmetric(5, 3))
                                    .show(ui, |ui| {
                                        ui.set_min_width(row_inner_w);
                                        ui.set_max_width(row_inner_w);
                                        ui.horizontal(|ui| {
                                            let name_w = (row_inner_w - 106.0).max(60.0);
                                            let title_col =
                                                if is_hidden { COLOR_MUTED } else { COLOR_INK };
                                            ui.add_sized(
                                                [name_w, 20.0],
                                                egui::Label::new(
                                                    bold_text(
                                                        format!(
                                                            "{type_vn} #{} ({})",
                                                            si + 1,
                                                            job_label(s.job.as_deref())
                                                        ),
                                                        11.5,
                                                    )
                                                    .color(title_col),
                                                )
                                                .truncate(),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if draw_del_x_button(ui).clicked() {
                                                        del_req = Some(si);
                                                    }
                                                    if draw_eye_button(ui, is_hidden).clicked() {
                                                        s.hidden = Some(!is_hidden);
                                                    }
                                                    ui.label(
                                                        egui::RichText::new(type_vn)
                                                            .size(11.0)
                                                            .color(Color32::from_rgb(71, 85, 105)),
                                                    );
                                                },
                                            );
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click());
                                if row_resp.hovered() {
                                    next_hl_shape = Some(s.id.clone());
                                }
                                if row_resp.clicked() {
                                    select_req = Some(s.id.clone());
                                }
                                ui.add_space(2.0);
                            }
                            if let Some(id) = select_req {
                                st.selected_ids = vec![id];
                                st.sync_formula_bar();
                            }
                            if let Some(si) = del_req {
                                st.push_undo();
                                st.working.shapes.remove(si);
                                st.selected_ids.clear();
                                st.sync_formula_bar();
                            }
                        },
                    ) {
                        st.right_tab = RightTab::Lines;
                    }

                    ui.add_space(6.0);

                    // 6. Công Việc CNC
                    struct JobGroupUi {
                        jk: String,
                        tool: String,
                        depth: f64,
                        layer_name: String,
                        shape_ids: Vec<String>,
                    }
                    let mut groups: BTreeMap<String, JobGroupUi> = BTreeMap::new();
                    for s in &st.working.shapes {
                        if s.job.is_none() {
                            continue;
                        }
                        let gk = shape_group_key(s, &st.working.jobs);
                        let tl = extract_shape_tool(s, &st.working.jobs);
                        let dp = extract_shape_depth(s, &st.working.jobs);
                        let jk = s.job.clone().unwrap_or_default();
                        let ln = s.layer_name.clone().unwrap_or_else(|| {
                            mn_formula_rs::port::build_mn_layer_name_str(&tl, &jk, dp)
                        });
                        groups
                            .entry(gk)
                            .and_modify(|e| e.shape_ids.push(s.id.clone()))
                            .or_insert(JobGroupUi {
                                jk,
                                tool: tl,
                                depth: dp,
                                layer_name: ln,
                                shape_ids: vec![s.id.clone()],
                            });
                    }

                    let cg_info =
                        compute_assigned_contour_groups(&st.working.shapes, &st.working.jobs);
                    let mut cg_counts: HashMap<String, usize> = HashMap::new();
                    for cg in &cg_info.groups {
                        *cg_counts.entry(cg.bucket_key.clone()).or_insert(0) += 1;
                    }
                    let sum_jobs = format!("{} việc", groups.len());
                    let mut pending_update: Option<(String, String, String, f64)> = None;
                    let mut pending_remove: Option<String> = None;
                    let mut pending_select: Option<Vec<String>> = None;

                    if accordion_section(
                        ui,
                        card_w,
                        st.right_tab == RightTab::Jobs,
                        "Công Việc CNC",
                        &sum_jobs,
                        |ui, bw| {
                            ui.horizontal(|ui| {
                                ui.set_min_width(bw);
                                ui.set_max_width(bw);
                                ui.label(
                                    egui::RichText::new("Chọn nét → nhấn Enter để gán")
                                        .size(10.5)
                                        .color(COLOR_MUTED),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        egui::Frame::new()
                                            .fill(COLOR_PRIMARY_SOFT)
                                            .corner_radius(10)
                                            .inner_margin(Margin::symmetric(7, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    bold_text(
                                                        format!(
                                                            "Đang chọn: {}",
                                                            st.selected_ids.len()
                                                        ),
                                                        10.5,
                                                    )
                                                    .color(COLOR_PRIMARY),
                                                );
                                            });
                                    },
                                );
                            });
                            ui.add_space(5.0);

                            if groups.is_empty() {
                                egui::Frame::new()
                                    .fill(COLOR_PANEL)
                                    .stroke(Stroke::new(1.0, COLOR_LINE_DARK))
                                    .corner_radius(5)
                                    .inner_margin(Margin::same(8))
                                    .show(ui, |ui| {
                                        ui.set_min_width((bw - 16.0).max(80.0));
                                        ui.label(
                                            egui::RichText::new(
                                                "Chưa có công việc nào. Quét/chọn nét rồi nhấn Enter để gán.",
                                            )
                                            .size(11.0)
                                            .color(COLOR_MUTED),
                                        );
                                    });
                            } else {
                                for (gi, (gk, grp)) in groups.into_iter().enumerate() {
                                    let hidden = st.hidden_group_keys.contains(&gk);
                                    let jcol = job_color(Some(&grp.jk));
                                    let job_bg = if hidden {
                                        Color32::from_rgb(241, 245, 249)
                                    } else {
                                        COLOR_PANEL
                                    };
                                    let inner_card_w = (bw - 14.0).max(90.0);
                                    let mut tool_buf = grp.tool.clone();
                                    let mut job_val = grp.jk.clone();
                                    let mut depth_val = grp.depth;

                                    let item_resp = egui::Frame::new()
                                        .fill(job_bg)
                                        .stroke(Stroke::new(1.0, COLOR_LINE))
                                        .corner_radius(5)
                                        .inner_margin(Margin::symmetric(7, 5))
                                        .show(ui, |ui| {
                                            ui.set_min_width(inner_card_w);
                                            ui.set_max_width(inner_card_w);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 5.0;
                                                if draw_eye_button(ui, hidden).clicked() {
                                                    if hidden {
                                                        st.hidden_group_keys.remove(&gk);
                                                    } else {
                                                        st.hidden_group_keys.insert(gk.clone());
                                                    }
                                                }
                                                draw_dot_accent(ui, jcol);
                                                let lbl_w = (inner_card_w - 80.0).max(40.0);
                                                let sel_btn = egui::Button::new(
                                                    egui::RichText::new(&grp.layer_name)
                                                        .size(10.5)
                                                        .color(Color32::from_rgb(51, 65, 85)),
                                                )
                                                .frame(false)
                                                .truncate();
                                                if ui
                                                    .add_sized([lbl_w, 18.0], sel_btn)
                                                    .on_hover_text("Click để chọn tất cả nét thuộc nhóm")
                                                    .clicked()
                                                {
                                                    pending_select = Some(grp.shape_ids.clone());
                                                }
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        let cg_n = cg_counts.get(&gk).copied().unwrap_or(0);
                                                        let count_label = if cg_n > 0 {
                                                            format!(
                                                                "{cg_n} nhóm · {} nét",
                                                                grp.shape_ids.len()
                                                            )
                                                        } else {
                                                            format!("{} nét", grp.shape_ids.len())
                                                        };
                                                        egui::Frame::new()
                                                            .fill(Color32::from_rgb(226, 232, 240))
                                                            .corner_radius(10)
                                                            .inner_margin(Margin::symmetric(5, 1))
                                                            .show(ui, |ui| {
                                                                ui.label(
                                                                    bold_text(count_label, 10.0)
                                                                        .color(Color32::from_rgb(
                                                                            30, 41, 59,
                                                                        )),
                                                                );
                                                            });
                                                    },
                                                );
                                            });

                                            ui.add_space(3.0);
                                            let tool_w = 56.0;
                                            let depth_w = 46.0;
                                            let job_w = (inner_card_w - tool_w - depth_w - 22.0 - 12.0)
                                                .max(60.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                ui.add_sized(
                                                    [tool_w, 13.0],
                                                    egui::Label::new(
                                                        egui::RichText::new("Tên dao")
                                                            .size(9.5)
                                                            .color(COLOR_MUTED),
                                                    ),
                                                );
                                                ui.add_sized(
                                                    [job_w, 13.0],
                                                    egui::Label::new(
                                                        egui::RichText::new("Công việc")
                                                            .size(9.5)
                                                            .color(COLOR_MUTED),
                                                    ),
                                                );
                                                ui.add_sized(
                                                    [depth_w, 13.0],
                                                    egui::Label::new(
                                                        egui::RichText::new("Độ sâu")
                                                            .size(9.5)
                                                            .color(COLOR_MUTED),
                                                    ),
                                                );
                                            });

                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                let t_resp = ui.add(
                                                    egui::TextEdit::singleline(&mut tool_buf)
                                                        .align(egui::Align2::CENTER_CENTER)
                                                        .desired_width(tool_w),
                                                );
                                                let mut j_changed = false;
                                                egui::ComboBox::from_id_salt(("job_sel", gi))
                                                    .width(job_w)
                                                    .selected_text(job_label(Some(&job_val)))
                                                    .show_ui(ui, |ui| {
                                                        j_changed |= ui
                                                            .selectable_value(
                                                                &mut job_val,
                                                                "center".to_string(),
                                                                "Chạy Giữa Tâm",
                                                            )
                                                            .changed();
                                                        j_changed |= ui
                                                            .selectable_value(
                                                                &mut job_val,
                                                                "inside".to_string(),
                                                                "Cắt Trong",
                                                            )
                                                            .changed();
                                                        j_changed |= ui
                                                            .selectable_value(
                                                                &mut job_val,
                                                                "pocket".to_string(),
                                                                "Phay Nền",
                                                            )
                                                            .changed();
                                                    });
                                                let d_changed = mn_num_box(
                                                    ui,
                                                    ("job_depth", &gk),
                                                    depth_w,
                                                    &mut depth_val,
                                                    0.5,
                                                    0.0..=200.0,
                                                );
                                                if (t_resp.lost_focus() && tool_buf != grp.tool)
                                                    || j_changed
                                                    || d_changed
                                                {
                                                    pending_update = Some((
                                                        gk.clone(),
                                                        tool_buf.clone(),
                                                        job_val.clone(),
                                                        depth_val,
                                                    ));
                                                }
                                                if draw_del_x_button(ui)
                                                    .on_hover_text("Xóa công việc CNC này")
                                                    .clicked()
                                                {
                                                    pending_remove = Some(gk.clone());
                                                }
                                            });
                                        })
                                        .response;

                                    let strip = Rect::from_min_max(
                                        item_resp.rect.min,
                                        Pos2::new(
                                            item_resp.rect.min.x + 3.0,
                                            item_resp.rect.max.y,
                                        ),
                                    );
                                    ui.painter().rect_filled(
                                        strip,
                                        CornerRadius {
                                            nw: 5,
                                            ne: 0,
                                            sw: 5,
                                            se: 0,
                                        },
                                        jcol,
                                    );
                                    ui.add_space(5.0);
                                }
                            }
                        },
                    ) {
                        st.right_tab = RightTab::Jobs;
                    }

                    if let Some(ids) = pending_select {
                        st.selected_ids = ids;
                        st.sync_formula_bar();
                    }
                    if let Some((gk, tl, jk, dp)) = pending_update {
                        st.update_job_group(&gk, &tl, &jk, dp);
                    }
                    if let Some(gk) = pending_remove {
                        st.remove_job_group(&gk);
                    }
                });
        });

    st.highlighted_guide_id = next_hl_guide;
    st.highlighted_shape_id = next_hl_shape;

    // Pinned bottom framed action card (.panel-apply-footer)
    egui::Frame::new()
        .fill(COLOR_PANEL)
        .inner_margin(Margin {
            left: 9,
            right: 9,
            top: 6,
            bottom: 10,
        })
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(COLOR_PANEL_SUB)
                .stroke(Stroke::new(1.0, COLOR_LINE_DARK))
                .corner_radius(6)
                .inner_margin(Margin::symmetric(8, 7))
                .show(ui, |ui| {
                    let btn_w = (pane_w - 34.0).max(120.0);
                    let btn = mn_primary_button(action_label, 18.0)
                        .stroke(Stroke::new(1.0, COLOR_PRIMARY_DARK))
                        .corner_radius(CornerRadius::same(5));
                    if ui
                        .add_sized([btn_w, 58.0], btn)
                        .on_hover_text(action_hover)
                        .clicked()
                    {
                        add_door_clicked = true;
                    }
                });
        });
    add_door_clicked
}

fn accordion_section(
    ui: &mut egui::Ui,
    card_w: f32,
    is_open: bool,
    title: &str,
    summary: &str,
    body: impl FnOnce(&mut egui::Ui, f32),
) -> bool {
    let mut clicked = false;
    let body_spacing = ui.spacing().item_spacing;
    let frame_stroke = if is_open {
        Stroke::new(1.0, COLOR_PRIMARY_BORDER)
    } else {
        Stroke::new(1.0, COLOR_LINE)
    };
    let h_inner_w = (card_w - 20.0).max(120.0);
    let b_inner_w = (card_w - 18.0).max(120.0);

    egui::Frame::new()
        .fill(COLOR_PANEL)
        .stroke(frame_stroke)
        .corner_radius(8)
        .show(ui, |ui| {
            ui.set_min_width(card_w);
            ui.set_max_width(card_w);
            ui.spacing_mut().item_spacing.y = 0.0;

            let header_radius = if is_open {
                CornerRadius {
                    nw: 7,
                    ne: 7,
                    sw: 0,
                    se: 0,
                }
            } else {
                CornerRadius::same(7)
            };

            let header_resp = egui::Frame::new()
                .fill(COLOR_PANEL)
                .corner_radius(header_radius)
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_min_width(h_inner_w);
                    ui.set_max_width(h_inner_w);
                    ui.horizontal(|ui| {
                        draw_acc_arrow(ui, is_open, COLOR_PRIMARY);
                        ui.label(bold_text(title, 12.0).color(COLOR_INK));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(summary).size(10.5).color(COLOR_MUTED),
                                )
                                .truncate(),
                            );
                        });
                    });
                })
                .response
                .interact(egui::Sense::click());
            clicked = header_resp.clicked();

            if is_open {
                ui.painter().hline(
                    header_resp.rect.x_range(),
                    ui.cursor().top(),
                    Stroke::new(1.0, Color32::from_rgb(226, 232, 240)),
                );
                egui::Frame::new()
                    .fill(COLOR_SOFT_2)
                    .corner_radius(CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: 7,
                        se: 7,
                    })
                    .inner_margin(Margin::symmetric(9, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(b_inner_w);
                        ui.set_max_width(b_inner_w);
                        ui.spacing_mut().item_spacing = body_spacing;
                        body(ui, b_inner_w);
                    });
            }
        });
    clicked
}
