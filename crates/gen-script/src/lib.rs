//! Generators written in Rhai. A script in `scripts/<name>.rhai` holds a generator's rules (what fits, how parts
//! are laid out, what it refuses); this crate gives it the geometry kernels from `shape` and runs the same checks as
//! every other generator. Scripts are read on every call, so a rule changes without a rebuild.
//!
//! A script defines `fn help()` (a map: makes, fields, example, places; `moves`, the reason, if its
//! parts move on each other and must not be merged into one skin) and `fn make(s)`, which reads the spec map `s`
//! and returns a `model()`. It refuses a spec with `throw "why"` or `throw ["why", "and why"]`.
use rhai::{Array, Dynamic, Engine, EvalAltResult, Map, Scope, AST};
use serde_json::{json, Value};
use shape::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// Where the scripts are: every folder of `GEN3D_SCRIPTS` (split at `;`, the first that has a name wins), else `scripts`
/// next to the program, else the source tree's.
pub fn dirs() -> Vec<PathBuf> {
    if let Ok(d) = std::env::var("GEN3D_SCRIPTS") { return d.split(';').filter(|x| !x.is_empty()).map(PathBuf::from).collect(); }
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("scripts"))).filter(|d| d.is_dir()) { return vec![d]; }
    vec![PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts"))]
}
pub fn names() -> Vec<String> {
    let mut v: Vec<String> = dirs().iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".rhai")).map(str::to_string)).filter(|n| !n.starts_with('_')).collect();
    v.sort(); v.dedup();
    v
}
pub fn is_script(name: &str) -> bool { names().iter().any(|n| n == name) }

/// What a script builds: parts, places that swing (like a lid), sites to put things on, extra report.
#[derive(Clone, Default)]
pub struct Model { parts: Vec<Part>, frames: Vec<(String, Xf)>, sites: Vec<Site>, motions: Vec<csg::Motion>, ports: Vec<Port>, report: Map }

/// What another generator made, in a script's hands: it is moved and turned whole, then placed in the model under a name.
#[derive(Clone)]
pub struct Child { parts: Vec<Part>, sites: Vec<Site>, ports: Vec<Port>, motions: Vec<csg::Motion>, gen: String }
impl Child {
    fn of(m: Made) -> Child { let gen = m.report["gen"].as_str().unwrap_or("").to_string(); Child { parts: m.parts, sites: m.sites, ports: m.ports, motions: m.motions, gen } }
    fn apply(&self, x: &Xf) -> Child {
        let mut c = self.clone();
        for p in &mut c.parts { for v in &mut p.v { *v = x.p(*v); } }
        for s in &mut c.sites { s.at = x.after(&s.at); }
        for q in &mut c.ports { q.pos = x.p(q.pos); q.dir = x.dir(q.dir); }
        for m in &mut c.motions { m.o = x.p(m.o); m.axis = unit(x.dir(m.axis)); }
        c
    }
    fn mirrored(&self, origin: V3, normal: V3) -> Child {
        let mut c = self.clone();
        for p in &mut c.parts { *p = poly::mirror_part(p, origin, normal); }
        for s in &mut c.sites {
            let t = poly::mirror_point(s.at.t, origin, normal);
            let z = unit(poly::mirror_dir(s.at.z, normal));
            let y = unit(poly::mirror_dir(s.at.y, normal));
            let x = unit(cross(y, z));
            s.at = Xf { x, y, z, t };
        }
        for q in &mut c.ports {
            q.pos = poly::mirror_point(q.pos, origin, normal);
            q.dir = unit(poly::mirror_dir(q.dir, normal));
        }
        for m in &mut c.motions {
            m.o = poly::mirror_point(m.o, origin, normal);
            m.axis = unit(poly::mirror_dir(m.axis, normal));
            if m.turn { let (a, b) = (-m.to, -m.from); m.from = a; m.to = b; }
        }
        c
    }
}
/// How a script reaches the other generators. The program sets it once (`hooks`), because this crate cannot see them:
/// `call(name, spec)` makes any generator, `fit(ask)` picks one for a box (see the program's `compose`).
pub type Call = fn(&str, &Value) -> Result<Made, Vec<String>>;
pub type Fit = fn(&Value) -> Result<Made, Vec<String>>;
static HOOKS: std::sync::OnceLock<(Call, Fit)> = std::sync::OnceLock::new();
pub fn hooks(call: Call, fit: Fit) { let _ = HOOKS.set((call, fit)); }
/// A generator that calls a generator that calls ... stops here.
pub const DEEPEST: usize = 5;
thread_local! { static DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
fn nested(what: &str, f: impl FnOnce(&(Call, Fit)) -> Result<Made, Vec<String>>) -> Result<Child, Box<EvalAltResult>> {
    let h = HOOKS.get().ok_or_else(|| "this program gave the scripts no way to call other generators".to_string())?;
    f(h).map(Child::of).map_err(|e| Box::new(EvalAltResult::ErrorRuntime(Dynamic::from_array(e.into_iter().map(|x| Dynamic::from(format!("{what}: {x}"))).collect()), rhai::Position::NONE)))
}

fn f(d: &Dynamic) -> Result<f64, Box<EvalAltResult>> {
    d.as_float().or_else(|_| d.as_int().map(|i| i as f64)).map_err(|t| format!("a number was wanted, not {t}").into())
}
fn v3(a: &Array) -> Result<V3, Box<EvalAltResult>> {
    if a.len() != 3 { return Err(format!("a point is [x, y, z], not {} numbers", a.len()).into()); }
    Ok([f(&a[0])?, f(&a[1])?, f(&a[2])?])
}
fn arr(v: V3) -> Array { v.iter().map(|x| Dynamic::from_float(*x)).collect() }
fn pts2(a: &Array) -> Result<Vec<[f64; 2]>, Box<EvalAltResult>> {
    a.iter().map(|p| { let p = p.clone().into_array().map_err(|t| format!("a 2D point is [x, y], not {t}"))?; if p.len() != 2 { return Err("a 2D point is [x, y]".into()); } Ok([f(&p[0])?, f(&p[1])?]) }).collect()
}
fn pts3(a: &Array) -> Result<Vec<V3>, Box<EvalAltResult>> {
    a.iter().map(|p| v3(&p.clone().into_array().map_err(|t| format!("a point is [x, y, z], not {t}"))?)).collect()
}
/// Material names live as long as the program; the same name is kept once.
fn leak(name: &str) -> &'static str {
    static NAMES: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
    let mut g = NAMES.lock().unwrap();
    *g.get_or_insert_with(HashMap::new).entry(name.to_string()).or_insert_with(|| Box::leak(name.to_string().into_boxed_str()))
}
fn moved(p: &Part, x: &Xf) -> Part { let mut q = p.clone(); for v in &mut q.v { *v = x.p(*v); } q }
/// A box as a loft, every edge rounded: bevel is the radius of the top and bottom edges, corner of the upright ones (at
/// least the bevel, so no edge is one flat 45-degree cut among round ones, which reads as a seam).
fn slab(name: &str, m: Material, w: f64, d: f64, h: f64, corner: f64, bevel: f64) -> Part {
    let art = shape::style::get();
    let (b, steps) = art.slab_bevel(bevel, h.min(w).min(d));
    if b <= 1e-6 { return Part::loft(name, m, &[(cut_rect(w, d, corner), 0.0), (cut_rect(w, d, corner), h)]); }
    let c = corner.max(1.2 * b);
    let q: Vec<(f64, f64)> = (0..=steps).map(|k| { let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64; (b * (1.0 - a.sin()), b * (1.0 - a.cos())) }).collect();
    let ring = |i: f64| if matches!(art, shape::style::ArtStyle::Styled) { cut_rect(w - 2.0 * i, d - 2.0 * i, c - i) } else { round_rect(w - 2.0 * i, d - 2.0 * i, c - i) };
    let mut rings: Vec<(Vec<[f64; 2]>, f64)> = q.iter().map(|&(i, z)| (ring(i), z)).collect();
    rings.extend(q.iter().rev().map(|&(i, z)| (ring(i), h - z)));
    Part::loft(name, m, &rings)
}

