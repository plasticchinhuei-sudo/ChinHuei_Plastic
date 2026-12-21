//! Pure-Rust CNC Toolpath planner synchronized 1:1:1 with STT order and `Common-Line` isolation.

#![forbid(unsafe_code)]

use crate::settings::{CncProfile, CncTool};
use crate::stt_order::{OrderedPlacement, assign_sheet_stt_orders};
use mn_nesting_engine::types::{LayoutOutput, PlacementOutput, SheetOutput};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const MAX_BOTTOM_OVERCUT_MM: f64 = 0.5;
pub const OUTER_CUT_LAYER_KEY: &str = "MN_OuterCut";
pub const MARK_SQUARE_LAYER_KEY: &str = "MN_Smarksquare";
pub const MARK_SQUARE_INSET_MM: f64 = 3.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerJobOverride {
    #[serde(default)]
    pub layer_name: String,
    pub kind: OpKind,
    #[serde(default)]
    pub tool_number: String,
    #[serde(default)]
    pub depth_mm: f64,
    #[serde(default)]
    pub depth_expr: String,
    #[serde(default)]
    pub through: bool,
    #[serde(default)]
    pub passes: usize,
    #[serde(default)]
    pub passes_expr: String,
    #[serde(default)]
    pub feed_override: f64,
    #[serde(default)]
    pub priority: usize,
    #[serde(default)]
    pub priority_first: bool,
    #[serde(default)]
    pub corner_sweep: bool,
    #[serde(default)]
    pub pocket_offset: f64,
    #[serde(default)]
    pub hole_diameter: Option<f64>,
    #[serde(default)]
    pub skip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpKind {
    Drill,
    Pocket,
    PocketOffset,
    Lamello,
    Inside,
    Center,
    OuterCut,
    OuterCutCw,
    CommonLine,
    MarkSquare,
}

impl OpKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Drill => "Khoan",
            Self::Pocket => "Phay Nền",
            Self::PocketOffset => "Phay - Offset",
            Self::Lamello => "Cung Lamello",
            Self::Inside => "Đường cắt trong",
            Self::Center => "Giữa tâm",
            Self::OuterCut => "Đường cắt ngoài",
            Self::OuterCutCw => "Đường cắt ngoài (Thuận kim)",
            Self::CommonLine => "Cắt chung (Common-Line)",
            Self::MarkSquare => "Cắt lấy gốc",
        }
    }
}

#[derive(Debug, Clone)]
pub enum ToolpathMove {
    Rapid { x: f64, y: f64, z: f64 },
    Cut { x: f64, y: f64, z: f64, feed: f64 },
}

impl ToolpathMove {
    pub fn pos3(&self) -> [f64; 3] {
        match *self {
            Self::Rapid { x, y, z } | Self::Cut { x, y, z, .. } => [x, y, z],
        }
    }
    pub fn is_cut(&self) -> bool {
        matches!(self, Self::Cut { .. })
    }
}

#[derive(Debug, Clone)]
pub struct ToolpathOperation {
    pub stt: usize,
    pub part_name: String,
    pub layer_name: String,
    pub kind: OpKind,
    pub tool: CncTool,
    pub moves: Vec<ToolpathMove>,
}

#[derive(Debug, Clone, Copy)]
pub struct ZLevels {
    pub surface_z: f64,
    pub safe_z: f64,
    pub plunge_z: f64,
    pub through_z: f64,
}

impl ZLevels {
    pub fn z_for_depth(&self, depth_mm: f64, thickness: f64) -> f64 {
        let d = depth_mm.max(0.0);
        if (self.surface_z - thickness).abs() < 1e-4 {
            thickness - d
        } else {
            -d
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SheetSide {
    #[default]
    Top,
    Bottom,
}

impl SheetSide {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Top => "TOP",
            Self::Bottom => "BOTTOM",
        }
    }

    pub fn as_lower(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }

    pub fn is_bottom(self) -> bool {
        matches!(self, Self::Bottom)
    }
}

pub fn sheet_has_bottom_side(sheet: &SheetOutput) -> bool {
    sheet.placements.iter().any(|p| {
        p.two_sided == Some(true)
            || p.draw_layers.as_ref().is_some_and(|layers| {
                layers.iter().any(|layer| {
                    matches!(
                        layer.side.as_deref().unwrap_or("top").trim().to_ascii_lowercase().as_str(),
                        "bottom" | "both"
                    )
                })
            })
    })
}

/// Canonical CAD L-polyline on BOTTOM face (`Y+` up): `X = board_w - 3mm` and `Y = 3mm`.
pub fn mark_square_cad_points(board_w: f64, board_h: f64) -> [[f64; 2]; 3] {
    let bw = board_w.max(0.0);
    let bh = board_h.max(0.0);
    let cad_x = (bw - MARK_SQUARE_INSET_MM).max(0.0);
    let cad_y = MARK_SQUARE_INSET_MM.min(bh);
    [[cad_x, bh], [cad_x, cad_y], [0.0, cad_y]]
}

/// Tool-radius-compensated open L-toolpath for `MN_Smarksquare` on BOTTOM face.
pub fn mark_square_toolpath_points(
    board_w: f64,
    board_h: f64,
    tool_diameter: f64,
) -> Option<[[f64; 2]; 3]> {
    if !board_w.is_finite()
        || !board_h.is_finite()
        || !tool_diameter.is_finite()
        || tool_diameter <= 0.0
        || board_w <= tool_diameter
        || board_h <= tool_diameter
    {
        return None;
    }
    let r = tool_diameter * 0.5;
    let lead = r.max(5.0);
    let cad_x = board_w - MARK_SQUARE_INSET_MM;
    let cad_y = MARK_SQUARE_INSET_MM;
    let r3 = |v: f64| (v * 1000.0).round() / 1000.0;
    let tool_x = r3(cad_x + r);
    let tool_y = r3(cad_y - r);
    Some([
        [tool_x, r3(board_h + lead)],
        [tool_x, tool_y],
        [r3(-lead), tool_y],
    ])
}

#[derive(Debug, Clone)]
pub struct SheetToolpathPlan {
    pub material: String,
    pub thickness: f64,
    pub sheet_index: usize,
    pub side: SheetSide,
    pub board_width: f64,
    pub board_height: f64,
    pub origin_dx: f64,
    pub origin_dy: f64,
    pub z_levels: ZLevels,
    pub ordered_placements: Vec<OrderedPlacement>,
    pub operations: Vec<ToolpathOperation>,
    pub total_cut_length_mm: f64,
    pub total_rapid_length_mm: f64,
}

#[derive(Debug, Clone)]
pub struct LayerSpec {
    pub kind: OpKind,
    pub tool_token: Option<String>,
    pub tool_diameter: Option<f64>,
    pub hole_diameter: Option<f64>,
    pub depth_mm: Option<f64>,
    pub depth_expr: String,
    pub passes_expr: String,
    pub through: bool,
    pub disabled_by_zero: bool,
}

fn strip_vi_diacritics(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let mapped = match ch {
            'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ'
            | 'ắ' | 'ặ' | 'ẳ' | 'ẵ' | 'À' | 'Á' | 'Ạ' | 'Ả' | 'Ã' | 'Â' | 'Ầ' | 'Ấ'
            | 'Ậ' | 'Ẩ' | 'Ẫ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ặ' | 'Ẳ' | 'Ẵ' => 'a',
            'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' | 'È' | 'É'
            | 'Ẹ' | 'Ẻ' | 'Ẽ' | 'Ê' | 'Ề' | 'Ế' | 'Ệ' | 'Ể' | 'Ễ' => 'e',
            'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' | 'Ì' | 'Í' | 'Ị' | 'Ỉ' | 'Ĩ' => 'i',
            'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ'
            | 'ớ' | 'ợ' | 'ở' | 'ỡ' | 'Ò' | 'Ó' | 'Ọ' | 'Ỏ' | 'Õ' | 'Ô' | 'Ồ' | 'Ố'
            | 'Ộ' | 'Ổ' | 'Ỗ' | 'Ơ' | 'Ờ' | 'Ớ' | 'Ợ' | 'Ở' | 'Ỡ' => 'o',
            'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' | 'Ù' | 'Ú'
            | 'Ụ' | 'Ủ' | 'Ũ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ự' | 'Ử' | 'Ữ' => 'u',
            'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' | 'Ỳ' | 'Ý' | 'Ỵ' | 'Ỷ' | 'Ỹ' => 'y',
            'đ' | 'Đ' => 'd',
            other => {
                for lc in other.to_lowercase() {
                    out.push(lc);
                }
                continue;
            }
        };
        out.push(mapped);
    }
    out
}

