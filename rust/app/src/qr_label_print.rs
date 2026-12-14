//! Offline 80x80mm & 100x100mm square thermal QR sticker sheet generator (`MnQrSvg`).

#![forbid(unsafe_code)]

use mn_gcode_engine::UnitQrLabel;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const QR_SVG_JS: &str = include_str!("../assets/qr-svg.js");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QrLabelSize {
    #[default]
    Size80x80,
    Size100x100,
}

impl QrLabelSize {
    pub fn mm(self) -> u32 {
        match self {
            Self::Size80x80 => 80,
            Self::Size100x100 => 100,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Size80x80 => "80x80",
            Self::Size100x100 => "100x100",
        }
    }

    pub fn display_text(self) -> &'static str {
        match self {
            Self::Size80x80 => "80×80mm",
            Self::Size100x100 => "100×100mm",
        }
    }

    pub fn from_template_dims(w: f64, h: f64) -> Self {
        if w >= 95.0 && h >= 95.0 {
            Self::Size100x100
        } else {
            Self::Size80x80
        }
    }
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
pub fn build_thermal_qr_labels_html(order_code: &str, labels: &[UnitQrLabel]) -> String {
    build_thermal_qr_labels_html_with_size(order_code, labels, QrLabelSize::Size80x80)
}

pub fn build_thermal_qr_labels_html_with_size(
    order_code: &str,
    labels: &[UnitQrLabel],
    initial_size: QrLabelSize,
) -> String {
    let payload_json = serde_json::to_string(labels)
        .unwrap_or_else(|_| "[]".into())
        .replace('<', "\\u003c");
    let safe_title = esc_html(if order_code.trim().is_empty() {
        "DON_MOI"
    } else {
        order_code.trim()
    });
    let init_mm = initial_size.mm();
    let init_tag = initial_size.tag();
    let init_disp = initial_size.display_text();

    format!(
        r#"<!DOCTYPE html>
<html lang="vi">
<head>
  <meta charset="utf-8" />
  <title>In Tem QR {init_disp} - {safe_title}</title>
  <style id="dynPageStyle">@page {{ size: {init_mm}mm {init_mm}mm; margin: 0; }}</style>
  <style>
    * {{ box-sizing: border-box; }}
    body {{ margin: 0; padding: 14px; background: #eef2f6; font-family: 'Segoe UI', Arial, sans-serif; color: #0f172a; }}
    .toolbar {{ max-width: 1080px; margin: 0 auto 14px; background: #fff; border: 1px solid #d5dbe3; border-radius: 10px; padding: 10px 14px; display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; }}
    .size-group {{ display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }}
    .btn {{ border: 0; border-radius: 6px; padding: 8px 14px; font-weight: 700; cursor: pointer; background: #e10009; color: #fff; font-size: 13px; }}
    .btn-sz {{ border: 1px solid #cbd5e1; border-radius: 6px; padding: 7px 12px; font-weight: 700; cursor: pointer; background: #f8fafc; color: #1e293b; font-size: 12.5px; }}
    .btn-sz.active {{ background: #1e3a8a; color: #fff; border-color: #1e3a8a; }}
    .grid {{ max-width: 1080px; margin: 0 auto; display: flex; flex-wrap: wrap; gap: 12px; }}
    .label {{ background: #fff; border: 1px dashed #94a3b8; overflow: hidden; page-break-after: always; break-after: page; }}
    body[data-size="80x80"] .label {{ width: 80mm; height: 80mm; padding: 2.5mm; }}
    body[data-size="100x100"] .label {{ width: 100mm; height: 100mm; padding: 3mm; }}
    .frame {{ border: 0.45mm solid #0f172a; border-radius: 1.5mm; width: 100%; height: 100%; display: flex; flex-direction: column; justify-content: space-between; overflow: hidden; }}
    .hdr {{ display: flex; justify-content: space-between; align-items: center; gap: 2mm; background: #f8fafc; border-bottom: 0.35mm solid #0f172a; padding: 1.5mm 2.2mm; }}
    .hdr-ord {{ font-weight: 800; color: #e10009; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}
    .seq-badge {{ background: #0f172a; color: #fff; font-weight: 800; padding: 0.6mm 1.8mm; border-radius: 1mm; white-space: nowrap; }}
    .subhdr {{ border-bottom: 0.3mm solid #cbd5e1; padding: 1.2mm 2.2mm; display: flex; justify-content: space-between; align-items: baseline; gap: 2mm; }}
    .cust {{ color: #334155; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}
    .door {{ font-weight: 800; color: #0f172a; white-space: nowrap; }}
    .mid {{ flex: 1; display: grid; align-items: center; gap: 2.5mm; padding: 2mm 2.2mm; min-height: 0; }}
    body[data-size="80x80"] .mid {{ grid-template-columns: 33mm 1fr; }}
    body[data-size="100x100"] .mid {{ grid-template-columns: 42mm 1fr; }}
    .qr-box {{ display: flex; flex-direction: column; align-items: center; justify-content: center; }}
    body[data-size="80x80"] .qr-box svg {{ width: 31mm; height: 31mm; display: block; }}
    body[data-size="100x100"] .qr-box svg {{ width: 40mm; height: 40mm; display: block; }}
    .unit-full {{ font-weight: 700; color: #1e3a8a; margin-top: 1mm; text-align: center; word-break: break-all; }}
    .specs {{ display: flex; flex-direction: column; gap: 1.5mm; min-width: 0; }}
    .spec-row {{ border-bottom: 0.25mm dashed #cbd5e1; padding-bottom: 0.8mm; }}
    .spec-lbl {{ color: #64748b; font-weight: 600; display: block; }}
    .spec-val {{ color: #0f172a; font-weight: 800; word-break: break-word; }}
    .stages {{ display: grid; grid-template-columns: repeat(6, 1fr); border-top: 0.35mm solid #0f172a; background: #f8fafc; }}
    .stg {{ text-align: center; font-weight: 700; color: #1e293b; padding: 1.3mm 0.4mm; border-right: 0.25mm solid #cbd5e1; white-space: nowrap; }}
    .stg:last-child {{ border-right: 0; }}
    body[data-size="80x80"] .hdr-ord {{ font-size: 9.5pt; }}
    body[data-size="80x80"] .seq-badge {{ font-size: 9pt; }}
    body[data-size="80x80"] .cust {{ font-size: 8.5pt; }}
    body[data-size="80x80"] .door {{ font-size: 10pt; }}
    body[data-size="80x80"] .unit-full {{ font-size: 7.2pt; }}
    body[data-size="80x80"] .spec-lbl {{ font-size: 7pt; }}
    body[data-size="80x80"] .spec-val {{ font-size: 9pt; }}
    body[data-size="80x80"] .stg {{ font-size: 6.5pt; }}
    body[data-size="100x100"] .hdr-ord {{ font-size: 11.5pt; }}
    body[data-size="100x100"] .seq-badge {{ font-size: 11pt; }}
    body[data-size="100x100"] .cust {{ font-size: 10pt; }}
    body[data-size="100x100"] .door {{ font-size: 12.5pt; }}
    body[data-size="100x100"] .unit-full {{ font-size: 8.5pt; }}
    body[data-size="100x100"] .spec-lbl {{ font-size: 8.5pt; }}
    body[data-size="100x100"] .spec-val {{ font-size: 11pt; }}
    body[data-size="100x100"] .stg {{ font-size: 8pt; }}
    @media print {{
      body {{ background: #fff; padding: 0; }}
      .toolbar {{ display: none !important; }}
      .grid {{ display: block; max-width: none; margin: 0; }}
      .label {{ border: 0; margin: 0; }}
    }}
  </style>
</head>
<body data-size="{init_tag}">
  <div class="toolbar">
    <div>
      <strong id="hdrTitle">TEM QR SẢN XUẤT CHIN HUEI ({init_disp})</strong> · Đơn <strong>{safe_title}</strong> · Tổng <strong>{count}</strong> tem
    </div>
    <div class="size-group">
      <button type="button" id="btn80" class="btn-sz" onclick="window.__setLabelSize('80x80')">Khổ 80×80 mm</button>
      <button type="button" id="btn100" class="btn-sz" onclick="window.__setLabelSize('100x100')">Khổ 100×100 mm</button>
      <button type="button" id="btnPrint" class="btn" onclick="window.print()">🖨 In tất cả tem ({init_disp})</button>
    </div>
  </div>
  <div id="grid" class="grid"></div>
  <script>{QR_SVG_JS}</script>
  <script>
    (function(){{
      var items = {payload_json};
      var orderTitle = {safe_title_json};
      var grid = document.getElementById('grid');
      function esc(t){{ return String(t||'').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;'); }}
      window.__setLabelSize = function(sz){{
        var is100 = (sz === '100x100');
        var mm = is100 ? 100 : 80;
        var disp = is100 ? '100×100mm' : '80×80mm';
        document.body.setAttribute('data-size', is100 ? '100x100' : '80x80');
        document.getElementById('dynPageStyle').textContent = '@page {{ size: ' + mm + 'mm ' + mm + 'mm; margin: 0; }}';
        document.getElementById('hdrTitle').textContent = 'TEM QR SẢN XUẤT CHIN HUEI (' + disp + ')';
        document.getElementById('btnPrint').textContent = '🖨 In tất cả tem (' + disp + ')';
        document.title = 'In Tem QR ' + disp + ' - ' + orderTitle;
        document.getElementById('btn80').classList.toggle('active', !is100);
        document.getElementById('btn100').classList.toggle('active', is100);
      }};
      window.__setLabelSize('{init_tag}');
      function inferDoorType(dc) {{
        var s = String(dc || '').toLowerCase()
          .normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/đ/g, 'd');
        if (s.indexOf('cnc') !== -1 || s.indexOf('huynh') !== -1 || s.indexOf('hut') !== -1 ||
            s.indexOf('thuvien') !== -1 || s.indexOf('tvc') !== -1 || s.indexOf('vom') !== -1 ||
            s.indexOf('kinh') !== -1 || s.indexOf('la sach') !== -1 || s.indexOf('khac') !== -1 ||
            s.indexOf('ranh') !== -1) {{
          return 'cnc';
        }}
        if (s.indexOf('phang') !== -1 || s.indexOf('flush') !== -1) return 'flat';
        return 'cnc';
      }}
      grid.innerHTML = items.map(function(it){{
        var qrVal = it.qr_url || it.unit_code || '';
        var svg = window.MnQrSvg.toSvg(qrVal, 240);
        var parts = String(it.unit_code || '').split('-');
        var seqBadge = parts.length >= 2 ? parts.slice(-2).join('-') : (it.unit_code || '');
        var sheetTag = (it.sheet_no && it.sheet_no > 0) ? (' · Tấm #' + it.sheet_no) : '';
        var isFlat = inferDoorType(it.door_code || '') === 'flat';
        var typeBadge = isFlat ? ' [PHẲNG]' : ' [CNC]';
        var stagesRow = isFlat
          ? '<div class="stages" style="grid-template-columns:repeat(4,1fr);">' +
              '<div class="stg">☐ CẮT TẤM</div>' +
              '<div class="stg">☐ DÁN CẠNH</div>' +
              '<div class="stg">☐ ĐỤC KHÓA</div>' +
              '<div class="stg">☐ ĐÓNG HỘP</div>' +
            '</div>'
          : '<div class="stages">' +
              '<div class="stg">☐ CẮT TẤM</div>' +
              '<div class="stg">☐ DÁN CẠNH</div>' +
              '<div class="stg">☐ K.KHÓA</div>' +
              '<div class="stg">☐ CNC</div>' +
              '<div class="stg">☐ HÚT DA</div>' +
              '<div class="stg">☐ ĐÓNG HỘP</div>' +
            '</div>';
        return '<div class="label"><div class="frame">' +
          '<div class="hdr">' +
            '<div class="hdr-ord">CHIN HUEI · ' + esc(it.order_code || '') + esc(sheetTag) + esc(typeBadge) + '</div>' +
            '<div class="seq-badge">' + esc(seqBadge) + '</div>' +
          '</div>' +
          '<div class="subhdr">' +
            '<div class="cust">KH: ' + esc(it.customer_name || '—') + '</div>' +
            '<div class="door">' + esc(it.door_code || '') + '</div>' +
          '</div>' +
          '<div class="mid">' +
            '<div class="qr-box">' + svg + '<div class="unit-full">' + esc(it.unit_code || '') + '</div></div>' +
            '<div class="specs">' +
              '<div class="spec-row"><span class="spec-lbl">KT Cánh</span><span class="spec-val">' + esc(it.dims_text || '—') + '</span></div>' +
              '<div class="spec-row"><span class="spec-lbl">Mã màu</span><span class="spec-val">' + esc(it.color_code || '—') + '</span></div>' +
              '<div class="spec-row"><span class="spec-lbl">Hướng mở</span><span class="spec-val">' + esc(it.open_dir || '—') + '</span></div>' +
              '<div class="spec-row" style="border-bottom:0;"><span class="spec-lbl">Loại khóa</span><span class="spec-val">' + esc(it.lock_type || '—') + '</span></div>' +
            '</div>' +
          '</div>' +
          stagesRow +
        '</div></div>';
      }}).join('');
    }})();
  </script>
</body>
</html>"#,
        count = labels.len(),
        safe_title_json = serde_json::to_string(if order_code.trim().is_empty() {
            "DON_MOI"
        } else {
            order_code.trim()
        })
        .unwrap_or_else(|_| "\"DON_MOI\"".into()),
    )
}

pub fn open_qr_labels_in_browser_with_size(
    order_code: &str,
    labels: &[UnitQrLabel],
    size: QrLabelSize,
) -> Result<PathBuf, String> {
    if labels.is_empty() {
        return Err("Chưa có dữ liệu tem QR nào để in.".into());
    }
    let safe_code: String = if order_code.trim().is_empty() {
        "CHINHUEI".into()
    } else {
        order_code
            .trim()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect()
    };
    let path = std::env::temp_dir().join(format!("ChinHuei_QR_Labels_{safe_code}_{}.html", size.tag()));
    let html = build_thermal_qr_labels_html_with_size(order_code, labels, size);
    fs::write(&path, html.as_bytes()).map_err(|e| format!("Không ghi được file tem QR: {e}"))?;

    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", path.to_string_lossy().as_ref()]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("xdg-open").arg(&path).spawn();
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thermal_qr_html_embeds_page_size_and_all_labels() {
        let labels = vec![
            UnitQrLabel {
                unit_code: "CH-01-D01-01/02".into(),
                qr_url: "https://example.workers.dev/s/UABC123".into(),
                order_code: "CH-01".into(),
                customer_name: "Anh <Nam>".into(),
                door_code: "CH-PHANG-02".into(),
                dims_text: "800×2150mm".into(),
                color_code: "W20".into(),
                open_dir: "Trái".into(),
                lock_type: "Khóa tròn".into(),
                sheet_no: 2,
            },
            UnitQrLabel {
                unit_code: "CH-01-D01-02/02".into(),
                qr_url: "https://example.workers.dev/s/UABC456".into(),
                order_code: "CH-01".into(),
                customer_name: "Anh <Nam>".into(),
                door_code: "CH-PHANG-02".into(),
                dims_text: "800×2150mm".into(),
                color_code: "W20".into(),
                open_dir: "Trái".into(),
                lock_type: "Khóa tròn".into(),
                sheet_no: 0,
            },
        ];
        let html80 = build_thermal_qr_labels_html("CH-01", &labels);
        assert!(html80.contains("@page { size: 80mm 80mm; margin: 0; }"));
        assert!(html80.contains("data-size=\"80x80\""));
        assert!(html80.contains("CH-01-D01-01/02"));
        assert!(html80.contains("https://example.workers.dev/s/UABC456"));
        assert!(html80.contains("MnQrSvg"));

        let html100 = build_thermal_qr_labels_html_with_size("CH-01", &labels, QrLabelSize::Size100x100);
        assert!(html100.contains("@page { size: 100mm 100mm; margin: 0; }"));
        assert!(html100.contains("data-size=\"100x100\""));
        assert_eq!(QrLabelSize::from_template_dims(100.0, 100.0), QrLabelSize::Size100x100);
        assert_eq!(QrLabelSize::from_template_dims(80.0, 80.0), QrLabelSize::Size80x80);
    }
}
