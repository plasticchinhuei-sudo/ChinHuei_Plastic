#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

mod canvas_2d;
mod cloud_sync;
mod fonts;
mod job_modal;
mod nesting_gcode_tab;
mod obf_secrets {
    include!(concat!(env!("OUT_DIR"), "/obf_secrets.rs"));
}
mod order_process_bar;
#[cfg(feature = "mn-sql")]
mod order_workflow_tab;
mod orders_tab;
mod panels;
mod production_order_gate;
mod qr_label_print;
mod section_canvas;
mod settings_tab;
mod state;
mod top_tabs;
mod ui_layout;

use crate::cloud_sync::{
    CloudSyncState, draw_auto_update_prompt_modal, draw_license_gate_overlay,
    draw_license_update_modal, draw_status_bar_badges,
};

#[cfg(feature = "mn-sql")]
use crate::fonts::{mn_primary_button, mn_secondary_button};
use crate::fonts::{
    COLOR_DANGER, COLOR_INK, COLOR_LINE, COLOR_LINE_DARK, COLOR_MUTED, COLOR_NAV_BG, COLOR_PANEL,
    COLOR_PANEL_SUB, find_available_vn_font, install_fonts_and_style,
};
use crate::job_modal::show_job_assign_modal;
use crate::nesting_gcode_tab::{NestingGcodeState, NestingSubTab, draw_nesting_gcode_tab};
#[cfg(feature = "mn-sql")]
use crate::order_workflow_tab::{
    OrderWorkflowState, draw_order_workflow_tab, draw_workflow_sync_settings,
};
use crate::orders_tab::{CloudOrderState, draw_orders_tab};
use crate::panels::{draw_left_panel, draw_right_panel, draw_right_panel_with_action};
use crate::production_order_gate::{
    ProductionOrderGateState, draw_production_checklist_panel, draw_production_order_gate,
    draw_production_order_header_bar,
};
use crate::section_canvas::draw_composite_section_panel;
use crate::settings_tab::{SettingsTabState, build_settings_file, draw_settings_tab_with_workflow};
use crate::state::{AppTab, StudioState};
use crate::top_tabs::draw_top_tab_bar;
use crate::ui_layout::{
    PROD_LEFT_MAX_W, PROD_LEFT_MIN_W, PROD_RIGHT_MAX_W, PROD_RIGHT_MIN_W, UiLayout,
    UiLayoutManager, with_locked_panel_rect,
};
use eframe::egui::{self, Align2, Color32, FontId, Sense, Stroke, Vec2};
use mn_builder_export::{
    build_door_geometry,
    export_dxf_obj::{export_cnc_dxf, export_door_obj},
};
use mn_converter::{import_dxf_text_to_templates, parametrize_template};
use mn_door_model::{apply_formulas_to_template, default_templates, load_bundled_library};
use mn_formula_rs::port::eval_formula_map;
use mn_gcode_engine::{load_mn_door_settings, save_mn_door_settings_atomic};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const ICON_PNG: &[u8] = include_bytes!("../assets/chinhuei_logo.png");

#[cfg(feature = "mn-sql")]
const SHOW_WORKFLOW_7STEPS_SUBTAB: bool = false;

#[cfg(feature = "mn-sql")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OrderSubTab {
    WebOrders,
    Workflow7Steps,
}

struct MnDoorApp {
    state: StudioState,
    nesting: NestingGcodeState,
    settings: SettingsTabState,
    logo_tex: Option<egui::TextureHandle>,
    cloud: CloudSyncState,
    orders: CloudOrderState,
    prod_gate: ProductionOrderGateState,
    #[cfg(feature = "mn-sql")]
    order_sub_tab: OrderSubTab,
    #[cfg(feature = "mn-sql")]
    workflow: OrderWorkflowState,
    ui_layout: UiLayoutManager,
    last_saved_settings_json: String,
    settings_save_deadline: Option<Instant>,
    last_settings_probe: Instant,
    last_template_id: String,
    last_saved_working_json: String,
    template_save_deadline: Option<Instant>,
    last_template_probe: Instant,
}

