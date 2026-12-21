//! Standalone Cloudflare License (HWID + RBAC + 7-day Offline Grace) & Auto Update (R2 + SHA-256)
//! client for CHIN HUEI Door Studio. Uses native Windows `curl.exe` + pure-Rust SHA-256 (zero extra crates).

#![forbid(unsafe_code)]

use crate::fonts::{
    COLOR_BRAND_RED, COLOR_DANGER, COLOR_GOOD, COLOR_INK, COLOR_LINE, COLOR_LINE_DARK, COLOR_MUTED,
    COLOR_NAV_BG, COLOR_PANEL, COLOR_PANEL_SUB, COLOR_PRIMARY, COLOR_PRIMARY_DARK,
    COLOR_PRIMARY_SOFT, bold_font, bold_text, brand_font, brand_text, mn_secondary_button,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2,
};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn default_api_base() -> &'static str {
    crate::obf_secrets::api_base()
}
pub const APP_VERSION: &str = env!("CHINHUEI_APP_VERSION");
const OFFLINE_GRACE_SECS: u64 = 7 * 86_400;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedLicense {
    pub api_base: String,
    #[serde(default)]
    pub auth_mode: String,
    #[serde(default)]
    pub account_id: String,
    pub license_key: String,
    pub machine_hwid: String,
    pub plan: String,
    pub customer_name: String,
    pub role: Option<String>,
    pub permissions: Vec<String>,
    #[serde(default)]
    pub allowed_stages: Vec<String>,
    #[serde(default)]
    pub can_resolve_issue: bool,
    pub expires_at: Option<String>,
    pub proof: String,
    pub verified_at_unix: u64,
}

impl CachedLicense {
    pub fn is_account_mode(&self) -> bool {
        self.auth_mode == "account"
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateAuthTab {
    Account,
    LicenseKey,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub sha256: String,
    pub file_size: u64,
    pub is_mandatory: bool,
    pub release_notes: String,
    pub download_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenseStatus {
    Checking,
    Active { offline_grace: bool },
    Unactivated,
    Locked(String),
}

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available(UpdateInfo),
    Downloading,
    Applying,
    Error(String),
}

enum CloudEvent {
    Activated(Result<CachedLicense, String>),
    Verified(Result<CachedLicense, VerifyErr>),
    Deactivated(Result<(), String>),
    UpdateChecked(Result<Option<UpdateInfo>, String>),
    UpdateLaunched(Result<(), String>),
}

enum VerifyErr {
    Rejected(String),
    Network(String),
}

pub struct CloudSyncState {
    pub machine_hwid: String,
    pub machine_name: String,
    pub api_base: String,
    #[allow(dead_code)]
    pub gate_tab: GateAuthTab,
    pub account_id_input: String,
    pub password_input: String,
    #[allow(dead_code)]
    pub key_input: String,
    pub cached: Option<CachedLicense>,
    pub license_status: LicenseStatus,
    pub update_status: UpdateStatus,
    pub busy_license: bool,
    pub modal_open: bool,
    pub update_prompt_open: bool,
    pub dismissed_update_version: Option<String>,
    /// Value = 0 rule: 0 = Tắt hoàn toàn kiểm tra bản cập nhật định kỳ.
    pub update_check_interval_secs: u64,
    pub status_note: String,
    pub status_is_err: bool,
    pub pending_restart: bool,
    last_auto_verify: Instant,
    last_update_check: Instant,
    tx: Sender<CloudEvent>,
    rx: Receiver<CloudEvent>,
}

impl CloudSyncState {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let machine_hwid = compute_machine_hwid();
        let machine_name = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "Windows-PC".into());
        let cached = load_cached_license();
        let now = now_unix();

        let (api_base, account_id_input, key_input, license_status, status_note) = match &cached {
            Some(c) if is_offline_grace_valid(c, &machine_hwid, now) => (
                c.api_base.clone(),
                c.account_id.clone(),
                c.license_key.clone(),
                LicenseStatus::Active {
                    offline_grace: true,
                },
                "Đang dùng bộ nhớ đệm (Offline Grace 7 ngày) — đang xác thực lại...".into(),
            ),
            Some(c) => (
                c.api_base.clone(),
                c.account_id.clone(),
                c.license_key.clone(),
                LicenseStatus::Checking,
                "Đang xác thực lại phiên với máy chủ ChinHuei...".into(),
            ),
            None => (
                default_api_base().into(),
                String::new(),
                String::new(),
                LicenseStatus::Unactivated,
                "Đăng nhập bằng Tài khoản Gmail & Mật khẩu (chưa có tài khoản bấm Đăng ký tài khoản mới).".into(),
            ),
        };

        let mut st = Self {
            machine_hwid,
            machine_name,
            api_base,
            gate_tab: GateAuthTab::Account,
            account_id_input,
            password_input: String::new(),
            key_input,
            cached,
            license_status,
            update_status: UpdateStatus::Idle,
            busy_license: false,
            modal_open: false,
            update_prompt_open: false,
            dismissed_update_version: None,
            update_check_interval_secs: 1800,
            status_note,
            status_is_err: false,
            pending_restart: false,
            last_auto_verify: Instant::now(),
            last_update_check: Instant::now(),
            tx,
            rx,
        };

        if st.cached.is_some() {
            st.start_verify(&ctx);
        }
        st.start_check_update(&ctx);
        st
    }

    pub fn is_unlocked(&self) -> bool {
        matches!(self.license_status, LicenseStatus::Active { .. })
    }

    pub fn has_permission(&self, code: &str) -> bool {
        if !self.is_unlocked() {
            return false;
        }
        match &self.cached {
            Some(c) if !c.permissions.is_empty() => c.permissions.iter().any(|p| p == code),
            _ => true,
        }
    }

    pub fn can_operate_stage(&self, stage: &str) -> bool {
        if !self.is_unlocked() {
            return false;
        }
        let Some(c) = &self.cached else {
            return true;
        };
        if !c.is_account_mode() {
            return true;
        }
        if matches!(
            c.role.as_deref(),
            Some("super_admin") | Some("production_manager")
        ) {
            return true;
        }
        if c.allowed_stages.is_empty() {
            return matches!(
                c.role.as_deref(),
                Some("technician") if stage == "tech_prepare" || stage == "panel_cut" || stage == "cnc_cut"
            ) || matches!(c.role.as_deref(), Some("dealer_admin") if stage == "sale_confirm");
        }
        c.allowed_stages.iter().any(|s| s == "*" || s == stage)
    }

    pub fn can_resolve_workflow_issue(&self) -> bool {
        if !self.is_unlocked() {
            return false;
        }
        let Some(c) = &self.cached else {
            return true;
        };
        if !c.is_account_mode() {
            return true;
        }
        c.can_resolve_issue
            || matches!(
                c.role.as_deref(),
                Some("super_admin") | Some("production_manager") | Some("technician")
            )
    }

    pub fn can_create_orders(&self) -> bool {
        if !self.is_unlocked() {
            return false;
        }
        let Some(c) = &self.cached else {
            return true;
        };
        if !c.is_account_mode() {
            return true;
        }
        c.permissions
            .iter()
            .any(|p| p == "orders.create" || p == "orders.manage")
            || matches!(
                c.role.as_deref(),
                Some(
                    "super_admin"
                        | "production_manager"
                        | "dealer_admin"
                        | "sale"
                        | "technician"
                )
            )
    }

    pub fn can_manage_orders(&self) -> bool {
        if !self.is_unlocked() {
            return false;
        }
        let Some(c) = &self.cached else {
            return true;
        };
        if !c.is_account_mode() {
            return true;
        }
        c.permissions.iter().any(|p| p == "orders.manage")
            || matches!(
                c.role.as_deref(),
                Some("super_admin" | "production_manager" | "dealer_admin" | "sale")
            )
    }

    #[allow(dead_code)]
    pub fn can_open_admin(&self) -> bool {
        if !self.is_unlocked() {
            return false;
        }
        let Some(c) = &self.cached else {
            return false;
        };
        if !c.is_account_mode() {
            return false;
        }
        c.permissions.iter().any(|p| p == "admin.access")
            || matches!(c.role.as_deref(), Some("super_admin"))
    }

    pub fn is_periodic_update_check_due(&self, now: Instant) -> bool {
        if self.update_check_interval_secs == 0 || !self.is_unlocked() {
            return false;
        }
        if matches!(
            self.update_status,
            UpdateStatus::Checking | UpdateStatus::Downloading | UpdateStatus::Applying
        ) {
            return false;
        }
        now.saturating_duration_since(self.last_update_check)
            >= Duration::from_secs(self.update_check_interval_secs)
    }

    pub fn should_show_update_prompt(&self) -> bool {
        if !self.is_unlocked() {
            return false;
        }
        match &self.update_status {
            UpdateStatus::Available(info) => {
                info.is_mandatory
                    || (self.update_prompt_open
                        && self.dismissed_update_version.as_deref() != Some(info.version.as_str()))
            }
            UpdateStatus::Downloading | UpdateStatus::Applying | UpdateStatus::Error(_) => {
                self.update_prompt_open
            }
            _ => false,
        }
    }

