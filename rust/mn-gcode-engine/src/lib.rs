//! Pure-Rust Nesting + Toolpath + CNC G-code Post-Processor suite for `MN_Door`.

#![forbid(unsafe_code)]

pub mod label_settings;
pub mod part_bridge;
pub mod post_processor;
pub mod settings;
pub mod stt_order;
pub mod toolpath;

pub use label_settings::{
    LabelBoxShape, LabelFieldItem, LabelLine, LabelSettingsStore, LabelTemplateConfig,
    SAMPLE_STICKER_FIELD_KEYS, load_public_mn_gcode_labels,
};
pub use part_bridge::{
    DoorQueueItem, UnitQrLabel, build_nesting_job, collect_template_layer_summaries,
    door_item_to_parts, door_item_to_parts_for_board,
};
pub use post_processor::{emit_sheet_filename, emit_sheet_gcode, export_sheet_dxf};
pub use settings::{
    CncProfile, CncTool, DrillSlotConfig, DrillingBlockConfig, MnDoorSettingsFile,
    NestingRunConfig, PublicGcodeLoadResult, apply_nc_file_analysis, import_from_public_mn_gcode,
    load_mn_door_settings, load_mn_door_settings_from, load_public_mn_gcode_profiles,
    mn_door_settings_path, public_mn_gcode_settings_path, save_mn_door_settings_atomic,
    save_mn_door_settings_atomic_to,
};
pub use stt_order::{OrderedPlacement, assign_sheet_stt_orders};
pub use toolpath::{
    LayerJobOverride, MARK_SQUARE_INSET_MM, MARK_SQUARE_LAYER_KEY, OUTER_CUT_LAYER_KEY, OpKind,
    SheetSide, SheetToolpathPlan, ToolpathMove, ToolpathOperation, ZLevels, build_sheet_toolpath,
    build_sheet_toolpath_for_side, build_sheet_toolpath_with_overrides,
    format_canonical_mn_layer_name, is_lamello_tool, mark_square_cad_points,
    mark_square_toolpath_points, parse_layer_spec, resolve_depth_expression,
    resolve_layer_for_profile, resolve_origin_offset, resolve_pass_depths, resolve_z_levels,
    sheet_has_bottom_side,
};

#[cfg(test)]
mod tests {
    use super::*;
    use mn_door_model::{DoorTemplate, Shape, apply_formulas_to_template, default_templates};
    use mn_nesting_engine::run_nesting_job;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn end_to_end_door_to_nesting_to_gcode_and_dxf() {
        let mut tpl: DoorTemplate = default_templates().into_iter().nth(1).expect("builtin door");
        apply_formulas_to_template(&mut tpl);

        let small_tpl = DoorTemplate {
            id: "small_strip".into(),
            name: "Nẹp nhỏ".into(),
            source: None,
            updated_at: None,
            params: mn_door_model::DoorParams {
                width: 90.0,
                height: 600.0,
                thickness: 42.0,
                ..Default::default()
            },
            variables: vec![],
            jobs: tpl.jobs.clone(),
            shapes: vec![Shape {
                id: "s1".into(),
                shape_type: "line".into(),
                x1: Some(45.0),
                y1: Some(20.0),
                x2: Some(45.0),
                y2: Some(580.0),
                job: Some("center".into()),
                layer_name: Some("MN_Door_line_T1S3".into()),
                depth: Some(3.0),
                tool: Some("T1".into()),
                ..Default::default()
            }],
            guides: vec![],
            extra: Default::default(),
        };

        let profile = CncProfile::default_composite_cnc();
        let cfg = NestingRunConfig::from_profile(&profile);
        let queue = vec![
            DoorQueueItem::from_template("d1".into(), &tpl, "Composite".into(), 1),
            DoorQueueItem::from_template("d2".into(), &small_tpl, "Composite".into(), 2),
        ];
        let job = build_nesting_job(&queue, &cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_p, _l| {});
        assert!(res.ok);
        assert_eq!(res.layouts.len(), 1);

        let layout = &res.layouts[0];
        let sheet = &layout.sheets[0];
        let plan = build_sheet_toolpath(layout, sheet, &profile);
        assert!(!plan.ordered_placements.is_empty());
        assert!(!plan.operations.is_empty());

        // `[INV_STT_PREVIEW_GCODE_001]`: Rank 1 small parts appear before Rank 2/3 in OuterCut & G-code
        let outer_stts: Vec<usize> = plan
            .operations
            .iter()
            .filter(|op| matches!(op.kind, OpKind::OuterCut | OpKind::CommonLine))
            .map(|op| op.stt)
            .collect();
        assert!(!outer_stts.is_empty());
        assert!(outer_stts.windows(2).all(|w| w[0] <= w[1]));

        let nc = emit_sheet_gcode(&plan, &profile, "TestDoor");
        assert!(nc.contains("G90"));
        assert!(nc.contains("M30"));
        assert!(nc.contains("G00 "));
        assert!(nc.contains("G01 "));
        assert!(!nc.contains('(') && !nc.contains(')'), "unexpected comment in G-code:\n{nc}");

        let dxf = export_sheet_dxf(layout, sheet);
        assert!(dxf.contains("MN_Sheet"));
        assert!(dxf.contains("MN_CanhCua"));
    }

    #[test]
    fn value_zero_and_z_origin_rules_hold() {
        let mut profile = CncProfile::default_composite_cnc();
        profile.edge_margin = 0.0;
        profile.small_part_threshold = 0.0;
        profile.outer_cut_extra_depth = 2.0; // clamped to MAX_BOTTOM_OVERCUT_MM (0.5)
        profile.z_origin = "mat_lot".into();

        let cfg = NestingRunConfig::from_profile(&profile);
        assert_eq!(cfg.edge_margin, 0.0);
        assert_eq!(cfg.small_part_threshold, 0.0);

        let zl_lot = resolve_z_levels(&profile, 42.0);
        assert!((zl_lot.surface_z - 42.0).abs() < 1e-6);
        assert!((zl_lot.through_z - (-0.5)).abs() < 1e-6);

        profile.z_origin = "mat_phoi".into();
        let zl_phoi = resolve_z_levels(&profile, 42.0);
        assert!(zl_phoi.surface_z.abs() < 1e-6);
        assert!((zl_phoi.through_z - (-42.5)).abs() < 1e-6);
    }

    #[test]
    fn readonly_public_mn_gcode_loader_succeeds() {
        let loaded = load_public_mn_gcode_profiles();
        assert!(!loaded.profiles.is_empty());
        assert!(loaded.active_index < loaded.profiles.len());
    }

    #[test]
    fn label_presets_and_public_import_preserve_zero() {
        let defaults = LabelSettingsStore::default_presets();
        assert_eq!(defaults.templates.len(), 2);
        assert_eq!(defaults.templates[0].width, 80.0);
        assert_eq!(defaults.templates[0].height, 80.0);
        assert_eq!(defaults.templates[1].width, 100.0);
        assert_eq!(defaults.templates[1].height, 100.0);
        assert!(!defaults.active_template().fields.is_empty());

        let (seeded, idx, _note) = import_from_public_mn_gcode();
        assert!(idx < seeded.cnc_profiles.len());
        assert!(!seeded.label_settings.templates.is_empty());

        let mut mod_file = seeded.clone();
        mod_file.cnc_profiles[0].edge_margin = 0.0;
        mod_file.cnc_profiles[0].small_part_threshold = 0.0;
        mod_file.cnc_profiles[0].final_pass = 0.0;
        mod_file.label_settings.templates[0].border_offset = 0.0;

        let json = serde_json::to_string(&mod_file).expect("serialize MnDoorSettingsFile");
        let parsed: MnDoorSettingsFile =
            serde_json::from_str(&json).expect("deserialize MnDoorSettingsFile");
        assert_eq!(parsed.cnc_profiles[0].edge_margin, 0.0);
        assert_eq!(parsed.cnc_profiles[0].small_part_threshold, 0.0);
        assert_eq!(parsed.cnc_profiles[0].final_pass, 0.0);
        assert_eq!(parsed.label_settings.templates.len(), 2);
        assert_eq!(parsed.label_settings.templates[0].border_offset, 0.0);
        assert_eq!(
            parsed.label_settings.templates[0].fields.len(),
            SAMPLE_STICKER_FIELD_KEYS.len()
        );

        let mut p1 = CncProfile::default_composite_cnc();
        let mut p2 = p1.clone();
        p2.id = "machine_2".into();
        p1.ensure_label_settings(&defaults).templates[0].border_offset = 0.0;
        p2.ensure_label_settings(&defaults).templates[0].border_offset = 2.5;
        let round_trip: Vec<CncProfile> =
            serde_json::from_str(&serde_json::to_string(&vec![p1, p2]).expect("serialize"))
                .expect("deserialize");
        assert_eq!(
            round_trip[0]
                .label_settings
                .as_ref()
                .expect("p1 label settings")
                .templates[0]
                .border_offset,
            0.0
        );
        assert_eq!(
            round_trip[1]
                .label_settings
                .as_ref()
                .expect("p2 label settings")
                .templates[0]
                .border_offset,
            2.5
        );
    }

