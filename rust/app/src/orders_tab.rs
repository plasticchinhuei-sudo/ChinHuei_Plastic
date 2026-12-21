//! Tab 1 (Mặc định): Đồng bộ & Quản lý Đơn Đặt Hàng 2 chiều với Web & Server (`/` & `/orders`).

#![forbid(unsafe_code)]

#[path = "order_xlsx.rs"]
pub(crate) mod order_xlsx;

use crate::cloud_sync::CloudSyncState;
use crate::fonts::{
    COLOR_BG, COLOR_BRAND_RED, COLOR_BRAND_RED_SOFT, COLOR_BRAND_ROSE_SOFT, COLOR_DANGER,
    COLOR_GOOD, COLOR_INK, COLOR_LINE, COLOR_LINE_DARK, COLOR_MUTED, COLOR_PANEL, COLOR_PANEL_SUB,
    COLOR_PRIMARY, COLOR_PRIMARY_SOFT, bold_font, bold_text, brand_text, mn_brand_red_button,
    mn_danger_button, mn_primary_button, mn_secondary_button,
};
use crate::nesting_gcode_tab::NestingGcodeState;
use crate::order_process_bar::{
    OrderProcessStore, RemoteDeltaEvent, RemoteOrderTracking, RemoteTrackingOrder,
    WorkflowBarAction, actor_name_from_cloud, draw_order_process_bar,
    draw_remote_order_process_bar,
};
use crate::qr_label_print::{QrLabelSize, open_qr_labels_in_browser_with_size};
use crate::state::{AppTab, StudioState};
use crate::ui_layout::{
    ORDERS_LEFT_DEFAULT_W, ORDERS_LEFT_MAX_W, ORDERS_LEFT_MIN_W, UiLayoutManager,
    with_locked_panel_rect,
};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};
use mn_door_model::{DoorTemplate, round1};
use mn_gcode_engine::UnitQrLabel;
use serde::{Deserialize, Deserializer, Serialize};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[allow(dead_code)]
pub const FACTORY_DOOR_PRODUCTS: &[&str] = &[
    "W1",
    "T01",
    "T02",
    "T03",
    "T04",
    "C1",
    "C2",
    "LS1",
    "E1",
    "E2",
    "E3",
    "F1",
    "F2",
    "F3",
    "F4",
    "V1",
    "V2",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CatalogDoorKind {
    Flat,
    Metal1,
    Metal2,
    Metal3V,
    Metal3H,
    GlassLong,
    GlassSmall,
    Louver,
    Mold1,
    Mold2,
    Mold3,
    EmbossArch2,
    EmbossArch1,
    EmbossRect2,
    Emboss6,
    ArchFlat,
    ArchGlass,
}

struct CatalogDoorEntry {
    code: &'static str,
    name: &'static str,
    cat: &'static str,
    desc: &'static str,
    kind: CatalogDoorKind,
}

const CATALOG_DOOR_CATEGORIES: &[&str] = &[
    "Cửa phẳng",
    "Cửa nẹp kim loại",
    "Cửa phẳng ô kính",
    "Cửa phẳng nẹp chỉ nổi",
    "Cửa hút huỳnh",
    "Cửa vòm cung",
];

const CATALOG_DOOR_ENTRIES: &[CatalogDoorEntry] = &[
    CatalogDoorEntry { code: "W1", name: "Cửa phẳng", cat: "Cửa phẳng", desc: "W1 · Cánh phẳng trơn tối giản", kind: CatalogDoorKind::Flat },
    CatalogDoorEntry { code: "T01", name: "Cửa phẳng nẹp kim loại 1 sọc", cat: "Cửa nẹp kim loại", desc: "T01 · 1 sọc kim loại dọc tay khóa", kind: CatalogDoorKind::Metal1 },
    CatalogDoorEntry { code: "T02", name: "Cửa phẳng nẹp kim loại 2 sọc", cat: "Cửa nẹp kim loại", desc: "T02 · 2 sọc kim loại dọc song song", kind: CatalogDoorKind::Metal2 },
    CatalogDoorEntry { code: "T03", name: "Cửa phẳng nẹp kim loại 3 sọc (3 sọc dọc)", cat: "Cửa nẹp kim loại", desc: "T03 · 3 sọc kim loại dọc song song", kind: CatalogDoorKind::Metal3V },
    CatalogDoorEntry { code: "T04", name: "Cửa phẳng nẹp kim loại 3 sọc (1 dọc 2 ngang)", cat: "Cửa nẹp kim loại", desc: "T04 · 1 sọc dọc + 2 sọc ngang", kind: CatalogDoorKind::Metal3H },
    CatalogDoorEntry { code: "C1", name: "Cửa phẳng ô kính nhỏ (150×400)", cat: "Cửa phẳng ô kính", desc: "C1 · Ô kính nhỏ 150×400 phía trên", kind: CatalogDoorKind::GlassSmall },
    CatalogDoorEntry { code: "C2", name: "Cửa phẳng ô kính lớn (150×1650)", cat: "Cửa phẳng ô kính", desc: "C2 · Ô kính lớn 150×1650 lấy sáng", kind: CatalogDoorKind::GlassLong },
    CatalogDoorEntry { code: "LS1", name: "Cửa phẳng có lá sách 30×30", cat: "Cửa phẳng ô kính", desc: "LS1 · Ô thông gió lá sách 30×30", kind: CatalogDoorKind::Louver },
    CatalogDoorEntry { code: "E1", name: "Cửa phẳng nẹp chỉ nổi 1 ô", cat: "Cửa phẳng nẹp chỉ nổi", desc: "E1 · Phào chỉ nổi 1 ô lớn", kind: CatalogDoorKind::Mold1 },
    CatalogDoorEntry { code: "E2", name: "Cửa phẳng nẹp chỉ nổi 2 ô", cat: "Cửa phẳng nẹp chỉ nổi", desc: "E2 · Phào chỉ nổi 2 ô", kind: CatalogDoorKind::Mold2 },
    CatalogDoorEntry { code: "E3", name: "Cửa phẳng nẹp chỉ nổi 3 ô", cat: "Cửa phẳng nẹp chỉ nổi", desc: "E3 · Phào chỉ nổi 3 ô", kind: CatalogDoorKind::Mold3 },
    CatalogDoorEntry { code: "F1", name: "Cửa hút huỳnh (Huỳnh vòm 2 ô)", cat: "Cửa hút huỳnh", desc: "F1 · Huỳnh âm vòm trên + vuông dưới", kind: CatalogDoorKind::EmbossArch2 },
    CatalogDoorEntry { code: "F2", name: "Cửa hút huỳnh (Huỳnh vòm 1 ô)", cat: "Cửa hút huỳnh", desc: "F2 · Huỳnh âm vòm lượn 1 ô lớn", kind: CatalogDoorKind::EmbossArch1 },
    CatalogDoorEntry { code: "F3", name: "Cửa hút huỳnh (Huỳnh vuông 2 ô)", cat: "Cửa hút huỳnh", desc: "F3 · Huỳnh âm vuông 2 ô cân đối", kind: CatalogDoorKind::EmbossRect2 },
    CatalogDoorEntry { code: "F4", name: "Cửa hút huỳnh (Huỳnh cổ điển 6 ô)", cat: "Cửa hút huỳnh", desc: "F4 · Huỳnh âm cổ điển 6 ô 2×3", kind: CatalogDoorKind::Emboss6 },
    CatalogDoorEntry { code: "V1", name: "Cửa vòm phẳng", cat: "Cửa vòm cung", desc: "V1 · Cửa vòm cung phẳng", kind: CatalogDoorKind::ArchFlat },
    CatalogDoorEntry { code: "V2", name: "Cửa vòm phẳng có kính", cat: "Cửa vòm cung", desc: "V2 · Cửa vòm cung kết hợp ô kính", kind: CatalogDoorKind::ArchGlass },
];

#[inline]
fn sync_item_door_type(item: &mut CloudOrderItem) {
    if !item.door_code.trim().is_empty() {
        item.door_type = infer_door_type(&item.door_code).into();
    } else if item.door_type != "flat" && item.door_type != "cnc" {
        item.door_type = default_door_type();
    }
}

/// Tự động ghép mã sản phẩm chuẩn `KIỂU-KHUNG-RỘNGCAO[-MÀU]` nếu `door_code` thuộc hệ 17 mẫu.
/// Value = 0 Rule: thiếu KT ô chờ hoặc thiếu dày tường thì giữ nguyên mã kiểu, không bịa số;
/// không ghi đè mã tự do / legacy của đơn cũ.
fn sync_item_product_code(item: &mut CloudOrderItem) {
    let raw = item.door_code.trim();
    if !mn_door_model::is_catalog_managed_door_code(raw) {
        return;
    }
    let Some(style) = mn_door_model::extract_style_code(raw) else {
        return;
    };
    let frame_num = mn_door_model::frame_spec_from_wall(item.wall_thick).map(|(n, _)| n);
    if let Some(composed) = mn_door_model::build_product_code(
        style,
        frame_num,
        item.opening_w,
        item.opening_h,
        &item.color_code,
    ) {
        item.door_code = composed;
    } else {
        item.door_code = style.to_string();
    }
    sync_item_door_type(item);
}

fn draw_catalog_door_thumbnail(ui: &mut egui::Ui, kind: CatalogDoorKind, size: egui::Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 3.0, COLOR_PANEL_SUB);
    p.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0, Color32::from_rgb(203, 213, 225)),
        egui::StrokeKind::Inside,
    );

    let sc = (rect.width() / 58.0).min(rect.height() / 86.0);
    let ox = rect.center().x - 29.0 * sc;
    let oy = rect.center().y - 43.0 * sc;
    let pt = |vx: f32, vy: f32| egui::Pos2::new(ox + vx * sc, oy + vy * sc);
    let r_box = |x: f32, y: f32, w: f32, h: f32| {
        egui::Rect::from_min_max(pt(x, y), pt(x + w, y + h))
    };

    let stroke_c = Color32::from_rgb(0x33, 0x44, 0x9C);
    let fill_leaf = Color32::from_rgb(0xF5, 0xF7, 0xFF);
    let metal_c = Color32::from_rgb(0x94, 0xA3, 0xB8);
    let glass_c = Color32::from_rgb(0xC7, 0xDD, 0xF0);
    let panel_c = Color32::WHITE;
    let sw = (1.3 * sc).max(1.0);
    let frame_st = Stroke::new((1.5 * sc).max(1.1), stroke_c);
    let detail_st = Stroke::new(sw, stroke_c);

    if matches!(kind, CatalogDoorKind::ArchFlat | CatalogDoorKind::ArchGlass) {
        let mut poly = Vec::with_capacity(20);
        poly.push(pt(9.0, 81.0));
        for i in 0..=14 {
            let t = i as f32 / 14.0;
            let ang = std::f32::consts::PI * (1.0 - t);
            let vx = 29.0 + 20.0 * ang.cos();
            let vy = 25.0 - 20.0 * ang.sin();
            poly.push(pt(vx, vy));
        }
        poly.push(pt(49.0, 81.0));
        p.add(egui::Shape::convex_polygon(poly, fill_leaf, frame_st));
    } else {
        let leaf = r_box(9.0, 5.0, 40.0, 76.0);
        p.rect_filled(leaf, 0.0, fill_leaf);
        p.rect_stroke(leaf, 0.0, frame_st, egui::StrokeKind::Inside);
    }

    match kind {
        CatalogDoorKind::Flat => {}
        CatalogDoorKind::Metal1 => {
            p.rect_filled(r_box(16.0, 9.0, 2.6, 68.0), 0.0, metal_c);
        }
        CatalogDoorKind::Metal2 => {
            p.rect_filled(r_box(16.0, 9.0, 2.4, 68.0), 0.0, metal_c);
            p.rect_filled(r_box(22.0, 9.0, 2.4, 68.0), 0.0, metal_c);
        }
        CatalogDoorKind::Metal3V => {
            for vx in [15.0, 21.0, 27.0] {
                p.rect_filled(r_box(vx, 9.0, 2.2, 68.0), 0.0, metal_c);
            }
        }
        CatalogDoorKind::Metal3H => {
            p.rect_filled(r_box(16.0, 9.0, 2.4, 68.0), 0.0, metal_c);
            p.rect_filled(r_box(20.0, 34.0, 26.0, 2.2), 0.0, metal_c);
            p.rect_filled(r_box(20.0, 50.0, 26.0, 2.2), 0.0, metal_c);
        }
        CatalogDoorKind::GlassLong => {
            let g = r_box(30.0, 12.0, 10.0, 62.0);
            p.rect_filled(g, 0.0, glass_c);
            p.rect_stroke(g, 0.0, detail_st, egui::StrokeKind::Inside);
        }
        CatalogDoorKind::GlassSmall => {
            let g = r_box(29.0, 12.0, 12.0, 20.0);
            p.rect_filled(g, 0.0, glass_c);
            p.rect_stroke(g, 0.0, detail_st, egui::StrokeKind::Inside);
        }
        CatalogDoorKind::Louver => {
            let lv = r_box(17.0, 51.0, 24.0, 22.0);
            p.rect_filled(lv, 0.0, Color32::from_rgb(0xE2, 0xE8, 0xF0));
            p.rect_stroke(lv, 0.0, detail_st, egui::StrokeKind::Inside);
            for y in [55.0, 59.0, 63.0, 67.0] {
                p.line_segment([pt(19.0, y), pt(39.0, y)], detail_st);
            }
        }
        CatalogDoorKind::Mold1 => {
            let m = r_box(15.0, 12.0, 28.0, 62.0);
            p.rect_filled(m, 0.0, panel_c);
            p.rect_stroke(m, 0.0, detail_st, egui::StrokeKind::Inside);
        }
        CatalogDoorKind::Mold2 => {
            for (y, h) in [(12.0, 34.0), (50.0, 24.0)] {
                let m = r_box(15.0, y, 28.0, h);
                p.rect_filled(m, 0.0, panel_c);
                p.rect_stroke(m, 0.0, detail_st, egui::StrokeKind::Inside);
            }
        }
        CatalogDoorKind::Mold3 => {
            for (y, h) in [(12.0, 26.0), (41.0, 10.0), (54.0, 20.0)] {
                let m = r_box(15.0, y, 28.0, h);
                p.rect_filled(m, 0.0, panel_c);
                p.rect_stroke(m, 0.0, detail_st, egui::StrokeKind::Inside);
            }
        }
        CatalogDoorKind::EmbossArch2 => {
            let mut poly = Vec::with_capacity(14);
            poly.push(pt(16.0, 44.0));
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let ang = std::f32::consts::PI * (1.0 - t);
                poly.push(pt(29.0 + 13.0 * ang.cos(), 22.0 - 7.0 * ang.sin()));
            }
            poly.push(pt(42.0, 44.0));
            p.add(egui::Shape::convex_polygon(poly, panel_c, detail_st));
            let b = r_box(16.0, 49.0, 26.0, 23.0);
            p.rect_filled(b, 0.0, panel_c);
            p.rect_stroke(b, 0.0, detail_st, egui::StrokeKind::Inside);
        }
        CatalogDoorKind::EmbossArch1 => {
            let mut poly = Vec::with_capacity(16);
            poly.push(pt(16.0, 70.0));
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let ang = std::f32::consts::PI * (1.0 - t);
                poly.push(pt(29.0 + 13.0 * ang.cos(), 22.0 - 7.0 * ang.sin()));
            }
            poly.push(pt(42.0, 70.0));
            p.add(egui::Shape::convex_polygon(poly, panel_c, detail_st));
        }
        CatalogDoorKind::EmbossRect2 => {
            for (y, h) in [(13.0, 27.0), (45.0, 27.0)] {
                let b = r_box(16.0, y, 26.0, h);
                p.rect_filled(b, 0.0, panel_c);
                p.rect_stroke(b, 0.0, detail_st, egui::StrokeKind::Inside);
            }
        }
        CatalogDoorKind::Emboss6 => {
            for (y, h) in [(12.0, 16.0), (32.0, 16.0), (52.0, 20.0)] {
                for x in [15.0, 31.0] {
                    let b = r_box(x, y, 12.0, h);
                    p.rect_filled(b, 0.0, panel_c);
                    p.rect_stroke(b, 0.0, detail_st, egui::StrokeKind::Inside);
                }
            }
        }
        CatalogDoorKind::ArchFlat => {}
        CatalogDoorKind::ArchGlass => {
            let mut poly = Vec::with_capacity(16);
            poly.push(pt(16.0, 71.0));
            for i in 0..=12 {
                let t = i as f32 / 12.0;
                let ang = std::f32::consts::PI * (1.0 - t);
                poly.push(pt(29.0 + 13.0 * ang.cos(), 30.0 - 13.0 * ang.sin()));
            }
            poly.push(pt(42.0, 71.0));
            p.add(egui::Shape::convex_polygon(poly, glass_c, detail_st));
        }
    }

    p.circle_filled(pt(14.5, 43.0), (2.2 * sc).max(1.8), COLOR_BRAND_RED);
}

pub const FACTORY_COLOR_SWATCHES: &[(&str, &str, [u8; 3])] = &[
    ("T05", "T05", [242, 239, 232]),
    ("S12", "S12", [212, 214, 218]),
    ("S15", "S15", [168, 173, 180]),
    ("W06", "W06", [152, 118, 90]),
    ("W18", "W18", [86, 56, 35]),
    ("W20", "W20", [74, 52, 42]),
    ("W23", "W23", [181, 150, 107]),
    ("W24", "W24", [182, 147, 105]),
    ("W36", "W36", [100, 73, 56]),
    ("W39", "W39", [168, 134, 93]),
    ("W40", "W40", [132, 94, 64]),
    ("W43", "W43", [154, 126, 93]),
    ("W45", "W45", [154, 113, 74]),
    ("W71", "W71", [147, 126, 97]),
    ("DW06", "DW06", [142, 108, 80]),
    ("DY01", "DY01", [204, 178, 134]),
    ("DY02", "DY02", [188, 158, 112]),
    ("DY06", "DY06", [164, 132, 92]),
    ("DC02", "DC02", [138, 122, 108]),
    ("DC03", "DC03", [110, 96, 86]),
    ("DB01", "DB01", [128, 92, 66]),
    ("DB02", "DB02", [108, 76, 54]),
    ("DB03", "DB03", [88, 60, 42]),
    ("DB05", "DB05", [68, 46, 34]),
    ("CHERRY", "CHERRY", [148, 68, 46]),
    ("GREY", "GREY", [128, 134, 140]),
    ("BLACK", "BLACK", [34, 36, 40]),
];

pub const FACTORY_OPEN_DIRS: &[&str] = &[
    "LỀ BÊN TAY PHẢI",
    "LỀ BÊN TAY TRÁI",
    "PHẢI VÀO",
    "PHẢI RA",
    "TRÁI VÀO",
    "TRÁI RA",
];

pub const FACTORY_LOCK_TYPES: &[&str] = &[
    "Khóa tay gạt",
    "Khóa tròn",
    "Khóa điện tử",
    "Không khoan khóa",
];

fn de_f64_with<'de, D: Deserializer<'de>>(deserializer: D, def: f64) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(deserializer)?.unwrap_or(def))
}
fn de_f64_0<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 0.0) }
fn de_f64_1<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 1.0) }
fn de_f64_4<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 4.0) }
fn de_f64_7<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 7.0) }
fn de_f64_10<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 10.0) }
fn de_f64_27<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> { de_f64_with(d, 27.0) }

fn de_string_or_empty<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

fn de_usize_0<'de, D>(deserializer: D) -> Result<usize, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<usize>::deserialize(deserializer)?.unwrap_or(0))
}

pub fn infer_door_type(door_code: &str) -> &'static str {
    mn_door_model::infer_door_type(door_code)
}

