use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ws::{Message as AxumWsMsg, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use mn_sql_protocol::sync::WsServerMessage;
use mn_sql_protocol::workflow::{WorkItemDetailResponse, WorkItemSummary};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::engine::{BridgeNotification, MnSqlEngine};
use crate::pkce::{build_broker_login_url, PkcePair};

#[derive(Clone)]
pub struct LocalBridgeAssets {
    pub index_html: &'static str,
    pub styles_css: &'static str,
    pub app_js: &'static str,
    pub sdk_js: &'static str,
    pub qr_svg_js: &'static str,
}

impl Default for LocalBridgeAssets {
    fn default() -> Self {
        Self {
            index_html: "<!doctype html><html><body>MN_SQL Local Bridge</body></html>",
            styles_css: "",
            app_js: "",
            sdk_js: "",
            qr_svg_js: "",
        }
    }
}

#[derive(Clone)]
struct BridgeState {
    engine: Arc<MnSqlEngine>,
    port: u16,
    bridge_token: String,
    assets: LocalBridgeAssets,
    pending_pkce: Arc<Mutex<HashMap<String, PkcePair>>>,
}

pub struct LocalBridgeHandle {
    pub port: u16,
    pub base_url: String,
    pub bridge_token: String,
    task: JoinHandle<()>,
}

impl LocalBridgeHandle {
    pub fn shutdown(self) {
        self.task.abort();
    }
}

#[derive(Debug, Deserialize)]
struct TokenQuery {
    bridge_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BrowserLoginReq {
    open_browser: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct AuthCallbackQuery {
    code: Option<String>,
    state: Option<String>,
}

fn is_authorized(headers: &HeaderMap, query_token: Option<&str>, expected: &str) -> bool {
    if let Some(h) = headers.get("X-MN-Bridge-Token").and_then(|v| v.to_str().ok()) {
        if h == expected {
            return true;
        }
    }
    if let Some(q) = query_token {
        if q == expected {
            return true;
        }
    }
    false
}

fn json_status(status: StatusCode, val: Value) -> Response {
    (status, Json(val)).into_response()
}

fn escape_js_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub async fn start_local_bridge(
    engine: Arc<MnSqlEngine>,
    port: u16,
    bridge_token: String,
    assets: LocalBridgeAssets,
) -> Result<LocalBridgeHandle, std::io::Error> {
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
    let listener = TcpListener::bind(addr).await?;
    let actual_port = listener.local_addr()?.port();

    let state = BridgeState {
        engine,
        port: actual_port,
        bridge_token: bridge_token.clone(),
        assets,
        pending_pkce: Arc::new(Mutex::new(HashMap::new())),
    };

    let app = Router::new()
        .route("/", get(serve_index))
        .route("/styles.css", get(serve_css))
        .route("/app.js", get(serve_app_js))
        .route("/sdk/mn-sql-sdk.js", get(serve_sdk_js))
        .route("/sdk/qr-svg.js", get(serve_qr_svg_js))
        .route("/local/v1/status", get(handle_local_status))
        .route("/local/v1/auth/google-browser", post(handle_google_browser))
        .route("/local/v1/auth/logout", post(handle_local_logout))
        .route("/local/v1/events", get(handle_local_events_ws))
        .route("/auth/callback", get(handle_auth_callback))
        .route("/api/v1/sync/ws", get(handle_proxy_sync_ws))
        .route("/api/v1/{*rest}", any(handle_api_proxy))
        .with_state(state);

    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    Ok(LocalBridgeHandle {
        port: actual_port,
        base_url: format!("http://127.0.0.1:{actual_port}"),
        bridge_token,
        task,
    })
}

async fn serve_index(
    State(st): State<BridgeState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> Response {
    let mut html = st.assets.index_html.to_string();
    if is_authorized(&headers, q.bridge_token.as_deref(), &st.bridge_token) {
        let inject = format!(
            "<script>window.__MN_SQL_DESKTOP=true;window.__MN_SQL_CLIENT_SOURCE=\"PC_DESKTOP\";window.__MN_SQL_BRIDGE_TOKEN=\"{}\";</script>",
            escape_js_str(&st.bridge_token)
        );
        if html.contains("</head>") {
            html = html.replacen("</head>", &format!("{inject}</head>"), 1);
        } else {
            html = format!("{inject}{html}");
        }
    }
    Html(html).into_response()
}

async fn serve_css(State(st): State<BridgeState>) -> Response {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], st.assets.styles_css).into_response()
}

async fn serve_app_js(State(st): State<BridgeState>) -> Response {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        st.assets.app_js,
    )
        .into_response()
}

async fn serve_sdk_js(State(st): State<BridgeState>) -> Response {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        st.assets.sdk_js,
    )
        .into_response()
}

