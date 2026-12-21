//! Application state, template persistence, undo/redo, geometry actions, and import/export.

#![forbid(unsafe_code)]

use crate::fonts::{COLOR_CENTER, COLOR_INSIDE, COLOR_MUTED, COLOR_POCKET};
use eframe::egui::{self, Color32};
use mn_builder_export::{
    build_door_geometry,
    export_dxf_obj::{write_cnc_dxf, write_door_obj},
};
use mn_converter::{enrich_library_templates, import_dxf_text_to_templates, parametrize_template};
use mn_door_model::{
    DoorParams, DoorTemplate, Guide, Shape, apply_formulas_to_template, build_variables_map,
    default_jobs, default_templates, extract_shape_depth, extract_shape_tool, load_bundled_library,
    load_user_templates_from_path, round1, save_templates_atomic, shape_group_key,
    templates_file_path,
};
use mn_formula_rs::port::{
    build_mn_layer_name_str, calc_bulge_f64, compute_arc_geometry_typed, eval_formula_map,
    fmt_job_depth_num,
};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolMode {
    Select,
    Line,
    Rect,
    Circle,
    Arc,
    Point,
    Move,
    Tape,
    Offset,
}

impl ToolMode {
    pub fn guide_text(self) -> &'static str {
        match self {
            Self::Select => {
                "Chế độ Select: Click chọn nét / nhóm công việc (không kéo di chuyển) | Quét Trái→Phải (Window xanh dương) | Phải→Trái (Crossing xanh lá) | Enter gán công việc. Dùng Move (M) để di chuyển."
            }
            Self::Line => {
                "Vẽ Line (L): Click điểm đầu -> điểm cuối (hoặc nhập độ dài vào ô Kích thước)."
            }
            Self::Rect => {
                "Vẽ Hình Chữ Nhật (R): Click góc 1 -> góc 2 (hoặc nhập rộng,cao vào ô Kích thước)."
            }
            Self::Circle => {
                "Vẽ Hình Tròn (C): Click tâm -> kéo chọn bán kính (hoặc nhập bán kính vào ô Kích thước)."
            }
            Self::Arc => "Vẽ Cung Tròn (A): Click điểm 1 -> điểm 2 -> click độ võng (sagitta).",
            Self::Point => "Điểm Tham Chiếu (P): Click để đặt điểm tham chiếu / ghim biến.",
            Self::Move => "Di chuyển (M): Click điểm gốc -> điểm đích (giữ Ctrl để Copy).",
            Self::Tape => {
                "Thước đo / Đường gióng (T): Click 2 điểm để tạo đường đo hoặc dùng + VLine / + HLine."
            }
            Self::Offset => {
                "Offset (F): Nhập khoảng offset (mm) rồi click nét hoặc bấm Áp dụng cho nét đang chọn."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    OrderInfo,
    Production,
    NestingGcode,
    Settings,
}

impl AppTab {
    pub const ALL: [Self; 4] = [
        Self::OrderInfo,
        Self::Production,
        Self::NestingGcode,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::OrderInfo => "Thông Tin Đơn Hàng",
            Self::Production => "Sản xuất",
            Self::NestingGcode => "Nesting & Gcode",
            Self::Settings => "Cài Đặt",
        }
    }

    pub fn step_index(self) -> &'static str {
        match self {
            Self::OrderInfo => "1",
            Self::Production => "2",
            Self::NestingGcode => "3",
            Self::Settings => "4",
        }
    }

    #[allow(dead_code)]
    pub fn placeholder_subtitle(self) -> &'static str {
        match self {
            Self::OrderInfo => "Quản lý thông tin khách hàng, công trình và danh sách cửa trong đơn hàng.",
            Self::Production => "Thiết kế mẫu cửa Composite, Preview CAD 2D và xuất CNC.",
            Self::NestingGcode => "Sắp xếp phôi ván tối ưu (Nesting) và xuất mã G-code CNC.",
            Self::Settings => "Cấu hình hệ thống, thông số máy CNC, thư mục lưu trữ và mặc định sản xuất.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    Dims,
    Frame,
    Props,
    Guides,
    Lines,
    Jobs,
}

#[derive(Debug, Clone)]
pub enum DrawStage {
    Idle,
    LineStart([f64; 2]),
    RectStart([f64; 2]),
    CircleCenter([f64; 2]),
    ArcStart([f64; 2]),
    ArcEnd([f64; 2], [f64; 2]),
    MoveBase { base: [f64; 2], copy: bool },
    TapeStart([f64; 2]),
    Marquee { start: egui::Pos2, cur: egui::Pos2 },
    DragVertex { shape_id: String, pt_idx: u8 },
}

#[derive(Debug, Clone, Default)]
pub struct FormulaBarState {
    pub shape_id: String,
    pub f_x1: String,
    pub f_y1: String,
    pub f_x2: String,
    pub f_y2: String,
    pub f_bulge: String,
    pub is_horiz: bool,
    pub swapped_endpoints: bool,
    pub open: bool,
}

#[derive(Debug, Clone)]
pub struct JobModalState {
    pub open: bool,
    pub tool: String,
    pub job_key: String,
    pub depth_text: String,
}

impl Default for JobModalState {
    fn default() -> Self {
        Self {
            open: false,
            tool: "T1".into(),
            job_key: "center".into(),
            depth_text: "3".into(),
        }
    }
}

pub fn job_color(job: Option<&str>) -> Color32 {
    match job {
        Some("center") => COLOR_CENTER,
        Some("inside") => COLOR_INSIDE,
        Some("pocket") => COLOR_POCKET,
        _ => COLOR_MUTED,
    }
}

pub fn job_label(job: Option<&str>) -> &'static str {
    match job {
        Some("center") => "Chạy Giữa Tâm",
        Some("inside") => "Cắt Trong",
        Some("pocket") => "Phay Nền",
        _ => "Chưa gán",
    }
}

pub const CHAIN_TOL_MM: f64 = 0.5;

#[derive(Debug, Clone)]
pub struct ContourGroup {
    #[allow(dead_code)]
    pub uid: String,
    pub bucket_key: String,
    pub job: String,
    #[allow(dead_code)]
    pub tool: String,
    #[allow(dead_code)]
    pub depth: f64,
    pub layer_name: String,
    pub shape_ids: Vec<String>,
    #[allow(dead_code)]
    pub bounds: [f64; 4],
}

#[derive(Debug, Clone, Default)]
pub struct ContourGroupInfo {
    pub groups: Vec<ContourGroup>,
    pub by_shape_id: HashMap<String, usize>,
}

