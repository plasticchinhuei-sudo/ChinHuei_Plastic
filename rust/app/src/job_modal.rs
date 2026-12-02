//! Modal window for assigning CNC Job, Tool, Depth (Value = 0 allowed), and auto MN_* Layer.

#![forbid(unsafe_code)]

use crate::fonts::{
    COLOR_INK, COLOR_MUTED, COLOR_PRIMARY, COLOR_PRIMARY_SOFT, bold_text, mn_danger_button,
    mn_primary_button, mn_secondary_button,
};
use crate::state::StudioState;
use eframe::egui::{self, Color32, FontId, Margin, Stroke};
use mn_formula_rs::port::build_mn_layer_name_str;

pub fn show_job_assign_modal(ctx: &egui::Context, st: &mut StudioState) {
    if !st.job_modal.open {
        return;
    }

    let mut is_open = true;
    egui::Window::new(bold_text("Gán Công Việc CNC", 13.5).color(COLOR_INK))
        .open(&mut is_open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Áp dụng cho {} nét đang chọn",
                    st.selected_ids.len()
                ))
                .size(11.0)
                .color(COLOR_MUTED),
            );
            ui.add_space(6.0);

            egui::Grid::new("job_modal_grid")
                .num_columns(2)
                .spacing([10.0, 8.0])
                .show(ui, |ui| {
                    ui.label(bold_text("Tên dao (VD: T1, D5, Vbit):", 11.5).color(COLOR_INK));
                    ui.add(
                        egui::TextEdit::singleline(&mut st.job_modal.tool)
                            .align(egui::Align2::CENTER_CENTER)
                            .font(FontId::monospace(12.0)),
                    );
                    ui.end_row();

                    ui.label(bold_text("Công việc:", 11.5).color(COLOR_INK));
                    egui::ComboBox::from_id_salt("modal_job_type")
                        .selected_text(match st.job_modal.job_key.as_str() {
                            "inside" => "Cắt Trong",
                            "pocket" => "Phay Nền",
                            _ => "Chạy Giữa Tâm",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut st.job_modal.job_key,
                                "center".into(),
                                "Chạy Giữa Tâm",
                            );
                            ui.selectable_value(
                                &mut st.job_modal.job_key,
                                "inside".into(),
                                "Cắt Trong",
                            );
                            ui.selectable_value(
                                &mut st.job_modal.job_key,
                                "pocket".into(),
                                "Phay Nền",
                            );
                        });
                    ui.end_row();

                    ui.label(bold_text("Độ sâu mm (0 = Tắt):", 11.5).color(COLOR_INK));
                    ui.add(
                        egui::TextEdit::singleline(&mut st.job_modal.depth_text)
                            .align(egui::Align2::CENTER_CENTER)
                            .font(FontId::monospace(12.0)),
                    );
                    ui.end_row();
                });

            let depth_val: f64 = st
                .job_modal
                .depth_text
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .unwrap_or(0.0)
                .max(0.0);
            let preview_layer =
                build_mn_layer_name_str(&st.job_modal.tool, &st.job_modal.job_key, depth_val);
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(COLOR_PRIMARY_SOFT)
                .stroke(Stroke::new(1.0, Color32::from_rgb(191, 219, 254)))
                .corner_radius(5)
                .inner_margin(Margin::symmetric(9, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            bold_text("Layer tự sinh:", 11.0).color(Color32::from_rgb(30, 58, 138)),
                        );
                        ui.label(
                            egui::RichText::new(preview_layer)
                                .monospace()
                                .size(11.5)
                                .color(COLOR_PRIMARY),
                        );
                    });
                });

            ui.separator();
            ui.horizontal(|ui| {
                if ui.add(mn_danger_button("Bỏ gán nét", 11.5)).clicked() {
                    st.unassign_job_modal();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(mn_primary_button("Xác nhận (Enter)", 11.5))
                        .clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        st.apply_job_modal();
                    }
                    if ui.add(mn_secondary_button("Hủy", 11.5)).clicked() {
                        st.job_modal.open = false;
                    }
                });
            });
        });

    if !is_open {
        st.job_modal.open = false;
    }
}
