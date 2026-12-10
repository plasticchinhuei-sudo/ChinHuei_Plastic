#![forbid(unsafe_code)]

use mn_door_model::{DoorTemplate, round1};
use mn_sql_protocol::workflow::{CHINHUEI_APP_ID_DESKTOP, CreateWorkItemRequest};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrderDoorLine {
    #[serde(default)]
    pub line_id: String,
    #[serde(default)]
    pub template_id: String,
    #[serde(default)]
    pub template_name: String,
    #[serde(default = "default_composite_material")]
    pub material: String,
    #[serde(default)]
    pub width_mm: f64,
    #[serde(default)]
    pub height_mm: f64,
    #[serde(default)]
    pub thickness_mm: f64,
    #[serde(default = "default_qty")]
    pub qty: usize,
    #[serde(default)]
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_snapshot: Option<DoorTemplate>,
}

fn default_composite_material() -> String {
    "Composite ChinHuei".to_string()
}

fn default_qty() -> usize {
    1
}

impl OrderDoorLine {
    pub fn from_door_template(line_id: String, tpl: &DoorTemplate, qty: usize) -> Self {
        Self {
            line_id,
            template_id: tpl.id.clone(),
            template_name: if tpl.name.trim().is_empty() {
                "Cửa Composite".into()
            } else {
                tpl.name.trim().to_string()
            },
            material: default_composite_material(),
            width_mm: round1(tpl.params.width),
            height_mm: round1(tpl.params.height),
            thickness_mm: round1(tpl.params.thickness),
            qty: qty.max(1),
            note: String::new(),
            template_snapshot: Some(tpl.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct OrderCncSummary {
    #[serde(default)]
    pub sheet_count: usize,
    #[serde(default)]
    pub door_piece_count: usize,
    #[serde(default)]
    pub nc_files: Vec<String>,
    #[serde(default)]
    pub exported_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChinHueiDoorOrderMeta {
    #[serde(default)]
    pub customer_name: String,
    #[serde(default)]
    pub customer_phone: String,
    #[serde(default)]
    pub project_address: String,
    #[serde(default)]
    pub delivery_date: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub doors: Vec<OrderDoorLine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cnc_summary: Option<OrderCncSummary>,
}

impl ChinHueiDoorOrderMeta {
    pub fn total_door_qty(&self) -> usize {
        self.doors.iter().map(|d| d.qty.max(1)).sum()
    }

    pub fn to_json_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| Value::Object(Default::default()))
    }
}

pub fn parse_order_meta(metadata_json: &Value) -> ChinHueiDoorOrderMeta {
    serde_json::from_value(metadata_json.clone()).unwrap_or_default()
}

pub fn build_create_work_item_request(
    code: impl Into<String>,
    title: impl Into<String>,
    workflow_id: Option<String>,
    external_ref: Option<String>,
    meta: &ChinHueiDoorOrderMeta,
) -> CreateWorkItemRequest {
    CreateWorkItemRequest {
        code: code.into().trim().to_string(),
        title: title.into().trim().to_string(),
        app_id: Some(CHINHUEI_APP_ID_DESKTOP.to_string()),
        workflow_id,
        external_ref,
        metadata_json: Some(meta.to_json_value()),
    }
}

pub fn build_qr_url(server_url: &str, qr_token: &str) -> String {
    let base = server_url.trim().trim_end_matches('/');
    let tok = qr_token.trim();
    if tok.is_empty() {
        return String::new();
    }
    if base.is_empty() {
        tok.to_string()
    } else {
        format!("{base}/?qr={tok}")
    }
}

/// Expands label QR template placeholders while preserving `{sheet_id}` and `{part_id}`.
pub fn expand_label_qr_template(
    template: &str,
    sheet_id: &str,
    part_id: &str,
    order_code: Option<&str>,
    work_item_qr: Option<&str>,
) -> String {
    let base = if template.trim().is_empty() {
        "{sheet_id}_{part_id}"
    } else {
        template
    };
    base.replace("{sheet_id}", sheet_id)
        .replace("{part_id}", part_id)
        .replace("{order_code}", order_code.unwrap_or(""))
        .replace("{work_item_qr}", work_item_qr.unwrap_or(""))
}
