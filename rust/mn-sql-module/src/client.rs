#![forbid(unsafe_code)]

use crate::config::{
    ConnectionMode, MnSqlModuleConfig, MnSqlSessionTokens, clear_session,
    discover_local_bridge_token, load_session, save_session,
};
use mn_sql_protocol::auth::{
    AuthTokenResponse, AuthUserProfile, DevLoginRequest, LogoutRequest, PasswordLoginRequest,
    RefreshRequest,
};
use mn_sql_protocol::roles::ClientSource;
use mn_sql_protocol::sync::SyncDeltaResponse;
use mn_sql_protocol::workflow::{
    CreateWorkItemRequest, QrCheckinRequest, SaveWorkflowTemplateRequest, StepActionRequest,
    WorkItemDetailResponse, WorkItemSummary, WorkflowTemplateView,
};
use serde::Deserialize;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub enum SyncCommand {
    ReloadConfig(MnSqlModuleConfig),
    HealthCheck,
    DevLogin {
        email: String,
        full_name: Option<String>,
    },
    PasswordLogin {
        username: String,
        password: String,
    },
    RefreshSession,
    Logout,
    FetchWorkflows,
    SaveWorkflow(SaveWorkflowTemplateRequest),
    ListWorkItems,
    GetWorkItem(String),
    CreateWorkItem(CreateWorkItemRequest),
    StepAction {
        work_item_id: String,
        step_no: u8,
        req: StepActionRequest,
    },
    QrCheckin(QrCheckinRequest),
    PullDelta {
        since_seq: i64,
    },
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum SyncEvent {
    HealthOk {
        service: String,
        workflow_steps: i64,
    },
    LoggedIn(AuthUserProfile),
    LoggedOut,
    WorkflowsLoaded(Vec<WorkflowTemplateView>),
    WorkflowSaved(WorkflowTemplateView),
    WorkItemsListed(Vec<WorkItemSummary>),
    WorkItemDetail(WorkItemDetailResponse),
    DeltaPulled(SyncDeltaResponse),
    SyncDisabledOffline(String),
    Error {
        status: Option<u16>,
        message: String,
    },
}

#[derive(Debug, Deserialize)]
struct HealthResp {
    service: Option<String>,
    std_7_steps_count: Option<i64>,
    default_steps_count: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct WorkflowsListResp {
    workflows: Vec<WorkflowTemplateView>,
}

#[derive(Debug, Deserialize)]
struct WorkflowSavedResp {
    workflow: Option<WorkflowTemplateView>,
}

#[derive(Debug, Deserialize)]
struct WorkItemsListResp {
    work_items: Vec<WorkItemSummary>,
}

#[derive(Debug, Deserialize)]
struct WorkItemDetailWrapperResp {
    detail: WorkItemDetailResponse,
}

pub struct WorkflowSyncClient {
    tx: Sender<SyncCommand>,
    rx: Receiver<SyncEvent>,
}

impl WorkflowSyncClient {
    pub fn start(initial_config: MnSqlModuleConfig) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<SyncCommand>();
        let (ev_tx, ev_rx) = mpsc::channel::<SyncEvent>();

        thread::Builder::new()
            .name("chinhuei-workflow-sync".into())
            .spawn(move || {
                worker_loop(initial_config, cmd_rx, ev_tx);
            })
            .ok();

        Self {
            tx: cmd_tx,
            rx: ev_rx,
        }
    }

    pub fn send(&self, cmd: SyncCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn try_recv(&self) -> Option<SyncEvent> {
        self.rx.try_recv().ok()
    }
}

fn worker_loop(
    mut cfg: MnSqlModuleConfig,
    cmd_rx: Receiver<SyncCommand>,
    ev_tx: Sender<SyncEvent>,
) {
    let mut session = load_session();

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            SyncCommand::ReloadConfig(new_cfg) => {
                cfg = new_cfg;
                continue;
            }
            SyncCommand::Logout => {
                if cfg.sync_enabled != 0 && !session.refresh_token.is_empty() {
                    let body = serde_json::to_string(&LogoutRequest {
                        refresh_token: session.refresh_token.clone(),
                    })
                    .ok();
                    let _ = call_api(&cfg, &session, "POST", "/api/v1/auth/logout", body.as_deref(), false);
                }
                session = MnSqlSessionTokens::default();
                let _ = clear_session();
                let _ = ev_tx.send(SyncEvent::LoggedOut);
                continue;
            }
            _ => {}
        }

        // Value = 0 rule: sync_enabled == 0 disables all network sync calls.
        if cfg.sync_enabled == 0 {
            let _ = ev_tx.send(SyncEvent::SyncDisabledOffline(
                "Module MN_SQL đang tắt đồng bộ (sync_enabled = 0 — chế độ Offline).".into(),
            ));
            continue;
        }

        let event = execute_online_command(&cfg, &mut session, cmd);
        let _ = ev_tx.send(event);
    }
}

