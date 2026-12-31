//! Solid parts shared by every generator. Units are millimetres, z is up. Every constructor returns a closed solid with UVs at one real scale.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::f64::consts::TAU;

pub mod bvh;
pub mod collision;
pub mod touch;
pub mod verify;
pub mod render;
#[cfg(feature = "gpu")]
pub mod render_gpu;
pub mod csg;
pub mod materials;
pub mod quality;
pub mod relief;
pub mod style;
pub mod atlas;
pub mod poly;
pub mod organic;
pub mod cloth;
pub mod foliage;
pub mod text;
pub mod layout;
pub mod fastener;
pub mod sdf;
pub mod rock;
pub type V3 = [f64; 3];
/// One UV unit is this many millimetres on the surface, on every part (standard panel tile is 150 cm).
pub const UV_TILE_MM: f64 = 1500.0;

pub fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn mul(a: V3, k: f64) -> V3 { [a[0] * k, a[1] * k, a[2] * k] }
pub fn dot(a: V3, b: V3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn len(a: V3) -> f64 { dot(a, a).sqrt() }
pub fn unit(a: V3) -> V3 { let l = len(a); if l < 1e-12 { [0.0, 0.0, 1.0] } else { mul(a, 1.0 / l) } }
pub fn lerp(a: V3, b: V3, t: f64) -> V3 { add(mul(a, 1.0 - t), mul(b, t)) }
/// Any direction at right angles to `t`, steady for nearby `t`.
pub fn side(t: V3) -> V3 { unit(cross(t, if t[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] })) }

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Material { pub name: &'static str, pub color: [f64; 3], pub metallic: f64, pub roughness: f64, pub emissive: [f64; 3], pub strength: f64,
    /// what it is made of, a name in materials.yaml: its grain, its wear and what shows where it is worn; empty when nobody said
    pub of: &'static str }
impl Material {
    pub const fn new(name: &'static str, color: [f64; 3], metallic: f64, roughness: f64) -> Material { Material { name, color, metallic, roughness, emissive: [0.0; 3], strength: 0.0, of: "" } }
    pub const fn of(self, substance: &'static str) -> Material { Material { of: substance, ..self } }
    pub const fn lit(self, emissive: [f64; 3], strength: f64) -> Material { Material { emissive, strength, ..self } }
    pub const fn glow(name: &'static str, color: [f64; 3], strength: f64) -> Material { Material { name, color: [0.02, 0.02, 0.02], metallic: 0.0, roughness: 0.3, emissive: color, strength, of: "" } }
}
/// Dark steel for every fitting: clamps, flanges, hinges, locks.
pub const FITTING: Material = Material::new("M_Fitting_Steel", [0.42, 0.43, 0.45], 1.0, 0.4).of("steel");
/// Fasteners read apart from what they hold: black-oxide socket screws, bright zinc bolts, nuts and washers, plain aluminium rivets.
pub const SCREW: Material = Material::new("M_Screw_BlackOxide", [0.035, 0.035, 0.04], 0.85, 0.32).of("steel");
pub const ZINC: Material = Material::new("M_Bolt_Zinc", [0.78, 0.79, 0.76], 1.0, 0.22).of("galvanized");
pub const RIVET: Material = Material::new("M_Rivet_Aluminium", [0.86, 0.86, 0.84], 1.0, 0.5).of("steel");

/// A turn and a move.
#[derive(Clone, Copy, Debug)]
pub struct Xf { pub x: V3, pub y: V3, pub z: V3, pub t: V3 }
impl Xf {
    pub const ID: Xf = Xf { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0], t: [0.0; 3] };
    pub fn dir(&self, v: V3) -> V3 { add(mul(self.x, v[0]), add(mul(self.y, v[1]), mul(self.z, v[2]))) }
    pub fn p(&self, v: V3) -> V3 { add(self.t, self.dir(v)) }
    /// First `o`, then self.
    pub fn after(&self, o: &Xf) -> Xf { Xf { x: self.dir(o.x), y: self.dir(o.y), z: self.dir(o.z), t: self.p(o.t) } }
    pub fn shift(t: V3) -> Xf { Xf { t, ..Xf::ID } }
    /// A turn by `deg` about the line through `o` along `axis`.
    pub fn about(o: V3, axis: V3, deg: f64) -> Xf {
        let k = unit(axis);
        let (s, c) = deg.to_radians().sin_cos();
        let r = |v: V3| add(add(mul(v, c), mul(cross(k, v), s)), mul(k, dot(k, v) * (1.0 - c)));
        let x = Xf { x: r([1.0, 0.0, 0.0]), y: r([0.0, 1.0, 0.0]), z: r([0.0, 0.0, 1.0]), t: [0.0; 3] };
        Xf::shift(o).after(&x).after(&Xf::shift(mul(o, -1.0)))
    }
    /// Turn about x, then y, then z, in degrees.
    pub fn turn(d: V3) -> Xf {
        let [(sx, cx), (sy, cy), (sz, cz)] = d.map(|a| a.to_radians().sin_cos());
        let rx = Xf { x: [1.0, 0.0, 0.0], y: [0.0, cx, sx], z: [0.0, -sx, cx], t: [0.0; 3] };
        let ry = Xf { x: [cy, 0.0, -sy], y: [0.0, 1.0, 0.0], z: [sy, 0.0, cy], t: [0.0; 3] };
        let rz = Xf { x: [cz, sz, 0.0], y: [-sz, cz, 0.0], z: [0.0, 0.0, 1.0], t: [0.0; 3] };
        rz.after(&ry.after(&rx))
    }
    /// Lays a thing made on the floor (its z up) against a wall facing `n`; on a wall its y points up.
    pub fn face(n: V3) -> Xf {
        let z = unit(n);
        let y = if z[2].abs() > 0.99 { [0.0, z[2].signum(), 0.0] } else { unit(sub([0.0, 0.0, 1.0], mul(z, z[2]))) };
        Xf { x: cross(y, z), y, z, t: [0.0; 3] }
    }
    /// Exact inverse of a rigid orthonormal transform (R^T, -R^T * t).
    pub fn inverse(&self) -> Xf {
        let x = [self.x[0], self.y[0], self.z[0]];
        let y = [self.x[1], self.y[1], self.z[1]];
        let z = [self.x[2], self.y[2], self.z[2]];
        let t = [-dot(self.x, self.t), -dot(self.y, self.t), -dot(self.z, self.t)];
        Xf { x, y, z, t }
    }
    /// Minimum-angle right-handed rotation mapping unit direction `from` onto unit direction `to`.
    pub fn align_dirs(from: V3, to: V3) -> Xf {
        let a = unit(from);
        let b = unit(to);
        let d = dot(a, b).clamp(-1.0, 1.0);
        if d > 1.0 - 1e-9 { return Xf::ID; }
        if d < -1.0 + 1e-9 {
            let perp = if a[2].abs() < 0.9 { cross(a, [0.0, 0.0, 1.0]) } else { cross(a, [1.0, 0.0, 0.0]) };
            return Xf::about([0.0; 3], perp, 180.0);
        }
        Xf::about([0.0; 3], cross(a, b), d.acos().to_degrees())
    }
}

/// A place on a surface where other things can be attached: a flat rectangle with its middle, its outward direction and what is already taken there.
#[derive(Clone, Debug)]
pub struct Site { pub name: String, pub at: Xf, pub size: [f64; 2], pub taken: Vec<[f64; 4]> }
impl Site {
    pub fn new(name: &str, face: V3, middle: V3, size: [f64; 2]) -> Site { Site { name: name.into(), at: Xf { t: middle, ..Xf::face(face) }, size, taken: vec![] } }
    pub fn taken(mut self, r: [f64; 4]) -> Site { self.taken.push(r); self }
    /// Is there room for a rectangle with these half sizes at x, y?
    pub fn free(&self, x: f64, y: f64, hx: f64, hy: f64) -> bool {
        x.abs() + hx <= self.size[0] / 2.0 + 0.01 && y.abs() + hy <= self.size[1] / 2.0 + 0.01
            && !self.taken.iter().any(|t| x + hx > t[0] + 0.01 && x - hx < t[2] - 0.01 && y + hy > t[1] + 0.01 && y - hy < t[3] - 0.01)
    }
    /// The free place nearest to x, y, as shares of the site.
    pub fn nearest_free(&self, x: f64, y: f64, hx: f64, hy: f64) -> Option<[f64; 2]> {
        let n = 40;
        (0..=n).flat_map(|i| (0..=n).map(move |j| [i as f64 / n as f64, j as f64 / n as f64]))
            .filter(|q| self.free((q[0] - 0.5) * self.size[0], (q[1] - 0.5) * self.size[1], hx, hy))
            .min_by(|a, b| { let d = |q: &[f64; 2]| ((q[0] - 0.5) * self.size[0] - x).hypot((q[1] - 0.5) * self.size[1] - y); d(a).total_cmp(&d(b)) })
    }
}

/// Structured solver trace entry emitted by every `snap` and `on_site` composition call.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AffinityTrace {
    pub step: usize,
    pub op: String,
    pub child: String,
    pub child_gen: String,
    pub child_endpoint: String,
    pub host_endpoint: String,
    pub kind: String,
    pub gender_pair: String,
    pub child_size: f64,
    pub host_size: f64,
    pub size_delta_pct: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_footprint: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_footprint: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_bolt_span: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bolt_margin_mm: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flange_margin_mm: Option<[f64; 2]>,
    pub world_pos: V3,
    pub host_dir: V3,
    pub roll_deg: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site_uv: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_rect: Option<[f64; 4]>,
}

/// What every generator returns. `frames` are named places other parts can be put on, such as an open lid.
pub struct Made { pub parts: Vec<Part>, pub ports: Vec<Port>, pub frames: Vec<(String, Xf)>, pub sites: Vec<Site>, /** the exact middle line of a run */ pub path: Vec<V3>, /** moving rigid groups (hinges, slides) preserved for pivoted export */ pub motions: Vec<csg::Motion>, /** solver trace records for snap/on_site compositions */ pub traces: Vec<AffinityTrace>, pub report: Value }
impl Made {
    pub fn apply(&mut self, f: &Xf) {
        for p in &mut self.parts { for v in &mut p.v { *v = f.p(*v); } }
        for q in &mut self.ports { q.pos = f.p(q.pos); q.dir = f.dir(q.dir); }
        for g in &mut self.frames { g.1 = f.after(&g.1); }
        for g in &mut self.sites { g.at = f.after(&g.at); }
        for q in &mut self.path { *q = f.p(*q); }
        for m in &mut self.motions { m.o = f.p(m.o); m.axis = unit(f.dir(m.axis)); }
        for tr in &mut self.traces {
            tr.world_pos = f.p(tr.world_pos);
            tr.host_dir = unit(f.dir(tr.host_dir));
        }
    }
}
pub fn bounds(parts: &[Part]) -> (V3, V3) {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in parts { let (a, b) = p.bounds(); for i in 0..3 { lo[i] = lo[i].min(a[i]); hi[i] = hi[i].max(b[i]); } }
    (lo, hi)
}
/// The checks every generator ends with.
pub fn finish(parts: Vec<Part>, ports: Vec<Port>, frames: Vec<(String, Xf)>) -> Result<Made, Vec<String>> {
    let faults: Vec<String> = parts.iter().flat_map(|p| p.faults()).map(|x| format!("generator fault, please report: {x}")).collect();
    if !faults.is_empty() { return Err(faults); }
    let (lo, hi) = bounds(&parts);
    let r2 = |x: f64| (x * 100.0).round() / 100.0;
    let report = json!({"ok": true, "box": [lo.map(r2), hi.map(r2)], "triangles": parts.iter().map(|p| p.t.len()).sum::<usize>(), "parts": parts.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
        "every_part_closed": true, "ports": ports, "places": frames.iter().map(|f| f.0.clone()).collect::<Vec<_>>()});
    Ok(Made { parts, ports, frames, sites: vec![], path: vec![], motions: vec![], traces: vec![], report })
}
impl Made {
    pub fn with(mut self, sites: Vec<Site>) -> Made {
        self.report["sites"] = sites.iter().map(|s| (s.name.clone(), json!(s.size.map(f64::round)))).collect::<serde_json::Map<_, _>>().into();
        self.sites = sites;
        self
    }
    pub fn separables(&self) -> Vec<String> {
        self.report.get("_separable").and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default()
    }
    pub fn regions(&self) -> HashMap<String, String> {
        self.report.get("_regions").and_then(Value::as_object)
            .map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect())
            .unwrap_or_default()
    }
}

/// A rectangle with its four corners cut off at 45 degrees, centred, counter-clockwise; always eight points.
pub fn cut_rect(x: f64, y: f64, cut: f64) -> Vec<[f64; 2]> {
    // a cut over half the short side crosses the outline over itself: a bow tie, whose caps turn inside out (black, with gaps)
    let (a, b, c) = (x / 2.0, y / 2.0, cut.clamp(1e-3 * x.min(y), 0.45 * x.min(y)));
    vec![[a - c, -b], [a, -b + c], [a, b - c], [a - c, b], [-a + c, b], [-a, b - c], [-a, -b + c], [-a + c, -b]]
}
/// The same outline moved inwards by d on every side.
pub fn inset(x: f64, y: f64, cut: f64, d: f64) -> Vec<[f64; 2]> { cut_rect(x - 2.0 * d, y - 2.0 * d, cut - d * (2.0 - 2f64.sqrt())) }

/// A rectangle with round corners, centred, counter-clockwise: four steps to each corner, always twenty points.
pub fn round_rect(x: f64, y: f64, r: f64) -> Vec<[f64; 2]> {
    let r = r.clamp(1e-3 * x.min(y), 0.45 * x.min(y));
    let (a, b) = (x / 2.0 - r, y / 2.0 - r);
    // one count whatever the radius: a loft needs every outline the same length
    let n = quality::steps(4, 10.0, TAU / 4.0);
    [(a, -b, -90.0), (a, b, 0.0), (-a, b, 90.0), (-a, -b, 180.0)].iter().flat_map(|&(cx, cy, from): &(f64, f64, f64)| (0..=n).map(move |k| { let (s, c) = (from + 90.0 / n as f64 * k as f64).to_radians().sin_cos(); [cx + r * c, cy + r * s] })).collect()
}

#[derive(Clone, Debug)]
pub struct Part { pub name: String, pub material: Material, pub v: Vec<V3>, pub t: Vec<[u32; 3]>, pub uv: Vec<[[f64; 2]; 3]> }

#[derive(Clone, Debug, Serialize)]
pub struct Port {
    pub name: String,
    pub pos: V3,
    pub dir: V3,
    pub radius: f64,
    /** what plugs in: flange, gland, cable, shaft ...; empty when nobody said */
    pub kind: String,
    /** its nominal size: DN of a flange, diameter of a cable */
    pub size: f64,
    /** male, female or sym */
    pub gender: String,
    /** optional 2D bearing/pad footprint [width_x, height_y] in Xf::face(dir) local frame (mm) */
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footprint: Option<[f64; 2]>,
    /** optional 2D outer fastener/washer-backed span [span_x, span_y] in Xf::face(dir) local frame (mm) */
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bolt_span: Option<[f64; 2]>,
}
impl Port {
    pub fn new(name: &str, pos: V3, dir: V3, radius: f64) -> Port {
        Port { name: name.into(), pos, dir, radius, kind: String::new(), size: 0.0, gender: String::new(), footprint: None, bolt_span: None }
    }
}

#[derive(Clone, Copy)]
pub struct Frame { pub o: V3, pub x: V3, pub y: V3, pub z: V3 }

impl Frame {
    pub fn at(o: V3, z: V3) -> Frame { let z = unit(z); let x = side(z); Frame { o, x, y: cross(z, x), z } }
    pub fn p(&self, x: f64, y: f64, z: f64) -> V3 { add(self.o, add(mul(self.x, x), add(mul(self.y, y), mul(self.z, z)))) }
}

/// Frames along a path that never spin about it (double reflection), so a section does not twist by itself.
pub fn frames(p: &[V3]) -> Vec<Frame> {
    let n = p.len();
    let tan = |i: usize| {
        if i == 0 { unit(sub(p[1], p[0])) } else if i == n - 1 { unit(sub(p[n - 1], p[n - 2])) }
        else { unit(add(unit(sub(p[i], p[i - 1])), unit(sub(p[i + 1], p[i])))) }
    };
    let mut out = vec![Frame::at(p[0], tan(0))];
    for i in 1..n {
        let f = out[i - 1];
        let v1 = sub(p[i], p[i - 1]);
        let c1 = dot(v1, v1).max(1e-18);
        let rx = sub(f.x, mul(v1, 2.0 / c1 * dot(v1, f.x)));
        let rt = sub(f.z, mul(v1, 2.0 / c1 * dot(v1, f.z)));
        let z = tan(i);
        let v2 = sub(z, rt);
        let c2 = dot(v2, v2);
        let x = if c2 < 1e-18 { rx } else { sub(rx, mul(v2, 2.0 / c2 * dot(v2, rx))) };
        let x = unit(sub(x, mul(z, dot(x, z))));
        out.push(Frame { o: p[i], x, y: cross(z, x), z });
    }
    out
}

/// Frames round a closed loop of points (the first is not repeated at the end), carried by double reflection and then
/// untwisted evenly, so the last ring meets the first with no step.
pub fn loop_frames(p: &[V3]) -> Vec<Frame> {
    let n = p.len();
    let tan = |i: usize| unit(add(unit(sub(p[i % n], p[(i + n - 1) % n])), unit(sub(p[(i + 1) % n], p[i % n]))));
    let carry = |f: Frame, from: V3, to: V3, z: V3| {
        let v1 = sub(to, from);
        let c1 = dot(v1, v1).max(1e-18);
        let rx = sub(f.x, mul(v1, 2.0 / c1 * dot(v1, f.x)));
        let rt = sub(f.z, mul(v1, 2.0 / c1 * dot(v1, f.z)));
        let v2 = sub(z, rt);
        let c2 = dot(v2, v2);
        let x = if c2 < 1e-18 { rx } else { sub(rx, mul(v2, 2.0 / c2 * dot(v2, rx))) };
        let x = unit(sub(x, mul(z, dot(x, z))));
        Frame { o: to, x, y: cross(z, x), z }
    };
    let mut out = vec![Frame::at(p[0], tan(0))];
    for i in 1..=n { let f = carry(out[i - 1], p[i - 1], p[i % n], tan(i)); out.push(f); }
    // the twist the loop gathered: the angle from the first frame's x to the carried-round one's, about the tangent
    let (f0, fe) = (out[0], out[n]);
    let twist = dot(fe.x, f0.y).atan2(dot(fe.x, f0.x));
    out.truncate(n);
    out.iter().enumerate().map(|(i, f)| {
        let a = -twist * i as f64 / n as f64;
        let x = add(mul(f.x, a.cos()), mul(f.y, a.sin()));
        Frame { o: f.o, x, y: cross(f.z, x), z: f.z }
    }).collect()
}

/// An end face at least this wide both ways is laid out flat instead of in rings.
const FLAT_END_MM: f64 = 90.0;
/// A loop's length stretched to a whole number of wear tiles, so that the texture closes on itself with no seam.
fn tiles(total: f64) -> f64 { (total / WEAR_MM).round().max(1.0) * WEAR_MM }
/// U along a closed loop of points: n + 1 values, the last closing the loop, at a whole number of wear tiles.
fn loop_u(pts: &[V3]) -> Vec<f64> {
    let n = pts.len();
    let mut u = vec![0.0; n + 1];
    for k in 0..n { u[k + 1] = u[k] + len(sub(pts[(k + 1) % n], pts[k])); }
    let k = if u[n] > 0.0 { tiles(u[n]) / u[n] } else { 1.0 };
    u.iter().map(|x| x * k).collect()
}

impl Part {
    fn new(name: &str, material: Material) -> Part { Part { name: name.into(), material, v: vec![], t: vec![], uv: vec![] } }
    fn tri(&mut self, t: [u32; 3], uv: [[f64; 2]; 3]) { self.t.push(t); self.uv.push(uv.map(|c| [c[0] / UV_TILE_MM, c[1] / UV_TILE_MM])); }
    fn quad(&mut self, q: [u32; 4], uv: [[f64; 2]; 4]) { self.tri([q[0], q[1], q[2]], [uv[0], uv[1], uv[2]]); self.tri([q[0], q[2], q[3]], [uv[0], uv[2], uv[3]]); }

    /// Signed volume; positive means the faces look outwards.
    pub fn volume(&self) -> f64 { self.t.iter().map(|t| { let [a, b, c] = t.map(|i| self.v[i as usize]); dot(a, cross(b, c)) / 6.0 }).sum() }
    fn outward(mut self) -> Part {
        if self.volume() < 0.0 {
            for t in &mut self.t { t.swap(1, 2); }
            for u in &mut self.uv { u.swap(1, 2); }
        }
        self
    }

    /// A solid along a path. `r(i, angle)` is the radius at ring i; `wall` makes it hollow and open at both ends.
    pub fn sweep(name: &str, material: Material, f: &[Frame], n: usize, wall: Option<f64>, r: impl Fn(usize, f64) -> f64) -> Part {
        let mut p = Part::new(name, material);
        let m = f.len();
        let round = (0..8).all(|k| (r(0, TAU * k as f64 / 8.0) - r(0, 0.0)).abs() < 1e-9);
        let n = if round { quality::sides(n, (0..m).map(|i| r(i, 0.0)).fold(0.0, f64::max)) } else { n };
        let mut s = vec![0.0; m];
        for i in 1..m { s[i] = s[i - 1] + len(sub(f[i].o, f[i - 1].o)); }
        let mean = (0..n).map(|k| r(0, TAU * k as f64 / n as f64)).sum::<f64>() / n as f64;
        let shells: &[f64] = match wall { Some(_) => &[0.0, 1.0], None => &[0.0] };
        for &inner in shells {
            let base = p.v.len() as u32;
            for (i, fr) in f.iter().enumerate() {
                for k in 0..n {
                    let a = TAU * k as f64 / n as f64;
                    let q = r(i, a) - inner * wall.unwrap_or(0.0);
                    p.v.push(fr.p(q * a.cos(), q * a.sin(), 0.0));
                }
            }
            let arc = tiles((mean - inner * wall.unwrap_or(0.0)) * TAU) / n as f64;
            for i in 0..m - 1 {
                for k in 0..n {
                    let (a, b) = (base + (i * n + k) as u32, base + (i * n + (k + 1) % n) as u32);
                    let (c, d) = (b + n as u32, a + n as u32);
                    let (u0, u1) = (arc * k as f64, arc * (k + 1) as f64);
                    if inner == 0.0 { p.quad([a, b, c, d], [[u0, s[i]], [u1, s[i]], [u1, s[i + 1]], [u0, s[i + 1]]]); }
                    else { p.quad([b, a, d, c], [[u1, s[i]], [u0, s[i]], [u0, s[i + 1]], [u1, s[i + 1]]]); }
                }
            }
        }
        for (i, end) in [(0, false), (m - 1, true)] {
            let flat = |v: V3| { let d = sub(v, f[i].o); [dot(d, f[i].x), dot(d, f[i].y)] };
            let o = (i * n) as u32;
            if wall.is_some() {
                let w = (m * n) as u32 + o;
                for k in 0..n as u32 {
                    let k1 = (k + 1) % n as u32;
                    let q = if end { [o + k, o + k1, w + k1, w + k] } else { [o + k1, o + k, w + k, w + k1] };
                    let uv = q.map(|j| flat(p.v[j as usize]));
                    p.quad(q, uv);
                }
            } else {
                let c = p.v.len() as u32;
                p.v.push(f[i].o);
                for k in 0..n as u32 {
                    let k1 = (k + 1) % n as u32;
                    let q = if end { [o + k, o + k1, c] } else { [o + k1, o + k, c] };
                    let uv = q.map(|j| flat(p.v[j as usize]));
                    p.tri(q, uv);
                }
            }
        }
        p.outward()
    }

    /// A round tube along a closed loop of points (a weld bead round a joint, a hoop): no ends, the last ring joins the first.
    pub fn loop_tube(name: &str, material: Material, pts: &[V3], n: usize, r: f64) -> Part {
        let mut p = Part::new(name, material);
        let n = quality::sides(n, r);
        let f = loop_frames(pts);
        let m = f.len();
        let u = loop_u(pts);
        for fr in &f { for k in 0..n { let a = TAU * k as f64 / n as f64; p.v.push(fr.p(r * a.cos(), r * a.sin(), 0.0)); } }
        let arc = tiles(r * TAU) / n as f64;
        for i in 0..m {
            let j = (i + 1) % m;
            for k in 0..n {
                let k1 = (k + 1) % n;
                let q = [(i * n + k) as u32, (i * n + k1) as u32, (j * n + k1) as u32, (j * n + k) as u32];
                let (u0, u1) = (arc * k as f64, arc * (k + 1) as f64);
                p.quad(q, [[u0, u[i]], [u1, u[i]], [u1, u[i + 1]], [u0, u[i + 1]]]);
            }
        }
        p.outward()
    }

    /// A full round solid: the outline runs from the axis out and back to the axis, and both ends close in a point. (A ring
    /// there has a hair-thin bore through the middle, a wall nobody sees that takes its share of the texture.)
    fn spun(name: &str, material: Material, f: Frame, outline: &[(f64, f64)], n: usize) -> Part {
        let m = outline.len();
        let small = outline[0].0.max(outline[m - 1].0);
        let o = outline;
        let mut p = Part::new(name, material);
        for &(r, h) in o { for k in 0..n { let a = TAU * k as f64 / n as f64; p.v.push(f.p(r * a.cos(), r * a.sin(), h)); } }
        let mut s = small;
        let id = |i: usize, k: usize| (i * n + k % n) as u32;
        for i in 0..m - 1 {
            let (a, b) = (o[i], o[i + 1]);
            let (arc, to) = (tiles((a.0 + b.0) / 2.0 * TAU) / n as f64, s + (a.0 - b.0).hypot(a.1 - b.1));
            for k in 0..n {
                let (u0, u1) = (arc * k as f64, arc * (k + 1) as f64);
                p.quad([id(i, k), id(i, k + 1), id(i + 1, k + 1), id(i + 1, k)], [[u0, s], [u1, s], [u1, to], [u0, to]]);
            }
            s = to;
        }
        for (i, tip) in [(0, 0.0), (m - 1, s + small)] {
            let c = p.v.len() as u32;
            p.v.push(f.p(0.0, 0.0, outline[i].1));
            let (arc, at) = (tiles(small * TAU) / n as f64, if i == 0 { small } else { s });
            for k in 0..n {
                let (a, b) = if i == 0 { (k + 1, k) } else { (k, k + 1) };
                p.tri([id(i, a), id(i, b), c], [[arc * a as f64, at], [arc * b as f64, at], [arc * (k as f64 + 0.5), tip]]);
            }
        }
        p.outward()
    }

    /// A ring: a closed outline of (radius, height) turned about the frame's z axis. Every radius must be above zero.
    pub fn ring(name: &str, material: Material, f: Frame, outline: &[(f64, f64)], n: usize) -> Part {
        let n = quality::sides(n, outline.iter().map(|p| p.0).fold(0.0, f64::max));
        // an outline that starts and ends (almost) on the axis is a full solid
        let near = 0.031 * outline.iter().map(|p| p.0).fold(0.0, f64::max);
        let near = near.max(0.2001);
        if outline.len() > 2 && outline[0].0 <= near && outline[outline.len() - 1].0 <= near && outline[0].1 != outline[outline.len() - 1].1 { return Part::spun(name, material, f, outline, n); }
        let mut p = Part::new(name, material);
        let m = outline.len();
        let mut s = vec![0.0; m + 1];
        for i in 0..m { let (a, b) = (outline[i], outline[(i + 1) % m]); s[i + 1] = s[i] + (a.0 - b.0).hypot(a.1 - b.1); }
        for &(r, h) in outline { for k in 0..n { let a = TAU * k as f64 / n as f64; p.v.push(f.p(r * a.cos(), r * a.sin(), h)); } }
        for i in 0..m {
            let j = (i + 1) % m;
            let arc = tiles((outline[i].0 + outline[j].0) / 2.0 * TAU) / n as f64;
            for k in 0..n {
                let k1 = (k + 1) % n;
                let q = [i * n + k, i * n + k1, j * n + k1, j * n + k].map(|x| x as u32);
                let (u0, u1) = (arc * k as f64, arc * (k + 1) as f64);
                p.quad(q, [[u0, s[i]], [u1, s[i]], [u1, s[i + 1]], [u0, s[i + 1]]]);
            }
        }
        p.outward()
    }

    /// A solid through a stack of outlines with the same number of points, closed by a flat face at both ends. The outlines may go up, over and down inside, which makes a tray.
    pub fn loft(name: &str, material: Material, rings: &[(Vec<[f64; 2]>, f64)]) -> Part {
        let mut p = Part::new(name, material);
        let (m, n) = (rings.len(), rings[0].0.len());
        for (o, h) in rings { for q in o { p.v.push([q[0], q[1], *h]); } }
        // each ring's own length round it, so that a vertex has one U whichever band it is in: no seam between bands
        let us: Vec<Vec<f64>> = (0..m).map(|i| loop_u(&p.v[i * n..(i + 1) * n])).collect();
        let mut s = 0.0;
        for i in 0..m - 1 {
            let at = |i: usize, k: usize| p.v[i * n + k % n];
            let step = (0..n).map(|k| len(sub(at(i + 1, k), at(i, k)))).sum::<f64>() / n as f64;
            for k in 0..n {
                let (a, b) = (&us[i], &us[i + 1]);
                p.quad([i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k].map(|x| x as u32), [[a[k], s], [a[k + 1], s], [b[k + 1], s + step], [b[k], s + step]]);
            }
            s += step;
        }
        // the flat ends close in rings drawn in towards the middle, carrying on the sides' layout over the edge:
        // no seam where a side meets an end, the texture only grows finer towards the middle
        let side_s = s;
        for (i, last) in [(0, false), (m - 1, true)] {
            let mid = rings[i].0.iter().fold([0.0, 0.0], |a, q| [a[0] + q[0] / n as f64, a[1] + q[1] / n as f64]);
            let z = rings[i].1;
            let mut prev: Vec<u32> = (0..n).map(|k| (i * n + k) as u32).collect();
            let mut pu = us[i].clone();
            let mut v = if last { side_s } else { 0.0 };
            // an end that comes to a point (a turned part closed on its axis) has nothing to draw in
            let around: f64 = (0..n).map(|k| len(sub(p.v[i * n + (k + 1) % n], p.v[i * n + k]))).sum();
            // the rings only spread the texture: a coarse level needs fewer
            // a big flat end is laid out flat, in true size: rings would show there, and its edge is a real edge that hides the seam
            let (lo, hi) = rings[i].0.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(a, b), q| ([a[0].min(q[0]), a[1].min(q[1])], [b[0].max(q[0]), b[1].max(q[1])]));
            if (hi[0] - lo[0]).min(hi[1] - lo[1]) >= FLAT_END_MM {
                let c = p.v.len() as u32;
                p.v.push([mid[0], mid[1], z]);
                for k in 0..n {
                    let q = if last { [prev[k], prev[(k + 1) % n], c] } else { [prev[(k + 1) % n], prev[k], c] };
                    let uv = q.map(|j| { let w = p.v[j as usize]; [w[0], w[1]] });
                    p.tri(q, uv);
                }
                continue;
            }
            let steps = if around < 1.0 { 0 } else { match quality::tol() { Some(t) if t > 0.5 => 1, Some(t) if t > 0.1 => 3, _ => 6 } };
            for step in 1..=steps {
                let t = step as f64 / (steps as f64 + 1.0);
                let base = p.v.len() as u32;
                for q in &rings[i].0 { p.v.push([q[0] + (mid[0] - q[0]) * t, q[1] + (mid[1] - q[1]) * t, z]); }
                let cur: Vec<u32> = (0..n as u32).map(|k| base + k).collect();
                let cu = loop_u(&p.v[base as usize..base as usize + n]);
                let dv = (0..n).map(|k| len(sub(p.v[cur[k] as usize], p.v[prev[k] as usize]))).sum::<f64>() / n as f64;
                let nv = if last { v + dv } else { v - dv };
                for k in 0..n {
                    let k1 = (k + 1) % n;
                    let (q, uv) = ([prev[k], prev[k1], cur[k1], cur[k]], [[pu[k], v], [pu[k + 1], v], [cu[k + 1], nv], [cu[k], nv]]);
                    if last { p.quad(q, uv); } else { p.quad([q[1], q[0], q[3], q[2]], [uv[1], uv[0], uv[3], uv[2]]); }
                }
                prev = cur; pu = cu; v = nv;
            }
            let c = p.v.len() as u32;
            p.v.push([mid[0], mid[1], z]);
            let cv = v + if last { 1.0 } else { -1.0 } * (0..n).map(|k| len(sub(p.v[prev[k] as usize], [mid[0], mid[1], z]))).sum::<f64>() / n as f64;
            for k in 0..n {
                let k1 = (k + 1) % n;
                let cu = (pu[k] + pu[k + 1]) / 2.0;
                if last { p.tri([prev[k], prev[k1], c], [[pu[k], v], [pu[k + 1], v], [cu, cv]]); } else { p.tri([prev[k1], prev[k], c], [[pu[k + 1], v], [pu[k], v], [cu, cv]]); }
            }
        }
        p.outward()
    }

    /// A ring through outlines that close on themselves: like `loft`, but the last outline joins the first and there are no end faces.
    pub fn hoop(name: &str, material: Material, rings: &[(Vec<[f64; 2]>, f64)]) -> Part {
        let mut p = Part::new(name, material);
        let (m, n) = (rings.len(), rings[0].0.len());
        for (o, h) in rings { for q in o { p.v.push([q[0], q[1], *h]); } }
        let us: Vec<Vec<f64>> = (0..m).map(|i| loop_u(&p.v[i * n..(i + 1) * n])).collect();
        let q = |p: &Part, i: usize, k: usize| p.v[i * n + k % n];
        let steps: Vec<f64> = (0..m).map(|i| (0..n).map(|k| len(sub(q(&p, (i + 1) % m, k), q(&p, i, k)))).sum::<f64>() / n as f64).collect();
        let total: f64 = steps.iter().sum();
        let ks = if total > 0.0 { tiles(total) / total } else { 1.0 };
        let mut s = 0.0;
        for i in 0..m {
            let j = (i + 1) % m;
            let step = steps[i] * ks;
            let (a, b) = (&us[i], &us[j]);
            for k in 0..n {
                p.quad([i * n + k, i * n + (k + 1) % n, j * n + (k + 1) % n, j * n + k].map(|x| x as u32), [[a[k], s], [a[k + 1], s], [b[k + 1], s + step], [b[k], s + step]]);
            }
            s += step;
        }
        p.outward()
    }

    /// A solid from bare triangles, such as the result of a boolean. UVs are laid by box mapping: each triangle is
    /// projected along the axis its face points most along, at the one real scale.
    pub fn from_tris(name: &str, material: Material, v: Vec<V3>, t: Vec<[u32; 3]>) -> Part {
        let mut p = Part::new(name, material);
        p.v = v;
        for tri in t {
            let [a, b, c] = tri.map(|i| p.v[i as usize]);
            let n = cross(sub(b, a), sub(c, a));
            let k = (0..3).max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs())).unwrap();
            let (u, w) = ((k + 1) % 3, (k + 2) % 3);
            p.tri(tri, [a, b, c].map(|q| [q[u], q[w]]));
        }
        p
    }

    /// A solid disc or rod: radius r from height h0 to h1 on the frame's z axis.
    pub fn rod(name: &str, material: Material, f: Frame, r: f64, h0: f64, h1: f64, n: usize) -> Part {
        let g = |h: f64| Frame { o: f.p(0.0, 0.0, h), ..f };
        Part::sweep(name, material, &[g(h0), g(h1)], n, None, |_, _| r)
    }

    pub fn bvh(&self) -> bvh::MeshBvh { bvh::MeshBvh::from_part(self) }

    pub fn bounds(&self) -> (V3, V3) {
        let (mut a, mut b) = ([f64::MAX; 3], [f64::MIN; 3]);
        for v in &self.v { for i in 0..3 { a[i] = a[i].min(v[i]); b[i] = b[i].max(v[i]); } }
        (a, b)
    }

    /// What is wrong with the solid itself; empty means sound.
    pub fn faults(&self) -> Vec<String> {
        let mut e: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &self.t { for k in 0..3 { *e.entry((t[k], t[(k + 1) % 3])).or_default() += 1; } }
        let open = e.iter().filter(|(&(a, b), &c)| c != 1 || e.get(&(b, a)) != Some(&1)).count();
        let (mut thin, mut no_uv) = (0, 0);
        for (t, u) in self.t.iter().zip(&self.uv) {
            let [a, b, c] = t.map(|i| self.v[i as usize]);
            if len(cross(sub(b, a), sub(c, a))) < 1e-7 { thin += 1; }
            if ((u[1][0] - u[0][0]) * (u[2][1] - u[0][1]) - (u[2][0] - u[0][0]) * (u[1][1] - u[0][1])).abs() < 1e-14 { no_uv += 1; }
        }
        let mut out = vec![];
        if open > 0 { out.push(format!("{}: not closed ({open} bad edges)", self.name)); }
        if thin > 0 { out.push(format!("{}: {thin} triangles without area", self.name)); }
        if no_uv > 0 { out.push(format!("{}: {no_uv} triangles without UV area", self.name)); }
        if self.volume() <= 0.0 { out.push(format!("{}: inside out", self.name)); }
        out
    }

    /// Which flat face each triangle is part of: triangles that share an edge and lie in one plane. A needle has no
    /// direction to go by and stays on its own.
    pub fn flat_faces(&self) -> Vec<usize> {
        fn top(up: &mut [usize], mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i]; } i }
        let normal: Vec<Option<V3>> = self.t.iter().map(|t| {
            let [a, b, c] = t.map(|i| self.v[i as usize]);
            let n = cross(sub(b, a), sub(c, a));
            let long = len(sub(b, a)).max(len(sub(c, a))).max(len(sub(c, b)));
            (len(n) > 1e-3 * long).then(|| unit(n))
        }).collect();
        let mut edge: HashMap<(u32, u32), usize> = HashMap::new();
        for (i, t) in self.t.iter().enumerate() { for k in 0..3 { edge.insert((t[k], t[(k + 1) % 3]), i); } }
        let mut up: Vec<usize> = (0..self.t.len()).collect();
        for (i, t) in self.t.iter().enumerate() { for k in 0..3 {
            let Some(&j) = edge.get(&(t[(k + 1) % 3], t[k])) else { continue };
            if let (Some(x), Some(y)) = (normal[i], normal[j]) { if dot(x, y) > 1.0 - 1e-8 { let (i, j) = (top(&mut up, i), top(&mut up, j)); up[i.max(j)] = i.min(j); } }
        } }
        (0..self.t.len()).map(|i| top(&mut up, i)).collect()
    }

    /// Corner normals using connected smoothing groups per vertex: triangles incident to a vertex
    /// join into the same smoothing group whenever connected through a chain of edges flatter than
    /// the crease angle, so every triangle in a smooth group receives a bit-identical normal (avoiding
    /// spurious glTF vertex splits across gentle curvature). Each triangle still weights by its angle
    /// at the corner times the area of the whole flat face it belongs to.
    pub fn normals(&self) -> Vec<[V3; 3]> {
        let raw: Vec<V3> = self.t.iter().map(|t| { let [a, b, c] = t.map(|i| self.v[i as usize]); cross(sub(b, a), sub(c, a)) }).collect();
        let face: Vec<V3> = raw.iter().map(|n| unit(*n)).collect();
        let flat = self.flat_faces();
        let n_flat = flat.iter().copied().max().map(|x| x + 1).unwrap_or(0);
        let mut area = vec![0.0; n_flat];
        let mut g_lo = vec![[f64::INFINITY; 3]; n_flat];
        let mut g_hi = vec![[f64::NEG_INFINITY; 3]; n_flat];
        for (i, n) in raw.iter().enumerate() {
            let g = flat[i];
            area[g] += len(*n) / 2.0;
            for &vi in &self.t[i] {
                let p = self.v[vi as usize];
                for k in 0..3 {
                    g_lo[g][k] = g_lo[g][k].min(p[k]);
                    g_hi[g][k] = g_hi[g][k].max(p[k]);
                }
            }
        }
        let width_g: Vec<f64> = (0..n_flat).map(|g| {
            let d = len(sub(g_hi[g], g_lo[g]));
            if d > 1e-6 { area[g] / d } else { 0.0 }
        }).collect();
        let corner = |j: usize, k: u32| {
            let t = self.t[j];
            let at = t.iter().position(|&x| x == k).unwrap();
            let (p, q, r) = (self.v[k as usize], self.v[t[(at + 1) % 3] as usize], self.v[t[(at + 2) % 3] as usize]);
            let (e1, e2) = (sub(q, p), sub(r, p));
            let (l1, l2) = (len(e1), len(e2));
            if l1 < 1e-12 || l2 < 1e-12 { 0.0 } else { (dot(e1, e2) / (l1 * l2)).clamp(-1.0, 1.0).acos() * area[flat[j]] }
        };
        let mut at: Vec<Vec<u32>> = vec![vec![]; self.v.len()];
        let mut edge: HashMap<(u32, u32), usize> = HashMap::with_capacity(self.t.len() * 3);
        for (i, t) in self.t.iter().enumerate() {
            for k in 0..3 {
                at[t[k] as usize].push(i as u32);
                edge.insert((t[k], t[(k + 1) % 3]), i);
            }
        }
        let crease = if self.material.of == "crystal" { 10.0 } else { style::get().crease_deg() };
        let lim = crease.to_radians().cos();
        let is_stone = matches!(self.material.of, "granite" | "basalt" | "slate" | "sandstone" | "limestone");
        let chamfer_lim = if self.material.of != "crystal" && !is_stone && crease >= 35.0 { 50.0_f64.to_radians().cos() } else { lim };
        let mut out: Vec<[V3; 3]> = vec![[[0.0; 3]; 3]; self.t.len()];
        let mut parent: Vec<usize> = Vec::new();
        let mut sum: Vec<V3> = Vec::new();
        for (vk, inc) in at.iter().enumerate() {
            let m = inc.len();
            if m == 0 { continue; }
            let k = vk as u32;
            if m == 1 {
                let ti = inc[0] as usize;
                let slot = self.t[ti].iter().position(|&x| x == k).unwrap();
                out[ti][slot] = face[ti];
                continue;
            }
            parent.clear();
            parent.extend(0..m);
            let find = |par: &mut [usize], mut x: usize| {
                while par[x] != x {
                    par[x] = par[par[x]];
                    x = par[x];
                }
                x
            };
            let mut hard_flat: Vec<(usize, usize)> = Vec::new();
            if !is_stone {
                for a in 0..m {
                    let ti = inc[a] as usize;
                    let t = self.t[ti];
                    let slot = t.iter().position(|&x| x == k).unwrap();
                    let v_next = t[(slot + 1) % 3];
                    let v_prev = t[(slot + 2) % 3];
                    for twin_key in [(v_next, k), (k, v_prev)] {
                        let Some(&tj) = edge.get(&twin_key) else { continue };
                        if tj == ti || flat[ti] == flat[tj] { continue; }
                        if dot(face[ti], face[tj]) <= lim {
                            let pair = (flat[ti].min(flat[tj]), flat[ti].max(flat[tj]));
                            if !hard_flat.contains(&pair) {
                                hard_flat.push(pair);
                            }
                        }
                    }
                }
            }
            for a in 0..m {
                let ti = inc[a] as usize;
                let t = self.t[ti];
                let slot = t.iter().position(|&x| x == k).unwrap();
                let v_next = t[(slot + 1) % 3];
                let v_prev = t[(slot + 2) % 3];
                for twin_key in [(v_next, k), (k, v_prev)] {
                    let Some(&tj) = edge.get(&twin_key) else { continue };
                    if tj == ti || dot(face[ti], face[tj]) <= lim { continue; }
                    if let Some(b) = inc.iter().position(|&x| x as usize == tj) {
                        let ra = find(&mut parent, a);
                        let rb = find(&mut parent, b);
                        if ra != rb {
                            // Do not transitively bridge across a crease between flat face groups (e.g. narrow cut_rect corner slivers).
                            let mut crosses_hard = false;
                            if !hard_flat.is_empty() {
                                'check: for x in 0..m {
                                    if find(&mut parent, x) != ra { continue; }
                                    let fx = flat[inc[x] as usize];
                                    for y in 0..m {
                                        if find(&mut parent, y) != rb { continue; }
                                        let fy = flat[inc[y] as usize];
                                        if fx == fy { continue; }
                                        let pair = (fx.min(fy), fx.max(fy));
                                        if hard_flat.contains(&pair) {
                                            crosses_hard = true;
                                            break 'check;
                                        }
                                    }
                                }
                            }
                            if !crosses_hard {
                                parent[ra.max(rb)] = ra.min(rb);
                            }
                        }
                    }
                }
            }
            sum.clear();
            sum.resize(m, [0.0; 3]);
            for a in 0..m {
                let r = find(&mut parent, a);
                let ti = inc[a] as usize;
                sum[r] = add(sum[r], mul(face[ti], corner(ti, k)));
            }
            for a in 0..m {
                let r = find(&mut parent, a);
                let ti = inc[a] as usize;
                let mut s = sum[r];
                // Blend adjacent narrow chamfers (up to 50 deg) locally without transitively welding opposite wide faces.
                if chamfer_lim < lim {
                    let me = face[ti];
                    let gi = flat[ti];
                    for b in 0..m {
                        let rb = find(&mut parent, b);
                        if rb == r { continue; }
                        let tj = inc[b] as usize;
                        let dp = dot(face[tj], me);
                        if dp <= lim && dp > chamfer_lim && (width_g[gi] < 12.0 || width_g[flat[tj]] < 12.0) {
                            s = add(s, mul(face[tj], corner(tj, k)));
                        }
                    }
                }
                let gn = if len(s) < 1e-12 { face[inc[r] as usize] } else { unit(s) };
                let slot = self.t[ti].iter().position(|&x| x == k).unwrap();
                out[ti][slot] = gn;
            }
        }
        out
    }
}

