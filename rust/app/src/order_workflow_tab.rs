//! Tab 1: Thông Tin Đơn Hàng & Quy Trình Đồng Bộ MN_SQL (Composite ChinHuei).
//! Pluggable module controlled by Cargo feature `mn-sql` and runtime `sync_enabled` (Value = 0).

#![forbid(unsafe_code)]

use crate::fonts::{
    COLOR_BG, COLOR_BRAND_RED, COLOR_BRAND_RED_SOFT, COLOR_DANGER, COLOR_GOOD, COLOR_INK,
    COLOR_LINE, COLOR_MUTED, COLOR_PANEL, COLOR_PANEL_SUB, COLOR_PRIMARY, COLOR_PRIMARY_SOFT,
    bold_text, brand_text, mn_danger_button, mn_primary_button, mn_secondary_button,
};
use crate::nesting_gcode_tab::NestingGcodeState;
use crate::state::{AppTab, StudioState};
use crate::ui_layout::{
    UiLayoutManager, WORKFLOW_LEFT_MAX_W, WORKFLOW_LEFT_MIN_W, WORKFLOW_MODAL_MAX_H,
    WORKFLOW_MODAL_MAX_W, WORKFLOW_MODAL_MIN_H, WORKFLOW_MODAL_MIN_W, WORKFLOW_RIGHT_MAX_W,
    WORKFLOW_RIGHT_MIN_W, with_locked_panel_rect,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};
