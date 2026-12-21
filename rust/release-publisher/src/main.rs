#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    RichText, ScrollArea, Stroke, TextStyle, Vec2,
};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const FONT_BOLD_FAMILY: &str = "mn_bold";
const FONT_BRAND_FAMILY: &str = "chinhuei_brand";
const FONT_INTER_REG: &[u8] = include_bytes!("../../app/assets/fonts/Inter-Regular.ttf");
const FONT_INTER_BOLD: &[u8] = include_bytes!("../../app/assets/fonts/Inter-Bold.ttf");
const FONT_MONTSERRAT_BOLD: &[u8] = include_bytes!("../../app/assets/fonts/Montserrat-Bold.ttf");
const ICON_PNG: &[u8] = include_bytes!("../../app/assets/chinhuei_logo.png");

const COLOR_BG: Color32 = Color32::from_rgb(244, 245, 247);
const COLOR_PANEL: Color32 = Color32::WHITE;
const COLOR_PANEL_SUB: Color32 = Color32::from_rgb(248, 249, 251);
const COLOR_INK: Color32 = Color32::from_rgb(38, 38, 38);
const COLOR_MUTED: Color32 = Color32::from_rgb(107, 114, 128);
const COLOR_LINE: Color32 = Color32::from_rgb(225, 225, 225);
const COLOR_LINE_DARK: Color32 = Color32::from_rgb(184, 189, 196);
const COLOR_BRAND_RED: Color32 = Color32::from_rgb(225, 0, 9);
const COLOR_BRAND_RED_DARK: Color32 = Color32::from_rgb(184, 0, 7);
const COLOR_NAV_BG: Color32 = Color32::from_rgb(74, 79, 84);
const COLOR_PRIMARY: Color32 = Color32::from_rgb(51, 68, 156);
const COLOR_PRIMARY_SOFT: Color32 = Color32::from_rgb(238, 241, 250);
const COLOR_GOOD: Color32 = Color32::from_rgb(22, 163, 74);
const COLOR_GOOD_BG: Color32 = Color32::from_rgb(234, 248, 240);
const COLOR_DANGER: Color32 = Color32::from_rgb(178, 0, 0);
const COLOR_DANGER_BG: Color32 = Color32::from_rgb(254, 242, 242);

const STEP_LABELS: [&str; 6] = [
    "1. Kiểm thử",
    "2. Build & Mã hóa",
    "3. Bộ cài Setup",
    "4. Tạo releases/",
    "5. Self-test SHA",
    "6. R2/D1 & Backup",
];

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

pub fn parse_version_parts(raw: &str) -> Option<Vec<u32>> {
    let s = raw.trim().trim_start_matches('\u{feff}').trim_start_matches(['v', 'V']);
    if s.is_empty() {
        return None;
    }
    let segs: Vec<&str> = s.split('.').collect();
    if segs.len() != 3 && segs.len() != 4 {
        return None;
    }
    let mut out = Vec::with_capacity(segs.len());
    for seg in segs {
        if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out.push(seg.parse::<u32>().ok()?);
    }
    Some(out)
}

fn cmp_version_parts(a: &[u32], b: &[u32]) -> std::cmp::Ordering {
    let mut pa = [0u32; 4];
    let mut pb = [0u32; 4];
    for (i, &v) in a.iter().take(4).enumerate() {
        pa[i] = v;
    }
    for (i, &v) in b.iter().take(4).enumerate() {
        pb[i] = v;
    }
    pa.cmp(&pb)
}

pub fn bump_last_segment(parts: &[u32]) -> String {
    let mut next = parts.to_vec();
    if let Some(last) = next.last_mut() {
        *last = last.saturating_add(1);
    }
    next.iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(".")
}

pub fn suggest_next_version(version_file: &Path, releases_dir: &Path) -> (String, String) {
    let file_ver = fs::read_to_string(version_file)
        .ok()
        .and_then(|s| {
            let trimmed = s.trim_start_matches('\u{feff}').trim().to_string();
            parse_version_parts(&trimmed).map(|p| (trimmed, p))
        });

    let mut best_parts = file_ver
        .as_ref()
        .map(|(_, p)| p.clone())
        .unwrap_or_else(|| vec![0, 0, 0, 0]);
    let current_display = file_ver
        .as_ref()
        .map(|(s, _)| s.clone())
        .unwrap_or_else(|| "0.0.0.0".into());

    if let Ok(entries) = fs::read_dir(releases_dir) {
        for entry in entries.flatten() {
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some(parts) = parse_version_parts(&name)
                && cmp_version_parts(&parts, &best_parts) == std::cmp::Ordering::Greater
            {
                best_parts = parts;
            }
        }
    }

    (current_display, bump_last_segment(&best_parts))
}

