//! Interactive 2D CAD Preview Canvas, Rulers, Snap Engine, Marquee Selection, Formula Bar, and VCB.

#![forbid(unsafe_code)]

use crate::fonts::{
    COLOR_CANVAS_BG, COLOR_DANGER, COLOR_GOOD, COLOR_INK, COLOR_LINE, COLOR_LINE_DARK,
    COLOR_MINI_ACTIVE_BG, COLOR_MINI_ACTIVE_BORDER, COLOR_MINI_ACTIVE_FG, COLOR_MUTED, COLOR_PANEL,
    COLOR_PRIMARY, COLOR_PRIMARY_BORDER, COLOR_PRIMARY_DARK, COLOR_PRIMARY_SOFT, COLOR_SELECTED,
    COLOR_TOOL_ACTIVE, COLOR_TOOL_ACTIVE_BORDER, bold_font, bold_text, draw_vertical_text,
    mn_secondary_button, paint_eye_glyph,
};
use crate::state::{
    DrawStage, StudioState, ToolMode, compute_assigned_contour_groups, job_color,
    sample_arc_world_points, shape_world_bounds,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, Vec2,
};
use mn_door_model::{Guide, Shape, round1};
use mn_formula_rs::port::{
    calc_bulge_f64, compute_arc_geometry_typed, dist_to_segment_f64, eval_formula_map,
    seg_intersects_box_bool,
};
use std::collections::{HashMap, HashSet};

const RULER_LEFT: f32 = 36.0;
const RULER_TOP: f32 = 22.0;

fn nice_step(target_mm: f64) -> f64 {
    let raw = target_mm.max(1.0);
    let pow10 = 10.0_f64.powf(raw.log10().floor());
    let frac = raw / pow10;
    let nice = if frac <= 1.5 {
        1.0
    } else if frac <= 3.0 {
        2.0
    } else if frac <= 7.0 {
        5.0
    } else {
        10.0
    };
    nice * pow10
}

fn world_to_screen(rect: Rect, pan_x: f32, pan_y: f32, zoom: f32, wx: f64, wy: f64) -> Pos2 {
    let cx = rect.center().x;
    let cy = rect.center().y;
    Pos2::new(
        cx + pan_x + (wx as f32) * zoom,
        cy + pan_y - (wy as f32) * zoom,
    )
}

fn screen_to_world(rect: Rect, pan_x: f32, pan_y: f32, zoom: f32, sp: Pos2) -> [f64; 2] {
    let cx = rect.center().x;
    let cy = rect.center().y;
    let wx = ((sp.x - cx - pan_x) / zoom) as f64;
    let wy = ((cy + pan_y - sp.y) / zoom) as f64;
    [wx, wy]
}

fn fit_view(st: &mut StudioState, rect: Rect) {
    let w = st.working.params.width.max(100.0) as f32;
    let h = st.working.params.height.max(100.0) as f32;
    let avail_w = (rect.width() - RULER_LEFT - 90.0).max(80.0);
    let avail_h = (rect.height() - RULER_TOP - 46.0).max(80.0);
    let z = (avail_w / w).min(avail_h / h).clamp(0.05, 4.0);
    st.view_zoom = z;
    st.view_pan_x = -(w * 0.5) * z + RULER_LEFT * 0.5 + 14.0;
    st.view_pan_y = (h * 0.5) * z + RULER_TOP * 0.5;
    st.fit_requested = false;
}

fn collect_snap_points(st: &StudioState) -> Vec<([f64; 2], &'static str)> {
    let mut pts = Vec::new();
    let w = st.working.params.width;
    let h = st.working.params.height;
    pts.push(([0.0, 0.0], "Góc"));
    pts.push(([w, 0.0], "Góc"));
    pts.push(([w, h], "Góc"));
    pts.push(([0.0, h], "Góc"));
    pts.push(([w * 0.5, h * 0.5], "Tâm"));
    pts.push(([w * 0.5, 0.0], "Giữa"));
    pts.push(([w * 0.5, h], "Giữa"));
    pts.push(([0.0, h * 0.5], "Giữa"));
    pts.push(([w, h * 0.5], "Giữa"));

    let mut vguides = Vec::new();
    let mut hguides = Vec::new();
    for g in &st.working.guides {
        if g.hidden {
            continue;
        }
        if g.kind == "vline"
            && let Some(pos) = g.pos
        {
            vguides.push(pos);
            pts.push(([pos, 0.0], "Guide"));
            pts.push(([pos, h], "Guide"));
        } else if g.kind == "hline"
            && let Some(pos) = g.pos
        {
            hguides.push(pos);
            pts.push(([0.0, pos], "Guide"));
            pts.push(([w, pos], "Guide"));
        }
    }
    for &vx in &vguides {
        for &hy in &hguides {
            pts.push(([vx, hy], "Giao"));
        }
    }

    for s in &st.working.shapes {
        if !st.is_shape_visible(s) {
            continue;
        }
        match s.shape_type.as_str() {
            "line" | "arc" => {
                let x1 = s.x1.unwrap_or(0.0);
                let y1 = s.y1.unwrap_or(0.0);
                let x2 = s.x2.unwrap_or(0.0);
                let y2 = s.y2.unwrap_or(0.0);
                pts.push(([x1, y1], "Đầu"));
                pts.push(([x2, y2], "Đầu"));
                pts.push(([(x1 + x2) * 0.5, (y1 + y2) * 0.5], "Giữa"));
                if s.shape_type == "arc"
                    && let Some(g) =
                        compute_arc_geometry_typed(x1, y1, x2, y2, s.bulge.unwrap_or(0.0))
                {
                    pts.push(([g.mid_x, g.mid_y], "Đỉnh"));
                    pts.push(([g.cx, g.cy], "Tâm"));
                }
            }
            "rect" => {
                let x = s.x.unwrap_or(0.0);
                let y = s.y.unwrap_or(0.0);
                let rw = s.w.unwrap_or(0.0);
                let rh = s.h.unwrap_or(0.0);
                pts.push(([x, y], "Góc"));
                pts.push(([x + rw, y], "Góc"));
                pts.push(([x + rw, y + rh], "Góc"));
                pts.push(([x, y + rh], "Góc"));
                pts.push(([x + rw * 0.5, y + rh * 0.5], "Tâm"));
            }
            "circle" => {
                let cx = s.cx.unwrap_or(0.0);
                let cy = s.cy.unwrap_or(0.0);
                let r = s.r.unwrap_or(0.0);
                pts.push(([cx, cy], "Tâm"));
                pts.push(([cx + r, cy], "Cạnh"));
                pts.push(([cx - r, cy], "Cạnh"));
                pts.push(([cx, cy + r], "Cạnh"));
                pts.push(([cx, cy - r], "Cạnh"));
            }
            "point" => {
                pts.push(([s.x.unwrap_or(0.0), s.y.unwrap_or(0.0)], "Điểm"));
            }
            _ => {}
        }
    }
    pts
}