fn default_door_type() -> String {
    "cnc".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudOrderItem {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub stt: usize,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub door_code: String,
    #[serde(default = "default_door_type", deserialize_with = "de_string_or_empty")]
    pub door_type: String,
    #[serde(default = "default_qty", deserialize_with = "de_f64_1")]
    pub qty: f64,
    #[serde(default = "default_unit", deserialize_with = "de_string_or_empty")]
    pub unit: String,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub line_total: f64,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub note: String,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub opening_w: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub opening_h: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub wall_thick: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub leaf_w: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub leaf_h: f64,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub color_code: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub open_dir: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub lock_type: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub board_size: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub frame_type: String,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub frame_long: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub frame_short: f64,
    #[serde(default)]
    pub frame_long_override: Option<f64>,
    #[serde(default)]
    pub frame_short_override: Option<f64>,
}

fn default_qty() -> f64 {
    1.0
}

fn default_unit() -> String {
    "Bộ".into()
}

impl Default for CloudOrderItem {
    fn default() -> Self {
        Self {
            id: 0,
            stt: 1,
            door_code: String::new(),
            door_type: default_door_type(),
            qty: 1.0,
            unit: default_unit(),
            line_total: 0.0,
            note: String::new(),
            opening_w: 0.0,
            opening_h: 0.0,
            wall_thick: 0.0,
            leaf_w: 0.0,
            leaf_h: 0.0,
            color_code: String::new(),
            open_dir: String::new(),
            lock_type: String::new(),
            board_size: String::new(),
            frame_type: String::new(),
            frame_long: 0.0,
            frame_short: 0.0,
            frame_long_override: None,
            frame_short_override: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudOrder {
    #[serde(default)]
    pub id: i64,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub order_code: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub project_name: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub customer_name: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub customer_phone: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub customer_address: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub note: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub order_date: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub delivery_date: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub wall_thickness_note: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub frame_type_note: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub drawing_note: String,
    #[serde(default = "default_prepared_by", deserialize_with = "de_string_or_empty")]
    pub prepared_by: String,
    #[serde(default = "default_production_by", deserialize_with = "de_string_or_empty")]
    pub production_by: String,
    #[serde(default = "default_approved_by", deserialize_with = "de_string_or_empty")]
    pub approved_by: String,
    #[serde(default = "default_frame_thick", deserialize_with = "de_f64_27")]
    pub frame_thick: f64,
    #[serde(default = "default_tech_gap", deserialize_with = "de_f64_7")]
    pub tech_gap: f64,
    #[serde(default = "default_floor_gap", deserialize_with = "de_f64_10")]
    pub floor_gap: f64,
    #[serde(default = "default_hinge_gap", deserialize_with = "de_f64_4")]
    pub hinge_gap: f64,
    #[serde(default = "default_lock_gap", deserialize_with = "de_f64_4")]
    pub lock_gap: f64,
    #[serde(default, deserialize_with = "de_f64_0")]
    pub total_amount: f64,
    #[serde(default = "default_status", deserialize_with = "de_string_or_empty")]
    pub status: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub workflow_stage: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub sale_confirmed_by: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub sale_confirmed_at: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub tech_prepared_by: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub tech_prepared_at: String,
    #[serde(default, deserialize_with = "de_usize_0")]
    pub total_units: usize,
    #[serde(default, deserialize_with = "de_usize_0")]
    pub completed_units: usize,
    #[serde(default, deserialize_with = "de_usize_0")]
    pub warehouse_in_units: usize,
    #[serde(default, deserialize_with = "de_usize_0")]
    pub warehouse_out_units: usize,
    #[serde(default, deserialize_with = "de_usize_0")]
    pub open_issue_count: usize,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub created_by_account: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub created_at: String,
    #[serde(default, deserialize_with = "de_string_or_empty")]
    pub updated_at: String,
    #[serde(default)]
    pub items: Vec<CloudOrderItem>,
}

fn default_status() -> String {
    "new".into()
}
fn default_prepared_by() -> String {
    "Người lập biểu".into()
}
fn default_production_by() -> String {
    "Bộ phận sản xuất".into()
}
fn default_approved_by() -> String {
    "Tổng Giám đốc - LU KUO CHANG".into()
}
fn default_frame_thick() -> f64 {
    27.0
}
fn default_tech_gap() -> f64 {
    7.0
}
fn default_floor_gap() -> f64 {
    10.0
}
fn default_hinge_gap() -> f64 {
    4.0
}
fn default_lock_gap() -> f64 {
    4.0
}

impl Default for CloudOrder {
    fn default() -> Self {
        Self {
            id: 0,
            order_code: String::new(),
            project_name: String::new(),
            customer_name: String::new(),
            customer_phone: String::new(),
            customer_address: String::new(),
            note: String::new(),
            order_date: String::new(),
            delivery_date: String::new(),
            wall_thickness_note: String::new(),
            frame_type_note: String::new(),
            drawing_note: String::new(),
            prepared_by: default_prepared_by(),
            production_by: default_production_by(),
            approved_by: default_approved_by(),
            frame_thick: default_frame_thick(),
            tech_gap: default_tech_gap(),
            floor_gap: default_floor_gap(),
            hinge_gap: default_hinge_gap(),
            lock_gap: default_lock_gap(),
            total_amount: 0.0,
            status: default_status(),
            workflow_stage: String::new(),
            sale_confirmed_by: String::new(),
            sale_confirmed_at: String::new(),
            tech_prepared_by: String::new(),
            tech_prepared_at: String::new(),
            total_units: 0,
            completed_units: 0,
            warehouse_in_units: 0,
            warehouse_out_units: 0,
            open_issue_count: 0,
            created_by_account: String::new(),
            created_at: String::new(),
            updated_at: String::new(),
            items: Vec::new(),
        }
    }
}

pub fn frame_depth_from_wall(wall_thick: f64) -> Option<f64> {
    mn_door_model::frame_spec_from_wall(wall_thick).map(|(n, _)| round1(n as f64))
}

pub fn compute_item_specs(order: &CloudOrder, item: &mut CloudOrderItem) {
    let d8 = order.tech_gap.max(0.0);
    let (deduct_w, deduct_h) = mn_door_model::chin_huei_opening_deductions(
        order.frame_thick,
        order.tech_gap,
        order.floor_gap,
        order.hinge_gap,
        order.lock_gap,
    );

    let open_w = item.opening_w.max(0.0);
    let open_h = item.opening_h.max(0.0);
    let wall_t = item.wall_thick.max(0.0);

    item.leaf_w = if open_w > 0.0 {
        round1(open_w - deduct_w).max(0.0)
    } else {
        0.0
    };
    item.leaf_h = if open_h > 0.0 {
        round1(open_h - deduct_h).max(0.0)
    } else {
        0.0
    };

    item.board_size = if open_w <= 0.0 || item.leaf_w <= 0.0 {
        String::new()
    } else if item.leaf_w <= 720.0 {
        "Khổ 725".into()
    } else if item.leaf_w <= 835.0 {
        "Khổ 840".into()
    } else if item.leaf_w <= 950.0 {
        "Khổ 960".into()
    } else {
        "Ngoại cỡ".into()
    };

    item.frame_type = mn_door_model::frame_spec_from_wall(wall_t)
        .map(|(_, label)| label.to_string())
        .unwrap_or_default();

    item.frame_long = match item.frame_long_override {
        Some(ov) => round1(ov.max(0.0)),
        None if open_h > 0.0 => round1(open_h - d8 + 30.0),
        None => 0.0,
    };
    item.frame_short = match item.frame_short_override {
        Some(ov) => round1(ov.max(0.0)),
        None if open_w > 0.0 => round1(open_w - 2.0 * d8),
        None => 0.0,
    };
}

impl CloudOrder {
    pub fn recompute_totals(&mut self) {
        let tech_snapshot = Self {
            frame_thick: self.frame_thick,
            tech_gap: self.tech_gap,
            floor_gap: self.floor_gap,
            hinge_gap: self.hinge_gap,
            lock_gap: self.lock_gap,
            ..Default::default()
        };
        for (idx, it) in self.items.iter_mut().enumerate() {
            it.stt = idx + 1;
            sync_item_door_type(it);
            compute_item_specs(&tech_snapshot, it);
        }
        self.total_amount = self.items.iter().map(|i| i.line_total.max(0.0)).sum();
    }

    pub fn new_draft() -> Self {
        Self {
            items: vec![CloudOrderItem::default()],
            ..Default::default()
        }
    }
}

enum OrderEvent {
    Listed {
        res: Result<(Vec<CloudOrder>, Option<i64>), String>,
        silent: bool,
    },
    Saved(Result<Box<CloudOrder>, String>),
    StatusUpdated(Result<(i64, String), String>),
    Deleted(Result<i64, String>),
    TrackingLoaded(Result<(i64, RemoteOrderTracking, Option<i64>), String>),
    WorkflowActionDone(Result<(String, RemoteOrderTracking, Option<QrLabelSize>, Option<i64>), String>),
    DeltaPulled(Result<(i64, Vec<RemoteDeltaEvent>), String>),
}

#[derive(Deserialize)]
struct TrackingResp {
    ok: Option<bool>,
    error: Option<String>,
    latest_seq: Option<i64>,
    tracking: Option<RemoteOrderTracking>,
}

#[derive(Deserialize)]
struct DeltaResp {
    ok: Option<bool>,
    latest_seq: Option<i64>,
    events: Option<Vec<RemoteDeltaEvent>>,
}

#[derive(Deserialize)]
struct OrdersListResp {
    ok: Option<bool>,
    error: Option<String>,
    latest_seq: Option<i64>,
    orders: Option<Vec<CloudOrder>>,
}

#[derive(Deserialize)]
struct OrderSingleResp {
    ok: Option<bool>,
    error: Option<String>,
    order: Option<CloudOrder>,
}

#[derive(Deserialize)]
struct SimpleOkResp {
    ok: Option<bool>,
    error: Option<String>,
}

const DEFAULT_LEFT_PANE_W: f32 = ORDERS_LEFT_DEFAULT_W;
const MIN_LEFT_PANE_W: f32 = ORDERS_LEFT_MIN_W;
const MAX_LEFT_PANE_W: f32 = ORDERS_LEFT_MAX_W;
const COLLAPSED_LEFT_PANE_W: f32 = 36.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct OrdersPaneLayout {
    left_pane_width: f32,
    left_pane_collapsed: bool,
}

impl Default for OrdersPaneLayout {
    fn default() -> Self {
        Self {
            left_pane_width: DEFAULT_LEFT_PANE_W,
            left_pane_collapsed: false,
        }
    }
}

impl OrdersPaneLayout {
    fn clamped(self) -> Self {
        let w = if self.left_pane_width.is_finite() {
            self.left_pane_width.clamp(MIN_LEFT_PANE_W, MAX_LEFT_PANE_W)
        } else {
            DEFAULT_LEFT_PANE_W
        };
        Self {
            left_pane_width: w,
            left_pane_collapsed: self.left_pane_collapsed,
        }
    }
}

fn orders_pane_layout_path() -> std::path::PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return std::path::PathBuf::from(local)
            .join("ChinHuei_Door_Studio")
            .join("orders_panel_layout.json");
    }
    std::path::PathBuf::from(r"C:\Users\Public\ChinHuei_Door_Studio\orders_panel_layout.json")
}

fn load_orders_pane_layout() -> OrdersPaneLayout {
    let p = orders_pane_layout_path();
    std::fs::read_to_string(p)
        .ok()
        .and_then(|raw| serde_json::from_str::<OrdersPaneLayout>(&raw).ok())
        .map(OrdersPaneLayout::clamped)
        .unwrap_or_default()
}

fn save_orders_pane_layout(layout: &OrdersPaneLayout) {
    let p = orders_pane_layout_path();
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&layout.clone().clamped()) {
        let _ = std::fs::write(p, json);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LastOrderItemPreset {
    #[serde(deserialize_with = "de_string_or_empty")]
    pub door_code: String,
    #[serde(deserialize_with = "de_f64_0")]
    pub opening_w: f64,
    #[serde(deserialize_with = "de_f64_0")]
    pub opening_h: f64,
    #[serde(deserialize_with = "de_f64_0")]
    pub wall_thick: f64,
    #[serde(deserialize_with = "de_f64_0")]
    pub qty: f64,
    #[serde(deserialize_with = "de_string_or_empty")]
    pub color_code: String,
    #[serde(deserialize_with = "de_string_or_empty")]
    pub open_dir: String,
    #[serde(deserialize_with = "de_string_or_empty")]
    pub lock_type: String,
    pub frame_long_override: Option<f64>,
    pub frame_short_override: Option<f64>,
}

impl Default for LastOrderItemPreset {
    fn default() -> Self {
        Self {
            door_code: String::new(),
            opening_w: 0.0,
            opening_h: 0.0,
            wall_thick: 0.0,
            qty: 1.0,
            color_code: String::new(),
            open_dir: String::new(),
            lock_type: String::new(),
            frame_long_override: None,
            frame_short_override: None,
        }
    }
}

impl LastOrderItemPreset {
    pub fn sanitized(mut self) -> Self {
        let clean_nn = |v: f64| if v.is_finite() && v >= 0.0 { v } else { 0.0 };
        self.opening_w = clean_nn(self.opening_w);
        self.opening_h = clean_nn(self.opening_h);
        self.wall_thick = clean_nn(self.wall_thick);
        self.qty = clean_nn(self.qty);
        self.frame_long_override = self
            .frame_long_override
            .filter(|v| v.is_finite() && *v >= 0.0);
        self.frame_short_override = self
            .frame_short_override
            .filter(|v| v.is_finite() && *v >= 0.0);
        self
    }

    pub fn from_item(item: &CloudOrderItem) -> Self {
        Self {
            door_code: item.door_code.trim().to_string(),
            opening_w: item.opening_w,
            opening_h: item.opening_h,
            wall_thick: item.wall_thick,
            qty: item.qty,
            color_code: item.color_code.trim().to_string(),
            open_dir: item.open_dir.trim().to_string(),
            lock_type: item.lock_type.trim().to_string(),
            frame_long_override: item.frame_long_override,
            frame_short_override: item.frame_short_override,
        }
        .sanitized()
    }
}

fn last_item_preset_path() -> std::path::PathBuf {
    orders_pane_layout_path()
        .parent()
        .map(|p| p.join("orders_last_item_preset.json"))
        .unwrap_or_else(|| {
            std::path::PathBuf::from(
                r"C:\Users\Public\ChinHuei_Door_Studio\orders_last_item_preset.json",
            )
        })
}

fn load_last_item_preset_from(path: &Path) -> Option<LastOrderItemPreset> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<LastOrderItemPreset>(&raw).ok())
        .map(LastOrderItemPreset::sanitized)
}

fn save_last_item_preset_to(path: &Path, preset: &LastOrderItemPreset) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let clean = preset.clone().sanitized();
    let Ok(json) = serde_json::to_string_pretty(&clean) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, &json).is_ok() {
        if std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::write(path, &json);
            let _ = std::fs::remove_file(&tmp);
        }
    } else {
        let _ = std::fs::write(path, json);
    }
}

#[derive(Debug, Clone)]
pub enum OrderChecklistSyncEvent {
    Saved(CloudOrder),
    Deleted(i64),
}

pub struct CloudOrderState {
    pub orders: Vec<CloudOrder>,
    pub selected_id: Option<i64>,
    pub draft: CloudOrder,
    pub search_query: String,
    pub status_filter: String,
    pub editing_row_idx: Option<usize>,
    pub item_editor: CloudOrderItem,
    pub editor_ov_long: String,
    pub editor_ov_short: String,
    pub show_advanced_fixed: bool,
    pub is_editing: bool,
    pub left_pane_width: f32,
    pub left_pane_collapsed: bool,
    last_saved_pane_width: f32,
    last_saved_pane_collapsed: bool,
    pub busy: bool,
    pub status_note: String,
    pub status_is_err: bool,
    pub process_store: OrderProcessStore,
    pub active_tracking: Option<RemoteOrderTracking>,
    pub details_expanded: bool,
    pub tracking_busy: bool,
    last_delta_seq: i64,
    last_delta_poll: Instant,
    delta_initialized: bool,
    delta_in_flight: bool,
    pub initial_fetched: bool,
    pub last_item_preset: Option<LastOrderItemPreset>,
    pub door_picker_open: bool,
    door_picker_cat: String,
    door_picker_search: String,
    pub(crate) pending_production_open: Option<(CloudOrder, usize)>,
    pub(crate) checklist_events: Vec<OrderChecklistSyncEvent>,
    tx: Sender<OrderEvent>,
    rx: Receiver<OrderEvent>,
}

impl CloudOrderState {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let layout = load_orders_pane_layout();
        let last_item_preset = load_last_item_preset_from(&last_item_preset_path());
        let mut s = Self {
            orders: Vec::new(),
            selected_id: None,
            draft: CloudOrder::new_draft(),
            search_query: String::new(),
            status_filter: "ALL".into(),
            editing_row_idx: None,
            item_editor: CloudOrderItem::default(),
            editor_ov_long: String::new(),
            editor_ov_short: String::new(),
            show_advanced_fixed: false,
            is_editing: false,
            left_pane_width: layout.left_pane_width,
            left_pane_collapsed: layout.left_pane_collapsed,
            last_saved_pane_width: layout.left_pane_width,
            last_saved_pane_collapsed: layout.left_pane_collapsed,
            busy: false,
            status_note: "Sẵn sàng đồng bộ đơn hàng từ Server.".into(),
            status_is_err: false,
            process_store: OrderProcessStore::load(),
            active_tracking: None,
            details_expanded: true,
            tracking_busy: false,
            last_delta_seq: 0,
            last_delta_poll: Instant::now(),
            delta_initialized: false,
            delta_in_flight: false,
            initial_fetched: false,
            last_item_preset,
            door_picker_open: false,
            door_picker_cat: "Tất cả".into(),
            door_picker_search: String::new(),
            pending_production_open: None,
            checklist_events: Vec::new(),
            tx,
            rx,
        };
        s.reset_row_editor_from_preset();
        s
    }

    pub fn apply_layout(&mut self, width: f32, collapsed: bool) {
        let clamped_w = if width.is_finite() {
            width.clamp(MIN_LEFT_PANE_W, MAX_LEFT_PANE_W)
        } else {
            DEFAULT_LEFT_PANE_W
        };
        self.left_pane_width = clamped_w;
        self.left_pane_collapsed = collapsed;
        self.last_saved_pane_width = clamped_w;
        self.last_saved_pane_collapsed = collapsed;
    }

    pub fn reset_row_editor(&mut self) {
        self.editing_row_idx = None;
        self.item_editor = CloudOrderItem::default();
        self.editor_ov_long.clear();
        self.editor_ov_short.clear();
    }

    pub fn capture_last_item_preset_no_io(&mut self, item: &CloudOrderItem) {
        self.last_item_preset = Some(LastOrderItemPreset::from_item(item));
    }

    pub fn capture_last_item_preset(&mut self, item: &CloudOrderItem) {
        self.capture_last_item_preset_no_io(item);
        if let Some(p) = &self.last_item_preset {
            save_last_item_preset_to(&last_item_preset_path(), p);
        }
    }

    pub fn reset_row_editor_from_preset(&mut self) {
        self.editing_row_idx = None;
        if let Some(p) = self.last_item_preset.clone() {
            let p = p.sanitized();
            self.editor_ov_long = p
                .frame_long_override
                .map(|v| {
                    if v == 0.0 {
                        "0".into()
                    } else {
                        fmt_comma(v)
                    }
                })
                .unwrap_or_default();
            self.editor_ov_short = p
                .frame_short_override
                .map(|v| {
                    if v == 0.0 {
                        "0".into()
                    } else {
                        fmt_comma(v)
                    }
                })
                .unwrap_or_default();
            let mut it = CloudOrderItem {
                door_code: p.door_code,
                opening_w: p.opening_w,
                opening_h: p.opening_h,
                wall_thick: p.wall_thick,
                qty: p.qty,
                color_code: p.color_code,
                open_dir: p.open_dir,
                lock_type: p.lock_type,
                frame_long_override: p.frame_long_override,
                frame_short_override: p.frame_short_override,
                ..Default::default()
            };
            sync_item_door_type(&mut it);
            self.item_editor = it;
        } else {
            self.reset_row_editor();
        }
    }

    pub fn apply_picked_door_code(&mut self, code: &str) {
        self.item_editor.door_code = code.trim().to_string();
        sync_item_product_code(&mut self.item_editor);
        sync_item_door_type(&mut self.item_editor);
        self.door_picker_open = false;
    }

    pub fn select_row_for_edit(&mut self, idx: usize) {
        if let Some(it) = self.draft.items.get(idx).cloned() {
            self.editor_ov_long = it
                .frame_long_override
                .map(|v| {
                    if v == 0.0 {
                        "0".into()
                    } else {
                        fmt_comma(v)
                    }
                })
                .unwrap_or_default();
            self.editor_ov_short = it
                .frame_short_override
                .map(|v| {
                    if v == 0.0 {
                        "0".into()
                    } else {
                        fmt_comma(v)
                    }
                })
                .unwrap_or_default();
            self.item_editor = it;
            self.editing_row_idx = Some(idx);
        }
    }

    pub fn active_order_badge(&self) -> Option<String> {
        let code = self.draft.order_code.trim();
        if code.is_empty() {
            return None;
        }
        let cust = self.draft.customer_name.trim();
        if cust.is_empty() {
            Some(format!("Đơn: {} ({} dòng)", code, self.draft.items.len()))
        } else {
            Some(format!(
                "Đơn: {} · {} ({} dòng)",
                code,
                cust,
                self.draft.items.len()
            ))
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context, cloud: &CloudSyncState, studio: &mut StudioState) {
        if cloud.is_unlocked()
            && !self.initial_fetched
            && !self.busy
            && let Some(c) = &cloud.cached
            && c.is_account_mode()
        {
            self.initial_fetched = true;
            self.start_fetch(ctx, cloud);
        }

        if !cloud.is_unlocked() {
            self.initial_fetched = false;
            self.active_tracking = None;
            self.last_delta_seq = 0;
            self.delta_initialized = false;
            self.delta_in_flight = false;
        } else if self.initial_fetched {
            ctx.request_repaint_after(Duration::from_secs(3));
            if !self.delta_in_flight
                && self.last_delta_poll.elapsed() >= Duration::from_secs(3)
                && let Some((api_base, headers)) = auth_headers_from_cloud(cloud)
            {
                self.last_delta_poll = Instant::now();
                self.delta_in_flight = true;
                let since = self.last_delta_seq;
                let bootstrap = !self.delta_initialized;
                let tx = self.tx.clone();
                let ctx_c = ctx.clone();
                std::thread::spawn(move || {
                    let res = fetch_delta_remote(&api_base, &headers, since, bootstrap);
                    let _ = tx.send(OrderEvent::DeltaPulled(res));
                    ctx_c.request_repaint();
                });
            }
        }

        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                OrderEvent::Listed {
                    res: Ok((list, latest_seq)),
                    silent,
                } => {
                    self.busy = false;
                    if let Some(seq) = latest_seq {
                        self.last_delta_seq = self.last_delta_seq.max(seq);
                        self.delta_initialized = true;
                    }
                    self.orders = list;
                    if !silent {
                        self.status_is_err = false;
                        self.status_note =
                            format!("Đã đồng bộ {} đơn hàng từ Server.", self.orders.len());
                    }

                    if !silent || !self.is_editing {
                        if let Some(sel_id) = self.selected_id {
                            if let Some(found) = self.orders.iter().find(|o| o.id == sel_id).cloned()
                            {
                                self.draft = found;
                            } else {
                                self.selected_id = self.orders.first().map(|o| o.id);
                                self.draft = self
                                    .orders
                                    .first()
                                    .cloned()
                                    .unwrap_or_else(CloudOrder::new_draft);
                                if silent {
                                    self.active_tracking = None;
                                    if let Some(id) = self.selected_id.filter(|&i| i > 0) {
                                        self.start_fetch_tracking(ctx, cloud, id);
                                    }
                                }
                            }
                        } else if let Some(first) = self.orders.first().cloned() {
                            self.selected_id = Some(first.id);
                            self.draft = first;
                        }
                        if !silent {
                            self.is_editing = false;
                            self.show_advanced_fixed = false;
                            self.door_picker_open = false;
                            self.reset_row_editor_from_preset();
                            if let Some(id) = self.selected_id.filter(|&i| i > 0) {
                                self.start_fetch_tracking(ctx, cloud, id);
                            }
                        }
                    }
                }
                OrderEvent::Listed {
                    res: Err(e),
                    silent,
                } => {
                    self.busy = false;
                    if !silent {
                        self.status_is_err = true;
                        self.status_note = e.clone();
                        studio.notify(e, true);
                    }
                }
                OrderEvent::Saved(Ok(saved)) => {
                    self.busy = false;
                    let saved = *saved;
                    self.process_store
                        .migrate_saved_order(saved.id, &saved.order_code);
                    self.checklist_events
                        .push(OrderChecklistSyncEvent::Saved(saved.clone()));
                    self.selected_id = Some(saved.id);
                    self.draft = saved.clone();
                    self.is_editing = false;
                    self.show_advanced_fixed = false;
                    self.door_picker_open = false;
                    self.reset_row_editor_from_preset();
                    if let Some(pos) = self.orders.iter().position(|o| o.id == saved.id) {
                        self.orders[pos] = saved.clone();
                    } else {
                        self.orders.insert(0, saved.clone());
                    }
                    self.status_is_err = false;
                    let msg = format!("Đã tải lên Server đơn hàng {}.", saved.order_code);
                    self.status_note = msg.clone();
                    studio.notify(msg, false);
                    if saved.id > 0 {
                        self.start_fetch_tracking(ctx, cloud, saved.id);
                    }
                }
                OrderEvent::Saved(Err(e)) => {
                    self.busy = false;
                    self.status_is_err = true;
                    self.status_note = e.clone();
                    studio.notify(e, true);
                }
                OrderEvent::StatusUpdated(Ok((id, next_status))) => {
                    self.busy = false;
                    if let Some(pos) = self.orders.iter().position(|o| o.id == id) {
                        self.orders[pos].status = next_status.clone();
                    }
                    if self.selected_id == Some(id) || self.draft.id == id {
                        self.draft.status = next_status.clone();
                    }
                    let (lbl, _, _) = status_label_color(&next_status);
                    self.status_is_err = false;
                    self.status_note = format!("Đã cập nhật trạng thái đơn #{id} -> {lbl}.");
                    studio.notify(self.status_note.clone(), false);
                }
                OrderEvent::StatusUpdated(Err(e)) => {
                    self.busy = false;
                    self.status_is_err = true;
                    self.status_note = e.clone();
                    studio.notify(e, true);
                }
                OrderEvent::Deleted(Ok(del_id)) => {
                    self.busy = false;
                    self.process_store.remove_order(del_id);
                    self.checklist_events
                        .push(OrderChecklistSyncEvent::Deleted(del_id));
                    self.orders.retain(|o| o.id != del_id);
                    if self.selected_id == Some(del_id) {
                        self.active_tracking = None;
                        self.selected_id = self.orders.first().map(|o| o.id);
                        self.draft = self
                            .orders
                            .first()
                            .cloned()
                            .unwrap_or_else(CloudOrder::new_draft);
                        self.is_editing = false;
                        self.show_advanced_fixed = false;
                        self.door_picker_open = false;
                        self.reset_row_editor_from_preset();
                        if let Some(id) = self.selected_id.filter(|&i| i > 0) {
                            self.start_fetch_tracking(ctx, cloud, id);
                        }
                    }
                    self.status_is_err = false;
                    self.status_note = format!("Đã xóa đơn hàng #{del_id}.");
                    studio.notify(self.status_note.clone(), false);
                }
                OrderEvent::Deleted(Err(e)) => {
                    self.busy = false;
                    self.status_is_err = true;
                    self.status_note = e.clone();
                    studio.notify(e, true);
                }
                OrderEvent::TrackingLoaded(Ok((ord_id, tracking, latest_seq))) => {
                    self.tracking_busy = false;
                    if let Some(seq) = latest_seq {
                        self.last_delta_seq = self.last_delta_seq.max(seq);
                        self.delta_initialized = true;
                    }
                    if let Some(pos) = self.orders.iter().position(|o| o.id == ord_id) {
                        sync_order_from_tracking(&mut self.orders[pos], &tracking.order);
                    }
                    if self.draft.id == ord_id || self.selected_id == Some(ord_id) {
                        if !self.is_editing {
                            sync_order_from_tracking(&mut self.draft, &tracking.order);
                        }
                        self.active_tracking = Some(tracking);
                    }
                }
                OrderEvent::TrackingLoaded(Err(_)) => {
                    self.tracking_busy = false;
                }
                OrderEvent::WorkflowActionDone(Ok((msg, tracking, open_print_sz, latest_seq))) => {
                    self.tracking_busy = false;
                    if let Some(seq) = latest_seq {
                        self.last_delta_seq = self.last_delta_seq.max(seq);
                        self.delta_initialized = true;
                    }
                    let ord_id = tracking.order.id;
                    let ord_code = tracking.order.order_code.clone();
                    if let Some(pos) = self.orders.iter().position(|o| o.id == ord_id) {
                        sync_order_from_tracking(&mut self.orders[pos], &tracking.order);
                    }
                    if self.draft.id == ord_id && !self.is_editing {
                        sync_order_from_tracking(&mut self.draft, &tracking.order);
                    }
                    if let Some(sz) = open_print_sz {
                        let base = cloud.api_base.trim_end_matches('/');
                        let labels = build_qr_labels_from_tracking(&tracking, base);
                        if let Err(err) = open_qr_labels_in_browser_with_size(&ord_code, &labels, sz) {
                            studio.notify(err, true);
                        }
                    }
                    self.active_tracking = Some(tracking);
                    self.status_is_err = false;
                    self.status_note = msg.clone();
                    studio.notify(msg, false);
                }
                OrderEvent::WorkflowActionDone(Err(e)) => {
                    self.tracking_busy = false;
                    self.status_is_err = true;
                    self.status_note = e.clone();
                    studio.notify(e, true);
                }
                OrderEvent::DeltaPulled(Ok((latest_seq, evs))) => {
                    self.delta_in_flight = false;
                    let should_notify =
                        apply_delta_cursor(&mut self.last_delta_seq, &mut self.delta_initialized, latest_seq, !evs.is_empty());
                    if should_notify {
                        if let Some(last) = evs.last() {
                            let is_issue = evs.iter().any(|e| e.event_type == "issue.reported");
                            self.status_is_err = is_issue;
                            self.status_note = format!("Đồng bộ từ Server: {}", last.summary);
                            studio.notify(last.summary.clone(), is_issue);
                        }
                        if !self.busy {
                            self.start_fetch_silent(ctx, cloud);
                        }
                        if let Some(sel) = self.selected_id.filter(|&i| i > 0)
                            && evs.iter().any(|e| e.order_id == sel)
                        {
                            if evs
                                .iter()
                                .any(|e| e.order_id == sel && e.event_type == "order.deleted")
                            {
                                self.active_tracking = None;
                            } else {
                                self.start_fetch_tracking(ctx, cloud, sel);
                            }
                        }
                    }
                }
                OrderEvent::DeltaPulled(Err(_)) => {
                    self.delta_in_flight = false;
                }
            }
            ctx.request_repaint();
        }
    }

    pub fn start_fetch(&mut self, ctx: &egui::Context, cloud: &CloudSyncState) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            self.status_is_err = true;
            self.status_note =
                "Chế độ License Key không dùng đồng bộ Tài khoản Web; hãy đăng nhập bằng ID/Pass."
                    .into();
            return;
        };
        self.busy = true;
        self.status_is_err = false;
        self.status_note = "Đang tải danh sách đơn hàng từ Server...".into();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = fetch_orders_remote(&api_base, &headers);
            let _ = tx.send(OrderEvent::Listed { res, silent: false });
            ctx.request_repaint();
        });
    }

    pub fn start_fetch_silent(&mut self, ctx: &egui::Context, cloud: &CloudSyncState) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            return;
        };
        self.busy = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = fetch_orders_remote(&api_base, &headers);
            let _ = tx.send(OrderEvent::Listed { res, silent: true });
            ctx.request_repaint();
        });
    }

    pub fn start_save(&mut self, ctx: &egui::Context, cloud: &CloudSyncState, studio: &mut StudioState) {
        if !cloud.can_create_orders() {
            studio.notify("Tài khoản Chỉ Xem: chờ Admin cấp quyền tạo/sửa đơn.", true);
            return;
        }
        if self.draft.project_name.trim().is_empty() && !self.draft.customer_name.trim().is_empty() {
            self.draft.project_name = self.draft.customer_name.trim().to_string();
        }
        self.draft.recompute_totals();
        if self.draft.order_code.trim().is_empty() || self.draft.customer_name.trim().is_empty() {
            studio.notify("Nhập đủ Mã Đơn hàng và Tên Khách hàng.", true);
            return;
        }
        if self.draft.items.is_empty()
            || self
                .draft
                .items
                .iter()
                .any(|i| i.door_code.trim().is_empty() || i.qty <= 0.0)
        {
            studio.notify("Mỗi dòng cửa phải có Tên sản phẩm / Mã cửa và Số lượng > 0.", true);
            return;
        }
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            studio.notify("Cần đăng nhập bằng Tài khoản (ID/Pass) để tải lên Server.", true);
            return;
        };

        self.busy = true;
        self.status_is_err = false;
        self.status_note = "Đang tải đơn hàng lên Server...".into();
        let payload = self.draft.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = save_order_remote(&api_base, &headers, &payload);
            let _ = tx.send(OrderEvent::Saved(res.map(Box::new)));
            ctx.request_repaint();
        });
    }

    pub fn start_status_update(
        &mut self,
        ctx: &egui::Context,
        cloud: &CloudSyncState,
        id: i64,
        status: &str,
    ) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            self.status_is_err = true;
            self.status_note = "Cần đăng nhập Tài khoản (ID/Pass) để cập nhật trạng thái.".into();
            return;
        };
        self.busy = true;
        let next_status = status.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = update_order_status_remote(&api_base, &headers, id, &next_status);
            let _ = tx.send(OrderEvent::StatusUpdated(res));
            ctx.request_repaint();
        });
    }

    pub fn start_delete(&mut self, ctx: &egui::Context, cloud: &CloudSyncState, id: i64) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            return;
        };
        self.busy = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let res = delete_order_remote(&api_base, &headers, id);
            let _ = tx.send(OrderEvent::Deleted(res));
            ctx.request_repaint();
        });
    }

    pub fn open_web_orders_page(&mut self, cloud: &CloudSyncState) {
        let url = format!("{}/", cloud.api_base.trim_end_matches('/'));
        self.open_url_in_browser(&url);
        if !self.status_is_err {
            self.status_note = "Đã mở trang Web Đặt Hàng.".into();
        }
    }

    pub fn open_url_in_browser(&mut self, url: &str) {
        #[cfg(windows)]
        {
            let mut cmd = Command::new("cmd.exe");
            cmd.args(["/C", "start", "", url]);
            cmd.creation_flags(CREATE_NO_WINDOW);
            if let Err(e) = cmd.spawn() {
                self.status_is_err = true;
                self.status_note = format!("Không mở được trình duyệt: {e}");
                return;
            }
        }
        #[cfg(not(windows))]
        {
            let _ = Command::new("xdg-open").arg(url).spawn();
        }
        self.status_is_err = false;
    }

    pub fn start_fetch_tracking(
        &mut self,
        ctx: &egui::Context,
        cloud: &CloudSyncState,
        order_id: i64,
    ) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            return;
        };
        if order_id <= 0 {
            return;
        }
        self.tracking_busy = true;
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let res = fetch_tracking_remote(&api_base, &headers, order_id)
                .map(|(tr, seq)| (order_id, tr, seq));
            let _ = tx.send(OrderEvent::TrackingLoaded(res));
            ctx_c.request_repaint();
        });
    }

    pub fn start_sale_confirm(
        &mut self,
        ctx: &egui::Context,
        cloud: &CloudSyncState,
        order_id: i64,
        delivery_date: String,
    ) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            return;
        };
        self.tracking_busy = true;
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let res = sale_confirm_remote(&api_base, &headers, order_id, &delivery_date)
                .map(|(tr, seq)| ("✓ Sale đã xác nhận đơn hàng trên App PC!".into(), tr, None, seq));
            let _ = tx.send(OrderEvent::WorkflowActionDone(res));
            ctx_c.request_repaint();
        });
    }

    pub fn start_tech_confirm(
        &mut self,
        ctx: &egui::Context,
        cloud: &CloudSyncState,
        order_id: i64,
    ) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            return;
        };
        self.tracking_busy = true;
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let res = generate_units_remote(&api_base, &headers, order_id)
                .map(|(tr, seq)| ("✓ Kỹ thuật đã xác nhận triển khai SX trên App PC!".into(), tr, None, seq));
            let _ = tx.send(OrderEvent::WorkflowActionDone(res));
            ctx_c.request_repaint();
        });
    }

    pub fn start_generate_and_print_qr(
        &mut self,
        ctx: &egui::Context,
        cloud: &CloudSyncState,
        order_id: i64,
        sz: QrLabelSize,
    ) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            return;
        };
        self.tracking_busy = true;
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let res = generate_units_remote(&api_base, &headers, order_id)
                .map(|(tr, seq)| (format!("✓ Đã đồng bộ & mở in {} tem QR chuẩn!", tr.units.len()), tr, Some(sz), seq));
            let _ = tx.send(OrderEvent::WorkflowActionDone(res));
            ctx_c.request_repaint();
        });
    }

    pub fn start_resolve_issue(
        &mut self,
        ctx: &egui::Context,
        cloud: &CloudSyncState,
        issue_id: i64,
        action: String,
    ) {
        let Some((api_base, headers)) = auth_headers_from_cloud(cloud) else {
            return;
        };
        self.tracking_busy = true;
        let tx = self.tx.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let res = resolve_issue_remote(&api_base, &headers, issue_id, &action)
                .map(|(tr, seq)| ("✓ Đã xử lý & mở khóa cánh cửa!".into(), tr, None, seq));
            let _ = tx.send(OrderEvent::WorkflowActionDone(res));
            ctx_c.request_repaint();
        });
    }
}

