//! D-15 single-current-standard enforcement tests.
//! Verifies zero version forks, explicit roles & help() contracts, 3-mode capability parity
//! (`realistic`/hero, `styled`/draft+atlas, `cartoony`/game+atlas+godot+collision),
//! live sub-assembly detail scaling & mountability, and pack manifest sync.
use serde_json::{json, Value};
use std::process::Command;

fn repo_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run_audit(extra_args: &[&str], env_scripts: Option<&std::path::Path>) -> (i32, Value) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_gen3d"));
    cmd.current_dir(repo_root()).arg("audit").args(extra_args);
    if let Some(dir) = env_scripts {
        cmd.env("GEN3D_SCRIPTS", dir);
    }
    let out = cmd.output().unwrap();
    let code = out.status.code().unwrap_or(-1);
    let v: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|_| panic!("gen3d audit exit {code}: {}", String::from_utf8_lossy(&out.stderr)));
    (code, v)
}

#[test]
fn every_generator_meets_single_current_standard() {
    let (code, rep) = run_audit(&[], None);
    assert_eq!(code, 0, "gen3d audit failed:\n{}", serde_json::to_string_pretty(&rep["failures"]).unwrap());
    assert_eq!(rep["ok"], json!(true));
    assert_eq!(rep["failure_count"], json!(0));
    assert!(rep["generators_checked"].as_u64().unwrap() >= 80, "expected >=80 generators, got {}", rep["generators_checked"]);
    assert!(rep["targets_built_3mode"].as_u64().unwrap() >= 80, "expected >=80 3-mode builds, got {}", rep["targets_built_3mode"]);
    assert!(rep["packs_checked"].as_u64().unwrap() >= 1, "expected >=1 pack checked, got {}", rep["packs_checked"]);
}

#[test]
fn versioned_and_undocumented_generators_are_rejected() {
    let dir = std::env::temp_dir().join(format!("gen3d_audit_neg_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // 1. Forbidden versioned fork name
    std::fs::write(
        dir.join("widget_v2.rhai"),
        r#"fn help() { #{ role: "archetype", makes: "a duplicate version", units: "mm", fields: #{}, example: #{} } }
fn make(s) { model() }"#,
    ).unwrap();

    // 2. Missing explicit role
    std::fs::write(
        dir.join("stale_widget.rhai"),
        r#"fn help() { #{ makes: "missing role", units: "mm", fields: #{}, example: #{} } }
fn make(s) { model() }"#,
    ).unwrap();

    let (code, rep) = run_audit(&["--quick"], Some(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code, 1, "expected gen3d audit --quick to reject bad scripts: {rep}");
    assert_eq!(rep["ok"], json!(false));
    let joined = rep["failures"].to_string();
    assert!(joined.contains("widget_v2"), "expected widget_v2 rejection: {joined}");
    assert!(joined.contains("stale_widget"), "expected stale_widget missing-role rejection: {joined}");
}

#[test]
fn all_packs_stay_in_sync_with_generators() {
    let pack_dir = repo_root().join("packs");
    let mut packs: Vec<_> = std::fs::read_dir(&pack_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()).is_some_and(|x| x == "yaml" || x == "yml"))
        .collect();
    packs.sort();
    assert!(packs.len() >= 4, "expected >=4 curated packs in packs/, found {}", packs.len());
    for pack in packs {
        let rel = format!("packs/{}", pack.file_name().unwrap().to_string_lossy());
        let out = Command::new(env!("CARGO_BIN_EXE_gen3d"))
            .current_dir(repo_root())
            .args(["pack", "check", &rel])
            .output()
            .unwrap();
        let v: Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|_| panic!("pack check {rel} failed: {}", String::from_utf8_lossy(&out.stderr)));
        assert_eq!(out.status.code(), Some(0), "{rel}: {v}");
        assert_eq!(v["ok"], json!(true), "{rel}: {v}");
    }
}