fn is_valid_project_root(p: &Path) -> bool {
    p.join("VERSION").is_file() && p.join("package_release.ps1").is_file()
}

fn detect_project_root() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent().map(Path::to_path_buf);
        for _ in 0..5 {
            if let Some(dir) = cur {
                if is_valid_project_root(&dir) {
                    return Some(dir);
                }
                cur = dir.parent().map(Path::to_path_buf);
            } else {
                break;
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir()
        && is_valid_project_root(&cwd)
    {
        return Some(cwd);
    }
    None
}

struct PublishLockGuard {
    path: PathBuf,
}

impl Drop for PublishLockGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn is_pid_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("tasklist");
        cmd.args(["/FI", &format!("PID eq {pid}"), "/NH"]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let Ok(out) = cmd.output() else {
            return true;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        text.contains(&pid.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

fn acquire_publish_lock(lock_path: &Path) -> Result<PublishLockGuard, String> {
    if let Some(parent) = lock_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    for attempt in 0..2 {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(lock_path)
        {
            Ok(mut f) => {
                let _ = write!(f, "{}", std::process::id());
                return Ok(PublishLockGuard {
                    path: lock_path.to_path_buf(),
                });
            }
            Err(_) if attempt == 0 => {
                let stale_pid = fs::read_to_string(lock_path)
                    .ok()
                    .and_then(|s| s.trim().parse::<u32>().ok());
                match stale_pid {
                    Some(pid) if pid != std::process::id() && is_pid_alive(pid) => {
                        return Err(format!(
                            "Đang có tiến trình phát hành khác chạy (PID={pid})."
                        ));
                    }
                    _ => {
                        let _ = fs::remove_file(lock_path);
                    }
                }
            }
            Err(e) => {
                return Err(format!("Không tạo được khóa phát hành: {e}"));
            }
        }
    }
    Err("Không chiếm được khóa phát hành.".into())
}

fn parse_step_marker(line: &str) -> Option<usize> {
    let idx = line.find("=== [")?;
    let rest = &line[idx + 5..];
    let digit = rest.chars().next()?;
    let n = digit.to_digit(10)? as usize;
    if (1..=6).contains(&n) && rest[1..].starts_with("/6]") {
        Some(n)
    } else {
        None
    }
}

enum WorkerEvent {
    Log(String),
    Step(usize),
    Finished { ok: bool, summary: String },
}

struct PublisherApp {
    project_root: Option<PathBuf>,
    current_version: String,
    target_version: String,
    release_notes: String,
    channel_beta: bool,
    publish_cloudflare: bool,
    is_mandatory: bool,
    push_github: bool,
    clean_after: bool,
    running: bool,
    active_step: usize,
    finished_ok: Option<bool>,
    status_msg: String,
    logs: Vec<String>,
    rx: Option<Receiver<WorkerEvent>>,
    logo_tex: Option<egui::TextureHandle>,
}

impl PublisherApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts_and_style(&cc.egui_ctx);
        let logo_tex = load_logo_texture(&cc.egui_ctx);
        let project_root = detect_project_root();
        let (current_version, target_version, status_msg) = match &project_root {
            Some(root) => {
                let (cur, next) = suggest_next_version(
                    &root.join("VERSION"),
                    &root.join("dist").join("releases"),
                );
                (
                    cur.clone(),
                    next.clone(),
                    format!(
                        "Sẵn sàng phát hành v{next} (hiện tại: v{cur}). Bấm \"BẮT ĐẦU PHÁT HÀNH\" để chạy toàn trình."
                    ),
                )
            }
            None => (
                "?".into(),
                "0.0.0.2".into(),
                "Không tìm thấy thư mục dự án chứa VERSION & package_release.ps1.".into(),
            ),
        };

        Self {
            project_root,
            current_version,
            target_version,
            release_notes: String::new(),
            channel_beta: false,
            publish_cloudflare: true,
            is_mandatory: false,
            push_github: true,
            clean_after: true,
            running: false,
            active_step: 0,
            finished_ok: None,
            status_msg,
            logs: Vec::new(),
            rx: None,
            logo_tex,
        }
    }

    fn refresh_versions(&mut self) {
        if let Some(root) = &self.project_root {
            let (cur, next) = suggest_next_version(
                &root.join("VERSION"),
                &root.join("dist").join("releases"),
            );
            self.current_version = cur;
            self.target_version = next;
        }
    }

    fn start_release(&mut self, ctx: &egui::Context) {
        if self.running {
            return;
        }
        let Some(root) = self.project_root.clone() else {
            self.status_msg = "Không xác định được thư mục dự án.".into();
            self.finished_ok = Some(false);
            return;
        };
        let ver = self.target_version.trim().to_string();
        if parse_version_parts(&ver).is_none() {
            self.status_msg =
                "Phiên bản không hợp lệ. Chỉ nhập định dạng A.B.C hoặc A.B.C.D (VD: 0.0.0.2)."
                    .into();
            self.finished_ok = Some(false);
            return;
        }

        let notes = self.release_notes.clone();
        let channel = if self.channel_beta { "beta" } else { "stable" }.to_string();
        let publish_cf = self.publish_cloudflare;
        let mandatory = self.is_mandatory;
        let push_gh = self.push_github;
        let clean = self.clean_after;

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.running = true;
        self.active_step = 0;
        self.finished_ok = None;
        self.logs.clear();
        self.status_msg = format!("Đang chạy pipeline phát hành v{ver}...");
        let ctx = ctx.clone();

        thread::spawn(move || {
            let lock_path = root.join("dist").join(".publish.lock");
            let _lock = match acquire_publish_lock(&lock_path) {
                Ok(g) => g,
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Finished {
                        ok: false,
                        summary: e,
                    });
                    ctx.request_repaint();
                    return;
                }
            };

            let notes_file =
                std::env::temp_dir().join(format!("chinhuei_rel_notes_{}.txt", std::process::id()));
            if let Err(e) = fs::write(&notes_file, notes.as_bytes()) {
                let _ = tx.send(WorkerEvent::Finished {
                    ok: false,
                    summary: format!("Không ghi được file ghi chú tạm: {e}"),
                });
                ctx.request_repaint();
                return;
            }

            let script = root.join("package_release.ps1");
            let mut cmd = Command::new("powershell.exe");
            cmd.args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                script.to_string_lossy().as_ref(),
                "-Version",
                &ver,
                "-WriteVersion",
                "-Channel",
                &channel,
                "-NotesFile",
                notes_file.to_string_lossy().as_ref(),
            ]);
            if publish_cf {
                cmd.arg("-PublishCloudflare");
            }
            if mandatory {
                cmd.arg("-Mandatory");
            }
            if push_gh {
                cmd.arg("-PushGithub");
            }
            if clean {
                cmd.arg("-CleanAfter");
            }
            cmd.current_dir(&root);
            cmd.stdout(Stdio::piped());
            cmd.stderr(Stdio::piped());
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    let _ = fs::remove_file(&notes_file);
                    let _ = tx.send(WorkerEvent::Finished {
                        ok: false,
                        summary: format!("Không khởi chạy được PowerShell: {e}"),
                    });
                    ctx.request_repaint();
                    return;
                }
            };

            let stdout = child.stdout.take();
            let stderr = child.stderr.take();
            let tx_out = tx.clone();
            let ctx_out = ctx.clone();
            let t_out = stdout.map(|s| {
                thread::spawn(move || {
                    for line in BufReader::new(s).lines().map_while(Result::ok) {
                        if let Some(step) = parse_step_marker(&line) {
                            let _ = tx_out.send(WorkerEvent::Step(step));
                        }
                        let _ = tx_out.send(WorkerEvent::Log(line));
                        ctx_out.request_repaint();
                    }
                })
            });

            let tx_err = tx.clone();
            let ctx_err = ctx.clone();
            let t_err = stderr.map(|s| {
                thread::spawn(move || {
                    for line in BufReader::new(s).lines().map_while(Result::ok) {
                        let _ = tx_err.send(WorkerEvent::Log(format!("[ERR] {line}")));
                        ctx_err.request_repaint();
                    }
                })
            });

            let status = child.wait();
            if let Some(h) = t_out {
                let _ = h.join();
            }
            if let Some(h) = t_err {
                let _ = h.join();
            }
            let _ = fs::remove_file(&notes_file);

            match status {
                Ok(st) if st.success() => {
                    let _ = tx.send(WorkerEvent::Finished {
                        ok: true,
                        summary: format!(
                            "PHÁT HÀNH THÀNH CÔNG v{ver}! Đã tạo dist\\releases\\v{ver}\\ và sẵn sàng Auto-Update."
                        ),
                    });
                }
                Ok(st) => {
                    let _ = tx.send(WorkerEvent::Finished {
                        ok: false,
                        summary: format!(
                            "Phát hành thất bại (mã thoát {:?}). Kiểm tra log bên dưới (VERSION được tự động hoàn nguyên nếu chưa đẩy R2/D1).",
                            st.code()
                        ),
                    });
                }
                Err(e) => {
                    let _ = tx.send(WorkerEvent::Finished {
                        ok: false,
                        summary: format!("Lỗi đợi tiến trình phát hành: {e}"),
                    });
                }
            }
            ctx.request_repaint();
        });
    }

    fn poll_worker(&mut self) {
        let mut finished = None;
        if let Some(rx) = &self.rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    WorkerEvent::Log(line) => {
                        self.logs.push(line);
                        if self.logs.len() > 2000 {
                            let drop_n = self.logs.len() - 2000;
                            self.logs.drain(0..drop_n);
                        }
                    }
                    WorkerEvent::Step(step) => {
                        self.active_step = step;
                    }
                    WorkerEvent::Finished { ok, summary } => {
                        finished = Some((ok, summary));
                    }
                }
            }
        }
        if let Some((ok, summary)) = finished {
            self.running = false;
            self.rx = None;
            self.finished_ok = Some(ok);
            self.status_msg = summary;
            if ok {
                self.active_step = 7;
                self.refresh_versions();
            }
        }
    }

    fn open_releases_dir(&self) {
        if let Some(root) = &self.project_root {
            let dir = root.join("dist").join("releases");
            let _ = fs::create_dir_all(&dir);
            #[cfg(windows)]
            {
                let mut cmd = Command::new("explorer.exe");
                cmd.arg(dir);
                let _ = cmd.spawn();
            }
        }
    }
}