impl MnDoorApp {
    fn new(cc: &eframe::CreationContext<'_>, initial_layout: UiLayout) -> Self {
        install_fonts_and_style(&cc.egui_ctx);
        let logo_tex = load_logo_texture(&cc.egui_ctx);
        let cloud = CloudSyncState::new(cc.egui_ctx.clone());
        let (loaded_settings, active_idx, note) = load_mn_door_settings();
        let mut nesting =
            NestingGcodeState::from_loaded(loaded_settings.cnc_profiles, active_idx, note.clone());
        nesting.bottom_jobs_collapsed = initial_layout.nesting_bottom_collapsed;
        let mut orders = CloudOrderState::new();
        orders.apply_layout(
            initial_layout.orders_left_width,
            initial_layout.orders_left_collapsed,
        );
        let state = StudioState::load_initial();
        let settings = SettingsTabState::new(loaded_settings.label_settings, note);
        let last_saved_settings_json =
            serde_json::to_string_pretty(&build_settings_file(&nesting, &settings))
                .unwrap_or_default();
        let last_template_id = state.working.id.clone();
        let last_saved_working_json = serde_json::to_string(&state.working).unwrap_or_default();
        let now = Instant::now();
        Self {
            state,
            nesting,
            settings,
            logo_tex,
            cloud,
            orders,
            prod_gate: ProductionOrderGateState::load_initial(),
            #[cfg(feature = "mn-sql")]
            order_sub_tab: OrderSubTab::WebOrders,
            #[cfg(feature = "mn-sql")]
            workflow: OrderWorkflowState::load_initial(),
            ui_layout: UiLayoutManager::new(initial_layout),
            last_saved_settings_json,
            settings_save_deadline: None,
            last_settings_probe: now,
            last_template_id,
            last_saved_working_json,
            template_save_deadline: None,
            last_template_probe: now,
        }
    }

    fn flush_settings_persistence(&mut self, force_now: bool) {
        let should_probe = force_now
            || self.nesting.settings_dirty
            || self.settings.settings_dirty
            || self.last_settings_probe.elapsed() >= Duration::from_millis(800);
        if should_probe {
            self.last_settings_probe = Instant::now();
            let file = build_settings_file(&self.nesting, &self.settings);
            let json = serde_json::to_string_pretty(&file).unwrap_or_default();
            if json != self.last_saved_settings_json {
                if force_now {
                    if save_mn_door_settings_atomic(&file).is_ok() {
                        self.last_saved_settings_json = json;
                        self.settings_save_deadline = None;
                        self.nesting.settings_dirty = false;
                        self.settings.settings_dirty = false;
                    }
                    return;
                }
                self.settings_save_deadline
                    .get_or_insert_with(|| Instant::now() + Duration::from_millis(450));
                self.nesting.settings_dirty = false;
                self.settings.settings_dirty = false;
            } else {
                self.settings_save_deadline = None;
                self.nesting.settings_dirty = false;
                self.settings.settings_dirty = false;
            }
        }
        if !force_now && self.settings_save_deadline.is_some_and(|dl| Instant::now() >= dl) {
            let file = build_settings_file(&self.nesting, &self.settings);
            let json = serde_json::to_string_pretty(&file).unwrap_or_default();
            if save_mn_door_settings_atomic(&file).is_ok() {
                self.last_saved_settings_json = json;
                self.settings_save_deadline = None;
                self.nesting.settings_dirty = false;
                self.settings.settings_dirty = false;
            }
        }
    }

    fn flush_working_template_persistence(&mut self, force_now: bool) {
        if self.prod_gate.is_order_workspace() {
            self.last_template_id = self.state.working.id.clone();
            self.last_saved_working_json =
                serde_json::to_string(&self.state.working).unwrap_or_default();
            self.template_save_deadline = None;
            if force_now {
                self.prod_gate.store.save();
            }
            return;
        }
        if self.state.working.id != self.last_template_id {
            self.last_template_id = self.state.working.id.clone();
            self.last_saved_working_json =
                serde_json::to_string(&self.state.working).unwrap_or_default();
            self.template_save_deadline = None;
            return;
        }
        if force_now || self.last_template_probe.elapsed() >= Duration::from_millis(900) {
            self.last_template_probe = Instant::now();
            let cur_json = serde_json::to_string(&self.state.working).unwrap_or_default();
            if cur_json != self.last_saved_working_json {
                if force_now {
                    self.state.save_current_template_silent();
                    self.last_saved_working_json =
                        serde_json::to_string(&self.state.working).unwrap_or_default();
                    self.template_save_deadline = None;
                    return;
                }
                self.template_save_deadline
                    .get_or_insert_with(|| Instant::now() + Duration::from_millis(600));
            } else {
                self.template_save_deadline = None;
            }
        }
        if !force_now && self.template_save_deadline.is_some_and(|dl| Instant::now() >= dl) {
            self.state.save_current_template_silent();
            self.last_saved_working_json =
                serde_json::to_string(&self.state.working).unwrap_or_default();
            self.template_save_deadline = None;
        }
    }
}

