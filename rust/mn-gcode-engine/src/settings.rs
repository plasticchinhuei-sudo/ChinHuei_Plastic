//! Read-only loader for Public SSOT `mn_gcode.json` (`[INV_SETTING_SSOT_001]`)
//! plus typed CNC machine profile and Nesting configuration structs.

#![forbid(unsafe_code)]

use crate::label_settings::{LabelSettingsStore, load_public_mn_gcode_labels};
use crate::toolpath::LayerJobOverride;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

fn value_to_f64(val: &Value) -> Option<f64> {
    match val {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let trimmed = s.trim().replace(',', ".");
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse::<f64>().ok().filter(|v| v.is_finite())
            }
        }
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn value_to_usize(val: &Value) -> Option<usize> {
    match val {
        Value::Number(n) => n
            .as_u64()
            .and_then(|u| usize::try_from(u).ok())
            .or_else(|| n.as_f64().map(|f| f.max(0.0).round() as usize)),
        Value::String(s) => {
            let trimmed = s.trim().replace(',', ".");
            if trimmed.is_empty() {
                None
            } else {
                trimmed
                    .parse::<usize>()
                    .ok()
                    .or_else(|| trimmed.parse::<f64>().ok().map(|f| f.max(0.0).round() as usize))
            }
        }
        Value::Bool(b) => Some(usize::from(*b)),
        _ => None,
    }
}

fn value_to_bool(val: &Value) -> Option<bool> {
    match val {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => Some(n.as_f64().unwrap_or(0.0).abs() > 1e-9),
        Value::String(s) => {
            let lower = s.trim().to_ascii_lowercase();
            match lower.as_str() {
                "true" | "1" | "yes" | "on" => Some(true),
                "false" | "0" | "0.0" | "no" | "off" | "" => Some(false),
                _ => None,
            }
        }
        _ => None,
    }
}

fn value_to_string(val: &Value) -> Option<String> {
    match val {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
        _ => None,
    }
}

fn de_f64_or_str<'de, D>(d: D, default: f64) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    let val = Value::deserialize(d)?;
    Ok(value_to_f64(&val).unwrap_or(default))
}

fn de_usize_or_str<'de, D>(d: D, default: usize) -> Result<usize, D::Error>
where
    D: Deserializer<'de>,
{
    let val = Value::deserialize(d)?;
    Ok(value_to_usize(&val).unwrap_or(default))
}

fn de_bool_or_str<'de, D>(d: D, default: bool) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    let val = Value::deserialize(d)?;
    Ok(value_to_bool(&val).unwrap_or(default))
}

fn de_string_or_num<'de, D>(d: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let val = Value::deserialize(d)?;
    Ok(value_to_string(&val).unwrap_or_default())
}

fn de_f64_5<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 5.0)
}
fn de_f64_3<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 3.0)
}
fn de_f64_1220<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 1220.0)
}
fn de_f64_2440<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 2440.0)
}
fn de_f64_30<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 30.0)
}
fn de_f64_8<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 8.0)
}
fn de_f64_0<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 0.0)
}
fn de_f64_18000<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 18000.0)
}
fn de_f64_10000<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 10000.0)
}
fn de_f64_3000<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 3000.0)
}
fn de_f64_800<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 800.0)
}
fn de_f64_5000<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 5000.0)
}
fn de_f64_100<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 100.0)
}
fn de_f64_50<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 50.0)
}
fn de_f64_10<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    de_f64_or_str(d, 10.0)
}
fn de_usize_4<'de, D: Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
    de_usize_or_str(d, 4)
}
fn de_usize_1<'de, D: Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
    de_usize_or_str(d, 1)
}
fn de_bool_false<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    de_bool_or_str(d, false)
}
fn de_bool_true<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    de_bool_or_str(d, true)
}