pub fn parse_dimensions_from_note(note: &str) -> Option<(f64, f64)> {
    for (i, ch) in note.char_indices() {
        if ch != '×' && ch != 'x' && ch != 'X' {
            continue;
        }
        let left = note[..i].trim_end();
        let right = note[i + ch.len_utf8()..].trim_start();

        let left_digits: String = left
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let right_digits: String = right
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();

        if left_digits.is_empty() || right_digits.is_empty() {
            continue;
        }
        if let (Ok(w), Ok(h)) = (left_digits.parse::<f64>(), right_digits.parse::<f64>())
            && w.is_finite()
            && h.is_finite()
            && w > 0.0
            && h > 0.0
        {
            return Some((w, h));
        }
    }
    None
}

pub fn parse_material_from_note(note: &str) -> String {
    for seg in note.split(['·', '|']) {
        let trimmed = seg.trim();
        if let Some(rest) = trimmed
            .strip_prefix("Màu ")
            .or_else(|| trimmed.strip_prefix("màu "))
        {
            let val = rest.trim();
            if !val.is_empty() {
                return val.to_string();
            }
        }
    }
    "Composite".into()
}

pub fn find_template_index_for_door_code(
    templates: &[DoorTemplate],
    door_code: &str,
) -> Option<usize> {
    let q = door_code.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    if let Some(idx) = templates
        .iter()
        .position(|t| t.name.trim().to_lowercase() == q || t.id.trim().to_lowercase() == q)
    {
        return Some(idx);
    }
    if let Some(style) = mn_door_model::extract_style_code(door_code) {
        let tid = format!("tpl_{}", style.to_ascii_lowercase());
        let prefix = format!("{style} -").to_ascii_lowercase();
        if let Some(idx) = templates.iter().position(|t| {
            t.id.eq_ignore_ascii_case(&tid) || t.name.to_lowercase().starts_with(&prefix)
        }) {
            return Some(idx);
        }
    }
    if let Some(idx) = templates.iter().position(|t| {
        let name = t.name.to_lowercase();
        name.starts_with(&q) || name.contains(&q)
    }) {
        return Some(idx);
    }
    if q.contains("vom")
        || q.contains("vòm")
        || q.contains("kinh")
        || q.contains("kính")
        || q.contains("lá sách")
        || q.contains("la sach")
    {
        return templates.iter().position(|t| {
            let n = t.name.to_lowercase();
            n.contains("vòm") || n.contains("kính")
        });
    }
    if q.contains("soichi")
        || q.contains("soi_chi")
        || q.contains("soi-chi")
        || q.contains("soi chỉ")
        || q.contains("sọc")
        || q.contains("soc")
        || q.contains("nẹp")
        || q.contains("nep")
        || q.contains("huỳnh")
        || q.contains("huynh")
    {
        return templates.iter().position(|t| {
            let n = t.name.to_lowercase();
            n.contains("chỉ") || n.contains("sọc") || n.contains("huỳnh")
        });
    }
    if q.contains("phang") || q.contains("phẳng") {
        return templates.iter().position(|t| {
            let n = t.name.to_lowercase();
            n.contains("phẳng") || n.contains("phang")
        });
    }
    None
}

pub(crate) fn resolve_item_production_dims(order: &CloudOrder, item: &CloudOrderItem) -> Option<(f64, f64)> {
    let mut comp = item.clone();
    compute_item_specs(order, &mut comp);
    if comp.leaf_w > 0.0 && comp.leaf_h > 0.0 {
        Some((comp.leaf_w, comp.leaf_h))
    } else if item.opening_w <= 0.0 && item.opening_h <= 0.0 {
        parse_dimensions_from_note(&item.note)
    } else {
        None
    }
}

pub(crate) fn resolve_item_nesting_material(order: &CloudOrder, item: &CloudOrderItem) -> String {
    let mut comp = item.clone();
    compute_item_specs(order, &mut comp);
    let color = item.color_code.trim();
    let board = comp.board_size.trim();
    if !color.is_empty() && !board.is_empty() {
        format!("{color} · {board}")
    } else if !color.is_empty() {
        color.to_string()
    } else if !board.is_empty() {
        board.to_string()
    } else {
        parse_material_from_note(&item.note)
    }
}

fn sanitize_non_neg(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

/// Đồng bộ kích thước cánh SX, độ sâu khung bao và 5 thông số trừ từ Đơn hàng vào `DoorParams`.
/// Bảo toàn tuyệt đối Value = 0: bất kỳ thông số nào bằng `0.0` giữ nguyên `0.0` (không fallback).
pub(crate) fn apply_order_specs_to_params(
    params: &mut mn_door_model::DoorParams,
    order: &CloudOrder,
    item: &CloudOrderItem,
) -> bool {
    if let Some((w, h)) = resolve_item_production_dims(order, item) {
        params.width = w;
        params.height = h;
    }
    if let Some(kb) = frame_depth_from_wall(item.wall_thick) {
        params.frame_depth = kb;
    }
    params.frame_width = sanitize_non_neg(order.frame_thick);
    params.tech_gap = sanitize_non_neg(order.tech_gap);
    params.floor_gap = sanitize_non_neg(order.floor_gap);
    params.hinge_gap = sanitize_non_neg(order.hinge_gap);
    params.lock_gap = sanitize_non_neg(order.lock_gap);
    params.gap = round1((params.hinge_gap + params.lock_gap) * 0.5);
    true
}

pub(crate) fn load_order_item_to_production(
    studio: &mut StudioState,
    order: &CloudOrder,
    item: &CloudOrderItem,
) {
    let code = item.door_code.trim();
    if let Some(idx) = find_template_index_for_door_code(&studio.templates, code) {
        studio.select_template(idx);
    } else if !code.is_empty() {
        studio.working.name = code.to_string();
    }
    if apply_order_specs_to_params(&mut studio.working.params, order, item) {
        studio.apply_formulas();
        studio.ensure_base_guides();
        studio.fit_requested = true;
    }
    studio.set_active_tab(AppTab::Production);
    let ref_order = if order.order_code.trim().is_empty() {
        "đơn hiện tại"
    } else {
        order.order_code.trim()
    };
    studio.notify(
        format!("Đã nạp mẫu '{}' từ {} sang Tab Sản Xuất.", code, ref_order),
        false,
    );
}

fn url_encode_param(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for b in s.as_bytes() {
        let ch = *b as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            out.push(ch);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn build_deterministic_wing_qr_url(
    api_base: &str,
    order_code: &str,
    item_stt: usize,
    seq: usize,
    qty: usize,
    door_code: &str,
) -> String {
    let wing = format!("D{:02}-{seq:02}/{qty:02}", item_stt.max(1));
    let clean_ord = order_code.trim();
    let clean_door: String = door_code.trim().chars().take(64).collect();
    let base = api_base.trim().trim_end_matches('/');
    if base.is_empty() {
        format!("{clean_ord}|{wing}|{clean_door}")
    } else {
        format!(
            "{base}/m?ord={}&wing={}&door={}",
            url_encode_param(clean_ord),
            url_encode_param(&wing),
            url_encode_param(&clean_door)
        )
    }
}

pub(crate) fn build_item_wing_labels(
    order: &CloudOrder,
    badge_code: &str,
    item: &CloudOrderItem,
    leaf_w: f64,
    leaf_h: f64,
    api_base: &str,
) -> Vec<UnitQrLabel> {
    let qty_usize = (item.qty.round().max(1.0)) as usize;
    let code = item.door_code.trim();
    (1..=qty_usize)
        .map(|seq| UnitQrLabel {
            unit_code: format!("{badge_code}-D{:02}-{seq:02}/{qty_usize:02}", item.stt),
            qr_url: build_deterministic_wing_qr_url(
                api_base,
                badge_code,
                item.stt,
                seq,
                qty_usize,
                code,
            ),
            order_code: badge_code.to_string(),
            customer_name: order.customer_name.trim().to_string(),
            door_code: code.to_string(),
            dims_text: format!("{}×{}mm", leaf_w.round() as i64, leaf_h.round() as i64),
            color_code: item.color_code.trim().to_string(),
            open_dir: item.open_dir.trim().to_string(),
            lock_type: item.lock_type.trim().to_string(),
            sheet_no: 0,
        })
        .collect()
}

fn build_qr_labels_from_order(
    order: &CloudOrder,
    studio: &StudioState,
    api_base: &str,
) -> Vec<UnitQrLabel> {
    let badge_code = if order.order_code.trim().is_empty() {
        "Đơn mới"
    } else {
        order.order_code.trim()
    };
    let mut out = Vec::new();
    for item in &order.items {
        let code = item.door_code.trim();
        if code.is_empty() || item.qty <= 0.0 {
            continue;
        }
        let tpl = find_template_index_for_door_code(&studio.templates, code)
            .and_then(|idx| studio.templates.get(idx))
            .unwrap_or(&studio.working);
        let (w, h) = resolve_item_production_dims(order, item)
            .unwrap_or((tpl.params.width, tpl.params.height));
        out.extend(build_item_wing_labels(order, badge_code, item, w, h, api_base));
    }
    out
}

pub(crate) fn build_qr_labels_from_tracking(tracking: &RemoteOrderTracking, api_base: &str) -> Vec<UnitQrLabel> {
    tracking
        .units
        .iter()
        .map(|u| UnitQrLabel {
            unit_code: u.unit_code.clone(),
            qr_url: build_deterministic_wing_qr_url(
                api_base,
                &tracking.order.order_code,
                u.item_stt,
                u.unit_index.max(1),
                u.unit_total.max(1),
                &u.door_code,
            ),
            order_code: tracking.order.order_code.clone(),
            customer_name: tracking.order.customer_name.clone(),
            door_code: u.door_code.clone(),
            dims_text: format!("{}×{}mm", u.leaf_w.round() as i64, u.leaf_h.round() as i64),
            color_code: u.color_code.clone(),
            open_dir: u.open_dir.clone(),
            lock_type: u.lock_type.clone(),
            sheet_no: u.nesting_sheet_no,
        })
        .collect()
}

fn push_order_to_nesting(
    studio: &mut StudioState,
    nesting: &mut NestingGcodeState,
    order: &CloudOrder,
    tracking: Option<&RemoteOrderTracking>,
    api_base: &str,
) {
    let mut pushed_lines = 0usize;
    let mut pushed_qty = 0usize;
    let badge_code = if order.order_code.trim().is_empty() {
        "Đơn mới"
    } else {
        order.order_code.trim()
    };
    let tracked_labels = tracking.map(|tr| build_qr_labels_from_tracking(tr, api_base));
    let prod_store = crate::production_order_gate::ProductionChecklistStore::load();
    let ord_k = crate::production_order_gate::order_key(order);

    for (item_idx, item) in order.items.iter().enumerate() {
        let code = item.door_code.trim();
        if code.is_empty() || item.qty <= 0.0 {
            continue;
        }
        let mut tpl = if let Some(saved) = prod_store.saved_template(&ord_k, item, item_idx) {
            let mut t = saved.clone();
            if t.name.trim().is_empty() {
                t.name = code.to_string();
            }
            t
        } else {
            let mut t = find_template_index_for_door_code(&studio.templates, code)
                .and_then(|idx| studio.templates.get(idx).cloned())
                .unwrap_or_else(|| studio.working.clone());
            t.name = code.to_string();
            t
        };
        apply_order_specs_to_params(&mut tpl.params, order, item);
        mn_door_model::apply_formulas_to_template(&mut tpl);
        let qty_usize = (item.qty.round().max(1.0)) as usize;
        let material = resolve_item_nesting_material(order, item);

        let unit_labels: Vec<UnitQrLabel> = if let (Some(tr), Some(lbls)) = (tracking, tracked_labels.as_ref()) {
            let matching: Vec<UnitQrLabel> = tr
                .units
                .iter()
                .zip(lbls.iter())
                .filter(|(u, _)| u.item_stt == item.stt)
                .map(|(_, l)| l.clone())
                .collect();
            if !matching.is_empty() {
                matching
            } else {
                build_item_wing_labels(
                    order,
                    badge_code,
                    item,
                    tpl.params.width,
                    tpl.params.height,
                    api_base,
                )
            }
        } else {
            build_item_wing_labels(
                order,
                badge_code,
                item,
                tpl.params.width,
                tpl.params.height,
                api_base,
            )
        };

        nesting.add_template_to_queue_with_qr(
            studio,
            &tpl,
            &material,
            qty_usize,
            (order.id > 0).then_some(order.id),
            badge_code.to_string(),
            unit_labels,
        );
        pushed_lines += 1;
        pushed_qty += qty_usize;
    }

    if pushed_lines == 0 {
        studio.notify("Đơn hàng chưa có dòng cửa hợp lệ để đẩy sang Nesting.", true);
        return;
    }

    nesting.active_order_summary = Some(format!(
        "Đơn: {} · {} ({} cánh)",
        badge_code,
        order.customer_name.trim(),
        nesting.total_queue_pieces()
    ));
    studio.set_active_tab(AppTab::NestingGcode);
    studio.notify(
        format!(
            "Đã đẩy {} mã cửa ({} cái/bộ) từ {} sang Tab Nesting & Gcode.",
            pushed_lines, pushed_qty, badge_code
        ),
        false,
    );
}

fn auth_headers_from_cloud(cloud: &CloudSyncState) -> Option<(String, Vec<(String, String)>)> {
    let c = cloud.cached.as_ref()?;
    if !c.is_account_mode() || c.account_id.trim().is_empty() || c.proof.trim().is_empty() {
        return None;
    }
    Some((
        c.api_base.trim_end_matches('/').to_string(),
        vec![
            ("Content-Type".into(), "application/json".into()),
            ("X-Account-Id".into(), c.account_id.clone()),
            ("X-Account-Hwid".into(), c.machine_hwid.clone()),
            ("X-Account-Proof".into(), c.proof.clone()),
        ],
    ))
}

fn curl_executable() -> &'static str {
    #[cfg(windows)]
    {
        if Path::new(r"C:\Windows\System32\curl.exe").is_file() {
            r"C:\Windows\System32\curl.exe"
        } else {
            "curl"
        }
    }
    #[cfg(not(windows))]
    {
        "curl"
    }
}

fn http_json_headers(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    json_body: Option<&str>,
) -> Result<(u16, String), String> {
    let mut cmd = Command::new(curl_executable());
    cmd.args([
        "-sS",
        "--connect-timeout",
        "10",
        "--max-time",
        "20",
        "-X",
        method,
        "-w",
        "\n%{http_code}",
    ]);
    for (k, v) in headers {
        cmd.args(["-H", &format!("{k}: {v}")]);
    }
    if json_body.is_some() {
        cmd.args(["-d", "@-"]);
        cmd.stdin(Stdio::piped());
    }
    cmd.arg(url);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không chạy được curl.exe: {e}"))?;

    if let Some(body) = json_body
        && let Some(mut stdin) = child.stdin.take()
    {
        stdin
            .write_all(body.as_bytes())
            .map_err(|e| format!("Lỗi ghi request body: {e}"))?;
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("Lỗi chờ phản hồi mạng: {e}"))?;
    if !out.status.success() {
        let err_msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err_msg.is_empty() {
            "Lỗi kết nối mạng".into()
        } else {
            err_msg
        });
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let trimmed = text.trim_end();
    let Some((body_part, code_part)) = trimmed.rsplit_once('\n') else {
        return Err("Phản hồi HTTP không hợp lệ".into());
    };
    let status = code_part
        .trim()
        .parse::<u16>()
        .map_err(|_| "Mã HTTP không hợp lệ".to_string())?;
    Ok((status, body_part.to_string()))
}

fn sync_order_from_tracking(order: &mut CloudOrder, tr: &RemoteTrackingOrder) {
    order.status = tr.status.clone();
    order.delivery_date = tr.delivery_date.clone();
    order.workflow_stage = tr.workflow_stage.clone();
    order.sale_confirmed_by = tr.sale_confirmed_by.clone();
    order.sale_confirmed_at = tr.sale_confirmed_at.clone();
    order.tech_prepared_by = tr.tech_prepared_by.clone();
    order.tech_prepared_at = tr.tech_prepared_at.clone();
    order.total_units = tr.total_units;
    order.completed_units = tr.completed_units;
    order.warehouse_in_units = tr.warehouse_in_units;
    order.warehouse_out_units = tr.warehouse_out_units;
    order.open_issue_count = tr.open_issue_count;
}

fn apply_delta_cursor(
    last_seq: &mut i64,
    initialized: &mut bool,
    resp_seq: i64,
    has_events: bool,
) -> bool {
    let was_initialized = *initialized;
    *initialized = true;
    *last_seq = (*last_seq).max(resp_seq);
    was_initialized && has_events
}

fn fetch_orders_remote(
    api_base: &str,
    headers: &[(String, String)],
) -> Result<(Vec<CloudOrder>, Option<i64>), String> {
    let url = format!("{api_base}/api/v1/orders");
    let (status, body) = http_json_headers("GET", &url, headers, None)?;
    let parsed: OrdersListResp =
        serde_json::from_str(&body).map_err(|e| format!("Lỗi JSON đơn hàng: {e}"))?;
    if status >= 400 || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("Tải đơn hàng thất bại (HTTP {status})")));
    }
    Ok((parsed.orders.unwrap_or_default(), parsed.latest_seq))
}

