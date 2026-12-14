//! 2-tier interactive Order Workflow Process Bar for Tab 1 (`orders_tab.rs`).
//! Stores per-order step state locally in `%LOCALAPPDATA%\ChinHuei_Door_Studio\orders_workflow_local.json`.

#![forbid(unsafe_code)]

use crate::cloud_sync::CloudSyncState;
use crate::qr_label_print::QrLabelSize;
use crate::fonts::{
    COLOR_BRAND_RED, COLOR_INK, COLOR_LINE, COLOR_MUTED, COLOR_PANEL, COLOR_PANEL_SUB,
    COLOR_PRIMARY, COLOR_PRIMARY_DARK, COLOR_PRIMARY_SOFT, bold_font, bold_text, brand_text,
    mn_primary_button, mn_secondary_button,
};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    #[default]
    Pending,
    InProgress,
    Done,
}

impl StepState {
    pub fn next_cycle(self) -> Self {
        match self {
            Self::Pending => Self::InProgress,
            Self::InProgress => Self::Done,
            Self::Done => Self::Pending,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Chờ",
            Self::InProgress => "Đang làm",
            Self::Done => "Hoàn thành",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Pending => "Chờ",
            Self::InProgress => "Đang làm",
            Self::Done => "Xong",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Pending => "○",
            Self::InProgress => "◐",
            Self::Done => "✓",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessStep {
    ReceiveOrder,
    DrawingGcode,
    PanelCut,
    EdgeBanding,
    LockMortising,
    CncCut,
    FilmLamination,
    Packing,
}

impl ProcessStep {
    pub const ALL: [Self; 8] = [
        Self::ReceiveOrder,
        Self::DrawingGcode,
        Self::PanelCut,
        Self::EdgeBanding,
        Self::LockMortising,
        Self::CncCut,
        Self::FilmLamination,
        Self::Packing,
    ];

    pub const PRODUCTION_SUBSTEPS: [Self; 6] = [
        Self::PanelCut,
        Self::EdgeBanding,
        Self::LockMortising,
        Self::CncCut,
        Self::FilmLamination,
        Self::Packing,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::ReceiveOrder => "receive_order",
            Self::DrawingGcode => "drawing_gcode",
            Self::PanelCut => "panel_cut",
            Self::EdgeBanding => "edge_banding",
            Self::LockMortising => "lock_mortising",
            Self::CncCut => "cnc_cut",
            Self::FilmLamination => "film_lamination",
            Self::Packing => "packing",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::ReceiveOrder => "1",
            Self::DrawingGcode => "2",
            Self::PanelCut => "3.1",
            Self::EdgeBanding => "3.2",
            Self::LockMortising => "3.3",
            Self::CncCut => "3.4",
            Self::FilmLamination => "3.5",
            Self::Packing => "3.6",
        }
    }

    pub fn short_title(self) -> &'static str {
        match self {
            Self::ReceiveOrder => "Nhận đơn",
            Self::DrawingGcode => "Triển khai bản vẽ",
            Self::PanelCut => "Cắt tấm",
            Self::EdgeBanding => "Dán cạnh",
            Self::LockMortising => "Khoan / Đục khóa",
            Self::CncCut => "Chạy CNC",
            Self::FilmLamination => "Hút da",
            Self::Packing => "Đóng hộp TP",
        }
    }

    pub fn full_title(self) -> &'static str {
        match self {
            Self::ReceiveOrder => "Nhận đơn hàng",
            Self::DrawingGcode => "Triển khai bản vẽ & QR",
            Self::PanelCut => "Cắt tấm",
            Self::EdgeBanding => "Dán cạnh",
            Self::LockMortising => "Khoan khóa (CNC) / Đục khóa (Phẳng)",
            Self::CncCut => "Chạy CNC",
            Self::FilmLamination => "Hút da",
            Self::Packing => "Đóng hộp thành phẩm",
        }
    }

    pub fn role(self) -> &'static str {
        match self {
            Self::ReceiveOrder => "NV Sale",
            Self::DrawingGcode
            | Self::PanelCut
            | Self::EdgeBanding
            | Self::LockMortising
            | Self::CncCut
            | Self::FilmLamination => "NV Kỹ thuật",
            Self::Packing => "Đóng gói",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StepRecord {
    pub status: StepState,
    pub updated_by: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OrderProcessRecord {
    pub steps: BTreeMap<String, StepRecord>,
}

impl OrderProcessRecord {
    pub fn get(&self, step: ProcessStep) -> StepRecord {
        self.steps.get(step.key()).cloned().unwrap_or_default()
    }

    pub fn set(&mut self, step: ProcessStep, status: StepState, actor: &str, timestamp: &str) {
        if status == StepState::Pending {
            self.steps.remove(step.key());
        } else {
            self.steps.insert(
                step.key().to_string(),
                StepRecord {
                    status,
                    updated_by: actor.to_string(),
                    updated_at: timestamp.to_string(),
                },
            );
        }
    }

    pub fn cycle_step(&mut self, step: ProcessStep, actor: &str, timestamp: &str) -> StepState {
        let next = self.get(step).status.next_cycle();
        self.set(step, next, actor, timestamp);
        next
    }

    pub fn production_summary(&self) -> (usize, usize, StepState) {
        let total = ProcessStep::PRODUCTION_SUBSTEPS.len();
        let mut done_cnt = 0usize;
        let mut any_active = false;
        for step in ProcessStep::PRODUCTION_SUBSTEPS {
            match self.get(step).status {
                StepState::Done => {
                    done_cnt += 1;
                    any_active = true;
                }
                StepState::InProgress => {
                    any_active = true;
                }
                StepState::Pending => {}
            }
        }
        let agg = if done_cnt == total {
            StepState::Done
        } else if any_active {
            StepState::InProgress
        } else {
            StepState::Pending
        };
        (done_cnt, total, agg)
    }

    pub fn cycle_production_stage(&mut self, actor: &str, timestamp: &str) -> StepState {
        let (_, _, agg) = self.production_summary();
        match agg {
            StepState::Pending => {
                self.set(
                    ProcessStep::PanelCut,
                    StepState::InProgress,
                    actor,
                    timestamp,
                );
                StepState::InProgress
            }
            StepState::InProgress => {
                for step in ProcessStep::PRODUCTION_SUBSTEPS {
                    self.set(step, StepState::Done, actor, timestamp);
                }
                StepState::Done
            }
            StepState::Done => {
                for step in ProcessStep::PRODUCTION_SUBSTEPS {
                    self.steps.remove(step.key());
                }
                StepState::Pending
            }
        }
    }

    pub fn reset_all(&mut self) {
        self.steps.clear();
    }

    pub fn is_all_pending(&self) -> bool {
        ProcessStep::ALL
            .iter()
            .all(|&s| self.get(s).status == StepState::Pending)
    }

    pub fn progress_counts(&self) -> (usize, usize) {
        let total = ProcessStep::ALL.len();
        let done = ProcessStep::ALL
            .iter()
            .filter(|&&s| self.get(s).status == StepState::Done)
            .count();
        (done, total)
    }

    pub fn current_stage_summary(&self) -> String {
        let (done, total) = self.progress_counts();
        if done == total {
            return format!("Hoàn thành toàn bộ ({done}/{total})");
        }
        if let Some(active) = ProcessStep::ALL
            .iter()
            .copied()
            .find(|&s| self.get(s).status == StepState::InProgress)
        {
            return format!("Đang làm: {} {}", active.code(), active.short_title());
        }
        if let Some(last_done) = ProcessStep::ALL
            .iter()
            .rev()
            .copied()
            .find(|&s| self.get(s).status == StepState::Done)
        {
            return format!("Đã xong: {} {}", last_done.code(), last_done.short_title());
        }
        "Chưa bắt đầu".into()
    }

    pub fn derived_order_status(&self) -> &'static str {
        if self.get(ProcessStep::Packing).status == StepState::Done {
            return "completed";
        }
        let in_prod = std::iter::once(ProcessStep::DrawingGcode)
            .chain(ProcessStep::PRODUCTION_SUBSTEPS.iter().copied())
            .any(|s| self.get(s).status != StepState::Pending);
        if in_prod { "in_production" } else { "new" }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OrderProcessStore {
    pub records: BTreeMap<String, OrderProcessRecord>,
}

fn process_store_path() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local)
            .join("ChinHuei_Door_Studio")
            .join("orders_workflow_local.json");
    }
    PathBuf::from(r"C:\Users\Public\ChinHuei_Door_Studio\orders_workflow_local.json")
}

pub fn load_store_from_path(path: &Path) -> OrderProcessStore {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<OrderProcessStore>(&raw).ok())
        .unwrap_or_default()
}

