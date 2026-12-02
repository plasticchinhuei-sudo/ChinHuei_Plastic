#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText,
    Stroke, TextStyle,
};
use mslnk::ShellLink;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

const FONT_BOLD_FAMILY: &str = "mn_bold";
const FONT_BRAND_FAMILY: &str = "chinhuei_brand";

const FONT_INTER_REG: &[u8] = include_bytes!("../../app/assets/fonts/Inter-Regular.ttf");
const FONT_INTER_BOLD: &[u8] = include_bytes!("../../app/assets/fonts/Inter-Bold.ttf");
const FONT_MONTSERRAT_BOLD: &[u8] = include_bytes!("../../app/assets/fonts/Montserrat-Bold.ttf");

const COLOR_BG: Color32 = Color32::from_rgb(244, 245, 247);
const COLOR_PANEL: Color32 = Color32::WHITE;
const COLOR_PANEL_SUB: Color32 = Color32::from_rgb(248, 248, 248);
const COLOR_INK: Color32 = Color32::from_rgb(38, 38, 38);
const COLOR_MUTED: Color32 = Color32::from_rgb(107, 114, 128);
const COLOR_LINE: Color32 = Color32::from_rgb(225, 225, 225);
const COLOR_LINE_DARK: Color32 = Color32::from_rgb(184, 189, 196);
const COLOR_BRAND_RED: Color32 = Color32::from_rgb(225, 0, 9);
const COLOR_BRAND_RED_DARK: Color32 = Color32::from_rgb(184, 0, 7);
const COLOR_NAV_BG: Color32 = Color32::from_rgb(74, 79, 84);
const COLOR_PRIMARY: Color32 = Color32::from_rgb(51, 68, 156);
const COLOR_PRIMARY_HOVER: Color32 = Color32::from_rgb(38, 51, 122);
const COLOR_PRIMARY_DARK: Color32 = Color32::from_rgb(38, 51, 122);
const COLOR_PRIMARY_SOFT: Color32 = Color32::from_rgb(238, 241, 250);
const COLOR_PRIMARY_LIGHT: Color32 = Color32::from_rgb(238, 241, 250);
const COLOR_GOOD: Color32 = Color32::from_rgb(22, 163, 74);
const COLOR_GOOD_BG: Color32 = Color32::from_rgb(234, 248, 240);
const COLOR_DANGER: Color32 = Color32::from_rgb(178, 0, 0);
const COLOR_DANGER_BG: Color32 = Color32::from_rgb(254, 242, 242);

fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_BOLD_FAMILY.into()))
}

fn bold_text(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(bold_font(size))
}

fn brand_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_BRAND_FAMILY.into()))
}

fn brand_text(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(brand_font(size))
}

const EMBEDDED_APP_EXE: &[u8] = include_bytes!("../../../dist/ChinHuei_Door_Studio.exe");
const ICON_PNG: &[u8] = include_bytes!("../../app/assets/chinhuei_logo.png");

const APP_DISPLAY_NAME: &str = "CHIN HUEI Door Studio";
const APP_VERSION: &str = "0.1.0";
const APP_PUBLISHER: &str = "Chin Huei Plastic";
const UNINSTALL_REG_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\ChinHuei_Door_Studio";

#[derive(Clone)]
struct InstallOpts {
    install_dir: PathBuf,
    create_desktop_shortcut: bool,
    create_start_menu: bool,
    write_registry: bool,
    launch_after: bool,
}

impl Default for InstallOpts {
    fn default() -> Self {
        Self {
            install_dir: default_install_dir(),
            create_desktop_shortcut: true,
            create_start_menu: true,
            write_registry: true,
            launch_after: true,
        }
    }
}

fn default_install_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local)
            .join("Programs")
            .join("ChinHuei_Door_Studio");
    }
    PathBuf::from(r"C:\Users\Public\ChinHuei_Door_Studio")
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Desktop").join("CHIN HUEI Door Studio.lnk"))
}