fn find_snap(st: &StudioState, raw: [f64; 2]) -> ([f64; 2], Option<([f64; 2], &'static str)>) {
    if !st.snap_enabled {
        return ([round1(raw[0]), round1(raw[1])], None);
    }
    let tol_mm = (10.0 / st.view_zoom as f64).max(5.0);
    let pts = collect_snap_points(st);
    let mut best_dist = tol_mm;
    let mut best = None;
    for (pt, kind) in pts {
        let d = (raw[0] - pt[0]).hypot(raw[1] - pt[1]);
        if d <= best_dist {
            best_dist = d;
            best = Some((pt, kind));
        }
    }
    if let Some((pt, kind)) = best {
        ([round1(pt[0]), round1(pt[1])], Some((pt, kind)))
    } else {
        ([round1(raw[0]), round1(raw[1])], None)
    }
}

fn sample_arc_screen_points(rect: Rect, pan_x: f32, pan_y: f32, zoom: f32, s: &Shape) -> Vec<Pos2> {
    sample_arc_world_points(s, 28)
        .into_iter()
        .map(|[wx, wy]| world_to_screen(rect, pan_x, pan_y, zoom, wx, wy))
        .collect()
}

fn hit_test_vertex(st: &StudioState, wx: f64, wy: f64) -> Option<(String, u8)> {
    let tol = (9.0 / st.view_zoom as f64).max(5.0);
    for s in st.working.shapes.iter().rev() {
        if !st.is_shape_visible(s) {
            continue;
        }
        match s.shape_type.as_str() {
            "point" => {
                if (wx - s.x.unwrap_or(0.0)).hypot(wy - s.y.unwrap_or(0.0)) <= tol {
                    return Some((s.id.clone(), 0));
                }
            }
            "line" | "arc" => {
                if (wx - s.x1.unwrap_or(0.0)).hypot(wy - s.y1.unwrap_or(0.0)) <= tol {
                    return Some((s.id.clone(), 1));
                }
                if (wx - s.x2.unwrap_or(0.0)).hypot(wy - s.y2.unwrap_or(0.0)) <= tol {
                    return Some((s.id.clone(), 2));
                }
            }
            _ => {}
        }
    }
    None
}

fn hit_test_shape(st: &StudioState, wx: f64, wy: f64) -> Option<String> {
    let tol = (7.0 / st.view_zoom as f64).max(4.0);
    for s in st.working.shapes.iter().rev() {
        if !st.is_shape_visible(s) {
            continue;
        }
        let hit = match s.shape_type.as_str() {
            "point" => (wx - s.x.unwrap_or(0.0)).hypot(wy - s.y.unwrap_or(0.0)) <= tol * 1.3,
            "line" => {
                dist_to_segment_f64(
                    wx,
                    wy,
                    s.x1.unwrap_or(0.0),
                    s.y1.unwrap_or(0.0),
                    s.x2.unwrap_or(0.0),
                    s.y2.unwrap_or(0.0),
                ) <= tol
            }
            "rect" => {
                let x = s.x.unwrap_or(0.0);
                let y = s.y.unwrap_or(0.0);
                let rw = s.w.unwrap_or(0.0);
                let rh = s.h.unwrap_or(0.0);
                dist_to_segment_f64(wx, wy, x, y, x + rw, y) <= tol
                    || dist_to_segment_f64(wx, wy, x + rw, y, x + rw, y + rh) <= tol
                    || dist_to_segment_f64(wx, wy, x + rw, y + rh, x, y + rh) <= tol
                    || dist_to_segment_f64(wx, wy, x, y + rh, x, y) <= tol
                    || (s.job.as_deref() == Some("pocket")
                        && wx >= x
                        && wx <= x + rw
                        && wy >= y
                        && wy <= y + rh)
            }
            "circle" => {
                let d = (wx - s.cx.unwrap_or(0.0)).hypot(wy - s.cy.unwrap_or(0.0));
                (d - s.r.unwrap_or(0.0)).abs() <= tol
                    || (s.job.as_deref() == Some("pocket") && d <= s.r.unwrap_or(0.0))
            }
            "arc" => {
                let pts = sample_arc_world_points(s, 24);
                pts.windows(2).any(|w_pts| {
                    dist_to_segment_f64(wx, wy, w_pts[0][0], w_pts[0][1], w_pts[1][0], w_pts[1][1])
                        <= tol * 1.4
                })
            }
            _ => false,
        };
        if hit {
            return Some(s.id.clone());
        }
    }
    None
}

fn apply_marquee_selection(
    st: &mut StudioState,
    rect: Rect,
    start: Pos2,
    cur: Pos2,
    additive: bool,
) {
    let is_window = cur.x >= start.x;
    let min_x = start.x.min(cur.x) as f64;
    let max_x = start.x.max(cur.x) as f64;
    let min_y = start.y.min(cur.y) as f64;
    let max_y = start.y.max(cur.y) as f64;
    let px = st.view_pan_x;
    let py = st.view_pan_y;
    let zm = st.view_zoom;

    let mut matched = Vec::new();
    for s in &st.working.shapes {
        if !st.is_shape_visible(s) {
            continue;
        }
        let hit = match s.shape_type.as_str() {
            "point" => {
                let sp = world_to_screen(rect, px, py, zm, s.x.unwrap_or(0.0), s.y.unwrap_or(0.0));
                sp.x as f64 >= min_x
                    && sp.x as f64 <= max_x
                    && sp.y as f64 >= min_y
                    && sp.y as f64 <= max_y
            }
            "line" => {
                let a = world_to_screen(rect, px, py, zm, s.x1.unwrap_or(0.0), s.y1.unwrap_or(0.0));
                let b = world_to_screen(rect, px, py, zm, s.x2.unwrap_or(0.0), s.y2.unwrap_or(0.0));
                if is_window {
                    a.x as f64 >= min_x
                        && a.x as f64 <= max_x
                        && a.y as f64 >= min_y
                        && a.y as f64 <= max_y
                        && b.x as f64 >= min_x
                        && b.x as f64 <= max_x
                        && b.y as f64 >= min_y
                        && b.y as f64 <= max_y
                } else {
                    seg_intersects_box_bool(
                        a.x as f64, a.y as f64, b.x as f64, b.y as f64, min_x, min_y, max_x, max_y,
                    )
                }
            }
            "rect" => {
                let x = s.x.unwrap_or(0.0);
                let y = s.y.unwrap_or(0.0);
                let rw = s.w.unwrap_or(0.0);
                let rh = s.h.unwrap_or(0.0);
                let tl = world_to_screen(rect, px, py, zm, x, y + rh);
                let br = world_to_screen(rect, px, py, zm, x + rw, y);
                if is_window {
                    tl.x as f64 >= min_x
                        && br.x as f64 <= max_x
                        && tl.y as f64 >= min_y
                        && br.y as f64 <= max_y
                } else if s.job.as_deref() == Some("pocket") {
                    !((br.x as f64) < min_x
                        || (tl.x as f64) > max_x
                        || (br.y as f64) < min_y
                        || (tl.y as f64) > max_y)
                } else {
                    seg_intersects_box_bool(
                        tl.x as f64,
                        tl.y as f64,
                        br.x as f64,
                        tl.y as f64,
                        min_x,
                        min_y,
                        max_x,
                        max_y,
                    ) || seg_intersects_box_bool(
                        br.x as f64,
                        tl.y as f64,
                        br.x as f64,
                        br.y as f64,
                        min_x,
                        min_y,
                        max_x,
                        max_y,
                    ) || seg_intersects_box_bool(
                        br.x as f64,
                        br.y as f64,
                        tl.x as f64,
                        br.y as f64,
                        min_x,
                        min_y,
                        max_x,
                        max_y,
                    ) || seg_intersects_box_bool(
                        tl.x as f64,
                        br.y as f64,
                        tl.x as f64,
                        tl.y as f64,
                        min_x,
                        min_y,
                        max_x,
                        max_y,
                    )
                }
            }
            "circle" => {
                let sc =
                    world_to_screen(rect, px, py, zm, s.cx.unwrap_or(0.0), s.cy.unwrap_or(0.0));
                let sr = s.r.unwrap_or(0.0) * (zm as f64);
                if is_window {
                    (sc.x as f64) - sr >= min_x
                        && (sc.x as f64) + sr <= max_x
                        && (sc.y as f64) - sr >= min_y
                        && (sc.y as f64) + sr <= max_y
                } else {
                    let cx_c = (sc.x as f64).clamp(min_x, max_x);
                    let cy_c = (sc.y as f64).clamp(min_y, max_y);
                    (sc.x as f64 - cx_c).hypot(sc.y as f64 - cy_c) <= sr
                }
            }
            "arc" => {
                let x1 = s.x1.unwrap_or(0.0);
                let y1 = s.y1.unwrap_or(0.0);
                let x2 = s.x2.unwrap_or(0.0);
                let y2 = s.y2.unwrap_or(0.0);
                let p1 = world_to_screen(rect, px, py, zm, x1, y1);
                let p2 = world_to_screen(rect, px, py, zm, x2, y2);
                let pm = if let Some(g) =
                    compute_arc_geometry_typed(x1, y1, x2, y2, s.bulge.unwrap_or(0.0))
                {
                    world_to_screen(rect, px, py, zm, g.mid_x, g.mid_y)
                } else {
                    p1
                };
                if is_window {
                    [p1, p2, pm].iter().all(|pt| {
                        (pt.x as f64) >= min_x
                            && (pt.x as f64) <= max_x
                            && (pt.y as f64) >= min_y
                            && (pt.y as f64) <= max_y
                    })
                } else {
                    seg_intersects_box_bool(
                        p1.x as f64,
                        p1.y as f64,
                        pm.x as f64,
                        pm.y as f64,
                        min_x,
                        min_y,
                        max_x,
                        max_y,
                    ) || seg_intersects_box_bool(
                        pm.x as f64,
                        pm.y as f64,
                        p2.x as f64,
                        p2.y as f64,
                        min_x,
                        min_y,
                        max_x,
                        max_y,
                    )
                }
            }
            _ => false,
        };
        if hit {
            matched.push(s.id.clone());
        }
    }

    if additive {
        for id in matched {
            if !st.selected_ids.contains(&id) {
                st.selected_ids.push(id);
            }
        }
    } else {
        st.selected_ids = matched;
    }
    st.sync_formula_bar();
}

fn translate_shape(s: &mut Shape, dx: f64, dy: f64) {
    s.formula = None;
    match s.shape_type.as_str() {
        "line" | "arc" => {
            s.x1 = Some(round1(s.x1.unwrap_or(0.0) + dx));
            s.y1 = Some(round1(s.y1.unwrap_or(0.0) + dy));
            s.x2 = Some(round1(s.x2.unwrap_or(0.0) + dx));
            s.y2 = Some(round1(s.y2.unwrap_or(0.0) + dy));
        }
        "rect" | "point" => {
            s.x = Some(round1(s.x.unwrap_or(0.0) + dx));
            s.y = Some(round1(s.y.unwrap_or(0.0) + dy));
        }
        "circle" => {
            s.cx = Some(round1(s.cx.unwrap_or(0.0) + dx));
            s.cy = Some(round1(s.cy.unwrap_or(0.0) + dy));
        }
        _ => {}
    }
}

fn draw_dashed_line(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let delta = b - a;
    let total = delta.length();
    if total < 0.5 {
        return;
    }
    let dir = delta / total;
    let mut dist = 0.0_f32;
    while dist < total {
        let end = (dist + dash).min(total);
        painter.line_segment([a + dir * dist, a + dir * end], stroke);
        dist += dash + gap;
    }
}

fn handle_shortcuts(ctx: &egui::Context, st: &mut StudioState) {
    if ctx.egui_wants_keyboard_input() || st.job_modal.open {
        return;
    }
    ctx.input(|i| {
        if i.key_pressed(egui::Key::Space) {
            st.tool = ToolMode::Select;
            st.draw_stage = DrawStage::Idle;
        } else if i.key_pressed(egui::Key::L) {
            st.tool = ToolMode::Line;
            st.draw_stage = DrawStage::Idle;
        } else if i.key_pressed(egui::Key::R) {
            st.tool = ToolMode::Rect;
            st.draw_stage = DrawStage::Idle;
        } else if i.key_pressed(egui::Key::C) && !i.modifiers.ctrl {
            st.tool = ToolMode::Circle;
            st.draw_stage = DrawStage::Idle;
        } else if i.key_pressed(egui::Key::A) && !i.modifiers.ctrl {
            st.tool = ToolMode::Arc;
            st.draw_stage = DrawStage::Idle;
        } else if i.key_pressed(egui::Key::P) {
            st.tool = ToolMode::Point;
            st.draw_stage = DrawStage::Idle;
        } else if i.key_pressed(egui::Key::M) {
            st.tool = ToolMode::Move;
            st.draw_stage = DrawStage::Idle;
        } else if i.key_pressed(egui::Key::T) {
            st.tool = ToolMode::Tape;
            st.draw_stage = DrawStage::Idle;
        } else if i.key_pressed(egui::Key::F) {
            st.tool = ToolMode::Offset;
            st.draw_stage = DrawStage::Idle;
        } else if i.key_pressed(egui::Key::Z) && i.modifiers.ctrl {
            st.undo();
        } else if i.key_pressed(egui::Key::Y) && i.modifiers.ctrl {
            st.redo();
        } else if i.key_pressed(egui::Key::Z) {
            st.fit_requested = true;
        } else if i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace) {
            st.delete_selected();
        } else if i.key_pressed(egui::Key::Enter) && !st.selected_ids.is_empty() {
            st.open_job_modal_for_selection();
        } else if i.key_pressed(egui::Key::Escape) {
            st.draw_stage = DrawStage::Idle;
            st.selected_ids.clear();
            st.sync_formula_bar();
        }
    });
}

