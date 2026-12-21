#![forbid(unsafe_code)]

use mn_sql_protocol::workflow::{CHINHUEI_APP_ID_DESKTOP, CHINHUEI_DEFAULT_WORKFLOW_ID};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

mod sql_obf {
    include!(concat!(env!("OUT_DIR"), "/sql_obf.rs"));
}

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
    sql_obf::workflow_api_url().to_string()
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

const SESSION_SEAL_PREFIX: &str = "CHENC1:";

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let vals = [a, b, c, d, e, f, g, hh];
        for (idx, v) in vals.into_iter().enumerate() {
            h[idx] = h[idx].wrapping_add(v);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.into_iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut kb = [0u8; 64];
    if key.len() > 64 {
        kb[..32].copy_from_slice(&sha256_bytes(key));
    } else {
        kb[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= kb[i];
        opad[i] ^= kb[i];
    }
    let mut inner = Vec::with_capacity(64 + data.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(data);
    let ih = sha256_bytes(&inner);
    let mut outer = Vec::with_capacity(64 + 32);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&ih);
    sha256_bytes(&outer)
}

fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    for i in (0..s.len()).step_by(2) {
        out.push(u8::from_str_radix(&s[i..i + 2], 16).ok()?);
    }
    Some(out)
}

fn xor_keystream(data: &[u8], enc_key: &[u8; 32], nonce: &[u8; 16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter: u32 = 0;
    let mut offset = 0usize;
    let mut block_in = [0u8; 52];
    block_in[..32].copy_from_slice(enc_key);
    block_in[32..48].copy_from_slice(nonce);
    while offset < data.len() {
        block_in[48..52].copy_from_slice(&counter.to_le_bytes());
        let ks = sha256_bytes(&block_in);
        let take = (data.len() - offset).min(32);
        for i in 0..take {
            out.push(data[offset + i] ^ ks[i]);
        }
        offset += take;
        counter = counter.wrapping_add(1);
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn local_machine_seal_key() -> String {
    let guid = read_machine_guid().unwrap_or_default();
    let comp = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .or_else(|_| std::env::var("USERNAME"))
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| "CH-PC".into());
    hex_encode(&sha256_bytes(
        format!("CH_SQL_MACH_V1|{}|{}", guid.trim(), comp.trim()).as_bytes(),
    ))
}

fn read_machine_guid() -> Option<String> {
    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("reg");
        cmd.args([
            "query",
            r"HKLM\SOFTWARE\Microsoft\Cryptography",
            "/v",
            "MachineGuid",
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = cmd.output().ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            if line.contains("MachineGuid") {
                return line.split_whitespace().last().map(String::from);
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn seal_session_json(plaintext: &str, machine_key: &str) -> String {
    let enc_key = sha256_bytes(format!("CH_ENC_V1|sql_session_v1|{machine_key}").as_bytes());
    let mac_key = sha256_bytes(format!("CH_MAC_V1|sql_session_v1|{machine_key}").as_bytes());
    let now_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let nf = sha256_bytes(
        format!(
            "CH_NONCE|sql_session_v1|{}|{}|{now_nanos}",
            std::process::id(),
            plaintext.len()
        )
        .as_bytes(),
    );
    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&nf[..16]);

    let ct = xor_keystream(plaintext.as_bytes(), &enc_key, &nonce);
    let mut mac_in = Vec::with_capacity(16 + ct.len());
    mac_in.extend_from_slice(&nonce);
    mac_in.extend_from_slice(&ct);
    let mac = hmac_sha256(&mac_key, &mac_in);

    format!(
        "{SESSION_SEAL_PREFIX}{}:{}:{}",
        hex_encode(&nonce),
        hex_encode(&ct),
        hex_encode(&mac)
    )
}

pub fn unseal_session_json(raw: &str, machine_key: &str) -> Option<String> {
    let rest = raw.trim().strip_prefix(SESSION_SEAL_PREFIX)?;
    let mut parts = rest.split(':');
    let nonce_hex = parts.next()?;
    let ct_hex = parts.next()?;
    let mac_hex = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let nv = hex_decode(nonce_hex)?;
    if nv.len() != 16 {
        return None;
    }
    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&nv);
    let ct = hex_decode(ct_hex)?;
    let mac = hex_decode(mac_hex)?;

    let enc_key = sha256_bytes(format!("CH_ENC_V1|sql_session_v1|{machine_key}").as_bytes());
    let mac_key = sha256_bytes(format!("CH_MAC_V1|sql_session_v1|{machine_key}").as_bytes());
    let mut mac_in = Vec::with_capacity(16 + ct.len());
    mac_in.extend_from_slice(&nonce);
    mac_in.extend_from_slice(&ct);
    let expected = hmac_sha256(&mac_key, &mac_in);
    if !constant_time_eq(&mac, &expected) {
        return None;
    }
    let pt = xor_keystream(&ct, &enc_key, &nonce);
    String::from_utf8(pt).ok()
}

pub fn load_session() -> MnSqlSessionTokens {
    let path = session_file_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return MnSqlSessionTokens::default();
    };
    let trimmed = raw.trim();
    let mkey = local_machine_seal_key();
    if trimmed.starts_with(SESSION_SEAL_PREFIX) {
        let Some(plain) = unseal_session_json(trimmed, &mkey) else {
            return MnSqlSessionTokens::default();
        };
        return serde_json::from_str(&plain).unwrap_or_default();
    }
    if trimmed.starts_with('{') {
        let sess: MnSqlSessionTokens = serde_json::from_str(trimmed).unwrap_or_default();
        if !sess.access_token.is_empty() || !sess.refresh_token.is_empty() {
            let _ = save_session(&sess);
        }
        return sess;
    }
    MnSqlSessionTokens::default()
}

pub fn save_session(session: &MnSqlSessionTokens) -> Result<(), String> {
    let path = session_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(session)
        .map_err(|e| format!("Lỗi tuần tự hóa session JSON: {e}"))?;
    let sealed = seal_session_json(&json, &local_machine_seal_key());
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, sealed.as_bytes())
        .map_err(|e| format!("Lỗi ghi tạm session {}: {e}", tmp.display()))?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path)
        .map_err(|e| format!("Lỗi lưu session {}: {e}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod session_seal_tests {
    use super::*;

    #[test]
    fn session_seal_roundtrip_and_tamper() {
        let raw = r#"{"access_token":"tok_abc","user_role":"sale"}"#;
        let sealed = seal_session_json(raw, "MACH-KEY-1");
        assert!(sealed.starts_with(SESSION_SEAL_PREFIX));
        assert!(!sealed.contains("tok_abc"));
        assert_eq!(unseal_session_json(&sealed, "MACH-KEY-1").as_deref(), Some(raw));
        assert!(unseal_session_json(&sealed, "MACH-KEY-2").is_none());
        let mut bad = sealed.clone();
        let last = bad.pop().unwrap();
        bad.push(if last == '0' { '1' } else { '0' });
        assert!(unseal_session_json(&bad, "MACH-KEY-1").is_none());
    }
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
