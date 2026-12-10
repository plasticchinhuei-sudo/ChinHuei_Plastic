#![forbid(unsafe_code)]

pub mod client;
pub mod config;
pub mod offline_store;
pub mod order_bridge;

pub use mn_sql_protocol;

#[cfg(test)]
mod tests {
    use super::config::{MnSqlModuleConfig, load_config_from_path, write_atomic_json};
    use super::offline_store::{LocalWorkflowStore, SyncCursor};
    use super::order_bridge::{
        ChinHueiDoorOrderMeta, OrderCncSummary, OrderDoorLine, build_create_work_item_request,
        build_qr_url, expand_label_qr_template, parse_order_meta,
    };
    use mn_sql_protocol::workflow::{
        CHINHUEI_APP_ID_DESKTOP, CHINHUEI_DEFAULT_WORKFLOW_ID, QcResult, StepAction, StepStatus,
        WorkItemStatus,
    };
    use std::fs;
    use std::path::PathBuf;

    fn temp_test_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "chinhuei_mnsql_test_{}_{}.json",
            std::process::id(),
            name
        ))
    }

    #[test]
    fn config_preserves_value_zero_rules() {
        let path = temp_test_path("cfg_zero");
        let cfg = MnSqlModuleConfig {
            sync_enabled: 0,
            poll_interval_sec: 0,
            ..Default::default()
        };
        write_atomic_json(&path, &cfg).unwrap();
        let loaded = load_config_from_path(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(loaded.sync_enabled, 0);
        assert_eq!(loaded.poll_interval_sec, 0);
        assert_eq!(loaded.app_id, CHINHUEI_APP_ID_DESKTOP);
        assert_eq!(loaded.default_workflow_id, CHINHUEI_DEFAULT_WORKFLOW_ID);
    }

    #[test]
    fn order_bridge_roundtrip_and_qr_expansion() {
        let meta = ChinHueiDoorOrderMeta {
            customer_name: "Anh Hùng".into(),
            customer_phone: "0909123456".into(),
            project_address: "Quận 7, TP.HCM".into(),
            delivery_date: "2026-12-20".into(),
            notes: "Cửa Composite phủ Film".into(),
            doors: vec![OrderDoorLine {
                line_id: "L1".into(),
                template_id: "tpl_01".into(),
                template_name: "Cửa Phẳng Chỉ Nhôm".into(),
                material: "Composite ChinHuei".into(),
                width_mm: 900.0,
                height_mm: 2200.0,
                thickness_mm: 40.0,
                qty: 3,
                note: "Khóa điện tử".into(),
                template_snapshot: None,
            }],
            cnc_summary: Some(OrderCncSummary {
                sheet_count: 2,
                door_piece_count: 3,
                nc_files: vec!["T1.nc".into(), "T2.nc".into()],
                exported_at: "2026-12-08T12:00:00Z".into(),
            }),
        };

        let req = build_create_work_item_request(
            "CH-2026-009",
            "Đơn cửa anh Hùng",
            Some(CHINHUEI_DEFAULT_WORKFLOW_ID.into()),
            None,
            &meta,
        );
        assert_eq!(req.app_id.as_deref(), Some(CHINHUEI_APP_ID_DESKTOP));
        let parsed = parse_order_meta(req.metadata_json.as_ref().unwrap());
        assert_eq!(parsed.customer_name, "Anh Hùng");
        assert_eq!(parsed.total_door_qty(), 3);

        let qr_url = build_qr_url(
            "https://chinhuei-workflow-api.example.workers.dev/",
            "qr_wi_123",
        );
        assert_eq!(
            qr_url,
            "https://chinhuei-workflow-api.example.workers.dev/?qr=qr_wi_123"
        );

        let default_qr = expand_label_qr_template(
            "{sheet_id}_{part_id}",
            "S1",
            "P2",
            Some("CH-2026-009"),
            Some(&qr_url),
        );
        assert_eq!(default_qr, "S1_P2");

        let custom_qr = expand_label_qr_template(
            "{order_code}|{sheet_id}_{part_id}|{work_item_qr}",
            "S1",
            "P2",
            Some("CH-2026-009"),
            Some(&qr_url),
        );
        assert_eq!(custom_qr, format!("CH-2026-009|S1_P2|{qr_url}"));
    }

    #[test]
    fn offline_store_full_7_step_and_qc_rework_defect_cycle() {
        let mut store = LocalWorkflowStore::default();
        let meta = ChinHueiDoorOrderMeta {
            customer_name: "Khách Test".into(),
            ..Default::default()
        };
        let created = store
            .create_local_order(
                "CH-LOCAL-01",
                "Đơn thử nghiệm",
                None,
                &meta,
                "admin@chinhuei.vn",
            )
            .unwrap();
        let wi_id = created.work_item.id.clone();
        assert_eq!(created.steps.len(), 7);
        assert_eq!(created.steps[0].status, StepStatus::Ready);
        assert_eq!(created.steps[1].status, StepStatus::Locked);

        // Step 1: Start -> Finish -> QC NotPassed -> Rework -> Start -> Finish -> QC Defect -> Resolve -> Start -> Finish -> QC Pass
        store
            .apply_local_step_action(&wi_id, 1, &StepAction::Start, "op@chinhuei.vn")
            .unwrap();
        store
            .apply_local_step_action(&wi_id, 1, &StepAction::Finish, "op@chinhuei.vn")
            .unwrap();
        let after_np = store
            .apply_local_step_action(
                &wi_id,
                1,
                &StepAction::SubmitQc {
                    result: QcResult::NotPassed,
                    defect_code: None,
                    note: "Sai kích thước khung".into(),
                },
                "qc@chinhuei.vn",
            )
            .unwrap();
        assert_eq!(after_np.steps[0].status, StepStatus::Rework);
        assert_eq!(after_np.steps[0].attempt_no, 2);

        store
            .apply_local_step_action(&wi_id, 1, &StepAction::Start, "op@chinhuei.vn")
            .unwrap();
        store
            .apply_local_step_action(&wi_id, 1, &StepAction::Finish, "op@chinhuei.vn")
            .unwrap();
        let blocked = store
            .apply_local_step_action(
                &wi_id,
                1,
                &StepAction::SubmitQc {
                    result: QcResult::Defect,
                    defect_code: Some("FILM_TEAR".into()),
                    note: "Rách film PVC".into(),
                },
                "qc@chinhuei.vn",
            )
            .unwrap();
        assert_eq!(blocked.work_item.status, WorkItemStatus::BlockedDefect);

        let resolved = store
            .apply_local_step_action(
                &wi_id,
                1,
                &StepAction::ResolveDefect {
                    note: "Thay tấm mới".into(),
                },
                "mgr@chinhuei.vn",
            )
            .unwrap();
        assert_eq!(resolved.steps[0].status, StepStatus::Rework);
        assert_eq!(resolved.work_item.status, WorkItemStatus::InProgress);

        store
            .apply_local_step_action(&wi_id, 1, &StepAction::Start, "op@chinhuei.vn")
            .unwrap();
        store
            .apply_local_step_action(&wi_id, 1, &StepAction::Finish, "op@chinhuei.vn")
            .unwrap();
        let pass = store
            .apply_local_step_action(
                &wi_id,
                1,
                &StepAction::SubmitQc {
                    result: QcResult::Pass,
                    defect_code: None,
                    note: "Đạt chuẩn".into(),
                },
                "qc@chinhuei.vn",
            )
            .unwrap();
        assert_eq!(pass.steps[0].status, StepStatus::Completed);
        assert_eq!(pass.steps[1].status, StepStatus::Ready);
        assert_eq!(pass.work_item.current_step, 2);

        let path = temp_test_path("store");
        store.save_to_path(&path).unwrap();
        let reloaded = LocalWorkflowStore::load_from_path(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(reloaded.work_items.len(), 1);
        assert_eq!(reloaded.work_items[0].work_item.current_step, 2);
    }

    #[test]
    fn sync_cursor_detects_gap_and_advances() {
        let mut cursor = SyncCursor::default();
        assert_eq!(cursor.advance(1), Ok(()));
        assert_eq!(cursor.last_seen_seq, 1);
        assert_eq!(cursor.advance(1), Ok(()));
        assert_eq!(cursor.advance(4), Err(2));
    }
}
