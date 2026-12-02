//! Pure Rust port of `formula_math.mjs` (MN_Door Formula Engine, Layer Naming & 2D CAD Math).

#![forbid(unsafe_code)]

use crate::js::{as_number, is_undefined, math_round, number, number_to_string};
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub prefix: String,
    pub tool_token: String,
    pub clean_tool: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArcGeometry {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub a1: f64,
    pub a2: f64,
    pub a_mid: f64,
    pub mid_x: f64,
    pub mid_y: f64,
}

fn js_is_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) => true,
        Value::Object(o) => {
            if is_undefined(v) {
                return false;
            }
            if let Some(x) = as_number(v) {
                return x != 0.0 && !x.is_nan();
            }
            let _ = o;
            true
        }
    }
}

fn js_to_string(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => if *b { "true" } else { "false" }.into(),
        Value::Number(n) => number_to_string(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => s.clone(),
        Value::Array(arr) => arr
            .iter()
            .map(|el| match el {
                Value::Null => String::new(),
                _ if is_undefined(el) => String::new(),
                _ => js_to_string(el),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => {
            if is_undefined(v) {
                "undefined".into()
            } else if let Some(x) = as_number(v) {
                number_to_string(x)
            } else {
                "[object Object]".into()
            }
        }
    }
}

fn js_to_number(v: &Value) -> f64 {
    match v {
        Value::Null | Value::Bool(false) => 0.0,
        Value::Bool(true) => 1.0,
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else if t == "Infinity" || t == "+Infinity" {
                f64::INFINITY
            } else if t == "-Infinity" {
                f64::NEG_INFINITY
            } else {
                t.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        Value::Array(arr) => match arr.as_slice() {
            [] => 0.0,
            [single] => js_to_number(single),
            _ => f64::NAN,
        },
        Value::Object(_) => as_number(v).unwrap_or(f64::NAN),
    }
}

fn js_or_empty(v: &Value) -> String {
    if js_is_truthy(v) {
        js_to_string(v)
    } else {
        String::new()
    }
}

fn json_finite_or_null(x: f64) -> Value {
    if x.is_finite() {
        number(x)
    } else {
        Value::Null
    }
}

/// Core strongly-typed formula evaluator (zero eval, recursive-descent, max depth 20).
pub fn eval_formula_map(
    source: &str,
    vars: &std::collections::HashMap<String, f64>,
) -> Result<f64, String> {
    let vars_val = Value::Object(vars.iter().map(|(k, v)| (k.clone(), json!(*v))).collect());
    eval_formula_raw(source, &vars_val)
}

fn eval_formula_raw(source: &str, vars: &Value) -> Result<f64, String> {
    let raw = source.trim().to_uppercase();
    if raw.is_empty() {
        return Err("Error: empty".into());
    }
    let valid_char = |c: char| {
        c.is_ascii_alphanumeric()
            || matches!(
                c,
                '_' | '.' | ',' | '+' | '-' | '*' | '/' | '(' | ')' | '=' | '<' | '>' | '!'
            )
            || c.is_whitespace()
    };
    if !raw.chars().all(valid_char) {
        return Err("Error: bad_char".into());
    }

    let cleaned: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let text = if !cleaned.contains("IF(") {
        cleaned.replace(',', ".")
    } else {
        let bytes = cleaned.as_bytes();
        let mut out = String::with_capacity(bytes.len());
        for (i, &b) in bytes.iter().enumerate() {
            if b == b','
                && i > 0
                && i + 1 < bytes.len()
                && bytes[i - 1].is_ascii_digit()
                && bytes[i + 1].is_ascii_digit()
            {
                out.push('.');
            } else {
                out.push(b as char);
            }
        }
        out
    };

    let mut parser = FormulaParser {
        bytes: text.as_bytes(),
        idx: 0,
        depth: 0,
        vars,
    };
    let result = parser.parse_comparison()?;
    if parser.idx != parser.bytes.len() || !result.is_finite() {
        return Err("Error: trailing".into());
    }
    Ok(result)
}

struct FormulaParser<'a> {
    bytes: &'a [u8],
    idx: usize,
    depth: usize,
    vars: &'a Value,
}

impl<'a> FormulaParser<'a> {
    fn ch(&self) -> Option<u8> {
        self.bytes.get(self.idx).copied()
    }

    fn eat(&mut self, tok: &[u8]) -> bool {
        if self.bytes[self.idx..].starts_with(tok) {
            self.idx += tok.len();
            true
        } else {
            false
        }
    }

    fn guard_depth(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > 20 {
            return Err("Error: max_depth".into());
        }
        Ok(())
    }

    fn parse_number(&mut self) -> Result<f64, String> {
        let start = self.idx;
        let mut dot = false;
        while let Some(b) = self.ch() {
            if b.is_ascii_digit() || (!dot && b == b'.') {
                if b == b'.' {
                    dot = true;
                }
                self.idx += 1;
            } else {
                break;
            }
        }
        if self.idx == start {
            return Err("Error: num".into());
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.idx])
            .map_err(|_| "Error: nan".to_string())?;
        let n = slice.parse::<f64>().map_err(|_| "Error: nan".to_string())?;
        if !n.is_finite() {
            return Err("Error: nan".into());
        }
        Ok(n)
    }

    fn parse_ident(&mut self) -> Result<f64, String> {
        let start = self.idx;
        while let Some(b) = self.ch() {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.idx += 1;
            } else {
                break;
            }
        }
        let name = std::str::from_utf8(&self.bytes[start..self.idx])
            .map_err(|_| "Error: bad_char".to_string())?;
        if name == "IF" {
            if !self.eat(b"(") {
                return Err("Error: if_open".into());
            }
            let cond = self.parse_comparison()?;
            if !self.eat(b",") && !self.eat(b";") {
                return Err("Error: if_sep1".into());
            }
            let t_val = self.parse_comparison()?;
            if !self.eat(b",") && !self.eat(b";") {
                return Err("Error: if_sep2".into());
            }
            let f_val = self.parse_comparison()?;
            if !self.eat(b")") {
                return Err("Error: if_close".into());
            }
            self.depth = self.depth.saturating_sub(1);
            return Ok(if cond != 0.0 && !cond.is_nan() {
                t_val
            } else {
                f_val
            });
        }

        let lower = name.to_ascii_lowercase();
        let val = match self.vars {
            Value::Null => {
                return Err("TypeError: Cannot convert undefined or null to object".into());
            }
            Value::Object(map) => map.get(&lower).map(js_to_number),
            Value::Array(arr) => lower
                .parse::<usize>()
                .ok()
                .and_then(|i| arr.get(i))
                .map(js_to_number),
            _ => None,
        };
        val.ok_or_else(|| format!("Error: unknown_var_{lower}"))
    }

    fn parse_factor(&mut self) -> Result<f64, String> {
        self.guard_depth()?;
        let res = if self.eat(b"+") {
            self.parse_factor()
        } else if self.eat(b"-") {
            self.parse_factor().map(|v| -v)
        } else if self.eat(b"(") {
            let inner = self.parse_comparison()?;
            if !self.eat(b")") {
                return Err("Error: paren".into());
            }
            Ok(inner)
        } else if self
            .ch()
            .is_some_and(|b| b.is_ascii_uppercase() || b == b'_')
        {
            self.parse_ident()
        } else {
            self.parse_number()
        };
        self.depth = self.depth.saturating_sub(1);
        res
    }

    fn parse_term(&mut self) -> Result<f64, String> {
        let mut val = self.parse_factor()?;
        while self.idx < self.bytes.len() {
            if self.eat(b"*") {
                val *= self.parse_factor()?;
            } else if self.eat(b"/") {
                let d = self.parse_factor()?;
                if d == 0.0 {
                    return Err("Error: div0".into());
                }
                val /= d;
            } else {
                break;
            }
        }
        Ok(val)
    }

    fn parse_expr(&mut self) -> Result<f64, String> {
        let mut val = self.parse_term()?;
        while self.idx < self.bytes.len() {
            if self.eat(b"+") {
                val += self.parse_term()?;
            } else if self.eat(b"-") {
                val -= self.parse_term()?;
            } else {
                break;
            }
        }
        Ok(val)
    }

    fn parse_comparison(&mut self) -> Result<f64, String> {
        let left = self.parse_expr()?;
        for op in [
            b"<=".as_slice(),
            b">=",
            b"<>",
            b"!=",
            b"==",
            b"=",
            b"<",
            b">",
        ] {
            if self.eat(op) {
                let right = self.parse_expr()?;
                let hit = match op {
                    b"=" | b"==" => (left - right).abs() < 1e-6,
                    b"<>" | b"!=" => (left - right).abs() >= 1e-6,
                    b"<" => left < right,
                    b"<=" => left <= right,
                    b">" => left > right,
                    b">=" => left >= right,
                    _ => false,
                };
                return Ok(if hit { 1.0 } else { 0.0 });
            }
        }
        Ok(left)
    }
}

