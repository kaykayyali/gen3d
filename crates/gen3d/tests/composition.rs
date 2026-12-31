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

    // 2. Track C1 street station: path_deck + barrier_block + pole_mast + control_console + pressure_vessel
    check_strict_scene("phase_c1_street_station", json!({
        "strict": true,
        "items": [
            {"name": "road", "gen": "path_deck", "spec": {"mode": "road_2lane", "length": 4000, "turn_deg": 0}},
            {"name": "jersey", "gen": "barrier_block", "spec": {"style": "jersey", "length": 2400}, "at": [0, 2000, 165]},
            {"name": "bollard", "gen": "barrier_block", "spec": {"style": "bollard"}, "at": [3550, 1200, 265]},
            {"name": "pole", "gen": "pole_mast", "spec": {"height": 5400, "arm": "cantilever"}, "at": [3550, 2400, 265]},
            {"name": "desk_kit", "gen": "control_console", "spec": {"style": "angled_desk", "posture": "seated", "kit_insert": true}, "at": [-3550, 2000, 265]},
            {"name": "rack", "gen": "control_console", "spec": {"style": "server_rack"}, "at": [-3550, 3100, 265]},
            {"name": "cyl", "gen": "pressure_vessel", "spec": {"style": "cylinder", "guard": true}, "at": [-3550, 1000, 265]}
        ]
    }));

    // 3. Track C2 vehicle + cargo placed via `to: "truck.bed"` (on_site) + trailer (wheels: true) + hand_tool
    check_strict_scene("phase_c2_vehicle_and_cargo_on_site", json!({
        "strict": true,
        "items": [
            {"name": "truck", "gen": "vehicle_chassis", "spec": {"style": "pickup", "length": 5000, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": true}},
            {"name": "cargo", "gen": "crate_box", "spec": {"size": [800, 520, 420], "style": "timber_crate", "lid": "none"}, "to": "truck.bed", "pos": [0.5, 0.5]},
            {"name": "trl", "gen": "vehicle_chassis", "spec": {"style": "trailer", "length": 3400, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": false}, "at": [0, -4500, 0]},
            {"name": "ham", "gen": "hand_tool", "spec": {"style": "hammer"}, "at": [1800, 0, 0]}
        ]
    }));

    // 4. Track E field camp: tarp_canopy (a_frame_tent 95, pole_awning 110, lean_to), sandbag_wall (curved_bunker, sack_pile),
    // rock_cluster (boulder, crystal_deposit 1600/1400/1300 count 5), branch_tree (deciduous, conifer 5800/1800)
    check_strict_scene("phase_e_field_camp", json!({
        "strict": true,
        "items": [
            {"name": "tent", "gen": "tarp_canopy", "spec": {"style": "a_frame_tent", "size": [2200, 2400, 1450], "sag": 95, "guys": true}},
            {"name": "awning", "gen": "tarp_canopy", "spec": {"style": "pole_awning", "size": [2800, 2400, 2100], "sag": 110, "guys": true}, "at": [0, 3600, 0]},
            {"name": "lean", "gen": "tarp_canopy", "spec": {"style": "lean_to", "size": [2200, 2400, 1800], "sag": 95, "guys": true}, "at": [4200, 3600, 0]},
            {"name": "bags", "gen": "sandbag_wall", "spec": {"style": "curved_bunker", "length": 2200, "courses": 4, "curve_deg": 48, "seed": 5}, "at": [0, -2400, 0]},
            {"name": "sacks", "gen": "sandbag_wall", "spec": {"style": "sack_pile", "courses": 4, "seed": 5}, "at": [-2800, -2400, 0]},
            {"name": "rocks", "gen": "rock_cluster", "spec": {"style": "boulder", "size": [1800, 1400, 1150], "count": 4, "seed": 11}, "at": [3200, 1000, 0]},
            {"name": "crys", "gen": "rock_cluster", "spec": {"style": "crystal_deposit", "size": [1600, 1400, 1300], "count": 5, "seed": 11}, "at": [3200, -1400, 0]},
            {"name": "tree", "gen": "branch_tree", "spec": {"style": "deciduous", "height": 5600, "canopy_r": 2000, "seed": 7}, "at": [-3600, 1200, 0]},
            {"name": "pine", "gen": "branch_tree", "spec": {"style": "conifer", "height": 5800, "canopy_r": 1800, "seed": 7}, "at": [-3600, -200, 0]}
        ]
    }));

    // 5. Real typed Port `snap()` and `on_site()` Rhai assemblies via GEN3D_SCRIPTS
    let rhai_proof = r#"
fn help() { #{ role: "scene", makes: "real typed port snap and on_site proof", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    // 5a) pole_mast + sign_fixture connected via shared sign_mount typed Port
    let pole = gen("pole_mast", #{ height: 5400, arm: "cantilever" });
    let sig = gen("sign_fixture", #{ style: "traffic_signal", size: [340, 960], bracket: "pole", state: "green" });
    m.place("pole", pole);
    m.snap("sig", sig, "mount", "pole.sign_mount");

    // 5b) 3-unit barrier_block (jersey) chain snapped end-to-end via left/right barrier_chain ports
    let b0 = gen("barrier_block", #{ style: "jersey", length: 2400, height: 850, stripes: true }).moved([0.0, 3500.0, 0.0]);
    let b1 = gen("barrier_block", #{ style: "jersey", length: 2400, height: 850, stripes: true });
    let b2 = gen("barrier_block", #{ style: "jersey", length: 2400, height: 850, stripes: true });
    m.place("b0", b0);
    m.snap("b1", b1, "left", "b0.right");
    m.snap("b2", b2, "left", "b1.right");

    // 5c) rail_mount (rail_section + scope_optic + foregrip) snapped via picatinny_rail
    let r_top = gen("rail_mount", #{ style: "rail_section", slots: 12 }).moved([3000.0, 0.0, 100.0]);
    let scope = gen("rail_mount", #{ style: "scope_optic" });
    let r_bot = gen("rail_mount", #{ style: "rail_section", slots: 12 }).turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 180.0).moved([3000.0, 0.0, 80.0]);
    let fg = gen("rail_mount", #{ style: "foregrip" });
    m.place("r_top", r_top);
    m.snap("scope", scope, "rail_clamp", "r_top.rail_top");
    m.place("r_bot", r_bot);
    m.snap("fg", fg, "rail_clamp", "r_bot.rail_top");

    // 5d) vehicle_chassis (pickup, wheels: true) + crate_box placed via on_site onto truck.bed
    let truck = gen("vehicle_chassis", #{ style: "pickup", length: 5000, width: 1920, clearance: 370, wheels: true, brake_rotor: true }).moved([-4500.0, 0.0, 0.0]);
    let cargo = gen("crate_box", #{ size: [800, 520, 420], style: "timber_crate", lid: "none" });
    m.place("truck", truck);
    m.on_site("cargo", cargo, "truck.bed", #{ pos: [0.5, 0.5] });
    m
}
"#;
    let rep = run_temp_rhai("m5_snap_onsite_proof", rhai_proof, &[]);
    assert_eq!(rep["ok"], json!(true), "Rhai snap/on_site assembly failed: {rep}");
    assert!(rep["not_merged"].as_array().is_none_or(|a| a.is_empty()), "not_merged={}", rep["not_merged"]);
}

// ============================================================================
// Milestone 5: Direct shape::touch Physical Validators, D-15 9-Cell Matrix, & Negative Regressions
// ============================================================================

static HOOKS_INIT: std::sync::OnceLock<()> = std::sync::OnceLock::new();

fn test_call(gen: &str, spec: &Value) -> Result<shape::Made, Vec<String>> {
    fn read<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T, Vec<String>> {
        serde_json::from_value(v.clone()).map_err(|e| vec![format!("invalid spec: {e}")])
    }
    match gen {
        "run" => gen_run::make(&read(spec)?),
        "plate" => gen_plate::make(&read(spec)?),
        "turned" => gen_turned::make(&read(spec)?),
        "case" => gen_case::make(&read(spec)?),
        "body" => gen_body::make(&read(spec)?),
        "lamp" => gen_lamp::make(&read(spec)?),
        g if gen_kit::is_kit(g) => gen_kit::make(g, &read(spec)?),
        g if gen_script::is_script(g) => gen_script::make(g, spec),
        _ => Err(vec![format!("unknown generator {gen}")]),
    }
}

fn test_fit(_ask: &Value) -> Result<shape::Made, Vec<String>> {
    Err(vec!["fit not used in test_call".into()])
}

fn make_raw(gen: &str, spec: Value, art: shape::style::ArtStyle, qual: &str) -> shape::Made {
    HOOKS_INIT.get_or_init(|| gen_script::hooks(test_call, test_fit));
    let prev_art = shape::style::get();
    let prev_tol = shape::quality::tol();
    shape::style::set(art);
    let tol = shape::quality::LEVELS.iter().find(|l| l.0 == qual).map(|l| l.1);
    shape::quality::set(tol);
    let _ = shape::materials::condition(&Value::Null);
    let res = gen_script::make(gen, &spec);
    shape::style::set(prev_art);
    shape::quality::set(prev_tol);
    res.unwrap_or_else(|e| panic!("{gen} [{}/{}]: {e:?}", art.as_str(), qual))
}

fn run_temp_rhai(name: &str, src: &str, extra_args: &[&str]) -> Value {
    let dir = std::env::temp_dir().join(format!("gen3d_rhai_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{name}.rhai")), src).unwrap();
    let scripts_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
    let env_paths = format!("{};{}", dir.display(), scripts_dir.display());
    let out = dir.join("out.glb");

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_gen3d"));
    cmd.env("GEN3D_SCRIPTS", env_paths)
        .args(["make", name, "-", "--out", out.to_str().unwrap()])
        .args(extra_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"{}").unwrap();
    let res = child.wait_with_output().unwrap();
    let v: Value = serde_json::from_slice(&res.stdout)
        .unwrap_or_else(|_| panic!("{name} exit {}: {}", res.status, String::from_utf8_lossy(&res.stderr)));
    let _ = std::fs::remove_dir_all(&dir);
    v
}

fn snap_made(host: &mut shape::Made, prefix: &str, mut child: shape::Made, child_port: &str, host_port: &str) {
    let cp = child.ports.iter().find(|p| p.name == child_port)
        .unwrap_or_else(|| panic!("child missing port {child_port}"))
        .clone();
    let hp = host.ports.iter().find(|p| p.name == host_port)
        .unwrap_or_else(|| panic!("host missing port {host_port}"))
        .clone();
    assert_eq!(cp.kind, hp.kind, "port kind mismatch: {} vs {}", cp.kind, hp.kind);
    assert!(
        !((cp.gender == "male" && hp.gender == "male") || (cp.gender == "female" && hp.gender == "female")),
        "port gender conflict: {}", cp.gender
    );
    let target_dir = shape::mul(hp.dir, -1.0);
    let rot = shape::Xf::align_dirs(cp.dir, target_dir);
    let t = shape::sub(hp.pos, rot.dir(cp.pos));
    let xf = shape::Xf { t, ..rot };
    child.apply(&xf);
    for p in &mut child.parts { p.name = format!("{prefix}.{}", p.name); }
    for s in &mut child.sites { s.name = format!("{prefix}.{}", s.name); }
    for q in &mut child.ports { q.name = format!("{prefix}.{}", q.name); }
    for mo in &mut child.motions { mo.parts = mo.parts.iter().map(|pn| format!("{prefix}.{pn}")).collect(); }
    host.parts.extend(child.parts);
    host.sites.extend(child.sites);
    host.ports.extend(child.ports);
    host.motions.extend(child.motions);
}

fn parse_glb_bytes(bytes: &[u8]) -> Value {
    assert!(bytes.len() >= 28 && &bytes[..4] == b"glTF");
    let jl = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[20..20 + jl]).unwrap()
}

fn check_non_corroding_under_rusted(mat: &shape::Material) {
    shape::materials::condition(&json!("rusted_out")).unwrap();
    let f = shape::materials::finished(mat);
    let _ = shape::materials::condition(&Value::Null);
    assert_eq!(f["corrosion"], json!(false), "{} must have corrosion=false: {f}", mat.name);
    assert!(f["wear"]["rust"].is_null(), "{} must have zero rust under rusted_out: {f}", mat.name);
}

fn find_part<'a>(parts: &'a [shape::Part], name: &str) -> &'a shape::Part {
    parts.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("missing expected part `{name}`"))
}

fn min_gap_parts(a: &[&shape::Part], b: &[&shape::Part]) -> f64 {
    let mut best = f64::MAX;
    for pa in a {
        for pb in b {
            if shape::touch::intersection_volume(pa, pb).unwrap_or(0.0) > 0.0 {
                return 0.0;
            }
            best = best.min(shape::touch::min_distance(pa, pb));
        }
    }
    best
}

#[test]
fn milestone5_hard_surface_physical_validators_pass() {
    use shape::touch::*;
    use shape::style::ArtStyle::Realistic;

    // 1. pressure_vessel (guard: true & false)
    let pv_guard = make_raw("pressure_vessel", json!({"style": "cylinder", "radius": 115, "height": 1350, "guard": true}), Realistic, "hero");
    assert!(pv_guard.sites.iter().all(|s| s.name != "top"), "hollow guard rim must not publish top Site");
    assert!(pv_guard.report["pressure_vessel"]["wheel_clearance_mm"].as_f64().unwrap() >= 8.0);
    let foot = pv_guard.parts.iter().filter(|p| p.name == "foot_ring").cloned().collect::<Vec<_>>();
    let base_s = pv_guard.sites.iter().find(|s| s.name == "base").unwrap();
    ground_contact_valid(&foot, Some(base_s), 1.0, 120.0, 120.0, 500.0).unwrap();
    let tv = pv_guard.ports.iter().find(|p| p.name == "top_valve").unwrap();
    let mate_plug = shape::Part::rod("mate_plug", shape::FITTING, shape::Frame::at(tv.pos, tv.dir), tv.radius * 1.18, 0.0, 20.0, 20);
    let tv_prof = ConnectorProfile::CircularFlange { radius_mm: tv.radius * 1.18, tol_mm: 2.0 };
    mating_contact(&pv_guard.parts, &[mate_plug], tv.pos, tv.dir, 1.0, tv.radius * 0.4, 0.40, Some(&tv_prof)).unwrap();

    let pv_open = make_raw("pressure_vessel", json!({"style": "cylinder", "radius": 220, "height": 1350, "guard": false}), Realistic, "hero");
    let pv_top = pv_open.sites.iter().find(|s| s.name == "top").expect("unguarded wide cylinder must expose solid top Site");
    site_valid(&pv_open.parts, pv_top, 2.0, 0.65, 30.0, Some([20.0, 20.0])).unwrap();

    let v_wheel = find_part(&pv_guard.parts, "valve_wheel");
    let v_guard = find_part(&pv_guard.parts, "valve_guard");
    let true_wheel_clear = min_distance(v_wheel, v_guard);
    let rep_wheel_clear = pv_guard.report["pressure_vessel"]["wheel_clearance_mm"].as_f64().unwrap();
    assert!(true_wheel_clear >= 8.0, "pressure_vessel true surface handwheel clearance {true_wheel_clear:.2} mm < 8.0 mm");
    assert!((true_wheel_clear - rep_wheel_clear).abs() <= 1.0, "pressure_vessel reported wheel_clearance_mm={rep_wheel_clear:.2} mismatches true GLB surface clearance={true_wheel_clear:.2}");

    // 2. control_console (seated & standing + draft cable gland preservation + LOD consistency)
    let cc_seat = make_raw("control_console", json!({"style": "angled_desk", "size": [1200, 760, 1320], "posture": "seated", "kit_insert": true}), Realistic, "hero");
    assert_eq!(cc_seat.report["control_console"]["posture"], json!("seated"));
    assert!(cc_seat.report["control_console"]["knee_recess_mm"].as_f64().unwrap() >= 220.0);
    let cc_top = cc_seat.sites.iter().find(|s| s.name == "top").unwrap();
    site_valid(&cc_seat.parts, cc_top, 2.0, 0.80, 100.0, Some([200.0, 120.0])).unwrap();
    let cc_sb = cc_seat.sites.iter().find(|s| s.name == "screen_bay").unwrap();
    let cc_cd = cc_seat.sites.iter().find(|s| s.name == "control_deck").unwrap();
    assert!(!cc_sb.taken.is_empty() && !cc_cd.taken.is_empty(), "kit_insert must reserve taken regions on screen_bay and control_deck");
    let cc_base = cc_seat.sites.iter().find(|s| s.name == "base").unwrap();
    ground_contact_valid(&cc_seat.parts, Some(cc_base), 1.5, 800.0, 300.0, 50_000.0).unwrap();

    let cc_stand = make_raw("control_console", json!({"style": "angled_desk", "size": [1200, 760, 1320], "posture": "standing", "kit_insert": true}), Realistic, "hero");
    assert_eq!(cc_stand.report["control_console"]["posture"], json!("standing"));
    assert!(cc_stand.report["control_console"]["deck_z"].as_f64().unwrap() >= 860.0);

    let cc_game = make_raw("control_console", json!({"style": "angled_desk", "size": [1200, 760, 1320], "posture": "seated", "kit_insert": true}), Realistic, "game");
    let cc_draft = make_raw("control_console", json!({"style": "angled_desk", "size": [1200, 760, 1320], "posture": "seated", "kit_insert": true}), Realistic, "draft");
    assert!(cc_draft.parts.iter().any(|p| p.name.starts_with("gland_l")) && cc_draft.parts.iter().any(|p| p.name.starts_with("gland_r")), "draft must preserve cable glands");
    lod_interfaces_consistent(&[("hero", &cc_seat), ("game", &cc_game), ("draft", &cc_draft)], 2.0).unwrap();

    let kb_keys: Vec<&shape::Part> = cc_seat.parts.iter().filter(|p| p.name.starts_with("kb.") && p.name.contains("_key")).collect();
    let disp_btns: Vec<&shape::Part> = cc_seat.parts.iter().filter(|p| p.name.starts_with("disp.") && p.name.contains("_button")).collect();
    assert!(!kb_keys.is_empty(), "angled_desk with kit_insert=true must include keyboard keycaps");
    assert!(!disp_btns.is_empty(), "angled_desk with kit_insert=true must include display buttons");
    for kp in kb_keys.into_iter().chain(disp_btns.into_iter()).chain(
        cc_seat.parts.iter().filter(|p| p.name.starts_with("estop_") || (p.name.starts_with("btn_") && !p.name.starts_with("btn_bezel_")))
    ) {
        assert_ne!(kp.material.name, "M_Kit_Body", "{} must not use rusting M_Kit_Body", kp.name);
        assert_ne!(kp.material.name, "M_Kit_Dark", "{} must not use rusting M_Kit_Dark", kp.name);
        check_non_corroding_under_rusted(&kp.material);
    }

    // 3. sign_fixture (traffic_signal all 5 states + pole_mast snap mating & zero rust on lenses)
    let expected_lit = [
        ("red", [true, false, false]),
        ("amber", [false, true, false]),
        ("green", [false, false, true]),
        ("all", [true, true, true]),
        ("off", [false, false, false]),
    ];
    for (st, want) in expected_lit {
        let sig = make_raw("sign_fixture", json!({"style": "traffic_signal", "size": [340, 960], "bracket": "pole", "state": st}), Realistic, "hero");
        for (idx, &on) in want.iter().enumerate() {
            let lens = sig.parts.iter().find(|p| p.name == format!("sig_{idx}_lens")).unwrap();
            assert_eq!(lens.material.of, "optical_polycarbonate", "state={st} lens {idx}");
            check_non_corroding_under_rusted(&lens.material);
            if on { assert!(lens.material.strength > 0.5, "state={st} lens {idx} must be lit"); }
            else { assert_eq!(lens.material.strength, 0.0, "state={st} lens {idx} must be unlit"); }
        }
    }
    let mut pole_sig = make_raw("pole_mast", json!({"height": 5400, "arm": "cantilever"}), Realistic, "hero");
    let sig_green = make_raw("sign_fixture", json!({"style": "traffic_signal", "size": [340, 960], "bracket": "pole", "state": "green"}), Realistic, "hero");
    let sig_mp = pole_sig.ports.iter().find(|p| p.name == "sign_mount").unwrap().clone();
    snap_made(&mut pole_sig, "sig", sig_green, "mount", "sign_mount");
    let pole_parts: Vec<shape::Part> = pole_sig.parts.iter().filter(|p| !p.name.starts_with("sig.")).cloned().collect();
    let sig_parts: Vec<shape::Part> = pole_sig.parts.iter().filter(|p| p.name.starts_with("sig.")).cloned().collect();
    no_penetration(&pole_parts, &sig_parts, ContactMode::Seated, 2.0).unwrap();
    let sig_clamps: Vec<shape::Part> = sig_parts.iter().filter(|p| p.name.contains("_saddle") || p.name.contains("clamp")).cloned().collect();
    mating_contact(&pole_parts, &sig_clamps, sig_mp.pos, sig_mp.dir, 4.0, 12.0, 0.25, None).unwrap();
    let mast_shaft = find_part(&pole_parts, "mast_shaft");
    let clamp_saddles: Vec<&shape::Part> = sig_parts.iter().filter(|p| p.name.ends_with("_saddle")).collect();
    let clamp_ubolts: Vec<&shape::Part> = sig_parts.iter().filter(|p| p.name.contains("_ubolt_")).collect();
    assert!(!clamp_saddles.is_empty() && !clamp_ubolts.is_empty(), "pole-mounted traffic_signal must emit saddle clamps and U-bolts");
    for bracket in clamp_saddles.into_iter().chain(clamp_ubolts.into_iter()) {
        let (blo, bhi) = bracket.bounds();
        let cz = 0.5 * (blo[2] + bhi[2]);
        assert!((cz - sig_mp.pos[2]).abs() <= 500.0, "{} Z={cz:.1} outside mounting span around {:.1}", bracket.name, sig_mp.pos[2]);
        let gap = min_distance(bracket, mast_shaft);
        assert!(gap <= 1.0, "{} radial gap to mast_shaft is {gap:.2} mm > 1.0 mm", bracket.name);
        let pen = intersection_volume(bracket, mast_shaft).unwrap();
        assert!(pen <= 2.0, "{} penetrates mast_shaft by {pen:.2} mm3 > 2.0 mm3", bracket.name);
    }

    // 4. barrier_block (jersey draft + hero openings + 3-barrier snapped chain)
    for qual in ["draft", "hero"] {
        let jb = make_raw("barrier_block", json!({"style": "jersey", "length": 2400, "height": 850, "stripes": true}), Realistic, qual);
        let j_parts: Vec<shape::Part> = jb.parts.iter().filter(|p| p.name == "jersey_body" || p.name.starts_with("pin_sleeve_")).cloned().collect();
        for sx in [-2400.0 * 0.32, 2400.0 * 0.32] {
            opening_clear(&j_parts, [sx, -350.0, 850.0 * 0.58], [0.0, 1.0, 0.0], 11.0, 700.0, OpeningKind::ThroughPassage)
                .unwrap_or_else(|e| panic!("jersey {qual} lifting hole at {sx}: {e}"));
        }
        for sx in [-2400.0 * 0.25, 2400.0 * 0.25] {
            opening_clear(&j_parts, [sx, -350.0, 38.0], [0.0, 1.0, 0.0], 24.0, 700.0, OpeningKind::ThroughPassage)
                .unwrap_or_else(|e| panic!("jersey {qual} scupper at {sx}: {e}"));
        }
    }
    let mut b_chain = make_raw("barrier_block", json!({"style": "jersey", "length": 2400, "height": 850, "stripes": true}), Realistic, "hero");
    let b1 = make_raw("barrier_block", json!({"style": "jersey", "length": 2400, "height": 850, "stripes": true}), Realistic, "hero");
    let b2 = make_raw("barrier_block", json!({"style": "jersey", "length": 2400, "height": 850, "stripes": true}), Realistic, "hero");
    let joint01 = b_chain.ports.iter().find(|p| p.name == "right").unwrap().clone();
    snap_made(&mut b_chain, "b1", b1, "left", "right");
    snap_made(&mut b_chain, "b2", b2, "left", "b1.right");
    let g0: Vec<shape::Part> = b_chain.parts.iter().filter(|p| !p.name.starts_with("b1.") && !p.name.starts_with("b2.")).cloned().collect();
    let g1: Vec<shape::Part> = b_chain.parts.iter().filter(|p| p.name.starts_with("b1.")).cloned().collect();
    let g2: Vec<shape::Part> = b_chain.parts.iter().filter(|p| p.name.starts_with("b2.")).cloned().collect();
    no_penetration(&g0, &g1, ContactMode::Seated, 2.0).unwrap();
    no_penetration(&g1, &g2, ContactMode::Seated, 2.0).unwrap();
    for y_shoulder in [-100.0, 100.0] {
        mating_contact(&g0, &g1, [joint01.pos[0], y_shoulder, joint01.pos[2]], joint01.dir, 4.0, 25.0, 0.60, None).unwrap();
    }
    mating_contact(&g0, &g1, joint01.pos, joint01.dir, 4.0, 135.0, 0.30, None).unwrap();

    // 5. rail_mount (fastener clearance <= 11.8, non-corroding anodized_aluminum, muzzle_out in help, scope snap)
    let rm_help = gen_script::help("rail_mount");
    let rm_ports = rm_help["fits"]["ports"].as_array().unwrap();
    assert!(rm_ports.iter().any(|v| v == "muzzle_out"), "help().fits.ports must list muzzle_out: {rm_ports:?}");
    let mut rail = make_raw("rail_mount", json!({"style": "rail_section", "slots": 12}), Realistic, "hero");
    let rail_body = rail.parts.iter().find(|p| p.name == "rail_body").unwrap();
    assert_eq!(rail_body.material.of, "anodized_aluminum");
    check_non_corroding_under_rusted(&rail_body.material);
    for screw in rail.parts.iter().filter(|p| p.name.starts_with("rail_screw_")) {
        assert!(screw.bounds().1[2] <= 11.8, "fastener {} protrudes above rail_top (Z={:.2} > 11.8)", screw.name, screw.bounds().1[2]);
    }
    let scope = make_raw("rail_mount", json!({"style": "scope_optic"}), Realistic, "hero");
    let r_top = rail.ports.iter().find(|p| p.name == "rail_top").unwrap().clone();
    snap_made(&mut rail, "scope", scope, "rail_clamp", "rail_top");
    let r_parts: Vec<shape::Part> = rail.parts.iter().filter(|p| !p.name.starts_with("scope.")).cloned().collect();
    let s_parts: Vec<shape::Part> = rail.parts.iter().filter(|p| p.name.starts_with("scope.")).cloned().collect();
    let tooth_prof = ConnectorProfile::RectangularPlate { half_x_mm: 4.2, half_y_mm: 1.8, tol_mm: 0.6 };
    for ty in [-50.0, -40.0, 40.0, 50.0] {
        mating_contact(&r_parts, &s_parts, [r_top.pos[0], ty, r_top.pos[2]], r_top.dir, 2.0, 2.0, 0.60, Some(&tooth_prof)).unwrap();
    }
    let rail_len = rail.report["rail_mount"]["length"].as_f64().unwrap();
    let reported_slots = rail.report["rail_mount"]["slots"].as_u64().unwrap() as usize;
    let rail_body_ref = find_part(&r_parts, "rail_body");
    let mut actual_cut_slots = 0usize;
    let mut prev_solid = false;
    let mut sy = -(rail_len * 0.5 - 2.0);
    while sy <= rail_len * 0.5 - 2.0 {
        let solid = rail_body_ref.holds([0.0, sy, 10.5]);
        if prev_solid && !solid {
            actual_cut_slots += 1;
        }
        prev_solid = solid;
        sy += 0.5;
    }
    assert_eq!(actual_cut_slots, 12, "rail_section(slots=12) cut {actual_cut_slots} slots instead of 12");
    assert_eq!(actual_cut_slots, reported_slots, "actual cut slot count ({actual_cut_slots}) != reported slots ({reported_slots})");

    // 6. hand_tool (hammer, axe, pickaxe: eye opening pre/post assembly, ground contact, length, hang port)
    let ham = make_raw("hand_tool", json!({"style": "hammer", "length": 0}), Realistic, "hero");
    let h_lo = shape::bounds(&ham.parts).0[1];
    let h_hi = shape::bounds(&ham.parts).1[1];
    assert!((ham.report["hand_tool"]["length"].as_f64().unwrap() - 340.0).abs() < 0.5);
    assert!(((h_hi - h_lo) - 340.0).abs() < 0.5);
    let ham_base = ham.sites.iter().find(|s| s.name == "base").unwrap();
    ground_contact_valid(&ham.parts, Some(ham_base), 1.5, 40.0, 30.0, 500.0).unwrap();
    let hang_p = ham.ports.iter().find(|p| p.name == "hang").unwrap();
    assert!(ham.parts.iter().all(|p| !p.holds(hang_p.pos)), "hammer hang port {:?} must lie outside solid steel", hang_p.pos);
    let eye_origin = [0.0, 340.0 - 20.2 - 19.0, 16.5];
    let head_only: Vec<shape::Part> = ham.parts.iter().filter(|p| !p.name.starts_with("hammer_handle") && p.name != "tenon_endgrain").cloned().collect();
    opening_clear(&head_only, eye_origin, [0.0, 1.0, 0.0], 7.0, 38.0, OpeningKind::ThroughPassage).unwrap();
    let ham_socket_view: Vec<shape::Part> = ham.parts.iter().filter(|p| p.name != "tenon_endgrain").cloned().collect();
    opening_clear(&ham_socket_view, eye_origin, [0.0, 1.0, 0.0], 7.0, 38.0, OpeningKind::OccupiedSocket { seated_part_prefix: "hammer_handle" }).unwrap();
    let h_handle = find_part(&ham.parts, "hammer_handle");
    if let Some(endgrain) = ham.parts.iter().find(|p| p.name == "tenon_endgrain") {
        assert!(min_gap_parts(&[endgrain], &[h_handle]) <= 0.05, "tenon_endgrain detached from hammer_handle");
        assert!(endgrain.bounds().0[1] >= 300.0 && endgrain.bounds().1[1] <= 340.0, "tenon_endgrain outside hammer eye");
    }
    let h_wedge = find_part(&ham.parts, "hammer_handle_wedge");
    let h_head = find_part(&ham.parts, "head_cheek");
    let d_handle_head = min_gap_parts(&[h_handle], &[h_head]);
    let d_wedge_head = min_gap_parts(&[h_wedge], &[h_head]);
    assert!(d_handle_head <= 0.05, "hammer_handle tenon does not touch head_cheek eye (gap={d_handle_head:.3} mm > 0.05 mm)");
    assert!(d_wedge_head <= 0.05, "hammer_handle_wedge does not touch head_cheek eye (gap={d_wedge_head:.3} mm > 0.05 mm)");

    for (st, handle_pfx, hz, hy_off, depth) in [
        ("axe", "axe_helve", 18.0, 64.0, 56.0),
        ("pickaxe", "pick_haft", 23.0, 33.0, 62.0),
    ] {
        let tool = make_raw("hand_tool", json!({"style": st, "length": 0}), Realistic, "hero");
        let t_len = tool.report["hand_tool"]["length"].as_f64().unwrap();
        let b = shape::bounds(&tool.parts);
        assert!((t_len - (b.1[1] - b.0[1])).abs() < 1.0, "{st} length mismatch");
        let tb = tool.sites.iter().find(|s| s.name == "base").unwrap();
        ground_contact_valid(&tool.parts, Some(tb), 1.5, 40.0, 45.0, 1500.0).unwrap();
        let hp = tool.ports.iter().find(|p| p.name == "hang").unwrap();
        assert!(tool.parts.iter().all(|p| !p.holds(hp.pos)), "{st} hang port inside solid steel");
        let head: Vec<shape::Part> = tool.parts.iter().filter(|p| !p.name.starts_with(handle_pfx)).cloned().collect();
        let y0 = (b.1[1] - hy_off) - depth * 0.5;
        opening_clear(&head, [0.0, y0, hz], [0.0, 1.0, 0.0], 8.0, depth, OpeningKind::ThroughPassage).unwrap();
        opening_clear(&tool.parts, [0.0, y0, hz], [0.0, 1.0, 0.0], 8.0, depth, OpeningKind::OccupiedSocket { seated_part_prefix: handle_pfx }).unwrap();
    }
}

#[test]
fn milestone5_vehicle_wheel_and_chassis_physical_validators_pass() {
    use shape::touch::*;
    use shape::style::ArtStyle::Realistic;

    // 1. vehicle_wheel (offroad brake_rotor: true & false)
    for has_rotor in [true, false] {
        let wh = make_raw("vehicle_wheel", json!({"style": "offroad", "diameter": 740, "width": 245, "lugs": 6, "brake_rotor": has_rotor}), Realistic, "hero");
        let gsite = wh.sites.iter().find(|s| s.name == "ground").unwrap();
        ground_contact_valid(&wh.parts, Some(gsite), 1.5, 100.0, 40.0, 2000.0).unwrap();

        let min_z = shape::bounds(&wh.parts).0[2];
        let z_cut = min_z + 1.0;
        let mut low_xy: Vec<[f64; 2]> = Vec::new();
        for p in &wh.parts {
            for v in &p.v {
                if v[2] <= z_cut {
                    low_xy.push([v[0], v[1]]);
                }
            }
            for tri in &p.t {
                for k in 0..3 {
                    let p0 = p.v[tri[k] as usize];
                    let p1 = p.v[tri[(k + 1) % 3] as usize];
                    let dz0 = p0[2] - z_cut;
                    let dz1 = p1[2] - z_cut;
                    if (dz0 < 0.0 && dz1 > 0.0) || (dz0 > 0.0 && dz1 < 0.0) {
                        let t = (z_cut - p0[2]) / (p1[2] - p0[2]);
                        low_xy.push([p0[0] + t * (p1[0] - p0[0]), p0[1] + t * (p1[1] - p0[1])]);
                    }
                }
            }
        }
        assert!(!low_xy.is_empty(), "brake_rotor={has_rotor}: no geometry within Z <= min_z + 1.0 mm");
        let (mut vx0, mut vx1, mut vy0, mut vy1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for xy in low_xy {
            vx0 = vx0.min(xy[0]); vx1 = vx1.max(xy[0]);
            vy0 = vy0.min(xy[1]); vy1 = vy1.max(xy[1]);
        }
        let (vx_span, vy_span) = (vx1 - vx0, vy1 - vy0);
        assert!((gsite.size[0] - vx_span).abs() <= vx_span * 0.15 + 5.0, "brake_rotor={has_rotor}: ground site X={:.1} vs Z<=1mm span={vx_span:.1}", gsite.size[0]);
        assert!((gsite.size[1] - vy_span).abs() <= vy_span * 0.15 + 5.0, "brake_rotor={has_rotor}: ground site Y={:.1} vs Z<=1mm span={vy_span:.1}", gsite.size[1]);

        let tread = wh.parts.iter().find(|p| p.name == "tire_tread").unwrap();
        let max_tread_r = tread.v.iter().map(|v| v[1].hypot(v[2] - 370.0)).fold(0.0, f64::max);
        assert!(max_tread_r <= 370.5, "brake_rotor={has_rotor}: tread outer radius {max_tread_r:.2} > 370.5 mm");

        let beads: Vec<shape::Part> = wh.parts.iter().filter(|p| (p.name.starts_with("bead_") && !p.name.starts_with("bead_ring_")) || p.name == "beadlock_ring").cloned().collect();
        assert!(beads.iter().any(|p| p.name.starts_with("bead_") && !p.name.starts_with("bead_ring_")), "offroad hero wheel must include beadlock bolts");
        let tire_rubber: Vec<shape::Part> = wh.parts.iter().filter(|p| p.name == "tire_carcass" || p.name == "tire_tread" || p.name.starts_with("sw_rib_") || p.name.starts_with("bead_ring_")).cloned().collect();
        no_penetration(&beads, &tire_rubber, ContactMode::Seated, 0.0).unwrap();

        if has_rotor {
            assert_eq!(wh.motions.len(), 1);
            assert!(!wh.motions[0].parts.iter().any(|n| n.contains("caliper")), "caliper must be excluded from spin motions");
            swept_clearance(&wh.parts, &wh.motions, 2.0).unwrap();

            let cal = find_part(&wh.parts, "caliper");
            let brk = find_part(&wh.parts, "caliper_bracket");
            let cmnt = find_part(&wh.parts, "caliper_mount");
            let d_cb = min_distance(cal, brk);
            assert!(d_cb <= 0.1, "caliper vs caliper_bracket gap {d_cb:.3} mm > 0.1 mm");
            let d_bm = min_distance(brk, cmnt);
            assert!(d_bm <= 0.1, "caliper_bracket vs caliper_mount gap {d_bm:.3} mm > 0.1 mm");
            let carriers: Vec<&shape::Part> = wh.parts.iter()
                .filter(|p| p.name == "caliper_mount" || p.name.contains("carrier") || p.name.contains("stub") || p.name.contains("hub_flange"))
                .collect();
            assert!(!carriers.is_empty(), "standalone vehicle_wheel with brake_rotor=true must include a stationary hub carrier / stub arm");
            let d_bc = min_gap_parts(&[brk], &carriers);
            assert!(d_bc <= 0.1, "standalone caliper_bracket vs hub carrier/stub gap {d_bc:.3} mm > 0.1 mm");

            let rotor_disc = find_part(&wh.parts, "brake_rotor");
            let hub_off = wh.report["vehicle_wheel"]["hub_off"].as_f64().unwrap();
            let rotor_hat = wh.parts.iter().filter(|p| p.name == "rotor_hat").cloned().collect::<Vec<_>>();
            let hat_vol = intersection_volume(rotor_disc, &rotor_hat[0]).unwrap();
            assert!(hat_vol <= 1.0, "brake_rotor overlaps rotor_hat by {hat_vol:.2} mm3 > 1.0 mm3");
            let hub_plate = wh.parts.iter().filter(|p| p.name == "wheel_hub_plate").cloned().collect::<Vec<_>>();
            let mate_x = rotor_hat[0].bounds().1[0];
            assert!(mate_x > -hub_off + 5.0);
            mating_contact(&rotor_hat, &hub_plate, [mate_x, 0.0, 370.0], [1.0, 0.0, 0.0], 1.0, 20.0, 0.65, None).unwrap();
        }
    }

    // 2. vehicle_chassis (pickup wheels: true with brake_rotor: true & false; trailer wheels: true)
    for (has_rotor, qual) in [(true, "hero"), (false, "game")] {
        let truck = make_raw("vehicle_chassis", json!({"style": "pickup", "length": 5000, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": has_rotor}), Realistic, qual);
        let p_off = truck.report["vehicle_chassis"]["track_half_w"].as_f64().unwrap();
        let fy = truck.report["vehicle_chassis"]["wheelbase_f"].as_f64().unwrap();
        let ry = truck.report["vehicle_chassis"]["wheelbase_r"].as_f64().unwrap();
        let az = truck.report["vehicle_chassis"]["axle_z"].as_f64().unwrap();

        // Check all 4 wheel hub mating contacts (<= 1.0 mm gap)
        let hub_mate_part = if has_rotor { "rotor_hat" } else { "wheel_hub_plate" };
        for (w_pfx, f_name, px, py, nx) in [
            ("w_fl.", "carrier_flange_-1", -p_off, fy, -1.0),
            ("w_fr.", "carrier_flange_1", p_off, fy, 1.0),
            ("w_rl.", "hub_flange_r_-1", -p_off, ry, -1.0),
            ("w_rr.", "hub_flange_r_1", p_off, ry, 1.0),
        ] {
            let flange: Vec<shape::Part> = truck.parts.iter().filter(|p| p.name == f_name).cloned().collect();
            let wheel_hub: Vec<shape::Part> = truck.parts.iter().filter(|p| p.name == format!("{w_pfx}{hub_mate_part}")).cloned().collect();
            mating_contact(&flange, &wheel_hub, [px, py, az], [nx, 0.0, 0.0], 1.0, 25.0, 0.65, None)
                .unwrap_or_else(|e| panic!("pickup brake_rotor={has_rotor} {w_pfx} hub mating: {e}"));
        }

        // Check zero tire vs bed_floor / bed_tub intersection
        let rear_tires: Vec<shape::Part> = truck.parts.iter()
            .filter(|p| p.name.starts_with("w_rl.tire_") || p.name.starts_with("w_rr.tire_"))
            .cloned().collect();
        let bed_parts: Vec<shape::Part> = truck.parts.iter()
            .filter(|p| p.name == "bed_floor" || p.name.starts_with("bed_tub_"))
            .cloned().collect();
        no_penetration(&rear_tires, &bed_parts, ContactMode::Rotating, 0.5).unwrap();

        // Side mirrors connected to front doors via mirror_mount -> mirror_arm -> mirror
        attachment_connected(&truck.parts, &["flank_f_"], &["mirror_mount_"], None, 1.0).unwrap();
        attachment_connected(&truck.parts, &["mirror_mount_"], &["mirror_arm_"], None, 1.0).unwrap();
        for sx in [-1, 1] {
            let arm = truck.parts.iter().find(|p| p.name == format!("mirror_arm_{sx}")).unwrap();
            let housing = truck.parts.iter().find(|p| p.name == format!("mirror_{sx}")).unwrap();
            assert!(touch(arm, housing) || min_distance(arm, housing) <= 1.0, "mirror_{sx} detached from mirror_arm_{sx}");
        }

        // Bounded steering (+-28 deg) + spin swept clearance check (at game detail for fast debug runtime)
        let truck_g_owned = (qual != "game").then(|| {
            make_raw("vehicle_chassis", json!({"style": "pickup", "length": 5000, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": has_rotor}), Realistic, "game")
        });
        let truck_g = truck_g_owned.as_ref().unwrap_or(&truck);
        let front_steer_fl: Vec<shape::csg::Motion> = truck_g.motions.iter()
            .filter(|m| m.parts.iter().any(|pn| pn.starts_with("carrier_f_-1")))
            .cloned().collect();
        let left_arch: Vec<shape::Part> = truck_g.parts.iter()
            .filter(|p| p.name.starts_with("well_wall_f_-1") || p.name.starts_with("well_top_f_-1") || p.name.starts_with("flare_f_-1") || p.name == "flank_f_l" || p.name.starts_with("frame_rail_-"))
            .cloned().collect();
        let fl_steer_parts: Vec<shape::Part> = truck_g.parts.iter()
            .filter(|p| p.name.starts_with("carrier_f_-1") || p.name == "w_fl.tire_carcass" || p.name == "w_fl.caliper")
            .cloned().collect();
        let fl_steer_mot: Vec<shape::csg::Motion> = front_steer_fl.iter().map(|m| {
            let mut m2 = m.clone();
            m2.parts.retain(|pn| fl_steer_parts.iter().any(|p| &p.name == pn));
            m2
        }).collect();
        swept_clearance_between(&fl_steer_parts, &left_arch, &fl_steer_mot, 2.0)
            .unwrap_or_else(|e| panic!("pickup brake_rotor={has_rotor} steer swept_clearance: {e}"));
        let m_spin_fl = truck_g.motions.iter().find(|m| m.parts.iter().all(|pn| pn.starts_with("w_fl."))).unwrap();
        for &steer_deg in &[-28.0, 0.0, 28.0] {
            let x_steer = shape::Xf::about(front_steer_fl[0].o, front_steer_fl[0].axis, steer_deg);
            for &spin_deg in &[0.0, 45.0] {
                let x_spin = shape::Xf::about(m_spin_fl.o, m_spin_fl.axis, spin_deg);
                let mut posed: Vec<shape::Part> = truck_g.parts.iter()
                    .filter(|p| p.name == "w_fl.tire_tread")
                    .cloned().collect();
                for p in &mut posed {
                    for v in &mut p.v { *v = x_steer.p(x_spin.p(*v)); }
                }
                no_penetration(&posed, &left_arch, ContactMode::Rotating, 0.5)
                    .unwrap_or_else(|e| panic!("pickup brake_rotor={has_rotor} w_fl steer={steer_deg} spin={spin_deg}: {e}"));
            }
        }

        // Nested GLB MOTION_* hierarchy verification (after merge_with_identity + godot/collision export)
        let mr = shape::csg::merge_with_identity(truck_g.parts.clone(), &truck_g.motions, &truck_g.separables(), &truck_g.regions()).unwrap();
        let opts = shape::ExportOpts {
            art_style: Realistic,
            atlas: false,
            godot: true,
            collision: true,
            motions: mr.motions.clone(),
            ..Default::default()
        };
        let bytes = shape::glb_export_regions(&mr.parts, &truck_g.ports, &[], &opts, &mr.regions);
        let glb = parse_glb_bytes(&bytes);
        let nodes = glb["nodes"].as_array().unwrap();
        let mot_nodes: Vec<&Value> = nodes.iter().filter(|n| n["name"].as_str().is_some_and(|s| s.starts_with("MOTION_") && !s.ends_with("-colonly"))).collect();
        assert_eq!(mot_nodes.len(), 6, "expected 6 MOTION_* nodes (2 steering + 4 wheel spins), got {}", mot_nodes.len());
        let nested_children = mot_nodes.iter().filter(|n| !n["extras"]["motion"]["parent"].is_null()).count();
        assert_eq!(nested_children, 2, "expected 2 front wheel spin MOTION_* nodes parented under steering carriers");
        for mn in &mot_nodes {
            assert!(mn["extras"]["motion"]["pivot_mm"].is_array());
            assert!(mn["extras"]["motion"]["axis"].is_array());
            assert!(mn["translation"].is_array());
        }
        assert!(nodes.iter().any(|n| n["name"].as_str().is_some_and(|s| s.starts_with("MOTION_") && s.ends_with("-colonly"))));

        if qual == "hero" && has_rotor {
            // Front axle beam <-> C-yoke (yoke_arm -> yoke_neck -> yoke_pin) <-> steering uprights <-> wheel flanges (<= 0.1 mm)
            let axle_f = find_part(&truck.parts, "axle_f_beam");
            let diff_f = find_part(&truck.parts, "diff_f");
            assert!(min_gap_parts(&[axle_f], &[diff_f]) <= 0.1, "axle_f_beam detached from diff_f");
            for sx in [-1, 1] {
                let upright = find_part(&truck.parts, &format!("carrier_f_{sx}_upright"));
                let spindle = find_part(&truck.parts, &format!("carrier_f_{sx}_spindle"));
                let flange = find_part(&truck.parts, &format!("carrier_flange_{sx}"));
                let d_su = min_gap_parts(&[upright], &[spindle]);
                let d_sf = min_gap_parts(&[spindle], &[flange]);
                assert!(d_su <= 0.1, "carrier_f_{sx}_upright vs spindle gap {d_su:.3} mm > 0.1 mm");
                assert!(d_sf <= 0.1, "carrier_f_{sx}_spindle vs carrier_flange_{sx} gap {d_sf:.3} mm > 0.1 mm");
                for sz in [-1, 1] {
                    let y_arm = find_part(&truck.parts, &format!("yoke_arm_{sx}_{sz}"));
                    let y_neck = find_part(&truck.parts, &format!("yoke_neck_{sx}_{sz}"));
                    let y_pin = find_part(&truck.parts, &format!("yoke_pin_{sx}_{sz}"));
                    let bj = find_part(&truck.parts, &format!("carrier_f_{sx}_bj_{sz}"));
                    assert!(min_gap_parts(&[axle_f], &[y_arm]) <= 0.1, "axle_f_beam vs yoke_arm_{sx}_{sz} > 0.1 mm");
                    assert!(min_gap_parts(&[y_arm], &[y_neck]) <= 0.1, "yoke_arm_{sx}_{sz} vs yoke_neck_{sx}_{sz} > 0.1 mm");
                    assert!(min_gap_parts(&[y_neck], &[y_pin]) <= 0.1, "yoke_neck_{sx}_{sz} vs yoke_pin_{sx}_{sz} > 0.1 mm");
                    assert!(min_gap_parts(&[y_pin], &[bj]) <= 0.1, "yoke_pin_{sx}_{sz} vs carrier_f_{sx}_bj_{sz} > 0.1 mm");
                }
            }

            // Drivetrain chain: diff_f <-> driveshaft_f <-> transfer_case <-> driveshaft <-> axle_r_diff (<= 0.1 mm)
            let tcase = find_part(&truck.parts, "transfer_case");
            let ds_f = find_part(&truck.parts, "driveshaft_f");
            let ds = find_part(&truck.parts, "driveshaft");
            let diff_r = find_part(&truck.parts, "axle_r_diff");
            assert!(min_gap_parts(&[ds_f], &[diff_f]) <= 0.1, "driveshaft_f vs diff_f gap > 0.1 mm");
            assert!(min_gap_parts(&[ds_f], &[tcase]) <= 0.1, "driveshaft_f vs transfer_case gap > 0.1 mm");
            assert!(min_gap_parts(&[ds], &[tcase]) <= 0.1, "driveshaft vs transfer_case gap > 0.1 mm");
            assert!(min_gap_parts(&[ds], &[diff_r]) <= 0.1, "driveshaft vs axle_r_diff gap > 0.1 mm");

            // Cab interior connected to floorpan/firewall (0 floating interior parts, <= 0.1 mm)
            let floorpan = find_part(&truck.parts, "cab_floorpan");
            let firewall = find_part(&truck.parts, "cab_firewall");
            let dash = find_part(&truck.parts, "cab_dash");
            let console = find_part(&truck.parts, "cab_console");
            let st_col = find_part(&truck.parts, "steer_col");
            let st_hub = find_part(&truck.parts, "steer_hub");
            let st_whl = find_part(&truck.parts, "steer_wheel");
            let st_spokes: Vec<&shape::Part> = truck.parts.iter().filter(|p| p.name.starts_with("steer_spoke_")).collect();
            assert!(!st_spokes.is_empty(), "missing steer_spoke_* parts");
            assert!(min_gap_parts(&[dash], &[firewall]) <= 0.1, "cab_dash detached from cab_firewall");
            assert!(min_gap_parts(&[console], &[floorpan]) <= 0.1, "cab_console detached from cab_floorpan");
            assert!(min_gap_parts(&[console], &[dash]) <= 0.1, "cab_console detached from cab_dash");
            assert!(min_gap_parts(&[st_col], &[dash]) <= 0.1, "steer_col detached from cab_dash");
            assert!(min_gap_parts(&[st_hub], &[st_col]) <= 0.1, "steer_hub detached from steer_col");
            assert!(min_gap_parts(&[st_hub], &st_spokes) <= 0.1, "steer_spoke_* detached from steer_hub");
            assert!(min_gap_parts(&[st_whl], &st_spokes) <= 0.1, "steer_wheel detached from steer_spoke_*");
            for sx in [-1, 1] {
                let rails: Vec<&shape::Part> = truck.parts.iter().filter(|p| p.name.starts_with(&format!("seat_rail_{sx}_"))).collect();
                let posts: Vec<&shape::Part> = truck.parts.iter().filter(|p| p.name.starts_with(&format!("hr_post_{sx}_"))).collect();
                assert_eq!(rails.len(), 2, "expected 2 seat_rail_{sx}_*");
                assert_eq!(posts.len(), 2, "expected 2 hr_post_{sx}_*");
                let sb = find_part(&truck.parts, &format!("seat_base_{sx}"));
                let sk = find_part(&truck.parts, &format!("seat_back_{sx}"));
                let hr = find_part(&truck.parts, &format!("headrest_{sx}"));
                for rl in &rails {
                    assert!(min_gap_parts(&[rl], &[floorpan]) <= 0.1, "{} detached from cab_floorpan", rl.name);
                    assert!(min_gap_parts(&[sb], &[rl]) <= 0.1, "seat_base_{sx} detached from {}", rl.name);
                }
                assert!(min_gap_parts(&[sk], &[sb]) <= 0.1, "seat_back_{sx} detached from seat_base_{sx}");
                for hp in &posts {
                    assert!(min_gap_parts(&[hp], &[sk]) <= 0.1, "{} detached from seat_back_{sx}", hp.name);
                    assert!(min_gap_parts(&[hr], &[hp]) <= 0.1, "headrest_{sx} detached from {}", hp.name);
                }
            }

            // Windshield wipers (wiper_piv_* -> wiper_arm_* -> wiper_*) contact cowl & windshield glass (<= 0.5 mm)
            let cowl = find_part(&truck.parts, "cowl_panel");
            let hood = find_part(&truck.parts, "hood_deck");
            let ws = find_part(&truck.parts, "glass_windshield");
            for sx in [-1, 1] {
                let piv = find_part(&truck.parts, &format!("wiper_piv_{sx}"));
                let arm = find_part(&truck.parts, &format!("wiper_arm_{sx}"));
                let blade = find_part(&truck.parts, &format!("wiper_{sx}"));
                assert!(min_gap_parts(&[piv], &[cowl, hood, firewall]) <= 0.5, "{} detached from cowl", piv.name);
                assert!(min_gap_parts(&[arm], &[piv]) <= 0.5, "{} detached from {}", arm.name, piv.name);
                assert!(min_gap_parts(&[blade], &[arm]) <= 0.5, "{} detached from {}", blade.name, arm.name);
                assert!(min_gap_parts(&[blade], &[ws]) <= 0.5, "{} detached from glass_windshield", blade.name);
            }

            // Side windows engage A-pillars (<= 1.0 mm)
            for sx in [-1, 1] {
                let sw = find_part(&truck.parts, &format!("glass_side_{sx}"));
                let pa = find_part(&truck.parts, &format!("pillar_a_{sx}"));
                assert!(min_gap_parts(&[sw], &[pa]) <= 1.0, "glass_side_{sx} gap to pillar_a_{sx} > 1.0 mm");
            }

            // Brake calipers attached via caliper_bracket/caliper_mount to front uprights & rear axle housing (<= 0.1 mm)
            for (w_pfx, sx) in [("w_fl.", -1), ("w_fr.", 1)] {
                let mnts: Vec<&shape::Part> = truck.parts.iter().filter(|p| p.name == format!("{w_pfx}caliper_mount") || p.name == format!("{w_pfx}caliper_bracket")).collect();
                let ups: Vec<&shape::Part> = truck.parts.iter().filter(|p| p.name.starts_with(&format!("carrier_f_{sx}_")) || p.name == format!("carrier_flange_{sx}") || p.name == format!("carrier_brk_gusset_{sx}")).collect();
                let gap = min_gap_parts(&mnts, &ups);
                assert!(gap <= 0.1, "{w_pfx} caliper mount detached from carrier_f_{sx}: gap={gap:.3} mm > 0.1 mm");
            }
            for (w_pfx, sx) in [("w_rl.", -1), ("w_rr.", 1)] {
                let mnts: Vec<&shape::Part> = truck.parts.iter().filter(|p| p.name == format!("{w_pfx}caliper_mount") || p.name == format!("{w_pfx}caliper_bracket")).collect();
                let rear_hsg: Vec<&shape::Part> = truck.parts.iter().filter(|p| p.name == "axle_r_tube" || p.name == format!("axle_r_flange_{sx}") || p.name == format!("hub_flange_r_{sx}") || p.name == format!("rear_brk_gusset_{sx}")).collect();
                let gap = min_gap_parts(&mnts, &rear_hsg);
                assert!(gap <= 0.1, "{w_pfx} caliper mount detached from rear axle housing: gap={gap:.3} mm > 0.1 mm");
            }

            // Rear axle does not intersect wheel-well walls (<= 1.0 mm3)
            let rear_axle: Vec<shape::Part> = truck.parts.iter()
                .filter(|p| p.name == "axle_r_tube" || p.name.starts_with("axle_r_flange_") || p.name == "axle_r_diff")
                .cloned().collect();
            let rear_wells: Vec<shape::Part> = truck.parts.iter()
                .filter(|p| p.name.starts_with("well_wall_r_") || p.name.starts_with("well_top_r_") || p.name.starts_with("bed_tub_wall_"))
                .cloned().collect();
            no_penetration(&rear_axle, &rear_wells, ContactMode::Seated, 1.0).unwrap();
        }
    }

    // 3. trailer (wheels: true, brake_rotor: false & true)
    for has_rotor in [false, true] {
        let trl = make_raw("vehicle_chassis", json!({"style": "trailer", "length": 3400, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": has_rotor}), Realistic, "game");
        let p_off = trl.report["vehicle_chassis"]["track_half_w"].as_f64().unwrap();
        let az = trl.report["vehicle_chassis"]["axle_z"].as_f64().unwrap();
        let hub_mate_part = if has_rotor { "rotor_hat" } else { "wheel_hub_plate" };
        for (w_pfx, f_name, px, nx) in [("w_l.", "hub_flange_r_-1", -p_off, -1.0), ("w_r.", "hub_flange_r_1", p_off, 1.0)] {
            let flange: Vec<shape::Part> = trl.parts.iter().filter(|p| p.name == f_name).cloned().collect();
            let wheel_hub: Vec<shape::Part> = trl.parts.iter().filter(|p| p.name == format!("{w_pfx}{hub_mate_part}")).cloned().collect();
            mating_contact(&flange, &wheel_hub, [px, 0.0, az], [nx, 0.0, 0.0], 1.0, 25.0, 0.65, None).unwrap();
        }
        let tires: Vec<shape::Part> = trl.parts.iter().filter(|p| p.name.contains(".tire_")).cloned().collect();
        let deck: Vec<shape::Part> = trl.parts.iter().filter(|p| p.name == "trailer_deck").cloned().collect();
        no_penetration(&tires, &deck, ContactMode::Rotating, 0.5).unwrap();
    }
}

#[test]
fn milestone5_organic_and_cloth_physical_validators_pass() {
    use shape::touch::*;
    use shape::style::ArtStyle::Realistic;

    std::thread::scope(|sc| {
        let h_tarp = sc.spawn(|| {
            // 1. tarp_canopy (a_frame_tent sag: 95, pole_awning sag: 110, lean_to)
            let tent = make_raw("tarp_canopy", json!({"style": "a_frame_tent", "size": [2200, 2400, 1450], "sag": 95, "guys": true}), Realistic, "hero");
            let roof_panels: Vec<&shape::Part> = tent.parts.iter().filter(|p| p.name == "tent_roof" || p.name.starts_with("tent_roof_")).collect();
            assert!(!roof_panels.is_empty(), "a_frame_tent missing tent_roof panels");
            let ridge = tent.parts.iter().find(|p| p.name == "ridge_pole").unwrap();
            let ridge_gap = min_gap_parts(&roof_panels, &[ridge]);
            assert!(ridge_gap <= 2.0, "a_frame_tent roof-to-ridgepole gap {ridge_gap:.2} mm > 2.0 mm");
            for rope in tent.parts.iter().filter(|p| p.name.ends_with("_rope")) {
                let pfx = rope.name.strip_suffix("_rope").unwrap();
                let eye = tent.parts.iter().find(|p| p.name == format!("{pfx}_stake_eye")).expect("missing stake_eye");
                let (elo, ehi) = eye.bounds();
                let eye_c = shape::mul(shape::add(elo, ehi), 0.5);
                let eye_gap = shape::len(shape::sub(rope.nearest(eye_c).0, eye_c));
                assert!(eye_gap <= 6.5, "{} rope radius/tip miss from stake eye center {eye_gap:.2} mm", rope.name);
                assert!(min_distance(rope, eye) <= 15.0, "{} far from stake eye ring", rope.name);
                let d_cloth = min_gap_parts(&[rope], &roof_panels);
                assert!(d_cloth <= 1.0, "{} detached from tent roof by {d_cloth:.2} mm", rope.name);
            }
            let tent_ports: Vec<&str> = tent.ports.iter().map(|p| p.name.as_str()).collect();
            assert_eq!(tent_ports, vec!["pole_f", "pole_b"], "a_frame_tent must expose only pole_f and pole_b");

            let awning = make_raw("tarp_canopy", json!({"style": "pole_awning", "size": [2800, 2400, 2100], "sag": 110, "guys": true}), Realistic, "hero");
            let measured_sag = awning.report["tarp_canopy"]["center_sag_mm"].as_f64().unwrap();
            assert!((measured_sag - 110.0).abs() <= 11.0, "pole_awning center_sag_mm {measured_sag:.2} outside 110 +- 11 mm");
            assert!(awning.sites.iter().all(|s| s.name != "ridge_top"), "pole_awning must omit ridge_top");
            let aw_floor = awning.sites.iter().find(|s| s.name == "floor").unwrap();
            assert!(aw_floor.size[0] >= 2000.0 && aw_floor.size[1] >= 1800.0);
            let mut aw_ports: Vec<&str> = awning.ports.iter().map(|p| p.name.as_str()).collect();
            aw_ports.sort();
            assert_eq!(aw_ports, vec!["pole_bl", "pole_br", "pole_fl", "pole_fr"]);
            for p in &awning.ports { assert!((p.radius - 34.0).abs() < 4.5, "pole radius {}", p.radius); }

            let lean = make_raw("tarp_canopy", json!({"style": "lean_to", "size": [2200, 2400, 1800], "sag": 95, "guys": true}), Realistic, "hero");
            assert!(lean.sites.iter().any(|s| s.name == "rear_anchor") && lean.sites.iter().any(|s| s.name == "floor"));
            for rope in lean.parts.iter().filter(|p| p.name.ends_with("_rope")) {
                let pfx = rope.name.strip_suffix("_rope").unwrap();
                let eye = lean.parts.iter().find(|p| p.name == format!("{pfx}_stake_eye")).unwrap();
                let (elo, ehi) = eye.bounds();
                let eye_c = shape::mul(shape::add(elo, ehi), 0.5);
                assert!(shape::len(shape::sub(rope.nearest(eye_c).0, eye_c)) <= 6.5, "lean_to {} detached from stake eye center", rope.name);
                assert!(min_distance(rope, eye) <= 15.0, "lean_to {} detached from stake eye", rope.name);
            }
        });

        let h_wall = sc.spawn(|| {
            // 2. sandbag_wall (curved_bunker & sack_pile)
            let bunker = make_raw("sandbag_wall", json!({"style": "curved_bunker", "length": 2200, "courses": 4, "curve_deg": 48, "seed": 5}), Realistic, "hero");
            let bags: Vec<shape::Part> = bunker.parts.iter().filter(|p| p.name.starts_with("bunker_bag_")).cloned().collect();
            assert_eq!(bags.len(), 18, "curved_bunker must generate 18 bags");
            assert_eq!(bunker.separables().len(), 18, "all 18 bags must be marked separable");
            let mr = shape::csg::merge_with_identity(bunker.parts.clone(), &bunker.motions, &bunker.separables(), &bunker.regions()).unwrap();
            let merged_bags = mr.parts.iter().filter(|p| p.name.starts_with("bunker_bag_")).count();
            assert_eq!(merged_bags, 18, "merge_with_identity must preserve all 18 independent bags, got {merged_bags}");
            assert!(bunker.report["sandbag_wall"]["max_cover_gap_mm"].as_f64().unwrap() <= 2.0);
            assert_eq!(bunker.report["sandbag_wall"]["cover_penetration_mm"].as_f64().unwrap(), 0.0);
            let cover: Vec<shape::Part> = bunker.parts.iter().filter(|p| p.name == "bunker_cover").cloned().collect();
            assert_eq!(cover.len(), 1);
            no_penetration(&cover, &bags, ContactMode::Seated, 2.0).unwrap();
            let p_left = bunker.ports.iter().find(|p| p.name == "left").unwrap();
            let p_right = bunker.ports.iter().find(|p| p.name == "right").unwrap();
            let yaw_l = (-p_left.dir[1]).atan2(-p_left.dir[0]).to_degrees();
            let yaw_r = p_right.dir[1].atan2(p_right.dir[0]).to_degrees();
            assert!((yaw_l - (-24.0)).abs() < 1.5 && (yaw_r - 24.0).abs() < 1.5, "tangent arc ports: left={yaw_l:.2} deg, right={yaw_r:.2} deg");

            let bunker_draft = make_raw("sandbag_wall", json!({"style": "curved_bunker", "length": 2200, "courses": 4, "curve_deg": 48, "seed": 5}), Realistic, "draft");
            assert!(bunker_draft.parts.iter().any(|p| p.name == "bunker_cover"), "bunker_cover must be preserved at draft detail_level()==0");

            let sacks = make_raw("sandbag_wall", json!({"style": "sack_pile", "courses": 4, "seed": 5}), Realistic, "hero");
            let sack_bodies: Vec<shape::Part> = sacks.parts.iter().filter(|p| p.name.starts_with("sack_body_")).cloned().collect();
            let sack_cords: Vec<shape::Part> = sacks.parts.iter().filter(|p| p.name.starts_with("sack_tie_")).cloned().collect();
            no_penetration(&sack_bodies, &sack_cords, ContactMode::Seated, 1.0).unwrap();
            let total_tris: usize = sacks.parts.iter().map(|p| p.t.len()).sum();
            let cord_tris: usize = sacks.parts.iter().filter(|p| p.name.starts_with("sack_tie_") || p.name.starts_with("sack_knot_") || p.name.starts_with("sack_tail_")).map(|p| p.t.len()).sum();
            assert!(cord_tris * 100 <= total_tris * 15, "sack_pile cord tris {cord_tris}/{total_tris} exceeds 15% budget");
        });

        let h_rock = sc.spawn(|| {
            // 3. rock_cluster (boulder & crystal_deposit [1600,1400,1300] count 5)
            let boulder = make_raw("rock_cluster", json!({"style": "boulder", "size": [1800, 1400, 1150], "count": 4, "seed": 11}), Realistic, "hero");
            let b_top = boulder.sites.iter().find(|s| s.name == "top").expect("boulder must expose flat top Site");
            site_valid(&boulder.parts, b_top, 2.5, 0.70, 50.0, Some([b_top.size[0] * 0.75, b_top.size[1] * 0.75])).unwrap();

            let crys = make_raw("rock_cluster", json!({"style": "crystal_deposit", "size": [1600, 1400, 1300], "count": 5, "seed": 11}), Realistic, "hero");
            for cp in crys.parts.iter().filter(|p| p.name.starts_with("crys_")) {
                if cp.name.contains("collar") { continue; }
                assert_eq!(cp.material.of, "crystal");
                assert!(cp.material.strength <= 0.65, "{} strength={} > 0.65", cp.name, cp.material.strength);
                check_non_corroding_under_rusted(&cp.material);
                let f = shape::materials::finished(&cp.material);
                assert!(f["clear"].as_f64().unwrap_or(0.0) > 0.0, "crystal missing clear > 0: {f}");
                assert!(f["ior"].as_f64().unwrap_or(0.0) > 1.4, "crystal missing ior > 1.4: {f}");
            }
            if let Some(ctop) = crys.sites.iter().find(|s| s.name == "top") {
                site_valid(&crys.parts, ctop, 2.5, 0.70, 50.0, Some([150.0, 150.0])).unwrap();
            }
        });

        let mut tree_handles = Vec::new();
        for (st, h, cr, bark_name, fol_pfx) in [
            ("deciduous", 5600.0, 2000.0, "tree_bark", "tree_leaves_"),
            ("conifer", 5800.0, 1800.0, "pine_bark", "pine_needles_"),
        ] {
            tree_handles.push(sc.spawn(move || {
                // 4. branch_tree: continuous closed woody skin + zero detached leaves/needles (single anchor BVH)
                let tr_draft = make_raw("branch_tree", json!({"style": st, "height": h, "canopy_r": cr, "seed": 7}), Realistic, "draft");
                let bark_d = tr_draft.parts.iter().find(|p| p.name == bark_name).unwrap();
                assert_eq!(bark_d.connected_components().len(), 1, "{st} draft bark must be 1 shell");
                assert_eq!(bark_d.interior_or_non_manifold_check(), None, "{st} draft bark interior/non-manifold");
                attachment_connected(&tr_draft.parts, &[bark_name], &[fol_pfx], None, 1.0)
                    .unwrap_or_else(|e| panic!("{st} draft attachment_connected: {e}"));

                let tr_hero = make_raw("branch_tree", json!({"style": st, "height": h, "canopy_r": cr, "seed": 7}), Realistic, "hero");
                let bark_h = tr_hero.parts.iter().find(|p| p.name == bark_name).unwrap();
                assert_eq!(bark_h.connected_components().len(), 1, "{st} hero bark must be 1 shell");
                assert_eq!(bark_h.interior_or_non_manifold_check(), None, "{st} hero bark interior/non-manifold");
                attachment_connected(&tr_hero.parts, &[bark_name], &[fol_pfx], None, 1.0)
                    .unwrap_or_else(|e| panic!("{st} hero detached foliage: {e}"));
                if st == "conifer" {
                    assert!(bark_h.bounds().1[2] >= 5780.0, "conifer leader stopped at {:.1} mm", bark_h.bounds().1[2]);
                    let fol_min_z = tr_hero.parts.iter().filter(|p| p.name.starts_with(fol_pfx)).map(|p| p.bounds().0[2]).fold(f64::MAX, f64::min);
                    assert!(fol_min_z > 550.0 && fol_min_z < 1350.0, "conifer whorl 1 foliage lowest Z={fol_min_z:.1} far from ~1044 mm");
                }
                let bytes = shape::glb_export(&tr_hero.parts, &tr_hero.ports, &[], &shape::ExportOpts { art_style: Realistic, ..Default::default() });
                let glb = parse_glb_bytes(&bytes);
                for mat_j in glb["materials"].as_array().unwrap() {
                    let mname = mat_j["name"].as_str().unwrap_or("");
                    if mname.contains("Leaf") || mname.contains("Needle") {
                        assert!(mat_j["extensions"]["KHR_materials_transmission"].is_null(), "foliage material {mname} must not emit KHR_materials_transmission");
                    }
                }
            }));
        }

        h_tarp.join().unwrap();
        h_wall.join().unwrap();
        h_rock.join().unwrap();
        for h in tree_handles {
            h.join().unwrap();
        }
    });
}

#[test]
fn milestone5_d15_full_9cell_and_export_matrix() {
    use shape::style::ArtStyle::{Cartoony, Realistic, Styled};

    let targets: Vec<(&str, Value)> = vec![
        ("pressure_vessel", json!({"style": "cylinder", "radius": 115, "height": 1350, "guard": true})),
        ("pressure_vessel", json!({"style": "jerrycan", "radius": 115, "height": 480})),
        ("control_console", json!({"style": "angled_desk", "size": [1200, 760, 1320], "posture": "seated", "kit_insert": true})),
        ("control_console", json!({"style": "server_rack", "size": [720, 820, 2050]})),
        ("sign_fixture", json!({"style": "traffic_signal", "size": [340, 960], "bracket": "pole", "state": "green"})),
        ("sign_fixture", json!({"style": "road_sign", "shape": "octagon", "size": [600, 600], "bracket": "pole"})),
        ("barrier_block", json!({"style": "jersey", "length": 2400, "height": 850, "stripes": true})),
        ("barrier_block", json!({"style": "bollard", "length": 800, "height": 950, "stripes": true})),
        ("rail_mount", json!({"style": "rail_section", "length": 0, "slots": 12})),
        ("rail_mount", json!({"style": "scope_optic", "length": 0})),
        ("hand_tool", json!({"style": "hammer", "length": 0})),
        ("hand_tool", json!({"style": "axe", "length": 0})),
        ("vehicle_wheel", json!({"style": "offroad", "diameter": 740, "width": 245, "lugs": 6, "brake_rotor": true})),
        ("vehicle_chassis", json!({"style": "pickup", "length": 5000, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": true})),
        ("vehicle_chassis", json!({"style": "trailer", "length": 3400, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": false})),
        ("tarp_canopy", json!({"style": "a_frame_tent", "size": [2200, 2400, 1450], "sag": 95, "guys": true})),
        ("tarp_canopy", json!({"style": "pole_awning", "size": [2800, 2400, 2100], "sag": 110, "guys": true})),
        ("sandbag_wall", json!({"style": "curved_bunker", "length": 2200, "courses": 4, "curve_deg": 48, "seed": 5})),
        ("sandbag_wall", json!({"style": "sack_pile", "courses": 4, "seed": 5})),
        ("rock_cluster", json!({"style": "boulder", "size": [1800, 1400, 1150], "count": 4, "seed": 11})),
        ("rock_cluster", json!({"style": "crystal_deposit", "size": [1600, 1400, 1300], "count": 5, "seed": 11})),
        ("branch_tree", json!({"style": "deciduous", "height": 5600, "canopy_r": 2000, "seed": 7})),
        ("branch_tree", json!({"style": "conifer", "height": 5800, "canopy_r": 1800, "seed": 7})),
    ];

    // Flatten all 207 (target, art, qual) cells heaviest-first so heavy hero cells spread across cores.
    let mut cells: Vec<(usize, shape::style::ArtStyle, &'static str)> = Vec::with_capacity(targets.len() * 9);
    for qual in ["hero", "game", "draft"] {
        for idx in (0..targets.len()).rev() {
            for art in [Realistic, Styled, Cartoony] {
                cells.push((idx, art, qual));
            }
        }
    }

    use std::sync::atomic::{AtomicUsize, Ordering};
    let next_idx = AtomicUsize::new(0);
    let cells_checked = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(cells.len());
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let targets = &targets;
                let cells = &cells;
                let next_idx = &next_idx;
                let cells_checked = &cells_checked;
                s.spawn(move || {
                    loop {
                        let ci = next_idx.fetch_add(1, Ordering::Relaxed);
                        if ci >= cells.len() {
                            break;
                        }
                        let (idx, art, qual) = cells[ci];
                        let (gen, spec) = &targets[idx];
                        let m = make_raw(gen, spec.clone(), art, qual);
                        assert!(!m.parts.is_empty(), "{gen} [{}/{}]: empty parts", art.as_str(), qual);
                        let mr = shape::csg::merge_with_identity(m.parts.clone(), &m.motions, &m.separables(), &m.regions())
                            .unwrap_or_else(|e| panic!("{gen} [{}/{}]: merge failed: {e}", art.as_str(), qual));
                        assert!(mr.not_merged.is_empty(), "{gen} [{}/{}]: not_merged={:?}", art.as_str(), qual, mr.not_merged);
                        for p in &mr.parts {
                            assert!(p.faults().is_empty(), "{gen} [{}/{}] {}: {:?}", art.as_str(), qual, p.name, p.faults());
                        }
                        let use_atlas = !matches!(art, Realistic);
                        let opts = shape::ExportOpts {
                            art_style: art,
                            atlas: use_atlas,
                            godot: true,
                            collision: true,
                            motions: mr.motions.clone(),
                            ..Default::default()
                        };
                        let bytes = shape::glb_export_regions(&mr.parts, &m.ports, &[], &opts, &mr.regions);
                        let glb = parse_glb_bytes(&bytes);
                        let doc_str = glb.to_string();
                        assert!(doc_str.contains("TEXCOORD_2") && doc_str.contains("TEXCOORD_3"), "{gen} [{}/{}]: missing Godot UV channels", art.as_str(), qual);
                        if !mr.motions.is_empty() {
                            let mot_cnt = glb["nodes"].as_array().unwrap().iter()
                                .filter(|n| n["name"].as_str().is_some_and(|s| s.starts_with("MOTION_") && !s.ends_with("-colonly")))
                                .count();
                            assert_eq!(mot_cnt, mr.motions.len(), "{gen} [{}/{}]: MOTION_* node count mismatch", art.as_str(), qual);
                        }
                        cells_checked.fetch_add(1, Ordering::Relaxed);
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
    });
    assert_eq!(cells_checked.load(Ordering::Relaxed), cells.len());
}

#[test]
fn milestone5_negative_fixtures_reject_invalid_assemblies() {
    use shape::touch::*;

    // 1. Negative Rhai snap(): mismatched port kind, gender, and >5% size
    let bad_kind = r#"
fn help() { #{ role: "scene", makes: "neg kind", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let p = gen("pole_mast", #{ height: 4000 });
    let r = gen("rail_mount", #{ style: "scope_optic" });
    m.place("p", p);
    m.snap("r", r, "rail_clamp", "p.sign_mount");
    m
}
"#;
    assert_eq!(run_temp_rhai("m5_neg_kind", bad_kind, &[])["ok"], json!(false), "mismatched port kind must fail");

    let bad_gender = r#"
fn help() { #{ role: "scene", makes: "neg gender", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let b0 = gen("barrier_block", #{ style: "jersey" });
    let b1 = gen("barrier_block", #{ style: "jersey" });
    m.place("b0", b0);
    m.snap("b1", b1, "right", "b0.right");
    m
}
"#;
    assert_eq!(run_temp_rhai("m5_neg_gender", bad_gender, &[])["ok"], json!(false), "male-to-male port gender must fail");

    let bad_onsite_overlap = r#"
fn help() { #{ role: "scene", makes: "neg overlap", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let desk = gen("control_console", #{ style: "angled_desk", size: [1200, 760, 1320], kit_insert: true });
    let box1 = gen("crate_box", #{ size: [400, 300, 200], style: "timber_crate", lid: "none" });
    m.place("desk", desk);
    m.on_site("ov", box1, "desk.screen_bay", #{ pos: [0.5, 0.5] });
    m
}
"#;
    assert_eq!(run_temp_rhai("m5_neg_overlap", bad_onsite_overlap, &[])["ok"], json!(false), "overlapping on_site child must fail");

    // 2. Negative shape::touch validators directly
    let box_p = |n: &str, lo: shape::V3, hi: shape::V3| -> shape::Part {
        let v = (0..8).map(|i| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]).collect();
        shape::Part::from_tris(n, shape::FITTING, v, vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]])
    };
    // Hollow rim / floating site
    let hollow = shape::Part::ring("rim", shape::FITTING, shape::Frame::at([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), &[(45.0, 0.0), (50.0, 0.0), (50.0, 50.0), (45.0, 50.0)], 24);
    let bad_site = shape::Site::new("top", [0.0, 0.0, 1.0], [0.0, 0.0, 50.0], [90.0, 90.0]);
    assert!(site_valid(&[hollow], &bad_site, 2.0, 0.6, 40.0, Some([40.0, 40.0])).is_err());
    // Penetrating solids
    let pa = box_p("tire", [0.0, 0.0, 0.0], [100.0, 100.0, 100.0]);
    let pb = box_p("bed", [70.0, 0.0, 0.0], [170.0, 100.0, 100.0]);
    assert!(no_penetration(&[pa.clone()], &[pb], ContactMode::Rotating, 0.5).is_err());
    // Axial / flange gap (> 2 mm)
    let pc = box_p("hub_gap", [115.0, 0.0, 0.0], [160.0, 100.0, 100.0]);
    assert!(mating_contact(&[pa.clone()], &[pc], [100.0, 50.0, 50.0], [1.0, 0.0, 0.0], 2.0, 20.0, 0.5, None).is_err());
    // Detached component
    let pd = box_p("leaf_detached", [125.0, 0.0, 0.0], [150.0, 20.0, 20.0]);
    assert!(attachment_connected(&[pa.clone(), pd], &["tire"], &["leaf"], None, 1.0).is_err());
    // Blocked passage
    assert!(opening_clear(&[pa], [50.0, 0.0, 50.0], [0.0, 1.0, 0.0], 10.0, 100.0, OpeningKind::ThroughPassage).is_err());
}

#[test]
fn rock_primitive_measurements_pruning_and_composable_connections() {
    use shape::verify::{verify_assembly, VerifyOpts};

    // 1. Catalog exposes `rock` under role: "primitive"
    let (c1, cat) = run_gen3d(&["catalog", "--role", "primitive"], None);
    assert_eq!(c1, 0, "{cat}");
    let names: Vec<&str> = cat["items"].as_array().unwrap().iter()
        .filter_map(|i| i["name"].as_str())
        .collect();
    assert!(names.contains(&"rock"), "catalog missing primitive `rock`: {names:?}");

    // 2. Mesa top plateau hosts a crate via `to: "mesa.top"` in a strict scene
    check_strict_scene("rock_mesa_hosts_crate", json!({
        "strict": true,
        "items": [
            {"name": "mesa", "gen": "rock", "spec": {"mode": "single", "archetype": "mesa", "size": [2400, 1900, 1400], "strata": 0.65, "seed": 17}},
            {"name": "crate", "gen": "crate_box", "spec": {"size": [600, 420, 320], "style": "timber_crate", "lid": "none"}, "to": "mesa.top", "pos": [0.5, 0.5]}
        ]
    }));

    // 3. Two-rock bridge hosts a crate on `bridge_deck` and exposes entry_a / entry_b walkway ports
    check_strict_scene("rock_bridge_hosts_crate", json!({
        "strict": true,
        "items": [
            {"name": "br", "gen": "rock", "spec": {"mode": "connect", "connect_format": "bridge", "span": 3600, "width": 900, "clearance": 950, "seed": 17}},
            {"name": "crate", "gen": "crate_box", "spec": {"size": [520, 400, 300], "style": "timber_crate", "lid": "none"}, "to": "br.bridge_deck", "pos": [0.5, 0.5]}
        ]
    }));

    // 4. Direct Rust verification of carved multi-material cluster & walkway_mountain
    let prev_art = shape::style::get();
    let prev_tol = shape::quality::tol();
    shape::style::set(shape::style::ArtStyle::Realistic);
    shape::quality::set(Some(0.2));

    let carved = gen_script::make("rock", &json!({
        "mode": "cluster",
        "archetype": "boulder",
        "size": [1800, 1500, 1100],
        "count": 4,
        "intersection": "carve",
        "material": "sandstone",
        "accent_material": "basalt",
        "seed": 11
    })).expect("carved cluster");
    let v_carved = verify_assembly(&carved.parts, &[], &VerifyOpts::default());
    assert_eq!(v_carved.self_intersections.coplanar_pairs, 0, "carved coplanar: {:?}", v_carved.self_intersections.coplanar_samples);
    assert_eq!(v_carved.self_intersections.same_mesh_crossings, 0, "carved crossings: {:?}", v_carved.self_intersections.crossing_samples);
    assert_eq!(v_carved.uvs.total_folded_uv, 0, "carved folded UVs");
    assert_eq!(v_carved.uvs.total_zero_area_uv, 0, "carved zero-area UVs");

    let walk = gen_script::make("rock", &json!({
        "mode": "connect",
        "connect_format": "walkway_mountain",
        "span": 3600,
        "width": 850,
        "walkway_headroom": 1800,
        "max_grade_deg": 28,
        "seed": 17
    })).expect("walkway_mountain");
    assert!(walk.ports.iter().any(|p| p.name == "walkway_start" && p.kind == "walkway"));
    assert!(walk.ports.iter().any(|p| p.name == "walkway_end" && p.kind == "walkway"));
    let v_walk = verify_assembly(&walk.parts, &[], &VerifyOpts::default());
    assert_eq!(v_walk.self_intersections.same_mesh_crossings, 0, "walkway crossings: {:?}", v_walk.self_intersections.crossing_samples);
    assert_eq!(v_walk.uvs.total_folded_uv, 0, "walkway folded UVs");
    let sc = shape::collision::sidecar_json(&walk.parts);
    let gap = shape::collision::max_surface_gap_m(&walk.parts, &sc);
    assert!(gap <= 0.1, "walkway collision gap {gap:.4} m > 0.1 m");

    shape::style::set(prev_art);
    shape::quality::set(prev_tol);
}

#[test]
fn pipeline_upgrade_affinity_zones_and_validators() {
    use shape::touch::audit_mast_installation;

    // 1. P3: structural_post emits service_front, sign_front, crest_front while keeping face_0_front
    let post = make_raw("structural_post", json!({"height": 6000, "base_r": 120, "section": "octagonal", "profile": "tapered"}), shape::style::ArtStyle::Realistic, "game");
    for sname in ["face_0_front", "service_front", "sign_front", "crest_front"] {
        assert!(post.sites.iter().any(|s| s.name == sname), "structural_post missing site {sname}; got {:?}", post.sites.iter().map(|s| &s.name).collect::<Vec<_>>());
    }
    let crest = post.sites.iter().find(|s| s.name == "crest_front").unwrap();
    assert!(crest.at.t[2] >= 5100.0 && crest.at.t[2] <= 5820.0, "crest_front Z={:.1} mm not in top 85-97% of 6000mm post", crest.at.t[2]);

    // 2. P2 RED proof: parked e04ed81 g1_civil overhang (pad 160x200 vs flange 156x320) MUST fail!
    let bad_rhai = r#"
fn help() { #{ role: "scene", makes: "overhang red proof", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let post = gen("structural_post", #{ height: 6000, base_r: 120, section: "octagonal", profile: "tapered", mount_rings: [5450], ring_band: false });
    let r_d = post.port_info("ring_0").size;
    let collar = gen("fastened_plate", #{ form: "clamp_collar", shaft_section: "octagonal", shaft_d_bot: r_d + 2.0, shaft_d_top: r_d - 2.0, pad_w: 160, pad_h: 200, fastener_m: 10 });
    let arm = gen("bracket_arm", #{ profile_kind: "upsweep_arc", root_kind: "bolted_flange", root_flange_w: 156, root_flange_h: 320, brace_kind: "under_strut", fastener_m: 10 });
    m.place("post", post);
    m.snap("collar", collar, "collar_bore", "post.ring_0");
    m.snap("arm", arm, "root", "collar.bracket_out");
    m
}
"#;
    let bad_rep = run_temp_rhai("p2_overhang_red", bad_rhai, &[]);
    assert_eq!(bad_rep["ok"], json!(false), "overhanging 156x320 flange on 160x200 pad must fail RED: {bad_rep}");
    let err_txt = bad_rep["errors"].to_string();
    assert!(err_txt.contains("bolt_span overhang") || err_txt.contains("unsupported bolt"), "expected bolt overhang error, got: {err_txt}");

    // 3. P1 + P2 + P3 GREEN proof: crest-mounted properly backed collar (200x360) + arm (156x320)
    let dir = std::env::temp_dir().join(format!("gen3d_p1_p3_green_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let good_rhai = r#"
fn help() { #{ role: "scene", makes: "crest mast green proof", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let post = gen("structural_post", #{ height: 6000, base_r: 120, section: "octagonal", profile: "tapered", mount_rings: [5450], ring_band: false });
    let r_d = post.port_info("ring_0").size;
    let collar = gen("fastened_plate", #{ form: "clamp_collar", shaft_section: "octagonal", shaft_d_bot: r_d + 2.0, shaft_d_top: r_d - 2.0, pad_w: 200, pad_h: 360, fastener_m: 10 });
    let arm = gen("bracket_arm", #{ profile_kind: "upsweep_arc", root_kind: "bolted_flange", root_flange_w: 156, root_flange_h: 320, brace_kind: "under_strut", fastener_m: 10 });
    m.place("post", post);
    m.snap("collar", collar, "collar_bore", "post.ring_0");
    m.snap("arm", arm, "root", "collar.bracket_out");
    m
}
"#;
    let rep = run_temp_rhai("p1_p3_mast_green", good_rhai, &[]);
    assert_eq!(rep["ok"], json!(true), "crest-mounted backed mast failed: {rep}");
    let traces = rep["affinity_traces"].as_array().expect("affinity_traces missing in report");
    assert_eq!(traces.len(), 2, "expected 2 affinity traces (collar snap + arm snap), got: {traces:?}");
    let snap_bm = traces[1]["bolt_margin_mm"].as_array().expect("bolt_margin_mm missing");
    assert!(snap_bm[0].as_f64().unwrap() > 0.0 && snap_bm[1].as_f64().unwrap() > 0.0, "expected positive bolt backing margin, got {snap_bm:?}");

    // Also inspect GLB export & audit_mast_installation directly in-process
    std::fs::write(dir.join("p1_p3_mast_check.rhai"), good_rhai).unwrap();
    let scripts_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
    std::env::set_var("GEN3D_SCRIPTS", format!("{};{}", dir.display(), scripts_dir.display()));
    let made = make_raw("p1_p3_mast_check", json!({}), shape::style::ArtStyle::Realistic, "game");
    std::env::remove_var("GEN3D_SCRIPTS");
    let _ = std::fs::remove_dir_all(&dir);

    let prop = audit_mast_installation(&made, "post", 250.0, 0.12, 4000.0).expect("mast proportion audit passes");
    assert_eq!(prop.bolt_overhang_failures, 0);
    assert!(prop.dead_upper_shaft_ratio <= 0.12, "dead upper shaft ratio {:.3}", prop.dead_upper_shaft_ratio);
    assert!(prop.overhang_lowest_z_mm.unwrap() >= 4000.0, "overhang_lowest_z_mm={:?}", prop.overhang_lowest_z_mm);

    let bytes = shape::glb_export_regions(&made.parts, &made.ports, &[], &shape::ExportOpts {
        sites: made.sites.clone(),
        affinity_traces: made.traces.clone(),
        ..Default::default()
    }, &made.regions());
    let glb = parse_glb_bytes(&bytes);
    assert!(glb["nodes"].as_array().unwrap().iter().any(|n| n["name"] == "SITE_post.service_front"));
    assert_eq!(glb["asset"]["extras"]["affinity_traces"].as_array().unwrap().len(), 2);

    // 4. P4 Rhai bindings + validate_clearance red/green check
    let p4_rhai = r#"
fn help() { #{ role: "scene", makes: "p4 kernels proof", units: "mm", fields: #{}, example: #{} } }
fn oval(rx, ry) {
    let pts = [];
    for k in 0..10 {
        let a = 2.0 * PI() * k.to_float() / 10.0;
        pts.push([rx * a.cos(), ry * a.sin()]);
    }
    pts
}
fn make(s) {
    let m = model();
    let st = mat("M_TestAlum", [0.65, 0.67, 0.7], 1.0, 0.35, "steel");
    let gl = mat("M_TestGlass", [0.85, 0.92, 0.96], 0.0, 0.08, "glass");
    let body = loft_spline_beveled("body", st, [
        [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], oval(50.0, 35.0)],
        [[0.0, 10.0, 60.0], [0.0, 0.1, 1.0], oval(62.0, 44.0)],
        [[0.0, 35.0, 120.0], [0.0, 0.3, 1.0], oval(36.0, 26.0)]
    ], 4, true, 1.5);
    let jar = lathe_fluted("jar", gl, [[32.0, 0.0], [38.0, 0.0], [42.0, 90.0], [36.0, 90.0]], 60, #{ flutes: 12, depth: 2.2, mode: "flute", z_range: [8.0, 82.0], fade: 6.0 }).moved([180.0, 0.0, 0.0]);
    let chimney = punched_shell("chimney", st, #{ r_bot: 44.0, r_top: 40.0, wall_t: 2.8, height: 70.0, slot_count: 8, slot_w: 10.0, slot_h: 22.0, slot_z: 35.0, arched: true }).moved([340.0, 0.0, 0.0]);
    let fins = fin_bank("fins", st, #{ count: 5, pitch: 18.0, length: 120.0, height: 24.0, root_t: 5.5, tip_t: 2.6, root_fillet: 2.0, tip_bevel: 1.0, end_taper: 14.0 });
    let moved_fins = [];
    for f in fins { moved_fins.push(f.moved([520.0, 0.0, 0.0])); }
    let frame = mitered_frame("frame", st, "rebate", [16.0, 14.0, 3.0, 5.0], [[680.0, 0.0, 0.0], [820.0, 0.0, 0.0], [820.0, 0.0, 160.0], [680.0, 0.0, 160.0]], true);
    validate_clearance(jar, chimney, 20.0, "jar_to_chimney");
    m.add(body);
    m.add(jar);
    m.add(chimney);
    m.add(moved_fins);
    m.add(frame);
    m
}
"#;
    let p4_rep = run_temp_rhai("p4_kernels_rhai", p4_rhai, &[]);
    assert_eq!(p4_rep["ok"], json!(true), "P4 kernels Rhai proof failed: {p4_rep}");
}

#[test]
fn sys4_pre_upgrade_defects_caught_and_upgraded_four_genre_lampposts_pass() {
    use shape::touch::audit_mast_installation;

    // 1. RED proofs: exact e04ed81 g1_civil & g4_frontier overhang collar specs MUST fail
    let bad_civil = r#"
fn help() { #{ role: "scene", makes: "red civil", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let post = gen("structural_post", #{ height: 6000, base_r: 120, section: "octagonal", profile: "tapered", base_kind: "flanged_plate", material_kind: "galv_steel", handhole: "recessed_oval", top_kind: "cap", mount_rings: [4200], ring_band: false });
    let collar = gen("fastened_plate", #{ form: "clamp_collar", clamp_mode: "split_two_bolt", shaft_section: "octagonal", shaft_d_bot: 163.0, shaft_d_top: 160.0, height: 110, pad_w: 160, pad_h: 200, fastener_kind: "hex_bolt_washer", fastener_m: 10, material_kind: "galv_steel" });
    let arm = gen("bracket_arm", #{ profile_kind: "upsweep_arc", section: "octagonal", reach: 1400, rise: 420, root_size: 88, tip_size: 60, root_kind: "bolted_flange", root_flange_w: 156, root_flange_h: 320, brace_kind: "under_strut", tip_kind: "tenon", tip_d: 60, fastener_m: 10, material_kind: "galv_steel" });
    m.place("post", post);
    m.snap("collar", collar, "collar_bore", "post.ring_0", 0);
    m.snap("arm", arm, "root", "collar.bracket_out", 0);
    m
}
"#;
    let bc = run_temp_rhai("sys4_red_civil", bad_civil, &[]);
    assert_eq!(bc["ok"], json!(false), "e04ed81 g1_civil overhang must fail RED");
    assert!(bc["errors"].to_string().contains("bolt_span overhang"), "unexpected error: {}", bc["errors"]);

    let bad_frontier = r#"
fn help() { #{ role: "scene", makes: "red frontier", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let post = gen("structural_post", #{ height: 6000, base_r: 120, top_r: 65, section: "round", profile: "tapered", base_kind: "timber_shoe", material_kind: "timber", handhole: "none", top_kind: "cap", mount_rings: [1800], ring_band: false });
    let collar = gen("fastened_plate", #{ form: "clamp_collar", clamp_mode: "u_bolt_saddle", shaft_section: "round", shaft_d_bot: 210.8, shaft_d_top: 207.8, height: 140, pad_w: 170, pad_h: 220, fastener_kind: "hex_bolt_washer", fastener_m: 12, material_kind: "galv_steel" });
    let arm = gen("bracket_arm", #{ profile_kind: "straight", section: "timber_beam", reach: 980, rise: 0, root_size: 84, tip_size: 72, root_kind: "bolted_flange", root_flange_w: 166, root_flange_h: 280, root_port_size: 170, brace_kind: "under_strut", tip_kind: "clevis_lug", tip_d: 48, fastener_m: 10, material_kind: "timber" });
    m.place("post", post);
    m.snap("collar", collar, "collar_bore", "post.ring_0", 0);
    m.snap("arm", arm, "root", "collar.bracket_out", 0);
    m
}
"#;
    let bf = run_temp_rhai("sys4_red_frontier", bad_frontier, &[]);
    assert_eq!(bf["ok"], json!(false), "e04ed81 g4_frontier overhang must fail RED");
    assert!(bf["errors"].to_string().contains("bolt_span overhang"), "unexpected error: {}", bf["errors"]);

    // 2. Upgraded GREEN 4-genre lamppost compositions using P1-P4 + crest elevation + backed pads
    let scripts_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
    let check_mast = |tag: &str, code: &str, max_dead: f64, min_overhang_z: f64| {
        let rep = run_temp_rhai(tag, code, &[]);
        assert_eq!(rep["ok"], json!(true), "{tag} failed: {rep}");
        assert!(rep["not_merged"].as_array().is_none_or(|a| a.is_empty()), "{tag} not_merged: {}", rep["not_merged"]);
        let dir = std::env::temp_dir().join(format!("gen3d_sys4_chk_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{tag}.rhai")), code).unwrap();
        std::env::set_var("GEN3D_SCRIPTS", format!("{};{}", dir.display(), scripts_dir.display()));
        let made = make_raw(tag, json!({}), shape::style::ArtStyle::Realistic, "game");
        std::env::remove_var("GEN3D_SCRIPTS");
        let _ = std::fs::remove_dir_all(&dir);
        let prop = audit_mast_installation(&made, "post", 250.0, max_dead, min_overhang_z)
            .unwrap_or_else(|e| panic!("{tag} mast audit failed: {e}"));
        assert_eq!(prop.bolt_overhang_failures, 0, "{tag} bolt overhang failures");
    };

    // Genre 1: Civil Street (6.0 m octagonal mast, crest ring 5450 mm, backed 200x360 collar pad)
    let g1_civil = r#"
fn help() { #{ role: "scene", makes: "g1 civil lamppost v2", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let post = gen("structural_post", #{ height: 6000, base_r: 120, section: "octagonal", profile: "tapered", base_kind: "flanged_plate", material_kind: "galv_steel", handhole: "recessed_oval", top_kind: "cap", mount_rings: [5450], ring_band: false });
    let r_d = post.port_info("ring_0").size;
    let collar = gen("fastened_plate", #{ form: "clamp_collar", clamp_mode: "split_two_bolt", shaft_section: "octagonal", shaft_d_bot: r_d + 2.0, shaft_d_top: r_d - 2.0, height: 110, pad_w: 200, pad_h: 360, fastener_kind: "hex_bolt_washer", fastener_m: 10, material_kind: "galv_steel" });
    let arm = gen("bracket_arm", #{ profile_kind: "upsweep_arc", section: "octagonal", reach: 1400, rise: 420, root_size: 88, tip_size: 60, root_kind: "bolted_flange", root_flange_w: 156, root_flange_h: 320, brace_kind: "under_strut", tip_kind: "tenon", tip_d: 60, fastener_m: 10, material_kind: "galv_steel" });
    let head = gen("luminaire_head", #{ body_kind: "cobra_aero", mount_kind: "side_slip", optic_kind: "refractor_dome", guard_kind: "none", fin_count: 6, photocell: true, lit: true, mount_d: 60, material_kind: "galv_steel" });
    m.place("post", post);
    m.snap("collar", collar, "collar_bore", "post.ring_0", 0);
    m.snap("arm", arm, "root", "collar.bracket_out", 0);
    m.snap("head", head, "mount_in", "arm.tip", 0);
    m
}
"#;
    check_mast("sys4_v2_g1_civil", g1_civil, 0.12, 4000.0);

    // Genre 2: Industrial (4.6 m cast-iron post, crest_front gooseneck pendant with fluted bell_cage)
    let g2_ind = r#"
fn help() { #{ role: "scene", makes: "g2 industrial lamppost v2", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let post = gen("structural_post", #{ height: 4600, base_r: 118, top_r: 98, section: "round", profile: "stepped", base_kind: "pedestal_plinth", material_kind: "cast_iron", handhole: "recessed_oval", top_kind: "cap" });
    let mount = gen("fastened_plate", #{ form: "gusset_bracket", shape: "rect_chamfered", width: 160, height: 290, thickness: 18, fastener_kind: "rivet_domed", fastener_m: 8, pattern: "corners", receiver_kind: "round_socket", receiver_d: 60, shelf_d: 185, gussets: 2, material_kind: "cast_iron" });
    let arm = gen("bracket_arm", #{ profile_kind: "gooseneck", section: "round", reach: 620, rise: 320, bend_r: 140, root_size: 56, tip_size: 40, root_kind: "spigot", root_port_size: 60, brace_kind: "none", tip_kind: "drop_pendant", tip_d: 48, material_kind: "cast_iron" });
    let head = gen("luminaire_head", #{ body_kind: "bell_cage", mount_kind: "pendant_thread", optic_kind: "well_glass", guard_kind: "wire_cage", mount_d: 48, lit: true, material_kind: "cast_iron" });
    m.place("post", post);
    m.on_site("mount", mount, "post.crest_front", #{ child_site: "mount_back" });
    m.snap("arm", arm, "root", "mount.receiver_out", 0);
    m.snap("head", head, "mount_in", "arm.tip", 0);
    m
}
"#;
    check_mast("sys4_v2_g2_industrial", g2_ind, 0.16, 3600.0);

    // Genre 3: Sci-Fi / Tactical (4.8 m H-beam mast, crest_front plate + angled_knee + fin_bank flood_pod)
    let g3_scifi = r#"
fn help() { #{ role: "scene", makes: "g3 scifi lamppost v2", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let post = gen("structural_post", #{ height: 4800, base_r: 115, section: "h_beam", profile: "straight", base_kind: "flanged_plate", material_kind: "painted_steel", handhole: "recessed_rect", top_kind: "flange" });
    let plate = gen("fastened_plate", #{ form: "flat_plate", shape: "rect_chamfered", width: 220, height: 280, thickness: 22, fastener_kind: "socket_cap", fastener_m: 12, counterbore: true, gasket: true, pattern: "corners", boss_h: 12, gussets: 2, material_kind: "anodized_alu" });
    let arm = gen("bracket_arm", #{ profile_kind: "angled_knee", section: "box_chamfered", reach: 1100, rise: 280, root_size: 64, tip_size: 48, root_kind: "bolted_flange", root_flange_w: 146, root_flange_h: 204, root_port_size: 150, brace_kind: "knee_gusset", tip_kind: "flange", tip_d: 120, fastener_m: 8, material_kind: "anodized_alu" });
    let head = gen("luminaire_head", #{ body_kind: "flood_pod", mount_kind: "flange_yoke", optic_kind: "multi_lens", guard_kind: "visor_hood", fin_count: 9, tilt_deg: -25, mount_d: 120, lit: true, material_kind: "anodized_alu" });
    m.place("post", post);
    m.on_site("plate", plate, "post.crest_front", #{ child_site: "mount_back" });
    m.snap("arm", arm, "root", "plate.bracket_out", 0);
    m.snap("head", head, "mount_in", "arm.tip", 0);
    m
}
"#;
    check_mast("sys4_v2_g3_scifi", g3_scifi, 0.16, 3800.0);

    // Genre 4: Frontier (4.8 m tapered timber mast, crest ring 4250 mm, backed 210x320 saddle pad, punched_shell + mitered_frame lantern)
    let g4_frontier = r#"
fn help() { #{ role: "scene", makes: "g4 frontier lamppost v2", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let post = gen("structural_post", #{ height: 4800, base_r: 120, top_r: 72, section: "round", profile: "tapered", base_kind: "timber_shoe", material_kind: "timber", handhole: "none", top_kind: "cap", mount_rings: [4250], ring_band: false });
    let r_d = post.port_info("ring_0").size;
    let collar = gen("fastened_plate", #{ form: "clamp_collar", clamp_mode: "u_bolt_saddle", shaft_section: "round", shaft_d_bot: r_d + 2.0, shaft_d_top: r_d - 2.0, height: 140, pad_w: 210, pad_h: 320, fastener_kind: "hex_bolt_washer", fastener_m: 12, material_kind: "galv_steel" });
    let arm = gen("bracket_arm", #{ profile_kind: "straight", section: "timber_beam", reach: 980, rise: 0, root_size: 84, tip_size: 72, root_kind: "bolted_flange", root_flange_w: 166, root_flange_h: 280, root_port_size: 170, brace_kind: "under_strut", tip_kind: "clevis_lug", tip_d: 48, fastener_m: 10, material_kind: "timber" });
    let head = gen("luminaire_head", #{ body_kind: "carriage_lantern", mount_kind: "bail_eye", optic_kind: "paned_glass", guard_kind: "mullion_frame", mount_d: 48, lit: true, material_kind: "cast_iron" });
    m.place("post", post);
    m.snap("collar", collar, "collar_bore", "post.ring_0", 0);
    m.snap("arm", arm, "root", "collar.bracket_out", 0);
    m.snap("head", head, "mount_in", "arm.tip", 0);
    m
}
"#;
    check_mast("sys4_v2_g4_frontier", g4_frontier, 0.14, 3400.0);

    // Bonus 5: Post-Top lantern
    let g5_post_top = r#"
fn help() { #{ role: "scene", makes: "post top lantern", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let post = gen("structural_post", #{ height: 3200, base_r: 95, section: "fluted", profile: "tapered", base_kind: "pedestal_plinth", material_kind: "cast_iron", handhole: "none", top_kind: "tenon" });
    let head = gen("luminaire_head", #{ body_kind: "carriage_lantern", mount_kind: "post_top", optic_kind: "paned_glass", guard_kind: "mullion_frame", mount_d: 60, lit: true, material_kind: "cast_iron" });
    m.place("post", post);
    m.snap("head", head, "mount_in", "post.top", 0);
    m
}
"#;
    let r5 = run_temp_rhai("sys4_v2_g5_post_top", g5_post_top, &[]);
    assert_eq!(r5["ok"], json!(true), "g5_post_top failed: {r5}");
    assert!(r5["not_merged"].as_array().is_none_or(|a| a.is_empty()), "g5_post_top not_merged: {}", r5["not_merged"]);
}

#[test]
fn obj2_sys1_structural_frame_red_and_four_genre_compositions_pass() {
    // 1. RED proof: web_holes on solid timber_beam MUST fail
    let bad_timber = r#"
fn help() { #{ role: "scene", makes: "red timber web holes", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    m.place("frame", gen("structural_frame", #{ section: "timber_beam", web_holes: 3 }));
    m
}
"#;
    let bt = run_temp_rhai("sys1_red_timber_holes", bad_timber, &[]);
    assert_eq!(bt["ok"], json!(false), "web_holes on timber_beam must fail RED");
    assert!(bt["errors"].to_string().contains("timber_beam"), "unexpected error: {}", bt["errors"]);

    // 2. RED proof: rear_end "a_tongue" MUST fail
    let bad_tongue = r#"
fn help() { #{ role: "scene", makes: "red rear a_tongue", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    m.place("frame", gen("structural_frame", #{ rear_end: "a_tongue" }));
    m
}
"#;
    let btg = run_temp_rhai("sys1_red_rear_tongue", bad_tongue, &[]);
    assert_eq!(btg["ok"], json!(false), "a_tongue on rear_end must fail RED");

    // 3. RED proof: oversized fastened_plate bolt_span MUST fail snap against front_mount
    let bad_overhang = r#"
fn help() { #{ role: "scene", makes: "red overhang plate", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let fr = gen("structural_frame", #{ length: 4200, gauge: 860, rail_h: 140, rail_w: 65, section: "lipped_channel", profile: "double_kickup", kickup_h: 95, front_end: "bumper_horns", outriggers: "body_perch", outrigger_pairs: 2, web_holes: 4 });
    let big_plate = gen("fastened_plate", #{ form: "flat_plate", shape: "rect_chamfered", width: 420, height: 260, thickness: 18, fastener_kind: "hex_bolt_washer", fastener_m: 12, pattern: "corners" });
    m.place("frame", fr);
    m.snap("bumper_plate", big_plate, "mount_back", "frame.front_mount", 0);
    m
}
"#;
    let bo = run_temp_rhai("sys1_red_front_overhang", bad_overhang, &[]);
    assert_eq!(bo["ok"], json!(false), "oversized plate bolt_span must fail RED");
    assert!(bo["errors"].to_string().contains("bolt_span overhang"), "unexpected error: {}", bo["errors"]);

    // 4. RED proof: web_pockets on solid timber_beam MUST fail
    let bad_pockets = r#"
fn help() { #{ role: "scene", makes: "red timber web pockets", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    m.place("frame", gen("structural_frame", #{ section: "timber_beam", web_holes: 0, web_pockets: true }));
    m
}
"#;
    let bp = run_temp_rhai("sys1_red_timber_pockets", bad_pockets, &[]);
    assert_eq!(bp["ok"], json!(false), "web_pockets on timber_beam must fail RED");
    assert!(bp["errors"].to_string().contains("web_pockets"), "unexpected error: {}", bp["errors"]);

    // 5. GREEN: 4-Genre Composed Assemblies (0 overhang failures, empty not_merged)
    let check_comp = |tag: &str, code: &str| {
        let rep = run_temp_rhai(tag, code, &[]);
        assert_eq!(rep["ok"], json!(true), "{tag} failed: {rep}");
        assert!(rep["not_merged"].as_array().is_none_or(|a| a.is_empty()), "{tag} not_merged: {}", rep["not_merged"]);
    };

    // Genre 1: Civil Utility Ladder Chassis + winch/bumper fastened_plate snapped on recessed front_mount + electrical_box on rail_web_r
    let g1 = r#"
fn help() { #{ role: "scene", makes: "obj2 sys1 g1 civil", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let fr = gen("structural_frame", #{ length: 3900, gauge: 920, rail_h: 145, rail_w: 68, section: "lipped_channel", profile: "double_kickup", kickup_h: 135, front_taper: 0.22, crossmembers: "tubular_k", cradle: true, front_end: "bumper_horns", rear_end: "bumper_horns", outriggers: "body_perch", outrigger_pairs: 2, web_holes: 5, web_pockets: true, fastener_m: 10, material_kind: "ecoat_steel" });
    let plate = gen("fastened_plate", #{ form: "flat_plate", shape: "rect_chamfered", width: 220, height: 120, thickness: 14, fastener_kind: "hex_bolt_washer", fastener_m: 8, pattern: "corners", boss_h: 10, gussets: 2, material_kind: "galv_steel" });
    let ebox = gen("electrical_box", #{ size: [180, 112, 68], style: "junction", glands: "bottom", paint: "steel", trim: "bright" });
    m.place("frame", fr);
    m.snap("front_plate", plate, "mount_back", "frame.front_mount", 0);
    m.on_site("jbox", ebox, "frame.rail_web_r", #{ pos: [0.5, 0.5] });
    m
}
"#;
    check_comp("obj2_sys1_g1_civil", g1);

    // Genre 2: Industrial I-Girder Plant Skid + pressure_vessel on deck_rear + electrical_box on deck_front + gusset plate on anchor_tabs outrigger_r_0
    let g2 = r#"
fn help() { #{ role: "scene", makes: "obj2 sys1 g2 industrial", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let fr = gen("structural_frame", #{ length: 2650, gauge: 1080, rail_h: 185, rail_w: 100, wall_t: 12, section: "i_girder", profile: "flat", kickup_h: 0, crossmembers: "gusseted_channel", cradle: true, front_end: "shackle_lugs", rear_end: "shackle_lugs", outriggers: "anchor_tabs", outrigger_pairs: 2, web_holes: 0, web_pockets: false, fastener_m: 16, material_kind: "oxide_steel" });
    let pv = gen("pressure_vessel", #{ style: "cylinder", radius: 115, height: 1100, guard: true });
    let ebox = gen("electrical_box", #{ size: [240, 260, 110], style: "disconnect", lever: true, glands: "bottom", paint: "steel", trim: "bright" });
    let side_pl = gen("fastened_plate", #{ form: "flat_plate", shape: "rect_chamfered", width: 76, height: 168, thickness: 14, fastener_kind: "hex_bolt_washer", fastener_m: 8, pattern: "corners", material_kind: "painted_steel" });
    m.place("frame", fr);
    m.on_site("vessel", pv, "frame.deck_rear", #{ pos: [0.5, 0.5] });
    m.on_site("ctrl_box", ebox, "frame.deck_front", #{ pos: [0.5, 0.5] });
    m.snap("side_mount", side_pl, "mount_back", "frame.outrigger_r_0", 0);
    m
}
"#;
    check_comp("obj2_sys1_g2_industrial", g2);

    // Genre 3: Sci-Fi Rover Spine + flood_pod snapped on front_mount + bracket plates on K-truss outriggers + electrical_box payload in belly_bay
    let g3 = r#"
fn help() { #{ role: "scene", makes: "obj2 sys1 g3 scifi", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let fr = gen("structural_frame", #{ length: 2750, gauge: 860, rail_h: 132, rail_w: 74, wall_t: 7, section: "box_tube", profile: "dropped_belly", kickup_h: 195, crossmembers: "x_brace", cradle: true, front_end: "splice_plate", rear_end: "splice_plate", outriggers: "side_flange", outrigger_pairs: 2, web_holes: 5, web_pockets: true, fastener_m: 10, material_kind: "anodized_alloy" });
    let pod = gen("luminaire_head", #{ body_kind: "flood_pod", mount_kind: "flange_yoke", optic_kind: "multi_lens", guard_kind: "visor_hood", fin_count: 9, tilt_deg: -15, mount_d: 120, lit: true, material_kind: "anodized_alu" });
    let pad_r = gen("fastened_plate", #{ form: "flat_plate", shape: "rect_chamfered", width: 136, height: 100, thickness: 14, fastener_kind: "socket_cap", fastener_m: 8, counterbore: true, gasket: true, pattern: "corners", material_kind: "anodized_alu" });
    let pad_l = gen("fastened_plate", #{ form: "flat_plate", shape: "rect_chamfered", width: 136, height: 100, thickness: 14, fastener_kind: "socket_cap", fastener_m: 8, counterbore: true, gasket: true, pattern: "corners", material_kind: "anodized_alu" });
    let batt = gen("electrical_box", #{ size: [340, 260, 96], style: "junction", glands: "none", paint: "iron", trim: "bright" });
    m.place("frame", fr);
    m.snap("headlamp", pod, "mount_in", "frame.front_mount", 0);
    m.snap("pod_r", pad_r, "mount_back", "frame.outrigger_r_0", 90);
    m.snap("pod_l", pad_l, "mount_back", "frame.outrigger_l_0", 90);
    m.on_site("battery", batt, "frame.belly_bay", #{ pos: [0.5, 0.5] });
    m
}
"#;
    check_comp("obj2_sys1_g3_scifi", g3);

    // Genre 4: Frontier Timber & Iron Wagon Frame + stave_barrel on deck_front + crate_box on deck_rear
    let g4 = r#"
fn help() { #{ role: "scene", makes: "obj2 sys1 g4 frontier", units: "mm", fields: #{}, example: #{} } }
fn make(s) {
    let m = model();
    let fr = gen("structural_frame", #{ length: 2750, gauge: 1000, rail_h: 172, rail_w: 114, wall_t: 8, section: "timber_beam", profile: "flat", kickup_h: 0, crossmembers: "bolstered_timber", cradle: false, front_end: "a_tongue", rear_end: "bumper_horns", outriggers: "stake_pockets", outrigger_pairs: 3, web_holes: 0, web_pockets: false, fastener_m: 12, material_kind: "oiled_timber" });
    let barrel = gen("stave_barrel", #{ height: 780, belly: 560, ends: 460, staves: 20, hoops: 6, tap: true });
    let crate = gen("crate_box", #{ size: [660, 440, 380], style: "timber_crate", lid: "shut", handles: true, latch: true });
    m.place("frame", fr);
    m.on_site("barrel", barrel, "frame.deck_front", #{ pos: [0.5, 0.5] });
    m.on_site("crate", crate, "frame.deck_rear", #{ pos: [0.5, 0.5] });
    m
}
"#;
    check_comp("obj2_sys1_g4_frontier", g4);
}
