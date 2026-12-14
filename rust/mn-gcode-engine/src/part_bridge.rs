//! Bridge `DoorTemplate` / `Door3DPlan` geometries into `mn_nesting_engine::types::JobInput`.

#![forbid(unsafe_code)]

use crate::settings::NestingRunConfig;
use crate::toolpath::parse_layer_spec;
use mn_builder_export::{resolve_shape_layer_and_depth, LayerStatus};
use mn_door_model::{DoorTemplate, Shape};
use mn_formula_rs::port::compute_arc_geometry_typed;
use mn_nesting_engine::types::{
    ConfigurationInput, DrawLayerData, DrawPathData, JobInput, MaterialStateInput, PartInput,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const TRAIL_CONNECT_TOL_MM: f64 = 0.55;
const CLOSED_SNAP_TOL_MM: f64 = 0.6;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UnitQrLabel {
    pub unit_code: String,
    pub qr_url: String,
    pub order_code: String,
    pub customer_name: String,
    pub door_code: String,
    pub dims_text: String,
    pub color_code: String,
    pub open_dir: String,
    pub lock_type: String,
    pub sheet_no: usize,
}

#[derive(Debug, Clone)]
pub struct DoorQueueItem {
    pub id: String,
    pub name: String,
    pub material: String,
    pub thickness: f64,
    pub qty: usize,
    pub grain_locked: bool,
    pub two_sided: bool,
    pub template: DoorTemplate,
    pub order_id: Option<i64>,
    pub order_code: String,
    pub unit_labels: Vec<UnitQrLabel>,
}

impl DoorQueueItem {
    pub fn from_template(id: String, tpl: &DoorTemplate, material: String, qty: usize) -> Self {
        let thickness = tpl.params.thickness.max(1.0);
        let grain_locked = tpl.params.grain_dir.trim() != "free";
        Self {
            id,
            name: if tpl.name.trim().is_empty() {
                "Cánh Composite".into()
            } else {
                tpl.name.clone()
            },
            material: if material.trim().is_empty() {
                "Composite".into()
            } else {
                material.trim().to_string()
            },
            thickness,
            qty: qty.max(1),
            grain_locked,
            two_sided: true,
            template: tpl.clone(),
            order_id: None,
            order_code: String::new(),
            unit_labels: Vec::new(),
        }
    }
}

fn is_angle_between_ccw(a1: f64, a2: f64, mid: f64) -> bool {
    let norm = |a: f64| {
        let tau = std::f64::consts::TAU;
        ((a % tau) + tau) % tau
    };
    let n1 = norm(a1);
    let n2 = norm(a2);
    let nm = norm(mid);
    norm(nm - n1) > norm(n2 - n1)
}

pub fn sample_shape_points(shape: &Shape) -> (Vec<[f64; 2]>, bool) {
    match shape.shape_type.as_str() {
        "line" => {
            let x1 = shape.x1.unwrap_or(0.0);
            let y1 = shape.y1.unwrap_or(0.0);
            let x2 = shape.x2.unwrap_or(0.0);
            let y2 = shape.y2.unwrap_or(0.0);
            if (x2 - x1).hypot(y2 - y1) < 0.05 {
                (vec![], false)
            } else {
                (vec![[x1, y1], [x2, y2]], false)
            }
        }
        "arc" => {
            let x1 = shape.x1.unwrap_or(0.0);
            let y1 = shape.y1.unwrap_or(0.0);
            let x2 = shape.x2.unwrap_or(0.0);
            let y2 = shape.y2.unwrap_or(0.0);
            if (x2 - x1).hypot(y2 - y1) < 0.05 {
                return (vec![], false);
            }
            let bulge = shape.bulge.unwrap_or(0.0);
            let Some(g) = compute_arc_geometry_typed(x1, y1, x2, y2, bulge) else {
                return (vec![[x1, y1], [x2, y2]], false);
            };
            let tau = std::f64::consts::TAU;
            let norm = |a: f64| ((a % tau) + tau) % tau;
            let reverse = is_angle_between_ccw(-g.a1, -g.a2, -g.a_mid);
            let (sa, span) = if !reverse {
                (g.a1, -norm(g.a1 - g.a2))
            } else {
                (g.a1, norm(g.a2 - g.a1))
            };
            let span = if span.abs() < 1e-6 {
                if bulge >= 0.0 { tau } else { -tau }
            } else {
                span
            };
            let steps = if g.r.is_finite() && g.r > 0.0 {
                let need = (span.abs() * (g.r / 1.6).sqrt()).ceil() as usize;
                need.clamp(36, 128)
            } else {
                36
            };
            let mut pts: Vec<[f64; 2]> = (0..=steps)
                .map(|i| {
                    let ang = sa + span * (i as f64) / (steps as f64);
                    [g.cx + g.r * ang.cos(), g.cy + g.r * ang.sin()]
                })
                .collect();
            if span.abs() < tau - 1e-6 && pts.len() >= 2 {
                pts[0] = [x1, y1];
                let last_idx = pts.len() - 1;
                pts[last_idx] = [x2, y2];
            }
            (pts, false)
        }
        "rect" => {
            let x = shape.x.unwrap_or(0.0);
            let y = shape.y.unwrap_or(0.0);
            let w = shape.w.unwrap_or(0.0);
            let h = shape.h.unwrap_or(0.0);
            if w <= 0.05 || h <= 0.05 {
                (vec![], false)
            } else {
                (
                    vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]],
                    true,
                )
            }
        }
        "circle" => {
            let cx = shape.cx.unwrap_or(0.0);
            let cy = shape.cy.unwrap_or(0.0);
            let r = shape.r.unwrap_or(0.0).abs();
            if r <= 0.05 {
                return (vec![], false);
            }
            let steps = 48usize;
            let pts = (0..=steps)
                .map(|i| {
                    let ang = std::f64::consts::TAU * (i as f64) / (steps as f64);
                    [cx + r * ang.cos(), cy + r * ang.sin()]
                })
                .collect();
            (pts, true)
        }
        "point" => {
            let x = shape.x.unwrap_or(0.0);
            let y = shape.y.unwrap_or(0.0);
            if x.is_finite() && y.is_finite() {
                (vec![[x, y]], false)
            } else {
                (vec![], false)
            }
        }
        _ => (vec![], false),
    }
}

