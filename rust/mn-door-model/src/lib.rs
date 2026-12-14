//! Shared domain model, embedded 134-template library, Public SSOT storage,
//! and parametric formula application for `MN_Door`.

#![forbid(unsafe_code)]

use mn_formula_rs::port::{
    build_mn_layer_name_str, compute_arc_geometry_typed, eval_formula_map, fmt_job_depth_num,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

pub const BUNDLED_LIBRARY_JSON: &[u8] =
    include_bytes!("../assets/door_library.json");

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoorLibraryFile {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub generated_at: String,
    #[serde(default)]
    pub count: usize,
    #[serde(default)]
    pub templates: Vec<DoorTemplate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoorTemplate {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub params: DoorParams,
    #[serde(default)]
    pub variables: Vec<DoorVariable>,
    #[serde(default)]
    pub jobs: BTreeMap<String, JobConfig>,
    #[serde(default)]
    pub shapes: Vec<Shape>,
    #[serde(default)]
    pub guides: Vec<Guide>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub const DEFAULT_FRAME_WIDTH: f64 = 27.0;
pub const DEFAULT_TECH_GAP: f64 = 7.0;
pub const DEFAULT_FLOOR_GAP: f64 = 10.0;
pub const DEFAULT_HINGE_GAP: f64 = 4.0;
pub const DEFAULT_LOCK_GAP: f64 = 4.0;
pub const DEFAULT_GAP: f64 = 4.0;

fn de_f64_with<'de, D: Deserializer<'de>>(deserializer: D, def: f64) -> Result<f64, D::Error> {
    let opt = Option::<f64>::deserialize(deserializer)?;
    Ok(match opt {
        Some(v) if v.is_finite() => v,
        _ => def,
    })
}
fn de_f64_frame_width<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_with(d, DEFAULT_FRAME_WIDTH)
}
fn de_f64_gap<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_with(d, DEFAULT_GAP)
}
fn de_f64_tech_gap<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_with(d, DEFAULT_TECH_GAP)
}
fn de_f64_floor_gap<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_with(d, DEFAULT_FLOOR_GAP)
}
fn de_f64_hinge_gap<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_with(d, DEFAULT_HINGE_GAP)
}
fn de_f64_lock_gap<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_with(d, DEFAULT_LOCK_GAP)
}

