use mn_sql_protocol::error::ProtocolError;
use mn_sql_protocol::roles::{can_operate_step, can_qc_step, Role};
use mn_sql_protocol::workflow::{
    apply_step_transition, AuditLogView, CHINHUEI_APP_ID_WEB, CHINHUEI_DEFAULT_WORKFLOW_ID,
    CreateWorkItemRequest, QcRecordView, QcResult, QrCheckinMode, QrCheckinRequest,
    SaveWorkflowTemplateRequest, StepAction, StepActionRequest, StepStatus, WorkItemDetailResponse,
    WorkItemStatus, WorkItemStepView, WorkItemSummary, WorkflowTemplateStepView,
    WorkflowTemplateView,
};
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::JsValue;
use worker::d1::D1Database;
use worker::*;

use crate::auth::{
    append_audit_log, client_source_to_str, json_error, opt_str_js, str_to_client_source,
};
use crate::crypto::new_id;
use crate::rbac::{authenticate_request, require_active, AuthContext};
use crate::sync_hub::{emit_sync_event, latest_seq};

#[derive(Debug, Deserialize)]
struct AppRow {
    #[allow(dead_code)]
    app_id: String,
    is_active: i64,
}

#[derive(Debug, Deserialize)]
struct TemplateStepRow {
    step_no: u8,
    code: String,
    title: String,
    requires_qc: i64,
}

#[derive(Debug, Deserialize)]
struct WorkItemDbRow {
    id: String,
    code: String,
    title: String,
    app_id: String,
    workflow_id: String,
    external_ref: Option<String>,
    metadata_json: String,
    current_step: u8,
    status: String,
    version: i64,
    qr_token: Option<String>,
    created_by: Option<String>,
    created_at: String,
    updated_at: String,
}

#[derive(Debug, Deserialize)]
struct WorkItemStepDbRow {
    id: String,
    work_item_id: String,
    step_no: u8,
    code: String,
    title: String,
    requires_qc: i64,
    status: String,
    attempt_no: i64,
    last_operator_id: Option<String>,
    last_operator_email: Option<String>,
    last_qc_result: Option<String>,
    last_qc_note: Option<String>,
    version: i64,
    qr_token: Option<String>,
    started_at: Option<String>,
    completed_at: Option<String>,
    updated_at: String,
}

#[derive(Debug, Deserialize)]
struct QcRecordDbRow {
    id: String,
    work_item_id: String,
    work_item_step_id: String,
    step_no: u8,
    attempt_no: i64,
    result: String,
    defect_code: Option<String>,
    note: String,
    inspector_id: String,
    inspector_email: String,
    client_source: String,
    created_at: String,
}

#[derive(Debug, Deserialize)]
struct AuditLogDbRow {
    id: String,
    work_item_id: Option<String>,
    step_no: Option<u8>,
    app_id: String,
    actor_user_id: String,
    actor_email: String,
    actor_name: String,
    actor_role_snapshot: String,
    client_source: String,
    device_id: Option<String>,
    action: String,
    before_json: Option<String>,
    after_json: Option<String>,
    note: Option<String>,
    created_at: String,
}

#[derive(Debug, Deserialize)]
struct IdRow {
    #[allow(dead_code)]
    id: String,
}

fn str_to_work_item_status(s: &str) -> Result<WorkItemStatus> {
    match s {
        "OPEN" => Ok(WorkItemStatus::Open),
        "IN_PROGRESS" => Ok(WorkItemStatus::InProgress),
        "BLOCKED_DEFECT" => Ok(WorkItemStatus::BlockedDefect),
        "COMPLETED" => Ok(WorkItemStatus::Completed),
        "CANCELLED" => Ok(WorkItemStatus::Cancelled),
        other => Err(Error::RustError(format!("unknown work_item status: {other}"))),
    }
}

fn str_to_step_status(s: &str) -> Result<StepStatus> {
    match s {
        "LOCKED" => Ok(StepStatus::Locked),
        "READY" => Ok(StepStatus::Ready),
        "IN_PROGRESS" => Ok(StepStatus::InProgress),
        "WAITING_QC" => Ok(StepStatus::WaitingQc),
        "REWORK" => Ok(StepStatus::Rework),
        "BLOCKED_DEFECT" => Ok(StepStatus::BlockedDefect),
        "COMPLETED" => Ok(StepStatus::Completed),
        other => Err(Error::RustError(format!("unknown step status: {other}"))),
    }
}

fn step_status_to_str(s: StepStatus) -> &'static str {
    match s {
        StepStatus::Locked => "LOCKED",
        StepStatus::Ready => "READY",
        StepStatus::InProgress => "IN_PROGRESS",
        StepStatus::WaitingQc => "WAITING_QC",
        StepStatus::Rework => "REWORK",
        StepStatus::BlockedDefect => "BLOCKED_DEFECT",
        StepStatus::Completed => "COMPLETED",
    }
}

fn str_to_qc_result(s: &str) -> Result<QcResult> {
    match s {
        "PASS" => Ok(QcResult::Pass),
        "NOT_PASSED" => Ok(QcResult::NotPassed),
        "DEFECT" => Ok(QcResult::Defect),
        other => Err(Error::RustError(format!("unknown qc result: {other}"))),
    }
}

fn qc_result_to_str(r: QcResult) -> &'static str {
    match r {
        QcResult::Pass => "PASS",
        QcResult::NotPassed => "NOT_PASSED",
        QcResult::Defect => "DEFECT",
    }
}