    #[test]
    fn ensure_square_qr_presets_prunes_legacy_templates_and_fields_preserving_zero() {
        let legacy_60x40 = |id: &str, name: &str| {
            let mut t = LabelTemplateConfig::preset_80x80();
            t.id = id.into();
            t.name = name.into();
            t.width = 60.0;
            t.height = 40.0;
            t.is_default = id == "label_preset_1";
            t
        };
        let mut legacy_80 = LabelTemplateConfig::preset_80x80();
        legacy_80.id = "legacy_80".into();
        legacy_80.border_offset = 0.0;
        legacy_80.fields = vec![
            LabelFieldItem {
                key: "sheet_id".into(),
                label: "ID Tấm".into(),
                text: "1".into(),
                size: 12.0,
                x: 5.0,
                y: 5.0,
                rotate: 0.0,
                visible: true,
                bold: true,
                black_box: false,
                center_in_region: false,
                only_number: true,
                show_thickness: false,
                two_lines: false,
                wrap_chars: 0,
                dim_type: "both_edges".into(),
                hole_offset: 8.0,
            },
            LabelFieldItem {
                key: "company_name".into(),
                label: "Vật Liệu".into(),
                text: "MDF".into(),
                size: 10.0,
                x: 5.0,
                y: 10.0,
                rotate: 0.0,
                visible: true,
                bold: false,
                black_box: false,
                center_in_region: false,
                only_number: false,
                show_thickness: false,
                two_lines: false,
                wrap_chars: 0,
                dim_type: "both_edges".into(),
                hole_offset: 8.0,
            },
        ];

        let mut store = LabelSettingsStore {
            active_template_id: "label_preset_1".into(),
            prefix: "CT".into(),
            start_number: 1,
            show_size: true,
            company_name: "CHIN HUEI".into(),
            project_name: "Test".into(),
            templates: vec![
                legacy_60x40("label_preset_1", "Mẫu 1"),
                legacy_60x40("label_preset_2", "Mẫu 2"),
                legacy_60x40("label_preset_3", "Mẫu 3"),
                legacy_80,
            ],
        };

        store.ensure_square_qr_presets();
        assert_eq!(store.templates.len(), 2);
        assert_eq!(store.active_template_id, "label_preset_80x80");
        assert_eq!(store.templates[0].width, 80.0);
        assert_eq!(store.templates[0].height, 80.0);
        assert_eq!(store.templates[1].width, 100.0);
        assert_eq!(store.templates[1].height, 100.0);
        assert_eq!(store.templates[0].border_offset, 0.0);
        assert!(!store.templates[0].show_sheet_mini);
        assert!(!store.templates[0].show_part_mini);
        assert!(!store.templates[0].show_edge_banding);
        assert!(!store.templates[0].create_sub_label);

        let keys: Vec<&str> = store.templates[0]
            .fields
            .iter()
            .map(|f| f.key.as_str())
            .collect();
        assert_eq!(keys, SAMPLE_STICKER_FIELD_KEYS.to_vec());

        // Customizations to canonical fields survive subsequent ensure calls.
        let t0 = &mut store.templates[0];
        t0.field_mut("lock_type").expect("lock_type").visible = false;
        t0.field_mut("door_code").expect("door_code").text = "W1-100-9002200".into();
        store.ensure_square_qr_presets();
        assert!(
            !store.templates[0]
                .field("lock_type")
                .expect("lock_type")
                .visible
        );
        assert_eq!(
            store.templates[0].field("door_code").expect("door_code").text,
            "W1-100-9002200"
        );
        assert_eq!(store.templates[0].border_offset, 0.0);
    }

    #[test]
    fn nc_file_analyzer_extracts_header_toolchange_footer() {
        let nc = "%\nG90 G54\nM05\nT1\nG43 H1\nM03 S18000\nG00 X10 Y20 Z30\nG01 Z-0.2 F3000\nG01 X200 F10000\nM05\nG53Z-5.000\nM30\n";
        let mut prof = CncProfile::default_composite_cnc();
        let summary = apply_nc_file_analysis(nc, &mut prof);
        assert!(summary.contains("header"));
        assert!(prof.header_top.contains("G90 G54"));
        assert!(prof.tool_change_block.contains("T[T]"));
        assert!(prof.footer_top.contains("M30"));
    }

    #[test]
    fn layer_job_overrides_control_skip_depth_zero_and_tool() {
        let mut tpl: DoorTemplate = default_templates().into_iter().nth(1).expect("builtin door");
        apply_formulas_to_template(&mut tpl);
        let summaries = collect_template_layer_summaries(&tpl);
        assert!(!summaries.is_empty());

        let profile = CncProfile::default_composite_cnc();
        let cfg = NestingRunConfig::from_profile(&profile);
        let queue = vec![DoorQueueItem::from_template(
            "d1".into(),
            &tpl,
            "Composite".into(),
            1,
        )];
        let job = build_nesting_job(&queue, &cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_p, _l| {});
        assert!(res.ok);
        let layout = &res.layouts[0];
        let sheet = &layout.sheets[0];

        let base_plan = build_sheet_toolpath(layout, sheet, &profile);
        let internal_layers: Vec<String> = base_plan
            .operations
            .iter()
            .filter(|op| op.layer_name != OUTER_CUT_LAYER_KEY && op.layer_name != "MN_OuterCut_CommonLine")
            .map(|op| op.layer_name.clone())
            .collect();
        assert!(!internal_layers.is_empty());
        let target_layer = internal_layers[0].clone();

        // 1. skip = true removes the layer completely
        let skip_ov = vec![LayerJobOverride {
            layer_name: target_layer.clone(),
            kind: OpKind::Inside,
            tool_number: "T2".into(),
            depth_mm: 5.0,
            depth_expr: "5".into(),
            through: false,
            passes: 2,
            passes_expr: "2".into(),
            feed_override: 0.0,
            priority: 0,
            priority_first: false,
            corner_sweep: false,
            pocket_offset: 0.0,
            hole_diameter: None,
            skip: true,
        }];
        let skip_plan = build_sheet_toolpath_with_overrides(layout, sheet, &profile, &skip_ov);
        assert!(
            !skip_plan
                .operations
                .iter()
                .any(|op| op.layer_name == target_layer)
        );

        // 2. depth_mm = 0.0 & through = false disables the layer (Value = 0 Rule)
        let zero_ov = vec![LayerJobOverride {
            layer_name: target_layer.clone(),
            kind: OpKind::Center,
            tool_number: "T2".into(),
            depth_mm: 0.0,
            depth_expr: "0".into(),
            through: false,
            passes: 1,
            passes_expr: "1".into(),
            feed_override: 0.0,
            priority: 0,
            priority_first: false,
            corner_sweep: false,
            pocket_offset: 0.0,
            hole_diameter: None,
            skip: false,
        }];
        let zero_plan = build_sheet_toolpath_with_overrides(layout, sheet, &profile, &zero_ov);
        assert!(
            !zero_plan
                .operations
                .iter()
                .any(|op| op.layer_name == target_layer)
        );

        // 3. Explicit tool, feed_override, and kind apply cleanly
        let active_ov = vec![LayerJobOverride {
            layer_name: target_layer.clone(),
            kind: OpKind::Pocket,
            tool_number: "T2".into(),
            depth_mm: 6.0,
            depth_expr: "6".into(),
            through: false,
            passes: 2,
            passes_expr: "2".into(),
            feed_override: 7500.0,
            priority: 0,
            priority_first: false,
            corner_sweep: false,
            pocket_offset: 0.0,
            hole_diameter: None,
            skip: false,
        }];
        let active_plan = build_sheet_toolpath_with_overrides(layout, sheet, &profile, &active_ov);
        let matched = active_plan
            .operations
            .iter()
            .find(|op| op.layer_name == target_layer)
            .expect("overridden operation present");
        assert_eq!(matched.kind, OpKind::Pocket);
        assert_eq!(matched.tool.normalized_number(), "T2");
        assert!((matched.tool.feed - 7500.0).abs() < 1e-6);
    }

    #[test]
    fn mn_gcode_layer_rules_match_plugin_spec() {
        let mut profile = CncProfile::default_composite_cnc();
        profile.tools[0].number = "T1".into();
        profile.tools[0].name = "T1-5mm".into();
        profile.tools[0].diameter = 5.0;
        profile.tools[0].cut = true;
        profile.tools[0].drill = false;

        let d5 = resolve_layer_for_profile("MN_D5_drill_D5S12", None, &profile, 18.0);
        assert_eq!(d5.kind, OpKind::Drill);
        assert_eq!(d5.tool_number, "T1");
        assert!((d5.depth_mm - 12.0).abs() < 1e-6);

        let cam15 = resolve_layer_for_profile("MN_Cam_drill_D15S15", None, &profile, 18.0);
        assert_eq!(cam15.kind, OpKind::Inside);
        assert_eq!(cam15.tool_number, "T1");
        assert!((cam15.depth_mm - 15.0).abs() < 1e-6);
        assert_eq!(format_canonical_mn_layer_name(&cam15), "MN_Cam_D15_trong_T1s15");

        let vn = resolve_layer_for_profile("MN_lấy dao số 1 chạy giữa tâm sâu 5mm", None, &profile, 18.0);
        assert_eq!(vn.kind, OpKind::Center);
        assert_eq!(vn.tool_number, "T1");
        assert!((vn.depth_mm - 5.0).abs() < 1e-6);
        assert_eq!(format_canonical_mn_layer_name(&vn), "MN_Tren_T1s5");

        let outer_job = LayerJobOverride {
            layer_name: OUTER_CUT_LAYER_KEY.into(),
            kind: OpKind::OuterCut,
            tool_number: "T1".into(),
            depth_mm: 18.0,
            depth_expr: "pt".into(),
            through: true,
            passes: 1,
            passes_expr: "1".into(),
            feed_override: 10000.0,
            priority: 0,
            priority_first: false,
            corner_sweep: false,
            pocket_offset: 0.0,
            hole_diameter: None,
            skip: false,
        };
        assert_eq!(format_canonical_mn_layer_name(&outer_job), "MN_CutOut");

        let zero_spec = parse_layer_spec("MN_Door_line_T1S0", None);
        assert!(zero_spec.disabled_by_zero);

        assert!((resolve_depth_expression("z/2+2", 18.0).expect("rel expr").0 - 11.0).abs() < 1e-6);
        let steps = resolve_pass_depths("10-7", 17.0);
        assert_eq!(steps.len(), 2);
        assert!((steps[0] - 10.0).abs() < 1e-6);
        assert!((steps[1] - 17.0).abs() < 1e-6);
    }

