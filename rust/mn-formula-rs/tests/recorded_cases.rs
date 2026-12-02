use mn_formula_rs::{js, port};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

const FLOAT_TOL: f64 = 1e-6;

fn approx_f64(actual: f64, expected: f64) -> bool {
    if actual.is_nan() && expected.is_nan() {
        return true;
    }
    if actual.is_infinite() && expected.is_infinite() {
        return actual.is_sign_positive() == expected.is_sign_positive();
    }
    if actual == 0.0 && expected == 0.0 {
        return true;
    }
    let scale = actual.abs().max(expected.abs()).max(1.0);
    (actual - expected).abs() <= FLOAT_TOL * scale
}

fn json_eq_with_tol(actual: &Value, expected: &Value) -> bool {
    if let (Some(a), Some(e)) = (js::as_number(actual), js::as_number(expected)) {
        return approx_f64(a, e);
    }
    match (actual, expected) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::String(a), Value::String(b)) => {
            if a == b {
                return true;
            }
            if let (Ok(ja), Ok(jb)) = (
                serde_json::from_str::<Value>(a),
                serde_json::from_str::<Value>(b),
            ) && (ja.is_object() || ja.is_array())
            {
                return json_eq_with_tol(&ja, &jb);
            }
            false
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| json_eq_with_tol(x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.get(k).is_some_and(|bv| json_eq_with_tol(v, bv)))
        }
        _ => false,
    }
}

fn run_case(fn_name: &str, args: &[Value]) -> Result<Value, String> {
    match fn_name {
        "evaluateFormula" => port::evaluate_formula(args[0].clone(), args[1].clone()),
        "stripVnAccents" => port::strip_vn_accents(args[0].clone()),
        "fmtJobDepth" => port::fmt_job_depth(args[0].clone()),
        "parseToolSpec" => port::parse_tool_spec(args[0].clone()),
        "buildMnDesignLayerName" => {
            port::build_mn_design_layer_name(args[0].clone(), args[1].clone(), args[2].clone())
        }
        "computeArcGeometry" => port::compute_arc_geometry(
            args[0].clone(),
            args[1].clone(),
            args[2].clone(),
            args[3].clone(),
            args[4].clone(),
        ),
        "calcBulge" => port::calc_bulge(
            args[0].clone(),
            args[1].clone(),
            args[2].clone(),
            args[3].clone(),
            args[4].clone(),
            args[5].clone(),
        ),
        "segIntersectsBox" => port::seg_intersects_box(
            args[0].clone(),
            args[1].clone(),
            args[2].clone(),
            args[3].clone(),
            args[4].clone(),
            args[5].clone(),
            args[6].clone(),
            args[7].clone(),
        ),
        "distToSegment" => port::dist_to_segment(
            args[0].clone(),
            args[1].clone(),
            args[2].clone(),
            args[3].clone(),
            args[4].clone(),
            args[5].clone(),
        ),
        other => Err(format!("unknown fn: {other}")),
    }
}

#[test]
fn replay_all_recorded_js_cases() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let path = manifest_dir.join("cases.jsonl");
    let content = fs::read_to_string(&path).expect("cases.jsonl exists");
    let mut total = 0usize;
    let mut failures = Vec::new();

    for (line_idx, line) in content.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        total += 1;
        let rec: Value = serde_json::from_str(line).expect("valid json line");
        let fn_name = rec["fn"].as_str().expect("fn name");
        let args = rec["args"].as_array().expect("args array");
        let actual = run_case(fn_name, args);

        if rec.get("error").is_some() {
            if actual.is_ok() {
                failures.push(format!(
                    "line {}: {fn_name}({args:?}) expected error {:?}, got Ok({:?})",
                    line_idx + 1,
                    rec["error"],
                    actual
                ));
            }
        } else {
            let expected = &rec["ok"];
            match actual {
                Ok(ref val) if json_eq_with_tol(val, expected) => {}
                Ok(ref val) => {
                    failures.push(format!(
                        "line {}: {fn_name}({args:?}) expected {expected:?}, got {val:?}",
                        line_idx + 1
                    ));
                }
                Err(ref err) => {
                    failures.push(format!(
                        "line {}: {fn_name}({args:?}) expected {expected:?}, got Err({err})",
                        line_idx + 1
                    ));
                }
            }
        }
    }

    assert!(total >= 690, "expected >= 690 recorded cases, got {total}");
    assert!(
        failures.is_empty(),
        "{} / {total} recorded cases mismatched:\n{}",
        failures.len(),
        failures
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