fn job_color_hex(job: &str) -> &'static str {
    match job {
        "inside" => "#16a34a",
        "pocket" | "pocket_offset" | "drill" | "lamello" => "#9333ea",
        "outside" | "outside_cw" => "#dc2626",
        _ => "#2563eb",
    }
}

fn q1_str(v: f64) -> String {
    let r = if v.is_finite() {
        (v * 10.0).round() / 10.0
    } else {
        0.0
    };
    let clean = if r == 0.0 { 0.0 } else { r };
    if clean.fract() == 0.0 {
        format!("{clean:.1}")
    } else {
        format!("{clean}")
    }
}

fn shape_dedupe_signature(layer_name: &str, job_norm: &str, s: &Shape) -> String {
    let st = s.shape_type.as_str();
    let prefix = format!("{layer_name}|{job_norm}|{st}");
    match st {
        "line" | "arc" => {
            let mut p1 = (
                (s.x1.unwrap_or(0.0) * 10.0).round() as i64,
                (s.y1.unwrap_or(0.0) * 10.0).round() as i64,
            );
            let mut p2 = (
                (s.x2.unwrap_or(0.0) * 10.0).round() as i64,
                (s.y2.unwrap_or(0.0) * 10.0).round() as i64,
            );
            let mut bulge = s.bulge.unwrap_or(0.0);
            if p2 < p1 {
                std::mem::swap(&mut p1, &mut p2);
                bulge = -bulge;
            }
            format!(
                "{prefix}|{},{},{},{},{}",
                p1.0,
                p1.1,
                p2.0,
                p2.1,
                q1_str(bulge)
            )
        }
        "rect" => format!(
            "{prefix}|{}|{}|{}|{}",
            q1_str(s.x.unwrap_or(0.0)),
            q1_str(s.y.unwrap_or(0.0)),
            q1_str(s.w.unwrap_or(0.0)),
            q1_str(s.h.unwrap_or(0.0))
        ),
        "circle" => format!(
            "{prefix}|{}|{}|{}",
            q1_str(s.cx.unwrap_or(0.0)),
            q1_str(s.cy.unwrap_or(0.0)),
            q1_str(s.r.unwrap_or(0.0))
        ),
        _ => format!(
            "{prefix}|{}|{}",
            q1_str(s.x.unwrap_or(0.0)),
            q1_str(s.y.unwrap_or(0.0))
        ),
    }
}

