//! Pure Rust ASCII DXF reader producing 2D CAD primitives for `mn-converter`.

#![forbid(unsafe_code)]

use crate::CadPrim;
use std::collections::HashMap;
use std::f64::consts::PI;

#[derive(Debug, Clone)]
struct DxfPair {
    code: i32,
    val: String,
}

fn parse_pairs(content: &str) -> Vec<DxfPair> {
    let lines: Vec<&str> = content.lines().collect();
    let mut pairs = Vec::with_capacity(lines.len() / 2);
    let mut i = 0;
    while i + 1 < lines.len() {
        if let Ok(code) = lines[i].trim().parse::<i32>() {
            pairs.push(DxfPair {
                code,
                val: lines[i + 1].trim().to_string(),
            });
        }
        i += 2;
    }
    pairs
}

fn push_lwpoly_prims(
    verts: &[(f64, f64, f64)],
    closed: bool,
    layer: &str,
    blk: &str,
    out: &mut Vec<CadPrim>,
) {
    if verts.len() < 2 {
        return;
    }
    let seg_count = if closed { verts.len() } else { verts.len() - 1 };
    for idx in 0..seg_count {
        let (x1, y1, bulge) = verts[idx];
        let (x2, y2, _) = verts[(idx + 1) % verts.len()];
        let dx = x2 - x1;
        let dy = y2 - y1;
        let chord = dx.hypot(dy);
        if chord < 1e-4 {
            continue;
        }
        if bulge.abs() < 1e-5 {
            out.push(CadPrim::Line {
                x1,
                y1,
                x2,
                y2,
                layer: layer.into(),
                blk: blk.into(),
            });
        } else {
            // DXF bulge = tan(theta / 4). MN_Door sagitta = bulge_dxf * chord / 2 (with right-hand normal).
            // In DXF, positive bulge bulges to the RIGHT of segment p1->p2, i.e. along (dy, -dx).
            let theta = 4.0 * bulge.atan();
            let sagitta = (chord * 0.5) * bulge.abs();
            let r = (chord * chord) / (8.0 * sagitta) + sagitta * 0.5;
            let mx_mid = (x1 + x2) * 0.5;
            let my_mid = (y1 + y2) * 0.5;
            let ux = dy / chord;
            let uy = -dx / chord;
            let sign = if bulge >= 0.0 { 1.0 } else { -1.0 };
            let mx = mx_mid + ux * sign * sagitta;
            let my = my_mid + uy * sign * sagitta;
            let dist_c = (r - sagitta) * if theta.abs() > PI { -1.0 } else { 1.0 };
            let cx = mx_mid - ux * sign * dist_c;
            let cy = my_mid - uy * sign * dist_c;
            out.push(CadPrim::Arc {
                x1,
                y1,
                x2,
                y2,
                mx,
                my,
                cx,
                cy,
                r,
                layer: layer.into(),
                blk: blk.into(),
            });
        }
    }
}

fn transform_prim(
    p: &CadPrim,
    ix: f64,
    iy: f64,
    sx: f64,
    sy: f64,
    rot_deg: f64,
    blk: &str,
) -> CadPrim {
    let rad = rot_deg.to_radians();
    let (sin_r, cos_r) = rad.sin_cos();
    let xform = |px: f64, py: f64| -> (f64, f64) {
        let lx = px * sx;
        let ly = py * sy;
        (ix + lx * cos_r - ly * sin_r, iy + lx * sin_r + ly * cos_r)
    };
    let s_avg = (sx.abs() + sy.abs()) * 0.5;
    match p {
        CadPrim::Line {
            x1,
            y1,
            x2,
            y2,
            layer,
            ..
        } => {
            let (nx1, ny1) = xform(*x1, *y1);
            let (nx2, ny2) = xform(*x2, *y2);
            CadPrim::Line {
                x1: nx1,
                y1: ny1,
                x2: nx2,
                y2: ny2,
                layer: layer.clone(),
                blk: blk.to_string(),
            }
        }
        CadPrim::Circle {
            cx, cy, r, layer, ..
        } => {
            let (ncx, ncy) = xform(*cx, *cy);
            CadPrim::Circle {
                cx: ncx,
                cy: ncy,
                r: r * s_avg,
                layer: layer.clone(),
                blk: blk.to_string(),
            }
        }
        CadPrim::Arc {
            x1,
            y1,
            x2,
            y2,
            mx,
            my,
            cx,
            cy,
            r,
            layer,
            ..
        } => {
            let (nx1, ny1) = xform(*x1, *y1);
            let (nx2, ny2) = xform(*x2, *y2);
            let (nmx, nmy) = xform(*mx, *my);
            let (ncx, ncy) = xform(*cx, *cy);
            CadPrim::Arc {
                x1: nx1,
                y1: ny1,
                x2: nx2,
                y2: ny2,
                mx: nmx,
                my: nmy,
                cx: ncx,
                cy: ncy,
                r: r * s_avg,
                layer: layer.clone(),
                blk: blk.to_string(),
            }
        }
    }
}

