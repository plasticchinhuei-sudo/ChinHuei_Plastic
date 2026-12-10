#![forbid(unsafe_code)]

use mn_sql_protocol::workflow::{CHINHUEI_APP_ID_DESKTOP, CHINHUEI_DEFAULT_WORKFLOW_ID};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_WORKFLOW_API_URL: &str =
    "https://chinhuei-workflow-api.chinhuei-cloudflare-api.workers.dev";
pub const DEFAULT_LOCAL_BRIDGE_URL: &str = "http://127.0.0.1:47821";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionMode {
    #[default]
    DirectCloud,
    LocalBridge,
}

impl ConnectionMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::DirectCloud => "Server Độc Lập (Direct HTTPS)",
            Self::LocalBridge => "Local Bridge (127.0.0.1:47821)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MnSqlModuleConfig {
    /// Value = 0 rule: 0 = Tắt hoàn toàn đồng bộ mạng (100% offline), 1 = Bật đồng bộ.
    #[serde(default)]
    pub sync_enabled: u8,
    #[serde(default)]
    pub connection_mode: ConnectionMode,
    #[serde(default = "default_server_url")]
    pub server_url: String,
    #[serde(default = "default_bridge_url")]
    pub local_bridge_url: String,
    #[serde(default = "default_app_id")]
    pub app_id: String,
    #[serde(default = "default_workflow_id")]
    pub default_workflow_id: String,
    /// Value = 0 rule: 0 = Chỉ đồng bộ thủ công (tắt Auto-Poll), > 0 = Chu kỳ kéo Delta (giây).
    #[serde(default = "default_poll_interval")]
    pub poll_interval_sec: u32,
    #[serde(default)]
    pub dev_login_email: String,
    #[serde(default)]
    pub device_id: String,
}

fn default_server_url() -> String {
    DEFAULT_WORKFLOW_API_URL.to_string()
}

fn default_bridge_url() -> String {
    DEFAULT_LOCAL_BRIDGE_URL.to_string()
}

fn default_app_id() -> String {
    CHINHUEI_APP_ID_DESKTOP.to_string()
}

fn default_workflow_id() -> String {
    CHINHUEI_DEFAULT_WORKFLOW_ID.to_string()
}

fn default_poll_interval() -> u32 {
    15
}

impl Default for MnSqlModuleConfig {
    fn default() -> Self {
        Self {
            sync_enabled: 0,
            connection_mode: ConnectionMode::DirectCloud,
            server_url: default_server_url(),
            local_bridge_url: default_bridge_url(),
            app_id: default_app_id(),
            default_workflow_id: default_workflow_id(),
            poll_interval_sec: default_poll_interval(),
            dev_login_email: String::new(),
            device_id: generate_device_id(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MnSqlSessionTokens {
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub user_email: String,
    #[serde(default)]
    pub user_name: String,
    #[serde(default)]
    pub user_role: String,
}

pub fn generate_device_id() -> String {
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "CH-PC".into());
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("ch_{}_{:x}", sanitize_id_part(&host), now_ms & 0xffff_ffff)
}

fn sanitize_id_part(raw: &str) -> String {
    let out: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(18)
        .collect();
    if out.is_empty() {
        "pc".into()
    } else {
        out
    }
}

pub fn app_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA")
            && !local.trim().is_empty()
        {
            return PathBuf::from(local).join("ChinHuei_Door_Studio");
        }
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("ChinHuei_Door_Studio");
    }
    PathBuf::from("ChinHuei_Door_Studio")
}

pub fn config_file_path() -> PathBuf {
    app_data_dir().join("mn_sql_module_config.json")
}

pub fn session_file_path() -> PathBuf {
    app_data_dir().join("mn_sql_session.json")
}

pub fn offline_store_path() -> PathBuf {
    app_data_dir().join("mn_sql_offline_orders.json")
}

pub fn write_atomic_json<T: Serialize>(path: &Path, val: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(val)
        .map_err(|e| format!("Lỗi tuần tự hóa JSON: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json.as_bytes())
        .map_err(|e| format!("Lỗi ghi file tạm {}: {e}", tmp.display()))?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path)
        .map_err(|e| format!("Lỗi thay thế file {}: {e}", path.display()))?;
    Ok(())
}

pub fn load_config_from_path(path: &Path) -> MnSqlModuleConfig {
    let Ok(raw) = fs::read_to_string(path) else {
        return MnSqlModuleConfig::default();
    };
    let mut cfg: MnSqlModuleConfig = serde_json::from_str(&raw).unwrap_or_default();
    // Value = 0 rule: never overwrite sync_enabled == 0 or poll_interval_sec == 0.
    if cfg.server_url.trim().is_empty() {
        cfg.server_url = default_server_url();
    }
    if cfg.local_bridge_url.trim().is_empty() {
        cfg.local_bridge_url = default_bridge_url();
    }
    if cfg.app_id.trim().is_empty() {
        cfg.app_id = default_app_id();
    }
    if cfg.default_workflow_id.trim().is_empty() {
        cfg.default_workflow_id = default_workflow_id();
    }
    if cfg.device_id.trim().is_empty() {
        cfg.device_id = generate_device_id();
    }
    cfg
}

pub fn load_config() -> MnSqlModuleConfig {
    load_config_from_path(&config_file_path())
}

pub fn save_config(cfg: &MnSqlModuleConfig) -> Result<PathBuf, String> {
    let path = config_file_path();
    write_atomic_json(&path, cfg)?;
    Ok(path)
}

pub fn load_session() -> MnSqlSessionTokens {
    let path = session_file_path();
    let Ok(raw) = fs::read_to_string(path) else {
        return MnSqlSessionTokens::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_session(session: &MnSqlSessionTokens) -> Result<(), String> {
    write_atomic_json(&session_file_path(), session)
}

pub fn clear_session() -> Result<(), String> {
    let path = session_file_path();
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("Lỗi xóa session: {e}"))?;
    }
    Ok(())
}

pub fn discover_local_bridge_token() -> Option<String> {
    let candidates = local_bridge_token_candidates();
    for path in candidates {
        if let Ok(raw) = fs::read_to_string(&path) {
            let trimmed = raw.trim().to_string();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

fn local_bridge_token_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA")
            && !local.trim().is_empty()
        {
            out.push(PathBuf::from(local).join("MN_SQL").join("bridge_token"));
        }
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.trim().is_empty()
    {
        out.push(
            PathBuf::from(&home)
                .join("Library")
                .join("Application Support")
                .join("MN_SQL")
                .join("bridge_token"),
        );
        out.push(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("MN_SQL")
                .join("bridge_token"),
        );
    }
    out
}
