#![forbid(unsafe_code)]

use crate::config::{offline_store_path, write_atomic_json};
use crate::order_bridge::{ChinHueiDoorOrderMeta, parse_order_meta};
use mn_sql_protocol::roles::ClientSource;
use mn_sql_protocol::sync::SyncEventEnvelope;
use mn_sql_protocol::workflow::{
    AuditLogView, CHINHUEI_APP_ID_DESKTOP, CHINHUEI_DEFAULT_WORKFLOW_ID, QcRecordView, StepAction,
    StepStatus, WorkItemDetailResponse, WorkItemStatus, WorkItemStepView, WorkItemSummary,
    WorkflowTemplateView, apply_step_transition, default_chinhuei_workflow_template,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncCursor {
    pub last_seen_seq: i64,
}

impl SyncCursor {
    pub fn advance(&mut self, incoming_seq: i64) -> Result<(), i64> {
        if incoming_seq <= self.last_seen_seq {
            return Ok(());
        }
        if incoming_seq == self.last_seen_seq + 1 {
            self.last_seen_seq = incoming_seq;
            Ok(())
        } else {
            Err(self.last_seen_seq + 1)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalWorkflowStore {
    #[serde(default)]
    pub last_seen_seq: i64,
    #[serde(default)]
    pub workflows: Vec<WorkflowTemplateView>,
    #[serde(default)]
    pub work_items: Vec<WorkItemDetailResponse>,
    #[serde(default)]
    seq_counter: u64,
}

impl Default for LocalWorkflowStore {
    fn default() -> Self {
        Self {
            last_seen_seq: 0,
            workflows: vec![default_chinhuei_workflow_template()],
            work_items: Vec::new(),
            seq_counter: 1,
        }
    }
}

impl LocalWorkflowStore {
    pub fn load_default() -> Self {
        Self::load_from_path(&offline_store_path())
    }

    pub fn load_from_path(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut store: Self = serde_json::from_str(&raw).unwrap_or_default();
        if store.workflows.is_empty() {
            store.workflows.push(default_chinhuei_workflow_template());
        }
        if store.seq_counter == 0 {
            store.seq_counter = 1;
        }
        store
    }

    pub fn save_default(&self) -> Result<(), String> {
        write_atomic_json(&offline_store_path(), self)
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        write_atomic_json(path, self)
    }

    fn next_id(&mut self, prefix: &str) -> String {
        let n = self.seq_counter;
        self.seq_counter += 1;
        let ts = now_unix_secs();
        format!("{prefix}_{ts}_{n}")
    }

    pub fn active_workflow(&self, workflow_id: &str) -> WorkflowTemplateView {
        self.workflows
            .iter()
            .find(|w| w.id == workflow_id)
            .or_else(|| self.workflows.iter().find(|w| w.is_default))
            .or_else(|| self.workflows.first())
            .cloned()
            .unwrap_or_else(default_chinhuei_workflow_template)
    }

    pub fn upsert_workflows(&mut self, workflows: Vec<WorkflowTemplateView>) {
        if workflows.is_empty() {
            return;
        }
        self.workflows = workflows;
    }

    pub fn upsert_summaries(&mut self, summaries: Vec<WorkItemSummary>) {
        for s in summaries {
            if let Some(existing) = self
                .work_items
                .iter_mut()
                .find(|d| d.work_item.id == s.id || d.work_item.code == s.code)
            {
                existing.work_item = s;
            } else {
                let wf = self.active_workflow(&s.workflow_id);
                let steps = build_placeholder_steps(&s, &wf);
                self.work_items.push(WorkItemDetailResponse {
                    work_item: s,
                    steps,
                    qc_records: Vec::new(),
                    audit_logs: Vec::new(),
                });
            }
        }
        self.work_items
            .sort_by(|a, b| b.work_item.updated_at.cmp(&a.work_item.updated_at));
    }

    pub fn upsert_detail(&mut self, detail: WorkItemDetailResponse) {
        if let Some(existing) = self
            .work_items
            .iter_mut()
            .find(|d| d.work_item.id == detail.work_item.id)
        {
            *existing = detail;
        } else {
            self.work_items.insert(0, detail);
        }
    }

    pub fn get_detail(&self, id: &str) -> Option<&WorkItemDetailResponse> {
        self.work_items.iter().find(|d| d.work_item.id == id)
    }

    pub fn get_detail_mut(&mut self, id: &str) -> Option<&mut WorkItemDetailResponse> {
        self.work_items.iter_mut().find(|d| d.work_item.id == id)
    }

    pub fn create_local_order(
        &mut self,
        code: &str,
        title: &str,
        workflow_id: Option<&str>,
        meta: &ChinHueiDoorOrderMeta,
        actor_email: &str,
    ) -> Result<WorkItemDetailResponse, String> {
        let code = code.trim();
        let title = title.trim();
        if code.is_empty() || title.is_empty() {
            return Err("Mã lệnh và Tên hạng mục không được để trống.".into());
        }
        if self
            .work_items
            .iter()
            .any(|d| d.work_item.code.eq_ignore_ascii_case(code))
        {
            return Err(format!("Mã lệnh '{code}' đã tồn tại trong danh sách."));
        }

        let wf_id = workflow_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(CHINHUEI_DEFAULT_WORKFLOW_ID);
        let wf = self.active_workflow(wf_id);
        let wi_id = self.next_id("wi_local");
        let now = now_iso_utc();
        let qr_token = format!("qr_{wi_id}");

        let work_item = WorkItemSummary {
            id: wi_id.clone(),
            code: code.to_string(),
            title: title.to_string(),
            app_id: CHINHUEI_APP_ID_DESKTOP.to_string(),
            workflow_id: wf.id.clone(),
            external_ref: None,
            metadata_json: meta.to_json_value(),
            current_step: 1,
            status: WorkItemStatus::Open,
            version: 1,
            qr_token: Some(qr_token),
            created_by: Some(actor_email.to_string()),
            created_at: now.clone(),
            updated_at: now.clone(),
        };

        let mut steps = Vec::with_capacity(wf.steps.len());
        for s in &wf.steps {
            let st_id = format!("{wi_id}_s{}", s.step_no);
            steps.push(WorkItemStepView {
                id: st_id.clone(),
                work_item_id: wi_id.clone(),
                step_no: s.step_no,
                code: s.code.clone(),
                title: s.title.clone(),
                requires_qc: s.requires_qc,
                status: if s.step_no == 1 {
                    StepStatus::Ready
                } else {
                    StepStatus::Locked
                },
                attempt_no: 1,
                last_operator_id: None,
                last_operator_email: None,
                last_qc_result: None,
                last_qc_note: None,
                version: 1,
                qr_token: Some(format!("qr_{st_id}")),
                started_at: None,
                completed_at: None,
                updated_at: now.clone(),
            });
        }

        let log_id = self.next_id("aud_local");
        let audit = AuditLogView {
            id: log_id,
            work_item_id: Some(wi_id),
            step_no: Some(1),
            app_id: CHINHUEI_APP_ID_DESKTOP.to_string(),
            actor_user_id: "local".into(),
            actor_email: actor_email.to_string(),
            actor_name: "ChinHuei Local".into(),
            actor_role_snapshot: "ADMIN".into(),
            client_source: ClientSource::PcDesktop,
            device_id: None,
            action: "CREATE_WORK_ITEM_LOCAL".into(),
            before_json: None,
            after_json: Some(json!({ "code": code, "workflow_id": wf.id })),
            note: Some("Khởi tạo đơn hàng cục bộ".into()),
            created_at: now,
        };

        let detail = WorkItemDetailResponse {
            work_item,
            steps,
            qc_records: Vec::new(),
            audit_logs: vec![audit],
        };
        self.work_items.insert(0, detail.clone());
        Ok(detail)
    }

    pub fn update_local_order_meta(
        &mut self,
        work_item_id: &str,
        meta: &ChinHueiDoorOrderMeta,
    ) -> Result<(), String> {
        let Some(detail) = self.get_detail_mut(work_item_id) else {
            return Err("Không tìm thấy đơn hàng.".into());
        };
        detail.work_item.metadata_json = meta.to_json_value();
        detail.work_item.updated_at = now_iso_utc();
        detail.work_item.version += 1;
        Ok(())
    }

    pub fn delete_local_order(&mut self, work_item_id: &str) -> bool {
        let before = self.work_items.len();
        self.work_items.retain(|d| d.work_item.id != work_item_id);
        self.work_items.len() != before
    }

    pub fn apply_local_step_action(
        &mut self,
        work_item_id: &str,
        step_no: u8,
        action: &StepAction,
        actor_email: &str,
    ) -> Result<WorkItemDetailResponse, String> {
        let now = now_iso_utc();
        let qc_id = self.next_id("qc_local");
        let aud_id = self.next_id("aud_local");

        let Some(detail) = self.get_detail_mut(work_item_id) else {
            return Err("Không tìm thấy đơn hàng.".into());
        };
        let Some(step_idx) = detail.steps.iter().position(|s| s.step_no == step_no) else {
            return Err(format!("Không có bước {step_no} trong đơn hàng."));
        };

        let current_status = detail.steps[step_idx].status;
        let requires_qc = detail.steps[step_idx].requires_qc;
        let outcome = apply_step_transition(current_status, requires_qc, action)
            .map_err(|e| format!("Chuyển trạng thái không hợp lệ: {e}"))?;

        let step_id = detail.steps[step_idx].id.clone();
        let attempt_no = detail.steps[step_idx].attempt_no;

        {
            let step = &mut detail.steps[step_idx];
            step.status = outcome.next_status;
            step.version += 1;
            step.updated_at = now.clone();
            if outcome.increment_attempt {
                step.attempt_no += 1;
            }
            match action {
                StepAction::Start => {
                    if step.started_at.is_none() {
                        step.started_at = Some(now.clone());
                    }
                    step.last_operator_email = Some(actor_email.to_string());
                }
                StepAction::Finish => {
                    step.last_operator_email = Some(actor_email.to_string());
                    if outcome.next_status == StepStatus::Completed {
                        step.completed_at = Some(now.clone());
                    }
                }
                StepAction::SubmitQc {
                    result,
                    defect_code,
                    note,
                } => {
                    step.last_qc_result = Some(*result);
                    step.last_qc_note = if note.trim().is_empty() {
                        None
                    } else {
                        Some(note.clone())
                    };
                    if outcome.next_status == StepStatus::Completed {
                        step.completed_at = Some(now.clone());
                    }
                    detail.qc_records.insert(
                        0,
                        QcRecordView {
                            id: qc_id,
                            work_item_id: work_item_id.to_string(),
                            work_item_step_id: step_id,
                            step_no,
                            attempt_no,
                            result: *result,
                            defect_code: defect_code.clone(),
                            note: note.clone(),
                            inspector_id: "local".into(),
                            inspector_email: actor_email.to_string(),
                            client_source: ClientSource::PcDesktop,
                            created_at: now.clone(),
                        },
                    );
                }
                StepAction::ResolveDefect { note } => {
                    step.last_qc_note = Some(note.clone());
                }
            }
        }

        if outcome.unlock_next_step {
            let next_no = step_no + 1;
            if let Some(next_step) = detail.steps.iter_mut().find(|s| s.step_no == next_no) {
                if next_step.status == StepStatus::Locked {
                    next_step.status = StepStatus::Ready;
                    next_step.updated_at = now.clone();
                }
                detail.work_item.current_step = next_no;
            }
        }

        let all_done = detail
            .steps
            .iter()
            .all(|s| s.status == StepStatus::Completed);
        if outcome.block_work_item {
            detail.work_item.status = WorkItemStatus::BlockedDefect;
        } else if all_done {
            detail.work_item.status = WorkItemStatus::Completed;
        } else if outcome.unblock_work_item
            || matches!(action, StepAction::Start | StepAction::Finish)
        {
            detail.work_item.status = WorkItemStatus::InProgress;
        }

        detail.work_item.version += 1;
        detail.work_item.updated_at = now.clone();
        detail.audit_logs.insert(
            0,
            AuditLogView {
                id: aud_id,
                work_item_id: Some(work_item_id.to_string()),
                step_no: Some(step_no),
                app_id: CHINHUEI_APP_ID_DESKTOP.to_string(),
                actor_user_id: "local".into(),
                actor_email: actor_email.to_string(),
                actor_name: "ChinHuei Local".into(),
                actor_role_snapshot: "ADMIN".into(),
                client_source: ClientSource::PcDesktop,
                device_id: None,
                action: format!("STEP_{:?}", action),
                before_json: Some(json!({ "status": current_status })),
                after_json: Some(json!({ "status": outcome.next_status })),
                note: None,
                created_at: now,
            },
        );

        Ok(detail.clone())
    }

    pub fn apply_delta_events(&mut self, latest_seq: i64, events: &[SyncEventEnvelope]) -> Vec<String> {
        let mut touched_ids = Vec::new();
        for ev in events {
            if ev.seq > self.last_seen_seq {
                self.last_seen_seq = ev.seq;
            }
            if ev.entity_type == "work_item" || ev.entity_type == "work_item_step" {
                let wid = ev
                    .payload
                    .get("work_item_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&ev.entity_id)
                    .to_string();
                if !touched_ids.contains(&wid) {
                    touched_ids.push(wid);
                }
            }
        }
        if latest_seq > self.last_seen_seq {
            self.last_seen_seq = latest_seq;
        }
        touched_ids
    }

    pub fn active_order_meta(&self, work_item_id: &str) -> Option<ChinHueiDoorOrderMeta> {
        self.get_detail(work_item_id)
            .map(|d| parse_order_meta(&d.work_item.metadata_json))
    }
}

fn build_placeholder_steps(
    summary: &WorkItemSummary,
    wf: &WorkflowTemplateView,
) -> Vec<WorkItemStepView> {
    wf.steps
        .iter()
        .map(|s| {
            let status = if summary.status == WorkItemStatus::Completed
                || s.step_no < summary.current_step
            {
                StepStatus::Completed
            } else if s.step_no == summary.current_step {
                StepStatus::Ready
            } else {
                StepStatus::Locked
            };
            WorkItemStepView {
                id: format!("{}_s{}", summary.id, s.step_no),
                work_item_id: summary.id.clone(),
                step_no: s.step_no,
                code: s.code.clone(),
                title: s.title.clone(),
                requires_qc: s.requires_qc,
                status,
                attempt_no: 1,
                last_operator_id: None,
                last_operator_email: None,
                last_qc_result: None,
                last_qc_note: None,
                version: 1,
                qr_token: None,
                started_at: None,
                completed_at: None,
                updated_at: summary.updated_at.clone(),
            }
        })
        .collect()
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn now_iso_utc() -> String {
    let secs = now_unix_secs();
    format!("unix:{secs}")
}
