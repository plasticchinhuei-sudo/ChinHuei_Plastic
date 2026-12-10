//! Windows Segoe UI font loading and 1:1 MN_Door plugin palette/style (`door_studio.css`).

#![forbid(unsafe_code)]

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2,
    Response, RichText, Sense, Shadow, Stroke, TextStyle,
};
use std::path::Path;
use std::sync::Arc;

pub const FONT_BOLD_FAMILY: &str = "mn_bold";
pub const FONT_BRAND_FAMILY: &str = "chinhuei_brand";

const FONT_INTER_REG: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const FONT_INTER_BOLD: &[u8] = include_bytes!("../assets/fonts/Inter-Bold.ttf");
const FONT_MONTSERRAT_BOLD: &[u8] = include_bytes!("../assets/fonts/Montserrat-Bold.ttf");

// Chin Huei Plastic Brand Palette (chinhueiplastic.com.vn)
pub const COLOR_BG: Color32 = Color32::from_rgb(244, 245, 247); // #f4f5f7
pub const COLOR_PANEL: Color32 = Color32::WHITE; // #ffffff
pub const COLOR_PANEL_SUB: Color32 = Color32::from_rgb(248, 248, 248); // #f8f8f8
pub const COLOR_SOFT_2: Color32 = Color32::from_rgb(248, 248, 248); // #f8f8f8
pub const COLOR_CANVAS_BG: Color32 = Color32::from_rgb(250, 250, 251); // #fafbfc
pub const COLOR_INK: Color32 = Color32::from_rgb(38, 38, 38); // #262626
pub const COLOR_MUTED: Color32 = Color32::from_rgb(107, 114, 128); // #6b7280
pub const COLOR_LINE: Color32 = Color32::from_rgb(225, 225, 225); // #e1e1e1
pub const COLOR_LINE_DARK: Color32 = Color32::from_rgb(184, 189, 196); // #b8bdc4

pub const COLOR_BRAND_RED: Color32 = Color32::from_rgb(225, 0, 9); // #e10009
pub const COLOR_BRAND_RED_DARK: Color32 = Color32::from_rgb(184, 0, 7); // #b80007
pub const COLOR_BRAND_RED_SOFT: Color32 = Color32::from_rgb(255, 241, 242); // #fff1f2
pub const COLOR_BRAND_ROSE_SOFT: Color32 = Color32::from_rgb(249, 240, 240); // #f9f0f0
pub const COLOR_NAV_BG: Color32 = Color32::from_rgb(74, 79, 84); // #4a4f54
pub const COLOR_NAV_HOVER: Color32 = Color32::from_rgb(94, 100, 107); // #5e646b
pub const COLOR_NAV_BORDER: Color32 = Color32::from_rgb(56, 60, 64); // #383c40

pub const COLOR_PRIMARY: Color32 = Color32::from_rgb(51, 68, 156); // #33449c (Chin Huei Navy)
pub const COLOR_PRIMARY_DARK: Color32 = Color32::from_rgb(38, 51, 122); // #26337a
pub const COLOR_PRIMARY_SOFT: Color32 = Color32::from_rgb(238, 241, 250); // #eef1fa
pub const COLOR_PRIMARY_LIGHT: Color32 = Color32::from_rgb(238, 241, 250); // #eef1fa
pub const COLOR_PRIMARY_BORDER: Color32 = Color32::from_rgb(163, 174, 224); // #a3aee0

pub const COLOR_TOOL_ACTIVE: Color32 = Color32::from_rgb(51, 68, 156); // #33449c
pub const COLOR_TOOL_ACTIVE_BORDER: Color32 = Color32::from_rgb(38, 51, 122); // #26337a
pub const COLOR_MINI_ACTIVE_BG: Color32 = Color32::from_rgb(238, 241, 250); // #eef1fa
pub const COLOR_MINI_ACTIVE_BORDER: Color32 = Color32::from_rgb(51, 68, 156); // #33449c
pub const COLOR_MINI_ACTIVE_FG: Color32 = Color32::from_rgb(38, 51, 122); // #26337a

