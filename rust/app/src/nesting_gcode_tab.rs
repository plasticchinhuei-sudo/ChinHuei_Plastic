//! Tab 3: Nesting & G-code UI (Powered by verbatim `mn-nesting-engine` + `mn-gcode-engine`).

#![forbid(unsafe_code)]

use crate::fonts::{
    COLOR_CANVAS_BG, COLOR_CENTER, COLOR_DANGER, COLOR_INK, COLOR_INSIDE,
    COLOR_LINE, COLOR_LINE_DARK, COLOR_MINI_ACTIVE_BG, COLOR_MINI_ACTIVE_BORDER,
    COLOR_MINI_ACTIVE_FG, COLOR_MUTED, COLOR_PANEL, COLOR_PANEL_SUB, COLOR_POCKET, COLOR_PRIMARY,
    COLOR_PRIMARY_DARK, COLOR_PRIMARY_SOFT, COLOR_SELECTED, bold_font, bold_text,
    draw_del_x_button, mn_danger_button, mn_primary_button, mn_secondary_button,
};
use crate::orders_tab::order_xlsx::zip_store;
use crate::qr_label_print::{
    QrLabelSize, build_thermal_qr_labels_html_with_size, open_qr_labels_in_browser_with_size,
};
use crate::state::StudioState;
use crate::ui_layout::{
    NEST_BOTTOM_MAX_H, NEST_BOTTOM_MIN_H, NEST_LEFT_MAX_W, NEST_LEFT_MIN_W, NEST_RIGHT_MAX_W,
    NEST_RIGHT_MIN_W, UiLayoutManager, with_locked_panel_rect,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, Vec2,
};
use mn_door_model::{
    CATALOG_COLOR_SPECS, build_product_code, extract_style_code, frame_spec_from_wall,
    infer_door_type, normalize_color_code, parse_product_code, round1,
};
use mn_gcode_engine::{
    CncProfile, DoorQueueItem, LayerJobOverride, MARK_SQUARE_LAYER_KEY, NestingRunConfig,
    OUTER_CUT_LAYER_KEY, OpKind, SheetSide, SheetToolpathPlan, UnitQrLabel,
    assign_sheet_stt_orders, build_nesting_job, build_sheet_toolpath_for_side,
    collect_template_layer_summaries, emit_sheet_filename, emit_sheet_gcode,
    format_canonical_mn_layer_name, is_lamello_tool, mark_square_cad_points, parse_layer_spec,
    resolve_depth_expression, resolve_layer_for_profile, sheet_has_bottom_side,
};
use mn_nesting_engine::run_nesting_job;
use mn_nesting_engine::types::{
    LayoutOutput, PlacementOutput, ProgressOutput, ResultOutput, SheetOutput,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NestingSubTab {
    Diagram,
    Preview,
}

struct WorkerShared {
    progress: ProgressOutput,
    preview_layouts: Option<Vec<LayoutOutput>>,
    finished: Option<ResultOutput>,
}

impl Default for WorkerShared {
    fn default() -> Self {
        Self {
            progress: ProgressOutput {
                running: false,
                overall_percent: 0.0,
                optimization_iteration: 0,
                optimization_total: 0,
                message: String::new(),
            },
            preview_layouts: None,
            finished: None,
        }
    }
}

pub struct NestingGcodeState {
    pub queue: Vec<DoorQueueItem>,
    pub profiles: Vec<CncProfile>,
    pub active_profile_idx: usize,
    pub nesting_cfg: NestingRunConfig,
    pub layer_jobs: Vec<LayerJobOverride>,
    layer_job_counts: HashMap<String, usize>,
    collapsed_tool_groups: HashSet<String>,
    pub bottom_jobs_collapsed: bool,
    next_queue_seq: usize,

    pub sub_tab: NestingSubTab,
    pub result: Option<ResultOutput>,
    pub selected_layout_idx: usize,
    pub selected_sheet_idx: usize,
    pub selected_side: SheetSide,
    pub cached_plan: Option<SheetToolpathPlan>,
    pub cached_top_plan: Option<SheetToolpathPlan>,
    pub cached_bottom_plan: Option<SheetToolpathPlan>,
    pub cached_gcode: String,
    pub plan_dirty: bool,
    pub settings_dirty: bool,

    pub running: bool,
    pub progress: ProgressOutput,
    cancel_flag: Arc<AtomicBool>,
    worker_shared: Arc<Mutex<WorkerShared>>,

    pub view_zoom: f32,
    pub view_pan_x: f32,
    pub view_pan_y: f32,
    pub fit_requested: bool,

    pub sim_playing: bool,
    pub sim_progress: f32,
    pub sim_speed: f32,
    last_frame_time: Option<Instant>,

    pub last_exported_nc_files: Vec<String>,
    pub last_exported_sheet_count: usize,
    pub active_order_summary: Option<String>,
    pub sync_cnc_to_order_requested: bool,
}

impl NestingGcodeState {
    pub fn from_loaded(
        mut profiles: Vec<CncProfile>,
        active_idx: usize,
        _profile_source_note: String,
    ) -> Self {
        if profiles.is_empty() {
            profiles.push(CncProfile::default_composite_cnc());
        }
        let active_idx = active_idx.min(profiles.len().saturating_sub(1));
        let nesting_cfg = NestingRunConfig::from_profile(&profiles[active_idx]);
        Self {
            queue: Vec::new(),
            profiles,
            active_profile_idx: active_idx,
            nesting_cfg,
            layer_jobs: Vec::new(),
            layer_job_counts: HashMap::new(),
            collapsed_tool_groups: HashSet::new(),
            bottom_jobs_collapsed: false,
            next_queue_seq: 1,
            sub_tab: NestingSubTab::Diagram,
            result: None,
            selected_layout_idx: 0,
            selected_sheet_idx: 0,
            selected_side: SheetSide::Top,
            cached_plan: None,
            cached_top_plan: None,
            cached_bottom_plan: None,
            cached_gcode: String::new(),
            plan_dirty: false,
            settings_dirty: false,
            running: false,
            progress: ProgressOutput {
                running: false,
                overall_percent: 0.0,
                optimization_iteration: 0,
                optimization_total: 0,
                message: "Sẵn sàng chạy Nesting & sinh mã G-code.".into(),
            },
            cancel_flag: Arc::new(AtomicBool::new(false)),
            worker_shared: Arc::new(Mutex::new(WorkerShared::default())),
            view_zoom: 0.25,
            view_pan_x: 0.0,
            view_pan_y: 0.0,
            fit_requested: true,
            sim_playing: false,
            sim_progress: 1.0,
            sim_speed: 3.0,
            last_frame_time: None,
            last_exported_nc_files: Vec::new(),
            last_exported_sheet_count: 0,
            active_order_summary: None,
            sync_cnc_to_order_requested: false,
        }
    }

    pub fn active_profile(&self) -> &CncProfile {
        &self.profiles[self
            .active_profile_idx
            .min(self.profiles.len().saturating_sub(1))]
    }

    pub fn active_profile_mut(&mut self) -> &mut CncProfile {
        let idx = self
            .active_profile_idx
            .min(self.profiles.len().saturating_sub(1));
        &mut self.profiles[idx]
    }

    pub fn select_profile_index(&mut self, idx: usize) {
        if idx < self.profiles.len() {
            if idx != self.active_profile_idx {
                self.active_profile_idx = idx;
                self.layer_jobs.clear();
                self.settings_dirty = true;
            }
            self.nesting_cfg = NestingRunConfig::from_profile(&self.profiles[idx]);
            let skip_outer = self.profiles[idx].skip_outer_cut;
            for j in &mut self.layer_jobs {
                if j.layer_name == OUTER_CUT_LAYER_KEY || j.layer_name == MARK_SQUARE_LAYER_KEY {
                    j.skip = skip_outer;
                }
            }
            self.plan_dirty = true;
        }
    }

    pub fn sync_layer_jobs_to_active_profile(&mut self) {
        let current = self.layer_jobs.clone();
        let saved = &mut self.active_profile_mut().saved_layer_jobs;
        for job in current {
            if let Some(pos) = saved.iter().position(|s| s.layer_name == job.layer_name) {
                saved[pos] = job;
            } else {
                saved.push(job);
            }
        }
    }

    pub fn outer_and_mark_square_enabled(&self) -> bool {
        if self.active_profile().skip_outer_cut {
            return false;
        }
        let mut saw_sys = false;
        let mut any_active = false;
        for j in &self.layer_jobs {
            if j.layer_name == OUTER_CUT_LAYER_KEY || j.layer_name == MARK_SQUARE_LAYER_KEY {
                saw_sys = true;
                if !j.skip {
                    any_active = true;
                }
            }
        }
        if saw_sys { any_active } else { true }
    }

    pub fn set_outer_and_mark_square_enabled(&mut self, enabled: bool) {
        self.active_profile_mut().skip_outer_cut = !enabled;
        for j in &mut self.layer_jobs {
            if j.layer_name == OUTER_CUT_LAYER_KEY || j.layer_name == MARK_SQUARE_LAYER_KEY {
                j.skip = !enabled;
            }
        }
        self.sync_layer_jobs_to_active_profile();
        self.plan_dirty = true;
        self.settings_dirty = true;
    }

    pub fn set_nest_by_wing_size(&mut self, enabled: bool, studio: &mut StudioState) {
        if self.active_profile().nest_by_wing_size == enabled
            && self.nesting_cfg.nest_by_wing_size == enabled
        {
            return;
        }
        self.active_profile_mut().nest_by_wing_size = enabled;
        self.nesting_cfg.nest_by_wing_size = enabled;
        self.settings_dirty = true;
        if self.result.is_some() && !self.queue.is_empty() && !self.running {
            self.start_nesting(studio);
        } else {
            self.plan_dirty = true;
        }
    }

    fn start_nesting(&mut self, studio: &mut StudioState) {
        if self.running {
            return;
        }
        if self.queue.is_empty() {
            studio.notify("Danh sách phôi trống — hãy thêm cánh cửa trước.", true);
            return;
        }

        let job = build_nesting_job(&self.queue, &self.nesting_cfg);
        self.cancel_flag.store(false, Ordering::Relaxed);
        if let Ok(mut guard) = self.worker_shared.lock() {
            guard.progress = ProgressOutput {
                running: true,
                overall_percent: 5.0,
                optimization_iteration: 0,
                optimization_total: 10,
                message: "Đang khởi chạy động cơ Rust Nesting...".into(),
            };
            guard.preview_layouts = None;
            guard.finished = None;
        }

        self.running = true;
        self.progress = ProgressOutput {
            running: true,
            overall_percent: 5.0,
            optimization_iteration: 0,
            optimization_total: 10,
            message: "Đang khởi chạy động cơ Rust Nesting...".into(),
        };
        self.result = None;
        self.cached_plan = None;
        self.cached_top_plan = None;
        self.cached_bottom_plan = None;
        self.cached_gcode.clear();
        self.selected_layout_idx = 0;
        self.selected_sheet_idx = 0;
        self.selected_side = SheetSide::Top;
        self.fit_requested = true;
        self.sim_playing = false;
        self.sim_progress = 1.0;

        let cancel = Arc::clone(&self.cancel_flag);
        let shared = Arc::clone(&self.worker_shared);

        std::thread::spawn(move || {
            let final_res = run_nesting_job(&job, &cancel, |prog, prev_opt| {
                if let Ok(mut guard) = shared.lock() {
                    guard.progress = prog;
                    if let Some(prev) = prev_opt {
                        guard.preview_layouts = Some(prev);
                    }
                }
            });
            if let Ok(mut guard) = shared.lock() {
                guard.finished = Some(final_res);
            }
        });
    }

    fn stop_nesting(&mut self) {
        self.cancel_flag.store(true, Ordering::Relaxed);
    }

    fn poll_worker(&mut self, ctx: &egui::Context, studio: &mut StudioState) {
        if !self.running {
            return;
        }
        let mut finished_opt = None;
        let mut prev_opt = None;
        if let Ok(mut guard) = self.worker_shared.lock() {
            self.progress = guard.progress.clone();
            prev_opt = guard.preview_layouts.take();
            finished_opt = guard.finished.take();
        }
        if let Some(prev) = prev_opt {
            self.result = Some(ResultOutput {
                ok: true,
                layouts: prev,
                population_total: 10,
                message: self.progress.message.clone(),
                cancelled: false,
            });
            self.plan_dirty = true;
        }
        if let Some(res) = finished_opt {
            self.running = false;
            self.progress.running = false;
            self.progress.overall_percent = if res.cancelled { 0.0 } else { 100.0 };
            self.progress.message = res.message.clone();
            if !res.cancelled {
                self.result = Some(res.clone());
                self.selected_layout_idx = 0;
                self.selected_sheet_idx = 0;
                self.selected_side = SheetSide::Top;
                self.plan_dirty = true;
                self.fit_requested = true;
                self.sim_progress = 1.0;
                studio.notify(res.message, !res.ok);
            } else {
                studio.notify(res.message, true);
            }
        } else {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn active_layout_and_sheet(&self) -> Option<(&LayoutOutput, &SheetOutput)> {
        let res = self.result.as_ref()?;
        let l_idx = self
            .selected_layout_idx
            .min(res.layouts.len().saturating_sub(1));
        let layout = res.layouts.get(l_idx)?;
        let s_idx = self
            .selected_sheet_idx
            .min(layout.sheets.len().saturating_sub(1));
        let sheet = layout.sheets.get(s_idx)?;
        Some((layout, sheet))
    }

    fn active_sheet_global_index_and_total(&self) -> Option<(usize, usize)> {
        let res = self.result.as_ref()?;
        let l_idx = self
            .selected_layout_idx
            .min(res.layouts.len().saturating_sub(1));
        let layout = res.layouts.get(l_idx)?;
        let s_idx = self
            .selected_sheet_idx
            .min(layout.sheets.len().saturating_sub(1));
        let prev: usize = res.layouts[..l_idx].iter().map(|l| l.sheets.len()).sum();
        let total: usize = res.layouts.iter().map(|l| l.sheets.len()).sum();
        Some((prev + s_idx + 1, total.max(1)))
    }

    fn current_sheet_nc_filename(&self, plan: &SheetToolpathPlan) -> String {
        let profile = self.active_profile();
        let fallback_top = self
            .cached_top_plan
            .as_ref()
            .map(|p| emit_sheet_filename(p, profile))
            .unwrap_or_else(|| emit_sheet_filename(plan, profile));
        let Some((_, sheet)) = self.active_layout_and_sheet() else {
            return fallback_top;
        };
        let (global_no, total) = self
            .active_sheet_global_index_and_total()
            .unwrap_or((plan.sheet_index.max(1), 1));
        let queue_map: HashMap<&str, &DoorQueueItem> =
            self.queue.iter().map(|qi| (qi.id.as_str(), qi)).collect();
        let (stem, ext) =
            resolve_sheet_nc_base_stem(sheet, &queue_map, &fallback_top, global_no, total);
        format_sheet_nc_filename(&stem, plan.side, &ext)
    }

    fn ensure_plan_up_to_date(&mut self) {
        let Some((layout, sheet)) = self.active_layout_and_sheet() else {
            self.cached_plan = None;
            self.cached_top_plan = None;
            self.cached_bottom_plan = None;
            self.cached_gcode.clear();
            self.plan_dirty = false;
            return;
        };
        let layout = layout.clone();
        let sheet = sheet.clone();
        if !sheet_has_bottom_side(&sheet) && self.selected_side.is_bottom() {
            self.selected_side = SheetSide::Top;
            self.plan_dirty = true;
        }
        if !self.plan_dirty && self.cached_plan.is_some() && self.cached_top_plan.is_some() {
            return;
        }
        let profile = self.active_profile().clone();
        let top_plan = build_sheet_toolpath_for_side(
            &layout,
            &sheet,
            &profile,
            &self.layer_jobs,
            SheetSide::Top,
        );
        let bot_plan = sheet_has_bottom_side(&sheet).then(|| {
            build_sheet_toolpath_for_side(
                &layout,
                &sheet,
                &profile,
                &self.layer_jobs,
                SheetSide::Bottom,
            )
        });
        let active_plan = if self.selected_side.is_bottom() {
            bot_plan.clone().unwrap_or_else(|| top_plan.clone())
        } else {
            top_plan.clone()
        };
        let gcode = emit_sheet_gcode(&active_plan, &profile, "CHIN_HUEI_Door_Studio");
        self.cached_top_plan = Some(top_plan);
        self.cached_bottom_plan = bot_plan;
        self.cached_plan = Some(active_plan);
        self.cached_gcode = gcode;
        self.plan_dirty = false;
    }

    fn sync_layer_jobs(&mut self, studio: &StudioState) {
        let mut discovered: BTreeMap<String, (Option<String>, usize, f64)> = BTreeMap::new();
        let sheet_thickness;

        if let Some(res) = self.result.as_ref()
            && res.layouts.iter().any(|l| !l.sheets.is_empty())
        {
            sheet_thickness = self
                .active_layout_and_sheet()
                .map(|(l, _)| l.thickness.max(1.0))
                .unwrap_or_else(|| res.layouts.first().map_or(42.0, |l| l.thickness.max(1.0)));
            let mut total_parts = 0usize;
            let mut bottom_sheets = 0usize;
            for layout in &res.layouts {
                let lay_t = layout.thickness.max(1.0);
                for sheet in &layout.sheets {
                    total_parts += sheet.placements.len();
                    if sheet_has_bottom_side(sheet) {
                        bottom_sheets += 1;
                    }
                    for p in &sheet.placements {
                        if let Some(layers) = p.draw_layers.as_ref() {
                            for layer in layers {
                                let lname = layer
                                    .layer_name
                                    .as_deref()
                                    .or(layer.name.as_deref())
                                    .unwrap_or("MN_Center")
                                    .to_string();
                                let path_cnt = layer.paths.as_ref().map_or(0, |v| v.len()).max(1);
                                let jt = layer.r#type.clone();
                                discovered
                                    .entry(lname)
                                    .and_modify(|e| {
                                        e.1 += path_cnt;
                                        if e.0.is_none() {
                                            e.0 = jt.clone();
                                        }
                                    })
                                    .or_insert((jt, path_cnt, lay_t));
                            }
                        }
                    }
                }
            }
            if bottom_sheets > 0 {
                discovered.insert(
                    MARK_SQUARE_LAYER_KEY.to_string(),
                    (Some("mark_square".into()), bottom_sheets, sheet_thickness),
                );
            }
            discovered.insert(
                OUTER_CUT_LAYER_KEY.to_string(),
                (Some("outer".into()), total_parts, sheet_thickness),
            );
        } else if !self.queue.is_empty() {
            sheet_thickness = self.queue.first().map_or(42.0, |q| q.thickness.max(1.0));
            let mut total_parts = 0usize;
            for item in &self.queue {
                let qty = item.qty.max(1);
                total_parts += qty;
                let item_t = item.thickness.max(1.0);
                for (lname, jtype, cnt) in collect_template_layer_summaries(&item.template) {
                    let jt = Some(jtype);
                    discovered
                        .entry(lname)
                        .and_modify(|e| e.1 += cnt * qty)
                        .or_insert((jt, cnt * qty, item_t));
                }
            }
            discovered.insert(
                MARK_SQUARE_LAYER_KEY.to_string(),
                (Some("mark_square".into()), total_parts, sheet_thickness),
            );
            discovered.insert(
                OUTER_CUT_LAYER_KEY.to_string(),
                (Some("outer".into()), total_parts, sheet_thickness),
            );
        } else {
            sheet_thickness = studio.working.params.thickness.max(1.0);
            for (lname, jtype, cnt) in collect_template_layer_summaries(&studio.working) {
                discovered.insert(lname, (Some(jtype), cnt, sheet_thickness));
            }
            discovered.insert(
                MARK_SQUARE_LAYER_KEY.to_string(),
                (Some("mark_square".into()), 1, sheet_thickness),
            );
            discovered.insert(
                OUTER_CUT_LAYER_KEY.to_string(),
                (Some("outer".into()), 1, sheet_thickness),
            );
        }

        self.layer_job_counts = discovered
            .iter()
            .map(|(k, (_, c, _))| (k.clone(), *c))
            .collect();

        let prev_len = self.layer_jobs.len();
        self.layer_jobs
            .retain(|j| discovered.contains_key(&j.layer_name));
        let mut structure_changed = self.layer_jobs.len() != prev_len;

        let profile = self.active_profile().clone();
        let mut new_internals: Vec<LayerJobOverride> = Vec::new();
        let mut new_mark_square: Option<LayerJobOverride> = None;
        let mut new_outer: Option<LayerJobOverride> = None;

        for (lname, (jtype, _cnt, lay_t)) in &discovered {
            if self.layer_jobs.iter().any(|j| &j.layer_name == lname) {
                continue;
            }
            if let Some(mut saved) = profile
                .saved_layer_jobs
                .iter()
                .find(|j| &j.layer_name == lname)
                .cloned()
            {
                if lname == MARK_SQUARE_LAYER_KEY {
                    if profile.skip_outer_cut {
                        saved.skip = true;
                    }
                    new_mark_square = Some(saved);
                } else if lname == OUTER_CUT_LAYER_KEY {
                    if profile.skip_outer_cut {
                        saved.skip = true;
                    }
                    new_outer = Some(saved);
                } else {
                    new_internals.push(saved);
                }
                continue;
            }
            if lname == MARK_SQUARE_LAYER_KEY {
                let tool = profile.primary_cut_tool();
                let passes = tool.effective_passes();
                new_mark_square = Some(LayerJobOverride {
                    layer_name: lname.clone(),
                    kind: OpKind::MarkSquare,
                    tool_number: tool.normalized_number(),
                    depth_mm: sheet_thickness,
                    depth_expr: "pt".into(),
                    through: true,
                    passes,
                    passes_expr: passes.to_string(),
                    feed_override: tool.feed,
                    priority: usize::MAX,
                    priority_first: true,
                    corner_sweep: false,
                    pocket_offset: 0.0,
                    hole_diameter: None,
                    skip: profile.skip_outer_cut,
                });
            } else if lname == OUTER_CUT_LAYER_KEY {
                let tool = profile.primary_cut_tool();
                let passes = tool.effective_passes();
                new_outer = Some(LayerJobOverride {
                    layer_name: lname.clone(),
                    kind: OpKind::OuterCut,
                    tool_number: tool.normalized_number(),
                    depth_mm: sheet_thickness,
                    depth_expr: "pt".into(),
                    through: true,
                    passes,
                    passes_expr: passes.to_string(),
                    feed_override: tool.feed,
                    priority: usize::MAX,
                    priority_first: false,
                    corner_sweep: false,
                    pocket_offset: 0.0,
                    hole_diameter: None,
                    skip: profile.skip_outer_cut,
                });
            } else {
                new_internals.push(resolve_layer_for_profile(
                    lname,
                    jtype.as_deref(),
                    &profile,
                    *lay_t,
                ));
            }
        }

        if !new_internals.is_empty() || new_mark_square.is_some() || new_outer.is_some() {
            structure_changed = true;
            new_internals.sort_by(|a, b| {
                let rank = |k: OpKind| match k {
                    OpKind::MarkSquare | OpKind::Drill => 0u8,
                    OpKind::Pocket | OpKind::PocketOffset | OpKind::Lamello => 1,
                    OpKind::Inside => 2,
                    OpKind::Center => 3,
                    OpKind::CommonLine | OpKind::OuterCut | OpKind::OuterCutCw => 4,
                };
                rank(a.kind)
                    .cmp(&rank(b.kind))
                    .then_with(|| a.layer_name.cmp(&b.layer_name))
            });
            if let Some(sys_pos) = self.layer_jobs.iter().position(|j| {
                j.layer_name == OUTER_CUT_LAYER_KEY || j.layer_name == MARK_SQUARE_LAYER_KEY
            }) {
                for (offset, item) in new_internals.into_iter().enumerate() {
                    self.layer_jobs.insert(sys_pos + offset, item);
                }
            } else {
                self.layer_jobs.extend(new_internals);
            }
            if let Some(mark_sq) = new_mark_square {
                self.layer_jobs.push(mark_sq);
            }
            if let Some(outer) = new_outer {
                self.layer_jobs.push(outer);
            }
        }

        for (i, j) in self.layer_jobs.iter_mut().enumerate() {
            j.priority = i;
        }
        if structure_changed && self.result.is_some() {
            self.plan_dirty = true;
        }
    }

    fn export_all_gcode(&mut self, studio: &mut StudioState) {
        if !studio.allow_gcode_export {
            studio.notify(
                "Tài khoản chưa được cấp quyền xuất G-code (gcode.export).",
                true,
            );
            return;
        }
        let Some(res) = self.result.as_ref() else {
            studio.notify("Chưa có kết quả Nesting để xuất G-code.", true);
            return;
        };
        if res.layouts.is_empty() {
            studio.notify("Không có tấm ván nào trong kết quả Nesting.", true);
            return;
        }
        let profile = self.active_profile().clone();
        let bundle = build_gcode_export_zip(&self.queue, res, &profile, &self.layer_jobs);
        let Some(target_zip) = rfd::FileDialog::new()
            .set_title("Lưu gói G-code & Tem in (.zip)")
            .set_file_name(&bundle.default_zip_name)
            .add_filter("Gói CNC ZIP", &["zip"])
            .save_file()
        else {
            return;
        };
        if let Err(e) = fs::write(&target_zip, &bundle.zip_bytes) {
            studio.notify(format!("Lỗi ghi {}: {e}", target_zip.display()), true);
            return;
        }
        let nc_count = bundle.nc_files.len();
        self.last_exported_nc_files = bundle.nc_files;
        self.last_exported_sheet_count = bundle.sheet_count;
        let label_note = match bundle.label_file.as_deref() {
            Some(lf) => format!("{} tem in ({lf})", bundle.label_count),
            None => "0 tem in".to_string(),
        };
        studio.notify(
            format!(
                "Đã xuất gói ZIP ({nc_count} file .nc + {label_note}) tại {}",
                target_zip.display()
            ),
            false,
        );
    }

    fn export_current_sheet_gcode(&mut self, studio: &mut StudioState) {
        self.ensure_plan_up_to_date();
        let Some(plan) = self.cached_plan.as_ref() else {
            studio.notify("Chưa có đường dao tấm hiện tại để lưu.", true);
            return;
        };
        let default_name = self.current_sheet_nc_filename(plan);
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("CNC G-code", &["nc", "tap", "cnc"])
            .save_file()
        else {
            return;
        };
        match fs::write(&path, self.cached_gcode.as_bytes()) {
            Ok(()) => studio.notify(format!("Đã lưu G-code: {}", path.display()), false),
            Err(e) => studio.notify(format!("Lỗi lưu G-code: {e}"), true),
        }
    }

    pub fn total_queue_pieces(&self) -> usize {
        self.queue.iter().map(|q| q.qty).sum()
    }

    #[allow(dead_code)]
    pub fn add_template_to_queue(
        &mut self,
        studio: &mut StudioState,
        tpl: &mn_door_model::DoorTemplate,
        material: &str,
        qty: usize,
    ) {
        self.add_template_to_queue_with_qr(studio, tpl, material, qty, None, String::new(), Vec::new());
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_template_to_queue_with_qr(
        &mut self,
        studio: &mut StudioState,
        tpl: &mn_door_model::DoorTemplate,
        material: &str,
        qty: usize,
        order_id: Option<i64>,
        order_code: String,
        unit_labels: Vec<UnitQrLabel>,
    ) {
        let mut resolved = tpl.clone();
        mn_door_model::apply_formulas_to_template(&mut resolved);
        let id = format!("door_{}", self.next_queue_seq);
        self.next_queue_seq += 1;
        let mut item =
            DoorQueueItem::from_template(id, &resolved, material.to_string(), qty.max(1));
        item.order_id = order_id;
        item.order_code = order_code;
        item.unit_labels = unit_labels;
        self.queue.push(item);
        self.plan_dirty = true;
        self.sync_layer_jobs(studio);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_order_door_in_queue(
        &mut self,
        queue_id: String,
        studio: &mut StudioState,
        tpl: &mn_door_model::DoorTemplate,
        material: &str,
        qty: usize,
        order_id: Option<i64>,
        order_code: String,
        unit_labels: Vec<UnitQrLabel>,
    ) {
        let mut resolved = tpl.clone();
        mn_door_model::apply_formulas_to_template(&mut resolved);
        let mut item =
            DoorQueueItem::from_template(queue_id.clone(), &resolved, material.to_string(), qty.max(1));
        item.order_id = order_id;
        item.order_code = order_code;
        item.unit_labels = unit_labels;
        if let Some(pos) = self.queue.iter().position(|q| q.id == queue_id) {
            self.queue[pos] = item;
        } else {
            self.queue.push(item);
        }
        self.plan_dirty = true;
        self.sync_layer_jobs(studio);
    }

    pub fn remove_queue_item_by_id(&mut self, queue_id: &str, studio: &mut StudioState) {
        let before = self.queue.len();
        self.queue.retain(|q| q.id != queue_id);
        if self.queue.len() != before {
            self.plan_dirty = true;
            self.sync_layer_jobs(studio);
        }
    }

    pub fn add_door_from_studio(&mut self, studio: &mut StudioState) {
        studio.apply_formulas();
        if studio.working.params.width <= 0.0
            || studio.working.params.height <= 0.0
            || studio.working.params.thickness <= 0.0
        {
            studio.notify("Kích thước cánh phải lớn hơn 0 mm.", true);
            return;
        }
        let id = format!("door_{}", self.next_queue_seq);
        self.next_queue_seq += 1;
        let item = DoorQueueItem::from_template(id, &studio.working, "Composite".into(), 1);
        let name = item.name.clone();
        let w = item.template.params.width;
        let h = item.template.params.height;
        let t = item.thickness;
        self.queue.push(item);
        self.plan_dirty = true;
        self.sync_layer_jobs(studio);
        studio.notify(
            format!(
                "Đã thêm '{name}' ({} × {} × {} mm) vào Nesting & Gcode (Tổng: {} cánh).",
                round1(w),
                round1(h),
                round1(t),
                self.total_queue_pieces()
            ),
            false,
        );
    }
}

fn draw_pane_header(ui: &mut egui::Ui, pane_w: f32, title: &str, badge: Option<&str>) {
    let inner_w = (pane_w - 20.0).max(120.0);
    let resp = egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.horizontal(|ui| {
                let (dot_r, _) =
                    ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(dot_r.center(), 4.0, COLOR_PRIMARY);
                ui.label(bold_text(title, 12.5).color(COLOR_INK));
                if let Some(badge_text) = badge {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(COLOR_PRIMARY_SOFT)
                            .corner_radius(10)
                            .inner_margin(Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.label(bold_text(badge_text, 11.0).color(COLOR_PRIMARY));
                            });
                    });
                }
            });
        })
        .response;
    ui.painter().hline(
        resp.rect.x_range(),
        resp.rect.bottom(),
        Stroke::new(1.0, COLOR_LINE),
    );
}

