//! Pure-Rust ASCII DXF CNC exporter and Wavefront 3D OBJ exporter.

#![forbid(unsafe_code)]

use crate::{Box3D, Door3DPlan, LEAF_LAYER_NAME, LOCK_MARK_LAYER_NAME};
use mn_door_model::Shape;
use mn_formula_rs::port::compute_arc_geometry_typed;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

fn write_dxf_line(out: &mut String, layer: &str, x1: f64, y1: f64, x2: f64, y2: f64) {
    let _ = writeln!(
        out,
        "  0\nLINE\n  8\n{layer}\n 10\n{x1:.4}\n 20\n{y1:.4}\n 30\n0.0\n 11\n{x2:.4}\n 21\n{y2:.4}\n 31\n0.0"
    );
}

fn write_dxf_circle(out: &mut String, layer: &str, cx: f64, cy: f64, r: f64) {
    let _ = writeln!(
        out,
        "  0\nCIRCLE\n  8\n{layer}\n 10\n{cx:.4}\n 20\n{cy:.4}\n 30\n0.0\n 40\n{r:.4}"
    );
}

fn norm_deg(mut deg: f64) -> f64 {
    deg %= 360.0;
    if deg < 0.0 {
        deg += 360.0;
    }
    deg
}

fn write_dxf_arc_from_bulge(
    out: &mut String,
    layer: &str,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    bulge: f64,
) {
    let Some(g) = compute_arc_geometry_typed(x1, y1, x2, y2, bulge) else {
        write_dxf_line(out, layer, x1, y1, x2, y2);
        return;
    };
    let a1 = g.a1.to_degrees();
    let a2 = g.a2.to_degrees();
    let amid = g.a_mid.to_degrees();
    let ccw_end = norm_deg(a2 - a1);
    let ccw_mid = norm_deg(amid - a1);
    let (start_deg, end_deg) = if ccw_mid <= ccw_end {
        (norm_deg(a1), norm_deg(a2))
    } else {
        (norm_deg(a2), norm_deg(a1))
    };
    let _ = writeln!(
        out,
        "  0\nARC\n  8\n{layer}\n 10\n{:.4}\n 20\n{:.4}\n 30\n0.0\n 40\n{:.4}\n 50\n{start_deg:.4}\n 51\n{end_deg:.4}",
        g.cx, g.cy, g.r
    );
}

fn write_dxf_shape(out: &mut String, layer: &str, s: &Shape) {
    match s.shape_type.as_str() {
        "line" => {
            let x1 = s.x1.unwrap_or(0.0);
            let y1 = s.y1.unwrap_or(0.0);
            let x2 = s.x2.unwrap_or(0.0);
            let y2 = s.y2.unwrap_or(0.0);
            if (x2 - x1).hypot(y2 - y1) >= 0.05 {
                write_dxf_line(out, layer, x1, y1, x2, y2);
            }
        }
        "arc" => {
            let x1 = s.x1.unwrap_or(0.0);
            let y1 = s.y1.unwrap_or(0.0);
            let x2 = s.x2.unwrap_or(0.0);
            let y2 = s.y2.unwrap_or(0.0);
            let b = s.bulge.unwrap_or(0.0);
            if (x2 - x1).hypot(y2 - y1) >= 0.05 {
                write_dxf_arc_from_bulge(out, layer, x1, y1, x2, y2, b);
            }
        }
        "rect" => {
            let x = s.x.unwrap_or(0.0);
            let y = s.y.unwrap_or(0.0);
            let w = s.w.unwrap_or(0.0);
            let h = s.h.unwrap_or(0.0);
            if w > 0.05 && h > 0.05 {
                let _ = writeln!(
                    out,
                    "  0\nLWPOLYLINE\n  8\n{layer}\n 90\n4\n 70\n1\n 10\n{x:.4}\n 20\n{y:.4}\n 10\n{:.4}\n 20\n{y:.4}\n 10\n{:.4}\n 20\n{:.4}\n 10\n{x:.4}\n 20\n{:.4}",
                    x + w,
                    x + w,
                    y + h,
                    y + h
                );
            }
        }
        "circle" => {
            let r = s.r.unwrap_or(0.0);
            if r > 0.05 {
                write_dxf_circle(out, layer, s.cx.unwrap_or(0.0), s.cy.unwrap_or(0.0), r);
            }
        }
        "point" => {
            let _ = writeln!(
                out,
                "  0\nPOINT\n  8\n{layer}\n 10\n{:.4}\n 20\n{:.4}\n 30\n0.0",
                s.x.unwrap_or(0.0),
                s.y.unwrap_or(0.0)
            );
        }
        _ => {}
    }
}

