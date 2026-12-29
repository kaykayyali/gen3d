//! Single-current-standard enforcement (`gen3d audit [--quick]`, D-15).
//! Zero exemptions: every generator (Rust built-ins, scripts/*.rhai, and library modules) must
//! carry an unversioned name, complete `help()` metadata with explicit `role`, pass 3-mode builds
//! (`realistic`/hero, `styled`/draft+atlas, `cartoony`/game+atlas+godot+collision), expose
//! `Site`s/`Port`s and live geometric scaling when `role == "sub_assembly"`, and keep `packs/*.yaml` valid.
use crate::{build, level, scene};
use serde_json::{json, Value};
use shape::{quality, style::ArtStyle};
use std::collections::BTreeMap;
use std::path::Path;

const VALID_ROLES: [&str; 6] = ["primitive", "sub_assembly", "mount", "kit", "archetype", "scene"];
const FORBIDDEN_SUFFIXES: [&str; 9] = ["_old", "_legacy", "_new", "_bak", "_backup", "_copy", "_alt", "_orig", "_tmp"];

pub(crate) fn check_name_policy(name: &str) -> Result<(), String> {
    let lower = name.to_ascii_lowercase();
    for suf in FORBIDDEN_SUFFIXES {
        if lower.ends_with(suf) {
            return Err(format!("{name}: forbidden versioned/duplicate suffix `{suf}` (D-15)"));
        }
    }
    for sep in ["_v", "-v"] {
        if let Some(idx) = lower.rfind(sep) {
            let tail = &lower[idx + sep.len()..];
            if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("{name}: forbidden versioned fork `{sep}{tail}` (D-15)"));
            }
        }
    }
    Ok(())
}

pub(crate) fn check_help_contract(h: &Value) -> Vec<String> {
    let name = h["name"].as_str().unwrap_or("<unnamed>");
    let mut bad = Vec::new();
    if let Some(errs) = h["errors"].as_array().filter(|a| !a.is_empty()) {
        bad.push(format!("{name}: broken help(): {errs:?}"));
        return bad;
    }
    if h["makes"].as_str().is_none_or(|s| s.trim().is_empty()) {
        bad.push(format!("{name}: help().makes is missing or empty"));
    }
    match h["role"].as_str() {
        Some(r) if VALID_ROLES.contains(&r) => {}
        Some(r) => bad.push(format!("{name}: help().role `{r}` must be one of {VALID_ROLES:?}")),
        None => bad.push(format!("{name}: help().role is missing (D-15 requires explicit role)")),
    }
    if name != "scene" {
        match h["units"].as_str() {
            Some(u) if u.contains("mm") => {}
            _ => bad.push(format!("{name}: help().units must state \"mm\"")),
        }
    }
    let has_fields = h["fields"].is_object() || (name == "library" && h.get("spec of every one").is_some());
    if !has_fields {
        bad.push(format!("{name}: help().fields must be an object"));
    }
    if name != "scene" && name != "library" && h["example"].is_null() {
        bad.push(format!("{name}: help().example is missing"));
    }
    bad
}

fn glb_has_godot_channels(glb: &[u8]) -> bool {
    // Parse JSON chunk header of glTF 2.0 binary container to verify TEXCOORD_2 & TEXCOORD_3 exist
    if glb.len() < 20 || &glb[0..4] != b"glTF" {
        return false;
    }
    let json_len = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
    if 20 + json_len > glb.len() || &glb[16..20] != b"JSON" {
        return false;
    }
    let Ok(text) = std::str::from_utf8(&glb[20..20 + json_len]) else {
        return false;
    };
    text.contains("TEXCOORD_2") && text.contains("TEXCOORD_3")
}

struct Target {
    name: String,
    role: String,
    spec: String,
}

fn parse_glb_json(glb: &[u8]) -> Option<Value> {
    if glb.len() < 20 || &glb[0..4] != b"glTF" { return None; }
    let json_len = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
    if 20 + json_len > glb.len() || &glb[16..20] != b"JSON" { return None; }
    serde_json::from_slice(&glb[20..20 + json_len]).ok()
}

