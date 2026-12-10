pub mod cache;
pub mod credentials;
pub mod engine;
pub mod local_bridge;
pub mod pkce;

pub use mn_sql_protocol;

use mn_sql_protocol::roles::ClientSource;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MnSqlClientConfig {
    pub server_url: String,
    pub app_id: String,
    pub client_source: ClientSource,
    pub device_id: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncCursor {
    pub last_seen_seq: i64,
}

impl SyncCursor {
    pub fn advance(&mut self, incoming_seq: i64) -> Result<(), i64> {
        if incoming_seq <= self.last_seen_seq {
            return Ok(());
        }
        if incoming_seq == self.last_seen_seq + 1 {
            self.last_seen_seq = incoming_seq;
            Ok(())
        } else {
            Err(self.last_seen_seq + 1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_cursor_detects_gap_and_advances() {
        let mut cursor = SyncCursor::default();
        assert_eq!(cursor.advance(1), Ok(()));
        assert_eq!(cursor.last_seen_seq, 1);
        assert_eq!(cursor.advance(1), Ok(()));
        assert_eq!(cursor.advance(4), Err(2));
    }
}