use mn_door_model::round1;
use mn_sql_module::client::{SyncCommand, SyncEvent, WorkflowSyncClient};
use mn_sql_module::config::{
    ConnectionMode, MnSqlModuleConfig, MnSqlSessionTokens, clear_session, load_config,
    load_session, save_config, save_session,
};
use mn_sql_module::offline_store::{LocalWorkflowStore, now_iso_utc};
use mn_sql_module::order_bridge::{
    ChinHueiDoorOrderMeta, OrderCncSummary, OrderDoorLine, build_create_work_item_request,
    build_qr_url, parse_order_meta,
};
use mn_sql_protocol::workflow::{
    CHINHUEI_DEFAULT_WORKFLOW_ID, QrCheckinMode, QrCheckinRequest, QcResult,
    SaveWorkflowTemplateRequest, StepAction, StepActionRequest, StepStatus, WorkItemDetailResponse,
    WorkItemStatus, WorkflowStepInput,
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RightPaneTab {
    Customer,
    QcHistory,
    AuditLog,
}

pub struct OrderWorkflowState {
    pub config: MnSqlModuleConfig,
    pub store: LocalWorkflowStore,
    pub client: WorkflowSyncClient,
    pub session: MnSqlSessionTokens,

    pub selected_item_id: Option<String>,
    pub status_filter: String,
    pub search_query: String,
    right_tab: RightPaneTab,

    // New order form
    pub create_panel_open: bool,
    pub new_code: String,
    pub new_title: String,
    pub new_customer_name: String,
    pub new_customer_phone: String,
    pub new_project_address: String,
    pub new_delivery_date: String,
    pub new_notes: String,
    pub new_workflow_id: String,

    // Editable customer/door draft for selected order
    edit_item_id: Option<String>,
    edit_meta: ChinHueiDoorOrderMeta,
    new_door_qty: usize,

    // Step QC / Defect / QR inputs
    pub qc_note: String,
    pub defect_code: String,
    pub resolve_note: String,
    pub qr_scan_input: String,

    // Custom workflow builder modal
    wf_modal_open: bool,
    wf_edit_id: Option<String>,
    wf_name: String,
    wf_desc: String,
    wf_steps: Vec<WorkflowStepInput>,

    // Sync state
    pub login_username: String,
    pub login_password: String,
    pub connected: bool,
    pub status_message: String,
    pub status_is_err: bool,
    pub busy: bool,
    last_poll_instant: Instant,
}

impl OrderWorkflowState {
    pub fn load_initial() -> Self {
        let config = load_config();
        let store = LocalWorkflowStore::load_default();
        let session = load_session();
        let client = WorkflowSyncClient::start(config.clone());
        let selected_item_id = store.work_items.first().map(|d| d.work_item.id.clone());

        let status_message = if config.sync_enabled == 0 {
            "Chế độ Offline (sync_enabled = 0) — quản lý đơn & quy trình cục bộ.".into()
        } else {
            "Đã bật đồng bộ MN_SQL — sẵn sàng kết nối.".into()
        };

        let mut st = Self {
            new_workflow_id: config.default_workflow_id.clone(),
            config,
            store,
            client,
            session,
            selected_item_id,
            status_filter: "ALL".into(),
            search_query: String::new(),
            right_tab: RightPaneTab::Customer,
            create_panel_open: true,
            new_code: String::new(),
            new_title: String::new(),
            new_customer_name: String::new(),
            new_customer_phone: String::new(),
            new_project_address: String::new(),
            new_delivery_date: String::new(),
            new_notes: String::new(),
            edit_item_id: None,
            edit_meta: ChinHueiDoorOrderMeta::default(),
            new_door_qty: 1,
            qc_note: String::new(),
            defect_code: String::new(),
            resolve_note: String::new(),
            qr_scan_input: String::new(),
            wf_modal_open: false,
            wf_edit_id: None,
            wf_name: String::new(),
            wf_desc: String::new(),
            wf_steps: Vec::new(),
            login_username: "admin".into(),
            login_password: "admin".into(),
            connected: false,
            status_message,
            status_is_err: false,
            busy: false,
            last_poll_instant: Instant::now(),
        };
        st.sync_edit_draft_from_selection();
        if st.config.sync_enabled != 0 {
            st.client.send(SyncCommand::HealthCheck);
            if !st.session.access_token.trim().is_empty()
                || st.config.connection_mode == ConnectionMode::LocalBridge
            {
                st.client.send(SyncCommand::FetchWorkflows);
                st.client.send(SyncCommand::ListWorkItems);
            }
        }
        st
    }

    fn sync_edit_draft_from_selection(&mut self) {
        if self.edit_item_id == self.selected_item_id {
            return;
        }
        self.edit_item_id = self.selected_item_id.clone();
        self.edit_meta = self
            .selected_item_id
            .as_deref()
            .and_then(|id| self.store.active_order_meta(id))
            .unwrap_or_default();
    }

    pub fn active_order_detail(&self) -> Option<&WorkItemDetailResponse> {
        let id = self.selected_item_id.as_deref()?;
        self.store.get_detail(id)
    }

    pub fn active_order_badge(&self) -> Option<String> {
        let detail = self.active_order_detail()?;
        let total = detail.steps.len().max(1);
        Some(format!(
            "Đơn: {} (B{}/{})",
            detail.work_item.code, detail.work_item.current_step, total
        ))
    }

    #[allow(dead_code)]
    pub fn active_order_qr_context(&self) -> (Option<String>, Option<String>) {
        let Some(detail) = self.active_order_detail() else {
            return (None, None);
        };
        let code = Some(detail.work_item.code.clone());
        let qr = detail
            .work_item
            .qr_token
            .as_deref()
            .map(|tok| build_qr_url(&self.config.server_url, tok))
            .filter(|s| !s.is_empty());
        (code, qr)
    }

    pub fn sync_status_badge(&self) -> (String, Color32) {
        if self.config.sync_enabled == 0 {
            ("MN_SQL: Offline (0)".into(), COLOR_MUTED)
        } else if self.connected {
            (
                format!("MN_SQL: Online seq:{}", self.store.last_seen_seq),
                COLOR_GOOD,
            )
        } else {
            ("MN_SQL: Chờ kết nối".into(), COLOR_BRAND_RED)
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context, studio: &mut StudioState) {
        let mut received_any = false;
        while let Some(ev) = self.client.try_recv() {
            received_any = true;
            self.busy = false;
            match ev {
                SyncEvent::HealthOk {
                    service,
                    workflow_steps,
                } => {
                    self.connected = true;
                    self.status_is_err = false;
                    self.status_message =
                        format!("Kết nối {service} OK ({workflow_steps} bước chuẩn).");
                }
                SyncEvent::LoggedIn(user) => {
                    self.connected = true;
                    self.session = load_session();
                    self.status_is_err = false;
                    self.status_message = format!("Đã đăng nhập: {}", user.email);
                    studio.notify(format!("MN_SQL: Đăng nhập {}", user.email), false);
                    self.client.send(SyncCommand::FetchWorkflows);
                    self.client.send(SyncCommand::ListWorkItems);
                }
                SyncEvent::LoggedOut => {
                    self.connected = false;
                    self.session = MnSqlSessionTokens::default();
                    self.status_is_err = false;
                    self.status_message = "Đã đăng xuất phiên MN_SQL.".into();
                }
                SyncEvent::WorkflowsLoaded(wfs) => {
                    self.store.upsert_workflows(wfs);
                    let _ = self.store.save_default();
                }
                SyncEvent::WorkflowSaved(wf) => {
                    let mut wfs = self.store.workflows.clone();
                    if let Some(pos) = wfs.iter().position(|w| w.id == wf.id) {
                        wfs[pos] = wf.clone();
                    } else {
                        wfs.push(wf.clone());
                    }
                    self.store.upsert_workflows(wfs);
                    self.new_workflow_id = wf.id.clone();
                    let _ = self.store.save_default();
                    studio.notify(format!("Đã lưu quy trình '{}'.", wf.name), false);
                }
                SyncEvent::WorkItemsListed(items) => {
                    self.store.upsert_summaries(items);
                    if self.selected_item_id.is_none() {
                        self.selected_item_id =
                            self.store.work_items.first().map(|d| d.work_item.id.clone());
                    }
                    if let Some(sel) = self.selected_item_id.clone()
                        && !sel.starts_with("wi_local_")
                    {
                        self.client.send(SyncCommand::GetWorkItem(sel));
                    }
                    let _ = self.store.save_default();
                }
                SyncEvent::WorkItemDetail(detail) => {
                    let id = detail.work_item.id.clone();
                    self.store.upsert_detail(detail);
                    self.selected_item_id = Some(id.clone());
                    self.edit_item_id = None;
                    self.sync_edit_draft_from_selection();
                    let _ = self.store.save_default();
                    self.connected = true;
                }
                SyncEvent::DeltaPulled(delta) => {
                    self.connected = true;
                    let touched = self
                        .store
                        .apply_delta_events(delta.latest_seq, &delta.events);
                    if !delta.events.is_empty() {
                        let _ = self.store.save_default();
                        for wid in touched {
                            self.client.send(SyncCommand::GetWorkItem(wid));
                        }
                    }
                }
                SyncEvent::SyncDisabledOffline(msg) => {
                    self.connected = false;
                    self.status_is_err = false;
                    self.status_message = msg;
                }
                SyncEvent::Error { status, message } => {
                    self.status_is_err = true;
                    self.status_message = if let Some(st) = status {
                        format!("Lỗi ({st}): {message}")
                    } else {
                        message.clone()
                    };
                    if status == Some(409) {
                        if let Some(sel) = self.selected_item_id.clone() {
                            self.client.send(SyncCommand::GetWorkItem(sel));
                        }
                        studio.notify("Xung đột phiên bản (409) — đã tải lại dữ liệu mới nhất.", true);
                    } else {
                        studio.notify(self.status_message.clone(), true);
                    }
                }
            }
        }

        // Value = 0 rule: poll_interval_sec == 0 disables background polling.
        if self.config.sync_enabled != 0
            && self.config.poll_interval_sec > 0
            && self.last_poll_instant.elapsed()
                >= Duration::from_secs(self.config.poll_interval_sec as u64)
            && (!self.session.access_token.trim().is_empty()
                || self.config.connection_mode == ConnectionMode::LocalBridge)
        {
            self.last_poll_instant = Instant::now();
            self.client.send(SyncCommand::PullDelta {
                since_seq: self.store.last_seen_seq,
            });
        }

        if received_any {
            ctx.request_repaint();
        }
    }

    pub fn trigger_create_order(&mut self, studio: &mut StudioState) {
        let code = self.new_code.trim().to_string();
        let title = self.new_title.trim().to_string();
        if code.is_empty() || title.is_empty() {
            studio.notify("Vui lòng nhập Mã đơn hàng và Tên công trình / Hạng mục.", true);
            return;
        }
        let meta = ChinHueiDoorOrderMeta {
            customer_name: self.new_customer_name.trim().to_string(),
            customer_phone: self.new_customer_phone.trim().to_string(),
            project_address: self.new_project_address.trim().to_string(),
            delivery_date: self.new_delivery_date.trim().to_string(),
            notes: self.new_notes.trim().to_string(),
            doors: Vec::new(),
            cnc_summary: None,
        };
        let wf_id = if self.new_workflow_id.trim().is_empty() {
            CHINHUEI_DEFAULT_WORKFLOW_ID.to_string()
        } else {
            self.new_workflow_id.clone()
        };

        if self.config.sync_enabled != 0 && self.is_online_auth_ready() {
            self.busy = true;
            let req = build_create_work_item_request(code, title, Some(wf_id), None, &meta);
            self.client.send(SyncCommand::CreateWorkItem(req));
            studio.notify("Đang gửi lệnh tạo đơn lên máy chủ ChinHuei...", false);
        } else {
            let actor = if self.session.user_email.trim().is_empty() {
                "local@chinhuei.vn"
            } else {
                self.session.user_email.as_str()
            };
            match self
                .store
                .create_local_order(&code, &title, Some(&wf_id), &meta, actor)
            {
                Ok(detail) => {
                    self.selected_item_id = Some(detail.work_item.id.clone());
                    self.edit_item_id = None;
                    self.sync_edit_draft_from_selection();
                    let _ = self.store.save_default();
                    studio.notify(format!("Đã tạo đơn hàng cục bộ '{}'.", detail.work_item.code), false);
                }
                Err(err) => {
                    studio.notify(err, true);
                    return;
                }
            }
        }

        self.new_code.clear();
        self.new_title.clear();
        self.new_notes.clear();
    }

    pub fn trigger_step_action(
        &mut self,
        studio: &mut StudioState,
        step_no: u8,
        expected_version: i64,
        action: StepAction,
    ) {
        let Some(work_item_id) = self.selected_item_id.clone() else {
            return;
        };

        if self.config.sync_enabled != 0
            && self.is_online_auth_ready()
            && !work_item_id.starts_with("wi_local_")
        {
            self.busy = true;
            let req = StepActionRequest {
                expected_version,
                action,
                app_id: Some(self.config.app_id.clone()),
                device_id: Some(self.config.device_id.clone()),
                comment: None,
            };
            self.client.send(SyncCommand::StepAction {
                work_item_id,
                step_no,
                req,
            });
        } else {
            let actor = if self.session.user_email.trim().is_empty() {
                "local@chinhuei.vn"
            } else {
                self.session.user_email.as_str()
            };
            match self
                .store
                .apply_local_step_action(&work_item_id, step_no, &action, actor)
            {
                Ok(_) => {
                    let _ = self.store.save_default();
                    studio.notify(format!("Đã cập nhật Bước {step_no} (cục bộ)."), false);
                }
                Err(e) => studio.notify(e, true),
            }
        }
    }

    pub fn record_cnc_export_for_active_order(
        &mut self,
        studio: &mut StudioState,
        sheet_count: usize,
        piece_count: usize,
        nc_files: Vec<String>,
    ) {
        let Some(work_item_id) = self.selected_item_id.clone() else {
            studio.notify("Chưa chọn đơn hàng ở Tab 1 để ghi nhận kết quả CNC.", true);
            return;
        };
        let mut meta = self
            .store
            .active_order_meta(&work_item_id)
            .unwrap_or_default();
        meta.cnc_summary = Some(OrderCncSummary {
            sheet_count,
            door_piece_count: piece_count,
            nc_files,
            exported_at: now_iso_utc(),
        });
        let _ = self.store.update_local_order_meta(&work_item_id, &meta);
        if self.edit_item_id.as_deref() == Some(work_item_id.as_str()) {
            self.edit_meta = meta;
        }
        let _ = self.store.save_default();

        // Advance step 3 (B3: Nesting phôi & Xuất G-code CNC) if it's Ready/Rework/InProgress.
        if let Some(detail) = self.store.get_detail(&work_item_id)
            && let Some(step3) = detail.steps.iter().find(|s| s.step_no == 3)
        {
            let ver = step3.version;
            match step3.status {
                StepStatus::Ready | StepStatus::Rework => {
                    self.trigger_step_action(studio, 3, ver, StepAction::Start);
                }
                StepStatus::InProgress => {
                    self.trigger_step_action(studio, 3, ver, StepAction::Finish);
                }
                _ => {}
            }
        }
        studio.notify(
            format!("Đã cập nhật dữ liệu Nesting/G-code ({sheet_count} tấm, {piece_count} cánh) vào đơn."),
            false,
        );
    }

    fn is_online_auth_ready(&self) -> bool {
        !self.session.access_token.trim().is_empty()
            || self.config.connection_mode == ConnectionMode::LocalBridge
    }

    pub fn apply_and_save_config(&mut self, studio: &mut StudioState) {
        if self.config.sync_enabled == 0 {
            self.connected = false;
            self.status_is_err = false;
            self.status_message = "Đã tắt đồng bộ MN_SQL (sync_enabled = 0).".into();
        }
        self.client
            .send(SyncCommand::ReloadConfig(self.config.clone()));
        match save_config(&self.config) {
            Ok(path) => studio.notify(
                format!("Đã lưu cấu hình Module MN_SQL ({}).", path.display()),
                false,
            ),
            Err(e) => studio.notify(e, true),
        }
    }
}

fn status_badge_colors(st: WorkItemStatus) -> (&'static str, Color32, Color32) {
    match st {
        WorkItemStatus::Open => ("MỚI TẠO", Color32::from_rgb(239, 246, 255), COLOR_PRIMARY),
        WorkItemStatus::InProgress => (
            "ĐANG SẢN XUẤT",
            Color32::from_rgb(254, 243, 199),
            Color32::from_rgb(180, 83, 9),
        ),
        WorkItemStatus::BlockedDefect => ("LỖI / TẠM DỪNG", COLOR_BRAND_RED_SOFT, COLOR_DANGER),
        WorkItemStatus::Completed => (
            "HOÀN TẤT",
            Color32::from_rgb(220, 252, 231),
            COLOR_GOOD,
        ),
        WorkItemStatus::Cancelled => ("ĐÃ HỦY", COLOR_PANEL_SUB, COLOR_MUTED),
    }
}

fn step_status_style(st: StepStatus) -> (&'static str, Color32, Color32) {
    match st {
        StepStatus::Locked => ("Khóa", COLOR_PANEL_SUB, COLOR_MUTED),
        StepStatus::Ready => ("Sẵn sàng", Color32::from_rgb(239, 246, 255), COLOR_PRIMARY),
        StepStatus::InProgress => (
            "Đang làm",
            Color32::from_rgb(254, 243, 199),
            Color32::from_rgb(180, 83, 9),
        ),
        StepStatus::WaitingQc => (
            "Chờ QC",
            Color32::from_rgb(243, 232, 255),
            Color32::from_rgb(126, 34, 206),
        ),
        StepStatus::Rework => (
            "Làm lại",
            Color32::from_rgb(255, 237, 213),
            Color32::from_rgb(194, 65, 12),
        ),
        StepStatus::BlockedDefect => ("Lỗi nặng", COLOR_BRAND_RED_SOFT, COLOR_DANGER),
        StepStatus::Completed => (
            "Hoàn thành",
            Color32::from_rgb(220, 252, 231),
            COLOR_GOOD,
        ),
    }
}

fn draw_pill(ui: &mut egui::Ui, label: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(bold_text(label, 10.0).color(fg));
        });
}