fn start_menu_folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| {
        PathBuf::from(p)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("ChinHuei_Door_Studio")
    })
}

fn start_menu_shortcut_path() -> Option<PathBuf> {
    start_menu_folder().map(|d| d.join("CHIN HUEI Door Studio.lnk"))
}

fn install_app(opts: &InstallOpts) -> Result<String, String> {
    fs::create_dir_all(&opts.install_dir)
        .map_err(|e| format!("Không tạo được thư mục cài đặt: {e}"))?;

    let app_exe = opts.install_dir.join("ChinHuei_Door_Studio.exe");
    fs::write(&app_exe, EMBEDDED_APP_EXE)
        .map_err(|e| format!("Lỗi ghi ChinHuei_Door_Studio.exe: {e}"))?;

    let uninst_exe = opts.install_dir.join("ChinHuei_Door_Studio_Uninstall.exe");
    if let Ok(cur) = std::env::current_exe()
        && cur != uninst_exe
    {
        let _ = fs::copy(&cur, &uninst_exe);
    }

    if opts.create_desktop_shortcut
        && let Some(lnk_path) = desktop_shortcut_path()
    {
        if let Some(parent) = lnk_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut sl =
            ShellLink::new(&app_exe).map_err(|e| format!("Lỗi khởi tạo shortcut Desktop: {e}"))?;
        sl.set_name(Some(APP_DISPLAY_NAME.into()));
        sl.set_icon_location(Some(app_exe.to_string_lossy().to_string()));
        sl.create_lnk(&lnk_path)
            .map_err(|e| format!("Lỗi tạo shortcut Desktop: {e}"))?;
    }

    if opts.create_start_menu
        && let Some(lnk_path) = start_menu_shortcut_path()
    {
        if let Some(parent) = lnk_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut sl = ShellLink::new(&app_exe)
            .map_err(|e| format!("Lỗi khởi tạo shortcut Start Menu: {e}"))?;
        sl.set_name(Some(APP_DISPLAY_NAME.into()));
        sl.set_icon_location(Some(app_exe.to_string_lossy().to_string()));
        sl.create_lnk(&lnk_path)
            .map_err(|e| format!("Lỗi tạo shortcut Start Menu: {e}"))?;
    }

    if opts.write_registry {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(UNINSTALL_REG_SUBKEY)
            .map_err(|e| format!("Lỗi ghi Registry Uninstall: {e}"))?;
        let app_str = app_exe.to_string_lossy().to_string();
        let dir_str = opts.install_dir.to_string_lossy().to_string();
        let uninst_cmd = format!("\"{}\" --uninstall", uninst_exe.to_string_lossy());
        let est_kb = (EMBEDDED_APP_EXE.len() / 1024) as u32;
        let _ = key.set_value("DisplayName", &APP_DISPLAY_NAME);
        let _ = key.set_value("DisplayVersion", &APP_VERSION);
        let _ = key.set_value("Publisher", &APP_PUBLISHER);
        let _ = key.set_value("InstallLocation", &dir_str);
        let _ = key.set_value("DisplayIcon", &app_str);
        let _ = key.set_value("UninstallString", &uninst_cmd);
        let _ = key.set_value("EstimatedSize", &est_kb);
        let _ = key.set_value("NoModify", &1u32);
        let _ = key.set_value("NoRepair", &1u32);
    }

    Ok(format!("INSTALL_OK\npath={}", app_exe.to_string_lossy()))
}

