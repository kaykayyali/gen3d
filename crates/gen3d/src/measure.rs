//! measure: what a .glb weighs and how it is built (triangles, size, closed, thinnest wall, sharpest edges), and with
//! --against how far it strays from a finer copy: in shape (mm) and in texture layout (mm on the surface).
use serde_json::{json, Value};
use shape::*;
use std::collections::HashMap;

pub struct Glb { pub parts: Vec<Part>, pub recipe: Value }

fn leak_name(s: &str) -> &'static str {
    use std::sync::Mutex;
    static NAMES: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
    let mut g = NAMES.lock().unwrap();
    *g.get_or_insert_with(HashMap::new).entry(s.to_string()).or_insert_with(|| Box::leak(s.to_string().into_boxed_str()))
}

pub fn read(path: &str) -> Result<Glb, String> {
    let d = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let word = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap()) as usize;
    if d.len() < 28 || &d[..4] != b"glTF" { return Err(format!("{path}: not a .glb")); }
    let jl = word(12);
    let j: Value = serde_json::from_slice(&d[20..20 + jl]).map_err(|e| e.to_string())?;
    let bin = &d[28 + jl..];
    let data = |a: &Value| -> Vec<u32> {
        let a = &j["accessors"][a.as_u64().unwrap() as usize];
        let v = &j["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
        let n = a["count"].as_u64().unwrap() as usize * match a["type"].as_str().unwrap() { "VEC3" => 3, "VEC2" => 2, _ => 1 };
        let o = v["byteOffset"].as_u64().unwrap_or(0) as usize;
        (0..n).map(|i| u32::from_le_bytes(bin[o + 4 * i..o + 4 * i + 4].try_into().unwrap())).collect()
    };
    let nodes = j["nodes"].as_array().cloned().unwrap_or_default();
    let mut parent: Vec<Option<usize>> = vec![None; nodes.len()];
    for (ni, n) in nodes.iter().enumerate() {
        for c in n["children"].as_array().into_iter().flatten() {
            if let Some(ci) = c.as_u64() { parent[ci as usize] = Some(ni); }
        }
    }
    let world_shift = |mut ni: usize| -> [f64; 3] {
        let mut s = [0.0; 3];
        loop {
            if let Some(tr) = nodes[ni]["translation"].as_array() {
                for k in 0..3 { s[k] += tr[k].as_f64().unwrap_or(0.0); }
            }
            match parent[ni] { Some(p) => ni = p, None => break }
        }
        s
    };
    let read_mat = |mi: Option<u64>| -> Material {
        let Some(m) = mi.and_then(|i| j["materials"].get(i as usize)) else { return FITTING };
        let name = leak_name(m["name"].as_str().unwrap_or("M_Unknown"));
        let pbr = &m["pbrMetallicRoughness"];
        let c = pbr["baseColorFactor"].as_array().map(|a| [0, 1, 2].map(|k| a[k].as_f64().unwrap_or(1.0))).unwrap_or([1.0, 1.0, 1.0]);
        let metal = pbr["metallicFactor"].as_f64().unwrap_or(0.0);
        let rough = pbr["roughnessFactor"].as_f64().unwrap_or(0.5);
        let of = m["extras"]["finish"]["made_of"].as_str().map(leak_name).unwrap_or("");
        Material::new(name, c, metal, rough).of(of)
    };
    let meshes = j["meshes"].as_array().ok_or("no meshes")?;
    let mut mesh_shift: HashMap<usize, [f64; 3]> = HashMap::new();
    for (ni, n) in nodes.iter().enumerate() {
        if let Some(mi) = n["mesh"].as_u64() { mesh_shift.entry(mi as usize).or_insert_with(|| world_shift(ni)); }
    }
    let mut parts = vec![];
    for (mi, m) in meshes.iter().enumerate() {
        let mname = m["name"].as_str().unwrap_or("");
        if mname.ends_with("-colonly") { continue; }
        let sh = mesh_shift.get(&mi).copied().unwrap_or([0.0; 3]);
        let prims = m["primitives"].as_array().cloned().unwrap_or_default();
        for (pi, p) in prims.iter().enumerate() {
            let (Some(ap), Some(ai)) = (p["attributes"].get("POSITION"), p.get("indices")) else { continue };
            let (pos, ix) = (data(ap), data(ai));
            let uv = p["attributes"].get("TEXCOORD_0").map(&data);
            let f = |x: u32| f32::from_bits(x) as f64;
            let mat = read_mat(p["material"].as_u64());
            let total_tris = ix.len() / 3;
            let slices: Vec<usize> = p["extras"]["part_tris"].as_array()
                .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect())
                .filter(|v: &Vec<usize>| v.iter().sum::<usize>() == total_tris)
                .unwrap_or_else(|| vec![total_tris]);
            let mut off = 0usize;
            for (si, &ntris) in slices.iter().enumerate() {
                let mut at: HashMap<[u64; 3], u32> = HashMap::new();
                let mut v: Vec<V3> = vec![];
                let mut t: Vec<[u32; 3]> = Vec::with_capacity(ntris);
                let mut uvs: Vec<[[f64; 2]; 3]> = Vec::with_capacity(ntris);
                for tri_i in off..off + ntris {
                    let c = &ix[tri_i * 3..tri_i * 3 + 3];
                    let mut tri = [0u32; 3];
                    let mut tuv = [[0.0f64; 2]; 3];
                    for k in 0..3 {
                        let vi = c[k] as usize;
                        let po = vi * 3;
                        let pt = [(f(pos[po]) + sh[0]) * 1000.0, -(f(pos[po + 2]) + sh[2]) * 1000.0, (f(pos[po + 1]) + sh[1]) * 1000.0];
                        let key = pt.map(|x| (x * 1e4).round() as i64 as u64);
                        tri[k] = *at.entry(key).or_insert_with(|| { v.push(pt); v.len() as u32 - 1 });
                        tuv[k] = match &uv { Some(u) => [f(u[vi * 2]), f(u[vi * 2 + 1])], None => [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]][k] };
                    }
                    t.push(tri);
                    uvs.push(tuv);
                }
                off += ntris;
                let pname = if prims.len() == 1 && slices.len() == 1 { mname.to_string() } else { format!("{mname}_p{pi}_{si}") };
                parts.push(Part { name: pname, material: mat, v, t, uv: uvs });
            }
        }
    }
    Ok(Glb { parts, recipe: j["asset"]["extras"]["recipe"].clone() })
}