fn map_work_item_summary(row: WorkItemDbRow) -> Result<WorkItemSummary> {
    Ok(WorkItemSummary {
        id: row.id,
        code: row.code,
        title: row.title,
        app_id: row.app_id,
        workflow_id: row.workflow_id,
        external_ref: row.external_ref,
        metadata_json: serde_json::from_str(&row.metadata_json).unwrap_or_else(|_| json!({})),
        current_step: row.current_step,
        status: str_to_work_item_status(&row.status)?,
        version: row.version,
        qr_token: row.qr_token,
        created_by: row.created_by,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

pub async fn load_work_item_detail(
    db: &D1Database,
    work_item_id: &str,
) -> Result<Option<WorkItemDetailResponse>> {
    let wi_row: Option<WorkItemDbRow> = db
        .prepare(
            "SELECT id, code, title, app_id, workflow_id, external_ref, metadata_json,
                    current_step, status, version, qr_token, created_by, created_at, updated_at
             FROM work_items WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(work_item_id)])?
        .first(None)
        .await?;
    let Some(wi) = wi_row else {
        return Ok(None);
    };
    let workflow_id = wi.workflow_id.clone();
    let work_item = map_work_item_summary(wi)?;

    let step_res = db
        .prepare(
            "SELECT s.id, s.work_item_id, s.step_no,
                    COALESCE(s.step_code, t.code, 'B' || s.step_no) AS code,
                    COALESCE(s.step_title, t.title, 'Bước ' || s.step_no) AS title,
                    COALESCE(s.requires_qc, t.requires_qc, 1) AS requires_qc,
                    s.status, s.attempt_no, s.last_operator_id,
                    u.email AS last_operator_email,
                    s.last_qc_result, s.last_qc_note, s.version, s.qr_token,
                    s.started_at, s.completed_at, s.updated_at
             FROM work_item_steps s
             LEFT JOIN workflow_template_steps t
               ON t.workflow_id = ?2 AND t.step_no = s.step_no
             LEFT JOIN users u
               ON u.id = s.last_operator_id
             WHERE s.work_item_id = ?1
             ORDER BY s.step_no ASC",
        )
        .bind(&[
            JsValue::from_str(work_item_id),
            JsValue::from_str(&workflow_id),
        ])?
        .all()
        .await?;
    let step_rows: Vec<WorkItemStepDbRow> = step_res.results()?;
    let mut steps = Vec::with_capacity(step_rows.len());
    for sr in step_rows {
        let last_qc_result = match sr.last_qc_result.as_deref() {
            Some(r) => Some(str_to_qc_result(r)?),
            None => None,
        };
        steps.push(WorkItemStepView {
            id: sr.id,
            work_item_id: sr.work_item_id,
            step_no: sr.step_no,
            code: sr.code,
            title: sr.title,
            requires_qc: sr.requires_qc != 0,
            status: str_to_step_status(&sr.status)?,
            attempt_no: sr.attempt_no,
            last_operator_id: sr.last_operator_id,
            last_operator_email: sr.last_operator_email,
            last_qc_result,
            last_qc_note: sr.last_qc_note,
            version: sr.version,
            qr_token: sr.qr_token,
            started_at: sr.started_at,
            completed_at: sr.completed_at,
            updated_at: sr.updated_at,
        });
    }

    let qc_res = db
        .prepare(
            "SELECT id, work_item_id, work_item_step_id, step_no, attempt_no,
                    result, defect_code, note, inspector_id, inspector_email,
                    client_source, created_at
             FROM qc_records
             WHERE work_item_id = ?1
             ORDER BY created_at ASC",
        )
        .bind(&[JsValue::from_str(work_item_id)])?
        .all()
        .await?;
    let qc_rows: Vec<QcRecordDbRow> = qc_res.results()?;
    let mut qc_records = Vec::with_capacity(qc_rows.len());
    for qr in qc_rows {
        qc_records.push(QcRecordView {
            id: qr.id,
            work_item_id: qr.work_item_id,
            work_item_step_id: qr.work_item_step_id,
            step_no: qr.step_no,
            attempt_no: qr.attempt_no,
            result: str_to_qc_result(&qr.result)?,
            defect_code: qr.defect_code,
            note: qr.note,
            inspector_id: qr.inspector_id,
            inspector_email: qr.inspector_email,
            client_source: str_to_client_source(&qr.client_source)?,
            created_at: qr.created_at,
        });
    }

    let aud_res = db
        .prepare(
            "SELECT id, work_item_id, step_no, app_id, actor_user_id, actor_email,
                    actor_name, actor_role_snapshot, client_source, device_id,
                    action, before_json, after_json, note, created_at
             FROM audit_logs
             WHERE work_item_id = ?1
             ORDER BY created_at ASC",
        )
        .bind(&[JsValue::from_str(work_item_id)])?
        .all()
        .await?;
    let aud_rows: Vec<AuditLogDbRow> = aud_res.results()?;
    let mut audit_logs = Vec::with_capacity(aud_rows.len());
    for ar in aud_rows {
        audit_logs.push(AuditLogView {
            id: ar.id,
            work_item_id: ar.work_item_id,
            step_no: ar.step_no,
            app_id: ar.app_id,
            actor_user_id: ar.actor_user_id,
            actor_email: ar.actor_email,
            actor_name: ar.actor_name,
            actor_role_snapshot: ar.actor_role_snapshot,
            client_source: str_to_client_source(&ar.client_source)?,
            device_id: ar.device_id,
            action: ar.action,
            before_json: ar.before_json.and_then(|s| serde_json::from_str(&s).ok()),
            after_json: ar.after_json.and_then(|s| serde_json::from_str(&s).ok()),
            note: ar.note,
            created_at: ar.created_at,
        });
    }

    Ok(Some(WorkItemDetailResponse {
        work_item,
        steps,
        qc_records,
        audit_logs,
    }))
}

pub async fn handle_create_work_item(mut req: Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(&req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }
    if !matches!(auth.profile.role, Role::Admin | Role::Manager) {
        return json_error(
            403,
            "manager_or_admin_required",
            "Chỉ ADMIN hoặc MANAGER mới được tạo lệnh sản xuất",
        );
    }

    let body: CreateWorkItemRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    let code = body.code.trim();
    let title = body.title.trim();
    if code.is_empty() || title.is_empty() {
        return json_error(400, "bad_request", "code và title không được rỗng");
    }

    let app_id = body
        .app_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(CHINHUEI_APP_ID_WEB);
    let workflow_id = body
        .workflow_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(CHINHUEI_DEFAULT_WORKFLOW_ID);
    let meta_str = body
        .metadata_json
        .as_ref()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "{}".to_string());

    let db = env.d1("DB")?;

    let app_row: Option<AppRow> = db
        .prepare("SELECT app_id, is_active FROM registered_apps WHERE app_id = ?1")
        .bind(&[JsValue::from_str(app_id)])?
        .first(None)
        .await?;
    let Some(app) = app_row else {
        return json_error(400, "unknown_app_id", "app_id chưa đăng ký trong hệ thống");
    };
    if app.is_active == 0 {
        return json_error(403, "app_disabled", "app_id đang bị tạm khóa");
    }

    let tpl_res = db
        .prepare(
            "SELECT step_no, code, title, requires_qc FROM workflow_template_steps
             WHERE workflow_id = ?1 ORDER BY step_no ASC",
        )
        .bind(&[JsValue::from_str(workflow_id)])?
        .all()
        .await?;
    let tpl_steps: Vec<TemplateStepRow> = tpl_res.results()?;
    if tpl_steps.is_empty() {
        return json_error(400, "unknown_workflow_id", "workflow_id không tồn tại");
    }

    let existing_code: Option<IdRow> = db
        .prepare("SELECT id FROM work_items WHERE code = ?1")
        .bind(&[JsValue::from_str(code)])?
        .first(None)
        .await?;
    if existing_code.is_some() {
        return json_error(409, "duplicate_work_item_code", "Mã lệnh đã tồn tại");
    }

    let work_item_id = new_id("ord")?;
    let work_item_qr = new_id("qr_ord")?;
    let first_step = tpl_steps[0].step_no;

    let mut stmts = Vec::with_capacity(tpl_steps.len() + 1);
    stmts.push(
        db.prepare(
            "INSERT INTO work_items (
                id, code, title, app_id, workflow_id, external_ref, metadata_json,
                current_step, status, version, qr_token, created_by
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'OPEN', 1, ?9, ?10)",
        )
        .bind(&[
            JsValue::from_str(&work_item_id),
            JsValue::from_str(code),
            JsValue::from_str(title),
            JsValue::from_str(app_id),
            JsValue::from_str(workflow_id),
            opt_str_js(body.external_ref.as_deref()),
            JsValue::from_str(&meta_str),
            JsValue::from_f64(first_step as f64),
            JsValue::from_str(&work_item_qr),
            JsValue::from_str(&auth.profile.id),
        ])?,
    );

    for ts in &tpl_steps {
        let step_id = new_id("stp")?;
        let step_qr = new_id("qr_stp")?;
        let init_status = if ts.step_no == first_step {
            "READY"
        } else {
            "LOCKED"
        };
        stmts.push(
            db.prepare(
                "INSERT INTO work_item_steps (
                    id, work_item_id, step_no, step_code, step_title, requires_qc,
                    status, attempt_no, version, qr_token
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, 1, ?8)",
            )
            .bind(&[
                JsValue::from_str(&step_id),
                JsValue::from_str(&work_item_id),
                JsValue::from_f64(ts.step_no as f64),
                JsValue::from_str(&ts.code),
                JsValue::from_str(&ts.title),
                JsValue::from_f64(ts.requires_qc as f64),
                JsValue::from_str(init_status),
                JsValue::from_str(&step_qr),
            ])?,
        );
    }

    db.batch(stmts).await?;

    append_audit_log(
        &db,
        Some(&work_item_id),
        None,
        app_id,
        &auth.profile,
        auth.claims.client_source,
        None,
        "WORK_ITEM_CREATED",
        None,
        Some(&json!({
            "code": code,
            "title": title,
            "workflow_id": workflow_id,
            "steps": tpl_steps.len()
        })),
        None,
    )
    .await?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        app_id,
        "WORK_ITEM_CREATED",
        "work_item",
        &work_item_id,
        1,
        &auth.profile,
        auth.claims.client_source,
        json!({
            "work_item_id": work_item_id,
            "code": code,
            "title": title,
            "workflow_id": workflow_id,
            "status": "OPEN",
            "current_step": first_step
        }),
    )
    .await?;

    let detail = load_work_item_detail(&db, &work_item_id)
        .await?
        .ok_or_else(|| Error::RustError("work_item missing after insert".into()))?;

    Response::from_json(&json!({
        "ok": true,
        "seq": seq,
        "delivered_ws": delivered_ws,
        "detail": detail
    }))
    .map(|r| r.with_status(201))
}

