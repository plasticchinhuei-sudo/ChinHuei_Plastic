use mn_sql_protocol::auth::{
    AuthTokenResponse, AuthUserProfile, DevLoginRequest, GoogleLoginRequest, JwtClaims,
    LogoutRequest, PasswordLoginRequest, PcCodeCreateRequest, PcCodeExchangeRequest,
    RefreshRequest,
};
use mn_sql_protocol::roles::{ClientSource, Role, StepPermissionGrant, UserStatus};
use mn_sql_protocol::SCHEMA_VERSION;
use serde::Deserialize;
use serde_json::{json, Value};
use subtle::ConstantTimeEq;
use wasm_bindgen::JsValue;
use worker::d1::D1Database;
use worker::*;

use crate::crypto::{
    new_id, now_unix_secs, random_hex, sha256_hex, sign_hs256_jwt, unix_to_iso8601,
    verify_google_id_token_jwks, verify_pkce_s256,
};

const ACCESS_TTL_SECS: i64 = 900;
const REFRESH_TTL_SECS: i64 = 30 * 24 * 3600;
const PC_CODE_TTL_SECS: i64 = 60;

#[derive(Debug, Deserialize)]
struct UserRow {
    id: String,
    email: String,
    full_name: String,
    avatar_url: Option<String>,
    role: String,
    status: String,
    #[serde(default)]
    is_simulated: i64,
    permission_version: i64,
}

#[derive(Debug, Deserialize)]
struct PermissionRow {
    app_id: String,
    workflow_id: String,
    step_no: u8,
    can_operate: i64,
    can_qc: i64,
}

#[derive(Debug, Deserialize)]
struct SessionRow {
    id: String,
    user_id: String,
    client_source: String,
    device_id: Option<String>,
    expires_at: String,
    revoked_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PcCodeRow {
    code_hash: String,
    user_id: String,
    code_challenge: String,
    client_source: String,
    device_id: Option<String>,
    expires_at: String,
    consumed_at: Option<String>,
}

pub fn json_error(status: u16, code: &str, message: &str) -> Result<Response> {
    Response::from_json(&json!({
        "ok": false,
        "error": code,
        "message": message
    }))
    .map(|r| r.with_status(status))
}

pub fn opt_str_js(val: Option<&str>) -> JsValue {
    match val {
        Some(s) => JsValue::from_str(s),
        None => JsValue::NULL,
    }
}

pub fn role_to_str(role: Role) -> &'static str {
    match role {
        Role::Admin => "ADMIN",
        Role::Manager => "MANAGER",
        Role::Operator => "OPERATOR",
        Role::Qc => "QC",
        Role::Viewer => "VIEWER",
    }
}

pub fn str_to_role(s: &str) -> Result<Role> {
    match s {
        "ADMIN" => Ok(Role::Admin),
        "MANAGER" => Ok(Role::Manager),
        "OPERATOR" => Ok(Role::Operator),
        "QC" => Ok(Role::Qc),
        "VIEWER" => Ok(Role::Viewer),
        other => Err(Error::RustError(format!("unknown role: {other}"))),
    }
}

pub fn status_to_str(status: UserStatus) -> &'static str {
    match status {
        UserStatus::Pending => "PENDING",
        UserStatus::Active => "ACTIVE",
        UserStatus::Suspended => "SUSPENDED",
    }
}

pub fn str_to_status(s: &str) -> Result<UserStatus> {
    match s {
        "PENDING" => Ok(UserStatus::Pending),
        "ACTIVE" => Ok(UserStatus::Active),
        "SUSPENDED" => Ok(UserStatus::Suspended),
        other => Err(Error::RustError(format!("unknown status: {other}"))),
    }
}

pub fn client_source_to_str(src: ClientSource) -> &'static str {
    match src {
        ClientSource::Web => "WEB",
        ClientSource::PcDesktop => "PC_DESKTOP",
        ClientSource::SketchupPlugin => "SKETCHUP_PLUGIN",
        ClientSource::External => "EXTERNAL",
    }
}