pub fn stl(parts: &[Part]) -> Vec<u8> {
    let n: usize = parts.iter().map(|p| p.t.len()).sum();
    let mut o = vec![0u8; 80];
    o.extend((n as u32).to_le_bytes());
    for p in parts { for t in &p.t {
        let [a, b, c] = t.map(|i| p.v[i as usize]);
        for v in [unit(cross(sub(b, a), sub(c, a))), a, b, c] { for x in v { o.extend((x as f32).to_le_bytes()); } }
        o.extend([0, 0]);
    } }
    o
}

/// Export configuration for GLB output.
#[derive(Clone, Default)]
pub struct ExportOpts {
    pub recipe: Value,
    pub art_style: style::ArtStyle,
    /// Post-merge Palette Gradient Atlas (1 draw call per rigid group for opaque surfaces).
    pub atlas: bool,
    /// The atlas holds each material's own colour, with no saturation lift and no light-to-dark run.
    pub atlas_exact: bool,
    /// Godot-optimized profile: custom shader masks in TEXCOORD_2/3 (leaving COLOR_0 clean & TEXCOORD_1 free for LightmapGI).
    pub godot: bool,
    /// Emit Godot `-colonly` AABB box collision child nodes per rigid group.
    pub collision: bool,
    /// Rigid-group motions (hinges/slides) exported as pivoted glTF nodes.
    pub motions: Vec<csg::Motion>,
    /// Optional pre-built shared pack atlas (replaces per-asset atlas generation so every GLB shares one UV layout).
    pub shared_atlas: Option<std::sync::Arc<atlas::PaletteAtlas>>,
    /// Override glTF material name for the shared atlas material (default `"M_Atlas"`).
    pub atlas_mat_name: Option<String>,
    /// Optional external relative URIs `(albedo_uri, mr_uri)` instead of embedding atlas PNGs inside the GLB binary.
    pub external_atlas_uris: Option<(String, String)>,
    /// Optional mounting Sites exported as empty `SITE_*` root nodes with frame/size/taken extras.
    pub sites: Vec<Site>,
    /// Optional snap/on_site affinity solver traces written to `asset.extras.affinity_traces`.
    pub affinity_traces: Vec<AffinityTrace>,
}

