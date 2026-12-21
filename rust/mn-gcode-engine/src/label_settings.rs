//! Label template definitions & strictly READ-ONLY import from `mn_gcode.json`.

#![forbid(unsafe_code)]

use crate::settings::public_mn_gcode_settings_path;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;

fn default_font_arial() -> String {
    "Arial".into()
}
fn default_dim_type() -> String {
    "both_edges".into()
}
fn default_hole_offset() -> f64 {
    8.0
}
fn default_edge_dist() -> f64 {
    1.2
}
fn default_edge_size() -> f64 {
    7.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelLine {
    pub id: String,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelBoxShape {
    #[serde(default)]
    pub code_type: String,
    pub width: f64,
    pub height: f64,
    pub x: f64,
    pub y: f64,
    pub rotate: f64,
    pub visible: bool,
    pub center_in_region: bool,
}

impl LabelBoxShape {
    pub fn default_sheet() -> Self {
        Self {
            code_type: String::new(),
            width: 10.0,
            height: 26.5,
            x: 38.5,
            y: 1.5,
            rotate: -90.0,
            visible: true,
            center_in_region: false,
        }
    }

    pub fn default_part() -> Self {
        Self {
            code_type: String::new(),
            width: 14.0,
            height: 28.0,
            x: 34.0,
            y: 15.5,
            rotate: -90.0,
            visible: true,
            center_in_region: true,
        }
    }

    pub fn default_qr() -> Self {
        Self {
            code_type: "qr".into(),
            width: 12.0,
            height: 12.0,
            x: 26.0,
            y: 44.0,
            rotate: 0.0,
            visible: false,
            center_in_region: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelFieldItem {
    pub key: String,
    pub label: String,
    pub text: String,
    pub size: f64,
    pub x: f64,
    pub y: f64,
    pub rotate: f64,
    pub visible: bool,
    pub bold: bool,
    pub black_box: bool,
    pub center_in_region: bool,
    #[serde(default)]
    pub only_number: bool,
    #[serde(default)]
    pub show_thickness: bool,
    #[serde(default)]
    pub two_lines: bool,
    #[serde(default)]
    pub wrap_chars: usize,
    #[serde(default = "default_dim_type")]
    pub dim_type: String,
    #[serde(default = "default_hole_offset")]
    pub hole_offset: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelTemplateConfig {
    pub id: String,
    pub name: String,
    #[serde(default = "default_font_arial")]
    pub font: String,
    pub width: f64,
    pub height: f64,
    pub border_offset: f64,
    pub rotate_print_90: bool,
    #[serde(default)]
    pub is_default: bool,
    pub coordinate_origin: String,
    pub create_sub_label: bool,
    pub sub_width: f64,
    pub sub_height: f64,
    pub show_sheet_mini: bool,
    pub show_part_mini: bool,
    pub show_qr: bool,
    pub qr_content: String,
    pub show_edge_banding: bool,
    #[serde(default = "LabelBoxShape::default_sheet")]
    pub sheet_shape: LabelBoxShape,
    #[serde(default = "LabelBoxShape::default_part")]
    pub part_shape: LabelBoxShape,
    #[serde(default = "LabelBoxShape::default_qr")]
    pub qr_shape: LabelBoxShape,
    #[serde(default = "default_edge_dist")]
    pub edge_distance: f64,
    #[serde(default = "default_edge_size")]
    pub edge_size: f64,
    pub lines: Vec<LabelLine>,
    #[serde(default)]
    pub sub_lines: Vec<LabelLine>,
    pub fields: Vec<LabelFieldItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelSettingsStore {
    pub active_template_id: String,
    pub prefix: String,
    pub start_number: usize,
    pub show_size: bool,
    pub company_name: String,
    pub project_name: String,
    pub templates: Vec<LabelTemplateConfig>,
}

pub const SAMPLE_STICKER_FIELD_KEYS: [&str; 9] = [
    "order_header",
    "seq_badge",
    "customer_name",
    "door_code",
    "unit_code",
    "wing_dims",
    "color_code",
    "open_dir",
    "lock_type",
];

#[allow(clippy::too_many_arguments)]
fn make_field(
    key: &str,
    label: &str,
    text: &str,
    size: f64,
    x: f64,
    y: f64,
    visible: bool,
    bold: bool,
    black_box: bool,
    center: bool,
) -> LabelFieldItem {
    LabelFieldItem {
        key: key.into(),
        label: label.into(),
        text: text.into(),
        size,
        x,
        y,
        rotate: 0.0,
        visible,
        bold,
        black_box,
        center_in_region: center,
        only_number: false,
        show_thickness: false,
        two_lines: false,
        wrap_chars: 0,
        dim_type: default_dim_type(),
        hole_offset: default_hole_offset(),
    }
}

fn default_fields_for_square(size_mm: f64) -> Vec<LabelFieldItem> {
    let k = size_mm / 80.0;
    let sc = |v: f64| ((v * k) * 10.0).round() / 10.0;
    let fz = |v: f64| ((v * (1.0 + (k - 1.0) * 0.65)) * 10.0).round() / 10.0;
    let mut unit_code = make_field(
        "unit_code",
        "Mã Định Danh",
        "CH-20261210-088-D01-01",
        fz(7.2),
        sc(4.5),
        sc(11.0),
        true,
        true,
        false,
        false,
    );
    unit_code.wrap_chars = 18;
    vec![
        make_field(
            "order_header",
            "Tiêu đề & Mã đơn",
            "CHIN HUEI · #CH-20261210-088",
            fz(8.8),
            sc(3.5),
            sc(70.5),
            true,
            true,
            false,
            false,
        ),
        make_field(
            "seq_badge",
            "STT Cánh",
            "D01-01/03",
            fz(8.4),
            sc(59.5),
            sc(70.5),
            true,
            true,
            true,
            false,
        ),
        make_field(
            "customer_name",
            "Khách Hàng",
            "KH: Anh Minh (Biệt thự Q7)",
            fz(8.0),
            sc(3.5),
            sc(61.8),
            true,
            false,
            false,
            false,
        ),
        make_field(
            "door_code",
            "Mã Cửa",
            "CH-PHANG-02",
            fz(8.6),
            sc(54.0),
            sc(61.8),
            true,
            true,
            false,
            false,
        ),
        unit_code,
        make_field(
            "wing_dims",
            "KT Cánh",
            "830×2150mm",
            fz(9.0),
            sc(42.5),
            sc(47.0),
            true,
            true,
            false,
            false,
        ),
        make_field(
            "color_code",
            "Mã Màu",
            "W20 · Vân Gỗ",
            fz(9.0),
            sc(42.5),
            sc(34.0),
            true,
            true,
            false,
            false,
        ),
        make_field(
            "open_dir",
            "Hướng Mở",
            "Mở Trái",
            fz(9.0),
            sc(42.5),
            sc(21.0),
            true,
            true,
            false,
            false,
        ),
        make_field(
            "lock_type",
            "Loại Khóa",
            "Tay gạt điện tử",
            fz(9.0),
            sc(42.5),
            sc(8.0),
            true,
            true,
            false,
            false,
        ),
    ]
}

fn square_sample_lines(size_mm: f64) -> Vec<LabelLine> {
    let k = size_mm / 80.0;
    let sc = |v: f64| ((v * k) * 10.0).round() / 10.0;
    vec![
        LabelLine {
            id: "sq_h_hdr".into(),
            x1: sc(2.0),
            y1: sc(68.0),
            x2: sc(78.0),
            y2: sc(68.0),
        },
        LabelLine {
            id: "sq_h_subhdr".into(),
            x1: sc(2.0),
            y1: sc(59.0),
            x2: sc(78.0),
            y2: sc(59.0),
        },
        LabelLine {
            id: "sq_spec_d1".into(),
            x1: sc(42.0),
            y1: sc(45.0),
            x2: sc(76.0),
            y2: sc(45.0),
        },
        LabelLine {
            id: "sq_spec_d2".into(),
            x1: sc(42.0),
            y1: sc(32.0),
            x2: sc(76.0),
            y2: sc(32.0),
        },
        LabelLine {
            id: "sq_spec_d3".into(),
            x1: sc(42.0),
            y1: sc(19.0),
            x2: sc(76.0),
            y2: sc(19.0),
        },
    ]
}

impl LabelTemplateConfig {
    pub fn preset_80x80() -> Self {
        Self {
            id: "label_preset_80x80".into(),
            name: "Tem QR 80×80".into(),
            font: "Arial".into(),
            width: 80.0,
            height: 80.0,
            border_offset: 2.0,
            rotate_print_90: false,
            is_default: true,
            coordinate_origin: "bottom_left".into(),
            create_sub_label: false,
            sub_width: 80.0,
            sub_height: 80.0,
            show_sheet_mini: false,
            show_part_mini: false,
            show_qr: true,
            qr_content: "{work_item_qr}".into(),
            show_edge_banding: false,
            sheet_shape: LabelBoxShape {
                visible: false,
                ..LabelBoxShape::default_sheet()
            },
            part_shape: LabelBoxShape {
                visible: false,
                ..LabelBoxShape::default_part()
            },
            qr_shape: LabelBoxShape {
                code_type: "qr".into(),
                width: 32.0,
                height: 32.0,
                x: 5.5,
                y: 18.5,
                rotate: 0.0,
                visible: true,
                center_in_region: false,
            },
            edge_distance: 0.0,
            edge_size: 7.0,
            lines: square_sample_lines(80.0),
            sub_lines: Vec::new(),
            fields: default_fields_for_square(80.0),
        }
    }

    pub fn preset_100x100() -> Self {
        Self {
            id: "label_preset_100x100".into(),
            name: "Tem QR 100×100".into(),
            font: "Arial".into(),
            width: 100.0,
            height: 100.0,
            border_offset: 2.5,
            rotate_print_90: false,
            is_default: false,
            coordinate_origin: "bottom_left".into(),
            create_sub_label: false,
            sub_width: 100.0,
            sub_height: 100.0,
            show_sheet_mini: false,
            show_part_mini: false,
            show_qr: true,
            qr_content: "{work_item_qr}".into(),
            show_edge_banding: false,
            sheet_shape: LabelBoxShape {
                visible: false,
                ..LabelBoxShape::default_sheet()
            },
            part_shape: LabelBoxShape {
                visible: false,
                ..LabelBoxShape::default_part()
            },
            qr_shape: LabelBoxShape {
                code_type: "qr".into(),
                width: 40.0,
                height: 40.0,
                x: 6.9,
                y: 23.1,
                rotate: 0.0,
                visible: true,
                center_in_region: false,
            },
            edge_distance: 0.0,
            edge_size: 8.0,
            lines: square_sample_lines(100.0),
            sub_lines: Vec::new(),
            fields: default_fields_for_square(100.0),
        }
    }

    pub fn field_mut(&mut self, key: &str) -> Option<&mut LabelFieldItem> {
        self.fields.iter_mut().find(|f| f.key == key)
    }

    pub fn field(&self, key: &str) -> Option<&LabelFieldItem> {
        self.fields.iter().find(|f| f.key == key)
    }
}

fn normalize_square_template(
    existing: Option<LabelTemplateConfig>,
    size_mm: f64,
) -> LabelTemplateConfig {
    let mut base = if size_mm >= 95.0 {
        LabelTemplateConfig::preset_100x100()
    } else {
        LabelTemplateConfig::preset_80x80()
    };
    let Some(mut tpl) = existing else {
        return base;
    };
    let has_sample_fields = tpl
        .fields
        .iter()
        .any(|f| SAMPLE_STICKER_FIELD_KEYS.contains(&f.key.as_str()));

    if has_sample_fields {
        let mut merged_fields = Vec::with_capacity(SAMPLE_STICKER_FIELD_KEYS.len());
        for key in SAMPLE_STICKER_FIELD_KEYS {
            if let Some(mut f) = tpl.fields.iter().find(|f| f.key == key).cloned() {
                f.label = human_label_for_key(key).to_string();
                merged_fields.push(f);
            } else if let Some(def) = base.fields.iter().find(|f| f.key == key).cloned() {
                merged_fields.push(def);
            }
        }
        tpl.id = base.id;
        if tpl.name.trim().is_empty() {
            tpl.name = base.name;
        }
        if tpl.font.trim().is_empty() {
            tpl.font = base.font;
        }
        tpl.width = size_mm;
        tpl.height = size_mm;
        tpl.sub_width = size_mm;
        tpl.sub_height = size_mm;
        tpl.border_offset = tpl.border_offset.max(0.0);
        tpl.create_sub_label = false;
        tpl.show_sheet_mini = false;
        tpl.show_part_mini = false;
        tpl.show_edge_banding = false;
        tpl.sheet_shape.visible = false;
        tpl.part_shape.visible = false;
        tpl.show_qr = tpl.qr_shape.visible;
        tpl.sub_lines.clear();
        tpl.fields = merged_fields;
        tpl
    } else {
        if !tpl.font.trim().is_empty() {
            base.font = tpl.font;
        }
        base.border_offset = tpl.border_offset.max(0.0);
        base.rotate_print_90 = tpl.rotate_print_90;
        base.is_default = tpl.is_default;
        let qr_trim = tpl.qr_content.trim();
        if !qr_trim.is_empty() && qr_trim != "{sheet_id}_{part_id}" {
            base.qr_content = tpl.qr_content;
        }
        base
    }
}

impl LabelSettingsStore {
    pub fn default_presets() -> Self {
        Self {
            active_template_id: "label_preset_80x80".into(),
            prefix: "CT".into(),
            start_number: 1,
            show_size: true,
            company_name: "CHIN HUEI PLASTIC".into(),
            project_name: "Đơn Hàng Cửa Composite".into(),
            templates: vec![
                LabelTemplateConfig::preset_80x80(),
                LabelTemplateConfig::preset_100x100(),
            ],
        }
    }

    pub fn ensure_square_qr_presets(&mut self) {
        let was_active_100 = self.active_template_id == "label_preset_100x100"
            || self.templates.iter().any(|t| {
                t.id == self.active_template_id
                    && (t.width - 100.0).abs() < 0.5
                    && (t.height - 100.0).abs() < 0.5
            });

        let mut existing_80: Option<LabelTemplateConfig> = None;
        let mut existing_100: Option<LabelTemplateConfig> = None;
        for t in std::mem::take(&mut self.templates) {
            if existing_80.is_none()
                && (t.width - 80.0).abs() < 0.5
                && (t.height - 80.0).abs() < 0.5
            {
                existing_80 = Some(t);
            } else if existing_100.is_none()
                && (t.width - 100.0).abs() < 0.5
                && (t.height - 100.0).abs() < 0.5
            {
                existing_100 = Some(t);
            }
        }

        let was_default_100 = existing_100.as_ref().is_some_and(|t| t.is_default)
            && !existing_80.as_ref().is_some_and(|t| t.is_default);

        let mut t80 = normalize_square_template(existing_80, 80.0);
        let mut t100 = normalize_square_template(existing_100, 100.0);
        t80.is_default = !was_default_100;
        t100.is_default = was_default_100;

        self.templates = vec![t80, t100];
        self.active_template_id = if was_active_100 {
            "label_preset_100x100".into()
        } else {
            "label_preset_80x80".into()
        };
    }

    pub fn ensure_non_empty(&mut self) {
        self.ensure_square_qr_presets();
    }

    pub fn active_index(&self) -> usize {
        self.templates
            .iter()
            .position(|t| t.id == self.active_template_id)
            .unwrap_or(0)
    }

    pub fn active_template(&self) -> &LabelTemplateConfig {
        let idx = self.active_index();
        &self.templates[idx]
    }

    pub fn active_template_mut(&mut self) -> &mut LabelTemplateConfig {
        self.ensure_non_empty();
        let idx = self.active_index();
        &mut self.templates[idx]
    }
}

fn val_f64(v: Option<&Value>, fallback: f64) -> f64 {
    let Some(v) = v else {
        return fallback;
    };
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(fallback),
        Value::String(s) => s
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .unwrap_or(fallback),
        _ => fallback,
    }
}

fn val_usize(v: Option<&Value>, fallback: usize) -> usize {
    let Some(v) = v else {
        return fallback;
    };
    match v {
        Value::Number(n) => n
            .as_u64()
            .and_then(|u| usize::try_from(u).ok())
            .unwrap_or(fallback),
        Value::String(s) => s.trim().parse::<usize>().unwrap_or(fallback),
        _ => fallback,
    }
}

fn val_bool(v: Option<&Value>, fallback: bool) -> bool {
    let Some(v) = v else {
        return fallback;
    };
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap_or(0.0).abs() > 1e-9,
        Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => true,
            "false" | "0" | "0.0" | "no" | "" => false,
            _ => fallback,
        },
        _ => fallback,
    }
}

fn val_str(v: Option<&Value>, fallback: &str) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => fallback.to_string(),
    }
}

fn human_label_for_key(key: &str) -> &'static str {
    match key {
        "order_header" => "Tiêu đề & Mã đơn",
        "seq_badge" => "STT Cánh",
        "customer_name" => "Khách Hàng",
        "door_code" => "Mã Cửa",
        "unit_code" => "Mã Định Danh",
        "wing_dims" => "KT Cánh",
        "color_code" => "Mã Màu",
        "open_dir" => "Hướng Mở",
        "lock_type" => "Loại Khóa",
        _ => "Trường Thông Tin",
    }
}

fn parse_lines(arr_opt: Option<&Value>) -> Vec<LabelLine> {
    let mut lines = Vec::new();
    if let Some(arr) = arr_opt.and_then(|x| x.as_array()) {
        for (li, lv) in arr.iter().enumerate() {
            if let Some(lo) = lv.as_object() {
                lines.push(LabelLine {
                    id: val_str(lo.get("id"), &format!("line_{li}")),
                    x1: val_f64(lo.get("x1"), 0.0),
                    y1: val_f64(lo.get("y1"), 0.0),
                    x2: val_f64(lo.get("x2"), 0.0),
                    y2: val_f64(lo.get("y2"), 0.0),
                });
            }
        }
    }
    lines
}

fn parse_box_shape(v: Option<&Value>, fallback: LabelBoxShape) -> LabelBoxShape {
    let Some(o) = v.and_then(|x| x.as_object()) else {
        return fallback;
    };
    LabelBoxShape {
        code_type: val_str(o.get("code_type"), &fallback.code_type),
        width: val_f64(o.get("width"), fallback.width).max(1.0),
        height: val_f64(o.get("height"), fallback.height).max(1.0),
        x: val_f64(o.get("x"), fallback.x),
        y: val_f64(o.get("y"), fallback.y),
        rotate: val_f64(o.get("rotate"), fallback.rotate),
        visible: val_bool(o.get("visible"), fallback.visible),
        center_in_region: val_bool(o.get("center_in_region"), fallback.center_in_region),
    }
}

fn parse_template_from_value(v: &Value, idx: usize) -> Option<LabelTemplateConfig> {
    let obj = v.as_object()?;
    let id = val_str(obj.get("id"), &format!("label_preset_{}", idx + 1));
    let name = val_str(obj.get("name"), &format!("Mẫu {}", idx + 1));
    let width = val_f64(obj.get("width"), 60.0).max(15.0);
    let height = val_f64(obj.get("height"), 40.0).max(15.0);
    let border_offset = val_f64(obj.get("border_offset"), 0.1).max(0.0);
    let rotate_print_90 = val_bool(obj.get("rotate_print_90"), false);
    let is_default = val_bool(obj.get("is_default"), idx == 0);
    let coordinate_origin = val_str(obj.get("coordinate_origin"), "bottom_left");
    let create_sub_label = val_bool(obj.get("create_sub_label"), false);
    let sub_width = val_f64(obj.get("sub_width"), width).max(10.0);
    let sub_height = val_f64(obj.get("sub_height"), height).max(10.0);

    let lines = parse_lines(obj.get("lines"));
    let sub_lines = parse_lines(obj.get("sub_lines"));

    let settings_map = obj.get("settings").and_then(|x| x.as_object());
    let font = settings_map
        .and_then(|m| m.get("general"))
        .and_then(|x| x.as_object())
        .map(|o| val_str(o.get("font"), "Arial"))
        .unwrap_or_else(|| "Arial".into());

    let sheet_shape = parse_box_shape(
        settings_map.and_then(|m| m.get("sheet")),
        LabelBoxShape::default_sheet(),
    );
    let part_shape = parse_box_shape(
        settings_map.and_then(|m| m.get("part")),
        LabelBoxShape::default_part(),
    );
    let qr_val = settings_map.and_then(|m| m.get("qr_code"));
    let qr_shape = parse_box_shape(qr_val, LabelBoxShape::default_qr());
    let qr_content = qr_val
        .and_then(|x| x.as_object())
        .map(|o| val_str(o.get("content"), "{sheet_id}_{part_id}"))
        .unwrap_or_else(|| "{sheet_id}_{part_id}".into());

    let edge_obj = settings_map
        .and_then(|m| m.get("edge_banding"))
        .and_then(|x| x.as_object());
    let show_edge_banding = edge_obj.is_some_and(|o| val_bool(o.get("visible"), true));
    let edge_distance = edge_obj
        .map(|o| val_f64(o.get("distance"), 1.2).max(0.0))
        .unwrap_or(1.2);
    let edge_size = edge_obj
        .map(|o| val_f64(o.get("size"), 7.0).max(1.0))
        .unwrap_or(7.0);

    let defaults = default_fields_for_square(width);
    let mut fields = Vec::new();
    for key in SAMPLE_STICKER_FIELD_KEYS {
        let def = defaults
            .iter()
            .find(|d| d.key == key)
            .cloned()
            .unwrap_or_else(|| make_field(key, human_label_for_key(key), "", 10.0, 2.0, 2.0, false, false, false, false));
        if let Some(fo) = settings_map.and_then(|sm| sm.get(key)).and_then(|x| x.as_object()) {
            fields.push(LabelFieldItem {
                key: key.to_string(),
                label: human_label_for_key(key).to_string(),
                text: val_str(fo.get("text"), &def.text),
                size: val_f64(fo.get("size"), def.size).max(4.0),
                x: val_f64(fo.get("x"), def.x),
                y: val_f64(fo.get("y"), def.y),
                rotate: val_f64(fo.get("rotate"), def.rotate),
                visible: val_bool(fo.get("visible"), def.visible),
                bold: val_bool(fo.get("bold"), def.bold),
                black_box: val_bool(fo.get("black_box"), def.black_box),
                center_in_region: val_bool(fo.get("center_in_region"), def.center_in_region),
                only_number: val_bool(fo.get("only_number"), def.only_number),
                show_thickness: val_bool(fo.get("show_thickness"), def.show_thickness),
                two_lines: val_bool(fo.get("two_lines"), def.two_lines),
                wrap_chars: val_usize(fo.get("wrap_chars"), def.wrap_chars),
                dim_type: val_str(fo.get("dim_type"), &def.dim_type),
                hole_offset: val_f64(fo.get("hole_offset"), def.hole_offset).max(1.0),
            });
        } else {
            fields.push(def);
        }
    }

    Some(LabelTemplateConfig {
        id,
        name,
        font,
        width,
        height,
        border_offset,
        rotate_print_90,
        is_default,
        coordinate_origin,
        create_sub_label,
        sub_width,
        sub_height,
        show_sheet_mini: sheet_shape.visible,
        show_part_mini: part_shape.visible,
        show_qr: qr_shape.visible,
        qr_content,
        show_edge_banding,
        sheet_shape,
        part_shape,
        qr_shape,
        edge_distance,
        edge_size,
        lines,
        sub_lines,
        fields,
    })
}

/// Strictly READ-ONLY import of label settings & presets from Public `mn_gcode.json`.
pub fn load_public_mn_gcode_labels() -> Option<LabelSettingsStore> {
    let path = public_mn_gcode_settings_path();
    let raw = fs::read_to_string(&path).ok()?;
    let clean = raw.trim_start_matches('\u{feff}');
    let root: Value = serde_json::from_str(clean).ok()?;
    let settings = root.get("settings")?.as_object()?;

    let raw_tpls = settings.get("label_templates_json")?;
    let tpls_val = match raw_tpls {
        Value::String(s) if !s.trim().is_empty() => serde_json::from_str::<Value>(s).ok()?,
        Value::Array(_) => raw_tpls.clone(),
        _ => return None,
    };
    let arr = tpls_val.as_array()?;
    let templates: Vec<LabelTemplateConfig> = arr
        .iter()
        .enumerate()
        .filter_map(|(i, v)| parse_template_from_value(v, i))
        .collect();
    if templates.is_empty() {
        return None;
    }

    let active_template_id = val_str(settings.get("active_label_template_id"), &templates[0].id);
    let prefix = val_str(settings.get("label_prefix"), "CT");
    let start_number = val_f64(settings.get("label_start"), 1.0).max(1.0).round() as usize;
    let show_size = val_bool(settings.get("label_show_size"), true);

    let mut store = LabelSettingsStore {
        active_template_id,
        prefix,
        start_number,
        show_size,
        company_name: "Mộc Nguyên CNC".into(),
        project_name: "Đơn Hàng Cửa Composite".into(),
        templates,
    };
    store.ensure_square_qr_presets();
    Some(store)
}

/// Expands QR label placeholders (`{sheet_id}`, `{part_id}`, `{part_name}`, `{dimensions}`,
/// `{order_code}`, `{work_item_qr}`) while preserving the default `{sheet_id}_{part_id}` format.
pub fn resolve_qr_content_placeholders(
    template: &str,
    sheet_id: &str,
    part_id: &str,
    part_name: &str,
    dimensions: &str,
    order_code: Option<&str>,
    work_item_qr: Option<&str>,
) -> String {
    let raw = if template.trim().is_empty() {
        "{sheet_id}_{part_id}"
    } else {
        template
    };
    raw.replace("{sheet_id}", sheet_id)
        .replace("{part_id}", part_id)
        .replace("{part_name}", part_name)
        .replace("{dimensions}", dimensions)
        .replace("{order_code}", order_code.unwrap_or(""))
        .replace("{work_item_qr}", work_item_qr.unwrap_or(""))
}