pub fn draw_order_workflow_tab(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    nesting: &mut NestingGcodeState,
    wf: &mut OrderWorkflowState,
    ui_layout: &mut UiLayoutManager,
) {
    wf.sync_edit_draft_from_selection();
    let ctx = ui.ctx().clone();
    let avail_w = ctx.content_rect().width();
    let left_w = ui_layout
        .data
        .workflow_left_width
        .unwrap_or_else(|| (avail_w * 0.23).clamp(260.0, 320.0))
        .clamp(WORKFLOW_LEFT_MIN_W, WORKFLOW_LEFT_MAX_W);
    let right_w = ui_layout
        .data
        .workflow_right_width
        .unwrap_or_else(|| (avail_w * 0.25).clamp(285.0, 360.0))
        .clamp(WORKFLOW_RIGHT_MIN_W, WORKFLOW_RIGHT_MAX_W);

    let side_frame = egui::Frame::new()
        .fill(COLOR_PANEL)
        .stroke(Stroke::new(1.0, COLOR_LINE))
        .inner_margin(Margin::same(0));

    let left_resp = egui::Panel::left("order_wf_left_pane")
        .frame(side_frame)
        .resizable(true)
        .default_size(left_w)
        .min_size(WORKFLOW_LEFT_MIN_W)
        .max_size(WORKFLOW_LEFT_MAX_W)
        .show(ui, |ui| {
            with_locked_panel_rect(ui, |ui| draw_left_orders_pane(ui, studio, wf));
        });
    ui_layout.set_workflow_left_width(left_resp.response.rect.width());

    let right_resp = egui::Panel::right("order_wf_right_pane")
        .frame(side_frame)
        .resizable(true)
        .default_size(right_w)
        .min_size(WORKFLOW_RIGHT_MIN_W)
        .max_size(WORKFLOW_RIGHT_MAX_W)
        .show(ui, |ui| {
            with_locked_panel_rect(ui, |ui| draw_right_details_pane(ui, studio, wf));
        });
    ui_layout.set_workflow_right_width(right_resp.response.rect.width());

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(COLOR_BG)
                .inner_margin(Margin::same(10)),
        )
        .show(ui, |ui| {
            draw_center_pipeline_pane(ui, studio, nesting, wf);
        });

    draw_custom_workflow_modal(&ctx, studio, wf, ui_layout);
}