fn paint_tool_glyph(painter: &egui::Painter, c: Pos2, mode: ToolMode, color: Color32) {
    let st = Stroke::new(1.5, color);
    match mode {
        ToolMode::Select => {
            let pts = vec![
                Pos2::new(c.x - 4.0, c.y - 5.0),
                Pos2::new(c.x + 4.5, c.y + 0.5),
                Pos2::new(c.x + 0.5, c.y + 1.5),
                Pos2::new(c.x - 1.5, c.y + 5.0),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        ToolMode::Line => {
            let a = Pos2::new(c.x - 4.5, c.y + 4.5);
            let b = Pos2::new(c.x + 4.5, c.y - 4.5);
            painter.line_segment([a, b], st);
            painter.circle_filled(a, 1.6, color);
            painter.circle_filled(b, 1.6, color);
        }
        ToolMode::Rect => {
            painter.rect_stroke(
                Rect::from_center_size(c, egui::vec2(10.0, 7.5)),
                1.0,
                st,
                egui::StrokeKind::Inside,
            );
        }
        ToolMode::Circle => {
            painter.circle_stroke(c, 4.6, st);
            painter.circle_filled(c, 1.4, color);
        }
        ToolMode::Arc => {
            let mut pts = Vec::new();
            for i in 0..=8 {
                let ang = std::f32::consts::PI + (i as f32 / 8.0) * std::f32::consts::PI;
                pts.push(Pos2::new(
                    c.x + 5.0 * ang.cos(),
                    c.y + 2.5 + 5.2 * ang.sin(),
                ));
            }
            painter.add(egui::Shape::line(pts, st));
            painter.circle_filled(Pos2::new(c.x - 5.0, c.y + 2.5), 1.4, color);
            painter.circle_filled(Pos2::new(c.x + 5.0, c.y + 2.5), 1.4, color);
        }
        ToolMode::Point => {
            painter.circle_filled(c, 2.0, color);
            painter.line_segment([Pos2::new(c.x - 5.5, c.y), Pos2::new(c.x - 2.5, c.y)], st);
            painter.line_segment([Pos2::new(c.x + 2.5, c.y), Pos2::new(c.x + 5.5, c.y)], st);
            painter.line_segment([Pos2::new(c.x, c.y - 5.5), Pos2::new(c.x, c.y - 2.5)], st);
            painter.line_segment([Pos2::new(c.x, c.y + 2.5), Pos2::new(c.x, c.y + 5.5)], st);
        }
        ToolMode::Move => {
            painter.line_segment([Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x + 5.0, c.y)], st);
            painter.line_segment([Pos2::new(c.x, c.y - 5.0), Pos2::new(c.x, c.y + 5.0)], st);
            painter.line_segment(
                [Pos2::new(c.x, c.y - 5.0), Pos2::new(c.x - 2.0, c.y - 3.0)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y - 5.0), Pos2::new(c.x + 2.0, c.y - 3.0)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y + 5.0), Pos2::new(c.x - 2.0, c.y + 3.0)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, c.y + 5.0), Pos2::new(c.x + 2.0, c.y + 3.0)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x - 3.0, c.y - 2.0)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x - 3.0, c.y + 2.0)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + 5.0, c.y), Pos2::new(c.x + 3.0, c.y - 2.0)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + 5.0, c.y), Pos2::new(c.x + 3.0, c.y + 2.0)],
                st,
            );
        }
        ToolMode::Tape => {
            painter.line_segment(
                [
                    Pos2::new(c.x - 4.5, c.y + 4.5),
                    Pos2::new(c.x + 4.5, c.y - 4.5),
                ],
                Stroke::new(2.2, color),
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - 4.5, c.y + 4.5),
                    Pos2::new(c.x - 1.5, c.y + 4.5),
                ],
                st,
            );
        }
        ToolMode::Offset => {
            painter.rect_stroke(
                Rect::from_center_size(c, egui::vec2(10.5, 8.5)),
                1.0,
                st,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_center_size(c, egui::vec2(5.5, 4.0)),
                0.5,
                Stroke::new(1.1, color),
                egui::StrokeKind::Inside,
            );
        }
    }
}

fn draw_cad_tool_btn(
    ui: &mut egui::Ui,
    active: bool,
    badge: &str,
    mode: ToolMode,
    tip: &str,
) -> egui::Response {
    let fg = if active { Color32::WHITE } else { COLOR_INK };
    let galley = ui
        .painter()
        .layout_no_wrap(badge.to_string(), bold_font(9.5), fg);
    let badge_w = galley.size().x + 6.0;
    let total_w = 6.0 + badge_w + 4.0 + 13.0 + 6.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(total_w, 27.0), Sense::click());
    let bg = if active {
        COLOR_TOOL_ACTIVE
    } else if resp.hovered() {
        COLOR_PRIMARY_SOFT
    } else {
        COLOR_PANEL
    };
    let border = if active {
        COLOR_TOOL_ACTIVE_BORDER
    } else if resp.hovered() {
        COLOR_PRIMARY
    } else {
        COLOR_LINE
    };
    let badge_bg = if active {
        Color32::from_rgba_unmultiplied(255, 255, 255, 64)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 20)
    };
    let p = ui.painter();
    p.rect_filled(rect, 4.0, bg);
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );

    let badge_rect = Rect::from_min_size(
        Pos2::new(rect.min.x + 5.0, rect.center().y - 7.5),
        egui::vec2(badge_w, 15.0),
    );
    p.rect_filled(badge_rect, 2.0, badge_bg);
    p.galley(
        Pos2::new(
            badge_rect.center().x - galley.size().x * 0.5,
            badge_rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    let icon_center = Pos2::new(badge_rect.max.x + 10.0, rect.center().y);
    paint_tool_glyph(p, icon_center, mode, fg);
    resp.on_hover_text(tip)
}

fn draw_mini_btn(
    ui: &mut egui::Ui,
    active: bool,
    danger: bool,
    label: &str,
    tip: &str,
) -> egui::Response {
    let btn = if active {
        egui::Button::new(bold_text(label, 11.0).color(COLOR_MINI_ACTIVE_FG))
            .fill(COLOR_MINI_ACTIVE_BG)
            .stroke(Stroke::new(1.0, COLOR_MINI_ACTIVE_BORDER))
            .corner_radius(CornerRadius::same(4))
            .min_size(egui::vec2(0.0, 26.0))
    } else if danger {
        egui::Button::new(egui::RichText::new(label).size(11.0).color(COLOR_DANGER))
            .fill(COLOR_PANEL)
            .stroke(Stroke::new(1.0, COLOR_LINE))
            .corner_radius(CornerRadius::same(4))
            .min_size(egui::vec2(0.0, 26.0))
    } else {
        egui::Button::new(egui::RichText::new(label).size(11.0).color(COLOR_INK))
            .fill(COLOR_PANEL)
            .stroke(Stroke::new(1.0, COLOR_LINE))
            .corner_radius(CornerRadius::same(4))
            .min_size(egui::vec2(0.0, 26.0))
    };
    ui.add(btn).on_hover_text(tip)
}

fn draw_tag_toggle_btn(ui: &mut egui::Ui, active: bool) -> egui::Response {
    let fg = if active {
        COLOR_MINI_ACTIVE_FG
    } else {
        COLOR_INK
    };
    let galley = ui.painter().layout_no_wrap(
        "Tag".to_string(),
        if active {
            bold_font(11.0)
        } else {
            FontId::proportional(11.0)
        },
        fg,
    );
    let total_w = 7.0 + 13.0 + 4.0 + galley.size().x + 7.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(total_w, 26.0), Sense::click());
    let bg = if active {
        COLOR_MINI_ACTIVE_BG
    } else if resp.hovered() {
        COLOR_PRIMARY_SOFT
    } else {
        COLOR_PANEL
    };
    let border = if active {
        COLOR_MINI_ACTIVE_BORDER
    } else if resp.hovered() {
        COLOR_PRIMARY
    } else {
        COLOR_LINE
    };
    let p = ui.painter();
    p.rect_filled(rect, 4.0, bg);
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    paint_eye_glyph(p, Pos2::new(rect.min.x + 13.0, rect.center().y), fg, false);
    p.galley(
        Pos2::new(rect.min.x + 23.0, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    resp.on_hover_text("Bật/Tắt nhãn Tag công việc trên nét")
}

fn fmt_eval_clean(v: f64) -> String {
    let r = round1(v);
    if r.fract() == 0.0 {
        format!("= {}", r as i64)
    } else {
        format!("= {:.1}", r)
    }
}

fn draw_fxy_field(
    ui: &mut egui::Ui,
    axis_label: &str,
    buf: &mut String,
    field_w: f32,
    vars: &HashMap<String, f64>,
) -> bool {
    let mut enter_pressed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.add_sized(
            [12.0, 22.0],
            egui::Label::new(bold_text(axis_label, 11.0).color(COLOR_INK)).selectable(false),
        );
        let (eval_txt, eval_col) = match eval_formula_map(buf.trim(), vars) {
            Ok(v) => (fmt_eval_clean(v), Color32::from_rgb(21, 128, 61)),
            Err(_) => ("=?".to_string(), COLOR_DANGER),
        };
        let box_w = field_w.max(66.0);
        egui::Frame::new()
            .fill(Color32::WHITE)
            .stroke(Stroke::new(1.0, Color32::from_rgb(203, 213, 225)))
            .corner_radius(3)
            .inner_margin(Margin::symmetric(5, 2))
            .show(ui, |ui| {
                ui.set_min_width(box_w);
                ui.set_max_width(box_w);
                ui.set_min_height(19.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let eval_gal =
                        ui.painter()
                            .layout_no_wrap(eval_txt.clone(), bold_font(10.0), eval_col);
                    let eval_w = (eval_gal.size().x + 4.0).min(box_w * 0.48);
                    let inp_w = (box_w - eval_w - 6.0).max(26.0);
                    let te_resp = ui.add_sized(
                        [inp_w, 18.0],
                        egui::TextEdit::singleline(buf)
                            .frame(egui::Frame::NONE)
                            .margin(Margin::symmetric(0, 1))
                            .align(egui::Align2::CENTER_CENTER)
                            .font(FontId::monospace(11.5))
                            .desired_width(inp_w),
                    );
                    if te_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        enter_pressed = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(bold_text(&eval_txt, 10.0).color(eval_col))
                                .selectable(false),
                        );
                    });
                });
            });
    });
    enter_pressed
}

fn draw_fxy_col_card(
    ui: &mut egui::Ui,
    accent: Color32,
    title: &str,
    min_w: f32,
    add_fields: impl FnOnce(&mut egui::Ui) -> bool,
) -> bool {
    let mut submitted = false;
    let resp = egui::Frame::new()
        .fill(Color32::from_rgb(248, 250, 252))
        .stroke(Stroke::new(1.0, Color32::from_rgb(226, 232, 240)))
        .corner_radius(4)
        .inner_margin(Margin {
            left: 8,
            right: 6,
            top: 4,
            bottom: 4,
        })
        .show(ui, |ui| {
            ui.set_min_width(min_w);
            ui.label(bold_text(title, 10.0).color(Color32::from_rgb(71, 85, 105)));
            ui.add_space(2.0);
            submitted = add_fields(ui);
        })
        .response;
    let accent_rect = Rect::from_min_max(
        Pos2::new(resp.rect.min.x, resp.rect.min.y + 1.0),
        Pos2::new(resp.rect.min.x + 2.5, resp.rect.max.y - 1.0),
    );
    ui.painter().rect_filled(accent_rect, 1.0, accent);
    submitted
}

