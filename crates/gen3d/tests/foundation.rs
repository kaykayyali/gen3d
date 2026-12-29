//! Priority 0 foundation bug regression tests + Priority 1 vertical slice matrix
//! (`casemate_door` & `gate_valve` across 3 art styles x 3 qualities x 2 conditions = 36 baseline outputs).
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn tmp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("gen3d_found_{}_{name}", std::process::id()))
}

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

fn parse_glb_json(path: &std::path::Path) -> Value {
    let d = std::fs::read(path).unwrap();
    assert!(d.len() >= 28 && &d[..4] == b"glTF");
    let jl = u32::from_le_bytes(d[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&d[20..20 + jl]).unwrap()
}

/// Bug 1: Two distinct Material definitions sharing a name (`M_Panel` in gen-plate vs hinged_panel)
/// must never overwrite each other in the exported GLB.
#[test]
fn material_name_collision_is_disambiguated() {
    let out = tmp("mat_collision.glb");
    let scene = json!({
        "strict": false,
        "items": [
            {"name": "p", "gen": "plate", "spec": {"size": [300, 300], "thickness": 10}},
            {"name": "d", "gen": "hinged_panel", "spec": {"size": [200, 260], "thickness": 14, "open": 15}, "at": [400, 0, 0]}
        ]
    });
    let (code, rep) = run_gen3d(&["make", "scene", "-", "--out", out.to_str().unwrap()], Some(&scene.to_string()));
    assert_eq!(code, 0, "{rep}");
    let j = parse_glb_json(&out);
    let _ = std::fs::remove_file(&out);
    let panels: Vec<&Value> = j["materials"].as_array().unwrap().iter()
        .filter(|m| m["name"].as_str().is_some_and(|n| n.starts_with("M_Panel") && !n.contains("Frame")))
        .collect();
    assert_eq!(panels.len(), 2, "expected 2 disambiguated M_Panel materials, got: {panels:?}");
    let mut metals: Vec<f64> = panels.iter().map(|m| m["pbrMetallicRoughness"]["metallicFactor"].as_f64().unwrap()).collect();
    metals.sort_by(f64::total_cmp);
    assert!((metals[0] - 0.0).abs() < 1e-6 && (metals[1] - 0.9).abs() < 1e-6, "metals: {metals:?}");
}

/// Bug 2: `--condition`, `--art-style`, `--godot`, and `--atlas` survive `make -> refine -> lod` replay.
#[test]
fn recipe_replays_condition_and_art_style_through_refine_and_lod() {
    let orig = tmp("replay_orig.glb");
    let refd = tmp("replay_refined.glb");
    let lod_base = tmp("replay_lod");
    let spec = json!({"dn": 50, "paint": "oxblood"});

    let (c1, r1) = run_gen3d(
        &["make", "gate_valve", "-", "--out", orig.to_str().unwrap(), "--condition", "rusted_out", "--art-style", "styled", "--godot"],
        Some(&spec.to_string()),
    );
    assert_eq!(c1, 0, "{r1}");
    let j1 = parse_glb_json(&orig);
    assert_eq!(j1["asset"]["extras"]["recipe"]["condition"], json!("rusted_out"));
    assert_eq!(j1["asset"]["extras"]["recipe"]["art_style"], json!("styled"));
    assert_eq!(j1["asset"]["extras"]["atlas"], json!("palette"));

    let (c2, r2) = run_gen3d(&["refine", orig.to_str().unwrap(), "--out", refd.to_str().unwrap(), "--quality", "game"], None);
    assert_eq!(c2, 0, "{r2}");
    let j2 = parse_glb_json(&refd);
    assert_eq!(j2["asset"]["extras"]["recipe"]["condition"], json!("rusted_out"));
    assert_eq!(j2["asset"]["extras"]["recipe"]["art_style"], json!("styled"));
    assert_eq!(j2["asset"]["extras"]["recipe"]["godot"], json!(true));
    assert_eq!(j2["asset"]["extras"]["atlas"], json!("palette"));

    let (c3, r3) = run_gen3d(&["lod", orig.to_str().unwrap(), "--out", lod_base.to_str().unwrap(), "--levels", "game,draft"], None);
    assert_eq!(c3, 0, "{r3}");
    let lod_draft = PathBuf::from(format!("{}_draft.glb", lod_base.to_str().unwrap()));
    let lod_game = PathBuf::from(format!("{}_game.glb", lod_base.to_str().unwrap()));
    let j3 = parse_glb_json(&lod_draft);
    assert_eq!(j3["asset"]["extras"]["recipe"]["condition"], json!("rusted_out"));
    assert_eq!(j3["asset"]["extras"]["recipe"]["art_style"], json!("styled"));

    for f in [&orig, &refd, &lod_draft, &lod_game] { let _ = std::fs::remove_file(f); }
}

/// Bug 3 & Bug 6: Moving rigid groups export as pivoted `MOTION_*` nodes, and `measure` reconstructs world bounds
/// across multi-primitive atlas meshes and pivoted children while ignoring `-colonly` collider nodes.
#[test]
fn casemate_door_exports_pivoted_motion_node_and_measures_world_bounds() {
    let real = tmp("door_real.glb");
    let styled = tmp("door_styled.glb");
    let spec = json!({"box": [900, 200, 2050], "open": 30});

    let (c1, r1) = run_gen3d(&["make", "casemate_door", "-", "--out", real.to_str().unwrap()], Some(&spec.to_string()));
    assert_eq!(c1, 0, "{r1}");
    let (c2, r2) = run_gen3d(&["make", "casemate_door", "-", "--out", styled.to_str().unwrap(), "--art-style", "styled", "--godot", "--collision"], Some(&spec.to_string()));
    assert_eq!(c2, 0, "{r2}");

    let j = parse_glb_json(&styled);
    let nodes = j["nodes"].as_array().unwrap();
    let mot = nodes.iter().find(|n| n["name"].as_str().is_some_and(|s| s.starts_with("MOTION_") && !s.ends_with("-colonly"))).expect("missing MOTION_* pivot node");
    assert_eq!(mot["extras"]["motion"]["kind"], json!("turn"));
    assert!(mot["translation"].as_array().is_some(), "MOTION node must carry pivot translation");
    // Atlas batching: static group + motion group = only 2 render meshes (+ 2 collider meshes)
    let render_meshes: Vec<&Value> = j["meshes"].as_array().unwrap().iter().filter(|m| !m["name"].as_str().unwrap_or("").ends_with("-colonly")).collect();
    assert_eq!(render_meshes.len(), 2, "styled atlas casemate_door should batch into 2 rigid-group meshes (static + leaf), got {}", render_meshes.len());
    // Godot custom shader attributes present, COLOR_0 omitted, TEXCOORD_1 left free for LightmapGI
    let attrs = &render_meshes[0]["primitives"][0]["attributes"];
    assert!(attrs.get("TEXCOORD_2").is_some() && attrs.get("TEXCOORD_3").is_some(), "missing Godot shader channels: {attrs}");
    assert!(attrs.get("COLOR_0").is_none(), "COLOR_0 must not hold raw wear masks");
    assert!(attrs.get("TEXCOORD_1").is_none(), "TEXCOORD_1 must stay free for LightmapGI");
    // Colliders present
    assert!(nodes.iter().any(|n| n["name"].as_str().is_some_and(|s| s.ends_with("-colonly"))));

    // Measure both and verify world size agrees closely (pivoted children transformed back cleanly)
    let (_, m1) = run_gen3d(&["measure", real.to_str().unwrap()], None);
    let (_, m2) = run_gen3d(&["measure", styled.to_str().unwrap()], None);
    assert_eq!(m1["open_parts"], json!(0), "{m1}");
    assert_eq!(m2["open_parts"], json!(0), "{m2}");
    for axis in 0..3 {
        let a = m1["size_mm"][axis].as_f64().unwrap();
        let b = m2["size_mm"][axis].as_f64().unwrap();
        assert!((a - b).abs() < 15.0, "axis {axis} real={a} styled={b}");
    }
    let _ = std::fs::remove_file(&real);
    let _ = std::fs::remove_file(&styled);
}

/// Bug 4: `gate_valve` with `dn: 50` matches `_conn.rhai` EN 1092-1 PN16 / EN 558 series 14 dimensions
/// (flange OD = 165 mm, face-to-face mating plane = +-75 mm, span = 150 mm).
#[test]
fn gate_valve_dn50_matches_conn_flange_and_span() {
    let out = tmp("valve_dn50.glb");
    let spec = json!({"dn": 50});
    let (code, rep) = run_gen3d(&["make", "gate_valve", "-", "--out", out.to_str().unwrap()], Some(&spec.to_string()));
    assert_eq!(code, 0, "{rep}");
    assert_eq!(rep["length"], json!(150.0), "{rep}");
    assert_eq!(rep["flange_od"], json!(165.0), "{rep}");

    let j = parse_glb_json(&out);
    let nodes = j["nodes"].as_array().unwrap();
    let pa = nodes.iter().find(|n| n["name"] == "PORT_a").expect("PORT_a");
    let pb = nodes.iter().find(|n| n["name"] == "PORT_b").expect("PORT_b");
    let xa = pa["translation"][0].as_f64().unwrap() * 1000.0;
    let xb = pb["translation"][0].as_f64().unwrap() * 1000.0;
    assert!((xa - (-75.0)).abs() < 0.2 && (xb - 75.0).abs() < 0.2, "ports at {xa} and {xb} mm, expected +-75 mm");
    assert_eq!(pa["extras"]["gender"], json!("sym"));
    assert_eq!(pa["extras"]["size"], json!(50.0));
    // Verify the actual merged body/flange mesh spans +-74 mm in X (150 mm face-to-face minus 2 mm gasket) and 165 mm OD in Z
    let meshes = j["meshes"].as_array().unwrap();
    let accs = j["accessors"].as_array().unwrap();
    let body_mesh = meshes.iter().find(|m| m["name"].as_str().is_some_and(|s| s.contains("valve_fl") || s.contains("valve_body"))).expect("valve flange/body mesh");
    let pos_acc = &accs[body_mesh["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize];
    let min_x = pos_acc["min"][0].as_f64().unwrap() * 1000.0;
    let max_x = pos_acc["max"][0].as_f64().unwrap() * 1000.0;
    let flange_span = max_x - min_x;
    assert!((flange_span - 148.0).abs() < 2.5, "DN50 flange face-to-face X span = {flange_span} mm (min={min_x}, max={max_x})");
    let _ = std::fs::remove_file(&out);
}

/// Priority 1 Vertical Slice: 2 subjects (`casemate_door`, `gate_valve`) x 3 art styles x 3 qualities x 2 conditions = 36 outputs.
#[test]
fn vertical_slice_36_matrix_passes_cleanly() {
    let subjects = [
        ("casemate_door", json!({"box": [900, 200, 2050], "open": 25})),
        ("gate_valve", json!({"dn": 50, "paint": "oxblood"})),
    ];
    let mut count = 0;
    for (gen, spec) in &subjects {
        for style in ["realistic", "styled", "cartoony"] {
            for qual in ["draft", "game", "hero"] {
                for cond in ["new", "worn"] {
                    let out = tmp(&format!("slice_{gen}_{style}_{qual}_{cond}.glb"));
                    let (code, rep) = run_gen3d(
                        &["make", gen, "-", "--out", out.to_str().unwrap(), "--art-style", style, "--quality", qual, "--condition", cond, "--godot"],
                        Some(&spec.to_string()),
                    );
                    assert_eq!(code, 0, "{gen} {style} {qual} {cond}: {rep}");
                    assert!(rep["not_merged"].as_array().is_none_or(|a| a.is_empty()), "{gen} {style} {qual} {cond}: not_merged={}", rep["not_merged"]);
                    let j = parse_glb_json(&out);
                    assert_eq!(j["asset"]["extras"]["art_style"], json!(style));
                    if style == "realistic" {
                        assert!(j["asset"]["extras"].get("atlas").is_none());
                    } else {
                        assert_eq!(j["asset"]["extras"]["atlas"], json!("palette"));
                    }
                    let (mc, mrep) = run_gen3d(&["measure", out.to_str().unwrap()], None);
                    assert_eq!(mc, 0, "{gen} {style} {qual} {cond} measure: {mrep}");
                    assert_eq!(mrep["open_parts"], json!(0), "{gen} {style} {qual} {cond}: open parts in {mrep}");
                    let _ = std::fs::remove_file(&out);
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 36);
}

#[test]
fn pack_check_and_build_emit_shared_atlas_themes_shader_and_catalog() {
    let dir = std::env::temp_dir().join(format!("gen3d_pack_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = dir.join("mini_pack.yaml");
    let out_dir = dir.join("dist");
    let yaml = r#"
name: mini_test
version: "0.1.0"
grid_mm: [4000, 250, 3600]
atlas_size: 256
default_theme: industrial
themes:
  industrial:
    saturation: 1.0
    brightness: 1.0
  toon_pop:
    saturation: 1.25
    brightness: 1.08
    overrides:
      M_NIND_Oxblood: [0.55, 0.10, 0.08]
assets:
  - id: valve
    category: utilities
    gen: gate_valve
    base_spec:
      dn: 50
    variants:
      red: { paint: oxblood }
      steel: { paint: steel }
  - id: door
    category: openings
    gen: casemate_door
    spec:
      box: [900, 200, 2050]
      open: 20
"#;
    std::fs::write(&manifest, yaml).unwrap();

    let (cc, crep) = run_gen3d(&["pack", "check", manifest.to_str().unwrap()], None);
    assert_eq!(cc, 0, "{crep}");
    assert_eq!(crep["assets"], json!(3));

    let (bc, brep) = run_gen3d(&[
        "pack", "build", manifest.to_str().unwrap(),
        "--out", out_dir.to_str().unwrap(),
        "--art-style", "styled",
        "--godot",
        "--collision",
    ], None);
    assert_eq!(bc, 0, "{brep}");
    assert_eq!(brep["assets"], json!(3));
    assert_eq!(brep["atlas_material"], json!("M_Pack_mini_test_styled"));

    // Verify both themes' shared textures, shader, materials, and catalog exist
    for rel in [
        "textures/palette_industrial_albedo.png",
        "textures/palette_industrial_mr.png",
        "textures/palette_toon_pop_albedo.png",
        "textures/palette_toon_pop_mr.png",
        "shaders/gen3d_pack.gdshader",
        "materials/mini_test_styled_industrial.tres",
        "materials/mini_test_styled_toon_pop.tres",
        "materials/mini_test_glass.tres",
        "catalog.json",
    ] {
        assert!(out_dir.join(rel).is_file(), "missing {rel}");
    }

    // Verify external relative URIs and shared material name across two different asset GLBs
    let j_valve = parse_glb_json(&out_dir.join("models/valve_red.glb"));
    let j_door = parse_glb_json(&out_dir.join("models/door.glb"));
    for j in [&j_valve, &j_door] {
        assert_eq!(j["materials"][0]["name"], json!("M_Pack_mini_test_styled"));
        assert_eq!(j["images"][0]["uri"], json!("../textures/palette_industrial_albedo.png"));
        assert_eq!(j["images"][1]["uri"], json!("../textures/palette_industrial_mr.png"));
        assert_eq!(j["asset"]["extras"]["atlas"], json!("palette"));
    }

    // Verify shader reads CUSTOM0 (TEXCOORD_2 / TEXCOORD_3) and stays valid
    let shader = std::fs::read_to_string(out_dir.join("shaders/gen3d_pack.gdshader")).unwrap();
    assert!(shader.contains("CUSTOM0") && shader.contains("shader_type spatial;"));

    // Verify catalog JSON structure
    let cat: Value = serde_json::from_str(&std::fs::read_to_string(out_dir.join("catalog.json")).unwrap()).unwrap();
    assert_eq!(cat["asset_count"], json!(3));
    assert_eq!(cat["assets"].as_array().unwrap().len(), 3);

    // Verify measure reads external-URI GLBs cleanly with 0 open parts
    let (mc, mrep) = run_gen3d(&["measure", out_dir.join("models/door.glb").to_str().unwrap()], None);
    assert_eq!(mc, 0, "{mrep}");
    assert_eq!(mrep["open_parts"], json!(0), "{mrep}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn collision_sidecar_written_beside_exported_glbs() {
    let dir = std::env::temp_dir().join(format!("gen3d_col_sidecar_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    for (gen, spec) in [
        ("work_bench", json!({})),
        ("oil_drums", json!({})),
        ("roller_shutter", json!({})),
    ] {
        let glb = dir.join(format!("{gen}.glb"));
        let col = dir.join(format!("{gen}.json"));
        let (c, rep) = run_gen3d(&["make", gen, "-", "--out", glb.to_str().unwrap()], Some(&spec.to_string()));
        assert_eq!(c, 0, "{gen}: {rep}");
        assert!(glb.is_file(), "{gen}: missing glb");
        assert!(col.is_file(), "{gen}: missing collision sidecar JSON");
        let sc: Value = serde_json::from_str(&std::fs::read_to_string(&col).unwrap()).unwrap();
        assert_eq!(sc["format"], json!("gen3d.collision/1"), "{gen}: {sc}");
        assert_eq!(sc["units"], json!("m"));
        assert_eq!(sc["up"], json!("Y"));
        assert_eq!(sc["origin"], json!("bbox_bottom_centre"));
        let shapes = sc["shapes"].as_array().unwrap();
        assert!(!shapes.is_empty(), "{gen}: empty collision shapes");
        for s in shapes {
            let kind = s["shape"].as_str().unwrap();
            assert!(["box", "cylinder", "roller"].contains(&kind), "{gen}: unexpected shape {kind}");
            assert_eq!(s["at"].as_array().unwrap().len(), 3);
            assert_eq!(s["size"].as_array().unwrap().len(), 3);
        }
    }

    // roller_shutter example defaults closed (open: 0.0)
    let (pc, prep) = run_gen3d(&["params", "roller_shutter"], None);
    assert_eq!(pc, 0, "{prep}");
    assert_eq!(prep["example"]["open"], json!(0.0), "{prep}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sign_fixture_extrudes_3d_text_across_art_styles() {
    let dir = std::env::temp_dir().join(format!("gen3d_k9_sign_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // Verify exact failing CI rain_downspout spec stays merged & clean
    let (rc, rrep) = run_gen3d(
        &["check", "rain_downspout", "-"],
        Some(&json!({"height":3865.2,"offset":255.9,"paint":"steel","radius":49.8,"section":"round","shoe":"drain"}).to_string()),
    );
    assert_eq!(rc, 0, "rain_downspout CI repro failed: {rrep}");
    assert_eq!(rrep["ok"], json!(true), "{rrep}");
    assert!(rrep["not_merged"].as_array().is_none_or(|a| a.is_empty()), "{rrep}");

    for (label, base_spec, text_spec) in [
        (
            "stop_octagon",
            json!({"style": "road_sign", "shape": "octagon", "size": [600, 600], "bracket": "pole"}),
            json!({"style": "road_sign", "shape": "octagon", "size": [600, 600], "bracket": "pole", "text": "STOP"}),
        ),
        (
            "exit_lightbox",
            json!({"style": "lightbox", "shape": "rect", "size": [800, 320], "bracket": "wall", "state": "green"}),
            json!({"style": "lightbox", "shape": "rect", "size": [800, 320], "bracket": "wall", "state": "green", "text": "EXIT 01"}),
        ),
    ] {
        for style in ["realistic", "styled", "cartoony"] {
            let (bc, brep) = run_gen3d(&["check", "sign_fixture", "-", "--art-style", style], Some(&base_spec.to_string()));
            assert_eq!(bc, 0, "{label}/{style} base: {brep}");
            let base_tris = brep["triangles"].as_u64().unwrap();

            let glb = dir.join(format!("{label}_{style}.glb"));
            let col = dir.join(format!("{label}_{style}.json"));
            let (tc, trep) = run_gen3d(
                &["make", "sign_fixture", "-", "--art-style", style, "--out", glb.to_str().unwrap()],
                Some(&text_spec.to_string()),
            );
            assert_eq!(tc, 0, "{label}/{style}: {trep}");
            assert_eq!(trep["ok"], json!(true), "{label}/{style}: {trep}");
            assert!(trep["not_merged"].as_array().is_none_or(|a| a.is_empty()), "{label}/{style}: {trep}");
            let text_tris = trep["triangles"].as_u64().unwrap();
            assert!(text_tris > base_tris, "{label}/{style}: expected lettering to add triangles ({text_tris} <= {base_tris})");
            assert!(col.is_file(), "{label}/{style}: missing collision sidecar");
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
}
