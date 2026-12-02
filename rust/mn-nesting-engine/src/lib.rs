#![allow(clippy::all, dead_code, unused_variables, unused_imports, unused_mut)]

pub mod engine;
pub mod types;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use types::{JobInput, LayoutOutput, ProgressOutput, ResultOutput};

fn fmt_elapsed(secs: f64) -> String {
    if secs >= 60.0 {
        let m = (secs / 60.0).floor() as u64;
        let rem = secs % 60.0;
        format!("{m}p {rem:.1}s")
    } else {
        format!("{secs:.2} giây")
    }
}

pub fn run_nesting_job<F>(
    job_input: &JobInput,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> ResultOutput
where
    F: FnMut(ProgressOutput, Option<Vec<LayoutOutput>>),
{
    types::clear_room_registry();

    let start_time = Instant::now();
    let total_materials = job_input.materials.len();
    let mut current_layouts: Vec<LayoutOutput> = Vec::with_capacity(total_materials);

    on_progress(
        ProgressOutput {
            running: true,
            overall_percent: 10.0,
            optimization_iteration: 1,
            optimization_total: total_materials.max(1),
            message: "Đang nén và tối ưu hóa diện tích phôi...".to_string(),
        },
        None,
    );

    for (mat_idx, material_state) in job_input.materials.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            let res = ResultOutput {
                ok: false,
                layouts: vec![],
                population_total: 0,
                message: "Đã dừng tiến trình Nesting.".to_string(),
                cancelled: true,
            };
            on_progress(
                ProgressOutput {
                    running: false,
                    overall_percent: 0.0,
                    optimization_iteration: mat_idx,
                    optimization_total: total_materials,
                    message: res.message.clone(),
                },
                None,
            );
            return res;
        }

        let mat_raw = material_state.material.as_deref().unwrap_or("");
        let mat_label = if mat_raw.is_empty()
            || mat_raw.contains("__MNROOM")
            || mat_raw.contains("__MNOPT")
        {
            String::new()
        } else {
            format!(" ({mat_raw})")
        };
        let base_pct = ((mat_idx as f64) / (total_materials.max(1) as f64)) * 80.0 + 15.0;

        on_progress(
            ProgressOutput {
                running: true,
                overall_percent: base_pct.clamp(15.0, 95.0),
                optimization_iteration: mat_idx + 1,
                optimization_total: total_materials,
                message: format!(
                    "Đang phân tích & xếp nhóm {}/{}{}...",
                    mat_idx + 1,
                    total_materials,
                    mat_label
                ),
            },
            None,
        );

        let prev_layouts_base = current_layouts.clone();
        let mut last_prev_ms: u128 = 0;
        let mut last_prog_ms: u128 = 0;

        let final_mat_layout = engine::optimize_material_layout(
            material_state,
            |phase, local_pct, iter, total, layout_variant| {
                let mat_slice = 80.0 / (total_materials.max(1) as f64);
                let pct = (base_pct + (local_pct / 100.0) * mat_slice).clamp(15.0, 95.0);
                let now_ms = start_time.elapsed().as_millis();
                let is_milestone = total > 0 || iter <= 1;

                let preview_opt = if is_milestone
                    || last_prev_ms == 0
                    || now_ms.saturating_sub(last_prev_ms) >= 300
                {
                    last_prev_ms = now_ms;
                    let mut prev_layouts = prev_layouts_base.clone();
                    prev_layouts.push(layout_variant.clone());
                    Some(prev_layouts)
                } else {
                    None
                };

                if preview_opt.is_some()
                    || is_milestone
                    || last_prog_ms == 0
                    || now_ms.saturating_sub(last_prog_ms) >= 120
                {
                    last_prog_ms = now_ms;
                    let cur_elapsed = start_time.elapsed().as_secs_f64();
                    let time_str = fmt_elapsed(cur_elapsed);
                    let iter_str = if total > 0 {
                        format!("chiến lược {iter}/{total}")
                    } else {
                        format!("tấm {iter}")
                    };
                    on_progress(
                        ProgressOutput {
                            running: true,
                            overall_percent: pct,
                            optimization_iteration: iter,
                            optimization_total: total,
                            message: format!("Đang {phase} ({iter_str}, {time_str})..."),
                        },
                        preview_opt,
                    );
                }
            },
        );

        current_layouts.push(final_mat_layout);
    }

    let elapsed = start_time.elapsed().as_secs_f64();
    let total_sheets: usize = current_layouts.iter().map(|l| l.sheets.len()).sum();
    let total_parts: usize = current_layouts
        .iter()
        .map(|l| {
            l.sheets
                .iter()
                .map(|s| {
                    s.placements
                        .iter()
                        .map(|p| p.logical_part_count.unwrap_or(1))
                        .sum::<usize>()
                })
                .sum::<usize>()
        })
        .sum();

    let time_str = fmt_elapsed(elapsed);
    let msg = format!(
        "Nesting hoàn thành: {total_sheets} tấm, {total_parts} chi tiết trong {time_str}."
    );

    on_progress(
        ProgressOutput {
            running: false,
            overall_percent: 100.0,
            optimization_iteration: 10,
            optimization_total: 10,
            message: msg.clone(),
        },
        Some(current_layouts.clone()),
    );

    ResultOutput {
        ok: true,
        layouts: current_layouts,
        population_total: 10,
        message: msg,
        cancelled: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use types::{
        ConfigurationInput, DrawLayerData, DrawPathData, MaterialStateInput, PartInput,
    };

    fn sample_part(id: &str, w: f64, h: f64) -> PartInput {
        PartInput {
            id: Some(id.to_string()),
            entity_id: Some(format!("ent_{id}")),
            name: Some(id.to_string()),
            width: Some(w),
            height: Some(h),
            area: Some(w * h),
            contour: vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
            holes: None,
            render_contour: None,
            render_holes: None,
            collision_contour: None,
            collision_holes: None,
            draw_layers: Some(vec![DrawLayerData {
                name: Some("MN_Door_line_T1S3".into()),
                layer_name: Some("MN_Door_line_T1S3".into()),
                color: Some("#2563eb".into()),
                side: Some("top".into()),
                r#type: Some("center".into()),
                paths: Some(vec![DrawPathData {
                    points: vec![[80.0, 120.0], [80.0, h - 120.0]],
                    closed: Some(false),
                    surface_face: Some(false),
                    surface_face_id: None,
                    surface_loop_type: None,
                    geometry_kind: Some("line".into()),
                    _nesting_packed_local: None,
                }]),
            }]),
            rotations: None,
            base_rotation_degrees: Some(0.0),
            rotation_degrees: Some(0.0),
            grain_locked: Some(false),
            has_grain_label: Some(false),
            grain_arrow_degrees: None,
            free_rotation: Some(true),
            rotation_divisions: Some(4),
            color: Some("#3b82f6".into()),
            logical_part_count: Some(1),
            manual_cluster_macro: None,
            manual_cluster_children: None,
            two_sided: Some(false),
            has_circular_arc: Some(false),
        }
    }

    #[test]
    fn run_nesting_job_packs_parts_and_preserves_draw_layers() {
        let cfg = ConfigurationInput {
            board_width: Some(1220.0),
            board_height: Some(2440.0),
            edge_margin: Some(3.0),
            cut_gap: Some(5.0),
            part_spacing: Some(5.0),
            rotation_divisions: Some(4),
            merge_cut_paths: Some(true),
            ..Default::default()
        };
        let parts = vec![
            sample_part("C1", 906.0, 2150.0),
            sample_part("C2", 500.0, 900.0),
            sample_part("C3", 500.0, 900.0),
            sample_part("C4", 110.0, 700.0),
        ];
        let job = JobInput {
            protocol_version: Some(1),
            plugin: Some("MN_Door".into()),
            plugin_version: Some("0.1.0".into()),
            source: Some("test".into()),
            max_workers: Some(4),
            optimization_attempts: Some(4),
            optimization_seed: Some(42),
            materials: vec![MaterialStateInput {
                key: Some("WPC_42".into()),
                material: Some("Composite WPC".into()),
                thickness: Some(42.0),
                group_index: Some(0),
                configuration: Some(cfg),
                original_part_count: Some(4),
                parts,
                learning_key: None,
                optimization_seed: Some(42),
            }],
        };

        let cancel = AtomicBool::new(false);
        let mut updates = 0usize;
        let res = run_nesting_job(&job, &cancel, |_prog, _prev| {
            updates += 1;
        });

        assert!(res.ok);
        assert!(!res.cancelled);
        assert!(updates >= 2);
        assert_eq!(res.layouts.len(), 1);
        let layout = &res.layouts[0];
        assert!(layout.safety_certified);
        let placed_count: usize = layout.sheets.iter().map(|s| s.placements.len()).sum();
        assert_eq!(placed_count, 4);
        for sheet in &layout.sheets {
            for p in &sheet.placements {
                let layers = p.draw_layers.as_ref().expect("draw_layers preserved");
                assert_eq!(layers.len(), 1);
                assert_eq!(layers[0].layer_name.as_deref(), Some("MN_Door_line_T1S3"));
            }
        }
    }
}
