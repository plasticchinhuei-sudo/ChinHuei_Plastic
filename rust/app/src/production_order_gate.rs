//! Tab 2 (Sản xuất): Cổng chọn đơn hàng trước khi mở CAD + Danh sách kiểm tra tiến độ từng dòng cửa.

#![forbid(unsafe_code)]

use crate::cloud_sync::CloudSyncState;
use crate::fonts::{
    COLOR_BG, COLOR_BRAND_RED, COLOR_GOOD, COLOR_INK, COLOR_LINE, COLOR_LINE_DARK, COLOR_MUTED,
    COLOR_PANEL, COLOR_PANEL_SUB, COLOR_PRIMARY, COLOR_PRIMARY_SOFT, bold_text,
    brand_text, mn_primary_button, mn_secondary_button,
};
use crate::nesting_gcode_tab::NestingGcodeState;
use crate::order_process_bar::{OrderProcessStore, actor_name_from_cloud, now_vn_timestamp};
use crate::orders_tab::{
    CloudOrder, CloudOrderItem, CloudOrderState, OrderChecklistSyncEvent,
    apply_order_specs_to_params, build_item_wing_labels, build_qr_labels_from_tracking, fmt_comma,
    load_order_item_to_production, resolve_item_nesting_material, resolve_item_production_dims,
    status_label_color,
};
use crate::state::{AppTab, DrawStage, StudioState};
use crate::ui_layout::with_locked_panel_rect;
use eframe::egui::{self, Color32, CornerRadius, Margin, Rect, Sense, Stroke};
use mn_door_model::DoorTemplate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub fn order_key(order: &CloudOrder) -> String {
    OrderProcessStore::order_key(order.id, &order.order_code)
}

pub fn slot_item_key(item: &CloudOrderItem, idx: usize) -> String {
    let stt = if item.stt > 0 { item.stt } else { idx + 1 };
    let ow10 = (item.opening_w.max(0.0) * 10.0).round() as i64;
    let oh10 = (item.opening_h.max(0.0) * 10.0).round() as i64;
    let code = item.door_code.trim().to_uppercase();
    format!("slot:{stt}|i{idx}|w{ow10}|h{oh10}|c:{code}")
}

pub fn stable_item_key(item: &CloudOrderItem, idx: usize) -> String {
    if item.id > 0 {
        format!("item:{}", item.id)
    } else {
        slot_item_key(item, idx)
    }
}

pub fn progress_ratio(done: usize, total: usize) -> f32 {
    if total == 0 {
        0.0
    } else {
        (done as f32 / total as f32).clamp(0.0, 1.0)
    }
}

fn fmt_dim_or_zero(v: f64) -> String {
    if !v.is_finite() || v <= 0.0 {
        "0".into()
    } else {
        fmt_comma(v)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemCheckEntry {
    pub done: bool,
    pub confirmed_at: String,
    pub confirmed_by: String,
    pub door_code_snap: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_template: Option<DoorTemplate>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OrderChecklistRecord {
    pub items: BTreeMap<String, ItemCheckEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProductionChecklistStore {
    pub schema_version: u32,
    pub orders: BTreeMap<String, OrderChecklistRecord>,
}

pub fn order_item_queue_id(ord_key: &str, item_key: &str) -> String {
    format!("ord_{ord_key}_{item_key}")
}

impl Default for ProductionChecklistStore {
    fn default() -> Self {
        Self {
            schema_version: 1,
            orders: BTreeMap::new(),
        }
    }
}

fn checklist_store_path() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local)
            .join("ChinHuei_Door_Studio")
            .join("production_checklist.json");
    }
    PathBuf::from(r"C:\Users\Public\ChinHuei_Door_Studio\production_checklist.json")
}

pub fn load_store_from_path(path: &Path) -> ProductionChecklistStore {
    fs::read_to_string(path)
        .ok()
        .and_then(|txt| serde_json::from_str::<ProductionChecklistStore>(&txt).ok())
        .unwrap_or_default()
}

pub fn save_store_to_path(path: &Path, store: &ProductionChecklistStore) {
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
        let _ = fs::write(path, json);
    }
}

impl ProductionChecklistStore {
    pub fn load() -> Self {
        load_store_from_path(&checklist_store_path())
    }

    pub fn save(&self) {
        save_store_to_path(&checklist_store_path(), self);
    }

    pub fn item_entry(
        &self,
        ord_key: &str,
        item: &CloudOrderItem,
        idx: usize,
    ) -> Option<&ItemCheckEntry> {
        let rec = self.orders.get(ord_key)?;
        let primary = stable_item_key(item, idx);
        if let Some(entry) = rec.items.get(&primary)
            && entry.done
        {
            return Some(entry);
        }
        if item.id > 0 {
            let fallback = slot_item_key(item, idx);
            if let Some(entry) = rec.items.get(&fallback)
                && entry.done
            {
                return Some(entry);
            }
        }
        None
    }

    pub fn is_item_done(&self, ord_key: &str, item: &CloudOrderItem, idx: usize) -> bool {
        self.item_entry(ord_key, item, idx).is_some()
    }

    pub fn saved_template(
        &self,
        ord_key: &str,
        item: &CloudOrderItem,
        idx: usize,
    ) -> Option<&DoorTemplate> {
        self.item_entry(ord_key, item, idx)
            .and_then(|e| e.saved_template.as_ref())
    }

    pub fn set_item_confirmed_no_io(
        &mut self,
        ord_key: &str,
        item: &CloudOrderItem,
        idx: usize,
        done: bool,
        saved_template: Option<DoorTemplate>,
        actor: &str,
        timestamp: &str,
    ) {
        let primary = stable_item_key(item, idx);
        let fallback = slot_item_key(item, idx);
        if done {
            let rec = self.orders.entry(ord_key.to_string()).or_default();
            if item.id > 0 {
                rec.items.remove(&fallback);
            }
            rec.items.insert(
                primary,
                ItemCheckEntry {
                    done: true,
                    confirmed_at: timestamp.to_string(),
                    confirmed_by: actor.to_string(),
                    door_code_snap: item.door_code.trim().to_string(),
                    saved_template,
                },
            );
        } else if let Some(rec) = self.orders.get_mut(ord_key) {
            rec.items.remove(&primary);
            if item.id > 0 {
                rec.items.remove(&fallback);
            }
            if rec.items.is_empty() {
                self.orders.remove(ord_key);
            }
        }
    }

    #[cfg(test)]
    pub fn set_item_done_no_io(
        &mut self,
        ord_key: &str,
        item: &CloudOrderItem,
        idx: usize,
        done: bool,
        actor: &str,
        timestamp: &str,
    ) {
        self.set_item_confirmed_no_io(ord_key, item, idx, done, None, actor, timestamp);
    }

    pub fn set_item_confirmed(
        &mut self,
        ord_key: &str,
        item: &CloudOrderItem,
        idx: usize,
        done: bool,
        saved_template: Option<DoorTemplate>,
        actor: &str,
        timestamp: &str,
    ) {
        self.set_item_confirmed_no_io(ord_key, item, idx, done, saved_template, actor, timestamp);
        self.save();
    }

    pub fn progress_counts(&self, order: &CloudOrder) -> (usize, usize) {
        let total = order.items.len();
        if total == 0 {
            return (0, 0);
        }
        let ok = order_key(order);
        let done = order
            .items
            .iter()
            .enumerate()
            .filter(|(idx, it)| self.is_item_done(&ok, it, *idx))
            .count();
        (done, total)
    }

    pub fn migrate_saved_order_no_io(&mut self, saved: &CloudOrder) -> (Option<String>, bool) {
        if saved.id <= 0 {
            return (None, false);
        }
        let target_key = order_key(saved);
        let code_key = OrderProcessStore::order_key(0, &saved.order_code);
        let mut changed = false;

        let mut moved_entries: Vec<(String, ItemCheckEntry)> = Vec::new();
        if code_key != "draft"
            && let Some(rec) = self.orders.remove(&code_key)
        {
            moved_entries.extend(rec.items);
            changed = true;
        }
        if let Some(rec) = self.orders.remove("draft") {
            moved_entries.extend(rec.items);
            changed = true;
        }

        if !moved_entries.is_empty() {
            let target_rec = self.orders.entry(target_key.clone()).or_default();
            for (k, v) in moved_entries {
                target_rec.items.entry(k).or_insert(v);
            }
        }

        if let Some(target_rec) = self.orders.get_mut(&target_key) {
            for (idx, it) in saved.items.iter().enumerate() {
                if it.id > 0 {
                    let old_slot = slot_item_key(it, idx);
                    if let Some(entry) = target_rec.items.remove(&old_slot) {
                        target_rec
                            .items
                            .entry(format!("item:{}", it.id))
                            .or_insert(entry);
                        changed = true;
                    }
                }
            }
            if target_rec.items.is_empty() {
                self.orders.remove(&target_key);
                changed = true;
            }
        }

        (Some(target_key), changed)
    }

