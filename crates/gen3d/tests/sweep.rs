//! Random specs of ordinary sizes through every generator, by the program itself. A generator either makes a sound mesh or
//! says what about the spec cannot work; a mesh fault, or a part left out of the one skin it belongs to, is always ours. Another run of dice: SWEEP_SEED=2; more: SWEEP_N=500.
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> f64 { self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15); let mut z = self.0; z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB); ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 }
    fn f(&mut self, a: f64, b: f64) -> f64 { ((a + (b - a) * self.next()) * 10.0).round() / 10.0 }
    fn n(&mut self, a: u32, b: u32) -> u32 { a + (self.next() * (b - a + 1) as f64) as u32 }
    fn of<T: Copy>(&mut self, x: &[T]) -> T { x[(self.next() * x.len() as f64) as usize] }
}
fn num(name: &str, default: u64) -> u64 { std::env::var(name).ok().and_then(|x| x.parse().ok()).unwrap_or(default) }

/// Made, or refused with a reason; an error is a mesh fault.
fn try_one(gen: &str, spec: &Value) -> Result<bool, String> {
    let out = std::env::temp_dir().join(format!("gen3d_sweep_{}_{:?}.glb", std::process::id(), std::thread::current().id()));
    let mut c = Command::new(env!("CARGO_BIN_EXE_gen3d")).args(["make", gen, "-", "--out"]).arg(&out).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(spec.to_string().as_bytes()).unwrap();
    let r = c.wait_with_output().unwrap();
    let _ = std::fs::remove_file(&out);
    let v: Value = serde_json::from_slice(&r.stdout).map_err(|_| format!("{gen} {spec}: no report: {}", String::from_utf8_lossy(&r.stderr)))?;
    if v["ok"] == true { if v["not_merged"].as_array().is_some_and(|a| !a.is_empty()) { return Err(format!("{gen} {spec}: should be one skin, but these stay apart: {}", v["not_merged"])); } return Ok(true); }
    let why = v["errors"].to_string();
    if ["without area", "without UV area", "not closed", "inside out", "boolean", "generator fault", "not valid", "nothing is left"].iter().any(|w| why.contains(w)) || why.len() < 5 { return Err(format!("{gen} {spec}: {why}")); }
    Ok(false)
}
fn sweep(gen: &'static str, spec: fn(&mut Dice) -> Value) {
    let (n, seed) = (num("SWEEP_N", 200), num("SWEEP_SEED", 1));
    let lanes = 4;
    let (mut made, mut bad) = (0, vec![]);
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..lanes).map(|l| s.spawn(move || {
            let mut d = Dice(seed.wrapping_mul(1_000_003).wrapping_add(l * 7919));
            (0..n / lanes).map(|_| try_one(gen, &spec(&mut d))).collect::<Vec<_>>()
        })).collect();
        for h in hs { for r in h.join().unwrap() { match r { Ok(m) => made += m as u64, Err(e) => bad.push(e) } } }
    });
    println!("{gen}: {made} of {n} made, {} refused, {} faults", n - made - bad.len() as u64, bad.len());
    assert!(bad.is_empty(), "{gen}: {} of {n} have faults\n{}", bad.len(), bad.iter().take(5).cloned().collect::<Vec<_>>().join("\n"));
    assert!(made * 2 > n, "{gen}: only {made} of {n} made; these are ordinary sizes");
}
macro_rules! swept { ($($t:ident $gen:literal $f:expr;)*) => { $(#[test] fn $t() { sweep($gen, $f); })* } }

swept! {
    hinged_panel "hinged_panel" |d| { let (w, h) = (d.f(80.0, 1000.0), d.f(80.0, 2200.0)); let s = w.min(h); json!({"size": [w, h], "thickness": d.f((0.02 * s).max(4.0), 0.15 * s), "face": d.of(&["panel", "planks", "flat"]), "hinge": d.of(&["left", "right", "top", "bottom"]), "handle": d.of(&["pull", "knob", "none"]), "knuckles": d.n(2, 7), "open": d.f(0.0, 170.0)}) };
    bulb_row "bulb_row" |d| { let p = d.of(&["line", "arc", "border"]); let size = match p { "line" => json!([d.f(150.0, 1500.0)]), "arc" => json!([d.f(100.0, 600.0), d.f(30.0, 360.0)]), _ => json!([d.f(150.0, 900.0), d.f(150.0, 900.0)]) }; json!({"path": p, "size": size, "count": d.n(3, 24), "bulb": d.f(4.0, 15.0)}) };
    chain_loop "chain_loop" |d| { let (a, b) = (d.f(25.0, 120.0), d.f(25.0, 120.0)); let k = d.f(1.3, 4.0); json!({"wheels": [{"at": [0, 0, 0], "radius": a}, {"at": [0, (a + b) * k, d.f(-60.0, 60.0)], "radius": b}], "style": d.of(&["chain", "belt"]), "width": d.f(5.0, 30.0)}) };
    lever "lever" |d| { let l = d.f(40.0, 1000.0); json!({"length": l, "radius": d.f((l / 50.0).max(3.0), l / 8.0), "arm": d.of(&["round", "flat"]), "axis": d.of(&["x", "y", "z"]), "angle": d.f(-180.0, 180.0), "grip": d.of(&["ball", "bar", "pedal", "knob", "plate", "none"]), "pair": d.of(&[true, false])}) };
    spoked_wheel "spoked_wheel" |d| { let r = d.f(60.0, 800.0); json!({"radius": r, "width": r * d.f(0.1, 0.3), "spokes": d.of(&[12, 16, 20, 24, 28, 32, 36]), "axis": d.of(&["x", "y", "z"]), "tyre": d.of(&[0.0, 0.08 * r])}) };
    tube_frame "tube_frame" |d| {
        // four raked legs, a ring of rails at the top, and stretchers part of the way up that butt into the legs
        let (x, y, z, k, q) = (d.f(50.0, 300.0), d.f(50.0, 300.0), d.f(200.0, 1200.0), 0.75 + 0.25 * d.next(), 0.25 + 0.45 * d.next());
        let mut nodes = json!({}); let mut tubes = vec![]; let o = [("fl", -1.0, -1.0), ("fr", 1.0, -1.0), ("br", 1.0, 1.0), ("bl", -1.0, 1.0)];
        for (n, i, j) in o { let m = 1.0 - (1.0 - k) * q;
            // as a person writes them, so a tube through a node is not quite straight
            let r = |v: f64| (v * 100.0).round() / 100.0;
            nodes[n] = json!([i * x.round(), j * y.round(), 0]); nodes[format!("t{n}")] = json!([(i * x * k).round(), (j * y * k).round(), z.round()]); nodes[format!("m{n}")] = json!([r(i * x * m), r(j * y * m), r(z * q)]);
            tubes.push(json!([n, format!("m{n}")])); tubes.push(json!([format!("m{n}"), format!("t{n}")])); }
        for i in 0..4 { tubes.push(json!([format!("t{}", o[i].0), format!("t{}", o[(i + 1) % 4].0)])); }
        for &i in d.of(&[&[0usize, 2][..], &[1, 3], &[0, 1, 2, 3]]) { tubes.push(json!([format!("m{}", o[i].0), format!("m{}", o[(i + 1) % 4].0)])); }
        json!({"nodes": nodes, "tubes": tubes, "radius": d.f(6.0, 20.0), "feet": ["fl", "fr", "br", "bl"]}) };
    body "body" |d| { let s = [d.f(60.0, 1200.0), d.f(60.0, 1200.0), d.f(60.0, 1200.0)]; json!({"size": s, "round": d.next() * 0.5 * s[0].min(s[1]), "taper": d.f(0.6, 1.2)}) };
    case "case" |d| { let s = [d.f(100.0, 800.0), d.f(100.0, 800.0), d.f(100.0, 800.0)]; let m = s[0].min(s[1]); json!({"size": s, "lid": s[2] * (0.2 + 0.3 * d.next()), "wall": m * (0.03 + 0.05 * d.next()), "open": d.f(0.0, 130.0), "corner": s[2].min(m) * (0.05 + 0.07 * d.next())}) };
    plate "plate" |d| { let (w, h) = (d.f(30.0, 1000.0), d.f(30.0, 1000.0)); let mut s = json!({"size": [w, h], "thickness": 1.0 + 0.1 * w.min(h) * d.next(), "corner": 0.45 * w.min(h) * d.next()}); if d.next() < 0.3 { s["bars"] = json!(d.n(2, 10)); } s };
    turned "turned" |d| { let (r, h) = (d.f(10.0, 400.0), d.f(5.0, 600.0)); let q = r * (0.2 + 0.6 * d.next()); let mut s = json!({"outline": [[0, 0], [r, 0], [r, 0.6 * h], [q, 0.7 * h], [q, h], [0, h]]}); if d.next() < 0.5 { s["teeth"] = json!(d.n(8, 60)); s["teeth_from"] = json!(0.9 * r); s["depth"] = json!(r * (0.02 + 0.06 * d.next())); } s };
    lamp "lamp" |d| { let head = d.of(&["can", "bell", "box", "dome", "panel", "ring"]); let a = d.f(30.0, 400.0); let size = if head == "box" || head == "panel" { json!([a, a * (0.4 + 0.6 * d.next())]) } else { json!(a) }; let mount = d.of(&["fixed", "hinge", "gimbal", "arm"]); let mut s = json!({"head": head, "mount": mount, "size": size}); if mount != "fixed" { s["tilt"] = json!(d.f(-25.0, 25.0)); } s };
    run "run" |d| { let l = d.f(300.0, 2000.0); let r = d.f(2.0, 15.0); let kind = d.of(&["pipe", "hose", "cable", "wire", "rope", "string", "neon"]); let p = if kind == "pipe" || kind == "neon" { json!([[0, 0, 0], [l, 0, 0], [l, l, 0], [l, l, l]]) } else { json!([[0, 0, 1000], [l, 0, d.f(900.0, 1100.0)], [2.0 * l, 0, 1000]]) }; json!({"kind": kind, "radius": r, "points": p}) };
    library "scene" |d| { let gen = d.of(&["keyboard", "rotors", "gauges", "battery", "display", "controls", "cooler", "core", "hatch", "sockets", "handle", "board", "lens"]); let w = d.f(40.0, 900.0); json!({"items": [{"name": "it", "gen": gen, "spec": {"size": [w, w * (0.4 + 1.2 * d.next())], "seed": d.n(1, 99)}}]}) };
    cuts "scene" |d| {
        let s = [d.f(200.0, 900.0), d.f(200.0, 900.0), d.f(200.0, 900.0)];
        let mut items = vec![json!({"name": "b", "gen": "body", "spec": {"size": s, "round": 0.3 * s[0].min(s[1]) * d.next(), "taper": d.f(0.8, 1.0)}})];
        for f in ["front", "back", "left", "right"] { let shape = d.of(&["recess", "hole", "vent", "groove"]); items.push(json!({"name": format!("c_{f}"), "gen": "cut", "spec": {"shape": shape}, "to": format!("b.{f}:2,2"), "fill": 0.3 + 0.5 * d.next()})); }
        json!({"items": items}) };
}