impl eframe::App for PublisherApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.poll_worker();
        let ctx = ui.ctx().clone();

        egui::Panel::top("publisher_header")
            .frame(egui::Frame::new().fill(COLOR_NAV_BG).inner_margin(Margin::same(0)))
            .exact_size(54.0)
            .show(ui, |ui| {
                let w = ui.available_width().max(400.0);
                let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 54.0), egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, 0.0, COLOR_NAV_BG);
                let cy = rect.center().y;
                if let Some(tex) = &self.logo_tex {
                    let lr = egui::Rect::from_min_size(
                        egui::Pos2::new(rect.left() + 14.0, cy - 18.0),
                        egui::vec2(36.0, 36.0),
                    );
                    p.image(
                        tex.id(),
                        lr,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                let tx = rect.left() + 60.0;
                p.text(
                    egui::Pos2::new(tx, cy - 1.0),
                    egui::Align2::LEFT_BOTTOM,
                    "CHIN HUEI RELEASE PUBLISHER",
                    brand_font(14.5),
                    Color32::WHITE,
                );
                p.text(
                    egui::Pos2::new(tx, cy + 2.0),
                    egui::Align2::LEFT_TOP,
                    "TẠO VERSION · MÃ HÓA CHỐNG DỊCH NGƯỢC · ĐẨY R2/D1 AUTO-UPDATE",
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
                // Config card
                egui::Frame::new()
                    .fill(COLOR_PANEL)
                    .stroke(Stroke::new(1.0, COLOR_LINE))
                    .corner_radius(8)
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let root_str = self
                            .project_root
                            .as_ref()
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_else(|| "Chưa tìm thấy".into());
                        ui.label(
                            RichText::new(format!(
                                "Dự án: {root_str}  ·  Phiên bản hiện tại: v{}",
                                self.current_version
                            ))
                            .size(11.5)
                            .color(COLOR_MUTED),
                        );
                        ui.add_space(6.0);

                        let ver_valid = parse_version_parts(&self.target_version).is_some();
                        ui.horizontal(|ui| {
                            ui.label(bold_text("Phiên bản mới:", 12.5).color(COLOR_INK));
                            ui.add_enabled(
                                !self.running,
                                egui::TextEdit::singleline(&mut self.target_version)
                                    .desired_width(140.0),
                            );
                            if ui
                                .add_enabled(
                                    !self.running,
                                    egui::Button::new("Gợi ý kế tiếp")
                                        .corner_radius(CornerRadius::same(5)),
                                )
                                .clicked()
                            {
                                self.refresh_versions();
                            }
                            if ver_valid {
                                ui.label(
                                    RichText::new(format!(
                                        "-> dist\\releases\\v{}\\",
                                        self.target_version.trim()
                                    ))
                                    .size(11.5)
                                    .color(COLOR_PRIMARY),
                                );
                            } else {
                                ui.label(
                                    bold_text("Sai định dạng (VD: 0.0.0.2)", 11.5)
                                        .color(COLOR_DANGER),
                                );
                            }
                        });

                        ui.add_space(6.0);
                        ui.label(bold_text("Ghi chú phát hành (hiển thị trên popup app nhân viên):", 12.0).color(COLOR_INK));
                        ui.add_enabled(
                            !self.running,
                            egui::TextEdit::multiline(&mut self.release_notes)
                                .hint_text("VD: Cập nhật mẫu cửa mới, tối ưu đường dao CNC, sửa lỗi...")
                                .desired_rows(3)
                                .desired_width(f32::INFINITY),
                        );

                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.add_enabled_ui(!self.running, |ui| {
                                ui.checkbox(
                                    &mut self.publish_cloudflare,
                                    "Đẩy Cloudflare R2/D1 (Auto-Update)",
                                );
                                ui.checkbox(&mut self.is_mandatory, "Bắt buộc cập nhật");
                                ui.checkbox(&mut self.push_github, "Backup GitHub");
                                ui.checkbox(&mut self.clean_after, "Dọn <= 1 GB");
                                ui.checkbox(&mut self.channel_beta, "Kênh beta");
                            });
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new("Mở thư mục releases")
                                        .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                self.open_releases_dir();
                            }
                            if ui
                                .add_enabled(
                                    !self.running,
                                    egui::Button::new("Làm mới phiên bản")
                                        .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                            {
                                self.refresh_versions();
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let label = if self.running {
                                    "ĐANG CHẠY..."
                                } else {
                                    "BẮT ĐẦU PHÁT HÀNH"
                                };
                                let btn = egui::Button::new(
                                    brand_text(label, 12.5).color(Color32::WHITE),
                                )
                                .fill(COLOR_BRAND_RED)
                                .stroke(Stroke::new(1.0, COLOR_BRAND_RED_DARK))
                                .corner_radius(CornerRadius::same(6))
                                .min_size(Vec2::new(195.0, 34.0));
                                let can_start = !self.running
                                    && self.project_root.is_some()
                                    && ver_valid;
                                if ui.add_enabled(can_start, btn).clicked() {
                                    self.start_release(&ctx);
                                }
                            });
                        });
                    });

                ui.add_space(8.0);

                // Step progress chips
                ui.horizontal_wrapped(|ui| {
                    for (idx, label) in STEP_LABELS.iter().enumerate() {
                        let step_num = idx + 1;
                        let (bg, fg, border) = if self.active_step > step_num {
                            (COLOR_GOOD_BG, COLOR_GOOD, COLOR_GOOD)
                        } else if self.active_step == step_num && self.running {
                            (COLOR_PRIMARY_SOFT, COLOR_PRIMARY, COLOR_PRIMARY)
                        } else if self.active_step == step_num && self.finished_ok == Some(false) {
                            (COLOR_DANGER_BG, COLOR_DANGER, COLOR_DANGER)
                        } else {
                            (COLOR_PANEL, COLOR_MUTED, COLOR_LINE)
                        };
                        egui::Frame::new()
                            .fill(bg)
                            .stroke(Stroke::new(1.0, border))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.label(bold_text(*label, 10.5).color(fg));
                            });
                    }
                });

                ui.add_space(6.0);

                // Status bar
                let (s_bg, s_border, s_fg) = match self.finished_ok {
                    Some(true) => (COLOR_GOOD_BG, COLOR_GOOD, COLOR_GOOD),
                    Some(false) => (COLOR_DANGER_BG, COLOR_DANGER, COLOR_DANGER),
                    None if self.running => (COLOR_PRIMARY_SOFT, COLOR_PRIMARY, COLOR_PRIMARY),
                    None => (COLOR_PANEL_SUB, COLOR_LINE, COLOR_INK),
                };
                egui::Frame::new()
                    .fill(s_bg)
                    .stroke(Stroke::new(1.0, s_border))
                    .corner_radius(6)
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if self.running {
                                ui.spinner();
                            }
                            ui.label(RichText::new(&self.status_msg).size(12.0).color(s_fg));
                        });
                    });

                ui.add_space(6.0);

                // Live log box
                egui::Frame::new()
                    .fill(Color32::from_rgb(20, 24, 31))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(45, 52, 64)))
                    .corner_radius(6)
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let h = ui.available_height().max(160.0);
                        ScrollArea::vertical()
                            .max_height(h)
                            .stick_to_bottom(true)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if self.logs.is_empty() {
                                    ui.label(
                                        RichText::new("Nhật ký build & phát hành sẽ hiển thị trực tiếp tại đây...")
                                            .monospace()
                                            .size(11.0)
                                            .color(Color32::from_rgb(130, 140, 155)),
                                    );
                                } else {
                                    for line in &self.logs {
                                        let color = if line.starts_with("[ERR]")
                                            || line.contains("FAIL")
                                        {
                                            Color32::from_rgb(252, 129, 129)
                                        } else if line.contains("OK") || line.contains("PASS") {
                                            Color32::from_rgb(134, 239, 172)
                                        } else if line.starts_with("===") {
                                            Color32::from_rgb(147, 197, 253)
                                        } else {
                                            Color32::from_rgb(226, 232, 240)
                                        };
                                        ui.label(
                                            RichText::new(line).monospace().size(11.0).color(color),
                                        );
                                    }
                                }
                            });
                    });
            });
    }
}