    pub fn migrate_saved_order(&mut self, saved: &CloudOrder) -> Option<String> {
        let (target, changed) = self.migrate_saved_order_no_io(saved);
        if changed {
            self.save();
        }
        target
    }

    pub fn remove_order_no_io(&mut self, order_id: i64) -> bool {
        if order_id <= 0 {
            return false;
        }
        let key = OrderProcessStore::order_key(order_id, "");
        self.orders.remove(&key).is_some()
    }

    pub fn remove_order(&mut self, order_id: i64) {
        if self.remove_order_no_io(order_id) {
            self.save();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChecklistFilter {
    #[default]
    All,
    Pending,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProductionEntryMode {
    OrderGate,
    OrderWorkspace {
        order_key: String,
        snapshot: CloudOrder,
    },
    FreeStudio,
}

pub struct ProductionOrderGateState {
    pub mode: ProductionEntryMode,
    pub active_item_key: Option<String>,
    pub checklist_open: bool,
    pub checklist_filter: ChecklistFilter,
    pub gate_search: String,
    pub gate_status_filter: String,
    auto_fetch_attempted: bool,
    pub store: ProductionChecklistStore,
}

impl ProductionOrderGateState {
    pub fn load_initial() -> Self {
        Self {
            mode: ProductionEntryMode::OrderGate,
            active_item_key: None,
            checklist_open: true,
            checklist_filter: ChecklistFilter::All,
            gate_search: String::new(),
            gate_status_filter: "ALL".into(),
            auto_fetch_attempted: false,
            store: ProductionChecklistStore::load(),
        }
    }

    pub fn is_gate_open(&self) -> bool {
        matches!(self.mode, ProductionEntryMode::OrderGate)
    }

    pub fn is_order_workspace(&self) -> bool {
        matches!(self.mode, ProductionEntryMode::OrderWorkspace { .. })
    }

    pub fn active_order_and_item(&self) -> Option<(&str, &CloudOrder, usize, &CloudOrderItem)> {
        let ProductionEntryMode::OrderWorkspace {
            order_key: ok,
            snapshot,
        } = &self.mode
        else {
            return None;
        };
        let ak = self.active_item_key.as_deref()?;
        snapshot
            .items
            .iter()
            .enumerate()
            .find(|(idx, it)| stable_item_key(it, *idx) == ak)
            .map(|(idx, it)| (ok.as_str(), snapshot, idx, it))
    }

    fn active_order_spec_sig(
        &self,
    ) -> Option<(String, u64, u64, u64, u64, u64, String, u64, u64, u64)> {
        let (ok, order, _, item) = self.active_order_and_item()?;
        Some((
            ok.to_string(),
            order.frame_thick.to_bits(),
            order.tech_gap.to_bits(),
            order.floor_gap.to_bits(),
            order.hinge_gap.to_bits(),
            order.lock_gap.to_bits(),
            item.door_code.trim().to_string(),
            item.opening_w.to_bits(),
            item.opening_h.to_bits(),
            item.wall_thick.to_bits(),
        ))
    }

    fn apply_order_item_specs_to_working(
        studio: &mut StudioState,
        order: &CloudOrder,
        item: &CloudOrderItem,
    ) {
        let code = item.door_code.trim();
        if !code.is_empty() {
            studio.working.name = code.to_string();
        }
        apply_order_specs_to_params(&mut studio.working.params, order, item);
        studio.apply_formulas();
        studio.ensure_base_guides();
        studio.fit_requested = true;
    }

    pub fn enforce_active_order_specs(&self, studio: &mut StudioState) {
        if let Some((_, order, _, item)) = self.active_order_and_item() {
            Self::apply_order_item_specs_to_working(studio, order, item);
        }
    }

    pub fn select_item_for_production(&mut self, item_idx: usize, studio: &mut StudioState) {
        let ProductionEntryMode::OrderWorkspace {
            order_key: ok,
            snapshot,
        } = &self.mode
        else {
            return;
        };
        let Some(item) = snapshot.items.get(item_idx) else {
            return;
        };
        self.active_item_key = Some(stable_item_key(item, item_idx));

        let stt = if item.stt > 0 { item.stt } else { item_idx + 1 };
        if let Some(saved) = self.store.saved_template(ok, item, item_idx) {
            studio.working = saved.clone();
            Self::apply_order_item_specs_to_working(studio, snapshot, item);
            studio.set_active_tab(AppTab::Production);
            studio.notify(
                format!("Đã nạp lại cánh chuẩn đã xác nhận #{stt} ({}).", item.door_code.trim()),
                false,
            );
        } else {
            load_order_item_to_production(studio, snapshot, item);
            Self::apply_order_item_specs_to_working(studio, snapshot, item);
        }
    }

    pub fn confirm_active_item(
        &mut self,
        studio: &mut StudioState,
        nesting: &mut NestingGcodeState,
        cloud: &CloudSyncState,
        orders: &CloudOrderState,
    ) {
        self.confirm_active_item_inner(studio, nesting, cloud, orders, true);
    }

    pub fn confirm_active_item_inner(
        &mut self,
        studio: &mut StudioState,
        nesting: &mut NestingGcodeState,
        cloud: &CloudSyncState,
        orders: &CloudOrderState,
        persist: bool,
    ) {
        let Some((ok_ref, snap_ref, idx, item_ref)) = self.active_order_and_item() else {
            studio.notify("Chưa chọn dòng cửa nào trong đơn hàng để xác nhận.", true);
            return;
        };
        let ok = ok_ref.to_string();
        let snapshot = snap_ref.clone();
        let item = item_ref.clone();
        let item_k = stable_item_key(&item, idx);

        studio.apply_formulas();
        if studio.working.params.width <= 0.0
            || studio.working.params.height <= 0.0
            || studio.working.params.thickness <= 0.0
        {
            studio.notify("Kích thước cánh phải lớn hơn 0 mm trước khi xác nhận.", true);
            return;
        }

        let mut prepared_tpl = studio.working.clone();
        if prepared_tpl.name.trim().is_empty() && !item.door_code.trim().is_empty() {
            prepared_tpl.name = item.door_code.trim().to_string();
        }

        let actor = actor_name_from_cloud(cloud);
        let ts = now_vn_timestamp();
        if persist {
            self.store.set_item_confirmed(
                &ok,
                &item,
                idx,
                true,
                Some(prepared_tpl.clone()),
                &actor,
                &ts,
            );
        } else {
            self.store.set_item_confirmed_no_io(
                &ok,
                &item,
                idx,
                true,
                Some(prepared_tpl.clone()),
                &actor,
                &ts,
            );
        }

        let badge_code = if snapshot.order_code.trim().is_empty() {
            "Đơn mới"
        } else {
            snapshot.order_code.trim()
        };

        if item.qty > 0.0 {
            let qty_usize = item.qty.round().max(1.0) as usize;
            let material = resolve_item_nesting_material(&snapshot, &item);
            let tracking = orders
                .active_tracking
                .as_ref()
                .filter(|t| snapshot.id > 0 && t.order.id == snapshot.id);
            let tracked_labels =
                tracking.map(|tr| build_qr_labels_from_tracking(tr, &cloud.api_base));
            let unit_labels = if let (Some(tr), Some(lbls)) = (tracking, tracked_labels.as_ref()) {
                let matching: Vec<_> = tr
                    .units
                    .iter()
                    .zip(lbls.iter())
                    .filter(|(u, _)| u.item_stt == item.stt)
                    .map(|(_, l)| l.clone())
                    .collect();
                if !matching.is_empty() {
                    matching
                } else {
                    build_item_wing_labels(
                        &snapshot,
                        badge_code,
                        &item,
                        prepared_tpl.params.width,
                        prepared_tpl.params.height,
                        &cloud.api_base,
                    )
                }
            } else {
                build_item_wing_labels(
                    &snapshot,
                    badge_code,
                    &item,
                    prepared_tpl.params.width,
                    prepared_tpl.params.height,
                    &cloud.api_base,
                )
            };

            nesting.upsert_order_door_in_queue(
                order_item_queue_id(&ok, &item_k),
                studio,
                &prepared_tpl,
                &material,
                qty_usize,
                (snapshot.id > 0).then_some(snapshot.id),
                badge_code.to_string(),
                unit_labels,
            );
            nesting.active_order_summary = Some(format!(
                "Đơn: {} · {} ({} cánh)",
                badge_code,
                snapshot.customer_name.trim(),
                nesting.total_queue_pieces()
            ));
        }

        let stt = if item.stt > 0 { item.stt } else { idx + 1 };
        let (done_cnt, total_cnt) = self.store.progress_counts(&snapshot);
        if let Some(next_idx) = snapshot
            .items
            .iter()
            .enumerate()
            .find(|(i, it)| !self.store.is_item_done(&ok, it, *i))
            .map(|(i, _)| i)
        {
            self.select_item_for_production(next_idx, studio);
            let next_stt = snapshot.items[next_idx].stt;
            let next_num = if next_stt > 0 { next_stt } else { next_idx + 1 };
            studio.notify(
                format!(
                    "✓ Đã xác nhận dòng #{stt} ({done_cnt}/{total_cnt}) · Chuyển tiếp sang dòng #{next_num}."
                ),
                false,
            );
        } else {
            studio.notify(
                format!(
                    "✓ Đã xác nhận hoàn thành đủ {done_cnt}/{total_cnt} dòng của đơn {badge_code} và đồng bộ Nesting & Gcode."
                ),
                false,
            );
        }
    }

    pub fn enter_order(&mut self, order: &CloudOrder, studio: &mut StudioState) {
        let ok = order_key(order);
        let first_idx = order
            .items
            .iter()
            .enumerate()
            .find(|(idx, it)| !self.store.is_item_done(&ok, it, *idx))
            .map(|(idx, _)| idx)
            .or_else(|| (!order.items.is_empty()).then_some(0));

        self.mode = ProductionEntryMode::OrderWorkspace {
            order_key: ok,
            snapshot: order.clone(),
        };
        self.checklist_open = true;
        self.checklist_filter = ChecklistFilter::All;

        if let Some(idx) = first_idx {
            self.select_item_for_production(idx, studio);
        } else {
            self.active_item_key = None;
            studio.set_active_tab(AppTab::Production);
            let ref_order = if order.order_code.trim().is_empty() {
                "đơn hiện tại"
            } else {
                order.order_code.trim()
            };
            studio.notify(
                format!("Đã mở {} trong Tab Sản Xuất (chưa có dòng cửa).", ref_order),
                false,
            );
        }
    }

    pub fn enter_order_from_handoff(&mut self, order: &CloudOrder, item_idx: usize) {
        let ok = order_key(order);
        let active_k = order
            .items
            .get(item_idx)
            .map(|it| stable_item_key(it, item_idx))
            .or_else(|| {
                order
                    .items
                    .first()
                    .map(|it| stable_item_key(it, 0))
            });
        self.mode = ProductionEntryMode::OrderWorkspace {
            order_key: ok,
            snapshot: order.clone(),
        };
        self.active_item_key = active_k;
        self.checklist_open = true;
    }

    pub fn leave_to_gate(&mut self, studio: &mut StudioState) {
        self.mode = ProductionEntryMode::OrderGate;
        self.active_item_key = None;
        studio.draw_stage = DrawStage::Idle;
        studio.job_modal.open = false;
    }

    pub fn sync_with_orders(
        &mut self,
        orders: &mut CloudOrderState,
        studio: &mut StudioState,
    ) {
        let prev_sig = self.active_order_spec_sig();

        for ev in orders.checklist_events.drain(..) {
            match ev {
                OrderChecklistSyncEvent::Saved(saved) => {
                    let old_code_key = OrderProcessStore::order_key(0, &saved.order_code);
                    if let Some(new_key) = self.store.migrate_saved_order(&saved)
                        && let ProductionEntryMode::OrderWorkspace {
                            order_key: cur_key,
                            snapshot,
                        } = &mut self.mode
                        && (*cur_key == old_code_key || *cur_key == "draft" || *cur_key == new_key)
                    {
                        if let Some(prev_item_k) = self.active_item_key.as_ref()
                            && let Some((idx, it)) = saved
                                .items
                                .iter()
                                .enumerate()
                                .find(|(idx, it)| slot_item_key(it, *idx) == *prev_item_k)
                        {
                            self.active_item_key = Some(stable_item_key(it, idx));
                        }
                        *cur_key = new_key;
                        *snapshot = saved;
                    }
                }
                OrderChecklistSyncEvent::Deleted(del_id) => {
                    self.store.remove_order(del_id);
                    let del_key = OrderProcessStore::order_key(del_id, "");
                    if let ProductionEntryMode::OrderWorkspace {
                        order_key: cur_key, ..
                    } = &self.mode
                        && *cur_key == del_key
                    {
                        self.leave_to_gate(studio);
                        studio.notify(
                            format!("Đơn #{del_id} đã bị xóa. Đã quay về danh sách chọn đơn."),
                            true,
                        );
                    }
                }
            }
        }

        if let Some((ord, item_idx)) = orders.pending_production_open.take() {
            self.enter_order_from_handoff(&ord, item_idx);
        }

        if let ProductionEntryMode::OrderWorkspace {
            order_key: cur_key,
            snapshot,
        } = &mut self.mode
        {
            if (orders.is_editing || orders.draft.id == 0) && order_key(&orders.draft) == *cur_key
            {
                *snapshot = orders.draft.clone();
            } else if let Some(live) = orders.orders.iter().find(|o| order_key(o) == *cur_key) {
                *snapshot = live.clone();
            }
        }

        let cur_sig = self.active_order_spec_sig();
        if cur_sig.is_some() && cur_sig != prev_sig {
            self.enforce_active_order_specs(studio);
        }
    }
}

fn draw_progress_bar(ui: &mut egui::Ui, width: f32, height: f32, ratio: f32, all_done: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let p = ui.painter();
    let r = CornerRadius::same((height * 0.5).round() as u8);
    p.rect_filled(rect, r, Color32::from_rgb(0xE2, 0xE8, 0xF0));
    let clamped = if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if clamped > 0.0 {
        let fill_w = (rect.width() * clamped).max(height);
        let fill_rect = Rect::from_min_size(
            rect.min,
            egui::vec2(fill_w.min(rect.width()), rect.height()),
        );
        let fill_c = if all_done { COLOR_GOOD } else { COLOR_PRIMARY };
        p.rect_filled(fill_rect, r, fill_c);
    }
}

fn format_item_dims_line(order: &CloudOrder, item: &CloudOrderItem) -> String {
    let (cw, ch) = resolve_item_production_dims(order, item)
        .unwrap_or((item.opening_w.max(0.0), item.opening_h.max(0.0)));
    format!("{} × {} mm", fmt_dim_or_zero(cw), fmt_dim_or_zero(ch))
}

pub fn draw_production_order_gate(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    orders: &mut CloudOrderState,
    cloud: &CloudSyncState,
    studio: &mut StudioState,
    gate: &mut ProductionOrderGateState,
) {
    if !gate.auto_fetch_attempted
        && orders.orders.is_empty()
        && !orders.busy
        && cloud.is_unlocked()
    {
        gate.auto_fetch_attempted = true;
        orders.start_fetch(ctx, cloud);
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(COLOR_BG)
                .inner_margin(Margin::same(16)),
        )
        .show(ui, |ui| {
            let avail_w = ui.available_width().max(560.0);
            let card_w = avail_w.min(1180.0);

            egui::Frame::new()
                .fill(COLOR_PANEL)
                .stroke(Stroke::new(1.0, COLOR_LINE))
                .corner_radius(8)
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.set_width(card_w);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            brand_text(
                                "SẢN XUẤT — CHỌN ĐƠN HÀNG ĐỂ MỞ CỬA SỔ THIẾT KẾ",
                                13.5,
                            )
                            .color(COLOR_BRAND_RED),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(mn_secondary_button("Thiết kế tự do (không gắn đơn)", 10.5))
                                .clicked()
                            {
                                gate.mode = ProductionEntryMode::FreeStudio;
                                gate.active_item_key = None;
                            }
                            if ui
                                .add(mn_secondary_button("← Sang Tab Đơn Hàng", 10.5))
                                .clicked()
                            {
                                studio.set_active_tab(AppTab::OrderInfo);
                            }
                            if ui
                                .add_enabled(
                                    !orders.busy && cloud.is_unlocked(),
                                    mn_primary_button(
                                        if orders.busy { "Đang tải..." } else { "↻ Tải lại đơn" },
                                        10.5,
                                    ),
                                )
                                .clicked()
                            {
                                orders.start_fetch(ctx, cloud);
                            }
                        });
                    });

                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(
                            "Chọn đúng đơn hàng cần gia công để mở không gian thiết kế 2D CAD và theo dõi danh sách các dòng cửa đã làm / còn cần làm.",
                        )
                        .size(11.5)
                        .color(COLOR_MUTED),
                    );

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut gate.gate_search)
                                .hint_text("Tìm mã đơn, khách hàng, SĐT, công trình...")
                                .desired_width(280.0),
                        );
                        for (code, lbl) in [
                            ("ALL", "Tất cả"),
                            ("new", "Mới lên đơn"),
                            ("in_production", "Đang SX"),
                            ("completed", "Hoàn thành"),
                            ("cancelled", "Đã hủy"),
                        ] {
                            let active = gate.gate_status_filter == code;
                            let btn = if active {
                                mn_primary_button(lbl, 10.5)
                            } else {
                                mn_secondary_button(lbl, 10.5)
                            };
                            if ui.add(btn).clicked() {
                                gate.gate_status_filter = code.to_string();
                            }
                        }
                    });
                });

            ui.add_space(10.0);

            let mut list: Vec<(CloudOrder, bool)> =
                orders.orders.iter().cloned().map(|o| (o, false)).collect();
            let has_local_draft = orders.draft.id == 0
                && (!orders.draft.order_code.trim().is_empty()
                    || !orders.draft.customer_name.trim().is_empty()
                    || !orders.draft.items.is_empty());
            if has_local_draft {
                list.insert(0, (orders.draft.clone(), true));
            }

            let q = gate.gate_search.trim().to_lowercase();
            let st_f = gate.gate_status_filter.as_str();
            let filtered: Vec<(CloudOrder, bool)> = list
                .into_iter()
                .filter(|(ord, _)| {
                    if st_f != "ALL" && ord.status != st_f {
                        return false;
                    }
                    if q.is_empty() {
                        return true;
                    }
                    ord.order_code.to_lowercase().contains(&q)
                        || ord.customer_name.to_lowercase().contains(&q)
                        || ord.customer_phone.to_lowercase().contains(&q)
                        || ord.project_name.to_lowercase().contains(&q)
                })
                .collect();

            egui::ScrollArea::vertical()
                .id_salt("prod_order_gate_vscroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if filtered.is_empty() {
                        egui::Frame::new()
                            .fill(COLOR_PANEL)
                            .stroke(Stroke::new(1.0, COLOR_LINE))
                            .corner_radius(8)
                            .inner_margin(Margin::symmetric(18, 22))
                            .show(ui, |ui| {
                                ui.set_width(card_w);
                                let msg = if !cloud.is_unlocked() {
                                    "Chưa đăng nhập / kích hoạt tài khoản Cloud để tải danh sách đơn hàng từ Server."
                                } else if orders.busy {
                                    "Đang tải danh sách đơn hàng từ Server..."
                                } else if orders.orders.is_empty() {
                                    "Chưa có đơn hàng nào được tải về. Nhấn '↻ Tải lại đơn', tạo đơn ở Tab 1 hoặc mở 'Thiết kế tự do'."
                                } else {
                                    "Không có đơn hàng nào khớp bộ lọc hiện tại."
                                };
                                ui.label(bold_text(msg, 12.0).color(COLOR_INK));
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    if cloud.is_unlocked()
                                        && ui
                                            .add_enabled(!orders.busy, mn_primary_button("↻ Tải lại đơn", 11.0))
                                            .clicked()
                                    {
                                        orders.start_fetch(ctx, cloud);
                                    }
                                    if ui
                                        .add(mn_secondary_button("← Tạo / Mở đơn ở Tab 1", 11.0))
                                        .clicked()
                                    {
                                        studio.set_active_tab(AppTab::OrderInfo);
                                    }
                                    if ui
                                        .add(mn_secondary_button("Thiết kế tự do (CAD)", 11.0))
                                        .clicked()
                                    {
                                        gate.mode = ProductionEntryMode::FreeStudio;
                                        gate.active_item_key = None;
                                    }
                                });
                            });
                        return;
                    }

                    for (idx, (ord, is_draft)) in filtered.iter().enumerate() {
                        let (done_cnt, total_cnt) = gate.store.progress_counts(ord);
                        let ratio = progress_ratio(done_cnt, total_cnt);
                        let all_done = total_cnt > 0 && done_cnt == total_cnt;
                        let (st_lbl, st_bg, st_fg) = status_label_color(&ord.status);
                        let total_sets: f64 = ord.items.iter().map(|i| i.qty.max(0.0)).sum();

                        ui.push_id(("gate_order_card", idx, ord.id), |ui| {
                            egui::Frame::new()
                                .fill(COLOR_PANEL)
                                .stroke(Stroke::new(
                                    1.0,
                                    if all_done { COLOR_GOOD } else { COLOR_LINE },
                                ))
                                .corner_radius(7)
                                .inner_margin(Margin::symmetric(14, 10))
                                .show(ui, |ui| {
                                    ui.set_width(card_w);
                                    ui.horizontal(|ui| {
                                        let code_lbl = if ord.order_code.trim().is_empty() {
                                            "(Đơn nháp chưa có mã)".to_string()
                                        } else {
                                            ord.order_code.trim().to_string()
                                        };
                                        ui.label(brand_text(code_lbl, 12.5).color(COLOR_PRIMARY));

                                        if *is_draft {
                                            egui::Frame::new()
                                                .fill(Color32::from_rgb(0xFF, 0xFB, 0xEB))
                                                .stroke(Stroke::new(
                                                    1.0,
                                                    Color32::from_rgb(0xF5, 0x9E, 0x0B),
                                                ))
                                                .corner_radius(4)
                                                .inner_margin(Margin::symmetric(6, 2))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        bold_text("ĐƠN NHÁP", 9.5).color(
                                                            Color32::from_rgb(0xB4, 0x53, 0x09),
                                                        ),
                                                    );
                                                });
                                        }

                                        egui::Frame::new()
                                            .fill(st_bg)
                                            .corner_radius(4)
                                            .inner_margin(Margin::symmetric(7, 2))
                                            .show(ui, |ui| {
                                                ui.label(bold_text(st_lbl, 10.0).color(st_fg));
                                            });

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(mn_primary_button("Mở sản xuất →", 11.0))
                                                    .clicked()
                                                {
                                                    gate.enter_order(ord, studio);
                                                }
                                                let prog_txt = if total_cnt == 0 {
                                                    "0/0 dòng".to_string()
                                                } else if all_done {
                                                    format!("✓ Hoàn thành {done_cnt}/{total_cnt}")
                                                } else {
                                                    let remain = total_cnt.saturating_sub(done_cnt);
                                                    format!("Đã làm {done_cnt}/{total_cnt} · Còn {remain}")
                                                };
                                                let prog_bg = if all_done {
                                                    Color32::from_rgb(0xDC, 0xFC, 0xE7)
                                                } else if done_cnt > 0 {
                                                    COLOR_PRIMARY_SOFT
                                                } else {
                                                    COLOR_PANEL_SUB
                                                };
                                                let prog_fg = if all_done {
                                                    COLOR_GOOD
                                                } else if done_cnt > 0 {
                                                    COLOR_PRIMARY
                                                } else {
                                                    COLOR_MUTED
                                                };
                                                egui::Frame::new()
                                                    .fill(prog_bg)
                                                    .stroke(Stroke::new(1.0, COLOR_LINE))
                                                    .corner_radius(4)
                                                    .inner_margin(Margin::symmetric(8, 3))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            bold_text(prog_txt, 10.5).color(prog_fg),
                                                        );
                                                    });
                                                draw_progress_bar(ui, 92.0, 8.0, ratio, all_done);
                                            },
                                        );
                                    });

                                    ui.add_space(4.0);
                                    let cust = if ord.customer_name.trim().is_empty() {
                                        "Chưa nhập khách hàng"
                                    } else {
                                        ord.customer_name.trim()
                                    };
                                    let proj = if ord.project_name.trim().is_empty() {
                                        String::new()
                                    } else {
                                        format!(" · CT: {}", ord.project_name.trim())
                                    };
                                    let deliv = if ord.delivery_date.trim().is_empty() {
                                        String::new()
                                    } else {
                                        format!(" · Giao: {}", ord.delivery_date.trim())
                                    };
                                    let summary = format!(
                                        "KH: {cust}{proj}{deliv} · {} dòng cửa · {} bộ",
                                        ord.items.len(),
                                        fmt_dim_or_zero(total_sets)
                                    );
                                    ui.label(
                                        egui::RichText::new(summary).size(11.5).color(COLOR_MUTED),
                                    );
                                });
                        });
                        ui.add_space(6.0);
                    }
                });
        });
}