fn is_angle_between_ccw(a1: f64, a2: f64, mid: f64) -> bool {
    let norm = |a: f64| {
        let tau = std::f64::consts::TAU;
        ((a % tau) + tau) % tau
    };
    let n1 = norm(a1);
    let n2 = norm(a2);
    let nm = norm(mid);
    norm(nm - n1) > norm(n2 - n1)
}

pub fn sample_arc_world_points(s: &Shape, steps: usize) -> Vec<[f64; 2]> {
    let x1 = s.x1.unwrap_or(0.0);
    let y1 = s.y1.unwrap_or(0.0);
    let x2 = s.x2.unwrap_or(0.0);
    let y2 = s.y2.unwrap_or(0.0);
    let bulge = s.bulge.unwrap_or(0.0);
    let Some(g) = compute_arc_geometry_typed(x1, y1, x2, y2, bulge) else {
        return vec![[x1, y1], [x2, y2]];
    };
    let tau = std::f64::consts::TAU;
    let norm = |a: f64| ((a % tau) + tau) % tau;
    let reverse = is_angle_between_ccw(-g.a1, -g.a2, -g.a_mid);
    let (sa, span) = if !reverse {
        (g.a1, -norm(g.a1 - g.a2))
    } else {
        (g.a1, norm(g.a2 - g.a1))
    };
    let span = if span.abs() < 1e-6 {
        if bulge >= 0.0 { tau } else { -tau }
    } else {
        span
    };
    let steps = steps.max(2);
    (0..=steps)
        .map(|i| {
            let ang = sa + span * (i as f64) / (steps as f64);
            [g.cx + g.r * ang.cos(), g.cy + g.r * ang.sin()]
        })
        .collect()
}

pub fn segments_touch_2d(a: &Shape, b: &Shape) -> bool {
    let is_seg = |s: &Shape| s.shape_type == "line" || s.shape_type == "arc";
    if !is_seg(a) || !is_seg(b) {
        return false;
    }
    let pa = [
        [a.x1.unwrap_or(0.0), a.y1.unwrap_or(0.0)],
        [a.x2.unwrap_or(0.0), a.y2.unwrap_or(0.0)],
    ];
    let pb = [
        [b.x1.unwrap_or(0.0), b.y1.unwrap_or(0.0)],
        [b.x2.unwrap_or(0.0), b.y2.unwrap_or(0.0)],
    ];
    for p in pa {
        for q in pb {
            if (p[0] - q[0]).hypot(p[1] - q[1]) <= CHAIN_TOL_MM + 1e-6 {
                return true;
            }
        }
    }
    false
}

pub fn shape_world_bounds(s: &Shape) -> [f64; 4] {
    match s.shape_type.as_str() {
        "line" => {
            let x1 = s.x1.unwrap_or(0.0);
            let y1 = s.y1.unwrap_or(0.0);
            let x2 = s.x2.unwrap_or(0.0);
            let y2 = s.y2.unwrap_or(0.0);
            [x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2)]
        }
        "arc" => {
            let pts = sample_arc_world_points(s, 24);
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for [px, py] in pts {
                min_x = min_x.min(px);
                min_y = min_y.min(py);
                max_x = max_x.max(px);
                max_y = max_y.max(py);
            }
            [min_x, min_y, max_x, max_y]
        }
        "rect" => {
            let x = s.x.unwrap_or(0.0);
            let y = s.y.unwrap_or(0.0);
            let rw = s.w.unwrap_or(0.0);
            let rh = s.h.unwrap_or(0.0);
            [x.min(x + rw), y.min(y + rh), x.max(x + rw), y.max(y + rh)]
        }
        "circle" => {
            let cx = s.cx.unwrap_or(0.0);
            let cy = s.cy.unwrap_or(0.0);
            let r = s.r.unwrap_or(0.0).abs();
            [cx - r, cy - r, cx + r, cy + r]
        }
        "point" => {
            let x = s.x.unwrap_or(0.0);
            let y = s.y.unwrap_or(0.0);
            [x, y, x, y]
        }
        _ => [0.0, 0.0, 0.0, 0.0],
    }
}

fn union_world_bounds(shapes: &[&Shape]) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for s in shapes {
        let sb = shape_world_bounds(s);
        b[0] = b[0].min(sb[0]);
        b[1] = b[1].min(sb[1]);
        b[2] = b[2].max(sb[2]);
        b[3] = b[3].max(sb[3]);
    }
    if !b[0].is_finite() {
        [0.0, 0.0, 0.0, 0.0]
    } else {
        b
    }
}

/// 1:1 port of `computeAssignedContourGroups()` from `door_studio.js` lines 422-515.
pub fn compute_assigned_contour_groups(
    shapes: &[Shape],
    jobs: &BTreeMap<String, mn_door_model::JobConfig>,
) -> ContourGroupInfo {
    let mut bucket_order: Vec<String> = Vec::new();
    let mut buckets: HashMap<String, Vec<&Shape>> = HashMap::new();
    for s in shapes {
        if !matches!(s.job.as_deref(), Some("center" | "inside" | "pocket")) {
            continue;
        }
        let gk = shape_group_key(s, jobs);
        if !buckets.contains_key(&gk) {
            bucket_order.push(gk.clone());
        }
        buckets.entry(gk).or_default().push(s);
    }

    let mut info = ContourGroupInfo::default();
    let mut seq = 1usize;

    for gk in bucket_order {
        let Some(items) = buckets.get(&gk) else {
            continue;
        };
        let Some(first) = items.first().copied() else {
            continue;
        };
        let job = first.job.clone().unwrap_or_else(|| "center".into());
        let tool = extract_shape_tool(first, jobs);
        let depth = extract_shape_depth(first, jobs);
        let layer_name = first
            .layer_name
            .clone()
            .filter(|l| !l.trim().is_empty())
            .unwrap_or_else(|| build_mn_layer_name_str(&tool, &job, depth));

        let mut primitives: Vec<&Shape> = Vec::new();
        let mut segs: Vec<&Shape> = Vec::new();
        for &s in items {
            if s.shape_type == "line" || s.shape_type == "arc" {
                segs.push(s);
            } else {
                primitives.push(s);
            }
        }

        for p in primitives {
            let idx = info.groups.len();
            info.by_shape_id.insert(p.id.clone(), idx);
            info.groups.push(ContourGroup {
                uid: format!("cg_{seq}"),
                bucket_key: gk.clone(),
                job: job.clone(),
                tool: tool.clone(),
                depth,
                layer_name: layer_name.clone(),
                shape_ids: vec![p.id.clone()],
                bounds: shape_world_bounds(p),
            });
            seq += 1;
        }

        let mut visited = vec![false; segs.len()];
        for i in 0..segs.len() {
            if visited[i] {
                continue;
            }
            visited[i] = true;
            let mut queue = VecDeque::new();
            queue.push_back(i);
            let mut comp: Vec<&Shape> = Vec::new();
            while let Some(u) = queue.pop_front() {
                comp.push(segs[u]);
                for v in 0..segs.len() {
                    if !visited[v] && segments_touch_2d(segs[u], segs[v]) {
                        visited[v] = true;
                        queue.push_back(v);
                    }
                }
            }
            let idx = info.groups.len();
            let shape_ids: Vec<String> = comp.iter().map(|s| s.id.clone()).collect();
            for sid in &shape_ids {
                info.by_shape_id.insert(sid.clone(), idx);
            }
            let bounds = union_world_bounds(&comp);
            info.groups.push(ContourGroup {
                uid: format!("cg_{seq}"),
                bucket_key: gk.clone(),
                job: job.clone(),
                tool: tool.clone(),
                depth,
                layer_name: layer_name.clone(),
                shape_ids,
                bounds,
            });
            seq += 1;
        }
    }

    info
}