/// Port of `evaluateFormula` (`formula_math.mjs:6`).
pub fn evaluate_formula(source: Value, vars_json: Value) -> Result<Value, String> {
    let vars = if js_is_truthy(&vars_json) {
        let txt = js_to_string(&vars_json);
        serde_json::from_str::<Value>(&txt).map_err(|e| format!("SyntaxError: {e}"))?
    } else {
        Value::Object(Default::default())
    };
    let raw_src = match &source {
        Value::Null => String::new(),
        _ if is_undefined(&source) => String::new(),
        _ => js_to_string(&source),
    };
    let result = eval_formula_raw(&raw_src, &vars)?;
    Ok(number(result))
}

pub fn strip_vn_accents_str(input: &str) -> String {
    let replaced: String = input
        .chars()
        .map(|c| match c {
            'Đ' => 'D',
            'đ' => 'd',
            _ => c,
        })
        .collect();
    replaced
        .nfd()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .collect()
}

/// Port of `stripVnAccents` (`formula_math.mjs:123`).
pub fn strip_vn_accents(str_val: Value) -> Result<Value, String> {
    Ok(Value::String(strip_vn_accents_str(&js_or_empty(&str_val))))
}

pub fn fmt_job_depth_num(n_in: f64) -> String {
    let n = if !n_in.is_finite() || n_in < 0.0 {
        0.0
    } else {
        n_in
    };
    let r = math_round(n * 100.0) / 100.0;
    if r == 0.0 {
        "0".into()
    } else {
        number_to_string(r)
    }
}

