//! Tab 1 (Mặc định): Đồng bộ & Quản lý Đơn Đặt Hàng 2 chiều với Web & Server (`/` & `/orders`).

#![forbid(unsafe_code)]

#[path = "order_xlsx.rs"]
mod order_xlsx;

use crate::cloud_sync::CloudSyncState;
use crate::fonts::{
    COLOR_BG, COLOR_BRAND_RED, COLOR_BRAND_RED_SOFT, COLOR_BRAND_ROSE_SOFT, COLOR_DANGER,
    COLOR_GOOD, COLOR_INK, COLOR_LINE, COLOR_MUTED, COLOR_PANEL, COLOR_PANEL_SUB, COLOR_PRIMARY,
    COLOR_PRIMARY_SOFT, bold_font, bold_text, brand_text, mn_brand_red_button, mn_danger_button,
    mn_primary_button, mn_secondary_button,
};
use crate::nesting_gcode_tab::NestingGcodeState;
use crate::state::{AppTab, StudioState};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};
use mn_door_model::{DoorTemplate, round1};
use serde::{Deserialize, Deserializer, Serialize};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const FACTORY_DOOR_PRODUCTS: &[&str] = &[
    "Cửa phẳng",
    "Cửa nẹp kim loại 1 sọc",
    "Cửa nẹp kim loại 2 sọc",
    "Cửa nẹp kim loại 3 sọc (3 sọc dọc)",
    "Cửa nẹp kim loại 3 sọc (1 dọc 2 ngang)",
    "Cửa phẳng ô kính dài (150×1650)",
    "Cửa phẳng ô kính nhỏ (150×400)",
    "Cửa phẳng có lá sách 30×30",
    "Cửa phẳng nẹp chỉ nổi 1 ô",
    "Cửa phẳng nẹp chỉ nổi 2 ô",
    "Cửa phẳng nẹp chỉ nổi 3 ô",
    "Cửa phẳng hút huỳnh (Huỳnh vòm 2 ô)",
    "Cửa phẳng hút huỳnh (Huỳnh vòm 1 ô)",
    "Cửa phẳng hút huỳnh (Huỳnh vuông 2 ô)",
    "Cửa phẳng hút huỳnh (Huỳnh cổ điển 6 ô)",
    "Cửa vòm cung",
    "Cửa vòm cung có kính",
];

pub const FACTORY_COLOR_SWATCHES: &[(&str, [u8; 3])] = &[
    ("CH05 - W06", [152, 118, 90]),
    ("CH06 - W18", [86, 56, 35]),
    ("CH07 - W20", [74, 52, 42]),
    ("CH08 - W23", [181, 150, 107]),
    ("CH09 - W24", [182, 147, 105]),
    ("CH10 - W36", [100, 73, 56]),
    ("CH11 - W39", [168, 134, 93]),
    ("CH12 - W40", [132, 94, 64]),
    ("CH13 - W43", [154, 126, 93]),
    ("CH14 - W45", [154, 113, 74]),
    ("CH15 - W71", [147, 126, 97]),
    ("CH-W01", [90, 58, 36]),
    ("CH-W02", [201, 165, 116]),
    ("CH-S01", [245, 243, 238]),
];

pub const FACTORY_OPEN_DIRS: &[&str] = &[
    "LỀ BÊN TAY PHẢI",
    "LỀ BÊN TAY TRÁI",
    "PHẢI VÀO",
    "PHẢI RA",
    "TRÁI VÀO",
    "TRÁI RA",
];

pub const FACTORY_LOCK_TYPES: &[&str] = &[
    "Khóa tay gạt",
    "Khóa tròn",
    "Khóa điện tử",
    "Không khoan khóa",
];

fn de_f64_with<'de, D: Deserializer<'de>>(deserializer: D, def: f64) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(deserializer)?.unwrap_or(def))
}
fn de_f64_0<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 0.0) }
fn de_f64_1<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 1.0) }
fn de_f64_4<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 4.0) }
fn de_f64_7<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 7.0) }
fn de_f64_10<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 10.0) }
fn de_f64_27<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 27.0) }

fn de_string_or_empty<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudOrderItem {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub stt: usize,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub door_code: String,
    #[serde(default = "default_qty", deserialize_with = "de_f64_1")]
    pub qty: f64,
    #[serde(default = "default_unit", deserialize_with = "de_string_or_empty")]
    pub unit: String,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub line_total: f64,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub note: String,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub opening_w: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub opening_h: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub wall_thick: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub leaf_w: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub leaf_h: f64,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub color_code: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub open_dir: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub lock_type: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub board_size: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub frame_type: String,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub frame_long: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub frame_short: f64,
    #[serde(default)]
    pub frame_long_override: Option<f64>,
    #[serde(default)]
    pub frame_short_override: Option<f64>,
}

fn default_qty() -> f64 {
    1.0
}

fn default_unit() -> String {
    "Bộ".into()
}

impl Default for CloudOrderItem {
    fn default() -> Self {
        Self {
            id: 0,
            stt: 1,
            door_code: String::new(),
            qty: 1.0,
            unit: default_unit(),
            line_total: 0.0,
            note: String::new(),
            opening_w: 0.0,
            opening_h: 0.0,
            wall_thick: 0.0,
            leaf_w: 0.0,
            leaf_h: 0.0,
            color_code: String::new(),
            open_dir: String::new(),
            lock_type: String::new(),
            board_size: String::new(),
            frame_type: String::new(),
            frame_long: 0.0,
            frame_short: 0.0,
            frame_long_override: None,
            frame_short_override: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudOrder {
    #[serde(default)]
    pub id: i64,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub order_code: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub project_name: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub customer_name: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub customer_phone: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub customer_address: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub note: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub order_date: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub delivery_date: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub wall_thickness_note: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub frame_type_note: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub drawing_note: String,
    #[serde(default = "default_prepared_by", deserialize_with = "de_string_or_empty")]
    pub prepared_by: String,
    #[serde(default = "default_production_by", deserialize_with = "de_string_or_empty")]
    pub production_by: String,
    #[serde(default = "default_approved_by", deserialize_with = "de_string_or_empty")]
    pub approved_by: String,
    #[serde(default = "default_frame_thick", deserialize_with = "de_f64_27")]
    pub frame_thick: f64,
    #[serde(default = "default_tech_gap", deserialize_with = "de_f64_7")]
    pub tech_gap: f64,
    #[serde(default = "default_floor_gap", deserialize_with = "de_f64_10")]
    pub floor_gap: f64,
    #[serde(default = "default_hinge_gap", deserialize_with = "de_f64_4")]
    pub hinge_gap: f64,
    #[serde(default = "default_lock_gap", deserialize_with = "de_f64_4")]
    pub lock_gap: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub total_amount: f64,
    #[serde(default = "default_status", deserialize_with = "de_string_or_empty")]
    pub status: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub created_by_account: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub created_at: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub updated_at: String,
    #[serde(default)]
    pub items: Vec<CloudOrderItem>,
}

fn default_status() -> String {
    "new".into()
}
fn default_prepared_by() -> String {
    "Người lập biểu".into()
}
fn default_production_by() -> String {
    "Bộ phận sản xuất".into()
}
fn default_approved_by() -> String {
    "Tổng Giám đốc - LU KUO CHANG".into()
}
fn default_frame_thick() -> f64 {
    27.0
}
fn default_tech_gap() -> f64 {
    7.0
}
fn default_floor_gap() -> f64 {
    10.0
}
fn default_hinge_gap() -> f64 {
    4.0
}
fn default_lock_gap() -> f64 {
    4.0
}

impl Default for CloudOrder {
    fn default() -> Self {
        Self {
            id: 0,
            order_code: String::new(),
            project_name: String::new(),
            customer_name: String::new(),
            customer_phone: String::new(),
            customer_address: String::new(),
            note: String::new(),
            order_date: String::new(),
            delivery_date: String::new(),
            wall_thickness_note: String::new(),
            frame_type_note: String::new(),
            drawing_note: String::new(),
            prepared_by: default_prepared_by(),
            production_by: default_production_by(),
            approved_by: default_approved_by(),
            frame_thick: default_frame_thick(),
            tech_gap: default_tech_gap(),
            floor_gap: default_floor_gap(),
            hinge_gap: default_hinge_gap(),
            lock_gap: default_lock_gap(),
            total_amount: 0.0,
            status: default_status(),
            created_by_account: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
            items: Vec::new(),
        }
    }
}

pub fn frame_depth_from_wall(wall_thick: f64) -> Option<f64> {
    if wall_thick <= 0.0 {
        None
    } else if wall_thick <= 130.0 {
        Some(100.0)
    } else if wall_thick <= 172.0 {
        Some(120.0)
    } else if wall_thick <= 260.0 {
        Some(202.0)
    } else {
        Some(round1(wall_thick))
    }
}

pub fn compute_item_specs(order: &CloudOrder, item: &mut CloudOrderItem) {
    let d7 = order.frame_thick.max(0.0);
    let d8 = order.tech_gap.max(0.0);
    let d9 = order.floor_gap.max(0.0);
    let d10 = order.hinge_gap.max(0.0);
    let d11 = order.lock_gap.max(0.0);
    let deduct_w = 2.0 * (d7 + d8) + d10 + d11;
    let deduct_h = d7 + d8 + d9;

    let open_w = item.opening_w.max(0.0);
    let open_h = item.opening_h.max(0.0);
    let wall_t = item.wall_thick.max(0.0);

    item.leaf_w = if open_w > 0.0 {
        round1(open_w - deduct_w).max(0.0)
    } else {
        0.0
    };
    item.leaf_h = if open_h > 0.0 {
        round1(open_h - deduct_h).max(0.0)
    } else {
        0.0
    };

    item.board_size = if open_w <= 0.0 || item.leaf_w <= 0.0 {
        String::new()
    } else if item.leaf_w <= 720.0 {
        "Khổ 725".into()
    } else if item.leaf_w <= 835.0 {
        "Khổ 840".into()
    } else if item.leaf_w <= 950.0 {
        "Khổ 960".into()
    } else {
        "Ngoại cỡ".into()
    };

    item.frame_type = if wall_t <= 0.0 {
        String::new()
    } else if wall_t <= 130.0 {
        "Khung 100".into()
    } else if wall_t <= 172.0 {
        "Khung 120".into()
    } else if wall_t <= 260.0 {
        "Khung 202".into()
    } else {
        "Đặt riêng".into()
    };

    item.frame_long = match item.frame_long_override {
        Some(ov) => round1(ov.max(0.0)),
        None if open_h > 0.0 => round1(open_h - d8 + 30.0),
        None => 0.0,
    };
    item.frame_short = match item.frame_short_override {
        Some(ov) => round1(ov.max(0.0)),
        None if open_w > 0.0 => round1(open_w - 2.0 * d8),
        None => 0.0,
    };
}

impl CloudOrder {
    pub fn recompute_totals(&mut self) {
        let tech_snapshot = Self {
            frame_thick: self.frame_thick,
            tech_gap: self.tech_gap,
            floor_gap: self.floor_gap,
            hinge_gap: self.hinge_gap,
            lock_gap: self.lock_gap,
            ..Default::default()
        };
        for (idx, it) in self.items.iter_mut().enumerate() {
            it.stt = idx + 1;
            compute_item_specs(&tech_snapshot, it);
        }
        self.total_amount = self.items.iter().map(|i| i.line_total.max(0.0)).sum();
    }

    pub fn new_draft() -> Self {
        Self {
            items: vec![CloudOrderItem::default()],
            ..Default::default()
        }
    }
}

enum OrderEvent {
    Listed(Result<Vec<CloudOrder>, String>),
    Saved(Result<Box<CloudOrder>, String>),
    StatusUpdated(Result<(i64, String), String>),
    Deleted(Result<i64, String>),
}

#[derive(Deserialize)]
struct OrdersListResp {
    ok: Option<bool>,
    error: Option<String>,
    orders: Option<Vec<CloudOrder>>,
}

#[derive(Deserialize)]
struct OrderSingleResp {
    ok: Option<bool>,
    error: Option<String>,
    order: Option<CloudOrder>,
}

#[derive(Deserialize)]
struct SimpleOkResp {
    ok: Option<bool>,
    error: Option<String>,
}

const DEFAULT_LEFT_PANE_W: f32 = 235.0;
const MIN_LEFT_PANE_W: f32 = 180.0;
const MAX_LEFT_PANE_W: f32 = 420.0;
const COLLAPSED_LEFT_PANE_W: f32 = 36.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct OrdersPaneLayout {
    left_pane_width: f32,
    left_pane_collapsed: bool,
}

impl Default for OrdersPaneLayout {
    fn default() -> Self {
        Self {
            left_pane_width: DEFAULT_LEFT_PANE_W,
            left_pane_collapsed: false,
        }
    }
}

impl OrdersPaneLayout {
    fn clamped(self) -> Self {
        let w = if self.left_pane_width.is_finite() {
            self.left_pane_width.clamp(MIN_LEFT_PANE_W, MAX_LEFT_PANE_W)
        } else {
            DEFAULT_LEFT_PANE_W
        };
        Self {
            left_pane_width: w,
            left_pane_collapsed: self.left_pane_collapsed,
        }
    }
}

fn orders_pane_layout_path() -> std::path::PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return std::path::PathBuf::from(local)
            .join("ChinHuei_Door_Studio")
            .join("orders_panel_layout.json");
    }
    std::path::PathBuf::from(r"C:\Users\Public\ChinHuei_Door_Studio\orders_panel_layout.json")
}

fn load_orders_pane_layout() -> OrdersPaneLayout {
    let p = orders_pane_layout_path();
    std::fs::read_to_string(p)
        .ok()
        .and_then(|raw| serde_json::from_str::<OrdersPaneLayout>(&raw).ok())
        .map(OrdersPaneLayout::clamped)
        .unwrap_or_default()
}

fn save_orders_pane_layout(layout: &OrdersPaneLayout) {
    let p = orders_pane_layout_path();
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&layout.clone().clamped()) {
        let _ = std::fs::write(p, json);
    }
}