/// GLB in metres, y up, one node and one PBR material per part; ports travel as node extras.
pub fn glb(parts: &[Part], ports: &[Port], joins: &[V3]) -> Vec<u8> { glb_with(parts, ports, joins, Value::Null) }
/// The same, with the recipe that made it, so that the program can make it again at another quality.
pub fn glb_with(parts: &[Part], ports: &[Port], joins: &[V3], recipe: Value) -> Vec<u8> {
    glb_export(parts, ports, joins, &ExportOpts { recipe, art_style: style::get(), ..Default::default() })
}

struct GlbBuilder<'a> {
    parts: &'a [Part],
    opts: &'a ExportOpts,
    regions: &'a HashMap<String, String>,
    palette: Option<atlas::PaletteAtlas>,
    atlas_mat_idx: Option<usize>,
    all_lo: V3,
    all_hi: V3,
    masks: Option<Vec<Vec<[[f32; 4]; 3]>>>,
    bin: Vec<u8>,
    views: Vec<Value>,
    acc: Vec<Value>,
    meshes: Vec<Value>,
    nodes: Vec<Value>,
    mats: Vec<Value>,
    mat_ix: HashMap<atlas::MatKey, usize>,
    mat_names: atlas::MatNames,
    images: Vec<Value>,
    samplers: Vec<Value>,
    textures: Vec<Value>,
    exts: std::collections::BTreeSet<&'static str>,
    root_nodes: Vec<usize>,
}