pub struct StudioState {
    pub templates: Vec<DoorTemplate>,
    pub user_ids: HashSet<String>,
    pub active_id: String,
    pub working: DoorTemplate,
    pub search_query: String,

    pub tool: ToolMode,
    pub draw_stage: DrawStage,
    pub selected_ids: Vec<String>,
    pub undo_stack: Vec<(Vec<Shape>, Vec<Guide>)>,
    pub redo_stack: Vec<(Vec<Shape>, Vec<Guide>)>,

    pub active_tab: AppTab,
    pub right_tab: RightTab,
    pub show_tags: bool,
    pub snap_enabled: bool,
    pub formula_mode: bool,
    pub show_all_guides: bool,
    pub show_all_lines: bool,
    pub hidden_jobs: HashSet<String>,
    pub hidden_group_keys: HashSet<String>,
    pub highlighted_guide_id: Option<String>,
    pub highlighted_shape_id: Option<String>,

    pub view_zoom: f32,
    pub view_pan_x: f32,
    pub view_pan_y: f32,
    pub fit_requested: bool,

    pub cursor_world: [f64; 2],
    pub last_snap: Option<([f64; 2], &'static str)>,
    pub vcb_text: String,
    pub offset_mm_text: String,

    pub formula_bar: FormulaBarState,
    pub job_modal: JobModalState,
    pub toast: Option<(String, bool, Instant)>,
    pub allow_gcode_export: bool,
    seq: usize,
}

impl StudioState {
    pub fn load_initial() -> Self {
        let base = load_bundled_library().unwrap_or_else(|_| default_templates());
        let mut bundled_ids = HashSet::new();
        for b in &base {
            bundled_ids.insert(b.id.clone());
        }

        let user_path = templates_file_path();
        let user_list = load_user_templates_from_path(&user_path);
        let mut user_ids = HashSet::new();
        let mut combined = Vec::new();
        let mut seen = HashSet::new();
        for ut in user_list {
            let is_legacy_bundled = matches!(
                ut.id.as_str(),
                "tpl_comp_phang" | "tpl_comp_soi_2o" | "tpl_comp_okinh"
            ) || (ut.id.starts_with("lib_")
                && ut.name.starts_with("ThuVienCanh-"));
            if is_legacy_bundled {
                continue;
            }
            if seen.insert(ut.id.clone()) {
                if !bundled_ids.contains(&ut.id) {
                    user_ids.insert(ut.id.clone());
                }
                combined.push(ut);
            }
        }
        for bt in base {
            if seen.insert(bt.id.clone()) {
                combined.push(bt);
            }
        }

        let templates = enrich_library_templates(&combined);
        let active = templates
            .first()
            .cloned()
            .unwrap_or_else(|| default_templates().remove(0));
        let active_id = active.id.clone();

        let mut st = Self {
            templates,
            user_ids,
            active_id,
            working: active,
            search_query: String::new(),
            tool: ToolMode::Select,
            draw_stage: DrawStage::Idle,
            selected_ids: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            active_tab: AppTab::OrderInfo,
            right_tab: RightTab::Dims,
            show_tags: true,
            snap_enabled: true,
            formula_mode: false,
            show_all_guides: false,
            show_all_lines: true,
            hidden_jobs: HashSet::new(),
            hidden_group_keys: HashSet::new(),
            highlighted_guide_id: None,
            highlighted_shape_id: None,
            view_zoom: 0.25,
            view_pan_x: 0.0,
            view_pan_y: 0.0,
            fit_requested: true,
            cursor_world: [0.0, 0.0],
            last_snap: None,
            vcb_text: String::new(),
            offset_mm_text: "20".into(),
            formula_bar: FormulaBarState::default(),
            job_modal: JobModalState::default(),
            toast: None,
            allow_gcode_export: true,
            seq: 1000,
        };
        st.ensure_base_guides();
        st.apply_formulas();
        st
    }

    pub fn next_guide_name(&self, kind: &str) -> String {
        let prefix = if kind == "hline" { "hline" } else { "vline" };
        let used: HashSet<&str> = self
            .working
            .guides
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        let mut idx = 0usize;
        loop {
            let candidate = format!("{prefix}{idx}");
            if !used.contains(candidate.as_str()) {
                return candidate;
            }
            idx += 1;
        }
    }

