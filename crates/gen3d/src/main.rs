//! gen3d list | catalog [--role r] [--kind k] | standards | params <generator>
//! gen3d make  <generator> <spec.json or -> --out part.glb[,part.stl] [--quality draft|game|hero|<mm> | --triangles N] [--soften R]
//! gen3d check <generator> <spec.json or -> [same options]          makes it, writes nothing, measures it
//! gen3d refine <part.glb> --out finer.glb --quality hero           the same item again from the recipe in the file
//! gen3d lod <part.glb> --out base [--levels hero,game,draft]       base_hero.glb, base_game.glb ... one report
//! gen3d measure <part.glb> [--against fine.glb]
//! gen3d materials                                               what things can be made of, and the states they can be in
//! make and room take --condition <name, or {"dirt": 0.6, "rust": 0.4}>
//! Prints one JSON report. Exit 0: made. 1: the spec cannot work, with what would. 2: wrong use.
mod scene;
mod slots;
mod cuts;
mod compose;
mod connect;
mod shell;
mod measure;
mod pack;
mod audit;
use serde_json::{json, Value};
use shape::quality;
use std::io::Read;

fn stop(code: i32, v: Value) -> ! { println!("{}", serde_json::to_string_pretty(&v).unwrap()); std::process::exit(code) }
fn no(code: i32, e: Vec<String>) -> ! { stop(code, json!({"ok": false, "errors": e})) }

fn level(q: &str) -> Option<f64> {
    if q == "std" { return None; }
    if let Some(l) = quality::LEVELS.iter().find(|l| l.0 == q) { return Some(l.1); }
    match q.parse::<f64>() { Ok(t) if (0.002..=20.0).contains(&t) => Some(t), _ => no(2, vec![format!("quality {q} is not known: std, draft, game, hero or a tolerance of 0.002 to 20 mm")]) }
}

/// Round the sharp edges of every part that lets it be done cleanly; the others stay as they were and are named.
fn soften_parts(parts: &mut [shape::Part], r: f64) -> Vec<Value> {
    parts.iter_mut().map(|p| match shape::csg::soften(p, r, 60.0) {
        Ok((q, loops, left)) => { let v = json!({"part": p.name, "loops": loops, "edges_left": left}); *p = q; v }
        Err(e) => json!({"part": p.name, "kept_sharp": e}),
    }).collect()
}

