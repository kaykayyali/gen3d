//! Every script generator's own example is made by the program, also the ones that call other generators (the unit test in
//! gen-script has no program around it and cannot make those).
use serde_json::Value;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn gen3d(args: &[&str], stdin: &str) -> Value {
    let mut c = Command::new(env!("CARGO_BIN_EXE_gen3d")).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let r = c.wait_with_output().unwrap();
    serde_json::from_slice(&r.stdout).unwrap_or_else(|_| panic!("{args:?}: no report: {}", String::from_utf8_lossy(&r.stderr)))
}

#[test]
fn every_script_s_example_is_made_by_the_program() {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
    let mut names: Vec<String> = std::fs::read_dir(scripts).unwrap().filter_map(|e| e.ok()?.file_name().into_string().ok()).filter_map(|f| f.strip_suffix(".rhai").map(String::from)).filter(|n| !n.starts_with('_')).collect();
    names.sort();
    assert!(names.len() >= 6, "{names:?}");
    let out = std::env::temp_dir().join(format!("gen3d_examples_{}.glb", std::process::id()));
    let mut bad = vec![];
    for n in &names {
        let h = gen3d(&["params", n], "");
        if h["example"].is_null() { bad.push(format!("{n}: no example in its help")); continue; }
        let v = gen3d(&["make", n, "-", "--out", out.to_str().unwrap()], &h["example"].to_string());
        if v["ok"] != true { bad.push(format!("{n}: {}", v["errors"])); }
        else if v["not_merged"].as_array().is_some_and(|a| !a.is_empty()) { bad.push(format!("{n}: should be one skin, but these stay apart: {}", v["not_merged"])); }
    }
    let _ = std::fs::remove_file(&out);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
