use mn_sql_protocol::auth::{
    AdminSetPermissionsRequest, AdminUpdateUserRequest, AuthUserProfile,
    CreateSimulatedUserRequest, ImpersonateRequest, JwtClaims,
};
use mn_sql_protocol::roles::{
    can_operate_step, can_qc_step, ClientSource, Role, StepPermissionGrant, UserStatus,
};
use mn_sql_protocol::workflow::{CHINHUEI_APP_ID_WEB, CHINHUEI_DEFAULT_WORKFLOW_ID};
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::JsValue;
use worker::d1::D1Database;
use worker::*;

use crate::auth::{
    append_audit_log, issue_access_jwt_for_profile, json_error, jwt_secret,
    load_all_user_profiles, load_user_profile, role_to_str, status_to_str,
};
use crate::crypto::{new_id, now_unix_secs, verify_hs256_jwt};
use crate::sync_hub::emit_sync_event;

pub struct AuthContext {
    pub claims: JwtClaims,
    pub profile: AuthUserProfile,
}

pub async fn authenticate_request(
    req: &Request,
    env: &Env,
) -> std::result::Result<AuthContext, Response> {
    let header = match req.headers().get("Authorization") {
        Ok(Some(h)) => h,
        _ => {
            return Err(
                json_error(401, "missing_token", "Thiếu Authorization Bearer token").unwrap(),
            )
        }
    };
    let token = match header.strip_prefix("Bearer ") {
        Some(t) if !t.trim().is_empty() => t.trim(),
        _ => {
            return Err(json_error(401, "invalid_auth_header", "Header phải dạng Bearer").unwrap())
        }
    };

    let secret = match jwt_secret(env) {
        Ok(s) => s,
        Err(e) => return Err(json_error(500, "server_config_error", &e.to_string()).unwrap()),
    };

    let claims = match verify_hs256_jwt(token, &secret, now_unix_secs()) {
        Ok(c) => c,
        Err(msg) => return Err(json_error(401, "invalid_token", &msg).unwrap()),
    };

    let db = match env.d1("DB") {
        Ok(d) => d,
        Err(e) => return Err(json_error(500, "db_error", &e.to_string()).unwrap()),
    };

    let profile = match load_user_profile(&db, &claims.sub).await {
        Ok(Some(p)) => p,
        Ok(None) => return Err(json_error(401, "user_not_found", "Tài khoản không tồn tại").unwrap()),
        Err(e) => return Err(json_error(500, "db_error", &e.to_string()).unwrap()),
    };

    Ok(AuthContext { claims, profile })
}

pub fn require_active(auth: &AuthContext) -> std::result::Result<(), Response> {
    match auth.profile.status {
        UserStatus::Active => Ok(()),
        UserStatus::Pending => Err(json_error(
            403,
            "account_pending",
            "Tài khoản đang chờ Admin duyệt và cấp quyền",
        )
        .unwrap()),
        UserStatus::Suspended => {
            Err(json_error(403, "account_suspended", "Tài khoản đã bị tạm khóa").unwrap())
        }
    }
}

pub fn require_admin(auth: &AuthContext) -> std::result::Result<(), Response> {
    require_active(auth)?;
    if auth.profile.role != Role::Admin {
        return Err(json_error(403, "admin_required", "Chỉ ADMIN mới có quyền thao tác").unwrap());
    }
    Ok(())
}

pub async fn handle_auth_me(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    Response::from_json(&json!({
        "ok": true,
        "token_perm_ver": auth.claims.perm_ver,
        "client_source": auth.claims.client_source,
        "user": auth.profile
    }))
}

pub async fn handle_admin_list_users(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_admin(&auth) {
        return Ok(resp);
    }

    let db = env.d1("DB")?;
    let users = load_all_user_profiles(&db).await?;
    Response::from_json(&json!({
        "ok": true,
        "users": users
    }))
}