fn fmt_clean(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn parse_placement_queue_ref(raw_id: &str) -> Option<(&str, usize)> {
    let (qid, seq_str) = raw_id.rsplit_once("_p")?;
    let seq: usize = seq_str.parse().ok()?;
    (!qid.is_empty() && seq >= 1).then_some((qid, seq))
}

fn lookup_placement_queue<'a>(
    pl: &'a PlacementOutput,
    queue_map: &HashMap<&str, &'a DoorQueueItem>,
) -> Option<(&'a DoorQueueItem, usize)> {
    if let Some((qid, seq)) = parse_placement_queue_ref(&pl.id)
        && let Some(&qi) = queue_map.get(qid)
    {
        return Some((qi, seq));
    }
    if let Some((qid, seq)) = parse_placement_queue_ref(&pl.entity_id)
        && let Some(&qi) = queue_map.get(qid)
    {
        return Some((qi, seq));
    }
    None
}

fn sanitize_filename_token(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_us = false;
    for ch in raw.trim().chars() {
        let mapped = if ch.is_control()
            || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        {
            '_'
        } else {
            ch
        };
        if mapped == '_' {
            if !prev_us {
                out.push('_');
            }
            prev_us = true;
        } else {
            out.push(mapped);
            prev_us = false;
        }
    }
    out.trim_matches(|c| c == ' ' || c == '.' || c == '_')
        .to_string()
}

fn truncate_utf8_chars(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

fn resolve_catalog_color_from_text(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let norm = normalize_color_code(trimmed);
    if CATALOG_COLOR_SPECS.iter().any(|c| c.code == norm) {
        return norm;
    }
    for tok in trimmed
        .to_ascii_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
    {
        let cand = normalize_color_code(tok);
        if CATALOG_COLOR_SPECS.iter().any(|c| c.code == cand) {
            return cand;
        }
    }
    String::new()
}

fn resolve_queue_item_door_code(qi: &DoorQueueItem, piece_idx: Option<usize>) -> Option<String> {
    let lbl = piece_idx
        .and_then(|i| qi.unit_labels.get(i.saturating_sub(1)))
        .or_else(|| qi.unit_labels.first());
    let raw_dc = lbl.map(|l| l.door_code.trim()).unwrap_or("");
    let resolved_color = lbl
        .map(|l| resolve_catalog_color_from_text(&l.color_code))
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| resolve_catalog_color_from_text(&qi.material));

    // A. Already canonical `STYLE-FRAME-WxH(-COLOR)`
    for candidate in [raw_dc, qi.name.trim()] {
        if let Some(parsed) = parse_product_code(candidate) {
            let final_color = if !parsed.color_code.is_empty() {
                parsed.color_code
            } else {
                resolved_color.clone()
            };
            if let Some(code) = build_product_code(
                &parsed.style_code,
                Some(parsed.frame_num),
                parsed.opening_w,
                parsed.opening_h,
                &final_color,
            ) {
                return Some(sanitize_filename_token(&code));
            }
        }
    }

    // B. Convert legacy codes / Vietnamese titles / Free Studio to canonical `Mã cửa.xlsx` rule
    if qi.template.params.width > 0.0 && qi.template.params.height > 0.0 {
        let style = extract_style_code(raw_dc)
            .or_else(|| extract_style_code(&qi.name))
            .or_else(|| extract_style_code(&qi.template.name))
            .or_else(|| extract_style_code(qi.template.id.trim_start_matches("tpl_")))
            .or_else(|| {
                if (!raw_dc.is_empty() && infer_door_type(raw_dc) == "flat")
                    || infer_door_type(&qi.name) == "flat"
                {
                    Some("W1")
                } else {
                    None
                }
            });
        // Value = 0 Rule: frame_depth <= 0 -> None (never fabricate frame 100)
        let frame_num = frame_spec_from_wall(qi.template.params.frame_depth).map(|(n, _)| n);
        if let Some(st) = style {
            let (ow, oh) = qi.template.params.opening_dims();
            if let Some(built) = build_product_code(st, frame_num, ow, oh, &resolved_color) {
                return Some(sanitize_filename_token(&built));
            }
        }
    }

    // C. Fallback when frame_depth == 0 or non-catalog custom code
    for candidate in [raw_dc, qi.name.trim()] {
        let clean = sanitize_filename_token(candidate);
        if !clean.is_empty() {
            return Some(clean);
        }
    }
    None
}

fn split_filename_ext(fname: &str) -> (&str, &str) {
    match fname.rfind('.') {
        Some(dot) if dot > 0 => (&fname[..dot], &fname[dot..]),
        _ => (fname, ".nc"),
    }
}

fn sheet_side_short_tag(side: SheetSide) -> &'static str {
    if side.is_bottom() { "B" } else { "T" }
}

fn format_sheet_nc_filename(stem: &str, side: SheetSide, ext: &str) -> String {
    format!("{stem}_{}{ext}", sheet_side_short_tag(side))
}

fn resolve_sheet_nc_base_stem(
    sheet: &SheetOutput,
    queue_map: &HashMap<&str, &DoorQueueItem>,
    fallback_fname: &str,
    global_sheet_no: usize,
    total_sheets: usize,
) -> (String, String) {
    let (raw_fb_stem, ext) = split_filename_ext(fallback_fname);
    let fb_clean = raw_fb_stem
        .strip_suffix("_BOTTOM")
        .or_else(|| raw_fb_stem.strip_suffix("_bottom"))
        .or_else(|| raw_fb_stem.strip_suffix("_TOP"))
        .or_else(|| raw_fb_stem.strip_suffix("_top"))
        .unwrap_or(raw_fb_stem);
    let mut entries: Vec<String> = Vec::new();
    for pl in &sheet.placements {
        if let Some((qi, piece_idx)) = lookup_placement_queue(pl, queue_map)
            && let Some(code) = resolve_queue_item_door_code(qi, Some(piece_idx))
        {
            entries.push(code);
        }
    }

    let body_raw = if entries.is_empty() {
        fb_clean.to_string()
    } else if sheet.placements.len() == 1 && entries.len() == 1 {
        entries[0].clone()
    } else {
        let mut distinct: Vec<String> = Vec::new();
        for code in &entries {
            if !distinct.iter().any(|d| d.eq_ignore_ascii_case(code)) {
                distinct.push(code.clone());
            }
        }
        if distinct.len() == 1 {
            format!("{}_x{}", distinct[0], entries.len())
        } else if distinct.len() == 2 {
            format!("{}_{}", distinct[0], distinct[1])
        } else {
            format!("{}_{}_+{}", distinct[0], distinct[1], distinct.len() - 2)
        }
    };

    let clean_body = sanitize_filename_token(&truncate_utf8_chars(&body_raw, 90));
    let pad_w = total_sheets.max(global_sheet_no).to_string().len().max(2);
    let stt = format!("{global_sheet_no:0pad_w$}");
    let final_stem = if clean_body.is_empty() {
        format!("{stt}_Sheet")
    } else {
        format!("{stt}_{clean_body}")
    };
    (final_stem, ext.to_string())
}

fn alloc_unique_sheet_stem(base: String, used: &mut HashSet<String>) -> String {
    if used.insert(base.to_ascii_lowercase()) {
        return base;
    }
    for idx in 2..10_000 {
        let cand = format!("{base}_{idx}");
        if used.insert(cand.to_ascii_lowercase()) {
            return cand;
        }
    }
    base
}

fn collect_qr_labels_for_export(
    queue: &[DoorQueueItem],
    res: Option<&ResultOutput>,
) -> (String, Vec<UnitQrLabel>) {
    let mut sheet_by_unit: HashMap<String, usize> = HashMap::new();
    if let Some(r) = res {
        let mut global_sheet_no = 0usize;
        for lay in &r.layouts {
            for sh in &lay.sheets {
                global_sheet_no += 1;
                for pl in &sh.placements {
                    if let Some((qid, seq)) = parse_placement_queue_ref(&pl.id) {
                        sheet_by_unit.insert(format!("{qid}_p{seq}"), global_sheet_no);
                    } else if let Some((qid, seq)) = parse_placement_queue_ref(&pl.entity_id) {
                        sheet_by_unit.insert(format!("{qid}_p{seq}"), global_sheet_no);
                    }
                }
            }
        }
    }

    let mut ord_code = String::new();
    for qi in queue {
        if !qi.order_code.trim().is_empty() {
            ord_code = qi.order_code.trim().to_string();
            break;
        }
    }

    let mut all_labels: Vec<UnitQrLabel> = Vec::new();
    for qi in queue {
        if !qi.unit_labels.is_empty() {
            for (idx, mut lbl) in qi.unit_labels.iter().cloned().enumerate() {
                if let Some(&sh_no) = sheet_by_unit.get(&format!("{}_p{}", qi.id, idx + 1)) {
                    lbl.sheet_no = sh_no;
                }
                all_labels.push(lbl);
            }
        } else {
            let qty = qi.qty.max(1);
            let color_code = resolve_catalog_color_from_text(&qi.material);
            let dims_text = format!(
                "{}×{}mm",
                round1(qi.template.params.width),
                round1(qi.template.params.height)
            );
            for seq in 1..=qty {
                let door_code = resolve_queue_item_door_code(qi, Some(seq))
                    .unwrap_or_else(|| qi.name.clone());
                let unit_code = format!("{door_code}-{seq:02}/{qty:02}");
                let sheet_no = sheet_by_unit
                    .get(&format!("{}_p{seq}", qi.id))
                    .copied()
                    .unwrap_or(0);
                all_labels.push(UnitQrLabel {
                    unit_code: unit_code.clone(),
                    qr_url: unit_code,
                    order_code: if ord_code.is_empty() {
                        "FREE_STUDIO".into()
                    } else {
                        ord_code.clone()
                    },
                    customer_name: String::new(),
                    door_code,
                    dims_text: dims_text.clone(),
                    color_code: color_code.clone(),
                    open_dir: String::new(),
                    lock_type: String::new(),
                    sheet_no,
                });
            }
        }
    }
    (ord_code, all_labels)
}

pub(crate) struct GcodeExportZipBundle {
    pub zip_bytes: Vec<u8>,
    pub default_zip_name: String,
    pub nc_files: Vec<String>,
    pub label_file: Option<String>,
    pub sheet_count: usize,
    pub label_count: usize,
}

pub(crate) fn build_gcode_export_zip(
    queue: &[DoorQueueItem],
    res: &ResultOutput,
    profile: &CncProfile,
    layer_jobs: &[LayerJobOverride],
) -> GcodeExportZipBundle {
    let queue_map: HashMap<&str, &DoorQueueItem> =
        queue.iter().map(|qi| (qi.id.as_str(), qi)).collect();
    let mut owned_entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut used_stems: HashSet<String> = HashSet::new();
    let mut nc_files: Vec<String> = Vec::new();
    let mut sheet_count = 0usize;

    let mut push_unique = |path: String, data: Vec<u8>| {
        let norm = path.replace('\\', "/");
        if seen_paths.insert(norm.to_ascii_lowercase()) {
            owned_entries.push((norm, data));
        }
    };

    let total_sheets: usize = res.layouts.iter().map(|l| l.sheets.len()).sum();
    for layout in &res.layouts {
        for sheet in &layout.sheets {
            sheet_count += 1;
            let plan_top = build_sheet_toolpath_for_side(
                layout,
                sheet,
                profile,
                layer_jobs,
                SheetSide::Top,
            );
            let gcode_top = emit_sheet_gcode(&plan_top, profile, "CHIN_HUEI_Door_Studio");
            let fallback_top = emit_sheet_filename(&plan_top, profile);
            let (base_stem, ext) = resolve_sheet_nc_base_stem(
                sheet,
                &queue_map,
                &fallback_top,
                sheet_count,
                total_sheets,
            );
            let stem = alloc_unique_sheet_stem(base_stem, &mut used_stems);
            let fname_top = format_sheet_nc_filename(&stem, SheetSide::Top, &ext);
            push_unique(format!("Gcode/{fname_top}"), gcode_top.into_bytes());
            nc_files.push(fname_top);

            if sheet_has_bottom_side(sheet) {
                let plan_bot = build_sheet_toolpath_for_side(
                    layout,
                    sheet,
                    profile,
                    layer_jobs,
                    SheetSide::Bottom,
                );
                if !plan_bot.operations.is_empty() {
                    let gcode_bot = emit_sheet_gcode(&plan_bot, profile, "CHIN_HUEI_Door_Studio");
                    let fname_bot = format_sheet_nc_filename(&stem, SheetSide::Bottom, &ext);
                    push_unique(format!("Gcode/{fname_bot}"), gcode_bot.into_bytes());
                    nc_files.push(fname_bot);
                }
            }
        }
    }

    let (ord_code, all_labels) = collect_qr_labels_for_export(queue, Some(res));
    let preferred_size = profile
        .label_settings
        .as_ref()
        .map(|ls| {
            let t = ls.active_template();
            QrLabelSize::from_template_dims(t.width, t.height)
        })
        .unwrap_or(QrLabelSize::Size80x80);

    let first_door_code = queue
        .first()
        .and_then(|qi| resolve_queue_item_door_code(qi, Some(1)))
        .unwrap_or_else(|| "ChinHuei".into());
    let zip_tag = {
        let raw = if !ord_code.trim().is_empty() {
            ord_code.trim()
        } else {
            first_door_code.as_str()
        };
        let clean = sanitize_filename_token(raw);
        if clean.is_empty() {
            "ChinHuei".into()
        } else {
            clean
        }
    };

    let label_count = all_labels.len();
    let label_file = if !all_labels.is_empty() {
        let html = build_thermal_qr_labels_html_with_size(&ord_code, &all_labels, preferred_size);
        let fname = format!("Tem_QR_{zip_tag}_{}.html", preferred_size.tag());
        push_unique(format!("In_Tem/{fname}"), html.into_bytes());
        Some(fname)
    } else {
        None
    };

    let entry_refs: Vec<(&str, &[u8])> = owned_entries
        .iter()
        .map(|(p, d)| (p.as_str(), d.as_slice()))
        .collect();
    let zip_bytes = zip_store(&entry_refs);

    GcodeExportZipBundle {
        zip_bytes,
        default_zip_name: format!("{zip_tag}.zip"),
        nc_files,
        label_file,
        sheet_count,
        label_count,
    }
}

