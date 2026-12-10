use mn_sql_protocol::auth::AuthUserProfile;
use mn_sql_protocol::roles::ClientSource;
use mn_sql_protocol::sync::{
    ActorSnapshot, SyncDeltaResponse, SyncEventEnvelope, WsClientMessage, WsServerMessage,
};
use mn_sql_protocol::workflow::CHINHUEI_APP_ID_WEB;
use mn_sql_protocol::SCHEMA_VERSION;
use serde::Deserialize;
use serde_json::{json, Value};
use wasm_bindgen::JsValue;
use worker::d1::D1Database;
use worker::*;

use crate::auth::{json_error, jwt_secret, load_user_profile, str_to_client_source};
use crate::crypto::{new_id, now_unix_secs, unix_to_iso8601, verify_hs256_jwt};
use crate::rbac::{authenticate_request, require_active};

#[derive(Debug, Deserialize)]
struct MaxSeqRow {
    seq: i64,
}

#[derive(Debug, Deserialize)]
struct SyncEventDbRow {
    seq: i64,
    event_id: String,
    workspace_id: String,
    app_id: String,
    event_type: String,
    entity_type: String,
    entity_id: String,
    version: i64,
    payload_json: String,
    created_at: String,
}

#[derive(Debug, Deserialize)]
struct SyncSeqRow {
    seq: i64,
}

pub async fn latest_seq(db: &D1Database, workspace_id: &str) -> Result<i64> {
    let row: Option<MaxSeqRow> = db
        .prepare("SELECT COALESCE(MAX(seq), 0) AS seq FROM sync_events WHERE workspace_id = ?1")
        .bind(&[JsValue::from_str(workspace_id)])?
        .first(None)
        .await?;
    Ok(row.map(|r| r.seq).unwrap_or(0))
}

pub async fn emit_sync_event(
    db: &D1Database,
    env: &Env,
    workspace_id: &str,
    app_id: &str,
    event_type: &str,
    entity_type: &str,
    entity_id: &str,
    version: i64,
    actor: &AuthUserProfile,
    client_source: ClientSource,
    payload: Value,
) -> Result<(i64, usize)> {
    let event_id = new_id("evt")?;
    let ts = unix_to_iso8601(now_unix_secs());
    let mut envelope = SyncEventEnvelope {
        schema_ver: SCHEMA_VERSION,
        seq: 0,
        event_id: event_id.clone(),
        workspace_id: workspace_id.to_string(),
        app_id: app_id.to_string(),
        event_type: event_type.to_string(),
        entity_type: entity_type.to_string(),
        entity_id: entity_id.to_string(),
        version,
        actor: ActorSnapshot {
            user_id: actor.id.clone(),
            email: actor.email.clone(),
            name: actor.full_name.clone(),
            role: actor.role,
        },
        client_source,
        payload,
        ts,
    };

    let stored = serde_json::to_string(&envelope).map_err(|e| Error::RustError(e.to_string()))?;
    let row: Option<SyncSeqRow> = db
        .prepare(
            "INSERT INTO sync_events (
                event_id, workspace_id, app_id, event_type, entity_type, entity_id, version, payload_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            RETURNING seq",
        )
        .bind(&[
            JsValue::from_str(&event_id),
            JsValue::from_str(workspace_id),
            JsValue::from_str(app_id),
            JsValue::from_str(event_type),
            JsValue::from_str(entity_type),
            JsValue::from_str(entity_id),
            JsValue::from_f64(version as f64),
            JsValue::from_str(&stored),
        ])?
        .first(None)
        .await?;

    let seq = row.map(|r| r.seq).unwrap_or(0);
    envelope.seq = seq;

    let delivered = broadcast_sync_event(env, workspace_id, &envelope)
        .await
        .unwrap_or(0);
    Ok((seq, delivered))
}

pub async fn broadcast_sync_event(
    env: &Env,
    workspace_id: &str,
    envelope: &SyncEventEnvelope,
) -> Result<usize> {
    let ns = env.durable_object("CHINHUEI_SYNC_HUB")?;
    let stub = ns.id_from_name(workspace_id)?.get_stub()?;
    let body = serde_json::to_string(envelope).map_err(|e| Error::RustError(e.to_string()))?;
    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(JsValue::from_str(&body)));
    let req = Request::new_with_init("http://sync-hub/broadcast", &init)?;
    let mut resp = stub.fetch_with_request(req).await?;
    #[derive(Deserialize)]
    struct BroadcastResp {
        delivered: usize,
    }
    let parsed: BroadcastResp = resp.json().await?;
    Ok(parsed.delivered)
}

#[durable_object]
pub struct ChinHueiSyncHubDO {
    state: State,
    env: Env,
}