fn save_order_remote(
    api_base: &str,
    headers: &[(String, String)],
    order: &CloudOrder,
) -> Result<CloudOrder, String> {
    let (method, url) = if order.id > 0 {
        ("PUT", format!("{api_base}/api/v1/orders/{}", order.id))
    } else {
        ("POST", format!("{api_base}/api/v1/orders"))
    };
    let body_str = serde_json::json!({
        "order_code": order.order_code.trim(),
        "project_name": order.project_name.trim(),
        "customer_name": order.customer_name.trim(),
        "customer_phone": order.customer_phone.trim(),
        "customer_address": order.customer_address.trim(),
        "note": order.note.trim(),
        "order_date": order.order_date.trim(),
        "delivery_date": order.delivery_date.trim(),
        "wall_thickness_note": order.wall_thickness_note.trim(),
        "frame_type_note": order.frame_type_note.trim(),
        "drawing_note": order.drawing_note.trim(),
        "prepared_by": order.prepared_by.trim(),
        "production_by": order.production_by.trim(),
        "approved_by": order.approved_by.trim(),
        "frame_thick": order.frame_thick,
        "tech_gap": order.tech_gap,
        "floor_gap": order.floor_gap,
        "hinge_gap": order.hinge_gap,
        "lock_gap": order.lock_gap,
        "status": order.status,
        "items": order.items,
    })
    .to_string();

    let (status, resp) = http_json_headers(method, &url, headers, Some(&body_str))?;
    let parsed: OrderSingleResp =
        serde_json::from_str(&resp).map_err(|e| format!("Lỗi JSON lưu đơn: {e}"))?;
    if status >= 400 || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("Lưu đơn thất bại (HTTP {status})")));
    }
    parsed
        .order
        .ok_or_else(|| "Server không trả về dữ liệu đơn sau khi lưu".into())
}

fn update_order_status_remote(
    api_base: &str,
    headers: &[(String, String)],
    id: i64,
    status: &str,
) -> Result<(i64, String), String> {
    let url = format!("{api_base}/api/v1/orders/{id}/status");
    let body_str = serde_json::json!({ "status": status }).to_string();
    let (http_status, resp) = http_json_headers("PATCH", &url, headers, Some(&body_str))?;
    let parsed: SimpleOkResp =
        serde_json::from_str(&resp).map_err(|e| format!("Lỗi JSON cập nhật trạng thái: {e}"))?;
    if http_status >= 400 || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("Cập nhật trạng thái thất bại (HTTP {http_status})")));
    }
    Ok((id, status.to_string()))
}

fn delete_order_remote(
    api_base: &str,
    headers: &[(String, String)],
    id: i64,
) -> Result<i64, String> {
    let url = format!("{api_base}/api/v1/orders/{id}");
    let (status, resp) = http_json_headers("DELETE", &url, headers, None)?;
    let parsed: SimpleOkResp =
        serde_json::from_str(&resp).map_err(|e| format!("Lỗi JSON xóa đơn: {e}"))?;
    if status >= 400 || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("Xóa đơn thất bại (HTTP {status})")));
    }
    Ok(id)
}

fn parse_tracking_resp(
    status: u16,
    resp: &str,
    err_ctx: &str,
) -> Result<(RemoteOrderTracking, Option<i64>), String> {
    let parsed: TrackingResp =
        serde_json::from_str(resp).map_err(|e| format!("Lỗi JSON {err_ctx}: {e}"))?;
    if status >= 400 || parsed.ok != Some(true) {
        return Err(parsed
            .error
            .unwrap_or_else(|| format!("{err_ctx} thất bại (HTTP {status})")));
    }
    let tracking = parsed
        .tracking
        .ok_or_else(|| format!("Server không trả về dữ liệu {err_ctx}"))?;
    Ok((tracking, parsed.latest_seq))
}

fn fetch_tracking_remote(
    api_base: &str,
    headers: &[(String, String)],
    order_id: i64,
) -> Result<(RemoteOrderTracking, Option<i64>), String> {
    let url = format!("{api_base}/api/v1/workflow/orders/{order_id}/tracking");
    let (status, resp) = http_json_headers("GET", &url, headers, None)?;
    parse_tracking_resp(status, &resp, "tải tiến độ đơn")
}

fn sale_confirm_remote(
    api_base: &str,
    headers: &[(String, String)],
    order_id: i64,
    delivery_date: &str,
) -> Result<(RemoteOrderTracking, Option<i64>), String> {
    let url = format!("{api_base}/api/v1/workflow/orders/{order_id}/sale-confirm");
    let body = serde_json::json!({ "delivery_date": delivery_date }).to_string();
    let (status, resp) = http_json_headers("POST", &url, headers, Some(&body))?;
    parse_tracking_resp(status, &resp, "Sale xác nhận đơn")
}

fn generate_units_remote(
    api_base: &str,
    headers: &[(String, String)],
    order_id: i64,
) -> Result<(RemoteOrderTracking, Option<i64>), String> {
    let url = format!("{api_base}/api/v1/workflow/orders/{order_id}/generate-units");
    let (status, resp) = http_json_headers("POST", &url, headers, Some("{}"))?;
    parse_tracking_resp(status, &resp, "sinh mã QR cánh")
}

fn resolve_issue_remote(
    api_base: &str,
    headers: &[(String, String)],
    issue_id: i64,
    action: &str,
) -> Result<(RemoteOrderTracking, Option<i64>), String> {
    let url = format!("{api_base}/api/v1/workflow/issues/{issue_id}/resolve");
    let body = serde_json::json!({ "action": action, "target_stage": "panel_cut" }).to_string();
    let (status, resp) = http_json_headers("POST", &url, headers, Some(&body))?;
    parse_tracking_resp(status, &resp, "xử lý lỗi cánh")
}

fn fetch_delta_remote(
    api_base: &str,
    headers: &[(String, String)],
    since: i64,
    bootstrap: bool,
) -> Result<(i64, Vec<RemoteDeltaEvent>), String> {
    let url = if bootstrap {
        format!("{api_base}/api/v1/workflow/delta?bootstrap=1")
    } else {
        format!("{api_base}/api/v1/workflow/delta?since={since}")
    };
    let (status, resp) = http_json_headers("GET", &url, headers, None)?;
    if status >= 400 {
        return Err(format!("Delta HTTP {status}"));
    }
    let parsed: DeltaResp =
        serde_json::from_str(&resp).map_err(|e| format!("Lỗi JSON delta: {e}"))?;
    if parsed.ok != Some(true) {
        return Err("Delta not ok".into());
    }
    Ok((
        parsed.latest_seq.unwrap_or(since),
        parsed.events.unwrap_or_default(),
    ))
}

pub fn format_vnd(amount: f64) -> String {
    let rounded = amount.round().max(0.0) as u64;
    let s = rounded.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 4);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    format!("{formatted} đ")
}

pub(crate) fn status_label_color(st: &str) -> (&'static str, Color32, Color32) {
    match st {
        "in_production" => (
            "Đang SX",
            Color32::from_rgb(254, 243, 199),
            Color32::from_rgb(180, 83, 9),
        ),
        "completed" => (
            "Hoàn thành",
            Color32::from_rgb(220, 252, 231),
            COLOR_GOOD,
        ),
        "cancelled" => ("Đã hủy", COLOR_BRAND_RED_SOFT, COLOR_DANGER),
        _ => ("Mới lên đơn", COLOR_PRIMARY_SOFT, COLOR_PRIMARY),
    }
}

const EXCEL_COL_PCTS: [f32; 15] = [
    0.0535, 0.1560, 0.0582, 0.0582, 0.0582, 0.0582, 0.0582, 0.0931, 0.0582, 0.0582, 0.0582,
    0.0582, 0.0582, 0.0582, 0.0582,
];

fn compute_sheet_col_x(sheet_w: f32) -> [f32; 16] {
    let mut xs = [0.0_f32; 16];
    let mut acc = 0.0_f32;
    for (i, pct) in EXCEL_COL_PCTS.iter().enumerate() {
        acc += sheet_w * pct;
        xs[i + 1] = acc.round();
    }
    xs[15] = sheet_w;
    xs
}

fn span_rect(
    x0: f32,
    y: f32,
    h: f32,
    col_x: &[f32; 16],
    c_start: usize,
    c_end_excl: usize,
) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(x0 + col_x[c_start], y),
        egui::pos2(x0 + col_x[c_end_excl], y + h),
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_sheet_cell(
    painter: &egui::Painter,
    rect: egui::Rect,
    bg: Color32,
    border_c: Color32,
    text: &str,
    font: egui::FontId,
    color: Color32,
    h_align: egui::Align,
    wrap: bool,
) {
    painter.rect(
        rect,
        CornerRadius::ZERO,
        bg,
        Stroke::new(1.0, border_c),
        egui::StrokeKind::Inside,
    );
    if text.is_empty() {
        return;
    }
    let wrap_w = if wrap {
        (rect.width() - 8.0).max(12.0)
    } else {
        f32::INFINITY
    };
    let mut job = egui::text::LayoutJob::simple(text.to_string(), font, color, wrap_w);
    job.halign = h_align;
    let galley = painter.layout_job(job);
    let dx = match h_align {
        egui::Align::LEFT => (rect.left() + 4.0) - galley.rect.min.x,
        egui::Align::Center => rect.center().x - galley.rect.center().x,
        egui::Align::RIGHT => (rect.right() - 4.0) - galley.rect.max.x,
    };
    let dy = rect.center().y - galley.rect.center().y;
    let clipped = painter.with_clip_rect(rect.shrink2(egui::vec2(2.0, 1.0)));
    clipped.galley(egui::pos2(dx, dy), galley, color);
}

fn format_dir_display(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let up = trimmed.to_uppercase();
    if up == "LỀ BÊN TAY PHẢI" {
        "LỀ BÊN TAY\nPHẢI".into()
    } else if up == "LỀ BÊN TAY TRÁI" {
        "LỀ BÊN TAY\nTRÁI".into()
    } else {
        trimmed.to_string()
    }
}

pub(crate) fn fmt_comma(v: f64) -> String {
    if !v.is_finite() || v == 0.0 {
        return String::new();
    }
    let r = (v * 10.0).round() / 10.0;
    let int_part = r.trunc() as i64;
    let frac = (r - int_part as f64).abs();
    let abs_s = int_part.abs().to_string();
    let mut out = String::with_capacity(abs_s.len() + abs_s.len() / 3 + 4);
    for (i, ch) in abs_s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let mut res: String = out.chars().rev().collect();
    if int_part < 0 {
        res.insert(0, '-');
    }
    if frac > 0.05 {
        res.push('.');
        res.push_str(&((frac * 10.0).round() as u32).to_string());
    }
    res
}

fn parse_comma_num(s: &str) -> Option<f64> {
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect();
    if cleaned.is_empty() {
        Some(0.0)
    } else {
        cleaned.parse::<f64>().ok()
    }
}

fn parse_opt_num(s: &str) -> Option<f64> {
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect();
    if cleaned.is_empty() {
        None
    } else {
        cleaned.parse::<f64>().ok().filter(|v| *v >= 0.0)
    }
}

const FORM_GAP: f32 = 8.0;
const FORM_LBL_H: f32 = 16.0;
const FORM_LBL_GAP: f32 = 3.0;
const FORM_CTRL_H: f32 = 30.0;
const FORM_ROW_H: f32 = FORM_LBL_H + FORM_LBL_GAP + FORM_CTRL_H;
const FORM_HEAD_LINE: Color32 = Color32::from_rgb(0xEC, 0xEC, 0xEC);

fn compute_grid_col_widths(total_w: f32, gap: f32, weights: &[f32]) -> Vec<f32> {
    if weights.is_empty() {
        return Vec::new();
    }
    let total_gap = gap * (weights.len().saturating_sub(1) as f32);
    let usable = (total_w - total_gap).max(40.0 * weights.len() as f32);
    let sum: f32 = weights.iter().copied().sum::<f32>().max(1e-6);
    weights.iter().map(|w| usable * (w / sum)).collect()
}

fn compute_grid_col_spans(x0: f32, total_w: f32, gap: f32, weights: &[f32]) -> Vec<(f32, f32)> {
    let widths = compute_grid_col_widths(total_w, gap, weights);
    let mut spans = Vec::with_capacity(widths.len());
    let mut x = x0;
    for w in widths {
        spans.push((x, w));
        x += w + gap;
    }
    spans
}

struct FormGridRow {
    row_rect: egui::Rect,
    cols: Vec<(f32, f32)>,
}

impl FormGridRow {
    fn allocate(ui: &mut egui::Ui, total_w: f32, gap: f32, weights: &[f32]) -> Self {
        let (row_rect, _) =
            ui.allocate_exact_size(egui::vec2(total_w, FORM_ROW_H), egui::Sense::hover());
        let cols = compute_grid_col_spans(row_rect.left(), total_w, gap, weights);
        Self { row_rect, cols }
    }

    fn cell(
        &self,
        ui: &mut egui::Ui,
        idx: usize,
        label: &str,
        label_color: Color32,
        add_ctrl: impl FnOnce(&mut egui::Ui, f32),
    ) {
        let Some(&(x, col_w)) = self.cols.get(idx) else {
            return;
        };
        let lbl_rect =
            egui::Rect::from_min_size(egui::pos2(x, self.row_rect.top()), egui::vec2(col_w, FORM_LBL_H));
        let mut lbl_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(lbl_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        lbl_ui.set_clip_rect(lbl_rect.intersect(ui.clip_rect()));
        lbl_ui.add(egui::Label::new(bold_text(label, 11.0).color(label_color)).truncate());

        let ctrl_rect = egui::Rect::from_min_size(
            egui::pos2(x, self.row_rect.top() + FORM_LBL_H + FORM_LBL_GAP),
            egui::vec2(col_w, FORM_CTRL_H),
        );
        let mut ctrl_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(ctrl_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        ctrl_ui.set_width(col_w);
        ctrl_ui.set_max_width(col_w);
        ctrl_ui.spacing_mut().interact_size.y = FORM_CTRL_H;
        ctrl_ui.spacing_mut().item_spacing.x = 4.0;
        add_ctrl(&mut ctrl_ui, col_w);
    }
}

fn draw_card_divider(ui: &mut egui::Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, FORM_HEAD_LINE);
}

fn draw_form_text_edit(
    ui: &mut egui::Ui,
    width: f32,
    value: &mut String,
    hint: &str,
    text_color: Option<Color32>,
    bold: bool,
) {
    let mut edit = egui::TextEdit::singleline(value)
        .hint_text(hint)
        .desired_width(f32::INFINITY)
        .min_size(egui::vec2(width, FORM_CTRL_H))
        .align(egui::Align2::LEFT_CENTER)
        .margin(Margin::symmetric(8, 6));
    edit = if bold {
        edit.font(bold_font(12.0))
    } else {
        edit.font(egui::FontId::proportional(12.0))
    };
    if let Some(c) = text_color {
        edit = edit.text_color(c);
    }
    ui.add_sized([width, FORM_CTRL_H], edit);
}

fn draw_form_drag_value(
    ui: &mut egui::Ui,
    width: f32,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    speed: f64,
    comma_fmt: bool,
    text_color: Option<Color32>,
) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size = egui::vec2(width, FORM_CTRL_H);
        if let Some(c) = text_color {
            ui.visuals_mut().override_text_color = Some(c);
        }
        let mut dv = egui::DragValue::new(value).range(range).speed(speed);
        if comma_fmt {
            dv = dv
                .custom_formatter(|v, _| if v == 0.0 { "0".into() } else { fmt_comma(v) })
                .custom_parser(parse_comma_num);
        }
        ui.add_sized([width, FORM_CTRL_H], dv);
    });
}