fn install_fonts_and_style(ctx: &egui::Context) {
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
    let base_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, "chinhuei_inter_reg".into());
    }
    let mut bold_chain = vec![
        "chinhuei_inter_bold".into(),
        "chinhuei_inter_reg".into(),
    ];
    bold_chain.extend(base_prop.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Name(FONT_BOLD_FAMILY.into()), bold_chain);
    let mut brand_chain = vec![
        "chinhuei_montserrat_bold".into(),
        "chinhuei_inter_bold".into(),
    ];
    brand_chain.extend(base_prop);
    fonts
        .families
        .insert(FontFamily::Name(FONT_BRAND_FAMILY.into()), brand_chain);
    ctx.set_fonts(fonts);

    let mut style = (*ctx.global_style()).clone();
    style.text_styles.insert(TextStyle::Heading, brand_font(14.5));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(12.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(12.0));
    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = COLOR_BG;
    style.visuals.window_fill = COLOR_PANEL;
    style.visuals.extreme_bg_color = COLOR_PANEL;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, COLOR_LINE_DARK);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::same(5);
    ctx.set_global_style(style);
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let img = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    Some(ctx.load_texture("chinhuei_pub_logo", ci, egui::TextureOptions::LINEAR))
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

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([780.0, 620.0])
        .with_min_inner_size([680.0, 520.0])
        .with_title("CHIN HUEI Release Publisher");
    if let Some(ic) = load_window_icon() {
        viewport = viewport.with_icon(ic);
    }

    eframe::run_native(
        "CHIN HUEI Release Publisher",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(PublisherApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_validate_version_cases() {
        assert_eq!(parse_version_parts("0.0.0.1"), Some(vec![0, 0, 0, 1]));
        assert_eq!(parse_version_parts("v1.2.3"), Some(vec![1, 2, 3]));
        assert_eq!(parse_version_parts("0.1"), None);
        assert_eq!(parse_version_parts("a.b.c"), None);
        assert_eq!(parse_version_parts("0.0.0.1;rm"), None);
    }

    #[test]
    fn suggest_next_version_uses_max_of_file_and_releases_dir() {
        let base = std::env::temp_dir().join(format!(
            "chinhuei_pub_test_{}",
            std::process::id()
        ));
        let rel = base.join("releases");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(rel.join("v0.0.0.3")).unwrap();
        fs::create_dir_all(rel.join("v0.0.0.1")).unwrap();
        let ver_file = base.join("VERSION");
        fs::write(&ver_file, "0.0.0.1").unwrap();

        let (cur, next) = suggest_next_version(&ver_file, &rel);
        assert_eq!(cur, "0.0.0.1");
        assert_eq!(next, "0.0.0.4");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn publish_lock_prevents_concurrent_and_recovers_stale_pid() {
        let lock_path = std::env::temp_dir().join(format!(
            "chinhuei_pub_lock_test_{}.lock",
            std::process::id()
        ));
        let _ = fs::remove_file(&lock_path);

        // Stale non-existent PID should be cleaned up automatically
        fs::write(&lock_path, "99999999").unwrap();
        {
            let _guard = acquire_publish_lock(&lock_path).expect("should recover stale lock");
            assert!(lock_path.exists());
        }
        assert!(!lock_path.exists());
    }
}