fn draw_left_orders_pane(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    wf: &mut OrderWorkflowState,
) {
    let pane_w = ui.available_width();
    let inner_w = (pane_w - 20.0).max(160.0);

    egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .inner_margin(Margin::symmetric(10, 9))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.horizontal(|ui| {
                ui.label(brand_text("ĐƠN HÀNG COMPOSITE", 12.0).color(COLOR_BRAND_RED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let toggle_lbl = if wf.create_panel_open { "Thu gọn" } else { "+ Tạo đơn" };
                    if ui.add(mn_secondary_button(toggle_lbl, 10.5)).clicked() {
                        wf.create_panel_open = !wf.create_panel_open;
                    }
                });
            });
        });

    ui.painter().hline(
        ui.available_rect_before_wrap().x_range(),
        ui.cursor().top(),
        Stroke::new(1.0, COLOR_LINE),
    );

    egui::ScrollArea::vertical()
        .id_salt("order_wf_left_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    let scroll_w = (ui.available_width() - 4.0).max(100.0);
                    ui.set_max_width(scroll_w);
                    if wf.create_panel_open {
                        egui::Frame::new()
                            .fill(COLOR_PANEL_SUB)
                            .stroke(Stroke::new(1.0, COLOR_LINE))
                            .corner_radius(6)
                            .inner_margin(Margin::same(9))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(bold_text("Tạo đơn mới", 11.5).color(COLOR_INK));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .small_button("⚙ Quy trình")
                                                .on_hover_text("Tùy biến các bước quy trình (1..20 bước)")
                                                .clicked()
                                            {
                                                let active_wf =
                                                    wf.store.active_workflow(&wf.new_workflow_id);
                                                wf.wf_edit_id = None;
                                                wf.wf_name = format!("{} (Tùy chỉnh)", active_wf.name);
                                                wf.wf_desc = active_wf.description.unwrap_or_default();
                                                wf.wf_steps = active_wf
                                                    .steps
                                                    .iter()
                                                    .map(|s| WorkflowStepInput {
                                                        code: s.code.clone(),
                                                        title: s.title.clone(),
                                                        requires_qc: s.requires_qc,
                                                    })
                                                    .collect();
                                                wf.wf_modal_open = true;
                                            }
                                        },
                                    );
                                });
                                ui.add_space(4.0);

                                let selected_wf_name = wf
                                    .store
                                    .workflows
                                    .iter()
                                    .find(|w| w.id == wf.new_workflow_id)
                                    .map(|w| w.name.as_str())
                                    .unwrap_or("Composite ChinHuei (7 bước)");
                                egui::ComboBox::from_id_salt("new_order_wf_cb")
                                    .width(inner_w - 20.0)
                                    .selected_text(selected_wf_name)
                                    .show_ui(ui, |ui| {
                                        for w in &wf.store.workflows {
                                            ui.selectable_value(
                                                &mut wf.new_workflow_id,
                                                w.id.clone(),
                                                format!("{} ({} bước)", w.name, w.step_count),
                                            );
                                        }
                                    });

                                ui.add_space(4.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut wf.new_code)
                                        .hint_text("Mã đơn (VD: CH-2026-001)")
                                        .desired_width(inner_w - 20.0),
                                );
                                ui.add_space(3.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut wf.new_title)
                                        .hint_text("Tên công trình / Lô cửa")
                                        .desired_width(inner_w - 20.0),
                                );
                                ui.add_space(3.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut wf.new_customer_name)
                                        .hint_text("Tên khách hàng / Đại lý")
                                        .desired_width(inner_w - 20.0),
                                );
                                ui.add_space(3.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut wf.new_customer_phone)
                                        .hint_text("SĐT liên hệ")
                                        .desired_width(inner_w - 20.0),
                                );
                                ui.add_space(6.0);
                                if ui
                                    .add_sized(
                                        [inner_w - 20.0, 28.0],
                                        mn_primary_button("Khởi tạo đơn hàng", 11.5),
                                    )
                                    .clicked()
                                {
                                    wf.trigger_create_order(studio);
                                }
                            });
                        ui.add_space(8.0);
                    }

                    // Search & sync controls
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut wf.search_query)
                                .hint_text("Tìm mã đơn / công trình...")
                                .desired_width((inner_w - 64.0).max(80.0)),
                        );
                        if ui
                            .add_sized([58.0, 24.0], mn_secondary_button("Đồng bộ", 10.5))
                            .clicked()
                        {
                            if wf.config.sync_enabled == 0 {
                                studio.notify(
                                    "Đang tắt đồng bộ (sync_enabled = 0). Bật tại Cài Đặt -> Đồng bộ Quy trình.",
                                    false,
                                );
                            } else {
                                wf.client.send(SyncCommand::FetchWorkflows);
                                wf.client.send(SyncCommand::ListWorkItems);
                            }
                        }
                    });
                    ui.add_space(5.0);

                    ui.horizontal_wrapped(|ui| {
                        for (code, lbl) in [
                            ("ALL", "Tất cả"),
                            ("OPEN", "Mới"),
                            ("IN_PROGRESS", "Đang SX"),
                            ("BLOCKED_DEFECT", "Lỗi"),
                            ("COMPLETED", "Xong"),
                        ] {
                            let active = wf.status_filter == code;
                            let btn = if active {
                                mn_primary_button(lbl, 10.0)
                            } else {
                                mn_secondary_button(lbl, 10.0)
                            };
                            if ui.add(btn).clicked() {
                                wf.status_filter = code.into();
                            }
                        }
                    });
                    ui.add_space(8.0);

                    let q = wf.search_query.trim().to_lowercase();
                    let filter = wf.status_filter.clone();
                    let items: Vec<(String, String, String, u8, usize, WorkItemStatus, usize)> = wf
                        .store
                        .work_items
                        .iter()
                        .filter(|d| {
                            let st_ok = match filter.as_str() {
                                "OPEN" => d.work_item.status == WorkItemStatus::Open,
                                "IN_PROGRESS" => d.work_item.status == WorkItemStatus::InProgress,
                                "BLOCKED_DEFECT" => {
                                    d.work_item.status == WorkItemStatus::BlockedDefect
                                }
                                "COMPLETED" => d.work_item.status == WorkItemStatus::Completed,
                                _ => true,
                            };
                            if !st_ok {
                                return false;
                            }
                            if q.is_empty() {
                                return true;
                            }
                            let meta = parse_order_meta(&d.work_item.metadata_json);
                            d.work_item.code.to_lowercase().contains(&q)
                                || d.work_item.title.to_lowercase().contains(&q)
                                || meta.customer_name.to_lowercase().contains(&q)
                        })
                        .map(|d| {
                            let meta = parse_order_meta(&d.work_item.metadata_json);
                            (
                                d.work_item.id.clone(),
                                d.work_item.code.clone(),
                                d.work_item.title.clone(),
                                d.work_item.current_step,
                                d.steps.len().max(1),
                                d.work_item.status,
                                meta.total_door_qty(),
                            )
                        })
                        .collect();

                    if items.is_empty() {
                        ui.label(
                            RichText::new("Chưa có đơn hàng nào khớp bộ lọc.")
                                .size(11.5)
                                .color(COLOR_MUTED),
                        );
                    }

                    for (id, code, title, cur_step, total_steps, status, door_qty) in items {
                        let is_sel = wf.selected_item_id.as_deref() == Some(id.as_str());
                        let (st_lbl, st_bg, st_fg) = status_badge_colors(status);
                        let resp = egui::Frame::new()
                            .fill(if is_sel {
                                COLOR_PRIMARY_SOFT
                            } else {
                                COLOR_PANEL
                            })
                            .stroke(Stroke::new(
                                if is_sel { 1.5 } else { 1.0 },
                                if is_sel { COLOR_PRIMARY } else { COLOR_LINE },
                            ))
                            .corner_radius(6)
                            .inner_margin(Margin::symmetric(9, 7))
                            .show(ui, |ui| {
                                ui.set_min_width(inner_w - 20.0);
                                ui.horizontal(|ui| {
                                    ui.label(bold_text(&code, 12.0).color(COLOR_INK));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| draw_pill(ui, st_lbl, st_bg, st_fg),
                                    );
                                });
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&title).size(11.5).color(COLOR_INK),
                                    )
                                    .truncate(),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "Bước {cur_step}/{total_steps}  •  {door_qty} cánh cửa"
                                    ))
                                    .size(10.5)
                                    .color(COLOR_MUTED),
                                );
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            wf.selected_item_id = Some(id.clone());
                            wf.edit_item_id = None;
                            wf.sync_edit_draft_from_selection();
                            if wf.config.sync_enabled != 0 && !id.starts_with("wi_local_") {
                                wf.client.send(SyncCommand::GetWorkItem(id));
                            }
                        }
                        ui.add_space(5.0);
                    }
                });
        });
}