pub async fn handle_list_work_items(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }

    let url = req.url()?;
    let mut app_id: Option<String> = None;
    let mut status: Option<String> = None;
    let mut limit: i64 = 50;
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "app_id" if !v.trim().is_empty() => app_id = Some(v.into_owned()),
            "status" if !v.trim().is_empty() => status = Some(v.into_owned()),
            "limit" => limit = v.parse::<i64>().unwrap_or(50).clamp(1, 200),
            _ => {}
        }
    }

    let db = env.d1("DB")?;
    let seq = latest_seq(&db, "default").await?;
    let res = db
        .prepare(
            "SELECT id, code, title, app_id, workflow_id, external_ref, metadata_json,
                    current_step, status, version, qr_token, created_by, created_at, updated_at
             FROM work_items
             WHERE (?1 IS NULL OR app_id = ?1)
               AND ((?2 IS NULL AND status != 'CANCELLED') OR status = ?2)
             ORDER BY created_at DESC
             LIMIT ?3",
        )
        .bind(&[
            opt_str_js(app_id.as_deref()),
            opt_str_js(status.as_deref()),
            JsValue::from_f64(limit as f64),
        ])?
        .all()
        .await?;
    let rows: Vec<WorkItemDbRow> = res.results()?;
    let mut work_items = Vec::with_capacity(rows.len());
    for r in rows {
        work_items.push(map_work_item_summary(r)?);
    }

    Response::from_json(&json!({
        "ok": true,
        "latest_seq": seq,
        "work_items": work_items
    }))
}

pub async fn handle_get_work_item(
    req: &Request,
    env: &Env,
    work_item_id: &str,
) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }

    let db = env.d1("DB")?;
    let Some(detail) = load_work_item_detail(&db, work_item_id).await? else {
        return json_error(404, "work_item_not_found", "Không tìm thấy lệnh sản xuất");
    };
    let seq = latest_seq(&db, "default").await?;

    Response::from_json(&json!({
        "ok": true,
        "latest_seq": seq,
        "detail": detail
    }))
}

pub async fn handle_delete_work_item(
    req: &Request,
    env: &Env,
    work_item_id: &str,
) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }
    if !matches!(auth.profile.role, Role::Admin | Role::Manager) {
        return json_error(
            403,
            "forbidden",
            "Chỉ ADMIN hoặc MANAGER mới được xóa lệnh sản xuất",
        );
    }

    let db = env.d1("DB")?;
    let row_opt: Option<WorkItemDbRow> = db
        .prepare(
            "SELECT id, code, title, app_id, workflow_id, external_ref, metadata_json,
                    current_step, status, version, qr_token, created_by, created_at, updated_at
             FROM work_items
             WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(work_item_id)])?
        .first(None)
        .await?;

    let Some(row) = row_opt else {
        return json_error(404, "work_item_not_found", "Không tìm thấy lệnh sản xuất");
    };

    db.batch(vec![
        db.prepare("DELETE FROM qc_records WHERE work_item_id = ?1")
            .bind(&[JsValue::from_str(work_item_id)])?,
        db.prepare("DELETE FROM work_item_steps WHERE work_item_id = ?1")
            .bind(&[JsValue::from_str(work_item_id)])?,
        db.prepare("DELETE FROM work_items WHERE id = ?1")
            .bind(&[JsValue::from_str(work_item_id)])?,
    ])
    .await?;

    append_audit_log(
        &db,
        Some(work_item_id),
        None,
        &row.app_id,
        &auth.profile,
        auth.claims.client_source,
        None,
        "WORK_ITEM_DELETED",
        Some(&json!({
            "code": row.code,
            "title": row.title,
            "status": row.status,
            "version": row.version
        })),
        Some(&json!({
            "deleted": true,
            "version": row.version + 1
        })),
        None,
    )
    .await?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        &row.app_id,
        "WORK_ITEM_DELETED",
        "work_item",
        work_item_id,
        row.version + 1,
        &auth.profile,
        auth.claims.client_source,
        json!({
            "work_item_id": work_item_id,
            "code": row.code,
            "title": row.title,
            "deleted": true
        }),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "deleted_id": work_item_id,
        "seq": seq,
        "delivered_ws": delivered_ws
    }))
}

#[derive(Debug, Deserialize)]
struct WorkflowDeleteCheckRow {
    #[allow(dead_code)]
    id: String,
    name: String,
    is_default: i64,
}

#[derive(Debug, Deserialize)]
struct CountCheckRow {
    cnt: i64,
}

#[derive(Debug, Deserialize)]
struct QcDeleteRow {
    #[allow(dead_code)]
    id: String,
    work_item_id: String,
    work_item_step_id: String,
    step_no: u8,
}