fn parse_number_at(bytes: &[u8], start: usize) -> Option<(f64, usize)> {
    let mut i = start;
    while i < bytes.len() && bytes[i] == b' ' {
        i += 1;
    }
    let num_start = i;
    let mut saw_digit = false;
    let mut saw_dot = false;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_digit() {
            saw_digit = true;
            i += 1;
        } else if (b == b'.' || b == b',') && !saw_dot {
            saw_dot = true;
            i += 1;
        } else {
            break;
        }
    }
    if !saw_digit {
        return None;
    }
    let s = std::str::from_utf8(&bytes[num_start..i]).ok()?;
    let val = s.replace(',', ".").parse::<f64>().ok()?;
    Some((val, i))
}

pub fn resolve_depth_expression(expr: &str, thickness: f64) -> Option<(f64, bool)> {
    let clean: String = expr
        .trim()
        .to_ascii_lowercase()
        .replace(',', ".")
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if clean.is_empty() {
        return None;
    }
    if matches!(
        clean.as_str(),
        "pt" | "z" | "thung" | "xuyen" | "dut" | "catdut"
    ) {
        return Some((thickness.max(0.0), true));
    }

    let rel_rest = if let Some(r) = clean.strip_prefix("pt") {
        Some(r)
    } else {
        clean.strip_prefix('z')
    };
    if let Some(rest) = rel_rest {
        let b = rest.as_bytes();
        let mut idx = 0usize;
        let mut val = thickness.max(0.0);
        if idx < b.len() && (b[idx] == b'/' || b[idx] == b'*') {
            let op = b[idx];
            idx += 1;
            let (factor, next_idx) = parse_number_at(b, idx)?;
            if op == b'/' && factor.abs() > 1e-6 {
                val /= factor;
            } else if op == b'*' {
                val *= factor;
            }
            idx = next_idx;
        }
        if idx < b.len() && (b[idx] == b'+' || b[idx] == b'-') {
            let sign = if b[idx] == b'-' { -1.0 } else { 1.0 };
            idx += 1;
            let (delta, next_idx) = parse_number_at(b, idx)?;
            val += sign * delta;
            idx = next_idx;
        }
        if idx == b.len() && val.is_finite() {
            let d = val.max(0.0);
            let is_through = d > 0.0 && d + 1e-4 >= thickness.max(0.0);
            return Some((d, is_through));
        }
    }

    let v = clean.parse::<f64>().ok()?;
    if !v.is_finite() {
        return None;
    }
    if v <= 0.0 {
        return Some((0.0, false));
    }
    Some((v, false))
}

pub fn resolve_pass_depths(passes_expr: &str, total_depth: f64) -> Vec<f64> {
    let total = total_depth.max(0.0);
    if total <= 1e-6 {
        return vec![];
    }
    let clean = passes_expr.trim().replace(',', ".");
    if clean.contains('-') {
        let mut cum = 0.0_f64;
        let mut depths = Vec::new();
        for part in clean.split('-') {
            let p = part.trim();
            if p.is_empty() {
                continue;
            }
            if let Ok(step) = p.parse::<f64>()
                && step.is_finite()
                && step > 0.0
            {
                cum += step;
                depths.push(cum.min(total));
                if cum + 1e-4 >= total {
                    break;
                }
            }
        }
        if !depths.is_empty() {
            return depths;
        }
    }
    let n = clean
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 1.0)
        .map_or(1usize, |v| v.round().clamp(1.0, 20.0) as usize);
    (1..=n)
        .map(|i| total * (i as f64) / (n as f64))
        .collect()
}

pub fn is_lamello_tool(tool: &CncTool, layer_name: &str) -> bool {
    tool.tool_type.trim().eq_ignore_ascii_case("lamello")
        || tool.name.to_ascii_lowercase().contains("lamello")
        || layer_name.to_ascii_lowercase().contains("lamello")
        || layer_name.to_ascii_lowercase().contains("lml_mat")
}

fn parse_depth_expr_at(bytes: &[u8], start: usize) -> Option<(String, usize)> {
    let rem = std::str::from_utf8(&bytes[start..]).ok()?;
    if let Some(after_rel) = rem.strip_prefix("pt").or_else(|| rem.strip_prefix('z')) {
        let prefix_len = rem.len() - after_rel.len();
        let rb = after_rel.as_bytes();
        let mut idx = 0usize;
        if idx < rb.len() && (rb[idx] == b'/' || rb[idx] == b'*')
            && let Some((_f, n_idx)) = parse_number_at(rb, idx + 1)
        {
            idx = n_idx;
        }
        if idx < rb.len() && (rb[idx] == b'+' || rb[idx] == b'-')
            && let Some((_d, n_idx)) = parse_number_at(rb, idx + 1)
        {
            idx = n_idx;
        }
        let token = rem[..prefix_len + idx].replace(',', ".");
        return Some((token, start + prefix_len + idx));
    }
    let (val, next_idx) = parse_number_at(bytes, start)?;
    let _ = val;
    let raw = std::str::from_utf8(&bytes[start..next_idx])
        .ok()?
        .trim()
        .replace(',', ".");
    Some((raw, next_idx))
}

fn token_words(s: &str) -> Vec<String> {
    let mut spaced = String::with_capacity(s.len() + 8);
    let mut prev_kind = 0u8; // 1 alpha, 2 digit
    for ch in s.chars() {
        let cur = if ch.is_ascii_alphabetic() {
            1u8
        } else if ch.is_ascii_digit() {
            2u8
        } else {
            spaced.push(' ');
            prev_kind = 0;
            continue;
        };
        if prev_kind != 0 && prev_kind != cur {
            spaced.push(' ');
        }
        spaced.push(ch);
        prev_kind = cur;
    }
    spaced
        .split_whitespace()
        .map(|w| w.to_string())
        .collect()
}

fn has_any_word(tokens: &[String], words: &[&str]) -> bool {
    tokens.iter().any(|t| words.contains(&t.as_str()))
}

fn is_boundary_before(bytes: &[u8], pos: usize) -> bool {
    pos == 0 || matches!(bytes[pos - 1], b'_' | b'-' | b' ' | b'/' | b'.')
}

fn trailing_cut_code_op(raw_ascii: &str) -> Option<OpKind> {
    let b = raw_ascii.trim_end().as_bytes();
    if b.len() >= 2 && matches!(b[b.len() - 2], b'-' | b'_' | b' ') {
        return match b[b.len() - 1] {
            b'1' => Some(OpKind::OuterCut),
            b'2' => Some(OpKind::Inside),
            b'3' => Some(OpKind::Drill),
            b'4' => Some(OpKind::Pocket),
            b'5' => Some(OpKind::Center),
            b'6' => Some(OpKind::PocketOffset),
            _ => None,
        };
    }
    None
}

fn job_type_fallback_op(job_type: Option<&str>) -> Option<OpKind> {
    match job_type.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("outside") => Some(OpKind::OuterCut),
        Some("outside_cw") => Some(OpKind::OuterCutCw),
        Some("inside") => Some(OpKind::Inside),
        Some("drill") => Some(OpKind::Drill),
        Some("pocket") => Some(OpKind::Pocket),
        Some("pocket_offset") => Some(OpKind::PocketOffset),
        Some("lamello") => Some(OpKind::Lamello),
        Some("center") => Some(OpKind::Center),
        _ => None,
    }
}

