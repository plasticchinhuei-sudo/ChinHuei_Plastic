/* MN_Door — Composite Door Studio & MN_Design-style 2D CAD Preview (CEF 88+ safe, Zero eval, Value=0 preserved) */
(function () {
  'use strict';
  if (window.__mnBound) return;
  window.__mnBound = true;

  var JOB_META = {
    center: { label: 'Chạy Giữa Tâm', short: 'Giữa tâm', color: '#2563eb', fill: 'rgba(37, 99, 235, 0.08)' },
    inside: { label: 'Cắt Trong', short: 'Cắt trong', color: '#16a34a', fill: 'rgba(22, 163, 74, 0.08)' },
    pocket: { label: 'Phay Nền', short: 'Phay nền', color: '#9333ea', fill: 'rgba(147, 51, 234, 0.12)' }
  };

  var TOOL_GUIDES = {
    select: 'Chế độ <strong>Select</strong>: Click chọn nét / nhóm công việc (không kéo di chuyển) | Quét Trái→Phải (<strong>Window</strong> xanh dương) | Phải→Trái (<strong>Crossing</strong> xanh lá) | <strong>Enter</strong> gán công việc. Dùng <strong>Move (M)</strong> để di chuyển.',
    line: 'Chế độ <strong>Line (L)</strong>: Click 2 điểm hoặc nhập chiều dài vào ô Kích thước + Enter.',
    rect: 'Chế độ <strong>Chữ Nhật (R)</strong>: Click 2 góc hoặc nhập Rộng,Dài (VD: 300,500) + Enter.',
    circle: 'Chế độ <strong>Hình Tròn (C)</strong>: Click tâm rồi chọn bán kính (hoặc nhập R + Enter).',
    arc: 'Chế độ <strong>Arc (A)</strong>: Click 2 đầu cung, rê chuột tạo độ võng rồi click (hoặc nhập độ võng + Enter).',
    point: 'Chế độ <strong>Point (P)</strong>: Click đặt điểm tham chiếu / ghim công thức biến.',
    move: 'Chế độ <strong>Move (M)</strong>: Chọn đối tượng → Click điểm gốc → Click điểm đích (Giữ Ctrl để Copy).',
    tape: 'Chế độ <strong>Thước (T)</strong>: Kéo từ cạnh cánh để tạo đường gióng song song hoặc đo khoảng cách.',
    offset: 'Chế độ <strong>Offset (F)</strong>: Chọn Line/Chữ nhật rồi click hướng vào trong / ra ngoài (hoặc nhập khoảng cách + Enter).'
  };

  var RULER_TOP = 24;
  var RULER_LEFT = 36;

  var state = {
    templates: [],
    activeTemplateId: null,
    availableLayers: [],
    params: {
      width: 906,
      height: 2150,
      thickness: 42,
      frameDepth: 100,
      frameWidth: 42,
      casingWidth: 60,
      rebateDepth: 15,
      gap: 3,
      doorType: 'composite_phang',
      grainDir: 'doc',
      note: ''
    },
    variables: [],
    jobs: {
      center: { layer: 'MN_Door_line_T1S3', depth: 3.0, tool: 'T1' },
      inside: { layer: 'MN_Door_in_D5S42', depth: 42.0, tool: 'D5' },
      pocket: { layer: 'MN_Door_pocket_D6S6', depth: 6.0, tool: 'D6' }
    },
    shapes: [],
    guides: [],
    activeTab: 'dims',
    showGuides: false,
    highlightedGuideId: null,
    selectedIds: [],
    selectedVertex: null,
    hiddenJobs: { center: false, inside: false, pocket: false, none: false },
    hiddenJobGroups: {},
    highlightedSymbol: null,
    highlightedShapeId: null,
    formulaMode: false,
    tool: 'select',
    snapEnabled: true,
    showTags: false,
    undoStack: [],
    redoStack: [],
    view: { scale: 0.25, offsetX: 90, offsetY: 40 },
    draw: null,
    selectPress: null,
    drag: null,
    marquee: null,
    moveState: null,
    offsetState: null,
    pan: null,
    hoverSnap: null,
    paused: false
  };

  var canvas = document.getElementById('doorCanvas');
  var ctx = canvas.getContext('2d');
  var canvasWrap = document.getElementById('canvasWrap');
  var hSecCanvas = document.getElementById('horizSectionCanvas');
  var hSecCtx = hSecCanvas ? hSecCanvas.getContext('2d') : null;
  var vcbInput = document.getElementById('vcbInput');
  var rafPending = false;
  var appReadySignaled = false;
  var lastFocusedFxyInput = null;

  // Value = 0 Rule: Tuyệt đối bảo toàn 0 / 0.0, không dùng || fallback đè lên số 0
  function numOr(val, def) {
    if (val === null || val === undefined || val === '') return def;
    var n = Number(val);
    return Number.isFinite(n) ? n : def;
  }

  function hasKey(obj, k) {
    return !!obj && Object.prototype.hasOwnProperty.call(obj, k);
  }

  function round1(v) {
    return Math.round(v * 10) / 10;
  }

  function cloneData(obj) {
    return JSON.parse(JSON.stringify(obj));
  }

  function nextId(prefix) {
    return (prefix || 'sh') + '_' + Date.now().toString(36) + '_' + Math.floor(Math.random() * 999);
  }

  function escapeHtml(str) {
    return String(str || '').replace(/[&<>"']/g, function (c) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
    });
  }

  function callRuby(action, payload) {
    if (window.sketchup && typeof window.sketchup[action] === 'function') {
      if (payload === undefined) {
        window.sketchup[action]();
      } else {
        window.sketchup[action](typeof payload === 'string' ? payload : JSON.stringify(payload));
      }
    }
  }

  window.__signalAppReady = function () {
    if (appReadySignaled) return;
    appReadySignaled = true;
    callRuby('app_ready');
  };

  function showToast(msg, isErr) {
    var el = document.getElementById('toast');
    if (!el) return;
    el.textContent = msg;
    el.style.background = isErr ? '#b91c1c' : '#1e293b';
    el.classList.add('show');
    clearTimeout(el._timer);
    el._timer = setTimeout(function () { el.classList.remove('show'); }, 2600);
  }

  // ==================== BẢNG BIẾN & PARSER CÔNG THỨC AN TOÀN (NO EVAL) ====================
  function getVariablesMap() {
    var map = {
      w: numOr(state.params.width, 906),
      h: numOr(state.params.height, 2150),
      t: numOr(state.params.thickness, 42),
      kb: numOr(state.params.frameDepth, 100),
      dk: numOr(state.params.frameWidth, 42),
      nc: numOr(state.params.casingWidth, 60),
      hc: numOr(state.params.rebateDepth, 15),
      kh: numOr(state.params.gap, 3)
    };
    (state.variables || []).forEach(function (v) {
      var sym = String(v && v.symbol || '').trim().toLowerCase();
      if (sym && /^[a-z_][a-z0-9_]*$/.test(sym)) {
        map[sym] = numOr(v.value, 0);
      }
    });
    return map;
  }

  // Recursive-descent parser với whitelist ký tự + max depth 20, không dùng eval()
  function evaluateFormula(source, vars) {
    var raw = String(source === undefined || source === null ? '' : source).trim().toUpperCase();
    if (!raw) throw new Error('empty');
    if (!/^[0-9A-Z_.,+\-*/()=<>!\s]+$/.test(raw)) throw new Error('bad_char');
    var text = raw.replace(/\s+/g, '');
    if (text.indexOf('IF(') === -1) {
      text = text.replace(/,/g, '.');
    } else {
      text = text.replace(/(\d),(?=\d)/g, '$1.');
    }

    var idx = 0;
    var depth = 0;
    function ch() { return text.charAt(idx); }
    function eat(tok) {
      if (text.slice(idx, idx + tok.length) === tok) { idx += tok.length; return true; }
      return false;
    }
    function guardDepth() {
      depth++;
      if (depth > 20) throw new Error('max_depth');
    }
    function parseNumber() {
      var start = idx;
      var dot = false;
      while (idx < text.length && ((text.charAt(idx) >= '0' && text.charAt(idx) <= '9') || (!dot && text.charAt(idx) === '.'))) {
        if (text.charAt(idx) === '.') dot = true;
        idx++;
      }
      if (idx === start) throw new Error('num');
      var n = Number(text.slice(start, idx));
      if (!Number.isFinite(n)) throw new Error('nan');
      return n;
    }
    function parseIdent() {
      var start = idx;
      while (idx < text.length && /[A-Z0-9_]/.test(text.charAt(idx))) idx++;
      var name = text.slice(start, idx);
      if (name === 'IF') {
        if (!eat('(')) throw new Error('if_open');
        var cond = parseComparison();
        if (!eat(',') && !eat(';')) throw new Error('if_sep1');
        var tVal = parseComparison();
        if (!eat(',') && !eat(';')) throw new Error('if_sep2');
        var fVal = parseComparison();
        if (!eat(')')) throw new Error('if_close');
        depth--;
        return cond ? tVal : fVal;
      }
      var lower = name.toLowerCase();
      if (!hasKey(vars, lower)) throw new Error('unknown_var_' + lower);
      return Number(vars[lower]);
    }
    function parseFactor() {
      guardDepth();
      var res;
      if (eat('+')) { res = parseFactor(); }
      else if (eat('-')) { res = -parseFactor(); }
      else if (eat('(')) {
        res = parseComparison();
        if (!eat(')')) throw new Error('paren');
      } else if (/[A-Z_]/.test(ch())) {
        res = parseIdent();
      } else {
        res = parseNumber();
      }
      depth--;
      return res;
    }
    function parseTerm() {
      var val = parseFactor();
      while (idx < text.length) {
        if (eat('*')) val = val * parseFactor();
        else if (eat('/')) {
          var d = parseFactor();
          if (d === 0) throw new Error('div0');
          val = val / d;
        } else break;
      }
      return val;
    }
    function parseExpr() {
      var val = parseTerm();
      while (idx < text.length) {
        if (eat('+')) val = val + parseTerm();
        else if (eat('-')) val = val - parseTerm();
        else break;
      }
      return val;
    }
    function parseComparison() {
      var left = parseExpr();
      var ops = ['<=', '>=', '<>', '!=', '==', '=', '<', '>'];
      for (var k = 0; k < ops.length; k++) {
        if (eat(ops[k])) {
          var right = parseExpr();
          var op = ops[k];
          if (op === '=' || op === '==') return Math.abs(left - right) < 1e-6 ? 1 : 0;
          if (op === '<>' || op === '!=') return Math.abs(left - right) >= 1e-6 ? 1 : 0;
          if (op === '<') return left < right ? 1 : 0;
          if (op === '<=') return left <= right ? 1 : 0;
          if (op === '>') return left > right ? 1 : 0;
          if (op === '>=') return left >= right ? 1 : 0;
        }
      }
      return left;
    }

    var result = parseComparison();
    if (idx !== text.length || !Number.isFinite(result)) throw new Error('trailing');
    return result;
  }

  var MN_JOB_TOKENS = { center: 'line', inside: 'in', pocket: 'pocket' };

  function stripVnAccents(str) {
    return String(str || '')
      .replace(/Đ/g, 'D')
      .replace(/đ/g, 'd')
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '');
  }

  // Value = 0 Rule: số 0 phải giữ nguyên '0' cho layer S0 / D0
  function fmtJobDepth(val) {
    var n = Number(val);
    if (!Number.isFinite(n) || n < 0) n = 0;
    var r = Math.round(n * 100) / 100;
    return r === 0 ? '0' : String(r);
  }

  function parseToolSpec(toolStr) {
    var raw = String(toolStr || '').trim();
    if (!raw) return { prefix: 'Door', toolToken: 'T1', cleanTool: 'T1' };

    var mT = raw.match(/^t[\s\-_]*(\d+)$/i);
    if (mT) {
      var tTok = 'T' + Number(mT[1]);
      return { prefix: 'Door', toolToken: tTok, cleanTool: tTok };
    }

    var mD = raw.match(/^(?:d[\s\-_]*)?(\d+(?:\.\d+)?)\s*(?:mm)?$/i);
    if (mD) {
      var dTok = 'D' + fmtJobDepth(Number(mD[1]));
      return { prefix: 'Door', toolToken: dTok, cleanTool: dTok };
    }

    var ascii = stripVnAccents(raw);
    var parts = ascii.split(/[^A-Za-z0-9.]+/).filter(function (p) { return !!p; });
    if (parts.length >= 2) {
      var tail = parts[parts.length - 1];
      if (/^(t\d+|d\d+(?:\.\d+)?)$/i.test(tail)) {
        var pref2 = parts.slice(0, parts.length - 1).join('').replace(/\./g, '') || 'Door';
        var tok2 = tail.charAt(0).toUpperCase() + tail.slice(1);
        return { prefix: pref2, toolToken: tok2, cleanTool: raw };
      }
    }

    var pref = ascii.replace(/[^A-Za-z0-9]/g, '') || 'Door';
    return { prefix: pref, toolToken: '', cleanTool: raw };
  }

  function buildMnDesignLayerName(toolStr, jobKey, depthVal) {
    var action = MN_JOB_TOKENS[jobKey] || 'line';
    var spec = parseToolSpec(toolStr);
    var dp = (depthVal === null || depthVal === undefined || depthVal === '' || !Number.isFinite(Number(depthVal))) ? 0 : Number(depthVal);
    return 'MN_' + spec.prefix + '_' + action + '_' + spec.toolToken + 'S' + fmtJobDepth(dp);
  }

  function extractToolFromShape(s, jobKey) {
    var jk = jobKey || (s && s.job) || 'center';
    if (s && s.tool !== undefined && s.tool !== null && String(s.tool).trim() !== '') {
      return String(s.tool).trim();
    }
    var ln = s && s.layerName ? String(s.layerName) : '';
    if (ln) {
      var mTok = ln.match(/_(T\d+|D\d+(?:\.\d+)?)S\d/i);
      if (mTok) return mTok[1].toUpperCase();
      var mSo = ln.match(/số\s*(\d+)/i);
      if (mSo) return 'T' + mSo[1];
      var mDia = ln.match(/\b(D\d+(?:\.\d+)?)/i);
      if (mDia) return mDia[1].toUpperCase();
    }
    if (state.jobs[jk] && state.jobs[jk].tool) return String(state.jobs[jk].tool);
    return jk === 'pocket' ? 'D6' : (jk === 'inside' ? 'D5' : 'T1');
  }

  function extractDepthFromShape(s, jobKey) {
    var jk = jobKey || (s && s.job) || 'center';
    if (s && s.depth !== null && s.depth !== undefined && s.depth !== '' && Number.isFinite(Number(s.depth))) {
      return Number(s.depth);
    }
    var ln = s && s.layerName ? String(s.layerName) : '';
    if (ln) {
      var mS = ln.match(/S(\d+(?:\.\d+)?)\b/i) || ln.match(/(\d+(?:\.\d+)?)\s*mm/i);
      if (mS && Number.isFinite(Number(mS[1]))) return Number(mS[1]);
    }
    if (state.jobs[jk] && state.jobs[jk].depth !== undefined && state.jobs[jk].depth !== null && state.jobs[jk].depth !== '' && Number.isFinite(Number(state.jobs[jk].depth))) {
      return Number(state.jobs[jk].depth);
    }
    return jk === 'inside' ? 42 : (jk === 'pocket' ? 6 : 3);
  }

  function getShapeGroupKey(s) {
    if (!s || !s.job || !JOB_META[s.job]) return 'none';
    var tl = extractToolFromShape(s, s.job);
    var dp = extractDepthFromShape(s, s.job);
    var ln = s.layerName ? String(s.layerName) : buildMnDesignLayerName(tl, s.job, dp);
    return s.job + '|' + tl + '|' + fmtJobDepth(dp) + '|' + ln;
  }

  var CHAIN_TOL_MM = 0.5;

  function segmentsTouch2D(a, b) {
    if (!a || !b) return false;
    var ptsA = [[numOr(a.x1, 0), numOr(a.y1, 0)], [numOr(a.x2, 0), numOr(a.y2, 0)]];
    var ptsB = [[numOr(b.x1, 0), numOr(b.y1, 0)], [numOr(b.x2, 0), numOr(b.y2, 0)]];
    for (var i = 0; i < 2; i++) {
      for (var j = 0; j < 2; j++) {
        if (Math.hypot(ptsA[i][0] - ptsB[j][0], ptsA[i][1] - ptsB[j][1]) <= CHAIN_TOL_MM + 1e-6) {
          return true;
        }
      }
    }
    return false;
  }

  function shapeWorldBounds(s) {
    if (!s) return null;
    if (s.type === 'line') {
      var lx1 = numOr(s.x1, 0), ly1 = numOr(s.y1, 0), lx2 = numOr(s.x2, 0), ly2 = numOr(s.y2, 0);
      return { minX: Math.min(lx1, lx2), maxX: Math.max(lx1, lx2), minY: Math.min(ly1, ly2), maxY: Math.max(ly1, ly2) };
    }
    if (s.type === 'rect') {
      var rx = numOr(s.x, 0), ry = numOr(s.y, 0), rw = numOr(s.w, 0), rh = numOr(s.h, 0);
      return { minX: rx, maxX: rx + rw, minY: ry, maxY: ry + rh };
    }
    if (s.type === 'circle') {
      var cx = numOr(s.cx, 0), cy = numOr(s.cy, 0), cr = Math.abs(numOr(s.r, 0));
      return { minX: cx - cr, maxX: cx + cr, minY: cy - cr, maxY: cy + cr };
    }
    if (s.type === 'arc') {
      var ax1 = numOr(s.x1, 0), ay1 = numOr(s.y1, 0), ax2 = numOr(s.x2, 0), ay2 = numOr(s.y2, 0);
      var xs = [ax1, ax2], ys = [ay1, ay2];
      if (typeof computeArcGeometry === 'function') {
        var g = computeArcGeometry(ax1, ay1, ax2, ay2, s.bulge || 0);
        if (g && Number.isFinite(g.midX) && Number.isFinite(g.midY)) {
          xs.push(g.midX); ys.push(g.midY);
        }
      }
      return {
        minX: Math.min.apply(null, xs),
        maxX: Math.max.apply(null, xs),
        minY: Math.min.apply(null, ys),
        maxY: Math.max.apply(null, ys)
      };
    }
    var px = numOr(s.x, 0), py = numOr(s.y, 0);
    return { minX: px, maxX: px, minY: py, maxY: py };
  }

  function computeShapesBounds(shapesList) {
    if (!shapesList || !shapesList.length) return null;
    var minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity;
    var found = false;
    for (var i = 0; i < shapesList.length; i++) {
      var b = shapeWorldBounds(shapesList[i]);
      if (!b) continue;
      found = true;
      if (b.minX < minX) minX = b.minX;
      if (b.maxX > maxX) maxX = b.maxX;
      if (b.minY < minY) minY = b.minY;
      if (b.maxY > maxY) maxY = b.maxY;
    }
    return found ? { minX: minX, maxX: maxX, minY: minY, maxY: maxY } : null;
  }

  function computeAssignedContourGroups(shapesList) {
    var list = shapesList || state.shapes || [];
    var bucketOrder = [];
    var buckets = {};
    for (var i = 0; i < list.length; i++) {
      var s = list[i];
      if (!s || !s.job || !JOB_META[s.job]) continue;
      var bk = getShapeGroupKey(s);
      if (!buckets[bk]) {
        var tl = extractToolFromShape(s, s.job);
        var dp = extractDepthFromShape(s, s.job);
        var ln = s.layerName ? String(s.layerName) : buildMnDesignLayerName(tl, s.job, dp);
        buckets[bk] = { bucketKey: bk, job: s.job, tool: tl, depth: dp, layerName: ln, primitives: [], segs: [] };
        bucketOrder.push(bk);
      }
      if (s.type === 'line' || s.type === 'arc') buckets[bk].segs.push(s);
      else buckets[bk].primitives.push(s);
    }

    var groups = [];
    var byShapeId = {};
    var uidSeq = 0;

    function pushGroup(meta, grpShapes) {
      if (!grpShapes.length) return;
      var grp = {
        uid: 'cg_' + (++uidSeq),
        bucketKey: meta.bucketKey,
        job: meta.job,
        tool: meta.tool,
        depth: meta.depth,
        layerName: meta.layerName,
        shapes: grpShapes,
        shapeIds: grpShapes.map(function (sh) { return sh.id; }),
        bounds: computeShapesBounds(grpShapes)
      };
      groups.push(grp);
      for (var k = 0; k < grpShapes.length; k++) {
        byShapeId[grpShapes[k].id] = grp;
      }
    }

    for (var bIdx = 0; bIdx < bucketOrder.length; bIdx++) {
      var bucket = buckets[bucketOrder[bIdx]];
      for (var pIdx = 0; pIdx < bucket.primitives.length; pIdx++) {
        pushGroup(bucket, [bucket.primitives[pIdx]]);
      }
      var segs = bucket.segs;
      var nSeg = segs.length;
      if (nSeg > 0) {
        var visited = [];
        for (var v = 0; v < nSeg; v++) visited.push(false);
        for (var start = 0; start < nSeg; start++) {
          if (visited[start]) continue;
          visited[start] = true;
          var queue = [start];
          var head = 0;
          var comp = [];
          while (head < queue.length) {
            var cur = queue[head++];
            comp.push(segs[cur]);
            for (var nxt = 0; nxt < nSeg; nxt++) {
              if (!visited[nxt] && segmentsTouch2D(segs[cur], segs[nxt])) {
                visited[nxt] = true;
                queue.push(nxt);
              }
            }
          }
          pushGroup(bucket, comp);
        }
      }
    }

    return { groups: groups, byShapeId: byShapeId };
  }

  function getGroupShapeIdsForShape(shape, groupInfo) {
    if (!shape) return [];
    var info = groupInfo || computeAssignedContourGroups(state.shapes);
    var grp = info.byShapeId[shape.id];
    if (grp) {
      var visIds = grp.shapes.filter(isShapeVisible).map(function (sh) { return sh.id; });
      if (visIds.length) return visIds;
    }
    return isShapeVisible(shape) ? [shape.id] : [];
  }

  function stampContourGroupIds() {
    var info = computeAssignedContourGroups(state.shapes);
    (state.shapes || []).forEach(function (s) {
      if (!s) return;
      var grp = info.byShapeId[s.id];
      if (grp) s.groupId = grp.uid;
      else delete s.groupId;
    });
    return info;
  }

  function isShapeVisible(s) {
    if (!s || s.hidden === true) return false;
    var jk = (s.job && hasKey(state.hiddenJobs, s.job)) ? s.job : 'none';
    if (state.hiddenJobs[jk]) return false;
    var gk = getShapeGroupKey(s);
    if (state.hiddenJobGroups && state.hiddenJobGroups[gk]) return false;
    return true;
  }

  function toggleJobGroupVisibility(gk) {
    if (!gk) return;
    if (!state.hiddenJobGroups) state.hiddenJobGroups = {};
    state.hiddenJobGroups[gk] = !state.hiddenJobGroups[gk];
    if (state.hiddenJobGroups[gk]) {
      state.selectedIds = state.selectedIds.filter(function (id) {
        var sh = state.shapes.find(function (item) { return item.id === id; });
        return sh && isShapeVisible(sh);
      });
      if (state.selectedVertex && state.selectedIds.indexOf(state.selectedVertex.id) === -1) {
        state.selectedVertex = null;
      }
    }
    renderActiveJobsPanel();
    updateSelectionUI();
    syncFormulaBarForSelection();
    requestDraw();
  }

  // [HABIT_061]: Bảo toàn tấm gốc, chỉ cập nhật các nét/point mang công thức biến
  function applyFormulasToShapes() {
    var vars = getVariablesMap();
    (state.shapes || []).forEach(function (s) {
      if (!s || !s.formula) return;
      var clauses = String(s.formula).split(';');
      clauses.forEach(function (cl) {
        var eq = cl.indexOf('=');
        if (eq <= 0) return;
        var key = cl.slice(0, eq).trim().toLowerCase();
        var expr = cl.slice(eq + 1).trim();
        if (!key || !expr) return;
        try {
          var val = round1(evaluateFormula(expr, vars));
          if (s.type === 'rect' && (key === 'x' || key === 'y' || key === 'w' || key === 'h')) {
            s[key] = (key === 'w' || key === 'h') ? Math.max(0, val) : val;
          } else if ((s.type === 'line' || s.type === 'arc') && (key === 'x1' || key === 'y1' || key === 'x2' || key === 'y2' || key === 'bulge')) {
            s[key] = val;
          } else if (s.type === 'circle' && (key === 'cx' || key === 'cy' || key === 'r')) {
            s[key] = key === 'r' ? Math.max(0, val) : val;
          } else if (s.type === 'point' && (key === 'x' || key === 'y')) {
            s[key] = val;
          }
        } catch (_e) {
          // Bỏ qua công thức lỗi, giữ nguyên tọa độ hiện tại
        }
      });
    });
    if (typeof applyFormulasToGuides === 'function') applyFormulasToGuides();
  }

  function autoParametrizeShape(s) {
    if (!s || s.formula) return;
    var w = numOr(state.params.width, 906);
    var h = numOr(state.params.height, 2150);
    if (w <= 0 || h <= 0) return;

    function ensureVar(prefix, labelBase, rawVal) {
      var val = round1(rawVal);
      var existing = (state.variables || []).find(function (v) {
        return v.symbol && v.symbol.indexOf(prefix) === 0 && Math.abs(numOr(v.value, -9999) - val) <= 0.4;
      });
      if (existing) return existing.symbol;
      var idx = 1;
      var sym = prefix;
      while ((state.variables || []).some(function (v) { return v.symbol === sym; })) {
        idx++;
        sym = prefix + idx;
      }
      state.variables.push({ symbol: sym, name: idx === 1 ? labelBase : (labelBase + ' ' + idx), value: val });
      return sym;
    }

    function anchorX(px) {
      if (Math.abs(px) <= 0.5) return '0';
      if (Math.abs(px - w) <= 0.5) return 'w';
      if (Math.abs(px - w * 0.5) <= 0.5) return 'w/2';
      if (px <= w * 0.5) return ensureVar('ct', 'Cách trái', px);
      return 'w-' + ensureVar('cp', 'Cách phải', w - px);
    }

    function anchorY(py) {
      if (Math.abs(py) <= 0.5) return '0';
      if (Math.abs(py - h) <= 0.5) return 'h';
      if (Math.abs(py - h * 0.5) <= 0.5) return 'h/2';
      if (py <= h * 0.5) return ensureVar('cd', 'Cách dưới', py);
      return 'h-' + ensureVar('cn', 'Cách trên', h - py);
    }

    if (s.type === 'rect') {
      var mL = round1(s.x);
      var mR = round1(w - (s.x + s.w));
      var mB = round1(s.y);
      var mT = round1(h - (s.y + s.h));
      var xe, we, ye, he;
      if (Math.abs(mL - mR) <= 0.6 && mL > 0.5) {
        var tp = ensureVar('tp', 'Trái-Phải', mL);
        xe = tp; we = 'w-2*' + tp;
      } else if (s.x <= w * 0.5 && s.x + s.w >= w * 0.5 && mL >= 0 && mR >= 0) {
        xe = anchorX(s.x);
        var cpv = Math.abs(mR) <= 0.5 ? '0' : ensureVar('cp', 'Cách phải', mR);
        we = 'w-' + xe + '-' + cpv;
      } else {
        xe = anchorX(s.x);
        we = ensureVar('rw', 'Rộng ô', s.w);
      }
      if (Math.abs(mB - mT) <= 0.6 && mB > 0.5) {
        var td = ensureVar('td', 'Trên-Dưới', mB);
        ye = td; he = 'h-2*' + td;
      } else if (s.y <= h * 0.5 && s.y + s.h >= h * 0.5 && mB >= 0 && mT >= 0) {
        ye = anchorY(s.y);
        var cnv = Math.abs(mT) <= 0.5 ? '0' : ensureVar('cn', 'Cách trên', mT);
        he = 'h-' + ye + '-' + cnv;
      } else {
        ye = anchorY(s.y);
        he = ensureVar('rh', 'Cao ô', s.h);
      }
      s.formula = 'x=' + xe + '; y=' + ye + '; w=' + we + '; h=' + he;
    } else if (s.type === 'line') {
      s.formula = 'x1=' + anchorX(s.x1) + '; y1=' + anchorY(s.y1) + '; x2=' + anchorX(s.x2) + '; y2=' + anchorY(s.y2);
    } else if (s.type === 'arc') {
      var vg = ensureVar('vg', 'Độ võng', s.bulge || 0);
      s.formula = 'x1=' + anchorX(s.x1) + '; y1=' + anchorY(s.y1) + '; x2=' + anchorX(s.x2) + '; y2=' + anchorY(s.y2) + '; bulge=' + vg;
    } else if (s.type === 'circle') {
      var bk = ensureVar('bk', 'Bán kính', s.r);
      s.formula = 'cx=' + anchorX(s.cx) + '; cy=' + anchorY(s.cy) + '; r=' + bk;
    } else if (s.type === 'point') {
      s.formula = 'x=' + anchorX(s.x) + '; y=' + anchorY(s.y);
    } else {
      // Fallback an toàn cho spline/bezier/shape lạ: giữ nguyên không biến dạng
      return;
    }
    renderVariablesUI();
  }

  // ==================== UNDO / REDO ====================
  function pushUndo() {
    state.undoStack.push(JSON.stringify({ shapes: state.shapes, guides: state.guides }));
    if (state.undoStack.length > 50) state.undoStack.shift();
    state.redoStack = [];
  }

  function doUndo() {
    if (!state.undoStack.length) return;
    state.redoStack.push(JSON.stringify({ shapes: state.shapes, guides: state.guides }));
    var snap = JSON.parse(state.undoStack.pop());
    state.shapes = snap.shapes || [];
    state.guides = snap.guides || [];
    state.selectedIds = [];
    state.selectedVertex = null;
    renderAll();
  }

  function doRedo() {
    if (!state.redoStack.length) return;
    state.undoStack.push(JSON.stringify({ shapes: state.shapes, guides: state.guides }));
    var snap = JSON.parse(state.redoStack.pop());
    state.shapes = snap.shapes || [];
    state.guides = snap.guides || [];
    state.selectedIds = [];
    state.selectedVertex = null;
    renderAll();
  }

  // ==================== TỌA ĐỘ & ZOOM/FIT ====================
  function worldToScreen(wx, wy) {
    var h = canvas.clientHeight || 500;
    return {
      x: state.view.offsetX + wx * state.view.scale,
      y: h - (state.view.offsetY + wy * state.view.scale)
    };
  }

  function screenToWorld(sx, sy) {
    var h = canvas.clientHeight || 500;
    return {
      x: (sx - state.view.offsetX) / state.view.scale,
      y: ((h - sy) - state.view.offsetY) / state.view.scale
    };
  }

  function fitView() {
    var cw = canvasWrap.clientWidth || 600;
    var ch = canvasWrap.clientHeight || 400;
    var w = Math.max(50, numOr(state.params.width, 906));
    var h = Math.max(50, numOr(state.params.height, 2150));
    var availW = Math.max(60, cw - RULER_LEFT - 60);
    var availH = Math.max(60, ch - RULER_TOP - 60);
    var scale = Math.min(availW / w, availH / h);
    state.view.scale = Math.max(0.05, Math.min(4.0, scale));
    state.view.offsetX = RULER_LEFT + (cw - RULER_LEFT - w * state.view.scale) / 2;
    state.view.offsetY = (ch - RULER_TOP - h * state.view.scale) / 2;
    updatePreviewStatusBadge();
    requestDraw();
  }

  function updatePreviewStatusBadge() {
    var el = document.getElementById('previewStatus');
    if (el) {
      el.textContent = 'View Top | X+ → | Y+ ↑ | Zoom: ' + (Math.round(state.view.scale * 1000) / 10) + '%';
    }
  }

  function resizeAllCanvases() {
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    [
      [canvas, ctx, canvasWrap],
      [hSecCanvas, hSecCtx, hSecCanvas ? hSecCanvas.parentElement : null]
    ].forEach(function (pair) {
      var c = pair[0];
      var context = pair[1];
      var wrap = pair[2];
      if (!c || !context || !wrap) return;
      var rect = c.getBoundingClientRect();
      var w = Math.max(40, Math.round(rect.width));
      var h = Math.max(40, Math.round(rect.height));
      if (c.width !== Math.round(w * dpr) || c.height !== Math.round(h * dpr)) {
        c.width = Math.round(w * dpr);
        c.height = Math.round(h * dpr);
      }
      context.setTransform(dpr, 0, 0, dpr, 0, 0);
    });
    requestDraw();
  }

  // ==================== SNAP & HÌNH HỌC ====================
  function getSnapPoints() {
    var pts = [];
    var w = numOr(state.params.width, 906);
    var h = numOr(state.params.height, 2150);
    pts.push({ x: 0, y: 0 }, { x: w, y: 0 }, { x: w, y: h }, { x: 0, y: h });
    pts.push({ x: w / 2, y: 0 }, { x: w / 2, y: h }, { x: 0, y: h / 2 }, { x: w, y: h / 2 });

    (state.shapes || []).forEach(function (s) {
      if (s.type === 'line' || s.type === 'arc') {
        pts.push({ x: s.x1, y: s.y1 }, { x: s.x2, y: s.y2 }, { x: (s.x1 + s.x2) / 2, y: (s.y1 + s.y2) / 2 });
      } else if (s.type === 'rect') {
        pts.push({ x: s.x, y: s.y }, { x: s.x + s.w, y: s.y }, { x: s.x + s.w, y: s.y + s.h }, { x: s.x, y: s.y + s.h });
      } else if (s.type === 'circle') {
        pts.push({ x: s.cx, y: s.cy });
      } else if (s.type === 'point') {
        pts.push({ x: s.x, y: s.y });
      }
    });

    if (state.showGuides) {
      var vGuides = [];
      var hGuides = [];
      (state.guides || []).forEach(function (g) {
        if (!g || g.hidden) return;
        if (g.kind === 'hline') {
          var hy = numOr(g.pos, NaN);
          if (Number.isFinite(hy)) {
            hGuides.push(hy);
            pts.push({ x: 0, y: hy }, { x: w, y: hy });
          }
        } else if (g.kind === 'vline') {
          var vx = numOr(g.pos, NaN);
          if (Number.isFinite(vx)) {
            vGuides.push(vx);
            pts.push({ x: vx, y: 0 }, { x: vx, y: h });
          }
        } else if (g.kind === 'measure') {
          pts.push({ x: g.x1, y: g.y1 }, { x: g.x2, y: g.y2 });
        }
      });

      var interCount = 0;
      for (var vi = 0; vi < vGuides.length && interCount < 250; vi++) {
        for (var hi = 0; hi < hGuides.length && interCount < 250; hi++) {
          pts.push({ x: vGuides[vi], y: hGuides[hi] });
          interCount++;
        }
      }
    }
    return pts;
  }

  function findGuideSnap1D(sx, sy, worldX, worldY) {
    if (!state.snapEnabled || !state.showGuides) return null;
    var bestVDist = 8;
    var bestHDist = 8;
    var snapX = worldX;
    var snapY = worldY;
    var snappedV = false;
    var snappedH = false;

    (state.guides || []).forEach(function (g) {
      if (!g || g.hidden) return;
      if (g.kind === 'vline') {
        var vx = numOr(g.pos, NaN);
        if (!Number.isFinite(vx)) return;
        var spv = worldToScreen(vx, 0);
        var dv = Math.abs(sx - spv.x);
        if (dv < bestVDist) {
          bestVDist = dv;
          snapX = vx;
          snappedV = true;
        }
      } else if (g.kind === 'hline') {
        var hy = numOr(g.pos, NaN);
        if (!Number.isFinite(hy)) return;
        var sph = worldToScreen(0, hy);
        var dh = Math.abs(sy - sph.y);
        if (dh < bestHDist) {
          bestHDist = dh;
          snapY = hy;
          snappedH = true;
        }
      }
    });

    if (!snappedV && !snappedH) return null;
    var rx = round1(snapX);
    var ry = round1(snapY);
    return { x: rx === 0 ? 0 : rx, y: ry === 0 ? 0 : ry, snapped: true };
  }

  function findSnap(sx, sy, anchor) {
    var world = screenToWorld(sx, sy);
    if (!state.snapEnabled) return { x: round1(world.x), y: round1(world.y), snapped: false };
    var best = null;
    var bestDist = 11;
    var pts = getSnapPoints();
    for (var i = 0; i < pts.length; i++) {
      var sp = worldToScreen(pts[i].x, pts[i].y);
      var d = Math.hypot(sp.x - sx, sp.y - sy);
      if (d < bestDist) { bestDist = d; best = pts[i]; }
    }
    if (best) {
      var bx = round1(best.x);
      var by = round1(best.y);
      return { x: bx === 0 ? 0 : bx, y: by === 0 ? 0 : by, snapped: true };
    }
    var gSnap = findGuideSnap1D(sx, sy, world.x, world.y);
    if (gSnap) return gSnap;
    var wx = world.x;
    var wy = world.y;
    if (anchor) {
      var sa = worldToScreen(anchor.x, anchor.y);
      if (Math.abs(sx - sa.x) < 7) wx = anchor.x;
      if (Math.abs(sy - sa.y) < 7) wy = anchor.y;
    }
    return { x: round1(wx), y: round1(wy), snapped: false };
  }

  function computeArcGeometry(x1, y1, x2, y2, bulge) {
    var dx = x2 - x1;
    var dy = y2 - y1;
    var chord = Math.hypot(dx, dy);
    if (chord < 0.01 || Math.abs(bulge) < 0.01) return null;
    var sagitta = Math.abs(bulge);
    var r = (chord * chord) / (8 * sagitta) + sagitta / 2;
    var mx = (x1 + x2) / 2;
    var my = (y1 + y2) / 2;
    var nx = -dy / chord;
    var ny = dx / chord;
    var sign = bulge >= 0 ? 1 : -1;
    var distToCenter = r - sagitta;
    var cx = mx - nx * sign * distToCenter;
    var cy = my - ny * sign * distToCenter;
    var a1 = Math.atan2(y1 - cy, x1 - cx);
    var a2 = Math.atan2(y2 - cy, x2 - cx);
    var midArcX = mx + nx * bulge;
    var midArcY = my + ny * bulge;
    var aMid = Math.atan2(midArcY - cy, midArcX - cx);
    return { cx: cx, cy: cy, r: r, a1: a1, a2: a2, aMid: aMid, midX: midArcX, midY: midArcY };
  }

  function isAngleBetweenCCW(a1, a2, mid) {
    var norm = function (a) { return ((a % (Math.PI * 2)) + Math.PI * 2) % (Math.PI * 2); };
    var n1 = norm(a1);
    var n2 = norm(a2);
    var nm = norm(mid);
    return norm(nm - n1) > norm(n2 - n1);
  }

  function drawArcWorld(s, strokeColor, lineWidth) {
    var g = computeArcGeometry(s.x1, s.y1, s.x2, s.y2, s.bulge || 0);
    if (!g) {
      var p1 = worldToScreen(s.x1, s.y1);
      var p2 = worldToScreen(s.x2, s.y2);
      ctx.beginPath();
      ctx.moveTo(p1.x, p1.y);
      ctx.lineTo(p2.x, p2.y);
      ctx.strokeStyle = strokeColor;
      ctx.lineWidth = lineWidth;
      ctx.stroke();
      return;
    }
    var sc = worldToScreen(g.cx, g.cy);
    var sr = g.r * state.view.scale;
    ctx.beginPath();
    ctx.arc(sc.x, sc.y, sr, -g.a1, -g.a2, isAngleBetweenCCW(-g.a1, -g.a2, -g.aMid));
    ctx.strokeStyle = strokeColor;
    ctx.lineWidth = lineWidth;
    ctx.stroke();
  }

  function calcBulge(p1, p2, p3) {
    var dx = p2.x - p1.x;
    var dy = p2.y - p1.y;
    var len = Math.hypot(dx, dy);
    if (len < 0.01) return 0;
    return (p3.x - (p1.x + p2.x) / 2) * (-dy / len) + (p3.y - (p1.y + p2.y) / 2) * (dx / len);
  }

  // ==================== MARQUEE SELECTION 2 CHIỀU (TRÁI→PHẢI WINDOW | PHẢI→TRÁI CROSSING) ====================
  function segIntersectsBox(x1, y1, x2, y2, minX, minY, maxX, maxY) {
    var t0 = 0;
    var t1 = 1;
    var dx = x2 - x1;
    var dy = y2 - y1;
    var p = [-dx, dx, -dy, dy];
    var q = [x1 - minX, maxX - x1, y1 - minY, maxY - y1];
    for (var i = 0; i < 4; i++) {
      if (Math.abs(p[i]) < 1e-8) {
        if (q[i] < 0) return false;
      } else {
        var r = q[i] / p[i];
        if (p[i] < 0) {
          if (r > t1) return false;
          if (r > t0) t0 = r;
        } else {
          if (r < t0) return false;
          if (r < t1) t1 = r;
        }
      }
    }
    return t0 <= t1;
  }

  function shapeMatchesMarquee(s, minX, minY, maxX, maxY, isWindowMode) {
    if (!s || !isShapeVisible(s)) return false;
    if (s.type === 'point') {
      var sp = worldToScreen(s.x, s.y);
      return (sp.x >= minX && sp.x <= maxX && sp.y >= minY && sp.y <= maxY);
    }
    if (s.type === 'line') {
      var a = worldToScreen(s.x1, s.y1);
      var b = worldToScreen(s.x2, s.y2);
      if (isWindowMode) {
        return (a.x >= minX && a.x <= maxX && a.y >= minY && a.y <= maxY &&
                b.x >= minX && b.x <= maxX && b.y >= minY && b.y <= maxY);
      }
      return segIntersectsBox(a.x, a.y, b.x, b.y, minX, minY, maxX, maxY);
    }
    if (s.type === 'rect') {
      var tl = worldToScreen(s.x, s.y + s.h);
      var br = worldToScreen(s.x + s.w, s.y);
      if (isWindowMode) {
        return (tl.x >= minX && br.x <= maxX && tl.y >= minY && br.y <= maxY);
      }
      if (s.job === 'pocket') {
        return !(br.x < minX || tl.x > maxX || br.y < minY || tl.y > maxY);
      }
      return segIntersectsBox(tl.x, tl.y, br.x, tl.y, minX, minY, maxX, maxY) ||
             segIntersectsBox(br.x, tl.y, br.x, br.y, minX, minY, maxX, maxY) ||
             segIntersectsBox(br.x, br.y, tl.x, br.y, minX, minY, maxX, maxY) ||
             segIntersectsBox(tl.x, br.y, tl.x, tl.y, minX, minY, maxX, maxY);
    }
    if (s.type === 'circle') {
      var sc = worldToScreen(s.cx, s.cy);
      var sr = s.r * state.view.scale;
      if (isWindowMode) {
        return (sc.x - sr >= minX && sc.x + sr <= maxX && sc.y - sr >= minY && sc.y + sr <= maxY);
      }
      var cxClamped = Math.max(minX, Math.min(sc.x, maxX));
      var cyClamped = Math.max(minY, Math.min(sc.y, maxY));
      return Math.hypot(sc.x - cxClamped, sc.y - cyClamped) <= sr;
    }
    if (s.type === 'arc') {
      var p1 = worldToScreen(s.x1, s.y1);
      var p2 = worldToScreen(s.x2, s.y2);
      var g = computeArcGeometry(s.x1, s.y1, s.x2, s.y2, s.bulge || 0);
      var pm = g ? worldToScreen(g.midX, g.midY) : p1;
      if (isWindowMode) {
        return [p1, p2, pm].every(function (pt) {
          return pt.x >= minX && pt.x <= maxX && pt.y >= minY && pt.y <= maxY;
        });
      }
      return segIntersectsBox(p1.x, p1.y, pm.x, pm.y, minX, minY, maxX, maxY) ||
             segIntersectsBox(pm.x, pm.y, p2.x, p2.y, minX, minY, maxX, maxY);
    }
    return false;
  }

  function applyDirectionalMarqueeSelection(startX, startY, curX, curY, additive) {
    var minX = Math.min(startX, curX);
    var maxX = Math.max(startX, curX);
    var minY = Math.min(startY, curY);
    var maxY = Math.max(startY, curY);
    if (Math.hypot(maxX - minX, maxY - minY) <= 4) return;

    // Trái -> Phải (Window: bao trọn); Phải -> Trái (Crossing: chạm là chọn)
    var isWindowMode = (curX >= startX);
    state.selectedVertex = null;
    if (!additive) state.selectedIds = [];

    var groupInfo = computeAssignedContourGroups(state.shapes);
    (state.shapes || []).forEach(function (s) {
      if (!isShapeVisible(s) || groupInfo.byShapeId[s.id]) return;
      if (shapeMatchesMarquee(s, minX, minY, maxX, maxY, isWindowMode) && state.selectedIds.indexOf(s.id) === -1) {
        state.selectedIds.push(s.id);
      }
    });

    groupInfo.groups.forEach(function (grp) {
      var vis = grp.shapes.filter(isShapeVisible);
      if (!vis.length) return;
      var grpHit = isWindowMode
        ? vis.every(function (sh) { return shapeMatchesMarquee(sh, minX, minY, maxX, maxY, true); })
        : vis.some(function (sh) { return shapeMatchesMarquee(sh, minX, minY, maxX, maxY, false); });
      if (grpHit) {
        vis.forEach(function (sh) {
          if (state.selectedIds.indexOf(sh.id) === -1) state.selectedIds.push(sh.id);
        });
      }
    });

    updateSelectionUI();
    syncFormulaBarForSelection();
  }

  // ==================== VẼ RULERS + PREVIEW CHÍNH ====================
  function niceStep(target) {
    var v = Math.max(target, 0.001);
    var exp = Math.floor(Math.log10(v));
    var base = Math.pow(10, exp);
    var r = v / base;
    if (r <= 1) return base;
    if (r <= 2) return 2 * base;
    if (r <= 5) return 5 * base;
    return 10 * base;
  }

  function drawRulers(cw, ch) {
    var step = niceStep(65 / state.view.scale);
    ctx.save();
    ctx.fillStyle = '#f1f5f9';
    ctx.fillRect(0, 0, cw, RULER_TOP);
    ctx.fillRect(0, 0, RULER_LEFT, ch);
    ctx.strokeStyle = '#cbd5e1';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(RULER_LEFT, RULER_TOP);
    ctx.lineTo(cw, RULER_TOP);
    ctx.moveTo(RULER_LEFT, RULER_TOP);
    ctx.lineTo(RULER_LEFT, ch);
    ctx.stroke();

    ctx.fillStyle = '#475569';
    ctx.font = '10px "Segoe UI", sans-serif';

    var minWX = screenToWorld(RULER_LEFT, 0).x;
    var maxWX = screenToWorld(cw, 0).x;
    var startX = Math.floor(minWX / step) * step;
    ctx.textAlign = 'center';
    for (var wx = startX; wx <= maxWX; wx += step) {
      var sx = worldToScreen(wx, 0).x;
      if (sx < RULER_LEFT) continue;
      ctx.beginPath();
      ctx.moveTo(sx, RULER_TOP - 5);
      ctx.lineTo(sx, RULER_TOP);
      ctx.stroke();
      ctx.fillText(String(Math.round(wx)), sx, RULER_TOP - 8);
    }

    var minWY = screenToWorld(0, ch).y;
    var maxWY = screenToWorld(0, RULER_TOP).y;
    var startY = Math.floor(minWY / step) * step;
    ctx.textAlign = 'right';
    for (var wy = startY; wy <= maxWY; wy += step) {
      var sy = worldToScreen(0, wy).y;
      if (sy < RULER_TOP) continue;
      ctx.beginPath();
      ctx.moveTo(RULER_LEFT - 5, sy);
      ctx.lineTo(RULER_LEFT, sy);
      ctx.stroke();
      ctx.fillText(String(Math.round(wy)), RULER_LEFT - 7, sy + 3);
    }

    ctx.fillStyle = '#e2e8f0';
    ctx.fillRect(0, 0, RULER_LEFT, RULER_TOP);
    ctx.fillStyle = '#334155';
    ctx.textAlign = 'center';
    ctx.fillText('mm', RULER_LEFT / 2, 15);
    ctx.restore();
  }

  function drawTagBadge(x, y, text, color) {
    ctx.save();
    ctx.font = 'bold 10px "Segoe UI", sans-serif';
    var padX = 5;
    var tw = ctx.measureText(text).width + padX * 2;
    ctx.fillStyle = 'rgba(255,255,255,0.92)';
    ctx.strokeStyle = color;
    ctx.lineWidth = 1;
    ctx.fillRect(x - tw / 2, y - 9, tw, 16);
    ctx.strokeRect(x - tw / 2, y - 9, tw, 16);
    ctx.fillStyle = color;
    ctx.textAlign = 'center';
    ctx.fillText(text, x, y + 3);
    ctx.restore();
  }

  function requestDraw() {
    if (state.paused || rafPending) return;
    rafPending = true;
    window.requestAnimationFrame(function () {
      rafPending = false;
      drawMainPreview();
      drawCompositeSections();
    });
  }

  function drawMainPreview() {
    var cw = canvas.clientWidth || 600;
    var ch = canvas.clientHeight || 400;
    ctx.clearRect(0, 0, cw, ch);

    var w = Math.max(50, numOr(state.params.width, 906));
    var h = Math.max(50, numOr(state.params.height, 2150));
    var gap = Math.max(0, numOr(state.params.gap, 0));
    var dk = Math.max(0, numOr(state.params.frameWidth, 0));

    // Khung bao tham chiếu bên ngoài cánh (nếu dk > 0)
    if (dk > 0) {
      var oTL = worldToScreen(-gap - dk, h + gap + dk);
      var oBR = worldToScreen(w + gap + dk, 0);
      ctx.save();
      ctx.strokeStyle = '#94a3b8';
      ctx.lineWidth = 1;
      ctx.setLineDash([4, 3]);
      ctx.strokeRect(oTL.x, oTL.y, oBR.x - oTL.x, oBR.y - oTL.y);
      ctx.restore();
    }

    // Khe hở (nếu gap > 0)
    if (gap > 0) {
      var gTL = worldToScreen(-gap, h + gap);
      var gBR = worldToScreen(w + gap, -gap);
      ctx.save();
      ctx.strokeStyle = '#cbd5e1';
      ctx.lineWidth = 1;
      ctx.setLineDash([2, 2]);
      ctx.strokeRect(gTL.x, gTL.y, gBR.x - gTL.x, gBR.y - gTL.y);
      ctx.restore();
    }

    // Thân cánh Composite (bảo toàn 100% tấm gốc)
    var pTL = worldToScreen(0, h);
    var pBR = worldToScreen(w, 0);
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(pTL.x, pTL.y, pBR.x - pTL.x, pBR.y - pTL.y);
    ctx.strokeStyle = '#0f172a';
    ctx.lineWidth = 1.8;
    ctx.strokeRect(pTL.x, pTL.y, pBR.x - pTL.x, pBR.y - pTL.y);

    // Đánh dấu Cạnh Khóa (cạnh chính X=0) bên trái cánh
    var lockRefX = -(dk > 0 ? gap + dk : gap);
    var lockTop = worldToScreen(lockRefX, h * 0.82);
    var lockBot = worldToScreen(lockRefX, h * 0.18);
    var lockLineX = Math.round(lockTop.x - 14);
    ctx.save();
    ctx.strokeStyle = '#dc2626';
    ctx.lineWidth = 4;
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(lockLineX, lockTop.y);
    ctx.lineTo(lockLineX, lockBot.y);
    ctx.stroke();
    ctx.fillStyle = '#dc2626';
    ctx.font = '700 10px sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'bottom';
    ctx.translate(lockLineX - 5, (lockTop.y + lockBot.y) * 0.5);
    ctx.rotate(-Math.PI / 2);
    ctx.fillText('CẠNH KHÓA', 0, 0);
    ctx.restore();

    // Đường gióng thước & Guides (xanh lá VLine, đỏ HLine; cam đậm khi hover/sửa trong tab Guides)
    if (state.showGuides) {
      (state.guides || []).forEach(function (g) {
        if (!g || g.hidden) return;
        var isHl = !!(state.highlightedGuideId && state.highlightedGuideId === g.id);
        ctx.save();
        ctx.setLineDash(isHl ? [7, 3] : [5, 4]);
        ctx.lineWidth = isHl ? 2.2 : 1.15;
        if (g.kind === 'hline') {
          var posH = numOr(g.pos, 0);
          var sp = worldToScreen(0, posH);
          ctx.strokeStyle = isHl ? '#f59e0b' : 'rgba(220, 38, 38, 0.72)';
          ctx.beginPath(); ctx.moveTo(RULER_LEFT, sp.y); ctx.lineTo(cw, sp.y); ctx.stroke();
          if (isHl) drawTagBadge(Math.min(cw - 60, RULER_LEFT + 68), sp.y - 12, (g.name || 'hline') + ' = ' + posH, '#b91c1c');
        } else if (g.kind === 'vline') {
          var posV = numOr(g.pos, 0);
          var spv = worldToScreen(posV, 0);
          ctx.strokeStyle = isHl ? '#f59e0b' : 'rgba(22, 163, 74, 0.72)';
          ctx.beginPath(); ctx.moveTo(spv.x, RULER_TOP); ctx.lineTo(spv.x, ch); ctx.stroke();
          if (isHl) drawTagBadge(spv.x, Math.min(ch - 20, RULER_TOP + 22), (g.name || 'vline') + ' = ' + posV, '#15803d');
        } else if (g.kind === 'measure') {
          var a = worldToScreen(g.x1, g.y1);
          var b = worldToScreen(g.x2, g.y2);
          ctx.strokeStyle = isHl ? '#f59e0b' : '#0284c7';
          ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke();
        }
        ctx.restore();
      });
    }

    // Các nét / hình trên cánh
    (state.shapes || []).forEach(function (s) {
      if (!isShapeVisible(s)) return;
      var isSel = state.selectedIds.indexOf(s.id) !== -1;
      var isHoverVar = !!(state.highlightedSymbol && s.formula && new RegExp('\\b' + state.highlightedSymbol + '\\b', 'i').test(s.formula));
      var isHoverLine = !!(state.highlightedShapeId && state.highlightedShapeId === s.id);
      var meta = JOB_META[s.job] || null;
      var stroke = isSel ? '#f59e0b' : ((isHoverVar || isHoverLine) ? '#06b6d4' : (meta ? meta.color : '#1f2937'));
      var lw = (isSel || isHoverVar || isHoverLine) ? 2.8 : 1.7;

      if (s.type === 'line') {
        var a = worldToScreen(s.x1, s.y1);
        var b = worldToScreen(s.x2, s.y2);
        ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y);
        ctx.strokeStyle = stroke; ctx.lineWidth = lw; ctx.stroke();
      } else if (s.type === 'rect') {
        var tl = worldToScreen(s.x, s.y + s.h);
        var br = worldToScreen(s.x + s.w, s.y);
        if (meta && meta.fill) { ctx.fillStyle = meta.fill; ctx.fillRect(tl.x, tl.y, br.x - tl.x, br.y - tl.y); }
        ctx.strokeStyle = stroke; ctx.lineWidth = lw; ctx.strokeRect(tl.x, tl.y, br.x - tl.x, br.y - tl.y);
      } else if (s.type === 'circle') {
        var sc = worldToScreen(s.cx, s.cy);
        var sr = Math.max(1, s.r * state.view.scale);
        ctx.beginPath(); ctx.arc(sc.x, sc.y, sr, 0, Math.PI * 2);
        if (meta && meta.fill) { ctx.fillStyle = meta.fill; ctx.fill(); }
        ctx.strokeStyle = stroke; ctx.lineWidth = lw; ctx.stroke();
      } else if (s.type === 'arc') {
        drawArcWorld(s, stroke, lw);
      } else if (s.type === 'point') {
        var sp = worldToScreen(s.x, s.y);
        ctx.save();
        ctx.strokeStyle = isSel ? '#f59e0b' : '#0284c7';
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.moveTo(sp.x - 5, sp.y); ctx.lineTo(sp.x + 5, sp.y);
        ctx.moveTo(sp.x, sp.y - 5); ctx.lineTo(sp.x, sp.y + 5);
        ctx.stroke();
        ctx.restore();
      }
    });

    // Vẽ khung bao nét đứt khi chọn Group (>= 2 nét) và đúng 1 Tag Badge cho mỗi Group công việc
    var groupInfo = computeAssignedContourGroups(state.shapes);
    groupInfo.groups.forEach(function (grp) {
      var visShapes = grp.shapes.filter(isShapeVisible);
      if (!visShapes.length) return;
      var gb = computeShapesBounds(visShapes);
      if (!gb) return;
      var tlG = worldToScreen(gb.minX, gb.maxY);
      var brG = worldToScreen(gb.maxX, gb.minY);
      var allSel = visShapes.every(function (sh) {
        return state.selectedIds.indexOf(sh.id) !== -1;
      });
      if (allSel && visShapes.length >= 2) {
        ctx.save();
        ctx.setLineDash([5, 3]);
        ctx.strokeStyle = 'rgba(245, 158, 11, 0.85)';
        ctx.lineWidth = 1.4;
        ctx.strokeRect(tlG.x - 4, tlG.y - 4, Math.max(4, brG.x - tlG.x) + 8, Math.max(4, brG.y - tlG.y) + 8);
        ctx.restore();
      }
      var metaG = JOB_META[grp.job] || null;
      if (state.showTags && metaG) {
        var boxW = Math.abs(brG.x - tlG.x);
        var boxH = Math.abs(brG.y - tlG.y);
        var tagGX = (tlG.x + brG.x) / 2;
        var tagGY = (boxH >= 48 && boxW >= 40) ? (tlG.y + 14) : ((tlG.y + brG.y) / 2);
        drawTagBadge(tagGX, tagGY, grp.layerName || metaG.short, metaG.color);
      }
    });

    // Vẽ 2 đầu mút Trái/Dưới (#2563eb) và Phải/Trên (#0d9488) khi chọn đúng 1 Line hoặc Arc
    if (state.selectedIds.length === 1) {
      var selShape = state.shapes.find(function (item) { return item.id === state.selectedIds[0]; });
      if (selShape && isShapeVisible(selShape) && (selShape.type === 'line' || selShape.type === 'arc')) {
        var isHorizEp = Math.abs(selShape.x1 - selShape.x2) >= 0.5;
        var swapEp = isHorizEp ? (selShape.x1 > selShape.x2) : (selShape.y1 > selShape.y2);
        var eps = [
          { pt: 1, wx: selShape.x1, wy: selShape.y1, isFirstCol: !swapEp },
          { pt: 2, wx: selShape.x2, wy: selShape.y2, isFirstCol: swapEp }
        ];
        eps.forEach(function (ep) {
          var spEp = worldToScreen(ep.wx, ep.wy);
          var epColor = ep.isFirstCol ? '#2563eb' : '#0d9488';
          var epLbl = ep.isFirstCol ? 'T' : 'P';
          ctx.save();
          ctx.beginPath();
          ctx.arc(spEp.x, spEp.y, 4.2, 0, Math.PI * 2);
          ctx.fillStyle = epColor;
          ctx.fill();
          ctx.strokeStyle = '#ffffff';
          ctx.lineWidth = 1.4;
          ctx.stroke();

          if (state.selectedVertex && state.selectedVertex.id === selShape.id && state.selectedVertex.pt === ep.pt) {
            ctx.beginPath();
            ctx.arc(spEp.x, spEp.y, 6, 0, Math.PI * 2);
            ctx.strokeStyle = '#ea580c';
            ctx.lineWidth = 2;
            ctx.stroke();
          }

          ctx.font = 'bold 9px "Segoe UI", sans-serif';
          ctx.textAlign = 'center';
          ctx.textBaseline = 'bottom';
          var lx = spEp.x;
          var ly = spEp.y - 7;
          ctx.strokeStyle = 'rgba(255,255,255,0.92)';
          ctx.lineWidth = 2.5;
          ctx.strokeText(epLbl, lx, ly);
          ctx.fillStyle = epColor;
          ctx.fillText(epLbl, lx, ly);
          ctx.restore();
        });
      }
    }

    if (state.draw) drawRubberBand();

    // Marquee 2 chiều: Trái->Phải xanh dương nét liền | Phải->Trái xanh lá nét đứt
    if (state.tool === 'select' && state.marquee && state.marquee.active) {
      var mq = state.marquee;
      var minX = Math.min(mq.startX, mq.curX);
      var minY = Math.min(mq.startY, mq.curY);
      var bw = Math.abs(mq.curX - mq.startX);
      var bh = Math.abs(mq.curY - mq.startY);
      if (bw > 2 || bh > 2) {
        var isWin = (mq.curX >= mq.startX);
        ctx.save();
        ctx.fillStyle = isWin ? 'rgba(37, 99, 235, 0.14)' : 'rgba(22, 163, 74, 0.14)';
        ctx.strokeStyle = isWin ? '#2563eb' : '#16a34a';
        ctx.lineWidth = 1.4;
        ctx.setLineDash(isWin ? [] : [5, 3]);
        ctx.fillRect(minX, minY, bw, bh);
        ctx.strokeRect(minX, minY, bw, bh);
        ctx.restore();
      }
    }

    if (state.hoverSnap && state.hoverSnap.snapped) {
      var hs = worldToScreen(state.hoverSnap.x, state.hoverSnap.y);
      ctx.beginPath(); ctx.arc(hs.x, hs.y, 4.5, 0, Math.PI * 2);
      ctx.fillStyle = '#f59e0b'; ctx.fill();
      ctx.strokeStyle = '#fff'; ctx.lineWidth = 1.4; ctx.stroke();
    }

    drawRulers(cw, ch);
  }

  function drawRubberBand() {
    var d = state.draw;
    ctx.save();
    ctx.strokeStyle = '#ef4444';
    ctx.lineWidth = 1.5;
    if (d.tool === 'line' && d.p1 && d.cur) {
      var a = worldToScreen(d.p1.x, d.p1.y);
      var b = worldToScreen(d.cur.x, d.cur.y);
      ctx.beginPath(); ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y); ctx.stroke();
      drawLabel(round1(Math.hypot(d.cur.x - d.p1.x, d.cur.y - d.p1.y)) + ' mm', (a.x + b.x) / 2, (a.y + b.y) / 2 - 8);
    } else if (d.tool === 'rect' && d.p1 && d.cur) {
      var rw = Math.abs(d.cur.x - d.p1.x);
      var rh = Math.abs(d.cur.y - d.p1.y);
      var tl = worldToScreen(Math.min(d.p1.x, d.cur.x), Math.max(d.p1.y, d.cur.y));
      var br = worldToScreen(Math.max(d.p1.x, d.cur.x), Math.min(d.p1.y, d.cur.y));
      ctx.strokeRect(tl.x, tl.y, br.x - tl.x, br.y - tl.y);
      drawLabel(round1(rw) + ' x ' + round1(rh) + ' mm', (tl.x + br.x) / 2, tl.y - 8);
    } else if (d.tool === 'circle' && d.p1 && d.cur) {
      var r = Math.hypot(d.cur.x - d.p1.x, d.cur.y - d.p1.y);
      var sc = worldToScreen(d.p1.x, d.p1.y);
      ctx.beginPath(); ctx.arc(sc.x, sc.y, r * state.view.scale, 0, Math.PI * 2); ctx.stroke();
      drawLabel('R = ' + round1(r) + ' mm', sc.x, sc.y - r * state.view.scale - 8);
    } else if (d.tool === 'arc') {
      if (d.step === 1 && d.p1 && d.cur) {
        var pa = worldToScreen(d.p1.x, d.p1.y);
        var pb = worldToScreen(d.cur.x, d.cur.y);
        ctx.setLineDash([4, 3]);
        ctx.beginPath(); ctx.moveTo(pa.x, pa.y); ctx.lineTo(pb.x, pb.y); ctx.stroke();
      } else if (d.step === 2 && d.p1 && d.p2 && d.cur) {
        var bulge = calcBulge(d.p1, d.p2, d.cur);
        drawArcWorld({ x1: d.p1.x, y1: d.p1.y, x2: d.p2.x, y2: d.p2.y, bulge: bulge }, '#ef4444', 1.6);
      }
    } else if (d.tool === 'tape' && d.cur) {
      ctx.setLineDash([5, 4]); ctx.strokeStyle = '#0284c7';
      if (d.axisGuide === 'h') {
        var sp = worldToScreen(0, d.cur.y);
        ctx.beginPath(); ctx.moveTo(RULER_LEFT, sp.y); ctx.lineTo(canvas.clientWidth, sp.y); ctx.stroke();
        drawLabel('Offset Y: ' + round1(Math.abs(d.cur.y - d.originVal)) + ' mm', canvas.clientWidth / 2, sp.y - 8);
      } else if (d.axisGuide === 'v') {
        var spv = worldToScreen(d.cur.x, 0);
        ctx.beginPath(); ctx.moveTo(spv.x, RULER_TOP); ctx.lineTo(spv.x, canvas.clientHeight); ctx.stroke();
        drawLabel('Offset X: ' + round1(Math.abs(d.cur.x - d.originVal)) + ' mm', spv.x + 55, RULER_TOP + 18);
      } else if (d.p1) {
        var ta = worldToScreen(d.p1.x, d.p1.y);
        var tb = worldToScreen(d.cur.x, d.cur.y);
        ctx.beginPath(); ctx.moveTo(ta.x, ta.y); ctx.lineTo(tb.x, tb.y); ctx.stroke();
        drawLabel(round1(Math.hypot(d.cur.x - d.p1.x, d.cur.y - d.p1.y)) + ' mm', (ta.x + tb.x) / 2, (ta.y + tb.y) / 2 - 8);
      }
    }
    ctx.restore();
  }

  function drawLabel(text, sx, sy) {
    ctx.fillStyle = '#0f172a';
    ctx.font = 'bold 11px "Segoe UI", sans-serif';
    ctx.textAlign = 'center';
    ctx.fillText(text, sx, sy);
  }

  // ==================== MÔ PHỎNG MẶT CẮT NGANG & ĐỨNG KHUNG CỬA COMPOSITE ====================
  function drawDimLine(c, x1, y1, x2, y2, text, offset, vertical) {
    c.save();
    c.strokeStyle = '#475569';
    c.fillStyle = '#0f172a';
    c.lineWidth = 0.9;
    c.font = 'bold 10px "Segoe UI", sans-serif';
    c.textAlign = 'center';
    if (!vertical) {
      var dy = y1 + offset;
      c.beginPath();
      c.moveTo(x1, y1); c.lineTo(x1, dy + (offset >= 0 ? 4 : -4));
      c.moveTo(x2, y2); c.lineTo(x2, dy + (offset >= 0 ? 4 : -4));
      c.moveTo(x1, dy); c.lineTo(x2, dy);
      c.stroke();
      c.fillText(text, (x1 + x2) / 2, dy + (offset >= 0 ? 12 : -4));
    } else {
      var dx = x1 + offset;
      c.beginPath();
      c.moveTo(x1, y1); c.lineTo(dx + (offset >= 0 ? 4 : -4), y1);
      c.moveTo(x2, y2); c.lineTo(dx + (offset >= 0 ? 4 : -4), y2);
      c.moveTo(dx, y1); c.lineTo(dx, y2);
      c.stroke();
      c.save();
      c.translate(dx + (offset >= 0 ? 12 : -5), (y1 + y2) / 2);
      c.rotate(-Math.PI / 2);
      c.fillText(text, 0, 0);
      c.restore();
    }
    c.restore();
  }

  function drawCompositeSections() {
    var w = Math.max(100, numOr(state.params.width, 906));
    var h = Math.max(100, numOr(state.params.height, 2150));
    var t = Math.max(0, numOr(state.params.thickness, 42));
    var kb = Math.max(0, numOr(state.params.frameDepth, 100));
    var dk = Math.max(0, numOr(state.params.frameWidth, 42));
    var nc = Math.max(0, numOr(state.params.casingWidth, 60));
    var hc = Math.max(0, numOr(state.params.rebateDepth, 15));
    var kh = Math.max(0, numOr(state.params.gap, 3));

    var oChoW = round1(w + 2 * kh + 2 * dk);
    var oChoH = round1(h + 2 * kh + dk);
    var readoutEl = document.getElementById('compositeCalcReadout');
    if (readoutEl) {
      readoutEl.textContent = 'Ô chờ: ' + oChoW + ' × ' + oChoH + ' | Cánh: ' + w + ' × ' + h + ' × ' + t + ' mm';
    }

    if (hSecCanvas && hSecCtx) {
      drawHorizontalCompositeSection(w, t, kb, dk, nc, hc, kh, oChoW);
    }
  }

  function drawHorizontalCompositeSection(w, t, kb, dk, nc, hc, kh, oChoW) {
    var cw = hSecCanvas.clientWidth || 280;
    var ch = hSecCanvas.clientHeight || 150;
    hSecCtx.clearRect(0, 0, cw, ch);

    var totalVisualW = Math.max(200, oChoW + nc * 2);
    var visualH = Math.max(80, kb + 40);
    var sc = Math.min((cw - 48) / totalVisualW, (ch - 56) / visualH);
    sc = Math.max(0.15, Math.min(sc, 1.5));

    var cx = cw / 2;
    var cy = ch / 2 - 4;
    var leftOuter = cx - (oChoW * sc) / 2;
    var rightOuter = cx + (oChoW * sc) / 2;
    var jambTop = cy - (kb * sc) / 2;
    var jambH = Math.max(12, kb * sc);
    var jambThick = Math.max(4, dk * sc);

    // Tường xây 2 bên
    hSecCtx.fillStyle = '#e2e8f0';
    hSecCtx.fillRect(8, jambTop, leftOuter - 8, jambH);
    hSecCtx.fillRect(rightOuter, jambTop, cw - rightOuter - 8, jambH);

    // Khung bao Composite trái & phải (nếu dk > 0 && kb > 0)
    if (dk > 0 && kb > 0) {
      [leftOuter, rightOuter - jambThick].forEach(function (jx, idx) {
        hSecCtx.fillStyle = '#dbeafe';
        hSecCtx.strokeStyle = '#1e3a8a';
        hSecCtx.lineWidth = 1.3;
        hSecCtx.fillRect(jx, jambTop, jambThick, jambH);
        hSecCtx.strokeRect(jx, jambTop, jambThick, jambH);

        // Hèm cửa (Rebate stop) nếu hc > 0
        if (hc > 0) {
          var stopW = Math.max(2, (dk - hc) * sc * 0.55);
          var stopH = Math.max(4, jambH - Math.max(6, t * sc));
          var sx = idx === 0 ? jx + jambThick - stopW : jx;
          hSecCtx.fillStyle = '#bfdbfe';
          hSecCtx.fillRect(sx, jambTop + jambH - stopH, stopW, stopH);
          hSecCtx.strokeRect(sx, jambTop + jambH - stopH, stopW, stopH);
        }

        // Nẹp chỉ L ôm tường nếu nc > 0
        if (nc > 0) {
          var leg = Math.min(28, Math.max(5, nc * sc));
          hSecCtx.fillStyle = '#fef3c7';
          hSecCtx.strokeStyle = '#b45309';
          hSecCtx.lineWidth = 1.1;
          var nx = idx === 0 ? jx - leg : jx + jambThick;
          hSecCtx.fillRect(nx, jambTop - 4, leg + 4, 4);
          hSecCtx.strokeRect(nx, jambTop - 4, leg + 4, 4);
          hSecCtx.fillRect(nx, jambTop + jambH, leg + 4, 4);
          hSecCtx.strokeRect(nx, jambTop + jambH, leg + 4, 4);
        }
      });
    }

    // Cánh cửa Composite nằm giữa
    var doorPxW = w * sc;
    var doorPxT = Math.max(4, t * sc);
    var doorX = cx - doorPxW / 2;
    var doorY = jambTop + 2;
    hSecCtx.fillStyle = '#f8fafc';
    hSecCtx.strokeStyle = '#0f172a';
    hSecCtx.lineWidth = 1.5;
    hSecCtx.fillRect(doorX, doorY, doorPxW, doorPxT);
    hSecCtx.strokeRect(doorX, doorY, doorPxW, doorPxT);

    // Dimensions giống Hình 1
    drawDimLine(hSecCtx, doorX, doorY, doorX + doorPxW, doorY, 'Cánh: ' + w, -12, false);
    drawDimLine(hSecCtx, leftOuter, jambTop + jambH, rightOuter, jambTop + jambH, 'Ô chờ: ' + oChoW, 14, false);
    if (kb > 0) drawDimLine(hSecCtx, rightOuter + 4, jambTop, rightOuter + 4, jambTop + jambH, 'KB ' + kb, 10, true);
  }

  // ==================== HIT TEST, MOVE, OFFSET ====================
  function distToSegment(px, py, x1, y1, x2, y2) {
    var vx = x2 - x1;
    var vy = y2 - y1;
    var len2 = vx * vx + vy * vy;
    if (len2 === 0) return Math.hypot(px - x1, py - y1);
    var t = Math.max(0, Math.min(1, ((px - x1) * vx + (py - y1) * vy) / len2));
    return Math.hypot(px - (x1 + t * vx), py - (y1 + t * vy));
  }

  function hitTestVertex(wx, wy) {
    var vTol = Math.max(5, 9 / state.view.scale);
    var best = null;
    var bestDist = vTol + 1e-9;
    var bestIsSel = false;

    function consider(s, ptIdx, vx, vy, isSel) {
      var d = Math.hypot(wx - vx, wy - vy);
      if (d > vTol) return;
      if (d < bestDist - 1e-6 || (Math.abs(d - bestDist) <= 1e-6 && isSel && !bestIsSel)) {
        bestDist = d;
        best = { shape: s, pt: ptIdx };
        bestIsSel = isSel;
      }
    }

    for (var i = state.shapes.length - 1; i >= 0; i--) {
      var s = state.shapes[i];
      if (!isShapeVisible(s)) continue;
      var isSel = state.selectedIds.indexOf(s.id) !== -1;
      if (s.type === 'point') {
        consider(s, 0, s.x, s.y, isSel);
      } else if (s.type === 'line' || s.type === 'arc') {
        consider(s, 1, s.x1, s.y1, isSel);
        consider(s, 2, s.x2, s.y2, isSel);
      }
    }
    return best;
  }

  function hitTestShape(wx, wy) {
    var tol = Math.max(4, 7 / state.view.scale);
    for (var i = state.shapes.length - 1; i >= 0; i--) {
      var s = state.shapes[i];
      if (!isShapeVisible(s)) continue;
      if (s.type === 'point') {
        if (Math.hypot(wx - s.x, wy - s.y) <= tol * 1.3) return s;
      } else if (s.type === 'line') {
        if (distToSegment(wx, wy, s.x1, s.y1, s.x2, s.y2) <= tol) return s;
      } else if (s.type === 'rect') {
        var onEdge =
          distToSegment(wx, wy, s.x, s.y, s.x + s.w, s.y) <= tol ||
          distToSegment(wx, wy, s.x + s.w, s.y, s.x + s.w, s.y + s.h) <= tol ||
          distToSegment(wx, wy, s.x + s.w, s.y + s.h, s.x, s.y + s.h) <= tol ||
          distToSegment(wx, wy, s.x, s.y + s.h, s.x, s.y) <= tol;
        if (onEdge || (s.job === 'pocket' && wx >= s.x && wx <= s.x + s.w && wy >= s.y && wy <= s.y + s.h)) return s;
      } else if (s.type === 'circle') {
        var d = Math.hypot(wx - s.cx, wy - s.cy);
        if (Math.abs(d - s.r) <= tol || (s.job === 'pocket' && d <= s.r)) return s;
      } else if (s.type === 'arc') {
        var g = computeArcGeometry(s.x1, s.y1, s.x2, s.y2, s.bulge || 0);
        if (!g) {
          if (distToSegment(wx, wy, s.x1, s.y1, s.x2, s.y2) <= tol) return s;
        } else if (Math.abs(Math.hypot(wx - g.cx, wy - g.cy) - g.r) <= tol) return s;
      }
    }
    return null;
  }

  function moveShape(s, dx, dy) {
    if (s.type === 'line' || s.type === 'arc') {
      s.x1 = round1(s.x1 + dx); s.y1 = round1(s.y1 + dy);
      s.x2 = round1(s.x2 + dx); s.y2 = round1(s.y2 + dy);
    } else if (s.type === 'rect' || s.type === 'point') {
      s.x = round1(s.x + dx); s.y = round1(s.y + dy);
    } else if (s.type === 'circle') {
      s.cx = round1(s.cx + dx); s.cy = round1(s.cy + dy);
    }
  }

  function applyOffsetToShape(s, dist, inward) {
    var sign = inward ? 1 : -1;
    if (s.type === 'rect') {
      var nw = round1(s.w - 2 * sign * dist);
      var nh = round1(s.h - 2 * sign * dist);
      if (nw <= 1 || nh <= 1) return null;
      return { id: nextId('r'), type: 'rect', x: round1(s.x + sign * dist), y: round1(s.y + sign * dist), w: nw, h: nh, job: s.job || null };
    }
    if (s.type === 'circle') {
      var nr = round1(s.r - sign * dist);
      if (nr <= 0.5) return null;
      return { id: nextId('c'), type: 'circle', cx: s.cx, cy: s.cy, r: nr, job: s.job || null };
    }
    if (s.type === 'line') {
      var dx = s.x2 - s.x1;
      var dy = s.y2 - s.y1;
      var len = Math.hypot(dx, dy);
      if (len < 0.1) return null;
      var nx = (-dy / len) * sign * dist;
      var ny = (dx / len) * sign * dist;
      return { id: nextId('l'), type: 'line', x1: round1(s.x1 + nx), y1: round1(s.y1 + ny), x2: round1(s.x2 + nx), y2: round1(s.y2 + ny), job: s.job || null };
    }
    return null;
  }

  // ==================== FORMULA BAR 2 CỘT X/Y CHO ĐỐI TƯỢNG ĐANG CHỌN ====================
  function parseFormulaMap(s) {
    var map = {};
    if (!s || !s.formula) return map;
    var clauses = String(s.formula).split(';');
    for (var i = 0; i < clauses.length; i++) {
      var cl = clauses[i];
      var eq = cl.indexOf('=');
      if (eq <= 0) continue;
      var k = cl.slice(0, eq).trim().toLowerCase();
      var expr = cl.slice(eq + 1).trim();
      if (k && expr !== '') map[k] = expr;
    }
    return map;
  }

  function getShapeFormulaKeysOrder(s) {
    if (!s) return [];
    if (s.type === 'rect') return ['x', 'y', 'w', 'h'];
    if (s.type === 'line') return ['x1', 'y1', 'x2', 'y2'];
    if (s.type === 'arc') return ['x1', 'y1', 'x2', 'y2', 'bulge'];
    if (s.type === 'circle') return ['cx', 'cy', 'r'];
    if (s.type === 'point') return ['x', 'y'];
    return [];
  }

  function rebuildShapeFormulaFromMap(s, fmap) {
    if (!s) return;
    var order = getShapeFormulaKeysOrder(s);
    var used = {};
    var parts = [];
    var i, k;
    for (i = 0; i < order.length; i++) {
      k = order[i];
      if (hasKey(fmap, k) && String(fmap[k]).trim() !== '') {
        parts.push(k + '=' + String(fmap[k]).trim());
        used[k] = true;
      }
    }
    var extraKeys = Object.keys(fmap);
    for (i = 0; i < extraKeys.length; i++) {
      k = extraKeys[i];
      if (!used[k] && hasKey(fmap, k) && String(fmap[k]).trim() !== '') {
        parts.push(k + '=' + String(fmap[k]).trim());
      }
    }
    if (parts.length) s.formula = parts.join('; ');
    else delete s.formula;
  }

  function cleanShapeFormulaKeys(s, keys) {
    if (!s || !s.formula || !keys || !keys.length) return;
    var fmap = parseFormulaMap(s);
    var changed = false;
    for (var i = 0; i < keys.length; i++) {
      if (hasKey(fmap, keys[i])) {
        delete fmap[keys[i]];
        changed = true;
      }
    }
    if (changed) rebuildShapeFormulaFromMap(s, fmap);
  }

  function isFxyInputVisible(inp) {
    var cur = inp;
    while (cur && cur.id !== 'lineFormulaBar') {
      if (cur.style && cur.style.display === 'none') return false;
      cur = cur.parentNode;
    }
    return !!cur && cur.style.display !== 'none';
  }

  function updateSingleEvalBadge(inputEl, evalEl) {
    if (!inputEl || !evalEl) return;
    var raw = String(inputEl.value).trim();
    if (!raw) {
      evalEl.textContent = '';
      evalEl.classList.remove('is-err');
      evalEl.title = '';
      return;
    }
    try {
      var val = round1(evaluateFormula(raw, getVariablesMap()));
      evalEl.textContent = '= ' + val;
      evalEl.classList.remove('is-err');
      evalEl.title = 'Giá trị hiện tại: ' + val + ' mm';
    } catch (_e) {
      evalEl.textContent = 'Lỗi';
      evalEl.classList.add('is-err');
      evalEl.title = 'Công thức không hợp lệ';
    }
  }

  function updateAllFxyEvalBadges() {
    var bar = document.getElementById('lineFormulaBar');
    if (!bar || bar.style.display === 'none') return;
    bar.querySelectorAll('.fxy-input').forEach(function (inp) {
      if (!isFxyInputVisible(inp)) return;
      var evalEl = inp.parentNode ? inp.parentNode.querySelector('.fxy-eval') : null;
      updateSingleEvalBadge(inp, evalEl);
    });
  }

  function getShapeFieldStr(s, fmap, key) {
    if (hasKey(fmap, key)) return fmap[key];
    return (s[key] !== undefined && s[key] !== null) ? String(s[key]) : '0';
  }

  function setFxySlot(fieldEl, lblEl, inputEl, evalEl, key, axisTxt, placeholderTxt, s, fmap) {
    if (fieldEl) fieldEl.style.display = '';
    if (lblEl) lblEl.textContent = axisTxt;
    if (inputEl) {
      inputEl.setAttribute('data-fxy-key', key);
      inputEl.placeholder = placeholderTxt;
      inputEl.value = getShapeFieldStr(s, fmap, key);
    }
    updateSingleEvalBadge(inputEl, evalEl);
  }

  function syncFormulaBarForSelection() {
    var bar = document.getElementById('lineFormulaBar');
    if (!bar) return;
    if (state.selectedIds.length !== 1) {
      state.selectedVertex = null;
      lastFocusedFxyInput = null;
      bar.style.display = 'none';
      return;
    }
    var s = state.shapes.find(function (item) { return item.id === state.selectedIds[0]; });
    if (!s) {
      state.selectedVertex = null;
      lastFocusedFxyInput = null;
      bar.style.display = 'none';
      return;
    }

    var badge = document.getElementById('formulaTargetName');
    var btnAllSeg = document.getElementById('btnFormulaAllSeg');
    var col1 = document.getElementById('fxyCol1');
    var col1Title = document.getElementById('fxyCol1Title');
    var fieldX1 = document.getElementById('fxyFieldX1');
    var lblX1 = document.getElementById('fxyLblX1');
    var inputX1 = document.getElementById('fxyInputX1');
    var evalX1 = document.getElementById('fxyEvalX1');
    var fieldY1 = document.getElementById('fxyFieldY1');
    var lblY1 = document.getElementById('fxyLblY1');
    var inputY1 = document.getElementById('fxyInputY1');
    var evalY1 = document.getElementById('fxyEvalY1');
    var col2 = document.getElementById('fxyCol2');
    var col2Title = document.getElementById('fxyCol2Title');
    var fieldX2 = document.getElementById('fxyFieldX2');
    var lblX2 = document.getElementById('fxyLblX2');
    var inputX2 = document.getElementById('fxyInputX2');
    var evalX2 = document.getElementById('fxyEvalX2');
    var fieldY2 = document.getElementById('fxyFieldY2');
    var lblY2 = document.getElementById('fxyLblY2');
    var inputY2 = document.getElementById('fxyInputY2');
    var evalY2 = document.getElementById('fxyEvalY2');
    var colBulge = document.getElementById('fxyColBulge');
    var inputBulge = document.getElementById('fxyInputBulge');
    var evalBulge = document.getElementById('fxyEvalBulge');

    if (state.selectedVertex && (state.selectedVertex.id !== s.id || (s.type !== 'line' && s.type !== 'arc'))) {
      state.selectedVertex = null;
    }

    var fmap = parseFormulaMap(s);
    bar.style.display = 'flex';
    if (col1) col1.style.display = '';

    if (s.type === 'point') {
      if (badge) badge.textContent = 'ĐIỂM';
      if (btnAllSeg) btnAllSeg.style.display = 'none';
      if (col1Title) col1Title.textContent = 'Tọa độ Điểm (X, Y)';
      setFxySlot(fieldX1, lblX1, inputX1, evalX1, 'x', 'X', 'Công thức X', s, fmap);
      setFxySlot(fieldY1, lblY1, inputY1, evalY1, 'y', 'Y', 'Công thức Y', s, fmap);
      if (col2) col2.style.display = 'none';
      if (colBulge) colBulge.style.display = 'none';
    } else if ((s.type === 'line' || s.type === 'arc') && state.selectedVertex && state.selectedVertex.id === s.id) {
      var ptIdx = state.selectedVertex.pt === 2 ? 2 : 1;
      if (badge) badge.textContent = 'ĐIỂM ' + ptIdx;
      if (btnAllSeg) btnAllSeg.style.display = '';
      if (col1Title) col1Title.textContent = 'Tọa độ Điểm đang chọn (X, Y)';
      setFxySlot(fieldX1, lblX1, inputX1, evalX1, ptIdx === 1 ? 'x1' : 'x2', 'X', 'Công thức X', s, fmap);
      setFxySlot(fieldY1, lblY1, inputY1, evalY1, ptIdx === 1 ? 'y1' : 'y2', 'Y', 'Công thức Y', s, fmap);
      if (col2) col2.style.display = 'none';
      if (colBulge) colBulge.style.display = 'none';
    } else if (s.type === 'line' || s.type === 'arc') {
      if (badge) badge.textContent = s.type === 'arc' ? 'CUNG' : 'LINE';
      if (btnAllSeg) btnAllSeg.style.display = 'none';
      var isHoriz = Math.abs(s.x1 - s.x2) >= 0.5;
      var swapLR = isHoriz ? (s.x1 > s.x2) : (s.y1 > s.y2);
      var leftKeys = swapLR ? ['x2', 'y2'] : ['x1', 'y1'];
      var rightKeys = swapLR ? ['x1', 'y1'] : ['x2', 'y2'];
      if (col1Title) col1Title.textContent = isHoriz ? 'Điểm Trái (X, Y)' : 'Điểm Dưới (X, Y)';
      setFxySlot(fieldX1, lblX1, inputX1, evalX1, leftKeys[0], 'X', 'Công thức X', s, fmap);
      setFxySlot(fieldY1, lblY1, inputY1, evalY1, leftKeys[1], 'Y', 'Công thức Y', s, fmap);
      if (col2) col2.style.display = '';
      if (col2Title) col2Title.textContent = isHoriz ? 'Điểm Phải (X, Y)' : 'Điểm Trên (X, Y)';
      setFxySlot(fieldX2, lblX2, inputX2, evalX2, rightKeys[0], 'X', 'Công thức X', s, fmap);
      setFxySlot(fieldY2, lblY2, inputY2, evalY2, rightKeys[1], 'Y', 'Công thức Y', s, fmap);
      if (s.type === 'arc') {
        if (colBulge) colBulge.style.display = '';
        if (inputBulge) {
          inputBulge.setAttribute('data-fxy-key', 'bulge');
          inputBulge.value = getShapeFieldStr(s, fmap, 'bulge');
        }
        updateSingleEvalBadge(inputBulge, evalBulge);
      } else if (colBulge) {
        colBulge.style.display = 'none';
      }
    } else if (s.type === 'rect') {
      if (badge) badge.textContent = 'HÌNH CN';
      if (btnAllSeg) btnAllSeg.style.display = 'none';
      if (col1Title) col1Title.textContent = 'Gốc Trái-Dưới (X, Y)';
      setFxySlot(fieldX1, lblX1, inputX1, evalX1, 'x', 'X', 'Công thức X', s, fmap);
      setFxySlot(fieldY1, lblY1, inputY1, evalY1, 'y', 'Y', 'Công thức Y', s, fmap);
      if (col2) col2.style.display = '';
      if (col2Title) col2Title.textContent = 'Kích thước (Rộng, Cao)';
      setFxySlot(fieldX2, lblX2, inputX2, evalX2, 'w', 'W', 'Công thức W', s, fmap);
      setFxySlot(fieldY2, lblY2, inputY2, evalY2, 'h', 'H', 'Công thức H', s, fmap);
      if (colBulge) colBulge.style.display = 'none';
    } else if (s.type === 'circle') {
      if (badge) badge.textContent = 'TRÒN';
      if (btnAllSeg) btnAllSeg.style.display = 'none';
      if (col1Title) col1Title.textContent = 'Tâm (X, Y)';
      setFxySlot(fieldX1, lblX1, inputX1, evalX1, 'cx', 'X', 'Công thức X', s, fmap);
      setFxySlot(fieldY1, lblY1, inputY1, evalY1, 'cy', 'Y', 'Công thức Y', s, fmap);
      if (col2) col2.style.display = '';
      if (col2Title) col2Title.textContent = 'Bán kính';
      setFxySlot(fieldX2, lblX2, inputX2, evalX2, 'r', 'R', 'Công thức R', s, fmap);
      if (fieldY2) fieldY2.style.display = 'none';
      if (colBulge) colBulge.style.display = 'none';
    } else {
      bar.style.display = 'none';
      return;
    }

    if (lastFocusedFxyInput && !isFxyInputVisible(lastFocusedFxyInput)) {
      lastFocusedFxyInput = null;
    }
  }

  function applyFormulaFromBar() {
    if (state.selectedIds.length !== 1) return;
    var s = state.shapes.find(function (item) { return item.id === state.selectedIds[0]; });
    var bar = document.getElementById('lineFormulaBar');
    if (!s || !bar || bar.style.display === 'none') return;

    var vars = getVariablesMap();
    var fmap = parseFormulaMap(s);
    var inputs = bar.querySelectorAll('.fxy-input');
    for (var i = 0; i < inputs.length; i++) {
      var inp = inputs[i];
      if (!isFxyInputVisible(inp)) continue;
      var k = String(inp.getAttribute('data-fxy-key') || '').trim().toLowerCase();
      if (!k) continue;
      var raw = String(inp.value).trim();
      if (raw === '') {
        delete fmap[k];
      } else {
        try {
          evaluateFormula(raw, vars);
        } catch (_err) {
          showToast('Công thức ô ' + k.toUpperCase() + ' chưa hợp lệ.', true);
          inp.focus();
          return;
        }
        fmap[k] = raw;
      }
    }

    pushUndo();
    rebuildShapeFormulaFromMap(s, fmap);
    applyFormulasToShapes();
    syncFormulaBarForSelection();
    updateTemplateThumb();
    requestDraw();
    showToast('Đã áp dụng công thức cho ' + s.type.toUpperCase());
  }

  var btnFormulaApply = document.getElementById('btnFormulaApply');
  if (btnFormulaApply) btnFormulaApply.addEventListener('click', applyFormulaFromBar);

  var btnFormulaClose = document.getElementById('btnFormulaClose');
  if (btnFormulaClose) {
    btnFormulaClose.addEventListener('click', function () {
      var bar = document.getElementById('lineFormulaBar');
      if (bar) bar.style.display = 'none';
    });
  }

  var btnFormulaAllSeg = document.getElementById('btnFormulaAllSeg');
  if (btnFormulaAllSeg) {
    btnFormulaAllSeg.addEventListener('click', function () {
      state.selectedVertex = null;
      syncFormulaBarForSelection();
      requestDraw();
    });
  }

  document.querySelectorAll('#lineFormulaBar .fxy-input').forEach(function (inp) {
    inp.addEventListener('input', function () {
      var evalEl = inp.parentNode ? inp.parentNode.querySelector('.fxy-eval') : null;
      updateSingleEvalBadge(inp, evalEl);
    });
    inp.addEventListener('keydown', function (e) {
      if (e.key === 'Enter') {
        e.preventDefault();
        applyFormulaFromBar();
      }
    });
    inp.addEventListener('focus', function () {
      lastFocusedFxyInput = inp;
    });
  });

  // ==================== TOOL SWITCHING & CANVAS EVENTS ====================
  function setTool(toolName) {
    state.tool = toolName;
    state.draw = null;
    state.marquee = null;
    state.selectPress = null;
    state.drag = null;
    state.moveState = null;
    state.selectedVertex = null;
    document.querySelectorAll('.tool-btn[data-tool]').forEach(function (btn) {
      btn.classList.toggle('active', btn.getAttribute('data-tool') === toolName);
    });
    var guide = document.getElementById('toolGuideText');
    if (guide && hasKey(TOOL_GUIDES, toolName)) guide.innerHTML = TOOL_GUIDES[toolName];
    canvas.style.cursor = toolName === 'select' ? 'default' : 'crosshair';
    syncFormulaBarForSelection();
    requestDraw();
  }

  canvas.addEventListener('mousedown', function (e) {
    if (document.activeElement && document.activeElement !== document.body && typeof document.activeElement.blur === 'function') {
      document.activeElement.blur();
    }
    var rect = canvas.getBoundingClientRect();
    var sx = e.clientX - rect.left;
    var sy = e.clientY - rect.top;

    if (e.button === 1 || e.button === 2 || (e.button === 0 && e.altKey)) {
      state.pan = { sx: sx, sy: sy, ox: state.view.offsetX, oy: state.view.offsetY };
      return;
    }
    if (e.button !== 0 || sx < RULER_LEFT || sy < RULER_TOP) return;

    var anchor = state.draw && state.draw.p1 ? state.draw.p1 : null;
    var pt = findSnap(sx, sy, anchor);

    if (state.tool === 'select') {
      // Khóa nắm kéo di chuyển chi tiết trong chế độ Select: chỉ lưu nhấn chuột để click chọn hoặc quét marquee
      state.drag = null;
      state.selectPress = { startX: sx, startY: sy, pt: pt, shiftKey: !!e.shiftKey };
      return;
    }

    if (state.tool === 'point') {
      pushUndo();
      state.shapes.push({ id: nextId('pt'), type: 'point', x: pt.x, y: pt.y, job: null });
      updateTemplateThumb();
      requestDraw();
      return;
    }

    if (state.tool === 'move') {
      if (!state.selectedIds.length) {
        var mh = hitTestShape(pt.x, pt.y);
        if (mh) state.selectedIds = getGroupShapeIdsForShape(mh, computeAssignedContourGroups(state.shapes));
      }
      if (!state.selectedIds.length) {
        showToast('Chọn nét/hình trước khi Move (M).', true);
        return;
      }
      if (!state.moveState) {
        state.moveState = { basePt: pt, copy: (e.ctrlKey || e.metaKey) };
        showToast(state.moveState.copy ? 'Move+Copy: Click điểm đích...' : 'Move: Click điểm đích...');
      } else {
        var dx = pt.x - state.moveState.basePt.x;
        var dy = pt.y - state.moveState.basePt.y;
        pushUndo();
        if (state.moveState.copy) {
          var newIds = [];
          state.shapes.slice().forEach(function (orig) {
            if (state.selectedIds.indexOf(orig.id) !== -1) {
              var cp = cloneData(orig);
              cp.id = nextId(cp.type.charAt(0));
              delete cp.formula;
              delete cp.groupId;
              moveShape(cp, dx, dy);
              state.shapes.push(cp);
              newIds.push(cp.id);
            }
          });
          state.selectedIds = newIds;
        } else {
          state.shapes.forEach(function (orig) {
            if (state.selectedIds.indexOf(orig.id) !== -1) {
              moveShape(orig, dx, dy);
              if (orig.type === 'line' || orig.type === 'arc') cleanShapeFormulaKeys(orig, ['x1', 'y1', 'x2', 'y2']);
              else if (orig.type === 'rect' || orig.type === 'point') cleanShapeFormulaKeys(orig, ['x', 'y']);
              else if (orig.type === 'circle') cleanShapeFormulaKeys(orig, ['cx', 'cy']);
            }
          });
        }
        state.moveState = null;
        stampContourGroupIds();
        updateTemplateThumb();
        updateSelectionUI();
        syncFormulaBarForSelection();
        requestDraw();
      }
      return;
    }

    if (state.tool === 'offset') {
      var target = state.selectedIds.length ? state.shapes.find(function (x) { return state.selectedIds.indexOf(x.id) !== -1; }) : hitTestShape(pt.x, pt.y);
      if (!target) {
        showToast('Click chọn Line/Chữ nhật/Tròn để Offset (F).', true);
        return;
      }
      state.selectedIds = [target.id];
      var distVal = parseFloat(vcbInput.value.trim());
      var offsetDist = Number.isFinite(distVal) && distVal > 0 ? distVal : 20;
      var inward = true;
      if (target.type === 'rect') {
        inward = (pt.x >= target.x && pt.x <= target.x + target.w && pt.y >= target.y && pt.y <= target.y + target.h);
      } else if (target.type === 'circle') {
        inward = Math.hypot(pt.x - target.cx, pt.y - target.cy) <= target.r;
      }
      var res = applyOffsetToShape(target, offsetDist, inward);
      if (res) {
        pushUndo();
        state.shapes.push(res);
        state.selectedIds = [res.id];
        updateTemplateThumb();
        updateSelectionUI();
        requestDraw();
        showToast('Đã Offset ' + (inward ? 'vào trong ' : 'ra ngoài ') + offsetDist + ' mm');
      } else {
        showToast('Khoảng cách Offset quá lớn.', true);
      }
      return;
    }

    if (state.tool === 'tape') {
      if (!state.draw) {
        var w = numOr(state.params.width, 906);
        var h = numOr(state.params.height, 2150);
        var tol = 8 / state.view.scale;
        if (Math.abs(pt.y) <= tol || Math.abs(pt.y - h) <= tol) {
          state.draw = { tool: 'tape', axisGuide: 'h', originVal: Math.abs(pt.y) <= tol ? 0 : h, cur: pt };
        } else if (Math.abs(pt.x) <= tol || Math.abs(pt.x - w) <= tol) {
          state.draw = { tool: 'tape', axisGuide: 'v', originVal: Math.abs(pt.x) <= tol ? 0 : w, cur: pt };
        } else {
          state.draw = { tool: 'tape', p1: pt, cur: pt };
        }
      } else {
        pushUndo();
        if (state.draw.axisGuide === 'h') {
          var pH = round1(numOr(pt.y, 0));
          state.guides.push({ id: nextId('g'), kind: 'hline', name: nextGuideName('hline'), formula: String(pH === 0 ? 0 : pH), pos: pH === 0 ? 0 : pH, hidden: false });
        } else if (state.draw.axisGuide === 'v') {
          var pV = round1(numOr(pt.x, 0));
          state.guides.push({ id: nextId('g'), kind: 'vline', name: nextGuideName('vline'), formula: String(pV === 0 ? 0 : pV), pos: pV === 0 ? 0 : pV, hidden: false });
        } else if (state.draw.p1) {
          state.guides.push({ id: nextId('g'), kind: 'measure', name: nextGuideName('measure'), x1: state.draw.p1.x, y1: state.draw.p1.y, x2: pt.x, y2: pt.y, hidden: false });
        }
        state.draw = null;
        state.showGuides = true;
        renderGuidesUI();
        updateAccordionSummaries();
        updateTemplateThumb();
        requestDraw();
      }
      return;
    }

    if (state.tool === 'line') {
      if (!state.draw) {
        state.draw = { tool: 'line', p1: pt, cur: pt };
      } else if (Math.hypot(pt.x - state.draw.p1.x, pt.y - state.draw.p1.y) > 0.2) {
        pushUndo();
        var shL = { id: nextId('l'), type: 'line', x1: state.draw.p1.x, y1: state.draw.p1.y, x2: pt.x, y2: pt.y, job: null };
        state.shapes.push(shL);
        autoParametrizeShape(shL);
        state.draw = { tool: 'line', p1: pt, cur: pt };
        renderActiveJobsPanel();
        updateTemplateThumb();
        requestDraw();
      }
      return;
    }

    if (state.tool === 'rect') {
      if (!state.draw) {
        state.draw = { tool: 'rect', p1: pt, cur: pt };
      } else {
        var rw = Math.abs(pt.x - state.draw.p1.x);
        var rh = Math.abs(pt.y - state.draw.p1.y);
        if (rw > 0.5 && rh > 0.5) {
          pushUndo();
          var shR = { id: nextId('r'), type: 'rect', x: round1(Math.min(state.draw.p1.x, pt.x)), y: round1(Math.min(state.draw.p1.y, pt.y)), w: round1(rw), h: round1(rh), job: null };
          state.shapes.push(shR);
          autoParametrizeShape(shR);
          renderActiveJobsPanel();
          updateTemplateThumb();
        }
        state.draw = null;
        requestDraw();
      }
      return;
    }

    if (state.tool === 'circle') {
      if (!state.draw) {
        state.draw = { tool: 'circle', p1: pt, cur: pt };
      } else {
        var r = Math.hypot(pt.x - state.draw.p1.x, pt.y - state.draw.p1.y);
        if (r > 0.5) {
          pushUndo();
          var shC = { id: nextId('c'), type: 'circle', cx: dOr(state.draw.p1.x), cy: dOr(state.draw.p1.y), r: round1(r), job: null };
          state.shapes.push(shC);
          autoParametrizeShape(shC);
          renderActiveJobsPanel();
          updateTemplateThumb();
        }
        state.draw = null;
        requestDraw();
      }
      return;
    }

    if (state.tool === 'arc') {
      if (!state.draw) {
        state.draw = { tool: 'arc', step: 1, p1: pt, cur: pt };
      } else if (state.draw.step === 1 && Math.hypot(pt.x - state.draw.p1.x, pt.y - state.draw.p1.y) > 0.5) {
        state.draw.step = 2; state.draw.p2 = pt; state.draw.cur = pt;
        requestDraw();
      } else if (state.draw.step === 2) {
        pushUndo();
        var shA = { id: nextId('a'), type: 'arc', x1: state.draw.p1.x, y1: state.draw.p1.y, x2: state.draw.p2.x, y2: state.draw.p2.y, bulge: round1(calcBulge(state.draw.p1, state.draw.p2, pt)), job: null };
        state.shapes.push(shA);
        autoParametrizeShape(shA);
        state.draw = null;
        renderActiveJobsPanel();
        updateTemplateThumb();
        requestDraw();
      }
    }
  });

  function dOr(v) { return round1(v); }

  canvas.addEventListener('mousemove', function (e) {
    var rect = canvas.getBoundingClientRect();
    var sx = e.clientX - rect.left;
    var sy = e.clientY - rect.top;

    if (state.pan) {
      state.view.offsetX = state.pan.ox + (sx - state.pan.sx);
      state.view.offsetY = state.pan.oy - (sy - state.pan.sy);
      requestDraw();
      return;
    }

    if (state.marquee && state.marquee.active) {
      state.marquee.curX = sx;
      state.marquee.curY = sy;
      requestDraw();
      return;
    }

    if (state.tool === 'select' && state.selectPress && !(state.marquee && state.marquee.active)) {
      if (Math.hypot(sx - state.selectPress.startX, sy - state.selectPress.startY) > 4) {
        state.marquee = {
          active: true,
          startX: state.selectPress.startX,
          startY: state.selectPress.startY,
          curX: sx,
          curY: sy,
          additive: !!state.selectPress.shiftKey
        };
        state.selectPress = null;
        requestDraw();
        return;
      }
    }

    var anchor = state.draw && state.draw.p1 ? state.draw.p1 : null;
    var pt = findSnap(sx, sy, anchor);
    state.hoverSnap = pt;
    document.getElementById('coordReadout').textContent = 'X: ' + pt.x + ' | Y: ' + pt.y + ' mm';

    if (state.draw) state.draw.cur = pt;
    requestDraw();
  });

  window.addEventListener('mouseup', function () {
    state.pan = null;
    if (state.marquee && state.marquee.active) {
      applyDirectionalMarqueeSelection(state.marquee.startX, state.marquee.startY, state.marquee.curX, state.marquee.curY, state.marquee.additive);
      state.marquee = null;
      state.selectPress = null;
      requestDraw();
    } else if (state.tool === 'select' && state.selectPress) {
      var press = state.selectPress;
      state.selectPress = null;
      var groupInfo = computeAssignedContourGroups(state.shapes);
      if (!press.shiftKey) {
        var vHit = hitTestVertex(press.pt.x, press.pt.y);
        if (vHit && (vHit.pt === 1 || vHit.pt === 2)) {
          if (vHit.shape.job && JOB_META[vHit.shape.job]) {
            state.selectedVertex = null;
            state.selectedIds = getGroupShapeIdsForShape(vHit.shape, groupInfo);
          } else {
            state.selectedIds = [vHit.shape.id];
            state.selectedVertex = { id: vHit.shape.id, pt: vHit.pt };
          }
        } else {
          var hit = (vHit && vHit.pt === 0) ? vHit.shape : hitTestShape(press.pt.x, press.pt.y);
          state.selectedVertex = null;
          if (hit) {
            state.selectedIds = getGroupShapeIdsForShape(hit, groupInfo);
          } else {
            state.selectedIds = [];
          }
        }
      } else {
        state.selectedVertex = null;
        var hitShift = hitTestShape(press.pt.x, press.pt.y);
        if (hitShift) {
          var grpIds = getGroupShapeIdsForShape(hitShift, groupInfo);
          var allIn = grpIds.length > 0 && grpIds.every(function (id) {
            return state.selectedIds.indexOf(id) !== -1;
          });
          if (allIn) {
            state.selectedIds = state.selectedIds.filter(function (id) {
              return grpIds.indexOf(id) === -1;
            });
          } else {
            grpIds.forEach(function (id) {
              if (state.selectedIds.indexOf(id) === -1) state.selectedIds.push(id);
            });
          }
        }
      }
      updateSelectionUI();
      syncFormulaBarForSelection();
      requestDraw();
    }
    state.selectPress = null;
    state.drag = null;
  });

  canvas.addEventListener('dblclick', function (e) {
    if (state.tool !== 'select') return;
    var rect = canvas.getBoundingClientRect();
    var sx = e.clientX - rect.left;
    var sy = e.clientY - rect.top;
    if (sx < RULER_LEFT || sy < RULER_TOP) return;
    var pt = findSnap(sx, sy, null);
    var hit = hitTestShape(pt.x, pt.y);
    if (!hit) return;
    var groupInfo = computeAssignedContourGroups(state.shapes);
    var grp = groupInfo.byShapeId[hit.id];
    if (grp && grp.shapes.length >= 2) {
      state.selectedVertex = null;
      state.selectedIds = [hit.id];
      updateSelectionUI();
      syncFormulaBarForSelection();
      requestDraw();
      showToast('Đang chọn lẻ 1 nét trong nhóm để chỉnh sửa.');
    }
  });

  canvas.addEventListener('contextmenu', function (e) { e.preventDefault(); });

  canvas.addEventListener('wheel', function (e) {
    e.preventDefault();
    var rect = canvas.getBoundingClientRect();
    var sx = e.clientX - rect.left;
    var sy = e.clientY - rect.top;
    var before = screenToWorld(sx, sy);
    var factor = e.deltaY < 0 ? 1.12 : 0.89;
    state.view.scale = Math.max(0.05, Math.min(5.0, state.view.scale * factor));
    var h = canvas.clientHeight || 400;
    state.view.offsetX = sx - before.x * state.view.scale;
    state.view.offsetY = (h - sy) - before.y * state.view.scale;
    updatePreviewStatusBadge();
    requestDraw();
  }, { passive: false });

  // VCB Input hỗ trợ cả công thức biến (VD: cv, w/2)
  vcbInput.addEventListener('keydown', function (e) {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    var raw = vcbInput.value.trim();
    if (!raw || !state.draw) return;

    var vars = getVariablesMap();
    var parts = raw.split(';').join(',').split(',').map(function (tok) {
      try { return evaluateFormula(tok, vars); } catch (_err) { return parseFloat(tok); }
    });

    var d = state.draw;
    if (d.tool === 'tape' && Number.isFinite(parts[0])) {
      pushUndo();
      if (d.axisGuide === 'h') {
        var dirY = (d.cur && d.cur.y >= d.originVal) ? 1 : -1;
        var posH = round1(d.originVal + dirY * parts[0]);
        if (posH === 0) posH = 0;
        state.guides.push({ id: nextId('g'), kind: 'hline', name: nextGuideName('hline'), formula: String(posH), pos: posH, hidden: false });
      } else if (d.axisGuide === 'v') {
        var dirX = (d.cur && d.cur.x >= d.originVal) ? 1 : -1;
        var posV = round1(d.originVal + dirX * parts[0]);
        if (posV === 0) posV = 0;
        state.guides.push({ id: nextId('g'), kind: 'vline', name: nextGuideName('vline'), formula: String(posV), pos: posV, hidden: false });
      } else if (d.p1 && d.cur) {
        var ang = Math.atan2(d.cur.y - d.p1.y, d.cur.x - d.p1.x);
        state.guides.push({ id: nextId('g'), kind: 'measure', name: nextGuideName('measure'), x1: d.p1.x, y1: d.p1.y, x2: round1(d.p1.x + Math.cos(ang) * parts[0]), y2: round1(d.p1.y + Math.sin(ang) * parts[0]), hidden: false });
      }
      state.draw = null;
      state.showGuides = true;
      vcbInput.value = '';
      renderGuidesUI();
      updateAccordionSummaries();
      updateTemplateThumb();
      requestDraw();
    } else if (d.tool === 'line' && d.p1 && d.cur && Number.isFinite(parts[0]) && parts[0] > 0) {
      var angL = Math.atan2(d.cur.y - d.p1.y, d.cur.x - d.p1.x);
      var nx = round1(d.p1.x + Math.cos(angL) * parts[0]);
      var ny = round1(d.p1.y + Math.sin(angL) * parts[0]);
      pushUndo();
      state.shapes.push({ id: nextId('l'), type: 'line', x1: d.p1.x, y1: d.p1.y, x2: nx, y2: ny, job: null });
      state.draw = { tool: 'line', p1: { x: nx, y: ny }, cur: { x: nx, y: ny } };
      vcbInput.value = ''; updateTemplateThumb(); requestDraw();
    } else if (d.tool === 'rect' && d.p1 && Number.isFinite(parts[0]) && Number.isFinite(parts[1])) {
      var sxSign = (d.cur && d.cur.x < d.p1.x) ? -1 : 1;
      var sySign = (d.cur && d.cur.y < d.p1.y) ? -1 : 1;
      var rw = Math.abs(parts[0]);
      var rh = Math.abs(parts[1]);
      pushUndo();
      state.shapes.push({ id: nextId('r'), type: 'rect', x: round1(sxSign > 0 ? d.p1.x : d.p1.x - rw), y: round1(sySign > 0 ? d.p1.y : d.p1.y - rh), w: round1(rw), h: round1(rh), job: null });
      state.draw = null; vcbInput.value = ''; updateTemplateThumb(); requestDraw();
    } else if (d.tool === 'circle' && d.p1 && Number.isFinite(parts[0]) && parts[0] > 0) {
      pushUndo();
      state.shapes.push({ id: nextId('c'), type: 'circle', cx: d.p1.x, cy: d.p1.y, r: round1(parts[0]), job: null });
      state.draw = null; vcbInput.value = ''; updateTemplateThumb(); requestDraw();
    } else if (d.tool === 'arc' && d.step === 2 && d.p1 && d.p2 && Number.isFinite(parts[0])) {
      var curB = calcBulge(d.p1, d.p2, d.cur || d.p2);
      pushUndo();
      state.shapes.push({ id: nextId('a'), type: 'arc', x1: d.p1.x, y1: d.p1.y, x2: d.p2.x, y2: d.p2.y, bulge: round1((curB < 0 ? -1 : 1) * Math.abs(parts[0])), job: null });
      state.draw = null; vcbInput.value = ''; updateTemplateThumb(); requestDraw();
    }
  });

  document.addEventListener('keydown', function (e) {
    if (isJobAssignModalOpen()) {
      if (e.key === 'Escape') {
        e.preventDefault();
        closeJobAssignModal();
        return;
      }
      if (e.key === 'Enter' || e.keyCode === 13) {
        var modalTargetId = e.target && e.target.id;
        if (modalTargetId === 'btnModalCancel' || modalTargetId === 'btnModalClose' || modalTargetId === 'btnModalUnassign') return;
        e.preventDefault();
        applyJobFromModal();
      }
      return;
    }

    var tag = (e.target && e.target.tagName || '').toLowerCase();
    var isInput = (tag === 'input' || tag === 'select' || tag === 'textarea');

    if (e.key === 'Escape') {
      state.draw = null;
      state.marquee = null;
      state.moveState = null;
      requestDraw();
      return;
    }
    if (isInput) return;

    if ((e.key === 'Enter' || e.keyCode === 13) && !state.draw) {
      e.preventDefault();
      openJobAssignModal();
      return;
    }

    if (e.code === 'Space' || e.key === ' ') {
      e.preventDefault();
      setTool('select');
      return;
    }
    if (e.ctrlKey && e.key.toLowerCase() === 'z') { e.preventDefault(); doUndo(); return; }
    if (e.ctrlKey && e.key.toLowerCase() === 'y') { e.preventDefault(); doRedo(); return; }
    if (e.key === 'Delete' || e.key === 'Backspace') { deleteSelectedShapes(); return; }

    var k = e.key.toLowerCase();
    if (k === 'l') setTool('line');
    else if (k === 'r') setTool('rect');
    else if (k === 'c') setTool('circle');
    else if (k === 'a') setTool('arc');
    else if (k === 'p') setTool('point');
    else if (k === 'm') setTool('move');
    else if (k === 't') setTool('tape');
    else if (k === 'f') setTool('offset');
    else if (k === 'z') fitView();
  });

  function deleteSelectedShapes() {
    if (!state.selectedIds.length) return;
    pushUndo();
    state.shapes = state.shapes.filter(function (s) { return state.selectedIds.indexOf(s.id) === -1; });
    state.selectedIds = [];
    state.selectedVertex = null;
    updateSelectionUI();
    renderActiveJobsPanel();
    syncFormulaBarForSelection();
    updateTemplateThumb();
    requestDraw();
  }

  // ==================== ĐẢO MẶT HOA VĂN & GHIM CẠNH KHÓA (X=0) ====================
  function stripOuterParens(expr) {
    var s = String(expr === undefined || expr === null ? '' : expr).trim();
    while (s.length >= 2 && s.charAt(0) === '(' && s.charAt(s.length - 1) === ')') {
      var d = 0;
      var wraps = true;
      for (var i = 0; i < s.length; i++) {
        var c = s.charAt(i);
        if (c === '(') d++;
        else if (c === ')') {
          d--;
          if (d === 0 && i < s.length - 1) {
            wraps = false;
            break;
          }
        }
        if (d < 0) {
          wraps = false;
          break;
        }
      }
      if (!wraps || d !== 0) break;
      s = s.slice(1, -1).trim();
    }
    return s;
  }

  function splitTopLevelAddTerms(expr) {
    var text = stripOuterParens(expr).replace(/\s+/g, '');
    if (!text || /if\(|[<>=,;]/i.test(text)) return null;

    var terms = [];
    var depth = 0;
    var sign = 1;
    var start = 0;
    if (text.charAt(0) === '+') {
      start = 1;
    } else if (text.charAt(0) === '-') {
      sign = -1;
      start = 1;
    }

    for (var i = start; i < text.length; i++) {
      var ch = text.charAt(i);
      if (ch === '(') {
        depth++;
      } else if (ch === ')') {
        depth--;
        if (depth < 0) return null;
      } else if (depth === 0 && (ch === '+' || ch === '-') && i > start) {
        var prev = text.charAt(i - 1);
        if (prev !== '*' && prev !== '/') {
          var sub = text.slice(start, i);
          if (!sub) return null;
          terms.push({ sign: sign, term: sub });
          sign = ch === '-' ? -1 : 1;
          start = i + 1;
        }
      }
    }
    if (depth !== 0) return null;
    var tail = text.slice(start);
    if (!tail) return null;
    terms.push({ sign: sign, term: tail });
    return terms;
  }

  function parseTermCoeff(term) {
    var t = stripOuterParens(String(term || '').trim());
    var sign = 1;
    while (t.length && (t.charAt(0) === '+' || t.charAt(0) === '-')) {
      if (t.charAt(0) === '-') sign = -sign;
      t = t.slice(1).trim();
    }
    if (/^\d+(?:\.\d+)?$/.test(t)) return { coeff: sign * Number(t), base: '__num__' };
    if (/^w\/2$/i.test(t)) return { coeff: sign * 0.5, base: 'w' };
    var m1 = t.match(/^(\d+(?:\.\d+)?)\*([A-Za-z_][A-Za-z0-9_]*)$/);
    if (m1) return { coeff: sign * Number(m1[1]), base: m1[2] };
    var m2 = t.match(/^([A-Za-z_][A-Za-z0-9_]*)\*(\d+(?:\.\d+)?)$/);
    if (m2) return { coeff: sign * Number(m2[2]), base: m2[1] };
    return { coeff: sign, base: t };
  }

  function simplifySignedTerms(terms) {
    var keyOrder = [];
    var coeffByKey = {};
    var dispByKey = {};
    for (var i = 0; i < terms.length; i++) {
      var item = terms[i];
      if (!item || !item.term) continue;
      var parsed = parseTermCoeff(item.term);
      var base = parsed.base;
      var key = base === '__num__' ? '__num__' : base.toLowerCase();
      var signedC = (item.sign < 0 ? -1 : 1) * parsed.coeff;
      if (!hasKey(coeffByKey, key)) {
        keyOrder.push(key);
        coeffByKey[key] = 0;
        dispByKey[key] = key === 'w' ? 'w' : base;
      }
      coeffByKey[key] += signedC;
    }

    var posKeys = [];
    var negKeys = [];
    for (var j = 0; j < keyOrder.length; j++) {
      var k = keyOrder[j];
      if (Math.abs(coeffByKey[k]) < 1e-9) continue;
      if (coeffByKey[k] > 0) posKeys.push(k);
      else negKeys.push(k);
    }
    posKeys.sort(function (a, b) {
      if (a === 'w') return -1;
      if (b === 'w') return 1;
      return 0;
    });

    function fmtBody(k, absC) {
      var numStr = String(Math.round(absC * 1000) / 1000);
      if (k === '__num__') return numStr;
      if (k === 'w' && Math.abs(absC - 0.5) < 1e-9) return 'w/2';
      if (Math.abs(absC - 1) < 1e-9) return dispByKey[k];
      return numStr + '*' + dispByKey[k];
    }

    if (!posKeys.length && !negKeys.length) return '0';

    var out = '';
    for (var p = 0; p < posKeys.length; p++) {
      var pk = posKeys[p];
      var pBody = fmtBody(pk, coeffByKey[pk]);
      out += (p === 0 ? pBody : ('+' + pBody));
    }
    for (var n = 0; n < negKeys.length; n++) {
      var nk = negKeys[n];
      out += '-' + fmtBody(nk, Math.abs(coeffByKey[nk]));
    }
    return out || '0';
  }

  function mirrorXExpr(expr) {
    if (expr === null || expr === undefined) return '';
    var e = stripOuterParens(String(expr));
    if (!e) return '';
    var mWrapped = e.match(/^w\s*-\s*\((.+)\)$/i);
    if (mWrapped) {
      var inner = mWrapped[1].trim();
      var testUnwrap = splitTopLevelAddTerms(inner);
      if (!testUnwrap && stripOuterParens('(' + inner + ')') === inner) {
        return inner;
      }
    }
    var parsed = splitTopLevelAddTerms(e);
    if (!parsed) return 'w-(' + e + ')';
    var combined = [{ sign: 1, term: 'w' }];
    for (var i = 0; i < parsed.length; i++) {
      combined.push({ sign: -parsed[i].sign, term: parsed[i].term });
    }
    return simplifySignedTerms(combined);
  }

  function mirrorRectXExpr(xExpr, wExpr) {
    if (!xExpr && !wExpr) return '';
    var xStr = stripOuterParens(String(xExpr || '0'));
    var wStr = stripOuterParens(String(wExpr || '0'));
    var xTerms = splitTopLevelAddTerms(xStr);
    var wTerms = splitTopLevelAddTerms(wStr);
    if (xTerms && wTerms) {
      var combined = [{ sign: 1, term: 'w' }];
      var i;
      for (i = 0; i < xTerms.length; i++) combined.push({ sign: -xTerms[i].sign, term: xTerms[i].term });
      for (i = 0; i < wTerms.length; i++) combined.push({ sign: -wTerms[i].sign, term: wTerms[i].term });
      return simplifySignedTerms(combined);
    }
    return 'w-((' + (xStr || '0') + ')+(' + (wStr || '0') + '))';
  }

  function negateFormulaExpr(expr) {
    if (expr === null || expr === undefined) return '';
    var e = stripOuterParens(String(expr));
    if (!e || e === '0' || e === '-0') return '0';
    var parsed = splitTopLevelAddTerms(e);
    if (parsed) {
      var negated = [];
      for (var i = 0; i < parsed.length; i++) {
        negated.push({ sign: -parsed[i].sign, term: parsed[i].term });
      }
      return simplifySignedTerms(negated);
    }
    if (e.charAt(0) === '-') return stripOuterParens(e.slice(1)) || '0';
    return '-(' + e + ')';
  }

  function exprDependsOnW(expr) {
    return /\bw\b/i.test(String(expr || ''));
  }

  function pinLeftExprIfNeeded(expr, coordVal, w) {
    if (Math.abs(coordVal) <= 0.5) return '0';
    if (Math.abs(coordVal - w) <= 0.5) return 'w';
    if (expr && !exprDependsOnW(expr)) return expr;
    var r = round1(coordVal);
    return String(r === 0 ? 0 : r);
  }

  function collectPatternBoundsX(shapesList, w) {
    var minX = Infinity;
    var maxX = -Infinity;
    var found = false;
    (shapesList || []).forEach(function (s) {
      var b = shapeWorldBounds(s);
      if (!b) return;
      // Bỏ qua các nét trải suốt chiều rộng cánh [0..w] vì đối xứng 2 mép
      if (Math.abs(b.minX) <= 0.5 && Math.abs(b.maxX - w) <= 0.5) return;
      found = true;
      if (b.minX < minX) minX = b.minX;
      if (b.maxX > maxX) maxX = b.maxX;
    });
    return found ? { minX: minX, maxX: maxX } : null;
  }

  function flipPatternHorizontal() {
    var w = numOr(state.params.width, 0);
    if (!Number.isFinite(w) || w <= 0) {
      showToast('Chiều rộng cánh (w) phải > 0 để đảo mặt.', true);
      return;
    }
    var hasShapes = Array.isArray(state.shapes) && state.shapes.length > 0;
    var hasGuides = Array.isArray(state.guides) && state.guides.length > 0;
    if (!hasShapes && !hasGuides) {
      showToast('Chưa có nét vẽ hoặc đường gióng để đảo mặt.', true);
      return;
    }

    pushUndo();

    (state.shapes || []).forEach(function (s) {
      if (!s) return;
      var oldX = numOr(s.x, 0);
      var oldRw = numOr(s.w, 0);
      var fmap = s.formula ? parseFormulaMap(s) : null;

      if (s.type === 'line') {
        s.x1 = round1(w - numOr(s.x1, 0)); if (s.x1 === 0) s.x1 = 0;
        s.x2 = round1(w - numOr(s.x2, 0)); if (s.x2 === 0) s.x2 = 0;
        if (fmap) {
          if (hasKey(fmap, 'x1')) fmap.x1 = mirrorXExpr(fmap.x1);
          if (hasKey(fmap, 'x2')) fmap.x2 = mirrorXExpr(fmap.x2);
        }
      } else if (s.type === 'arc') {
        s.x1 = round1(w - numOr(s.x1, 0)); if (s.x1 === 0) s.x1 = 0;
        s.x2 = round1(w - numOr(s.x2, 0)); if (s.x2 === 0) s.x2 = 0;
        var nb = round1(-numOr(s.bulge, 0));
        s.bulge = (nb === 0 ? 0 : nb);
        if (fmap) {
          if (hasKey(fmap, 'x1')) fmap.x1 = mirrorXExpr(fmap.x1);
          if (hasKey(fmap, 'x2')) fmap.x2 = mirrorXExpr(fmap.x2);
          if (hasKey(fmap, 'bulge')) fmap.bulge = negateFormulaExpr(fmap.bulge);
        }
      } else if (s.type === 'rect') {
        var nx = round1(w - (oldX + oldRw));
        s.x = (nx === 0 ? 0 : nx);
        if (fmap && (hasKey(fmap, 'x') || hasKey(fmap, 'w'))) {
          var fx = hasKey(fmap, 'x') ? fmap.x : String(round1(oldX));
          var fw = hasKey(fmap, 'w') ? fmap.w : String(round1(oldRw));
          fmap.x = mirrorRectXExpr(fx, fw);
        }
      } else if (s.type === 'circle') {
        s.cx = round1(w - numOr(s.cx, 0)); if (s.cx === 0) s.cx = 0;
        if (fmap && hasKey(fmap, 'cx')) fmap.cx = mirrorXExpr(fmap.cx);
      } else if (s.type === 'point') {
        s.x = round1(w - numOr(s.x, 0)); if (s.x === 0) s.x = 0;
        if (fmap && hasKey(fmap, 'x')) fmap.x = mirrorXExpr(fmap.x);
      }

      if (fmap) rebuildShapeFormulaFromMap(s, fmap);
    });

    (state.guides || []).forEach(function (g) {
      if (!g) return;
      if (g.kind === 'vline') {
        g.pos = round1(w - numOr(g.pos, 0));
        if (g.pos === 0) g.pos = 0;
        if (g.formula !== undefined && g.formula !== null && String(g.formula).trim() !== '') {
          g.formula = mirrorXExpr(String(g.formula));
        }
      } else if (g.kind === 'measure') {
        g.x1 = round1(w - numOr(g.x1, 0)); if (g.x1 === 0) g.x1 = 0;
        g.x2 = round1(w - numOr(g.x2, 0)); if (g.x2 === 0) g.x2 = 0;
      }
    });

    // Khi hoa văn không đối xứng nằm phía Cạnh Khóa (X=0), ghim cố định tọa độ từ X=0
    // để mỗi khi đổi chiều rộng cánh (w) chỉ tịnh tiến cạnh phải (ngược khóa)
    var patBounds = collectPatternBoundsX(state.shapes, w);
    var pinnedToLock = !!(patBounds && (patBounds.minX + 5 < (w - patBounds.maxX)));
    if (pinnedToLock) {
      (state.shapes || []).forEach(function (s) {
        if (!s || !s.formula) return;
        var fmap = parseFormulaMap(s);
        if (s.type === 'line' || s.type === 'arc') {
          if (hasKey(fmap, 'x1')) fmap.x1 = pinLeftExprIfNeeded(fmap.x1, numOr(s.x1, 0), w);
          if (hasKey(fmap, 'x2')) fmap.x2 = pinLeftExprIfNeeded(fmap.x2, numOr(s.x2, 0), w);
        } else if (s.type === 'circle') {
          if (hasKey(fmap, 'cx')) fmap.cx = pinLeftExprIfNeeded(fmap.cx, numOr(s.cx, 0), w);
        } else if (s.type === 'point') {
          if (hasKey(fmap, 'x')) fmap.x = pinLeftExprIfNeeded(fmap.x, numOr(s.x, 0), w);
        } else if (s.type === 'rect') {
          if (hasKey(fmap, 'x')) fmap.x = pinLeftExprIfNeeded(fmap.x, numOr(s.x, 0), w);
          var rightX = numOr(s.x, 0) + numOr(s.w, 0);
          if (Math.abs(rightX - w) <= 0.5) {
            var leftExpr = hasKey(fmap, 'x') ? fmap.x : String(round1(numOr(s.x, 0)));
            fmap.w = (!leftExpr || leftExpr === '0') ? 'w' : ('w-' + leftExpr);
          } else if (hasKey(fmap, 'w') && exprDependsOnW(fmap.w)) {
            fmap.w = String(round1(numOr(s.w, 0)));
          }
        }
        rebuildShapeFormulaFromMap(s, fmap);
      });

      (state.guides || []).forEach(function (g) {
        if (!g || g.kind !== 'vline') return;
        var gp = numOr(g.pos, 0);
        if (gp > 0.5 && gp < w - 0.5 && g.formula && exprDependsOnW(g.formula)) {
          g.formula = String(round1(gp));
        }
      });
    }

    applyFormulasToShapes();
    applyFormulasToGuides();
    renderVariablesUI();
    renderGuidesUI();
    renderLinesUI();
    renderActiveJobsPanel();
    updateSelectionUI();
    syncFormulaBarForSelection();
    updateTemplateThumb();
    updateAccordionSummaries();
    requestDraw();
    showToast(pinnedToLock ? 'Đã đảo mặt hoa văn (ghim cố định phía Cạnh Khóa).' : 'Đã đảo mặt hoa văn.');
  }

  document.querySelectorAll('.tool-btn[data-tool]').forEach(function (btn) {
    btn.addEventListener('click', function () { setTool(btn.getAttribute('data-tool')); });
  });
  document.getElementById('btnUndo').addEventListener('click', doUndo);
  document.getElementById('btnRedo').addEventListener('click', doRedo);
  document.getElementById('btnFit').addEventListener('click', fitView);
  document.getElementById('btnDeleteShape').addEventListener('click', deleteSelectedShapes);
  document.getElementById('btnSnap').addEventListener('click', function () {
    state.snapEnabled = !state.snapEnabled;
    this.classList.toggle('active', state.snapEnabled);
  });
  var btnFlipEl = document.getElementById('btnFlipPattern');
  if (btnFlipEl) btnFlipEl.addEventListener('click', flipPatternHorizontal);
  document.getElementById('btnToggleTags').addEventListener('click', function () {
    state.showTags = !state.showTags;
    this.classList.toggle('active', state.showTags);
    requestDraw();
  });
  document.getElementById('btnClearGuides').addEventListener('click', function () {
    if (!state.guides.length) return;
    pushUndo();
    state.guides = [];
    state.highlightedGuideId = null;
    renderGuidesUI();
    updateAccordionSummaries();
    updateTemplateThumb();
    requestDraw();
  });

  // ==================== HỆ ACCORDION 6 TAB & TAB GUIDES ====================
  function openAccordionTab(tabKey, allowCollapse) {
    if (allowCollapse && state.activeTab === tabKey) state.activeTab = null;
    else state.activeTab = tabKey;
    document.querySelectorAll('.acc-item[data-acc]').forEach(function (sec) {
      var isMatch = !!(state.activeTab && sec.getAttribute('data-acc') === state.activeTab);
      sec.classList.toggle('is-open', isMatch);
    });
  }

  function updateAccordionSummaries() {
    var w = numOr(state.params.width, 906);
    var h = numOr(state.params.height, 2150);
    var t = numOr(state.params.thickness, 42);
    var kb = numOr(state.params.frameDepth, 0);
    var dk = numOr(state.params.frameWidth, 0);

    var elDims = document.getElementById('accSumDims');
    if (elDims) elDims.textContent = w + '×' + h + '×' + t;

    var elFrame = document.getElementById('accSumFrame');
    if (elFrame) elFrame.textContent = (kb > 0 && dk > 0) ? ('KB ' + kb + ' · DK ' + dk) : 'Tắt (0)';

    var elProps = document.getElementById('accSumProps');
    if (elProps) elProps.textContent = (state.variables || []).length + ' biến';

    var elGuides = document.getElementById('accSumGuides');
    if (elGuides) elGuides.textContent = (state.guides || []).length + ' đường';

    var elLines = document.getElementById('accSumLines');
    if (elLines) elLines.textContent = (state.shapes || []).length + ' nét';

    var elJobs = document.getElementById('accSumJobs');
    if (elJobs) {
      var jobShapeCnt = 0;
      (state.shapes || []).forEach(function (s) {
        if (s && s.job && JOB_META[s.job]) jobShapeCnt++;
      });
      var baseTxt = jobShapeCnt + ' nét';
      if (state.selectedIds && state.selectedIds.length) {
        baseTxt += ' · Chọn ' + state.selectedIds.length;
      }
      elJobs.textContent = baseTxt;
    }
  }

  function nextGuideName(kind) {
    var prefix = kind === 'hline' ? 'hline' : (kind === 'vline' ? 'vline' : 'm');
    var used = {};
    (state.guides || []).forEach(function (g) {
      if (g && g.name) used[String(g.name).toLowerCase()] = true;
    });
    var idx = 0;
    while (used[(prefix + idx).toLowerCase()]) idx++;
    return prefix + idx;
  }

  function applyFormulasToGuides() {
    var vars = getVariablesMap();
    (state.guides || []).forEach(function (g) {
      if (!g || g.kind === 'measure') return;
      if (g.formula === undefined || g.formula === null || String(g.formula).trim() === '') return;
      try {
        var val = evaluateFormula(String(g.formula), vars);
        if (Number.isFinite(val)) {
          g.pos = (val === 0 ? 0 : round1(val));
        }
      } catch (_err) {
        // Giữ nguyên pos hiện tại nếu công thức lỗi
      }
    });
  }

  function normalizeGuideItem(g) {
    if (!g || typeof g !== 'object') return null;
    var kind = (g.kind === 'hline' || g.kind === 'measure') ? g.kind : 'vline';
    var name = (g.name && String(g.name).trim() !== '') ? String(g.name).trim() : nextGuideName(kind);
    if (kind === 'measure') {
      return {
        id: g.id || nextId('g'),
        kind: 'measure',
        name: name,
        x1: round1(numOr(g.x1, 0)),
        y1: round1(numOr(g.y1, 0)),
        x2: round1(numOr(g.x2, 0)),
        y2: round1(numOr(g.y2, 0)),
        hidden: !!g.hidden
      };
    }
    var fallbackPos = round1(numOr(g.pos, 0));
    var hasFormula = (g.formula !== undefined && g.formula !== null && String(g.formula).trim() !== '');
    var formula = hasFormula ? String(g.formula).trim() : String(fallbackPos === 0 ? 0 : fallbackPos);
    var pos = fallbackPos;
    try {
      var val = evaluateFormula(formula, getVariablesMap());
      if (Number.isFinite(val)) pos = (val === 0 ? 0 : round1(val));
    } catch (_e) {}
    return {
      id: g.id || nextId('g'),
      kind: kind,
      name: name,
      formula: formula,
      pos: pos,
      hidden: !!g.hidden
    };
  }

  function seedDefaultGuidesIfEmpty() {
    if (!Array.isArray(state.guides)) state.guides = [];
    if (state.guides.length > 0) {
      state.guides = state.guides.map(normalizeGuideItem).filter(function (g) { return !!g; });
      applyFormulasToGuides();
      return;
    }
    var w = numOr(state.params.width, 906);
    var h = numOr(state.params.height, 2150);
    state.guides = [
      { id: nextId('g'), kind: 'vline', name: 'vline0', formula: '0', pos: 0, hidden: false },
      { id: nextId('g'), kind: 'vline', name: 'vline1', formula: 'w', pos: round1(w), hidden: false },
      { id: nextId('g'), kind: 'hline', name: 'hline0', formula: '0', pos: 0, hidden: false },
      { id: nextId('g'), kind: 'hline', name: 'hline1', formula: 'h', pos: round1(h), hidden: false }
    ];

    var seenExpr = { 'v:0': true, 'v:w': true, 'h:0': true, 'h:h': true };
    var extraCount = 0;
    (state.shapes || []).forEach(function (s) {
      if (extraCount >= 16 || !s || !s.formula) return;
      var fmap = parseFormulaMap(s);
      Object.keys(fmap).forEach(function (k) {
        if (extraCount >= 16) return;
        var kind = null;
        if (k === 'x' || k === 'x1' || k === 'x2' || k === 'cx') kind = 'vline';
        else if (k === 'y' || k === 'y1' || k === 'y2' || k === 'cy') kind = 'hline';
        if (!kind) return;
        var expr = String(fmap[k] || '').trim();
        if (!expr) return;
        var sig = (kind === 'vline' ? 'v:' : 'h:') + expr.replace(/\s+/g, '').toLowerCase();
        if (seenExpr[sig]) return;
        seenExpr[sig] = true;
        state.guides.push({
          id: nextId('g'),
          kind: kind,
          name: nextGuideName(kind),
          formula: expr,
          pos: 0,
          hidden: false
        });
        extraCount++;
      });
    });

    applyFormulasToGuides();
  }

  function renderGuidesUI() {
    var chkAll = document.getElementById('chkShowAllGuides');
    if (chkAll) chkAll.checked = !!state.showGuides;

    var listBox = document.getElementById('guidesList');
    if (!listBox) return;

    var guides = state.guides || [];
    if (!guides.length) {
      listBox.innerHTML = '<div class="job-empty-hint">Chưa có guide. Bấm <b>+ VLine</b> / <b>+ HLine</b> hoặc dùng <b>Thước (T)</b>.</div>';
      return;
    }

    var svgEyeOpen = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2"><path d="M1 12s4-7 11-7 11 7 11 7-4 7-11 7S1 12 1 12z"/><circle cx="12" cy="12" r="3"/></svg>';
    var svgEyeOff = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2"><path d="M17.94 17.94A10.94 10.94 0 0 1 12 19c-7 0-11-7-11-7a21.77 21.77 0 0 1 5.06-5.94"/><path d="M1 1l22 22"/></svg>';

    listBox.innerHTML = guides.map(function (g, idx) {
      var kindCls = g.kind === 'hline' ? 'is-h' : (g.kind === 'vline' ? 'is-v' : 'is-m');
      var gName = g.name || ((g.kind === 'hline' ? 'hline' : (g.kind === 'vline' ? 'vline' : 'm')) + idx);
      var isHid = !!g.hidden;
      var bodyCell = '';
      if (g.kind === 'measure') {
        var lenTxt = round1(Math.hypot(numOr(g.x2, 0) - numOr(g.x1, 0), numOr(g.y2, 0) - numOr(g.y1, 0)));
        bodyCell = '<div class="guide-inp-wrap"><input type="text" class="guide-formula-inp" value="' + escapeHtml(lenTxt + ' mm') + '" readonly></div>';
      } else {
        var fVal = (g.formula !== undefined && g.formula !== null && String(g.formula).trim() !== '')
          ? String(g.formula)
          : String(numOr(g.pos, 0));
        var posNum = numOr(g.pos, 0);
        var evalTag = (fVal !== String(posNum)) ? ('= ' + posNum) : '';
        bodyCell = '<div class="guide-inp-wrap">' +
          '<input type="text" class="guide-formula-inp" data-guide-inp="' + idx + '" value="' + escapeHtml(fVal) + '" title="Công thức hoặc tọa độ mm (0 hợp lệ)">' +
          '<span class="guide-eval-tag">' + escapeHtml(evalTag) + '</span>' +
        '</div>';
      }
      return '<div class="guide-row' + (isHid ? ' is-hidden' : '') + '" data-guide-row="' + idx + '">' +
        '<span class="guide-name ' + kindCls + '" title="' + escapeHtml(gName) + '">' + escapeHtml(gName) + '</span>' +
        bodyCell +
        '<button type="button" class="btn-eye' + (isHid ? ' is-hidden' : '') + '" data-guide-eye="' + idx + '" title="Ẩn / Hiện guide">' + (isHid ? svgEyeOff : svgEyeOpen) + '</button>' +
        '<button type="button" class="guide-del-btn" data-guide-del="' + idx + '" title="Xóa guide">×</button>' +
      '</div>';
    }).join('');

    listBox.querySelectorAll('.guide-row').forEach(function (row) {
      var idx = parseInt(row.getAttribute('data-guide-row'), 10);
      var g = state.guides[idx];
      if (!g) return;

      row.addEventListener('mouseenter', function () {
        state.highlightedGuideId = g.id;
        requestDraw();
      });
      row.addEventListener('mouseleave', function () {
        if (state.highlightedGuideId === g.id) {
          state.highlightedGuideId = null;
          requestDraw();
        }
      });

      var inp = row.querySelector('[data-guide-inp]');
      if (inp) {
        inp.addEventListener('focus', function () {
          state.highlightedGuideId = g.id;
          requestDraw();
        });
        inp.addEventListener('blur', function () {
          if (state.highlightedGuideId === g.id) {
            state.highlightedGuideId = null;
            requestDraw();
          }
        });
        inp.addEventListener('keydown', function (ev) {
          if (ev.key === 'Enter' || ev.keyCode === 13) {
            ev.preventDefault();
            inp.blur();
          }
        });
        inp.addEventListener('change', function () {
          var raw = String(inp.value || '').trim();
          var prevFormula = (g.formula !== undefined && g.formula !== null) ? String(g.formula) : String(numOr(g.pos, 0));
          if (!raw) {
            inp.classList.add('is-err');
            inp.value = prevFormula;
            showToast('Công thức guide không được bỏ trống (nhập 0 nếu về gốc).', true);
            return;
          }
          var val = NaN;
          try {
            val = evaluateFormula(raw, getVariablesMap());
          } catch (_err) {
            val = NaN;
          }
          if (!Number.isFinite(val)) {
            inp.classList.add('is-err');
            inp.value = prevFormula;
            showToast('Công thức guide "' + raw + '" không hợp lệ.', true);
            return;
          }
          inp.classList.remove('is-err');
          var newPos = (val === 0 ? 0 : round1(val));
          if (raw === prevFormula && newPos === numOr(g.pos, 0)) return;
          pushUndo();
          g.formula = raw;
          g.pos = newPos;
          renderGuidesUI();
          updateAccordionSummaries();
          updateTemplateThumb();
          requestDraw();
        });
      }

      var eyeBtn = row.querySelector('[data-guide-eye]');
      if (eyeBtn) {
        eyeBtn.addEventListener('click', function () {
          g.hidden = !g.hidden;
          renderGuidesUI();
          requestDraw();
        });
      }

      var delBtn = row.querySelector('[data-guide-del]');
      if (delBtn) {
        delBtn.addEventListener('click', function () {
          pushUndo();
          if (state.highlightedGuideId === g.id) state.highlightedGuideId = null;
          state.guides.splice(idx, 1);
          renderGuidesUI();
          updateAccordionSummaries();
          updateTemplateThumb();
          requestDraw();
        });
      }
    });
  }

  function getShapeDisplayMeta(s, counters) {
    var rawType = (s && s.type) ? String(s.type).toLowerCase() : 'shape';
    var kindLabel = rawType === 'arc' ? 'arc3' : rawType;
    var prefix = rawType === 'arc' ? 'arc3_' : kindLabel;
    var idx = counters[prefix] || 0;
    counters[prefix] = idx + 1;
    var dispName = (s && s.name && String(s.name).trim() !== '') ? String(s.name).trim() : (prefix + idx);
    return { name: dispName, type: kindLabel };
  }

  function updateLineSelectionClasses() {
    var box = document.getElementById('linesList');
    if (!box) return;
    box.querySelectorAll('.line-row[data-line-id]').forEach(function (row) {
      var sid = row.getAttribute('data-line-id');
      row.classList.toggle('is-selected', state.selectedIds.indexOf(sid) !== -1);
    });
  }

  function renderLinesUI() {
    var chkAll = document.getElementById('chkShowAllLines');
    var shapes = state.shapes || [];
    if (chkAll) {
      chkAll.checked = !shapes.length || shapes.some(function (s) { return s && !s.hidden; });
    }

    var box = document.getElementById('linesList');
    if (!box) return;
    if (!shapes.length) {
      box.innerHTML = '<div class="job-empty-hint">Chưa có nét vẽ nào. Dùng công cụ Line, Rect, Circle, Arc để vẽ trên Preview.</div>';
      return;
    }

    var svgEyeOpen = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2"><path d="M1 12s4-7 11-7 11 7 11 7-4 7-11 7S1 12 1 12z"/><circle cx="12" cy="12" r="3"/></svg>';
    var svgEyeOff = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2"><path d="M17.94 17.94A10.94 10.94 0 0 1 12 19c-7 0-11-7-11-7a21.77 21.77 0 0 1 5.06-5.94"/><path d="M1 1l22 22"/></svg>';
    var svgTrash = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6"/><path d="M14 11v6"/><path d="M9 6V4h6v2"/></svg>';

    var counters = {};
    box.innerHTML = shapes.map(function (s, idx) {
      var meta = getShapeDisplayMeta(s, counters);
      var isHid = !!(s && s.hidden);
      var isSel = state.selectedIds.indexOf(s.id) !== -1;
      return '<div class="line-row' + (isSel ? ' is-selected' : '') + (isHid ? ' is-hidden' : '') + '" data-line-idx="' + idx + '" data-line-id="' + escapeHtml(s.id) + '">' +
        '<span class="line-name" title="' + escapeHtml(meta.name) + '">' + escapeHtml(meta.name) + '</span>' +
        '<span class="line-type">' + escapeHtml(meta.type) + '</span>' +
        '<button type="button" class="btn-eye' + (isHid ? ' is-hidden' : '') + '" data-line-eye="' + idx + '" title="Ẩn / Hiện nét">' + (isHid ? svgEyeOff : svgEyeOpen) + '</button>' +
        '<button type="button" class="guide-del-btn" data-line-del="' + idx + '" title="Xóa nét vẽ">' + svgTrash + '</button>' +
      '</div>';
    }).join('');

    box.querySelectorAll('.line-row').forEach(function (row) {
      var idx = parseInt(row.getAttribute('data-line-idx'), 10);
      var s = state.shapes[idx];
      if (!s) return;

      row.addEventListener('mouseenter', function () {
        state.highlightedShapeId = s.id;
        requestDraw();
      });
      row.addEventListener('mouseleave', function () {
        if (state.highlightedShapeId === s.id) {
          state.highlightedShapeId = null;
          requestDraw();
        }
      });
      row.addEventListener('click', function (e) {
        if (e.target && e.target.closest && (e.target.closest('[data-line-eye]') || e.target.closest('[data-line-del]'))) return;
        if (s.hidden || !isShapeVisible(s)) {
          showToast('Nét đang ẩn — bấm biểu tượng mắt để hiện trước khi chọn.', true);
          return;
        }
        state.selectedVertex = null;
        state.selectedIds = [s.id];
        updateSelectionUI();
        syncFormulaBarForSelection();
        requestDraw();
      });

      var eyeBtn = row.querySelector('[data-line-eye]');
      if (eyeBtn) {
        eyeBtn.addEventListener('click', function (e) {
          e.stopPropagation();
          s.hidden = !s.hidden;
          if (s.hidden) {
            state.selectedIds = state.selectedIds.filter(function (id) { return id !== s.id; });
            if (state.selectedVertex && state.selectedVertex.id === s.id) state.selectedVertex = null;
          }
          renderLinesUI();
          updateSelectionUI();
          syncFormulaBarForSelection();
          requestDraw();
        });
      }

      var delBtn = row.querySelector('[data-line-del]');
      if (delBtn) {
        delBtn.addEventListener('click', function (e) {
          e.stopPropagation();
          pushUndo();
          if (state.highlightedShapeId === s.id) state.highlightedShapeId = null;
          state.selectedIds = state.selectedIds.filter(function (id) { return id !== s.id; });
          if (state.selectedVertex && state.selectedVertex.id === s.id) state.selectedVertex = null;
          state.shapes.splice(idx, 1);
          renderLinesUI();
          renderActiveJobsPanel();
          updateSelectionUI();
          syncFormulaBarForSelection();
          updateTemplateThumb();
          requestDraw();
        });
      }
    });
  }

  function bindAccordionAndGuidesEvents() {
    document.querySelectorAll('[data-acc-toggle]').forEach(function (btn) {
      btn.addEventListener('click', function () {
        openAccordionTab(btn.getAttribute('data-acc-toggle'), true);
      });
    });

    var chkAll = document.getElementById('chkShowAllGuides');
    if (chkAll) {
      chkAll.addEventListener('change', function () {
        state.showGuides = !!chkAll.checked;
        requestDraw();
      });
    }

    var chkAllLines = document.getElementById('chkShowAllLines');
    if (chkAllLines) {
      chkAllLines.addEventListener('change', function () {
        var showAll = !!chkAllLines.checked;
        (state.shapes || []).forEach(function (s) {
          if (s) s.hidden = !showAll;
        });
        if (!showAll) {
          state.selectedIds = [];
          state.selectedVertex = null;
        }
        renderLinesUI();
        updateSelectionUI();
        syncFormulaBarForSelection();
        requestDraw();
      });
    }

    var btnAddV = document.getElementById('btnAddVLine');
    if (btnAddV) {
      btnAddV.addEventListener('click', function () {
        pushUndo();
        var pos = round1(numOr(state.params.width, 906) / 2);
        state.guides.push({
          id: nextId('g'),
          kind: 'vline',
          name: nextGuideName('vline'),
          formula: 'w/2',
          pos: pos,
          hidden: false
        });
        state.showGuides = true;
        openAccordionTab('guides', false);
        renderGuidesUI();
        updateAccordionSummaries();
        updateTemplateThumb();
        requestDraw();
      });
    }

    var btnAddH = document.getElementById('btnAddHLine');
    if (btnAddH) {
      btnAddH.addEventListener('click', function () {
        pushUndo();
        var pos = round1(numOr(state.params.height, 2150) / 2);
        state.guides.push({
          id: nextId('g'),
          kind: 'hline',
          name: nextGuideName('hline'),
          formula: 'h/2',
          pos: pos,
          hidden: false
        });
        state.showGuides = true;
        openAccordionTab('guides', false);
        renderGuidesUI();
        updateAccordionSummaries();
        updateTemplateThumb();
        requestDraw();
      });
    }
  }

  // ==================== BẢNG BIẾN KIỂU ONECLICK PROPS & CÔNG VIỆC CNC ====================
  var varTimer = null;
  function renderVariablesUI() {
    var chipsBox = document.getElementById('sysVarChips');
    var hintBox = document.getElementById('ifHintBox');
    var adv = !!state.formulaMode;
    if (chipsBox) chipsBox.style.display = adv ? 'flex' : 'none';
    if (hintBox) hintBox.style.display = adv ? 'block' : 'none';

    var sysList = [
      ['w', 'Rộng', state.params.width],
      ['h', 'Dài', state.params.height],
      ['t', 'Dày', state.params.thickness],
      ['kb', 'Khung bao', state.params.frameDepth],
      ['dk', 'Dày khuôn', state.params.frameWidth],
      ['nc', 'Nẹp chỉ', state.params.casingWidth],
      ['kh', 'Khe hở', state.params.gap]
    ];
    chipsBox.innerHTML = sysList.map(function (it) {
      return '<span class="sys-var-chip" data-ins-var="' + it[0] + '" title="Click chèn biến ' + it[0] + ' (' + it[1] + ' = ' + it[2] + ')"><b>' + it[0] + '</b>=' + it[2] + '</span>';
    }).join('');
    chipsBox.querySelectorAll('[data-ins-var]').forEach(function (el) {
      el.addEventListener('click', function () {
        var vName = el.getAttribute('data-ins-var');
        var bar = document.getElementById('lineFormulaBar');
        var targetInp = (lastFocusedFxyInput && isFxyInputVisible(lastFocusedFxyInput))
          ? lastFocusedFxyInput
          : document.getElementById('fxyInputX1');
        if (bar && bar.style.display !== 'none' && targetInp && isFxyInputVisible(targetInp)) {
          if (typeof targetInp.selectionStart === 'number' && typeof targetInp.selectionEnd === 'number') {
            var startPos = targetInp.selectionStart;
            var endPos = targetInp.selectionEnd;
            targetInp.value = targetInp.value.slice(0, startPos) + vName + targetInp.value.slice(endPos);
            targetInp.focus();
            targetInp.setSelectionRange(startPos + vName.length, startPos + vName.length);
          } else {
            targetInp.value += vName;
            targetInp.focus();
          }
          var evalEl = targetInp.parentNode ? targetInp.parentNode.querySelector('.fxy-eval') : null;
          updateSingleEvalBadge(targetInp, evalEl);
        } else {
          showToast('Biến ' + vName + ': chọn 1 nét trên Preview để gán công thức.');
        }
      });
    });

    var listBox = document.getElementById('customVarList');
    listBox.innerHTML = '';
    if (!state.variables || !state.variables.length) {
      listBox.innerHTML = '<div style="font-size:11px;color:#64748b;padding:2px 0;">Chưa có biến thuộc tính. Vẽ nét mới hoặc bấm + Biến.</div>';
      return;
    }

    state.variables.forEach(function (v, idx) {
      var row = document.createElement('div');
      row.className = adv ? 'var-row var-row-adv' : 'var-row';
      var cVal = document.createElement('input');
      cVal.type = 'number'; cVal.step = '0.5'; cVal.value = numOr(v.value, 0);
      var btnDel = document.createElement('button');
      btnDel.type = 'button'; btnDel.className = 'var-del-btn'; btnDel.textContent = '×';
      btnDel.title = 'Xóa biến';

      if (adv) {
        var cSym = document.createElement('input');
        cSym.value = v.symbol || ''; cSym.placeholder = 'biến';
        var cName = document.createElement('input');
        cName.value = v.name || ''; cName.placeholder = 'Tên thuộc tính';
        cSym.addEventListener('input', function () {
          clearTimeout(varTimer);
          varTimer = setTimeout(function () {
            v.symbol = cSym.value.trim().toLowerCase();
            applyFormulasToShapes();
            renderGuidesUI();
            updateAllFxyEvalBadges();
            requestDraw();
          }, 150);
        });
        cName.addEventListener('input', function () { v.name = cName.value; });
        row.appendChild(cSym);
        row.appendChild(cName);
      } else {
        var lbl = document.createElement('span');
        lbl.className = 'var-prop-label';
        lbl.textContent = v.name || v.symbol || 'Biến';
        lbl.title = (v.name || '') + ' (' + (v.symbol || '') + ')';
        row.appendChild(lbl);
      }

      cVal.addEventListener('input', function () {
        if (cVal.value === '' || cVal.value === '-') return;
        var parsed = Number(cVal.value);
        if (!Number.isFinite(parsed)) return;
        clearTimeout(varTimer);
        varTimer = setTimeout(function () {
          v.value = parsed;
          applyFormulasToShapes();
          renderGuidesUI();
          updateAllFxyEvalBadges();
          updateTemplateThumb();
          requestDraw();
        }, 150);
      });
      btnDel.addEventListener('click', function () {
        state.variables.splice(idx, 1);
        renderVariablesUI();
        applyFormulasToShapes();
        renderGuidesUI();
        updateAllFxyEvalBadges();
        updateAccordionSummaries();
        requestDraw();
      });
      row.addEventListener('mouseenter', function () {
        state.highlightedSymbol = v.symbol || null;
        requestDraw();
      });
      row.addEventListener('mouseleave', function () {
        if (state.highlightedSymbol === v.symbol) {
          state.highlightedSymbol = null;
          requestDraw();
        }
      });
      cVal.addEventListener('focus', function () {
        state.highlightedSymbol = v.symbol || null;
        requestDraw();
      });
      cVal.addEventListener('blur', function () {
        if (state.highlightedSymbol === v.symbol) {
          state.highlightedSymbol = null;
          requestDraw();
        }
      });

      row.appendChild(cVal);
      row.appendChild(btnDel);
      listBox.appendChild(row);
    });
  }

  document.getElementById('btnToggleFormulaMode').addEventListener('click', function () {
    state.formulaMode = !state.formulaMode;
    this.style.background = state.formulaMode ? '#2563eb' : '#fff';
    this.style.color = state.formulaMode ? '#fff' : '#1e40af';
    renderVariablesUI();
  });

  document.getElementById('btnAddVar').addEventListener('click', function () {
    state.variables.push({ symbol: 'b' + (state.variables.length + 1), name: 'Thuộc tính ' + (state.variables.length + 1), value: 100 });
    renderVariablesUI();
    updateAccordionSummaries();
  });

  var modalTouchedTool = false;
  var modalTouchedDepth = false;

  function isJobAssignModalOpen() {
    var m = document.getElementById('jobAssignModal');
    return !!(m && !m.hidden && m.classList.contains('is-open'));
  }

  function updateModalLayerPreview() {
    var prevEl = document.getElementById('modalLayerPreview');
    var inpTool = document.getElementById('modalJobTool');
    var selJob = document.getElementById('modalJobType');
    var inpDepth = document.getElementById('modalJobDepth');
    if (!prevEl || !inpTool || !selJob || !inpDepth) return;
    var rawDepth = String(inpDepth.value || '').trim();
    var dp = Number(rawDepth);
    if (rawDepth === '' || !Number.isFinite(dp) || dp < 0) {
      prevEl.textContent = 'Nhập độ sâu hợp lệ (>= 0, 0 = Tắt)';
      prevEl.classList.add('is-error');
      return;
    }
    prevEl.classList.remove('is-error');
    var toolVal = String(inpTool.value || '').trim() || 'T1';
    var jobVal = JOB_META[selJob.value] ? selJob.value : 'center';
    prevEl.textContent = buildMnDesignLayerName(toolVal, jobVal, dp);
  }

  function openJobAssignModal() {
    if (!state.selectedIds.length) {
      showToast('Hãy chọn ít nhất 1 nét trên Preview rồi nhấn Enter để gán công việc.', true);
      return;
    }
    var m = document.getElementById('jobAssignModal');
    var inpTool = document.getElementById('modalJobTool');
    var selJob = document.getElementById('modalJobType');
    var inpDepth = document.getElementById('modalJobDepth');
    var countEl = document.getElementById('modalSelCount');
    var btnUnassign = document.getElementById('btnModalUnassign');
    if (!m || !inpTool || !selJob || !inpDepth) return;

    var selShapes = state.shapes.filter(function (s) {
      return state.selectedIds.indexOf(s.id) !== -1;
    });
    var assignedShape = selShapes.find(function (s) { return !!(s && s.job && JOB_META[s.job]); }) || null;
    var initJob = assignedShape ? assignedShape.job : 'center';
    var initTool = assignedShape
      ? extractToolFromShape(assignedShape, initJob)
      : ((state.jobs[initJob] && state.jobs[initJob].tool) ? String(state.jobs[initJob].tool) : 'T1');
    var initDepth = assignedShape
      ? extractDepthFromShape(assignedShape, initJob)
      : ((state.jobs[initJob] && state.jobs[initJob].depth !== undefined && state.jobs[initJob].depth !== null)
        ? numOr(state.jobs[initJob].depth, 3) : 3);

    if (countEl) countEl.textContent = selShapes.length + ' nét';
    selJob.value = initJob;
    inpTool.value = initTool;
    inpDepth.value = fmtJobDepth(initDepth);
    if (btnUnassign) {
      btnUnassign.disabled = !selShapes.some(function (s) { return !!(s && s.job); });
    }

    modalTouchedTool = false;
    modalTouchedDepth = false;
    updateModalLayerPreview();

    m.hidden = false;
    m.classList.add('is-open');
    setTimeout(function () {
      if (isJobAssignModalOpen()) {
        inpTool.focus();
        inpTool.select();
      }
    }, 20);
  }

  function closeJobAssignModal() {
    var m = document.getElementById('jobAssignModal');
    if (!m) return;
    m.classList.remove('is-open');
    m.hidden = true;
  }

  function applyJobFromModal() {
    if (!state.selectedIds.length) {
      closeJobAssignModal();
      return;
    }
    var inpTool = document.getElementById('modalJobTool');
    var selJob = document.getElementById('modalJobType');
    var inpDepth = document.getElementById('modalJobDepth');
    if (!inpTool || !selJob || !inpDepth) return;

    var rawDepth = String(inpDepth.value || '').trim();
    var dp = Number(rawDepth);
    if (rawDepth === '' || !Number.isFinite(dp) || dp < 0) {
      showToast('Vui lòng nhập Độ sâu hợp lệ (>= 0, nhập 0 nếu tắt).', true);
      inpDepth.focus();
      inpDepth.select();
      return;
    }

    var jobKey = JOB_META[selJob.value] ? selJob.value : 'center';
    var toolVal = String(inpTool.value || '').trim() || 'T1';
    var layerName = buildMnDesignLayerName(toolVal, jobKey, dp);

    pushUndo();
    var count = 0;
    state.shapes.forEach(function (s) {
      if (state.selectedIds.indexOf(s.id) !== -1) {
        s.job = jobKey;
        s.tool = toolVal;
        s.depth = dp;
        s.layerName = layerName;
        count++;
      }
    });
    if (!state.jobs[jobKey]) state.jobs[jobKey] = {};
    state.jobs[jobKey].tool = toolVal;
    state.jobs[jobKey].depth = dp;
    state.jobs[jobKey].layer = layerName;
    state.hiddenJobs[jobKey] = false;
    if (state.hiddenJobGroups) {
      delete state.hiddenJobGroups[jobKey + '|' + toolVal + '|' + fmtJobDepth(dp) + '|' + layerName];
    }

    closeJobAssignModal();
    renderActiveJobsPanel();
    updateSelectionUI();
    openAccordionTab('jobs', false);
    updateTemplateThumb();
    requestDraw();
    showToast('Đã gán "' + JOB_META[jobKey].label + '" (' + layerName + ') cho ' + count + ' nét.');
  }

  function unassignSelectedFromModal() {
    if (!state.selectedIds.length) {
      closeJobAssignModal();
      return;
    }
    pushUndo();
    var count = 0;
    state.shapes.forEach(function (s) {
      if (state.selectedIds.indexOf(s.id) !== -1 && s.job) {
        s.job = null;
        delete s.tool;
        delete s.depth;
        delete s.layerName;
        delete s.groupId;
        count++;
      }
    });
    closeJobAssignModal();
    renderActiveJobsPanel();
    updateSelectionUI();
    updateAccordionSummaries();
    updateTemplateThumb();
    requestDraw();
    showToast(count > 0 ? ('Đã bỏ gán công việc cho ' + count + ' nét.') : 'Các nét đã chọn chưa gán công việc.');
  }

  function bindJobModalEvents() {
    var modalEl = document.getElementById('jobAssignModal');
    var inpTool = document.getElementById('modalJobTool');
    var selJob = document.getElementById('modalJobType');
    var inpDepth = document.getElementById('modalJobDepth');
    var btnConfirm = document.getElementById('btnModalConfirm');
    var btnCancel = document.getElementById('btnModalCancel');
    var btnClose = document.getElementById('btnModalClose');
    var btnUnassign = document.getElementById('btnModalUnassign');

    if (inpTool) {
      inpTool.addEventListener('input', function () {
        modalTouchedTool = true;
        updateModalLayerPreview();
      });
    }
    if (inpDepth) {
      inpDepth.addEventListener('input', function () {
        modalTouchedDepth = true;
        updateModalLayerPreview();
      });
    }
    if (selJob) {
      selJob.addEventListener('change', function () {
        var jk = JOB_META[selJob.value] ? selJob.value : 'center';
        var defJob = state.jobs[jk] || {};
        if (!modalTouchedTool && inpTool) {
          inpTool.value = defJob.tool ? String(defJob.tool) : (jk === 'pocket' ? 'D6' : (jk === 'inside' ? 'D5' : 'T1'));
        }
        if (!modalTouchedDepth && inpDepth) {
          var defD = (defJob.depth !== undefined && defJob.depth !== null && defJob.depth !== '') ? numOr(defJob.depth, 3) : (jk === 'inside' ? 42 : (jk === 'pocket' ? 6 : 3));
          inpDepth.value = fmtJobDepth(defD);
        }
        updateModalLayerPreview();
      });
    }
    if (btnConfirm) btnConfirm.addEventListener('click', applyJobFromModal);
    if (btnCancel) btnCancel.addEventListener('click', closeJobAssignModal);
    if (btnClose) btnClose.addEventListener('click', closeJobAssignModal);
    if (btnUnassign) btnUnassign.addEventListener('click', unassignSelectedFromModal);
    if (modalEl) {
      modalEl.addEventListener('click', function (e) {
        if (e.target === modalEl) closeJobAssignModal();
      });
    }
  }
  bindJobModalEvents();

  function updateSelectionUI() {
    var n = state.selectedIds.length;
    var readoutEl = document.getElementById('selReadout');
    var badgeEl = document.getElementById('jobSelectionBadge');
    if (!n) {
      if (readoutEl) readoutEl.textContent = 'Chọn: 0';
      if (badgeEl) badgeEl.textContent = 'Đang chọn: 0';
      if (typeof updateLineSelectionClasses === 'function') updateLineSelectionClasses();
      updateAccordionSummaries();
      return;
    }
    var groupInfo = computeAssignedContourGroups(state.shapes);
    var seenGroups = {};
    var groupCnt = 0;
    var ungroupedCnt = 0;
    state.selectedIds.forEach(function (sid) {
      var grp = groupInfo.byShapeId[sid];
      if (grp) {
        if (!seenGroups[grp.uid]) {
          seenGroups[grp.uid] = true;
          groupCnt++;
        }
      } else {
        ungroupedCnt++;
      }
    });
    if (groupCnt > 0 && ungroupedCnt === 0) {
      if (readoutEl) readoutEl.textContent = 'Chọn: ' + groupCnt + ' nhóm (' + n + ' nét)';
      if (badgeEl) badgeEl.textContent = 'Đang chọn: ' + groupCnt + ' nhóm (' + n + ' nét)';
    } else {
      if (readoutEl) readoutEl.textContent = 'Chọn: ' + n;
      if (badgeEl) badgeEl.textContent = 'Đang chọn: ' + n;
    }
    if (typeof updateLineSelectionClasses === 'function') updateLineSelectionClasses();
    updateAccordionSummaries();
  }

  function renderActiveJobsPanel() {
    var box = document.getElementById('activeJobList');
    var groupInfo = stampContourGroupIds();
    if (!box) return;

    var groupsOrder = [];
    var groupsMap = {};
    (state.shapes || []).forEach(function (s) {
      if (!s || !s.job || !JOB_META[s.job]) return;
      var gk = getShapeGroupKey(s);
      if (!groupsMap[gk]) {
        var tl = extractToolFromShape(s, s.job);
        var dp = extractDepthFromShape(s, s.job);
        var ln = s.layerName ? String(s.layerName) : buildMnDesignLayerName(tl, s.job, dp);
        groupsMap[gk] = {
          key: gk,
          job: s.job,
          tool: tl,
          depth: dp,
          layerName: ln,
          shapeIds: [],
          contourUids: {}
        };
        groupsOrder.push(gk);
      }
      groupsMap[gk].shapeIds.push(s.id);
      var cg = groupInfo.byShapeId[s.id];
      if (cg) groupsMap[gk].contourUids[cg.uid] = true;
    });

    if (!groupsOrder.length) {
      box.innerHTML = '<div class="job-empty-hint">Chưa có công việc nào. Quét/chọn nét rồi nhấn <b>Enter</b> để gán.</div>';
      updateAccordionSummaries();
      return;
    }

    var svgEyeOpen = '<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2"><path d="M1 12s4-7 11-7 11 7 11 7-4 7-11 7S1 12 1 12z"/><circle cx="12" cy="12" r="3"/></svg>';
    var svgEyeOff = '<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2"><path d="M17.94 17.94A10.94 10.94 0 0 1 12 19c-7 0-11-7-11-7a21.77 21.77 0 0 1 5.06-5.94"/><path d="M1 1l22 22"/></svg>';

    box.innerHTML = groupsOrder.map(function (gk, idx) {
      var g = groupsMap[gk];
      var isHid = !!(state.hiddenJobs[g.job] || (state.hiddenJobGroups && state.hiddenJobGroups[gk]));
      var cgCount = Object.keys(g.contourUids).length;
      var countLabel = cgCount > 0 ? (cgCount + ' nhóm · ' + g.shapeIds.length + ' nét') : (g.shapeIds.length + ' nét');
      var jobOpts = ['center', 'inside', 'pocket'].map(function (jk) {
        return '<option value="' + jk + '"' + (g.job === jk ? ' selected' : '') + '>' + escapeHtml(JOB_META[jk].label) + '</option>';
      }).join('');
      return '<div class="job-item job-' + g.job + (isHid ? ' is-hidden' : '') + '" data-job-group-idx="' + idx + '">' +
        '<div class="job-row-top">' +
          '<button type="button" class="btn-eye' + (isHid ? ' is-hidden' : '') + '" data-eye-idx="' + idx + '" title="Ẩn / Hiện nhóm nét này trên Preview">' + (isHid ? svgEyeOff : svgEyeOpen) + '</button>' +
          '<span class="job-dot dot-' + g.job + '"></span>' +
          '<button type="button" class="job-meta-select" data-select-idx="' + idx + '" title="Layer tự sinh (MN_Design): ' + escapeHtml(g.layerName) + ' (Click để chọn tất cả nét)">' + escapeHtml(g.layerName) + '</button>' +
          '<span class="job-count-pill">' + escapeHtml(countLabel) + '</span>' +
        '</div>' +
        '<div class="job-col-labels"><span>Tên dao</span><span>Công việc</span><span>Độ sâu</span><span></span></div>' +
        '<div class="job-row-3col">' +
          '<input type="text" list="cncToolOptions" class="input-xs job-tool-inp" value="' + escapeHtml(g.tool) + '" placeholder="T1 / D5" title="Tên dao">' +
          '<select class="input-xs job-type-sel" title="Công việc CNC">' + jobOpts + '</select>' +
          '<input type="number" step="0.5" min="0" class="input-xs input-z job-depth-inp" value="' + escapeHtml(fmtJobDepth(g.depth)) + '" title="Độ sâu (mm), 0 = Tắt">' +
          '<button type="button" class="job-del-btn" data-job-del-idx="' + idx + '" title="Xóa công việc CNC này">×</button>' +
        '</div>' +
      '</div>';
    }).join('');

    box.querySelectorAll('.job-item').forEach(function (card) {
      var idx = parseInt(card.getAttribute('data-job-group-idx'), 10);
      var g = groupsMap[groupsOrder[idx]];
      if (!g) return;

      var eyeBtn = card.querySelector('[data-eye-idx]');
      if (eyeBtn) {
        eyeBtn.addEventListener('click', function () {
          toggleJobGroupVisibility(g.key);
        });
      }

      var selBtn = card.querySelector('[data-select-idx]');
      if (selBtn) {
        selBtn.addEventListener('click', function () {
          if (state.hiddenJobs[g.job] || (state.hiddenJobGroups && state.hiddenJobGroups[g.key])) return;
          state.selectedVertex = null;
          state.selectedIds = g.shapeIds.filter(function (sid) {
            var sh = state.shapes.find(function (item) { return item.id === sid; });
            return sh && isShapeVisible(sh);
          });
          updateSelectionUI();
          syncFormulaBarForSelection();
          requestDraw();
        });
      }

      var delBtn = card.querySelector('[data-job-del-idx]');
      if (delBtn) {
        delBtn.addEventListener('click', function () {
          pushUndo();
          state.shapes.forEach(function (s) {
            if (g.shapeIds.indexOf(s.id) !== -1) {
              s.job = null;
              delete s.tool;
              delete s.depth;
              delete s.layerName;
              delete s.groupId;
            }
          });
          if (state.hiddenJobGroups) delete state.hiddenJobGroups[g.key];
          renderActiveJobsPanel();
          renderLinesUI();
          updateSelectionUI();
          updateAccordionSummaries();
          updateTemplateThumb();
          requestDraw();
          showToast('Đã xóa công việc "' + g.layerName + '".');
        });
      }

      var inpTool = card.querySelector('.job-tool-inp');
      var selJob = card.querySelector('.job-type-sel');
      var inpDepth = card.querySelector('.job-depth-inp');

      function commitRowEdit() {
        var rawD = String(inpDepth.value || '').trim();
        var dp = Number(rawD);
        if (rawD === '' || !Number.isFinite(dp) || dp < 0) {
          showToast('Độ sâu phải là số >= 0 (0 = Tắt).', true);
          inpDepth.value = fmtJobDepth(g.depth);
          return;
        }
        var tl = String(inpTool.value || '').trim() || 'T1';
        var jk = JOB_META[selJob.value] ? selJob.value : g.job;
        var newLn = buildMnDesignLayerName(tl, jk, dp);
        if (tl === g.tool && jk === g.job && Math.abs(dp - g.depth) < 1e-9 && newLn === g.layerName) return;

        pushUndo();
        state.shapes.forEach(function (s) {
          if (g.shapeIds.indexOf(s.id) !== -1) {
            s.job = jk;
            s.tool = tl;
            s.depth = dp;
            s.layerName = newLn;
          }
        });
        if (!state.jobs[jk]) state.jobs[jk] = {};
        state.jobs[jk].tool = tl;
        state.jobs[jk].depth = dp;
        state.jobs[jk].layer = newLn;

        renderActiveJobsPanel();
        updateSelectionUI();
        updateTemplateThumb();
        requestDraw();
        showToast('Đã cập nhật: ' + newLn);
      }

      [inpTool, inpDepth].forEach(function (inp) {
        if (!inp) return;
        inp.addEventListener('keydown', function (ev) {
          if (ev.key === 'Enter' || ev.keyCode === 13) {
            ev.preventDefault();
            inp.blur();
          }
        });
        inp.addEventListener('change', commitRowEdit);
      });
      if (selJob) selJob.addEventListener('change', commitRowEdit);
    });
  }

  var paramTimer = null;
  function bindParamInputs() {
    var map = {
      paramWidth: ['width', 'num', 906],
      paramHeight: ['height', 'num', 2150],
      paramThickness: ['thickness', 'num', 42],
      paramFrameDepth: ['frameDepth', 'num', 100],
      paramFrameWidth: ['frameWidth', 'num', 42],
      paramCasingWidth: ['casingWidth', 'num', 60],
      paramRebateDepth: ['rebateDepth', 'num', 15],
      paramGap: ['gap', 'num', 3],
      paramName: ['name', 'str', 'Mẫu Composite'],
      paramDoorType: ['doorType', 'str', 'composite_phang'],
      paramGrain: ['grainDir', 'str', 'doc'],
      paramNote: ['note', 'str', '']
    };
    Object.keys(map).forEach(function (id) {
      var el = document.getElementById(id);
      if (!el) return;
      el.addEventListener('input', function () {
        clearTimeout(paramTimer);
        paramTimer = setTimeout(function () {
          var cfg = map[id];
          if (cfg[0] === 'name') {
            var tpl = getActiveTemplate();
            if (tpl) tpl.name = el.value.trim() || 'Mẫu Composite';
            renderTemplateList();
            updateAccordionSummaries();
          } else if (cfg[1] === 'num') {
            if (el.value === '') return;
            state.params[cfg[0]] = numOr(el.value, cfg[2]);
            applyFormulasToShapes();
            renderVariablesUI();
            renderGuidesUI();
            updateAllFxyEvalBadges();
            updateAccordionSummaries();
            updateTemplateThumb();
          } else {
            state.params[cfg[0]] = el.value;
          }
          requestDraw();
        }, 150);
      });
    });
  }

  function syncInputsFromState() {
    var tpl = getActiveTemplate();
    document.getElementById('paramWidth').value = numOr(state.params.width, 906);
    document.getElementById('paramHeight').value = numOr(state.params.height, 2150);
    document.getElementById('paramThickness').value = numOr(state.params.thickness, 42);
    document.getElementById('paramFrameDepth').value = numOr(state.params.frameDepth, 100);
    document.getElementById('paramFrameWidth').value = numOr(state.params.frameWidth, 42);
    document.getElementById('paramCasingWidth').value = numOr(state.params.casingWidth, 60);
    document.getElementById('paramRebateDepth').value = numOr(state.params.rebateDepth, 15);
    document.getElementById('paramGap').value = numOr(state.params.gap, 3);
    document.getElementById('paramName').value = tpl ? tpl.name : 'Mẫu cửa Composite';
    var elDoorType = document.getElementById('paramDoorType');
    if (elDoorType) elDoorType.value = state.params.doorType || 'composite_phang';
    var elGrain = document.getElementById('paramGrain');
    if (elGrain) elGrain.value = state.params.grainDir || 'doc';
    var elNote = document.getElementById('paramNote');
    if (elNote) elNote.value = state.params.note || '';
    renderVariablesUI();
    updateAccordionSummaries();
  }

  function getActiveTemplate() {
    return state.templates.find(function (t) { return t.id === state.activeTemplateId; }) || null;
  }

  function buildThumbSvg(tpl) {
    var p = tpl.params || {};
    var w = numOr(p.width, 906);
    var h = numOr(p.height, 2150);
    var shapes = tpl.shapes || [];
    var inner = '<rect x="0" y="0" width="' + w + '" height="' + h + '" fill="#fff" stroke="#334155" stroke-width="' + Math.max(12, w * 0.03) + '"/>';
    shapes.forEach(function (s) {
      var color = (s.job && JOB_META[s.job]) ? JOB_META[s.job].color : '#475569';
      var sw = Math.max(10, w * 0.025);
      if (s.type === 'rect') inner += '<rect x="' + s.x + '" y="' + (h - s.y - s.h) + '" width="' + s.w + '" height="' + s.h + '" fill="none" stroke="' + color + '" stroke-width="' + sw + '"/>';
      else if (s.type === 'line') inner += '<line x1="' + s.x1 + '" y1="' + (h - s.y1) + '" x2="' + s.x2 + '" y2="' + (h - s.y2) + '" stroke="' + color + '" stroke-width="' + sw + '"/>';
      else if (s.type === 'circle') inner += '<circle cx="' + s.cx + '" cy="' + (h - s.cy) + '" r="' + s.r + '" fill="none" stroke="' + color + '" stroke-width="' + sw + '"/>';
    });
    return '<svg viewBox="-20 -20 ' + (w + 40) + ' ' + (h + 40) + '" preserveAspectRatio="xMidYMid meet">' + inner + '</svg>';
  }

  function updateTemplateThumb() {
    var tpl = getActiveTemplate();
    if (tpl) {
      tpl.params = cloneData(state.params);
      tpl.variables = cloneData(state.variables);
      tpl.shapes = cloneData(state.shapes);
      tpl.guides = cloneData(state.guides);
      renderTemplateList();
    }
    if (typeof renderLinesUI === 'function') renderLinesUI();
    if (typeof updateAccordionSummaries === 'function') updateAccordionSummaries();
  }

  function renderTemplateList() {
    var container = document.getElementById('templateList');
    var q = (document.getElementById('tplSearch').value || '').trim().toLowerCase();
    var filtered = state.templates.filter(function (t) {
      return !q || (t.name || '').toLowerCase().indexOf(q) !== -1;
    });
    document.getElementById('templateCount').textContent = state.templates.length + ' mẫu';
    container.innerHTML = filtered.map(function (t) {
      var active = t.id === state.activeTemplateId ? ' active' : '';
      var p = t.params || {};
      return '<div class="tpl-card' + active + '" data-tpl-id="' + t.id + '">' +
        '<div class="tpl-thumb">' + buildThumbSvg(t) + '</div>' +
        '<div class="tpl-meta">' +
          '<div class="tpl-name" title="' + escapeHtml(t.name) + '">' + escapeHtml(t.name) + '</div>' +
          '<div class="tpl-dims">' + numOr(p.width, 906) + '×' + numOr(p.height, 2150) + ' | KB ' + numOr(p.frameDepth, 100) + '</div>' +
        '</div>' +
        '<button type="button" class="tpl-del" data-del-id="' + t.id + '" title="Xóa mẫu">×</button>' +
      '</div>';
    }).join('');

    container.querySelectorAll('.tpl-card').forEach(function (card) {
      card.addEventListener('click', function (e) {
        if (e.target && e.target.getAttribute('data-del-id')) return;
        selectTemplate(card.getAttribute('data-tpl-id'));
      });
    });
    container.querySelectorAll('.tpl-del').forEach(function (btn) {
      btn.addEventListener('click', function (e) {
        e.stopPropagation();
        callRuby('delete_template', btn.getAttribute('data-del-id'));
      });
    });
  }

  function selectTemplate(id) {
    var tpl = state.templates.find(function (t) { return t.id === id; });
    if (!tpl) return;
    state.activeTemplateId = tpl.id;
    var tp = tpl.params || {};
    state.params = {
      width: numOr(tp.width, 906),
      height: numOr(tp.height, 2150),
      thickness: numOr(tp.thickness, 42),
      frameDepth: numOr(tp.frameDepth, 100),
      frameWidth: numOr(tp.frameWidth, 42),
      casingWidth: numOr(tp.casingWidth, 60),
      rebateDepth: numOr(tp.rebateDepth, 15),
      gap: numOr(tp.gap, 3),
      doorType: tp.doorType || 'composite_phang',
      grainDir: tp.grainDir || 'doc',
      note: tp.note || ''
    };
    state.variables = cloneData(Array.isArray(tpl.variables) ? tpl.variables : []);
    state.jobs = cloneData(tpl.jobs || state.jobs);
    state.shapes = cloneData(tpl.shapes || []);
    state.guides = cloneData(tpl.guides || []);
    state.selectedIds = [];
    state.selectedVertex = null;
    state.hiddenJobs = { center: false, inside: false, pocket: false, none: false };
    state.hiddenJobGroups = {};
    state.highlightedGuideId = null;
    state.highlightedShapeId = null;
    state.undoStack = [];
    state.redoStack = [];
    if (!state.guides.length) seedDefaultGuidesIfEmpty();
    else state.guides = state.guides.map(normalizeGuideItem);
    applyFormulasToShapes();
    syncInputsFromState();
    renderTemplateList();
    updateSelectionUI();
    syncFormulaBarForSelection();
    renderActiveJobsPanel();
    renderGuidesUI();
    renderLinesUI();
    updateAccordionSummaries();
    fitView();
  }

  function renderAll() {
    applyFormulasToGuides();
    updateSelectionUI();
    syncFormulaBarForSelection();
    renderActiveJobsPanel();
    renderGuidesUI();
    renderLinesUI();
    updateAccordionSummaries();
    requestDraw();
  }

  document.getElementById('tplSearch').addEventListener('input', renderTemplateList);
  document.getElementById('btnNewTpl').addEventListener('click', function () {
    var newTpl = {
      id: nextId('tpl'),
      name: 'Mẫu Composite Mới ' + (state.templates.length + 1),
      updatedAt: new Date().toISOString().slice(0, 10),
      params: cloneData(state.params),
      variables: cloneData(state.variables),
      jobs: cloneData(state.jobs),
      shapes: [],
      guides: []
    };
    state.templates.unshift(newTpl);
    selectTemplate(newTpl.id);
    showToast('Đã tạo mẫu Composite mới.');
  });

  document.getElementById('btnSaveTpl').addEventListener('click', function () {
    var tpl = getActiveTemplate();
    var payload = {
      id: tpl ? tpl.id : nextId('tpl'),
      name: document.getElementById('paramName').value.trim() || 'Mẫu Composite',
      updatedAt: new Date().toISOString().slice(0, 10),
      params: cloneData(state.params),
      variables: cloneData(state.variables),
      jobs: cloneData(state.jobs),
      shapes: cloneData(state.shapes),
      guides: cloneData(state.guides)
    };
    state.activeTemplateId = payload.id;
    callRuby('save_template', payload);
  });

  document.getElementById('btnImportSU').addEventListener('click', function () { callRuby('import_from_selection'); });
  document.getElementById('btnScanSKP').addEventListener('click', function () { callRuby('import_skp_folder'); });
  document.getElementById('btnImportCAD').addEventListener('click', function () { callRuby('import_cad_file'); });
  document.getElementById('btnApply3D').addEventListener('click', function () {
    applyFormulasToShapes();
    callRuby('apply_door_3d', {
      activeTemplateId: state.activeTemplateId,
      params: state.params,
      variables: state.variables,
      jobs: state.jobs,
      shapes: state.shapes,
      guides: state.guides
    });
  });

  // Ruby -> JS receivers (Protected RESERVED_STRINGS)
  window.mnDoorReceiveLayers = function (layers) {
    state.availableLayers = Array.isArray(layers) ? layers : [];
    var dl = document.getElementById('cncLayerOptions');
    if (dl) {
      dl.innerHTML = state.availableLayers.map(function (l) {
        return '<option value="' + escapeHtml(l) + '"></option>';
      }).join('');
    }
  };

  window.mnDoorReceiveState = function (payload) {
    if (!payload || typeof payload !== 'object') return;
    state.showTags = false;
    var btnTagsEl = document.getElementById('btnToggleTags');
    if (btnTagsEl) btnTagsEl.classList.remove('active');
    if (Array.isArray(payload.layers)) window.mnDoorReceiveLayers(payload.layers);
    if (Array.isArray(payload.templates) && payload.templates.length) {
      state.templates = payload.templates;
      var draft = (payload.draft && typeof payload.draft === 'object') ? payload.draft : null;
      var draftTplId = draft && draft.activeTemplateId ? draft.activeTemplateId : null;
      var targetId = (draftTplId && state.templates.some(function (t) { return t.id === draftTplId; }))
        ? draftTplId
        : ((state.activeTemplateId && state.templates.some(function (t) { return t.id === state.activeTemplateId; }))
          ? state.activeTemplateId
          : state.templates[0].id);
      selectTemplate(targetId);
      if (draft) {
        if (draft.params && typeof draft.params === 'object') {
          var dp = draft.params;
          state.params = {
            width: numOr(dp.width, state.params.width),
            height: numOr(dp.height, state.params.height),
            thickness: numOr(dp.thickness, state.params.thickness),
            frameDepth: numOr(dp.frameDepth, state.params.frameDepth),
            frameWidth: numOr(dp.frameWidth, state.params.frameWidth),
            casingWidth: numOr(dp.casingWidth, state.params.casingWidth),
            rebateDepth: numOr(dp.rebateDepth, state.params.rebateDepth),
            gap: numOr(dp.gap, state.params.gap),
            doorType: dp.doorType || state.params.doorType,
            grainDir: dp.grainDir || state.params.grainDir,
            note: (dp.note !== undefined && dp.note !== null) ? String(dp.note) : state.params.note
          };
        }
        if (Array.isArray(draft.variables)) state.variables = cloneData(draft.variables);
        if (draft.jobs && typeof draft.jobs === 'object') state.jobs = cloneData(draft.jobs);
        if (Array.isArray(draft.shapes)) state.shapes = cloneData(draft.shapes);
        if (Array.isArray(draft.guides)) state.guides = cloneData(draft.guides);
        state.selectedIds = [];
        state.selectedVertex = null;
        state.hiddenJobGroups = {};
        state.highlightedGuideId = null;
        state.highlightedShapeId = null;
        if (!state.guides.length) seedDefaultGuidesIfEmpty();
        else state.guides = state.guides.map(normalizeGuideItem);
        applyFormulasToShapes();
        syncInputsFromState();
        renderTemplateList();
        updateSelectionUI();
        syncFormulaBarForSelection();
        renderActiveJobsPanel();
        renderGuidesUI();
        renderLinesUI();
        updateAccordionSummaries();
        fitView();
      }
    }
  };

  window.mnDoorNotify = function (res) {
    if (!res) return;
    if (Array.isArray(res.templates)) {
      state.templates = res.templates;
      if (res.selectId && state.templates.some(function (t) { return t.id === res.selectId; })) {
        selectTemplate(res.selectId);
      } else if (!getActiveTemplate() && state.templates.length) {
        selectTemplate(state.templates[0].id);
      } else {
        renderTemplateList();
      }
    }
    if (res.message) showToast(res.message, res.ok === false);
  };

  document.addEventListener('visibilitychange', function () {
    state.paused = document.hidden;
    if (!state.paused) requestDraw();
  });
  window.addEventListener('blur', function () { state.paused = true; });
  window.addEventListener('focus', function () { state.paused = false; requestDraw(); });
  window.addEventListener('resize', resizeAllCanvases);

  bindParamInputs();
  bindAccordionAndGuidesEvents();
  setTool('select');
  seedDefaultGuidesIfEmpty();
  renderActiveJobsPanel();
  renderGuidesUI();
  renderLinesUI();
  updateAccordionSummaries();
  resizeAllCanvases();
  fitView();
  window.__signalAppReady();
  setTimeout(window.__signalAppReady, 600);
})();