fn draw_floating_formula_bar(ctx: &egui::Context, st: &mut StudioState, canvas_rect: Rect) {
    if !st.formula_bar.open {
        return;
    }
    let Some(shape_type) = st
        .working
        .shapes
        .iter()
        .find(|s| s.id == st.formula_bar.shape_id)
        .map(|s| s.shape_type.clone())
    else {
        st.formula_bar.open = false;
        return;
    };

    let vars = st.variables_map();
    let max_bar_w = (canvas_rect.width() - RULER_LEFT - 14.0).max(260.0);
    let badge_text = match shape_type.as_str() {
        "line" => "LINE",
        "arc" => "CUNG",
        "rect" => "HÌNH CN",
        "circle" => "TRÒN",
        "point" => "ĐIỂM",
        _ => return,
    };

    let (num_fields, overhead) = match shape_type.as_str() {
        "point" => (2usize, 185.0_f32),
        "circle" => (3usize, 220.0_f32),
        "arc" => (5usize, 265.0_f32),
        _ => (4usize, 230.0_f32),
    };
    let field_w = (((max_bar_w - overhead) / (num_fields as f32)) - 20.0).clamp(72.0, 124.0);
    let col_pair_w = field_w * 2.0 + 44.0;
    let col_single_w = field_w + 22.0;

    let mut do_apply = false;
    let mut do_close = false;

    egui::Area::new(egui::Id::unique("mn_floating_formula_bar"))
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::new(
            canvas_rect.min.x + RULER_LEFT + 6.0,
            canvas_rect.min.y + RULER_TOP + 6.0,
        ))
        .show(ctx, |ui| {
            ui.set_max_width(max_bar_w);
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 250))
                .stroke(Stroke::new(1.0, COLOR_PRIMARY_BORDER))
                .corner_radius(6)
                .shadow(egui::Shadow {
                    offset: [0, 2],
                    blur: 8,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(15, 23, 42, 22),
                })
                .inner_margin(Margin::symmetric(7, 5))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);

                        egui::Frame::new()
                            .fill(COLOR_PRIMARY_SOFT)
                            .corner_radius(3)
                            .inner_margin(Margin::symmetric(6, 3))
                            .show(ui, |ui| {
                                ui.label(
                                    bold_text(badge_text, 10.5).color(COLOR_PRIMARY_DARK),
                                );
                            });

                        let blue_accent = Color32::from_rgb(37, 99, 235);
                        let teal_accent = Color32::from_rgb(13, 148, 136);
                        let purple_accent = Color32::from_rgb(124, 58, 237);

                        match shape_type.as_str() {
                            "line" | "arc" => {
                                let t1 = if st.formula_bar.is_horiz {
                                    "Điểm Trái (X, Y)"
                                } else {
                                    "Điểm Dưới (X, Y)"
                                };
                                let t2 = if st.formula_bar.is_horiz {
                                    "Điểm Phải (X, Y)"
                                } else {
                                    "Điểm Trên (X, Y)"
                                };
                                do_apply |=
                                    draw_fxy_col_card(ui, blue_accent, t1, col_pair_w, |ui| {
                                        let mut enter = false;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            enter |= draw_fxy_field(
                                                ui,
                                                "X",
                                                &mut st.formula_bar.f_x1,
                                                field_w,
                                                &vars,
                                            );
                                            enter |= draw_fxy_field(
                                                ui,
                                                "Y",
                                                &mut st.formula_bar.f_y1,
                                                field_w,
                                                &vars,
                                            );
                                        });
                                        enter
                                    });
                                do_apply |=
                                    draw_fxy_col_card(ui, teal_accent, t2, col_pair_w, |ui| {
                                        let mut enter = false;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            enter |= draw_fxy_field(
                                                ui,
                                                "X",
                                                &mut st.formula_bar.f_x2,
                                                field_w,
                                                &vars,
                                            );
                                            enter |= draw_fxy_field(
                                                ui,
                                                "Y",
                                                &mut st.formula_bar.f_y2,
                                                field_w,
                                                &vars,
                                            );
                                        });
                                        enter
                                    });
                                if shape_type == "arc" {
                                    do_apply |= draw_fxy_col_card(
                                        ui,
                                        purple_accent,
                                        "Độ võng",
                                        col_single_w.min(115.0),
                                        |ui| {
                                            draw_fxy_field(
                                                ui,
                                                "V",
                                                &mut st.formula_bar.f_bulge,
                                                (field_w * 0.92).max(66.0),
                                                &vars,
                                            )
                                        },
                                    );
                                }
                            }
                            "rect" => {
                                do_apply |= draw_fxy_col_card(
                                    ui,
                                    blue_accent,
                                    "Gốc Trái-Dưới (X, Y)",
                                    col_pair_w,
                                    |ui| {
                                        let mut enter = false;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            enter |= draw_fxy_field(
                                                ui,
                                                "X",
                                                &mut st.formula_bar.f_x1,
                                                field_w,
                                                &vars,
                                            );
                                            enter |= draw_fxy_field(
                                                ui,
                                                "Y",
                                                &mut st.formula_bar.f_y1,
                                                field_w,
                                                &vars,
                                            );
                                        });
                                        enter
                                    },
                                );
                                do_apply |= draw_fxy_col_card(
                                    ui,
                                    teal_accent,
                                    "Kích thước (Rộng, Cao)",
                                    col_pair_w,
                                    |ui| {
                                        let mut enter = false;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            enter |= draw_fxy_field(
                                                ui,
                                                "W",
                                                &mut st.formula_bar.f_x2,
                                                field_w,
                                                &vars,
                                            );
                                            enter |= draw_fxy_field(
                                                ui,
                                                "H",
                                                &mut st.formula_bar.f_y2,
                                                field_w,
                                                &vars,
                                            );
                                        });
                                        enter
                                    },
                                );
                            }
                            "circle" => {
                                do_apply |= draw_fxy_col_card(
                                    ui,
                                    blue_accent,
                                    "Tâm (X, Y)",
                                    col_pair_w,
                                    |ui| {
                                        let mut enter = false;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            enter |= draw_fxy_field(
                                                ui,
                                                "X",
                                                &mut st.formula_bar.f_x1,
                                                field_w,
                                                &vars,
                                            );
                                            enter |= draw_fxy_field(
                                                ui,
                                                "Y",
                                                &mut st.formula_bar.f_y1,
                                                field_w,
                                                &vars,
                                            );
                                        });
                                        enter
                                    },
                                );
                                do_apply |= draw_fxy_col_card(
                                    ui,
                                    teal_accent,
                                    "Bán kính",
                                    col_single_w,
                                    |ui| {
                                        draw_fxy_field(
                                            ui,
                                            "R",
                                            &mut st.formula_bar.f_x2,
                                            field_w,
                                            &vars,
                                        )
                                    },
                                );
                            }
                            "point" => {
                                do_apply |= draw_fxy_col_card(
                                    ui,
                                    blue_accent,
                                    "Tọa độ Điểm (X, Y)",
                                    col_pair_w,
                                    |ui| {
                                        let mut enter = false;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            enter |= draw_fxy_field(
                                                ui,
                                                "X",
                                                &mut st.formula_bar.f_x1,
                                                field_w,
                                                &vars,
                                            );
                                            enter |= draw_fxy_field(
                                                ui,
                                                "Y",
                                                &mut st.formula_bar.f_y1,
                                                field_w,
                                                &vars,
                                            );
                                        });
                                        enter
                                    },
                                );
                            }
                            _ => {}
                        }

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let apply_btn =
                                egui::Button::new(bold_text("Áp dụng", 11.0).color(Color32::WHITE))
                                    .fill(COLOR_PRIMARY)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(3))
                                    .min_size(egui::vec2(0.0, 24.0));
                            if ui.add(apply_btn).clicked() {
                                do_apply = true;
                            }
                            if ui
                                .add(
                                    mn_secondary_button("×", 11.5).min_size(egui::vec2(22.0, 24.0)),
                                )
                                .clicked()
                            {
                                do_close = true;
                            }
                        });
                    });
                });
        });

    if do_apply {
        st.apply_formula_bar();
    } else if do_close {
        st.formula_bar.open = false;
    }
}

pub fn draw_cad_toolbar(ui: &mut egui::Ui, st: &mut StudioState) {
    handle_shortcuts(ui.ctx(), st);

    let panel_w = ui.available_width();
    let tb_inner_w = (panel_w - 14.0).max(180.0);

    // 1. .cad-toolbar (white full-width strip + bottom divider)
    let tb_resp = egui::Frame::new()
        .fill(COLOR_PANEL)
        .inner_margin(Margin::symmetric(7, 5))
        .show(ui, |ui| {
            ui.set_min_width(tb_inner_w);
            ui.set_max_width(tb_inner_w);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3.0, 4.0);
                let tools = [
                    (ToolMode::Select, "Space", "Select (Space)"),
                    (ToolMode::Line, "L", "Vẽ Line (L)"),
                    (ToolMode::Rect, "R", "Vẽ Hình Chữ Nhật (R)"),
                    (ToolMode::Circle, "C", "Vẽ Hình Tròn (C)"),
                    (ToolMode::Arc, "A", "Vẽ Cung Tròn (A)"),
                    (ToolMode::Point, "P", "Điểm Tham Chiếu (P)"),
                    (ToolMode::Move, "M", "Di chuyển / Ctrl+Click Copy (M)"),
                    (ToolMode::Tape, "T", "Thước đo & Đường gióng (T)"),
                    (ToolMode::Offset, "F", "Offset nét đã chọn (F)"),
                ];
                for (t, badge, tip) in tools {
                    if draw_cad_tool_btn(ui, st.tool == t, badge, t, tip).clicked() {
                        st.tool = t;
                        st.draw_stage = DrawStage::Idle;
                    }
                }
                ui.add_space(4.0);
                if draw_mini_btn(
                    ui,
                    false,
                    false,
                    "⇄ Đảo mặt",
                    "Đảo mặt hoa văn sang Cạnh Khóa (lật ngang X)",
                )
                .clicked()
                {
                    st.flip_pattern_x();
                }
                if draw_tag_toggle_btn(ui, st.show_tags).clicked() {
                    st.show_tags = !st.show_tags;
                }
                if draw_mini_btn(
                    ui,
                    st.snap_enabled,
                    false,
                    "Snap",
                    "Bật/Tắt bắt điểm (Snap)",
                )
                .clicked()
                {
                    st.snap_enabled = !st.snap_enabled;
                }
                if draw_mini_btn(ui, false, false, "↶", "Hoàn tác (Ctrl+Z)").clicked() {
                    st.undo();
                }
                if draw_mini_btn(ui, false, false, "↷", "Làm lại (Ctrl+Y)").clicked() {
                    st.redo();
                }
                if draw_mini_btn(ui, false, false, "Xóa thước", "Xóa tất cả đường gióng").clicked()
                {
                    st.push_undo();
                    st.working.guides.clear();
                }
                if draw_mini_btn(ui, false, false, "Fit", "Thu phóng vừa khung (Z)").clicked() {
                    st.fit_requested = true;
                }
                if draw_mini_btn(
                    ui,
                    false,
                    !st.selected_ids.is_empty(),
                    "Xóa",
                    "Xóa đối tượng đang chọn (Delete)",
                )
                .clicked()
                {
                    st.delete_selected();
                }

                if st.tool == ToolMode::Offset {
                    ui.add_space(4.0);
                    ui.label(bold_text("Offset:", 11.0).color(COLOR_INK));
                    ui.add(
                        egui::TextEdit::singleline(&mut st.offset_mm_text)
                            .align(egui::Align2::CENTER_CENTER)
                            .font(FontId::monospace(11.5))
                            .desired_width(48.0),
                    );
                    if ui
                        .add(mn_secondary_button("Áp dụng", 11.0).min_size(egui::vec2(0.0, 26.0)))
                        .clicked()
                        && let Ok(mm) = st.offset_mm_text.trim().replace(',', ".").parse::<f64>()
                    {
                        st.offset_selected(mm);
                    }
                }
            });
        })
        .response;
    ui.painter().hline(
        tb_resp.rect.x_range(),
        tb_resp.rect.bottom(),
        Stroke::new(1.0, COLOR_LINE),
    );
}

