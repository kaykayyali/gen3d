//! Phase A discovery & D-11 cross-host composition tests.
//! Every Wave 0 reusable sub-assembly must appear in `gen3d catalog --role sub_assembly`
//! and mount cleanly on at least two distinct host objects in strict scenes (zero loose parts, zero faults).
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn run_gen3d(args: &[&str], stdin: Option<&str>) -> (i32, Value) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_gen3d"));
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if stdin.is_some() { cmd.stdin(Stdio::piped()); }
    let mut child = cmd.spawn().unwrap();
    if let Some(input) = stdin {
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let code = out.status.code().unwrap_or(-1);
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("gen3d {args:?} exit {code}: {}", String::from_utf8_lossy(&out.stderr)));
    (code, v)
}

fn check_strict_scene(label: &str, scene: Value) {
    let out = std::env::temp_dir().join(format!("gen3d_comp_{}_{label}.glb", std::process::id()));
    let (code, rep) = run_gen3d(&["make", "scene", "-", "--out", out.to_str().unwrap()], Some(&scene.to_string()));
    let _ = std::fs::remove_file(&out);
    assert_eq!(code, 0, "{label} failed: {rep}");
    assert_eq!(rep["ok"], json!(true), "{label}: {rep}");
    assert!(
        rep["loose"].as_array().is_none_or(|a| a.is_empty()),
        "{label} has loose parts: {}",
        rep["loose"]
    );
}

#[test]
fn catalog_and_standards_expose_wave0_sub_assemblies() {
    let (c1, cat) = run_gen3d(&["catalog", "--role", "sub_assembly"], None);
    assert_eq!(c1, 0, "{cat}");
    assert_eq!(cat["ok"], json!(true));
    let names: Vec<&str> = cat["items"].as_array().unwrap().iter()
        .filter_map(|i| i["name"].as_str())
        .collect();
    for expected in ["louver_bank", "axial_fan", "ladder_section", "strap_hinge", "structural_column", "electrical_box"] {
        assert!(names.contains(&expected), "catalog missing sub_assembly {expected}; got {names:?}");
    }
    let (c2, stds) = run_gen3d(&["standards"], None);
    assert_eq!(c2, 0, "{stds}");
    assert_eq!(stds["ergonomics"]["ladder_width"], json!(420));
    assert_eq!(stds["modular_grid"]["bay_w"], json!(4000));
    assert!(stds["art_style_curves"]["cartoony"]["trim_scale"].as_f64().unwrap() > 1.5);
}

#[test]
fn wave0_sub_assemblies_mount_on_multiple_distinct_hosts() {
    // 1. louver_bank + axial_fan + electrical_box on generic `body` enclosure
    check_strict_scene("body_with_wave0", json!({
        "strict": true,
        "items": [
            {"name": "enc", "gen": "body", "spec": {"size": [1400, 900, 1200], "round": 20, "taper": 1.0}},
            {"name": "lv", "gen": "louver_bank", "spec": {"size": [900, 500], "framed": true}, "to": "enc.front:2,2"},
            {"name": "fn1", "gen": "axial_fan", "spec": {"radius": 240, "shroud_h": 56, "blades": 5}, "to": "enc.back:2,2"},
            {"name": "eb", "gen": "electrical_box", "spec": {"size": [150, 190, 72], "style": "disconnect"}, "to": "enc.right:2,2"}
        ]
    }));

    // 2. ladder_section (with OSHA cage) on solid `workshop_wall_bay`
    check_strict_scene("wall_bay_with_cage_ladder", json!({
        "strict": true,
        "items": [
            {"name": "bay", "gen": "workshop_wall_bay", "spec": {"layout": "solid", "conduit": true}},
            {"name": "lad", "gen": "ladder_section", "spec": {"height": 3400, "cage": true}, "at": [-900, -162, 0]}
        ]
    }));

    // 3. strap_hinge mounted on a `body` crate box (host 2)
    check_strict_scene("crate_with_strap_hinge", json!({
        "strict": true,
        "items": [
            {"name": "crate", "gen": "body", "spec": {"size": [600, 500, 420], "round": 8, "taper": 1.0}},
            {"name": "h", "gen": "strap_hinge", "spec": {"leaf_len": 140, "open": 40, "reach": 56, "drop": 46}, "at": [0, 290, 446]}
        ]
    }));

    // 4. structural_column carrying a `plate` deck + electrical_box mounted on column face
    check_strict_scene("column_deck_and_ebox", json!({
        "strict": true,
        "items": [
            {"name": "col", "gen": "structural_column", "spec": {"height": 2600, "section": "ibeam", "cap": true}},
            {"name": "deck", "gen": "plate", "spec": {"size": [800, 800], "thickness": 40}, "at": [0, 0, 2600]},
            {"name": "jbox", "gen": "electrical_box", "spec": {"size": [130, 165, 74], "style": "junction"}, "to": "col.front:2,1"}
        ]
    }));

    // 5. Refactored rooftop_ac_unit (single & dual fans) + rooftop_water_tank in strict scene
    check_strict_scene("refactored_ac_and_tank", json!({
        "strict": true,
        "items": [
            {"name": "ac1", "gen": "rooftop_ac_unit", "spec": {"fans": 1, "angle": 25}},
            {"name": "ac2", "gen": "rooftop_ac_unit", "spec": {"box": [1800, 950, 820], "fans": 2, "angle": 15}, "at": [2200, 0, 0]},
            {"name": "tank", "gen": "rooftop_water_tank", "spec": {"diameter": 2600, "barrel_h": 2400, "leg_h": 2000}, "at": [-2800, 0, 0]}
        ]
    }));

    // 6. Refactored roof_skylight_hatch (composing strap_hinge x2 into 1 unified pivot) on warehouse_roof_bay
    check_strict_scene("roof_bay_with_hatch", json!({
        "strict": true,
        "items": [
            {"name": "roof", "gen": "warehouse_roof_bay", "spec": {"mode": "flat", "opening": "hatch"}},
            {"name": "hatch", "gen": "roof_skylight_hatch", "spec": {"kind": "hatch", "open": 45}, "at": [0, 0, 200]}
        ]
    }));
    let out = std::env::temp_dir().join(format!("gen3d_comp_{}_hatch_pivot.glb", std::process::id()));
    let (code, rep) = run_gen3d(
        &["make", "roof_skylight_hatch", "-", "--out", out.to_str().unwrap()],
        Some(&json!({"kind": "hatch", "open": 45}).to_string()),
    );
    let _ = std::fs::remove_file(&out);
    assert_eq!(code, 0, "roof_skylight_hatch make failed: {rep}");
    assert_eq!(rep["motions"], json!(1), "expected 1 unified hatch pivot motion, got: {rep}");
}