fn draw_center_pipeline_pane(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    nesting: &mut NestingGcodeState,
    wf: &mut OrderWorkflowState,
) {
    let Some(detail) = wf.active_order_detail().cloned() else {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.label(
                brand_text("CHIN HUEI COMPOSITE WORKFLOW (MN_SQL)", 16.0).color(COLOR_INK),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Tạo đơn hàng mới bên trái hoặc chọn đơn hiện có để điều phối quy trình 7 bước, thiết kế cửa và Nesting CNC.")
                    .size(12.5)
                    .color(COLOR_MUTED),
            );
        });
        return;
    };

    let (st_lbl, st_bg, st_fg) = status_badge_colors(detail.work_item.status);
    let qr_url = detail
        .work_item
        .qr_token
        .as_deref()
        .map(|t| build_qr_url(&wf.config.server_url, t))
        .unwrap_or_default();

    egui::ScrollArea::vertical()
        .id_salt("order_wf_center_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Order Header Card
            egui::Frame::new()
                .fill(COLOR_PANEL)
                .stroke(Stroke::new(1.0, COLOR_LINE))
                .corner_radius(8)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(brand_text(&detail.work_item.code, 15.0).color(COLOR_BRAND_RED));
                        ui.label(bold_text(&detail.work_item.title, 14.0).color(COLOR_INK));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            draw_pill(ui, st_lbl, st_bg, st_fg);
                            ui.label(
                                RichText::new(format!("v{}", detail.work_item.version))
                                    .size(11.0)
                                    .color(COLOR_MUTED),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Quy trình: {}  |  Bước hiện tại: {}/{}",
                                detail.work_item.workflow_id,
                                detail.work_item.current_step,
                                detail.steps.len()
                            ))
                            .size(11.5)
                            .color(COLOR_MUTED),
                        );
                        if !qr_url.is_empty()
                            && ui
                                .small_button("Sao chép link QR")
                                .on_hover_text(&qr_url)
                                .clicked()
                        {
                            ui.ctx().copy_text(qr_url.clone());
                            studio.notify("Đã sao chép URL QR của đơn hàng.", false);
                        }
                    });
                });

            ui.add_space(10.0);

            // 7-Step (or custom 1..20 step) Pipeline Cards
            egui::Frame::new()
                .fill(COLOR_PANEL)
                .stroke(Stroke::new(1.0, COLOR_LINE))
                .corner_radius(8)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.label(
                        bold_text("TIẾN ĐỘ CÔNG ĐOẠN & KIỂM ĐỊNH QC", 12.5).color(COLOR_INK),
                    );
                    ui.add_space(6.0);

                    // QC / Defect inputs bar
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Ghi chú QC / Lỗi:").size(11.0).color(COLOR_MUTED));
                        ui.add(
                            egui::TextEdit::singleline(&mut wf.qc_note)
                                .hint_text("Nhập ghi chú QC / nguyên nhân...")
                                .desired_width(210.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut wf.defect_code)
                                .hint_text("Mã lỗi (khi DEFECT)")
                                .desired_width(130.0),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut wf.resolve_note)
                                .hint_text("Phương án khắc phục")
                                .desired_width(160.0),
                        );
                    });
                    ui.add_space(8.0);

                    for step in &detail.steps {
                        let (lbl, bg, fg) = step_status_style(step.status);
                        let is_current = step.step_no == detail.work_item.current_step;
                        egui::Frame::new()
                            .fill(if is_current {
                                Color32::from_rgb(249, 250, 255)
                            } else {
                                COLOR_PANEL_SUB
                            })
                            .stroke(Stroke::new(
                                if is_current { 1.4 } else { 1.0 },
                                if is_current { COLOR_PRIMARY } else { COLOR_LINE },
                            ))
                            .corner_radius(6)
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        bold_text(format!("{}. {}", step.code, step.title), 12.0)
                                            .color(COLOR_INK),
                                    );
                                    if step.requires_qc {
                                        draw_pill(
                                            ui,
                                            "QC",
                                            Color32::from_rgb(243, 232, 255),
                                            Color32::from_rgb(126, 34, 206),
                                        );
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            draw_pill(ui, lbl, bg, fg);
                                            ui.label(
                                                RichText::new(format!("Lần {}", step.attempt_no))
                                                    .size(10.5)
                                                    .color(COLOR_MUTED),
                                            );
                                        },
                                    );
                                });

                                if let Some(note) = &step.last_qc_note
                                    && !note.trim().is_empty()
                                {
                                    ui.label(
                                        RichText::new(format!("QC gần nhất: {note}"))
                                            .size(11.0)
                                            .color(COLOR_MUTED),
                                    );
                                }

                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    match step.status {
                                        StepStatus::Ready | StepStatus::Rework => {
                                            if ui
                                                .add(mn_primary_button("▶ Bắt đầu", 11.0))
                                                .clicked()
                                            {
                                                wf.trigger_step_action(
                                                    studio,
                                                    step.step_no,
                                                    step.version,
                                                    StepAction::Start,
                                                );
                                            }
                                        }
                                        StepStatus::InProgress => {
                                            if ui
                                                .add(mn_primary_button("✓ Hoàn thành bước", 11.0))
                                                .clicked()
                                            {
                                                wf.trigger_step_action(
                                                    studio,
                                                    step.step_no,
                                                    step.version,
                                                    StepAction::Finish,
                                                );
                                            }
                                        }
                                        StepStatus::WaitingQc => {
                                            if ui
                                                .add(mn_primary_button("QC Đạt (PASS)", 11.0))
                                                .clicked()
                                            {
                                                wf.trigger_step_action(
                                                    studio,
                                                    step.step_no,
                                                    step.version,
                                                    StepAction::SubmitQc {
                                                        result: QcResult::Pass,
                                                        defect_code: None,
                                                        note: wf.qc_note.trim().to_string(),
                                                    },
                                                );
                                            }
                                            if ui
                                                .add(mn_secondary_button("Làm lại (REWORK)", 11.0))
                                                .clicked()
                                            {
                                                let note = if wf.qc_note.trim().is_empty() {
                                                    "Không đạt QC — yêu cầu sửa lại".into()
                                                } else {
                                                    wf.qc_note.trim().to_string()
                                                };
                                                wf.trigger_step_action(
                                                    studio,
                                                    step.step_no,
                                                    step.version,
                                                    StepAction::SubmitQc {
                                                        result: QcResult::NotPassed,
                                                        defect_code: None,
                                                        note,
                                                    },
                                                );
                                            }
                                            if ui
                                                .add(mn_danger_button("Báo Lỗi (DEFECT)", 11.0))
                                                .clicked()
                                            {
                                                let code = if wf.defect_code.trim().is_empty() {
                                                    "CH_DEFECT".into()
                                                } else {
                                                    wf.defect_code.trim().to_string()
                                                };
                                                let note = if wf.qc_note.trim().is_empty() {
                                                    "Phát hiện lỗi nghiêm trọng".into()
                                                } else {
                                                    wf.qc_note.trim().to_string()
                                                };
                                                wf.trigger_step_action(
                                                    studio,
                                                    step.step_no,
                                                    step.version,
                                                    StepAction::SubmitQc {
                                                        result: QcResult::Defect,
                                                        defect_code: Some(code),
                                                        note,
                                                    },
                                                );
                                            }
                                        }
                                        StepStatus::BlockedDefect => {
                                            if ui
                                                .add(mn_primary_button("Khắc phục & Mở lại", 11.0))
                                                .clicked()
                                            {
                                                let note = if wf.resolve_note.trim().is_empty() {
                                                    "Đã xử lý lỗi xong".into()
                                                } else {
                                                    wf.resolve_note.trim().to_string()
                                                };
                                                wf.trigger_step_action(
                                                    studio,
                                                    step.step_no,
                                                    step.version,
                                                    StepAction::ResolveDefect { note },
                                                );
                                            }
                                        }
                                        StepStatus::Locked | StepStatus::Completed => {}
                                    }

                                    if let Some(st_qr) = &step.qr_token
                                        && ui.small_button("Copy QR bước").clicked()
                                    {
                                        let url = build_qr_url(&wf.config.server_url, st_qr);
                                        ui.ctx().copy_text(url);
                                        studio.notify(
                                            format!("Đã sao chép QR bước {}.", step.code),
                                            false,
                                        );
                                    }
                                });
                            });
                        ui.add_space(5.0);
                    }
                });

            ui.add_space(10.0);

            // Linked Composite Doors List Card (Bridges Tab 1 <-> Tab 2 <-> Tab 3)
            egui::Frame::new()
                .fill(COLOR_PANEL)
                .stroke(Stroke::new(1.0, COLOR_LINE))
                .corner_radius(8)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            bold_text(
                                format!(
                                    "DANH SÁCH CỬA COMPOSITE TRONG ĐƠN ({} mẫu / {} cánh)",
                                    wf.edit_meta.doors.len(),
                                    wf.edit_meta.total_door_qty()
                                ),
                                12.5,
                            )
                            .color(COLOR_INK),
                        );
                        ui.add_space(8.0);
                        ui.label(RichText::new("SL:").size(11.0).color(COLOR_MUTED));
                        if ui.small_button("-").clicked() && wf.new_door_qty > 1 {
                            wf.new_door_qty -= 1;
                        }
                        ui.label(bold_text(wf.new_door_qty.to_string(), 11.5).color(COLOR_INK));
                        if ui.small_button("+").clicked() {
                            wf.new_door_qty += 1;
                        }
                    });
                    ui.add_space(6.0);

                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(mn_primary_button(
                                "+ Lấy mẫu đang thiết kế (Tab 2)",
                                11.5,
                            ))
                            .clicked()
                        {
                            studio.apply_formulas();
                            let lid = format!("door_{}", wf.edit_meta.doors.len() + 1);
                            let line = OrderDoorLine::from_door_template(
                                lid,
                                &studio.working,
                                wf.new_door_qty,
                            );
                            wf.edit_meta.doors.push(line);
                            let _ = wf
                                .store
                                .update_local_order_meta(&detail.work_item.id, &wf.edit_meta);
                            let _ = wf.store.save_default();
                            studio.notify(
                                format!(
                                    "Đã thêm mẫu '{}' vào đơn {}.",
                                    studio.working.name, detail.work_item.code
                                ),
                                false,
                            );
                        }

                        if !wf.edit_meta.doors.is_empty()
                            && ui
                                .add(mn_secondary_button(
                                    "Đẩy toàn bộ sang Nesting & Gcode (Tab 3) →",
                                    11.5,
                                ))
                                .clicked()
                        {
                            let mut pushed = 0usize;
                            for d in &wf.edit_meta.doors {
                                if let Some(tpl) = &d.template_snapshot {
                                    nesting.add_template_to_queue(
                                        studio,
                                        tpl,
                                        &d.material,
                                        d.qty,
                                    );
                                    pushed += d.qty;
                                }
                            }
                            if pushed > 0 {
                                studio.set_active_tab(AppTab::NestingGcode);
                                studio.notify(
                                    format!(
                                        "Đã đẩy {pushed} cánh cửa từ đơn {} sang Nesting & G-code.",
                                        detail.work_item.code
                                    ),
                                    false,
                                );
                            } else {
                                studio.notify(
                                    "Các dòng cửa trong đơn chưa có dữ liệu hình học CAD.",
                                    true,
                                );
                            }
                        }
                    });

                    ui.add_space(6.0);
                    if wf.edit_meta.doors.is_empty() {
                        ui.label(
                            RichText::new("Chưa có mẫu cửa nào. Hãy thiết kế ở Tab '2. Sản xuất' rồi bấm '+ Lấy mẫu đang thiết kế'.")
                                .size(11.5)
                                .color(COLOR_MUTED),
                        );
                    } else {
                        let mut remove_idx: Option<usize> = None;
                        let mut open_idx: Option<usize> = None;
                        for (idx, line) in wf.edit_meta.doors.iter().enumerate() {
                            egui::Frame::new()
                                .fill(COLOR_PANEL_SUB)
                                .stroke(Stroke::new(1.0, COLOR_LINE))
                                .corner_radius(5)
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            bold_text(
                                                format!(
                                                    "{}. {} ({}×{}×{} mm) × {}",
                                                    idx + 1,
                                                    line.template_name,
                                                    round1(line.width_mm),
                                                    round1(line.height_mm),
                                                    round1(line.thickness_mm),
                                                    line.qty
                                                ),
                                                11.5,
                                            )
                                            .color(COLOR_INK),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.small_button("Xóa").clicked() {
                                                    remove_idx = Some(idx);
                                                }
                                                if line.template_snapshot.is_some()
                                                    && ui.small_button("Mở CAD (Tab 2)").clicked()
                                                {
                                                    open_idx = Some(idx);
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(4.0);
                        }
                        if let Some(oi) = open_idx
                            && let Some(tpl) = wf.edit_meta.doors[oi].template_snapshot.clone()
                        {
                            studio.working = tpl;
                            studio.apply_formulas();
                            studio.set_active_tab(AppTab::Production);
                            studio.notify("Đã mở mẫu cửa từ đơn hàng sang Tab Sản xuất.", false);
                        }
                        if let Some(ri) = remove_idx {
                            wf.edit_meta.doors.remove(ri);
                            let _ = wf
                                .store
                                .update_local_order_meta(&detail.work_item.id, &wf.edit_meta);
                            let _ = wf.store.save_default();
                        }
                    }

                    if let Some(cnc) = &wf.edit_meta.cnc_summary {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "CNC gần nhất: {} tấm ván • {} cánh • {} file .nc",
                                cnc.sheet_count,
                                cnc.door_piece_count,
                                cnc.nc_files.len()
                            ))
                            .size(11.0)
                            .color(COLOR_GOOD),
                        );
                    }
                });
        });
}

