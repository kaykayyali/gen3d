//! Wave E pure-Rust manifold organic and fabric geometry kernels:
//! - `K6` `faceted_solid`: convex half-space plane-clipped solid (optional flat embeddable bottom)
//! - `K7` `tapered_tube` / `branch_skeleton`: variable-radius swept tubes for trunks, roots, limbs
//! - `K8` `drape_sheet` / `drape_canopy`: thickened catenary/pinned cloth shells with closed perimeter walls
use crate::{add, cross, dot, frames, len, mul, side, sub, unit, Frame, Material, Part, Site, V3, Xf};
use std::collections::{HashMap, HashSet};
use std::f64::consts::TAU;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn poly_dist(a: V3, b: V3) -> f64 {
    len(sub(b, a))
}

/// Remove consecutive near-duplicate vertices in a closed polygon ring.
fn clean_face(raw: &[V3], eps: f64) -> Vec<V3> {
    let mut out: Vec<V3> = Vec::with_capacity(raw.len());
    for &p in raw {
        if out.last().is_none_or(|&q| poly_dist(p, q) > eps) {
            out.push(p);
        }
    }
    while out.len() > 1 && poly_dist(out[0], *out.last().unwrap()) <= eps {
        out.pop();
    }
    out
}

/// Clip a closed convex polyhedron (list of CCW outward faces) against `dot(n, v) <= d`.
/// Uses canonical endpoint ordering when interpolating edge intersections so shared edges stay bit-identical.
/// Returns `None` if the plane would slice off everything or introduce a sliver edge below `min_edge`.
fn clip_polyhedron(faces: &[Vec<V3>], n: V3, d: f64, flat_bottom: bool, min_edge: f64) -> Option<Vec<Vec<V3>>> {
    const PLANE_EPS: f64 = 0.05;
    let mut max_sd = f64::NEG_INFINITY;
    let mut min_sd = f64::INFINITY;
    for f in faces {
        for &v in f {
            let sd = dot(n, v) - d;
            if sd > max_sd { max_sd = sd; }
            if sd < min_sd { min_sd = sd; }
        }
    }
    // Plane grazes nothing significant or would discard the whole solid.
    if max_sd <= 1.0 || min_sd >= -1.0 {
        return None;
    }

    let edge_hit = |a: V3, b: V3, sda: f64, sdb: f64| -> V3 {
        let (p0, p1, s0, s1) = if a[0] < b[0]
            || (a[0] == b[0] && (a[1] < b[1] || (a[1] == b[1] && a[2] < b[2])))
        {
            (a, b, sda, sdb)
        } else {
            (b, a, sdb, sda)
        };
        let t = (-s0 / (s1 - s0)).clamp(0.0, 1.0);
        let mut p = add(p0, mul(sub(p1, p0), t));
        if flat_bottom && p[2].abs() < 1e-3 {
            p[2] = 0.0;
        }
        p
    };

    let mut next_faces: Vec<Vec<V3>> = Vec::with_capacity(faces.len() + 1);
    let mut cap_pts: Vec<V3> = Vec::new();
    let push_cap = |cap: &mut Vec<V3>, pt: V3| {
        if cap.iter().all(|&q| poly_dist(q, pt) > PLANE_EPS) {
            cap.push(pt);
        }
    };

    for f in faces {
        let m = f.len();
        let sds: Vec<f64> = f.iter().map(|&v| {
            let sd = dot(n, v) - d;
            if sd.abs() <= PLANE_EPS { 0.0 } else { sd }
        }).collect();
        if sds.iter().all(|&s| s <= 0.0) {
            for (&v, &sd) in f.iter().zip(&sds) {
                if sd == 0.0 { push_cap(&mut cap_pts, v); }
            }
            next_faces.push(f.clone());
            continue;
        }
        if sds.iter().all(|&s| s >= 0.0) {
            for (&v, &sd) in f.iter().zip(&sds) {
                if sd == 0.0 { push_cap(&mut cap_pts, v); }
            }
            continue;
        }

        let mut out: Vec<V3> = Vec::with_capacity(m + 1);
        for i in 0..m {
            let j = (i + 1) % m;
            let (a, b) = (f[i], f[j]);
            let (sda, sdb) = (sds[i], sds[j]);
            if sda <= 0.0 {
                out.push(a);
                if sda == 0.0 { push_cap(&mut cap_pts, a); }
                if sdb > 0.0 {
                    let h = edge_hit(a, b, sda, sdb);
                    out.push(h);
                    push_cap(&mut cap_pts, h);
                }
            } else if sdb < 0.0 {
                let h = edge_hit(a, b, sda, sdb);
                out.push(h);
                push_cap(&mut cap_pts, h);
            }
        }
        let cleaned = clean_face(&out, PLANE_EPS);
        if cleaned.len() >= 3 {
            next_faces.push(cleaned);
        }
    }

    if cap_pts.len() >= 3 {
        let mut c = [0.0; 3];
        for &p in &cap_pts { c = add(c, p); }
        c = mul(c, 1.0 / cap_pts.len() as f64);
        let u = side(n);
        let w = cross(n, u);
        cap_pts.sort_by(|&a, &b| {
            let aa = dot(sub(a, c), w).atan2(dot(sub(a, c), u));
            let bb = dot(sub(b, c), w).atan2(dot(sub(b, c), u));
            aa.total_cmp(&bb)
        });
        let cap = clean_face(&cap_pts, PLANE_EPS);
        if cap.len() >= 3 {
            next_faces.push(cap);
        }
    }

    if next_faces.len() < 4 {
        return None;
    }
    // Guard against microscopic sliver edges that would fail zero-area/UV checks.
    for f in &next_faces {
        for i in 0..f.len() {
            if poly_dist(f[i], f[(i + 1) % f.len()]) < min_edge {
                return None;
            }
        }
    }
    Some(next_faces)
}

fn faces_to_part(name: &str, material: Material, faces: &[Vec<V3>]) -> Result<Part, String> {
    let mut verts: Vec<V3> = Vec::new();
    let find_or_push = |verts: &mut Vec<V3>, p: V3| -> u32 {
        for (i, &q) in verts.iter().enumerate() {
            if poly_dist(p, q) <= 0.05 {
                return i as u32;
            }
        }
        let idx = verts.len() as u32;
        verts.push(p);
        idx
    };
    let mut tris: Vec<[u32; 3]> = Vec::new();
    for f in faces {
        let mut idx: Vec<u32> = Vec::with_capacity(f.len());
        for &p in f {
            let id = find_or_push(&mut verts, p);
            if idx.last().is_none_or(|&prev| prev != id) {
                idx.push(id);
            }
        }
        if idx.len() > 1 && idx[0] == *idx.last().unwrap() {
            idx.pop();
        }
        if idx.len() < 3 {
            continue;
        }
        let a = idx[0];
        for i in 1..idx.len() - 1 {
            let (b, c) = (idx[i], idx[i + 1]);
            if a == b || b == c || c == a {
                continue;
            }
            tris.push([a, b, c]);
        }
    }
    if tris.len() < 4 {
        return Err(format!("faceted_solid {name}: degenerate result ({} tris)", tris.len()));
    }
    Ok(Part::from_tris(name, material, verts, tris).outward())
}