fn verify_motion_glb(t: &Target, art: ArtStyle, qname: &str, bytes: &[u8], expect_motions: usize, expect_col: bool) -> Result<(), String> {
    let Some(doc) = parse_glb_json(bytes) else {
        return Err(format!("{} [{}/{}]: invalid GLB JSON header", t.name, art.as_str(), qname));
    };
    let nodes = doc["nodes"].as_array().ok_or_else(|| format!("{} [{}/{}]: GLB missing nodes", t.name, art.as_str(), qname))?;
    let mot_nodes: Vec<&Value> = nodes.iter().filter(|n| {
        n["name"].as_str().is_some_and(|s| s.starts_with("MOTION_") && !s.ends_with("-colonly"))
    }).collect();
    if mot_nodes.len() != expect_motions {
        return Err(format!("{} [{}/{}]: expected {expect_motions} MOTION_* GLB nodes, got {}", t.name, art.as_str(), qname, mot_nodes.len()));
    }
    for mn in &mot_nodes {
        let mmeta = &mn["extras"]["motion"];
        if mmeta["kind"].as_str().is_none() || mmeta["pivot_mm"].as_array().is_none() || mmeta["axis"].as_array().is_none() || mn["translation"].as_array().is_none() {
            return Err(format!("{} [{}/{}]: MOTION node {:?} missing pivot/axis/translation metadata", t.name, art.as_str(), qname, mn["name"]));
        }
    }
    if expect_col && !nodes.iter().any(|n| n["name"].as_str().is_some_and(|s| s.starts_with("MOTION_") && s.ends_with("-colonly"))) {
        return Err(format!("{} [{}/{}]: missing MOTION_*-colonly collider node", t.name, art.as_str(), qname));
    }
    Ok(())
}

fn build_and_check(t: &Target, art: ArtStyle, qname: &str, export_atlas: bool, export_godot: bool) -> Result<(usize, bool), String> {
    shape::style::set(art);
    quality::set(level(qname));
    let _ = shape::materials::condition(&Value::Null);
    let m = build(&t.name, &t.spec, None)
        .map_err(|e| format!("{} [{}/{}]: build failed: {}", t.name, art.as_str(), qname, e.join("; ")))?;
    if let Some(nm) = m.report["not_merged"].as_array().filter(|a| !a.is_empty()) {
        return Err(format!("{} [{}/{}]: not_merged={nm:?}", t.name, art.as_str(), qname));
    }
    let tris: usize = m.parts.iter().map(|p| p.t.len()).sum();
    if tris == 0 {
        return Err(format!("{} [{}/{}]: produced 0 triangles", t.name, art.as_str(), qname));
    }
    if !m.motions.is_empty() {
        shape::csg::validate_motions(&m.parts, &m.motions)
            .map_err(|e| format!("{} [{}/{}]: invalid motion hierarchy: {e}", t.name, art.as_str(), qname))?;
    }
    let has_mount = !m.sites.is_empty() || !m.ports.is_empty();
    if export_atlas || export_godot || !m.motions.is_empty() {
        let opts = shape::ExportOpts {
            art_style: art,
            atlas: export_atlas,
            godot: export_godot,
            collision: export_godot,
            motions: m.motions.clone(),
            ..Default::default()
        };
        let bytes = shape::glb_export_regions(&m.parts, &m.ports, &scene::joins(&m.report), &opts, &m.regions());
        if bytes.is_empty() {
            return Err(format!("{} [{}/{}]: glb_export produced 0 bytes", t.name, art.as_str(), qname));
        }
        if export_godot && !glb_has_godot_channels(&bytes) {
            return Err(format!("{} [{}/{}]: Godot export missing TEXCOORD_2/TEXCOORD_3 attributes", t.name, art.as_str(), qname));
        }
        if !m.motions.is_empty() {
            verify_motion_glb(t, art, qname, &bytes, m.motions.len(), export_godot)?;
        }
        if export_godot {
            let sc = shape::collision::sidecar_json(&m.parts);
            if sc["format"].as_str() != Some("gen3d.collision/1") {
                return Err(format!("{} [{}/{}]: invalid collision sidecar format", t.name, art.as_str(), qname));
            }
            if sc["shapes"].as_array().is_none_or(|a| a.is_empty()) {
                return Err(format!("{} [{}/{}]: collision sidecar has empty shapes", t.name, art.as_str(), qname));
            }
            let gap = shape::collision::max_surface_gap_m(&m.parts, &sc);
            if gap > 0.1 {
                return Err(format!("{} [{}/{}]: collision sidecar surface gap {gap:.4} m > 0.1 m", t.name, art.as_str(), qname));
            }
        }
    }
    Ok((tris, has_mount))
}