pub struct CloudOrderState {
    pub orders: Vec<CloudOrder>,
    pub selected_id: Option<i64>,
    pub draft: CloudOrder,
    pub search_query: String,
    pub status_filter: String,
    pub editing_row_idx: Option<usize>,
    pub item_editor: CloudOrderItem,
    pub editor_ov_long: String,
    pub editor_ov_short: String,
    pub show_advanced_fixed: bool,
    pub is_editing: bool,
    pub left_pane_width: f32,
    pub left_pane_collapsed: bool,
    last_saved_pane_width: f32,
    last_saved_pane_collapsed: bool,
    pub busy: bool,
    pub status_note: String,
    pub status_is_err: bool,
    initial_fetched: bool,
    tx: Sender<OrderEvent>,
    rx: Receiver<OrderEvent>,
}

impl CloudOrderState {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let layout = load_orders_pane_layout();
        Self {
            orders: Vec::new(),
            selected_id: None,
            draft: CloudOrder::new_draft(),
            search_query: String::new(),
            status_filter: "ALL".into(),
            editing_row_idx: None,
            item_editor: CloudOrderItem::default(),
            editor_ov_long: String::new(),
            editor_ov_short: String::new(),
            show_advanced_fixed: false,
            is_editing: false,
            left_pane_width: layout.left_pane_width,
            left_pane_collapsed: layout.left_pane_collapsed,
            last_saved_pane_width: layout.left_pane_width,
            last_saved_pane_collapsed: layout.left_pane_collapsed,
            busy: false,
            status_note: "Sẵn sàng đồng bộ đơn hàng từ Server.".into(),
            status_is_err: false,
            initial_fetched: false,
            tx,
            rx,
        }
    }

    pub fn reset_row_editor(&mut self) {
        self.editing_row_idx = None;
        self.item_editor = CloudOrderItem::default();
        self.editor_ov_long.clear();
        self.editor_ov_short.clear();
    }

    pub fn select_row_for_edit(&mut self, idx: usize) {
        if let Some(it) = self.draft.items.get(idx).cloned() {
            self.editor_ov_long = it
                .frame_long_override
                .map(|v| {
                    if v == 0.0 {
                        "0".into()
                    } else {
                        fmt_comma(v)
                    }
                })
                .unwrap_or_default();
            self.editor_ov_short = it
                .frame_short_override
                .map(|v| {
                    if v == 0.0 {
                        "0".into()
                    } else {
                        fmt_comma(v)
                    }
                })
                .unwrap_or_default();
            self.item_editor = it;
            self.editing_row_idx = Some(idx);
        }
    }

    pub fn active_order_badge(&self) -> Option<String> {
        let code = self.draft.order_code.trim();
        if code.is_empty() {
            return None;
        }
        let cust = self.draft.customer_name.trim();
        if cust.is_empty() {
            Some(format!("Đơn: {} ({} dòng)", code, self.draft.items.len()))
        } else {
            Some(format!(
                "Đơn: {} · {} ({} dòng)",
                code,
                cust,
                self.draft.items.len()
            ))
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context, cloud: &CloudSyncState, studio: &mut StudioState) {
        if cloud.is_unlocked()
            && !self.initial_fetched
            && !self.busy
            && let Some(c) = &cloud.cached
            && c.is_account_mode()
        {
            self.initial_fetched = true;
            self.start_fetch(ctx, cloud);
        }

        if !cloud.is_unlocked() {
            self.initial_fetched = false;
        }

        while let Ok(ev) = self.rx.try_recv() {
            self.busy = false;
            match ev {
                OrderEvent::Listed(Ok(list)) => {
                    self.orders = list;
                    self.status_is_err = false;
                    self.status_note =
                        format!("Đã đồng bộ {} đơn hàng từ Server.", self.orders.len());

                    if let Some(sel_id) = self.selected_id {
                        if let Some(found) = self.orders.iter().find(|o| o.id == sel_id).cloned() {
                            self.draft = found;
                        } else {
                            self.selected_id = self.orders.first().map(|o| o.id);
                            self.draft = self
                                .orders
                                .first()
                                .cloned()
                                .unwrap_or_else(CloudOrder::new_draft);
                        }
                    } else if let Some(first) = self.orders.first().cloned() {
                        self.selected_id = Some(first.id);
                        self.draft = first;
                    }
                    self.is_editing = false;
                    self.show_advanced_fixed = false;
                    self.reset_row_editor();
                }
                OrderEvent::Listed(Err(e)) => {
                    self.status_is_err = true;
                    self.status_note = e.clone();
                    studio.notify(e, true);
                }
                OrderEvent::Saved(Ok(saved)) => {
                    let saved = *saved;
                    self.selected_id = Some(saved.id);
                    self.draft = saved.clone();
                    self.is_editing = false;
                    self.show_advanced_fixed = false;
                    self.reset_row_editor();
                    if let Some(pos) = self.orders.iter().position(|o| o.id == saved.id) {
                        self.orders[pos] = saved.clone();
                    } else {
                        self.orders.insert(0, saved.clone());
                    }
                    self.status_is_err = false;
                    let msg = format!("Đã tải lên Server đơn hàng {}.", saved.order_code);
                    self.status_note = msg.clone();
                    studio.notify(msg, false);
                }
                OrderEvent::Saved(Err(e)) => {
                    self.status_is_err = true;
                    self.status_note = e.clone();
                    studio.notify(e, true);
                }
                OrderEvent::StatusUpdated(Ok((id, next_status))) => {
                    if let Some(pos) = self.orders.iter().position(|o| o.id == id) {
                        self.orders[pos].status = next_status.clone();
                    }
                    if self.selected_id == Some(id) || self.draft.id == id {
                        self.draft.status = next_status.clone();
                    }
                    let (lbl, _, _) = status_label_color(&next_status);
                    self.status_is_err = false;
                    self.status_note = format!("Đã cập nhật trạng thái đơn #{id} -> {lbl}.");
                    studio.notify(self.status_note.clone(), false);
                }
                OrderEvent::StatusUpdated(Err(e)) => {
                    self.status_is_err = true;
                    self.status_note = e.clone();
                    studio.notify(e, true);
                }
                OrderEvent::Deleted(Ok(del_id)) => {
                    self.orders.retain(|o| o.id != del_id);
                    if self.selected_id == Some(del_id) {
                        self.selected_id = self.orders.first().map(|o| o.id);
                        self.draft = self
                            .orders
                            .first()
                            .cloned()
                            .unwrap_or_else(CloudOrder::new_draft);
                        self.is_editing = false;
                        self.show_advanced_fixed = false;
                        self.reset_row_editor();
                    }
                    self.status_is_err = false;
                    self.status_note = format!("Đã xóa đơn hàng #{del_id}.");
                    studio.notify(self.status_note.clone(), false);
                }
                OrderEvent::Deleted(Err(e)) => {
                    self.status_is_err = true;
                    self.status_note = e.clone();
                    studio.notify(e, true);
                }
            }
            ctx.request_repaint();
        }
    }

    pub fn start_fetch(&mut self, ctx: &egui::Context, cloud: &CloudSyncState) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            self.status_is_err = true;
            self.status_note =
                "Chế độ License Key không dùng đồng bộ Tài khoản Web; hãy đăng nhập bằng ID/Pass."
                    .into();
            return;
        };
        self.busy = true;
        self.status_is_err = false;
        self.status_note = "Đang tải danh sách đơn hàng từ Server...".into();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = fetch_orders_remote(&api_base, &headers);
            let _ = tx.send(OrderEvent::Listed(res));
            ctx.request_repaint();
        });
    }

    pub fn start_save(&mut self, ctx: &egui::Context, cloud: &CloudSyncState, studio: &mut StudioState) {
        if self.draft.project_name.trim().is_empty() && !self.draft.customer_name.trim().is_empty() {
            self.draft.project_name = self.draft.customer_name.trim().to_string();
        }
        self.draft.recompute_totals();
        if self.draft.order_code.trim().is_empty() || self.draft.customer_name.trim().is_empty() {
            studio.notify("Nhập đủ Mã Đơn hàng và Tên Khách hàng.", true);
            return;
        }
        if self.draft.items.is_empty()
            || self
                .draft
                .items
                .iter()
                .any(|i| i.door_code.trim().is_empty() || i.qty <= 0.0)
        {
            studio.notify("Mỗi dòng cửa phải có Tên sản phẩm / Mã cửa và Số lượng > 0.", true);
            return;
        }
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            studio.notify("Cần đăng nhập bằng Tài khoản (ID/Pass) để tải lên Server.", true);
            return;
        };

        self.busy = true;
        self.status_is_err = false;
        self.status_note = "Đang tải đơn hàng lên Server...".into();
        let payload = self.draft.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = save_order_remote(&api_base, &headers, &payload);
            let _ = tx.send(OrderEvent::Saved(res.map(Box::new)));
            ctx.request_repaint();
        });
    }

    pub fn start_status_update(
        &mut self,
        ctx: &egui::Context,
        cloud: &CloudSyncState,
        id: i64,
        status: &str,
    ) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            self.status_is_err = true;
            self.status_note = "Cần đăng nhập Tài khoản (ID/Pass) để cập nhật trạng thái.".into();
            return;
        };
        self.busy = true;
        let next_status = status.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = update_order_status_remote(&api_base, &headers, id, &next_status);
            let _ = tx.send(OrderEvent::StatusUpdated(res));
            ctx.request_repaint();
        });
    }

    pub fn start_delete(&mut self, ctx: &egui::Context, cloud: &CloudSyncState, id: i64) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            return;
        };
        self.busy = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = delete_order_remote(&api_base, &headers, id);
            let _ = tx.send(OrderEvent::Deleted(res));
            ctx.request_repaint();
        });
    }

    pub fn open_web_orders_page(&mut self, cloud: &CloudSyncState) {
        let url = format!("{}/", cloud.api_base.trim_end_matches('/'));
        #[cfg(windows)]
        {
            let mut cmd = Command::new("cmd.exe");
            cmd.args(["/C", "start", "", &url]);
            cmd.creation_flags(CREATE_NO_WINDOW);
            if let Err(e) = cmd.spawn() {
                self.status_is_err = true;
                self.status_note = format!("Không mở được trình duyệt: {e}");
                return;
            }
        }
        self.status_is_err = false;
        self.status_note = "Đã mở trang Web Đặt Hàng.".into();
    }
}

pub fn parse_dimensions_from_note(note: &str) -> Option<(f64, f64)> {
    for (i, ch) in note.char_indices() {
        if ch != '×' && ch != 'x' && ch != 'X' {
            continue;
        }
        let left = note[..i].trim_end();
        let right = note[i + ch.len_utf8()..].trim_start();

        let left_digits: String = left
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let right_digits: String = right
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();

        if left_digits.is_empty() || right_digits.is_empty() {
            continue;
        }
        if let (Ok(w), Ok(h)) = (left_digits.parse::<f64>(), right_digits.parse::<f64>())
            && w.is_finite()
            && h.is_finite()
            && w > 0.0
            && h > 0.0
        {
            return Some((w, h));
        }
    }
    None
}

pub fn parse_material_from_note(note: &str) -> String {
    for seg in note.split(['·', '|']) {
        let trimmed = seg.trim();
        if let Some(rest) = trimmed
            .strip_prefix("Màu ")
            .or_else(|| trimmed.strip_prefix("màu "))
        {
            let val = rest.trim();
            if !val.is_empty() {
                return val.to_string();
            }
        }
    }
    "Composite".into()
}

pub fn find_template_index_for_door_code(
    templates: &[DoorTemplate],
    door_code: &str,
) -> Option<usize> {
    let q = door_code.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    if let Some(idx) = templates
        .iter()
        .position(|t| t.name.trim().to_lowercase() == q || t.id.trim().to_lowercase() == q)
    {
        return Some(idx);
    }
    if let Some(idx) = templates.iter().position(|t| {
        let name = t.name.to_lowercase();
        name.starts_with(&q) || name.contains(&q)
    }) {
        return Some(idx);
    }
    // Check specific style keywords BEFORE generic "phẳng" so "Cửa vòm phẳng" / "Cửa phẳng nẹp..." match properly.
    if q.contains("vom")
        || q.contains("vòm")
        || q.contains("kinh")
        || q.contains("kính")
        || q.contains("lá sách")
        || q.contains("la sach")
    {
        return templates.iter().position(|t| {
            let n = t.name.to_lowercase();
            n.contains("vòm") || n.contains("kính")
        });
    }
    if q.contains("soichi")
        || q.contains("soi_chi")
        || q.contains("soi-chi")
        || q.contains("soi chỉ")
        || q.contains("sọc")
        || q.contains("soc")
        || q.contains("nẹp")
        || q.contains("nep")
        || q.contains("huỳnh")
        || q.contains("huynh")
    {
        return templates.iter().position(|t| {
            let n = t.name.to_lowercase();
            n.contains("soi chỉ") || n.contains("soi chi")
        });
    }
    if q.contains("phang") || q.contains("phẳng") {
        return templates.iter().position(|t| {
            let n = t.name.to_lowercase();
            n.contains("phẳng") || n.contains("phang")
        });
    }
    None
}

fn resolve_item_production_dims(order: &CloudOrder, item: &CloudOrderItem) -> Option<(f64, f64)> {
    let mut comp = item.clone();
    compute_item_specs(order, &mut comp);
    if comp.leaf_w > 0.0 && comp.leaf_h > 0.0 {
        Some((comp.leaf_w, comp.leaf_h))
    } else if item.opening_w <= 0.0 && item.opening_h <= 0.0 {
        parse_dimensions_from_note(&item.note)
    } else {
        None
    }
}

fn resolve_item_nesting_material(order: &CloudOrder, item: &CloudOrderItem) -> String {
    let mut comp = item.clone();
    compute_item_specs(order, &mut comp);
    let color = item.color_code.trim();
    let board = comp.board_size.trim();
    if !color.is_empty() && !board.is_empty() {
        format!("{color} · {board}")
    } else if !color.is_empty() {
        color.to_string()
    } else if !board.is_empty() {
        board.to_string()
    } else {
        parse_material_from_note(&item.note)
    }
}