fn draw_right_details_pane(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    wf: &mut OrderWorkflowState,
) {
    let pane_w = ui.available_width();
    let inner_w = (pane_w - 20.0).max(170.0);

    egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.horizontal(|ui| {
                for (tab, lbl) in [
                    (RightPaneTab::Customer, "Khách hàng & QR"),
                    (RightPaneTab::QcHistory, "QC"),
                    (RightPaneTab::AuditLog, "Nhật ký"),
                ] {
                    let act = wf.right_tab == tab;
                    let btn = if act {
                        mn_primary_button(lbl, 10.5)
                    } else {
                        mn_secondary_button(lbl, 10.5)
                    };
                    if ui.add(btn).clicked() {
                        wf.right_tab = tab;
                    }
                }
            });
        });

    ui.painter().hline(
        ui.available_rect_before_wrap().x_range(),
        ui.cursor().top(),
        Stroke::new(1.0, COLOR_LINE),
    );

    let Some(detail) = wf.active_order_detail().cloned() else {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Chưa chọn đơn hàng.").size(11.5).color(COLOR_MUTED));
        });
        return;
    };

    egui::ScrollArea::vertical()
        .id_salt("order_wf_right_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    let scroll_w = (ui.available_width() - 4.0).max(100.0);
                    ui.set_max_width(scroll_w);
                    match wf.right_tab {
                        RightPaneTab::Customer => {
                            ui.label(bold_text("Thông tin khách hàng / công trình", 12.0).color(COLOR_INK));
                            ui.add_space(6.0);

                            for (lbl, field) in [
                                ("Khách hàng / Đại lý", &mut wf.edit_meta.customer_name),
                                ("Số điện thoại", &mut wf.edit_meta.customer_phone),
                                ("Địa chỉ công trình", &mut wf.edit_meta.project_address),
                                ("Ngày hẹn giao", &mut wf.edit_meta.delivery_date),
                            ] {
                                ui.label(RichText::new(lbl).size(10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(field)
                                        .desired_width((scroll_w - 12.0).max(60.0)),
                                );
                                ui.add_space(4.0);
                            }

                            ui.label(RichText::new("Ghi chú đơn hàng").size(10.5).color(COLOR_MUTED));
                            ui.add(
                                egui::TextEdit::multiline(&mut wf.edit_meta.notes)
                                    .desired_rows(3)
                                    .desired_width((scroll_w - 12.0).max(60.0)),
                            );
                            ui.add_space(6.0);

                            if ui
                                .add_sized(
                                    [inner_w - 4.0, 28.0],
                                    mn_primary_button("Lưu thông tin đơn hàng", 11.5),
                                )
                                .clicked()
                            {
                                match wf
                                    .store
                                    .update_local_order_meta(&detail.work_item.id, &wf.edit_meta)
                                {
                                    Ok(()) => {
                                        let _ = wf.store.save_default();
                                        studio.notify("Đã lưu thông tin khách hàng vào đơn.", false);
                                    }
                                    Err(e) => studio.notify(e, true),
                                }
                            }

                            ui.add_space(12.0);
                            ui.separator();
                            ui.add_space(8.0);
                            ui.label(bold_text("Quét / Nhập mã QR Check-in", 12.0).color(COLOR_INK));
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut wf.qr_scan_input)
                                    .hint_text("Dán mã QR bước hoặc URL ?qr=...")
                                    .desired_width(inner_w - 4.0),
                            );
                            ui.add_space(5.0);
                            if ui
                                .add_sized(
                                    [inner_w - 4.0, 26.0],
                                    mn_secondary_button("Xác nhận QR Check-in (Auto)", 11.0),
                                )
                                .clicked()
                            {
                                let code = wf.qr_scan_input.trim().to_string();
                                if code.is_empty() {
                                    studio.notify("Vui lòng nhập hoặc quét mã QR.", true);
                                } else if wf.config.sync_enabled != 0 && wf.is_online_auth_ready()
                                {
                                    wf.client.send(SyncCommand::QrCheckin(QrCheckinRequest {
                                        qr_code: code,
                                        mode: Some(QrCheckinMode::Auto),
                                        defect_code: None,
                                        note: None,
                                        app_id: Some(wf.config.app_id.clone()),
                                        device_id: Some(wf.config.device_id.clone()),
                                    }));
                                } else {
                                    studio.notify(
                                        "QR Check-in qua máy chủ yêu cầu bật đồng bộ MN_SQL (sync_enabled = 1).",
                                        true,
                                    );
                                }
                            }
                        }
                        RightPaneTab::QcHistory => {
                            ui.label(
                                bold_text(
                                    format!("Lịch sử QC ({})", detail.qc_records.len()),
                                    12.0,
                                )
                                .color(COLOR_INK),
                            );
                            ui.add_space(6.0);
                            if detail.qc_records.is_empty() {
                                ui.label(
                                    RichText::new("Chưa có phiếu kiểm định QC nào.")
                                        .size(11.5)
                                        .color(COLOR_MUTED),
                                );
                            }
                            for rec in &detail.qc_records {
                                egui::Frame::new()
                                    .fill(COLOR_PANEL_SUB)
                                    .stroke(Stroke::new(1.0, COLOR_LINE))
                                    .corner_radius(5)
                                    .inner_margin(Margin::same(7))
                                    .show(ui, |ui| {
                                        ui.set_min_width(inner_w - 16.0);
                                        ui.label(
                                            bold_text(
                                                format!(
                                                    "Bước {} (Lần {}) — {:?}",
                                                    rec.step_no, rec.attempt_no, rec.result
                                                ),
                                                11.0,
                                            )
                                            .color(COLOR_INK),
                                        );
                                        if !rec.note.trim().is_empty() {
                                            ui.label(
                                                RichText::new(&rec.note)
                                                    .size(11.0)
                                                    .color(COLOR_INK),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(format!(
                                                "{} • {}",
                                                rec.inspector_email, rec.created_at
                                            ))
                                            .size(10.0)
                                            .color(COLOR_MUTED),
                                        );
                                    });
                                ui.add_space(4.0);
                            }
                        }
                        RightPaneTab::AuditLog => {
                            ui.label(
                                bold_text(
                                    format!("Nhật ký thao tác ({})", detail.audit_logs.len()),
                                    12.0,
                                )
                                .color(COLOR_INK),
                            );
                            ui.add_space(6.0);
                            if detail.audit_logs.is_empty() {
                                ui.label(
                                    RichText::new("Chưa có nhật ký.")
                                        .size(11.5)
                                        .color(COLOR_MUTED),
                                );
                            }
                            for log in &detail.audit_logs {
                                egui::Frame::new()
                                    .fill(COLOR_PANEL_SUB)
                                    .stroke(Stroke::new(1.0, COLOR_LINE))
                                    .corner_radius(5)
                                    .inner_margin(Margin::same(7))
                                    .show(ui, |ui| {
                                        ui.set_min_width(inner_w - 16.0);
                                        ui.label(
                                            bold_text(&log.action, 11.0).color(COLOR_PRIMARY),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{} ({})",
                                                log.actor_email, log.actor_role_snapshot
                                            ))
                                            .size(10.5)
                                            .color(COLOR_INK),
                                        );
                                        if let Some(n) = &log.note
                                            && !n.trim().is_empty()
                                        {
                                            ui.label(
                                                RichText::new(n).size(10.5).color(COLOR_MUTED),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(&log.created_at)
                                                .size(9.5)
                                                .color(COLOR_MUTED),
                                        );
                                    });
                                ui.add_space(4.0);
                            }
                        }
                    }
                });
        });
}

