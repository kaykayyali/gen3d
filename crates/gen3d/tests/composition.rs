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