#[derive(Debug, Deserialize)]
struct LatestQcPairRow {
    result: String,
    note: String,
}

#[derive(Debug, Deserialize)]
struct AuditDeleteRow {
    #[allow(dead_code)]
    id: String,
    work_item_id: Option<String>,
}

pub async fn handle_delete_all_work_items(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }
    if !matches!(auth.profile.role, Role::Admin | Role::Manager) {
        return json_error(
            403,
            "forbidden",
            "Chỉ ADMIN hoặc MANAGER mới được xóa toàn bộ lệnh sản xuất",
        );
    }

    let db = env.d1("DB")?;
    db.batch(vec![
        db.prepare("DELETE FROM qc_records"),
        db.prepare("DELETE FROM work_item_steps"),
        db.prepare("DELETE FROM work_items"),
    ])
    .await?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        "*",
        "WORK_ITEM_DELETED",
        "work_item",
        "*",
        1,
        &auth.profile,
        auth.claims.client_source,
        json!({ "cleared": true }),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "cleared": true,
        "seq": seq,
        "delivered_ws": delivered_ws
    }))
}

pub async fn handle_delete_workflow(
    req: &Request,
    env: &Env,
    wf_id: &str,
) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }
    if !matches!(auth.profile.role, Role::Admin | Role::Manager) {
        return json_error(
            403,
            "forbidden",
            "Chỉ ADMIN hoặc MANAGER mới được xóa quy trình",
        );
    }

    let db = env.d1("DB")?;
    let row_opt: Option<WorkflowDeleteCheckRow> = db
        .prepare("SELECT id, name, is_default FROM workflow_templates WHERE id = ?1")
        .bind(&[JsValue::from_str(wf_id)])?
        .first(None)
        .await?;

    let Some(row) = row_opt else {
        return json_error(404, "workflow_not_found", "Không tìm thấy quy trình");
    };
    if row.is_default != 0 || wf_id == CHINHUEI_DEFAULT_WORKFLOW_ID {
        return json_error(
            400,
            "cannot_delete_default_workflow",
            "Không thể xóa quy trình mặc định hệ thống",
        );
    }

    let in_use: Option<CountCheckRow> = db
        .prepare("SELECT COUNT(*) AS cnt FROM work_items WHERE workflow_id = ?1 AND status != 'CANCELLED'")
        .bind(&[JsValue::from_str(wf_id)])?
        .first(None)
        .await?;
    let cnt = in_use.map(|r| r.cnt).unwrap_or(0);
    if cnt > 0 {
        return json_error(
            409,
            "workflow_in_use",
            &format!("Đang có {cnt} lệnh dùng quy trình này. Hãy xóa các lệnh đó trước."),
        );
    }

    db.batch(vec![
        db.prepare(
            "DELETE FROM qc_records WHERE work_item_id IN (SELECT id FROM work_items WHERE workflow_id = ?1)",
        )
        .bind(&[JsValue::from_str(wf_id)])?,
        db.prepare(
            "DELETE FROM work_item_steps WHERE work_item_id IN (SELECT id FROM work_items WHERE workflow_id = ?1)",
        )
        .bind(&[JsValue::from_str(wf_id)])?,
        db.prepare("DELETE FROM work_items WHERE workflow_id = ?1")
            .bind(&[JsValue::from_str(wf_id)])?,
        db.prepare("DELETE FROM user_step_permissions WHERE workflow_id = ?1")
            .bind(&[JsValue::from_str(wf_id)])?,
        db.prepare("DELETE FROM workflow_templates WHERE id = ?1")
            .bind(&[JsValue::from_str(wf_id)])?,
    ])
    .await?;

    append_audit_log(
        &db,
        None,
        None,
        "chinhuei_workflow",
        &auth.profile,
        auth.claims.client_source,
        None,
        "WORKFLOW_DELETED",
        Some(&json!({ "workflow_id": wf_id, "name": row.name })),
        None,
        None,
    )
    .await?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        "*",
        "WORKFLOW_UPDATED",
        "workflow_template",
        wf_id,
        1,
        &auth.profile,
        auth.claims.client_source,
        json!({ "workflow_id": wf_id, "deleted": true }),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "deleted_id": wf_id,
        "seq": seq,
        "delivered_ws": delivered_ws
    }))
}

pub async fn handle_delete_qc_record(
    req: &Request,
    env: &Env,
    qc_id: &str,
) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }
    if !matches!(auth.profile.role, Role::Admin | Role::Manager) {
        return json_error(
            403,
            "forbidden",
            "Chỉ ADMIN hoặc MANAGER mới được xóa lịch sử QC",
        );
    }

    let db = env.d1("DB")?;
    let row_opt: Option<QcDeleteRow> = db
        .prepare(
            "SELECT id, work_item_id, work_item_step_id, step_no
             FROM qc_records
             WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(qc_id)])?
        .first(None)
        .await?;

    let Some(row) = row_opt else {
        return json_error(404, "qc_record_not_found", "Không tìm thấy bản ghi QC");
    };

    db.prepare("DELETE FROM qc_records WHERE id = ?1")
        .bind(&[JsValue::from_str(qc_id)])?
        .run()
        .await?;

    let latest: Option<LatestQcPairRow> = db
        .prepare(
            "SELECT result, note
             FROM qc_records
             WHERE work_item_step_id = ?1
             ORDER BY created_at DESC
             LIMIT 1",
        )
        .bind(&[JsValue::from_str(&row.work_item_step_id)])?
        .first(None)
        .await?;

    let (last_res, last_note) = match latest {
        Some(l) => (Some(l.result), Some(l.note)),
        None => (None, None),
    };
    db.prepare(
        "UPDATE work_item_steps
         SET last_qc_result = ?1,
             last_qc_note = ?2,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?3",
    )
    .bind(&[
        opt_str_js(last_res.as_deref()),
        opt_str_js(last_note.as_deref()),
        JsValue::from_str(&row.work_item_step_id),
    ])?
    .run()
    .await?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        "*",
        "QC_DELETED",
        "qc_record",
        qc_id,
        1,
        &auth.profile,
        auth.claims.client_source,
        json!({
            "work_item_id": row.work_item_id,
            "step_no": row.step_no
        }),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "deleted_id": qc_id,
        "work_item_id": row.work_item_id,
        "seq": seq,
        "delivered_ws": delivered_ws
    }))
}

pub async fn handle_delete_work_item_qc_records(
    req: &Request,
    env: &Env,
    work_item_id: &str,
) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }
    if !matches!(auth.profile.role, Role::Admin | Role::Manager) {
        return json_error(
            403,
            "forbidden",
            "Chỉ ADMIN hoặc MANAGER mới được xóa lịch sử QC",
        );
    }

    let db = env.d1("DB")?;
    db.batch(vec![
        db.prepare("DELETE FROM qc_records WHERE work_item_id = ?1")
            .bind(&[JsValue::from_str(work_item_id)])?,
        db.prepare(
            "UPDATE work_item_steps
             SET last_qc_result = NULL,
                 last_qc_note = NULL,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE work_item_id = ?1",
        )
        .bind(&[JsValue::from_str(work_item_id)])?,
    ])
    .await?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        "*",
        "QC_DELETED",
        "work_item",
        work_item_id,
        1,
        &auth.profile,
        auth.claims.client_source,
        json!({
            "work_item_id": work_item_id,
            "cleared": true
        }),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "work_item_id": work_item_id,
        "cleared": true,
        "seq": seq,
        "delivered_ws": delivered_ws
    }))
}

