#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;
use crate::roles::{ClientSource, Role, StepPermissionGrant, UserStatus};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub email: String,
    pub name: String,
    pub role: Role,
    pub status: UserStatus,
    pub perm_ver: i64,
    pub client_source: ClientSource,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleIdTokenClaims {
    pub iss: String,
    pub aud: String,
    pub sub: String,
    pub email: String,
    #[serde(default)]
    pub email_verified: bool,
    pub name: Option<String>,
    pub picture: Option<String>,
    pub exp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthUserProfile {
    pub id: String,
    pub email: String,
    pub full_name: String,
    pub avatar_url: Option<String>,
    pub role: Role,
    pub status: UserStatus,
    #[serde(default)]
    pub is_simulated: bool,
    pub permission_version: i64,
    pub permissions: Vec<StepPermissionGrant>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthTokenResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub user: AuthUserProfile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoogleLoginRequest {
    pub id_token: String,
    pub client_source: ClientSource,
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevLoginRequest {
    pub email: String,
    pub full_name: Option<String>,
    pub client_source: ClientSource,
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasswordLoginRequest {
    pub username: String,
    pub password: String,
    pub client_source: ClientSource,
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: String,
    pub client_source: Option<ClientSource>,
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogoutRequest {
    pub refresh_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcCodeCreateRequest {
    pub id_token: String,
    pub code_challenge: String,
    pub client_source: ClientSource,
    pub device_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcCodeExchangeRequest {
    pub code: String,
    pub code_verifier: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminUpdateUserRequest {
    pub role: Option<Role>,
    pub status: Option<UserStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminSetPermissionsRequest {
    pub permissions: Vec<StepPermissionGrant>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateSimulatedUserRequest {
    pub full_name: String,
    pub email: Option<String>,
    pub role: Role,
    pub permissions: Option<Vec<StepPermissionGrant>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpersonateRequest {
    pub user_id: String,
}

pub fn validate_google_claims(
    claims: &GoogleIdTokenClaims,
    expected_aud: &str,
    now_unix: i64,
) -> Result<(), ProtocolError> {
    if expected_aud.trim().is_empty() {
        return Err(ProtocolError::InvalidToken(
            "missing expected google client id".into(),
        ));
    }
    if claims.iss != "https://accounts.google.com" && claims.iss != "accounts.google.com" {
        return Err(ProtocolError::InvalidToken("invalid google issuer".into()));
    }
    if claims.aud != expected_aud {
        return Err(ProtocolError::InvalidToken("audience mismatch".into()));
    }
    if !claims.email_verified {
        return Err(ProtocolError::Forbidden(
            "google email is not verified".into(),
        ));
    }
    if claims.email.trim().is_empty() || claims.sub.trim().is_empty() {
        return Err(ProtocolError::InvalidToken(
            "missing email or subject claim".into(),
        ));
    }
    if claims.exp <= now_unix {
        return Err(ProtocolError::TokenExpired);
    }
    Ok(())
}