/// K6: convex half-space plane-clipped manifold solid (boulders, cliffs, foliage lobes, sacks).
/// `radius_xyz` gives approximate semi-axes `[rx, ry, rz]`; when `flat_bottom` is true, the base
/// rests flat at `Z = 0` with total height roughly `1.4..1.85 * rz`.
pub fn faceted_solid(name: &str, material: Material, radius_xyz: V3, planes: usize, seed: u64, flat_bottom: bool) -> Result<Part, String> {
    let [rx, ry, rz] = radius_xyz;
    if rx < 1.0 || ry < 1.0 || rz < 1.0 {
        return Err(format!("faceted_solid {name}: radius_xyz must all be >= 1 mm, got {radius_xyz:?}"));
    }
    let n_planes = planes.clamp(6, 64);
    let min_dim = rx.min(ry).min(rz);
    let min_edge = (min_dim * 0.012).clamp(0.5, 4.0);

    let (z0, z1, center) = if flat_bottom {
        (0.0, rz * 1.85, [0.0, 0.0, rz * 0.62])
    } else {
        (-rz * 1.2, rz * 1.2, [0.0, 0.0, 0.0])
    };
    let (x0, x1, y0, y1) = (-rx * 1.2, rx * 1.2, -ry * 1.2, ry * 1.2);
    let v = [
        [x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0],
        [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1],
    ];
    let mut faces: Vec<Vec<V3>> = vec![
        vec![v[0], v[3], v[2], v[1]], // -Z
        vec![v[4], v[5], v[6], v[7]], // +Z
        vec![v[0], v[1], v[5], v[4]], // -Y
        vec![v[2], v[3], v[7], v[6]], // +Y
        vec![v[3], v[0], v[4], v[7]], // -X
        vec![v[1], v[2], v[6], v[5]], // +X
    ];

    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(17));
    let golden = std::f64::consts::PI * (3.0 - 5.0f64.sqrt());
    for i in 0..n_planes {
        let t = (i as f64 + 0.5) / n_planes as f64;
        let z = 1.0 - 2.0 * t + (rng.next() - 0.5) * 0.28;
        let z = z.clamp(-0.98, 0.98);
        let r_xy = (1.0 - z * z).max(0.0).sqrt();
        let phi = golden * i as f64 + (rng.next() - 0.5) * 0.55;
        let n = unit([r_xy * phi.cos(), r_xy * phi.sin(), z]);
        if flat_bottom && n[2] < -0.45 {
            continue;
        }
        let r_dir = ((n[0] * rx).powi(2) + (n[1] * ry).powi(2) + (n[2] * rz).powi(2)).sqrt();
        let scale = 0.68 + 0.28 * rng.next();
        let d = dot(n, center) + r_dir * scale;
        if let Some(candidate) = clip_polyhedron(&faces, n, d, flat_bottom, min_edge) {
            if let Ok(test) = faces_to_part(name, material, &candidate) {
                if test.faults().is_empty() {
                    faces = candidate;
                }
            }
        }
    }

    let part = faces_to_part(name, material, &faces)?;
    let faults = part.faults();
    if !faults.is_empty() {
        return Err(format!("faceted_solid {name}: {}", faults.join("; ")));
    }
    Ok(part)
}

fn cleavage_families(seed: u64) -> [V3; 3] {
    let mut rng = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03).wrapping_add(97));
    let az0 = rng.next() * TAU;
    let dip0 = (20.0 + 26.0 * rng.next()).to_radians();
    let f0 = unit([dip0.sin() * az0.cos(), dip0.sin() * az0.sin(), dip0.cos()]);
    let az1 = az0 + (48.0 + 64.0 * rng.next()).to_radians();
    let dip1 = (38.0 + 32.0 * rng.next()).to_radians();
    let f1 = unit([dip1.sin() * az1.cos(), dip1.sin() * az1.sin(), dip1.cos()]);
    let az2 = az1 + (55.0 + 75.0 * rng.next()).to_radians();
    let dip2 = (42.0 + 36.0 * rng.next()).to_radians();
    let f2_raw = [dip2.sin() * az2.cos(), dip2.sin() * az2.sin(), dip2.cos()];
    let f2 = unit(add(mul(cross(f0, f1), 0.55), mul(f2_raw, 0.45)));
    [f0, f1, f2]
}

fn faceted_solid_with_families(
    name: &str,
    material: Material,
    radius_xyz: V3,
    planes: usize,
    seed: u64,
    flat_bottom: bool,
    concave_cuts: usize,
    chip_mm: f64,
    families: &[V3; 3],
) -> Result<Part, String> {
    let [rx, ry, rz] = radius_xyz;
    if rx < 1.0 || ry < 1.0 || rz < 1.0 {
        return Err(format!("faceted_solid_ex {name}: radius_xyz must all be >= 1 mm, got {radius_xyz:?}"));
    }
    let n_planes = planes.clamp(10, 64);
    let min_dim = rx.min(ry).min(rz);
    let min_edge = (min_dim * 0.012).clamp(0.5, 4.0);

    let (z0, z1, center) = if flat_bottom {
        (0.0, rz * 1.85, [0.0, 0.0, rz * 0.62])
    } else {
        (-rz * 1.2, rz * 1.2, [0.0, 0.0, 0.0])
    };
    let (x0, x1, y0, y1) = (-rx * 1.2, rx * 1.2, -ry * 1.2, ry * 1.2);
    let v = [
        [x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0],
        [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1],
    ];
    let mut faces: Vec<Vec<V3>> = vec![
        vec![v[0], v[3], v[2], v[1]],
        vec![v[4], v[5], v[6], v[7]],
        vec![v[0], v[1], v[5], v[4]],
        vec![v[2], v[3], v[7], v[6]],
        vec![v[3], v[0], v[4], v[7]],
        vec![v[1], v[2], v[6], v[5]],
    ];

    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(131));
    let golden = std::f64::consts::PI * (3.0 - 5.0f64.sqrt());
    // First break all 8 corners of the starting box with oblique octant planes so silhouettes never stay boxy
    for sx in [-1.0f64, 1.0] {
        for sy in [-1.0f64, 1.0] {
            let sz_list: &[f64] = if flat_bottom { &[0.45f64] } else { &[-0.85, 0.85] };
            for &sz in sz_list {
                let n = unit([
                    sx * (0.65 + 0.35 * rng.next()),
                    sy * (0.65 + 0.35 * rng.next()),
                    sz + (rng.next() - 0.5) * 0.25,
                ]);
                let r_dir = ((n[0] * rx).powi(2) + (n[1] * ry).powi(2) + (n[2] * rz).powi(2)).sqrt();
                let d = dot(n, center) + r_dir * (0.72 + 0.22 * rng.next());
                if let Some(candidate) = clip_polyhedron(&faces, n, d, flat_bottom, min_edge) {
                    if let Ok(test) = faces_to_part(name, material, &candidate) {
                        if test.faults().is_empty() {
                            faces = candidate;
                        }
                    }
                }
            }
        }
    }

    let fam_count = (n_planes * 4) / 9;
    for i in 0..n_planes {
        let n = if i < fam_count {
            let fam = families[i % 3];
            let sgn = if (i / 3) % 2 == 0 { 1.0 } else { -1.0 };
            let j = [(rng.next() - 0.5) * 0.36, (rng.next() - 0.5) * 0.36, (rng.next() - 0.5) * 0.28];
            unit(add(mul(fam, sgn), j))
        } else {
            let t = (i as f64 + 0.5) / n_planes as f64;
            let z = (1.0 - 2.0 * t + (rng.next() - 0.5) * 0.34).clamp(-0.98, 0.98);
            let r_xy = (1.0 - z * z).max(0.0).sqrt();
            let phi = golden * i as f64 + (rng.next() - 0.5) * 0.65;
            unit([r_xy * phi.cos(), r_xy * phi.sin(), z])
        };
        if flat_bottom && n[2] < -0.40 {
            continue;
        }
        let r_dir = ((n[0] * rx).powi(2) + (n[1] * ry).powi(2) + (n[2] * rz).powi(2)).sqrt();
        let scale = if flat_bottom && n[2] > 0.85 {
            0.78 + 0.18 * rng.next() // preserve broad usable upper ledge candidate
        } else {
            0.56 + 0.36 * rng.next()
        };
        let d = dot(n, center) + r_dir * scale;
        if let Some(candidate) = clip_polyhedron(&faces, n, d, flat_bottom, min_edge) {
            if let Ok(test) = faces_to_part(name, material, &candidate) {
                if test.faults().is_empty() {
                    faces = candidate;
                }
            }
        }
    }

    // Dihedral edge chipping (deeper irregular secondary facets along sharp exposed ridges while preserving broad top ledges)
    if chip_mm >= 2.0 {
        let face_n: Vec<V3> = faces.iter().map(|f| {
            if f.len() < 3 { [0.0, 0.0, 1.0] } else { unit(cross(sub(f[1], f[0]), sub(f[2], f[0]))) }
        }).collect();
        let qk = |p: V3| -> [i64; 3] { p.map(|x| (x * 20.0).round() as i64) };
        let mut edge_map: HashMap<([i64; 3], [i64; 3]), usize> = HashMap::new();
        let mut chips: Vec<(V3, f64)> = Vec::new();
        for (fi, f) in faces.iter().enumerate() {
            for k in 0..f.len() {
                let a = f[k];
                let b = f[(k + 1) % f.len()];
                let (ka, kb) = (qk(a), qk(b));
                if let Some(&fj) = edge_map.get(&(kb, ka)) {
                    let mid = mul(add(a, b), 0.5);
                    if flat_bottom && mid[2] < min_dim * 0.14 { continue; }
                    let (na, nb) = (face_n[fi], face_n[fj]);
                    if dot(na, nb) < 0.78 && len(add(na, nb)) > 0.2 {
                        let jitter = [(rng.next() - 0.5) * 0.18, (rng.next() - 0.5) * 0.18, (rng.next() - 0.5) * 0.14];
                        let n_chip = unit(add(unit(add(na, nb)), jitter));
                        let touches_top = flat_bottom && (na[2] > 0.88 || nb[2] > 0.88);
                        let max_frac = if touches_top { 0.075 } else { 0.16 };
                        let cd = (chip_mm * 1.45).clamp(4.0, 32.0).min(max_frac * min_dim) * (0.65 + 0.65 * rng.next());
                        chips.push((n_chip, dot(n_chip, mid) - cd));
                    }
                } else {
                    edge_map.insert((ka, kb), fi);
                }
            }
        }
        for (n_chip, d_chip) in chips.into_iter().take(24) {
            if let Some(candidate) = clip_polyhedron(&faces, n_chip, d_chip, flat_bottom, min_edge) {
                if let Ok(test) = faces_to_part(name, material, &candidate) {
                    if test.faults().is_empty() {
                        faces = candidate;
                    }
                }
            }
        }
    }

    let mut part = faces_to_part(name, material, &faces)?;
    let orig_vol = part.volume();

    // Concave fracture cuts aligned with shared cleavage-plane families
    if concave_cuts > 0 {
        let max_dim = rx.max(ry).max(rz);
        let (_, hi) = part.bounds();
        let body_center = [0.0, 0.0, if flat_bottom { hi[2] * 0.45 } else { 0.0 }];
        for ci in 0..concave_cuts.min(4) {
            let fa = families[ci % 3];
            let fb = families[(ci + 1) % 3];
            let mut dir_out = unit(add(fa, mul(fb, 0.45 * if ci % 2 == 0 { 1.0 } else { -1.0 })));
            if flat_bottom && dir_out[2] < -0.05 {
                dir_out[2] = dir_out[2].abs();
                dir_out = unit(dir_out);
            }
            let ray_o = add(body_center, mul(dir_out, max_dim * 2.5));
            let ray_d = mul(dir_out, -1.0);
            let Some((t_hit, _)) = part.shoot(ray_o, ray_d) else { continue };
            let hp = add(ray_o, mul(ray_d, t_hit));
            let z_w = if len(cross(fa, fb)) > 0.1 { unit(cross(fa, fb)) } else { side(dir_out) };
            let x_proj = sub(ray_d, mul(z_w, dot(ray_d, z_w)));
            let x_w = if len(x_proj) > 0.1 { unit(x_proj) } else { side(z_w) };
            let y_w = unit(cross(z_w, x_w));

            let depth = min_dim * (0.22 + 0.16 * rng.next());
            let w_half = min_dim * (0.26 + 0.16 * rng.next());
            let span = min_dim * 1.1;
            let out_m = min_dim * 0.35;
            let wedge_2d = [[-out_m, -w_half], [-out_m, w_half], [depth, 0.0]];
            let Ok(mut wedge) = crate::poly::extrude_poly(&format!("{name}_cut_{ci}"), material, &wedge_2d, &[], span) else {
                continue;
            };
            let xf = Xf { x: x_w, y: y_w, z: z_w, t: sub(hp, mul(z_w, span * 0.5)) };
            for p in &mut wedge.v { *p = xf.p(*p); }
            if flat_bottom {
                let min_wz = wedge.bounds().0[2];
                let z_floor = rz * 0.10;
                if min_wz < z_floor {
                    let dz = z_floor - min_wz;
                    for p in &mut wedge.v { p[2] += dz; }
                }
            }
            if let Ok(cut_p) = crate::csg::cut(&part, &[wedge]) {
                let base_ok = !flat_bottom || cut_p.bounds().0[2].abs() < 1e-2;
                if base_ok && cut_p.faults().is_empty() && cut_p.volume() > 0.45 * orig_vol && cut_p.volume() < 0.99 * part.volume() {
                    part = cut_p;
                }
            }
        }
    }

    let faults = part.faults();
    if !faults.is_empty() {
        return Err(format!("faceted_solid_ex {name}: {}", faults.join("; ")));
    }
    Ok(part)
}