impl<'a> GlbBuilder<'a> {
    fn yup(v: V3, k: f64) -> [f32; 3] { [(v[0] * k) as f32, (v[2] * k) as f32, (-v[1] * k) as f32] }

    fn push_view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        let at = self.bin.len();
        let l = bytes.len();
        self.bin.extend_from_slice(bytes);
        while self.bin.len() % 4 != 0 { self.bin.push(0); }
        let mut v = json!({"buffer": 0, "byteOffset": at, "byteLength": l});
        if let Some(t) = target { v["target"] = json!(t); }
        self.views.push(v);
        self.views.len() - 1
    }

    fn register_pbr_mat(&mut self, m: &Material) -> usize {
        let key = atlas::MatKey::of(m);
        if let Some(&idx) = self.mat_ix.get(&key) { return idx; }
        let unique = self.mat_names.assign(m.name);
        let c = m.color;
        let mut v = json!({"name": unique, "pbrMetallicRoughness": {"baseColorFactor": [c[0], c[1], c[2], 1.0], "metallicFactor": m.metallic, "roughnessFactor": m.roughness}});
        if self.palette.is_none() && m.strength == 0.0 {
            self.exts.insert("KHR_texture_transform");
            let tile = json!({"KHR_texture_transform": {"scale": [UV_TILE_MM / WEAR_MM, UV_TILE_MM / WEAR_MM]}});
            v["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": 0, "extensions": tile});
            v["pbrMetallicRoughness"]["metallicRoughnessTexture"] = json!({"index": 1, "extensions": tile});
        }
        let f = materials::finished(m);
        let mut exts = serde_json::Map::new();
        if let Some(cl) = f["clear"].as_f64().filter(|&c| c > 0.0) {
            self.exts.insert("KHR_materials_transmission");
            exts.insert("KHR_materials_transmission".into(), json!({"transmissionFactor": cl}));
        }
        if let Some(ior) = f["ior"].as_f64() {
            self.exts.insert("KHR_materials_ior");
            exts.insert("KHR_materials_ior".into(), json!({"ior": ior}));
        }
        if m.strength > 0.0 {
            self.exts.insert("KHR_materials_emissive_strength");
            v["emissiveFactor"] = json!(m.emissive);
            exts.insert("KHR_materials_emissive_strength".into(), json!({"emissiveStrength": m.strength}));
        }
        if !exts.is_empty() {
            v["extensions"] = Value::Object(exts);
        }
        v["extras"] = json!({"finish": f});
        let idx = self.mats.len();
        self.mats.push(v);
        self.mat_ix.insert(key, idx);
        idx
    }

    fn part_region(&self, part_name: &str) -> String {
        self.regions.get(part_name).cloned().unwrap_or_else(|| {
            part_name.split_once('.').map(|(pfx, _)| pfx.to_string()).unwrap_or_else(|| "__root__".to_string())
        })
    }

    fn emit_prim(&mut self, part_indices: &[usize], pivot: V3, mat_id: usize, use_atlas_uv: bool) -> Value {
        let (mut vs, mut ix, mut part_tris, mut part_regions) = (Vec::<[f32; 12]>::new(), Vec::<u32>::new(), Vec::<usize>::new(), Vec::<String>::new());
        for &pi in part_indices {
            let p = &self.parts[pi];
            let nrm = p.normals();
            let remapped = if use_atlas_uv {
                self.palette.as_ref().and_then(|pa| pa.cells.get(&atlas::MatKey::of(&p.material)).map(|&c| atlas::remap_uvs_to_cell(p, c, self.all_lo[2], self.all_hi[2])))
            } else { None };
            let uvs: &[[[f64; 2]; 3]] = remapped.as_deref().unwrap_or(&p.uv);
            let pmask = self.masks.as_ref().map(|m| &m[pi]);
            // Scope vertex dedup per solid so separate touching solids never weld into non-manifold edges
            let mut seen: HashMap<[u32; 12], u32> = HashMap::new();
            part_tris.push(p.t.len());
            part_regions.push(self.part_region(&p.name));
            for (i, t) in p.t.iter().enumerate() {
                for k in 0..3 {
                    let pos = Self::yup(sub(p.v[t[k] as usize], pivot), 0.001);
                    let nor = Self::yup(nrm[i][k], 1.0);
                    let u = uvs[i][k];
                    let mk = pmask.map(|pm| pm[i][k]).unwrap_or([0.0; 4]);
                    let r = [pos[0], pos[1], pos[2], nor[0], nor[1], nor[2], u[0] as f32, u[1] as f32, mk[0], mk[1], mk[2], mk[3]];
                    let next = vs.len() as u32;
                    let id = *seen.entry(r.map(f32::to_bits)).or_insert(next);
                    if id == next { vs.push(r); }
                    ix.push(id);
                }
            }
        }
        let col = |a: usize, b: usize| vs.iter().flat_map(|r| r[a..b].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>()).collect::<Vec<u8>>();
        let vp = self.push_view(&col(0, 3), Some(34962));
        let vn = self.push_view(&col(3, 6), Some(34962));
        let vu = self.push_view(&col(6, 8), Some(34962));
        let vi = self.push_view(&ix.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>(), Some(34963));
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for r in &vs { for i in 0..3 { lo[i] = lo[i].min(r[i]); hi[i] = hi[i].max(r[i]); } }
        let a_pos = self.acc.len();
        self.acc.push(json!({"bufferView": vp, "componentType": 5126, "count": vs.len(), "type": "VEC3", "min": lo, "max": hi}));
        let a_nor = self.acc.len();
        self.acc.push(json!({"bufferView": vn, "componentType": 5126, "count": vs.len(), "type": "VEC3"}));
        let a_uv0 = self.acc.len();
        self.acc.push(json!({"bufferView": vu, "componentType": 5126, "count": vs.len(), "type": "VEC2"}));
        let a_idx = self.acc.len();
        self.acc.push(json!({"bufferView": vi, "componentType": 5125, "count": ix.len(), "type": "SCALAR"}));
        let mut attrs = json!({"POSITION": a_pos, "NORMAL": a_nor, "TEXCOORD_0": a_uv0});
        if self.opts.godot {
            let vt2 = self.push_view(&col(8, 10), Some(34962));
            let vt3 = self.push_view(&col(10, 12), Some(34962));
            let a_uv2 = self.acc.len();
            self.acc.push(json!({"bufferView": vt2, "componentType": 5126, "count": vs.len(), "type": "VEC2"}));
            let a_uv3 = self.acc.len();
            self.acc.push(json!({"bufferView": vt3, "componentType": 5126, "count": vs.len(), "type": "VEC2"}));
            attrs["TEXCOORD_2"] = json!(a_uv2);
            attrs["TEXCOORD_3"] = json!(a_uv3);
        }
        let mut prim = json!({"attributes": attrs, "indices": a_idx, "material": mat_id});
        if part_tris.len() > 1 {
            prim["extras"] = json!({"part_tris": part_tris, "part_regions": part_regions});
        } else if let Some(reg) = part_regions.first() {
            prim["extras"] = json!({"region": reg});
        }
        prim
    }

    fn emit_collider(&mut self, name: &str, part_indices: &[usize], pivot: V3) -> Option<usize> {
        if !self.opts.collision || part_indices.is_empty() { return None; }
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for &pi in part_indices {
            let (a, b) = self.parts[pi].bounds();
            for k in 0..3 { lo[k] = lo[k].min(a[k] - pivot[k]); hi[k] = hi[k].max(b[k] - pivot[k]); }
        }
        let (vs, ix) = atlas::box_collider_mesh(lo, hi);
        let pos_bytes: Vec<u8> = vs.iter().flat_map(|v| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>()).collect();
        let idx_bytes: Vec<u8> = ix.iter().flat_map(|x| x.to_le_bytes()).collect();
        let vp = self.push_view(&pos_bytes, Some(34962));
        let vi = self.push_view(&idx_bytes, Some(34963));
        let (mut mlo, mut mhi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in &vs { for i in 0..3 { mlo[i] = mlo[i].min(v[i]); mhi[i] = mhi[i].max(v[i]); } }
        let a_pos = self.acc.len();
        self.acc.push(json!({"bufferView": vp, "componentType": 5126, "count": vs.len(), "type": "VEC3", "min": mlo, "max": mhi}));
        let a_idx = self.acc.len();
        self.acc.push(json!({"bufferView": vi, "componentType": 5125, "count": ix.len(), "type": "SCALAR"}));
        let mesh_id = self.meshes.len();
        self.meshes.push(json!({"name": format!("{name}-colonly"), "primitives": [{"attributes": {"POSITION": a_pos}, "indices": a_idx}]}));
        let node_id = self.nodes.len();
        self.nodes.push(json!({"name": format!("{name}-colonly"), "mesh": mesh_id, "extras": {"collider": "aabb"}}));
        Some(node_id)
    }

    fn emit_group_node(&mut self, group_name: &str, part_indices: &[usize], pivot: V3, rel_translation: V3, motion_meta: Option<Value>, extra_children: Vec<usize>) -> Option<usize> {
        if part_indices.is_empty() && extra_children.is_empty() { return None; }
        let mut children: Vec<usize> = extra_children;
        if let Some(m_atlas) = self.atlas_mat_idx {
            let mut mesh_id_opt = None;
            if !part_indices.is_empty() {
                let mut opaque = vec![];
                let mut special_order: Vec<usize> = vec![];
                let mut special_map: HashMap<usize, Vec<usize>> = HashMap::new();
                for &pi in part_indices {
                    let mat = self.parts[pi].material;
                    if atlas::is_special(&mat) {
                        let mid = self.register_pbr_mat(&mat);
                        if !special_map.contains_key(&mid) { special_order.push(mid); }
                        special_map.entry(mid).or_default().push(pi);
                    } else {
                        opaque.push(pi);
                    }
                }
                let mut prims = vec![];
                if !opaque.is_empty() { prims.push(self.emit_prim(&opaque, pivot, m_atlas, true)); }
                for mid in special_order {
                    let ids = &special_map[&mid];
                    prims.push(self.emit_prim(ids, pivot, mid, false));
                }
                let mesh_id = self.meshes.len();
                self.meshes.push(json!({"name": group_name, "primitives": prims}));
                mesh_id_opt = Some(mesh_id);
            }
            if let Some(meta) = motion_meta {
                if let Some(c) = self.emit_collider(group_name, part_indices, pivot) { children.push(c); }
                let mut node = json!({"name": group_name, "translation": Self::yup(rel_translation, 0.001), "extras": {"motion": meta}});
                if let Some(mesh_id) = mesh_id_opt { node["mesh"] = json!(mesh_id); }
                if !children.is_empty() { node["children"] = json!(children); }
                let nid = self.nodes.len();
                self.nodes.push(node);
                Some(nid)
            } else {
                if let Some(mesh_id) = mesh_id_opt {
                    let nid = self.nodes.len();
                    self.nodes.push(json!({"name": group_name, "mesh": mesh_id}));
                    self.root_nodes.push(nid);
                }
                if let Some(c) = self.emit_collider(group_name, part_indices, pivot) { self.root_nodes.push(c); }
                None
            }
        } else {
            for &pi in part_indices {
                let mat = self.parts[pi].material;
                let mid = self.register_pbr_mat(&mat);
                let prim = self.emit_prim(&[pi], pivot, mid, false);
                let mesh_id = self.meshes.len();
                let pname = self.parts[pi].name.clone();
                let reg = self.part_region(&pname);
                self.meshes.push(json!({"name": pname, "primitives": [prim]}));
                let nid = self.nodes.len();
                self.nodes.push(json!({"name": pname, "mesh": mesh_id, "extras": {"region": reg}}));
                if motion_meta.is_some() { children.push(nid); } else { self.root_nodes.push(nid); }
            }
            if let Some(c) = self.emit_collider(group_name, part_indices, pivot) {
                if motion_meta.is_some() { children.push(c); } else { self.root_nodes.push(c); }
            }
            if let Some(meta) = motion_meta {
                let nid = self.nodes.len();
                self.nodes.push(json!({"name": group_name, "translation": Self::yup(rel_translation, 0.001), "children": children, "extras": {"motion": meta}}));
                Some(nid)
            } else {
                None
            }
        }
    }
}