#[test]
fn phase_b_civil_and_cargo_cross_host_proof() {
    // 1. Catalog exposes all 8 Phase B sub-assemblies
    let (c1, cat) = run_gen3d(&["catalog", "--role", "sub_assembly"], None);
    assert_eq!(c1, 0, "{cat}");
    let names: Vec<&str> = cat["items"].as_array().unwrap().iter()
        .filter_map(|i| i["name"].as_str())
        .collect();
    for expected in [
        "stair_flight", "railing_fence", "path_deck", "pole_mast",
        "caster_wheel", "pallet_skid", "crate_box", "table_frame",
    ] {
        assert!(names.contains(&expected), "catalog missing Phase B sub_assembly {expected}; got {names:?}");
    }

    // 2. Industrial street corner (B1 + Wave A): road deck + pole mast + stair flight + sloped railing
    check_strict_scene("phase_b1_street_corner", json!({
        "strict": true,
        "items": [
            {"name": "road", "gen": "path_deck", "spec": {"mode": "road_2lane", "length": 4000, "turn_deg": 0}},
            {"name": "pole", "gen": "pole_mast", "spec": {"height": 5400, "arm": "cantilever"}, "at": [3550, 1200, 265]},
            {"name": "stair", "gen": "stair_flight", "spec": {"width": 1000, "steps": 6, "landing_bot": true, "landing_top": true}, "at": [-3550, 400, 265]},
            {"name": "fence", "gen": "railing_fence", "spec": {"length": 1800, "height": 1020, "style": "industrial_tube", "toe_kick": true}, "at": [-3550, 2800, 265], "turn": [0, 0, 90]}
        ]
    }));

    // 3. Rolling cargo station (B2 + Wave 0): table_frame on 4x caster_wheel + pallet_skid + hinged crate_box
    check_strict_scene("phase_b2_rolling_cargo", json!({
        "strict": true,
        "items": [
            {"name": "c_fl", "gen": "caster_wheel", "spec": {"wheel_d": 150, "mount": "plate"}, "at": [-768, -368, 0]},
            {"name": "c_fr", "gen": "caster_wheel", "spec": {"wheel_d": 150, "mount": "plate"}, "at": [768, -368, 0]},
            {"name": "c_bl", "gen": "caster_wheel", "spec": {"wheel_d": 150, "mount": "plate"}, "at": [-768, 368, 0]},
            {"name": "c_br", "gen": "caster_wheel", "spec": {"wheel_d": 150, "mount": "plate"}, "at": [768, 368, 0]},
            {"name": "cart", "gen": "table_frame", "spec": {"size": [1600, 800, 860], "style": "cart", "feet": "socket", "shelf_h": 220}, "at": [0, 0, 192]},
            {"name": "pal", "gen": "pallet_skid", "spec": {"size": [1200, 800], "material": "timber"}, "at": [0, 0, 1052]},
            {"name": "box", "gen": "crate_box", "spec": {"size": [800, 520, 420], "style": "steel_trunk", "lid": "open", "open_deg": 40}, "at": [0, 0, 1196]}
        ]
    }));

    // 4. Verify crate_box folds strap_hinge x2 into 1 unified motion group
    let out = std::env::temp_dir().join(format!("gen3d_comp_{}_crate_pivot.glb", std::process::id()));
    let (code, rep) = run_gen3d(
        &["make", "crate_box", "-", "--out", out.to_str().unwrap()],
        Some(&json!({"size": [800, 520, 460], "style": "steel_trunk", "lid": "open", "open_deg": 42}).to_string()),
    );
    let _ = std::fs::remove_file(&out);
    assert_eq!(code, 0, "crate_box make failed: {rep}");
    assert_eq!(rep["motions"], json!(1), "expected 1 unified crate_box lid pivot motion, got: {rep}");
}

