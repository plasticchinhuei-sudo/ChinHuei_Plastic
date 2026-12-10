//! Tab 4: Cài Đặt — 1:1 layout and controls matching `MN_Gcode` (`mn_gcode_setting.html`),
//! covering `Cài Đặt CNC` (excluding `Máy Khoan Ngang`) and `Tem Nhãn`.

#![forbid(unsafe_code)]

use crate::fonts::{
    COLOR_BG, COLOR_INK, COLOR_LINE, COLOR_MUTED, COLOR_PANEL, COLOR_PANEL_SUB, COLOR_PRIMARY,
    COLOR_PRIMARY_DARK, COLOR_PRIMARY_SOFT, bold_font, bold_text, draw_del_x_button,
    mn_danger_button, mn_primary_button, mn_secondary_button,
};
use crate::nesting_gcode_tab::NestingGcodeState;
use crate::state::StudioState;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, Vec2, emath::Rot2, epaint::TextShape, text::LayoutJob,
};
use mn_door_model::round1;
use mn_gcode_engine::{
    CncProfile, CncTool, DrillingBlockConfig, LabelBoxShape, LabelFieldItem, LabelLine,
    LabelSettingsStore, LabelTemplateConfig, MnDoorSettingsFile, NestingRunConfig,
    apply_nc_file_analysis, save_mn_door_settings_atomic,
};
use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CncSubTab {
    Tools,
    HeaderFooter,
    Labels,
    WorkflowSync,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabelDesignerSelection {
    General,
    Field(String),
    Sheet,
    Part,
    QrCode,
    EdgeBanding,
}

#[derive(Debug, Clone)]
pub enum LabelLineDrawState {
    Idle,
    Start([f64; 2]),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabelDragTarget {
    Field(String),
    Sheet,
    Part,
    Qr,
}

pub struct DrillingBlockModalState {
    pub open: bool,
    pub active_slot_idx: usize,
    pub draft: DrillingBlockConfig,
}

impl Default for DrillingBlockModalState {
    fn default() -> Self {
        Self {
            open: false,
            active_slot_idx: 0,
            draft: DrillingBlockConfig::default_9_spindle(),
        }
    }
}

pub struct SettingsTabState {
    pub cnc_sub_tab: CncSubTab,
    pub label_settings: LabelSettingsStore,
    pub drill_modal: DrillingBlockModalState,
    pub label_sel: LabelDesignerSelection,
    pub label_target_sub: bool,
    pub label_zoom: f32,
    pub label_draw_mode: bool,
    pub label_draw_state: LabelLineDrawState,
    pub selected_line_idx: Option<usize>,
    pub dragging_item: Option<LabelDragTarget>,
    seq: usize,
}

impl SettingsTabState {
    pub fn new(label_settings: LabelSettingsStore, _status_note: String) -> Self {
        Self {
            cnc_sub_tab: CncSubTab::Tools,
            label_settings,
            drill_modal: DrillingBlockModalState::default(),
            label_sel: LabelDesignerSelection::General,
            label_target_sub: false,
            label_zoom: 1.0,
            label_draw_mode: false,
            label_draw_state: LabelLineDrawState::Idle,
            selected_line_idx: None,
            dragging_item: None,
            seq: 1,
        }
    }

    fn next_id(&mut self, prefix: &str) -> String {
        let s = self.seq;
        self.seq += 1;
        format!("{prefix}_{s}")
    }
}

fn fmt_clean(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn num_box(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    width: f32,
    val: &mut f64,
    min_v: f64,
    max_v: f64,
) -> bool {
    let mut changed = false;
    let id = ui.make_persistent_id(id_salt);
    let is_focused = ui.memory(|m| m.has_focus(id));
    let mut buf = if is_focused {
        ui.data(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| fmt_clean(*val))
    } else {
        fmt_clean(*val)
    };

    let resp = ui.add(
        egui::TextEdit::singleline(&mut buf)
            .id(id)
            .align(egui::Align2::CENTER_CENTER)
            .desired_width(width),
    );
    if resp.gained_focus() {
        ui.data_mut(|d| d.insert_temp(id, buf.clone()));
    }
    if resp.changed() {
        ui.data_mut(|d| d.insert_temp(id, buf.clone()));
        if let Ok(parsed) = buf.trim().replace(',', ".").parse::<f64>()
            && parsed.is_finite()
        {
            let clamped = parsed.clamp(min_v, max_v);
            if (clamped - *val).abs() > 1e-9 {
                *val = clamped;
                changed = true;
            }
        }
    }
    if resp.lost_focus() {
        if let Ok(parsed) = buf.trim().replace(',', ".").parse::<f64>()
            && parsed.is_finite()
        {
            let clamped = parsed.clamp(min_v, max_v);
            if (clamped - *val).abs() > 1e-9 {
                *val = clamped;
                changed = true;
            }
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }
    changed
}

fn save_all_settings(
    studio: &mut StudioState,
    ng: &mut NestingGcodeState,
    cfg_ui: &mut SettingsTabState,
) {
    ng.nesting_cfg = NestingRunConfig::from_profile(ng.active_profile());
    ng.plan_dirty = true;
    cfg_ui.label_settings = ng
        .active_profile()
        .label_settings
        .clone()
        .unwrap_or_else(|| cfg_ui.label_settings.clone());
    let file = MnDoorSettingsFile {
        schema_version: 1,
        active_profile_id: ng.active_profile().id.clone(),
        cnc_profiles: ng.profiles.clone(),
        label_settings: cfg_ui.label_settings.clone(),
    };
    match save_mn_door_settings_atomic(&file) {
        Ok(path) => {
            let msg = format!("Đã lưu cài đặt thành công ({}).", path.display());
            studio.notify(msg, false);
        }
        Err(e) => {
            studio.notify(e, true);
        }
    }
}

fn draw_card_title_bar(ui: &mut egui::Ui, w: f32, title: &str) {
    let resp = egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .inner_margin(Margin::symmetric(14, 9))
        .show(ui, |ui| {
            ui.set_min_width((w - 28.0).max(80.0));
            ui.set_max_width((w - 28.0).max(80.0));
            ui.label(bold_text(title, 13.0).color(COLOR_INK));
        })
        .response;
    ui.painter().hline(
        resp.rect.x_range(),
        resp.rect.bottom(),
        Stroke::new(1.0, COLOR_LINE),
    );
}

fn draw_cnc_tools_inline(
    ui: &mut egui::Ui,
    ng: &mut NestingGcodeState,
    cfg_ui: &mut SettingsTabState,
) -> bool {
    let active_idx = ng.active_profile_idx;
    let prof = ng.active_profile_mut();
    let mut changed = false;
    let mut open_drill_modal = false;
    let mut remove_tool: Option<usize> = None;

    let mut drill_preview = prof.drilling_block.clone();
    drill_preview.ensure_9_slots();
    let drill_count = drill_preview.configured_count();

    ui.horizontal(|ui| {
        let add_btn = egui::Button::new(bold_text("Add tool", 11.5).color(Color32::WHITE))
            .fill(COLOR_PRIMARY)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(4));
        if ui.add_sized([80.0, 26.0], add_btn).clicked() {
            let next_n = prof.tools.len() + 1;
            prof.tools.push(CncTool::new_default(next_n));
            changed = true;
        }

        ui.add_space(6.0);
        let drill_lbl = if drill_count > 0 {
            format!("Cụm Khoan ({drill_count}/9)")
        } else {
            "Cụm Khoan".into()
        };
        if ui
            .add_sized([124.0, 26.0], mn_secondary_button(&drill_lbl, 11.5))
            .on_hover_text("Thiết lập cụm khoan 9 mũi (M33 / M35)")
            .clicked()
        {
            open_drill_modal = true;
        }
    });

    ui.add_space(8.0);

    let tool_count = prof.tools.len();
    egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .stroke(Stroke::new(1.0, COLOR_LINE))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt(("cnc_tools_hscroll", active_idx))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    egui::Grid::new(("cnc_tools_inline_grid", active_idx))
                        .num_columns(13)
                        .spacing([8.0, 6.0])
                        .striped(true)
                        .show(ui, |ui| {
                            let headers: [(&str, f32); 13] = [
                                ("Tên dao", 96.0),
                                ("Số dao", 50.0),
                                ("Đường kính dao", 74.0),
                                ("Kiểu", 94.0),
                                ("Góc", 50.0),
                                ("Tốc độ trục chính", 78.0),
                                ("Bước tiến dao", 72.0),
                                ("Mở động cơ", 76.0),
                                ("Mã Gcode trước khi thay dao", 240.0),
                                ("Tắt động cơ", 68.0),
                                ("Dao cắt đứt", 58.0),
                                ("Dao Khoan", 56.0),
                                ("", 26.0),
                            ];
                            for (hdr, col_w) in headers {
                                ui.vertical(|ui| {
                                    ui.set_min_width(col_w);
                                    ui.set_max_width(col_w);
                                    ui.label(bold_text(hdr, 11.0).color(COLOR_INK));
                                });
                            }
                            ui.end_row();

                            for (ti, t) in prof.tools.iter_mut().enumerate() {
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut t.name)
                                            .desired_width(92.0),
                                    )
                                    .changed();

                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut t.number)
                                            .align(egui::Align2::CENTER_CENTER)
                                            .desired_width(46.0),
                                    )
                                    .changed();

                                changed |= num_box(
                                    ui,
                                    ("cnc_td", active_idx, ti),
                                    70.0,
                                    &mut t.diameter,
                                    0.0,
                                    200.0,
                                );

                                let type_lbl = match t.tool_type.as_str() {
                                    "vbit" => "Vbit",
                                    "lamello" => "Lamello",
                                    _ => "End Mills",
                                };
                                egui::ComboBox::from_id_salt(("cnc_ttype", active_idx, ti))
                                    .width(90.0)
                                    .selected_text(type_lbl)
                                    .show_ui(ui, |ui| {
                                        changed |= ui
                                            .selectable_value(
                                                &mut t.tool_type,
                                                "straight".into(),
                                                "End Mills",
                                            )
                                            .changed();
                                        changed |= ui
                                            .selectable_value(
                                                &mut t.tool_type,
                                                "vbit".into(),
                                                "Vbit",
                                            )
                                            .changed();
                                        changed |= ui
                                            .selectable_value(
                                                &mut t.tool_type,
                                                "lamello".into(),
                                                "Lamello",
                                            )
                                            .changed();
                                    });

                                if t.tool_type == "vbit" {
                                    changed |= num_box(
                                        ui,
                                        ("cnc_tangle", active_idx, ti),
                                        46.0,
                                        &mut t.angle,
                                        0.0,
                                        179.0,
                                    );
                                } else {
                                    ui.allocate_exact_size(egui::vec2(46.0, 18.0), Sense::hover());
                                }

                                changed |= num_box(
                                    ui,
                                    ("cnc_trpm", active_idx, ti),
                                    74.0,
                                    &mut t.speed,
                                    0.0,
                                    40000.0,
                                );

                                changed |= num_box(
                                    ui,
                                    ("cnc_tfeed", active_idx, ti),
                                    68.0,
                                    &mut t.feed,
                                    0.0,
                                    30000.0,
                                );

                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut t.open)
                                            .desired_width(72.0),
                                    )
                                    .changed();

                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut t.before)
                                            .desired_width(236.0)
                                            .font(FontId::monospace(11.0)),
                                    )
                                    .changed();

                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut t.close)
                                            .desired_width(64.0),
                                    )
                                    .changed();

                                ui.vertical_centered(|ui| {
                                    changed |= ui.checkbox(&mut t.cut, "").changed();
                                });

                                ui.vertical_centered(|ui| {
                                    changed |= ui.checkbox(&mut t.drill, "").changed();
                                });

                                if tool_count > 1 {
                                    if draw_del_x_button(ui).clicked() {
                                        remove_tool = Some(ti);
                                    }
                                } else {
                                    ui.label("");
                                }

                                ui.end_row();
                            }
                        });
                });
        });

    if let Some(ri) = remove_tool {
        prof.tools.remove(ri);
        changed = true;
    }
    if open_drill_modal {
        let mut draft = prof.drilling_block.clone();
        draft.ensure_9_slots();
        cfg_ui.drill_modal = DrillingBlockModalState {
            open: true,
            active_slot_idx: 0,
            draft,
        };
    }

    changed
}