fn uninstall_app(
    install_dir: &Path,
    remove_shortcuts: bool,
    remove_registry: bool,
) -> Result<String, String> {
    if remove_shortcuts {
        if let Some(desk) = desktop_shortcut_path() {
            let _ = fs::remove_file(desk);
        }
        if let Some(sm_dir) = start_menu_folder() {
            let _ = fs::remove_dir_all(sm_dir);
        }
    }

    if remove_registry {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(UNINSTALL_REG_SUBKEY);
    }

    let app_exe = install_dir.join("ChinHuei_Door_Studio.exe");
    if app_exe.exists() {
        fs::remove_file(&app_exe)
            .map_err(|e| format!("Không xóa được ChinHuei_Door_Studio.exe: {e}"))?;
    }

    let uninst_exe = install_dir.join("ChinHuei_Door_Studio_Uninstall.exe");
    let running_from_uninst = std::env::current_exe()
        .ok()
        .is_some_and(|p| p == uninst_exe);
    if !running_from_uninst && install_dir.exists() {
        let _ = fs::remove_dir_all(install_dir);
    }

    Ok(format!(
        "UNINSTALL_OK\ndir={}",
        install_dir.to_string_lossy()
    ))
}

struct InstallerApp {
    opts: InstallOpts,
    install_dir_str: String,
    status_msg: String,
    status_err: bool,
    done: bool,
    logo_tex: Option<egui::TextureHandle>,
}

impl InstallerApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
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

        let sym_loaded = [r"C:\Windows\Fonts\seguisym.ttf"]
            .into_iter()
            .find(|p| Path::new(p).is_file())
            .and_then(|p| fs::read(p).ok())
            .inspect(|bytes| {
                fonts.font_data.insert(
                    "mn_ui_sym".into(),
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

        cc.egui_ctx.set_fonts(fonts);

        let mut style = (*cc.egui_ctx.global_style()).clone();
        style
            .text_styles
            .insert(TextStyle::Heading, brand_font(15.0));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(12.5));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(12.0));
        style
            .text_styles
            .insert(TextStyle::Small, FontId::proportional(11.0));

        style.visuals = egui::Visuals::light();
        style.visuals.panel_fill = COLOR_BG;
        style.visuals.window_fill = COLOR_PANEL;
        style.visuals.extreme_bg_color = COLOR_PANEL;
        style.visuals.faint_bg_color = COLOR_PANEL_SUB;
        style.visuals.selection.bg_fill = COLOR_PRIMARY_SOFT;
        style.visuals.selection.stroke = Stroke::new(1.2, COLOR_PRIMARY);

        let r7 = CornerRadius::same(7);
        style.visuals.widgets.noninteractive.bg_fill = COLOR_PANEL;
        style.visuals.widgets.noninteractive.weak_bg_fill = COLOR_PANEL_SUB;
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, COLOR_LINE);
        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, COLOR_INK);
        style.visuals.widgets.noninteractive.corner_radius = r7;

        style.visuals.widgets.inactive.bg_fill = COLOR_PANEL;
        style.visuals.widgets.inactive.weak_bg_fill = COLOR_PANEL;
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, COLOR_LINE_DARK);
        style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, COLOR_INK);
        style.visuals.widgets.inactive.corner_radius = r7;

        style.visuals.widgets.hovered.bg_fill = COLOR_PRIMARY_LIGHT;
        style.visuals.widgets.hovered.weak_bg_fill = COLOR_PRIMARY_LIGHT;
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, COLOR_PRIMARY_HOVER);
        style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, COLOR_PRIMARY);
        style.visuals.widgets.hovered.corner_radius = r7;
        style.visuals.widgets.hovered.expansion = 0.0;

        style.visuals.widgets.active.bg_fill = COLOR_PRIMARY_SOFT;
        style.visuals.widgets.active.weak_bg_fill = COLOR_PRIMARY_SOFT;
        style.visuals.widgets.active.bg_stroke = Stroke::new(1.2, COLOR_PRIMARY);
        style.visuals.widgets.active.fg_stroke = Stroke::new(1.0, COLOR_PRIMARY_DARK);
        style.visuals.widgets.active.corner_radius = r7;
        style.visuals.widgets.active.expansion = 0.0;

        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size = egui::vec2(40.0, 28.0);
        cc.egui_ctx.set_global_style(style);

        let logo_tex = load_logo_texture(&cc.egui_ctx);
        let opts = InstallOpts::default();
        let install_dir_str = opts.install_dir.to_string_lossy().to_string();
        Self {
            opts,
            install_dir_str,
            status_msg: "Sẵn sàng cài đặt CHIN HUEI Door Studio (100% Pure Rust, không cần quyền Admin)."
                .into(),
            status_err: false,
            done: false,
            logo_tex,
        }
    }
}