pub async fn handle_admin_update_user(
    mut req: Request,
    env: &Env,
    target_user_id: &str,
) -> Result<Response> {
    let auth = match authenticate_request(&req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_admin(&auth) {
        return Ok(resp);
    }

    let body: AdminUpdateUserRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    if body.role.is_none() && body.status.is_none() {
        return json_error(400, "bad_request", "Cần truyền role hoặc status");
    }

    let db = env.d1("DB")?;
    let Some(before) = load_user_profile(&db, target_user_id).await? else {
        return json_error(404, "user_not_found", "Không tìm thấy người dùng");
    };

    let new_role = body.role.unwrap_or(before.role);
    let new_status = body.status.unwrap_or(before.status);

    db.prepare(
        "UPDATE users
         SET role = ?1,
             status = ?2,
             permission_version = permission_version + 1,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?3",
    )
    .bind(&[
        JsValue::from_str(role_to_str(new_role)),
        JsValue::from_str(status_to_str(new_status)),
        JsValue::from_str(target_user_id),
    ])?
    .run()
    .await?;

    let after = load_user_profile(&db, target_user_id)
        .await?
        .ok_or_else(|| Error::RustError("user missing after update".into()))?;

    append_audit_log(
        &db,
        None,
        None,
        "chinhuei_workflow_admin",
        &auth.profile,
        auth.claims.client_source,
        None,
        "ADMIN_UPDATE_USER",
        Some(&json!({
            "target_user_id": before.id,
            "role": role_to_str(before.role),
            "status": status_to_str(before.status),
            "permission_version": before.permission_version
        })),
        Some(&json!({
            "target_user_id": after.id,
            "role": role_to_str(after.role),
            "status": status_to_str(after.status),
            "permission_version": after.permission_version
        })),
        None,
    )
    .await?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        "*",
        "PERMISSION_UPDATED",
        "user",
        &after.id,
        after.permission_version,
        &auth.profile,
        auth.claims.client_source,
        json!({
            "user_id": after.id,
            "role": after.role,
            "status": after.status,
            "permission_version": after.permission_version
        }),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "seq": seq,
        "delivered_ws": delivered_ws,
        "user": after
    }))
}

pub async fn handle_admin_set_permissions(
    mut req: Request,
    env: &Env,
    target_user_id: &str,
) -> Result<Response> {
    let auth = match authenticate_request(&req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_admin(&auth) {
        return Ok(resp);
    }

    let body: AdminSetPermissionsRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };

    for p in &body.permissions {
        if !(1..=20).contains(&p.step_no) {
            return json_error(
                400,
                "invalid_step_no",
                &format!("step_no {} phải nằm trong 1..=20", p.step_no),
            );
        }
        if p.app_id.trim().is_empty() || p.workflow_id.trim().is_empty() {
            return json_error(400, "bad_request", "app_id và workflow_id không được rỗng");
        }
    }

    let db = env.d1("DB")?;
    let Some(before) = load_user_profile(&db, target_user_id).await? else {
        return json_error(404, "user_not_found", "Không tìm thấy người dùng");
    };

    let mut stmts = Vec::with_capacity(body.permissions.len() + 2);
    stmts.push(
        db.prepare("DELETE FROM user_step_permissions WHERE user_id = ?1")
            .bind(&[JsValue::from_str(target_user_id)])?,
    );

    for p in &body.permissions {
        let perm_id = new_id("prm")?;
        stmts.push(
            db.prepare(
                "INSERT INTO user_step_permissions (
                    id, user_id, app_id, workflow_id, step_no, can_operate, can_qc, granted_by
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )
            .bind(&[
                JsValue::from_str(&perm_id),
                JsValue::from_str(target_user_id),
                JsValue::from_str(p.app_id.trim()),
                JsValue::from_str(p.workflow_id.trim()),
                JsValue::from_f64(p.step_no as f64),
                JsValue::from_f64(if p.can_operate { 1.0 } else { 0.0 }),
                JsValue::from_f64(if p.can_qc { 1.0 } else { 0.0 }),
                JsValue::from_str(&auth.profile.id),
            ])?,
        );
    }

    stmts.push(
        db.prepare(
            "UPDATE users
             SET permission_version = permission_version + 1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(target_user_id)])?,
    );

    db.batch(stmts).await?;

    let after = load_user_profile(&db, target_user_id)
        .await?
        .ok_or_else(|| Error::RustError("user missing after permission update".into()))?;

    append_audit_log(
        &db,
        None,
        None,
        "chinhuei_workflow_admin",
        &auth.profile,
        auth.claims.client_source,
        None,
        "ADMIN_SET_PERMISSIONS",
        Some(&json!({
            "target_user_id": before.id,
            "permissions": before.permissions
        })),
        Some(&json!({
            "target_user_id": after.id,
            "permissions": after.permissions,
            "permission_version": after.permission_version
        })),
        None,
    )
    .await?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        "*",
        "PERMISSION_UPDATED",
        "user",
        &after.id,
        after.permission_version,
        &auth.profile,
        auth.claims.client_source,
        json!({
            "user_id": after.id,
            "role": after.role,
            "status": after.status,
            "permission_version": after.permission_version,
            "permissions": after.permissions
        }),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "seq": seq,
        "delivered_ws": delivered_ws,
        "user": after
    }))
}