/// Full GLB exporter supporting deterministic material identity, pivoted rigid-group motions,
/// post-merge Palette Gradient Atlas batching, and Godot-optimized shader channels / `-colonly` colliders.
pub fn glb_export(parts: &[Part], ports: &[Port], joins: &[V3], opts: &ExportOpts) -> Vec<u8> {
    glb_export_regions(parts, ports, joins, opts, &HashMap::new())
}

/// Full GLB exporter with explicit part-name -> region-id metadata for region-local wear scaling.
pub fn glb_export_regions(parts: &[Part], ports: &[Port], joins: &[V3], opts: &ExportOpts, regions: &HashMap<String, String>) -> Vec<u8> {
    let (all_lo, all_hi) = if parts.is_empty() { ([0.0; 3], [0.0; 3]) } else { bounds(parts) };
    let masks = if opts.godot { Some(atlas::compute_vertex_masks(parts)) } else { None };
    let palette = if let Some(ref shared) = opts.shared_atlas {
        Some((**shared).clone())
    } else if opts.atlas {
        atlas::build_palette_atlas(parts, opts.art_style, 512, opts.atlas_exact)
    } else {
        None
    };

    let mut b = GlbBuilder {
        parts,
        opts,
        regions,
        palette,
        atlas_mat_idx: None,
        all_lo,
        all_hi,
        masks,
        bin: Vec::new(),
        views: vec![],
        acc: vec![],
        meshes: vec![],
        nodes: vec![],
        mats: vec![],
        mat_ix: HashMap::new(),
        mat_names: atlas::MatNames::default(),
        images: vec![],
        samplers: vec![],
        textures: vec![],
        exts: std::collections::BTreeSet::new(),
        root_nodes: vec![],
    };

    if let Some((albedo_png, mr_png, entries)) = b.palette.as_ref().map(|pa| {
        let ents = pa.entries.iter().map(|(n, m, r)| json!({"name": n, "made_of": m.of, "rect": [r.u0, r.v0, r.u1, r.v1]})).collect::<Vec<_>>();
        (pa.albedo_png.clone(), pa.mr_png.clone(), ents)
    }) {
        if let Some((ref a_uri, ref mr_uri)) = opts.external_atlas_uris {
            b.images.push(json!({"uri": a_uri}));
            b.images.push(json!({"uri": mr_uri}));
        } else {
            let va = b.push_view(&albedo_png, None);
            let vm = b.push_view(&mr_png, None);
            b.images.push(json!({"bufferView": va, "mimeType": "image/png"}));
            b.images.push(json!({"bufferView": vm, "mimeType": "image/png"}));
        }
        b.samplers.push(json!({"wrapS": 33071, "wrapT": 33071, "magFilter": 9729, "minFilter": 9729}));
        b.textures.push(json!({"source": 0, "sampler": 0}));
        b.textures.push(json!({"source": 1, "sampler": 0}));
        let m_idx = b.mats.len();
        let mat_name = opts.atlas_mat_name.as_deref().unwrap_or("M_Atlas");
        b.mats.push(json!({
            "name": mat_name,
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "metallicFactor": 1.0,
                "roughnessFactor": 1.0,
                "baseColorTexture": {"index": 0},
                "metallicRoughnessTexture": {"index": 1}
            },
            "extras": {"atlas": "palette", "art_style": opts.art_style.as_str(), "entries": entries}
        }));
        b.atlas_mat_idx = Some(m_idx);
    } else {
        for img in wear() {
            let v = b.push_view(&img, None);
            b.images.push(json!({"bufferView": v, "mimeType": "image/png"}));
        }
        b.samplers.push(json!({"wrapS": 10497, "wrapT": 10497}));
        b.textures.push(json!({"source": 0, "sampler": 0}));
        b.textures.push(json!({"source": 1, "sampler": 0}));
    }

    // Assign each part to its most-specific (smallest) motion group, and compute direct parent-child motion nesting
    let nm = opts.motions.len();
    let mut part_sets: Vec<std::collections::BTreeSet<&str>> = Vec::with_capacity(nm);
    for mot in &opts.motions {
        part_sets.push(mot.parts.iter().map(String::as_str).collect());
    }
    let mut parent_motion: Vec<Option<usize>> = vec![None; nm];
    for mi in 0..nm {
        let mut best: Option<(usize, usize)> = None; // (set_len, pj)
        for pj in 0..nm {
            if pj == mi { continue; }
            let is_parent = if part_sets[mi] == part_sets[pj] {
                pj < mi
            } else {
                part_sets[mi].is_subset(&part_sets[pj])
            };
            if is_parent {
                let cand = (part_sets[pj].len(), pj);
                if best.is_none_or(|b| cand.0 < b.0 || (cand.0 == b.0 && cand.1 > b.1)) {
                    best = Some(cand);
                }
            }
        }
        parent_motion[mi] = best.map(|b| b.1);
    }

    let mut part_group: Vec<Option<usize>> = vec![None; parts.len()];
    for (pi, p) in parts.iter().enumerate() {
        let mut best: Option<(usize, usize)> = None;
        for (mi, s) in part_sets.iter().enumerate() {
            if s.contains(p.name.as_str()) {
                let cand = (s.len(), mi);
                if best.is_none_or(|b| cand.0 < b.0 || (cand.0 == b.0 && cand.1 > b.1)) {
                    best = Some(cand);
                }
            }
        }
        part_group[pi] = best.map(|b| b.1);
    }

    let static_indices: Vec<usize> = (0..parts.len()).filter(|&i| part_group[i].is_none()).collect();
    b.emit_group_node("static", &static_indices, [0.0; 3], [0.0; 3], None, vec![]);

    fn emit_motion_subtree(
        b: &mut GlbBuilder,
        mi: usize,
        parent_pivot: V3,
        part_group: &[Option<usize>],
        parent_motion: &[Option<usize>],
    ) -> Option<usize> {
        let mot = &b.opts.motions[mi];
        let child_motions: Vec<usize> = (0..parent_motion.len()).filter(|&c| parent_motion[c] == Some(mi)).collect();
        let mut child_nids = Vec::new();
        for cm in child_motions {
            if let Some(cnid) = emit_motion_subtree(b, cm, mot.o, part_group, parent_motion) {
                child_nids.push(cnid);
            }
        }
        let indices: Vec<usize> = (0..b.parts.len()).filter(|&i| part_group[i] == Some(mi)).collect();
        let kind = if mot.turn { "turn" } else { "slide" };
        let gname = format!("MOTION_{mi}_{kind}");
        let meta = json!({
            "kind": kind,
            "pivot_mm": mot.o,
            "axis": GlbBuilder::yup(unit(mot.axis), 1.0),
            "from": mot.from,
            "to": mot.to,
            "parts": mot.parts,
            "parent": parent_motion[mi]
        });
        b.emit_group_node(&gname, &indices, mot.o, sub(mot.o, parent_pivot), Some(meta), child_nids)
    }

    for mi in 0..nm {
        if parent_motion[mi].is_none() {
            if let Some(nid) = emit_motion_subtree(&mut b, mi, [0.0; 3], &part_group, &parent_motion) {
                b.root_nodes.push(nid);
            }
        }
    }

    for q in ports {
        let nid = b.nodes.len();
        let mut extras = json!({
            "dir": GlbBuilder::yup(q.dir, 1.0),
            "dir_mm": q.dir,
            "pos_mm": q.pos,
            "radius_m": q.radius / 1000.0,
            "kind": q.kind,
            "size": q.size,
            "gender": q.gender,
        });
        if let Some(fp) = q.footprint { extras["footprint_mm"] = json!(fp); }
        if let Some(bs) = q.bolt_span { extras["bolt_span_mm"] = json!(bs); }
        b.nodes.push(json!({"name": format!("PORT_{}", q.name), "translation": GlbBuilder::yup(q.pos, 0.001), "extras": extras}));
        b.root_nodes.push(nid);
    }
    for s in &opts.sites {
        let nid = b.nodes.len();
        b.nodes.push(json!({
            "name": format!("SITE_{}", s.name),
            "translation": GlbBuilder::yup(s.at.t, 0.001),
            "extras": {
                "origin_mm": s.at.t,
                "x": GlbBuilder::yup(s.at.x, 1.0),
                "y": GlbBuilder::yup(s.at.y, 1.0),
                "z": GlbBuilder::yup(s.at.z, 1.0),
                "x_mm": s.at.x,
                "y_mm": s.at.y,
                "z_mm": s.at.z,
                "size_mm": s.size,
                "taken_mm": s.taken,
            }
        }));
        b.root_nodes.push(nid);
    }

    let regions_map: serde_json::Map<String, Value> = parts.iter().map(|p| (p.name.clone(), json!(b.part_region(&p.name)))).collect();
    let mut asset_extras = json!({"joins": joins, "recipe": opts.recipe, "art_style": opts.art_style.as_str(), "regions": regions_map});
    if !opts.affinity_traces.is_empty() {
        asset_extras["affinity_traces"] = json!(opts.affinity_traces);
    }
    if let Some(ref pa) = b.palette {
        asset_extras["atlas"] = json!("palette");
        asset_extras["atlas_size"] = json!(pa.size);
    }
    if opts.godot {
        let mut ch = json!({"TEXCOORD_2": ["convex_edge", "cavity_ao"], "TEXCOORD_3": ["height", "wear_weight"]});
        let has_detail = b.mats.iter().any(|m| {
            let f = &m["extras"]["finish"];
            !f["bump"].is_null() || !f["detail_scale_mm"].is_null()
        });
        if has_detail {
            ch["micro_detail_channel"] = json!("TEXCOORD_1");
        }
        asset_extras["godot_channels"] = ch;
    }
    let mut doc = json!({
        "asset": {"version": "2.0", "generator": "gen3d", "extras": asset_extras},
        "scene": 0,
        "scenes": [{"nodes": b.root_nodes}],
        "nodes": b.nodes,
        "meshes": b.meshes,
        "materials": b.mats,
        "accessors": b.acc,
        "bufferViews": b.views,
        "buffers": [{"byteLength": b.bin.len()}],
        "images": b.images,
        "samplers": b.samplers,
        "textures": b.textures
    });
    if !b.exts.is_empty() {
        doc["extensionsUsed"] = json!(b.exts.into_iter().collect::<Vec<_>>());
    }
    let mut j = serde_json::to_vec(&doc).unwrap();
    while j.len() % 4 != 0 { j.push(b' '); }
    let mut o = Vec::new();
    for x in [0x46546C67u32, 2, (28 + j.len() + b.bin.len()) as u32, j.len() as u32, 0x4E4F534A] { o.extend(x.to_le_bytes()); }
    o.extend(j);
    for x in [b.bin.len() as u32, 0x004E4942] { o.extend(x.to_le_bytes()); }
    o.extend(b.bin);
    o
}