pub fn report(parts: &[Part]) -> Value {
    let r1 = |x: f64| (x * 100.0).round() / 100.0;
    let (lo, hi) = bounds(parts);
    let (mut open, mut walls, mut sharp, mut sharp_mm, mut sharpest) = (0, vec![], 0, 0.0, 0.0f64);
    for p in parts {
        if p.faults().iter().any(|f| f.contains("not closed")) { open += 1; }
        let normal: Vec<V3> = p.t.iter().map(|t| { let [a, b, c] = t.map(|i| p.v[i as usize]); unit(cross(sub(b, a), sub(c, a))) }).collect();
        let mut edge: HashMap<(u32, u32), usize> = HashMap::new();
        for (i, t) in p.t.iter().enumerate() { for k in 0..3 { edge.insert((t[k], t[(k + 1) % 3]), i); } }
        for (&(a, b), &i) in &edge {
            let Some(&j) = edge.get(&(b, a)) else { continue };
            if a > b { continue; }
            let (n, m) = (normal[i], normal[j]);
            let deg = dot(n, m).clamp(-1.0, 1.0).acos().to_degrees();
            // only edges that stick out catch the light or a hand
            if deg >= 60.0 && dot(cross(n, m), sub(p.v[b as usize], p.v[a as usize])) > 0.0 { sharp += 1; sharp_mm += len(sub(p.v[b as usize], p.v[a as usize])); sharpest = sharpest.max(deg); }
        }
        // thinnest wall: from the middle of a sample of triangles straight inwards to the far side
        let step = (p.t.len() / 1500).max(1);
        let tris: Vec<[V3; 3]> = p.t.iter().map(|t| t.map(|i| p.v[i as usize])).collect();
        for i in (0..tris.len()).step_by(step) {
            let [a, b, c] = tris[i];
            if len(cross(sub(b, a), sub(c, a))) < 2.0 { continue; }
            let d = mul(normal[i], -1.0);
            let o = add(mul(add(a, add(b, c)), 1.0 / 3.0), mul(d, 0.01));
            let near = tris.iter().enumerate().filter(|(j, _)| dot(normal[*j], d) > 0.7).filter_map(|(_, t)| shape::touch::hit(o, d, *t)).filter(|&h| h > 0.0).fold(f64::MAX, f64::min);
            if near < f64::MAX { walls.push(near + 0.01); }
        }
    }
    walls.sort_by(f64::total_cmp);
    json!({"ok": true, "triangles": parts.iter().map(|p| p.t.len()).sum::<usize>(), "parts": parts.len(), "size_mm": [r1(hi[0] - lo[0]), r1(hi[1] - lo[1]), r1(hi[2] - lo[2])], "open_parts": open,
        "thinnest_wall_mm": walls.first().map(|x| r1(*x)), "wall_p05_mm": walls.get(walls.len() / 20).map(|x| r1(*x)),
        "sharp_edges": {"count": sharp, "length_mm": sharp_mm.round(), "sharpest_deg": sharpest.round()}})
}