pub async fn handle_rbac_check(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }

    let url = req.url()?;
    let mut app_id = CHINHUEI_APP_ID_WEB.to_string();
    let mut workflow_id = CHINHUEI_DEFAULT_WORKFLOW_ID.to_string();
    let mut step_no: u8 = 0;
    let mut mode = "operate".to_string();

    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "app_id" => app_id = v.into_owned(),
            "workflow_id" => workflow_id = v.into_owned(),
            "step_no" => step_no = v.parse::<u8>().unwrap_or(0),
            "mode" => mode = v.into_owned(),
            _ => {}
        }
    }

    if !(1..=20).contains(&step_no) {
        return json_error(400, "invalid_step_no", "step_no phải nằm trong 1..=20");
    }

    let allowed = match mode.as_str() {
        "operate" => can_operate_step(
            auth.profile.role,
            auth.profile.status,
            &auth.profile.permissions,
            &app_id,
            &workflow_id,
            step_no,
        ),
        "qc" => can_qc_step(
            auth.profile.role,
            auth.profile.status,
            &auth.profile.permissions,
            &app_id,
            &workflow_id,
            step_no,
        ),
        _ => return json_error(400, "invalid_mode", "mode phải là operate hoặc qc"),
    };

    if allowed {
        Response::from_json(&json!({
            "ok": true,
            "allowed": true,
            "app_id": app_id,
            "workflow_id": workflow_id,
            "step_no": step_no,
            "mode": mode,
            "permission_version": auth.profile.permission_version
        }))
    } else {
        Response::from_json(&json!({
            "ok": false,
            "allowed": false,
            "error": "forbidden_step_permission",
            "app_id": app_id,
            "workflow_id": workflow_id,
            "step_no": step_no,
            "mode": mode
        }))
        .map(|r| r.with_status(403))
    }
}

pub fn with_cors(mut resp: Response) -> Result<Response> {
    let headers = resp.headers_mut();
    headers.set("Access-Control-Allow-Origin", "*")?;
    headers.set(
        "Access-Control-Allow-Methods",
        "GET, POST, PUT, PATCH, DELETE, OPTIONS",
    )?;
    headers.set(
        "Access-Control-Allow-Headers",
        "Content-Type, Authorization",
    )?;
    Ok(resp)
}

pub fn cors_preflight() -> Result<Response> {
    let resp = Response::empty()?.with_status(204);
    with_cors(resp)
}

#[derive(Debug, Deserialize)]
struct ExistingSimRow {
    id: String,
}

async fn insert_sim_user_with_perms(
    db: &D1Database,
    granted_by_id: &str,
    email: &str,
    full_name: &str,
    role: Role,
    perms: &[StepPermissionGrant],
) -> Result<(String, bool)> {
    let norm_email = email.trim().to_lowercase();
    let existing: Option<ExistingSimRow> = db
        .prepare("SELECT id FROM users WHERE lower(email) = ?1 LIMIT 1")
        .bind(&[JsValue::from_str(&norm_email)])?
        .first(None)
        .await?;
    if let Some(ex) = existing {
        return Ok((ex.id, false));
    }

    let uid = new_id("usr")?;
    let google_sub = format!("sim:{norm_email}");
    let mut stmts = Vec::with_capacity(perms.len() + 1);
    stmts.push(
        db.prepare(
            "INSERT INTO users (
                id, google_sub, email, full_name, role, status, is_simulated, permission_version
            ) VALUES (?1, ?2, ?3, ?4, ?5, 'ACTIVE', 1, 1)",
        )
        .bind(&[
            JsValue::from_str(&uid),
            JsValue::from_str(&google_sub),
            JsValue::from_str(&norm_email),
            JsValue::from_str(full_name.trim()),
            JsValue::from_str(role_to_str(role)),
        ])?,
    );

    for p in perms {
        let pid = new_id("prm")?;
        stmts.push(
            db.prepare(
                "INSERT INTO user_step_permissions (
                    id, user_id, app_id, workflow_id, step_no, can_operate, can_qc, granted_by
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )
            .bind(&[
                JsValue::from_str(&pid),
                JsValue::from_str(&uid),
                JsValue::from_str(p.app_id.trim()),
                JsValue::from_str(p.workflow_id.trim()),
                JsValue::from_f64(p.step_no as f64),
                JsValue::from_f64(if p.can_operate { 1.0 } else { 0.0 }),
                JsValue::from_f64(if p.can_qc { 1.0 } else { 0.0 }),
                JsValue::from_str(granted_by_id),
            ])?,
        );
    }

    db.batch(stmts).await?;
    Ok((uid, true))
}

