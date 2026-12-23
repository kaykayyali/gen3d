//! gen3d list | params <generator>
//! gen3d make  <generator> <spec.json or -> --out part.glb[,part.stl] [--quality draft|game|hero|<mm> | --triangles N] [--soften R]
//! gen3d check <generator> <spec.json or -> [same options]          makes it, writes nothing, measures it
//! gen3d refine <part.glb> --out finer.glb --quality hero           the same item again from the recipe in the file
//! gen3d lod <part.glb> --out base [--levels hero,game,draft]       base_hero.glb, base_game.glb ... one report
//! gen3d measure <part.glb> [--against fine.glb]
//! gen3d materials <name> [--condition filthy]                   one recipe as it stands, with the condition laid over it
//! gen3d materials                                               what things can be made of, and the states they can be in
//! make and room take --condition <name, or {"dirt": 0.6, "rust": 0.4}>
//! Prints one JSON report. Exit 0: made. 1: the spec cannot work, with what would. 2: wrong use.
mod scene;
mod slots;
mod cuts;
mod compose;
mod shell;
mod measure;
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
    let (mut parts, left, seams) = if gen_script::moves(g) { (m.parts, vec![], vec![]) } else { shape::csg::merge(m.parts) };
    let softened = soften.map(|r| soften_parts(&mut parts, r));
    let faults: Vec<String> = parts.iter().flat_map(|p| p.faults()).map(|x| format!("generator fault, please report: {x}")).collect();
    if !faults.is_empty() { return Err(faults); }
    let mut report = m.report;
    report["joins"] = json!([scene::joins(&report), seams].concat());
    report["parts"] = json!(parts.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
    report["triangles"] = json!(parts.iter().map(|p| p.t.len()).sum::<usize>());
    report["not_merged"] = json!(left);
    if let Some(s) = softened { report["softened"] = json!(s); }
    Ok(shape::Made { parts, report, ..m })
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

fn write(m: &shape::Made, out: &str, recipe: &Value) {
    for o in out.split(',') {
        let b = if o.ends_with(".glb") { shape::glb_with(&m.parts, &m.ports, &scene::joins(&m.report), recipe.clone()) } else if o.ends_with(".stl") { shape::stl(&m.parts) } else { no(2, vec![format!("{o}: only .glb and .stl")]) };
        if let Err(e) = std::fs::write(o, b) { no(2, vec![format!("cannot write {o}: {e}")]) }
    }
}

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let mut opt = |name: &str| a.iter().position(|x| x == name).map(|i| { if i + 1 >= a.len() { no(2, vec![format!("{name} needs a value")]) } let v = a.remove(i + 1); a.remove(i); v });
    let (out, qual, tris, soft, ref_, levels) = (opt("--out"), opt("--quality"), opt("--triangles"), opt("--soften"), opt("--against"), opt("--levels"));
    let state = opt("--condition");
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
    if let Some(c) = &state { if let Err(e) = shape::materials::condition(&serde_json::from_str(c).unwrap_or_else(|_| json!(c))) { no(1, e) } }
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
    let run = |g: &str, spec: &str| {
        let made = match tris { Some(n) => budget(g, spec, soften, n).map(|(m, t)| (m, Some(t))), None => build(g, spec, soften).map(|m| (m, quality::tol())) };
        let (mut m, t) = made.unwrap_or_else(|e| no(1, e));
        m.report["quality"] = json!({"tolerance_mm": t.map(|t| (t * 1000.0).round() / 1000.0)});
        let recipe = json!({"generator": g, "spec": serde_json::from_str::<Value>(spec).unwrap_or(Value::Null), "tolerance_mm": t, "soften": soften});
        (m, recipe)
    };
    let glb = |f: &str| measure::read(f).unwrap_or_else(|e| no(2, vec![e]));
    match w[..] {
        ["materials"] => stop(0, shape::materials::list()),
        ["materials", name] => match shape::materials::full(name) { Ok(r) => stop(0, r), Err(e) => no(2, vec![e]) },
        ["list"] => stop(0, help().iter().map(|h| json!({"name": h["name"], "makes": h["makes"]})).collect()),
        ["params", g] => match help().into_iter().find(|h| h["name"] == g) { Some(h) => stop(0, h), None => no(2, vec![format!("there is no generator {g}; see gen3d list")]) },
        ["make", g, file] if out.is_some() => {
            let (mut m, recipe) = run(g, &read(file));
            let out = out.unwrap();
            write(&m, &out, &recipe);
            m.report["files"] = json!(out.split(',').collect::<Vec<_>>());
            stop(0, m.report)
        }
        ["check", g, file] => {
            let (m, _) = run(g, &read(file));
            let mut r = measure::report(&m.parts);
            r["quality"] = m.report["quality"].clone();
            stop(0, r)
        }
        ["refine", file] | ["lod", file] if out.is_some() => {
            let recipe = glb(file).recipe;
            let (Some(g), spec) = (recipe["generator"].as_str(), recipe["spec"].to_string()) else { no(2, vec![format!("{file} holds no recipe: it was not made by this gen3d; run gen3d make")]) };
            let soften = soften.or(recipe["soften"].as_f64());
            let out = out.unwrap();
            let list: Vec<String> = if w[0] == "refine" { vec![qual.clone().unwrap_or_else(|| no(2, vec!["refine needs --quality".into()]))] } else { levels.clone().unwrap_or("hero,game,draft".into()).split(',').map(String::from).collect() };
            let mut done = vec![];
            for q in &list {
                quality::set(level(q));
                let mut m = build(g, &spec, soften).unwrap_or_else(|e| no(1, e));
                let file = if w[0] == "refine" { out.clone() } else { format!("{out}_{q}.glb") };
                write(&m, &file, &json!({"generator": g, "spec": recipe["spec"], "tolerance_mm": quality::tol(), "soften": soften}));
                m.report = json!({"quality": q, "file": file, "triangles": m.parts.iter().map(|p| p.t.len()).sum::<usize>()});
                done.push(m.report);
            }
            stop(0, json!({"ok": true, "made": done}))
        }
        ["measure", file] => {
            let a = glb(file);
            let mut r = measure::report(&a.parts);
            if let Some(f) = ref_ { r["against"] = measure::against(&a.parts, &glb(&f).parts); }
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
        _ => no(2, vec!["use: gen3d list | params <g> | make <g> <spec> --out x.glb [--quality q | --triangles n] [--soften r] | check <g> <spec> | refine <x.glb> --out y.glb --quality q | lod <x.glb> --out base | measure <x.glb> [--against fine.glb] | kinds | room|block <ask.json> --out x | fill <block.json> --out x.glb [--gray] [--only box] [--walls mm] [--merge]".into()]),
    }
}