/// K6b: Fracture-plane boulder with shared cleavage families, anisotropic scaling, concave fracture notches, and edge chipping.
pub fn faceted_solid_ex(
    name: &str,
    material: Material,
    radius_xyz: V3,
    planes: usize,
    seed: u64,
    flat_bottom: bool,
    concave_cuts: usize,
    chip_mm: f64,
) -> Result<Part, String> {
    let families = cleavage_families(seed);
    faceted_solid_with_families(name, material, radius_xyz, planes, seed, flat_bottom, concave_cuts, chip_mm, &families)
}

/// K6c: Cluster of fractured rock units sharing dominant geological cleavage/fracture-plane families.
pub fn fracture_cluster(
    name: &str,
    material: Material,
    size_xyz: V3,
    count: usize,
    seed: u64,
) -> Result<Vec<Part>, String> {
    let [sx, sy, sz] = size_xyz;
    if sx < 20.0 || sy < 20.0 || sz < 20.0 {
        return Err(format!("fracture_cluster {name}: size_xyz must be >= 20 mm, got {size_xyz:?}"));
    }
    let n = count.clamp(1, 12);
    let families = cleavage_families(seed);
    let mut rng = Rng(seed.wrapping_mul(0xBF58_476D_1CE4_E5B9).wrapping_add(7));
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let scale = if i == 0 { 1.0 } else { 0.38 + 0.42 * rng.next() };
        let rx = sx * 0.48 * scale * (0.85 + 0.30 * rng.next());
        let ry = sy * 0.48 * scale * (0.85 + 0.30 * rng.next());
        let rz = sz * 0.56 * scale * (0.80 + 0.35 * rng.next());
        let chip = (rx.min(ry).min(rz) * 0.04).clamp(3.0, 18.0);
        let cuts = if i == 0 { 2 } else { 1 };
        let mut rock = faceted_solid_with_families(
            &format!("{name}_{i}"),
            material,
            [rx, ry, rz],
            14 + (i % 5) * 2,
            seed.wrapping_add(i as u64 * 97 + 1),
            true,
            cuts,
            chip,
            &families,
        )?;
        if i > 0 {
            let ang = TAU * (i as f64) / (n.max(2) as f64) + (rng.next() - 0.5) * 0.4;
            let rad = sx.min(sy) * (0.28 + 0.14 * rng.next());
            let (ox, oy) = (rad * ang.cos(), rad * ang.sin());
            for v in &mut rock.v {
                v[0] += ox;
                v[1] += oy;
            }
        }
        out.push(rock);
    }
    Ok(out)
}