    /// 1:1 port of `ensureBaseGuides()` from `door_studio.js` lines 3010-3053.
    pub fn ensure_base_guides(&mut self) {
        if !self.working.guides.is_empty() {
            self.apply_formulas();
            return;
        }
        let w = self.working.params.width.max(50.0);
        let h = self.working.params.height.max(50.0);
        self.working.guides = vec![
            Guide {
                id: self.next_id("g"),
                kind: "vline".into(),
                name: "vline0".into(),
                formula: Some("0".into()),
                pos: Some(0.0),
                ..Default::default()
            },
            Guide {
                id: self.next_id("g"),
                kind: "vline".into(),
                name: "vline1".into(),
                formula: Some("w".into()),
                pos: Some(round1(w)),
                ..Default::default()
            },
            Guide {
                id: self.next_id("g"),
                kind: "hline".into(),
                name: "hline0".into(),
                formula: Some("0".into()),
                pos: Some(0.0),
                ..Default::default()
            },
            Guide {
                id: self.next_id("g"),
                kind: "hline".into(),
                name: "hline1".into(),
                formula: Some("h".into()),
                pos: Some(round1(h)),
                ..Default::default()
            },
        ];

        let mut seen: HashSet<String> = ["v:0", "v:w", "h:0", "h:h"]
            .into_iter()
            .map(String::from)
            .collect();
        let mut extra_count = 0usize;
        let shapes = self.working.shapes.clone();
        for s in &shapes {
            if extra_count >= 16 {
                break;
            }
            let Some(ref formula) = s.formula else {
                continue;
            };
            for clause in formula.split(';') {
                if extra_count >= 16 {
                    break;
                }
                let Some((raw_k, raw_expr)) = clause.split_once('=') else {
                    continue;
                };
                let k = raw_k.trim().to_ascii_lowercase();
                let kind = match k.as_str() {
                    "x" | "x1" | "x2" | "cx" => "vline",
                    "y" | "y1" | "y2" | "cy" => "hline",
                    _ => continue,
                };
                let expr = raw_expr.trim();
                if expr.is_empty() {
                    continue;
                }
                let norm: String = expr
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .flat_map(char::to_lowercase)
                    .collect();
                let sig = format!("{}:{norm}", if kind == "vline" { "v" } else { "h" });
                if !seen.insert(sig) {
                    continue;
                }
                let gid = self.next_id("g");
                let gname = self.next_guide_name(kind);
                self.working.guides.push(Guide {
                    id: gid,
                    kind: kind.into(),
                    name: gname,
                    formula: Some(expr.to_string()),
                    pos: Some(0.0),
                    ..Default::default()
                });
                extra_count += 1;
            }
        }
        self.apply_formulas();
    }

    pub fn update_job_group(&mut self, gk: &str, tool: &str, job_key: &str, depth: f64) {
        let clean_tool = if tool.trim().is_empty() {
            "T1"
        } else {
            tool.trim()
        };
        let clean_depth = depth.max(0.0);
        let layer_name = build_mn_layer_name_str(clean_tool, job_key, clean_depth);
        self.push_undo();
        for s in &mut self.working.shapes {
            if s.job.is_some() && shape_group_key(s, &self.working.jobs) == gk {
                s.job = Some(job_key.to_string());
                s.tool = Some(clean_tool.to_string());
                s.depth = Some(clean_depth);
                s.layer_name = Some(layer_name.clone());
            }
        }
        self.working.jobs.insert(
            job_key.to_string(),
            mn_door_model::JobConfig {
                layer: layer_name,
                depth: Some(clean_depth),
                tool: Some(clean_tool.to_string()),
            },
        );
    }

    pub fn remove_job_group(&mut self, gk: &str) {
        self.push_undo();
        for s in &mut self.working.shapes {
            if s.job.is_some() && shape_group_key(s, &self.working.jobs) == gk {
                s.job = None;
                s.tool = None;
                s.depth = None;
                s.layer_name = None;
            }
        }
        self.hidden_group_keys.remove(gk);
        self.notify("Đã xóa công việc CNC khỏi nhóm nét.", false);
    }

    pub fn next_id(&mut self, prefix: &str) -> String {
        self.seq += 1;
        format!("{prefix}_{}", self.seq)
    }

    pub fn notify(&mut self, msg: impl Into<String>, is_err: bool) {
        self.toast = Some((msg.into(), is_err, Instant::now()));
    }

    pub fn active_toast(&self) -> Option<(&str, bool)> {
        let (msg, is_err, ts) = self.toast.as_ref()?;
        if ts.elapsed() < Duration::from_secs(4) {
            Some((msg.as_str(), *is_err))
        } else {
            None
        }
    }

    pub fn push_undo(&mut self) {
        self.undo_stack
            .push((self.working.shapes.clone(), self.working.guides.clone()));
        if self.undo_stack.len() > 80 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) {
        if let Some((shapes, guides)) = self.undo_stack.pop() {
            self.redo_stack
                .push((self.working.shapes.clone(), self.working.guides.clone()));
            self.working.shapes = shapes;
            self.working.guides = guides;
            self.selected_ids.clear();
            self.sync_formula_bar();
            self.notify("Đã hoàn tác (Undo).", false);
        }
    }

    pub fn redo(&mut self) {
        if let Some((shapes, guides)) = self.redo_stack.pop() {
            self.undo_stack
                .push((self.working.shapes.clone(), self.working.guides.clone()));
            self.working.shapes = shapes;
            self.working.guides = guides;
            self.selected_ids.clear();
            self.sync_formula_bar();
            self.notify("Đã làm lại (Redo).", false);
        }
    }

    pub fn select_template(&mut self, idx: usize) {
        if let Some(tpl) = self.templates.get(idx).cloned() {
            self.active_id = tpl.id.clone();
            self.working = tpl;
            self.selected_ids.clear();
            self.undo_stack.clear();
            self.redo_stack.clear();
            self.draw_stage = DrawStage::Idle;
            self.fit_requested = true;
            self.ensure_base_guides();
            self.sync_formula_bar();
        }
    }

    pub fn new_template(&mut self) {
        let id = self.next_id("usr");
        let tpl = DoorTemplate {
            id: id.clone(),
            name: format!("Mẫu Cánh Mới {}", self.seq),
            source: Some("ChinHuei_Door_Studio".into()),
            updated_at: Some("2026-11-21".into()),
            params: DoorParams::default(),
            variables: Vec::new(),
            jobs: default_jobs(),
            shapes: Vec::new(),
            guides: Vec::new(),
            extra: Default::default(),
        };
        self.user_ids.insert(id.clone());
        self.templates.insert(0, tpl.clone());
        self.active_id = id;
        self.working = tpl;
        self.selected_ids.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.fit_requested = true;
        self.ensure_base_guides();
        self.sync_formula_bar();
        self.notify("Đã tạo mẫu cửa mới.", false);
    }

    pub fn save_current_template(&mut self) {
        self.apply_formulas();
        if let Some(pos) = self.templates.iter().position(|t| t.id == self.working.id) {
            self.templates[pos] = self.working.clone();
        } else {
            self.user_ids.insert(self.working.id.clone());
            self.templates.insert(0, self.working.clone());
        }
        let path = templates_file_path();
        match save_templates_atomic(&path, &self.templates) {
            Ok(()) => self.notify(
                format!("Đã lưu mẫu \"{}\" ({}).", self.working.name, path.display()),
                false,
            ),
            Err(e) => self.notify(e, true),
        }
    }

    pub fn save_current_template_silent(&mut self) {
        self.apply_formulas();
        if let Some(pos) = self.templates.iter().position(|t| t.id == self.working.id) {
            self.templates[pos] = self.working.clone();
        } else {
            self.user_ids.insert(self.working.id.clone());
            self.templates.insert(0, self.working.clone());
        }
        let path = templates_file_path();
        let _ = save_templates_atomic(&path, &self.templates);
    }