async fn serve_qr_svg_js(State(st): State<BridgeState>) -> Response {
    (
        [(header::CONTENT_TYPE, "application/javascript; charset=utf-8")],
        st.assets.qr_svg_js,
    )
        .into_response()
}

async fn handle_local_status(
    State(st): State<BridgeState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> Response {
    if !is_authorized(&headers, q.bridge_token.as_deref(), &st.bridge_token) {
        return json_status(
            StatusCode::UNAUTHORIZED,
            json!({ "ok": false, "error": "unauthorized_bridge" }),
        );
    }
    let snap = st.engine.status_snapshot().await;
    Json(snap).into_response()
}

async fn handle_google_browser(
    State(st): State<BridgeState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
    body: Option<Json<BrowserLoginReq>>,
) -> Response {
    if !is_authorized(&headers, q.bridge_token.as_deref(), &st.bridge_token) {
        return json_status(
            StatusCode::UNAUTHORIZED,
            json!({ "ok": false, "error": "unauthorized_bridge" }),
        );
    }
    let pkce = PkcePair::generate();
    let redirect_uri = format!("http://127.0.0.1:{}/auth/callback", st.port);
    let login_url = match build_broker_login_url(
        &st.engine.server_url,
        &redirect_uri,
        &pkce,
        st.engine.client_source,
        &st.engine.device_id,
    ) {
        Ok(u) => u,
        Err(e) => {
            return json_status(
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({ "ok": false, "error": "url_error", "message": e.to_string() }),
            )
        }
    };

    st.pending_pkce
        .lock()
        .await
        .insert(pkce.state.clone(), pkce.clone());

    let should_open = body.and_then(|b| b.0.open_browser).unwrap_or(true);
    if should_open {
        let _ = open::that(&login_url);
    }

    Json(json!({
        "ok": true,
        "login_url": login_url,
        "state": pkce.state
    }))
    .into_response()
}

async fn handle_auth_callback(
    State(st): State<BridgeState>,
    Query(q): Query<AuthCallbackQuery>,
) -> Response {
    let (Some(code), Some(state_val)) = (q.code, q.state) else {
        return (
            StatusCode::BAD_REQUEST,
            Html("<h3>Thiếu mã đăng nhập hoặc state PKCE.</h3>"),
        )
            .into_response();
    };
    let Some(pkce) = st.pending_pkce.lock().await.remove(&state_val) else {
        return (
            StatusCode::BAD_REQUEST,
            Html("<h3>Phiên đăng nhập không hợp lệ hoặc đã hết hạn.</h3>"),
        )
            .into_response();
    };

    match st.engine.exchange_pc_code(&code, &pkce.code_verifier).await {
        Ok(auth) => Html(format!(
            "<!doctype html><html lang='vi'><meta charset='utf-8'><body style='font-family:sans-serif;background:#0b1120;color:#f1f5f9;padding:40px'><h2>Đăng nhập Gmail thành công!</h2><p>Tài khoản: <strong>{}</strong> ({:?})</p><p>Anh có thể đóng tab này và quay lại ứng dụng MN_SQL Desktop.</p></body></html>",
            auth.user.email, auth.user.role
        ))
        .into_response(),
        Err(e) => (
            StatusCode::UNAUTHORIZED,
            Html(format!(
                "<!doctype html><html lang='vi'><meta charset='utf-8'><body style='font-family:sans-serif;background:#0b1120;color:#fecaca;padding:40px'><h2>Đăng nhập thất bại</h2><p>{}</p></body></html>",
                e
            )),
        )
            .into_response(),
    }
}

async fn handle_local_logout(
    State(st): State<BridgeState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
) -> Response {
    if !is_authorized(&headers, q.bridge_token.as_deref(), &st.bridge_token) {
        return json_status(
            StatusCode::UNAUTHORIZED,
            json!({ "ok": false, "error": "unauthorized_bridge" }),
        );
    }
    let _ = st.engine.logout().await;
    Json(json!({ "ok": true })).into_response()
}

async fn handle_local_events_ws(
    State(st): State<BridgeState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if !is_authorized(&headers, q.bridge_token.as_deref(), &st.bridge_token) {
        return json_status(
            StatusCode::UNAUTHORIZED,
            json!({ "ok": false, "error": "unauthorized_bridge" }),
        );
    }
    ws.on_upgrade(move |socket| relay_local_events(st, socket))
}

async fn relay_local_events(st: BridgeState, mut socket: WebSocket) {
    let mut rx = st.engine.subscribe();
    let snap = st.engine.status_snapshot().await;
    let init = json!({
        "kind": "STATUS",
        "status": snap
    });
    if socket
        .send(AxumWsMsg::Text(init.to_string().into()))
        .await
        .is_err()
    {
        return;
    }

    while let Ok(note) = rx.recv().await {
        if let Ok(txt) = serde_json::to_string(&note) {
            if socket.send(AxumWsMsg::Text(txt.into())).await.is_err() {
                break;
            }
        }
    }
}

async fn handle_proxy_sync_ws(
    State(st): State<BridgeState>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if !is_authorized(&headers, q.bridge_token.as_deref(), &st.bridge_token) {
        return json_status(
            StatusCode::UNAUTHORIZED,
            json!({ "ok": false, "error": "unauthorized_bridge" }),
        );
    }
    ws.on_upgrade(move |socket| relay_sdk_ws_protocol(st, socket))
}

async fn relay_sdk_ws_protocol(st: BridgeState, mut socket: WebSocket) {
    let mut rx = st.engine.subscribe();
    let snap = st.engine.status_snapshot().await;
    let conn_msg = serde_json::to_string(&WsServerMessage::Connected {
        workspace_id: st.engine.workspace_id.clone(),
        current_seq: snap.last_seen_seq,
    })
    .unwrap_or_default();
    if socket
        .send(AxumWsMsg::Text(conn_msg.into()))
        .await
        .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            ev = rx.recv() => {
                match ev {
                    Ok(BridgeNotification::SyncEvent(envelope)) => {
                        if let Ok(txt) = serde_json::to_string(&WsServerMessage::Event(envelope)) {
                            if socket.send(AxumWsMsg::Text(txt.into())).await.is_err() {
                                break;
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(AxumWsMsg::Text(txt))) => {
                        if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                            if val.get("type").and_then(|v| v.as_str()) == Some("PING") {
                                let ts = val.get("ts").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                if let Ok(pong) = serde_json::to_string(&WsServerMessage::Pong { ts }) {
                                    if socket.send(AxumWsMsg::Text(pong.into())).await.is_err() {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    Some(Ok(AxumWsMsg::Close(_))) | None => break,
                    _ => {}
                }
            }
        }
    }
}

async fn handle_api_proxy(
    State(st): State<BridgeState>,
    req: Request<Body>,
) -> Response {
    let headers = req.headers().clone();
    let query_str = req.uri().query().unwrap_or("");
    let query_tok = query_str
        .split('&')
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| *k == "bridge_token")
        .map(|(_, v)| v);

    if !is_authorized(&headers, query_tok, &st.bridge_token) {
        return json_status(
            StatusCode::UNAUTHORIZED,
            json!({ "ok": false, "error": "unauthorized_bridge" }),
        );
    }

    let path = req.uri().path().to_string();
    let clean_query: Vec<&str> = query_str
        .split('&')
        .filter(|p| !p.is_empty() && !p.starts_with("bridge_token="))
        .collect();
    let path_and_query = if clean_query.is_empty() {
        path.clone()
    } else {
        format!("{path}?{}", clean_query.join("&"))
    };

    let method = match req.method().clone() {
        Method::GET => reqwest::Method::GET,
        Method::POST => reqwest::Method::POST,
        Method::PUT => reqwest::Method::PUT,
        Method::PATCH => reqwest::Method::PATCH,
        Method::DELETE => reqwest::Method::DELETE,
        _ => {
            return json_status(
                StatusCode::METHOD_NOT_ALLOWED,
                json!({ "ok": false, "error": "method_not_allowed" }),
            )
        }
    };

    let bytes = axum::body::to_bytes(req.into_body(), 1024 * 1024)
        .await
        .unwrap_or_default();
    let body_json: Option<Value> = if bytes.is_empty() {
        None
    } else {
        serde_json::from_slice(&bytes).ok()
    };

    let require_auth = !path.starts_with("/api/v1/auth/config")
        && !path.starts_with("/api/v1/workflow/standard")
        && !path.starts_with("/api/v1/health");

    match st
        .engine
        .request_json(method.clone(), &path_and_query, body_json, require_auth)
        .await
    {
        Ok((status, val)) => {
            if status < 400 {
                if path == "/api/v1/work-items" && method == Method::GET {
                    if let Ok(items) =
                        serde_json::from_value::<Vec<WorkItemSummary>>(val["work_items"].clone())
                    {
                        let _ = st.engine.cache.upsert_work_items(&items);
                    }
                } else if method == Method::DELETE && path == "/api/v1/work-items" {
                    let _ = st.engine.cache.clear_all_work_items();
                } else if method == Method::DELETE && path.starts_with("/api/v1/work-items/") {
                    let id = path.trim_start_matches("/api/v1/work-items/");
                    if !id.is_empty() && !id.contains('/') {
                        let _ = st.engine.cache.delete_work_item(id);
                    }
                } else if path.starts_with("/api/v1/work-items/") {
                    if let Ok(detail) =
                        serde_json::from_value::<WorkItemDetailResponse>(val["detail"].clone())
                    {
                        let _ = st.engine.cache.upsert_work_item_detail(&detail);
                    }
                }
            }
            let code = StatusCode::from_u16(status).unwrap_or(StatusCode::OK);
            json_status(code, val)
        }
        Err(crate::engine::SdkError::NotAuthenticated) => json_status(
            StatusCode::UNAUTHORIZED,
            json!({ "ok": false, "error": "not_authenticated", "message": "Chưa đăng nhập trên Desktop" }),
        ),
        Err(crate::engine::SdkError::Http(e)) => {
            if method == Method::GET && path == "/api/v1/work-items" {
                if let Ok(items) = st.engine.cache.list_cached_work_items() {
                    return json_status(
                        StatusCode::OK,
                        json!({
                            "ok": true,
                            "offline_cache": true,
                            "work_items": items
                        }),
                    );
                }
            } else if method == Method::GET
                && path.starts_with("/api/v1/work-items/")
                && !path[18..].contains('/')
            {
                let id = &path[18..];
                if let Ok(Some(detail)) = st.engine.cache.get_cached_work_item_detail(id) {
                    return json_status(
                        StatusCode::OK,
                        json!({
                            "ok": true,
                            "offline_cache": true,
                            "detail": detail
                        }),
                    );
                }
            }
            json_status(
                StatusCode::BAD_GATEWAY,
                json!({ "ok": false, "error": "upstream_unreachable", "message": e.to_string() }),
            )
        }
        Err(e) => json_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({ "ok": false, "error": "proxy_error", "message": e.to_string() }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::LocalCache;
    use crate::credentials::MemoryCredentialStore;
    use mn_sql_protocol::roles::ClientSource;

    #[tokio::test]
    async fn local_bridge_enforces_token_and_serves_status() {
        let cache = Arc::new(LocalCache::open_in_memory().unwrap());
        let creds = Arc::new(MemoryCredentialStore::default());
        let engine = MnSqlEngine::new(
            "http://127.0.0.1:9",
            "mn_sql_pc",
            ClientSource::PcDesktop,
            cache,
            creds,
        )
        .unwrap();

        let handle = start_local_bridge(
            engine,
            0,
            "secret_bridge_tok".into(),
            LocalBridgeAssets::default(),
        )
        .await
        .unwrap();

        let client = reqwest::Client::new();
        let unauth = client
            .get(format!("{}/local/v1/status", handle.base_url))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth.status().as_u16(), 401);

        let auth = client
            .get(format!("{}/local/v1/status", handle.base_url))
            .header("X-MN-Bridge-Token", "secret_bridge_tok")
            .send()
            .await
            .unwrap();
        assert_eq!(auth.status().as_u16(), 200);
        let body: Value = auth.json().await.unwrap();
        assert_eq!(body["ok"], true);
        assert_eq!(body["app_id"], "mn_sql_pc");

        handle.shutdown();
    }
}