    #[test]
    fn door_parts_are_two_sided_with_lock_edge_anchored_to_origin() {
        let mut tpl: DoorTemplate = default_templates().into_iter().nth(1).expect("builtin door");
        apply_formulas_to_template(&mut tpl);
        let queue = vec![DoorQueueItem::from_template(
            "d_lock".into(),
            &tpl,
            "Composite".into(),
            1,
        )];
        assert!(queue[0].two_sided);

        // Portrait board (1220 x 2440): lock edge at x = 0 stays at 0 deg, clinging to left edge (p.x == edge_margin)
        let mut profile_portrait = CncProfile::default_composite_cnc();
        profile_portrait.sheet_width = 1220.0;
        profile_portrait.sheet_height = 2440.0;
        profile_portrait.edge_margin = 5.0;
        let cfg_p = NestingRunConfig::from_profile(&profile_portrait);
        let job_p = build_nesting_job(&queue, &cfg_p);
        let part_p = &job_p.materials[0].parts[0];
        assert_eq!(part_p.two_sided, Some(true));
        assert_eq!(part_p.rotations, Some(vec![0.0]));
        assert!(
            part_p
                .draw_layers
                .as_ref()
                .expect("draw_layers")
                .iter()
                .all(|l| l.side.as_deref() == Some("both"))
        );
        let cancel = AtomicBool::new(false);
        let res_p = run_nesting_job(&job_p, &cancel, |_, _| {});
        assert!(res_p.ok);
        let pl_p = &res_p.layouts[0].sheets[0].placements[0];
        assert!((pl_p.rotation_degrees - 0.0).abs() < 1e-6);
        assert!((pl_p.x - 5.0).abs() < 1e-4);

        // Landscape board (2440 x 1220): door rotates 90 deg CCW so lock edge sits at bottom (p.y == edge_margin)
        let mut profile_land = profile_portrait;
        profile_land.sheet_width = 2440.0;
        profile_land.sheet_height = 1220.0;
        let cfg_l = NestingRunConfig::from_profile(&profile_land);
        let job_l = build_nesting_job(&queue, &cfg_l);
        assert_eq!(job_l.materials[0].parts[0].rotations, Some(vec![90.0]));
        let res_l = run_nesting_job(&job_l, &cancel, |_, _| {});
        assert!(res_l.ok);
        let pl_l = &res_l.layouts[0].sheets[0].placements[0];
        assert!((pl_l.rotation_degrees - 90.0).abs() < 1e-6);
        assert!((pl_l.y - 5.0).abs() < 1e-4);
    }

    #[test]
    fn bottom_toolpath_mirrors_x_excludes_outer_cut_and_uses_bottom_templates() {
        let mut tpl: DoorTemplate = default_templates().into_iter().nth(1).expect("builtin door");
        apply_formulas_to_template(&mut tpl);

        let mut profile = CncProfile::default_composite_cnc();
        profile.header_bottom = "G90 G54 (HDR_BOTTOM)".into();
        profile.footer_bottom = "M05 (FTR_BOTTOM)\nM30".into();

        let cfg = NestingRunConfig::from_profile(&profile);
        let queue = vec![DoorQueueItem::from_template(
            "d_bot".into(),
            &tpl,
            "Composite".into(),
            1,
        )];
        let job = build_nesting_job(&queue, &cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_, _| {});
        assert!(res.ok);

        let layout = &res.layouts[0];
        let sheet = &layout.sheets[0];
        assert!(sheet_has_bottom_side(sheet));

        let top_plan = build_sheet_toolpath_for_side(layout, sheet, &profile, &[], SheetSide::Top);
        let bot_plan =
            build_sheet_toolpath_for_side(layout, sheet, &profile, &[], SheetSide::Bottom);

        assert_eq!(bot_plan.side, SheetSide::Bottom);
        assert!(!bot_plan.operations.is_empty());
        assert!(!top_plan.operations.iter().any(|op| op.kind == OpKind::MarkSquare));
        assert_eq!(bot_plan.operations[0].kind, OpKind::MarkSquare);
        assert_eq!(bot_plan.operations[0].layer_name, MARK_SQUARE_LAYER_KEY);
        assert_eq!(bot_plan.operations[0].stt, 0);
        assert!(!bot_plan.operations.iter().any(|op| {
            matches!(
                op.kind,
                OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine
            )
        }));

        let top_non_outer: Vec<&ToolpathOperation> = top_plan
            .operations
            .iter()
            .filter(|op| {
                !matches!(
                    op.kind,
                    OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine
                )
            })
            .collect();
        let bot_internal = &bot_plan.operations[1..];
        assert_eq!(top_non_outer.len(), bot_internal.len());
        for (top_op, bot_op) in top_non_outer.iter().zip(bot_internal.iter()) {
            assert_eq!(top_op.stt, bot_op.stt);
            assert_eq!(top_op.moves.len(), bot_op.moves.len());
            for (tm, bm) in top_op.moves.iter().zip(bot_op.moves.iter()) {
                let tp = tm.pos3();
                let bp = bm.pos3();
                assert!(((layout.board_width - tp[0]) - bp[0]).abs() < 1e-4);
                assert!((tp[1] - bp[1]).abs() < 1e-4);
            }
        }

        let bot_fname = emit_sheet_filename(&bot_plan, &profile);
        assert!(bot_fname.ends_with("_BOTTOM.nc"));

        let bot_nc = emit_sheet_gcode(&bot_plan, &profile, "TestDoor");
        assert!(bot_nc.contains("HDR_BOTTOM"));
        assert!(bot_nc.contains("FTR_BOTTOM"));
        assert!(bot_nc.contains("BOTTOM"));
        assert!(!bot_nc.contains("MN_Door CNC G-code"));
        assert!(!bot_nc.contains("(STT "));
        assert!(!bot_nc.contains(MARK_SQUARE_LAYER_KEY));
        let msq_x = format!(
            "X{:.3}",
            bot_plan.operations[0].moves[0].pos3()[0] + bot_plan.origin_dx
        );
        let first_int_x = format!(
            "X{:.3}",
            bot_plan.operations[1].moves[0].pos3()[0] + bot_plan.origin_dx
        );
        let msq_pos = bot_nc
            .find(&msq_x)
            .expect("MarkSquare start X emitted in BOTTOM nc");
        let int_pos = bot_nc
            .find(&first_int_x)
            .expect("first internal op start X emitted in BOTTOM nc");
        assert!(
            msq_pos < int_pos,
            "MarkSquare ({msq_x}) must precede internal op ({first_int_x}) in BOTTOM nc"
        );
    }

    #[test]
    fn mn_door_settings_path_is_isolated_from_mn_class_plugin() {
        let p = mn_door_settings_path();
        let s = p.to_string_lossy();
        assert!(s.contains("MN_Door"), "expected MN_Door in path, got {s}");
        assert!(!s.contains("MN_Class"), "must not touch MN_Class, got {s}");
        assert!(
            s.ends_with("mn_door_settings.json"),
            "unexpected filename in {s}"
        );
    }

    // -------------------------------------------------------------------------
    // Comprehensive 134-Template Cross-Check & Geometry/Layer Audit Suite
    // -------------------------------------------------------------------------