    pub fn delete_template(&mut self, id: &str) {
        self.templates.retain(|t| t.id != id);
        self.user_ids.remove(id);
        let path = templates_file_path();
        let _ = save_templates_atomic(&path, &self.templates);
        if self.active_id == id && !self.templates.is_empty() {
            self.select_template(0);
        }
        self.notify("Đã xóa mẫu.", false);
    }

    pub fn apply_formulas(&mut self) {
        apply_formulas_to_template(&mut self.working);
    }

    pub fn variables_map(&self) -> HashMap<String, f64> {
        build_variables_map(&self.working)
    }

    pub fn is_shape_visible(&self, s: &Shape) -> bool {
        if !self.show_all_lines || s.hidden == Some(true) {
            return false;
        }
        let jk = s.job.as_deref().unwrap_or("none");
        if self.hidden_jobs.contains(jk) {
            return false;
        }
        let gk = shape_group_key(s, &self.working.jobs);
        if self.hidden_group_keys.contains(&gk) {
            return false;
        }
        true
    }

    pub fn get_group_shape_ids_for_shape(
        &self,
        shape_id: &str,
        info: &ContourGroupInfo,
    ) -> Vec<String> {
        let Some(&grp_idx) = info.by_shape_id.get(shape_id) else {
            return vec![shape_id.to_string()];
        };
        let shape_map: HashMap<&str, &Shape> = self
            .working
            .shapes
            .iter()
            .map(|s| (s.id.as_str(), s))
            .collect();
        let vis_ids: Vec<String> = info.groups[grp_idx]
            .shape_ids
            .iter()
            .filter(|sid| {
                shape_map
                    .get(sid.as_str())
                    .is_some_and(|s| self.is_shape_visible(s))
            })
            .cloned()
            .collect();
        if vis_ids.is_empty() {
            vec![shape_id.to_string()]
        } else {
            vis_ids
        }
    }

    pub fn delete_selected(&mut self) {
        if self.selected_ids.is_empty() {
            return;
        }
        self.push_undo();
        let sel: HashSet<String> = self.selected_ids.iter().cloned().collect();
        self.working.shapes.retain(|s| !sel.contains(&s.id));
        self.selected_ids.clear();
        self.sync_formula_bar();
        self.notify("Đã xóa đối tượng đã chọn.", false);
    }

    pub fn flip_pattern_x(&mut self) {
        let w = self.working.params.width;
        if self.working.shapes.is_empty() {
            return;
        }
        self.push_undo();
        for s in &mut self.working.shapes {
            s.formula = None;
            match s.shape_type.as_str() {
                "line" => {
                    s.x1 = Some(round1(w - s.x1.unwrap_or(0.0)));
                    s.x2 = Some(round1(w - s.x2.unwrap_or(0.0)));
                }
                "arc" => {
                    s.x1 = Some(round1(w - s.x1.unwrap_or(0.0)));
                    s.x2 = Some(round1(w - s.x2.unwrap_or(0.0)));
                    s.bulge = Some(-s.bulge.unwrap_or(0.0));
                }
                "rect" => {
                    let rx = s.x.unwrap_or(0.0);
                    let rw = s.w.unwrap_or(0.0);
                    s.x = Some(round1(w - rx - rw));
                }
                "circle" => {
                    s.cx = Some(round1(w - s.cx.unwrap_or(0.0)));
                }
                "point" => {
                    s.x = Some(round1(w - s.x.unwrap_or(0.0)));
                }
                _ => {}
            }
        }
        parametrize_template(&mut self.working);
        self.sync_formula_bar();
        self.notify("Đã đảo mặt hoa văn theo chiều ngang (X).", false);
    }

    pub fn offset_selected(&mut self, offset_mm: f64) {
        if self.selected_ids.is_empty() || offset_mm.abs() < 0.01 {
            return;
        }
        let sel: HashSet<String> = self.selected_ids.iter().cloned().collect();
        let mut new_shapes = Vec::new();
        for s in &self.working.shapes {
            if !sel.contains(&s.id) {
                continue;
            }
            let mut copy = s.clone();
            copy.formula = None;
            match copy.shape_type.as_str() {
                "rect" => {
                    let nw = copy.w.unwrap_or(0.0) - offset_mm * 2.0;
                    let nh = copy.h.unwrap_or(0.0) - offset_mm * 2.0;
                    if nw > 1.0 && nh > 1.0 {
                        copy.x = Some(round1(copy.x.unwrap_or(0.0) + offset_mm));
                        copy.y = Some(round1(copy.y.unwrap_or(0.0) + offset_mm));
                        copy.w = Some(round1(nw));
                        copy.h = Some(round1(nh));
                        new_shapes.push(copy);
                    }
                }
                "circle" => {
                    let nr = copy.r.unwrap_or(0.0) - offset_mm;
                    if nr > 1.0 {
                        copy.r = Some(round1(nr));
                        new_shapes.push(copy);
                    }
                }
                "line" => {
                    let x1 = copy.x1.unwrap_or(0.0);
                    let y1 = copy.y1.unwrap_or(0.0);
                    let x2 = copy.x2.unwrap_or(0.0);
                    let y2 = copy.y2.unwrap_or(0.0);
                    let len = (x2 - x1).hypot(y2 - y1);
                    if len > 0.1 {
                        let nx = -(y2 - y1) / len * offset_mm;
                        let ny = (x2 - x1) / len * offset_mm;
                        copy.x1 = Some(round1(x1 + nx));
                        copy.y1 = Some(round1(y1 + ny));
                        copy.x2 = Some(round1(x2 + nx));
                        copy.y2 = Some(round1(y2 + ny));
                        new_shapes.push(copy);
                    }
                }
                _ => {}
            }
        }
        if new_shapes.is_empty() {
            self.notify("Không tạo được nét Offset hợp lệ.", true);
            return;
        }
        self.push_undo();
        let mut new_ids = Vec::new();
        for mut ns in new_shapes {
            ns.id = self.next_id("off");
            new_ids.push(ns.id.clone());
            self.working.shapes.push(ns);
        }
        self.selected_ids = new_ids;
        self.sync_formula_bar();
        self.notify(format!("Đã Offset {offset_mm:.1} mm."), false);
    }