fn execute_online_command(
    cfg: &MnSqlModuleConfig,
    session: &mut MnSqlSessionTokens,
    cmd: SyncCommand,
) -> SyncEvent {
    match cmd {
        SyncCommand::HealthCheck => match call_api(cfg, session, "GET", "/api/v1/health", None, false) {
            Ok((200, body)) => match serde_json::from_str::<HealthResp>(&body) {
                Ok(h) => SyncEvent::HealthOk {
                    service: h.service.unwrap_or_else(|| "chinhuei-workflow-api".into()),
                    workflow_steps: h.default_steps_count.or(h.std_7_steps_count).unwrap_or(7),
                },
                Err(e) => SyncEvent::Error {
                    status: Some(200),
                    message: format!("Lỗi phân tích /health: {e}"),
                },
            },
            Ok((st, body)) => api_error(st, &body),
            Err(e) => SyncEvent::Error {
                status: None,
                message: e,
            },
        },
        SyncCommand::DevLogin { email, full_name } => {
            let req = DevLoginRequest {
                email,
                full_name,
                client_source: ClientSource::PcDesktop,
                device_id: Some(cfg.device_id.clone()),
            };
            let body = match serde_json::to_string(&req) {
                Ok(b) => b,
                Err(e) => {
                    return SyncEvent::Error {
                        status: None,
                        message: e.to_string(),
                    };
                }
            };
            match call_api(cfg, session, "POST", "/api/v1/auth/dev-login", Some(&body), false) {
                Ok((200, resp_body)) => parse_auth_response(session, &resp_body),
                Ok((st, resp_body)) => api_error(st, &resp_body),
                Err(e) => SyncEvent::Error {
                    status: None,
                    message: e,
                },
            }
        }
        SyncCommand::PasswordLogin { username, password } => {
            let req = PasswordLoginRequest {
                username,
                password,
                client_source: ClientSource::PcDesktop,
                device_id: Some(cfg.device_id.clone()),
            };
            let body = match serde_json::to_string(&req) {
                Ok(b) => b,
                Err(e) => {
                    return SyncEvent::Error {
                        status: None,
                        message: e.to_string(),
                    };
                }
            };
            match call_api(
                cfg,
                session,
                "POST",
                "/api/v1/auth/password-login",
                Some(&body),
                false,
            ) {
                Ok((200, resp_body)) => parse_auth_response(session, &resp_body),
                Ok((st, resp_body)) => api_error(st, &resp_body),
                Err(e) => SyncEvent::Error {
                    status: None,
                    message: e,
                },
            }
        }
        SyncCommand::RefreshSession => {
            if session.refresh_token.trim().is_empty() {
                return SyncEvent::Error {
                    status: Some(401),
                    message: "Chưa có refresh token để làm mới phiên.".into(),
                };
            }
            match do_refresh(cfg, session) {
                Ok(user) => SyncEvent::LoggedIn(user),
                Err(e) => SyncEvent::Error {
                    status: Some(401),
                    message: e,
                },
            }
        }
        SyncCommand::FetchWorkflows => {
            match call_api_auth(cfg, session, "GET", "/api/v1/workflows", None) {
                Ok((200, body)) => match serde_json::from_str::<WorkflowsListResp>(&body) {
                    Ok(r) => SyncEvent::WorkflowsLoaded(r.workflows),
                    Err(e) => SyncEvent::Error {
                        status: Some(200),
                        message: format!("Lỗi đọc danh sách quy trình: {e}"),
                    },
                },
                Ok((st, body)) => api_error(st, &body),
                Err(e) => SyncEvent::Error {
                    status: None,
                    message: e,
                },
            }
        }
        SyncCommand::SaveWorkflow(req) => {
            let body = serde_json::to_string(&req).unwrap_or_default();
            let (method, path) = if let Some(id) = &req.id {
                ("PUT", format!("/api/v1/workflows/{id}"))
            } else {
                ("POST", "/api/v1/workflows".to_string())
            };
            match call_api_auth(cfg, session, method, &path, Some(&body)) {
                Ok((200 | 201, resp)) => match serde_json::from_str::<WorkflowSavedResp>(&resp) {
                    Ok(wrapped) => match wrapped.workflow {
                        Some(wf) => SyncEvent::WorkflowSaved(wf),
                        None => SyncEvent::Error {
                            status: Some(200),
                            message: "Server không trả về workflow vừa lưu".into(),
                        },
                    },
                    Err(e) => SyncEvent::Error {
                        status: Some(200),
                        message: format!("Lỗi đọc workflow đã lưu: {e}"),
                    },
                },
                Ok((st, resp)) => api_error(st, &resp),
                Err(e) => SyncEvent::Error {
                    status: None,
                    message: e,
                },
            }
        }
        SyncCommand::ListWorkItems => {
            let path = format!("/api/v1/work-items?app_id={}", cfg.app_id);
            match call_api_auth(cfg, session, "GET", &path, None) {
                Ok((200, body)) => match serde_json::from_str::<WorkItemsListResp>(&body) {
                    Ok(r) => SyncEvent::WorkItemsListed(r.work_items),
                    Err(e) => SyncEvent::Error {
                        status: Some(200),
                        message: format!("Lỗi đọc danh sách đơn hàng: {e}"),
                    },
                },
                Ok((st, body)) => api_error(st, &body),
                Err(e) => SyncEvent::Error {
                    status: None,
                    message: e,
                },
            }
        }
        SyncCommand::GetWorkItem(id) => {
            let path = format!("/api/v1/work-items/{id}");
            match call_api_auth(cfg, session, "GET", &path, None) {
                Ok((200, body)) => match serde_json::from_str::<WorkItemDetailWrapperResp>(&body) {
                    Ok(wrapped) => SyncEvent::WorkItemDetail(wrapped.detail),
                    Err(e) => SyncEvent::Error {
                        status: Some(200),
                        message: format!("Lỗi đọc chi tiết đơn hàng: {e}"),
                    },
                },
                Ok((st, body)) => api_error(st, &body),
                Err(e) => SyncEvent::Error {
                    status: None,
                    message: e,
                },
            }
        }
        SyncCommand::CreateWorkItem(req) => {
            let body = serde_json::to_string(&req).unwrap_or_default();
            match call_api_auth(cfg, session, "POST", "/api/v1/work-items", Some(&body)) {
                Ok((200 | 201, resp)) => {
                    match serde_json::from_str::<WorkItemDetailWrapperResp>(&resp) {
                        Ok(wrapped) => SyncEvent::WorkItemDetail(wrapped.detail),
                        Err(e) => SyncEvent::Error {
                            status: Some(200),
                            message: format!("Lỗi đọc đơn vừa tạo: {e}"),
                        },
                    }
                }
                Ok((st, resp)) => api_error(st, &resp),
                Err(e) => SyncEvent::Error {
                    status: None,
                    message: e,
                },
            }
        }
        SyncCommand::StepAction {
            work_item_id,
            step_no,
            req,
        } => {
            let path = format!("/api/v1/work-items/{work_item_id}/steps/{step_no}/action");
            let body = serde_json::to_string(&req).unwrap_or_default();
            match call_api_auth(cfg, session, "POST", &path, Some(&body)) {
                Ok((200, resp)) => match serde_json::from_str::<WorkItemDetailWrapperResp>(&resp) {
                    Ok(wrapped) => SyncEvent::WorkItemDetail(wrapped.detail),
                    Err(e) => SyncEvent::Error {
                        status: Some(200),
                        message: format!("Lỗi đọc kết quả thao tác bước: {e}"),
                    },
                },
                Ok((st, resp)) => api_error(st, &resp),
                Err(e) => SyncEvent::Error {
                    status: None,
                    message: e,
                },
            }
        }
        SyncCommand::QrCheckin(req) => {
            let body = serde_json::to_string(&req).unwrap_or_default();
            match call_api_auth(cfg, session, "POST", "/api/v1/qr/checkin", Some(&body)) {
                Ok((200, resp)) => match serde_json::from_str::<WorkItemDetailWrapperResp>(&resp) {
                    Ok(wrapped) => SyncEvent::WorkItemDetail(wrapped.detail),
                    Err(e) => SyncEvent::Error {
                        status: Some(200),
                        message: format!("Lỗi đọc kết quả QR check-in: {e}"),
                    },
                },
                Ok((st, resp)) => api_error(st, &resp),
                Err(e) => SyncEvent::Error {
                    status: None,
                    message: e,
                },
            }
        }
        SyncCommand::PullDelta { since_seq } => {
            let path = format!("/api/v1/sync/delta?since_seq={since_seq}");
            match call_api_auth(cfg, session, "GET", &path, None) {
                Ok((200, resp)) => match serde_json::from_str::<SyncDeltaResponse>(&resp) {
                    Ok(delta) => SyncEvent::DeltaPulled(delta),
                    Err(e) => SyncEvent::Error {
                        status: Some(200),
                        message: format!("Lỗi đọc sync delta: {e}"),
                    },
                },
                Ok((st, resp)) => api_error(st, &resp),
                Err(e) => SyncEvent::Error {
                    status: None,
                    message: e,
                },
            }
        }
        SyncCommand::ReloadConfig(_) | SyncCommand::Logout => SyncEvent::LoggedOut,
    }
}

