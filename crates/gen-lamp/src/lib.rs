//! A lamp: a head on a mount on a base that is fixed to a wall. Heads: can, bell, box, dome, panel, ring. Mounts: fixed, hinge (a yoke with one
//! tilt axis), gimbal (a turntable under the yoke: pan and tilt), arm (a post and an arm on ball joints). It lies on z = 0 and shines along +z
//! until tilted. Its cable enters through a gland at the back of the head: the port "cable". Parts are named by role: body_ (housing, painted
//! with the item's material), metal_ (bezel, yoke, base), light_ (lens).
use gen_mount::fix::fix;
use serde::Deserialize;
use serde_json::{json, Value};
use shape::*;
use std::f64::consts::{FRAC_PI_2, PI};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// Head across, mm (for box and panel: [width, height]).
    pub size: Value,
    #[serde(default = "can")]
    pub head: String,
    #[serde(default = "fixed")]
    pub mount: String,
    /// Degrees the head is tipped up (+) or down (-) about the hinge.
    #[serde(default)]
    pub tilt: f64,
    /// Degrees the head is turned left or right (gimbal and arm).
    #[serde(default)]
    pub pan: f64,
    /// screws or bolts through the base.
    #[serde(default = "bolts")]
    pub fix: String,
    /// Cable glands at the back: 1 (power) or 2 (power and a second line, such as control). Ports cable and cable2.
    #[serde(default = "one")]
    pub cables: usize,
}
fn one() -> usize { 1 }
fn can() -> String { "can".into() }
fn fixed() -> String { "fixed".into() }
fn bolts() -> String { "bolts".into() }

pub const HEADS: [&str; 6] = ["can", "bell", "box", "dome", "panel", "ring"];
pub const MOUNTS: [&str; 4] = ["fixed", "hinge", "gimbal", "arm"];
const HOUSING: Material = Material::new("M_Lamp_Housing", [0.06, 0.06, 0.065], 0.5, 0.45);
const TRIM: Material = Material::new("M_Lamp_Trim", [0.55, 0.56, 0.58], 1.0, 0.3);
const LENS: Material = Material::glow("M_Lamp_Lens", [1.0, 0.92, 0.75], 4.0);

fn put(mut p: Part, f: &Xf) -> Part { for v in &mut p.v { *v = f.p(*v); } p }
/// A ring turned about z from (radius, height) points.
fn turned(name: &str, m: Material, o: &[(f64, f64)], n: usize) -> Part { Part::ring(name, m, Frame { o: [0.0; 3], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0] }, o, n) }
fn slab(name: &str, m: Material, w: f64, h: f64, z0: f64, z1: f64, cut: f64) -> Part {
    let b = (0.12 * (z1 - z0)).min(0.2 * w.min(h));
    let cut = cut.max(1.5 * b);
    Part::loft(name, m, &[(cut_rect(w, h, cut), z0), (cut_rect(w, h, cut), z1 - b), (inset(w, h, cut, b), z1)])
}