impl eframe::App for MnDoorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.ui_layout.sync_viewport(&ctx);
        self.cloud.poll(&ctx);
        if self.cloud.pending_restart {
            self.flush_settings_persistence(true);
            self.flush_working_template_persistence(true);
            self.ui_layout.flush_if_dirty();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.state.allow_gcode_export = self.cloud.has_permission("gcode.export");
        self.orders.poll(&ctx, &self.cloud, &mut self.state);
        self.prod_gate.sync_with_orders(&mut self.orders, &mut self.state);
        #[cfg(not(feature = "mn-sql"))]
        {
            self.nesting.active_order_summary = self.orders.active_order_badge();
        }
        #[cfg(feature = "mn-sql")]
        {
            self.workflow.poll(&ctx, &mut self.state);
            self.nesting.active_order_summary = match self.order_sub_tab {
                OrderSubTab::WebOrders => self
                    .orders
                    .active_order_badge()
                    .or_else(|| self.workflow.active_order_badge()),
                OrderSubTab::Workflow7Steps => self
                    .workflow
                    .active_order_badge()
                    .or_else(|| self.orders.active_order_badge()),
            };
            if self.nesting.sync_cnc_to_order_requested {
                self.nesting.sync_cnc_to_order_requested = false;
                let sheets = self.nesting.last_exported_sheet_count;
                let pieces = self.nesting.total_queue_pieces();
                let files = self.nesting.last_exported_nc_files.clone();
                self.workflow
                    .record_cnc_export_for_active_order(&mut self.state, sheets, pieces, files);
            }
        }

        egui::Panel::top("top_app_tabs_bar")
            .frame(
                egui::Frame::new()
                    .fill(COLOR_NAV_BG)
                    .inner_margin(egui::Margin::same(0)),
            )
            .exact_size(52.0)
            .show(ui, |ui| {
                draw_top_tab_bar(ui, &mut self.state, self.logo_tex.as_ref());
            });

        let status_resp = egui::Panel::bottom("app_status_guide_bar")
            .frame(
                egui::Frame::new()
                    .fill(COLOR_PANEL_SUB)
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .exact_size(26.0)
            .show(ui, |ui| {
                draw_bottom_status_bar(
                    ui,
                    &ctx,
                    &self.state,
                    &self.nesting,
                    &mut self.cloud,
                    #[cfg(feature = "mn-sql")]
                    &self.workflow,
                );
            })
            .response;
        ui.painter().hline(
            status_resp.rect.x_range(),
            status_resp.rect.top(),
            Stroke::new(1.0, COLOR_LINE),
        );

        match self.state.active_tab {
            AppTab::Production => {
                if self.prod_gate.is_gate_open() {
                    draw_production_order_gate(
                        ui,
                        &ctx,
                        &mut self.orders,
                        &self.cloud,
                        &mut self.state,
                        &mut self.prod_gate,
                    );
                } else {
                    draw_production_order_header_bar(
                        ui,
                        &self.cloud,
                        &mut self.state,
                        &mut self.prod_gate,
                    );

                    let avail_w = ctx.content_rect().width();
                let left_w = self
                    .ui_layout
                    .data
                    .production_left_width
                    .unwrap_or_else(|| (avail_w * 0.24).clamp(260.0, 350.0))
                    .clamp(PROD_LEFT_MIN_W, PROD_LEFT_MAX_W);
                let right_w = self
                    .ui_layout
                    .data
                    .production_right_width
                    .unwrap_or_else(|| (avail_w * 0.25).clamp(285.0, 410.0))
                    .clamp(PROD_RIGHT_MIN_W, PROD_RIGHT_MAX_W);

                let side_frame = egui::Frame::new()
                    .fill(COLOR_PANEL)
                    .stroke(Stroke::new(1.0, COLOR_LINE))
                    .inner_margin(egui::Margin::same(0));

                let prev_tpl_sig = (
                    self.state.working.id.clone(),
                    self.state.working.name.clone(),
                    self.state.active_id.clone(),
                    self.state.working.shapes.len(),
                    self.state.working.params.width.to_bits(),
                    self.state.working.params.height.to_bits(),
                    self.state.working.params.frame_depth.to_bits(),
                    self.state.working.params.frame_width.to_bits(),
                    self.state.working.params.tech_gap.to_bits(),
                    self.state.working.params.floor_gap.to_bits(),
                    self.state.working.params.hinge_gap.to_bits(),
                    self.state.working.params.lock_gap.to_bits(),
                );
                let left_resp = egui::Panel::left("left_templates_pane")
                    .frame(side_frame)
                    .resizable(true)
                    .default_size(left_w)
                    .min_size(PROD_LEFT_MIN_W)
                    .max_size(PROD_LEFT_MAX_W)
                    .show(ui, |ui| {
                        with_locked_panel_rect(ui, |ui| draw_left_panel(ui, &mut self.state));
                    });
                self.ui_layout
                    .set_production_left_width(left_resp.response.rect.width());
                let cur_tpl_sig = (
                    self.state.working.id.clone(),
                    self.state.working.name.clone(),
                    self.state.active_id.clone(),
                    self.state.working.shapes.len(),
                    self.state.working.params.width.to_bits(),
                    self.state.working.params.height.to_bits(),
                    self.state.working.params.frame_depth.to_bits(),
                    self.state.working.params.frame_width.to_bits(),
                    self.state.working.params.tech_gap.to_bits(),
                    self.state.working.params.floor_gap.to_bits(),
                    self.state.working.params.hinge_gap.to_bits(),
                    self.state.working.params.lock_gap.to_bits(),
                );
                if cur_tpl_sig != prev_tpl_sig && self.prod_gate.is_order_workspace() {
                    self.prod_gate.enforce_active_order_specs(&mut self.state);
                }

                let mut action_clicked = false;
                let in_order_workspace = self.prod_gate.is_order_workspace();
                let right_resp = egui::Panel::right("right_params_pane")
                    .frame(side_frame)
                    .resizable(true)
                    .default_size(right_w)
                    .min_size(PROD_RIGHT_MIN_W)
                    .max_size(PROD_RIGHT_MAX_W)
                    .show(ui, |ui| {
                        action_clicked = with_locked_panel_rect(ui, |ui| {
                            if in_order_workspace {
                                draw_right_panel_with_action(
                                    ui,
                                    &mut self.state,
                                    "Xác Nhận",
                                    "Xác nhận hoàn thành cánh hiện tại theo đơn hàng, lưu chuẩn cánh và đồng bộ Nesting & Gcode",
                                )
                            } else {
                                draw_right_panel(ui, &mut self.state)
                            }
                        });
                    });
                self.ui_layout
                    .set_production_right_width(right_resp.response.rect.width());
                if action_clicked {
                    if in_order_workspace {
                        self.prod_gate.confirm_active_item(
                            &mut self.state,
                            &mut self.nesting,
                            &self.cloud,
                            &self.orders,
                        );
                    } else {
                        self.nesting.add_door_from_studio(&mut self.state);
                    }
                }

                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(Color32::from_rgb(233, 238, 244))
                            .inner_margin(egui::Margin::same(0)),
                    )
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        canvas_2d::draw_cad_toolbar(ui, &mut self.state);
                        draw_production_checklist_panel(
                            ui,
                            &ctx,
                            &self.cloud,
                            &mut self.state,
                            &mut self.nesting,
                            &mut self.prod_gate,
                        );

                        let box_avail_h = ui.available_height();
                        egui::Frame::new()
                            .inner_margin(egui::Margin {
                                left: 7,
                                right: 7,
                                top: 6,
                                bottom: 10,
                            })
                            .show(ui, |ui| {
                                let content_h = (box_avail_h - 16.0 - 2.0).max(290.0);
                                egui::Frame::new()
                                    .fill(COLOR_PANEL)
                                    .stroke(Stroke::new(1.0, COLOR_LINE_DARK))
                                    .corner_radius(6)
                                    .inner_margin(egui::Margin::same(1))
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        ui.set_min_height(content_h);
                                        ui.set_max_height(content_h);
                                        canvas_2d::draw_cad_canvas_and_vcb(ui, &mut self.state);
                                        draw_composite_section_panel(
                                            ui,
                                            &self.state.working.params,
                                        );
                                    });
                            });
                    });

                    show_job_assign_modal(&ctx, &mut self.state);
                }
            }
            AppTab::NestingGcode => {
                draw_nesting_gcode_tab(ui, &mut self.state, &mut self.nesting, &mut self.ui_layout);
            }
            AppTab::Settings => {
                #[cfg(feature = "mn-sql")]
                {
                    let wf = &mut self.workflow;
                    let mut drawer = |ui: &mut egui::Ui, studio: &mut StudioState| {
                        draw_workflow_sync_settings(ui, studio, wf);
                    };
                    draw_settings_tab_with_workflow(
                        ui,
                        &mut self.state,
                        &mut self.nesting,
                        &mut self.settings,
                        Some(&mut drawer),
                    );
                }
                #[cfg(not(feature = "mn-sql"))]
                draw_settings_tab_with_workflow(
                    ui,
                    &mut self.state,
                    &mut self.nesting,
                    &mut self.settings,
                    None,
                );
            }
            AppTab::OrderInfo => {
                #[cfg(feature = "mn-sql")]
                {
                    if SHOW_WORKFLOW_7STEPS_SUBTAB {
                        egui::Panel::top("order_info_subtabs")
                            .frame(
                                egui::Frame::new()
                                    .fill(COLOR_PANEL_SUB)
                                    .stroke(Stroke::new(1.0, COLOR_LINE))
                                    .inner_margin(egui::Margin::symmetric(12, 6)),
                            )
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let web_active = self.order_sub_tab == OrderSubTab::WebOrders;
                                    let web_btn = if web_active {
                                        mn_primary_button("Đơn Hàng (Web & Server)", 12.0)
                                    } else {
                                        mn_secondary_button("Đơn Hàng (Web & Server)", 12.0)
                                    };
                                    if ui.add(web_btn).clicked() {
                                        self.order_sub_tab = OrderSubTab::WebOrders;
                                    }

                                    let wf_active =
                                        self.order_sub_tab == OrderSubTab::Workflow7Steps;
                                    let wf_btn = if wf_active {
                                        mn_primary_button("Quy trình 7 bước (MN_SQL)", 12.0)
                                    } else {
                                        mn_secondary_button("Quy trình 7 bước (MN_SQL)", 12.0)
                                    };
                                    if ui.add(wf_btn).clicked() {
                                        self.order_sub_tab = OrderSubTab::Workflow7Steps;
                                    }
                                });
                            });
                        match self.order_sub_tab {
                            OrderSubTab::WebOrders => {
                                draw_orders_tab(
                                    ui,
                                    &mut self.state,
                                    &mut self.nesting,
                                    &self.cloud,
                                    &mut self.orders,
                                    &mut self.ui_layout,
                                );
                            }
                            OrderSubTab::Workflow7Steps => {
                                draw_order_workflow_tab(
                                    ui,
                                    &mut self.state,
                                    &mut self.nesting,
                                    &mut self.workflow,
                                    &mut self.ui_layout,
                                );
                            }
                        }
                    } else {
                        draw_orders_tab(
                            ui,
                            &mut self.state,
                            &mut self.nesting,
                            &self.cloud,
                            &mut self.orders,
                            &mut self.ui_layout,
                        );
                    }
                }
                #[cfg(not(feature = "mn-sql"))]
                draw_orders_tab(
                    ui,
                    &mut self.state,
                    &mut self.nesting,
                    &self.cloud,
                    &mut self.orders,
                    &mut self.ui_layout,
                );
            }
        }

        if !self.cloud.is_unlocked() {
            draw_license_gate_overlay(&ctx, &mut self.cloud, self.logo_tex.as_ref());
        } else if self.cloud.should_show_update_prompt() {
            draw_auto_update_prompt_modal(&ctx, &mut self.cloud, self.logo_tex.as_ref());
        } else if self.cloud.modal_open {
            draw_license_update_modal(&ctx, &mut self.cloud, self.logo_tex.as_ref());
        }

        if let Some((msg, is_err)) = self.state.active_toast().map(|(m, e)| (m.to_string(), e)) {
            egui::Area::new(egui::Id::unique("toast_area"))
                .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -42.0))
                .show(&ctx, |ui| {
                    let bg = if is_err {
                        COLOR_DANGER
                    } else {
                        Color32::from_rgb(30, 41, 59)
                    };
                    egui::Frame::new()
                        .fill(bg)
                        .corner_radius(6)
                        .inner_margin(egui::Margin::symmetric(14, 7))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(msg).color(Color32::WHITE).size(12.0));
                        });
                });
        }

        self.flush_settings_persistence(false);
        self.flush_working_template_persistence(false);
        self.ui_layout.flush_if_ready(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.flush_settings_persistence(true);
        self.flush_working_template_persistence(true);
        self.ui_layout.flush_if_dirty();
    }
}

