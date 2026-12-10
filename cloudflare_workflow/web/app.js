(function () {
  "use strict";
  if (window.__mnSqlAppBound) return;
  window.__mnSqlAppBound = true;

  const { MnSqlClient } = window.MnSqlSdk;

  const isDesktop = Boolean(window.__MN_SQL_DESKTOP && window.__MN_SQL_BRIDGE_TOKEN);
  const mountBase =
    !isDesktop && window.location.pathname.startsWith("/CH_Workflow")
      ? window.location.origin + "/CH_Workflow"
      : window.location.origin;

  const client = new MnSqlClient({
    baseUrl: mountBase,
    appId: isDesktop ? "chinhuei_door_studio" : "chinhuei_workflow_web",
    clientSource: window.__MN_SQL_CLIENT_SOURCE || "WEB"
  });
  if (isDesktop) {
    const sel = document.getElementById("appContextSelect");
    if (sel) sel.value = "chinhuei_door_studio";
  }

  const state = {
    authConfig: null,
    workflows: [],
    workItems: [],
    selectedWorkItemId: null,
    selectedDetail: null,
    adminUsers: [],
    editingUserId: null,
    qcTarget: null,
    activeTab: "workflow",
    editingWfId: null,
    wfDraftSteps: [],
    currentQrPayload: null,
    adminBackup: null,
    camStream: null,
    camLoopId: null,
    pendingDeepLinkQr: new URLSearchParams(window.location.search).get("qr") || ""
  };

  const el = (id) => document.getElementById(id);

  function escapeHtml(val) {
    return String(val == null ? "" : val)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function showToast(msg, kind) {
    const stack = el("toastStack");
    const div = document.createElement("div");
    div.className = "toast " + (kind || "");
    div.textContent = msg;
    stack.appendChild(div);
    setTimeout(() => div.remove(), 4800);
  }

  function canOperate(user, appId, workflowId, stepNo) {
    if (!user || user.status !== "ACTIVE") return false;
    if (user.role === "ADMIN") return true;
    if (user.role !== "OPERATOR" && user.role !== "MANAGER") return false;
    return (user.permissions || []).some(
      (p) =>
        (p.app_id === "*" || p.app_id === appId) &&
        (p.workflow_id === "*" || p.workflow_id === workflowId) &&
        p.step_no === stepNo &&
        p.can_operate
    );
  }

  function canQc(user, appId, workflowId, stepNo) {
    if (!user || user.status !== "ACTIVE") return false;
    if (user.role === "ADMIN") return true;
    if (user.role !== "QC" && user.role !== "MANAGER") return false;
    return (user.permissions || []).some(
      (p) =>
        (p.app_id === "*" || p.app_id === appId) &&
        (p.workflow_id === "*" || p.workflow_id === workflowId) &&
        p.step_no === stepNo &&
        p.can_qc
    );
  }

  function qrBaseUrl() {
    if (mountBase.startsWith("http://127.0.0.1")) {
      return mountBase + "/";
    }
    return mountBase + "/";
  }

  function buildQrLink(qrToken) {
    return qrBaseUrl() + "?qr=" + encodeURIComponent(qrToken);
  }

  function renderTopbar() {
    const user = client.user;
    el("seqBadge").textContent = String(client.lastSeenSeq || 0);

    const isActiveUser = Boolean(user && user.status === "ACTIVE");
    el("openQrScanBtn").classList.toggle("hidden", !isActiveUser);

    const showSimSwitcher =
      !isDesktop &&
      Boolean(
        state.adminBackup ||
          (user && user.status === "ACTIVE" && user.role === "ADMIN" && !user.is_simulated)
      );
    el("simSwitcherWrap").classList.toggle("hidden", !showSimSwitcher);

    if (state.adminBackup && user) {
      el("simBanner").classList.remove("hidden");
      el("simBannerText").textContent =
        "Đang đóng vai nhân viên mô phỏng: " +
        user.full_name +
        " (" +
        user.email +
        " · " +
        user.role +
        ") — Mọi thao tác & quét QR sẽ lưu ký dưới tên này.";
    } else {
      el("simBanner").classList.add("hidden");
    }

    if (user) {
      el("userPill").classList.remove("hidden");
      el("logoutBtn").classList.remove("hidden");
      el("userPill").innerHTML =
        escapeHtml(user.full_name || user.email) +
        ' <span class="badge badge-' +
        escapeHtml(user.status) +
        '">' +
        escapeHtml(user.role) +
        " v" +
        escapeHtml(user.permission_version) +
        "</span>";
    } else {
      el("userPill").classList.add("hidden");
      el("logoutBtn").classList.add("hidden");
    }
  }

  function renderSimSwitcherOptions() {
    const sel = el("simUserSelect");
    const sims = state.adminUsers.filter((u) => u.is_simulated);
    const currentId = client.user ? client.user.id : "";
    let opts = '<option value="__ADMIN__">[Admin gốc]</option>';
    for (const u of sims) {
      const selected = currentId === u.id ? " selected" : "";
      opts +=
        '<option value="' +
        escapeHtml(u.id) +
        '"' +
        selected +
        ">" +
        escapeHtml(u.full_name + " (" + u.role + ")") +
        "</option>";
    }
    sel.innerHTML = opts;
    if (!state.adminBackup) sel.value = "__ADMIN__";
  }

  function renderMainView() {
    renderTopbar();
    const user = client.user;
    const loggedIn = isDesktop ? Boolean(user) : Boolean(client.accessToken && user);
    if (!loggedIn) {
      el("authSection").classList.remove("hidden");
      el("pendingSection").classList.add("hidden");
      el("workspaceSection").classList.add("hidden");
      return;
    }

    el("authSection").classList.add("hidden");
    if (user.status !== "ACTIVE") {
      el("pendingSection").classList.remove("hidden");
      el("workspaceSection").classList.add("hidden");
      el("pendingMessage").textContent =
        "Tài khoản " +
        user.email +
        " đang ở trạng thái " +
        user.status +
        ". Vui lòng liên hệ Admin duyệt và cấp quyền.";
      return;
    }

    el("pendingSection").classList.add("hidden");
    el("workspaceSection").classList.remove("hidden");

    const isRealAdmin = user.role === "ADMIN" && !state.adminBackup;
    const isAdminOrMgr = user.role === "ADMIN" || user.role === "MANAGER";
    el("adminTabBtn").classList.toggle("hidden", !isRealAdmin);
    el("createOrderCard").classList.toggle("hidden", !isAdminOrMgr);
    if (el("clearAllOrdersBtn")) el("clearAllOrdersBtn").classList.toggle("hidden", !isAdminOrMgr);
    if (el("clearAllAuditBtn")) el("clearAllAuditBtn").classList.toggle("hidden", !isAdminOrMgr);

    if (!isRealAdmin && state.activeTab === "admin") {
      switchTab("workflow");
    }
  }

  function switchTab(tabName) {
    state.activeTab = tabName;
    document.querySelectorAll(".tab-btn").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.tab === tabName);
    });
    el("tabWorkflow").classList.toggle("hidden", tabName !== "workflow");
    el("tabAdmin").classList.toggle("hidden", tabName !== "admin");
    el("tabAudit").classList.toggle("hidden", tabName !== "audit");

    if (tabName === "admin") loadAdminUsers();
    if (tabName === "audit") loadGlobalAudit();
  }

  async function initGoogleButton() {
    if (isDesktop) {
      el("googleBtnHost").classList.add("hidden");
      el("pcGoogleBox").classList.remove("hidden");
      el("googleHint").textContent =
        "App PC sẽ mở trình duyệt mặc định để đăng nhập Gmail an toàn (PKCE) và lưu phiên vào OS Keyring.";
      return;
    }
    const cfg = state.authConfig;
    if (!cfg || !cfg.google_client_id) {
      el("googleHint").textContent = "Chưa cấu hình GOOGLE_CLIENT_ID.";
      return;
    }
    if (!window.google || !window.google.accounts || !window.google.accounts.id) {
      await new Promise((resolve) => {
        const s = document.createElement("script");
        s.src = "https://accounts.google.com/gsi/client";
        s.async = true;
        s.onload = resolve;
        s.onerror = resolve;
        document.head.appendChild(s);
      });
    }
    if (window.google && window.google.accounts && window.google.accounts.id) {
      window.google.accounts.id.initialize({
        client_id: cfg.google_client_id,
        callback: async (resp) => {
          try {
            state.adminBackup = null;
            await client.loginWithGoogle(resp.credential);
            showToast("Đăng nhập Gmail thành công", "ok");
            await afterAuthenticated();
          } catch (err) {
            showToast("Lỗi đăng nhập Google: " + err.message, "err");
          }
        }
      });
      el("googleBtnHost").innerHTML = "";
      window.google.accounts.id.renderButton(el("googleBtnHost"), {
        theme: "filled_blue",
        size: "large",
        width: 320
      });
      el("googleHint").textContent = "Origin hiện tại: " + window.location.origin;
    } else {
      el("googleHint").textContent = "Không tải được Google Sign-In SDK (kiểm tra mạng).";
    }
  }

  async function loadWorkflows() {
    if (!client.user || client.user.status !== "ACTIVE") return;
    try {
      const res = await client.listWorkflows();
      state.workflows = res.workflows || [];
      renderWorkflowSelects();
    } catch (_) {}
  }

  function renderWorkflowSelects() {
    const sel = el("workflowSelect");
    const prev = sel.value;
    sel.innerHTML = state.workflows
      .map(
        (w) =>
          '<option value="' +
          escapeHtml(w.id) +
          '">' +
          escapeHtml(w.name + " (" + w.step_count + " bước)") +
          "</option>"
      )
      .join("");
    if (prev && state.workflows.some((w) => w.id === prev)) {
      sel.value = prev;
    }

    const permWf = el("permWorkflowScope");
    if (permWf) {
      const prevPerm = permWf.value;
      permWf.innerHTML =
        '<option value="*">* (Tất cả quy trình)</option>' +
        state.workflows
          .map(
            (w) =>
              '<option value="' +
              escapeHtml(w.id) +
              '">' +
              escapeHtml(w.name + " (" + w.step_count + " bước)") +
              "</option>"
          )
          .join("");
      if (prevPerm) permWf.value = prevPerm;
    }
  }

  async function loadWorkItems() {
    if (!client.user || client.user.status !== "ACTIVE") return;
    const res = await client.listWorkItems({ limit: 50 });
    state.workItems = res.work_items || [];
    if (typeof res.latest_seq === "number") {
      client.setLastSeenSeq(res.latest_seq);
      el("seqBadge").textContent = String(client.lastSeenSeq);
    }
    renderOrderList();
    if (!state.selectedWorkItemId && state.workItems.length > 0) {
      await selectWorkItem(state.workItems[0].id);
    } else if (state.selectedWorkItemId) {
      const stillExists = state.workItems.some((item) => item.id === state.selectedWorkItemId);
      if (stillExists) {
        await selectWorkItem(state.selectedWorkItemId);
      } else {
        state.selectedWorkItemId = state.workItems[0] ? state.workItems[0].id : null;
        state.selectedDetail = null;
        if (state.selectedWorkItemId) {
          await selectWorkItem(state.selectedWorkItemId);
        } else {
          renderOrderDetail();
        }
      }
    }
  }

  function canDeleteWorkItem() {
    return !!(client.user && (client.user.role === "ADMIN" || client.user.role === "MANAGER"));
  }

  function renderOrderList() {
    const host = el("orderList");
    if (state.workItems.length === 0) {
      host.innerHTML = '<div class="muted">Chưa có lệnh sản xuất nào.</div>';
      return;
    }
    const allowDelete = canDeleteWorkItem();
    host.innerHTML = state.workItems
      .map((item) => {
        const active = item.id === state.selectedWorkItemId ? " active" : "";
        const delBtn = allowDelete
          ? '<button type="button" class="btn btn-danger btn-sm order-del-btn" data-id="' +
            escapeHtml(item.id) +
            '" data-code="' +
            escapeHtml(item.code) +
            '">Xóa</button>'
          : "";
        return (
          '<div class="order-item' +
          active +
          '" role="button" tabindex="0" data-id="' +
          escapeHtml(item.id) +
          '">' +
          '<div class="row-between"><strong>' +
          escapeHtml(item.code) +
          '</strong><div class="row-gap-sm"><span class="badge badge-' +
          escapeHtml(item.status) +
          '">' +
          escapeHtml(item.status) +
          "</span>" +
          delBtn +
          "</div></div>" +
          "<div>" +
          escapeHtml(item.title) +
          "</div>" +
          '<div class="muted">Bước: B' +
          escapeHtml(item.current_step) +
          " · " +
          escapeHtml(item.workflow_id) +
          "</div></div>"
        );
      })
      .join("");

    host.querySelectorAll(".order-item").forEach((card) => {
      card.addEventListener("click", () => selectWorkItem(card.dataset.id));
      card.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          selectWorkItem(card.dataset.id);
        }
      });
    });

    host.querySelectorAll(".order-del-btn").forEach((btn) => {
      btn.addEventListener("click", async (e) => {
        e.stopPropagation();
        const id = btn.dataset.id;
        const code = btn.dataset.code || id;
        if (!window.confirm('Xác nhận xóa lệnh "' + code + '" khỏi danh sách?')) {
          return;
        }
        btn.disabled = true;
        try {
          await client.deleteWorkItem(id);
          if (state.selectedWorkItemId === id) {
            state.selectedWorkItemId = null;
            state.selectedDetail = null;
            renderOrderDetail();
          }
          showToast('Đã xóa lệnh "' + code + '".', "ok");
          await loadWorkItems();
          if (state.activeTab === "audit") {
            await loadGlobalAudit();
          }
        } catch (err) {
          btn.disabled = false;
          showToast(err.message || String(err), "err");
        }
      });
    });
  }

  async function selectWorkItem(id) {
    state.selectedWorkItemId = id;
    renderOrderList();
    try {
      const res = await client.getWorkItem(id);
      state.selectedDetail = res.detail;
      if (typeof res.latest_seq === "number") {
        client.setLastSeenSeq(res.latest_seq);
        el("seqBadge").textContent = String(client.lastSeenSeq);
      }
      renderOrderDetail();
    } catch (err) {
      showToast("Không tải được chi tiết lệnh: " + err.message, "err");
    }
  }

  function renderOrderDetail() {
    const detail = state.selectedDetail;
    if (!detail) {
      el("emptyDetailHint").classList.remove("hidden");
      el("orderDetailPanel").classList.add("hidden");
      return;
    }
    el("emptyDetailHint").classList.add("hidden");
    el("orderDetailPanel").classList.remove("hidden");

    const wi = detail.work_item;
    const user = client.user;
    const closed = wi.status === "COMPLETED" || wi.status === "CANCELLED";

    el("detailTitle").textContent = wi.code + " — " + wi.title;
    el("detailMeta").textContent =
      "Quy trình: " +
      wi.workflow_id +
      " (" +
      detail.steps.length +
      " bước) | Hiện tại: B" +
      wi.current_step +
      (wi.external_ref ? " | Ref: " + wi.external_ref : "") +
      " | v" +
      wi.version;
    el("detailStatusBadge").className = "badge badge-" + wi.status;
    el("detailStatusBadge").textContent = wi.status;

    const stepsHtml = detail.steps
      .map((s) => {
        const allowOp = !closed && canOperate(user, client.appId, wi.workflow_id, s.step_no);
        const allowQc = !closed && canQc(user, client.appId, wi.workflow_id, s.step_no);
        const allowMgr = !closed && user && (user.role === "ADMIN" || user.role === "MANAGER");

        let actions = "";
        if ((s.status === "READY" || s.status === "REWORK") && allowOp) {
          actions +=
            '<button class="btn btn-primary btn-sm step-act-btn" data-step="' +
            s.step_no +
            '" data-ver="' +
            s.version +
            '" data-act="START">Bắt đầu</button>';
        }
        if (s.status === "IN_PROGRESS" && allowOp) {
          actions +=
            '<button class="btn btn-ok btn-sm step-act-btn" data-step="' +
            s.step_no +
            '" data-ver="' +
            s.version +
            '" data-act="FINISH">Hoàn thành → QC</button>';
        }
        if (s.status === "WAITING_QC" && allowQc) {
          actions +=
            '<button class="btn btn-warn btn-sm step-qc-btn" data-step="' +
            s.step_no +
            '" data-ver="' +
            s.version +
            '" data-title="' +
            escapeHtml(s.code + " - " + s.title) +
            '">Kiểm QC</button>';
        }
        if (s.status === "BLOCKED_DEFECT" && allowMgr) {
          actions +=
            '<button class="btn btn-danger btn-sm step-resolve-btn" data-step="' +
            s.step_no +
            '" data-ver="' +
            s.version +
            '">Mở khóa lỗi</button>';
        }
        if (s.qr_token) {
          actions +=
            '<button class="btn btn-sm step-qr-btn" data-token="' +
            escapeHtml(s.qr_token) +
            '" data-title="' +
            escapeHtml(wi.code + " · " + s.code + " - " + s.title) +
            '">QR</button>';
        }

        return (
          '<div class="step-card status-' +
          escapeHtml(s.status) +
          '">' +
          '<div class="row-between"><strong>' +
          escapeHtml(s.code) +
          " · " +
          escapeHtml(s.title) +
          '</strong><span class="badge badge-' +
          escapeHtml(s.status) +
          '">' +
          escapeHtml(s.status) +
          "</span></div>" +
          '<div class="muted">Lần: ' +
          escapeHtml(s.attempt_no) +
          " · v" +
          escapeHtml(s.version) +
          (s.requires_qc ? " · Có QC" : " · Tự động qua") +
          "</div>" +
          (s.last_operator_email
            ? '<div class="muted">Người làm: ' + escapeHtml(s.last_operator_email) + "</div>"
            : "") +
          (s.last_qc_result
            ? '<div class="muted">QC: <span class="badge badge-' +
              escapeHtml(s.last_qc_result) +
              '">' +
              escapeHtml(s.last_qc_result) +
              "</span> " +
              escapeHtml(s.last_qc_note || "") +
              "</div>"
            : "") +
          '<div style="display:flex;gap:6px;flex-wrap:wrap;margin-top:auto">' +
          actions +
          "</div></div>"
        );
      })
      .join("");
    el("stepsGrid").innerHTML = stepsHtml;

    el("stepsGrid").querySelectorAll(".step-act-btn").forEach((btn) => {
      btn.addEventListener("click", () =>
        runStepAction(Number(btn.dataset.step), Number(btn.dataset.ver), {
          action: btn.dataset.act
        })
      );
    });
    el("stepsGrid").querySelectorAll(".step-qc-btn").forEach((btn) => {
      btn.addEventListener("click", () =>
        openQcModal(Number(btn.dataset.step), Number(btn.dataset.ver), btn.dataset.title)
      );
    });
    el("stepsGrid").querySelectorAll(".step-resolve-btn").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const note = window.prompt("Nhập hướng xử lý mở khóa lỗi DEFECT:");
        if (!note || !note.trim()) return;
        await runStepAction(Number(btn.dataset.step), Number(btn.dataset.ver), {
          action: "RESOLVE_DEFECT",
          note: note.trim()
        });
      });
    });
    el("stepsGrid").querySelectorAll(".step-qr-btn").forEach((btn) => {
      btn.addEventListener("click", () => openQrViewModal(btn.dataset.token, btn.dataset.title));
    });

    const allowDelete = canDeleteWorkItem();
    if (el("clearDetailQcBtn")) el("clearDetailQcBtn").classList.toggle("hidden", !allowDelete);
    if (el("clearDetailAuditBtn")) el("clearDetailAuditBtn").classList.toggle("hidden", !allowDelete);

    el("detailQcBody").innerHTML = detail.qc_records
      .map(
        (q) =>
          "<tr><td>B" +
          escapeHtml(q.step_no) +
          "</td><td>" +
          escapeHtml(q.attempt_no) +
          '</td><td><span class="badge badge-' +
          escapeHtml(q.result) +
          '">' +
          escapeHtml(q.result) +
          "</span>" +
          (q.defect_code ? " <code>" + escapeHtml(q.defect_code) + "</code>" : "") +
          "</td><td>" +
          escapeHtml(q.note) +
          "</td><td>" +
          escapeHtml(q.inspector_email) +
          "</td><td>" +
          (allowDelete
            ? '<button type="button" class="btn btn-danger btn-sm qc-del-btn" data-id="' +
              escapeHtml(q.id) +
              '">Xóa</button>'
            : "-") +
          "</td></tr>"
      )
      .join("");

    el("detailQcBody").querySelectorAll(".qc-del-btn").forEach((btn) => {
      btn.addEventListener("click", async () => {
        if (!window.confirm("Xác nhận xóa bản ghi QC này?")) return;
        btn.disabled = true;
        try {
          await client.deleteQcRecord(btn.dataset.id);
          showToast("Đã xóa bản ghi QC", "ok");
          if (state.selectedWorkItemId) await selectWorkItem(state.selectedWorkItemId);
        } catch (err) {
          btn.disabled = false;
          showToast("Lỗi xóa QC: " + err.message, "err");
        }
      });
    });

    el("detailAuditBody").innerHTML = detail.audit_logs
      .slice()
      .reverse()
      .map(
        (a) =>
          "<tr><td><strong>" +
          escapeHtml(a.action) +
          "</strong></td><td>" +
          (a.step_no ? "B" + escapeHtml(a.step_no) : "-") +
          "</td><td>" +
          escapeHtml(a.actor_name + " (" + a.actor_email + ")") +
          "</td><td>" +
          escapeHtml(a.client_source) +
          (a.device_id ? " (" + escapeHtml(a.device_id) + ")" : "") +
          "</td><td>" +
          escapeHtml(a.note || "") +
          "</td><td>" +
          (allowDelete
            ? '<button type="button" class="btn btn-danger btn-sm aud-del-btn" data-id="' +
              escapeHtml(a.id) +
              '">Xóa</button>'
            : "-") +
          "</td></tr>"
      )
      .join("");

    el("detailAuditBody").querySelectorAll(".aud-del-btn").forEach((btn) => {
      btn.addEventListener("click", async () => {
        if (!window.confirm("Xác nhận xóa dòng nhật ký thao tác này?")) return;
        btn.disabled = true;
        try {
          await client.deleteAuditLog(btn.dataset.id);
          showToast("Đã xóa dòng nhật ký", "ok");
          if (state.selectedWorkItemId) await selectWorkItem(state.selectedWorkItemId);
          if (state.activeTab === "audit") await loadGlobalAudit();
        } catch (err) {
          btn.disabled = false;
          showToast("Lỗi xóa log: " + err.message, "err");
        }
      });
    });
  }

  async function runStepAction(stepNo, expectedVersion, actionPayload) {
    if (!state.selectedWorkItemId) return;
    try {
      const payload = Object.assign({ expected_version: expectedVersion }, actionPayload);
      const res = await client.performStepAction(state.selectedWorkItemId, stepNo, payload);
      state.selectedDetail = res.detail;
      if (typeof res.seq === "number") client.setLastSeenSeq(res.seq);
      renderTopbar();
      renderOrderDetail();
      await loadWorkItems();
      showToast("Đã cập nhật B" + stepNo + " (seq " + res.seq + ")", "ok");
    } catch (err) {
      if (err.status === 409 && err.data && err.data.detail) {
        state.selectedDetail = err.data.detail;
        renderOrderDetail();
        showToast("Xung đột đồng thời (409): dữ liệu vừa được người khác cập nhật!", "warn");
      } else {
        showToast("Thao tác thất bại: " + err.message, "err");
      }
    }
  }

  function openQcModal(stepNo, expectedVersion, title) {
    state.qcTarget = { stepNo, expectedVersion };
    el("qcModalTitle").textContent = "Kiểm định QC — " + title;
    el("qcResultSelect").value = "PASS";
    el("qcDefectCodeInput").value = "";
    el("qcNoteInput").value = "";
    el("qcDefectCodeField").classList.add("hidden");
    el("qcModal").classList.remove("hidden");
  }

  // --- Workflow Settings Modal (Custom 1..20 steps) ---
  function openWorkflowModal(prefillId) {
    renderWorkflowEditSelect(prefillId || el("workflowSelect").value || "chinhuei_composite_7_steps");
    el("workflowModal").classList.remove("hidden");
  }

  function renderWorkflowEditSelect(selectedId) {
    const sel = el("wfEditSelect");
    sel.innerHTML = state.workflows
      .map(
        (w) =>
          '<option value="' +
          escapeHtml(w.id) +
          '">' +
          escapeHtml(w.name + " [" + w.id + "] (" + w.step_count + " bước)") +
          "</option>"
      )
      .join("");
    if (selectedId && state.workflows.some((w) => w.id === selectedId)) {
      sel.value = selectedId;
      loadWfIntoEditor(selectedId);
    } else if (state.workflows.length > 0) {
      loadWfIntoEditor(state.workflows[0].id);
    }
  }

  function loadWfIntoEditor(wfId) {
    const wf = state.workflows.find((w) => w.id === wfId);
    if (!wf) return;
    state.editingWfId = wf.id;
    el("wfNameInput").value = wf.name || "";
    el("wfDescInput").value = wf.description || "";
    if (el("wfDeleteBtn")) {
      const canDelWf = !wf.is_default && wf.id !== "chinhuei_composite_7_steps";
      el("wfDeleteBtn").classList.toggle("hidden", !canDelWf);
    }
    state.wfDraftSteps = (wf.steps || []).map((s) => ({
      code: s.code,
      title: s.title,
      requires_qc: Boolean(s.requires_qc)
    }));
    renderWfStepsEditor();
  }

  function renderWfStepsEditor() {
    el("wfCountLabel").textContent = String(state.wfDraftSteps.length);
    el("wfStepsEditor").innerHTML = state.wfDraftSteps
      .map(
        (s, idx) =>
          '<div class="wf-step-row" data-idx="' +
          idx +
          '">' +
          '<input class="wf-step-code" value="' +
          escapeHtml(s.code) +
          '" placeholder="Mã" />' +
          '<input class="wf-step-title" value="' +
          escapeHtml(s.title) +
          '" placeholder="Tên công đoạn" />' +
          '<label class="inline-chk"><input type="checkbox" class="wf-step-qc"' +
          (s.requires_qc ? " checked" : "") +
          " /> Cần QC</label>" +
          '<div style="display:flex;gap:4px">' +
          '<button type="button" class="btn btn-sm wf-up">↑</button>' +
          '<button type="button" class="btn btn-sm wf-dn">↓</button>' +
          '<button type="button" class="btn btn-danger btn-sm wf-del">✕</button>' +
          "</div></div>"
      )
      .join("");

    el("wfStepsEditor")
      .querySelectorAll(".wf-step-row")
      .forEach((row) => {
        const idx = Number(row.dataset.idx);
        row.querySelector(".wf-step-code").addEventListener("input", (e) => {
          state.wfDraftSteps[idx].code = e.target.value;
        });
        row.querySelector(".wf-step-title").addEventListener("input", (e) => {
          state.wfDraftSteps[idx].title = e.target.value;
        });
        row.querySelector(".wf-step-qc").addEventListener("change", (e) => {
          state.wfDraftSteps[idx].requires_qc = e.target.checked;
        });
        row.querySelector(".wf-up").addEventListener("click", () => {
          if (idx <= 0) return;
          const tmp = state.wfDraftSteps[idx - 1];
          state.wfDraftSteps[idx - 1] = state.wfDraftSteps[idx];
          state.wfDraftSteps[idx] = tmp;
          renderWfStepsEditor();
        });
        row.querySelector(".wf-dn").addEventListener("click", () => {
          if (idx >= state.wfDraftSteps.length - 1) return;
          const tmp = state.wfDraftSteps[idx + 1];
          state.wfDraftSteps[idx + 1] = state.wfDraftSteps[idx];
          state.wfDraftSteps[idx] = tmp;
          renderWfStepsEditor();
        });
        row.querySelector(".wf-del").addEventListener("click", () => {
          if (state.wfDraftSteps.length <= 1) {
            showToast("Quy trình phải có ít nhất 1 bước", "warn");
            return;
          }
          state.wfDraftSteps.splice(idx, 1);
          renderWfStepsEditor();
        });
      });
  }

  // --- QR Display & QR Check-in Scanner ---
  function openQrViewModal(qrToken, title) {
    const link = buildQrLink(qrToken);
    state.currentQrPayload = { qrToken, link, title };
    el("qrViewTitle").textContent = title || "Mã QR xác nhận";
    el("qrViewSub").textContent =
      "Quét bằng Camera điện thoại hoặc bấm Quét xác nhận ngay để lưu ký người dùng hiện tại.";
    el("qrTokenText").textContent = link;
    try {
      el("qrSvgHost").innerHTML = window.MnQrSvg.toSvg(link, 220);
    } catch (err) {
      el("qrSvgHost").textContent = "Lỗi tạo QR SVG: " + err.message;
    }
    el("qrViewModal").classList.remove("hidden");
  }

  async function executeQrCheckin(qrCode, mode, defectCode, note) {
    try {
      const res = await client.qrCheckin({
        qr_code: qrCode,
        mode: mode || "AUTO",
        defect_code: defectCode || null,
        note: note || null
      });
      if (res.requires_qc_choice) {
        el("qrScanModal").classList.add("hidden");
        el("qrViewModal").classList.add("hidden");
        stopQrCamera();
        state.selectedWorkItemId = res.work_item_id;
        state.selectedDetail = res.detail;
        renderOrderDetail();
        openQcModal(
          res.step_no,
          res.step.version,
          res.step.code + " · " + res.step.title + " (Quét QR)"
        );
        return;
      }

      if (res.detail) {
        state.selectedWorkItemId = res.detail.work_item.id;
        state.selectedDetail = res.detail;
        renderOrderDetail();
      }
      if (typeof res.seq === "number") client.setLastSeenSeq(res.seq);
      renderTopbar();
      await loadWorkItems();
      const signer = res.signed_by ? res.signed_by.name + " (" + res.signed_by.email + ")" : "";
      showToast("QR Check-in [" + res.action_performed + "] đã lưu ký: " + signer, "ok");
      el("qrScanModal").classList.add("hidden");
      el("qrViewModal").classList.add("hidden");
      stopQrCamera();
    } catch (err) {
      showToast("Quét QR thất bại: " + err.message, "err");
    }
  }

  function openQrScanModal(prefillCode) {
    const user = client.user;
    el("qrSignerInfo").textContent = user
      ? "Người ký xác nhận hiện tại: " + user.full_name + " (" + user.email + " · " + user.role + ")"
      : "";
    el("qrManualInput").value = prefillCode || "";
    el("qrModeSelect").value = "AUTO";
    el("qrScanDefectField").classList.add("hidden");
    el("qrScanDefectInput").value = "";
    el("qrScanNoteInput").value = "";
    el("qrCamStatus").textContent = "";
    el("qrScanModal").classList.remove("hidden");
    setTimeout(() => el("qrManualInput").focus(), 50);
  }

  async function startQrCamera() {
    if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
      el("qrCamStatus").textContent = "Trình duyệt không hỗ trợ Camera.";
      return;
    }
    if (typeof window.BarcodeDetector === "undefined") {
      el("qrCamStatus").textContent = "WebView/trình duyệt chưa có BarcodeDetector — dùng ô nhập hoặc máy quét USB.";
      return;
    }
    try {
      const detector = new window.BarcodeDetector({ formats: ["qr_code"] });
      const stream = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: "environment" }
      });
      state.camStream = stream;
      const video = el("qrCamVideo");
      video.srcObject = stream;
      video.classList.remove("hidden");
      await video.play();
      el("qrCamStatus").textContent = "Đang soi camera... đưa mã QR vào khung hình.";

      const tick = async () => {
        if (!state.camStream) return;
        try {
          const codes = await detector.detect(video);
          if (codes && codes.length > 0 && codes[0].rawValue) {
            const raw = codes[0].rawValue;
            el("qrManualInput").value = raw;
            stopQrCamera();
            await executeQrCheckin(raw, el("qrModeSelect").value);
            return;
          }
        } catch (_) {}
        state.camLoopId = requestAnimationFrame(tick);
      };
      state.camLoopId = requestAnimationFrame(tick);
    } catch (err) {
      el("qrCamStatus").textContent = "Không mở được camera: " + err.message;
    }
  }

  function stopQrCamera() {
    if (state.camLoopId) {
      cancelAnimationFrame(state.camLoopId);
      state.camLoopId = null;
    }
    if (state.camStream) {
      for (const t of state.camStream.getTracks()) t.stop();
      state.camStream = null;
    }
    const video = el("qrCamVideo");
    if (video) {
      video.srcObject = null;
      video.classList.add("hidden");
    }
  }

  // --- Admin & Simulated Staff ---
  async function loadAdminUsers() {
    try {
      const res = await client.listUsers();
      state.adminUsers = res.users || [];
      renderSimSwitcherOptions();
      if (state.activeTab === "admin") {
        renderAdminUsers();
      }
    } catch (err) {
      if (state.activeTab === "admin") {
        showToast("Không tải được danh sách người dùng: " + err.message, "err");
      }
    }
  }

  function renderAdminUsers() {
    el("adminUsersBody").innerHTML = state.adminUsers
      .map((u) => {
        const roles = ["ADMIN", "MANAGER", "OPERATOR", "QC", "VIEWER"]
          .map(
            (r) =>
              '<option value="' +
              r +
              '"' +
              (u.role === r ? " selected" : "") +
              ">" +
              r +
              "</option>"
          )
          .join("");
        const statuses = ["PENDING", "ACTIVE", "SUSPENDED"]
          .map(
            (s) =>
              '<option value="' +
              s +
              '"' +
              (u.status === s ? " selected" : "") +
              ">" +
              s +
              "</option>"
          )
          .join("");
        const simTag = u.is_simulated
          ? ' <span class="badge badge-PENDING">MÔ PHỎNG</span>'
          : "";
        return (
          '<tr data-uid="' +
          escapeHtml(u.id) +
          '">' +
          "<td><strong>" +
          escapeHtml(u.full_name) +
          "</strong>" +
          simTag +
          '<div class="muted">' +
          escapeHtml(u.email) +
          "</div></td>" +
          '<td><select class="adm-status" style="width:auto">' +
          statuses +
          "</select></td>" +
          '<td><select class="adm-role" style="width:auto">' +
          roles +
          "</select></td>" +
          "<td>v" +
          escapeHtml(u.permission_version) +
          "</td>" +
          '<td style="display:flex;gap:6px;flex-wrap:wrap">' +
          '<button type="button" class="btn btn-primary btn-sm adm-save-user">Lưu Role</button>' +
          '<button type="button" class="btn btn-sm adm-edit-perms">Quyền bước</button>' +
          (u.is_simulated
            ? '<button type="button" class="btn btn-warn btn-sm adm-impersonate">Đóng vai</button>' +
              '<button type="button" class="btn btn-danger btn-sm adm-del-sim">Xóa</button>'
            : client.user && u.id !== client.user.id
              ? '<button type="button" class="btn btn-danger btn-sm adm-del-user">Xóa tài khoản</button>'
              : "") +
          "</td></tr>"
        );
      })
      .join("");

    el("adminUsersBody")
      .querySelectorAll(".adm-save-user")
      .forEach((btn) => {
        btn.addEventListener("click", async () => {
          const tr = btn.closest("tr");
          const uid = tr.dataset.uid;
          const status = tr.querySelector(".adm-status").value;
          const role = tr.querySelector(".adm-role").value;
          try {
            await client.updateUser(uid, { status, role });
            showToast("Đã cập nhật tài khoản", "ok");
            await loadAdminUsers();
          } catch (err) {
            showToast("Lỗi cập nhật user: " + err.message, "err");
          }
        });
      });

    el("adminUsersBody")
      .querySelectorAll(".adm-edit-perms")
      .forEach((btn) => {
        btn.addEventListener("click", () => {
          openPermEditor(btn.closest("tr").dataset.uid);
        });
      });

    el("adminUsersBody")
      .querySelectorAll(".adm-impersonate")
      .forEach((btn) => {
        btn.addEventListener("click", () => switchToSimulatedUser(btn.closest("tr").dataset.uid));
      });

    el("adminUsersBody")
      .querySelectorAll(".adm-del-sim")
      .forEach((btn) => {
        btn.addEventListener("click", async () => {
          const uid = btn.closest("tr").dataset.uid;
          if (!window.confirm("Xác nhận xóa nhân viên mô phỏng này?")) return;
          try {
            await client.deleteSimulatedUser(uid);
            showToast("Đã xóa nhân viên mô phỏng", "ok");
            await loadAdminUsers();
          } catch (err) {
            showToast("Lỗi xóa nhân viên mô phỏng: " + err.message, "err");
          }
        });
      });

    el("adminUsersBody")
      .querySelectorAll(".adm-del-user")
      .forEach((btn) => {
        btn.addEventListener("click", async () => {
          const uid = btn.closest("tr").dataset.uid;
          if (!window.confirm("Xác nhận xóa tài khoản và phiên đăng nhập của người dùng này?")) {
            return;
          }
          try {
            await client.deleteUser(uid);
            if (state.editingUserId === uid) {
              state.editingUserId = null;
              el("permEditorCard").classList.add("hidden");
            }
            showToast("Đã xóa tài khoản", "ok");
            await loadAdminUsers();
          } catch (err) {
            showToast("Lỗi xóa tài khoản: " + err.message, "err");
          }
        });
      });
  }

  function openPermEditor(userId) {
    const user = state.adminUsers.find((u) => u.id === userId);
    if (!user) return;
    state.editingUserId = userId;
    el("permEditorCard").classList.remove("hidden");
    el("permEditorTitle").textContent = "Cấp quyền bước cho: " + user.full_name + " (" + user.email + ")";
    renderPermGrid();
  }

  function renderPermGrid() {
    const user = state.adminUsers.find((u) => u.id === state.editingUserId);
    if (!user) return;
    const scope = el("permAppScope").value;
    const wfScope = el("permWorkflowScope").value || "*";

    let stepList = [];
    if (wfScope === "*") {
      const maxSteps = Math.max(7, ...state.workflows.map((w) => w.step_count || 7));
      for (let i = 1; i <= maxSteps; i++) {
        stepList.push({ step_no: i, code: "B" + i, title: "Bước " + i });
      }
    } else {
      const wf = state.workflows.find((w) => w.id === wfScope);
      stepList = wf ? wf.steps : [];
    }

    el("permGrid").innerHTML = stepList
      .map((st) => {
        const existing = (user.permissions || []).find(
          (p) => p.app_id === scope && p.workflow_id === wfScope && p.step_no === st.step_no
        );
        return (
          '<div class="perm-cell" data-step="' +
          st.step_no +
          '">' +
          "<strong>" +
          escapeHtml(st.code) +
          " · " +
          escapeHtml(st.title) +
          "</strong>" +
          '<label><input type="checkbox" class="perm-op"' +
          (existing && existing.can_operate ? " checked" : "") +
          " /> Thao tác (Operate)</label>" +
          '<label><input type="checkbox" class="perm-qc"' +
          (existing && existing.can_qc ? " checked" : "") +
          " /> Kiểm định (QC)</label>" +
          "</div>"
        );
      })
      .join("");
  }

  async function switchToSimulatedUser(userId) {
    if (userId === "__ADMIN__") {
      if (!state.adminBackup) return;
      client.setSession(state.adminBackup);
      state.adminBackup = null;
      await afterAuthenticated();
      showToast("Đã quay lại tài khoản Admin gốc", "ok");
      return;
    }

    if (!state.adminBackup) {
      state.adminBackup = {
        access_token: client.accessToken,
        refresh_token: client.refreshToken,
        user: client.user
      };
    }

    try {
      const res = await client.impersonateSimulatedUser(userId);
      client.setSession({
        access_token: res.access_token,
        refresh_token: "",
        user: res.user
      });
      await afterAuthenticated();
      showToast("Đang đóng vai: " + res.user.full_name, "warn");
    } catch (err) {
      showToast("Không đóng vai được: " + err.message, "err");
    }
  }

  async function loadGlobalAudit() {
    try {
      const res = await client.listAuditLogs(null, 100);
      const allowDelete = canDeleteWorkItem();
      el("globalAuditBody").innerHTML = (res.audit_logs || [])
        .map(
          (a) =>
            "<tr><td>" +
            escapeHtml(a.created_at) +
            "</td><td><strong>" +
            escapeHtml(a.action) +
            "</strong></td><td>" +
            escapeHtml(a.work_item_id || "-") +
            (a.step_no ? " / B" + escapeHtml(a.step_no) : "") +
            "</td><td>" +
            escapeHtml(a.actor_name + " (" + a.actor_email + " · " + a.actor_role_snapshot + ")") +
            "</td><td>" +
            escapeHtml(a.client_source) +
            (a.device_id ? " · " + escapeHtml(a.device_id) : "") +
            "</td><td>" +
            escapeHtml(a.note || "") +
            "</td><td>" +
            (allowDelete
              ? '<button type="button" class="btn btn-danger btn-sm global-aud-del-btn" data-id="' +
                escapeHtml(a.id) +
                '">Xóa</button>'
              : "-") +
            "</td></tr>"
        )
        .join("");

      el("globalAuditBody").querySelectorAll(".global-aud-del-btn").forEach((btn) => {
        btn.addEventListener("click", async () => {
          if (!window.confirm("Xác nhận xóa dòng nhật ký này?")) return;
          btn.disabled = true;
          try {
            await client.deleteAuditLog(btn.dataset.id);
            showToast("Đã xóa dòng nhật ký", "ok");
            await loadGlobalAudit();
            if (state.selectedWorkItemId) await selectWorkItem(state.selectedWorkItemId);
          } catch (err) {
            btn.disabled = false;
            showToast("Lỗi xóa nhật ký: " + err.message, "err");
          }
        });
      });
    } catch (err) {
      showToast("Không tải được audit log: " + err.message, "err");
    }
  }

  async function afterAuthenticated() {
    renderMainView();
    if (client.user && client.user.status === "ACTIVE") {
      client.connectRealtime();
      await loadWorkflows();
      if (!isDesktop && client.user.role === "ADMIN" && !client.user.is_simulated) {
        await loadAdminUsers();
      } else if (state.adminBackup) {
        renderSimSwitcherOptions();
      }
      await loadWorkItems();

      if (state.pendingDeepLinkQr) {
        const qr = state.pendingDeepLinkQr;
        state.pendingDeepLinkQr = "";
        const cleanUrl = window.location.pathname;
        window.history.replaceState({}, "", cleanUrl);
        openQrScanModal(qr);
      }
    }
  }

  client.on("connection", (info) => {
    const dot = el("wsDot");
    dot.className = "dot " + (info.state || "disconnected");
    el("wsLabel").textContent =
      info.state === "connected"
        ? "Live"
        : info.state === "connecting"
          ? "Đang nối..."
          : "Offline";
    el("seqBadge").textContent = String(client.lastSeenSeq || 0);
  });

  client.on("event", async (ev) => {
    el("seqBadge").textContent = String(client.lastSeenSeq || 0);
    const actorEmail = ev.actor && ev.actor.email ? ev.actor.email : "";
    const src = ev.client_source || "";
    showToast(
      "[Sync #" + ev.seq + "] " + ev.event_type + " · " + actorEmail + " (" + src + ")",
      "ok"
    );

    if (ev.event_type === "WORKFLOW_UPDATED") {
      await loadWorkflows();
      return;
    }

    if (ev.event_type === "PERMISSION_UPDATED" && client.user && ev.entity_id === client.user.id) {
      await client.getMe().catch(() => {});
      renderMainView();
      if (state.selectedDetail) renderOrderDetail();
      return;
    }

    if (
      ev.event_type === "WORK_ITEM_CREATED" ||
      ev.event_type === "WORK_ITEM_DELETED" ||
      ev.event_type === "STEP_UPDATED" ||
      ev.event_type === "QC_SUBMITTED" ||
      ev.event_type === "QC_DELETED" ||
      ev.event_type === "AUDIT_LOG_DELETED" ||
      ev.event_type === "DEFECT_RESOLVED"
    ) {
      if (
        ev.event_type === "WORK_ITEM_DELETED" &&
        (ev.entity_id === "*" || state.selectedWorkItemId === ev.entity_id)
      ) {
        state.selectedWorkItemId = null;
        state.selectedDetail = null;
        renderOrderDetail();
      }
      await loadWorkItems();
      if (state.activeTab === "audit") {
        await loadGlobalAudit();
      }
    }
  });

  el("appContextSelect").addEventListener("change", () => {
    client.appId = el("appContextSelect").value;
    if (state.selectedDetail) renderOrderDetail();
  });

  el("simUserSelect").addEventListener("change", () => {
    switchToSimulatedUser(el("simUserSelect").value);
  });
  el("exitSimBtn").addEventListener("click", () => switchToSimulatedUser("__ADMIN__"));

  el("logoutBtn").addEventListener("click", async () => {
    state.adminBackup = null;
    if (isDesktop) {
      await fetch("/local/v1/auth/logout", {
        method: "POST",
        headers: { "X-MN-Bridge-Token": window.__MN_SQL_BRIDGE_TOKEN }
      }).catch(() => {});
    }
    await client.logout();
    state.selectedWorkItemId = null;
    state.selectedDetail = null;
    renderMainView();
  });

  if (el("pcGoogleLoginBtn")) {
    el("pcGoogleLoginBtn").addEventListener("click", async () => {
      try {
        const res = await fetch("/local/v1/auth/google-browser", {
          method: "POST",
          headers: {
            "Content-Type": "application/json",
            "X-MN-Bridge-Token": window.__MN_SQL_BRIDGE_TOKEN
          },
          body: JSON.stringify({ open_browser: true })
        });
        const data = await res.json();
        if (!res.ok || !data.ok) {
          throw new Error(data.message || "Không mở được trình duyệt");
        }
        showToast("Đã mở trình duyệt để đăng nhập Gmail...", "ok");
      } catch (err) {
        showToast("Lỗi mở đăng nhập PC: " + err.message, "err");
      }
    });
  }

  el("refreshMeBtn").addEventListener("click", async () => {
    try {
      await client.getMe();
      await afterAuthenticated();
    } catch (err) {
      showToast("Không kiểm tra được trạng thái: " + err.message, "err");
    }
  });

  el("pwLoginBtn").addEventListener("click", async () => {
    try {
      state.adminBackup = null;
      await client.passwordLogin(el("pwUserInput").value.trim(), el("pwPassInput").value);
      showToast("Đăng nhập Admin test thành công", "ok");
      await afterAuthenticated();
    } catch (err) {
      showToast("Lỗi đăng nhập: " + err.message, "err");
    }
  });

  el("devLoginBtn").addEventListener("click", async () => {
    try {
      state.adminBackup = null;
      await client.devLogin(el("devEmailInput").value.trim(), el("devNameInput").value.trim());
      showToast("Đăng nhập test thành công", "ok");
      await afterAuthenticated();
    } catch (err) {
      showToast("Lỗi đăng nhập test: " + err.message, "err");
    }
  });

  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.addEventListener("click", () => switchTab(btn.dataset.tab));
  });

  el("reloadOrdersBtn").addEventListener("click", () => loadWorkItems());
  el("clearAllOrdersBtn").addEventListener("click", async () => {
    if (!window.confirm("Xác nhận xóa TOÀN BỘ danh sách lệnh sản xuất và lịch sử QC kèm theo?")) {
      return;
    }
    try {
      await client.deleteAllWorkItems();
      state.selectedWorkItemId = null;
      state.selectedDetail = null;
      renderOrderDetail();
      await loadWorkItems();
      if (state.activeTab === "audit") await loadGlobalAudit();
      showToast("Đã xóa toàn bộ danh sách lệnh", "ok");
    } catch (err) {
      showToast("Lỗi xóa danh sách lệnh: " + err.message, "err");
    }
  });
  el("clearDetailQcBtn").addEventListener("click", async () => {
    if (!state.selectedWorkItemId) return;
    if (!window.confirm("Xác nhận xóa toàn bộ lịch sử kiểm định QC của lệnh này?")) return;
    try {
      await client.deleteWorkItemQcRecords(state.selectedWorkItemId);
      await selectWorkItem(state.selectedWorkItemId);
      showToast("Đã xóa toàn bộ lịch sử QC của lệnh", "ok");
    } catch (err) {
      showToast("Lỗi xóa QC lệnh: " + err.message, "err");
    }
  });
  el("clearDetailAuditBtn").addEventListener("click", async () => {
    if (!state.selectedWorkItemId) return;
    if (!window.confirm("Xác nhận xóa toàn bộ dấu vết thao tác (Audit) của lệnh này?")) return;
    try {
      await client.deleteAuditLogs(state.selectedWorkItemId);
      await selectWorkItem(state.selectedWorkItemId);
      if (state.activeTab === "audit") await loadGlobalAudit();
      showToast("Đã xóa toàn bộ audit của lệnh", "ok");
    } catch (err) {
      showToast("Lỗi xóa audit lệnh: " + err.message, "err");
    }
  });
  el("reloadUsersBtn").addEventListener("click", () => loadAdminUsers());
  el("reloadAuditBtn").addEventListener("click", () => loadGlobalAudit());
  el("clearAllAuditBtn").addEventListener("click", async () => {
    if (!window.confirm("Xác nhận xóa TOÀN BỘ nhật ký dấu thao tác trên hệ thống?")) return;
    try {
      await client.deleteAuditLogs(null);
      await loadGlobalAudit();
      if (state.selectedWorkItemId) await selectWorkItem(state.selectedWorkItemId);
      showToast("Đã xóa toàn bộ nhật ký thao tác", "ok");
    } catch (err) {
      showToast("Lỗi xóa toàn bộ log: " + err.message, "err");
    }
  });
  el("permAppScope").addEventListener("change", () => renderPermGrid());
  el("permWorkflowScope").addEventListener("change", () => renderPermGrid());

  el("createOrderForm").addEventListener("submit", async (e) => {
    e.preventDefault();
    try {
      const res = await client.createWorkItem({
        code: el("orderCodeInput").value.trim(),
        title: el("orderTitleInput").value.trim(),
        workflow_id: el("workflowSelect").value || "chinhuei_composite_7_steps",
        external_ref: el("orderRefInput").value.trim() || null
      });
      el("orderCodeInput").value = "";
      el("orderTitleInput").value = "";
      el("orderRefInput").value = "";
      state.selectedWorkItemId = res.detail.work_item.id;
      state.selectedDetail = res.detail;
      await loadWorkItems();
      showToast("Đã tạo lệnh " + res.detail.work_item.code, "ok");
    } catch (err) {
      showToast("Lỗi tạo lệnh: " + err.message, "err");
    }
  });

  el("orderQrBtn").addEventListener("click", () => {
    if (!state.selectedDetail) return;
    const wi = state.selectedDetail.work_item;
    if (!wi.qr_token) return;
    openQrViewModal(wi.qr_token, "QR Lệnh " + wi.code + " — " + wi.title);
  });

  // Workflow modal listeners
  el("openWorkflowSettingsBtn").addEventListener("click", () => openWorkflowModal());
  el("wfCloseBtn").addEventListener("click", () => el("workflowModal").classList.add("hidden"));
  el("wfCancelBtn").addEventListener("click", () => el("workflowModal").classList.add("hidden"));
  el("wfEditSelect").addEventListener("change", () => loadWfIntoEditor(el("wfEditSelect").value));
  el("wfNewBtn").addEventListener("click", () => {
    state.editingWfId = null;
    el("wfNameInput").value = "Quy trình tùy chỉnh mới";
    el("wfDescInput").value = "";
    if (el("wfDeleteBtn")) el("wfDeleteBtn").classList.add("hidden");
    state.wfDraftSteps = [
      { code: "B1", title: "Khởi tạo & Cắt phôi", requires_qc: true },
      { code: "B2", title: "Gia công chi tiết", requires_qc: true },
      { code: "B3", title: "Hoàn thiện & Đóng gói", requires_qc: true }
    ];
    renderWfStepsEditor();
  });
  el("wfDeleteBtn").addEventListener("click", async () => {
    if (!state.editingWfId) return;
    const wfName = el("wfNameInput").value.trim() || state.editingWfId;
    if (!window.confirm('Xác nhận xóa quy trình "' + wfName + '"?')) return;
    try {
      await client.deleteWorkflow(state.editingWfId);
      state.editingWfId = null;
      await loadWorkflows();
      renderWorkflowEditSelect(state.workflows[0] ? state.workflows[0].id : "");
      showToast('Đã xóa quy trình "' + wfName + '"', "ok");
    } catch (err) {
      showToast("Không xóa được quy trình: " + err.message, "err");
    }
  });
  el("wfAddStepBtn").addEventListener("click", () => {
    if (state.wfDraftSteps.length >= 20) {
      showToast("Tối đa 20 bước trong 1 quy trình", "warn");
      return;
    }
    const nextNo = state.wfDraftSteps.length + 1;
    state.wfDraftSteps.push({
      code: "B" + nextNo,
      title: "Công đoạn " + nextNo,
      requires_qc: true
    });
    renderWfStepsEditor();
  });
  el("wfSaveBtn").addEventListener("click", async () => {
    const payload = {
      name: el("wfNameInput").value.trim(),
      description: el("wfDescInput").value.trim() || null,
      steps: state.wfDraftSteps
    };
    try {
      let res;
      if (state.editingWfId) {
        res = await client.updateWorkflow(state.editingWfId, payload);
      } else {
        res = await client.createWorkflow(payload);
      }
      await loadWorkflows();
      if (res.workflow) {
        el("workflowSelect").value = res.workflow.id;
      }
      el("workflowModal").classList.add("hidden");
      showToast("Đã lưu cài đặt quy trình (" + payload.steps.length + " bước)", "ok");
    } catch (err) {
      showToast("Lỗi lưu quy trình: " + err.message, "err");
    }
  });

  // QR View & Scan listeners
  el("qrViewCloseBtn").addEventListener("click", () => el("qrViewModal").classList.add("hidden"));
  el("qrCopyBtn").addEventListener("click", async () => {
    if (!state.currentQrPayload) return;
    try {
      await navigator.clipboard.writeText(state.currentQrPayload.link);
      showToast("Đã copy Link QR", "ok");
    } catch (_) {
      showToast("Link: " + state.currentQrPayload.link, "ok");
    }
  });
  el("qrPrintBtn").addEventListener("click", () => {
    if (!state.currentQrPayload) return;
    const w = window.open("", "_blank", "width=420,height=520");
    if (!w) return;
    w.document.write(
      "<!doctype html><html><body style='font-family:sans-serif;text-align:center;padding:24px'>" +
        "<h3>" +
        escapeHtml(state.currentQrPayload.title) +
        "</h3>" +
        el("qrSvgHost").innerHTML +
        "<p style='font-size:12px;word-break:break-all'>" +
        escapeHtml(state.currentQrPayload.qrToken) +
        "</p><script>window.print();</script></body></html>"
    );
    w.document.close();
  });
  el("qrSimScanBtn").addEventListener("click", async () => {
    if (!state.currentQrPayload) return;
    await executeQrCheckin(state.currentQrPayload.qrToken, "AUTO");
  });

  el("openQrScanBtn").addEventListener("click", () => openQrScanModal(""));
  el("qrScanCloseBtn").addEventListener("click", () => {
    stopQrCamera();
    el("qrScanModal").classList.add("hidden");
  });
  el("qrStartCamBtn").addEventListener("click", () => startQrCamera());
  el("qrModeSelect").addEventListener("change", () => {
    el("qrScanDefectField").classList.toggle("hidden", el("qrModeSelect").value !== "QC_DEFECT");
  });
  el("qrScanForm").addEventListener("submit", async (e) => {
    e.preventDefault();
    const code = el("qrManualInput").value.trim();
    if (!code) {
      showToast("Vui lòng nhập hoặc quét mã QR", "warn");
      return;
    }
    await executeQrCheckin(
      code,
      el("qrModeSelect").value,
      el("qrScanDefectInput").value.trim(),
      el("qrScanNoteInput").value.trim()
    );
  });

  // Admin simulated users
  el("seedSimUsersBtn").addEventListener("click", async () => {
    try {
      const res = await client.seedSimulatedUsers();
      showToast("Đã tạo " + res.created_count + " nhân viên mô phỏng mẫu", "ok");
      await loadAdminUsers();
    } catch (err) {
      showToast("Lỗi tạo nhân viên mô phỏng: " + err.message, "err");
    }
  });

  el("clearSimUsersBtn").addEventListener("click", async () => {
    if (!window.confirm("Xác nhận xóa TẤT CẢ nhân viên mô phỏng?")) return;
    try {
      const res = await client.deleteAllSimulatedUsers();
      showToast("Đã xóa " + (res.deleted_count || 0) + " nhân viên mô phỏng", "ok");
      await loadAdminUsers();
    } catch (err) {
      showToast("Lỗi xóa toàn bộ NV mô phỏng: " + err.message, "err");
    }
  });

  el("createSimUserForm").addEventListener("submit", async (e) => {
    e.preventDefault();
    try {
      await client.createSimulatedUser({
        full_name: el("simFullNameInput").value.trim(),
        email: el("simEmailInput").value.trim() || null,
        role: el("simRoleSelect").value,
        permissions: null
      });
      el("simFullNameInput").value = "";
      el("simEmailInput").value = "";
      showToast("Đã tạo nhân viên mô phỏng mới", "ok");
      await loadAdminUsers();
    } catch (err) {
      showToast("Lỗi tạo NV mô phỏng: " + err.message, "err");
    }
  });

  // QC Modal
  el("qcResultSelect").addEventListener("change", () => {
    const isDefect = el("qcResultSelect").value === "DEFECT";
    el("qcDefectCodeField").classList.toggle("hidden", !isDefect);
  });

  el("qcCancelBtn").addEventListener("click", () => {
    state.qcTarget = null;
    el("qcModal").classList.add("hidden");
  });

  el("qcForm").addEventListener("submit", async (e) => {
    e.preventDefault();
    if (!state.qcTarget) return;
    const result = el("qcResultSelect").value;
    const defectCode = el("qcDefectCodeInput").value.trim();
    const note = el("qcNoteInput").value.trim();
    if ((result === "NOT_PASSED" || result === "DEFECT") && !note) {
      showToast("Chú thích là bắt buộc khi Chưa đạt hoặc Lỗi", "err");
      return;
    }
    if (result === "DEFECT" && !defectCode) {
      showToast("Mã lỗi là bắt buộc khi chọn Lỗi (DEFECT)", "err");
      return;
    }
    const target = state.qcTarget;
    state.qcTarget = null;
    el("qcModal").classList.add("hidden");
    await runStepAction(target.stepNo, target.expectedVersion, {
      action: "SUBMIT_QC",
      result,
      defect_code: result === "DEFECT" ? defectCode : null,
      note
    });
  });

  el("savePermsBtn").addEventListener("click", async () => {
    if (!state.editingUserId) return;
    const user = state.adminUsers.find((u) => u.id === state.editingUserId);
    if (!user) return;
    const scope = el("permAppScope").value;
    const wfScope = el("permWorkflowScope").value || "*";
    const keptOther = (user.permissions || []).filter(
      (p) => !(p.app_id === scope && p.workflow_id === wfScope)
    );
    const currentScopePerms = [];
    el("permGrid")
      .querySelectorAll(".perm-cell")
      .forEach((cell) => {
        const stepNo = Number(cell.dataset.step);
        const canOp = cell.querySelector(".perm-op").checked;
        const canQ = cell.querySelector(".perm-qc").checked;
        if (canOp || canQ) {
          currentScopePerms.push({
            app_id: scope,
            workflow_id: wfScope,
            step_no: stepNo,
            can_operate: canOp,
            can_qc: canQ
          });
        }
      });

    try {
      await client.setUserPermissions(user.id, keptOther.concat(currentScopePerms));
      showToast("Đã lưu & đồng bộ phân quyền", "ok");
      await loadAdminUsers();
      openPermEditor(user.id);
    } catch (err) {
      showToast("Lỗi lưu quyền: " + err.message, "err");
    }
  });

  el("clearPermsBtn").addEventListener("click", async () => {
    if (!state.editingUserId) return;
    const user = state.adminUsers.find((u) => u.id === state.editingUserId);
    if (!user) return;
    const scope = el("permAppScope").value;
    const wfScope = el("permWorkflowScope").value || "*";
    if (!window.confirm("Xóa toàn bộ quyền bước ở App [" + scope + "] / Quy trình [" + wfScope + "]?")) {
      return;
    }
    const keptOther = (user.permissions || []).filter(
      (p) => !(p.app_id === scope && p.workflow_id === wfScope)
    );
    try {
      await client.setUserPermissions(user.id, keptOther);
      showToast("Đã xóa quyền tại scope đang chọn", "ok");
      await loadAdminUsers();
      openPermEditor(user.id);
    } catch (err) {
      showToast("Lỗi xóa quyền: " + err.message, "err");
    }
  });

  (async function bootstrap() {
    if (isDesktop) {
      try {
        const stRes = await fetch("/local/v1/status", {
          headers: { "X-MN-Bridge-Token": window.__MN_SQL_BRIDGE_TOKEN }
        });
        const st = await stRes.json();
        if (st.device_id) client.deviceId = st.device_id;
        if (typeof st.last_seen_seq === "number") client.setLastSeenSeq(st.last_seen_seq);
        if (st.logged_in && st.user) {
          client.accessToken = "bridge";
          client.setUser(st.user);
        }
      } catch (_) {}

      const bridgeWs = new WebSocket(
        window.location.origin.replace(/^http/i, "ws") +
          "/local/v1/events?bridge_token=" +
          encodeURIComponent(window.__MN_SQL_BRIDGE_TOKEN)
      );
      bridgeWs.addEventListener("message", async (ev) => {
        try {
          const note = JSON.parse(ev.data);
          if (note.kind === "AUTH_UPDATED") {
            if (note.logged_in && note.user) {
              client.accessToken = "bridge";
              client.setUser(note.user);
              await afterAuthenticated();
              showToast("Đã đăng nhập trên App PC: " + note.user.email, "ok");
            } else {
              client.clearSession();
              renderMainView();
            }
          }
        } catch (_) {}
      });
    }

    try {
      state.authConfig = await client.getAuthConfig();
      el("devAuthBox").classList.toggle("hidden", !state.authConfig.dev_auth_enabled);
      el("passwordAuthBox").classList.toggle("hidden", !state.authConfig.password_login_enabled);
    } catch (_) {
      state.authConfig = { google_client_id: "", dev_auth_enabled: false, password_login_enabled: false };
    }

    if (!isDesktop && client.accessToken) {
      try {
        await client.getMe();
      } catch (_) {
        client.clearSession();
      }
    }

    await afterAuthenticated();
    await initGoogleButton();
  })();
})();