pub fn draw_orders_tab(
    ui: &mut egui::Ui,
    studio: &mut StudioState,
    nesting: &mut NestingGcodeState,
    cloud: &CloudSyncState,
    state: &mut CloudOrderState,
    ui_layout: &mut UiLayoutManager,
) {
    let ctx = ui.ctx().clone();

    if state.left_pane_collapsed {
        egui::Panel::left("cloud_orders_left_pane_collapsed")
            .frame(
                egui::Frame::new()
                    .fill(COLOR_PANEL_SUB)
                    .stroke(Stroke::new(1.0, COLOR_LINE))
                    .inner_margin(Margin::symmetric(4, 8)),
            )
            .resizable(false)
            .default_size(COLLAPSED_LEFT_PANE_W)
            .min_size(COLLAPSED_LEFT_PANE_W)
            .max_size(COLLAPSED_LEFT_PANE_W)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    if ui
                        .add(mn_secondary_button("▶", 11.0))
                        .on_hover_text("Mở rộng danh sách đơn hàng")
                        .clicked()
                    {
                        state.left_pane_collapsed = false;
                        let layout = OrdersPaneLayout {
                            left_pane_width: state.left_pane_width,
                            left_pane_collapsed: false,
                        }
                        .clamped();
                        save_orders_pane_layout(&layout);
                        state.last_saved_pane_width = layout.left_pane_width;
                        state.last_saved_pane_collapsed = layout.left_pane_collapsed;
                        ui_layout.set_orders_left(
                            layout.left_pane_width,
                            layout.left_pane_collapsed,
                        );
                    }
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(COLOR_BRAND_ROSE_SOFT)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(4)
                        .inner_margin(Margin::symmetric(4, 3))
                        .show(ui, |ui| {
                            ui.label(
                                bold_text(format!("{}", state.orders.len()), 10.5)
                                    .color(COLOR_BRAND_RED),
                            );
                        });
                });
            });
    } else {
        let left_resp = egui::Panel::left("cloud_orders_left_pane")
            .frame(
                egui::Frame::new()
                    .fill(COLOR_PANEL)
                    .stroke(Stroke::new(1.0, COLOR_LINE))
                    .inner_margin(Margin::same(0)),
            )
            .resizable(true)
            .default_size(state.left_pane_width.clamp(MIN_LEFT_PANE_W, MAX_LEFT_PANE_W))
            .min_size(MIN_LEFT_PANE_W)
            .max_size(MAX_LEFT_PANE_W)
            .show(ui, |ui| {
                with_locked_panel_rect(ui, |ui| {
                    let pane_w = ui.available_width().max(120.0);
                    let hdr_w = (pane_w - 16.0).max(80.0);

                    egui::Frame::new()
                        .fill(COLOR_PANEL_SUB)
                        .inner_margin(Margin::symmetric(8, 7))
                        .show(ui, |ui| {
                            ui.set_width(hdr_w);
                            ui.set_max_width(hdr_w);
                            ui.horizontal(|ui| {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(mn_secondary_button("◀", 10.5))
                                            .on_hover_text("Thu gọn danh sách đơn hàng")
                                            .clicked()
                                        {
                                            state.left_pane_collapsed = true;
                                            let layout = OrdersPaneLayout {
                                                left_pane_width: state.left_pane_width,
                                                left_pane_collapsed: true,
                                            }
                                            .clamped();
                                            save_orders_pane_layout(&layout);
                                            state.last_saved_pane_width = layout.left_pane_width;
                                            state.last_saved_pane_collapsed =
                                                layout.left_pane_collapsed;
                                            ui_layout.set_orders_left(
                                                layout.left_pane_width,
                                                layout.left_pane_collapsed,
                                            );
                                        }
                                        ui.with_layout(
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        brand_text(
                                                            format!(
                                                                "ĐƠN HÀNG ({})",
                                                                state.orders.len()
                                                            ),
                                                            11.5,
                                                        )
                                                        .color(COLOR_BRAND_RED),
                                                    )
                                                    .truncate(),
                                                );
                                            },
                                        );
                                    },
                                );
                            });
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if cloud.can_create_orders()
                                    && ui.add(mn_primary_button("+ Đơn mới", 10.0)).clicked()
                                {
                                    state.selected_id = None;
                                    state.draft = CloudOrder::new_draft();
                                    state.is_editing = true;
                                    state.show_advanced_fixed = false;
                                    state.door_picker_open = false;
                                    state.reset_row_editor_from_preset();
                                }
                                if ui
                                    .add_enabled(!state.busy, mn_secondary_button("↻ Tải", 10.0))
                                    .clicked()
                                {
                                    state.start_fetch(&ctx, cloud);
                                }
                            });
                        });

                    ui.painter().hline(
                        ui.available_rect_before_wrap().x_range(),
                        ui.cursor().top(),
                        Stroke::new(1.0, COLOR_LINE),
                    );

                    egui::ScrollArea::vertical()
                        .id_salt("cloud_orders_list_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Frame::new()
                                .inner_margin(Margin::same(8))
                                .show(ui, |ui| {
                                    let content_w = (ui.available_width() - 4.0).max(80.0);
                                    ui.set_max_width(content_w);
                                    ui.add(
                                        egui::TextEdit::singleline(&mut state.search_query)
                                            .hint_text("Tìm mã đơn, KH, SĐT...")
                                            .desired_width((content_w - 12.0).max(60.0)),
                                    );
                                    ui.add_space(5.0);
                                    ui.horizontal_wrapped(|ui| {
                                        for (code, lbl) in [
                                            ("ALL", "Tất cả"),
                                            ("new", "Mới"),
                                            ("in_production", "Đang SX"),
                                            ("completed", "Xong"),
                                            ("cancelled", "Hủy"),
                                        ] {
                                            let btn = if state.status_filter == code {
                                                mn_primary_button(lbl, 9.5)
                                            } else {
                                                mn_secondary_button(lbl, 9.5)
                                            };
                                            if ui.add(btn).clicked() {
                                                state.status_filter = code.into();
                                            }
                                        }
                                    });
                                    ui.add_space(6.0);

                                    let q = state.search_query.trim().to_lowercase();
                                    let st_f = state.status_filter.clone();
                                    let filtered: Vec<CloudOrder> = state
                                        .orders
                                        .iter()
                                        .filter(|o| {
                                            if st_f != "ALL" && o.status != st_f {
                                                return false;
                                            }
                                            if q.is_empty() {
                                                return true;
                                            }
                                            o.order_code.to_lowercase().contains(&q)
                                                || o.project_name.to_lowercase().contains(&q)
                                                || o.customer_name.to_lowercase().contains(&q)
                                                || o.customer_phone.to_lowercase().contains(&q)
                                        })
                                        .cloned()
                                        .collect();

                                    if filtered.is_empty() {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(
                                                    "Chưa có đơn hàng nào. Hãy lên đơn trên Web hoặc bấm '+ Đơn mới'.",
                                                )
                                                .size(11.0)
                                                .color(COLOR_MUTED),
                                            )
                                            .wrap(),
                                        );
                                    }

                                    let card_inner_w = (content_w - 18.0).max(60.0);
                                    for ord in filtered {
                                        let is_sel = state.selected_id == Some(ord.id);
                                        let (st_lbl, st_bg, st_fg) =
                                            status_label_color(&ord.status);
                                        let src_tag = if ord.created_by_account == "web-guest" {
                                            "Web Khách".to_string()
                                        } else if ord.created_by_account.trim().is_empty() {
                                            "Studio".to_string()
                                        } else {
                                            ord.created_by_account.clone()
                                        };
                                        let resp = egui::Frame::new()
                                            .fill(if is_sel {
                                                COLOR_BRAND_ROSE_SOFT
                                            } else {
                                                COLOR_PANEL
                                            })
                                            .stroke(Stroke::new(
                                                if is_sel { 1.5 } else { 1.0 },
                                                if is_sel { COLOR_BRAND_RED } else { COLOR_LINE },
                                            ))
                                            .corner_radius(6)
                                            .inner_margin(Margin::symmetric(7, 6))
                                            .show(ui, |ui| {
                                                ui.set_width(card_inner_w);
                                                ui.set_max_width(card_inner_w);
                                                ui.horizontal(|ui| {
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            egui::Frame::new()
                                                                .fill(st_bg)
                                                                .corner_radius(CornerRadius::same(
                                                                    4,
                                                                ))
                                                                .inner_margin(Margin::symmetric(
                                                                    5, 2,
                                                                ))
                                                                .show(ui, |ui| {
                                                                    ui.label(
                                                                        bold_text(st_lbl, 9.0)
                                                                            .color(st_fg),
                                                                    );
                                                                });
                                                            ui.with_layout(
                                                                egui::Layout::left_to_right(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.add(
                                                                        egui::Label::new(
                                                                            bold_text(
                                                                                &ord.order_code,
                                                                                11.0,
                                                                            )
                                                                            .color(COLOR_BRAND_RED),
                                                                        )
                                                                        .truncate(),
                                                                    );
                                                                },
                                                            );
                                                        },
                                                    );
                                                });
                                                if !ord.project_name.trim().is_empty() {
                                                    ui.add(
                                                        egui::Label::new(
                                                            bold_text(&ord.project_name, 10.5)
                                                                .color(COLOR_INK),
                                                        )
                                                        .truncate(),
                                                    );
                                                }
                                                let sum_bo: f64 =
                                                    ord.items.iter().map(|i| i.qty.max(0.0)).sum();
                                                let amt_part = if ord.total_amount > 0.0 {
                                                    format!(" · {}", format_vnd(ord.total_amount))
                                                } else {
                                                    String::new()
                                                };
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(format!(
                                                            "{} {} · {} · {} bộ ({} dòng){}",
                                                            ord.customer_name,
                                                            if ord.customer_phone.is_empty() {
                                                                "".into()
                                                             } else {
                                                                format!("({})", ord.customer_phone)
                                                            },
                                                            src_tag,
                                                            sum_bo.round() as i64,
                                                            ord.items.len(),
                                                            amt_part
                                                        ))
                                                        .size(10.0)
                                                        .color(COLOR_MUTED),
                                                    )
                                                    .wrap(),
                                                );
                                                if let Some((wf_lbl, wf_bg, wf_fg)) =
                                                    order_workflow_summary_badge(&ord)
                                                {
                                                    ui.add_space(2.0);
                                                    ui.horizontal_wrapped(|ui| {
                                                        egui::Frame::new()
                                                            .fill(wf_bg)
                                                            .corner_radius(CornerRadius::same(4))
                                                            .inner_margin(Margin::symmetric(5, 1))
                                                            .show(ui, |ui| {
                                                                ui.label(
                                                                    bold_text(&wf_lbl, 9.0)
                                                                        .color(wf_fg),
                                                                );
                                                            });
                                                        if ord.open_issue_count > 0 && !wf_lbl.starts_with("⚠") {
                                                            egui::Frame::new()
                                                                .fill(COLOR_BRAND_RED_SOFT)
                                                                .corner_radius(CornerRadius::same(4))
                                                                .inner_margin(Margin::symmetric(5, 1))
                                                                .show(ui, |ui| {
                                                                    ui.label(
                                                                        bold_text(
                                                                            format!(
                                                                                "⚠ {} lỗi",
                                                                                ord.open_issue_count
                                                                            ),
                                                                            9.0,
                                                                        )
                                                                        .color(COLOR_DANGER),
                                                                    );
                                                                });
                                                        }
                                                    });
                                                }
                                            })
                                            .response
                                            .interact(egui::Sense::click());
                                        if resp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if resp.clicked() {
                                            let picked_id = ord.id;
                                            state.selected_id = Some(picked_id);
                                            state.draft = ord;
                                            state.active_tracking = None;
                                            state.is_editing = false;
                                            state.show_advanced_fixed = false;
                                            state.door_picker_open = false;
                                            state.reset_row_editor_from_preset();
                                            state.start_fetch_tracking(&ctx, cloud, picked_id);
                                        }
                                        ui.add_space(5.0);
                                    }
                                });
                        });
                });
            });

        let actual_w = left_resp
            .response
            .rect
            .width()
            .clamp(MIN_LEFT_PANE_W, MAX_LEFT_PANE_W);
        state.left_pane_width = actual_w;
        ui_layout.set_orders_left(actual_w, state.left_pane_collapsed);
        if !ctx.input(|i| i.pointer.any_down())
            && ((state.left_pane_width - state.last_saved_pane_width).abs() >= 1.0
                || state.left_pane_collapsed != state.last_saved_pane_collapsed)
        {
            let layout = OrdersPaneLayout {
                left_pane_width: state.left_pane_width,
                left_pane_collapsed: state.left_pane_collapsed,
            }
            .clamped();
            save_orders_pane_layout(&layout);
            state.last_saved_pane_width = layout.left_pane_width;
            state.last_saved_pane_collapsed = layout.left_pane_collapsed;
        }
    }

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(COLOR_BG)
                .inner_margin(Margin::same(10)),
        )
        .show(ui, |ui| {
            let panel_avail_w = ui.available_width();
            egui::ScrollArea::vertical()
                .id_salt("cloud_orders_central_vscroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // Action Ribbon
                    egui::Frame::new()
                        .fill(COLOR_PANEL)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let title = if state.draft.id > 0 {
                                    format!("PHIẾU ĐẶT HÀNG #{}", state.draft.order_code)
                                } else {
                                    "PHIẾU ĐẶT HÀNG COMPOSITE".into()
                                };
                                ui.label(brand_text(title, 13.0).color(COLOR_BRAND_RED));

                                let (badge_txt, badge_bg, badge_fg) = if state.is_editing {
                                    (
                                        "ĐANG CHỈNH SỬA",
                                        Color32::from_rgb(0xFF, 0xFB, 0xEB),
                                        Color32::from_rgb(0xB4, 0x53, 0x09),
                                    )
                                } else {
                                    ("CHẾ ĐỘ XEM", COLOR_PANEL_SUB, COLOR_MUTED)
                                };
                                egui::Frame::new()
                                    .fill(badge_bg)
                                    .stroke(Stroke::new(1.0, COLOR_LINE))
                                    .corner_radius(4)
                                    .inner_margin(Margin::symmetric(7, 2))
                                    .show(ui, |ui| {
                                        ui.label(bold_text(badge_txt, 9.5).color(badge_fg));
                                    });

                                ui.add_space(6.0);
                                if !cloud.can_create_orders() {
                                    state.is_editing = false;
                                    ui.label(
                                        bold_text("👁 Chỉ Xem (chờ Admin cấp quyền)", 10.5)
                                            .color(Color32::from_rgb(0xB4, 0x53, 0x09)),
                                    );
                                } else if !state.is_editing {
                                    if ui
                                        .add(mn_brand_red_button("✎ Sửa đơn hàng", 11.0))
                                        .clicked()
                                    {
                                        state.is_editing = true;
                                        state.reset_row_editor_from_preset();
                                    }
                                } else {
                                    if ui
                                        .add_enabled(
                                            !state.busy,
                                            mn_brand_red_button(
                                                if state.draft.id > 0 {
                                                    "LƯU CẬP NHẬT SERVER"
                                                } else {
                                                    "LÊN ĐƠN & TẢI SERVER"
                                                },
                                                11.0,
                                            ),
                                        )
                                        .clicked()
                                    {
                                        state.start_save(&ctx, cloud, studio);
                                    }
                                    if ui
                                        .add(mn_secondary_button("✕ Đóng sửa", 11.0))
                                        .clicked()
                                    {
                                        state.is_editing = false;
                                        state.show_advanced_fixed = false;
                                        state.door_picker_open = false;
                                        state.reset_row_editor_from_preset();
                                        if state.draft.id > 0
                                            && let Some(orig) = state
                                                .orders
                                                .iter()
                                                .find(|o| o.id == state.draft.id)
                                                .cloned()
                                        {
                                            state.draft = orig;
                                        }
                                    }
                                }
                                if ui
                                    .add(mn_secondary_button("Xuất Excel (.xlsx)", 11.0))
                                    .clicked()
                                {
                                    state.draft.recompute_totals();
                                    let safe_code = if state.draft.order_code.trim().is_empty() {
                                        "CHINHUEI".to_string()
                                    } else {
                                        state
                                            .draft
                                            .order_code
                                            .trim()
                                            .chars()
                                            .map(|c| {
                                                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                                                    c
                                                } else {
                                                    '_'
                                                }
                                            })
                                            .collect()
                                    };
                                    let default_name = format!("DON_HANG_CUA_COMPOSITE_{safe_code}.xlsx");
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter("Excel Workbook", &["xlsx"])
                                        .set_file_name(&default_name)
                                        .save_file()
                                    {
                                        match order_xlsx::write_composite_order_xlsx(&path, &state.draft) {
                                            Ok(()) => {
                                                let msg = format!(
                                                    "Đã xuất Excel mẫu nhà máy: {}",
                                                    path.display()
                                                );
                                                state.status_is_err = false;
                                                state.status_note = msg.clone();
                                                studio.notify(msg, false);
                                            }
                                            Err(err) => {
                                                state.status_is_err = true;
                                                state.status_note = err.clone();
                                                studio.notify(err, true);
                                            }
                                        }
                                    }
                                }
                                if cloud.can_create_orders()
                                    && ui
                                        .add(mn_primary_button("Đẩy sang Nesting (Tab 3)", 11.0))
                                        .clicked()
                                {
                                    let ord_snapshot = state.draft.clone();
                                    let tr_ref = state
                                        .active_tracking
                                        .as_ref()
                                        .filter(|t| t.order.id == ord_snapshot.id);
                                    push_order_to_nesting(
                                        studio,
                                        nesting,
                                        &ord_snapshot,
                                        tr_ref,
                                        &cloud.api_base,
                                    );
                                }
                                if ui
                                    .add(mn_secondary_button("Mở Web (/)", 11.0))
                                    .clicked()
                                {
                                    state.open_web_orders_page(cloud);
                                }
                                if state.draft.id > 0 && cloud.can_manage_orders() {
                                    if state.draft.status != "in_production"
                                        && ui
                                            .add_enabled(
                                                !state.busy,
                                                mn_secondary_button("Chuyển Đang SX", 10.5),
                                            )
                                            .clicked()
                                    {
                                        state.start_status_update(
                                            &ctx,
                                            cloud,
                                            state.draft.id,
                                            "in_production",
                                        );
                                    }
                                    if state.draft.status != "completed"
                                        && ui
                                            .add_enabled(
                                                !state.busy,
                                                mn_secondary_button("Hoàn thành", 10.5),
                                            )
                                            .clicked()
                                    {
                                        state.start_status_update(
                                            &ctx,
                                            cloud,
                                            state.draft.id,
                                            "completed",
                                        );
                                    }
                                    if ui
                                        .add_enabled(!state.busy, mn_danger_button("Xóa đơn", 10.5))
                                        .clicked()
                                    {
                                        state.start_delete(&ctx, cloud, state.draft.id);
                                    }
                                }
                            });
                            if !state.status_note.is_empty() || state.draft.id > 0 {
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(&state.status_note)
                                            .size(11.0)
                                            .color(if state.status_is_err {
                                                COLOR_DANGER
                                            } else {
                                                COLOR_MUTED
                                            }),
                                    );
                                    if state.draft.id > 0 && !state.draft.created_at.is_empty() {
                                        let src = if state.draft.created_by_account == "web-guest" {
                                            "Web Khách".to_string()
                                        } else if state.draft.created_by_account.is_empty() {
                                            "Studio".to_string()
                                        } else {
                                            state.draft.created_by_account.clone()
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                " | Nguồn: {} · Tạo lúc: {}",
                                                src, state.draft.created_at
                                            ))
                                            .size(10.5)
                                            .color(COLOR_MUTED),
                                        );
                                    }
                                });
                            }
                        });

                    ui.add_space(6.0);

                    if state.draft.id > 0
                        && let Some(tr) = state
                            .active_tracking
                            .as_ref()
                            .filter(|t| t.order.id == state.draft.id)
                            .cloned()
                    {
                        if let Some(act) = draw_remote_order_process_bar(
                            ui,
                            &tr,
                            cloud,
                            &cloud.api_base,
                            &mut state.details_expanded,
                            state.tracking_busy,
                            panel_avail_w,
                        ) {
                            match act {
                                WorkflowBarAction::SaleConfirm {
                                    order_id,
                                    delivery_date,
                                } => {
                                    state.start_sale_confirm(&ctx, cloud, order_id, delivery_date);
                                }
                                WorkflowBarAction::TechConfirm { order_id } => {
                                    state.start_tech_confirm(&ctx, cloud, order_id);
                                }
                                WorkflowBarAction::GenerateAndPrintQr { order_id, size } => {
                                    state.start_generate_and_print_qr(&ctx, cloud, order_id, size);
                                }
                                WorkflowBarAction::PrintExistingQr(sz) => {
                                    let mut labels =
                                        build_qr_labels_from_tracking(&tr, &cloud.api_base);
                                    if labels.is_empty() {
                                        labels = build_qr_labels_from_order(
                                            &state.draft,
                                            studio,
                                            &cloud.api_base,
                                        );
                                    }
                                    if let Err(err) =
                                        open_qr_labels_in_browser_with_size(&tr.order.order_code, &labels, sz)
                                    {
                                        studio.notify(err, true);
                                    }
                                }
                                WorkflowBarAction::OpenUrl(url) => {
                                    state.open_url_in_browser(&url);
                                }
                                WorkflowBarAction::ResolveIssue { issue_id, action } => {
                                    state.start_resolve_issue(&ctx, cloud, issue_id, action);
                                }
                                WorkflowBarAction::RefreshTracking(order_id) => {
                                    state.start_fetch_tracking(&ctx, cloud, order_id);
                                }
                            }
                        }
                    } else {
                        let order_key =
                            OrderProcessStore::order_key(state.draft.id, &state.draft.order_code);
                        let actor = actor_name_from_cloud(cloud);
                        let order_label = if state.draft.order_code.trim().is_empty() {
                            "Đơn nháp (mô phỏng)"
                        } else {
                            state.draft.order_code.trim()
                        };
                        if let Some(change) = draw_order_process_bar(
                            ui,
                            &mut state.process_store,
                            &order_key,
                            order_label,
                            &actor,
                            panel_avail_w,
                        ) {
                            let prev_status = state.draft.status.clone();
                            state.draft.status = change.derived_status.into();
                            if state.draft.id > 0
                                && let Some(pos) =
                                    state.orders.iter().position(|o| o.id == state.draft.id)
                            {
                                state.orders[pos].status = change.derived_status.into();
                            }
                            state.status_is_err = false;
                            state.status_note = change.toast_msg.clone();
                            studio.notify(change.toast_msg, false);
                            if state.draft.id > 0
                                && prev_status != change.derived_status
                                && !state.busy
                                && auth_headers_from_cloud(cloud).is_some()
                            {
                                state.start_status_update(
                                    &ctx,
                                    cloud,
                                    state.draft.id,
                                    change.derived_status,
                                );
                            }
                        }
                    }

                    ui.add_space(6.0);

                    if state.is_editing {
                    // VÙNG 1 — CARD A: THÔNG TIN ĐƠN HÀNG (KHÔNG CỐ ĐỊNH -> TÁCH NHẬP)
                    egui::Frame::new()
                        .fill(COLOR_PANEL)
                        .stroke(Stroke::new(1.0, COLOR_LINE))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            let card_inner_w =
                                (panel_avail_w - 44.0).min(ui.available_width()).max(560.0);
                            ui.set_width(card_inner_w);

                            ui.horizontal(|ui| {
                                ui.label(
                                    brand_text(
                                        "1. THÔNG TIN ĐƠN HÀNG (NHẬP LIỆU → TỰ ĐỘNG ĐỔ LÊN PHIẾU CHUẨN BÊN DƯỚI)",
                                        11.5,
                                    )
                                    .color(COLOR_PRIMARY),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let (cur_lbl, _, _) = status_label_color(&state.draft.status);
                                        egui::ComboBox::from_id_salt("order_status_cb_top")
                                            .selected_text(cur_lbl)
                                            .width(118.0)
                                            .show_ui(ui, |ui| {
                                                for (code, lbl) in [
                                                    ("new", "Mới lên đơn"),
                                                    ("in_production", "Đang sản xuất"),
                                                    ("completed", "Hoàn thành"),
                                                    ("cancelled", "Đã hủy"),
                                                ] {
                                                    ui.selectable_value(
                                                        &mut state.draft.status,
                                                        code.to_string(),
                                                        lbl,
                                                    );
                                                }
                                            });
                                        ui.label(bold_text("Trạng thái:", 10.5).color(COLOR_MUTED));
                                    },
                                );
                            });

                            ui.add_space(6.0);
                            draw_card_divider(ui, card_inner_w);
                            ui.add_space(8.0);

                            let red_c = Color32::from_rgb(0xFF, 0x00, 0x00);
                            let blue_c = Color32::from_rgb(0x00, 0x00, 0xFF);

                            let row1 = FormGridRow::allocate(ui, card_inner_w, FORM_GAP, &[1.0; 5]);
                            row1.cell(ui, 0, "Tên khách hàng / Đại lý *", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.draft.customer_name, "Họ tên KH...", None, false);
                            });
                            row1.cell(ui, 1, "Số điện thoại *", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.draft.customer_phone, "09xx...", None, false);
                            });
                            row1.cell(ui, 2, "Mã đơn hàng", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.draft.order_code, "CH-...", Some(red_c), true);
                            });
                            row1.cell(ui, 3, "Ngày lập đơn", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.draft.order_date, "dd/mm/yyyy", None, false);
                            });
                            row1.cell(ui, 4, "Dự kiến giao hàng", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.draft.delivery_date, "dd/mm/yyyy", Some(blue_c), true);
                            });

                            ui.add_space(8.0);

                            let row2 = FormGridRow::allocate(ui, card_inner_w, FORM_GAP, &[1.0; 5]);
                            row2.cell(ui, 0, "Công trình / Dự án", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.draft.project_name, "Tên công trình...", None, false);
                            });
                            row2.cell(ui, 1, "Địa chỉ giao hàng", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.draft.customer_address, "Địa chỉ...", None, false);
                            });
                            row2.cell(ui, 2, "Độ dày tường (ghi chú)", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.draft.wall_thickness_note, "Theo bảng chi tiết", None, false);
                            });
                            row2.cell(ui, 3, "Loại khung bao (ghi chú)", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.draft.frame_type_note, "Khung 100 / 122 / 160 / 202", None, false);
                            });
                            row2.cell(ui, 4, "Ghi chú đơn hàng", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.draft.note, "Ghi chú xưởng...", None, false);
                            });

                            ui.add_space(8.0);

                            egui::Frame::new()
                                .fill(COLOR_PANEL_SUB)
                                .stroke(Stroke::new(1.0, COLOR_LINE))
                                .corner_radius(4)
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    let adv_inner_w = (card_inner_w - 22.0).max(520.0);
                                    ui.set_width(adv_inner_w);

                                    let toggle_arrow = if state.show_advanced_fixed { "▾" } else { "▸" };
                                    let toggle_txt = format!(
                                        "{toggle_arrow} ⚙ Phần cố định nhà máy (Thông số KT 27 / 7 / 10 / 4 / 4 · Bản vẽ · Chữ ký)"
                                    );
                                    let hdr_resp = ui
                                        .allocate_ui_with_layout(
                                            egui::vec2(adv_inner_w, 20.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        brand_text(toggle_txt, 10.5).color(COLOR_PRIMARY),
                                                    )
                                                    .selectable(false),
                                                );
                                            },
                                        )
                                        .response
                                        .interact(egui::Sense::click())
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if hdr_resp.clicked() {
                                        state.show_advanced_fixed = !state.show_advanced_fixed;
                                    }

                                    if state.show_advanced_fixed {
                                        ui.add_space(8.0);
                                        let tech_row = FormGridRow::allocate(ui, adv_inner_w, FORM_GAP, &[1.0; 6]);
                                        tech_row.cell(ui, 0, "1. Dày khung (mm)", COLOR_INK, |ui, w| {
                                            draw_form_drag_value(ui, w, &mut state.draft.frame_thick, 0.0..=200.0, 0.5, false, None);
                                        });
                                        tech_row.cell(ui, 1, "2. Hở con bọ (mm)", red_c, |ui, w| {
                                            draw_form_drag_value(ui, w, &mut state.draft.tech_gap, 0.0..=200.0, 0.5, false, Some(red_c));
                                        });
                                        tech_row.cell(ui, 2, "3. Hở nền (mm)", COLOR_INK, |ui, w| {
                                            draw_form_drag_value(ui, w, &mut state.draft.floor_gap, 0.0..=200.0, 0.5, false, None);
                                        });
                                        tech_row.cell(ui, 3, "4. Hở lề (mm)", COLOR_INK, |ui, w| {
                                            draw_form_drag_value(ui, w, &mut state.draft.hinge_gap, 0.0..=200.0, 0.5, false, None);
                                        });
                                        tech_row.cell(ui, 4, "5. Hở mồm khóa (mm)", COLOR_INK, |ui, w| {
                                            draw_form_drag_value(ui, w, &mut state.draft.lock_gap, 0.0..=200.0, 0.5, false, None);
                                        });
                                        tech_row.cell(ui, 5, " ", COLOR_INK, |ui, w| {
                                            if ui
                                                .add_sized([w, FORM_CTRL_H], mn_secondary_button("Mặc định xưởng", 10.5))
                                                .clicked()
                                            {
                                                state.draft.frame_thick = 27.0;
                                                state.draft.tech_gap = 7.0;
                                                state.draft.floor_gap = 10.0;
                                                state.draft.hinge_gap = 4.0;
                                                state.draft.lock_gap = 4.0;
                                            }
                                        });

                                        ui.add_space(8.0);
                                        let draw_row = FormGridRow::allocate(ui, adv_inner_w, FORM_GAP, &[1.0]);
                                        draw_row.cell(ui, 0, "Ghi chú Mục IV (Bản vẽ sản xuất)", COLOR_INK, |ui, w| {
                                            draw_form_text_edit(
                                                ui,
                                                w,
                                                &mut state.draft.drawing_note,
                                                "Xem file bản vẽ kỹ thuật chi tiết đính kèm...",
                                                None,
                                                false,
                                            );
                                        });

                                        ui.add_space(8.0);
                                        let sig_row = FormGridRow::allocate(ui, adv_inner_w, FORM_GAP, &[1.0; 3]);
                                        sig_row.cell(ui, 0, "Lập biểu", COLOR_INK, |ui, w| {
                                            draw_form_text_edit(ui, w, &mut state.draft.prepared_by, "Người lập biểu", None, false);
                                        });
                                        sig_row.cell(ui, 1, "Bộ phận sản xuất", COLOR_INK, |ui, w| {
                                            draw_form_text_edit(ui, w, &mut state.draft.production_by, "Bộ phận sản xuất", None, false);
                                        });
                                        sig_row.cell(ui, 2, "Phê duyệt", COLOR_INK, |ui, w| {
                                            draw_form_text_edit(ui, w, &mut state.draft.approved_by, "Phê duyệt", None, false);
                                        });
                                    }
                                });
                        });

                    ui.add_space(6.0);

                    // VÙNG 1 — CARD B: NHẬP / SỬA CHI TIẾT BỘ CỬA (TÁCH NHẬP TỪNG BỘ)
                    egui::Frame::new()
                        .fill(COLOR_PANEL)
                        .stroke(Stroke::new(
                            1.0,
                            if state.editing_row_idx.is_some() {
                                Color32::from_rgb(0x25, 0x63, 0xEB)
                            } else {
                                COLOR_LINE
                            },
                        ))
                        .corner_radius(6)
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            let card_inner_w =
                                (panel_avail_w - 44.0).min(ui.available_width()).max(560.0);
                            ui.set_width(card_inner_w);

                            ui.horizontal(|ui| {
                                ui.label(
                                    brand_text("2. NHẬP / SỬA CHI TIẾT BỘ CỬA", 11.5)
                                        .color(COLOR_PRIMARY),
                                );
                                let (badge_txt, badge_bg, badge_fg) =
                                    if let Some(ei) = state.editing_row_idx {
                                        (
                                            format!("✎ Đang sửa dòng #{}", ei + 1),
                                            Color32::from_rgb(0xFF, 0xFB, 0xEB),
                                            Color32::from_rgb(0xB4, 0x53, 0x09),
                                        )
                                    } else {
                                        (
                                            "+ Nhập dòng cửa mới".to_string(),
                                            COLOR_PRIMARY_SOFT,
                                            COLOR_PRIMARY,
                                        )
                                    };
                                egui::Frame::new()
                                    .fill(badge_bg)
                                    .corner_radius(3)
                                    .inner_margin(Margin::symmetric(8, 2))
                                    .show(ui, |ui| {
                                        ui.label(bold_text(badge_txt, 10.0).color(badge_fg));
                                    });
                                if state.editing_row_idx.is_some() {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.add(mn_secondary_button("Hủy chọn / Nhập mới", 10.0)).clicked() {
                                                state.reset_row_editor_from_preset();
                                            }
                                        },
                                    );
                                }
                            });

                            ui.add_space(6.0);
                            draw_card_divider(ui, card_inner_w);
                            ui.add_space(8.0);

                            let ed_row1 = FormGridRow::allocate(
                                ui,
                                card_inner_w,
                                FORM_GAP,
                                &[2.35, 0.90, 0.90, 0.85, 0.70],
                            );
                            ed_row1.cell(ui, 0, "Tên sản phẩm (Mã cửa 2027)", COLOR_INK, |ui, w| {
                                let pick_w = 94.0;
                                let input_w = (w - pick_w - 4.0).max(80.0);
                                let prev_door_code = state.item_editor.door_code.clone();
                                draw_form_text_edit(
                                    ui,
                                    input_w,
                                    &mut state.item_editor.door_code,
                                    "VD: W1-100-7502200-W06",
                                    None,
                                    false,
                                );
                                if state.item_editor.door_code != prev_door_code {
                                    sync_item_door_type(&mut state.item_editor);
                                }
                                if ui
                                    .add_sized(
                                        [pick_w, FORM_CTRL_H],
                                        mn_secondary_button("Chọn mẫu", 10.5),
                                    )
                                    .on_hover_text("Mở bảng chọn mẫu cửa dạng hình ảnh")
                                    .clicked()
                                {
                                    state.door_picker_open = true;
                                }
                            });

                            let prev_ow = state.item_editor.opening_w;
                            let prev_oh = state.item_editor.opening_h;
                            let prev_wt = state.item_editor.wall_thick;
                            ed_row1.cell(ui, 1, "Rộng ô chờ (mm)", COLOR_INK, |ui, w| {
                                draw_form_drag_value(ui, w, &mut state.item_editor.opening_w, 0.0..=5000.0, 1.0, true, None);
                            });
                            ed_row1.cell(ui, 2, "Cao ô chờ (mm)", COLOR_INK, |ui, w| {
                                draw_form_drag_value(ui, w, &mut state.item_editor.opening_h, 0.0..=5000.0, 1.0, true, None);
                            });
                            ed_row1.cell(ui, 3, "Dày tường (mm)", COLOR_INK, |ui, w| {
                                draw_form_drag_value(ui, w, &mut state.item_editor.wall_thick, 0.0..=1000.0, 1.0, true, None);
                            });
                            if (state.item_editor.opening_w - prev_ow).abs() > 1e-6
                                || (state.item_editor.opening_h - prev_oh).abs() > 1e-6
                                || (state.item_editor.wall_thick - prev_wt).abs() > 1e-6
                            {
                                sync_item_product_code(&mut state.item_editor);
                            }
                            ed_row1.cell(ui, 4, "Số lượng (bộ)", COLOR_INK, |ui, w| {
                                draw_form_drag_value(ui, w, &mut state.item_editor.qty, 0.0..=10_000.0, 1.0, true, None);
                            });

                            ui.add_space(8.0);

                            let ed_row2 = FormGridRow::allocate(
                                ui,
                                card_inner_w,
                                FORM_GAP,
                                &[1.40, 1.20, 1.20, 0.95, 0.95],
                            );
                            ed_row2.cell(ui, 0, "Mã màu (Bảng 2.3)", COLOR_INK, |ui, w| {
                                let pick_w = 68.0;
                                let input_w = (w - pick_w - 4.0).max(60.0);
                                let prev_color = state.item_editor.color_code.clone();
                                draw_form_text_edit(
                                    ui,
                                    input_w,
                                    &mut state.item_editor.color_code,
                                    "VD: T05, W06, CHERRY",
                                    None,
                                    false,
                                );
                                egui::ComboBox::from_id_salt("ed_color_pick_cb")
                                    .selected_text("Màu")
                                    .width(pick_w)
                                    .show_ui(ui, |ui| {
                                        for (col, label, rgb) in FACTORY_COLOR_SWATCHES {
                                            ui.horizontal(|ui| {
                                                let (sw_rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(12.0, 12.0),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    sw_rect,
                                                    CornerRadius::same(2),
                                                    Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                                                );
                                                if ui
                                                    .selectable_label(state.item_editor.color_code.eq_ignore_ascii_case(col), *label)
                                                    .clicked()
                                                {
                                                    state.item_editor.color_code = (*col).to_string();
                                                }
                                            });
                                        }
                                    });
                                if state.item_editor.color_code != prev_color {
                                    sync_item_product_code(&mut state.item_editor);
                                }
                            });

                            ed_row2.cell(ui, 1, "Hướng mở", COLOR_INK, |ui, w| {
                                let dir_sel_txt = if state.item_editor.open_dir.trim().is_empty() {
                                    "-- Chọn hướng mở --"
                                } else {
                                    state.item_editor.open_dir.trim()
                                };
                                egui::ComboBox::from_id_salt("ed_dir_pick_cb")
                                    .selected_text(dir_sel_txt)
                                    .truncate()
                                    .width(w)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(state.item_editor.open_dir.is_empty(), "(Trống)")
                                            .clicked()
                                        {
                                            state.item_editor.open_dir.clear();
                                        }
                                        for dir in FACTORY_OPEN_DIRS {
                                            if ui
                                                .selectable_label(state.item_editor.open_dir == *dir, *dir)
                                                .clicked()
                                            {
                                                state.item_editor.open_dir = (*dir).to_string();
                                            }
                                        }
                                    });
                            });

                            ed_row2.cell(ui, 2, "Loại khóa (Chỉ khoan lỗ khóa)", COLOR_INK, |ui, w| {
                                let pick_w = 28.0;
                                let input_w = (w - pick_w - 4.0).max(60.0);
                                draw_form_text_edit(
                                    ui,
                                    input_w,
                                    &mut state.item_editor.lock_type,
                                    "Khóa tay gạt...",
                                    None,
                                    false,
                                );
                                egui::ComboBox::from_id_salt("ed_lock_pick_cb")
                                    .selected_text("")
                                    .width(pick_w)
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(state.item_editor.lock_type.is_empty(), "(Trống)")
                                            .clicked()
                                        {
                                            state.item_editor.lock_type.clear();
                                        }
                                        for lk in FACTORY_LOCK_TYPES {
                                            if ui
                                                .selectable_label(state.item_editor.lock_type == *lk, *lk)
                                                .clicked()
                                            {
                                                state.item_editor.lock_type = (*lk).to_string();
                                            }
                                        }
                                    });
                            });

                            ed_row2.cell(ui, 3, "Ghi đè Khung dài", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.editor_ov_long, "Auto", None, false);
                            });
                            ed_row2.cell(ui, 4, "Ghi đè Khung ngắn", COLOR_INK, |ui, w| {
                                draw_form_text_edit(ui, w, &mut state.editor_ov_short, "Auto", None, false);
                            });

                            ui.add_space(8.0);
                            let tech_preview_ord = CloudOrder {
                                frame_thick: state.draft.frame_thick,
                                tech_gap: state.draft.tech_gap,
                                floor_gap: state.draft.floor_gap,
                                hinge_gap: state.draft.hinge_gap,
                                lock_gap: state.draft.lock_gap,
                                ..Default::default()
                            };
                            let mut preview_it = state.item_editor.clone();
                            sync_item_door_type(&mut preview_it);
                            preview_it.frame_long_override = parse_opt_num(&state.editor_ov_long);
                            preview_it.frame_short_override = parse_opt_num(&state.editor_ov_short);
                            compute_item_specs(&tech_preview_ord, &mut preview_it);

                            let leaf_txt = if preview_it.opening_w > 0.0 || preview_it.opening_h > 0.0 {
                                format!(
                                    "{} × {} mm",
                                    fmt_comma(preview_it.leaf_w),
                                    fmt_comma(preview_it.leaf_h)
                                )
                            } else {
                                "--".into()
                            };
                            let board_txt = if preview_it.board_size.is_empty() {
                                "--"
                            } else {
                                &preview_it.board_size
                            };
                            let frame_txt = if preview_it.frame_type.is_empty() {
                                "--"
                            } else {
                                &preview_it.frame_type
                            };
                            let fl_show = preview_it.frame_long_override.unwrap_or(preview_it.frame_long);
                            let fs_show = preview_it.frame_short_override.unwrap_or(preview_it.frame_short);
                            let bar_txt = if fl_show > 0.0 || fs_show > 0.0 {
                                format!("Dài {} · Ngắn {}", fmt_comma(fl_show), fmt_comma(fs_show))
                            } else {
                                "--".into()
                            };

                            let spec_line = format!(
                                "Cánh SX: {}  ·  Khổ tấm: {}  ·  Khung bao: {}  ·  Thanh khung: {}",
                                leaf_txt, board_txt, frame_txt, bar_txt
                            );

                            egui::Frame::new()
                                .fill(Color32::from_rgb(0xF0, 0xF5, 0xF8))
                                .stroke(Stroke::new(1.0, Color32::from_rgb(0xCC, 0xD6, 0xE0)))
                                .corner_radius(4)
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    let bar_inner_w = (card_inner_w - 22.0).max(520.0);
                                    ui.set_width(bar_inner_w);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            bold_text(&spec_line, 11.0)
                                                .color(Color32::from_rgb(0x1B, 0x44, 0x86)),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.add(mn_secondary_button("Làm mới ô", 10.0)).clicked() {
                                                    state.reset_row_editor();
                                                }
                                                if let Some(ei) = state.editing_row_idx {
                                                    if ui.add(mn_danger_button("× Xóa dòng", 10.0)).clicked() {
                                                        if ei < state.draft.items.len() {
                                                            state.draft.items.remove(ei);
                                                        }
                                                        state.reset_row_editor_from_preset();
                                                    }
                                                    if ui.add(mn_secondary_button("Thiết kế (Tab 2)", 10.0)).clicked() {
                                                        let ord_snap = state.draft.clone();
                                                        state.pending_production_open = Some((ord_snap.clone(), ei));
                                                        load_order_item_to_production(studio, &ord_snap, &preview_it);
                                                    }
                                                    if ui.add(mn_secondary_button("+ Nhân bản", 10.0)).clicked() {
                                                        let mut dup = preview_it.clone();
                                                        dup.id = 0;
                                                        dup.stt = state.draft.items.len() + 1;
                                                        state.draft.items.push(dup);
                                                        let next_idx = state.draft.items.len() - 1;
                                                        state.select_row_for_edit(next_idx);
                                                    }
                                                    if ui
                                                        .add(mn_primary_button(
                                                            &format!("✓ Cập nhật dòng #{}", ei + 1),
                                                            10.5,
                                                        ))
                                                        .clicked()
                                                    {
                                                        let updated_snap = preview_it.clone();
                                                        if ei < state.draft.items.len() {
                                                            let mut updated = preview_it;
                                                            updated.stt = ei + 1;
                                                            state.draft.items[ei] = updated;
                                                        }
                                                        state.status_is_err = false;
                                                        state.status_note = format!("Đã cập nhật dòng #{}.", ei + 1);
                                                        state.capture_last_item_preset(&updated_snap);
                                                        state.reset_row_editor_from_preset();
                                                    }
                                                } else if ui
                                                    .add(mn_primary_button("+ Thêm dòng vào phiếu", 10.5))
                                                    .clicked()
                                                {
                                                    if preview_it.door_code.trim().is_empty()
                                                        && preview_it.opening_w <= 0.0
                                                        && preview_it.opening_h <= 0.0
                                                        && preview_it.color_code.trim().is_empty()
                                                    {
                                                        state.status_is_err = true;
                                                        state.status_note = "Vui lòng nhập Mẫu cửa hoặc kích thước trước khi thêm.".into();
                                                    } else {
                                                        let mut added = preview_it;
                                                        added.id = 0;
                                                        added.stt = state.draft.items.len() + 1;
                                                        state.capture_last_item_preset(&added);
                                                        state.draft.items.push(added);
                                                        state.status_is_err = false;
                                                        state.status_note = format!("Đã thêm dòng #{} vào phiếu.", state.draft.items.len());
                                                        state.reset_row_editor_from_preset();
                                                    }
                                                }
                                            },
                                        );
                                    });
                                });
                        });

                    ui.add_space(6.0);
                    }

                    // VÙNG 2: PHIẾU HIỂN THỊ CHUẨN UI MẪU EXCEL (VẼ BẰNG PAINTER — THẲNG HÀNG 100%, CLICK ĐỂ SỬA)
                    egui::ScrollArea::horizontal()
                        .id_salt("cloud_orders_sheet_hscroll")
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let navy_banner = Color32::from_rgb(0x10, 0x36, 0x5D);
                            let blue_banner = Color32::from_rgb(0x2B, 0x4B, 0x7D);
                            let sec_bar = Color32::from_rgb(0x1B, 0x36, 0x5D);
                            let tbl_head = Color32::from_rgb(0x23, 0x46, 0x6D);
                            let lbl_bg = Color32::from_rgb(0xF0, 0xF5, 0xF8);
                            let cust_bg = Color32::from_rgb(0xED, 0xF2, 0xF9);
                            let sub_bg = Color32::from_rgb(0xF8, 0xF9, 0xFB);
                            let hl_door = Color32::from_rgb(0xFF, 0xF2, 0xCC);
                            let alt_door = Color32::from_rgb(0xF2, 0xF2, 0xF2);
                            let ov_bg = Color32::from_rgb(0xFF, 0xFB, 0xEB);
                            let ov_fg = Color32::from_rgb(0xB4, 0x53, 0x09);
                            let grid_line = Color32::from_rgb(0xCC, 0xD6, 0xE0);
                            let head_line = Color32::from_rgb(0x8D, 0xA4, 0xBE);
                            let txt_navy = Color32::from_rgb(0x1E, 0x39, 0x89);
                            let txt_tech = Color32::from_rgb(0x14, 0x4C, 0x99);
                            let txt_mat = Color32::from_rgb(0x1B, 0x44, 0x86);
                            let txt_cust = Color32::from_rgb(0x26, 0x33, 0x4C);
                            let txt_red = Color32::from_rgb(0xFF, 0x00, 0x00);
                            let txt_blue = Color32::from_rgb(0x00, 0x00, 0xFF);
                            let txt_muted = Color32::from_rgb(0x66, 0x72, 0x84);
                            let txt_draw = Color32::from_rgb(0x46, 0x54, 0x69);
                            let txt_sig_sub = Color32::from_rgb(0x63, 0x74, 0x8A);
                            let txt_sig_name = Color32::from_rgb(0x1E, 0x29, 0x3A);
                            let txt_ink = Color32::from_rgb(0x11, 0x18, 0x27);

                            let sheet_w = (panel_avail_w - 26.0).clamp(1260.0, 1520.0);
                            let col_x = compute_sheet_col_x(sheet_w);

                            state.draft.recompute_totals();
                            let total_qty: f64 = state.draft.items.iter().map(|i| i.qty.max(0.0)).sum();
                            let tech_snap = CloudOrder {
                                frame_thick: state.draft.frame_thick,
                                tech_gap: state.draft.tech_gap,
                                floor_gap: state.draft.floor_gap,
                                hinge_gap: state.draft.hinge_gap,
                                lock_gap: state.draft.lock_gap,
                                ..Default::default()
                            };
                            for (idx, it) in state.draft.items.iter_mut().enumerate() {
                                it.stt = idx + 1;
                                compute_item_specs(&tech_snap, it);
                            }

                            let mut clicked_edit_row: Option<usize> = None;
                            let mut clicked_blank_row = false;

                            egui::Frame::new()
                                .fill(Color32::WHITE)
                                .stroke(Stroke::new(1.0, COLOR_LINE))
                                .corner_radius(4)
                                .inner_margin(Margin::same(8))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

                                    // R02: Single-line Split Navy Banner (B2:E2 | F2:P2)
                                    let (banner_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sheet_w, 28.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let p = ui.painter();
                                        let x0 = banner_rect.left();
                                        let y0 = banner_rect.top();
                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y0, 28.0, &col_x, 0, 4),
                                            navy_banner,
                                            navy_banner,
                                            "CÔNG TY CỔ PHẦN CÔNG NGHỆ NHỰA CHIN HUEI",
                                            bold_font(11.5),
                                            Color32::WHITE,
                                            egui::Align::Center,
                                            false,
                                        );
                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y0, 28.0, &col_x, 4, 15),
                                            blue_banner,
                                            blue_banner,
                                            "ĐƠN ĐẶT HÀNG & YÊU CẦU SẢN XUẤT CỬA COMPOSITE",
                                            bold_font(14.0),
                                            Color32::WHITE,
                                            egui::Align::Center,
                                            false,
                                        );
                                        p.vline(
                                            x0 + col_x[4],
                                            y0..=banner_rect.bottom(),
                                            Stroke::new(1.0, Color32::WHITE),
                                        );
                                        p.rect_stroke(
                                            banner_rect,
                                            CornerRadius::ZERO,
                                            Stroke::new(1.5, navy_banner),
                                            egui::StrokeKind::Outside,
                                        );
                                    }

                                    // R03: Clean Borderless White Spacer
                                    ui.add_space(10.0);

                                    // Main Sheet Block: R04..R13 (Header + Tech)
                                    let main_top = ui.cursor().min;
                                    let deduct_h = round1(
                                        state.draft.frame_thick + state.draft.tech_gap + state.draft.floor_gap,
                                    );
                                    let deduct_w = round1(
                                        2.0 * (state.draft.frame_thick + state.draft.tech_gap)
                                            + state.draft.hinge_gap
                                            + state.draft.lock_gap,
                                    );
                                    let head_h = 22.0 + 22.0 + 22.0 + 20.0 * 5.0 + 50.0;
                                    let (head_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sheet_w, head_h),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let p = ui.painter();
                                        let x0 = head_rect.left();
                                        let mut y = head_rect.top();

                                        // R04 Section I
                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y, 22.0, &col_x, 0, 15),
                                            sec_bar,
                                            navy_banner,
                                            "I. THÔNG TIN CHUNG ĐƠN HÀNG & THÔNG SỐ KỸ THUẬT",
                                            bold_font(10.5),
                                            Color32::WHITE,
                                            egui::Align::LEFT,
                                            false,
                                        );
                                        y += 22.0;

                                        // R05 Customer / Order Code / Dates
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 0, 2), lbl_bg, grid_line, "Tên khách hàng:", bold_font(10.0), txt_navy, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 2, 5), cust_bg, grid_line, state.draft.customer_name.trim(), bold_font(12.5), txt_cust, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 5, 7), lbl_bg, grid_line, "Mã đơn hàng:", bold_font(10.0), txt_navy, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 7, 10), Color32::WHITE, grid_line, state.draft.order_code.trim(), bold_font(11.5), txt_red, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 10, 11), lbl_bg, grid_line, "Ngày lập đơn:", bold_font(9.5), txt_navy, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 11, 12), Color32::WHITE, grid_line, state.draft.order_date.trim(), bold_font(12.0), txt_ink, egui::Align::Center, false);
                                        let deliv_txt = format!("Dự kiến giao hàng: {}", state.draft.delivery_date.trim());
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 12, 15), Color32::WHITE, grid_line, &deliv_txt, bold_font(11.5), txt_blue, egui::Align::LEFT, false);
                                        y += 22.0;

                                        // R06 Totals / Notes
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 0, 2), lbl_bg, grid_line, "Tổng số lượng:", bold_font(10.0), txt_navy, egui::Align::LEFT, false);
                                        let top_qty_s = if total_qty > 0.0 { fmt_comma(total_qty) } else { String::new() };
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 2, 5), cust_bg, grid_line, &top_qty_s, bold_font(12.5), txt_cust, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 5, 7), lbl_bg, grid_line, "Độ dày tường:", bold_font(10.0), txt_navy, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 7, 10), Color32::WHITE, grid_line, state.draft.wall_thickness_note.trim(), egui::FontId::proportional(10.5), txt_ink, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 10, 11), lbl_bg, grid_line, "Loại khung bao:", bold_font(9.5), txt_navy, egui::Align::LEFT, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 11, 15), Color32::WHITE, grid_line, state.draft.frame_type_note.trim(), egui::FontId::proportional(10.5), txt_ink, egui::Align::Center, false);
                                        y += 22.0;

                                        // R07..R11 Fixed Tech Params + Legends + Clean Blank G9:P11
                                        let tech_defs = [
                                            ("1", "Độ dày khung bao tiêu chuẩn", state.draft.frame_thick, "Khung trên & 2 đứng", false),
                                            ("2", "Khe hở kỹ thuật (con bọ)", state.draft.tech_gap, "Khe hở bọ và kỹ thuật", true),
                                            ("3", "Độ hở nền hoàn thiện tiêu chuẩn", state.draft.floor_gap, "Khe hở chân cánh", false),
                                            ("4", "Độ hở khe bản lề", state.draft.hinge_gap, "Khe hở mép bản lề", false),
                                            ("5", "Độ hở mồm khóa", state.draft.lock_gap, "Khe hở mép mồm khóa", false),
                                        ];
                                        for (idx, (num_s, name_s, val_f, desc_s, is_red)) in tech_defs.iter().enumerate() {
                                            let lbl_col = if *is_red { txt_red } else { txt_tech };
                                            let val_col = if *is_red { txt_red } else { txt_navy };
                                            let val_s = if *val_f == 0.0 {
                                                "0".to_string()
                                            } else {
                                                fmt_comma(*val_f)
                                            };
                                            paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 0, 1), Color32::WHITE, grid_line, num_s, egui::FontId::proportional(10.0), txt_ink, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 1, 2), Color32::WHITE, grid_line, name_s, bold_font(10.0), lbl_col, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 2, 3), Color32::WHITE, grid_line, &val_s, bold_font(10.5), val_col, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 3, 4), Color32::WHITE, grid_line, "mm", egui::FontId::proportional(9.5), txt_muted, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 4, 5), Color32::WHITE, grid_line, desc_s, egui::FontId::proportional(9.0), txt_muted, egui::Align::LEFT, false);

                                            if idx == 0 {
                                                let formula_h = format!(
                                                    "Cao cánh = Cao ô chờ - {} mm (Khung {} + Hở chân {})",
                                                    deduct_h,
                                                    round1(state.draft.frame_thick + state.draft.tech_gap),
                                                    state.draft.floor_gap
                                                );
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 5, 8), lbl_bg, grid_line, "Tiêu chuẩn trừ cao cánh:", bold_font(9.5), txt_navy, egui::Align::LEFT, false);
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 8, 15), Color32::WHITE, grid_line, &formula_h, bold_font(9.5), txt_ink, egui::Align::LEFT, false);
                                            } else if idx == 1 {
                                                let formula_w = format!(
                                                    "Rộng cánh = Rộng ô chờ - {} mm (2 Khung {} + Hở lề {} + Hở khóa {})",
                                                    deduct_w,
                                                    round1(2.0 * (state.draft.frame_thick + state.draft.tech_gap)),
                                                    state.draft.hinge_gap,
                                                    state.draft.lock_gap
                                                );
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 5, 8), lbl_bg, grid_line, "Tiêu chuẩn trừ rộng cánh:", bold_font(9.5), txt_navy, egui::Align::LEFT, false);
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 8, 15), Color32::WHITE, grid_line, &formula_w, bold_font(9.5), txt_ink, egui::Align::LEFT, false);
                                            } else {
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 5, 8), lbl_bg, grid_line, "", egui::FontId::proportional(9.5), txt_navy, egui::Align::LEFT, false);
                                                paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 8, 15), Color32::WHITE, grid_line, "", egui::FontId::proportional(9.5), txt_ink, egui::Align::LEFT, false);
                                            }
                                            y += 20.0;
                                        }

                                        // R12-R13 Exact 2-tier Header (#23466D)
                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 0, 1), tbl_head, head_line, "STT", bold_font(9.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 1, 2), tbl_head, head_line, "Tên sản phẩm", bold_font(10.0), Color32::WHITE, egui::Align::Center, false);

                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 2, 5), tbl_head, head_line, "KÍCH THƯỚC Ô CHỜ (KHÁCH HÀNG)", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 2, 3), tbl_head, head_line, "Rộng\n(mm)", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 3, 4), tbl_head, head_line, "Cao\n(mm)", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 4, 5), tbl_head, head_line, "Dày tường\n(mm)", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);

                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 5, 7), tbl_head, head_line, "KÍCH THƯỚC CÁNH SX", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 5, 6), tbl_head, head_line, "Rộng cánh\n(mm)", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 6, 7), tbl_head, head_line, "Cao cánh\n(mm)", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);

                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 7, 8), tbl_head, head_line, "MÃ MÀU", bold_font(9.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 8, 9), tbl_head, head_line, "SỐ\nLƯỢNG\nBỘ", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 9, 10), tbl_head, head_line, "HƯỚNG MỞ", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 50.0, &col_x, 10, 11), tbl_head, head_line, "LOẠI KHÓA\n(CHỈ KHOAN\nLỖ KHÓA)", bold_font(8.0), Color32::WHITE, egui::Align::Center, false);

                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 11, 15), tbl_head, head_line, "QUY CÁCH VẬT TƯ SẢN XUẤT", bold_font(9.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 11, 12), tbl_head, head_line, "Khổ tấm\nHinoki", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 12, 13), tbl_head, head_line, "Loại\nkhung bao", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 13, 14), tbl_head, head_line, "Khung dài\n+30mm", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y + 22.0, 28.0, &col_x, 14, 15), tbl_head, head_line, "Khung\nngắn", bold_font(8.5), Color32::WHITE, egui::Align::Center, false);
                                    }

                                    // R14+ Data Rows (minimum 10 rows, click row to edit in Card B)
                                    let count = state.draft.items.len();
                                    let visual_rows = count.max(10);
                                    for idx in 0..visual_rows {
                                        let row_h = 36.0_f32;
                                        let row_sense = if state.is_editing {
                                            egui::Sense::click()
                                        } else {
                                            egui::Sense::hover()
                                        };
                                        let (row_rect, row_resp) = ui.allocate_exact_size(
                                            egui::vec2(sheet_w, row_h),
                                            row_sense,
                                        );
                                        if state.is_editing && row_resp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if state.is_editing && row_resp.clicked() {
                                            if idx < count {
                                                clicked_edit_row = Some(idx);
                                            } else {
                                                clicked_blank_row = true;
                                            }
                                        }

                                        let is_sel = state.is_editing
                                            && state.editing_row_idx == Some(idx)
                                            && idx < count;
                                        let door_bg = if idx == 0 { hl_door } else { alt_door };
                                        let row_bg = if is_sel {
                                            Color32::from_rgb(0xEF, 0xF6, 0xFF)
                                        } else if state.is_editing && row_resp.hovered() {
                                            Color32::from_rgb(0xF0, 0xF7, 0xFF)
                                        } else {
                                            Color32::WHITE
                                        };
                                        let p = ui.painter();
                                        let x0 = row_rect.left();
                                        let y = row_rect.top();

                                        if let Some(it) = state.draft.items.get(idx) {
                                            let door_font = if idx == 0 {
                                                bold_font(10.5)
                                            } else {
                                                egui::FontId::proportional(10.5)
                                            };
                                            let stt_txt = (idx + 1).to_string();
                                            let open_w_s = fmt_comma(it.opening_w);
                                            let open_h_s = fmt_comma(it.opening_h);
                                            let wall_t_s = fmt_comma(it.wall_thick);
                                            let leaf_w_s = if it.opening_w > 0.0 { fmt_comma(it.leaf_w) } else { String::new() };
                                            let leaf_h_s = if it.opening_h > 0.0 { fmt_comma(it.leaf_h) } else { String::new() };
                                            let qty_s = if it.qty == 0.0 {
                                                "0".to_string()
                                            } else {
                                                fmt_comma(it.qty)
                                            };
                                            let dir_s = format_dir_display(&it.open_dir);
                                            let (fl_s, fl_bg, fl_fg) = if let Some(ov) = it.frame_long_override {
                                                let txt = if ov == 0.0 { "0".to_string() } else { fmt_comma(ov) };
                                                (txt, ov_bg, ov_fg)
                                            } else {
                                                let txt = if it.opening_h > 0.0 { fmt_comma(it.frame_long) } else { String::new() };
                                                (txt, row_bg, txt_ink)
                                            };
                                            let (fs_s, fs_bg, fs_fg) = if let Some(ov) = it.frame_short_override {
                                                let txt = if ov == 0.0 { "0".to_string() } else { fmt_comma(ov) };
                                                (txt, ov_bg, ov_fg)
                                            } else {
                                                let txt = if it.opening_w > 0.0 { fmt_comma(it.frame_short) } else { String::new() };
                                                (txt, row_bg, txt_ink)
                                            };

                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 0, 1), row_bg, grid_line, &stt_txt, if is_sel { bold_font(10.5) } else { egui::FontId::proportional(10.0) }, if is_sel { Color32::from_rgb(0x1D, 0x4E, 0xD8) } else { txt_ink }, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 1, 2), door_bg, grid_line, it.door_code.trim(), door_font, txt_ink, egui::Align::LEFT, true);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 2, 3), row_bg, grid_line, &open_w_s, bold_font(14.0), txt_ink, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 3, 4), row_bg, grid_line, &open_h_s, bold_font(14.0), txt_ink, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 4, 5), row_bg, grid_line, &wall_t_s, bold_font(14.0), txt_ink, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 5, 6), row_bg, grid_line, &leaf_w_s, bold_font(14.0), txt_ink, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 6, 7), row_bg, grid_line, &leaf_h_s, bold_font(14.0), txt_ink, egui::Align::RIGHT, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 7, 8), row_bg, grid_line, it.color_code.trim(), bold_font(11.5), txt_ink, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 8, 9), row_bg, grid_line, &qty_s, bold_font(13.5), txt_ink, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 9, 10), row_bg, grid_line, &dir_s, bold_font(9.0), txt_ink, egui::Align::Center, true);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 10, 11), row_bg, grid_line, it.lock_type.trim(), bold_font(9.0), txt_red, egui::Align::Center, true);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 11, 12), row_bg, grid_line, &it.board_size, bold_font(10.0), txt_mat, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 12, 13), row_bg, grid_line, &it.frame_type, bold_font(10.0), txt_mat, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 13, 14), fl_bg, grid_line, &fl_s, bold_font(14.0), fl_fg, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 14, 15), fs_bg, grid_line, &fs_s, bold_font(14.0), fs_fg, egui::Align::Center, false);

                                            if is_sel {
                                                p.vline(
                                                    x0 + 1.5,
                                                    row_rect.top()..=row_rect.bottom(),
                                                    Stroke::new(3.0, Color32::from_rgb(0x25, 0x63, 0xEB)),
                                                );
                                            }
                                        } else {
                                            let stt_txt = (idx + 1).to_string();
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 0, 1), row_bg, grid_line, &stt_txt, egui::FontId::proportional(10.0), txt_ink, egui::Align::Center, false);
                                            paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, 1, 2), door_bg, grid_line, "", egui::FontId::proportional(10.5), txt_ink, egui::Align::LEFT, false);
                                            for c in 2..15 {
                                                paint_sheet_cell(p, span_rect(x0, y, row_h, &col_x, c, c + 1), row_bg, grid_line, "", egui::FontId::proportional(10.5), txt_ink, egui::Align::Center, false);
                                            }
                                        }
                                    }

                                    // R27: Total Row (#F0F5F8)
                                    let (tot_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sheet_w, 24.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let p = ui.painter();
                                        let x0 = tot_rect.left();
                                        let y = tot_rect.top();
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 0, 8), lbl_bg, grid_line, "TỔNG CỘNG", bold_font(10.5), txt_ink, egui::Align::RIGHT, false);
                                        let tot_s = if total_qty > 0.0 { fmt_comma(total_qty) } else { "0".into() };
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 8, 9), lbl_bg, grid_line, &tot_s, bold_font(13.5), txt_navy, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 9, 15), lbl_bg, grid_line, "", bold_font(10.5), txt_ink, egui::Align::LEFT, false);
                                    }
                                    let main_bot = tot_rect.bottom();
                                    ui.painter().rect_stroke(
                                        egui::Rect::from_min_max(
                                            main_top,
                                            egui::pos2(main_top.x + sheet_w, main_bot),
                                        ),
                                        CornerRadius::ZERO,
                                        Stroke::new(1.5, navy_banner),
                                        egui::StrokeKind::Outside,
                                    );

                                    // R28: Clean Borderless White Spacer
                                    ui.add_space(10.0);

                                    // R29-R31: Section IV
                                    let (sec4_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sheet_w, 56.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let p = ui.painter();
                                        let x0 = sec4_rect.left();
                                        let y = sec4_rect.top();
                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y, 22.0, &col_x, 0, 15),
                                            sec_bar,
                                            navy_banner,
                                            "IV. KHÔNG GIAN BẢN VẼ KỸ THUẬT & MẶT CẮT CHI TIẾT (BẢN VẼ SẢN XUẤT)",
                                            bold_font(10.5),
                                            Color32::WHITE,
                                            egui::Align::LEFT,
                                            false,
                                        );
                                        let draw_txt = if state.draft.drawing_note.trim().is_empty() {
                                            format!(
                                                "Xem file bản vẽ kỹ thuật chi tiết đính kèm (Bản vẽ bóc tách kết cấu cánh, khung bao, nẹp và vị trí tim khóa - Mã ĐH: {})",
                                                state.draft.order_code.trim()
                                            )
                                        } else {
                                            state.draft.drawing_note.trim().to_string()
                                        };
                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y + 22.0, 34.0, &col_x, 0, 15),
                                            sub_bg,
                                            grid_line,
                                            &draw_txt,
                                            egui::FontId::proportional(10.5),
                                            txt_draw,
                                            egui::Align::Center,
                                            true,
                                        );
                                        p.rect_stroke(
                                            sec4_rect,
                                            CornerRadius::ZERO,
                                            Stroke::new(1.5, navy_banner),
                                            egui::StrokeKind::Outside,
                                        );
                                    }

                                    // R32: Clean Borderless White Spacer
                                    ui.add_space(10.0);

                                    // R33-R37: Signatures Boxed Table (22 + 20 + 36 + 24 + 22 = 124)
                                    let (sig_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sheet_w, 124.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let p = ui.painter();
                                        let x0 = sig_rect.left();
                                        let mut y = sig_rect.top();
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 0, 4), tbl_head, navy_banner, "LẬP BIỂU (PREPARED BY)", bold_font(10.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 4, 9), tbl_head, navy_banner, "BỘ PHẬN SẢN XUẤT (PRODUCTION DEPT)", bold_font(10.0), Color32::WHITE, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 22.0, &col_x, 9, 15), tbl_head, navy_banner, "PHÊ DUYỆT (APPROVED BY)", bold_font(10.0), Color32::WHITE, egui::Align::Center, false);
                                        y += 22.0;

                                        paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 0, 4), sub_bg, grid_line, "(Ký, ghi rõ họ tên)", egui::FontId::proportional(9.5), txt_sig_sub, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 4, 9), sub_bg, grid_line, "(Ký, ghi rõ họ tên)", egui::FontId::proportional(9.5), txt_sig_sub, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 20.0, &col_x, 9, 15), sub_bg, grid_line, "(Ký, đóng dấu phê duyệt)", egui::FontId::proportional(9.5), txt_sig_sub, egui::Align::Center, false);
                                        y += 20.0;

                                        paint_sheet_cell(p, span_rect(x0, y, 36.0, &col_x, 0, 4), Color32::WHITE, grid_line, "", egui::FontId::proportional(9.5), txt_ink, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 36.0, &col_x, 4, 9), Color32::WHITE, grid_line, "", egui::FontId::proportional(9.5), txt_ink, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 36.0, &col_x, 9, 15), Color32::WHITE, grid_line, "", egui::FontId::proportional(9.5), txt_ink, egui::Align::Center, false);
                                        y += 36.0;

                                        let prep = if state.draft.prepared_by.trim().is_empty() { "Người lập biểu" } else { state.draft.prepared_by.trim() };
                                        let prod = if state.draft.production_by.trim().is_empty() { "Bộ phận sản xuất" } else { state.draft.production_by.trim() };
                                        let appr = if state.draft.approved_by.trim().is_empty() { "Tổng Giám đốc - LU KUO CHANG" } else { state.draft.approved_by.trim() };
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 0, 4), lbl_bg, grid_line, prep, bold_font(10.5), txt_sig_name, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 4, 9), lbl_bg, grid_line, prod, bold_font(10.5), txt_sig_name, egui::Align::Center, false);
                                        paint_sheet_cell(p, span_rect(x0, y, 24.0, &col_x, 9, 15), lbl_bg, grid_line, appr, bold_font(10.5), txt_sig_name, egui::Align::Center, false);
                                        y += 24.0;

                                        paint_sheet_cell(
                                            p,
                                            span_rect(x0, y, 22.0, &col_x, 0, 15),
                                            sub_bg,
                                            grid_line,
                                            "Đơn đặt hàng và yêu cầu sản xuất nội bộ đã đối chiếu kỹ thuật. Bộ phận sản xuất cam kết gia công đúng tiêu chuẩn và chất lượng xuất xưởng.",
                                            egui::FontId::proportional(9.5),
                                            txt_sig_sub,
                                            egui::Align::Center,
                                            false,
                                        );
                                        p.rect_stroke(
                                            sig_rect,
                                            CornerRadius::ZERO,
                                            Stroke::new(1.5, navy_banner),
                                            egui::StrokeKind::Outside,
                                        );
                                    }
                                });

                            if let Some(ei) = clicked_edit_row {
                                state.select_row_for_edit(ei);
                            } else if clicked_blank_row {
                                state.reset_row_editor_from_preset();
                            }
                        });
                });
        });

    draw_door_picker_modal(&ctx, state, studio);
}

