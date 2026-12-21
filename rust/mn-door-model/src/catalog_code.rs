//! SSOT quy tắc mã cửa, loại khung, bảng màu chuẩn theo `Mã cửa.xlsx`
//! & `Catalogue Option 02.pdf` (Hinoki 2027).

#![forbid(unsafe_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogDoorSpec {
    pub code: &'static str,
    pub group_code: &'static str,
    pub category: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub template_id: &'static str,
    pub is_flat: bool,
}

pub const CATALOG_DOOR_SPECS: &[CatalogDoorSpec] = &[
    CatalogDoorSpec {
        code: "W1",
        group_code: "W1",
        category: "Cửa phẳng",
        name: "Cửa phẳng",
        desc: "Flush Door — Cánh phẳng trơn tối giản (tr.06–11)",
        template_id: "tpl_w1",
        is_flat: true,
    },
    CatalogDoorSpec {
        code: "T01",
        group_code: "T01",
        category: "Cửa nẹp kim loại",
        name: "Cửa phẳng nẹp kim loại 1 sọc",
        desc: "1 sọc kim loại dọc bên tay khóa (tr.14)",
        template_id: "tpl_t01",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "T02",
        group_code: "T02",
        category: "Cửa nẹp kim loại",
        name: "Cửa phẳng nẹp kim loại 2 sọc",
        desc: "2 sọc kim loại dọc song song (tr.15)",
        template_id: "tpl_t02",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "T03",
        group_code: "T03",
        category: "Cửa nẹp kim loại",
        name: "Cửa phẳng nẹp kim loại 3 sọc (3 sọc dọc)",
        desc: "3 sọc kim loại dọc song song (tr.16)",
        template_id: "tpl_t03",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "T04",
        group_code: "T04",
        category: "Cửa nẹp kim loại",
        name: "Cửa phẳng nẹp kim loại 3 sọc (1 dọc 2 ngang)",
        desc: "1 sọc dọc + 2 sọc ngang kẹp tay khóa (tr.15, 17)",
        template_id: "tpl_t04",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "C1",
        group_code: "C1",
        category: "Cửa phẳng ô kính",
        name: "Cửa phẳng ô kính nhỏ (150×400)",
        desc: "Ô kính nhỏ 150×400mm phía trên (tr.22–23)",
        template_id: "tpl_c1",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "C2",
        group_code: "C2",
        category: "Cửa phẳng ô kính",
        name: "Cửa phẳng ô kính lớn (150×1650)",
        desc: "Ô kính dài 150×1650mm lấy sáng (tr.20–21)",
        template_id: "tpl_c2",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "LS1",
        group_code: "LS1",
        category: "Cửa phẳng ô kính",
        name: "Cửa phẳng có lá sách 30×30",
        desc: "Ô thông gió lá sách 30×30cm (tr.05)",
        template_id: "tpl_ls1",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "E1",
        group_code: "E1",
        category: "Cửa phẳng nẹp chỉ nổi",
        name: "Cửa phẳng nẹp chỉ nổi 1 ô",
        desc: "Phào chỉ nổi 1 ô lớn (tr.26–27)",
        template_id: "tpl_e1",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "E2",
        group_code: "E2",
        category: "Cửa phẳng nẹp chỉ nổi",
        name: "Cửa phẳng nẹp chỉ nổi 2 ô",
        desc: "Phào chỉ nổi 2 ô cân đối (tr.28–29)",
        template_id: "tpl_e2",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "E3",
        group_code: "E3",
        category: "Cửa phẳng nẹp chỉ nổi",
        name: "Cửa phẳng nẹp chỉ nổi 3 ô",
        desc: "Phào chỉ nổi 3 ô (tr.30–31)",
        template_id: "tpl_e3",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "F1",
        group_code: "F1",
        category: "Cửa hút huỳnh",
        name: "Cửa hút huỳnh (Huỳnh vòm 2 ô)",
        desc: "Huỳnh âm vòm trên + vuông dưới (tr.34–35)",
        template_id: "tpl_f1",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "F2",
        group_code: "F2",
        category: "Cửa hút huỳnh",
        name: "Cửa hút huỳnh (Huỳnh vòm 1 ô)",
        desc: "Huỳnh âm vòm lượn 1 ô lớn (tr.36–37)",
        template_id: "tpl_f2",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "F3",
        group_code: "F3",
        category: "Cửa hút huỳnh",
        name: "Cửa hút huỳnh (Huỳnh vuông 2 ô)",
        desc: "Huỳnh âm vuông 2 ô cân đối (tr.38–39)",
        template_id: "tpl_f3",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "F4",
        group_code: "F4",
        category: "Cửa hút huỳnh",
        name: "Cửa hút huỳnh (Huỳnh cổ điển 6 ô)",
        desc: "Huỳnh âm cổ điển 6 ô 2×3 (tr.40–41)",
        template_id: "tpl_f4",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "V1",
        group_code: "V1",
        category: "Cửa vòm cung",
        name: "Cửa vòm phẳng",
        desc: "Cửa vòm cung phẳng (tr.42–45)",
        template_id: "tpl_v1",
        is_flat: false,
    },
    CatalogDoorSpec {
        code: "V2",
        group_code: "V2",
        category: "Cửa vòm cung",
        name: "Cửa vòm phẳng có kính",
        desc: "Cửa vòm cung kết hợp ô kính vòm",
        template_id: "tpl_v2",
        is_flat: false,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogColorSpec {
    pub code: &'static str,
    pub hinoki_code: Option<&'static str>,
    pub name: &'static str,
    pub group: &'static str,
    pub rgb: [u8; 3],
}

pub const CATALOG_COLOR_SPECS: &[CatalogColorSpec] = &[
    // Đúng thứ tự 27 mã trong Bảng 2.3 Mã cửa.xlsx (T05 -> BLACK)
    CatalogColorSpec { code: "T05", hinoki_code: None, name: "T05", group: "Bảng 2.3 Mã màu", rgb: [242, 239, 232] },
    CatalogColorSpec { code: "S12", hinoki_code: None, name: "S12", group: "Bảng 2.3 Mã màu", rgb: [212, 214, 218] },
    CatalogColorSpec { code: "S15", hinoki_code: None, name: "S15", group: "Bảng 2.3 Mã màu", rgb: [168, 173, 180] },
    CatalogColorSpec { code: "W06", hinoki_code: Some("CH05"), name: "W06", group: "Bảng 2.3 Mã màu", rgb: [152, 118, 90] },
    CatalogColorSpec { code: "W18", hinoki_code: Some("CH06"), name: "W18", group: "Bảng 2.3 Mã màu", rgb: [86, 56, 35] },
    CatalogColorSpec { code: "W20", hinoki_code: Some("CH07"), name: "W20", group: "Bảng 2.3 Mã màu", rgb: [74, 52, 42] },
    CatalogColorSpec { code: "W23", hinoki_code: Some("CH08"), name: "W23", group: "Bảng 2.3 Mã màu", rgb: [181, 150, 107] },
    CatalogColorSpec { code: "W24", hinoki_code: Some("CH09"), name: "W24", group: "Bảng 2.3 Mã màu", rgb: [182, 147, 105] },
    CatalogColorSpec { code: "W36", hinoki_code: Some("CH10"), name: "W36", group: "Bảng 2.3 Mã màu", rgb: [100, 73, 56] },
    CatalogColorSpec { code: "W39", hinoki_code: Some("CH11"), name: "W39", group: "Bảng 2.3 Mã màu", rgb: [168, 134, 93] },
    CatalogColorSpec { code: "W40", hinoki_code: Some("CH12"), name: "W40", group: "Bảng 2.3 Mã màu", rgb: [132, 94, 64] },
    CatalogColorSpec { code: "W43", hinoki_code: Some("CH13"), name: "W43", group: "Bảng 2.3 Mã màu", rgb: [154, 126, 93] },
    CatalogColorSpec { code: "W45", hinoki_code: Some("CH14"), name: "W45", group: "Bảng 2.3 Mã màu", rgb: [154, 113, 74] },
    CatalogColorSpec { code: "W71", hinoki_code: Some("CH15"), name: "W71", group: "Bảng 2.3 Mã màu", rgb: [147, 126, 97] },
    CatalogColorSpec { code: "DW06", hinoki_code: None, name: "DW06", group: "Bảng 2.3 Mã màu", rgb: [142, 108, 80] },
    CatalogColorSpec { code: "DY01", hinoki_code: None, name: "DY01", group: "Bảng 2.3 Mã màu", rgb: [204, 178, 134] },
    CatalogColorSpec { code: "DY02", hinoki_code: None, name: "DY02", group: "Bảng 2.3 Mã màu", rgb: [188, 158, 112] },
    CatalogColorSpec { code: "DY06", hinoki_code: None, name: "DY06", group: "Bảng 2.3 Mã màu", rgb: [164, 132, 92] },
    CatalogColorSpec { code: "DC02", hinoki_code: None, name: "DC02", group: "Bảng 2.3 Mã màu", rgb: [138, 122, 108] },
    CatalogColorSpec { code: "DC03", hinoki_code: None, name: "DC03", group: "Bảng 2.3 Mã màu", rgb: [110, 96, 86] },
    CatalogColorSpec { code: "DB01", hinoki_code: None, name: "DB01", group: "Bảng 2.3 Mã màu", rgb: [128, 92, 66] },
    CatalogColorSpec { code: "DB02", hinoki_code: None, name: "DB02", group: "Bảng 2.3 Mã màu", rgb: [108, 76, 54] },
    CatalogColorSpec { code: "DB03", hinoki_code: None, name: "DB03", group: "Bảng 2.3 Mã màu", rgb: [88, 60, 42] },
    CatalogColorSpec { code: "DB05", hinoki_code: None, name: "DB05", group: "Bảng 2.3 Mã màu", rgb: [68, 46, 34] },
    CatalogColorSpec { code: "CHERRY", hinoki_code: None, name: "CHERRY", group: "Bảng 2.3 Mã màu", rgb: [148, 68, 46] },
    CatalogColorSpec { code: "GREY", hinoki_code: None, name: "GREY", group: "Bảng 2.3 Mã màu", rgb: [128, 134, 140] },
    CatalogColorSpec { code: "BLACK", hinoki_code: None, name: "BLACK", group: "Bảng 2.3 Mã màu", rgb: [34, 36, 40] },
];

/// Quy đổi độ dày tường -> (mã số khung, nhãn loại khung).
/// Value = 0 Rule: wall_thick <= 0 -> None.
pub fn frame_spec_from_wall(wall_thick: f64) -> Option<(u16, &'static str)> {
    if !wall_thick.is_finite() || wall_thick <= 0.0 {
        return None;
    }
    Some(if wall_thick <= 115.0 {
        (100, "Khung 100")
    } else if wall_thick <= 145.0 {
        (122, "Khung 122")
    } else if wall_thick <= 185.0 {
        (160, "Khung 160")
    } else if wall_thick <= 260.0 {
        (202, "Khung 202")
    } else {
        (wall_thick.round().max(1.0) as u16, "Đặt riêng")
    })
}

pub fn frame_label_from_num(frame_num: u16) -> String {
    match frame_num {
        100 => "Khung 100".into(),
        122 => "Khung 122".into(),
        160 => "Khung 160".into(),
        202 => "Khung 202".into(),
        120 => "Khung 120".into(),
        0 => String::new(),
        n => format!("Khung {n}"),
    }
}

/// Rút gọn/chuẩn hóa mã màu về dạng chuẩn trong `Mã cửa.xlsx`:
/// VD `"CH05 - W06"` -> `"W06"`, `"cherry"` -> `"CHERRY"`.
pub fn normalize_color_code(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let up = trimmed.to_ascii_uppercase();
    if let Some(found) = CATALOG_COLOR_SPECS.iter().find(|c| c.code == up) {
        return found.code.to_string();
    }
    for tok in up
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
    {
        if let Some(found) = CATALOG_COLOR_SPECS.iter().find(|c| c.code == tok) {
            return found.code.to_string();
        }
    }
    for tok in up
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
    {
        if let Some(found) = CATALOG_COLOR_SPECS
            .iter()
            .find(|c| c.hinoki_code == Some(tok))
        {
            return found.code.to_string();
        }
    }
    up
}

pub fn find_door_spec_by_code(code: &str) -> Option<&'static CatalogDoorSpec> {
    let up = code.trim().to_ascii_uppercase();
    if up.is_empty() {
        return None;
    }
    CATALOG_DOOR_SPECS
        .iter()
        .find(|s| s.code == up)
        .or_else(|| match up.as_str() {
            "T03A" => CATALOG_DOOR_SPECS.iter().find(|s| s.code == "T03"),
            "T03B" => CATALOG_DOOR_SPECS.iter().find(|s| s.code == "T04"),
            "F1A" => CATALOG_DOOR_SPECS.iter().find(|s| s.code == "F1"),
            "F1B" => CATALOG_DOOR_SPECS.iter().find(|s| s.code == "F2"),
            "F1C" => CATALOG_DOOR_SPECS.iter().find(|s| s.code == "F3"),
            "F1D" => CATALOG_DOOR_SPECS.iter().find(|s| s.code == "F4"),
            _ => None,
        })
}

/// Trích mã kiểu cửa chuẩn từ:
/// - Mã sản phẩm (`"W1-100-7502200-W06"` -> `"W1"`)
/// - Mã đơn thuần (`"T03"`, `"T04"`, `"F1"`..`"F4"`, kèm alias cũ `T03A/B`, `F1A..D`)
/// - Tên thư viện (`"T04 - Cửa..."`)
/// - Tên tiếng Việt legacy (`"Cửa phẳng"`, `"Cửa nẹp kim loại 1 sọc"`, ...)
pub fn extract_style_code(raw: &str) -> Option<&'static str> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(spec) = find_door_spec_by_code(t) {
        return Some(spec.code);
    }
    if let Some((head, _)) = t.split_once('-')
        && let Some(spec) = find_door_spec_by_code(head.trim())
    {
        return Some(spec.code);
    }
    let low = t.to_lowercase();
    if let Some(spec) = CATALOG_DOOR_SPECS
        .iter()
        .find(|s| s.name.to_lowercase() == low)
    {
        return Some(spec.code);
    }
    // Map legacy Vietnamese catalog titles
    if low.contains("nẹp kim loại") || low.contains("nep kim loai") {
        if low.contains("1 dọc 2 ngang") || low.contains("1 doc 2 ngang") {
            return Some("T04");
        }
        if low.contains("3 sọc") || low.contains("3 soc") {
            return Some("T03");
        }
        if low.contains("2 sọc") || low.contains("2 soc") {
            return Some("T02");
        }
        if low.contains("1 sọc") || low.contains("1 soc") {
            return Some("T01");
        }
    }
    if low.contains("lá sách") || low.contains("la sach") {
        return Some("LS1");
    }
    if low.contains("ô kính") || low.contains("o kinh") || low.contains("có kính") || low.contains("co kinh") {
        if low.contains("vòm") || low.contains("vom") {
            return Some("V2");
        }
        if low.contains("dài") || low.contains("dai") || low.contains("lớn") || low.contains("lon") || low.contains("1650") {
            return Some("C2");
        }
        return Some("C1");
    }
    if low.contains("nẹp chỉ nổi") || low.contains("nep chi noi") || low.contains("chỉ nổi") || low.contains("chi noi") {
        if low.contains("3 ô") || low.contains("3 o") {
            return Some("E3");
        }
        if low.contains("2 ô") || low.contains("2 o") {
            return Some("E2");
        }
        return Some("E1");
    }
    if low.contains("hút huỳnh") || low.contains("hut huynh") || low.contains("huỳnh") || low.contains("huynh") {
        if low.contains("6 ô") || low.contains("6 o") || low.contains("cổ điển") || low.contains("co dien") {
            return Some("F4");
        }
        if low.contains("vuông") || low.contains("vuong") {
            return Some("F3");
        }
        if low.contains("vòm 1") || low.contains("vom 1") {
            return Some("F2");
        }
        return Some("F1");
    }
    if low.contains("vòm") || low.contains("vom") {
        return Some("V1");
    }
    if low == "cửa phẳng" || low == "cua phang" || low.starts_with("cánh composite phẳng") {
        return Some("W1");
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedProductCode {
    pub style_code: String,
    pub frame_num: u16,
    pub frame_type: String,
    pub opening_w: f64,
    pub opening_h: f64,
    pub color_code: String,
}

fn split_opening_wh_digits(digits: &str) -> Option<(u32, u32)> {
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (w_str, h_str) = match digits.len() {
        6 => (&digits[..3], &digits[3..6]),
        7 => (&digits[..3], &digits[3..7]),
        8 => (&digits[..4], &digits[4..8]),
        _ => return None,
    };
    let w: u32 = w_str.parse().ok()?;
    let h: u32 = h_str.parse().ok()?;
    if (300..=3000).contains(&w) && (500..=4000).contains(&h) {
        Some((w, h))
    } else {
        None
    }
}

/// Ghép mã sản phẩm chuẩn: `KIỂU-KHUNG-RỘNGCAO-MÀU` (hoặc `KIỂU-KHUNG-RỘNGCAO` khi màu rỗng).
/// Value = 0 Rule: thiếu kiểu, khung <= 0, hoặc opening_w/opening_h <= 0 => None (không bịa số).
pub fn build_product_code(
    style: &str,
    frame_num: Option<u16>,
    opening_w: f64,
    opening_h: f64,
    color: &str,
) -> Option<String> {
    let style_code = extract_style_code(style)?;
    let frame = frame_num.filter(|&f| f > 0)?;
    if !opening_w.is_finite() || !opening_h.is_finite() || opening_w <= 0.0 || opening_h <= 0.0 {
        return None;
    }
    let w = opening_w.round().max(1.0) as u32;
    let h = opening_h.round().max(1.0) as u32;
    let norm_color = normalize_color_code(color);
    if norm_color.is_empty() {
        Some(format!("{style_code}-{frame}-{w}{h}"))
    } else {
        Some(format!("{style_code}-{frame}-{w}{h}-{norm_color}"))
    }
}

pub fn parse_product_code(raw: &str) -> Option<ParsedProductCode> {
    let parts: Vec<&str> = raw.trim().split('-').map(str::trim).collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let spec = find_door_spec_by_code(parts[0])?;
    let frame_num: u16 = parts[1].parse().ok()?;
    if frame_num == 0 || parts[1].len() < 2 || parts[1].len() > 4 {
        return None;
    }
    let (w, h) = split_opening_wh_digits(parts[2])?;
    let color_code = if parts.len() == 4 {
        normalize_color_code(parts[3])
    } else {
        String::new()
    };
    Some(ParsedProductCode {
        style_code: spec.code.to_string(),
        frame_num,
        frame_type: frame_label_from_num(frame_num),
        opening_w: w as f64,
        opening_h: h as f64,
        color_code,
    })
}

/// Kiểm tra có phải mã thuộc hệ thống 17 mẫu mới hay không (tránh ghi đè mã tự do/legacy).
pub fn is_catalog_managed_door_code(raw: &str) -> bool {
    let t = raw.trim();
    if t.is_empty() {
        return false;
    }
    parse_product_code(t).is_some() || extract_style_code(t).is_some()
}

pub fn infer_door_type(door_code: &str) -> &'static str {
    let trimmed = door_code.trim();
    if let Some(parsed) = parse_product_code(trimmed) {
        return if parsed.style_code == "W1" { "flat" } else { "cnc" };
    }
    if let Some(style) = extract_style_code(trimmed) {
        return if style == "W1" { "flat" } else { "cnc" };
    }
    let low = trimmed.to_lowercase();
    let cnc_kw = [
        "cnc", "huỳnh", "huynh", "hút", "hut", "thuvien", "tvc", "vòm", "vom", "kính", "kinh",
        "lá sách", "la sach", "khắc", "khac", "rãnh", "ranh", "nẹp", "nep", "sọc", "soc",
        "chỉ nổi", "chi noi",
    ];
    if cnc_kw.iter().any(|k| low.contains(k)) {
        return "cnc";
    }
    if low.contains("phẳng") || low.contains("phang") || low.contains("flush") {
        return "flat";
    }
    "cnc"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_counts_match_pdf_and_excel() {
        assert_eq!(CATALOG_DOOR_SPECS.len(), 17);
        assert_eq!(CATALOG_COLOR_SPECS.len(), 27);
        let door_codes: Vec<&str> = CATALOG_DOOR_SPECS.iter().map(|s| s.code).collect();
        assert_eq!(
            door_codes,
            vec!["W1", "T01", "T02", "T03", "T04", "C1", "C2", "LS1", "E1", "E2", "E3", "F1", "F2", "F3", "F4", "V1", "V2"]
        );
        let color_codes: Vec<&str> = CATALOG_COLOR_SPECS.iter().map(|c| c.code).collect();
        assert_eq!(
            color_codes,
            vec![
                "T05", "S12", "S15", "W06", "W18", "W20", "W23", "W24", "W36", "W39", "W40", "W43",
                "W45", "W71", "DW06", "DY01", "DY02", "DY06", "DC02", "DC03", "DB01", "DB02",
                "DB03", "DB05", "CHERRY", "GREY", "BLACK"
            ]
        );
    }

    #[test]
    fn frame_thresholds_and_value_zero() {
        assert_eq!(frame_spec_from_wall(0.0), None);
        assert_eq!(frame_spec_from_wall(-10.0), None);
        assert_eq!(frame_spec_from_wall(100.0), Some((100, "Khung 100")));
        assert_eq!(frame_spec_from_wall(115.0), Some((100, "Khung 100")));
        assert_eq!(frame_spec_from_wall(122.0), Some((122, "Khung 122")));
        assert_eq!(frame_spec_from_wall(145.0), Some((122, "Khung 122")));
        assert_eq!(frame_spec_from_wall(150.0), Some((160, "Khung 160")));
        assert_eq!(frame_spec_from_wall(185.0), Some((160, "Khung 160")));
        assert_eq!(frame_spec_from_wall(200.0), Some((202, "Khung 202")));
        assert_eq!(frame_spec_from_wall(260.0), Some((202, "Khung 202")));
        assert_eq!(frame_spec_from_wall(280.0), Some((280, "Đặt riêng")));
    }

    #[test]
    fn color_normalization_and_product_code_roundtrip() {
        assert_eq!(normalize_color_code("CH05 - W06"), "W06");
        assert_eq!(normalize_color_code("cherry"), "CHERRY");
        assert_eq!(normalize_color_code(""), "");

        let code = build_product_code("W1", Some(100), 750.0, 2200.0, "CH05 - W06").unwrap();
        assert_eq!(code, "W1-100-7502200-W06");
        let parsed = parse_product_code(&code).unwrap();
        assert_eq!(parsed.style_code, "W1");
        assert_eq!(parsed.frame_num, 100);
        assert_eq!(parsed.frame_type, "Khung 100");
        assert_eq!(parsed.opening_w, 750.0);
        assert_eq!(parsed.opening_h, 2200.0);
        assert_eq!(parsed.color_code, "W06");

        let code_no_color = build_product_code("T04", Some(202), 1000.0, 2200.0, "").unwrap();
        assert_eq!(code_no_color, "T04-202-10002200");
        let parsed2 = parse_product_code(&code_no_color).unwrap();
        assert_eq!(parsed2.style_code, "T04");
        assert_eq!(parsed2.opening_w, 1000.0);
        assert_eq!(parsed2.opening_h, 2200.0);
        assert_eq!(parsed2.color_code, "");

        // Value = 0: zero dims or zero frame never fabricate digits
        assert_eq!(build_product_code("W1", None, 750.0, 2200.0, "W06"), None);
        assert_eq!(build_product_code("W1", Some(100), 0.0, 2200.0, "W06"), None);
        assert_eq!(build_product_code("W1", Some(100), 750.0, 0.0, "W06"), None);
    }

    #[test]
    fn door_type_and_legacy_compat() {
        assert_eq!(infer_door_type("W1"), "flat");
        assert_eq!(infer_door_type("W1-100-7502200-W06"), "flat");
        assert_eq!(infer_door_type("Cửa phẳng"), "flat");
        assert_eq!(infer_door_type("CH-PHANG-01"), "flat");
        assert_eq!(infer_door_type("T01-122-8002150-W18"), "cnc");
        assert_eq!(infer_door_type("T04-160-8502200-T05"), "cnc");
        assert_eq!(infer_door_type("E2-160-8502200-T05"), "cnc");
        assert_eq!(infer_door_type("F4-202-9002200-CHERRY"), "cnc");
        assert_eq!(infer_door_type("V2-100-9002200-GREY"), "cnc");
        assert!(!is_catalog_managed_door_code("CUA-CUSTOM-01"));
    }
}
