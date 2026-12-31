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
pub struct Model { parts: Vec<Part>, frames: Vec<(String, Xf)>, sites: Vec<Site>, motions: Vec<csg::Motion>, ports: Vec<Port>, separable: Vec<String>, regions: HashMap<String, String>, traces: Vec<AffinityTrace>, report: Map }

/// What another generator made, in a script's hands: it is moved and turned whole, then placed in the model under a name.
#[derive(Clone)]
pub struct Child { parts: Vec<Part>, sites: Vec<Site>, ports: Vec<Port>, motions: Vec<csg::Motion>, separable: Vec<String>, regions: HashMap<String, String>, traces: Vec<AffinityTrace>, gen: String }
impl Child {
    fn of(m: Made) -> Child {
        let gen = m.report["gen"].as_str().unwrap_or("").to_string();
        let separable = m.separables();
        let regions = m.regions();
        Child { parts: m.parts, sites: m.sites, ports: m.ports, motions: m.motions, separable, regions, traces: m.traces, gen }
    }
    fn apply(&self, x: &Xf) -> Child {
        let mut c = self.clone();
        for p in &mut c.parts { for v in &mut p.v { *v = x.p(*v); } }
        for s in &mut c.sites { s.at = x.after(&s.at); }
        for q in &mut c.ports { q.pos = x.p(q.pos); q.dir = x.dir(q.dir); }
        for m in &mut c.motions { m.o = x.p(m.o); m.axis = unit(x.dir(m.axis)); }
        for tr in &mut c.traces {
            tr.world_pos = x.p(tr.world_pos);
            tr.host_dir = unit(x.dir(tr.host_dir));
        }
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
        for tr in &mut c.traces {
            tr.world_pos = poly::mirror_point(tr.world_pos, origin, normal);
            tr.host_dir = unit(poly::mirror_dir(tr.host_dir, normal));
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
    e.register_fn("glow", |n: &str, c: Array, k: Dynamic, of: &str| -> Result<Material, Box<EvalAltResult>> {
        if !of.is_empty() { shape::materials::recipe(of).map_err(|e| format!("glow {n}: {e}"))?; }
        Ok(Material::glow(leak(n), v3(&c)?, f(&k)?).of(leak(of)))
    });
    e.register_fn("mat_lit", |n: &str, c: Array, metal: Dynamic, rough: Dynamic, emissive: Array, strength: Dynamic, of: &str| -> Result<Material, Box<EvalAltResult>> {
        if !of.is_empty() { shape::materials::recipe(of).map_err(|e| format!("mat_lit {n}: {e}"))?; }
        Ok(Material::new(leak(n), v3(&c)?, f(&metal)?, f(&rough)?).lit(v3(&emissive)?, f(&strength)?).of(leak(of)))
    });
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
    let parse_loft_rings = |who: &str, rings: Array| -> Result<Vec<(Frame, Vec<[f64; 2]>)>, Box<EvalAltResult>> {
        let mut out = Vec::with_capacity(rings.len());
        for q in rings {
            let a = q.into_array().map_err(|t| format!("{who}: each ring is [origin, z_dir, outline], not {t}"))?;
            if a.len() != 3 { return Err(format!("{who}: each ring is [origin, z_dir, outline]").into()); }
            let o = v3(&a[0].clone().into_array().map_err(|t| format!("{who}: origin is [x, y, z], not {t}"))?)?;
            let z = v3(&a[1].clone().into_array().map_err(|t| format!("{who}: z_dir is [x, y, z], not {t}"))?)?;
            let sec = pts2(&a[2].clone().into_array().map_err(|t| format!("{who}: outline is [[x, y], ...], not {t}"))?)?;
            out.push((Frame::at(o, z), sec));
        }
        Ok(out)
    };
    e.register_fn("loft_frames", move |n: &str, m: Material, rings: Array, caps: bool| -> Result<Part, Box<EvalAltResult>> {
        let out = parse_loft_rings(n, rings)?;
        poly::loft_frames(n, m, &out, caps).map_err(|e| e.into())
    });
    e.register_fn("loft_frames_ex", move |n: &str, m: Material, rings: Array, caps: bool, end_bevel_mm: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let out = parse_loft_rings(n, rings)?;
        poly::loft_frames_ex(n, m, &out, caps, f(&end_bevel_mm)?).map_err(|e| e.into())
    });
    // P4 manufacturing & optical geometry kernels
    e.register_fn("loft_spline", move |n: &str, m: Material, rings: Array, subdiv: Dynamic, caps: bool| -> Result<Part, Box<EvalAltResult>> {
        let out = parse_loft_rings(n, rings)?;
        poly::loft_spline(n, m, &out, f(&subdiv)?.max(1.0).round() as usize, caps, 0.0).map_err(|e| e.into())
    });
    e.register_fn("loft_spline_beveled", move |n: &str, m: Material, rings: Array, subdiv: Dynamic, caps: bool, end_bevel_mm: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let out = parse_loft_rings(n, rings)?;
        poly::loft_spline(n, m, &out, f(&subdiv)?.max(1.0).round() as usize, caps, f(&end_bevel_mm)?).map_err(|e| e.into())
    });
    e.register_fn("lathe_fluted", |n: &str, m: Material, profile: Array, sides: Dynamic, opts: Map| -> Result<Part, Box<EvalAltResult>> {
        let prof = pts2(&profile)?;
        let flutes = match opts.get("flutes") { Some(d) => f(d)?.max(0.0).round() as usize, None => 12 };
        let depth_mm = match opts.get("depth") { Some(d) => f(d)?, None => 2.5 };
        let mode = opts.get("mode").map(|d| d.to_string()).unwrap_or_else(|| "flute".into());
        let z_range = match opts.get("z_range") {
            Some(d) => {
                let zr = pts2(&vec![d.clone()])?[0];
                zr
            }
            None => {
                let z0 = prof.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
                let z1 = prof.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
                [z0, z1]
            }
        };
        let fade_mm = match opts.get("fade") { Some(d) => f(d)?, None => 6.0 };
        poly::lathe_fluted(n, m, &prof, f(&sides)?.max(16.0).round() as usize, flutes, depth_mm, &mode, z_range, fade_mm).map_err(|e| e.into())
    });
    e.register_fn("punched_shell", |n: &str, m: Material, opts: Map| -> Result<Part, Box<EvalAltResult>> {
        let r_bot = match opts.get("r_bot") { Some(d) => f(d)?, None => 50.0 };
        let r_top = match opts.get("r_top") { Some(d) => f(d)?, None => r_bot };
        let wall_t = match opts.get("wall_t") { Some(d) => f(d)?, None => 3.0 };
        let height = match opts.get("height") { Some(d) => f(d)?, None => 80.0 };
        let sides = match opts.get("sides") { Some(d) => f(d)?.max(24.0).round() as usize, None => 36 };
        let slot_count = match opts.get("slot_count") { Some(d) => f(d)?.max(0.0).round() as usize, None => 0 };
        let slot_w = match opts.get("slot_w") { Some(d) => f(d)?, None => 8.0 };
        let slot_h = match opts.get("slot_h") { Some(d) => f(d)?, None => 20.0 };
        let slot_z = match opts.get("slot_z") { Some(d) => f(d)?, None => height * 0.5 };
        let arched = opts.get("arched").and_then(|d| d.as_bool().ok()).unwrap_or(false);
        poly::punched_shell(n, m, r_bot, r_top, wall_t, height, sides, slot_count, slot_w, slot_h, slot_z, arched).map_err(|e| e.into())
    });
    e.register_fn("fin_bank", |n: &str, m: Material, opts: Map| -> Result<Array, Box<EvalAltResult>> {
        let count = match opts.get("count") { Some(d) => f(d)?.max(1.0).round() as usize, None => 6 };
        let pitch = match opts.get("pitch") { Some(d) => f(d)?, None => 18.0 };
        let length_y = match opts.get("length") { Some(d) => f(d)?, None => 140.0 };
        let height_z = match opts.get("height") { Some(d) => f(d)?, None => 26.0 };
        let root_t = match opts.get("root_t") { Some(d) => f(d)?, None => 6.0 };
        let tip_t = match opts.get("tip_t") { Some(d) => f(d)?, None => 3.0 };
        let root_fillet = match opts.get("root_fillet") { Some(d) => f(d)?, None => 2.5 };
        let tip_bevel = match opts.get("tip_bevel") { Some(d) => f(d)?, None => 1.0 };
        let end_taper_y = match opts.get("end_taper") { Some(d) => f(d)?, None => 16.0 };
        let parts = poly::fin_bank(n, m, count, pitch, length_y, height_z, root_t, tip_t, root_fillet, tip_bevel, end_taper_y)
            .map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(parts.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("mitered_frame", |n: &str, m: Material, kind: &str, dims: Array, loop_pts: Array, closed: bool| -> Result<Part, Box<EvalAltResult>> {
        if dims.len() != 4 {
            return Err(format!("mitered_frame {n}: dims must be [width, depth, thick, lip]").into());
        }
        let d4 = [f(&dims[0])?, f(&dims[1])?, f(&dims[2])?, f(&dims[3])?];
        poly::mitered_frame(n, m, kind, d4, &pts3(&loop_pts)?, closed).map_err(|e| e.into())
    });
    e.register_fn("structural_section", |kind: &str, dims: Array| -> Result<Array, Box<EvalAltResult>> {
        if dims.len() != 4 && dims.len() != 5 {
            return Err(format!("structural_section({kind}): dims must be [h, w, web_t, flange_t] or [h, w, web_t, flange_t, lip_or_chamfer]").into());
        }
        let h = f(&dims[0])?;
        let w = f(&dims[1])?;
        let wt = f(&dims[2])?;
        let ft = f(&dims[3])?;
        let fifth = if dims.len() == 5 {
            f(&dims[4])?
        } else if kind == "lipped_channel" {
            0.16 * h
        } else if kind == "box_chamfer" {
            0.12 * w.min(h)
        } else {
            0.0
        };
        let steps = if quality::detail_level() >= 2 { 3 } else if quality::detail_level() == 1 { 2 } else { 1 };
        let out = poly::structural_section(kind, [h, w, wt, ft, fifth], steps).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(out.into_iter().map(|q| Dynamic::from_array(vec![Dynamic::from_float(q[0]), Dynamic::from_float(q[1])])).collect())
    });
    e.register_fn("structural_section", |kind: &str, dims: Array, steps: i64| -> Result<Array, Box<EvalAltResult>> {
        if dims.len() != 4 && dims.len() != 5 {
            return Err(format!("structural_section({kind}): dims must be [h, w, web_t, flange_t] or [h, w, web_t, flange_t, lip_or_chamfer]").into());
        }
        let h = f(&dims[0])?;
        let w = f(&dims[1])?;
        let wt = f(&dims[2])?;
        let ft = f(&dims[3])?;
        let fifth = if dims.len() == 5 {
            f(&dims[4])?
        } else if kind == "lipped_channel" {
            0.16 * h
        } else if kind == "box_chamfer" {
            0.12 * w.min(h)
        } else {
            0.0
        };
        let out = poly::structural_section(kind, [h, w, wt, ft, fifth], steps.max(0) as usize).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(out.into_iter().map(|q| Dynamic::from_array(vec![Dynamic::from_float(q[0]), Dynamic::from_float(q[1])])).collect())
    });
    e.register_fn("validate_web_holes", |span_len: Dynamic, clear_web_h: Dynamic, holes_y_d: Array, end_clear: Dynamic| -> Result<(), Box<EvalAltResult>> {
        let mut hs = Vec::with_capacity(holes_y_d.len());
        for q in holes_y_d {
            let pair = q.into_array().map_err(|t| format!("validate_web_holes: each hole must be [y, d], not {t}"))?;
            if pair.len() != 2 {
                return Err("validate_web_holes: each hole must be [y, d]".into());
            }
            hs.push([f(&pair[0])?, f(&pair[1])?]);
        }
        poly::validate_web_holes(f(&span_len)?, f(&clear_web_h)?, &hs, f(&end_clear)?).map_err(|e| e.into())
    });
    e.register_fn("formed_sheet", |n: &str, m: Material, outline_2d: Array, wall_mm: Dynamic, flange_depth_mm: Dynamic, return_lip_mm: Dynamic, bend_r_mm: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        poly::formed_sheet(n, m, &pts2(&outline_2d)?, f(&wall_mm)?, f(&flange_depth_mm)?, f(&return_lip_mm)?, f(&bend_r_mm)?).map_err(|e| e.into())
    });
    e.register_fn("curved_shell", |n: &str, m: Material, arc_pts_2d: Array, height_mm: Dynamic, wall_mm: Dynamic, lip_mm: Dynamic, steps: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        poly::curved_shell(n, m, &pts2(&arc_pts_2d)?, f(&height_mm)?, f(&wall_mm)?, f(&lip_mm)?, f(&steps)?.max(1.0).round() as usize).map_err(|e| e.into())
    });
    e.register_fn("tapered_arc_band", |n: &str, m: Material, r_bot: Dynamic, r_top: Dynamic, height: Dynamic, wall_t: Dynamic, arc_start_deg: Dynamic, arc_span_deg: Dynamic, steps: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        poly::tapered_arc_band(
            n,
            m,
            f(&r_bot)?,
            f(&r_top)?,
            f(&height)?,
            f(&wall_t)?,
            f(&arc_start_deg)?,
            f(&arc_span_deg)?,
            f(&steps)?.max(0.0).round() as usize,
        ).map_err(|e| e.into())
    });
    e.register_fn("validate_pipe_bend", |waypoints: Array, radii: Array, section_depth_mm: Dynamic, min_clr_ratio: Dynamic| -> Result<(), Box<EvalAltResult>> {
        let rs: Vec<f64> = radii.iter().map(f).collect::<Result<_, _>>()?;
        poly::validate_pipe_bend(&pts3(&waypoints)?, &rs, f(&section_depth_mm)?, f(&min_clr_ratio)?).map_err(|e| e.into())
    });
    e.register_fn("validate_pipe_bend", |waypoints: Array, radius: Dynamic, section_depth_mm: Dynamic, min_clr_ratio: Dynamic| -> Result<(), Box<EvalAltResult>> {
        let wp = pts3(&waypoints)?;
        let r = f(&radius)?;
        let rs = vec![r; wp.len().saturating_sub(2)];
        poly::validate_pipe_bend(&wp, &rs, f(&section_depth_mm)?, f(&min_clr_ratio)?).map_err(|e| e.into())
    });
    e.register_fn("fillet_path_3d", |waypoints: Array, radii: Array, arc_tol_mm: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let rs: Vec<f64> = radii.iter().map(f).collect::<Result<_, _>>()?;
        let out = poly::fillet_path_3d(&pts3(&waypoints)?, &rs, f(&arc_tol_mm)?).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(out.into_iter().map(|p| Dynamic::from_array(arr(p))).collect())
    });
    e.register_fn("fillet_path_3d", |waypoints: Array, radius: Dynamic, arc_tol_mm: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let wp = pts3(&waypoints)?;
        let r = f(&radius)?;
        let rs = vec![r; wp.len().saturating_sub(2)];
        let out = poly::fillet_path_3d(&wp, &rs, f(&arc_tol_mm)?).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(out.into_iter().map(|p| Dynamic::from_array(arr(p))).collect())
    });
    e.register_fn("tapered_sweep", |n: &str, m: Material, sec_start: Array, sec_end: Array, path: Array, up_hint: Array| -> Result<Part, Box<EvalAltResult>> {
        poly::tapered_sweep(n, m, &pts2(&sec_start)?, &pts2(&sec_end)?, &pts3(&path)?, v3(&up_hint)?).map_err(|e| e.into())
    });
    e.register_fn("surface_frame", |p: &mut Part, near3: Array, up_hint3: Array| -> Result<Dynamic, Box<EvalAltResult>> {
        match poly::surface_frame(p, v3(&near3)?, v3(&up_hint3)?) {
            Some(fr) => {
                let mut out = Map::new();
                out.insert("o".into(), Dynamic::from_array(arr(fr.o)));
                out.insert("x".into(), Dynamic::from_array(arr(fr.x)));
                out.insert("y".into(), Dynamic::from_array(arr(fr.y)));
                out.insert("z".into(), Dynamic::from_array(arr(fr.z)));
                Ok(Dynamic::from_map(out))
            }
            None => Ok(Dynamic::UNIT),
        }
    });
    e.register_fn("conformal_tread", |n: &str, m: Material, outer_r: Dynamic, width: Dynamic, rows: Dynamic, pitches: Dynamic, lug_depth: Dynamic, groove_taper: Dynamic, root_fillet: Dynamic, seed: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        poly::conformal_tread(
            n,
            m,
            f(&outer_r)?,
            f(&width)?,
            f(&rows)?.max(1.0).round() as usize,
            f(&pitches)?.max(4.0).round() as usize,
            f(&lug_depth)?,
            f(&groove_taper)?,
            f(&root_fillet)?,
            f(&seed)?.max(0.0).round() as u64,
        ).map_err(|e| e.into())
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
    e.register_fn("faceted_solid_ex", |n: &str, m: Material, size_xyz: Array, planes: Dynamic, seed: Dynamic, flat_bottom: bool, concave_cuts: Dynamic, chip_mm: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        organic::faceted_solid_ex(
            n,
            m,
            v3(&size_xyz)?,
            f(&planes)?.max(6.0).round() as usize,
            f(&seed)?.max(0.0).round() as u64,
            flat_bottom,
            f(&concave_cuts)?.max(0.0).round() as usize,
            f(&chip_mm)?,
        ).map_err(|e| e.into())
    });
    e.register_fn("fracture_cluster", |n: &str, m: Material, size_xyz: Array, count: Dynamic, seed: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let parts = organic::fracture_cluster(
            n,
            m,
            v3(&size_xyz)?,
            f(&count)?.max(1.0).round() as usize,
            f(&seed)?.max(0.0).round() as u64,
        ).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(parts.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("crystal_cluster", |n: &str, m_crystal: Material, m_collar: Material, host: Part, count: Dynamic, max_len_mm: Dynamic, max_radius_mm: Dynamic, seed: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let parts = organic::crystal_cluster(
            n,
            m_crystal,
            m_collar,
            &host,
            f(&count)?.max(1.0).round() as usize,
            f(&max_len_mm)?,
            f(&max_radius_mm)?,
            f(&seed)?.max(0.0).round() as u64,
        ).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(parts.into_iter().map(Dynamic::from).collect())
    });
    let ledge_site_to_dynamic = |site: Option<Site>| -> Dynamic {
        match site {
            Some(s) => {
                let mut out = Map::new();
                out.insert("name".into(), Dynamic::from(s.name));
                out.insert("middle".into(), Dynamic::from_array(arr(s.at.t)));
                out.insert("normal".into(), Dynamic::from_array(arr(s.at.z)));
                out.insert("x".into(), Dynamic::from_array(arr(s.at.x)));
                out.insert("y".into(), Dynamic::from_array(arr(s.at.y)));
                out.insert("size".into(), Dynamic::from_array(vec![Dynamic::from_float(s.size[0]), Dynamic::from_float(s.size[1])]));
                Dynamic::from_map(out)
            }
            None => Dynamic::UNIT,
        }
    };
    e.register_fn("top_ledge_site", move |parts_arr: Array, min_area_mm2: Dynamic, max_tilt_deg: Dynamic| -> Result<Dynamic, Box<EvalAltResult>> {
        let parts: Vec<Part> = parts_arr.into_iter().map(|p| p.try_cast::<Part>().ok_or_else(|| "top_ledge_site: expected list of Part".to_string())).collect::<Result<_, _>>()?;
        Ok(ledge_site_to_dynamic(organic::top_ledge_site(&parts, f(&min_area_mm2)?, f(&max_tilt_deg)?)))
    });
    e.register_fn("top_ledge_site", move |m: &mut Model, min_area_mm2: Dynamic, max_tilt_deg: Dynamic| -> Result<Dynamic, Box<EvalAltResult>> {
        Ok(ledge_site_to_dynamic(organic::top_ledge_site(&m.parts, f(&min_area_mm2)?, f(&max_tilt_deg)?)))
    });
    e.register_fn("add_top_ledge_site", |m: &mut Model, name: &str, min_area_mm2: Dynamic, max_tilt_deg: Dynamic| -> Result<bool, Box<EvalAltResult>> {
        if let Some(mut s) = organic::top_ledge_site(&m.parts, f(&min_area_mm2)?, f(&max_tilt_deg)?) {
            s.name = name.into();
            m.sites.push(s);
            Ok(true)
        } else {
            Ok(false)
        }
    });
    // Procedural rock primitive kernels (crates/shape/src/rock.rs)
    let parse_crumble = |opts: &Map, who: &str| -> Result<rock::CrumbleProfile, Box<EvalAltResult>> {
        let mut c = rock::CrumbleProfile::default();
        if let Some(val) = opts.get("crumble") {
            if let Some(cm) = val.read_lock::<Map>() {
                if let Some(v) = cm.get("amount") { c.amount = f(v)?; }
                if let Some(v) = cm.get("base_talus") { c.base_talus = f(v)?; }
                if let Some(v) = cm.get("mid_recess") { c.mid_recess = f(v)?; }
                if let Some(v) = cm.get("rim_spall") { c.rim_spall = f(v)?; }
            } else if !val.is_unit() {
                c.amount = f(val)?;
            }
        }
        c.validate().map_err(|e| format!("{who}: {e}"))?;
        Ok(c)
    };
    let parse_rock_spec = move |opts: &Map, who: &str| -> Result<rock::RockSpec, Box<EvalAltResult>> {
        let mut spec = rock::RockSpec::default();
        if let Some(v) = opts.get("size") {
            let a = v.clone().into_array().map_err(|t| format!("{who}: size must be [x,y,z], not {t}"))?;
            spec.size = v3(&a)?;
        }
        if let Some(v) = opts.get("archetype") {
            if !v.is_unit() {
                spec.archetype = rock::RockArchetype::parse(&v.to_string()).map_err(|e| format!("{who}: {e}"))?;
            }
        }
        if let Some(v) = opts.get("seed") { spec.seed = f(v)?.max(0.0).round() as u64; }
        if let Some(v) = opts.get("weathering") { spec.weathering = f(v)?; }
        if let Some(v) = opts.get("strata") { spec.strata = f(v)?; }
        if let Some(v) = opts.get("strata_dip_deg") { spec.strata_dip_deg = f(v)?; }
        if let Some(v) = opts.get("flat_bottom") {
            spec.flat_bottom = v.as_bool().map_err(|t| format!("{who}: flat_bottom must be bool, not {t}"))?;
        }
        if let Some(v) = opts.get("subdiv") { spec.subdiv = f(v)?.max(1.0).round() as usize; }
        if let Some(v) = opts.get("cleavage_seed") {
            if !v.is_unit() {
                spec.cleavage_seed = Some(f(v)?.max(0.0).round() as u64);
            }
        }
        spec.crumble = parse_crumble(opts, who)?;
        Ok(spec)
    };
    let json_to_dyn = |v: serde_json::Value| -> Dynamic {
        rhai::serde::to_dynamic(v).unwrap_or(Dynamic::UNIT)
    };
    let site_to_map = |s: &Site| -> Map {
        let mut sm = Map::new();
        sm.insert("name".into(), Dynamic::from(s.name.clone()));
        sm.insert("at".into(), Dynamic::from_array(arr(s.at.t)));
        sm.insert("x".into(), Dynamic::from_array(arr(s.at.x)));
        sm.insert("y".into(), Dynamic::from_array(arr(s.at.y)));
        sm.insert("z".into(), Dynamic::from_array(arr(s.at.z)));
        sm.insert("size".into(), Dynamic::from_array(vec![Dynamic::from_float(s.size[0]), Dynamic::from_float(s.size[1])]));
        sm
    };
    let port_to_map = |p: &Port| -> Map {
        let mut pm = Map::new();
        pm.insert("name".into(), Dynamic::from(p.name.clone()));
        pm.insert("pos".into(), Dynamic::from_array(arr(p.pos)));
        pm.insert("dir".into(), Dynamic::from_array(arr(p.dir)));
        pm.insert("kind".into(), Dynamic::from(p.kind.clone()));
        pm.insert("size".into(), Dynamic::from_float(p.size));
        pm.insert("radius".into(), Dynamic::from_float(p.radius));
        pm.insert("gender".into(), Dynamic::from(p.gender.clone()));
        pm
    };
    e.register_fn("rock_solid", move |n: &str, m: Material, opts: Map| -> Result<Part, Box<EvalAltResult>> {
        let spec = parse_rock_spec(&opts, n)?;
        rock::rock_solid(n, m, &spec).map_err(|e| e.into())
    });
    e.register_fn("rock_cluster_solid", move |n: &str, m: Material, opts: Map| -> Result<Map, Box<EvalAltResult>> {
        let spec = parse_rock_spec(&opts, n)?;
        let count = match opts.get("count") { Some(v) => f(v)?.max(1.0).round() as usize, None => 4 };
        let mode = match opts.get("intersection") {
            Some(v) if !v.is_unit() => rock::IntersectionMode::parse(&v.to_string()).map_err(|e| format!("{n}: {e}"))?,
            _ => rock::IntersectionMode::Fuse,
        };
        let decimate_tol = match opts.get("decimate_tol") { Some(v) => f(v)?, None => 0.0 };
        let accent = opts.get("accent_mat").and_then(|v| v.clone().try_cast::<Material>());
        let res = rock::rock_cluster_solid(n, m, accent, &spec, count, mode, decimate_tol)
            .map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        let mut out = Map::new();
        out.insert("parts".into(), Dynamic::from_array(res.parts.into_iter().map(Dynamic::from).collect()));
        out.insert("sites".into(), Dynamic::from_array(res.sites.iter().map(|s| Dynamic::from_map(site_to_map(s))).collect()));
        out.insert("ports".into(), Dynamic::from_array(res.ports.iter().map(|p| Dynamic::from_map(port_to_map(p))).collect()));
        out.insert("metrics".into(), json_to_dyn(serde_json::to_value(&res.metrics).unwrap_or(Value::Null)));
        out.insert("prune_stats".into(), json_to_dyn(serde_json::to_value(&res.prune_stats).unwrap_or(Value::Null)));
        Ok(out)
    });
    e.register_fn("rock_measure", move |p: Part| -> Result<Dynamic, Box<EvalAltResult>> {
        let m = rock::rock_measure(std::slice::from_ref(&p)).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(json_to_dyn(serde_json::to_value(&m).unwrap_or(Value::Null)))
    });
    e.register_fn("rock_measure", move |ps: Array| -> Result<Dynamic, Box<EvalAltResult>> {
        let parts: Vec<Part> = ps.into_iter().map(|p| p.try_cast::<Part>().ok_or_else(|| "rock_measure: expected Part array".to_string())).collect::<Result<_, _>>()?;
        let m = rock::rock_measure(&parts).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(json_to_dyn(serde_json::to_value(&m).unwrap_or(Value::Null)))
    });
    e.register_fn("rock_measure", move |mod_in: &mut Model| -> Result<Dynamic, Box<EvalAltResult>> {
        let m = rock::rock_measure(&mod_in.parts).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(json_to_dyn(serde_json::to_value(&m).unwrap_or(Value::Null)))
    });
    e.register_fn("rock_measure_anchor", move |p: Part, dir: Array, z_lo: Dynamic, z_hi: Dynamic| -> Result<Dynamic, Box<EvalAltResult>> {
        let a = rock::rock_measure_anchor(&p, v3(&dir)?, f(&z_lo)?, f(&z_hi)?).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(json_to_dyn(serde_json::to_value(&a).unwrap_or(Value::Null)))
    });
    e.register_fn("rock_fuse_prune", move |ps: Array, mode: &str, ground_z: Dynamic, decimate_tol: Dynamic| -> Result<Map, Box<EvalAltResult>> {
        let parts: Vec<Part> = ps.into_iter().map(|p| p.try_cast::<Part>().ok_or_else(|| "rock_fuse_prune: expected Part array".to_string())).collect::<Result<_, _>>()?;
        let im = rock::IntersectionMode::parse(mode).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        let gz = if ground_z.is_unit() { None } else { Some(f(&ground_z)?) };
        let (out_parts, stats) = rock::fuse_and_prune_rocks(parts, im, gz, f(&decimate_tol)?, 0.01)
            .map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        let mut out = Map::new();
        out.insert("parts".into(), Dynamic::from_array(out_parts.into_iter().map(Dynamic::from).collect()));
        out.insert("prune_stats".into(), json_to_dyn(serde_json::to_value(&stats).unwrap_or(Value::Null)));
        Ok(out)
    });
    e.register_fn("rock_connect", move |n: &str, m: Material, rock_a: Part, rock_b: Part, opts: Map| -> Result<Map, Box<EvalAltResult>> {
        let mut cfg = rock::ConnectConfig::default();
        if let Some(v) = opts.get("format") {
            cfg.format = rock::ConnectFormat::parse(&v.to_string()).map_err(|e| format!("{n}: {e}"))?;
        }
        if let Some(v) = opts.get("seed") { cfg.seed = f(v)?.max(0.0).round() as u64; }
        if let Some(v) = opts.get("width_mm") { cfg.width_mm = f(v)?; }
        if let Some(v) = opts.get("clearance_mm") { cfg.clearance_mm = f(v)?; }
        if let Some(v) = opts.get("deck_z_mm") {
            if !v.is_unit() { cfg.deck_z_mm = Some(f(v)?); }
        }
        if let Some(v) = opts.get("overhang_reach_mm") { cfg.overhang_reach_mm = f(v)?; }
        if let Some(v) = opts.get("overhang_dir") {
            if !v.is_unit() {
                let a = v.clone().into_array().map_err(|t| format!("{n}: overhang_dir must be [x,y,z], not {t}"))?;
                cfg.overhang_dir = Some(v3(&a)?);
            }
        }
        if let Some(v) = opts.get("walkway_width_mm") { cfg.walkway_width_mm = f(v)?; }
        if let Some(v) = opts.get("walkway_headroom_mm") { cfg.walkway_headroom_mm = f(v)?; }
        if let Some(v) = opts.get("max_grade_deg") { cfg.max_grade_deg = f(v)?; }
        if let Some(v) = opts.get("weathering") { cfg.weathering = f(v)?; }
        if let Some(v) = opts.get("strata") { cfg.strata = f(v)?; }
        if let Some(v) = opts.get("subdiv") { cfg.subdiv = f(v)?.max(1.0).round() as usize; }
        if let Some(v) = opts.get("decimate_tol") { cfg.decimate_tol_mm = f(v)?; }
        cfg.crumble = parse_crumble(&opts, n)?;

        let res = rock::rock_connect(n, m, &rock_a, &rock_b, &cfg)
            .map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        let mut out = Map::new();
        out.insert("parts".into(), Dynamic::from_array(res.parts.into_iter().map(Dynamic::from).collect()));
        out.insert("sites".into(), Dynamic::from_array(res.sites.iter().map(|s| Dynamic::from_map(site_to_map(s))).collect()));
        out.insert("ports".into(), Dynamic::from_array(res.ports.iter().map(|p| Dynamic::from_map(port_to_map(p))).collect()));
        out.insert("metrics".into(), json_to_dyn(serde_json::to_value(&res.metrics).unwrap_or(Value::Null)));
        out.insert("prune_stats".into(), json_to_dyn(serde_json::to_value(&res.prune_stats).unwrap_or(Value::Null)));
        out.insert("waypoints".into(), Dynamic::from_array(res.waypoints.into_iter().map(|p| Dynamic::from_array(arr(p))).collect()));
        out.insert("clearance_mm".into(), Dynamic::from_float(res.clearance_mm));
        Ok(out)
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
    // K9: extruded 3D signage lettering
    e.register_fn("text_mesh", |n: &str, m: Material, text: &str, height_mm: Dynamic, depth_mm: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let parts = shape::text::text_mesh(n, m, text, f(&height_mm)?, f(&depth_mm)?, 0.16).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(parts.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("text_mesh", |n: &str, m: Material, text: &str, height_mm: Dynamic, depth_mm: Dynamic, tracking: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let parts = shape::text::text_mesh(n, m, text, f(&height_mm)?, f(&depth_mm)?, f(&tracking)?).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(parts.into_iter().map(Dynamic::from).collect())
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
    let parse_grid = |grid_arr: &Array, who: &str| -> Result<Vec<Vec<V3>>, Box<EvalAltResult>> {
        let mut grid = Vec::with_capacity(grid_arr.len());
        for row_d in grid_arr {
            let row = row_d.clone().into_array().map_err(|t| format!("{who}: grid row must be array of [x,y,z], not {t}"))?;
            grid.push(pts3(&row)?);
        }
        Ok(grid)
    };
    let cloth_result_to_map = |res: cloth::ClothSolveResult| -> Map {
        let mut out = Map::new();
        out.insert("part".into(), Dynamic::from(res.part));
        let grid_dyn: Array = res.grid.into_iter().map(|row| {
            Dynamic::from_array(row.into_iter().map(|p| Dynamic::from_array(arr(p))).collect())
        }).collect();
        out.insert("grid".into(), Dynamic::from_array(grid_dyn));
        let vec_arr = |vs: Vec<V3>| -> Dynamic {
            Dynamic::from_array(vs.into_iter().map(|p| Dynamic::from_array(arr(p))).collect())
        };
        let mut ef = Map::new();
        ef.insert("u_lo".into(), vec_arr(res.edge_frames.u_lo));
        ef.insert("u_hi".into(), vec_arr(res.edge_frames.u_hi));
        ef.insert("v_lo".into(), vec_arr(res.edge_frames.v_lo));
        ef.insert("v_hi".into(), vec_arr(res.edge_frames.v_hi));
        ef.insert("u_mid".into(), vec_arr(res.edge_frames.u_mid));
        ef.insert("corners".into(), vec_arr(res.edge_frames.corners.to_vec()));
        out.insert("edge_frames".into(), Dynamic::from_map(ef));
        let mut af = Map::new();
        for (k, fr) in res.attachment_frames {
            let mut fm = Map::new();
            fm.insert("o".into(), Dynamic::from_array(arr(fr.o)));
            fm.insert("x".into(), Dynamic::from_array(arr(fr.x)));
            fm.insert("y".into(), Dynamic::from_array(arr(fr.y)));
            fm.insert("z".into(), Dynamic::from_array(arr(fr.z)));
            af.insert(k.into(), Dynamic::from_map(fm));
        }
        out.insert("attachment_frames".into(), Dynamic::from_map(af));
        out.insert("max_strain".into(), Dynamic::from_float(res.max_strain));
        out.insert("residual_disp_mm".into(), Dynamic::from_float(res.residual_disp_mm));
        out.insert("max_penetration_mm".into(), Dynamic::from_float(res.max_penetration_mm));
        out.insert("center_sag_mm".into(), Dynamic::from_float(res.center_sag_mm));
        out.insert("converged".into(), Dynamic::from_bool(res.converged));
        out
    };
    let parse_bag_cfg = |opts: &Map, who: &str| -> Result<cloth::BagConfig, Box<EvalAltResult>> {
        let upright = opts.get("upright").and_then(|d| d.as_bool().ok()).unwrap_or(false);
        let length = match opts.get("length") { Some(d) => f(d)?, None => if upright { 480.0 } else { 520.0 } };
        let width = match opts.get("width") { Some(d) => f(d)?, None => if upright { 420.0 } else { 340.0 } };
        let height = match opts.get("height") { Some(d) => f(d)?, None => if upright { 660.0 } else { 165.0 } };
        let nu = match opts.get("nu") { Some(d) => f(d)?.max(4.0).round() as usize, None => 14 };
        let nv = match opts.get("nv") { Some(d) => f(d)?.max(4.0).round() as usize, None => 16 };
        let seed = match opts.get("seed") { Some(d) => f(d)?.max(0.0).round() as u64, None => 1 };
        let mut cfg = if upright {
            cloth::BagConfig::upright(length, width, height, nu, nv, seed)
        } else {
            cloth::BagConfig::lying(length, width, height, nu, nv, seed)
        };
        if let Some(d) = opts.get("fill_fraction") { cfg.fill_fraction = f(d)?; }
        if let Some(d) = opts.get("granular_stiffness") { cfg.granular_stiffness = f(d)?; }
        if let Some(d) = opts.get("seam_stiffness") { cfg.seam_stiffness = f(d)?; }
        if let Some(d) = opts.get("friction") { cfg.friction = f(d)?; }
        if let Some(d) = opts.get("compression_history") { cfg.compression_history = f(d)?; }
        if let Some(d) = opts.get("closure") {
            let cs = d.to_string();
            cfg.closure = match cs.as_str() {
                "sewn" | "sewn_seam" | "SewnSeam" => cloth::BagClosure::SewnSeam,
                "tied" | "tied_neck" | "TiedNeck" => cloth::BagClosure::TiedNeck,
                _ => return Err(format!("{who}: unknown bag closure '{cs}'").into()),
            };
        }
        Ok(cfg)
    };
    let bag_result_to_map = |res: cloth::BagSolveResult| -> Map {
        let mut out = Map::new();
        out.insert("part".into(), Dynamic::from(res.part));
        let ring: Array = res.neck_ring.into_iter().map(|p| Dynamic::from_array(arr(p))).collect();
        out.insert("neck_ring".into(), Dynamic::from_array(ring));
        out.insert("neck_center".into(), Dynamic::from_array(arr(res.neck_center)));
        out.insert("neck_radius_mm".into(), Dynamic::from_float(res.neck_radius_mm));
        out.insert("settled_height_mm".into(), Dynamic::from_float(res.settled_height_mm));
        out.insert("compression_history".into(), Dynamic::from_float(res.compression_history));
        out
    };
    e.register_fn("sim_cloth_sheet", move |n: &str, m: Material, grid_arr: Array, pins_arr: Array, caps_arr: Array, boxes_arr: Array, floor_d: Dynamic, slack: Dynamic, gravity: Dynamic, wind_arr: Array, bend_stiff: Dynamic, iters: Dynamic, thickness: Dynamic, seed: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let grid = parse_grid(&grid_arr, n)?;
        let pins = parse_pins(&pins_arr, n)?;
        let caps = parse_capsules(&caps_arr, n)?;
        let boxes = parse_boxes(&boxes_arr, n)?;
        let floor_z = parse_floor(&floor_d)?;
        cloth::sim_cloth_sheet(n, m, &grid, &pins, &caps, &boxes, floor_z, f(&slack)?, f(&gravity)?, v3(&wind_arr)?, f(&bend_stiff)?, f(&iters)?.max(1.0).round() as usize, f(&thickness)?, f(&seed)?.max(0.0).round() as u64).map_err(|e| e.into())
    });
    e.register_fn("sim_cloth_sheet_ex", move |n: &str, m: Material, grid_arr: Array, pins_arr: Array, caps_arr: Array, boxes_arr: Array, floor_d: Dynamic, opts: Map| -> Result<Map, Box<EvalAltResult>> {
        let grid = parse_grid(&grid_arr, n)?;
        let pins = parse_pins(&pins_arr, n)?;
        let caps = parse_capsules(&caps_arr, n)?;
        let boxes = parse_boxes(&boxes_arr, n)?;
        let floor_z = parse_floor(&floor_d)?;
        let mut cfg = cloth::ClothSolveConfig::default();
        let mut bvh_parts: Option<Vec<Part>> = None;
        for (k, val) in &opts {
            match k.as_str() {
                "slack" => cfg.slack = f(val)?,
                "warp_stiff" => cfg.warp_stiff = f(val)?,
                "weft_stiff" => cfg.weft_stiff = f(val)?,
                "shear_stiff" => cfg.shear_stiff = f(val)?,
                "bend_stiff" => cfg.bend_stiff = f(val)?,
                "areal_density" => cfg.areal_density = f(val)?,
                "gravity" => cfg.gravity = f(val)?,
                "wind" => {
                    let wa = val.clone().into_array().map_err(|t| format!("sim_cloth_sheet_ex {n}: wind must be [x,y,z], not {t}"))?;
                    cfg.wind = v3(&wa)?;
                }
                "friction" => cfg.friction = f(val)?,
                "iters" => cfg.iters = f(val)?.max(1.0).round() as usize,
                "substeps" => cfg.substeps = f(val)?.max(1.0).round() as usize,
                "thickness" => cfg.thickness = f(val)?,
                "seed" => cfg.seed = f(val)?.max(0.0).round() as u64,
                "adaptive_subdivide" => cfg.adaptive_subdivide = val.as_bool().map_err(|t| format!("sim_cloth_sheet_ex {n}: adaptive_subdivide must be bool, not {t}"))?,
                "max_pin_cell_mm" => cfg.max_pin_cell_mm = f(val)?,
                "self_collision" => cfg.self_collision = val.as_bool().map_err(|t| format!("sim_cloth_sheet_ex {n}: self_collision must be bool, not {t}"))?,
                "perimeter_scale" => cfg.perimeter_scale = f(val)?,
                "max_allowed_penetration_mm" => cfg.max_allowed_penetration_mm = f(val)?,
                "max_allowed_strain" => cfg.max_allowed_strain = f(val)?,
                "colliders" | "mesh_parts" => {
                    if !val.is_unit() {
                        let arr_p = val.clone().into_array().map_err(|t| format!("sim_cloth_sheet_ex {n}: {k} must be array of Part, not {t}"))?;
                        let ps: Vec<Part> = arr_p.into_iter().map(|p| p.try_cast::<Part>().ok_or_else(|| format!("sim_cloth_sheet_ex {n}: {k} takes Part items"))).collect::<Result<_, _>>()?;
                        if !ps.is_empty() { bvh_parts = Some(ps); }
                    }
                }
                other => return Err(format!("sim_cloth_sheet_ex {n}: unknown option '{other}'").into()),
            }
        }
        let bvh = bvh_parts.as_deref().map(cloth::ClothMeshBvh::from_parts);
        let res = cloth::sim_cloth_sheet_ex(n, m, &grid, &pins, &caps, &boxes, floor_z, bvh.as_ref(), &cfg).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(cloth_result_to_map(res))
    });
    e.register_fn("sim_cloth_canopy", move |n: &str, m: Material, corners_arr: Array, nu: Dynamic, nv: Dynamic, pin_mode: &str, caps_arr: Array, boxes_arr: Array, floor_d: Dynamic, slack: Dynamic, wind_arr: Array, iters: Dynamic, thickness: Dynamic, seed: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        let cs = pts3(&corners_arr)?;
        if cs.len() != 4 { return Err(format!("sim_cloth_canopy {n}: corners must have 4 [x,y,z] points, got {}", cs.len()).into()); }
        let caps = parse_capsules(&caps_arr, n)?;
        let boxes = parse_boxes(&boxes_arr, n)?;
        let floor_z = parse_floor(&floor_d)?;
        cloth::sim_cloth_canopy(n, m, [cs[0], cs[1], cs[2], cs[3]], f(&nu)?.max(2.0).round() as usize, f(&nv)?.max(2.0).round() as usize, pin_mode, &caps, &boxes, floor_z, f(&slack)?, v3(&wind_arr)?, f(&iters)?.max(1.0).round() as usize, f(&thickness)?, f(&seed)?.max(0.0).round() as u64).map_err(|e| e.into())
    });
    e.register_fn("sim_cloth_canopy_ex", move |n: &str, m: Material, corners_arr: Array, nu: Dynamic, nv: Dynamic, pin_mode: &str, caps_arr: Array, boxes_arr: Array, floor_d: Dynamic, opts: Map| -> Result<Map, Box<EvalAltResult>> {
        let cs = pts3(&corners_arr)?;
        if cs.len() != 4 { return Err(format!("sim_cloth_canopy_ex {n}: corners must have 4 [x,y,z] points, got {}", cs.len()).into()); }
        let caps = parse_capsules(&caps_arr, n)?;
        let boxes = parse_boxes(&boxes_arr, n)?;
        let floor_z = parse_floor(&floor_d)?;
        let mut cfg = cloth::CanopyConfig {
            corners: [cs[0], cs[1], cs[2], cs[3]],
            nu: f(&nu)?.max(3.0).round() as usize,
            nv: f(&nv)?.max(3.0).round() as usize,
            pin_mode: pin_mode.to_string(),
            ridge_collider_idx: None,
            target_sag_mm: None,
            slack: 1.01,
            wind: [0.0, 0.0, 0.0],
            iters: 80,
            thickness: 3.2,
            seed: 1,
            adaptive_subdivide: true,
        };
        for (k, val) in &opts {
            match k.as_str() {
                "ridge_collider_idx" => {
                    cfg.ridge_collider_idx = if val.is_unit() { None } else { Some(f(val)?.max(0.0).round() as usize) };
                }
                "target_sag_mm" => {
                    cfg.target_sag_mm = if val.is_unit() { None } else { Some(f(val)?) };
                }
                "slack" => cfg.slack = f(val)?,
                "wind" => {
                    let wa = val.clone().into_array().map_err(|t| format!("sim_cloth_canopy_ex {n}: wind must be [x,y,z], not {t}"))?;
                    cfg.wind = v3(&wa)?;
                }
                "iters" => cfg.iters = f(val)?.max(1.0).round() as usize,
                "thickness" => cfg.thickness = f(val)?,
                "seed" => cfg.seed = f(val)?.max(0.0).round() as u64,
                "adaptive_subdivide" => cfg.adaptive_subdivide = val.as_bool().map_err(|t| format!("sim_cloth_canopy_ex {n}: adaptive_subdivide must be bool, not {t}"))?,
                // Accepted for option parity with sim_cloth_sheet_ex
                "gravity" | "bend_stiff" | "warp_stiff" | "weft_stiff" | "shear_stiff" | "perimeter_scale" => { let _ = f(val)?; }
                other => return Err(format!("sim_cloth_canopy_ex {n}: unknown option '{other}'").into()),
            }
        }
        let res = cloth::sim_cloth_canopy_ex(n, m, &cfg, &caps, &boxes, floor_z).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(cloth_result_to_map(res))
    });
    e.register_fn("stitch_edge_to_curve", |edge_arr: Array, target_n: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let pts = pts3(&edge_arr)?;
        let n = f(&target_n)?.max(0.0).round() as usize;
        Ok(cloth::stitch_edge_to_curve(&pts, n).into_iter().map(|p| Dynamic::from_array(arr(p))).collect())
    });
    e.register_fn("sim_cloth_panels_coupled", move |panel_specs_arr: Array, seam_links_arr: Array, caps_arr: Array, boxes_arr: Array, floor_d: Dynamic, gravity: Dynamic, iters: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let mut specs = Vec::with_capacity(panel_specs_arr.len());
        for pd in panel_specs_arr {
            let pm = pd.try_cast::<Map>().ok_or_else(|| "sim_cloth_panels_coupled: each panel_spec must be a Map".to_string())?;
            let pname = pm.get("name").ok_or("sim_cloth_panels_coupled: panel missing 'name'")?.to_string();
            let mat = pm.get("material").or_else(|| pm.get("mat"))
                .ok_or_else(|| format!("sim_cloth_panels_coupled {pname}: missing 'material'/'mat'"))?
                .clone().try_cast::<Material>()
                .ok_or_else(|| format!("sim_cloth_panels_coupled {pname}: 'material' must be Material"))?;
            let g_arr = pm.get("grid_init").or_else(|| pm.get("grid"))
                .ok_or_else(|| format!("sim_cloth_panels_coupled {pname}: missing 'grid_init'/'grid'"))?
                .clone().into_array().map_err(|t| format!("sim_cloth_panels_coupled {pname}: grid must be Array, not {t}"))?;
            let grid_init = parse_grid(&g_arr, &pname)?;
            let pins = match pm.get("pins") {
                Some(d) => parse_pins(&d.clone().into_array().map_err(|t| format!("sim_cloth_panels_coupled {pname}: pins must be Array, not {t}"))?, &pname)?,
                None => vec![],
            };
            let slack = match pm.get("slack") { Some(d) => f(d)?, None => 1.01 };
            let bend_stiff = match pm.get("bend_stiff") { Some(d) => f(d)?, None => 0.22 };
            let wind = match pm.get("wind") {
                Some(d) => v3(&d.clone().into_array().map_err(|t| format!("sim_cloth_panels_coupled {pname}: wind must be [x,y,z], not {t}"))?)?,
                None => [0.0, 0.0, 0.0],
            };
            let thickness = match pm.get("thickness") { Some(d) => f(d)?, None => 3.0 };
            let seed = match pm.get("seed") { Some(d) => f(d)?.max(0.0).round() as u64, None => 1 };
            specs.push(cloth::ClothPanelSpec { name: pname, material: mat, grid_init, pins, slack, bend_stiff, wind, thickness, seed });
        }
        let mut seams = Vec::with_capacity(seam_links_arr.len());
        for sd in seam_links_arr {
            let sm = sd.try_cast::<Map>().ok_or_else(|| "sim_cloth_panels_coupled: each seam_link must be a Map".to_string())?;
            let panel_a = f(sm.get("panel_a").ok_or("seam_link missing panel_a")?)?.max(0.0).round() as usize;
            let panel_b = f(sm.get("panel_b").ok_or("seam_link missing panel_b")?)?.max(0.0).round() as usize;
            let parse_uv = |k: &str| -> Result<(usize, usize), Box<EvalAltResult>> {
                let a = sm.get(k).ok_or_else(|| format!("seam_link missing {k}"))?.clone().into_array().map_err(|t| format!("seam_link {k} must be [u, v], not {t}"))?;
                if a.len() != 2 { return Err(format!("seam_link {k} must be [u, v]").into()); }
                Ok((f(&a[0])?.max(0.0).round() as usize, f(&a[1])?.max(0.0).round() as usize))
            };
            let uv_a = parse_uv("uv_a")?;
            let uv_b = parse_uv("uv_b")?;
            let rest_offset_mm = match sm.get("rest_offset_mm") { Some(d) => f(d)?, None => 0.0 };
            let stiffness = match sm.get("stiffness") { Some(d) => f(d)?, None => 0.99 };
            seams.push(cloth::ClothSeamLink { panel_a, uv_a, panel_b, uv_b, rest_offset_mm, stiffness });
        }
        let caps = parse_capsules(&caps_arr, "sim_cloth_panels_coupled")?;
        let boxes = parse_boxes(&boxes_arr, "sim_cloth_panels_coupled")?;
        let floor_z = parse_floor(&floor_d)?;
        let res = cloth::sim_cloth_panels_coupled(&specs, &seams, &caps, &boxes, floor_z, f(&gravity)?, f(&iters)?.max(1.0).round() as usize)
            .map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(res.into_iter().map(|r| Dynamic::from_map(cloth_result_to_map(r))).collect())
    });
    e.register_fn("sim_cloth_bag", |n: &str, m: Material, length: Dynamic, width: Dynamic, height: Dynamic, nu: Dynamic, nv: Dynamic, seed: Dynamic, upright: bool| -> Result<Part, Box<EvalAltResult>> {
        cloth::sim_cloth_bag(n, m, f(&length)?, f(&width)?, f(&height)?, f(&nu)?.max(4.0).round() as usize, f(&nv)?.max(4.0).round() as usize, f(&seed)?.max(0.0).round() as u64, upright).map_err(|e| e.into())
    });
    e.register_fn("sim_cloth_bag_ex", move |n: &str, m: Material, opts: Map| -> Result<Map, Box<EvalAltResult>> {
        let cfg = parse_bag_cfg(&opts, n)?;
        let res = cloth::sim_cloth_bag_ex(n, m, &cfg).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        Ok(bag_result_to_map(res))
    });
    e.register_fn("sim_cloth_wall", move |bag_specs_arr: Array, wall_opts: Map| -> Result<Map, Box<EvalAltResult>> {
        let mut specs = Vec::with_capacity(bag_specs_arr.len());
        for bd in bag_specs_arr {
            let bm = bd.try_cast::<Map>().ok_or_else(|| "sim_cloth_wall: each bag_spec must be a Map".to_string())?;
            let bname = bm.get("name").ok_or("sim_cloth_wall: bag_spec missing 'name'")?.to_string();
            let mat = bm.get("material").or_else(|| bm.get("mat"))
                .ok_or_else(|| format!("sim_cloth_wall {bname}: missing 'material'/'mat'"))?
                .clone().try_cast::<Material>()
                .ok_or_else(|| format!("sim_cloth_wall {bname}: 'material' must be Material"))?;
            let course = match bm.get("course") { Some(d) => f(d)?.max(0.0).round() as usize, None => 0 };
            let cxy_arr = bm.get("center_xy").ok_or_else(|| format!("sim_cloth_wall {bname}: missing 'center_xy'"))?
                .clone().into_array().map_err(|t| format!("sim_cloth_wall {bname}: center_xy must be [x, y], not {t}"))?;
            if cxy_arr.len() != 2 { return Err(format!("sim_cloth_wall {bname}: center_xy must be [x, y]").into()); }
            let center_xy = [f(&cxy_arr[0])?, f(&cxy_arr[1])?];
            let yaw_deg = match bm.get("yaw_deg") { Some(d) => f(d)?, None => 0.0 };
            let base_z_hint = match bm.get("base_z_hint") { Some(d) => f(d)?, None => 0.0 };
            let cfg_map = match bm.get("config") {
                Some(d) => d.clone().try_cast::<Map>().ok_or_else(|| format!("sim_cloth_wall {bname}: config must be a Map"))?,
                None => bm.clone(),
            };
            let config = parse_bag_cfg(&cfg_map, &bname)?;
            specs.push(cloth::WallBagSpec { name: bname, material: mat, course, center_xy, yaw_deg, base_z_hint, config });
        }
        let mut wcfg = cloth::WallConfig::default();
        if let Some(d) = wall_opts.get("floor_z").or_else(|| wall_opts.get("floor_d")) {
            if !d.is_unit() { wcfg.floor_z = f(d)?; }
        }
        if let Some(d) = wall_opts.get("settle_iters") {
            wcfg.settle_iters = f(d)?.max(4.0).round() as usize;
        }
        if let Some(cd) = wall_opts.get("cover") {
            if !cd.is_unit() {
                let cm = cd.clone().try_cast::<Map>().ok_or_else(|| "sim_cloth_wall: cover must be a Map or ()".to_string())?;
                let cname = cm.get("name").ok_or("sim_cloth_wall cover: missing 'name'")?.to_string();
                let cmat = cm.get("material").or_else(|| cm.get("mat"))
                    .ok_or_else(|| format!("sim_cloth_wall cover {cname}: missing 'material'/'mat'"))?
                    .clone().try_cast::<Material>()
                    .ok_or_else(|| format!("sim_cloth_wall cover {cname}: 'material' must be Material"))?;
                let g_arr = cm.get("grid_init").or_else(|| cm.get("grid"))
                    .ok_or_else(|| format!("sim_cloth_wall cover {cname}: missing 'grid_init'/'grid'"))?
                    .clone().into_array().map_err(|t| format!("sim_cloth_wall cover {cname}: grid must be Array, not {t}"))?;
                let grid_init = parse_grid(&g_arr, &cname)?;
                let rest_uv_mm = match cm.get("rest_uv_mm") {
                    Some(d) if !d.is_unit() => {
                        let ra = d.clone().into_array().map_err(|t| format!("sim_cloth_wall cover {cname}: rest_uv_mm must be 2D array, not {t}"))?;
                        let mut uvg = Vec::with_capacity(ra.len());
                        for rd in ra {
                            let row = rd.into_array().map_err(|t| format!("sim_cloth_wall cover {cname}: rest_uv_mm row must be array, not {t}"))?;
                            uvg.push(pts2(&row)?);
                        }
                        Some(uvg)
                    }
                    _ => None,
                };
                let pins = match cm.get("pins") {
                    Some(d) => parse_pins(&d.clone().into_array().map_err(|t| format!("sim_cloth_wall cover {cname}: pins must be Array, not {t}"))?, &cname)?,
                    None => vec![],
                };
                let wind = match cm.get("wind") {
                    Some(d) => v3(&d.clone().into_array().map_err(|t| format!("sim_cloth_wall cover {cname}: wind must be [x,y,z], not {t}"))?)?,
                    None => [0.0, 0.0, 0.0],
                };
                let slack = match cm.get("slack") { Some(d) => f(d)?, None => 1.03 };
                let bend_stiff = match cm.get("bend_stiff") { Some(d) => f(d)?, None => 0.06 };
                let iters = match cm.get("iters") { Some(d) => f(d)?.max(1.0).round() as usize, None => 80 };
                let thickness = match cm.get("thickness") { Some(d) => f(d)?, None => 3.5 };
                let seed = match cm.get("seed") { Some(d) => f(d)?.max(0.0).round() as u64, None => 1 };
                wcfg.cover = Some(cloth::WallCoverSpec {
                    name: cname, material: cmat, grid_init, rest_uv_mm, pins, wind, slack, bend_stiff, iters, thickness, seed,
                });
            }
        }
        let res = cloth::sim_cloth_wall(&specs, &wcfg).map_err(|e| -> Box<EvalAltResult> { e.into() })?;
        let mut out = Map::new();
        let bags_dyn: Array = res.bags.into_iter().map(|b| Dynamic::from_map(bag_result_to_map(b))).collect();
        out.insert("bags".into(), Dynamic::from_array(bags_dyn));
        out.insert("cover".into(), match res.cover {
            Some(c) => Dynamic::from_map(cloth_result_to_map(c)),
            None => Dynamic::UNIT,
        });
        out.insert("max_bag_penetration_mm".into(), Dynamic::from_float(res.max_bag_penetration_mm));
        out.insert("max_cover_gap_mm".into(), Dynamic::from_float(res.max_cover_gap_mm));
        out.insert("cover_penetration_mm".into(), Dynamic::from_float(res.cover_penetration_mm));
        let comps: Array = res.course_compressions.into_iter().map(Dynamic::from_float).collect();
        out.insert("course_compressions".into(), Dynamic::from_array(comps));
        Ok(out)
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
    e.register_fn("site_xf", |m: &mut Model, n: &str, origin: Array, x: Array, y: Array, z: Array, size: Array| -> Result<(), Box<EvalAltResult>> {
        let s = pts2(&vec![Dynamic::from_array(size)])?[0];
        let xf = Xf { x: unit(v3(&x)?), y: unit(v3(&y)?), z: unit(v3(&z)?), t: v3(&origin)? };
        m.sites.push(Site { name: n.into(), at: xf, size: s, taken: vec![] });
        Ok(())
    });
    e.register_fn("add_rock_result", |m: &mut Model, res: Map| -> Result<(), Box<EvalAltResult>> {
        if let Some(parts) = res.get("parts").and_then(|v| v.clone().into_array().ok()) {
            for p in parts {
                m.parts.push(p.try_cast::<Part>().ok_or_else(|| "add_rock_result: expected Part in parts".to_string())?);
            }
        }
        if let Some(sites) = res.get("sites").and_then(|v| v.clone().into_array().ok()) {
            for sd in sites {
                let sm = sd.read_lock::<Map>().ok_or_else(|| "add_rock_result: expected Map in sites".to_string())?;
                let sname = sm.get("name").ok_or_else(|| "add_rock_result: site missing name".to_string())?.to_string();
                let at = v3(&sm.get("at").ok_or_else(|| "add_rock_result: site missing at".to_string())?.clone().into_array()?)?;
                let sx = unit(v3(&sm.get("x").ok_or_else(|| "add_rock_result: site missing x".to_string())?.clone().into_array()?)?);
                let sy = unit(v3(&sm.get("y").ok_or_else(|| "add_rock_result: site missing y".to_string())?.clone().into_array()?)?);
                let sz_ax = unit(v3(&sm.get("z").ok_or_else(|| "add_rock_result: site missing z".to_string())?.clone().into_array()?)?);
                let ssz = pts2(&vec![sm.get("size").ok_or_else(|| "add_rock_result: site missing size".to_string())?.clone()])?[0];
                m.sites.push(Site { name: sname, at: Xf { x: sx, y: sy, z: sz_ax, t: at }, size: ssz, taken: vec![] });
            }
        }
        if let Some(ports) = res.get("ports").and_then(|v| v.clone().into_array().ok()) {
            for pd in ports {
                let pm = pd.read_lock::<Map>().ok_or_else(|| "add_rock_result: expected Map in ports".to_string())?;
                let pname = pm.get("name").ok_or_else(|| "add_rock_result: port missing name".to_string())?.to_string();
                let pos = v3(&pm.get("pos").ok_or_else(|| "add_rock_result: port missing pos".to_string())?.clone().into_array()?)?;
                let dir = unit(v3(&pm.get("dir").ok_or_else(|| "add_rock_result: port missing dir".to_string())?.clone().into_array()?)?);
                let kind = pm.get("kind").map(|k| k.to_string()).unwrap_or_default();
                let size = pm.get("size").map(f).transpose()?.unwrap_or(0.0);
                let radius = pm.get("radius").map(f).transpose()?.unwrap_or(size * 0.5);
                let gender = pm.get("gender").map(|k| k.to_string()).unwrap_or_else(|| "sym".into());
                m.ports.push(Port { name: pname, pos, dir, radius, kind, size, gender, footprint: None, bolt_span: None });
            }
        }
        Ok(())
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
        if let Some(fp) = p.footprint {
            out.insert("footprint".into(), Dynamic::from_array(vec![Dynamic::from_float(fp[0]), Dynamic::from_float(fp[1])]));
        }
        if let Some(bs) = p.bolt_span {
            out.insert("bolt_span".into(), Dynamic::from_array(vec![Dynamic::from_float(bs[0]), Dynamic::from_float(bs[1])]));
        }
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
    fn part_names_from(ps: Array) -> Result<Vec<String>, Box<EvalAltResult>> {
        ps.into_iter().map(|p| {
            if let Some(s) = p.clone().try_cast::<String>() { Ok(s) }
            else if let Some(part) = p.try_cast::<Part>() { Ok(part.name) }
            else { Err("expected part or part name".into()) }
        }).collect()
    }
    e.register_fn("separable", |m: &mut Model, ps: Array| -> Result<(), Box<EvalAltResult>> {
        for n in part_names_from(ps)? { if !m.separable.contains(&n) { m.separable.push(n); } }
        Ok(())
    });
    e.register_fn("separable", |m: &mut Model, p: Part| {
        if !m.separable.contains(&p.name) { m.separable.push(p.name); }
    });
    e.register_fn("separable", |m: &mut Model, s: &str| {
        let name = s.to_string();
        if !m.separable.contains(&name) { m.separable.push(name); }
    });
    e.register_fn("region", |m: &mut Model, ps: Array, reg: &str| -> Result<(), Box<EvalAltResult>> {
        for n in part_names_from(ps)? { m.regions.insert(n, reg.to_string()); }
        Ok(())
    });
    e.register_fn("region", |m: &mut Model, p: Part, reg: &str| {
        m.regions.insert(p.name, reg.to_string());
    });
    e.register_fn("region", |m: &mut Model, s: &str, reg: &str| {
        m.regions.insert(s.to_string(), reg.to_string());
    });
    // Read-only Rhai geometry inspection helpers
    let bounds_arr = |ps: &[Part]| -> Array {
        if ps.is_empty() { return vec![Dynamic::from_array(arr([0.0; 3])), Dynamic::from_array(arr([0.0; 3]))]; }
        let (a, b) = bounds(ps);
        vec![Dynamic::from_array(arr(a)), Dynamic::from_array(arr(b))]
    };
    let top_z_at = |ps: &[Part], x: f64, y: f64| -> Dynamic {
        if ps.is_empty() { return Dynamic::UNIT; }
        let (_, hi) = bounds(ps);
        let z_top = hi[2] + 50.0;
        let mut best: Option<f64> = None;
        for p in ps {
            if let Some((t, _)) = p.shoot([x, y, z_top], [0.0, 0.0, -1.0]) {
                let z = z_top - t;
                if best.is_none_or(|b| z > b) { best = Some(z); }
            }
        }
        best.map(Dynamic::from_float).unwrap_or(Dynamic::UNIT)
    };
    let shoot_parts = |ps: &[Part], o: V3, d: V3| -> Dynamic {
        let dir = unit(d);
        let mut best: Option<(f64, V3)> = None;
        for p in ps {
            if let Some((t, n)) = p.shoot(o, dir) {
                if best.is_none_or(|b| t < b.0) { best = Some((t, n)); }
            }
        }
        match best {
            Some((dist, normal)) => {
                let mut map = Map::new();
                map.insert("dist".into(), Dynamic::from_float(dist));
                map.insert("pos".into(), Dynamic::from_array(arr(add(o, mul(dir, dist)))));
                map.insert("normal".into(), Dynamic::from_array(arr(normal)));
                Dynamic::from_map(map)
            }
            None => Dynamic::UNIT,
        }
    };
    e.register_fn("bounds_of", move |m: &mut Model| bounds_arr(&m.parts));
    e.register_fn("bounds_of", move |c: &mut Child| bounds_arr(&c.parts));
    e.register_fn("bounds_of", move |p: &mut Part| bounds_arr(std::slice::from_ref(p)));
    e.register_fn("top_surface_at", move |m: &mut Model, x: Dynamic, y: Dynamic| -> Result<Dynamic, Box<EvalAltResult>> { Ok(top_z_at(&m.parts, f(&x)?, f(&y)?)) });
    e.register_fn("top_surface_at", move |c: &mut Child, x: Dynamic, y: Dynamic| -> Result<Dynamic, Box<EvalAltResult>> { Ok(top_z_at(&c.parts, f(&x)?, f(&y)?)) });
    e.register_fn("top_surface_at", move |p: &mut Part, x: Dynamic, y: Dynamic| -> Result<Dynamic, Box<EvalAltResult>> { Ok(top_z_at(std::slice::from_ref(p), f(&x)?, f(&y)?)) });
    e.register_fn("surface_hit", move |m: &mut Model, o: Array, d: Array| -> Result<Dynamic, Box<EvalAltResult>> { Ok(shoot_parts(&m.parts, v3(&o)?, v3(&d)?)) });
    e.register_fn("surface_hit", move |c: &mut Child, o: Array, d: Array| -> Result<Dynamic, Box<EvalAltResult>> { Ok(shoot_parts(&c.parts, v3(&o)?, v3(&d)?)) });
    e.register_fn("surface_hit", move |p: &mut Part, o: Array, d: Array| -> Result<Dynamic, Box<EvalAltResult>> { Ok(shoot_parts(std::slice::from_ref(p), v3(&o)?, v3(&d)?)) });

    fn place_child(m: &mut Model, n: &str, c: Child) {
        for mut p in c.parts { p.name = format!("{n}.{}", p.name); m.parts.push(p); }
        for mut s in c.sites { s.name = format!("{n}.{}", s.name); m.sites.push(s); }
        for mut q in c.ports { q.name = format!("{n}.{}", q.name); m.ports.push(q); }
        for mut mo in c.motions { mo.parts = mo.parts.into_iter().map(|pn| format!("{n}.{pn}")).collect(); m.motions.push(mo); }
        for sp in c.separable { m.separable.push(format!("{n}.{sp}")); }
        for (pn, reg) in c.regions { m.regions.insert(format!("{n}.{pn}"), reg); }
        for mut tr in c.traces {
            tr.step = m.traces.len() + 1;
            tr.child = format!("{n}.{}", tr.child);
            tr.host_endpoint = format!("{n}.{}", tr.host_endpoint);
            m.traces.push(tr);
        }
    }
    fn snap_child(m: &mut Model, n: &str, c: Child, child_port: &str, host_port: &str, roll_deg: f64) -> Result<(), Box<EvalAltResult>> {
        let cp = c.ports.iter().find(|p| p.name == child_port).ok_or_else(|| format!("snap {n}: child {} has no port {child_port}; ports: {:?}", c.gen, c.ports.iter().map(|p| &p.name).collect::<Vec<_>>()))?.clone();
        let hp = m.ports.iter().find(|p| p.name == host_port).ok_or_else(|| format!("snap {n}: host has no port {host_port}; ports: {:?}", m.ports.iter().map(|p| &p.name).collect::<Vec<_>>()))?.clone();
        let xf = layout::snap_port_to(&cp, &hp, roll_deg).map_err(|e| format!("snap {n}: {e}"))?;
        let (bolt_m, flange_m) = layout::port_backing_margins(&cp, &hp, &xf);
        let cgen = c.gen.clone();
        place_child(m, n, c.apply(&xf));
        let denom = cp.size.max(hp.size);
        let size_delta_pct = if denom > 0.0 { ((cp.size - hp.size).abs() / denom) * 100.0 } else { 0.0 };
        m.traces.push(AffinityTrace {
            step: m.traces.len() + 1,
            op: "snap".into(),
            child: n.into(),
            child_gen: cgen,
            child_endpoint: child_port.into(),
            host_endpoint: host_port.into(),
            kind: if !cp.kind.is_empty() { cp.kind.clone() } else { hp.kind.clone() },
            gender_pair: format!("{}->{}", cp.gender, hp.gender),
            child_size: cp.size,
            host_size: hp.size,
            size_delta_pct,
            child_footprint: cp.footprint,
            host_footprint: hp.footprint,
            child_bolt_span: cp.bolt_span,
            bolt_margin_mm: bolt_m,
            flange_margin_mm: flange_m,
            world_pos: hp.pos,
            host_dir: unit(hp.dir),
            roll_deg,
            site_uv: None,
            taken_rect: None,
        });
        Ok(())
    }
    fn on_site_child(m: &mut Model, n: &str, c: Child, host_site: &str, opts: &Map) -> Result<(), Box<EvalAltResult>> {
        let hs_idx = m.sites.iter().position(|s| s.name == host_site).ok_or_else(|| format!("on_site {n}: host has no site {host_site}; sites: {:?}", m.sites.iter().map(|s| &s.name).collect::<Vec<_>>()))?;
        let hs = m.sites[hs_idx].clone();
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
        let explicit_cs = opts.get("child_site").map(|d| d.to_string());
        let xf = if let Some(ref cs_name) = explicit_cs {
            let cs = c.sites.iter().find(|s| &s.name == cs_name).ok_or_else(|| format!("on_site {n}: child {} has no site {cs_name}; sites: {:?}", c.gen, c.sites.iter().map(|s| &s.name).collect::<Vec<_>>()))?;
            let h_flip = Xf { x: mul(h.x, -1.0), y: h.y, z: mul(h.z, -1.0), t: h.t };
            h_flip.after(&cs.at.inverse())
        } else {
            h
        };
        let placed = c.apply(&xf);
        let to_local = hs.at.inverse();
        let mating_site: Option<&Site> = if let Some(ref cs_name) = explicit_cs {
            placed.sites.iter().find(|s| &s.name == cs_name)
        } else {
            placed.sites.iter().find(|s| {
                let sz = unit(to_local.dir(s.at.z));
                let st = to_local.p(s.at.t);
                sz[2] < -0.95 && (st[2] + sink).abs() <= 25.0
            })
        };
        let (mut lo_u, mut hi_u, mut lo_v, mut hi_v) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        if let Some(cs) = mating_site {
            for sx in [-0.5, 0.5] {
                for sy in [-0.5, 0.5] {
                    let q = to_local.p(cs.at.p([sx * cs.size[0], sy * cs.size[1], 0.0]));
                    lo_u = lo_u.min(q[0]); hi_u = hi_u.max(q[0]);
                    lo_v = lo_v.min(q[1]); hi_v = hi_v.max(q[1]);
                }
            }
        } else {
            for p in &placed.parts {
                for &pt in &p.v {
                    let q = to_local.p(pt);
                    lo_u = lo_u.min(q[0]); hi_u = hi_u.max(q[0]);
                    lo_v = lo_v.min(q[1]); hi_v = hi_v.max(q[1]);
                }
            }
        }
        let mut taken_rect: Option<[f64; 4]> = None;
        let mut child_fp: Option<[f64; 2]> = None;
        if lo_u <= hi_u && lo_v <= hi_v {
            let cx = (lo_u + hi_u) * 0.5;
            let cy = (lo_v + hi_v) * 0.5;
            let hx = (hi_u - lo_u) * 0.5;
            let hy = (hi_v - lo_v) * 0.5;
            if !hs.free(cx, cy, hx, hy) {
                return Err(format!(
                    "on_site {n} on {host_site}: footprint [{:.1}, {:.1}]..[{:.1}, {:.1}] ({:.0}x{:.0} mm) does not fit unobstructed site {:.0}x{:.0} mm (taken: {:?})",
                    lo_u, lo_v, hi_u, hi_v, 2.0 * hx, 2.0 * hy, hs.size[0], hs.size[1], hs.taken
                ).into());
            }
            let rect = [lo_u, lo_v, hi_u, hi_v];
            m.sites[hs_idx].taken.push(rect);
            taken_rect = Some(rect);
            child_fp = Some([2.0 * hx, 2.0 * hy]);
        }
        let cgen = placed.gen.clone();
        place_child(m, n, placed);
        m.traces.push(AffinityTrace {
            step: m.traces.len() + 1,
            op: "on_site".into(),
            child: n.into(),
            child_gen: cgen,
            child_endpoint: explicit_cs.unwrap_or_else(|| "base".into()),
            host_endpoint: host_site.into(),
            kind: "site_mount".into(),
            gender_pair: "child->site".into(),
            child_size: child_fp.map(|fp| fp[0].min(fp[1])).unwrap_or(0.0),
            host_size: hs.size[0].min(hs.size[1]),
            size_delta_pct: 0.0,
            child_footprint: child_fp,
            host_footprint: Some(hs.size),
            child_bolt_span: None,
            bolt_margin_mm: None,
            flange_margin_mm: child_fp.map(|fp| [0.5 * (hs.size[0] - fp[0]), 0.5 * (hs.size[1] - fp[1])]),
            world_pos: target_t,
            host_dir: unit(hs.at.z),
            roll_deg: roll,
            site_uv: Some(pos),
            taken_rect,
        });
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
            if let Some(d) = w.get("footprint") {
                let fp = pts2(&vec![d.clone()])?[0];
                if !fp[0].is_finite() || !fp[1].is_finite() || fp[0] <= 0.0 || fp[1] <= 0.0 {
                    return Err(format!("port {n}: footprint [w, h] must be finite and > 0 mm").into());
                }
                p.footprint = Some(fp);
            }
            if let Some(d) = w.get("bolt_span") {
                let bs = pts2(&vec![d.clone()])?[0];
                if !bs[0].is_finite() || !bs[1].is_finite() || bs[0] <= 0.0 || bs[1] <= 0.0 {
                    return Err(format!("port {n}: bolt_span [bx, by] must be finite and > 0 mm").into());
                }
                p.bolt_span = Some(bs);
            }
        } else { p.radius = f(&what)?; }
        m.ports.push(p); Ok(())
    });
    e.register_fn("report", |m: &mut Model, k: &str, v: Dynamic| { m.report.insert(k.into(), v); });

    // Universal layout & symmetry mechanics (crates/shape/src/layout.rs)
    let circle_out = |pts: Vec<(V3, V3)>| -> Array {
        pts.into_iter().map(|(pos, dir)| {
            let mut m = Map::new();
            m.insert("pos".into(), Dynamic::from_array(arr(pos)));
            m.insert("dir".into(), Dynamic::from_array(arr(dir)));
            Dynamic::from_map(m)
        }).collect()
    };
    e.register_fn("pattern_circle", move |origin: Array, normal: Array, radius: Dynamic, count: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let c = f(&count)?.round();
        if c < 1.0 { return Err(format!("pattern_circle: count must be >= 1 (got {c})").into()); }
        let pts = layout::pattern_circle(v3(&origin)?, v3(&normal)?, f(&radius)?, c as usize, None)?;
        Ok(circle_out(pts))
    });
    e.register_fn("pattern_circle", move |origin: Array, normal: Array, radius: Dynamic, count: Dynamic, phase_deg: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let c = f(&count)?.round();
        if c < 1.0 { return Err(format!("pattern_circle: count must be >= 1 (got {c})").into()); }
        let pts = layout::pattern_circle(v3(&origin)?, v3(&normal)?, f(&radius)?, c as usize, Some(f(&phase_deg)?))?;
        Ok(circle_out(pts))
    });
    e.register_fn("pattern_rect", |origin: Array, normal: Array, w: Dynamic, h: Dynamic, cols: Dynamic, rows: Dynamic, inset: Dynamic, mode: &str| -> Result<Array, Box<EvalAltResult>> {
        let n = v3(&normal)?;
        if len(n) < 1e-6 { return Err(format!("pattern_rect: normal must be non-zero (got {n:?})").into()); }
        let fr = Xf { t: v3(&origin)?, ..Xf::face(n) };
        let rm = layout::RectPatternMode::parse(mode)?;
        let cc = f(&cols)?.max(0.0).round() as usize;
        let rr = f(&rows)?.max(0.0).round() as usize;
        let pts = layout::pattern_rect(&fr, f(&w)?, f(&h)?, cc, rr, f(&inset)?, rm)?;
        Ok(pts.into_iter().map(|p| Dynamic::from_array(arr(p))).collect())
    });
    let extract_parts = |ps: Array, who: &str| -> Result<Vec<Part>, Box<EvalAltResult>> {
        ps.into_iter().map(|p| p.try_cast::<Part>().ok_or_else(|| format!("{who}: expected Part or Array of Part").into())).collect()
    };
    e.register_fn("array_radial", |p: Part, origin: Array, axis: Array, count: Dynamic, phase_deg: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let c = f(&count)?.round();
        if c < 1.0 { return Err(format!("array_radial: count must be >= 1 (got {c})").into()); }
        let out = layout::array_radial(std::slice::from_ref(&p), v3(&origin)?, v3(&axis)?, c as usize, f(&phase_deg)?)?;
        Ok(out.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("array_radial", move |ps: Array, origin: Array, axis: Array, count: Dynamic, phase_deg: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let c = f(&count)?.round();
        if c < 1.0 { return Err(format!("array_radial: count must be >= 1 (got {c})").into()); }
        let parts = extract_parts(ps, "array_radial")?;
        let out = layout::array_radial(&parts, v3(&origin)?, v3(&axis)?, c as usize, f(&phase_deg)?)?;
        Ok(out.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("mirror_pair", |p: Part, origin: Array, normal: Array| -> Result<Array, Box<EvalAltResult>> {
        let n = v3(&normal)?;
        if len(n) < 1e-6 { return Err(format!("mirror_pair: normal must be non-zero (got {n:?})").into()); }
        let out = layout::mirror_pair(std::slice::from_ref(&p), v3(&origin)?, n);
        Ok(out.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("mirror_pair", move |ps: Array, origin: Array, normal: Array| -> Result<Array, Box<EvalAltResult>> {
        let n = v3(&normal)?;
        if len(n) < 1e-6 { return Err(format!("mirror_pair: normal must be non-zero (got {n:?})").into()); }
        let parts = extract_parts(ps, "mirror_pair")?;
        let out = layout::mirror_pair(&parts, v3(&origin)?, n);
        Ok(out.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("snap_port", |c: &mut Child, child_port: &str, target_pos: Array, target_dir: Array, roll_deg: Dynamic| -> Result<Child, Box<EvalAltResult>> {
        let cp = c.ports.iter().find(|p| p.name == child_port).ok_or_else(|| {
            format!("snap_port: child {} has no port {child_port}; ports: {:?}", c.gen, c.ports.iter().map(|p| &p.name).collect::<Vec<_>>())
        })?.clone();
        let xf = layout::snap_port(&cp, v3(&target_pos)?, v3(&target_dir)?, f(&roll_deg)?)?;
        Ok(c.apply(&xf))
    });
    e.register_fn("snap_port", |c: &mut Child, child_port: &str, target_pos: Array, target_dir: Array, target_kind: &str, roll_deg: Dynamic| -> Result<Child, Box<EvalAltResult>> {
        let cp = c.ports.iter().find(|p| p.name == child_port).ok_or_else(|| {
            format!("snap_port: child {} has no port {child_port}; ports: {:?}", c.gen, c.ports.iter().map(|p| &p.name).collect::<Vec<_>>())
        })?.clone();
        if !cp.kind.is_empty() && !target_kind.is_empty() && cp.kind != target_kind {
            return Err(format!("snap_port: port kind mismatch: child port '{child_port}' is '{}' but target kind is '{target_kind}'", cp.kind).into());
        }
        let xf = layout::snap_port(&cp, v3(&target_pos)?, v3(&target_dir)?, f(&roll_deg)?)?;
        Ok(c.apply(&xf))
    });

    // ISO metric fastener constructors & validators (crates/shape/src/fastener.rs)
    e.register_fn("iso_bolt_spec", |size_m: Dynamic| -> Result<Map, Box<EvalAltResult>> {
        let s = fastener::iso_bolt_spec(f(&size_m)?)?;
        let mut m = Map::new();
        m.insert("m".into(), Dynamic::from_float(s.m));
        m.insert("pitch".into(), Dynamic::from_float(s.pitch));
        m.insert("af".into(), Dynamic::from_float(s.af));
        m.insert("head_h".into(), Dynamic::from_float(s.head_h));
        m.insert("nut_h".into(), Dynamic::from_float(s.nut_h));
        m.insert("washer_od".into(), Dynamic::from_float(s.washer_od));
        m.insert("washer_t".into(), Dynamic::from_float(s.washer_t));
        m.insert("socket_d".into(), Dynamic::from_float(s.socket_d));
        m.insert("socket_k".into(), Dynamic::from_float(s.socket_k));
        m.insert("allen_s".into(), Dynamic::from_float(s.allen_s));
        m.insert("rivet_d".into(), Dynamic::from_float(s.rivet_d));
        m.insert("rivet_h".into(), Dynamic::from_float(s.rivet_h));
        m.insert("min_edge".into(), Dynamic::from_float(s.min_edge));
        m.insert("min_pitch".into(), Dynamic::from_float(s.min_pitch));
        Ok(m)
    });
    e.register_fn("hex_bolt_washer", |n: &str, m: Material, origin: Array, normal: Array, size_m: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let ps = fastener::hex_bolt_washer(n, m, v3(&origin)?, v3(&normal)?, f(&size_m)?, quality::detail_level())?;
        Ok(ps.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("hex_bolt_washer", |n: &str, m: Material, origin: Array, normal: Array, size_m: Dynamic, dl: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let ps = fastener::hex_bolt_washer(n, m, v3(&origin)?, v3(&normal)?, f(&size_m)?, f(&dl)?.round() as i64)?;
        Ok(ps.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("anchor_stud", |n: &str, m: Material, origin: Array, normal: Array, size_m: Dynamic, stickout: Dynamic, leveling_nut: bool| -> Result<Array, Box<EvalAltResult>> {
        let ps = fastener::anchor_stud(n, m, v3(&origin)?, v3(&normal)?, f(&size_m)?, f(&stickout)?, leveling_nut, quality::detail_level())?;
        Ok(ps.into_iter().map(Dynamic::from).collect())
    });
    e.register_fn("anchor_stud", |n: &str, m: Material, origin: Array, normal: Array, size_m: Dynamic, stickout: Dynamic, leveling_nut: bool, dl: Dynamic| -> Result<Array, Box<EvalAltResult>> {
        let ps = fastener::anchor_stud(n, m, v3(&origin)?, v3(&normal)?, f(&size_m)?, f(&stickout)?, leveling_nut, f(&dl)?.round() as i64)?;
        Ok(ps.into_iter().map(Dynamic::from).collect())
    });
    let cap_map = |ps: Vec<Part>, cutter: Option<Part>| -> Map {
        let mut out = Map::new();
        out.insert("parts".into(), Dynamic::from_array(ps.into_iter().map(Dynamic::from).collect()));
        out.insert("cutter".into(), match cutter { Some(c) => Dynamic::from(c), None => Dynamic::UNIT });
        out
    };
    e.register_fn("socket_cap", move |n: &str, m: Material, origin: Array, normal: Array, size_m: Dynamic, counterbore: bool| -> Result<Map, Box<EvalAltResult>> {
        let (ps, cb) = fastener::socket_cap(n, m, v3(&origin)?, v3(&normal)?, f(&size_m)?, counterbore, quality::detail_level())?;
        Ok(cap_map(ps, cb))
    });
    e.register_fn("socket_cap", move |n: &str, m: Material, origin: Array, normal: Array, size_m: Dynamic, counterbore: bool, dl: Dynamic| -> Result<Map, Box<EvalAltResult>> {
        let (ps, cb) = fastener::socket_cap(n, m, v3(&origin)?, v3(&normal)?, f(&size_m)?, counterbore, f(&dl)?.round() as i64)?;
        Ok(cap_map(ps, cb))
    });
    e.register_fn("rivet_domed", |n: &str, m: Material, origin: Array, normal: Array, size_m: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        fastener::rivet_domed(n, m, v3(&origin)?, v3(&normal)?, f(&size_m)?, quality::detail_level()).map_err(|e| e.into())
    });
    e.register_fn("rivet_domed", |n: &str, m: Material, origin: Array, normal: Array, size_m: Dynamic, dl: Dynamic| -> Result<Part, Box<EvalAltResult>> {
        fastener::rivet_domed(n, m, v3(&origin)?, v3(&normal)?, f(&size_m)?, f(&dl)?.round() as i64).map_err(|e| e.into())
    });
    e.register_fn("validate_fastener_pattern", |points: Array, size_m: Dynamic| -> Result<(), Box<EvalAltResult>> {
        fastener::validate_fastener_pattern(&pts3(&points)?, f(&size_m)?, None, None).map_err(|e| e.into())
    });
    e.register_fn("validate_fastener_pattern_rect", |points: Array, size_m: Dynamic, hx: Dynamic, hy: Dynamic| -> Result<(), Box<EvalAltResult>> {
        fastener::validate_fastener_pattern(&pts3(&points)?, f(&size_m)?, Some([f(&hx)?, f(&hy)?]), None).map_err(|e| e.into())
    });
    e.register_fn("validate_fastener_pattern_circle", |points: Array, size_m: Dynamic, radius: Dynamic| -> Result<(), Box<EvalAltResult>> {
        fastener::validate_fastener_pattern(&pts3(&points)?, f(&size_m)?, None, Some(f(&radius)?)).map_err(|e| e.into())
    });
    e.register_fn("validate_fastener_pattern_poly", |points: Array, size_m: Dynamic, outline_2d: Array| -> Result<(), Box<EvalAltResult>> {
        fastener::validate_fastener_pattern_poly(&pts3(&points)?, f(&size_m)?, &pts2(&outline_2d)?).map_err(|e| e.into())
    });
    e.register_fn("validate_fastener_clearance", |points: Array, normal: Array, size_m: Dynamic, kind: &str, plate_t: Dynamic, counterbore: bool, obstacles: Array| -> Result<(), Box<EvalAltResult>> {
        let mut obs = Vec::with_capacity(obstacles.len());
        for q in obstacles {
            let pair = q.into_array().map_err(|t| format!("validate_fastener_clearance: each obstacle must be [lo3, hi3], not {t}"))?;
            if pair.len() != 2 {
                return Err("validate_fastener_clearance: each obstacle must be [lo3, hi3]".into());
            }
            let lo = v3(&pair[0].clone().into_array().map_err(|t| format!("validate_fastener_clearance: obstacle lo must be [x,y,z], not {t}"))?)?;
            let hi = v3(&pair[1].clone().into_array().map_err(|t| format!("validate_fastener_clearance: obstacle hi must be [x,y,z], not {t}"))?)?;
            obs.push((lo, hi));
        }
        fastener::validate_fastener_clearance(&pts3(&points)?, v3(&normal)?, f(&size_m)?, kind, f(&plate_t)?, counterbore, &obs).map_err(|e| e.into())
    });
    // Measured surface-to-surface clearance validators (crates/shape/src/touch.rs)
    e.register_fn("surface_clearance", |a: Part, b: Part| -> Result<f64, Box<EvalAltResult>> {
        touch::surface_clearance(std::slice::from_ref(&a), std::slice::from_ref(&b)).map_err(|e| e.into())
    });
    e.register_fn("surface_clearance", move |a: Array, b: Array| -> Result<f64, Box<EvalAltResult>> {
        touch::surface_clearance(&extract_parts(a, "surface_clearance")?, &extract_parts(b, "surface_clearance")?).map_err(|e| e.into())
    });
    e.register_fn("surface_clearance", move |a: Part, b: Array| -> Result<f64, Box<EvalAltResult>> {
        touch::surface_clearance(std::slice::from_ref(&a), &extract_parts(b, "surface_clearance")?).map_err(|e| e.into())
    });
    e.register_fn("surface_clearance", move |a: Array, b: Part| -> Result<f64, Box<EvalAltResult>> {
        touch::surface_clearance(&extract_parts(a, "surface_clearance")?, std::slice::from_ref(&b)).map_err(|e| e.into())
    });
    e.register_fn("validate_clearance", |a: Part, b: Part, min_mm: Dynamic, label: &str| -> Result<f64, Box<EvalAltResult>> {
        touch::require_clearance(std::slice::from_ref(&a), std::slice::from_ref(&b), f(&min_mm)?, label).map_err(|e| e.into())
    });
    e.register_fn("validate_clearance", move |a: Array, b: Array, min_mm: Dynamic, label: &str| -> Result<f64, Box<EvalAltResult>> {
        touch::require_clearance(&extract_parts(a, "validate_clearance")?, &extract_parts(b, "validate_clearance")?, f(&min_mm)?, label).map_err(|e| e.into())
    });
    e.register_fn("validate_clearance", move |a: Part, b: Array, min_mm: Dynamic, label: &str| -> Result<f64, Box<EvalAltResult>> {
        touch::require_clearance(std::slice::from_ref(&a), &extract_parts(b, "validate_clearance")?, f(&min_mm)?, label).map_err(|e| e.into())
    });
    e.register_fn("validate_clearance", move |a: Array, b: Part, min_mm: Dynamic, label: &str| -> Result<f64, Box<EvalAltResult>> {
        touch::require_clearance(&extract_parts(a, "validate_clearance")?, std::slice::from_ref(&b), f(&min_mm)?, label).map_err(|e| e.into())
    });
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
    csg::validate_motions(&m.parts, &m.motions).map_err(|e| vec![format!("generator fault in {name}.rhai, please report: {e}")])?;
    for x in &m.motions {
        if let Some((a, b, at, vol)) = csg::strikes(&m.parts, x).map_err(|e| vec![format!("generator fault in {name}.rhai, please report: {e}")])? {
            return Err(vec![format!("generator fault in {name}.rhai, please report: {a} cuts into {b} by {vol:.0} mm3 after {} {at:.0} {}", if x.turn { "turning" } else { "sliding" }, if x.turn { "degrees" } else { "mm" })]);
        }
    }
    let typed: Vec<Value> = m.ports.iter().filter(|p| !p.kind.is_empty()).map(|p| {
        let mut v = json!({"name": p.name, "kind": p.kind, "size": p.size, "gender": p.gender, "pos": p.pos, "dir": p.dir});
        if let Some(fp) = p.footprint { v["footprint"] = json!(fp); }
        if let Some(bs) = p.bolt_span { v["bolt_span"] = json!(bs); }
        v
    }).collect();
    let mut made = finish(m.parts, m.ports, m.frames)?.with(m.sites);
    made.motions = m.motions;
    made.traces = m.traces;
    if !made.traces.is_empty() { made.report["affinity_traces"] = json!(made.traces); }
    if !m.separable.is_empty() { made.report["_separable"] = json!(m.separable); }
    if !m.regions.is_empty() { made.report["_regions"] = json!(m.regions); }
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
        let child = Child { parts: cm.parts, sites: cm.sites, ports: cm.ports, motions: cm.motions, separable: cm.separable, regions: cm.regions, traces: cm.traces, gen: "test_child".into() };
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
        assert!(e.eval_with_scope::<Model>(&mut scope, r#"
            let host = model();
            host.port("out", [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], #{ kind: "duct", size: 140.0, gender: "female" });
            host.snap("c", ch, "in", "out");
            host
        "#).is_err(), "size mismatch > 5% must fail");
        let ok_site: Model = e.eval_with_scope(&mut scope, r#"
            let host = model();
            host.add(block("wall", fitting(), [-200.0, -50.0, 0.0], [200.0, 50.0, 200.0]));
            host.site("front", [0.0, -1.0, 0.0], [0.0, -50.0, 100.0], [400.0, 200.0]);
            host.on_site("c", ch, "front", #{ pos: [0.25, 0.5], sink: 4.0, child_site: "back" });
            // Second child placed beside first (u=0.75) succeeds, while overlapping (u=0.25) fails
            host.on_site("c2", ch, "front", #{ pos: [0.75, 0.5], sink: 4.0, child_site: "back" });
            let si = host.site_info("c.back");
            if vlen(vsub(si.at, [-100.0, -46.0, 100.0])) > 1e-3 { throw `site at ${si.at}`; }
            if vdot(si.z, [0.0, 1.0, 0.0]) < 0.999 { throw `site normal ${si.z}`; }
            let b = bounds_of(host);
            let tz = top_surface_at(host, 0.0, 0.0);
            if tz == () || tz < 199.0 { throw `top_surface_at ${tz}`; }
            host
        "#).expect("on_site flush mount and occupancy");
        assert_eq!(ok_site.sites[0].taken.len(), 2);
        assert!(e.eval_with_scope::<Model>(&mut scope, r#"
            let host = model();
            host.site("front", [0.0, -1.0, 0.0], [0.0, -50.0, 100.0], [400.0, 200.0]);
            host.on_site("c1", ch, "front", #{ pos: [0.5, 0.5], child_site: "back" });
            host.on_site("c2", ch, "front", #{ pos: [0.5, 0.5], child_site: "back" });
            host
        "#).is_err(), "overlapping on_site placement must fail");
        assert!(e.eval_with_scope::<Model>(&mut scope, r#"
            let host = model();
            host.site("tiny", [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [40.0, 40.0]);
            host.on_site("c1", ch, "tiny");
            host
        "#).is_err(), "oversized child on small site must fail");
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
    #[test]
    fn milestone2_poly_organic_cloth_rhai_bindings_work_end_to_end() {
        let e = engine();
        // 1. poly.rs kernels: formed_sheet, curved_shell, loft_frames_ex, surface_frame, conformal_tread
        let poly_m: Model = e.eval(r#"
            let m = model();
            let st = mat("M_TestSheet", [0.4, 0.42, 0.45], 0.1, 0.35, "painted_sheet_steel");
            let fs = formed_sheet("panel", st, [[-120.0, -80.0], [120.0, -80.0], [120.0, 80.0], [-120.0, 80.0]], 2.5, 24.0, 10.0, 3.0);
            m.add(fs);
            let sf = surface_frame(fs, [120.0, 0.0, 12.0], [0.0, 0.0, 1.0]);
            if sf == () || vlen(sf.z) < 0.99 { throw `bad surface_frame ${sf}`; }
            let cs = curved_shell("visor", st, [[-60.0, 0.0], [-40.0, 35.0], [0.0, 50.0], [40.0, 35.0], [60.0, 0.0]], 70.0, 2.8, 5.0, 8);
            m.add(cs.moved([0.0, 200.0, 0.0]));
            let lf = loft_frames_ex("taper_box", st, [
                [[0.0, -220.0, 0.0], [0.0, 0.0, 1.0], [[-30.0, -20.0], [30.0, -20.0], [30.0, 20.0], [-30.0, 20.0]]],
                [[0.0, -220.0, 80.0], [0.0, 0.0, 1.0], [[-20.0, -15.0], [20.0, -15.0], [20.0, 15.0], [-20.0, 15.0]]]
            ], true, 2.0);
            m.add(lf);
            let rb = mat("M_TestRubber", [0.04, 0.04, 0.04], 0.0, 0.85, "tire_rubber");
            let tr = conformal_tread("tread", rb, 370.0, 245.0, 4, 14, 14.0, 3.5, 2.5, 7);
            m.add(tr.moved([600.0, 0.0, 370.0]));
            m
        "#).expect("poly.rs Rhai bindings");
        assert_eq!(poly_m.parts.len(), 4);
        assert!(poly_m.parts.iter().all(|p| p.faults().is_empty() && p.volume() > 0.0));

        // 2. organic.rs kernels: faceted_solid_ex, fracture_cluster, crystal_cluster, top_ledge_site, add_top_ledge_site
        let org_m: Model = e.eval(r#"
            let m = model();
            let mr = mat("M_Rock", [0.3, 0.3, 0.32], 0.0, 0.88, "granite");
            let mc = mat("M_Crys", [0.4, 0.7, 0.9], 0.0, 0.12, "crystal");
            let b = faceted_solid_ex("boulder", mr, [450.0, 380.0, 320.0], 14, 11, true, 2, 8.0);
            m.add(b);
            let cl = fracture_cluster("cl", mr, [900.0, 800.0, 600.0], 3, 11);
            for p in cl { m.add(p.moved([1200.0, 0.0, 0.0])); }
            let host = extrude("plinth", mr, [[-260.0, -260.0], [260.0, -260.0], [260.0, 260.0], [-260.0, 260.0]], 200.0).moved([0.0, 1200.0, 0.0]);
            m.add(host);
            let crys = crystal_cluster("qtz", mc, mr, host, 4, 420.0, 65.0, 11);
            m.add(crys);
            let s_arr = top_ledge_site([host], 10000.0, 15.0);
            if s_arr == () || s_arr.size[0] * s_arr.size[1] < 10000.0 { throw `top_ledge_site failed ${s_arr}`; }
            let s_mod = top_ledge_site(m, 10000.0, 15.0);
            if s_mod == () { throw "top_ledge_site(model) failed"; }
            if !m.add_top_ledge_site("top", 10000.0, 15.0) { throw "add_top_ledge_site failed"; }
            m
        "#).expect("organic.rs Rhai bindings");
        assert!(!org_m.sites.is_empty() && org_m.sites[0].name == "top");
        assert!(org_m.parts.iter().all(|p| p.faults().is_empty() && p.volume() > 0.0));

        // 3. cloth.rs kernels: sim_cloth_sheet_ex, sim_cloth_canopy_ex, stitch_edge_to_curve, sim_cloth_panels_coupled, sim_cloth_bag_ex, sim_cloth_wall
        let cloth_m: Model = e.eval(r#"
            let m = model();
            let mc = mat("M_Canvas", [0.48, 0.44, 0.30], 0.0, 0.94, "canvas_heavy");
            let mb = mat("M_Burlap", [0.44, 0.39, 0.28], 0.0, 0.94, "burlap_jute");

            let g = [];
            for i in 0..7 {
                let row = [];
                for j in 0..7 { row.push([i * 100.0, j * 100.0, 500.0]); }
                g.push(row);
            }
            let sh = sim_cloth_sheet_ex("sh", mc, g, [[0,0],[6,0],[6,6],[0,6]], [], [], 0.0, #{
                slack: 1.03, wind: [80.0, 40.0, 0.0], bend_stiff: 0.22, iters: 45, thickness: 3.2, seed: 3
            });
            if !sh.converged { throw "sheet not converged"; }
            m.add(sh.part);

            let ridge = [[0.0, -1100.0, 1400.0], [0.0, 1100.0, 1400.0], 28.0];
            let can = sim_cloth_canopy_ex(
                "tent_roof", mc,
                [[-1000.0, -1050.0, 30.0], [1000.0, -1050.0, 30.0], [1000.0, 1050.0, 30.0], [-1000.0, 1050.0, 30.0]],
                13, 13, "ridge_drape", [ridge], [], 0.0,
                #{ ridge_collider_idx: 0, slack: 1.015, wind: [120.0, 40.0, 0.0], iters: 50, thickness: 3.2, seed: 5 }
            );
            if !can.converged || can.attachment_frames.corner_00 == () { throw "canopy failed"; }
            let stitched = stitch_edge_to_curve(can.edge_frames.v_hi, 7);
            if stitched.len() != 7 { throw "stitch_edge_to_curve len mismatch"; }

            // Coupled panels test
            let rear_g = [];
            for i in 0..5 {
                let u = i.to_float() / 4.0;
                let row = [];
                for j in 0..7 {
                    let top = stitched[j];
                    row.push([top[0], top[1], 30.0 + u * (top[2] - 30.0)]);
                }
                rear_g.push(row);
            }
            let r_nv = can.grid[0].len();
            let seams = [];
            for j in 0..7 {
                let ru = (j * (can.grid.len() - 1)) / 6;
                seams.push(#{ panel_a: 0, uv_a: [ru, r_nv - 1], panel_b: 1, uv_b: [4, j], rest_offset_mm: 0.0, stiffness: 0.99 });
            }
            let coupled = sim_cloth_panels_coupled([
                #{ name: "roof_c", mat: mc, grid: can.grid, pins: [[0,0],[0,r_nv-1],[can.grid.len()-1,0],[can.grid.len()-1,r_nv-1],[can.grid.len()/2,0],[can.grid.len()/2,r_nv-1]], slack: 1.005, bend_stiff: 0.22, wind: [100.0, 40.0, 0.0], thickness: 3.2, seed: 5 },
                #{ name: "gable_c", mat: mc, grid: rear_g, pins: [[0,0],[0,3],[0,6]], slack: 1.01, bend_stiff: 0.22, wind: [0.0, 80.0, 0.0], thickness: 3.2, seed: 9 }
            ], seams, [ridge], [], 0.0, 9810.0, 35);
            for p_res in coupled { m.add(p_res.part); }

            // Bag & coupled wall + separable/region test
            let bag_ex = sim_cloth_bag_ex("sack_up", mb, #{ upright: true, length: 460.0, width: 400.0, height: 640.0, nu: 12, nv: 16, seed: 5, fill_fraction: 0.86, granular_stiffness: 0.72, seam_stiffness: 0.9, friction: 0.6 });
            if bag_ex.neck_ring.len() != 16 || bag_ex.neck_radius_mm <= 10.0 { throw "bag_ex neck_ring failed"; }
            m.add(bag_ex.part.moved([-1200.0, 0.0, 0.0]));

            let wall = sim_cloth_wall([
                #{ name: "bag_0", mat: mb, course: 0, center_xy: [0.0, 1500.0], yaw_deg: 0.0, base_z_hint: 0.0, length: 500.0, width: 320.0, height: 160.0, nu: 10, nv: 12, seed: 1 },
                #{ name: "bag_1", mat: mb, course: 0, center_xy: [460.0, 1500.0], yaw_deg: 0.0, base_z_hint: 0.0, length: 500.0, width: 320.0, height: 160.0, nu: 10, nv: 12, seed: 2 },
                #{ name: "bag_2", mat: mb, course: 1, center_xy: [230.0, 1500.0], yaw_deg: 0.0, base_z_hint: 112.0, length: 500.0, width: 320.0, height: 160.0, nu: 10, nv: 12, seed: 3 }
            ], #{ floor_z: 0.0, settle_iters: 14, cover: () });
            if wall.bags.len() != 3 || wall.cover != () { throw "wall bags count failed"; }
            for b in wall.bags {
                m.add(b.part);
                m.separable(b.part);
                m.region(b.part, b.part.name);
            }
            m
        "#).expect("cloth.rs Rhai bindings");
        assert!(cloth_m.separable.len() == 3 && cloth_m.regions.len() == 3);
        let made = finish(cloth_m.parts, cloth_m.ports, cloth_m.frames).expect("all cloth parts valid");
        assert!(made.parts.iter().all(|p| p.faults().is_empty() && p.volume() > 0.0));
    }
    #[test]
    fn upgraded_works_hardware_and_rigging_kits_produce_closed_solids_across_lods() {
        let mut e = engine();
        let mut all = rhai::module_resolvers::ModuleResolversCollection::new();
        for d in dirs() { all.push(rhai::module_resolvers::FileModuleResolver::new_with_path(d)); }
        e.set_module_resolver(all);

        let prev_tol = shape::quality::tol();
        for (dl, tol) in [(0, Some(0.8)), (1, Some(0.2)), (2, Some(0.02))] {
            shape::quality::set(tol);
            assert_eq!(shape::quality::detail_level(), dl);
            let src = r#"
                import "_works" as n;
                import "_hardware" as hw;
                import "_rigging" as rig;

                let m = model();
                let m_paint = n::paint_of("M_P", [0.2, 0.4, 0.5], 0.02, 0.4, "painted_sheet_steel");
                let m_lens = n::paint_of("M_L", [0.8, 0.9, 0.95], 0.0, 0.08, "optical_polycarbonate");
                let m_ret = n::paint_of("M_R", [0.95, 0.65, 0.08], 0.0, 0.15, "retroreflector");
                let m_wood = n::paint_of("M_W", [0.45, 0.28, 0.14], 0.0, 0.48, "sealed_hardwood");
                let m_rope = n::paint_of("M_Rope", [0.55, 0.48, 0.34], 0.0, 0.92, "cord_hemp");

                // _works: gauge with glass lens, weld_bead (map & polyline)
                m.add(n::gauge("g", [0.0, 0.0, 100.0], [0.0, -1.0, 0.0], 45.0));
                m.add(n::weld_bead("wb_ring", m_paint, #{ o: [0.0, 0.0, 200.0], axis: [0.0, 0.0, 1.0], r: 115.0 }, 6.0, 2.0));
                m.add(n::weld_bead("wb_line", n::steel(), [[-100.0, 0.0, 0.0], [100.0, 0.0, 0.0]], 6.0, 2.0));

                // _hardware: counterbored_screw + cut pocket
                let plate = block("plate", n::steel(), [-60.0, -40.0, 0.0], [60.0, 40.0, 16.0]);
                let cb = hw::counterbored_screw("cb", screw_steel(), [0.0, 0.0, 16.0], [0.0, 0.0, 1.0], 5.5, 5.0);
                m.add(cut(plate, [cb.cutter]));
                m.add(cb.parts);
                let cb_hi = bounds_of(cb.parts[0])[1][2];
                if cb_hi > 16.0 { throw `counterbored_screw protruded above surface: ${cb_hi}`; }

                // _hardware: interlock_pair
                let il = hw::interlock_pair("il", n::concrete(), [200.0, 0.0, 100.0], [1.0, 0.0, 0.0], 60.0, 35.0, 120.0, 3.0);
                m.add(il.male_part);
                let host_b = block("hb", n::concrete(), [200.0, -100.0, 0.0], [320.0, 100.0, 200.0]);
                m.add(cut(host_b, [il.female_cutter]).moved([120.0, 0.0, 0.0]));

                // _hardware: service_hatch, optical_lens_module, valve_assembly, ergonomic_handle, reflector_marker, rail_clamp_interface
                m.add(hw::service_hatch("hatch", n::steel(), m_paint, n::bright(), [-300.0, 0.0, 200.0], [0.0, -1.0, 0.0], 260.0, 320.0, 16.0));
                m.add(hw::optical_lens_module("sig", m_paint, n::rubber(), m_lens, [0.0, -250.0, 300.0], [0.0, -1.0, 0.0], 80.0, 45.0, [0.1, 0.95, 0.2], 4.0, 75.0, true));
                let val = hw::valve_assembly("val", n::brass(), n::bright(), n::iron(), [500.0, 0.0, 200.0], [0.0, 0.0, 1.0], 115.0, true, m_paint);
                m.add(val.parts);
                if val.guard_inner_r < val.wheel_r + 8.0 { throw `valve guard clearance too tight`; }
                m.add(hw::ergonomic_handle("hdl", m_wood, [700.0, 0.0, 0.0], [0.0, 0.0, 1.0], 320.0, 18.0, 13.0, 14.0, 10.0, 44.0, n::steel()));
                m.add(hw::reflector_marker("ref", n::steel(), m_ret, n::bright(), [900.0, 0.0, 100.0], [0.0, -1.0, 0.0], 90.0, 45.0, 12.0));
                m.add(hw::reflector_marker("ref_top", n::steel(), m_ret, n::bright(), [900.0, 150.0, 100.0], [0.0, 0.0, 1.0], 90.0, 45.0, 12.0));
                m.add(hw::service_hatch("hatch_top", n::steel(), m_paint, n::bright(), [-300.0, 350.0, 200.0], [0.0, 0.0, -1.0], 260.0, 320.0, 16.0));
                m.add(hw::rail_clamp_interface("rc", n::steel(), screw_steel(), [1100.0, 0.0, 50.0], 60.0, 6, true));

                // _hardware: vehicle shared sub-assemblies
                m.add(hw::axle_unit("ax", n::iron(), [0.0, 600.0, 370.0], 720.0, 34.0, true));
                let wc = hw::wheel_carrier("wc", n::iron(), [720.0, 600.0, 370.0], 1.0, 42.0, 140.0);
                m.add(wc.parts);
                m.add(hw::suspension_corner("sl", n::iron(), n::steel(), [520.0, 600.0, 540.0], [520.0, 600.0, 370.0], 45.0, 22.0, true));
                m.add(hw::suspension_corner("sc", n::iron(), n::steel(), [-520.0, 600.0, 540.0], [-520.0, 600.0, 370.0], 45.0, 22.0, false));
                m.add(hw::vehicle_optics("vo", m_paint, n::rubber(), m_lens, [300.0, 900.0, 600.0], [0.0, 1.0, 0.0], 120.0, 80.0, [1.0, 0.95, 0.8], 3.0));

                // _rigging: grommet_eyelet, pole_collar, guy_rig (ground_stake + rope_span)
                let grom = rig::grommet_eyelet("gr", n::brass(), [-400.0, -400.0, 40.0], [0.0, 0.0, 1.0], 8.0, 18.0, 4.0);
                let tarp_tab = block("tt", m_rope, [-440.0, -440.0, 38.0], [-360.0, -360.0, 42.0]);
                m.add(cut(tarp_tab, [grom.cutter]));
                m.add(grom.eyelet);
                let col = rig::pole_collar("pc", n::steel(), [-600.0, -400.0, 1200.0], [0.0, 0.0, 1.0], 31.0, 5.0, [-1.0, -1.0, 0.0]);
                m.add(col.parts);
                m.add(rig::guy_rig("grig", m_rope, n::steel(), col.eye_pos, [-1200.0, -1000.0, 0.0], 6.0, 14.0));
                m
            "#;
            let m: Model = e.eval(src).unwrap_or_else(|err| panic!("dl={dl}: {err}"));
            assert!(m.parts.iter().any(|p| p.name == "g_glass"), "dl={dl}: gauge missing _glass lens");
            let made = finish(m.parts, m.ports, m.frames).unwrap_or_else(|err| panic!("dl={dl} finish: {err:?}"));
            assert!(made.parts.iter().all(|p| p.faults().is_empty() && p.volume() > 0.0));
        }
        shape::quality::set(prev_tol);
    }

    #[test]
    fn rock_primitive_rhai_bindings_work_end_to_end() {
        let e = engine();
        let src = r#"
            let m = model();
            let m_sand = mat("M_Sand", [0.58, 0.44, 0.30], 0.0, 0.90, "sandstone");
            let m_bas = mat("M_Bas", [0.20, 0.21, 0.23], 0.0, 0.88, "basalt");
            let r1 = rock_solid("r1", m_sand, #{ archetype: "mesa", size: [2000.0, 1700.0, 1400.0], strata: 0.7, seed: 17 });
            let r2 = rock_solid("r2", m_sand, #{ archetype: "cliff", size: [1800.0, 1600.0, 1800.0], strata: 0.6, seed: 23 }).moved([3400.0, 0.0, 0.0]);
            let met = rock_measure(r1);
            if met.top_plateau_area_mm2 < 100000.0 { throw `small plateau: ${met.top_plateau_area_mm2}`; }
            let anc = rock_measure_anchor(r1, [1.0, 0.0, 0.0], 200.0, 1100.0);
            if anc.width_mm <= 0.0 { throw "bad anchor"; }

            let cl = rock_cluster_solid("cl", m_sand, #{ archetype: "boulder", size: [1400.0, 1200.0, 900.0], count: 3, intersection: "carve", accent_mat: m_bas, seed: 5 });
            if cl.parts.len() < 2 { throw "expected carved cluster parts"; }

            let fp = rock_fuse_prune([r1, r2], "separate", 0.0, 2.0);
            if fp.parts.len() != 2 { throw "expected 2 separated rocks"; }

            let br = rock_connect("br", m_sand, r1, r2, #{ format: "bridge", width_mm: 800.0, clearance_mm: 650.0, seed: 7 });
            if br.ports.len() != 2 || br.waypoints.len() < 5 { throw "bad bridge connect"; }
            m.add_rock_result(br);

            let oh = rock_connect("oh", m_sand, r1, r2, #{ format: "overhang", overhang_reach_mm: 1000.0, clearance_mm: 850.0, seed: 9 });
            if oh.ports.len() != 1 { throw "bad overhang connect"; }

            let wk = rock_connect("wk", m_sand, r1, r2, #{ format: "walkway_mountain", walkway_width_mm: 800.0, walkway_headroom_mm: 1500.0, max_grade_deg: 28.0, seed: 11 });
            if wk.waypoints.len() < 5 || wk.ports.len() != 2 { throw "bad walkway connect"; }
            m
        "#;
        let m: Model = e.eval(src).expect("rock Rhai bindings");
        assert!(!m.parts.is_empty());
        assert_eq!(m.ports.len(), 2);
        assert!(m.sites.iter().any(|s| s.name == "bridge_deck"));
        let made = finish(m.parts, m.ports, m.frames).expect("valid rock output");
        assert!(made.parts.iter().all(|p| p.faults().is_empty()));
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