pub const COLOR_GOOD: Color32 = Color32::from_rgb(22, 163, 74); // #16a34a
pub const COLOR_DANGER: Color32 = Color32::from_rgb(178, 0, 0); // #b20000

// CAD semantic CNC strokes
pub const COLOR_CENTER: Color32 = Color32::from_rgb(37, 99, 235);
pub const COLOR_INSIDE: Color32 = Color32::from_rgb(22, 163, 74);
pub const COLOR_POCKET: Color32 = Color32::from_rgb(147, 51, 234);
pub const COLOR_SELECTED: Color32 = Color32::from_rgb(245, 158, 11);

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_BOLD_FAMILY.into()))
}

pub fn bold_text(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(bold_font(size))
}

pub fn brand_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_BRAND_FAMILY.into()))
}

pub fn brand_text(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(brand_font(size))
}

pub fn mn_primary_button(label: &str, size: f32) -> egui::Button<'_> {
    egui::Button::new(bold_text(label, size).color(Color32::WHITE))
        .fill(COLOR_PRIMARY)
        .stroke(Stroke::new(1.0, COLOR_PRIMARY_DARK))
        .corner_radius(CornerRadius::same(5))
}

pub fn mn_brand_red_button(label: &str, size: f32) -> egui::Button<'_> {
    egui::Button::new(bold_text(label, size).color(Color32::WHITE))
        .fill(COLOR_BRAND_RED)
        .stroke(Stroke::new(1.0, COLOR_BRAND_RED_DARK))
        .corner_radius(CornerRadius::same(3))
}

pub fn mn_secondary_button(label: &str, size: f32) -> egui::Button<'_> {
    egui::Button::new(bold_text(label, size).color(COLOR_INK))
        .fill(COLOR_PANEL)
        .stroke(Stroke::new(1.0, COLOR_LINE_DARK))
        .corner_radius(CornerRadius::same(5))
}

pub fn mn_danger_button(label: &str, size: f32) -> egui::Button<'_> {
    egui::Button::new(bold_text(label, size).color(Color32::from_rgb(185, 28, 28)))
        .fill(COLOR_PANEL)
        .stroke(Stroke::new(1.0, Color32::from_rgb(252, 165, 165)))
        .corner_radius(CornerRadius::same(5))
}

pub fn draw_vertical_text(
    painter: &egui::Painter,
    center_y: f32,
    right_x: f32,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let galley = painter.layout_no_wrap(text.to_string(), font, color);
    let gw = galley.size().x;
    let gh = galley.size().y;
    let mut shape =
        egui::epaint::TextShape::new(Pos2::new(right_x - gh, center_y + gw * 0.5), galley, color);
    shape.angle = -std::f32::consts::FRAC_PI_2;
    painter.add(egui::Shape::Text(shape));
}

pub fn paint_eye_glyph(painter: &egui::Painter, center: Pos2, color: Color32, hidden: bool) {
    let st = Stroke::new(1.3, color);
    let w = 6.0;
    let h = 3.6;
    let top = [
        Pos2::new(center.x - w, center.y),
        Pos2::new(center.x - w * 0.45, center.y - h),
        Pos2::new(center.x + w * 0.45, center.y - h),
        Pos2::new(center.x + w, center.y),
    ];
    let bot = [
        Pos2::new(center.x - w, center.y),
        Pos2::new(center.x - w * 0.45, center.y + h),
        Pos2::new(center.x + w * 0.45, center.y + h),
        Pos2::new(center.x + w, center.y),
    ];
    painter.add(egui::Shape::line(top.to_vec(), st));
    painter.add(egui::Shape::line(bot.to_vec(), st));
    painter.circle_stroke(center, 1.8, st);
    if hidden {
        painter.line_segment(
            [
                Pos2::new(center.x - 5.5, center.y - 4.5),
                Pos2::new(center.x + 5.5, center.y + 4.5),
            ],
            Stroke::new(1.4, color),
        );
    }
}

