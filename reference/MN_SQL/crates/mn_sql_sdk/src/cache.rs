use std::path::Path;
use std::sync::Mutex;

use mn_sql_protocol::auth::AuthUserProfile;
use mn_sql_protocol::sync::SyncEventEnvelope;
use mn_sql_protocol::workflow::{WorkItemDetailResponse, WorkItemSummary};
use rand::rngs::OsRng;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CacheError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct LocalCache {
    conn: Mutex<Connection>,
}

impl LocalCache {
    pub fn open(path: &Path) -> Result<Self, CacheError> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::init_conn(conn)
    }

    pub fn open_in_memory() -> Result<Self, CacheError> {
        let conn = Connection::open_in_memory()?;
        Self::init_conn(conn)
    }

    fn init_conn(conn: Connection) -> Result<Self, CacheError> {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS kv_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS cached_work_items (
                id TEXT PRIMARY KEY,
                code TEXT NOT NULL,
                title TEXT NOT NULL,
                status TEXT NOT NULL,
                current_step INTEGER NOT NULL,
                version INTEGER NOT NULL,
                json_body TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS cached_work_item_details (
                work_item_id TEXT PRIMARY KEY,
                detail_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS cached_sync_events (
                seq INTEGER PRIMARY KEY,
                event_type TEXT NOT NULL,
                entity_id TEXT NOT NULL,
                envelope_json TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            ",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn get_meta(&self, key: &str) -> Result<Option<String>, CacheError> {
        let conn = self.conn.lock().unwrap();
        let val: Option<String> = conn
            .query_row(
                "SELECT value FROM kv_meta WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?;
        Ok(val)
    }

    fn set_meta(&self, key: &str, value: &str) -> Result<(), CacheError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO kv_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_last_seen_seq(&self) -> Result<i64, CacheError> {
        let raw = self.get_meta("last_seen_seq")?;
        Ok(raw.and_then(|s| s.parse::<i64>().ok()).unwrap_or(0))
    }

    pub fn set_last_seen_seq(&self, seq: i64) -> Result<(), CacheError> {
        let cur = self.get_last_seen_seq()?;
        if seq > cur {
            self.set_meta("last_seen_seq", &seq.to_string())?;
        }
        Ok(())
    }

    pub fn get_or_create_device_id(&self) -> Result<String, CacheError> {
        if let Some(existing) = self.get_meta("device_id")? {
            if !existing.trim().is_empty() {
                return Ok(existing);
            }
        }
        let mut bytes = [0u8; 4];
        OsRng.fill_bytes(&mut bytes);
        let id = format!("PC-{}", hex::encode_upper(bytes));
        self.set_meta("device_id", &id)?;
        Ok(id)
    }

    pub fn save_user_profile(&self, profile: Option<&AuthUserProfile>) -> Result<(), CacheError> {
        match profile {
            Some(p) => {
                let s = serde_json::to_string(p)?;
                self.set_meta("user_profile", &s)
            }
            None => {
                let conn = self.conn.lock().unwrap();
                conn.execute("DELETE FROM kv_meta WHERE key = 'user_profile'", [])?;
                Ok(())
            }
        }
    }

    pub fn load_user_profile(&self) -> Result<Option<AuthUserProfile>, CacheError> {
        let Some(raw) = self.get_meta("user_profile")? else {
            return Ok(None);
        };
        let parsed = serde_json::from_str(&raw)?;
        Ok(Some(parsed))
    }

    pub fn upsert_work_items(&self, items: &[WorkItemSummary]) -> Result<(), CacheError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO cached_work_items (id, code, title, status, current_step, version, json_body, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                   code = excluded.code,
                   title = excluded.title,
                   status = excluded.status,
                   current_step = excluded.current_step,
                   version = excluded.version,
                   json_body = excluded.json_body,
                   updated_at = excluded.updated_at",
            )?;
            for item in items {
                let status_str = serde_json::to_value(item.status)?
                    .as_str()
                    .unwrap_or("OPEN")
                    .to_string();
                let json_body = serde_json::to_string(item)?;
                stmt.execute(params![
                    item.id,
                    item.code,
                    item.title,
                    status_str,
                    item.current_step as i64,
                    item.version,
                    json_body,
                    item.updated_at
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_cached_work_items(&self) -> Result<Vec<WorkItemSummary>, CacheError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt =
            conn.prepare("SELECT json_body FROM cached_work_items ORDER BY updated_at DESC")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            let body = row?;
            if let Ok(item) = serde_json::from_str::<WorkItemSummary>(&body) {
                out.push(item);
            }
        }
        Ok(out)
    }

    pub fn upsert_work_item_detail(
        &self,
        detail: &WorkItemDetailResponse,
    ) -> Result<(), CacheError> {
        self.upsert_work_items(std::slice::from_ref(&detail.work_item))?;
        let conn = self.conn.lock().unwrap();
        let json_str = serde_json::to_string(detail)?;
        conn.execute(
            "INSERT INTO cached_work_item_details (work_item_id, detail_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(work_item_id) DO UPDATE SET
               detail_json = excluded.detail_json,
               updated_at = excluded.updated_at",
            params![detail.work_item.id, json_str, detail.work_item.updated_at],
        )?;
        Ok(())
    }

    pub fn get_cached_work_item_detail(
        &self,
        work_item_id: &str,
    ) -> Result<Option<WorkItemDetailResponse>, CacheError> {
        let conn = self.conn.lock().unwrap();
        let raw: Option<String> = conn
            .query_row(
                "SELECT detail_json FROM cached_work_item_details WHERE work_item_id = ?1",
                params![work_item_id],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(s) => Ok(Some(serde_json::from_str(&s)?)),
            None => Ok(None),
        }
    }

    pub fn record_sync_event(&self, ev: &SyncEventEnvelope) -> Result<(), CacheError> {
        let envelope_json = serde_json::to_string(ev)?;
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO cached_sync_events (seq, event_type, entity_id, envelope_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(seq) DO NOTHING",
                params![ev.seq, ev.event_type, ev.entity_id, envelope_json, ev.ts],
            )?;
        }
        self.set_last_seen_seq(ev.seq)?;
        Ok(())
    }

    pub fn list_recent_events(&self, limit: usize) -> Result<Vec<SyncEventEnvelope>, CacheError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT envelope_json FROM cached_sync_events ORDER BY seq DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            if let Ok(ev) = serde_json::from_str::<SyncEventEnvelope>(&row?) {
                out.push(ev);
            }
        }
        out.reverse();
        Ok(out)
    }

    pub fn delete_work_item(&self, work_item_id: &str) -> Result<(), CacheError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM cached_work_items WHERE id = ?1",
            params![work_item_id],
        )?;
        conn.execute(
            "DELETE FROM cached_work_item_details WHERE id = ?1",
            params![work_item_id],
        )?;
        Ok(())
    }

    pub fn clear_all_work_items(&self) -> Result<(), CacheError> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM cached_work_items", [])?;
        conn.execute("DELETE FROM cached_work_item_details", [])?;
        Ok(())
    }

    pub fn cached_items_count(&self) -> Result<usize, CacheError> {
        let conn = self.conn.lock().unwrap();
        let count: i64 =
            conn.query_row("SELECT COUNT(*) FROM cached_work_items", [], |r| r.get(0))?;
        Ok(count.max(0) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mn_sql_protocol::roles::{ClientSource, Role, UserStatus};
    use mn_sql_protocol::sync::ActorSnapshot;
    use mn_sql_protocol::workflow::WorkItemStatus;
    use serde_json::json;

    #[test]
    fn sqlite_cache_persists_items_events_and_cursor() {
        let cache = LocalCache::open_in_memory().unwrap();
        let dev = cache.get_or_create_device_id().unwrap();
        assert!(dev.starts_with("PC-"));
        assert_eq!(cache.get_or_create_device_id().unwrap(), dev);

        let item = WorkItemSummary {
            id: "ord_1".into(),
            code: "WO-1".into(),
            title: "Tu ao".into(),
            app_id: "mn_sql_pc".into(),
            workflow_id: "std_7_steps".into(),
            external_ref: None,
            metadata_json: json!({}),
            current_step: 1,
            status: WorkItemStatus::Open,
            version: 1,
            qr_token: None,
            created_by: None,
            created_at: "2026-12-02T00:00:00Z".into(),
            updated_at: "2026-12-02T00:00:00Z".into(),
        };
        cache.upsert_work_items(&[item]).unwrap();
        assert_eq!(cache.cached_items_count().unwrap(), 1);
        assert_eq!(cache.list_cached_work_items().unwrap()[0].code, "WO-1");

        let ev = SyncEventEnvelope {
            schema_ver: 1,
            seq: 5,
            event_id: "evt_5".into(),
            workspace_id: "default".into(),
            app_id: "mn_sql_pc".into(),
            event_type: "WORK_ITEM_CREATED".into(),
            entity_type: "work_item".into(),
            entity_id: "ord_1".into(),
            version: 1,
            actor: ActorSnapshot {
                user_id: "u1".into(),
                email: "a@gmail.com".into(),
                name: "A".into(),
                role: Role::Admin,
            },
            client_source: ClientSource::PcDesktop,
            payload: json!({}),
            ts: "2026-12-02T00:00:00Z".into(),
        };
        cache.record_sync_event(&ev).unwrap();
        assert_eq!(cache.get_last_seen_seq().unwrap(), 5);
        assert_eq!(cache.list_recent_events(10).unwrap().len(), 1);

        let prof = AuthUserProfile {
            id: "u1".into(),
            email: "a@gmail.com".into(),
            full_name: "A".into(),
            avatar_url: None,
            role: Role::Admin,
            status: UserStatus::Active,
            is_simulated: false,
            permission_version: 1,
            permissions: vec![],
        };
        cache.save_user_profile(Some(&prof)).unwrap();
        assert_eq!(cache.load_user_profile().unwrap().unwrap().email, "a@gmail.com");
    }
}