impl DurableObject for ChinHueiSyncHubDO {
    fn new(state: State, env: Env) -> Self {
        Self { state, env }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let url = req.url()?;
        let path = url.path();

        if req.method() == Method::Get && path == "/ws" {
            let upgrade = req
                .headers()
                .get("Upgrade")?
                .unwrap_or_default()
                .to_ascii_lowercase();
            if upgrade != "websocket" {
                return json_error(426, "upgrade_required", "Expected Upgrade: websocket");
            }

            let mut workspace_id = "default".to_string();
            let mut app_id = CHINHUEI_APP_ID_WEB.to_string();
            let mut last_seen_seq: i64 = 0;
            for (k, v) in url.query_pairs() {
                match k.as_ref() {
                    "workspace_id" if !v.trim().is_empty() => workspace_id = v.into_owned(),
                    "app_id" if !v.trim().is_empty() => app_id = v.into_owned(),
                    "last_seen_seq" => last_seen_seq = v.parse::<i64>().unwrap_or(0),
                    _ => {}
                }
            }

            let pair = WebSocketPair::new()?;
            let server = pair.server;
            let client = pair.client;
            self.state.accept_websocket_with_tags(&server, &[&app_id]);

            let current_seq = match self.env.d1("DB") {
                Ok(db) => latest_seq(&db, &workspace_id).await.unwrap_or(0),
                Err(_) => 0,
            };

            let connected = serde_json::to_string(&WsServerMessage::Connected {
                workspace_id,
                current_seq,
            })
            .map_err(|e| Error::RustError(e.to_string()))?;
            let _ = server.send_with_str(&connected);

            if last_seen_seq < current_seq {
                let delta_req = serde_json::to_string(&WsServerMessage::DeltaRequired {
                    from_seq: last_seen_seq + 1,
                    current_seq,
                })
                .map_err(|e| Error::RustError(e.to_string()))?;
                let _ = server.send_with_str(&delta_req);
            }

            return Response::from_websocket(client);
        }

        if req.method() == Method::Post && path == "/broadcast" {
            let envelope: SyncEventEnvelope = req.json().await?;
            let msg = serde_json::to_string(&WsServerMessage::Event(envelope))
                .map_err(|e| Error::RustError(e.to_string()))?;
            let sockets = self.state.get_websockets();
            let mut delivered = 0usize;
            for ws in sockets {
                if ws.send_with_str(&msg).is_ok() {
                    delivered += 1;
                }
            }
            return Response::from_json(&json!({
                "ok": true,
                "delivered": delivered
            }));
        }

        Response::from_json(&json!({
            "ok": true,
            "hub": "ChinHueiSyncHubDO",
            "connections": self.state.get_websockets().len(),
            "schema_ver": SCHEMA_VERSION
        }))
    }