fn status_bar_guide_text(state: &StudioState, nesting: &NestingGcodeState) -> String {
    match state.active_tab {
        AppTab::Production => format!(
            "{} | Snap: {} | Tag: {}",
            state.tool.guide_text(),
            if state.snap_enabled { "BẬT" } else { "TẮT" },
            if state.show_tags { "BẬT" } else { "TẮT" },
        ),
        AppTab::NestingGcode => {
            if nesting.running {
                format!(
                    "Nesting: {} | Nhấn 'Dừng' ở cột trái để hủy.",
                    nesting.progress.message
                )
            } else {
                match nesting.sub_tab {
                    NestingSubTab::Diagram => {
                        "Sơ Đồ Nesting | Lăn chuột: Zoom | Kéo chuột: Pan | Chọn tấm ván trên thanh trên | Bấm 'Preview Đường Dao' để mô phỏng & cài đặt dao".into()
                    }
                    NestingSubTab::Preview => {
                        "Preview Đường Dao | Kéo thanh tiến trình hoặc bấm Phát để mô phỏng | Chỉnh thông số công việc ở bảng dưới | Bấm '▼ Ẩn' để thu gọn bảng cài đặt dao".into()
                    }
                }
            }
        }
        AppTab::Settings => {
            "Cài Đặt CNC & Tem Nhãn | Chọn máy CNC bên trái | Chỉnh Dao cụ, Header & Footer hoặc Tem Nhãn | Bấm 'Lưu' để đồng bộ Public SSOT".into()
        }
        AppTab::OrderInfo => {
            "Thông Tin Đơn Hàng & Quy Trình MN_SQL (ChinHuei Composite) | Tạo đơn -> Thiết kế mẫu ở Tab 'Sản xuất' -> Đẩy sang 'Nesting & Gcode'".into()
        }
    }
}