/// The head, back at z = 0, shining along +z. Returns its parts, its length, how far it reaches from its axis (for the yoke), and where the
/// pivots go into the housing: the height and the housing's half width there.
fn head(kind: &str, w: f64, h: f64) -> Result<(Vec<Part>, f64, f64, f64, f64), String> {
    let r = w / 2.0;
    let mut p = vec![];
    let reach;
    let len;
    let (piv, side);
    match kind {
        "can" | "bell" => {
            len = if kind == "can" { 1.15 * r } else { 1.3 * r };
            let back = if kind == "can" { 0.95 * r } else { 0.5 * r };
            // the shell: wall 0.07 r, closed at the back, a lip at the front
            let k = quality::steps(10, r, FRAC_PI_2);
            let outer: Vec<(f64, f64)> = (0..=k).map(|i| { let t = i as f64 / k as f64; (back + (0.95 * r - back) * t.powf(1.6), len * t) }).collect();
            let mut o = vec![(0.05 * r, 0.0)];
            o.extend(outer.iter().map(|&(x, z)| (x, z)));
            o.push((0.86 * r, len));
            o.push((0.86 * r, 0.1 * r));
            o.push((0.05 * r, 0.1 * r));
            p.push(turned("body_housing", HOUSING, &o, 48));
            p.push(turned("metal_bezel", TRIM, &[(0.8 * r, len - 0.1 * r), (0.99 * r, len - 0.1 * r), (0.99 * r, len + 0.05 * r), (0.95 * r, len + 0.1 * r), (0.8 * r, len + 0.1 * r)], 48));
            p.push(turned("light_lens", LENS, &[(0.02 * r, len - 0.16 * r), (0.87 * r, len - 0.16 * r), (0.87 * r, len - 0.1 * r), (0.6 * r, len - 0.04 * r), (0.02 * r, len - 0.03 * r)], 48));
            p.push(turned("metal_cap", TRIM, &[(0.02 * r, -0.08 * r), (0.4 * r, -0.08 * r), (0.45 * r, -0.03 * r), (0.45 * r, 0.12 * r), (0.02 * r, 0.12 * r)], 32));
            piv = 0.5 * len;
            side = back + (0.95 * r - back) * 0.5f64.powf(1.6);
            if kind == "can" { for j in 0..3 { let z = (0.18 + 0.12 * j as f64) * len; p.push(turned("metal_fin", TRIM, &[(0.93 * r, z), (1.07 * r, z), (1.07 * r, z + 0.04 * len), (0.93 * r, z + 0.04 * len)], 48)); } }
            reach = 1.07 * r;
        }
        "box" | "panel" => {
            len = if kind == "box" { 0.75 * h.min(w) } else { 0.35 * h };
            let c = 0.12 * h.min(w);
            p.push(csg::cut(&slab("body_housing", HOUSING, w, h, 0.0, len, c), &[slab("x", HOUSING, w - 0.16 * h, h - 0.16 * h, len - 0.12 * h, len + 1.0, c * 0.6)])?);
            p.push(csg::cut(&slab("metal_bezel", TRIM, w + 0.04 * h, h + 0.04 * h, len - 0.04 * h, len + 0.06 * h, c * 1.1), &[slab("x", TRIM, w - 0.2 * h, h - 0.2 * h, len - 0.1 * h, len + 1.0, c * 0.5)])?);
            p.push(slab("light_lens", LENS, w - 0.14 * h, h - 0.14 * h, len - 0.14 * h, len - 0.07 * h, c * 0.6));
            let n = ((w / (0.12 * h)).floor() as usize).clamp(3, 14);
            for j in 0..n { let x = -w / 2.0 + 0.1 * h + (w - 0.2 * h) * (j as f64 + 0.5) / n as f64; p.push(put(slab("metal_fin", TRIM, (0.04 * h).max(1.0), 0.8 * h, -0.12 * h, 0.02 * h, 0.0), &Xf::shift([x, 0.0, 0.0]))); }
            reach = w / 2.0;
            (piv, side) = (0.5 * len, w / 2.0);
        }
        "dome" => {
            len = 0.9 * r;
            p.push(turned("body_housing", HOUSING, &[(0.05 * r, 0.0), (0.95 * r, 0.0), (r, 0.06 * r), (r, 0.3 * r), (0.05 * r, 0.3 * r)], 48));
            let k = quality::steps(10, 0.85 * r, FRAC_PI_2);
            let mut g: Vec<(f64, f64)> = (0..=k).map(|i| { let a = FRAC_PI_2 * i as f64 / k as f64; ((0.85 * r * a.cos()).max(0.02 * r), 0.28 * r + 0.6 * r * a.sin()) }).collect();
            g.insert(0, (0.02 * r, 0.28 * r));
            p.push(turned("light_lens", LENS, &g, 40));
            // the cage: four hoops over the glass, on a ring
            p.push(turned("metal_ring", TRIM, &[(0.86 * r, 0.26 * r), (0.98 * r, 0.26 * r), (0.98 * r, 0.36 * r), (0.86 * r, 0.36 * r)], 48));
            for j in 0..2 {
                let a = PI / 2.0 * j as f64;
                let nk = quality::steps(16, 0.93 * r, PI);
                let pts: Vec<V3> = (0..=nk).map(|i| { let t = PI * i as f64 / nk as f64; let (x, z) = (0.93 * r * t.cos(), 0.31 * r + 0.65 * r * t.sin()); [x * a.cos(), x * a.sin(), z] }).collect();
                p.push(Part::sweep("metal_cage", TRIM, &frames(&pts), 12, None, |_, _| 0.035 * r));
            }
            reach = r;
            (piv, side) = (0.15 * r, r);
        }
        "ring" => {
            len = 0.3 * r;
            p.push(turned("body_housing", HOUSING, &[(0.55 * r, 0.0), (r, 0.0), (r, len), (0.92 * r, len), (0.92 * r, 0.1 * r), (0.63 * r, 0.1 * r), (0.63 * r, len), (0.55 * r, len)], 64));
            p.push(turned("light_lens", LENS, &[(0.62 * r, 0.08 * r), (0.93 * r, 0.08 * r), (0.93 * r, len - 0.04 * r), (0.62 * r, len - 0.04 * r)], 64));
            reach = r;
            (piv, side) = (0.5 * len, r);
        }
        _ => return Err(format!("head {kind} is not known; heads are {}", HEADS.join(", "))),
    }
    Ok((p, len, reach, piv, side))
}