fn parse_auth_response(session: &mut MnSqlSessionTokens, body: &str) -> SyncEvent {
    match serde_json::from_str::<AuthTokenResponse>(body) {
        Ok(auth) => {
            session.access_token = auth.access_token;
            session.refresh_token = auth.refresh_token;
            session.user_email = auth.user.email.clone();
            session.user_name = auth.user.full_name.clone();
            session.user_role = format!("{:?}", auth.user.role);
            let _ = save_session(session);
            SyncEvent::LoggedIn(auth.user)
        }
        Err(e) => SyncEvent::Error {
            status: Some(200),
            message: format!("Lỗi đọc token đăng nhập: {e}"),
        },
    }
}

fn do_refresh(
    cfg: &MnSqlModuleConfig,
    session: &mut MnSqlSessionTokens,
) -> Result<AuthUserProfile, String> {
    let req = RefreshRequest {
        refresh_token: session.refresh_token.clone(),
        client_source: Some(ClientSource::PcDesktop),
        device_id: Some(cfg.device_id.clone()),
    };
    let body = serde_json::to_string(&req).map_err(|e| e.to_string())?;
    let (st, resp) = call_api(cfg, session, "POST", "/api/v1/auth/refresh", Some(&body), false)?;
    if st != 200 {
        return Err(format!("HTTP {st}: {resp}"));
    }
    let auth: AuthTokenResponse =
        serde_json::from_str(&resp).map_err(|e| format!("Lỗi đọc refresh response: {e}"))?;
    session.access_token = auth.access_token;
    session.refresh_token = auth.refresh_token;
    session.user_email = auth.user.email.clone();
    session.user_name = auth.user.full_name.clone();
    session.user_role = format!("{:?}", auth.user.role);
    let _ = save_session(session);
    Ok(auth.user)
}