fn load_order_item_to_production(
    studio: &mut StudioState,
    order: &CloudOrder,
    item: &CloudOrderItem,
) {
    let code = item.door_code.trim();
    if let Some(idx) = find_template_index_for_door_code(&studio.templates, code) {
        studio.select_template(idx);
    } else if !code.is_empty() {
        studio.working.name = code.to_string();
    }
    let mut changed = false;
    if let Some((w, h)) = resolve_item_production_dims(order, item) {
        studio.working.params.width = w;
        studio.working.params.height = h;
        changed = true;
    }
    if let Some(kb) = frame_depth_from_wall(item.wall_thick) {
        studio.working.params.frame_depth = kb;
        changed = true;
    }
    if changed {
        studio.apply_formulas();
        studio.ensure_base_guides();
        studio.fit_requested = true;
    }
    studio.set_active_tab(AppTab::Production);
    let ref_order = if order.order_code.trim().is_empty() {
        "đơn hiện tại"
    } else {
        order.order_code.trim()
    };
    studio.notify(
        format!("Đã nạp mẫu '{}' từ {} sang Tab Sản Xuất.", code, ref_order),
        false,
    );
}

fn push_order_to_nesting(
    studio: &mut StudioState,
    nesting: &mut NestingGcodeState,
    order: &CloudOrder,
) {
    let mut pushed_lines = 0usize;
    let mut pushed_qty = 0usize;
    for item in &order.items {
        let code = item.door_code.trim();
        if code.is_empty() || item.qty <= 0.0 {
            continue;
        }
        let mut tpl = find_template_index_for_door_code(&studio.templates, code)
            .and_then(|idx| studio.templates.get(idx).cloned())
            .unwrap_or_else(|| studio.working.clone());
        tpl.name = code.to_string();
        if let Some((w, h)) = resolve_item_production_dims(order, item) {
            tpl.params.width = w;
            tpl.params.height = h;
        }
        if let Some(kb) = frame_depth_from_wall(item.wall_thick) {
            tpl.params.frame_depth = kb;
        }
        let qty_usize = (item.qty.round().max(1.0)) as usize;
        let material = resolve_item_nesting_material(order, item);
        nesting.add_template_to_queue(studio, &tpl, &material, qty_usize);
        pushed_lines += 1;
        pushed_qty += qty_usize;
    }

    if pushed_lines == 0 {
        studio.notify("Đơn hàng chưa có dòng cửa hợp lệ để đẩy sang Nesting.", true);
        return;
    }

    let badge_code = if order.order_code.trim().is_empty() {
        "Đơn mới"
    } else {
        order.order_code.trim()
    };
    nesting.active_order_summary = Some(format!(
        "Đơn: {} · {} ({} cánh)",
        badge_code,
        order.customer_name.trim(),
        nesting.total_queue_pieces()
    ));
    studio.set_active_tab(AppTab::NestingGcode);
    studio.notify(
        format!(
            "Đã đẩy {} mã cửa ({} cái/bộ) từ {} sang Tab Nesting & Gcode.",
            pushed_lines, pushed_qty, badge_code
        ),
        false,
    );
}

fn auth_headers_from_cloud(cloud: &CloudSyncState) -> Option<(String, Vec<(String, String)>)> {
    let c = cloud.cached.as_ref()?;
    if !c.is_account_mode() || c.account_id.trim().is_empty() || c.proof.trim().is_empty() {
        return None;
    }
    Some((
        c.api_base.trim_end_matches('/').to_string(),
        vec![
            ("Content-Type".into(), "application/json".into()),
            ("X-Account-Id".into(), c.account_id.clone()),
            ("X-Account-Hwid".into(), c.machine_hwid.clone()),
            ("X-Account-Proof".into(), c.proof.clone()),
        ],
    ))
}

fn curl_executable() -> &'static str {
    #[cfg(windows)]
    {
        if Path::new(r"C:\Windows\System32\curl.exe").is_file() {
            r"C:\Windows\System32\curl.exe"
        } else {
            "curl"
        }
    }
    #[cfg(not(windows))]
    {
        "curl"
    }
}

fn http_json_headers(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    json_body: Option<&str>,
) -> Result<(u16, String), String> {
    let mut cmd = Command::new(curl_executable());
    cmd.args([
        "-sS",
        "--connect-timeout",
        "10",
        "--max-time",
        "20",
        "-X",
        method,
        "-w",
        "\n%{http_code}",
    ]);
    for (k, v) in headers {
        cmd.args(["-H", &format!("{k}: {v}")]);
    }
    if json_body.is_some() {
        cmd.args(["-d", "@-"]);
        cmd.stdin(Stdio::piped());
    }
    cmd.arg(url);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không chạy được curl.exe: {e}"))?;

    if let Some(body) = json_body
        && let Some(mut stdin) = child.stdin.take()
    {
        stdin
            .write_all(body.as_bytes())
            .map_err(|e| format!("Lỗi ghi request body: {e}"))?;
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("Lỗi chờ phản hồi mạng: {e}"))?;
    if !out.status.success() {
        let err_msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err_msg.is_empty() {
            "Lỗi kết nối mạng".into()
        } else {
            err_msg
        });
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let trimmed = text.trim_end();
    let Some((body_part, code_part)) = trimmed.rsplit_once('\n') else {
        return Err("Phản hồi HTTP không hợp lệ".into());
    };
    let status = code_part
        .trim()
        .parse::<u16>()
        .map_err(|_| "Mã HTTP không hợp lệ".to_string())?;
    Ok((status, body_part.to_string()))
}

fn fetch_orders_remote(api_base: &str, headers: &[(String, String)]) -> Result<Vec<CloudOrder>, String> {
    let url = format!("{api_base}/api/v1/orders");
    let (status, body) = http_json_headers("GET", &url, headers, None)?;
    let parsed: OrdersListResp =
        serde_json::from_str(&body).map_err(|e| format!("Lỗi JSON đơn hàng: {e}"))?;
    if status >= 400 || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("Tải đơn hàng thất bại (HTTP {status})")));
    }
    Ok(parsed.orders.unwrap_or_default())
}

fn save_order_remote(
    api_base: &str,
    headers: &[(String, String)],
    order: &CloudOrder,
) -> Result<CloudOrder, String> {
    let (method, url) = if order.id > 0 {
        ("PUT", format!("{api_base}/api/v1/orders/{}", order.id))
    } else {
        ("POST", format!("{api_base}/api/v1/orders"))
    };
    let body_str = serde_json::json!({
        "order_code": order.order_code.trim(),
        "project_name": order.project_name.trim(),
        "customer_name": order.customer_name.trim(),
        "customer_phone": order.customer_phone.trim(),
        "customer_address": order.customer_address.trim(),
        "note": order.note.trim(),
        "order_date": order.order_date.trim(),
        "delivery_date": order.delivery_date.trim(),
        "wall_thickness_note": order.wall_thickness_note.trim(),
        "frame_type_note": order.frame_type_note.trim(),
        "drawing_note": order.drawing_note.trim(),
        "prepared_by": order.prepared_by.trim(),
        "production_by": order.production_by.trim(),
        "approved_by": order.approved_by.trim(),
        "frame_thick": order.frame_thick,
        "tech_gap": order.tech_gap,
        "floor_gap": order.floor_gap,
        "hinge_gap": order.hinge_gap,
        "lock_gap": order.lock_gap,
        "status": order.status,
        "items": order.items,
    })
    .to_string();

    let (status, resp) = http_json_headers(method, &url, headers, Some(&body_str))?;
    let parsed: OrderSingleResp =
        serde_json::from_str(&resp).map_err(|e| format!("Lỗi JSON lưu đơn: {e}"))?;
    if status >= 400 || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("Lưu đơn thất bại (HTTP {status})")));
    }
    parsed
        .order
        .ok_or_else(|| "Server không trả về dữ liệu đơn sau khi lưu".into())
}

fn update_order_status_remote(
    api_base: &str,
    headers: &[(String, String)],
    id: i64,
    status: &str,
) -> Result<(i64, String), String> {
    let url = format!("{api_base}/api/v1/orders/{id}/status");
    let body_str = serde_json::json!({ "status": status }).to_string();
    let (http_status, resp) = http_json_headers("PATCH", &url, headers, Some(&body_str))?;
    let parsed: SimpleOkResp =
        serde_json::from_str(&resp).map_err(|e| format!("Lỗi JSON cập nhật trạng thái: {e}"))?;
    if http_status >= 400 || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("Cập nhật trạng thái thất bại (HTTP {http_status})")));
    }
    Ok((id, status.to_string()))
}

fn delete_order_remote(
    api_base: &str,
    headers: &[(String, String)],
    id: i64,
) -> Result<i64, String> {
    let url = format!("{api_base}/api/v1/orders/{id}");
    let (status, resp) = http_json_headers("DELETE", &url, headers, None)?;
    let parsed: SimpleOkResp =
        serde_json::from_str(&resp).map_err(|e| format!("Lỗi JSON xóa đơn: {e}"))?;
    if status >= 400 || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("Xóa đơn thất bại (HTTP {status})")));
    }
    Ok(id)
}

pub fn format_vnd(amount: f64) -> String {
    let rounded = amount.round().max(0.0) as u64;
    let s = rounded.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 4);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    format!("{formatted} đ")
}

fn status_label_color(st: &str) -> (&'static str, Color32, Color32) {
    match st {
        "in_production" => (
            "Đang SX",
            Color32::from_rgb(254, 243, 199),
            Color32::from_rgb(180, 83, 9),
        ),
        "completed" => (
            "Hoàn thành",
            Color32::from_rgb(220, 252, 231),
            COLOR_GOOD,
        ),
        "cancelled" => ("Đã hủy", COLOR_BRAND_RED_SOFT, COLOR_DANGER),
        _ => ("Mới lên đơn", COLOR_PRIMARY_SOFT, COLOR_PRIMARY),
    }
}

const EXCEL_COL_PCTS: [f32; 15] = [
    0.0535, 0.1560, 0.0582, 0.0582, 0.0582, 0.0582, 0.0582, 0.0931, 0.0582, 0.0582, 0.0582,
    0.0582, 0.0582, 0.0582, 0.0582,
];

fn compute_sheet_col_x(sheet_w: f32) -> [f32; 16] {
    let mut xs = [0.0_f32; 16];
    let mut acc = 0.0_f32;
    for (i, pct) in EXCEL_COL_PCTS.iter().enumerate() {
        acc += sheet_w * pct;
        xs[i + 1] = acc.round();
    }
    xs[15] = sheet_w;
    xs
}

fn span_rect(
    x0: f32,
    y: f32,
    h: f32,
    col_x: &[f32; 16],
    c_start: usize,
    c_end_excl: usize,
) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(x0 + col_x[c_start], y),
        egui::pos2(x0 + col_x[c_end_excl], y + h),
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_sheet_cell(
    painter: &egui::Painter,
    rect: egui::Rect,
    bg: Color32,
    border_c: Color32,
    text: &str,
    font: egui::FontId,
    color: Color32,
    h_align: egui::Align,
    wrap: bool,
) {
    painter.rect(
        rect,
        CornerRadius::ZERO,
        bg,
        Stroke::new(1.0, border_c),
        egui::StrokeKind::Inside,
    );
    if text.is_empty() {
        return;
    }
    let wrap_w = if wrap {
        (rect.width() - 8.0).max(12.0)
    } else {
        f32::INFINITY
    };
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, color, wrap_w);
    job.halign = h_align;
    let galley = painter.layout_job(job);
    let dx = match h_align {
        egui::Align::LEFT => (rect.left() + 4.0) - galley.rect.min.x,
        egui::Align::Center => rect.center().x - galley.rect.center().x,
        egui::Align::RIGHT => (rect.right() - 4.0) - galley.rect.max.x,
    };
    let dy = rect.center().y - galley.rect.center().y;
    let clipped = painter.with_clip_rect(rect.shrink2(egui::vec2(2.0, 1.0)));
    clipped.galley(egui::pos2(dx, dy), galley, color);
}

fn format_dir_display(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let up = trimmed.to_uppercase();
    if up == "LỀ BÊN TAY PHẢI" {
        "LỀ BÊN TAY\nPHẢI".into()
    } else if up == "LỀ BÊN TAY TRÁI" {
        "LỀ BÊN TAY\nTRÁI".into()
    } else {
        trimmed.to_string()
    }
}

fn fmt_comma(v: f64) -> String {
    if !v.is_finite() || v == 0.0 {
        return String::new();
    }
    let r = (v * 10.0).round() / 10.0;
    let int_part = r.trunc() as i64;
    let frac = (r - int_part as f64).abs();
    let abs_s = int_part.abs().to_string();
    let mut out = String::with_capacity(abs_s.len() + abs_s.len() / 3 + 4);
    for (i, ch) in abs_s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let mut res: String = out.chars().rev().collect();
    if int_part < 0 {
        res.insert(0, '-');
    }
    if frac > 0.05 {
        res.push('.');
        res.push_str(&((frac * 10.0).round() as u32).to_string());
    }
    res
}

fn parse_comma_num(s: &str) -> Option<f64> {
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect();
    if cleaned.is_empty() {
        Some(0.0)
    } else {
        cleaned.parse::<f64>().ok()
    }
}

fn parse_opt_num(s: &str) -> Option<f64> {
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect();
    if cleaned.is_empty() {
        None
    } else {
        cleaned.parse::<f64>().ok().filter(|v| *v >= 0.0)
    }
}

