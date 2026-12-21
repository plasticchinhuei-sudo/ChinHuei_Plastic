//! Zero-dependency OOXML (.xlsx) exporter for ChinHuei Composite Factory Order Form.

#![forbid(unsafe_code)]

use super::{CloudOrder, compute_item_specs};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                0xedb8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    crc ^ 0xffff_ffff
}

pub(crate) fn zip_store(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::with_capacity(16_384);
    let mut central = Vec::with_capacity(1024);

    for &(name, data) in entries {
        let name_bytes = name.as_bytes();
        let offset = out.len() as u32;
        let crc = crc32_ieee(data);
        let size = data.len() as u32;
        let name_len = name_bytes.len() as u16;

        // Local File Header (STORE method = 0, UTF-8 flag = 0x0800)
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0x0800u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0x5421u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central Directory Header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x5421u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let entry_count = entries.len() as u16;
    out.extend_from_slice(&central);

    // End of Central Directory
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let code = ch as u32;
        if code < 0x20 && code != 0x09 && code != 0x0a && code != 0x0d {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

fn col_name(idx1: usize) -> String {
    let mut s = String::new();
    let mut n = idx1;
    while n > 0 {
        let rem = (n - 1) % 26;
        s.insert(0, (b'A' + rem as u8) as char);
        n = (n - 1) / 26;
    }
    s
}

fn fmt_num(v: f64) -> String {
    let rounded = (v * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < 1e-6 {
        format!("{}", rounded.round() as i64)
    } else {
        format!("{rounded}")
    }
}

struct SheetBuilder {
    rows: BTreeMap<usize, BTreeMap<usize, String>>,
}

impl SheetBuilder {
    fn new() -> Self {
        Self {
            rows: BTreeMap::new(),
        }
    }

    fn put(&mut self, r: usize, c: usize, xml: String) {
        self.rows.entry(r).or_default().insert(c, xml);
    }

    fn c_str(&mut self, r: usize, c: usize, val: &str, style: u8) {
        let rref = format!("{}{}", col_name(c), r);
        let esc = xml_escape(val);
        self.put(
            r,
            c,
            format!(
                r#"<c r="{rref}" t="inlineStr" s="{style}"><is><t xml:space="preserve">{esc}</t></is></c>"#
            ),
        );
    }

    fn c_blank(&mut self, r: usize, c: usize, style: u8) {
        let rref = format!("{}{}", col_name(c), r);
        self.put(r, c, format!(r#"<c r="{rref}" s="{style}"/>"#));
    }

    fn c_num(&mut self, r: usize, c: usize, num: f64, style: u8) {
        let rref = format!("{}{}", col_name(c), r);
        let v = fmt_num(num);
        self.put(
            r,
            c,
            format!(r#"<c r="{rref}" s="{style}"><v>{v}</v></c>"#),
        );
    }

    fn c_formula_num(&mut self, r: usize, c: usize, formula: &str, cached: Option<f64>, style: u8) {
        let rref = format!("{}{}", col_name(c), r);
        let f_esc = xml_escape(formula);
        match cached {
            Some(val) => {
                let v = fmt_num(val);
                self.put(
                    r,
                    c,
                    format!(r#"<c r="{rref}" s="{style}"><f>{f_esc}</f><v>{v}</v></c>"#),
                );
            }
            None => {
                self.put(
                    r,
                    c,
                    format!(r#"<c r="{rref}" t="str" s="{style}"><f>{f_esc}</f><v/></c>"#),
                );
            }
        }
    }

    fn c_formula_str(&mut self, r: usize, c: usize, formula: &str, cached: &str, style: u8) {
        let rref = format!("{}{}", col_name(c), r);
        let f_esc = xml_escape(formula);
        let v_esc = xml_escape(cached);
        self.put(
            r,
            c,
            format!(r#"<c r="{rref}" t="str" s="{style}"><f>{f_esc}</f><v>{v_esc}</v></c>"#),
        );
    }

    fn style_range(&mut self, r1: usize, c1: usize, r2: usize, c2: usize, style: u8) {
        for r in r1..=r2 {
            for c in c1..=c2 {
                let exists = self.rows.get(&r).is_some_and(|cols| cols.contains_key(&c));
                if !exists {
                    self.c_blank(r, c, style);
                }
            }
        }
    }
}

pub fn build_composite_order_xlsx(order: &CloudOrder) -> Vec<u8> {
    let d7 = order.frame_thick.max(0.0);
    let d8 = order.tech_gap.max(0.0);
    let d9 = order.floor_gap.max(0.0);
    let d10 = order.hinge_gap.max(0.0);
    let d11 = order.lock_gap.max(0.0);
    let deduct_w = 2.0 * (d7 + d8) + d10 + d11;
    let deduct_h = d7 + d8 + d9;

    let row_count = order.items.len().max(1);
    let last_item_row = 13 + row_count;
    let total_row = last_item_row + 1;
    let sec4_row = total_row + 2;
    let draw_start_row = total_row + 3;
    let draw_end_row = total_row + 4;
    let sig_title_row = total_row + 6;
    let sig_sub_row = total_row + 7;
    let sig_box_row = total_row + 8;
    let sig_name_row = total_row + 9;
    let commit_row = total_row + 10;

    let merges = [
        "B2:E2".to_string(),
        "F2:P2".to_string(),
        "B4:P4".to_string(),
        "B5:C5".to_string(),
        "D5:F5".to_string(),
        "G5:H5".to_string(),
        "I5:K5".to_string(),
        "N5:P5".to_string(),
        "B6:C6".to_string(),
        "D6:F6".to_string(),
        "G6:H6".to_string(),
        "I6:K6".to_string(),
        "M6:P6".to_string(),
        "G7:I7".to_string(),
        "J7:P7".to_string(),
        "G8:I8".to_string(),
        "J8:P8".to_string(),
        "G9:I9".to_string(),
        "J9:P9".to_string(),
        "G10:I10".to_string(),
        "J10:P10".to_string(),
        "G11:I11".to_string(),
        "J11:P11".to_string(),
        "B12:B13".to_string(),
        "C12:C13".to_string(),
        "D12:F12".to_string(),
        "G12:H12".to_string(),
        "I12:I13".to_string(),
        "J12:J13".to_string(),
        "K12:K13".to_string(),
        "L12:L13".to_string(),
        "M12:P12".to_string(),
        format!("B{total_row}:I{total_row}"),
        format!("K{total_row}:P{total_row}"),
        format!("B{sec4_row}:P{sec4_row}"),
        format!("B{draw_start_row}:P{draw_end_row}"),
        format!("B{sig_title_row}:E{sig_title_row}"),
        format!("F{sig_title_row}:J{sig_title_row}"),
        format!("K{sig_title_row}:P{sig_title_row}"),
        format!("B{sig_sub_row}:E{sig_sub_row}"),
        format!("F{sig_sub_row}:J{sig_sub_row}"),
        format!("K{sig_sub_row}:P{sig_sub_row}"),
        format!("B{sig_box_row}:E{sig_box_row}"),
        format!("F{sig_box_row}:J{sig_box_row}"),
        format!("K{sig_box_row}:P{sig_box_row}"),
        format!("B{sig_name_row}:E{sig_name_row}"),
        format!("F{sig_name_row}:J{sig_name_row}"),
        format!("K{sig_name_row}:P{sig_name_row}"),
        format!("B{commit_row}:P{commit_row}"),
    ];

    let mut sb = SheetBuilder::new();
    let total_qty: f64 = order.items.iter().map(|i| i.qty.max(0.0)).sum();

    // Row 2: Banner
    sb.c_str(2, 2, "CÔNG TY CỔ PHẦN CÔNG NGHỆ NHỰA CHIN HUEI", 1);
    sb.style_range(2, 2, 2, 5, 1);
    sb.c_str(2, 6, "ĐƠN ĐẶT HÀNG & YÊU CẦU SẢN XUẤT CỬA COMPOSITE", 2);
    sb.style_range(2, 6, 2, 16, 2);

    // Row 4: Section I
    sb.c_str(4, 2, "I. THÔNG TIN CHUNG ĐƠN HÀNG & THÔNG SỐ KỸ THUẬT", 3);
    sb.style_range(4, 2, 4, 16, 3);

    // Row 5
    sb.c_str(5, 2, "Tên khách hàng:", 4);
    sb.style_range(5, 2, 5, 3, 4);
    sb.c_str(5, 4, order.customer_name.trim(), 5);
    sb.style_range(5, 4, 5, 6, 5);
    sb.c_str(5, 7, "Mã đơn hàng:", 4);
    sb.style_range(5, 7, 5, 8, 4);
    sb.c_str(5, 9, order.order_code.trim(), 6);
    sb.style_range(5, 9, 5, 11, 6);
    sb.c_str(5, 12, "Ngày lập đơn:", 4);
    sb.c_str(5, 13, order.order_date.trim(), 7);
    sb.c_str(5, 14, &format!("Dự kiến giao hàng: {}", order.delivery_date.trim()), 8);
    sb.style_range(5, 14, 5, 16, 8);

    // Row 6
    sb.c_str(6, 2, "Tổng số lượng:", 4);
    sb.style_range(6, 2, 6, 3, 4);
    sb.c_formula_num(6, 4, &format!("J{total_row}"), Some(total_qty), 9);
    sb.style_range(6, 4, 6, 6, 9);
    sb.c_str(6, 7, "Độ dày tường:", 4);
    sb.style_range(6, 7, 6, 8, 4);
    sb.c_str(6, 9, order.wall_thickness_note.trim(), 7);
    sb.style_range(6, 9, 6, 11, 7);
    sb.c_str(6, 12, "Loại khung bao:", 4);
    sb.c_str(6, 13, order.frame_type_note.trim(), 7);
    sb.style_range(6, 13, 6, 16, 7);

    // Rows 7..11: 5 Tech Params
    let tech_rows = [
        (1.0, "Độ dày khung bao tiêu chuẩn", d7, "Khung trên & 2 đứng"),
        (2.0, "Khe hở kỹ thuật (con bọ)", d8, "Khe hở bọ và kỹ thuật"),
        (3.0, "Độ hở nền hoàn thiện tiêu chuẩn", d9, "Khe hở chân cánh"),
        (4.0, "Độ hở khe bản lề", d10, "Khe hở mép bản lề"),
        (5.0, "Độ hở mồm khóa", d11, "Khe hở mép mồm khóa"),
    ];
    for (idx, (stt, name, val, desc)) in tech_rows.iter().enumerate() {
        let r = 7 + idx;
        let is_red_tech = idx == 1;
        sb.c_num(r, 2, *stt, 10);
        sb.c_str(r, 3, name, if is_red_tech { 12 } else { 11 });
        sb.c_num(r, 4, *val, if is_red_tech { 14 } else { 13 });
        sb.c_str(r, 5, "mm", 15);
        sb.c_str(r, 6, desc, 15);
    }

    sb.c_str(7, 7, "Tiêu chuẩn trừ cao cánh:", 4);
    sb.style_range(7, 7, 7, 9, 4);
    sb.c_formula_str(
        7,
        10,
        r#""Cao cánh = Cao ô chờ - "&($D$7+$D$8+$D$9)&" mm (Khung "&($D$7+$D$8)&" + Hở chân "&$D$9&")""#,
        &format!(
            "Cao cánh = Cao ô chờ - {} mm (Khung {} + Hở chân {})",
            fmt_num(deduct_h),
            fmt_num(d7 + d8),
            fmt_num(d9)
        ),
        16,
    );
    sb.style_range(7, 10, 7, 16, 16);

    sb.c_str(8, 7, "Tiêu chuẩn trừ rộng cánh:", 4);
    sb.style_range(8, 7, 8, 9, 4);
    sb.c_formula_str(
        8,
        10,
        r#""Rộng cánh = Rộng ô chờ - "&(2*($D$7+$D$8)+$D$10+$D$11)&" mm (2 Khung "&(2*($D$7+$D$8))&" + Hở lề "&$D$10&" + Hở khóa "&$D$11&")""#,
        &format!(
            "Rộng cánh = Rộng ô chờ - {} mm (2 Khung {} + Hở lề {} + Hở khóa {})",
            fmt_num(deduct_w),
            fmt_num(2.0 * (d7 + d8)),
            fmt_num(d10),
            fmt_num(d11)
        ),
        16,
    );
    sb.style_range(8, 10, 8, 16, 16);

    // G9:I11 & J9:P11 clean blank matching factory Excel sheet (contact fields live in toolbar)
    sb.style_range(9, 7, 11, 9, 4);
    sb.style_range(9, 10, 11, 16, 20);

    // Rows 12..13: 2-tier Table Header
    sb.c_str(12, 2, "STT", 17);
    sb.c_str(12, 3, "Tên sản phẩm", 17);
    sb.c_str(12, 4, "KÍCH THƯỚC Ô CHỜ (KHÁCH HÀNG)", 17);
    sb.c_str(12, 7, "KÍCH THƯỚC CÁNH SẢN XUẤT", 17);
    sb.c_str(12, 9, "MÃ MÀU", 17);
    sb.c_str(12, 10, "SỐ LƯỢNG BỘ", 17);
    sb.c_str(12, 11, "HƯỚNG MỞ", 17);
    sb.c_str(12, 12, "LOẠI KHÓA (CHỈ KHOAN LỖ KHÓA)", 17);
    sb.c_str(12, 13, "QUY CÁCH VẬT TƯ SẢN XUẤT", 17);
    sb.c_str(13, 4, "Rộng (mm)", 17);
    sb.c_str(13, 5, "Cao (mm)", 17);
    sb.c_str(13, 6, "Dày tường (mm)", 17);
    sb.c_str(13, 7, "Rộng cánh (mm)", 17);
    sb.c_str(13, 8, "Cao cánh (mm)", 17);
    sb.c_str(13, 13, "Khổ tấm Hinoki", 17);
    sb.c_str(13, 14, "Loại khung bao", 17);
    sb.c_str(13, 15, "Khung dài +30mm", 17);
    sb.c_str(13, 16, "Khung ngắn", 17);
    sb.style_range(12, 2, 13, 16, 17);

    // Rows 14..last_item_row
    for idx in 0..row_count {
        let r = 14 + idx;
        let door_style = if idx == 0 { 19 } else { 36 };
        if let Some(item_orig) = order.items.get(idx) {
            let mut item = item_orig.clone();
            compute_item_specs(order, &mut item);

            sb.c_num(r, 2, (idx + 1) as f64, 18);
            sb.c_str(r, 3, item.door_code.trim(), door_style);
            if item.opening_w > 0.0 {
                sb.c_num(r, 4, item.opening_w, 21);
            } else {
                sb.c_blank(r, 4, 21);
            }
            if item.opening_h > 0.0 {
                sb.c_num(r, 5, item.opening_h, 21);
            } else {
                sb.c_blank(r, 5, 21);
            }
            if item.wall_thick > 0.0 {
                sb.c_num(r, 6, item.wall_thick, 21);
            } else {
                sb.c_blank(r, 6, 21);
            }

            let leaf_w_opt = (item.opening_w > 0.0).then_some(item.leaf_w);
            let leaf_h_opt = (item.opening_h > 0.0).then_some(item.leaf_h);
            sb.c_formula_num(
                r,
                7,
                &format!(r#"IF(AND(ISNUMBER(D{r}),D{r}>0),D{r}-(2*($D$7+$D$8)+$D$10+$D$11),"")"#),
                leaf_w_opt,
                21,
            );
            sb.c_formula_num(
                r,
                8,
                &format!(r#"IF(AND(ISNUMBER(E{r}),E{r}>0),E{r}-($D$7+$D$8+$D$9),"")"#),
                leaf_h_opt,
                21,
            );

            sb.c_str(r, 9, item.color_code.trim(), 22);
            if item.qty > 0.0 {
                sb.c_num(r, 10, item.qty, 22);
            } else {
                sb.c_blank(r, 10, 22);
            }
            sb.c_str(r, 11, item.open_dir.trim(), 23);
            sb.c_str(r, 12, item.lock_type.trim(), 24);

            sb.c_formula_str(
                r,
                13,
                &format!(
                    r#"IF(OR(G{r}="",G{r}<=0),"",IF(G{r}<=720,"Khổ 725",IF(G{r}<=835,"Khổ 840",IF(G{r}<=950,"Khổ 960","Ngoại cỡ"))))"#
                ),
                &item.board_size,
                25,
            );
            sb.c_formula_str(
                r,
                14,
                &format!(
                    r#"IF(OR(F{r}="",F{r}<=0),"",IF(F{r}<=115,"Khung 100",IF(F{r}<=145,"Khung 122",IF(F{r}<=185,"Khung 160",IF(F{r}<=260,"Khung 202","Đặt riêng")))))"#
                ),
                &item.frame_type,
                25,
            );

            if let Some(ov) = item.frame_long_override {
                sb.c_num(r, 15, ov, 27);
            } else {
                let cached = (item.opening_h > 0.0).then_some(item.frame_long);
                sb.c_formula_num(
                    r,
                    15,
                    &format!(r#"IF(AND(ISNUMBER(E{r}),E{r}>0),E{r}-$D$8+30,"")"#),
                    cached,
                    26,
                );
            }

            if let Some(ov) = item.frame_short_override {
                sb.c_num(r, 16, ov, 27);
            } else {
                let cached = (item.opening_w > 0.0).then_some(item.frame_short);
                sb.c_formula_num(
                    r,
                    16,
                    &format!(r#"IF(AND(ISNUMBER(D{r}),D{r}>0),D{r}-$D$8*2,"")"#),
                    cached,
                    26,
                );
            }
        } else {
            sb.c_num(r, 2, (idx + 1) as f64, 18);
            sb.style_range(r, 3, r, 16, 20);
            sb.c_blank(r, 3, door_style);
        }
    }

    // Total Row (R27)
    sb.c_str(total_row, 2, "TỔNG CỘNG", 28);
    sb.style_range(total_row, 2, total_row, 9, 28);
    sb.c_formula_num(
        total_row,
        10,
        &format!("SUM(J14:J{last_item_row})"),
        Some(total_qty),
        29,
    );
    sb.style_range(total_row, 11, total_row, 16, 28);

    // Section IV (R29-R31)
    sb.c_str(
        sec4_row,
        2,
        "IV. KHÔNG GIAN BẢN VẼ KỸ THUẬT & MẶT CẮT CHI TIẾT (BẢN VẼ SẢN XUẤT)",
        3,
    );
    sb.style_range(sec4_row, 2, sec4_row, 16, 3);

    let draw_text = if order.drawing_note.trim().is_empty() {
        format!(
            "Xem file bản vẽ kỹ thuật chi tiết đính kèm (Bản vẽ bóc tách kết cấu cánh, khung bao, nẹp và vị trí tim khóa - Mã ĐH: {})",
            order.order_code.trim()
        )
    } else {
        order.drawing_note.trim().to_string()
    };
    sb.c_str(draw_start_row, 2, &draw_text, 30);
    sb.style_range(draw_start_row, 2, draw_end_row, 16, 30);

    // Signatures (R33-R37 boxed)
    sb.c_str(sig_title_row, 2, "LẬP BIỂU (PREPARED BY)", 31);
    sb.c_str(sig_title_row, 6, "BỘ PHẬN SẢN XUẤT (PRODUCTION DEPT)", 31);
    sb.c_str(sig_title_row, 11, "PHÊ DUYỆT (APPROVED BY)", 31);
    sb.style_range(sig_title_row, 2, sig_title_row, 16, 31);

    sb.c_str(sig_sub_row, 2, "(Ký, ghi rõ họ tên)", 32);
    sb.c_str(sig_sub_row, 6, "(Ký, ghi rõ họ tên)", 32);
    sb.c_str(sig_sub_row, 11, "(Ký, đóng dấu phê duyệt)", 32);
    sb.style_range(sig_sub_row, 2, sig_sub_row, 16, 32);

    sb.style_range(sig_box_row, 2, sig_box_row, 16, 33);

    sb.c_str(
        sig_name_row,
        2,
        if order.prepared_by.trim().is_empty() {
            "Người lập biểu"
        } else {
            order.prepared_by.trim()
        },
        34,
    );
    sb.c_str(
        sig_name_row,
        6,
        if order.production_by.trim().is_empty() {
            "Bộ phận sản xuất"
        } else {
            order.production_by.trim()
        },
        34,
    );
    sb.c_str(
        sig_name_row,
        11,
        if order.approved_by.trim().is_empty() {
            "Tổng Giám đốc - LU KUO CHANG"
        } else {
            order.approved_by.trim()
        },
        34,
    );
    sb.style_range(sig_name_row, 2, sig_name_row, 16, 34);

    sb.c_str(
        commit_row,
        2,
        "Đơn đặt hàng và yêu cầu sản xuất nội bộ đã đối chiếu kỹ thuật. Bộ phận sản xuất cam kết gia công đúng tiêu chuẩn và chất lượng xuất xưởng.",
        35,
    );
    sb.style_range(commit_row, 2, commit_row, 16, 35);

    let mut sheet_data = String::with_capacity(8192);
    for (rn, cols) in &sb.rows {
        let ht = if *rn == 2 {
            r#" ht="26" customHeight="1""#
        } else if *rn == 4 {
            r#" ht="20" customHeight="1""#
        } else if *rn >= 5 && *rn <= 11 {
            r#" ht="18" customHeight="1""#
        } else if *rn == 12 {
            r#" ht="22" customHeight="1""#
        } else if *rn == 13 {
            r#" ht="28" customHeight="1""#
        } else if *rn >= 14 && *rn <= last_item_row {
            r#" ht="34" customHeight="1""#
        } else if *rn == sig_box_row {
            r#" ht="44" customHeight="1""#
        } else if *rn >= draw_start_row && *rn <= draw_end_row {
            r#" ht="22" customHeight="1""#
        } else {
            r#" ht="20" customHeight="1""#
        };
        let _ = write!(sheet_data, r#"<row r="{rn}"{ht}>"#);
        for cell_xml in cols.values() {
            sheet_data.push_str(cell_xml);
        }
        sheet_data.push_str("</row>");
    }

    let mut merge_xml = format!(r#"<mergeCells count="{}">"#, merges.len());
    for m in &merges {
        let _ = write!(merge_xml, r#"<mergeCell ref="{m}"/>"#);
    }
    merge_xml.push_str("</mergeCells>");

    let sheet1_xml = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
            r#"<sheetPr><pageSetUpPr fitToPage="1"/></sheetPr>"#,
            r#"<dimension ref="B2:P{commit_row}"/>"#,
            r#"<sheetViews><sheetView workbookViewId="0"/></sheetViews>"#,
            r#"<sheetFormatPr defaultRowHeight="20"/>"#,
            r#"<cols>"#,
            r#"<col min="1" max="1" width="2.7" customWidth="1"/>"#,
            r#"<col min="2" max="2" width="11.6" customWidth="1"/>"#,
            r#"<col min="3" max="3" width="33.4" customWidth="1"/>"#,
            r#"<col min="4" max="8" width="12.5" customWidth="1"/>"#,
            r#"<col min="9" max="9" width="19.7" customWidth="1"/>"#,
            r#"<col min="10" max="16" width="12.5" customWidth="1"/>"#,
            r#"</cols>"#,
            r#"<sheetData>{sheet_data}</sheetData>"#,
            r#"{merge_xml}"#,
            r#"<pageMargins left="0.3" right="0.3" top="0.4" bottom="0.4" header="0.2" footer="0.2"/>"#,
            r#"<pageSetup paperSize="9" orientation="landscape" fitToWidth="1" fitToHeight="0"/>"#,
            r#"</worksheet>"#
        ),
        commit_row = commit_row,
        sheet_data = sheet_data,
        merge_xml = merge_xml
    );

    let styles_xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
        "<numFmts count=\"1\"><numFmt numFmtId=\"164\" formatCode=\"#,##0.##\"/></numFmts>",
        r#"<fonts count="19">"#,
        r#"<font><sz val="10"/><color rgb="FF1F2937"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="13"/><color rgb="FFFFFFFF"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="15"/><color rgb="FFFFFFFF"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="10"/><color rgb="FF1E3989"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="14"/><color rgb="FF26334C"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="12"/><color rgb="FFFF0000"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="13"/><color rgb="FF0000FF"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="11"/><color rgb="FF144C99"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="10"/><color rgb="FFFF0000"/><name val="Arial"/></font>"#,
        r#"<font><i/><sz val="8"/><color rgb="FF667284"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="10"/><color rgb="FFFFFFFF"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="14"/><color rgb="FF111827"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="10"/><color rgb="FF1B4486"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="14"/><color rgb="FF1E3989"/><name val="Arial"/></font>"#,
        r#"<font><b/><i/><sz val="10"/><color rgb="FF465469"/><name val="Arial"/></font>"#,
        r#"<font><i/><sz val="9"/><color rgb="FF63748A"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="10"/><color rgb="FF1E293A"/><name val="Arial"/></font>"#,
        r#"<font><b/><sz val="10"/><color rgb="FF111827"/><name val="Arial"/></font>"#,
        r#"</fonts>"#,
        r#"<fills count="12">"#,
        r#"<fill><patternFill patternType="none"/></fill>"#,
        r#"<fill><patternFill patternType="gray125"/></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FF10365D"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FF2B4B7D"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FF1B365D"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FFF0F5F8"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FFEDF2F9"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FF23466D"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FFF8F9FB"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FFFFFBEB"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FFFFF2CC"/></patternFill></fill>"#,
        r#"<fill><patternFill patternType="solid"><fgColor rgb="FFF2F2F2"/></patternFill></fill>"#,
        r#"</fills>"#,
        r#"<borders count="3">"#,
        r#"<border><left/><right/><top/><bottom/><diagonal/></border>"#,
        r#"<border><left style="thin"><color rgb="FFCCD6E0"/></left><right style="thin"><color rgb="FFCCD6E0"/></right><top style="thin"><color rgb="FFCCD6E0"/></top><bottom style="thin"><color rgb="FFCCD6E0"/></bottom><diagonal/></border>"#,
        r#"<border><left style="thin"><color rgb="FFCCD6E0"/></left><right style="thin"><color rgb="FFCCD6E0"/></right><top style="thin"><color rgb="FF10365D"/></top><bottom style="medium"><color rgb="FF10365D"/></bottom><diagonal/></border>"#,
        r#"</borders>"#,
        r#"<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>"#,
        r#"<cellXfs count="37">"#,
        r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0"/>"#,
        r#"<xf numFmtId="0" fontId="1" fillId="2" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="2" fillId="3" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="3" fillId="4" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="4" fillId="5" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="5" fillId="6" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="6" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="18" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="7" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="164" fontId="5" fillId="6" borderId="1" applyNumberFormat="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="8" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="9" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>"#,
        r#"<xf numFmtId="164" fontId="4" fillId="0" borderId="1" applyNumberFormat="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="164" fontId="6" fillId="0" borderId="1" applyNumberFormat="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="10" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="18" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="11" fillId="7" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="18" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="18" fillId="10" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="164" fontId="12" fillId="0" borderId="1" applyNumberFormat="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>"#,
        r#"<xf numFmtId="164" fontId="12" fillId="0" borderId="1" applyNumberFormat="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="9" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="13" fillId="0" borderId="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="164" fontId="12" fillId="0" borderId="1" applyNumberFormat="1" applyFont="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="164" fontId="12" fillId="9" borderId="1" applyNumberFormat="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="18" fillId="5" borderId="2" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="right" vertical="center"/></xf>"#,
        r#"<xf numFmtId="164" fontId="14" fillId="5" borderId="2" applyNumberFormat="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="15" fillId="8" borderId="2" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="11" fillId="7" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="16" fillId="8" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="17" fillId="5" borderId="1" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center"/></xf>"#,
        r#"<xf numFmtId="0" fontId="16" fillId="8" borderId="2" applyFont="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        r#"<xf numFmtId="0" fontId="0" fillId="11" borderId="1" applyFill="1" applyBorder="1" applyAlignment="1"><alignment horizontal="left" vertical="center" wrapText="1"/></xf>"#,
        r#"</cellXfs>"#,
        r#"<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>"#,
        r#"</styleSheet>"#,
    );

    let content_types_xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
        r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
        r#"<Default Extension="xml" ContentType="application/xml"/>"#,
        r#"<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>"#,
        r#"<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#,
        r#"<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#,
        r#"</Types>"#,
    );

    let root_rels_xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>"#,
        r#"</Relationships>"#,
    );

    let workbook_xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#,
        r#"<sheets><sheet name="Don_Hang_Composite" sheetId="1" r:id="rId1"/></sheets>"#,
        r#"<calcPr calcId="191029" fullCalcOnLoad="1"/>"#,
        r#"</workbook>"#,
    );

    let wb_rels_xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>"#,
        r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#,
        r#"</Relationships>"#,
    );

    zip_store(&[
        ("[Content_Types].xml", content_types_xml.as_bytes()),
        ("_rels/.rels", root_rels_xml.as_bytes()),
        ("xl/workbook.xml", workbook_xml.as_bytes()),
        ("xl/_rels/workbook.xml.rels", wb_rels_xml.as_bytes()),
        ("xl/styles.xml", styles_xml.as_bytes()),
        ("xl/worksheets/sheet1.xml", sheet1_xml.as_bytes()),
    ])
}

pub fn write_composite_order_xlsx(path: &Path, order: &CloudOrder) -> Result<(), String> {
    let bytes = build_composite_order_xlsx(order);
    fs::write(path, &bytes).map_err(|e| format!("Không ghi được file Excel: {e}"))
}
