mod auth;
mod crypto;
mod rbac;
mod sync_hub;
mod workflow_api;

use mn_sql_protocol::workflow::{CHINHUEI_COMPOSITE_7_STEPS, CHINHUEI_DEFAULT_WORKFLOW_ID};
use mn_sql_protocol::SCHEMA_VERSION;
use serde::Deserialize;
use serde_json::json;
use worker::*;

pub use sync_hub::ChinHueiSyncHubDO;

use crate::auth::{
    handle_auth_config, handle_dev_login, handle_google_login, handle_logout,
    handle_password_login, handle_pc_code_create, handle_pc_code_exchange, handle_refresh,
    json_error,
};
use crate::rbac::{
    cors_preflight, handle_admin_delete_user, handle_admin_list_users,
    handle_admin_set_permissions, handle_admin_update_user, handle_auth_me,
    handle_create_simulated_user, handle_delete_all_simulated_users, handle_delete_simulated_user,
    handle_impersonate_simulated_user, handle_rbac_check, handle_seed_simulated_users, with_cors,
};
use crate::sync_hub::{handle_sync_delta, handle_sync_status, handle_sync_ws};
use crate::workflow_api::{
    handle_create_work_item, handle_create_workflow, handle_delete_all_work_items,
    handle_delete_audit_log, handle_delete_audit_logs, handle_delete_qc_record,
    handle_delete_work_item, handle_delete_work_item_qc_records, handle_delete_workflow,
    handle_get_work_item, handle_list_audit_logs, handle_list_work_items, handle_list_workflows,
    handle_qr_checkin, handle_step_action, handle_update_workflow,
};

#[derive(Debug, Deserialize)]
struct CountRow {
    cnt: i64,
}

const MOUNT_PREFIX: &str = "/CH_Workflow";

fn strip_mount_prefix(path: &str) -> (bool, String) {
    if let Some(rest) = path.strip_prefix(MOUNT_PREFIX) {
        if rest.is_empty() || rest == "/" {
            return (true, "/".to_string());
        }
        if rest.starts_with('/') {
            return (true, rest.to_string());
        }
    }
    (false, path.to_string())
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let url = req.url()?;
    let raw_path = url.path().to_string();
    let method = req.method();

    if raw_path == MOUNT_PREFIX && method == Method::Get {
        let target = match url.query() {
            Some(q) if !q.is_empty() => format!("{MOUNT_PREFIX}/?{q}"),
            _ => format!("{MOUNT_PREFIX}/"),
        };
        let headers = Headers::new();
        headers.set("Location", &target)?;
        return Ok(Response::empty()?.with_status(302).with_headers(headers));
    }

    let (stripped, path) = strip_mount_prefix(&raw_path);

    if path == "/api/v1/sync/ws" && method == Method::Get {
        return handle_sync_ws(req, &env).await;
    }

    if path.starts_with("/api/") {
        if method == Method::Options {
            return cors_preflight();
        }
        let resp = dispatch_api(req, &env, method, &path).await?;
        return with_cors(resp);
    }

    if let Ok(assets) = env.assets("ASSETS") {
        if stripped {
            let port_part = url.port().map(|p| format!(":{p}")).unwrap_or_default();
            let host = url.host_str().unwrap_or("localhost");
            let query_part = url
                .query()
                .filter(|q| !q.is_empty())
                .map(|q| format!("?{q}"))
                .unwrap_or_default();
            let rewritten = format!("{}://{}{}{}{}", url.scheme(), host, port_part, path, query_part);
            return assets.fetch(&rewritten, None).await;
        }
        return assets.fetch_request(req).await;
    }

    json_error(404, "not_found", "route not found")
}