pub fn draw_production_order_header_bar(
    ui: &mut egui::Ui,
    _cloud: &CloudSyncState,
    studio: &mut StudioState,
    gate: &mut ProductionOrderGateState,
) {
    let top_resp = egui::Panel::top("prod_active_order_bar")
        .frame(
            egui::Frame::new()
                .fill(COLOR_PANEL)
                .inner_margin(Margin::symmetric(10, 5)),
        )
        .exact_size(38.0)
        .show(ui, |ui| {
            let mut go_gate = false;

            ui.horizontal(|ui| {
                if ui
                    .add(mn_secondary_button("← Đổi đơn hàng", 10.5))
                    .clicked()
                {
                    go_gate = true;
                }

                match &gate.mode {
                    ProductionEntryMode::FreeStudio => {
                        ui.label(
                            bold_text(
                                "Chế độ thiết kế tự do (không gắn đơn hàng)",
                                11.5,
                            )
                            .color(COLOR_MUTED),
                        );
                    }
                    ProductionEntryMode::OrderWorkspace {
                        order_key: _ok,
                        snapshot,
                    } => {
                        let code_txt = if snapshot.order_code.trim().is_empty() {
                            "ĐƠN NHÁP"
                        } else {
                            snapshot.order_code.trim()
                        };
                        ui.label(brand_text(code_txt, 12.0).color(COLOR_BRAND_RED));
                        if !snapshot.customer_name.trim().is_empty() {
                            ui.label(
                                bold_text(snapshot.customer_name.trim(), 11.5).color(COLOR_INK),
                            );
                        }
                        let (st_lbl, st_bg, st_fg) = status_label_color(&snapshot.status);
                        egui::Frame::new()
                            .fill(st_bg)
                            .corner_radius(4)
                            .inner_margin(Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(bold_text(st_lbl, 9.5).color(st_fg));
                            });

                        let (done_cnt, total_cnt) = gate.store.progress_counts(snapshot);
                        let ratio = progress_ratio(done_cnt, total_cnt);
                        let all_done = total_cnt > 0 && done_cnt == total_cnt;

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let drawer_lbl = if gate.checklist_open {
                                format!("▾ Danh sách cửa ({done_cnt}/{total_cnt})")
                            } else {
                                format!("▸ Danh sách cửa ({done_cnt}/{total_cnt})")
                            };
                            if ui.add(mn_secondary_button(&drawer_lbl, 10.5)).clicked() {
                                gate.checklist_open = !gate.checklist_open;
                                studio.fit_requested = true;
                            }

                            let remain = total_cnt.saturating_sub(done_cnt);
                            let prog_lbl = if total_cnt == 0 {
                                "0/0 dòng".to_string()
                            } else if all_done {
                                format!("✓ Hoàn thành {done_cnt}/{total_cnt}")
                            } else {
                                format!("Đã làm {done_cnt}/{total_cnt} · Còn {remain}")
                            };
                            ui.label(
                                bold_text(
                                    prog_lbl,
                                    10.5,
                                )
                                .color(if all_done { COLOR_GOOD } else { COLOR_PRIMARY }),
                            );
                            draw_progress_bar(ui, 84.0, 7.0, ratio, all_done);
                        });
                    }
                    ProductionEntryMode::OrderGate => {}
                }
            });

            if go_gate {
                gate.leave_to_gate(studio);
            }
        })
        .response;

    ui.painter().hline(
        top_resp.rect.x_range(),
        top_resp.rect.bottom(),
        Stroke::new(1.0, COLOR_LINE),
    );
}

