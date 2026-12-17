//! Solid parts shared by every generator. Units are millimetres, z is up. Every constructor returns a closed solid with UVs at one real scale.
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::f64::consts::TAU;

pub type V3 = [f64; 3];
/// One UV unit is this many millimetres on the surface, on every part (NAGER's panel tile is 150 cm).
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

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Material { pub name: &'static str, pub color: [f64; 3], pub metallic: f64, pub roughness: f64 }

#[derive(Clone, Debug)]
pub struct Part { pub name: String, pub material: Material, pub v: Vec<V3>, pub t: Vec<[u32; 3]>, pub uv: Vec<[[f64; 2]; 3]> }

#[derive(Clone, Debug, Serialize)]
pub struct Port { pub name: String, pub pos: V3, pub dir: V3, pub radius: f64 }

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
            let arc = (mean - inner * wall.unwrap_or(0.0)) * TAU / n as f64;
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

    /// A ring: a closed outline of (radius, height) turned about the frame's z axis. Every radius must be above zero.
    pub fn ring(name: &str, material: Material, f: Frame, outline: &[(f64, f64)], n: usize) -> Part {
        let mut p = Part::new(name, material);
        let m = outline.len();
        let mut s = vec![0.0; m + 1];
        for i in 0..m { let (a, b) = (outline[i], outline[(i + 1) % m]); s[i + 1] = s[i] + (a.0 - b.0).hypot(a.1 - b.1); }
        for &(r, h) in outline { for k in 0..n { let a = TAU * k as f64 / n as f64; p.v.push(f.p(r * a.cos(), r * a.sin(), h)); } }
        for i in 0..m {
            let j = (i + 1) % m;
            let arc = (outline[i].0 + outline[j].0) / 2.0 * TAU / n as f64;
            for k in 0..n {
                let k1 = (k + 1) % n;
                let q = [i * n + k, i * n + k1, j * n + k1, j * n + k].map(|x| x as u32);
                let (u0, u1) = (arc * k as f64, arc * (k + 1) as f64);
                p.quad(q, [[u0, s[i]], [u1, s[i]], [u1, s[i + 1]], [u0, s[i + 1]]]);
            }
        }
        p.outward()
    }

    /// A solid disc or rod: radius r from height h0 to h1 on the frame's z axis.
    pub fn rod(name: &str, material: Material, f: Frame, r: f64, h0: f64, h1: f64, n: usize) -> Part {
        let g = |h: f64| Frame { o: f.p(0.0, 0.0, h), ..f };
        Part::sweep(name, material, &[g(h0), g(h1)], n, None, |_, _| r)
    }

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

    /// Corner normals: smooth across edges flatter than 40 degrees, hard across the rest.
    fn normals(&self) -> Vec<[V3; 3]> {
        let face: Vec<V3> = self.t.iter().map(|t| { let [a, b, c] = t.map(|i| self.v[i as usize]); cross(sub(b, a), sub(c, a)) }).collect();
        let mut at: Vec<Vec<u32>> = vec![vec![]; self.v.len()];
        for (i, t) in self.t.iter().enumerate() { for &k in t { at[k as usize].push(i as u32); } }
        let lim = 40f64.to_radians().cos();
        self.t.iter().enumerate().map(|(i, t)| t.map(|k| {
            let me = unit(face[i]);
            unit(at[k as usize].iter().map(|&j| face[j as usize]).filter(|f| dot(unit(*f), me) > lim).fold([0.0; 3], add))
        })).collect()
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

/// GLB in metres, y up, one node and one PBR material per part; ports travel as node extras.
pub fn glb(parts: &[Part], ports: &[Port]) -> Vec<u8> {
    let (mut bin, mut views, mut acc, mut meshes, mut nodes, mut mats) = (Vec::<u8>::new(), vec![], vec![], vec![], vec![], Vec::<Value>::new());
    let mut mat_ix: HashMap<&str, usize> = HashMap::new();
    let yup = |v: V3, k: f64| [(v[0] * k) as f32, (v[2] * k) as f32, (-v[1] * k) as f32];
    for p in parts {
        let nrm = p.normals();
        let mut seen: HashMap<[u32; 8], u32> = HashMap::new();
        let (mut vs, mut ix) = (Vec::<[f32; 8]>::new(), Vec::<u32>::new());
        for (i, t) in p.t.iter().enumerate() { for k in 0..3 {
            let (a, b, u) = (yup(p.v[t[k] as usize], 0.001), yup(nrm[i][k], 1.0), p.uv[i][k]);
            let r = [a[0], a[1], a[2], b[0], b[1], b[2], u[0] as f32, u[1] as f32];
            let next = vs.len() as u32;
            let id = *seen.entry(r.map(f32::to_bits)).or_insert(next);
            if id == next { vs.push(r); }
            ix.push(id);
        } }
        let mut put = |bytes: Vec<u8>, target: u32| { let at = bin.len(); let l = bytes.len(); bin.extend(bytes); while bin.len() % 4 != 0 { bin.push(0); }
            views.push(json!({"buffer": 0, "byteOffset": at, "byteLength": l, "target": target})); views.len() - 1 };
        let col = |a: usize, b: usize| vs.iter().flat_map(|r| r[a..b].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>()).collect::<Vec<u8>>();
        let (vp, vn, vu) = (put(col(0, 3), 34962), put(col(3, 6), 34962), put(col(6, 8), 34962));
        let vi = put(ix.iter().flat_map(|x| x.to_le_bytes()).collect(), 34963);
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for r in &vs { for i in 0..3 { lo[i] = lo[i].min(r[i]); hi[i] = hi[i].max(r[i]); } }
        let a0 = acc.len();
        acc.push(json!({"bufferView": vp, "componentType": 5126, "count": vs.len(), "type": "VEC3", "min": lo, "max": hi}));
        acc.push(json!({"bufferView": vn, "componentType": 5126, "count": vs.len(), "type": "VEC3"}));
        acc.push(json!({"bufferView": vu, "componentType": 5126, "count": vs.len(), "type": "VEC2"}));
        acc.push(json!({"bufferView": vi, "componentType": 5125, "count": ix.len(), "type": "SCALAR"}));
        let m = *mat_ix.entry(p.material.name).or_insert_with(|| {
            let c = p.material.color;
            mats.push(json!({"name": p.material.name, "pbrMetallicRoughness": {"baseColorFactor": [c[0], c[1], c[2], 1.0], "metallicFactor": p.material.metallic, "roughnessFactor": p.material.roughness}}));
            mats.len() - 1
        });
        meshes.push(json!({"name": p.name, "primitives": [{"attributes": {"POSITION": a0, "NORMAL": a0 + 1, "TEXCOORD_0": a0 + 2}, "indices": a0 + 3, "material": m}]}));
        nodes.push(json!({"name": p.name, "mesh": meshes.len() - 1}));
    }
    for q in ports { nodes.push(json!({"name": format!("PORT_{}", q.name), "translation": yup(q.pos, 0.001), "extras": {"dir": yup(q.dir, 1.0), "radius_m": q.radius / 1000.0}})); }
    let all: Vec<usize> = (0..nodes.len()).collect();
    let mut j = serde_json::to_vec(&json!({"asset": {"version": "2.0", "generator": "gen3d"}, "scene": 0, "scenes": [{"nodes": all}], "nodes": nodes, "meshes": meshes,
        "materials": mats, "accessors": acc, "bufferViews": views, "buffers": [{"byteLength": bin.len()}]})).unwrap();
    while j.len() % 4 != 0 { j.push(b' '); }
    let mut o = Vec::new();
    for x in [0x46546C67u32, 2, (28 + j.len() + bin.len()) as u32, j.len() as u32, 0x4E4F534A] { o.extend(x.to_le_bytes()); }
    o.extend(j);
    for x in [bin.len() as u32, 0x004E4942] { o.extend(x.to_le_bytes()); }
    o.extend(bin);
    o
}