pub fn export_cnc_dxf(plan: &Door3DPlan) -> String {
    let mut layers = BTreeSet::new();
    layers.insert("0".to_string());
    layers.insert(LEAF_LAYER_NAME.to_string());
    if !plan.lock_edge_lines.is_empty() {
        layers.insert(LOCK_MARK_LAYER_NAME.to_string());
    }
    for grp in &plan.grouped_chains {
        layers.insert(grp.layer.clone());
    }
    for pr in &plan.primitives {
        layers.insert(pr.layer.clone());
    }

    let mut out = String::with_capacity(16 * 1024);
    let _ = writeln!(
        out,
        "  0\nSECTION\n  2\nHEADER\n  9\n$INSUNITS\n 70\n4\n  0\nENDSEC"
    );
    let _ = writeln!(
        out,
        "  0\nSECTION\n  2\nTABLES\n  0\nTABLE\n  2\nLAYER\n 70\n{}",
        layers.len()
    );
    for l in &layers {
        let color = if l == LOCK_MARK_LAYER_NAME {
            1
        } else if l == LEAF_LAYER_NAME {
            7
        } else if l.contains("_in_") {
            3
        } else if l.contains("_pocket_") {
            6
        } else {
            4
        };
        let _ = writeln!(
            out,
            "  0\nLAYER\n  2\n{l}\n 70\n0\n 62\n{color}\n  6\nCONTINUOUS"
        );
    }
    let _ = writeln!(out, "  0\nENDTAB\n  0\nENDSEC");
    let _ = writeln!(out, "  0\nSECTION\n  2\nENTITIES");

    // 1. Leaf outline
    let w = plan.params.width;
    let h = plan.params.height;
    write_dxf_line(&mut out, LEAF_LAYER_NAME, 0.0, 0.0, w, 0.0);
    write_dxf_line(&mut out, LEAF_LAYER_NAME, w, 0.0, w, h);
    write_dxf_line(&mut out, LEAF_LAYER_NAME, w, h, 0.0, h);
    write_dxf_line(&mut out, LEAF_LAYER_NAME, 0.0, h, 0.0, 0.0);

    // 2. Lock edge marker lines (y == 0)
    for ln in &plan.lock_edge_lines {
        if ln.y1.abs() < 0.01 && ln.y2.abs() < 0.01 {
            write_dxf_line(&mut out, LOCK_MARK_LAYER_NAME, ln.x1, ln.z1, ln.x2, ln.z2);
        }
    }

    // 4. Grouped CNC chains & primitives
    for grp in &plan.grouped_chains {
        for chain in &grp.chains {
            for s in chain {
                write_dxf_shape(&mut out, &grp.layer, s);
            }
        }
    }
    for pr in &plan.primitives {
        write_dxf_shape(&mut out, &pr.layer, &pr.shape);
    }

    let _ = writeln!(out, "  0\nENDSEC\n  0\nEOF");
    out
}

pub fn write_cnc_dxf(plan: &Door3DPlan, path: &Path) -> Result<(), String> {
    let text = export_cnc_dxf(plan);
    fs::write(path, text.as_bytes())
        .map_err(|e| format!("Lỗi ghi file DXF {}: {e}", path.display()))
}

