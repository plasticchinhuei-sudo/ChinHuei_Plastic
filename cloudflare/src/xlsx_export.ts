// Zero-dependency OOXML (.xlsx) client exporter for ChinHuei Composite Factory Order Form.
// Embedded into order_ui.ts <script>; avoids backticks and template interpolation (${...}).

export const ORDER_XLSX_CLIENT_JS = String.raw`
var __xlsxCrcTable = null;
function __xlsxCrc32(bytes) {
  if (!__xlsxCrcTable) {
    __xlsxCrcTable = new Uint32Array(256);
    for (var i = 0; i < 256; i++) {
      var c = i;
      for (var k = 0; k < 8; k++) {
        c = (c & 1) ? (0xedb88320 ^ (c >>> 1)) : (c >>> 1);
      }
      __xlsxCrcTable[i] = c >>> 0;
    }
  }
  var crc = 0xffffffff;
  for (var j = 0; j < bytes.length; j++) {
    crc = __xlsxCrcTable[(crc ^ bytes[j]) & 0xff] ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function __xlsxZipStore(entries) {
  var enc = new TextEncoder();
  var parts = [];
  var central = [];
  var offset = 0;
  for (var i = 0; i < entries.length; i++) {
    var nameBytes = enc.encode(entries[i].name);
    var data = typeof entries[i].data === 'string' ? enc.encode(entries[i].data) : entries[i].data;
    var crc = __xlsxCrc32(data);
    var lfh = new Uint8Array(30 + nameBytes.length);
    var lv = new DataView(lfh.buffer);
    lv.setUint32(0, 0x04034b50, true);
    lv.setUint16(4, 20, true);
    lv.setUint16(6, 0x0800, true);
    lv.setUint16(8, 0, true);
    lv.setUint16(10, 0, true);
    lv.setUint16(12, 0x5421, true);
    lv.setUint32(14, crc, true);
    lv.setUint32(18, data.length, true);
    lv.setUint32(22, data.length, true);
    lv.setUint16(26, nameBytes.length, true);
    lv.setUint16(28, 0, true);
    lfh.set(nameBytes, 30);
    parts.push(lfh, data);

    var cdh = new Uint8Array(46 + nameBytes.length);
    var cv = new DataView(cdh.buffer);
    cv.setUint32(0, 0x02014b50, true);
    cv.setUint16(4, 20, true);
    cv.setUint16(6, 20, true);
    cv.setUint16(8, 0x0800, true);
    cv.setUint16(10, 0, true);
    cv.setUint16(12, 0, true);
    cv.setUint16(14, 0x5421, true);
    cv.setUint32(16, crc, true);
    cv.setUint32(20, data.length, true);
    cv.setUint32(24, data.length, true);
    cv.setUint16(28, nameBytes.length, true);
    cv.setUint16(30, 0, true);
    cv.setUint16(32, 0, true);
    cv.setUint16(34, 0, true);
    cv.setUint16(36, 0, true);
    cv.setUint32(38, 0, true);
    cv.setUint32(42, offset, true);
    cdh.set(nameBytes, 46);
    central.push(cdh);

    offset += lfh.length + data.length;
  }
  var cdSize = 0;
  for (var c = 0; c < central.length; c++) cdSize += central[c].length;
  var eocd = new Uint8Array(22);
  var ev = new DataView(eocd.buffer);
  ev.setUint32(0, 0x06054b50, true);
  ev.setUint16(4, 0, true);
  ev.setUint16(6, 0, true);
  ev.setUint16(8, entries.length, true);
  ev.setUint16(10, entries.length, true);
  ev.setUint32(12, cdSize, true);
  ev.setUint32(16, offset, true);
  ev.setUint16(20, 0, true);

  var total = offset + cdSize + eocd.length;
  var out = new Uint8Array(total);
  var pos = 0;
  for (var p = 0; p < parts.length; p++) { out.set(parts[p], pos); pos += parts[p].length; }
  for (var q = 0; q < central.length; q++) { out.set(central[q], pos); pos += central[q].length; }
  out.set(eocd, pos);
  return out;
}

function __xlsxXmlEsc(s) {
  return String(s == null ? '' : s)
    .replace(/[\x00-\x08\x0B\x0C\x0E-\x1F]/g, '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function __xlsxNumOrDef(v, def) {
  if (v === undefined || v === null || v === '') return def;
  var n = Number(v);
  return isFinite(n) && n >= 0 ? n : def;
}

function __xlsxOptNum(v) {
  if (v === undefined || v === null || v === '') return null;
  var n = Number(v);
  return isFinite(n) && n >= 0 ? n : null;
}

function __xlsxColName(idx1) {
  var s = '';
  var n = idx1;
  while (n > 0) {
    var rem = (n - 1) % 26;
    s = String.fromCharCode(65 + rem) + s;
    n = Math.floor((n - 1) / 26);
  }
  return s;
}

function buildCompositeOrderXlsx(order) {
  var d7 = __xlsxNumOrDef(order.frame_thick, 27);
  var d8 = __xlsxNumOrDef(order.tech_gap, 7);
  var d9 = __xlsxNumOrDef(order.floor_gap, 10);
  var d10 = __xlsxNumOrDef(order.hinge_gap, 4);
  var d11 = __xlsxNumOrDef(order.lock_gap, 4);
  var deductW = 2 * (d7 + d8) + d10 + d11;
  var deductH = d7 + d8 + d9;

  var items = Array.isArray(order.items) && order.items.length > 0 ? order.items : [];
  var rowCount = Math.max(items.length, 1);
  var lastItemRow = 13 + rowCount;
  var totalRow = lastItemRow + 1;
  var sec4Row = totalRow + 2;
  var drawStartRow = totalRow + 3;
  var drawEndRow = totalRow + 4;
  var sigTitleRow = totalRow + 6;
  var sigSubRow = totalRow + 7;
  var sigBoxRow = totalRow + 8;
  var sigNameRow = totalRow + 9;
  var commitRow = totalRow + 10;

  var merges = [
    'B2:E2', 'F2:P2',
    'B4:P4',
    'B5:C5', 'D5:F5', 'G5:H5', 'I5:K5', 'N5:P5',
    'B6:C6', 'D6:F6', 'G6:H6', 'I6:K6', 'M6:P6',
    'G7:I7', 'J7:P7',
    'G8:I8', 'J8:P8',
    'G9:I9', 'J9:P9',
    'G10:I10', 'J10:P10',
    'G11:I11', 'J11:P11',
    'B12:B13', 'C12:C13', 'D12:F12', 'G12:H12', 'I12:I13', 'J12:J13', 'K12:K13', 'L12:L13', 'M12:P12',
    'B' + totalRow + ':I' + totalRow,
    'K' + totalRow + ':P' + totalRow,
    'B' + sec4Row + ':P' + sec4Row,
    'B' + drawStartRow + ':P' + drawEndRow,
    'B' + sigTitleRow + ':E' + sigTitleRow, 'F' + sigTitleRow + ':J' + sigTitleRow, 'K' + sigTitleRow + ':P' + sigTitleRow,
    'B' + sigSubRow + ':E' + sigSubRow, 'F' + sigSubRow + ':J' + sigSubRow, 'K' + sigSubRow + ':P' + sigSubRow,
    'B' + sigBoxRow + ':E' + sigBoxRow, 'F' + sigBoxRow + ':J' + sigBoxRow, 'K' + sigBoxRow + ':P' + sigBoxRow,
    'B' + sigNameRow + ':E' + sigNameRow, 'F' + sigNameRow + ':J' + sigNameRow, 'K' + sigNameRow + ':P' + sigNameRow,
    'B' + commitRow + ':P' + commitRow
  ];

  var stylesXml =
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' +
    '<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">' +
    '<numFmts count="1"><numFmt numFmtId="164" formatCode="#,##0.##"/></numFmts>' +
    '<fonts count="19">' +
      '<font><sz val="10"/><color rgb="FF1F2937"/><name val="Arial"/></font>' +
      '<font><b/><sz val="13"/><color rgb="FFFFFFFF"/><name val="Arial"/></font>' +
      '<font><b/><sz val="15"/><color rgb="FFFFFFFF"/><name val="Arial"/></font>' +
      '<font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Arial"/></font>' +
      '<font><b/><sz val="10"/><color rgb="FF1E3989"/><name val="Arial"/></font>' +
      '<font><b/><sz val="14"/><color rgb="FF26334C"/><name val="Arial"/></font>' +
      '<font><b/><sz val="12"/><color rgb="FFFF0000"/><name val="Arial"/></font>' +
      '<font><b/><sz val="13"/><color rgb="FF0000FF"/><name val="Arial"/></font>' +
      '<font><b/><sz val="11"/><color rgb="FF144C99"/><name val="Arial"/></font>' +
      '<font><b/><sz val="10"/><color rgb="FFFF0000"/><name val="Arial"/></font>' +
      '<font><i/><sz val="8"/><color rgb="FF667284"/><name val="Arial"/></font>' +
      '<font><b/><sz val="10"/><color rgb="FFFFFFFF"/><name val="Arial"/></font>' +
      '<font><b/><sz val="14"/><color rgb="FF111827"/><name val="Arial"/></font>' +
      '<font><b/><sz val="10"/><color rgb="FF1B4486"/><name val="Arial"/></font>' +
      '<font><b/><sz val="14"/><color rgb="FF1E3989"/><name val="Arial"/></font>' +
      '<font><b/><i/><sz val="10"/><color rgb="FF465469"/><name val="Arial"/></font>' +
      '<font><i/><sz val="9"/><color rgb="FF63748A"/><name val="Arial"/></font>' +
      '<font><b/><sz val="10"/><color rgb="FF1E293A"/><name val="Arial"/></font>' +
      '<font><b/><sz val="10"/><color rgb="FF111827"/><name val="Arial"/></font>' +
    '</fonts>' +
    '<fills count="12">' +
      '<fill><patternFill patternType="none"/></fill>' +
      '<fill><patternFill patternType="gray125"/></fill>' +
      '<fill><patternFill patternType="solid"><fgColor rgb="FF10365D"/></patternFill></fill>' +
      '<fill><patternFill patternType="solid"><fgColor rgb="FF2B4B7D"/></patternFill></fill>' +
      '<fill><patternFill patternType="solid"><fgColor rgb="FF1B365D"/></patternFill></fill>' +
      '<fill><patternFill patternType="solid"><fgColor rgb="FFF0F5F8"/></patternFill></fill>' +
      '<fill><patternFill patternType="solid"><fgColor rgb="FFEDF2F9"/></patternFill></fill>' +
      '<fill><patternFill patternType="solid"><fgColor rgb="FF23466D"/></patternFill></fill>' +
      '<fill><patternFill patternType="solid"><fgColor rgb="FFF8F9FB"/></patternFill></fill>' +
      '<fill><patternFill patternType="solid"><fgColor rgb="FFFFFBEB"/></patternFill></fill>' +
      '<fill><patternFill patternType="solid"><fgColor rgb="FFFFF2CC"/></patternFill></fill>' +
      '<fill><patternFill patternType="solid"><fgColor rgb="FFF2F2F2"/></patternFill></fill>' +
    '</fills>' +
    '<borders count="3">' +
      '<border><left/><right/><top/><bottom/><diagonal/></border>' +
      '<border><left style="thin"><color rgb="FFCCD6E0"/></left><right style="thin"><color rgb="FFCCD6E0"/></right><top style="thin"><color rgb="FFCCD6E0"/></top><bottom style="thin"><color rgb="FFCCD6E0"/></bottom><diagonal/></border>' +
      '<border><left style="thin"><color rgb="FFCCD6E0"/></left><right style="thin"><color rgb="FFCCD6E0"/></right><top style="thin"><color rgb="FF10365D"/></top><bottom style="medium"><color rgb="FF10365D"/></bottom><diagonal/></border>' +
    '</borders>' +
    '<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>' +
    '<cellXfs count="37">' +
      '<xf numFmtId="0" fontId="0" fillId="0" borderId="0"/>' +
      '<xf numFmtId="0" fontId="1" fillId="2" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="2" fillId="3" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="3" fillId="4" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="4" fillId="5" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="5" fillId="6" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="6" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="18" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="7" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="164" fontId="5" fillId="6" borderId="1" applyNumberFormat="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="8" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="9" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>' +
      '<xf numFmtId="164" fontId="4" fillId="0" borderId="1" applyNumberFormat="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>' +
      '<xf numFmtId="164" fontId="6" fillId="0" borderId="1" applyNumberFormat="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="10" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="18" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="11" fillId="7" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="18" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="18" fillId="10" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="164" fontId="12" fillId="0" borderId="1" applyNumberFormat="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>' +
      '<xf numFmtId="164" fontId="12" fillId="0" borderId="1" applyNumberFormat="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="9" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="13" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="164" fontId="12" fillId="0" borderId="1" applyNumberFormat="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>' +
      '<xf numFmtId="164" fontId="12" fillId="9" borderId="1" applyNumberFormat="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="18" fillId="5" borderId="2" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>' +
      '<xf numFmtId="164" fontId="14" fillId="5" borderId="2" applyNumberFormat="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="15" fillId="8" borderId="2" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="11" fillId="7" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="16" fillId="8" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="17" fillId="5" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>' +
      '<xf numFmtId="0" fontId="16" fillId="8" borderId="2" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>' +
      '<xf numFmtId="0" fontId="0" fillId="11" borderId="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>' +
    '</cellXfs>' +
    '<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>' +
    '</styleSheet>';

  var rowMap = {};
  function putCell(r, cIdx, xml) {
    if (!rowMap[r]) rowMap[r] = {};
    rowMap[r][cIdx] = xml;
  }
  function cStr(r, cIdx, val, styleId) {
    var ref = __xlsxColName(cIdx) + r;
    var txt = __xlsxXmlEsc(val);
    putCell(r, cIdx, '<c r="' + ref + '" t="inlineStr" s="' + styleId + '"><is><t xml:space="preserve">' + txt + '</t></is></c>');
  }
  function cBlank(r, cIdx, styleId) {
    var ref = __xlsxColName(cIdx) + r;
    putCell(r, cIdx, '<c r="' + ref + '" s="' + styleId + '"/>');
  }
  function cNum(r, cIdx, num, styleId) {
    var ref = __xlsxColName(cIdx) + r;
    putCell(r, cIdx, '<c r="' + ref + '" s="' + styleId + '"><v>' + Number(num) + '</v></c>');
  }
  function cFormulaNum(r, cIdx, formula, cachedVal, styleId) {
    var ref = __xlsxColName(cIdx) + r;
    var fEsc = __xlsxXmlEsc(formula);
    if (cachedVal === null || cachedVal === undefined || cachedVal === '') {
      putCell(r, cIdx, '<c r="' + ref + '" t="str" s="' + styleId + '"><f>' + fEsc + '</f><v/></c>');
    } else {
      putCell(r, cIdx, '<c r="' + ref + '" s="' + styleId + '"><f>' + fEsc + '</f><v>' + Number(cachedVal) + '</v></c>');
    }
  }
  function cFormulaStr(r, cIdx, formula, cachedStr, styleId) {
    var ref = __xlsxColName(cIdx) + r;
    var fEsc = __xlsxXmlEsc(formula);
    var vEsc = __xlsxXmlEsc(cachedStr || '');
    putCell(r, cIdx, '<c r="' + ref + '" t="str" s="' + styleId + '"><f>' + fEsc + '</f><v>' + vEsc + '</v></c>');
  }
  function styleRange(r1, c1, r2, c2, styleId) {
    for (var rr = r1; rr <= r2; rr++) {
      for (var cc = c1; cc <= c2; cc++) {
        if (!rowMap[rr] || !rowMap[rr][cc]) cBlank(rr, cc, styleId);
      }
    }
  }

  var totalQty = 0;
  for (var qi = 0; qi < items.length; qi++) totalQty += Math.max(0, Number(items[qi].qty) || 0);

  // Row 2: Title Banner
  cStr(2, 2, 'CÔNG TY CỔ PHẦN CÔNG NGHỆ NHỰA CHIN HUEI', 1);
  styleRange(2, 2, 2, 5, 1);
  cStr(2, 6, 'ĐƠN ĐẶT HÀNG & YÊU CẦU SẢN XUẤT CỬA COMPOSITE', 2);
  styleRange(2, 6, 2, 16, 2);

  // Row 4: Section I
  cStr(4, 2, 'I. THÔNG TIN CHUNG ĐƠN HÀNG & THÔNG SỐ KỸ THUẬT', 3);
  styleRange(4, 2, 4, 16, 3);

  // Row 5
  cStr(5, 2, 'Tên khách hàng:', 4); styleRange(5, 2, 5, 3, 4);
  cStr(5, 4, order.customer_name || '', 5); styleRange(5, 4, 5, 6, 5);
  cStr(5, 7, 'Mã đơn hàng:', 4); styleRange(5, 7, 5, 8, 4);
  cStr(5, 9, order.order_code || '', 6); styleRange(5, 9, 5, 11, 6);
  cStr(5, 12, 'Ngày lập đơn:', 4);
  cStr(5, 13, order.order_date || '', 7);
  cStr(5, 14, 'Dự kiến giao hàng: ' + (order.delivery_date || ''), 8); styleRange(5, 14, 5, 16, 8);

  // Row 6
  cStr(6, 2, 'Tổng số lượng:', 4); styleRange(6, 2, 6, 3, 4);
  cFormulaNum(6, 4, 'J' + totalRow, totalQty, 9); styleRange(6, 4, 6, 6, 9);
  cStr(6, 7, 'Độ dày tường:', 4); styleRange(6, 7, 6, 8, 4);
  cStr(6, 9, order.wall_thickness_note || '', 7); styleRange(6, 9, 6, 11, 7);
  cStr(6, 12, 'Loại khung bao:', 4);
  cStr(6, 13, order.frame_type_note || '', 7); styleRange(6, 13, 6, 16, 7);

  // Rows 7..11: 5 Tech params + formula legends + optional project/phone/address/note
  var techRows = [
    [1, 'Độ dày khung bao tiêu chuẩn', d7, 'Khung trên & 2 đứng'],
    [2, 'Khe hở kỹ thuật (con bọ)', d8, 'Khe hở bọ và kỹ thuật'],
    [3, 'Độ hở nền hoàn thiện tiêu chuẩn', d9, 'Khe hở chân cánh'],
    [4, 'Độ hở khe bản lề', d10, 'Khe hở mép bản lề'],
    [5, 'Độ hở mồm khóa', d11, 'Khe hở mép mồm khóa']
  ];
  for (var ti = 0; ti < techRows.length; ti++) {
    var rr = 7 + ti;
    var isRedTech = ti === 1;
    cNum(rr, 2, techRows[ti][0], 10);
    cStr(rr, 3, techRows[ti][1], isRedTech ? 12 : 11);
    cNum(rr, 4, techRows[ti][2], isRedTech ? 14 : 13);
    cStr(rr, 5, 'mm', 15);
    cStr(rr, 6, techRows[ti][3], 15);
  }
  cStr(7, 7, 'Tiêu chuẩn trừ cao cánh:', 4); styleRange(7, 7, 7, 9, 4);
  cFormulaStr(
    7,
    10,
    '"Cao cánh = Cao ô chờ - "&($D$7+$D$8+$D$9)&" mm (Khung "&($D$7+$D$8)&" + Hở chân "&$D$9&")"',
    'Cao cánh = Cao ô chờ - ' + deductH + ' mm (Khung ' + (d7 + d8) + ' + Hở chân ' + d9 + ')',
    16
  );
  styleRange(7, 10, 7, 16, 16);

  cStr(8, 7, 'Tiêu chuẩn trừ rộng cánh:', 4); styleRange(8, 7, 8, 9, 4);
  cFormulaStr(
    8,
    10,
    '"Rộng cánh = Rộng ô chờ - "&(2*($D$7+$D$8)+$D$10+$D$11)&" mm (2 Khung "&(2*($D$7+$D$8))&" + Hở lề "&$D$10&" + Hở khóa "&$D$11&")"',
    'Rộng cánh = Rộng ô chờ - ' + deductW + ' mm (2 Khung ' + (2 * (d7 + d8)) + ' + Hở lề ' + d10 + ' + Hở khóa ' + d11 + ')',
    16
  );
  styleRange(8, 10, 8, 16, 16);

  // G9:I11 & J9:P11 clean blank matching factory Excel sheet (contact fields live in toolbar)
  styleRange(9, 7, 11, 9, 4);
  styleRange(9, 10, 11, 16, 20);

  // Rows 12..13: 2-tier Table Header B..P
  cStr(12, 2, 'STT', 17);
  cStr(12, 3, 'Tên sản phẩm', 17);
  cStr(12, 4, 'KÍCH THƯỚC Ô CHỜ (KHÁCH HÀNG)', 17);
  cStr(12, 7, 'KÍCH THƯỚC CÁNH SẢN XUẤT', 17);
  cStr(12, 9, 'MÃ MÀU', 17);
  cStr(12, 10, 'SỐ LƯỢNG BỘ', 17);
  cStr(12, 11, 'HƯỚNG MỞ', 17);
  cStr(12, 12, 'LOẠI KHÓA (CHỈ KHOAN LỖ KHÓA)', 17);
  cStr(12, 13, 'QUY CÁCH VẬT TƯ SẢN XUẤT', 17);
  cStr(13, 4, 'Rộng (mm)', 17);
  cStr(13, 5, 'Cao (mm)', 17);
  cStr(13, 6, 'Dày tường (mm)', 17);
  cStr(13, 7, 'Rộng cánh (mm)', 17);
  cStr(13, 8, 'Cao cánh (mm)', 17);
  cStr(13, 13, 'Khổ tấm Hinoki', 17);
  cStr(13, 14, 'Loại khung bao', 17);
  cStr(13, 15, 'Khung dài +30mm', 17);
  cStr(13, 16, 'Khung ngắn', 17);
  styleRange(12, 2, 13, 16, 17);

  // Rows 14..lastItemRow
  for (var idx = 0; idx < rowCount; idx++) {
    var r = 14 + idx;
    var it = items[idx] || {};
    var openW = __xlsxNumOrDef(it.opening_w, 0);
    var openH = __xlsxNumOrDef(it.opening_h, 0);
    var wallT = __xlsxNumOrDef(it.wall_thick, 0);
    var qty = __xlsxNumOrDef(it.qty, 0);
    var leafW = openW > 0 ? Math.max(0, Math.round((openW - deductW) * 10) / 10) : null;
    var leafH = openH > 0 ? Math.max(0, Math.round((openH - deductH) * 10) / 10) : null;
    var boardStr = (openW <= 0 || leafW === null || leafW <= 0) ? '' : (leafW <= 720 ? 'Khổ 725' : leafW <= 835 ? 'Khổ 840' : leafW <= 950 ? 'Khổ 960' : 'Ngoại cỡ');
    var frameStr = wallT <= 0 ? '' : (wallT <= 115 ? 'Khung 100' : wallT <= 145 ? 'Khung 122' : wallT <= 185 ? 'Khung 160' : wallT <= 260 ? 'Khung 202' : 'Đặt riêng');
    var oOv = __xlsxOptNum(it.frame_long_override);
    var pOv = __xlsxOptNum(it.frame_short_override);
    var oAuto = openH > 0 ? Math.round((openH - d8 + 30) * 10) / 10 : null;
    var pAuto = openW > 0 ? Math.round((openW - 2 * d8) * 10) / 10 : null;

    cNum(r, 2, idx + 1, 18);
    cStr(r, 3, it.door_code || '', idx === 0 ? 19 : 36);
    if (openW > 0) cNum(r, 4, openW, 21); else cBlank(r, 4, 21);
    if (openH > 0) cNum(r, 5, openH, 21); else cBlank(r, 5, 21);
    if (wallT > 0) cNum(r, 6, wallT, 21); else cBlank(r, 6, 21);

    cFormulaNum(r, 7, 'IF(AND(ISNUMBER(D' + r + '),D' + r + '>0),D' + r + '-(2*($D$7+$D$8)+$D$10+$D$11),"")', leafW, 21);
    cFormulaNum(r, 8, 'IF(AND(ISNUMBER(E' + r + '),E' + r + '>0),E' + r + '-($D$7+$D$8+$D$9),"")', leafH, 21);

    cStr(r, 9, it.color_code || '', 22);
    if (qty > 0) cNum(r, 10, qty, 22); else cBlank(r, 10, 22);
    cStr(r, 11, it.open_dir || '', 23);
    cStr(r, 12, it.lock_type || '', 24);

    cFormulaStr(r, 13, 'IF(OR(G' + r + '="",G' + r + '<=0),"",IF(G' + r + '<=720,"Khổ 725",IF(G' + r + '<=835,"Khổ 840",IF(G' + r + '<=950,"Khổ 960","Ngoại cỡ"))))', boardStr, 25);
    cFormulaStr(r, 14, 'IF(OR(F' + r + '="",F' + r + '<=0),"",IF(F' + r + '<=115,"Khung 100",IF(F' + r + '<=145,"Khung 122",IF(F' + r + '<=185,"Khung 160",IF(F' + r + '<=260,"Khung 202","Đặt riêng")))))', frameStr, 25);

    if (oOv !== null) {
      cNum(r, 15, oOv, 27);
    } else {
      cFormulaNum(r, 15, 'IF(AND(ISNUMBER(E' + r + '),E' + r + '>0),E' + r + '-$D$8+30,"")', oAuto, 26);
    }
    if (pOv !== null) {
      cNum(r, 16, pOv, 27);
    } else {
      cFormulaNum(r, 16, 'IF(AND(ISNUMBER(D' + r + '),D' + r + '>0),D' + r + '-$D$8*2,"")', pAuto, 26);
    }
  }

  // Total Row (R27)
  cStr(totalRow, 2, 'TỔNG CỘNG', 28);
  styleRange(totalRow, 2, totalRow, 9, 28);
  cFormulaNum(totalRow, 10, 'SUM(J14:J' + lastItemRow + ')', totalQty, 29);
  styleRange(totalRow, 11, totalRow, 16, 28);

  // Section IV (R29-R31)
  cStr(sec4Row, 2, 'IV. KHÔNG GIAN BẢN VẼ KỸ THUẬT & MẶT CẮT CHI TIẾT (BẢN VẼ SẢN XUẤT)', 3);
  styleRange(sec4Row, 2, sec4Row, 16, 3);
  var drawText = order.drawing_note || ('Xem file bản vẽ kỹ thuật chi tiết đính kèm (Bản vẽ bóc tách kết cấu cánh, khung bao, nẹp và vị trí tim khóa - Mã ĐH: ' + (order.order_code || '') + ')');
  cStr(drawStartRow, 2, drawText, 30);
  styleRange(drawStartRow, 2, drawEndRow, 16, 30);

  // Signatures (R33-R37 boxed)
  cStr(sigTitleRow, 2, 'LẬP BIỂU (PREPARED BY)', 31);
  cStr(sigTitleRow, 6, 'BỘ PHẬN SẢN XUẤT (PRODUCTION DEPT)', 31);
  cStr(sigTitleRow, 11, 'PHÊ DUYỆT (APPROVED BY)', 31);
  styleRange(sigTitleRow, 2, sigTitleRow, 16, 31);

  cStr(sigSubRow, 2, '(Ký, ghi rõ họ tên)', 32);
  cStr(sigSubRow, 6, '(Ký, ghi rõ họ tên)', 32);
  cStr(sigSubRow, 11, '(Ký, đóng dấu phê duyệt)', 32);
  styleRange(sigSubRow, 2, sigSubRow, 16, 32);

  styleRange(sigBoxRow, 2, sigBoxRow, 16, 33);

  cStr(sigNameRow, 2, order.prepared_by || 'Người lập biểu', 34);
  cStr(sigNameRow, 6, order.production_by || 'Bộ phận sản xuất', 34);
  cStr(sigNameRow, 11, order.approved_by || 'Tổng Giám đốc - LU KUO CHANG', 34);
  styleRange(sigNameRow, 2, sigNameRow, 16, 34);

  cStr(commitRow, 2, 'Đơn đặt hàng và yêu cầu sản xuất nội bộ đã đối chiếu kỹ thuật. Bộ phận sản xuất cam kết gia công đúng tiêu chuẩn và chất lượng xuất xưởng.', 35);
  styleRange(commitRow, 2, commitRow, 16, 35);

  var rowNums = Object.keys(rowMap).map(Number).sort(function (a, b) { return a - b; });
  var sheetDataXml = '';
  for (var ri = 0; ri < rowNums.length; ri++) {
    var rn = rowNums[ri];
    var cols = Object.keys(rowMap[rn]).map(Number).sort(function (a, b) { return a - b; });
    var ht = rn === 2 ? ' ht="26" customHeight="1"' : rn === 4 ? ' ht="20" customHeight="1"' : (rn >= 5 && rn <= 11) ? ' ht="18" customHeight="1"' : rn === 12 ? ' ht="22" customHeight="1"' : rn === 13 ? ' ht="28" customHeight="1"' : (rn >= 14 && rn <= lastItemRow) ? ' ht="34" customHeight="1"' : (rn === sigBoxRow) ? ' ht="44" customHeight="1"' : (rn >= drawStartRow && rn <= drawEndRow) ? ' ht="22" customHeight="1"' : ' ht="20" customHeight="1"';
    sheetDataXml += '<row r="' + rn + '"' + ht + '>';
    for (var ci = 0; ci < cols.length; ci++) {
      sheetDataXml += rowMap[rn][cols[ci]];
    }
    sheetDataXml += '</row>';
  }

  var colsXml =
    '<cols>' +
      '<col min="1" max="1" width="2.7" customWidth="1"/>' +
      '<col min="2" max="2" width="11.6" customWidth="1"/>' +
      '<col min="3" max="3" width="33.4" customWidth="1"/>' +
      '<col min="4" max="8" width="12.5" customWidth="1"/>' +
      '<col min="9" max="9" width="19.7" customWidth="1"/>' +
      '<col min="10" max="16" width="12.5" customWidth="1"/>' +
    '</cols>';

  var mergeXml = '<mergeCells count="' + merges.length + '">' +
    merges.map(function (m) { return '<mergeCell ref="' + m + '"/>'; }).join('') +
    '</mergeCells>';

  var sheet1Xml =
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' +
    '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">' +
    '<sheetPr><pageSetUpPr fitToPage="1"/></sheetPr>' +
    '<dimension ref="B2:P' + commitRow + '"/>' +
    '<sheetViews><sheetView workbookViewId="0"/></sheetViews>' +
    '<sheetFormatPr defaultRowHeight="20"/>' +
    colsXml +
    '<sheetData>' + sheetDataXml + '</sheetData>' +
    mergeXml +
    '<pageMargins left="0.3" right="0.3" top="0.4" bottom="0.4" header="0.2" footer="0.2"/>' +
    '<pageSetup paperSize="9" orientation="landscape" fitToWidth="1" fitToHeight="0"/>' +
    '</worksheet>';

  var contentTypesXml =
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' +
    '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">' +
      '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>' +
      '<Default Extension="xml" ContentType="application/xml"/>' +
      '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>' +
      '<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>' +
      '<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>' +
    '</Types>';

  var rootRelsXml =
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' +
    '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">' +
      '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>' +
    '</Relationships>';

  var workbookXml =
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' +
    '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">' +
      '<sheets><sheet name="Don_Hang_Composite" sheetId="1" r:id="rId1"/></sheets>' +
      '<calcPr calcId="191029" fullCalcOnLoad="1"/>' +
    '</workbook>';

  var wbRelsXml =
    '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' +
    '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">' +
      '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>' +
      '<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>' +
    '</Relationships>';

  return __xlsxZipStore([
    { name: '[Content_Types].xml', data: contentTypesXml },
    { name: '_rels/.rels', data: rootRelsXml },
    { name: 'xl/workbook.xml', data: workbookXml },
    { name: 'xl/_rels/workbook.xml.rels', data: wbRelsXml },
    { name: 'xl/styles.xml', data: stylesXml },
    { name: 'xl/worksheets/sheet1.xml', data: sheet1Xml }
  ]);
}

function downloadCompositeOrderXlsx(order) {
  var bytes = buildCompositeOrderXlsx(order);
  var blob = new Blob([bytes], { type: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet' });
  var safeCode = String(order.order_code || 'CHINHUEI').replace(/[^A-Za-z0-9._-]+/g, '_');
  var fname = 'DON_HANG_CUA_COMPOSITE_' + safeCode + '.xlsx';
  var url = URL.createObjectURL(blob);
  var a = document.createElement('a');
  a.href = url;
  a.download = fname;
  document.body.appendChild(a);
  a.click();
  setTimeout(function () {
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  }, 500);
}
`;