/// Port of `fmtJobDepth` (`formula_math.mjs:131`).
pub fn fmt_job_depth(val: Value) -> Result<Value, String> {
    Ok(Value::String(fmt_job_depth_num(js_to_number(&val))))
}

fn match_t_tool(raw: &str) -> Option<String> {
    let b = raw.as_bytes();
    if b.is_empty() || !b[0].eq_ignore_ascii_case(&b't') {
        return None;
    }
    let mut i = 1;
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'-' | b'_') {
        i += 1;
    }
    let digits = &raw[i..];
    if !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit()) {
        let num = digits.parse::<f64>().unwrap_or(f64::INFINITY);
        return Some(format!("T{}", number_to_string(num)));
    }
    None
}

fn match_d_tool(raw: &str) -> Option<String> {
    let mut s = raw;
    if let Some(first) = s.as_bytes().first()
        && first.eq_ignore_ascii_case(&b'd')
    {
        s = s[1..].trim_start_matches([' ', '\t', '-', '_']);
    }
    if s.len() >= 2 && s[s.len() - 2..].eq_ignore_ascii_case("mm") {
        s = s[..s.len() - 2].trim_end_matches(|c: char| c.is_ascii_whitespace());
    }
    let num = parse_positive_decimal(s)?;
    Some(format!("D{}", fmt_job_depth_num(num)))
}