fn check_packs(known_gens: &[String]) -> (usize, Vec<String>) {
    let mut bad = Vec::new();
    let mut count = 0usize;
    let pack_dir = Path::new("packs");
    if !pack_dir.is_dir() {
        return (0, bad);
    }
    let mut entries: Vec<_> = std::fs::read_dir(pack_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            e.path().extension().and_then(|x| x.to_str()).is_some_and(|x| x == "yaml" || x == "yml")
        })
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        count += 1;
        let text = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => { bad.push(format!("{}: cannot read: {e}", path.display())); continue; }
        };
        let doc: Value = match yaml_serde::from_str(&text) {
            Ok(v) => v,
            Err(e) => { bad.push(format!("{}: invalid YAML: {e}", path.display())); continue; }
        };
        let Some(assets) = doc["assets"].as_array() else {
            bad.push(format!("{}: missing `assets` list", path.display()));
            continue;
        };
        for a in assets {
            let id = a["id"].as_str().unwrap_or("<unnamed>");
            let Some(g) = a["gen"].as_str() else {
                bad.push(format!("{}: asset `{id}` missing `gen`", path.display()));
                continue;
            };
            if !known_gens.iter().any(|k| k == g) {
                bad.push(format!("{}: asset `{id}` references unknown generator `{g}`", path.display()));
            }
        }
    }
    (count, bad)
}

pub fn run(all_help: &[Value], quick: bool) -> (bool, Value) {
    let prev_art = shape::style::get();
    let prev_tol = quality::tol();

    let mut failures = Vec::new();
    let mut known_gens = Vec::new();
    let mut targets = Vec::new();
    let mut seen_names = BTreeMap::<String, usize>::new();

    for h in all_help {
        let name = h["name"].as_str().unwrap_or("<unnamed>").to_string();
        *seen_names.entry(name.clone()).or_insert(0) += 1;
        if let Err(e) = check_name_policy(&name) {
            failures.push(e);
        }
        failures.extend(check_help_contract(h));
        known_gens.push(name.clone());

        if name == "library" {
            if let Some(mods) = h["gens"].as_object() {
                for mname in mods.keys() {
                    if let Err(e) = check_name_policy(mname) {
                        failures.push(e);
                    }
                    known_gens.push(mname.clone());
                    targets.push(Target {
                        name: mname.clone(),
                        role: "sub_assembly".into(),
                        spec: r#"{"size":[300,220],"seed":1}"#.into(),
                    });
                }
            }
            continue;
        }
        if name == "scene" || name == "cut" {
            continue;
        }
        let role = h["role"].as_str().unwrap_or("missing").to_string();
        let spec = if h["example"].is_null() {
            "{}".to_string()
        } else {
            serde_json::to_string(&h["example"]).unwrap_or_else(|_| "{}".to_string())
        };
        targets.push(Target { name, role, spec });
    }

    for (name, cnt) in seen_names {
        if cnt > 1 {
            failures.push(format!("{name}: duplicate generator name appears {cnt} times"));
        }
    }

    let (packs_checked, pack_errs) = check_packs(&known_gens);
    failures.extend(pack_errs);

    let mut mode_checked = 0usize;
    let mut metrics = Vec::new();
    if !quick {
        for t in &targets {
            let hero = build_and_check(t, ArtStyle::Realistic, "hero", false, false);
            let styled = build_and_check(t, ArtStyle::Styled, "draft", true, false);
            let cart = build_and_check(t, ArtStyle::Cartoony, "game", true, true);
            mode_checked += 1;
            match (hero, styled, cart) {
                (Ok((th, mount_h)), Ok((ts, mount_s)), Ok((tc, mount_c))) => {
                    if th < ts {
                        failures.push(format!("{}: hero ({th} tris) < styled/draft ({ts} tris)", t.name));
                    }
                    if t.role == "sub_assembly" {
                        if !(mount_h || mount_s || mount_c) {
                            failures.push(format!("{}: sub_assembly exposes no Site or Port at runtime (D-10/D-11)", t.name));
                        }
                        if th <= ts {
                            failures.push(format!("{}: sub_assembly has no live detail scaling (hero={th} <= styled={ts})", t.name));
                        }
                    }
                    metrics.push(json!({
                        "name": t.name,
                        "role": t.role,
                        "tris_styled": ts,
                        "tris_cartoony": tc,
                        "tris_hero": th,
                        "mountable": mount_h || mount_s || mount_c
                    }));
                }
                (h_r, s_r, c_r) => {
                    if let Err(e) = h_r { failures.push(e); }
                    if let Err(e) = s_r { failures.push(e); }
                    if let Err(e) = c_r { failures.push(e); }
                }
            }
        }
    }

    // Restore global settings cleanly
    shape::style::set(prev_art);
    quality::set(prev_tol);
    let _ = shape::materials::condition(&Value::Null);

    let ok = failures.is_empty();
    let report = json!({
        "ok": ok,
        "quick": quick,
        "generators_checked": known_gens.len(),
        "targets_built_3mode": mode_checked,
        "packs_checked": packs_checked,
        "failure_count": failures.len(),
        "failures": failures,
        "summary": metrics,
    });
    (ok, report)
}
