//! Unified persistence for OS window geometry and resizable panel/modal sizes.

#![forbid(unsafe_code)]

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const DEFAULT_WIN_W: f32 = 1360.0;
pub const DEFAULT_WIN_H: f32 = 820.0;
pub const MIN_WIN_W: f32 = 1024.0;
pub const MIN_WIN_H: f32 = 680.0;
pub const MAX_WIN_W: f32 = 7680.0;
pub const MAX_WIN_H: f32 = 4320.0;
pub const WINDOW_POS_ABS_LIMIT: f32 = 16000.0;

pub const ORDERS_LEFT_DEFAULT_W: f32 = 235.0;
pub const ORDERS_LEFT_MIN_W: f32 = 180.0;
pub const ORDERS_LEFT_MAX_W: f32 = 520.0;

pub const WORKFLOW_LEFT_MIN_W: f32 = 245.0;
pub const WORKFLOW_LEFT_MAX_W: f32 = 520.0;
pub const WORKFLOW_RIGHT_MIN_W: f32 = 270.0;
pub const WORKFLOW_RIGHT_MAX_W: f32 = 560.0;
pub const WORKFLOW_MODAL_MIN_W: f32 = 420.0;
pub const WORKFLOW_MODAL_MAX_W: f32 = 1400.0;
pub const WORKFLOW_MODAL_MIN_H: f32 = 260.0;
pub const WORKFLOW_MODAL_MAX_H: f32 = 1000.0;

pub const PROD_LEFT_MIN_W: f32 = 245.0;
pub const PROD_LEFT_MAX_W: f32 = 560.0;
pub const PROD_RIGHT_MIN_W: f32 = 275.0;
pub const PROD_RIGHT_MAX_W: f32 = 620.0;

pub const NEST_LEFT_MIN_W: f32 = 250.0;
pub const NEST_LEFT_MAX_W: f32 = 560.0;
pub const NEST_RIGHT_MIN_W: f32 = 280.0;
pub const NEST_RIGHT_MAX_W: f32 = 720.0;
pub const NEST_BOTTOM_MIN_H: f32 = 140.0;
pub const NEST_BOTTOM_MAX_H: f32 = 520.0;

const STARTUP_SETTLE_FRAMES: u32 = 6;
const STARTUP_SETTLE_MS: u64 = 350;
const SAVE_DEBOUNCE_MS: u64 = 300;
const DIM_EPSILON: f32 = 0.5;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiLayout {
    pub window_width: f32,
    pub window_height: f32,
    pub window_pos_x: Option<f32>,
    pub window_pos_y: Option<f32>,
    pub window_maximized: bool,
    pub orders_left_width: f32,
    pub orders_left_collapsed: bool,
    pub workflow_left_width: Option<f32>,
    pub workflow_right_width: Option<f32>,
    pub workflow_modal_size: Option<[f32; 2]>,
    pub production_left_width: Option<f32>,
    pub production_right_width: Option<f32>,
    pub nesting_left_width: Option<f32>,
    pub nesting_right_width: Option<f32>,
    pub nesting_bottom_height: Option<f32>,
    pub nesting_bottom_collapsed: bool,
}

