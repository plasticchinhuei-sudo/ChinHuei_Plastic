//! CNC G-code (.nc) post-processor and nested sheet DXF exporter.

#![forbid(unsafe_code)]

use crate::settings::{CncProfile, CncTool};
use crate::toolpath::{SheetToolpathPlan, ToolpathMove};
use mn_nesting_engine::types::{LayoutOutput, SheetOutput};
use std::fmt::Write as _;

pub struct TemplateContext<'a> {
    pub tool: &'a CncTool,
    pub sheet_index: usize,
    pub material: &'a str,
    pub thickness: f64,
    pub side: &'a str,
    pub project: &'a str,
    pub machine: &'a str,
}

fn fmt_compact(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub fn expand_template(template: &str, ctx: &TemplateContext<'_>) -> String {
    let sheet_num = format!("{:03}", ctx.sheet_index.max(1));
    let tool_num = ctx.tool.numeric_code();
    let tool_full = ctx.tool.normalized_number();
    let mut text = template.replace("\r\n", "\n").replace('\r', "\n");
    let thickness_str = fmt_compact(ctx.thickness);
    let pairs = [
        ("[BR]", "\n"),
        ("[T]", tool_num.as_str()),
        ("[TOOL]", tool_full.as_str()),
        ("[S]", &fmt_compact(ctx.tool.speed)),
        ("[F]", &fmt_compact(ctx.tool.feed)),
        ("[D]", &fmt_compact(ctx.tool.diameter)),
        ("[SHEET]", sheet_num.as_str()),
        ("[Stt]", sheet_num.as_str()),
        ("[MATERIAL]", ctx.material),
        ("[Map]", ctx.material),
        ("[THICKNESS]", thickness_str.as_str()),
        ("[dt]", thickness_str.as_str()),
        ("[SIDE]", ctx.side),
        ("[PROJECT]", ctx.project),
        ("[MACHINE]", ctx.machine),
        ("[May]", ctx.machine),
    ];
    for (tok, val) in pairs {
        text = text.replace(tok, val);
    }
    text
}

pub fn emit_sheet_filename(plan: &SheetToolpathPlan, profile: &CncProfile) -> String {
    let raw_tpl = if profile.file_name.trim().is_empty() {
        "[SHEET]-[MATERIAL].nc"
    } else {
        profile.file_name.trim()
    };
    let tool = profile.primary_cut_tool();
    let ctx = TemplateContext {
        tool: &tool,
        sheet_index: plan.sheet_index,
        material: &plan.material,
        thickness: plan.thickness,
        side: plan.side.as_str(),
        project: "MN_Door",
        machine: &profile.name,
    };
    let expanded = expand_template(raw_tpl, &ctx);
    let mut safe: String = expanded
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    safe = safe.trim().to_string();
    if safe.is_empty() {
        safe = format!("Sheet_{:03}.nc", plan.sheet_index.max(1));
    }
    if !safe.to_ascii_lowercase().ends_with(".nc")
        && !safe.to_ascii_lowercase().ends_with(".tap")
        && !safe.to_ascii_lowercase().ends_with(".cnc")
    {
        safe.push_str(".nc");
    }
    if plan.side.is_bottom()
        && !raw_tpl.contains("[SIDE]")
        && !safe.to_ascii_uppercase().contains("BOTTOM")
    {
        if let Some(dot) = safe.rfind('.') {
            safe.insert_str(dot, "_BOTTOM");
        } else {
            safe.push_str("_BOTTOM");
        }
    }
    safe
}

pub fn emit_sheet_gcode(
    plan: &SheetToolpathPlan,
    profile: &CncProfile,
    project_name: &str,
) -> String {
    let mut out = String::with_capacity(8192);
    let primary_tool = profile.primary_cut_tool();
    let side_str = plan.side.as_str();
    let base_ctx = TemplateContext {
        tool: &primary_tool,
        sheet_index: plan.sheet_index,
        material: &plan.material,
        thickness: plan.thickness,
        side: side_str,
        project: project_name,
        machine: &profile.name,
    };

    let _ = writeln!(
        out,
        "(MN_Door CNC G-code | Tam {:03} | Mat: {} | Vat lieu: {} {}mm | May: {})",
        plan.sheet_index.max(1),
        side_str,
        plan.material,
        fmt_compact(plan.thickness),
        profile.name
    );
    let _ = writeln!(
        out,
        "(Kho van: {}x{}mm | Goc Z: {} | Goc XY: {})",
        fmt_compact(plan.board_width),
        fmt_compact(plan.board_height),
        profile.z_origin,
        profile.gcode_coordinate_origin
    );

    let header_raw = if plan.side.is_bottom() {
        if !profile.header_bottom.trim().is_empty() {
            profile.header_bottom.as_str()
        } else {
            profile.header_top.as_str()
        }
    } else {
        profile.header_top.as_str()
    };
    let header = if header_raw.trim().is_empty() {
        "G90 G54\nM05".to_string()
    } else {
        expand_template(header_raw, &base_ctx)
    };
    for line in header.lines() {
        let l = line.trim();
        if !l.is_empty() {
            let _ = writeln!(out, "{l}");
        }
    }

    let mut active_tool_code: Option<String> = None;
    let mut active_close: Option<String> = None;
    let mut last_x = f64::NAN;
    let mut last_y = f64::NAN;
    let mut last_z = f64::NAN;
    let mut last_f = f64::NAN;

    for op in &plan.operations {
        let code = op.tool.normalized_number();
        if active_tool_code.as_deref() != Some(code.as_str()) {
            if let Some(prev_close) = active_close.take() {
                let c = prev_close.trim();
                if !c.is_empty() {
                    let _ = writeln!(out, "{c}");
                }
            }
            let _ = writeln!(out, "G00 Z{:.3}", plan.z_levels.safe_z);
            last_z = plan.z_levels.safe_z;

            let t_ctx = TemplateContext {
                tool: &op.tool,
                sheet_index: plan.sheet_index,
                material: &plan.material,
                thickness: plan.thickness,
                side: side_str,
                project: project_name,
                machine: &profile.name,
            };
            let tc_tpl = if !op.tool.before.trim().is_empty() {
                op.tool.before.as_str()
            } else if !profile.tool_change_block.trim().is_empty() {
                profile.tool_change_block.as_str()
            } else {
                "T[T]\nG43 H[T]\nM03 S[S]"
            };
            let tc_block = expand_template(tc_tpl, &t_ctx);
            for line in tc_block.lines() {
                let l = line.trim();
                if !l.is_empty() {
                    let _ = writeln!(out, "{l}");
                }
            }
            active_tool_code = Some(code);
            active_close = Some(op.tool.close.clone());
            last_f = f64::NAN;
        }

        let _ = writeln!(
            out,
            "(STT {} | {} | {} | {})",
            op.stt,
            op.part_name,
            op.kind.label(),
            op.layer_name
        );

        for mv in &op.moves {
            match *mv {
                ToolpathMove::Rapid { x, y, z } => {
                    let mx = x + plan.origin_dx;
                    let my = y + plan.origin_dy;
                    let mut seg = String::from("G00");
                    let mut any = false;
                    if !last_x.is_finite() || (mx - last_x).abs() > 1e-4 {
                        let _ = write!(seg, " X{mx:.3}");
                        last_x = mx;
                        any = true;
                    }
                    if !last_y.is_finite() || (my - last_y).abs() > 1e-4 {
                        let _ = write!(seg, " Y{my:.3}");
                        last_y = my;
                        any = true;
                    }
                    if !last_z.is_finite() || (z - last_z).abs() > 1e-4 {
                        let _ = write!(seg, " Z{z:.3}");
                        last_z = z;
                        any = true;
                    }
                    if any {
                        let _ = writeln!(out, "{seg}");
                    }
                }
                ToolpathMove::Cut { x, y, z, feed } => {
                    let mx = x + plan.origin_dx;
                    let my = y + plan.origin_dy;
                    let mut seg = String::from("G01");
                    let mut any = false;
                    if !last_x.is_finite() || (mx - last_x).abs() > 1e-4 {
                        let _ = write!(seg, " X{mx:.3}");
                        last_x = mx;
                        any = true;
                    }
                    if !last_y.is_finite() || (my - last_y).abs() > 1e-4 {
                        let _ = write!(seg, " Y{my:.3}");
                        last_y = my;
                        any = true;
                    }
                    if !last_z.is_finite() || (z - last_z).abs() > 1e-4 {
                        let _ = write!(seg, " Z{z:.3}");
                        last_z = z;
                        any = true;
                    }
                    if !last_f.is_finite() || (feed - last_f).abs() > 0.5 {
                        let _ = write!(seg, " F{feed:.0}");
                        last_f = feed;
                        any = true;
                    }
                    if any {
                        let _ = writeln!(out, "{seg}");
                    }
                }
            }
        }
    }

    let _ = writeln!(out, "G00 Z{:.3}", plan.z_levels.safe_z);
    if let Some(prev_close) = active_close.take() {
        let c = prev_close.trim();
        if !c.is_empty() {
            let _ = writeln!(out, "{c}");
        }
    }

    let footer_raw = if plan.side.is_bottom() {
        if !profile.footer_bottom.trim().is_empty() {
            profile.footer_bottom.as_str()
        } else {
            profile.footer_top.as_str()
        }
    } else {
        profile.footer_top.as_str()
    };
    let footer = if footer_raw.trim().is_empty() {
        "M05\nG53Z-5.000\nM30".to_string()
    } else {
        expand_template(footer_raw, &base_ctx)
    };
    for line in footer.lines() {
        let l = line.trim();
        if !l.is_empty() {
            let _ = writeln!(out, "{l}");
        }
    }

    out
}

fn write_dxf_polyline(out: &mut String, layer: &str, pts: &[[f64; 2]], closed: bool) {
    if pts.len() < 2 {
        return;
    }
    let _ = writeln!(out, "0\nLWPOLYLINE\n8\n{layer}");
    let _ = writeln!(out, "90\n{}\n70\n{}", pts.len(), usize::from(closed));
    for p in pts {
        let _ = writeln!(out, "10\n{:.3}\n20\n{:.3}", p[0], p[1]);
    }
}

pub fn export_sheet_dxf(layout: &LayoutOutput, sheet: &SheetOutput) -> String {
    let mut out = String::with_capacity(8192);
    out.push_str("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n");
    out.push_str("0\nSECTION\n2\nENTITIES\n");

    let bw = layout.board_width.max(100.0);
    let bh = layout.board_height.max(100.0);
    write_dxf_polyline(
        &mut out,
        "MN_Sheet",
        &[[0.0, 0.0], [bw, 0.0], [bw, bh], [0.0, bh]],
        true,
    );

    for p in &sheet.placements {
        let contour: Vec<[f64; 2]> = if p.contour.len() >= 3 {
            p.contour.iter().map(|c| [p.x + c[0], p.y + c[1]]).collect()
        } else {
            let w = p.packed_width.max(p.width);
            let h = p.packed_height.max(p.height);
            vec![
                [p.x, p.y],
                [p.x + w, p.y],
                [p.x + w, p.y + h],
                [p.x, p.y + h],
            ]
        };
        write_dxf_polyline(&mut out, "MN_CanhCua", &contour, true);

        if let Some(layers) = p.draw_layers.as_ref() {
            for layer in layers {
                let lname = layer
                    .layer_name
                    .as_deref()
                    .or(layer.name.as_deref())
                    .unwrap_or("MN_Door_line");
                if let Some(paths) = layer.paths.as_ref() {
                    for dp in paths {
                        let pts: Vec<[f64; 2]> =
                            dp.points.iter().map(|c| [p.x + c[0], p.y + c[1]]).collect();
                        write_dxf_polyline(&mut out, lname, &pts, dp.closed.unwrap_or(false));
                    }
                }
            }
        }
    }

    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}
