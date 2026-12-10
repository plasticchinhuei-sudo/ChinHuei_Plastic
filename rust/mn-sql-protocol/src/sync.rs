#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::roles::{ClientSource, Role};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorSnapshot {
    pub user_id: String,
    pub email: String,
    pub name: String,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncEventEnvelope {
    pub schema_ver: u32,
    pub seq: i64,
    pub event_id: String,
    pub workspace_id: String,
    pub app_id: String,
    pub event_type: String,
    pub entity_type: String,
    pub entity_id: String,
    pub version: i64,
    pub actor: ActorSnapshot,
    pub client_source: ClientSource,
    pub payload: Value,
    pub ts: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WsClientMessage {
    Subscribe {
        workspace_id: String,
        app_id: String,
        last_seen_seq: i64,
    },
    Ping {
        ts: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
#[allow(clippy::large_enum_variant)]
pub enum WsServerMessage {
    Connected {
        workspace_id: String,
        current_seq: i64,
    },
    Event(SyncEventEnvelope),
    DeltaRequired {
        from_seq: i64,
        current_seq: i64,
    },
    Pong {
        ts: String,
    },
    Error {
        code: String,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncDeltaResponse {
    pub workspace_id: String,
    pub since_seq: i64,
    pub latest_seq: i64,
    pub events: Vec<SyncEventEnvelope>,
}