fn parse_positive_decimal(s: &str) -> Option<f64> {
    if s.is_empty() {
        return None;
    }
    let (int_p, frac_p) = match s.split_once('.') {
        Some((a, b)) => {
            if a.is_empty()
                || b.is_empty()
                || !a.bytes().all(|c| c.is_ascii_digit())
                || !b.bytes().all(|c| c.is_ascii_digit())
            {
                return None;
            }
            (a, Some(b))
        }
        None => {
            if !s.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            (s, None)
        }
    };
    let _ = (int_p, frac_p);
    s.parse::<f64>().ok()
}

fn is_tool_tail(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 2 {
        return false;
    }
    if b[0].eq_ignore_ascii_case(&b't') {
        return b[1..].iter().all(|c| c.is_ascii_digit());
    }
    if b[0].eq_ignore_ascii_case(&b'd') {
        return parse_positive_decimal(&s[1..]).is_some();
    }
    false
}

pub fn parse_tool_spec_str(tool_str: &str) -> ToolSpec {
    let raw = tool_str.trim();
    if raw.is_empty() {
        return ToolSpec {
            prefix: "Door".into(),
            tool_token: "T1".into(),
            clean_tool: "T1".into(),
        };
    }
    if let Some(t_tok) = match_t_tool(raw) {
        return ToolSpec {
            prefix: "Door".into(),
            tool_token: t_tok.clone(),
            clean_tool: t_tok,
        };
    }
    if let Some(d_tok) = match_d_tool(raw) {
        return ToolSpec {
            prefix: "Door".into(),
            tool_token: d_tok.clone(),
            clean_tool: d_tok,
        };
    }

    let ascii = strip_vn_accents_str(raw);
    let parts: Vec<&str> = ascii
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() >= 2 {
        let tail = parts[parts.len() - 1];
        if is_tool_tail(tail) {
            let joined = parts[..parts.len() - 1].join("").replace('.', "");
            let prefix = if joined.is_empty() {
                "Door".into()
            } else {
                joined
            };
            let mut chars = tail.chars();
            let tok = match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            };
            return ToolSpec {
                prefix,
                tool_token: tok,
                clean_tool: raw.into(),
            };
        }
    }

    let pref: String = ascii
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    ToolSpec {
        prefix: if pref.is_empty() { "Door".into() } else { pref },
        tool_token: String::new(),
        clean_tool: raw.into(),
    }
}

/// Port of `parseToolSpec` (`formula_math.mjs:138`).
pub fn parse_tool_spec(tool_str: Value) -> Result<Value, String> {
    let spec = parse_tool_spec_str(&js_or_empty(&tool_str));
    let s = serde_json::to_string(&json!({
        "prefix": spec.prefix,
        "toolToken": spec.tool_token,
        "cleanTool": spec.clean_tool
    }))
    .map_err(|e| e.to_string())?;
    Ok(Value::String(s))
}

pub fn build_mn_layer_name_str(tool_str: &str, job_key: &str, depth_val: f64) -> String {
    let action = match job_key {
        "inside" => "in",
        "pocket" => "pocket",
        _ => "line",
    };
    let spec = parse_tool_spec_str(tool_str);
    let dp = if depth_val.is_finite() {
        depth_val
    } else {
        0.0
    };
    format!(
        "MN_{}_{}_{}S{}",
        spec.prefix,
        action,
        spec.tool_token,
        fmt_job_depth_num(dp)
    )
}

