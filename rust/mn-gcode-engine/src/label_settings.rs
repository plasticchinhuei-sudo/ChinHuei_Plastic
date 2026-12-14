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
        only_number: key == "sheet_id",
        show_thickness: false,
        two_lines: key == "part_dimensions",
        wrap_chars: 0,
        dim_type: default_dim_type(),
        hole_offset: default_hole_offset(),
    }
}

fn default_fields_for_60x40() -> Vec<LabelFieldItem> {
    vec![
        make_field("sheet_id", "ID Tấm", "9", 12.0, 5.0, 2.5, true, true, false, true),
        make_field("part_id", "ID Chi Tiết", "999", 12.0, 2.0, 6.5, true, true, true, true),
        make_field(
            "part_name",
            "Tên Chi Tiết",
            "Tên Chi Tiết",
            11.0,
            10.0,
            36.0,
            true,
            false,
            false,
            false,
        ),
        make_field("group_name", "Tên Nhóm", "Tên Nhóm", 10.0, 14.0, 43.5, true, false, false, false),
        make_field(
            "part_dimensions",
            "Kích Thước",
            "1000 x 1000",
            8.5,
            34.2,
            54.0,
            true,
            false,
            false,
            true,
        ),
        make_field(
            "company_name",
            "Vật Liệu",
            "Vật Liệu",
            10.0,
            35.0,
            3.0,
            false,
            false,
            false,
            false,
        ),
        make_field(
            "company",
            "Tên Công Ty",
            "Tên Công Ty",
            11.0,
            4.0,
            53.5,
            true,
            false,
            false,
            false,
        ),
        make_field(
            "project_name",
            "Tên Công Trình",
            "Tên Công Trình",
            11.0,
            4.0,
            49.0,
            true,
            false,
            false,
            false,
        ),
        make_field("room_name", "Tên Phòng", "Phòng Ngủ", 13.0, 34.0, 16.0, false, true, false, false),
        make_field(
            "sheet_thickness",
            "Độ Dày Tấm",
            "42mm",
            10.0,
            2.2,
            10.0,
            false,
            true,
            false,
            false,
        ),
        make_field("package_bundle", "Số Kiện", "K01", 14.0, 32.0, 1.3, false, true, false, false),
        make_field(
            "product_number",
            "Số Sản Phẩm",
            "SP01",
            14.0,
            20.0,
            1.3,
            false,
            true,
            false,
            false,
        ),
        make_field(
            "part_count",
            "Số Lượng chi tiết / sản phẩm",
            "1/1",
            14.0,
            26.0,
            1.3,
            false,
            true,
            false,
            false,
        ),
        make_field(
            "horizontal_holes",
            "Kích Thước Lỗ Ngang",
            "8",
            6.0,
            0.0,
            0.0,
            false,
            true,
            false,
            false,
        ),
    ]
}