fn append_obj_box(out: &mut String, v_offset: &mut usize, b: &Box3D) {
    let x0 = b.x;
    let y0 = b.y;
    let z0 = b.z;
    let x1 = b.x + b.dx;
    let y1 = b.y + b.dy;
    let z1 = b.z + b.dz;

    let verts = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    for v in verts {
        let _ = writeln!(out, "v {:.4} {:.4} {:.4}", v[0], v[1], v[2]);
    }
    let o = *v_offset;
    let faces = [
        [o + 1, o + 3, o + 2],
        [o + 1, o + 4, o + 3],
        [o + 5, o + 6, o + 7],
        [o + 5, o + 7, o + 8],
        [o + 1, o + 2, o + 6],
        [o + 1, o + 6, o + 5],
        [o + 4, o + 7, o + 3],
        [o + 4, o + 8, o + 7],
        [o + 1, o + 5, o + 8],
        [o + 1, o + 8, o + 4],
        [o + 2, o + 3, o + 7],
        [o + 2, o + 7, o + 6],
    ];
    for f in faces {
        let _ = writeln!(out, "f {} {} {}", f[0], f[1], f[2]);
    }
    *v_offset += 8;
}

fn append_obj_shape_on_y(out: &mut String, v_offset: &mut usize, s: &Shape, y_mm: f64) {
    match s.shape_type.as_str() {
        "line" => {
            let x1 = s.x1.unwrap_or(0.0);
            let z1 = s.y1.unwrap_or(0.0);
            let x2 = s.x2.unwrap_or(0.0);
            let z2 = s.y2.unwrap_or(0.0);
            let _ = writeln!(out, "v {x1:.4} {y_mm:.4} {z1:.4}");
            let _ = writeln!(out, "v {x2:.4} {y_mm:.4} {z2:.4}");
            let _ = writeln!(out, "l {} {}", *v_offset + 1, *v_offset + 2);
            *v_offset += 2;
        }
        "rect" => {
            let x = s.x.unwrap_or(0.0);
            let z = s.y.unwrap_or(0.0);
            let w = s.w.unwrap_or(0.0);
            let h = s.h.unwrap_or(0.0);
            let _ = writeln!(out, "v {x:.4} {y_mm:.4} {z:.4}");
            let _ = writeln!(out, "v {:.4} {y_mm:.4} {z:.4}", x + w);
            let _ = writeln!(out, "v {:.4} {y_mm:.4} {:.4}", x + w, z + h);
            let _ = writeln!(out, "v {x:.4} {y_mm:.4} {:.4}", z + h);
            let o = *v_offset;
            let _ = writeln!(out, "l {} {} {} {} {}", o + 1, o + 2, o + 3, o + 4, o + 1);
            *v_offset += 4;
        }
        "circle" => {
            let cx = s.cx.unwrap_or(0.0);
            let cz = s.cy.unwrap_or(0.0);
            let r = s.r.unwrap_or(0.0);
            if r <= 0.05 {
                return;
            }
            let segs = 32usize;
            for i in 0..segs {
                let ang = (i as f64) * std::f64::consts::TAU / (segs as f64);
                let px = cx + r * ang.cos();
                let pz = cz + r * ang.sin();
                let _ = writeln!(out, "v {px:.4} {y_mm:.4} {pz:.4}");
            }
            let o = *v_offset;
            let mut line = String::from("l");
            for i in 0..segs {
                let _ = write!(line, " {}", o + i + 1);
            }
            let _ = writeln!(line, " {}", o + 1);
            out.push_str(&line);
            *v_offset += segs;
        }
        "arc" => {
            let x1 = s.x1.unwrap_or(0.0);
            let z1 = s.y1.unwrap_or(0.0);
            let x2 = s.x2.unwrap_or(0.0);
            let z2 = s.y2.unwrap_or(0.0);
            let bulge = s.bulge.unwrap_or(0.0);
            if let Some(g) = compute_arc_geometry_typed(x1, z1, x2, z2, bulge) {
                let norm = |a: f64| {
                    let tau = std::f64::consts::TAU;
                    ((a % tau) + tau) % tau
                };
                let ccw_end = norm(g.a2 - g.a1);
                let ccw_mid = norm(g.a_mid - g.a1);
                let (sa, span) = if ccw_mid <= ccw_end {
                    (g.a1, ccw_end)
                } else {
                    (g.a2, norm(g.a1 - g.a2))
                };
                let segs = 24usize;
                for i in 0..=segs {
                    let ang = sa + span * (i as f64) / (segs as f64);
                    let px = g.cx + g.r * ang.cos();
                    let pz = g.cy + g.r * ang.sin();
                    let _ = writeln!(out, "v {px:.4} {y_mm:.4} {pz:.4}");
                }
                let o = *v_offset;
                let mut line = String::from("l");
                for i in 0..=segs {
                    let _ = write!(line, " {}", o + i + 1);
                }
                out.push_str(&line);
                out.push('\n');
                *v_offset += segs + 1;
            } else {
                let _ = writeln!(out, "v {x1:.4} {y_mm:.4} {z1:.4}");
                let _ = writeln!(out, "v {x2:.4} {y_mm:.4} {z2:.4}");
                let _ = writeln!(out, "l {} {}", *v_offset + 1, *v_offset + 2);
                *v_offset += 2;
            }
        }
        _ => {}
    }
}

