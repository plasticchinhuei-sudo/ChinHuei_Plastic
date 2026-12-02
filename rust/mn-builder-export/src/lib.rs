//! Pure Rust port of `MN_Door::Builder` (`builder.rb`) plus CNC DXF and 3D OBJ exporters.

#![forbid(unsafe_code)]

pub mod export_dxf_obj;

use mn_door_model::{DoorParams, DoorTemplate, JobConfig, Shape};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

pub const LEAF_LAYER_NAME: &str = "MN_CanhCua";
pub const FRAME_LAYER_NAME: &str = "MN_KhungComposite";
pub const LOCK_MARK_LAYER_NAME: &str = "MN_Edge_Banding_CanhKhoa";
pub const LOCK_EDGE_NAME: &str = "KHOA";
pub const CHAIN_SNAP_TOL_MM: f64 = 0.5;
pub const MIN_SNAP_ADJUST_MM: f64 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerStatus {
    Ok,
    Skipped,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Box3D {
    pub role: String,
    pub layer: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Line3D {
    pub x1: f64,
    pub y1: f64,
    pub z1: f64,
    pub x2: f64,
    pub y2: f64,
    pub z2: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CncChainGroup {
    pub layer: String,
    pub job: String,
    pub make_face: bool,
    pub chains: Vec<Vec<Shape>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CncPrimitiveItem {
    pub layer: String,
    pub job: String,
    pub make_face: bool,
    pub shape: Shape,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildStats {
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub cnc_created: usize,
    pub cnc_subgroups: usize,
    pub cnc_skipped: usize,
    pub frame_built: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Door3DPlan {
    pub door_name: String,
    pub door_type: String,
    pub params: DoorParams,
    pub boxes: Vec<Box3D>,
    pub lock_edge_lines: Vec<Line3D>,
    pub grouped_chains: Vec<CncChainGroup>,
    pub primitives: Vec<CncPrimitiveItem>,
    pub stats: BuildStats,
}

pub fn resolve_shape_layer_and_depth(
    jobs: &BTreeMap<String, JobConfig>,
    shape: &Shape,
) -> (Option<String>, String, LayerStatus) {
    let job_key = shape.job.as_deref().unwrap_or("").trim().to_string();
    let job_cfg = jobs.get(&job_key);

    let raw_layer = shape.layer_name.as_deref().unwrap_or("").trim();
    let layer_name = if !raw_layer.is_empty() {
        raw_layer.to_string()
    } else if let Some(cfg) = job_cfg {
        cfg.layer.trim().to_string()
    } else {
        String::new()
    };
    if layer_name.is_empty() {
        return (None, job_key, LayerStatus::None);
    }

    let raw_depth = if let Some(d) = shape.depth {
        Some(d)
    } else {
        job_cfg.and_then(|c| c.depth)
    };
    // Value = 0 Rule: explicit 0.0 depth disables this CNC path.
    if let Some(d) = raw_depth
        && d <= 0.0
    {
        return (None, job_key, LayerStatus::Skipped);
    }

    (Some(layer_name), job_key, LayerStatus::Ok)
}

#[derive(Debug, Clone)]
pub struct ValidCncItem {
    pub shape: Shape,
    pub layer_name: String,
    pub job_key: String,
    pub make_face: bool,
}

fn r1_str(v: f64) -> String {
    let r = if v.is_finite() {
        (v * 10.0).round() / 10.0
    } else {
        0.0
    };
    let clean = if r == 0.0 { 0.0 } else { r };
    if clean.fract() == 0.0 {
        format!("{:.1}", clean)
    } else {
        format!("{clean}")
    }
}

pub fn cnc_item_signature(item: &ValidCncItem) -> String {
    let s = &item.shape;
    let st = s.shape_type.as_str();
    let prefix = format!("{}|{}|{}", item.layer_name, item.job_key, st);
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
                r1_str(bulge)
            )
        }
        "rect" => format!(
            "{prefix}|{}|{}|{}|{}",
            r1_str(s.x.unwrap_or(0.0)),
            r1_str(s.y.unwrap_or(0.0)),
            r1_str(s.w.unwrap_or(0.0)),
            r1_str(s.h.unwrap_or(0.0))
        ),
        "circle" => format!(
            "{prefix}|{}|{}|{}",
            r1_str(s.cx.unwrap_or(0.0)),
            r1_str(s.cy.unwrap_or(0.0)),
            r1_str(s.r.unwrap_or(0.0))
        ),
        _ => format!(
            "{prefix}|{}|{}",
            r1_str(s.x.unwrap_or(0.0)),
            r1_str(s.y.unwrap_or(0.0))
        ),
    }
}

pub fn dedupe_cnc_items(items: Vec<ValidCncItem>) -> Vec<ValidCncItem> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let sig = cnc_item_signature(&item);
        if seen.insert(sig) {
            out.push(item);
        }
    }
    out
}

pub fn segment_endpoints(s: &Shape) -> [[f64; 2]; 2] {
    [
        [s.x1.unwrap_or(0.0), s.y1.unwrap_or(0.0)],
        [s.x2.unwrap_or(0.0), s.y2.unwrap_or(0.0)],
    ]
}

pub fn segments_touch(seg_a: &Shape, seg_b: &Shape) -> bool {
    let ep_a = segment_endpoints(seg_a);
    let ep_b = segment_endpoints(seg_b);
    ep_a.iter().any(|[ax, ay]| {
        ep_b.iter()
            .any(|[bx, by]| (ax - bx).hypot(ay - by) <= CHAIN_SNAP_TOL_MM)
    })
}

pub fn group_connected_segments(seg_shapes: &[Shape]) -> Vec<Vec<Shape>> {
    let n = seg_shapes.len();
    if n == 0 {
        return Vec::new();
    }
    let mut visited = vec![false; n];
    let mut chains = Vec::new();
    for i in 0..n {
        if visited[i] {
            continue;
        }
        visited[i] = true;
        let mut queue = VecDeque::new();
        queue.push_back(i);
        let mut comp = Vec::new();
        while let Some(cur) = queue.pop_front() {
            comp.push(seg_shapes[cur].clone());
            for nxt in 0..n {
                if !visited[nxt] && segments_touch(&seg_shapes[cur], &seg_shapes[nxt]) {
                    visited[nxt] = true;
                    queue.push_back(nxt);
                }
            }
        }
        chains.push(comp);
    }
    chains
}

pub fn snap_chain_endpoints(chain_segs: &[Shape]) -> Vec<Shape> {
    if chain_segs.len() <= 1 {
        return chain_segs.to_vec();
    }
    let mut copied = chain_segs.to_vec();
    let mut anchors: Vec<[f64; 2]> = Vec::new();
    for seg in &mut copied {
        let ep1 = [seg.x1.unwrap_or(0.0), seg.y1.unwrap_or(0.0)];
        if let Some(&[ax, ay]) = anchors
            .iter()
            .find(|&&[ax, ay]| (ep1[0] - ax).hypot(ep1[1] - ay) <= CHAIN_SNAP_TOL_MM)
        {
            if (ep1[0] - ax).hypot(ep1[1] - ay) > MIN_SNAP_ADJUST_MM {
                seg.x1 = Some(ax);
                seg.y1 = Some(ay);
            }
        } else {
            anchors.push(ep1);
        }

        let ep2 = [seg.x2.unwrap_or(0.0), seg.y2.unwrap_or(0.0)];
        if let Some(&[ax, ay]) = anchors
            .iter()
            .find(|&&[ax, ay]| (ep2[0] - ax).hypot(ep2[1] - ay) <= CHAIN_SNAP_TOL_MM)
        {
            if (ep2[0] - ax).hypot(ep2[1] - ay) > MIN_SNAP_ADJUST_MM {
                seg.x2 = Some(ax);
                seg.y2 = Some(ay);
            }
        } else {
            anchors.push(ep2);
        }
    }
    copied
}

pub fn compute_frame_boxes(params: &DoorParams) -> Result<(bool, Vec<Box3D>), String> {
    let w = params.width;
    let h = params.height;
    let t = params.thickness;
    if w <= 0.0 || h <= 0.0 || t <= 0.0 {
        return Err("Kích thước cánh (Rộng, Dài, Dày) bắt buộc > 0 mm.".into());
    }

    let kb = params.frame_depth;
    let dk = params.frame_width;
    let nc = params.casing_width;
    let hc = params.rebate_depth;
    let gap = params.gap;

    let mut boxes = vec![Box3D {
        role: "leaf".into(),
        layer: LEAF_LAYER_NAME.into(),
        x: 0.0,
        y: 0.0,
        z: 0.0,
        dx: w,
        dy: t,
        dz: h,
    }];

    let mut frame_built = false;
    if kb > 0.0 && dk > 0.0 {
        frame_built = true;
        let gap_eff = if gap >= 0.0 { gap } else { 0.0 };
        let top_z = h + gap_eff;

        boxes.push(Box3D {
            role: "jamb_left".into(),
            layer: FRAME_LAYER_NAME.into(),
            x: -gap_eff - dk,
            y: 0.0,
            z: 0.0,
            dx: dk,
            dy: kb,
            dz: top_z,
        });
        boxes.push(Box3D {
            role: "jamb_right".into(),
            layer: FRAME_LAYER_NAME.into(),
            x: w + gap_eff,
            y: 0.0,
            z: 0.0,
            dx: dk,
            dy: kb,
            dz: top_z,
        });
        boxes.push(Box3D {
            role: "jamb_top".into(),
            layer: FRAME_LAYER_NAME.into(),
            x: -gap_eff - dk,
            y: 0.0,
            z: top_z,
            dx: w + (gap_eff + dk) * 2.0,
            dy: kb,
            dz: dk,
        });

        // Stop/rebate (Value=0 disables)
        if hc > 0.0 && kb > t + 1.0 {
            let stop_depth = 18.0_f64.min(kb - t);
            boxes.push(Box3D {
                role: "stop_left".into(),
                layer: FRAME_LAYER_NAME.into(),
                x: -gap_eff,
                y: t,
                z: 0.0,
                dx: hc,
                dy: stop_depth,
                dz: top_z,
            });
            boxes.push(Box3D {
                role: "stop_right".into(),
                layer: FRAME_LAYER_NAME.into(),
                x: w + gap_eff - hc,
                y: t,
                z: 0.0,
                dx: hc,
                dy: stop_depth,
                dz: top_z,
            });
            boxes.push(Box3D {
                role: "stop_top".into(),
                layer: FRAME_LAYER_NAME.into(),
                x: -gap_eff,
                y: t,
                z: top_z - hc,
                dx: w + gap_eff * 2.0,
                dy: stop_depth,
                dz: hc,
            });
        }

        // L-casing front & back (Value=0 disables)
        if nc > 0.0 {
            let casing_thick = 12.0;
            let overlap = 15.0_f64.min(dk);
            let outer_x_left = -gap_eff - overlap - nc;
            let outer_x_right = w + gap_eff + overlap;
            let total_casing_w = w + (gap_eff + overlap + nc) * 2.0;
            let top_casing_z = h + gap_eff + overlap;

            for (side, cy) in [("front", -casing_thick), ("back", kb)] {
                boxes.push(Box3D {
                    role: format!("casing_{side}_left"),
                    layer: FRAME_LAYER_NAME.into(),
                    x: outer_x_left,
                    y: cy,
                    z: 0.0,
                    dx: nc,
                    dy: casing_thick,
                    dz: top_casing_z,
                });
                boxes.push(Box3D {
                    role: format!("casing_{side}_right"),
                    layer: FRAME_LAYER_NAME.into(),
                    x: outer_x_right,
                    y: cy,
                    z: 0.0,
                    dx: nc,
                    dy: casing_thick,
                    dz: top_casing_z,
                });
                boxes.push(Box3D {
                    role: format!("casing_{side}_top"),
                    layer: FRAME_LAYER_NAME.into(),
                    x: outer_x_left,
                    y: cy,
                    z: top_casing_z,
                    dx: total_casing_w,
                    dy: casing_thick,
                    dz: nc,
                });
            }
        }
    }

    Ok((frame_built, boxes))
}

fn build_lock_edge_lines(w: f64, t: f64, h: f64) -> Vec<Line3D> {
    if w <= 10.0 || h <= 20.0 {
        return Vec::new();
    }
    let mid_z = h * 0.5;
    let half_h = 40.0_f64.min(h * 0.12);
    let arrow_w = 34.0_f64.min(w * 0.15);
    let bar_h = 60.0_f64.min(h * 0.18);

    let mut faces_y = vec![0.0];
    if t > 0.001 {
        faces_y.push(t);
    }

    let mut lines = Vec::new();
    for yc in faces_y {
        lines.push(Line3D {
            x1: 0.0,
            y1: yc,
            z1: mid_z - bar_h,
            x2: 0.0,
            y2: yc,
            z2: mid_z + bar_h,
        });
        lines.push(Line3D {
            x1: 0.0,
            y1: yc,
            z1: mid_z - half_h,
            x2: arrow_w,
            y2: yc,
            z2: mid_z,
        });
        lines.push(Line3D {
            x1: arrow_w,
            y1: yc,
            z1: mid_z,
            x2: 0.0,
            y2: yc,
            z2: mid_z + half_h,
        });

        if w >= 80.0 && h >= 120.0 {
            let kx0 = arrow_w + 10.0;
            let kx1 = kx0 + 18.0;
            let kz0 = mid_z - 16.0;
            let kz1 = mid_z + 16.0;
            lines.push(Line3D {
                x1: kx0,
                y1: yc,
                z1: kz0,
                x2: kx0,
                y2: yc,
                z2: kz1,
            });
            lines.push(Line3D {
                x1: kx0,
                y1: yc,
                z1: mid_z,
                x2: kx1,
                y2: yc,
                z2: kz1,
            });
            lines.push(Line3D {
                x1: kx0,
                y1: yc,
                z1: mid_z,
                x2: kx1,
                y2: yc,
                z2: kz0,
            });
        }
    }

    if t > 0.001 {
        lines.push(Line3D {
            x1: 0.0,
            y1: 0.0,
            z1: mid_z,
            x2: 0.0,
            y2: t,
            z2: mid_z,
        });
    }
    lines
}

pub fn group_cnc_shapes(
    jobs: &BTreeMap<String, JobConfig>,
    shapes: &[Shape],
) -> (usize, Vec<CncChainGroup>, Vec<CncPrimitiveItem>) {
    let mut valid_items = Vec::new();
    let mut skipped = 0usize;
    for s in shapes {
        let (layer_opt, job_key, status) = resolve_shape_layer_and_depth(jobs, s);
        match status {
            LayerStatus::Skipped => {
                skipped += 1;
            }
            LayerStatus::Ok => {
                if let Some(layer_name) = layer_opt {
                    let make_face = job_key == "inside" || job_key == "pocket";
                    valid_items.push(ValidCncItem {
                        shape: s.clone(),
                        layer_name,
                        job_key,
                        make_face,
                    });
                }
            }
            LayerStatus::None => {}
        }
    }

    let unique = dedupe_cnc_items(valid_items);
    let mut bucket_order: Vec<(String, String, bool)> = Vec::new();
    let mut buckets: HashMap<(String, String, bool), Vec<Shape>> = HashMap::new();
    let mut primitives = Vec::new();

    for it in unique {
        if matches!(it.shape.shape_type.as_str(), "line" | "arc") {
            let key = (it.layer_name, it.job_key, it.make_face);
            if let Some(list) = buckets.get_mut(&key) {
                list.push(it.shape);
            } else {
                bucket_order.push(key.clone());
                buckets.insert(key, vec![it.shape]);
            }
        } else {
            primitives.push(CncPrimitiveItem {
                layer: it.layer_name,
                job: it.job_key,
                make_face: it.make_face,
                shape: it.shape,
            });
        }
    }

    let mut grouped = Vec::with_capacity(bucket_order.len());
    for bk in bucket_order {
        let segs = &buckets[&bk];
        let chains: Vec<Vec<Shape>> = group_connected_segments(segs)
            .into_iter()
            .map(|c| snap_chain_endpoints(&c))
            .collect();
        grouped.push(CncChainGroup {
            layer: bk.0,
            job: bk.1,
            make_face: bk.2,
            chains,
        });
    }

    (skipped, grouped, primitives)
}

fn shape_is_valid_geometry(s: &Shape) -> bool {
    match s.shape_type.as_str() {
        "line" | "arc" => {
            let x1 = s.x1.unwrap_or(0.0);
            let y1 = s.y1.unwrap_or(0.0);
            let x2 = s.x2.unwrap_or(0.0);
            let y2 = s.y2.unwrap_or(0.0);
            (x2 - x1).hypot(y2 - y1) >= 0.05
        }
        "rect" => s.w.unwrap_or(0.0) > 0.05 && s.h.unwrap_or(0.0) > 0.05,
        "circle" => s.r.unwrap_or(0.0) > 0.05,
        "point" => true,
        _ => false,
    }
}

pub fn build_door_geometry(tpl: &DoorTemplate) -> Result<Door3DPlan, String> {
    let (frame_built, boxes) = compute_frame_boxes(&tpl.params)?;
    let w = tpl.params.width;
    let h = tpl.params.height;
    let t = tpl.params.thickness;

    let door_name = {
        let s = tpl.params.note.trim();
        if s.is_empty() {
            if tpl.name.trim().is_empty() {
                "Cánh Composite".to_string()
            } else {
                tpl.name.trim().to_string()
            }
        } else {
            s.to_string()
        }
    };
    let door_type = if tpl.params.door_type.trim().is_empty() {
        "composite_phang".to_string()
    } else {
        tpl.params.door_type.trim().to_string()
    };

    let lock_edge_lines = if tpl.params.mark_lock_edge_disabled() {
        Vec::new()
    } else {
        build_lock_edge_lines(w, t, h)
    };

    let (mut skipped, grouped_chains, primitives) = group_cnc_shapes(&tpl.jobs, &tpl.shapes);
    let faces_count = if t > 0.001 { 2 } else { 1 };
    let mut cnc_created = 0usize;
    let mut cnc_subgroups = 0usize;

    for grp in &grouped_chains {
        for chain in &grp.chains {
            let valid_cnt = chain.iter().filter(|s| shape_is_valid_geometry(s)).count();
            if valid_cnt == 0 {
                skipped += chain.len();
            } else {
                cnc_created += chain.len();
                cnc_subgroups += faces_count;
            }
        }
    }
    for pr in &primitives {
        if shape_is_valid_geometry(&pr.shape) {
            cnc_created += 1;
            cnc_subgroups += faces_count;
        } else {
            skipped += 1;
        }
    }

    Ok(Door3DPlan {
        door_name,
        door_type,
        params: tpl.params.clone(),
        boxes,
        lock_edge_lines,
        grouped_chains,
        primitives,
        stats: BuildStats {
            width: w,
            height: h,
            thickness: t,
            cnc_created,
            cnc_subgroups,
            cnc_skipped: skipped,
            frame_built,
        },
    })
}
