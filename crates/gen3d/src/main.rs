//! gen3d list | params <generator> | make <generator> <spec.json or -> --out part.glb[,part.stl]
//! Prints one JSON report. Exit 0: made. 1: the spec cannot work, with what would. 2: wrong use.
use serde_json::{json, Value};
use std::io::Read;

fn stop(code: i32, v: Value) -> ! { println!("{}", serde_json::to_string_pretty(&v).unwrap()); std::process::exit(code) }
fn no(code: i32, e: Vec<String>) -> ! { stop(code, json!({"ok": false, "errors": e})) }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let w: Vec<&str> = a.iter().map(String::as_str).collect();
    match w[..] {
        ["list"] => stop(0, json!([{"name": "run", "makes": gen_run::help()["makes"]}])),
        ["params", "run"] => stop(0, gen_run::help()),
        ["make", "run", file, "--out", out] => {
            let mut t = String::new();
            let read = if file == "-" { std::io::stdin().read_to_string(&mut t).map(|_| ()) } else { std::fs::read_to_string(file).map(|x| t = x) };
            if let Err(e) = read { no(2, vec![format!("cannot read {file}: {e}")]) }
            let spec = serde_json::from_str(&t).unwrap_or_else(|e| no(1, vec![format!("the spec is not valid: {e}; see `gen3d params run`")]));
            let mut m = gen_run::make(&spec).unwrap_or_else(|e| no(1, e));
            for o in out.split(',') {
                let b = if o.ends_with(".glb") { shape::glb(&m.parts, &m.ports) } else if o.ends_with(".stl") { shape::stl(&m.parts) } else { no(2, vec![format!("{o}: only .glb and .stl")]) };
                if let Err(e) = std::fs::write(o, b) { no(2, vec![format!("cannot write {o}: {e}")]) }
            }
            m.report["files"] = json!(out.split(',').collect::<Vec<_>>());
            stop(0, m.report)
        }
        _ => no(2, vec!["use: gen3d list | gen3d params run | gen3d make run spec.json --out part.glb,part.stl".into()]),
    }
}