pub async fn handle_delete_audit_log(
    req: &Request,
    env: &Env,
    log_id: &str,
) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }
    if !matches!(auth.profile.role, Role::Admin | Role::Manager) {
        return json_error(
            403,
            "forbidden",
            "Chỉ ADMIN hoặc MANAGER mới được xóa nhật ký thao tác",
        );
    }

    let db = env.d1("DB")?;
    let row_opt: Option<AuditDeleteRow> = db
        .prepare("SELECT id, work_item_id FROM audit_logs WHERE id = ?1")
        .bind(&[JsValue::from_str(log_id)])?
        .first(None)
        .await?;

    let Some(row) = row_opt else {
        return json_error(404, "audit_log_not_found", "Không tìm thấy bản ghi nhật ký");
    };

    db.prepare("DELETE FROM audit_logs WHERE id = ?1")
        .bind(&[JsValue::from_str(log_id)])?
        .run()
        .await?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        "*",
        "AUDIT_LOG_DELETED",
        "audit_log",
        log_id,
        1,
        &auth.profile,
        auth.claims.client_source,
        json!({ "work_item_id": row.work_item_id }),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "deleted_id": log_id,
        "seq": seq,
        "delivered_ws": delivered_ws
    }))
}

pub async fn handle_delete_audit_logs(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }
    if !matches!(auth.profile.role, Role::Admin | Role::Manager) {
        return json_error(
            403,
            "forbidden",
            "Chỉ ADMIN hoặc MANAGER mới được xóa nhật ký thao tác",
        );
    }

    let url = req.url()?;
    let mut work_item_id: Option<String> = None;
    for (k, v) in url.query_pairs() {
        if k == "work_item_id" && !v.trim().is_empty() {
            work_item_id = Some(v.into_owned());
        }
    }

    let db = env.d1("DB")?;
    if let Some(ref wid) = work_item_id {
        db.prepare("DELETE FROM audit_logs WHERE work_item_id = ?1")
            .bind(&[JsValue::from_str(wid)])?
            .run()
            .await?;
    } else {
        db.prepare("DELETE FROM audit_logs").run().await?;
    }

    let entity_id = work_item_id.as_deref().unwrap_or("*");
    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        "*",
        "AUDIT_LOG_DELETED",
        "audit_log",
        entity_id,
        1,
        &auth.profile,
        auth.claims.client_source,
        json!({
            "work_item_id": work_item_id,
            "cleared": true
        }),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "cleared": true,
        "work_item_id": work_item_id,
        "seq": seq,
        "delivered_ws": delivered_ws
    }))
}

pub async fn handle_step_action(
    mut req: Request,
    env: &Env,
    work_item_id: &str,
    step_no: u8,
) -> Result<Response> {
    let auth = match authenticate_request(&req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }
    let body: StepActionRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    execute_step_action_internal(&auth, env, work_item_id, step_no, body, None).await
}