fn dist2d(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn finalize_trail(mut pts: Vec<[f64; 2]>) -> (Vec<[f64; 2]>, bool) {
    let closed = if pts.len() >= 4 {
        let first = pts[0];
        let last = pts[pts.len() - 1];
        let gap = dist2d(first, last);
        if gap <= CLOSED_SNAP_TOL_MM {
            if gap <= 1e-4 {
                let last_idx = pts.len() - 1;
                pts[last_idx] = first;
            } else {
                pts.push(first);
            }
            true
        } else {
            false
        }
    } else {
        false
    };
    (pts, closed)
}

/// Topological trail decomposition of `line`/`arc` segments by endpoint proximity (`<= 0.55mm`).
///
/// - Splits cleanly at T-junctions / branch vertices (`degree >= 3`) and dead ends (`degree == 1`).
/// - Reverses individual segments only when their endpoint connects to the active trail tip.
/// - Never inserts a straight jump chord between disconnected points.
fn decompose_segment_trails(segs: &[&Shape]) -> Vec<(Vec<[f64; 2]>, bool)> {
    let mut seg_samples: Vec<Vec<[f64; 2]>> = Vec::with_capacity(segs.len());
    for s in segs {
        let (pts, _) = sample_shape_points(s);
        if pts.len() >= 2 {
            seg_samples.push(pts);
        }
    }
    let m = seg_samples.len();
    if m == 0 {
        return Vec::new();
    }

    let mut vert_reps: Vec<[f64; 2]> = Vec::new();
    let mut find_or_insert_vert = |pt: [f64; 2]| -> usize {
        let mut best: Option<(usize, f64)> = None;
        for (idx, &rep) in vert_reps.iter().enumerate() {
            let d = dist2d(pt, rep);
            if d <= TRAIL_CONNECT_TOL_MM && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((idx, d));
            }
        }
        if let Some((idx, _)) = best {
            idx
        } else {
            let idx = vert_reps.len();
            vert_reps.push(pt);
            idx
        }
    };

    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(m);
    for pts in &seg_samples {
        let u = find_or_insert_vert(pts[0]);
        let v = find_or_insert_vert(pts[pts.len() - 1]);
        edges.push((u, v));
    }

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); vert_reps.len()];
    let mut used = vec![false; m];
    let mut trails: Vec<(Vec<[f64; 2]>, bool)> = Vec::new();

    for (e_idx, &(u, v)) in edges.iter().enumerate() {
        if u == v {
            used[e_idx] = true;
            trails.push(finalize_trail(seg_samples[e_idx].clone()));
        } else {
            adj[u].push(e_idx);
            adj[v].push(e_idx);
        }
    }

    let degree: Vec<usize> = adj.iter().map(Vec::len).collect();

    let orient_edge = |e_idx: usize, from_v: usize| -> (Vec<[f64; 2]>, usize) {
        let (u, v) = edges[e_idx];
        let mut pts = seg_samples[e_idx].clone();
        if u == from_v {
            (pts, v)
        } else {
            pts.reverse();
            (pts, u)
        }
    };

    let walk_from = |start_v: usize,
                     start_e: usize,
                     used: &mut [bool],
                     trails: &mut Vec<(Vec<[f64; 2]>, bool)>| {
        used[start_e] = true;
        let (mut combined, mut cur_v) = orient_edge(start_e, start_v);
        loop {
            if degree[cur_v] != 2 {
                break;
            }
            let tip = combined[combined.len() - 1];
            let mut next_choice: Option<(usize, Vec<[f64; 2]>, usize)> = None;
            for &cand_e in &adj[cur_v] {
                if used[cand_e] {
                    continue;
                }
                let (cand_pts, next_v) = orient_edge(cand_e, cur_v);
                if dist2d(tip, cand_pts[0]) <= TRAIL_CONNECT_TOL_MM {
                    next_choice = Some((cand_e, cand_pts, next_v));
                    break;
                }
            }
            let Some((next_e, next_pts, next_v)) = next_choice else {
                break;
            };
            used[next_e] = true;
            combined.extend_from_slice(&next_pts[1..]);
            cur_v = next_v;
        }
        trails.push(finalize_trail(combined));
    };

    // Pass 1: open trails starting from dead ends (`degree == 1`)
    for start_v in 0..vert_reps.len() {
        if degree[start_v] != 1 {
            continue;
        }
        for &start_e in &adj[start_v] {
            if !used[start_e] {
                walk_from(start_v, start_e, &mut used, &mut trails);
            }
        }
    }

    // Pass 2: trails starting at T-junctions / branch vertices (`degree >= 3`)
    for start_v in 0..vert_reps.len() {
        if degree[start_v] < 3 {
            continue;
        }
        for &start_e in &adj[start_v] {
            if !used[start_e] {
                walk_from(start_v, start_e, &mut used, &mut trails);
            }
        }
    }

    // Pass 3: remaining pure closed cycles (`degree == 2`) or isolated unvisited segments
    for start_e in 0..m {
        if !used[start_e] {
            walk_from(edges[start_e].0, start_e, &mut used, &mut trails);
        }
    }

    trails
}

