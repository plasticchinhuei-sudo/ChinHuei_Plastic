//! Pure Rust CLI mirroring `mn_door_cli.rb` for `rust-anything app replay` verification.

#![forbid(unsafe_code)]

use mn_builder_export::{Box3D, build_door_geometry, compute_frame_boxes, group_cnc_shapes};
use mn_converter::{
    CadPrim, canonical_template_signature, clean_door_title, dedupe_shape_indices,
    dedupe_shapes_list, detect_cad_scale_to_mm, extract_cad_door_templates, parametrize_template,
    scale_cad_prims_2d,
};
use mn_door_model::{DoorParams, DoorTemplate, JobConfig, Shape};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;

#[derive(Serialize)]
struct FrameBoxesOut {
    ok: bool,
    frame_built: bool,
    boxes: Vec<Box3D>,
}

fn patch_shape_value(raw_shape: &mut Value, updated: &Shape) {
    let Some(obj) = raw_shape.as_object_mut() else {
        return;
    };
    if let Some(x1) = updated.x1
        && obj.contains_key("x1")
        && obj["x1"].as_f64() != Some(x1)
    {
        obj.insert("x1".into(), json!(x1));
    }
    if let Some(y1) = updated.y1
        && obj.contains_key("y1")
        && obj["y1"].as_f64() != Some(y1)
    {
        obj.insert("y1".into(), json!(y1));
    }
    if let Some(x2) = updated.x2
        && obj.contains_key("x2")
        && obj["x2"].as_f64() != Some(x2)
    {
        obj.insert("x2".into(), json!(x2));
    }
    if let Some(y2) = updated.y2
        && obj.contains_key("y2")
        && obj["y2"].as_f64() != Some(y2)
    {
        obj.insert("y2".into(), json!(y2));
    }
}