/// K6d: Substrate-ray-grown beveled hexagonal crystal prisms with asymmetric pyramidal terminations and basal mineral collars.
pub fn crystal_cluster(
    name: &str,
    m_crystal: Material,
    m_collar: Material,
    host: &Part,
    count: usize,
    max_len_mm: f64,
    max_radius_mm: f64,
    seed: u64,
) -> Result<Vec<Part>, String> {
    if count == 0 || max_len_mm < 15.0 || max_radius_mm < 3.0 {
        return Err(format!("crystal_cluster {name}: invalid count={count}, max_len={max_len_mm}, max_r={max_radius_mm}"));
    }
    let (h_lo, h_hi) = host.bounds();
    let cx = 0.5 * (h_lo[0] + h_hi[0]);
    let cy = 0.5 * (h_lo[1] + h_hi[1]);
    let cz = h_lo[2] + 0.35 * (h_hi[2] - h_lo[2]);
    let span_xy = (h_hi[0] - h_lo[0]).min(h_hi[1] - h_lo[1]).max(20.0);
    let mut rng = Rng(seed.wrapping_mul(0x94D0_49BB_1331_11EB).wrapping_add(53));
    let golden = std::f64::consts::PI * (3.0 - 5.0f64.sqrt());

    let build_prism = |pname: &str, mat: Material, fr: Frame, r_base: f64, total_len: f64, rng_s: u64| -> Result<Part, String> {
        let mut lr = Rng(rng_s);
        let mut angles = [0.0f64; 12];
        let mut rad_scale = [1.0f64; 12];
        for f in 0..6 {
            let base_a = (f as f64) * std::f64::consts::FRAC_PI_3;
            let bevel_off = 5.5_f64.to_radians();
            angles[f * 2] = base_a + bevel_off;
            angles[f * 2 + 1] = base_a + std::f64::consts::FRAC_PI_3 - bevel_off;
            let s = 0.90 + 0.18 * lr.next();
            rad_scale[f * 2] = s;
            rad_scale[(f * 2 + 11) % 12] = s;
        }
        let taper = 0.72 + 0.22 * lr.next();
        let sh_frac = 0.62 + 0.08 * lr.next();
        let shoulder_z = total_len * sh_frac;
        let apex_off = [r_base * 0.18 * (lr.next() - 0.5), r_base * 0.18 * (lr.next() - 0.5)];
        let r_apex = (0.08 * r_base).max(1.2);
        let phase = lr.next() * TAU;

        let mut p = Part::new(pname, mat);
        // Rings: 0 = base (z=0), 1 = mid shaft, 2 = asymmetric shoulder, 3 = beveled tip ring
        let mut ring_zs = Vec::with_capacity(4);
        for st in 0..4 {
            let mut rz = [0.0f64; 12];
            for k in 0..12 {
                let (rad, z) = match st {
                    0 => (r_base * 1.03 * rad_scale[k], 0.0),
                    1 => (r_base * (0.5 + 0.5 * taper) * rad_scale[k], shoulder_z * 0.52),
                    2 => {
                        let asym = 0.06 * total_len * (angles[k] + phase).sin();
                        let max_sh_z = (total_len - r_base * 1.45).max(total_len * 0.55);
                        (r_base * taper * rad_scale[k], (shoulder_z + asym).min(max_sh_z))
                    }
                    _ => (r_apex * rad_scale[k], total_len - 0.06 * r_base),
                };
                let (ox, oy) = if st == 3 { (apex_off[0], apex_off[1]) } else { (0.0, 0.0) };
                p.v.push(fr.p(ox + rad * angles[k].cos(), oy + rad * angles[k].sin(), z));
                rz[k] = z;
            }
            ring_zs.push(rz);
        }
        let c_bot = p.v.len() as u32;
        p.v.push(fr.p(0.0, 0.0, 0.0));
        let c_top = p.v.len() as u32;
        p.v.push(fr.p(apex_off[0], apex_off[1], total_len));

        let circ = TAU * r_base;
        let u_step = circ / 12.0;
        for st in 0..3 {
            for k in 0..12 {
                let k1 = (k + 1) % 12;
                let q = [(st * 12 + k) as u32, (st * 12 + k1) as u32, ((st + 1) * 12 + k1) as u32, ((st + 1) * 12 + k) as u32];
                p.quad(q, [
                    [u_step * k as f64, ring_zs[st][k]],
                    [u_step * (k + 1) as f64, ring_zs[st][k1]],
                    [u_step * (k + 1) as f64, ring_zs[st + 1][k1]],
                    [u_step * k as f64, ring_zs[st + 1][k]],
                ]);
            }
        }
        for k in 0..12 {
            let k1 = (k + 1) % 12;
            let [p0, p1] = [p.v[k], p.v[k1]];
            p.tri([k1 as u32, k as u32, c_bot], [[p1[0], p1[1]], [p0[0], p0[1]], [0.0, 0.0]]);
            let t_off = 36u32;
            let a0 = angles[k];
            let a1 = angles[k1];
            p.tri(
                [t_off + k as u32, t_off + k1 as u32, c_top],
                [[r_apex * a0.cos(), r_apex * a0.sin()], [r_apex * a1.cos(), r_apex * a1.sin()], [0.0, 0.0]],
            );
        }
        p = p.outward();
        let faults = p.faults();
        if !faults.is_empty() {
            return Err(format!("crystal_cluster {pname}: {}", faults.join("; ")));
        }
        Ok(p)
    };

    let mut out = Vec::with_capacity(count * 3);
    for i in 0..count {
        let mut hit_info: Option<(V3, V3)> = None;
        for attempt in 0..6 {
            let az = golden * (i as f64 + 0.5) + attempt as f64 * 0.45 + (rng.next() - 0.5) * 0.35;
            let rad_f = if i == 0 && attempt == 0 { 0.08 } else { 0.14 + 0.28 * rng.next() };
            let target = [cx + span_xy * rad_f * az.cos(), cy + span_xy * rad_f * az.sin(), cz];
            let ray_o = [target[0] + 60.0 * az.cos(), target[1] + 60.0 * az.sin(), h_hi[2] + 250.0];
            let ray_d = unit(sub(target, ray_o));
            if let Some((t, n)) = host.shoot(ray_o, ray_d) {
                if n[2] >= 0.12 {
                    hit_info = Some((add(ray_o, mul(ray_d, t)), unit(n)));
                    break;
                }
            }
        }
        let (hit_p, hit_n) = hit_info.unwrap_or_else(|| {
            let probe = [cx + span_xy * 0.2 * (i as f64).cos(), cy + span_xy * 0.2 * (i as f64).sin(), h_hi[2] + 20.0];
            let (np, nn) = host.nearest(probe);
            (np, if nn[2] > 0.1 { unit(nn) } else { [0.0, 0.0, 1.0] })
        });

        let jitter = [(rng.next() - 0.5) * 0.42, (rng.next() - 0.5) * 0.42, 0.86 + 0.14 * rng.next()];
        let mut axis = unit(add(mul(hit_n, 0.42), mul(jitter, 0.58)));
        if axis[2] < 0.82 {
            let xy = axis[0].hypot(axis[1]).max(1e-6);
            let max_xy = (1.0f64 - 0.82 * 0.82).sqrt();
            axis = [axis[0] * (max_xy / xy), axis[1] * (max_xy / xy), 0.82];
        }
        let scale_i = if i == 0 { 1.0 } else { 0.55 + 0.40 * rng.next() };
        let r_i = (max_radius_mm * scale_i * (0.82 + 0.30 * rng.next())).max(3.5);
        let len_i = (max_len_mm * scale_i * (0.78 + 0.36 * rng.next())).max(r_i * 2.5);
        let mut embed = (r_i * 0.75).clamp(12.0, 60.0);
        let mut base_pt = sub(hit_p, mul(axis, embed));
        if !host.holds(base_pt) {
            for step in 1..=4 {
                let cand = sub(hit_p, mul(hit_n, embed * (0.5 + 0.4 * step as f64)));
                if host.holds(cand) {
                    base_pt = cand;
                    embed = len(sub(hit_p, cand));
                    break;
                }
            }
        }
        let total_len = len_i + embed;
        let fr = Frame::at(base_pt, axis);
        out.push(build_prism(&format!("{name}_prism_{i}"), m_crystal, fr, r_i, total_len, seed.wrapping_add(i as u64 * 131 + 11))?);

        // Angular, irregularly faceted basal fracture-shard collar embedded into host rock around crystal root
        let n_fac = 5 + (i % 3); // 5..7 asymmetric angular faces (never smooth lathe rings)
        let collar_h = (r_i * 0.95).clamp(14.0, 56.0);
        let collar_base = sub(hit_p, mul(axis, collar_h * 0.80));
        let collar_fr = Frame::at(collar_base, axis);
        let mut c_part = Part::new(&format!("{name}_collar_{i}"), m_collar);
        let mut c_bot_pts = Vec::with_capacity(n_fac);
        let mut c_top_pts = Vec::with_capacity(n_fac);
        for k in 0..n_fac {
            let ang = TAU * (k as f64 / n_fac as f64) + (rng.next() - 0.5) * 0.34;
            let rb = r_i * (1.10 + 0.28 * rng.next());
            let rt = r_i * (0.68 + 0.22 * rng.next());
            let zt = collar_h * (0.55 + 0.72 * rng.next());
            c_bot_pts.push(collar_fr.p(rb * ang.cos(), rb * ang.sin(), 0.0));
            c_top_pts.push(collar_fr.p(rt * ang.cos(), rt * ang.sin(), zt));
        }
        c_part.v.extend_from_slice(&c_bot_pts);
        c_part.v.extend_from_slice(&c_top_pts);
        let cb_idx = c_part.v.len() as u32;
        c_part.v.push(collar_fr.p(0.0, 0.0, 0.0));
        let ct_idx = c_part.v.len() as u32;
        c_part.v.push(collar_fr.p(0.0, 0.0, collar_h * 1.25));

        for k in 0..n_fac {
            let k1 = (k + 1) % n_fac;
            let (b0, b1) = (k as u32, k1 as u32);
            let (t0, t1) = ((n_fac + k) as u32, (n_fac + k1) as u32);
            let w0 = len(sub(c_bot_pts[k1], c_bot_pts[k])).max(1.0);
            let h0 = len(sub(c_top_pts[k], c_bot_pts[k])).max(1.0);
            let h1 = len(sub(c_top_pts[k1], c_bot_pts[k1])).max(1.0);
            c_part.quad([b0, b1, t1, t0], [[0.0, 0.0], [w0, 0.0], [w0, h1], [0.0, h0]]);
            c_part.tri([b1, b0, cb_idx], [[w0, 0.0], [0.0, 0.0], [w0 * 0.5, r_i]]);
            c_part.tri([t0, t1, ct_idx], [[0.0, 0.0], [w0, 0.0], [w0 * 0.5, r_i]]);
        }
        c_part = c_part.outward();
        if c_part.faults().is_empty() {
            out.push(c_part);
        }

        // Sharp angular basal matrix/quartz micro-shards splayed outward into host around the root
        let n_shards = if i < 3 { 3 } else { 2 };
        for si in 0..n_shards {
            let sa = TAU * (si as f64 / n_shards as f64) + rng.next() * 1.4;
            let s_dir = unit(add(mul(axis, 0.64), add(mul(fr.x, 0.56 * sa.cos()), mul(fr.y, 0.56 * sa.sin()))));
            let sr = (r_i * (0.26 + 0.16 * rng.next())).max(2.8);
            let slen = (len_i * (0.20 + 0.16 * rng.next())).max(sr * 2.5);
            let s_embed = (sr * 0.9).clamp(10.0, 34.0);
            let s_base = sub(add(hit_p, add(mul(fr.x, r_i * 0.78 * sa.cos()), mul(fr.y, r_i * 0.78 * sa.sin()))), mul(s_dir, s_embed));
            let sfr = Frame::at(s_base, s_dir);
            let (s_name, s_mat) = if si % 2 == 0 {
                (format!("{name}_shard_{i}_{si}"), m_crystal)
            } else {
                (format!("{name}_collar_shard_{i}_{si}"), m_collar)
            };
            out.push(build_prism(
                &s_name,
                s_mat,
                sfr,
                sr,
                slen + s_embed,
                seed.wrapping_add((i * 17 + si) as u64 * 211 + 3),
            )?);
        }
    }
    Ok(out)
}