/// Run a generator once at the quality that is set.
fn build(g: &str, spec: &str, soften: Option<f64>) -> Result<shape::Made, Vec<String>> {
    let hint = |e| vec![format!("the spec is not valid: {e}; see gen3d params {g}")];
    if g == "scene" {
        let mut m = serde_json::from_str(spec).map_err(hint).and_then(|s| scene::make(&s))?;
        if let Some(r) = soften { let s = soften_parts(&mut m.parts, r); m.report["softened"] = json!(s); m.report["triangles"] = json!(m.parts.iter().map(|p| p.t.len()).sum::<usize>()); }
        return Ok(m);
    }
    let m = serde_json::from_str(spec).map_err(hint).and_then(|v| scene::call(g, &v))?;
    let legacy_moves = gen_script::moves(g) && m.motions.is_empty();
    let separables = m.separables();
    let in_regions = m.regions();
    let (mut parts, motions, left, seams, out_regions) = if legacy_moves {
        shape::csg::validate_motions(&m.parts, &m.motions).map_err(|e| vec![format!("generator fault, please report: {e}")])?;
        (m.parts, m.motions, vec![], vec![], in_regions)
    } else {
        let mr = shape::csg::merge_with_identity(m.parts, &m.motions, &separables, &in_regions)
            .map_err(|e| vec![format!("generator fault, please report: {e}")])?;
        (mr.parts, mr.motions, mr.not_merged, mr.seams, mr.regions)
    };
    let softened = soften.map(|r| soften_parts(&mut parts, r));
    let faults: Vec<String> = parts.iter().flat_map(|p| p.faults()).map(|x| format!("generator fault, please report: {x}")).collect();
    if !faults.is_empty() { return Err(faults); }
    let mut report = m.report;
    report["joins"] = json!([scene::joins(&report), seams].concat());
    report["parts"] = json!(parts.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
    report["triangles"] = json!(parts.iter().map(|p| p.t.len()).sum::<usize>());
    report["not_merged"] = json!(left);
    if !motions.is_empty() { report["motions"] = json!(motions.len()); }
    if !out_regions.is_empty() { report["_regions"] = json!(out_regions); }
    if !m.traces.is_empty() { report["affinity_traces"] = json!(m.traces); }
    if let Some(s) = softened { report["softened"] = json!(s); }
    Ok(shape::Made { parts, motions, report, ..m })
}

/// The finest tolerance whose mesh is within the triangle budget, found by running the generator again.
fn budget(g: &str, spec: &str, soften: Option<f64>, max: usize) -> Result<(shape::Made, f64), Vec<String>> {
    let (mut lo, mut hi, mut best) = (0.005f64, 5.0f64, None);
    let mut least = usize::MAX;
    for i in 0..10 {
        let t = if i == 0 { hi } else { (lo * hi).sqrt() };
        quality::set(Some(t));
        let m = build(g, spec, soften)?;
        let n: usize = m.parts.iter().map(|p| p.t.len()).sum();
        least = least.min(n);
        if n <= max { if i > 0 { hi = t; } best = Some((m, t)); } else if i == 0 { break; } else { lo = t; }
    }
    best.ok_or_else(|| vec![format!("{max} triangles is below what this item can be made of: the coarsest is {least}")])
}

fn write(m: &shape::Made, out: &str, recipe: &Value, opts: &shape::ExportOpts) {
    let mut o2 = opts.clone();
    o2.recipe = recipe.clone();
    o2.motions = m.motions.clone();
    o2.sites = m.sites.clone();
    o2.affinity_traces = m.traces.clone();
    let regs = m.regions();
    for o in out.split(',') {
        let b = if o.ends_with(".glb") { shape::glb_export_regions(&m.parts, &m.ports, &scene::joins(&m.report), &o2, &regs) } else if o.ends_with(".stl") { shape::stl(&m.parts) } else { no(2, vec![format!("{o}: only .glb and .stl")]) };
        if let Err(e) = std::fs::write(o, b) { no(2, vec![format!("cannot write {o}: {e}")]) }
        if o.ends_with(".glb") {
            let side = std::path::Path::new(o).with_extension("json");
            let sc = shape::collision::sidecar_json(&m.parts);
            let txt = serde_json::to_string_pretty(&sc).unwrap() + "\n";
            if let Err(e) = std::fs::write(&side, txt) { no(2, vec![format!("cannot write {}: {e}", side.display())]) }
        }
    }
}

fn parse_cond(c: &str) -> Value { serde_json::from_str(c).unwrap_or_else(|_| json!(c)) }

fn infer_role(h: &Value) -> &'static str {
    match h["role"].as_str() {
        Some("primitive") => "primitive",
        Some("sub_assembly") => "sub_assembly",
        Some("mount") => "mount",
        Some("kit") => "kit",
        Some("archetype") => "archetype",
        Some("scene") => "scene",
        _ => "missing",
    }
}

fn standards_json() -> Value {
    json!({
        "ok": true,
        "units": "mm",
        "source": "scripts/_standards.rhai",
        "ergonomics": {
            "seat_h": 450, "desk_h": 750, "bench_h": 900,
            "handle_h": 1000, "handrail_h": 1020,
            "door_w": 900, "door_h": 2100, "headroom_min": 2100,
            "stair_rise": 175, "stair_run": 270,
            "ladder_width": 420, "ladder_rung_pitch": 300, "ladder_standoff": 170, "ladder_cage_start": 2150,
            "grip_dia": 32
        },
        "modular_grid": { "bay_w": 4000, "bay_h": 3600, "wall_t": 250, "slab_t": 200 },
        "art_style_curves": {
            "realistic": { "trim_scale": 1.0, "hardware_scale": 1.0, "atlas_default": false },
            "styled":    { "trim_scale": 1.35, "hardware_scale": 1.35, "atlas_default": true },
            "cartoony":  { "trim_scale": 1.70, "hardware_scale": 1.75, "atlas_default": true }
        },
        "detail_tiers": { "draft": 0, "game": 1, "hero": 2 }
    })
}