pub fn parse_layer_spec(layer_name: &str, job_type: Option<&str>) -> LayerSpec {
    let raw = layer_name.trim();
    let ascii_full = strip_vi_diacritics(raw);
    let mut matched_tool: Option<String> = None;
    let mut matched_tool_dia: Option<f64> = None;
    let mut hole_dia: Option<f64> = None;
    let mut depth_expr = String::new();
    let mut passes_expr = String::new();
    let mut kind_opt: Option<OpKind> = None;
    let mut disabled_by_zero = false;

    if let Some(mn_body_orig) = raw
        .strip_prefix("MN_")
        .or_else(|| raw.strip_prefix("mn_"))
        .or_else(|| raw.strip_prefix("Mn_"))
    {
        let body_ascii = strip_vi_diacritics(mn_body_orig.trim());
        let first_tok = body_ascii
            .split(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or("");
        if matches!(
            first_tok,
            "tren" | "line" | "linebaove" | "uoncong" | "preview" | "baove"
        ) {
            let b = body_ascii.as_bytes();
            for i in 0..b.len() {
                if b[i] == b't'
                    && is_boundary_before(b, i)
                    && let Some((num, n_end)) = parse_number_at(b, i + 1)
                    && (n_end == b.len() || !b[n_end].is_ascii_alphabetic())
                {
                    matched_tool = Some(format!("T{}", num.round() as i64));
                }
                if (b[i] == b's' || b[i] == b'z')
                    && is_boundary_before(b, i)
                    && let Some((de, _)) = parse_depth_expr_at(b, i + 1)
                {
                    depth_expr = de;
                }
            }
            if depth_expr.is_empty() {
                depth_expr = "1".into();
            }
            let (dm, th) = resolve_depth_expression(&depth_expr, 42.0).unwrap_or((1.0, false));
            return LayerSpec {
                kind: OpKind::Center,
                tool_token: matched_tool,
                tool_diameter: None,
                hole_diameter: None,
                depth_mm: Some(dm),
                depth_expr,
                passes_expr: "1".into(),
                through: th,
                disabled_by_zero: !th && dm <= 0.0,
            };
        }

        // Bóc đuôi chuẩn MN_Gcode ở cuối body_ascii: A (_T{n}s{d}), B (_D{dia}s{d}), C (_{n}s{d}), D (_s{d}), E (_T{n})
        let mut remaining = body_ascii.clone();
        let rb = body_ascii.as_bytes();
        let mut matched_tail = false;

        for pos in (0..rb.len()).rev() {
            if !is_boundary_before(rb, pos) {
                continue;
            }
            // A: T{n}[sz]{depth}$
            if rb[pos] == b't'
                && let Some((tnum, mut cur)) = parse_number_at(rb, pos + 1)
            {
                if cur < rb.len() && matches!(rb[cur], b'_' | b'-' | b' ') {
                    cur += 1;
                }
                if cur < rb.len()
                    && matches!(rb[cur], b's' | b'z')
                    && let Some((de, end_pos)) = parse_depth_expr_at(rb, cur + 1)
                    && end_pos == rb.len()
                {
                    matched_tool = Some(format!("T{}", tnum.round() as i64));
                    depth_expr = de;
                    remaining = body_ascii[..pos]
                        .trim_end_matches(['_', '-', ' '])
                        .to_string();
                    matched_tail = true;
                    break;
                }
            }
            // B: D{dia}[sz]{depth}$
            if rb[pos] == b'd'
                && let Some((dia, mut cur)) = parse_number_at(rb, pos + 1)
            {
                if cur < rb.len() && matches!(rb[cur], b'_' | b'-' | b' ') {
                    cur += 1;
                }
                if cur < rb.len()
                    && matches!(rb[cur], b's' | b'z')
                    && let Some((de, end_pos)) = parse_depth_expr_at(rb, cur + 1)
                    && end_pos == rb.len()
                {
                    matched_tool_dia = Some(dia);
                    depth_expr = de;
                    remaining = body_ascii[..pos]
                        .trim_end_matches(['_', '-', ' '])
                        .to_string();
                    matched_tail = true;
                    break;
                }
            }
            // C: {n}s{depth}$
            if rb[pos].is_ascii_digit()
                && let Some((tnum, mut cur)) = parse_number_at(rb, pos)
            {
                if cur < rb.len() && matches!(rb[cur], b'_' | b'-' | b' ') {
                    cur += 1;
                }
                if cur < rb.len()
                    && rb[cur] == b's'
                    && let Some((de, end_pos)) = parse_depth_expr_at(rb, cur + 1)
                    && end_pos == rb.len()
                {
                    matched_tool = Some(format!("T{}", tnum.round() as i64));
                    depth_expr = de;
                    remaining = body_ascii[..pos]
                        .trim_end_matches(['_', '-', ' '])
                        .to_string();
                    matched_tail = true;
                    break;
                }
            }
            // D: [sz]{depth}$
            if matches!(rb[pos], b's' | b'z')
                && let Some((de, end_pos)) = parse_depth_expr_at(rb, pos + 1)
                && end_pos == rb.len()
            {
                depth_expr = de;
                remaining = body_ascii[..pos]
                    .trim_end_matches(['_', '-', ' '])
                    .to_string();
                matched_tail = true;
                break;
            }
            // E: T{n}$
            if rb[pos] == b't'
                && let Some((tnum, end_pos)) = parse_number_at(rb, pos + 1)
                && end_pos == rb.len()
            {
                matched_tool = Some(format!("T{}", tnum.round() as i64));
                remaining = body_ascii[..pos]
                    .trim_end_matches(['_', '-', ' '])
                    .to_string();
                matched_tail = true;
                break;
            }
        }
        let _ = matched_tail;

        // Freeform tiếng Việt (vd: "MN_lấy dao số 1 chạy giữa tâm sâu 5mm")
        if matched_tool.is_none() && matched_tool_dia.is_none() {
            for kw in ["dao ", "tool ", "t "] {
                if let Some(p) = remaining.find(kw)
                    && is_boundary_before(remaining.as_bytes(), p)
                {
                    let mut after = &remaining[p + kw.len()..];
                    after = after.trim_start();
                    if let Some(rest) = after.strip_prefix("so ") {
                        after = rest.trim_start();
                    }
                    if let Some((num, _)) = parse_number_at(after.as_bytes(), 0) {
                        matched_tool = Some(format!("T{}", num.round() as i64));
                        break;
                    }
                }
            }
        }
        if depth_expr.is_empty() {
            for kw in ["sau ", "z ", "h ", "s "] {
                if let Some(p) = remaining.find(kw)
                    && is_boundary_before(remaining.as_bytes(), p)
                {
                    let after = remaining[p + kw.len()..].trim_start();
                    if let Some((de, _)) = parse_depth_expr_at(after.as_bytes(), 0) {
                        depth_expr = de;
                        break;
                    }
                }
            }
        }
        if depth_expr.is_empty()
            && let Some(mm_pos) = remaining.find("mm")
        {
            let rb_rem = remaining.as_bytes();
            let mut back = mm_pos;
            while back > 0
                && (rb_rem[back - 1].is_ascii_digit()
                    || rb_rem[back - 1] == b'.'
                    || rb_rem[back - 1] == b',')
            {
                back -= 1;
            }
            if back < mm_pos {
                depth_expr = remaining[back..mm_pos].replace(',', ".");
            }
        }
        if depth_expr.is_empty() {
            let rem_tokens = token_words(&remaining);
            if has_any_word(&rem_tokens, &["pt", "thung", "xuyen", "dut", "catdut"]) {
                depth_expr = "pt".into();
            }
        }

        // Value = 0 Check
        if matched_tool_dia.is_some_and(|d| d <= 0.0) {
            disabled_by_zero = true;
        }
        if let Some((dm, th)) = resolve_depth_expression(&depth_expr, 42.0)
            && !th
            && dm <= 0.0
        {
            disabled_by_zero = true;
        }

        // Bóc kích thước lỗ D{dia} trong remaining (hoặc kế thừa từ matched_tool_dia)
        let rem_bytes = remaining.as_bytes();
        for i in 0..rem_bytes.len() {
            if rem_bytes[i] == b'd'
                && is_boundary_before(rem_bytes, i)
                && let Some((dval, n_end)) = parse_number_at(rem_bytes, i + 1)
                && (n_end == rem_bytes.len() || matches!(rem_bytes[n_end], b'_' | b'-' | b' '))
            {
                hole_dia = Some(dval);
                break;
            }
        }
        if hole_dia.is_none() {
            hole_dia = matched_tool_dia;
        }

        let words = token_words(&remaining);
        let mut detected = if has_any_word(&words, &["trong", "inside", "cattrong", "ins"])
            || remaining.contains("trong")
            || remaining.contains("inside")
        {
            Some(OpKind::Inside)
        } else if has_any_word(&words, &["ngoai", "outside", "catngoai", "bienngoai"])
            || remaining.contains("ngoai")
            || remaining.contains("outside")
        {
            Some(OpKind::OuterCut)
        } else if has_any_word(&words, &["khoan", "drill"])
            || remaining.contains("khoan")
            || remaining.contains("drill")
        {
            Some(OpKind::Drill)
        } else if has_any_word(&words, &["tren", "line", "center", "tam", "ddr", "ray"])
            || remaining.contains("tren")
            || remaining.contains("center")
        {
            Some(OpKind::Center)
        } else if has_any_word(
            &words,
            &[
                "phay", "pocket", "bao", "ranh", "soi", "ha", "habac", "mong", "tui", "offset",
            ],
        ) || remaining.contains("phay")
            || remaining.contains("pocket")
            || remaining.contains("ranh")
            || remaining.contains("habac")
        {
            if remaining.contains("offset") {
                Some(OpKind::PocketOffset)
            } else {
                Some(OpKind::Pocket)
            }
        } else {
            None
        };

        if detected.is_none() {
            if hole_dia.is_some_and(|d| (d - 35.0).abs() < 0.1 || (d - 15.0).abs() < 0.1) {
                detected = Some(OpKind::Inside);
            } else if hole_dia
                .is_some_and(|d| [3.0, 5.0, 8.0, 10.0].iter().any(|x| (d - x).abs() < 0.1))
                || has_any_word(&words, &["chot", "moi"])
            {
                detected = Some(OpKind::Drill);
            } else if let Some(jt_op) = job_type_fallback_op(job_type) {
                detected = Some(jt_op);
            } else {
                detected = Some(OpKind::Pocket);
            }
        }

        // Quy tắc an toàn MN_Gcode: D35 / D15 không dùng Drill -> chuyển Inside;
        // hole_dia khác tool_dia ở chế độ Drill -> chuyển Inside.
        if let Some(mut k) = detected {
            if k == OpKind::Drill
                && let Some(hd) = hole_dia
                && ((hd - 35.0).abs() < 0.1
                    || (hd - 15.0).abs() < 0.1
                    || matched_tool_dia.is_some_and(|td| (hd - td).abs() > 0.001))
            {
                k = OpKind::Inside;
            }
            kind_opt = Some(k);
        }
    } else {
        // OneClick & tổng quát
        if let Some(op_code) = trailing_cut_code_op(&ascii_full) {
            kind_opt = Some(op_code);
            // Parse OneClick tail: ...-{tool}-{depth}(-{passes})?-{code}
            let parts: Vec<&str> = ascii_full
                .split(['-', '_', ' '])
                .filter(|s| !s.is_empty())
                .collect();
            if parts.len() >= 4 {
                let code_idx = parts.len() - 1;
                if let Some(prev) = parts.get(code_idx - 1)
                    && let Ok(p_int) = prev.parse::<usize>()
                    && parts.len() >= 5
                    && parts.get(code_idx - 2).is_some_and(|d| *d == "pt" || d.parse::<f64>().is_ok())
                    && parts.get(code_idx - 3).is_some_and(|t| t.parse::<usize>().is_ok())
                {
                    passes_expr = p_int.max(1).to_string();
                    depth_expr = parts[code_idx - 2].to_string();
                    matched_tool = Some(format!("T{}", parts[code_idx - 3]));
                } else if parts
                    .get(code_idx - 1)
                    .is_some_and(|d| *d == "pt" || d.parse::<f64>().is_ok())
                    && parts.get(code_idx - 2).is_some_and(|t| t.parse::<usize>().is_ok())
                {
                    depth_expr = parts[code_idx - 1].to_string();
                    matched_tool = Some(format!("T{}", parts[code_idx - 2]));
                    passes_expr = "1".into();
                }
            }
        }

        let b = ascii_full.as_bytes();
        if matched_tool.is_none() {
            for i in 0..b.len() {
                if is_boundary_before(b, i)
                    && b[i] == b't'
                    && let Some((num, n_end)) = parse_number_at(b, i + 1)
                    && (n_end == b.len() || !b[n_end].is_ascii_alphabetic())
                {
                    matched_tool = Some(format!("T{}", num.round() as i64));
                    break;
                }
            }
        }
        if hole_dia.is_none() {
            for i in 0..b.len() {
                if is_boundary_before(b, i)
                    && b[i] == b'd'
                    && let Some((dval, _)) = parse_number_at(b, i + 1)
                {
                    hole_dia = Some(dval);
                    break;
                }
            }
        }
        if depth_expr.is_empty() {
            for i in 0..b.len() {
                if is_boundary_before(b, i)
                    && matches!(b[i], b's' | b'z')
                    && let Some((de, _)) = parse_depth_expr_at(b, i + 1)
                {
                    depth_expr = de;
                    break;
                }
            }
        }
        if let Some((dm, th)) = resolve_depth_expression(&depth_expr, 42.0)
            && !th
            && dm <= 0.0
        {
            disabled_by_zero = true;
        }

        if kind_opt.is_none() {
            if let Some(jt) = job_type_fallback_op(job_type) {
                kind_opt = Some(jt);
            } else {
                let words = token_words(&ascii_full);
                kind_opt = Some(if has_any_word(&words, &["offset", "phayoffset"]) {
                    OpKind::PocketOffset
                } else if has_any_word(
                    &words,
                    &[
                        "phay", "pocket", "bao", "ranh", "ngam", "am", "soi", "ha", "habac",
                        "mong", "tui", "taynam",
                    ],
                ) {
                    OpKind::Pocket
                } else if has_any_word(
                    &words,
                    &[
                        "khoan", "cam", "drill", "hinge", "chot", "dowel", "banle", "phi", "hole",
                        "lo",
                    ],
                ) || hole_dia.is_some()
                {
                    OpKind::Drill
                } else if has_any_word(&words, &["trong", "inside"]) {
                    OpKind::Inside
                } else if has_any_word(&words, &["ngoai", "outside", "border"]) {
                    OpKind::OuterCut
                } else {
                    OpKind::Center
                });
            }
        }
    }

    let resolved = resolve_depth_expression(&depth_expr, 42.0);
    let (depth_mm, through) = match resolved {
        Some((d, th)) => (Some(d), th),
        None => (None, false),
    };

    LayerSpec {
        kind: kind_opt.unwrap_or(OpKind::Center),
        tool_token: matched_tool,
        tool_diameter: matched_tool_dia,
        hole_diameter: hole_dia,
        depth_mm,
        depth_expr,
        passes_expr,
        through,
        disabled_by_zero,
    }
}

pub fn resolve_layer_for_profile(
    layer_name: &str,
    job_type: Option<&str>,
    profile: &CncProfile,
    thickness: f64,
) -> LayerJobOverride {
    let spec = parse_layer_spec(layer_name, job_type);
    let want_drill = spec.kind == OpKind::Drill;

    let tool = if let Some(tok) = spec.tool_token.as_deref() {
        profile.find_tool(tok)
    } else if let Some(target_dia) = spec.tool_diameter.or(spec.hole_diameter) {
        profile
            .tools
            .iter()
            .filter(|t| (t.diameter - target_dia).abs() < 0.01)
            .find(|t| if want_drill { t.drill } else { t.cut || !t.drill })
            .or_else(|| {
                profile
                    .tools
                    .iter()
                    .find(|t| (t.diameter - target_dia).abs() < 0.01)
            })
            .cloned()
            .unwrap_or_else(|| profile.primary_cut_tool())
    } else {
        profile.primary_cut_tool()
    };

    let mut kind = spec.kind;
    if kind == OpKind::Drill
        && let Some(hd) = spec.hole_diameter
        && tool.diameter > 0.0
        && (hd - tool.diameter).abs() > 0.001
    {
        kind = OpKind::Inside;
    }
    if is_lamello_tool(&tool, layer_name) {
        kind = OpKind::Lamello;
    }

    let depth_expr = if !spec.depth_expr.is_empty() {
        spec.depth_expr.clone()
    } else if spec.through {
        "pt".into()
    } else {
        "3".into()
    };
    let (depth_mm, through) =
        resolve_depth_expression(&depth_expr, thickness).unwrap_or((3.0, false));
    let passes = tool.effective_passes();
    let passes_expr = if spec.passes_expr.is_empty() {
        passes.to_string()
    } else {
        spec.passes_expr
    };
    let skip = spec.disabled_by_zero || (!through && depth_mm <= 0.0);

    LayerJobOverride {
        layer_name: layer_name.to_string(),
        kind,
        tool_number: tool.normalized_number(),
        depth_mm,
        depth_expr,
        through,
        passes,
        passes_expr,
        feed_override: tool.feed,
        priority: usize::MAX,
        priority_first: false,
        corner_sweep: false,
        pocket_offset: 0.0,
        hole_diameter: spec.hole_diameter,
        skip,
    }
}

fn format_clean_num_token(v: f64) -> String {
    if !v.is_finite() || v <= 0.0 {
        return String::new();
    }
    if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Format internal or outer layer job name using `MN_Gcode` canonical naming rules.
pub fn format_canonical_mn_layer_name(job: &LayerJobOverride) -> String {
    if job.layer_name == OUTER_CUT_LAYER_KEY {
        return "MN_CutOut".to_string();
    }
    if job.layer_name == MARK_SQUARE_LAYER_KEY || job.kind == OpKind::MarkSquare {
        return MARK_SQUARE_LAYER_KEY.to_string();
    }

    let clean_ascii = strip_vi_diacritics(job.layer_name.trim());
    let words = token_words(&clean_ascii);

    let tool_digits: String = job
        .tool_number
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let tool_part = if tool_digits.is_empty() {
        String::new()
    } else {
        format!("_T{tool_digits}")
    };

    let depth_raw = job
        .depth_expr
        .trim()
        .trim_start_matches(['s', 'S'])
        .replace(',', ".");
    let depth_val = if depth_raw.is_empty() {
        if job.through {
            "pt".to_string()
        } else {
            format_clean_num_token(job.depth_mm)
        }
    } else if depth_raw.ends_with(".0") {
        depth_raw.trim_end_matches(".0").to_string()
    } else {
        depth_raw
    };

    let attach_depth = |base: String, has_tool_or_dia: bool| -> String {
        let cleaned = base.replace("__", "_");
        if depth_val.is_empty() {
            return cleaned;
        }
        if has_tool_or_dia {
            format!("{cleaned}s{depth_val}").replace("__", "_")
        } else {
            format!("{cleaned}_s{depth_val}").replace("__", "_")
        }
    };

    let hole_dia = job.hole_diameter.filter(|&d| d.is_finite() && d > 0.0);
    let dia_part = hole_dia
        .map(|d| format!("_D{}", format_clean_num_token(d)))
        .unwrap_or_default();

    let job_part = if hole_dia.is_some_and(|d| (d - 35.0).abs() < 0.1)
        || clean_ascii.contains("banle")
        || clean_ascii.contains("hinge")
    {
        "BanLe"
    } else if hole_dia.is_some_and(|d| (d - 15.0).abs() < 0.1) || clean_ascii.contains("cam") {
        "Cam"
    } else if clean_ascii.contains("chot") {
        "Chot"
    } else if clean_ascii.contains("moi") {
        "KhoanMoi"
    } else if clean_ascii.contains("ranh")
        && (clean_ascii.contains("hau") || clean_ascii.contains("day"))
    {
        "RanhHau"
    } else if clean_ascii.contains("ranh") && clean_ascii.contains("led") {
        "RanhLed"
    } else if clean_ascii.contains("ranh") {
        "Ranh"
    } else if clean_ascii.contains("habac")
        || clean_ascii.contains("ha_bac")
        || has_any_word(&words, &["ha"])
    {
        "HaBac"
    } else if clean_ascii.contains("taynam")
        || (clean_ascii.contains("tay") && clean_ascii.contains("nam"))
    {
        "TayNam"
    } else if clean_ascii.contains("mong") {
        "Mong"
    } else if clean_ascii.contains("tui") {
        "Tui"
    } else if clean_ascii.contains("ddr") || clean_ascii.contains("ray") {
        "DanhDauRay"
    } else {
        ""
    };

    match job.kind {
        OpKind::Center => attach_depth(format!("MN_Tren{tool_part}"), !tool_part.is_empty()),
        OpKind::Lamello => attach_depth(format!("MN_Lamello{tool_part}"), !tool_part.is_empty()),
        OpKind::Inside if job_part == "BanLe" => {
            let t_suf = if tool_part.is_empty() {
                "_D6".to_string()
            } else {
                tool_part
            };
            let d_str = if depth_val.is_empty() {
                "12"
            } else {
                depth_val.as_str()
            };
            format!("MN_BanLe_D35_trong{t_suf}s{d_str}").replace("__", "_")
        }
        OpKind::Inside if job_part == "Cam" => {
            let t_suf = if tool_part.is_empty() {
                "_D6".to_string()
            } else {
                tool_part
            };
            let d_str = if depth_val.is_empty() {
                "14"
            } else {
                depth_val.as_str()
            };
            format!("MN_Cam_D15_trong{t_suf}s{d_str}").replace("__", "_")
        }
        OpKind::Drill => {
            let jp = if job_part.is_empty() {
                String::new()
            } else {
                format!("{job_part}_")
            };
            let base = format!("MN_{jp}Khoan{dia_part}{tool_part}");
            attach_depth(base, !dia_part.is_empty() || !tool_part.is_empty())
        }
        OpKind::Inside => {
            let jp = if job_part.is_empty() {
                dia_part.clone()
            } else {
                format!("{job_part}{dia_part}_")
            };
            let base = format!("MN_{jp}trong{tool_part}").replace("__", "_");
            attach_depth(base, !tool_part.is_empty())
        }
        OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine => {
            let jp = if job_part.is_empty() {
                dia_part.clone()
            } else {
                format!("{job_part}{dia_part}_")
            };
            let base = format!("MN_{jp}Ngoai{tool_part}").replace("__", "_");
            attach_depth(base, !tool_part.is_empty())
        }
        OpKind::Pocket | OpKind::PocketOffset => {
            let jp = if job_part.is_empty() {
                dia_part.clone()
            } else {
                format!("{job_part}{dia_part}_")
            };
            let base = format!("MN_{jp}Phay{tool_part}").replace("__", "_");
            attach_depth(base, !tool_part.is_empty())
        }
        OpKind::MarkSquare => MARK_SQUARE_LAYER_KEY.to_string(),
    }
}

pub fn resolve_origin_offset(profile: &CncProfile, board_w: f64, board_h: f64) -> (f64, f64) {
    let raw = profile.gcode_coordinate_origin.trim();
    if raw == "0" || raw == "0.0" {
        return (0.0, 0.0);
    }
    match raw {
        "2" => (0.0, -board_h),
        "3" => (-board_w, -board_h),
        "4" => (-board_w, 0.0),
        _ => (0.0, 0.0),
    }
}

pub fn resolve_z_levels(profile: &CncProfile, thickness: f64) -> ZLevels {
    let t = thickness.max(1.0);
    let overcut = profile.outer_cut_extra_depth.clamp(0.0, MAX_BOTTOM_OVERCUT_MM);
    let plunge_clear = profile.plunge_z.max(1.0);
    let safe_clear = profile.clearance_z.max(plunge_clear).max(5.0);

    if profile.z_origin.trim() == "mat_phoi" {
        ZLevels {
            surface_z: 0.0,
            safe_z: safe_clear,
            plunge_z: plunge_clear,
            through_z: -t - overcut,
        }
    } else {
        ZLevels {
            surface_z: t,
            safe_z: t + safe_clear,
            plunge_z: t + plunge_clear,
            through_z: -overcut,
        }
    }
}

fn ensure_closed_ring(pts: &[[f64; 2]], ccw: bool) -> Vec<[f64; 2]> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut ring = pts.to_vec();
    let first = ring[0];
    let last = ring[ring.len() - 1];
    if (first[0] - last[0]).hypot(first[1] - last[1]) <= 1e-4 {
        ring.pop();
    }
    if ring.len() < 3 {
        return pts.to_vec();
    }
    let mut area2 = 0.0;
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        area2 += a[0] * b[1] - b[0] * a[1];
    }
    let is_ccw = area2 >= 0.0;
    if is_ccw != ccw {
        ring.reverse();
    }
    ring.push(ring[0]);
    ring
}