fn draw_left_queue_panel(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    ng: &mut NestingGcodeState,
) {
    let pane_w = ui.available_width();
    let total_pieces: usize = ng.queue.iter().map(|q| q.qty).sum();
    let badge = format!("{total_pieces} cánh");
    draw_pane_header(ui, pane_w, "Danh Sách Phôi", Some(&badge));

    let inner_w = (pane_w - 20.0).max(160.0);
    let sp_y = ui.spacing().item_spacing.y;
    let has_qr = ng.queue.iter().any(|q| !q.unit_labels.is_empty());
    let footer_h = if ng.running {
        (154.0 + sp_y * 4.0).max(170.0)
    } else {
        (122.0 + sp_y * 3.0).max(138.0)
    } + if has_qr { 34.0 } else { 0.0 };
    let scroll_h = (ui.available_height() - footer_h).max(120.0);

    ui.allocate_ui_with_layout(
        Vec2::new(pane_w, scroll_h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt("ng_queue_scroll")
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            if ng.queue.is_empty() {
                                ui.add_space(18.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        egui::RichText::new("Chưa có phôi trong hàng đợi.")
                                            .size(12.0)
                                            .color(COLOR_MUTED),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new("Danh sách phôi sẽ hiển thị tại đây.")
                                            .size(11.0)
                                            .color(COLOR_MUTED),
                                    );
                                });
                                return;
                            }

                            let card_inner_w = (ui.available_width() - 22.0).max(100.0);
                            let mut remove_idx: Option<usize> = None;
                            for (idx, item) in ng.queue.iter_mut().enumerate() {
                                egui::Frame::new()
                                    .fill(COLOR_PANEL)
                                    .stroke(Stroke::new(1.0, COLOR_LINE))
                                    .corner_radius(6)
                                    .inner_margin(Margin::symmetric(9, 7))
                                    .show(ui, |ui| {
                                        ui.set_min_width(card_inner_w);
                                        ui.set_max_width(card_inner_w);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                bold_text(&item.name, 12.0).color(COLOR_INK),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if draw_del_x_button(ui).clicked() {
                                                        remove_idx = Some(idx);
                                                    }
                                                },
                                            );
                                        });
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} × {} × {} mm | {}",
                                                round1(item.template.params.width),
                                                round1(item.template.params.height),
                                                round1(item.thickness),
                                                item.material
                                            ))
                                            .size(11.0)
                                            .color(COLOR_MUTED),
                                        );
                                        ui.add_space(3.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("SL:")
                                                    .size(11.0)
                                                    .color(COLOR_MUTED),
                                            );
                                            if ui.small_button("-").clicked() && item.qty > 1 {
                                                item.qty -= 1;
                                            }
                                            ui.label(
                                                bold_text(item.qty.to_string(), 11.5)
                                                    .color(COLOR_INK),
                                            );
                                            if ui.small_button("+").clicked() {
                                                item.qty += 1;
                                            }
                                            ui.add_space(8.0);
                                            ui.checkbox(&mut item.grain_locked, "Khóa vân");
                                        });
                                        ui.add_space(3.0);
                                        egui::Frame::new()
                                            .fill(COLOR_PRIMARY_SOFT)
                                            .corner_radius(4)
                                            .inner_margin(Margin::symmetric(6, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    bold_text("2 mặt • Khóa → 0,0", 10.0)
                                                        .color(COLOR_PRIMARY),
                                                );
                                            });
                                    });
                                ui.add_space(5.0);
                            }
                            if let Some(ri) = remove_idx {
                                ng.queue.remove(ri);
                            }
                        });
                });
        },
    );

    // Bottom sticky action bar (Nesting -> Preview Đường Dao -> Xuất G-code)
    ui.painter().hline(
        ui.available_rect_before_wrap().x_range(),
        ui.cursor().top(),
        Stroke::new(1.0, COLOR_LINE),
    );
    egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .inner_margin(Margin::symmetric(10, 9))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);

            if ng.running {
                if ui
                    .add_sized([inner_w, 32.0], mn_danger_button("Dừng Nesting", 12.5))
                    .clicked()
                {
                    ng.stop_nesting();
                }
                ui.add_space(4.0);
                let frac = (ng.progress.overall_percent as f32 / 100.0).clamp(0.0, 1.0);
                ui.add(egui::ProgressBar::new(frac).desired_height(6.0));
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&ng.progress.message)
                            .size(10.5)
                            .color(COLOR_MUTED),
                    )
                    .truncate(),
                );
            } else if ui
                .add_sized([inner_w, 32.0], mn_primary_button("Chạy Nesting", 12.5))
                .clicked()
            {
                ng.start_nesting(studio);
            }

            ui.add_space(6.0);
            let in_preview = ng.sub_tab == NestingSubTab::Preview;
            let preview_btn = if in_preview {
                egui::Button::new(bold_text("Preview Đường Dao", 12.0).color(COLOR_PRIMARY_DARK))
                    .fill(COLOR_MINI_ACTIVE_BG)
                    .stroke(Stroke::new(1.4, COLOR_PRIMARY))
                    .corner_radius(CornerRadius::same(6))
            } else {
                mn_secondary_button("Preview Đường Dao", 12.0)
            };
            if ui.add_sized([inner_w, 30.0], preview_btn).clicked() {
                ng.sub_tab = if in_preview {
                    NestingSubTab::Diagram
                } else {
                    NestingSubTab::Preview
                };
                ng.fit_requested = true;
            }

            ui.add_space(6.0);
            if ui
                .add_sized(
                    [inner_w, 30.0],
                    mn_primary_button("Xuất G-code (.zip)", 12.0),
                )
                .clicked()
            {
                ng.export_all_gcode(studio);
            }

            if has_qr {
                ui.add_space(6.0);
                let preferred_size = ng
                    .active_profile()
                    .label_settings
                    .as_ref()
                    .map(|ls| {
                        let t = ls.active_template();
                        QrLabelSize::from_template_dims(t.width, t.height)
                    })
                    .unwrap_or(QrLabelSize::Size80x80);
                let mut print_size: Option<QrLabelSize> = None;
                let half_w = ((inner_w - 6.0) * 0.5).max(80.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (sz, txt) in [
                        (QrLabelSize::Size80x80, "🖨 Tem QR 80×80"),
                        (QrLabelSize::Size100x100, "🖨 Tem QR 100×100"),
                    ] {
                        let btn = if sz == preferred_size {
                            egui::Button::new(bold_text(txt, 11.0).color(COLOR_PRIMARY_DARK))
                                .fill(COLOR_MINI_ACTIVE_BG)
                                .stroke(Stroke::new(1.2, COLOR_PRIMARY))
                                .corner_radius(CornerRadius::same(6))
                        } else {
                            mn_secondary_button(txt, 11.0)
                        };
                        if ui.add_sized([half_w, 28.0], btn).clicked() {
                            print_size = Some(sz);
                        }
                    }
                });
                if let Some(chosen_size) = print_size {
                    let (ord_code, all_labels) =
                        collect_qr_labels_for_export(&ng.queue, ng.result.as_ref());
                    match open_qr_labels_in_browser_with_size(&ord_code, &all_labels, chosen_size) {
                        Ok(p) => studio.notify(
                            format!(
                                "Đã mở trang in {} tem QR ({}) tại {}",
                                all_labels.len(),
                                chosen_size.display_text(),
                                p.display()
                            ),
                            false,
                        ),
                        Err(err) => studio.notify(err, true),
                    }
                }
            }

            if let Some(order_lbl) = ng.active_order_summary.clone() {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(order_lbl)
                        .size(10.5)
                        .color(COLOR_MUTED),
                );
                if ui
                    .add_sized(
                        [inner_w, 26.0],
                        mn_secondary_button("Cập nhật hoàn thành B3 (CNC)", 11.0),
                    )
                    .clicked()
                {
                    ng.sync_cnc_to_order_requested = true;
                }
            }
        });
}

fn world_to_screen(rect: Rect, pan_x: f32, pan_y: f32, zoom: f32, wx: f64, wy: f64) -> Pos2 {
    let cx = rect.center().x;
    let cy = rect.center().y;
    Pos2::new(
        cx + pan_x + (wx as f32) * zoom,
        cy + pan_y - (wy as f32) * zoom,
    )
}

fn screen_to_world(rect: Rect, pan_x: f32, pan_y: f32, zoom: f32, sp: Pos2) -> [f64; 2] {
    let cx = rect.center().x;
    let cy = rect.center().y;
    [
        ((sp.x - cx - pan_x) / zoom) as f64,
        ((cy + pan_y - sp.y) / zoom) as f64,
    ]
}

fn fit_sheet_view(ng: &mut NestingGcodeState, rect: Rect, bw: f64, bh: f64) {
    let w = bw.max(100.0) as f32;
    let h = bh.max(100.0) as f32;
    let avail_w = (rect.width() - 60.0).max(80.0);
    let avail_h = (rect.height() - 60.0).max(80.0);
    let z = (avail_w / w).min(avail_h / h).clamp(0.05, 4.0);
    ng.view_zoom = z;
    ng.view_pan_x = -(w * 0.5) * z;
    ng.view_pan_y = (h * 0.5) * z;
    ng.fit_requested = false;
}

fn handle_canvas_pan_zoom(
    ui: &egui::Ui,
    resp: &egui::Response,
    rect: Rect,
    ng: &mut NestingGcodeState,
) {
    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1
            && let Some(pointer) = resp.hover_pos()
        {
            let before = screen_to_world(rect, ng.view_pan_x, ng.view_pan_y, ng.view_zoom, pointer);
            let factor = (scroll * 0.0014_f32).exp().clamp(0.92, 1.09);
            ng.view_zoom = (ng.view_zoom * factor).clamp(0.012, 8.0);
            let after_sp =
                world_to_screen(rect, ng.view_pan_x, ng.view_pan_y, ng.view_zoom, before[0], before[1]);
            ng.view_pan_x += pointer.x - after_sp.x;
            ng.view_pan_y += pointer.y - after_sp.y;
        }
    }
    if resp.dragged_by(egui::PointerButton::Middle)
        || resp.dragged_by(egui::PointerButton::Secondary)
        || resp.dragged_by(egui::PointerButton::Primary)
    {
        let delta = resp.drag_delta();
        ng.view_pan_x += delta.x;
        ng.view_pan_y += delta.y;
    }
}

fn draw_dashed_line(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let diff = b - a;
    let len = diff.length();
    if len < 0.5 {
        return;
    }
    let dir = diff / len;
    let mut dist = 0.0_f32;
    while dist < len {
        let end = (dist + dash).min(len);
        painter.line_segment([a + dir * dist, a + dir * end], stroke);
        dist += dash + gap;
    }
}

fn draw_sheet_backdrop(
    painter: &egui::Painter,
    rect: Rect,
    ng: &NestingGcodeState,
    sheet_box: (f64, f64, f64, f64),
    edge_margin: f64,
    side: SheetSide,
    is_selected: bool,
) -> Rect {
    let (wx, wy, bw, bh) = sheet_box;
    let p0 = world_to_screen(rect, ng.view_pan_x, ng.view_pan_y, ng.view_zoom, wx, wy + bh);
    let p1 = world_to_screen(rect, ng.view_pan_x, ng.view_pan_y, ng.view_zoom, wx + bw, wy);
    let sheet_rect = Rect::from_min_max(p0, p1);

    if is_selected {
        let frame_rect = sheet_rect.expand(8.0);
        painter.rect_filled(
            frame_rect,
            8.0,
            Color32::from_rgba_unmultiplied(219, 234, 254, 72),
        );
        painter.rect_stroke(
            frame_rect,
            8.0,
            Stroke::new(1.6, Color32::from_rgb(37, 99, 235)),
            egui::StrokeKind::Inside,
        );
    }

    painter.rect_filled(
        sheet_rect.translate(egui::vec2(2.5, 3.0)),
        0.0,
        Color32::from_rgba_unmultiplied(15, 23, 42, 22),
    );
    painter.rect_filled(sheet_rect, 0.0, Color32::WHITE);
    painter.rect_stroke(
        sheet_rect,
        0.0,
        Stroke::new(1.5, Color32::from_rgb(51, 65, 85)),
        egui::StrokeKind::Outside,
    );

    let em = edge_margin.max(0.0);
    if em > 0.01 && bw > em * 2.0 && bh > em * 2.0 {
        let m0 = world_to_screen(
            rect,
            ng.view_pan_x,
            ng.view_pan_y,
            ng.view_zoom,
            wx + em,
            wy + bh - em,
        );
        let m1 = world_to_screen(
            rect,
            ng.view_pan_x,
            ng.view_pan_y,
            ng.view_zoom,
            wx + bw - em,
            wy + em,
        );
        let m_stroke = Stroke::new(1.0, Color32::from_rgb(203, 213, 225));
        let tl = Pos2::new(m0.x, m0.y);
        let tr = Pos2::new(m1.x, m0.y);
        let br = Pos2::new(m1.x, m1.y);
        let bl = Pos2::new(m0.x, m1.y);
        draw_dashed_line(painter, tl, tr, m_stroke, 6.0, 4.0);
        draw_dashed_line(painter, tr, br, m_stroke, 6.0, 4.0);
        draw_dashed_line(painter, br, bl, m_stroke, 6.0, 4.0);
        draw_dashed_line(painter, bl, tl, m_stroke, 6.0, 4.0);
    }

    let kind_lbl = if ng.nesting_cfg.nest_by_wing_size && em <= 0.01 {
        "Khổ cánh"
    } else {
        "Khổ ván"
    };
    painter.text(
        Pos2::new(sheet_rect.center().x, sheet_rect.top() - 12.0),
        Align2::CENTER_BOTTOM,
        format!(
            "{kind_lbl}: {} × {} mm • Mặt {}",
            fmt_clean(bw),
            fmt_clean(bh),
            side.as_str()
        ),
        bold_font(11.5),
        if is_selected {
            COLOR_PRIMARY_DARK
        } else {
            COLOR_MUTED
        },
    );
    sheet_rect
}

fn draw_sheet_origin_marker(
    painter: &egui::Painter,
    rect: Rect,
    ng: &NestingGcodeState,
    wx: f64,
    wy: f64,
    sheet_rect: Rect,
) {
    let origin_sp = world_to_screen(rect, ng.view_pan_x, ng.view_pan_y, ng.view_zoom, wx, wy);
    let red = Color32::from_rgb(220, 38, 38);
    painter.circle_filled(origin_sp, 2.5, red);
    if sheet_rect.width() >= 85.0 {
        painter.text(
            Pos2::new(sheet_rect.left() + 5.0, sheet_rect.bottom() - 4.0),
            Align2::LEFT_BOTTOM,
            "0,0 (X+ / Y+)",
            FontId::proportional((sheet_rect.width() * 0.042).clamp(8.0, 10.0)),
            red,
        );
    }
}

fn op_kind_color(kind: OpKind) -> Color32 {
    match kind {
        OpKind::Drill | OpKind::Pocket | OpKind::PocketOffset | OpKind::Lamello => COLOR_POCKET,
        OpKind::Inside => COLOR_INSIDE,
        OpKind::Center => COLOR_CENTER,
        OpKind::CommonLine => Color32::from_rgb(13, 148, 136),
        OpKind::OuterCut | OpKind::OuterCutCw => Color32::from_rgb(29, 78, 216),
        OpKind::MarkSquare => Color32::from_rgb(239, 68, 68),
    }
}

fn placement_screen_contour(
    rect: Rect,
    ng: &NestingGcodeState,
    sheet_frame: (f64, f64, f64, bool),
    p: &PlacementOutput,
) -> Vec<Pos2> {
    let (card_wx, card_wy, board_w, is_bottom) = sheet_frame;
    let map_x = |sx: f64| if is_bottom { board_w - sx } else { sx };
    let mut poly: Vec<Pos2> = if p.contour.len() >= 3 {
        p.contour
            .iter()
            .map(|c| {
                world_to_screen(
                    rect,
                    ng.view_pan_x,
                    ng.view_pan_y,
                    ng.view_zoom,
                    card_wx + map_x(p.x + c[0]),
                    card_wy + p.y + c[1],
                )
            })
            .collect()
    } else {
        let w = p.packed_width.max(p.width);
        let h = p.packed_height.max(p.height);
        vec![
            world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card_wx + map_x(p.x),
                card_wy + p.y,
            ),
            world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card_wx + map_x(p.x + w),
                card_wy + p.y,
            ),
            world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card_wx + map_x(p.x + w),
                card_wy + p.y + h,
            ),
            world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card_wx + map_x(p.x),
                card_wy + p.y + h,
            ),
        ]
    };
    if is_bottom {
        poly.reverse();
    }
    poly
}

fn draw_diagram_path(
    painter: &egui::Painter,
    rect: Rect,
    ng: &NestingGcodeState,
    sheet_frame: (f64, f64, f64, bool),
    p: &PlacementOutput,
    dp: &mn_nesting_engine::types::DrawPathData,
    col: Color32,
) {
    if dp.points.is_empty() {
        return;
    }
    let (card_wx, card_wy, board_w, is_bottom) = sheet_frame;
    let map_x = |sx: f64| if is_bottom { board_w - sx } else { sx };
    let stroke = Stroke::new(1.15, col);

    let mut pts: Vec<Pos2> = dp
        .points
        .iter()
        .map(|c| {
            world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card_wx + map_x(p.x + c[0]),
                card_wy + p.y + c[1],
            )
        })
        .collect();

    let is_single_point =
        pts.len() == 1 || (pts.len() == 2 && (pts[0] - pts[1]).length_sq() < 0.01);
    if is_single_point {
        let sp = pts[0];
        painter.circle_filled(sp, 2.2, col);
        painter.line_segment([sp - Vec2::new(4.0, 0.0), sp + Vec2::new(4.0, 0.0)], stroke);
        painter.line_segment([sp - Vec2::new(0.0, 4.0), sp + Vec2::new(0.0, 4.0)], stroke);
        return;
    }

    if dp.closed == Some(true) {
        if pts.len() >= 4
            && let (Some(&first), Some(&last)) = (pts.first(), pts.last())
            && (first - last).length_sq() <= 0.01
        {
            pts.pop();
        }
        if pts.len() >= 3 {
            painter.add(egui::Shape::closed_line(pts, stroke));
        } else {
            painter.add(egui::Shape::line(pts, stroke));
        }
    } else {
        painter.add(egui::Shape::line(pts, stroke));
    }
}

#[derive(Debug, Clone)]
struct DiagramSheetCard {
    layout_idx: usize,
    sheet_idx: usize,
    sheet_seq: usize,
    side: SheetSide,
    wx: f64,
    wy: f64,
    board_w: f64,
    board_h: f64,
}

fn placement_has_explicit_bottom_layer(p: &PlacementOutput) -> bool {
    p.draw_layers.as_ref().is_some_and(|layers| {
        layers.iter().any(|l| {
            matches!(
                l.side
                    .as_deref()
                    .unwrap_or("top")
                    .trim()
                    .to_ascii_lowercase()
                    .as_str(),
                "bottom" | "both"
            )
        })
    })
}

fn layer_visible_on_side(
    layer: &mn_nesting_engine::types::DrawLayerData,
    side: SheetSide,
    thickness: f64,
    override_map: &HashMap<&str, &LayerJobOverride>,
) -> bool {
    let layer_side = layer
        .side
        .as_deref()
        .unwrap_or("top")
        .trim()
        .to_ascii_lowercase();
    if side.is_bottom() {
        if layer_side != "bottom" && layer_side != "both" {
            return false;
        }
    } else if layer_side == "bottom" {
        return false;
    }

    let lname = layer
        .layer_name
        .as_deref()
        .or(layer.name.as_deref())
        .unwrap_or("MN_Center");
    if let Some(ov) = override_map.get(lname) {
        if ov.skip {
            return false;
        }
        let (dm, th) = if !ov.depth_expr.trim().is_empty() {
            resolve_depth_expression(&ov.depth_expr, thickness)
                .unwrap_or((ov.depth_mm, ov.through))
        } else {
            (ov.depth_mm, ov.through)
        };
        if !th && dm <= 0.0 {
            return false;
        }
        if side.is_bottom()
            && (th
                || matches!(
                    ov.kind,
                    OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine
                ))
        {
            return false;
        }
        return true;
    }

    let spec = parse_layer_spec(lname, layer.r#type.as_deref());
    if spec.disabled_by_zero {
        return false;
    }
    let (resolved_dm, resolved_th) = if !spec.depth_expr.is_empty() {
        resolve_depth_expression(&spec.depth_expr, thickness)
            .unwrap_or((spec.depth_mm.unwrap_or(3.0), spec.through))
    } else {
        (spec.depth_mm.unwrap_or(3.0), spec.through)
    };
    if !resolved_th && resolved_dm <= 0.0 {
        return false;
    }
    if side.is_bottom()
        && (resolved_th
            || matches!(
                spec.kind,
                OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine
            ))
    {
        return false;
    }
    true
}

fn build_diagram_cards(res: &ResultOutput) -> (Vec<DiagramSheetCard>, [f64; 4]) {
    struct SheetEntry {
        layout_idx: usize,
        sheet_idx: usize,
        sheet_seq: usize,
        bw: f64,
        bh: f64,
        has_bottom: bool,
    }

    let mut entries = Vec::new();
    for (li, lay) in res.layouts.iter().enumerate() {
        let bw = lay.board_width.max(10.0);
        let bh = lay.board_height.max(10.0);
        for (si, sh) in lay.sheets.iter().enumerate() {
            entries.push(SheetEntry {
                layout_idx: li,
                sheet_idx: si,
                sheet_seq: sh.index.max(si + 1),
                bw,
                bh,
                has_bottom: sheet_has_bottom_side(sh),
            });
        }
    }

    if entries.is_empty() {
        return (Vec::new(), [0.0, 0.0, 1220.0, 2440.0]);
    }

    let total_sheets = entries.len();
    let pairs_per_row = if total_sheets <= 1 {
        1
    } else {
        ((total_sheets as f64).sqrt().ceil() as usize).clamp(2, 3)
    };

    let rows: Vec<&[SheetEntry]> = entries.chunks(pairs_per_row).collect();
    let mut cards = Vec::with_capacity(entries.len() * 2);
    let mut y_cursor = 0.0_f64;

    for (r_idx, row_entries) in rows.iter().enumerate() {
        let mut x_cursor = 0.0_f64;
        for e in *row_entries {
            let pair_gap_x = (e.bw * 0.25).max(240.0);
            let group_gap_x = (e.bw * 0.50).max(480.0);

            cards.push(DiagramSheetCard {
                layout_idx: e.layout_idx,
                sheet_idx: e.sheet_idx,
                sheet_seq: e.sheet_seq,
                side: SheetSide::Top,
                wx: x_cursor,
                wy: y_cursor,
                board_w: e.bw,
                board_h: e.bh,
            });
            x_cursor += e.bw;

            if e.has_bottom {
                x_cursor += pair_gap_x;
                cards.push(DiagramSheetCard {
                    layout_idx: e.layout_idx,
                    sheet_idx: e.sheet_idx,
                    sheet_seq: e.sheet_seq,
                    side: SheetSide::Bottom,
                    wx: x_cursor,
                    wy: y_cursor,
                    board_w: e.bw,
                    board_h: e.bh,
                });
                x_cursor += e.bw;
            }
            x_cursor += group_gap_x;
        }

        if let Some(next_row) = rows.get(r_idx + 1) {
            let cur_max_h = row_entries.iter().map(|e| e.bh).fold(0.0_f64, f64::max);
            let next_max_h = next_row.iter().map(|e| e.bh).fold(0.0_f64, f64::max);
            let row_gap_y = (cur_max_h.max(next_max_h) * 0.22).max(460.0);
            y_cursor -= next_max_h + row_gap_y;
        }
    }

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for c in &cards {
        min_x = min_x.min(c.wx);
        min_y = min_y.min(c.wy);
        max_x = max_x.max(c.wx + c.board_w);
        max_y = max_y.max(c.wy + c.board_h);
    }
    let bounds = [min_x - 140.0, min_y - 260.0, max_x + 140.0, max_y + 140.0];
    (cards, bounds)
}

fn fit_all_sheets_view(ng: &mut NestingGcodeState, rect: Rect, bounds: [f64; 4]) {
    let [min_x, min_y, max_x, max_y] = bounds;
    let w = (max_x - min_x).max(100.0) as f32;
    let h = (max_y - min_y).max(100.0) as f32;
    let avail_w = (rect.width() - 48.0).max(80.0);
    let avail_h = (rect.height() - 48.0).max(80.0);
    let z = (avail_w / w).min(avail_h / h).clamp(0.012, 4.0);
    let mid_x = ((min_x + max_x) * 0.5) as f32;
    let mid_y = ((min_y + max_y) * 0.5) as f32;
    ng.view_zoom = z;
    ng.view_pan_x = -mid_x * z;
    ng.view_pan_y = mid_y * z;
    ng.fit_requested = false;
}

fn draw_canvas_grid(painter: &egui::Painter, rect: Rect, ng: &NestingGcodeState) {
    let step = [50.0_f64, 100.0, 200.0, 500.0, 1000.0]
        .into_iter()
        .find(|&s| (s as f32) * ng.view_zoom >= 18.0)
        .unwrap_or(1000.0);
    let w_tl = screen_to_world(rect, ng.view_pan_x, ng.view_pan_y, ng.view_zoom, rect.min);
    let w_br = screen_to_world(rect, ng.view_pan_x, ng.view_pan_y, ng.view_zoom, rect.max);
    let min_x = w_tl[0].min(w_br[0]);
    let max_x = w_tl[0].max(w_br[0]);
    let min_y = w_tl[1].min(w_br[1]);
    let max_y = w_tl[1].max(w_br[1]);

    let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(226, 232, 240, 120));
    let mut kx = (min_x / step).floor() as i64;
    let kx_end = ((max_x / step).ceil() as i64).min(kx + 200);
    while kx <= kx_end {
        let wx = (kx as f64) * step;
        let sp = world_to_screen(rect, ng.view_pan_x, ng.view_pan_y, ng.view_zoom, wx, 0.0);
        painter.vline(sp.x, rect.y_range(), stroke);
        kx += 1;
    }
    let mut ky = (min_y / step).floor() as i64;
    let ky_end = ((max_y / step).ceil() as i64).min(ky + 200);
    while ky <= ky_end {
        let wy = (ky as f64) * step;
        let sp = world_to_screen(rect, ng.view_pan_x, ng.view_pan_y, ng.view_zoom, 0.0, wy);
        painter.hline(rect.x_range(), sp.y, stroke);
        ky += 1;
    }
}