/// Points spread over a surface by area, with their UVs.
fn samples(parts: &[Part], n: usize) -> Vec<(V3, [f64; 2])> {
    let area = |p: &Part, t: &[u32; 3]| { let [a, b, c] = t.map(|i| p.v[i as usize]); len(cross(sub(b, a), sub(c, a))) / 2.0 };
    let total: f64 = parts.iter().map(|p| p.t.iter().map(|t| area(p, t)).sum::<f64>()).sum();
    let (mut out, mut acc, step) = (vec![], 0.0, total / n as f64);
    let mut next = step * 0.5;
    let mut k = 0u32;
    for p in parts { for (t, u) in p.t.iter().zip(&p.uv) {
        acc += area(p, t);
        while next < acc {
            k += 1;
            let (mut a, mut b) = ((k as f64 * 0.7548776662).fract(), (k as f64 * 0.5698402909).fract());
            if a + b > 1.0 { a = 1.0 - a; b = 1.0 - b; }
            let q = t.map(|i| p.v[i as usize]);
            let mix = |x: f64, y: f64, z: f64| x + (y - x) * a + (z - x) * b;
            out.push(([0, 1, 2].map(|m| mix(q[0][m], q[1][m], q[2][m])), [0, 1].map(|m| mix(u[0][m], u[1][m], u[2][m]))));
            next += step;
        }
    } }
    out
}

/// Both ways between two surfaces: the worst and the 99th percentile distance, and how far the texture has slid.
pub fn against(a: &[Part], b: &[Part]) -> Value {
    let one = |from: &[Part], to: &[Part]| -> (Vec<f64>, Vec<f64>, (f64, V3)) {
        let tris: Vec<([V3; 3], [[f64; 2]; 3], V3, V3)> = to.iter().flat_map(|p| p.t.iter().zip(&p.uv).map(move |(t, u)| {
            let q = t.map(|i| p.v[i as usize]);
            (q, *u, [0, 1, 2].map(|k| q[0][k].min(q[1][k]).min(q[2][k])), [0, 1, 2].map(|k| q[0][k].max(q[1][k]).max(q[2][k])))
        })).collect();
        let (mut d, mut slide) = (vec![], vec![]);
        let mut worst = (0.0, [0.0; 3]);
        for (q, uv) in samples(from, 3000) {
            let (mut best, mut at, mut tri) = (f64::MAX, q, 0);
            for (i, (t, _, lo, hi)) in tris.iter().enumerate() {
                let gap: f64 = (0..3).map(|k| (lo[k] - q[k]).max(q[k] - hi[k]).max(0.0).powi(2)).sum();
                if gap >= best * best { continue; }
                let c = shape::touch::on_tri(q, *t);
                let x = len(sub(c, q));
                if x < best { best = x; at = c; tri = i; }
            }
            d.push(best);
            if best > worst.0 { worst = (best, q); }
            let (t, u, ..) = &tris[tri];
            let (e, f, w) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(at, t[0]));
            let z = cross(e, f); let zz = dot(z, z);
            if zz < 1e-12 { continue; }
            let (s, r) = (dot(cross(w, f), z) / zz, dot(cross(e, w), z) / zz);
            let v = [0, 1].map(|m| u[0][m] + s * (u[1][m] - u[0][m]) + r * (u[2][m] - u[0][m]));
            slide.push((v[0] - uv[0]).hypot(v[1] - uv[1]) * UV_TILE_MM);
        }
        (d, slide, worst)
    };
    let (mut d, mut s, w1) = one(a, b);
    let (d2, s2, w2) = one(b, a);
    let worst = if w1.0 > w2.0 { w1.1 } else { w2.1 };
    d.extend(d2); s.extend(s2);
    d.sort_by(f64::total_cmp); s.sort_by(f64::total_cmp);
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    let at = |v: &[f64], q: f64| r(v[((v.len() - 1) as f64 * q) as usize]);
    json!({"distance_mm": {"p50": at(&d, 0.5), "p99": at(&d, 0.99), "max": at(&d, 1.0), "max_at": worst.map(f64::round)}, "uv_slide_mm": {"p50": at(&s, 0.5), "p90": at(&s, 0.9), "p99": at(&s, 0.99)}})
}