/// The wear tile repeats every this many mm of surface.
const WEAR_MM: f64 = 240.0;
/// Two tileable 256 x 256 PNGs from one noise: a base colour multiplier (0.86 to 1, grey) and a metallic-roughness map (roughness 0.7 to 1 x
/// the material's, metallic 1 x). Soft blotches and fine grain, so that paint shows handling and metal shows polish marks.
fn wear() -> [Vec<u8>; 2] {
    const N: usize = 256;
    let hash = |x: i64, y: i64, s: u64| { let mut h = (x as u64).wrapping_mul(0x9E3779B97F4A7C15) ^ (y as u64).wrapping_mul(0xC2B2AE3D27D4EB4F) ^ s.wrapping_mul(0x165667B19E3779F9); h ^= h >> 29; h = h.wrapping_mul(0xBF58476D1CE4E5B9); h ^= h >> 32; (h & 0xFFFF) as f64 / 65535.0 };
    let noise = |x: f64, y: f64, cells: i64, s: u64| {
        let (fx, fy) = (x * cells as f64, y * cells as f64);
        let (ix, iy) = (fx.floor() as i64, fy.floor() as i64);
        let (tx, ty) = (fx - ix as f64, fy - iy as f64);
        let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
        let g = |a: i64, b: i64| hash(a.rem_euclid(cells), b.rem_euclid(cells), s);
        let top = g(ix, iy) * (1.0 - sx) + g(ix + 1, iy) * sx;
        let bot = g(ix, iy + 1) * (1.0 - sx) + g(ix + 1, iy + 1) * sx;
        top * (1.0 - sy) + bot * sy
    };
    let mut col = vec![0u8; N * N * 3];
    let mut mr = vec![0u8; N * N * 3];
    for y in 0..N { for x in 0..N {
        let (u, v) = (x as f64 / N as f64, y as f64 / N as f64);
        let blot = 0.5 * noise(u, v, 4, 1) + 0.3 * noise(u, v, 9, 2) + 0.2 * noise(u, v, 23, 3);
        let grain = 0.6 * noise(u, v, 64, 4) + 0.4 * noise(u, v, 128, 5);
        let streak = noise(u * 0.25, v * 4.0, 32, 6);                       // faint polish lines along u
        let c = (0.93 + 0.07 * (0.3 * noise(u, v, 23, 3) + 0.7 * grain)).min(1.0);      // no big blotches in the colour: the eye finds them again in every tile
        let r = (0.8 + 0.2 * (0.25 * blot + 0.55 * grain + 0.2 * streak)).min(1.0);
        let i = (y * N + x) * 3;
        col[i..i + 3].fill((c * 255.0).round() as u8);
        mr[i] = 0; mr[i + 1] = (r * 255.0).round() as u8; mr[i + 2] = 255;
    } }
    [png(N, &col), png(N, &mr)]
}
/// An RGB PNG, stored without compression.
fn png(n: usize, rgb: &[u8]) -> Vec<u8> { png_rgb(n, n, rgb) }
pub fn png_rgb(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> {
    fn crc(d: &[u8]) -> u32 { let mut c = 0xFFFF_FFFFu32; for &b in d { c ^= b as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; } } !c }
    let mut raw = Vec::with_capacity(h * (3 * w + 1));
    for y in 0..h { raw.push(0); raw.extend(&rgb[y * 3 * w..(y + 1) * 3 * w]); }
    let mut z = vec![0x78, 0x01];
    for (k, ch) in raw.chunks(65535).enumerate() { let last = (k + 1) * 65535 >= raw.len(); z.push(last as u8); z.extend((ch.len() as u16).to_le_bytes()); z.extend((!(ch.len() as u16)).to_le_bytes()); z.extend(ch); }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut o = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |t: &[u8], d: &[u8]| { o.extend((d.len() as u32).to_be_bytes()); let mut c = t.to_vec(); c.extend(d); o.extend(&c); o.extend(crc(&c).to_be_bytes()); };
    let mut ih = (w as u32).to_be_bytes().to_vec(); ih.extend((h as u32).to_be_bytes()); ih.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ih); chunk(b"IDAT", &z); chunk(b"IEND", &[]);
    o
}