fn draw_lock_edge_marker(
    painter: &egui::Painter,
    rect: Rect,
    ng: &NestingGcodeState,
    sheet_frame: (f64, f64, f64, bool),
    p: &PlacementOutput,
) {
    let (card_wx, card_wy, board_w, is_bottom) = sheet_frame;
    let map_x = |sx: f64| if is_bottom { board_w - sx } else { sx };
    let rot = ((p.rotation_degrees % 360.0) + 360.0) % 360.0;
    let rot90 = (rot - 90.0).abs() < 1.0 || (rot - 270.0).abs() < 1.0;
    let (a_sheet, b_sheet) = if rot90 {
        ([p.x, p.y], [p.x + p.packed_width, p.y])
    } else {
        ([p.x, p.y], [p.x, p.y + p.packed_height])
    };
    let sa = world_to_screen(
        rect,
        ng.view_pan_x,
        ng.view_pan_y,
        ng.view_zoom,
        card_wx + map_x(a_sheet[0]),
        card_wy + a_sheet[1],
    );
    let sb = world_to_screen(
        rect,
        ng.view_pan_x,
        ng.view_pan_y,
        ng.view_zoom,
        card_wx + map_x(b_sheet[0]),
        card_wy + b_sheet[1],
    );
    let span = (sb - sa).length();
    if span < 8.0 {
        return;
    }
    let accent = Color32::from_rgb(30, 58, 138);
    painter.line_segment([sa, sb], Stroke::new(2.8, accent));
    if span >= 45.0 {
        let mid = Pos2::new((sa.x + sb.x) * 0.5, (sa.y + sb.y) * 0.5);
        let offset = if rot90 {
            egui::vec2(0.0, -10.0)
        } else if is_bottom {
            egui::vec2(-18.0, 0.0)
        } else {
            egui::vec2(18.0, 0.0)
        };
        painter.text(
            mid + offset,
            Align2::CENTER_CENTER,
            "KHÓA",
            bold_font(8.5),
            Color32::from_rgb(185, 28, 28),
        );
    }
}

fn draw_diagram_all_sheets_canvas(
    ui: &mut egui::Ui,
    ng: &mut NestingGcodeState,
    res: &ResultOutput,
) {
    let (cards, bounds) = build_diagram_cards(res);
    let avail = ui.available_size();
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(avail.x.max(200.0), avail.y.max(200.0)),
        Sense::click_and_drag(),
    );
    if ng.fit_requested {
        fit_all_sheets_view(ng, rect, bounds);
    }
    handle_canvas_pan_zoom(ui, &resp, rect, ng);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(252, 253, 255));
    draw_canvas_grid(&painter, rect, ng);

    let override_map: HashMap<&str, &LayerJobOverride> = ng
        .layer_jobs
        .iter()
        .map(|o| (o.layer_name.as_str(), o))
        .collect();

    let mut card_hit_boxes: Vec<(Rect, usize, usize, SheetSide)> = Vec::with_capacity(cards.len());

    for card in &cards {
        let Some(layout) = res.layouts.get(card.layout_idx) else {
            continue;
        };
        let Some(sheet) = layout.sheets.get(card.sheet_idx) else {
            continue;
        };
        let is_bottom = card.side.is_bottom();
        let tl = world_to_screen(
            rect,
            ng.view_pan_x,
            ng.view_pan_y,
            ng.view_zoom,
            card.wx,
            card.wy + card.board_h,
        );
        let br = world_to_screen(
            rect,
            ng.view_pan_x,
            ng.view_pan_y,
            ng.view_zoom,
            card.wx + card.board_w,
            card.wy,
        );
        let sheet_rect = Rect::from_min_max(tl, br);

        let pad_x = (sheet_rect.width() * 0.08).clamp(8.0, 28.0);
        let pad_top = (sheet_rect.height() * 0.035).clamp(8.0, 22.0);
        let pill_offset_y = (sheet_rect.height() * 0.028).clamp(8.0, 16.0);
        let pill_h = 24.0_f32;
        let pad_bottom = pill_offset_y + pill_h + 12.0;
        let card_rect = Rect::from_min_max(
            Pos2::new(sheet_rect.left() - pad_x, sheet_rect.top() - pad_top),
            Pos2::new(sheet_rect.right() + pad_x, sheet_rect.bottom() + pad_bottom),
        );
        card_hit_boxes.push((card_rect, card.layout_idx, card.sheet_idx, card.side));

        if !rect.intersects(card_rect) {
            continue;
        }

        let is_selected = card.layout_idx == ng.selected_layout_idx
            && card.sheet_idx == ng.selected_sheet_idx
            && card.side == ng.selected_side;
        if is_selected {
            painter.rect_filled(
                card_rect,
                10.0,
                Color32::from_rgba_unmultiplied(219, 234, 254, 110),
            );
            painter.rect_stroke(
                card_rect,
                10.0,
                Stroke::new(1.8, Color32::from_rgb(37, 99, 235)),
                egui::StrokeKind::Inside,
            );
        }

        // Subtle sheet drop shadow + crisp white board
        painter.rect_filled(
            sheet_rect.translate(egui::vec2(2.5, 3.0)),
            0.0,
            Color32::from_rgba_unmultiplied(15, 23, 42, 24),
        );
        painter.rect_filled(sheet_rect, 0.0, Color32::WHITE);
        painter.rect_stroke(
            sheet_rect,
            0.0,
            Stroke::new(1.2, Color32::from_rgb(71, 85, 105)),
            egui::StrokeKind::Outside,
        );

        let em = layout.edge_margin.max(0.0);
        if em > 0.01 && card.board_w > em * 2.0 && card.board_h > em * 2.0 {
            let m0 = world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card.wx + em,
                card.wy + card.board_h - em,
            );
            let m1 = world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card.wx + card.board_w - em,
                card.wy + em,
            );
            let m_stroke = Stroke::new(1.0, Color32::from_rgb(203, 213, 225));
            let mtl = Pos2::new(m0.x, m0.y);
            let mtr = Pos2::new(m1.x, m0.y);
            let mbr = Pos2::new(m1.x, m1.y);
            let mbl = Pos2::new(m0.x, m1.y);
            draw_dashed_line(&painter, mtl, mtr, m_stroke, 5.0, 4.0);
            draw_dashed_line(&painter, mtr, mbr, m_stroke, 5.0, 4.0);
            draw_dashed_line(&painter, mbr, mbl, m_stroke, 5.0, 4.0);
            draw_dashed_line(&painter, mbl, mtl, m_stroke, 5.0, 4.0);
        }

        let ordered = assign_sheet_stt_orders(
            sheet,
            card.board_w,
            card.board_h,
            layout.small_part_threshold,
        );
        let mut stt_map = HashMap::with_capacity(ordered.len());
        for o in &ordered {
            stt_map.insert(o.placement_idx, o);
        }

        let outer_ov = override_map.get(OUTER_CUT_LAYER_KEY).copied();
        let outer_disabled = ng.active_profile().skip_outer_cut
            || outer_ov.is_some_and(|o| {
                let (dm, th) = if !o.depth_expr.trim().is_empty() {
                    resolve_depth_expression(&o.depth_expr, layout.thickness)
                        .unwrap_or((o.depth_mm, o.through))
                } else {
                    (o.depth_mm, o.through)
                };
                o.skip || (!th && dm <= 0.0)
            });
        let mark_sq_ov = override_map.get(MARK_SQUARE_LAYER_KEY).copied();
        let mark_sq_disabled = ng.active_profile().skip_outer_cut
            || mark_sq_ov.is_some_and(|o| {
                let (dm, th) = if !o.depth_expr.trim().is_empty() {
                    resolve_depth_expression(&o.depth_expr, layout.thickness)
                        .unwrap_or((o.depth_mm, o.through))
                } else {
                    (o.depth_mm, o.through)
                };
                o.skip || (!th && dm <= 0.0)
            });

        let map_x = |sx: f64| if is_bottom { card.board_w - sx } else { sx };
        let mut vis_count = 0usize;

        for (idx, p) in sheet.placements.iter().enumerate() {
            if is_bottom && p.two_sided != Some(true) && !placement_has_explicit_bottom_layer(p) {
                continue;
            }
            vis_count += 1;

            let ord = stt_map.get(&idx).copied();
            let is_small = ord.is_some_and(|o| o.is_single);
            let fill = if !is_bottom && is_small {
                Color32::from_rgba_unmultiplied(254, 243, 199, 235)
            } else {
                Color32::from_rgb(226, 232, 240)
            };
            let border_stroke = if is_bottom || outer_disabled {
                Stroke::new(0.6, Color32::from_rgb(180, 190, 204))
            } else if is_small {
                Stroke::new(1.3, COLOR_SELECTED)
            } else {
                Stroke::new(1.2, Color32::from_rgb(220, 38, 38))
            };

            let poly = placement_screen_contour(
                rect,
                ng,
                (card.wx, card.wy, card.board_w, is_bottom),
                p,
            );
            if poly.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(poly, fill, border_stroke));
            }

            if let Some(layers) = p.draw_layers.as_ref() {
                for layer in layers {
                    if !layer_visible_on_side(layer, card.side, layout.thickness, &override_map) {
                        continue;
                    }
                    let lname = layer
                        .layer_name
                        .as_deref()
                        .or(layer.name.as_deref())
                        .unwrap_or("MN_Center");
                    let kind = override_map.get(lname).map_or_else(
                        || parse_layer_spec(lname, layer.r#type.as_deref()).kind,
                        |ov| ov.kind,
                    );
                    let col = op_kind_color(kind);
                    if let Some(paths) = layer.paths.as_ref() {
                        for dp in paths {
                            draw_diagram_path(
                                &painter,
                                rect,
                                ng,
                                (card.wx, card.wy, card.board_w, is_bottom),
                                p,
                                dp,
                                col,
                            );
                        }
                    }
                }
            }

            draw_lock_edge_marker(
                &painter,
                rect,
                ng,
                (card.wx, card.wy, card.board_w, is_bottom),
                p,
            );

            let cx = map_x(p.x + p.packed_width * 0.5);
            let cy = p.y + p.packed_height * 0.5;
            let center_sp = world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card.wx + cx,
                card.wy + cy,
            );
            if let Some(o) = ord {
                let rad = (sheet_rect.width() * 0.055).clamp(7.0, 12.0);
                painter.circle_filled(center_sp, rad, Color32::WHITE);
                painter.circle_stroke(center_sp, rad, Stroke::new(1.4, COLOR_INK));
                painter.text(
                    center_sp,
                    Align2::CENTER_CENTER,
                    o.stt.to_string(),
                    bold_font((rad * 1.0).clamp(8.5, 11.5)),
                    COLOR_INK,
                );
            }
        }

        // Canonical BOTTOM squaring cut (`MN_Smarksquare` — X = board_w - 3, Y = 3)
        if is_bottom && !mark_sq_disabled && card.board_w > 6.0 && card.board_h > 6.0 {
            let pts = mark_square_cad_points(card.board_w, card.board_h);
            let sp0 = world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card.wx + pts[0][0],
                card.wy + pts[0][1],
            );
            let sp1 = world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card.wx + pts[1][0],
                card.wy + pts[1][1],
            );
            let sp2 = world_to_screen(
                rect,
                ng.view_pan_x,
                ng.view_pan_y,
                ng.view_zoom,
                card.wx + pts[2][0],
                card.wy + pts[2][1],
            );
            let msq_stroke = Stroke::new(2.0, op_kind_color(OpKind::MarkSquare));
            painter.line_segment([sp0, sp1], msq_stroke);
            painter.line_segment([sp1, sp2], msq_stroke);
        }

        // Red origin indicator at bottom-left of every sheet
        draw_sheet_origin_marker(&painter, rect, ng, card.wx, card.wy, sheet_rect);

        // Bottom pill caption matching screenshot: `Tấm 01 • TOP • Composite • 1 chi tiết`
        if sheet_rect.width() >= 70.0 {
            let pill_txt = if ng.nesting_cfg.nest_by_wing_size || res.layouts.len() > 1 {
                format!(
                    "Tấm {:02} • {} • {}×{} • {} • {} chi tiết",
                    card.sheet_seq,
                    card.side.as_str(),
                    fmt_clean(card.board_w),
                    fmt_clean(card.board_h),
                    layout.material,
                    vis_count
                )
            } else {
                format!(
                    "Tấm {:02} • {} • {} • {} chi tiết",
                    card.sheet_seq,
                    card.side.as_str(),
                    layout.material,
                    vis_count
                )
            };
            let font_sz = (sheet_rect.width() * 0.046).clamp(9.0, 11.5);
            let galley = painter.layout_no_wrap(pill_txt, bold_font(font_sz), COLOR_INK);
            let pill_w = (galley.size().x + 18.0).min(card_rect.width() - 4.0);
            let pill_center = Pos2::new(
                sheet_rect.center().x,
                sheet_rect.bottom() + pill_offset_y + pill_h * 0.5,
            );
            let pill_rect = Rect::from_center_size(pill_center, Vec2::new(pill_w, pill_h));
            painter.rect_filled(
                pill_rect.translate(egui::vec2(0.0, 1.5)),
                6.0,
                Color32::from_rgba_unmultiplied(15, 23, 42, 16),
            );
            painter.rect_filled(pill_rect, 6.0, Color32::WHITE);
            painter.rect_stroke(
                pill_rect,
                6.0,
                Stroke::new(1.0, Color32::from_rgb(203, 213, 225)),
                egui::StrokeKind::Inside,
            );
            painter.galley(
                Pos2::new(
                    pill_rect.center().x - galley.size().x * 0.5,
                    pill_rect.center().y - galley.size().y * 0.5,
                ),
                galley,
                COLOR_INK,
            );
        }
    }

    if resp.double_clicked()
        && let Some(pos) = resp.interact_pointer_pos()
        && let Some(&(_, li, si, side)) = card_hit_boxes
            .iter()
            .rev()
            .find(|(r, _, _, _)| r.contains(pos))
    {
        ng.selected_layout_idx = li;
        ng.selected_sheet_idx = si;
        ng.selected_side = side;
        ng.plan_dirty = true;
        ng.sub_tab = NestingSubTab::Preview;
        ng.fit_requested = true;
        ng.sim_progress = 1.0;
        ng.sim_playing = false;
    } else if resp.clicked()
        && let Some(pos) = resp.interact_pointer_pos()
        && let Some(&(_, li, si, side)) = card_hit_boxes
            .iter()
            .rev()
            .find(|(r, _, _, _)| r.contains(pos))
    {
        ng.selected_layout_idx = li;
        ng.selected_sheet_idx = si;
        ng.selected_side = side;
        ng.plan_dirty = true;
        ng.sim_progress = 1.0;
        ng.sim_playing = false;
    }
}

fn draw_preview_canvas(
    ui: &mut egui::Ui,
    ng: &mut NestingGcodeState,
    layout: &LayoutOutput,
    sheet: &SheetOutput,
    top_plan: &SheetToolpathPlan,
    bottom_plan: Option<&SheetToolpathPlan>,
) {
    // Advance playback timer if playing
    let now = Instant::now();
    if ng.sim_playing {
        if let Some(prev) = ng.last_frame_time {
            let dt = (now - prev).as_secs_f32().min(0.1);
            ng.sim_progress = (ng.sim_progress + dt * 0.08 * ng.sim_speed).min(1.0);
            if ng.sim_progress >= 1.0 {
                ng.sim_playing = false;
            }
        }
        ng.last_frame_time = Some(now);
        ui.ctx().request_repaint();
    } else {
        ng.last_frame_time = None;
    }

    let pair_gap = (layout.board_width * 0.25).max(260.0);
    let mut faces: Vec<(f64, &SheetToolpathPlan)> = vec![(0.0, top_plan)];
    if let Some(bp) = bottom_plan {
        faces.push((layout.board_width + pair_gap, bp));
    }

    // Count total moves across displayed faces for progress scrub
    let total_segs: usize = faces
        .iter()
        .map(|(_, fp)| {
            fp.operations
                .iter()
                .map(|op| op.moves.len().saturating_sub(1))
                .sum::<usize>()
        })
        .sum();
    let target_seg_f = ng.sim_progress.clamp(0.0, 1.0) * (total_segs as f32);

    // Track current spindle state at target_seg_f
    let mut cur_wx = 0.0_f64;
    let mut cur_x = 0.0_f64;
    let mut cur_y = 0.0_f64;
    let mut cur_z = top_plan.z_levels.safe_z;
    let mut cur_stt = 0usize;
    let mut cur_tool = String::from("T1");
    let mut cur_side = top_plan.side;
    let mut cur_origin_dx = top_plan.origin_dx;
    let mut cur_origin_dy = top_plan.origin_dy;

    // Simulation transport bar
    egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let play_lbl = if ng.sim_playing {
                    "Tạm dừng"
                } else {
                    "Phát mô phỏng"
                };
                if ui.add(mn_primary_button(play_lbl, 11.5)).clicked() {
                    if ng.sim_progress >= 0.999 {
                        ng.sim_progress = 0.0;
                    }
                    ng.sim_playing = !ng.sim_playing;
                    ng.last_frame_time = Some(Instant::now());
                }
                if ui.add(mn_secondary_button("Đặt lại", 11.5)).clicked() {
                    ng.sim_playing = false;
                    ng.sim_progress = 0.0;
                }
                ui.add_space(6.0);
                for spd in [1.0_f32, 3.0, 10.0] {
                    let active = (ng.sim_speed - spd).abs() < 0.1;
                    let btn = if active {
                        egui::Button::new(bold_text(format!("{spd:.0}x"), 11.0).color(COLOR_MINI_ACTIVE_FG))
                            .fill(COLOR_MINI_ACTIVE_BG)
                            .stroke(Stroke::new(1.0, COLOR_MINI_ACTIVE_BORDER))
                    } else {
                        mn_secondary_button(
                            match spd as i32 {
                                1 => "1x",
                                3 => "3x",
                                _ => "10x",
                            },
                            11.0,
                        )
                    };
                    if ui.add(btn).clicked() {
                        ng.sim_speed = spd;
                    }
                }
                ui.add_space(8.0);
                let pct_text = format!("{:.0}%", ng.sim_progress * 100.0);
                ui.add(
                    egui::Slider::new(&mut ng.sim_progress, 0.0..=1.0)
                        .show_value(false)
                        .text(pct_text),
                );
            });
        });

    let avail = ui.available_size();
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(avail.x.max(200.0), avail.y.max(200.0)),
        Sense::click_and_drag(),
    );
    if ng.fit_requested {
        if faces.len() > 1 {
            fit_all_sheets_view(
                ng,
                rect,
                [
                    -100.0,
                    -100.0,
                    layout.board_width * 2.0 + pair_gap + 100.0,
                    layout.board_height + 160.0,
                ],
            );
        } else {
            fit_sheet_view(ng, rect, layout.board_width, layout.board_height);
        }
    }
    handle_canvas_pan_zoom(ui, &resp, rect, ng);

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, COLOR_CANVAS_BG);

    let mut face_hit_boxes: Vec<(Rect, SheetSide)> = Vec::with_capacity(faces.len());
    let mut face_sheet_rects: Vec<(f64, Rect)> = Vec::with_capacity(faces.len());
    for &(wx, face_plan) in &faces {
        let is_selected = faces.len() > 1 && ng.selected_side == face_plan.side;
        let sh_rect = draw_sheet_backdrop(
            &painter,
            rect,
            ng,
            (wx, 0.0, layout.board_width, layout.board_height),
            layout.edge_margin,
            face_plan.side,
            is_selected,
        );
        face_hit_boxes.push((sh_rect, face_plan.side));
        face_sheet_rects.push((wx, sh_rect));

        // Faint part outlines
        let is_bottom = face_plan.side.is_bottom();
        for p in &sheet.placements {
            if is_bottom && p.two_sided != Some(true) && !placement_has_explicit_bottom_layer(p) {
                continue;
            }
            let poly = placement_screen_contour(
                rect,
                ng,
                (wx, 0.0, layout.board_width, is_bottom),
                p,
            );
            if poly.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(
                    poly,
                    Color32::from_rgba_unmultiplied(241, 245, 249, 120),
                    Stroke::new(1.0, COLOR_LINE_DARK),
                ));
            }
            draw_lock_edge_marker(
                &painter,
                rect,
                ng,
                (wx, 0.0, layout.board_width, is_bottom),
                p,
            );
        }
    }

    // Draw toolpath segments sequentially across TOP (and BOTTOM) up to target_seg_f
    let mut seg_idx = 0usize;
    'faces: for &(wx, face_plan) in &faces {
        for op in &face_plan.operations {
            let cut_col = op_kind_color(op.kind);
            let rapid_col = Color32::from_rgba_unmultiplied(234, 88, 12, 175);
            let is_point_op = op.moves.first().is_some_and(|m0| {
                let p0 = m0.pos3();
                op.moves.iter().all(|m| {
                    let mp = m.pos3();
                    (mp[0] - p0[0]).hypot(mp[1] - p0[1]) < 1e-4
                })
            });

            for win in op.moves.windows(2) {
                if (seg_idx as f32) >= target_seg_f {
                    break 'faces;
                }
                let p0 = win[0].pos3();
                let p1 = win[1].pos3();
                let t = (target_seg_f - seg_idx as f32).clamp(0.0, 1.0);
                let end_x = p0[0] + (p1[0] - p0[0]) * f64::from(t);
                let end_y = p0[1] + (p1[1] - p0[1]) * f64::from(t);
                let end_z = p0[2] + (p1[2] - p0[2]) * f64::from(t);

                let sp0 = world_to_screen(
                    rect,
                    ng.view_pan_x,
                    ng.view_pan_y,
                    ng.view_zoom,
                    wx + p0[0],
                    p0[1],
                );
                let sp1 = world_to_screen(
                    rect,
                    ng.view_pan_x,
                    ng.view_pan_y,
                    ng.view_zoom,
                    wx + end_x,
                    end_y,
                );

                if win[1].is_cut() {
                    if (sp1 - sp0).length_sq() >= 0.01 {
                        painter.line_segment([sp0, sp1], Stroke::new(1.8, cut_col));
                    } else if op.kind == OpKind::Drill || is_point_op {
                        painter.circle_stroke(sp0, 3.0, Stroke::new(1.5, cut_col));
                    }
                } else if (sp1 - sp0).length_sq() >= 0.25 {
                    draw_dashed_line(&painter, sp0, sp1, Stroke::new(1.0, rapid_col), 5.0, 4.0);
                }

                cur_wx = wx;
                cur_x = end_x;
                cur_y = end_y;
                cur_z = end_z;
                cur_stt = op.stt;
                cur_tool = op.tool.normalized_number();
                cur_side = face_plan.side;
                cur_origin_dx = face_plan.origin_dx;
                cur_origin_dy = face_plan.origin_dy;
                seg_idx += 1;
            }
        }
    }

    for &(wx, sh_rect) in &face_sheet_rects {
        draw_sheet_origin_marker(&painter, rect, ng, wx, 0.0, sh_rect);
    }

    // Active spindle reticle
    if total_segs > 0 {
        let sp = world_to_screen(
            rect,
            ng.view_pan_x,
            ng.view_pan_y,
            ng.view_zoom,
            cur_wx + cur_x,
            cur_y,
        );
        painter.circle_filled(sp, 5.0, Color32::from_rgba_unmultiplied(220, 38, 38, 180));
        painter.circle_stroke(sp, 10.0, Stroke::new(1.6, COLOR_DANGER));
    }

    // Live telemetry badge bottom-left
    let stt_label = if cur_stt == 0 {
        "Lấy gốc".to_string()
    } else {
        cur_stt.to_string()
    };
    let readout = format!(
        "Mặt: {} | STT: {stt_label} | Dao: {cur_tool} | X: {:.1}  Y: {:.1}  Z: {:.2} mm",
        cur_side.as_str(),
        cur_x + cur_origin_dx,
        cur_y + cur_origin_dy,
        cur_z
    );
    let badge_pos = Pos2::new(rect.left() + 12.0, rect.bottom() - 12.0);
    let galley = painter.layout_no_wrap(readout, FontId::monospace(11.5), Color32::WHITE);
    let bg_rect = Rect::from_min_size(
        Pos2::new(badge_pos.x - 6.0, badge_pos.y - galley.size().y - 8.0),
        Vec2::new(galley.size().x + 12.0, galley.size().y + 8.0),
    );
    painter.rect_filled(bg_rect, 4.0, Color32::from_rgba_unmultiplied(15, 23, 42, 210));
    painter.galley(
        Pos2::new(badge_pos.x, bg_rect.top() + 4.0),
        galley,
        Color32::WHITE,
    );

    if resp.clicked()
        && let Some(pos) = resp.interact_pointer_pos()
        && let Some(&(_, clicked_side)) = face_hit_boxes.iter().find(|(r, _)| r.contains(pos))
        && ng.selected_side != clicked_side
    {
        ng.selected_side = clicked_side;
        ng.plan_dirty = true;
        ui.ctx().request_repaint();
    }
}