pub fn str_to_client_source(s: &str) -> Result<ClientSource> {
    match s {
        "WEB" => Ok(ClientSource::Web),
        "PC_DESKTOP" => Ok(ClientSource::PcDesktop),
        "SKETCHUP_PLUGIN" => Ok(ClientSource::SketchupPlugin),
        "EXTERNAL" => Ok(ClientSource::External),
        other => Err(Error::RustError(format!("unknown client_source: {other}"))),
    }
}

pub fn jwt_secret(env: &Env) -> Result<String> {
    env.secret("JWT_SECRET")
        .or_else(|_| env.var("JWT_SECRET"))
        .map(|s| s.to_string())
        .map_err(|_| Error::RustError("JWT_SECRET is not configured".into()))
}

pub fn is_dev_auth_enabled(env: &Env) -> bool {
    env.secret("DEV_AUTH_ENABLED")
        .or_else(|_| env.var("DEV_AUTH_ENABLED"))
        .map(|v| {
            let s = v.to_string();
            s.eq_ignore_ascii_case("true") || s == "1"
        })
        .unwrap_or(false)
}

pub fn is_password_login_enabled(env: &Env) -> bool {
    env.secret("TEST_ADMIN_LOGIN_ENABLED")
        .or_else(|_| env.var("TEST_ADMIN_LOGIN_ENABLED"))
        .map(|v| {
            let s = v.to_string();
            s.eq_ignore_ascii_case("true") || s == "1"
        })
        .unwrap_or(false)
}

pub fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let ha = sha256_hex(a);
    let hb = sha256_hex(b);
    bool::from(ha.as_bytes().ct_eq(hb.as_bytes()))
}

pub fn verify_test_admin_credentials(
    username: &str,
    password: &str,
    expected_username: &str,
    expected_password: &str,
) -> bool {
    !expected_username.is_empty()
        && !expected_password.is_empty()
        && constant_time_str_eq(username.trim(), expected_username)
        && constant_time_str_eq(password, expected_password)
}

pub async fn append_audit_log(
    db: &D1Database,
    work_item_id: Option<&str>,
    step_no: Option<u8>,
    app_id: &str,
    actor: &AuthUserProfile,
    client_source: ClientSource,
    device_id: Option<&str>,
    action: &str,
    before_json: Option<&Value>,
    after_json: Option<&Value>,
    note: Option<&str>,
) -> Result<()> {
    let audit_id = new_id("aud")?;
    let step_js = match step_no {
        Some(n) => JsValue::from_f64(n as f64),
        None => JsValue::NULL,
    };
    let before_str = before_json.map(|v| v.to_string());
    let after_str = after_json.map(|v| v.to_string());

    let stmt = db
        .prepare(
            "INSERT INTO audit_logs (
                id, work_item_id, step_no, app_id, actor_user_id, actor_email,
                actor_name, actor_role_snapshot, client_source, device_id,
                action, before_json, after_json, note
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        )
        .bind(&[
            JsValue::from_str(&audit_id),
            opt_str_js(work_item_id),
            step_js,
            JsValue::from_str(app_id),
            JsValue::from_str(&actor.id),
            JsValue::from_str(&actor.email),
            JsValue::from_str(&actor.full_name),
            JsValue::from_str(role_to_str(actor.role)),
            JsValue::from_str(client_source_to_str(client_source)),
            opt_str_js(device_id),
            JsValue::from_str(action),
            opt_str_js(before_str.as_deref()),
            opt_str_js(after_str.as_deref()),
            opt_str_js(note),
        ])?;
    stmt.run().await?;
    Ok(())
}

