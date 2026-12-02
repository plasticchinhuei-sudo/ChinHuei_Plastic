// Verbatim pure functions extracted from door_studio.js (MN_Door_0.0.2)
// Thin string/flat-arg wrappers only where napi bridging requires scalar inputs/outputs.

const MN_JOB_TOKENS = { center: 'line', inside: 'in', pocket: 'pocket' };

export function evaluateFormula(source, varsJson) {
  const vars = varsJson ? JSON.parse(varsJson) : {};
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
  function hasKey(obj, k) {
    return Object.prototype.hasOwnProperty.call(obj, k);
  }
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

export function stripVnAccents(str) {
  return String(str || '')
    .replace(/Đ/g, 'D')
    .replace(/đ/g, 'd')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '');
}

export function fmtJobDepth(val) {
  var n = Number(val);
  if (!Number.isFinite(n) || n < 0) n = 0;
  var r = Math.round(n * 100) / 100;
  return r === 0 ? '0' : String(r);
}

export function parseToolSpec(toolStr) {
  var raw = String(toolStr || '').trim();
  if (!raw) return JSON.stringify({ prefix: 'Door', toolToken: 'T1', cleanTool: 'T1' });

  var mT = raw.match(/^t[\s\-_]*(\d+)$/i);
  if (mT) {
    var tTok = 'T' + Number(mT[1]);
    return JSON.stringify({ prefix: 'Door', toolToken: tTok, cleanTool: tTok });
  }

  var mD = raw.match(/^(?:d[\s\-_]*)?(\d+(?:\.\d+)?)\s*(?:mm)?$/i);
  if (mD) {
    var dTok = 'D' + fmtJobDepth(Number(mD[1]));
    return JSON.stringify({ prefix: 'Door', toolToken: dTok, cleanTool: dTok });
  }

  var ascii = stripVnAccents(raw);
  var parts = ascii.split(/[^A-Za-z0-9.]+/).filter(function (p) { return !!p; });
  if (parts.length >= 2) {
    var tail = parts[parts.length - 1];
    if (/^(t\d+|d\d+(?:\.\d+)?)$/i.test(tail)) {
      var pref2 = parts.slice(0, parts.length - 1).join('').replace(/\./g, '') || 'Door';
      var tok2 = tail.charAt(0).toUpperCase() + tail.slice(1);
      return JSON.stringify({ prefix: pref2, toolToken: tok2, cleanTool: raw });
    }
  }

  var pref = ascii.replace(/[^A-Za-z0-9]/g, '') || 'Door';
  return JSON.stringify({ prefix: pref, toolToken: '', cleanTool: raw });
}

export function buildMnDesignLayerName(toolStr, jobKey, depthVal) {
  var action = MN_JOB_TOKENS[jobKey] || 'line';
  var spec = JSON.parse(parseToolSpec(toolStr));
  var dp = (depthVal === null || depthVal === undefined || depthVal === '' || !Number.isFinite(Number(depthVal))) ? 0 : Number(depthVal);
  return 'MN_' + spec.prefix + '_' + action + '_' + spec.toolToken + 'S' + fmtJobDepth(dp);
}

export function computeArcGeometry(x1, y1, x2, y2, bulge) {
  var dx = x2 - x1;
  var dy = y2 - y1;
  var chord = Math.hypot(dx, dy);
  if (chord < 0.01 || Math.abs(bulge) < 0.01) return 'null';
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
  return JSON.stringify({ cx: cx, cy: cy, r: r, a1: a1, a2: a2, aMid: aMid, midX: midArcX, midY: midArcY });
}

export function calcBulge(x1, y1, x2, y2, x3, y3) {
  var dx = x2 - x1;
  var dy = y2 - y1;
  var len = Math.hypot(dx, dy);
  if (len < 0.01) return 0;
  return (x3 - (x1 + x2) / 2) * (-dy / len) + (y3 - (y1 + y2) / 2) * (dx / len);
}

export function segIntersectsBox(x1, y1, x2, y2, minX, minY, maxX, maxY) {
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

export function distToSegment(px, py, x1, y1, x2, y2) {
  var vx = x2 - x1;
  var vy = y2 - y1;
  var len2 = vx * vx + vy * vy;
  if (len2 === 0) return Math.hypot(px - x1, py - y1);
  var t = Math.max(0, Math.min(1, ((px - x1) * vx + (py - y1) * vy) / len2));
  return Math.hypot(px - (x1 + t * vx), py - (y1 + t * vy));
}