fn draw_right_gcode_panel(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    ng: &mut NestingGcodeState,
) {
    let pane_w = ui.available_width();
    let inner_w = (pane_w - 20.0).max(180.0);
    let line_count = ng.cached_gcode.lines().count();

    ui.spacing_mut().item_spacing.y = 5.0;
    let hdr_resp = egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.horizontal(|ui| {
                let (dot_r, _) =
                    ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(dot_r.center(), 4.0, COLOR_PRIMARY);
                ui.label(bold_text("Mã G-code", 12.5).color(COLOR_INK));
                if let Some(plan) = ng.cached_plan.as_ref() {
                    egui::Frame::new()
                        .fill(COLOR_MINI_ACTIVE_BG)
                        .stroke(Stroke::new(1.0, COLOR_MINI_ACTIVE_BORDER))
                        .corner_radius(4)
                        .inner_margin(Margin::symmetric(5, 1))
                        .show(ui, |ui| {
                            ui.label(
                                bold_text(plan.side.as_str(), 10.0).color(COLOR_MINI_ACTIVE_FG),
                            );
                        });
                }
                ui.label(
                    egui::RichText::new(format!("({line_count} dòng)"))
                        .size(11.0)
                        .color(COLOR_MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(mn_primary_button("Lưu .nc", 11.0)).clicked() {
                        ng.export_current_sheet_gcode(studio);
                    }
                    if ui.add(mn_secondary_button("Copy", 11.0)).clicked() {
                        ui.ctx().copy_text(ng.cached_gcode.clone());
                        studio.notify("Đã copy mã G-code vào clipboard.", false);
                    }
                });
            });
        })
        .response;
    ui.painter().hline(
        hdr_resp.rect.x_range(),
        hdr_resp.rect.bottom(),
        Stroke::new(1.0, COLOR_LINE),
    );

    let gcode_scroll_h = ui.available_height().max(80.0);
    egui::ScrollArea::both()
        .id_salt("ng_preview_gcode_scroll")
        .max_height(gcode_scroll_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if ng.cached_gcode.is_empty() {
                ui.add_space(28.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(
                            "Chưa có mã G-code.\nNhấn 'Chạy Nesting' để sinh mã.",
                        )
                        .size(11.5)
                        .color(COLOR_MUTED),
                    );
                });
            } else {
                let mut ro_slice = ng.cached_gcode.as_str();
                ui.add_sized(
                    ui.available_size(),
                    egui::TextEdit::multiline(&mut ro_slice)
                        .font(FontId::monospace(11.5))
                        .frame(
                            egui::Frame::new()
                                .fill(COLOR_PANEL)
                                .inner_margin(Margin::same(8)),
                        ),
                );
            }
        });
}

fn edit_f64_cell(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    w: f32,
    val: &mut f64,
    min_v: f64,
    max_v: f64,
    enabled: bool,
) -> bool {
    let mut changed = false;
    let id = ui.make_persistent_id(id_salt);
    let is_focused = ui.memory(|m| m.has_focus(id));
    let mut buf = if is_focused {
        ui.data(|d| d.get_temp::<String>(id))
            .unwrap_or_else(|| fmt_clean(*val))
    } else {
        fmt_clean(*val)
    };
    let resp = ui.add_enabled(
        enabled,
        egui::TextEdit::singleline(&mut buf)
            .id(id)
            .align(egui::Align2::CENTER_CENTER)
            .desired_width(w),
    );
    if resp.gained_focus() {
        ui.data_mut(|d| d.insert_temp(id, buf.clone()));
    }
    if resp.changed() {
        ui.data_mut(|d| d.insert_temp(id, buf.clone()));
        if let Ok(parsed) = buf.trim().replace(',', ".").parse::<f64>()
            && parsed.is_finite()
        {
            let clamped = parsed.clamp(min_v, max_v);
            if (clamped - *val).abs() > 1e-9 {
                *val = clamped;
                changed = true;
            }
        }
    }
    if resp.lost_focus() {
        if let Ok(parsed) = buf.trim().replace(',', ".").parse::<f64>()
            && parsed.is_finite()
        {
            let clamped = parsed.clamp(min_v, max_v);
            if (clamped - *val).abs() > 1e-9 {
                *val = clamped;
                changed = true;
            }
        }
        ui.data_mut(|d| d.remove::<String>(id));
    }
    changed
}

fn draw_bottom_layer_jobs_panel(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    ng: &mut NestingGcodeState,
) {
    let pane_w = ui.available_width();
    let inner_w = (pane_w - 20.0).max(240.0);
    let fname = ng
        .cached_plan
        .as_ref()
        .map(|p| ng.current_sheet_nc_filename(p))
        .unwrap_or_else(|| "Sheet.nc".into());
    let board_thickness = ng
        .active_layout_and_sheet()
        .map_or(studio.working.params.thickness.max(1.0), |(l, _)| {
            l.thickness.max(1.0)
        });
    let active_count = ng.layer_jobs.iter().filter(|j| !j.skip).count();

    ui.spacing_mut().item_spacing.y = 3.0;
    let cur_name = ng.active_profile().name.clone();
    let mut picked_idx = ng.active_profile_idx;

    let hdr_resp = egui::Frame::new()
        .fill(COLOR_PANEL_SUB)
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.horizontal(|ui| {
                let (dot_r, _) =
                    ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(dot_r.center(), 4.0, COLOR_PRIMARY);
                ui.label(bold_text("Cài Đặt Đường Dao", 12.5).color(COLOR_INK));
                ui.label(
                    egui::RichText::new(format!("({active_count} công việc)"))
                        .size(11.0)
                        .color(COLOR_MUTED),
                );
                ui.separator();
                ui.label(egui::RichText::new("Máy CNC:").size(11.5).color(COLOR_MUTED));
                egui::ComboBox::from_id_salt("ng_preview_cnc_sel")
                    .width(190.0)
                    .selected_text(cur_name)
                    .show_ui(ui, |ui| {
                        for (i, p) in ng.profiles.iter().enumerate() {
                            ui.selectable_value(&mut picked_idx, i, p.name.clone());
                        }
                    });
                ui.label(
                    egui::RichText::new(format!("File: {fname}"))
                        .size(11.0)
                        .color(COLOR_MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(mn_secondary_button("Mặc định", 11.0)).clicked() {
                        ng.layer_jobs.clear();
                        ng.active_profile_mut().saved_layer_jobs.clear();
                        ng.collapsed_tool_groups.clear();
                        ng.sync_layer_jobs(studio);
                        ng.plan_dirty = true;
                        ng.settings_dirty = true;
                    }
                });
            });
        })
        .response;
    ui.painter().hline(
        hdr_resp.rect.x_range(),
        hdr_resp.rect.bottom(),
        Stroke::new(1.0, COLOR_LINE),
    );
    if picked_idx != ng.active_profile_idx {
        ng.select_profile_index(picked_idx);
    }

    let profile_tools = ng.active_profile().tools.clone();
    let tool_options: Vec<(String, String)> = profile_tools
        .iter()
        .map(|t| (t.normalized_number(), t.name.clone()))
        .collect();

    struct ToolGroupView {
        key: String,
        title: String,
        badge: String,
        is_system_cut: bool,
        indices: Vec<usize>,
    }

    // 1. Nhóm công việc nội bộ (trừ Cụm Cắt Đứt: MN_OuterCut & MN_Smarksquare) gom theo từng Dao trên máy
    let is_system_cut = |name: &str| name == OUTER_CUT_LAYER_KEY || name == MARK_SQUARE_LAYER_KEY;
    let mut grouped: Vec<ToolGroupView> = Vec::new();
    for tool in &profile_tools {
        let num = tool.normalized_number();
        let indices: Vec<usize> = ng
            .layer_jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| !j.skip && !is_system_cut(&j.layer_name) && j.tool_number == num)
            .map(|(i, _)| i)
            .collect();
        if !indices.is_empty() {
            let n = indices.len();
            grouped.push(ToolGroupView {
                key: num.clone(),
                title: format!("[{num}] {}", tool.name),
                badge: format!("{n} Công việc"),
                is_system_cut: false,
                indices,
            });
        }
    }
    let known_set: HashSet<String> = profile_tools
        .iter()
        .map(|t| t.normalized_number())
        .collect();
    let mut unknown_buckets: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, j) in ng.layer_jobs.iter().enumerate() {
        if !j.skip && !is_system_cut(&j.layer_name) && !known_set.contains(&j.tool_number) {
            unknown_buckets
                .entry(j.tool_number.clone())
                .or_default()
                .push(idx);
        }
    }
    for (num, indices) in unknown_buckets {
        let n = indices.len();
        grouped.push(ToolGroupView {
            key: num.clone(),
            title: format!("Dao {num}"),
            badge: format!("{n} Công việc"),
            is_system_cut: false,
            indices,
        });
    }

    // 2. Nhóm riêng Cụm Cắt Đứt (Đường cắt ngoài + Đường cắt lấy gốc đáy) nằm tách biệt ở cuối danh sách
    let outer_indices: Vec<usize> = ng
        .layer_jobs
        .iter()
        .enumerate()
        .filter(|(_, j)| !j.skip && is_system_cut(&j.layer_name))
        .map(|(i, _)| i)
        .collect();
    if !outer_indices.is_empty() {
        let first_outer = outer_indices
            .iter()
            .copied()
            .find(|&i| ng.layer_jobs[i].layer_name == OUTER_CUT_LAYER_KEY)
            .map_or(&ng.layer_jobs[outer_indices[0]], |i| &ng.layer_jobs[i]);
        let cut_tool_name = profile_tools
            .iter()
            .find(|t| t.normalized_number() == first_outer.tool_number)
            .map_or_else(
                || first_outer.tool_number.clone(),
                |t| {
                    let dia = fmt_clean(t.diameter);
                    if dia.is_empty() {
                        t.name.clone()
                    } else {
                        format!("{} ({} - Ø{dia}mm)", t.name, t.normalized_number())
                    }
                },
            );
        let n = outer_indices.len();
        grouped.push(ToolGroupView {
            key: "SYSTEM_CUT_GROUP".to_string(),
            title: format!("Cụm Cắt Đứt : Dao {cut_tool_name}"),
            badge: format!("{n} Đường Cắt"),
            is_system_cut: true,
            indices: outer_indices,
        });
    }

    const COL_STT: f32 = 34.0;
    const COL_PRIO: f32 = 44.0;
    const COL_NAME_MIN: f32 = 146.0;
    const COL_TOOL_MIN: f32 = 120.0;
    const COL_DEPTH: f32 = 66.0;
    const COL_PASSES: f32 = 100.0;
    const COL_CUTTYPE_MIN: f32 = 130.0;
    const COL_FEED: f32 = 70.0;
    const COL_CORNER: f32 = 76.0;
    const COL_OFFSET: f32 = 54.0;
    const COL_DEL: f32 = 44.0;
    const TABLE_GAP: f32 = 5.0;
    const ROW_H: f32 = 22.0;

    let min_table_inner_w = COL_STT
        + COL_PRIO
        + COL_NAME_MIN
        + COL_TOOL_MIN
        + COL_DEPTH
        + COL_PASSES
        + COL_CUTTYPE_MIN
        + COL_FEED
        + COL_CORNER
        + COL_OFFSET
        + COL_DEL
        + TABLE_GAP * 10.0;
    let avail_container_w = (pane_w - 28.0).max(min_table_inner_w + 18.0);
    let extra_w = (avail_container_w - 18.0 - min_table_inner_w).max(0.0);
    let add_tool = (extra_w * 0.22).min(70.0);
    let add_cuttype = (extra_w * 0.28).min(80.0);
    let add_name = extra_w - add_tool - add_cuttype;
    let col_name = COL_NAME_MIN + add_name;
    let col_tool = COL_TOOL_MIN + add_tool;
    let col_cuttype = COL_CUTTYPE_MIN + add_cuttype;
    let table_inner_w = min_table_inner_w + extra_w;
    let container_w = table_inner_w + 18.0;

    let jobs_scroll_h = ui.available_height().max(60.0);
    let mut jobs_dirty = false;
    let mut removed_sys_cut = false;
    let mut display_stt = 0usize;

    egui::ScrollArea::both()
        .id_salt("ng_preview_layer_jobs_scroll")
        .max_height(jobs_scroll_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    if grouped.is_empty() {
                        ui.add_space(10.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("Chưa có công việc đường dao nào.")
                                    .size(11.5)
                                    .color(COLOR_MUTED),
                            );
                        });
                        return;
                    }

                    // Single shared 11-column header aligned 1:1 with row cells (Margin(9) == GroupRows(4) + Row(5))
                    egui::Frame::new()
                        .fill(Color32::from_rgb(248, 250, 252))
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(9, 3))
                        .show(ui, |ui| {
                            ui.set_min_width(table_inner_w);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = TABLE_GAP;
                                for (hdr, w, center) in [
                                    ("STT", COL_STT, true),
                                    ("Ưu tiên", COL_PRIO, true),
                                    ("Tên Công việc", col_name, false),
                                    ("Dao", col_tool, false),
                                    ("Độ sâu cắt", COL_DEPTH, false),
                                    ("Số lần xuống dao", COL_PASSES, false),
                                    ("Kiểu đường cắt", col_cuttype, false),
                                    ("Tốc độ", COL_FEED, false),
                                    ("Vuốt Góc", COL_CORNER, false),
                                    ("Offset", COL_OFFSET, false),
                                    ("Xóa", COL_DEL, true),
                                ] {
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(w, 16.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.set_min_width(w);
                                            ui.set_max_width(w);
                                            if center {
                                                ui.vertical_centered(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(hdr)
                                                            .size(10.5)
                                                            .color(COLOR_MUTED),
                                                    );
                                                });
                                            } else {
                                                ui.label(
                                                    egui::RichText::new(hdr)
                                                        .size(10.5)
                                                        .color(COLOR_MUTED),
                                                );
                                            }
                                        },
                                    );
                                }
                            });
                        });

                    for grp in &grouped {
                        let is_collapsed = ng.collapsed_tool_groups.contains(&grp.key);
                        let hdr_bg = if grp.is_system_cut {
                            Color32::from_rgb(254, 243, 199)
                        } else {
                            Color32::from_rgb(235, 243, 254)
                        };
                        let badge_bg = if grp.is_system_cut {
                            Color32::from_rgb(253, 230, 138)
                        } else {
                            COLOR_PRIMARY_SOFT
                        };
                        let badge_fg = if grp.is_system_cut {
                            Color32::from_rgb(180, 83, 9)
                        } else {
                            COLOR_PRIMARY_DARK
                        };

                        egui::Frame::new()
                            .fill(COLOR_PANEL)
                            .stroke(Stroke::new(1.0, COLOR_LINE))
                            .corner_radius(6)
                            .inner_margin(Margin::same(0))
                            .show(ui, |ui| {
                                ui.set_min_width(container_w);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    let grp_hdr_resp = egui::Frame::new()
                                        .fill(hdr_bg)
                                        .corner_radius(CornerRadius {
                                            nw: 6,
                                            ne: 6,
                                            sw: if is_collapsed { 6 } else { 0 },
                                            se: if is_collapsed { 6 } else { 0 },
                                        })
                                        .inner_margin(Margin::symmetric(8, 4))
                                        .show(ui, |ui| {
                                            ui.set_min_width((container_w - 16.0).max(200.0));
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    bold_text(
                                                        if is_collapsed { "▶" } else { "▼" },
                                                        10.5,
                                                    )
                                                    .color(COLOR_INK),
                                                );
                                                ui.label(
                                                    bold_text(&grp.title, 11.5).color(COLOR_INK),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        egui::Frame::new()
                                                            .fill(badge_bg)
                                                            .corner_radius(10)
                                                            .inner_margin(Margin::symmetric(6, 1))
                                                            .show(ui, |ui| {
                                                                ui.label(
                                                                    bold_text(&grp.badge, 10.0)
                                                                        .color(badge_fg),
                                                                );
                                                            });
                                                    },
                                                );
                                            });
                                        })
                                        .response;

                                    let click_resp = ui.interact(
                                        grp_hdr_resp.rect,
                                        ui.make_persistent_id(("ng_grp_toggle", &grp.key)),
                                        Sense::click(),
                                    );
                                    if click_resp.clicked() {
                                        if is_collapsed {
                                            ng.collapsed_tool_groups.remove(&grp.key);
                                        } else {
                                            ng.collapsed_tool_groups.insert(grp.key.clone());
                                        }
                                    }

                                    if is_collapsed {
                                        return;
                                    }

                                    ui.painter().hline(
                                        grp_hdr_resp.rect.x_range(),
                                        grp_hdr_resp.rect.bottom(),
                                        Stroke::new(1.0, COLOR_LINE),
                                    );

                                    egui::Frame::new()
                                        .inner_margin(Margin::symmetric(4, 3))
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing.y = 2.5;
                                            for &job_idx in &grp.indices {
                                                display_stt += 1;
                                                let count = ng
                                                    .layer_job_counts
                                                    .get(&ng.layer_jobs[job_idx].layer_name)
                                                    .copied()
                                                    .unwrap_or(0);

                                                ui.push_id(job_idx, |ui| {
                                                    let job = &mut ng.layer_jobs[job_idx];
                                                    let is_outer =
                                                        job.layer_name == OUTER_CUT_LAYER_KEY;
                                                    let is_mark_sq =
                                                        job.layer_name == MARK_SQUARE_LAYER_KEY
                                                            || job.kind == OpKind::MarkSquare;
                                                    let display_name =
                                                        format_canonical_mn_layer_name(job);
                                                    let matched_tool = profile_tools.iter().find(|t| {
                                                        t.normalized_number() == job.tool_number
                                                    });
                                                    let is_lamello = matched_tool.is_some_and(|t| {
                                                        is_lamello_tool(t, &job.layer_name)
                                                    });

                                                    egui::Frame::new()
                                                        .fill(COLOR_PANEL)
                                                        .stroke(Stroke::new(1.0, COLOR_LINE))
                                                        .corner_radius(5)
                                                        .inner_margin(Margin::symmetric(5, 2))
                                                        .show(ui, |ui| {
                                                            ui.set_min_width(table_inner_w);
                                                            ui.spacing_mut().interact_size.y = 20.0;
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x =
                                                                    TABLE_GAP;

                                                                // 1. STT
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(COL_STT, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(COL_STT);
                                                                        ui.set_max_width(COL_STT);
                                                                        ui.vertical_centered(|ui| {
                                                                            egui::Frame::new()
                                                                                .fill(COLOR_PANEL_SUB)
                                                                                .stroke(Stroke::new(
                                                                                    1.0, COLOR_LINE,
                                                                                ))
                                                                                .corner_radius(4)
                                                                                .inner_margin(
                                                                                    Margin::symmetric(
                                                                                        5, 1,
                                                                                    ),
                                                                                )
                                                                                .show(ui, |ui| {
                                                                                    ui.label(
                                                                                        bold_text(
                                                                                            display_stt
                                                                                                .to_string(),
                                                                                            10.5,
                                                                                        )
                                                                                        .color(
                                                                                            COLOR_INK,
                                                                                        ),
                                                                                    );
                                                                                });
                                                                        });
                                                                    },
                                                                );

                                                                // 2. Ưu tiên
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(COL_PRIO, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(COL_PRIO);
                                                                        ui.set_max_width(COL_PRIO);
                                                                        ui.vertical_centered(|ui| {
                                                                            jobs_dirty |= ui
                                                                                .checkbox(
                                                                                    &mut job
                                                                                        .priority_first,
                                                                                    "",
                                                                                )
                                                                                .on_hover_text(
                                                                                    "Đánh dấu công việc ưu tiên chạy trước",
                                                                                )
                                                                                .changed();
                                                                        });
                                                                    },
                                                                );

                                                                // 3. Tên Công việc
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(col_name, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(col_name);
                                                                        ui.set_max_width(col_name);
                                                                        let hover_desc = format!(
                                                                            "{display_name}\nLayer gốc: {} ({count} {})",
                                                                            job.layer_name,
                                                                            if is_mark_sq {
                                                                                "tấm"
                                                                            } else if is_outer {
                                                                                "cánh"
                                                                            } else {
                                                                                "nét"
                                                                            }
                                                                        );
                                                                        ui.add(
                                                                            egui::Label::new(
                                                                                egui::RichText::new(
                                                                                    &display_name,
                                                                                )
                                                                                .size(11.0)
                                                                                .color(COLOR_INK),
                                                                            )
                                                                            .truncate(),
                                                                        )
                                                                        .on_hover_text(hover_desc);
                                                                    },
                                                                );

                                                                // 4. Dao
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(col_tool, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(col_tool);
                                                                        ui.set_max_width(col_tool);
                                                                        let cur_tool_lbl =
                                                                            tool_options
                                                                                .iter()
                                                                                .find(|(n, _)| {
                                                                                    *n == job
                                                                                        .tool_number
                                                                                })
                                                                                .map_or_else(
                                                                                    || {
                                                                                        job.tool_number
                                                                                            .clone()
                                                                                    },
                                                                                    |(_, lbl)| {
                                                                                        lbl.clone()
                                                                                    },
                                                                                );
                                                                        let mut tool_changed =
                                                                            false;
                                                                        egui::ComboBox::from_id_salt(
                                                                            (
                                                                                "ng_tbl_tool",
                                                                                job_idx,
                                                                            ),
                                                                        )
                                                                        .width(col_tool - 4.0)
                                                                        .selected_text(cur_tool_lbl)
                                                                        .show_ui(ui, |ui| {
                                                                            for (num, lbl) in
                                                                                &tool_options
                                                                            {
                                                                                tool_changed |= ui
                                                                                    .selectable_value(
                                                                                        &mut job
                                                                                            .tool_number,
                                                                                        num.clone(),
                                                                                        lbl,
                                                                                    )
                                                                                    .changed();
                                                                            }
                                                                        });
                                                                        if tool_changed {
                                                                            jobs_dirty = true;
                                                                            if let Some(nt) =
                                                                                profile_tools
                                                                                    .iter()
                                                                                    .find(|t| {
                                                                                        t.normalized_number()
                                                                                            == job
                                                                                                .tool_number
                                                                                    })
                                                                            {
                                                                                job.feed_override =
                                                                                    nt.feed;
                                                                                if is_lamello_tool(
                                                                                    nt,
                                                                                    &job.layer_name,
                                                                                ) {
                                                                                    job.kind =
                                                                                        OpKind::Lamello;
                                                                                } else if job.kind
                                                                                    == OpKind::Drill
                                                                                    && let Some(hd) =
                                                                                        job.hole_diameter
                                                                                    && nt.diameter
                                                                                        > 0.0
                                                                                    && (hd
                                                                                        - nt.diameter)
                                                                                        .abs()
                                                                                        > 0.001
                                                                                {
                                                                                    job.kind =
                                                                                        OpKind::Inside;
                                                                                }
                                                                            }
                                                                        }
                                                                    },
                                                                );

                                                                // 5. Độ sâu cắt
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(COL_DEPTH, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(COL_DEPTH);
                                                                        ui.set_max_width(COL_DEPTH);
                                                                        let d_resp = ui
                                                                            .add(
                                                                                egui::TextEdit::singleline(
                                                                                    &mut job
                                                                                        .depth_expr,
                                                                                )
                                                                                .align(
                                                                                    egui::Align2::CENTER_CENTER,
                                                                                )
                                                                                .desired_width(
                                                                                    COL_DEPTH - 4.0,
                                                                                ),
                                                                            )
                                                                            .on_hover_text(
                                                                                "Số mm (vd: 12), 'pt' (xuyên), 'z/2+2', hoặc '0' để tắt",
                                                                            );
                                                                        if d_resp.changed() {
                                                                            if let Some((dm, th)) =
                                                                                resolve_depth_expression(
                                                                                    &job.depth_expr,
                                                                                    board_thickness,
                                                                                )
                                                                            {
                                                                                job.depth_mm = dm;
                                                                                job.through = th;
                                                                            }
                                                                            jobs_dirty = true;
                                                                        }
                                                                    },
                                                                );

                                                                // 6. Số lần xuống dao
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(COL_PASSES, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(COL_PASSES);
                                                                        ui.set_max_width(COL_PASSES);
                                                                        let p_resp = ui
                                                                            .add(
                                                                                egui::TextEdit::singleline(
                                                                                    &mut job
                                                                                        .passes_expr,
                                                                                )
                                                                                .align(
                                                                                    egui::Align2::CENTER_CENTER,
                                                                                )
                                                                                .desired_width(
                                                                                    COL_PASSES
                                                                                        - 4.0,
                                                                                ),
                                                                            )
                                                                            .on_hover_text(
                                                                                "Số lần (vd: 1, 2) hoặc phân đoạn (vd: 10-7)",
                                                                            );
                                                                        if p_resp.changed() {
                                                                            if let Ok(n) = job
                                                                                .passes_expr
                                                                                .trim()
                                                                                .parse::<usize>()
                                                                            {
                                                                                job.passes =
                                                                                    n.clamp(1, 20);
                                                                            }
                                                                            jobs_dirty = true;
                                                                        }
                                                                    },
                                                                );

                                                                // 7. Kiểu đường cắt
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(col_cuttype, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(col_cuttype);
                                                                        ui.set_max_width(col_cuttype);
                                                                        let choices: &[OpKind] =
                                                                            if is_lamello {
                                                                                &[OpKind::Lamello]
                                                                            } else if is_mark_sq {
                                                                                &[OpKind::MarkSquare]
                                                                            } else if is_outer {
                                                                                &[
                                                                                    OpKind::OuterCut,
                                                                                    OpKind::OuterCutCw,
                                                                                ]
                                                                            } else {
                                                                                &[
                                                                                    OpKind::OuterCut,
                                                                                    OpKind::OuterCutCw,
                                                                                    OpKind::Inside,
                                                                                    OpKind::Pocket,
                                                                                    OpKind::PocketOffset,
                                                                                    OpKind::Lamello,
                                                                                    OpKind::Center,
                                                                                    OpKind::Drill,
                                                                                ]
                                                                            };
                                                                        ui.add_enabled_ui(
                                                                            !is_lamello && !is_mark_sq,
                                                                            |ui| {
                                                                                egui::ComboBox::from_id_salt(
                                                                                    (
                                                                                        "ng_tbl_kind",
                                                                                        job_idx,
                                                                                    ),
                                                                                )
                                                                                .width(
                                                                                    col_cuttype
                                                                                        - 4.0,
                                                                                )
                                                                                .selected_text(
                                                                                    job.kind
                                                                                        .label(),
                                                                                )
                                                                                .show_ui(
                                                                                    ui,
                                                                                    |ui| {
                                                                                        for &k in
                                                                                            choices
                                                                                        {
                                                                                            jobs_dirty |= ui
                                                                                                .selectable_value(
                                                                                                    &mut job.kind,
                                                                                                    k,
                                                                                                    k.label(),
                                                                                                )
                                                                                                .changed();
                                                                                        }
                                                                                    },
                                                                                );
                                                                            },
                                                                        );
                                                                    },
                                                                );

                                                                // 8. Tốc độ
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(COL_FEED, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(COL_FEED);
                                                                        ui.set_max_width(COL_FEED);
                                                                        jobs_dirty |= edit_f64_cell(
                                                                            ui,
                                                                            ("ng_tbl_f", job_idx),
                                                                            COL_FEED - 4.0,
                                                                            &mut job.feed_override,
                                                                            0.0,
                                                                            40000.0,
                                                                            true,
                                                                        );
                                                                    },
                                                                );

                                                                // 9. Vuốt Góc
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(COL_CORNER, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(COL_CORNER);
                                                                        ui.set_max_width(COL_CORNER);
                                                                        jobs_dirty |= ui
                                                                            .checkbox(
                                                                                &mut job
                                                                                    .corner_sweep,
                                                                                "Vuốt Góc",
                                                                            )
                                                                            .changed();
                                                                    },
                                                                );

                                                                // 10. Offset
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(COL_OFFSET, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(COL_OFFSET);
                                                                        ui.set_max_width(COL_OFFSET);
                                                                        jobs_dirty |= edit_f64_cell(
                                                                            ui,
                                                                            ("ng_tbl_off", job_idx),
                                                                            COL_OFFSET - 4.0,
                                                                            &mut job.pocket_offset,
                                                                            0.0,
                                                                            500.0,
                                                                            job.kind
                                                                                == OpKind::PocketOffset,
                                                                        );
                                                                    },
                                                                );

                                                                // 11. Xóa
                                                                ui.allocate_ui_with_layout(
                                                                    Vec2::new(COL_DEL, ROW_H),
                                                                    egui::Layout::left_to_right(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.set_min_width(COL_DEL);
                                                                        ui.set_max_width(COL_DEL);
                                                                        ui.vertical_centered(|ui| {
                                                                                if ui
                                                                                    .add_sized(
                                                                                        [
                                                                                            COL_DEL - 4.0,
                                                                                            20.0,
                                                                                        ],
                                                                                        mn_danger_button(
                                                                                            "Xóa", 10.5,
                                                                                        ),
                                                                                    )
                                                                                    .clicked()
                                                                                {
                                                                                    job.skip = true;
                                                                                    if is_outer || is_mark_sq {
                                                                                        removed_sys_cut = true;
                                                                                    }
                                                                                    jobs_dirty = true;
                                                                                }
                                                                        });
                                                                    },
                                                                );
                                                            });
                                                        });
                                                });
                                            }
                                        });
                                });
                            });
                    }
                });
        });

    if removed_sys_cut {
        let any_sys_active = ng.layer_jobs.iter().any(|j| {
            (j.layer_name == OUTER_CUT_LAYER_KEY || j.layer_name == MARK_SQUARE_LAYER_KEY)
                && !j.skip
        });
        if !any_sys_active {
            ng.active_profile_mut().skip_outer_cut = true;
        }
    }
    if jobs_dirty {
        ng.sync_layer_jobs_to_active_profile();
        ng.plan_dirty = true;
        ng.settings_dirty = true;
    }
}