    pub fn open_job_modal_for_selection(&mut self) {
        if self.selected_ids.is_empty() {
            self.notify("Hãy chọn ít nhất 1 nét để gán công việc CNC.", true);
            return;
        }
        if let Some(first_id) = self.selected_ids.first()
            && let Some(s) = self.working.shapes.iter().find(|sh| &sh.id == first_id)
        {
            let jk = s.job.as_deref().unwrap_or("center").to_string();
            let tl = extract_shape_tool(s, &self.working.jobs);
            let dp = extract_shape_depth(s, &self.working.jobs);
            self.job_modal = JobModalState {
                open: true,
                tool: tl,
                job_key: jk,
                depth_text: fmt_job_depth_num(dp),
            };
        }
    }

    pub fn apply_job_modal(&mut self) {
        let depth_val: f64 = self
            .job_modal
            .depth_text
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .unwrap_or(0.0)
            .max(0.0);
        let tool = if self.job_modal.tool.trim().is_empty() {
            "T1".to_string()
        } else {
            self.job_modal.tool.trim().to_string()
        };
        let jk = self.job_modal.job_key.clone();
        let layer_name = build_mn_layer_name_str(&tool, &jk, depth_val);
        let sel: HashSet<String> = self.selected_ids.iter().cloned().collect();

        self.push_undo();
        for s in &mut self.working.shapes {
            if sel.contains(&s.id) {
                s.job = Some(jk.clone());
                s.tool = Some(tool.clone());
                s.depth = Some(depth_val);
                s.layer_name = Some(layer_name.clone());
            }
        }
        self.working.jobs.insert(
            jk,
            mn_door_model::JobConfig {
                layer: layer_name.clone(),
                depth: Some(depth_val),
                tool: Some(tool),
            },
        );
        self.job_modal.open = false;
        self.notify(format!("Đã gán layer {layer_name}."), false);
    }

    pub fn unassign_job_modal(&mut self) {
        let sel: HashSet<String> = self.selected_ids.iter().cloned().collect();
        self.push_undo();
        for s in &mut self.working.shapes {
            if sel.contains(&s.id) {
                s.job = None;
                s.tool = None;
                s.depth = None;
                s.layer_name = None;
            }
        }
        self.job_modal.open = false;
        self.notify("Đã bỏ gán công việc CNC cho nét đã chọn.", false);
    }

    pub fn sync_formula_bar(&mut self) {
        if self.selected_ids.len() != 1 {
            self.formula_bar.open = false;
            return;
        }
        let sid = &self.selected_ids[0];
        let Some(s) = self.working.shapes.iter().find(|sh| &sh.id == sid) else {
            self.formula_bar.open = false;
            return;
        };
        let mut map: HashMap<String, String> = HashMap::new();
        if let Some(ref f) = s.formula {
            for cl in f.split(';') {
                if let Some((k, v)) = cl.split_once('=') {
                    map.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                }
            }
        }

        let num_or_expr = |k: &str, v: Option<f64>| -> String {
            map.get(k).cloned().unwrap_or_else(|| {
                let n = v.unwrap_or(0.0);
                if n.fract() == 0.0 {
                    format!("{}", n as i64)
                } else {
                    format!("{n}")
                }
            })
        };

        self.formula_bar.shape_id = sid.clone();
        self.formula_bar.is_horiz = false;
        self.formula_bar.swapped_endpoints = false;
        self.formula_bar.open = true;
        match s.shape_type.as_str() {
            "line" => {
                let x1 = s.x1.unwrap_or(0.0);
                let y1 = s.y1.unwrap_or(0.0);
                let x2 = s.x2.unwrap_or(0.0);
                let y2 = s.y2.unwrap_or(0.0);
                let is_horiz = (x1 - x2).abs() >= 0.5;
                let swap = if is_horiz { x1 > x2 } else { y1 > y2 };
                self.formula_bar.is_horiz = is_horiz;
                self.formula_bar.swapped_endpoints = swap;
                if swap {
                    self.formula_bar.f_x1 = num_or_expr("x2", s.x2);
                    self.formula_bar.f_y1 = num_or_expr("y2", s.y2);
                    self.formula_bar.f_x2 = num_or_expr("x1", s.x1);
                    self.formula_bar.f_y2 = num_or_expr("y1", s.y1);
                } else {
                    self.formula_bar.f_x1 = num_or_expr("x1", s.x1);
                    self.formula_bar.f_y1 = num_or_expr("y1", s.y1);
                    self.formula_bar.f_x2 = num_or_expr("x2", s.x2);
                    self.formula_bar.f_y2 = num_or_expr("y2", s.y2);
                }
                self.formula_bar.f_bulge.clear();
            }
            "arc" => {
                let x1 = s.x1.unwrap_or(0.0);
                let y1 = s.y1.unwrap_or(0.0);
                let x2 = s.x2.unwrap_or(0.0);
                let y2 = s.y2.unwrap_or(0.0);
                let is_horiz = (x1 - x2).abs() >= 0.5;
                let swap = if is_horiz { x1 > x2 } else { y1 > y2 };
                self.formula_bar.is_horiz = is_horiz;
                self.formula_bar.swapped_endpoints = swap;
                if swap {
                    self.formula_bar.f_x1 = num_or_expr("x2", s.x2);
                    self.formula_bar.f_y1 = num_or_expr("y2", s.y2);
                    self.formula_bar.f_x2 = num_or_expr("x1", s.x1);
                    self.formula_bar.f_y2 = num_or_expr("y1", s.y1);
                } else {
                    self.formula_bar.f_x1 = num_or_expr("x1", s.x1);
                    self.formula_bar.f_y1 = num_or_expr("y1", s.y1);
                    self.formula_bar.f_x2 = num_or_expr("x2", s.x2);
                    self.formula_bar.f_y2 = num_or_expr("y2", s.y2);
                }
                self.formula_bar.f_bulge = num_or_expr("bulge", s.bulge);
            }
            "rect" => {
                self.formula_bar.f_x1 = num_or_expr("x", s.x);
                self.formula_bar.f_y1 = num_or_expr("y", s.y);
                self.formula_bar.f_x2 = num_or_expr("w", s.w);
                self.formula_bar.f_y2 = num_or_expr("h", s.h);
                self.formula_bar.f_bulge.clear();
            }
            "circle" => {
                self.formula_bar.f_x1 = num_or_expr("cx", s.cx);
                self.formula_bar.f_y1 = num_or_expr("cy", s.cy);
                self.formula_bar.f_x2 = num_or_expr("r", s.r);
                self.formula_bar.f_y2.clear();
                self.formula_bar.f_bulge.clear();
            }
            "point" => {
                self.formula_bar.f_x1 = num_or_expr("x", s.x);
                self.formula_bar.f_y1 = num_or_expr("y", s.y);
                self.formula_bar.f_x2.clear();
                self.formula_bar.f_y2.clear();
                self.formula_bar.f_bulge.clear();
            }
            _ => self.formula_bar.open = false,
        }
    }