pub fn draw_production_checklist_panel(
    ui: &mut egui::Ui,
    _ctx: &egui::Context,
    cloud: &CloudSyncState,
    studio: &mut StudioState,
    nesting: &mut NestingGcodeState,
    gate: &mut ProductionOrderGateState,
) {
    if !gate.checklist_open {
        return;
    }
    let ProductionEntryMode::OrderWorkspace {
        order_key: ok,
        snapshot,
    } = &gate.mode
    else {
        return;
    };

    let ok = ok.clone();
    let snapshot = snapshot.clone();
    let (done_cnt, total_cnt) = gate.store.progress_counts(&snapshot);
    let remain_cnt = total_cnt.saturating_sub(done_cnt);

    egui::Panel::right("prod_order_checklist_panel")
        .frame(
            egui::Frame::new()
                .fill(Color32::from_rgb(233, 238, 244))
                .inner_margin(Margin {
                    left: 0,
                    right: 7,
                    top: 6,
                    bottom: 10,
                }),
        )
        .resizable(true)
        .default_size(248.0)
        .min_size(205.0)
        .max_size(340.0)
        .show(ui, |ui| {
            with_locked_panel_rect(ui, |ui| {
                let card_h = ui.available_height().max(180.0);
                egui::Frame::new()
                    .fill(COLOR_PANEL)
                    .stroke(Stroke::new(1.0, COLOR_LINE_DARK))
                    .corner_radius(6)
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        let inner_w = ui.available_width().max(170.0);
                        ui.set_width(inner_w);
                        ui.set_min_height((card_h - 18.0).max(160.0));

                        ui.horizontal(|ui| {
                            ui.label(
                                brand_text("DANH SÁCH CỬA", 11.0).color(COLOR_PRIMARY),
                            );
                            egui::Frame::new()
                                .fill(if total_cnt > 0 && done_cnt == total_cnt {
                                    Color32::from_rgb(0xDC, 0xFC, 0xE7)
                                } else {
                                    COLOR_PRIMARY_SOFT
                                })
                                .corner_radius(4)
                                .inner_margin(Margin::symmetric(6, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        bold_text(format!("{done_cnt}/{total_cnt}"), 10.0).color(
                                            if total_cnt > 0 && done_cnt == total_cnt {
                                                COLOR_GOOD
                                            } else {
                                                COLOR_PRIMARY
                                            },
                                        ),
                                    );
                                });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(mn_secondary_button("✕", 10.0))
                                        .on_hover_text("Thu gọn danh sách cửa")
                                        .clicked()
                                    {
                                        gate.checklist_open = false;
                                        studio.fit_requested = true;
                                    }
                                },
                            );
                        });

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for (filt, lbl) in [
                                (ChecklistFilter::All, format!("Tất cả ({total_cnt})")),
                                (ChecklistFilter::Pending, format!("Còn ({remain_cnt})")),
                                (ChecklistFilter::Done, format!("Xong ({done_cnt})")),
                            ] {
                                let active = gate.checklist_filter == filt;
                                let btn = if active {
                                    mn_primary_button(&lbl, 9.5)
                                } else {
                                    mn_secondary_button(&lbl, 9.5)
                                };
                                if ui.add(btn).clicked() {
                                    gate.checklist_filter = filt;
                                }
                            }
                        });

                        ui.add_space(5.0);
                        let (div_rect, _) =
                            ui.allocate_exact_size(egui::vec2(inner_w, 1.0), Sense::hover());
                        ui.painter()
                            .rect_filled(div_rect, CornerRadius::ZERO, COLOR_LINE);
                        ui.add_space(5.0);

                        if snapshot.items.is_empty() {
                            ui.label(
                                egui::RichText::new(
                                    "Đơn chưa có dòng cửa nào (0/0). Thêm dòng ở Tab Thông Tin Đơn Hàng.",
                                )
                                .size(11.0)
                                .color(COLOR_MUTED),
                            );
                            return;
                        }

                        let mut clicked_select: Option<usize> = None;
                        let mut clicked_undo: Option<(CloudOrderItem, usize)> = None;

                        let footer_hint_h = 22.0;
                        let list_h = (ui.available_height() - footer_hint_h).max(90.0);

                        egui::ScrollArea::vertical()
                            .id_salt("prod_order_checklist_vscroll")
                            .max_height(list_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let card_w = (ui.available_width() - 2.0).max(160.0);
                                let mut visible_count = 0usize;
                                for (idx, item) in snapshot.items.iter().enumerate() {
                                    let item_k = stable_item_key(item, idx);
                                    let is_done = gate.store.is_item_done(&ok, item, idx);
                                    match gate.checklist_filter {
                                        ChecklistFilter::All => {}
                                        ChecklistFilter::Pending if is_done => continue,
                                        ChecklistFilter::Done if !is_done => continue,
                                        _ => {}
                                    }
                                    visible_count += 1;
                                    let is_active =
                                        gate.active_item_key.as_deref() == Some(item_k.as_str());

                                    let (bg, border) = if is_done {
                                        (
                                            Color32::from_rgb(0xF0, 0xFD, 0xF4),
                                            if is_active {
                                                Color32::from_rgb(0x16, 0xA3, 0x4A)
                                            } else {
                                                Color32::from_rgb(0xBB, 0xF7, 0xD0)
                                            },
                                        )
                                    } else if is_active {
                                        (COLOR_PRIMARY_SOFT, COLOR_PRIMARY)
                                    } else {
                                        (COLOR_PANEL_SUB, COLOR_LINE)
                                    };

                                    ui.push_id(&item_k, |ui| {
                                        egui::Frame::new()
                                            .fill(bg)
                                            .stroke(Stroke::new(
                                                if is_active { 1.5 } else { 1.0 },
                                                border,
                                            ))
                                            .corner_radius(5)
                                            .inner_margin(Margin::symmetric(8, 6))
                                            .show(ui, |ui| {
                                                let item_inner_w = (card_w - 18.0).max(140.0);
                                                ui.set_width(item_inner_w);

                                                let stt = if item.stt > 0 {
                                                    item.stt
                                                } else {
                                                    idx + 1
                                                };
                                                let (icon_txt, icon_c) = if is_done {
                                                    ("✓", COLOR_GOOD)
                                                } else if is_active {
                                                    ("▶", COLOR_PRIMARY)
                                                } else {
                                                    ("○", COLOR_MUTED)
                                                };
                                                let door_lbl = if item.door_code.trim().is_empty() {
                                                    "(Chưa đặt tên mẫu)"
                                                } else {
                                                    item.door_code.trim()
                                                };
                                                let dims_txt =
                                                    format_item_dims_line(&snapshot, item);
                                                let qty_txt =
                                                    format!("SL: {}", fmt_dim_or_zero(item.qty));
                                                let color_part = if item.color_code.trim().is_empty()
                                                {
                                                    String::new()
                                                } else {
                                                    format!(" · {}", item.color_code.trim())
                                                };

                                                let right_w = if is_done { 54.0 } else { 36.0 };
                                                let left_w = (item_inner_w - right_w - 6.0).max(80.0);

                                                ui.horizontal(|ui| {
                                                    let left_resp = ui.allocate_ui_with_layout(
                                                        egui::vec2(left_w, 34.0),
                                                        egui::Layout::top_down(egui::Align::Min),
                                                        |ui| {
                                                            ui.set_width(left_w);
                                                            ui.set_max_width(left_w);
                                                            ui.spacing_mut().item_spacing.y = 2.0;

                                                            ui.horizontal(|ui| {
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        bold_text(icon_txt, 11.0)
                                                                            .color(icon_c),
                                                                    )
                                                                    .selectable(false),
                                                                );
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        bold_text(
                                                                            format!("#{stt} {door_lbl}"),
                                                                            11.0,
                                                                        )
                                                                        .color(if is_done {
                                                                            COLOR_GOOD
                                                                        } else {
                                                                            COLOR_PRIMARY
                                                                        }),
                                                                    )
                                                                    .truncate()
                                                                    .selectable(false),
                                                                );
                                                            });

                                                            ui.add(
                                                                egui::Label::new(
                                                                    egui::RichText::new(format!(
                                                                        "{dims_txt} · {qty_txt}{color_part}"
                                                                    ))
                                                                    .size(10.5)
                                                                    .color(COLOR_INK),
                                                                )
                                                                .truncate()
                                                                .selectable(false),
                                                            );
                                                        },
                                                    );
                                                    let click_resp = left_resp
                                                        .response
                                                        .interact(Sense::click())
                                                        .on_hover_cursor(
                                                            egui::CursorIcon::PointingHand,
                                                        );
                                                    if click_resp.clicked() {
                                                        clicked_select = Some(idx);
                                                    }

                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if is_done {
                                                                if ui
                                                                    .add(mn_secondary_button(
                                                                        "↩", 9.5,
                                                                    ))
                                                                    .on_hover_text("Bỏ xác nhận")
                                                                    .clicked()
                                                                {
                                                                    clicked_undo =
                                                                        Some((item.clone(), idx));
                                                                }
                                                                ui.label(
                                                                    bold_text("✓", 11.5)
                                                                        .color(COLOR_GOOD),
                                                                );
                                                            } else {
                                                                ui.label(
                                                                    bold_text(
                                                                        if is_active {
                                                                            "Đang vẽ"
                                                                        } else {
                                                                            "Chờ"
                                                                        },
                                                                        9.5,
                                                                    )
                                                                    .color(if is_active {
                                                                        COLOR_PRIMARY
                                                                    } else {
                                                                        COLOR_MUTED
                                                                    }),
                                                                );
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                    });
                                    ui.add_space(3.0);
                                }

                                if visible_count == 0 {
                                    ui.label(
                                        egui::RichText::new("Không có dòng cửa nào trong mục lọc.")
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                    );
                                }
                            });

                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Chọn cánh → Chọn mẫu / CAD → Bấm Xác Nhận")
                                .size(10.0)
                                .color(COLOR_MUTED),
                        );

                        if let Some(idx) = clicked_select {
                            gate.select_item_for_production(idx, studio);
                        }
                        if let Some((item, idx)) = clicked_undo {
                            let actor = actor_name_from_cloud(cloud);
                            let ts = now_vn_timestamp();
                            let item_k = stable_item_key(&item, idx);
                            gate.store
                                .set_item_confirmed(&ok, &item, idx, false, None, &actor, &ts);
                            nesting.remove_queue_item_by_id(
                                &order_item_queue_id(&ok, &item_k),
                                studio,
                            );
                            let stt = if item.stt > 0 { item.stt } else { idx + 1 };
                            studio.notify(
                                format!("Đã bỏ xác nhận dòng #{stt} ({}).", item.door_code.trim()),
                                false,
                            );
                        }
                    });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item(id: i64, stt: usize, code: &str, w: f64, h: f64) -> CloudOrderItem {
        CloudOrderItem {
            id,
            stt,
            door_code: code.to_string(),
            opening_w: w,
            opening_h: h,
            qty: 1.0,
            ..Default::default()
        }
    }

    fn sample_order(id: i64, code: &str, items: Vec<CloudOrderItem>) -> CloudOrder {
        CloudOrder {
            id,
            order_code: code.to_string(),
            items,
            ..Default::default()
        }
    }

    #[test]
    fn keys_handle_server_ids_draft_and_duplicate_rows() {
        let srv = sample_item(901, 1, "Cửa phẳng", 900.0, 2200.0);
        assert_eq!(stable_item_key(&srv, 0), "item:901");

        let dup_a = sample_item(0, 1, "Cửa phẳng", 900.0, 2200.0);
        let dup_b = sample_item(0, 1, "Cửa phẳng", 900.0, 2200.0);
        assert_ne!(stable_item_key(&dup_a, 0), stable_item_key(&dup_b, 1));

        let ord_srv = sample_order(42, "DH-01", vec![srv]);
        assert_eq!(order_key(&ord_srv), "id:42");
        let ord_code = sample_order(0, "dh-01", vec![]);
        assert_eq!(order_key(&ord_code), "code:DH-01");
        let ord_draft = sample_order(0, "", vec![]);
        assert_eq!(order_key(&ord_draft), "draft");
    }

    #[test]
    fn progress_handles_zero_items_and_ignores_orphan_keys() {
        let mut store = ProductionChecklistStore::default();
        let empty = sample_order(10, "DH-EMPTY", vec![]);
        assert_eq!(store.progress_counts(&empty), (0, 0));
        assert_eq!(progress_ratio(0, 0), 0.0);

        let item1 = sample_item(101, 1, "Cửa phẳng", 900.0, 2200.0);
        let item_removed = sample_item(102, 2, "Cửa CNC", 850.0, 2100.0);
        let ord = sample_order(10, "DH-10", vec![item1.clone(), item_removed.clone()]);
        let ok = order_key(&ord);
        store.set_item_done_no_io(&ok, &item1, 0, true, "NV1", "2026-12-14 10:00");
        store.set_item_done_no_io(&ok, &item_removed, 1, true, "NV1", "2026-12-14 10:01");
        assert_eq!(store.progress_counts(&ord), (2, 2));

        let shrunk = sample_order(10, "DH-10", vec![item1]);
        assert_eq!(store.progress_counts(&shrunk), (1, 1));
    }

    #[test]
    fn atomic_store_roundtrip_and_prune_on_uncheck() {
        let tmp = std::env::temp_dir().join(format!(
            "chinhuei_prod_checklist_test_{}.json",
            std::process::id()
        ));
        let _ = fs::remove_file(&tmp);

        let mut store = ProductionChecklistStore::default();
        let mut it = sample_item(55, 1, "Cửa phẳng", 0.0, 0.0);
        it.qty = 0.0; // Value = 0 preserved
        let ord = sample_order(77, "DH-77", vec![it.clone()]);
        let ok = order_key(&ord);

        store.set_item_done_no_io(&ok, &it, 0, true, "Tho A", "2026-12-14 11:00");
        save_store_to_path(&tmp, &store);

        let loaded = load_store_from_path(&tmp);
        assert!(loaded.is_item_done(&ok, &it, 0));
        assert_eq!(loaded.progress_counts(&ord), (1, 1));

        let mut cleared = loaded;
        cleared.set_item_done_no_io(&ok, &it, 0, false, "Tho A", "2026-12-14 11:05");
        assert!(!cleared.is_item_done(&ok, &it, 0));
        assert!(cleared.orders.is_empty());

        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn migrate_saved_order_preserves_done_marks_and_updates_active_workspace() {
        let mut gate = ProductionOrderGateState::load_initial();
        gate.store = ProductionChecklistStore::default();

        let d0 = sample_item(0, 1, "Cửa phẳng", 900.0, 2200.0);
        let d1 = sample_item(0, 2, "Cửa CNC", 850.0, 2150.0);
        let draft_ord = sample_order(0, "CH-NEW", vec![d0.clone(), d1.clone()]);
        let draft_ok = order_key(&draft_ord);

        gate.store
            .set_item_done_no_io(&draft_ok, &d1, 1, true, "Tho B", "2026-12-14 09:30");
        gate.mode = ProductionEntryMode::OrderWorkspace {
            order_key: draft_ok.clone(),
            snapshot: draft_ord,
        };
        gate.active_item_key = Some(stable_item_key(&d1, 1));

        let s0 = sample_item(501, 1, "Cửa phẳng", 900.0, 2200.0);
        let s1 = sample_item(502, 2, "Cửa CNC", 850.0, 2150.0);
        let saved = sample_order(88, "CH-NEW", vec![s0.clone(), s1.clone()]);
        let (new_key_opt, _) = gate.store.migrate_saved_order_no_io(&saved);
        let new_key = new_key_opt.unwrap();
        assert_eq!(new_key, "id:88");
        assert!(!gate.store.orders.contains_key(&draft_ok));
        assert!(!gate.store.is_item_done(&new_key, &s0, 0));
        assert!(gate.store.is_item_done(&new_key, &s1, 1));
    }

    #[test]
    fn deleted_order_removes_record_and_resets_gate() {
        let mut gate = ProductionOrderGateState::load_initial();
        gate.store = ProductionChecklistStore::default();
        let mut studio = StudioState::load_initial();

        let it = sample_item(301, 1, "Cửa phẳng", 900.0, 2200.0);
        let ord = sample_order(99, "CH-99", vec![it.clone()]);
        let ok = order_key(&ord);
        gate.store
            .set_item_done_no_io(&ok, &it, 0, true, "Tho C", "2026-12-14 10:15");
        gate.mode = ProductionEntryMode::OrderWorkspace {
            order_key: ok.clone(),
            snapshot: ord,
        };
        gate.active_item_key = Some("item:301".into());

        let mut orders = CloudOrderState::new();
        orders
            .checklist_events
            .push(OrderChecklistSyncEvent::Deleted(99));
        gate.sync_with_orders(&mut orders, &mut studio);

        assert!(gate.is_gate_open());
        assert!(gate.active_item_key.is_none());
        assert!(!gate.store.orders.contains_key(&ok));
    }

    #[test]
    fn tab1_handoff_unlocks_gate_directly_to_target_item() {
        let mut gate = ProductionOrderGateState::load_initial();
        gate.store = ProductionChecklistStore::default();
        let mut studio = StudioState::load_initial();

        let i0 = sample_item(11, 1, "Cửa phẳng", 900.0, 2200.0);
        let i1 = sample_item(12, 2, "Cửa CNC", 860.0, 2150.0);
        let ord = sample_order(15, "CH-15", vec![i0, i1]);

        let mut orders = CloudOrderState::new();
        orders.pending_production_open = Some((ord, 1));
        gate.sync_with_orders(&mut orders, &mut studio);

        assert!(!gate.is_gate_open());
        assert_eq!(gate.active_item_key.as_deref(), Some("item:12"));
    }

    #[test]
    fn enforce_active_order_specs_preserves_order_dims_after_template_switch() {
        let mut gate = ProductionOrderGateState::load_initial();
        gate.store = ProductionChecklistStore::default();
        let mut studio = StudioState::load_initial();

        let mut item = sample_item(201, 1, "CH-PHANG-02", 900.0, 2200.0);
        item.wall_thick = 150.0;
        let ord = CloudOrder {
            id: 21,
            order_code: "CH-21".into(),
            frame_thick: 27.0,
            tech_gap: 7.0,
            floor_gap: 10.0,
            hinge_gap: 4.0,
            lock_gap: 4.0,
            items: vec![item],
            ..Default::default()
        };
        gate.enter_order(&ord, &mut studio);
        let (exp_w, exp_h) = resolve_item_production_dims(&ord, &ord.items[0]).unwrap();
        assert_eq!(studio.working.name, "CH-PHANG-02");
        assert!((studio.working.params.width - exp_w).abs() < 1e-6);
        assert!((studio.working.params.height - exp_h).abs() < 1e-6);
        assert!((studio.working.params.frame_depth - 160.0).abs() < 1e-6);

        // User picks another template on the left panel with completely different dims
        if studio.templates.len() > 1 {
            studio.select_template(1);
        }
        studio.working.name = "T01 - Cửa phẳng nẹp kim loại 1 sọc".into();
        studio.working.params.width = 777.0;
        studio.working.params.height = 1999.0;
        studio.working.params.frame_depth = 100.0;

        gate.enforce_active_order_specs(&mut studio);
        assert_eq!(studio.working.name, "CH-PHANG-02");
        assert!((studio.working.params.width - exp_w).abs() < 1e-6);
        assert!((studio.working.params.height - exp_h).abs() < 1e-6);
        assert!((studio.working.params.frame_depth - 160.0).abs() < 1e-6);
    }

    #[test]
    fn confirm_active_item_saves_standard_template_and_upserts_nesting_without_duplicates() {
        let mut gate = ProductionOrderGateState::load_initial();
        gate.store = ProductionChecklistStore::default();
        let mut studio = StudioState::load_initial();
        let mut nesting = NestingGcodeState::from_loaded(Vec::new(), 0, String::new());
        let cloud = CloudSyncState::new(eframe::egui::Context::default());
        let orders = CloudOrderState::new();

        let mut i1 = sample_item(301, 1, "CH-PHANG-02", 900.0, 2200.0);
        i1.qty = 3.0;
        let i2 = sample_item(302, 2, "CH-CNC-03", 850.0, 2150.0);
        let ord = sample_order(30, "CH-30", vec![i1.clone(), i2.clone()]);
        let ok = order_key(&ord);

        gate.enter_order(&ord, &mut studio);
        studio.working.params.thickness = 42.0;
        gate.confirm_active_item_inner(&mut studio, &mut nesting, &cloud, &orders, false);

        assert!(gate.store.is_item_done(&ok, &i1, 0));
        let saved = gate.store.saved_template(&ok, &i1, 0).expect("saved template");
        assert_eq!(saved.name, "CH-PHANG-02");
        assert_eq!(nesting.queue.len(), 1);
        assert_eq!(nesting.queue[0].qty, 3);
        assert_eq!(gate.active_item_key.as_deref(), Some("item:302"));

        // Re-select #1 and re-confirm -> updates same queue slot instead of duplicating
        gate.select_item_for_production(0, &mut studio);
        gate.confirm_active_item_inner(&mut studio, &mut nesting, &cloud, &orders, false);
        assert_eq!(nesting.queue.len(), 1);
        assert_eq!(nesting.queue[0].qty, 3);
    }

    #[test]
    fn select_confirmed_item_restores_saved_standard_template() {
        let mut gate = ProductionOrderGateState::load_initial();
        gate.store = ProductionChecklistStore::default();
        let mut studio = StudioState::load_initial();
        let mut nesting = NestingGcodeState::from_loaded(Vec::new(), 0, String::new());
        let cloud = CloudSyncState::new(eframe::egui::Context::default());
        let orders = CloudOrderState::new();

        let i1 = sample_item(401, 1, "T01", 920.0, 2220.0);
        let i2 = sample_item(402, 2, "W1", 850.0, 2100.0);
        let ord = sample_order(40, "CH-40", vec![i1, i2]);

        gate.enter_order(&ord, &mut studio);
        studio.working.params.thickness = 44.0;
        let orig_shapes = studio.working.shapes.len();
        assert!(orig_shapes > 0);
        if let Some(first_shape) = studio.working.shapes.first().cloned() {
            let mut extra = first_shape;
            extra.id = "custom_cad_line_test".into();
            studio.working.shapes.push(extra);
        }
        gate.confirm_active_item_inner(&mut studio, &mut nesting, &cloud, &orders, false);
        assert_eq!(gate.active_item_key.as_deref(), Some("item:402"));

        // Switch back to item #1 -> restores saved standard template with custom line + 44mm thickness
        gate.select_item_for_production(0, &mut studio);
        assert_eq!(studio.working.name, "T01");
        assert!((studio.working.params.thickness - 44.0).abs() < 1e-6);
        assert_eq!(studio.working.shapes.len(), orig_shapes + 1);
    }

    #[test]
    fn order_and_production_opening_dims_match_zero_drift() {
        let mut gate = ProductionOrderGateState::load_initial();
        gate.store = ProductionChecklistStore::default();
        let mut studio = StudioState::load_initial();
        let mut nesting = NestingGcodeState::from_loaded(Vec::new(), 0, String::new());
        let cloud = CloudSyncState::new(eframe::egui::Context::default());
        let mut orders = CloudOrderState::new();

        // Case (a)/(b): Row 1 (906x2194, wall 150 -> KB 160) and Row 2 (910x2210, wall 120 -> KB 122)
        let mut i1 = sample_item(501, 1, "CH-PHANG-02", 906.0, 2194.0);
        i1.wall_thick = 150.0;
        let mut i2 = sample_item(502, 2, "Cửa phẳng hút huỳnh (Huỳnh cổ điển 6 ô)", 910.0, 2210.0);
        i2.wall_thick = 120.0;

        let ord = CloudOrder {
            id: 50,
            order_code: "CH-50".into(),
            frame_thick: 27.0,
            tech_gap: 7.0,
            floor_gap: 10.0,
            hinge_gap: 4.0,
            lock_gap: 4.0,
            items: vec![i1, i2],
            ..Default::default()
        };

        gate.enter_order(&ord, &mut studio);
        assert_eq!(studio.working.params.opening_dims(), (906.0, 2194.0));
        assert!((studio.working.params.width - 830.0).abs() < 1e-6);
        assert!((studio.working.params.height - 2150.0).abs() < 1e-6);
        assert!((studio.working.params.frame_depth - 160.0).abs() < 1e-6);

        // Switch to row #2 -> must display Ô chờ 910x2210, Cánh 834x2166, KB 122
        gate.select_item_for_production(1, &mut studio);
        assert_eq!(studio.working.params.opening_dims(), (910.0, 2210.0));
        assert!((studio.working.params.width - 834.0).abs() < 1e-6);
        assert!((studio.working.params.height - 2166.0).abs() < 1e-6);
        assert!((studio.working.params.frame_depth - 122.0).abs() < 1e-6);

        // Simulate picking legacy library template (dk=42, kh=3) then enforcing specs
        studio.working.params.frame_width = 42.0;
        studio.working.params.gap = 3.0;
        gate.enforce_active_order_specs(&mut studio);
        assert_eq!(studio.working.params.opening_dims(), (910.0, 2210.0));
        assert_eq!(studio.working.params.frame_width, 27.0);
        assert_eq!(studio.working.params.tech_gap, 7.0);

        // Save confirmed template, then mutate order factory params (30/5/12/3/5) live in draft
        studio.working.params.thickness = 45.0;
        gate.confirm_active_item_inner(&mut studio, &mut nesting, &cloud, &orders, false);
        // Switch back to item #2 after confirming all (remains on #2 since #1 is undone -> re-select #2)
        gate.select_item_for_production(1, &mut studio);
        orders.draft = ord.clone();
        orders.draft.frame_thick = 30.0;
        orders.draft.tech_gap = 5.0;
        orders.draft.floor_gap = 12.0;
        orders.draft.hinge_gap = 3.0;
        orders.draft.lock_gap = 5.0;
        orders.is_editing = true;
        gate.sync_with_orders(&mut orders, &mut studio);
        assert!((studio.working.params.width - 832.0).abs() < 1e-6);
        assert!((studio.working.params.height - 2163.0).abs() < 1e-6);
        assert_eq!(studio.working.params.opening_dims(), (910.0, 2210.0));
        assert!((studio.working.params.thickness - 45.0).abs() < 1e-6);

        // Reload saved_template from store -> picks up updated factory params while keeping thickness=45
        gate.select_item_for_production(0, &mut studio);
        gate.select_item_for_production(1, &mut studio);
        assert!((studio.working.params.width - 832.0).abs() < 1e-6);
        assert!((studio.working.params.height - 2163.0).abs() < 1e-6);
        assert_eq!(studio.working.params.opening_dims(), (910.0, 2210.0));
        assert!((studio.working.params.thickness - 45.0).abs() < 1e-6);

        // Case Value = 0 (0/0/0/0/0) -> zero deductions preserved
        orders.draft.frame_thick = 0.0;
        orders.draft.tech_gap = 0.0;
        orders.draft.floor_gap = 0.0;
        orders.draft.hinge_gap = 0.0;
        orders.draft.lock_gap = 0.0;
        gate.sync_with_orders(&mut orders, &mut studio);
        assert_eq!(studio.working.params.frame_width, 0.0);
        assert_eq!(studio.working.params.tech_gap, 0.0);
        assert_eq!(studio.working.params.floor_gap, 0.0);
        assert_eq!(studio.working.params.hinge_gap, 0.0);
        assert_eq!(studio.working.params.lock_gap, 0.0);
        assert_eq!(studio.working.params.opening_deductions(), (0.0, 0.0));
        assert_eq!(studio.working.params.opening_dims(), (910.0, 2210.0));
    }
}