/// Port of `buildMnDesignLayerName` (`formula_math.mjs:169`).
pub fn build_mn_design_layer_name(
    tool_str: Value,
    job_key: Value,
    depth_val: Value,
) -> Result<Value, String> {
    let jk = match &job_key {
        Value::String(s) => s.as_str(),
        _ => "",
    };
    let dp = match &depth_val {
        Value::Null => 0.0,
        _ if is_undefined(&depth_val) => 0.0,
        Value::String(s) if s.is_empty() => 0.0,
        _ => {
            let n = js_to_number(&depth_val);
            if n.is_finite() { n } else { 0.0 }
        }
    };
    Ok(Value::String(build_mn_layer_name_str(
        &js_or_empty(&tool_str),
        jk,
        dp,
    )))
}

pub fn compute_arc_geometry_typed(
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    bulge: f64,
) -> Option<ArcGeometry> {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let chord = dx.hypot(dy);
    if chord < 0.01 || bulge.abs() < 0.01 {
        return None;
    }
    let sagitta = bulge.abs();
    let r = (chord * chord) / (8.0 * sagitta) + sagitta / 2.0;
    let mx = (x1 + x2) / 2.0;
    let my = (y1 + y2) / 2.0;
    let nx = -dy / chord;
    let ny = dx / chord;
    let sign = if bulge >= 0.0 { 1.0 } else { -1.0 };
    let dist_to_center = r - sagitta;
    let cx = mx - nx * sign * dist_to_center;
    let cy = my - ny * sign * dist_to_center;
    let a1 = (y1 - cy).atan2(x1 - cx);
    let a2 = (y2 - cy).atan2(x2 - cx);
    let mid_x = mx + nx * bulge;
    let mid_y = my + ny * bulge;
    let a_mid = (mid_y - cy).atan2(mid_x - cx);
    Some(ArcGeometry {
        cx,
        cy,
        r,
        a1,
        a2,
        a_mid,
        mid_x,
        mid_y,
    })
}

/// Port of `computeArcGeometry` (`formula_math.mjs:176`).
pub fn compute_arc_geometry(
    x1: Value,
    y1: Value,
    x2: Value,
    y2: Value,
    bulge: Value,
) -> Result<Value, String> {
    let g = compute_arc_geometry_typed(
        js_to_number(&x1),
        js_to_number(&y1),
        js_to_number(&x2),
        js_to_number(&y2),
        js_to_number(&bulge),
    );
    let out = match g {
        None => "null".to_string(),
        Some(g) => serde_json::to_string(&json!({
            "cx": json_finite_or_null(g.cx),
            "cy": json_finite_or_null(g.cy),
            "r": json_finite_or_null(g.r),
            "a1": json_finite_or_null(g.a1),
            "a2": json_finite_or_null(g.a2),
            "aMid": json_finite_or_null(g.a_mid),
            "midX": json_finite_or_null(g.mid_x),
            "midY": json_finite_or_null(g.mid_y)
        }))
        .map_err(|e| e.to_string())?,
    };
    Ok(Value::String(out))
}

pub fn calc_bulge_f64(x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) -> f64 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = dx.hypot(dy);
    if len < 0.01 {
        return 0.0;
    }
    (x3 - (x1 + x2) / 2.0) * (-dy / len) + (y3 - (y1 + y2) / 2.0) * (dx / len)
}

/// Port of `calcBulge` (`formula_math.mjs:199`).
pub fn calc_bulge(
    x1: Value,
    y1: Value,
    x2: Value,
    y2: Value,
    x3: Value,
    y3: Value,
) -> Result<Value, String> {
    Ok(number(calc_bulge_f64(
        js_to_number(&x1),
        js_to_number(&y1),
        js_to_number(&x2),
        js_to_number(&y2),
        js_to_number(&x3),
        js_to_number(&y3),
    )))
}