fn default_5() -> f64 {
    5.0
}
fn default_3() -> f64 {
    3.0
}
fn default_1220() -> f64 {
    1220.0
}
fn default_2440() -> f64 {
    2440.0
}
fn default_30() -> f64 {
    30.0
}
fn default_8() -> f64 {
    8.0
}
fn default_18000() -> f64 {
    18000.0
}
fn default_10000() -> f64 {
    10000.0
}
fn default_3000() -> f64 {
    3000.0
}
fn default_800() -> f64 {
    800.0
}
fn default_5000() -> f64 {
    5000.0
}
fn default_100() -> f64 {
    100.0
}
fn default_50() -> f64 {
    50.0
}
fn default_10() -> f64 {
    10.0
}
fn default_rot_4() -> usize {
    4
}
fn default_pass_1() -> usize {
    1
}
fn default_true() -> bool {
    true
}
fn default_origin_1() -> String {
    "1".into()
}
fn default_cut_dir() -> String {
    "counterclockwise".into()
}
fn default_z_origin() -> String {
    "mat_lot".into()
}
fn default_file_name() -> String {
    "[SHEET]-[MATERIAL].nc".into()
}
fn default_spindle_cmd() -> String {
    "M03".into()
}
fn default_close_cmd() -> String {
    "M05".into()
}
fn default_tool_type() -> String {
    "straight".into()
}
fn default_grain_axis() -> String {
    "Y".into()
}
fn default_origin_sync_mode() -> String {
    "gcode_only".into()
}
fn default_label_fmt() -> String {
    "PNG".into()
}
fn default_label_start() -> String {
    "M801".into()
}
fn default_label_rot_code() -> String {
    "R1".into()
}
fn default_label_rot_angle() -> String {
    "180".into()
}
fn default_drill_layout() -> String {
    "reverse".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrillSlotConfig {
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub id: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub tool_name: String,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub diameter: f64,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub tool_change_block: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub close_cmd: String,
    #[serde(default, deserialize_with = "de_bool_false")]
    pub is_anchor: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DrillingBlockConfig {
    #[serde(default, deserialize_with = "de_bool_false")]
    pub enabled: bool,
    #[serde(default = "default_drill_layout", deserialize_with = "de_string_or_num")]
    pub layout: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub tool_change_block: String,
    #[serde(default = "default_close_cmd", deserialize_with = "de_string_or_num")]
    pub close_cmd: String,
    #[serde(default)]
    pub drills: Vec<DrillSlotConfig>,
}

impl Default for DrillingBlockConfig {
    fn default() -> Self {
        Self::default_9_spindle()
    }
}

impl DrillingBlockConfig {
    pub fn default_9_spindle() -> Self {
        let mut drills = Vec::with_capacity(9);
        for i in 1..=5 {
            drills.push(DrillSlotConfig {
                id: format!("X{i}"),
                tool_name: String::new(),
                diameter: 0.0,
                tool_change_block: String::new(),
                close_cmd: String::new(),
                is_anchor: i == 1,
            });
        }
        for i in 1..=4 {
            drills.push(DrillSlotConfig {
                id: format!("Y{i}"),
                tool_name: String::new(),
                diameter: 0.0,
                tool_change_block: String::new(),
                close_cmd: String::new(),
                is_anchor: false,
            });
        }
        Self {
            enabled: false,
            layout: "reverse".into(),
            tool_change_block: "M06\nT[T]\nG43 H[T]\nM03 S[S]".into(),
            close_cmd: "M05".into(),
            drills,
        }
    }

    pub fn ensure_9_slots(&mut self) {
        if self.drills.len() == 9 {
            return;
        }
        let template = Self::default_9_spindle();
        let mut merged = template.drills;
        for existing in &self.drills {
            if let Some(slot) = merged.iter_mut().find(|s| s.id == existing.id) {
                *slot = existing.clone();
            }
        }
        self.drills = merged;
    }

    pub fn configured_count(&self) -> usize {
        self.drills
            .iter()
            .filter(|d| !d.tool_name.trim().is_empty() || d.diameter > 0.0)
            .count()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CncTool {
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub number: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub name: String,
    #[serde(default = "default_5", deserialize_with = "de_f64_5")]
    pub diameter: f64,
    #[serde(default = "default_18000", deserialize_with = "de_f64_18000")]
    pub speed: f64,
    #[serde(default = "default_10000", deserialize_with = "de_f64_10000")]
    pub feed: f64,
    #[serde(default = "default_3000", deserialize_with = "de_f64_3000")]
    pub z_feed: f64,
    #[serde(default = "default_pass_1", deserialize_with = "de_usize_1")]
    pub passes: usize,
    #[serde(default = "default_pass_1", deserialize_with = "de_usize_1")]
    pub pass_count: usize,
    #[serde(default, deserialize_with = "de_bool_false")]
    pub cut: bool,
    #[serde(default, deserialize_with = "de_bool_false")]
    pub drill: bool,
    #[serde(default = "default_spindle_cmd", deserialize_with = "de_string_or_num")]
    pub open: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub before: String,
    #[serde(default = "default_close_cmd", deserialize_with = "de_string_or_num")]
    pub close: String,
    #[serde(default = "default_spindle_cmd", deserialize_with = "de_string_or_num")]
    pub spindle: String,
    #[serde(default = "default_tool_type", deserialize_with = "de_string_or_num")]
    pub tool_type: String,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub angle: f64,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub v_passes_expr: String,
}

impl CncTool {
    pub fn effective_passes(&self) -> usize {
        self.passes.max(self.pass_count).max(1)
    }

    pub fn numeric_code(&self) -> String {
        let digits: String = self.number.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            "1".into()
        } else {
            digits
        }
    }

    pub fn normalized_number(&self) -> String {
        let digits = self.numeric_code();
        format!("T{digits}")
    }

    pub fn new_default(next_index: usize) -> Self {
        let n = next_index.max(1);
        Self {
            number: format!("T{n}"),
            name: format!("T{n}-Dao moi"),
            diameter: 5.0,
            speed: 18000.0,
            feed: 10000.0,
            z_feed: 3000.0,
            passes: 1,
            pass_count: 1,
            cut: false,
            drill: false,
            open: "M03".into(),
            before: "T[T][BR]G43 H[T][BR]M03 S[S][BR]".into(),
            close: "M05".into(),
            spindle: "M03".into(),
            tool_type: "straight".into(),
            angle: 90.0,
            v_passes_expr: "1".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CncProfile {
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub id: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub name: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub machine_code: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub post_processor: String,
    #[serde(default = "default_5", deserialize_with = "de_f64_5")]
    pub tool_diameter: f64,
    #[serde(default = "default_5", deserialize_with = "de_f64_5")]
    pub safe_gap: f64,
    #[serde(default = "default_3", deserialize_with = "de_f64_3")]
    pub edge_margin: f64,
    #[serde(default = "default_1220", deserialize_with = "de_f64_1220")]
    pub sheet_width: f64,
    #[serde(default = "default_2440", deserialize_with = "de_f64_2440")]
    pub sheet_height: f64,
    #[serde(default = "default_rot_4", deserialize_with = "de_usize_4")]
    pub rotation_divisions: usize,
    #[serde(default, deserialize_with = "de_bool_false")]
    pub sheet_in_sheet: bool,
    #[serde(default = "default_true", deserialize_with = "de_bool_true")]
    pub merge_cut_paths: bool,
    #[serde(default = "default_origin_1", deserialize_with = "de_string_or_num")]
    pub gcode_coordinate_origin: String,
    #[serde(default, deserialize_with = "de_bool_false")]
    pub skip_outer_cut: bool,
    #[serde(default = "default_true", deserialize_with = "de_bool_true")]
    pub nest_by_wing_size: bool,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub outer_cut_extra_depth: f64,
    #[serde(default = "default_5000", deserialize_with = "de_f64_5000")]
    pub last_edge_feed: f64,
    #[serde(default = "default_800", deserialize_with = "de_f64_800")]
    pub arc_feed: f64,
    #[serde(default = "default_100", deserialize_with = "de_f64_100")]
    pub deceleration_distance: f64,
    #[serde(default = "default_cut_dir", deserialize_with = "de_string_or_num")]
    pub cut_direction: String,
    #[serde(default = "default_50", deserialize_with = "de_f64_50")]
    pub start_position: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub final_pass: f64,
    #[serde(default, deserialize_with = "de_bool_false")]
    pub apply_final_pass_all: bool,
    #[serde(default, deserialize_with = "de_bool_false")]
    pub small_parts_double_cut: bool,
    #[serde(default = "default_10", deserialize_with = "de_f64_10")]
    pub small_part_threshold: f64,
    #[serde(default = "default_10", deserialize_with = "de_f64_10")]
    pub small_part_clearance: f64,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub header_top: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub footer_top: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub header_bottom: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub footer_bottom: String,
    #[serde(default, deserialize_with = "de_string_or_num")]
    pub tool_change_block: String,
    #[serde(default = "default_30", deserialize_with = "de_f64_30")]
    pub clearance_z: f64,
    #[serde(default = "default_8", deserialize_with = "de_f64_8")]
    pub plunge_z: f64,
    #[serde(default = "default_z_origin", deserialize_with = "de_string_or_num")]
    pub z_origin: String,
    #[serde(default = "default_file_name", deserialize_with = "de_string_or_num")]
    pub file_name: String,
    #[serde(default = "default_grain_axis", deserialize_with = "de_string_or_num")]
    pub sheet_grain_axis: String,
    #[serde(default = "default_origin_sync_mode", deserialize_with = "de_string_or_num")]
    pub gcode_origin_sync_mode: String,
    #[serde(default = "default_5", deserialize_with = "de_f64_5")]
    pub tag_width: f64,
    #[serde(default, deserialize_with = "de_bool_false")]
    pub auto_label_print: bool,
    #[serde(default = "default_origin_1", deserialize_with = "de_string_or_num")]
    pub label_machine_origin: String,
    #[serde(default = "default_label_fmt", deserialize_with = "de_string_or_num")]
    pub label_image_format: String,
    #[serde(default = "default_label_start", deserialize_with = "de_string_or_num")]
    pub label_start_code: String,
    #[serde(default = "default_label_rot_code", deserialize_with = "de_string_or_num")]
    pub label_rotation_code: String,
    #[serde(default = "default_label_rot_angle", deserialize_with = "de_string_or_num")]
    pub label_rotation_angle: String,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub label_offset_down: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub label_offset_left: f64,
    #[serde(default)]
    pub drilling_block: DrillingBlockConfig,
    #[serde(default)]
    pub label_settings: Option<LabelSettingsStore>,
    #[serde(default)]
    pub tools: Vec<CncTool>,
    #[serde(default)]
    pub saved_layer_jobs: Vec<LayerJobOverride>,
}

impl CncProfile {
    pub fn default_composite_cnc() -> Self {
        Self {
            id: "default_composite_cnc".into(),
            name: "CNC Composite Mặc Định (T1-5mm)".into(),
            machine_code: "M.01".into(),
            post_processor: "NCStudio / Syntec".into(),
            tool_diameter: 5.0,
            safe_gap: 5.0,
            edge_margin: 3.0,
            sheet_width: 1220.0,
            sheet_height: 2440.0,
            rotation_divisions: 4,
            sheet_in_sheet: false,
            merge_cut_paths: true,
            gcode_coordinate_origin: "1".into(),
            skip_outer_cut: false,
            nest_by_wing_size: false,
            outer_cut_extra_depth: 0.0,
            last_edge_feed: 5000.0,
            arc_feed: 800.0,
            deceleration_distance: 100.0,
            cut_direction: "counterclockwise".into(),
            start_position: 50.0,
            final_pass: 0.0,
            apply_final_pass_all: false,
            small_parts_double_cut: false,
            small_part_threshold: 10.0,
            small_part_clearance: 10.0,
            header_top: "G90 G54\nM05".into(),
            footer_top: "M05\nG53Z-5.000\nG53X750.000Y3100.000\nM30".into(),
            header_bottom: "G90 G54\nM05".into(),
            footer_bottom: "M05\nG53Z-5.000\nG53X750.000Y3100.000\nM30".into(),
            tool_change_block: "T[T]\nG43 H[T]\nM03 S[S]".into(),
            clearance_z: 30.0,
            plunge_z: 8.0,
            z_origin: "mat_lot".into(),
            file_name: "[SHEET]-[MATERIAL].nc".into(),
            sheet_grain_axis: "Y".into(),
            gcode_origin_sync_mode: "gcode_only".into(),
            tag_width: 5.0,
            auto_label_print: false,
            label_machine_origin: "1".into(),
            label_image_format: "PNG".into(),
            label_start_code: "M801".into(),
            label_rotation_code: "R1".into(),
            label_rotation_angle: "180".into(),
            label_offset_down: 0.0,
            label_offset_left: 0.0,
            drilling_block: DrillingBlockConfig::default_9_spindle(),
            label_settings: Some(LabelSettingsStore::default_presets()),
            tools: vec![
                CncTool {
                    number: "T1".into(),
                    name: "T1-5mm".into(),
                    diameter: 5.0,
                    speed: 18000.0,
                    feed: 10000.0,
                    z_feed: 3000.0,
                    passes: 1,
                    pass_count: 1,
                    cut: true,
                    drill: false,
                    open: "M03".into(),
                    before: "T[T][BR]G43 H[T][BR]M03 S[S][BR]".into(),
                    close: "M05".into(),
                    spindle: "M03".into(),
                    tool_type: "straight".into(),
                    angle: 0.0,
                    v_passes_expr: "1".into(),
                },
                CncTool {
                    number: "T2".into(),
                    name: "T2-8mm".into(),
                    diameter: 8.0,
                    speed: 18000.0,
                    feed: 10000.0,
                    z_feed: 3000.0,
                    passes: 1,
                    pass_count: 1,
                    cut: false,
                    drill: false,
                    open: "M03".into(),
                    before: "T[T][BR]G43 H[T][BR]M03 S[S][BR]".into(),
                    close: "M05".into(),
                    spindle: "M03".into(),
                    tool_type: "straight".into(),
                    angle: 0.0,
                    v_passes_expr: "1".into(),
                },
                CncTool {
                    number: "T3".into(),
                    name: "T3-6mm".into(),
                    diameter: 6.0,
                    speed: 18000.0,
                    feed: 12000.0,
                    z_feed: 3000.0,
                    passes: 1,
                    pass_count: 1,
                    cut: false,
                    drill: false,
                    open: "M03".into(),
                    before: "T[T][BR]G43 H[T][BR]M03 S[S][BR]".into(),
                    close: "M05".into(),
                    spindle: "M03".into(),
                    tool_type: "straight".into(),
                    angle: 0.0,
                    v_passes_expr: "1".into(),
                },
            ],
            saved_layer_jobs: Vec::new(),
        }
    }

    pub fn primary_cut_tool(&self) -> CncTool {
        self.tools
            .iter()
            .find(|t| t.cut)
            .or_else(|| self.tools.first())
            .cloned()
            .unwrap_or_else(|| Self::default_composite_cnc().tools.remove(0))
    }

    pub fn find_tool(&self, token: &str) -> CncTool {
        let want_digits: String = token.chars().filter(|c| c.is_ascii_digit()).collect();
        if !want_digits.is_empty()
            && let Some(found) = self
                .tools
                .iter()
                .find(|t| t.numeric_code() == want_digits)
        {
            return found.clone();
        }
        let want_lower = token.trim().to_ascii_lowercase();
        if !want_lower.is_empty()
            && let Some(found) = self.tools.iter().find(|t| {
                t.number.trim().to_ascii_lowercase() == want_lower
                    || t.name.trim().to_ascii_lowercase() == want_lower
            })
        {
            return found.clone();
        }
        self.primary_cut_tool()
    }

    pub fn ensure_label_settings(
        &mut self,
        fallback: &LabelSettingsStore,
    ) -> &mut LabelSettingsStore {
        let store = self.label_settings.get_or_insert_with(|| fallback.clone());
        store.ensure_square_qr_presets();
        store
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NestingRunConfig {
    pub board_width: f64,
    pub board_height: f64,
    pub edge_margin: f64,
    pub cut_gap: f64,
    pub part_spacing: f64,
    pub rotation_divisions: usize,
    pub sheet_in_sheet: bool,
    pub small_part_threshold: f64,
    pub small_part_clearance: f64,
    pub small_part_edge_zone: f64,
    pub merge_cut_paths: bool,
    pub optimization_attempts: usize,
    #[serde(default)]
    pub nest_by_wing_size: bool,
}

impl NestingRunConfig {
    pub fn from_profile(profile: &CncProfile) -> Self {
        let gap = profile.safe_gap.max(0.0);
        Self {
            board_width: profile.sheet_width.max(100.0),
            board_height: profile.sheet_height.max(100.0),
            // Value = 0 Rule: 0.0 is preserved without fallback override.
            edge_margin: profile.edge_margin.max(0.0),
            cut_gap: gap,
            part_spacing: gap,
            rotation_divisions: profile.rotation_divisions.clamp(1, 4),
            sheet_in_sheet: profile.sheet_in_sheet,
            small_part_threshold: profile.small_part_threshold.max(0.0),
            small_part_clearance: profile.small_part_clearance.max(0.0),
            small_part_edge_zone: 60.0,
            merge_cut_paths: profile.merge_cut_paths,
            optimization_attempts: 4,
            nest_by_wing_size: profile.nest_by_wing_size,
        }
    }
}

impl Default for NestingRunConfig {
    fn default() -> Self {
        Self::from_profile(&CncProfile::default_composite_cnc())
    }
}

#[derive(Debug, Clone)]
pub struct PublicGcodeLoadResult {
    pub profiles: Vec<CncProfile>,
    pub active_index: usize,
    pub source_note: String,
}

#[derive(Debug, Deserialize)]
struct PublicMnGcodeFile {
    #[serde(default)]
    cnc_profiles: Vec<CncProfile>,
    #[serde(default)]
    settings: PublicMnGcodeSettings,
}

#[derive(Debug, Default, Deserialize)]
struct PublicMnGcodeSettings {
    #[serde(default)]
    active_cnc_id: Option<String>,
}

pub fn public_mn_gcode_settings_path() -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(r"C:\Users\Public\MN_Class\Settings\mn_gcode.json")
    }
    #[cfg(not(windows))]
    {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        home.join("MN_Class_Shared")
            .join("Settings")
            .join("mn_gcode.json")
    }
}

/// Strictly READ-ONLY loader for Public SSOT `mn_gcode.json`.
pub fn load_public_mn_gcode_profiles() -> PublicGcodeLoadResult {
    let path = public_mn_gcode_settings_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return PublicGcodeLoadResult {
            profiles: vec![CncProfile::default_composite_cnc()],
            active_index: 0,
            source_note: format!("Không tìm thấy {}, dùng máy CNC mặc định.", path.display()),
        };
    };
    let clean = raw.trim_start_matches('\u{feff}');
    let Ok(parsed) = serde_json::from_str::<PublicMnGcodeFile>(clean) else {
        return PublicGcodeLoadResult {
            profiles: vec![CncProfile::default_composite_cnc()],
            active_index: 0,
            source_note: format!("Lỗi đọc JSON tại {}, dùng máy CNC mặc định.", path.display()),
        };
    };

    if parsed.cnc_profiles.is_empty() {
        return PublicGcodeLoadResult {
            profiles: vec![CncProfile::default_composite_cnc()],
            active_index: 0,
            source_note: format!("Chưa có profile CNC trong {}, dùng mặc định.", path.display()),
        };
    }

    let active_idx = parsed
        .settings
        .active_cnc_id
        .as_deref()
        .and_then(|aid| parsed.cnc_profiles.iter().position(|p| p.id == aid))
        .unwrap_or(0);

    let count = parsed.cnc_profiles.len();
    PublicGcodeLoadResult {
        profiles: parsed.cnc_profiles,
        active_index: active_idx,
        source_note: format!("Đã nạp {count} máy CNC từ Public SSOT."),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MnDoorSettingsFile {
    pub schema_version: u32,
    pub active_profile_id: String,
    pub cnc_profiles: Vec<CncProfile>,
    pub label_settings: LabelSettingsStore,
}

pub fn mn_door_settings_path() -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(r"C:\Users\Public\MN_Door\Settings\mn_door_settings.json")
    }
    #[cfg(not(windows))]
    {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        home.join("MN_Door_Shared")
            .join("Settings")
            .join("mn_door_settings.json")
    }
}

/// Strictly READ-ONLY seed from Public `mn_gcode.json` (never writes to `mn_gcode.json`).
pub fn import_from_public_mn_gcode() -> (MnDoorSettingsFile, usize, String) {
    let mut gcode_res = load_public_mn_gcode_profiles();
    let active_idx = gcode_res
        .active_index
        .min(gcode_res.profiles.len().saturating_sub(1));
    let active_id = gcode_res
        .profiles
        .get(active_idx)
        .map(|p| p.id.clone())
        .unwrap_or_default();

    let (mut label_settings, lbl_note) = match load_public_mn_gcode_labels() {
        Some(mut store) => {
            store.ensure_square_qr_presets();
            let cnt = store.templates.len();
            (store, format!("+ {cnt} mẫu tem"))
        }
        None => (LabelSettingsStore::default_presets(), "+ 2 mẫu tem mặc định".into()),
    };
    label_settings.ensure_square_qr_presets();

    for p in &mut gcode_res.profiles {
        p.nest_by_wing_size = true;
        p.ensure_label_settings(&label_settings).ensure_square_qr_presets();
    }

    let note = format!("{} ({lbl_note})", gcode_res.source_note);
    let file = MnDoorSettingsFile {
        schema_version: 1,
        active_profile_id: active_id,
        cnc_profiles: gcode_res.profiles,
        label_settings,
    };
    (file, active_idx, note)
}

pub fn load_mn_door_settings_from(path: &Path) -> Option<(MnDoorSettingsFile, usize)> {
    let raw = fs::read_to_string(path).ok()?;
    let clean = raw.trim_start_matches('\u{feff}');
    let mut parsed = serde_json::from_str::<MnDoorSettingsFile>(clean).ok()?;
    if parsed.cnc_profiles.is_empty() {
        return None;
    }
    parsed.label_settings.ensure_square_qr_presets();
    for p in &mut parsed.cnc_profiles {
        p.ensure_label_settings(&parsed.label_settings)
            .ensure_square_qr_presets();
    }
    let active_idx = parsed
        .cnc_profiles
        .iter()
        .position(|p| p.id == parsed.active_profile_id)
        .unwrap_or(0);
    Some((parsed, active_idx))
}

pub fn load_mn_door_settings() -> (MnDoorSettingsFile, usize, String) {
    let path = mn_door_settings_path();
    if let Some((parsed, active_idx)) = load_mn_door_settings_from(&path) {
        let note = format!(
            "Đã nạp {} máy CNC & {} mẫu tem từ {}",
            parsed.cnc_profiles.len(),
            parsed.label_settings.templates.len(),
            path.display()
        );
        return (parsed, active_idx, note);
    }
    import_from_public_mn_gcode()
}

pub fn save_mn_door_settings_atomic_to(
    path: &Path,
    data: &MnDoorSettingsFile,
) -> Result<PathBuf, String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Không thể tạo thư mục {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(data)
        .map_err(|e| format!("Lỗi tuần tự hóa cài đặt: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json.as_bytes())
        .map_err(|e| format!("Lỗi ghi tệp tạm {}: {e}", tmp.display()))?;

    let mut renamed = false;
    for _ in 0..5 {
        if fs::rename(&tmp, path).is_ok() {
            renamed = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    if !renamed {
        fs::copy(&tmp, path)
            .map_err(|e| format!("Lỗi sao chép tới {}: {e}", path.display()))?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(path.to_path_buf())
}

pub fn save_mn_door_settings_atomic(data: &MnDoorSettingsFile) -> Result<PathBuf, String> {
    let path = mn_door_settings_path();
    save_mn_door_settings_atomic_to(&path, data)
}

/// Analyze a sample `.nc` file and populate header/tool-change/footer blocks on `profile`.
pub fn apply_nc_file_analysis(nc_text: &str, profile: &mut CncProfile) -> String {
    let lines: Vec<String> = nc_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('%'))
        .map(str::to_string)
        .collect();
    if lines.is_empty() {
        return "File .NC rỗng hoặc không hợp lệ.".into();
    }

    let is_tool_line = |s: &str| {
        let up = s.to_ascii_uppercase();
        (up.starts_with('T') && up[1..].chars().next().is_some_and(|c| c.is_ascii_digit()))
            || up.contains("M06")
            || up.contains("M6 ")
            || up == "M6"
    };
    let is_motion_line = |s: &str| {
        let up = s.to_ascii_uppercase();
        (up.starts_with("G0") || up.starts_with("G1") || up.starts_with("G2") || up.starts_with("G3"))
            && (up.contains('X') || up.contains('Y') || up.contains('Z'))
    };

    let first_tool_idx = lines.iter().position(|l| is_tool_line(l));
    let first_motion_idx = lines.iter().position(|l| is_motion_line(l));
    let header_end = match (first_tool_idx, first_motion_idx) {
        (Some(t), Some(m)) => t.min(m),
        (Some(t), None) => t,
        (None, Some(m)) => m,
        (None, None) => lines.len().min(6),
    };
    let header_lines: Vec<String> = lines[..header_end].iter().take(12).cloned().collect();
    if !header_lines.is_empty() {
        profile.header_top = header_lines.join("\n");
    }

    let mut detected_tools = 0usize;
    if let Some(ti) = first_tool_idx {
        let tc_end = (ti + 4).min(lines.len());
        let mut tc_lines = Vec::new();
        for l in &lines[ti..tc_end] {
            if is_motion_line(l) && !l.to_ascii_uppercase().contains("G43") {
                break;
            }
            let up = l.to_ascii_uppercase();
            if up.starts_with('T') && up[1..].chars().next().is_some_and(|c| c.is_ascii_digit()) {
                tc_lines.push("T[T]".to_string());
                detected_tools += 1;
            } else if up.contains("G43") {
                tc_lines.push("G43 H[T]".to_string());
            } else if up.starts_with("M03") || up.starts_with("M3 ") || up == "M3" {
                tc_lines.push("M03 S[S]".to_string());
            } else {
                tc_lines.push(l.clone());
            }
        }
        if !tc_lines.is_empty() {
            profile.tool_change_block = tc_lines.join("\n");
        }
    }

    for l in &lines {
        if is_tool_line(l) {
            detected_tools += 1;
        }
    }

    let footer_start = lines
        .iter()
        .rposition(|l| {
            let up = l.to_ascii_uppercase();
            up.contains("M05") || up == "M5"
        })
        .unwrap_or_else(|| lines.len().saturating_sub(5));
    let footer_lines: Vec<String> = lines[footer_start..].iter().take(10).cloned().collect();
    if !footer_lines.is_empty() {
        profile.footer_top = footer_lines.join("\n");
    }

    format!(
        "Đã phân tích file .NC: {} dòng header, {} dòng footer, phát hiện {} lệnh dao.",
        header_lines.len(),
        footer_lines.len(),
        detected_tools.max(1)
    )
}