pub fn draw_cad_canvas_and_vcb(ui: &mut egui::Ui, st: &mut StudioState) {
    let group_info = compute_assigned_contour_groups(&st.working.shapes, &st.working.jobs);
    let panel_w = ui.available_width();

    // 2. Main 2D Canvas region (reserve ~224px below for VCB statusbar + composite cross-section)
    let avail = ui.available_size();
    let canvas_h = (avail.y - 224.0).max(180.0);
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(avail.x.max(200.0), canvas_h),
        Sense::click_and_drag(),
    );

    if st.fit_requested {
        fit_view(st, rect);
    }

    // Zoom with wheel around cursor (smooth, proportional, non-aggressive)
    if resp.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.1
            && let Some(pointer) = resp.hover_pos()
        {
            let before = screen_to_world(rect, st.view_pan_x, st.view_pan_y, st.view_zoom, pointer);
            let factor = (scroll * 0.0014_f32).exp().clamp(0.92, 1.09);
            st.view_zoom = (st.view_zoom * factor).clamp(0.05, 8.0);
            let after_sp = world_to_screen(
                rect,
                st.view_pan_x,
                st.view_pan_y,
                st.view_zoom,
                before[0],
                before[1],
            );
            st.view_pan_x += pointer.x - after_sp.x;
            st.view_pan_y += pointer.y - after_sp.y;
        }
    }

    // Middle or Right mouse pan
    if resp.dragged_by(egui::PointerButton::Middle)
        || resp.dragged_by(egui::PointerButton::Secondary)
    {
        let d = resp.drag_delta();
        st.view_pan_x += d.x;
        st.view_pan_y += d.y;
    }

    // Hover & Snap tracking
    if let Some(pos) = resp.hover_pos() {
        let raw_w = screen_to_world(rect, st.view_pan_x, st.view_pan_y, st.view_zoom, pos);
        let (snapped, snap_info) = find_snap(st, raw_w);
        st.cursor_world = snapped;
        st.last_snap = snap_info;
    }

    // Left-button interactions
    let shift_held = ui.input(|i| i.modifiers.shift);
    let ctrl_held = ui.input(|i| i.modifiers.ctrl);

    if resp.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let raw_w = screen_to_world(rect, st.view_pan_x, st.view_pan_y, st.view_zoom, pos);
        if st.tool == ToolMode::Select {
            let drag_vertex = hit_test_vertex(st, raw_w[0], raw_w[1]).filter(|(sid, _)| {
                let in_multi_group = group_info
                    .by_shape_id
                    .get(sid)
                    .is_some_and(|&idx| group_info.groups[idx].shape_ids.len() >= 2);
                let drilled_single = st.selected_ids.len() == 1 && st.selected_ids[0] == *sid;
                !in_multi_group || drilled_single
            });
            if let Some((sid, pt_idx)) = drag_vertex {
                st.push_undo();
                st.selected_ids = vec![sid.clone()];
                st.draw_stage = DrawStage::DragVertex {
                    shape_id: sid,
                    pt_idx,
                };
            } else {
                st.draw_stage = DrawStage::Marquee {
                    start: pos,
                    cur: pos,
                };
            }
        }
    }

    if resp.dragged_by(egui::PointerButton::Primary)
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let raw_w = screen_to_world(rect, st.view_pan_x, st.view_pan_y, st.view_zoom, pos);
        let (snapped, _) = find_snap(st, raw_w);
        match &mut st.draw_stage {
            DrawStage::Marquee { cur, .. } => *cur = pos,
            DrawStage::DragVertex { shape_id, pt_idx } => {
                let sid = shape_id.clone();
                let pidx = *pt_idx;
                if let Some(s) = st.working.shapes.iter_mut().find(|sh| sh.id == sid) {
                    s.formula = None;
                    if s.shape_type == "point" {
                        s.x = Some(snapped[0]);
                        s.y = Some(snapped[1]);
                    } else if pidx == 1 {
                        s.x1 = Some(snapped[0]);
                        s.y1 = Some(snapped[1]);
                    } else if pidx == 2 {
                        s.x2 = Some(snapped[0]);
                        s.y2 = Some(snapped[1]);
                    }
                }
            }
            _ => {}
        }
    }

    if resp.drag_stopped_by(egui::PointerButton::Primary) {
        if let DrawStage::Marquee { start, cur } = st.draw_stage.clone() {
            if (cur - start).length() > 4.0 {
                apply_marquee_selection(st, rect, start, cur, shift_held);
            }
            st.draw_stage = DrawStage::Idle;
        } else if matches!(st.draw_stage, DrawStage::DragVertex { .. }) {
            st.sync_formula_bar();
            st.draw_stage = DrawStage::Idle;
        }
    }

    // Check double-click BEFORE single-click (egui sets both flags on click #2)
    if resp.double_clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = resp.interact_pointer_pos()
        && st.tool == ToolMode::Select
    {
        let raw_w = screen_to_world(rect, st.view_pan_x, st.view_pan_y, st.view_zoom, pos);
        if let Some(hit_id) = hit_test_shape(st, raw_w[0], raw_w[1]) {
            let in_multi_group = group_info
                .by_shape_id
                .get(&hit_id)
                .is_some_and(|&idx| group_info.groups[idx].shape_ids.len() >= 2);
            st.selected_ids = vec![hit_id];
            st.sync_formula_bar();
            if in_multi_group {
                st.notify("Đang chọn lẻ 1 nét trong nhóm để chỉnh sửa.", false);
            }
        }
    } else if resp.clicked_by(egui::PointerButton::Primary)
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let raw_w = screen_to_world(rect, st.view_pan_x, st.view_pan_y, st.view_zoom, pos);
        let (pt, _) = find_snap(st, raw_w);
        match st.tool {
            ToolMode::Select => {
                if let Some(hit_id) = hit_test_shape(st, raw_w[0], raw_w[1]) {
                    let grp_ids = st.get_group_shape_ids_for_shape(&hit_id, &group_info);
                    if shift_held {
                        let all_selected = grp_ids.iter().all(|id| st.selected_ids.contains(id));
                        if all_selected {
                            st.selected_ids.retain(|id| !grp_ids.contains(id));
                        } else {
                            for id in grp_ids {
                                if !st.selected_ids.contains(&id) {
                                    st.selected_ids.push(id);
                                }
                            }
                        }
                    } else {
                        st.selected_ids = grp_ids;
                    }
                } else if !shift_held {
                    st.selected_ids.clear();
                }
                st.sync_formula_bar();
            }
            ToolMode::Line => match st.draw_stage.clone() {
                DrawStage::LineStart(p1) => {
                    if (pt[0] - p1[0]).hypot(pt[1] - p1[1]) >= 0.5 {
                        st.add_drawn_shape(Shape {
                            shape_type: "line".into(),
                            x1: Some(p1[0]),
                            y1: Some(p1[1]),
                            x2: Some(pt[0]),
                            y2: Some(pt[1]),
                            ..Default::default()
                        });
                    }
                    st.draw_stage = DrawStage::Idle;
                }
                _ => st.draw_stage = DrawStage::LineStart(pt),
            },
            ToolMode::Rect => match st.draw_stage.clone() {
                DrawStage::RectStart(p1) => {
                    let rx = p1[0].min(pt[0]);
                    let ry = p1[1].min(pt[1]);
                    let rw = (pt[0] - p1[0]).abs();
                    let rh = (pt[1] - p1[1]).abs();
                    if rw >= 1.0 && rh >= 1.0 {
                        st.add_drawn_shape(Shape {
                            shape_type: "rect".into(),
                            x: Some(round1(rx)),
                            y: Some(round1(ry)),
                            w: Some(round1(rw)),
                            h: Some(round1(rh)),
                            ..Default::default()
                        });
                    }
                    st.draw_stage = DrawStage::Idle;
                }
                _ => st.draw_stage = DrawStage::RectStart(pt),
            },
            ToolMode::Circle => match st.draw_stage.clone() {
                DrawStage::CircleCenter(c) => {
                    let r = round1((pt[0] - c[0]).hypot(pt[1] - c[1]));
                    if r >= 0.5 {
                        st.add_drawn_shape(Shape {
                            shape_type: "circle".into(),
                            cx: Some(c[0]),
                            cy: Some(c[1]),
                            r: Some(r),
                            ..Default::default()
                        });
                    }
                    st.draw_stage = DrawStage::Idle;
                }
                _ => st.draw_stage = DrawStage::CircleCenter(pt),
            },
            ToolMode::Arc => match st.draw_stage.clone() {
                DrawStage::ArcStart(p1) => {
                    if (pt[0] - p1[0]).hypot(pt[1] - p1[1]) >= 0.5 {
                        st.draw_stage = DrawStage::ArcEnd(p1, pt);
                    }
                }
                DrawStage::ArcEnd(p1, p2) => {
                    st.add_arc_from_3_pts(p1, p2, pt);
                    st.draw_stage = DrawStage::Idle;
                }
                _ => st.draw_stage = DrawStage::ArcStart(pt),
            },
            ToolMode::Point => {
                st.add_drawn_shape(Shape {
                    shape_type: "point".into(),
                    x: Some(pt[0]),
                    y: Some(pt[1]),
                    ..Default::default()
                });
            }
            ToolMode::Move => match st.draw_stage.clone() {
                DrawStage::MoveBase { base, copy } => {
                    let dx = pt[0] - base[0];
                    let dy = pt[1] - base[1];
                    if dx.hypot(dy) > 0.05 && !st.selected_ids.is_empty() {
                        st.push_undo();
                        let sel: HashSet<String> = st.selected_ids.iter().cloned().collect();
                        if copy {
                            let clones: Vec<Shape> = st
                                .working
                                .shapes
                                .iter()
                                .filter(|s| sel.contains(&s.id))
                                .cloned()
                                .collect();
                            let mut new_ids = Vec::new();
                            for mut cl in clones {
                                translate_shape(&mut cl, dx, dy);
                                cl.id = st.next_id("cp");
                                new_ids.push(cl.id.clone());
                                st.working.shapes.push(cl);
                            }
                            st.selected_ids = new_ids;
                        } else {
                            for s in &mut st.working.shapes {
                                if sel.contains(&s.id) {
                                    translate_shape(s, dx, dy);
                                }
                            }
                        }
                        st.sync_formula_bar();
                    }
                    st.draw_stage = DrawStage::Idle;
                }
                _ => {
                    if st.selected_ids.is_empty()
                        && let Some(hit_id) = hit_test_shape(st, raw_w[0], raw_w[1])
                    {
                        st.selected_ids = st.get_group_shape_ids_for_shape(&hit_id, &group_info);
                    }
                    if !st.selected_ids.is_empty() {
                        st.draw_stage = DrawStage::MoveBase {
                            base: pt,
                            copy: ctrl_held,
                        };
                    }
                }
            },
            ToolMode::Tape => match st.draw_stage.clone() {
                DrawStage::TapeStart(p1) => {
                    let gid = st.next_id("g");
                    st.push_undo();
                    st.working.guides.push(Guide {
                        id: gid,
                        kind: "measure".into(),
                        name: format!("Đo {:.1}mm", (pt[0] - p1[0]).hypot(pt[1] - p1[1])),
                        x1: Some(p1[0]),
                        y1: Some(p1[1]),
                        x2: Some(pt[0]),
                        y2: Some(pt[1]),
                        ..Default::default()
                    });
                    st.draw_stage = DrawStage::Idle;
                }
                _ => st.draw_stage = DrawStage::TapeStart(pt),
            },
            ToolMode::Offset => {
                if let Some(hit_id) = hit_test_shape(st, raw_w[0], raw_w[1]) {
                    st.selected_ids = vec![hit_id];
                }
                if let Ok(mm) = st.offset_mm_text.trim().replace(',', ".").parse::<f64>() {
                    st.offset_selected(mm);
                }
            }
        }
    }

    // ==================== PAINT CANVAS ====================
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, COLOR_CANVAS_BG);

    let px = st.view_pan_x;
    let py = st.view_pan_y;
    let zm = st.view_zoom;
    let w = st.working.params.width.max(1.0);
    let h = st.working.params.height.max(1.0);
    let dk = st.working.params.frame_width.max(0.0);
    let tg = st.working.params.tech_gap.max(0.0);
    let fg = st.working.params.floor_gap.max(0.0);
    let hg = st.working.params.hinge_gap.max(0.0);
    let lg = st.working.params.lock_gap.max(0.0);

    // Outer rough-opening dashed box when dk > 0 or tg > 0 (Value = 0 hides frame)
    if dk > 0.0 || tg > 0.0 {
        let min_x = -(lg + dk + tg);
        let max_x = w + hg + dk + tg;
        let min_y = -fg;
        let max_y = h + dk + tg;
        let tl = world_to_screen(rect, px, py, zm, min_x, max_y);
        let tr = world_to_screen(rect, px, py, zm, max_x, max_y);
        let br = world_to_screen(rect, px, py, zm, max_x, min_y);
        let bl = world_to_screen(rect, px, py, zm, min_x, min_y);
        let frame_stroke = Stroke::new(1.0, COLOR_LINE_DARK);
        draw_dashed_line(&painter, tl, tr, frame_stroke, 4.0, 3.0);
        draw_dashed_line(&painter, tr, br, frame_stroke, 4.0, 3.0);
        draw_dashed_line(&painter, br, bl, frame_stroke, 4.0, 3.0);
        draw_dashed_line(&painter, bl, tl, frame_stroke, 4.0, 3.0);
    }

    // Leaf clearance dashed box when lock/hinge/floor gaps > 0 (Value = 0 hides box)
    if lg > 0.0 || hg > 0.0 || fg > 0.0 {
        let tl = world_to_screen(rect, px, py, zm, -lg, h);
        let tr = world_to_screen(rect, px, py, zm, w + hg, h);
        let br = world_to_screen(rect, px, py, zm, w + hg, -fg);
        let bl = world_to_screen(rect, px, py, zm, -lg, -fg);
        let gap_stroke = Stroke::new(1.0, Color32::from_rgb(203, 213, 225));
        draw_dashed_line(&painter, tl, tr, gap_stroke, 2.0, 2.0);
        draw_dashed_line(&painter, tr, br, gap_stroke, 2.0, 2.0);
        draw_dashed_line(&painter, br, bl, gap_stroke, 2.0, 2.0);
        draw_dashed_line(&painter, bl, tl, gap_stroke, 2.0, 2.0);
    }

    // Door leaf rectangle
    let leaf_bl = world_to_screen(rect, px, py, zm, 0.0, 0.0);
    let leaf_tr = world_to_screen(rect, px, py, zm, w, h);
    let leaf_rect = Rect::from_two_pos(leaf_bl, leaf_tr);
    painter.rect_filled(leaf_rect, 0.0, COLOR_PANEL);
    painter.rect_stroke(
        leaf_rect,
        0.0,
        Stroke::new(1.8, Color32::from_rgb(15, 23, 42)),
        egui::StrokeKind::Inside,
    );

    // Lock edge marker outside left edge with rotated vertical "CẠNH KHÓA" (door_studio.js lines 1210-1229)
    if !st.working.params.mark_lock_edge_disabled() {
        let lock_ref_x = -(lg + dk + tg);
        let lock_top = world_to_screen(rect, px, py, zm, lock_ref_x, h * 0.82);
        let lock_bot = world_to_screen(rect, px, py, zm, lock_ref_x, h * 0.18);
        let lock_x = (lock_top.x - 14.0).round();
        let p_top = Pos2::new(lock_x, lock_top.y);
        let p_bot = Pos2::new(lock_x, lock_bot.y);
        painter.line_segment([p_top, p_bot], Stroke::new(4.0, COLOR_DANGER));
        painter.circle_filled(p_top, 2.0, COLOR_DANGER);
        painter.circle_filled(p_bot, 2.0, COLOR_DANGER);
        draw_vertical_text(
            &painter,
            (lock_top.y + lock_bot.y) * 0.5,
            lock_x - 5.0,
            "CẠNH KHÓA",
            bold_font(10.0),
            COLOR_DANGER,
        );
    }

    // Guides (visible when show_all_guides OR highlighted on hover)
    for g in &st.working.guides {
        let is_hl = st.highlighted_guide_id.as_deref() == Some(g.id.as_str());
        if g.hidden || (!st.show_all_guides && !is_hl) {
            continue;
        }
        let dash = if is_hl { 7.0 } else { 5.0 };
        let gap_px = if is_hl { 3.0 } else { 4.0 };
        let lw = if is_hl { 2.2 } else { 1.15 };
        match g.kind.as_str() {
            "vline" => {
                if let Some(gx) = g.pos {
                    let col = if is_hl {
                        COLOR_SELECTED
                    } else {
                        Color32::from_rgba_unmultiplied(22, 163, 74, 184)
                    };
                    let sp = world_to_screen(rect, px, py, zm, gx, 0.0);
                    draw_dashed_line(
                        &painter,
                        Pos2::new(sp.x, rect.min.y + RULER_TOP),
                        Pos2::new(sp.x, rect.max.y),
                        Stroke::new(lw, col),
                        dash,
                        gap_px,
                    );
                    if is_hl {
                        let txt = format!("{} = {}", g.name, round1(gx));
                        let bcol = Color32::from_rgb(21, 128, 61);
                        let gal = painter.layout_no_wrap(txt, bold_font(10.0), bcol);
                        let pos =
                            Pos2::new(sp.x, (rect.min.y + RULER_TOP + 22.0).min(rect.max.y - 20.0));
                        let br = Rect::from_center_size(pos, gal.size() + egui::vec2(10.0, 4.0));
                        painter.rect_filled(
                            br,
                            2.0,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 235),
                        );
                        painter.rect_stroke(
                            br,
                            2.0,
                            Stroke::new(1.0, bcol),
                            egui::StrokeKind::Inside,
                        );
                        painter.galley(br.min + egui::vec2(5.0, 2.0), gal, bcol);
                    }
                }
            }
            "hline" => {
                if let Some(gy) = g.pos {
                    let col = if is_hl {
                        COLOR_SELECTED
                    } else {
                        Color32::from_rgba_unmultiplied(220, 38, 38, 184)
                    };
                    let sp = world_to_screen(rect, px, py, zm, 0.0, gy);
                    draw_dashed_line(
                        &painter,
                        Pos2::new(rect.min.x + RULER_LEFT, sp.y),
                        Pos2::new(rect.max.x, sp.y),
                        Stroke::new(lw, col),
                        dash,
                        gap_px,
                    );
                    if is_hl {
                        let txt = format!("{} = {}", g.name, round1(gy));
                        let bcol = Color32::from_rgb(185, 28, 28);
                        let gal = painter.layout_no_wrap(txt, bold_font(10.0), bcol);
                        let pos = Pos2::new(
                            (rect.min.x + RULER_LEFT + 68.0).min(rect.max.x - 60.0),
                            sp.y - 12.0,
                        );
                        let br = Rect::from_center_size(pos, gal.size() + egui::vec2(10.0, 4.0));
                        painter.rect_filled(
                            br,
                            2.0,
                            Color32::from_rgba_unmultiplied(255, 255, 255, 235),
                        );
                        painter.rect_stroke(
                            br,
                            2.0,
                            Stroke::new(1.0, bcol),
                            egui::StrokeKind::Inside,
                        );
                        painter.galley(br.min + egui::vec2(5.0, 2.0), gal, bcol);
                    }
                }
            }
            "measure" => {
                let col = if is_hl {
                    COLOR_SELECTED
                } else {
                    Color32::from_rgb(2, 132, 199)
                };
                let a = world_to_screen(rect, px, py, zm, g.x1.unwrap_or(0.0), g.y1.unwrap_or(0.0));
                let b = world_to_screen(rect, px, py, zm, g.x2.unwrap_or(0.0), g.y2.unwrap_or(0.0));
                draw_dashed_line(&painter, a, b, Stroke::new(lw, col), dash, gap_px);
                let mid = Pos2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
                let dist = (g.x2.unwrap_or(0.0) - g.x1.unwrap_or(0.0))
                    .hypot(g.y2.unwrap_or(0.0) - g.y1.unwrap_or(0.0));
                painter.text(
                    mid,
                    Align2::CENTER_BOTTOM,
                    format!("{:.1} mm", dist),
                    bold_font(10.0),
                    col,
                );
            }
            _ => {}
        }
    }

    // Shapes
    let sel_set: HashSet<&str> = st.selected_ids.iter().map(String::as_str).collect();
    let single_selected = st.selected_ids.len() == 1;
    for s in &st.working.shapes {
        if !st.is_shape_visible(s) {
            continue;
        }
        let is_sel = sel_set.contains(s.id.as_str());
        let is_hl = st.highlighted_shape_id.as_deref() == Some(s.id.as_str());
        let job_col = job_color(s.job.as_deref());
        let base_col = if is_sel {
            COLOR_SELECTED
        } else if is_hl {
            Color32::from_rgb(6, 182, 212)
        } else if s.job.is_some() {
            job_col
        } else {
            Color32::from_rgb(31, 41, 55)
        };
        let lw = if is_sel || is_hl { 2.8 } else { 1.7 };
        let stroke = Stroke::new(lw, base_col);

        match s.shape_type.as_str() {
            "line" => {
                let p1 =
                    world_to_screen(rect, px, py, zm, s.x1.unwrap_or(0.0), s.y1.unwrap_or(0.0));
                let p2 =
                    world_to_screen(rect, px, py, zm, s.x2.unwrap_or(0.0), s.y2.unwrap_or(0.0));
                painter.line_segment([p1, p2], stroke);
                if is_sel && single_selected {
                    painter.circle_filled(p1, 4.0, COLOR_SELECTED);
                    painter.circle_filled(p2, 4.0, COLOR_SELECTED);
                }
            }
            "rect" => {
                let rx = s.x.unwrap_or(0.0);
                let ry = s.y.unwrap_or(0.0);
                let rw = s.w.unwrap_or(0.0);
                let rh = s.h.unwrap_or(0.0);
                let bl = world_to_screen(rect, px, py, zm, rx, ry);
                let tr = world_to_screen(rect, px, py, zm, rx + rw, ry + rh);
                let r_scr = Rect::from_two_pos(bl, tr);
                if s.job.as_deref() == Some("pocket") {
                    painter.rect_filled(
                        r_scr,
                        0.0,
                        Color32::from_rgba_unmultiplied(147, 51, 234, 24),
                    );
                }
                painter.rect_stroke(r_scr, 0.0, stroke, egui::StrokeKind::Inside);
            }
            "circle" => {
                let sc =
                    world_to_screen(rect, px, py, zm, s.cx.unwrap_or(0.0), s.cy.unwrap_or(0.0));
                let sr = (s.r.unwrap_or(0.0) as f32) * zm;
                if s.job.as_deref() == Some("pocket") {
                    painter.circle_filled(
                        sc,
                        sr,
                        Color32::from_rgba_unmultiplied(147, 51, 234, 24),
                    );
                }
                painter.circle_stroke(sc, sr, stroke);
            }
            "arc" => {
                let pts = sample_arc_screen_points(rect, px, py, zm, s);
                if pts.len() >= 2 {
                    painter.add(egui::Shape::line(pts.clone(), stroke));
                }
                if is_sel
                    && single_selected
                    && let (Some(&first), Some(&last)) = (pts.first(), pts.last())
                {
                    painter.circle_filled(first, 4.0, COLOR_SELECTED);
                    painter.circle_filled(last, 4.0, COLOR_SELECTED);
                }
            }
            "point" => {
                let sp = world_to_screen(rect, px, py, zm, s.x.unwrap_or(0.0), s.y.unwrap_or(0.0));
                painter.circle_filled(sp, 3.5, base_col);
                painter.line_segment([sp - Vec2::new(6.0, 0.0), sp + Vec2::new(6.0, 0.0)], stroke);
                painter.line_segment([sp - Vec2::new(0.0, 6.0), sp + Vec2::new(0.0, 6.0)], stroke);
            }
            _ => {}
        }
    }

    // Contour group dashed bounding box (for selected multi-shape group) + 1 CNC tag badge per group
    let paint_groups = compute_assigned_contour_groups(&st.working.shapes, &st.working.jobs);
    let shape_map: HashMap<&str, &Shape> = st
        .working
        .shapes
        .iter()
        .map(|s| (s.id.as_str(), s))
        .collect();
    for grp in &paint_groups.groups {
        let vis: Vec<&Shape> = grp
            .shape_ids
            .iter()
            .filter_map(|sid| shape_map.get(sid.as_str()).copied())
            .filter(|s| st.is_shape_visible(s))
            .collect();
        if vis.is_empty() {
            continue;
        }
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for s in &vis {
            let b = shape_world_bounds(s);
            min_x = min_x.min(b[0]);
            min_y = min_y.min(b[1]);
            max_x = max_x.max(b[2]);
            max_y = max_y.max(b[3]);
        }
        let tl = world_to_screen(rect, px, py, zm, min_x, max_y);
        let br = world_to_screen(rect, px, py, zm, max_x, min_y);

        if vis.len() >= 2 && vis.iter().all(|s| sel_set.contains(s.id.as_str())) {
            let pad = 4.0_f32;
            let a = Pos2::new(tl.x - pad, tl.y - pad);
            let b = Pos2::new(br.x + pad, tl.y - pad);
            let c = Pos2::new(br.x + pad, br.y + pad);
            let d = Pos2::new(tl.x - pad, br.y + pad);
            let box_stroke = Stroke::new(1.4, Color32::from_rgba_unmultiplied(245, 158, 11, 217));
            draw_dashed_line(&painter, a, b, box_stroke, 5.0, 3.0);
            draw_dashed_line(&painter, b, c, box_stroke, 5.0, 3.0);
            draw_dashed_line(&painter, c, d, box_stroke, 5.0, 3.0);
            draw_dashed_line(&painter, d, a, box_stroke, 5.0, 3.0);
        }

        if st.show_tags {
            let text_col = job_color(Some(&grp.job));
            let galley = painter.layout_no_wrap(grp.layer_name.clone(), bold_font(10.0), text_col);
            let bw_scr = (br.x - tl.x).abs();
            let bh_scr = (br.y - tl.y).abs();
            let tx = (tl.x + br.x) * 0.5;
            let ty = if bw_scr >= 40.0 && bh_scr >= 48.0 {
                tl.y + 14.0
            } else {
                (tl.y + br.y) * 0.5
            };
            let box_rect =
                Rect::from_center_size(Pos2::new(tx, ty), galley.size() + egui::vec2(10.0, 4.0));
            painter.rect_filled(
                box_rect,
                2.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 235),
            );
            painter.rect_stroke(
                box_rect,
                2.0,
                Stroke::new(1.0, text_col),
                egui::StrokeKind::Inside,
            );
            painter.galley(box_rect.min + egui::vec2(5.0, 2.0), galley, text_col);
        }
    }

    // Draw T / P endpoint markers when a single line or arc is selected
    if st.selected_ids.len() == 1
        && let Some(sel) = st
            .working
            .shapes
            .iter()
            .find(|sh| sh.id == st.selected_ids[0])
        && (sel.shape_type == "line" || sel.shape_type == "arc")
    {
        let x1 = sel.x1.unwrap_or(0.0);
        let y1 = sel.y1.unwrap_or(0.0);
        let x2 = sel.x2.unwrap_or(0.0);
        let y2 = sel.y2.unwrap_or(0.0);
        let is_horiz = (x1 - x2).abs() >= 0.5;
        let swap = if is_horiz { x1 > x2 } else { y1 > y2 };
        for (ep_x, ep_y, is_first) in [(x1, y1, !swap), (x2, y2, swap)] {
            let sp = world_to_screen(rect, px, py, zm, ep_x, ep_y);
            let ep_col = if is_first {
                COLOR_PRIMARY
            } else {
                Color32::from_rgb(13, 148, 136)
            };
            painter.circle_filled(sp, 4.2, ep_col);
            painter.circle_stroke(sp, 4.2, Stroke::new(1.4, Color32::WHITE));
            painter.text(
                Pos2::new(sp.x, sp.y - 7.0),
                Align2::CENTER_BOTTOM,
                if is_first { "T" } else { "P" },
                bold_font(9.5),
                ep_col,
            );
        }
    }

    // Rubber band / Marquee overlay
    let cur_w = st.cursor_world;
    let cur_sp = world_to_screen(rect, px, py, zm, cur_w[0], cur_w[1]);
    match &st.draw_stage {
        DrawStage::LineStart(p1) => {
            let s1 = world_to_screen(rect, px, py, zm, p1[0], p1[1]);
            painter.line_segment([s1, cur_sp], Stroke::new(1.5, COLOR_DANGER));
            let len = (cur_w[0] - p1[0]).hypot(cur_w[1] - p1[1]);
            painter.text(
                Pos2::new((s1.x + cur_sp.x) * 0.5, (s1.y + cur_sp.y) * 0.5 - 8.0),
                Align2::CENTER_BOTTOM,
                format!("{len:.1} mm"),
                bold_font(11.0),
                COLOR_INK,
            );
        }
        DrawStage::TapeStart(p1) => {
            let s1 = world_to_screen(rect, px, py, zm, p1[0], p1[1]);
            draw_dashed_line(
                &painter,
                s1,
                cur_sp,
                Stroke::new(1.5, Color32::from_rgb(2, 132, 199)),
                5.0,
                4.0,
            );
            let len = (cur_w[0] - p1[0]).hypot(cur_w[1] - p1[1]);
            painter.text(
                Pos2::new((s1.x + cur_sp.x) * 0.5, (s1.y + cur_sp.y) * 0.5 - 8.0),
                Align2::CENTER_BOTTOM,
                format!("{len:.1} mm"),
                bold_font(11.0),
                COLOR_INK,
            );
        }
        DrawStage::RectStart(p1) => {
            let s1 = world_to_screen(rect, px, py, zm, p1[0], p1[1]);
            let r = Rect::from_two_pos(s1, cur_sp);
            painter.rect_stroke(
                r,
                0.0,
                Stroke::new(1.5, COLOR_DANGER),
                egui::StrokeKind::Inside,
            );
            painter.text(
                Pos2::new(r.center().x, r.min.y - 8.0),
                Align2::CENTER_BOTTOM,
                format!(
                    "{:.1} x {:.1} mm",
                    (cur_w[0] - p1[0]).abs(),
                    (cur_w[1] - p1[1]).abs()
                ),
                bold_font(11.0),
                COLOR_INK,
            );
        }
        DrawStage::CircleCenter(c) => {
            let sc = world_to_screen(rect, px, py, zm, c[0], c[1]);
            let r_mm = (cur_w[0] - c[0]).hypot(cur_w[1] - c[1]);
            let sr = (r_mm as f32) * zm;
            painter.circle_stroke(sc, sr, Stroke::new(1.5, COLOR_DANGER));
            painter.text(
                Pos2::new(sc.x, sc.y - sr - 8.0),
                Align2::CENTER_BOTTOM,
                format!("R = {r_mm:.1} mm"),
                bold_font(11.0),
                COLOR_INK,
            );
        }
        DrawStage::ArcStart(p1) => {
            let s1 = world_to_screen(rect, px, py, zm, p1[0], p1[1]);
            draw_dashed_line(
                &painter,
                s1,
                cur_sp,
                Stroke::new(1.5, COLOR_DANGER),
                4.0,
                3.0,
            );
        }
        DrawStage::ArcEnd(p1, p2) => {
            let b = calc_bulge_f64(p1[0], p1[1], p2[0], p2[1], cur_w[0], cur_w[1]);
            let preview_arc = Shape {
                shape_type: "arc".into(),
                x1: Some(p1[0]),
                y1: Some(p1[1]),
                x2: Some(p2[0]),
                y2: Some(p2[1]),
                bulge: Some(b),
                ..Default::default()
            };
            let pts = sample_arc_screen_points(rect, px, py, zm, &preview_arc);
            if pts.len() >= 2 {
                painter.add(egui::Shape::line(pts, Stroke::new(1.6, COLOR_DANGER)));
            }
            painter.text(
                cur_sp + egui::vec2(8.0, -8.0),
                Align2::LEFT_BOTTOM,
                format!("Võng = {b:.1} mm"),
                bold_font(11.0),
                COLOR_INK,
            );
        }
        DrawStage::Marquee { start, cur } => {
            let mrect = Rect::from_two_pos(*start, *cur);
            let is_win = cur.x >= start.x;
            let (fill, stroke) = if is_win {
                (
                    Color32::from_rgba_unmultiplied(37, 99, 235, 36),
                    Stroke::new(1.4, COLOR_PRIMARY),
                )
            } else {
                (
                    Color32::from_rgba_unmultiplied(22, 163, 74, 36),
                    Stroke::new(1.4, COLOR_GOOD),
                )
            };
            painter.rect_filled(mrect, 0.0, fill);
            painter.rect_stroke(mrect, 0.0, stroke, egui::StrokeKind::Inside);
        }
        _ => {}
    }

    // Snap reticle (#f59e0b dot + white border, matching door_studio.js lines 1400-1405)
    if let Some((spt, kind)) = st.last_snap {
        let sp = world_to_screen(rect, px, py, zm, spt[0], spt[1]);
        painter.circle_filled(sp, 4.5, COLOR_SELECTED);
        painter.circle_stroke(sp, 4.5, Stroke::new(1.4, Color32::WHITE));
        painter.text(
            sp + egui::vec2(7.0, -7.0),
            Align2::LEFT_BOTTOM,
            kind,
            bold_font(10.0),
            Color32::from_rgb(180, 83, 9),
        );
    }

    // Rulers (Top 22px & Left 36px, #f1f5f9, corner box #e2e8f0 with "mm")
    let ruler_bg = Color32::from_rgb(241, 245, 249);
    let ruler_border = Color32::from_rgb(203, 213, 225);
    let ruler_fg = Color32::from_rgb(71, 85, 105);
    painter.rect_filled(
        Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + RULER_TOP)),
        0.0,
        ruler_bg,
    );
    painter.rect_filled(
        Rect::from_min_max(rect.min, Pos2::new(rect.min.x + RULER_LEFT, rect.max.y)),
        0.0,
        ruler_bg,
    );
    painter.line_segment(
        [
            Pos2::new(rect.min.x + RULER_LEFT, rect.min.y + RULER_TOP),
            Pos2::new(rect.max.x, rect.min.y + RULER_TOP),
        ],
        Stroke::new(1.0, ruler_border),
    );
    painter.line_segment(
        [
            Pos2::new(rect.min.x + RULER_LEFT, rect.min.y + RULER_TOP),
            Pos2::new(rect.min.x + RULER_LEFT, rect.max.y),
        ],
        Stroke::new(1.0, ruler_border),
    );
    let step = nice_step(65.0 / (zm as f64));
    let w_tl = screen_to_world(
        rect,
        px,
        py,
        zm,
        Pos2::new(rect.min.x + RULER_LEFT, rect.min.y + RULER_TOP),
    );
    let w_br = screen_to_world(rect, px, py, zm, rect.max);

    let mut x_tick = (w_tl[0] / step).floor() * step;
    while x_tick <= w_br[0] {
        let sp = world_to_screen(rect, px, py, zm, x_tick, 0.0);
        if sp.x >= rect.min.x + RULER_LEFT && sp.x <= rect.max.x - 4.0 {
            painter.line_segment(
                [
                    Pos2::new(sp.x, rect.min.y + RULER_TOP - 5.0),
                    Pos2::new(sp.x, rect.min.y + RULER_TOP),
                ],
                Stroke::new(1.0, ruler_border),
            );
            painter.text(
                Pos2::new(sp.x, rect.min.y + RULER_TOP - 8.0),
                Align2::CENTER_BOTTOM,
                format!("{}", x_tick.round() as i64),
                FontId::proportional(10.0),
                ruler_fg,
            );
        }
        x_tick += step;
    }

    let mut y_tick = (w_br[1] / step).floor() * step;
    while y_tick <= w_tl[1] {
        let sp = world_to_screen(rect, px, py, zm, 0.0, y_tick);
        if sp.y >= rect.min.y + RULER_TOP && sp.y <= rect.max.y - 4.0 {
            painter.line_segment(
                [
                    Pos2::new(rect.min.x + RULER_LEFT - 5.0, sp.y),
                    Pos2::new(rect.min.x + RULER_LEFT, sp.y),
                ],
                Stroke::new(1.0, ruler_border),
            );
            painter.text(
                Pos2::new(rect.min.x + RULER_LEFT - 7.0, sp.y),
                Align2::RIGHT_CENTER,
                format!("{}", y_tick.round() as i64),
                FontId::proportional(10.0),
                ruler_fg,
            );
        }
        y_tick += step;
    }

    // Top-left ruler corner ("mm")
    let corner_rect = Rect::from_min_max(
        rect.min,
        Pos2::new(rect.min.x + RULER_LEFT, rect.min.y + RULER_TOP),
    );
    painter.rect_filled(corner_rect, 0.0, Color32::from_rgb(226, 232, 240));
    painter.text(
        corner_rect.center(),
        Align2::CENTER_CENTER,
        "mm",
        FontId::proportional(10.0),
        Color32::from_rgb(51, 65, 85),
    );

    // Floating view status badge bottom-left (.preview-view-badge)
    let badge_txt = format!(
        "View Top | X+ → | Y+ ↑ | Zoom: {:.0}%",
        st.view_zoom * 100.0
    );
    let badge_gal = painter.layout_no_wrap(
        badge_txt,
        FontId::proportional(11.0),
        Color32::from_rgb(51, 65, 85),
    );
    let badge_pos = Pos2::new(rect.min.x + RULER_LEFT + 8.0, rect.max.y - 6.0);
    let badge_rect = Rect::from_min_size(
        Pos2::new(badge_pos.x, badge_pos.y - badge_gal.size().y - 4.0),
        badge_gal.size() + egui::vec2(14.0, 4.0),
    );
    painter.rect_filled(
        badge_rect,
        3.0,
        Color32::from_rgba_unmultiplied(255, 255, 255, 240),
    );
    painter.rect_stroke(
        badge_rect,
        3.0,
        Stroke::new(1.0, COLOR_LINE),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        badge_rect.min + egui::vec2(7.0, 2.0),
        badge_gal,
        Color32::from_rgb(51, 65, 85),
    );

    // Floating 2-column Formula Bar over top of canvas (does not push canvas down)
    draw_floating_formula_bar(ui.ctx(), st, rect);

    // 4. .cad-statusbar (white full-width bar + top/bottom borders)
    let sb_top = ui.cursor().top();
    let sb_inner_w = (panel_w - 18.0).max(160.0);
    ui.painter().hline(
        egui::Rangef::new(rect.min.x, rect.max.x),
        sb_top,
        Stroke::new(1.0, COLOR_LINE),
    );
    let sb_resp = egui::Frame::new()
        .fill(COLOR_PANEL)
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.set_min_width(sb_inner_w);
            ui.set_max_width(sb_inner_w);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "X: {:.1} | Y: {:.1} mm  |  Chọn: {}",
                        st.cursor_world[0],
                        st.cursor_world[1],
                        st.selected_ids.len()
                    ))
                    .size(11.0)
                    .color(COLOR_MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let vcb_resp = ui.add(
                        egui::TextEdit::singleline(&mut st.vcb_text)
                            .align(egui::Align2::CENTER_CENTER)
                            .font(FontId::monospace(11.5))
                            .hint_text("VD: 150 hoặc 300,500")
                            .desired_width(145.0),
                    );
                    ui.label(bold_text("Kích thước / Công thức:", 11.0).color(COLOR_INK));
                    if vcb_resp.lost_focus()
                        && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        && !st.vcb_text.trim().is_empty()
                    {
                        apply_vcb_input(st);
                    }
                });
            });
        })
        .response;
    ui.painter().hline(
        sb_resp.rect.x_range(),
        sb_resp.rect.bottom(),
        Stroke::new(1.0, COLOR_LINE),
    );
}