fn extract_draw_layers(template: &DoorTemplate) -> (Vec<DrawLayerData>, bool) {
    let mut has_arc = false;
    let mut seen_sigs: HashSet<String> = HashSet::new();
    let mut seg_buckets: BTreeMap<(String, String), Vec<&Shape>> = BTreeMap::new();
    let mut layer_map: BTreeMap<(String, String), Vec<DrawPathData>> = BTreeMap::new();

    for s in &template.shapes {
        if s.hidden == Some(true) {
            continue;
        }
        let (Some(layer), job, status) = resolve_shape_layer_and_depth(&template.jobs, s) else {
            continue;
        };
        if status != LayerStatus::Ok {
            continue;
        }
        let job_norm = if job.trim().is_empty() {
            "center".to_string()
        } else {
            job
        };
        if parse_layer_spec(&layer, Some(&job_norm)).disabled_by_zero {
            continue;
        }
        let sig = shape_dedupe_signature(&layer, &job_norm, s);
        if !seen_sigs.insert(sig) {
            continue;
        }

        match s.shape_type.as_str() {
            "line" | "arc" => {
                let (pts, _) = sample_shape_points(s);
                if pts.len() >= 2 {
                    if s.shape_type == "arc" {
                        has_arc = true;
                    }
                    seg_buckets.entry((layer, job_norm)).or_default().push(s);
                }
            }
            "point" => {
                let (pts, _) = sample_shape_points(s);
                if pts.len() == 1 {
                    let make_face = job_norm == "inside" || job_norm == "pocket";
                    layer_map
                        .entry((layer, job_norm))
                        .or_default()
                        .push(DrawPathData {
                            points: pts,
                            closed: Some(false),
                            surface_face: Some(make_face),
                            surface_face_id: None,
                            surface_loop_type: None,
                            geometry_kind: Some("point".into()),
                            _nesting_packed_local: None,
                        });
                }
            }
            _ => {
                let (pts, closed) = sample_shape_points(s);
                if pts.len() >= 2 {
                    let make_face = job_norm == "inside" || job_norm == "pocket";
                    layer_map
                        .entry((layer, job_norm))
                        .or_default()
                        .push(DrawPathData {
                            points: pts,
                            closed: Some(closed),
                            surface_face: Some(make_face),
                            surface_face_id: None,
                            surface_loop_type: None,
                            geometry_kind: Some(s.shape_type.clone()),
                            _nesting_packed_local: None,
                        });
                }
            }
        }
    }

    for ((layer, job_norm), segs) in seg_buckets {
        let make_face = job_norm == "inside" || job_norm == "pocket";
        let trails = decompose_segment_trails(&segs);
        let entry = layer_map.entry((layer, job_norm)).or_default();
        for (pts, closed) in trails {
            if pts.len() >= 2 {
                entry.push(DrawPathData {
                    points: pts,
                    closed: Some(closed),
                    surface_face: Some(make_face),
                    surface_face_id: None,
                    surface_loop_type: None,
                    geometry_kind: Some("polyline".into()),
                    _nesting_packed_local: None,
                });
            }
        }
    }

    let layers = layer_map
        .into_iter()
        .map(|((layer_name, job), paths)| DrawLayerData {
            name: Some(layer_name.clone()),
            layer_name: Some(layer_name),
            color: Some(job_color_hex(&job).into()),
            side: Some("both".into()),
            r#type: Some(job),
            paths: Some(paths),
        })
        .collect();

    (layers, has_arc)
}