fn call_api_auth(
    cfg: &MnSqlModuleConfig,
    session: &mut MnSqlSessionTokens,
    method: &str,
    path: &str,
    json_body: Option<&str>,
) -> Result<(u16, String), String> {
    let res = call_api(cfg, session, method, path, json_body, true)?;
    if res.0 == 401 && !session.refresh_token.trim().is_empty() && do_refresh(cfg, session).is_ok() {
        return call_api(cfg, session, method, path, json_body, true);
    }
    Ok(res)
}

fn call_api(
    cfg: &MnSqlModuleConfig,
    session: &MnSqlSessionTokens,
    method: &str,
    path: &str,
    json_body: Option<&str>,
    include_auth: bool,
) -> Result<(u16, String), String> {
    let base = match cfg.connection_mode {
        ConnectionMode::DirectCloud => cfg.server_url.trim().trim_end_matches('/'),
        ConnectionMode::LocalBridge => cfg.local_bridge_url.trim().trim_end_matches('/'),
    };
    if base.is_empty() {
        return Err("Chưa cấu hình URL máy chủ đồng bộ.".into());
    }
    let url = format!("{base}{path}");
    let mut headers: Vec<(String, String)> = vec![("Content-Type".into(), "application/json".into())];
    if cfg.connection_mode == ConnectionMode::LocalBridge
        && let Some(tok) = discover_local_bridge_token()
    {
        headers.push(("X-MN-Bridge-Token".into(), tok));
    }
    if include_auth && !session.access_token.trim().is_empty() {
        headers.push((
            "Authorization".into(),
            format!("Bearer {}", session.access_token.trim()),
        ));
    }
    http_curl_json(method, &url, &headers, json_body)
}

fn api_error(status: u16, body: &str) -> SyncEvent {
    let msg = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.get("message")
                .or_else(|| v.get("error"))
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| {
            if body.trim().is_empty() {
                format!("HTTP {status}")
            } else {
                body.trim().to_string()
            }
        });
    SyncEvent::Error {
        status: Some(status),
        message: msg,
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

fn http_curl_json(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    json_body: Option<&str>,
) -> Result<(u16, String), String> {
    let mut cmd = Command::new(curl_executable());
    cmd.args([
        "-sS",
        "--connect-timeout",
        "8",
        "--max-time",
        "20",
        "-X",
        method,
        "-w",
        "\n%{http_code}",
    ]);
    for (k, v) in headers {
        cmd.args(["-H", &format!("{k}: {v}")]);
    }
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
