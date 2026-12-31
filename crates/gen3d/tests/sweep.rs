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

fn child_sem() -> &'static (std::sync::Mutex<usize>, std::sync::Condvar) {
    static SEM: std::sync::OnceLock<(std::sync::Mutex<usize>, std::sync::Condvar)> = std::sync::OnceLock::new();
    SEM.get_or_init(|| {
        let cap = std::thread::available_parallelism()
            .map(|p| p.get())
            .unwrap_or(4)
            .clamp(4, 24);
        (std::sync::Mutex::new(cap), std::sync::Condvar::new())
    })
}

struct ChildPermit;
impl Drop for ChildPermit {
    fn drop(&mut self) {
        let (lock, cv) = child_sem();
        let mut avail = lock.lock().unwrap_or_else(|e| e.into_inner());
        *avail += 1;
        cv.notify_one();
    }
}

fn acquire_child_permit() -> ChildPermit {
    let (lock, cv) = child_sem();
    let mut avail = lock.lock().unwrap_or_else(|e| e.into_inner());
    while *avail == 0 {
        avail = cv.wait(avail).unwrap_or_else(|e| e.into_inner());
    }
    *avail -= 1;
    ChildPermit
}

/// Made, or refused with a reason; an error is a mesh fault.
fn try_one(gen: &str, spec: &Value) -> Result<bool, String> {
    let _permit = acquire_child_permit();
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
    let lanes = std::thread::available_parallelism()
        .map(|p| p.get() as u64)
        .unwrap_or(4)
        .min(12)
        .min(n.max(1));
    let (mut made, mut bad) = (0, vec![]);
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..lanes).map(|l| s.spawn(move || {
            let mut d = Dice(seed.wrapping_mul(1_000_003).wrapping_add(l * 7919));
            let count = n / lanes + u64::from(l < (n % lanes));
            (0..count).map(|_| try_one(gen, &spec(&mut d))).collect::<Vec<_>>()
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

// The industrial works family: parts of machines, the machines made of them, service runs, and a room put together from a plan.
swept! {
    poured_floor "poured_floor" |d| { let (l, w) = (d.f(2400.0, 14000.0), d.f(2400.0, 12000.0)); let t = d.f(150.0, 300.0); let a = d.f(-0.4, 0.1) * l;
        let bridges = if d.n(0, 1) == 1 { json!([[d.of(&["front", "back"]), a.round(), (a + d.f(700.0, 1600.0)).round()]]) } else { json!([]) };
        json!({"size": [l, w], "bay": d.f(2000.0, 3000.0), "skirt": d.of(&[0.0, 200.0, 400.0]), "thick": t, "joint": d.f(6.0, 25.0), "bevel": d.of(&[0.0, 4.0, 8.0]), "gutter": if d.n(0, 3) == 0 { json!(false) } else { json!({"from": d.f(80.0, 300.0), "width": d.f(150.0, 300.0), "depth": d.f(80.0, t - 40.0), "ledge": d.f(15.0, 35.0), "rebate": d.f(20.0, 40.0)}) }, "bridges": bridges}) };
    foundation_block "foundation_block" |d| { let pit = json!([0, 0, d.f(100.0, 300.0), d.f(100.0, 350.0), d.f(50.0, 140.0)]); json!({"size": [d.f(600.0, 3000.0), d.f(400.0, 1400.0), d.f(150.0, 600.0)], "pits": if d.n(0, 1) == 1 { json!([pit]) } else { json!([]) }}) };
    spring_mount "spring_mount" |d| json!({"height": d.f(70.0, 200.0), "radius": d.f(25.0, 60.0), "turns": d.n(3, 6), "carries": d.f(40.0, 140.0)});
    bed_frame "bed_frame" |d| json!({"length": d.f(1200.0, 3200.0), "gauge": d.f(400.0, 800.0), "plates": [[0, d.f(200.0, 900.0)]], "mounts": if d.n(1, 2) == 1 { json!([-500]) } else { json!([-500, 500]) }});
    crankcase "crankcase" |d| json!({"length": d.f(500.0, 1400.0), "depth": d.f(400.0, 600.0), "height": d.f(380.0, 520.0), "cylinders": if d.n(0, 1) == 0 { json!([0]) } else { json!([-215, 215]) }});
    engine_cylinder "engine_cylinder" |d| json!({"radius": d.f(110.0, 190.0), "height": d.f(320.0, 560.0), "head": d.f(90.0, 140.0)});
    camshaft_housing "camshaft_housing" |d| json!({"length": d.f(400.0, 1300.0), "depth": d.f(90.0, 140.0), "height": d.f(100.0, 160.0)});
    flyball_governor "flyball_governor" |d| json!({"height": d.f(180.0, 360.0), "reach": d.f(55.0, 100.0), "ball": d.f(20.0, 38.0)});
    lubricator "lubricator" |d| json!({"feeds": d.n(1, 6)});
    silencer "silencer" |d| json!({"radius": d.f(110.0, 180.0), "length": d.f(380.0, 900.0), "inlet": d.f(40.0, 60.0), "outlet": d.f(60.0, 100.0)});
    day_tank "day_tank" |d| json!({"radius": d.f(80.0, 160.0), "length": d.f(300.0, 600.0), "height": d.f(700.0, 1500.0), "paint": d.of(&["bone", "oxblood", "steel"])});
    flywheel "flywheel" |d| json!({"radius": d.f(350.0, 900.0), "width": d.f(110.0, 220.0), "arms": d.of(&[4, 6, 8]), "hub": d.f(90.0, 130.0)});
    pedestal_bearing "pedestal_bearing" |d| json!({"axis": d.f(200.0, 420.0), "shell": d.f(70.0, 100.0), "length": d.f(120.0, 200.0)});
    shaft_coupling "shaft_coupling" |d| json!({"radius": d.f(90.0, 200.0), "bolts": d.of(&[4, 6, 8])});
    // a dynamo is at least 1.2 times as long as its radius: shorter it is a disc, which no maker built (the generator still makes one, with shorter end bells)
    dynamo "dynamo" |d| { let r = d.f(100.0, 320.0); json!({"radius": r, "length": d.f((1.2 * r).max(240.0), 700.0), "terminal": d.of(&["back", "top"]), "gland": d.of(&["x", "-x", "up"])}) };
    hand_winch "hand_winch" |d| json!({"width": d.f(300.0, 700.0), "drum": d.f(70.0, 120.0), "wraps": d.n(3, 12)});
    drip_tray "drip_tray" |d| json!({"size": [d.f(250.0, 900.0), d.f(250.0, 700.0)], "rim": d.f(25.0, 70.0)});
    valve_chest "valve_chest" |d| json!({"size": [d.f(160.0, 300.0), d.f(150.0, 260.0), d.f(250.0, 520.0)], "covers": d.n(1, 3)});
    air_vessel "air_vessel" |d| json!({"radius": d.f(60.0, 120.0), "height": d.f(500.0, 1300.0), "gauge": d.of(&[true, false])});
    plunger_drive "plunger_drive" |d| json!({"radius": d.f(70.0, 120.0), "height": d.f(380.0, 650.0), "frame": d.f(260.0, 420.0), "pulley": d.f(120.0, 200.0), "pulley_side": d.of(&[1, -1])});
    fan_ring "fan_ring" |d| json!({"radius": d.f(200.0, 500.0), "depth": d.f(320.0, 600.0), "blades": d.n(4, 8), "guard": d.of(&[true, false])});
    riveted_tank "riveted_tank" |d| { let all = [json!(["hot", 1150, d.of(&[1, -1]), d.of(&[25, 40, 50])]), json!(["cold", 700, 1, 40])]; let k = d.n(0, 2) as usize; json!({"radius": d.f(250.0, 600.0), "height": d.f(1400.0, 2600.0), "legs": d.f(200.0, 450.0), "seams": d.n(2, 4), "nozzles": all[..k]}) };
    knife_switch "knife_switch" |d| json!({"open": d.f(0.0, 80.0), "length": d.f(100.0, 180.0)});
    panel_meter "panel_meter" |d| json!({"radius": d.f(40.0, 100.0)});
    cartridge_fuse "cartridge_fuse" |d| json!({"length": d.f(50.0, 110.0), "radius": d.f(9.0, 16.0)});
    oil_engine_set "oil_engine_set" |d| json!({"box": [d.f(2400.0, 3000.0), d.f(1300.0, 1600.0), d.f(2000.0, 2400.0)], "cylinders": d.of(&[2, 2, 3]), "flywheel": d.f(560.0, 660.0)});
    borehole_pump "borehole_pump" |d| json!({"box": [d.f(760.0, 1000.0), d.f(600.0, 800.0), d.f(1700.0, 2000.0)], "suction": [d.of(&[-200, 200]), d.f(-60.0, 0.0)], "delivery": [d.f(-40.0, 40.0), d.f(-250.0, -200.0)], "dn": d.of(&[50, 80, 100])});
    extract_fan "extract_fan" |d| json!({"box": [d.f(760.0, 1100.0), d.f(600.0, 900.0), d.f(1450.0, 2000.0)], "plinth": d.f(250.0, 450.0)});
    slate_switchboard "slate_switchboard" |d| json!({"box": [d.f(550.0, 1300.0), 120, d.f(850.0, 1200.0)], "meters": d.n(1, 4), "switches": d.n(2, 6), "open": [d.n(1, 4)], "top": [[0, -20]], "feed": [d.f(-200.0, 200.0), 20]});
    gate_valve "gate_valve" |d| json!({"size": d.f(30.0, 220.0), "paint": d.of(&["oxblood", "steel", "brass"])});
    service_run "service_run" |d| match d.n(0, 3) {
        0 => json!({"kind": "pipe", "size": d.f(30.0, 160.0), "points": [[0, 0, 0], [0, 0, d.f(900.0, 1500.0)], [d.f(1200.0, 3000.0), 0, 1500]], "start": d.of(&["plain", "flange", "cap"]), "end": d.of(&["plain", "flange", "cap"]), "ceiling": 2600}),
        1 => json!({"kind": "duct", "size": d.f(200.0, 500.0), "points": [[0, 0, 2400], [d.f(2000.0, 4000.0), 0, 2400]], "start": "cone", "cone": [d.f(150.0, 200.0), 250], "end": "collar"}),
        2 => { let all = [json!([0, 0, 1000]), json!([0, 0, 2600]), json!([0, d.f(600.0, 2000.0), 2600])]; let k = d.n(2, 3) as usize; json!({"kind": "tray", "size": [d.f(100.0, 300.0), d.f(40.0, 80.0)], "points": all[..k], "cables": d.n(1, 5)}) }
        _ => json!({"kind": "conduit", "size": d.f(16.0, 50.0), "points": [[0, 0, 0], [0, 0, 1200], [d.f(500.0, 1500.0), 0, 1200]]}) };
    grease_can "grease_can" |d| json!({"radius": d.f(40.0, 110.0), "height": d.f(90.0, 260.0)});
    rag "rag" |d| json!({"size": d.f(150.0, 400.0), "hang": d.of(&[true, false]), "seed": d.n(1, 9)});
    tool_board "tool_board" |d| json!({"size": [d.f(600.0, 1200.0), d.f(450.0, 800.0)], "spanners": d.n(1, 4), "rag": d.of(&[true, false])});
    floor_duct_cover "floor_duct_cover" |d| json!({"length": d.f(500.0, 3000.0), "width": d.f(120.0, 300.0)});
    hydrant "hydrant" |d| json!({"pipe": d.f(50.0, 160.0)});
    hose_box "hose_box" |d| json!({"size": [d.f(220.0, 500.0), d.f(110.0, 300.0), d.f(350.0, 900.0)]});
    column_radiator "column_radiator" |d| json!({"length": d.f(200.0, 1400.0), "height": d.f(450.0, 1100.0), "depth": d.f(100.0, 260.0)});
    valve_tag "valve_tag" |d| json!({"size": [d.f(40.0, 120.0), d.f(25.0, 80.0)], "pipe": d.f(20.0, 80.0), "drop": d.f(60.0, 140.0)});
    niche_frame "niche_frame" |d| json!({"size": [d.f(400.0, 2400.0), d.f(350.0, 1200.0)], "depth": d.f(100.0, 300.0)});
    lane_frame "lane_frame" |d| json!({"span": d.f(800.0, 2400.0), "height": d.f(2200.0, 3600.0), "width": d.f(80.0, 160.0), "depth": d.f(60.0, 120.0)});
    works_room "works_room" |d| { let all = [json!([900, 0, 0]), json!([900, 0, d.f(800.0, 1600.0)])]; json!({"machines": [{"name": "w", "gen": "hand_winch", "spec": {}, "at": [0, 0, 0], "turn": d.f(0.0, 360.0)}], "runs": [{"name": "p", "kind": "pipe", "size": 60, "points": all}]}) };
    // every part once, side by side: it takes no dice, so each of its runs is the same one
    works_catalogue "works_catalogue" |_| json!({});
    // bunker & crew-wing fittings (added to close the public-script sweep gap)
    caged_lamp "caged_lamp" |d| json!({"box": [d.f(650.0, 2000.0), d.f(190.0, 460.0), d.f(120.0, 1200.0)], "lit": d.of(&[true, false]), "paint": d.of(&["iron", "steel", "oxblood"])});
    casemate_door "casemate_door" |d| json!({"box": [d.f(720.0, 1250.0), d.f(120.0, 500.0), d.f(1920.0, 2350.0)], "open": d.f(0.0, 100.0), "hand": d.of(&["left", "right"]), "paint": d.of(&["oxblood", "steel", "bone"])});
    cone_extinguisher "cone_extinguisher" |d| json!({"box": [d.f(290.0, 650.0), d.f(220.0, 380.0), d.f(920.0, 1450.0)], "paint": d.of(&["oxblood", "bone"]), "sign": d.of(&[true, false])});
    locker_row "locker_row" |d| json!({"box": [d.f(340.0, 2200.0), d.f(430.0, 620.0), d.f(1820.0, 2250.0)], "first": d.n(1, 80), "paint": d.of(&["steel", "oxblood", "bone"]), "seed": d.n(1, 50)});
    oil_drums "oil_drums" |d| json!({"box": [d.f(740.0, 2500.0), d.f(740.0, 1400.0), d.f(1120.0, 1700.0)], "seed": d.n(1, 50)});
    pump_set "pump_set" |d| json!({"box": [d.f(1020.0, 1750.0), d.f(560.0, 960.0), d.f(820.0, 1450.0)], "plinth": d.f(60.0, 180.0), "paint": d.of(&["oxblood", "steel"])});
    store_shelf "store_shelf" |d| json!({"box": [d.f(820.0, 1950.0), d.f(360.0, 680.0), d.f(1620.0, 2450.0)], "seed": d.n(1, 50), "load": d.of(&[true, false])});
    work_bench "work_bench" |d| json!({"box": [d.f(1020.0, 2100.0), d.f(620.0, 920.0), d.f(1520.0, 2100.0)], "board": d.of(&[true, false])});
    // modular workshop / industrial street frontage (4000 x 3600 x 250 mm bay kit)
    workshop_wall_bay "workshop_wall_bay" |d| json!({"box": [d.f(2200.0, 5200.0), d.f(180.0, 360.0), d.f(2900.0, 4400.0)], "layout": d.of(&["clerestory", "shutter", "door_window", "solid"]), "cladding": d.of(&["galv", "steel", "oxblood"]), "dado_height": d.of(&[0.0, 750.0, 900.0, 1100.0]), "conduit": d.of(&[true, false])});
    factory_window "factory_window" |d| json!({"box": [d.f(750.0, 3400.0), d.f(140.0, 360.0), d.f(600.0, 2200.0)], "cols": d.of(&[0, 2, 4, 6]), "rows": d.of(&[0, 1, 2, 3]), "open": d.f(0.0, 42.0), "frame": d.of(&["steel", "iron", "oxblood"])});
    roller_shutter "roller_shutter" |d| json!({"box": [d.f(1500.0, 3800.0), d.f(150.0, 360.0), d.f(2000.0, 3400.0)], "open": d.f(0.0, 0.80), "curtain": d.of(&["galv", "steel", "bone"]), "hoist": d.of(&["switch", "chain", "none"])});
    street_awning "street_awning" |d| json!({"width": d.f(1200.0, 4800.0), "depth": d.f(650.0, 1800.0), "pitch": d.f(6.0, 22.0), "support": d.of(&["brackets", "tie_rods"]), "roof": d.of(&["galv", "oxblood", "steel"])});
    rain_downspout "rain_downspout" |d| json!({"height": d.f(1600.0, 5000.0), "radius": d.f(34.0, 72.0), "offset": d.f(80.0, 320.0), "section": d.of(&["round", "square"]), "shoe": d.of(&["kickout", "drain"]), "paint": d.of(&["galv", "steel", "copper"])});
    // Wave A1 warehouse roofs & rooftop equipment (4000 x 4000 mm bay grid)
    warehouse_roof_bay "warehouse_roof_bay" |d| json!({"box": [d.f(2200.0, 5400.0), d.f(2200.0, 5400.0), d.f(160.0, 280.0)], "mode": d.of(&["flat", "shed", "gable"]), "pitch": d.f(6.0, 22.0), "parapet_h": d.f(320.0, 1050.0), "parapets": d.of(&["front", "sides", "back", "all", "none"]), "opening": d.of(&["none", "skylight", "hatch"])});
    roof_skylight_hatch "roof_skylight_hatch" |d| json!({"kind": d.of(&["skylight", "hatch"]), "size": [d.f(700.0, 2400.0), d.f(700.0, 1800.0)], "curb_h": d.f(170.0, 420.0), "open": d.f(0.0, 90.0), "cols": d.of(&[0, 1, 2, 4])});
    rooftop_ac_unit "rooftop_ac_unit" |d| json!({"box": [d.f(800.0, 2000.0), d.f(650.0, 1450.0), d.f(600.0, 1200.0)], "fans": d.of(&[1, 2]), "angle": d.f(0.0, 360.0), "paint": d.of(&["galv", "bone", "steel"])});
    rooftop_water_tank "rooftop_water_tank" |d| json!({"diameter": d.f(2300.0, 4000.0), "barrel_h": d.f(2300.0, 3800.0), "leg_h": d.f(1900.0, 4400.0), "hoops": d.n(5, 10), "ladder": d.of(&[true, false])});
    eaves_gutter "eaves_gutter" |d| json!({"length": d.f(1200.0, 5600.0), "width": d.f(110.0, 220.0), "depth": d.f(100.0, 180.0), "section": d.of(&["box", "half_round"]), "outlet": d.of(&["left", "center", "right", "none"]), "closed_ends": d.of(&[true, false])});
    // Wave 0 reusable sub-assemblies (D-14, D-10, D-11)
    louver_bank "louver_bank" |d| json!({"size": [d.f(320.0, 2200.0), d.f(220.0, 1400.0)], "depth": d.f(22.0, 72.0), "slats": d.of(&[0, 4, 6, 9, 12]), "angle": d.f(18.0, 50.0), "framed": d.of(&[true, false]), "paint": d.of(&["steel", "galv", "oxblood"]), "trim": d.of(&["iron", "steel"])});
    axial_fan "axial_fan" |d| json!({"radius": d.f(110.0, 500.0), "shroud_h": d.f(40.0, 130.0), "blades": d.n(3, 8), "angle": d.f(0.0, 360.0), "guard": d.of(&[true, false]), "hub_drop": d.of(&[0.0, 40.0, 95.0]), "paint": d.of(&["steel", "galv", "oxblood"]), "trim": d.of(&["iron", "steel"])});
    ladder_section "ladder_section" |d| json!({"height": d.f(1000.0, 7200.0), "width": d.f(360.0, 600.0), "standoff": d.f(100.0, 260.0), "rung_pitch": d.f(250.0, 330.0), "cage": d.of(&[true, false]), "paint": d.of(&["steel", "galv", "oxblood"])});
    strap_hinge "strap_hinge" |d| { let kr = d.f(10.0, 22.0); json!({"leaf_len": d.f(90.0, 420.0), "leaf_w": d.f(38.0, 96.0), "knuckle_r": kr, "knuckle_w": d.f(44.0, 116.0), "reach": d.f(28.0, 110.0), "drop": d.f(kr + 22.0, 86.0), "open": d.f(0.0, 115.0), "paint": d.of(&["steel", "iron", "oxblood"])}) };
    structural_column "structural_column" |d| json!({"height": d.f(700.0, 7200.0), "section": d.of(&["ibeam", "box", "round", "timber"]), "width": d.f(90.0, 420.0), "depth": d.f(90.0, 420.0), "baseplate": d.of(&[true, false]), "cap": d.of(&[true, false]), "bolts": d.of(&[true, false])});
    electrical_box "electrical_box" |d| json!({"size": [d.f(100.0, 460.0), d.f(120.0, 600.0), d.f(52.0, 200.0)], "style": d.of(&["junction", "disconnect", "switch"]), "glands": d.of(&["bottom", "top", "both", "none"]), "paint": d.of(&["iron", "steel", "galv"])});
    // Phase B1 civil & circulation sub-assemblies (D-14, D-15, D-10, D-11)
    stair_flight "stair_flight" |d| json!({"width": d.f(650.0, 2200.0), "steps": d.n(3, 18), "rise": d.f(155.0, 200.0), "run": d.f(230.0, 320.0), "material": d.of(&["steel", "concrete", "timber"]), "stringer": d.of(&["channel", "solid", "open"]), "landing_bot": d.of(&[true, false]), "landing_top": d.of(&[true, false])});
    railing_fence "railing_fence" |d| json!({"length": d.f(700.0, 3800.0), "height": d.f(850.0, 2400.0), "style": d.of(&["industrial_tube", "picket", "mesh_frame", "balcony", "barbed_security"]), "slope_deg": d.of(&[-32.0, -15.0, 0.0, 15.0, 32.0]), "toe_kick": d.of(&[true, false])});
    path_deck "path_deck" |d| json!({"mode": d.of(&["road_2lane", "rail_track", "conveyor_bed"]), "length": d.f(1500.0, 6000.0), "turn_deg": d.of(&[-60.0, -30.0, 0.0, 30.0, 60.0]), "curbs": d.of(&[true, false]), "markings": d.of(&[true, false])});
    pole_mast "pole_mast" |d| json!({"height": d.f(2600.0, 10000.0), "base_r": d.f(85.0, 200.0), "material": d.of(&["galv", "steel", "timber"]), "base": d.of(&["octagon", "round", "flanged"]), "arm": d.of(&["none", "cantilever", "double", "cross_arm"]), "access_hatch": d.of(&[true, false])});
    structural_post "structural_post" |d| { let mat = d.of(&["galv_steel", "painted_steel", "cast_iron", "concrete", "timber"]); let sec = if mat == "timber" { d.of(&["round", "octagonal", "hex", "square_chamfered"]) } else if mat == "concrete" { d.of(&["round", "octagonal", "hex", "square_chamfered", "fluted"]) } else { d.of(&["round", "octagonal", "hex", "square_chamfered", "fluted", "h_beam"]) }; let prof = if sec == "h_beam" { d.of(&["straight", "stepped"]) } else { d.of(&["tapered", "stepped", "straight"]) }; let base_k = if mat == "timber" { d.of(&["timber_shoe", "concrete_collar", "flanged_plate"]) } else if mat == "concrete" || mat == "cast_iron" { d.of(&["flanged_plate", "pedestal_plinth", "concrete_collar"]) } else { d.of(&["flanged_plate", "pedestal_plinth", "concrete_collar", "timber_shoe"]) }; let hh = if mat == "timber" { "none" } else { d.of(&["none", "recessed_oval", "recessed_rect"]) }; let br = d.f(75.0, 220.0); let h = d.f(1800.0, 9000.0); json!({"height": h, "base_r": br, "section": sec, "profile": prof, "base_kind": base_k, "material_kind": mat, "handhole": hh, "top_kind": d.of(&["tenon", "flange", "socket", "cap"])}) };
    fastened_plate "fastened_plate" |d| {
        let form = d.of(&["flat_plate", "clamp_collar", "gusset_bracket"]);
        let mat = d.of(&["galv_steel", "painted_steel", "cast_iron", "anodized_alu"]);
        match form {
            "clamp_collar" => {
                let cm = d.of(&["split_two_bolt", "u_bolt_saddle"]);
                let sec = if cm == "u_bolt_saddle" { d.of(&["round", "octagonal", "hex"]) } else { d.of(&["round", "octagonal", "hex", "square_chamfered"]) };
                let db = d.f(80.0, 280.0);
                let dt = (db - d.f(0.0, 12.0)).max(60.0);
                let h = d.f(70.0, 180.0);
                let pw = d.f((db * 0.65).max(90.0), (db * 1.15).min(360.0));
                let ph = d.f((h * 1.1).max(110.0), (h * 1.8).min(360.0));
                json!({"form": form, "clamp_mode": cm, "shaft_section": sec, "shaft_d_bot": db, "shaft_d_top": dt, "height": h, "thickness": d.f(8.0, 20.0), "pad_w": pw, "pad_h": ph, "fastener_m": d.of(&[8, 10, 12, 16]), "gasket": cm == "split_two_bolt" && d.of(&[true, false]), "material_kind": mat})
            }
            "gusset_bracket" => {
                let w = d.f(180.0, 420.0);
                let h = d.f(180.0, 420.0);
                let rk = d.of(&["shelf", "round_socket", "rect_socket"]);
                let rd = d.f(36.0, 90.0);
                let sd = d.f((rd + 40.0).max(110.0), 280.0);
                let fk = d.of(&["hex_bolt_washer", "socket_cap", "rivet_domed", "anchor_stud"]);
                let fm = d.of(&[8, 10, 12]);
                let cb = fk == "socket_cap" && d.of(&[true, false]);
                let t = if cb { d.f(fm as f64 + 4.0, 32.0) } else { d.f(10.0, 28.0) };
                json!({"form": form, "shape": d.of(&["rect_chamfered", "rect_rounded", "octagonal", "round"]), "width": w, "height": h, "thickness": t, "fastener_kind": fk, "fastener_m": fm, "pattern": d.of(&["corners", "perimeter"]), "cols": d.of(&[2, 3, 4]), "rows": d.of(&[2, 3, 4]), "counterbore": cb, "gasket": d.of(&[true, false]), "receiver_kind": rk, "receiver_d": rd, "shelf_d": sd, "shelf_t": d.f(8.0, 18.0), "gussets": d.of(&[2, 4]), "material_kind": mat})
            }
            _ => {
                let w = d.f(140.0, 400.0);
                let h = d.f(140.0, 400.0);
                let fk = d.of(&["hex_bolt_washer", "socket_cap", "rivet_domed", "anchor_stud"]);
                let fm = d.of(&[6, 8, 10, 12, 16]);
                let cb = fk == "socket_cap" && d.of(&[true, false]);
                let t = if cb { d.f(fm as f64 + 4.0, 36.0) } else { d.f(8.0, 30.0) };
                let pat = d.of(&["corners", "perimeter", "grid", "circle"]);
                json!({"form": form, "shape": d.of(&["rect_chamfered", "rect_rounded", "octagonal", "round"]), "width": w, "height": h, "thickness": t, "fastener_kind": fk, "fastener_m": fm, "pattern": pat, "cols": d.of(&[2, 3, 4]), "rows": d.of(&[2, 3, 4]), "bolt_count": d.of(&[4, 6, 8]), "counterbore": cb, "gasket": d.of(&[true, false]), "boss_h": d.of(&[0.0, 10.0, 18.0]), "gussets": d.of(&[0, 2]), "material_kind": mat})
            }
        }
    };
    bracket_arm "bracket_arm" |d| {
        let prof = d.of(&["upsweep_arc", "gooseneck", "angled_knee", "straight"]);
        let sec = match prof {
            "upsweep_arc" => d.of(&["round", "octagonal", "box_chamfered", "i_beam"]),
            "gooseneck" => d.of(&["round", "octagonal", "box_chamfered"]),
            _ => d.of(&["round", "octagonal", "box_chamfered", "i_beam", "timber_beam"]),
        };
        let mat = if sec == "timber_beam" {
            "timber"
        } else {
            d.of(&["galv_steel", "cast_iron", "anodized_alu"])
        };
        let root_k = match prof {
            "gooseneck" => d.of(&["spigot", "bolted_flange", "round_flange"]),
            _ => d.of(&["bolted_flange", "slip_socket", "round_flange", "spigot"]),
        };
        let brace = match root_k {
            "spigot" | "round_flange" => d.of(&["none", "knee_gusset"]),
            _ => {
                if prof == "angled_knee" {
                    d.of(&["knee_gusset", "none", "under_strut"])
                } else if prof == "gooseneck" {
                    d.of(&["none", "knee_gusset"])
                } else {
                    d.of(&["under_strut", "over_tie", "knee_gusset", "none"])
                }
            }
        };
        let rs = if prof == "gooseneck" { d.f(44.0, 72.0) } else { d.f(52.0, 110.0) };
        let ts = d.f(32.0, rs);
        let reach = if prof == "gooseneck" { d.f(480.0, 1100.0) } else { d.f(650.0, 2200.0) };
        let rise = match prof {
            "gooseneck" => d.f(240.0, 520.0),
            "straight" => d.f(-80.0, 200.0),
            _ => d.f(140.0, 620.0),
        };
        let tip_k = match prof {
            "gooseneck" => "drop_pendant",
            "angled_knee" => d.of(&["flange", "tenon", "drop_pendant"]),
            _ => d.of(&["tenon", "drop_pendant", "flange", "clevis_lug"]),
        };
        let fw = d.f((rs + 76.0).max(150.0), 260.0);
        let fh = if brace == "under_strut" || brace == "over_tie" {
            d.f(rs + 160.0, 380.0)
        } else {
            d.f((rs + 90.0).max(160.0), 320.0)
        };
        let arms = if root_k == "slip_socket" { d.of(&[1, 2]) } else { 1 };
        json!({
            "profile_kind": prof, "section": sec, "reach": reach, "rise": rise,
            "root_size": rs, "tip_size": ts, "arms": arms,
            "root_kind": root_k, "root_flange_w": fw, "root_flange_h": fh,
            "brace_kind": brace, "tip_kind": tip_k, "fastener_m": d.of(&[8, 10, 12]),
            "material_kind": mat
        })
    };
    luminaire_head "luminaire_head" |d| {
        let body = d.of(&["cobra_aero", "bell_cage", "flood_pod", "carriage_lantern"]);
        let mount = match body {
            "cobra_aero" => d.of(&["side_slip", "post_top"]),
            "bell_cage" => d.of(&["pendant_thread", "post_top"]),
            "flood_pod" => d.of(&["flange_yoke", "post_top"]),
            _ => d.of(&["bail_eye", "post_top"]),
        };
        let optic = match body {
            "cobra_aero" => "refractor_dome",
            "bell_cage" => "well_glass",
            "flood_pod" => "multi_lens",
            _ => "paned_glass",
        };
        let guard = match body {
            "bell_cage" => d.of(&["wire_cage", "none"]),
            "flood_pod" => d.of(&["visor_hood", "none"]),
            "carriage_lantern" => "mullion_frame",
            _ => "none",
        };
        let fins = match body {
            "cobra_aero" => d.n(0, 10),
            "flood_pod" => d.n(0, 12),
            _ => 0,
        };
        let tilt = if mount == "flange_yoke" { d.f(-35.0, 20.0) } else { 0.0 };
        let pc = if body == "cobra_aero" { d.of(&[true, false]) } else { false };
        let (w, l, h) = match body {
            "cobra_aero" => (d.f(220.0, 340.0), d.f(460.0, 680.0), d.f(110.0, 180.0)),
            "bell_cage" => (d.f(250.0, 380.0), d.f(250.0, 380.0), d.f(340.0, 480.0)),
            "flood_pod" => (d.f(280.0, 440.0), d.f(155.0, 240.0), d.f(190.0, 300.0)),
            _ => (d.f(200.0, 320.0), d.f(200.0, 320.0), d.f(380.0, 520.0)),
        };
        let md = match mount {
            "flange_yoke" => d.f(100.0, 150.0),
            "pendant_thread" | "bail_eye" => d.f(36.0, 60.0),
            _ => d.f(48.0, 76.0),
        };
        json!({
            "body_kind": body, "mount_kind": mount, "optic_kind": optic, "guard_kind": guard,
            "fin_count": fins, "tilt_deg": tilt, "lit": d.of(&[true, false]), "photocell": pc,
            "width": w, "length": l, "height": h, "mount_d": md,
            "fastener_m": d.of(&[6, 8, 10, 12]),
            "material_kind": d.of(&["galv_steel", "cast_iron", "anodized_alu", "powder_coat"])
        })
    };
    structural_frame "structural_frame" |d| {
        let sec = d.of(&["lipped_channel", "c_channel", "i_girder", "box_tube", "timber_beam"]);
        let prof = d.of(&["flat", "kickup_rear", "double_kickup", "dropped_belly"]);
        let rh = d.f(110.0, 210.0);
        let rw = d.f(52.0, 105.0);
        let wt = if sec == "i_girder" { d.f(6.0, 12.0) } else { d.f(4.5, 9.0) };
        let l = d.f(2200.0, 5600.0);
        let gauge = d.f((rw + 460.0).max(620.0), 1320.0);
        let kh = if prof == "flat" { 0.0 } else { d.f(35.0, 140.0) };
        let ft = if l >= 2400.0 && gauge * 0.78 - rw >= 300.0 { d.of(&[0.0, 0.14, 0.22]) } else { 0.0 };
        let xm = d.of(&["gusseted_channel", "tubular_k", "x_brace", "bolstered_timber"]);
        let out_k = d.of(&["none", "body_perch", "side_flange", "anchor_tabs", "stake_pockets"]);
        let op = if out_k == "none" { 0 } else { d.n(1, 3) };
        let wh = if sec == "timber_beam" { 0 } else { d.n(0, 4) };
        let wp = if sec == "timber_beam" { false } else { d.of(&[true, false]) };
        let mat_k = if sec == "timber_beam" {
            "oiled_timber"
        } else {
            d.of(&["ecoat_steel", "oxide_steel", "anodized_alloy"])
        };
        json!({
            "length": l, "gauge": gauge, "rail_h": rh, "rail_w": rw, "wall_t": wt,
            "section": sec, "profile": prof, "kickup_h": kh, "front_taper": ft,
            "crossmembers": xm, "cradle": d.of(&[true, false]),
            "front_end": d.of(&["bumper_horns", "splice_plate", "shackle_lugs", "a_tongue"]),
            "rear_end": d.of(&["bumper_horns", "splice_plate", "shackle_lugs"]),
            "outriggers": out_k, "outrigger_pairs": op,
            "web_holes": wh, "web_pockets": wp, "fastener_m": d.of(&[8, 10, 12, 16]),
            "material_kind": mat_k
        })
    };
    // Phase B2 cargo, mobility & frame sub-assemblies (D-14, D-15, D-10, D-11)
    caster_wheel "caster_wheel" |d| json!({"wheel_d": d.f(70.0, 280.0), "wheel_w": d.f(26.0, 74.0), "swivel_deg": d.f(0.0, 360.0), "brake": d.of(&[true, false]), "mount": d.of(&["plate", "stem"]), "wheel": d.of(&["spoked", "solid"])});
    pallet_skid "pallet_skid" |d| json!({"size": [d.f(650.0, 2200.0), d.f(650.0, 1500.0)], "height": d.f(115.0, 195.0), "material": d.of(&["timber", "steel"]), "runner": d.of(&["block", "stringer"])});
    stave_barrel "stave_barrel" |d| { let b = d.f(340.0, 1150.0); let lid = d.of(&[true, false]); json!({"height": d.f(420.0, 1550.0), "belly": b, "ends": b * d.f(0.72, 0.93), "staves": d.n(12, 32), "hoops": d.n(4, 8), "hoop_w": d.f(20.0, 45.0), "lid": lid, "clamps": lid, "open_deg": if lid == true { d.f(0.0, 110.0) } else { 0.0 }, "bung": d.of(&[true, false]), "tap": d.of(&[true, false]), "wood": d.of(&["wood", "#c79b63"])}) };
    crate_box "crate_box" |d| { let lid = d.of(&["open", "shut", "none"]); json!({"size": [d.f(320.0, 1800.0), d.f(280.0, 1200.0), d.f(240.0, 1000.0)], "style": d.of(&["timber_crate", "steel_trunk", "ammo_can"]), "lid": lid, "open_deg": if lid == "open" { d.f(10.0, 100.0) } else { 0.0 }, "handles": d.of(&[true, false]), "latch": d.of(&[true, false])}) };
    table_frame "table_frame" |d| { let h = d.f(480.0, 2000.0); json!({"size": [d.f(680.0, 2800.0), d.f(440.0, 1400.0), h], "style": d.of(&["workbench", "cart", "scaffold"]), "feet": d.of(&["leveling", "plate", "socket"]), "shelf_h": if d.n(0, 1) == 1 && h > 520.0 { d.f(140.0, h - 220.0) } else { 0.0 }}) };
    // Phase C1 vessels, signage, barriers & console sub-assemblies (D-14, D-15, D-10, D-11)
    pressure_vessel "pressure_vessel" |d| { let st = d.of(&["cylinder", "jerrycan", "extinguisher_tank"]); let r = if st == "extinguisher_tank" { d.f(80.0, 110.0) } else { d.f(85.0, 220.0) }; let h = if st == "jerrycan" { d.f(390.0, 560.0) } else if st == "extinguisher_tank" { d.f(480.0, 820.0) } else { d.f(720.0, 1600.0) }; json!({"style": st, "radius": r, "height": h, "guard": d.of(&[true, false])}) };
    sign_fixture "sign_fixture" |d| { let st = d.of(&["road_sign", "traffic_signal", "lightbox"]); json!({"style": st, "shape": d.of(&["octagon", "diamond", "rect"]), "size": if st == "traffic_signal" { json!([d.f(300.0, 440.0), d.f(780.0, 1200.0)]) } else { json!([d.f(360.0, 1400.0), d.f(320.0, 1000.0)]) }, "bracket": d.of(&["pole", "wall", "none"]), "state": d.of(&["red", "amber", "green", "all", "off"])}) };
    barrier_block "barrier_block" |d| json!({"style": d.of(&["jersey", "bollard", "barricade"]), "length": d.f(800.0, 3200.0), "height": d.f(680.0, 1150.0), "stripes": d.of(&[true, false])});
    control_console "control_console" |d| { let st = d.of(&["angled_desk", "server_rack", "wall_kiosk"]); let sz = match st { "server_rack" => json!([d.f(560.0, 960.0), d.f(620.0, 1050.0), d.f(1400.0, 2300.0)]), "wall_kiosk" => json!([d.f(420.0, 820.0), d.f(230.0, 360.0), d.f(480.0, 920.0)]), _ => json!([d.f(900.0, 1800.0), d.f(600.0, 1000.0), d.f(1100.0, 1600.0)]) }; json!({"style": st, "size": sz, "posture": d.of(&["auto", "seated", "standing"]), "kit_insert": d.of(&[true, false])}) };
    // Phase C2 vehicles, hand tools & modular rail hardware (D-14, D-15, D-10, D-11)
    vehicle_wheel "vehicle_wheel" |d| json!({"style": d.of(&["offroad", "street", "heavy_truck", "trailer"]), "diameter": d.f(480.0, 1150.0), "width": d.f(160.0, 380.0), "lugs": d.n(4, 10), "brake_rotor": d.of(&[true, false])});
    vehicle_chassis "vehicle_chassis" |d| { let st = d.of(&["pickup", "van", "sedan", "trailer"]); json!({"style": st, "length": if st == "trailer" { d.f(2600.0, 4800.0) } else { d.f(3800.0, 6200.0) }, "width": d.f(1600.0, 2300.0), "clearance": d.f(260.0, 460.0), "wheels": true, "brake_rotor": d.of(&[true, false])}) };
    hand_tool "hand_tool" |d| json!({"style": d.of(&["hammer", "wrench", "axe", "crowbar", "shovel", "pickaxe"]), "length": d.of(&[0.0, 420.0, 680.0])});
    rail_mount "rail_mount" |d| json!({"style": d.of(&["rail_section", "scope_optic", "suppressor", "foregrip"]), "length": 0, "slots": d.n(6, 20)});
    // Wave E organic & fabric pilots using pure-Rust K6/K7/K8 kernels
    rock "rock" |d| match d.n(0, 2) {
        0 => json!({"mode": "single", "archetype": d.of(&["boulder", "mesa", "cliff", "overhang", "spire", "talus_slope"]), "size": [d.f(1000.0, 3200.0), d.f(900.0, 2800.0), d.f(800.0, 2400.0)], "weathering": d.f(0.1, 0.9), "strata": d.f(0.0, 0.95), "crumble": d.f(0.0, 0.85), "material": d.of(&["granite", "basalt", "slate", "sandstone", "limestone"]), "seed": d.n(1, 500)}),
        1 => json!({"mode": "cluster", "archetype": d.of(&["boulder", "mesa", "cliff"]), "size": [d.f(1200.0, 2600.0), d.f(1000.0, 2200.0), d.f(800.0, 1800.0)], "count": d.n(2, 4), "intersection": d.of(&["fuse", "carve", "separate"]), "material": d.of(&["granite", "sandstone", "limestone"]), "seed": d.n(1, 500)}),
        _ => json!({"mode": "connect", "connect_format": d.of(&["bridge", "overhang", "walkway_mountain"]), "span": d.f(3200.0, 4400.0), "width": d.f(700.0, 1000.0), "clearance": d.f(600.0, 950.0), "overhang_reach": d.f(900.0, 1400.0), "walkway_headroom": d.f(1400.0, 1900.0), "material": d.of(&["sandstone", "granite", "limestone"]), "seed": d.n(1, 500)}),
    };
    rock_cluster "rock_cluster" |d| json!({"style": d.of(&["boulder", "cliff", "crystal_deposit"]), "size": [d.f(800.0, 3200.0), d.f(700.0, 2800.0), d.f(600.0, 2400.0)], "count": d.n(1, 6), "seed": d.n(1, 200)});
    branch_tree "branch_tree" |d| { let st = d.of(&["deciduous", "conifer", "dead_stump"]); json!({"style": st, "height": if st == "dead_stump" { d.f(650.0, 1400.0) } else { d.f(3200.0, 9000.0) }, "canopy_r": d.f(1000.0, 3000.0), "seed": d.n(1, 200)}) };
    tarp_canopy "tarp_canopy" |d| json!({"style": d.of(&["a_frame_tent", "pole_awning", "lean_to"]), "size": [d.f(1500.0, 4200.0), d.f(1500.0, 4200.0), d.f(1100.0, 2800.0)], "sag": d.f(25.0, 140.0), "guys": d.of(&[true, false])});
    sandbag_wall "sandbag_wall" |d| json!({"style": d.of(&["straight_wall", "curved_bunker", "sack_pile"]), "length": d.f(1200.0, 3200.0), "courses": d.n(2, 5), "curve_deg": d.of(&[-45.0, 0.0, 45.0]), "seed": d.n(1, 200)});
}

fn try_one_with_args(gen: &str, spec: &Value, extra_args: &[&str]) -> Result<(), String> {
    let _permit = acquire_child_permit();
    let out = std::env::temp_dir().join(format!("gen3d_req_{}_{:?}.glb", std::process::id(), std::thread::current().id()));
    let mut c = Command::new(env!("CARGO_BIN_EXE_gen3d"))
        .args(["make", gen, "-", "--out"])
        .arg(&out)
        .args(extra_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(spec.to_string().as_bytes()).unwrap();
    let r = c.wait_with_output().unwrap();
    let _ = std::fs::remove_file(&out);
    let v: Value = serde_json::from_slice(&r.stdout)
        .map_err(|_| format!("{gen} {spec} {extra_args:?}: no report: {}", String::from_utf8_lossy(&r.stderr)))?;
    if v["ok"] != true {
        return Err(format!("{gen} {spec} {extra_args:?}: refused/failed: {}", v["errors"]));
    }
    if v["not_merged"].as_array().is_some_and(|a| !a.is_empty()) {
        return Err(format!("{gen} {spec} {extra_args:?}: not_merged={}", v["not_merged"]));
    }
    Ok(())
}

#[test]
fn required_fixtures_succeed() {
    let cases: Vec<(&str, Value, &[&str])> = vec![
        // vehicle_chassis: pickup & trailer with both brake_rotor true/false, plus van & sedan
        ("vehicle_chassis", json!({"style": "pickup", "length": 5000, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": true}), &[]),
        ("vehicle_chassis", json!({"style": "pickup", "length": 5000, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": false}), &[]),
        ("vehicle_chassis", json!({"style": "trailer", "length": 3400, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": false}), &[]),
        ("vehicle_chassis", json!({"style": "trailer", "length": 3400, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": true}), &[]),
        ("vehicle_chassis", json!({"style": "van", "length": 5000, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": true}), &[]),
        ("vehicle_chassis", json!({"style": "sedan", "length": 4500, "width": 1920, "clearance": 370, "wheels": true, "brake_rotor": true}), &[]),
        // vehicle_wheel: offroad brake_rotor true/false + street/heavy_truck/trailer
        ("vehicle_wheel", json!({"style": "offroad", "diameter": 740, "width": 245, "lugs": 6, "brake_rotor": true}), &[]),
        ("vehicle_wheel", json!({"style": "offroad", "diameter": 740, "width": 245, "lugs": 6, "brake_rotor": false}), &[]),
        ("vehicle_wheel", json!({"style": "street", "diameter": 680, "width": 225, "lugs": 5, "brake_rotor": true}), &[]),
        ("vehicle_wheel", json!({"style": "heavy_truck", "diameter": 1020, "width": 315, "lugs": 8, "brake_rotor": true}), &[]),
        ("vehicle_wheel", json!({"style": "trailer", "diameter": 660, "width": 215, "lugs": 5, "brake_rotor": false}), &[]),
        // pressure_vessel: guarded/unguarded + jerrycan + extinguisher_tank
        ("pressure_vessel", json!({"style": "cylinder", "radius": 115, "height": 1350, "guard": true}), &[]),
        ("pressure_vessel", json!({"style": "cylinder", "radius": 115, "height": 1350, "guard": false}), &[]),
        ("pressure_vessel", json!({"style": "jerrycan", "radius": 115, "height": 480}), &[]),
        ("pressure_vessel", json!({"style": "extinguisher_tank", "radius": 95, "height": 620}), &[]),
        // control_console: seated/standing + server_rack + wall_kiosk
        ("control_console", json!({"style": "angled_desk", "size": [1200, 760, 1320], "posture": "seated", "kit_insert": true}), &[]),
        ("control_console", json!({"style": "angled_desk", "size": [1200, 760, 1320], "posture": "standing", "kit_insert": true}), &[]),
        ("control_console", json!({"style": "server_rack", "size": [720, 820, 2050]}), &[]),
        ("control_console", json!({"style": "wall_kiosk", "size": [520, 260, 620]}), &[]),
        // sign_fixture: 5 traffic_signal states + road_sign + lightbox
        ("sign_fixture", json!({"style": "traffic_signal", "size": [340, 960], "bracket": "pole", "state": "red"}), &[]),
        ("sign_fixture", json!({"style": "traffic_signal", "size": [340, 960], "bracket": "pole", "state": "amber"}), &[]),
        ("sign_fixture", json!({"style": "traffic_signal", "size": [340, 960], "bracket": "pole", "state": "green"}), &[]),
        ("sign_fixture", json!({"style": "traffic_signal", "size": [340, 960], "bracket": "pole", "state": "all"}), &[]),
        ("sign_fixture", json!({"style": "traffic_signal", "size": [340, 960], "bracket": "pole", "state": "off"}), &[]),
        ("sign_fixture", json!({"style": "road_sign", "shape": "octagon", "size": [600, 600], "bracket": "pole"}), &[]),
        ("sign_fixture", json!({"style": "lightbox", "size": [900, 420], "bracket": "wall", "state": "green"}), &[]),
        // barrier_block: jersey draft + hero + bollard + barricade
        ("barrier_block", json!({"style": "jersey", "length": 2400, "height": 850, "stripes": true}), &["--quality", "draft"]),
        ("barrier_block", json!({"style": "jersey", "length": 2400, "height": 850, "stripes": true}), &["--quality", "hero"]),
        ("barrier_block", json!({"style": "bollard", "length": 800, "height": 950, "stripes": true}), &[]),
        ("barrier_block", json!({"style": "barricade", "length": 1400, "height": 900, "stripes": true}), &[]),
        // rail_mount
        ("rail_mount", json!({"style": "rail_section", "length": 0, "slots": 12}), &[]),
        ("rail_mount", json!({"style": "scope_optic", "length": 0}), &[]),
        ("rail_mount", json!({"style": "suppressor", "length": 0}), &[]),
        ("rail_mount", json!({"style": "foregrip", "length": 0}), &[]),
        // hand_tool
        ("hand_tool", json!({"style": "hammer", "length": 0}), &[]),
        ("hand_tool", json!({"style": "wrench", "length": 0}), &[]),
        ("hand_tool", json!({"style": "axe", "length": 0}), &[]),
        ("hand_tool", json!({"style": "crowbar", "length": 0}), &[]),
        ("hand_tool", json!({"style": "shovel", "length": 0}), &[]),
        ("hand_tool", json!({"style": "pickaxe", "length": 0}), &[]),
        // tarp_canopy: sag 95 & 110 + lean_to
        ("tarp_canopy", json!({"style": "a_frame_tent", "size": [2200, 2400, 1450], "sag": 95, "guys": true}), &[]),
        ("tarp_canopy", json!({"style": "pole_awning", "size": [2800, 2400, 2100], "sag": 110, "guys": true}), &[]),
        ("tarp_canopy", json!({"style": "lean_to", "size": [2200, 2400, 1800], "sag": 95, "guys": true}), &[]),
        // sandbag_wall: curved_bunker & sack_pile & straight_wall
        ("sandbag_wall", json!({"style": "curved_bunker", "length": 2200, "courses": 4, "curve_deg": 48, "seed": 5}), &[]),
        ("sandbag_wall", json!({"style": "sack_pile", "courses": 4, "seed": 5}), &[]),
        ("sandbag_wall", json!({"style": "straight_wall", "length": 2200, "courses": 4, "curve_deg": 0, "seed": 5}), &[]),
        // rock primitive: archetypes, clusters, and two-rock connections
        ("rock", json!({"mode": "single", "archetype": "mesa", "size": [2400, 1900, 1400], "weathering": 0.5, "strata": 0.65, "crumble": 0.4, "seed": 17}), &[]),
        ("rock", json!({"mode": "single", "archetype": "cliff", "size": [2200, 1800, 1800], "strata": 0.7, "strata_dip_deg": 8, "seed": 19}), &[]),
        ("rock", json!({"mode": "single", "archetype": "overhang", "size": [2200, 1900, 1600], "strata": 0.65, "crumble": 0.5, "seed": 23}), &[]),
        ("rock", json!({"mode": "cluster", "archetype": "boulder", "size": [1800, 1500, 1100], "count": 4, "intersection": "fuse", "seed": 11}), &[]),
        ("rock", json!({"mode": "cluster", "archetype": "boulder", "size": [1800, 1500, 1100], "count": 4, "intersection": "carve", "material": "sandstone", "accent_material": "basalt", "seed": 11}), &[]),
        ("rock", json!({"mode": "connect", "connect_format": "bridge", "span": 3600, "width": 900, "clearance": 950, "seed": 17}), &[]),
        ("rock", json!({"mode": "connect", "connect_format": "overhang", "span": 3600, "overhang_reach": 1200, "clearance": 950, "seed": 17}), &[]),
        ("rock", json!({"mode": "connect", "connect_format": "walkway_mountain", "span": 3600, "width": 850, "walkway_headroom": 1800, "max_grade_deg": 28, "seed": 17}), &[]),
        // rock_cluster: boulder & crystal_deposit [1600,1400,1300] & cliff
        ("rock_cluster", json!({"style": "boulder", "size": [1800, 1400, 1150], "count": 4, "seed": 11}), &[]),
        ("rock_cluster", json!({"style": "crystal_deposit", "size": [1600, 1400, 1300], "count": 5, "seed": 11}), &[]),
        ("rock_cluster", json!({"style": "cliff", "size": [2200, 1600, 1800], "count": 4, "seed": 11}), &[]),
        // branch_tree: deciduous & conifer 5800/1800 in realistic and styled + dead_stump
        ("branch_tree", json!({"style": "deciduous", "height": 5600, "canopy_r": 2000, "seed": 7}), &["--art-style", "realistic"]),
        ("branch_tree", json!({"style": "deciduous", "height": 5600, "canopy_r": 2000, "seed": 7}), &["--art-style", "styled"]),
        ("branch_tree", json!({"style": "conifer", "height": 5800, "canopy_r": 1800, "seed": 7}), &["--art-style", "realistic"]),
        ("branch_tree", json!({"style": "conifer", "height": 5800, "canopy_r": 1800, "seed": 7}), &["--art-style", "styled"]),
        ("branch_tree", json!({"style": "dead_stump", "height": 950, "canopy_r": 1200, "seed": 7}), &["--art-style", "realistic"]),
        // luminaire_head: all 4 bodies + post_top
        ("luminaire_head", json!({"body_kind": "cobra_aero", "mount_kind": "side_slip", "optic_kind": "refractor_dome", "guard_kind": "none", "fin_count": 6, "photocell": true, "lit": true, "mount_d": 60, "material_kind": "galv_steel"}), &[]),
        ("luminaire_head", json!({"body_kind": "bell_cage", "mount_kind": "pendant_thread", "optic_kind": "well_glass", "guard_kind": "wire_cage", "mount_d": 48, "lit": true, "material_kind": "cast_iron"}), &[]),
        ("luminaire_head", json!({"body_kind": "flood_pod", "mount_kind": "flange_yoke", "optic_kind": "multi_lens", "guard_kind": "visor_hood", "fin_count": 9, "tilt_deg": -25, "mount_d": 120, "lit": true, "material_kind": "anodized_alu"}), &[]),
        ("luminaire_head", json!({"body_kind": "carriage_lantern", "mount_kind": "bail_eye", "optic_kind": "paned_glass", "guard_kind": "mullion_frame", "mount_d": 48, "lit": true, "material_kind": "cast_iron"}), &[]),
        ("luminaire_head", json!({"body_kind": "carriage_lantern", "mount_kind": "post_top", "optic_kind": "paned_glass", "guard_kind": "mullion_frame", "mount_d": 60, "lit": false, "material_kind": "cast_iron"}), &[]),
        // structural_frame: 4 distinct genre archetypes (Step 2 v2)
        ("structural_frame", json!({"length": 3900, "gauge": 920, "rail_h": 145, "rail_w": 68, "section": "lipped_channel", "profile": "double_kickup", "kickup_h": 135, "front_taper": 0.22, "crossmembers": "tubular_k", "cradle": true, "front_end": "bumper_horns", "rear_end": "bumper_horns", "outriggers": "body_perch", "outrigger_pairs": 2, "web_holes": 5, "web_pockets": true, "fastener_m": 10, "material_kind": "ecoat_steel"}), &[]),
        ("structural_frame", json!({"length": 2650, "gauge": 1080, "rail_h": 185, "rail_w": 100, "wall_t": 12, "section": "i_girder", "profile": "flat", "kickup_h": 0, "crossmembers": "gusseted_channel", "cradle": true, "front_end": "shackle_lugs", "rear_end": "shackle_lugs", "outriggers": "anchor_tabs", "outrigger_pairs": 2, "web_holes": 0, "web_pockets": false, "fastener_m": 16, "material_kind": "oxide_steel"}), &[]),
        ("structural_frame", json!({"length": 2750, "gauge": 860, "rail_h": 132, "rail_w": 74, "wall_t": 7, "section": "box_tube", "profile": "dropped_belly", "kickup_h": 195, "crossmembers": "x_brace", "cradle": true, "front_end": "splice_plate", "rear_end": "splice_plate", "outriggers": "side_flange", "outrigger_pairs": 2, "web_holes": 5, "web_pockets": true, "fastener_m": 10, "material_kind": "anodized_alloy"}), &[]),
        ("structural_frame", json!({"length": 2750, "gauge": 1000, "rail_h": 172, "rail_w": 114, "wall_t": 8, "section": "timber_beam", "profile": "flat", "kickup_h": 0, "crossmembers": "bolstered_timber", "cradle": false, "front_end": "a_tongue", "rear_end": "bumper_horns", "outriggers": "stake_pockets", "outrigger_pairs": 3, "web_holes": 0, "web_pockets": false, "fastener_m": 12, "material_kind": "oiled_timber"}), &[]),
    ];

    let lanes = 4usize;
    let mut errs = vec![];
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..lanes).map(|l| {
            let slice: Vec<_> = cases.iter().enumerate().filter(|(i, _)| i % lanes == l).map(|(_, c)| c).collect();
            s.spawn(move || {
                slice.into_iter().filter_map(|(gen, spec, args)| try_one_with_args(gen, spec, args).err()).collect::<Vec<_>>()
            })
        }).collect();
        for h in hs { errs.extend(h.join().unwrap()); }
    });
    assert!(errs.is_empty(), "required fixtures failed:\n{}", errs.join("\n"));
}

#[test]
fn every_public_script_is_covered_by_sweep() {
    let src = include_str!("sweep.rs");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts");
    let mut missing = vec![];
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let Some(name) = e.file_name().to_str().and_then(|n| n.strip_suffix(".rhai")).map(str::to_string) else { continue };
        if name.starts_with('_') { continue; }
        let needle = format!("\"{name}\"");
        if !src.contains(&needle) { missing.push(name); }
    }
    missing.sort();
    assert!(missing.is_empty(), "public scripts missing direct sweep coverage: {missing:?}");
}
