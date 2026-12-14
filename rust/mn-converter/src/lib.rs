//! Pure Rust port of `MN_Door::Converter` (`converter.rb`) + pure-Rust DXF import.

#![forbid(unsafe_code)]

pub mod dxf_import;
pub mod md5;

use mn_door_model::{DoorParams, DoorTemplate, DoorVariable, JobConfig, Shape};
use serde::{Deserialize, Serialize};
use serde_json::Map;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum CadPrim {
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        #[serde(default)]
        layer: String,
        #[serde(default)]
        blk: String,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        #[serde(default)]
        layer: String,
        #[serde(default)]
        blk: String,
    },
    Arc {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        mx: f64,
        my: f64,
        cx: f64,
        cy: f64,
        r: f64,
        #[serde(default)]
        layer: String,
        #[serde(default)]
        blk: String,
    },
}

impl CadPrim {
    pub fn layer(&self) -> &str {
        match self {
            Self::Line { layer, .. } | Self::Circle { layer, .. } | Self::Arc { layer, .. } => {
                layer
            }
        }
    }

    pub fn blk(&self) -> &str {
        match self {
            Self::Line { blk, .. } | Self::Circle { blk, .. } | Self::Arc { blk, .. } => blk,
        }
    }
}

fn norm_zero(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn round0(v: f64) -> i64 {
    if !v.is_finite() {
        return 0;
    }
    v.round() as i64
}

fn round1(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    norm_zero((v * 10.0).round() / 10.0)
}

fn round2(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    norm_zero((v * 100.0).round() / 100.0)
}

fn ruby_float_str(v: f64) -> String {
    if v == 0.0 {
        return if v.is_sign_negative() {
            "-0.0".into()
        } else {
            "0.0".into()
        };
    }
    if v.fract() == 0.0 {
        format!("{:.1}", v)
    } else {
        format!("{v}")
    }
}

pub fn calc_bulge_2d(p1: [f64; 2], p2: [f64; 2], pm: [f64; 2]) -> f64 {
    let dx = p2[0] - p1[0];
    let dy = p2[1] - p1[1];
    let len = dx.hypot(dy);
    if len < 0.01 {
        return 0.0;
    }
    let mx = (p1[0] + p2[0]) * 0.5;
    let my = (p1[1] + p2[1]) * 0.5;
    round1(((pm[0] - mx) * (-dy / len)) + ((pm[1] - my) * (dx / len)))
}

pub fn axis_aligned_rect(segs: &[([f64; 2], [f64; 2])]) -> bool {
    let mut pts = Vec::with_capacity(segs.len() * 2);
    for (p1, p2) in segs {
        let dx = (p2[0] - p1[0]).abs();
        let dy = (p2[1] - p1[1]).abs();
        if !(dx < 0.3 || dy < 0.3) {
            return false;
        }
        pts.push(*p1);
        pts.push(*p2);
    }
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for p in pts {
        let rx = round0(p[0]);
        if !xs.contains(&rx) {
            xs.push(rx);
        }
        let ry = round0(p[1]);
        if !ys.contains(&ry) {
            ys.push(ry);
        }
    }
    xs.len() == 2 && ys.len() == 2
}

pub fn build_jobs_summary_from_shapes(
    shapes: &[Shape],
    thick_mm: f64,
) -> BTreeMap<String, JobConfig> {
    let mut jobs = BTreeMap::new();
    jobs.insert(
        "center".into(),
        JobConfig {
            layer: "MN_lấy dao số 1 chạy giữa tâm sâu 5mm".into(),
            depth: Some(3.0),
            tool: Some("T1".into()),
        },
    );
    jobs.insert(
        "inside".into(),
        JobConfig {
            layer: "MN_Cắt Trong D5sz".into(),
            depth: Some(thick_mm),
            tool: Some("T1".into()),
        },
    );
    jobs.insert(
        "pocket".into(),
        JobConfig {
            layer: "MN_PhayAm5mm".into(),
            depth: Some(5.0),
            tool: Some("T2".into()),
        },
    );

    for jk in ["center", "inside", "pocket"] {
        if let Some(m) = shapes.iter().find(|s| {
            s.job.as_deref() == Some(jk) && s.layer_name.as_deref().is_some_and(|l| !l.is_empty())
        }) {
            let def = &jobs[jk];
            let updated = JobConfig {
                layer: m.layer_name.clone().unwrap_or_else(|| def.layer.clone()),
                depth: m.depth.or(def.depth),
                tool: m.tool.clone().or_else(|| def.tool.clone()),
            };
            jobs.insert(jk.into(), updated);
        }
    }
    jobs
}

pub fn detect_door_type(shapes: &[Shape]) -> String {
    if shapes.iter().any(|s| s.job.as_deref() == Some("inside")) {
        "composite_okinh".into()
    } else if shapes.iter().any(|s| s.job.as_deref() == Some("pocket")) || !shapes.is_empty() {
        "composite_soi_chi".into()
    } else {
        "composite_phang".into()
    }
}

pub fn clean_door_title(raw_name: &str) -> String {
    let s = raw_name.trim();
    if let Some(stripped) = strip_trailing_door_tag(s) {
        return stripped.trim().to_string();
    }
    s.to_string()
}

fn strip_trailing_door_tag(s: &str) -> Option<&str> {
    let lower = s.to_ascii_lowercase();
    for suffix in ["cánh)", "canh)", "door)"] {
        if lower.ends_with(suffix)
            && let Some(open_paren) = s.rfind("([")
        {
            let between = &s[open_paren + 2..s.len() - suffix.len()];
            if let Some(close_br) = between.find(']')
                && !between[..close_br].is_empty()
                && between[..close_br].bytes().all(|b| b.is_ascii_digit())
            {
                return Some(s[..open_paren].trim_end());
            }
        }
    }
    for suffix in ["cánh", "canh", "door"] {
        if lower.ends_with(suffix)
            && let Some(open_br) = s.rfind('[')
        {
            let inner = &s[open_br + 1..s.len() - suffix.len()];
            if let Some(close_br) = inner.find(']')
                && !inner[..close_br].is_empty()
                && inner[..close_br].bytes().all(|b| b.is_ascii_digit())
                && inner[close_br + 1..].trim().is_empty()
            {
                return Some(s[..open_br].trim_end());
            }
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
enum CanonEntry {
    Seg {
        st: String,
        job: String,
        p1: [i64; 2],
        p2: [i64; 2],
        bulge: f64,
    },
    Rect {
        job: String,
        x: i64,
        y: i64,
        w: i64,
        h: i64,
    },
    Circle {
        job: String,
        cx: i64,
        cy: i64,
        r: i64,
    },
    Point {
        job: String,
        x: i64,
        y: i64,
    },
    Other {
        st: String,
        job: String,
        raw: String,
    },
}

impl CanonEntry {
    fn ruby_to_s(&self) -> String {
        match self {
            Self::Seg {
                st,
                job,
                p1,
                p2,
                bulge,
            } => format!(
                "[{:?}, {:?}, [{}, {}], [{}, {}], {}]",
                st,
                job,
                p1[0],
                p1[1],
                p2[0],
                p2[1],
                ruby_float_str(*bulge)
            ),
            Self::Rect { job, x, y, w, h } => {
                format!("[\"rect\", {:?}, {}, {}, {}, {}]", job, x, y, w, h)
            }
            Self::Circle { job, cx, cy, r } => {
                format!("[\"circle\", {:?}, {}, {}, {}]", job, cx, cy, r)
            }
            Self::Point { job, x, y } => format!("[\"point\", {:?}, {}, {}]", job, x, y),
            Self::Other { st, job, raw } => format!("[{:?}, {:?}, {:?}]", st, job, raw),
        }
    }

    fn ruby_hash_key(&self) -> String {
        match self {
            Self::Seg {
                st,
                job,
                p1,
                p2,
                bulge,
            } => {
                let b = if *bulge == 0.0 { 0.0 } else { *bulge };
                format!(
                    "[{:?}, {:?}, [{}, {}], [{}, {}], {}]",
                    st,
                    job,
                    p1[0],
                    p1[1],
                    p2[0],
                    p2[1],
                    ruby_float_str(b)
                )
            }
            _ => self.ruby_to_s(),
        }
    }

    fn ruby_json(&self) -> String {
        match self {
            Self::Seg {
                st,
                job,
                p1,
                p2,
                bulge,
            } => format!(
                "[{},{},[{},{}],[{},{}],{}]",
                serde_json::to_string(st).unwrap_or_default(),
                serde_json::to_string(job).unwrap_or_default(),
                p1[0],
                p1[1],
                p2[0],
                p2[1],
                ruby_float_str(*bulge)
            ),
            Self::Rect { job, x, y, w, h } => format!(
                "[\"rect\",{},{},{},{},{}]",
                serde_json::to_string(job).unwrap_or_default(),
                x,
                y,
                w,
                h
            ),
            Self::Circle { job, cx, cy, r } => format!(
                "[\"circle\",{},{},{},{}]",
                serde_json::to_string(job).unwrap_or_default(),
                cx,
                cy,
                r
            ),
            Self::Point { job, x, y } => format!(
                "[\"point\",{},{},{}]",
                serde_json::to_string(job).unwrap_or_default(),
                x,
                y
            ),
            Self::Other { st, job, raw } => format!(
                "[{},{},{}]",
                serde_json::to_string(st).unwrap_or_default(),
                serde_json::to_string(job).unwrap_or_default(),
                serde_json::to_string(raw).unwrap_or_default()
            ),
        }
    }
}

fn canonical_shape_entry(shape: &Shape, w: f64, mirror: bool) -> CanonEntry {
    let st = shape.shape_type.clone();
    let job = shape.job.clone().unwrap_or_default();
    match st.as_str() {
        "line" | "arc" => {
            let x1 = if mirror {
                w - shape.x1.unwrap_or(0.0)
            } else {
                shape.x1.unwrap_or(0.0)
            };
            let y1 = shape.y1.unwrap_or(0.0);
            let x2 = if mirror {
                w - shape.x2.unwrap_or(0.0)
            } else {
                shape.x2.unwrap_or(0.0)
            };
            let y2 = shape.y2.unwrap_or(0.0);
            let mut bulge = shape.bulge.unwrap_or(0.0);
            if mirror {
                bulge = -bulge;
            }
            let mut p1 = [round0(x1), round0(y1)];
            let mut p2 = [round0(x2), round0(y2)];
            if p2 < p1 {
                std::mem::swap(&mut p1, &mut p2);
                bulge = -bulge;
            }
            CanonEntry::Seg {
                st,
                job,
                p1,
                p2,
                bulge: (bulge * 10.0).round() / 10.0,
            }
        }
        "rect" => {
            let rx = if mirror {
                w - shape.x.unwrap_or(0.0) - shape.w.unwrap_or(0.0)
            } else {
                shape.x.unwrap_or(0.0)
            };
            CanonEntry::Rect {
                job,
                x: round0(rx),
                y: round0(shape.y.unwrap_or(0.0)),
                w: round0(shape.w.unwrap_or(0.0)),
                h: round0(shape.h.unwrap_or(0.0)),
            }
        }
        "circle" => {
            let cx = if mirror {
                w - shape.cx.unwrap_or(0.0)
            } else {
                shape.cx.unwrap_or(0.0)
            };
            CanonEntry::Circle {
                job,
                cx: round0(cx),
                cy: round0(shape.cy.unwrap_or(0.0)),
                r: round0(shape.r.unwrap_or(0.0)),
            }
        }
        "point" => {
            let px = if mirror {
                w - shape.x.unwrap_or(0.0)
            } else {
                shape.x.unwrap_or(0.0)
            };
            CanonEntry::Point {
                job,
                x: round0(px),
                y: round0(shape.y.unwrap_or(0.0)),
            }
        }
        _ => CanonEntry::Other {
            st,
            job,
            raw: serde_json::to_string(shape).unwrap_or_default(),
        },
    }
}

pub fn dedupe_shape_indices(shapes: &[Shape], w: f64) -> Vec<usize> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (idx, s) in shapes.iter().enumerate() {
        let key = canonical_shape_entry(s, w, false).ruby_hash_key();
        if seen.insert(key) {
            out.push(idx);
        }
    }
    out
}

pub fn dedupe_shapes_list(shapes: &[Shape], w: f64) -> Vec<Shape> {
    dedupe_shape_indices(shapes, w)
        .into_iter()
        .map(|i| shapes[i].clone())
        .collect()
}

pub fn canonical_template_signature(tpl: &DoorTemplate) -> String {
    let w = tpl.params.width;
    let h = tpl.params.height;
    let t = tpl.params.thickness;

    let mut sig_norm: Vec<(String, String)> = tpl
        .shapes
        .iter()
        .map(|s| {
            let e = canonical_shape_entry(s, w, false);
            (e.ruby_to_s(), e.ruby_json())
        })
        .collect();
    sig_norm.sort_by(|a, b| a.0.cmp(&b.0));

    let mut sig_mir: Vec<(String, String)> = tpl
        .shapes
        .iter()
        .map(|s| {
            let e = canonical_shape_entry(s, w, true);
            (e.ruby_to_s(), e.ruby_json())
        })
        .collect();
    sig_mir.sort_by(|a, b| a.0.cmp(&b.0));

    let norm_s = format!(
        "[{}]",
        sig_norm
            .iter()
            .map(|x| x.0.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let mir_s = format!(
        "[{}]",
        sig_mir
            .iter()
            .map(|x| x.0.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );

    let chosen = if norm_s <= mir_s { &sig_norm } else { &sig_mir };
    let shapes_json = format!(
        "[{}]",
        chosen
            .iter()
            .map(|x| x.1.as_str())
            .collect::<Vec<_>>()
            .join(",")
    );
    let payload = format!(
        "[{},{},{},{}]",
        round0(w),
        round0(h),
        round0(t),
        shapes_json
    );
    md5::md5_hex(payload.as_bytes())
}

pub fn deduplicate_templates(list: &[DoorTemplate]) -> Vec<DoorTemplate> {
    let mut by_sig_idx: HashMap<String, usize> = HashMap::new();
    let mut ordered: Vec<DoorTemplate> = Vec::new();
    let mut dup_counts: Vec<usize> = Vec::new();

    for tpl in list {
        let mut copy = tpl.clone();
        let cleaned = clean_door_title(&copy.name);
        if !cleaned.is_empty() {
            copy.name = cleaned;
        }
        copy.shapes = dedupe_shapes_list(&copy.shapes, copy.params.width);
        let sig = canonical_template_signature(&copy);
        if let Some(&idx) = by_sig_idx.get(&sig) {
            dup_counts[idx] += 1;
        } else {
            let idx = ordered.len();
            by_sig_idx.insert(sig, idx);
            ordered.push(copy);
            dup_counts.push(1);
        }
    }

    for (tpl, cnt) in ordered.iter_mut().zip(dup_counts) {
        if cnt > 1 && !tpl.params.note.contains("giống nhau") {
            if tpl.params.note.is_empty() {
                tpl.params.note = format!("×{cnt} cánh giống nhau");
            } else {
                tpl.params.note = format!("{} · ×{cnt} cánh giống nhau", tpl.params.note);
            }
        }
    }
    ordered
}

pub fn enrich_library_templates(list: &[DoorTemplate]) -> Vec<DoorTemplate> {
    let mut seen_sig = HashSet::new();
    let mut out = Vec::with_capacity(list.len());
    for tpl in list {
        let mut copy = tpl.clone();
        let cleaned = clean_door_title(&copy.name);
        if !cleaned.is_empty() {
            copy.name = cleaned;
        }
        copy.shapes = dedupe_shapes_list(&copy.shapes, copy.params.width);
        let sig = canonical_template_signature(&copy);
        if !seen_sig.insert(sig) {
            continue;
        }
        let has_vars = !copy.variables.is_empty();
        let has_formulas = copy
            .shapes
            .iter()
            .any(|s| s.formula.as_deref().is_some_and(|f| !f.trim().is_empty()));
        if has_vars && has_formulas {
            out.push(copy);
        } else {
            parametrize_template(&mut copy);
            out.push(copy);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Role {
    Tp,
    Td,
    Ct,
    Cp,
    Cd,
    Cn,
    Rw,
    Rh,
    Bk,
    Vg,
}

impl Role {
    fn meta(self) -> (&'static str, &'static str) {
        match self {
            Self::Tp => ("tp", "Trái-Phải"),
            Self::Td => ("td", "Trên-Dưới"),
            Self::Ct => ("ct", "Cách trái"),
            Self::Cp => ("cp", "Cách phải"),
            Self::Cd => ("cd", "Cách dưới"),
            Self::Cn => ("cn", "Cách trên"),
            Self::Rw => ("rw", "Rộng ô"),
            Self::Rh => ("rh", "Cao ô"),
            Self::Bk => ("bk", "Bán kính"),
            Self::Vg => ("vg", "Độ võng"),
        }
    }
}

fn find_digits_after(haystack: &str, prefix: &str) -> Option<String> {
    let idx = haystack.find(prefix)?;
    let rest = &haystack[idx + prefix.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}

fn describe_shape_context(s: &Shape, w: f64, h: f64) -> String {
    let lname = s.layer_name.as_deref().unwrap_or("");
    let raw_tag = {
        let mut extracted = None;
        if let Some(us) = lname.find('_') {
            let lead = &lname[..us];
            let valid_lead = !lead.is_empty()
                && lead
                    .split('.')
                    .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                && lname[..us].matches('.').count() <= 1;
            if valid_lead && let Some(dash) = lname[us + 1..].find('-') {
                let seg = &lname[us + 1..us + 1 + dash];
                if !seg.is_empty() {
                    extracted = Some(seg.to_lowercase());
                }
            }
        }
        extracted.unwrap_or_else(|| lname.to_lowercase())
    };

    let tag = if raw_tag.contains("phayam") || raw_tag.contains("phay_am") {
        "Phay âm".to_string()
    } else if raw_tag.contains("baoam") || raw_tag.contains("bao_am") {
        "Bao âm".to_string()
    } else if raw_tag.contains("huynh") {
        "Huỳnh".to_string()
    } else if let Some(d) = find_digits_after(&raw_tag, "vbit") {
        format!("Chỉ V{d}")
    } else if raw_tag.contains("vbit") {
        "Chỉ V-bit".to_string()
    } else if let Some(d) = find_digits_after(&raw_tag, "dao") {
        format!("Chỉ D{d}")
    } else if raw_tag.contains("dao") {
        "Chỉ".to_string()
    } else {
        match s.job.as_deref().unwrap_or("") {
            "inside" => "Cắt trong".into(),
            "pocket" => "Phay nền".into(),
            "center" => "Chỉ tâm".into(),
            _ => "Nét".into(),
        }
    };

    match s.shape_type.as_str() {
        "rect" => {
            let rw = s.w.unwrap_or(0.0);
            let rh = s.h.unwrap_or(0.0);
            if rw > w * 0.35 && rh > h * 0.35 {
                format!("Khung {tag}")
            } else if rw <= 80.0 && rh <= 260.0 {
                format!("Ô {tag}")
            } else {
                format!("Hộp {tag}")
            }
        }
        "line" => {
            let dx = (s.x2.unwrap_or(0.0) - s.x1.unwrap_or(0.0)).abs();
            let dy = (s.y2.unwrap_or(0.0) - s.y1.unwrap_or(0.0)).abs();
            if dx <= 0.5 {
                format!("{tag} dọc")
            } else if dy <= 0.5 {
                format!("{tag} ngang")
            } else {
                format!("{tag} xiên")
            }
        }
        "circle" => format!("Tròn {tag}"),
        "arc" => format!("Vòm {tag}"),
        "point" => format!("Điểm {tag}"),
        _ => tag,
    }
}

pub fn parametrize_template(tpl: &mut DoorTemplate) {
    let w = tpl.params.width;
    let h = tpl.params.height;
    if w <= 1.0 || h <= 1.0 || tpl.shapes.is_empty() {
        return;
    }

    let mut x_vals = Vec::new();
    let mut y_vals = Vec::new();
    for s in &tpl.shapes {
        match s.shape_type.as_str() {
            "rect" => {
                let x = s.x.unwrap_or(0.0);
                let rw = s.w.unwrap_or(0.0);
                let y = s.y.unwrap_or(0.0);
                let rh = s.h.unwrap_or(0.0);
                x_vals.push(x);
                x_vals.push(x + rw);
                y_vals.push(y);
                y_vals.push(y + rh);
            }
            "line" | "arc" => {
                x_vals.push(s.x1.unwrap_or(0.0));
                x_vals.push(s.x2.unwrap_or(0.0));
                y_vals.push(s.y1.unwrap_or(0.0));
                y_vals.push(s.y2.unwrap_or(0.0));
            }
            "circle" => {
                x_vals.push(s.cx.unwrap_or(0.0));
                y_vals.push(s.cy.unwrap_or(0.0));
            }
            "point" => {
                x_vals.push(s.x.unwrap_or(0.0));
                y_vals.push(s.y.unwrap_or(0.0));
            }
            _ => {}
        }
    }

    let mut sym_x: HashSet<i64> = HashSet::new();
    for &xv in &x_vals {
        if xv <= 0.5 || xv >= w * 0.5 {
            continue;
        }
        let mirror = w - xv;
        if x_vals.iter().any(|&other| (other - mirror).abs() <= 0.15) {
            sym_x.insert((round1(xv) * 10.0).round() as i64);
        }
    }
    let has_sym_x = |v: f64| -> bool { sym_x.contains(&((round1(v) * 10.0).round() as i64)) };

    let mut sym_y: HashSet<i64> = HashSet::new();
    for &yv in &y_vals {
        if yv <= 0.5 || yv >= h * 0.5 {
            continue;
        }
        let mirror = h - yv;
        if y_vals.iter().any(|&other| (other - mirror).abs() <= 0.15) {
            sym_y.insert((round1(yv) * 10.0).round() as i64);
        }
    }
    let has_sym_y = |v: f64| -> bool { sym_y.contains(&((round1(v) * 10.0).round() as i64)) };

    let mut variables: Vec<DoorVariable> = Vec::new();
    let mut var_index: HashMap<(Role, i64), String> = HashMap::new();
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    let mut role_counters: HashMap<Role, usize> = HashMap::new();

    let mut alloc_var = |role: Role, raw_val: f64, ctx_label: &str| -> String {
        let val = round1(raw_val);
        let key_val = (val * 10.0).round() as i64;
        if let Some(sym) = var_index.get(&(role, key_val)) {
            return sym.clone();
        }
        let (base_sym, role_name) = role.meta();
        let n = role_counters
            .entry(role)
            .and_modify(|c| *c += 1)
            .or_insert(1);
        let sym = if *n == 1 {
            base_sym.to_string()
        } else {
            format!("{base_sym}{}", *n)
        };
        let base_label = format!("{ctx_label} · {role_name}");
        let c = name_counts
            .entry(base_label.clone())
            .and_modify(|cnt| *cnt += 1)
            .or_insert(1);
        let label = if *c == 1 {
            base_label
        } else {
            format!("{base_label} {}", *c)
        };
        variables.push(DoorVariable {
            symbol: sym.clone(),
            name: label,
            value: val,
        });
        var_index.insert((role, key_val), sym.clone());
        sym
    };

    for s in &mut tpl.shapes {
        let ctx_label = describe_shape_context(s, w, h);
        match s.shape_type.as_str() {
            "rect" => {
                let rx = s.x.unwrap_or(0.0);
                let ry = s.y.unwrap_or(0.0);
                let rw = s.w.unwrap_or(0.0);
                let rh = s.h.unwrap_or(0.0);
                let m_l = round1(rx);
                let m_r = round1(w - (rx + rw));
                let m_b = round1(ry);
                let m_t = round1(h - (ry + rh));

                let (xe, we) = if m_l.abs() <= 0.15 && m_r.abs() <= 0.15 {
                    ("0".to_string(), "w".to_string())
                } else if (m_l - m_r).abs() <= 0.15 && m_l > 0.5 {
                    let vx = alloc_var(Role::Tp, m_l, &ctx_label);
                    (vx.clone(), format!("w-2*{vx}"))
                } else if m_l >= 0.0 && m_r >= 0.0 && rx <= w * 0.5 && (rx + rw) >= w * 0.5 {
                    let vl = if m_l.abs() <= 0.15 {
                        "0".into()
                    } else {
                        alloc_var(
                            if has_sym_x(m_l) { Role::Tp } else { Role::Ct },
                            m_l,
                            &ctx_label,
                        )
                    };
                    let vr = if m_r.abs() <= 0.15 {
                        "0".into()
                    } else {
                        alloc_var(
                            if has_sym_x(m_r) { Role::Tp } else { Role::Cp },
                            m_r,
                            &ctx_label,
                        )
                    };
                    (vl.clone(), format!("w-{vl}-{vr}"))
                } else if rx <= w * 0.5 {
                    let vl = if m_l.abs() <= 0.15 {
                        "0".into()
                    } else {
                        alloc_var(
                            if has_sym_x(m_l) { Role::Tp } else { Role::Ct },
                            m_l,
                            &ctx_label,
                        )
                    };
                    let vw = alloc_var(Role::Rw, rw, &ctx_label);
                    (vl, vw)
                } else {
                    let vr = if m_r.abs() <= 0.15 {
                        "0".into()
                    } else {
                        alloc_var(
                            if has_sym_x(m_r) { Role::Tp } else { Role::Cp },
                            m_r,
                            &ctx_label,
                        )
                    };
                    let vw = alloc_var(Role::Rw, rw, &ctx_label);
                    (format!("w-{vr}-{vw}"), vw)
                };

                let (ye, he) = if m_b.abs() <= 0.15 && m_t.abs() <= 0.15 {
                    ("0".to_string(), "h".to_string())
                } else if (m_b - m_t).abs() <= 0.15 && m_b > 0.5 {
                    let vy = alloc_var(Role::Td, m_b, &ctx_label);
                    (vy.clone(), format!("h-2*{vy}"))
                } else if m_b >= 0.0 && m_t >= 0.0 && ry <= h * 0.5 && (ry + rh) >= h * 0.5 {
                    let vb = if m_b.abs() <= 0.15 {
                        "0".into()
                    } else {
                        alloc_var(
                            if has_sym_y(m_b) { Role::Td } else { Role::Cd },
                            m_b,
                            &ctx_label,
                        )
                    };
                    let vt = if m_t.abs() <= 0.15 {
                        "0".into()
                    } else {
                        alloc_var(
                            if has_sym_y(m_t) { Role::Td } else { Role::Cn },
                            m_t,
                            &ctx_label,
                        )
                    };
                    (vb.clone(), format!("h-{vb}-{vt}"))
                } else if ry <= h * 0.5 {
                    let vb = if m_b.abs() <= 0.15 {
                        "0".into()
                    } else {
                        alloc_var(
                            if has_sym_y(m_b) { Role::Td } else { Role::Cd },
                            m_b,
                            &ctx_label,
                        )
                    };
                    let vh = alloc_var(Role::Rh, rh, &ctx_label);
                    (vb, vh)
                } else {
                    let vt = if m_t.abs() <= 0.15 {
                        "0".into()
                    } else {
                        alloc_var(
                            if has_sym_y(m_t) { Role::Td } else { Role::Cn },
                            m_t,
                            &ctx_label,
                        )
                    };
                    let vh = alloc_var(Role::Rh, rh, &ctx_label);
                    (format!("h-{vt}-{vh}"), vh)
                };

                s.formula = Some(format!("x={xe}; y={ye}; w={we}; h={he}"));
            }
            "line" => {
                let x1 = anchor_x(
                    s.x1.unwrap_or(0.0),
                    w,
                    &has_sym_x,
                    &mut alloc_var,
                    &ctx_label,
                );
                let y1 = anchor_y(
                    s.y1.unwrap_or(0.0),
                    h,
                    &has_sym_y,
                    &mut alloc_var,
                    &ctx_label,
                );
                let x2 = anchor_x(
                    s.x2.unwrap_or(0.0),
                    w,
                    &has_sym_x,
                    &mut alloc_var,
                    &ctx_label,
                );
                let y2 = anchor_y(
                    s.y2.unwrap_or(0.0),
                    h,
                    &has_sym_y,
                    &mut alloc_var,
                    &ctx_label,
                );
                s.formula = Some(format!("x1={x1}; y1={y1}; x2={x2}; y2={y2}"));
            }
            "arc" => {
                let vb = alloc_var(Role::Vg, s.bulge.unwrap_or(0.0), &ctx_label);
                let x1 = anchor_x(
                    s.x1.unwrap_or(0.0),
                    w,
                    &has_sym_x,
                    &mut alloc_var,
                    &ctx_label,
                );
                let y1 = anchor_y(
                    s.y1.unwrap_or(0.0),
                    h,
                    &has_sym_y,
                    &mut alloc_var,
                    &ctx_label,
                );
                let x2 = anchor_x(
                    s.x2.unwrap_or(0.0),
                    w,
                    &has_sym_x,
                    &mut alloc_var,
                    &ctx_label,
                );
                let y2 = anchor_y(
                    s.y2.unwrap_or(0.0),
                    h,
                    &has_sym_y,
                    &mut alloc_var,
                    &ctx_label,
                );
                s.formula = Some(format!("x1={x1}; y1={y1}; x2={x2}; y2={y2}; bulge={vb}"));
            }
            "circle" => {
                let vr = alloc_var(Role::Bk, s.r.unwrap_or(0.0), &ctx_label);
                let cx = anchor_x(
                    s.cx.unwrap_or(0.0),
                    w,
                    &has_sym_x,
                    &mut alloc_var,
                    &ctx_label,
                );
                let cy = anchor_y(
                    s.cy.unwrap_or(0.0),
                    h,
                    &has_sym_y,
                    &mut alloc_var,
                    &ctx_label,
                );
                s.formula = Some(format!("cx={cx}; cy={cy}; r={vr}"));
            }
            "point" => {
                let x = anchor_x(
                    s.x.unwrap_or(0.0),
                    w,
                    &has_sym_x,
                    &mut alloc_var,
                    &ctx_label,
                );
                let y = anchor_y(
                    s.y.unwrap_or(0.0),
                    h,
                    &has_sym_y,
                    &mut alloc_var,
                    &ctx_label,
                );
                s.formula = Some(format!("x={x}; y={y}"));
            }
            _ => {}
        }
    }

    tpl.variables = variables;
}

fn anchor_x(
    px: f64,
    w: f64,
    has_sym_x: &impl Fn(f64) -> bool,
    alloc_var: &mut impl FnMut(Role, f64, &str) -> String,
    ctx_label: &str,
) -> String {
    if px.abs() <= 0.1 {
        "0".into()
    } else if (px - w).abs() <= 0.1 {
        "w".into()
    } else if (px - w * 0.5).abs() <= 0.1 {
        "w/2".into()
    } else if px <= w * 0.5 {
        let role = if has_sym_x(px) { Role::Tp } else { Role::Ct };
        alloc_var(role, px, ctx_label)
    } else {
        let mr = round1(w - px);
        let role = if has_sym_x(mr) { Role::Tp } else { Role::Cp };
        format!("w-{}", alloc_var(role, mr, ctx_label))
    }
}

fn anchor_y(
    py: f64,
    h: f64,
    has_sym_y: &impl Fn(f64) -> bool,
    alloc_var: &mut impl FnMut(Role, f64, &str) -> String,
    ctx_label: &str,
) -> String {
    if py.abs() <= 0.1 {
        "0".into()
    } else if (py - h).abs() <= 0.1 {
        "h".into()
    } else if (py - h * 0.5).abs() <= 0.1 {
        "h/2".into()
    } else if py <= h * 0.5 {
        let role = if has_sym_y(py) { Role::Td } else { Role::Cd };
        alloc_var(role, py, ctx_label)
    } else {
        let mt = round1(h - py);
        let role = if has_sym_y(mt) { Role::Td } else { Role::Cn };
        format!("h-{}", alloc_var(role, mt, ctx_label))
    }
}

// ==================== CAD EXTRACTION ENGINE ====================

pub fn cad_annotation_layer(layer_name: &str) -> bool {
    let ln = layer_name.to_lowercase();
    if ln.contains("defpoints")
        || ln.contains("đường gióng")
        || ln.contains("duong giong")
        || ln.starts_with("dim")
        || ln.contains("kich thuoc")
        || ln.contains("kích thước")
    {
        return true;
    }
    let words: Vec<&str> = ln
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if words.contains(&"dim") {
        return true;
    }
    if matches!(
        words.first().copied(),
        Some("text" | "hatch" | "truc" | "axis")
    ) {
        return true;
    }
    false
}

pub fn cad_prim_bounds(p: &CadPrim) -> [f64; 4] {
    match p {
        CadPrim::Circle { cx, cy, r, .. } => [cx - r, cy - r, cx + r, cy + r],
        CadPrim::Arc {
            x1,
            y1,
            x2,
            y2,
            mx,
            my,
            ..
        } => [
            x1.min(*x2).min(*mx),
            y1.min(*y2).min(*my),
            x1.max(*x2).max(*mx),
            y1.max(*y2).max(*my),
        ],
        CadPrim::Line { x1, y1, x2, y2, .. } => {
            [x1.min(*x2), y1.min(*y2), x1.max(*x2), y1.max(*y2)]
        }
    }
}

pub fn scale_cad_prims_2d(prims: &[CadPrim], factor: f64) -> Vec<CadPrim> {
    if (factor - 1.0).abs() < 1e-6 {
        return prims.to_vec();
    }
    prims
        .iter()
        .map(|p| match p {
            CadPrim::Circle {
                cx,
                cy,
                r,
                layer,
                blk,
            } => CadPrim::Circle {
                cx: cx * factor,
                cy: cy * factor,
                r: r * factor,
                layer: layer.clone(),
                blk: blk.clone(),
            },
            CadPrim::Arc {
                x1,
                y1,
                x2,
                y2,
                mx,
                my,
                cx,
                cy,
                r,
                layer,
                blk,
            } => CadPrim::Arc {
                x1: x1 * factor,
                y1: y1 * factor,
                x2: x2 * factor,
                y2: y2 * factor,
                mx: mx * factor,
                my: my * factor,
                cx: cx * factor,
                cy: cy * factor,
                r: r * factor,
                layer: layer.clone(),
                blk: blk.clone(),
            },
            CadPrim::Line {
                x1,
                y1,
                x2,
                y2,
                layer,
                blk,
            } => CadPrim::Line {
                x1: x1 * factor,
                y1: y1 * factor,
                x2: x2 * factor,
                y2: y2 * factor,
                layer: layer.clone(),
                blk: blk.clone(),
            },
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct CadCluster {
    pub minx: f64,
    pub miny: f64,
    pub maxx: f64,
    pub maxy: f64,
    pub prims: Vec<CadPrim>,
}

pub fn cluster_cad_primitives(prims: &[CadPrim], pad_mm: f64) -> Vec<CadCluster> {
    let mut nodes: Vec<CadCluster> = prims
        .iter()
        .map(|p| {
            let b = cad_prim_bounds(p);
            CadCluster {
                minx: b[0],
                miny: b[1],
                maxx: b[2],
                maxy: b[3],
                prims: vec![p.clone()],
            }
        })
        .collect();

    let mut merged = true;
    while merged {
        merged = false;
        let mut out: Vec<CadCluster> = Vec::new();
        nodes.sort_by(|a, b| {
            a.minx
                .total_cmp(&b.minx)
                .then_with(|| a.miny.total_cmp(&b.miny))
        });
        for n in nodes {
            if let Some(hit) = out.iter_mut().find(|r| {
                !(n.maxx + pad_mm < r.minx
                    || n.minx - pad_mm > r.maxx
                    || n.maxy + pad_mm < r.miny
                    || n.miny - pad_mm > r.maxy)
            }) {
                hit.minx = hit.minx.min(n.minx);
                hit.miny = hit.miny.min(n.miny);
                hit.maxx = hit.maxx.max(n.maxx);
                hit.maxy = hit.maxy.max(n.maxy);
                hit.prims.extend(n.prims);
                merged = true;
            } else {
                out.push(n);
            }
        }
        nodes = out;
    }
    nodes
}

pub fn cluster_cad_door_candidates(prims_mm: &[CadPrim]) -> Vec<CadCluster> {
    let clean: Vec<CadPrim> = prims_mm
        .iter()
        .filter(|p| {
            if cad_annotation_layer(p.layer()) {
                return false;
            }
            if let CadPrim::Line { x1, y1, x2, y2, .. } = p {
                (x2 - x1).hypot(y2 - y1) <= 3500.0
            } else {
                true
            }
        })
        .cloned()
        .collect();

    cluster_cad_primitives(&clean, 20.0)
        .into_iter()
        .filter(|c| {
            let cw = c.maxx - c.minx;
            let ch = c.maxy - c.miny;
            (450.0..=1500.0).contains(&cw)
                && (1600.0..=2800.0).contains(&ch)
                && (ch / cw.max(1.0)) >= 1.4
                && c.prims.len() >= 4
        })
        .collect()
}

pub fn detect_cad_scale_to_mm(prims_2d: &[CadPrim]) -> f64 {
    let cad_geom: Vec<CadPrim> = prims_2d
        .iter()
        .filter(|p| !cad_annotation_layer(p.layer()))
        .cloned()
        .collect();
    let sample = if cad_geom.is_empty() {
        prims_2d.to_vec()
    } else {
        cad_geom
    };

    let mut best_factor = 1.0;
    let mut best_score = -1.0;

    for factor in [1.0, 25.4, 10.0, 1000.0] {
        let scaled = scale_cad_prims_2d(&sample, factor);
        let clusters = cluster_cad_door_candidates(&scaled);
        let door_edges: usize = clusters.iter().map(|c| c.prims.len()).sum();
        let mut v_hits = 0usize;
        let mut h_hits = 0usize;
        let mut lock_r_hits = 0usize;
        for p in &scaled {
            match p {
                CadPrim::Line { x1, y1, x2, y2, .. } => {
                    let dx = (x2 - x1).abs();
                    let dy = (y2 - y1).abs();
                    if dx < 2.0 && (1700.0..=2650.0).contains(&dy) {
                        v_hits += 1;
                    }
                    if dy < 2.0 && (550.0..=1350.0).contains(&dx) {
                        h_hits += 1;
                    }
                }
                CadPrim::Circle { r, .. } if (15.0..=36.0).contains(r) => {
                    lock_r_hits += 1;
                }
                _ => {}
            }
        }
        let score = (clusters.len() as f64 * 120.0)
            + (door_edges as f64 * 2.0)
            + (v_hits as f64 * 3.0)
            + (h_hits as f64 * 2.0)
            + (lock_r_hits as f64 * 4.0);
        if score > best_score {
            best_score = score;
            best_factor = factor;
        }
    }
    best_factor
}

fn source_basename(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

pub fn extract_cad_door_templates(
    prims_mm: &[CadPrim],
    base_name: &str,
    source_path: &str,
    updated_at: &str,
) -> Vec<DoorTemplate> {
    let mut door_clusters = cluster_cad_door_candidates(prims_mm);
    door_clusters.sort_by(|a, b| {
        let row_a = -round0(a.maxy / 3000.0);
        let row_b = -round0(b.maxy / 3000.0);
        row_a.cmp(&row_b).then_with(|| a.minx.total_cmp(&b.minx))
    });

    let mut templates = Vec::new();
    let total = door_clusters.len();
    for (idx, cluster) in door_clusters.iter().enumerate() {
        let title = if total > 1 {
            format!("{base_name} #{}", idx + 1)
        } else {
            base_name.to_string()
        };
        if let Some(tpl) = build_template_from_cad_cluster(cluster, &title, source_path, updated_at)
        {
            templates.push(tpl);
        }
    }
    templates
}

fn push_unique_r1(vec: &mut Vec<f64>, val: f64) {
    let r = round1(val);
    if !vec.iter().any(|x| (*x - r).abs() < 1e-9) {
        vec.push(r);
    }
}

fn shift_cad_prim_origin(p: &CadPrim, ox: f64, oy: f64) -> CadPrim {
    match p {
        CadPrim::Circle {
            cx,
            cy,
            r,
            layer,
            blk,
        } => CadPrim::Circle {
            cx: round2(cx - ox),
            cy: round2(cy - oy),
            r: round2(*r),
            layer: layer.clone(),
            blk: blk.clone(),
        },
        CadPrim::Arc {
            x1,
            y1,
            x2,
            y2,
            mx,
            my,
            cx,
            cy,
            r,
            layer,
            blk,
        } => CadPrim::Arc {
            x1: round2(x1 - ox),
            y1: round2(y1 - oy),
            x2: round2(x2 - ox),
            y2: round2(y2 - oy),
            mx: round2(mx - ox),
            my: round2(my - oy),
            cx: round2(cx - ox),
            cy: round2(cy - oy),
            r: round2(*r),
            layer: layer.clone(),
            blk: blk.clone(),
        },
        CadPrim::Line {
            x1,
            y1,
            x2,
            y2,
            layer,
            blk,
        } => CadPrim::Line {
            x1: round2(x1 - ox),
            y1: round2(y1 - oy),
            x2: round2(x2 - ox),
            y2: round2(y2 - oy),
            layer: layer.clone(),
            blk: blk.clone(),
        },
    }
}

fn cad_border_outline_segment(p: &CadPrim, leaf_w: f64, leaf_h: f64) -> bool {
    let CadPrim::Line { x1, y1, x2, y2, .. } = p else {
        return false;
    };
    let dx = (x2 - x1).abs();
    let dy = (y2 - y1).abs();
    if dx.hypot(dy) < 1.0 {
        return true;
    }
    if (*x1 <= 2.0 && *x2 <= 2.0)
        || (*x1 >= leaf_w - 2.0 && *x2 >= leaf_w - 2.0)
        || (*y1 <= 2.0 && *y2 <= 2.0)
        || (*y1 >= leaf_h - 2.0 && *y2 >= leaf_h - 2.0)
    {
        return true;
    }
    if dx < 1.5 && (*x1 <= 15.0 || *x1 >= leaf_w - 15.0) && dy >= leaf_h * 0.75 {
        return true;
    }
    if dy < 1.5 && (*y1 <= 15.0 || *y1 >= leaf_h - 15.0) && dx >= leaf_w * 0.75 {
        return true;
    }
    false
}

fn explicit_cnc_cad_layer(layer_name: &str, blk_name: &str) -> bool {
    let comb = format!("{layer_name} {blk_name}").to_lowercase();
    if comb.starts_with("mn_")
        || comb.starts_with("abf_")
        || comb.contains("_vbit")
        || comb.contains("baoam")
        || comb.contains("cutin")
        || comb.contains("pocket")
        || comb.contains("khoan")
        || comb.contains("phay")
        || comb.contains("cat trong")
        || comb.contains("cat_trong")
    {
        return true;
    }
    if let Some(us) = comb.find('_')
        && us > 0
        && comb[..us].bytes().all(|b| b.is_ascii_digit())
    {
        return true;
    }
    false
}

fn strip_cad_lock_symbol_and_align_left(
    prims: Vec<CadPrim>,
    leaf_w: f64,
    leaf_h: f64,
) -> (Vec<CadPrim>, bool) {
    let escutcheons: Vec<(f64, f64)> = prims
        .iter()
        .filter_map(|p| match p {
            CadPrim::Circle {
                cx,
                cy,
                r,
                layer,
                blk,
            } if !explicit_cnc_cad_layer(layer, blk)
                && (14.0..=36.0).contains(r)
                && (leaf_h * 0.28..=leaf_h * 0.68).contains(cy)
                && (*cx <= 165.0 || *cx >= leaf_w - 165.0) =>
            {
                Some((*cx, *cy))
            }
            _ => None,
        })
        .collect();

    if escutcheons.is_empty() {
        return (prims, false);
    }

    let avg_cx = escutcheons.iter().map(|c| c.0).sum::<f64>() / escutcheons.len() as f64;
    let lock_on_right = avg_cx > leaf_w * 0.5;
    let min_cy = escutcheons
        .iter()
        .map(|c| c.1)
        .fold(f64::INFINITY, f64::min);
    let max_cy = escutcheons
        .iter()
        .map(|c| c.1)
        .fold(f64::NEG_INFINITY, f64::max);
    let zone_ymin = min_cy - 75.0;
    let zone_ymax = max_cy + 75.0;
    let (zone_xmin, zone_xmax) = if lock_on_right {
        (avg_cx - 165.0, (avg_cx + 65.0).min(leaf_w + 2.0))
    } else {
        ((avg_cx - 65.0).max(-2.0), avg_cx + 165.0)
    };

    let kept: Vec<CadPrim> = prims
        .into_iter()
        .filter(|p| {
            if explicit_cnc_cad_layer(p.layer(), p.blk()) {
                return true;
            }
            let b = cad_prim_bounds(p);
            let span_w = b[2] - b[0];
            let span_h = b[3] - b[1];
            let in_lock_box =
                b[0] >= zone_xmin && b[2] <= zone_xmax && b[1] >= zone_ymin && b[3] <= zone_ymax;
            !(in_lock_box && span_w <= 175.0 && span_h <= 175.0)
        })
        .collect();

    if !lock_on_right {
        return (kept, false);
    }

    let mirrored = kept
        .into_iter()
        .map(|p| match p {
            CadPrim::Circle {
                cx,
                cy,
                r,
                layer,
                blk,
            } => CadPrim::Circle {
                cx: round2(leaf_w - cx),
                cy,
                r,
                layer,
                blk,
            },
            CadPrim::Arc {
                x1,
                y1,
                x2,
                y2,
                mx,
                my,
                cx,
                cy,
                r,
                layer,
                blk,
            } => CadPrim::Arc {
                x1: round2(leaf_w - x1),
                y1,
                x2: round2(leaf_w - x2),
                y2,
                mx: round2(leaf_w - mx),
                my,
                cx: round2(leaf_w - cx),
                cy,
                r,
                layer,
                blk,
            },
            CadPrim::Line {
                x1,
                y1,
                x2,
                y2,
                layer,
                blk,
            } => CadPrim::Line {
                x1: round2(leaf_w - x1),
                y1,
                x2: round2(leaf_w - x2),
                y2,
                layer,
                blk,
            },
        })
        .collect();
    (mirrored, true)
}

fn classify_cad_layer_to_job(
    layer_name: &str,
    blk_name: &str,
    thick_mm: f64,
) -> (&'static str, &'static str, f64, &'static str) {
    let comb = format!("{layer_name} {blk_name}").to_lowercase();
    if comb.contains("cut")
        || comb.contains("cắt")
        || comb.contains("cat_trong")
        || comb.contains("cat trong")
        || comb.contains("kinh")
        || comb.contains("kính")
        || comb.contains("demkinh")
        || comb.contains("okinh")
    {
        ("inside", "MN_Cắt Trong D5sz", thick_mm, "T1")
    } else if comb.contains("pocket")
        || comb.contains("phay")
        || comb.contains("baoam")
        || comb.contains("phay_am")
        || comb.contains("nền")
        || comb
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == "am" || w == "nen")
    {
        ("pocket", "MN_PhayAm5mm", 5.0, "T2")
    } else {
        ("center", "MN_lấy dao số 1 chạy giữa tâm sâu 5mm", 3.0, "T1")
    }
}

#[derive(Debug, Clone)]
struct IsolatedRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn cad_group_isolated_rects(line_prims: &[CadPrim]) -> (Vec<IsolatedRect>, Vec<CadPrim>) {
    if line_prims.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let n = line_prims.len();
    let mut visited = vec![false; n];
    let mut rects = Vec::new();
    let mut leftovers = Vec::new();

    for i in 0..n {
        if visited[i] {
            continue;
        }
        visited[i] = true;
        let mut queue = VecDeque::new();
        queue.push_back(i);
        let mut comp = Vec::new();
        while let Some(cur) = queue.pop_front() {
            comp.push(line_prims[cur].clone());
            let CadPrim::Line {
                x1: cx1,
                y1: cy1,
                x2: cx2,
                y2: cy2,
                ..
            } = line_prims[cur]
            else {
                continue;
            };
            let ep_cur = [[cx1, cy1], [cx2, cy2]];
            for nxt in 0..n {
                if visited[nxt] {
                    continue;
                }
                let CadPrim::Line {
                    x1: nx1,
                    y1: ny1,
                    x2: nx2,
                    y2: ny2,
                    ..
                } = line_prims[nxt]
                else {
                    continue;
                };
                let ep_nxt = [[nx1, ny1], [nx2, ny2]];
                let touch = ep_cur.iter().any(|a| {
                    ep_nxt
                        .iter()
                        .any(|b| (a[0] - b[0]).hypot(a[1] - b[1]) <= 0.6)
                });
                if touch {
                    visited[nxt] = true;
                    queue.push_back(nxt);
                }
            }
        }

        let segs: Vec<([f64; 2], [f64; 2])> = comp
            .iter()
            .filter_map(|lp| match lp {
                CadPrim::Line { x1, y1, x2, y2, .. } => Some(([*x1, *y1], [*x2, *y2])),
                _ => None,
            })
            .collect();
        if comp.len() == 4 && axis_aligned_rect(&segs) {
            let mut min_x = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for (p1, p2) in &segs {
                min_x = min_x.min(p1[0]).min(p2[0]);
                max_x = max_x.max(p1[0]).max(p2[0]);
                min_y = min_y.min(p1[1]).min(p2[1]);
                max_y = max_y.max(p1[1]).max(p2[1]);
            }
            let rw = round1(max_x - min_x);
            let rh = round1(max_y - min_y);
            if rw >= 10.0 && rh >= 10.0 {
                rects.push(IsolatedRect {
                    x: round1(min_x),
                    y: round1(min_y),
                    w: rw,
                    h: rh,
                });
                continue;
            }
        }
        leftovers.extend(comp);
    }

    (rects, leftovers)
}

type CadJobMeta = (&'static str, &'static str, f64, &'static str);

fn convert_cad_prims_to_shapes(prims: &[CadPrim], thick_mm: f64) -> Vec<Shape> {
    let mut shapes = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut seq = 0usize;

    let mut bucket_order: Vec<&'static str> = Vec::new();
    let mut by_job: HashMap<&'static str, (CadJobMeta, Vec<CadPrim>)> = HashMap::new();
    for p in prims {
        let meta = classify_cad_layer_to_job(p.layer(), p.blk(), thick_mm);
        let jk = meta.0;
        if let Some(entry) = by_job.get_mut(jk) {
            entry.1.push(p.clone());
        } else {
            bucket_order.push(jk);
            by_job.insert(jk, (meta, vec![p.clone()]));
        }
    }

    for jk in bucket_order {
        let (meta, items) = &by_job[jk];
        let mut line_items = Vec::new();
        let mut arc_items = Vec::new();
        let mut circle_items = Vec::new();
        for p in items {
            match p {
                CadPrim::Line { .. } => line_items.push(p.clone()),
                CadPrim::Arc { .. } => arc_items.push(p.clone()),
                CadPrim::Circle { .. } => circle_items.push(p.clone()),
            }
        }

        for c in &circle_items {
            if let CadPrim::Circle { cx, cy, r, .. } = c {
                if *r < 0.5 {
                    continue;
                }
                let r1_cx = round1(*cx);
                let r1_cy = round1(*cy);
                let r1_r = round1(*r);
                let key = format!(
                    "C|{jk}|{}|{}|{}",
                    ruby_float_str(r1_cx),
                    ruby_float_str(r1_cy),
                    ruby_float_str(r1_r)
                );
                if !seen.insert(key) {
                    continue;
                }
                seq += 1;
                shapes.push(Shape {
                    id: format!("cad_{seq}"),
                    shape_type: "circle".into(),
                    cx: Some(r1_cx),
                    cy: Some(r1_cy),
                    r: Some(r1_r),
                    job: Some(jk.into()),
                    layer_name: Some(meta.1.into()),
                    depth: Some(meta.2),
                    tool: Some(meta.3.into()),
                    ..Default::default()
                });
            }
        }

        for a in &arc_items {
            if let CadPrim::Arc {
                x1,
                y1,
                x2,
                y2,
                mx,
                my,
                layer,
                blk,
                ..
            } = a
            {
                let p1 = [round1(*x1), round1(*y1)];
                let p2 = [round1(*x2), round1(*y2)];
                if (p2[0] - p1[0]).hypot(p2[1] - p1[1]) < 0.5 {
                    continue;
                }
                let bulge = calc_bulge_2d(p1, p2, [*mx, *my]);
                if bulge.abs() < 0.05 {
                    line_items.push(CadPrim::Line {
                        x1: p1[0],
                        y1: p1[1],
                        x2: p2[0],
                        y2: p2[1],
                        layer: layer.clone(),
                        blk: blk.clone(),
                    });
                } else {
                    let ordered = if p1[0] < p2[0] || (p1[0] == p2[0] && p1[1] <= p2[1]) {
                        [p1, p2]
                    } else {
                        [p2, p1]
                    };
                    let key = format!(
                        "A|{jk}|{}|{}|{}|{}|{}",
                        ruby_float_str(ordered[0][0]),
                        ruby_float_str(ordered[0][1]),
                        ruby_float_str(ordered[1][0]),
                        ruby_float_str(ordered[1][1]),
                        ruby_float_str(round1(bulge.abs()))
                    );
                    if !seen.insert(key) {
                        continue;
                    }
                    seq += 1;
                    shapes.push(Shape {
                        id: format!("cad_{seq}"),
                        shape_type: "arc".into(),
                        x1: Some(p1[0]),
                        y1: Some(p1[1]),
                        x2: Some(p2[0]),
                        y2: Some(p2[1]),
                        bulge: Some(bulge),
                        job: Some(jk.into()),
                        layer_name: Some(meta.1.into()),
                        depth: Some(meta.2),
                        tool: Some(meta.3.into()),
                        ..Default::default()
                    });
                }
            }
        }

        let (rects, rem_lines) = cad_group_isolated_rects(&line_items);
        for rc in rects {
            let key = format!(
                "R|{jk}|{}|{}|{}|{}",
                ruby_float_str(rc.x),
                ruby_float_str(rc.y),
                ruby_float_str(rc.w),
                ruby_float_str(rc.h)
            );
            if !seen.insert(key) {
                continue;
            }
            seq += 1;
            shapes.push(Shape {
                id: format!("cad_{seq}"),
                shape_type: "rect".into(),
                x: Some(rc.x),
                y: Some(rc.y),
                w: Some(rc.w),
                h: Some(rc.h),
                job: Some(jk.into()),
                layer_name: Some(meta.1.into()),
                depth: Some(meta.2),
                tool: Some(meta.3.into()),
                ..Default::default()
            });
        }

        for l in rem_lines {
            if let CadPrim::Line { x1, y1, x2, y2, .. } = l {
                let p1 = [round1(x1), round1(y1)];
                let p2 = [round1(x2), round1(y2)];
                if (p2[0] - p1[0]).hypot(p2[1] - p1[1]) < 1.0 {
                    continue;
                }
                let ordered = if p1[0] < p2[0] || (p1[0] == p2[0] && p1[1] <= p2[1]) {
                    [p1, p2]
                } else {
                    [p2, p1]
                };
                let key = format!(
                    "L|{jk}|{}|{}|{}|{}",
                    ruby_float_str(ordered[0][0]),
                    ruby_float_str(ordered[0][1]),
                    ruby_float_str(ordered[1][0]),
                    ruby_float_str(ordered[1][1])
                );
                if !seen.insert(key) {
                    continue;
                }
                seq += 1;
                shapes.push(Shape {
                    id: format!("cad_{seq}"),
                    shape_type: "line".into(),
                    x1: Some(p1[0]),
                    y1: Some(p1[1]),
                    x2: Some(p2[0]),
                    y2: Some(p2[1]),
                    job: Some(jk.into()),
                    layer_name: Some(meta.1.into()),
                    depth: Some(meta.2),
                    tool: Some(meta.3.into()),
                    ..Default::default()
                });
            }
        }
    }

    shapes
}

fn build_template_from_cad_cluster(
    cluster: &CadCluster,
    title: &str,
    source_path: &str,
    updated_at: &str,
) -> Option<DoorTemplate> {
    let c_minx = cluster.minx;
    let c_miny = cluster.miny;
    let c_maxx = cluster.maxx;
    let c_maxy = cluster.maxy;
    let cw = c_maxx - c_minx;
    let ch = c_maxy - c_miny;
    let prims = &cluster.prims;

    let lines: Vec<(f64, f64, f64, f64)> = prims
        .iter()
        .filter_map(|p| match p {
            CadPrim::Line { x1, y1, x2, y2, .. } => Some((*x1, *y1, *x2, *y2)),
            _ => None,
        })
        .collect();

    let v_left: Vec<_> = lines
        .iter()
        .copied()
        .filter(|&(x1, y1, x2, y2)| {
            (x2 - x1).abs() < 1.5
                && (y2 - y1).abs() >= ch * 0.72
                && ((x1 + x2) * 0.5) <= c_minx + 150.0
        })
        .collect();
    let v_right: Vec<_> = lines
        .iter()
        .copied()
        .filter(|&(x1, y1, x2, y2)| {
            (x2 - x1).abs() < 1.5
                && (y2 - y1).abs() >= ch * 0.72
                && ((x1 + x2) * 0.5) >= c_maxx - 150.0
        })
        .collect();
    let h_bot: Vec<_> = lines
        .iter()
        .copied()
        .filter(|&(x1, y1, x2, y2)| {
            (y2 - y1).abs() < 1.5
                && (x2 - x1).abs() >= cw * 0.65
                && ((y1 + y2) * 0.5) <= c_miny + 120.0
        })
        .collect();
    let h_top: Vec<_> = lines
        .iter()
        .copied()
        .filter(|&(x1, y1, x2, y2)| {
            (y2 - y1).abs() < 1.5
                && (x2 - x1).abs() >= cw * 0.65
                && ((y1 + y2) * 0.5) >= c_maxy - 150.0
        })
        .collect();

    let mut left_xs = Vec::new();
    for &(x1, _, x2, _) in &v_left {
        push_unique_r1(&mut left_xs, (x1 + x2) * 0.5);
    }
    let mut right_xs = Vec::new();
    for &(x1, _, x2, _) in &v_right {
        push_unique_r1(&mut right_xs, (x1 + x2) * 0.5);
    }
    let mut bot_ys = Vec::new();
    for &(_, y1, _, y2) in &h_bot {
        push_unique_r1(&mut bot_ys, (y1 + y2) * 0.5);
    }
    let mut top_ys = Vec::new();
    for &(_, y1, _, y2) in &h_top {
        push_unique_r1(&mut top_ys, (y1 + y2) * 0.5);
    }

    if left_xs.is_empty() {
        left_xs.push(round1(c_minx));
    }
    if right_xs.is_empty() {
        right_xs.push(round1(c_maxx));
    }
    if bot_ys.is_empty() {
        bot_ys.push(round1(c_miny));
    }
    if top_ys.is_empty() {
        top_ys.push(round1(c_maxy));
    }

    let inset_lefts: Vec<f64> = left_xs
        .iter()
        .copied()
        .filter(|&x| (x - c_minx) >= 18.0 && (x - c_minx) <= 115.0)
        .collect();
    let inset_rights: Vec<f64> = right_xs
        .iter()
        .copied()
        .filter(|&x| (c_maxx - x) >= 18.0 && (c_maxx - x) <= 115.0)
        .collect();
    let has_outer_frame = !inset_lefts.is_empty() && !inset_rights.is_empty();

    let cand_l = if has_outer_frame {
        &inset_lefts
    } else {
        &left_xs
    };
    let cand_r = if has_outer_frame {
        &inset_rights
    } else {
        &right_xs
    };

    let mut best_box = [c_minx, c_miny, c_maxx, c_maxy];
    let mut best_score = -1.0_f64;

    for &xl in cand_l {
        for &xr in cand_r {
            let lw = xr - xl;
            if !(450.0..=1350.0).contains(&lw) {
                continue;
            }
            for &yb in &bot_ys {
                for &yt in &top_ys {
                    let lh = yt - yb;
                    if !(1600.0..=2680.0).contains(&lh) {
                        continue;
                    }

                    let has_l = v_left.iter().any(|&(x1, y1, x2, y2)| {
                        (((x1 + x2) * 0.5) - xl).abs() <= 1.2
                            && y1.min(y2) <= yb + 5.0
                            && y1.max(y2) >= yt - 5.0
                    });
                    let has_r = v_right.iter().any(|&(x1, y1, x2, y2)| {
                        (((x1 + x2) * 0.5) - xr).abs() <= 1.2
                            && y1.min(y2) <= yb + 5.0
                            && y1.max(y2) >= yt - 5.0
                    });
                    let has_b = h_bot.iter().any(|&(x1, y1, x2, y2)| {
                        (((y1 + y2) * 0.5) - yb).abs() <= 1.2
                            && x1.min(x2) <= xl + 5.0
                            && x1.max(x2) >= xr - 5.0
                    });
                    let has_t = h_top.iter().any(|&(x1, y1, x2, y2)| {
                        (((y1 + y2) * 0.5) - yt).abs() <= 1.2
                            && x1.min(x2) <= xl + 5.0
                            && x1.max(x2) >= xr - 5.0
                    });

                    let exact_l = v_left.iter().any(|&(x1, y1, x2, y2)| {
                        (((x1 + x2) * 0.5) - xl).abs() <= 1.0
                            && (y1.min(y2) - yb).abs() <= 1.0
                            && (y1.max(y2) - yt).abs() <= 1.0
                    });
                    let exact_r = v_right.iter().any(|&(x1, y1, x2, y2)| {
                        (((x1 + x2) * 0.5) - xr).abs() <= 1.0
                            && (y1.min(y2) - yb).abs() <= 1.0
                            && (y1.max(y2) - yt).abs() <= 1.0
                    });
                    let exact_b = h_bot.iter().any(|&(x1, y1, x2, y2)| {
                        (((y1 + y2) * 0.5) - yb).abs() <= 1.0
                            && (x1.min(x2) - xl).abs() <= 1.0
                            && (x1.max(x2) - xr).abs() <= 1.0
                    });
                    let exact_t = h_top.iter().any(|&(x1, y1, x2, y2)| {
                        (((y1 + y2) * 0.5) - yt).abs() <= 1.0
                            && (x1.min(x2) - xl).abs() <= 1.0
                            && (x1.max(x2) - xr).abs() <= 1.0
                    });

                    let support_score = if has_l { 25.0 } else { 0.0 }
                        + if has_r { 25.0 } else { 0.0 }
                        + if has_b { 25.0 } else { 0.0 }
                        + if has_t { 25.0 } else { 0.0 }
                        + if exact_l { 10.0 } else { 0.0 }
                        + if exact_r { 10.0 } else { 0.0 }
                        + if exact_b { 10.0 } else { 0.0 }
                        + if exact_t { 10.0 } else { 0.0 };

                    let mut touch_score = 0.0;
                    for p in prims {
                        let (x1, y1, x2, y2) = match p {
                            CadPrim::Circle { .. } => continue,
                            CadPrim::Arc { x1, y1, x2, y2, .. }
                            | CadPrim::Line { x1, y1, x2, y2, .. } => (*x1, *y1, *x2, *y2),
                        };
                        let is_border_v = (x2 - x1).abs() < 1.5 && (y2 - y1).abs() >= lh * 0.72;
                        let is_border_h = (y2 - y1).abs() < 1.5 && (x2 - x1).abs() >= lw * 0.72;
                        if is_border_v || is_border_h {
                            continue;
                        }
                        for (px, py) in [(x1, y1), (x2, y2)] {
                            if !(xl - 2.0..=xr + 2.0).contains(&px)
                                || !(yb - 2.0..=yt + 2.0).contains(&py)
                            {
                                continue;
                            }
                            if (px - xl).abs() <= 1.5 || (px - xr).abs() <= 1.5 {
                                touch_score += 8.0;
                            }
                            if (py - yb).abs() <= 1.5 || (py - yt).abs() <= 1.5 {
                                touch_score += 5.0;
                            }
                        }
                    }

                    let total = support_score + touch_score + (lw * 0.001);
                    if total > best_score {
                        best_score = total;
                        best_box = [xl, yb, xr, yt];
                    }
                }
            }
        }
    }

    let [xl, yb, xr, yt] = best_box;
    let leaf_w = round1(xr - xl);
    let leaf_h = round1(yt - yb);
    if leaf_w < 50.0 || leaf_h < 50.0 {
        return None;
    }

    let mut frame_w = 42.0;
    let foot_seg = lines.iter().copied().find(|&(x1, y1, x2, y2)| {
        (y2 - y1).abs() < 1.5
            && ((y1 + y2) * 0.5) <= c_miny + 15.0
            && (25.0..=100.0).contains(&(x2 - x1).abs())
            && (x1.min(x2) <= c_minx + 5.0 || x1.max(x2) >= c_maxx - 5.0)
    });
    if let Some((x1, _, x2, _)) = foot_seg {
        frame_w = round1((x2 - x1).abs());
    } else if (cw - leaf_w) >= 40.0 {
        let est_fw = round1((cw - leaf_w) * 0.5);
        if (25.0..=110.0).contains(&est_fw) {
            frame_w = est_fw;
        }
    }

    let mut interior = Vec::new();
    for p in prims {
        let b = cad_prim_bounds(p);
        if !(b[0] >= xl - 3.0 && b[2] <= xr + 3.0 && b[1] >= yb - 3.0 && b[3] <= yt + 3.0) {
            continue;
        }
        let local_p = shift_cad_prim_origin(p, xl, yb);
        if cad_border_outline_segment(&local_p, leaf_w, leaf_h) {
            continue;
        }
        interior.push(local_p);
    }

    let (interior, lock_mirrored) = strip_cad_lock_symbol_and_align_left(interior, leaf_w, leaf_h);
    let thick_mm = 40.0;
    let shapes = convert_cad_prims_to_shapes(&interior, thick_mm);
    let jobs_cfg = build_jobs_summary_from_shapes(&shapes, thick_mm);

    let hash_seed = format!(
        "{source_path}|{title}|{}|{}|{}",
        ruby_float_str(leaf_w),
        ruby_float_str(leaf_h),
        shapes.len()
    );
    let clean_id = format!("cad_{}", &md5::md5_hex(hash_seed.as_bytes())[..10]);
    let mirror_note = if lock_mirrored {
        " · đã xoay cạnh khóa về trái"
    } else {
        ""
    };
    let src_name = source_basename(source_path);
    let door_type = detect_door_type(&shapes);

    Some(DoorTemplate {
        id: clean_id,
        name: clean_door_title(title),
        source: Some(src_name.clone()),
        updated_at: Some(updated_at.to_string()),
        params: DoorParams {
            width: leaf_w,
            height: leaf_h,
            thickness: thick_mm,
            frame_depth: 100.0,
            frame_width: frame_w,
            casing_width: 60.0,
            rebate_depth: 15.0,
            gap: mn_door_model::DEFAULT_GAP,
            door_type,
            grain_dir: "doc".into(),
            note: format!(
                "Cover từ CAD {src_name} ({} nét CNC){mirror_note}",
                shapes.len()
            ),
            mark_lock_edge: None,
            extra: Map::new(),
            ..Default::default()
        },
        variables: Vec::new(),
        jobs: jobs_cfg,
        shapes,
        guides: Vec::new(),
        extra: Map::new(),
    })
}

pub fn import_dxf_text_to_templates(
    dxf_text: &str,
    base_name: &str,
    source_path: &str,
    updated_at: &str,
) -> Vec<DoorTemplate> {
    let raw_prims = dxf_import::parse_dxf_primitives(dxf_text);
    if raw_prims.is_empty() {
        return Vec::new();
    }
    let scale = detect_cad_scale_to_mm(&raw_prims);
    let scaled = scale_cad_prims_2d(&raw_prims, scale);
    let mut tpls = extract_cad_door_templates(&scaled, base_name, source_path, updated_at);
    for tpl in &mut tpls {
        parametrize_template(tpl);
    }
    tpls
}
