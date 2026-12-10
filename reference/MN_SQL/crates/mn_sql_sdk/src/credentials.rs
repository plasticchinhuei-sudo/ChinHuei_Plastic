use std::sync::Mutex;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CredentialError {
    #[error("keyring error: {0}")]
    Keyring(String),
}

pub trait CredentialStore: Send + Sync {
    fn save_refresh_token(&self, token: &str) -> Result<(), CredentialError>;
    fn load_refresh_token(&self) -> Result<Option<String>, CredentialError>;
    fn clear_refresh_token(&self) -> Result<(), CredentialError>;
}

pub struct OsKeyringStore {
    service: String,
    account: String,
}

impl OsKeyringStore {
    pub fn new(service: impl Into<String>, account: impl Into<String>) -> Self {
        Self {
            service: service.into(),
            account: account.into(),
        }
    }

    pub fn desktop_default() -> Self {
        Self::new("MN_SQL_Desktop", "refresh_token")
    }
}

impl CredentialStore for OsKeyringStore {
    fn save_refresh_token(&self, token: &str) -> Result<(), CredentialError> {
        let entry = keyring::Entry::new(&self.service, &self.account)
            .map_err(|e| CredentialError::Keyring(e.to_string()))?;
        entry
            .set_password(token)
            .map_err(|e| CredentialError::Keyring(e.to_string()))
    }

    fn load_refresh_token(&self) -> Result<Option<String>, CredentialError> {
        let entry = keyring::Entry::new(&self.service, &self.account)
            .map_err(|e| CredentialError::Keyring(e.to_string()))?;
        match entry.get_password() {
            Ok(pw) if !pw.is_empty() => Ok(Some(pw)),
            Ok(_) | Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(CredentialError::Keyring(e.to_string())),
        }
    }

    fn clear_refresh_token(&self) -> Result<(), CredentialError> {
        let entry = keyring::Entry::new(&self.service, &self.account)
            .map_err(|e| CredentialError::Keyring(e.to_string()))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(CredentialError::Keyring(e.to_string())),
        }
    }
}

#[derive(Default)]
pub struct MemoryCredentialStore {
    token: Mutex<Option<String>>,
}

impl CredentialStore for MemoryCredentialStore {
    fn save_refresh_token(&self, token: &str) -> Result<(), CredentialError> {
        *self.token.lock().unwrap() = Some(token.to_string());
        Ok(())
    }

    fn load_refresh_token(&self) -> Result<Option<String>, CredentialError> {
        Ok(self.token.lock().unwrap().clone())
    }

    fn clear_refresh_token(&self) -> Result<(), CredentialError> {
        *self.token.lock().unwrap() = None;
        Ok(())
    }
}