fn sim_grants(steps: &[u8], can_operate: bool, can_qc: bool) -> Vec<StepPermissionGrant> {
    steps
        .iter()
        .map(|&step_no| StepPermissionGrant {
            app_id: "*".into(),
            workflow_id: "*".into(),
            step_no,
            can_operate,
            can_qc,
        })
        .collect()
}

pub async fn handle_seed_simulated_users(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_admin(&auth) {
        return Ok(resp);
    }

    let db = env.d1("DB")?;
    let all_steps: Vec<u8> = (1..=20).collect();
    let presets = [
        (
            "nv.cat@sim.chinhuei.local",
            "Nguyễn Văn Cắt (Mô phỏng)",
            Role::Operator,
            sim_grants(&[1, 2, 3], true, false),
        ),
        (
            "nv.giacong@sim.chinhuei.local",
            "Trần Văn Gia Công (Mô phỏng)",
            Role::Operator,
            sim_grants(&[3, 4, 5], true, false),
        ),
        (
            "nv.laprap@sim.chinhuei.local",
            "Lê Văn Lắp Ráp (Mô phỏng)",
            Role::Operator,
            sim_grants(&[5, 6, 7, 8, 9, 10], true, false),
        ),
        (
            "nv.qc@sim.chinhuei.local",
            "Phạm Thị QC (Mô phỏng)",
            Role::Qc,
            sim_grants(&all_steps, false, true),
        ),
    ];

    let mut created_count = 0usize;
    for (email, name, role, perms) in &presets {
        let (_, created) =
            insert_sim_user_with_perms(&db, &auth.profile.id, email, name, *role, perms).await?;
        if created {
            created_count += 1;
        }
    }

    append_audit_log(
        &db,
        None,
        None,
        "chinhuei_workflow_admin",
        &auth.profile,
        auth.claims.client_source,
        None,
        "SIM_USERS_SEEDED",
        None,
        Some(&json!({ "created_count": created_count })),
        Some("Seed 4 simulated staff for testing"),
    )
    .await?;

    let users = load_all_user_profiles(&db).await?;
    Response::from_json(&json!({
        "ok": true,
        "created_count": created_count,
        "users": users
    }))
}

pub async fn handle_create_simulated_user(mut req: Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(&req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_admin(&auth) {
        return Ok(resp);
    }

    let body: CreateSimulatedUserRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    let full_name = body.full_name.trim();
    if full_name.is_empty() {
        return json_error(400, "bad_request", "Họ tên nhân viên mô phỏng không được rỗng");
    }

    let email = match body.email.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(e) => e.to_lowercase(),
        None => {
            let suffix = new_id("sim")?;
            format!("{suffix}@sim.chinhuei.local")
        }
    };

    let default_perms = match body.role {
        Role::Qc => sim_grants(&(1..=20).collect::<Vec<u8>>(), false, true),
        Role::Operator | Role::Manager => sim_grants(&(1..=20).collect::<Vec<u8>>(), true, false),
        _ => Vec::new(),
    };
    let perms = body.permissions.unwrap_or(default_perms);
    for p in &perms {
        if !(1..=20).contains(&p.step_no) {
            return json_error(400, "invalid_step_no", "step_no phải trong 1..=20");
        }
    }

    let db = env.d1("DB")?;
    let (uid, created) =
        insert_sim_user_with_perms(&db, &auth.profile.id, &email, full_name, body.role, &perms)
            .await?;
    if !created {
        return json_error(409, "duplicate_email", "Email mô phỏng đã tồn tại");
    }

    let profile = load_user_profile(&db, &uid)
        .await?
        .ok_or_else(|| Error::RustError("sim user missing after insert".into()))?;

    append_audit_log(
        &db,
        None,
        None,
        "chinhuei_workflow_admin",
        &auth.profile,
        auth.claims.client_source,
        None,
        "SIM_USER_CREATED",
        None,
        Some(&json!({ "id": profile.id, "email": profile.email, "role": profile.role })),
        None,
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "user": profile
    }))
    .map(|r| r.with_status(201))
}

async fn delete_user_fk_safe(db: &D1Database, uid: &str) -> Result<()> {
    db.batch(vec![
        db.prepare("UPDATE work_items SET created_by = NULL WHERE created_by = ?1")
            .bind(&[JsValue::from_str(uid)])?,
        db.prepare("UPDATE work_item_steps SET last_operator_id = NULL WHERE last_operator_id = ?1")
            .bind(&[JsValue::from_str(uid)])?,
        db.prepare("UPDATE user_step_permissions SET granted_by = NULL WHERE granted_by = ?1")
            .bind(&[JsValue::from_str(uid)])?,
        db.prepare("DELETE FROM qc_records WHERE inspector_id = ?1")
            .bind(&[JsValue::from_str(uid)])?,
        db.prepare("DELETE FROM user_sessions WHERE user_id = ?1")
            .bind(&[JsValue::from_str(uid)])?,
        db.prepare("DELETE FROM user_step_permissions WHERE user_id = ?1")
            .bind(&[JsValue::from_str(uid)])?,
        db.prepare("DELETE FROM users WHERE id = ?1")
            .bind(&[JsValue::from_str(uid)])?,
    ])
    .await?;
    Ok(())
}

