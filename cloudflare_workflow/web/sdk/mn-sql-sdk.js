(function (root, factory) {
  const exported = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = exported;
  }
  if (root && typeof root === "object") {
    root.MnSqlSdk = exported;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  function createMemoryStorage() {
    const map = new Map();
    return {
      getItem: (k) => (map.has(k) ? map.get(k) : null),
      setItem: (k, v) => map.set(k, String(v)),
      removeItem: (k) => map.delete(k)
    };
  }

  function resolveStorage() {
    try {
      if (typeof localStorage !== "undefined" && localStorage) {
        const testKey = "__mn_sql_ls_test__";
        localStorage.setItem(testKey, "1");
        localStorage.removeItem(testKey);
        return localStorage;
      }
    } catch (_) {}
    return createMemoryStorage();
  }

  function randomDeviceId() {
    if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
      return "DEV-" + crypto.randomUUID().slice(0, 8).toUpperCase();
    }
    if (typeof crypto !== "undefined" && typeof crypto.getRandomValues === "function") {
      const arr = new Uint8Array(4);
      crypto.getRandomValues(arr);
      return (
        "DEV-" +
        Array.from(arr, (b) => b.toString(16).padStart(2, "0"))
          .join("")
          .toUpperCase()
      );
    }
    return "DEV-CLIENT";
  }

  class MnSqlApiError extends Error {
    constructor(status, error, message, data) {
      super(message || error || "HTTP " + status);
      this.name = "MnSqlApiError";
      this.status = status;
      this.error = error || "api_error";
      this.data = data || null;
    }
  }

  class MnSqlClient {
    constructor(options) {
      const opts = options || {};
      const originFallback =
        typeof window !== "undefined" && window.location && window.location.origin
          ? window.location.origin
          : "";
      this.baseUrl = String(opts.baseUrl || originFallback).replace(/\/+$/, "");
      this.appId = opts.appId || "chinhuei_workflow_web";
      this.clientSource = opts.clientSource || "WEB";
      this.workspaceId = opts.workspaceId || "default";
      this.storagePrefix = opts.storagePrefix || "chinhuei_wf_v1_";
      this._storage = resolveStorage();
      this._listeners = new Map();
      this._ws = null;
      this._pingTimer = null;
      this._reconnectTimer = null;
      this._reconnectAttempt = 0;
      this._manualDisconnect = false;
      this._refreshPromise = null;
      this._deltaPromise = null;

      const savedDev = this._storage.getItem(this.storagePrefix + "device_id");
      this.deviceId = opts.deviceId || savedDev || randomDeviceId();
      this._storage.setItem(this.storagePrefix + "device_id", this.deviceId);

      this.accessToken = this._storage.getItem(this.storagePrefix + "access_token") || "";
      this.refreshToken = this._storage.getItem(this.storagePrefix + "refresh_token") || "";
      this.lastSeenSeq = Number(this._storage.getItem(this.storagePrefix + "last_seen_seq") || "0") || 0;

      const rawUser = this._storage.getItem(this.storagePrefix + "user");
      try {
        this.user = rawUser ? JSON.parse(rawUser) : null;
      } catch (_) {
        this.user = null;
      }
    }

    on(eventName, handler) {
      if (!this._listeners.has(eventName)) {
        this._listeners.set(eventName, new Set());
      }
      this._listeners.get(eventName).add(handler);
      return () => this.off(eventName, handler);
    }

    off(eventName, handler) {
      const set = this._listeners.get(eventName);
      if (set) set.delete(handler);
    }

    _emit(eventName, payload) {
      const set = this._listeners.get(eventName);
      if (!set) return;
      for (const fn of set) {
        try {
          fn(payload);
        } catch (err) {
          if (typeof console !== "undefined" && console.error) {
            console.error("[MnSqlSdk listener error]", eventName, err);
          }
        }
      }
    }

    setSession(authResp) {
      this.accessToken = authResp.access_token || "";
      this.refreshToken = authResp.refresh_token || "";
      this.user = authResp.user || null;
      this._persistSession();
      this._emit("auth_changed", { user: this.user, loggedIn: Boolean(this.accessToken) });
    }

    setUser(user) {
      this.user = user || null;
      if (this.user) {
        this._storage.setItem(this.storagePrefix + "user", JSON.stringify(this.user));
      } else {
        this._storage.removeItem(this.storagePrefix + "user");
      }
      this._emit("auth_changed", { user: this.user, loggedIn: Boolean(this.accessToken) });
    }

    clearSession() {
      this.disconnectRealtime();
      this.accessToken = "";
      this.refreshToken = "";
      this.user = null;
      this._storage.removeItem(this.storagePrefix + "access_token");
      this._storage.removeItem(this.storagePrefix + "refresh_token");
      this._storage.removeItem(this.storagePrefix + "user");
      this._emit("auth_changed", { user: null, loggedIn: false });
    }

    _persistSession() {
      if (this.accessToken) {
        this._storage.setItem(this.storagePrefix + "access_token", this.accessToken);
      } else {
        this._storage.removeItem(this.storagePrefix + "access_token");
      }
      if (this.refreshToken) {
        this._storage.setItem(this.storagePrefix + "refresh_token", this.refreshToken);
      } else {
        this._storage.removeItem(this.storagePrefix + "refresh_token");
      }
      if (this.user) {
        this._storage.setItem(this.storagePrefix + "user", JSON.stringify(this.user));
      } else {
        this._storage.removeItem(this.storagePrefix + "user");
      }
    }

    setLastSeenSeq(seq) {
      const n = Number(seq) || 0;
      if (n > this.lastSeenSeq) {
        this.lastSeenSeq = n;
        this._storage.setItem(this.storagePrefix + "last_seen_seq", String(this.lastSeenSeq));
      }
    }

    async _request(method, path, body, authRequired, _retried) {
      const headers = {};
      if (body !== undefined) {
        headers["Content-Type"] = "application/json";
      }
      if (authRequired !== false && this.accessToken) {
        headers["Authorization"] = "Bearer " + this.accessToken;
      }
      if (typeof window !== "undefined" && window.__MN_SQL_BRIDGE_TOKEN) {
        headers["X-MN-Bridge-Token"] = window.__MN_SQL_BRIDGE_TOKEN;
      }

      const res = await fetch(this.baseUrl + path, {
        method,
        headers,
        body: body !== undefined ? JSON.stringify(body) : undefined
      });

      let data = null;
      const text = await res.text();
      if (text) {
        try {
          data = JSON.parse(text);
        } catch (_) {
          data = { raw: text };
        }
      }

      if (res.status === 401 && authRequired !== false && !_retried && this.refreshToken) {
        try {
          await this.refreshSession();
          return this._request(method, path, body, authRequired, true);
        } catch (_) {
          this.clearSession();
        }
      }

      if (!res.ok) {
        throw new MnSqlApiError(
          res.status,
          data && data.error ? data.error : "http_" + res.status,
          data && data.message ? data.message : "Yêu cầu thất bại (" + res.status + ")",
          data
        );
      }
      return data;
    }

    getAuthConfig() {
      return this._request("GET", "/api/v1/auth/config", undefined, false);
    }

    async loginWithGoogle(idToken) {
      const res = await this._request(
        "POST",
        "/api/v1/auth/google",
        {
          id_token: idToken,
          client_source: this.clientSource,
          device_id: this.deviceId
        },
        false
      );
      this.setSession(res);
      return res;
    }

    async devLogin(email, fullName) {
      const res = await this._request(
        "POST",
        "/api/v1/auth/dev-login",
        {
          email,
          full_name: fullName || null,
          client_source: this.clientSource,
          device_id: this.deviceId
        },
        false
      );
      this.setSession(res);
      return res;
    }

    async passwordLogin(username, password) {
      const res = await this._request(
        "POST",
        "/api/v1/auth/password-login",
        {
          username,
          password,
          client_source: this.clientSource,
          device_id: this.deviceId
        },
        false
      );
      this.setSession(res);
      return res;
    }

    createPcCode(idToken, codeChallenge) {
      return this._request(
        "POST",
        "/api/v1/auth/pc/code",
        {
          id_token: idToken,
          code_challenge: codeChallenge,
          client_source: this.clientSource,
          device_id: this.deviceId
        },
        false
      );
    }

    async exchangePcCode(code, codeVerifier) {
      const res = await this._request(
        "POST",
        "/api/v1/auth/pc/exchange",
        { code, code_verifier: codeVerifier },
        false
      );
      this.setSession(res);
      return res;
    }

    async refreshSession() {
      if (!this.refreshToken) {
        throw new MnSqlApiError(401, "missing_refresh_token", "Không có refresh token");
      }
      if (!this._refreshPromise) {
        this._refreshPromise = this._request(
          "POST",
          "/api/v1/auth/refresh",
          {
            refresh_token: this.refreshToken,
            client_source: this.clientSource,
            device_id: this.deviceId
          },
          false,
          true
        )
          .then((res) => {
            this.setSession(res);
            return res;
          })
          .finally(() => {
            this._refreshPromise = null;
          });
      }
      return this._refreshPromise;
    }

    async logout() {
      const rt = this.refreshToken;
      try {
        if (rt) {
          await this._request("POST", "/api/v1/auth/logout", { refresh_token: rt }, false, true);
        }
      } finally {
        this.clearSession();
      }
    }

    async getMe() {
      const res = await this._request("GET", "/api/v1/auth/me");
      if (res && res.user) {
        this.setUser(res.user);
      }
      return res;
    }

    listUsers() {
      return this._request("GET", "/api/v1/admin/users");
    }

    updateUser(userId, patch) {
      return this._request("PATCH", "/api/v1/admin/users/" + encodeURIComponent(userId), patch);
    }

    setUserPermissions(userId, permissions) {
      return this._request(
        "PUT",
        "/api/v1/admin/users/" + encodeURIComponent(userId) + "/permissions",
        { permissions }
      );
    }

    checkRbac(params) {
      const p = params || {};
      const q = new URLSearchParams({
        app_id: p.appId || this.appId,
        workflow_id: p.workflowId || "chinhuei_composite_7_steps",
        step_no: String(p.stepNo || 1),
        mode: p.mode || "operate"
      });
      return this._request("GET", "/api/v1/rbac/check?" + q.toString());
    }

    getStandardWorkflow() {
      return this._request("GET", "/api/v1/workflow/standard", undefined, false);
    }

    listWorkItems(filters) {
      const f = filters || {};
      const q = new URLSearchParams();
      if (f.app_id) q.set("app_id", f.app_id);
      if (f.status) q.set("status", f.status);
      if (f.limit) q.set("limit", String(f.limit));
      const qs = q.toString();
      return this._request("GET", "/api/v1/work-items" + (qs ? "?" + qs : ""));
    }

    createWorkItem(payload) {
      const body = Object.assign({ app_id: this.appId }, payload || {});
      return this._request("POST", "/api/v1/work-items", body);
    }

    getWorkItem(workItemId) {
      return this._request("GET", "/api/v1/work-items/" + encodeURIComponent(workItemId));
    }

    deleteWorkItem(workItemId) {
      return this._request("DELETE", "/api/v1/work-items/" + encodeURIComponent(workItemId));
    }

    deleteAllWorkItems() {
      return this._request("DELETE", "/api/v1/work-items");
    }

    deleteWorkflow(workflowId) {
      return this._request("DELETE", "/api/v1/workflows/" + encodeURIComponent(workflowId));
    }

    deleteQcRecord(qcRecordId) {
      return this._request("DELETE", "/api/v1/qc-records/" + encodeURIComponent(qcRecordId));
    }

    deleteWorkItemQcRecords(workItemId) {
      return this._request(
        "DELETE",
        "/api/v1/work-items/" + encodeURIComponent(workItemId) + "/qc-records"
      );
    }

    deleteAuditLog(auditLogId) {
      return this._request("DELETE", "/api/v1/audit-logs/" + encodeURIComponent(auditLogId));
    }

    deleteAuditLogs(workItemId) {
      const qs = workItemId ? "?work_item_id=" + encodeURIComponent(workItemId) : "";
      return this._request("DELETE", "/api/v1/audit-logs" + qs);
    }

    deleteAllSimulatedUsers() {
      return this._request("DELETE", "/api/v1/admin/simulated-users");
    }

    deleteUser(userId) {
      return this._request("DELETE", "/api/v1/admin/users/" + encodeURIComponent(userId));
    }

    performStepAction(workItemId, stepNo, payload) {
      const body = Object.assign(
        {
          app_id: this.appId,
          device_id: this.deviceId
        },
        payload || {}
      );
      return this._request(
        "POST",
        "/api/v1/work-items/" + encodeURIComponent(workItemId) + "/steps/" + Number(stepNo) + "/action",
        body
      );
    }

    listAuditLogs(workItemId, limit) {
      const q = new URLSearchParams();
      if (workItemId) q.set("work_item_id", workItemId);
      if (limit) q.set("limit", String(limit));
      const qs = q.toString();
      return this._request("GET", "/api/v1/audit-logs" + (qs ? "?" + qs : ""));
    }

    listWorkflows() {
      return this._request("GET", "/api/v1/workflows");
    }

    createWorkflow(payload) {
      return this._request("POST", "/api/v1/workflows", payload);
    }

    updateWorkflow(workflowId, payload) {
      return this._request("PUT", "/api/v1/workflows/" + encodeURIComponent(workflowId), payload);
    }

    qrCheckin(payload) {
      const body = Object.assign(
        {
          app_id: this.appId,
          device_id: this.deviceId
        },
        payload || {}
      );
      return this._request("POST", "/api/v1/qr/checkin", body);
    }

    seedSimulatedUsers() {
      return this._request("POST", "/api/v1/admin/simulated-users/seed", {});
    }

    createSimulatedUser(payload) {
      return this._request("POST", "/api/v1/admin/simulated-users", payload);
    }

    deleteSimulatedUser(userId) {
      return this._request(
        "DELETE",
        "/api/v1/admin/simulated-users/" + encodeURIComponent(userId)
      );
    }

    impersonateSimulatedUser(userId) {
      return this._request("POST", "/api/v1/admin/impersonate", { user_id: userId });
    }

    async syncDelta() {
      if (this._deltaPromise) {
        return this._deltaPromise;
      }
      this._deltaPromise = (async () => {
        const q = new URLSearchParams({
          workspace_id: this.workspaceId,
          since_seq: String(this.lastSeenSeq),
          limit: "200"
        });
        const res = await this._request("GET", "/api/v1/sync/delta?" + q.toString());
        const events = Array.isArray(res.events) ? res.events : [];
        for (const ev of events) {
          this.setLastSeenSeq(ev.seq);
          if (ev.event_type === "PERMISSION_UPDATED") {
            this._emit("permission_updated", ev);
          }
          this._emit("event", ev);
        }
        if (typeof res.latest_seq === "number" && res.latest_seq > this.lastSeenSeq && events.length === 0) {
          this.setLastSeenSeq(res.latest_seq);
        }
        this._emit("delta", res);
        return res;
      })().finally(() => {
        this._deltaPromise = null;
      });
      return this._deltaPromise;
    }

    connectRealtime() {
      if (!this.accessToken || typeof WebSocket === "undefined") {
        return;
      }
      this._manualDisconnect = false;
      this._clearTimers();

      if (this._ws && (this._ws.readyState === 0 || this._ws.readyState === 1)) {
        return;
      }

      const wsBase = this.baseUrl.replace(/^http:\/\//i, "ws://").replace(/^https:\/\//i, "wss://");
      const q = new URLSearchParams({
        workspace_id: this.workspaceId,
        app_id: this.appId,
        last_seen_seq: String(this.lastSeenSeq),
        token: this.accessToken
      });
      if (typeof window !== "undefined" && window.__MN_SQL_BRIDGE_TOKEN) {
        q.set("bridge_token", window.__MN_SQL_BRIDGE_TOKEN);
      }
      const wsUrl = wsBase + "/api/v1/sync/ws?" + q.toString();

      this._emit("connection", { state: "connecting", lastSeenSeq: this.lastSeenSeq });
      const ws = new WebSocket(wsUrl);
      this._ws = ws;

      ws.addEventListener("open", () => {
        this._reconnectAttempt = 0;
        this._emit("connection", { state: "connected", lastSeenSeq: this.lastSeenSeq });
        this._pingTimer = setInterval(() => {
          if (this._ws && this._ws.readyState === 1) {
            try {
              this._ws.send(JSON.stringify({ type: "PING", ts: new Date().toISOString() }));
            } catch (_) {}
          }
        }, 25000);
      });

      ws.addEventListener("message", (ev) => {
        let msg;
        try {
          msg = JSON.parse(ev.data);
        } catch (_) {
          return;
        }
        if (!msg || !msg.type) return;

        if (msg.type === "CONNECTED") {
          this._emit("connection", {
            state: "connected",
            currentSeq: msg.current_seq,
            lastSeenSeq: this.lastSeenSeq
          });
          if (typeof msg.current_seq === "number" && msg.current_seq > this.lastSeenSeq) {
            this.syncDelta().catch(() => {});
          }
        } else if (msg.type === "DELTA_REQUIRED") {
          this.syncDelta().catch(() => {});
        } else if (msg.type === "EVENT") {
          if (typeof msg.seq === "number" && msg.seq > this.lastSeenSeq + 1) {
            this.syncDelta().catch(() => {});
          } else {
            this.setLastSeenSeq(msg.seq);
            if (msg.event_type === "PERMISSION_UPDATED") {
              this._emit("permission_updated", msg);
            }
            this._emit("event", msg);
          }
        }
      });

      ws.addEventListener("close", () => {
        this._clearPing();
        if (this._ws === ws) {
          this._ws = null;
        }
        this._emit("connection", { state: "disconnected", lastSeenSeq: this.lastSeenSeq });
        if (!this._manualDisconnect && this.accessToken) {
          const delay = Math.min(15000, 1000 * Math.pow(2, this._reconnectAttempt));
          this._reconnectAttempt += 1;
          this._reconnectTimer = setTimeout(() => {
            this.connectRealtime();
          }, delay);
        }
      });

      ws.addEventListener("error", () => {
        this._emit("connection", { state: "error", lastSeenSeq: this.lastSeenSeq });
      });
    }

    disconnectRealtime() {
      this._manualDisconnect = true;
      this._clearTimers();
      if (this._ws) {
        try {
          this._ws.close(1000, "client_disconnect");
        } catch (_) {}
        this._ws = null;
      }
      this._emit("connection", { state: "disconnected", lastSeenSeq: this.lastSeenSeq });
    }

    _clearPing() {
      if (this._pingTimer) {
        clearInterval(this._pingTimer);
        this._pingTimer = null;
      }
    }

    _clearTimers() {
      this._clearPing();
      if (this._reconnectTimer) {
        clearTimeout(this._reconnectTimer);
        this._reconnectTimer = null;
      }
    }
  }

  return {
    MnSqlClient,
    MnSqlApiError
  };
});