fn format_cad_template_ruby_json(tpl: &DoorTemplate) -> Value {
    let mut val = serde_json::to_value(tpl).unwrap_or(Value::Null);
    if let Some(p) = val.get_mut("params").and_then(|v| v.as_object_mut()) {
        // converter.rb constructs these 3 params as integer literals
        p.insert(
            "frameDepth".into(),
            json!(tpl.params.frame_depth.round() as i64),
        );
        p.insert(
            "casingWidth".into(),
            json!(tpl.params.casing_width.round() as i64),
        );
        p.insert(
            "rebateDepth".into(),
            json!(tpl.params.rebate_depth.round() as i64),
        );
    }
    val
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("");

    let mut raw_in = String::new();
    if std::io::stdin().read_to_string(&mut raw_in).is_err() {
        eprintln!("Failed to read stdin");
        std::process::exit(1);
    }

    let trimmed = raw_in.trim();
    let mut val: Value = if trimmed.is_empty() {
        json!({})
    } else {
        match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Invalid JSON: {e}");
                std::process::exit(1);
            }
        }
    };

    match cmd {
        "parametrize" => {
            let mut tpl: DoorTemplate = serde_json::from_value(val.clone()).unwrap_or_else(|e| {
                eprintln!("Bad template: {e}");
                std::process::exit(1);
            });
            parametrize_template(&mut tpl);
            if let Some(obj) = val.as_object_mut() {
                obj.insert(
                    "variables".into(),
                    serde_json::to_value(&tpl.variables).unwrap_or(json!([])),
                );
                if let Some(shapes_arr) = obj.get_mut("shapes").and_then(|s| s.as_array_mut()) {
                    for (raw_s, typed_s) in shapes_arr.iter_mut().zip(tpl.shapes.iter()) {
                        if let (Some(sobj), Some(f)) = (raw_s.as_object_mut(), &typed_s.formula) {
                            sobj.insert("formula".into(), Value::String(f.clone()));
                        }
                    }
                }
            }
            println!("{}", serde_json::to_string(&val).unwrap_or_default());
        }
        "dedupe-shapes" => {
            let w = val.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let raw_shapes = val
                .get("shapes")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let typed_shapes: Vec<Shape> = raw_shapes
                .iter()
                .filter_map(|s| serde_json::from_value(s.clone()).ok())
                .collect();
            let keep = dedupe_shape_indices(&typed_shapes, w);
            let out: Vec<Value> = keep.into_iter().map(|i| raw_shapes[i].clone()).collect();
            println!("{}", serde_json::to_string(&out).unwrap_or_default());
        }
        "dedupe-templates" => {
            let raw_tpls = val
                .get("templates")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let mut by_sig: HashMap<String, usize> = HashMap::new();
            let mut ordered: Vec<(Value, usize)> = Vec::new();
            for mut raw_t in raw_tpls {
                let Ok(mut typed_t) = serde_json::from_value::<DoorTemplate>(raw_t.clone()) else {
                    continue;
                };
                let cleaned = clean_door_title(&typed_t.name);
                if !cleaned.is_empty() {
                    typed_t.name = cleaned.clone();
                    if let Some(obj) = raw_t.as_object_mut() {
                        obj.insert("name".into(), Value::String(cleaned));
                    }
                }
                if let Some(shapes_arr) = raw_t.get("shapes").and_then(|v| v.as_array()).cloned() {
                    let typed_shapes: Vec<Shape> = shapes_arr
                        .iter()
                        .filter_map(|s| serde_json::from_value(s.clone()).ok())
                        .collect();
                    let keep = dedupe_shape_indices(&typed_shapes, typed_t.params.width);
                    let deduped_raw: Vec<Value> =
                        keep.into_iter().map(|i| shapes_arr[i].clone()).collect();
                    if let Some(obj) = raw_t.as_object_mut() {
                        obj.insert("shapes".into(), Value::Array(deduped_raw));
                    }
                }
                typed_t.shapes = dedupe_shapes_list(&typed_t.shapes, typed_t.params.width);
                let sig = canonical_template_signature(&typed_t);
                if let Some(&idx) = by_sig.get(&sig) {
                    ordered[idx].1 += 1;
                } else {
                    by_sig.insert(sig, ordered.len());
                    ordered.push((raw_t, 1));
                }
            }
            let out: Vec<Value> = ordered
                .into_iter()
                .map(|(mut tval, cnt)| {
                    if cnt > 1
                        && let Some(pobj) = tval.get_mut("params").and_then(|v| v.as_object_mut())
                    {
                        let note_str = pobj
                            .get("note")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        if !note_str.contains("giống nhau") {
                            let next_note = if note_str.is_empty() {
                                format!("×{cnt} cánh giống nhau")
                            } else {
                                format!("{note_str} · ×{cnt} cánh giống nhau")
                            };
                            pobj.insert("note".into(), Value::String(next_note));
                        }
                    }
                    tval
                })
                .collect();
            println!("{}", serde_json::to_string(&out).unwrap_or_default());
        }
        "cad-extract" => {
            let prims: Vec<CadPrim> = val
                .get("prims")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let base_name = val
                .get("base_name")
                .and_then(|v| v.as_str())
                .unwrap_or("CAD");
            let source_path = val
                .get("source_path")
                .and_then(|v| v.as_str())
                .unwrap_or("sample.dxf");
            let scale = detect_cad_scale_to_mm(&prims);
            let scaled = scale_cad_prims_2d(&prims, scale);
            let tpls = extract_cad_door_templates(&scaled, base_name, source_path, "2026-11-21");
            let tpls_val: Vec<Value> = tpls.iter().map(format_cad_template_ruby_json).collect();
            println!(
                "{}",
                serde_json::to_string(&json!({
                    "scale": scale,
                    "templates": tpls_val,
                }))
                .unwrap_or_default()
            );
        }
        "cnc-group" => {
            let jobs: BTreeMap<String, JobConfig> = val
                .get("jobs")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let raw_shapes = val
                .get("shapes")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let thickness = val.get("thickness").and_then(|v| v.as_f64()).unwrap_or(0.0);

            // Preserve original JSON Value per shape by matching id
            let mut raw_by_id: HashMap<String, Value> = HashMap::new();
            let mut typed_shapes = Vec::new();
            for rs in &raw_shapes {
                if let Ok(ts) = serde_json::from_value::<Shape>(rs.clone()) {
                    raw_by_id.insert(ts.id.clone(), rs.clone());
                    typed_shapes.push(ts);
                }
            }
            let (skipped, grouped_chains, primitives) = group_cnc_shapes(&jobs, &typed_shapes);

            let grouped_val: Vec<Value> = grouped_chains
                .into_iter()
                .map(|grp| {
                    let chains_val: Vec<Value> = grp
                        .chains
                        .into_iter()
                        .map(|chain| {
                            let segs_val: Vec<Value> = chain
                                .into_iter()
                                .map(|s| {
                                    if let Some(mut raw) = raw_by_id.get(&s.id).cloned() {
                                        patch_shape_value(&mut raw, &s);
                                        raw
                                    } else {
                                        serde_json::to_value(&s).unwrap_or(Value::Null)
                                    }
                                })
                                .collect();
                            Value::Array(segs_val)
                        })
                        .collect();
                    json!({
                        "layer": grp.layer,
                        "job": grp.job,
                        "make_face": grp.make_face,
                        "chains": chains_val,
                    })
                })
                .collect();

            let prims_val: Vec<Value> = primitives
                .into_iter()
                .map(|pr| {
                    let s_val = raw_by_id
                        .get(&pr.shape.id)
                        .cloned()
                        .unwrap_or_else(|| serde_json::to_value(&pr.shape).unwrap_or(Value::Null));
                    json!({
                        "layer": pr.layer,
                        "job": pr.job,
                        "make_face": pr.make_face,
                        "shape": s_val,
                    })
                })
                .collect();

            println!(
                "{}",
                serde_json::to_string(&json!({
                    "skipped": skipped,
                    "grouped_chains": grouped_val,
                    "primitives": prims_val,
                    "thickness": thickness,
                }))
                .unwrap_or_default()
            );
        }
        "frame-boxes" => {
            let params_val = if val.get("params").is_some_and(|p| p.is_object()) {
                val["params"].clone()
            } else {
                val
            };
            let params: DoorParams = serde_json::from_value(params_val).unwrap_or(DoorParams {
                width: 0.0,
                height: 0.0,
                thickness: 0.0,
                frame_depth: 0.0,
                frame_width: 0.0,
                casing_width: 0.0,
                rebate_depth: 0.0,
                gap: 0.0,
                ..Default::default()
            });
            match compute_frame_boxes(&params) {
                Ok((frame_built, boxes)) => {
                    let out = FrameBoxesOut {
                        ok: true,
                        frame_built,
                        boxes,
                    };
                    println!("{}", serde_json::to_string(&out).unwrap_or_default());
                }
                Err(msg) => {
                    println!(
                        "{}",
                        serde_json::to_string(&json!({ "ok": false, "message": msg }))
                            .unwrap_or_default()
                    );
                }
            }
        }
        "build-check" => {
            let tpl: DoorTemplate = serde_json::from_value(val).unwrap_or_else(|e| {
                eprintln!("Bad template: {e}");
                std::process::exit(1);
            });
            match build_door_geometry(&tpl) {
                Ok(plan) => println!("{}", serde_json::to_string(&plan.stats).unwrap_or_default()),
                Err(e) => {
                    println!(
                        "{}",
                        serde_json::to_string(&json!({ "ok": false, "message": e }))
                            .unwrap_or_default()
                    );
                }
            }
        }
        _ => {
            eprintln!("Unknown command: {cmd}");
            std::process::exit(2);
        }
    }
}
