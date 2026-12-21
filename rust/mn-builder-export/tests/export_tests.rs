use mn_builder_export::{
    build_door_geometry,
    export_dxf_obj::{export_cnc_dxf, export_door_obj},
};
use mn_converter::import_dxf_text_to_templates;
use mn_door_model::{DoorParams, DoorTemplate, JobConfig, Shape, default_jobs, default_templates};
use std::collections::BTreeMap;

#[test]
fn dxf_round_trip_and_obj_export_with_value_zero() {
    let mut tpl = default_templates()
        .into_iter()
        .find(|t| t.id == "tpl_v2")
        .expect("v2 arch glass tpl");
    let plan = build_door_geometry(&tpl).expect("build ok");
    assert!(plan.stats.frame_built);
    assert!(plan.boxes.iter().any(|b| b.role == "stop_left"));
    assert!(plan.boxes.iter().any(|b| b.role == "casing_front_left"));

    let dxf = export_cnc_dxf(&plan);
    assert!(dxf.contains("MN_CanhCua"));
    assert!(dxf.contains("MN_Edge_Banding_CanhKhoa"));
    assert!(dxf.contains("ARC"));
    assert!(dxf.contains("LWPOLYLINE"));

    let obj = export_door_obj(&plan);
    assert!(obj.contains("o MN_CanhCua_leaf"));
    assert!(obj.contains("o MN_KhungComposite_jamb_left"));
    assert!(obj.contains("o MN_KhungComposite_stop_left"));
    assert!(obj.contains("o MN_KhungComposite_casing_front_left"));
    assert!(obj.contains("o MN_Edge_Banding_CanhKhoa"));

    // Round-trip DXF back into mn-converter
    let imported = import_dxf_text_to_templates(&dxf, "RoundTrip", "rt.dxf", "2026-11-21");
    assert!(
        !imported.is_empty(),
        "DXF should re-import as door template"
    );
    assert!((imported[0].params.width - 906.0).abs() < 1.5);
    assert!((imported[0].params.height - 2150.0).abs() < 1.5);

    // Value = 0 disables frame, rebate stop, casing, lock edge marker, and depth=0 CNC
    tpl.params.frame_depth = 0.0;
    tpl.params.frame_width = 0.0;
    tpl.params.casing_width = 0.0;
    tpl.params.rebate_depth = 0.0;
    tpl.params.mark_lock_edge = Some(serde_json::json!(0));
    let mut jobs: BTreeMap<String, JobConfig> = default_jobs();
    if let Some(j) = jobs.get_mut("inside") {
        j.depth = Some(0.0);
    }
    tpl.jobs = jobs;
    let plan0 = build_door_geometry(&tpl).expect("value 0 build ok");
    assert!(!plan0.stats.frame_built);
    assert_eq!(plan0.boxes.len(), 1);
    assert!(plan0.lock_edge_lines.is_empty());
    assert!(plan0.stats.cnc_skipped >= 4);
}

#[test]
fn door_params_zero_rejected_cleanly() {
    let tpl = DoorTemplate {
        id: "bad".into(),
        name: "Bad".into(),
        source: None,
        updated_at: None,
        params: DoorParams {
            width: 0.0,
            ..Default::default()
        },
        variables: vec![],
        jobs: BTreeMap::new(),
        shapes: Vec::<Shape>::new(),
        guides: vec![],
        extra: Default::default(),
    };
    assert!(build_door_geometry(&tpl).is_err());
}