pub fn make(s: &Spec) -> Result<Made, Vec<String>> {
    let (w, h) = match &s.size { Value::Number(n) => { let d = n.as_f64().unwrap_or(0.0); (d, d) } v => match serde_json::from_value::<[f64; 2]>(v.clone()) { Ok([a, b]) => (a, b), Err(_) => return Err(vec!["size is the head across in mm, or [width, height] for box and panel".into()]) } };
    let mut bad = vec![];
    if !(15.0..=2000.0).contains(&w) || !(8.0..=2000.0).contains(&h) { bad.push("size must be 15 to 2000 mm".into()); }
    if !MOUNTS.contains(&s.mount.as_str()) { bad.push(format!("mount {} is not known; mounts are {}", s.mount, MOUNTS.join(", "))); }
    if s.mount == "fixed" && (s.tilt != 0.0 || s.pan != 0.0) { bad.push("a fixed lamp cannot tilt or pan; use mount hinge, gimbal or arm".into()); }
    if s.mount == "hinge" && s.pan != 0.0 { bad.push("a hinge only tilts; pan needs a gimbal or an arm".into()); }
    if !(-80.0..=80.0).contains(&s.tilt) || !(-170.0..=170.0).contains(&s.pan) { bad.push("tilt is -80 to 80 degrees, pan -170 to 170".into()); }
    if !bad.is_empty() { return Err(bad); }
    let w = if s.head == "panel" && matches!(s.size, Value::Number(_)) { w } else { w };
    let h = if s.head == "panel" && matches!(s.size, Value::Number(_)) { 0.3 * w } else { h };
    let (hp, len, reach, piv, side) = head(&s.head, w, h).map_err(|e| vec![e])?;
    let m = 0.5 * (w.max(h));                                       // the head's half size: everything else is in proportion
    let tb = (0.1 * m).clamp(3.0, 25.0);                            // base thickness
    let mut parts = vec![];
    // the gland on the back of the head: the cable goes in here
    let gl = (0.1 * m).clamp(3.0, 20.0);
    let gland_at = if s.head == "box" || s.head == "panel" { [0.0, -0.3 * h, 0.0] } else if s.head == "ring" { [0.0, -0.78 * m, 0.0] } else { [0.0, -0.5 * m, 0.03 * m] };
    if !(1..=2).contains(&s.cables) { return Err(vec!["cables is 1 or 2".into()]); }
    let mut head = hp;
    let mut glands = vec![];
    for c in 0..s.cables {
        let dx = if s.cables == 1 { 0.0 } else { (c as f64 - 0.5) * 4.0 * gl };
        let gx = Xf { t: add(gland_at, [dx, 0.0, 0.0]), ..Xf::face([0.0, -1.0, -0.3]) };
        head.push(put(turned("metal_gland", TRIM, &[(0.5 * gl, -0.5 * gl), (gl, -0.5 * gl), (gl, 0.6 * gl), (0.5 * gl, 0.6 * gl)], 6), &gx));
        head.push(put(turned("metal_gland_cap", TRIM, &[(0.45 * gl, 0.55 * gl), (0.85 * gl, 0.55 * gl), (0.8 * gl, 1.2 * gl), (0.5 * gl, 1.5 * gl), (0.45 * gl, 1.5 * gl)], 24), &gx));
        glands.push((if c == 0 { "cable".to_string() } else { format!("cable{}", c + 1) }, gx.p([0.0, 0.0, 1.5 * gl]), gx.dir([0.0, 0.0, 1.0])));
    }
    // where the head hangs and how it is held
    let base_w = (2.0 * reach).max(1.6 * m);
    let (head_xf, mount_parts): (Xf, Vec<Part>) = match s.mount.as_str() {
        "fixed" => {
            let neck = 0.35 * m;
            let p = vec![turned("metal_neck", TRIM, &[(0.02 * m, tb - 0.5), (0.4 * m, tb - 0.5), (0.4 * m, tb + 0.3 * neck), (0.3 * m, tb + neck + 0.5), (0.02 * m, tb + neck + 0.5)], 32)];
            (Xf::shift([0.0, 0.0, tb + neck]), p)
        }
        _ => {
            // a yoke: two arms either side of the head, a pivot through each into the housing, the head's middle on the pivot
            let arm_t = (0.09 * m).clamp(2.0, 18.0);
            let gap = reach + 0.08 * m;
            let piv_r = (0.12 * m).clamp(2.0, 20.0);
            let clear = piv.max(len - piv).hypot(reach) + 0.05 * m;      // the head can swing without touching the bar
            let post = if s.mount == "fixed" { 0.0 } else { 0.25 * m };
            let bar_z = tb + post + if s.mount == "gimbal" { 0.18 * m } else { 0.0 };
            let zp = bar_z + arm_t + clear;
            let mut p = vec![];
            if s.mount != "hinge" { p.push(turned("metal_post", TRIM, &[(0.02 * m, tb - 0.5), (0.22 * m, tb - 0.5), (0.22 * m, tb + post + 0.5), (0.02 * m, tb + post + 0.5)], 28)); }
            if s.mount == "gimbal" { p.push(turned("metal_turntable", TRIM, &[(0.02 * m, tb + post), (0.55 * m, tb + post), (0.6 * m, tb + post + 0.05 * m), (0.6 * m, bar_z + 0.5), (0.02 * m, bar_z + 0.5)], 40)); }
            let pan = Xf::turn([0.0, 0.0, s.pan]);
            let mut y = vec![slab("metal_yoke", TRIM, 2.0 * gap + 2.0 * arm_t, 0.5 * m, bar_z - if s.mount == "hinge" { 0.0 } else { 0.5 }, bar_z + arm_t, 0.1 * m)];
            if s.mount == "hinge" { y[0] = slab("metal_yoke", TRIM, 2.0 * gap + 2.0 * arm_t, 0.5 * m, tb - 0.5, bar_z + arm_t, 0.1 * m); }
            for sx in [-1.0, 1.0] {
                let x = sx * (gap + arm_t / 2.0);
                let arm = Part::loft("metal_yoke_arm", TRIM, &[(cut_rect(arm_t, 0.5 * m, 0.08 * m), bar_z + arm_t * 0.5), (cut_rect(arm_t, 0.5 * m, 0.08 * m), zp + 0.25 * m)]);
                y.push(put(arm, &Xf::shift([x, 0.0, 0.0])));
                let f = Frame { o: [0.0, 0.0, zp], x: [0.0, 1.0, 0.0], y: [0.0, 0.0, 1.0], z: [sx, 0.0, 0.0] };
                y.push(Part::rod("metal_pivot", TRIM, f, piv_r, side - 0.12 * m, gap + arm_t + 0.6 * piv_r, 24));
                y.push(Part::ring("metal_knob", TRIM, f, &[(0.3 * piv_r, gap + arm_t), (1.8 * piv_r, gap + arm_t), (1.8 * piv_r, gap + arm_t + 1.1 * piv_r), (0.3 * piv_r, gap + arm_t + 1.1 * piv_r)], 16));
            }
            p.extend(y.into_iter().map(|q| put(q, &pan)));
            let at = Xf::shift([0.0, 0.0, zp]).after(&pan).after(&Xf::turn([-s.tilt, 0.0, 0.0])).after(&Xf::shift([0.0, 0.0, -piv]));
            (at, p)
        }
    };
    // the base, fixed through itself
    let mut base = vec![if s.head == "box" || s.head == "panel" || s.mount != "fixed" { slab("metal_base", TRIM, base_w + 0.3 * m, 0.9 * m.max(0.5 * base_w), 0.0, tb, 0.15 * m) } else { turned("metal_base", TRIM, &[(0.02 * m, 0.0), (0.85 * m, 0.0), (0.85 * m, 0.7 * tb), (0.75 * m, tb), (0.02 * m, tb)], 48) }];
    fix(&s.fix, &mut base, true).map_err(|e| vec![format!("base: {e}")])?;
    parts.extend(base);
    parts.extend(mount_parts);
    parts.extend(head.into_iter().map(|q| put(q, &head_xf)));
    // the housing goes first, so that it takes the item's own material
    let i = parts.iter().position(|q| q.name == "body_housing").unwrap();
    let hsg = parts.remove(i);
    parts.insert(0, hsg);
    let ports = glands.into_iter().map(|(name, at, dir)| Port::new(&name, head_xf.p(at), head_xf.dir(dir), 0.4 * gl)).collect();
    let mut made = finish(parts, ports, vec![])?;
    made.report["shines"] = json!(head_xf.dir([0.0, 0.0, 1.0]).map(|v| (v * 1000.0).round() / 1000.0));
    Ok(made)
}