fn engine() -> Engine {
    let mut e = Engine::new();
    e.set_max_operations(50_000_000).set_max_call_levels(64).set_max_expr_depths(128, 64);
    e.register_type_with_name::<Material>("Material").register_type_with_name::<Part>("Part").register_type_with_name::<Model>("Model");
    // materials: the scene repaints the first part with the item's material and the rest with its trim
    e.register_fn("mat", |n: &str, c: Array, metal: Dynamic, rough: Dynamic| -> Result<Material, Box<EvalAltResult>> { Ok(Material::new(leak(n), v3(&c)?, f(&metal)?, f(&rough)?)) });
    // the same, and what it is made of: that decides its grain, its wear and what shows where the wear goes through
    e.register_fn("mat", |n: &str, c: Array, metal: Dynamic, rough: Dynamic, of: &str| -> Result<Material, Box<EvalAltResult>> {
        shape::materials::recipe(of).map_err(|e| format!("mat {n}: {e}"))?;
        Ok(Material::new(leak(n), v3(&c)?, f(&metal)?, f(&rough)?).of(leak(of)))
    });
    e.register_fn("glow", |n: &str, c: Array, k: Dynamic| -> Result<Material, Box<EvalAltResult>> { Ok(Material::glow(leak(n), v3(&c)?, f(&k)?)) });
    e.register_fn("fitting", || FITTING);
    e.register_fn("screw_steel", || SCREW);
    e.register_fn("art_style", || shape::style::get().as_str().to_string());
    e.register_fn("detail_level", || shape::quality::detail_level());
    // solids; every one is closed, with UVs at the engine's texel density
    e.register_fn("slab", |n: &str, m: Material, w: Dynamic, d: Dynamic, h: Dynamic, corner: Dynamic, bevel: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let (w, d, h) = (f(&w)?, f(&d)?, f(&h)?);
        if w <= 0.0 || d <= 0.0 || h <= 0.0 { return Err(format!("slab {n}: size must be above 0, not {w} x {d} x {h}").into()); }
        Ok(slab(n, m, w, d, h, f(&corner)?, f(&bevel)?))
    });
    // a plain box between two corners, sharp edges, 12 triangles: pressed steel, plates, bars (a slab's rounded ends cost 200)
    e.register_fn("block", |n: &str, m: Material, lo: Array, hi: Array| -> Result<Part, Box<EvalAltResult>> {
        let (a, b) = (v3(&lo)?, v3(&hi)?);
        if (0..3).any(|k| b[k] - a[k] <= 1e-6) { return Err(format!("block {n}: the second corner must be above the first on every axis, not {a:?} to {b:?}").into()); }
        let v: Vec<V3> = (0..8).map(|i| [if i & 1 == 0 { a[0] } else { b[0] }, if i & 2 == 0 { a[1] } else { b[1] }, if i & 4 == 0 { a[2] } else { b[2] }]).collect();
        Ok(Part::from_tris(n, m, v, vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]]))
    });
    e.register_fn("loft", |n: &str, m: Material, rings: Array| -> Result<Part, Box<EvalAltResult>> {
        let mut r = vec![];
        for q in rings { let q = q.into_array().map_err(|t| format!("loft {n}: a ring is [outline, z], not {t}"))?; if q.len() != 2 { return Err(format!("loft {n}: a ring is [outline, z]").into()); }
            r.push((pts2(&q[0].clone().into_array().map_err(|t| format!("loft {n}: an outline is a list of [x, y], not {t}"))?)?, f(&q[1])?)); }
        if r.len() < 2 || r.iter().any(|x| x.0.len() != r[0].0.len() || x.0.len() < 3) { return Err(format!("loft {n}: two or more outlines, each with the same number of points (3 or more)").into()); }
        Ok(Part::loft(n, m, &r))
    });
    e.register_fn("rod", |n: &str, m: Material, a: Array, b: Array, r: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let (a, b, r) = (v3(&a)?, v3(&b)?, f(&r)?);
        let l = len(sub(b, a));
        if l < 1e-6 || r <= 0.0 { return Err(format!("rod {n}: its ends must differ and its radius be above 0").into()); }
        Ok(Part::rod(n, m, Frame::at(a, sub(b, a)), r, 0.0, l, round_sides(r)))
    });
    e.register_fn("lathe", |n: &str, m: Material, o: Array, axis: Array, outline: Array| -> Result<Part, Box<EvalAltResult>> {
        let o2: Vec<(f64, f64)> = pts2(&outline)?.into_iter().map(|p| (p[0], p[1])).collect();
        if o2.len() < 3 || o2.iter().any(|p| p.0 < 0.0) { return Err(format!("lathe {n}: an outline of 3 or more [radius, height], radius 0 or more").into()); }
        let big = o2.iter().map(|p| p.0).fold(0.0, f64::max);
        // the engine's rings never close on the axis: a point on it becomes a hair-thin bore
        let o2: Vec<(f64, f64)> = o2.into_iter().map(|p| (p.0.max((0.03 * big).max(0.2)), p.1)).collect();
        // sides enough that a facet strays under 0.15 mm from the true circle (a 660 mm tyre read as a polygon at 64)
        let sides = (std::f64::consts::PI / (1.0 - 0.15 / big.max(0.2)).clamp(-1.0, 1.0).acos()).ceil() as usize;
        Ok(Part::ring(n, m, Frame::at(v3(&o)?, v3(&axis)?), &o2, sides.clamp(16, 192)))
    });
    // the same solids with the number of sides said by the script: a room's pipework is seen from metres away and is made of
    // hundreds of round things, so its scripts ask for fewer sides than a part seen close needs
    e.register_fn("rod", |n: &str, m: Material, a: Array, b: Array, r: Dynamic, sides: i64| -> Result<Part, Box<EvalAltResult>> {
        let (a, b, r) = (v3(&a)?, v3(&b)?, f(&r)?);
        let l = len(sub(b, a));
        if l < 1e-6 || r <= 0.0 { return Err(format!("rod {n}: its ends must differ and its radius be above 0").into()); }
        Ok(Part::rod(n, m, Frame::at(a, sub(b, a)), r, 0.0, l, sides.clamp(3, 192) as usize))
    });
    e.register_fn("lathe", |n: &str, m: Material, o: Array, axis: Array, outline: Array, sides: i64| -> Result<Part, Box<EvalAltResult>> {
        let o2: Vec<(f64, f64)> = pts2(&outline)?.into_iter().map(|p| (p[0], p[1])).collect();
        if o2.len() < 3 || o2.iter().any(|p| p.0 < 0.0) { return Err(format!("lathe {n}: an outline of 3 or more [radius, height], radius 0 or more").into()); }
        let big = o2.iter().map(|p| p.0).fold(0.0, f64::max);
        let o2: Vec<(f64, f64)> = o2.into_iter().map(|p| (p.0.max((0.03 * big).max(0.2)), p.1)).collect();
        Ok(Part::ring(n, m, Frame::at(v3(&o)?, v3(&axis)?), &o2, sides.clamp(3, 192) as usize))
    });
    e.register_fn("tube", |n: &str, m: Material, p: Array, r: Dynamic, sides: i64| -> Result<Part, Box<EvalAltResult>> {
        let (p, r) = (pts3(&p)?, f(&r)?);
        if p.len() < 2 || r <= 0.0 { return Err(format!("tube {n}: two or more points and a radius above 0").into()); }
        if p.windows(2).any(|w| len(sub(w[1], w[0])) < 1e-6) { return Err(format!("tube {n}: two points in a row are the same").into()); }
        Ok(Part::sweep(n, m, &frames(&p), sides.clamp(3, 192) as usize, None, |_, _| r))
    });
    e.register_fn("loop_tube", |n: &str, m: Material, p: Array, r: Dynamic, sides: i64| -> Result<Part, Box<EvalAltResult>> {
        let (p, r) = (pts3(&p)?, f(&r)?);
        if p.len() < 3 || r <= 0.0 { return Err(format!("loop_tube {n}: three or more points round a loop and a radius above 0").into()); }
        if (0..p.len()).any(|i| len(sub(p[(i + 1) % p.len()], p[i])) < 1e-6) { return Err(format!("loop_tube {n}: two points in a row are the same (the first is not repeated at the end)").into()); }
        Ok(Part::loop_tube(n, m, &p, sides.clamp(3, 192) as usize, r))
    });
    e.register_fn("ball", |n: &str, m: Material, c: Array, r: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let r = f(&r)?;
        if r <= 0.0 { return Err(format!("ball {n}: radius must be above 0").into()); }
        let sides = round_sides(r);
        let k = quality::steps((sides / 2).max(12), r, std::f64::consts::PI);
        let o: Vec<(f64, f64)> = (0..=k).map(|i| { let a = std::f64::consts::PI * i as f64 / k as f64; ((r * a.sin()).max(0.03 * r), -r * a.cos()) }).collect();
        Ok(Part::ring(n, m, Frame::at(v3(&c)?, [0.0, 0.0, 1.0]), &o, sides))
    });
    e.register_fn("tube", |n: &str, m: Material, p: Array, r: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let (p, r) = (pts3(&p)?, f(&r)?);
        if p.len() < 2 || r <= 0.0 { return Err(format!("tube {n}: two or more points and a radius above 0").into()); }
        if p.windows(2).any(|w| len(sub(w[1], w[0])) < 1e-6) { return Err(format!("tube {n}: two points in a row are the same").into()); }
        Ok(Part::sweep(n, m, &frames(&p), round_sides(r), None, |_, _| r))
    });
    e.register_fn("loop_tube", |n: &str, m: Material, p: Array, r: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let (p, r) = (pts3(&p)?, f(&r)?);
        if p.len() < 3 || r <= 0.0 { return Err(format!("loop_tube {n}: three or more points round a loop and a radius above 0").into()); }
        if (0..p.len()).any(|i| len(sub(p[(i + 1) % p.len()], p[i])) < 1e-6) { return Err(format!("loop_tube {n}: two points in a row are the same (the first is not repeated at the end)").into()); }
        Ok(Part::loop_tube(n, m, &p, round_sides(r), r))
    });
    // K1: extrude an arbitrary (concave OK) 2D polygon with zero or more inner holes along +Z
    e.register_fn("extrude", |n: &str, m: Material, outer: Array, h: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        poly::extrude_poly(n, m, &pts2(&outer)?, &[], f(&h)?).map_err(|e| e.into())
    });
    e.register_fn("extrude", |n: &str, m: Material, outer: Array, holes: Array, h: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let mut hs = Vec::with_capacity(holes.len());
        for q in holes {
            let arr = q.into_array().map_err(|t| format!("extrude {n}: each hole is a list of [x, y], not {t}"))?;
            hs.push(pts2(&arr)?);
        }
        poly::extrude_poly(n, m, &pts2(&outer)?, &hs, f(&h)?).map_err(|e| e.into())
    });
    e.register_fn("fillet_poly", |pts: Array, r: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let out = poly::fillet_poly(&pts2(&pts)?, f(&r)?, 4).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(out.into_iter().map(|q| Dynamic::from_array(vec![Dynamic::from_float(q[0]), Dynamic::from_float(q[1])])).collect())
    });
    e.register_fn("fillet_poly", |pts: Array, r: Dynamic, steps: i64| -> Result<Array, Box<EvalAltResult>> {
        let out = poly::fillet_poly(&pts2(&pts)?, f(&r)?, steps.max(1) as usize).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(out.into_iter().map(|q| Dynamic::from_array(vec![Dynamic::from_float(q[0]), Dynamic::from_float(q[1])])).collect())
    });
    e.register_fn("extrude_beveled", |n: &str, m: Material, outer: Array, h: Dynamic, bevel: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        poly::extrude_beveled(n, m, &pts2(&outer)?, &[], f(&h)?, f(&bevel)?).map_err(|e| e.into())
    });
    e.register_fn("extrude_beveled", |n: &str, m: Material, outer: Array, holes: Array, h: Dynamic, bevel: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let mut hs = Vec::with_capacity(holes.len());
        for q in holes {
            let arr = q.into_array().map_err(|t| format!("extrude_beveled {n}: each hole is a list of [x, y], not {t}"))?;
            hs.push(pts2(&arr)?);
        }
        poly::extrude_beveled(n, m, &pts2(&outer)?, &hs, f(&h)?, f(&bevel)?).map_err(|e| e.into())
    });
    // K2: sweep an arbitrary (concave OK) 2D cross-section along a 3D path (open or closed) with planar miter corners
    e.register_fn("profile_sweep", |n: &str, m: Material, section: Array, path: Array, closed: bool| -> Result<Part, Box<EvalAltResult>> {
        poly::profile_sweep(n, m, &pts2(&section)?, &pts3(&path)?, closed).map_err(|e| e.into())
    });
    // K3: loft arbitrary 2D sections along arbitrarily oriented 3D frames: each ring is [origin3, tangent3, outline2d]
    e.register_fn("loft_frames", |n: &str, m: Material, rings: Array, caps: bool| -> Result<Part, Box<EvalAltResult>> {
        let mut out = Vec::with_capacity(rings.len());
        for q in rings {
            let a = q.into_array().map_err(|t| format!("loft_frames {n}: each ring is [origin, z_dir, outline], not {t}"))?;
            if a.len() != 3 { return Err(format!("loft_frames {n}: each ring is [origin, z_dir, outline]").into()); }
            let o = v3(&a[0].clone().into_array().map_err(|t| format!("loft_frames {n}: origin is [x, y, z], not {t}"))?)?;
            let z = v3(&a[1].clone().into_array().map_err(|t| format!("loft_frames {n}: z_dir is [x, y, z], not {t}"))?)?;
            let sec = pts2(&a[2].clone().into_array().map_err(|t| format!("loft_frames {n}: outline is [[x, y], ...], not {t}"))?)?;
            out.push((Frame::at(o, z), sec));
        }
        poly::loft_frames(n, m, &out, caps).map_err(|e| e.into())
    });
    // Hollow round tube exposing Part::sweep's built-in wall support
    e.register_fn("hollow_tube", |n: &str, m: Material, p: Array, r: Dynamic, wall: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let (p, r, w) = (pts3(&p)?, f(&r)?, f(&wall)?);
        if p.len() < 2 || r <= 0.0 || w <= 0.0 || w >= r { return Err(format!("hollow_tube {n}: 2+ points, radius > 0, and 0 < wall < radius").into()); }
        if p.windows(2).any(|q| len(sub(q[1], q[0])) < 1e-6) { return Err(format!("hollow_tube {n}: two points in a row are the same").into()); }
        Ok(Part::sweep(n, m, &frames(&p), round_sides(r), Some(w), |_, _| r))
    });
    e.register_fn("hollow_tube", |n: &str, m: Material, p: Array, r: Dynamic, wall: Dynamic, sides: i64| -> Result<Part, Box<EvalAltResult>> {
        let (p, r, w) = (pts3(&p)?, f(&r)?, f(&wall)?);
        if p.len() < 2 || r <= 0.0 || w <= 0.0 || w >= r { return Err(format!("hollow_tube {n}: 2+ points, radius > 0, and 0 < wall < radius").into()); }
        if p.windows(2).any(|q| len(sub(q[1], q[0])) < 1e-6) { return Err(format!("hollow_tube {n}: two points in a row are the same").into()); }
        Ok(Part::sweep(n, m, &frames(&p), sides.clamp(3, 192) as usize, Some(w), |_, _| r))
    });
    // K6: convex plane-clipped organic faceted solid (boulders, cliffs, foliage lobes, sacks)
    e.register_fn("faceted_solid", |n: &str, m: Material, size_xyz: Array, planes: i64, seed: i64, flat_bottom: bool| -> Result<Part, Box<EvalAltResult>> {
        organic::faceted_solid(n, m, v3(&size_xyz)?, planes.max(6) as usize, seed.max(0) as u64, flat_bottom).map_err(|e| e.into())
    });
    // K7: tapered tubular branch sweep & multi-branch skeleton
    e.register_fn("tapered_tube", |n: &str, m: Material, p: Array, radii: Array, sides: i64| -> Result<Part, Box<EvalAltResult>> {
        let rs: Vec<f64> = radii.iter().map(f).collect::<Result<_, _>>()?;
        organic::tapered_tube(n, m, &pts3(&p)?, &rs, sides.clamp(3, 64) as usize).map_err(|e| e.into())
    });
    e.register_fn("branch_skeleton", |n: &str, m: Material, branches: Array, sides: i64| -> Result<Array, Box<EvalAltResult>> {
        let mut parsed = Vec::with_capacity(branches.len());
        for b in branches {
            let pair = b.into_array().map_err(|t| format!("branch_skeleton {n}: each branch is [pts3, radii], not {t}"))?;
            if pair.len() != 2 { return Err(format!("branch_skeleton {n}: each branch is [pts3, radii]").into()); }
            let p = pts3(&pair[0].clone().into_array().map_err(|t| format!("branch_skeleton {n}: pts3 must be an array, not {t}"))?)?;
            let r_arr = pair[1].clone().into_array().map_err(|t| format!("branch_skeleton {n}: radii must be an array, not {t}"))?;
            let r: Vec<f64> = r_arr.iter().map(f).collect::<Result<_, _>>()?;
            parsed.push((p, r));
        }
        let parts = organic::branch_skeleton(n, m, &parsed, sides.clamp(3, 64) as usize).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(parts.into_iter().map(Dynamic::from).collect())
    });
    // K8: thickened catenary/pinned cloth sheets (tents, tarps, awnings, rain covers)
    e.register_fn("drape_sheet", |n: &str, m: Material, grid_arr: Array, thickness: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let mut grid = Vec::with_capacity(grid_arr.len());
        for row_d in grid_arr {
            let row = row_d.into_array().map_err(|t| format!("drape_sheet {n}: each grid row is an array of [x, y, z], not {t}"))?;
            grid.push(pts3(&row)?);
        }
        organic::drape_sheet(n, m, &grid, f(&thickness)?).map_err(|e| e.into())
    });
    e.register_fn("drape_canopy", |n: &str, m: Material, corners_arr: Array, nu: i64, nv: i64, sag: Dynamic, crease: Dynamic, thickness: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let cs = pts3(&corners_arr)?;
        if cs.len() != 4 { return Err(format!("drape_canopy {n}: corners must have 4 [x, y, z] points, got {}", cs.len()).into()); }
        organic::drape_canopy(n, m, [cs[0], cs[1], cs[2], cs[3]], nu.max(2) as usize, nv.max(2) as usize, f(&sag)?, f(&crease)?, f(&thickness)?).map_err(|e| e.into())
    });
    // XPBD cloth & soft-body simulation (crates/shape/src/cloth.rs)
    let parse_pins = |arr: &Array, who: &str| -> Result<Vec<(usize, usize)>, Box<EvalAltResult>> {
        let mut out = Vec::with_capacity(arr.len());
        for q in arr {
            let p = q.clone().into_array().map_err(|t| format!("{who}: pin must be [u, v], not {t}"))?;
            if p.len() != 2 { return Err(format!("{who}: pin must be [u, v]").into()); }
            out.push((f(&p[0])?.max(0.0).round() as usize, f(&p[1])?.max(0.0).round() as usize));
        }
        Ok(out)
    };
    let parse_capsules = |arr: &Array, who: &str| -> Result<Vec<cloth::ClothCapsule>, Box<EvalAltResult>> {
        let mut out = Vec::with_capacity(arr.len());
        for q in arr {
            let c = q.clone().into_array().map_err(|t| format!("{who}: capsule must be [a3, b3, r], not {t}"))?;
            if c.len() != 3 { return Err(format!("{who}: capsule must be [a3, b3, r]").into()); }
            let a = v3(&c[0].clone().into_array().map_err(|t| format!("{who}: capsule a3 must be [x,y,z], not {t}"))?)?;
            let b = v3(&c[1].clone().into_array().map_err(|t| format!("{who}: capsule b3 must be [x,y,z], not {t}"))?)?;
            out.push(cloth::ClothCapsule { a, b, r: f(&c[2])? });
        }
        Ok(out)
    };
    let parse_boxes = |arr: &Array, who: &str| -> Result<Vec<cloth::ClothBox>, Box<EvalAltResult>> {
        let mut out = Vec::with_capacity(arr.len());
        for q in arr {
            let b = q.clone().into_array().map_err(|t| format!("{who}: box must be [lo3, hi3], not {t}"))?;
            if b.len() != 2 { return Err(format!("{who}: box must be [lo3, hi3]").into()); }
            let lo = v3(&b[0].clone().into_array().map_err(|t| format!("{who}: box lo3 must be [x,y,z], not {t}"))?)?;
            let hi = v3(&b[1].clone().into_array().map_err(|t| format!("{who}: box hi3 must be [x,y,z], not {t}"))?)?;
            out.push(cloth::ClothBox { lo, hi });
        }
        Ok(out)
    };
    let parse_floor = |d: &Dynamic| -> Result<Option<f64>, Box<EvalAltResult>> {
        if d.is_unit() { Ok(None) } else { Ok(Some(f(d)?)) }
    };
    e.register_fn("sim_cloth_sheet", move |n: &str, m: Material, grid_arr: Array, pins_arr: Array, caps_arr: Array, boxes_arr: Array, floor_d: Dynamic, slack: Dynamic, gravity: Dynamic, wind_arr: Array, bend_stiff: Dynamic, iters: Dynamic, thickness: Dynamic, seed: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let mut grid = Vec::with_capacity(grid_arr.len());
        for row_d in grid_arr {
            let row = row_d.into_array().map_err(|t| format!("sim_cloth_sheet {n}: grid row must be array of [x,y,z], not {t}"))?;
            grid.push(pts3(&row)?);
        }
        let pins = parse_pins(&pins_arr, n)?;
        let caps = parse_capsules(&caps_arr, n)?;
        let boxes = parse_boxes(&boxes_arr, n)?;
        let floor_z = parse_floor(&floor_d)?;
        cloth::sim_cloth_sheet(n, m, &grid, &pins, &caps, &boxes, floor_z, f(&slack)?, f(&gravity)?, v3(&wind_arr)?, f(&bend_stiff)?, f(&iters)?.max(1.0).round() as usize, f(&thickness)?, f(&seed)?.max(0.0).round() as u64).map_err(|e| e.into())
    });
    e.register_fn("sim_cloth_canopy", move |n: &str, m: Material, corners_arr: Array, nu: Dynamic, nv: Dynamic, pin_mode: &str, caps_arr: Array, boxes_arr: Array, floor_d: Dynamic, slack: Dynamic, wind_arr: Array, iters: Dynamic, thickness: Dynamic, seed: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let cs = pts3(&corners_arr)?;
        if cs.len() != 4 { return Err(format!("sim_cloth_canopy {n}: corners must have 4 [x,y,z] points, got {}", cs.len()).into()); }
        let caps = parse_capsules(&caps_arr, n)?;
        let boxes = parse_boxes(&boxes_arr, n)?;
        let floor_z = parse_floor(&floor_d)?;
        cloth::sim_cloth_canopy(n, m, [cs[0], cs[1], cs[2], cs[3]], f(&nu)?.max(2.0).round() as usize, f(&nv)?.max(2.0).round() as usize, pin_mode, &caps, &boxes, floor_z, f(&slack)?, v3(&wind_arr)?, f(&iters)?.max(1.0).round() as usize, f(&thickness)?, f(&seed)?.max(0.0).round() as u64).map_err(|e| e.into())
    });
    e.register_fn("sim_cloth_bag", |n: &str, m: Material, length: Dynamic, width: Dynamic, height: Dynamic, nu: Dynamic, nv: Dynamic, seed: Dynamic, upright: bool| -> Result<Part, Box<EvalAltResult>> {
        cloth::sim_cloth_bag(n, m, f(&length)?, f(&width)?, f(&height)?, f(&nu)?.max(4.0).round() as usize, f(&nv)?.max(4.0).round() as usize, f(&seed)?.max(0.0).round() as u64, upright).map_err(|e| e.into())
    });
    // Photorealistic botanical trees & volumetric 3D foliage (crates/shape/src/foliage.rs)
    e.register_fn("fluted_branch", |n: &str, m: Material, p: Array, radii: Array, flare: Dynamic, flutes: Dynamic, twist: Dynamic, furrow: Dynamic, sides: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let rs: Vec<f64> = radii.iter().map(f).collect::<Result<_, _>>()?;
        foliage::fluted_branch(n, m, &pts3(&p)?, &rs, f(&flare)?, f(&flutes)?.max(0.0).round() as usize, f(&twist)?, f(&furrow)?, f(&sides)?.max(4.0).round() as usize).map_err(|e| e.into())
    });
    e.register_fn("realistic_deciduous_tree", |n: &str, m_bark: Material, m_d: Material, m_m: Material, m_s: Material, height: Dynamic, canopy_r: Dynamic, detail: Dynamic, seed: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let parts = foliage::realistic_deciduous_tree(n, m_bark, m_d, m_m, m_s, f(&height)?, f(&canopy_r)?, f(&detail)?.round() as i32, f(&seed)?.max(0.0).round() as u64).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(parts.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("realistic_conifer_tree", |n: &str, m_bark: Material, m_d: Material, m_m: Material, m_t: Material, height: Dynamic, canopy_r: Dynamic, detail: Dynamic, seed: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let parts = foliage::realistic_conifer_tree(n, m_bark, m_d, m_m, m_t, f(&height)?, f(&canopy_r)?, f(&detail)?.round() as i32, f(&seed)?.max(0.0).round() as u64).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(parts.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("realistic_stump", |n: &str, m_bark: Material, m_heart: Material, height: Dynamic, radius: Dynamic, detail: Dynamic, seed: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let parts = foliage::realistic_stump(n, m_bark, m_heart, f(&height)?, f(&radius)?, f(&detail)?.round() as i32, f(&seed)?.max(0.0).round() as u64).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(parts.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("join", |ps: Array| -> Result<Part, Box<EvalAltResult>> {
        let ps: Vec<Part> = ps.into_iter().map(|p| p.try_cast::<Part>().ok_or_else(|| "join takes a list of parts".to_string())).collect::<Result<_, _>>()?;
        if ps.is_empty() { return Err("join: no parts".into()); }
        csg::join(&ps).map_err(|e| e.into())
    });
    e.register_fn("cut", |p: Part, cs: Array| -> Result<Part, Box<EvalAltResult>> {
        let cs: Vec<Part> = cs.into_iter().map(|p| p.try_cast::<Part>().ok_or_else(|| "cut takes a list of parts".to_string())).collect::<Result<_, _>>()?;
        csg::cut(&p, &cs).map_err(|e| e.into())
    });
    // broken lips and worn dips on one flat face: relief(part, seed, #{at: [x, y, z], limit: n, lips: [#{mm, size, within?, amount?, edges?: [[x0, y0, z0], [x1, y1, z1]]}]})
    e.register_fn("relief", |p: Part, seed: Dynamic, how: Map| -> Result<Part, Box<EvalAltResult>> {
        let need = |m: &Map, k: &str| m.get(k).cloned().ok_or_else(|| format!("relief {}: it needs {k}", p.name));
        for k in how.keys() { if !["at", "limit", "lips"].contains(&k.as_str()) { return Err(format!("relief {}: no setting named {k}; it takes at, limit and lips", p.name).into()); } }
        let list = |d: Dynamic, what: &str| d.try_cast::<Array>().ok_or_else(|| format!("relief {}: {what} is a list", p.name));
        let at = v3(&list(need(&how, "at")?, "at")?)?;
        let limit = f(&need(&how, "limit")?)?;
        let mut lips = vec![];
        for l in list(need(&how, "lips")?, "lips")? {
            let l = l.try_cast::<Map>().ok_or_else(|| format!("relief {}: each entry of lips is #{{mm, size, ...}}", p.name))?;
            for k in l.keys() { if !["mm", "size", "within", "amount", "edges"].contains(&k.as_str()) { return Err(format!("relief {}: a lip has no setting named {k}; it takes mm, size, within, amount and edges", p.name).into()); } }
            let edges = match l.get("edges") { None => None, Some(b) => { let b = list(b.clone(), "edges")?; if b.len() != 2 { return Err(format!("relief {}: edges is a box, [[x0, y0, z0], [x1, y1, z1]]", p.name).into()); }
                Some((v3(&list(b[0].clone(), "a corner of edges")?)?, v3(&list(b[1].clone(), "a corner of edges")?)?)) } };
            lips.push(relief::Lip { mm: f(&need(&l, "mm")?)?, size: f(&need(&l, "size")?)?, within: l.get("within").map(f).transpose()?, amount: l.get("amount").map(f).transpose()?.unwrap_or(1.0), edges });
        }
        relief::relief(&p, f(&seed)? as u64, at, limit.max(0.0) as usize, &lips).map_err(|e| e.into())
    });
    // moving parts
    e.register_fn("moved", |p: &mut Part, d: Array| -> Result<Part, Box<EvalAltResult>> { Ok(moved(p, &Xf::shift(v3(&d)?))) });
    e.register_fn("turned", |p: &mut Part, o: Array, axis: Array, deg: Dynamic| -> Result<Part, Box<EvalAltResult>> { Ok(moved(p, &Xf::about(v3(&o)?, v3(&axis)?, f(&deg)?))) });
    e.register_fn("mirrored", |p: &mut Part, axis: Array| -> Result<Part, Box<EvalAltResult>> { Ok(poly::mirror_part(p, [0.0; 3], v3(&axis)?)) });
    e.register_fn("mirrored", |p: &mut Part, o: Array, axis: Array| -> Result<Part, Box<EvalAltResult>> { Ok(poly::mirror_part(p, v3(&o)?, v3(&axis)?)) });
    e.register_fn("named", |p: &mut Part, n: &str| { let mut q = p.clone(); q.name = n.into(); q });
    e.register_get("name", |p: &mut Part| p.name.clone());
    e.register_fn("bounds", |p: &mut Part| { let (a, b) = p.bounds(); vec![Dynamic::from_array(arr(a)), Dynamic::from_array(arr(b))] });
    // steps along an arc of radius r through `degrees`, where the script would use n: the global quality decides
    e.register_fn("arc_steps", |n: i64, r: Dynamic, degrees: Dynamic| -> Result<i64, Box<EvalAltResult>> { Ok(quality::steps(n.max(1) as usize, f(&r)?, f(&degrees)?.to_radians()) as i64) });
    // vectors, for the rules
    e.register_fn("turn_point", |p: Array, o: Array, axis: Array, deg: Dynamic| -> Result<Array, Box<EvalAltResult>> { Ok(arr(Xf::about(v3(&o)?, v3(&axis)?, f(&deg)?).p(v3(&p)?))) });
    e.register_fn("vadd", |a: Array, b: Array| -> Result<Array, Box<EvalAltResult>> { Ok(arr(add(v3(&a)?, v3(&b)?))) });
    e.register_fn("vsub", |a: Array, b: Array| -> Result<Array, Box<EvalAltResult>> { Ok(arr(sub(v3(&a)?, v3(&b)?))) });
    e.register_fn("vmul", |a: Array, k: Dynamic| -> Result<Array, Box<EvalAltResult>> { Ok(arr(mul(v3(&a)?, f(&k)?))) });
    e.register_fn("vlen", |a: Array| -> Result<f64, Box<EvalAltResult>> { Ok(len(v3(&a)?)) });
    e.register_fn("vunit", |a: Array| -> Result<Array, Box<EvalAltResult>> { Ok(arr(unit(v3(&a)?))) });
    e.register_fn("vdot", |a: Array, b: Array| -> Result<f64, Box<EvalAltResult>> { Ok(dot(v3(&a)?, v3(&b)?)) });
    e.register_fn("vcross", |a: Array, b: Array| -> Result<Array, Box<EvalAltResult>> { Ok(arr(cross(v3(&a)?, v3(&b)?))) });
    e.register_fn("num", |d: Dynamic| f(&d));
    // the model
    e.register_fn("model", Model::default);
    e.register_fn("add", |m: &mut Model, p: Part| m.parts.push(p));
    e.register_fn("add", |m: &mut Model, ps: Array| -> Result<(), Box<EvalAltResult>> { for p in ps { m.parts.push(p.try_cast::<Part>().ok_or_else(|| "add takes a part or a list of parts".to_string())?); } Ok(()) });
    e.register_fn("site", |m: &mut Model, n: &str, normal: Array, middle: Array, size: Array| -> Result<(), Box<EvalAltResult>> {
        let s = pts2(&vec![Dynamic::from_array(size)])?[0];
        m.sites.push(Site::new(n, v3(&normal)?, v3(&middle)?, s)); Ok(())
    });
    // a place that swings: things put "to" it are given as if it had not turned
    e.register_fn("swing", |m: &mut Model, n: &str, o: Array, axis: Array, deg: Dynamic| -> Result<(), Box<EvalAltResult>> {
        let x = Xf::about(v3(&o)?, v3(&axis)?, f(&deg)?);
        for s in m.sites.iter_mut().filter(|s| s.name == n || s.name.starts_with(&format!("{n}_"))) { s.at = x.after(&s.at); }
        m.frames.push((n.into(), x)); Ok(())
    });
    // what turns or slides against the rest, and how far, counted from where it is now: refused when it would cut into anything
    let motion = |turn: bool| move |m: &mut Model, ps: Array, o: Array, axis: Array, from: Dynamic, to: Dynamic| -> Result<(), Box<EvalAltResult>> {
        let parts = ps.into_iter().map(|p| {
            if let Some(s) = p.clone().try_cast::<String>() { Ok(s) }
            else if let Some(part) = p.try_cast::<Part>() { Ok(part.name) }
            else { Err("a motion takes a list of parts or part names that move".to_string()) }
        }).collect::<Result<_, _>>()?;
        m.motions.push(csg::Motion { parts, turn, o: v3(&o)?, axis: v3(&axis)?, from: f(&from)?, to: f(&to)? }); Ok(())
    };
    e.register_fn("turns", motion(true));
    e.register_fn("slides", motion(false));
    // Drain any child motion groups whose parts all start with "<prefix>." and return their part names so a parent can fold them into one unified pivot.
    e.register_fn("take_motion_parts", |m: &mut Model, prefix: &str| -> Array {
        let pfx = format!("{prefix}.");
        let mut drained = Vec::new();
        let mut keep = Vec::with_capacity(m.motions.len());
        for mo in m.motions.drain(..) {
            if !mo.parts.is_empty() && mo.parts.iter().all(|n| n.starts_with(&pfx)) {
                for n in mo.parts { drained.push(Dynamic::from(n)); }
            } else {
                keep.push(mo);
            }
        }
        m.motions = keep;
        drained
    });
    // other generators: gen("lever", #{..}) makes one, fit(#{kind, box, style, seed}) lets the program choose one for a box
    e.register_type_with_name::<Child>("Child");
    e.register_fn("gen", |name: &str, spec: Map| -> Result<Child, Box<EvalAltResult>> {
        let v = wholes(&rhai::serde::from_dynamic::<Value>(&Dynamic::from_map(spec)).map_err(|x| x.to_string())?);
        nested(name, |h| (h.0)(name, &v))
    });
    e.register_fn("fit", |ask: Map| -> Result<Child, Box<EvalAltResult>> {
        let v = wholes(&rhai::serde::from_dynamic::<Value>(&Dynamic::from_map(ask)).map_err(|x| x.to_string())?);
        nested("fit", |h| (h.1)(&v))
    });
    e.register_fn("moved", |c: &mut Child, d: Array| -> Result<Child, Box<EvalAltResult>> { Ok(c.apply(&Xf::shift(v3(&d)?))) });
    e.register_fn("turned", |c: &mut Child, o: Array, axis: Array, deg: Dynamic| -> Result<Child, Box<EvalAltResult>> { Ok(c.apply(&Xf::about(v3(&o)?, v3(&axis)?, f(&deg)?))) });
    e.register_fn("mirrored", |c: &mut Child, axis: Array| -> Result<Child, Box<EvalAltResult>> { Ok(c.mirrored([0.0; 3], v3(&axis)?)) });
    e.register_fn("mirrored", |c: &mut Child, o: Array, axis: Array| -> Result<Child, Box<EvalAltResult>> { Ok(c.mirrored(v3(&o)?, v3(&axis)?)) });
    // lays a thing made on the floor (z up) against a face: its z along `normal`, its origin at `middle`; on a wall its y points up
    e.register_fn("faced", |c: &mut Child, normal: Array, middle: Array| -> Result<Child, Box<EvalAltResult>> { Ok(c.apply(&Xf { t: v3(&middle)?, ..Xf::face(v3(&normal)?) })) });
    e.register_fn("bounds", |c: &mut Child| { let (a, b) = bounds(&c.parts); vec![Dynamic::from_array(arr(a)), Dynamic::from_array(arr(b))] });
    // every part of the child that has the material of that name takes this one
    e.register_fn("painted", |c: &mut Child, name: &str, m: Material| { let mut c = c.clone(); for p in &mut c.parts { if p.material.name == name { p.material = m; } } c });
    e.register_get("gen", |c: &mut Child| c.gen.clone());
    e.register_fn("sites", |c: &mut Child| -> Array { c.sites.iter().map(|s| Dynamic::from(s.name.clone())).collect() });
    e.register_fn("ports", |c: &mut Child| -> Array { c.ports.iter().map(|s| Dynamic::from(s.name.clone())).collect() });
    let site_to_map = |s: &Site| -> Map {
        let mut out = Map::new();
        out.insert("name".into(), Dynamic::from(s.name.clone()));
        out.insert("at".into(), Dynamic::from_array(arr(s.at.t)));
        out.insert("x".into(), Dynamic::from_array(arr(s.at.x)));
        out.insert("y".into(), Dynamic::from_array(arr(s.at.y)));
        out.insert("z".into(), Dynamic::from_array(arr(s.at.z)));
        out.insert("size".into(), Dynamic::from_array(vec![Dynamic::from_float(s.size[0]), Dynamic::from_float(s.size[1])]));
        out
    };
    let port_to_map = |p: &Port| -> Map {
        let mut out = Map::new();
        out.insert("name".into(), Dynamic::from(p.name.clone()));
        out.insert("pos".into(), Dynamic::from_array(arr(p.pos)));
        out.insert("dir".into(), Dynamic::from_array(arr(p.dir)));
        out.insert("kind".into(), Dynamic::from(p.kind.clone()));
        out.insert("size".into(), Dynamic::from_float(p.size));
        out.insert("gender".into(), Dynamic::from(p.gender.clone()));
        out.insert("radius".into(), Dynamic::from_float(p.radius));
        out
    };
    e.register_fn("site_info", move |m: &mut Model, name: &str| -> Result<Map, Box<EvalAltResult>> {
        m.sites.iter().find(|s| s.name == name).map(site_to_map).ok_or_else(|| format!("model has no site {name}; sites: {:?}", m.sites.iter().map(|s| &s.name).collect::<Vec<_>>()).into())
    });
    e.register_fn("port_info", move |m: &mut Model, name: &str| -> Result<Map, Box<EvalAltResult>> {
        m.ports.iter().find(|p| p.name == name).map(port_to_map).ok_or_else(|| format!("model has no port {name}; ports: {:?}", m.ports.iter().map(|p| &p.name).collect::<Vec<_>>()).into())
    });
    e.register_fn("site_info", move |c: &mut Child, name: &str| -> Result<Map, Box<EvalAltResult>> {
        c.sites.iter().find(|s| s.name == name).map(site_to_map).ok_or_else(|| format!("child {} has no site {name}; sites: {:?}", c.gen, c.sites.iter().map(|s| &s.name).collect::<Vec<_>>()).into())
    });
    e.register_fn("port_info", move |c: &mut Child, name: &str| -> Result<Map, Box<EvalAltResult>> {
        c.ports.iter().find(|p| p.name == name).map(port_to_map).ok_or_else(|| format!("child {} has no port {name}; ports: {:?}", c.gen, c.ports.iter().map(|p| &p.name).collect::<Vec<_>>()).into())
    });
    fn place_child(m: &mut Model, n: &str, c: Child) {
        for mut p in c.parts { p.name = format!("{n}.{}", p.name); m.parts.push(p); }
        for mut s in c.sites { s.name = format!("{n}.{}", s.name); m.sites.push(s); }
        for mut q in c.ports { q.name = format!("{n}.{}", q.name); m.ports.push(q); }
        for mut mo in c.motions { mo.parts = mo.parts.into_iter().map(|pn| format!("{n}.{pn}")).collect(); m.motions.push(mo); }
    }
    fn snap_child(m: &mut Model, n: &str, c: Child, child_port: &str, host_port: &str, roll_deg: f64) -> Result<(), Box<EvalAltResult>> {
        let cp = c.ports.iter().find(|p| p.name == child_port).ok_or_else(|| format!("snap {n}: child {} has no port {child_port}; ports: {:?}", c.gen, c.ports.iter().map(|p| &p.name).collect::<Vec<_>>()))?.clone();
        let hp = m.ports.iter().find(|p| p.name == host_port).ok_or_else(|| format!("snap {n}: host has no port {host_port}; ports: {:?}", m.ports.iter().map(|p| &p.name).collect::<Vec<_>>()))?.clone();
        if !cp.kind.is_empty() && !hp.kind.is_empty() && cp.kind != hp.kind {
            return Err(format!("snap {n}: port kind mismatch: child {child_port} is {} but host {host_port} is {}", cp.kind, hp.kind).into());
        }
        if (cp.gender == "male" && hp.gender == "male") || (cp.gender == "female" && hp.gender == "female") {
            return Err(format!("snap {n}: port gender conflict: both {child_port} and {host_port} are {}", cp.gender).into());
        }
        let target_dir = mul(hp.dir, -1.0);
        let mut rot = Xf::align_dirs(cp.dir, target_dir);
        if roll_deg.abs() > 1e-9 { rot = Xf::about([0.0; 3], hp.dir, roll_deg).after(&rot); }
        let t = sub(hp.pos, rot.dir(cp.pos));
        let xf = Xf { t, ..rot };
        place_child(m, n, c.apply(&xf));
        Ok(())
    }
    fn on_site_child(m: &mut Model, n: &str, c: Child, host_site: &str, opts: &Map) -> Result<(), Box<EvalAltResult>> {
        let hs = m.sites.iter().find(|s| s.name == host_site).ok_or_else(|| format!("on_site {n}: host has no site {host_site}; sites: {:?}", m.sites.iter().map(|s| &s.name).collect::<Vec<_>>()))?.clone();
        for k in opts.keys() {
            if !["pos", "offset", "roll", "sink", "child_site"].contains(&k.as_str()) {
                return Err(format!("on_site {n}: unknown option {k}; takes pos, offset, roll, sink, child_site").into());
            }
        }
        let pos = match opts.get("pos") {
            None => [0.5, 0.5],
            Some(d) => {
                let a = d.clone().into_array().map_err(|t| format!("on_site {n}: pos is [u, v], not {t}"))?;
                if a.len() != 2 { return Err(format!("on_site {n}: pos is [u, v]").into()); }
                [f(&a[0])?, f(&a[1])?]
            }
        };
        let offset = match opts.get("offset") {
            None => [0.0, 0.0, 0.0],
            Some(d) => v3(&d.clone().into_array().map_err(|t| format!("on_site {n}: offset is [dx, dy, dz], not {t}"))?)?,
        };
        let roll = match opts.get("roll") { None => 0.0, Some(d) => f(d)? };
        let sink = match opts.get("sink") { None => 0.0, Some(d) => f(d)? };
        let u = (pos[0] - 0.5) * hs.size[0] + offset[0];
        let v = (pos[1] - 0.5) * hs.size[1] + offset[1];
        let w = offset[2] - sink;
        let target_t = add(hs.at.t, add(mul(hs.at.x, u), add(mul(hs.at.y, v), mul(hs.at.z, w))));
        let mut h = Xf { t: target_t, ..hs.at };
        if roll.abs() > 1e-9 { h = Xf::about(target_t, hs.at.z, roll).after(&h); }
        let xf = if let Some(cs_dyn) = opts.get("child_site") {
            let cs_name = cs_dyn.to_string();
            let cs = c.sites.iter().find(|s| s.name == cs_name).ok_or_else(|| format!("on_site {n}: child {} has no site {cs_name}; sites: {:?}", c.gen, c.sites.iter().map(|s| &s.name).collect::<Vec<_>>()))?;
            let h_flip = Xf { x: mul(h.x, -1.0), y: h.y, z: mul(h.z, -1.0), t: h.t };
            h_flip.after(&cs.at.inverse())
        } else {
            h
        };
        place_child(m, n, c.apply(&xf));
        Ok(())
    }
    // the child's parts, sites, ports and motions join the model as "<name>.<theirs>", so a parent's parent can still address them
    e.register_fn("place", place_child);
    e.register_fn("snap", |m: &mut Model, n: &str, c: Child, cp: &str, hp: &str| -> Result<(), Box<EvalAltResult>> { snap_child(m, n, c, cp, hp, 0.0) });
    e.register_fn("snap", |m: &mut Model, n: &str, c: Child, cp: &str, hp: &str, roll: Dynamic| -> Result<(), Box<EvalAltResult>> { snap_child(m, n, c, cp, hp, f(&roll)?) });
    e.register_fn("on_site", |m: &mut Model, n: &str, c: Child, hs: &str| -> Result<(), Box<EvalAltResult>> { on_site_child(m, n, c, hs, &Map::new()) });
    e.register_fn("on_site", |m: &mut Model, n: &str, c: Child, hs: &str, opts: Map| -> Result<(), Box<EvalAltResult>> { on_site_child(m, n, c, hs, &opts) });
    // a number from 0 to 1 that depends only on the seed and k: the k-th throw of that seed
    e.register_fn("dice", |seed: Dynamic, k: Dynamic| -> Result<f64, Box<EvalAltResult>> {
        let mut z = ((f(&seed)? as u64).wrapping_mul(0x9E3779B97F4A7C15) ^ (f(&k)? as u64).wrapping_mul(0xD1B54A32D192ED03)).wrapping_add(0x9E3779B97F4A7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        Ok(((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64)
    });
    // where something plugs in and which way it faces: a radius, or what fits it, #{kind, size, gender?, radius?}
    e.register_fn("port", |m: &mut Model, n: &str, pos: Array, dir: Array, what: Dynamic| -> Result<(), Box<EvalAltResult>> {
        let mut p = Port::new(n, v3(&pos)?, unit(v3(&dir)?), 0.0);
        if let Some(w) = what.read_lock::<Map>() {
            p.kind = w.get("kind").map(|k| k.to_string()).ok_or_else(|| format!("port {n}: a kind is needed (flange, gland, cable, shaft, ...)"))?;
            p.size = w.get("size").map(f).transpose()?.ok_or_else(|| format!("port {n}: a nominal size is needed"))?;
            p.gender = w.get("gender").map(|k| k.to_string()).unwrap_or_else(|| "sym".into());
            if !["male", "female", "sym"].contains(&p.gender.as_str()) { return Err(format!("port {n}: gender is male, female or sym, not {}", p.gender).into()); }
            p.radius = w.get("radius").map(f).transpose()?.unwrap_or(p.size / 2.0);
        } else { p.radius = f(&what)?; }
        m.ports.push(p); Ok(())
    });
    e.register_fn("report", |m: &mut Model, k: &str, v: Dynamic| { m.report.insert(k.into(), v); });
    e
}

fn refusal(e: Box<EvalAltResult>, name: &str) -> Vec<String> {
    match *e {
        EvalAltResult::ErrorRuntime(v, _) => match v.clone().into_array() {
            Ok(a) => a.into_iter().map(|x| x.to_string()).collect(),
            Err(_) => vec![v.to_string()],
        },
        // the scripts' kernels refuse with their own words; anything else is a fault in the script
        EvalAltResult::ErrorInFunctionCall(_, _, inner, _) => refusal(inner, name),
        other => vec![format!("generator fault in {name}.rhai, please report: {other}")],
    }
}
fn load(name: &str) -> Result<(Engine, AST), Vec<String>> {
    let file = format!("{name}.rhai");
    let p = dirs().into_iter().map(|d| d.join(&file)).find(|p| p.is_file()).ok_or_else(|| vec![format!("there is no script generator {name}")])?;
    let src = std::fs::read_to_string(&p).map_err(|e| vec![format!("there is no script generator {name} ({}: {e})", p.display())])?;
    let mut e = engine();
    let mut all = rhai::module_resolvers::ModuleResolversCollection::new();
    for d in dirs() { all.push(rhai::module_resolvers::FileModuleResolver::new_with_path(d)); }
    e.set_module_resolver(all);
    let ast = e.compile(&src).map_err(|x| vec![format!("generator fault in {name}.rhai, please report: {x}")])?;
    Ok((e, ast))
}
/// JSON numbers all become floats, so a script never mixes whole and decimal numbers by accident.
fn floats(v: &Value) -> Value {
    match v { Value::Number(n) => json!(n.as_f64().unwrap_or(0.0)), Value::Array(a) => Value::Array(a.iter().map(floats).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), floats(x))).collect()), x => x.clone() }
}
/// The other way, for a spec a script hands to a Rust generator: a script's numbers are all floats, and Rust's counts and
/// seeds refuse 4.0. A whole number goes as a whole number (a Rust float field takes that too).
fn wholes(v: &Value) -> Value {
    match v { Value::Number(n) => match n.as_f64() { Some(x) if x.fract() == 0.0 && x.abs() < 9e15 => json!(x as i64), _ => v.clone() }, Value::Array(a) => Value::Array(a.iter().map(wholes).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), wholes(x))).collect()), x => x.clone() }
}
pub fn help(name: &str) -> Value {
    let got = load(name).and_then(|(e, ast)| e.call_fn::<Map>(&mut Scope::new(), &ast, "help", ()).map_err(|x| refusal(x, name)));
    match got.and_then(|m| rhai::serde::from_dynamic::<Value>(&Dynamic::from_map(m)).map_err(|x| vec![x.to_string()])) {
        Ok(mut v) => { v["name"] = json!(name); v["script"] = json!(format!("scripts/{name}.rhai")); v }
        Err(e) => json!({"name": name, "makes": "(broken script)", "errors": e}),
    }
}
/// Whether this script's parts move on each other: such an item keeps its parts apart.
pub fn moves(name: &str) -> bool { is_script(name) && !help(name)["moves"].is_null() }
pub fn make(name: &str, spec: &Value) -> Result<Made, Vec<String>> {
    let deep = DEPTH.with(|d| d.get());
    if deep >= DEEPEST { return Err(vec![format!("{name} would be generator {} inside generator: the limit is {DEEPEST} (does one call itself?)", deep + 1)]); }
    let (e, ast) = load(name)?;
    let s = rhai::serde::to_dynamic(floats(spec)).map_err(|x| vec![x.to_string()])?;
    if !s.is_map() { return Err(vec!["the spec must be an object".into()]); }
    DEPTH.with(|d| d.set(deep + 1));
    let got = e.call_fn::<Model>(&mut Scope::new(), &ast, "make", (s,));
    DEPTH.with(|d| d.set(deep));
    let m = got.map_err(|x| refusal(x, name))?;
    if m.parts.is_empty() { return Err(vec![format!("generator fault in {name}.rhai, please report: it made nothing")]); }
    for x in &m.motions {
        if let Some((a, b, at, vol)) = csg::strikes(&m.parts, x).map_err(|e| vec![format!("generator fault in {name}.rhai, please report: {e}")])? {
            return Err(vec![format!("generator fault in {name}.rhai, please report: {a} cuts into {b} by {vol:.0} mm3 after {} {at:.0} {}", if x.turn { "turning" } else { "sliding" }, if x.turn { "degrees" } else { "mm" })]);
        }
    }
    let typed: Vec<Value> = m.ports.iter().filter(|p| !p.kind.is_empty()).map(|p| json!({"name": p.name, "kind": p.kind, "size": p.size, "gender": p.gender, "pos": p.pos, "dir": p.dir})).collect();
    let mut made = finish(m.parts, m.ports, m.frames)?.with(m.sites);
    made.motions = m.motions;
    if !typed.is_empty() { made.report["connectors"] = json!(typed); }
    for (k, v) in m.report { if let Ok(j) = rhai::serde::from_dynamic::<Value>(&v) { made.report[k.as_str()] = j; } }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ok(name: &str, spec: Value) -> Made { make(name, &spec).unwrap_or_else(|e| panic!("{name}: {e:?}")) }
    #[test]
    fn every_script_has_help_and_its_example_is_made() {
        for n in names() {
            let h = help(&n);
            assert!(h.get("errors").is_none(), "{n}: {h}");
            // a script that calls other generators needs the program around it: its example is made by the program in crates/gen3d/tests/examples.rs
            match make(&n, &h["example"]) { Ok(_) => {} Err(e) if e.iter().any(|x| x.contains("no way to call other generators")) => {} Err(e) => panic!("{n}: {e:?}") }
        }
    }
    #[test]
    fn a_hinged_panel_swings_about_its_hinge_and_refuses_what_cannot_be() {
        let s = |open: f64, side: &str| json!({"size": [300, 400], "thickness": 18, "hinge": side, "open": open});
        let shut = ok("hinged_panel", s(0.0, "left"));
        let open = ok("hinged_panel", s(90.0, "left"));
        let leaf = |m: &Made| m.parts.iter().find(|p| p.name == "leaf").unwrap().bounds();
        let (a, b) = (leaf(&shut), leaf(&open));
        // shut it lies in the frame's plane; at 90 degrees it stands out to the front (-y) by about its width
        assert!(a.1[1] - a.0[1] < 30.0, "{a:?}");
        assert!(b.0[1] < -280.0, "{b:?}");
        for side in ["right", "top", "bottom"] { ok("hinged_panel", s(60.0, side)); }
        assert!(make("hinged_panel", &s(200.0, "left")).is_err());
        assert!(make("hinged_panel", &json!({"size": [300, 400], "thickness": 18, "hinge": "middle"})).is_err());
        assert!(make("hinged_panel", &json!({"size": [300, 400], "thickness": 18, "colour": "red"})).is_err());
    }
    /// every door opens all the way with nothing cutting into anything (the leaf's barrels cut into the frame of 27 doors in 59)
    #[test]
    fn a_moving_part_that_cuts_into_another_is_a_fault() {
        for side in ["left", "right", "top", "bottom"] { for kn in [2, 5] {
            ok("hinged_panel", json!({"size": [348, 1408], "thickness": 33, "hinge": side, "knuckles": kn, "open": 40}));
        } }
        let cube = |n: &str, x: f64| { let mut p = slab(n, FITTING, 10.0, 10.0, 10.0, 0.0, 0.0); for v in &mut p.v { v[0] += x; } p };
        let parts = [cube("a", 0.0), cube("b", 30.0)];
        let go = |turn, axis, to| csg::strikes(&parts, &csg::Motion { parts: vec!["a".into()], turn, o: [15.0, 0.0, 0.0], axis, from: 0.0, to }).unwrap();
        assert!(go(false, [1.0, 0.0, 0.0], 20.0).is_none(), "they only touch");
        assert!(go(false, [1.0, 0.0, 0.0], 25.0).is_some_and(|x| x.0 == "a" && x.1 == "b"));
        assert!(go(true, [0.0, 0.0, 1.0], 90.0).is_none());
        assert!(go(true, [0.0, 0.0, 1.0], 180.0).is_some());
        assert!(csg::strikes(&parts, &csg::Motion { parts: vec!["c".into()], turn: true, o: [0.0; 3], axis: [0.0, 0.0, 1.0], from: 0.0, to: 9.0 }).is_err());
    }
    /// the barrels of a hinge run on each other: a gap of a millimetre or more reads as a break in it
    #[test]
    fn hinge_barrels_have_no_gap_between_them() {
        for (w, h) in [(150, 300), (300, 600), (900, 2000)] {
            let m = ok("hinged_panel", json!({"size": [w, h], "thickness": 18, "hinge": "left", "open": 35}));
            let mut z: Vec<(f64, f64)> = m.parts.iter().filter(|p| p.name.contains("knuckle")).map(|p| { let (a, b) = p.bounds(); (a[2], b[2]) }).collect();
            z.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(z.len() > 2);
            for k in z.windows(2) { let gap = k[1].0 - k[0].1; assert!(gap > 0.0 && gap < 1.0, "{w} x {h}: a gap of {gap:.2} mm"); }
        }
    }
    /// the joins do not shear the texture: along every tube V is a millimetre a millimetre (Manifold's own collapse
    /// left the UVs of a tenth of this frame slanted, kaykayyali/gen3d#1)
    #[test]
    fn a_welded_frame_keeps_its_texture_true() {
        let mut nodes = serde_json::Map::new();
        for (c, x, y) in [("fl", -1.0, -1.0), ("fr", 1.0, -1.0), ("br", 1.0, 1.0), ("bl", -1.0, 1.0)] {
            nodes.insert(c.into(), json!([181.0 * x, 244.0 * y, 0])); nodes.insert(format!("m{c}"), json!([179.23 * x, 240.51 * y, 560.04])); nodes.insert(format!("t{c}"), json!([178.0 * x, 239.0 * y, 924]));
        }
        let mut tubes = vec![];
        for (a, b) in [("fl", "fr"), ("fr", "br"), ("br", "bl"), ("bl", "fl")] {
            tubes.extend([json!([a, format!("m{a}")]), json!([format!("m{a}"), format!("t{a}")]), json!([format!("t{a}"), format!("t{b}")]), json!([format!("m{a}"), format!("m{b}")])]);
        }
        let m = ok("tube_frame", json!({"nodes": nodes, "tubes": tubes, "radius": 10.8}));
        let p = &m.parts[0];
        let (mut all, mut bent) = (0.0, 0.0);
        for (t, uv) in p.t.iter().zip(&p.uv) {
            let q = t.map(|i| p.v[i as usize]);
            let (e, f) = (sub(q[1], q[0]), sub(q[2], q[0]));
            let z = cross(e, f);
            if len(z) < 20.0 { continue; }
            let (a, b) = ((uv[1][1] - uv[0][1]) * UV_TILE_MM, (uv[2][1] - uv[0][1]) * UV_TILE_MM);
            let g = mul(add(mul(cross(f, z), a), mul(cross(z, e), b)), 1.0 / dot(z, z));
            all += len(z); if (len(g) - 1.0).abs() > 0.05 { bent += len(z); }
        }
        assert!(bent < 0.02 * all, "{:.1}% of the frame has a sheared texture", 100.0 * bent / all);
        // merged with its weld beads: neighbours meet in the layout or are a seam apart, never a hair (that cut the tubes in strips)
        let (whole, left, _) = shape::csg::merge(m.parts.clone());
        assert!(left.is_empty() && whole.len() == 1, "{} parts, {left:?} left", whole.len());
        let p = &whole[0];
        let mut edge: HashMap<(u32, u32), [[f64; 2]; 2]> = HashMap::new();
        for (t, u) in p.t.iter().zip(&p.uv) { for k in 0..3 { edge.insert((t[k], t[(k + 1) % 3]), [u[k], u[(k + 1) % 3]]); } }
        let hairs = edge.iter().filter(|(&(a, b), u)| edge.get(&(b, a)).is_some_and(|w| {
            let d = (0..2).map(|k| (u[k][0] - w[1 - k][0]).hypot(u[k][1] - w[1 - k][1])).fold(0.0, f64::max) * UV_TILE_MM;
            d > 1e-6 && d < 0.15
        })).count();
        assert!(hairs * 200 < edge.len(), "{hairs} of {} edges miss by a hair", edge.len());
    }
    #[test]
    fn a_tube_frame_is_one_closed_solid_through_every_node() {
        let m = ok("tube_frame", json!({"nodes": {"a": [0, 0, 0], "b": [400, 0, 0], "c": [400, 0, 400], "d": [0, 0, 400]},
            "tubes": [["a", "b"], ["b", "c"], ["c", "d"], ["d", "a"], ["a", "c"]], "radius": 12, "bend": 40}));
        let frame = m.parts.iter().find(|p| p.name == "frame").unwrap();
        assert!(frame.faults().is_empty() && frame.volume() > 0.0);
        let (lo, hi) = frame.bounds();
        assert!(lo[0] < -10.0 && hi[0] > 410.0 && hi[2] > 410.0, "{lo:?} {hi:?}");
        assert!(make("tube_frame", &json!({"nodes": {"a": [0, 0, 0]}, "tubes": [["a", "z"]], "radius": 10})).is_err());
    }
    #[test]
    fn phase2_rhai_kernels_and_arch_kit_produce_closed_solids() {
        let mut e = engine();
        let mut all = rhai::module_resolvers::ModuleResolversCollection::new();
        for d in dirs() { all.push(rhai::module_resolvers::FileModuleResolver::new_with_path(d)); }
        e.set_module_resolver(all);
        let src = r#"
            import "_arch" as arch;
            let m = model();
            let st = fitting();
            let holes = [arch::rect2(-800.0, 1500.0, 1100.0, 1400.0), arch::arch2(900.0, 900.0, 1000.0, 1600.0, 8)];
            m.add(arch::wall_with_holes("wall", st, 4000.0, 3200.0, 200.0, holes));
            m.add(arch::trim_run_x("cornice", st, arch::cornice_section(160.0, 220.0), -2000.0, 2000.0, -100.0, 3000.0));
            let col = profile_sweep("col_l", st, arch::ibeam_section(160.0, 180.0, 14.0, 10.0), [[-1900.0, -120.0, 0.0], [-1900.0, -120.0, 3200.0]], false);
            m.add(col);
            m.add(col.mirrored([1.0, 0.0, 0.0]).named("col_r"));
            m.add(hollow_tube("downspout", st, [[1960.0, -140.0, 0.0], [1960.0, -140.0, 3100.0]], 50.0, 6.0, 12));
            m.add(loft_frames("duct", st, [[[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], arch::rect2(0.0, 0.0, 200.0, 140.0)], [[0.0, 200.0, 400.0], [0.0, 1.0, 1.0], arch::rect2(0.0, 0.0, 160.0, 120.0)]], true));
            m = arch::add_bay_ports(m, 4000.0, 3200.0, 200.0);
            m
        "#;
        let m: Model = e.eval(src).expect("rhai phase2 kernels");
        assert_eq!(m.parts.len(), 6);
        assert_eq!(m.ports.len(), 3);
        let made = finish(m.parts, m.ports, m.frames).expect("all phase2 parts closed and valid");
        assert!(made.parts.iter().all(|p| p.faults().is_empty() && p.volume() > 0.0));
    }
    #[test]
    fn rhai_snap_and_on_site_align_ports_sites_and_motions() {
        let e = engine();
        let src = r#"
            let child = model();
            child.add(block("leaf", fitting(), [-50.0, -50.0, 0.0], [50.0, 50.0, 20.0]));
            child.port("in", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "duct", size: 100.0, gender: "male" });
            child.site("back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [100.0, 100.0]);
            child.turns([block("leaf", fitting(), [-50.0, -50.0, 0.0], [50.0, 50.0, 20.0])], [0.0, 0.0, 10.0], [0.0, 0.0, 1.0], 0.0, 90.0);
            child
        "#;
        let cm: Model = e.eval(src).unwrap();
        let child = Child { parts: cm.parts, sites: cm.sites, ports: cm.ports, motions: cm.motions, gen: "test_child".into() };
        let mut scope = Scope::new();
        scope.push("ch", child);
        let ok_snap: Model = e.eval_with_scope(&mut scope, r#"
            let host = model();
            host.add(block("body", fitting(), [-100.0, -100.0, 0.0], [100.0, 100.0, 100.0]));
            host.port("out", [100.0, 0.0, 50.0], [1.0, 0.0, 0.0], #{ kind: "duct", size: 100.0, gender: "female" });
            host.snap("c", ch, "in", "out", 45.0);
            let pi = host.port_info("c.in");
            if vlen(vsub(pi.pos, [100.0, 0.0, 50.0])) > 1e-3 { throw `pos ${pi.pos}`; }
            if vdot(pi.dir, [-1.0, 0.0, 0.0]) < 0.999 { throw `dir ${pi.dir}`; }
            host
        "#).expect("snap with roll");
        assert_eq!(ok_snap.motions.len(), 1);
        assert!(len(sub(ok_snap.motions[0].o, [110.0, 0.0, 50.0])) < 1e-3, "motion pivot {:?}", ok_snap.motions[0].o);
        assert!(dot(ok_snap.motions[0].axis, [1.0, 0.0, 0.0]) > 0.999, "motion axis {:?}", ok_snap.motions[0].axis);
        assert!(e.eval_with_scope::<Model>(&mut scope, r#"
            let host = model();
            host.port("out", [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], #{ kind: "pipe", size: 100.0, gender: "female" });
            host.snap("c", ch, "in", "out");
            host
        "#).is_err(), "kind mismatch must fail");
        assert!(e.eval_with_scope::<Model>(&mut scope, r#"
            let host = model();
            host.port("out", [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], #{ kind: "duct", size: 100.0, gender: "male" });
            host.snap("c", ch, "in", "out");
            host
        "#).is_err(), "gender conflict must fail");
        let ok_site: Model = e.eval_with_scope(&mut scope, r#"
            let host = model();
            host.add(block("wall", fitting(), [-200.0, -50.0, 0.0], [200.0, 50.0, 200.0]));
            host.site("front", [0.0, -1.0, 0.0], [0.0, -50.0, 100.0], [400.0, 200.0]);
            host.on_site("c", ch, "front", #{ pos: [0.25, 0.5], sink: 4.0, child_site: "back" });
            let si = host.site_info("c.back");
            if vlen(vsub(si.at, [-100.0, -46.0, 100.0])) > 1e-3 { throw `site at ${si.at}`; }
            if vdot(si.z, [0.0, 1.0, 0.0]) < 0.999 { throw `site normal ${si.z}`; }
            host
        "#).expect("on_site flush mount");
        let (lo, hi) = ok_site.parts.iter().find(|p| p.name == "c.leaf").unwrap().bounds();
        assert!((hi[1] - (-46.0)).abs() < 1e-3 && (lo[1] - (-66.0)).abs() < 1e-3, "leaf bounds {lo:?}..{hi:?}");
        // Unified motion composition: absorb child motion parts into one parent pivot group
        let unified: Model = e.eval_with_scope(&mut scope, r#"
            let host = model();
            let lid = block("lid", fitting(), [-50.0, -50.0, 20.0], [50.0, 50.0, 40.0]);
            host.add(lid);
            host.place("c", ch);
            let mv = [lid];
            mv.append(host.take_motion_parts("c"));
            host.turns(mv, [0.0, 0.0, 10.0], [0.0, 0.0, 1.0], 0.0, 90.0);
            host
        "#).expect("take_motion_parts unified pivot");
        assert_eq!(unified.motions.len(), 1, "expected 1 unified motion, got {}", unified.motions.len());
        assert_eq!(unified.motions[0].parts, vec!["lid".to_string(), "c.leaf".to_string()]);
    }
    #[test]
    fn rhai_fillet_extrude_beveled_and_hardware_kit_produce_closed_solids() {
        let mut e = engine();
        let mut all = rhai::module_resolvers::ModuleResolversCollection::new();
        for d in dirs() { all.push(rhai::module_resolvers::FileModuleResolver::new_with_path(d)); }
        e.set_module_resolver(all);
        let src = r#"
            import "_hardware" as hw;
            import "_works" as n;
            let m = model();
            let dl = detail_level();
            if dl < 0 || dl > 2 { throw `bad detail_level ${dl}`; }
            let f = fillet_poly([[-60.0, -40.0], [60.0, -40.0], [60.0, 40.0], [-60.0, 40.0]], 10.0, 3);
            m.add(extrude_beveled("bp", n::steel(), f, 16.0, 2.5));
            m.add(hw::bevel_box("bb", n::steel(), [0.0, 0.0, 40.0], 80.0, 60.0, 24.0, 3.0));
            m.add(hw::bolt_washer("bw", n::bright(), [0.0, 0.0, 52.0], [0.0, 0.0, 1.0], 14.0, 8.0));
            m.add(hw::cable_gland("cg", n::brass(), n::bright(), [40.0, 0.0, 40.0], [1.0, 0.0, 0.0], 14.0, 36.0));
            m.add(hw::mount_ear_xy("me", n::steel(), n::bright(), [60.0, 0.0, 0.0], 0.0, 36.0, 42.0, 10.0, true));
            m.add(hw::gusset_yz("gs", n::steel(), [0.0, 30.0, 0.0], 40.0, 40.0, 8.0, 1.5));
            m.add(hw::handle_grip("hg", n::iron(), n::rubber(), [-40.0, 0.0, 40.0], 40.0, 44.0, 8.0));
            m.add(hw::airfoil_blade("af", n::steel(), 40.0, 180.0, 100.0, 56.0, 42.0, 10.0, 30.0, 12.0));
            m
        "#;
        let m: Model = e.eval(src).expect("hardware kit eval");
        let made = finish(m.parts, m.ports, m.frames).expect("all hardware parts valid");
        assert!(made.parts.iter().all(|p| p.faults().is_empty() && p.volume() > 0.0));
    }
}

/// Sides of a round rod, tube or ball of radius r: enough that a facet strays under 0.05 mm from the true circle, so a
/// close-up shows a round silhouette (a 24 mm chair tube at 16 sides read as a polygon in the review close-ups).
fn round_sides(r: f64) -> usize {
    let a = (1.0 - 0.05 / r.max(0.1)).clamp(-1.0, 1.0).acos();
    let base = ((std::f64::consts::PI / a.max(1e-3)).ceil() as usize).clamp(24, 64);
    match shape::style::get().sides_cap(r) {
        Some(cap) => base.min(cap).max(6),
        None => base,
    }
}
