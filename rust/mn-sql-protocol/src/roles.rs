#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Role {
    Admin,
    Manager,
    Operator,
    Qc,
    Viewer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UserStatus {
    Pending,
    Active,
    Suspended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ClientSource {
    Web,
    PcDesktop,
    SketchupPlugin,
    External,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepPermissionGrant {
    pub app_id: String,
    pub workflow_id: String,
    pub step_no: u8,
    pub can_operate: bool,
    pub can_qc: bool,
}

fn has_grant(
    grants: &[StepPermissionGrant],
    app_id: &str,
    workflow_id: &str,
    step_no: u8,
    check: impl Fn(&StepPermissionGrant) -> bool,
) -> bool {
    grants.iter().any(|g| {
        (g.app_id == "*" || g.app_id == app_id)
            && (g.workflow_id == "*" || g.workflow_id == workflow_id)
            && g.step_no == step_no
            && check(g)
    })
}

pub fn can_operate_step(
    role: Role,
    status: UserStatus,
    grants: &[StepPermissionGrant],
    app_id: &str,
    workflow_id: &str,
    step_no: u8,
) -> bool {
    if status != UserStatus::Active {
        return false;
    }
    match role {
        Role::Admin => true,
        Role::Manager | Role::Operator => {
            has_grant(grants, app_id, workflow_id, step_no, |g| g.can_operate)
        }
        Role::Qc | Role::Viewer => false,
    }
}

pub fn can_qc_step(
    role: Role,
    status: UserStatus,
    grants: &[StepPermissionGrant],
    app_id: &str,
    workflow_id: &str,
    step_no: u8,
) -> bool {
    if status != UserStatus::Active {
        return false;
    }
    match role {
        Role::Admin => true,
        Role::Manager | Role::Qc => {
            has_grant(grants, app_id, workflow_id, step_no, |g| g.can_qc)
        }
        Role::Operator | Role::Viewer => false,
    }
}