fn poly_area2_2d(poly: &[[f64; 2]]) -> f64 {
    let n = poly.len();
    let mut s = 0.0;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        s += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * s
}

fn pt_in_poly_2d(pt: [f64; 2], poly: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if ((a[1] > pt[1]) != (b[1] > pt[1]))
            && (pt[0] < (b[0] - a[0]) * (pt[1] - a[1]) / (b[1] - a[1]) + a[0])
        {
            inside = !inside;
        }
    }
    inside
}

fn seg_intersects_box_2d(a: [f64; 2], b: [f64; 2], u0: f64, u1: f64, v0: f64, v1: f64) -> bool {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let mut t0 = 0.0f64;
    let mut t1 = 1.0f64;
    for (p, q) in [(-dx, a[0] - u0), (dx, u1 - a[0]), (-dy, a[1] - v0), (dy, v1 - a[1])] {
        if p.abs() < 1e-12 {
            if q < 0.0 { return false; }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 { return false; }
                if r > t0 { t0 = r; }
            } else {
                if r < t0 { return false; }
                if r < t1 { t1 = r; }
            }
        }
    }
    t0 <= t1
}

/// Extract the largest connected upward-facing coplanar `top` `Site` whose inscribed axis-aligned rectangle
/// lies strictly inside the patch's 2D polygon boundary and has unobstructed overhead clearance.
pub fn top_ledge_site(parts: &[Part], min_area_mm2: f64, max_tilt_deg: f64) -> Option<Site> {
    if parts.is_empty() || min_area_mm2 <= 0.0 {
        return None;
    }
    let cos_lim = max_tilt_deg.clamp(0.0, 89.0).to_radians().cos();

    struct Patch {
        pi: usize,
        tris: Vec<usize>,
        area: f64,
        normal: V3,
        centroid: V3,
    }

    let mut patches: Vec<Patch> = Vec::new();
    for (pi, part) in parts.iter().enumerate() {
        if part.t.is_empty() { continue; }
        let flats = part.flat_faces();
        let mut by_fid: HashMap<usize, (Vec<usize>, f64, V3, V3)> = HashMap::new();
        for (ti, t) in part.t.iter().enumerate() {
            let [a, b, c] = t.map(|k| part.v[k as usize]);
            let cr = cross(sub(b, a), sub(c, a));
            let area = 0.5 * len(cr);
            if area < 1e-4 { continue; }
            let cent = mul(add(a, add(b, c)), 1.0 / 3.0);
            let e = by_fid.entry(flats[ti]).or_insert_with(|| (Vec::new(), 0.0, [0.0; 3], [0.0; 3]));
            e.0.push(ti);
            e.1 += area;
            e.2 = add(e.2, mul(cr, 0.5)); // area-weighted normal
            e.3 = add(e.3, mul(cent, area));
        }
        for (_, (tris, area, n_sum, c_sum)) in by_fid {
            if area < min_area_mm2 || len(n_sum) < 1e-6 { continue; }
            let n = unit(n_sum);
            if n[2] < cos_lim { continue; }
            patches.push(Patch {
                pi,
                tris,
                area,
                normal: n,
                centroid: mul(c_sum, 1.0 / area),
            });
        }
    }

    patches.sort_by(|a, b| b.area.total_cmp(&a.area).then_with(|| b.centroid[2].total_cmp(&a.centroid[2])));

    let mut best_site: Option<(f64, Site)> = None;
    for patch in patches {
        let part = &parts[patch.pi];
        let base_xf = Xf { t: patch.centroid, ..Xf::face(patch.normal) };
        let inv_xf = base_xf.inverse();

        // Quantize 3D vertex positions in the patch so UV seams unify into a single boundary graph
        let mut qmap: HashMap<[i64; 3], usize> = HashMap::new();
        let mut qpts_2d: Vec<[f64; 2]> = Vec::new();
        let mut qid = |v: V3| -> usize {
            let key = v.map(|x| (x * 1000.0).round() as i64);
            if let Some(&id) = qmap.get(&key) {
                id
            } else {
                let id = qpts_2d.len();
                let loc = inv_xf.p(v);
                qpts_2d.push([loc[0], loc[1]]);
                qmap.insert(key, id);
                id
            }
        };

        let mut dir_edges: HashSet<(usize, usize)> = HashSet::new();
        for &ti in &patch.tris {
            let [q0, q1, q2] = part.t[ti].map(|k| qid(part.v[k as usize]));
            if q0 == q1 || q1 == q2 || q2 == q0 { continue; }
            dir_edges.insert((q0, q1));
            dir_edges.insert((q1, q2));
            dir_edges.insert((q2, q0));
        }
        let mut adj: HashMap<usize, Vec<usize>> = HashMap::new();
        for &(a, b) in &dir_edges {
            if !dir_edges.contains(&(b, a)) {
                adj.entry(a).or_default().push(b);
            }
        }
        if adj.is_empty() { continue; }

        let mut used_edges: HashSet<(usize, usize)> = HashSet::new();
        let mut loops: Vec<Vec<[f64; 2]>> = Vec::new();
        let mut starts: Vec<usize> = adj.keys().copied().collect();
        starts.sort_unstable();
        for s in starts {
            for &first_next in &adj[&s] {
                if used_edges.contains(&(s, first_next)) { continue; }
                let mut chain = vec![s];
                let mut prev = s;
                let mut curr = first_next;
                used_edges.insert((s, first_next));
                let mut closed = false;
                for _ in 0..=dir_edges.len() {
                    if curr == s {
                        closed = true;
                        break;
                    }
                    chain.push(curr);
                    let Some(cands) = adj.get(&curr) else { break };
                    let p_prev = qpts_2d[prev];
                    let p_curr = qpts_2d[curr];
                    let in_dir = [p_curr[0] - p_prev[0], p_curr[1] - p_prev[1]];
                    let in_ang = in_dir[1].atan2(in_dir[0]);
                    let next_opt = cands.iter().copied()
                        .filter(|&nx| !used_edges.contains(&(curr, nx)))
                        .min_by(|&a, &b| {
                            let ang = |nx: usize| {
                                let pn = qpts_2d[nx];
                                let out_ang = (pn[1] - p_curr[1]).atan2(pn[0] - p_curr[0]);
                                let mut d = out_ang - in_ang;
                                while d <= -std::f64::consts::PI { d += TAU; }
                                while d > std::f64::consts::PI { d -= TAU; }
                                d
                            };
                            ang(a).total_cmp(&ang(b))
                        });
                    let Some(nx) = next_opt else { break };
                    used_edges.insert((curr, nx));
                    prev = curr;
                    curr = nx;
                }
                if closed && chain.len() >= 3 {
                    loops.push(chain.into_iter().map(|id| qpts_2d[id]).collect());
                }
            }
        }
        if loops.is_empty() { continue; }

        let mut outer_idx = None;
        let mut max_pos_area = 0.0f64;
        for (li, lp) in loops.iter().enumerate() {
            let a = poly_area2_2d(lp);
            if a > max_pos_area {
                max_pos_area = a;
                outer_idx = Some(li);
            }
        }
        let Some(oi) = outer_idx else { continue };
        let outer_2d = loops[oi].clone();
        let holes_2d: Vec<Vec<[f64; 2]>> = loops.into_iter().enumerate()
            .filter(|(li, lp)| *li != oi && poly_area2_2d(lp) < -1e-2)
            .map(|(_, lp)| lp)
            .collect();

        // Test 6 in-plane orientations so angled flat ledges yield true inscribed rectangles
        for deg in [0.0f64, 15.0, 30.0, 45.0, 60.0, 75.0] {
            let (sa, ca) = deg.to_radians().sin_cos();
            let rot = |p: [f64; 2]| [p[0] * ca + p[1] * sa, -p[0] * sa + p[1] * ca];
            let unrot = |p: [f64; 2]| [p[0] * ca - p[1] * sa, p[0] * sa + p[1] * ca];
            let r_outer: Vec<[f64; 2]> = outer_2d.iter().map(|&p| rot(p)).collect();
            let r_holes: Vec<Vec<[f64; 2]>> = holes_2d.iter().map(|h| h.iter().map(|&p| rot(p)).collect()).collect();

            let (mut u_min, mut u_max, mut v_min, mut v_max) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for &[u, v] in &r_outer {
                u_min = u_min.min(u); u_max = u_max.max(u);
                v_min = v_min.min(v); v_max = v_max.max(v);
            }
            if u_max - u_min < 10.0 || v_max - v_min < 10.0 { continue; }

            const N: usize = 28;
            let du = (u_max - u_min) / N as f64;
            let dv = (v_max - v_min) / N as f64;
            let mut valid = vec![vec![false; N]; N];
            for iy in 0..N {
                let v0 = v_min + iy as f64 * dv;
                let v1 = v0 + dv;
                for ix in 0..N {
                    let u0 = u_min + ix as f64 * du;
                    let u1 = u0 + du;
                    let corners = [[u0, v0], [u1, v0], [u1, v1], [u0, v1], [0.5 * (u0 + u1), 0.5 * (v0 + v1)]];
                    if !corners.iter().all(|&pt| pt_in_poly_2d(pt, &r_outer)) { continue; }
                    if r_holes.iter().any(|h| corners.iter().any(|&pt| pt_in_poly_2d(pt, h))) { continue; }

                    let mut edge_hits = false;
                    for i in 0..r_outer.len() {
                        if seg_intersects_box_2d(r_outer[i], r_outer[(i + 1) % r_outer.len()], u0, u1, v0, v1) {
                            edge_hits = true;
                            break;
                        }
                    }
                    if edge_hits { continue; }
                    for h in &r_holes {
                        for i in 0..h.len() {
                            if seg_intersects_box_2d(h[i], h[(i + 1) % h.len()], u0, u1, v0, v1) {
                                edge_hits = true;
                                break;
                            }
                        }
                        if edge_hits { break; }
                    }
                    if edge_hits { continue; }

                    // Check unobstructed 60 mm overhead clearance above the cell center
                    let loc = unrot([0.5 * (u0 + u1), 0.5 * (v0 + v1)]);
                    let p3 = base_xf.p([loc[0], loc[1], 0.0]);
                    let clear_o = add(p3, mul(patch.normal, 1.0));
                    let clear_ok = !parts.iter().any(|op| {
                        op.holds(add(p3, mul(patch.normal, 8.0)))
                            || op.holds(add(p3, mul(patch.normal, 35.0)))
                            || op.shoot(clear_o, patch.normal).is_some_and(|(t, _)| t < 59.0)
                    });
                    valid[iy][ix] = clear_ok;
                }
            }

            // Largest axis-aligned rectangle in the binary valid-cell grid
            let mut heights = vec![0usize; N];
            let mut local_best: Option<(f64, f64, f64, f64, f64)> = None;
            for iy in 0..N {
                for ix in 0..N {
                    heights[ix] = if valid[iy][ix] { heights[ix] + 1 } else { 0 };
                }
                let mut stack: Vec<(usize, usize)> = Vec::new();
                for ix in 0..=N {
                    let h = if ix < N { heights[ix] } else { 0 };
                    let mut start = ix;
                    while let Some(&(sc, sh)) = stack.last() {
                        if sh <= h { break; }
                        stack.pop();
                        if ix > sc && sh > 0 {
                            let u0 = u_min + sc as f64 * du;
                            let u1 = u_min + ix as f64 * du;
                            let v0 = v_min + (iy + 1 - sh) as f64 * dv;
                            let v1 = v_min + (iy + 1) as f64 * dv;
                            let area = (u1 - u0) * (v1 - v0);
                            if local_best.is_none_or(|b| area > b.0) {
                                local_best = Some((area, u0, u1, v0, v1));
                            }
                        }
                        start = sc;
                    }
                    stack.push((start, h));
                }
            }

            let Some((rect_area, u0, u1, v0, v1)) = local_best else { continue };
            let rw = u1 - u0;
            let rh = v1 - v0;
            if rect_area < min_area_mm2 || rw < 10.0 || rh < 10.0 { continue; }
            if best_site.as_ref().is_some_and(|(ba, _)| rect_area <= *ba) { continue; }

            let c_uv = unrot([0.5 * (u0 + u1), 0.5 * (v0 + v1)]);
            let c_3d = base_xf.p([c_uv[0], c_uv[1], 0.0]);
            let x_ax = unit(add(mul(base_xf.x, ca), mul(base_xf.y, sa)));
            let y_ax = unit(cross(patch.normal, x_ax));
            let site_xf = Xf { x: x_ax, y: y_ax, z: patch.normal, t: c_3d };
            let cand_site = Site { name: "top".into(), at: site_xf, size: [rw, rh], taken: vec![] };
            if crate::touch::site_valid(parts, &cand_site, 2.5, 0.75, 45.0, None).is_ok() {
                best_site = Some((rect_area, cand_site));
            }
        }
    }

    best_site.map(|(_, s)| s)
}