fn draw_cnc_header_footer(ui: &mut egui::Ui, ng: &mut NestingGcodeState) -> bool {
    let active_idx = ng.active_profile_idx;
    let prof = ng.active_profile_mut();
    let board_w = ui.available_width().max(360.0);
    let cell_w = ((board_w - 10.0) * 0.5).max(160.0);
    let mut changed = false;

    ui.horizontal_top(|ui| {
        egui::Frame::new()
            .fill(COLOR_PANEL_SUB)
            .stroke(Stroke::new(1.0, COLOR_LINE))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width((cell_w - 18.0).max(140.0));
                    ui.label(bold_text("Phần Bắt Đầu Top", 12.0).color(COLOR_INK));
                    ui.add_space(4.0);
                    changed |= ui
                        .add_sized(
                            [(cell_w - 22.0).max(120.0), 96.0],
                            egui::TextEdit::multiline(&mut prof.header_top)
                                .font(FontId::monospace(11.5)),
                        )
                        .changed();
                });
            });
        ui.add_space(8.0);
        egui::Frame::new()
            .fill(COLOR_PANEL_SUB)
            .stroke(Stroke::new(1.0, COLOR_LINE))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width((cell_w - 18.0).max(140.0));
                    ui.label(bold_text("Phần Bắt Đầu Bottom", 12.0).color(COLOR_INK));
                    ui.add_space(4.0);
                    changed |= ui
                        .add_sized(
                            [(cell_w - 22.0).max(120.0), 96.0],
                            egui::TextEdit::multiline(&mut prof.header_bottom)
                                .font(FontId::monospace(11.5)),
                        )
                        .changed();
                });
            });
    });

    ui.add_space(8.0);
    ui.horizontal_top(|ui| {
        egui::Frame::new()
            .fill(COLOR_PANEL_SUB)
            .stroke(Stroke::new(1.0, COLOR_LINE))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width((cell_w - 18.0).max(140.0));
                    ui.label(bold_text("Kết Thúc Top", 12.0).color(COLOR_INK));
                    ui.add_space(4.0);
                    changed |= ui
                        .add_sized(
                            [(cell_w - 22.0).max(120.0), 112.0],
                            egui::TextEdit::multiline(&mut prof.footer_top)
                                .font(FontId::monospace(11.5)),
                        )
                        .changed();
                });
            });
        ui.add_space(8.0);
        egui::Frame::new()
            .fill(COLOR_PANEL_SUB)
            .stroke(Stroke::new(1.0, COLOR_LINE))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width((cell_w - 18.0).max(140.0));
                    ui.label(bold_text("Kết Thúc Bottom", 12.0).color(COLOR_INK));
                    ui.add_space(4.0);
                    changed |= ui
                        .add_sized(
                            [(cell_w - 22.0).max(120.0), 112.0],
                            egui::TextEdit::multiline(&mut prof.footer_bottom)
                                .font(FontId::monospace(11.5)),
                        )
                        .changed();
                });
            });
    });

    ui.add_space(8.0);
    egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .stroke(Stroke::new(1.0, COLOR_LINE))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.label(bold_text("Z An Toàn", 12.0).color(COLOR_INK));
            ui.add_space(6.0);

            ui.columns(3, |cols| {
                cols[0].label(bold_text("Z1 (Z Khác Dao)", 11.5).color(COLOR_INK));
                cols[0].horizontal(|ui| {
                    changed |= num_box(
                        ui,
                        ("cnc_z1", active_idx),
                        (ui.available_width() - 36.0).max(60.0),
                        &mut prof.clearance_z,
                        0.0,
                        300.0,
                    );
                    ui.label(egui::RichText::new("mm").size(11.0).color(COLOR_MUTED));
                });

                cols[1].label(bold_text("Z2 (Z Công Việc)", 11.5).color(COLOR_INK));
                cols[1].horizontal(|ui| {
                    changed |= num_box(
                        ui,
                        ("cnc_z2", active_idx),
                        (ui.available_width() - 36.0).max(60.0),
                        &mut prof.plunge_z,
                        0.0,
                        200.0,
                    );
                    ui.label(egui::RichText::new("mm").size(11.0).color(COLOR_MUTED));
                });

                cols[2].label(bold_text("Gốc Tọa Độ", 11.5).color(COLOR_INK));
                let z_lbl = if prof.z_origin == "mat_phoi" {
                    "Mặt Phôi"
                } else {
                    "Mặt Lót"
                };
                egui::ComboBox::from_id_salt(("cnc_tools_z_orig", active_idx))
                    .width(cols[2].available_width().max(120.0))
                    .selected_text(z_lbl)
                    .show_ui(&mut cols[2], |ui| {
                        changed |= ui
                            .selectable_value(&mut prof.z_origin, "mat_lot".into(), "Mặt Lót")
                            .changed();
                        changed |= ui
                            .selectable_value(&mut prof.z_origin, "mat_phoi".into(), "Mặt Phôi")
                            .changed();
                    });
            });
        });

    changed
}

fn draw_file_name_parts_editor(
    ui: &mut egui::Ui,
    prof: &mut CncProfile,
) -> bool {
    let raw = if prof.file_name.trim().is_empty() {
        "[Stt]-[Map].nc"
    } else {
        prof.file_name.trim()
    };
    let stem = raw
        .strip_suffix(".nc")
        .or_else(|| raw.strip_suffix(".NC"))
        .unwrap_or(raw);
    let segs: Vec<&str> = stem.split('-').collect();
    let norm_tok = |s: Option<&&str>| -> String {
        match s.map(|v| v.trim()).unwrap_or("") {
            "[SHEET]" | "[Stt]" => "[Stt]".into(),
            "[MATERIAL]" | "[Map]" => "[Map]".into(),
            "[THICKNESS]" | "[dt]" => "[dt]".into(),
            "[MACHINE]" | "[May]" => "[May]".into(),
            _ => String::new(),
        }
    };
    let mut p1 = norm_tok(segs.first());
    let mut p2 = norm_tok(segs.get(1));
    let mut p3 = norm_tok(segs.get(2));
    if p1.is_empty() && p2.is_empty() && p3.is_empty() {
        p1 = "[Stt]".into();
        p2 = "[Map]".into();
    }

    let tok_label = |t: &str| match t {
        "[Stt]" => "[Stt] (Số thứ tự)",
        "[Map]" => "[Map] (Vật liệu)",
        "[dt]" => "[dt] (Độ dày tấm)",
        "[May]" => "[M.01] (Mã máy)",
        _ => "(Để trống)",
    };

    let mut changed = false;
    ui.label(bold_text("Tên File (.nc)", 11.5).color(COLOR_INK));
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        for (idx, part_ref) in [(1, &mut p1), (2, &mut p2), (3, &mut p3)] {
            egui::ComboBox::from_id_salt(("fn_part", idx))
                .width(120.0)
                .selected_text(tok_label(part_ref))
                .show_ui(ui, |ui| {
                    for opt in ["[Stt]", "[Map]", "[dt]", "[May]", ""] {
                        changed |= ui
                            .selectable_value(part_ref, opt.to_string(), tok_label(opt))
                            .changed();
                    }
                });
            if idx < 3 {
                ui.label(bold_text("-", 12.0).color(COLOR_MUTED));
            }
        }
        ui.label(bold_text(".nc", 12.0).color(COLOR_MUTED));
    });

    let active_parts: Vec<&str> = [p1.as_str(), p2.as_str(), p3.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    let preview_name = if active_parts.is_empty() {
        "[Stt].nc".to_string()
    } else {
        format!("{}.nc", active_parts.join("-"))
    };
    if changed {
        prof.file_name = preview_name.clone();
    }
    ui.label(
        egui::RichText::new(format!("Xem trước: {preview_name}"))
            .size(11.0)
            .color(COLOR_MUTED),
    );
    changed
}

fn draw_cnc_machine_params_inline(
    ui: &mut egui::Ui,
    prof: &mut CncProfile,
    active_idx: usize,
) -> bool {
    let mut changed = false;

    egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .stroke(Stroke::new(1.0, COLOR_LINE))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.label(bold_text("Thông Số Máy", 12.5).color(COLOR_INK));
            ui.add_space(6.0);

            ui.columns(3, |cols| {
                let draw_mm = |col: &mut egui::Ui, lbl: &str, id: &str, v: &mut f64| {
                    col.label(bold_text(lbl, 11.5).color(COLOR_INK));
                    let mut c = false;
                    col.horizontal(|ui| {
                        c = num_box(
                            ui,
                            (id, active_idx),
                            (ui.available_width() - 36.0).max(60.0),
                            v,
                            0.0,
                            6000.0,
                        );
                        ui.label(egui::RichText::new("mm").size(11.0).color(COLOR_MUTED));
                    });
                    col.add_space(6.0);
                    c
                };

                changed |= draw_mm(&mut cols[0], "Khe Hở Chi Tiết", "cm_sg", &mut prof.safe_gap);
                changed |= draw_mm(&mut cols[0], "Dài Khổ Ván", "cm_sh", &mut prof.sheet_height);

                changed |= draw_mm(&mut cols[1], "Hở Cách Viền", "cm_em", &mut prof.edge_margin);
                cols[1].label(bold_text("Chiều Vân Ván", 11.5).color(COLOR_INK));
                let axis_lbl = if prof.sheet_grain_axis.eq_ignore_ascii_case("X") {
                    "Theo Trục X (Rộng Ván)"
                } else {
                    "Theo Trục Y (Dài Ván)"
                };
                egui::ComboBox::from_id_salt(("cm_grain_axis", active_idx))
                    .width(cols[1].available_width().max(120.0))
                    .selected_text(axis_lbl)
                    .show_ui(&mut cols[1], |ui| {
                        changed |= ui
                            .selectable_value(
                                &mut prof.sheet_grain_axis,
                                "Y".into(),
                                "Theo Trục Y (Dài Ván)",
                            )
                            .changed();
                        changed |= ui
                            .selectable_value(
                                &mut prof.sheet_grain_axis,
                                "X".into(),
                                "Theo Trục X (Rộng Ván)",
                            )
                            .changed();
                    });

                changed |= draw_mm(&mut cols[2], "Rộng Khổ Ván", "cm_sw", &mut prof.sheet_width);
            });

            ui.add_space(4.0);
            changed |= draw_file_name_parts_editor(ui, prof);
        });

    changed
}

