//! measure: what a .glb weighs and how it is built (triangles, size, closed, thinnest wall, sharpest edges), and with
//! --against how far it strays from a finer copy: in shape (mm) and in texture layout (mm on the surface).
use serde_json::{json, Value};
use shape::*;
use std::collections::HashMap;

pub struct Glb { pub parts: Vec<Part>, pub recipe: Value, pub extras: shape::render::SceneExtras }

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
    let read_u32 = |a: &Value| -> Vec<u32> {
        let a = &j["accessors"][a.as_u64().unwrap() as usize];
        let v = &j["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
        let comp = a["componentType"].as_u64().unwrap_or(5125);
        let elem = match a["type"].as_str().unwrap_or("SCALAR") { "VEC3" => 3, "VEC2" => 2, "VEC4" => 4, _ => 1 };
        let count = a["count"].as_u64().unwrap() as usize;
        let base = v["byteOffset"].as_u64().unwrap_or(0) as usize + a["byteOffset"].as_u64().unwrap_or(0) as usize;
        let csize = match comp { 5121 => 1usize, 5123 => 2usize, _ => 4usize };
        let stride = v["byteStride"].as_u64().map(|s| s as usize).filter(|&s| s > 0).unwrap_or(elem * csize);
        let mut out = Vec::with_capacity(count * elem);
        for i in 0..count {
            let row = base + i * stride;
            for k in 0..elem {
                let p = row + k * csize;
                out.push(match comp {
                    5121 => bin[p] as u32,
                    5123 => u16::from_le_bytes(bin[p..p + 2].try_into().unwrap()) as u32,
                    _ => u32::from_le_bytes(bin[p..p + 4].try_into().unwrap()),
                });
            }
        }
        out
    };
    let read_f64 = |a: &Value| -> Vec<f64> {
        let a = &j["accessors"][a.as_u64().unwrap() as usize];
        let v = &j["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
        let elem = match a["type"].as_str().unwrap_or("SCALAR") { "VEC3" => 3, "VEC2" => 2, "VEC4" => 4, _ => 1 };
        let count = a["count"].as_u64().unwrap() as usize;
        let base = v["byteOffset"].as_u64().unwrap_or(0) as usize + a["byteOffset"].as_u64().unwrap_or(0) as usize;
        let stride = v["byteStride"].as_u64().map(|s| s as usize).filter(|&s| s > 0).unwrap_or(elem * 4);
        let mut out = Vec::with_capacity(count * elem);
        for i in 0..count {
            let row = base + i * stride;
            for k in 0..elem {
                let p = row + k * 4;
                out.push(f32::from_le_bytes(bin[p..p + 4].try_into().unwrap()) as f64);
            }
        }
        out
    };
    type Mat4 = [[f64; 4]; 4];
    let ident: Mat4 = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mul_m4 = |a: Mat4, b: Mat4| -> Mat4 {
        let mut c = [[0.0; 4]; 4];
        for r in 0..4 {
            for col in 0..4 {
                c[r][col] = (0..4).map(|k| a[r][k] * b[k][col]).sum();
            }
        }
        c
    };
    let node_mat = |n: &Value| -> Mat4 {
        if let Some(m) = n["matrix"].as_array().filter(|a| a.len() == 16) {
            // glTF matrices are column-major.
            let mut out = [[0.0; 4]; 4];
            for col in 0..4 {
                for r in 0..4 {
                    out[r][col] = m[col * 4 + r].as_f64().unwrap_or(0.0);
                }
            }
            return out;
        }
        let t = n["translation"].as_array()
            .map(|a| [0, 1, 2].map(|k| a.get(k).and_then(Value::as_f64).unwrap_or(0.0)))
            .unwrap_or([0.0, 0.0, 0.0]);
        let s = n["scale"].as_array()
            .map(|a| [0, 1, 2].map(|k| a.get(k).and_then(Value::as_f64).unwrap_or(1.0)))
            .unwrap_or([1.0, 1.0, 1.0]);
        let [qx, qy, qz, qw] = n["rotation"].as_array()
            .map(|a| [0, 1, 2, 3].map(|k| a.get(k).and_then(Value::as_f64).unwrap_or(if k == 3 { 1.0 } else { 0.0 })))
            .unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let (xx, yy, zz) = (qx * qx, qy * qy, qz * qz);
        let (xy, xz, yz) = (qx * qy, qx * qz, qy * qz);
        let (wx, wy, wz) = (qw * qx, qw * qy, qw * qz);
        [
            [(1.0 - 2.0 * (yy + zz)) * s[0], 2.0 * (xy - wz) * s[1], 2.0 * (xz + wy) * s[2], t[0]],
            [2.0 * (xy + wz) * s[0], (1.0 - 2.0 * (xx + zz)) * s[1], 2.0 * (yz - wx) * s[2], t[1]],
            [2.0 * (xz - wy) * s[0], 2.0 * (yz + wx) * s[1], (1.0 - 2.0 * (xx + yy)) * s[2], t[2]],
            [0.0, 0.0, 0.0, 1.0],
        ]
    };
    let nodes = j["nodes"].as_array().cloned().unwrap_or_default();
    let mut parent: Vec<Option<usize>> = vec![None; nodes.len()];
    for (ni, n) in nodes.iter().enumerate() {
        for c in n["children"].as_array().into_iter().flatten() {
            if let Some(ci) = c.as_u64() { parent[ci as usize] = Some(ni); }
        }
    }
    let world_mat = |mut ni: usize| -> Mat4 {
        let mut chain = vec![];
        loop {
            chain.push(node_mat(&nodes[ni]));
            match parent[ni] { Some(p) => ni = p, None => break }
        }
        let mut m = ident;
        for local in chain.into_iter().rev() {
            m = mul_m4(m, local);
        }
        m
    };
    let apply_m4 = |m: Mat4, p: [f64; 3]| -> [f64; 3] {
        [
            m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
            m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
            m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
        ]
    };
    let read_mat = |mi: Option<u64>| -> Material {
        let Some(m) = mi.and_then(|i| j["materials"].get(i as usize)) else { return FITTING };
        let name = leak_name(m["name"].as_str().unwrap_or("M_Unknown"));
        let pbr = &m["pbrMetallicRoughness"];
        let c = pbr["baseColorFactor"].as_array().map(|a| [0, 1, 2].map(|k| a[k].as_f64().unwrap_or(1.0))).unwrap_or([1.0, 1.0, 1.0]);
        let metal = pbr["metallicFactor"].as_f64().unwrap_or(0.0);
        let rough = pbr["roughnessFactor"].as_f64().unwrap_or(0.5);
        let of = m["extras"]["finish"]["made_of"].as_str().map(leak_name).unwrap_or("");
        let mut mat = Material::new(name, c, metal, rough).of(of);
        if let Some(em) = m["emissiveFactor"].as_array() {
            let e = [0, 1, 2].map(|k| em.get(k).and_then(Value::as_f64).unwrap_or(0.0));
            if e[0] > 0.0 || e[1] > 0.0 || e[2] > 0.0 {
                let st = m["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"].as_f64().unwrap_or(1.0);
                mat = mat.lit(e, st);
            }
        }
        mat
    };
    let mut img_cache_macro: HashMap<usize, Option<shape::render::RgbaImage>> = HashMap::new();
    let mut img_cache_micro: HashMap<usize, Option<shape::render::RgbaImage>> = HashMap::new();
    let mut decode_tex_img = |tex_obj: &Value, max_dim: u32, micro: bool| -> Option<shape::render::RgbaImage> {
        let ti = tex_obj["index"].as_u64()? as usize;
        let tex = j["textures"].get(ti)?;
        let si = tex["source"].as_u64()? as usize;
        let cache = if micro { &mut img_cache_micro } else { &mut img_cache_macro };
        if let Some(hit) = cache.get(&si) {
            return hit.clone();
        }
        let im = j["images"].get(si)?;
        let decoded = if let Some(bvi) = im["bufferView"].as_u64() {
            let bv = j["bufferViews"].get(bvi as usize)?;
            let off = bv["byteOffset"].as_u64().unwrap_or(0) as usize;
            let len = bv["byteLength"].as_u64().unwrap_or(0) as usize;
            if off + len <= bin.len() {
                shape::render::RgbaImage::decode_png_max(&bin[off..off + len], max_dim).ok()
            } else {
                None
            }
        } else {
            None
        };
        cache.insert(si, decoded.clone());
        decoded
    };
    let mut mat_extras: HashMap<String, shape::render::MaterialTextures> = HashMap::new();
    if let Some(mats) = j["materials"].as_array() {
        for m in mats {
            let name = m["name"].as_str().unwrap_or("M_Unknown").to_string();
            let pbr = &m["pbrMetallicRoughness"];
            let mut mt = shape::render::MaterialTextures::default();
            if let Some(t) = pbr.get("baseColorTexture").filter(|v| v.is_object()) {
                mt.base_color = decode_tex_img(t, 1024, false);
            }
            if let Some(t) = pbr.get("metallicRoughnessTexture").filter(|v| v.is_object()) {
                mt.metal_rough = decode_tex_img(t, 1024, false);
            }
            if let Some(t) = m.get("normalTexture").filter(|v| v.is_object()) {
                mt.normal = decode_tex_img(t, 1024, false);
                mt.normal_scale = t["scale"].as_f64().unwrap_or(1.0);
            }
            if let Some(md) = m["extras"].get("micro_detail").filter(|v| v.is_object()) {
                if let Some(nt) = md.get("normalTexture").filter(|v| v.is_object()) {
                    mt.micro_normal = decode_tex_img(nt, 512, true);
                    mt.micro_strength = md["strength"].as_f64()
                        .or_else(|| nt["scale"].as_f64())
                        .unwrap_or(0.5);
                    if let Some(sc) = nt["extensions"]["KHR_texture_transform"]["scale"].as_array() {
                        if let Some(r) = sc.first().and_then(Value::as_f64) {
                            mt.micro_repeat = r;
                        }
                    }
                }
                if let Some(rt) = md.get("roughnessTexture").filter(|v| v.is_object()) {
                    mt.micro_rough = decode_tex_img(rt, 512, true);
                }
                if let Some(r) = md["repeat"].as_f64() {
                    mt.micro_repeat = r;
                }
                if let Some(rd) = md["rough_delta"].as_f64() {
                    mt.micro_rough_delta = rd;
                }
            }
            mt.is_textile = m["extras"]["finish"]["class"].as_str() == Some("textile");
            if mt.base_color.is_some()
                || mt.metal_rough.is_some()
                || mt.normal.is_some()
                || mt.micro_normal.is_some()
                || mt.micro_rough.is_some()
            {
                mat_extras.insert(name, mt);
            }
        }
    }
    let meshes = j["meshes"].as_array().ok_or("no meshes")?;
    let mut mesh_xf: HashMap<usize, Mat4> = HashMap::new();
    for (ni, n) in nodes.iter().enumerate() {
        if let Some(mi) = n["mesh"].as_u64() { mesh_xf.entry(mi as usize).or_insert_with(|| world_mat(ni)); }
    }
    let mut parts = vec![];
    let mut uv1_parts: Vec<Option<Vec<[[f64; 2]; 3]>>> = vec![];
    for (mi, m) in meshes.iter().enumerate() {
        let mname = m["name"].as_str().unwrap_or("");
        if mname.ends_with("-colonly") { continue; }
        let xf = mesh_xf.get(&mi).copied().unwrap_or(ident);
        let prims = m["primitives"].as_array().cloned().unwrap_or_default();
        for (pi, p) in prims.iter().enumerate() {
            let (Some(ap), Some(ai)) = (p["attributes"].get("POSITION"), p.get("indices")) else { continue };
            let (pos, ix) = (read_f64(ap), read_u32(ai));
            let uv = p["attributes"].get("TEXCOORD_0").map(&read_f64);
            let uv1 = p["attributes"].get("TEXCOORD_1").map(&read_f64);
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
                let mut uvs1: Option<Vec<[[f64; 2]; 3]>> = uv1.as_ref().map(|_| Vec::with_capacity(ntris));
                for tri_i in off..off + ntris {
                    let c = &ix[tri_i * 3..tri_i * 3 + 3];
                    let mut tri = [0u32; 3];
                    let mut tuv = [[0.0f64; 2]; 3];
                    let mut tuv1 = [[0.0f64; 2]; 3];
                    for k in 0..3 {
                        let vi = c[k] as usize;
                        let po = vi * 3;
                        let wp = apply_m4(xf, [pos[po], pos[po + 1], pos[po + 2]]);
                        let pt = [wp[0] * 1000.0, -wp[2] * 1000.0, wp[1] * 1000.0];
                        let key = pt.map(|x| (x * 1e4).round() as i64 as u64);
                        tri[k] = *at.entry(key).or_insert_with(|| { v.push(pt); v.len() as u32 - 1 });
                        tuv[k] = match &uv { Some(u) => [u[vi * 2], u[vi * 2 + 1]], None => [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]][k] };
                        if let Some(ref u1) = uv1 {
                            tuv1[k] = [u1[vi * 2], u1[vi * 2 + 1]];
                        }
                    }
                    t.push(tri);
                    uvs.push(tuv);
                    if let Some(ref mut list1) = uvs1 {
                        list1.push(tuv1);
                    }
                }
                off += ntris;
                let pname = if prims.len() == 1 && slices.len() == 1 { mname.to_string() } else { format!("{mname}_p{pi}_{si}") };
                parts.push(Part { name: pname, material: mat, v, t, uv: uvs });
                uv1_parts.push(uvs1);
            }
        }
    }
    Ok(Glb {
        parts,
        recipe: j["asset"]["extras"]["recipe"].clone(),
        extras: shape::render::SceneExtras { materials: mat_extras, uv1: uv1_parts },
    })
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
        // thinnest wall: from the middle of a sample of triangles straight inwards to the far side (BVH accelerated)
        let bvh = shape::bvh::MeshBvh::from_part(p);
        let step = (p.t.len() / 1500).max(1);
        for i in (0..p.t.len()).step_by(step) {
            let [a, b, c] = p.t[i].map(|k| p.v[k as usize]);
            if len(cross(sub(b, a), sub(c, a))) < 2.0 { continue; }
            let d = mul(normal[i], -1.0);
            let o = add(mul(add(a, add(b, c)), 1.0 / 3.0), mul(d, 0.01));
            if let Some(rh) = bvh.raycast_first(o, d, 0.0, f64::MAX) {
                if dot(rh.normal, d) > 0.7 {
                    walls.push(rh.t + 0.01);
                }
            }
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
        let bvh = shape::bvh::MeshBvh::from_parts(to);
        let (mut d, mut slide) = (vec![], vec![]);
        let mut worst = (0.0, [0.0; 3]);
        for (q, uv) in samples(from, 3000) {
            let Some(ch) = bvh.closest_point(q, f64::MAX) else { continue };
            d.push(ch.dist);
            if ch.dist > worst.0 { worst = (ch.dist, q); }
            let p_hit = &to[ch.part_idx];
            let t = p_hit.t[ch.tri_idx].map(|i| p_hit.v[i as usize]);
            let u = &p_hit.uv[ch.tri_idx];
            let (e, f, w) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(ch.point, t[0]));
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