pub fn save_store_to_path(path: &Path, store: &OrderProcessStore) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(json) = serde_json::to_string_pretty(store) else {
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

impl OrderProcessStore {
    pub fn load() -> Self {
        load_store_from_path(&process_store_path())
    }

    pub fn save(&self) {
        save_store_to_path(&process_store_path(), self);
    }

    pub fn order_key(order_id: i64, order_code: &str) -> String {
        if order_id > 0 {
            format!("id:{order_id}")
        } else {
            let code = order_code.trim();
            if code.is_empty() {
                "draft".into()
            } else {
                format!("code:{}", code.to_uppercase())
            }
        }
    }

    pub fn get_record(&self, key: &str) -> OrderProcessRecord {
        self.records.get(key).cloned().unwrap_or_default()
    }

    pub fn update_record<R>(
        &mut self,
        key: &str,
        mut f: impl FnMut(&mut OrderProcessRecord) -> R,
    ) -> R {
        let mut rec = self.get_record(key);
        let out = f(&mut rec);
        if rec.is_all_pending() {
            self.records.remove(key);
        } else {
            self.records.insert(key.to_string(), rec);
        }
        self.save();
        out
    }

    pub fn migrate_saved_order(&mut self, saved_id: i64, order_code: &str) {
        if saved_id <= 0 {
            return;
        }
        let target_key = Self::order_key(saved_id, order_code);
        if self.records.contains_key(&target_key) {
            return;
        }
        let code_key = Self::order_key(0, order_code);
        let moved = if code_key != "draft" {
            self.records
                .remove(&code_key)
                .or_else(|| self.records.remove("draft"))
        } else {
            self.records.remove("draft")
        };
        if let Some(rec) = moved
            && !rec.is_all_pending()
        {
            self.records.insert(target_key, rec);
            self.save();
        }
    }

    pub fn remove_order(&mut self, order_id: i64) {
        if order_id <= 0 {
            return;
        }
        let key = Self::order_key(order_id, "");
        if self.records.remove(&key).is_some() {
            self.save();
        }
    }
}

pub fn format_unix_vn(unix_secs: u64) -> String {
    let local_secs = unix_secs.saturating_add(7 * 3600);
    let days = (local_secs / 86_400) as i64;
    let sec_of_day = local_secs % 86_400;
    let hour = sec_of_day / 3600;
    let minute = (sec_of_day % 3600) / 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(m <= 2);

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}")
}

pub fn now_vn_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format_unix_vn(secs)
}

fn compact_hm(ts: &str) -> &str {
    ts.split_whitespace().nth(1).unwrap_or(ts)
}

pub fn actor_name_from_cloud(cloud: &CloudSyncState) -> String {
    if let Some(c) = cloud.cached.as_ref()
        && !c.account_id.trim().is_empty()
    {
        return c.account_id.trim().to_string();
    }
    let typed = cloud.account_id_input.trim();
    if !typed.is_empty() {
        return typed.to_string();
    }
    "Studio".into()
}

pub struct ProcessBarChange {
    pub derived_status: &'static str,
    pub toast_msg: String,
}

struct StatePalette {
    bg: Color32,
    border: Color32,
    border_w: f32,
    title_fg: Color32,
    pill_bg: Color32,
    pill_fg: Color32,
}

fn state_palette(st: StepState, hovered: bool) -> StatePalette {
    match st {
        StepState::Pending => StatePalette {
            bg: if hovered {
                Color32::from_rgb(0xF1, 0xF5, 0xF9)
            } else {
                Color32::from_rgb(0xF8, 0xFA, 0xFC)
            },
            border: if hovered { COLOR_PRIMARY } else { COLOR_LINE },
            border_w: if hovered { 1.2 } else { 1.0 },
            title_fg: COLOR_INK,
            pill_bg: Color32::from_rgb(0xE2, 0xE8, 0xF0),
            pill_fg: Color32::from_rgb(0x47, 0x55, 0x69),
        },
        StepState::InProgress => StatePalette {
            bg: if hovered {
                Color32::from_rgb(0xFE, 0xF3, 0xC7)
            } else {
                Color32::from_rgb(0xFF, 0xFB, 0xEB)
            },
            border: Color32::from_rgb(0xF5, 0x9E, 0x0B),
            border_w: 1.5,
            title_fg: Color32::from_rgb(0x92, 0x40, 0x0E),
            pill_bg: Color32::from_rgb(0xFE, 0xF3, 0xC7),
            pill_fg: Color32::from_rgb(0xB4, 0x53, 0x09),
        },
        StepState::Done => StatePalette {
            bg: if hovered {
                Color32::from_rgb(0xDC, 0xFC, 0xE7)
            } else {
                Color32::from_rgb(0xF0, 0xFD, 0xF4)
            },
            border: Color32::from_rgb(0x16, 0xA3, 0x4A),
            border_w: 1.5,
            title_fg: Color32::from_rgb(0x14, 0x53, 0x2D),
            pill_bg: Color32::from_rgb(0xDC, 0xFC, 0xE7),
            pill_fg: Color32::from_rgb(0x15, 0x80, 0x3D),
        },
    }
}

fn draw_arrow_sep(ui: &mut egui::Ui, w: f32, h: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        "→",
        bold_font(12.0),
        COLOR_MUTED,
    );
}

fn paint_clipped_text(
    painter: &egui::Painter,
    clip_rect: Rect,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) {
    painter
        .with_clip_rect(clip_rect)
        .text(pos, align, text, font, color);
}

fn format_step_tooltip(
    code: &str,
    full_title: &str,
    role: &str,
    rec: &StepRecord,
    extra: Option<&str>,
) -> String {
    let who = if rec.updated_by.is_empty() {
        "—".to_string()
    } else {
        rec.updated_by.clone()
    };
    let when = if rec.updated_at.is_empty() {
        "—".to_string()
    } else {
        rec.updated_at.clone()
    };
    let next = rec.status.next_cycle().label();
    let mut tip = format!(
        "{code}. {full_title}\nPhụ trách: {role}\nTrạng thái: {}\nCập nhật: {who} · {when}\nClick để chuyển -> {next}",
        rec.status.label()
    );
    if let Some(ex) = extra {
        tip.push('\n');
        tip.push_str(ex);
    }
    tip
}

struct Tier1CardSpec<'a> {
    size: egui::Vec2,
    title: &'a str,
    role_badge: &'a str,
    state: StepState,
    sub_meta: &'a str,
    tooltip: &'a str,
}