fn draw_cnc_modals(
    ctx: &egui::Context,
    studio: &mut StudioState,
    ng: &mut NestingGcodeState,
    cfg_ui: &mut SettingsTabState,
) {
    // Cụm Khoan 9 Mũi (Gang Drill) Modal
    if cfg_ui.drill_modal.open {
        let mut keep_open = true;
        egui::Window::new("Cụm Khoan 9 Mũi (Gang Drill)")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut keep_open)
            .show(ctx, |ui| {
                ui.set_min_width(540.0);
                let draft = &mut cfg_ui.drill_modal.draft;
                draft.ensure_9_slots();

                ui.horizontal(|ui| {
                    ui.label(bold_text("Bố trí cụm khoan:", 12.0).color(COLOR_INK));
                    for (val, lbl) in [
                        ("reverse", "Nghịch (Y Phải)"),
                        ("forward", "Thuận (Y Trái)"),
                    ] {
                        let act = draft.layout == val;
                        let btn = if act {
                            mn_primary_button(lbl, 11.5)
                        } else {
                            mn_secondary_button(lbl, 11.5)
                        };
                        if ui.add(btn).clicked() {
                            draft.layout = val.into();
                        }
                    }
                });

                ui.add_space(6.0);
                // X row (0..5)
                ui.label(bold_text("Trục X (5 Mũi Ngang — Khoảng cách 32mm)", 11.5).color(COLOR_MUTED));
                ui.horizontal(|ui| {
                    for i in 0..5 {
                        let slot = &draft.drills[i];
                        let sel = cfg_ui.drill_modal.active_slot_idx == i;
                        let configured = !slot.tool_name.trim().is_empty() || slot.diameter > 0.0;
                        let lbl = if configured {
                            format!("{}\nØ{}", slot.id, fmt_clean(slot.diameter))
                        } else {
                            slot.id.clone()
                        };
                        let btn = if sel {
                            mn_primary_button(&lbl, 11.0)
                        } else if configured {
                            egui::Button::new(bold_text(&lbl, 11.0).color(COLOR_PRIMARY_DARK))
                                .fill(COLOR_PRIMARY_SOFT)
                                .stroke(Stroke::new(1.0, COLOR_PRIMARY))
                        } else {
                            mn_secondary_button(&lbl, 11.0)
                        };
                        if ui.add_sized([72.0, 36.0], btn).clicked() {
                            cfg_ui.drill_modal.active_slot_idx = i;
                        }
                    }
                });

                ui.add_space(8.0);
                ui.horizontal_top(|ui| {
                    // Editor panel
                    let si = cfg_ui.drill_modal.active_slot_idx.min(8);
                    egui::Frame::new()
                        .fill(COLOR_PANEL_SUB)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_width(340.0);
                            let slot = &mut draft.drills[si];
                            ui.label(
                                bold_text(format!("Thiết Lập Mũi [{}]", slot.id), 12.0)
                                    .color(COLOR_INK),
                            );
                            ui.add_space(4.0);
                            ui.columns(2, |cols| {
                                cols[0].label(bold_text("Tên Dao", 11.0).color(COLOR_INK));
                                cols[0].add(
                                    egui::TextEdit::singleline(&mut slot.tool_name)
                                        .desired_width(145.0)
                                        .hint_text("VD: T21"),
                                );
                                cols[1].label(bold_text("Đường Kính (mm)", 11.0).color(COLOR_INK));
                                num_box(
                                    &mut cols[1],
                                    ("dm_dia", si),
                                    145.0,
                                    &mut slot.diameter,
                                    0.0,
                                    50.0,
                                );
                            });
                            ui.add_space(4.0);
                            ui.label(bold_text("Lệnh Thay Dao Cụm Khoan", 11.0).color(COLOR_INK));
                            ui.add_sized(
                                [320.0, 58.0],
                                egui::TextEdit::multiline(&mut slot.tool_change_block)
                                    .font(FontId::monospace(11.0)),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.label(bold_text("Tắt Động Cơ:", 11.0).color(COLOR_INK));
                                ui.add(
                                    egui::TextEdit::singleline(&mut slot.close_cmd)
                                        .desired_width(90.0)
                                        .hint_text("M05"),
                                );
                                ui.checkbox(&mut slot.is_anchor, "Mũi Chuẩn (Anchor)");
                            });
                            ui.add_space(4.0);
                            if ui.add(mn_secondary_button("Xóa / Đặt lại mũi này", 11.0)).clicked() {
                                slot.tool_name.clear();
                                slot.diameter = 0.0;
                                slot.tool_change_block.clear();
                                slot.close_cmd.clear();
                                slot.is_anchor = false;
                            }
                        });

                    ui.add_space(8.0);
                    // Y column (5..9)
                    ui.vertical(|ui| {
                        ui.label(bold_text("Trục Y (4 Mũi)", 11.0).color(COLOR_MUTED));
                        for i in 5..9 {
                            let slot = &draft.drills[i];
                            let sel = cfg_ui.drill_modal.active_slot_idx == i;
                            let configured =
                                !slot.tool_name.trim().is_empty() || slot.diameter > 0.0;
                            let lbl = if configured {
                                format!("{} Ø{}", slot.id, fmt_clean(slot.diameter))
                            } else {
                                slot.id.clone()
                            };
                            let btn = if sel {
                                mn_primary_button(&lbl, 11.0)
                            } else if configured {
                                egui::Button::new(bold_text(&lbl, 11.0).color(COLOR_PRIMARY_DARK))
                                    .fill(COLOR_PRIMARY_SOFT)
                                    .stroke(Stroke::new(1.0, COLOR_PRIMARY))
                            } else {
                                mn_secondary_button(&lbl, 11.0)
                            };
                            if ui.add_sized([110.0, 32.0], btn).clicked() {
                                cfg_ui.drill_modal.active_slot_idx = i;
                            }
                            ui.add_space(4.0);
                        }
                    });
                });

                ui.add_space(8.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(mn_primary_button("Lưu Cụm Khoan", 12.0)).clicked() {
                        draft.enabled = draft.configured_count() > 0;
                        ng.active_profile_mut().drilling_block = draft.clone();
                        ng.plan_dirty = true;
                        cfg_ui.drill_modal.open = false;
                        studio.notify("Đã lưu cấu hình cụm khoan 9 mũi.", false);
                    }
                    if ui.add(mn_secondary_button("Đóng", 12.0)).clicked() {
                        cfg_ui.drill_modal.open = false;
                    }
                    if ui.add(mn_danger_button("Xóa Cụm Khoan", 12.0)).clicked() {
                        ng.active_profile_mut().drilling_block =
                            DrillingBlockConfig::default_9_spindle();
                        cfg_ui.drill_modal.open = false;
                        studio.notify("Đã tắt cụm khoan.", false);
                    }
                });
            });
        if !keep_open {
            cfg_ui.drill_modal.open = false;
        }
    }
}

pub type WorkflowSettingsDrawer<'a> = &'a mut dyn FnMut(&mut egui::Ui, &mut StudioState);

fn draw_cnc_page(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    ng: &mut NestingGcodeState,
    cfg_ui: &mut SettingsTabState,
    mut wf_drawer: Option<WorkflowSettingsDrawer<'_>>,
) {
    let page_w = ui.available_width();
    draw_card_title_bar(ui, page_w, "Cài Đặt CNC");

    egui::Frame::new()
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            let avail = ui.available_size();
            let body_h = avail.y.max(280.0);
            let total_w = avail.x.max(640.0);
            let list_outer_w = 196.0_f32;
            let right_area_w = (total_w - list_outer_w - 12.0).max(400.0);

            let mut pick_profile: Option<usize> = None;
            let mut duplicate_profile = false;
            let mut delete_profile = false;
            let mut add_new_profile = false;

            ui.horizontal_top(|ui| {
                // Left Machine List Panel
                egui::Frame::new()
                    .fill(Color32::WHITE)
                    .stroke(Stroke::new(1.0, COLOR_LINE))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            let inner_w = list_outer_w - 14.0;
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.set_min_height((body_h - 14.0).max(220.0));

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let btn_dup = egui::Button::new(
                                    bold_text("Nhân bản", 10.5).color(Color32::WHITE),
                                )
                                .fill(COLOR_PRIMARY)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(3));
                                if ui.add_sized([62.0, 24.0], btn_dup).clicked() {
                                    duplicate_profile = true;
                                }

                                let btn_del = egui::Button::new(
                                    bold_text("Xóa", 10.5).color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(239, 68, 68))
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(3))
                                .min_size(egui::vec2(38.0, 24.0));
                                if ui.add_enabled(ng.profiles.len() > 1, btn_del).clicked() {
                                    delete_profile = true;
                                }

                                let btn_new = egui::Button::new(
                                    bold_text("Thêm mới", 10.5).color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(249, 115, 22))
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(3));
                                if ui.add_sized([68.0, 24.0], btn_new).clicked() {
                                    add_new_profile = true;
                                }
                            });

                            ui.add_space(6.0);
                            egui::ScrollArea::vertical()
                                .id_salt("cnc_machine_list_scroll")
                                .max_height((body_h - 50.0).max(160.0))
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (i, p) in ng.profiles.iter().enumerate() {
                                        let active = i == ng.active_profile_idx;
                                        let row_w = ui.available_width().max(120.0);
                                        let (rect, resp) = ui.allocate_exact_size(
                                            egui::vec2(row_w, 27.0),
                                            Sense::click(),
                                        );
                                        if resp.hovered() {
                                            ui.ctx()
                                                .set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        let painter = ui.painter();
                                        if active {
                                            painter.rect_filled(
                                                rect,
                                                CornerRadius::ZERO,
                                                COLOR_PRIMARY_SOFT,
                                            );
                                            painter.hline(
                                                rect.x_range(),
                                                rect.bottom() - 0.5,
                                                Stroke::new(1.5, COLOR_PRIMARY_DARK),
                                            );
                                        } else if resp.hovered() {
                                            painter.rect_filled(
                                                rect,
                                                CornerRadius::ZERO,
                                                COLOR_PANEL_SUB,
                                            );
                                        }
                                        let display_name = if p.name.trim().is_empty() {
                                            "(Chưa đặt tên)"
                                        } else {
                                            p.name.as_str()
                                        };
                                        let text_col = if active {
                                            COLOR_PRIMARY_DARK
                                        } else {
                                            COLOR_INK
                                        };
                                        let text_font = if active {
                                            bold_font(12.0)
                                        } else {
                                            FontId::proportional(12.0)
                                        };
                                        painter
                                            .with_clip_rect(rect.shrink2(egui::vec2(6.0, 0.0)))
                                            .text(
                                                Pos2::new(rect.left() + 6.0, rect.center().y),
                                                Align2::LEFT_CENTER,
                                                display_name,
                                                text_font,
                                                text_col,
                                            );
                                        if resp.clicked() {
                                            pick_profile = Some(i);
                                        }
                                    }
                                });
                        });
                    });

                let reset_label_transient = |cfg: &mut SettingsTabState| {
                    cfg.selected_line_idx = None;
                    cfg.dragging_item = None;
                    cfg.label_draw_state = LabelLineDrawState::Idle;
                };
                if let Some(i) = pick_profile
                    && i != ng.active_profile_idx
                {
                    ng.select_profile_index(i);
                    reset_label_transient(cfg_ui);
                }
                if duplicate_profile {
                    let mut dup = ng.active_profile().clone();
                    dup.id = cfg_ui.next_id("cnc_copy");
                    dup.name = format!("{} (Bản sao)", dup.name);
                    ng.profiles.push(dup);
                    let idx = ng.profiles.len() - 1;
                    ng.select_profile_index(idx);
                    reset_label_transient(cfg_ui);
                    studio.notify("Đã nhân bản máy CNC.", false);
                }
                if delete_profile && ng.profiles.len() > 1 {
                    let idx = ng.active_profile_idx;
                    ng.profiles.remove(idx);
                    let next_idx = idx.min(ng.profiles.len() - 1);
                    ng.select_profile_index(next_idx);
                    reset_label_transient(cfg_ui);
                    studio.notify("Đã xóa máy CNC.", false);
                }
                if add_new_profile {
                    let mut new_prof = CncProfile::default_composite_cnc();
                    new_prof.id = cfg_ui.next_id("cnc_new");
                    new_prof.name = format!("Máy CNC {}", ng.profiles.len() + 1);
                    ng.profiles.push(new_prof);
                    let idx = ng.profiles.len() - 1;
                    ng.select_profile_index(idx);
                    reset_label_transient(cfg_ui);
                    studio.notify("Đã thêm máy CNC mới.", false);
                }

                ui.add_space(10.0);

                // Right Main Area: Top folder tabs + Single workspace
                ui.vertical(|ui| {
                    ui.set_min_width(right_area_w);
                    ui.set_max_width(right_area_w);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    ui.horizontal(|ui| {
                        let mut tabs: Vec<(CncSubTab, &str, f32)> = vec![
                            (CncSubTab::Tools, "Dao cụ", 78.0_f32),
                            (CncSubTab::HeaderFooter, "Header & Footer", 128.0_f32),
                            (CncSubTab::Labels, "Tem Nhãn", 96.0_f32),
                        ];
                        if wf_drawer.is_some() {
                            tabs.push((CncSubTab::WorkflowSync, "Đồng bộ Quy trình", 136.0_f32));
                        }
                        for (st, lbl, tab_w) in tabs {
                            let act = cfg_ui.cnc_sub_tab == st;
                            let (tab_rect, resp) =
                                ui.allocate_exact_size(egui::vec2(tab_w, 30.0), Sense::click());
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let painter = ui.painter();
                            if act {
                                painter.rect_filled(
                                    tab_rect,
                                    CornerRadius {
                                        nw: 4,
                                        ne: 4,
                                        sw: 0,
                                        se: 0,
                                    },
                                    Color32::WHITE,
                                );
                                let border = Stroke::new(1.0, COLOR_LINE);
                                painter.line_segment(
                                    [tab_rect.left_bottom(), tab_rect.left_top()],
                                    border,
                                );
                                painter.line_segment(
                                    [tab_rect.left_top(), tab_rect.right_top()],
                                    border,
                                );
                                painter.line_segment(
                                    [tab_rect.right_top(), tab_rect.right_bottom()],
                                    border,
                                );
                            } else if resp.hovered() {
                                painter.rect_filled(
                                    tab_rect,
                                    CornerRadius {
                                        nw: 4,
                                        ne: 4,
                                        sw: 0,
                                        se: 0,
                                    },
                                    Color32::from_rgb(241, 245, 249),
                                );
                            }
                            painter.text(
                                tab_rect.center(),
                                Align2::CENTER_CENTER,
                                lbl,
                                if act {
                                    bold_font(12.0)
                                } else {
                                    FontId::proportional(12.0)
                                },
                                if act { COLOR_INK } else { COLOR_MUTED },
                            );
                            if resp.clicked() {
                                cfg_ui.cnc_sub_tab = st;
                            }
                            ui.add_space(2.0);
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(mn_primary_button("Lưu", 11.5)).clicked() {
                                save_all_settings(studio, ng, cfg_ui);
                            }
                            if ui
                                .add(mn_secondary_button("Load File.NC", 11.5))
                                .on_hover_text(
                                    "Chọn file .NC để tự động phân tích và cài đặt máy CNC",
                                )
                                .clicked()
                                && let Some(path) = rfd::FileDialog::new()
                                    .add_filter("CNC NC", &["nc", "tap", "cnc", "txt"])
                                    .pick_file()
                            {
                                match fs::read_to_string(&path) {
                                    Ok(txt) => {
                                        let msg = apply_nc_file_analysis(
                                            &txt,
                                            ng.active_profile_mut(),
                                        );
                                        ng.nesting_cfg =
                                            NestingRunConfig::from_profile(ng.active_profile());
                                        ng.plan_dirty = true;
                                        studio.notify(msg, false);
                                    }
                                    Err(e) => {
                                        studio.notify(format!("Lỗi đọc file .NC: {e}"), true)
                                    }
                                }
                            }
                        });
                    });

                    let card_margin = if cfg_ui.cnc_sub_tab == CncSubTab::Labels {
                        Margin::same(0)
                    } else {
                        Margin::same(12)
                    };
                    egui::Frame::new()
                        .fill(Color32::WHITE)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(card_margin)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            let right_scroll_h = (body_h - 60.0).max(180.0);
                            if cfg_ui.cnc_sub_tab == CncSubTab::Labels {
                                draw_label_designer_inline(
                                    ui,
                                    studio,
                                    ng,
                                    cfg_ui,
                                    (right_area_w - 2.0).max(380.0),
                                    (body_h - 36.0).max(420.0),
                                );
                            } else {
                                egui::ScrollArea::vertical()
                                    .id_salt("cnc_right_page_scroll")
                                    .max_height(right_scroll_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        let active_idx = ng.active_profile_idx;
                                        let mut changed = false;

                                        {
                                            let prof = ng.active_profile_mut();
                                            ui.horizontal(|ui| {
                                                ui.label(bold_text("Tên", 12.0).color(COLOR_INK));
                                                ui.add_space(10.0);
                                                let name_w =
                                                    (ui.available_width() - 92.0).max(150.0);
                                                changed |= ui
                                                    .add(
                                                        egui::TextEdit::singleline(&mut prof.name)
                                                            .desired_width(name_w)
                                                            .hint_text("Nhập tên máy CNC"),
                                                    )
                                                    .changed();
                                                egui::ComboBox::from_id_salt((
                                                    "cnc_machine_code_cb",
                                                    active_idx,
                                                ))
                                                .width(74.0)
                                                .selected_text(
                                                    if prof.machine_code.trim().is_empty() {
                                                        "M.01"
                                                    } else {
                                                        prof.machine_code.as_str()
                                                    },
                                                )
                                                .show_ui(ui, |ui| {
                                                    for mc in [
                                                        "M.01", "M.02", "M.03", "M.04", "M.05",
                                                    ] {
                                                        changed |= ui
                                                            .selectable_value(
                                                                &mut prof.machine_code,
                                                                mc.to_string(),
                                                                mc,
                                                            )
                                                            .changed();
                                                    }
                                                });
                                            });
                                        }

                                        ui.add_space(6.0);
                                        match cfg_ui.cnc_sub_tab {
                                            CncSubTab::Tools => {
                                                changed |= draw_cnc_tools_inline(ui, ng, cfg_ui);
                                            }
                                            CncSubTab::HeaderFooter => {
                                                changed |= draw_cnc_header_footer(ui, ng);
                                                ui.add_space(12.0);
                                                let prof = ng.active_profile_mut();
                                                changed |= draw_cnc_machine_params_inline(
                                                    ui, prof, active_idx,
                                                );
                                            }
                                            CncSubTab::Labels => {}
                                            CncSubTab::WorkflowSync => {
                                                if let Some(drawer) = wf_drawer.as_mut() {
                                                    drawer(ui, studio);
                                                }
                                            }
                                        }

                                        if changed {
                                            ng.nesting_cfg =
                                                NestingRunConfig::from_profile(ng.active_profile());
                                            ng.plan_dirty = true;
                                        }
                                    });
                            }
                        });
                });
            });
        });
}

