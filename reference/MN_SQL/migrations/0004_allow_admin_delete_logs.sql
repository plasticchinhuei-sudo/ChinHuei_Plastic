-- MN_SQL Migration 0004: Allow explicit ADMIN/MANAGER deletion of QC & Audit logs
-- Keep BEFORE UPDATE triggers so log entries remain non-editable in-place.
DROP TRIGGER IF EXISTS trg_qc_records_no_delete;
DROP TRIGGER IF EXISTS trg_audit_logs_no_delete;
