//! gen3d list | params <generator> | make <generator> <spec.json or -> --out part.glb[,part.stl]
//! Prints one JSON report. Exit 0: made. 1: the spec cannot work, with what would. 2: wrong use.
mod scene;
mod slots;
mod cuts;
use serde_json::{json, Value};
use std::io::Read;

fn stop(code: i32, v: Value) -> ! { println!("{}", serde_json::to_string_pretty(&v).unwrap()); std::process::exit(code) }
fn no(code: i32, e: Vec<String>) -> ! { stop(code, json!({"ok": false, "errors": e})) }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let w: Vec<&str> = a.iter().map(String::as_str).collect();
    let mut all = vec![gen_run::help(), gen_plate::help(), gen_turned::help(), gen_case::help(), gen_body::help(), gen_lamp::help(), cuts::help(), gen_kit::help(), scene::help()];
    // generators written in Rhai (scripts), read fresh on every call
    all.extend(gen_script::names().iter().map(|n| gen_script::help(n)));
    match w[..] {
        ["list"] => stop(0, all.iter().map(|h| json!({"name": h["name"], "makes": h["makes"]})).collect()),
        ["params", g] => match all.into_iter().find(|h| h["name"] == g) { Some(h) => stop(0, h), None => no(2, vec![format!("there is no generator {g}; see gen3d list")]) },
        ["make", g, file, "--out", out] => {
            let mut t = String::new();
            let read = if file == "-" { std::io::stdin().read_to_string(&mut t).map(|_| ()) } else { std::fs::read_to_string(file).map(|x| t = x) };
            if let Err(e) = read { no(2, vec![format!("cannot read {file}: {e}")]) }
            let hint = |e| vec![format!("the spec is not valid: {e}; see gen3d params {g}")];
            let made = if g == "scene" { serde_json::from_str(&t).map_err(hint).and_then(|s| scene::make(&s)) } else { serde_json::from_str(&t).map_err(hint).and_then(|v| scene::call(g, &v)).and_then(|m| {
                let (parts, left, seams) = if gen_script::moves(g) { (m.parts, vec![], vec![]) } else { shape::csg::merge(m.parts) };
                let faults: Vec<String> = parts.iter().flat_map(|p| p.faults()).map(|x| format!("generator fault, please report: {x}")).collect();
                if !faults.is_empty() { return Err(faults); }
                let mut report = m.report;
                report["joins"] = json!([scene::joins(&report), seams].concat());
                report["parts"] = json!(parts.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
                report["triangles"] = json!(parts.iter().map(|p| p.t.len()).sum::<usize>());
                report["not_merged"] = json!(left);
                Ok(shape::Made { parts, report, ..m })
            }) };
            let mut m = made.unwrap_or_else(|e| no(1, e));
            for o in out.split(',') {
                let b = if o.ends_with(".glb") { shape::glb(&m.parts, &m.ports, &scene::joins(&m.report)) } else if o.ends_with(".stl") { shape::stl(&m.parts) } else { no(2, vec![format!("{o}: only .glb and .stl")]) };
                if let Err(e) = std::fs::write(o, b) { no(2, vec![format!("cannot write {o}: {e}")]) }
            }
            m.report["files"] = json!(out.split(',').collect::<Vec<_>>());
            stop(0, m.report)
        }
        _ => no(2, vec!["use: gen3d list | gen3d params run | gen3d make run spec.json --out part.glb,part.stl".into()]),
    }
}