fn draw_bottom_status_bar(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    state: &StudioState,
    nesting: &NestingGcodeState,
    cloud: &mut CloudSyncState,
    #[cfg(feature = "mn-sql")] workflow: &OrderWorkflowState,
) {
    let bar_w = ui.available_width().max(240.0);
    ui.set_min_width(bar_w);
    ui.set_max_width(bar_w);
    ui.horizontal(|ui| {
        let (icon_rect, _) = ui.allocate_exact_size(Vec2::new(15.0, 15.0), Sense::hover());
        let p = ui.painter();
        p.circle_stroke(icon_rect.center(), 6.5, Stroke::new(1.1, COLOR_MUTED));
        p.text(
            icon_rect.center(),
            Align2::CENTER_CENTER,
            "i",
            FontId::proportional(10.0),
            COLOR_MUTED,
        );

        let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 14.0), Sense::hover());
        ui.painter().vline(
            sep_rect.center().x,
            sep_rect.y_range(),
            Stroke::new(1.0, COLOR_LINE),
        );

        let badge_txt = format!("Nesting: {} cánh", nesting.total_queue_pieces());
        let badge_galley =
            ui.painter()
                .layout_no_wrap(badge_txt.clone(), FontId::proportional(11.0), COLOR_MUTED);
        let badge_w = badge_galley.size().x + 245.0;
        let text_max_w = (ui.available_width() - badge_w - 8.0).max(80.0);
        let guide = status_bar_guide_text(state, nesting);
        ui.allocate_ui_with_layout(
            Vec2::new(text_max_w, 18.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_max_width(text_max_w);
                ui.add(
                    egui::Label::new(egui::RichText::new(&guide).size(11.5).color(COLOR_INK))
                        .truncate(),
                )
                .on_hover_text(&guide);
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            draw_status_bar_badges(ui, ctx, cloud);
            #[cfg(feature = "mn-sql")]
            {
                let (sync_txt, sync_col) = workflow.sync_status_badge();
                ui.label(egui::RichText::new(sync_txt).size(11.0).color(sync_col));
                if let Some(ord_txt) = workflow.active_order_badge() {
                    ui.label(egui::RichText::new(ord_txt).size(11.0).color(COLOR_INK));
                }
            }
            ui.label(egui::RichText::new(badge_txt).size(11.0).color(COLOR_MUTED));
        });
    });
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    let color_img =
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    Some(ctx.load_texture("chinhuei_logo", color_img, egui::TextureOptions::LINEAR))
}