enum PickerCardSource<'a> {
    Catalog(&'static CatalogDoorEntry),
    Template(&'a DoorTemplate),
}

fn draw_door_picker_modal(
    ctx: &egui::Context,
    state: &mut CloudOrderState,
    studio: &StudioState,
) {
    if !state.door_picker_open || !state.is_editing {
        state.door_picker_open = false;
        return;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.door_picker_open = false;
        return;
    }

    let screen = ctx.content_rect();
    let mut close_modal = false;
    egui::Area::new(egui::Id::unique("orders_door_picker_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(96));
            if resp.clicked() {
                close_modal = true;
            }
        });

    let mut win_open = true;
    let mut picked_code: Option<String> = None;
    let max_w = (screen.width() - 40.0).max(460.0);
    let max_h = (screen.height() - 40.0).max(380.0);

    egui::Window::new(
        brand_text("Chọn Mẫu Cửa Composite — Catalogue 2027 & Thư Viện", 13.0)
            .color(COLOR_PRIMARY),
    )
    .id(egui::Id::unique("orders_door_picker_win"))
    .open(&mut win_open)
    .order(egui::Order::Foreground)
    .collapsible(false)
    .resizable(true)
    .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
    .default_size([820.0, 560.0])
    .max_size([max_w, max_h])
    .frame(
        egui::Frame::new()
            .fill(COLOR_PANEL)
            .stroke(Stroke::new(1.0, COLOR_LINE_DARK))
            .corner_radius(8)
            .inner_margin(Margin::same(12)),
    )
    .show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.door_picker_search)
                    .hint_text("Tìm mã hoặc tên mẫu (VD: W1, T03, F1, phẳng, kính, vòm, huỳnh)...")
                    .desired_width((ui.available_width() - 96.0).max(200.0)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(mn_secondary_button("✕ Đóng", 10.5)).clicked() {
                    close_modal = true;
                }
            });
        });

        let custom_user_templates: Vec<&DoorTemplate> = studio
            .templates
            .iter()
            .filter(|t| studio.user_ids.contains(&t.id))
            .collect();

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);
            let total_cnt = CATALOG_DOOR_ENTRIES.len() + custom_user_templates.len();
            let all_lbl = format!("Tất cả ({total_cnt})");
            let all_btn = if state.door_picker_cat == "Tất cả" {
                mn_primary_button(&all_lbl, 10.0)
            } else {
                mn_secondary_button(&all_lbl, 10.0)
            };
            if ui.add(all_btn).clicked() {
                state.door_picker_cat = "Tất cả".into();
            }
            for cat in CATALOG_DOOR_CATEGORIES {
                let cnt = CATALOG_DOOR_ENTRIES
                    .iter()
                    .filter(|e| e.cat == *cat)
                    .count();
                let lbl = format!("{cat} ({cnt})");
                let active = state.door_picker_cat == *cat;
                let btn = if active {
                    mn_primary_button(&lbl, 10.0)
                } else {
                    mn_secondary_button(&lbl, 10.0)
                };
                if ui.add(btn).clicked() {
                    state.door_picker_cat = (*cat).to_string();
                }
            }
            if !custom_user_templates.is_empty() {
                let lib_lbl = format!("Mẫu tự vẽ ({})", custom_user_templates.len());
                let lib_active = state.door_picker_cat == "Thư viện CAD";
                let lib_btn = if lib_active {
                    mn_primary_button(&lib_lbl, 10.0)
                } else {
                    mn_secondary_button(&lib_lbl, 10.0)
                };
                if ui.add(lib_btn).clicked() {
                    state.door_picker_cat = "Thư viện CAD".into();
                }
            }
        });

        ui.add_space(6.0);
        let div_w = ui.available_width().max(200.0);
        let (div_rect, _) = ui.allocate_exact_size(egui::vec2(div_w, 1.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(div_rect, CornerRadius::ZERO, COLOR_LINE);
        ui.add_space(6.0);

        let q = state.door_picker_search.trim().to_lowercase();
        let cat_f = state.door_picker_cat.as_str();
        let mut cards: Vec<PickerCardSource<'_>> = Vec::new();
        if cat_f == "Tất cả" || CATALOG_DOOR_CATEGORIES.contains(&cat_f) {
            for entry in CATALOG_DOOR_ENTRIES {
                if cat_f != "Tất cả" && entry.cat != cat_f {
                    continue;
                }
                if !q.is_empty()
                    && !entry.code.to_lowercase().contains(&q)
                    && !entry.name.to_lowercase().contains(&q)
                    && !entry.desc.to_lowercase().contains(&q)
                    && !entry.cat.to_lowercase().contains(&q)
                {
                    continue;
                }
                cards.push(PickerCardSource::Catalog(entry));
            }
        }
        if cat_f == "Tất cả" || cat_f == "Thư viện CAD" {
            for tpl in &custom_user_templates {
                if !q.is_empty() && !tpl.name.to_lowercase().contains(&q) {
                    continue;
                }
                cards.push(PickerCardSource::Template(tpl));
            }
        }

        let scroll_h = ui.available_height().max(180.0);
        egui::ScrollArea::vertical()
            .id_salt("orders_door_picker_grid_scroll")
            .max_height(scroll_h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if cards.is_empty() {
                    ui.label(
                        bold_text("Không tìm thấy mẫu cửa khớp từ khóa.", 11.5).color(COLOR_MUTED),
                    );
                    return;
                }

                let avail_w = (ui.available_width() - 8.0).max(280.0);
                let gap = 8.0_f32;
                let cols = ((avail_w + gap) / (144.0 + gap)).floor().max(2.0) as usize;
                let card_w = ((avail_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32)
                    .max(120.0);
                let cur_code = state.item_editor.door_code.trim();

                for (row_idx, chunk) in cards.chunks(cols).enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for (col_idx, item) in chunk.iter().enumerate() {
                            let (title, sub, code_val) = match item {
                                PickerCardSource::Catalog(e) => {
                                    (format!("{} — {}", e.code, e.name), e.desc.to_string(), e.code.to_string())
                                }
                                PickerCardSource::Template(t) => (
                                    t.name.clone(),
                                    format!(
                                        "{}×{} · KB {}",
                                        t.params.width.round() as i64,
                                        t.params.height.round() as i64,
                                        t.params.frame_depth.round() as i64
                                    ),
                                    t.name.clone(),
                                ),
                            };
                            let selected = !cur_code.is_empty()
                                && cur_code.eq_ignore_ascii_case(code_val.trim());

                            ui.push_id(("door_pick_card", row_idx, col_idx), |ui| {
                                let card_resp = egui::Frame::new()
                                    .fill(if selected {
                                        COLOR_PRIMARY_SOFT
                                    } else {
                                        COLOR_PANEL_SUB
                                    })
                                    .stroke(Stroke::new(
                                        if selected { 1.8 } else { 1.0 },
                                        if selected {
                                            COLOR_BRAND_RED
                                        } else {
                                            COLOR_LINE
                                        },
                                    ))
                                    .corner_radius(6)
                                    .inner_margin(Margin::same(8))
                                    .show(ui, |ui| {
                                        let inner_w = (card_w - 18.0).max(96.0);
                                        ui.set_width(inner_w);
                                        ui.set_min_height(152.0);
                                        ui.set_max_height(152.0);

                                        ui.vertical_centered(|ui| {
                                            let thumb_sz = egui::vec2(62.0, 90.0);
                                            match item {
                                                PickerCardSource::Catalog(e) => {
                                                    draw_catalog_door_thumbnail(
                                                        ui, e.kind, thumb_sz,
                                                    );
                                                }
                                                PickerCardSource::Template(t) => {
                                                    crate::panels::draw_template_thumbnail_sized(
                                                        ui, t, thumb_sz,
                                                    );
                                                }
                                            }
                                            ui.add_space(5.0);
                                            ui.add(
                                                egui::Label::new(
                                                    bold_text(&title, 10.5).color(if selected {
                                                        COLOR_BRAND_RED
                                                    } else {
                                                        COLOR_PRIMARY
                                                    }),
                                                )
                                                .truncate()
                                                .selectable(false),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&sub)
                                                        .size(9.5)
                                                        .color(COLOR_MUTED),
                                                )
                                                .truncate()
                                                .selectable(false),
                                            );
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click())
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);

                                if card_resp.clicked() {
                                    picked_code = Some(code_val);
                                }
                            });
                        }
                    });
                    ui.add_space(gap);
                }
            });
    });

    if let Some(code) = picked_code {
        state.apply_picked_door_code(&code);
    } else if !win_open || close_modal {
        state.door_picker_open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_order_roundtrip_and_total() {
        let mut ord = CloudOrder {
            id: 1,
            order_code: "CH-20261208-001".into(),
            project_name: "Chung cư Sunrise".into(),
            customer_name: "Anh Minh".into(),
            customer_phone: "0909123456".into(),
            customer_address: "Quận 7, TP.HCM".into(),
            note: String::new(),
            total_amount: 0.0,
            status: "new".into(),
            created_by_account: "admin".into(),
            created_at: String::new(),
            updated_at: String::new(),
            items: vec![
                CloudOrderItem {
                    stt: 99,
                    door_code: "CUA-01".into(),
                    qty: 2.0,
                    unit: "Bộ".into(),
                    line_total: 4_500_000.0,
                    ..Default::default()
                },
                CloudOrderItem {
                    stt: 88,
                    door_code: "CUA-02".into(),
                    qty: 1.0,
                    unit: "Cánh".into(),
                    line_total: 1_800_000.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        ord.recompute_totals();
        assert_eq!(ord.items[0].stt, 1);
        assert_eq!(ord.items[1].stt, 2);
        assert!((ord.total_amount - 6_300_000.0).abs() < 1e-6);

        let json = serde_json::to_string(&ord).unwrap();
        let back: CloudOrder = serde_json::from_str(&json).unwrap();
        assert_eq!(back, ord);
    }

    #[test]
    fn composite_factory_formulas_value_zero_and_override() {
        // Case 1: R14 factory template (790 x 2220, F=200) -> G=714, H=2176, Khổ 725, Khung 202, O=2243, P=776
        // Case 2: R23 + override=0 (900 x 2200, F=100, O_ov=2220, P_ov=0) -> G=824, H=2156, Khổ 840, Khung 100, O=2220, P=0
        // Case 3: Value = 0 (0 x 0, F=0) -> G=0, H=0, board="", frame="", O=0, P=0
        let mut ord = CloudOrder {
            order_code: "054/11/2026/CHINHUEI-HSH".into(),
            customer_name: "Khách Test".into(),
            items: vec![
                CloudOrderItem {
                    door_code: "Cửa phẳng".into(),
                    opening_w: 790.0,
                    opening_h: 2220.0,
                    wall_thick: 200.0,
                    color_code: "W20(CH07)".into(),
                    qty: 1.0,
                    ..Default::default()
                },
                CloudOrderItem {
                    door_code: "Cửa vòm phẳng".into(),
                    opening_w: 900.0,
                    opening_h: 2200.0,
                    wall_thick: 100.0,
                    color_code: "W43(CH13)".into(),
                    qty: 1.0,
                    frame_long_override: Some(2220.0),
                    frame_short_override: Some(0.0),
                    ..Default::default()
                },
                CloudOrderItem {
                    door_code: "Cửa hút huỳnh".into(),
                    opening_w: 0.0,
                    opening_h: 0.0,
                    wall_thick: 0.0,
                    qty: 1.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        ord.recompute_totals();

        let i0 = &ord.items[0];
        assert_eq!(i0.leaf_w, 714.0);
        assert_eq!(i0.leaf_h, 2176.0);
        assert_eq!(i0.board_size, "Khổ 725");
        assert_eq!(i0.frame_type, "Khung 202");
        assert_eq!(i0.frame_long, 2243.0);
        assert_eq!(i0.frame_short, 776.0);
        assert_eq!(frame_depth_from_wall(i0.wall_thick), Some(202.0));

        let i1 = &ord.items[1];
        assert_eq!(i1.leaf_w, 824.0);
        assert_eq!(i1.leaf_h, 2156.0);
        assert_eq!(i1.board_size, "Khổ 840");
        assert_eq!(i1.frame_type, "Khung 100");
        assert_eq!(i1.frame_long, 2220.0);
        assert_eq!(i1.frame_short, 0.0);

        let i2 = &ord.items[2];
        assert_eq!(i2.leaf_w, 0.0);
        assert_eq!(i2.leaf_h, 0.0);
        assert_eq!(i2.board_size, "");
        assert_eq!(i2.frame_type, "");
        assert_eq!(i2.frame_long, 0.0);
        assert_eq!(i2.frame_short, 0.0);
        assert_eq!(frame_depth_from_wall(i2.wall_thick), None);

        // Zero-value tech params must NOT fall back to 27/7/10/4/4
        let zero_json = r#"{"order_code":"Z-1","customer_name":"Zero","frame_thick":0,"tech_gap":0,"floor_gap":0,"hinge_gap":0,"lock_gap":0,"items":[{"door_code":"Cửa phẳng","opening_w":800,"opening_h":2100,"wall_thick":120,"qty":1}]}"#;
        let mut z_ord: CloudOrder = serde_json::from_str(zero_json).unwrap();
        z_ord.recompute_totals();
        assert_eq!(z_ord.frame_thick, 0.0);
        assert_eq!(z_ord.items[0].leaf_w, 800.0);
        assert_eq!(z_ord.items[0].leaf_h, 2100.0);
        assert_eq!(z_ord.items[0].frame_long, 2130.0);
        assert_eq!(z_ord.items[0].frame_short, 800.0);

        // Pre-M004 legacy JSON without new columns must deserialize cleanly and fallback dims from note
        let legacy_json = r#"{"id":9,"order_code":"CH-OLD","project_name":"P","customer_name":"C","items":[{"door_code":"CH-PHANG-01","qty":2,"unit":"Bộ","line_total":4500000,"note":"900×2200 mm · Màu CH-W01"}]}"#;
        let leg: CloudOrder = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(leg.frame_thick, 27.0);
        assert_eq!(resolve_item_production_dims(&leg, &leg.items[0]), Some((900.0, 2200.0)));
        assert_eq!(resolve_item_nesting_material(&leg, &leg.items[0]), "CH-W01");
    }

    #[test]
    fn xlsx_builder_produces_valid_zip_header() {
        let mut ord = CloudOrder {
            order_code: "054/11/2026/CHINHUEI-HSH".into(),
            customer_name: "Anh Minh".into(),
            order_date: "09/12/2026".into(),
            delivery_date: "14/12/2026".into(),
            wall_thickness_note: "100-205mm".into(),
            frame_type_note: "Khung 100/202".into(),
            items: vec![
                CloudOrderItem {
                    door_code: "Cửa phẳng".into(),
                    opening_w: 790.0,
                    opening_h: 2220.0,
                    wall_thick: 200.0,
                    color_code: "W20(CH07)".into(),
                    qty: 1.0,
                    open_dir: "LỀ BÊN TAY PHẢI".into(),
                    lock_type: "Khóa tay gạt".into(),
                    ..Default::default()
                },
                CloudOrderItem {
                    door_code: "Cửa vòm phẳng".into(),
                    opening_w: 900.0,
                    opening_h: 2200.0,
                    wall_thick: 100.0,
                    color_code: "W43(CH13)".into(),
                    qty: 2.0,
                    open_dir: "PHẢI VÀO".into(),
                    frame_long_override: Some(2220.0),
                    frame_short_override: Some(0.0),
                    ..Default::default()
                },
                CloudOrderItem {
                    door_code: "Cửa hút huỳnh".into(),
                    opening_w: 0.0,
                    opening_h: 0.0,
                    wall_thick: 0.0,
                    qty: 1.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        ord.recompute_totals();
        let bytes = order_xlsx::build_composite_order_xlsx(&ord);
        assert!(bytes.starts_with(b"PK\x03\x04"));
        assert!(bytes.len() > 2000);
        if let Ok(out_path) = std::env::var("CHINHUEI_TEST_XLSX_OUT") {
            std::fs::write(&out_path, &bytes).unwrap();
        }
    }

    #[test]
    fn format_vnd_formats_thousands() {
        assert_eq!(format_vnd(0.0), "0 đ");
        assert_eq!(format_vnd(4_500_000.0), "4.500.000 đ");
    }

    #[test]
    fn parse_dimensions_from_note_handles_unicode_ascii_and_zero() {
        assert_eq!(
            parse_dimensions_from_note("900×2200 mm · Màu CH-W01 (Óc chó Bắc Mỹ)"),
            Some((900.0, 2200.0))
        );
        assert_eq!(
            parse_dimensions_from_note("850.5 x 2150 mm"),
            Some((850.5, 2150.0))
        );
        // Value = 0 must preserve disabled sizing without inventing fallback dims.
        assert_eq!(parse_dimensions_from_note("0×2200 mm · Màu CH-W01"), None);
        assert_eq!(parse_dimensions_from_note("Màu CH-S01"), None);
    }

    #[test]
    fn parse_material_from_note_extracts_color_or_defaults() {
        assert_eq!(
            parse_material_from_note("900×2200 mm · Màu CH-W01 (Óc chó Bắc Mỹ) | Khóa từ"),
            "CH-W01 (Óc chó Bắc Mỹ)"
        );
        assert_eq!(parse_material_from_note("900×2200 mm"), "Composite");
    }

    #[test]
    fn find_template_index_matches_exact_prefix_and_category() {
        let templates = mn_door_model::default_templates();
        assert_eq!(
            find_template_index_for_door_code(&templates, "CH-PHANG-01"),
            Some(0)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "CH-SOICHI-02"),
            Some(1)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "CH-VOM-02"),
            Some(15)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cánh Composite Phẳng (Khung 100)"),
            Some(0)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cửa phẳng"),
            Some(0)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cửa phẳng nẹp kim loại 1 sọc"),
            Some(1)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "Cửa vòm phẳng"),
            Some(15)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "W1-100-7502200-W06"),
            Some(0)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "T04-160-9002200-CHERRY"),
            Some(4)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "F4-202-10002200-W20"),
            Some(14)
        );
        assert_eq!(
            find_template_index_for_door_code(&templates, "UNKNOWN-999"),
            None
        );
    }

    #[test]
    fn catalogue_2027_models_and_colors_sync() {
        assert_eq!(FACTORY_DOOR_PRODUCTS.len(), 17);
        assert_eq!(
            FACTORY_DOOR_PRODUCTS,
            &["W1", "T01", "T02", "T03", "T04", "C1", "C2", "LS1", "E1", "E2", "E3", "F1", "F2", "F3", "F4", "V1", "V2"]
        );
        assert_eq!(FACTORY_COLOR_SWATCHES.len(), 27);
        assert_eq!(FACTORY_COLOR_SWATCHES[0].0, "T05");
        assert_eq!(FACTORY_COLOR_SWATCHES[26].0, "BLACK");
        assert!(FACTORY_COLOR_SWATCHES.iter().any(|(c, _, _)| *c == "DC02"));
        for (c, lbl, _) in FACTORY_COLOR_SWATCHES {
            assert_eq!(c, lbl, "Color label must be pure code without CHxx prefix");
        }
        let templates = mn_door_model::default_templates();
        for prod in FACTORY_DOOR_PRODUCTS {
            let matched = find_template_index_for_door_code(&templates, prod);
            assert!(matched.is_some(), "Unmatched catalogue model: {prod}");
        }
        assert_eq!(find_template_index_for_door_code(&templates, "W1"), Some(0));
        assert_eq!(find_template_index_for_door_code(&templates, "T03"), Some(3));
        assert_eq!(find_template_index_for_door_code(&templates, "T04"), Some(4));
        assert_eq!(find_template_index_for_door_code(&templates, "F1"), Some(11));
        assert_eq!(find_template_index_for_door_code(&templates, "F4"), Some(14));
        assert_eq!(find_template_index_for_door_code(&templates, "V1"), Some(15));
        assert_eq!(find_template_index_for_door_code(&templates, "V2"), Some(16));
    }

    #[test]
    fn fmt_comma_and_parse_comma_num_preserve_zero() {
        assert_eq!(fmt_comma(2220.0), "2,220");
        assert_eq!(fmt_comma(0.0), "");
        assert_eq!(parse_comma_num("2,220"), Some(2220.0));
        assert_eq!(parse_comma_num("0"), Some(0.0));
        assert_eq!(parse_comma_num(""), Some(0.0));
    }

    #[test]
    fn compute_sheet_col_x_exact_sum_and_proportions() {
        let xs = compute_sheet_col_x(1400.0);
        assert_eq!(xs[0], 0.0);
        assert_eq!(xs[15], 1400.0);
        for i in 0..15 {
            assert!(xs[i + 1] > xs[i], "Column {i} width must be > 0");
        }
    }

    #[test]
    fn default_order_state_starts_view_only() {
        let state = CloudOrderState::new();
        assert!(!state.is_editing);
    }

    #[test]
    fn orders_pane_layout_roundtrip_and_clamp() {
        let bad = OrdersPaneLayout {
            left_pane_width: 50.0,
            left_pane_collapsed: true,
        }
        .clamped();
        assert_eq!(bad.left_pane_width, MIN_LEFT_PANE_W);
        assert!(bad.left_pane_collapsed);

        let too_wide = OrdersPaneLayout {
            left_pane_width: 900.0,
            left_pane_collapsed: false,
        }
        .clamped();
        assert_eq!(too_wide.left_pane_width, MAX_LEFT_PANE_W);

        let nan = OrdersPaneLayout {
            left_pane_width: f32::NAN,
            left_pane_collapsed: false,
        }
        .clamped();
        assert_eq!(nan.left_pane_width, DEFAULT_LEFT_PANE_W);

        let custom = OrdersPaneLayout {
            left_pane_width: 215.0,
            left_pane_collapsed: false,
        };
        let raw = serde_json::to_string(&custom).unwrap();
        let back = serde_json::from_str::<OrdersPaneLayout>(&raw).unwrap().clamped();
        assert_eq!(back, custom);
    }

    #[test]
    fn deterministic_wing_qr_url_embeds_order_and_wing_details() {
        let u = build_deterministic_wing_qr_url(
            "https://chinhuei-api.chinhuei-cloudflare-api.workers.dev/",
            "CH-20261210-190",
            1,
            1,
            2,
            "T04-202-10002400-CHERRY",
        );
        assert_eq!(
            u,
            "https://chinhuei-api.chinhuei-cloudflare-api.workers.dev/m?ord=CH-20261210-190&wing=D01-01%2F02&door=T04-202-10002400-CHERRY"
        );
    }
}

fn order_workflow_summary_badge(ord: &CloudOrder) -> Option<(String, Color32, Color32)> {
    if ord.status == "cancelled" {
        return None;
    }
    if ord.open_issue_count > 0 && ord.total_units == 0 {
        return Some((
            format!("⚠ {} lỗi", ord.open_issue_count),
            COLOR_BRAND_RED_SOFT,
            COLOR_DANGER,
        ));
    }
    if ord.status == "completed" || (ord.total_units > 0 && ord.completed_units >= ord.total_units)
    {
        let lbl = if ord.total_units > 0 {
            format!("✓ Đóng hộp {}/{}", ord.completed_units, ord.total_units)
        } else {
            "✓ Hoàn thành".to_string()
        };
        return Some((
            lbl,
            Color32::from_rgb(220, 252, 231),
            Color32::from_rgb(21, 128, 61),
        ));
    }
    if ord.total_units > 0 {
        return Some((
            format!("SX {}/{} cánh", ord.completed_units, ord.total_units),
            COLOR_PRIMARY_SOFT,
            COLOR_PRIMARY,
        ));
    }
    if !ord.tech_prepared_at.trim().is_empty() {
        return Some(("KT đã duyệt".to_string(), COLOR_PRIMARY_SOFT, COLOR_PRIMARY));
    }
    if !ord.sale_confirmed_at.trim().is_empty() {
        return Some((
            "Chờ KT QR".to_string(),
            Color32::from_rgb(254, 243, 199),
            Color32::from_rgb(180, 83, 9),
        ));
    }
    Some((
        "Chờ Sale XN".to_string(),
        Color32::from_rgb(241, 245, 249),
        COLOR_MUTED,
    ))
}

#[cfg(test)]
mod sync_tests {
    use super::*;

    #[test]
    fn cloud_order_rollup_defaults_and_zero_preserved() {
        let legacy: CloudOrder = serde_json::from_str(r#"{"id":1,"order_code":"CH-1"}"#).unwrap();
        assert_eq!(legacy.total_units, 0);
        assert_eq!(legacy.completed_units, 0);
        assert_eq!(legacy.open_issue_count, 0);
        assert!(legacy.workflow_stage.is_empty());

        let populated: CloudOrder = serde_json::from_str(
            r#"{
                "id": 2,
                "order_code": "CH-2",
                "workflow_stage": "in_production",
                "sale_confirmed_at": "2026-12-11T09:00:00Z",
                "total_units": 5,
                "completed_units": 0,
                "warehouse_in_units": 0,
                "warehouse_out_units": 0,
                "open_issue_count": 1
            }"#,
        )
        .unwrap();
        assert_eq!(populated.workflow_stage, "in_production");
        assert_eq!(populated.total_units, 5);
        assert_eq!(populated.completed_units, 0);
        assert_eq!(populated.open_issue_count, 1);
    }

    #[test]
    fn sync_order_from_tracking_updates_all_rollup_fields() {
        let mut ord = CloudOrder::new_draft();
        ord.id = 42;
        let tr = RemoteTrackingOrder {
            id: 42,
            order_code: "CH-42".into(),
            customer_name: "Khách A".into(),
            delivery_date: "2026-12-20".into(),
            status: "in_production".into(),
            workflow_stage: "in_stock".into(),
            sale_confirmed_by: "Sale A".into(),
            sale_confirmed_at: "2026-12-11T08:00:00Z".into(),
            tech_prepared_by: "KT B".into(),
            tech_prepared_at: "2026-12-11T08:30:00Z".into(),
            total_units: 4,
            completed_units: 4,
            warehouse_in_units: 4,
            warehouse_out_units: 1,
            open_issue_count: 0,
            ..Default::default()
        };
        sync_order_from_tracking(&mut ord, &tr);
        assert_eq!(ord.status, "in_production");
        assert_eq!(ord.delivery_date, "2026-12-20");
        assert_eq!(ord.workflow_stage, "in_stock");
        assert_eq!(ord.sale_confirmed_by, "Sale A");
        assert_eq!(ord.tech_prepared_by, "KT B");
        assert_eq!(ord.total_units, 4);
        assert_eq!(ord.completed_units, 4);
        assert_eq!(ord.warehouse_in_units, 4);
        assert_eq!(ord.warehouse_out_units, 1);
        assert_eq!(ord.open_issue_count, 0);
    }

    #[test]
    fn delta_bootstrap_does_not_drop_seq_1_when_starting_from_zero() {
        let mut last_seq = 0_i64;
        let mut initialized = false;

        // Initial bootstrap from empty server -> latest_seq = 0, no events, suppresses toast.
        let notify_boot = apply_delta_cursor(&mut last_seq, &mut initialized, 0, false);
        assert!(!notify_boot);
        assert!(initialized);
        assert_eq!(last_seq, 0);

        // Next poll sees seq = 1 event -> MUST trigger notification & sync!
        let notify_first_event = apply_delta_cursor(&mut last_seq, &mut initialized, 1, true);
        assert!(notify_first_event);
        assert_eq!(last_seq, 1);

        // Poll with no new events -> no notification.
        let notify_idle = apply_delta_cursor(&mut last_seq, &mut initialized, 1, false);
        assert!(!notify_idle);
        assert_eq!(last_seq, 1);
    }

    #[test]
    fn compute_grid_col_widths_matches_web_proportions() {
        let gap = 8.0_f32;
        let total_w = 1000.0_f32;

        let cols5 = compute_grid_col_widths(total_w, gap, &[1.0; 5]);
        assert_eq!(cols5.len(), 5);
        for w in &cols5 {
            assert!((*w - 193.6).abs() < 1e-3);
        }
        assert!((cols5.iter().sum::<f32>() - (total_w - 4.0 * gap)).abs() < 1e-3);

        let ed1 = compute_grid_col_widths(total_w, gap, &[1.85, 1.10, 0.85, 0.85, 0.85, 0.75]);
        assert_eq!(ed1.len(), 6);
        assert!((ed1.iter().sum::<f32>() - (total_w - 5.0 * gap)).abs() < 1e-3);
        assert!((ed1[0] / ed1[1] - 1.85 / 1.10).abs() < 1e-4);

        let ed2 = compute_grid_col_widths(total_w, gap, &[1.40, 1.20, 1.20, 0.95, 0.95]);
        assert_eq!(ed2.len(), 5);
        assert!((ed2.iter().sum::<f32>() - (total_w - 4.0 * gap)).abs() < 1e-3);
        assert!((ed2[0] / ed2[3] - 1.40 / 0.95).abs() < 1e-4);

        let x0 = 120.0_f32;
        let spans = compute_grid_col_spans(x0, total_w, gap, &[1.85, 1.10, 0.85, 0.85, 0.85, 0.75]);
        assert_eq!(spans.len(), 6);
        assert!((spans[0].0 - x0).abs() < 1e-4);
        for pair in spans.windows(2) {
            let (x_a, w_a) = pair[0];
            let (x_b, _) = pair[1];
            assert!((x_b - (x_a + w_a + gap)).abs() < 1e-4);
        }
        let &(last_x, last_w) = spans.last().unwrap();
        assert!(((last_x + last_w) - (x0 + total_w)).abs() < 1e-3);
    }

    #[test]
    fn catalog_door_entries_match_factory_products_1to1() {
        assert_eq!(CATALOG_DOOR_ENTRIES.len(), FACTORY_DOOR_PRODUCTS.len());
        for (entry, prod) in CATALOG_DOOR_ENTRIES.iter().zip(FACTORY_DOOR_PRODUCTS.iter()) {
            assert_eq!(entry.code, *prod);
            assert!(!entry.cat.is_empty());
            assert!(!entry.desc.is_empty());
        }
    }

    #[test]
    fn apply_picked_door_code_infers_type_and_closes_modal() {
        let mut state = CloudOrderState::new();
        state.reset_row_editor();
        state.door_picker_open = true;

        // Value = 0: without dims/wall, keeps style code without fabricating numbers
        state.apply_picked_door_code("W1");
        assert_eq!(state.item_editor.door_code, "W1");
        assert_eq!(state.item_editor.door_type, "flat");
        assert!(!state.door_picker_open);

        // With dims + wall + color: composes standard product code W1-100-7502200-W06
        state.item_editor.opening_w = 750.0;
        state.item_editor.opening_h = 2200.0;
        state.item_editor.wall_thick = 100.0;
        state.item_editor.color_code = "CH05 - W06".into();
        state.door_picker_open = true;
        state.apply_picked_door_code("W1");
        assert_eq!(state.item_editor.door_code, "W1-100-7502200-W06");
        assert_eq!(state.item_editor.door_type, "flat");
        assert!(!state.door_picker_open);

        state.door_picker_open = true;
        state.apply_picked_door_code("V1");
        assert_eq!(state.item_editor.door_code, "V1-100-7502200-W06");
        assert_eq!(state.item_editor.door_type, "cnc");
        assert!(!state.door_picker_open);
    }

    #[test]
    fn recompute_totals_auto_confirms_door_type() {
        let mut ord = CloudOrder {
            id: 10,
            order_code: "CH-AUTO".into(),
            items: vec![
                CloudOrderItem {
                    door_code: "Cửa phẳng".into(),
                    door_type: "cnc".into(),
                    opening_w: 900.0,
                    opening_h: 2200.0,
                    ..Default::default()
                },
                CloudOrderItem {
                    door_code: "Cửa nẹp kim loại 1 sọc".into(),
                    door_type: String::new(),
                    opening_w: 850.0,
                    opening_h: 2150.0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        ord.recompute_totals();
        assert_eq!(ord.items[0].door_type, "flat");
        assert_eq!(ord.items[1].door_type, "cnc");
    }

    #[test]
    fn last_item_preset_atomic_roundtrip_preserves_value_zero() {
        let tmp = std::env::temp_dir().join(format!(
            "chinhuei_last_item_preset_test_{}.json",
            std::process::id()
        ));
        let tmp_leftover = tmp.with_extension("json.tmp");
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(&tmp_leftover);

        let preset = LastOrderItemPreset {
            door_code: "Cửa phẳng".into(),
            opening_w: 0.0,
            opening_h: 2200.0,
            wall_thick: 0.0,
            qty: 0.0,
            color_code: "CH07 - W20".into(),
            open_dir: "PHẢI VÀO".into(),
            lock_type: "Khóa tay gạt".into(),
            frame_long_override: Some(0.0),
            frame_short_override: Some(886.0),
        };
        save_last_item_preset_to(&tmp, &preset);
        assert!(!tmp_leftover.exists());

        let loaded = load_last_item_preset_from(&tmp).expect("preset loaded");
        assert_eq!(loaded, preset);
        assert_eq!(loaded.opening_w, 0.0);
        assert_eq!(loaded.wall_thick, 0.0);
        assert_eq!(loaded.qty, 0.0);
        assert_eq!(loaded.frame_long_override, Some(0.0));

        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn preset_lifecycle_keeps_fields_on_add_and_clears_blank_on_reset() {
        let mut state = CloudOrderState::new();
        let added = CloudOrderItem {
            door_code: "Cửa phẳng".into(),
            door_type: "flat".into(),
            opening_w: 900.0,
            opening_h: 2200.0,
            wall_thick: 130.0,
            qty: 3.0,
            color_code: "CH07 - W20".into(),
            open_dir: "TRÁI VÀO".into(),
            lock_type: "Khóa tay gạt".into(),
            frame_long_override: Some(0.0),
            frame_short_override: Some(886.0),
            ..Default::default()
        };
        state.capture_last_item_preset_no_io(&added);
        state.editing_row_idx = Some(0);
        state.reset_row_editor_from_preset();

        assert!(state.editing_row_idx.is_none());
        assert_eq!(state.item_editor.door_code, "Cửa phẳng");
        assert_eq!(state.item_editor.door_type, "flat");
        assert_eq!(state.item_editor.opening_w, 900.0);
        assert_eq!(state.item_editor.opening_h, 2200.0);
        assert_eq!(state.item_editor.wall_thick, 130.0);
        assert_eq!(state.item_editor.qty, 3.0);
        assert_eq!(state.item_editor.color_code, "CH07 - W20");
        assert_eq!(state.item_editor.open_dir, "TRÁI VÀO");
        assert_eq!(state.item_editor.lock_type, "Khóa tay gạt");
        assert_eq!(state.editor_ov_long, "0");
        assert_eq!(state.editor_ov_short, "886");

        // Pressing "Làm mới ô" clears blank while keeping saved preset intact
        state.reset_row_editor();
        assert!(state.item_editor.door_code.is_empty());
        assert_eq!(state.item_editor.opening_w, 0.0);
        assert!(state.editor_ov_long.is_empty());
        assert!(state.last_item_preset.is_some());
    }
}