const LABEL_MENU_ITEMS: [(&str, &str); 19] = [
    ("general", "Thông Tin Chung"),
    ("part_name", "Tên Chi Tiết"),
    ("group_name", "Tên Nhóm"),
    ("room_name", "Tên Phòng"),
    ("company_name", "Vật Liệu"),
    ("company", "Tên Công Ty"),
    ("sheet_id", "ID Tấm"),
    ("part_id", "ID Chi Tiết"),
    ("part_dimensions", "Kích Thước"),
    ("horizontal_holes", "Kích Thước Lỗ Ngang"),
    ("sheet", "Sơ Đồ Nesting"),
    ("part", "Sơ Đồ Chi Tiết"),
    ("qr_code", "Mã QR"),
    ("edge_banding", "Nẹp"),
    ("package_bundle", "Số Kiện"),
    ("product_number", "Số Sản Phẩm"),
    ("part_count", "Số Lượng chi tiết / sản phẩm"),
    ("sheet_thickness", "Độ Dày Tấm"),
    ("project_name", "Tên Công Trình"),
];

fn label_selection_key(sel: &LabelDesignerSelection) -> &'static str {
    match sel {
        LabelDesignerSelection::General => "general",
        LabelDesignerSelection::Sheet => "sheet",
        LabelDesignerSelection::Part => "part",
        LabelDesignerSelection::QrCode => "qr_code",
        LabelDesignerSelection::EdgeBanding => "edge_banding",
        LabelDesignerSelection::Field(k) => {
            for &(id, _) in &LABEL_MENU_ITEMS {
                if id == k.as_str() {
                    return id;
                }
            }
            "general"
        }
    }
}

fn label_selection_title(sel: &LabelDesignerSelection) -> &'static str {
    let key = label_selection_key(sel);
    LABEL_MENU_ITEMS
        .iter()
        .find(|&&(k, _)| k == key)
        .map(|&(_, lbl)| lbl)
        .unwrap_or("Thông Tin Chung")
}

fn draw_box_shape_editor(
    ui: &mut egui::Ui,
    id_prefix: &str,
    prof_idx: usize,
    tpl_idx: usize,
    shape: &mut LabelBoxShape,
) {
    ui.columns(2, |cols| {
        let cw = (cols[0].available_width() - 6.0).max(54.0);
        cols[0].label(bold_text("Rộng (mm)", 10.5).color(COLOR_MUTED));
        num_box(
            &mut cols[0],
            (id_prefix, "w", prof_idx, tpl_idx),
            cw,
            &mut shape.width,
            1.0,
            200.0,
        );
        cols[0].add_space(4.0);
        cols[0].label(bold_text("X (mm)", 10.5).color(COLOR_MUTED));
        num_box(
            &mut cols[0],
            (id_prefix, "x", prof_idx, tpl_idx),
            cw,
            &mut shape.x,
            -50.0,
            300.0,
        );

        let cw1 = (cols[1].available_width() - 6.0).max(54.0);
        cols[1].label(bold_text("Cao (mm)", 10.5).color(COLOR_MUTED));
        num_box(
            &mut cols[1],
            (id_prefix, "h", prof_idx, tpl_idx),
            cw1,
            &mut shape.height,
            1.0,
            200.0,
        );
        cols[1].add_space(4.0);
        cols[1].label(bold_text("Y (mm)", 10.5).color(COLOR_MUTED));
        num_box(
            &mut cols[1],
            (id_prefix, "y", prof_idx, tpl_idx),
            cw1,
            &mut shape.y,
            -50.0,
            300.0,
        );
    });
    ui.add_space(4.0);
    ui.label(bold_text("Xoay (°)", 10.5).color(COLOR_MUTED));
    let full_w = (ui.available_width() - 6.0).max(120.0);
    num_box(
        ui,
        (id_prefix, "rot", prof_idx, tpl_idx),
        full_w,
        &mut shape.rotate,
        -360.0,
        360.0,
    );
    ui.add_space(4.0);
    ui.checkbox(&mut shape.visible, "Hiển Thị");
    ui.checkbox(&mut shape.center_in_region, "Giữa vùng");
}

fn draw_field_property_editor(
    ui: &mut egui::Ui,
    prof_idx: usize,
    tpl_idx: usize,
    f: &mut LabelFieldItem,
) {
    let full_w = (ui.available_width() - 6.0).max(120.0);
    ui.label(bold_text("Tên Hiển Thị", 10.5).color(COLOR_MUTED));
    ui.add(egui::TextEdit::singleline(&mut f.text).desired_width(full_w));
    ui.add_space(5.0);

    ui.columns(2, |cols| {
        let cw0 = (cols[0].available_width() - 6.0).max(54.0);
        cols[0].label(bold_text("Cỡ Chữ", 10.5).color(COLOR_MUTED));
        num_box(
            &mut cols[0],
            ("lf_sz", prof_idx, tpl_idx, &f.key),
            cw0,
            &mut f.size,
            3.0,
            64.0,
        );
        cols[0].add_space(4.0);
        cols[0].label(bold_text("X (mm)", 10.5).color(COLOR_MUTED));
        num_box(
            &mut cols[0],
            ("lf_x", prof_idx, tpl_idx, &f.key),
            cw0,
            &mut f.x,
            -50.0,
            300.0,
        );

        let cw1 = (cols[1].available_width() - 6.0).max(54.0);
        cols[1].label(bold_text("Xoay (°)", 10.5).color(COLOR_MUTED));
        num_box(
            &mut cols[1],
            ("lf_r", prof_idx, tpl_idx, &f.key),
            cw1,
            &mut f.rotate,
            -360.0,
            360.0,
        );
        cols[1].add_space(4.0);
        cols[1].label(bold_text("Y (mm)", 10.5).color(COLOR_MUTED));
        num_box(
            &mut cols[1],
            ("lf_y", prof_idx, tpl_idx, &f.key),
            cw1,
            &mut f.y,
            -50.0,
            300.0,
        );
    });

    ui.add_space(6.0);
    ui.checkbox(&mut f.visible, "Hiển Thị");
    ui.checkbox(&mut f.bold, "In Đậm");
    ui.checkbox(&mut f.center_in_region, "Giữa vùng");

    if matches!(
        f.key.as_str(),
        "sheet_id" | "part_id" | "package_bundle" | "product_number" | "part_count"
    ) {
        ui.checkbox(&mut f.only_number, "Chỉ hiện số (1-999)");
        ui.checkbox(&mut f.black_box, "Bôi đen");
    }
    if f.key == "part_dimensions" {
        ui.checkbox(&mut f.show_thickness, "Độ Dày Tấm");
        ui.checkbox(&mut f.two_lines, "Chia 2 dòng (Trên Rộng / Dưới Dài)");
    }
    if f.key == "horizontal_holes" {
        ui.add_space(4.0);
        ui.label(bold_text("Kiểu Đo Lỗ Ngang", 10.5).color(COLOR_MUTED));
        let lbl = if f.dim_type == "from_front" {
            "Dim từ cạnh trước"
        } else {
            "Dim từ 2 cạnh vào trong"
        };
        egui::ComboBox::from_id_salt(("lp_dim_type_cb", prof_idx, tpl_idx))
            .width(full_w)
            .selected_text(lbl)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut f.dim_type,
                    "both_edges".into(),
                    "Dim từ 2 cạnh vào trong",
                );
                ui.selectable_value(&mut f.dim_type, "from_front".into(), "Dim từ cạnh trước");
            });
        ui.add_space(4.0);
        ui.label(bold_text("Khoảng Cách Offset (mm)", 10.5).color(COLOR_MUTED));
        num_box(ui, ("lf_hoff", prof_idx, tpl_idx), full_w, &mut f.hole_offset, 2.0, 20.0);
    }

    ui.add_space(4.0);
    ui.label(bold_text("Số Ký Tự / Dòng (0: Tự động)", 10.5).color(COLOR_MUTED));
    let mut wc_i32 = f.wrap_chars as i32;
    if ui
        .add(egui::DragValue::new(&mut wc_i32).range(0..=120).speed(0.2))
        .changed()
    {
        f.wrap_chars = wc_i32.max(0) as usize;
    }
}

#[derive(Debug, Clone, Copy)]
struct LabelCellRegion {
    cx: f64,
    cy: f64,
}

fn find_label_cell_region(
    px: f64,
    py: f64,
    draw_w: f64,
    draw_h: f64,
    border_offset: f64,
    lines: &[LabelLine],
) -> LabelCellRegion {
    let b_off = border_offset.max(0.0);
    let mut x1 = b_off;
    let mut x2 = (draw_w - b_off).max(b_off + 1.0);
    let mut y1 = b_off;
    let mut y2 = (draw_h - b_off).max(b_off + 1.0);
    let qx = px.clamp(x1 + 0.05, (x2 - 0.05).max(x1 + 0.05));
    let qy = py.clamp(y1 + 0.05, (y2 - 0.05).max(y1 + 0.05));
    for l in lines {
        let (lx1, ly1, lx2, ly2) = (l.x1, l.y1, l.x2, l.y2);
        if (lx2 - lx1).abs() >= (ly2 - ly1).abs() {
            let lo = lx1.min(lx2) - 1.2;
            let hi = lx1.max(lx2) + 1.2;
            if qx >= lo && qx <= hi {
                if ly1 <= qy + 0.05 && ly1 > y1 {
                    y1 = ly1;
                } else if ly1 > qy + 0.05 && ly1 < y2 {
                    y2 = ly1;
                }
            }
        } else {
            let lo = ly1.min(ly2) - 1.2;
            let hi = ly1.max(ly2) + 1.2;
            if qy >= lo && qy <= hi {
                if lx1 <= qx + 0.05 && lx1 > x1 {
                    x1 = lx1;
                } else if lx1 > qx + 0.05 && lx1 < x2 {
                    x2 = lx1;
                }
            }
        }
    }
    LabelCellRegion {
        cx: (x1 + x2) * 0.5,
        cy: (y1 + y2) * 0.5,
    }
}