async fn dispatch_api(req: Request, env: &Env, method: Method, path: &str) -> Result<Response> {
    match (method.clone(), path) {
        (Method::Get, "/api/v1/health") => {
            let db = env.d1("DB")?;
            let row: Option<CountRow> = db
                .prepare("SELECT COUNT(*) AS cnt FROM workflow_template_steps WHERE workflow_id = 'chinhuei_composite_7_steps'")
                .first(None)
                .await?;
            let cnt = row.map(|r| r.cnt).unwrap_or(0);
            Response::from_json(&json!({
                "ok": true,
                "service": "chinhuei-workflow-api",
                "schema_ver": SCHEMA_VERSION,
                "default_steps_count": cnt
            }))
        }
        (Method::Get, "/api/v1/workflow/standard") => Response::from_json(&json!({
            "schema_ver": SCHEMA_VERSION,
            "workflow_id": CHINHUEI_DEFAULT_WORKFLOW_ID,
            "steps": CHINHUEI_COMPOSITE_7_STEPS
        })),
        (Method::Get, "/api/v1/auth/config") => handle_auth_config(env).await,
        (Method::Post, "/api/v1/auth/google") => handle_google_login(req, env).await,
        (Method::Post, "/api/v1/auth/dev-login") => handle_dev_login(req, env).await,
        (Method::Post, "/api/v1/auth/password-login") => handle_password_login(req, env).await,
        (Method::Post, "/api/v1/auth/pc/code") => handle_pc_code_create(req, env).await,
        (Method::Post, "/api/v1/auth/pc/exchange") => handle_pc_code_exchange(req, env).await,
        (Method::Post, "/api/v1/auth/refresh") => handle_refresh(req, env).await,
        (Method::Post, "/api/v1/auth/logout") => handle_logout(req, env).await,
        (Method::Get, "/api/v1/auth/me") => handle_auth_me(&req, env).await,
        (Method::Get, "/api/v1/admin/users") => handle_admin_list_users(&req, env).await,
        (Method::Post, "/api/v1/admin/simulated-users/seed") => {
            handle_seed_simulated_users(&req, env).await
        }
        (Method::Post, "/api/v1/admin/simulated-users") => {
            handle_create_simulated_user(req, env).await
        }
        (Method::Post, "/api/v1/admin/impersonate") => {
            handle_impersonate_simulated_user(req, env).await
        }
        (Method::Get, "/api/v1/rbac/check") => handle_rbac_check(&req, env).await,
        (Method::Get, "/api/v1/sync/delta") => handle_sync_delta(&req, env).await,
        (Method::Get, "/api/v1/sync/status") => handle_sync_status(&req, env).await,
        (Method::Get, "/api/v1/workflows") => handle_list_workflows(&req, env).await,
        (Method::Post, "/api/v1/workflows") => handle_create_workflow(req, env).await,
        (Method::Post, "/api/v1/qr/checkin") => handle_qr_checkin(req, env).await,
        (Method::Post, "/api/v1/work-items") => handle_create_work_item(req, env).await,
        (Method::Get, "/api/v1/work-items") => handle_list_work_items(&req, env).await,
        (Method::Delete, "/api/v1/work-items") => handle_delete_all_work_items(&req, env).await,
        (Method::Get, "/api/v1/audit-logs") => handle_list_audit_logs(&req, env).await,
        (Method::Delete, "/api/v1/audit-logs") => handle_delete_audit_logs(&req, env).await,
        (Method::Delete, "/api/v1/admin/simulated-users") => {
            handle_delete_all_simulated_users(&req, env).await
        }
        (Method::Delete, p) if p.starts_with("/api/v1/admin/simulated-users/") => {
            let uid = p.trim_start_matches("/api/v1/admin/simulated-users/");
            if uid.is_empty() || uid.contains('/') {
                return json_error(404, "not_found", "sim user route not found");
            }
            handle_delete_simulated_user(&req, env, uid).await
        }
        (Method::Delete, p) if p.starts_with("/api/v1/admin/users/") => {
            let uid = p.trim_start_matches("/api/v1/admin/users/");
            if uid.is_empty() || uid.contains('/') {
                return json_error(404, "not_found", "user route not found");
            }
            handle_admin_delete_user(&req, env, uid).await
        }
        (Method::Put, p) if p.starts_with("/api/v1/workflows/") => {
            let wf_id = p.trim_start_matches("/api/v1/workflows/");
            if wf_id.is_empty() || wf_id.contains('/') {
                return json_error(404, "not_found", "workflow route not found");
            }
            handle_update_workflow(req, env, wf_id).await
        }
        (Method::Delete, p) if p.starts_with("/api/v1/workflows/") => {
            let wf_id = p.trim_start_matches("/api/v1/workflows/");
            if wf_id.is_empty() || wf_id.contains('/') {
                return json_error(404, "not_found", "workflow route not found");
            }
            handle_delete_workflow(&req, env, wf_id).await
        }
        (Method::Patch, p) if p.starts_with("/api/v1/admin/users/") => {
            let uid = p.trim_start_matches("/api/v1/admin/users/");
            if uid.is_empty() || uid.contains('/') {
                return json_error(404, "not_found", "user route not found");
            }
            handle_admin_update_user(req, env, uid).await
        }
        (Method::Put, p)
            if p.starts_with("/api/v1/admin/users/") && p.ends_with("/permissions") =>
        {
            let inner = p
                .trim_start_matches("/api/v1/admin/users/")
                .trim_end_matches("/permissions");
            if inner.is_empty() || inner.contains('/') {
                return json_error(404, "not_found", "permissions route not found");
            }
            handle_admin_set_permissions(req, env, inner).await
        }
        (Method::Get, p) if p.starts_with("/api/v1/work-items/") => {
            let id = p.trim_start_matches("/api/v1/work-items/");
            if id.is_empty() || id.contains('/') {
                return json_error(404, "not_found", "work_item route not found");
            }
            handle_get_work_item(&req, env, id).await
        }
        (Method::Delete, p) if p.starts_with("/api/v1/work-items/") && p.ends_with("/qc-records") => {
            let id = p
                .trim_start_matches("/api/v1/work-items/")
                .trim_end_matches("/qc-records");
            if id.is_empty() || id.contains('/') {
                return json_error(404, "not_found", "work_item qc route not found");
            }
            handle_delete_work_item_qc_records(&req, env, id).await
        }
        (Method::Delete, p) if p.starts_with("/api/v1/work-items/") => {
            let id = p.trim_start_matches("/api/v1/work-items/");
            if id.is_empty() || id.contains('/') {
                return json_error(404, "not_found", "work_item route not found");
            }
            handle_delete_work_item(&req, env, id).await
        }
        (Method::Delete, p) if p.starts_with("/api/v1/qc-records/") => {
            let id = p.trim_start_matches("/api/v1/qc-records/");
            if id.is_empty() || id.contains('/') {
                return json_error(404, "not_found", "qc_record route not found");
            }
            handle_delete_qc_record(&req, env, id).await
        }
        (Method::Delete, p) if p.starts_with("/api/v1/audit-logs/") => {
            let id = p.trim_start_matches("/api/v1/audit-logs/");
            if id.is_empty() || id.contains('/') {
                return json_error(404, "not_found", "audit_log route not found");
            }
            handle_delete_audit_log(&req, env, id).await
        }
        (Method::Post, p) if p.starts_with("/api/v1/work-items/") && p.ends_with("/action") => {
            let rest = p
                .trim_start_matches("/api/v1/work-items/")
                .trim_end_matches("/action");
            let parts: Vec<&str> = rest.split('/').collect();
            if parts.len() != 3 || parts[1] != "steps" || parts[0].is_empty() {
                return json_error(404, "not_found", "step action route not found");
            }
            let Ok(step_no) = parts[2].parse::<u8>() else {
                return json_error(400, "invalid_step_no", "step_no không hợp lệ");
            };
            handle_step_action(req, env, parts[0], step_no).await
        }
        _ => json_error(404, "not_found", "api route not found"),
    }
}

#[cfg(test)]
mod tests {
    use super::strip_mount_prefix;

    #[test]
    fn subpath_prefix_strips_cleanly() {
        assert_eq!(strip_mount_prefix("/CH_Workflow/"), (true, "/".to_string()));
        assert_eq!(
            strip_mount_prefix("/CH_Workflow/styles.css"),
            (true, "/styles.css".to_string())
        );
        assert_eq!(
            strip_mount_prefix("/CH_Workflow/api/v1/health"),
            (true, "/api/v1/health".to_string())
        );
        assert_eq!(
            strip_mount_prefix("/api/v1/health"),
            (false, "/api/v1/health".to_string())
        );
    }
}