pub async fn load_user_permissions(
    db: &D1Database,
    user_id: &str,
) -> Result<Vec<StepPermissionGrant>> {
    let res = db
        .prepare(
            "SELECT app_id, workflow_id, step_no, can_operate, can_qc
             FROM user_step_permissions
             WHERE user_id = ?1
             ORDER BY app_id, workflow_id, step_no",
        )
        .bind(&[JsValue::from_str(user_id)])?
        .all()
        .await?;
    let rows: Vec<PermissionRow> = res.results()?;
    Ok(rows
        .into_iter()
        .map(|r| StepPermissionGrant {
            app_id: r.app_id,
            workflow_id: r.workflow_id,
            step_no: r.step_no,
            can_operate: r.can_operate != 0,
            can_qc: r.can_qc != 0,
        })
        .collect())
}

pub async fn load_user_profile(db: &D1Database, user_id: &str) -> Result<Option<AuthUserProfile>> {
    let row: Option<UserRow> = db
        .prepare(
            "SELECT id, email, full_name, avatar_url, role, status, is_simulated, permission_version
             FROM users WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(user_id)])?
        .first(None)
        .await?;
    let Some(u) = row else {
        return Ok(None);
    };
    let permissions = load_user_permissions(db, &u.id).await?;
    Ok(Some(AuthUserProfile {
        id: u.id,
        email: u.email,
        full_name: u.full_name,
        avatar_url: u.avatar_url,
        role: str_to_role(&u.role)?,
        status: str_to_status(&u.status)?,
        is_simulated: u.is_simulated != 0,
        permission_version: u.permission_version,
        permissions,
    }))
}

pub async fn load_all_user_profiles(db: &D1Database) -> Result<Vec<AuthUserProfile>> {
    let res = db
        .prepare(
            "SELECT id, email, full_name, avatar_url, role, status, is_simulated, permission_version
             FROM users
             ORDER BY is_simulated ASC, created_at DESC",
        )
        .all()
        .await?;
    let users: Vec<UserRow> = res.results()?;

    let perm_res = db
        .prepare(
            "SELECT user_id, app_id, workflow_id, step_no, can_operate, can_qc
             FROM user_step_permissions
             ORDER BY user_id, app_id, workflow_id, step_no",
        )
        .all()
        .await?;

    #[derive(Debug, Deserialize)]
    struct UserPermRow {
        user_id: String,
        app_id: String,
        workflow_id: String,
        step_no: u8,
        can_operate: i64,
        can_qc: i64,
    }
    let perm_rows: Vec<UserPermRow> = perm_res.results()?;

    let mut out = Vec::with_capacity(users.len());
    for u in users {
        let permissions = perm_rows
            .iter()
            .filter(|p| p.user_id == u.id)
            .map(|p| StepPermissionGrant {
                app_id: p.app_id.clone(),
                workflow_id: p.workflow_id.clone(),
                step_no: p.step_no,
                can_operate: p.can_operate != 0,
                can_qc: p.can_qc != 0,
            })
            .collect();
        out.push(AuthUserProfile {
            id: u.id,
            email: u.email,
            full_name: u.full_name,
            avatar_url: u.avatar_url,
            role: str_to_role(&u.role)?,
            status: str_to_status(&u.status)?,
            is_simulated: u.is_simulated != 0,
            permission_version: u.permission_version,
            permissions,
        });
    }
    Ok(out)
}