#[test]
fn phase_c_and_wave_e_cross_host_proof() {
    // 1. Catalog exposes all 12 Phase C + Wave E sub-assemblies
    let (c1, cat) = run_gen3d(&["catalog", "--role", "sub_assembly"], None);
    assert_eq!(c1, 0, "{cat}");
    let names: Vec<&str> = cat["items"].as_array().unwrap().iter()
        .filter_map(|i| i["name"].as_str())
        .collect();
    for expected in [
        "pressure_vessel", "sign_fixture", "barrier_block", "control_console",
        "vehicle_wheel", "vehicle_chassis", "hand_tool", "rail_mount",
        "rock_cluster", "branch_tree", "tarp_canopy", "sandbag_wall",
    ] {
        assert!(names.contains(&expected), "catalog missing Phase C/E sub_assembly {expected}; got {names:?}");
    }

    // 2. Track C1 street station: path_deck (Y=0..4000, crown Z=165, sidewalks X=±3000..±4100 Z=265)
    check_strict_scene("phase_c1_street_station", json!({
        "strict": true,
        "items": [
            {"name": "road", "gen": "path_deck", "spec": {"mode": "road_2lane", "length": 4000, "turn_deg": 0}},
            {"name": "jersey", "gen": "barrier_block", "spec": {"style": "jersey", "length": 2400}, "at": [0, 2000, 165]},
            {"name": "bollard", "gen": "barrier_block", "spec": {"style": "bollard"}, "at": [3550, 1200, 265]},
            {"name": "pole", "gen": "pole_mast", "spec": {"height": 5400, "arm": "cantilever"}, "at": [3550, 2400, 265]},
            {"name": "sig", "gen": "sign_fixture", "spec": {"style": "traffic_signal"}, "at": [3550, 2060, 2600]},
            {"name": "desk_kit", "gen": "control_console", "spec": {"style": "angled_desk", "kit_insert": true}, "at": [-3550, 2000, 265]},
            {"name": "rack", "gen": "control_console", "spec": {"style": "server_rack"}, "at": [-3550, 3100, 265]},
            {"name": "cyl", "gen": "pressure_vessel", "spec": {"style": "cylinder"}, "at": [-3550, 1000, 265]}
        ]
    }));

    // 3. Track C2 vehicle + cargo + tool + typed Picatinny rail/scope stack
    check_strict_scene("phase_c2_vehicle_and_rail", json!({
        "strict": true,
        "items": [
            {"name": "truck", "gen": "vehicle_chassis", "spec": {"style": "pickup", "length": 5000, "width": 1920, "clearance": 370, "wheels": true}},
            {"name": "cargo", "gen": "crate_box", "spec": {"size": [800, 520, 420], "style": "timber_crate", "lid": "none"}, "at": [0, -1350, 900]},
            {"name": "ham", "gen": "hand_tool", "spec": {"style": "hammer"}, "at": [1800, 0, 0]},
            {"name": "rail", "gen": "rail_mount", "spec": {"style": "rail_section", "slots": 12}, "at": [1800, 700, 0]},
            {"name": "scope", "gen": "rail_mount", "spec": {"style": "scope_optic"}, "at": [1800, 700, 11]}
        ]
    }));

    // 4. Track E field camp: tarp_canopy + sandbag_wall + rock_cluster + branch_tree
    check_strict_scene("phase_e_field_camp", json!({
        "strict": true,
        "items": [
            {"name": "tent", "gen": "tarp_canopy", "spec": {"style": "a_frame_tent"}},
            {"name": "bags", "gen": "sandbag_wall", "spec": {"style": "curved_bunker", "length": 2200, "courses": 4}, "at": [0, -2400, 0]},
            {"name": "rocks", "gen": "rock_cluster", "spec": {"style": "boulder"}, "at": [2800, 1000, 0]},
            {"name": "crys", "gen": "rock_cluster", "spec": {"style": "crystal_deposit"}, "at": [2800, -1400, 0]},
            {"name": "tree", "gen": "branch_tree", "spec": {"style": "deciduous"}, "at": [-3200, 1200, 0]}
        ]
    }));
}