    pub fn dismiss_update_prompt(&mut self) {
        match &self.update_status {
            UpdateStatus::Available(info) => {
                if info.is_mandatory {
                    return;
                }
                self.dismissed_update_version = Some(info.version.clone());
                self.update_prompt_open = false;
            }
            UpdateStatus::Error(_) => {
                self.update_prompt_open = false;
            }
            _ => {}
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        if self.is_unlocked()
            && !self.busy_license
            && self.cached.is_some()
            && self.last_auto_verify.elapsed() >= Duration::from_secs(60)
        {
            self.last_auto_verify = Instant::now();
            self.start_verify(ctx);
        }
        if self.is_periodic_update_check_due(Instant::now()) {
            self.start_check_update(ctx);
        }
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                CloudEvent::Activated(res) => {
                    self.busy_license = false;
                    match res {
                        Ok(lic) => {
                            let _ = save_cached_license(&lic);
                            if lic.is_account_mode() {
                                self.account_id_input = lic.account_id.clone();
                                self.password_input.clear();
                                self.status_note =
                                    format!("Đăng nhập thành công ({}).", lic.account_id);
                            } else {
                                self.key_input = lic.license_key.clone();
                                self.status_note = "Kích hoạt License thành công.".into();
                            }
                            self.cached = Some(lic);
                            self.license_status = LicenseStatus::Active {
                                offline_grace: false,
                            };
                            self.status_is_err = false;
                        }
                        Err(e) => {
                            self.license_status = if self.cached.is_some() {
                                LicenseStatus::Locked(e.clone())
                            } else {
                                LicenseStatus::Unactivated
                            };
                            self.status_note = e;
                            self.status_is_err = true;
                        }
                    }
                }
                CloudEvent::Verified(res) => {
                    self.busy_license = false;
                    match res {
                        Ok(lic) => {
                            let _ = save_cached_license(&lic);
                            self.cached = Some(lic);
                            self.license_status = LicenseStatus::Active {
                                offline_grace: false,
                            };
                            self.status_note = "License đã xác thực trực tuyến.".into();
                            self.status_is_err = false;
                        }
                        Err(VerifyErr::Rejected(msg)) => {
                            let _ = remove_cached_license();
                            self.cached = None;
                            self.license_status = LicenseStatus::Locked(msg.clone());
                            self.status_note = msg;
                            self.status_is_err = true;
                        }
                        Err(VerifyErr::Network(msg)) => {
                            let now = now_unix();
                            if let Some(c) = &self.cached
                                && is_offline_grace_valid(c, &self.machine_hwid, now)
                            {
                                self.license_status = LicenseStatus::Active {
                                    offline_grace: true,
                                };
                                self.status_note =
                                    "Chế độ Offline Grace (không có mạng, dùng tạm tối đa 7 ngày)."
                                        .into();
                                self.status_is_err = false;
                            } else {
                                let err = format!(
                                    "Không kết nối được máy chủ License ({msg}). Hãy kiểm tra Internet."
                                );
                                self.license_status = LicenseStatus::Locked(err.clone());
                                self.status_note = err;
                                self.status_is_err = true;
                            }
                        }
                    }
                }
                CloudEvent::Deactivated(res) => {
                    self.busy_license = false;
                    let _ = remove_cached_license();
                    self.cached = None;
                    self.license_status = LicenseStatus::Unactivated;
                    self.modal_open = false;
                    match res {
                        Ok(()) => {
                            self.status_note =
                                "Đã hủy kích hoạt máy này. Bạn có thể chuyển Key sang máy khác."
                                    .into();
                            self.status_is_err = false;
                        }
                        Err(e) => {
                            self.status_note = format!("Đã xóa license cục bộ ({e}).");
                            self.status_is_err = false;
                        }
                    }
                }
                CloudEvent::UpdateChecked(res) => match res {
                    Ok(Some(info)) => {
                        let should_prompt = info.is_mandatory
                            || self.dismissed_update_version.as_deref()
                                != Some(info.version.as_str());
                        if should_prompt {
                            self.update_prompt_open = true;
                        }
                        self.update_status = UpdateStatus::Available(info);
                    }
                    Ok(None) => {
                        self.update_prompt_open = false;
                        self.update_status = UpdateStatus::UpToDate;
                    }
                    Err(e) => {
                        self.update_status = UpdateStatus::Error(e);
                    }
                },
                CloudEvent::UpdateLaunched(res) => match res {
                    Ok(()) => {
                        self.update_status = UpdateStatus::Applying;
                        self.pending_restart = true;
                    }
                    Err(e) => {
                        self.update_status = UpdateStatus::Error(e);
                    }
                },
            }
            ctx.request_repaint();
        }
    }

    pub fn start_account_login(&mut self, ctx: &egui::Context) {
        let account_id = self.account_id_input.trim().to_lowercase();
        let password = self.password_input.clone();
        if account_id.is_empty() || password.is_empty() {
            self.status_note = "Vui lòng nhập đầy đủ Tài khoản (ID) và Mật khẩu.".into();
            self.status_is_err = true;
            return;
        }
        self.account_id_input = account_id.clone();
        self.busy_license = true;
        self.status_note = "Đang đăng nhập hệ thống ChinHuei Server...".into();
        self.status_is_err = false;

        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let api_base = self.api_base.clone();
        let hwid = self.machine_hwid.clone();
        let mname = self.machine_name.clone();
        std::thread::spawn(move || {
            let res = login_account_remote(&api_base, &account_id, &password, &hwid, &mname);
            let _ = tx.send(CloudEvent::Activated(res));
            ctx.request_repaint();
        });
    }

    pub fn open_register_page(&mut self) {
        let url = format!("{}/register", self.api_base.trim_end_matches('/'));
        #[cfg(windows)]
        {
            let mut cmd = Command::new("cmd.exe");
            cmd.args(["/C", "start", "", &url]);
            cmd.creation_flags(CREATE_NO_WINDOW);
            if let Err(e) = cmd.spawn() {
                self.status_note = format!("Không mở được trình duyệt: {e}");
                self.status_is_err = true;
                return;
            }
        }
        self.status_note = "Đã mở trang đăng ký tài khoản trên trình duyệt.".into();
        self.status_is_err = false;
    }

    #[allow(dead_code)]
    pub fn start_activate(&mut self, ctx: &egui::Context) {
        let key = self.key_input.trim().to_uppercase();
        if key.is_empty() {
            self.status_note = "Vui lòng nhập License Key.".into();
            self.status_is_err = true;
            return;
        }
        self.key_input = key.clone();
        self.busy_license = true;
        self.status_note = "Đang gửi yêu cầu kích hoạt lên Server...".into();
        self.status_is_err = false;

        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let api_base = self.api_base.clone();
        let hwid = self.machine_hwid.clone();
        let mname = self.machine_name.clone();
        std::thread::spawn(move || {
            let res = activate_remote(&api_base, &key, &hwid, &mname);
            let _ = tx.send(CloudEvent::Activated(res));
            ctx.request_repaint();
        });
    }

    pub fn start_verify(&mut self, ctx: &egui::Context) {
        self.last_auto_verify = Instant::now();
        let Some(cached) = self.cached.clone() else {
            self.license_status = LicenseStatus::Unactivated;
            return;
        };
        self.busy_license = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let hwid = self.machine_hwid.clone();
        std::thread::spawn(move || {
            let res = verify_remote(&cached, &hwid);
            let _ = tx.send(CloudEvent::Verified(res));
            ctx.request_repaint();
        });
    }

    pub fn start_deactivate(&mut self, ctx: &egui::Context) {
        let Some(cached) = self.cached.clone() else {
            let _ = remove_cached_license();
            self.license_status = LicenseStatus::Unactivated;
            return;
        };
        self.busy_license = true;
        self.status_note = "Đang hủy kích hoạt thiết bị...".into();
        self.status_is_err = false;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let hwid = self.machine_hwid.clone();
        std::thread::spawn(move || {
            let res = if cached.is_account_mode() {
                logout_account_remote(&cached.api_base, &cached.account_id, &hwid)
            } else {
                deactivate_remote(&cached.api_base, &cached.license_key, &hwid)
            };
            let _ = tx.send(CloudEvent::Deactivated(res));
            ctx.request_repaint();
        });
    }

    pub fn start_check_update(&mut self, ctx: &egui::Context) {
        self.last_update_check = Instant::now();
        self.update_status = UpdateStatus::Checking;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let api_base = self.api_base.clone();
        std::thread::spawn(move || {
            let res = check_latest_update(&api_base);
            let _ = tx.send(CloudEvent::UpdateChecked(res));
            ctx.request_repaint();
        });
    }

    pub fn start_download_and_apply_update(&mut self, ctx: &egui::Context, info: UpdateInfo) {
        self.update_prompt_open = true;
        self.update_status = UpdateStatus::Downloading;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = download_and_launch_updater(&info);
            let _ = tx.send(CloudEvent::UpdateLaunched(res));
            ctx.request_repaint();
        });
    }
}