impl Default for UiLayout {
    fn default() -> Self {
        Self {
            window_width: DEFAULT_WIN_W,
            window_height: DEFAULT_WIN_H,
            window_pos_x: None,
            window_pos_y: None,
            window_maximized: false,
            orders_left_width: ORDERS_LEFT_DEFAULT_W,
            orders_left_collapsed: false,
            workflow_left_width: None,
            workflow_right_width: None,
            workflow_modal_size: None,
            production_left_width: None,
            production_right_width: None,
            nesting_left_width: None,
            nesting_right_width: None,
            nesting_bottom_height: None,
            nesting_bottom_collapsed: false,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(default)]
struct LegacyOrdersLayout {
    left_pane_width: f32,
    left_pane_collapsed: bool,
}

impl Default for LegacyOrdersLayout {
    fn default() -> Self {
        Self {
            left_pane_width: ORDERS_LEFT_DEFAULT_W,
            left_pane_collapsed: false,
        }
    }
}

fn clamp_required(val: f32, default: f32, min: f32, max: f32) -> f32 {
    if val.is_finite() {
        val.clamp(min, max)
    } else {
        default
    }
}

fn clamp_opt(val: Option<f32>, min: f32, max: f32) -> Option<f32> {
    val.filter(|v| v.is_finite()).map(|v| v.clamp(min, max))
}

fn valid_pos_coord(v: f32) -> bool {
    v.is_finite() && v.abs() <= WINDOW_POS_ABS_LIMIT
}

impl UiLayout {
    pub fn clamped(self) -> Self {
        let (window_pos_x, window_pos_y) = match (self.window_pos_x, self.window_pos_y) {
            (Some(x), Some(y)) if valid_pos_coord(x) && valid_pos_coord(y) => (Some(x), Some(y)),
            _ => (None, None),
        };
        let workflow_modal_size = match self.workflow_modal_size {
            Some([w, h]) if w.is_finite() && h.is_finite() => Some([
                w.clamp(WORKFLOW_MODAL_MIN_W, WORKFLOW_MODAL_MAX_W),
                h.clamp(WORKFLOW_MODAL_MIN_H, WORKFLOW_MODAL_MAX_H),
            ]),
            _ => None,
        };

        Self {
            window_width: clamp_required(self.window_width, DEFAULT_WIN_W, MIN_WIN_W, MAX_WIN_W),
            window_height: clamp_required(self.window_height, DEFAULT_WIN_H, MIN_WIN_H, MAX_WIN_H),
            window_pos_x,
            window_pos_y,
            window_maximized: self.window_maximized,
            orders_left_width: clamp_required(
                self.orders_left_width,
                ORDERS_LEFT_DEFAULT_W,
                ORDERS_LEFT_MIN_W,
                ORDERS_LEFT_MAX_W,
            ),
            orders_left_collapsed: self.orders_left_collapsed,
            workflow_left_width: clamp_opt(
                self.workflow_left_width,
                WORKFLOW_LEFT_MIN_W,
                WORKFLOW_LEFT_MAX_W,
            ),
            workflow_right_width: clamp_opt(
                self.workflow_right_width,
                WORKFLOW_RIGHT_MIN_W,
                WORKFLOW_RIGHT_MAX_W,
            ),
            workflow_modal_size,
            production_left_width: clamp_opt(
                self.production_left_width,
                PROD_LEFT_MIN_W,
                PROD_LEFT_MAX_W,
            ),
            production_right_width: clamp_opt(
                self.production_right_width,
                PROD_RIGHT_MIN_W,
                PROD_RIGHT_MAX_W,
            ),
            nesting_left_width: clamp_opt(
                self.nesting_left_width,
                NEST_LEFT_MIN_W,
                NEST_LEFT_MAX_W,
            ),
            nesting_right_width: clamp_opt(
                self.nesting_right_width,
                NEST_RIGHT_MIN_W,
                NEST_RIGHT_MAX_W,
            ),
            nesting_bottom_height: clamp_opt(
                self.nesting_bottom_height,
                NEST_BOTTOM_MIN_H,
                NEST_BOTTOM_MAX_H,
            ),
            nesting_bottom_collapsed: self.nesting_bottom_collapsed,
        }
    }

    pub fn apply_to_viewport(&self, mut viewport: egui::ViewportBuilder) -> egui::ViewportBuilder {
        viewport = viewport
            .with_inner_size([self.window_width, self.window_height])
            .with_min_inner_size([MIN_WIN_W, MIN_WIN_H]);
        if let (Some(x), Some(y)) = (self.window_pos_x, self.window_pos_y) {
            viewport = viewport.with_position([x, y]);
        }
        if self.window_maximized {
            viewport = viewport.with_maximized(true);
        }
        viewport
    }

    pub fn load() -> Self {
        let dir = ui_layout_dir();
        load_from_paths(
            &dir.join("ui_layout.json"),
            &dir.join("orders_panel_layout.json"),
        )
    }

    pub fn save(&self) {
        save_to_path(&ui_layout_path(), self);
    }
}

pub fn ui_layout_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("ChinHuei_Door_Studio");
    }
    PathBuf::from(r"C:\Users\Public\ChinHuei_Door_Studio")
}