impl eframe::App for InstallerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("installer_brand_header")
            .frame(egui::Frame::new().fill(COLOR_NAV_BG).inner_margin(Margin::same(0)))
            .exact_size(52.0)
            .show(ui, |ui| {
                let w = ui.available_width().max(320.0);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 52.0), egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, 0.0, COLOR_NAV_BG);
                let cy = rect.center().y;
                if let Some(tex) = &self.logo_tex {
                    let logo_rect = egui::Rect::from_min_size(
                        egui::Pos2::new(rect.left() + 14.0, cy - 18.0),
                        egui::vec2(36.0, 36.0),
                    );
                    p.image(
                        tex.id(),
                        logo_rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                let tx = rect.left() + 60.0;
                p.text(
                    egui::Pos2::new(tx, cy - 1.0),
                    egui::Align2::LEFT_BOTTOM,
                    "CHIN HUEI DOOR STUDIO",
                    brand_font(14.0),
                    Color32::WHITE,
                );
                p.text(
                    egui::Pos2::new(tx, cy + 2.0),
                    egui::Align2::LEFT_TOP,
                    "TRÌNH CÀI ĐẶT CHÍNH THỨC",
                    bold_font(9.5),
                    Color32::from_rgb(220, 224, 229),
                );
                p.hline(
                    rect.x_range(),
                    rect.bottom() - 1.0,
                    Stroke::new(2.0, COLOR_BRAND_RED),
                );
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(COLOR_BG).inner_margin(Margin::same(12)))
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(COLOR_PANEL)
                    .stroke(Stroke::new(1.0, COLOR_LINE))
                    .corner_radius(8)
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(brand_text(APP_DISPLAY_NAME, 15.0).color(COLOR_INK));
                        ui.label(
                            RichText::new(format!(
                                "Phiên bản {APP_VERSION} · {APP_PUBLISHER} · Kích thước gói: {:.1} MB",
                                EMBEDDED_APP_EXE.len() as f64 / (1024.0 * 1024.0)
                            ))
                            .size(12.0)
                            .color(COLOR_MUTED),
                        );
                        ui.separator();

                        ui.label(bold_text("Thư mục cài đặt:", 13.5).color(COLOR_INK));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.install_dir_str)
                                .desired_width(f32::INFINITY),
                        );
                        self.opts.install_dir = PathBuf::from(self.install_dir_str.trim());

                        ui.add_space(4.0);
                        ui.checkbox(
                            &mut self.opts.create_desktop_shortcut,
                            "Tạo shortcut ngoài Desktop",
                        );
                        ui.checkbox(
                            &mut self.opts.create_start_menu,
                            "Tạo shortcut trong Start Menu",
                        );
                        ui.checkbox(
                            &mut self.opts.launch_after,
                            "Mở CHIN HUEI Door Studio ngay sau khi cài",
                        );

                        ui.add_space(6.0);
                        let (status_bg, status_border, status_fg) = if self.status_err {
                            (COLOR_DANGER_BG, COLOR_DANGER, COLOR_DANGER)
                        } else if self.done {
                            (COLOR_GOOD_BG, COLOR_GOOD, COLOR_GOOD)
                        } else {
                            (COLOR_PANEL_SUB, COLOR_LINE, COLOR_INK)
                        };
                        egui::Frame::new()
                            .fill(status_bg)
                            .stroke(Stroke::new(1.0, status_border))
                            .corner_radius(6)
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new(&self.status_msg)
                                        .size(13.0)
                                        .color(status_fg),
                                );
                            });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(bold_text("Gỡ cài đặt", 13.0).color(COLOR_INK))
                                        .fill(COLOR_PANEL)
                                        .stroke(Stroke::new(1.0, COLOR_LINE))
                                        .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                match uninstall_app(&self.opts.install_dir, true, true) {
                                    Ok(_) => {
                                        self.status_msg =
                                            "Đã gỡ cài đặt CHIN HUEI Door Studio thành công.".into();
                                        self.status_err = false;
                                        self.done = false;
                                    }
                                    Err(e) => {
                                        self.status_msg = e;
                                        self.status_err = true;
                                    }
                                }
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(bold_text("Đóng", 13.0).color(COLOR_INK))
                                            .fill(COLOR_PANEL)
                                            .stroke(Stroke::new(1.0, COLOR_LINE))
                                            .corner_radius(CornerRadius::same(6)),
                                    )
                                    .clicked()
                                {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                let btn = egui::Button::new(
                                    brand_text("CÀI ĐẶT NGAY", 12.5).color(Color32::WHITE),
                                )
                                .fill(COLOR_BRAND_RED)
                                .stroke(Stroke::new(1.0, COLOR_BRAND_RED_DARK))
                                .corner_radius(CornerRadius::same(6));
                                if ui.add(btn).clicked() {
                                    match install_app(&self.opts) {
                                        Ok(_) => {
                                            self.status_msg = format!(
                                                "Cài đặt thành công tại {}",
                                                self.opts.install_dir.display()
                                            );
                                            self.status_err = false;
                                            self.done = true;
                                            if self.opts.launch_after {
                                                let exe = self
                                                    .opts
                                                    .install_dir
                                                    .join("ChinHuei_Door_Studio.exe");
                                                let _ = Command::new(exe).spawn();
                                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                            }
                                        }
                                        Err(e) => {
                                            self.status_msg = e;
                                            self.status_err = true;
                                        }
                                    }
                                }
                            });
                        });
                    });
            });
    }
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    let color_img =
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    Some(ctx.load_texture("chinhuei_installer_logo", color_img, egui::TextureOptions::LINEAR))
}