pub fn license_file_path() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local)
            .join("ChinHuei_Door_Studio")
            .join("license.json");
    }
    PathBuf::from(r"C:\Users\Public\ChinHuei_Door_Studio\license.json")
}

const SEAL_PREFIX: &str = "CHENC1:";

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let hex = sha256_hex(data);
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap_or(0);
    }
    out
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

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256_bytes(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }
    let mut inner = Vec::with_capacity(64 + data.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(data);
    let inner_hash = sha256_bytes(&inner);

    let mut outer = Vec::with_capacity(64 + 32);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha256_bytes(&outer)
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

fn derive_local_keys(machine_key: &str, purpose: &str) -> ([u8; 32], [u8; 32]) {
    let enc_key = sha256_bytes(format!("CH_ENC_V1|{purpose}|{machine_key}").as_bytes());
    let mac_key = sha256_bytes(format!("CH_MAC_V1|{purpose}|{machine_key}").as_bytes());
    (enc_key, mac_key)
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

pub fn seal_local_json(plaintext: &str, machine_key: &str, purpose: &str) -> String {
    let (enc_key, mac_key) = derive_local_keys(machine_key, purpose);
    let now_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let nonce_full = sha256_bytes(
        format!(
            "CH_NONCE|{}|{}|{}|{now_nanos}",
            purpose,
            std::process::id(),
            plaintext.len()
        )
        .as_bytes(),
    );
    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&nonce_full[..16]);

    let ct = xor_keystream(plaintext.as_bytes(), &enc_key, &nonce);
    let mut mac_input = Vec::with_capacity(16 + ct.len());
    mac_input.extend_from_slice(&nonce);
    mac_input.extend_from_slice(&ct);
    let mac = hmac_sha256(&mac_key, &mac_input);

    format!(
        "{SEAL_PREFIX}{}:{}:{}",
        hex_encode(&nonce),
        hex_encode(&ct),
        hex_encode(&mac)
    )
}

pub fn unseal_local_json(raw: &str, machine_key: &str, purpose: &str) -> Option<String> {
    let rest = raw.trim().strip_prefix(SEAL_PREFIX)?;
    let mut parts = rest.split(':');
    let nonce_hex = parts.next()?;
    let ct_hex = parts.next()?;
    let mac_hex = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let nonce_vec = hex_decode(nonce_hex)?;
    if nonce_vec.len() != 16 {
        return None;
    }
    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&nonce_vec);
    let ct = hex_decode(ct_hex)?;
    let mac = hex_decode(mac_hex)?;

    let (enc_key, mac_key) = derive_local_keys(machine_key, purpose);
    let mut mac_input = Vec::with_capacity(16 + ct.len());
    mac_input.extend_from_slice(&nonce);
    mac_input.extend_from_slice(&ct);
    let expected_mac = hmac_sha256(&mac_key, &mac_input);
    if !constant_time_eq(&mac, &expected_mac) {
        return None;
    }
    let pt = xor_keystream(&ct, &enc_key, &nonce);
    String::from_utf8(pt).ok()
}

fn load_cached_license() -> Option<CachedLicense> {
    let p = license_file_path();
    let raw = fs::read_to_string(p).ok()?;
    let trimmed = raw.trim();
    let hwid = compute_machine_hwid();
    if trimmed.starts_with(SEAL_PREFIX) {
        let plain = unseal_local_json(trimmed, &hwid, "license_v1")?;
        return serde_json::from_str::<CachedLicense>(&plain).ok();
    }
    if trimmed.starts_with('{') {
        // Legacy plaintext migration (one-time) only when HWID matches this PC.
        let lic = serde_json::from_str::<CachedLicense>(trimmed).ok()?;
        if lic.machine_hwid == hwid {
            let _ = save_cached_license(&lic);
            return Some(lic);
        }
    }
    None
}

fn save_cached_license(lic: &CachedLicense) -> Result<(), String> {
    let p = license_file_path();
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Lỗi tạo thư mục license: {e}"))?;
    }
    let text = serde_json::to_string_pretty(lic).map_err(|e| format!("Lỗi serialize: {e}"))?;
    let sealed = seal_local_json(&text, &compute_machine_hwid(), "license_v1");
    let tmp = p.with_extension("json.tmp");
    fs::write(&tmp, sealed.as_bytes()).map_err(|e| format!("Lỗi ghi tạm license.json: {e}"))?;
    if p.exists() {
        let _ = fs::remove_file(&p);
    }
    fs::rename(&tmp, &p).map_err(|e| format!("Lỗi lưu license.json: {e}"))
}

fn remove_cached_license() -> Result<(), String> {
    let p = license_file_path();
    if p.exists() {
        fs::remove_file(p).map_err(|e| format!("Lỗi xóa license.json: {e}"))?;
    }
    Ok(())
}

pub fn is_offline_grace_valid(cached: &CachedLicense, hwid: &str, now_secs: u64) -> bool {
    if cached.machine_hwid != hwid {
        return false;
    }
    let has_identity = if cached.is_account_mode() {
        !cached.account_id.trim().is_empty() && !cached.proof.trim().is_empty()
    } else {
        !cached.license_key.trim().is_empty()
    };
    if !has_identity {
        return false;
    }
    now_secs.saturating_sub(cached.verified_at_unix) <= OFFLINE_GRACE_SECS
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn compute_machine_hwid() -> String {
    let guid = read_windows_machine_guid().unwrap_or_default();
    let comp = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "CH-PC".into());
    let seed = format!(
        "{}{}|{}",
        crate::obf_secrets::hwid_seed_prefix(),
        guid.trim(),
        comp.trim()
    );
    let digest = sha256_hex(seed.as_bytes());
    format!("CH-HWID-{}", digest[..16].to_ascii_uppercase())
}

fn read_windows_machine_guid() -> Option<String> {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("reg");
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

fn curl_executable() -> &'static str {
    #[cfg(windows)]
    {
        if Path::new(r"C:\Windows\System32\curl.exe").is_file() {
            r"C:\Windows\System32\curl.exe"
        } else {
            "curl"
        }
    }
    #[cfg(not(windows))]
    {
        "curl"
    }
}

fn http_json(method: &str, url: &str, json_body: Option<&str>) -> Result<(u16, String), String> {
    let mut cmd = Command::new(curl_executable());
    cmd.args([
        "-sS",
        "--connect-timeout",
        "10",
        "--max-time",
        "20",
        "-X",
        method,
        "-H",
        "Content-Type: application/json",
        "-w",
        "\n%{http_code}",
    ]);
    if json_body.is_some() {
        cmd.args(["-d", "@-"]);
        cmd.stdin(Stdio::piped());
    }
    cmd.arg(url);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không chạy được curl.exe: {e}"))?;

    if let Some(body) = json_body
        && let Some(mut stdin) = child.stdin.take()
    {
        stdin
            .write_all(body.as_bytes())
            .map_err(|e| format!("Lỗi ghi request body: {e}"))?;
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("Lỗi chờ phản hồi mạng: {e}"))?;
    if !out.status.success() {
        let err_msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err_msg.is_empty() {
            "Lỗi kết nối mạng".into()
        } else {
            err_msg
        });
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let trimmed = text.trim_end();
    let Some((body_part, code_part)) = trimmed.rsplit_once('\n') else {
        return Err("Phản hồi HTTP không hợp lệ".into());
    };
    let status = code_part
        .trim()
        .parse::<u16>()
        .map_err(|_| "Mã HTTP không hợp lệ".to_string())?;
    Ok((status, body_part.to_string()))
}

fn download_to_file(url: &str, dest: &Path) -> Result<(), String> {
    let mut cmd = Command::new(curl_executable());
    cmd.args([
        "-sS",
        "-L",
        "-f",
        "--connect-timeout",
        "15",
        "--max-time",
        "300",
        "-o",
        dest.to_string_lossy().as_ref(),
        url,
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let out = cmd
        .output()
        .map_err(|e| format!("Không tải được file cập nhật: {e}"))?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if msg.is_empty() {
            "Tải tệp cập nhật từ Server thất bại".into()
        } else {
            msg
        });
    }
    Ok(())
}

#[derive(Deserialize)]
struct ActivateResponse {
    ok: Option<bool>,
    valid: Option<bool>,
    error: Option<String>,
    account_id: Option<String>,
    license_key: Option<String>,
    plan: Option<String>,
    customer_name: Option<String>,
    expires_at: Option<String>,
    role: Option<String>,
    permissions: Option<Vec<String>>,
    allowed_stages: Option<Vec<String>>,
    can_resolve_issue: Option<bool>,
    proof: Option<String>,
}