pub fn ui_layout_path() -> PathBuf {
    ui_layout_dir().join("ui_layout.json")
}

pub fn load_from_paths(primary: &Path, legacy_orders: &Path) -> UiLayout {
    if let Ok(raw) = fs::read_to_string(primary)
        && let Ok(parsed) = serde_json::from_str::<UiLayout>(&raw)
    {
        return parsed.clamped();
    }

    let mut layout = UiLayout::default();
    if let Ok(raw) = fs::read_to_string(legacy_orders)
        && let Ok(legacy) = serde_json::from_str::<LegacyOrdersLayout>(&raw)
    {
        layout.orders_left_width = legacy.left_pane_width;
        layout.orders_left_collapsed = legacy.left_pane_collapsed;
    }
    layout.clamped()
}

pub fn save_to_path(path: &Path, layout: &UiLayout) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let normalized = layout.clone().clamped();
    let Ok(json) = serde_json::to_string_pretty(&normalized) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &json).is_ok() {
        if fs::rename(&tmp, path).is_err() {
            let _ = fs::write(path, &json);
            let _ = fs::remove_file(&tmp);
        }
    } else {
        let _ = fs::write(path, &json);
    }
}

pub struct UiLayoutManager {
    pub data: UiLayout,
    dirty: bool,
    last_change: Instant,
    started_at: Instant,
    frames_seen: u32,
}