fn load_window_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Some(Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width: w,
        height: h,
    }))
}

fn run_self_check() -> Result<String, String> {
    let bundled = load_bundled_library()?;
    if bundled.len() != 17 {
        return Err(format!(
            "Expected 17 bundled templates, got {}",
            bundled.len()
        ));
    }

    let mut vars = HashMap::new();
    vars.insert("w".into(), 906.0);
    vars.insert("cv".into(), 120.0);
    let eval_res = eval_formula_map("w - 2*cv", &vars)?;
    if (eval_res - 666.0).abs() > 1e-6 {
        return Err(format!("Formula eval mismatch: {eval_res}"));
    }

    let mut tpl = default_templates()
        .into_iter()
        .find(|t| t.id == "tpl_v2")
        .ok_or_else(|| "Missing built-in template tpl_v2".to_string())?;
    parametrize_template(&mut tpl);
    apply_formulas_to_template(&mut tpl);

    let plan = build_door_geometry(&tpl)?;
    let dxf = export_cnc_dxf(&plan);
    let obj = export_door_obj(&plan);
    if !dxf.contains("MN_CanhCua") || !obj.contains("o MN_CanhCua_leaf") {
        return Err("DXF or OBJ export missing MN_CanhCua".into());
    }
    let roundtrip = import_dxf_text_to_templates(&dxf, "SelfCheck", "sc.dxf", "2026-11-21");
    if roundtrip.is_empty() || (roundtrip[0].params.width - 906.0).abs() > 1.5 {
        return Err("DXF roundtrip validation failed".into());
    }

    tpl.params.frame_depth = 0.0;
    tpl.params.frame_width = 0.0;
    let plan_no_frame = build_door_geometry(&tpl)?;
    if plan_no_frame.stats.frame_built {
        return Err("Value=0 frame disable check failed".into());
    }

    let font_path = find_available_vn_font().unwrap_or("builtin_only");
    Ok(format!(
        "SELF_CHECK_OK\nbundled_templates={}\ncnc_created={}\nfont={font_path}\n",
        bundled.len(),
        plan.stats.cnc_created
    ))
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--self-check") {
        let out_file = args
            .windows(2)
            .find(|w| w[0] == "--self-check-out")
            .map(|w| w[1].clone());
        match run_self_check() {
            Ok(report) => {
                print!("{report}");
                if let Some(p) = out_file {
                    let _ = std::fs::write(p, report.as_bytes());
                }
                return Ok(());
            }
            Err(err) => {
                eprintln!("SELF_CHECK_FAIL: {err}");
                if let Some(p) = out_file {
                    let _ = std::fs::write(p, format!("SELF_CHECK_FAIL: {err}\n"));
                }
                std::process::exit(1);
            }
        }
    }

    let initial_layout = UiLayout::load();
    let mut viewport = initial_layout.apply_to_viewport(
        egui::ViewportBuilder::default().with_title("CHIN HUEI Door Studio"),
    );
    if let Some(ic) = load_window_icon() {
        viewport = viewport.with_icon(ic);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "CHIN HUEI Door Studio",
        options,
        Box::new(|cc| Ok(Box::new(MnDoorApp::new(cc, initial_layout)))),
    )
}