fn emit_path_passes_depths(
    moves: &mut Vec<ToolpathMove>,
    pts: &[[f64; 2]],
    z_levels: ZLevels,
    cut_depths_mm: &[f64],
    final_through_z: Option<f64>,
    tool: &CncTool,
) {
    if pts.is_empty() || cut_depths_mm.is_empty() {
        return;
    }
    let start = pts[0];
    let p_count = cut_depths_mm.len();
    let feed = tool.feed.max(200.0);
    let z_feed = tool.z_feed.max(100.0);

    for (idx, &d_mm) in cut_depths_mm.iter().enumerate() {
        let pass_z = if idx + 1 == p_count {
            final_through_z.unwrap_or(z_levels.surface_z - d_mm)
        } else {
            z_levels.surface_z - d_mm
        };
        if idx == 0 {
            moves.push(ToolpathMove::Rapid {
                x: start[0],
                y: start[1],
                z: z_levels.safe_z,
            });
            moves.push(ToolpathMove::Rapid {
                x: start[0],
                y: start[1],
                z: z_levels.plunge_z,
            });
        }
        moves.push(ToolpathMove::Cut {
            x: start[0],
            y: start[1],
            z: pass_z,
            feed: z_feed,
        });
        for pt in &pts[1..] {
            moves.push(ToolpathMove::Cut {
                x: pt[0],
                y: pt[1],
                z: pass_z,
                feed,
            });
        }
        if idx + 1 < p_count {
            let last = pts[pts.len() - 1];
            let closed = (start[0] - last[0]).hypot(start[1] - last[1]) <= 0.1;
            if !closed {
                moves.push(ToolpathMove::Rapid {
                    x: last[0],
                    y: last[1],
                    z: z_levels.safe_z,
                });
                moves.push(ToolpathMove::Rapid {
                    x: start[0],
                    y: start[1],
                    z: z_levels.safe_z,
                });
                moves.push(ToolpathMove::Rapid {
                    x: start[0],
                    y: start[1],
                    z: z_levels.plunge_z,
                });
            }
        }
    }
    let last = pts[pts.len() - 1];
    moves.push(ToolpathMove::Rapid {
        x: last[0],
        y: last[1],
        z: z_levels.safe_z,
    });
}