async fn upsert_gmail_user(
    db: &D1Database,
    env: &Env,
    google_sub: &str,
    email: &str,
    full_name: &str,
    avatar_url: Option<&str>,
    client_source: ClientSource,
    device_id: Option<&str>,
) -> Result<AuthUserProfile> {
    let norm_email = email.trim().to_lowercase();
    let display_name = if full_name.trim().is_empty() {
        norm_email.split('@').next().unwrap_or("User").to_string()
    } else {
        full_name.trim().to_string()
    };

    let existing: Option<UserRow> = db
        .prepare(
            "SELECT id, email, full_name, avatar_url, role, status, is_simulated, permission_version
             FROM users WHERE google_sub = ?1 OR lower(email) = ?2 LIMIT 1",
        )
        .bind(&[
            JsValue::from_str(google_sub),
            JsValue::from_str(&norm_email),
        ])?
        .first(None)
        .await?;

    if let Some(u) = existing {
        db.prepare(
            "UPDATE users
             SET google_sub = COALESCE(google_sub, ?1),
                 full_name = ?2,
                 avatar_url = COALESCE(?3, avatar_url),
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?4",
        )
        .bind(&[
            JsValue::from_str(google_sub),
            JsValue::from_str(&display_name),
            opt_str_js(avatar_url),
            JsValue::from_str(&u.id),
        ])?
        .run()
        .await?;

        return load_user_profile(db, &u.id)
            .await?
            .ok_or_else(|| Error::RustError("user disappeared after update".into()));
    }

    let bootstrap_admin = env
        .var("BOOTSTRAP_ADMIN_EMAIL")
        .map(|v| v.to_string().trim().to_lowercase())
        .unwrap_or_default();
    let is_bootstrap = !bootstrap_admin.is_empty() && norm_email == bootstrap_admin;
    let role = if is_bootstrap { Role::Admin } else { Role::Viewer };
    let status = if is_bootstrap {
        UserStatus::Active
    } else {
        UserStatus::Pending
    };

    let user_id = new_id("usr")?;
    db.prepare(
        "INSERT INTO users (id, google_sub, email, full_name, avatar_url, role, status, permission_version)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)",
    )
    .bind(&[
        JsValue::from_str(&user_id),
        JsValue::from_str(google_sub),
        JsValue::from_str(&norm_email),
        JsValue::from_str(&display_name),
        opt_str_js(avatar_url),
        JsValue::from_str(role_to_str(role)),
        JsValue::from_str(status_to_str(status)),
    ])?
    .run()
    .await?;

    let profile = load_user_profile(db, &user_id)
        .await?
        .ok_or_else(|| Error::RustError("user missing after insert".into()))?;

    append_audit_log(
        db,
        None,
        None,
        "chinhuei_workflow_auth",
        &profile,
        client_source,
        device_id,
        "USER_REGISTERED",
        None,
        Some(&json!({
            "role": role_to_str(profile.role),
            "status": status_to_str(profile.status)
        })),
        Some("Gmail registration"),
    )
    .await?;

    Ok(profile)
}

pub fn issue_access_jwt_for_profile(
    env: &Env,
    profile: &AuthUserProfile,
    client_source: ClientSource,
) -> Result<(String, i64)> {
    let secret = jwt_secret(env)?;
    let now = now_unix_secs();
    let claims = JwtClaims {
        sub: profile.id.clone(),
        email: profile.email.clone(),
        name: profile.full_name.clone(),
        role: profile.role,
        status: profile.status,
        perm_ver: profile.permission_version,
        client_source,
        iat: now,
        exp: now + ACCESS_TTL_SECS,
    };
    let access_token = sign_hs256_jwt(&claims, &secret).map_err(Error::RustError)?;
    Ok((access_token, ACCESS_TTL_SECS))
}

async fn create_session_and_tokens(
    db: &D1Database,
    env: &Env,
    profile: &AuthUserProfile,
    client_source: ClientSource,
    device_id: Option<&str>,
) -> Result<AuthTokenResponse> {
    let now = now_unix_secs();
    let (access_token, expires_in) = issue_access_jwt_for_profile(env, profile, client_source)?;

    let refresh_token = format!("mnr_{}", random_hex(32)?);
    let refresh_hash = sha256_hex(&refresh_token);
    let session_id = new_id("ses")?;
    let expires_at = unix_to_iso8601(now + REFRESH_TTL_SECS);

    db.prepare(
        "INSERT INTO user_sessions (id, user_id, refresh_token_hash, client_source, device_id, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(&[
        JsValue::from_str(&session_id),
        JsValue::from_str(&profile.id),
        JsValue::from_str(&refresh_hash),
        JsValue::from_str(client_source_to_str(client_source)),
        opt_str_js(device_id),
        JsValue::from_str(&expires_at),
    ])?
    .run()
    .await?;

    append_audit_log(
        db,
        None,
        None,
        "chinhuei_workflow_auth",
        profile,
        client_source,
        device_id,
        "USER_LOGIN",
        None,
        Some(&json!({ "session_id": session_id })),
        None,
    )
    .await?;

    Ok(AuthTokenResponse {
        access_token,
        refresh_token,
        expires_in,
        user: profile.clone(),
    })
}

