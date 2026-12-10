use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use mn_sql_protocol::auth::{AuthTokenResponse, AuthUserProfile, DevLoginRequest, RefreshRequest};
use mn_sql_protocol::roles::ClientSource;
use mn_sql_protocol::sync::{SyncDeltaResponse, SyncEventEnvelope, WsClientMessage, WsServerMessage};
use mn_sql_protocol::workflow::{
    CreateWorkItemRequest, StepActionRequest, WorkItemDetailResponse, WorkItemSummary,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use thiserror::Error;
use tokio::sync::{broadcast, Mutex, RwLock};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::Message as WsMsg;

use crate::cache::LocalCache;
use crate::credentials::CredentialStore;
use crate::SyncCursor;

#[derive(Debug, Error)]
pub enum SdkError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("api error ({status}): {message}")]
    Api {
        status: u16,
        code: String,
        message: String,
        body: Option<Value>,
    },
    #[error("cache error: {0}")]
    Cache(#[from] crate::cache::CacheError),
    #[error("credential error: {0}")]
    Credential(#[from] crate::credentials::CredentialError),
    #[error("not authenticated")]
    NotAuthenticated,
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BridgeNotification {
    SyncEvent(SyncEventEnvelope),
    AuthUpdated { logged_in: bool, user: Option<AuthUserProfile> },
    Connection { connected: bool, last_seen_seq: i64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatus {
    pub ok: bool,
    pub server_url: String,
    pub app_id: String,
    pub device_id: String,
    pub logged_in: bool,
    pub connected_ws: bool,
    pub last_seen_seq: i64,
    pub cached_items_count: usize,
    pub user: Option<AuthUserProfile>,
}

struct SessionState {
    access_token: String,
    refresh_token: String,
    user: Option<AuthUserProfile>,
}

pub struct MnSqlEngine {
    pub server_url: String,
    pub app_id: String,
    pub client_source: ClientSource,
    pub workspace_id: String,
    pub device_id: String,
    http: reqwest::Client,
    pub cache: Arc<LocalCache>,
    creds: Arc<dyn CredentialStore>,
    session: RwLock<SessionState>,
    cursor: Mutex<SyncCursor>,
    ws_connected: AtomicBool,
    ws_task: Mutex<Option<JoinHandle<()>>>,
    events_tx: broadcast::Sender<BridgeNotification>,
}

impl MnSqlEngine {
    pub fn new(
        server_url: impl Into<String>,
        app_id: impl Into<String>,
        client_source: ClientSource,
        cache: Arc<LocalCache>,
        creds: Arc<dyn CredentialStore>,
    ) -> Result<Arc<Self>, SdkError> {
        let device_id = cache.get_or_create_device_id()?;
        let last_seen_seq = cache.get_last_seen_seq()?;
        let cached_user = cache.load_user_profile()?;
        let (events_tx, _) = broadcast::channel(256);

        let engine = Arc::new(Self {
            server_url: server_url.into().trim_end_matches('/').to_string(),
            app_id: app_id.into(),
            client_source,
            workspace_id: "default".into(),
            device_id,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .build()?,
            cache,
            creds,
            session: RwLock::new(SessionState {
                access_token: String::new(),
                refresh_token: String::new(),
                user: cached_user,
            }),
            cursor: Mutex::new(SyncCursor { last_seen_seq }),
            ws_connected: AtomicBool::new(false),
            ws_task: Mutex::new(None),
            events_tx,
        });
        Ok(engine)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<BridgeNotification> {
        self.events_tx.subscribe()
    }

    pub async fn status_snapshot(&self) -> EngineStatus {
        let s = self.session.read().await;
        let last_seen_seq = self.cursor.lock().await.last_seen_seq;
        let cached_items_count = self.cache.cached_items_count().unwrap_or(0);
        EngineStatus {
            ok: true,
            server_url: self.server_url.clone(),
            app_id: self.app_id.clone(),
            device_id: self.device_id.clone(),
            logged_in: !s.access_token.is_empty() && s.user.is_some(),
            connected_ws: self.ws_connected.load(Ordering::Relaxed),
            last_seen_seq,
            cached_items_count,
            user: s.user.clone(),
        }
    }

    async fn apply_auth_response(&self, resp: AuthTokenResponse) -> Result<(), SdkError> {
        let _ = self.creds.save_refresh_token(&resp.refresh_token);
        let _ = self.cache.save_user_profile(Some(&resp.user));
        {
            let mut s = self.session.write().await;
            s.access_token = resp.access_token;
            s.refresh_token = resp.refresh_token;
            s.user = Some(resp.user.clone());
        }
        let _ = self.events_tx.send(BridgeNotification::AuthUpdated {
            logged_in: true,
            user: Some(resp.user),
        });
        Ok(())
    }

    pub async fn try_restore_session(self: &Arc<Self>) -> Result<bool, SdkError> {
        let Some(rt) = self.creds.load_refresh_token()? else {
            return Ok(false);
        };
        {
            let mut s = self.session.write().await;
            s.refresh_token = rt;
        }
        match self.refresh_session().await {
            Ok(_) => {
                self.ensure_realtime_loop().await;
                Ok(true)
            }
            Err(SdkError::Api { status: 401, .. }) => {
                let _ = self.creds.clear_refresh_token();
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }

    pub async fn dev_login(
        self: &Arc<Self>,
        email: &str,
        full_name: Option<&str>,
    ) -> Result<AuthTokenResponse, SdkError> {
        let body = DevLoginRequest {
            email: email.to_string(),
            full_name: full_name.map(|s| s.to_string()),
            client_source: self.client_source,
            device_id: Some(self.device_id.clone()),
        };
        let resp = self
            .http
            .post(format!("{}/api/v1/auth/dev-login", self.server_url))
            .json(&body)
            .send()
            .await?;
        let auth: AuthTokenResponse = Self::parse_response(resp).await?;
        self.apply_auth_response(auth.clone()).await?;
        self.ensure_realtime_loop().await;
        Ok(auth)
    }

    pub async fn exchange_pc_code(
        self: &Arc<Self>,
        code: &str,
        code_verifier: &str,
    ) -> Result<AuthTokenResponse, SdkError> {
        let resp = self
            .http
            .post(format!("{}/api/v1/auth/pc/exchange", self.server_url))
            .json(&json!({
                "code": code,
                "code_verifier": code_verifier
            }))
            .send()
            .await?;
        let auth: AuthTokenResponse = Self::parse_response(resp).await?;
        self.apply_auth_response(auth.clone()).await?;
        self.ensure_realtime_loop().await;
        Ok(auth)
    }

    pub async fn refresh_session(self: &Arc<Self>) -> Result<AuthTokenResponse, SdkError> {
        let rt = { self.session.read().await.refresh_token.clone() };
        if rt.is_empty() {
            return Err(SdkError::NotAuthenticated);
        }
        let body = RefreshRequest {
            refresh_token: rt,
            client_source: Some(self.client_source),
            device_id: Some(self.device_id.clone()),
        };
        let resp = self
            .http
            .post(format!("{}/api/v1/auth/refresh", self.server_url))
            .json(&body)
            .send()
            .await?;
        let auth: AuthTokenResponse = Self::parse_response(resp).await?;
        self.apply_auth_response(auth.clone()).await?;
        Ok(auth)
    }

    pub async fn logout(self: &Arc<Self>) -> Result<(), SdkError> {
        self.stop_realtime_loop().await;
        let rt = { self.session.read().await.refresh_token.clone() };
        if !rt.is_empty() {
            let _ = self
                .http
                .post(format!("{}/api/v1/auth/logout", self.server_url))
                .json(&json!({ "refresh_token": rt }))
                .send()
                .await;
        }
        let _ = self.creds.clear_refresh_token();
        let _ = self.cache.save_user_profile(None);
        {
            let mut s = self.session.write().await;
            s.access_token.clear();
            s.refresh_token.clear();
            s.user = None;
        }
        let _ = self.events_tx.send(BridgeNotification::AuthUpdated {
            logged_in: false,
            user: None,
        });
        Ok(())
    }

    pub async fn request_json(
        self: &Arc<Self>,
        method: reqwest::Method,
        path_and_query: &str,
        body: Option<Value>,
        require_auth: bool,
    ) -> Result<(u16, Value), SdkError> {
        let url = format!("{}{}", self.server_url, path_and_query);
        let token = { self.session.read().await.access_token.clone() };
        if require_auth && token.is_empty() {
            return Err(SdkError::NotAuthenticated);
        }

        let mut req = self.http.request(method.clone(), &url);
        if !token.is_empty() {
            req = req.bearer_auth(&token);
        }
        if let Some(ref b) = body {
            req = req.json(b);
        }
        let resp = req.send().await?;
        let status = resp.status().as_u16();
        if status == 401 && require_auth && !self.session.read().await.refresh_token.is_empty() {
            if self.refresh_session().await.is_ok() {
                let new_tok = self.session.read().await.access_token.clone();
                let mut retry = self.http.request(method, &url).bearer_auth(&new_tok);
                if let Some(b) = body {
                    retry = retry.json(&b);
                }
                let r2 = retry.send().await?;
                let st2 = r2.status().as_u16();
                let val2: Value = r2.json().await.unwrap_or_else(|_| json!({}));
                return Ok((st2, val2));
            }
        }
        let val: Value = resp.json().await.unwrap_or_else(|_| json!({}));
        Ok((status, val))
    }

    pub async fn get_me(self: &Arc<Self>) -> Result<AuthUserProfile, SdkError> {
        let (st, val) = self
            .request_json(reqwest::Method::GET, "/api/v1/auth/me", None, true)
            .await?;
        if st >= 400 {
            return Err(Self::api_err(st, &val));
        }
        let user: AuthUserProfile = serde_json::from_value(val["user"].clone())?;
        let _ = self.cache.save_user_profile(Some(&user));
        self.session.write().await.user = Some(user.clone());
        Ok(user)
    }

    pub async fn list_work_items(self: &Arc<Self>) -> Result<Vec<WorkItemSummary>, SdkError> {
        match self
            .request_json(reqwest::Method::GET, "/api/v1/work-items", None, true)
            .await
        {
            Ok((st, val)) if st < 400 => {
                let items: Vec<WorkItemSummary> =
                    serde_json::from_value(val["work_items"].clone())?;
                let _ = self.cache.upsert_work_items(&items);
                Ok(items)
            }
            Ok((st, val)) => Err(Self::api_err(st, &val)),
            Err(SdkError::Http(_)) => Ok(self.cache.list_cached_work_items()?),
            Err(e) => Err(e),
        }
    }

    pub async fn get_work_item(
        self: &Arc<Self>,
        work_item_id: &str,
    ) -> Result<WorkItemDetailResponse, SdkError> {
        let path = format!("/api/v1/work-items/{}", work_item_id);
        match self
            .request_json(reqwest::Method::GET, &path, None, true)
            .await
        {
            Ok((st, val)) if st < 400 => {
                let detail: WorkItemDetailResponse =
                    serde_json::from_value(val["detail"].clone())?;
                let _ = self.cache.upsert_work_item_detail(&detail);
                Ok(detail)
            }
            Ok((st, val)) => Err(Self::api_err(st, &val)),
            Err(SdkError::Http(e)) => self
                .cache
                .get_cached_work_item_detail(work_item_id)?
                .ok_or(SdkError::Http(e)),
            Err(e) => Err(e),
        }
    }

    pub async fn create_work_item(
        self: &Arc<Self>,
        req: CreateWorkItemRequest,
    ) -> Result<WorkItemDetailResponse, SdkError> {
        let body = serde_json::to_value(&req)?;
        let (st, val) = self
            .request_json(reqwest::Method::POST, "/api/v1/work-items", Some(body), true)
            .await?;
        if st >= 400 {
            return Err(Self::api_err(st, &val));
        }
        let detail: WorkItemDetailResponse = serde_json::from_value(val["detail"].clone())?;
        let _ = self.cache.upsert_work_item_detail(&detail);
        Ok(detail)
    }

    pub async fn perform_step_action(
        self: &Arc<Self>,
        work_item_id: &str,
        step_no: u8,
        req: StepActionRequest,
    ) -> Result<WorkItemDetailResponse, SdkError> {
        let path = format!("/api/v1/work-items/{work_item_id}/steps/{step_no}/action");
        let body = serde_json::to_value(&req)?;
        let (st, val) = self
            .request_json(reqwest::Method::POST, &path, Some(body), true)
            .await?;
        if st >= 400 {
            return Err(Self::api_err(st, &val));
        }
        let detail: WorkItemDetailResponse = serde_json::from_value(val["detail"].clone())?;
        let _ = self.cache.upsert_work_item_detail(&detail);
        Ok(detail)
    }

    pub async fn sync_delta(self: &Arc<Self>) -> Result<SyncDeltaResponse, SdkError> {
        let since = self.cursor.lock().await.last_seen_seq;
        let path = format!(
            "/api/v1/sync/delta?workspace_id={}&since_seq={}&limit=200",
            self.workspace_id, since
        );
        let (st, val) = self
            .request_json(reqwest::Method::GET, &path, None, true)
            .await?;
        if st >= 400 {
            return Err(Self::api_err(st, &val));
        }
        let delta: SyncDeltaResponse = serde_json::from_value(val)?;
        for ev in &delta.events {
            self.ingest_sync_event(ev.clone()).await;
        }
        Ok(delta)
    }

    async fn ingest_sync_event(self: &Arc<Self>, ev: SyncEventEnvelope) {
        {
            let mut cur = self.cursor.lock().await;
            let _ = cur.advance(ev.seq);
            if ev.seq > cur.last_seen_seq {
                cur.last_seen_seq = ev.seq;
            }
        }
        let _ = self.cache.record_sync_event(&ev);
        if ev.event_type == "WORK_ITEM_DELETED" {
            if ev.entity_id == "*" {
                let _ = self.cache.clear_all_work_items();
            } else {
                let _ = self.cache.delete_work_item(&ev.entity_id);
            }
        }
        if ev.event_type == "PERMISSION_UPDATED" {
            let is_me = self
                .session
                .read()
                .await
                .user
                .as_ref()
                .map(|u| u.id == ev.entity_id)
                .unwrap_or(false);
            if is_me {
                let _ = self.get_me().await;
            }
        }
        let _ = self.events_tx.send(BridgeNotification::SyncEvent(ev));
    }

    pub async fn ensure_realtime_loop(self: &Arc<Self>) {
        let mut guard = self.ws_task.lock().await;
        if let Some(handle) = guard.as_ref() {
            if !handle.is_finished() {
                return;
            }
        }
        let engine = Arc::clone(self);
        let handle = tokio::spawn(async move {
            engine.realtime_loop().await;
        });
        *guard = Some(handle);
    }

    pub async fn stop_realtime_loop(&self) {
        if let Some(handle) = self.ws_task.lock().await.take() {
            handle.abort();
        }
        self.ws_connected.store(false, Ordering::Relaxed);
    }

    async fn realtime_loop(self: Arc<Self>) {
        let mut backoff_secs = 1u64;
        loop {
            let token = { self.session.read().await.access_token.clone() };
            if token.is_empty() {
                break;
            }
            let last_seq = self.cursor.lock().await.last_seen_seq;
            let ws_base = if self.server_url.starts_with("https://") {
                self.server_url.replacen("https://", "wss://", 1)
            } else {
                self.server_url.replacen("http://", "ws://", 1)
            };
            let ws_url = format!(
                "{ws_base}/api/v1/sync/ws?workspace_id={}&app_id={}&last_seen_seq={}&token={}",
                self.workspace_id, self.app_id, last_seq, token
            );

            match tokio_tungstenite::connect_async(&ws_url).await {
                Ok((ws_stream, _)) => {
                    backoff_secs = 1;
                    self.ws_connected.store(true, Ordering::Relaxed);
                    let cur_seq = self.cursor.lock().await.last_seen_seq;
                    let _ = self.events_tx.send(BridgeNotification::Connection {
                        connected: true,
                        last_seen_seq: cur_seq,
                    });

                    let (mut write, mut read) = ws_stream.split();
                    let mut ping_interval = tokio::time::interval(Duration::from_secs(25));
                    ping_interval.tick().await;

                    loop {
                        tokio::select! {
                            _ = ping_interval.tick() => {
                                let ping = serde_json::to_string(&WsClientMessage::Ping {
                                    ts: "ping".into()
                                }).unwrap_or_default();
                                if write.send(WsMsg::Text(ping.into())).await.is_err() {
                                    break;
                                }
                            }
                            msg = read.next() => {
                                match msg {
                                    Some(Ok(WsMsg::Text(txt))) => {
                                        if let Ok(parsed) = serde_json::from_str::<WsServerMessage>(&txt) {
                                            match parsed {
                                                WsServerMessage::Connected { current_seq, .. } => {
                                                    let cur = self.cursor.lock().await.last_seen_seq;
                                                    if current_seq > cur {
                                                        let _ = self.sync_delta().await;
                                                    }
                                                }
                                                WsServerMessage::DeltaRequired { .. } => {
                                                    let _ = self.sync_delta().await;
                                                }
                                                WsServerMessage::Event(ev) => {
                                                    let need_delta = {
                                                        let cur = self.cursor.lock().await;
                                                        ev.seq > cur.last_seen_seq + 1
                                                    };
                                                    if need_delta {
                                                        let _ = self.sync_delta().await;
                                                    } else {
                                                        self.ingest_sync_event(ev).await;
                                                    }
                                                }
                                                WsServerMessage::Pong { .. } | WsServerMessage::Error { .. } => {}
                                            }
                                        }
                                    }
                                    Some(Ok(WsMsg::Close(_))) | Some(Err(_)) | None => break,
                                    _ => {}
                                }
                            }
                        }
                    }

                    self.ws_connected.store(false, Ordering::Relaxed);
                    let cur_seq = self.cursor.lock().await.last_seen_seq;
                    let _ = self.events_tx.send(BridgeNotification::Connection {
                        connected: false,
                        last_seen_seq: cur_seq,
                    });
                }
                Err(_) => {
                    self.ws_connected.store(false, Ordering::Relaxed);
                }
            }

            tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
            backoff_secs = (backoff_secs * 2).min(15);
        }
    }

    async fn parse_response<T: for<'de> Deserialize<'de>>(
        resp: reqwest::Response,
    ) -> Result<T, SdkError> {
        let status = resp.status().as_u16();
        let val: Value = resp.json().await?;
        if status >= 400 {
            return Err(Self::api_err(status, &val));
        }
        Ok(serde_json::from_value(val)?)
    }

    fn api_err(status: u16, val: &Value) -> SdkError {
        SdkError::Api {
            status,
            code: val
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("api_error")
                .to_string(),
            message: val
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("API error")
                .to_string(),
            body: Some(val.clone()),
        }
    }
}