#[allow(clippy::too_many_arguments)]
fn center_shape_in_cell(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rot_deg: f64,
    draw_w: f64,
    draw_h: f64,
    border_offset: f64,
    lines: &[LabelLine],
) -> (f64, f64) {
    let rad = rot_deg.to_radians();
    let ox = (w * 0.5) * rad.cos() + (h * 0.5) * rad.sin();
    let oy = (h * 0.5) * rad.cos() - (w * 0.5) * rad.sin();
    let cell = find_label_cell_region(x + ox, y + oy, draw_w, draw_h, border_offset, lines);
    (cell.cx - ox, cell.cy - oy)
}

fn resolve_label_designer_text(f: &LabelFieldItem) -> String {
    let raw = f.text.trim();
    let mut txt = if !raw.is_empty() {
        raw.to_string()
    } else {
        match f.key.as_str() {
            "part_name" => "Tên Chi Tiết",
            "group_name" => "Tên Nhóm",
            "room_name" => "Tên Phòng",
            "company_name" => "Vật Liệu",
            "company" => "Tên Công Ty",
            "project_name" => "Tên Công Trình",
            "sheet_id" => "9",
            "part_id" => "999",
            "part_dimensions" => "1000 x 1000",
            "sheet_thickness" => "17",
            "package_bundle" => "Số Kiện",
            "product_number" => "Số Sản Phẩm",
            "part_count" => "Số Lượng",
            _ => "",
        }
        .to_string()
    };

    if f.key == "part_dimensions" && f.two_lines {
        let parts: Vec<&str> = txt
            .split(['x', 'X', '*', '×'])
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() >= 2 {
            txt = format!("{}\n{}", parts[0], parts[1]);
        }
    } else if f.wrap_chars > 0 && !txt.contains('\n') {
        let chars: Vec<char> = txt.chars().collect();
        if chars.len() > f.wrap_chars {
            txt = chars
                .chunks(f.wrap_chars)
                .map(|c| c.iter().collect::<String>())
                .collect::<Vec<_>>()
                .join("\n");
        }
    }

    txt
}

fn draw_dotted_stage_bg(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, Color32::from_rgb(248, 250, 252));
    let dot_col = Color32::from_rgb(203, 213, 225);
    let step = 16.0_f32;
    let mut y = rect.top() + 8.0;
    while y < rect.bottom() {
        let mut x = rect.left() + 8.0;
        while x < rect.right() {
            painter.circle_filled(Pos2::new(x, y), 1.0, dot_col);
            x += step;
        }
        y += step;
    }
}

