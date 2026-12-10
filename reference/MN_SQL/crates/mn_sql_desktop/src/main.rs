#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Arc;

use mn_sql_protocol::roles::ClientSource;
use mn_sql_sdk::cache::LocalCache;
use mn_sql_sdk::credentials::OsKeyringStore;
use mn_sql_sdk::engine::MnSqlEngine;
use mn_sql_sdk::local_bridge::{start_local_bridge, LocalBridgeAssets};
use rand::rngs::OsRng;
use rand::RngCore;
use serde_json::{json, Value};

const DEFAULT_SERVER_URL: &str = "https://mn-sql-api.ntoan-pham.workers.dev";
const DEFAULT_BRIDGE_PORT: u16 = 47821;

const ASSETS: LocalBridgeAssets = LocalBridgeAssets {
    index_html: include_str!("../../../web/index.html"),
    styles_css: include_str!("../../../web/styles.css"),
    app_js: include_str!("../../../web/app.js"),
    sdk_js: include_str!("../../../web/sdk/mn-sql-sdk.js"),
    qr_svg_js: include_str!("../../../web/sdk/qr-svg.js"),
};

fn data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MN_SQL")
}

fn load_or_create_bridge_token(dir: &PathBuf) -> String {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("bridge_token");
    if let Ok(existing) = std::fs::read_to_string(&path) {
        let trimmed = existing.trim().to_string();
        if trimmed.len() >= 32 {
            return trimmed;
        }
    }
    let mut bytes = [0u8; 24];
    OsRng.fill_bytes(&mut bytes);
    let token = hex::encode(bytes);
    let _ = std::fs::write(&path, &token);
    token
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let smoke_check = args.iter().any(|a| a == "--smoke-check");

    let server_url = std::env::var("MN_SQL_SERVER_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_SERVER_URL.to_string());

    let bridge_port = if smoke_check {
        0
    } else {
        std::env::var("MN_SQL_BRIDGE_PORT")
            .ok()
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(DEFAULT_BRIDGE_PORT)
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("failed to build tokio runtime");

    let app_dir = data_dir();
    let db_path = app_dir.join("mn_sql_cache.db");
    let bridge_token = load_or_create_bridge_token(&app_dir);

    let cache = Arc::new(LocalCache::open(&db_path).expect("failed to open sqlite cache"));
    let creds = Arc::new(OsKeyringStore::desktop_default());
    let engine = MnSqlEngine::new(
        server_url.clone(),
        "mn_sql_pc",
        ClientSource::PcDesktop,
        cache,
        creds,
    )
    .expect("failed to init MnSqlEngine");

    let bridge = rt.block_on(async {
        let _ = engine.try_restore_session().await;
        match start_local_bridge(
            Arc::clone(&engine),
            bridge_port,
            bridge_token.clone(),
            ASSETS,
        )
        .await
        {
            Ok(h) => h,
            Err(_) if !smoke_check => start_local_bridge(
                Arc::clone(&engine),
                0,
                bridge_token.clone(),
                ASSETS,
            )
            .await
            .expect("failed to bind local bridge"),
            Err(e) => panic!("failed to start local bridge: {e}"),
        }
    });

    if smoke_check {
        let exit_code = rt.block_on(async {
            let http = reqwest::Client::new();
            let local_resp = http
                .get(format!("{}/local/v1/status", bridge.base_url))
                .header("X-MN-Bridge-Token", &bridge.bridge_token)
                .send()
                .await;
            let remote_resp = http
                .get(format!("{}/api/v1/health", server_url.trim_end_matches('/')))
                .send()
                .await;

            let local_ok = local_resp
                .as_ref()
                .map(|r| r.status().is_success())
                .unwrap_or(false);
            let local_json: Value = match local_resp {
                Ok(r) => r.json().await.unwrap_or_else(|_| json!({})),
                Err(_) => json!({}),
            };
            let remote_ok = remote_resp
                .as_ref()
                .map(|r| r.status().is_success())
                .unwrap_or(false);
            let remote_json: Value = match remote_resp {
                Ok(r) => r.json().await.unwrap_or_else(|_| json!({})),
                Err(_) => json!({}),
            };

            println!(
                "{}",
                json!({
                    "local_bridge_ok": local_ok,
                    "local_port": bridge.port,
                    "local_status": local_json,
                    "remote_health_ok": remote_ok,
                    "remote_health": remote_json
                })
            );
            if local_ok && remote_ok { 0 } else { 1 }
        });
        bridge.shutdown();
        std::process::exit(exit_code);
    }

    let launch_url: tauri::Url = format!(
        "{}/?bridge_token={}",
        bridge.base_url, bridge.bridge_token
    )
    .parse()
    .expect("invalid local bridge URL");

    let _runtime_guard = rt.enter();
    tauri::Builder::default()
        .setup(move |app| {
            tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::External(launch_url),
            )
            .title("MN_SQL Desktop — Sản Xuất 7 Bước & Đồng Bộ Tức Thì")
            .inner_size(1320.0, 840.0)
            .min_inner_size(960.0, 640.0)
            .resizable(true)
            .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error running MN_SQL Desktop");
}