pub async fn handle_auth_config(env: &Env) -> Result<Response> {
    let google_client_id = env
        .var("GOOGLE_CLIENT_ID")
        .map(|v| v.to_string())
        .unwrap_or_default();
    Response::from_json(&json!({
        "schema_ver": SCHEMA_VERSION,
        "google_client_id": google_client_id,
        "dev_auth_enabled": is_dev_auth_enabled(env),
        "password_login_enabled": is_password_login_enabled(env),
        "pc_broker_pkce": true
    }))
}

pub async fn handle_google_login(mut req: Request, env: &Env) -> Result<Response> {
    let body: GoogleLoginRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    let expected_aud = env
        .var("GOOGLE_CLIENT_ID")
        .map(|v| v.to_string())
        .unwrap_or_default();
    let claims = match verify_google_id_token_jwks(&body.id_token, &expected_aud).await {
        Ok(c) => c,
        Err(e) => return json_error(401, "google_auth_failed", &e.to_string()),
    };

    let db = env.d1("DB")?;
    let profile = upsert_gmail_user(
        &db,
        env,
        &claims.sub,
        &claims.email,
        claims.name.as_deref().unwrap_or(""),
        claims.picture.as_deref(),
        body.client_source,
        body.device_id.as_deref(),
    )
    .await?;

    if profile.status == UserStatus::Suspended {
        return json_error(403, "account_suspended", "Tài khoản đã bị tạm khóa");
    }

    let tokens = create_session_and_tokens(
        &db,
        env,
        &profile,
        body.client_source,
        body.device_id.as_deref(),
    )
    .await?;
    Response::from_json(&tokens)
}

pub async fn handle_dev_login(mut req: Request, env: &Env) -> Result<Response> {
    if !is_dev_auth_enabled(env) {
        return json_error(404, "not_found", "dev auth disabled");
    }
    let body: DevLoginRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    let email = body.email.trim().to_lowercase();
    if !email.contains('@') {
        return json_error(400, "invalid_email", "email không hợp lệ");
    }

    let db = env.d1("DB")?;
    let google_sub = format!("dev:{email}");
    let profile = upsert_gmail_user(
        &db,
        env,
        &google_sub,
        &email,
        body.full_name.as_deref().unwrap_or(""),
        None,
        body.client_source,
        body.device_id.as_deref(),
    )
    .await?;

    if profile.status == UserStatus::Suspended {
        return json_error(403, "account_suspended", "Tài khoản đã bị tạm khóa");
    }

    let tokens = create_session_and_tokens(
        &db,
        env,
        &profile,
        body.client_source,
        body.device_id.as_deref(),
    )
    .await?;
    Response::from_json(&tokens)
}