pub fn export_door_obj(plan: &Door3DPlan) -> String {
    let mut out = String::with_capacity(16 * 1024);
    let _ = writeln!(out, "# MN_Door Pure Rust 3D OBJ Export");
    let _ = writeln!(out, "# Door: {} ({})", plan.door_name, plan.door_type);
    let mut v_offset = 0usize;

    for b in &plan.boxes {
        let _ = writeln!(out, "o {}_{}", b.layer, b.role);
        append_obj_box(&mut out, &mut v_offset, b);
    }

    if !plan.lock_edge_lines.is_empty() {
        let _ = writeln!(out, "o {LOCK_MARK_LAYER_NAME}");
        for ln in &plan.lock_edge_lines {
            let _ = writeln!(out, "v {:.4} {:.4} {:.4}", ln.x1, ln.y1, ln.z1);
            let _ = writeln!(out, "v {:.4} {:.4} {:.4}", ln.x2, ln.y2, ln.z2);
            let _ = writeln!(out, "l {} {}", v_offset + 1, v_offset + 2);
            v_offset += 2;
        }
    }

    let mut faces_y = vec![0.0];
    if plan.params.thickness > 0.001 {
        faces_y.push(plan.params.thickness);
    }

    for &y_mm in &faces_y {
        let side = if y_mm == 0.0 { "front" } else { "back" };
        for (g_idx, grp) in plan.grouped_chains.iter().enumerate() {
            let _ = writeln!(out, "o {}_{side}_chain_{}", grp.layer, g_idx + 1);
            for chain in &grp.chains {
                for s in chain {
                    append_obj_shape_on_y(&mut out, &mut v_offset, s, y_mm);
                }
            }
        }
        for (p_idx, pr) in plan.primitives.iter().enumerate() {
            let _ = writeln!(out, "o {}_{side}_prim_{}", pr.layer, p_idx + 1);
            append_obj_shape_on_y(&mut out, &mut v_offset, &pr.shape, y_mm);
        }
    }

    out
}

pub fn write_door_obj(plan: &Door3DPlan, path: &Path) -> Result<(), String> {
    let text = export_door_obj(plan);
    fs::write(path, text.as_bytes())
        .map_err(|e| format!("Lỗi ghi file OBJ {}: {e}", path.display()))
}
