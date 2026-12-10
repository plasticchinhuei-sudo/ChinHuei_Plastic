use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::ProtocolError;
use crate::roles::ClientSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WorkItemStatus {
    Open,
    InProgress,
    BlockedDefect,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateWorkItemRequest {
    pub code: String,
    pub title: String,
    pub app_id: Option<String>,
    pub workflow_id: Option<String>,
    pub external_ref: Option<String>,
    pub metadata_json: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepActionRequest {
    pub expected_version: i64,
    #[serde(flatten)]
    pub action: StepAction,
    pub app_id: Option<String>,
    pub device_id: Option<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkItemSummary {
    pub id: String,
    pub code: String,
    pub title: String,
    pub app_id: String,
    pub workflow_id: String,
    pub external_ref: Option<String>,
    pub metadata_json: Value,
    pub current_step: u8,
    pub status: WorkItemStatus,
    pub version: i64,
    #[serde(default)]
    pub qr_token: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkItemStepView {
    pub id: String,
    pub work_item_id: String,
    pub step_no: u8,
    pub code: String,
    pub title: String,
    pub requires_qc: bool,
    pub status: StepStatus,
    pub attempt_no: i64,
    pub last_operator_id: Option<String>,
    pub last_operator_email: Option<String>,
    pub last_qc_result: Option<QcResult>,
    pub last_qc_note: Option<String>,
    pub version: i64,
    #[serde(default)]
    pub qr_token: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowStepInput {
    pub code: String,
    pub title: String,
    pub requires_qc: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowTemplateStepView {
    pub step_no: u8,
    pub code: String,
    pub title: String,
    pub requires_qc: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkflowTemplateView {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub step_count: u8,
    pub is_default: bool,
    pub steps: Vec<WorkflowTemplateStepView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveWorkflowTemplateRequest {
    pub id: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub steps: Vec<WorkflowStepInput>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum QrCheckinMode {
    Auto,
    Start,
    Finish,
    QcPass,
    QcNotPassed,
    QcDefect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QrCheckinRequest {
    pub qr_code: String,
    pub mode: Option<QrCheckinMode>,
    pub defect_code: Option<String>,
    pub note: Option<String>,
    pub app_id: Option<String>,
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QcRecordView {
    pub id: String,
    pub work_item_id: String,
    pub work_item_step_id: String,
    pub step_no: u8,
    pub attempt_no: i64,
    pub result: QcResult,
    pub defect_code: Option<String>,
    pub note: String,
    pub inspector_id: String,
    pub inspector_email: String,
    pub client_source: ClientSource,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditLogView {
    pub id: String,
    pub work_item_id: Option<String>,
    pub step_no: Option<u8>,
    pub app_id: String,
    pub actor_user_id: String,
    pub actor_email: String,
    pub actor_name: String,
    pub actor_role_snapshot: String,
    pub client_source: ClientSource,
    pub device_id: Option<String>,
    pub action: String,
    pub before_json: Option<Value>,
    pub after_json: Option<Value>,
    pub note: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkItemDetailResponse {
    pub work_item: WorkItemSummary,
    pub steps: Vec<WorkItemStepView>,
    pub qc_records: Vec<QcRecordView>,
    pub audit_logs: Vec<AuditLogView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StepStatus {
    Locked,
    Ready,
    InProgress,
    WaitingQc,
    Rework,
    BlockedDefect,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum QcResult {
    Pass,
    NotPassed,
    Defect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StepAction {
    Start,
    Finish,
    SubmitQc {
        result: QcResult,
        defect_code: Option<String>,
        note: String,
    },
    ResolveDefect {
        note: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepTransitionOutcome {
    pub next_status: StepStatus,
    pub unlock_next_step: bool,
    pub increment_attempt: bool,
    pub block_work_item: bool,
    pub unblock_work_item: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StandardStepDef {
    pub step_no: u8,
    pub code: &'static str,
    pub title: &'static str,
    pub requires_qc: bool,
}

pub const STANDARD_7_STEPS: [StandardStepDef; 7] = [
    StandardStepDef {
        step_no: 1,
        code: "B1",
        title: "Tiếp nhận & Khởi tạo lệnh",
        requires_qc: true,
    },
    StandardStepDef {
        step_no: 2,
        code: "B2",
        title: "Chuẩn bị vật tư / Phôi",
        requires_qc: true,
    },
    StandardStepDef {
        step_no: 3,
        code: "B3",
        title: "Gia công thô / Cắt",
        requires_qc: true,
    },
    StandardStepDef {
        step_no: 4,
        code: "B4",
        title: "Gia công tinh / Xử lý chi tiết",
        requires_qc: true,
    },
    StandardStepDef {
        step_no: 5,
        code: "B5",
        title: "Lắp ráp / Hoàn thiện",
        requires_qc: true,
    },
    StandardStepDef {
        step_no: 6,
        code: "B6",
        title: "Kiểm tra chất lượng tổng (QC Final)",
        requires_qc: true,
    },
    StandardStepDef {
        step_no: 7,
        code: "B7",
        title: "Đóng gói & Xuất xưởng",
        requires_qc: true,
    },
];

pub fn apply_step_transition(
    current: StepStatus,
    requires_qc: bool,
    action: &StepAction,
) -> Result<StepTransitionOutcome, ProtocolError> {
    if current == StepStatus::Locked {
        return Err(ProtocolError::StepLocked);
    }

    match (current, action) {
        (StepStatus::Ready | StepStatus::Rework, StepAction::Start) => Ok(StepTransitionOutcome {
            next_status: StepStatus::InProgress,
            unlock_next_step: false,
            increment_attempt: false,
            block_work_item: false,
            unblock_work_item: false,
        }),
        (StepStatus::InProgress, StepAction::Finish) => {
            if requires_qc {
                Ok(StepTransitionOutcome {
                    next_status: StepStatus::WaitingQc,
                    unlock_next_step: false,
                    increment_attempt: false,
                    block_work_item: false,
                    unblock_work_item: false,
                })
            } else {
                Ok(StepTransitionOutcome {
                    next_status: StepStatus::Completed,
                    unlock_next_step: true,
                    increment_attempt: false,
                    block_work_item: false,
                    unblock_work_item: false,
                })
            }
        }
        (
            StepStatus::WaitingQc,
            StepAction::SubmitQc {
                result: QcResult::Pass,
                ..
            },
        ) => Ok(StepTransitionOutcome {
            next_status: StepStatus::Completed,
            unlock_next_step: true,
            increment_attempt: false,
            block_work_item: false,
            unblock_work_item: false,
        }),
        (
            StepStatus::WaitingQc,
            StepAction::SubmitQc {
                result: QcResult::NotPassed,
                note,
                ..
            },
        ) => {
            if note.trim().is_empty() {
                return Err(ProtocolError::NoteRequiredForQc);
            }
            Ok(StepTransitionOutcome {
                next_status: StepStatus::Rework,
                unlock_next_step: false,
                increment_attempt: true,
                block_work_item: false,
                unblock_work_item: false,
            })
        }
        (
            StepStatus::WaitingQc,
            StepAction::SubmitQc {
                result: QcResult::Defect,
                defect_code,
                note,
            },
        ) => {
            if note.trim().is_empty() {
                return Err(ProtocolError::NoteRequiredForQc);
            }
            if defect_code
                .as_deref()
                .map(|c| c.trim().is_empty())
                .unwrap_or(true)
            {
                return Err(ProtocolError::DefectCodeRequired);
            }
            Ok(StepTransitionOutcome {
                next_status: StepStatus::BlockedDefect,
                unlock_next_step: false,
                increment_attempt: false,
                block_work_item: true,
                unblock_work_item: false,
            })
        }
        (StepStatus::BlockedDefect, StepAction::ResolveDefect { note }) => {
            if note.trim().is_empty() {
                return Err(ProtocolError::NoteRequiredForQc);
            }
            Ok(StepTransitionOutcome {
                next_status: StepStatus::Rework,
                unlock_next_step: false,
                increment_attempt: true,
                block_work_item: false,
                unblock_work_item: true,
            })
        }
        (from, act) => Err(ProtocolError::InvalidTransition {
            from,
            action: format!("{act:?}"),
        }),
    }
}