/// K7a: tapered closed tubular sweep along a 3D polyline with per-station radii.
pub fn tapered_tube(name: &str, material: Material, pts: &[V3], radii: &[f64], sides: usize) -> Result<Part, String> {
    if pts.len() < 2 {
        return Err(format!("tapered_tube {name}: need at least 2 points"));
    }
    if pts.len() != radii.len() {
        return Err(format!("tapered_tube {name}: pts ({}) and radii ({}) lengths must match", pts.len(), radii.len()));
    }
    if radii.iter().any(|&r| r < 1.0) {
        return Err(format!("tapered_tube {name}: every radius must be >= 1 mm"));
    }
    if pts.windows(2).any(|w| len(sub(w[1], w[0])) < 1e-4) {
        return Err(format!("tapered_tube {name}: consecutive points must differ"));
    }
    let fs = frames(pts);
    let part = Part::sweep(name, material, &fs, sides.clamp(3, 64), None, |i, _| radii[i]);
    let faults = part.faults();
    if !faults.is_empty() {
        return Err(format!("tapered_tube {name}: {}", faults.join("; ")));
    }
    Ok(part)
}

/// K7b: branching skeleton returning one tapered closed solid per branch (`{name}_{i}`).
pub fn branch_skeleton(name: &str, material: Material, branches: &[(Vec<V3>, Vec<f64>)], sides: usize) -> Result<Vec<Part>, String> {
    if branches.is_empty() {
        return Err(format!("branch_skeleton {name}: need at least 1 branch"));
    }
    let mut out = Vec::with_capacity(branches.len());
    for (i, (pts, radii)) in branches.iter().enumerate() {
        out.push(tapered_tube(&format!("{name}_{i}"), material, pts, radii, sides)?);
    }
    Ok(out)
}

/// K8a: thickened closed cloth/tarp shell extruded half-thickness along smooth vertex normals from a 2D point grid.
/// Delegates to `drape_sheet_uv` with arc-length parametric UVs.
pub fn drape_sheet(name: &str, material: Material, grid: &[Vec<V3>], thickness: f64) -> Result<Part, String> {
    drape_sheet_uv(name, material, grid, None, thickness)
}

