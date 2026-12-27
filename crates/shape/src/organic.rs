//! Wave E pure-Rust manifold organic and fabric geometry kernels:
//! - `K6` `faceted_solid`: convex half-space plane-clipped solid (optional flat embeddable bottom)
//! - `K7` `tapered_tube` / `branch_skeleton`: variable-radius swept tubes for trunks, roots, limbs
//! - `K8` `drape_sheet` / `drape_canopy`: thickened catenary/pinned cloth shells with closed perimeter walls
use crate::{add, cross, dot, frames, len, mul, side, sub, unit, Material, Part, V3};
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
            // Confirm candidate stays fault-free before committing so rare grazing planes never break Euler balance.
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
pub fn drape_sheet(name: &str, material: Material, grid: &[Vec<V3>], thickness: f64) -> Result<Part, String> {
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
    let mut verts: Vec<V3> = Vec::with_capacity(total * 2);
    for u in 0..nu {
        for v in 0..nv {
            let n = if len(normals[u][v]) > 1e-8 { unit(normals[u][v]) } else { [0.0, 0.0, 1.0] };
            verts.push(add(grid[u][v], mul(n, ht)));
        }
    }
    for u in 0..nu {
        for v in 0..nv {
            let n = if len(normals[u][v]) > 1e-8 { unit(normals[u][v]) } else { [0.0, 0.0, 1.0] };
            verts.push(sub(grid[u][v], mul(n, ht)));
        }
    }

    let tid = |u: usize, v: usize| (u * nv + v) as u32;
    let bid = |u: usize, v: usize| (total + u * nv + v) as u32;
    let mut tris: Vec<[u32; 3]> = Vec::with_capacity((nu - 1) * (nv - 1) * 4 + (nu + nv - 2) * 4);

    for u in 0..nu - 1 {
        for v in 0..nv - 1 {
            let (t00, t10, t11, t01) = (tid(u, v), tid(u + 1, v), tid(u + 1, v + 1), tid(u, v + 1));
            tris.push([t00, t10, t11]);
            tris.push([t00, t11, t01]);
            let (b00, b10, b11, b01) = (bid(u, v), bid(u + 1, v), bid(u + 1, v + 1), bid(u, v + 1));
            tris.push([b00, b11, b10]);
            tris.push([b00, b01, b11]);
        }
    }

    let mut perim: Vec<(usize, usize)> = Vec::with_capacity(2 * (nu + nv - 2));
    for u in 0..nu - 1 { perim.push((u, 0)); }
    for v in 0..nv - 1 { perim.push((nu - 1, v)); }
    for u in (1..nu).rev() { perim.push((u, nv - 1)); }
    for v in (1..nv).rev() { perim.push((0, v)); }
    let pm = perim.len();
    for i in 0..pm {
        let (ua, va) = perim[i];
        let (ub, vb) = perim[(i + 1) % pm];
        let (ta, ba, bb, tb) = (tid(ua, va), bid(ua, va), bid(ub, vb), tid(ub, vb));
        tris.push([ta, ba, bb]);
        tris.push([ta, bb, tb]);
    }

    let part = Part::from_tris(name, material, verts, tris).outward();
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
}