    pub fn apply_formula_bar(&mut self) {
        if !self.formula_bar.open {
            return;
        }
        let vars = self.variables_map();
        let fb = self.formula_bar.clone();
        let Some(s) = self
            .working
            .shapes
            .iter()
            .find(|sh| sh.id == fb.shape_id)
            .cloned()
        else {
            return;
        };

        let (x1_e, y1_e, x2_e, y2_e) = if fb.swapped_endpoints {
            (
                fb.f_x2.trim(),
                fb.f_y2.trim(),
                fb.f_x1.trim(),
                fb.f_y1.trim(),
            )
        } else {
            (
                fb.f_x1.trim(),
                fb.f_y1.trim(),
                fb.f_x2.trim(),
                fb.f_y2.trim(),
            )
        };
        let next_formula = match s.shape_type.as_str() {
            "line" => format!("x1={x1_e}; y1={y1_e}; x2={x2_e}; y2={y2_e}"),
            "arc" => format!(
                "x1={x1_e}; y1={y1_e}; x2={x2_e}; y2={y2_e}; bulge={}",
                fb.f_bulge.trim()
            ),
            "rect" => format!(
                "x={}; y={}; w={}; h={}",
                fb.f_x1.trim(),
                fb.f_y1.trim(),
                fb.f_x2.trim(),
                fb.f_y2.trim()
            ),
            "circle" => format!(
                "cx={}; cy={}; r={}",
                fb.f_x1.trim(),
                fb.f_y1.trim(),
                fb.f_x2.trim()
            ),
            "point" => format!("x={}; y={}", fb.f_x1.trim(), fb.f_y1.trim()),
            _ => return,
        };

        // Validate expressions before applying
        for cl in next_formula.split(';') {
            if let Some((_, expr)) = cl.split_once('=')
                && let Err(e) = eval_formula_map(expr.trim(), &vars)
            {
                self.notify(format!("Lỗi công thức '{expr}': {e}"), true);
                return;
            }
        }

        self.push_undo();
        if let Some(target) = self
            .working
            .shapes
            .iter_mut()
            .find(|sh| sh.id == fb.shape_id)
        {
            target.formula = Some(next_formula);
        }
        self.apply_formulas();
        self.sync_formula_bar();
        self.notify("Đã áp dụng công thức cho nét.", false);
    }

    pub fn import_json_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON Mẫu Cửa", &["json"])
            .pick_file()
        else {
            return;
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            self.notify("Không đọc được file JSON.", true);
            return;
        };
        let list: Vec<DoorTemplate> = if let Ok(v) = serde_json::from_str::<Vec<DoorTemplate>>(&raw)
        {
            v
        } else if let Ok(one) = serde_json::from_str::<DoorTemplate>(&raw) {
            vec![one]
        } else if let Ok(lib) = serde_json::from_str::<mn_door_model::DoorLibraryFile>(&raw) {
            lib.templates
        } else {
            self.notify("Định dạng JSON mẫu cửa không hợp lệ.", true);
            return;
        };
        if list.is_empty() {
            self.notify("File JSON không chứa mẫu cửa nào.", true);
            return;
        }
        let count = list.len();
        for mut tpl in list {
            if tpl.id.trim().is_empty() {
                tpl.id = self.next_id("imp");
            }
            self.user_ids.insert(tpl.id.clone());
            self.templates.insert(0, tpl);
        }
        self.templates = enrich_library_templates(&self.templates);
        self.select_template(0);
        self.notify(format!("Đã nhập {count} mẫu từ JSON."), false);
    }

    pub fn export_json_dialog(&mut self) {
        self.apply_formulas();
        let default_name = format!(
            "{}.json",
            if self.working.name.trim().is_empty() {
                "door_template"
            } else {
                self.working.name.trim()
            }
        );
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("JSON Mẫu Cửa", &["json"])
            .save_file()
        else {
            return;
        };
        match serde_json::to_string_pretty(&self.working) {
            Ok(txt) => match fs::write(&path, txt.as_bytes()) {
                Ok(()) => self.notify(format!("Đã xuất JSON: {}", path.display()), false),
                Err(e) => self.notify(format!("Lỗi ghi JSON: {e}"), true),
            },
            Err(e) => self.notify(format!("Lỗi serialize JSON: {e}"), true),
        }
    }