#[cfg(test)]
mod outline_tests {
    use super::*;
    /// a cut deeper than half the short side (a 12 mm corner on an 18 mm door leaf) still gives a convex outline
    #[test]
    fn cut_rect_never_crosses_itself() {
        for &(x, y, c) in &[(300.0, 18.0, 12.0), (20.0, 20.0, 15.0), (100.0, 4.0, 3.0)] {
            let p = cut_rect(x, y, c);
            for i in 0..p.len() {
                let (a, b, d) = (p[i], p[(i + 1) % p.len()], p[(i + 2) % p.len()]);
                let z = (b[0] - a[0]) * (d[1] - b[1]) - (b[1] - a[1]) * (d[0] - b[0]);
                assert!(z >= -1e-9, "outline {x}x{y} cut {c} turns back at {i}");
            }
        }
    }
}

#[cfg(test)]
mod shading_tests {
    use super::*;
    /// a long straight tube shades round, not in bands: every side corner's normal points straight out from the axis
    /// (by area the split quads leaned them up to half a facet, chair geometry review 2026-12-18)
    #[test]
    fn a_long_tube_has_radial_normals() {
        let p = Part::rod("t", FITTING, Frame::at([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]), 12.0, 0.0, 400.0, 35);
        let n = p.normals();
        let mut worst: f64 = 0.0;
        for (t, ns) in p.t.iter().zip(&n) {
            for k in 0..3 {
                let v = p.v[t[k] as usize];
                if ns[k][1].abs() > 0.5 { continue; } // an end cap
                let radial = unit([v[0], 0.0, v[2]]);
                worst = worst.max(dot(ns[k], radial).clamp(-1.0, 1.0).acos().to_degrees());
            }
        }
        assert!(worst < 1.0, "a side normal is {worst:.2} degrees off radial");
    }
    /// a big flat face stays flat up to a rounded edge: no shadow of the rounding across it
    #[test]
    fn a_flat_face_shades_flat_beside_a_round_edge() {
        let ring = |d: f64| round_rect(300.0 - 2.0 * d, 40.0 - 2.0 * d, 6.0 - d);
        let q: Vec<(f64, f64)> = (0..=4).map(|k| { let a = TAU / 16.0 * k as f64; (5.0 * (1.0 - a.sin()), 5.0 * (1.0 - a.cos())) }).collect();
        let mut rings: Vec<_> = q.iter().map(|&(d, z)| (ring(d), z)).collect();
        rings.extend(q.iter().rev().map(|&(d, z)| (ring(d), 600.0 - z)));
        let p = Part::loft("s", FITTING, &rings);
        assert!(p.faults().is_empty(), "{:?}", p.faults());
        for (t, ns) in p.t.iter().zip(&p.normals()) {
            let [a, b, c] = t.map(|i| p.v[i as usize]);
            let f = unit(cross(sub(b, a), sub(c, a)));
            if f[1].abs() < 0.9999 || len(cross(sub(b, a), sub(c, a))) < 1000.0 { continue; }
            for n in ns { assert!(dot(*n, f) > 2f64.to_radians().cos(), "{n:?} on a face {f:?}"); }
        }
    }
    #[test]
    fn xf_inverse_and_align_dirs_are_exact_and_right_handed() {
        let xf = Xf { t: [120.0, -45.0, 310.0], ..Xf::turn([23.0, -41.0, 67.0]) };
        let id = xf.after(&xf.inverse());
        let p = [17.0, -83.0, 42.0];
        let q = id.p(p);
        assert!(len(sub(q, p)) < 1e-6, "roundtrip {p:?} -> {q:?}");
        for (a, b) in [
            ([0.0, 0.0, 1.0], [0.0, 0.0, 1.0]),
            ([0.0, 0.0, 1.0], [0.0, 0.0, -1.0]),
            ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0]),
            ([0.0, -1.0, 0.0], [0.0, 0.6, 0.8]),
        ] {
            let r = Xf::align_dirs(a, b);
            let mapped = r.dir(unit(a));
            assert!(len(sub(mapped, unit(b))) < 1e-6, "{a:?} -> {mapped:?}, expected {b:?}");
            let det = dot(r.x, cross(r.y, r.z));
            assert!((det - 1.0).abs() < 1e-6, "determinant {det} not +1");
        }
    }
    /// a loop tube closes on itself: no open edge where the last ring meets the first
    #[test]
    fn a_loop_tube_is_closed() {
        let pts: Vec<V3> = (0..40).map(|i| { let a = TAU * i as f64 / 40.0; [30.0 * a.cos(), 30.0 * a.sin(), 8.0 * (2.0 * a).cos()] }).collect();
        let p = Part::loop_tube("l", FITTING, &pts, 24, 3.0);
        assert!(p.faults().is_empty(), "{:?}", p.faults());
    }
    #[test]
    fn a_full_round_solid_has_no_bore_through_its_middle() {
        let p = Part::ring("cap", FITTING, Frame { o: [0.0; 3], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0] }, &[(0.2, 0.0), (10.0, 0.0), (10.0, 5.0), (0.2, 5.0)], 32);
        assert!(p.faults().is_empty(), "{:?}", p.faults());
        // every triangle faces up, down or away from the axis: a bore's wall would face the axis
        for t in &p.t {
            let [a, b, c] = t.map(|i| p.v[i as usize]);
            let (n, m) = (cross(sub(b, a), sub(c, a)), mul(add(a, add(b, c)), 1.0 / 3.0));
            assert!(n[0] * m[0] + n[1] * m[1] > -1e-6, "a wall inside the solid");
        }
    }

    #[test]
    fn glb_export_emits_finish_simultaneous_extensions_and_nested_motions() {
        let m_crys = Material::new("M_Crystal", [0.3, 0.6, 0.9], 0.0, 0.12).lit([0.1, 0.3, 0.6], 0.8).of("crystal");
        let p_static = Part::loft("chassis", FITTING, &[(cut_rect(20.0, 20.0, 0.0), 0.0), (cut_rect(20.0, 20.0, 0.0), 10.0)]);
        let p_caliper = Part::loft("w_fl.caliper", m_crys, &[(cut_rect(10.0, 10.0, 0.0), 0.0), (cut_rect(10.0, 10.0, 0.0), 10.0)]);
        let p_wheel = Part::loft("w_fl.tire", FITTING, &[(cut_rect(12.0, 12.0, 0.0), 0.0), (cut_rect(12.0, 12.0, 0.0), 10.0)]);
        let opts = ExportOpts {
            motions: vec![
                csg::Motion { parts: vec!["w_fl.caliper".into(), "w_fl.tire".into()], turn: true, o: [100.0, 0.0, 0.0], axis: [0.0, 0.0, 1.0], from: -28.0, to: 28.0 },
                csg::Motion { parts: vec!["w_fl.tire".into()], turn: true, o: [120.0, 0.0, 0.0], axis: [1.0, 0.0, 0.0], from: 0.0, to: 360.0 },
            ],
            ..Default::default()
        };
        let bytes = glb_export(&[p_static, p_caliper, p_wheel], &[], &[], &opts);
        let jl = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let doc: Value = serde_json::from_slice(&bytes[20..20 + jl]).unwrap();
        let crys = doc["materials"].as_array().unwrap().iter().find(|m| m["name"] == "M_Crystal").unwrap();
        assert_eq!(crys["extras"]["finish"]["made_of"], json!("crystal"));
        assert!(crys["extensions"].get("KHR_materials_transmission").is_some());
        assert!(crys["extensions"].get("KHR_materials_ior").is_some());
        assert!(crys["extensions"].get("KHR_materials_emissive_strength").is_some());
        let nodes = doc["nodes"].as_array().unwrap();
        let m0 = nodes.iter().find(|n| n["name"] == "MOTION_0_turn").unwrap();
        let m1_idx = nodes.iter().position(|n| n["name"] == "MOTION_1_turn").unwrap();
        assert!(m0["children"].as_array().unwrap().iter().any(|c| c.as_u64() == Some(m1_idx as u64)));
        assert_eq!(doc["asset"]["extras"]["regions"]["w_fl.tire"], json!("w_fl"));
    }

    #[test]
    fn glb_export_emits_site_nodes_port_footprints_and_affinity_traces() {
        let p = Part::loft("post", FITTING, &[(cut_rect(40.0, 40.0, 0.0), 0.0), (cut_rect(40.0, 40.0, 0.0), 200.0)]);
        let mut pt = Port::new("bracket_out", [0.0, -20.0, 150.0], [0.0, -1.0, 0.0], 80.0);
        pt.kind = "bracket_mount".into();
        pt.size = 160.0;
        pt.gender = "female".into();
        pt.footprint = Some([200.0, 360.0]);
        pt.bolt_span = Some([126.0, 282.0]);
        let st = Site::new("crest_front", [0.0, -1.0, 0.0], [0.0, -20.0, 180.0], [120.0, 40.0]).taken([-20.0, -10.0, 20.0, 10.0]);
        let tr = AffinityTrace {
            step: 1,
            op: "snap".into(),
            child: "arm".into(),
            child_gen: "bracket_arm".into(),
            child_endpoint: "root".into(),
            host_endpoint: "collar.bracket_out".into(),
            kind: "bracket_mount".into(),
            gender_pair: "male->female".into(),
            child_size: 156.0,
            host_size: 160.0,
            size_delta_pct: 2.5,
            child_footprint: Some([156.0, 320.0]),
            host_footprint: Some([200.0, 360.0]),
            child_bolt_span: Some([126.0, 282.0]),
            bolt_margin_mm: Some([37.0, 39.0]),
            flange_margin_mm: Some([22.0, 20.0]),
            world_pos: [0.0, -20.0, 150.0],
            host_dir: [0.0, -1.0, 0.0],
            roll_deg: 0.0,
            site_uv: None,
            taken_rect: None,
        };
        let opts = ExportOpts { sites: vec![st], affinity_traces: vec![tr], ..Default::default() };
        let bytes = glb_export(&[p], &[pt], &[], &opts);
        let jl = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let doc: Value = serde_json::from_slice(&bytes[20..20 + jl]).unwrap();
        let nodes = doc["nodes"].as_array().unwrap();
        let pn = nodes.iter().find(|n| n["name"] == "PORT_bracket_out").expect("PORT_bracket_out missing");
        assert_eq!(pn["extras"]["footprint_mm"], json!([200.0, 360.0]));
        assert_eq!(pn["extras"]["bolt_span_mm"], json!([126.0, 282.0]));
        let sn = nodes.iter().find(|n| n["name"] == "SITE_crest_front").expect("SITE_crest_front missing");
        assert_eq!(sn["extras"]["size_mm"], json!([120.0, 40.0]));
        assert_eq!(sn["extras"]["taken_mm"], json!([[-20.0, -10.0, 20.0, 10.0]]));
        assert_eq!(doc["asset"]["extras"]["affinity_traces"][0]["bolt_margin_mm"], json!([37.0, 39.0]));
    }

    #[test]
    fn narrow_chamfer_smooths_up_to_50_deg_while_90_and_wide_facets_stay_hard() {
        // 1. 100x100x100 box with a 4 mm 45-degree chamfer on top edge: narrow strip (<12 mm) blends normals.
        let ch = Part::loft("bev", FITTING, &[
            (cut_rect(100.0, 100.0, 0.0), 0.0),
            (cut_rect(100.0, 100.0, 0.0), 96.0),
            (cut_rect(92.0, 92.0, 0.0), 100.0),
        ]);
        let ns = ch.normals();
        let mut saw_blended = false;
        for (i, t) in ch.t.iter().enumerate() {
            let [a, b, c] = t.map(|idx| ch.v[idx as usize]);
            let fn_ = unit(cross(sub(b, a), sub(c, a)));
            if fn_[2] > 0.99 {
                for &vn in &ns[i] {
                    let ang = dot(vn, fn_).clamp(-1.0, 1.0).acos().to_degrees();
                    if ang > 0.1 {
                        assert!(ang < 15.0, "chamfer blend pulled large face normal too far: {ang:.2} deg");
                        saw_blended = true;
                    }
                }
            }
        }
        assert!(saw_blended, "expected narrow 4mm 45-deg chamfer to smoothly blend adjacent top-face vertex normals");

        // 2. Unbeveled 90-degree box keeps strictly orthogonal hard normals (dot == 0.0).
        let sq = vec![[-50.0, -50.0], [50.0, -50.0], [50.0, 50.0], [-50.0, 50.0]];
        let bx = Part::loft("box", FITTING, &[
            (sq.clone(), 0.0),
            (sq, 100.0),
        ]);
        let bns = bx.normals();
        for (i, t) in bx.t.iter().enumerate() {
            let [a, b, c] = t.map(|idx| bx.v[idx as usize]);
            let fn_ = unit(cross(sub(b, a), sub(c, a)));
            for &vn in &bns[i] {
                assert!(dot(vn, fn_) > 0.9999, "unbeveled 90-deg box corner should stay hard");
            }
        }

        // 3. Wide 40 mm 45-degree roof facet stays crisp (width_g >= 12 mm).
        let roof = Part::loft("roof", FITTING, &[
            (cut_rect(160.0, 160.0, 0.0), 0.0),
            (cut_rect(160.0, 160.0, 0.0), 120.0),
            (cut_rect(80.0, 80.0, 0.0), 160.0),
        ]);
        let rns = roof.normals();
        for (i, t) in roof.t.iter().enumerate() {
            let [a, b, c] = t.map(|idx| roof.v[idx as usize]);
            let fn_ = unit(cross(sub(b, a), sub(c, a)));
            if fn_[2] > 0.99 {
                for &vn in &rns[i] {
                    assert!(dot(vn, fn_) > 0.9999, "wide 40mm 45-deg facet must keep hard crease normal");
                }
            }
        }
    }
}