#[allow(clippy::too_many_arguments)]
pub fn seg_intersects_box_bool(
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
) -> bool {
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    let dx = x2 - x1;
    let dy = y2 - y1;
    let p = [-dx, dx, -dy, dy];
    let q = [x1 - min_x, max_x - x1, y1 - min_y, max_y - y1];
    for i in 0..4 {
        if p[i].abs() < 1e-8 {
            if q[i] < 0.0 {
                return false;
            }
        } else {
            let r = q[i] / p[i];
            if p[i] < 0.0 {
                if r > t1 {
                    return false;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return false;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    t0 <= t1
}

/// Port of `segIntersectsBox` (`formula_math.mjs:207`).
#[allow(clippy::too_many_arguments)]
pub fn seg_intersects_box(
    x1: Value,
    y1: Value,
    x2: Value,
    y2: Value,
    min_x: Value,
    min_y: Value,
    max_x: Value,
    max_y: Value,
) -> Result<Value, String> {
    Ok(Value::Bool(seg_intersects_box_bool(
        js_to_number(&x1),
        js_to_number(&y1),
        js_to_number(&x2),
        js_to_number(&y2),
        js_to_number(&min_x),
        js_to_number(&min_y),
        js_to_number(&max_x),
        js_to_number(&max_y),
    )))
}

pub fn dist_to_segment_f64(px: f64, py: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let vx = x2 - x1;
    let vy = y2 - y1;
    let len2 = vx * vx + vy * vy;
    if len2 == 0.0 {
        return (px - x1).hypot(py - y1);
    }
    let t = (((px - x1) * vx + (py - y1) * vy) / len2).clamp(0.0, 1.0);
    (px - (x1 + t * vx)).hypot(py - (y1 + t * vy))
}

/// Port of `distToSegment` (`formula_math.mjs:231`).
pub fn dist_to_segment(
    px: Value,
    py: Value,
    x1: Value,
    y1: Value,
    x2: Value,
    y2: Value,
) -> Result<Value, String> {
    Ok(number(dist_to_segment_f64(
        js_to_number(&px),
        js_to_number(&py),
        js_to_number(&x1),
        js_to_number(&y1),
        js_to_number(&x2),
        js_to_number(&y2),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn formula_if_and_commas() {
        let mut vars = HashMap::new();
        vars.insert("w".into(), 906.0);
        vars.insert("cv".into(), 120.0);
        vars.insert("k".into(), 900.0);
        vars.insert("a".into(), 12.5);
        vars.insert("b".into(), 8.5);
        assert_eq!(eval_formula_map("w - 2*cv", &vars), Ok(666.0));
        assert_eq!(eval_formula_map("IF(w>=k,a,b)", &vars), Ok(12.5));
        assert_eq!(eval_formula_map("IF(w<k,a,b)", &vars), Ok(8.5));
        assert_eq!(eval_formula_map("1,5 + 2,5", &vars), Ok(4.0));
        assert!(eval_formula_map("1/0", &vars).is_err());
    }

    #[test]
    fn layer_naming_preserves_zero() {
        assert_eq!(
            build_mn_layer_name_str("D6", "pocket", 0.0),
            "MN_Door_pocket_D6S0"
        );
        assert_eq!(
            build_mn_layer_name_str("MN_lấy dao số 1 T1", "center", 3.5),
            "MN_MNlaydaoso1_line_T1S3.5"
        );
    }

    #[test]
    fn arc_and_marquee_math() {
        let g = compute_arc_geometry_typed(100.0, 200.0, 500.0, 200.0, 80.0);
        assert!(g.is_some());
        if let Some(arc) = g {
            assert!((arc.mid_x - 300.0).abs() < 1e-6);
            assert!((arc.mid_y - 280.0).abs() < 1e-6);
        }
        assert!(seg_intersects_box_bool(
            0.0, 0.0, 100.0, 100.0, 20.0, 20.0, 80.0, 80.0
        ));
        assert!(!seg_intersects_box_bool(
            0.0, 0.0, 10.0, 10.0, 20.0, 20.0, 80.0, 80.0
        ));
        assert!((dist_to_segment_f64(50.0, 30.0, 0.0, 0.0, 100.0, 0.0) - 30.0).abs() < 1e-9);
    }
}