    pub fn import_dxf_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("AutoCAD DXF", &["dxf"])
            .pick_file()
        else {
            return;
        };
        let Ok(dxf_text) = fs::read_to_string(&path) else {
            self.notify("Không đọc được file DXF (chỉ hỗ trợ ASCII DXF).", true);
            return;
        };
        let base_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("DXF_Door");
        let src_str = path.to_string_lossy().to_string();
        let imported = import_dxf_text_to_templates(&dxf_text, base_name, &src_str, "2026-11-21");
        if imported.is_empty() {
            self.notify("Không nhận diện được cánh cửa hợp lệ trong file DXF.", true);
            return;
        }
        let cnt = imported.len();
        for tpl in imported.into_iter().rev() {
            self.user_ids.insert(tpl.id.clone());
            self.templates.insert(0, tpl);
        }
        self.select_template(0);
        self.notify(format!("Đã nhập {cnt} mẫu cánh từ DXF."), false);
    }

    #[allow(dead_code)]
    pub fn export_door_files_dialog(&mut self) {
        self.apply_formulas();
        let plan = match build_door_geometry(&self.working) {
            Ok(p) => p,
            Err(e) => {
                self.notify(e, true);
                return;
            }
        };

        let Some(folder) = rfd::FileDialog::new()
            .set_title("Chọn thư mục xuất file CNC (.dxf) và 3D (.obj)")
            .pick_folder()
        else {
            return;
        };

        let safe_stem: String = self
            .working
            .name
            .trim()
            .chars()
            .map(|c| {
                if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let stem = if safe_stem.is_empty() {
            "ChinHuei_Door_Export".to_string()
        } else {
            safe_stem
        };
        let dxf_path = folder.join(format!("{stem}_CNC.dxf"));
        let obj_path = folder.join(format!("{stem}_3D.obj"));

        if let Err(e) = write_cnc_dxf(&plan, &dxf_path) {
            self.notify(e, true);
            return;
        }
        if let Err(e) = write_door_obj(&plan, &obj_path) {
            self.notify(e, true);
            return;
        }

        let frame_txt = if plan.stats.frame_built {
            "có Khung Composite"
        } else {
            "không khung (Value=0)"
        };
        self.notify(
            format!(
                "Đã xuất {}_CNC.dxf & {}_3D.obj ({} nét CNC, {frame_txt}).",
                stem, stem, plan.stats.cnc_created
            ),
            false,
        );
    }

    pub fn add_drawn_shape(&mut self, mut shape: Shape) {
        self.push_undo();
        shape.id = self.next_id("sh");
        let id = shape.id.clone();
        self.working.shapes.push(shape);
        self.selected_ids = vec![id];
        self.sync_formula_bar();
    }

    pub fn add_arc_from_3_pts(&mut self, p1: [f64; 2], p2: [f64; 2], p3: [f64; 2]) {
        let bulge = round1(calc_bulge_f64(p1[0], p1[1], p2[0], p2[1], p3[0], p3[1]));
        self.add_drawn_shape(Shape {
            shape_type: "arc".into(),
            x1: Some(round1(p1[0])),
            y1: Some(round1(p1[1])),
            x2: Some(round1(p2[0])),
            y2: Some(round1(p2[1])),
            bulge: Some(bulge),
            ..Default::default()
        });
    }

    pub fn set_active_tab(&mut self, tab: AppTab) {
        if self.active_tab == tab {
            return;
        }
        if self.active_tab == AppTab::Production {
            self.draw_stage = DrawStage::Idle;
            self.job_modal.open = false;
        }
        self.active_tab = tab;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mn_door_model::JobConfig;

    fn seg(
        id: &str,
        kind: &str,
        p1: [f64; 2],
        p2: [f64; 2],
        bulge: Option<f64>,
        job: Option<&str>,
        depth: Option<f64>,
    ) -> Shape {
        Shape {
            id: id.into(),
            shape_type: kind.into(),
            x1: Some(p1[0]),
            y1: Some(p1[1]),
            x2: Some(p2[0]),
            y2: Some(p2[1]),
            bulge,
            job: job.map(String::from),
            tool: job.map(|_| "T1".into()),
            depth,
            ..Default::default()
        }
    }

    #[test]
    fn contour_group_chains_touching_line_and_arc() {
        let mut jobs = BTreeMap::new();
        jobs.insert(
            "center".into(),
            JobConfig {
                layer: "MN_Door_line_T1S3".into(),
                depth: Some(3.0),
                tool: Some("T1".into()),
            },
        );

        let shapes = vec![
            // Connected contour: l1 -> a1 (within 0.4mm) -> l2
            seg(
                "l1",
                "line",
                [100.0, 100.0],
                [100.0, 300.0],
                None,
                Some("center"),
                Some(3.0),
            ),
            seg(
                "a1",
                "arc",
                [100.4, 300.0],
                [300.0, 300.0],
                Some(60.0),
                Some("center"),
                Some(3.0),
            ),
            seg(
                "l2",
                "line",
                [300.0, 300.0],
                [300.0, 100.0],
                None,
                Some("center"),
                Some(3.0),
            ),
            // Different depth -> separate contour group
            seg(
                "l_diff_depth",
                "line",
                [300.0, 100.0],
                [100.0, 100.0],
                None,
                Some("center"),
                Some(5.0),
            ),
            // Disconnected by 2.0mm (> 0.5mm CHAIN_TOL_MM) -> separate contour group
            seg(
                "l_gap",
                "line",
                [102.0, 100.0],
                [102.0, 50.0],
                None,
                Some("center"),
                Some(3.0),
            ),
            // Unassigned -> not included in ContourGroupInfo
            seg(
                "l_unassigned",
                "line",
                [100.0, 100.0],
                [500.0, 500.0],
                None,
                None,
                None,
            ),
        ];

        let info = compute_assigned_contour_groups(&shapes, &jobs);
        assert_eq!(info.groups.len(), 3);
        let g_l1 = &info.groups[info.by_shape_id["l1"]];
        assert_eq!(g_l1.shape_ids, vec!["l1", "a1", "l2"]);
        assert_eq!(info.by_shape_id["a1"], info.by_shape_id["l1"]);
        assert_eq!(info.by_shape_id["l2"], info.by_shape_id["l1"]);
        assert_eq!(
            info.groups[info.by_shape_id["l_diff_depth"]].shape_ids,
            vec!["l_diff_depth"]
        );
        assert_eq!(
            info.groups[info.by_shape_id["l_gap"]].shape_ids,
            vec!["l_gap"]
        );
        assert!(!info.by_shape_id.contains_key("l_unassigned"));
    }

    #[test]
    fn contour_group_arc_bounds_includes_apex() {
        let mut jobs = BTreeMap::new();
        jobs.insert(
            "center".into(),
            JobConfig {
                layer: "MN_Door_line_T1S3".into(),
                depth: Some(3.0),
                tool: Some("T1".into()),
            },
        );
        let shapes = vec![seg(
            "arch",
            "arc",
            [100.0, 100.0],
            [300.0, 100.0],
            Some(80.0),
            Some("center"),
            Some(3.0),
        )];
        let info = compute_assigned_contour_groups(&shapes, &jobs);
        assert_eq!(info.groups.len(), 1);
        let b = info.groups[0].bounds;
        assert!((b[0] - 100.0).abs() < 1e-6);
        assert!((b[2] - 300.0).abs() < 1e-6);
        assert!(
            b[3] >= 179.9 && b[3] <= 180.1,
            "expected max_y ~180, got {}",
            b[3]
        );
    }
}

#[cfg(test)]
mod tab_tests {
    use super::*;

    #[test]
    fn app_tabs_match_order_and_labels() {
        assert_eq!(AppTab::ALL.len(), 4);
        assert_eq!(AppTab::ALL[0].label(), "Thông Tin Đơn Hàng");
        assert_eq!(AppTab::ALL[1].label(), "Sản xuất");
        assert_eq!(AppTab::ALL[2].label(), "Nesting & Gcode");
        assert_eq!(AppTab::ALL[3].label(), "Cài Đặt");
    }

    #[test]
    fn default_tab_is_order_info() {
        let st = StudioState::load_initial();
        assert_eq!(st.active_tab, AppTab::OrderInfo);
    }

    #[test]
    fn switching_from_production_resets_transient_state() {
        let mut st = StudioState::load_initial();
        st.set_active_tab(AppTab::Production);
        st.draw_stage = DrawStage::LineStart([10.0, 20.0]);
        st.job_modal.open = true;

        st.set_active_tab(AppTab::NestingGcode);
        assert_eq!(st.active_tab, AppTab::NestingGcode);
        assert!(matches!(st.draw_stage, DrawStage::Idle));
        assert!(!st.job_modal.open);
    }
}