fn emit_path_passes(
    moves: &mut Vec<ToolpathMove>,
    pts: &[[f64; 2]],
    z_levels: ZLevels,
    target_z: f64,
    passes: usize,
    tool: &CncTool,
) {
    let p_count = passes.max(1);
    let cut_depth = (z_levels.surface_z - target_z).max(0.0);
    let depths: Vec<f64> = (1..=p_count)
        .map(|i| cut_depth * (i as f64) / (p_count as f64))
        .collect();
    emit_path_passes_depths(moves, pts, z_levels, &depths, Some(target_z), tool);
}

#[derive(Hash, PartialEq, Eq)]
struct EdgeKey {
    ax: i64,
    ay: i64,
    bx: i64,
    by: i64,
}

fn quantized_edge_key(a: [f64; 2], b: [f64; 2]) -> EdgeKey {
    let q = |v: f64| (v * 10.0).round() as i64;
    let p1 = (q(a[0]), q(a[1]));
    let p2 = (q(b[0]), q(b[1]));
    if p1 <= p2 {
        EdgeKey {
            ax: p1.0,
            ay: p1.1,
            bx: p2.0,
            by: p2.1,
        }
    } else {
        EdgeKey {
            ax: p2.0,
            ay: p2.1,
            bx: p1.0,
            by: p1.1,
        }
    }
}