fn draw_custom_workflow_modal(
    ctx: &egui::Context,
    studio: &mut StudioState,
    wf: &mut OrderWorkflowState,
    ui_layout: &mut UiLayoutManager,
) {
    if !wf.wf_modal_open {
        return;
    }
    let mut open = wf.wf_modal_open;
    let mut win = egui::Window::new("Tùy biến quy trình sản xuất (1..20 bước)")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .min_size([WORKFLOW_MODAL_MIN_W, WORKFLOW_MODAL_MIN_H])
        .max_size([WORKFLOW_MODAL_MAX_W, WORKFLOW_MODAL_MAX_H]);
    if let Some(saved) = ui_layout.data.workflow_modal_size {
        win = win.default_size(saved);
    } else {
        win = win.default_width(540.0);
    }
    if let Some(win_resp) = win.show(ctx, |ui| {
            ui.label(bold_text("Tên quy trình:", 11.5).color(COLOR_INK));
            ui.add(egui::TextEdit::singleline(&mut wf.wf_name).desired_width(480.0));
            ui.add_space(4.0);
            ui.label(RichText::new("Mô tả:").size(11.0).color(COLOR_MUTED));
            ui.add(egui::TextEdit::singleline(&mut wf.wf_desc).desired_width(480.0));
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .max_height(260.0)
                .show(ui, |ui| {
                    let mut remove_idx: Option<usize> = None;
                    let len = wf.wf_steps.len();
                    for (idx, st) in wf.wf_steps.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(bold_text(format!("{}.", idx + 1), 11.0).color(COLOR_MUTED));
                            ui.add(egui::TextEdit::singleline(&mut st.code).desired_width(52.0));
                            ui.add(egui::TextEdit::singleline(&mut st.title).desired_width(270.0));
                            ui.checkbox(&mut st.requires_qc, "Bắt buộc QC");
                            if len > 1 && ui.small_button("X").clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                    }
                    if let Some(ri) = remove_idx {
                        wf.wf_steps.remove(ri);
                    }
                });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if wf.wf_steps.len() < 20
                    && ui.add(mn_secondary_button("+ Thêm bước", 11.0)).clicked()
                {
                    let n = wf.wf_steps.len() + 1;
                    wf.wf_steps.push(WorkflowStepInput {
                        code: format!("B{n}"),
                        title: format!("Công đoạn {n}"),
                        requires_qc: true,
                    });
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(mn_primary_button("Lưu quy trình", 11.5)).clicked() {
                        let req = SaveWorkflowTemplateRequest {
                            id: wf.wf_edit_id.clone(),
                            name: wf.wf_name.trim().to_string(),
                            description: Some(wf.wf_desc.trim().to_string()),
                            steps: wf.wf_steps.clone(),
                        };
                        if wf.config.sync_enabled != 0 && wf.is_online_auth_ready() {
                            wf.client.send(SyncCommand::SaveWorkflow(req));
                        } else {
                            let new_id = format!("wf_local_{}", wf.store.workflows.len() + 1);
                            let view = mn_sql_protocol::workflow::WorkflowTemplateView {
                                id: new_id.clone(),
                                name: req.name,
                                description: req.description,
                                step_count: req.steps.len() as u8,
                                is_default: false,
                                steps: req
                                    .steps
                                    .iter()
                                    .enumerate()
                                    .map(|(i, s)| mn_sql_protocol::workflow::WorkflowTemplateStepView {
                                        step_no: (i + 1) as u8,
                                        code: s.code.clone(),
                                        title: s.title.clone(),
                                        requires_qc: s.requires_qc,
                                    })
                                    .collect(),
                            };
                            wf.store.workflows.push(view);
                            wf.new_workflow_id = new_id;
                            let _ = wf.store.save_default();
                            studio.notify("Đã lưu quy trình tùy biến cục bộ.", false);
                        }
                        wf.wf_modal_open = false;
                    }
                });
            });
        })
    {
        let r = win_resp.response.rect;
        ui_layout.set_workflow_modal_size([r.width(), r.height()]);
    }
    wf.wf_modal_open = open;
}