fn login_account_remote(
    api_base: &str,
    account_id: &str,
    password: &str,
    hwid: &str,
    machine_name: &str,
) -> Result<CachedLicense, String> {
    let url = format!("{}/api/v1/auth/login", api_base.trim_end_matches('/'));
    let payload = serde_json::json!({
        "account_id": account_id,
        "password": password,
        "machine_hwid": hwid,
        "machine_name": machine_name,
        "os_info": std::env::consts::OS,
        "app_version": APP_VERSION,
    })
    .to_string();

    let (status, body) = http_json("POST", &url, Some(&payload))?;
    let parsed: ActivateResponse =
        serde_json::from_str(&body).map_err(|e| format!("Phản hồi JSON lỗi: {e}"))?;

    if status >= 400 || parsed.valid != Some(true) || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("Đăng nhập thất bại (HTTP {status})")));
    }

    Ok(CachedLicense {
        api_base: api_base.trim_end_matches('/').to_string(),
        auth_mode: "account".into(),
        account_id: parsed
            .account_id
            .unwrap_or_else(|| account_id.to_string()),
        license_key: String::new(),
        machine_hwid: hwid.to_string(),
        plan: parsed.plan.unwrap_or_else(|| "account".into()),
        customer_name: parsed.customer_name.unwrap_or_default(),
        role: parsed.role,
        permissions: parsed.permissions.unwrap_or_default(),
        allowed_stages: parsed.allowed_stages.unwrap_or_default(),
        can_resolve_issue: parsed.can_resolve_issue.unwrap_or(false),
        expires_at: parsed.expires_at,
        proof: parsed.proof.unwrap_or_default(),
        verified_at_unix: now_unix(),
    })
}

fn activate_remote(
    api_base: &str,
    license_key: &str,
    hwid: &str,
    machine_name: &str,
) -> Result<CachedLicense, String> {
    let url = format!("{}/api/v1/license/activate", api_base.trim_end_matches('/'));
    let payload = serde_json::json!({
        "license_key": license_key,
        "machine_hwid": hwid,
        "machine_name": machine_name,
        "os_info": std::env::consts::OS,
        "app_version": APP_VERSION,
    })
    .to_string();

    let (status, body) = http_json("POST", &url, Some(&payload))?;
    let parsed: ActivateResponse =
        serde_json::from_str(&body).map_err(|e| format!("Phản hồi JSON lỗi: {e}"))?;

    if status >= 400 || parsed.valid != Some(true) || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("Kích hoạt thất bại (HTTP {status})")));
    }

    Ok(CachedLicense {
        api_base: api_base.trim_end_matches('/').to_string(),
        auth_mode: "license".into(),
        account_id: String::new(),
        license_key: parsed
            .license_key
            .unwrap_or_else(|| license_key.to_string()),
        machine_hwid: hwid.to_string(),
        plan: parsed.plan.unwrap_or_else(|| "standard".into()),
        customer_name: parsed.customer_name.unwrap_or_default(),
        role: parsed.role,
        permissions: parsed.permissions.unwrap_or_default(),
        allowed_stages: Vec::new(),
        can_resolve_issue: false,
        expires_at: parsed.expires_at,
        proof: parsed.proof.unwrap_or_default(),
        verified_at_unix: now_unix(),
    })
}

#[derive(Deserialize)]
struct VerifyResponse {
    valid: Option<bool>,
    reason: Option<String>,
    error: Option<String>,
    plan: Option<String>,
    expires_at: Option<String>,
    role: Option<String>,
    permissions: Option<Vec<String>>,
    allowed_stages: Option<Vec<String>>,
    can_resolve_issue: Option<bool>,
    proof: Option<String>,
}

fn verify_remote(cached: &CachedLicense, hwid: &str) -> Result<CachedLicense, VerifyErr> {
    let is_acct = cached.is_account_mode();
    let url = if is_acct {
        format!("{}/api/v1/auth/verify", cached.api_base.trim_end_matches('/'))
    } else {
        format!(
            "{}/api/v1/license/verify",
            cached.api_base.trim_end_matches('/')
        )
    };
    let payload = if is_acct {
        serde_json::json!({
            "account_id": cached.account_id,
            "machine_hwid": hwid,
            "proof": cached.proof,
            "app_version": APP_VERSION,
        })
        .to_string()
    } else {
        serde_json::json!({
            "license_key": cached.license_key,
            "machine_hwid": hwid,
            "app_version": APP_VERSION,
        })
        .to_string()
    };

    let (status, body) =
        http_json("POST", &url, Some(&payload)).map_err(VerifyErr::Network)?;
    let parsed: VerifyResponse = serde_json::from_str(&body)
        .map_err(|e| VerifyErr::Network(format!("JSON lỗi: {e}")))?;

    if status == 401 || status == 403 || status == 404 || parsed.valid == Some(false) {
        let reason = parsed
            .reason
            .or(parsed.error)
            .unwrap_or_else(|| "Phiên không còn hợp lệ".into());
        let msg = match reason.as_str() {
            "expired" => "License Key đã hết hạn.".into(),
            "device_not_activated" => "Thiết bị này đã bị gỡ khỏi License.".into(),
            "device_logged_out" => "Phiên tài khoản trên máy này đã đăng xuất.".into(),
            "invalid_proof" => "Chứng thực phiên không hợp lệ, vui lòng đăng nhập lại.".into(),
            "status_revoked" => "License Key đã bị thu hồi.".into(),
            "status_suspended" | "user_suspended" => "Tài khoản/License đang bị tạm khóa.".into(),
            "user_disabled" => "Tài khoản đã bị vô hiệu hóa.".into(),
            "not_found" | "user_not_found" => {
                "Phiên đăng nhập cũ không còn tồn tại — vui lòng đăng nhập lại bằng Tài khoản Gmail.".into()
            }
            "permission_denied" => "Tài khoản không có quyền app.use.".into(),
            other => format!("Xác thực bị từ chối: {other}"),
        };
        return Err(VerifyErr::Rejected(msg));
    }

    if status >= 500 {
        return Err(VerifyErr::Network(format!("Máy chủ lỗi HTTP {status}")));
    }

    Ok(CachedLicense {
        api_base: cached.api_base.clone(),
        auth_mode: cached.auth_mode.clone(),
        account_id: cached.account_id.clone(),
        license_key: cached.license_key.clone(),
        machine_hwid: hwid.to_string(),
        plan: parsed.plan.unwrap_or_else(|| cached.plan.clone()),
        customer_name: cached.customer_name.clone(),
        role: parsed.role.or_else(|| cached.role.clone()),
        permissions: parsed
            .permissions
            .unwrap_or_else(|| cached.permissions.clone()),
        allowed_stages: parsed
            .allowed_stages
            .unwrap_or_else(|| cached.allowed_stages.clone()),
        can_resolve_issue: parsed
            .can_resolve_issue
            .unwrap_or(cached.can_resolve_issue),
        expires_at: parsed.expires_at.or_else(|| cached.expires_at.clone()),
        proof: parsed.proof.unwrap_or_else(|| cached.proof.clone()),
        verified_at_unix: now_unix(),
    })
}

fn logout_account_remote(api_base: &str, account_id: &str, hwid: &str) -> Result<(), String> {
    let url = format!("{}/api/v1/auth/logout", api_base.trim_end_matches('/'));
    let payload = serde_json::json!({
        "account_id": account_id,
        "machine_hwid": hwid,
    })
    .to_string();
    let (status, body) = http_json("POST", &url, Some(&payload))?;
    if status >= 400 {
        return Err(format!("HTTP {status}: {body}"));
    }
    Ok(())
}

fn deactivate_remote(api_base: &str, license_key: &str, hwid: &str) -> Result<(), String> {
    let url = format!(
        "{}/api/v1/license/deactivate",
        api_base.trim_end_matches('/')
    );
    let payload = serde_json::json!({
        "license_key": license_key,
        "machine_hwid": hwid,
    })
    .to_string();
    let (status, body) = http_json("POST", &url, Some(&payload))?;
    if status >= 400 {
        return Err(format!("HTTP {status}: {body}"));
    }
    Ok(())
}

#[derive(Deserialize)]
struct LatestUpdateResponse {
    ok: Option<bool>,
    has_update: Option<bool>,
    version: Option<String>,
    sha256: Option<String>,
    file_size: Option<u64>,
    is_mandatory: Option<bool>,
    release_notes: Option<String>,
    download_url: Option<String>,
}

fn check_latest_update(api_base: &str) -> Result<Option<UpdateInfo>, String> {
    let url = format!(
        "{}/api/v1/update/latest?channel=stable&current={}",
        api_base.trim_end_matches('/'),
        APP_VERSION
    );
    let (status, body) = http_json("GET", &url, None)?;
    if status >= 400 {
        return Err(format!("Kiểm tra cập nhật lỗi HTTP {status}"));
    }
    let parsed: LatestUpdateResponse =
        serde_json::from_str(&body).map_err(|e| format!("JSON update lỗi: {e}"))?;
    if parsed.ok != Some(true) || parsed.has_update != Some(true) {
        return Ok(None);
    }
    let Some(ver) = parsed.version else {
        return Ok(None);
    };
    if compare_semver(&ver, APP_VERSION) != Ordering::Greater {
        return Ok(None);
    }
    let Some(download_url) = parsed.download_url else {
        return Ok(None);
    };
    Ok(Some(UpdateInfo {
        version: ver,
        sha256: parsed.sha256.unwrap_or_default().to_lowercase(),
        file_size: parsed.file_size.unwrap_or(0),
        is_mandatory: parsed.is_mandatory.unwrap_or(false),
        release_notes: parsed.release_notes.unwrap_or_default(),
        download_url,
    }))
}