impl UiLayoutManager {
    pub fn new(initial: UiLayout) -> Self {
        let now = Instant::now();
        Self {
            data: initial.clamped(),
            dirty: false,
            last_change: now,
            started_at: now,
            frames_seen: 0,
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.last_change = Instant::now();
    }

    fn update_opt_dim(slot: &mut Option<f32>, raw: f32, min: f32, max: f32) -> bool {
        if !raw.is_finite() {
            return false;
        }
        let clamped = raw.clamp(min, max);
        if slot.is_none_or(|prev| (prev - clamped).abs() >= DIM_EPSILON) {
            *slot = Some(clamped);
            true
        } else {
            false
        }
    }

    pub fn apply_viewport_snapshot(
        &mut self,
        inner_size: Option<[f32; 2]>,
        outer_pos: Option<[f32; 2]>,
        maximized: Option<bool>,
        minimized: Option<bool>,
    ) {
        if minimized == Some(true) {
            return;
        }

        if let Some(max_flag) = maximized
            && self.data.window_maximized != max_flag
        {
            self.data.window_maximized = max_flag;
            self.mark_dirty();
        }

        if !self.data.window_maximized {
            if let Some([w, h]) = inner_size
                && w.is_finite()
                && h.is_finite()
                && w >= MIN_WIN_W
                && h >= MIN_WIN_H
            {
                let cw = w.clamp(MIN_WIN_W, MAX_WIN_W);
                let ch = h.clamp(MIN_WIN_H, MAX_WIN_H);
                if (cw - self.data.window_width).abs() >= DIM_EPSILON
                    || (ch - self.data.window_height).abs() >= DIM_EPSILON
                {
                    self.data.window_width = cw;
                    self.data.window_height = ch;
                    self.mark_dirty();
                }
            }

            if let Some([x, y]) = outer_pos
                && valid_pos_coord(x)
                && valid_pos_coord(y)
            {
                let pos_changed = self.data.window_pos_x.is_none_or(|px| (px - x).abs() >= DIM_EPSILON)
                    || self.data.window_pos_y.is_none_or(|py| (py - y).abs() >= DIM_EPSILON);
                if pos_changed {
                    self.data.window_pos_x = Some(x);
                    self.data.window_pos_y = Some(y);
                    self.mark_dirty();
                }
            }
        }
    }

    pub fn sync_viewport(&mut self, ctx: &egui::Context) {
        self.frames_seen = self.frames_seen.saturating_add(1);
        let vp = ctx.input(|i| i.viewport().clone());

        if self.frames_seen >= STARTUP_SETTLE_FRAMES
            && self.started_at.elapsed() >= Duration::from_millis(STARTUP_SETTLE_MS)
        {
            let inner_size = vp.inner_rect.map(|r| [r.width(), r.height()]);
            let outer_pos = vp.outer_rect.map(|r| [r.min.x, r.min.y]);
            self.apply_viewport_snapshot(inner_size, outer_pos, vp.maximized, vp.minimized);
        }

        if vp.close_requested() {
            self.flush_if_dirty();
        }
    }

    pub fn set_orders_left(&mut self, width: f32, collapsed: bool) {
        let mut changed = false;
        if width.is_finite() {
            let cw = width.clamp(ORDERS_LEFT_MIN_W, ORDERS_LEFT_MAX_W);
            if (self.data.orders_left_width - cw).abs() >= DIM_EPSILON {
                self.data.orders_left_width = cw;
                changed = true;
            }
        }
        if self.data.orders_left_collapsed != collapsed {
            self.data.orders_left_collapsed = collapsed;
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
    }

    pub fn set_production_left_width(&mut self, width: f32) {
        if Self::update_opt_dim(
            &mut self.data.production_left_width,
            width,
            PROD_LEFT_MIN_W,
            PROD_LEFT_MAX_W,
        ) {
            self.mark_dirty();
        }
    }

    pub fn set_production_right_width(&mut self, width: f32) {
        if Self::update_opt_dim(
            &mut self.data.production_right_width,
            width,
            PROD_RIGHT_MIN_W,
            PROD_RIGHT_MAX_W,
        ) {
            self.mark_dirty();
        }
    }

    pub fn set_workflow_left_width(&mut self, width: f32) {
        if Self::update_opt_dim(
            &mut self.data.workflow_left_width,
            width,
            WORKFLOW_LEFT_MIN_W,
            WORKFLOW_LEFT_MAX_W,
        ) {
            self.mark_dirty();
        }
    }

    pub fn set_workflow_right_width(&mut self, width: f32) {
        if Self::update_opt_dim(
            &mut self.data.workflow_right_width,
            width,
            WORKFLOW_RIGHT_MIN_W,
            WORKFLOW_RIGHT_MAX_W,
        ) {
            self.mark_dirty();
        }
    }

    pub fn set_workflow_modal_size(&mut self, size: [f32; 2]) {
        if !size[0].is_finite() || !size[1].is_finite() {
            return;
        }
        let next = [
            size[0].clamp(WORKFLOW_MODAL_MIN_W, WORKFLOW_MODAL_MAX_W),
            size[1].clamp(WORKFLOW_MODAL_MIN_H, WORKFLOW_MODAL_MAX_H),
        ];
        let changed = self.data.workflow_modal_size.is_none_or(|prev| {
            (prev[0] - next[0]).abs() >= DIM_EPSILON || (prev[1] - next[1]).abs() >= DIM_EPSILON
        });
        if changed {
            self.data.workflow_modal_size = Some(next);
            self.mark_dirty();
        }
    }

    pub fn set_nesting_left_width(&mut self, width: f32) {
        if Self::update_opt_dim(
            &mut self.data.nesting_left_width,
            width,
            NEST_LEFT_MIN_W,
            NEST_LEFT_MAX_W,
        ) {
            self.mark_dirty();
        }
    }

    pub fn set_nesting_right_width(&mut self, width: f32) {
        if Self::update_opt_dim(
            &mut self.data.nesting_right_width,
            width,
            NEST_RIGHT_MIN_W,
            NEST_RIGHT_MAX_W,
        ) {
            self.mark_dirty();
        }
    }

    pub fn set_nesting_bottom_height(&mut self, height: f32) {
        if Self::update_opt_dim(
            &mut self.data.nesting_bottom_height,
            height,
            NEST_BOTTOM_MIN_H,
            NEST_BOTTOM_MAX_H,
        ) {
            self.mark_dirty();
        }
    }

    pub fn set_nesting_bottom_collapsed(&mut self, collapsed: bool) {
        if self.data.nesting_bottom_collapsed != collapsed {
            self.data.nesting_bottom_collapsed = collapsed;
            self.mark_dirty();
        }
    }

    pub fn flush_if_ready(&mut self, ctx: &egui::Context) {
        if self.dirty
            && !ctx.input(|i| i.pointer.any_down())
            && self.last_change.elapsed() >= Duration::from_millis(SAVE_DEBOUNCE_MS)
        {
            self.data.save();
            self.dirty = false;
        }
    }

    pub fn flush_if_dirty(&mut self) {
        if self.dirty {
            self.data.save();
            self.dirty = false;
        }
    }
}

/// Renders resizable panel contents inside a child `Ui` bounded and clipped to
/// the panel's allocated rect so overflowing inner widgets (`TextEdit`,
/// `ScrollArea`, badges) can never expand `egui::Panel`'s stored size
/// frame-by-frame.
pub fn with_locked_panel_rect<R>(
    ui: &mut egui::Ui,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let rect = ui.available_rect_before_wrap();
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    let out = add_contents(&mut child);
    ui.advance_cursor_after_rect(rect);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_layout_roundtrip_and_clamp() {
        let dirty = UiLayout {
            window_width: 400.0,
            window_height: f32::NAN,
            window_pos_x: Some(-32000.0),
            window_pos_y: Some(-32000.0),
            window_maximized: true,
            orders_left_width: 900.0,
            orders_left_collapsed: true,
            workflow_left_width: Some(120.0),
            workflow_right_width: Some(f32::INFINITY),
            workflow_modal_size: Some([2000.0, 100.0]),
            production_left_width: Some(312.5),
            production_right_width: Some(999.0),
            nesting_left_width: Some(288.0),
            nesting_right_width: Some(500.0),
            nesting_bottom_height: Some(50.0),
            nesting_bottom_collapsed: true,
        }
        .clamped();

        assert_eq!(dirty.window_width, MIN_WIN_W);
        assert_eq!(dirty.window_height, DEFAULT_WIN_H);
        assert_eq!(dirty.window_pos_x, None);
        assert_eq!(dirty.window_pos_y, None);
        assert!(dirty.window_maximized);
        assert_eq!(dirty.orders_left_width, ORDERS_LEFT_MAX_W);
        assert!(dirty.orders_left_collapsed);
        assert_eq!(dirty.workflow_left_width, Some(WORKFLOW_LEFT_MIN_W));
        assert_eq!(dirty.workflow_right_width, None);
        assert_eq!(
            dirty.workflow_modal_size,
            Some([WORKFLOW_MODAL_MAX_W, WORKFLOW_MODAL_MIN_H])
        );
        assert_eq!(dirty.production_left_width, Some(312.5));
        assert_eq!(dirty.production_right_width, Some(PROD_RIGHT_MAX_W));
        assert_eq!(dirty.nesting_left_width, Some(288.0));
        assert_eq!(dirty.nesting_right_width, Some(500.0));
        assert_eq!(dirty.nesting_bottom_height, Some(NEST_BOTTOM_MIN_H));
        assert!(dirty.nesting_bottom_collapsed);

        let raw = serde_json::to_string(&dirty).unwrap();
        let back = serde_json::from_str::<UiLayout>(&raw).unwrap().clamped();
        assert_eq!(back, dirty);
    }

    #[test]
    fn viewport_snapshot_preserves_normal_size_when_maximized_or_minimized() {
        let mut mgr = UiLayoutManager::new(UiLayout {
            window_width: 1480.0,
            window_height: 900.0,
            window_pos_x: Some(120.0),
            window_pos_y: Some(80.0),
            ..Default::default()
        });

        // Maximizing records window_maximized=true without clobbering normal bounds.
        mgr.apply_viewport_snapshot(
            Some([1920.0, 1040.0]),
            Some([0.0, 0.0]),
            Some(true),
            Some(false),
        );
        assert!(mgr.data.window_maximized);
        assert_eq!(mgr.data.window_width, 1480.0);
        assert_eq!(mgr.data.window_height, 900.0);
        assert_eq!(mgr.data.window_pos_x, Some(120.0));
        assert_eq!(mgr.data.window_pos_y, Some(80.0));

        // Minimized frame must be completely ignored.
        mgr.apply_viewport_snapshot(
            Some([160.0, 28.0]),
            Some([-32000.0, -32000.0]),
            Some(false),
            Some(true),
        );
        assert!(mgr.data.window_maximized);
        assert_eq!(mgr.data.window_width, 1480.0);
        assert_eq!(mgr.data.window_pos_x, Some(120.0));

        // Restoring to normal window updates size & position.
        mgr.apply_viewport_snapshot(
            Some([1520.0, 910.0]),
            Some([-200.0, 50.0]),
            Some(false),
            Some(false),
        );
        assert!(!mgr.data.window_maximized);
        assert_eq!(mgr.data.window_width, 1520.0);
        assert_eq!(mgr.data.window_height, 910.0);
        assert_eq!(mgr.data.window_pos_x, Some(-200.0));
        assert_eq!(mgr.data.window_pos_y, Some(50.0));
    }

    #[test]
    fn legacy_orders_panel_layout_migration_and_atomic_save() {
        let base = std::env::temp_dir().join(format!("chinhuei_ui_layout_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        let primary = base.join("ui_layout.json");
        let legacy = base.join("orders_panel_layout.json");
        fs::write(
            &legacy,
            r#"{"left_pane_width": 318.5, "left_pane_collapsed": true}"#,
        )
        .unwrap();

        let migrated = load_from_paths(&primary, &legacy);
        assert_eq!(migrated.orders_left_width, 318.5);
        assert!(migrated.orders_left_collapsed);

        let mut updated = migrated;
        updated.production_left_width = Some(295.0);
        updated.nesting_bottom_height = Some(210.0);
        save_to_path(&primary, &updated);
        assert!(!primary.with_extension("json.tmp").exists());

        let reloaded = load_from_paths(&primary, &legacy);
        assert_eq!(reloaded, updated.clamped());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn locked_panel_rect_prevents_frame_by_frame_width_creep() {
        let ctx = egui::Context::default();
        let mut search = String::new();
        let mut widths = Vec::new();

        for _ in 0..20 {
            let raw_input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::Vec2::new(1600.0, 900.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw_input, |ui| {
                let left_resp = egui::Panel::left("test_locked_left")
                    .frame(
                        egui::Frame::new()
                            .stroke(egui::Stroke::new(1.0, egui::Color32::GRAY))
                            .inner_margin(egui::Margin::same(0)),
                    )
                    .resizable(true)
                    .default_size(ORDERS_LEFT_DEFAULT_W)
                    .min_size(ORDERS_LEFT_MIN_W)
                    .max_size(ORDERS_LEFT_MAX_W)
                    .show(ui, |ui| {
                        with_locked_panel_rect(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("test_locked_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    egui::Frame::new()
                                        .inner_margin(egui::Margin::same(8))
                                        .show(ui, |ui| {
                                            let w = ui.available_width();
                                            ui.add(
                                                egui::TextEdit::singleline(&mut search)
                                                    .desired_width(w),
                                            );
                                        });
                                });
                        });
                    });
                widths.push(left_resp.response.rect.width());
                egui::CentralPanel::default().show(ui, |_| {});
            });
            out.textures_delta.clear();
        }

        for (frame_idx, w) in widths.iter().enumerate() {
            assert!(
                (*w - ORDERS_LEFT_DEFAULT_W).abs() <= 0.5,
                "frame {frame_idx}: panel width drifted to {w} (expected ~{ORDERS_LEFT_DEFAULT_W})"
            );
        }
    }
}