/// K8a-UV: thickened closed cloth/tarp shell with explicit non-overlapping parametric UVs (`[u_mm / UV_TILE_MM, v_mm / UV_TILE_MM]`).
/// Top surface lies in `[0..u_tot, 0..v_tot]`, bottom surface in `[0..u_tot, v_tot + 20..2*v_tot + 20]`,
/// and perimeter edge strips in `[-thickness - 10..-10, 0..perim_tot]`.
pub fn drape_sheet_uv(
    name: &str,
    material: Material,
    grid: &[Vec<V3>],
    rest_uv_mm: Option<&[Vec<[f64; 2]>]>,
    thickness: f64,
) -> Result<Part, String> {
    let nu = grid.len();
    if nu < 2 {
        return Err(format!("drape_sheet {name}: grid needs at least 2 rows"));
    }
    let nv = grid[0].len();
    if nv < 2 || grid.iter().any(|row| row.len() != nv) {
        return Err(format!("drape_sheet {name}: grid rows must be uniform with >= 2 columns"));
    }
    if thickness < 2.0 {
        return Err(format!("drape_sheet {name}: thickness must be >= 2 mm, got {thickness}"));
    }

    let mut uv_mm = vec![vec![[0.0; 2]; nv]; nu];
    let mut use_rest = false;
    if let Some(ruv) = rest_uv_mm {
        if ruv.len() != nu || ruv.iter().any(|r| r.len() != nv) {
            return Err(format!("drape_sheet_uv {name}: rest_uv_mm dimensions must match grid {nu}x{nv}"));
        }
        let (mut min_u, mut min_v) = (f64::MAX, f64::MAX);
        for row in ruv {
            for &[u, v] in row {
                min_u = min_u.min(u);
                min_v = min_v.min(v);
            }
        }
        for u in 0..nu {
            for v in 0..nv {
                uv_mm[u][v] = [ruv[u][v][0] - min_u, ruv[u][v][1] - min_v];
            }
        }
        let mut all_valid = true;
        'check_uv: for u in 0..nu - 1 {
            for v in 0..nv - 1 {
                let a = uv_mm[u][v];
                let b = uv_mm[u + 1][v];
                let c = uv_mm[u + 1][v + 1];
                let d = uv_mm[u][v + 1];
                let det1 = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
                let det2 = (c[0] - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (c[1] - a[1]);
                if det1.abs() < 1e-3 || det2.abs() < 1e-3 {
                    all_valid = false;
                    break 'check_uv;
                }
            }
        }
        use_rest = all_valid;
    }

    if !use_rest {
        let mut u_arc = vec![0.0; nu];
        for u in 0..nu - 1 {
            let avg = (0..nv).map(|v| len(sub(grid[u + 1][v], grid[u][v]))).sum::<f64>() / nv as f64;
            u_arc[u + 1] = u_arc[u] + avg.max(1.0);
        }
        let mut v_arc = vec![0.0; nv];
        for v in 0..nv - 1 {
            let avg = (0..nu).map(|u| len(sub(grid[u][v + 1], grid[u][v]))).sum::<f64>() / nu as f64;
            v_arc[v + 1] = v_arc[v] + avg.max(1.0);
        }
        for u in 0..nu {
            for v in 0..nv {
                uv_mm[u][v] = [u_arc[u], v_arc[v]];
            }
        }
    }

    let (mut u_tot, mut v_tot) = (1.0f64, 1.0f64);
    for row in &uv_mm {
        for &[u, v] in row {
            u_tot = u_tot.max(u);
            v_tot = v_tot.max(v);
        }
    }
    let bot_v_off = v_tot + 20.0;

    let mut normals = vec![vec![[0.0; 3]; nv]; nu];
    for u in 0..nu - 1 {
        for v in 0..nv - 1 {
            let p00 = grid[u][v];
            let p10 = grid[u + 1][v];
            let p11 = grid[u + 1][v + 1];
            let p01 = grid[u][v + 1];
            let qn = add(
                cross(sub(p10, p00), sub(p01, p00)),
                cross(sub(p11, p10), sub(p01, p10)),
            );
            normals[u][v] = add(normals[u][v], qn);
            normals[u + 1][v] = add(normals[u + 1][v], qn);
            normals[u + 1][v + 1] = add(normals[u + 1][v + 1], qn);
            normals[u][v + 1] = add(normals[u][v + 1], qn);
        }
    }

    let ht = thickness * 0.5;
    let total = nu * nv;
    let mut part = Part::new(name, material);
    part.v.reserve(total * 2);
    for u in 0..nu {
        for v in 0..nv {
            let n = if len(normals[u][v]) > 1e-8 { unit(normals[u][v]) } else { [0.0, 0.0, 1.0] };
            part.v.push(add(grid[u][v], mul(n, ht)));
        }
    }
    for u in 0..nu {
        for v in 0..nv {
            let n = if len(normals[u][v]) > 1e-8 { unit(normals[u][v]) } else { [0.0, 0.0, 1.0] };
            part.v.push(sub(grid[u][v], mul(n, ht)));
        }
    }

    let tid = |u: usize, v: usize| (u * nv + v) as u32;
    let bid = |u: usize, v: usize| (total + u * nv + v) as u32;

    for u in 0..nu - 1 {
        for v in 0..nv - 1 {
            let (t00, t10, t11, t01) = (tid(u, v), tid(u + 1, v), tid(u + 1, v + 1), tid(u, v + 1));
            let (u00, u10, u11, u01) = (uv_mm[u][v], uv_mm[u + 1][v], uv_mm[u + 1][v + 1], uv_mm[u][v + 1]);
            part.tri([t00, t10, t11], [u00, u10, u11]);
            part.tri([t00, t11, t01], [u00, u11, u01]);

            let (b00, b10, b11, b01) = (bid(u, v), bid(u + 1, v), bid(u + 1, v + 1), bid(u, v + 1));
            let [bu00, bu10, bu11, bu01] = [u00, u10, u11, u01].map(|c| [c[0], c[1] + bot_v_off]);
            part.tri([b00, b11, b10], [bu00, bu11, bu10]);
            part.tri([b00, b01, b11], [bu00, bu01, bu11]);
        }
    }

    let mut perim: Vec<(usize, usize)> = Vec::with_capacity(2 * (nu + nv - 2));
    for u in 0..nu - 1 { perim.push((u, 0)); }
    for v in 0..nv - 1 { perim.push((nu - 1, v)); }
    for u in (1..nu).rev() { perim.push((u, nv - 1)); }
    for v in (1..nv).rev() { perim.push((0, v)); }
    let pm = perim.len();
    let mut s_acc = 0.0;
    for i in 0..pm {
        let (ua, va) = perim[i];
        let (ub, vb) = perim[(i + 1) % pm];
        let seg_l = len(sub(grid[ub][vb], grid[ua][va])).max(1.0);
        let s0 = s_acc;
        let s1 = s_acc + seg_l;
        s_acc = s1;
        let (ta, ba, bb, tb) = (tid(ua, va), bid(ua, va), bid(ub, vb), tid(ub, vb));
        part.quad(
            [ta, ba, bb, tb],
            [[-10.0, s0], [-10.0 - thickness, s0], [-10.0 - thickness, s1], [-10.0, s1]],
        );
    }

    part = part.outward();
    let faults = part.faults();
    if !faults.is_empty() {
        return Err(format!("drape_sheet {name}: {}", faults.join("; ")));
    }
    Ok(part)
}