fn placement_sheet_contour(p: &PlacementOutput, ccw: bool) -> Vec<[f64; 2]> {
    let raw: Vec<[f64; 2]> = if p.contour.len() >= 3 {
        p.contour.iter().map(|c| [p.x + c[0], p.y + c[1]]).collect()
    } else {
        let w = p.packed_width.max(p.width);
        let h = p.packed_height.max(p.height);
        vec![
            [p.x, p.y],
            [p.x + w, p.y],
            [p.x + w, p.y + h],
            [p.x, p.y + h],
        ]
    };
    ensure_closed_ring(&raw, ccw)
}

pub fn build_sheet_toolpath(
    layout: &LayoutOutput,
    sheet: &SheetOutput,
    profile: &CncProfile,
) -> SheetToolpathPlan {
    build_sheet_toolpath_for_side(layout, sheet, profile, &[], SheetSide::Top)
}

pub fn build_sheet_toolpath_with_overrides(
    layout: &LayoutOutput,
    sheet: &SheetOutput,
    profile: &CncProfile,
    overrides: &[LayerJobOverride],
) -> SheetToolpathPlan {
    build_sheet_toolpath_for_side(layout, sheet, profile, overrides, SheetSide::Top)
}

pub fn build_sheet_toolpath_for_side(
    layout: &LayoutOutput,
    sheet: &SheetOutput,
    profile: &CncProfile,
    overrides: &[LayerJobOverride],
    side: SheetSide,
) -> SheetToolpathPlan {
    let board_w = layout.board_width.max(10.0);
    let board_h = layout.board_height.max(10.0);
    let thickness = layout.thickness.max(1.0);
    let z_levels = resolve_z_levels(profile, thickness);
    let (origin_dx, origin_dy) = resolve_origin_offset(profile, board_w, board_h);
    let ordered = assign_sheet_stt_orders(sheet, board_w, board_h, layout.small_part_threshold);
    let override_map: HashMap<&str, &LayerJobOverride> = overrides
        .iter()
        .map(|o| (o.layer_name.as_str(), o))
        .collect();

    let mut internal_ops: Vec<ToolpathOperation> = Vec::new();
    for ord in &ordered {
        let p = &sheet.placements[ord.placement_idx];
        let Some(layers) = p.draw_layers.as_ref() else {
            continue;
        };
        if side.is_bottom() && p.two_sided != Some(true) {
            let has_explicit_bottom = layers.iter().any(|l| {
                matches!(
                    l.side
                        .as_deref()
                        .unwrap_or("top")
                        .trim()
                        .to_ascii_lowercase()
                        .as_str(),
                    "bottom" | "both"
                )
            });
            if !has_explicit_bottom {
                continue;
            }
        }
        for layer in layers {
            let layer_side = layer
                .side
                .as_deref()
                .unwrap_or("top")
                .trim()
                .to_ascii_lowercase();
            if side.is_bottom() {
                if layer_side != "bottom" && layer_side != "both" {
                    continue;
                }
            } else if layer_side == "bottom" {
                continue;
            }

            let lname = layer
                .layer_name
                .as_deref()
                .or(layer.name.as_deref())
                .unwrap_or("MN_Center");
            let spec = parse_layer_spec(lname, layer.r#type.as_deref());

            let (op_kind, pass_depths, final_through_z, tool) =
                if let Some(ov) = override_map.get(lname) {
                    if ov.skip {
                        continue;
                    }
                    let (dm, th) = if !ov.depth_expr.trim().is_empty() {
                        resolve_depth_expression(&ov.depth_expr, thickness)
                            .unwrap_or((ov.depth_mm, ov.through))
                    } else {
                        (ov.depth_mm, ov.through)
                    };
                    if !th && dm <= 0.0 {
                        continue;
                    }
                    let tz = if th {
                        z_levels.through_z
                    } else {
                        z_levels.z_for_depth(dm, thickness)
                    };
                    let cut_depth = (z_levels.surface_z - tz).max(0.0);
                    let mut t = if !ov.tool_number.trim().is_empty() {
                        profile.find_tool(&ov.tool_number)
                    } else {
                        spec.tool_token
                            .as_deref()
                            .map(|tok| profile.find_tool(tok))
                            .unwrap_or_else(|| profile.primary_cut_tool())
                    };
                    if ov.feed_override > 0.0 {
                        t.feed = ov.feed_override;
                    }
                    let p_expr = if ov.passes_expr.trim().is_empty() {
                        ov.passes.max(1).to_string()
                    } else {
                        ov.passes_expr.clone()
                    };
                    let depths = resolve_pass_depths(&p_expr, cut_depth);
                    let final_tz = if th { Some(z_levels.through_z) } else { None };
                    (ov.kind, depths, final_tz, t)
                } else {
                    if spec.disabled_by_zero {
                        continue;
                    }
                    let (resolved_dm, resolved_th) = if !spec.depth_expr.is_empty() {
                        resolve_depth_expression(&spec.depth_expr, thickness)
                            .unwrap_or((spec.depth_mm.unwrap_or(3.0), spec.through))
                    } else {
                        (spec.depth_mm.unwrap_or(3.0), spec.through)
                    };
                    // Value = 0 Rule: explicit depth == 0 disables operation
                    if !resolved_th && resolved_dm <= 0.0 {
                        continue;
                    }
                    let tz = if resolved_th {
                        z_levels.through_z
                    } else {
                        z_levels.z_for_depth(resolved_dm, thickness)
                    };
                    let cut_depth = (z_levels.surface_z - tz).max(0.0);
                    let t = spec
                        .tool_token
                        .as_deref()
                        .map(|tok| profile.find_tool(tok))
                        .unwrap_or_else(|| profile.primary_cut_tool());
                    let p_cnt = t.effective_passes();
                    let p_expr = if spec.passes_expr.is_empty() {
                        p_cnt.to_string()
                    } else {
                        spec.passes_expr.clone()
                    };
                    let depths = resolve_pass_depths(&p_expr, cut_depth);
                    let final_tz = if resolved_th {
                        Some(z_levels.through_z)
                    } else {
                        None
                    };
                    (spec.kind, depths, final_tz, t)
                };

            if side.is_bottom()
                && (final_through_z.is_some()
                    || matches!(
                        op_kind,
                        OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine
                    ))
            {
                continue;
            }

            let mut moves = Vec::new();
            if let Some(paths) = layer.paths.as_ref() {
                for dp in paths {
                    let mut sheet_pts: Vec<[f64; 2]> = dp
                        .points
                        .iter()
                        .map(|c| {
                            let sx = p.x + c[0];
                            let sy = p.y + c[1];
                            if side.is_bottom() {
                                [board_w - sx, sy]
                            } else {
                                [sx, sy]
                            }
                        })
                        .collect();
                    if dp.closed == Some(true) && sheet_pts.len() >= 3 {
                        let f = sheet_pts[0];
                        let l = sheet_pts[sheet_pts.len() - 1];
                        let gap = (f[0] - l[0]).hypot(f[1] - l[1]);
                        if gap > 1e-4 && gap <= 0.65 {
                            sheet_pts.push(f);
                        }
                    }
                    let is_point =
                        dp.geometry_kind.as_deref() == Some("point") && sheet_pts.len() == 1;
                    if sheet_pts.len() >= 2 || is_point {
                        emit_path_passes_depths(
                            &mut moves,
                            &sheet_pts,
                            z_levels,
                            &pass_depths,
                            final_through_z,
                            &tool,
                        );
                    }
                }
            }
            if !moves.is_empty() {
                internal_ops.push(ToolpathOperation {
                    stt: ord.stt,
                    part_name: ord.part_name.clone(),
                    layer_name: lname.to_string(),
                    kind: op_kind,
                    tool,
                    moves,
                });
            }
        }
    }

    // Sort internal ops cleanly by priority_first, override priority, then op priority, tool, STT
    internal_ops.sort_by(|a, b| {
        let rank = |k: OpKind| match k {
            OpKind::MarkSquare | OpKind::Drill => 0u8,
            OpKind::Pocket | OpKind::PocketOffset | OpKind::Lamello => 1,
            OpKind::Inside => 2,
            OpKind::Center => 3,
            OpKind::CommonLine | OpKind::OuterCut | OpKind::OuterCutCw => 4,
        };
        let ov_a = override_map.get(a.layer_name.as_str()).copied();
        let ov_b = override_map.get(b.layer_name.as_str()).copied();
        let first_a = ov_a.is_some_and(|o| o.priority_first);
        let first_b = ov_b.is_some_and(|o| o.priority_first);
        let prio_a = ov_a.map_or(usize::MAX, |o| o.priority);
        let prio_b = ov_b.map_or(usize::MAX, |o| o.priority);
        first_b
            .cmp(&first_a)
            .then_with(|| prio_a.cmp(&prio_b))
            .then_with(|| rank(a.kind).cmp(&rank(b.kind)))
            .then_with(|| a.tool.numeric_code().cmp(&b.tool.numeric_code()))
            .then_with(|| a.stt.cmp(&b.stt))
    });

    let mut operations = internal_ops;

    // Canonical BOTTOM squaring cut (`MN_Smarksquare`): runs FIRST on every 2-sided BOTTOM sheet
    // unless disabled via `profile.skip_outer_cut`, `override.skip`, or `Value = 0` depth.
    let mark_sq_ov = override_map.get(MARK_SQUARE_LAYER_KEY).copied();
    let (msq_dm, msq_th) = mark_sq_ov
        .map(|o| {
            if !o.depth_expr.trim().is_empty() {
                resolve_depth_expression(&o.depth_expr, thickness)
                    .unwrap_or((o.depth_mm, o.through))
            } else {
                (o.depth_mm, o.through)
            }
        })
        .unwrap_or((thickness, true));
    let mark_sq_disabled = mark_sq_ov.is_some_and(|o| o.skip || (!msq_th && msq_dm <= 0.0));
    if side.is_bottom()
        && sheet_has_bottom_side(sheet)
        && !profile.skip_outer_cut
        && !mark_sq_disabled
    {
        let mut msq_tool = mark_sq_ov
            .filter(|o| !o.tool_number.trim().is_empty())
            .map(|o| profile.find_tool(&o.tool_number))
            .unwrap_or_else(|| profile.primary_cut_tool());
        if let Some(o) = mark_sq_ov
            && o.feed_override > 0.0
        {
            msq_tool.feed = o.feed_override;
        }
        if let Some(pts) = mark_square_toolpath_points(board_w, board_h, msq_tool.diameter) {
            let target_z = if msq_th {
                z_levels.through_z
            } else {
                z_levels.z_for_depth(msq_dm, thickness)
            };
            let cut_depth = (z_levels.surface_z - target_z).max(0.0);
            let base_passes = mark_sq_ov
                .map(|o| o.passes.max(1))
                .unwrap_or_else(|| msq_tool.effective_passes());
            let pass_depths: Vec<f64> = mark_sq_ov
                .filter(|o| !o.passes_expr.trim().is_empty())
                .map(|o| resolve_pass_depths(&o.passes_expr, cut_depth))
                .unwrap_or_else(|| {
                    (1..=base_passes)
                        .map(|i| cut_depth * (i as f64) / (base_passes as f64))
                        .collect()
                });
            let mut moves = Vec::new();
            emit_path_passes_depths(
                &mut moves,
                &pts,
                z_levels,
                &pass_depths,
                if msq_th {
                    Some(z_levels.through_z)
                } else {
                    None
                },
                &msq_tool,
            );
            if !moves.is_empty() {
                operations.insert(
                    0,
                    ToolpathOperation {
                        stt: 0,
                        part_name: "CatLayGoc".into(),
                        layer_name: MARK_SQUARE_LAYER_KEY.into(),
                        kind: OpKind::MarkSquare,
                        tool: msq_tool,
                        moves,
                    },
                );
            }
        }
    }
    let outer_ov = override_map.get(OUTER_CUT_LAYER_KEY).copied();
    let (outer_dm, outer_th) = outer_ov
        .map(|o| {
            if !o.depth_expr.trim().is_empty() {
                resolve_depth_expression(&o.depth_expr, thickness)
                    .unwrap_or((o.depth_mm, o.through))
            } else {
                (o.depth_mm, o.through)
            }
        })
        .unwrap_or((thickness, true));
    let outer_disabled = outer_ov.is_some_and(|o| o.skip || (!outer_th && outer_dm <= 0.0));

    if !side.is_bottom() && !profile.skip_outer_cut && !outer_disabled {
        let mut cut_tool = outer_ov
            .filter(|o| !o.tool_number.trim().is_empty())
            .map(|o| profile.find_tool(&o.tool_number))
            .unwrap_or_else(|| profile.primary_cut_tool());
        if let Some(o) = outer_ov
            && o.feed_override > 0.0
        {
            cut_tool.feed = o.feed_override;
        }
        let ccw = match outer_ov.map(|o| o.kind) {
            Some(OpKind::OuterCutCw) => false,
            Some(OpKind::OuterCut) => true,
            _ => !profile.cut_direction.trim().eq_ignore_ascii_case("clockwise"),
        };
        let outer_kind = outer_ov
            .filter(|o| o.kind == OpKind::OuterCutCw)
            .map_or(OpKind::OuterCut, |o| o.kind);
        let outer_target_z = if outer_th {
            z_levels.through_z
        } else {
            z_levels.z_for_depth(outer_dm, thickness)
        };
        let base_passes = outer_ov
            .map(|o| o.passes.max(1))
            .unwrap_or_else(|| cut_tool.effective_passes());
        let merge_enabled = profile.merge_cut_paths && layout.merge_cut_paths;
        let mut seen_common_edges: HashSet<EdgeKey> = HashSet::new();

        // Phase 2: strictly follow STT 1..=N order (`[INV_STT_PREVIEW_GCODE_001]` Rule 1 & Rule 4)
        for ord in &ordered {
            let p = &sheet.placements[ord.placement_idx];
            let ring = placement_sheet_contour(p, ccw);
            if ring.len() < 4 {
                continue;
            }
            let double_small = ord.is_single && profile.small_parts_double_cut;
            let passes = if double_small {
                base_passes.max(2)
            } else {
                base_passes
            };

            let mut moves = Vec::new();

            // `[INV_STT_PREVIEW_GCODE_001]` Rule 4: Isolate Rank 1 (`is_single`) from Common-Line edge deduplication!
            if merge_enabled && !ord.is_single {
                let mut active_chain: Vec<[f64; 2]> = Vec::new();
                for seg in ring.windows(2) {
                    let key = quantized_edge_key(seg[0], seg[1]);
                    if seen_common_edges.insert(key) {
                        if active_chain.is_empty() {
                            active_chain.push(seg[0]);
                            active_chain.push(seg[1]);
                        } else {
                            let last = active_chain[active_chain.len() - 1];
                            if (last[0] - seg[0][0]).hypot(last[1] - seg[0][1]) <= 0.1 {
                                active_chain.push(seg[1]);
                            } else {
                                emit_path_passes(
                                    &mut moves,
                                    &active_chain,
                                    z_levels,
                                    outer_target_z,
                                    passes,
                                    &cut_tool,
                                );
                                active_chain.clear();
                                active_chain.push(seg[0]);
                                active_chain.push(seg[1]);
                            }
                        }
                    } else if !active_chain.is_empty() {
                        emit_path_passes(
                            &mut moves,
                            &active_chain,
                            z_levels,
                            outer_target_z,
                            passes,
                            &cut_tool,
                        );
                        active_chain.clear();
                    }
                }
                if !active_chain.is_empty() {
                    emit_path_passes(
                        &mut moves,
                        &active_chain,
                        z_levels,
                        outer_target_z,
                        passes,
                        &cut_tool,
                    );
                }
                if !moves.is_empty() {
                    operations.push(ToolpathOperation {
                        stt: ord.stt,
                        part_name: ord.part_name.clone(),
                        layer_name: "MN_OuterCut_CommonLine".into(),
                        kind: OpKind::CommonLine,
                        tool: cut_tool.clone(),
                        moves,
                    });
                }
            } else {
                if profile.final_pass > 0.01
                    && (profile.apply_final_pass_all || !ord.is_single)
                    && thickness > profile.final_pass + 0.5
                    && outer_th
                {
                    let rough_z = z_levels.z_for_depth(thickness - profile.final_pass, thickness);
                    emit_path_passes(&mut moves, &ring, z_levels, rough_z, passes, &cut_tool);
                    emit_path_passes(
                        &mut moves,
                        &ring,
                        z_levels,
                        outer_target_z,
                        1,
                        &cut_tool,
                    );
                } else {
                    let cut_depth = (z_levels.surface_z - outer_target_z).max(0.0);
                    let outer_depths = outer_ov
                        .filter(|o| !o.passes_expr.trim().is_empty())
                        .map(|o| resolve_pass_depths(&o.passes_expr, cut_depth))
                        .unwrap_or_else(|| {
                            (1..=passes)
                                .map(|i| cut_depth * (i as f64) / (passes as f64))
                                .collect()
                        });
                    emit_path_passes_depths(
                        &mut moves,
                        &ring,
                        z_levels,
                        &outer_depths,
                        if outer_th { Some(outer_target_z) } else { None },
                        &cut_tool,
                    );
                }
                operations.push(ToolpathOperation {
                    stt: ord.stt,
                    part_name: ord.part_name.clone(),
                    layer_name: OUTER_CUT_LAYER_KEY.into(),
                    kind: outer_kind,
                    tool: cut_tool.clone(),
                    moves,
                });
            }
        }
    }

    let mut total_cut = 0.0_f64;
    let mut total_rapid = 0.0_f64;
    let mut prev = [0.0_f64, 0.0, z_levels.safe_z];
    for op in &operations {
        for mv in &op.moves {
            let cur = mv.pos3();
            let dist = ((cur[0] - prev[0]).powi(2)
                + (cur[1] - prev[1]).powi(2)
                + (cur[2] - prev[2]).powi(2))
            .sqrt();
            if mv.is_cut() {
                total_cut += dist;
            } else {
                total_rapid += dist;
            }
            prev = cur;
        }
    }

    SheetToolpathPlan {
        material: layout.material.clone(),
        thickness,
        sheet_index: sheet.index,
        side,
        board_width: board_w,
        board_height: board_h,
        origin_dx,
        origin_dy,
        z_levels,
        ordered_placements: ordered,
        operations,
        total_cut_length_mm: total_cut,
        total_rapid_length_mm: total_rapid,
    }
}