/// Embedded inside Tab 4 (`Cài Đặt` -> `Đồng bộ Quy trình`) for pluggable MN_SQL control.
pub fn draw_workflow_sync_settings(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    wf: &mut OrderWorkflowState,
) {
    ui.label(
        brand_text("CẤU HÌNH MODULE ĐỒNG BỘ MN_SQL (CHIN HUEI COMPOSITE)", 13.0)
            .color(COLOR_BRAND_RED),
    );
    ui.label(
        RichText::new("Đặt Bật đồng bộ = 0 để tắt hoàn toàn kết nối mạng và vận hành 100% Offline (quy tắc Value = 0).")
            .size(11.5)
            .color(COLOR_MUTED),
    );
    ui.add_space(10.0);

    egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .stroke(Stroke::new(1.0, COLOR_LINE))
        .corner_radius(6)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let mut enabled = wf.config.sync_enabled != 0;
                if ui
                    .checkbox(&mut enabled, "Bật đồng bộ MN_SQL (0 = Tắt hoàn toàn / 1 = Bật)")
                    .changed()
                {
                    wf.config.sync_enabled = if enabled { 1 } else { 0 };
                }
                ui.add_space(12.0);
                let (badge_txt, badge_fg) = wf.sync_status_badge();
                ui.label(bold_text(badge_txt, 11.5).color(badge_fg));
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(bold_text("Chế độ kết nối:", 11.5).color(COLOR_INK));
                ui.radio_value(
                    &mut wf.config.connection_mode,
                    ConnectionMode::DirectCloud,
                    ConnectionMode::DirectCloud.label(),
                );
                ui.radio_value(
                    &mut wf.config.connection_mode,
                    ConnectionMode::LocalBridge,
                    ConnectionMode::LocalBridge.label(),
                );
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(bold_text("Địa chỉ Server (ChinHuei):", 11.5).color(COLOR_INK));
                ui.add(
                    egui::TextEdit::singleline(&mut wf.config.server_url)
                        .desired_width(420.0),
                );
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(bold_text("Local Bridge URL:", 11.5).color(COLOR_INK));
                ui.add(
                    egui::TextEdit::singleline(&mut wf.config.local_bridge_url)
                        .desired_width(260.0),
                );
                ui.add_space(10.0);
                ui.label(bold_text("Chu kỳ Pull Delta (giây, 0 = Thủ công):", 11.5).color(COLOR_INK));
                let mut poll_sec = wf.config.poll_interval_sec as i32;
                if ui
                    .add(egui::DragValue::new(&mut poll_sec).range(0..=3600))
                    .changed()
                {
                    wf.config.poll_interval_sec = poll_sec.max(0) as u32;
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(bold_text("App ID:", 11.5).color(COLOR_INK));
                ui.add(egui::TextEdit::singleline(&mut wf.config.app_id).desired_width(180.0));
                ui.label(bold_text("Workflow mặc định:", 11.5).color(COLOR_INK));
                ui.add(
                    egui::TextEdit::singleline(&mut wf.config.default_workflow_id)
                        .desired_width(200.0),
                );
            });

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(mn_primary_button("Lưu cấu hình Module", 11.5))
                    .clicked()
                {
                    wf.apply_and_save_config(studio);
                }
                if ui
                    .add(mn_secondary_button("Kiểm tra kết nối (/health)", 11.5))
                    .clicked()
                {
                    wf.client.send(SyncCommand::ReloadConfig(wf.config.clone()));
                    wf.client.send(SyncCommand::HealthCheck);
                }
            });
        });

    ui.add_space(10.0);

    egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .stroke(Stroke::new(1.0, COLOR_LINE))
        .corner_radius(6)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.label(bold_text("Phiên đăng nhập & Kiểm thử Local", 12.0).color(COLOR_INK));
            ui.add_space(4.0);
            if !wf.session.user_email.trim().is_empty() {
                ui.label(
                    RichText::new(format!(
                        "Đang đăng nhập: {} (Vai trò: {})",
                        wf.session.user_email, wf.session.user_role
                    ))
                    .size(11.5)
                    .color(COLOR_GOOD),
                );
            } else {
                ui.label(
                    RichText::new("Chưa có phiên đăng nhập trực tuyến.")
                        .size(11.5)
                        .color(COLOR_MUTED),
                );
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Tài khoản Test:").size(11.0).color(COLOR_MUTED));
                ui.add(
                    egui::TextEdit::singleline(&mut wf.login_username)
                        .hint_text("admin")
                        .desired_width(130.0),
                );
                ui.label(RichText::new("Mật khẩu:").size(11.0).color(COLOR_MUTED));
                ui.add(
                    egui::TextEdit::singleline(&mut wf.login_password)
                        .password(true)
                        .hint_text("admin")
                        .desired_width(130.0),
                );
                if ui.add(mn_primary_button("Đăng nhập Admin", 11.0)).clicked() {
                    let username = wf.login_username.trim().to_string();
                    let password = wf.login_password.clone();
                    if username.is_empty() || password.is_empty() {
                        studio.notify("Nhập tài khoản và mật khẩu.", true);
                    } else if wf.config.sync_enabled != 0 {
                        wf.client.send(SyncCommand::ReloadConfig(wf.config.clone()));
                        wf.client
                            .send(SyncCommand::PasswordLogin { username, password });
                    } else if username == "admin" && password == "admin" {
                        wf.session = MnSqlSessionTokens {
                            access_token: String::new(),
                            refresh_token: String::new(),
                            user_email: "admin@chinhuei.vn".into(),
                            user_name: "ChinHuei Admin (Test)".into(),
                            user_role: "Admin".into(),
                        };
                        let _ = save_session(&wf.session);
                        wf.status_is_err = false;
                        wf.status_message =
                            "Đã đăng nhập tài khoản Test Offline: admin@chinhuei.vn (Admin).".into();
                        studio.notify("Đăng nhập Admin test (Offline) thành công.", false);
                    } else {
                        wf.status_is_err = true;
                        wf.status_message = "Sai tài khoản hoặc mật khẩu test (admin / admin).".into();
                        studio.notify("Sai tài khoản hoặc mật khẩu.", true);
                    }
                }
                if ui.add(mn_danger_button("Đăng xuất", 11.0)).clicked() {
                    if wf.config.sync_enabled != 0 {
                        wf.client.send(SyncCommand::Logout);
                    } else {
                        wf.session = MnSqlSessionTokens::default();
                        let _ = clear_session();
                        wf.status_is_err = false;
                        wf.status_message = "Đã đăng xuất phiên test.".into();
                        studio.notify("Đã đăng xuất.", false);
                    }
                }
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Hoặc Email Dev:").size(11.0).color(COLOR_MUTED));
                ui.add(
                    egui::TextEdit::singleline(&mut wf.config.dev_login_email)
                        .hint_text("admin@chinhuei.vn")
                        .desired_width(220.0),
                );
                if ui.add(mn_secondary_button("Đăng nhập Dev", 11.0)).clicked() {
                    let email = wf.config.dev_login_email.trim().to_string();
                    if email.is_empty() {
                        studio.notify("Nhập email để đăng nhập Dev.", true);
                    } else {
                        wf.client.send(SyncCommand::ReloadConfig(wf.config.clone()));
                        wf.client.send(SyncCommand::DevLogin {
                            email,
                            full_name: Some("ChinHuei Studio".into()),
                        });
                    }
                }
            });

            if !wf.status_message.trim().is_empty() {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(&wf.status_message)
                        .size(11.0)
                        .color(if wf.status_is_err {
                            COLOR_DANGER
                        } else {
                            COLOR_MUTED
                        }),
                );
            }
        });
}