pub fn draw_eye_button(ui: &mut egui::Ui, hidden: bool) -> Response {
    let size = egui::vec2(22.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if hidden {
        Color32::from_rgb(226, 232, 240)
    } else if resp.hovered() {
        COLOR_PRIMARY_SOFT
    } else {
        COLOR_PANEL
    };
    let border = if resp.hovered() {
        COLOR_PRIMARY
    } else {
        COLOR_LINE
    };
    let fg = if hidden {
        COLOR_LINE_DARK
    } else {
        COLOR_PRIMARY_DARK
    };
    let p = ui.painter();
    p.rect_filled(rect, 4.0, bg);
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    paint_eye_glyph(p, rect.center(), fg, hidden);
    resp
}

pub fn draw_del_x_button(ui: &mut egui::Ui) -> Response {
    let size = egui::vec2(22.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if resp.hovered() {
        Color32::from_rgb(254, 226, 226)
    } else {
        COLOR_PANEL
    };
    let p = ui.painter();
    p.rect_filled(rect, 4.0, bg);
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, Color32::from_rgb(254, 202, 202)),
        egui::StrokeKind::Inside,
    );
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "×",
        bold_font(12.5),
        COLOR_DANGER,
    );
    resp
}

pub fn candidate_vn_font_paths() -> &'static [&'static str] {
    #[cfg(windows)]
    {
        &[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            r"C:\Windows\Fonts\tahoma.ttf",
        ]
    }
    #[cfg(target_os = "macos")]
    {
        &["/System/Library/Fonts/SFNS.ttf", "/Library/Fonts/Arial.ttf"]
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ]
    }
}

fn candidate_symbol_font_paths() -> &'static [&'static str] {
    #[cfg(windows)]
    {
        &[r"C:\Windows\Fonts\seguisym.ttf"]
    }
    #[cfg(target_os = "macos")]
    {
        &["/System/Library/Fonts/Apple Symbols.ttf"]
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        &["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
    }
}

fn candidate_mono_font_paths() -> &'static [&'static str] {
    #[cfg(windows)]
    {
        &[r"C:\Windows\Fonts\consola.ttf"]
    }
    #[cfg(target_os = "macos")]
    {
        &["/System/Library/Fonts/Menlo.ttc"]
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        &["/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"]
    }
}