pub fn help() -> Value {
    json!({"name": "lamp", "role": "sub_assembly", "makes": "a lamp: head on a mount on a fixed base, with a cable gland at the back (port cable)", "units": "mm; lies on z = 0, shines along +z, so on a wall it shines out of it",
        "fields": {"size": "head across (needed); [width, height] for box and panel", "head": HEADS.join(", "), "mount": "fixed, hinge (tilt), gimbal (tilt and pan), arm (tilt and pan)",
            "tilt": "degrees up (+) or down (-)", "cables": "1 or 2 glands (ports cable, cable2)", "pan": "degrees left or right", "fix": "bolts (default) or screws through the base"},
        "plug a cable in": "a run point {\"port\": \"<item>_cable\"}", "example": {"size": 90, "head": "can", "mount": "hinge", "tilt": -15}})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_head_on_every_mount_is_closed_and_has_a_cable_port() {
        for h in HEADS { for m in MOUNTS {
            let size = if h == "box" { json!([120, 80]) } else { json!(90) };
            let tilt = if m == "fixed" { 0.0 } else { -20.0 };
            let pan = if m == "gimbal" || m == "arm" { 25.0 } else { 0.0 };
            let s: Spec = serde_json::from_value(json!({"size": size, "head": h, "mount": m, "tilt": tilt, "pan": pan})).unwrap();
            let made = make(&s).unwrap_or_else(|e| panic!("{h} {m}: {e:?}"));
            assert_eq!(made.parts[0].name, "body_housing");
            assert_eq!(made.ports.len(), 1);
            assert!(made.parts.iter().any(|p| p.name.starts_with("light_")));
            let lo = bounds(&made.parts).0;
            assert!(lo[2] > -0.6, "{h} {m}: reaches into the wall {lo:?}");
        } }
        let s: Spec = serde_json::from_value(json!({"size": 90, "mount": "fixed", "tilt": 10})).unwrap();
        assert!(make(&s).err().unwrap()[0].contains("cannot tilt"));
    }
}