async fn execute_step_action_internal(
    auth: &AuthContext,
    env: &Env,
    work_item_id: &str,
    step_no: u8,
    body: StepActionRequest,
    audit_prefix: Option<&str>,
) -> Result<Response> {
    if !(1..=20).contains(&step_no) {
        return json_error(400, "invalid_step_no", "step_no phải nằm trong 1..=20");
    }

    let db = env.d1("DB")?;
    let Some(detail_before) = load_work_item_detail(&db, work_item_id).await? else {
        return json_error(404, "work_item_not_found", "Không tìm thấy lệnh sản xuất");
    };

    if matches!(
        detail_before.work_item.status,
        WorkItemStatus::Completed | WorkItemStatus::Cancelled
    ) {
        return json_error(
            409,
            "work_item_closed",
            "Lệnh sản xuất đã đóng, không thể thao tác thêm",
        );
    }

    let Some(cur_step) = detail_before
        .steps
        .iter()
        .find(|s| s.step_no == step_no)
        .cloned()
    else {
        return json_error(404, "step_not_found", "Không tìm thấy bước trong lệnh");
    };

    let eff_app_id = body
        .app_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&detail_before.work_item.app_id);

    match &body.action {
        StepAction::Start | StepAction::Finish => {
            if !can_operate_step(
                auth.profile.role,
                auth.profile.status,
                &auth.profile.permissions,
                eff_app_id,
                &detail_before.work_item.workflow_id,
                step_no,
            ) {
                return json_error(
                    403,
                    "forbidden_step_operate",
                    "Tài khoản không có quyền thao tác công đoạn này",
                );
            }
        }
        StepAction::SubmitQc { .. } => {
            if !can_qc_step(
                auth.profile.role,
                auth.profile.status,
                &auth.profile.permissions,
                eff_app_id,
                &detail_before.work_item.workflow_id,
                step_no,
            ) {
                return json_error(
                    403,
                    "forbidden_step_qc",
                    "Tài khoản không có quyền kiểm QC công đoạn này",
                );
            }
        }
        StepAction::ResolveDefect { .. } => {
            if !matches!(auth.profile.role, Role::Admin | Role::Manager) {
                return json_error(
                    403,
                    "manager_or_admin_required",
                    "Chỉ ADMIN hoặc MANAGER mới được xử lý mở khóa lỗi DEFECT",
                );
            }
        }
    }

    let outcome = match apply_step_transition(cur_step.status, cur_step.requires_qc, &body.action)
    {
        Ok(o) => o,
        Err(ProtocolError::NoteRequiredForQc | ProtocolError::DefectCodeRequired) => {
            return json_error(
                400,
                "qc_validation_error",
                "Chú thích (và mã lỗi nếu DEFECT) là bắt buộc",
            );
        }
        Err(e) => {
            return json_error(409, "invalid_transition", &e.to_string());
        }
    };

    let new_attempt_no = if outcome.increment_attempt {
        cur_step.attempt_no + 1
    } else {
        cur_step.attempt_no
    };
    let next_status_str = step_status_to_str(outcome.next_status);
    let operator_id_val = match &body.action {
        StepAction::Start | StepAction::Finish => Some(auth.profile.id.as_str()),
        _ => cur_step.last_operator_id.as_deref(),
    };
    let (qc_result_val, qc_note_val) = match &body.action {
        StepAction::SubmitQc { result, note, .. } => {
            (Some(qc_result_to_str(*result)), Some(note.trim()))
        }
        _ => (
            cur_step.last_qc_result.map(qc_result_to_str),
            cur_step.last_qc_note.as_deref(),
        ),
    };
    let mark_started = matches!(body.action, StepAction::Start) && cur_step.started_at.is_none();
    let mark_completed = outcome.next_status == StepStatus::Completed;

    let updated_row: Option<IdRow> = db
        .prepare(
            "UPDATE work_item_steps
             SET status = ?1,
                 attempt_no = ?2,
                 last_operator_id = ?3,
                 last_qc_result = ?4,
                 last_qc_note = ?5,
                 started_at = CASE WHEN ?6 = 1 THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') ELSE started_at END,
                 completed_at = CASE WHEN ?7 = 1 THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') ELSE completed_at END,
                 version = version + 1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?8 AND version = ?9
             RETURNING id",
        )
        .bind(&[
            JsValue::from_str(next_status_str),
            JsValue::from_f64(new_attempt_no as f64),
            opt_str_js(operator_id_val),
            opt_str_js(qc_result_val),
            opt_str_js(qc_note_val),
            JsValue::from_f64(if mark_started { 1.0 } else { 0.0 }),
            JsValue::from_f64(if mark_completed { 1.0 } else { 0.0 }),
            JsValue::from_str(&cur_step.id),
            JsValue::from_f64(body.expected_version as f64),
        ])?
        .first(None)
        .await?;

    if updated_row.is_none() {
        let fresh = load_work_item_detail(&db, work_item_id).await?;
        return Response::from_json(&json!({
            "ok": false,
            "error": "version_conflict",
            "message": "Bước này vừa được người khác cập nhật, dữ liệu đã thay đổi",
            "detail": fresh
        }))
        .map(|r| r.with_status(409));
    }

    let max_step_no = detail_before
        .steps
        .iter()
        .map(|s| s.step_no)
        .max()
        .unwrap_or(step_no);

    if outcome.unlock_next_step {
        if step_no < max_step_no {
            let next_step_no = step_no + 1;
            db.prepare(
                "UPDATE work_item_steps
                 SET status = 'READY',
                     version = version + 1,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE work_item_id = ?1 AND step_no = ?2 AND status = 'LOCKED'",
            )
            .bind(&[
                JsValue::from_str(work_item_id),
                JsValue::from_f64(next_step_no as f64),
            ])?
            .run()
            .await?;

            db.prepare(
                "UPDATE work_items
                 SET current_step = ?1,
                     status = 'IN_PROGRESS',
                     version = version + 1,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE id = ?2",
            )
            .bind(&[
                JsValue::from_f64(next_step_no as f64),
                JsValue::from_str(work_item_id),
            ])?
            .run()
            .await?;
        } else {
            db.prepare(
                "UPDATE work_items
                 SET status = 'COMPLETED',
                     version = version + 1,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                 WHERE id = ?1",
            )
            .bind(&[JsValue::from_str(work_item_id)])?
            .run()
            .await?;
        }
    } else if outcome.block_work_item {
        db.prepare(
            "UPDATE work_items
             SET status = 'BLOCKED_DEFECT',
                 version = version + 1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(work_item_id)])?
        .run()
        .await?;
    } else if outcome.unblock_work_item {
        db.prepare(
            "UPDATE work_items
             SET status = 'IN_PROGRESS',
                 version = version + 1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(work_item_id)])?
        .run()
        .await?;
    } else if detail_before.work_item.status == WorkItemStatus::Open {
        db.prepare(
            "UPDATE work_items
             SET status = 'IN_PROGRESS',
                 version = version + 1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
        )
        .bind(&[JsValue::from_str(work_item_id)])?
        .run()
        .await?;
    }

    if let StepAction::SubmitQc {
        result,
        defect_code,
        note,
    } = &body.action
    {
        let qc_id = new_id("qcr")?;
        db.prepare(
            "INSERT INTO qc_records (
                id, work_item_id, work_item_step_id, step_no, attempt_no,
                result, defect_code, note, inspector_id, inspector_email, client_source
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(&[
            JsValue::from_str(&qc_id),
            JsValue::from_str(work_item_id),
            JsValue::from_str(&cur_step.id),
            JsValue::from_f64(step_no as f64),
            JsValue::from_f64(cur_step.attempt_no as f64),
            JsValue::from_str(qc_result_to_str(*result)),
            opt_str_js(defect_code.as_deref().map(str::trim).filter(|s| !s.is_empty())),
            JsValue::from_str(note.trim()),
            JsValue::from_str(&auth.profile.id),
            JsValue::from_str(&auth.profile.email),
            JsValue::from_str(client_source_to_str(auth.claims.client_source)),
        ])?
        .run()
        .await?;
    }

    let (base_audit_action, sync_event_type, action_note) = match &body.action {
        StepAction::Start => ("STEP_START", "STEP_UPDATED", body.comment.as_deref()),
        StepAction::Finish => ("STEP_FINISH", "STEP_UPDATED", body.comment.as_deref()),
        StepAction::SubmitQc { result, note, .. } => {
            let a = match result {
                QcResult::Pass => "QC_PASS",
                QcResult::NotPassed => "QC_NOT_PASSED",
                QcResult::Defect => "QC_DEFECT",
            };
            (a, "QC_SUBMITTED", Some(note.trim()))
        }
        StepAction::ResolveDefect { note } => {
            ("DEFECT_RESOLVED", "DEFECT_RESOLVED", Some(note.trim()))
        }
    };
    let audit_action = match audit_prefix {
        Some(pfx) => format!("{pfx}{base_audit_action}"),
        None => base_audit_action.to_string(),
    };

    append_audit_log(
        &db,
        Some(work_item_id),
        Some(step_no),
        eff_app_id,
        &auth.profile,
        auth.claims.client_source,
        body.device_id.as_deref(),
        &audit_action,
        Some(&json!({
            "status": step_status_to_str(cur_step.status),
            "attempt_no": cur_step.attempt_no,
            "version": cur_step.version
        })),
        Some(&json!({
            "status": next_status_str,
            "attempt_no": new_attempt_no,
            "version": cur_step.version + 1,
            "qc_result": qc_result_val
        })),
        action_note,
    )
    .await?;

    let detail_after = load_work_item_detail(&db, work_item_id)
        .await?
        .ok_or_else(|| Error::RustError("work_item missing after update".into()))?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        eff_app_id,
        sync_event_type,
        "work_item_step",
        &cur_step.id,
        cur_step.version + 1,
        &auth.profile,
        auth.claims.client_source,
        json!({
            "work_item_id": work_item_id,
            "work_item_code": detail_after.work_item.code,
            "work_item_status": detail_after.work_item.status,
            "current_step": detail_after.work_item.current_step,
            "step_no": step_no,
            "step_status": next_status_str,
            "attempt_no": new_attempt_no,
            "qc_result": qc_result_val,
            "qr_verified": audit_prefix.is_some(),
            "note": action_note
        }),
    )
    .await?;

    Response::from_json(&json!({
        "ok": true,
        "action_performed": audit_action,
        "seq": seq,
        "delivered_ws": delivered_ws,
        "signed_by": {
            "user_id": auth.profile.id,
            "email": auth.profile.email,
            "name": auth.profile.full_name,
            "role": auth.profile.role
        },
        "detail": detail_after
    }))
}