fn find_first_existing(paths: &[&'static str]) -> Option<&'static str> {
    paths.iter().copied().find(|p| Path::new(p).is_file())
}

pub fn find_available_vn_font() -> Option<&'static str> {
    find_first_existing(candidate_vn_font_paths())
}

pub fn install_fonts_and_style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        "chinhuei_inter_reg".into(),
        Arc::new(FontData::from_static(FONT_INTER_REG)),
    );
    fonts.font_data.insert(
        "chinhuei_inter_bold".into(),
        Arc::new(FontData::from_static(FONT_INTER_BOLD)),
    );
    fonts.font_data.insert(
        "chinhuei_montserrat_bold".into(),
        Arc::new(FontData::from_static(FONT_MONTSERRAT_BOLD)),
    );

    let sym_loaded = find_first_existing(candidate_symbol_font_paths())
        .and_then(|p| std::fs::read(p).ok())
        .inspect(|bytes| {
            fonts.font_data.insert(
                "mn_ui_sym".into(),
                Arc::new(FontData::from_owned(bytes.clone())),
            );
        })
        .is_some();

    let mono_loaded = find_first_existing(candidate_mono_font_paths())
        .and_then(|p| std::fs::read(p).ok())
        .inspect(|bytes| {
            fonts.font_data.insert(
                "mn_mono".into(),
                Arc::new(FontData::from_owned(bytes.clone())),
            );
        })
        .is_some();

    let base_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        let mut idx = 0;
        list.insert(idx, "chinhuei_inter_reg".into());
        idx += 1;
        if sym_loaded {
            list.insert(idx, "mn_ui_sym".into());
        }
    }

    let mut bold_chain: Vec<String> = vec![
        "chinhuei_inter_bold".into(),
        "chinhuei_inter_reg".into(),
    ];
    if sym_loaded {
        bold_chain.push("mn_ui_sym".into());
    }
    bold_chain.extend(base_prop.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Name(FONT_BOLD_FAMILY.into()), bold_chain);

    let mut brand_chain: Vec<String> = vec![
        "chinhuei_montserrat_bold".into(),
        "chinhuei_inter_bold".into(),
    ];
    if sym_loaded {
        brand_chain.push("mn_ui_sym".into());
    }
    brand_chain.extend(base_prop);
    fonts
        .families
        .insert(FontFamily::Name(FONT_BRAND_FAMILY.into()), brand_chain);

    if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
        let mut idx = 0;
        if mono_loaded {
            list.insert(idx, "mn_mono".into());
            idx += 1;
        }
        list.insert(idx, "chinhuei_inter_reg".into());
        idx += 1;
        if sym_loaded {
            list.insert(idx, "mn_ui_sym".into());
        }
    }

    ctx.set_fonts(fonts);

    let mut style = (*ctx.global_style()).clone();
    style
        .text_styles
        .insert(TextStyle::Heading, brand_font(14.0));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(12.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(12.0));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(11.0));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(11.5));

    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = COLOR_BG;
    style.visuals.window_fill = COLOR_PANEL;
    style.visuals.extreme_bg_color = COLOR_PANEL;
    style.visuals.text_edit_bg_color = Some(COLOR_PANEL);
    style.visuals.faint_bg_color = COLOR_PANEL_SUB;
    style.visuals.window_stroke = Stroke::new(1.0, COLOR_LINE_DARK);
    style.visuals.window_corner_radius = CornerRadius::same(8);
    style.visuals.window_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(15, 23, 42, 48),
    };
    style.visuals.selection.bg_fill = COLOR_PRIMARY_SOFT;
    style.visuals.selection.stroke = Stroke::new(1.5, COLOR_PRIMARY);

    let r5 = CornerRadius::same(5);
    style.visuals.widgets.noninteractive.bg_fill = COLOR_PANEL;
    style.visuals.widgets.noninteractive.weak_bg_fill = COLOR_PANEL_SUB;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, COLOR_LINE);
    style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, COLOR_INK);
    style.visuals.widgets.noninteractive.corner_radius = r5;

    style.visuals.widgets.inactive.bg_fill = COLOR_PANEL;
    style.visuals.widgets.inactive.weak_bg_fill = COLOR_PANEL;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, COLOR_LINE_DARK);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, COLOR_INK);
    style.visuals.widgets.inactive.corner_radius = r5;

    style.visuals.widgets.hovered.bg_fill = COLOR_PRIMARY_LIGHT;
    style.visuals.widgets.hovered.weak_bg_fill = COLOR_PRIMARY_LIGHT;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, COLOR_PRIMARY);
    style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, COLOR_PRIMARY);
    style.visuals.widgets.hovered.corner_radius = r5;
    style.visuals.widgets.hovered.expansion = 0.0;

    style.visuals.widgets.active.bg_fill = COLOR_PRIMARY_SOFT;
    style.visuals.widgets.active.weak_bg_fill = COLOR_PRIMARY_SOFT;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.2, COLOR_PRIMARY);
    style.visuals.widgets.active.fg_stroke = Stroke::new(1.0, COLOR_PRIMARY_DARK);
    style.visuals.widgets.active.corner_radius = r5;
    style.visuals.widgets.active.expansion = 0.0;

    style.visuals.widgets.open.bg_fill = COLOR_PRIMARY_SOFT;
    style.visuals.widgets.open.weak_bg_fill = COLOR_PRIMARY_SOFT;
    style.visuals.widgets.open.bg_stroke = Stroke::new(1.0, COLOR_PRIMARY);
    style.visuals.widgets.open.fg_stroke = Stroke::new(1.0, COLOR_PRIMARY);
    style.visuals.widgets.open.corner_radius = r5;

    style.spacing.item_spacing = egui::vec2(6.0, 5.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.interact_size = egui::vec2(36.0, 26.0);
    style.spacing.window_margin = Margin::same(12);
    style.spacing.indent = 12.0;

    ctx.set_theme(egui::Theme::Light);
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ctx.set_style_of(egui::Theme::Dark, style);
}