fn sanitize_non_neg(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

/// SSOT Chin Huei factory opening -> leaf deductions:
/// `deduct_w = 2 * (frame_thick + tech_gap) + hinge_gap + lock_gap`
/// `deduct_h = frame_thick + tech_gap + floor_gap`
/// Value = 0 Rule: any parameter set to `0.0` contributes `0.0` (disabled).
pub fn chin_huei_opening_deductions(
    frame_thick: f64,
    tech_gap: f64,
    floor_gap: f64,
    hinge_gap: f64,
    lock_gap: f64,
) -> (f64, f64) {
    let dk = sanitize_non_neg(frame_thick);
    let tg = sanitize_non_neg(tech_gap);
    let fg = sanitize_non_neg(floor_gap);
    let hg = sanitize_non_neg(hinge_gap);
    let lg = sanitize_non_neg(lock_gap);
    (round1(2.0 * (dk + tg) + hg + lg), round1(dk + tg + fg))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoorParams {
    #[serde(default = "default_width")]
    pub width: f64,
    #[serde(default = "default_height")]
    pub height: f64,
    #[serde(default = "default_thickness")]
    pub thickness: f64,
    #[serde(default = "default_frame_depth")]
    pub frame_depth: f64,
    #[serde(default = "default_frame_width", deserialize_with = "de_f64_frame_width")]
    pub frame_width: f64,
    #[serde(default = "default_casing_width")]
    pub casing_width: f64,
    #[serde(default = "default_rebate_depth")]
    pub rebate_depth: f64,
    #[serde(default = "default_gap", deserialize_with = "de_f64_gap")]
    pub gap: f64,
    #[serde(default = "default_tech_gap", deserialize_with = "de_f64_tech_gap")]
    pub tech_gap: f64,
    #[serde(default = "default_floor_gap", deserialize_with = "de_f64_floor_gap")]
    pub floor_gap: f64,
    #[serde(default = "default_hinge_gap", deserialize_with = "de_f64_hinge_gap")]
    pub hinge_gap: f64,
    #[serde(default = "default_lock_gap", deserialize_with = "de_f64_lock_gap")]
    pub lock_gap: f64,
    #[serde(default = "default_door_type")]
    pub door_type: String,
    #[serde(default = "default_grain_dir")]
    pub grain_dir: String,
    #[serde(default)]
    pub note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark_lock_edge: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn default_width() -> f64 {
    906.0
}
fn default_height() -> f64 {
    2150.0
}
fn default_thickness() -> f64 {
    42.0
}
fn default_frame_depth() -> f64 {
    100.0
}
fn default_frame_width() -> f64 {
    DEFAULT_FRAME_WIDTH
}
fn default_casing_width() -> f64 {
    60.0
}
fn default_rebate_depth() -> f64 {
    15.0
}
fn default_gap() -> f64 {
    DEFAULT_GAP
}
fn default_tech_gap() -> f64 {
    DEFAULT_TECH_GAP
}
fn default_floor_gap() -> f64 {
    DEFAULT_FLOOR_GAP
}
fn default_hinge_gap() -> f64 {
    DEFAULT_HINGE_GAP
}
fn default_lock_gap() -> f64 {
    DEFAULT_LOCK_GAP
}
fn default_door_type() -> String {
    "composite_phang".into()
}
fn default_grain_dir() -> String {
    "doc".into()
}

impl Default for DoorParams {
    fn default() -> Self {
        Self {
            width: default_width(),
            height: default_height(),
            thickness: default_thickness(),
            frame_depth: default_frame_depth(),
            frame_width: default_frame_width(),
            casing_width: default_casing_width(),
            rebate_depth: default_rebate_depth(),
            gap: default_gap(),
            tech_gap: default_tech_gap(),
            floor_gap: default_floor_gap(),
            hinge_gap: default_hinge_gap(),
            lock_gap: default_lock_gap(),
            door_type: default_door_type(),
            grain_dir: default_grain_dir(),
            note: String::new(),
            mark_lock_edge: None,
            extra: Map::new(),
        }
    }
}

impl DoorParams {
    pub fn opening_deductions(&self) -> (f64, f64) {
        chin_huei_opening_deductions(
            self.frame_width,
            self.tech_gap,
            self.floor_gap,
            self.hinge_gap,
            self.lock_gap,
        )
    }

    pub fn opening_dims(&self) -> (f64, f64) {
        let (dw, dh) = self.opening_deductions();
        (
            round1(sanitize_non_neg(self.width) + dw),
            round1(sanitize_non_neg(self.height) + dh),
        )
    }

    /// Value = 0 Rule: explicit false, "0", or 0.0 disables the lock edge marker.
    pub fn mark_lock_edge_disabled(&self) -> bool {
        match &self.mark_lock_edge {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => !*b,
            Some(Value::Number(n)) => n.as_f64().is_some_and(|v| v == 0.0),
            Some(Value::String(s)) => {
                let t = s.trim();
                t == "0" || t.parse::<f64>().is_ok_and(|v| v == 0.0)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoorVariable {
    #[serde(default)]
    pub symbol: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobConfig {
    #[serde(default)]
    pub layer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
}

pub fn default_jobs() -> BTreeMap<String, JobConfig> {
    let mut map = BTreeMap::new();
    map.insert(
        "center".into(),
        JobConfig {
            layer: "MN_lấy dao số 1 chạy giữa tâm sâu 5mm".into(),
            depth: Some(3.0),
            tool: Some("T1".into()),
        },
    );
    map.insert(
        "inside".into(),
        JobConfig {
            layer: "MN_Cắt Trong D5sz".into(),
            depth: Some(42.0),
            tool: Some("T1".into()),
        },
    );
    map.insert(
        "pocket".into(),
        JobConfig {
            layer: "MN_PhayAm5mm".into(),
            depth: Some(5.0),
            tool: Some("T2".into()),
        },
    );
    map
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub shape_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x2: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y2: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bulge: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cx: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cy: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            id: String::new(),
            shape_type: "line".into(),
            x1: None,
            y1: None,
            x2: None,
            y2: None,
            bulge: None,
            x: None,
            y: None,
            w: None,
            h: None,
            cx: None,
            cy: None,
            r: None,
            job: None,
            layer_name: None,
            depth: None,
            tool: None,
            formula: None,
            group_id: None,
            hidden: None,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Guide {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x2: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y2: Option<f64>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub fn round1(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    let r = ((v * 10.0) + 0.5).floor() / 10.0;
    let _ = r;
    (v * 10.0).round() / 10.0
}

pub fn load_bundled_library() -> Result<Vec<DoorTemplate>, String> {
    let parsed: DoorLibraryFile = serde_json::from_slice(BUNDLED_LIBRARY_JSON)
        .map_err(|e| format!("Lỗi đọc door_library.json nhúng sẵn: {e}"))?;
    Ok(parsed.templates)
}

/// Three built-in fallback templates matching `dialog.rb#default_templates`.
pub fn default_templates() -> Vec<DoorTemplate> {
    let mut jobs1 = default_jobs();
    if let Some(j) = jobs1.get_mut("pocket") {
        j.depth = Some(6.0);
    }

    let mut jobs2 = default_jobs();
    if let Some(j) = jobs2.get_mut("center") {
        j.depth = Some(3.5);
    }

    let mut jobs3 = default_jobs();
    if let Some(j) = jobs3.get_mut("pocket") {
        j.layer = "ABF_POCKET_Z6_HEM_KINH".into();
        j.depth = Some(6.0);
    }

    vec![
        DoorTemplate {
            id: "tpl_comp_phang".into(),
            name: "Cánh Composite Phẳng (Khung 100)".into(),
            source: None,
            updated_at: Some("2026-11-18".into()),
            params: DoorParams {
                door_type: "composite_phang".into(),
                note: "Cửa gỗ nhựa Composite khung bao 100, nẹp chỉ 60, khuôn 42".into(),
                ..Default::default()
            },
            variables: vec![
                DoorVariable {
                    symbol: "cv".into(),
                    name: "Trái-Phải & Trên-Dưới".into(),
                    value: 120.0,
                },
                DoorVariable {
                    symbol: "kh_k".into(),
                    name: "Khoét khóa".into(),
                    value: 950.0,
                },
            ],
            jobs: jobs1,
            shapes: vec![
                Shape {
                    id: "c1_1".into(),
                    shape_type: "line".into(),
                    x1: Some(120.0),
                    y1: Some(120.0),
                    x2: Some(120.0),
                    y2: Some(2030.0),
                    job: Some("center".into()),
                    formula: Some("x1=cv; y1=cv; x2=cv; y2=h-cv".into()),
                    ..Default::default()
                },
                Shape {
                    id: "c1_2".into(),
                    shape_type: "line".into(),
                    x1: Some(786.0),
                    y1: Some(120.0),
                    x2: Some(786.0),
                    y2: Some(2030.0),
                    job: Some("center".into()),
                    formula: Some("x1=w-cv; y1=cv; x2=w-cv; y2=h-cv".into()),
                    ..Default::default()
                },
            ],
            guides: vec![],
            extra: Map::new(),
        },
        DoorTemplate {
            id: "tpl_comp_soi_2o".into(),
            name: "Cánh Composite Soi Chỉ 2 Ô".into(),
            source: None,
            updated_at: Some("2026-11-18".into()),
            params: DoorParams {
                door_type: "composite_soi_chi".into(),
                note: "Cửa Composite soi chỉ CNC 2 ô đối xứng".into(),
                ..Default::default()
            },
            variables: vec![
                DoorVariable {
                    symbol: "cv".into(),
                    name: "Trái-Phải & Trên-Dưới".into(),
                    value: 110.0,
                },
                DoorVariable {
                    symbol: "k_giua".into(),
                    name: "Khoảng cách".into(),
                    value: 140.0,
                },
            ],
            jobs: jobs2,
            shapes: vec![
                Shape {
                    id: "c2_1".into(),
                    shape_type: "rect".into(),
                    x: Some(110.0),
                    y: Some(110.0),
                    w: Some(686.0),
                    h: Some(895.0),
                    job: Some("center".into()),
                    formula: Some("x=cv; y=cv; w=w-2*cv; h=(h-2*cv-k_giua)/2".into()),
                    ..Default::default()
                },
                Shape {
                    id: "c2_2".into(),
                    shape_type: "rect".into(),
                    x: Some(110.0),
                    y: Some(1145.0),
                    w: Some(686.0),
                    h: Some(895.0),
                    job: Some("center".into()),
                    formula: Some(
                        "x=cv; y=h-cv-(h-2*cv-k_giua)/2; w=w-2*cv; h=(h-2*cv-k_giua)/2".into(),
                    ),
                    ..Default::default()
                },
            ],
            guides: vec![],
            extra: Map::new(),
        },
        DoorTemplate {
            id: "tpl_comp_okinh".into(),
            name: "Cánh Composite Ô Kính Vòm".into(),
            source: None,
            updated_at: Some("2026-11-18".into()),
            params: DoorParams {
                door_type: "composite_okinh".into(),
                note: "Cửa Composite khoét ô kính vòm + chạy chỉ chân".into(),
                ..Default::default()
            },
            variables: vec![DoorVariable {
                symbol: "cv".into(),
                name: "Cách viền kính".into(),
                value: 160.0,
            }],
            jobs: jobs3,
            shapes: vec![
                Shape {
                    id: "c3_1".into(),
                    shape_type: "line".into(),
                    x1: Some(160.0),
                    y1: Some(750.0),
                    x2: Some(746.0),
                    y2: Some(750.0),
                    job: Some("inside".into()),
                    ..Default::default()
                },
                Shape {
                    id: "c3_2".into(),
                    shape_type: "line".into(),
                    x1: Some(160.0),
                    y1: Some(750.0),
                    x2: Some(160.0),
                    y2: Some(1700.0),
                    job: Some("inside".into()),
                    ..Default::default()
                },
                Shape {
                    id: "c3_3".into(),
                    shape_type: "line".into(),
                    x1: Some(746.0),
                    y1: Some(750.0),
                    x2: Some(746.0),
                    y2: Some(1700.0),
                    job: Some("inside".into()),
                    ..Default::default()
                },
                Shape {
                    id: "c3_4".into(),
                    shape_type: "arc".into(),
                    x1: Some(160.0),
                    y1: Some(1700.0),
                    x2: Some(746.0),
                    y2: Some(1700.0),
                    bulge: Some(260.0),
                    job: Some("inside".into()),
                    ..Default::default()
                },
                Shape {
                    id: "c3_5".into(),
                    shape_type: "rect".into(),
                    x: Some(160.0),
                    y: Some(160.0),
                    w: Some(586.0),
                    h: Some(430.0),
                    job: Some("pocket".into()),
                    ..Default::default()
                },
            ],
            guides: vec![],
            extra: Map::new(),
        },
    ]
}

pub fn public_settings_dir() -> PathBuf {
    #[cfg(windows)]
    let base = PathBuf::from(r"C:\Users\Public\MN_Door\Settings");
    #[cfg(not(windows))]
    let base = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("MN_Door_Shared")
        .join("Settings");

    if fs::create_dir_all(&base).is_ok() {
        base
    } else {
        std::env::temp_dir()
    }
}

pub fn templates_file_path() -> PathBuf {
    public_settings_dir().join("mn_door_templates.json")
}

pub fn load_user_templates_from_path(path: &Path) -> Vec<DoorTemplate> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    if let Ok(list) = serde_json::from_str::<Vec<DoorTemplate>>(&raw) {
        return list;
    }
    if let Ok(lib) = serde_json::from_str::<DoorLibraryFile>(&raw) {
        return lib.templates;
    }
    Vec::new()
}

pub fn save_templates_atomic(path: &Path, list: &[DoorTemplate]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục cài đặt {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(list)
        .map_err(|e| format!("Lỗi serialize danh sách mẫu: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json.as_bytes())
        .map_err(|e| format!("Lỗi ghi file tạm {}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Lỗi lưu mẫu {}: {e}", path.display())
    })
}

pub fn build_variables_map(tpl: &DoorTemplate) -> HashMap<String, f64> {
    let mut map = HashMap::new();
    map.insert("w".into(), tpl.params.width);
    map.insert("h".into(), tpl.params.height);
    map.insert("t".into(), tpl.params.thickness);
    map.insert("kb".into(), tpl.params.frame_depth);
    map.insert("dk".into(), tpl.params.frame_width);
    map.insert("nc".into(), tpl.params.casing_width);
    map.insert("hc".into(), tpl.params.rebate_depth);
    map.insert("kh".into(), tpl.params.gap);
    map.insert("hb".into(), tpl.params.tech_gap);
    map.insert("hn".into(), tpl.params.floor_gap);
    map.insert("hl".into(), tpl.params.hinge_gap);
    map.insert("hk".into(), tpl.params.lock_gap);
    for v in &tpl.variables {
        let sym = v.symbol.trim().to_ascii_lowercase();
        if !sym.is_empty()
            && sym
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            && sym.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            map.insert(sym, v.value);
        }
    }
    map
}

pub fn apply_formulas_to_template(tpl: &mut DoorTemplate) {
    let vars = build_variables_map(tpl);
    for s in &mut tpl.shapes {
        let Some(ref formula) = s.formula else {
            continue;
        };
        for clause in formula.split(';') {
            let Some((raw_k, raw_expr)) = clause.split_once('=') else {
                continue;
            };
            let key = raw_k.trim().to_ascii_lowercase();
            let expr = raw_expr.trim();
            if key.is_empty() || expr.is_empty() {
                continue;
            }
            let Ok(val_raw) = eval_formula_map(expr, &vars) else {
                continue;
            };
            let val = round1(val_raw);
            match s.shape_type.as_str() {
                "rect" => match key.as_str() {
                    "x" => s.x = Some(val),
                    "y" => s.y = Some(val),
                    "w" => s.w = Some(val.max(0.0)),
                    "h" => s.h = Some(val.max(0.0)),
                    _ => {}
                },
                "line" | "arc" => match key.as_str() {
                    "x1" => s.x1 = Some(val),
                    "y1" => s.y1 = Some(val),
                    "x2" => s.x2 = Some(val),
                    "y2" => s.y2 = Some(val),
                    "bulge" => s.bulge = Some(val),
                    _ => {}
                },
                "circle" => match key.as_str() {
                    "cx" => s.cx = Some(val),
                    "cy" => s.cy = Some(val),
                    "r" => s.r = Some(val.max(0.0)),
                    _ => {}
                },
                "point" => match key.as_str() {
                    "x" => s.x = Some(val),
                    "y" => s.y = Some(val),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    for g in &mut tpl.guides {
        if (g.kind == "hline" || g.kind == "vline")
            && let Some(ref f) = g.formula
            && !f.trim().is_empty()
            && let Ok(val) = eval_formula_map(f, &vars)
        {
            g.pos = Some(round1(val));
        }
    }
}

pub fn extract_shape_tool(s: &Shape, jobs: &BTreeMap<String, JobConfig>) -> String {
    let jk = s.job.as_deref().unwrap_or("center");
    if let Some(ref t) = s.tool {
        let trimmed = t.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Some(ref ln) = s.layer_name
        && !ln.is_empty()
    {
        // Check _T1S / _D5S patterns
        let upper = ln.to_ascii_uppercase();
        if let Some(pos) = upper.rfind("_T") {
            let tail = &upper[pos + 1..];
            if let Some(s_pos) = tail.find('S') {
                let tok = &tail[..s_pos];
                if tok.len() >= 2 && tok[1..].bytes().all(|b| b.is_ascii_digit()) {
                    return tok.to_string();
                }
            }
        }
        if let Some(pos) = upper.rfind("_D") {
            let tail = &upper[pos + 1..];
            if let Some(s_pos) = tail.find('S') {
                let tok = &tail[..s_pos];
                if tok.len() >= 2 {
                    return tok.to_string();
                }
            }
        }
    }
    if let Some(cfg) = jobs.get(jk)
        && let Some(ref t) = cfg.tool
        && !t.trim().is_empty()
    {
        return t.trim().to_string();
    }
    match jk {
        "pocket" => "D6".into(),
        "inside" => "D5".into(),
        _ => "T1".into(),
    }
}

pub fn extract_shape_depth(s: &Shape, jobs: &BTreeMap<String, JobConfig>) -> f64 {
    let jk = s.job.as_deref().unwrap_or("center");
    if let Some(d) = s.depth
        && d.is_finite()
    {
        return d;
    }
    if let Some(cfg) = jobs.get(jk)
        && let Some(d) = cfg.depth
        && d.is_finite()
    {
        return d;
    }
    match jk {
        "inside" => 42.0,
        "pocket" => 6.0,
        _ => 3.0,
    }
}

pub fn shape_group_key(s: &Shape, jobs: &BTreeMap<String, JobConfig>) -> String {
    let Some(ref jk) = s.job else {
        return "none".into();
    };
    if !matches!(jk.as_str(), "center" | "inside" | "pocket") {
        return "none".into();
    }
    let tl = extract_shape_tool(s, jobs);
    let dp = extract_shape_depth(s, jobs);
    let ln = s
        .layer_name
        .as_deref()
        .filter(|v| !v.trim().is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| build_mn_layer_name_str(&tl, jk, dp));
    format!("{jk}|{tl}|{}|{ln}", fmt_job_depth_num(dp))
}

pub fn shape_bounds(s: &Shape) -> Option<(f64, f64, f64, f64)> {
    match s.shape_type.as_str() {
        "line" => {
            let x1 = s.x1.unwrap_or(0.0);
            let y1 = s.y1.unwrap_or(0.0);
            let x2 = s.x2.unwrap_or(0.0);
            let y2 = s.y2.unwrap_or(0.0);
            Some((x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2)))
        }
        "rect" => {
            let x = s.x.unwrap_or(0.0);
            let y = s.y.unwrap_or(0.0);
            let w = s.w.unwrap_or(0.0);
            let h = s.h.unwrap_or(0.0);
            Some((x, y, x + w, y + h))
        }
        "circle" => {
            let cx = s.cx.unwrap_or(0.0);
            let cy = s.cy.unwrap_or(0.0);
            let r = s.r.unwrap_or(0.0).abs();
            Some((cx - r, cy - r, cx + r, cy + r))
        }
        "arc" => {
            let x1 = s.x1.unwrap_or(0.0);
            let y1 = s.y1.unwrap_or(0.0);
            let x2 = s.x2.unwrap_or(0.0);
            let y2 = s.y2.unwrap_or(0.0);
            let bulge = s.bulge.unwrap_or(0.0);
            let mut min_x = x1.min(x2);
            let mut max_x = x1.max(x2);
            let mut min_y = y1.min(y2);
            let mut max_y = y1.max(y2);
            if let Some(g) = compute_arc_geometry_typed(x1, y1, x2, y2, bulge) {
                if g.mid_x.is_finite() {
                    min_x = min_x.min(g.mid_x);
                    max_x = max_x.max(g.mid_x);
                }
                if g.mid_y.is_finite() {
                    min_y = min_y.min(g.mid_y);
                    max_y = max_y.max(g.mid_y);
                }
            }
            Some((min_x, min_y, max_x, max_y))
        }
        "point" => {
            let x = s.x.unwrap_or(0.0);
            let y = s.y.unwrap_or(0.0);
            Some((x, y, x, y))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_134_templates_parse_and_eval_formulas() {
        let mut tpls = load_bundled_library().expect("bundled 134 templates load");
        assert_eq!(tpls.len(), 134);
        for tpl in &mut tpls {
            apply_formulas_to_template(tpl);
        }
    }

    #[test]
    fn value_zero_preserved() {
        let json = r#"{
            "width": 906, "height": 2150, "thickness": 42,
            "frameDepth": 0, "frameWidth": 0, "casingWidth": 0,
            "rebateDepth": 0, "gap": 0,
            "techGap": 0, "floorGap": 0, "hingeGap": 0, "lockGap": 0,
            "markLockEdge": 0
        }"#;
        let p: DoorParams = serde_json::from_str(json).expect("parse params");
        assert_eq!(p.frame_depth, 0.0);
        assert_eq!(p.frame_width, 0.0);
        assert_eq!(p.casing_width, 0.0);
        assert_eq!(p.rebate_depth, 0.0);
        assert_eq!(p.gap, 0.0);
        assert_eq!(p.tech_gap, 0.0);
        assert_eq!(p.floor_gap, 0.0);
        assert_eq!(p.hinge_gap, 0.0);
        assert_eq!(p.lock_gap, 0.0);
        assert_eq!(p.opening_deductions(), (0.0, 0.0));
        assert_eq!(p.opening_dims(), (906.0, 2150.0));
        assert!(p.mark_lock_edge_disabled());
    }

    #[test]
    fn chin_huei_ssot_opening_deductions_and_legacy_json_compat() {
        let mut p = DoorParams::default();
        assert_eq!(p.opening_deductions(), (76.0, 44.0));
        p.width = 834.0;
        p.height = 2166.0;
        assert_eq!(p.opening_dims(), (910.0, 2210.0));
        p.width = 830.0;
        p.height = 2150.0;
        assert_eq!(p.opening_dims(), (906.0, 2194.0));

        // Legacy template JSON omitting the 4 new gap fields still parses with Chin Huei gap defaults.
        let legacy = r#"{"width":826,"height":2153,"frameWidth":42,"gap":3}"#;
        let parsed: DoorParams = serde_json::from_str(legacy).expect("parse legacy params");
        assert_eq!(parsed.frame_width, 42.0);
        assert_eq!(parsed.gap, 3.0);
        assert_eq!(parsed.tech_gap, DEFAULT_TECH_GAP);
        assert_eq!(parsed.floor_gap, DEFAULT_FLOOR_GAP);
        assert_eq!(parsed.hinge_gap, DEFAULT_HINGE_GAP);
        assert_eq!(parsed.lock_gap, DEFAULT_LOCK_GAP);
    }

    #[test]
    fn templates_file_path_is_isolated_from_mn_class_plugin() {
        let p = templates_file_path();
        let s = p.to_string_lossy();
        assert!(s.contains("MN_Door"), "expected MN_Door in path, got {s}");
        assert!(!s.contains("MN_Class"), "must not touch MN_Class, got {s}");
        assert!(
            s.ends_with("mn_door_templates.json"),
            "unexpected filename in {s}"
        );
    }
}