fn draw_tier1_card(ui: &mut egui::Ui, spec: &Tier1CardSpec<'_>) -> bool {
    let (rect, resp) = ui.allocate_exact_size(spec.size, Sense::click());
    let pal = state_palette(spec.state, resp.hovered());
    let p = ui.painter();

    p.rect_filled(rect, CornerRadius::same(5), pal.bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(pal.border_w, pal.border),
        egui::StrokeKind::Inside,
    );

    let inner = rect.shrink2(egui::vec2(8.0, 5.0));

    // Top row: icon + title on left, role pill on right
    let role_galley =
        p.layout_no_wrap(spec.role_badge.to_string(), bold_font(9.0), COLOR_PRIMARY_DARK);
    let role_w = (role_galley.size().x + 10.0).min(inner.width() * 0.42);
    let role_rect = Rect::from_min_size(
        Pos2::new(inner.right() - role_w, inner.top()),
        egui::vec2(role_w, 16.0),
    );
    p.rect_filled(role_rect, CornerRadius::same(4), COLOR_PRIMARY_SOFT);
    paint_clipped_text(
        p,
        role_rect,
        role_rect.center(),
        Align2::CENTER_CENTER,
        spec.role_badge,
        bold_font(9.0),
        COLOR_PRIMARY_DARK,
    );

    let title_clip = Rect::from_min_max(
        inner.min,
        Pos2::new((role_rect.left() - 4.0).max(inner.left() + 20.0), inner.top() + 18.0),
    );
    paint_clipped_text(
        p,
        title_clip,
        Pos2::new(inner.left(), inner.top() + 8.0),
        Align2::LEFT_CENTER,
        &format!("{} {}", spec.state.icon(), spec.title),
        bold_font(10.5),
        pal.title_fg,
    );

    // Bottom row: status pill on left + compact actor/time or progress meta
    let st_lbl = spec.state.label();
    let st_galley = p.layout_no_wrap(st_lbl.to_string(), bold_font(9.0), pal.pill_fg);
    let st_w = (st_galley.size().x + 10.0).min(inner.width() * 0.48);
    let st_rect = Rect::from_min_size(
        Pos2::new(inner.left(), inner.bottom() - 16.0),
        egui::vec2(st_w, 16.0),
    );
    p.rect_filled(st_rect, CornerRadius::same(4), pal.pill_bg);
    paint_clipped_text(
        p,
        st_rect,
        st_rect.center(),
        Align2::CENTER_CENTER,
        st_lbl,
        bold_font(9.0),
        pal.pill_fg,
    );

    if !spec.sub_meta.is_empty() {
        let meta_clip = Rect::from_min_max(
            Pos2::new(st_rect.right() + 5.0, inner.bottom() - 17.0),
            inner.max,
        );
        paint_clipped_text(
            p,
            meta_clip,
            Pos2::new(inner.right(), inner.bottom() - 8.0),
            Align2::RIGHT_CENTER,
            spec.sub_meta,
            FontId::proportional(9.5),
            COLOR_MUTED,
        );
    }

    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(spec.tooltip);
    resp.clicked()
}

fn draw_tier1_step_card(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    rec_snapshot: &OrderProcessRecord,
    step: ProcessStep,
    title: &str,
) -> bool {
    let r = rec_snapshot.get(step);
    let meta = if r.updated_by.is_empty() {
        String::new()
    } else {
        format!("{} {}", r.updated_by, compact_hm(&r.updated_at))
    };
    let tip = format_step_tooltip(step.code(), step.full_title(), step.role(), &r, None);
    draw_tier1_card(
        ui,
        &Tier1CardSpec {
            size,
            title,
            role_badge: step.role(),
            state: r.status,
            sub_meta: &meta,
            tooltip: &tip,
        },
    )
}

fn draw_tier2_substep_card(
    ui: &mut egui::Ui,
    w: f32,
    h: f32,
    step: ProcessStep,
    rec: &StepRecord,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
    let pal = state_palette(rec.status, resp.hovered());
    let p = ui.painter();

    p.rect_filled(rect, CornerRadius::same(5), pal.bg);
    p.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(pal.border_w, pal.border),
        egui::StrokeKind::Inside,
    );

    let inner = rect.shrink2(egui::vec2(7.0, 5.0));
    let top_clip = Rect::from_min_max(inner.min, Pos2::new(inner.right(), inner.top() + 17.0));
    paint_clipped_text(
        p,
        top_clip,
        Pos2::new(inner.left(), inner.top() + 8.0),
        Align2::LEFT_CENTER,
        &format!("{} {} {}", rec.status.icon(), step.code(), step.short_title()),
        bold_font(10.0),
        pal.title_fg,
    );

    let sub_text = if rec.status == StepState::Pending {
        rec.status.short_label().to_string()
    } else if !rec.updated_by.is_empty() && !rec.updated_at.is_empty() {
        format!(
            "{} · {} {}",
            rec.status.short_label(),
            rec.updated_by,
            compact_hm(&rec.updated_at)
        )
    } else {
        rec.status.short_label().to_string()
    };

    let bot_clip = Rect::from_min_max(
        Pos2::new(inner.left(), inner.bottom() - 16.0),
        inner.max,
    );
    paint_clipped_text(
        p,
        bot_clip,
        Pos2::new(inner.left(), inner.bottom() - 7.5),
        Align2::LEFT_CENTER,
        &sub_text,
        FontId::proportional(9.5),
        if rec.status == StepState::Pending {
            COLOR_MUTED
        } else {
            pal.pill_fg
        },
    );

    let tip = format_step_tooltip(step.code(), step.full_title(), step.role(), rec, None);
    let resp = resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip);
    resp.clicked()
}

