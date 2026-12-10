#![forbid(unsafe_code)]

pub mod auth;
pub mod error;
pub mod roles;
pub mod sync;
pub mod workflow;

pub const SCHEMA_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::error::ProtocolError;
    use crate::roles::{
        ClientSource, Role, StepPermissionGrant, UserStatus, can_operate_step, can_qc_step,
    };
    use crate::sync::{ActorSnapshot, SyncEventEnvelope, WsServerMessage};
    use crate::workflow::{
        CHINHUEI_APP_ID_DESKTOP, CHINHUEI_APP_ID_WEB, CHINHUEI_COMPOSITE_7_STEPS,
        CHINHUEI_DEFAULT_WORKFLOW_ID, QcResult, StepAction, StepStatus, apply_step_transition,
        default_chinhuei_workflow_template,
    };
    use crate::SCHEMA_VERSION;

    #[test]
    fn chinhuei_composite_workflow_has_7_ordered_steps() {
        assert_eq!(CHINHUEI_COMPOSITE_7_STEPS.len(), 7);
        for (idx, step) in CHINHUEI_COMPOSITE_7_STEPS.iter().enumerate() {
            assert_eq!(step.step_no as usize, idx + 1);
            assert_eq!(step.code, format!("B{}", idx + 1));
            assert!(step.requires_qc);
        }
        let tpl = default_chinhuei_workflow_template();
        assert_eq!(tpl.id, CHINHUEI_DEFAULT_WORKFLOW_ID);
        assert_eq!(tpl.step_count, 7);
        assert!(tpl.is_default);
        assert_eq!(tpl.steps.len(), 7);
    }

    #[test]
    fn valid_happy_path_and_qc_rework_defect_transitions() {
        let start = apply_step_transition(StepStatus::Ready, true, &StepAction::Start).unwrap();
        assert_eq!(start.next_status, StepStatus::InProgress);

        let finish_qc =
            apply_step_transition(StepStatus::InProgress, true, &StepAction::Finish).unwrap();
        assert_eq!(finish_qc.next_status, StepStatus::WaitingQc);
        assert!(!finish_qc.unlock_next_step);

        let finish_no_qc =
            apply_step_transition(StepStatus::InProgress, false, &StepAction::Finish).unwrap();
        assert_eq!(finish_no_qc.next_status, StepStatus::Completed);
        assert!(finish_no_qc.unlock_next_step);

        let qc_pass = apply_step_transition(
            StepStatus::WaitingQc,
            true,
            &StepAction::SubmitQc {
                result: QcResult::Pass,
                defect_code: None,
                note: String::new(),
            },
        )
        .unwrap();
        assert_eq!(qc_pass.next_status, StepStatus::Completed);
        assert!(qc_pass.unlock_next_step);

        let qc_rework = apply_step_transition(
            StepStatus::WaitingQc,
            true,
            &StepAction::SubmitQc {
                result: QcResult::NotPassed,
                defect_code: None,
                note: "Cạnh cánh bị xước".into(),
            },
        )
        .unwrap();
        assert_eq!(qc_rework.next_status, StepStatus::Rework);
        assert!(qc_rework.increment_attempt);

        let restart = apply_step_transition(StepStatus::Rework, true, &StepAction::Start).unwrap();
        assert_eq!(restart.next_status, StepStatus::InProgress);

        let qc_defect = apply_step_transition(
            StepStatus::WaitingQc,
            true,
            &StepAction::SubmitQc {
                result: QcResult::Defect,
                defect_code: Some("CHIP_EDGE".into()),
                note: "Mẻ góc nghiêm trọng".into(),
            },
        )
        .unwrap();
        assert_eq!(qc_defect.next_status, StepStatus::BlockedDefect);
        assert!(qc_defect.block_work_item);

        let resolved = apply_step_transition(
            StepStatus::BlockedDefect,
            true,
            &StepAction::ResolveDefect {
                note: "Đã thay phôi mới".into(),
            },
        )
        .unwrap();
        assert_eq!(resolved.next_status, StepStatus::Rework);
        assert!(resolved.increment_attempt);
        assert!(resolved.unblock_work_item);
    }

    #[test]
    fn invalid_transitions_and_missing_qc_notes_fail() {
        assert_eq!(
            apply_step_transition(StepStatus::Locked, true, &StepAction::Start),
            Err(ProtocolError::StepLocked)
        );

        assert_eq!(
            apply_step_transition(
                StepStatus::WaitingQc,
                true,
                &StepAction::SubmitQc {
                    result: QcResult::NotPassed,
                    defect_code: None,
                    note: "   ".into(),
                }
            ),
            Err(ProtocolError::NoteRequiredForQc)
        );

        assert_eq!(
            apply_step_transition(
                StepStatus::WaitingQc,
                true,
                &StepAction::SubmitQc {
                    result: QcResult::Defect,
                    defect_code: None,
                    note: "   ".into(),
                }
            ),
            Err(ProtocolError::NoteRequiredForQc)
        );

        assert_eq!(
            apply_step_transition(
                StepStatus::WaitingQc,
                true,
                &StepAction::SubmitQc {
                    result: QcResult::Defect,
                    defect_code: Some("   ".into()),
                    note: "Vỡ phôi".into(),
                }
            ),
            Err(ProtocolError::DefectCodeRequired)
        );

        assert!(matches!(
            apply_step_transition(StepStatus::Ready, true, &StepAction::Finish),
            Err(ProtocolError::InvalidTransition { .. })
        ));
    }

    #[test]
    fn rbac_checks_status_role_and_wildcard_grants() {
        let grants = vec![StepPermissionGrant {
            app_id: "*".into(),
            workflow_id: CHINHUEI_DEFAULT_WORKFLOW_ID.into(),
            step_no: 3,
            can_operate: true,
            can_qc: false,
        }];

        assert!(!can_operate_step(
            Role::Admin,
            UserStatus::Pending,
            &[],
            CHINHUEI_APP_ID_WEB,
            CHINHUEI_DEFAULT_WORKFLOW_ID,
            1
        ));
        assert!(can_operate_step(
            Role::Admin,
            UserStatus::Active,
            &[],
            CHINHUEI_APP_ID_WEB,
            CHINHUEI_DEFAULT_WORKFLOW_ID,
            7
        ));
        assert!(can_operate_step(
            Role::Operator,
            UserStatus::Active,
            &grants,
            CHINHUEI_APP_ID_DESKTOP,
            CHINHUEI_DEFAULT_WORKFLOW_ID,
            3
        ));
        assert!(!can_operate_step(
            Role::Operator,
            UserStatus::Active,
            &grants,
            CHINHUEI_APP_ID_DESKTOP,
            CHINHUEI_DEFAULT_WORKFLOW_ID,
            4
        ));
        assert!(!can_qc_step(
            Role::Operator,
            UserStatus::Active,
            &grants,
            CHINHUEI_APP_ID_DESKTOP,
            CHINHUEI_DEFAULT_WORKFLOW_ID,
            3
        ));

        let qc_grants = vec![StepPermissionGrant {
            app_id: CHINHUEI_APP_ID_DESKTOP.into(),
            workflow_id: CHINHUEI_DEFAULT_WORKFLOW_ID.into(),
            step_no: 3,
            can_operate: false,
            can_qc: true,
        }];
        assert!(can_qc_step(
            Role::Qc,
            UserStatus::Active,
            &qc_grants,
            CHINHUEI_APP_ID_DESKTOP,
            CHINHUEI_DEFAULT_WORKFLOW_ID,
            3
        ));
        assert!(!can_qc_step(
            Role::Qc,
            UserStatus::Active,
            &qc_grants,
            CHINHUEI_APP_ID_WEB,
            CHINHUEI_DEFAULT_WORKFLOW_ID,
            3
        ));
    }

    #[test]
    fn sync_envelope_json_roundtrip() {
        let env = SyncEventEnvelope {
            schema_ver: SCHEMA_VERSION,
            seq: 42,
            event_id: "evt_01".into(),
            workspace_id: "default".into(),
            app_id: CHINHUEI_APP_ID_DESKTOP.into(),
            event_type: "QC_SUBMITTED".into(),
            entity_type: "work_item_step".into(),
            entity_id: "step_3".into(),
            version: 5,
            actor: ActorSnapshot {
                user_id: "u_1".into(),
                email: "qc@chinhuei.vn".into(),
                name: "QC 01".into(),
                role: Role::Qc,
            },
            client_source: ClientSource::PcDesktop,
            payload: json!({ "result": "NOT_PASSED", "note": "Mẻ cạnh" }),
            ts: "2026-12-08T10:50:00Z".into(),
        };

        let msg = WsServerMessage::Event(env);
        let serialized = serde_json::to_string(&msg).unwrap();
        let deserialized: WsServerMessage = serde_json::from_str(&serialized).unwrap();
        assert_eq!(msg, deserialized);
    }

    #[test]
    fn google_claims_validation_rules() {
        use crate::auth::{GoogleIdTokenClaims, validate_google_claims};

        let base = GoogleIdTokenClaims {
            iss: "https://accounts.google.com".into(),
            aud: "client_123".into(),
            sub: "sub_1".into(),
            email: "user@gmail.com".into(),
            email_verified: true,
            name: Some("User".into()),
            picture: None,
            exp: 2_000_000_000,
        };

        assert_eq!(
            validate_google_claims(&base, "client_123", 1_900_000_000),
            Ok(())
        );

        let mut wrong_aud = base.clone();
        wrong_aud.aud = "other".into();
        assert!(matches!(
            validate_google_claims(&wrong_aud, "client_123", 1_900_000_000),
            Err(ProtocolError::InvalidToken(_))
        ));

        let mut wrong_iss = base.clone();
        wrong_iss.iss = "https://evil.example".into();
        assert!(matches!(
            validate_google_claims(&wrong_iss, "client_123", 1_900_000_000),
            Err(ProtocolError::InvalidToken(_))
        ));

        let mut unverified = base.clone();
        unverified.email_verified = false;
        assert!(matches!(
            validate_google_claims(&unverified, "client_123", 1_900_000_000),
            Err(ProtocolError::Forbidden(_))
        ));

        let mut expired = base.clone();
        expired.exp = 1_800_000_000;
        assert_eq!(
            validate_google_claims(&expired, "client_123", 1_900_000_000),
            Err(ProtocolError::TokenExpired)
        );
    }

    #[test]
    fn workflow_and_delta_dtos_roundtrip() {
        use crate::sync::SyncDeltaResponse;
        use crate::workflow::{
            CreateWorkItemRequest, QrCheckinMode, QrCheckinRequest, SaveWorkflowTemplateRequest,
            StepActionRequest, WorkflowStepInput,
        };

        let create_req = CreateWorkItemRequest {
            code: "CH-2026-001".into(),
            title: "Cửa Composite Phòng Ngủ".into(),
            app_id: Some(CHINHUEI_APP_ID_DESKTOP.into()),
            workflow_id: Some(CHINHUEI_DEFAULT_WORKFLOW_ID.into()),
            external_ref: Some("ch_order_1".into()),
            metadata_json: Some(json!({"sheets": 4})),
        };
        let s = serde_json::to_string(&create_req).unwrap();
        let back: CreateWorkItemRequest = serde_json::from_str(&s).unwrap();
        assert_eq!(create_req, back);

        let qc_req: StepActionRequest = serde_json::from_str(
            r#"{"expected_version":2,"action":"SUBMIT_QC","result":"NOT_PASSED","defect_code":null,"note":"Mẻ cạnh","app_id":"chinhuei_door_studio","device_id":"PC-1"}"#,
        )
        .unwrap();
        assert_eq!(qc_req.expected_version, 2);
        assert!(matches!(
            qc_req.action,
            StepAction::SubmitQc {
                result: QcResult::NotPassed,
                ..
            }
        ));

        let delta = SyncDeltaResponse {
            workspace_id: "default".into(),
            since_seq: 0,
            latest_seq: 0,
            events: vec![],
        };
        let ds = serde_json::to_string(&delta).unwrap();
        let dback: SyncDeltaResponse = serde_json::from_str(&ds).unwrap();
        assert_eq!(delta, dback);

        let wf = SaveWorkflowTemplateRequest {
            id: None,
            name: "Quy trình 4 bước".into(),
            description: Some("Test".into()),
            steps: vec![WorkflowStepInput {
                code: "B1".into(),
                title: "Cắt".into(),
                requires_qc: false,
            }],
        };
        let wfs = serde_json::to_string(&wf).unwrap();
        let wf_back: SaveWorkflowTemplateRequest = serde_json::from_str(&wfs).unwrap();
        assert_eq!(wf, wf_back);

        let qr_req = QrCheckinRequest {
            qr_code: "https://chinhuei-workflow-api.example.workers.dev/?qr=qr_stp_123".into(),
            mode: Some(QrCheckinMode::Auto),
            defect_code: None,
            note: None,
            app_id: None,
            device_id: None,
        };
        let qrs = serde_json::to_string(&qr_req).unwrap();
        let qr_back: QrCheckinRequest = serde_json::from_str(&qrs).unwrap();
        assert_eq!(qr_req, qr_back);

        use crate::auth::PasswordLoginRequest;
        let pw_req = PasswordLoginRequest {
            username: "admin".into(),
            password: "admin".into(),
            client_source: ClientSource::PcDesktop,
            device_id: Some("PC-1".into()),
        };
        let pws = serde_json::to_string(&pw_req).unwrap();
        let pw_back: PasswordLoginRequest = serde_json::from_str(&pws).unwrap();
        assert_eq!(pw_req, pw_back);
    }
}