fn validate_sha256_hex(raw: &str) -> Result<String, String> {
    let expected = raw.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Thiếu hoặc sai định dạng mã băm SHA-256 từ máy chủ.".into());
    }
    Ok(expected)
}

fn download_and_launch_updater(info: &UpdateInfo) -> Result<(), String> {
    let expected_sha = validate_sha256_hex(&info.sha256)?;
    let cur_exe =
        std::env::current_exe().map_err(|e| format!("Không xác định được file đang chạy: {e}"))?;
    let temp_dir = std::env::temp_dir();
    let safe_ver = info
        .version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' })
        .collect::<String>();
    let dl_path = temp_dir.join(format!("ChinHuei_Door_Studio_update_{safe_ver}.exe"));
    if dl_path.exists() {
        let _ = fs::remove_file(&dl_path);
    }

    download_to_file(&info.download_url, &dl_path)?;

    let actual_sha = sha256_file_hex(&dl_path)?;
    if actual_sha != expected_sha {
        let _ = fs::remove_file(&dl_path);
        return Err(format!(
            "SHA-256 không khớp (tải về {actual_sha}, mong đợi {expected_sha})"
        ));
    }

    #[cfg(windows)]
    {
        let script_path = temp_dir.join("chinhuei_apply_update.cmd");
        let dl_s = dl_path.to_string_lossy();
        let cur_s = cur_exe.to_string_lossy();
        let cmd_body = format!(
            "@echo off\r\n\
             chcp 65001 >nul\r\n\
             setlocal\r\n\
             ping -n 2 127.0.0.1 >nul\r\n\
             for /L %%i in (1,1,20) do (\r\n\
               copy /Y \"{dl_s}\" \"{cur_s}\" >nul 2>&1 && goto :launched\r\n\
               ping -n 2 127.0.0.1 >nul\r\n\
             )\r\n\
             goto :cleanup\r\n\
             :launched\r\n\
             reg query \"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\ChinHuei_Door_Studio\" >nul 2>&1 && reg add \"HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\ChinHuei_Door_Studio\" /v DisplayVersion /t REG_SZ /d \"{safe_ver}\" /f >nul 2>&1\r\n\
             start \"\" \"{cur_s}\"\r\n\
             :cleanup\r\n\
             del /F /Q \"{dl_s}\" >nul 2>&1\r\n\
             del /F /Q \"%~f0\" >nul 2>&1\r\n"
        );
        fs::write(&script_path, cmd_body.as_bytes())
            .map_err(|e| format!("Lỗi tạo script cập nhật: {e}"))?;

        let mut cmd = Command::new("cmd.exe");
        cmd.args(["/C", script_path.to_string_lossy().as_ref()]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn()
            .map_err(|e| format!("Không chạy được trình cập nhật: {e}"))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = cur_exe;
        Err("Auto-update tự ghi đè hiện chỉ hỗ trợ Windows.".into())
    }
}

pub fn compare_semver(a: &str, b: &str) -> Ordering {
    let parse = |s: &str| -> [u32; 4] {
        let clean = s.trim().trim_start_matches(['v', 'V']);
        let mut out = [0u32; 4];
        for (i, part) in clean.split('.').take(4).enumerate() {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            out[i] = digits.parse::<u32>().unwrap_or(0);
        }
        out
    };
    parse(a).cmp(&parse(b))
}

pub fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("Không đọc được file kiểm tra SHA-256: {e}"))?;
    Ok(sha256_hex(&bytes))
}

pub fn sha256_hex(data: &[u8]) -> String {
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

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (slot, word_bytes) in w.iter_mut().take(16).zip(chunk.as_chunks::<4>().0) {
            *slot = u32::from_be_bytes(*word_bytes);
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
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        let vals = [a, b, c, d, e, f, g, hh];
        for (idx, v) in vals.into_iter().enumerate() {
            h[idx] = h[idx].wrapping_add(v);
        }
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{word:08x}");
    }
    hex
}

fn draw_brand_header_strip(
    ui: &mut egui::Ui,
    logo_tex: Option<&egui::TextureHandle>,
    subtitle: &str,
) {
    let w = ui.available_width().max(320.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 52.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, COLOR_NAV_BG);

    let cy = rect.center().y;
    if let Some(tex) = logo_tex {
        let logo_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 14.0, cy - 18.0),
            Vec2::new(36.0, 36.0),
        );
        p.image(
            tex.id(),
            logo_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    let tx = rect.left() + 60.0;
    p.text(
        Pos2::new(tx, cy - 1.0),
        Align2::LEFT_BOTTOM,
        "CHIN HUEI DOOR STUDIO",
        brand_font(14.0),
        Color32::WHITE,
    );
    p.text(
        Pos2::new(tx, cy + 2.0),
        Align2::LEFT_TOP,
        subtitle,
        bold_font(9.5),
        Color32::from_rgb(220, 224, 229),
    );
    p.hline(
        rect.x_range(),
        rect.bottom() - 1.0,
        Stroke::new(2.0, COLOR_BRAND_RED),
    );
}

pub fn draw_status_bar_badges(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    cloud: &mut CloudSyncState,
) {
    let (upd_text, upd_bg, upd_fg, upd_stroke) = match &cloud.update_status {
        UpdateStatus::Available(info) => (
            format!("Bản mới v{}", info.version),
            COLOR_BRAND_RED,
            Color32::WHITE,
            COLOR_BRAND_RED,
        ),
        UpdateStatus::Downloading | UpdateStatus::Applying => (
            "Đang cập nhật...".into(),
            COLOR_PRIMARY_SOFT,
            COLOR_PRIMARY_DARK,
            COLOR_PRIMARY,
        ),
        UpdateStatus::Checking => (
            format!("v{APP_VERSION}..."),
            COLOR_PANEL,
            COLOR_MUTED,
            COLOR_LINE,
        ),
        _ => (
            format!("v{APP_VERSION}"),
            COLOR_PANEL,
            COLOR_MUTED,
            COLOR_LINE,
        ),
    };

    let upd_btn = egui::Button::new(bold_text(upd_text, 10.5).color(upd_fg))
        .fill(upd_bg)
        .stroke(Stroke::new(1.0, upd_stroke))
        .corner_radius(CornerRadius::same(4))
        .min_size(Vec2::new(0.0, 18.0));
    if ui
        .add(upd_btn)
        .on_hover_text("Bấm để kiểm tra Bản quyền & Cập nhật từ Server")
        .clicked()
    {
        cloud.modal_open = true;
        cloud.start_check_update(ctx);
    }

    let (lic_text, lic_bg, lic_fg, lic_stroke) = match &cloud.license_status {
        LicenseStatus::Active { offline_grace: false } => {
            let label = match cloud.cached.as_ref() {
                Some(c) if c.is_account_mode() => format!("TK: {}", c.account_id),
                Some(c) => format!("License: {}", c.plan.to_uppercase()),
                None => "ACTIVE".into(),
            };
            (
                label,
                Color32::from_rgb(234, 248, 240),
                COLOR_GOOD,
                COLOR_GOOD,
            )
        }
        LicenseStatus::Active { offline_grace: true } => (
            "License: Offline".into(),
            Color32::from_rgb(254, 243, 199),
            Color32::from_rgb(180, 83, 9),
            Color32::from_rgb(217, 119, 6),
        ),
        LicenseStatus::Checking => (
            "License: Đang kiểm tra".into(),
            COLOR_PRIMARY_SOFT,
            COLOR_PRIMARY_DARK,
            COLOR_PRIMARY,
        ),
        _ => (
            "Chưa kích hoạt".into(),
            Color32::from_rgb(254, 242, 242),
            COLOR_DANGER,
            COLOR_DANGER,
        ),
    };

    let lic_btn = egui::Button::new(bold_text(lic_text, 10.5).color(lic_fg))
        .fill(lic_bg)
        .stroke(Stroke::new(1.0, lic_stroke))
        .corner_radius(CornerRadius::same(4))
        .min_size(Vec2::new(0.0, 18.0));
    if ui
        .add(lic_btn)
        .on_hover_text("Quản lý License HWID & Phân quyền")
        .clicked()
    {
        cloud.modal_open = true;
    }
}