pub fn collect_template_layer_summaries(template: &DoorTemplate) -> Vec<(String, String, usize)> {
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for s in &template.shapes {
        if s.hidden == Some(true) {
            continue;
        }
        let (Some(layer), job, status) = resolve_shape_layer_and_depth(&template.jobs, s) else {
            continue;
        };
        if status != LayerStatus::Ok {
            continue;
        }
        let job_norm = if job.trim().is_empty() {
            "center".to_string()
        } else {
            job
        };
        if parse_layer_spec(&layer, Some(&job_norm)).disabled_by_zero {
            continue;
        }
        *counts.entry((layer, job_norm)).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .map(|((layer, job), count)| (layer, job, count))
        .collect()
}

pub fn door_item_to_parts(item: &DoorQueueItem, rot_div: usize) -> Vec<PartInput> {
    door_item_to_parts_for_board(item, rot_div, f64::INFINITY, f64::INFINITY)
}

pub fn door_item_to_parts_for_board(
    item: &DoorQueueItem,
    rot_div: usize,
    usable_w: f64,
    usable_h: f64,
) -> Vec<PartInput> {
    let _ = rot_div;
    let w = item.template.params.width.max(10.0);
    let h = item.template.params.height.max(10.0);
    let (draw_layers, has_arc) = extract_draw_layers(&item.template);
    let contour = vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    let qty = item.qty.max(1);
    let mut parts = Vec::with_capacity(qty);

    // `CẠNH KHÓA` is always local `x = 0` (`0 <= y <= h`):
    // - 0° places lock edge along `x = p.x` (clinging to left edge / 0,0)
    // - 90° CCW places lock edge along `y = p.y` (clinging to bottom edge / 0,0 on landscape sheets)
    let locked_rot = if w <= usable_w + 0.05 && h <= usable_h + 0.05 {
        0.0
    } else if h <= usable_w + 0.05 && w <= usable_h + 0.05 {
        90.0
    } else {
        0.0
    };

    for idx in 0..qty {
        let part_id = format!("{}_p{}", item.id, idx + 1);
        let label = if qty > 1 {
            format!("{} ({}/{})", item.name, idx + 1, qty)
        } else {
            item.name.clone()
        };
        parts.push(PartInput {
            id: Some(part_id.clone()),
            entity_id: Some(part_id),
            name: Some(label),
            width: Some(w),
            height: Some(h),
            area: Some(w * h),
            contour: contour.clone(),
            holes: None,
            render_contour: None,
            render_holes: None,
            collision_contour: None,
            collision_holes: None,
            draw_layers: Some(draw_layers.clone()),
            rotations: Some(vec![locked_rot]),
            base_rotation_degrees: Some(locked_rot),
            rotation_degrees: Some(locked_rot),
            grain_locked: Some(true),
            has_grain_label: Some(item.grain_locked),
            grain_arrow_degrees: Some(90.0),
            free_rotation: Some(false),
            rotation_divisions: Some(1),
            color: Some("#3b82f6".into()),
            logical_part_count: Some(1),
            manual_cluster_macro: None,
            manual_cluster_children: None,
            two_sided: Some(true),
            has_circular_arc: Some(has_arc),
        });
    }
    parts
}

pub fn build_nesting_job(items: &[DoorQueueItem], cfg: &NestingRunConfig) -> JobInput {
    let mut grouped: BTreeMap<(String, i64), (String, f64, Vec<PartInput>)> = BTreeMap::new();
    let rot_div = cfg.rotation_divisions.clamp(1, 4);
    let bw = cfg.board_width.max(100.0);
    let bh = cfg.board_height.max(100.0);
    let margin = cfg.edge_margin.max(0.0);
    let usable_w = (bw - 2.0 * margin).max(10.0);
    let usable_h = (bh - 2.0 * margin).max(10.0);

    for item in items {
        let t_key = (item.thickness.max(1.0) * 10.0).round() as i64;
        let mat_name = item.material.trim().to_string();
        let entry = grouped.entry((mat_name.clone(), t_key)).or_insert_with(|| {
            (mat_name, item.thickness.max(1.0), Vec::new())
        });
        entry
            .2
            .extend(door_item_to_parts_for_board(item, rot_div, usable_w, usable_h));
    }

    let cfg_input = ConfigurationInput {
        board_width: Some(cfg.board_width.max(100.0)),
        board_height: Some(cfg.board_height.max(100.0)),
        edge_margin: Some(cfg.edge_margin.max(0.0)),
        cut_gap: Some(cfg.cut_gap.max(0.0)),
        part_spacing: Some(cfg.part_spacing.max(0.0)),
        rotation_divisions: Some(rot_div),
        rotate_step: None,
        compact_directions: Some(vec!["left".into(), "bottom".into()]),
        target_sheet_utilization: None,
        sheet_in_sheet: Some(cfg.sheet_in_sheet),
        selective_repack: Some(true),
        optimization_seed: Some(1337),
        small_part_threshold: Some(cfg.small_part_threshold.max(0.0)),
        small_part_clearance: Some(cfg.small_part_clearance.max(0.0)),
        small_part_edge_zone: Some(cfg.small_part_edge_zone.max(0.0)),
        merge_cut_paths: Some(cfg.merge_cut_paths),
    };

    let materials = grouped
        .into_iter()
        .enumerate()
        .map(|(g_idx, ((mat, t10), (_, thickness, parts)))| {
            let count = parts.len();
            MaterialStateInput {
                key: Some(format!("{mat}_{t10}")),
                material: Some(mat),
                thickness: Some(thickness),
                group_index: Some(g_idx),
                configuration: Some(cfg_input.clone()),
                original_part_count: Some(count),
                parts,
                learning_key: None,
                optimization_seed: Some(1337),
            }
        })
        .collect();

    JobInput {
        protocol_version: Some(1),
        plugin: Some("MN_Door".into()),
        plugin_version: Some("0.1.0".into()),
        source: Some("mn_door_standalone".into()),
        max_workers: None,
        optimization_attempts: Some(cfg.optimization_attempts.max(1)),
        optimization_seed: Some(1337),
        materials,
    }
}