pub async fn handle_list_audit_logs(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }

    let url = req.url()?;
    let mut work_item_id: Option<String> = None;
    let mut limit: i64 = 100;
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "work_item_id" if !v.trim().is_empty() => work_item_id = Some(v.into_owned()),
            "limit" => limit = v.parse::<i64>().unwrap_or(100).clamp(1, 500),
            _ => {}
        }
    }

    let db = env.d1("DB")?;
    let res = db
        .prepare(
            "SELECT id, work_item_id, step_no, app_id, actor_user_id, actor_email,
                    actor_name, actor_role_snapshot, client_source, device_id,
                    action, before_json, after_json, note, created_at
             FROM audit_logs
             WHERE (?1 IS NULL OR work_item_id = ?1)
             ORDER BY created_at DESC
             LIMIT ?2",
        )
        .bind(&[
            opt_str_js(work_item_id.as_deref()),
            JsValue::from_f64(limit as f64),
        ])?
        .all()
        .await?;
    let rows: Vec<AuditLogDbRow> = res.results()?;
    let mut audit_logs = Vec::with_capacity(rows.len());
    for ar in rows {
        audit_logs.push(AuditLogView {
            id: ar.id,
            work_item_id: ar.work_item_id,
            step_no: ar.step_no,
            app_id: ar.app_id,
            actor_user_id: ar.actor_user_id,
            actor_email: ar.actor_email,
            actor_name: ar.actor_name,
            actor_role_snapshot: ar.actor_role_snapshot,
            client_source: str_to_client_source(&ar.client_source)?,
            device_id: ar.device_id,
            action: ar.action,
            before_json: ar.before_json.and_then(|s| serde_json::from_str(&s).ok()),
            after_json: ar.after_json.and_then(|s| serde_json::from_str(&s).ok()),
            note: ar.note,
            created_at: ar.created_at,
        });
    }

    Response::from_json(&json!({
        "ok": true,
        "audit_logs": audit_logs
    }))
}

#[derive(Debug, Deserialize)]
struct WorkflowTemplateDbRow {
    id: String,
    name: String,
    description: Option<String>,
    step_count: u8,
    is_default: i64,
}

#[derive(Debug, Deserialize)]
struct WorkflowStepListRow {
    workflow_id: String,
    step_no: u8,
    code: String,
    title: String,
    requires_qc: i64,
}

async fn load_all_workflows(db: &D1Database) -> Result<Vec<WorkflowTemplateView>> {
    let wf_res = db
        .prepare(
            "SELECT id, name, description, step_count, is_default
             FROM workflow_templates
             ORDER BY is_default DESC, created_at ASC",
        )
        .all()
        .await?;
    let wfs: Vec<WorkflowTemplateDbRow> = wf_res.results()?;

    let st_res = db
        .prepare(
            "SELECT workflow_id, step_no, code, title, requires_qc
             FROM workflow_template_steps
             ORDER BY workflow_id, step_no ASC",
        )
        .all()
        .await?;
    let steps: Vec<WorkflowStepListRow> = st_res.results()?;

    let mut out = Vec::with_capacity(wfs.len());
    for wf in wfs {
        let wf_steps = steps
            .iter()
            .filter(|s| s.workflow_id == wf.id)
            .map(|s| WorkflowTemplateStepView {
                step_no: s.step_no,
                code: s.code.clone(),
                title: s.title.clone(),
                requires_qc: s.requires_qc != 0,
            })
            .collect();
        out.push(WorkflowTemplateView {
            id: wf.id,
            name: wf.name,
            description: wf.description,
            step_count: wf.step_count,
            is_default: wf.is_default != 0,
            steps: wf_steps,
        });
    }
    Ok(out)
}

pub async fn handle_list_workflows(req: &Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }

    let db = env.d1("DB")?;
    let workflows = load_all_workflows(&db).await?;
    Response::from_json(&json!({
        "ok": true,
        "workflows": workflows
    }))
}

pub async fn handle_create_workflow(req: Request, env: &Env) -> Result<Response> {
    save_workflow_internal(req, env, None).await
}

pub async fn handle_update_workflow(
    req: Request,
    env: &Env,
    workflow_id: &str,
) -> Result<Response> {
    save_workflow_internal(req, env, Some(workflow_id)).await
}

async fn save_workflow_internal(
    mut req: Request,
    env: &Env,
    path_workflow_id: Option<&str>,
) -> Result<Response> {
    let auth = match authenticate_request(&req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }
    if !matches!(auth.profile.role, Role::Admin | Role::Manager) {
        return json_error(
            403,
            "manager_or_admin_required",
            "Chỉ ADMIN hoặc MANAGER mới được cài đặt quy trình bước",
        );
    }

    let body: SaveWorkflowTemplateRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    let name = body.name.trim();
    if name.is_empty() {
        return json_error(400, "bad_request", "Tên quy trình không được rỗng");
    }
    if body.steps.is_empty() || body.steps.len() > 20 {
        return json_error(
            400,
            "invalid_step_count",
            "Số bước quy trình phải từ 1 đến 20 bước",
        );
    }
    for (idx, s) in body.steps.iter().enumerate() {
        if s.code.trim().is_empty() || s.title.trim().is_empty() {
            return json_error(
                400,
                "invalid_step_def",
                &format!("Bước {} cần nhập đủ Mã bước và Tên công đoạn", idx + 1),
            );
        }
    }

    let db = env.d1("DB")?;
    let is_update = path_workflow_id.is_some();
    let wf_id = match path_workflow_id {
        Some(id) => id.trim().to_string(),
        None => match body.id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(id) => id.to_string(),
            None => new_id("wf")?,
        },
    };

    let existing: Option<IdRow> = db
        .prepare("SELECT id FROM workflow_templates WHERE id = ?1")
        .bind(&[JsValue::from_str(&wf_id)])?
        .first(None)
        .await?;

    if is_update && existing.is_none() {
        return json_error(404, "workflow_not_found", "Không tìm thấy quy trình");
    }
    if !is_update && existing.is_some() {
        return json_error(409, "duplicate_workflow_id", "Mã quy trình đã tồn tại");
    }

    let step_count = body.steps.len() as u8;
    let mut stmts = Vec::with_capacity(body.steps.len() + 3);
    if is_update {
        stmts.push(
            db.prepare(
                "UPDATE workflow_templates
                 SET name = ?1, description = ?2, step_count = ?3
                 WHERE id = ?4",
            )
            .bind(&[
                JsValue::from_str(name),
                opt_str_js(body.description.as_deref().map(str::trim).filter(|s| !s.is_empty())),
                JsValue::from_f64(step_count as f64),
                JsValue::from_str(&wf_id),
            ])?,
        );
        stmts.push(
            db.prepare("DELETE FROM workflow_template_steps WHERE workflow_id = ?1")
                .bind(&[JsValue::from_str(&wf_id)])?,
        );
    } else {
        stmts.push(
            db.prepare(
                "INSERT INTO workflow_templates (id, name, description, step_count, is_default)
                 VALUES (?1, ?2, ?3, ?4, 0)",
            )
            .bind(&[
                JsValue::from_str(&wf_id),
                JsValue::from_str(name),
                opt_str_js(body.description.as_deref().map(str::trim).filter(|s| !s.is_empty())),
                JsValue::from_f64(step_count as f64),
            ])?,
        );
    }

    for (idx, s) in body.steps.iter().enumerate() {
        let step_no = (idx + 1) as u8;
        stmts.push(
            db.prepare(
                "INSERT INTO workflow_template_steps (workflow_id, step_no, code, title, requires_qc)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .bind(&[
                JsValue::from_str(&wf_id),
                JsValue::from_f64(step_no as f64),
                JsValue::from_str(s.code.trim()),
                JsValue::from_str(s.title.trim()),
                JsValue::from_f64(if s.requires_qc { 1.0 } else { 0.0 }),
            ])?,
        );
    }

    db.batch(stmts).await?;

    let audit_action = if is_update {
        "WORKFLOW_UPDATED"
    } else {
        "WORKFLOW_CREATED"
    };
    append_audit_log(
        &db,
        None,
        None,
        "chinhuei_workflow",
        &auth.profile,
        auth.claims.client_source,
        None,
        audit_action,
        None,
        Some(&json!({ "workflow_id": wf_id, "name": name, "step_count": step_count })),
        None,
    )
    .await?;

    let (seq, delivered_ws) = emit_sync_event(
        &db,
        env,
        "default",
        "*",
        "WORKFLOW_UPDATED",
        "workflow_template",
        &wf_id,
        1,
        &auth.profile,
        auth.claims.client_source,
        json!({
            "workflow_id": wf_id,
            "name": name,
            "step_count": step_count
        }),
    )
    .await?;

    let workflows = load_all_workflows(&db).await?;
    let workflow = workflows.into_iter().find(|w| w.id == wf_id);
    let status = if is_update { 200 } else { 201 };

    Response::from_json(&json!({
        "ok": true,
        "seq": seq,
        "delivered_ws": delivered_ws,
        "workflow": workflow
    }))
    .map(|r| r.with_status(status))
}