fn role_order(r: &str) -> u8 {
    match r { "primitive" => 0, "sub_assembly" => 1, "mount" => 2, "kit" => 3, "archetype" => 4, "scene" => 5, _ => 6 }
}

fn catalog_json(all: &[Value], role_filter: Option<&str>, kind_filter: Option<&str>) -> Value {
    let mut items: Vec<Value> = all.iter().filter_map(|h| {
        let role = infer_role(h);
        if let Some(rf) = role_filter { if role != rf { return None; } }
        let kind = h["fits"]["kind"].as_str().or_else(|| h["kind"].as_str()).unwrap_or("").to_string();
        if let Some(kf) = kind_filter { if kind != kf { return None; } }
        let ports: Vec<Value> = if let Some(arr) = h["fits"]["ports"].as_array().or_else(|| h["ports"].as_array()) {
            arr.clone()
        } else {
            vec![]
        };
        let places: Vec<String> = if let Some(obj) = h["places"].as_object() {
            let mut ks: Vec<String> = obj.keys().cloned().collect();
            ks.sort();
            ks
        } else if let Some(arr) = h["sites"].as_array() {
            arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()
        } else {
            vec![]
        };
        let mut entry = json!({
            "name": h["name"],
            "role": role,
            "makes": h["makes"],
            "kind": if kind.is_empty() { Value::Null } else { json!(kind) },
            "ports": ports,
            "places": places,
            "moves": !h["moves"].is_null(),
            "script": h["script"],
        });
        if h["name"] == "library" {
            if let Some(mods) = h["gens"].as_object() {
                let mut names: Vec<String> = mods.keys().cloned().collect();
                names.sort();
                entry["kit_modules"] = json!(names);
            }
        }
        Some(entry)
    }).collect();
    items.sort_by(|a, b| {
        let ra = role_order(a["role"].as_str().unwrap_or(""));
        let rb = role_order(b["role"].as_str().unwrap_or(""));
        ra.cmp(&rb).then_with(|| a["name"].as_str().unwrap_or("").cmp(b["name"].as_str().unwrap_or("")))
    });
    let mut counts = serde_json::Map::new();
    for it in &items {
        let r = it["role"].as_str().unwrap_or("unknown");
        let n = counts.get(r).and_then(Value::as_u64).unwrap_or(0) + 1;
        counts.insert(r.into(), json!(n));
    }
    json!({ "ok": true, "counts": counts, "items": items })
}

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().map(String::as_str) == Some("pack") {
        gen_script::hooks(scene::call, compose::fit);
        for d in gen_script::dirs().into_iter().rev() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.ends_with(".materials.yaml") || n.ends_with(".conditions.yaml") {
                let r = std::fs::read_to_string(e.path()).map_err(|x| vec![format!("{n}: {x}")]).and_then(|t| shape::materials::learn(&t, &n, n.ends_with(".conditions.yaml")));
                if let Err(x) = r { no(1, x) }
            }
        } }
        pack::run(&a[1..]);
        return;
    }
    let mut opt = |name: &str| a.iter().position(|x| x == name).map(|i| { if i + 1 >= a.len() { no(2, vec![format!("{name} needs a value")]) } let v = a.remove(i + 1); a.remove(i); v });
    let (out, qual, tris, soft, ref_, levels) = (opt("--out"), opt("--quality"), opt("--triangles"), opt("--soften"), opt("--against"), opt("--levels"));
    let (state, art_arg, role_arg, kind_arg, size_arg) = (opt("--condition"), opt("--art-style"), opt("--role"), opt("--kind"), opt("--size"));
    let (png_out, env_arg, renderer_arg, res_arg) = (opt("--png"), opt("--env"), opt("--renderer"), opt("--res"));
    let tex_size: u32 = size_arg.map(|x| x.parse::<u32>().unwrap_or_else(|_| no(2, vec!["--size takes a texture size in pixels".into()]))).unwrap_or(2048);
    let tile_size: usize = res_arg.map(|x| x.parse::<usize>().unwrap_or_else(|_| no(2, vec!["--res takes a tile size in pixels".into()]))).unwrap_or(512).clamp(128, 1024);
    let env_preset = env_arg.as_deref().map(|s| shape::render::LightingPreset::parse(s).unwrap_or_else(|e| no(2, vec![e]))).unwrap_or(shape::render::LightingPreset::Studio);
    let renderer_mode = renderer_arg.as_deref().map(|s| shape::render::RendererMode::parse(s).unwrap_or_else(|e| no(2, vec![e]))).unwrap_or(shape::render::RendererMode::Auto);
    let render_opts = shape::render::RenderOpts { preset: env_preset, tile_size, renderer: renderer_mode, tex_size };
    let mut flag = |name: &str| a.iter().position(|x| x == name).map(|i| { a.remove(i); true }).unwrap_or(false);
    let (f_atlas, f_no_atlas, f_exact, f_godot, f_collision, f_quick, f_proof, f_strict, f_uv_packed) = (flag("--atlas"), flag("--no-atlas"), flag("--atlas-exact"), flag("--godot"), flag("--collision"), flag("--quick"), flag("--proof"), flag("--strict"), flag("--uv-packed"));
    if (f_atlas || f_exact) && f_no_atlas { no(2, vec!["give --atlas (or --atlas-exact) or --no-atlas, not both".into()]) }
    let art_cli = art_arg.as_deref().map(|s| shape::style::ArtStyle::parse(s).unwrap_or_else(|e| no(2, vec![e])));
    let art_default = art_cli.unwrap_or(shape::style::ArtStyle::Realistic);
    shape::style::set(art_default);
    let atlas_cli: Option<bool> = if f_atlas || f_exact { Some(true) } else if f_no_atlas { Some(false) } else { None };
    let soften = soft.map(|x| x.parse::<f64>().unwrap_or_else(|_| no(2, vec!["--soften takes a radius in mm".into()])));
    let tris = tris.map(|x| x.parse::<usize>().unwrap_or_else(|_| no(2, vec!["--triangles takes a number".into()])));
    if qual.is_some() && tris.is_some() { no(2, vec!["give --quality or --triangles, not both".into()]) }
    // the flag, else GEN3D_QUALITY (so that the sweep and any caller can set a level for a whole run)
    let qual = qual.or_else(|| std::env::var("GEN3D_QUALITY").ok().filter(|_| tris.is_none()));
    quality::set(qual.as_deref().and_then(level));
    let w: Vec<&str> = a.iter().map(String::as_str).collect();
    gen_script::hooks(scene::call, compose::fit);
    // materials and conditions of the user's own, next to their scripts
    for d in gen_script::dirs().into_iter().rev() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.ends_with(".materials.yaml") || n.ends_with(".conditions.yaml") {
            let r = std::fs::read_to_string(e.path()).map_err(|x| vec![format!("{n}: {x}")]).and_then(|t| shape::materials::learn(&t, &n, n.ends_with(".conditions.yaml")));
            if let Err(x) = r { no(1, x) }
        }
    } }
    let cond_cli: Value = match &state { Some(c) => parse_cond(c), None => Value::Null };
    if !cond_cli.is_null() { if let Err(e) = shape::materials::condition(&cond_cli) { no(1, e) } }
    let help = || {
        let mut all = vec![gen_run::help(), gen_plate::help(), gen_turned::help(), gen_case::help(), gen_body::help(), gen_lamp::help(), cuts::help(), gen_kit::help(), scene::help()];
        // generators written in Rhai (scripts), read fresh on every call
        all.extend(gen_script::names().iter().map(|n| gen_script::help(n)));
        all
    };
    let read = |file: &str| {
        let mut t = String::new();
        let r = if file == "-" { std::io::stdin().read_to_string(&mut t).map(|_| ()) } else { std::fs::read_to_string(file).map(|x| t = x) };
        if let Err(e) = r { no(2, vec![format!("cannot read {file}: {e}")]) }
        t
    };
    let make_opts = |art: shape::style::ArtStyle, atlas: bool, atlas_exact: bool, godot: bool, collision: bool| shape::ExportOpts {
        art_style: art, atlas, atlas_exact, godot, collision, ..Default::default()
    };
    let atlas_default = atlas_cli.unwrap_or_else(|| art_default.default_atlas());
    let run = |g: &str, spec: &str| {
        let made = match tris { Some(n) => budget(g, spec, soften, n).map(|(m, t)| (m, Some(t))), None => build(g, spec, soften).map(|m| (m, quality::tol())) };
        let (mut m, t) = made.unwrap_or_else(|e| no(1, e));
        m.report["quality"] = json!({"tolerance_mm": t.map(|t| (t * 1000.0).round() / 1000.0)});
        m.report["art_style"] = json!(art_default.as_str());
        let recipe = json!({"generator": g, "spec": serde_json::from_str::<Value>(spec).unwrap_or(Value::Null), "tolerance_mm": t, "soften": soften,
            "condition": cond_cli, "art_style": art_default.as_str(), "atlas": atlas_default, "atlas_exact": f_exact, "godot": f_godot, "collision": f_collision});
        (m, recipe)
    };
    let glb = |f: &str| measure::read(f).unwrap_or_else(|e| no(2, vec![e]));
    match w[..] {
        ["materials"] => stop(0, shape::materials::list()),
        ["standards"] => stop(0, standards_json()),
        ["audit"] => {
            let (ok, report) = audit::run(&help(), f_quick);
            stop(if ok { 0 } else { 1 }, report)
        }
        ["catalog"] => stop(0, catalog_json(&help(), role_arg.as_deref(), kind_arg.as_deref())),
        ["list"] => stop(0, help().iter().map(|h| json!({"name": h["name"], "makes": h["makes"]})).collect()),
        ["params", g] => match help().into_iter().find(|h| h["name"] == g) { Some(h) => stop(0, h), None => no(2, vec![format!("there is no generator {g}; see gen3d list")]) },
        ["make", g, file] if out.is_some() => {
            let (mut m, recipe) = run(g, &read(file));
            let out = out.unwrap();
            let opts = make_opts(art_default, atlas_default, f_exact, f_godot, f_collision);
            write(&m, &out, &recipe, &opts);
            m.report["files"] = json!(out.split(',').collect::<Vec<_>>());
            stop(0, m.report)
        }
        ["check", g, file] => {
            let (m, _) = run(g, &read(file));
            let mut r = measure::report(&m.parts);
            r["quality"] = m.report["quality"].clone();
            r["art_style"] = json!(art_default.as_str());
            let mut proof_val: Option<shape::verify::VerifyReport> = None;
            let _ = proof_val.is_some();
            if f_proof {
                let seps = m.separables();
                let sep_refs: Vec<&str> = seps.iter().map(String::as_str).collect();
                let opts = shape::verify::VerifyOpts { tex_size, uv_packed: f_uv_packed, ..Default::default() };
                let proof = shape::verify::verify_assembly(&m.parts, &sep_refs, &opts);
                let ok_strict = proof.ok_strict;
                r["proof"] = serde_json::to_value(&proof).unwrap();
                proof_val = Some(proof);
                if let Some(ref pout) = png_out {
                    let rr = shape::render::render_outputs(&m.parts, &render_opts, pout, proof_val.as_ref()).unwrap_or_else(|e| no(1, vec![e]));
                    r["render"] = serde_json::to_value(&rr).unwrap();
                }
                if f_strict && !ok_strict {
                    stop(1, r);
                }
            } else if let Some(ref pout) = png_out {
                let rr = shape::render::render_outputs(&m.parts, &render_opts, pout, None).unwrap_or_else(|e| no(1, vec![e]));
                r["render"] = serde_json::to_value(&rr).unwrap();
            }
            stop(0, r)
        }
        ["refine", file] | ["lod", file] if out.is_some() => {
            let recipe = glb(file).recipe;
            let (Some(g), spec) = (recipe["generator"].as_str(), recipe["spec"].to_string()) else { no(2, vec![format!("{file} holds no recipe: it was not made by this gen3d; run gen3d make")]) };
            let soften = soften.or(recipe["soften"].as_f64());
            let art = art_cli.unwrap_or_else(|| recipe["art_style"].as_str().and_then(|s| shape::style::ArtStyle::parse(s).ok()).unwrap_or(shape::style::ArtStyle::Realistic));
            shape::style::set(art);
            let atlas = atlas_cli.or_else(|| recipe["atlas"].as_bool()).unwrap_or_else(|| art.default_atlas());
            let exact = f_exact || recipe["atlas_exact"].as_bool().unwrap_or(false);
            let godot = f_godot || recipe["godot"].as_bool().unwrap_or(false);
            let collision = f_collision || recipe["collision"].as_bool().unwrap_or(false);
            let cond = if !cond_cli.is_null() { cond_cli.clone() } else { recipe["condition"].clone() };
            if let Err(e) = shape::materials::condition(&cond) { no(1, e) }
            let opts = make_opts(art, atlas, exact, godot, collision);
            let out = out.unwrap();
            let list: Vec<String> = if w[0] == "refine" { vec![qual.clone().unwrap_or_else(|| no(2, vec!["refine needs --quality".into()]))] } else { levels.clone().unwrap_or("hero,game,draft".into()).split(',').map(String::from).collect() };
            let mut done = vec![];
            for q in &list {
                quality::set(level(q));
                let mut m = build(g, &spec, soften).unwrap_or_else(|e| no(1, e));
                let file = if w[0] == "refine" { out.clone() } else { format!("{out}_{q}.glb") };
                let r = json!({"generator": g, "spec": recipe["spec"], "tolerance_mm": quality::tol(), "soften": soften,
                    "condition": cond, "art_style": art.as_str(), "atlas": atlas, "atlas_exact": exact, "godot": godot, "collision": collision});
                write(&m, &file, &r, &opts);
                m.report = json!({"quality": q, "art_style": art.as_str(), "file": file, "triangles": m.parts.iter().map(|p| p.t.len()).sum::<usize>()});
                done.push(m.report);
            }
            stop(0, json!({"ok": true, "made": done}))
        }
        ["render", file] if out.is_some() || png_out.is_some() => {
            let a = glb(file);
            let target = out.as_deref().or(png_out.as_deref()).unwrap();
            let proof = if f_proof {
                let opts = shape::verify::VerifyOpts { tex_size, uv_packed: f_uv_packed, ..Default::default() };
                Some(shape::verify::verify_assembly(&a.parts, &[], &opts))
            } else {
                None
            };
            let rr = shape::render::render_outputs_with_extras(&a.parts, &a.extras, &render_opts, target, proof.as_ref()).unwrap_or_else(|e| no(1, vec![e]));
            stop(0, json!({"ok": true, "triangles": a.parts.iter().map(|p| p.t.len()).sum::<usize>(), "parts": a.parts.len(), "render": rr}))
        }
        ["measure", file] => {
            let a = glb(file);
            let mut r = measure::report(&a.parts);
            if let Some(f) = ref_ { r["against"] = measure::against(&a.parts, &glb(&f).parts); }
            if f_proof {
                let opts = shape::verify::VerifyOpts { tex_size, uv_packed: f_uv_packed, ..Default::default() };
                let proof = shape::verify::verify_assembly(&a.parts, &[], &opts);
                let ok_strict = proof.ok_strict;
                r["proof"] = serde_json::to_value(&proof).unwrap();
                if let Some(ref pout) = png_out {
                    let rr = shape::render::render_outputs_with_extras(&a.parts, &a.extras, &render_opts, pout, Some(&proof)).unwrap_or_else(|e| no(1, vec![e]));
                    r["render"] = serde_json::to_value(&rr).unwrap();
                }
                if f_strict && !ok_strict {
                    stop(1, r);
                }
            } else if let Some(ref pout) = png_out {
                let rr = shape::render::render_outputs_with_extras(&a.parts, &a.extras, &render_opts, pout, None).unwrap_or_else(|e| no(1, vec![e]));
                r["render"] = serde_json::to_value(&rr).unwrap();
            }
            stop(0, r)
        }
        // for the comparison only: the mesh decimated by the boolean kernel instead of made again
        ["decimate", file, tol] if out.is_some() => {
            let t: f64 = tol.parse().unwrap_or_else(|_| no(2, vec!["a tolerance in mm".into()]));
            let parts: Vec<shape::Part> = glb(file).parts.iter().map(|p| shape::csg::decimate(p, t).unwrap_or_else(|e| no(1, vec![e]))).collect();
            std::fs::write(out.unwrap(), shape::glb(&parts, &[], &[])).unwrap();
            stop(0, json!({"ok": true, "triangles": parts.iter().map(|p| p.t.len()).sum::<usize>()}))
        }
        // a room in two steps (compose.rs). block: {room, topic, seed} -> block-out JSON; fill: block-out -> glb; room: both
        ["kinds"] => stop(0, compose::kinds()),
        [cmd @ ("block" | "fill" | "room"), file, ref flags @ ..] if out.is_some() => {
            let out = out.unwrap();
            let t0 = std::time::Instant::now();
            let t = read(file);
            let mut how = compose::How { gray: false, only: None, walls: None, merge: false };
            let mut f = flags.iter();
            while let Some(x) = f.next() { match *x { "--gray" => how.gray = true, "--merge" => how.merge = true, "--only" => how.only = f.next().map(|s| s.to_string()), "--walls" => how.walls = f.next().and_then(|s| s.parse().ok()), o => no(2, vec![format!("unknown flag {o}: --gray, --merge, --only <box>, --walls <mm>")]) } }
            let bad = |e: serde_json::Error| -> ! { no(1, vec![format!("{file} is not valid: {e}")]) };
            let b = if cmd == "fill" { serde_json::from_str::<compose::Block>(&t).unwrap_or_else(|e| bad(e)) } else { compose::block(&serde_json::from_str(&t).unwrap_or_else(|e| bad(e))).unwrap_or_else(|e| no(1, e)) };
            let t1 = t0.elapsed().as_millis() as u64;
            let put = |o: &str, bytes: Vec<u8>| if let Err(e) = std::fs::write(o, bytes) { no(2, vec![format!("cannot write {o}: {e}")]) };
            if cmd == "block" { put(&out, serde_json::to_vec_pretty(&b).unwrap()); stop(0, json!({"ok": true, "boxes": b.boxes.iter().map(|s| format!("{} {}x{}x{} {}", s.id, s.size[0], s.size[1], s.size[2], s.wall.as_deref().unwrap_or("island"))).collect::<Vec<_>>(), "notes": b.notes, "files": [out], "ms": t1})) }
            let mut m = compose::fill(&b, &how).unwrap_or_else(|e| no(1, e));
            let mut files = vec![out.to_string()];
            if cmd == "room" { let j = format!("{}.blockout.json", out.trim_end_matches(".glb")); put(&j, serde_json::to_vec_pretty(&b).unwrap()); files.push(j); }
            put(&out, shape::glb(&m.parts, &m.ports, &[]));
            m.report["files"] = json!(files); m.report["ms"] = json!({"block": t1, "all": t0.elapsed().as_millis() as u64});
            if let Some(o) = m.report.as_object_mut() { o.remove("sites"); }
            stop(0, m.report)
        }
        _ => no(2, vec!["use: gen3d list | catalog [--role r] [--kind k] | standards | audit [--quick] | params <g> | make <g> <spec> --out x.glb [--quality q | --triangles n] [--soften r] [--condition c] [--art-style realistic|styled|cartoony] [--atlas|--atlas-exact|--no-atlas] [--godot] [--collision] | check <g> <spec> [--proof] [--strict] [--uv-packed] [--size N] [--png dir|file] [--env studio|night] [--renderer auto|cpu|gpu] [--res N] | render <x.glb> --out dir|file [--env studio|night] [--renderer auto|cpu|gpu] [--res N] [--proof] | refine <x.glb> --out y.glb --quality q | lod <x.glb> --out base | measure <x.glb> [--against fine.glb] [--proof] [--strict] [--uv-packed] [--size N] [--png dir|file] [--env studio|night] [--renderer auto|cpu|gpu] [--res N] | pack check|build <manifest.yaml> [--out dir] [--art-style s] [--quality q] [--godot] [--collision] [--lods] [--theme t] | kinds | room|block <ask.json> --out x | fill <block.json> --out x.glb [--gray] [--only box] [--walls mm] [--merge]".into()]),
    }
}