fn draw_label_designer_inline(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    ng: &mut NestingGcodeState,
    cfg_ui: &mut SettingsTabState,
    avail_w: f32,
    avail_h: f32,
) {
    let designer_h = avail_h.max(420.0);
    let left_panel_w = (avail_w * 0.36).clamp(330.0, 395.0);
    let preview_w = (avail_w - left_panel_w - 4.0).max(240.0);
    let active_prof_idx = ng.active_profile_idx;
    let fallback_labels = cfg_ui.label_settings.clone();
    let mut save_requested = false;

    {
        let label_store = ng
            .active_profile_mut()
            .ensure_label_settings(&fallback_labels);

        ui.horizontal_top(|ui| {
            // LEFT: Template Manager + Tùy Chỉnh + Property Inspector
            egui::Frame::new()
                .fill(COLOR_PANEL)
                .inner_margin(Margin::same(0))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(left_panel_w);
                        ui.set_min_height(designer_h);

                        // Top Template Manager Bar (2 rows matching plugin)
                        let hdr_resp = egui::Frame::new()
                            .fill(COLOR_PANEL_SUB)
                            .inner_margin(Margin::symmetric(8, 7))
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.set_min_width(left_panel_w - 16.0);
                                    ui.horizontal(|ui| {
                                        ui.label(bold_text("Mẫu:", 11.5).color(COLOR_INK));
                                        let fmt_tpl_opt = |t: &LabelTemplateConfig| {
                                            let star = if t.is_default { " ★" } else { "" };
                                            format!(
                                                "{}{} ({} × {} mm)",
                                                t.name,
                                                star,
                                                fmt_clean(t.width),
                                                fmt_clean(t.height)
                                            )
                                        };
                                        let cur_name = fmt_tpl_opt(label_store.active_template());
                                        let mut picked_id = label_store.active_template_id.clone();
                                        egui::ComboBox::from_id_salt((
                                            "lp_mgr_tpl_sel",
                                            active_prof_idx,
                                        ))
                                        .width((left_panel_w - 58.0).max(160.0))
                                        .selected_text(cur_name)
                                        .show_ui(ui, |ui| {
                                            for t in &label_store.templates {
                                                ui.selectable_value(
                                                    &mut picked_id,
                                                    t.id.clone(),
                                                    fmt_tpl_opt(t),
                                                );
                                            }
                                        });
                                        if picked_id != label_store.active_template_id {
                                            label_store.active_template_id = picked_id;
                                            cfg_ui.selected_line_idx = None;
                                        }
                                    });

                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        if ui.add(mn_secondary_button("+", 11.0)).clicked() {
                                            let mut tpl = LabelTemplateConfig::preset_60x40();
                                            let n = label_store.templates.len() + 1;
                                            tpl.id = cfg_ui.next_id("lbl_tpl");
                                            tpl.name = format!("Mẫu {n}");
                                            tpl.is_default = false;
                                            label_store.active_template_id = tpl.id.clone();
                                            label_store.templates.push(tpl);
                                            studio.notify("Đã thêm mẫu tem mới.", false);
                                        }
                                        if ui.add(mn_secondary_button("Nhân bản", 10.5)).clicked() {
                                            let mut dup = label_store.active_template().clone();
                                            dup.id = cfg_ui.next_id("lbl_copy");
                                            dup.name = format!("{} (Bản sao)", dup.name);
                                            dup.is_default = false;
                                            label_store.active_template_id = dup.id.clone();
                                            label_store.templates.push(dup);
                                            studio.notify("Đã nhân bản mẫu tem.", false);
                                        }
                                        if ui.add(mn_secondary_button("Nhập", 10.5)).clicked()
                                            && let Some(path) = rfd::FileDialog::new()
                                                .add_filter("JSON Mẫu Tem", &["json"])
                                                .pick_file()
                                            && let Ok(txt) = fs::read_to_string(&path)
                                            && let Ok(mut tpl) =
                                                serde_json::from_str::<LabelTemplateConfig>(&txt)
                                        {
                                            tpl.id = cfg_ui.next_id("lbl_imp");
                                            tpl.is_default = false;
                                            label_store.active_template_id = tpl.id.clone();
                                            label_store.templates.push(tpl);
                                            label_store.ensure_non_empty();
                                            studio.notify("Đã nhập mẫu tem từ JSON.", false);
                                        }
                                        if ui.add(mn_secondary_button("Xuất", 10.5)).clicked() {
                                            let active_tpl = label_store.active_template().clone();
                                            if let Some(path) = rfd::FileDialog::new()
                                                .set_file_name(format!("{}.json", active_tpl.id))
                                                .add_filter("JSON Mẫu Tem", &["json"])
                                                .save_file()
                                                && let Ok(json) =
                                                    serde_json::to_string_pretty(&active_tpl)
                                            {
                                                let _ = fs::write(&path, json.as_bytes());
                                                studio.notify("Đã xuất mẫu tem ra JSON.", false);
                                            }
                                        }
                                        if label_store.templates.len() > 1
                                            && ui.add(mn_danger_button("Xóa", 10.5)).clicked()
                                        {
                                            let idx = label_store.active_index();
                                            label_store.templates.remove(idx);
                                            label_store.ensure_non_empty();
                                            cfg_ui.selected_line_idx = None;
                                            studio.notify("Đã xóa mẫu tem.", false);
                                        }
                                        if ui.add(mn_primary_button("Lưu", 10.5)).clicked() {
                                            save_requested = true;
                                        }
                                    });
                                });
                            })
                            .response;
                        ui.painter().hline(
                            hdr_resp.rect.x_range(),
                            hdr_resp.rect.bottom(),
                            Stroke::new(1.0, COLOR_LINE),
                        );

                        // 2-column inner split: Menu (`Tùy Chỉnh`) | Property Inspector
                        let body_h = (designer_h - hdr_resp.rect.height() - 4.0).max(320.0);
                        let menu_col_w = 162.0_f32;
                        let prop_col_w = (left_panel_w - menu_col_w - 4.0).max(155.0);
                        let active_tpl_idx = label_store.active_index();

                        ui.horizontal_top(|ui| {
                            // Col 1: TÙY CHỈNH
                            egui::Frame::new()
                                .fill(COLOR_PANEL_SUB)
                                .inner_margin(Margin::same(0))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(menu_col_w);
                                        ui.set_min_height(body_h);

                                        let t_resp = egui::Frame::new()
                                            .fill(Color32::from_rgb(241, 245, 249))
                                            .inner_margin(Margin::symmetric(6, 5))
                                            .show(ui, |ui| {
                                                ui.set_min_width(menu_col_w - 12.0);
                                                ui.vertical_centered(|ui| {
                                                    ui.label(
                                                        bold_text("TÙY CHỈNH", 10.5)
                                                            .color(COLOR_MUTED),
                                                    );
                                                });
                                            })
                                            .response;
                                        ui.painter().hline(
                                            t_resp.rect.x_range(),
                                            t_resp.rect.bottom(),
                                            Stroke::new(1.0, COLOR_LINE),
                                        );

                                        let has_sub =
                                            label_store.templates[active_tpl_idx].create_sub_label;
                                        if has_sub {
                                            ui.horizontal(|ui| {
                                                for (is_sub, lbl) in
                                                    [(false, "Chính"), (true, "Phụ")]
                                                {
                                                    let act = cfg_ui.label_target_sub == is_sub;
                                                    let btn = if act {
                                                        mn_primary_button(lbl, 10.5)
                                                    } else {
                                                        mn_secondary_button(lbl, 10.5)
                                                    };
                                                    if ui
                                                        .add_sized(
                                                            [(menu_col_w - 8.0) * 0.5, 22.0],
                                                            btn,
                                                        )
                                                        .clicked()
                                                    {
                                                        cfg_ui.label_target_sub = is_sub;
                                                    }
                                                }
                                            });
                                        }

                                        let toggle_h = if has_sub { 26.0 } else { 0.0 };
                                        let list_h = (body_h - 74.0 - toggle_h).max(160.0);
                                        egui::ScrollArea::vertical()
                                            .id_salt(("lp_menu_scroll", active_prof_idx))
                                            .max_height(list_h)
                                            .show(ui, |ui| {
                                                for &(key, label) in &LABEL_MENU_ITEMS {
                                                    let active =
                                                        label_selection_key(&cfg_ui.label_sel)
                                                            == key;
                                                    let (fill, fg) = if active {
                                                        (COLOR_PRIMARY, Color32::WHITE)
                                                    } else {
                                                        (Color32::TRANSPARENT, COLOR_INK)
                                                    };
                                                    let btn = egui::Button::new(
                                                        egui::RichText::new(label)
                                                            .size(11.0)
                                                            .color(fg),
                                                    )
                                                    .fill(fill)
                                                    .stroke(Stroke::NONE)
                                                    .corner_radius(CornerRadius::same(4));
                                                    if ui
                                                        .add_sized([menu_col_w - 8.0, 23.0], btn)
                                                        .clicked()
                                                    {
                                                        cfg_ui.label_sel = match key {
                                                            "general" => {
                                                                LabelDesignerSelection::General
                                                            }
                                                            "sheet" => {
                                                                LabelDesignerSelection::Sheet
                                                            }
                                                            "part" => LabelDesignerSelection::Part,
                                                            "qr_code" => {
                                                                LabelDesignerSelection::QrCode
                                                            }
                                                            "edge_banding" => {
                                                                LabelDesignerSelection::EdgeBanding
                                                            }
                                                            other => LabelDesignerSelection::Field(
                                                                other.to_string(),
                                                            ),
                                                        };
                                                    }
                                                }
                                            });

                                        // Bottom Line drawing tools
                                        ui.painter().hline(
                                            ui.available_rect_before_wrap().x_range(),
                                            ui.cursor().top(),
                                            Stroke::new(1.0, COLOR_LINE),
                                        );
                                        egui::Frame::new()
                                            .inner_margin(Margin::symmetric(6, 6))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    let btn = if cfg_ui.label_draw_mode {
                                                        mn_primary_button("Đang Vẽ Line", 11.0)
                                                    } else {
                                                        mn_secondary_button("Vẽ Line", 11.0)
                                                    };
                                                    if ui.add(btn).clicked() {
                                                        cfg_ui.label_draw_mode =
                                                            !cfg_ui.label_draw_mode;
                                                        cfg_ui.label_draw_state =
                                                            LabelLineDrawState::Idle;
                                                    }
                                                    if let Some(li) = cfg_ui.selected_line_idx
                                                        && ui
                                                            .add(mn_danger_button(
                                                                "Xóa Line",
                                                                11.0,
                                                            ))
                                                            .clicked()
                                                    {
                                                        let tpl = &mut label_store.templates
                                                            [active_tpl_idx];
                                                        if li < tpl.lines.len() {
                                                            tpl.lines.remove(li);
                                                        }
                                                        cfg_ui.selected_line_idx = None;
                                                    }
                                                });
                                            });
                                    });
                                });

                            ui.painter().vline(
                                ui.cursor().left(),
                                Rect::from_min_size(ui.cursor().min, egui::vec2(1.0, body_h))
                                    .y_range(),
                                Stroke::new(1.0, COLOR_LINE),
                            );

                            // Col 2: Property Inspector
                            egui::Frame::new()
                                .fill(COLOR_PANEL)
                                .inner_margin(Margin::same(0))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(prop_col_w);
                                        ui.set_min_height(body_h);

                                        let p_hdr = egui::Frame::new()
                                            .fill(COLOR_PANEL_SUB)
                                            .inner_margin(Margin::symmetric(8, 5))
                                            .show(ui, |ui| {
                                                ui.set_min_width(prop_col_w - 16.0);
                                                ui.vertical_centered(|ui| {
                                                    ui.label(
                                                        bold_text(
                                                            label_selection_title(
                                                                &cfg_ui.label_sel,
                                                            ),
                                                            11.5,
                                                        )
                                                        .color(COLOR_INK),
                                                    );
                                                });
                                            })
                                            .response;
                                        ui.painter().hline(
                                            p_hdr.rect.x_range(),
                                            p_hdr.rect.bottom(),
                                            Stroke::new(1.0, COLOR_LINE),
                                        );

                                        egui::ScrollArea::vertical()
                                            .id_salt(("lp_prop_scroll", active_prof_idx))
                                            .max_height((body_h - 32.0).max(180.0))
                                            .show(ui, |ui| {
                                                egui::Frame::new()
                                                    .inner_margin(Margin::symmetric(8, 7))
                                                    .show(ui, |ui| {
                                                        let mut set_default_tpl = false;
                                                        let mut clear_default_tpl = false;
                                                        {
                                                            let tpl = &mut label_store.templates
                                                                [active_tpl_idx];
                                                            let field_w =
                                                                (prop_col_w - 22.0).max(110.0);
                                                            match cfg_ui.label_sel.clone() {
                                                                LabelDesignerSelection::General => {
                                                                    ui.label(
                                                                        bold_text("Tên Tem", 10.5)
                                                                            .color(COLOR_MUTED),
                                                                    );
                                                                    ui.add(
                                                                        egui::TextEdit::singleline(
                                                                            &mut tpl.name,
                                                                        )
                                                                        .desired_width(field_w),
                                                                    );
                                                                    ui.add_space(4.0);
                                                                    ui.label(
                                                                        bold_text("Font", 10.5)
                                                                            .color(COLOR_MUTED),
                                                                    );
                                                                    egui::ComboBox::from_id_salt((
                                                                        "lp_font_cb",
                                                                        active_prof_idx,
                                                                        active_tpl_idx,
                                                                    ))
                                                                    .width(field_w)
                                                                    .selected_text(&tpl.font)
                                                                    .show_ui(ui, |ui| {
                                                                        for fnt in [
                                                                            "Arial",
                                                                            "Times New Roman",
                                                                            "Calibri",
                                                                            "Tahoma",
                                                                            "Verdana",
                                                                        ] {
                                                                            ui.selectable_value(
                                                                                &mut tpl.font,
                                                                                fnt.into(),
                                                                                fnt,
                                                                            );
                                                                        }
                                                                    });
                                                                    ui.add_space(4.0);
                                                                    ui.columns(2, |cols| {
                                                                        let cw0 = (cols[0]
                                                                            .available_width()
                                                                            - 6.0)
                                                                            .max(50.0);
                                                                        cols[0].label(
                                                                            bold_text(
                                                                                "Rộng (mm)",
                                                                                10.5,
                                                                            )
                                                                            .color(COLOR_MUTED),
                                                                        );
                                                                        num_box(
                                                                            &mut cols[0],
                                                                            (
                                                                                "lp_w",
                                                                                active_prof_idx,
                                                                                active_tpl_idx,
                                                                            ),
                                                                            cw0,
                                                                            &mut tpl.width,
                                                                            10.0,
                                                                            300.0,
                                                                        );
                                                                        let cw1 = (cols[1]
                                                                            .available_width()
                                                                            - 6.0)
                                                                            .max(50.0);
                                                                        cols[1].label(
                                                                            bold_text(
                                                                                "Cao (mm)",
                                                                                10.5,
                                                                            )
                                                                            .color(COLOR_MUTED),
                                                                        );
                                                                        num_box(
                                                                            &mut cols[1],
                                                                            (
                                                                                "lp_h",
                                                                                active_prof_idx,
                                                                                active_tpl_idx,
                                                                            ),
                                                                            cw1,
                                                                            &mut tpl.height,
                                                                            10.0,
                                                                            300.0,
                                                                        );
                                                                    });
                                                                    ui.add_space(4.0);
                                                                    ui.label(
                                                                        bold_text(
                                                                            "Cách Viền (mm)",
                                                                            10.5,
                                                                        )
                                                                        .color(COLOR_MUTED),
                                                                    );
                                                                    num_box(
                                                                        ui,
                                                                        (
                                                                            "lp_bo",
                                                                            active_prof_idx,
                                                                            active_tpl_idx,
                                                                        ),
                                                                        field_w,
                                                                        &mut tpl.border_offset,
                                                                        0.0,
                                                                        10.0,
                                                                    );
                                                                    ui.add_space(5.0);
                                                                    ui.checkbox(
                                                                        &mut tpl.rotate_print_90,
                                                                        "Xoay ngang 90°",
                                                                    );
                                                                    ui.checkbox(
                                                                        &mut tpl.create_sub_label,
                                                                        "Tạo tem phụ",
                                                                    );
                                                                    if tpl.create_sub_label {
                                                                        ui.columns(2, |cols| {
                                                                            let cw0 = (cols[0]
                                                                                .available_width()
                                                                                - 6.0)
                                                                                .max(50.0);
                                                                            cols[0].label(
                                                                                bold_text(
                                                                                    "Rộng Phụ",
                                                                                    10.0,
                                                                                )
                                                                                .color(COLOR_MUTED),
                                                                            );
                                                                            num_box(
                                                                                &mut cols[0],
                                                                                (
                                                                                    "lp_sw",
                                                                                    active_prof_idx,
                                                                                    active_tpl_idx,
                                                                                ),
                                                                                cw0,
                                                                                &mut tpl.sub_width,
                                                                                10.0,
                                                                                300.0,
                                                                            );
                                                                            let cw1 = (cols[1]
                                                                                .available_width()
                                                                                - 6.0)
                                                                                .max(50.0);
                                                                            cols[1].label(
                                                                                bold_text(
                                                                                    "Cao Phụ",
                                                                                    10.0,
                                                                                )
                                                                                .color(COLOR_MUTED),
                                                                            );
                                                                            num_box(
                                                                                &mut cols[1],
                                                                                (
                                                                                    "lp_sh",
                                                                                    active_prof_idx,
                                                                                    active_tpl_idx,
                                                                                ),
                                                                                cw1,
                                                                                &mut tpl.sub_height,
                                                                                10.0,
                                                                                300.0,
                                                                            );
                                                                        });
                                                                    }
                                                                    let mut is_def = tpl.is_default;
                                                                    if ui
                                                                        .checkbox(
                                                                            &mut is_def,
                                                                            "Mẫu mặc định",
                                                                        )
                                                                        .changed()
                                                                    {
                                                                        if is_def {
                                                                            set_default_tpl = true;
                                                                        } else {
                                                                            clear_default_tpl =
                                                                                true;
                                                                        }
                                                                    }
                                                                }
                                                                LabelDesignerSelection::Field(
                                                                    key,
                                                                ) => {
                                                                    if let Some(f) =
                                                                        tpl.field_mut(&key)
                                                                    {
                                                                        draw_field_property_editor(
                                                                            ui,
                                                                            active_prof_idx,
                                                                            active_tpl_idx,
                                                                            f,
                                                                        );
                                                                    }
                                                                }
                                                                LabelDesignerSelection::Sheet => {
                                                                    draw_box_shape_editor(
                                                                        ui,
                                                                        "sh_box",
                                                                        active_prof_idx,
                                                                        active_tpl_idx,
                                                                        &mut tpl.sheet_shape,
                                                                    );
                                                                    tpl.show_sheet_mini =
                                                                        tpl.sheet_shape.visible;
                                                                }
                                                                LabelDesignerSelection::Part => {
                                                                    draw_box_shape_editor(
                                                                        ui,
                                                                        "pt_box",
                                                                        active_prof_idx,
                                                                        active_tpl_idx,
                                                                        &mut tpl.part_shape,
                                                                    );
                                                                    tpl.show_part_mini =
                                                                        tpl.part_shape.visible;
                                                                }
                                                                LabelDesignerSelection::QrCode => {
                                                                    ui.label(
                                                                        bold_text(
                                                                            "Thông Tin Mã QR",
                                                                            10.5,
                                                                        )
                                                                        .color(COLOR_MUTED),
                                                                    );
                                                                    ui.add(
                                                                        egui::TextEdit::singleline(
                                                                            &mut tpl.qr_content,
                                                                        )
                                                                        .desired_width(field_w),
                                                                    );
                                                                    ui.add_space(3.0);
                                                                    ui.horizontal_wrapped(|ui| {
                                                                        for (tag, lbl) in [
                                                                            ("{part_id}", "+ ID CT"),
                                                                            (
                                                                                "{sheet_id}",
                                                                                "+ ID Tấm",
                                                                            ),
                                                                            (
                                                                                "{part_name}",
                                                                                "+ Tên CT",
                                                                            ),
                                                                            (
                                                                                "{dimensions}",
                                                                                "+ Kích Thước",
                                                                            ),
                                                                            (
                                                                                "{order_code}",
                                                                                "+ Mã Đơn",
                                                                            ),
                                                                            (
                                                                                "{work_item_qr}",
                                                                                "+ QR Đơn",
                                                                            ),
                                                                        ] {
                                                                            if ui
                                                                                .small_button(lbl)
                                                                                .clicked()
                                                                            {
                                                                                if !tpl
                                                                                    .qr_content
                                                                                    .is_empty()
                                                                                    && !tpl
                                                                                        .qr_content
                                                                                        .ends_with(
                                                                                            '_',
                                                                                        )
                                                                                {
                                                                                    tpl.qr_content
                                                                                        .push('_');
                                                                                }
                                                                                tpl.qr_content
                                                                                    .push_str(tag);
                                                                            }
                                                                        }
                                                                    });
                                                                    ui.add_space(5.0);
                                                                    draw_box_shape_editor(
                                                                        ui,
                                                                        "qr_box",
                                                                        active_prof_idx,
                                                                        active_tpl_idx,
                                                                        &mut tpl.qr_shape,
                                                                    );
                                                                    tpl.show_qr =
                                                                        tpl.qr_shape.visible;
                                                                }
                                                                LabelDesignerSelection::EdgeBanding => {
                                                                    ui.label(
                                                                        bold_text(
                                                                            "Khoảng Cách (mm)",
                                                                            10.5,
                                                                        )
                                                                        .color(COLOR_MUTED),
                                                                    );
                                                                    num_box(
                                                                        ui,
                                                                        (
                                                                            "eb_d",
                                                                            active_prof_idx,
                                                                            active_tpl_idx,
                                                                        ),
                                                                        field_w,
                                                                        &mut tpl.edge_distance,
                                                                        0.0,
                                                                        20.0,
                                                                    );
                                                                    ui.add_space(4.0);
                                                                    ui.label(
                                                                        bold_text("Cỡ Chữ", 10.5)
                                                                            .color(COLOR_MUTED),
                                                                    );
                                                                    num_box(
                                                                        ui,
                                                                        (
                                                                            "eb_s",
                                                                            active_prof_idx,
                                                                            active_tpl_idx,
                                                                        ),
                                                                        field_w,
                                                                        &mut tpl.edge_size,
                                                                        1.0,
                                                                        24.0,
                                                                    );
                                                                    ui.add_space(4.0);
                                                                    ui.checkbox(
                                                                        &mut tpl.show_edge_banding,
                                                                        "Hiển Thị",
                                                                    );
                                                                }
                                                            }
                                                        }
                                                        if set_default_tpl {
                                                            for (ti, t) in label_store
                                                                .templates
                                                                .iter_mut()
                                                                .enumerate()
                                                            {
                                                                t.is_default =
                                                                    ti == active_tpl_idx;
                                                            }
                                                        } else if clear_default_tpl
                                                            && label_store
                                                                .templates
                                                                .iter()
                                                                .enumerate()
                                                                .any(|(ti, t)| {
                                                                    ti != active_tpl_idx
                                                                        && t.is_default
                                                                })
                                                        {
                                                            label_store.templates[active_tpl_idx]
                                                                .is_default = false;
                                                        }
                                                    });
                                            });
                                    });
                                });
                        });
                    });
                });

            // Divider between left designer & right preview
            ui.painter().vline(
                ui.cursor().left(),
                Rect::from_min_size(ui.cursor().min, egui::vec2(1.0, designer_h)).y_range(),
                Stroke::new(1.0, COLOR_LINE),
            );

            // RIGHT: Label Print Preview Panel
            ui.vertical(|ui| {
                ui.set_min_width(preview_w);
                ui.set_max_width(preview_w);
                let active_tpl_idx = label_store.active_index();

                // Header bar (`Xem Trước Mẫu Tem` + `Reload` + Zoom controls)
                let ph_resp = egui::Frame::new()
                    .fill(COLOR_PANEL)
                    .inner_margin(Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.set_min_width((preview_w - 24.0).max(180.0));
                        ui.set_max_width((preview_w - 24.0).max(180.0));
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("Xem Trước Mẫu Tem: ")
                                    .size(12.0)
                                    .color(COLOR_MUTED),
                            );
                            ui.label(
                                bold_text(label_selection_title(&cfg_ui.label_sel), 12.5)
                                    .color(COLOR_PRIMARY_DARK),
                            );

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.add(mn_secondary_button("1:1", 10.5)).clicked() {
                                        cfg_ui.label_zoom = 1.0;
                                    }
                                    if ui.add(mn_secondary_button("+", 11.5)).clicked() {
                                        cfg_ui.label_zoom =
                                            (cfg_ui.label_zoom + 0.15).clamp(0.4, 3.5);
                                    }
                                    ui.label(
                                        bold_text(
                                            format!("{:.0}%", cfg_ui.label_zoom * 100.0),
                                            11.0,
                                        )
                                        .color(COLOR_INK),
                                    );
                                    if ui.add(mn_secondary_button("−", 11.5)).clicked() {
                                        cfg_ui.label_zoom =
                                            (cfg_ui.label_zoom - 0.15).clamp(0.4, 3.5);
                                    }
                                    if ui.add(mn_secondary_button("Reload", 11.0)).clicked() {
                                        cfg_ui.selected_line_idx = None;
                                        cfg_ui.label_draw_state = LabelLineDrawState::Idle;
                                    }
                                },
                            );
                        });
                    })
                    .response;
                ui.painter().hline(
                    ph_resp.rect.x_range(),
                    ph_resp.rect.bottom(),
                    Stroke::new(1.0, COLOR_LINE),
                );

                // Interactive dotted stage at exact physical CSS scale (`PX_PER_MM * zoom`)
                let stage_h = (designer_h - ph_resp.rect.height() - 4.0).max(280.0);
                let (stage_rect, stage_resp) =
                    ui.allocate_exact_size(egui::vec2(preview_w, stage_h), Sense::click_and_drag());
                let painter = ui.painter_at(stage_rect);
                draw_dotted_stage_bg(&painter, stage_rect);

                const PX_PER_MM: f32 = 96.0 / 25.4;
                let (tpl_w, tpl_h, is_rot90, tpl_border_off, tpl_coord_orig) = {
                    let t = &label_store.templates[active_tpl_idx];
                    (
                        t.width.max(10.0),
                        t.height.max(10.0),
                        t.rotate_print_90,
                        t.border_offset.max(0.0),
                        t.coordinate_origin.clone(),
                    )
                };
                let (draw_w, draw_h) = if is_rot90 {
                    (tpl_h, tpl_w)
                } else {
                    (tpl_w, tpl_h)
                };
                let scale = PX_PER_MM * cfg_ui.label_zoom;
                let card_size = egui::vec2(tpl_w as f32 * scale, tpl_h as f32 * scale);
                let sticker_rect = Rect::from_center_size(stage_rect.center(), card_size);

                // Card shadow + white sticker
                painter.rect_filled(
                    sticker_rect.translate(egui::vec2(3.0, 5.0)),
                    CornerRadius::same(2),
                    Color32::from_rgba_unmultiplied(15, 23, 42, 32),
                );
                painter.rect_filled(sticker_rect, CornerRadius::same(1), Color32::WHITE);
                painter.rect_stroke(
                    sticker_rect,
                    CornerRadius::same(1),
                    Stroke::new(1.2, Color32::from_rgb(30, 41, 59)),
                    StrokeKind::Outside,
                );

                let card_painter = painter.with_clip_rect(sticker_rect);

                if tpl_border_off > 0.005 {
                    let off_px = (tpl_border_off as f32 * scale)
                        .min(sticker_rect.width() * 0.2)
                        .min(sticker_rect.height() * 0.2);
                    card_painter.rect_stroke(
                        sticker_rect.shrink(off_px),
                        0.0,
                        Stroke::new(1.0, Color32::from_rgb(17, 17, 17)),
                        StrokeKind::Inside,
                    );
                }

                let bottom_left = !tpl_coord_orig.eq_ignore_ascii_case("top_left");
                let map_mm = |lx: f64, ly: f64| -> Pos2 {
                    if is_rot90 {
                        Pos2::new(
                            sticker_rect.left() + (ly as f32) * scale,
                            sticker_rect.top() + (lx as f32) * scale,
                        )
                    } else if bottom_left {
                        Pos2::new(
                            sticker_rect.left() + (lx as f32) * scale,
                            sticker_rect.bottom() - (ly as f32) * scale,
                        )
                    } else {
                        Pos2::new(
                            sticker_rect.left() + (lx as f32) * scale,
                            sticker_rect.top() + (ly as f32) * scale,
                        )
                    }
                };
                let unmap_mm = |sp: Pos2| -> [f64; 2] {
                    let (lx, ly) = if is_rot90 {
                        (
                            ((sp.y - sticker_rect.top()) / scale) as f64,
                            ((sp.x - sticker_rect.left()) / scale) as f64,
                        )
                    } else if bottom_left {
                        (
                            ((sp.x - sticker_rect.left()) / scale) as f64,
                            ((sticker_rect.bottom() - sp.y) / scale) as f64,
                        )
                    } else {
                        (
                            ((sp.x - sticker_rect.left()) / scale) as f64,
                            ((sp.y - sticker_rect.top()) / scale) as f64,
                        )
                    };
                    [lx.clamp(0.0, draw_w), ly.clamp(0.0, draw_h)]
                };
                let unmap_delta_mm = |delta: Vec2| -> [f64; 2] {
                    if is_rot90 {
                        [(delta.y / scale) as f64, (delta.x / scale) as f64]
                    } else if bottom_left {
                        [(delta.x / scale) as f64, (-delta.y / scale) as f64]
                    } else {
                        [(delta.x / scale) as f64, (delta.y / scale) as f64]
                    }
                };

                // Interactive line drawing & line selection
                if cfg_ui.label_draw_mode {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                    if stage_resp.clicked()
                        && let Some(pos) = stage_resp.interact_pointer_pos()
                        && sticker_rect.contains(pos)
                    {
                        let pt = unmap_mm(pos);
                        match cfg_ui.label_draw_state.clone() {
                            LabelLineDrawState::Idle => {
                                cfg_ui.label_draw_state = LabelLineDrawState::Start(pt);
                            }
                            LabelLineDrawState::Start(s) => {
                                let (ex, ey) = if (pt[0] - s[0]).abs() >= (pt[1] - s[1]).abs() {
                                    (pt[0], s[1])
                                } else {
                                    (s[0], pt[1])
                                };
                                let tpl_mut = &mut label_store.templates[active_tpl_idx];
                                tpl_mut.lines.push(LabelLine {
                                    id: format!("line_{}", tpl_mut.lines.len() + 1),
                                    x1: round1(s[0].clamp(0.0, draw_w)),
                                    y1: round1(s[1].clamp(0.0, draw_h)),
                                    x2: round1(ex.clamp(0.0, draw_w)),
                                    y2: round1(ey.clamp(0.0, draw_h)),
                                });
                                cfg_ui.selected_line_idx = Some(tpl_mut.lines.len() - 1);
                                cfg_ui.label_draw_state = LabelLineDrawState::Idle;
                            }
                        }
                    }
                    if let LabelLineDrawState::Start(s) = cfg_ui.label_draw_state
                        && let Some(cur) = stage_resp.hover_pos()
                    {
                        let pt = unmap_mm(cur);
                        let (ex, ey) = if (pt[0] - s[0]).abs() >= (pt[1] - s[1]).abs() {
                            (pt[0], s[1])
                        } else {
                            (s[0], pt[1])
                        };
                        card_painter.line_segment(
                            [map_mm(s[0], s[1]), map_mm(ex, ey)],
                            Stroke::new(1.5, COLOR_PRIMARY),
                        );
                    }
                }

                // Draw & select divider lines, shapes & text fields
                let mut clicked_line: Option<usize> = None;
                let mut hit_targets: Vec<(Rect, LabelDragTarget)> = Vec::new();
                {
                    let tpl = &label_store.templates[active_tpl_idx];
                    for (li, ln) in tpl.lines.iter().enumerate() {
                        let x1 = ln.x1.clamp(0.0, draw_w);
                        let y1 = ln.y1.clamp(0.0, draw_h);
                        let mut x2 = ln.x2.clamp(0.0, draw_w);
                        let mut y2 = ln.y2.clamp(0.0, draw_h);
                        if (x2 - x1).abs() >= (y2 - y1).abs() {
                            y2 = y1;
                        } else {
                            x2 = x1;
                        }
                        let a = map_mm(x1, y1);
                        let b = map_mm(x2, y2);
                        let is_sel = cfg_ui.selected_line_idx == Some(li);
                        let st = if is_sel {
                            Stroke::new(2.0, COLOR_PRIMARY)
                        } else {
                            Stroke::new(1.0, Color32::from_rgb(17, 17, 17))
                        };
                        card_painter.line_segment([a, b], st);
                        if !cfg_ui.label_draw_mode
                            && stage_resp.clicked()
                            && let Some(pos) = stage_resp.interact_pointer_pos()
                        {
                            let ab = b - a;
                            let len2 = ab.length_sq().max(1e-6);
                            let t = ((pos - a).dot(ab) / len2).clamp(0.0, 1.0);
                            let proj = a + ab * t;
                            if pos.distance(proj) <= 6.0 {
                                clicked_line = Some(li);
                            }
                        }
                    }

                    let map_shape_corner = |sx: f64, sy: f64, rot_deg: f64, u: f64, v: f64| {
                        let r = rot_deg.to_radians();
                        let px = sx + u * r.cos() + v * r.sin();
                        let py = sy - u * r.sin() + v * r.cos();
                        map_mm(px, py)
                    };

                    // Mini sheet diagram (`sheet_shape`)
                    if tpl.sheet_shape.visible {
                        let s = &tpl.sheet_shape;
                        let (sx, sy) = if s.center_in_region {
                            center_shape_in_cell(
                                s.x,
                                s.y,
                                s.width,
                                s.height,
                                s.rotate,
                                draw_w,
                                draw_h,
                                tpl_border_off,
                                &tpl.lines,
                            )
                        } else {
                            (s.x, s.y)
                        };
                        let corners = vec![
                            map_shape_corner(sx, sy, s.rotate, 0.0, 0.0),
                            map_shape_corner(sx, sy, s.rotate, s.width, 0.0),
                            map_shape_corner(sx, sy, s.rotate, s.width, s.height),
                            map_shape_corner(sx, sy, s.rotate, 0.0, s.height),
                        ];
                        let is_sel =
                            matches!(cfg_ui.label_sel, LabelDesignerSelection::Sheet);
                        card_painter.add(Shape::convex_polygon(
                            corners.clone(),
                            Color32::WHITE,
                            Stroke::new(
                                if is_sel { 1.5 } else { 1.0 },
                                if is_sel {
                                    COLOR_PRIMARY
                                } else {
                                    Color32::from_rgb(17, 17, 17)
                                },
                            ),
                        ));
                        let (uw0, uw1) = (s.width * 0.08, s.width * 0.34);
                        let (vh0, vh1) = (s.height * 0.06, s.height * 0.24);
                        let sub_pts = vec![
                            map_shape_corner(sx, sy, s.rotate, uw0, vh0),
                            map_shape_corner(sx, sy, s.rotate, uw1, vh0),
                            map_shape_corner(sx, sy, s.rotate, uw1, vh1),
                            map_shape_corner(sx, sy, s.rotate, uw0, vh1),
                        ];
                        card_painter.add(Shape::convex_polygon(
                            sub_pts,
                            Color32::from_rgb(30, 41, 59),
                            Stroke::NONE,
                        ));
                        hit_targets.push((Rect::from_points(&corners), LabelDragTarget::Sheet));
                    }

                    // Mini part diagram (`part_shape`) + edge banding
                    if tpl.part_shape.visible {
                        let p = &tpl.part_shape;
                        let (px0, py0) = if p.center_in_region {
                            center_shape_in_cell(
                                p.x,
                                p.y,
                                p.width,
                                p.height,
                                p.rotate,
                                draw_w,
                                draw_h,
                                tpl_border_off,
                                &tpl.lines,
                            )
                        } else {
                            (p.x, p.y)
                        };
                        let corners = vec![
                            map_shape_corner(px0, py0, p.rotate, 0.0, 0.0),
                            map_shape_corner(px0, py0, p.rotate, p.width, 0.0),
                            map_shape_corner(px0, py0, p.rotate, p.width, p.height),
                            map_shape_corner(px0, py0, p.rotate, 0.0, p.height),
                        ];
                        let is_sel = matches!(cfg_ui.label_sel, LabelDesignerSelection::Part);
                        card_painter.add(Shape::convex_polygon(
                            corners.clone(),
                            Color32::WHITE,
                            Stroke::new(
                                if is_sel { 1.5 } else { 1.0 },
                                if is_sel {
                                    COLOR_PRIMARY
                                } else {
                                    Color32::from_rgb(17, 17, 17)
                                },
                            ),
                        ));
                        if tpl.show_edge_banding {
                            card_painter.line_segment(
                                [
                                    map_shape_corner(px0, py0, p.rotate, 0.0, 0.0),
                                    map_shape_corner(px0, py0, p.rotate, 0.0, p.height),
                                ],
                                Stroke::new(2.0, Color32::from_rgb(17, 17, 17)),
                            );
                        }
                        hit_targets.push((Rect::from_points(&corners), LabelDragTarget::Part));
                    }

                    // QR / Barcode diagram (`qr_shape`)
                    if tpl.qr_shape.visible {
                        let q = &tpl.qr_shape;
                        let (qx0, qy0) = if q.center_in_region {
                            center_shape_in_cell(
                                q.x,
                                q.y,
                                q.width,
                                q.height,
                                q.rotate,
                                draw_w,
                                draw_h,
                                tpl_border_off,
                                &tpl.lines,
                            )
                        } else {
                            (q.x, q.y)
                        };
                        let corners = vec![
                            map_shape_corner(qx0, qy0, q.rotate, 0.0, 0.0),
                            map_shape_corner(qx0, qy0, q.rotate, q.width, 0.0),
                            map_shape_corner(qx0, qy0, q.rotate, q.width, q.height),
                            map_shape_corner(qx0, qy0, q.rotate, 0.0, q.height),
                        ];
                        let is_sel =
                            matches!(cfg_ui.label_sel, LabelDesignerSelection::QrCode);
                        card_painter.add(Shape::convex_polygon(
                            corners.clone(),
                            Color32::WHITE,
                            Stroke::new(
                                if is_sel { 1.5 } else { 1.0 },
                                if is_sel { COLOR_PRIMARY } else { COLOR_INK },
                            ),
                        ));
                        if q.code_type.eq_ignore_ascii_case("barcode") {
                            for bi in 0..9 {
                                if bi % 2 == 0 {
                                    let u0 = q.width * (0.08 + bi as f64 * 0.095);
                                    let u1 = (u0 + q.width * 0.065).min(q.width * 0.94);
                                    let bar = vec![
                                        map_shape_corner(qx0, qy0, q.rotate, u0, q.height * 0.12),
                                        map_shape_corner(qx0, qy0, q.rotate, u1, q.height * 0.12),
                                        map_shape_corner(qx0, qy0, q.rotate, u1, q.height * 0.88),
                                        map_shape_corner(qx0, qy0, q.rotate, u0, q.height * 0.88),
                                    ];
                                    card_painter.add(Shape::convex_polygon(
                                        bar,
                                        COLOR_INK,
                                        Stroke::NONE,
                                    ));
                                }
                            }
                        } else {
                            for gx in 0..3 {
                                for gy in 0..3 {
                                    if (gx + gy) % 2 == 0 {
                                        let u0 = q.width * (0.12 + gx as f64 * 0.27);
                                        let u1 = u0 + q.width * 0.22;
                                        let v0 = q.height * (0.12 + gy as f64 * 0.27);
                                        let v1 = v0 + q.height * 0.22;
                                        let cell = vec![
                                            map_shape_corner(qx0, qy0, q.rotate, u0, v0),
                                            map_shape_corner(qx0, qy0, q.rotate, u1, v0),
                                            map_shape_corner(qx0, qy0, q.rotate, u1, v1),
                                            map_shape_corner(qx0, qy0, q.rotate, u0, v1),
                                        ];
                                        card_painter.add(Shape::convex_polygon(
                                            cell,
                                            COLOR_INK,
                                            Stroke::NONE,
                                        ));
                                    }
                                }
                            }
                        }
                        hit_targets.push((Rect::from_points(&corners), LabelDragTarget::Qr));
                    }

                    // Render visible text fields with exact rotation & anchor
                    for f in &tpl.fields {
                        if !f.visible {
                            continue;
                        }
                        let txt = resolve_label_designer_text(f);
                        if txt.is_empty() {
                            continue;
                        }
                        let pt_px = (f.size as f32 * cfg_ui.label_zoom).clamp(4.0, 72.0);
                        let font = if f.bold {
                            bold_font(pt_px)
                        } else {
                            FontId::proportional(pt_px)
                        };
                        let is_black_box = f.black_box
                            && matches!(
                                f.key.as_str(),
                                "sheet_id"
                                    | "part_id"
                                    | "package_bundle"
                                    | "product_number"
                                    | "part_count"
                                    | "sheet_thickness"
                            );
                        let fg = if is_black_box {
                            Color32::WHITE
                        } else {
                            COLOR_INK
                        };
                        let mut job = LayoutJob::simple_singleline(txt, font, fg);
                        job.halign = if f.center_in_region {
                            Align::Center
                        } else {
                            Align::LEFT
                        };
                        let galley = card_painter.layout_job(job);
                        let a0_rect = galley.rect;

                        let (anchor_pos, anchor) = if f.center_in_region {
                            let cell = find_label_cell_region(
                                f.x,
                                f.y,
                                draw_w,
                                draw_h,
                                tpl_border_off,
                                &tpl.lines,
                            );
                            (map_mm(cell.cx, cell.cy), Align2::CENTER_CENTER)
                        } else if f.key == "part_name" {
                            let single_line_mm = f.size * 1.15 * 25.4 / 96.0;
                            (map_mm(f.x, f.y + single_line_mm), Align2::LEFT_TOP)
                        } else {
                            (map_mm(f.x, f.y), Align2::LEFT_BOTTOM)
                        };

                        let total_rot_rad =
                            ((f.rotate + if is_rot90 { 90.0 } else { 0.0 }) as f32).to_radians();
                        let a0 = anchor.pos_in_rect(&a0_rect).to_vec2();
                        let rot2 = Rot2::from_angle(total_rot_rad);
                        let map_local_rect = |r: Rect| -> Vec<Pos2> {
                            [
                                r.left_top(),
                                r.right_top(),
                                r.right_bottom(),
                                r.left_bottom(),
                            ]
                            .into_iter()
                            .map(|p| anchor_pos + rot2 * (p.to_vec2() - a0))
                            .collect()
                        };

                        if is_black_box {
                            let pad = Vec2::new(
                                4.0 * cfg_ui.label_zoom,
                                2.0 * cfg_ui.label_zoom,
                            );
                            let bg_corners = map_local_rect(a0_rect.expand2(pad));
                            card_painter.add(Shape::convex_polygon(
                                bg_corners,
                                Color32::BLACK,
                                Stroke::NONE,
                            ));
                        }

                        let sel_corners = map_local_rect(a0_rect.expand2(Vec2::new(2.0, 1.0)));
                        if label_selection_key(&cfg_ui.label_sel) == f.key {
                            card_painter.add(Shape::closed_line(
                                sel_corners.clone(),
                                Stroke::new(1.0, COLOR_PRIMARY),
                            ));
                        }

                        let text_shape = TextShape::new(anchor_pos - a0, galley, fg)
                            .with_angle_and_anchor(total_rot_rad, anchor);
                        card_painter.add(Shape::Text(text_shape));

                        let hit_corners = map_local_rect(a0_rect.expand(3.0));
                        hit_targets.push((
                            Rect::from_points(&hit_corners),
                            LabelDragTarget::Field(f.key.clone()),
                        ));
                    }
                }

                if let Some(li) = clicked_line {
                    cfg_ui.selected_line_idx = Some(li);
                }

                // Drag-to-move items when not drawing lines
                if !cfg_ui.label_draw_mode {
                    if stage_resp.drag_started()
                        && let Some(pos) = stage_resp.interact_pointer_pos()
                        && let Some((_, target)) =
                            hit_targets.iter().rev().find(|(r, _)| r.contains(pos))
                    {
                        cfg_ui.dragging_item = Some(target.clone());
                        cfg_ui.label_sel = match target {
                            LabelDragTarget::Field(k) => {
                                LabelDesignerSelection::Field(k.clone())
                            }
                            LabelDragTarget::Sheet => LabelDesignerSelection::Sheet,
                            LabelDragTarget::Part => LabelDesignerSelection::Part,
                            LabelDragTarget::Qr => LabelDesignerSelection::QrCode,
                        };
                    }
                    if stage_resp.dragged()
                        && let Some(target) = cfg_ui.dragging_item.as_ref()
                    {
                        let d_mm = unmap_delta_mm(stage_resp.drag_delta());
                        let tpl_mut = &mut label_store.templates[active_tpl_idx];
                        match target {
                            LabelDragTarget::Field(k) => {
                                if let Some(f) = tpl_mut.field_mut(k) {
                                    f.x = round1(f.x + d_mm[0]);
                                    f.y = round1(f.y + d_mm[1]);
                                }
                            }
                            LabelDragTarget::Sheet => {
                                tpl_mut.sheet_shape.x = round1(tpl_mut.sheet_shape.x + d_mm[0]);
                                tpl_mut.sheet_shape.y = round1(tpl_mut.sheet_shape.y + d_mm[1]);
                            }
                            LabelDragTarget::Part => {
                                tpl_mut.part_shape.x = round1(tpl_mut.part_shape.x + d_mm[0]);
                                tpl_mut.part_shape.y = round1(tpl_mut.part_shape.y + d_mm[1]);
                            }
                            LabelDragTarget::Qr => {
                                tpl_mut.qr_shape.x = round1(tpl_mut.qr_shape.x + d_mm[0]);
                                tpl_mut.qr_shape.y = round1(tpl_mut.qr_shape.y + d_mm[1]);
                            }
                        }
                    }
                    if stage_resp.drag_stopped() {
                        cfg_ui.dragging_item = None;
                    }
                }

                // Dimensions footer under sticker card
                painter.text(
                    Pos2::new(sticker_rect.center().x, sticker_rect.bottom() + 10.0),
                    Align2::CENTER_TOP,
                    format!(
                        "Khổ tem: {} × {} mm{}",
                        fmt_clean(tpl_w),
                        fmt_clean(tpl_h),
                        if cfg_ui.label_draw_mode {
                            "  |  Click 2 điểm trên tem để vẽ đường kẻ"
                        } else {
                            "  |  Kéo thả để di chuyển vị trí"
                        }
                    ),
                    FontId::proportional(11.0),
                    COLOR_MUTED,
                );
            });
        });
    }

    if save_requested {
        save_all_settings(studio, ng, cfg_ui);
    }
}

pub fn draw_settings_tab_with_workflow(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    ng: &mut NestingGcodeState,
    cfg_ui: &mut SettingsTabState,
    wf_drawer: Option<WorkflowSettingsDrawer<'_>>,
) {
    let ctx = ui.ctx().clone();

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(COLOR_BG)
                .inner_margin(Margin::same(0)),
        )
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            draw_cnc_page(ui, studio, ng, cfg_ui, wf_drawer);
        });

    draw_cnc_modals(&ctx, studio, ng, cfg_ui);
}

#[allow(dead_code)]
pub fn draw_settings_tab(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    ng: &mut NestingGcodeState,
    cfg_ui: &mut SettingsTabState,
) {
    draw_settings_tab_with_workflow(ui, studio, ng, cfg_ui, None);
}