pub fn draw_orders_tab(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    nesting: &mut NestingGcodeState,
    cloud: &CloudSyncState,
    state: &mut CloudOrderState,
) {
    let ctx = ui.ctx().clone();

    if state.left_pane_collapsed {
        egui::Panel::left("cloud_orders_left_pane_collapsed")
            .frame(
                egui::Frame::new()
                    .fill(COLOR_PANEL_SUB)
                    .stroke(Stroke::new(1.0, COLOR_LINE))
                    .inner_margin(Margin::symmetric(4, 8)),
            )
            .resizable(false)
            .default_size(COLLAPSED_LEFT_PANE_W)
            .min_size(COLLAPSED_LEFT_PANE_W)
            .max_size(COLLAPSED_LEFT_PANE_W)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    if ui
                        .add(mn_secondary_button("▶", 11.0))
                        .on_hover_text("Mở rộng danh sách đơn hàng")
                        .clicked()
                    {
                        state.left_pane_collapsed = false;
                        let layout = OrdersPaneLayout {
                            left_pane_width: state.left_pane_width,
                            left_pane_collapsed: false,
                        }
                        .clamped();
                        save_orders_pane_layout(&layout);
                        state.last_saved_pane_width = layout.left_pane_width;
                        state.last_saved_pane_collapsed = layout.left_pane_collapsed;
                    }
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(COLOR_BRAND_ROSE_SOFT)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(4)
                        .inner_margin(Margin::symmetric(4, 3))
                        .show(ui, |ui| {
                            ui.label(
                                bold_text(format!("{}", state.orders.len()), 10.5)
                                    .color(COLOR_BRAND_RED),
                            );
                        });
                });
            });
    } else {
        let left_resp = egui::Panel::left("cloud_orders_left_pane")
            .frame(
                egui::Frame::new()
                    .fill(COLOR_PANEL)
                    .stroke(Stroke::new(1.0, COLOR_LINE))
                    .inner_margin(Margin::same(0)),
            )
            .resizable(true)
            .default_size(state.left_pane_width.clamp(MIN_LEFT_PANE_W, MAX_LEFT_PANE_W))
            .min_size(MIN_LEFT_PANE_W)
            .max_size(MAX_LEFT_PANE_W)
            .show(ui, |ui| {
                let pane_w = ui.available_width().max(MIN_LEFT_PANE_W - 8.0);
                ui.set_max_width(pane_w);
                let inner_w = (pane_w - 16.0).max(140.0);

                egui::Frame::new()
                    .fill(COLOR_PANEL_SUB)
                    .inner_margin(Margin::symmetric(8, 7))
                    .show(ui, |ui| {
                        ui.set_max_width(inner_w);
                        ui.horizontal(|ui| {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(mn_secondary_button("◀", 10.5))
                                        .on_hover_text("Thu gọn danh sách đơn hàng")
                                        .clicked()
                                    {
                                        state.left_pane_collapsed = true;
                                        let layout = OrdersPaneLayout {
                                            left_pane_width: state.left_pane_width,
                                            left_pane_collapsed: true,
                                        }
                                        .clamped();
                                        save_orders_pane_layout(&layout);
                                        state.last_saved_pane_width = layout.left_pane_width;
                                        state.last_saved_pane_collapsed =
                                            layout.left_pane_collapsed;
                                    }
                                    ui.with_layout(
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    brand_text(
                                                        format!(
                                                            "ĐƠN HÀNG ({})",
                                                            state.orders.len()
                                                        ),
                                                        11.5,
                                                    )
                                                    .color(COLOR_BRAND_RED),
                                                )
                                                .truncate(),
                                            );
                                        },
                                    );
                                },
                            );
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.add(mn_primary_button("+ Đơn mới", 10.0)).clicked() {
                                state.selected_id = None;
                                state.draft = CloudOrder::new_draft();
                                state.is_editing = true;
                                state.show_advanced_fixed = false;
                                state.reset_row_editor();
                            }
                            if ui
                                .add_enabled(!state.busy, mn_secondary_button("↻ Tải", 10.0))
                                .clicked()
                            {
                                state.start_fetch(&ctx, cloud);
                            }
                        });
                    });

                ui.painter().hline(
                    ui.available_rect_before_wrap().x_range(),
                    ui.cursor().top(),
                    Stroke::new(1.0, COLOR_LINE),
                );

                egui::ScrollArea::vertical()
                    .id_salt("cloud_orders_list_scroll")
                    .max_width(pane_w)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_max_width(inner_w);
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.search_query)
                                        .hint_text("Tìm mã đơn, KH, SĐT...")
                                        .desired_width(inner_w),
                                );
                                ui.add_space(5.0);
                                ui.horizontal_wrapped(|ui| {
                                    for (code, lbl) in [
                                        ("ALL", "Tất cả"),
                                        ("new", "Mới"),
                                        ("in_production", "Đang SX"),
                                        ("completed", "Xong"),
                                        ("cancelled", "Hủy"),
                                    ] {
                                        let btn = if state.status_filter == code {
                                            mn_primary_button(lbl, 9.5)
                                        } else {
                                            mn_secondary_button(lbl, 9.5)
                                        };
                                        if ui.add(btn).clicked() {
                                            state.status_filter = code.into();
                                        }
                                    }
                                });
                                ui.add_space(6.0);

                                let q = state.search_query.trim().to_lowercase();
                                let st_f = state.status_filter.clone();
                                let filtered: Vec<CloudOrder> = state
                                    .orders
                                    .iter()
                                    .filter(|o| {
                                        if st_f != "ALL" && o.status != st_f {
                                            return false;
                                        }
                                        if q.is_empty() {
                                            return true;
                                        }
                                        o.order_code.to_lowercase().contains(&q)
                                            || o.project_name.to_lowercase().contains(&q)
                                            || o.customer_name.to_lowercase().contains(&q)
                                            || o.customer_phone.to_lowercase().contains(&q)
                                    })
                                    .cloned()
                                    .collect();

                                if filtered.is_empty() {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(
                                                "Chưa có đơn hàng nào. Hãy lên đơn trên Web hoặc bấm '+ Đơn mới'.",
                                            )
                                            .size(11.0)
                                            .color(COLOR_MUTED),
                                        )
                                        .wrap(),
                                    );
                                }

                                let card_inner_w = (inner_w - 16.0).max(120.0);
                                for ord in filtered {
                                    let is_sel = state.selected_id == Some(ord.id);
                                    let (st_lbl, st_bg, st_fg) = status_label_color(&ord.status);
                                    let src_tag = if ord.created_by_account == "web-guest" {
                                        "Web Khách".to_string()
                                    } else if ord.created_by_account.trim().is_empty() {
                                        "Studio".to_string()
                                    } else {
                                        ord.created_by_account.clone()
                                    };
                                    let resp = egui::Frame::new()
                                        .fill(if is_sel {
                                            COLOR_BRAND_ROSE_SOFT
                                        } else {
                                            COLOR_PANEL
                                        })
                                        .stroke(Stroke::new(
                                            if is_sel { 1.5 } else { 1.0 },
                                            if is_sel { COLOR_BRAND_RED } else { COLOR_LINE },
                                        ))
                                        .corner_radius(6)
                                        .inner_margin(Margin::symmetric(7, 6))
                                        .show(ui, |ui| {
                                            ui.set_width(card_inner_w);
                                            ui.set_max_width(card_inner_w);
                                            ui.horizontal(|ui| {
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        egui::Frame::new()
                                                            .fill(st_bg)
                                                            .corner_radius(CornerRadius::same(4))
                                                            .inner_margin(Margin::symmetric(5, 2))
                                                            .show(ui, |ui| {
                                                                ui.label(
                                                                    bold_text(st_lbl, 9.0)
                                                                        .color(st_fg),
                                                                );
                                                            });
                                                        ui.with_layout(
                                                            egui::Layout::left_to_right(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        bold_text(
                                                                            &ord.order_code,
                                                                            11.0,
                                                                        )
                                                                        .color(COLOR_BRAND_RED),
                                                                    )
                                                                    .truncate(),
                                                                );
                                                            },
                                                        );
                                                    },
                                                );
                                            });
                                            if !ord.project_name.trim().is_empty() {
                                                ui.add(
                                                    egui::Label::new(
                                                        bold_text(&ord.project_name, 10.5)
                                                            .color(COLOR_INK),
                                                    )
                                                    .truncate(),
                                                );
                                            }
                                            let sum_bo: f64 =
                                                ord.items.iter().map(|i| i.qty.max(0.0)).sum();
                                            let amt_part = if ord.total_amount > 0.0 {
                                                format!(" · {}", format_vnd(ord.total_amount))
                                            } else {
                                                String::new()
                                            };
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(format!(
                                                        "{} {} · {} · {} bộ ({} dòng){}",
                                                        ord.customer_name,
                                                        if ord.customer_phone.is_empty() {
                                                            "".into()
                                                        } else {
                                                            format!("({})", ord.customer_phone)
                                                        },
                                                        src_tag,
                                                        sum_bo.round() as i64,
                                                        ord.items.len(),
                                                        amt_part
                                                    ))
                                                    .size(10.0)
                                                    .color(COLOR_MUTED),
                                                )
                                                .wrap(),
                                            );
                                        })
                                        .response
                                        .interact(egui::Sense::click());
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() {
                                        state.selected_id = Some(ord.id);
                                        state.draft = ord;
                                        state.is_editing = false;
                                        state.show_advanced_fixed = false;
                                        state.reset_row_editor();
                                    }
                                    ui.add_space(5.0);
                                }
                            });
                    });
            });

        let actual_w = left_resp
            .response
            .rect
            .width()
            .clamp(MIN_LEFT_PANE_W, MAX_LEFT_PANE_W);
        state.left_pane_width = actual_w;
        if !ctx.input(|i| i.pointer.any_down())
            && ((state.left_pane_width - state.last_saved_pane_width).abs() >= 1.0
                || state.left_pane_collapsed != state.last_saved_pane_collapsed)
        {
            let layout = OrdersPaneLayout {
                left_pane_width: state.left_pane_width,
                left_pane_collapsed: state.left_pane_collapsed,
            }
            .clamped();
            save_orders_pane_layout(&layout);
            state.last_saved_pane_width = layout.left_pane_width;
            state.last_saved_pane_collapsed = layout.left_pane_collapsed;
        }
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(COLOR_BG)
                .inner_margin(Margin::same(10)),
        )
        .show(ui, |ui| {
            let panel_avail_w = ui.available_width();
            egui::ScrollArea::vertical()
                .id_salt("cloud_orders_central_vscroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Action Ribbon
                    egui::Frame::new()
                        .fill(COLOR_PANEL)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let title = if state.draft.id > 0 {
                                    format!("PHIẾU ĐẶT HÀNG #{}", state.draft.order_code)
                                } else {
                                    "PHIẾU ĐẶT HÀNG COMPOSITE".into()
                                };
                                ui.label(brand_text(title, 13.0).color(COLOR_BRAND_RED));

                                let (badge_txt, badge_bg, badge_fg) = if state.is_editing {
                                    (
                                        "ĐANG CHỈNH SỬA",
                                        Color32::from_rgb(0xFF, 0xFB, 0xEB),
                                        Color32::from_rgb(0xB4, 0x53, 0x09),
                                    )
                                } else {
                                    ("CHẾ ĐỘ XEM", COLOR_PANEL_SUB, COLOR_MUTED)
                                };
                                egui::Frame::new()
                                    .fill(badge_bg)
                                    .stroke(Stroke::new(1.0, COLOR_LINE))
                                    .corner_radius(4)
                                    .inner_margin(Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.label(bold_text(badge_txt, 9.5).color(badge_fg));
                                    });

                                ui.add_space(6.0);
                                if !state.is_editing {
                                    if ui
                                        .add(mn_brand_red_button("✎ Sửa đơn hàng", 11.0))
                                        .clicked()
                                    {
                                        state.is_editing = true;
                                        state.reset_row_editor();
                                    }
                                } else {
                                    if ui
                                        .add_enabled(
                                            !state.busy,
                                            mn_brand_red_button(
                                                if state.draft.id > 0 {
                                                    "LƯU CẬP NHẬT SERVER"
                                                } else {
                                                    "LÊN ĐƠN & TẢI SERVER"
                                                },
                                                11.0,
                                            ),
                                        )
                                        .clicked()
                                    {
                                        state.start_save(&ctx, cloud, studio);
                                    }
                                    if ui
                                        .add(mn_secondary_button("✕ Đóng sửa", 11.0))
                                        .clicked()
                                    {
                                        state.is_editing = false;
                                        state.show_advanced_fixed = false;
                                        state.reset_row_editor();
                                        if state.draft.id > 0
                                            && let Some(orig) = state
                                                .orders
                                                .iter()
                                                .find(|o| o.id == state.draft.id)
                                                .cloned()
                                        {
                                            state.draft = orig;
                                        }
                                    }
                                }
                                if ui
                                    .add(mn_secondary_button("Xuất Excel (.xlsx)", 11.0))
                                    .clicked()
                                {
                                    state.draft.recompute_totals();
                                    let safe_code = if state.draft.order_code.trim().is_empty() {
                                        "CHINHUEI".to_string()
                                    } else {
                                        state
                                            .draft
                                            .order_code
                                            .trim()
                                            .chars()
                                            .map(|c| {
                                                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                                                    c
                                                } else {
                                                    '_'
                                                }
                                            })
                                            .collect()
                                    };
                                    let default_name = format!("DON_HANG_CUA_COMPOSITE_{safe_code}.xlsx");
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter("Excel Workbook", &["xlsx"])
                                        .set_file_name(&default_name)
                                        .save_file()
                                    {
                                        match order_xlsx::write_composite_order_xlsx(&path, &state.draft) {
                                            Ok(()) => {
                                                let msg = format!(
                                                    "Đã xuất Excel mẫu nhà máy: {}",
                                                    path.display()
                                                );
                                                state.status_is_err = false;
                                                state.status_note = msg.clone();
                                                studio.notify(msg, false);
                                            }
                                            Err(err) => {
                                                state.status_is_err = true;
                                                state.status_note = err.clone();
                                                studio.notify(err, true);
                                            }
                                        }
                                    }
                                }
                                if ui
                                    .add(mn_primary_button("Đẩy sang Nesting (Tab 3)", 11.0))
                                    .clicked()
                                {
                                    let ord_snapshot = state.draft.clone();
                                    push_order_to_nesting(studio, nesting, &ord_snapshot);
                                }
                                if ui
                                    .add(mn_secondary_button("Mở Web (/)", 11.0))
                                    .clicked()
                                {
                                    state.open_web_orders_page(cloud);
                                }
                                if state.draft.id > 0 {
                                    if state.draft.status != "in_production"
                                        && ui
                                            .add_enabled(
                                                !state.busy,
                                                mn_secondary_button("Chuyển Đang SX", 10.5),
                                            )
                                            .clicked()
                                    {
                                        state.start_status_update(
                                            &ctx,
                                            cloud,
                                            state.draft.id,
                                            "in_production",
                                        );
                                    }
                                    if state.draft.status != "completed"
                                        && ui
                                            .add_enabled(
                                                !state.busy,
                                                mn_secondary_button("Hoàn thành", 10.5),
                                            )
                                            .clicked()
                                    {
                                        state.start_status_update(
                                            &ctx,
                                            cloud,
                                            state.draft.id,
                                            "completed",
                                        );
                                    }
                                    if ui
                                        .add_enabled(!state.busy, mn_danger_button("Xóa đơn", 10.5))
                                        .clicked()
                                    {
                                        state.start_delete(&ctx, cloud, state.draft.id);
                                    }
                                }
                            });
                            if !state.status_note.is_empty() || state.draft.id > 0 {
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(&state.status_note)
                                            .size(11.0)
                                            .color(if state.status_is_err {
                                                COLOR_DANGER
                                            } else {
                                                COLOR_MUTED
                                            }),
                                    );
                                    if state.draft.id > 0 && !state.draft.created_at.is_empty() {
                                        let src = if state.draft.created_by_account == "web-guest" {
                                            "Web Khách".to_string()
                                        } else if state.draft.created_by_account.is_empty() {
                                            "Studio".to_string()
                                        } else {
                                            state.draft.created_by_account.clone()
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                " | Nguồn: {} · Tạo lúc: {}",
                                                src, state.draft.created_at
                                            ))
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                        );
                                    }
                                });
                            }
                        });

                    ui.add_space(6.0);

                    if state.is_editing {
                    // VÙNG 1 — CARD A: THÔNG TIN ĐƠN HÀNG (KHÔNG CỐ ĐỊNH -> TÁCH NHẬP)
                    egui::Frame::new()
                        .fill(COLOR_PANEL)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    bold_text(
                                        "1. THÔNG TIN ĐƠN HÀNG (Nhập tại đây -> Tự đổ lên phiếu chuẩn bên dưới)",
                                        11.0,
                                    )
                                    .color(COLOR_PRIMARY),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let adv_lbl = if state.show_advanced_fixed {
                                            "▾ Ẩn phần cố định nhà máy"
                                        } else {
                                            "⚙ Phần cố định nhà máy (KT 27/7/10/4/4 · Bản vẽ · Chữ ký)"
                                        };
                                        if ui.add(mn_secondary_button(adv_lbl, 10.0)).clicked() {
                                            state.show_advanced_fixed = !state.show_advanced_fixed;
                                        }
                                    },
                                );
                            });
                            ui.add_space(5.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(bold_text("Khách hàng *:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.draft.customer_name)
                                        .hint_text("Họ tên KH / Đại lý")
                                        .desired_width(175.0),
                                );
                                ui.label(bold_text("SĐT *:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.draft.customer_phone)
                                        .hint_text("09xx...")
                                        .desired_width(105.0),
                                );
                                ui.label(bold_text("Mã ĐH:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.draft.order_code)
                                        .font(bold_font(11.5))
                                        .text_color(Color32::from_rgb(0xFF, 0x00, 0x00))
                                        .desired_width(185.0),
                                );
                                ui.label(bold_text("Ngày lập:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.draft.order_date)
                                        .hint_text("dd/mm/yyyy")
                                        .desired_width(86.0),
                                );
                                ui.label(
                                    bold_text("Dự kiến giao:", 10.5)
                                        .color(Color32::from_rgb(0x00, 0x00, 0xFF)),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.draft.delivery_date)
                                        .font(bold_font(11.5))
                                        .text_color(Color32::from_rgb(0x00, 0x00, 0xFF))
                                        .hint_text("dd/mm/yyyy")
                                        .desired_width(86.0),
                                );
                            });
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(bold_text("Công trình:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.draft.project_name)
                                        .hint_text("Tên công trình / dự án")
                                        .desired_width(165.0),
                                );
                                ui.label(bold_text("Địa chỉ:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.draft.customer_address)
                                        .hint_text("Địa chỉ giao hàng")
                                        .desired_width(180.0),
                                );
                                ui.label(bold_text("Dày tường (GC):", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.draft.wall_thickness_note)
                                        .hint_text("Theo bảng chi tiết")
                                        .desired_width(115.0),
                                );
                                ui.label(bold_text("Khung bao (GC):", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.draft.frame_type_note)
                                        .hint_text("Khung 100/120/202")
                                        .desired_width(120.0),
                                );
                                ui.label(bold_text("Ghi chú:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.draft.note)
                                        .hint_text("Ghi chú xưởng")
                                        .desired_width(145.0),
                                );
                                ui.label(bold_text("Trạng thái:", 10.5).color(COLOR_MUTED));
                                let (cur_lbl, _, _) = status_label_color(&state.draft.status);
                                egui::ComboBox::from_id_salt("order_status_cb_top")
                                    .selected_text(cur_lbl)
                                    .width(110.0)
                                    .show_ui(ui, |ui| {
                                        for (code, lbl) in [
                                            ("new", "Mới lên đơn"),
                                            ("in_production", "Đang sản xuất"),
                                            ("completed", "Hoàn thành"),
                                            ("cancelled", "Đã hủy"),
                                        ] {
                                            ui.selectable_value(
                                                &mut state.draft.status,
                                                code.to_string(),
                                                lbl,
                                            );
                                        }
                                    });
                            });

                            if state.show_advanced_fixed {
                                ui.add_space(6.0);
                                egui::Frame::new()
                                    .fill(COLOR_PANEL_SUB)
                                    .stroke(Stroke::new(1.0, COLOR_LINE))
                                    .corner_radius(4)
                                    .inner_margin(Margin::symmetric(10, 7))
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(bold_text("Dày khung:", 10.0).color(COLOR_INK));
                                            ui.add(egui::DragValue::new(&mut state.draft.frame_thick).range(0.0..=200.0).speed(0.5));
                                            ui.label(bold_text("Hở con bọ:", 10.0).color(Color32::from_rgb(0xFF, 0x00, 0x00)));
                                            ui.add(egui::DragValue::new(&mut state.draft.tech_gap).range(0.0..=200.0).speed(0.5));
                                            ui.label(bold_text("Hở nền:", 10.0).color(COLOR_INK));
                                            ui.add(egui::DragValue::new(&mut state.draft.floor_gap).range(0.0..=200.0).speed(0.5));
                                            ui.label(bold_text("Hở lề:", 10.0).color(COLOR_INK));
                                            ui.add(egui::DragValue::new(&mut state.draft.hinge_gap).range(0.0..=200.0).speed(0.5));
                                            ui.label(bold_text("Hở mồm khóa:", 10.0).color(COLOR_INK));
                                            ui.add(egui::DragValue::new(&mut state.draft.lock_gap).range(0.0..=200.0).speed(0.5));
                                            if ui.add(mn_secondary_button("Mặc định (27/7/10/4/4)", 10.0)).clicked() {
                                                state.draft.frame_thick = 27.0;
                                                state.draft.tech_gap = 7.0;
                                                state.draft.floor_gap = 10.0;
                                                state.draft.hinge_gap = 4.0;
                                                state.draft.lock_gap = 4.0;
                                            }
                                        });
                                        ui.add_space(4.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(bold_text("Bản vẽ (Mục IV):", 10.0).color(COLOR_MUTED));
                                            ui.add(
                                                egui::TextEdit::singleline(&mut state.draft.drawing_note)
                                                    .hint_text("Xem file bản vẽ kỹ thuật chi tiết đính kèm...")
                                                    .desired_width(420.0),
                                            );
                                            ui.label(bold_text("Lập biểu:", 10.0).color(COLOR_MUTED));
                                            ui.add(egui::TextEdit::singleline(&mut state.draft.prepared_by).desired_width(110.0));
                                            ui.label(bold_text("Sản xuất:", 10.0).color(COLOR_MUTED));
                                            ui.add(egui::TextEdit::singleline(&mut state.draft.production_by).desired_width(110.0));
                                            ui.label(bold_text("Phê duyệt:", 10.0).color(COLOR_MUTED));
                                            ui.add(egui::TextEdit::singleline(&mut state.draft.approved_by).desired_width(160.0));
                                        });
                                    });
                            }
                        });

                    ui.add_space(6.0);

                    // VÙNG 1 — CARD B: NHẬP / SỬA CHI TIẾT BỘ CỬA (TÁCH NHẬP TỪNG BỘ)
                    egui::Frame::new()
                        .fill(COLOR_PANEL)
                        .stroke(Stroke::new(
                            1.0,
                            if state.editing_row_idx.is_some() {
                                Color32::from_rgb(0x25, 0x63, 0xEB)
                            } else {
                                COLOR_LINE
                            },
                        ))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if let Some(ei) = state.editing_row_idx {
                                    ui.label(
                                        bold_text(
                                            format!("2. ĐANG SỬA DÒNG #{} (Nhấn dòng khác trên phiếu để đổi)", ei + 1),
                                            11.0,
                                        )
                                        .color(Color32::from_rgb(0x1D, 0x4E, 0xD8)),
                                    );
                                } else {
                                    ui.label(
                                        bold_text(
                                            "2. NHẬP DÒNG CỬA MỚI (Điền thông số rồi nhấn + Thêm dòng vào phiếu)",
                                            11.0,
                                        )
                                        .color(COLOR_PRIMARY),
                                    );
                                }
                                if state.editing_row_idx.is_some() {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.add(mn_secondary_button("Hủy chọn / Nhập mới", 10.0)).clicked() {
                                                state.reset_row_editor();
                                            }
                                        },
                                    );
                                }
                            });
                            ui.add_space(5.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(bold_text("Mẫu cửa:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.item_editor.door_code)
                                        .hint_text("VD: Cửa phẳng...")
                                        .desired_width(220.0),
                                );
                                egui::ComboBox::from_id_salt("ed_door_pick_cb")
                                    .selected_text("Mẫu 2027 ▾")
                                    .width(96.0)
                                    .show_ui(ui, |ui| {
                                        for prod in FACTORY_DOOR_PRODUCTS {
                                            if ui
                                                .selectable_label(state.item_editor.door_code == *prod, *prod)
                                                .clicked()
                                            {
                                                state.item_editor.door_code = (*prod).to_string();
                                            }
                                        }
                                    });

                                ui.label(bold_text("Rộng (mm):", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::DragValue::new(&mut state.item_editor.opening_w)
                                        .range(0.0..=5000.0)
                                        .speed(1.0)
                                        .custom_formatter(|v, _| if v == 0.0 { "0".into() } else { fmt_comma(v) })
                                        .custom_parser(parse_comma_num),
                                );
                                ui.label(bold_text("Cao (mm):", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::DragValue::new(&mut state.item_editor.opening_h)
                                        .range(0.0..=5000.0)
                                        .speed(1.0)
                                        .custom_formatter(|v, _| if v == 0.0 { "0".into() } else { fmt_comma(v) })
                                        .custom_parser(parse_comma_num),
                                );
                                ui.label(bold_text("Dày tường:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::DragValue::new(&mut state.item_editor.wall_thick)
                                        .range(0.0..=1000.0)
                                        .speed(1.0)
                                        .custom_formatter(|v, _| if v == 0.0 { "0".into() } else { fmt_comma(v) })
                                        .custom_parser(parse_comma_num),
                                );
                                ui.label(bold_text("SL (bộ):", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::DragValue::new(&mut state.item_editor.qty)
                                        .range(0.0..=10_000.0)
                                        .speed(1.0)
                                        .custom_formatter(|v, _| if v == 0.0 { "0".into() } else { fmt_comma(v) })
                                        .custom_parser(parse_comma_num),
                                );
                            });

                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(bold_text("Mã màu:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.item_editor.color_code)
                                        .hint_text("VD: CH07 - W20")
                                        .desired_width(120.0),
                                );
                                egui::ComboBox::from_id_salt("ed_color_pick_cb")
                                    .selected_text("Màu ▾")
                                    .width(72.0)
                                    .show_ui(ui, |ui| {
                                        for (col, rgb) in FACTORY_COLOR_SWATCHES {
                                            ui.horizontal(|ui| {
                                                let (sw_rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(12.0, 12.0),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    sw_rect,
                                                    CornerRadius::same(2),
                                                    Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                                                );
                                                if ui
                                                    .selectable_label(state.item_editor.color_code == *col, *col)
                                                    .clicked()
                                                {
                                                    state.item_editor.color_code = (*col).to_string();
                                                }
                                            });
                                        }
                                    });

                                ui.label(bold_text("Hướng mở:", 10.5).color(COLOR_MUTED));
                                let dir_sel_txt = if state.item_editor.open_dir.trim().is_empty() {
                                    "-- Hướng mở --"
                                } else {
                                    state.item_editor.open_dir.trim()
                                };
                                egui::ComboBox::from_id_salt("ed_dir_pick_cb")
                                    .selected_text(dir_sel_txt)
                                    .width(145.0)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(state.item_editor.open_dir.is_empty(), "(Trống)")
                                            .clicked()
                                        {
                                            state.item_editor.open_dir.clear();
                                        }
                                        for dir in FACTORY_OPEN_DIRS {
                                            if ui
                                                .selectable_label(state.item_editor.open_dir == *dir, *dir)
                                                .clicked()
                                            {
                                                state.item_editor.open_dir = (*dir).to_string();
                                            }
                                        }
                                    });

                                ui.label(bold_text("Loại khóa:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.item_editor.lock_type)
                                        .hint_text("Khóa tay gạt...")
                                        .desired_width(115.0),
                                );
                                egui::ComboBox::from_id_salt("ed_lock_pick_cb")
                                    .selected_text("▾")
                                    .width(24.0)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(state.item_editor.lock_type.is_empty(), "(Trống)")
                                            .clicked()
                                        {
                                            state.item_editor.lock_type.clear();
                                        }
                                        for lk in FACTORY_LOCK_TYPES {
                                            if ui
                                                .selectable_label(state.item_editor.lock_type == *lk, *lk)
                                                .clicked()
                                            {
                                                state.item_editor.lock_type = (*lk).to_string();
                                            }
                                        }
                                    });

                                ui.label(bold_text("GĐ Khung dài:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.editor_ov_long)
                                        .hint_text("Auto")
                                        .desired_width(68.0),
                                );
                                ui.label(bold_text("GĐ Khung ngắn:", 10.5).color(COLOR_MUTED));
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.editor_ov_short)
                                        .hint_text("Auto")
                                        .desired_width(68.0),
                                );
                            });

                            ui.add_space(5.0);
                            let tech_preview_ord = CloudOrder {
                                frame_thick: state.draft.frame_thick,
                                tech_gap: state.draft.tech_gap,
                                floor_gap: state.draft.floor_gap,
                                hinge_gap: state.draft.hinge_gap,
                                lock_gap: state.draft.lock_gap,
                                ..Default::default()
                            };
                            let mut preview_it = state.item_editor.clone();
                            preview_it.frame_long_override = parse_opt_num(&state.editor_ov_long);
                            preview_it.frame_short_override = parse_opt_num(&state.editor_ov_short);
                            compute_item_specs(&tech_preview_ord, &mut preview_it);

                            let leaf_txt = if preview_it.opening_w > 0.0 || preview_it.opening_h > 0.0 {
                                format!(
                                    "{} × {} mm",
                                    fmt_comma(preview_it.leaf_w),
                                    fmt_comma(preview_it.leaf_h)
                                )
                            } else {
                                "--".into()
                            };
                            let board_txt = if preview_it.board_size.is_empty() {
                                "--"
                            } else {
                                &preview_it.board_size
                            };
                            let frame_txt = if preview_it.frame_type.is_empty() {
                                "--"
                            } else {
                                &preview_it.frame_type
                            };
                            let fl_show = preview_it.frame_long_override.unwrap_or(preview_it.frame_long);
                            let fs_show = preview_it.frame_short_override.unwrap_or(preview_it.frame_short);
                            let bar_txt = if fl_show > 0.0 || fs_show > 0.0 {
                                format!("Dài {} · Ngắn {}", fmt_comma(fl_show), fmt_comma(fs_show))
                            } else {
                                "--".into()
                            };

                            let spec_line = format!(
                                "Cánh SX: {}  ·  Khổ tấm: {}  ·  Khung bao: {}  ·  Thanh khung: {}",
                                leaf_txt, board_txt, frame_txt, bar_txt
                            );

                            egui::Frame::new()
                                .fill(Color32::from_rgb(0xF0, 0xF5, 0xF8))
                                .stroke(Stroke::new(1.0, Color32::from_rgb(0xCC, 0xD6, 0xE0)))
                                .corner_radius(4)
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            bold_text(&spec_line, 11.0)
                                                .color(Color32::from_rgb(0x1B, 0x44, 0x86)),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.add(mn_secondary_button("Làm mới ô", 10.0)).clicked() {
                                                    state.reset_row_editor();
                                                }
                                                if let Some(ei) = state.editing_row_idx {
                                                    if ui.add(mn_danger_button("× Xóa dòng", 10.0)).clicked() {
                                                        if ei < state.draft.items.len() {
                                                            state.draft.items.remove(ei);
                                                        }
                                                        state.reset_row_editor();
                                                    }
                                                    if ui.add(mn_secondary_button("Thiết kế (Tab 2)", 10.0)).clicked() {
                                                        let ord_snap = state.draft.clone();
                                                        load_order_item_to_production(studio, &ord_snap, &preview_it);
                                                    }
                                                    if ui.add(mn_secondary_button("+ Nhân bản", 10.0)).clicked() {
                                                        let mut dup = preview_it.clone();
                                                        dup.id = 0;
                                                        dup.stt = state.draft.items.len() + 1;
                                                        state.draft.items.push(dup);
                                                        let next_idx = state.draft.items.len() - 1;
                                                        state.select_row_for_edit(next_idx);
                                                    }
                                                    if ui
                                                        .add(mn_primary_button(
                                                            &format!("✓ Cập nhật dòng #{}", ei + 1),
                                                            10.5,
                                                        ))
                                                        .clicked()
                                                    {
                                                        if ei < state.draft.items.len() {
                                                            let mut updated = preview_it;
                                                            updated.stt = ei + 1;
                                                            state.draft.items[ei] = updated;
                                                        }
                                                        state.status_is_err = false;
                                                        state.status_note = format!("Đã cập nhật dòng #{}.", ei + 1);
                                                        state.reset_row_editor();
                                                    }
                                                } else if ui
                                                    .add(mn_primary_button("+ Thêm dòng vào phiếu", 10.5))
                                                    .clicked()
                                                {
                                                    if preview_it.door_code.trim().is_empty()
                                                        && preview_it.opening_w <= 0.0
                                                        && preview_it.opening_h <= 0.0
                                                        && preview_it.color_code.trim().is_empty()
                                                    {
                                                        state.status_is_err = true;
                                                        state.status_note = "Vui lòng nhập Mẫu cửa hoặc kích thước trước khi thêm.".into();
                                                    } else {
                                                        let keep_door = state.item_editor.door_code.clone();
                                                        let keep_color = state.item_editor.color_code.clone();
                                                        let keep_dir = state.item_editor.open_dir.clone();
                                                        let keep_lock = state.item_editor.lock_type.clone();
                                                        let mut added = preview_it;
                                                        added.id = 0;
                                                        added.stt = state.draft.items.len() + 1;
                                                        state.draft.items.push(added);
                                                        state.status_is_err = false;
                                                        state.status_note = format!("Đã thêm dòng #{} vào phiếu.", state.draft.items.len());
                                                        state.reset_row_editor();
                                                        state.item_editor.door_code = keep_door;
                                                        state.item_editor.color_code = keep_color;
                                                        state.item_editor.open_dir = keep_dir;
                                                        state.item_editor.lock_type = keep_lock;
                                                    }
                                                }
                                            },
                                        );
                                    });
                                });
                        });

                    ui.add_space(6.0);
                    }

                    // VÙNG 2: PHIẾU HIỂN THỊ CHUẨN UI MẪU EXCEL (VẼ BẰNG PAINTER — THẲNG HÀNG 100%, CLICK ĐỂ SỬA)
                    egui::ScrollArea::horizontal()
                        .id_salt("cloud_orders_sheet_hscroll")
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let navy_banner = Color32::from_rgb(0x10, 0x36, 0x5D);
                            let blue_banner = Color32::from_rgb(0x2B, 0x4B, 0x7D);
                            let sec_bar = Color32::from_rgb(0x1B, 0x36, 0x5D);
                            let tbl_head = Color32::from_rgb(0x23, 0x46, 0x6D);
                            let lbl_bg = Color32::from_rgb(0xF0, 0xF5, 0xF8);
                            let cust_bg = Color32::from_rgb(0xED, 0xF2, 0xF9);
                            let sub_bg = Color32::from_rgb(0xF8, 0xF9, 0xFB);
                            let hl_door = Color32::from_rgb(0xFF, 0xF2, 0xCC);
                            let alt_door = Color32::from_rgb(0xF2, 0xF2, 0xF2);
                            let ov_bg = Color32::from_rgb(0xFF, 0xFB, 0xEB);
                            let ov_fg = Color32::from_rgb(0xB4, 0x53, 0x09);
                            let grid_line = Color32::from_rgb(0xCC, 0xD6, 0xE0);
                            let head_line = Color32::from_rgb(0x8D, 0xA4, 0xBE);
                            let txt_navy = Color32::from_rgb(0x1E, 0x39, 0x89);
                            let txt_tech = Color32::from_rgb(0x14, 0x4C, 0x99);
                            let txt_mat = Color32::from_rgb(0x1B, 0x44, 0x86);
                            let txt_cust = Color32::from_rgb(0x26, 0x33, 0x4C);
                            let txt_red = Color32::from_rgb(0xFF, 0x00, 0x00);
                            let txt_blue = Color32::from_rgb(0x00, 0x00, 0xFF);
                            let txt_muted = Color32::from_rgb(0x66, 0x72, 0x84);
                            let txt_draw = Color32::from_rgb(0x46, 0x54, 0x69);
                            let txt_sig_sub = Color32::from_rgb(0x63, 0x74, 0x8A);
                            let txt_sig_name = Color32::from_rgb(0x1E, 0x29, 0x3A);
                            let txt_ink = Color32::from_rgb(0x11, 0x18, 0x27);

                            let sheet_w = (panel_avail_w - 26.0).clamp(1260.0, 1520.0);
                            let col_x = compute_sheet_col_x(sheet_w);

                            state.draft.recompute_totals();
                            let total_qty: f64 = state.draft.items.iter().map(|i| i.qty.max(0.0)).sum();
                            let tech_snap = CloudOrder {
                                frame_thick: state.draft.frame_thick,
                                tech_gap: state.draft.tech_gap,
                                floor_gap: state.draft.floor_gap,
                                hinge_gap: state.draft.hinge_gap,
                                lock_gap: state.draft.lock_gap,
                                ..Default::default()
                            };
                            for (idx, it) in state.draft.items.iter_mut().enumerate() {
                                it.stt = idx + 1;
                                compute_item_specs(&tech_snap, it);
                            }

                            let mut clicked_edit_row: Option<usize> = None;
                            let mut clicked_blank_row = false;

                            egui::Frame::new()
                                .fill(Color32::WHITE)
                                .stroke(Stroke::new(1.0, COLOR_LINE))
                                .corner_radius(4)
                                .inner_margin(Margin::same(8))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

                                    // R02: Single-line Split Navy Banner (B2:E2 | F2:P2)
                                    let (banner_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sheet_w, 28.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let p = ui.painter();
                                        let x0 = banner_rect.left();
                                        let y0 = banner_rect.top();
                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y0, 28.0, &col_x, 0, 4),
                                            navy_banner,
                                            navy_banner,
                                            "CÔNG TY CỔ PHẦN CÔNG NGHỆ NHỰA CHIN HUEI",
                                            bold_font(11.5),
                                            Color32::WHITE,
                                            egui::Align::Center,
                                            false,
                                        );
                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y0, 28.0, &col_x, 4, 15),
                                            blue_banner,
                                            blue_banner,
                                            "ĐƠN ĐẶT HÀNG & YÊU CẦU SẢN XUẤT CỬA COMPOSITE",
                                            bold_font(14.0),
                                            Color32::WHITE,
                                            egui::Align::Center,
                                            false,
                                        );
                                        p.vline(
                                            x0 + col_x[4],
                                            y0..=banner_rect.bottom(),
                                            Stroke::new(1.0, Color32::WHITE),
                                        );
                                        p.rect_stroke(
                                            banner_rect,
                                            CornerRadius::ZERO,
                                            Stroke::new(1.5, navy_banner),
                                            egui::StrokeKind::Outside,
                                        );
                                    }

                                    // R03: Clean Borderless White Spacer
                                    ui.add_space(10.0);

                                    // Main Sheet Block: R04..R13 (Header + Tech)
                                    let main_top = ui.cursor().min;
                                    let deduct_h = round1(
                                        state.draft.frame_thick + state.draft.tech_gap + state.draft.floor_gap,
                                    );
                                    let deduct_w = round1(
                                        2.0 * (state.draft.frame_thick + state.draft.tech_gap)
                                            + state.draft.hinge_gap
                                            + state.draft.lock_gap,
                                    );
                                    let head_h = 22.0 + 22.0 + 22.0 + 20.0 * 5.0 + 50.0;
                                    let (head_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sheet_w, head_h),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let p = ui.painter();
                                        let x0 = head_rect.left();
                                        let mut y = head_rect.top();

                                        // R04 Section I
                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y, 22.0, &col_x, 0, 15),
                                            sec_bar,
                                            navy_banner,
                                            "I. THÔNG TIN CHUNG ĐƠN HÀNG & THÔNG SỐ KỸ THUẬT",
                                            bold_font(10.5),
                                            Color32::WHITE,
                                            egui::Align::LEFT,
                                            false,
                                        );
                                        y += 22.0;

                                        // R05 Customer / Order Code / Dates
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 0, 2), lbl_bg, grid_line, "Tên khách hàng:", bold_font(10.0), txt_navy, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 2, 5), cust_bg, grid_line, state.draft.customer_name.trim(), bold_font(12.5), txt_cust, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 5, 7), lbl_bg, grid_line, "Mã đơn hàng:", bold_font(10.0), txt_navy, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 7, 10), Color32::WHITE, grid_line, state.draft.order_code.trim(), bold_font(11.5), txt_red, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 10, 11), lbl_bg, grid_line, "Ngày lập đơn:", bold_font(9.5), txt_navy, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 11, 12), Color32::WHITE, grid_line, state.draft.order_date.trim(), bold_font(12.0), txt_ink, egui::Align::Center, false);
                                        let deliv_txt = format!("Dự kiến giao hàng: {}", state.draft.delivery_date.trim());
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 12, 15), Color32::WHITE, grid_line, &deliv_txt, bold_font(11.5), txt_blue, egui::Align::LEFT, false);
                                        y += 22.0;

                                        // R06 Totals / Notes
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 0, 2), lbl_bg, grid_line, "Tổng số lượng:", bold_font(10.0), txt_navy, egui::Align::LEFT, false);
                                        let top_qty_s = if total_qty > 0.0 { fmt_comma(total_qty) } else { String::new() };
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 2, 5), cust_bg, grid_line, &top_qty_s, bold_font(12.5), txt_cust, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 5, 7), lbl_bg, grid_line, "Độ dày tường:", bold_font(10.0), txt_navy, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 7, 10), Color32::WHITE, grid_line, state.draft.wall_thickness_note.trim(), egui::FontId::proportional(10.5), txt_ink, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 10, 11), lbl_bg, grid_line, "Loại khung bao:", bold_font(9.5), txt_navy, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 11, 15), Color32::WHITE, grid_line, state.draft.frame_type_note.trim(), egui::FontId::proportional(10.5), txt_ink, egui::Align::Center, false);
                                        y += 22.0;

                                        // R07..R11 Fixed Tech Params + Legends + Clean Blank G9:P11
                                        let tech_defs = [
                                            ("1", "Độ dày khung bao tiêu chuẩn", state.draft.frame_thick, "Khung trên & 2 đứng", false),
                                            ("2", "Khe hở kỹ thuật (con bọ)", state.draft.tech_gap, "Khe hở bọ và kỹ thuật", true),
                                            ("3", "Độ hở nền hoàn thiện tiêu chuẩn", state.draft.floor_gap, "Khe hở chân cánh", false),
                                            ("4", "Độ hở khe bản lề", state.draft.hinge_gap, "Khe hở mép bản lề", false),
                                            ("5", "Độ hở mồm khóa", state.draft.lock_gap, "Khe hở mép mồm khóa", false),
                                        ];
                                        for (idx, (num_s, name_s, val_f, desc_s, is_red)) in tech_defs.iter().enumerate() {
                                            let lbl_col = if *is_red { txt_red } else { txt_tech };
                                            let val_col = if *is_red { txt_red } else { txt_navy };
                                            let val_s = if *val_f == 0.0 {
                                                "0".to_string()
                                            } else {
                                                fmt_comma(*val_f)
                                            };
                                            paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 0, 1), Color32::WHITE, grid_line, num_s, egui::FontId::proportional(10.0), txt_ink, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 1, 2), Color32::WHITE, grid_line, name_s, bold_font(10.0), lbl_col, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 2, 3), Color32::WHITE, grid_line, &val_s, bold_font(10.5), val_col, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 3, 4), Color32::WHITE, grid_line, "mm", egui::FontId::proportional(9.5), txt_muted, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 4, 5), Color32::WHITE, grid_line, desc_s, egui::FontId::proportional(9.0), txt_muted, egui::Align::LEFT, false);

                                            if idx == 0 {
                                                let formula_h = format!(
                                                    "Cao cánh = Cao ô chờ - {} mm (Khung {} + Hở chân {})",
                                                    deduct_h,
                                                    round1(state.draft.frame_thick + state.draft.tech_gap),
                                                    state.draft.floor_gap
                                                );
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 5, 8), lbl_bg, grid_line, "Tiêu chuẩn trừ cao cánh:", bold_font(9.5), txt_navy, egui::Align::LEFT, false);
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 8, 15), Color32::WHITE, grid_line, &formula_h, bold_font(9.5), txt_ink, egui::Align::LEFT, false);
                                            } else if idx == 1 {
                                                let formula_w = format!(
                                                    "Rộng cánh = Rộng ô chờ - {} mm (2 Khung {} + Hở lề {} + Hở khóa {})",
                                                    deduct_w,
                                                    round1(2.0 * (state.draft.frame_thick + state.draft.tech_gap)),
                                                    state.draft.hinge_gap,
                                                    state.draft.lock_gap
                                                );
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 5, 8), lbl_bg, grid_line, "Tiêu chuẩn trừ rộng cánh:", bold_font(9.5), txt_navy, egui::Align::LEFT, false);
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 8, 15), Color32::WHITE, grid_line, &formula_w, bold_font(9.5), txt_ink, egui::Align::LEFT, false);
                                            } else {
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 5, 8), lbl_bg, grid_line, "", egui::FontId::proportional(9.5), txt_navy, egui::Align::LEFT, false);
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 8, 15), Color32::WHITE, grid_line, "", egui::FontId::proportional(9.5), txt_ink, egui::Align::LEFT, false);
                                            }
                                            y += 20.0;
                                        }

                                        // R12-R13 Exact 2-tier Header (#23466D)
                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 0, 1), tbl_head, head_line, "STT", bold_font(9.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 1, 2), tbl_head, head_line, "Tên sản phẩm", bold_font(10.0), Color32::WHITE, egui::Align::Center, false);

                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 2, 5), tbl_head, head_line, "KÍCH THƯỚC Ô CHỜ (KHÁCH HÀNG)", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 2, 3), tbl_head, head_line, "Rộng\n(mm)", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 3, 4), tbl_head, head_line, "Cao\n(mm)", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 4, 5), tbl_head, head_line, "Dày tường\n(mm)", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);

                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 5, 7), tbl_head, head_line, "KÍCH THƯỚC CÁNH SX", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 5, 6), tbl_head, head_line, "Rộng cánh\n(mm)", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 6, 7), tbl_head, head_line, "Cao cánh\n(mm)", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);

                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 7, 8), tbl_head, head_line, "MÃ MÀU", bold_font(9.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 8, 9), tbl_head, head_line, "SỐ\nLƯỢNG\nBỘ", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 9, 10), tbl_head, head_line, "HƯỚNG MỞ", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 10, 11), tbl_head, head_line, "LOẠI KHÓA\n(CHỈ KHOAN\nLỖ KHÓA)", bold_font(8.0), Color32::WHITE, egui::Align::Center, false);

                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 11, 15), tbl_head, head_line, "QUY CÁCH VẬT TƯ SẢN XUẤT", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 11, 12), tbl_head, head_line, "Khổ tấm\nHinoki", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 12, 13), tbl_head, head_line, "Loại\nkhung bao", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 13, 14), tbl_head, head_line, "Khung dài\n+30mm", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 14, 15), tbl_head, head_line, "Khung\nngắn", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                    }

                                    // R14+ Data Rows (minimum 10 rows, click row to edit in Card B)
                                    let count = state.draft.items.len();
                                    let visual_rows = count.max(10);
                                    for idx in 0..visual_rows {
                                        let row_h = 36.0_f32;
                                        let row_sense = if state.is_editing {
                                            egui::Sense::click()
                                        } else {
                                            egui::Sense::hover()
                                        };
                                        let (row_rect, row_resp) = ui.allocate_exact_size(
                                            egui::vec2(sheet_w, row_h),
                                            row_sense,
                                        );
                                        if state.is_editing && row_resp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if state.is_editing && row_resp.clicked() {
                                            if idx < count {
                                                clicked_edit_row = Some(idx);
                                            } else {
                                                clicked_blank_row = true;
                                            }
                                        }

                                        let is_sel = state.is_editing
                                            && state.editing_row_idx == Some(idx)
                                            && idx < count;
                                        let door_bg = if idx == 0 { hl_door } else { alt_door };
                                        let row_bg = if is_sel {
                                            Color32::from_rgb(0xEF, 0xF6, 0xFF)
                                        } else if state.is_editing && row_resp.hovered() {
                                            Color32::from_rgb(0xF0, 0xF7, 0xFF)
                                        } else {
                                            Color32::WHITE
                                        };
                                        let p = ui.painter();
                                        let x0 = row_rect.left();
                                        let y = row_rect.top();

                                        if let Some(it) = state.draft.items.get(idx) {
                                            let door_font = if idx == 0 {
                                                bold_font(10.5)
                                            } else {
                                                egui::FontId::proportional(10.5)
                                            };
                                            let stt_txt = (idx + 1).to_string();
                                            let open_w_s = fmt_comma(it.opening_w);
                                            let open_h_s = fmt_comma(it.opening_h);
                                            let wall_t_s = fmt_comma(it.wall_thick);
                                            let leaf_w_s = if it.opening_w > 0.0 { fmt_comma(it.leaf_w) } else { String::new() };
                                            let leaf_h_s = if it.opening_h > 0.0 { fmt_comma(it.leaf_h) } else { String::new() };
                                            let qty_s = if it.qty == 0.0 {
                                                "0".to_string()
                                            } else {
                                                fmt_comma(it.qty)
                                            };
                                            let dir_s = format_dir_display(&it.open_dir);
                                            let (fl_s, fl_bg, fl_fg) = if let Some(ov) = it.frame_long_override {
                                                let txt = if ov == 0.0 { "0".to_string() } else { fmt_comma(ov) };
                                                (txt, ov_bg, ov_fg)
                                            } else {
                                                let txt = if it.opening_h > 0.0 { fmt_comma(it.frame_long) } else { String::new() };
                                                (txt, row_bg, txt_ink)
                                            };
                                            let (fs_s, fs_bg, fs_fg) = if let Some(ov) = it.frame_short_override {
                                                let txt = if ov == 0.0 { "0".to_string() } else { fmt_comma(ov) };
                                                (txt, ov_bg, ov_fg)
                                            } else {
                                                let txt = if it.opening_w > 0.0 { fmt_comma(it.frame_short) } else { String::new() };
                                                (txt, row_bg, txt_ink)
                                            };

                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 0, 1), row_bg, grid_line, &stt_txt, if is_sel { bold_font(10.5) } else { egui::FontId::proportional(10.0) }, if is_sel { Color32::from_rgb(0x1D, 0x4E, 0xD8) } else { txt_ink }, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 1, 2), door_bg, grid_line, it.door_code.trim(), door_font, txt_ink, egui::Align::LEFT, true);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 2, 3), row_bg, grid_line, &open_w_s, bold_font(14.0), txt_ink, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 3, 4), row_bg, grid_line, &open_h_s, bold_font(14.0), txt_ink, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 4, 5), row_bg, grid_line, &wall_t_s, bold_font(14.0), txt_ink, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 5, 6), row_bg, grid_line, &leaf_w_s, bold_font(14.0), txt_ink, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 6, 7), row_bg, grid_line, &leaf_h_s, bold_font(14.0), txt_ink, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 7, 8), row_bg, grid_line, it.color_code.trim(), bold_font(11.5), txt_ink, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 8, 9), row_bg, grid_line, &qty_s, bold_font(13.5), txt_ink, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 9, 10), row_bg, grid_line, &dir_s, bold_font(9.0), txt_ink, egui::Align::Center, true);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 10, 11), row_bg, grid_line, it.lock_type.trim(), bold_font(9.0), txt_red, egui::Align::Center, true);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 11, 12), row_bg, grid_line, &it.board_size, bold_font(10.0), txt_mat, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 12, 13), row_bg, grid_line, &it.frame_type, bold_font(10.0), txt_mat, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 13, 14), fl_bg, grid_line, &fl_s, bold_font(14.0), fl_fg, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 14, 15), fs_bg, grid_line, &fs_s, bold_font(14.0), fs_fg, egui::Align::Center, false);

                                            if is_sel {
                                                p.vline(
                                                    x0 + 1.5,
                                                    row_rect.top()..=row_rect.bottom(),
                                                    Stroke::new(3.0, Color32::from_rgb(0x25, 0x63, 0xEB)),
                                                );
                                            }
                                        } else {
                                            let stt_txt = (idx + 1).to_string();
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 0, 1), row_bg, grid_line, &stt_txt, egui::FontId::proportional(10.0), txt_ink, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 1, 2), door_bg, grid_line, "", egui::FontId::proportional(10.5), txt_ink, egui::Align::LEFT, false);
                                            for c in 2..15 {
                                                paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, c, c + 1), row_bg, grid_line, "", egui::FontId::proportional(10.5), txt_ink, egui::Align::Center, false);
                                            }
                                        }
                                    }

                                    // R27: Total Row (#F0F5F8)
                                    let (tot_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sheet_w, 24.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let p = ui.painter();
                                        let x0 = tot_rect.left();
                                        let y = tot_rect.top();
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 0, 8), lbl_bg, grid_line, "TỔNG CỘNG", bold_font(10.5), txt_ink, egui::Align::RIGHT, false);
                                        let tot_s = if total_qty > 0.0 { fmt_comma(total_qty) } else { "0".into() };
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 8, 9), lbl_bg, grid_line, &tot_s, bold_font(13.5), txt_navy, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 9, 15), lbl_bg, grid_line, "", bold_font(10.5), txt_ink, egui::Align::LEFT, false);
                                    }
                                    let main_bot = tot_rect.bottom();
                                    ui.painter().rect_stroke(
                                        egui::Rect::from_min_max(
                                            main_top,
                                            egui::pos2(main_top.x + sheet_w, main_bot),
                                        ),
                                        CornerRadius::ZERO,
                                        Stroke::new(1.5, navy_banner),
                                        egui::StrokeKind::Outside,
                                    );

                                    // R28: Clean Borderless White Spacer
                                    ui.add_space(10.0);

                                    // R29-R31: Section IV
                                    let (sec4_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sheet_w, 56.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let p = ui.painter();
                                        let x0 = sec4_rect.left();
                                        let y = sec4_rect.top();
                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y, 22.0, &col_x, 0, 15),
                                            sec_bar,
                                            navy_banner,
                                            "IV. KHÔNG GIAN BẢN VẼ KỸ THUẬT & MẶT CẮT CHI TIẾT (BẢN VẼ SẢN XUẤT)",
                                            bold_font(10.5),
                                            Color32::WHITE,
                                            egui::Align::LEFT,
                                            false,
                                        );
                                        let draw_txt = if state.draft.drawing_note.trim().is_empty() {
                                            format!(
                                                "Xem file bản vẽ kỹ thuật chi tiết đính kèm (Bản vẽ bóc tách kết cấu cánh, khung bao, nẹp và vị trí tim khóa - Mã ĐH: {})",
                                                state.draft.order_code.trim()
                                            )
                                        } else {
                                            state.draft.drawing_note.trim().to_string()
                                        };
                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y + 22.0, 34.0, &col_x, 0, 15),
                                            sub_bg,
                                            grid_line,
                                            &draw_txt,
                                            egui::FontId::proportional(10.5),
                                            txt_draw,
                                            egui::Align::Center,
                                            true,
                                        );
                                        p.rect_stroke(
                                            sec4_rect,
                                            CornerRadius::ZERO,
                                            Stroke::new(1.5, navy_banner),
                                            egui::StrokeKind::Outside,
                                        );
                                    }

                                    // R32: Clean Borderless White Spacer
                                    ui.add_space(10.0);

                                    // R33-R37: Signatures Boxed Table (22 + 20 + 36 + 24 + 22 = 124)
                                    let (sig_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sheet_w, 124.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let p = ui.painter();
                                        let x0 = sig_rect.left();
                                        let mut y = sig_rect.top();
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 0, 4), tbl_head, navy_banner, "LẬP BIỂU (PREPARED BY)", bold_font(10.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 4, 9), tbl_head, navy_banner, "BỘ PHẬN SẢN XUẤT (PRODUCTION DEPT)", bold_font(10.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 9, 15), tbl_head, navy_banner, "PHÊ DUYỆT (APPROVED BY)", bold_font(10.0), Color32::WHITE, egui::Align::Center, false);
                                        y += 22.0;

                                        paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 0, 4), sub_bg, grid_line, "(Ký, ghi rõ họ tên)", egui::FontId::proportional(9.5), txt_sig_sub, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 4, 9), sub_bg, grid_line, "(Ký, ghi rõ họ tên)", egui::FontId::proportional(9.5), txt_sig_sub, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 9, 15), sub_bg, grid_line, "(Ký, đóng dấu phê duyệt)", egui::FontId::proportional(9.5), txt_sig_sub, egui::Align::Center, false);
                                        y += 20.0;

                                        paint_sheet_cell(p, span_rect(x0, y, 36.0, &col_x, 0, 4), Color32::WHITE, grid_line, "", egui::FontId::proportional(9.5), txt_ink, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 36.0, &col_x, 4, 9), Color32::WHITE, grid_line, "", egui::FontId::proportional(9.5), txt_ink, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 36.0, &col_x, 9, 15), Color32::WHITE, grid_line, "", egui::FontId::proportional(9.5), txt_ink, egui::Align::Center, false);
                                        y += 36.0;

                                        let prep = if state.draft.prepared_by.trim().is_empty() { "Người lập biểu" } else { state.draft.prepared_by.trim() };
                                        let prod = if state.draft.production_by.trim().is_empty() { "Bộ phận sản xuất" } else { state.draft.production_by.trim() };
                                        let appr = if state.draft.approved_by.trim().is_empty() { "Tổng Giám đốc - LU KUO CHANG" } else { state.draft.approved_by.trim() };
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 0, 4), lbl_bg, grid_line, prep, bold_font(10.5), txt_sig_name, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 4, 9), lbl_bg, grid_line, prod, bold_font(10.5), txt_sig_name, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 9, 15), lbl_bg, grid_line, appr, bold_font(10.5), txt_sig_name, egui::Align::Center, false);
                                        y += 24.0;

                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y, 22.0, &col_x, 0, 15),
                                            sub_bg,
                                            grid_line,
                                            "Đơn đặt hàng và yêu cầu sản xuất nội bộ đã đối chiếu kỹ thuật. Bộ phận sản xuất cam kết gia công đúng tiêu chuẩn và chất lượng xuất xưởng.",
                                            egui::FontId::proportional(9.5),
                                            txt_sig_sub,
                                            egui::Align::Center,
                                            false,
                                        );
                                        p.rect_stroke(
                                            sig_rect,
                                            CornerRadius::ZERO,
                                            Stroke::new(1.5, navy_banner),
                                            egui::StrokeKind::Outside,
                                        );
                                    }
                                });

                            if let Some(ei) = clicked_edit_row {
                                state.select_row_for_edit(ei);
                            } else if clicked_blank_row {
                                state.reset_row_editor();
                            }
                        });
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_order_roundtrip_and_total() {
        let mut ord = CloudOrder {
            id: 1,
            order_code: "CH-20261208-001".into(),
            project_name: "Chung cư Sunrise".into(),
            customer_name: "Anh Minh".into(),
            customer_phone: "0909123456".into(),
            customer_address: "Quận 7, TP.HCM".into(),
            note: String::new(),
            total_amount: 0.0,
            status: "new".into(),
            created_by_account: "admin".into(),
            created_at: String::new(),
            updated_at: String::new(),
            items: vec![
                CloudOrderItem {
                    stt: 99,
                    door_code: "CUA-01".into(),
                    qty: 2.0,
                    unit: "Bộ".into(),
                    line_total: 4_500_000.0,
                    ..Default::default()
                },
                CloudOrderItem {
                    stt: 88,
                    door_code: "CUA-02".into(),
                    qty: 1.0,
                    unit: "Cánh".into(),
                    line_total: 1_800_000.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        ord.recompute_totals();
        assert_eq!(ord.items[0].stt, 1);
        assert_eq!(ord.items[1].stt, 2);
        assert!((ord.total_amount - 6_300_000.0).abs() < 1e-6);

        let json = serde_json::to_string(&ord).unwrap();
        let back: CloudOrder = serde_json::from_str(&json).unwrap();
        assert_eq!(back, ord);
    }

    #[test]
    fn composite_factory_formulas_value_zero_and_override() {
        // Case 1: R14 factory template (790 x 2220, F=200) -> G=714, H=2176, Khổ 725, Khung 202, O=2243, P=776
        // Case 2: R23 + override=0 (900 x 2200, F=100, O_ov=2220, P_ov=0) -> G=824, H=2156, Khổ 840, Khung 100, O=2220, P=0
        // Case 3: Value = 0 (0 x 0, F=0) -> G=0, H=0, board="", frame="", O=0, P=0
        let mut ord = CloudOrder {
            order_code: "054/11/2026/CHINHUEI-HSH".into(),
            customer_name: "Khách Test".into(),
            items: vec![
                CloudOrderItem {
                    door_code: "Cửa phẳng".into(),
                    opening_w: 790.0,
                    opening_h: 2220.0,
                    wall_thick: 200.0,
                    color_code: "W20(CH07)".into(),
                    qty: 1.0,
                    ..Default::default()
                },
                CloudOrderItem {
                    door_code: "Cửa vòm phẳng".into(),
                    opening_w: 900.0,
                    opening_h: 2200.0,
                    wall_thick: 100.0,
                    color_code: "W43(CH13)".into(),
                    qty: 1.0,
                    frame_long_override: Some(2220.0),
                    frame_short_override: Some(0.0),
                    ..Default::default()
                },
                CloudOrderItem {
                    door_code: "Cửa hút huỳnh".into(),
                    opening_w: 0.0,
                    opening_h: 0.0,
                    wall_thick: 0.0,
                    qty: 1.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        ord.recompute_totals();

        let i0 = &ord.items[0];
        assert_eq!(i0.leaf_w, 714.0);
        assert_eq!(i0.leaf_h, 2176.0);
        assert_eq!(i0.board_size, "Khổ 725");
        assert_eq!(i0.frame_type, "Khung 202");
        assert_eq!(i0.frame_long, 2243.0);
        assert_eq!(i0.frame_short, 776.0);
        assert_eq!(frame_depth_from_wall(i0.wall_thick), Some(202.0));

        let i1 = &ord.items[1];
        assert_eq!(i1.leaf_w, 824.0);
        assert_eq!(i1.leaf_h, 2156.0);
        assert_eq!(i1.board_size, "Khổ 840");
        assert_eq!(i1.frame_type, "Khung 100");
        assert_eq!(i1.frame_long, 2220.0);
        assert_eq!(i1.frame_short, 0.0);

        let i2 = &ord.items[2];
        assert_eq!(i2.leaf_w, 0.0);
        assert_eq!(i2.leaf_h, 0.0);
        assert_eq!(i2.board_size, "");
        assert_eq!(i2.frame_type, "");
        assert_eq!(i2.frame_long, 0.0);
        assert_eq!(i2.frame_short, 0.0);
        assert_eq!(frame_depth_from_wall(i2.wall_thick), None);

        // Zero-value tech params must NOT fall back to 27/7/10/4/4
        let zero_json = r#"{"order_code":"Z-1","customer_name":"Zero","frame_thick":0,"tech_gap":0,"floor_gap":0,"hinge_gap":0,"lock_gap":0,"items":[{"door_code":"Cửa phẳng","opening_w":800,"opening_h":2100,"wall_thick":120,"qty":1}]}"#;
        let mut z_ord: CloudOrder = serde_json::from_str(zero_json).unwrap();
        z_ord.recompute_totals();
        assert_eq!(z_ord.frame_thick, 0.0);
        assert_eq!(z_ord.items[0].leaf_w, 800.0);
        assert_eq!(z_ord.items[0].leaf_h, 2100.0);
        assert_eq!(z_ord.items[0].frame_long, 2130.0);
        assert_eq!(z_ord.items[0].frame_short, 800.0);

        // Pre-M004 legacy JSON without new columns must deserialize cleanly and fallback dims from note
        let legacy_json = r#"{"id":9,"order_code":"CH-OLD","project_name":"P","customer_name":"C","items":[{"door_code":"CH-PHANG-01","qty":2,"unit":"Bộ","line_total":4500000,"note":"900×2200 mm · Màu CH-W01"}]}"#;
        let leg: CloudOrder = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(leg.frame_thick, 27.0);
        assert_eq!(resolve_item_production_dims(&leg, &leg.items[0]), Some((900.0, 2200.0)));
        assert_eq!(resolve_item_nesting_material(&leg, &leg.items[0]), "CH-W01");
    }

    #[test]
    fn xlsx_builder_produces_valid_zip_header() {
        let mut ord = CloudOrder {
            order_code: "054/11/2026/CHINHUEI-HSH".into(),
            customer_name: "Anh Minh".into(),
            order_date: "09/12/2026".into(),
            delivery_date: "14/12/2026".into(),
            wall_thickness_note: "100-205mm".into(),
            frame_type_note: "Khung 100/202".into(),
            items: vec![
                CloudOrderItem {
                    door_code: "Cửa phẳng".into(),
                    opening_w: 790.0,
                    opening_h: 2220.0,
                    wall_thick: 200.0,
                    color_code: "W20(CH07)".into(),
                    qty: 1.0,
                    open_dir: "LỀ BÊN TAY PHẢI".into(),
                    lock_type: "Khóa tay gạt".into(),
                    ..Default::default()
                },
                CloudOrderItem {
                    door_code: "Cửa vòm phẳng".into(),
                    opening_w: 900.0,
                    opening_h: 2200.0,
                    wall_thick: 100.0,
                    color_code: "W43(CH13)".into(),
                    qty: 2.0,
                    open_dir: "PHẢI VÀO".into(),
                    frame_long_override: Some(2220.0),
                    frame_short_override: Some(0.0),
                    ..Default::default()
                },
                CloudOrderItem {
                    door_code: "Cửa hút huỳnh".into(),
                    opening_w: 0.0,
                    opening_h: 0.0,
                    wall_thick: 0.0,
                    qty: 1.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        ord.recompute_totals();
        let bytes = order_xlsx::build_composite_order_xlsx(&ord);
        assert!(bytes.starts_with(b"PK\x03\x04"));
        assert!(bytes.len() > 2000);
        if let Ok(out_path) = std::env::var("CHINHUEI_TEST_XLSX_OUT") {
            std::fs::write(&out_path, &bytes).unwrap();
        }
    }

    #[test]
    fn format_vnd_formats_thousands() {
        assert_eq!(format_vnd(0.0), "0 đ");
        assert_eq!(format_vnd(4_500_000.0), "4.500.000 đ");
    }

    #[test]
    fn parse_dimensions_from_note_handles_unicode_ascii_and_zero() {
        assert_eq!(
            parse_dimensions_from_note("900×2200 mm · Màu CH-W01 (Óc chó Bắc Mỹ)"),
            Some((900.0, 2200.0))
        );
        assert_eq!(
            parse_dimensions_from_note("850.5 x 2150 mm"),
            Some((850.5, 2150.0))
        );
        // Value = 0 must preserve disabled sizing without inventing fallback dims.
        assert_eq!(parse_dimensions_from_note("0×2200 mm · Màu CH-W01"), None);
        assert_eq!(parse_dimensions_from_note("Màu CH-S01"), None);
    }

    #[test]
    fn parse_material_from_note_extracts_color_or_defaults() {
        assert_eq!(
            parse_material_from_note("900×2200 mm · Màu CH-W01 (Óc chó Bắc Mỹ) | Khóa từ"),
            "CH-W01 (Óc chó Bắc Mỹ)"
        );
        assert_eq!(parse_material_from_note("900×2200 mm"), "Composite");
    }

    #[test]
    fn find_template_index_matches_exact_prefix_and_category() {
        let templates = mn_door_model::default_templates();
        assert_eq!(
            find_template_index_for_door_code(&templates, "CH-PHANG-01"),
            Some(0)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "CH-SOICHI-02"),
            Some(1)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "CH-VOM-02"),
            Some(2)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cánh Composite Phẳng (Khung 100)"),
            Some(0)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cửa phẳng"),
            Some(0)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cửa phẳng nẹp kim loại 1 sọc"),
            Some(1)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cửa vòm phẳng"),
            Some(2)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "UNKNOWN-999"),
            None
        );
    }

    #[test]
    fn catalogue_2027_models_and_colors_sync() {
        assert_eq!(FACTORY_DOOR_PRODUCTS.len(), 17);
        assert_eq!(FACTORY_COLOR_SWATCHES.len(), 14);
        for c in 5..=15 {
            let prefix = format!("CH{c:02} - W");
            assert!(
                FACTORY_COLOR_SWATCHES.iter().any(|(code, _)| code.starts_with(&prefix)),
                "Missing Hinoki 2027 color {prefix}"
            );
        }
        let templates = mn_door_model::default_templates();
        for prod in FACTORY_DOOR_PRODUCTS {
            let matched = find_template_index_for_door_code(&templates, prod);
            assert!(matched.is_some(), "Unmatched catalogue model: {prod}");
        }
        assert_eq!(find_template_index_for_door_code(&templates, "Cửa phẳng"), Some(0));
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cửa nẹp kim loại 3 sọc (1 dọc 2 ngang)"),
            Some(1)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cửa phẳng hút huỳnh (Huỳnh cổ điển 6 ô)"),
            Some(1)
        );
        assert_eq!(find_template_index_for_door_code(&templates, "Cửa vòm cung"), Some(2));
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cửa phẳng ô kính dài (150×1650)"),
            Some(2)
        );
    }

    #[test]
    fn fmt_comma_and_parse_comma_num_preserve_zero() {
        assert_eq!(fmt_comma(2220.0), "2,220");
        assert_eq!(fmt_comma(0.0), "");
        assert_eq!(parse_comma_num("2,220"), Some(2220.0));
        assert_eq!(parse_comma_num("0"), Some(0.0));
        assert_eq!(parse_comma_num(""), Some(0.0));
    }

    #[test]
    fn compute_sheet_col_x_exact_sum_and_proportions() {
        let xs = compute_sheet_col_x(1400.0);
        assert_eq!(xs[0], 0.0);
        assert_eq!(xs[15], 1400.0);
        for i in 0..15 {
            assert!(xs[i + 1] > xs[i], "Column {i} width must be > 0");
        }
    }

    #[test]
    fn default_order_state_starts_view_only() {
        let state = CloudOrderState::new();
        assert!(!state.is_editing);
    }

    #[test]
    fn orders_pane_layout_roundtrip_and_clamp() {
        let bad = OrdersPaneLayout {
            left_pane_width: 50.0,
            left_pane_collapsed: true,
        }
        .clamped();
        assert_eq!(bad.left_pane_width, MIN_LEFT_PANE_W);
        assert!(bad.left_pane_collapsed);

        let too_wide = OrdersPaneLayout {
            left_pane_width: 900.0,
            left_pane_collapsed: false,
        }
        .clamped();
        assert_eq!(too_wide.left_pane_width, MAX_LEFT_PANE_W);

        let nan = OrdersPaneLayout {
            left_pane_width: f32::NAN,
            left_pane_collapsed: false,
        }
        .clamped();
        assert_eq!(nan.left_pane_width, DEFAULT_LEFT_PANE_W);

        let custom = OrdersPaneLayout {
            left_pane_width: 215.0,
            left_pane_collapsed: false,
        };
        let raw = serde_json::to_string(&custom).unwrap();
        let back = serde_json::from_str::<OrdersPaneLayout>(&raw).unwrap().clamped();
        assert_eq!(back, custom);
    }
}