fn apply_vcb_input(st: &mut StudioState) {
    let raw = st.vcb_text.trim().to_string();
    let parts: Vec<f64> = raw
        .split([',', ';'])
        .filter_map(|p| p.trim().parse::<f64>().ok())
        .collect();
    if parts.is_empty() {
        return;
    }
    match st.draw_stage.clone() {
        DrawStage::LineStart(p1) if !parts.is_empty() => {
            let p2 = if parts.len() >= 2 {
                [round1(p1[0] + parts[0]), round1(p1[1] + parts[1])]
            } else {
                let len = parts[0];
                let dx = st.cursor_world[0] - p1[0];
                let dy = st.cursor_world[1] - p1[1];
                let d = dx.hypot(dy).max(1e-6);
                [round1(p1[0] + dx / d * len), round1(p1[1] + dy / d * len)]
            };
            st.add_drawn_shape(Shape {
                shape_type: "line".into(),
                x1: Some(p1[0]),
                y1: Some(p1[1]),
                x2: Some(p2[0]),
                y2: Some(p2[1]),
                ..Default::default()
            });
            st.draw_stage = DrawStage::Idle;
            st.vcb_text.clear();
        }
        DrawStage::RectStart(p1) if parts.len() >= 2 => {
            st.add_drawn_shape(Shape {
                shape_type: "rect".into(),
                x: Some(p1[0]),
                y: Some(p1[1]),
                w: Some(round1(parts[0].abs())),
                h: Some(round1(parts[1].abs())),
                ..Default::default()
            });
            st.draw_stage = DrawStage::Idle;
            st.vcb_text.clear();
        }
        DrawStage::CircleCenter(c) if parts[0] > 0.5 => {
            st.add_drawn_shape(Shape {
                shape_type: "circle".into(),
                cx: Some(c[0]),
                cy: Some(c[1]),
                r: Some(round1(parts[0])),
                ..Default::default()
            });
            st.draw_stage = DrawStage::Idle;
            st.vcb_text.clear();
        }
        DrawStage::ArcEnd(p1, p2) => {
            let bulge = round1(parts[0]);
            st.add_drawn_shape(Shape {
                shape_type: "arc".into(),
                x1: Some(p1[0]),
                y1: Some(p1[1]),
                x2: Some(p2[0]),
                y2: Some(p2[1]),
                bulge: Some(bulge),
                ..Default::default()
            });
            st.draw_stage = DrawStage::Idle;
            st.vcb_text.clear();
        }
        _ if st.tool == ToolMode::Offset => {
            st.offset_mm_text = parts[0].to_string();
            st.offset_selected(parts[0]);
            st.vcb_text.clear();
        }
        _ => {}
    }
}