fn parse_entity_slice(
    pairs: &[DxfPair],
    blk_name: &str,
    blocks: &HashMap<String, (f64, f64, Vec<CadPrim>)>,
) -> Vec<CadPrim> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < pairs.len() {
        if pairs[i].code != 0 {
            i += 1;
            continue;
        }
        let etype = pairs[i].val.to_ascii_uppercase();
        i += 1;
        let start = i;
        while i < pairs.len() && pairs[i].code != 0 {
            i += 1;
        }
        let props = &pairs[start..i];
        let mut layer = String::from("0");
        for p in props {
            if p.code == 8 {
                layer = p.val.clone();
            }
        }

        match etype.as_str() {
            "LINE" => {
                let (mut x1, mut y1, mut x2, mut y2) = (0.0, 0.0, 0.0, 0.0);
                for p in props {
                    match p.code {
                        10 => x1 = p.val.parse().unwrap_or(0.0),
                        20 => y1 = p.val.parse().unwrap_or(0.0),
                        11 => x2 = p.val.parse().unwrap_or(0.0),
                        21 => y2 = p.val.parse().unwrap_or(0.0),
                        _ => {}
                    }
                }
                out.push(CadPrim::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    layer,
                    blk: blk_name.into(),
                });
            }
            "CIRCLE" => {
                let (mut cx, mut cy, mut r) = (0.0, 0.0, 0.0);
                for p in props {
                    match p.code {
                        10 => cx = p.val.parse().unwrap_or(0.0),
                        20 => cy = p.val.parse().unwrap_or(0.0),
                        40 => r = p.val.parse().unwrap_or(0.0),
                        _ => {}
                    }
                }
                if r > 0.0 {
                    out.push(CadPrim::Circle {
                        cx,
                        cy,
                        r,
                        layer,
                        blk: blk_name.into(),
                    });
                }
            }
            "ARC" => {
                let (mut cx, mut cy, mut r, mut a1, mut a2) =
                    (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
                for p in props {
                    match p.code {
                        10 => cx = p.val.parse().unwrap_or(0.0),
                        20 => cy = p.val.parse().unwrap_or(0.0),
                        40 => r = p.val.parse().unwrap_or(0.0),
                        50 => a1 = p.val.parse().unwrap_or(0.0),
                        51 => a2 = p.val.parse().unwrap_or(0.0),
                        _ => {}
                    }
                }
                if r > 0.0 {
                    let r1 = a1.to_radians();
                    let mut span = a2 - a1;
                    while span <= 0.0 {
                        span += 360.0;
                    }
                    let r2 = (a1 + span).to_radians();
                    let rm = (a1 + span * 0.5).to_radians();
                    out.push(CadPrim::Arc {
                        x1: cx + r * r1.cos(),
                        y1: cy + r * r1.sin(),
                        x2: cx + r * r2.cos(),
                        y2: cy + r * r2.sin(),
                        mx: cx + r * rm.cos(),
                        my: cy + r * rm.sin(),
                        cx,
                        cy,
                        r,
                        layer,
                        blk: blk_name.into(),
                    });
                }
            }
            "LWPOLYLINE" => {
                let mut closed = false;
                let mut verts: Vec<(f64, f64, f64)> = Vec::new();
                let mut cur_x: Option<f64> = None;
                let mut cur_y: Option<f64> = None;
                let mut cur_bulge = 0.0;
                for p in props {
                    match p.code {
                        70 => {
                            let flags: i32 = p.val.parse().unwrap_or(0);
                            closed = (flags & 1) != 0;
                        }
                        10 => {
                            if let (Some(x), Some(y)) = (cur_x.take(), cur_y.take()) {
                                verts.push((x, y, cur_bulge));
                                cur_bulge = 0.0;
                            }
                            cur_x = p.val.parse().ok();
                        }
                        20 => cur_y = p.val.parse().ok(),
                        42 => cur_bulge = p.val.parse().unwrap_or(0.0),
                        _ => {}
                    }
                }
                if let (Some(x), Some(y)) = (cur_x, cur_y) {
                    verts.push((x, y, cur_bulge));
                }
                push_lwpoly_prims(&verts, closed, &layer, blk_name, &mut out);
            }
            "POLYLINE" => {
                let mut closed = false;
                for p in props {
                    if p.code == 70 {
                        closed = (p.val.parse::<i32>().unwrap_or(0) & 1) != 0;
                    }
                }
                let mut verts = Vec::new();
                while i < pairs.len() {
                    if pairs[i].code != 0 {
                        i += 1;
                        continue;
                    }
                    let sub = pairs[i].val.to_ascii_uppercase();
                    i += 1;
                    let sub_start = i;
                    while i < pairs.len() && pairs[i].code != 0 {
                        i += 1;
                    }
                    if sub == "SEQEND" {
                        break;
                    }
                    if sub == "VERTEX" {
                        let (mut x, mut y, mut b) = (0.0, 0.0, 0.0);
                        for sp in &pairs[sub_start..i] {
                            match sp.code {
                                10 => x = sp.val.parse().unwrap_or(0.0),
                                20 => y = sp.val.parse().unwrap_or(0.0),
                                42 => b = sp.val.parse().unwrap_or(0.0),
                                _ => {}
                            }
                        }
                        verts.push((x, y, b));
                    }
                }
                push_lwpoly_prims(&verts, closed, &layer, blk_name, &mut out);
            }
            "INSERT" => {
                let mut name = String::new();
                let (mut ix, mut iy, mut sx, mut sy, mut rot) = (0.0, 0.0, 1.0, 1.0, 0.0);
                for p in props {
                    match p.code {
                        2 => name = p.val.clone(),
                        10 => ix = p.val.parse().unwrap_or(0.0),
                        20 => iy = p.val.parse().unwrap_or(0.0),
                        41 => sx = p.val.parse().unwrap_or(1.0),
                        42 => sy = p.val.parse().unwrap_or(1.0),
                        50 => rot = p.val.parse().unwrap_or(0.0),
                        _ => {}
                    }
                }
                if let Some((bx, by, bprims)) = blocks.get(&name) {
                    for bp in bprims {
                        let shifted = transform_prim(bp, -bx, -by, 1.0, 1.0, 0.0, &name);
                        out.push(transform_prim(&shifted, ix, iy, sx, sy, rot, &name));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

pub fn parse_dxf_primitives(dxf_text: &str) -> Vec<CadPrim> {
    let pairs = parse_pairs(dxf_text);
    let mut blocks: HashMap<String, (f64, f64, Vec<CadPrim>)> = HashMap::new();
    let mut entities_start: Option<usize> = None;
    let mut entities_end: usize = pairs.len();

    let mut i = 0;
    while i < pairs.len() {
        if pairs[i].code == 0
            && pairs[i].val.eq_ignore_ascii_case("SECTION")
            && i + 1 < pairs.len()
            && pairs[i + 1].code == 2
        {
            let sec = pairs[i + 1].val.to_ascii_uppercase();
            let sec_body = i + 2;
            let mut j = sec_body;
            while j < pairs.len()
                && !(pairs[j].code == 0 && pairs[j].val.eq_ignore_ascii_case("ENDSEC"))
            {
                j += 1;
            }
            if sec == "BLOCKS" {
                let mut b = sec_body;
                while b < j {
                    if pairs[b].code == 0 && pairs[b].val.eq_ignore_ascii_case("BLOCK") {
                        b += 1;
                        let mut bname = String::new();
                        let (mut bx, mut by) = (0.0, 0.0);
                        while b < j && pairs[b].code != 0 {
                            match pairs[b].code {
                                2 => bname = pairs[b].val.clone(),
                                10 => bx = pairs[b].val.parse().unwrap_or(0.0),
                                20 => by = pairs[b].val.parse().unwrap_or(0.0),
                                _ => {}
                            }
                            b += 1;
                        }
                        let body_start = b;
                        while b < j
                            && !(pairs[b].code == 0 && pairs[b].val.eq_ignore_ascii_case("ENDBLK"))
                        {
                            b += 1;
                        }
                        if !bname.is_empty() {
                            let bprims = parse_entity_slice(&pairs[body_start..b], &bname, &blocks);
                            blocks.insert(bname, (bx, by, bprims));
                        }
                    } else {
                        b += 1;
                    }
                }
            } else if sec == "ENTITIES" {
                entities_start = Some(sec_body);
                entities_end = j;
            }
            i = j + 1;
            continue;
        }
        i += 1;
    }

    if let Some(st) = entities_start {
        parse_entity_slice(&pairs[st..entities_end], "", &blocks)
    } else {
        Vec::new()
    }
}