fn load_window_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Some(Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width: w,
        height: h,
    }))
}

fn parse_arg_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let report_path = parse_arg_value(&args, "--report");
    let custom_dir = parse_arg_value(&args, "--install-dir").map(PathBuf::from);
    let no_shortcuts = args.iter().any(|a| a == "--no-shortcuts");
    let no_registry = args.iter().any(|a| a == "--no-registry");

    if args.iter().any(|a| a == "--install") {
        let opts = InstallOpts {
            install_dir: custom_dir.unwrap_or_else(default_install_dir),
            create_desktop_shortcut: !no_shortcuts,
            create_start_menu: !no_shortcuts,
            write_registry: !no_registry,
            launch_after: false,
        };
        let res = install_app(&opts);
        match res {
            Ok(msg) => {
                if let Some(rp) = report_path {
                    let _ = fs::write(rp, format!("{msg}\n"));
                }
                return Ok(());
            }
            Err(e) => {
                if let Some(rp) = report_path {
                    let _ = fs::write(rp, format!("INSTALL_FAIL: {e}\n"));
                }
                std::process::exit(1);
            }
        }
    }

    if args.iter().any(|a| a == "--uninstall") {
        let dir = custom_dir.unwrap_or_else(default_install_dir);
        match uninstall_app(&dir, !no_shortcuts, !no_registry) {
            Ok(msg) => {
                if let Some(rp) = report_path {
                    let _ = fs::write(rp, format!("{msg}\n"));
                }
                return Ok(());
            }
            Err(e) => {
                if let Some(rp) = report_path {
                    let _ = fs::write(rp, format!("UNINSTALL_FAIL: {e}\n"));
                }
                std::process::exit(1);
            }
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([560.0, 405.0])
        .with_resizable(false)
        .with_title("Cài đặt CHIN HUEI Door Studio");
    if let Some(ic) = load_window_icon() {
        viewport = viewport.with_icon(ic);
    }

    eframe::run_native(
        "CHIN HUEI Door Studio Setup",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(InstallerApp::new(cc)))),
    )
}