    async fn websocket_message(
        &self,
        ws: WebSocket,
        message: WebSocketIncomingMessage,
    ) -> Result<()> {
        if let WebSocketIncomingMessage::String(text) = message {
            if let Ok(parsed) = serde_json::from_str::<WsClientMessage>(&text) {
                match parsed {
                    WsClientMessage::Ping { ts } => {
                        if let Ok(pong) = serde_json::to_string(&WsServerMessage::Pong { ts }) {
                            let _ = ws.send_with_str(&pong);
                        }
                    }
                    WsClientMessage::Subscribe {
                        workspace_id,
                        last_seen_seq,
                        ..
                    } => {
                        let current_seq = match self.env.d1("DB") {
                            Ok(db) => latest_seq(&db, &workspace_id).await.unwrap_or(0),
                            Err(_) => 0,
                        };
                        if let Ok(conn) = serde_json::to_string(&WsServerMessage::Connected {
                            workspace_id,
                            current_seq,
                        }) {
                            let _ = ws.send_with_str(&conn);
                        }
                        if last_seen_seq < current_seq {
                            if let Ok(d) = serde_json::to_string(&WsServerMessage::DeltaRequired {
                                from_seq: last_seen_seq + 1,
                                current_seq,
                            }) {
                                let _ = ws.send_with_str(&d);
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    async fn websocket_close(
        &self,
        ws: WebSocket,
        code: usize,
        reason: String,
        _was_clean: bool,
    ) -> Result<()> {
        let safe_code = if code == 1000 || (3000..=4999).contains(&code) {
            code as u16
        } else {
            1000
        };
        let _ = ws.close(Some(safe_code), Some(&reason));
        Ok(())
    }

    async fn websocket_error(&self, _ws: WebSocket, _error: Error) -> Result<()> {
        Ok(())
    }
}

pub async fn handle_sync_ws(req: Request, env: &Env) -> Result<Response> {
    let url = req.url()?;
    let mut token = url
        .query_pairs()
        .find(|(k, _)| k == "token")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();

    if token.is_empty() {
        if let Ok(Some(h)) = req.headers().get("Authorization") {
            if let Some(t) = h.strip_prefix("Bearer ") {
                token = t.trim().to_string();
            }
        }
    }

    if token.is_empty() {
        return json_error(401, "missing_token", "Thiếu token kết nối WebSocket");
    }

    let secret = jwt_secret(env)?;
    let claims = match verify_hs256_jwt(&token, &secret, now_unix_secs()) {
        Ok(c) => c,
        Err(msg) => return json_error(401, "invalid_token", &msg),
    };

    let db = env.d1("DB")?;
    let Some(profile) = load_user_profile(&db, &claims.sub).await? else {
        return json_error(401, "user_not_found", "Tài khoản không tồn tại");
    };
    if profile.status != mn_sql_protocol::roles::UserStatus::Active {
        return json_error(403, "account_not_active", "Tài khoản chưa được kích hoạt");
    }

    let mut workspace_id = "default".to_string();
    let mut app_id = CHINHUEI_APP_ID_WEB.to_string();
    let mut last_seen_seq = "0".to_string();
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "workspace_id" if !v.trim().is_empty() => workspace_id = v.into_owned(),
            "app_id" if !v.trim().is_empty() => app_id = v.into_owned(),
            "last_seen_seq" => last_seen_seq = v.into_owned(),
            _ => {}
        }
    }

    let ns = env.durable_object("CHINHUEI_SYNC_HUB")?;
    let stub = ns.id_from_name(&workspace_id)?.get_stub()?;

    let do_headers = Headers::new();
    if let Ok(Some(upg)) = req.headers().get("Upgrade") {
        let _ = do_headers.set("Upgrade", &upg);
    }
    if let Ok(Some(conn)) = req.headers().get("Connection") {
        let _ = do_headers.set("Connection", &conn);
    }
    if let Ok(Some(key)) = req.headers().get("Sec-WebSocket-Key") {
        let _ = do_headers.set("Sec-WebSocket-Key", &key);
    }
    if let Ok(Some(ver)) = req.headers().get("Sec-WebSocket-Version") {
        let _ = do_headers.set("Sec-WebSocket-Version", &ver);
    }

    let mut init = RequestInit::new();
    init.with_method(Method::Get).with_headers(do_headers);
    let do_url = format!(
        "http://sync-hub/ws?workspace_id={}&app_id={}&last_seen_seq={}",
        workspace_id, app_id, last_seen_seq
    );
    let do_req = Request::new_with_init(&do_url, &init)?;
    stub.fetch_with_request(do_req).await
}

pub async fn handle_sync_delta(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }

    let url = req.url()?;
    let mut workspace_id = "default".to_string();
    let mut since_seq: i64 = 0;
    let mut limit: i64 = 200;
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "workspace_id" if !v.trim().is_empty() => workspace_id = v.into_owned(),
            "since_seq" => since_seq = v.parse::<i64>().unwrap_or(0).max(0),
            "limit" => limit = v.parse::<i64>().unwrap_or(200).clamp(1, 500),
            _ => {}
        }
    }

    let db = env.d1("DB")?;
    let current_latest = latest_seq(&db, &workspace_id).await?;
    let res = db
        .prepare(
            "SELECT seq, event_id, workspace_id, app_id, event_type, entity_type, entity_id, version, payload_json, created_at
             FROM sync_events
             WHERE workspace_id = ?1 AND seq > ?2
             ORDER BY seq ASC
             LIMIT ?3",
        )
        .bind(&[
            JsValue::from_str(&workspace_id),
            JsValue::from_f64(since_seq as f64),
            JsValue::from_f64(limit as f64),
        ])?
        .all()
        .await?;
    let rows: Vec<SyncEventDbRow> = res.results()?;

    let mut events = Vec::with_capacity(rows.len());
    for row in rows {
        let mut envelope = match serde_json::from_str::<SyncEventEnvelope>(&row.payload_json) {
            Ok(mut env_item) => {
                env_item.seq = row.seq;
                env_item
            }
            Err(_) => SyncEventEnvelope {
                schema_ver: SCHEMA_VERSION,
                seq: row.seq,
                event_id: row.event_id,
                workspace_id: row.workspace_id,
                app_id: row.app_id,
                event_type: row.event_type,
                entity_type: row.entity_type,
                entity_id: row.entity_id,
                version: row.version,
                actor: ActorSnapshot {
                    user_id: String::new(),
                    email: String::new(),
                    name: String::new(),
                    role: mn_sql_protocol::roles::Role::Viewer,
                },
                client_source: str_to_client_source("WEB").unwrap_or(ClientSource::Web),
                payload: serde_json::from_str(&row.payload_json).unwrap_or(Value::Null),
                ts: row.created_at,
            },
        };
        envelope.seq = row.seq;
        events.push(envelope);
    }

    Response::from_json(&SyncDeltaResponse {
        workspace_id,
        since_seq,
        latest_seq: current_latest,
        events,
    })
}

pub async fn handle_sync_status(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }

    let ns = env.durable_object("CHINHUEI_SYNC_HUB")?;
    let stub = ns.id_from_name("default")?.get_stub()?;
    let mut resp = stub.fetch_with_str("http://sync-hub/status").await?;
    let body: Value = resp.json().await?;
    Response::from_json(&body)
}