    fn point_to_segment_dist(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len2 = dx * dx + dy * dy;
        if len2 <= 1e-12 {
            return (p[0] - a[0]).hypot(p[1] - a[1]);
        }
        let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0);
        let proj = [a[0] + t * dx, a[1] + t * dy];
        (p[0] - proj[0]).hypot(p[1] - proj[1])
    }

    fn min_dist_to_polylines(p: [f64; 2], polylines: &[Vec<[f64; 2]>]) -> f64 {
        let mut best = f64::INFINITY;
        for poly in polylines {
            if poly.len() == 1 {
                best = best.min((p[0] - poly[0][0]).hypot(p[1] - poly[0][1]));
            } else {
                for w in poly.windows(2) {
                    best = best.min(point_to_segment_dist(p, w[0], w[1]));
                }
            }
        }
        best
    }

    fn sample_arc_reference_points(s: &mn_door_model::Shape, steps: usize) -> Vec<[f64; 2]> {
        let x1 = s.x1.unwrap_or(0.0);
        let y1 = s.y1.unwrap_or(0.0);
        let x2 = s.x2.unwrap_or(0.0);
        let y2 = s.y2.unwrap_or(0.0);
        let bulge = s.bulge.unwrap_or(0.0);
        let Some(g) = mn_formula_rs::port::compute_arc_geometry_typed(x1, y1, x2, y2, bulge) else {
            return vec![[x1, y1], [x2, y2]];
        };
        let tau = std::f64::consts::TAU;
        let norm = |a: f64| ((a % tau) + tau) % tau;
        let reverse = {
            let n1 = norm(-g.a1);
            let n2 = norm(-g.a2);
            let nm = norm(-g.a_mid);
            norm(nm - n1) > norm(n2 - n1)
        };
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
        let steps = steps.max(2);
        (0..=steps)
            .map(|i| {
                let ang = sa + span * (i as f64) / (steps as f64);
                [g.cx + g.r * ang.cos(), g.cy + g.r * ang.sin()]
            })
            .collect()
    }

    fn sample_reference_shape_polyline(s: &mn_door_model::Shape) -> Option<Vec<[f64; 2]>> {
        match s.shape_type.as_str() {
            "line" => {
                let x1 = s.x1.unwrap_or(0.0);
                let y1 = s.y1.unwrap_or(0.0);
                let x2 = s.x2.unwrap_or(0.0);
                let y2 = s.y2.unwrap_or(0.0);
                if (x2 - x1).hypot(y2 - y1) < 0.05 {
                    None
                } else {
                    Some(vec![[x1, y1], [x2, y2]])
                }
            }
            "arc" => {
                let x1 = s.x1.unwrap_or(0.0);
                let y1 = s.y1.unwrap_or(0.0);
                let x2 = s.x2.unwrap_or(0.0);
                let y2 = s.y2.unwrap_or(0.0);
                if (x2 - x1).hypot(y2 - y1) < 0.05 {
                    None
                } else {
                    Some(sample_arc_reference_points(s, 36))
                }
            }
            "rect" => {
                let x = s.x.unwrap_or(0.0);
                let y = s.y.unwrap_or(0.0);
                let w = s.w.unwrap_or(0.0);
                let h = s.h.unwrap_or(0.0);
                if w <= 0.05 || h <= 0.05 {
                    None
                } else {
                    Some(vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]])
                }
            }
            "circle" => {
                let cx = s.cx.unwrap_or(0.0);
                let cy = s.cy.unwrap_or(0.0);
                let r = s.r.unwrap_or(0.0).abs();
                if r <= 0.05 {
                    None
                } else {
                    let steps = 48usize;
                    Some(
                        (0..=steps)
                            .map(|i| {
                                let ang = std::f64::consts::TAU * (i as f64) / (steps as f64);
                                [cx + r * ang.cos(), cy + r * ang.sin()]
                            })
                            .collect(),
                    )
                }
            }
            "point" => Some(vec![[s.x.unwrap_or(0.0), s.y.unwrap_or(0.0)]]),
            _ => None,
        }
    }

    fn expected_shape_layer_and_depth(
        tpl: &DoorTemplate,
        s: &mn_door_model::Shape,
    ) -> Option<(String, String)> {
        if s.hidden == Some(true) {
            return None;
        }
        let (layer_opt, job_key, status) =
            mn_builder_export::resolve_shape_layer_and_depth(&tpl.jobs, s);
        if status != mn_builder_export::LayerStatus::Ok {
            return None;
        }
        let layer_name = layer_opt?;
        let job_norm = if job_key.trim().is_empty() {
            "center".to_string()
        } else {
            job_key
        };
        let spec = parse_layer_spec(&layer_name, Some(&job_norm));
        if spec.disabled_by_zero {
            return None;
        }
        Some((layer_name, job_norm))
    }

    fn draw_path_polylines(dp: &mn_nesting_engine::types::DrawPathData) -> Vec<[f64; 2]> {
        let mut pts = dp.points.clone();
        if dp.closed == Some(true) && pts.len() >= 2 {
            let f = pts[0];
            let l = pts[pts.len() - 1];
            if (f[0] - l[0]).hypot(f[1] - l[1]) > 1e-4 {
                pts.push(f);
            }
        }
        pts
    }

    fn unplace_point(
        p: [f64; 2],
        pl: &mn_nesting_engine::types::PlacementOutput,
        board_w: f64,
        is_bottom: bool,
    ) -> [f64; 2] {
        let sx = if is_bottom { board_w - p[0] } else { p[0] };
        let sy = p[1];
        [sx - pl.x, sy - pl.y]
    }

    #[test]
    fn audit_all_17_bundled_templates_zero_stray_chords_coverage_layers_and_sides() {
        let mut tpls = mn_door_model::load_bundled_library().expect("load 17 bundled templates");
        assert_eq!(tpls.len(), 17);

        let profile = CncProfile::default_composite_cnc();
        let cfg = NestingRunConfig::from_profile(&profile);
        let cancel = AtomicBool::new(false);

        let mut failures: Vec<String> = Vec::new();

        for tpl in &mut tpls {
            apply_formulas_to_template(tpl);
            let tid = tpl.id.clone();
            let tname = tpl.name.clone();

            // Collect expected valid input shapes and excluded (hidden / depth == 0) shapes
            type LayerShapeList = Vec<(String, Vec<[f64; 2]>, mn_door_model::Shape)>;
            let mut expected_by_layer: std::collections::BTreeMap<String, LayerShapeList> =
                std::collections::BTreeMap::new();
            let mut excluded_shapes: Vec<(String, Vec<[f64; 2]>, bool)> = Vec::new();

            for s in &tpl.shapes {
                let Some(ref_pts) = sample_reference_shape_polyline(s) else {
                    continue;
                };
                if let Some((layer, job)) = expected_shape_layer_and_depth(tpl, s) {
                    expected_by_layer
                        .entry(layer)
                        .or_default()
                        .push((job, ref_pts, s.clone()));
                } else {
                    let is_hidden = s.hidden == Some(true);
                    excluded_shapes.push((s.shape_type.clone(), ref_pts, is_hidden));
                }
            }

            let item = DoorQueueItem::from_template(tid.clone(), tpl, "Composite".into(), 1);
            let parts = door_item_to_parts(&item, 1);
            assert_eq!(parts.len(), 1, "expected 1 part for {tid}");
            let draw_layers = parts[0].draw_layers.as_ref().expect("draw_layers present");

            // All reference polylines across expected valid shapes
            let all_valid_refs: Vec<Vec<[f64; 2]>> = expected_by_layer
                .values()
                .flat_map(|items| items.iter().map(|(_, pts, _)| pts.clone()))
                .collect();

            // 1. Layer Fidelity & Zero Stray Chord Invariant on DrawLayerData / DrawPathData
            let mut emitted_by_layer: std::collections::BTreeMap<String, Vec<Vec<[f64; 2]>>> =
                std::collections::BTreeMap::new();

            for dl in draw_layers {
                let lname = dl
                    .layer_name
                    .as_deref()
                    .or(dl.name.as_deref())
                    .unwrap_or("")
                    .to_string();
                if dl.side.as_deref() != Some("both") {
                    failures.push(format!(
                        "[{tid}] ({tname}) LAYER_SIDE: layer `{lname}` side={:?} != Some(\"both\")",
                        dl.side
                    ));
                }

                let layer_refs: Vec<Vec<[f64; 2]>> = expected_by_layer
                    .get(&lname)
                    .map(|v| v.iter().map(|(_, pts, _)| pts.clone()).collect())
                    .unwrap_or_default();

                if layer_refs.is_empty() {
                    failures.push(format!(
                        "[{tid}] ({tname}) EXCLUDED_LAYER_EMITTED: layer `{lname}` emitted even though all shapes are hidden/depth=0/missing"
                    ));
                }

                if let Some(exp_items) = expected_by_layer.get(&lname) {
                    let exp_job = &exp_items[0].0;
                    let got_type = dl.r#type.as_deref().unwrap_or("");
                    if got_type != exp_job {
                        failures.push(format!(
                            "[{tid}] ({tname}) LAYER_TYPE_MISMATCH: layer `{lname}` r#type={got_type:?} expected={exp_job:?}"
                        ));
                    }
                    let spec_expected = parse_layer_spec(&lname, Some(exp_job));
                    let spec_emitted = parse_layer_spec(&lname, dl.r#type.as_deref());
                    if spec_expected.kind != spec_emitted.kind {
                        failures.push(format!(
                            "[{tid}] ({tname}) OPKIND_MISMATCH: layer `{lname}` emitted={:?} expected={:?}",
                            spec_emitted.kind, spec_expected.kind
                        ));
                    }
                }

                let check_refs = if layer_refs.is_empty() {
                    &all_valid_refs
                } else {
                    &layer_refs
                };

                if let Some(paths) = dl.paths.as_ref() {
                    for (pi, dp) in paths.iter().enumerate() {
                        let pts = draw_path_polylines(dp);
                        if dp.closed == Some(true) && pts.len() >= 2 {
                            let f = dp.points[0];
                            let l = dp.points[dp.points.len() - 1];
                            let gap = (f[0] - l[0]).hypot(f[1] - l[1]);
                            if gap > 0.65 {
                                failures.push(format!(
                                    "[{tid}] ({tname}) FALSE_CLOSED_PATH: layer `{lname}` path#{pi} marked closed=true with gap={gap:.2}mm"
                                ));
                            }
                        }
                        for (si, seg) in pts.windows(2).enumerate() {
                            let seg_len = (seg[1][0] - seg[0][0]).hypot(seg[1][1] - seg[0][1]);
                            if seg_len < 1e-4 {
                                continue;
                            }
                            for &t in &[0.25_f64, 0.5, 0.75] {
                                let probe = [
                                    seg[0][0] + (seg[1][0] - seg[0][0]) * t,
                                    seg[0][1] + (seg[1][1] - seg[0][1]) * t,
                                ];
                                let dist = min_dist_to_polylines(probe, check_refs);
                                if dist > 1.0 {
                                    failures.push(format!(
                                        "[{tid}] ({tname}) STRAY_CHORD_DRAWPATH: layer `{lname}` path#{pi} seg#{si} ({:.1},{:.1})->({:.1},{:.1}) probe({:.1},{:.1}) dist={dist:.2}mm > 1.0mm",
                                        seg[0][0], seg[0][1], seg[1][0], seg[1][1], probe[0], probe[1]
                                    ));
                                    break;
                                }
                            }
                        }
                        emitted_by_layer.entry(lname.clone()).or_default().push(pts);
                    }
                }
            }

            // 2. 100% Shape Coverage Invariant
            for (lname, exp_items) in &expected_by_layer {
                let emitted = emitted_by_layer.get(lname).map(Vec::as_slice).unwrap_or(&[]);
                for (job, ref_pts, shape) in exp_items {
                    if shape.shape_type == "point" {
                        // Point shapes may be emitted as single point or small marker/circle
                        let p = ref_pts[0];
                        let d = min_dist_to_polylines(p, emitted);
                        if d > 1.5 {
                            failures.push(format!(
                                "[{tid}] ({tname}) MISSING_SHAPE: id=`{}` type=`point` layer=`{lname}` job=`{job}` min_dist={d:.2}mm",
                                shape.id
                            ));
                        }
                        continue;
                    }
                    let mut sample_probes: Vec<[f64; 2]> = Vec::new();
                    match shape.shape_type.as_str() {
                        "line" => {
                            sample_probes.push(ref_pts[0]);
                            sample_probes.push([
                                0.5 * (ref_pts[0][0] + ref_pts[1][0]),
                                0.5 * (ref_pts[0][1] + ref_pts[1][1]),
                            ]);
                            sample_probes.push(ref_pts[1]);
                        }
                        "arc" => {
                            let n = ref_pts.len();
                            sample_probes.push(ref_pts[0]);
                            sample_probes.push(ref_pts[n / 4]);
                            sample_probes.push(ref_pts[n / 2]);
                            sample_probes.push(ref_pts[(3 * n) / 4]);
                            sample_probes.push(ref_pts[n - 1]);
                        }
                        "rect" => {
                            for w in ref_pts.windows(2) {
                                sample_probes.push(w[0]);
                                sample_probes.push([0.5 * (w[0][0] + w[1][0]), 0.5 * (w[0][1] + w[1][1])]);
                            }
                        }
                        "circle" => {
                            let n = ref_pts.len() - 1;
                            for q in 0..4 {
                                sample_probes.push(ref_pts[(q * n) / 4]);
                            }
                        }
                        _ => {}
                    }
                    for probe in sample_probes {
                        let d = min_dist_to_polylines(probe, emitted);
                        if d > 1.0 {
                            failures.push(format!(
                                "[{tid}] ({tname}) MISSING_OR_MISSHAPED: id=`{}` type=`{}` layer=`{lname}` job=`{job}` probe=({:.1},{:.1}) dist={d:.2}mm",
                                shape.id, shape.shape_type, probe[0], probe[1]
                            ));
                            break;
                        }
                    }
                }
            }

            // 3. End-to-End Nesting + TOP & BOTTOM Toolpath Invariants
            let job = build_nesting_job(&[item], &cfg);
            let res = run_nesting_job(&job, &cancel, |_, _| {});
            if !res.ok || res.layouts.is_empty() || res.layouts[0].sheets.is_empty() {
                failures.push(format!("[{tid}] ({tname}) NESTING_FAILED: {}", res.message));
                continue;
            }
            let layout = &res.layouts[0];
            let sheet = &layout.sheets[0];
            if sheet.placements.is_empty() {
                failures.push(format!("[{tid}] ({tname}) NO_PLACEMENTS"));
                continue;
            }
            let pl = &sheet.placements[0];

            // Lock edge anchored to (0,0) edge
            if (pl.rotation_degrees - 0.0).abs() < 1e-4 {
                if (pl.x - cfg.edge_margin).abs() > 0.2 {
                    failures.push(format!(
                        "[{tid}] ({tname}) LOCK_EDGE_NOT_ANCHORED: rot=0 pl.x={} margin={}",
                        pl.x, cfg.edge_margin
                    ));
                }
            } else if (pl.rotation_degrees - 90.0).abs() < 1e-4
                && (pl.y - cfg.edge_margin).abs() > 0.2
            {
                failures.push(format!(
                    "[{tid}] ({tname}) LOCK_EDGE_NOT_ANCHORED: rot=90 pl.y={} margin={}",
                    pl.y, cfg.edge_margin
                ));
            }

            let top_plan = build_sheet_toolpath_for_side(layout, sheet, &profile, &[], SheetSide::Top);
            let bot_plan =
                build_sheet_toolpath_for_side(layout, sheet, &profile, &[], SheetSide::Bottom);

            // Canonical BOTTOM squaring cut (`MN_Smarksquare`) must be FIRST on every 2-sided BOTTOM sheet
            let bot_internal_ops: &[ToolpathOperation] = match bot_plan.operations.first() {
                Some(first) if first.kind == OpKind::MarkSquare => {
                    if first.layer_name != MARK_SQUARE_LAYER_KEY || first.stt != 0 {
                        failures.push(format!(
                            "[{tid}] ({tname}) MARK_SQUARE_META_ERR: layer={} stt={}",
                            first.layer_name, first.stt
                        ));
                    }
                    if let Some(exp_pts) = mark_square_toolpath_points(
                        layout.board_width,
                        layout.board_height,
                        profile.primary_cut_tool().diameter,
                    ) {
                        for mv in &first.moves {
                            if let ToolpathMove::Cut { x, y, .. } = *mv {
                                let matches_any = exp_pts
                                    .iter()
                                    .any(|p| (p[0] - x).abs() <= 1e-3 && (p[1] - y).abs() <= 1e-3);
                                if !matches_any {
                                    failures.push(format!(
                                        "[{tid}] ({tname}) MARK_SQUARE_COORD_ERR: ({x:.3},{y:.3}) not in {exp_pts:?}"
                                    ));
                                    break;
                                }
                            }
                        }
                    }
                    &bot_plan.operations[1..]
                }
                _ => {
                    failures.push(format!("[{tid}] ({tname}) MISSING_BOTTOM_MARK_SQUARE"));
                    &bot_plan.operations
                }
            };

            // Safety on BOTTOM internal ops: zero OuterCut / OuterCutCw / CommonLine / through-cut / extra MarkSquare
            for op in bot_internal_ops {
                if matches!(
                    op.kind,
                    OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine | OpKind::MarkSquare
                ) {
                    failures.push(format!(
                        "[{tid}] ({tname}) BOTTOM_UNSAFE_OP: kind={:?} layer={}",
                        op.kind, op.layer_name
                    ));
                }
                for mv in &op.moves {
                    if let ToolpathMove::Cut { z, .. } = *mv
                        && z <= bot_plan.z_levels.through_z + 0.05
                    {
                        failures.push(format!(
                            "[{tid}] ({tname}) BOTTOM_THROUGH_CUT: layer={} z={z:.2}",
                            op.layer_name
                        ));
                        break;
                    }
                }
            }

            // Mirror parity TOP vs BOTTOM (excluding sheet-level MarkSquare)
            let top_non_outer: Vec<&ToolpathOperation> = top_plan
                .operations
                .iter()
                .filter(|op| {
                    !matches!(
                        op.kind,
                        OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine
                    )
                })
                .collect();
            if top_non_outer.len() != bot_internal_ops.len() {
                failures.push(format!(
                    "[{tid}] ({tname}) TOP_BOTTOM_OP_COUNT_MISMATCH: top_internal={} bot_internal={}",
                    top_non_outer.len(),
                    bot_internal_ops.len()
                ));
            } else {
                for (top_op, bot_op) in top_non_outer.iter().zip(bot_internal_ops.iter()) {
                    if top_op.stt != bot_op.stt || top_op.moves.len() != bot_op.moves.len() {
                        failures.push(format!(
                            "[{tid}] ({tname}) TOP_BOTTOM_MOVE_MISMATCH: layer={}",
                            top_op.layer_name
                        ));
                        break;
                    }
                    for (tm, bm) in top_op.moves.iter().zip(bot_op.moves.iter()) {
                        let tp = tm.pos3();
                        let bp = bm.pos3();
                        if ((layout.board_width - tp[0]) - bp[0]).abs() > 1e-3
                            || (tp[1] - bp[1]).abs() > 1e-3
                            || (tp[2] - bp[2]).abs() > 1e-3
                        {
                            failures.push(format!(
                                "[{tid}] ({tname}) TOP_BOTTOM_MIRROR_ERR: layer={} top={tp:?} bot={bp:?}",
                                top_op.layer_name
                            ));
                            break;
                        }
                    }
                }
            }

            // Zero Stray Chord on ToolpathMove::Cut (TOP & BOTTOM) for internal ops
            // Note: when placement is rotated 90 deg, skip local-coord check unless unrotated;
            // portrait 1220x2440 handles nearly all standard doors at 0 deg, and for 90 deg we unrotate.
            let unrotate = |local_placed: [f64; 2]| -> [f64; 2] {
                if (pl.rotation_degrees - 90.0).abs() < 1e-4 {
                    [pl.height - local_placed[1], local_placed[0]]
                } else {
                    local_placed
                }
            };

            for (side_lbl, plan, is_bot) in [
                ("TOP", &top_plan, false),
                ("BOTTOM", &bot_plan, true),
            ] {
                for op in &plan.operations {
                    if matches!(
                        op.kind,
                        OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine | OpKind::MarkSquare
                    ) {
                        continue;
                    }
                    let op_refs: Vec<Vec<[f64; 2]>> = expected_by_layer
                        .get(&op.layer_name)
                        .map(|v| v.iter().map(|(_, pts, _)| pts.clone()).collect())
                        .unwrap_or_default();
                    let check_refs = if op_refs.is_empty() {
                        &all_valid_refs
                    } else {
                        &op_refs
                    };

                    for w in op.moves.windows(2) {
                        if let (
                            ToolpathMove::Cut {
                                x: x0,
                                y: y0,
                                z: z0,
                                ..
                            },
                            ToolpathMove::Cut {
                                x: x1,
                                y: y1,
                                z: z1,
                                ..
                            },
                        ) = (&w[0], &w[1])
                        {
                            // Skip pure vertical plunge
                            if (x1 - x0).hypot(y1 - y0) < 0.05 && (z1 - z0).abs() > 0.01 {
                                continue;
                            }
                            let a = unrotate(unplace_point([*x0, *y0], pl, layout.board_width, is_bot));
                            let b = unrotate(unplace_point([*x1, *y1], pl, layout.board_width, is_bot));
                            let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
                            let d = min_dist_to_polylines(mid, check_refs);
                            if d > 1.0 {
                                failures.push(format!(
                                    "[{tid}] ({tname}) STRAY_CUT_MOVE_{side_lbl}: layer `{}` ({:.1},{:.1})->({:.1},{:.1}) mid=({:.1},{:.1}) dist={d:.2}mm",
                                    op.layer_name, a[0], a[1], b[0], b[1], mid[0], mid[1]
                                ));
                                break;
                            }
                        }
                    }
                }
            }
        }

        if !failures.is_empty() {
            let summary = failures.join("\n");
            panic!(
                "Audit failed across 17 templates with {} issue(s):\n{}",
                failures.len(),
                summary
            );
        }
    }

    #[test]
    fn hidden_and_depth_zero_shapes_are_excluded_in_draw_layers_and_toolpath() {
        let mut tpl = mn_door_model::load_bundled_library()
            .expect("load bundled")
            .into_iter()
            .next()
            .expect("at least 1 template");
        apply_formulas_to_template(&mut tpl);
        let base_w = tpl.params.width;
        let base_h = tpl.params.height;

        // Clear existing shapes and insert deterministic hidden, depth=0, and active shapes
        tpl.shapes = vec![
            mn_door_model::Shape {
                id: "active_line".into(),
                shape_type: "line".into(),
                x1: Some(150.0),
                y1: Some(200.0),
                x2: Some(150.0),
                y2: Some(base_h - 200.0),
                job: Some("center".into()),
                layer_name: Some("MN_Active_T1S3".into()),
                depth: Some(3.0),
                hidden: Some(false),
                ..Default::default()
            },
            mn_door_model::Shape {
                id: "hidden_line".into(),
                shape_type: "line".into(),
                x1: Some(base_w * 0.5),
                y1: Some(300.0),
                x2: Some(base_w * 0.5),
                y2: Some(base_h - 300.0),
                job: Some("inside".into()),
                layer_name: Some("MN_HiddenOnly_T1S5".into()),
                depth: Some(5.0),
                hidden: Some(true),
                ..Default::default()
            },
            mn_door_model::Shape {
                id: "depth_zero_rect".into(),
                shape_type: "rect".into(),
                x: Some(300.0),
                y: Some(300.0),
                w: Some(200.0),
                h: Some(400.0),
                job: Some("pocket".into()),
                layer_name: Some("MN_DepthZero_T1S0".into()),
                depth: Some(0.0),
                hidden: Some(false),
                ..Default::default()
            },
        ];

        let item = DoorQueueItem::from_template("hidden_zero_test".into(), &tpl, "Composite".into(), 1);
        let parts = door_item_to_parts(&item, 1);
        let layers = parts[0].draw_layers.as_ref().expect("draw_layers");
        let layer_names: Vec<&str> = layers
            .iter()
            .filter_map(|l| l.layer_name.as_deref().or(l.name.as_deref()))
            .collect();
        assert!(
            layer_names.contains(&"MN_Active_T1S3"),
            "active layer must be present: {layer_names:?}"
        );
        assert!(
            !layer_names.contains(&"MN_HiddenOnly_T1S5"),
            "hidden shape layer must be excluded: {layer_names:?}"
        );
        assert!(
            !layer_names.contains(&"MN_DepthZero_T1S0"),
            "depth==0 shape layer must be excluded: {layer_names:?}"
        );

        let profile = CncProfile::default_composite_cnc();
        let cfg = NestingRunConfig::from_profile(&profile);
        let job = build_nesting_job(&[item], &cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_, _| {});
        assert!(res.ok);
        let layout = &res.layouts[0];
        let sheet = &layout.sheets[0];
        let top_plan = build_sheet_toolpath_for_side(layout, sheet, &profile, &[], SheetSide::Top);
        assert!(
            top_plan.operations.iter().any(|op| op.layer_name == "MN_Active_T1S3"),
            "active layer missing in toolpath"
        );
        assert!(
            !top_plan.operations.iter().any(|op| op.layer_name == "MN_HiddenOnly_T1S5"),
            "hidden layer leaked into toolpath"
        );
        assert!(
            !top_plan.operations.iter().any(|op| op.layer_name == "MN_DepthZero_T1S0"),
            "depth==0 layer leaked into toolpath"
        );
    }

    #[test]
    fn t_junction_arch_wave_and_point_shapes_decompose_without_stray_chords() {
        let mut tpl = mn_door_model::load_bundled_library()
            .expect("load bundled")
            .into_iter()
            .next()
            .expect("at least 1 template");
        apply_formulas_to_template(&mut tpl);

        // Construct an arch + T-junction vertical divider + wave S-curve + drill point
        tpl.shapes = vec![
            // Arch frame with a vertical divider meeting the arch bottom chord (T-junction)
            mn_door_model::Shape {
                id: "left_stile".into(),
                shape_type: "line".into(),
                x1: Some(150.0),
                y1: Some(300.0),
                x2: Some(150.0),
                y2: Some(1500.0),
                job: Some("center".into()),
                layer_name: Some("MN_Arch_T1S3".into()),
                depth: Some(3.0),
                ..Default::default()
            },
            mn_door_model::Shape {
                id: "right_stile".into(),
                shape_type: "line".into(),
                x1: Some(750.0),
                y1: Some(300.0),
                x2: Some(750.0),
                y2: Some(1500.0),
                job: Some("center".into()),
                layer_name: Some("MN_Arch_T1S3".into()),
                depth: Some(3.0),
                ..Default::default()
            },
            mn_door_model::Shape {
                id: "top_arch".into(),
                shape_type: "arc".into(),
                x1: Some(150.0),
                y1: Some(1500.0),
                x2: Some(750.0),
                y2: Some(1500.0),
                bulge: Some(250.0),
                job: Some("center".into()),
                layer_name: Some("MN_Arch_T1S3".into()),
                depth: Some(3.0),
                ..Default::default()
            },
            mn_door_model::Shape {
                id: "bottom_rail".into(),
                shape_type: "line".into(),
                x1: Some(150.0),
                y1: Some(300.0),
                x2: Some(750.0),
                y2: Some(300.0),
                job: Some("center".into()),
                layer_name: Some("MN_Arch_T1S3".into()),
                depth: Some(3.0),
                ..Default::default()
            },
            mn_door_model::Shape {
                id: "center_mullion".into(),
                shape_type: "line".into(),
                x1: Some(450.0),
                y1: Some(300.0),
                x2: Some(450.0),
                y2: Some(1200.0),
                job: Some("center".into()),
                layer_name: Some("MN_Arch_T1S3".into()),
                depth: Some(3.0),
                ..Default::default()
            },
            // Drill point
            mn_door_model::Shape {
                id: "drill_pt".into(),
                shape_type: "point".into(),
                x: Some(100.0),
                y: Some(950.0),
                job: Some("drill".into()),
                layer_name: Some("MN_D5_drill_D5S12".into()),
                depth: Some(12.0),
                ..Default::default()
            },
        ];

        let item = DoorQueueItem::from_template("arch_t_junc".into(), &tpl, "Composite".into(), 1);
        let parts = door_item_to_parts(&item, 1);
        let layers = parts[0].draw_layers.as_ref().expect("draw_layers");

        let arch_layer = layers
            .iter()
            .find(|l| l.layer_name.as_deref() == Some("MN_Arch_T1S3"))
            .expect("MN_Arch_T1S3 present");
        let arch_paths = arch_layer.paths.as_ref().expect("arch paths");

        let ref_polys: Vec<Vec<[f64; 2]>> = tpl.shapes[..5]
            .iter()
            .filter_map(sample_reference_shape_polyline)
            .collect();
        for dp in arch_paths {
            let pts = draw_path_polylines(dp);
            for seg in pts.windows(2) {
                let mid = [0.5 * (seg[0][0] + seg[1][0]), 0.5 * (seg[0][1] + seg[1][1])];
                let d = min_dist_to_polylines(mid, &ref_polys);
                assert!(
                    d <= 1.0,
                    "stray chord detected in arch+T-junction: ({:.1},{:.1})->({:.1},{:.1}) dist={d:.2}",
                    seg[0][0], seg[0][1], seg[1][0], seg[1][1]
                );
            }
        }

        let drill_layer = layers
            .iter()
            .find(|l| l.layer_name.as_deref() == Some("MN_D5_drill_D5S12"))
            .expect("drill point layer present");
        let drill_paths = drill_layer.paths.as_ref().expect("drill paths");
        assert_eq!(drill_paths.len(), 1);
        assert_eq!(drill_paths[0].geometry_kind.as_deref(), Some("point"));
        assert_eq!(drill_paths[0].points, vec![[100.0, 950.0]]);
        assert_eq!(drill_paths[0].closed, Some(false));

        let profile = CncProfile::default_composite_cnc();
        let cfg = NestingRunConfig::from_profile(&profile);
        let job = build_nesting_job(&[item], &cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_, _| {});
        assert!(res.ok);
        let top_plan = build_sheet_toolpath_for_side(
            &res.layouts[0],
            &res.layouts[0].sheets[0],
            &profile,
            &[],
            SheetSide::Top,
        );
        let drill_op = top_plan
            .operations
            .iter()
            .find(|op| op.layer_name == "MN_D5_drill_D5S12")
            .expect("drill point op in toolpath");
        assert!(
            drill_op.moves.iter().any(|m| matches!(m, ToolpathMove::Cut { .. })),
            "drill point must emit plunge cut"
        );
    }

    #[test]
    fn bottom_mark_square_compensates_tool_radius_and_respects_disable_rules() {
        assert_eq!(
            mark_square_cad_points(1220.0, 2440.0),
            [[1217.0, 2440.0], [1217.0, 3.0], [0.0, 3.0]]
        );
        assert_eq!(
            mark_square_toolpath_points(1220.0, 2440.0, 5.0),
            Some([[1219.5, 2445.0], [1219.5, 0.5], [-5.0, 0.5]])
        );
        assert_eq!(
            mark_square_toolpath_points(1220.0, 2440.0, 8.0),
            Some([[1221.0, 2445.0], [1221.0, -1.0], [-5.0, -1.0]])
        );
        assert_eq!(
            mark_square_toolpath_points(1220.0, 2440.0, 12.0),
            Some([[1223.0, 2446.0], [1223.0, -3.0], [-6.0, -3.0]])
        );
        assert_eq!(mark_square_toolpath_points(1220.0, 2440.0, 0.0), None);
        assert_eq!(mark_square_toolpath_points(8.0, 2440.0, 8.0), None);

        let mut tpl: DoorTemplate = default_templates().into_iter().nth(1).expect("builtin door");
        apply_formulas_to_template(&mut tpl);
        let mut profile = CncProfile::default_composite_cnc();
        let mut tool8 = profile.primary_cut_tool();
        tool8.number = "T9".into();
        tool8.name = "Dao cat 8mm".into();
        tool8.diameter = 8.0;
        profile.tools.push(tool8);

        let cfg = NestingRunConfig::from_profile(&profile);
        let queue = vec![DoorQueueItem::from_template(
            "msq_test".into(),
            &tpl,
            "Composite".into(),
            1,
        )];
        let job = build_nesting_job(&queue, &cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_, _| {});
        assert!(res.ok);
        let layout = &res.layouts[0];
        let sheet = &layout.sheets[0];

        // Default active: first op on BOTTOM, cuts through at tool_x=1219.5, tool_y=0.5
        let bot = build_sheet_toolpath_for_side(layout, sheet, &profile, &[], SheetSide::Bottom);
        assert_eq!(bot.operations[0].kind, OpKind::MarkSquare);
        assert!(bot.operations[0].moves.iter().any(|m| matches!(
            m,
            ToolpathMove::Cut { z, .. } if (*z - bot.z_levels.through_z).abs() < 1e-4
        )));

        // Override skip = true disables MN_Smarksquare
        let ov_skip = LayerJobOverride {
            layer_name: MARK_SQUARE_LAYER_KEY.into(),
            kind: OpKind::MarkSquare,
            tool_number: "T1".into(),
            depth_mm: layout.thickness,
            depth_expr: "pt".into(),
            through: true,
            passes: 1,
            passes_expr: "1".into(),
            feed_override: 5000.0,
            priority: 0,
            priority_first: true,
            corner_sweep: false,
            pocket_offset: 0.0,
            hole_diameter: None,
            skip: true,
        };
        let bot_skip = build_sheet_toolpath_for_side(
            layout,
            sheet,
            &profile,
            std::slice::from_ref(&ov_skip),
            SheetSide::Bottom,
        );
        assert!(!bot_skip.operations.iter().any(|op| op.kind == OpKind::MarkSquare));

        // Value = 0 Rule: depth_expr = "0" disables MN_Smarksquare even with skip=false
        let mut ov_zero = ov_skip.clone();
        ov_zero.skip = false;
        ov_zero.depth_expr = "0".into();
        ov_zero.depth_mm = 0.0;
        ov_zero.through = false;
        let bot_zero =
            build_sheet_toolpath_for_side(layout, sheet, &profile, &[ov_zero], SheetSide::Bottom);
        assert!(!bot_zero.operations.iter().any(|op| op.kind == OpKind::MarkSquare));

        // profile.skip_outer_cut = true disables MN_Smarksquare
        let mut prof_no_outer = profile.clone();
        prof_no_outer.skip_outer_cut = true;
        let bot_no_outer =
            build_sheet_toolpath_for_side(layout, sheet, &prof_no_outer, &[], SheetSide::Bottom);
        assert!(!bot_no_outer.operations.iter().any(|op| op.kind == OpKind::MarkSquare));

        // Override tool T9 (Ø8mm) produces X1221.000 and Y-1.000 in _BOTTOM.nc
        let mut ov_t9 = ov_skip;
        ov_t9.skip = false;
        ov_t9.tool_number = "T9".into();
        let bot_t9 =
            build_sheet_toolpath_for_side(layout, sheet, &profile, &[ov_t9], SheetSide::Bottom);
        assert_eq!(bot_t9.operations[0].kind, OpKind::MarkSquare);
        let nc_t9 = emit_sheet_gcode(&bot_t9, &profile, "MSQ");
        assert!(nc_t9.contains("X1221.000"), "expected X1221.000 in _BOTTOM.nc:\n{nc_t9}");
        assert!(nc_t9.contains("Y-1.000"), "expected Y-1.000 in _BOTTOM.nc:\n{nc_t9}");
    }

    #[test]
    fn wing_size_nesting_anchors_top_and_bottom_to_origin_zero() {
        let mut tpl: DoorTemplate = default_templates().into_iter().nth(1).expect("builtin door");
        tpl.params.width = 900.0;
        tpl.params.height = 2200.0;
        tpl.params.thickness = 42.0;
        apply_formulas_to_template(&mut tpl);

        let mut profile = CncProfile::default_composite_cnc();
        profile.nest_by_wing_size = true;
        profile.edge_margin = 5.0;
        profile.safe_gap = 6.0;

        let cfg = NestingRunConfig::from_profile(&profile);
        let queue = vec![DoorQueueItem::from_template(
            "d_wing".into(),
            &tpl,
            "Composite".into(),
            1,
        )];
        let job = build_nesting_job(&queue, &cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_, _| {});
        assert!(res.ok);
        assert_eq!(res.layouts.len(), 1);

        let layout = &res.layouts[0];
        let sheet = &layout.sheets[0];
        assert!((layout.board_width - 900.0).abs() < 1e-4);
        assert!((layout.board_height - 2200.0).abs() < 1e-4);
        assert!(layout.edge_margin.abs() < 1e-6);
        assert_eq!(sheet.placements.len(), 1);
        let pl = &sheet.placements[0];
        assert!(pl.x.abs() < 1e-4, "expected pl.x == 0, got {}", pl.x);
        assert!(pl.y.abs() < 1e-4, "expected pl.y == 0, got {}", pl.y);
        assert!(pl.rotation_degrees.abs() < 1e-6);

        let top_plan = build_sheet_toolpath_for_side(layout, sheet, &profile, &[], SheetSide::Top);
        let bot_plan =
            build_sheet_toolpath_for_side(layout, sheet, &profile, &[], SheetSide::Bottom);

        let top_internal: Vec<&ToolpathOperation> = top_plan
            .operations
            .iter()
            .filter(|op| {
                !matches!(
                    op.kind,
                    OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine
                )
            })
            .collect();
        let bot_internal: Vec<&ToolpathOperation> = bot_plan
            .operations
            .iter()
            .filter(|op| op.kind != OpKind::MarkSquare)
            .collect();
        assert!(!top_internal.is_empty());
        assert_eq!(top_internal.len(), bot_internal.len());
        for (to, bo) in top_internal.iter().zip(bot_internal.iter()) {
            assert_eq!(to.moves.len(), bo.moves.len());
            for (tm, bm) in to.moves.iter().zip(bo.moves.iter()) {
                let tp = tm.pos3();
                let bp = bm.pos3();
                assert!(tp[0] >= -1e-3 && tp[0] <= 900.0 + 1e-3, "TOP x out of [0,900]: {}", tp[0]);
                assert!(bp[0] >= -1e-3 && bp[0] <= 900.0 + 1e-3, "BOT x out of [0,900]: {}", bp[0]);
                assert!(tp[1] >= -1e-3 && tp[1] <= 2200.0 + 1e-3, "TOP y out of [0,2200]: {}", tp[1]);
                assert!(bp[1] >= -1e-3 && bp[1] <= 2200.0 + 1e-3, "BOT y out of [0,2200]: {}", bp[1]);
                assert!(((900.0 - tp[0]) - bp[0]).abs() < 1e-4);
                assert!((tp[1] - bp[1]).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn wing_size_nesting_splits_mixed_sizes_and_skip_outer_disables_both() {
        let mut tpl_a: DoorTemplate = default_templates().into_iter().nth(1).expect("builtin door");
        tpl_a.params.width = 900.0;
        tpl_a.params.height = 2200.0;
        tpl_a.params.thickness = 42.0;
        apply_formulas_to_template(&mut tpl_a);

        let mut tpl_b = tpl_a.clone();
        tpl_b.id = "wing_800".into();
        tpl_b.params.width = 800.0;
        tpl_b.params.height = 2100.0;
        apply_formulas_to_template(&mut tpl_b);

        let mut profile = CncProfile::default_composite_cnc();
        profile.nest_by_wing_size = true;
        profile.skip_outer_cut = true;

        let cfg = NestingRunConfig::from_profile(&profile);
        let queue = vec![
            DoorQueueItem::from_template("d_900".into(), &tpl_a, "Composite".into(), 1),
            DoorQueueItem::from_template("d_800".into(), &tpl_b, "Composite".into(), 1),
        ];
        let job = build_nesting_job(&queue, &cfg);
        let cancel = AtomicBool::new(false);
        let res = run_nesting_job(&job, &cancel, |_, _| {});
        assert!(res.ok);
        assert_eq!(res.layouts.len(), 2);

        let mut sizes: Vec<(i64, i64)> = res
            .layouts
            .iter()
            .map(|l| (l.board_width.round() as i64, l.board_height.round() as i64))
            .collect();
        sizes.sort();
        assert_eq!(sizes, vec![(800, 2100), (900, 2200)]);

        let mut fnames = std::collections::HashSet::new();
        for layout in &res.layouts {
            let sheet = &layout.sheets[0];
            assert!(sheet.placements[0].x.abs() < 1e-4);
            assert!(sheet.placements[0].y.abs() < 1e-4);

            let top = build_sheet_toolpath_for_side(layout, sheet, &profile, &[], SheetSide::Top);
            let bot =
                build_sheet_toolpath_for_side(layout, sheet, &profile, &[], SheetSide::Bottom);

            assert!(!top.operations.is_empty());
            assert!(!bot.operations.is_empty());
            assert!(!top.operations.iter().any(|op| {
                matches!(
                    op.kind,
                    OpKind::OuterCut | OpKind::OuterCutCw | OpKind::CommonLine
                )
            }));
            assert!(!bot.operations.iter().any(|op| op.kind == OpKind::MarkSquare));

            assert!(fnames.insert(emit_sheet_filename(&top, &profile)));
            assert!(fnames.insert(emit_sheet_filename(&bot, &profile)));
        }
        assert_eq!(fnames.len(), 4);
        assert!(fnames.iter().any(|f| f.contains("_800x2100.nc")));
        assert!(fnames.iter().any(|f| f.contains("_800x2100_BOTTOM.nc")));
        assert!(fnames.iter().any(|f| f.contains("_900x2200.nc")));
        assert!(fnames.iter().any(|f| f.contains("_900x2200_BOTTOM.nc")));
    }

    #[test]
    fn serde_backward_compat_defaults_nest_by_wing_size_true_and_preserves_zero() {
        let legacy_json = r#"{"id":"m1","name":"Legacy","edge_margin":0.0}"#;
        let parsed: CncProfile = serde_json::from_str(legacy_json).expect("deserialize legacy");
        assert!(parsed.nest_by_wing_size);
        assert_eq!(parsed.edge_margin, 0.0);
        let cfg = NestingRunConfig::from_profile(&parsed);
        assert!(cfg.nest_by_wing_size);
        assert_eq!(cfg.edge_margin, 0.0);
    }

    #[test]
    fn settings_atomic_roundtrip_persists_layer_jobs_toggles_and_value_zero() {
        let mut p = CncProfile::default_composite_cnc();
        p.id = "custom_cnc_2".into();
        p.name = "Máy CNC Test Lưu".into();
        p.tools[0].feed = 8500.0;
        p.tools[0].speed = 16000.0;
        p.header_top = "G90 G55\nM05".into();
        p.skip_outer_cut = true;
        p.nest_by_wing_size = false;
        p.edge_margin = 0.0;
        p.saved_layer_jobs = vec![
            LayerJobOverride {
                layer_name: "MN_D6_pocket_D6S6".into(),
                kind: OpKind::Pocket,
                tool_number: "T2".into(),
                depth_mm: 0.0,
                depth_expr: "0".into(),
                through: false,
                passes: 2,
                passes_expr: "2".into(),
                feed_override: 0.0,
                priority: 1,
                priority_first: true,
                corner_sweep: true,
                pocket_offset: 0.0,
                hole_diameter: None,
                skip: false,
            },
            LayerJobOverride {
                layer_name: OUTER_CUT_LAYER_KEY.into(),
                kind: OpKind::OuterCut,
                tool_number: "T1".into(),
                depth_mm: 42.0,
                depth_expr: "pt".into(),
                through: true,
                passes: 1,
                passes_expr: "1".into(),
                feed_override: 10000.0,
                priority: 9,
                priority_first: false,
                corner_sweep: false,
                pocket_offset: 0.0,
                hole_diameter: None,
                skip: true,
            },
        ];

        let mut lbl = LabelSettingsStore::default_presets();
        lbl.active_template_id = "label_preset_100x100".into();
        lbl.templates[1].border_offset = 0.0;
        lbl.templates[1]
            .field_mut("lock_type")
            .expect("lock_type")
            .visible = false;
        lbl.templates[1]
            .field_mut("door_code")
            .expect("door_code")
            .text = "W1-100-9002200".into();
        p.label_settings = Some(lbl.clone());

        let file = MnDoorSettingsFile {
            schema_version: 1,
            active_profile_id: "custom_cnc_2".into(),
            cnc_profiles: vec![CncProfile::default_composite_cnc(), p],
            label_settings: lbl,
        };

        let tmp_path = std::env::temp_dir().join(format!(
            "mn_door_settings_roundtrip_{}.json",
            std::process::id()
        ));
        save_mn_door_settings_atomic_to(&tmp_path, &file).expect("save atomic");
        let (loaded, active_idx) =
            load_mn_door_settings_from(&tmp_path).expect("reload settings");
        let _ = std::fs::remove_file(&tmp_path);

        assert_eq!(active_idx, 1);
        assert_eq!(loaded.active_profile_id, "custom_cnc_2");
        let lp = &loaded.cnc_profiles[1];
        assert_eq!(lp.name, "Máy CNC Test Lưu");
        assert_eq!(lp.tools[0].feed, 8500.0);
        assert_eq!(lp.tools[0].speed, 16000.0);
        assert_eq!(lp.header_top, "G90 G55\nM05");
        assert!(lp.skip_outer_cut);
        assert!(!lp.nest_by_wing_size);
        assert_eq!(lp.edge_margin, 0.0);
        assert_eq!(lp.saved_layer_jobs.len(), 2);
        assert_eq!(lp.saved_layer_jobs[0].tool_number, "T2");
        assert_eq!(lp.saved_layer_jobs[0].depth_mm, 0.0);
        assert_eq!(lp.saved_layer_jobs[0].feed_override, 0.0);
        assert_eq!(lp.saved_layer_jobs[0].pocket_offset, 0.0);
        assert!(lp.saved_layer_jobs[0].priority_first);
        assert!(lp.saved_layer_jobs[0].corner_sweep);
        assert!(lp.saved_layer_jobs[1].skip);
        assert_eq!(loaded.label_settings.active_template_id, "label_preset_100x100");
        assert_eq!(loaded.label_settings.templates[1].border_offset, 0.0);
        assert!(
            !loaded.label_settings.templates[1]
                .field("lock_type")
                .expect("lock_type")
                .visible
        );
        assert_eq!(
            loaded.label_settings.templates[1]
                .field("door_code")
                .expect("door_code")
                .text,
            "W1-100-9002200"
        );
    }
}