pub fn draw_order_process_bar(
    ui: &mut egui::Ui,
    store: &mut OrderProcessStore,
    order_key: &str,
    order_label: &str,
    actor: &str,
    avail_w: f32,
) -> Option<ProcessBarChange> {
    let rec_snapshot = store.get_record(order_key);
    let (done_cnt, total_cnt) = rec_snapshot.progress_counts();
    let pct = (done_cnt * 100) / total_cnt.max(1);
    let (prod_done, prod_total, prod_agg) = rec_snapshot.production_summary();
    let stage_summary = rec_snapshot.current_stage_summary();

    let mut clicked_step: Option<ProcessStep> = None;
    let mut toggle_production_stage = false;
    let mut reset_clicked = false;

    let card_w = (avail_w - 4.0).max(580.0);

    egui::Frame::new()
        .fill(COLOR_PANEL)
        .stroke(Stroke::new(1.0, COLOR_LINE))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            let inner_w = (card_w - 24.0).max(540.0);
            ui.set_max_width(inner_w);

            // Header bar
            ui.horizontal(|ui| {
                ui.label(brand_text("QUY TRÌNH LÀM VIỆC", 11.5).color(COLOR_BRAND_RED));
                if !order_label.trim().is_empty() {
                    egui::Frame::new()
                        .fill(COLOR_PANEL_SUB)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(4)
                        .inner_margin(Margin::symmetric(6, 1))
                        .show(ui, |ui| {
                            ui.label(bold_text(order_label, 9.5).color(COLOR_INK));
                        });
                }

                let (prog_bg, prog_fg) = if done_cnt == total_cnt {
                    (
                        Color32::from_rgb(0xDC, 0xFC, 0xE7),
                        Color32::from_rgb(0x15, 0x80, 0x3D),
                    )
                } else if done_cnt > 0 || prod_agg == StepState::InProgress {
                    (COLOR_PRIMARY_SOFT, COLOR_PRIMARY_DARK)
                } else {
                    (COLOR_PANEL_SUB, COLOR_MUTED)
                };
                egui::Frame::new()
                    .fill(prog_bg)
                    .corner_radius(4)
                    .inner_margin(Margin::symmetric(6, 1))
                    .show(ui, |ui| {
                        ui.label(bold_text(format!("{done_cnt}/{total_cnt} ({pct}%)"), 9.5).color(prog_fg));
                    });

                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("· {stage_summary}"))
                            .size(10.5)
                            .color(COLOR_MUTED),
                    )
                    .truncate(),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            !rec_snapshot.is_all_pending(),
                            mn_secondary_button("↺ Reset", 9.5),
                        )
                        .on_hover_text("Đặt lại toàn bộ 8 bước quy trình của đơn này về Chờ")
                        .clicked()
                    {
                        reset_clicked = true;
                    }

                    for (st, lbl) in [
                        (StepState::Done, "Xong"),
                        (StepState::InProgress, "Đang làm"),
                        (StepState::Pending, "Chờ"),
                    ] {
                        let pal = state_palette(st, false);
                        ui.label(egui::RichText::new(lbl).size(9.5).color(COLOR_MUTED));
                        let (dot_r, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                        ui.painter().circle_filled(dot_r.center(), 3.5, pal.border);
                    }
                });
            });

            ui.add_space(6.0);

            // Tier 1: 3 main stages (1. Nhận đơn -> 2. Triển khai bản vẽ -> 3. Gia công & Đóng hộp)
            let row1_w = ui.available_width().max(520.0);
            let arrow1_w = 14.0;
            let gap1 = 4.0;
            let stage_w = ((row1_w - 2.0 * arrow1_w - 4.0 * gap1) / 3.0)
                .floor()
                .max(140.0);
            let stage_h = 46.0;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap1;
                let stage_size = egui::vec2(stage_w, stage_h);

                // 1. Nhận đơn (NV Sale)
                if draw_tier1_step_card(
                    ui,
                    stage_size,
                    &rec_snapshot,
                    ProcessStep::ReceiveOrder,
                    "1. Nhận đơn",
                ) {
                    clicked_step = Some(ProcessStep::ReceiveOrder);
                }

                draw_arrow_sep(ui, arrow1_w, stage_h);

                // 2. Triển khai bản vẽ (NV Kỹ thuật)
                if draw_tier1_step_card(
                    ui,
                    stage_size,
                    &rec_snapshot,
                    ProcessStep::DrawingGcode,
                    "2. Triển khai bản vẽ",
                ) {
                    clicked_step = Some(ProcessStep::DrawingGcode);
                }

                draw_arrow_sep(ui, arrow1_w, stage_h);

                // 3. Gia công & Đóng hộp thành phẩm (6 bước xưởng)
                let prod_meta = format!("{prod_done}/{prod_total} công đoạn");
                let prod_tip = format!(
                    "3. Gia công & Đóng hộp thành phẩm\nTiến độ: {prod_done}/{prod_total} công đoạn hoàn thành\nClick nhanh để chuyển nhóm (Bắt đầu 3.1 / Hoàn thành cả 6 / Đặt lại)\nhoặc bấm từng công đoạn ở hàng bên dưới."
                );
                if draw_tier1_card(
                    ui,
                    &Tier1CardSpec {
                        size: stage_size,
                        title: "3. Gia công & Đóng hộp",
                        role_badge: "Xưởng SX",
                        state: prod_agg,
                        sub_meta: &prod_meta,
                        tooltip: &prod_tip,
                    },
                ) {
                    toggle_production_stage = true;
                }
            });

            ui.add_space(6.0);

            // Tier 2: 6 sub-steps under Gia công & Đóng hộp thành phẩm
            egui::Frame::new()
                .fill(Color32::from_rgb(0xF8, 0xFA, 0xFC))
                .stroke(Stroke::new(1.0, Color32::from_rgb(0xCB, 0xD5, 0xE1)))
                .corner_radius(5)
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    let sub_avail_w = ui.available_width().max(500.0);
                    ui.set_max_width(sub_avail_w);
                    ui.horizontal(|ui| {
                        ui.label(
                            bold_text(
                                "↳ Công đoạn Xưởng (Cửa CNC: 6 bước · Cửa Phẳng: Cắt tấm → Dán cạnh → Đục khóa → Đóng hộp):",
                                10.0,
                            )
                            .color(COLOR_PRIMARY),
                        );
                        ui.label(
                            egui::RichText::new("Click từng bước để đổi Chờ → Đang làm → Hoàn thành")
                                .size(9.5)
                                .color(COLOR_MUTED),
                        );
                    });
                    ui.add_space(4.0);

                    let arrow2_w = 11.0;
                    let gap2 = 3.0;
                    let sub_w = ((sub_avail_w - 5.0 * arrow2_w - 10.0 * gap2) / 6.0)
                        .floor()
                        .max(76.0);
                    let sub_h = 42.0;

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap2;
                        for (idx, step) in ProcessStep::PRODUCTION_SUBSTEPS.iter().enumerate() {
                            if idx > 0 {
                                draw_arrow_sep(ui, arrow2_w, sub_h);
                            }
                            let rec = rec_snapshot.get(*step);
                            if draw_tier2_substep_card(ui, sub_w, sub_h, *step, &rec) {
                                clicked_step = Some(*step);
                            }
                        }
                    });
                });
        });

    if reset_clicked {
        let derived_status = store.update_record(order_key, |rec| {
            rec.reset_all();
            rec.derived_order_status()
        });
        return Some(ProcessBarChange {
            derived_status,
            toast_msg: format!("Đã đặt lại quy trình đơn {order_label} về Chờ."),
        });
    }

    if toggle_production_stage {
        let ts = now_vn_timestamp();
        let (next_agg, derived_status) = store.update_record(order_key, |rec| {
            let next_agg = rec.cycle_production_stage(actor, &ts);
            (next_agg, rec.derived_order_status())
        });
        return Some(ProcessBarChange {
            derived_status,
            toast_msg: format!(
                "Triển khai sản xuất ({order_label}): {} · {actor}",
                next_agg.label()
            ),
        });
    }

    if let Some(step) = clicked_step {
        let ts = now_vn_timestamp();
        let (next_state, derived_status) = store.update_record(order_key, |rec| {
            let next_state = rec.cycle_step(step, actor, &ts);
            (next_state, rec.derived_order_status())
        });
        return Some(ProcessBarChange {
            derived_status,
            toast_msg: format!(
                "{} {}: {} · {actor}",
                step.code(),
                step.full_title(),
                next_state.label()
            ),
        });
    }

    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadlineLevel {
    None,
    Ok,
    Soon,
    Overdue,
    Done,
}