#[derive(Debug, Deserialize)]
struct QrStepLookupRow {
    work_item_id: String,
    step_no: u8,
}

#[derive(Debug, Deserialize)]
struct QrOrderLookupRow {
    id: String,
    current_step: u8,
}

fn extract_qr_token(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(parsed) = url::Url::parse(trimmed) {
        if let Some((_, val)) = parsed.query_pairs().find(|(k, _)| k == "qr") {
            let t = val.trim();
            if !t.is_empty() {
                return t.to_string();
            }
        }
    }
    if let Some(idx) = trimmed.find("qr=") {
        let rest = &trimmed[idx + 3..];
        let end = rest.find('&').unwrap_or(rest.len());
        let t = rest[..end].trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    trimmed.to_string()
}

pub async fn handle_qr_checkin(mut req: Request, env: &Env) -> Result<Response> {
    let auth = match authenticate_request(&req, env).await {
        Ok(a) => a,
        Err(resp) => return Ok(resp),
    };
    if let Err(resp) = require_active(&auth) {
        return Ok(resp);
    }

    let body: QrCheckinRequest = match req.json().await {
        Ok(b) => b,
        Err(e) => return json_error(400, "bad_request", &format!("invalid json: {e}")),
    };
    let token = extract_qr_token(&body.qr_code);
    if token.is_empty() {
        return json_error(400, "invalid_qr", "Mã QR không được rỗng");
    }

    let db = env.d1("DB")?;

    let (work_item_id, step_no) = if let Some(s) = db
        .prepare("SELECT work_item_id, step_no FROM work_item_steps WHERE qr_token = ?1 LIMIT 1")
        .bind(&[JsValue::from_str(&token)])?
        .first::<QrStepLookupRow>(None)
        .await?
    {
        (s.work_item_id, s.step_no)
    } else if let Some(o) = db
        .prepare(
            "SELECT id, current_step FROM work_items WHERE qr_token = ?1 OR code = ?1 LIMIT 1",
        )
        .bind(&[JsValue::from_str(&token)])?
        .first::<QrOrderLookupRow>(None)
        .await?
    {
        (o.id, o.current_step)
    } else {
        return json_error(404, "qr_not_found", "Không tìm thấy lệnh hoặc công đoạn khớp mã QR");
    };

    let Some(detail) = load_work_item_detail(&db, &work_item_id).await? else {
        return json_error(404, "work_item_not_found", "Không tìm thấy lệnh sản xuất");
    };
    let Some(cur_step) = detail.steps.iter().find(|s| s.step_no == step_no).cloned() else {
        return json_error(404, "step_not_found", "Không tìm thấy bước trong lệnh");
    };

    let mode = body.mode.unwrap_or(QrCheckinMode::Auto);
    let action = match mode {
        QrCheckinMode::Auto => match cur_step.status {
            StepStatus::Ready | StepStatus::Rework => StepAction::Start,
            StepStatus::InProgress => StepAction::Finish,
            StepStatus::WaitingQc => {
                return Response::from_json(&json!({
                    "ok": true,
                    "requires_qc_choice": true,
                    "work_item_id": work_item_id,
                    "step_no": step_no,
                    "step": cur_step,
                    "detail": detail
                }));
            }
            StepStatus::Locked => {
                return json_error(
                    409,
                    "step_locked",
                    &format!("Bước {} ({}) đang bị khóa, cần hoàn thành bước trước đó", cur_step.code, cur_step.title),
                );
            }
            StepStatus::BlockedDefect => {
                return json_error(
                    409,
                    "step_blocked_defect",
                    &format!("Bước {} đang khóa lỗi DEFECT, cần Manager/Admin mở khóa", cur_step.code),
                );
            }
            StepStatus::Completed => {
                return json_error(
                    409,
                    "step_already_completed",
                    &format!("Bước {} đã hoàn thành rồi", cur_step.code),
                );
            }
        },
        QrCheckinMode::Start => StepAction::Start,
        QrCheckinMode::Finish => StepAction::Finish,
        QrCheckinMode::QcPass => StepAction::SubmitQc {
            result: QcResult::Pass,
            defect_code: None,
            note: body
                .note
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "QR QC Đạt".into()),
        },
        QrCheckinMode::QcNotPassed => StepAction::SubmitQc {
            result: QcResult::NotPassed,
            defect_code: None,
            note: body.note.clone().unwrap_or_default(),
        },
        QrCheckinMode::QcDefect => StepAction::SubmitQc {
            result: QcResult::Defect,
            defect_code: body.defect_code.clone(),
            note: body.note.clone().unwrap_or_default(),
        },
    };

    let step_req = StepActionRequest {
        expected_version: cur_step.version,
        action,
        app_id: body.app_id,
        device_id: body.device_id,
        comment: body.note.or_else(|| Some("Xác nhận qua quét QR".into())),
    };

    execute_step_action_internal(
        &auth,
        env,
        &work_item_id,
        step_no,
        step_req,
        Some("QR_CHECKIN_"),
    )
    .await
}