fn format_sheet_list_label(sheet: &SheetOutput, sheet_idx: usize) -> String {
    let num = sheet.index.max(sheet_idx + 1);
    if sheet.placements.is_empty() {
        format!("Tấm {:02} ({:.1}%)", num, sheet.used_percent)
    } else {
        let first_name = sheet.placements[0]
            .name
            .as_deref()
            .unwrap_or(&sheet.placements[0].id);
        if sheet.placements.len() == 1 {
            format!("Tấm {:02} • {} ({:.1}%)", num, first_name, sheet.used_percent)
        } else {
            format!(
                "Tấm {:02} • {} (+{}) ({:.1}%)",
                num,
                first_name,
                sheet.placements.len() - 1,
                sheet.used_percent
            )
        }
    }
}

pub fn draw_nesting_gcode_tab(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    ng: &mut NestingGcodeState,
    ui_layout: &mut UiLayoutManager,
) {
    let ctx = ui.ctx().clone();
    let work_rect = ui.max_rect();
    ng.poll_worker(&ctx, studio);
    ng.sync_layer_jobs(studio);
    ng.ensure_plan_up_to_date();

    let avail_w = ctx.content_rect().width();
    let avail_h = ctx.content_rect().height();
    let left_w = ui_layout
        .data
        .nesting_left_width
        .unwrap_or_else(|| (avail_w * 0.23).clamp(260.0, 355.0))
        .clamp(NEST_LEFT_MIN_W, NEST_LEFT_MAX_W);

    let side_frame = egui::Frame::new()
        .fill(COLOR_PANEL)
        .stroke(Stroke::new(1.0, COLOR_LINE))
        .inner_margin(egui::Margin::same(0));

    let left_resp = egui::Panel::left("left_nesting_queue_pane")
        .frame(side_frame)
        .resizable(true)
        .default_size(left_w)
        .min_size(NEST_LEFT_MIN_W)
        .max_size(NEST_LEFT_MAX_W)
        .show(ui, |ui| {
            with_locked_panel_rect(ui, |ui| draw_left_queue_panel(ui, studio, ng));
        });
    ui_layout.set_nesting_left_width(left_resp.response.rect.width());

    let mut bottom_panel_top: Option<f32> = None;
    if ng.sub_tab == NestingSubTab::Preview {
        if !ng.bottom_jobs_collapsed {
            let bot_h = ui_layout
                .data
                .nesting_bottom_height
                .unwrap_or_else(|| (avail_h * 0.25).clamp(165.0, 235.0))
                .clamp(NEST_BOTTOM_MIN_H, NEST_BOTTOM_MAX_H);
            let bot_resp = egui::Panel::bottom("bottom_preview_layer_jobs_pane")
                .frame(side_frame)
                .resizable(true)
                .default_size(bot_h)
                .min_size(NEST_BOTTOM_MIN_H)
                .max_size(NEST_BOTTOM_MAX_H)
                .show(ui, |ui| {
                    with_locked_panel_rect(ui, |ui| draw_bottom_layer_jobs_panel(ui, studio, ng));
                });
            let bot_rect = bot_resp.response.rect;
            ui_layout.set_nesting_bottom_height(bot_rect.height());
            bottom_panel_top = Some(bot_rect.top());
        }

        let right_w = ui_layout
            .data
            .nesting_right_width
            .unwrap_or_else(|| (avail_w * 0.30).clamp(320.0, 460.0))
            .clamp(NEST_RIGHT_MIN_W, NEST_RIGHT_MAX_W);
        let right_resp = egui::Panel::right("right_preview_gcode_pane")
            .frame(side_frame)
            .resizable(true)
            .default_size(right_w)
            .min_size(NEST_RIGHT_MIN_W)
            .max_size(NEST_RIGHT_MAX_W)
            .show(ui, |ui| {
                with_locked_panel_rect(ui, |ui| draw_right_gcode_panel(ui, studio, ng));
            });
        ui_layout.set_nesting_right_width(right_resp.response.rect.width());
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(COLOR_CANVAS_BG)
                .inner_margin(Margin::same(0)),
        )
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            // Top bar: Sơ Đồ Nesting (Preview được chuyển xuống cột trái dưới Chạy Nesting)
            let sub_resp = egui::Frame::new()
                .fill(COLOR_PANEL)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let diagram_active = ng.sub_tab == NestingSubTab::Diagram;
                        let diagram_btn = if diagram_active {
                            egui::Button::new(
                                bold_text("Sơ Đồ Nesting", 12.0).color(COLOR_MINI_ACTIVE_FG),
                            )
                            .fill(COLOR_MINI_ACTIVE_BG)
                            .stroke(Stroke::new(1.2, COLOR_MINI_ACTIVE_BORDER))
                            .corner_radius(CornerRadius::same(5))
                        } else {
                            mn_secondary_button("Sơ Đồ Nesting", 12.0)
                        };
                        if ui.add(diagram_btn).clicked() {
                            ng.sub_tab = NestingSubTab::Diagram;
                            ng.fit_requested = true;
                        }
                        if !diagram_active {
                            egui::Frame::new()
                                .fill(COLOR_MINI_ACTIVE_BG)
                                .stroke(Stroke::new(1.0, COLOR_MINI_ACTIVE_BORDER))
                                .corner_radius(5)
                                .inner_margin(Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    ui.label(
                                        bold_text("Preview Đường Dao", 11.5)
                                            .color(COLOR_MINI_ACTIVE_FG),
                                    );
                                });
                        }

                        ui.separator();
                        let by_wing = ng.nesting_cfg.nest_by_wing_size;
                        for (val, lbl, tip) in [
                            (
                                true,
                                "Khổ cánh",
                                "Nesting theo đúng kích thước từng cánh (TOP & BOTTOM chung gốc 0,0 trái dưới)",
                            ),
                            (
                                false,
                                "Khổ ván",
                                "Nesting gom theo khổ ván cài đặt trong Cấu Hình CNC",
                            ),
                        ] {
                            let active = by_wing == val;
                            let btn = if active {
                                egui::Button::new(
                                    bold_text(lbl, 11.5).color(COLOR_MINI_ACTIVE_FG),
                                )
                                .fill(COLOR_MINI_ACTIVE_BG)
                                .stroke(Stroke::new(1.2, COLOR_MINI_ACTIVE_BORDER))
                                .corner_radius(CornerRadius::same(5))
                            } else {
                                mn_secondary_button(lbl, 11.5)
                            };
                            if ui.add(btn).on_hover_text(tip).clicked() && !active {
                                ng.set_nest_by_wing_size(val, studio);
                            }
                        }

                        ui.separator();
                        let cut_enabled = ng.outer_and_mark_square_enabled();
                        let cut_btn = if cut_enabled {
                            egui::Button::new(
                                bold_text("Cắt ngoài + Lấy gốc: BẬT", 11.5)
                                    .color(COLOR_MINI_ACTIVE_FG),
                            )
                            .fill(COLOR_MINI_ACTIVE_BG)
                            .stroke(Stroke::new(1.2, COLOR_MINI_ACTIVE_BORDER))
                            .corner_radius(CornerRadius::same(5))
                        } else {
                            mn_secondary_button("Cắt ngoài + Lấy gốc: TẮT", 11.5)
                        };
                        if ui
                            .add(cut_btn)
                            .on_hover_text(
                                "Bật/tắt đồng bộ đường cắt ngoài (MN_OuterCut) và cắt lấy gốc đáy (MN_Smarksquare)",
                            )
                            .clicked()
                        {
                            ng.set_outer_and_mark_square_enabled(!cut_enabled);
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(mn_secondary_button("Fit", 11.5)).clicked() {
                                ng.fit_requested = true;
                            }
                            if let Some(plan) = ng.cached_plan.as_ref() {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Dài cắt: {:.2} m | Di chuyển nhanh: {:.2} m",
                                        plan.total_cut_length_mm / 1000.0,
                                        plan.total_rapid_length_mm / 1000.0
                                    ))
                                    .size(11.5)
                                    .color(COLOR_MUTED),
                                );
                            }
                        });
                    });
                })
                .response;
            ui.painter().hline(
                sub_resp.rect.x_range(),
                sub_resp.rect.bottom(),
                Stroke::new(1.0, COLOR_LINE),
            );

            // Material & Sheet switcher strip
            if let Some(res) = ng.result.clone()
                && !res.layouts.is_empty()
            {
                let strip_resp = egui::Frame::new()
                    .fill(COLOR_PANEL_SUB)
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let mut mat_thick_counts: HashMap<(&str, i64), usize> = HashMap::new();
                            for lay in &res.layouts {
                                let tk = (lay.thickness * 10.0).round() as i64;
                                *mat_thick_counts.entry((lay.material.as_str(), tk)).or_insert(0) +=
                                    1;
                            }
                            let show_layout_dims = ng.nesting_cfg.nest_by_wing_size
                                || mat_thick_counts.values().any(|&c| c >= 2);
                            let format_layout_lbl = |lay: &LayoutOutput| {
                                if show_layout_dims {
                                    format!(
                                        "{} ({}mm • {}×{})",
                                        lay.material,
                                        fmt_clean(lay.thickness),
                                        fmt_clean(lay.board_width),
                                        fmt_clean(lay.board_height)
                                    )
                                } else {
                                    format!("{} ({}mm)", lay.material, fmt_clean(lay.thickness))
                                }
                            };
                            if res.layouts.len() <= 2 {
                                for (li, lay) in res.layouts.iter().enumerate() {
                                    let active = ng.selected_layout_idx == li;
                                    let lbl = format_layout_lbl(lay);
                                    let btn = if active {
                                        egui::Button::new(bold_text(&lbl, 11.5).color(Color32::WHITE))
                                            .fill(COLOR_PRIMARY)
                                            .corner_radius(CornerRadius::same(4))
                                    } else {
                                        mn_secondary_button(&lbl, 11.5)
                                    };
                                    if ui.add(btn).clicked() && ng.selected_layout_idx != li {
                                        ng.selected_layout_idx = li;
                                        ng.selected_sheet_idx = 0;
                                        ng.plan_dirty = true;
                                        ng.sim_progress = 1.0;
                                        ng.sim_playing = false;
                                        if ng.sub_tab == NestingSubTab::Preview {
                                            ng.fit_requested = true;
                                        }
                                    }
                                }
                            } else {
                                let cur_li = ng
                                    .selected_layout_idx
                                    .min(res.layouts.len().saturating_sub(1));
                                let mut picked_li = cur_li;
                                let cur_mat_lbl = format_layout_lbl(&res.layouts[cur_li]);
                                egui::ComboBox::from_id_salt("ng_material_list")
                                    .width(210.0)
                                    .selected_text(cur_mat_lbl)
                                    .show_ui(ui, |ui| {
                                        for (li, lay) in res.layouts.iter().enumerate() {
                                            let lbl = format_layout_lbl(lay);
                                            ui.selectable_value(&mut picked_li, li, lbl);
                                        }
                                    });
                                if picked_li != ng.selected_layout_idx {
                                    ng.selected_layout_idx = picked_li;
                                    ng.selected_sheet_idx = 0;
                                    ng.plan_dirty = true;
                                    ng.sim_progress = 1.0;
                                    ng.sim_playing = false;
                                    if ng.sub_tab == NestingSubTab::Preview {
                                        ng.fit_requested = true;
                                    }
                                }
                            }

                            ui.separator();
                            if let Some(cur_lay) = res.layouts.get(
                                ng.selected_layout_idx
                                    .min(res.layouts.len().saturating_sub(1)),
                            ) {
                                let sheet_count = cur_lay.sheets.len();
                                if sheet_count > 0 {
                                    let cur_si =
                                        ng.selected_sheet_idx.min(sheet_count.saturating_sub(1));
                                    let mut picked_si = cur_si;
                                    let cur_lbl =
                                        format_sheet_list_label(&cur_lay.sheets[cur_si], cur_si);
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Tấm ({}/{}):",
                                            cur_si + 1,
                                            sheet_count
                                        ))
                                        .size(11.5)
                                        .color(COLOR_MUTED),
                                    );
                                    if ui
                                        .add_enabled(cur_si > 0, mn_secondary_button("◀", 11.0))
                                        .clicked()
                                    {
                                        picked_si = cur_si - 1;
                                    }
                                    egui::ComboBox::from_id_salt("ng_sheet_list")
                                        .width(250.0)
                                        .selected_text(cur_lbl)
                                        .show_ui(ui, |ui| {
                                            for (si, sh) in cur_lay.sheets.iter().enumerate() {
                                                ui.selectable_value(
                                                    &mut picked_si,
                                                    si,
                                                    format_sheet_list_label(sh, si),
                                                );
                                            }
                                        });
                                    if ui
                                        .add_enabled(
                                            cur_si + 1 < sheet_count,
                                            mn_secondary_button("▶", 11.0),
                                        )
                                        .clicked()
                                    {
                                        picked_si = cur_si + 1;
                                    }
                                    if picked_si != ng.selected_sheet_idx {
                                        ng.selected_sheet_idx = picked_si;
                                        ng.plan_dirty = true;
                                        if ng.sub_tab == NestingSubTab::Preview {
                                            ng.fit_requested = true;
                                        }
                                        ng.sim_progress = 1.0;
                                        ng.sim_playing = false;
                                    }
                                }

                                let has_bottom = cur_lay
                                    .sheets
                                    .get(
                                        ng.selected_sheet_idx
                                            .min(cur_lay.sheets.len().saturating_sub(1)),
                                    )
                                    .is_some_and(sheet_has_bottom_side);
                                if has_bottom {
                                    ui.separator();
                                    for (side, lbl) in
                                        [(SheetSide::Top, "Mặt TOP"), (SheetSide::Bottom, "Mặt BOTTOM")]
                                    {
                                        let active = ng.selected_side == side;
                                        let btn = if active {
                                            egui::Button::new(
                                                bold_text(lbl, 11.5).color(COLOR_MINI_ACTIVE_FG),
                                            )
                                            .fill(COLOR_MINI_ACTIVE_BG)
                                            .stroke(Stroke::new(1.2, COLOR_MINI_ACTIVE_BORDER))
                                            .corner_radius(CornerRadius::same(4))
                                        } else {
                                            mn_secondary_button(lbl, 11.5)
                                        };
                                        if ui.add(btn).clicked() && ng.selected_side != side {
                                            ng.selected_side = side;
                                            ng.plan_dirty = true;
                                            ng.sim_progress = 1.0;
                                            ng.sim_playing = false;
                                        }
                                    }
                                }
                            }
                        });
                    })
                    .response;
                ui.painter().hline(
                    strip_resp.rect.x_range(),
                    strip_resp.rect.bottom(),
                    Stroke::new(1.0, COLOR_LINE),
                );
            }

            // Main content area
            match ng.sub_tab {
                NestingSubTab::Diagram => {
                    if let Some(res) = ng.result.clone()
                        && !res.layouts.is_empty()
                    {
                        draw_diagram_all_sheets_canvas(ui, ng, &res);
                    } else {
                        let avail = ui.available_size();
                        let top_pad = ((avail.y - 160.0) * 0.42).max(32.0);
                        ui.add_space(top_pad);
                        ui.vertical_centered(|ui| {
                            egui::Frame::new()
                                .fill(COLOR_PANEL)
                                .stroke(Stroke::new(1.0, COLOR_LINE))
                                .corner_radius(8)
                                .inner_margin(Margin::symmetric(24, 20))
                                .show(ui, |ui| {
                                    ui.label(
                                        bold_text("Chưa có dữ liệu Nesting & G-code", 15.0)
                                            .color(COLOR_INK),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new(
                                            "Nhấn 'Chạy Nesting' ở cột trái để tạo sơ đồ và mã G-code.",
                                        )
                                        .size(12.5)
                                        .color(COLOR_MUTED),
                                    );
                                });
                        });
                    }
                }
                NestingSubTab::Preview => {
                    let active_pair = ng
                        .active_layout_and_sheet()
                        .map(|(l, s)| (l.clone(), s.clone()));
                    let top_plan = ng.cached_top_plan.clone();
                    let bot_plan = ng.cached_bottom_plan.clone();
                    match (active_pair, top_plan) {
                        (Some((layout, sheet)), Some(tp)) => {
                            draw_preview_canvas(ui, ng, &layout, &sheet, &tp, bot_plan.as_ref());
                        }
                        _ => {
                            let avail = ui.available_size();
                            let top_pad = ((avail.y - 160.0) * 0.42).max(32.0);
                            ui.add_space(top_pad);
                            ui.vertical_centered(|ui| {
                                egui::Frame::new()
                                    .fill(COLOR_PANEL)
                                    .stroke(Stroke::new(1.0, COLOR_LINE))
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(24, 20))
                                    .show(ui, |ui| {
                                        ui.label(
                                            bold_text("Chưa có dữ liệu Nesting & G-code", 15.0)
                                                .color(COLOR_INK),
                                        );
                                        ui.add_space(6.0);
                                        ui.label(
                                            egui::RichText::new(
                                                "Nhấn 'Chạy Nesting' ở cột trái để tạo sơ đồ và mã G-code.",
                                            )
                                            .size(12.5)
                                            .color(COLOR_MUTED),
                                        );
                                    });
                            });
                        }
                    }
                }
            }
        });

    if ng.sub_tab == NestingSubTab::Preview {
        let center_x = (left_resp.response.rect.right() + work_rect.right()) * 0.5;
        let (pill_w, pill_h, label, tip) = if ng.bottom_jobs_collapsed {
            (
                136.0_f32,
                18.0_f32,
                "▲ Cài Đặt Đường Dao",
                "Hiện bảng Cài Đặt Đường Dao",
            )
        } else {
            (68.0_f32, 17.0_f32, "▼ Ẩn", "Ẩn bảng Cài Đặt Đường Dao")
        };
        let pill_y = if let Some(top_y) = bottom_panel_top {
            (top_y - pill_h + 1.0).max(work_rect.top())
        } else {
            work_rect.bottom() - pill_h
        };
        let pill_x = (center_x - pill_w * 0.5).max(left_resp.response.rect.right() + 4.0);

        egui::Area::new(egui::Id::unique("ng_bottom_jobs_toggle_tab"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(pill_x, pill_y))
            .show(&ctx, |ui| {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(pill_w, pill_h), Sense::click());
                let (bg, border, fg) = if resp.hovered() {
                    (COLOR_PRIMARY_SOFT, COLOR_PRIMARY, COLOR_PRIMARY_DARK)
                } else {
                    (COLOR_PANEL_SUB, COLOR_LINE, COLOR_MUTED)
                };
                let radius = CornerRadius {
                    nw: 6,
                    ne: 6,
                    sw: 0,
                    se: 0,
                };
                let p = ui.painter();
                p.rect_filled(rect, radius, bg);
                p.rect_stroke(
                    rect,
                    radius,
                    Stroke::new(1.0, border),
                    egui::StrokeKind::Inside,
                );
                if !ng.bottom_jobs_collapsed {
                    p.hline(
                        (rect.left() + 1.0)..=(rect.right() - 1.0),
                        rect.bottom() - 0.5,
                        Stroke::new(1.0, bg),
                    );
                }
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    bold_font(10.5),
                    fg,
                );
                let resp = resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(tip);
                if resp.clicked() {
                    ng.bottom_jobs_collapsed = !ng.bottom_jobs_collapsed;
                    ui_layout.set_nesting_bottom_collapsed(ng.bottom_jobs_collapsed);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_door_from_studio_pushes_queue_item_and_counts_total() {
        let mut studio = StudioState::load_initial();
        let mut ng = NestingGcodeState::from_loaded(
            vec![CncProfile::default_composite_cnc()],
            0,
            String::new(),
        );
        assert_eq!(ng.total_queue_pieces(), 0);

        ng.add_door_from_studio(&mut studio);
        assert_eq!(ng.queue.len(), 1);
        assert_eq!(ng.total_queue_pieces(), 1);
        assert_eq!(ng.queue[0].id, "door_1");
        assert!(ng.queue[0].two_sided);
        assert!((ng.queue[0].thickness - studio.working.params.thickness).abs() < 1e-6);
    }

    #[test]
    fn build_diagram_cards_lays_out_all_top_and_bottom_sheets_on_one_page() {
        let mut studio = StudioState::load_initial();
        let mut ng = NestingGcodeState::from_loaded(
            vec![CncProfile::default_composite_cnc()],
            0,
            String::new(),
        );
        ng.add_door_from_studio(&mut studio);
        ng.queue[0].qty = 3;

        let job = build_nesting_job(&ng.queue, &ng.nesting_cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_, _| {});
        assert!(res.ok);
        let total_sheets: usize = res.layouts.iter().map(|l| l.sheets.len()).sum();
        assert_eq!(total_sheets, 3);

        let (cards, bounds) = build_diagram_cards(&res);
        assert_eq!(cards.len(), 6);
        assert_eq!(cards.iter().filter(|c| c.side == SheetSide::Top).count(), 3);
        assert_eq!(
            cards.iter().filter(|c| c.side == SheetSide::Bottom).count(),
            3
        );
        assert!(bounds[2] > bounds[0]);
        assert!(bounds[3] > bounds[1]);

        for i in 0..cards.len() {
            for j in (i + 1)..cards.len() {
                let a = &cards[i];
                let b = &cards[j];
                let overlap_x = a.wx < b.wx + b.board_w && b.wx < a.wx + a.board_w;
                let overlap_y = a.wy < b.wy + b.board_h && b.wy < a.wy + a.board_h;
                assert!(!(overlap_x && overlap_y), "cards {i} and {j} overlap");
            }
        }
    }

    #[test]
    fn format_sheet_list_label_formats_empty_single_and_multi_part_sheets() {
        let make_pl = |id: &str, name: Option<&str>| PlacementOutput {
            entity_id: id.into(),
            id: id.into(),
            name: name.map(str::to_string),
            x: 0.0,
            y: 0.0,
            rotation_degrees: 0.0,
            base_rotation_degrees: None,
            width: 900.0,
            height: 2150.0,
            packed_width: 900.0,
            packed_height: 2150.0,
            area: 1_935_000.0,
            contour: vec![],
            holes: None,
            draw_layers: None,
            color: None,
            manual_cluster_macro: None,
            manual_cluster_children: None,
            logical_part_count: None,
            has_grain_label: None,
            grain_arrow_degrees: None,
            grain_locked: None,
            free_rotation: None,
            small_part: None,
            small_part_clearance: None,
            small_part_edge_protected: None,
            two_sided: Some(true),
        };

        let empty_sh = SheetOutput {
            index: 1,
            utilization: 0.0,
            used_percent: 0.0,
            placements: vec![],
        };
        assert_eq!(format_sheet_list_label(&empty_sh, 0), "Tấm 01 (0.0%)");

        let single_sh = SheetOutput {
            index: 2,
            utilization: 59.7,
            used_percent: 59.7,
            placements: vec![make_pl("d1", Some("Cánh Composite 2 Ô"))],
        };
        assert_eq!(
            format_sheet_list_label(&single_sh, 1),
            "Tấm 02 • Cánh Composite 2 Ô (59.7%)"
        );

        let multi_sh = SheetOutput {
            index: 0,
            utilization: 78.4,
            used_percent: 78.4,
            placements: vec![
                make_pl("d1", Some("Cánh A")),
                make_pl("d2", Some("Nẹp B")),
                make_pl("d3", Some("Nẹp C")),
            ],
        };
        assert_eq!(
            format_sheet_list_label(&multi_sh, 2),
            "Tấm 03 • Cánh A (+2) (78.4%)"
        );
    }

    #[test]
    fn ensure_plan_up_to_date_caches_both_top_and_bottom_and_switches_gcode() {
        let mut studio = StudioState::load_initial();
        let mut ng = NestingGcodeState::from_loaded(
            vec![CncProfile::default_composite_cnc()],
            0,
            String::new(),
        );
        ng.add_door_from_studio(&mut studio);
        let job = build_nesting_job(&ng.queue, &ng.nesting_cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_, _| {});
        assert!(res.ok);

        ng.result = Some(res);
        ng.plan_dirty = true;
        ng.ensure_plan_up_to_date();

        let tp = ng.cached_top_plan.as_ref().expect("top plan cached");
        let bp = ng.cached_bottom_plan.as_ref().expect("bottom plan cached");
        assert_eq!(tp.side, SheetSide::Top);
        assert_eq!(bp.side, SheetSide::Bottom);
        let top_nc = ng.cached_gcode.clone();
        assert!(!top_nc.is_empty());
        assert!(!top_nc.contains('(') && !top_nc.contains(')'));

        ng.selected_side = SheetSide::Bottom;
        ng.plan_dirty = true;
        ng.ensure_plan_up_to_date();
        assert_eq!(
            ng.cached_plan.as_ref().map(|p| p.side),
            Some(SheetSide::Bottom)
        );
        assert!(!ng.cached_gcode.is_empty());
        assert!(!ng.cached_gcode.contains('(') && !ng.cached_gcode.contains(')'));
        assert_ne!(ng.cached_gcode, top_nc);
    }

    #[test]
    fn sync_layer_jobs_discovers_all_sheets_and_preserves_overrides() {
        use mn_nesting_engine::types::{DrawLayerData, DrawPathData};

        let make_layer_pl = |id: &str, lname: &str, jtype: &str| PlacementOutput {
            entity_id: id.into(),
            id: id.into(),
            name: Some(id.into()),
            x: 10.0,
            y: 10.0,
            rotation_degrees: 0.0,
            base_rotation_degrees: Some(0.0),
            width: 800.0,
            height: 2000.0,
            packed_width: 800.0,
            packed_height: 2000.0,
            area: 1_600_000.0,
            contour: vec![[0.0, 0.0], [800.0, 0.0], [800.0, 2000.0], [0.0, 2000.0]],
            holes: None,
            draw_layers: Some(vec![DrawLayerData {
                name: Some(lname.into()),
                layer_name: Some(lname.into()),
                color: None,
                side: Some("both".into()),
                r#type: Some(jtype.into()),
                paths: Some(vec![DrawPathData {
                    points: vec![[50.0, 50.0], [50.0, 500.0]],
                    closed: Some(false),
                    surface_face: Some(false),
                    surface_face_id: None,
                    surface_loop_type: None,
                    geometry_kind: Some("line".into()),
                    _nesting_packed_local: Some(true),
                }]),
            }]),
            color: None,
            manual_cluster_macro: None,
            manual_cluster_children: None,
            logical_part_count: Some(1),
            has_grain_label: None,
            grain_arrow_degrees: None,
            grain_locked: Some(true),
            free_rotation: Some(false),
            small_part: Some(false),
            small_part_clearance: None,
            small_part_edge_protected: None,
            two_sided: Some(true),
        };

        let studio = StudioState::load_initial();
        let mut ng = NestingGcodeState::from_loaded(
            vec![CncProfile::default_composite_cnc()],
            0,
            String::new(),
        );
        ng.result = Some(ResultOutput {
            ok: true,
            layouts: vec![LayoutOutput {
                material: "Composite".into(),
                thickness: 42.0,
                board_width: 1220.0,
                board_height: 2440.0,
                edge_margin: 10.0,
                part_spacing: 5.0,
                cut_gap: Some(5.0),
                small_part_threshold: 0.0,
                small_part_clearance: 0.0,
                small_part_edge_zone: 0.0,
                merge_cut_paths: false,
                sheets: vec![
                    SheetOutput {
                        index: 1,
                        utilization: 55.0,
                        used_percent: 55.0,
                        placements: vec![make_layer_pl("d1", "MN_Sheet1Only_T1_s3", "center")],
                    },
                    SheetOutput {
                        index: 2,
                        utilization: 55.0,
                        used_percent: 55.0,
                        placements: vec![make_layer_pl("d2", "MN_Sheet2Only_T2_s6", "pocket")],
                    },
                ],
                compact_directions: vec!["left".into(), "bottom".into()],
                target_sheet_utilization: 0.0,
                waste_area: 0.0,
                compact_area: 0.0,
                last_sheet_compact_area: 0.0,
                front_load_score: 0.0,
                alignment_score: 0.0,
                compact_direction_score: 0.0,
                target_deficit_score: 0.0,
                comb_pair_placements: 0,
                staircase_pattern_placements: 0,
                priority_zone_fill_placements: 0,
                pocket_evacuated_sheets: 0,
                priority_zone_fill_area: 0.0,
                safety_certified: true,
                safety_version: 1,
            }],
            population_total: 1,
            message: "OK".into(),
            cancelled: false,
        });

        ng.selected_sheet_idx = 0;
        ng.sync_layer_jobs(&studio);
        assert!(ng.layer_jobs.iter().any(|j| j.layer_name == "MN_Sheet1Only_T1_s3"));
        assert!(ng.layer_jobs.iter().any(|j| j.layer_name == "MN_Sheet2Only_T2_s6"));
        let msq_job = ng
            .layer_jobs
            .iter()
            .find(|j| j.layer_name == MARK_SQUARE_LAYER_KEY)
            .expect("MN_Smarksquare discovered for 2-sided sheets");
        assert_eq!(msq_job.kind, OpKind::MarkSquare);

        let s2_job = ng
            .layer_jobs
            .iter_mut()
            .find(|j| j.layer_name == "MN_Sheet2Only_T2_s6")
            .unwrap();
        s2_job.depth_expr = "9".into();
        s2_job.depth_mm = 9.0;
        s2_job.skip = true;
        let msq_mut = ng
            .layer_jobs
            .iter_mut()
            .find(|j| j.layer_name == MARK_SQUARE_LAYER_KEY)
            .unwrap();
        msq_mut.depth_expr = "0".into();
        msq_mut.depth_mm = 0.0;
        msq_mut.through = false;

        // Switching to Sheet 2 and back to Sheet 1 must preserve both sheets' layers and overrides
        ng.selected_sheet_idx = 1;
        ng.sync_layer_jobs(&studio);
        ng.selected_sheet_idx = 0;
        ng.sync_layer_jobs(&studio);

        let s1 = ng
            .layer_jobs
            .iter()
            .find(|j| j.layer_name == "MN_Sheet1Only_T1_s3")
            .expect("sheet 1 layer kept");
        assert!(!s1.skip);
        let s2 = ng
            .layer_jobs
            .iter()
            .find(|j| j.layer_name == "MN_Sheet2Only_T2_s6")
            .expect("sheet 2 layer kept");
        assert!(s2.skip);
        assert!((s2.depth_mm - 9.0).abs() < 1e-6);
        let msq_kept = ng
            .layer_jobs
            .iter()
            .find(|j| j.layer_name == MARK_SQUARE_LAYER_KEY)
            .expect("MN_Smarksquare kept");
        assert_eq!(msq_kept.depth_expr, "0");
        assert!(!msq_kept.through);
    }

    #[test]
    fn layer_visible_on_side_and_op_kind_color_match_rules() {
        use mn_nesting_engine::types::DrawLayerData;

        let mk = |lname: &str, side: &str, jtype: &str| DrawLayerData {
            name: Some(lname.into()),
            layer_name: Some(lname.into()),
            color: None,
            side: Some(side.into()),
            r#type: Some(jtype.into()),
            paths: None,
        };
        let overrides: HashMap<&str, &LayerJobOverride> = HashMap::new();

        // Standard both-sided shallow cut -> visible on both TOP and BOTTOM
        let shallow_both = mk("MN_Center_T1_s3", "both", "center");
        assert!(layer_visible_on_side(&shallow_both, SheetSide::Top, 42.0, &overrides));
        assert!(layer_visible_on_side(&shallow_both, SheetSide::Bottom, 42.0, &overrides));

        // Through cut -> visible on TOP only, never BOTTOM
        let through_both = mk("MN_Trong_T1_spt", "both", "inside");
        assert!(layer_visible_on_side(&through_both, SheetSide::Top, 42.0, &overrides));
        assert!(!layer_visible_on_side(&through_both, SheetSide::Bottom, 42.0, &overrides));

        // Value = 0 -> hidden on both TOP and BOTTOM
        let zero_layer = mk("MN_Center_T1_s0", "both", "center");
        assert!(!layer_visible_on_side(&zero_layer, SheetSide::Top, 42.0, &overrides));
        assert!(!layer_visible_on_side(&zero_layer, SheetSide::Bottom, 42.0, &overrides));

        assert_eq!(op_kind_color(OpKind::Center), COLOR_CENTER);
        assert_eq!(op_kind_color(OpKind::Inside), COLOR_INSIDE);
        assert_eq!(op_kind_color(OpKind::Pocket), COLOR_POCKET);
        assert_eq!(op_kind_color(OpKind::Drill), COLOR_POCKET);
        assert_eq!(op_kind_color(OpKind::MarkSquare), Color32::from_rgb(239, 68, 68));
    }

    #[test]
    fn toggle_outer_and_mark_square_syncs_profile_layer_jobs_and_gcode() {
        let mut studio = StudioState::load_initial();
        let mut ng = NestingGcodeState::from_loaded(
            vec![CncProfile::default_composite_cnc()],
            0,
            String::new(),
        );
        ng.add_door_from_studio(&mut studio);
        let job = build_nesting_job(&ng.queue, &ng.nesting_cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_, _| {});
        assert!(res.ok);
        ng.result = Some(res);
        ng.sync_layer_jobs(&studio);
        ng.plan_dirty = true;
        ng.ensure_plan_up_to_date();

        assert!(ng.outer_and_mark_square_enabled());
        assert!(
            ng.cached_top_plan
                .as_ref()
                .expect("top")
                .operations
                .iter()
                .any(|o| matches!(o.kind, OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine))
        );
        assert!(
            ng.cached_bottom_plan
                .as_ref()
                .expect("bot")
                .operations
                .iter()
                .any(|o| o.kind == OpKind::MarkSquare)
        );

        ng.set_outer_and_mark_square_enabled(false);
        assert!(!ng.outer_and_mark_square_enabled());
        assert!(ng.active_profile().skip_outer_cut);
        for j in &ng.layer_jobs {
            if j.layer_name == OUTER_CUT_LAYER_KEY || j.layer_name == MARK_SQUARE_LAYER_KEY {
                assert!(j.skip, "{} should be skipped", j.layer_name);
            }
        }
        ng.selected_side = SheetSide::Top;
        ng.ensure_plan_up_to_date();
        assert!(
            !ng.cached_top_plan
                .as_ref()
                .expect("top")
                .operations
                .iter()
                .any(|o| matches!(o.kind, OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine))
        );
        assert!(!ng.cached_gcode.contains(OUTER_CUT_LAYER_KEY));

        ng.selected_side = SheetSide::Bottom;
        ng.plan_dirty = true;
        ng.ensure_plan_up_to_date();
        assert!(
            !ng.cached_bottom_plan
                .as_ref()
                .expect("bot")
                .operations
                .iter()
                .any(|o| o.kind == OpKind::MarkSquare)
        );
        assert!(!ng.cached_gcode.contains(MARK_SQUARE_LAYER_KEY));

        ng.set_outer_and_mark_square_enabled(true);
        assert!(ng.outer_and_mark_square_enabled());
        assert!(!ng.active_profile().skip_outer_cut);
        ng.selected_side = SheetSide::Top;
        ng.plan_dirty = true;
        ng.ensure_plan_up_to_date();
        assert!(
            ng.cached_top_plan
                .as_ref()
                .expect("top")
                .operations
                .iter()
                .any(|o| matches!(o.kind, OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine))
        );
        assert!(
            ng.cached_bottom_plan
                .as_ref()
                .expect("bot")
                .operations
                .iter()
                .any(|o| o.kind == OpKind::MarkSquare)
        );
    }

    fn parse_zip_entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut pos = 0usize;
        while pos + 4 <= bytes.len() {
            let sig = u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap());
            if sig != 0x0403_4b50 {
                break;
            }
            let flags = u16::from_le_bytes(bytes[pos + 6..pos + 8].try_into().unwrap());
            assert_ne!(flags & 0x0800, 0, "UTF-8 flag must be set");
            let method = u16::from_le_bytes(bytes[pos + 8..pos + 10].try_into().unwrap());
            assert_eq!(method, 0, "expected STORE method");
            let comp_size = u32::from_le_bytes(bytes[pos + 18..pos + 22].try_into().unwrap()) as usize;
            let name_len = u16::from_le_bytes(bytes[pos + 26..pos + 28].try_into().unwrap()) as usize;
            let extra_len = u16::from_le_bytes(bytes[pos + 28..pos + 30].try_into().unwrap()) as usize;
            let name_start = pos + 30;
            let data_start = name_start + name_len + extra_len;
            let data_end = data_start + comp_size;
            let name = String::from_utf8(bytes[name_start..name_start + name_len].to_vec())
                .expect("valid utf8 entry name");
            assert!(!name.contains('\\'), "zip path must use '/': {name}");
            assert!(
                seen.insert(name.to_ascii_lowercase()),
                "duplicate zip entry: {name}"
            );
            out.push((name, bytes[data_start..data_end].to_vec()));
            pos = data_end;
        }
        assert!(pos + 4 <= bytes.len());
        assert_eq!(
            u32::from_le_bytes(bytes[pos..pos + 4].try_into().unwrap()),
            0x0201_4b50,
            "expected Central Directory Header"
        );
        let eocd_pos = bytes.len() - 22;
        assert_eq!(
            u32::from_le_bytes(bytes[eocd_pos..eocd_pos + 4].try_into().unwrap()),
            0x0605_4b50,
            "expected End of Central Directory"
        );
        let entry_count = u16::from_le_bytes(bytes[eocd_pos + 10..eocd_pos + 12].try_into().unwrap()) as usize;
        assert_eq!(entry_count, out.len());
        out
    }

    #[test]
    fn export_zip_order_uses_catalog_door_codes_and_includes_qr_labels() {
        let tpls = mn_door_model::load_bundled_library().expect("load bundled library");
        let mut tpl_w1 = tpls.iter().find(|t| t.id == "tpl_w1").cloned().unwrap();
        tpl_w1.params.width = 688.0;
        tpl_w1.params.height = 2179.0;
        tpl_w1.params.frame_depth = 100.0;
        mn_door_model::apply_formulas_to_template(&mut tpl_w1);

        let mut tpl_f4 = tpls.iter().find(|t| t.id == "tpl_f4").cloned().unwrap();
        tpl_f4.params.width = 838.0;
        tpl_f4.params.height = 2179.0;
        tpl_f4.params.frame_depth = 122.0;
        mn_door_model::apply_formulas_to_template(&mut tpl_f4);

        let mut profile = CncProfile::default_composite_cnc();
        profile.nest_by_wing_size = true;

        let mut q1 = DoorQueueItem::from_template("door_1".into(), &tpl_w1, "Composite".into(), 2);
        q1.name = "W1-100-7502200".into();
        q1.order_code = "CH-2601".into();
        q1.unit_labels = (1..=2)
            .map(|seq| UnitQrLabel {
                unit_code: format!("CH-2601-D01-{seq:02}/02"),
                qr_url: format!("https://example.workers.dev/s/W1_{seq}"),
                order_code: "CH-2601".into(),
                customer_name: "Khách A".into(),
                door_code: "W1-100-7502200".into(),
                dims_text: "688×2179mm".into(),
                color_code: String::new(),
                open_dir: "Trái".into(),
                lock_type: "Khóa tròn".into(),
                sheet_no: 0,
            })
            .collect();

        let mut q2 = DoorQueueItem::from_template("door_2".into(), &tpl_f4, "W18".into(), 1);
        q2.name = "F4-122-9002200-W18".into();
        q2.order_code = "CH-2601".into();
        q2.unit_labels = vec![UnitQrLabel {
            unit_code: "CH-2601-D02-01/01".into(),
            qr_url: "https://example.workers.dev/s/F4_1".into(),
            order_code: "CH-2601".into(),
            customer_name: "Khách A".into(),
            door_code: "F4-122-9002200-W18".into(),
            dims_text: "838×2179mm".into(),
            color_code: "W18".into(),
            open_dir: "Phải".into(),
            lock_type: "Khóa gạt".into(),
            sheet_no: 0,
        }];

        let queue = vec![q1, q2];
        let cfg = NestingRunConfig::from_profile(&profile);
        let job = build_nesting_job(&queue, &cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_, _| {});
        assert!(res.ok);

        let bundle = build_gcode_export_zip(&queue, &res, &profile, &[]);
        assert_eq!(bundle.default_zip_name, "CH-2601.zip");
        assert_eq!(bundle.sheet_count, 3);
        assert_eq!(bundle.label_count, 3);

        let entries = parse_zip_entries(&bundle.zip_bytes);
        let names: HashSet<String> = entries.iter().map(|(n, _)| n.clone()).collect();
        for expected in [
            "Gcode/01_W1-100-7502200_T.nc",
            "Gcode/01_W1-100-7502200_B.nc",
            "Gcode/02_W1-100-7502200_T.nc",
            "Gcode/02_W1-100-7502200_B.nc",
            "Gcode/03_F4-122-9002200-W18_T.nc",
            "Gcode/03_F4-122-9002200-W18_B.nc",
            "In_Tem/Tem_QR_CH-2601_80x80.html",
        ] {
            assert!(names.contains(expected), "missing {expected} in {names:?}");
        }

        for (name, data) in &entries {
            if name.ends_with(".nc") {
                let text = String::from_utf8(data.clone()).unwrap();
                assert!(!text.contains('(') && !text.contains(')'), "comment found in {name}");
            }
        }
        let html = String::from_utf8(
            entries
                .iter()
                .find(|(n, _)| n == "In_Tem/Tem_QR_CH-2601_80x80.html")
                .unwrap()
                .1
                .clone(),
        )
        .unwrap();
        assert!(html.contains("MnQrSvg"));
        assert!(html.contains("CH-2601-D01-01/02"));
        assert!(html.contains("CH-2601-D01-02/02"));
        assert!(html.contains("CH-2601-D02-01/01"));
    }

    #[test]
    fn export_zip_free_studio_builds_catalog_code_and_respects_value_zero() {
        let tpls = mn_door_model::load_bundled_library().expect("load bundled library");
        let mut tpl = tpls.iter().find(|t| t.id == "tpl_w1").cloned().unwrap();
        tpl.name = "W1 - Cửa phẳng".into();
        tpl.params.frame_depth = 100.0;
        let (dw, dh) = tpl.params.opening_deductions();
        tpl.params.width = 750.0 - dw;
        tpl.params.height = 2200.0 - dh;
        mn_door_model::apply_formulas_to_template(&mut tpl);

        let mut profile = CncProfile::default_composite_cnc();
        profile.nest_by_wing_size = true;

        // Case A: valid frame_depth=100, material="Composite" must NOT append "-COMPOSITE"
        let queue_ok = vec![DoorQueueItem::from_template(
            "door_1".into(),
            &tpl,
            "Composite".into(),
            1,
        )];
        let cfg = NestingRunConfig::from_profile(&profile);
        let cancel = AtomicBool::new(false);
        let res_ok = run_nesting_job(&build_nesting_job(&queue_ok, &cfg), &cancel, |_, _| {});
        let bundle_ok = build_gcode_export_zip(&queue_ok, &res_ok, &profile, &[]);
        assert_eq!(bundle_ok.default_zip_name, "W1-100-7502200.zip");
        let entries_ok = parse_zip_entries(&bundle_ok.zip_bytes);
        assert!(entries_ok.iter().any(|(n, _)| n == "Gcode/01_W1-100-7502200_T.nc"));
        assert!(entries_ok.iter().any(|(n, _)| n == "Gcode/01_W1-100-7502200_B.nc"));
        assert!(entries_ok.iter().any(|(n, _)| n == "In_Tem/Tem_QR_W1-100-7502200_80x80.html"));
        assert!(!entries_ok.iter().any(|(n, _)| n.to_ascii_uppercase().contains("COMPOSITE")));

        // Case B: Value = 0 (frame_depth = 0.0) must NOT fabricate "-100-"
        let mut tpl_zero = tpl.clone();
        tpl_zero.params.frame_depth = 0.0;
        let queue_zero = vec![DoorQueueItem::from_template(
            "door_1".into(),
            &tpl_zero,
            "Composite".into(),
            1,
        )];
        let res_zero = run_nesting_job(&build_nesting_job(&queue_zero, &cfg), &cancel, |_, _| {});
        let bundle_zero = build_gcode_export_zip(&queue_zero, &res_zero, &profile, &[]);
        let entries_zero = parse_zip_entries(&bundle_zero.zip_bytes);
        assert!(entries_zero.iter().any(|(n, _)| n.starts_with("Gcode/") && n.ends_with(".nc")));
        assert!(entries_zero.iter().any(|(n, _)| n.starts_with("In_Tem/") && n.ends_with(".html")));
        assert!(!entries_zero.iter().any(|(n, _)| n.contains("W1-100-")));
    }

    #[test]
    fn placement_queue_ref_exact_match_prevents_door1_door10_collision() {
        assert_eq!(parse_placement_queue_ref("door_10_p1"), Some(("door_10", 1)));
        assert_eq!(parse_placement_queue_ref("door_1_p2"), Some(("door_1", 2)));
        assert_eq!(parse_placement_queue_ref("bad_id"), None);

        let mut tpl = mn_door_model::load_bundled_library()
            .unwrap()
            .into_iter()
            .find(|t| t.id == "tpl_w1")
            .unwrap();
        mn_door_model::apply_formulas_to_template(&mut tpl);
        let q1 = DoorQueueItem::from_template("door_1".into(), &tpl, "Composite".into(), 1);
        let q10 = DoorQueueItem::from_template("door_10".into(), &tpl, "Composite".into(), 1);
        let queue = vec![q1, q10];
        let map: HashMap<&str, &DoorQueueItem> =
            queue.iter().map(|qi| (qi.id.as_str(), qi)).collect();

        let pl = PlacementOutput {
            entity_id: "door_10_p1".into(),
            id: "door_10_p1".into(),
            name: None,
            x: 0.0,
            y: 0.0,
            rotation_degrees: 0.0,
            base_rotation_degrees: None,
            width: 800.0,
            height: 2000.0,
            packed_width: 800.0,
            packed_height: 2000.0,
            area: 1_600_000.0,
            contour: vec![],
            holes: None,
            draw_layers: None,
            color: None,
            manual_cluster_macro: None,
            manual_cluster_children: None,
            logical_part_count: None,
            has_grain_label: None,
            grain_arrow_degrees: None,
            grain_locked: None,
            free_rotation: None,
            small_part: None,
            small_part_clearance: None,
            small_part_edge_protected: None,
            two_sided: Some(true),
        };
        let matched = lookup_placement_queue(&pl, &map).expect("must match door_10");
        assert_eq!(matched.0.id, "door_10");
        assert_eq!(matched.1, 1);
    }

    #[test]
    fn export_zip_normalizes_legacy_code_and_vietnamese_title_to_catalog_code() {
        let tpls = mn_door_model::load_bundled_library().expect("load bundled library");
        let mut tpl_w1 = tpls.iter().find(|t| t.id == "tpl_w1").cloned().unwrap();
        tpl_w1.params.frame_depth = 100.0;
        let (dw1, dh1) = tpl_w1.params.opening_deductions();
        tpl_w1.params.width = 750.0 - dw1;
        tpl_w1.params.height = 2200.0 - dh1;
        mn_door_model::apply_formulas_to_template(&mut tpl_w1);

        let mut tpl_f4 = tpls.iter().find(|t| t.id == "tpl_f4").cloned().unwrap();
        tpl_f4.params.frame_depth = 100.0;
        let (dw2, dh2) = tpl_f4.params.opening_deductions();
        tpl_f4.params.width = 900.0 - dw2;
        tpl_f4.params.height = 2200.0 - dh2;
        mn_door_model::apply_formulas_to_template(&mut tpl_f4);

        let mut profile = CncProfile::default_composite_cnc();
        profile.nest_by_wing_size = true;

        let mut q1 = DoorQueueItem::from_template("door_1".into(), &tpl_w1, "Composite".into(), 3);
        q1.name = "CH-PHANG-02".into();
        q1.order_code = "CH-2602".into();
        q1.unit_labels = (1..=3)
            .map(|seq| UnitQrLabel {
                unit_code: format!("CH-2602-D01-{seq:02}/03"),
                qr_url: format!("https://example.workers.dev/s/LEG_{seq}"),
                order_code: "CH-2602".into(),
                customer_name: "Khách B".into(),
                door_code: "CH-PHANG-02".into(),
                dims_text: "750×2200mm".into(),
                color_code: "W18".into(),
                open_dir: "Trái".into(),
                lock_type: "Khóa tròn".into(),
                sheet_no: 0,
            })
            .collect();

        let mut q2 = DoorQueueItem::from_template(
            "door_2".into(),
            &tpl_f4,
            "CH06 - W18 · Khổ 840".into(),
            3,
        );
        q2.name = "Cửa phẳng hút huỳnh (Huỳnh cổ điển 6 ô)".into();
        q2.order_code = "CH-2602".into();
        q2.unit_labels = (1..=3)
            .map(|seq| UnitQrLabel {
                unit_code: format!("CH-2602-D02-{seq:02}/03"),
                qr_url: format!("https://example.workers.dev/s/F4_{seq}"),
                order_code: "CH-2602".into(),
                customer_name: "Khách B".into(),
                door_code: "Cửa phẳng hút huỳnh (Huỳnh cổ điển 6 ô)".into(),
                dims_text: "900×2200mm".into(),
                color_code: String::new(),
                open_dir: "Phải".into(),
                lock_type: "Khóa gạt".into(),
                sheet_no: 0,
            })
            .collect();

        let queue = vec![q1, q2];
        let cfg = NestingRunConfig::from_profile(&profile);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&build_nesting_job(&queue, &cfg), &cancel, |_, _| {});
        assert!(res.ok);

        let bundle = build_gcode_export_zip(&queue, &res, &profile, &[]);
        let entries = parse_zip_entries(&bundle.zip_bytes);
        let names: HashSet<String> = entries.iter().map(|(n, _)| n.clone()).collect();
        // `BTreeMap` orders "CH06 - W18 · Khổ 840" (F4) before "Composite" (W1)
        for seq in 1..=3 {
            let f_top = format!("Gcode/{seq:02}_F4-100-9002200-W18_T.nc");
            let f_bot = format!("Gcode/{seq:02}_F4-100-9002200-W18_B.nc");
            let w_seq = seq + 3;
            let w_top = format!("Gcode/{w_seq:02}_W1-100-7502200-W18_T.nc");
            let w_bot = format!("Gcode/{w_seq:02}_W1-100-7502200-W18_B.nc");
            assert!(names.contains(&f_top), "missing {f_top} in {names:?}");
            assert!(names.contains(&f_bot), "missing {f_bot} in {names:?}");
            assert!(names.contains(&w_top), "missing {w_top} in {names:?}");
            assert!(names.contains(&w_bot), "missing {w_bot} in {names:?}");
        }
        assert!(
            !names.iter().any(|n| n.contains("CH-PHANG-02")),
            "legacy code leaked into zip: {names:?}"
        );
        assert!(
            !names.iter().any(|n| n.contains("Cửa phẳng")),
            "Vietnamese title leaked into zip: {names:?}"
        );
    }

    #[test]
    fn nc_filename_stt_padding_multipart_single_side_and_ui_sync() {
        let make_pl = |id: &str| PlacementOutput {
            entity_id: id.into(),
            id: id.into(),
            name: None,
            x: 0.0,
            y: 0.0,
            rotation_degrees: 0.0,
            base_rotation_degrees: None,
            width: 800.0,
            height: 2000.0,
            packed_width: 800.0,
            packed_height: 2000.0,
            area: 1_600_000.0,
            contour: vec![],
            holes: None,
            draw_layers: None,
            color: None,
            manual_cluster_macro: None,
            manual_cluster_children: None,
            logical_part_count: None,
            has_grain_label: None,
            grain_arrow_degrees: None,
            grain_locked: None,
            free_rotation: None,
            small_part: None,
            small_part_clearance: None,
            small_part_edge_protected: None,
            two_sided: Some(false),
        };

        let tpls = mn_door_model::load_bundled_library().expect("load bundled library");
        let mut tpl_w1 = tpls.iter().find(|t| t.id == "tpl_w1").cloned().unwrap();
        tpl_w1.params.frame_depth = 100.0;
        let (dw1, dh1) = tpl_w1.params.opening_deductions();
        tpl_w1.params.width = 750.0 - dw1;
        tpl_w1.params.height = 2200.0 - dh1;
        mn_door_model::apply_formulas_to_template(&mut tpl_w1);

        let mut tpl_f4 = tpls.iter().find(|t| t.id == "tpl_f4").cloned().unwrap();
        tpl_f4.params.frame_depth = 100.0;
        let (dw2, dh2) = tpl_f4.params.opening_deductions();
        tpl_f4.params.width = 900.0 - dw2;
        tpl_f4.params.height = 2200.0 - dh2;
        mn_door_model::apply_formulas_to_template(&mut tpl_f4);

        let q1 = DoorQueueItem::from_template("door_1".into(), &tpl_w1, "Composite".into(), 2);
        let q2 = DoorQueueItem::from_template("door_2".into(), &tpl_f4, "W18".into(), 1);
        let queue = vec![q1, q2];
        let qmap: HashMap<&str, &DoorQueueItem> =
            queue.iter().map(|qi| (qi.id.as_str(), qi)).collect();

        // Dynamic padding when total_sheets >= 100
        let single_sh = SheetOutput {
            index: 1,
            utilization: 50.0,
            used_percent: 50.0,
            placements: vec![make_pl("door_1_p1")],
        };
        let (s1, e1) = resolve_sheet_nc_base_stem(&single_sh, &qmap, "001-Composite_BOTTOM.nc", 1, 105);
        assert_eq!(format_sheet_nc_filename(&s1, SheetSide::Top, &e1), "001_W1-100-7502200_T.nc");
        let (s100, e100) = resolve_sheet_nc_base_stem(&single_sh, &qmap, "100-Composite.nc", 100, 105);
        assert_eq!(format_sheet_nc_filename(&s100, SheetSide::Bottom, &e100), "100_W1-100-7502200_B.nc");

        // Fallback strips _BOTTOM so we never emit _BOTTOM_B
        let empty_sh = SheetOutput {
            index: 1,
            utilization: 0.0,
            used_percent: 0.0,
            placements: vec![],
        };
        let (sf, ef) = resolve_sheet_nc_base_stem(&empty_sh, &qmap, "001-Composite_BOTTOM.nc", 1, 1);
        assert_eq!(format_sheet_nc_filename(&sf, SheetSide::Bottom, &ef), "01_001-Composite_B.nc");

        // Multi-part sheet: no `01_S01_` duplication
        let same_multi = SheetOutput {
            index: 1,
            utilization: 80.0,
            used_percent: 80.0,
            placements: vec![make_pl("door_1_p1"), make_pl("door_1_p2")],
        };
        let (sm1, em1) = resolve_sheet_nc_base_stem(&same_multi, &qmap, "001.nc", 1, 2);
        assert_eq!(format_sheet_nc_filename(&sm1, SheetSide::Top, &em1), "01_W1-100-7502200_x2_T.nc");

        let mixed_multi = SheetOutput {
            index: 2,
            utilization: 80.0,
            used_percent: 80.0,
            placements: vec![make_pl("door_1_p1"), make_pl("door_2_p1")],
        };
        let (sm2, em2) = resolve_sheet_nc_base_stem(&mixed_multi, &qmap, "002.nc", 2, 2);
        let mixed_name = format_sheet_nc_filename(&sm2, SheetSide::Top, &em2);
        assert_eq!(mixed_name, "02_W1-100-7502200_F4-100-9002200-W18_T.nc");
        assert!(!mixed_name.contains("S02_"));

        // Single-sided door ZIP only emits _T.nc (no _B.nc)
        let mut q_one = DoorQueueItem::from_template("door_1".into(), &tpl_w1, "Composite".into(), 1);
        q_one.two_sided = false;
        let mut profile = CncProfile::default_composite_cnc();
        profile.nest_by_wing_size = true;
        let cfg = NestingRunConfig::from_profile(&profile);
        let cancel = AtomicBool::new(false);
        let mut res_one = run_nesting_job(&build_nesting_job(&[q_one.clone()], &cfg), &cancel, |_, _| {});
        for p in &mut res_one.layouts[0].sheets[0].placements {
            p.two_sided = Some(false);
            if let Some(layers) = p.draw_layers.as_mut() {
                for l in layers {
                    l.side = Some("top".into());
                }
            }
        }
        let bundle_one = build_gcode_export_zip(&[q_one.clone()], &res_one, &profile, &[]);
        let names_one: HashSet<String> = parse_zip_entries(&bundle_one.zip_bytes)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert!(names_one.contains("Gcode/01_W1-100-7502200_T.nc"));
        assert!(!names_one.contains("Gcode/01_W1-100-7502200_B.nc"));

        // UI helper matches ZIP 1:1 for both TOP and BOTTOM
        let mut ng = NestingGcodeState::from_loaded(vec![profile.clone()], 0, String::new());
        ng.queue = vec![DoorQueueItem::from_template("door_1".into(), &tpl_w1, "Composite".into(), 1)];
        let res_two = run_nesting_job(&build_nesting_job(&ng.queue, &cfg), &cancel, |_, _| {});
        ng.result = Some(res_two);
        ng.selected_side = SheetSide::Top;
        ng.plan_dirty = true;
        ng.ensure_plan_up_to_date();
        let top_fname = ng.current_sheet_nc_filename(ng.cached_plan.as_ref().unwrap());
        assert_eq!(top_fname, "01_W1-100-7502200_T.nc");

        ng.selected_side = SheetSide::Bottom;
        ng.plan_dirty = true;
        ng.ensure_plan_up_to_date();
        let bot_fname = ng.current_sheet_nc_filename(ng.cached_plan.as_ref().unwrap());
        assert_eq!(bot_fname, "01_W1-100-7502200_B.nc");
    }

    #[test]
    fn sync_layer_jobs_restores_saved_profile_overrides_and_marks_dirty() {
        let studio = StudioState::load_initial();
        let mut ng = NestingGcodeState::from_loaded(
            vec![CncProfile::default_composite_cnc()],
            0,
            String::new(),
        );
        ng.sync_layer_jobs(&studio);
        assert!(!ng.layer_jobs.is_empty());

        let first_name = ng.layer_jobs[0].layer_name.clone();
        ng.layer_jobs[0].tool_number = "T2".into();
        ng.layer_jobs[0].depth_mm = 0.0;
        ng.layer_jobs[0].priority_first = true;
        ng.layer_jobs[0].corner_sweep = true;
        ng.sync_layer_jobs_to_active_profile();
        ng.set_outer_and_mark_square_enabled(false);
        assert!(ng.settings_dirty);

        // Simulate restart with fresh state loaded from persisted profiles.
        let persisted = ng.profiles.clone();
        let mut reloaded = NestingGcodeState::from_loaded(persisted, 0, String::new());
        reloaded.sync_layer_jobs(&studio);

        let restored = reloaded
            .layer_jobs
            .iter()
            .find(|j| j.layer_name == first_name)
            .expect("restored layer job");
        assert_eq!(restored.tool_number, "T2");
        assert_eq!(restored.depth_mm, 0.0);
        assert!(restored.priority_first);
        assert!(restored.corner_sweep);
        assert!(reloaded.active_profile().skip_outer_cut);
        assert!(!reloaded.outer_and_mark_square_enabled());
    }
}