/// K8b: thickened catenary canopy/tarp stretched across 4 corner anchors `[c00, c10, c11, c01]`.
pub fn drape_canopy(name: &str, material: Material, corners: [V3; 4], nu: usize, nv: usize, sag: f64, crease: f64, thickness: f64) -> Result<Part, String> {
    let nu = nu.clamp(2, 32);
    let nv = nv.clamp(2, 32);
    let [c00, c10, c11, c01] = corners;
    let mut grid = Vec::with_capacity(nu);
    for i in 0..nu {
        let u = i as f64 / (nu - 1) as f64;
        let mut row = Vec::with_capacity(nv);
        for j in 0..nv {
            let v = j as f64 / (nv - 1) as f64;
            let p0 = add(mul(c00, 1.0 - u), mul(c10, u));
            let p1 = add(mul(c01, 1.0 - u), mul(c11, u));
            let mut p = add(mul(p0, 1.0 - v), mul(p1, v));
            let bu = 4.0 * u * (1.0 - u);
            let bv = 4.0 * v * (1.0 - v);
            let drop = sag * (bu * bv * 0.65 + (bu + bv) * 0.175);
            let fold = crease * (bu * bv) * (TAU * (u + v) * 1.5).sin();
            p[2] -= drop + fold;
            row.push(p);
        }
        grid.push(row);
    }
    drape_sheet(name, material, &grid, thickness)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csg;

    #[test]
    fn faceted_solid_is_manifold_across_seeds() {
        let mat = Material::new("M_TestRock", [0.4, 0.4, 0.42], 0.0, 0.9);
        for seed in 1..=30u64 {
            for flat in [false, true] {
                let planes = 8 + ((seed as usize * 3) % 24);
                let p = faceted_solid("rock", mat, [400.0, 320.0, 280.0], planes, seed, flat).unwrap();
                assert!(p.faults().is_empty(), "seed {seed} flat {flat}: {:?}", p.faults());
                assert!(p.volume() > 1e6, "seed {seed} flat {flat}: volume {}", p.volume());
                if flat {
                    assert!(p.bounds().0[2].abs() < 1e-2, "seed {seed}: flat bottom z0={}", p.bounds().0[2]);
                }
            }
        }
    }

    #[test]
    fn branch_skeleton_merges_cleanly() {
        let mat = Material::new("M_TestWood", [0.3, 0.2, 0.1], 0.0, 0.8);
        let branches = vec![
            (vec![[0.0, 0.0, 0.0], [30.0, 0.0, 900.0], [-20.0, 20.0, 1800.0]], vec![180.0, 120.0, 65.0]),
            (vec![[10.0, 0.0, 1100.0], [420.0, 180.0, 1650.0], [740.0, 260.0, 1980.0]], vec![75.0, 48.0, 24.0]),
            (vec![[0.0, 10.0, 1250.0], [-380.0, -140.0, 1780.0]], vec![68.0, 28.0]),
            (vec![[0.0, 0.0, 220.0], [280.0, -220.0, -10.0]], vec![60.0, 22.0]),
        ];
        let parts = branch_skeleton("tree", mat, &branches, 8).unwrap();
        for p in &parts {
            assert!(p.faults().is_empty(), "{}: {:?}", p.name, p.faults());
        }
        let (_merged, left, _) = csg::merge(parts);
        assert!(left.is_empty(), "left unmerged: {left:?}");
    }

    #[test]
    fn drape_canopy_awning_and_tent_slope_are_closed() {
        let mat = Material::new("M_TestCloth", [0.5, 0.45, 0.35], 0.0, 0.95);
        let awning = drape_canopy(
            "awning", mat,
            [[-1000.0, -1000.0, 2000.0], [1000.0, -1000.0, 2000.0], [1000.0, 1000.0, 2000.0], [-1000.0, 1000.0, 2000.0]],
            9, 9, 80.0, 14.0, 12.0,
        ).unwrap();
        assert!(awning.faults().is_empty(), "{:?}", awning.faults());
        assert!(awning.volume() > 0.0);

        let slope = drape_canopy(
            "tent_side", mat,
            [[-1000.0, -1100.0, 0.0], [-1000.0, 1100.0, 0.0], [0.0, 1100.0, 1400.0], [0.0, -1100.0, 1400.0]],
            10, 8, 55.0, 10.0, 12.0,
        ).unwrap();
        assert!(slope.faults().is_empty(), "{:?}", slope.faults());
        assert!(slope.volume() > 0.0);
    }

    #[test]
    fn drape_sheet_uv_has_non_overlapping_top_bottom_and_perimeter_regions() {
        let mat = Material::new("M_TestCloth", [0.5, 0.45, 0.35], 0.0, 0.95);
        let mut grid = Vec::new();
        let mut rest = Vec::new();
        for u in 0..6 {
            let mut grow = Vec::new();
            let mut rrow = Vec::new();
            for v in 0..5 {
                let x = u as f64 * 100.0;
                let y = v as f64 * 80.0;
                let z = 100.0 - 0.0005 * (x - 250.0).powi(2);
                grow.push([x, y, z]);
                rrow.push([x, y]);
            }
            grid.push(grow);
            rest.push(rrow);
        }
        let p = drape_sheet_uv("uv_sheet", mat, &grid, Some(&rest), 4.0).unwrap();
        assert!(p.faults().is_empty(), "{:?}", p.faults());
        assert!(p.volume() > 0.0);

        let top_tris = 5 * 4 * 2;
        let bot_tris = top_tris;
        let perim_tris = 2 * (6 + 5 - 2) * 2;
        assert_eq!(p.uv.len(), top_tris + bot_tris + perim_tris);
        // Check top (even quads), bottom (odd quads), and perimeter (tail) lie in disjoint UV boxes
        let mut top_v_max = 0.0f64;
        let mut bot_v_min = f64::MAX;
        let mut perim_u_max = f64::MIN;
        for q in 0..(5 * 4) {
            for t in 0..2 {
                let uvt = p.uv[q * 4 + t];
                let uvb = p.uv[q * 4 + 2 + t];
                for c in uvt { top_v_max = top_v_max.max(c[1]); assert!(c[0] >= -1e-9 && c[1] >= -1e-9); }
                for c in uvb { bot_v_min = bot_v_min.min(c[1]); assert!(c[0] >= -1e-9); }
            }
        }
        for i in (top_tris + bot_tris)..p.uv.len() {
            for c in p.uv[i] { perim_u_max = perim_u_max.max(c[0]); }
        }
        assert!(bot_v_min > top_v_max + 10.0 / crate::UV_TILE_MM, "top_v_max={top_v_max} bot_v_min={bot_v_min}");
        assert!(perim_u_max < 0.0, "perimeter UV should be in negative U strip, got {perim_u_max}");
    }

    #[test]
    fn faceted_solid_ex_concave_cuts_and_edge_chipping_stay_manifold() {
        let mat = Material::new("M_Granite", [0.45, 0.44, 0.42], 0.0, 0.85);
        for seed in 1..=6u64 {
            let p = faceted_solid_ex("boulder", mat, [650.0, 520.0, 440.0], 16, seed, true, 2, 10.0).unwrap();
            assert!(p.faults().is_empty(), "seed {seed}: {:?}", p.faults());
            assert!(p.volume() > 1e7);
            assert!(p.bounds().0[2].abs() < 1e-2, "flat bottom z0={}", p.bounds().0[2]);
        }
        let cluster = fracture_cluster("cluster", mat, [1400.0, 1200.0, 900.0], 4, 11).unwrap();
        assert_eq!(cluster.len(), 4);
        for r in &cluster { assert!(r.faults().is_empty(), "{:?}", r.faults()); }
    }

    #[test]
    fn crystal_cluster_seats_inside_host_and_top_ledge_site_respects_polygon() {
        let m_rock = Material::new("M_Basalt", [0.22, 0.22, 0.24], 0.0, 0.9);
        let m_crys = Material::new("M_Crystal", [0.4, 0.7, 0.95], 0.0, 0.12).of("crystal");
        let host = faceted_solid("plinth", m_rock, [500.0, 450.0, 320.0], 14, 11, true).unwrap();
        let parts = crystal_cluster("quartz", m_crys, m_rock, &host, 5, 650.0, 95.0, 11).unwrap();
        assert!(parts.len() >= 10);
        for p in &parts {
            assert!(p.faults().is_empty(), "{}: {:?}", p.name, p.faults());
            if p.name.contains("_prism_") {
                // Prism base must seat inside host rock
                let (lo, _) = p.bounds();
                assert!(lo[2] < host.bounds().1[2], "crystal {} floating above host", p.name);
            }
        }
        // Sharp spires alone must NOT claim a flat top ledge
        let spires_only: Vec<Part> = parts.iter().filter(|p| p.name.contains("_prism_")).cloned().collect();
        assert!(top_ledge_site(&spires_only, 4000.0, 20.0).is_none(), "sharp crystal spires should not advertise a flat top site");

        // An L-shaped flat ledge boulder top must yield an inscribed rectangle strictly inside the L polygon (not covering the missing notch)
        let l_outer = vec![
            [-300.0, -300.0], [300.0, -300.0], [300.0, 0.0],
            [0.0, 0.0], [0.0, 300.0], [-300.0, 300.0],
        ];
        let l_slab = crate::poly::extrude_poly("l_ledge", m_rock, &l_outer, &[], 200.0).unwrap();
        let site = top_ledge_site(&[l_slab], 10_000.0, 15.0).expect("L-shaped ledge should find a valid inscribed site");
        assert!(site.size[0] * site.size[1] >= 10_000.0);
        // Verify none of the 4 corners of the returned site lie in the missing [+X, +Y] notch!
        for sx in [-0.5, 0.5] {
            for sy in [-0.5, 0.5] {
                let c = site.at.p([sx * site.size[0], sy * site.size[1], 0.0]);
                assert!(!(c[0] > 5.0 && c[1] > 5.0), "site corner {c:?} leaked into concave notch!");
            }
        }
    }
}