pub fn draw_license_gate_overlay(
    ctx: &egui::Context,
    cloud: &mut CloudSyncState,
    logo_tex: Option<&egui::TextureHandle>,
) {
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::unique("chinhuei_license_gate_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(38, 38, 38, 175));
        });

    let card_w = (screen.width() - 40.0).clamp(380.0, 520.0);
    egui::Window::new("chinhuei_license_gate_win")
        .order(egui::Order::Foreground)
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(card_w, 0.0))
        .frame(
            egui::Frame::new()
                .fill(COLOR_PANEL)
                .stroke(Stroke::new(1.0, COLOR_LINE_DARK))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            draw_brand_header_strip(ui, logo_tex, "ĐĂNG NHẬP TÀI KHOẢN CHIN HUEI");
            egui::Frame::new()
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        brand_text("ĐĂNG NHẬP BẰNG TÀI KHOẢN GMAIL", 14.5).color(COLOR_INK),
                    );
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(
                            "Toàn bộ tài khoản đăng ký qua Gmail & xác nhận trước khi dùng. Chưa có tài khoản hãy bấm Đăng ký tài khoản mới.",
                        )
                        .size(12.0)
                        .color(COLOR_MUTED),
                    );
                    ui.add_space(8.0);
                    ui.label(bold_text("Tài khoản (Gmail / ID):", 12.0).color(COLOR_INK));
                    ui.add(
                        egui::TextEdit::singleline(&mut cloud.account_id_input)
                            .hint_text("VD: tenban@gmail.com hoặc plasticchinhuei@gmail.com")
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(6.0);
                    ui.label(bold_text("Mật khẩu:", 12.0).color(COLOR_INK));
                    let pw_resp = ui.add(
                        egui::TextEdit::singleline(&mut cloud.password_input)
                            .password(true)
                            .hint_text("Nhập mật khẩu...")
                            .desired_width(f32::INFINITY),
                    );
                    let submit_account = pw_resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter));

                    ui.add_space(10.0);
                    let (msg_bg, msg_border, msg_fg) = if cloud.status_is_err {
                        (
                            Color32::from_rgb(254, 242, 242),
                            COLOR_DANGER,
                            COLOR_DANGER,
                        )
                    } else {
                        (COLOR_PANEL_SUB, COLOR_LINE, COLOR_INK)
                    };
                    egui::Frame::new()
                        .fill(msg_bg)
                        .stroke(Stroke::new(1.0, msg_border))
                        .corner_radius(5)
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(&cloud.status_note).size(12.0).color(msg_fg));
                        });

                    if let UpdateStatus::Available(info) = cloud.update_status.clone() {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                bold_text(format!("Có bản cập nhật mới v{}", info.version), 11.5)
                                    .color(COLOR_BRAND_RED),
                            );
                            if ui.add(mn_secondary_button("Cập nhật ngay", 11.0)).clicked() {
                                cloud.start_download_and_apply_update(ctx, info);
                            }
                        });
                    }

                    ui.add_space(12.0);
                    ui.horizontal_wrapped(|ui| {
                        let cta_label = if cloud.busy_license {
                            "ĐANG ĐĂNG NHẬP..."
                        } else {
                            "ĐĂNG NHẬP"
                        };
                        let cta = egui::Button::new(
                            brand_text(cta_label, 12.0).color(Color32::WHITE),
                        )
                        .fill(COLOR_BRAND_RED)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(5))
                        .min_size(Vec2::new(145.0, 32.0));
                        if (ui.add_enabled(!cloud.busy_license, cta).clicked() || submit_account)
                            && !cloud.busy_license
                        {
                            cloud.start_account_login(ctx);
                        }
                        if ui
                            .add_enabled(
                                !cloud.busy_license,
                                mn_secondary_button("Đăng ký tài khoản mới", 11.5),
                            )
                            .clicked()
                        {
                            cloud.open_register_page();
                        }

                        if cloud.cached.is_some()
                            && ui
                                .add_enabled(
                                    !cloud.busy_license,
                                    mn_secondary_button("Thử xác thực lại", 11.5),
                                )
                                .clicked()
                        {
                            cloud.start_verify(ctx);
                        }
                    });
                });
        });
}

pub fn draw_license_update_modal(
    ctx: &egui::Context,
    cloud: &mut CloudSyncState,
    logo_tex: Option<&egui::TextureHandle>,
) {
    let mut open = cloud.modal_open;
    egui::Window::new("chinhuei_cloud_modal")
        .order(egui::Order::Foreground)
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .open(&mut open)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(520.0, 0.0))
        .frame(
            egui::Frame::new()
                .fill(COLOR_PANEL)
                .stroke(Stroke::new(1.0, COLOR_LINE_DARK))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            draw_brand_header_strip(ui, logo_tex, "TÀI KHOẢN & CẬP NHẬT TỰ ĐỘNG");
            egui::Frame::new()
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());

                    // Account section
                    ui.label(brand_text("THÔNG TIN TÀI KHOẢN", 13.0).color(COLOR_INK));
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(COLOR_PANEL_SUB)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(6)
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if let Some(c) = &cloud.cached {
                                if c.is_account_mode() {
                                    ui.horizontal(|ui| {
                                        ui.label(bold_text("Tài khoản:", 12.0).color(COLOR_MUTED));
                                        ui.label(RichText::new(&c.account_id).monospace().size(12.0));
                                    });
                                } else {
                                    ui.horizontal(|ui| {
                                        ui.label(bold_text("Key:", 12.0).color(COLOR_MUTED));
                                        ui.label(RichText::new(&c.license_key).monospace().size(12.0));
                                        if ui.add(mn_secondary_button("Copy", 10.5)).clicked() {
                                            ctx.copy_text(c.license_key.clone());
                                        }
                                    });
                                }
                                ui.label(
                                    RichText::new(format!(
                                        "Gói: {} · Khách hàng: {} · Vai trò: {}",
                                        c.plan.to_uppercase(),
                                        if c.customer_name.is_empty() {
                                            "-"
                                        } else {
                                            &c.customer_name
                                        },
                                        c.role.as_deref().unwrap_or("standard_client")
                                    ))
                                    .size(12.0),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "Quyền: {} · Hạn: {}",
                                        if c.permissions.is_empty() {
                                            "Mặc định".into()
                                        } else {
                                            c.permissions.join(", ")
                                        },
                                        c.expires_at
                                            .as_deref()
                                            .map(|s| s.get(..10).unwrap_or(s))
                                            .unwrap_or("Vĩnh viễn")
                                    ))
                                    .size(11.5)
                                    .color(COLOR_MUTED),
                                );
                            }
                            ui.label(
                                RichText::new(&cloud.status_note)
                                    .size(11.5)
                                    .color(if cloud.status_is_err {
                                        COLOR_DANGER
                                    } else {
                                        COLOR_GOOD
                                    }),
                            );
                        });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !cloud.busy_license,
                                mn_secondary_button("Xác thực lại", 11.5),
                            )
                            .clicked()
                        {
                            cloud.start_verify(ctx);
                        }
                        let deact_lbl = if cloud.cached.as_ref().is_some_and(CachedLicense::is_account_mode) {
                            "Đăng xuất tài khoản"
                        } else {
                            "Hủy kích hoạt máy này"
                        };
                        if ui
                            .add_enabled(
                                !cloud.busy_license && cloud.cached.is_some(),
                                egui::Button::new(
                                    bold_text(deact_lbl, 11.5).color(COLOR_DANGER),
                                )
                                .fill(COLOR_PANEL)
                                .stroke(Stroke::new(1.0, Color32::from_rgb(252, 165, 165)))
                                .corner_radius(CornerRadius::same(5)),
                            )
                            .clicked()
                        {
                            cloud.start_deactivate(ctx);
                        }
                    });

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Auto Update section
                    ui.label(brand_text("CẬP NHẬT TỰ ĐỘNG (SERVER)", 13.0).color(COLOR_INK));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("Phiên bản hiện tại: v{APP_VERSION}"))
                            .size(12.0)
                            .color(COLOR_INK),
                    );
                    match cloud.update_status.clone() {
                        UpdateStatus::Idle | UpdateStatus::Checking => {
                            ui.label(
                                RichText::new("Đang kiểm tra bản cập nhật trên Server...")
                                    .size(12.0)
                                    .color(COLOR_MUTED),
                            );
                        }
                        UpdateStatus::UpToDate => {
                            ui.label(
                                RichText::new("Bạn đang sử dụng phiên bản mới nhất.")
                                    .size(12.0)
                                    .color(COLOR_GOOD),
                            );
                        }
                        UpdateStatus::Available(info) => {
                            let mb = info.file_size as f64 / (1024.0 * 1024.0);
                            let mand = if info.is_mandatory { " [Bắt buộc]" } else { "" };
                            ui.label(
                                bold_text(
                                    format!("Có bản mới: v{} ({mb:.2} MB){mand}", info.version),
                                    12.5,
                                )
                                .color(COLOR_BRAND_RED),
                            );
                            if !info.release_notes.is_empty() {
                                ui.label(
                                    RichText::new(&info.release_notes)
                                        .size(11.5)
                                        .color(COLOR_MUTED),
                                );
                            }
                            ui.add_space(6.0);
                            let btn = egui::Button::new(
                                brand_text("TẢI & CẬP NHẬT NGAY", 11.5).color(Color32::WHITE),
                            )
                            .fill(COLOR_BRAND_RED)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(5));
                            if ui.add(btn).clicked() {
                                cloud.start_download_and_apply_update(ctx, info);
                            }
                        }
                        UpdateStatus::Downloading => {
                            ui.label(
                                bold_text("Đang tải bản cập nhật và kiểm tra SHA-256...", 12.0)
                                    .color(COLOR_PRIMARY_DARK),
                            );
                        }
                        UpdateStatus::Applying => {
                            ui.label(
                                bold_text("Đang khởi động lại để hoàn tất cập nhật...", 12.0)
                                    .color(COLOR_GOOD),
                            );
                        }
                        UpdateStatus::Error(e) => {
                            ui.label(RichText::new(e).size(12.0).color(COLOR_DANGER));
                        }
                    }

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        let checking = matches!(
                            cloud.update_status,
                            UpdateStatus::Checking
                                | UpdateStatus::Downloading
                                | UpdateStatus::Applying
                        );
                        if ui
                            .add_enabled(
                                !checking,
                                mn_secondary_button("Kiểm tra cập nhật", 11.5),
                            )
                            .clicked()
                        {
                            cloud.start_check_update(ctx);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(mn_secondary_button("Đóng", 12.0)).clicked() {
                                cloud.modal_open = false;
                            }
                        });
                    });
                });
        });
    if !open {
        cloud.modal_open = false;
    }
}