pub async fn handle_delete_simulated_user(
    req: &Request,
    env: &Env,
    target_user_id: &str,
) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_admin(&auth) {
        return Ok(resp);
    }

    let db = env.d1("DB")?;
    let Some(target) = load_user_profile(&db, target_user_id).await? else {
        return json_error(404, "user_not_found", "Không tìm thấy tài khoản");
    };
    if !target.is_simulated {
        return json_error(
            403,
            "cannot_delete_real_user",
            "Không được xóa tài khoản Gmail thật qua route mô phỏng",
        );
    }

    delete_user_fk_safe(&db, target_user_id).await?;

    append_audit_log(
        &db,
        None,
        None,
        "chinhuei_workflow_admin",
        &auth.profile,
        auth.claims.client_source,
        None,
        "SIM_USER_DELETED",
        Some(&json!({ "id": target.id, "email": target.email })),
        None,
        None,
    )
    .await?;

    Response::from_json(&json!({ "ok": true, "deleted_id": target_user_id }))
}

pub async fn handle_delete_all_simulated_users(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_admin(&auth) {
        return Ok(resp);
    }

    let db = env.d1("DB")?;
    let rows: Vec<ExistingSimRow> = db
        .prepare("SELECT id FROM users WHERE is_simulated = 1")
        .all()
        .await?
        .results()?;
    let deleted_count = rows.len();
    for r in rows {
        delete_user_fk_safe(&db, &r.id).await?;
    }

    append_audit_log(
        &db,
        None,
        None,
        "chinhuei_workflow_admin",
        &auth.profile,
        auth.claims.client_source,
        None,
        "SIM_USERS_CLEARED",
        Some(&json!({ "deleted_count": deleted_count })),
        None,
        None,
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "deleted_count": deleted_count
    }))
}

pub async fn handle_admin_delete_user(
    req: &Request,
    env: &Env,
    target_user_id: &str,
) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_admin(&auth) {
        return Ok(resp);
    }
    if target_user_id == auth.profile.id {
        return json_error(
            400,
            "cannot_delete_self",
            "Không thể tự xóa tài khoản Admin đang đăng nhập",
        );
    }

    let db = env.d1("DB")?;
    let Some(target) = load_user_profile(&db, target_user_id).await? else {
        return json_error(404, "user_not_found", "Không tìm thấy tài khoản");
    };

    delete_user_fk_safe(&db, target_user_id).await?;

    append_audit_log(
        &db,
        None,
        None,
        "chinhuei_workflow_admin",
        &auth.profile,
        auth.claims.client_source,
        None,
        "USER_DELETED",
        Some(&json!({ "id": target.id, "email": target.email, "role": target.role })),
        None,
        None,
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "deleted_id": target_user_id
    }))
}

pub async fn handle_impersonate_simulated_user(mut req: Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(&req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_admin(&auth) {
        return Ok(resp);
    }

    let body: ImpersonateRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };

    let db = env.d1("DB")?;
    let Some(target) = load_user_profile(&db, body.user_id.trim()).await? else {
        return json_error(404, "user_not_found", "Không tìm thấy nhân viên mô phỏng");
    };
    if !target.is_simulated {
        return json_error(
            403,
            "only_simulated_allowed",
            "Bảo mật: Chỉ được đóng vai tài khoản mô phỏng (is_simulated = true)",
        );
    }
    if target.status != UserStatus::Active {
        return json_error(403, "account_not_active", "Tài khoản mô phỏng đang bị khóa");
    }

    let (access_token, expires_in) =
        issue_access_jwt_for_profile(env, &target, auth.claims.client_source)?;

    append_audit_log(
        &db,
        None,
        None,
        "chinhuei_workflow_admin",
        &auth.profile,
        auth.claims.client_source,
        None,
        "ADMIN_IMPERSONATE_SIM_USER",
        None,
        Some(&json!({ "target_id": target.id, "target_email": target.email })),
        Some("Admin switched to simulated operator"),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "access_token": access_token,
        "expires_in": expires_in,
        "user": target
    }))
}

#[allow(dead_code)]
fn _keep_client_source_used(_: ClientSource) {}
