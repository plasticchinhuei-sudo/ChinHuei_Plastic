use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use mn_sql_protocol::roles::{ClientSource, Role, StepPermissionGrant, UserStatus};
use mn_sql_protocol::workflow::{CreateWorkItemRequest, QcResult, StepAction, StepActionRequest};
use mn_sql_sdk::cache::LocalCache;
use mn_sql_sdk::credentials::MemoryCredentialStore;
use mn_sql_sdk::engine::MnSqlEngine;
use mn_sql_sdk::local_bridge::{start_local_bridge, LocalBridgeAssets};
use serde_json::{json, Value};

#[tokio::test]
#[ignore = "requires local wrangler dev on 127.0.0.1:8787"]
async fn pc_engine_and_local_bridge_sync_live_with_web_client() {
    let base = std::env::var("MN_SQL_TEST_URL").unwrap_or_else(|_| "http://127.0.0.1:8787".into());

    let pc_cache = Arc::new(LocalCache::open_in_memory().unwrap());
    let pc_creds = Arc::new(MemoryCredentialStore::default());
    let pc_engine = MnSqlEngine::new(
        &base,
        "mn_sql_pc",
        ClientSource::PcDesktop,
        Arc::clone(&pc_cache),
        pc_creds,
    )
    .unwrap();

    let web_cache = Arc::new(LocalCache::open_in_memory().unwrap());
    let web_creds = Arc::new(MemoryCredentialStore::default());
    let web_engine = MnSqlEngine::new(
        &base,
        "mn_sql_web",
        ClientSource::Web,
        web_cache,
        web_creds,
    )
    .unwrap();

    let adm = web_engine
        .dev_login("ntoan.pham@gmail.com", Some("Admin"))
        .await
        .unwrap();
    assert_eq!(adm.user.role, Role::Admin);

    let op = pc_engine
        .dev_login("pc_op@gmail.com", Some("PC Operator"))
        .await
        .unwrap();

    let (st1, _) = web_engine
        .request_json(
            reqwest::Method::PATCH,
            &format!("/api/v1/admin/users/{}", op.user.id),
            Some(json!({ "role": "OPERATOR", "status": "ACTIVE" })),
            true,
        )
        .await
        .unwrap();
    assert_eq!(st1, 200);

    let grants = vec![StepPermissionGrant {
        app_id: "*".into(),
        workflow_id: "std_7_steps".into(),
        step_no: 1,
        can_operate: true,
        can_qc: false,
    }];
    let (st2, _) = web_engine
        .request_json(
            reqwest::Method::PUT,
            &format!("/api/v1/admin/users/{}/permissions", op.user.id),
            Some(json!({ "permissions": grants })),
            true,
        )
        .await
        .unwrap();
    assert_eq!(st2, 200);

    let me = pc_engine.get_me().await.unwrap();
    assert_eq!(me.status, UserStatus::Active);

    let bridge = start_local_bridge(
        Arc::clone(&pc_engine),
        0,
        "test_bridge_secret".into(),
        LocalBridgeAssets::default(),
    )
    .await
    .unwrap();

    let (mut local_ws, _) = tokio_tungstenite::connect_async(format!(
        "ws://127.0.0.1:{}/local/v1/events?bridge_token=test_bridge_secret",
        bridge.port
    ))
    .await
    .unwrap();

    // Wait for initial STATUS frame
    let first = local_ws.next().await.unwrap().unwrap();
    assert!(first.to_text().unwrap().contains("STATUS"));

    // Wait briefly for PC engine WS connection
    for _ in 0..30 {
        if pc_engine.status_snapshot().await.connected_ws {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(pc_engine.status_snapshot().await.connected_ws);

    // Web creates a work item -> PC engine should receive WORK_ITEM_CREATED over local bridge WS
    let created = web_engine
        .create_work_item(CreateWorkItemRequest {
            code: "WO-PC-E2E-1".into(),
            title: "Ke tivi CNC".into(),
            app_id: Some("mn_sql_web".into()),
            workflow_id: None,
            external_ref: None,
            metadata_json: None,
        })
        .await
        .unwrap();
    let wi_id = created.work_item.id.clone();

    // Perform START & FINISH through Local Bridge HTTP Proxy (simulating Tauri WebView or SketchUp!)
    let http = reqwest::Client::new();
    let start_resp = http
        .post(format!("{}/api/v1/work-items/{wi_id}/steps/1/action", bridge.base_url))
        .header("X-MN-Bridge-Token", "test_bridge_secret")
        .json(&StepActionRequest {
            expected_version: 1,
            action: StepAction::Start,
            app_id: Some("mn_sql_pc".into()),
            device_id: Some(pc_engine.device_id.clone()),
            comment: None,
        })
        .send()
        .await
        .unwrap();
    assert_eq!(start_resp.status().as_u16(), 200);

    let finish_resp = http
        .post(format!("{}/api/v1/work-items/{wi_id}/steps/1/action", bridge.base_url))
        .header("X-MN-Bridge-Token", "test_bridge_secret")
        .json(&StepActionRequest {
            expected_version: 2,
            action: StepAction::Finish,
            app_id: Some("mn_sql_pc".into()),
            device_id: Some(pc_engine.device_id.clone()),
            comment: None,
        })
        .send()
        .await
        .unwrap();
    assert_eq!(finish_resp.status().as_u16(), 200);

    // Web Admin submits QC PASS
    let qc_done = web_engine
        .perform_step_action(
            &wi_id,
            1,
            StepActionRequest {
                expected_version: 3,
                action: StepAction::SubmitQc {
                    result: QcResult::Pass,
                    defect_code: None,
                    note: "Dat chuan PC-Web".into(),
                },
                app_id: Some("mn_sql_web".into()),
                device_id: Some(web_engine.device_id.clone()),
                comment: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(qc_done.work_item.current_step, 2);

    // Verify local bridge WS received live QC_SUBMITTED and SQLite cache recorded events
    let mut saw_qc_event = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while tokio::time::Instant::now() < deadline {
        if let Ok(Some(Ok(msg))) =
            tokio::time::timeout(Duration::from_millis(500), local_ws.next()).await
        {
            if let Ok(txt) = msg.to_text() {
                if let Ok(v) = serde_json::from_str::<Value>(txt) {
                    if v["kind"] == "SYNC_EVENT" && v["event_type"] == "QC_SUBMITTED" {
                        saw_qc_event = true;
                        break;
                    }
                }
            }
        }
    }
    assert!(saw_qc_event, "expected QC_SUBMITTED over local bridge WS");

    // Verify SQLite cache stored detail from Local Bridge proxy
    let cached_detail = pc_cache.get_cached_work_item_detail(&wi_id).unwrap().unwrap();
    assert_eq!(cached_detail.work_item.code, "WO-PC-E2E-1");
    assert!(pc_cache.get_last_seen_seq().unwrap() > 0);

    pc_engine.stop_realtime_loop().await;
    web_engine.stop_realtime_loop().await;
    bridge.shutdown();
}