pub fn compute_deadline_badge(
    delivery_date: &str,
    is_completed: bool,
    now_unix: u64,
) -> (String, DeadlineLevel) {
    if is_completed {
        return ("Đã hoàn thành".into(), DeadlineLevel::Done);
    }
    let s = delivery_date.trim();
    if s.is_empty() {
        return ("Chưa chốt hạn giao".into(), DeadlineLevel::None);
    }
    let parts: Vec<&str> = s.split(['-', '/']).collect();
    let (y, m, d) = if parts.len() >= 3 {
        let p0 = parts[0].trim().parse::<i64>().unwrap_or(0);
        let p1 = parts[1].trim().parse::<i64>().unwrap_or(0);
        let p2 = parts[2]
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<i64>()
            .unwrap_or(0);
        if p0 > 1900 {
            (p0, p1, p2)
        } else if p2 > 1900 {
            (p2, p1, p0)
        } else {
            (0, 0, 0)
        }
    } else {
        (0, 0, 0)
    };
    if y <= 1900 || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return (s.to_string(), DeadlineLevel::None);
    }

    // Howard Hinnant days_from_civil for 17:30 UTC+7 (= 10:30 UTC)
    let y_adj = y - i64::from(m <= 2);
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let m_adj = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * m_adj + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let due_unix = days * 86_400 + 10 * 3600 + 30 * 60;
    let diff_hours = (due_unix - (now_unix as i64)) / 3600;
    if diff_hours < 0 {
        let abs_h = diff_hours.abs();
        let dd = abs_h / 24;
        let hh = abs_h % 24;
        let lbl = if dd > 0 {
            format!("QUÁ HẠN {dd}n {hh}h")
        } else {
            format!("QUÁ HẠN {hh}h")
        };
        (lbl, DeadlineLevel::Overdue)
    } else if diff_hours <= 48 {
        let dd = diff_hours / 24;
        let hh = diff_hours % 24;
        let lbl = if dd > 0 {
            format!("Còn {dd}n {hh}h")
        } else {
            format!("Còn {hh}h")
        };
        (lbl, DeadlineLevel::Soon)
    } else {
        let dd = (diff_hours + 23) / 24;
        (format!("Còn {dd} ngày"), DeadlineLevel::Ok)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RemoteTrackingOrder {
    pub id: i64,
    pub order_code: String,
    pub customer_name: String,
    pub delivery_date: String,
    pub status: String,
    pub workflow_stage: String,
    pub sale_confirmed_by: String,
    pub sale_confirmed_at: String,
    pub tech_prepared_by: String,
    pub tech_prepared_at: String,
    pub total_units: usize,
    pub completed_units: usize,
    pub warehouse_in_units: usize,
    pub warehouse_out_units: usize,
    pub open_issue_count: usize,
    pub deadline_state: String,
    pub deadline_label: String,
    pub print_labels_url: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RemoteStageCount {
    pub done: usize,
    pub total: usize,
    pub issue_count: usize,
    pub last_actor: String,
    pub last_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RemoteOrderUnit {
    pub id: i64,
    pub order_id: i64,
    pub item_stt: usize,
    pub unit_index: usize,
    pub unit_total: usize,
    pub unit_code: String,
    pub qr_token: String,
    pub qr_url: String,
    pub door_code: String,
    #[serde(default = "default_unit_door_type")]
    pub door_type: String,
    pub leaf_w: f64,
    pub leaf_h: f64,
    pub color_code: String,
    pub open_dir: String,
    pub lock_type: String,
    pub nesting_sheet_no: usize,
    pub current_stage: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub applicable_stages: Vec<String>,
    pub completed_stages: Vec<String>,
    pub unit_status: String,
    pub last_actor_name: String,
    pub last_action_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RemoteUnitIssue {
    pub id: i64,
    pub unit_code: String,
    pub stage_code: String,
    pub category: String,
    pub severity: String,
    pub description: String,
    pub photo_url: String,
    pub status: String,
    pub reported_by_name: String,
    pub reported_at: String,
    pub resolved_by_name: String,
    pub resolved_note: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RemoteOrderTracking {
    pub order: RemoteTrackingOrder,
    pub stage_counts: HashMap<String, RemoteStageCount>,
    pub units: Vec<RemoteOrderUnit>,
    pub issues: Vec<RemoteUnitIssue>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RemoteDeltaEvent {
    pub seq: i64,
    pub order_id: i64,
    pub event_type: String,
    pub summary: String,
    pub actor_name: String,
    pub created_at: String,
}

pub enum WorkflowBarAction {
    SaleConfirm { order_id: i64, delivery_date: String },
    TechConfirm { order_id: i64 },
    GenerateAndPrintQr { order_id: i64, size: QrLabelSize },
    PrintExistingQr(QrLabelSize),
    OpenUrl(String),
    ResolveIssue { issue_id: i64, action: String },
    RefreshTracking(i64),
}

fn default_unit_door_type() -> String {
    "cnc".into()
}

fn remote_stage_card_state(sc: &RemoteStageCount) -> StepState {
    if sc.total > 0 && sc.done >= sc.total {
        StepState::Done
    } else if sc.done > 0 || sc.issue_count > 0 {
        StepState::InProgress
    } else {
        StepState::Pending
    }
}

fn short_hm_iso(ts: &str) -> String {
    if ts.len() >= 16 {
        ts[11..16].to_string()
    } else {
        ts.to_string()
    }
}

fn stage_vn_name(code: &str) -> &'static str {
    stage_vn_name_for_door_type(code, "")
}

fn stage_vn_name_for_door_type(code: &str, door_type: &str) -> &'static str {
    match code {
        "sale_confirm" => "Nhận đơn",
        "tech_prepare" => "Triển khai bản vẽ",
        "panel_cut" => "Cắt tấm",
        "edge_banding" => "Dán cạnh",
        "lock_drilling" => {
            if door_type == "flat" {
                "Đục khóa"
            } else if door_type == "cnc" {
                "Khoan khóa"
            } else {
                "Khoan / Đục khóa"
            }
        }
        "cnc_cut" => "Chạy CNC",
        "film_lamination" => "Hút da",
        "packing" => "Đóng hộp thành phẩm",
        "done" => "Hoàn thành",
        _ => "Đang xử lý",
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_remote_order_process_bar(
    ui: &mut egui::Ui,
    tracking: &RemoteOrderTracking,
    cloud: &CloudSyncState,
    api_base: &str,
    details_expanded: &mut bool,
    busy: bool,
    avail_w: f32,
) -> Option<WorkflowBarAction> {
    let mut out_action: Option<WorkflowBarAction> = None;
    let ord = &tracking.order;
    let total_units = ord.total_units.max(tracking.units.len());
    let now_u = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let is_done = ord.status == "completed" || (total_units > 0 && ord.completed_units >= total_units);
    let (dl_text, dl_level) = if ord.deadline_label.trim().is_empty() {
        compute_deadline_badge(&ord.delivery_date, is_done, now_u)
    } else {
        let lvl = match ord.deadline_state.as_str() {
            "overdue" => DeadlineLevel::Overdue,
            "soon" => DeadlineLevel::Soon,
            "done" => DeadlineLevel::Done,
            "ok" => DeadlineLevel::Ok,
            _ => DeadlineLevel::None,
        };
        (ord.deadline_label.clone(), lvl)
    };

    let card_w = (avail_w - 4.0).max(580.0);
    egui::Frame::new()
        .fill(COLOR_PANEL)
        .stroke(Stroke::new(1.0, COLOR_LINE))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            let inner_w = (card_w - 24.0).max(540.0);
            ui.set_max_width(inner_w);

            // Header bar with Deadline + Open Issue + Role-gated actions
            ui.horizontal_wrapped(|ui| {
                ui.label(brand_text("QUY TRÌNH SẢN XUẤT (SYNC)", 11.5).color(COLOR_BRAND_RED));
                if !ord.order_code.trim().is_empty() {
                    egui::Frame::new()
                        .fill(COLOR_PANEL_SUB)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(4)
                        .inner_margin(Margin::symmetric(6, 1))
                        .show(ui, |ui| {
                            ui.label(bold_text(&ord.order_code, 9.5).color(COLOR_INK));
                        });
                }

                let (dl_bg, dl_fg) = match dl_level {
                    DeadlineLevel::Overdue => (Color32::from_rgb(0xFE, 0xE2, 0xE2), Color32::from_rgb(0xB9, 0x1C, 0x1C)),
                    DeadlineLevel::Soon => (Color32::from_rgb(0xFE, 0xF3, 0xC7), Color32::from_rgb(0xB4, 0x53, 0x09)),
                    DeadlineLevel::Done | DeadlineLevel::Ok => (Color32::from_rgb(0xDC, 0xFC, 0xE7), Color32::from_rgb(0x15, 0x80, 0x3D)),
                    DeadlineLevel::None => (COLOR_PANEL_SUB, COLOR_MUTED),
                };
                egui::Frame::new()
                    .fill(dl_bg)
                    .corner_radius(4)
                    .inner_margin(Margin::symmetric(6, 1))
                    .show(ui, |ui| {
                        ui.label(bold_text(format!("⏰ {dl_text}"), 9.5).color(dl_fg));
                    });

                if ord.open_issue_count > 0 {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(0xFE, 0xE2, 0xE2))
                        .stroke(Stroke::new(1.0, COLOR_BRAND_RED))
                        .corner_radius(4)
                        .inner_margin(Margin::symmetric(6, 1))
                        .show(ui, |ui| {
                            ui.label(
                                bold_text(format!("⚠ {} lỗi", ord.open_issue_count), 9.5)
                                    .color(COLOR_BRAND_RED),
                            );
                        });
                }

                ui.add_space(4.0);
                let sc_tech = tracking.stage_counts.get("tech_prepare").cloned().unwrap_or_default();
                if ord.sale_confirmed_at.trim().is_empty()
                    && cloud.can_operate_stage("sale_confirm")
                    && ui
                        .add_enabled(!busy, mn_primary_button("✓ B1. Nhận Đơn (PC)", 10.0))
                        .clicked()
                {
                    out_action = Some(WorkflowBarAction::SaleConfirm {
                        order_id: ord.id,
                        delivery_date: ord.delivery_date.clone(),
                    });
                }
                if sc_tech.done == 0
                    && cloud.can_operate_stage("tech_prepare")
                    && ui
                        .add_enabled(!busy, mn_primary_button("✓ B2. Triển Khai Bản Vẽ (PC)", 10.0))
                        .clicked()
                {
                    out_action = Some(WorkflowBarAction::TechConfirm { order_id: ord.id });
                }
                for (lbl, sz) in [
                    ("🖨 Tem QR 80×80", QrLabelSize::Size80x80),
                    ("🖨 Tem QR 100×100", QrLabelSize::Size100x100),
                ] {
                    if ui.add_enabled(!busy, mn_secondary_button(lbl, 10.0)).clicked() {
                        out_action = Some(if tracking.units.is_empty() && cloud.can_operate_stage("tech_prepare") {
                            WorkflowBarAction::GenerateAndPrintQr { order_id: ord.id, size: sz }
                        } else {
                            WorkflowBarAction::PrintExistingQr(sz)
                        });
                    }
                }

                let det_lbl = if *details_expanded {
                    format!("▴ Ẩn chi tiết ({})", tracking.units.len())
                } else {
                    format!("▾ Chi tiết cánh ({})", tracking.units.len())
                };
                if ui.add(mn_secondary_button(&det_lbl, 10.0)).clicked() {
                    *details_expanded = !*details_expanded;
                }
                if ui.add(mn_secondary_button("🌐 /track", 9.5)).clicked() {
                    out_action = Some(WorkflowBarAction::OpenUrl(format!(
                        "{}/track",
                        api_base.trim_end_matches('/')
                    )));
                }
                if ui.add(mn_secondary_button("📱 /m", 9.5)).clicked() {
                    out_action = Some(WorkflowBarAction::OpenUrl(format!(
                        "{}/m",
                        api_base.trim_end_matches('/')
                    )));
                }
                if ui.add_enabled(!busy, mn_secondary_button("↻", 9.5)).clicked() {
                    out_action = Some(WorkflowBarAction::RefreshTracking(ord.id));
                }
            });

            ui.add_space(6.0);

            // Tier 1: 3 Main Stages (1. Nhận đơn -> 2. Triển khai bản vẽ -> 3. Gia công & Đóng hộp TP)
            let row1_w = ui.available_width().max(520.0);
            let arrow1_w = 14.0;
            let gap1 = 4.0;
            let stage_w = ((row1_w - 2.0 * arrow1_w - 4.0 * gap1) / 3.0)
                .floor()
                .max(140.0);
            let stage_h = 46.0;
            let stage_size = egui::vec2(stage_w, stage_h);

            let sc_sale = tracking.stage_counts.get("sale_confirm").cloned().unwrap_or_default();
            let sc_tech = tracking.stage_counts.get("tech_prepare").cloned().unwrap_or_default();
            let sc_pack = tracking.stage_counts.get("packing").cloned().unwrap_or_default();

            let prod_codes = [
                "panel_cut",
                "edge_banding",
                "lock_drilling",
                "cnc_cut",
                "film_lamination",
                "packing",
            ];
            let applicable_prod_codes: Vec<&str> = prod_codes
                .iter()
                .copied()
                .filter(|&c| {
                    let s = tracking.stage_counts.get(c).cloned().unwrap_or_default();
                    total_units == 0 || s.total > 0
                })
                .collect();
            let prod_total_cnt = applicable_prod_codes.len().max(1);
            let prod_done_steps = applicable_prod_codes
                .iter()
                .filter(|&&c| {
                    let s = tracking.stage_counts.get(c).cloned().unwrap_or_default();
                    s.total > 0 && s.done >= s.total
                })
                .count();
            let prod_any_active = prod_codes.iter().any(|&c| {
                let s = tracking.stage_counts.get(c).cloned().unwrap_or_default();
                s.done > 0 || s.issue_count > 0
            });
            let prod_agg = if total_units > 0 && sc_pack.done >= total_units {
                StepState::Done
            } else if prod_any_active {
                StepState::InProgress
            } else {
                StepState::Pending
            };

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap1;

                let sale_meta = if sc_sale.last_actor.is_empty() {
                    "Xác nhận trên App PC".into()
                } else {
                    format!("{} {}", sc_sale.last_actor, short_hm_iso(&sc_sale.last_at))
                };
                if draw_tier1_card(
                    ui,
                    &Tier1CardSpec {
                        size: stage_size,
                        title: "1. Nhận đơn (PC)",
                        role_badge: "NV Sale",
                        state: if sc_sale.done > 0 { StepState::Done } else { StepState::Pending },
                        sub_meta: &sale_meta,
                        tooltip: "Bước 1: Nhận đơn hàng & chốt hạn giao trên App PC",
                    },
                ) && ord.sale_confirmed_at.trim().is_empty()
                    && cloud.can_operate_stage("sale_confirm")
                {
                    out_action = Some(WorkflowBarAction::SaleConfirm {
                        order_id: ord.id,
                        delivery_date: ord.delivery_date.clone(),
                    });
                }

                draw_arrow_sep(ui, arrow1_w, stage_h);

                let tech_meta = if sc_tech.done > 0 {
                    format!("✓ Đã duyệt BV · {total_units} cánh")
                } else {
                    "Bấm triển khai BV trên App PC".into()
                };
                if draw_tier1_card(
                    ui,
                    &Tier1CardSpec {
                        size: stage_size,
                        title: "2. Triển khai bản vẽ (PC)",
                        role_badge: "NV Kỹ thuật",
                        state: if sc_tech.done > 0 { StepState::Done } else { StepState::Pending },
                        sub_meta: &tech_meta,
                        tooltip: "Bước 2: Triển khai bản vẽ, sinh tem QR xưởng trên App PC",
                    },
                ) {
                    if sc_tech.done == 0 && cloud.can_operate_stage("tech_prepare") {
                        out_action = Some(WorkflowBarAction::TechConfirm { order_id: ord.id });
                    } else {
                        *details_expanded = !*details_expanded;
                    }
                }

                draw_arrow_sep(ui, arrow1_w, stage_h);

                let cnc_cnt = tracking
                    .units
                    .iter()
                    .filter(|u| u.door_type != "flat")
                    .count();
                let flat_cnt = total_units.saturating_sub(cnc_cnt);
                let mix_note = if total_units == 0 {
                    "Chưa có cánh".to_string()
                } else {
                    format!("{}/{} xong · {} CNC / {} Phẳng", sc_pack.done, total_units, cnc_cnt, flat_cnt)
                };
                if draw_tier1_card(
                    ui,
                    &Tier1CardSpec {
                        size: stage_size,
                        title: "3. Gia công & Đóng hộp TP",
                        role_badge: &format!("{prod_done_steps}/{prod_total_cnt} bước"),
                        state: prod_agg,
                        sub_meta: &mix_note,
                        tooltip: "Tiến độ xưởng QR theo từng cánh (CNC: 6 bước xưởng · Phẳng: 4 bước xưởng). Đóng hộp thành phẩm = Hoàn thành.",
                    },
                ) {
                    *details_expanded = !*details_expanded;
                }
            });

            ui.add_space(6.0);

            // Tier 2: 6 Workshop QR Sub-steps (Cắt tấm → Dán cạnh → Khoan/Đục khóa → Chạy CNC → Hút da → Đóng hộp TP)
            egui::Frame::new()
                .fill(Color32::from_rgb(0xF8, 0xFA, 0xFC))
                .stroke(Stroke::new(1.0, Color32::from_rgb(0xCB, 0xD5, 0xE1)))
                .corner_radius(5)
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    let sub_avail_w = ui.available_width().max(500.0);
                    ui.set_max_width(sub_avail_w);
                    let arrow2_w = 11.0;
                    let gap2 = 3.0;
                    let sub_w = ((sub_avail_w - 5.0 * arrow2_w - 10.0 * gap2) / 6.0)
                        .floor()
                        .max(76.0);
                    let sub_h = 42.0;

                    let sub_defs = [
                        ("panel_cut", "3.1 Cắt tấm"),
                        ("edge_banding", "3.2 Dán cạnh"),
                        ("lock_drilling", "3.3 Khoan/Đục khóa"),
                        ("cnc_cut", "3.4 Chạy CNC"),
                        ("film_lamination", "3.5 Hút da"),
                        ("packing", "3.6 Đóng hộp TP"),
                    ];
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap2;
                        for (idx, (code, label)) in sub_defs.iter().enumerate() {
                            if idx > 0 {
                                draw_arrow_sep(ui, arrow2_w, sub_h);
                            }
                            let sc = tracking.stage_counts.get(*code).cloned().unwrap_or_default();
                            let stage_tot = if total_units == 0 { 0 } else { sc.total };
                            let is_flat_skipped = total_units > 0
                                && stage_tot == 0
                                && (*code == "cnc_cut" || *code == "film_lamination");
                            let st = remote_stage_card_state(&sc);
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(sub_w, sub_h), Sense::click());
                            let pal = state_palette(st, resp.hovered());
                            let p = ui.painter();
                            let border_col = if sc.issue_count > 0 { COLOR_BRAND_RED } else { pal.border };
                            p.rect_filled(rect, CornerRadius::same(5), pal.bg);
                            p.rect_stroke(rect, CornerRadius::same(5), Stroke::new(if sc.issue_count > 0 { 1.8 } else { pal.border_w }, border_col), egui::StrokeKind::Inside);
                            let inner = rect.shrink2(egui::vec2(6.0, 5.0));
                            let card_title = if is_flat_skipped {
                                format!("— {label}")
                            } else if sc.done > 0 {
                                format!("✓ {label}")
                            } else {
                                format!("{} {label}", st.icon())
                            };
                            paint_clipped_text(
                                p,
                                Rect::from_min_max(inner.min, Pos2::new(inner.right(), inner.top() + 17.0)),
                                Pos2::new(inner.left(), inner.top() + 8.0),
                                Align2::LEFT_CENTER,
                                &card_title,
                                bold_font(10.0),
                                if is_flat_skipped { COLOR_MUTED } else { pal.title_fg },
                            );
                            let sub_txt = if is_flat_skipped {
                                "Chỉ Cửa CNC".to_string()
                            } else if sc.issue_count > 0 {
                                format!("{}/{} · ⚠ {} lỗi", sc.done, stage_tot, sc.issue_count)
                            } else if sc.done > 0 && !sc.last_actor.is_empty() {
                                format!("✓ {}/{} · {}", sc.done, stage_tot, sc.last_actor)
                            } else if sc.done > 0 {
                                format!("✓ {}/{} cánh", sc.done, stage_tot)
                            } else {
                                format!("{}/{} cánh", sc.done, stage_tot)
                            };
                            paint_clipped_text(
                                p,
                                Rect::from_min_max(Pos2::new(inner.left(), inner.bottom() - 16.0), inner.max),
                                Pos2::new(inner.left(), inner.bottom() - 7.5),
                                Align2::LEFT_CENTER,
                                &sub_txt,
                                FontId::proportional(9.5),
                                if sc.issue_count > 0 { COLOR_BRAND_RED } else { COLOR_MUTED },
                            );
                            if resp
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(format!(
                                    "{label}: {}/{stage_tot} cánh xong\nCập nhật gần nhất: {} {}",
                                    sc.done,
                                    if sc.last_actor.is_empty() { "—" } else { &sc.last_actor },
                                    short_hm_iso(&sc.last_at)
                                ))
                                .clicked()
                            {
                                *details_expanded = !*details_expanded;
                            }
                        }
                    });
                });

            // Collapsible Unit & Issue Drill-down Table
            if *details_expanded {
                ui.add_space(6.0);
                let open_issues: Vec<&RemoteUnitIssue> = tracking
                    .issues
                    .iter()
                    .filter(|i| i.status != "resolved")
                    .collect();
                if !open_issues.is_empty() {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(0xFE, 0xF2, 0xF2))
                        .stroke(Stroke::new(1.0, COLOR_BRAND_RED))
                        .corner_radius(5)
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.label(
                                bold_text(format!("⚠ SỰ CỐ ĐANG MỞ ({})", open_issues.len()), 10.5)
                                    .color(COLOR_BRAND_RED),
                            );
                            for iss in open_issues {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        bold_text(
                                            format!(
                                                "{} [{}] — {} ({})",
                                                iss.unit_code,
                                                stage_vn_name(&iss.stage_code),
                                                iss.category,
                                                iss.reported_by_name
                                            ),
                                            10.0,
                                        )
                                        .color(COLOR_INK),
                                    );
                                    if !iss.description.is_empty() {
                                        ui.label(
                                            egui::RichText::new(&iss.description)
                                                .size(10.0)
                                                .color(COLOR_MUTED),
                                        );
                                    }
                                    if !iss.photo_url.is_empty()
                                        && ui.small_button("📷 Xem ảnh").clicked()
                                    {
                                        out_action = Some(WorkflowBarAction::OpenUrl(format!(
                                            "{}{}",
                                            api_base.trim_end_matches('/'),
                                            iss.photo_url
                                        )));
                                    }
                                    if cloud.can_resolve_workflow_issue() {
                                        if ui.small_button("✓ Đã sửa xong").clicked() {
                                            out_action = Some(WorkflowBarAction::ResolveIssue {
                                                issue_id: iss.id,
                                                action: "rework_same_step".into(),
                                            });
                                        }
                                        if ui.small_button("↩ Trả Cắt tấm").clicked() {
                                            out_action = Some(WorkflowBarAction::ResolveIssue {
                                                issue_id: iss.id,
                                                action: "return_to_stage".into(),
                                            });
                                        }
                                    }
                                });
                            }
                        });
                    ui.add_space(4.0);
                }

                egui::ScrollArea::vertical()
                    .id_salt("order_units_drilldown_scroll")
                    .max_height(190.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if tracking.units.is_empty() {
                            ui.label(
                                egui::RichText::new("Đơn hàng chưa sinh tem QR cánh. Kỹ thuật bấm '⚙ Sinh & In Tem QR' để khởi tạo.")
                                    .size(10.5)
                                    .color(COLOR_MUTED),
                            );
                        } else {
                            egui::Grid::new("order_units_drilldown_grid")
                                .striped(true)
                                .spacing([12.0, 4.0])
                                .show(ui, |ui| {
                                    for h in ["Mã cánh / QR", "Sản phẩm & KT", "Mở / Khóa", "Các bước đã làm (Tick QR)", "Thao tác cuối", "Trạng thái"] {
                                        ui.label(bold_text(h, 10.0).color(COLOR_MUTED));
                                    }
                                    ui.end_row();
                                    let cnc_ticks = [
                                        ("panel_cut", "Cắt tấm"),
                                        ("edge_banding", "Dán cạnh"),
                                        ("lock_drilling", "K.Khóa"),
                                        ("cnc_cut", "CNC"),
                                        ("film_lamination", "Hút da"),
                                        ("packing", "Đóng hộp"),
                                    ];
                                    let flat_ticks = [
                                        ("panel_cut", "Cắt tấm"),
                                        ("edge_banding", "Dán cạnh"),
                                        ("lock_drilling", "Đục khóa"),
                                        ("packing", "Đóng hộp"),
                                    ];
                                    for u in &tracking.units {
                                        let is_flat = u.door_type == "flat";
                                        let type_tag = if is_flat { "Phẳng" } else { "CNC" };
                                        let tick_defs: &[(&str, &str)] = if is_flat { &flat_ticks } else { &cnc_ticks };
                                        ui.label(bold_text(format!("{} [{}]", u.unit_code, type_tag), 10.0).color(COLOR_PRIMARY_DARK));
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} ({}×{} · {})",
                                                u.door_code,
                                                u.leaf_w.round() as i64,
                                                u.leaf_h.round() as i64,
                                                u.color_code
                                            ))
                                            .size(10.0),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!("{} | {}", u.open_dir, u.lock_type))
                                                .size(10.0),
                                        );
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 3.0;
                                            for (code, short_lbl) in tick_defs {
                                                let done = u.completed_stages.iter().any(|s| s == code);
                                                let (bg, bd, fg, txt) = if done {
                                                    (
                                                        Color32::from_rgb(0xDC, 0xFC, 0xE7),
                                                        Color32::from_rgb(0x16, 0xA3, 0x4A),
                                                        Color32::from_rgb(0x15, 0x80, 0x3D),
                                                        format!("✓ {short_lbl}"),
                                                    )
                                                } else {
                                                    (
                                                        Color32::from_rgb(0xF8, 0xFA, 0xFC),
                                                        Color32::from_rgb(0xCB, 0xD5, 0xE1),
                                                        COLOR_MUTED,
                                                        format!("○ {short_lbl}"),
                                                    )
                                                };
                                                egui::Frame::new()
                                                    .fill(bg)
                                                    .stroke(Stroke::new(0.8, bd))
                                                    .corner_radius(3)
                                                    .inner_margin(Margin::symmetric(4, 1))
                                                    .show(ui, |ui| {
                                                        ui.label(bold_text(txt, 9.0).color(fg));
                                                    });
                                            }
                                        });
                                        ui.label(
                                            egui::RichText::new(if u.last_actor_name.is_empty() {
                                                "—".into()
                                            } else {
                                                format!("{} {}", u.last_actor_name, short_hm_iso(&u.last_action_at))
                                            })
                                            .size(10.0)
                                            .color(COLOR_MUTED),
                                        );
                                        let is_unit_done = u.unit_status == "completed"
                                            || u.completed_stages.iter().any(|s| s == "packing");
                                        let (st_txt, st_col) = match u.unit_status.as_str() {
                                            "issue_open" => ("⚠ Lỗi", COLOR_BRAND_RED),
                                            _ if is_unit_done => ("✓ Đóng hộp TP", Color32::from_rgb(0x15, 0x80, 0x3D)),
                                            "in_progress" => ("Đang SX", Color32::from_rgb(0xB4, 0x53, 0x09)),
                                            _ => ("Chờ Cắt tấm", COLOR_MUTED),
                                        };
                                        ui.label(bold_text(st_txt, 10.0).color(st_col));
                                        ui.end_row();
                                    }
                                });
                        }
                    });
            }
        });

    out_action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_cycle_and_production_aggregate_status() {
        let mut rec = OrderProcessRecord::default();
        assert!(rec.is_all_pending());
        assert_eq!(rec.production_summary(), (0, 6, StepState::Pending));

        assert_eq!(
            rec.cycle_step(ProcessStep::ReceiveOrder, "sale01", "2026-12-10 17:30"),
            StepState::InProgress
        );
        assert_eq!(
            rec.cycle_step(ProcessStep::ReceiveOrder, "sale01", "2026-12-10 17:31"),
            StepState::Done
        );

        // Quick-toggle production starts 3.1 PanelCut -> InProgress
        assert_eq!(
            rec.cycle_production_stage("kt01", "2026-12-10 17:32"),
            StepState::InProgress
        );
        assert_eq!(rec.production_summary(), (0, 6, StepState::InProgress));
        assert_eq!(
            rec.get(ProcessStep::PanelCut).status,
            StepState::InProgress
        );

        // Second quick-toggle finishes all 6 workshop sub-steps
        assert_eq!(
            rec.cycle_production_stage("kt01", "2026-12-10 17:35"),
            StepState::Done
        );
        assert_eq!(rec.production_summary(), (6, 6, StepState::Done));
        assert_eq!(rec.progress_counts(), (7, 8));

        // Third quick-toggle resets all 6 sub-steps
        assert_eq!(
            rec.cycle_production_stage("kt01", "2026-12-10 17:36"),
            StepState::Pending
        );
        assert_eq!(rec.production_summary(), (0, 6, StepState::Pending));
    }

    #[test]
    fn derived_order_status_maps_to_new_in_production_completed() {
        let mut rec = OrderProcessRecord::default();
        assert_eq!(rec.derived_order_status(), "new");

        rec.set(
            ProcessStep::ReceiveOrder,
            StepState::Done,
            "sale",
            "2026-12-10 17:00",
        );
        assert_eq!(rec.derived_order_status(), "new");

        rec.set(
            ProcessStep::PanelCut,
            StepState::InProgress,
            "kt",
            "2026-12-10 17:10",
        );
        assert_eq!(rec.derived_order_status(), "in_production");

        rec.set(
            ProcessStep::Packing,
            StepState::Done,
            "dg",
            "2026-12-10 17:30",
        );
        assert_eq!(rec.derived_order_status(), "completed");
    }

    #[test]
    fn local_store_roundtrip_migration_and_atomic_save() {
        let path = std::env::temp_dir().join(format!(
            "chinhuei_order_process_{}.json",
            std::process::id()
        ));
        let _ = fs::remove_file(&path);

        let mut store = OrderProcessStore::default();
        let draft_key = OrderProcessStore::order_key(0, "CH-20261210-01");
        assert_eq!(draft_key, "code:CH-20261210-01");

        let mut rec = OrderProcessRecord::default();
        rec.set(
            ProcessStep::DrawingGcode,
            StepState::Done,
            "kt01",
            "2026-12-10 17:40",
        );
        store.records.insert(draft_key, rec);
        store.migrate_saved_order(42, "CH-20261210-01");

        assert!(!store.records.contains_key("code:CH-20261210-01"));
        assert!(store.records.contains_key("id:42"));

        save_store_to_path(&path, &store);
        assert!(!path.with_extension("json.tmp").exists());
        let reloaded = load_store_from_path(&path);
        assert_eq!(
            reloaded.get_record("id:42").get(ProcessStep::DrawingGcode).updated_by,
            "kt01"
        );

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn unix_timestamp_formats_vn_utc_plus_7_correctly() {
        assert_eq!(format_unix_vn(0), "1970-01-01 07:00");
        assert_eq!(format_unix_vn(1_700_000_000), "2023-11-15 05:13");
    }

    #[test]
    fn deadline_badge_computes_ok_soon_overdue_and_done() {
        let base_unix = 1_796_900_000; // ~2026-12-10
        assert_eq!(
            compute_deadline_badge("2026-12-10", true, base_unix),
            ("Đã hoàn thành".into(), DeadlineLevel::Done)
        );
        assert_eq!(
            compute_deadline_badge("", false, base_unix),
            ("Chưa chốt hạn giao".into(), DeadlineLevel::None)
        );
        let (_, lvl_overdue) = compute_deadline_badge("2026-12-01", false, base_unix);
        assert_eq!(lvl_overdue, DeadlineLevel::Overdue);
        let (_, lvl_ok) = compute_deadline_badge("2026-12-20", false, base_unix);
        assert_eq!(lvl_ok, DeadlineLevel::Ok);
    }
}