pub fn draw_auto_update_prompt_modal(
    ctx: &egui::Context,
    cloud: &mut CloudSyncState,
    logo_tex: Option<&egui::TextureHandle>,
) {
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::unique("chinhuei_auto_update_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(15, 23, 42, 165));
        });

    let card_w = (screen.width() - 48.0).clamp(380.0, 500.0);
    egui::Area::new(egui::Id::unique("chinhuei_auto_update_card"))
        .order(egui::Order::Tooltip)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(COLOR_PANEL)
                .stroke(Stroke::new(1.5, COLOR_BRAND_RED))
                .corner_radius(CornerRadius::same(8))
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(0, 0, 0, 70),
                })
                .inner_margin(Margin::same(0))
                .show(ui, |ui| {
                    ui.set_width(card_w);
                    draw_brand_header_strip(ui, logo_tex, "CẬP NHẬT PHIÊN BẢN MỚI");

                    egui::Frame::new()
                        .fill(COLOR_PANEL)
                        .inner_margin(Margin::same(16))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match cloud.update_status.clone() {
                                UpdateStatus::Available(info) => {
                                    let mb = info.file_size as f64 / (1024.0 * 1024.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            brand_text("PHÁT HIỆN PHIÊN BẢN MỚI", 14.0)
                                                .color(COLOR_INK),
                                        );
                                        if info.is_mandatory {
                                            egui::Frame::new()
                                                .fill(COLOR_BRAND_RED)
                                                .corner_radius(CornerRadius::same(4))
                                                .inner_margin(Margin::symmetric(6, 2))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        bold_text("BẮT BUỘC", 10.0)
                                                            .color(Color32::WHITE),
                                                    );
                                                });
                                        }
                                    });
                                    ui.add_space(6.0);
                                    egui::Frame::new()
                                        .fill(COLOR_PANEL_SUB)
                                        .stroke(Stroke::new(1.0, COLOR_LINE))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(10, 8))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.label(
                                                bold_text(
                                                    format!(
                                                        "v{APP_VERSION}  ->  v{}  ({mb:.2} MB)",
                                                        info.version
                                                    ),
                                                    13.0,
                                                )
                                                .color(COLOR_PRIMARY_DARK),
                                            );
                                            ui.label(
                                                RichText::new(
                                                    "Dữ liệu, tài khoản và cài đặt máy được giữ nguyên 100%.",
                                                )
                                                .size(11.5)
                                                .color(COLOR_MUTED),
                                            );
                                        });

                                    ui.add_space(8.0);
                                    ui.label(
                                        bold_text("Nội dung cập nhật:", 12.0).color(COLOR_INK),
                                    );
                                    let notes_text = if info.release_notes.trim().is_empty() {
                                        "Cải thiện hiệu năng, bảo mật và sửa lỗi."
                                    } else {
                                        info.release_notes.trim()
                                    };
                                    egui::Frame::new()
                                        .fill(COLOR_PANEL_SUB)
                                        .stroke(Stroke::new(1.0, COLOR_LINE))
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::same(8))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            egui::ScrollArea::vertical()
                                                .max_height(110.0)
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(notes_text)
                                                            .size(12.0)
                                                            .color(COLOR_INK),
                                                    );
                                                });
                                        });

                                    ui.add_space(12.0);
                                    ui.horizontal(|ui| {
                                        let cta = egui::Button::new(
                                            brand_text("XÁC NHẬN TẢI & CẬP NHẬT NGAY", 12.0)
                                                .color(Color32::WHITE),
                                        )
                                        .fill(COLOR_BRAND_RED)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(6))
                                        .min_size(Vec2::new(235.0, 34.0));
                                        if ui.add(cta).clicked() {
                                            cloud.start_download_and_apply_update(ctx, info.clone());
                                        }
                                        if !info.is_mandatory {
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(mn_secondary_button("Để sau", 12.0))
                                                        .clicked()
                                                    {
                                                        cloud.dismiss_update_prompt();
                                                    }
                                                },
                                            );
                                        }
                                    });
                                }
                                UpdateStatus::Downloading => {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(
                                            bold_text(
                                                "Đang tải bản cập nhật từ máy chủ và xác minh SHA-256...",
                                                12.5,
                                            )
                                            .color(COLOR_PRIMARY_DARK),
                                        );
                                    });
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new("Vui lòng không tắt nguồn hoặc ngắt mạng.")
                                            .size(11.5)
                                            .color(COLOR_MUTED),
                                    );
                                }
                                UpdateStatus::Applying => {
                                    ui.label(
                                        bold_text(
                                            "Xác minh SHA-256 thành công — đang khởi động lại để cập nhật...",
                                            12.5,
                                        )
                                        .color(COLOR_GOOD),
                                    );
                                }
                                UpdateStatus::Error(err) => {
                                    ui.label(
                                        bold_text("Cập nhật chưa thành công:", 12.5)
                                            .color(COLOR_DANGER),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(err).size(12.0).color(COLOR_DANGER),
                                    );
                                    ui.add_space(10.0);
                                    ui.horizontal(|ui| {
                                        if ui
                                            .add(mn_secondary_button("Thử kiểm tra lại", 12.0))
                                            .clicked()
                                        {
                                            cloud.start_check_update(ctx);
                                        }
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(mn_secondary_button("Đóng", 12.0))
                                                    .clicked()
                                                {
                                                    cloud.dismiss_update_prompt();
                                                }
                                            },
                                        );
                                    });
                                }
                                _ => {}
                            }
                        });
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn semver_comparison_works() {
        assert_eq!(compare_semver("0.1.0", "0.1.0"), Ordering::Equal);
        assert_eq!(compare_semver("0.2.0", "0.1.9"), Ordering::Greater);
        assert_eq!(compare_semver("v1.0.0", "0.9.9"), Ordering::Greater);
        assert_eq!(compare_semver("0.1.0", "0.1.1"), Ordering::Less);
        assert_eq!(compare_semver("0.0.0.1", "0.0.0.2"), Ordering::Less);
        assert_eq!(compare_semver("0.0.0.1", "0.0.0.1"), Ordering::Equal);
        assert_eq!(compare_semver("0.0.0.1", "0.1.0"), Ordering::Less);
        assert_eq!(compare_semver("1.0.0.0", "0.9.9.9"), Ordering::Greater);
    }

    #[test]
    fn local_json_seal_roundtrip_and_tamper_detection() {
        let payload = r#"{"role":"viewer","verified_at_unix":1000}"#;
        let sealed = seal_local_json(payload, "CH-HWID-AAA", "license_v1");
        assert!(sealed.starts_with(SEAL_PREFIX));
        assert!(!sealed.contains("viewer"));
        assert_eq!(
            unseal_local_json(&sealed, "CH-HWID-AAA", "license_v1").as_deref(),
            Some(payload)
        );
        // Wrong machine key must fail
        assert!(unseal_local_json(&sealed, "CH-HWID-BBB", "license_v1").is_none());
        // Tampered ciphertext must fail
        let mut parts: Vec<String> = sealed
            .strip_prefix(SEAL_PREFIX)
            .unwrap()
            .split(':')
            .map(String::from)
            .collect();
        let mut ct_bytes = hex_decode(&parts[1]).unwrap();
        ct_bytes[0] ^= 0x01;
        parts[1] = hex_encode(&ct_bytes);
        let bad_ct = format!("{SEAL_PREFIX}{}", parts.join(":"));
        assert!(unseal_local_json(&bad_ct, "CH-HWID-AAA", "license_v1").is_none());
        // Tampered MAC must fail
        let mut parts2: Vec<String> = sealed
            .strip_prefix(SEAL_PREFIX)
            .unwrap()
            .split(':')
            .map(String::from)
            .collect();
        let mut mac_bytes = hex_decode(&parts2[2]).unwrap();
        mac_bytes[0] ^= 0xFF;
        parts2[2] = hex_encode(&mac_bytes);
        let bad_mac = format!("{SEAL_PREFIX}{}", parts2.join(":"));
        assert!(unseal_local_json(&bad_mac, "CH-HWID-AAA", "license_v1").is_none());
    }

    #[test]
    fn license_path_is_isolated_from_mn_class() {
        let path = license_file_path();
        let lower = path.to_string_lossy().to_ascii_lowercase();
        assert!(lower.contains("chinhuei_door_studio"));
        assert!(!lower.contains("mn_class"));
        assert!(!lower.contains("mn_door"));
    }

    #[test]
    fn offline_grace_respects_hwid_and_window() {
        let cached = CachedLicense {
            api_base: default_api_base().into(),
            auth_mode: "license".into(),
            account_id: String::new(),
            license_key: "CH-AAAA-BBBB-CCCC-DDDD".into(),
            machine_hwid: "CH-HWID-1234567890ABCDEF".into(),
            plan: "pro".into(),
            customer_name: "Test".into(),
            role: None,
            permissions: vec!["app.use".into()],
            allowed_stages: Vec::new(),
            can_resolve_issue: false,
            expires_at: None,
            proof: "sig".into(),
            verified_at_unix: 1_000_000,
        };
        assert!(is_offline_grace_valid(
            &cached,
            "CH-HWID-1234567890ABCDEF",
            1_000_000 + OFFLINE_GRACE_SECS
        ));
        assert!(!is_offline_grace_valid(
            &cached,
            "CH-HWID-1234567890ABCDEF",
            1_000_000 + OFFLINE_GRACE_SECS + 1
        ));
        assert!(!is_offline_grace_valid(
            &cached,
            "CH-HWID-OTHER",
            1_000_000 + 10
        ));

        let acct_cached = CachedLicense {
            api_base: default_api_base().into(),
            auth_mode: "account".into(),
            account_id: "admin".into(),
            license_key: String::new(),
            machine_hwid: "CH-HWID-1234567890ABCDEF".into(),
            plan: "super_admin".into(),
            customer_name: "Admin".into(),
            role: Some("super_admin".into()),
            permissions: vec!["app.use".into(), "gcode.export".into()],
            allowed_stages: Vec::new(),
            can_resolve_issue: true,
            expires_at: None,
            proof: "signed_proof".into(),
            verified_at_unix: 1_000_000,
        };
        assert!(is_offline_grace_valid(
            &acct_cached,
            "CH-HWID-1234567890ABCDEF",
            1_000_000 + 60
        ));
        let legacy_json = r#"{
            "api_base":"https://example.workers.dev",
            "license_key":"CH-1111-2222-3333-4444",
            "machine_hwid":"CH-HWID-1234567890ABCDEF",
            "plan":"standard",
            "customer_name":"C",
            "role":null,
            "permissions":["app.use"],
            "expires_at":null,
            "proof":"p",
            "verified_at_unix":1000000
        }"#;
        let legacy: CachedLicense = serde_json::from_str(legacy_json).unwrap();
        assert!(!legacy.is_account_mode());
        assert!(is_offline_grace_valid(&legacy, "CH-HWID-1234567890ABCDEF", 1_000_010));
    }

    fn make_test_cloud_state(role: &str, perms: &[&str], stages: &[&str]) -> CloudSyncState {
        let (tx, rx) = mpsc::channel();
        CloudSyncState {
            machine_hwid: "CH-HWID-TEST".into(),
            machine_name: "TEST-PC".into(),
            api_base: default_api_base().into(),
            gate_tab: GateAuthTab::Account,
            account_id_input: "tester".into(),
            password_input: String::new(),
            key_input: String::new(),
            cached: Some(CachedLicense {
                api_base: default_api_base().into(),
                auth_mode: "account".into(),
                account_id: "tester".into(),
                license_key: String::new(),
                machine_hwid: "CH-HWID-TEST".into(),
                plan: role.into(),
                customer_name: "Tester".into(),
                role: Some(role.into()),
                permissions: perms.iter().map(|s| (*s).to_string()).collect(),
                allowed_stages: stages.iter().map(|s| (*s).to_string()).collect(),
                can_resolve_issue: false,
                expires_at: None,
                proof: "p".into(),
                verified_at_unix: 1_000_000,
            }),
            license_status: LicenseStatus::Active {
                offline_grace: false,
            },
            update_status: UpdateStatus::Idle,
            busy_license: false,
            modal_open: false,
            update_prompt_open: false,
            dismissed_update_version: None,
            update_check_interval_secs: 1800,
            status_note: String::new(),
            status_is_err: false,
            pending_restart: false,
            last_auto_verify: Instant::now(),
            last_update_check: Instant::now(),
            tx,
            rx,
        }
    }

    #[test]
    fn rbac_viewer_is_restricted_and_manager_has_full_access() {
        let viewer = make_test_cloud_state("viewer", &["app.use", "workflow.dashboard.view"], &[]);
        assert!(viewer.has_permission("app.use"));
        assert!(!viewer.has_permission("gcode.export"));
        assert!(!viewer.can_create_orders());
        assert!(!viewer.can_manage_orders());
        assert!(!viewer.can_operate_stage("cnc_cut"));
        assert!(!viewer.can_open_admin());

        let sale = make_test_cloud_state(
            "sale",
            &["app.use", "orders.create", "orders.manage", "workflow.sale.confirm"],
            &["sale_confirm"],
        );
        assert!(sale.can_create_orders());
        assert!(sale.can_manage_orders());
        assert!(sale.can_operate_stage("sale_confirm"));
        assert!(!sale.can_operate_stage("cnc_cut"));
        assert!(!sale.can_open_admin());

        let mgr = make_test_cloud_state(
            "production_manager",
            &["app.use", "gcode.export", "orders.create", "orders.manage"],
            &["*"],
        );
        assert!(mgr.has_permission("gcode.export"));
        assert!(mgr.can_create_orders());
        assert!(mgr.can_manage_orders());
        assert!(mgr.can_operate_stage("cnc_cut"));
        assert!(!mgr.can_open_admin());

        let super_admin = make_test_cloud_state("super_admin", &["app.use"], &["*"]);
        assert!(super_admin.can_create_orders());
        assert!(super_admin.can_open_admin());
    }

    #[test]
    fn periodic_update_check_value_zero_disables_polling() {
        let mut st = make_test_cloud_state("viewer", &["app.use"], &[]);
        st.update_check_interval_secs = 0;
        let future = Instant::now() + Duration::from_secs(99_999);
        assert!(!st.is_periodic_update_check_due(future));

        st.update_check_interval_secs = 60;
        assert!(!st.is_periodic_update_check_due(Instant::now()));
        assert!(st.is_periodic_update_check_due(Instant::now() + Duration::from_secs(61)));
    }

    #[test]
    fn update_prompt_dismiss_and_mandatory_behavior() {
        let mut st = make_test_cloud_state("viewer", &["app.use"], &[]);
        let opt_info = UpdateInfo {
            version: "0.0.0.2".into(),
            sha256: "a".repeat(64),
            file_size: 8_000_000,
            is_mandatory: false,
            release_notes: "Fix".into(),
            download_url: "https://example.invalid/exe".into(),
        };
        st.update_status = UpdateStatus::Available(opt_info);
        st.update_prompt_open = true;
        assert!(st.should_show_update_prompt());
        st.dismiss_update_prompt();
        assert!(!st.should_show_update_prompt());

        // Newer version must show popup again
        let newer = UpdateInfo {
            version: "0.0.0.3".into(),
            sha256: "b".repeat(64),
            file_size: 8_000_000,
            is_mandatory: false,
            release_notes: "Newer".into(),
            download_url: "https://example.invalid/exe3".into(),
        };
        st.update_status = UpdateStatus::Available(newer);
        st.update_prompt_open = true;
        assert!(st.should_show_update_prompt());

        // Mandatory version cannot be dismissed
        let mand = UpdateInfo {
            version: "0.0.0.4".into(),
            sha256: "c".repeat(64),
            file_size: 8_000_000,
            is_mandatory: true,
            release_notes: "Security".into(),
            download_url: "https://example.invalid/exe4".into(),
        };
        st.update_status = UpdateStatus::Available(mand);
        st.dismiss_update_prompt();
        assert!(st.should_show_update_prompt());
    }

    #[test]
    fn updater_rejects_empty_or_invalid_sha256() {
        assert!(validate_sha256_hex("").is_err());
        assert!(validate_sha256_hex("abc").is_err());
        assert!(validate_sha256_hex(&"z".repeat(64)).is_err());
        let ok = "a".repeat(64);
        assert_eq!(validate_sha256_hex(&ok.to_uppercase()).unwrap(), ok);
    }
}