pub async fn handle_password_login(mut req: Request, env: &Env) -> Result<Response> {
    if !is_password_login_enabled(env) {
        return json_error(404, "not_found", "password test login disabled");
    }
    let body: PasswordLoginRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };

    let expected_user = env
        .secret("TEST_ADMIN_USERNAME")
        .or_else(|_| env.var("TEST_ADMIN_USERNAME"))
        .map(|v| v.to_string())
        .unwrap_or_else(|_| "admin".to_string());
    let expected_pass = env
        .secret("TEST_ADMIN_PASSWORD")
        .or_else(|_| env.var("TEST_ADMIN_PASSWORD"))
        .map(|v| v.to_string())
        .unwrap_or_else(|_| "admin".to_string());

    if !verify_test_admin_credentials(
        &body.username,
        &body.password,
        expected_user.trim(),
        &expected_pass,
    ) {
        return json_error(401, "invalid_credentials", "Sai tài khoản hoặc mật khẩu");
    }

    let db = env.d1("DB")?;
    let email = "admin@chinhuei.vn";
    let google_sub = "local:admin";
    let mut profile = upsert_gmail_user(
        &db,
        env,
        google_sub,
        email,
        "ChinHuei Admin (Test)",
        None,
        body.client_source,
        body.device_id.as_deref(),
    )
    .await?;

    if profile.role != Role::Admin || profile.status != UserStatus::Active {
        db.prepare(
            "UPDATE users
             SET role = 'ADMIN', status = 'ACTIVE',
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(&profile.id)])?
        .run()
        .await?;
        profile = load_user_profile(&db, &profile.id)
            .await?
            .ok_or_else(|| Error::RustError("admin user missing after activation".into()))?;
    }

    let tokens = create_session_and_tokens(
        &db,
        env,
        &profile,
        body.client_source,
        body.device_id.as_deref(),
    )
    .await?;
    Response::from_json(&tokens)
}

pub async fn handle_pc_code_create(mut req: Request, env: &Env) -> Result<Response> {
    let body: PcCodeCreateRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    if body.code_challenge.trim().len() < 43 {
        return json_error(400, "invalid_pkce", "code_challenge PKCE S256 không hợp lệ");
    }
    match body.client_source {
        ClientSource::PcDesktop | ClientSource::SketchupPlugin | ClientSource::External => {}
        ClientSource::Web => {
            return json_error(400, "invalid_client_source", "PC code không dùng cho WEB");
        }
    }

    let expected_aud = env
        .var("GOOGLE_CLIENT_ID")
        .map(|v| v.to_string())
        .unwrap_or_default();
    let claims = match verify_google_id_token_jwks(&body.id_token, &expected_aud).await {
        Ok(c) => c,
        Err(e) => return json_error(401, "google_auth_failed", &e.to_string()),
    };

    let db = env.d1("DB")?;
    let profile = upsert_gmail_user(
        &db,
        env,
        &claims.sub,
        &claims.email,
        claims.name.as_deref().unwrap_or(""),
        claims.picture.as_deref(),
        body.client_source,
        body.device_id.as_deref(),
    )
    .await?;
    if profile.status == UserStatus::Suspended {
        return json_error(403, "account_suspended", "Tài khoản đã bị tạm khóa");
    }

    let raw_code = format!("mnc_{}", random_hex(24)?);
    let code_hash = sha256_hex(&raw_code);
    let expires_at = unix_to_iso8601(now_unix_secs() + PC_CODE_TTL_SECS);

    db.prepare(
        "INSERT INTO pc_auth_codes (code_hash, user_id, code_challenge, client_source, device_id, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(&[
        JsValue::from_str(&code_hash),
        JsValue::from_str(&profile.id),
        JsValue::from_str(&body.code_challenge),
        JsValue::from_str(client_source_to_str(body.client_source)),
        opt_str_js(body.device_id.as_deref()),
        JsValue::from_str(&expires_at),
    ])?
    .run()
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "code": raw_code,
        "expires_in": PC_CODE_TTL_SECS
    }))
}

