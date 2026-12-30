// The reference recipes must build, even if a randomized sweep permits a refusal.
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn check(spec: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_gen3d"))
        .args([
            "check",
            "rock_cluster",
            "-",
            "--quality",
            "game",
            "--art-style",
            "styled",
            "--proof",
            "--strict",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(spec.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.success(), report["ok"] == true, "{report}");
    report
}

#[test]
fn reference_ribs_have_closed_distinct_crowns() {
    for (seed, triangles) in [(23, 866), (42, 932), (71, 868)] {
        let report = check(json!({"style":"basalt_rib","size":[4000,3000,5000],"seed":seed}));
        assert_eq!(report["proof"]["ok_strict"], true, "{report}");
        assert_eq!(report["open_parts"], 0);
        assert_eq!(report["triangles"], triangles);
    }
    assert_eq!(check(json!({"style":"basalt_rib"}))["triangles"], 866);
}

#[test]
fn refuse_invalid_rib_recipes() {
    for (field, value) in [
        ("size", json!([1200, 1200])),
        ("size", json!([1200, 1200, 1799])),
        ("size", json!([6001, 3000, 5000])),
        ("seed", json!(0)),
        ("seed", json!(3.5)),
        ("seed", json!(1000)),
        ("count", json!(2)),
    ] {
        let report = check(json!({"style":"basalt_rib",(field):value}));
        assert_eq!(report["ok"], false, "{report}");
        assert!(report["errors"].to_string().contains(field), "{report}");
    }
}