fn default_fields_for_square(size_mm: f64) -> Vec<LabelFieldItem> {
    let k = size_mm / 80.0;
    let sc = |v: f64| ((v * k) * 10.0).round() / 10.0;
    let fz = |v: f64| ((v * (1.0 + (k - 1.0) * 0.65)) * 10.0).round() / 10.0;
    let mut part_dim = make_field(
        "part_dimensions",
        "Kích Thước",
        "800 × 2150 mm",
        fz(11.0),
        sc(27.0),
        sc(5.0),
        true,
        true,
        false,
        true,
    );
    part_dim.two_lines = false;
    vec![
        make_field("sheet_id", "ID Tấm", "1", fz(11.0), sc(9.0), sc(76.5), true, true, true, true),
        make_field("part_id", "ID Chi Tiết", "01", fz(11.0), sc(9.0), sc(69.5), true, true, true, true),
        make_field("part_name", "Tên Chi Tiết", "CH-PHANG-02", fz(11.5), sc(3.0), sc(14.5), true, true, false, false),
        make_field("group_name", "Tên Nhóm", "Màu: W20 · Mở Trái", fz(9.5), sc(42.0), sc(14.5), true, false, false, false),
        part_dim,
        make_field("company_name", "Vật Liệu", "Composite", fz(9.5), sc(44.0), sc(24.0), false, false, false, false),
        make_field("company", "Tên Công Ty", "CHIN HUEI PLASTIC", fz(12.0), sc(20.5), sc(74.0), true, true, false, false),
        make_field("project_name", "Tên Công Trình", "Đơn Hàng Cửa Composite", fz(10.0), sc(20.5), sc(68.0), true, false, false, false),
        make_field("room_name", "Tên Phòng", "Phòng Ngủ", fz(11.0), sc(44.0), sc(56.0), false, true, false, false),
        make_field("sheet_thickness", "Độ Dày Tấm", "42mm", fz(10.0), sc(44.0), sc(50.0), false, true, false, false),
        make_field("package_bundle", "Số Kiện", "K01", fz(11.0), sc(58.0), sc(61.0), false, true, false, false),
        make_field("product_number", "Số Sản Phẩm", "SP01", fz(11.0), sc(44.0), sc(61.0), false, true, false, false),
        make_field("part_count", "Số Lượng chi tiết / sản phẩm", "1/1", fz(11.5), sc(67.0), sc(5.0), true, true, false, true),
        make_field("horizontal_holes", "Kích Thước Lỗ Ngang", "8", fz(7.0), 0.0, 0.0, false, true, false, false),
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
            border_offset: 0.5,
            rotate_print_90: false,
            is_default: true,
            coordinate_origin: "bottom_left".into(),
            create_sub_label: false,
            sub_width: 80.0,
            sub_height: 80.0,
            show_sheet_mini: false,
            show_part_mini: true,
            show_qr: true,
            qr_content: "{work_item_qr}".into(),
            show_edge_banding: true,
            sheet_shape: LabelBoxShape {
                visible: false,
                ..LabelBoxShape::default_sheet()
            },
            part_shape: LabelBoxShape {
                code_type: String::new(),
                width: 24.0,
                height: 34.0,
                x: 48.0,
                y: 26.0,
                rotate: 0.0,
                visible: true,
                center_in_region: true,
            },
            qr_shape: LabelBoxShape {
                code_type: "qr".into(),
                width: 30.0,
                height: 30.0,
                x: 5.0,
                y: 28.0,
                rotate: 0.0,
                visible: true,
                center_in_region: true,
            },
            edge_distance: 1.2,
            edge_size: 7.0,
            lines: vec![
                LabelLine { id: "sq_h_top".into(), x1: 0.5, y1: 66.0, x2: 79.5, y2: 66.0 },
                LabelLine { id: "sq_h_hdr".into(), x1: 0.5, y1: 73.0, x2: 18.0, y2: 73.0 },
                LabelLine { id: "sq_v_hdr".into(), x1: 18.0, y1: 66.0, x2: 18.0, y2: 79.5 },
                LabelLine { id: "sq_v_mid".into(), x1: 40.0, y1: 20.0, x2: 40.0, y2: 66.0 },
                LabelLine { id: "sq_h_bot".into(), x1: 0.5, y1: 20.0, x2: 79.5, y2: 20.0 },
                LabelLine { id: "sq_h_sub".into(), x1: 0.5, y1: 10.0, x2: 79.5, y2: 10.0 },
                LabelLine { id: "sq_v_cnt".into(), x1: 54.0, y1: 0.5, x2: 54.0, y2: 10.0 },
            ],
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
            border_offset: 0.5,
            rotate_print_90: false,
            is_default: false,
            coordinate_origin: "bottom_left".into(),
            create_sub_label: false,
            sub_width: 100.0,
            sub_height: 100.0,
            show_sheet_mini: false,
            show_part_mini: true,
            show_qr: true,
            qr_content: "{work_item_qr}".into(),
            show_edge_banding: true,
            sheet_shape: LabelBoxShape {
                visible: false,
                ..LabelBoxShape::default_sheet()
            },
            part_shape: LabelBoxShape {
                code_type: String::new(),
                width: 30.0,
                height: 42.0,
                x: 60.0,
                y: 32.0,
                rotate: 0.0,
                visible: true,
                center_in_region: true,
            },
            qr_shape: LabelBoxShape {
                code_type: "qr".into(),
                width: 38.0,
                height: 38.0,
                x: 6.0,
                y: 34.0,
                rotate: 0.0,
                visible: true,
                center_in_region: true,
            },
            edge_distance: 1.5,
            edge_size: 8.0,
            lines: vec![
                LabelLine { id: "sq_h_top".into(), x1: 0.5, y1: 82.5, x2: 99.5, y2: 82.5 },
                LabelLine { id: "sq_h_hdr".into(), x1: 0.5, y1: 91.25, x2: 22.5, y2: 91.25 },
                LabelLine { id: "sq_v_hdr".into(), x1: 22.5, y1: 82.5, x2: 22.5, y2: 99.5 },
                LabelLine { id: "sq_v_mid".into(), x1: 50.0, y1: 25.0, x2: 50.0, y2: 82.5 },
                LabelLine { id: "sq_h_bot".into(), x1: 0.5, y1: 25.0, x2: 99.5, y2: 25.0 },
                LabelLine { id: "sq_h_sub".into(), x1: 0.5, y1: 12.5, x2: 99.5, y2: 12.5 },
                LabelLine { id: "sq_v_cnt".into(), x1: 67.5, y1: 0.5, x2: 67.5, y2: 12.5 },
            ],
            sub_lines: Vec::new(),
            fields: default_fields_for_square(100.0),
        }
    }

    pub fn preset_60x40() -> Self {
        Self {
            id: "label_preset_1".into(),
            name: "Mẫu 1".into(),
            font: "Arial".into(),
            width: 60.0,
            height: 40.0,
            border_offset: 0.1,
            rotate_print_90: true,
            is_default: true,
            coordinate_origin: "bottom_left".into(),
            create_sub_label: false,
            sub_width: 60.0,
            sub_height: 40.0,
            show_sheet_mini: true,
            show_part_mini: true,
            show_qr: false,
            qr_content: "{sheet_id}_{part_id}".into(),
            show_edge_banding: true,
            sheet_shape: LabelBoxShape::default_sheet(),
            part_shape: LabelBoxShape::default_part(),
            qr_shape: LabelBoxShape::default_qr(),
            edge_distance: 1.2,
            edge_size: 7.0,
            lines: vec![
                LabelLine {
                    id: "m1_h0".into(),
                    x1: 0.1,
                    y1: 6.35,
                    x2: 11.5,
                    y2: 6.35,
                },
                LabelLine {
                    id: "m1_s".into(),
                    x1: 11.5,
                    y1: 0.1,
                    x2: 11.5,
                    y2: 14.0,
                },
                LabelLine {
                    id: "m1_1".into(),
                    x1: 0.1,
                    y1: 14.0,
                    x2: 39.9,
                    y2: 14.0,
                },
                LabelLine {
                    id: "m1_5".into(),
                    x1: 0.1,
                    y1: 31.0,
                    x2: 39.9,
                    y2: 31.0,
                },
                LabelLine {
                    id: "m1_6".into(),
                    x1: 0.1,
                    y1: 42.0,
                    x2: 39.9,
                    y2: 42.0,
                },
                LabelLine {
                    id: "m1_7".into(),
                    x1: 0.1,
                    y1: 48.0,
                    x2: 39.9,
                    y2: 48.0,
                },
                LabelLine {
                    id: "m1_8".into(),
                    x1: 28.5,
                    y1: 48.0,
                    x2: 28.5,
                    y2: 59.9,
                },
            ],
            sub_lines: Vec::new(),
            fields: default_fields_for_60x40(),
        }
    }

    pub fn preset_70x50() -> Self {
        let mut t = Self::preset_60x40();
        t.id = "label_preset_2".into();
        t.name = "Mẫu 2".into();
        t.is_default = false;
        t.width = 70.0;
        t.height = 50.0;
        t.sub_width = 70.0;
        t.sub_height = 50.0;
        t.show_qr = true;
        t.qr_shape.visible = true;
        t.lines = vec![
            LabelLine {
                id: "l1".into(),
                x1: 13.0,
                y1: 0.5,
                x2: 13.0,
                y2: 16.0,
            },
            LabelLine {
                id: "l2".into(),
                x1: 0.5,
                y1: 16.0,
                x2: 69.5,
                y2: 16.0,
            },
            LabelLine {
                id: "l3".into(),
                x1: 0.5,
                y1: 38.0,
                x2: 69.5,
                y2: 38.0,
            },
            LabelLine {
                id: "l4".into(),
                x1: 34.0,
                y1: 38.0,
                x2: 34.0,
                y2: 49.5,
            },
        ];
        t
    }

    pub fn field_mut(&mut self, key: &str) -> Option<&mut LabelFieldItem> {
        self.fields.iter_mut().find(|f| f.key == key)
    }

    pub fn field(&self, key: &str) -> Option<&LabelFieldItem> {
        self.fields.iter().find(|f| f.key == key)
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
        let has_80 = self
            .templates
            .iter()
            .any(|t| (t.width - 80.0).abs() < 0.5 && (t.height - 80.0).abs() < 0.5);
        if !has_80 {
            self.templates.insert(0, LabelTemplateConfig::preset_80x80());
        }
        let has_100 = self
            .templates
            .iter()
            .any(|t| (t.width - 100.0).abs() < 0.5 && (t.height - 100.0).abs() < 0.5);
        if !has_100 {
            self.templates.push(LabelTemplateConfig::preset_100x100());
        }
        if self.active_template_id == "label_preset_1"
            && let Some(idx_80) = self
                .templates
                .iter()
                .position(|t| (t.width - 80.0).abs() < 0.5 && (t.height - 80.0).abs() < 0.5)
        {
            for t in &mut self.templates {
                t.is_default = false;
            }
            self.templates[idx_80].is_default = true;
            self.active_template_id = self.templates[idx_80].id.clone();
        }
        self.ensure_non_empty();
    }

    pub fn ensure_non_empty(&mut self) {
        if self.templates.is_empty() {
            self.templates.push(LabelTemplateConfig::preset_80x80());
        }
        for tpl in &mut self.templates {
            for def in default_fields_for_60x40() {
                if !tpl.fields.iter().any(|f| f.key == def.key) {
                    tpl.fields.push(def);
                }
            }
        }
        if !self
            .templates
            .iter()
            .any(|t| t.id == self.active_template_id)
        {
            self.active_template_id = self.templates[0].id.clone();
        }
        if !self.templates.iter().any(|t| t.is_default) {
            let idx = self.active_index();
            self.templates[idx].is_default = true;
        }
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
        "part_name" => "Tên Chi Tiết",
        "group_name" => "Tên Nhóm",
        "room_name" => "Tên Phòng",
        "company_name" => "Vật Liệu",
        "company" => "Tên Công Ty",
        "sheet_id" => "ID Tấm",
        "part_id" => "ID Chi Tiết",
        "part_dimensions" => "Kích Thước",
        "project_name" => "Tên Công Trình",
        "sheet_thickness" => "Độ Dày Tấm",
        "package_bundle" => "Số Kiện",
        "product_number" => "Số Sản Phẩm",
        "part_count" => "Số Lượng chi tiết / sản phẩm",
        "horizontal_holes" => "Kích Thước Lỗ Ngang",
        _ => "Trường Thông Tin",
    }
}

const KNOWN_TEXT_KEYS: [&str; 14] = [
    "part_name",
    "group_name",
    "room_name",
    "company_name",
    "company",
    "sheet_id",
    "part_id",
    "part_dimensions",
    "horizontal_holes",
    "package_bundle",
    "product_number",
    "part_count",
    "sheet_thickness",
    "project_name",
];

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

    let defaults = default_fields_for_60x40();
    let mut fields = Vec::new();
    for key in KNOWN_TEXT_KEYS {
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
    store.ensure_non_empty();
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