pub async fn handle_pc_code_exchange(mut req: Request, env: &Env) -> Result<Response> {
    let body: PcCodeExchangeRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    let code_hash = sha256_hex(&body.code);
    let db = env.d1("DB")?;

    let row: Option<PcCodeRow> = db
        .prepare(
            "SELECT code_hash, user_id, code_challenge, client_source, device_id, expires_at, consumed_at
             FROM pc_auth_codes WHERE code_hash = ?1",
        )
        .bind(&[JsValue::from_str(&code_hash)])?
        .first(None)
        .await?;
    let Some(entry) = row else {
        return json_error(401, "invalid_code", "Mã đổi phiên không tồn tại");
    };
    if entry.consumed_at.is_some() {
        return json_error(401, "code_consumed", "Mã đổi phiên đã được sử dụng");
    }
    let now_iso = unix_to_iso8601(now_unix_secs());
    if entry.expires_at <= now_iso {
        return json_error(401, "code_expired", "Mã đổi phiên đã hết hạn");
    }
    if !verify_pkce_s256(&body.code_verifier, &entry.code_challenge) {
        return json_error(401, "pkce_mismatch", "PKCE code_verifier không khớp");
    }

    db.prepare(
        "UPDATE pc_auth_codes
         SET consumed_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE code_hash = ?1 AND consumed_at IS NULL",
    )
    .bind(&[JsValue::from_str(&entry.code_hash)])?
    .run()
    .await?;

    let Some(profile) = load_user_profile(&db, &entry.user_id).await? else {
        return json_error(401, "user_not_found", "Tài khoản không tồn tại");
    };
    if profile.status == UserStatus::Suspended {
        return json_error(403, "account_suspended", "Tài khoản đã bị tạm khóa");
    }

    let client_source = str_to_client_source(&entry.client_source)?;
    let tokens = create_session_and_tokens(
        &db,
        env,
        &profile,
        client_source,
        entry.device_id.as_deref(),
    )
    .await?;
    Response::from_json(&tokens)
}

pub async fn handle_refresh(mut req: Request, env: &Env) -> Result<Response> {
    let body: RefreshRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    let refresh_hash = sha256_hex(&body.refresh_token);
    let db = env.d1("DB")?;

    let row: Option<SessionRow> = db
        .prepare(
            "SELECT id, user_id, client_source, device_id, expires_at, revoked_at
             FROM user_sessions WHERE refresh_token_hash = ?1",
        )
        .bind(&[JsValue::from_str(&refresh_hash)])?
        .first(None)
        .await?;
    let Some(session) = row else {
        return json_error(401, "invalid_refresh_token", "Refresh token không hợp lệ");
    };
    if session.revoked_at.is_some() {
        return json_error(401, "refresh_token_revoked", "Phiên đăng nhập đã thu hồi");
    }
    let now_iso = unix_to_iso8601(now_unix_secs());
    if session.expires_at <= now_iso {
        return json_error(401, "refresh_token_expired", "Refresh token đã hết hạn");
    }

    db.prepare(
        "UPDATE user_sessions
         SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1",
    )
    .bind(&[JsValue::from_str(&session.id)])?
    .run()
    .await?;

    let Some(profile) = load_user_profile(&db, &session.user_id).await? else {
        return json_error(401, "user_not_found", "Tài khoản không tồn tại");
    };
    if profile.status == UserStatus::Suspended {
        return json_error(403, "account_suspended", "Tài khoản đã bị tạm khóa");
    }

    let source = body
        .client_source
        .unwrap_or(str_to_client_source(&session.client_source)?);
    let dev = body.device_id.as_deref().or(session.device_id.as_deref());
    let tokens = create_session_and_tokens(&db, env, &profile, source, dev).await?;
    Response::from_json(&tokens)
}

pub async fn handle_logout(mut req: Request, env: &Env) -> Result<Response> {
    let body: LogoutRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    let refresh_hash = sha256_hex(&body.refresh_token);
    let db = env.d1("DB")?;

    db.prepare(
        "UPDATE user_sessions
         SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE refresh_token_hash = ?1 AND revoked_at IS NULL",
    )
    .bind(&[JsValue::from_str(&refresh_hash)])?
    .run()
    .await?;

    Response::from_json(&json!({ "ok": true }))
}

#[cfg(test)]
mod tests {
    use super::verify_test_admin_credentials;

    #[test]
    fn test_admin_credentials_verification() {
        assert!(verify_test_admin_credentials("admin", "admin", "admin", "admin"));
        assert!(verify_test_admin_credentials(" admin ", "admin", "admin", "admin"));
        assert!(!verify_test_admin_credentials("admin", "wrong", "admin", "admin"));
        assert!(!verify_test_admin_credentials("other", "admin", "admin", "admin"));
        assert!(!verify_test_admin_credentials("", "", "", ""));
    }
}
