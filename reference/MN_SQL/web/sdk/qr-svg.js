(function (root, factory) {
  const api = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = api;
  }
  if (root && typeof root === "object") {
    root.MnQrSvg = api;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  // ISO/IEC 18004 QR Code Generator (Byte mode, ECC Level M, Versions 1..10)
  // Capacity (Level M bytes): V1=14, V2=26, V3=42, V4=62, V5=84, V6=106, V7=122, V8=152, V9=180, V10=213
  const VER_SPECS = [
    null,
    { size: 21, totalBytes: 26, dataBytes: 16, blocks: [[1, 16, 10]], align: [] },
    { size: 25, totalBytes: 44, dataBytes: 28, blocks: [[1, 28, 16]], align: [6, 18] },
    { size: 29, totalBytes: 70, dataBytes: 44, blocks: [[1, 44, 26]], align: [6, 22] },
    { size: 33, totalBytes: 100, dataBytes: 64, blocks: [[2, 32, 18]], align: [6, 26] },
    { size: 37, totalBytes: 134, dataBytes: 86, blocks: [[2, 43, 24]], align: [6, 30] },
    { size: 41, totalBytes: 172, dataBytes: 108, blocks: [[4, 27, 16]], align: [6, 34] },
    { size: 45, totalBytes: 196, dataBytes: 124, blocks: [[4, 31, 18]], align: [6, 22, 38] },
    { size: 49, totalBytes: 242, dataBytes: 154, blocks: [[2, 38, 22], [2, 39, 22]], align: [6, 24, 42] },
    { size: 53, totalBytes: 292, dataBytes: 182, blocks: [[3, 36, 22], [2, 37, 22]], align: [6, 26, 46] },
    { size: 57, totalBytes: 346, dataBytes: 216, blocks: [[4, 43, 26], [1, 44, 26]], align: [6, 28, 50] }
  ];

  // GF(256) with primitive polynomial x^8 + x^4 + x^3 + x^2 + 1 (0x11D)
  const GF_EXP = new Uint8Array(512);
  const GF_LOG = new Uint8Array(256);
  (function initGf() {
    let x = 1;
    for (let i = 0; i < 255; i++) {
      GF_EXP[i] = x;
      GF_LOG[x] = i;
      x <<= 1;
      if (x & 0x100) x ^= 0x11d;
    }
    for (let i = 255; i < 512; i++) {
      GF_EXP[i] = GF_EXP[i - 255];
    }
  })();

  function gfMul(a, b) {
    if (a === 0 || b === 0) return 0;
    return GF_EXP[GF_LOG[a] + GF_LOG[b]];
  }

  function rsGenerator(degree) {
    let poly = [1];
    for (let i = 0; i < degree; i++) {
      const next = new Array(poly.length + 1).fill(0);
      const factor = GF_EXP[i];
      for (let j = 0; j < poly.length; j++) {
        next[j] ^= poly[j];
        next[j + 1] ^= gfMul(poly[j], factor);
      }
      poly = next;
    }
    return poly;
  }

  function rsRemainder(data, ecCount) {
    const gen = rsGenerator(ecCount);
    const res = data.slice().concat(new Array(ecCount).fill(0));
    for (let i = 0; i < data.length; i++) {
      const coef = res[i];
      if (coef !== 0) {
        for (let j = 1; j < gen.length; j++) {
          res[i + j] ^= gfMul(gen[j], coef);
        }
      }
    }
    return res.slice(data.length);
  }

  function utf8Bytes(str) {
    if (typeof TextEncoder !== "undefined") {
      return Array.from(new TextEncoder().encode(String(str)));
    }
    const s = unescape(encodeURIComponent(String(str)));
    const out = [];
    for (let i = 0; i < s.length; i++) out.push(s.charCodeAt(i));
    return out;
  }

  function encodeDataBits(bytes) {
    let ver = 0;
    for (let v = 1; v < VER_SPECS.length; v++) {
      const capBits = VER_SPECS[v].dataBytes * 8;
      const headerBits = v <= 9 ? 12 : 20;
      if (headerBits + bytes.length * 8 <= capBits) {
        ver = v;
        break;
      }
    }
    if (!ver) {
      throw new Error("QR payload exceeds Version 10 M capacity");
    }

    const spec = VER_SPECS[ver];
    const bits = [];
    function pushBits(val, len) {
      for (let i = len - 1; i >= 0; i--) {
        bits.push((val >>> i) & 1);
      }
    }

    // Mode 0100 (Byte), Char count
    pushBits(0b0100, 4);
    pushBits(bytes.length, ver <= 9 ? 8 : 16);
    for (const b of bytes) pushBits(b, 8);

    const maxBits = spec.dataBytes * 8;
    const term = Math.min(4, maxBits - bits.length);
    pushBits(0, term);
    while (bits.length % 8 !== 0) bits.push(0);

    const codewords = [];
    for (let i = 0; i < bits.length; i += 8) {
      let byte = 0;
      for (let j = 0; j < 8; j++) byte = (byte << 1) | bits[i + j];
      codewords.push(byte);
    }

    const pads = [0xec, 0x11];
    let padIdx = 0;
    while (codewords.length < spec.dataBytes) {
      codewords.push(pads[padIdx % 2]);
      padIdx++;
    }

    // Split into RS blocks and interleave
    const dataBlocks = [];
    const ecBlocks = [];
    let offset = 0;
    for (const [count, dc, ec] of spec.blocks) {
      for (let i = 0; i < count; i++) {
        const blk = codewords.slice(offset, offset + dc);
        offset += dc;
        dataBlocks.push(blk);
        ecBlocks.push(rsRemainder(blk, ec));
      }
    }

    const finalBytes = [];
    const maxDc = Math.max(...dataBlocks.map((b) => b.length));
    for (let i = 0; i < maxDc; i++) {
      for (const blk of dataBlocks) {
        if (i < blk.length) finalBytes.push(blk[i]);
      }
    }
    const maxEc = Math.max(...ecBlocks.map((b) => b.length));
    for (let i = 0; i < maxEc; i++) {
      for (const blk of ecBlocks) {
        if (i < blk.length) finalBytes.push(blk[i]);
      }
    }

    return { ver, spec, finalBytes };
  }

  function buildMatrix(ver, spec, finalBytes) {
    const N = spec.size;
    const mod = Array.from({ length: N }, () => new Int8Array(N)); // 0=empty, 1=white, 2=black
    const isFunc = Array.from({ length: N }, () => new Uint8Array(N));

    function setFunc(r, c, dark) {
      if (r < 0 || r >= N || c < 0 || c >= N) return;
      mod[r][c] = dark ? 2 : 1;
      isFunc[r][c] = 1;
    }

    function drawFinder(top, left) {
      for (let r = -1; r <= 7; r++) {
        for (let c = -1; c <= 7; c++) {
          const rr = top + r;
          const cc = left + c;
          if (rr < 0 || rr >= N || cc < 0 || cc >= N) continue;
          const dark =
            r >= 0 &&
            r <= 6 &&
            c >= 0 &&
            c <= 6 &&
            (r === 0 || r === 6 || c === 0 || c === 6 || (r >= 2 && r <= 4 && c >= 2 && c <= 4));
          setFunc(rr, cc, dark);
        }
      }
    }

    drawFinder(0, 0);
    drawFinder(0, N - 7);
    drawFinder(N - 7, 0);

    // Alignment patterns
    const align = spec.align;
    for (let i = 0; i < align.length; i++) {
      for (let j = 0; j < align.length; j++) {
        if ((i === 0 && j === 0) || (i === 0 && j === align.length - 1) || (i === align.length - 1 && j === 0)) {
          continue;
        }
        const cr = align[i];
        const cc = align[j];
        for (let r = -2; r <= 2; r++) {
          for (let c = -2; c <= 2; c++) {
            const dark = Math.max(Math.abs(r), Math.abs(c)) !== 1;
            setFunc(cr + r, cc + c, dark);
          }
        }
      }
    }

    // Timing patterns
    for (let i = 8; i < N - 8; i++) {
      setFunc(6, i, i % 2 === 0);
      setFunc(i, 6, i % 2 === 0);
    }

    // Dark module + reserve format info
    setFunc(N - 8, 8, true);
    for (let i = 0; i < 9; i++) {
      if (i !== 6) {
        if (!isFunc[8][i]) setFunc(8, i, false);
        if (!isFunc[i][8]) setFunc(i, 8, false);
      }
    }
    for (let i = N - 8; i < N; i++) {
      if (!isFunc[8][i]) setFunc(8, i, false);
      if (!isFunc[i][8]) setFunc(i, 8, false);
    }

    // Version info for >= 7
    if (ver >= 7) {
      let rem = ver;
      for (let i = 0; i < 12; i++) rem = (rem << 1) ^ ((rem >>> 11) * 0x1f25);
      const bits = (ver << 12) | rem;
      for (let i = 0; i < 18; i++) {
        const dark = ((bits >>> i) & 1) === 1;
        const a = N - 11 + (i % 3);
        const b = Math.floor(i / 3);
        setFunc(a, b, dark);
        setFunc(b, a, dark);
      }
    }

    // Place data bits zig-zag
    const dataBits = [];
    for (const b of finalBytes) {
      for (let k = 7; k >= 0; k--) dataBits.push((b >>> k) & 1);
    }
    let bitIdx = 0;
    let upward = true;
    for (let right = N - 1; right >= 1; right -= 2) {
      if (right === 6) right = 5;
      for (let step = 0; step < N; step++) {
        const r = upward ? N - 1 - step : step;
        for (let lr = 0; lr < 2; lr++) {
          const c = right - lr;
          if (!isFunc[r][c]) {
            const dark = bitIdx < dataBits.length ? dataBits[bitIdx] === 1 : false;
            bitIdx++;
            mod[r][c] = dark ? 2 : 1;
          }
        }
      }
      upward = !upward;
    }

    // Choose best mask (0..7)
    let bestMask = 0;
    let bestScore = Infinity;
    for (let mask = 0; mask < 8; mask++) {
      const m = mod.map((row) => row.slice());
      applyMaskAndFormat(m, isFunc, N, mask);
      const sc = penaltyScore(m, N);
      if (sc < bestScore) {
        bestScore = sc;
        bestMask = mask;
      }
    }

    applyMaskAndFormat(mod, isFunc, N, bestMask);
    return { size: N, matrix: mod };
  }

  function maskBit(mask, r, c) {
    switch (mask) {
      case 0: return (r + c) % 2 === 0;
      case 1: return r % 2 === 0;
      case 2: return c % 3 === 0;
      case 3: return (r + c) % 3 === 0;
      case 4: return (Math.floor(r / 2) + Math.floor(c / 3)) % 2 === 0;
      case 5: return ((r * c) % 2) + ((r * c) % 3) === 0;
      case 6: return (((r * c) % 2) + ((r * c) % 3)) % 2 === 0;
      default: return (((r + c) % 2) + ((r * c) % 3)) % 2 === 0;
    }
  }

  function applyMaskAndFormat(m, isFunc, N, mask) {
    for (let r = 0; r < N; r++) {
      for (let c = 0; c < N; c++) {
        if (!isFunc[r][c] && maskBit(mask, r, c)) {
          m[r][c] = m[r][c] === 2 ? 1 : 2;
        }
      }
    }
    // Format info for ECC Level M (00) + mask (3 bits)
    const data = (0b00 << 3) | mask;
    let rem = data;
    for (let i = 0; i < 10; i++) rem = (rem << 1) ^ ((rem >>> 9) * 0x537);
    const fmt = ((data << 10) | rem) ^ 0x5412;

    for (let i = 0; i < 6; i++) m[8][i] = ((fmt >>> i) & 1) ? 2 : 1;
    m[8][7] = ((fmt >>> 6) & 1) ? 2 : 1;
    m[8][8] = ((fmt >>> 7) & 1) ? 2 : 1;
    m[7][8] = ((fmt >>> 8) & 1) ? 2 : 1;
    for (let i = 9; i < 15; i++) m[14 - i][8] = ((fmt >>> i) & 1) ? 2 : 1;

    for (let i = 0; i < 8; i++) m[8][N - 1 - i] = ((fmt >>> i) & 1) ? 2 : 1;
    for (let i = 8; i < 15; i++) m[N - 15 + i][8] = ((fmt >>> i) & 1) ? 2 : 1;
    m[N - 8][8] = 2;
  }

  function penaltyScore(m, N) {
    let score = 0;
    for (let r = 0; r < N; r++) {
      let runLen = 1;
      for (let c = 1; c < N; c++) {
        if (m[r][c] === m[r][c - 1]) {
          runLen++;
          if (runLen === 5) score += 3;
          else if (runLen > 5) score += 1;
        } else {
          runLen = 1;
        }
      }
    }
    for (let c = 0; c < N; c++) {
      let runLen = 1;
      for (let r = 1; r < N; r++) {
        if (m[r][c] === m[r - 1][c]) {
          runLen++;
          if (runLen === 5) score += 3;
          else if (runLen > 5) score += 1;
        } else {
          runLen = 1;
        }
      }
    }
    return score;
  }

  function toSvg(text, pxSize) {
    const sizePx = pxSize || 220;
    const bytes = utf8Bytes(text);
    const { ver, spec, finalBytes } = encodeDataBits(bytes);
    const { size, matrix } = buildMatrix(ver, spec, finalBytes);
    const quiet = 4;
    const total = size + quiet * 2;

    let path = "";
    for (let r = 0; r < size; r++) {
      for (let c = 0; c < size; c++) {
        if (matrix[r][c] === 2) {
          path += "M" + (c + quiet) + "," + (r + quiet) + "h1v1h-1z";
        }
      }
    }
    return (
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ' +
      total +
      " " +
      total +
      '" width="' +
      sizePx +
      '" height="' +
      sizePx +
      '" shape-rendering="crispEdges">' +
      '<rect width="100%" height="100%" fill="#ffffff"/>' +
      '<path d="' +
      path +
      '" fill="#000000"/>' +
      "</svg>"
    );
  }

  return { toSvg };
});
