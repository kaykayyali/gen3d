//! Photorealistic botanical tree, conifer, and stump geometry engine.
//!
//! Produces pure-Rust watertight closed manifold meshes with:
//! - Deterministic single-skeleton species development (internodes, pipe-model cross-sectional
//!   area conservation, apical dominance, directional canopy transmittance pruning & placement).
//! - One continuous closed woody outer surface (`connected_components().len() == 1`,
//!   `interior_or_non_manifold_check().is_none()`) built via hierarchical Manifold unions
//!   (`crate::csg::merge`) across trunk, sculpted root buttresses, flared branch collars,
//!   scaffold limbs, boughs, twigs, and complete woody leader, sliced dead-flat on `Z = 0`.
//! - Adaptive axial and Nyquist-coupled circumferential bark sampling with branching
//!   anastomosing fissure fields and local-radius `r(s)` U-coordinate scaling.
//! - Zero detached foliage: every broadleaf blade grows directly from an explicit twig node via
//!   a modeled petiole (`append_broadleaf_3d`), and every conifer woody shootlet carries dense
//!   fanned 3D needle fascicles (`append_conifer_branchlet`, `2.5–4.5 mm` wide, `25–55 mm` long).

use crate::{add, csg, cross, dot, frames, len, lerp, mul, side, sub, touch, unit, Material, Part, UV_TILE_MM, V3};
use std::collections::{HashMap, VecDeque};
use std::f64::consts::TAU;

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0xBF58_476D_1CE4_E5B9))
    }
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
    fn signed(&mut self) -> f64 {
        self.next() * 2.0 - 1.0
    }
}

/// Ensure the triangles in `tris[tri_start..]` have positive signed volume relative to `pivot`.
/// If negative, flip triangle winding and matching UV corners.
fn ensure_shell_outward(verts: &[V3], tris: &mut [[u32; 3]], uvs: &mut [[[f64; 2]; 3]], tri_start: usize, pivot: V3) {
    let mut vol = 0.0;
    for t in &tris[tri_start..] {
        let a = sub(verts[t[0] as usize], pivot);
        let b = sub(verts[t[1] as usize], pivot);
        let c = sub(verts[t[2] as usize], pivot);
        vol += dot(a, cross(b, c)) / 6.0;
    }
    if vol < 0.0 {
        for i in tri_start..tris.len() {
            tris[i].swap(1, 2);
            uvs[i].swap(1, 2);
        }
    }
}

/// Evaluate point, unit tangent, and radius along a polyline at normalized cumulative arc-length `t` in `[0, 1]`.
pub fn sample_polyline(pts: &[V3], radii: &[f64], t: f64) -> (V3, V3, f64) {
    let m = pts.len();
    if m == 0 {
        return ([0.0; 3], [0.0, 0.0, 1.0], 1.5);
    }
    if m == 1 || radii.len() < m {
        return (pts[0], [0.0, 0.0, 1.0], *radii.first().unwrap_or(&1.5));
    }
    let mut s = Vec::with_capacity(m);
    s.push(0.0);
    for i in 1..m {
        s.push(s[i - 1] + len(sub(pts[i], pts[i - 1])));
    }
    let s_tot = s[m - 1];
    if s_tot < 1e-9 {
        return (pts[0], [0.0, 0.0, 1.0], radii[0]);
    }
    let s_target = t.clamp(0.0, 1.0) * s_tot;
    let mut idx = m - 2;
    for i in 0..m - 1 {
        if s_target <= s[i + 1] + 1e-12 {
            idx = i;
            break;
        }
    }
    let seg_len = (s[idx + 1] - s[idx]).max(1e-9);
    let lt = ((s_target - s[idx]) / seg_len).clamp(0.0, 1.0);
    let p = lerp(pts[idx], pts[idx + 1], lt);
    let d = unit(sub(pts[idx + 1], pts[idx]));
    let r = radii[idx] * (1.0 - lt) + radii[idx + 1] * lt;
    (p, d, r)
}

/// Evaluate point, unit tangent, and radius along a polyline at exact world elevation `z_target`.
pub fn sample_polyline_by_z(pts: &[V3], radii: &[f64], z_target: f64) -> (V3, V3, f64) {
    let m = pts.len();
    if m == 0 {
        return ([0.0; 3], [0.0, 0.0, 1.0], 1.5);
    }
    if m == 1 || radii.len() < m {
        return (pts[0], [0.0, 0.0, 1.0], *radii.first().unwrap_or(&1.5));
    }
    if z_target <= pts[0][2] {
        return (pts[0], unit(sub(pts[1], pts[0])), radii[0]);
    }
    for i in 0..m - 1 {
        let z0 = pts[i][2];
        let z1 = pts[i + 1][2];
        if (z_target >= z0 && z_target <= z1) || (z_target <= z0 && z_target >= z1) {
            let dz = z1 - z0;
            let lt = if dz.abs() < 1e-9 { 0.0 } else { ((z_target - z0) / dz).clamp(0.0, 1.0) };
            let p = lerp(pts[i], pts[i + 1], lt);
            let d = unit(sub(pts[i + 1], pts[i]));
            let r = radii[i] * (1.0 - lt) + radii[i + 1] * lt;
            return (p, d, r);
        }
    }
    let last = m - 1;
    (pts[last], unit(sub(pts[last], pts[last - 1])), radii[last])
}

/// Subdivide a polyline axially so curved/tapered branches maintain smooth axial resolution.
fn resample_branch_adaptive(pts: &[V3], radii: &[f64], max_step: f64, min_sub: usize) -> (Vec<V3>, Vec<f64>) {
    let m = pts.len();
    if m < 2 || radii.len() != m {
        return (pts.to_vec(), radii.to_vec());
    }
    let mut out_p = Vec::with_capacity(m * 2);
    let mut out_r = Vec::with_capacity(m * 2);
    out_p.push(pts[0]);
    out_r.push(radii[0]);
    for i in 0..m - 1 {
        let seg_len = len(sub(pts[i + 1], pts[i]));
        let seg_min = if i == 0 { min_sub.max(4) } else { min_sub };
        let steps = (seg_len / max_step.max(20.0)).ceil().max(seg_min as f64) as usize;
        for k in 1..=steps {
            let f = k as f64 / steps as f64;
            out_p.push(lerp(pts[i], pts[i + 1], f));
            out_r.push(radii[i] * (1.0 - f) + radii[i + 1] * f);
        }
    }
    (out_p, out_r)
}

/// Append one closed variable-radius fluted organic branch/trunk shell into shared mesh buffers.
///
/// Uses Nyquist-coupled furrow frequencies (`<= sides / 3`), branching longitudinal bark fissure
/// fields, localized base collar flare, and local-radius `r(s)` U-coordinate scaling.
#[allow(clippy::too_many_arguments)]
pub fn append_branch_shell(
    verts: &mut Vec<V3>,
    tris: &mut Vec<[u32; 3]>,
    uvs: &mut Vec<[[f64; 2]; 3]>,
    pts: &[V3],
    radii: &[f64],
    flare: f64,
    flutes: usize,
    twist: f64,
    furrow: f64,
    sides: usize,
    flat_base: bool,
) -> Result<(), String> {
    let m = pts.len();
    if m < 2 {
        return Err("fluted_branch: need at least 2 path points".into());
    }
    if radii.len() != m {
        return Err(format!("fluted_branch: pts ({m}) and radii ({}) lengths must match", radii.len()));
    }
    if pts.windows(2).any(|w| len(sub(w[1], w[0])) < 1e-4) {
        return Err("fluted_branch: consecutive path points must differ".into());
    }

    let n = sides.clamp(5, 64);
    let n_flutes = flutes.max(2);
    // Couple furrow frequency strictly to Nyquist limit (at least 3 samples per period)
    let nyquist_max = (n as f64 / 3.0).floor().max(2.0);
    let furrow_freq = (n_flutes as f64 * 2.0 + 1.0).min(nyquist_max);
    let sub_freq = (furrow_freq * 0.5).floor().max(1.0);
    let fs = frames(pts);

    let mut s = vec![0.0; m];
    for i in 1..m {
        s[i] = s[i - 1] + len(sub(pts[i], pts[i - 1]));
    }
    let s_tot = s[m - 1].max(1e-6);

    let clamp_base = flat_base && fs[0].z[2].abs() > 0.5;
    let base_v = verts.len() as u32;
    let tri_start = tris.len();

    let mut ring_circ = Vec::with_capacity(m);
    for (i, fr) in fs.iter().enumerate() {
        let t = (s[i] / s_tot).clamp(0.0, 1.0);
        let base_r = radii[i].max(1.5);
        ring_circ.push((base_r * TAU).max(12.0));
        // Root buttresses (flare > 0.48) decay over the lower trunk; anatomical branch collars
        // (flare <= 0.48) flare symmetrically and taper C1-smoothly over the first 16% of length.
        let is_collar = flare <= 0.48;
        let collar_t = (1.0 - t / 0.16).clamp(0.0, 1.0);
        let flare_env = if is_collar {
            flare * collar_t * collar_t * (3.0 - 2.0 * collar_t)
        } else {
            flare * (1.0 - t).powf(3.4)
        };
        for k in 0..n {
            let theta = TAU * k as f64 / n as f64;
            let lobe = (n_flutes as f64 * theta + twist * t).cos().max(0.0).powf(0.8);
            let flare_term = if is_collar {
                flare_env
            } else {
                flare_env * (0.42 + 0.58 * lobe)
            };
            // Gentle longitudinal bark fissure ridges (low axial warp to prevent horizontal ring bands)
            let warp = 0.22 * (sub_freq * theta - 1.5 * t).sin();
            let f1 = (furrow_freq * theta + twist * 0.85 * t + warp).sin();
            let f2 = (sub_freq * theta - twist * 0.40 * t + 1.05).cos();
            let furrow_term = furrow * (0.72 * f1 + 0.28 * f2);
            let scale = (1.0 + flare_term + furrow_term).max(0.45);
            let r = (base_r * scale).max(1.5);
            let mut p = fr.p(r * theta.cos(), r * theta.sin(), 0.0);
            if i == 0 && clamp_base {
                p[2] = pts[0][2];
            }
            verts.push(p);
        }
    }

    let uv_inv = 1.0 / UV_TILE_MM;

    for i in 0..m - 1 {
        let v0 = s[i] * uv_inv;
        let v1 = s[i + 1] * uv_inv;
        let c0 = ring_circ[i];
        let c1 = ring_circ[i + 1];
        for k in 0..n {
            let k1 = (k + 1) % n;
            let a = base_v + (i * n + k) as u32;
            let b = base_v + (i * n + k1) as u32;
            let c = base_v + ((i + 1) * n + k1) as u32;
            let d = base_v + ((i + 1) * n + k) as u32;
            let f0 = k as f64 / n as f64;
            let f1 = (k + 1) as f64 / n as f64;
            // Local-radius r(s) circumference U-coordinate scaling
            let u0_i = (c0 * f0) * uv_inv;
            let u1_i = (c0 * f1) * uv_inv;
            let u0_j = (c1 * f0) * uv_inv;
            let u1_j = (c1 * f1) * uv_inv;
            tris.push([a, b, c]);
            uvs.push([[u0_i, v0], [u1_i, v0], [u1_j, v1]]);
            tris.push([a, c, d]);
            uvs.push([[u0_i, v0], [u1_j, v1], [u0_j, v1]]);
        }
    }

    // Closed bottom cap (i = 0) and top cap (i = m - 1)
    for (i, is_top) in [(0usize, false), (m - 1, true)] {
        let fr = fs[i];
        let mut center = fr.o;
        if i == 0 && clamp_base {
            center[2] = pts[0][2];
        }
        let c_idx = verts.len() as u32;
        verts.push(center);
        let ring = base_v + (i * n) as u32;
        let flat_uv = |pt: V3| -> [f64; 2] {
            let d = sub(pt, center);
            [dot(d, fr.x) * uv_inv, dot(d, fr.y) * uv_inv]
        };
        for k in 0..n {
            let k1 = (k + 1) % n;
            let t = if is_top {
                [ring + k as u32, ring + k1 as u32, c_idx]
            } else {
                [ring + k1 as u32, ring + k as u32, c_idx]
            };
            tris.push(t);
            uvs.push(t.map(|idx| flat_uv(verts[idx as usize])));
        }
    }

    let pivot = pts[0];
    ensure_shell_outward(verts, tris, uvs, tri_start, pivot);
    Ok(())
}

/// Build a single validated closed branch `Part`.
#[allow(clippy::too_many_arguments)]
fn make_branch_part(
    name: &str,
    material: Material,
    pts: &[V3],
    radii: &[f64],
    flare: f64,
    flutes: usize,
    twist: f64,
    furrow: f64,
    sides: usize,
    flat_base: bool,
) -> Result<Part, String> {
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    let mut uvs = Vec::new();
    append_branch_shell(
        &mut verts, &mut tris, &mut uvs, pts, radii, flare, flutes, twist, furrow, sides, flat_base,
    )?;
    let part = Part { name: name.into(), material, v: verts, t: tris, uv: uvs };
    let faults = part.faults();
    if !faults.is_empty() {
        return Err(format!("{name}: {}", faults.join("; ")));
    }
    Ok(part)
}

/// Public fluted organic branch/trunk solid generator (`Z = 0` flat bottom when `pts[0]` is vertical).
#[allow(clippy::too_many_arguments)]
pub fn fluted_branch(
    name: &str,
    material: Material,
    pts: &[V3],
    radii: &[f64],
    flare: f64,
    flutes: usize,
    twist: f64,
    furrow: f64,
    sides: usize,
) -> Result<Part, String> {
    make_branch_part(name, material, pts, radii, flare, flutes, twist, furrow, sides, true)
}

/// Union a batch of touching closed wood solids via `crate::csg::merge()` into ONE continuous closed outer surface.
fn merge_wood_batch(name: &str, parts: Vec<Part>) -> Result<Part, String> {
    if parts.is_empty() {
        return Err(format!("{name}: empty wood batch"));
    }
    if parts.len() == 1 {
        return Ok(parts.into_iter().next().unwrap());
    }
    let (mut merged, not_merged, _seams) = csg::merge(parts);
    if !not_merged.is_empty() {
        // Retry incrementally via join for any pair that tripped batch tolerance
        if merged.len() == 1 {
            return Err(format!("{name}: unmerged wood parts: {not_merged:?}"));
        }
    }
    if merged.len() > 1 {
        // If two components intersect slightly below csg::merge's 0.01 threshold or hit fallback, try pairwise join
        merged.sort_by(|a, b| b.volume().total_cmp(&a.volume()));
        let mut acc = merged.remove(0);
        for p in merged {
            let ivol = csg::intersection_volume(&acc, &p)?;
            if ivol <= 1e-4 {
                return Err(format!(
                    "{name}: detached wood solid `{}` (intersection volume {ivol:.5} mm3 with `{}`)",
                    p.name, acc.name
                ));
            }
            acc = csg::join(&[acc, p])?;
        }
        acc.name = name.into();
        return Ok(acc);
    }
    let mut out = merged.into_iter().next().unwrap();
    out.name = name.into();
    Ok(out)
}

/// 2D triangle interior overlap check via Separating Axis Theorem (mirrors `mesh_check.py`'s `overlap2`).
fn tri2d_overlap_strict(a: [[f64; 2]; 3], b: [[f64; 2]; 3]) -> bool {
    for poly in [&a, &b] {
        for i in 0..3 {
            let p1 = poly[i];
            let p2 = poly[(i + 1) % 3];
            let nx = -(p2[1] - p1[1]);
            let ny = p2[0] - p1[0];
            let nl = nx.hypot(ny);
            if nl < 1e-12 {
                return true;
            }
            let (mut amin, mut amax) = (f64::MAX, f64::MIN);
            for q in &a {
                let pr = q[0] * nx + q[1] * ny;
                amin = amin.min(pr);
                amax = amax.max(pr);
            }
            let (mut bmin, mut bmax) = (f64::MAX, f64::MIN);
            for q in &b {
                let pr = q[0] * nx + q[1] * ny;
                bmin = bmin.min(pr);
                bmax = bmax.max(pr);
            }
            if amax.min(bmax) - amin.max(bmin) <= 1e-5 * nl {
                return false;
            }
        }
    }
    true
}

/// Partition a closed bark mesh into low-stretch (`<= 1.30 < 1.70`), strictly non-overlapping
/// planar UV charts so `uv_pack.py --own` packs clean islands with zero `smart_project` folds
/// and zero UV overlaps.
fn assign_clean_bark_uvs(p: &mut Part) {
    let n_tris = p.t.len();
    if n_tris == 0 {
        return;
    }
    let fnrm: Vec<V3> = p
        .t
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| p.v[i as usize]);
            unit(cross(sub(b, a), sub(c, a)))
        })
        .collect();
    let farea2: Vec<f64> = p
        .t
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| p.v[i as usize]);
            len(cross(sub(b, a), sub(c, a)))
        })
        .collect();

    let mut half_edge: HashMap<(u32, u32), usize> = HashMap::with_capacity(n_tris * 3);
    for (ti, t) in p.t.iter().enumerate() {
        for k in 0..3 {
            half_edge.insert((t[k], t[(k + 1) % 3]), ti);
        }
    }
    let mut adj: Vec<[Option<usize>; 3]> = vec![[None; 3]; n_tris];
    for (ti, t) in p.t.iter().enumerate() {
        for k in 0..3 {
            adj[ti][k] = half_edge.get(&(t[(k + 1) % 3], t[k])).copied();
        }
    }

    let mut order: Vec<usize> = (0..n_tris).collect();
    order.sort_by(|&a, &b| farea2[b].total_cmp(&farea2[a]));

    let mut assigned = vec![false; n_tris];
    let mut queue = VecDeque::new();
    let uv_inv = 1.0 / UV_TILE_MM;
    struct ChartData {
        tris: Vec<usize>,
        coords: Vec<[[f64; 2]; 3]>,
        u_min: f64,
        v_max: f64,
        w: f64,
        h: f64,
    }
    let mut charts: Vec<ChartData> = Vec::new();

    for seed in order {
        if assigned[seed] {
            continue;
        }
        let cz = fnrm[seed];
        let cx = side(cz);
        let cy = cross(cz, cx);
        let proj = |vi: u32| -> [f64; 2] {
            let v = p.v[vi as usize];
            [dot(v, cx), dot(v, cy)]
        };
        let det2 = |q: &[[f64; 2]; 3]| -> f64 {
            (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1])
        };

        let seed_2d = p.t[seed].map(proj);
        assigned[seed] = true;
        let mut chart_tris = vec![seed];
        let mut chart_2d = vec![seed_2d];
        queue.clear();
        queue.push_back(seed);

        while let Some(cur) = queue.pop_front() {
            if chart_tris.len() >= 128 {
                break;
            }
            for &nb_opt in &adj[cur] {
                if chart_tris.len() >= 128 {
                    break;
                }
                let Some(tj) = nb_opt else { continue };
                if assigned[tj] {
                    continue;
                }
                // Dot >= 0.78 caps UV stretch at 1 / 0.78 = 1.282 (< uv_pack's 1.7 threshold)
                if dot(fnrm[tj], cz) < 0.78 {
                    continue;
                }
                let cand = p.t[tj].map(proj);
                if det2(&cand) <= 1e-5 {
                    continue;
                }
                let overlaps = chart_2d.iter().any(|&ex| tri2d_overlap_strict(cand, ex));
                if overlaps {
                    continue;
                }
                assigned[tj] = true;
                chart_tris.push(tj);
                chart_2d.push(cand);
                queue.push_back(tj);
            }
        }

        let (mut u_min, mut u_max, mut v_min, mut v_max) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for q in &chart_2d {
            for pt in q {
                u_min = u_min.min(pt[0]);
                u_max = u_max.max(pt[0]);
                v_min = v_min.min(pt[1]);
                v_max = v_max.max(pt[1]);
            }
        }
        charts.push(ChartData {
            tris: chart_tris,
            coords: chart_2d,
            u_min,
            v_max,
            w: (u_max - u_min) * uv_inv,
            h: (v_max - v_min) * uv_inv,
        });
    }

    // Sort by height descending before shelf-packing so max UV coordinate stays <= ~4.5 (high f32 precision).
    charts.sort_by(|a, b| b.h.total_cmp(&a.h));
    let mut cur_u = 0.0_f64;
    let mut cur_v = 0.0_f64;
    let mut row_h = 0.0_f64;
    let row_max_w = 5.5_f64;
    let pad = 0.002_f64;
    for ch in charts {
        if cur_u > 0.0 && cur_u + ch.w > row_max_w {
            cur_u = 0.0;
            cur_v += row_h + pad;
            row_h = 0.0;
        }
        let off_u = cur_u;
        let off_v = cur_v;
        cur_u += ch.w + pad;
        row_h = row_h.max(ch.h);
        for (&ti, q) in ch.tris.iter().zip(&ch.coords) {
            // Flip V here so glTF export (1.0 - v) produces strictly positive UV winding (way = +1).
            p.uv[ti] = q.map(|pt| [(pt[0] - ch.u_min) * uv_inv + off_u, (ch.v_max - pt[1]) * uv_inv + off_v]);
        }
    }
}

fn bark_needle_height(p: &Part, t: [u32; 3]) -> (f64, usize) {
    let q = t.map(|i| p.v[i as usize]);
    let l = [0, 1, 2].map(|k| len(sub(q[(k + 1) % 3], q[k])));
    let k = (0..3).max_by(|&a, &b| l[a].total_cmp(&l[b])).unwrap();
    (len(cross(sub(q[1], q[0]), sub(q[2], q[0]))) / l[k].max(1e-12), k)
}

fn flip_bark_needles(p: &mut Part) {
    const MIN_HEIGHT_MM: f64 = 0.20;
    for _ in 0..12 {
        let mut edge: HashMap<(u32, u32), usize> = HashMap::with_capacity(p.t.len() * 3);
        let mut vert_tris: Vec<Vec<usize>> = vec![Vec::new(); p.v.len()];
        for (i, t) in p.t.iter().enumerate() {
            for k in 0..3 {
                edge.insert((t[k], t[(k + 1) % 3]), i);
                vert_tris[t[k] as usize].push(i);
            }
        }
        let mut touched = vec![false; p.t.len()];
        let mut any = false;
        for i in 0..p.t.len() {
            if touched[i] {
                continue;
            }
            let (h, k) = bark_needle_height(p, p.t[i]);
            if h >= MIN_HEIGHT_MM {
                continue;
            }
            let (a, b, c) = (p.t[i][k], p.t[i][(k + 1) % 3], p.t[i][(k + 2) % 3]);
            let Some(&j) = edge.get(&(b, a)) else { continue };
            if touched[j] || j == i {
                continue;
            }
            let Some(m) = (0..3).find(|&m| p.t[j][m] == b) else { continue };
            let d = p.t[j][(m + 2) % 3];
            if d == c || edge.contains_key(&(c, d)) || edge.contains_key(&(d, c)) {
                continue;
            }
            let new1 = [a, d, c];
            let new2 = [d, b, c];
            let new_min = bark_needle_height(p, new1).0.min(bark_needle_height(p, new2).0);
            let old_min = h.min(bark_needle_height(p, p.t[j]).0);
            if new_min <= old_min + 1e-4 {
                continue;
            }
            let nj_q = p.t[j].map(|vi| p.v[vi as usize]);
            let nj_n = unit(cross(sub(nj_q[1], nj_q[0]), sub(nj_q[2], nj_q[0])));
            let n1_q = new1.map(|vi| p.v[vi as usize]);
            let n1_n = unit(cross(sub(n1_q[1], n1_q[0]), sub(n1_q[2], n1_q[0])));
            let n2_q = new2.map(|vi| p.v[vi as usize]);
            let n2_n = unit(cross(sub(n2_q[1], n2_q[0]), sub(n2_q[2], n2_q[0])));
            let min_dot = if h < 0.02 { 0.35 } else { 0.65 };
            if dot(n1_n, nj_n) < min_dot || dot(n2_n, nj_n) < min_dot {
                continue;
            }
            p.t[i] = new1;
            p.t[j] = new2;
            touched[i] = true;
            touched[j] = true;
            any = true;
            for t in [new1, new2] {
                for kk in 0..3 {
                    edge.insert((t[kk], t[(kk + 1) % 3]), usize::MAX);
                }
            }
            for x in [a, b, c, d] {
                for &q in &vert_tris[x as usize] {
                    touched[q] = true;
                }
            }
        }
        if !any {
            break;
        }
    }
}

/// Remove microscopic boolean sliver triangles (`csg::decimate` + needle diagonal flips) and
/// assign non-overlapping low-stretch bark UV charts.
fn clean_bark_mesh_and_uvs(mut part: Part) -> Result<Part, String> {
    let orig_name = part.name.clone();
    for tol in [0.75, 0.45] {
        if let Ok(mut d) = csg::decimate(&part, tol) {
            d.name = orig_name.clone();
            if d.faults().is_empty()
                && d.connected_components().len() == 1
                && d.interior_or_non_manifold_check().is_none()
            {
                part = d;
                break;
            }
        }
    }
    let mut flipped = part.clone();
    flip_bark_needles(&mut flipped);
    if flipped.faults().is_empty()
        && flipped.connected_components().len() == 1
        && flipped.interior_or_non_manifold_check().is_none()
    {
        part = flipped;
    }
    assign_clean_bark_uvs(&mut part);
    let faults = part.faults();
    if !faults.is_empty() {
        return Err(format!("{}: {}", part.name, faults.join("; ")));
    }
    Ok(part)
}

/// Slice a closed trunk+roots solid cleanly at `Z = 0.0` so the entire base rests dead-flush on the ground plane.
fn cut_ground_z0(part: Part) -> Result<Part, String> {
    let (lo, hi) = part.bounds();
    if lo[2] >= -1e-4 {
        let mut out = part;
        for v in &mut out.v {
            if v[2].abs() < 1e-3 {
                v[2] = 0.0;
            }
        }
        return Ok(out);
    }
    let x0 = lo[0] - 200.0;
    let x1 = hi[0] + 200.0;
    let y0 = lo[1] - 200.0;
    let y1 = hi[1] + 200.0;
    let z0 = lo[2] - 250.0;
    let z1 = 0.0;
    let v: Vec<V3> = (0..8)
        .map(|i| [
            if i & 1 == 0 { x0 } else { x1 },
            if i & 2 == 0 { y0 } else { y1 },
            if i & 4 == 0 { z0 } else { z1 },
        ])
        .collect();
    let cutter = Part::from_tris(
        "ground_cut",
        part.material,
        v,
        vec![
            [0, 2, 1], [1, 2, 3],
            [4, 5, 6], [5, 7, 6],
            [0, 1, 4], [1, 5, 4],
            [2, 6, 3], [3, 6, 7],
            [0, 4, 2], [2, 4, 6],
            [1, 3, 5], [3, 7, 5],
        ],
    );
    let cf = cutter.faults();
    if !cf.is_empty() {
        return Err(format!("ground_cut internal fault: {}", cf.join("; ")));
    }
    let mut cut_part = csg::cut(&part, &[cutter])?;
    for v in &mut cut_part.v {
        if v[2] < 0.0 && v[2] > -0.05 {
            v[2] = 0.0;
        } else if v[2].abs() < 1e-4 {
            v[2] = 0.0;
        }
    }
    let faults = cut_part.faults();
    if !faults.is_empty() {
        return Err(format!("cut_ground_z0 {}: {}", cut_part.name, faults.join("; ")));
    }
    Ok(cut_part)
}

/// Append a single closed 8-triangle watertight folded 3D leaf or needle solid (6 vertices, 12 edges).
#[allow(clippy::too_many_arguments)]
pub fn append_leaf_3d(
    verts: &mut Vec<V3>,
    tris: &mut Vec<[u32; 3]>,
    uvs: &mut Vec<[[f64; 2]; 3]>,
    origin: V3,
    dir: V3,
    up_hint: V3,
    length: f64,
    width: f64,
    thickness: f64,
    dihedral_deg: f64,
    arch: f64,
    droop: f64,
) {
    let l = length.max(12.0);
    let hw = (width * 0.5).max(0.9);
    let ht = (thickness * 0.5).max(0.6);
    let fwd = unit(dir);
    let mut up_ref = up_hint;
    if dot(fwd, unit(up_ref)).abs() > 0.96 {
        up_ref = side(fwd);
    }
    let left = unit(cross(up_ref, fwd));
    let up = cross(fwd, left);

    let wing_z = hw * dihedral_deg.to_radians().sin();
    let mid_x = 0.44 * l;
    let spine_x = 0.46 * l;

    let locals: [[f64; 3]; 6] = [
        [0.0, 0.0, 0.0],
        [mid_x, hw, wing_z + arch * 0.35],
        [mid_x, -hw, wing_z + arch * 0.35],
        [l, 0.0, -droop],
        [spine_x, 0.0, arch + ht],
        [spine_x, 0.0, arch - ht],
    ];

    let uv_inv = 1.0 / UV_TILE_MM;
    let uv_top: [[f64; 2]; 6] = locals.map(|q| [q[0] * uv_inv, q[1] * uv_inv]);
    let u_shift = l * 1.15 * uv_inv;
    let uv_bot: [[f64; 2]; 6] = locals.map(|q| [q[0] * uv_inv + u_shift, -q[1] * uv_inv]);

    let base = verts.len() as u32;
    let tri_start = tris.len();
    for q in &locals {
        let wp = add(origin, add(mul(fwd, q[0]), add(mul(left, q[1]), mul(up, q[2]))));
        verts.push(wp);
    }

    const TOP_FACES: [[u32; 3]; 4] = [
        [0, 2, 4],
        [2, 3, 4],
        [0, 4, 1],
        [4, 3, 1],
    ];
    const BOT_FACES: [[u32; 3]; 4] = [
        [0, 5, 2],
        [2, 5, 3],
        [0, 1, 5],
        [5, 1, 3],
    ];
    for f in TOP_FACES {
        tris.push([base + f[0], base + f[1], base + f[2]]);
        uvs.push([uv_top[f[0] as usize], uv_top[f[1] as usize], uv_top[f[2] as usize]]);
    }
    for f in BOT_FACES {
        tris.push([base + f[0], base + f[1], base + f[2]]);
        uvs.push([uv_bot[f[0] as usize], uv_bot[f[1] as usize], uv_bot[f[2] as usize]]);
    }

    ensure_shell_outward(verts, tris, uvs, tri_start, origin);
}

/// Append a single closed watertight 3D broadleaf blade WITH an explicit modeled petiole stem.
///
/// The petiole connects from `origin` (seated inside the woody twig surface) over `petiole_len`
/// to the blade collar, followed by `stations` (2 or 3) cambered longitudinal blade stations with
/// dihedral V-lift and local midrib-aligned UVs (`Part.uv`), closing cleanly to an apex tip.
#[allow(clippy::too_many_arguments)]
pub fn append_broadleaf_3d(
    verts: &mut Vec<V3>,
    tris: &mut Vec<[u32; 3]>,
    uvs: &mut Vec<[[f64; 2]; 3]>,
    origin: V3,
    dir: V3,
    up_hint: V3,
    petiole_len: f64,
    blade_len: f64,
    width: f64,
    thickness: f64,
    dihedral_deg: f64,
    arch: f64,
    droop: f64,
    stations: usize,
) {
    let plen = petiole_len.clamp(8.0, 32.0);
    let blen = blade_len.clamp(45.0, 110.0);
    let hw_max = (width * 0.5).clamp(12.0, 48.0);
    let ht_max = (thickness * 0.5).clamp(1.1, 2.8);

    let fwd = unit(dir);
    let mut up_ref = up_hint;
    if dot(fwd, unit(up_ref)).abs() > 0.96 {
        up_ref = side(fwd);
    }
    let left = unit(cross(up_ref, fwd));
    let up = cross(fwd, left);

    let sin_dih = dihedral_deg.to_radians().sin();
    let blade_fracs: &[f64] = if stations >= 3 {
        &[0.24, 0.52, 0.80]
    } else {
        &[0.40, 0.76]
    };

    // Each ring has 4 local points: [top_midrib, right_margin, bot_midrib, left_margin]
    let mut rings: Vec<[[f64; 3]; 4]> = Vec::with_capacity(2 + blade_fracs.len());
    // Ring 0: petiole base (inside twig wood)
    rings.push([
        [0.0, 0.0, 1.3],
        [0.0, -1.5, 0.0],
        [0.0, 0.0, -1.3],
        [0.0, 1.5, 0.0],
    ]);
    // Ring 1: petiole-to-blade junction
    let jz = arch * 0.08;
    rings.push([
        [plen, 0.0, jz + 1.2],
        [plen, -1.8, jz + 0.3],
        [plen, 0.0, jz - 1.2],
        [plen, 1.8, jz + 0.3],
    ]);
    for &f in blade_fracs {
        let x = plen + blen * f;
        let w_prof = (std::f64::consts::PI * f.powf(0.75)).sin().max(0.24);
        let hw = (hw_max * w_prof).max(2.2);
        let ht = (ht_max * (0.75 + 0.25 * w_prof)).max(1.0);
        let z_mid = arch * (4.0 * f * (1.0 - f)) - droop * f * f;
        let wz = hw * sin_dih;
        rings.push([
            [x, 0.0, z_mid + ht],
            [x, -hw, z_mid + wz],
            [x, 0.0, z_mid - ht],
            [x, hw, z_mid + wz],
        ]);
    }
    let tip_local = [plen + blen, 0.0, arch * 0.05 - droop];

    let uv_inv = 1.0 / UV_TILE_MM;
    let total_l = plen + blen;
    let u_shift = total_l * 1.15 * uv_inv;

    let base = verts.len() as u32;
    let tri_start = tris.len();
    for ring in &rings {
        for q in ring {
            verts.push(add(origin, add(mul(fwd, q[0]), add(mul(left, q[1]), mul(up, q[2])))));
        }
    }
    let tip_idx = verts.len() as u32;
    verts.push(add(origin, add(mul(fwd, tip_local[0]), add(mul(left, tip_local[1]), mul(up, tip_local[2])))));

    let top_uv = |q: [f64; 3]| [q[0] * uv_inv, q[1] * uv_inv];
    let bot_uv = |q: [f64; 3]| [q[0] * uv_inv + u_shift, -q[1] * uv_inv];

    // Base cap closing petiole base (Ring 0) with strictly non-zero UV area
    let r0 = rings[0];
    tris.push([base + 0, base + 3, base + 2]);
    uvs.push([[0.0, 1.3 * uv_inv], [1.5 * uv_inv, 0.0], [0.0, -1.3 * uv_inv]]);
    tris.push([base + 0, base + 2, base + 1]);
    uvs.push([[0.0, 1.3 * uv_inv], [0.0, -1.3 * uv_inv], [-1.5 * uv_inv, 0.0]]);
    let _ = r0;

    // Longitudinal spans between consecutive rings
    for ri in 0..rings.len() - 1 {
        let a = base + (ri * 4) as u32;
        let b = base + ((ri + 1) * 4) as u32;
        let ra = rings[ri];
        let rb = rings[ri + 1];
        // Top-right face (0 -> 1) and top-left face (3 -> 0)
        for (k0, k1) in [(0usize, 1usize), (3, 0)] {
            let qa0 = a + k0 as u32;
            let qa1 = a + k1 as u32;
            let qb0 = b + k0 as u32;
            let qb1 = b + k1 as u32;
            tris.push([qa0, qa1, qb1]);
            uvs.push([top_uv(ra[k0]), top_uv(ra[k1]), top_uv(rb[k1])]);
            tris.push([qa0, qb1, qb0]);
            uvs.push([top_uv(ra[k0]), top_uv(rb[k1]), top_uv(rb[k0])]);
        }
        // Bottom-right face (1 -> 2) and bottom-left face (2 -> 3)
        for (k0, k1) in [(1usize, 2usize), (2, 3)] {
            let qa0 = a + k0 as u32;
            let qa1 = a + k1 as u32;
            let qb0 = b + k0 as u32;
            let qb1 = b + k1 as u32;
            tris.push([qa0, qa1, qb1]);
            uvs.push([bot_uv(ra[k0]), bot_uv(ra[k1]), bot_uv(rb[k1])]);
            tris.push([qa0, qb1, qb0]);
            uvs.push([bot_uv(ra[k0]), bot_uv(rb[k1]), bot_uv(rb[k0])]);
        }
    }

    // Apex tip pyramid closing the last ring
    let last_i = rings.len() - 1;
    let lb = base + (last_i * 4) as u32;
    let rl = rings[last_i];
    for (k0, k1, is_top) in [(0usize, 1usize, true), (3, 0, true), (1, 2, false), (2, 3, false)] {
        tris.push([lb + k0 as u32, lb + k1 as u32, tip_idx]);
        if is_top {
            uvs.push([top_uv(rl[k0]), top_uv(rl[k1]), top_uv(tip_local)]);
        } else {
            uvs.push([bot_uv(rl[k0]), bot_uv(rl[k1]), bot_uv(tip_local)]);
        }
    }

    ensure_shell_outward(verts, tris, uvs, tri_start, origin);
}

enum FoliageKind {
    Broadleaf {
        petiole_len: f64,
        stations: usize,
    },
    Needle,
}

/// Internal queued 3D leaf or conifer needle awaiting exposure-sorted material bucketing.
struct LeafSpec {
    origin: V3,
    dir: V3,
    up: V3,
    length: f64,
    width: f64,
    thickness: f64,
    dihedral_deg: f64,
    arch: f64,
    droop: f64,
    exposure: f64,
    kind: FoliageKind,
}

/// Check whether a 3D segment `[p0, p1]` intersects triangle `tri` (with tiny grazing pad).
fn seg_crosses_tri(p0: V3, p1: V3, tri: [V3; 3]) -> bool {
    let d = sub(p1, p0);
    let dl = len(d);
    if dl < 1e-12 {
        return false;
    }
    let dir = mul(d, 1.0 / dl);
    let p_start = sub(p0, mul(dir, 1e-3));
    if let Some(t) = touch::hit(p_start, dir, tri) {
        if t <= dl + 2e-3 {
            return true;
        }
    }
    false
}

/// Conservative triangle-triangle intersection test (catches edge-face crossings and coplanar overlaps).
fn tri_tri_crosses(a: [V3; 3], b: [V3; 3]) -> bool {
    let pad = 0.08;
    for k in 0..3 {
        let alo = a[0][k].min(a[1][k]).min(a[2][k]) - pad;
        let ahi = a[0][k].max(a[1][k]).max(a[2][k]) + pad;
        let blo = b[0][k].min(b[1][k]).min(b[2][k]);
        let bhi = b[0][k].max(b[1][k]).max(b[2][k]);
        if ahi < blo || bhi < alo {
            return false;
        }
    }
    for k in 0..3 {
        if seg_crosses_tri(a[k], a[(k + 1) % 3], b) || seg_crosses_tri(b[k], b[(k + 1) % 3], a) {
            return true;
        }
    }
    let na = cross(sub(a[1], a[0]), sub(a[2], a[0]));
    let nb = cross(sub(b[1], b[0]), sub(b[2], b[0]));
    let la = len(na);
    let lb = len(nb);
    if la > 1e-9 && lb > 1e-9 {
        let una = mul(na, 1.0 / la);
        let unb = mul(nb, 1.0 / lb);
        if len(cross(una, unb)) < 1e-3 && dot(sub(b[0], a[0]), una).abs() < 0.08 {
            let cx = side(una);
            let cy = cross(una, cx);
            let pa = a.map(|v| [dot(v, cx), dot(v, cy)]);
            let pb = b.map(|v| [dot(v, cx), dot(v, cy)]);
            if tri2d_overlap_strict(pa, pb) {
                return true;
            }
        }
    }
    false
}

struct PlacedShell {
    lo: V3,
    hi: V3,
    v: Vec<V3>,
    t: Vec<[u32; 3]>,
}

/// Spatial hash enforcing zero same-mesh triangle crossings across all placed leaves/needles.
struct FoliageColliderGrid {
    cell_mm: f64,
    items: Vec<PlacedShell>,
    cells: HashMap<[i32; 3], Vec<usize>>,
    seen_stamp: Vec<u32>,
    cur_stamp: u32,
}

impl FoliageColliderGrid {
    fn new(cell_mm: f64) -> Self {
        Self {
            cell_mm: cell_mm.max(20.0),
            items: Vec::new(),
            cells: HashMap::new(),
            seen_stamp: Vec::new(),
            cur_stamp: 0,
        }
    }

    fn cell_range(&self, lo: V3, hi: V3) -> ([i32; 3], [i32; 3]) {
        let c0 = [
            (lo[0] / self.cell_mm).floor() as i32,
            (lo[1] / self.cell_mm).floor() as i32,
            (lo[2] / self.cell_mm).floor() as i32,
        ];
        let c1 = [
            (hi[0] / self.cell_mm).floor() as i32,
            (hi[1] / self.cell_mm).floor() as i32,
            (hi[2] / self.cell_mm).floor() as i32,
        ];
        (c0, c1)
    }

    fn bounds_of(vs: &[V3]) -> (V3, V3) {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for &v in vs {
            for k in 0..3 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
            }
        }
        (lo, hi)
    }

    fn try_insert(&mut self, vs: Vec<V3>, ts: Vec<[u32; 3]>) -> bool {
        let (lo, hi) = Self::bounds_of(&vs);
        let pad = 0.20;
        let qlo = [lo[0] - pad, lo[1] - pad, lo[2] - pad];
        let qhi = [hi[0] + pad, hi[1] + pad, hi[2] + pad];
        let (c0, c1) = self.cell_range(qlo, qhi);

        self.cur_stamp = self.cur_stamp.wrapping_add(1);
        if self.cur_stamp == 0 {
            self.seen_stamp.fill(0);
            self.cur_stamp = 1;
        }
        let stamp = self.cur_stamp;

        for iz in c0[2]..=c1[2] {
            for iy in c0[1]..=c1[1] {
                for ix in c0[0]..=c1[0] {
                    let Some(list) = self.cells.get(&[ix, iy, iz]) else { continue };
                    for &idx in list {
                        if self.seen_stamp[idx] == stamp {
                            continue;
                        }
                        self.seen_stamp[idx] = stamp;
                        let other = &self.items[idx];
                        if qhi[0] < other.lo[0]
                            || qlo[0] > other.hi[0]
                            || qhi[1] < other.lo[1]
                            || qlo[1] > other.hi[1]
                            || qhi[2] < other.lo[2]
                            || qlo[2] > other.hi[2]
                        {
                            continue;
                        }
                        for ta_idx in &ts {
                            let ta = ta_idx.map(|k| vs[k as usize]);
                            for tb_idx in &other.t {
                                let tb = tb_idx.map(|k| other.v[k as usize]);
                                if tri_tri_crosses(ta, tb) {
                                    return false;
                                }
                            }
                        }
                    }
                }
            }
        }

        let id = self.items.len();
        self.items.push(PlacedShell { lo, hi, v: vs, t: ts });
        self.seen_stamp.push(0);
        let (ic0, ic1) = self.cell_range(lo, hi);
        for iz in ic0[2]..=ic1[2] {
            for iy in ic0[1]..=ic1[1] {
                for ix in ic0[0]..=ic1[0] {
                    self.cells.entry([ix, iy, iz]).or_default().push(id);
                }
            }
        }
        true
    }
}

fn spec_mesh(lf: &LeafSpec) -> (Vec<V3>, Vec<[u32; 3]>) {
    let mut v = Vec::new();
    let mut t = Vec::new();
    let mut uv = Vec::new();
    match lf.kind {
        FoliageKind::Broadleaf { petiole_len, stations } => {
            append_broadleaf_3d(
                &mut v, &mut t, &mut uv,
                lf.origin, lf.dir, lf.up,
                petiole_len, lf.length, lf.width, lf.thickness,
                lf.dihedral_deg, lf.arch, lf.droop, stations,
            );
        }
        FoliageKind::Needle => {
            append_leaf_3d(
                &mut v, &mut t, &mut uv,
                lf.origin, lf.dir, lf.up,
                lf.length, lf.width, lf.thickness,
                lf.dihedral_deg, lf.arch, lf.droop,
            );
        }
    }
    (v, t)
}

/// Rotate a direction vector around `axis` by `angle_rad`.
fn rotate_around(v: V3, axis: V3, angle_rad: f64) -> V3 {
    let k = unit(axis);
    let (s, c) = angle_rad.sin_cos();
    add(add(mul(v, c), mul(cross(k, v), s)), mul(k, dot(k, v) * (1.0 - c)))
}

/// Sort queued leaves/needles by transmittance exposure and split into 3 closed manifold `Part`s.
fn build_leaf_parts(
    mut specs: Vec<LeafSpec>,
    deep_name: &str,
    mid_name: &str,
    sun_name: &str,
    m_deep: Material,
    m_mid: Material,
    m_sun: Material,
) -> Result<Vec<Part>, String> {
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    specs.sort_by(|a, b| a.exposure.total_cmp(&b.exposure));
    let n = specs.len();
    let i_mid = (n as f64 * 0.28).round() as usize;
    let i_sun = (n as f64 * 0.70).round() as usize;

    let mut out = Vec::with_capacity(3);
    let slices = [
        (deep_name, m_deep, &specs[..i_mid.min(n)]),
        (mid_name, m_mid, &specs[i_mid.min(n)..i_sun.min(n)]),
        (sun_name, m_sun, &specs[i_sun.min(n)..]),
    ];
    for (pname, mat, group) in slices {
        if group.is_empty() {
            continue;
        }
        let mut verts = Vec::with_capacity(group.len() * 14);
        let mut tris = Vec::with_capacity(group.len() * 24);
        let mut uvs = Vec::with_capacity(group.len() * 24);
        for lf in group {
            match lf.kind {
                FoliageKind::Broadleaf { petiole_len, stations } => {
                    append_broadleaf_3d(
                        &mut verts, &mut tris, &mut uvs,
                        lf.origin, lf.dir, lf.up,
                        petiole_len, lf.length, lf.width, lf.thickness,
                        lf.dihedral_deg, lf.arch, lf.droop, stations,
                    );
                }
                FoliageKind::Needle => {
                    append_leaf_3d(
                        &mut verts, &mut tris, &mut uvs,
                        lf.origin, lf.dir, lf.up,
                        lf.length, lf.width, lf.thickness,
                        lf.dihedral_deg, lf.arch, lf.droop,
                    );
                }
            }
        }
        let part = Part { name: pname.into(), material: mat, v: verts, t: tris, uv: uvs };
        let faults = part.faults();
        if !faults.is_empty() {
            return Err(format!("{pname}: {}", faults.join("; ")));
        }
        out.push(part);
    }
    Ok(out)
}

/// Directional 3D canopy transmittance grid driving branch self-pruning, leaf placement, and `deep`/`mid`/`sun` sorting.
struct CanopyGrid {
    nx: usize,
    ny: usize,
    nz: usize,
    lo: V3,
    hi: V3,
    cell: V3,
    occ: Vec<f64>,
}

impl CanopyGrid {
    fn new(cr: f64, z_min: f64, z_max: f64) -> Self {
        let nx = 20usize;
        let ny = 20usize;
        let nz = 20usize;
        let r = cr * 1.35;
        let lo = [-r, -r, z_min];
        let hi = [r, r, z_max.max(z_min + 200.0)];
        let cell = [
            (hi[0] - lo[0]) / nx as f64,
            (hi[1] - lo[1]) / ny as f64,
            (hi[2] - lo[2]) / nz as f64,
        ];
        Self { nx, ny, nz, lo, hi, cell, occ: vec![0.0; nx * ny * nz] }
    }

    fn idx(&self, ix: usize, iy: usize, iz: usize) -> usize {
        (iz * self.ny + iy) * self.nx + ix
    }

    fn coords(&self, p: V3) -> Option<(usize, usize, usize)> {
        if p[0] < self.lo[0] || p[0] > self.hi[0] || p[1] < self.lo[1] || p[1] > self.hi[1] || p[2] < self.lo[2] || p[2] > self.hi[2] {
            return None;
        }
        let ix = (((p[0] - self.lo[0]) / self.cell[0]).floor() as usize).min(self.nx - 1);
        let iy = (((p[1] - self.lo[1]) / self.cell[1]).floor() as usize).min(self.ny - 1);
        let iz = (((p[2] - self.lo[2]) / self.cell[2]).floor() as usize).min(self.nz - 1);
        Some((ix, iy, iz))
    }

    fn deposit(&mut self, p: V3, weight: f64) {
        if let Some((ix, iy, iz)) = self.coords(p) {
            let id = self.idx(ix, iy, iz);
            self.occ[id] += weight;
        }
    }

    fn deposit_polyline(&mut self, pts: &[V3], weight_per_sample: f64) {
        for i in 0..pts.len().saturating_sub(1) {
            for k in 0..=3 {
                let p = lerp(pts[i], pts[i + 1], k as f64 / 3.0);
                self.deposit(p, weight_per_sample);
            }
        }
    }

    fn transmittance(&self, p: V3) -> f64 {
        let step = self.cell[0].min(self.cell[1]).min(self.cell[2]).max(40.0);
        let rays: [V3; 3] = [
            [0.0, 0.0, 1.0],
            unit([0.42, 0.32, 0.85]),
            unit([-0.35, 0.40, 0.85]),
        ];
        let mut t_sum = 0.0;
        for dir in rays {
            let mut optical_depth = 0.0;
            for s in 1..=9 {
                let q = add(p, mul(dir, step * s as f64));
                if let Some((ix, iy, iz)) = self.coords(q) {
                    optical_depth += self.occ[self.idx(ix, iy, iz)];
                } else {
                    break;
                }
            }
            t_sum += (-0.38 * optical_depth).exp();
        }
        (t_sum / 3.0).clamp(0.0, 1.0)
    }
}

/// Build an organic curved multi-segment branch polyline from `start` toward `az`, `elev_start`, curving to `elev_end`.
#[allow(clippy::too_many_arguments)]
fn build_curved_branch(
    start: V3,
    az: f64,
    length: f64,
    elev_start: f64,
    elev_mid: f64,
    elev_end: f64,
    r0: f64,
    r1: f64,
    segs: usize,
    sway: f64,
    rng: &mut Rng,
) -> (Vec<V3>, Vec<f64>) {
    let n = segs.max(2);
    let mut pts = Vec::with_capacity(n + 1);
    let mut radii = Vec::with_capacity(n + 1);
    let mut cur = start;
    pts.push(cur);
    radii.push(r0.max(1.5));
    let step = length / n as f64;
    let mut cur_az = az;
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let omt = 1.0 - t;
        let elev = omt * omt * elev_start + 2.0 * omt * t * elev_mid + t * t * elev_end;
        cur_az += rng.signed() * sway;
        let ce = elev.cos();
        let dir = [cur_az.cos() * ce, cur_az.sin() * ce, elev.sin()];
        cur = add(cur, mul(dir, step));
        pts.push(cur);
        let tr = r0 + (r1 - r0) * t.powf(0.82);
        radii.push(tr.max(1.5));
    }
    (pts, radii)
}

/// Build sculpted individual root buttresses that descend monotonically from inside the trunk past `Z = 0.0`.
fn build_root_buttresses(trunk_r: f64, n_roots: usize, rng: &mut Rng) -> Vec<(Vec<V3>, Vec<f64>)> {
    let mut roots = Vec::with_capacity(n_roots);
    let az0 = rng.range(0.0, TAU);
    for i in 0..n_roots {
        let az = az0 + TAU * i as f64 / n_roots as f64 + rng.signed() * 0.28;
        let az_mid = az + rng.signed() * 0.14;
        let az_tip = az_mid + rng.signed() * 0.16;
        let reach = trunk_r * rng.range(2.2, 3.4);
        let z_top = trunk_r * rng.range(1.3, 2.2);
        let r0 = (trunk_r * rng.range(0.46, 0.62)).max(12.0);
        let r_mid = (r0 * 0.64).max(8.0);
        let r_foot = (r0 * 0.36).max(5.0);
        let r_tip = (r0 * 0.18).max(3.0);

        let pts = vec![
            [0.0, 0.0, z_top],
            [reach * 0.28 * az.cos(), reach * 0.28 * az.sin(), z_top * 0.52],
            [reach * 0.64 * az_mid.cos(), reach * 0.64 * az_mid.sin(), trunk_r * 0.16],
            [reach * az_tip.cos(), reach * az_tip.sin(), -8.0],
        ];
        let rad = vec![r0, r_mid, r_foot, r_tip];
        roots.push((pts, rad));
    }
    roots
}

/// Compute pipe-model safe child radius given parent local radius and remaining area budget.
fn pipe_child_radius(r_parent: f64, area_used: &mut f64, target_frac: f64, r_min: f64) -> f64 {
    let p_area = r_parent * r_parent;
    let avail = (0.88 * p_area - *area_used).max(r_min * r_min);
    let desired = (r_parent * target_frac).powi(2).min(0.75 * p_area);
    let chosen_area = desired.min(avail).max(r_min * r_min);
    *area_used += chosen_area;
    chosen_area.sqrt().max(r_min)
}

/// Emit petiole-attached 3D broadleaf blades directly from explicit internode points along a woody twig,
/// rejecting any self-crossing placements via `FoliageColliderGrid`.
#[allow(clippy::too_many_arguments)]
fn emit_twig_broadleaves(
    out: &mut Vec<LeafSpec>,
    collider: &mut FoliageColliderGrid,
    pts: &[V3],
    radii: &[f64],
    count: usize,
    stations: usize,
    grid: &CanopyGrid,
    rng: &mut Rng,
) {
    if count == 0 {
        return;
    }
    let golden_angle = 2.399_963_229_728_653;
    let sun_dir = unit([0.42, 0.32, 0.85]);
    let az_base = rng.range(0.0, TAU);
    let n_cand = (count as f64 * 1.65).ceil() as usize;
    let mut order: Vec<usize> = (0..n_cand).collect();
    // Low-discrepancy Van der Corput order distributes leaves evenly from base all the way to twig tips.
    order.sort_by_key(|&k| k.reverse_bits());
    let mut accepted = 0usize;

    for i in order {
        if accepted >= count {
            break;
        }
        let t_node = 0.20 + 0.785 * (i as f64 + 0.35) / n_cand as f64;
        let (p_node, td, r_twig) = sample_polyline(pts, radii, t_node.clamp(0.16, 0.98));
        let u = side(td);
        let v = cross(td, u);

        let az = az_base + i as f64 * golden_angle + rng.signed() * 0.28;
        let radial = add(mul(u, az.cos()), mul(v, az.sin()));

        let embed_r = (r_twig * 0.25).min(r_twig - 1.0).max(0.0);
        let base_out = unit(add(mul(radial, 0.82), add(mul(td, 0.42), [0.0, 0.0, rng.range(-0.24, 0.52)])));
        let petiole_len = (r_twig * 0.90 + rng.range(14.0, 28.0)).clamp(12.0, 34.0);
        let blade_len_base = rng.range(65.0, 104.0);
        let blade_wid_ratio = rng.range(0.56, 0.72);
        let blade_thick = rng.range(2.4, 3.8);
        let dihedral = rng.range(18.0, 28.0);
        let roll = rng.signed() * 0.42;

        let trans = grid.transmittance(p_node);
        let mut chosen: Option<LeafSpec> = None;
        for (attempt, &(yaw_off, len_scale, pitch_off)) in [
            (0.0, 1.0, 0.0),
            (0.55, 0.95, 0.14),
            (-0.55, 0.95, -0.12),
            (1.15, 0.88, 0.22),
            (-1.15, 0.86, -0.18),
        ]
        .iter()
        .enumerate()
        {
            let mut out_dir = if attempt == 0 {
                base_out
            } else {
                unit(add(rotate_around(base_out, td, yaw_off), [0.0, 0.0, pitch_off]))
            };
            out_dir = unit(out_dir);
            let origin = add(p_node, mul(out_dir, embed_r));
            let blade_len = (blade_len_base * len_scale).clamp(58.0, 106.0);
            let blade_wid = blade_len * blade_wid_ratio;
            let arch = blade_len * 0.08;
            let droop = blade_len * 0.12;
            let up_hint = unit(add([0.0, 0.0, 1.0], mul(cross(out_dir, [0.0, 0.0, 1.0]), roll)));
            let sun_align = dot(out_dir, sun_dir) * 0.5 + 0.5;
            let exposure = 0.72 * trans + 0.28 * sun_align + rng.signed() * 0.06;

            let cand = LeafSpec {
                origin,
                dir: out_dir,
                up: up_hint,
                length: blade_len,
                width: blade_wid,
                thickness: blade_thick,
                dihedral_deg: dihedral,
                arch,
                droop,
                exposure,
                kind: FoliageKind::Broadleaf { petiole_len, stations },
            };
            let (vs, ts) = spec_mesh(&cand);
            if collider.try_insert(vs, ts) {
                chosen = Some(cand);
                break;
            }
        }
        if let Some(lf) = chosen {
            out.push(lf);
            accepted += 1;
        }
    }
}

/// Populate a woody conifer shootlet (`pts`, `radii` in `pine_bark`) with dense fanned 3D needle
/// bottle-brush tufts (`8.0–10.9 mm` wide, `46–84 mm` long) attached directly to the woody shootlet surface.
#[allow(clippy::too_many_arguments)]
pub fn append_conifer_branchlet(
    out_needles: &mut Vec<(V3, V3, V3, f64, f64, f64, f64, f64, f64, f64)>,
    pts: &[V3],
    radii: &[f64],
    count: usize,
    is_leader: bool,
    t_min: f64,
    t_max: f64,
    seed: u64,
) {
    if count == 0 || pts.len() < 2 {
        return;
    }
    let mut rng = Rng::new(seed);
    let golden = 2.399_963_229_728_653;
    let up_world = [0.0, 0.0, 1.0];
    let mut az = rng.range(0.0, TAU);
    let tuft_size = 4usize;
    let n_fascicles = (count + tuft_size - 1) / tuft_size;

    for fi in 0..n_fascicles {
        let frac = (fi as f64 + 0.5 + rng.signed() * 0.24) / n_fascicles as f64;
        let t = t_min + (t_max - t_min) * frac.clamp(0.0, 1.0);
        let (p, dir, r_b) = sample_polyline(pts, radii, t.clamp(0.04, 0.992));
        let lat_right = unit(cross(dir, if dir[2].abs() > 0.92 { [1.0, 0.0, 0.0] } else { up_world }));
        let lat_up = cross(lat_right, dir);

        let n_in_fasc = (count - fi * tuft_size).min(tuft_size);
        az += golden;
        for ni in 0..n_in_fasc {
            // Dense 4-blade bottle-brush whorl fanned radially around the shootlet node
            let sub_az = az + TAU * (ni as f64 / n_in_fasc.max(1) as f64) + rng.signed() * 0.22;
            let radial = add(mul(lat_right, sub_az.cos()), mul(lat_up, sub_az.sin()));
            let fan_angle = rng.range(30.0, 70.0_f64).to_radians();
            let out_vec = if is_leader {
                unit(add(mul(dir, rng.range(0.45, 0.72)), mul(radial, rng.range(0.68, 0.90))))
            } else {
                unit(add(mul(dir, fan_angle.cos()), add(mul(radial, fan_angle.sin()), mul(lat_up, rng.range(-0.08, 0.34)))))
            };

            // Seat needle base inside the woody shootlet surface with axial stagger so
            // individual needles never weld into wide multi-needle blobs in connected_components()
            let embed_r = (r_b * 0.25).min(r_b - 0.5).max(0.0);
            let axial_stagger = (ni as f64 - 1.5) * 0.75;
            let origin = add(p, add(mul(dir, axial_stagger), mul(out_vec, embed_r)));

            let needle_len = if is_leader {
                rng.range(38.0, 62.0)
            } else {
                rng.range(46.0, 82.0) * (1.06 - 0.18 * t)
            }.clamp(36.0, 84.0);
            let needle_wid = rng.range(6.8, 9.6);
            let needle_thick = rng.range(1.8, 2.6);
            let dihedral = rng.range(20.0, 32.0);
            let arch = needle_len * rng.range(0.024, 0.045);
            let droop = needle_len * rng.range(0.015, 0.038);
            let roll = rng.signed() * 0.55;
            let up_hint = unit(add(lat_up, mul(lat_right, roll)));

            out_needles.push((
                origin,
                out_vec,
                up_hint,
                needle_len,
                needle_wid,
                needle_thick,
                dihedral,
                arch,
                droop,
                t,
            ));
        }
    }
}

struct TwigNode {
    pts: Vec<V3>,
    radii: Vec<f64>,
    leaf_weight: f64,
}

struct BoughNode {
    pts: Vec<V3>,
    radii: Vec<f64>,
    twigs: Vec<TwigNode>,
    leaf_weight: f64,
}

struct LimbNode {
    pts: Vec<V3>,
    radii: Vec<f64>,
    boughs: Vec<BoughNode>,
    leaf_weight: f64,
}

struct DeciduousSkeleton {
    canopy_r: f64,
    trunk_pts: Vec<V3>,
    trunk_radii: Vec<f64>,
    flare: f64,
    twist: f64,
    roots: Vec<(Vec<V3>, Vec<f64>)>,
    limbs: Vec<LimbNode>,
    grid: CanopyGrid,
}

/// Smoothly arch upper-crown branch points so they stay strictly below `z_cap` without collapsing segments.
fn compress_crown_z(pts: &mut [V3], z_soft: f64, z_cap: f64) {
    let span = (z_cap - z_soft).max(40.0);
    for p in pts.iter_mut() {
        if p[2] > z_soft {
            let dz = p[2] - z_soft;
            p[2] = z_soft + span * (dz / (dz + span));
        }
    }
}

fn build_deciduous_skeleton(height: f64, canopy_r: f64, seed: u64) -> DeciduousSkeleton {
    let h = height.max(800.0);
    let cr = canopy_r.max(500.0);
    let mut rng = Rng::new(seed ^ 0xD1B5_4A32_D192_ED03);

    let trunk_r = (h * 0.044).min(cr * 0.17).max(65.0);
    let crown_z0 = h * rng.range(0.28, 0.36);
    let lean_az = rng.range(0.0, TAU);
    let lean_x = lean_az.cos() * trunk_r * rng.range(0.8, 1.7);
    let lean_y = lean_az.sin() * trunk_r * rng.range(0.8, 1.7);

    // Order 0 trunk flows continuously from Z=-8 through the central leader up to 0.955h (tapered to 3 mm, zero blunt stub!)
    let trunk_pts = vec![
        [0.0, 0.0, -8.0],
        [0.0, 0.0, trunk_r * 0.90],
        [lean_x * 0.28 + rng.signed() * trunk_r * 0.22, lean_y * 0.28 + rng.signed() * trunk_r * 0.22, h * 0.18],
        [lean_x * 0.65 + rng.signed() * trunk_r * 0.28, lean_y * 0.65 + rng.signed() * trunk_r * 0.28, h * 0.34],
        [lean_x * 0.88 + rng.signed() * trunk_r * 0.30, lean_y * 0.88 + rng.signed() * trunk_r * 0.30, h * 0.50],
        [lean_x * 0.76 + rng.signed() * trunk_r * 0.26, lean_y * 0.76 + rng.signed() * trunk_r * 0.26, h * 0.64],
        [lean_x * 0.54 + rng.signed() * trunk_r * 0.28, lean_y * 0.54 + rng.signed() * trunk_r * 0.28, h * 0.78],
        [lean_x * 0.36 + rng.signed() * trunk_r * 0.24, lean_y * 0.36 + rng.signed() * trunk_r * 0.24, h * 0.89],
        [lean_x * 0.26 + rng.signed() * trunk_r * 0.18, lean_y * 0.26 + rng.signed() * trunk_r * 0.18, h * 0.955],
    ];
    let trunk_radii = vec![
        trunk_r * 1.24,
        trunk_r * 0.96,
        trunk_r * 0.80,
        trunk_r * 0.66,
        trunk_r * 0.44,
        trunk_r * 0.25,
        trunk_r * 0.13,
        (trunk_r * 0.055).max(5.5),
        2.8,
    ];
    let flare = rng.range(0.92, 1.20);
    let twist = rng.range(0.30, 0.54) * if rng.next() > 0.5 { 1.0 } else { -1.0 };
    let roots = build_root_buttresses(trunk_r, 6, &mut rng);

    let mut grid = CanopyGrid::new(cr, crown_z0 * 0.75, h * 1.08);
    grid.deposit_polyline(&trunk_pts, 0.45);

    // Order 1 scaffold limbs: 6 wide-spreading lower/mid limbs + 3 upper-crown dome limbs along continuous trunk/leader
    let n_lower = 6usize;
    let n_upper = 3usize;
    let n_primary = n_lower + n_upper;
    let n_boughs_per_limb = 4usize;
    let n_twigs_per_bough = 5usize;
    let az_offset = rng.range(0.0, TAU);
    let mut limbs = Vec::with_capacity(n_primary);

    for i in 0..n_primary {
        let is_upper = i >= n_lower;
        let z_attach = if is_upper {
            let ui = (i - n_lower) as f64 / (n_upper - 1).max(1) as f64;
            h * (0.65 + 0.20 * ui) + rng.signed() * h * 0.015
        } else {
            let li = i as f64 / (n_lower - 1).max(1) as f64;
            h * (0.32 + 0.29 * li) + rng.signed() * h * 0.015
        };
        let (p_trunk, _t_dir, r_parent) = sample_polyline_by_z(&trunk_pts, &trunk_radii, z_attach);
        let az = if is_upper {
            az_offset + 0.55 + TAU * (i - n_lower) as f64 / n_upper as f64 + rng.signed() * 0.35
        } else {
            az_offset + TAU * i as f64 / n_lower as f64 + rng.signed() * 0.30
        };
        let split_from_vert = if is_upper {
            rng.range(36.0, 56.0_f64).to_radians()
        } else {
            rng.range(54.0, 78.0_f64).to_radians()
        };
        let elev_start = (std::f64::consts::FRAC_PI_2 - split_from_vert).max(0.18);
        let elev_mid = elev_start + rng.range(-0.04, 0.16);
        let elev_end = elev_start + rng.range(0.06, 0.26);

        let reach = if is_upper {
            cr * rng.range(0.42, 0.66)
        } else {
            cr * rng.range(0.84, 1.06) * (1.06 - 0.16 * (z_attach / h))
        };
        let mut node_area = 0.0;
        let r0 = pipe_child_radius(r_parent, &mut node_area, if is_upper { 0.62 } else { 0.56 }, 6.0)
            .min(r_parent * 0.78);
        let r1 = (r0 * 0.20).max(3.2);
        let (mut l_pts, l_rad) = build_curved_branch(
            p_trunk, az, reach,
            elev_start, elev_mid, elev_end,
            r0, r1, 5, 0.16, &mut rng,
        );
        // Embed base slightly back into trunk core and keep crown dome within target height
        let d0 = unit(sub(l_pts[1], l_pts[0]));
        l_pts[0] = sub(l_pts[0], mul(d0, (r_parent * 0.30).clamp(3.0, 16.0)));
        compress_crown_z(&mut l_pts[1..], h * 0.85, h * 0.972);
        grid.deposit_polyline(&l_pts, 0.45);

        let side_sign = if i % 2 == 0 { 1.0 } else { -1.0 };
        let mut limb_area_used = 0.0;
        let n_boughs = if is_upper { 3 } else { n_boughs_per_limb };
        let mut boughs = Vec::with_capacity(n_boughs);

        for j in 0..n_boughs {
            let bt = (0.28 + 0.60 * (j as f64 / (n_boughs - 1).max(1) as f64) + rng.signed() * 0.04).clamp(0.24, 0.90);
            let (p_limb, dir_limb, r_limb) = sample_polyline(&l_pts, &l_rad, bt);
            let base_az = dir_limb[1].atan2(dir_limb[0]);
            let fork_dir = if j == n_boughs - 1 {
                rng.signed() * 0.34
            } else {
                side_sign * (if j % 2 == 0 { 1.0 } else { -1.0 }) * rng.range(0.55, 1.05)
            };
            let b_az = base_az + fork_dir;
            let b_len = cr * (if is_upper { rng.range(0.22, 0.36) } else { rng.range(0.32, 0.50) }) * (1.0 - 0.18 * bt);
            let base_elev = dir_limb[2].clamp(-0.85, 0.85).asin();
            let b_r0 = pipe_child_radius(r_limb, &mut limb_area_used, 0.58, 4.0).min(r_limb * 0.78);
            let b_r1 = (b_r0 * 0.22).max(2.4);
            let (mut b_pts, b_rad) = build_curved_branch(
                p_limb, b_az, b_len,
                base_elev + rng.range(-0.16, 0.24),
                base_elev + rng.range(-0.06, 0.30),
                base_elev + rng.range(0.04, 0.38),
                b_r0, b_r1, 4, 0.20, &mut rng,
            );
            let bd0 = unit(sub(b_pts[1], b_pts[0]));
            b_pts[0] = sub(b_pts[0], mul(bd0, (r_limb * 0.28).clamp(2.5, 11.0)));
            compress_crown_z(&mut b_pts[1..], h * 0.85, h * 0.972);
            grid.deposit_polyline(&b_pts, 0.50);

            let mut bough_area_used = 0.0;
            let n_twigs = if is_upper { 4 } else { n_twigs_per_bough };
            let mut twigs = Vec::with_capacity(n_twigs);
            for k in 0..n_twigs {
                let tt = (0.28 + 0.62 * (k as f64 / (n_twigs - 1).max(1) as f64) + rng.signed() * 0.04).clamp(0.24, 0.90);
                let (p_bough, dir_bough, r_bough) = sample_polyline(&b_pts, &b_rad, tt);
                let tw_az = dir_bough[1].atan2(dir_bough[0]) + (if k % 2 == 0 { 1.0 } else { -1.0 }) * rng.range(0.42, 1.02);
                let tw_elev = dir_bough[2].clamp(-0.82, 0.82).asin() + rng.range(-0.18, 0.42);
                let tw_len = cr * rng.range(0.18, 0.30);
                let tw_r0 = pipe_child_radius(r_bough, &mut bough_area_used, 0.54, 2.5).min(r_bough * 0.76);
                let tw_r1 = (tw_r0 * 0.36).max(1.8);
                let (mut tw_pts, tw_rad) = build_curved_branch(
                    p_bough, tw_az, tw_len,
                    tw_elev, tw_elev + rng.range(-0.04, 0.16), tw_elev + rng.range(0.02, 0.24),
                    tw_r0, tw_r1, 2, 0.14, &mut rng,
                );
                let td0 = unit(sub(tw_pts[1], tw_pts[0]));
                tw_pts[0] = sub(tw_pts[0], mul(td0, (r_bough * 0.28).clamp(2.0, 6.5)));
                compress_crown_z(&mut tw_pts[1..], h * 0.85, h * 0.972);

                let tip = *tw_pts.last().unwrap();
                let trans = grid.transmittance(tip);
                if k == 0 && trans < 0.05 && tip[0].hypot(tip[1]) < cr * 0.22 {
                    continue;
                }
                grid.deposit_polyline(&tw_pts, 0.75);
                let is_outer = k >= n_twigs - 2 || tip[0].hypot(tip[1]) > cr * 0.45 || is_upper;
                twigs.push((is_outer, TwigNode {
                    pts: tw_pts,
                    radii: tw_rad,
                    leaf_weight: (2.1 + 1.4 * trans) * if is_upper { 1.25 } else { 1.0 },
                }));
            }
            // Order outer silhouette twigs first so LOD subsampling preserves crown silhouette
            twigs.sort_by_key(|(outer, _)| std::cmp::Reverse(*outer));
            let twigs: Vec<TwigNode> = twigs.into_iter().map(|(_, t)| t).collect();

            let btip = *b_pts.last().unwrap();
            let btrans = grid.transmittance(btip);
            grid.deposit(btip, 0.6);
            boughs.push(BoughNode {
                pts: b_pts,
                radii: b_rad,
                twigs,
                leaf_weight: (0.95 + 0.70 * btrans) * if is_upper { 1.2 } else { 1.0 },
            });
        }

        let ltip = *l_pts.last().unwrap();
        let ltrans = grid.transmittance(ltip);
        limbs.push(LimbNode {
            pts: l_pts,
            radii: l_rad,
            boughs,
            leaf_weight: 0.25 + 0.25 * ltrans,
        });
    }

    DeciduousSkeleton {
        canopy_r: cr,
        trunk_pts,
        trunk_radii,
        flare,
        twist,
        roots,
        limbs,
        grid,
    }
}

/// Pure-Rust photorealistic asymmetric deciduous tree with one continuous closed woody outer surface
/// and zero detached leaves (every blade grows via a modeled petiole from an explicit twig node).
#[allow(clippy::too_many_arguments)]
pub fn realistic_deciduous_tree(
    name: &str,
    m_bark: Material,
    m_leaf_deep: Material,
    m_leaf_mid: Material,
    m_leaf_sun: Material,
    height: f64,
    canopy_r: f64,
    detail: i32,
    seed: u64,
) -> Result<Vec<Part>, String> {
    let skel = build_deciduous_skeleton(height, canopy_r, seed);
    let mut rng = Rng::new(seed ^ 0xA5A5_5A5A_1234_9876);

    let (bark_sides, limb_sides, bough_sides, twig_sides, leaf_stations, axial_step, lod_leaf_scale) = if detail >= 2 {
        (32usize, 14usize, 8usize, 5usize, 3usize, 115.0, 1.0)
    } else if detail == 1 {
        (20usize, 10usize, 7usize, 5usize, 2usize, 175.0, 0.56)
    } else {
        (14usize, 8usize, 6usize, 5usize, 2usize, 260.0, 0.28)
    };

    // Scale leaf count with canopy_r^2 (~5,600–6,000 attached hero leaves at cr=2000) while keeping 68–106 mm blade size
    let cr_scale = (skel.canopy_r / 2000.0).clamp(0.40, 2.20);
    let target_leaves = ((6000.0 * cr_scale * cr_scale * lod_leaf_scale).round() as usize).clamp(650, 7400);

    let mut leaf_hosts: Vec<(&[V3], &[f64], f64)> = Vec::new();

    // 1. Continuous trunk+leader + sculpted root buttresses -> base solid sliced flat at Z = 0.0
    let mut base_parts = Vec::with_capacity(1 + skel.roots.len());
    let (tp_ad, tr_ad) = resample_branch_adaptive(&skel.trunk_pts, &skel.trunk_radii, axial_step, 2);
    base_parts.push(make_branch_part(
        "trunk", m_bark, &tp_ad, &tr_ad, skel.flare, 6, skel.twist * 0.55, 0.022, bark_sides, false,
    )?);
    for (ri, (rp, rr)) in skel.roots.iter().enumerate() {
        let (rp_ad, rr_ad) = resample_branch_adaptive(rp, rr, axial_step, 2);
        base_parts.push(make_branch_part(
            &format!("root_{ri}"), m_bark, &rp_ad, &rr_ad, 0.32, 3, 0.0, 0.018, (bark_sides / 2).max(8), false,
        )?);
    }
    // Leaf host only along upper leader portion (0.64h..0.955h) so lower trunk stays clean bark
    leaf_hosts.push((&skel.trunk_pts[5..], &skel.trunk_radii[5..], 2.2));

    let trunk_base = cut_ground_z0(merge_wood_batch("trunk_base", base_parts)?)?;

    // 2. Primary limbs + boughs + detail-filtered twigs merged per limb, then merged into trunk_base
    let mut limb_merged_parts = Vec::with_capacity(1 + skel.limbs.len());
    limb_merged_parts.push(trunk_base);

    for (li, limb) in skel.limbs.iter().enumerate() {
        let mut group = Vec::with_capacity(1 + limb.boughs.len() * 5);
        let (lp_ad, lr_ad) = resample_branch_adaptive(&limb.pts, &limb.radii, axial_step, 2);
        group.push(make_branch_part(
            &format!("limb_{li}"), m_bark, &lp_ad, &lr_ad, 0.34, 4, rng.signed() * 0.20, 0.016, limb_sides, false,
        )?);
        leaf_hosts.push((&limb.pts, &limb.radii, limb.leaf_weight));

        for (bi, bough) in limb.boughs.iter().enumerate() {
            let (bp_ad, br_ad) = resample_branch_adaptive(&bough.pts, &bough.radii, axial_step, 2);
            group.push(make_branch_part(
                &format!("bough_{li}_{bi}"), m_bark, &bp_ad, &br_ad, 0.32, 3, 0.0, 0.010, bough_sides, false,
            )?);
            leaf_hosts.push((&bough.pts, &bough.radii, bough.leaf_weight));

            // Keep outer/high-transmittance twigs first across LODs
            let keep_twigs = if detail >= 2 {
                bough.twigs.len()
            } else if detail == 1 {
                (bough.twigs.len() * 2 + 2) / 3
            } else {
                usize::from(!bough.twigs.is_empty())
            };
            for (ti, twig) in bough.twigs.iter().take(keep_twigs).enumerate() {
                let (twp_ad, twr_ad) = resample_branch_adaptive(&twig.pts, &twig.radii, axial_step, 2);
                group.push(make_branch_part(
                    &format!("twig_{li}_{bi}_{ti}"), m_bark, &twp_ad, &twr_ad, 0.24, 3, 0.0, 0.0, twig_sides, false,
                )?);
                leaf_hosts.push((&twig.pts, &twig.radii, twig.leaf_weight));
            }
        }
        limb_merged_parts.push(merge_wood_batch(&format!("limb_grp_{li}"), group)?);
    }

    let bark_part = clean_bark_mesh_and_uvs(merge_wood_batch(&format!("{name}_bark"), limb_merged_parts)?)?;

    let w_sum: f64 = leaf_hosts.iter().map(|h| h.2).sum::<f64>().max(1.0);
    let mut leaf_specs = Vec::with_capacity(target_leaves + 32);
    let mut leaf_collider = FoliageColliderGrid::new(95.0);
    for &(pts, rad, w) in &leaf_hosts {
        let count = ((target_leaves as f64 * w / w_sum).round() as usize).max(4);
        emit_twig_broadleaves(&mut leaf_specs, &mut leaf_collider, pts, rad, count, leaf_stations, &skel.grid, &mut rng);
    }

    let mut parts = Vec::with_capacity(4);
    parts.push(bark_part);
    parts.extend(build_leaf_parts(
        leaf_specs,
        &format!("{name}_leaves_deep"),
        &format!("{name}_leaves_mid"),
        &format!("{name}_leaves_sun"),
        m_leaf_deep,
        m_leaf_mid,
        m_leaf_sun,
    )?);
    Ok(parts)
}

struct ConiferShoot {
    pts: Vec<V3>,
    radii: Vec<f64>,
    weight: f64,
}

struct ConiferBough {
    pts: Vec<V3>,
    radii: Vec<f64>,
    laterals: Vec<ConiferShoot>,
    weight: f64,
}

struct ConiferSkeleton {
    height: f64,
    crown_z0: f64,
    trunk_pts: Vec<V3>,
    trunk_radii: Vec<f64>,
    flare: f64,
    twist: f64,
    roots: Vec<(Vec<V3>, Vec<f64>)>,
    boughs: Vec<ConiferBough>,
    grid: CanopyGrid,
}

fn build_conifer_skeleton(height: f64, canopy_r: f64, seed: u64) -> ConiferSkeleton {
    let h = height.max(900.0);
    let cr = canopy_r.max(450.0);
    let mut rng = Rng::new(seed ^ 0x94D0_49BB_1331_11EB);

    let trunk_r = (h * 0.038).min(cr * 0.16).max(58.0);
    let crown_z0 = h * 0.18;
    let sway_az = rng.range(0.0, TAU);
    let sway_amp = trunk_r * rng.range(0.35, 1.0);

    // Tall fluted tapering trunk extending ALL THE WAY to z = h (complete woody leader support!)
    let trunk_pts = vec![
        [0.0, 0.0, -8.0],
        [0.0, 0.0, trunk_r * 0.85],
        [sway_az.cos() * sway_amp * 0.35, sway_az.sin() * sway_amp * 0.35, h * 0.28],
        [sway_az.cos() * sway_amp * 0.72 + rng.signed() * trunk_r * 0.16, sway_az.sin() * sway_amp * 0.72, h * 0.56],
        [sway_az.cos() * sway_amp * 0.40, sway_az.sin() * sway_amp * 0.40 + rng.signed() * trunk_r * 0.14, h * 0.82],
        [rng.signed() * trunk_r * 0.10, rng.signed() * trunk_r * 0.10, h * 0.94],
        [0.0, 0.0, h],
    ];
    let trunk_radii = vec![
        trunk_r * 1.14,
        trunk_r * 0.96,
        trunk_r * 0.72,
        trunk_r * 0.48,
        trunk_r * 0.24,
        9.0,
        4.0,
    ];
    let flare = rng.range(0.68, 0.88);
    let twist = rng.signed() * 0.35;
    let roots = build_root_buttresses(trunk_r, 6, &mut rng);

    let mut grid = CanopyGrid::new(cr, crown_z0 * 0.75, h * 1.05);
    grid.deposit_polyline(&trunk_pts, 0.40);

    let n_whorls = 14usize;
    let golden_az = 2.399_963_229_728_653;
    let mut az_spin = rng.range(0.0, TAU);
    let mut boughs = Vec::new();

    for wi in 0..n_whorls {
        let wt = wi as f64 / (n_whorls - 1).max(1) as f64;
        // Exact elevation placement using sample_polyline_by_z (whorl 1 at ~0.18 * h)
        let z_attach = (h * (0.18 + 0.77 * wt) + rng.signed() * h * 0.010).clamp(h * 0.16, h * 0.95);
        let (p_trunk, _, r_trunk) = sample_polyline_by_z(&trunk_pts, &trunk_radii, z_attach);

        let n_br = if wt < 0.42 { 6 } else if wt < 0.78 { 5 } else { 4 };
        let env_len = cr * (1.0 - wt.powf(0.90) * 0.82);
        // Smooth spruce/fir branch sweep: gentle downward sag under weight -> upturned live terminal shoot
        let elev_base_start = -0.26 + wt * 0.62;
        let elev_base_mid = -0.34 + wt * 0.72;
        let elev_base_end = 0.16 + wt * 0.56;

        az_spin += golden_az;
        let mut whorl_area_used = 0.0;
        for bi in 0..n_br {
            let az = az_spin + TAU * bi as f64 / n_br as f64 + rng.signed() * 0.28;
            let b_len = (env_len * rng.range(0.86, 1.14)).max(130.0);
            let b_r0 = pipe_child_radius(r_trunk, &mut whorl_area_used, 0.28, 4.5).min(r_trunk * 0.62);
            // Taper smoothly all the way down to a ~3 mm live tip (no blunt cylindrical cutoffs!)
            let b_r1 = (b_r0 * 0.10).clamp(2.5, 3.8);
            let min_elev = -((p_trunk[2] * 0.65) / b_len).clamp(0.0, 0.90).asin();
            let es = (elev_base_start + rng.signed() * 0.08).max(min_elev);
            let em = (elev_base_mid + rng.signed() * 0.08).max(min_elev * 0.85);
            let ee = (elev_base_end + rng.signed() * 0.10).max(0.12);

            let (mut bp, br) = build_curved_branch(
                p_trunk, az, b_len, es, em, ee, b_r0, b_r1, 5, 0.08, &mut rng,
            );
            let d0 = unit(sub(bp[1], bp[0]));
            bp[0] = sub(bp[0], mul(d0, (r_trunk * 0.22).clamp(2.0, 10.0)));
            grid.deposit_polyline(&bp, 0.50);

            // Feathered secondary & tertiary lateral branchlets along outer ~70% of each bough
            let n_pairs = if wt < 0.58 { 3 } else if wt < 0.85 { 2 } else { 1 };
            let n_lat = n_pairs * 2;
            let mut tier1_laterals = Vec::with_capacity(n_lat);
            let mut tier2_laterals = Vec::new();
            let mut bough_area_used = 0.0;
            for li in 0..n_lat {
                let pair_idx = li / 2;
                let side_s = if li % 2 == 0 { 1.0 } else { -1.0 };
                let lt = (0.28 + 0.60 * (pair_idx as f64 / n_pairs.max(1) as f64) + rng.range(0.0, 0.06)).clamp(0.24, 0.88);
                let (lp, ld, lr) = sample_polyline(&bp, &br, lt);
                let fan_yaw = rng.range(40.0, 58.0_f64).to_radians();
                let laz = ld[1].atan2(ld[0]) + side_s * fan_yaw;
                let l_len = b_len * rng.range(0.30, 0.44) * (1.06 - 0.40 * lt);
                let l_min_elev = -((lp[2] * 0.65) / l_len.max(1.0)).clamp(0.0, 0.90).asin();
                let lelev = (ld[2].clamp(-0.85, 0.85).asin() + rng.range(-0.08, 0.14)).max(l_min_elev);
                let l_r0 = pipe_child_radius(lr, &mut bough_area_used, 0.48, 2.4).min(lr * 0.72);
                let l_r1 = (l_r0 * 0.25).clamp(1.6, 2.4);
                let (mut sub_p, sub_r) = build_curved_branch(
                    lp, laz, l_len, lelev, lelev + 0.05, lelev + 0.14,
                    l_r0, l_r1, 3, 0.06, &mut rng,
                );
                let sd0 = unit(sub(sub_p[1], sub_p[0]));
                sub_p[0] = sub(sub_p[0], mul(sd0, (lr * 0.22).clamp(1.5, 4.5)));

                let tip = *sub_p.last().unwrap();
                let trans = grid.transmittance(tip);
                if trans >= 0.04 {
                    grid.deposit_polyline(&sub_p, 0.50);
                    // Tertiary feathered sub-shootlets along long lower lateral branchlets
                    if wt < 0.48 && pair_idx < 2 && l_len > 190.0 {
                        let mut lat_area = 0.0;
                        for ti in 0..2 {
                            let s2 = if ti == 0 { 1.0 } else { -1.0 };
                            let (sp, sd, sr) = sample_polyline(&sub_p, &sub_r, 0.40 + 0.26 * ti as f64);
                            let saz = sd[1].atan2(sd[0]) + s2 * rng.range(38.0, 52.0_f64).to_radians();
                            let slen = (l_len * rng.range(0.36, 0.50)).max(70.0);
                            let selev = (sd[2].clamp(-0.8, 0.8).asin() + rng.range(-0.04, 0.14)).max(l_min_elev);
                            let sr0 = pipe_child_radius(sr, &mut lat_area, 0.55, 1.8).min(sr * 0.78).max(1.6);
                            let (mut s2_p, s2_r) = build_curved_branch(
                                sp, saz, slen, selev, selev + 0.05, selev + 0.12,
                                sr0, 1.5, 2, 0.05, &mut rng,
                            );
                            let sd2 = unit(sub(s2_p[1], s2_p[0]));
                            s2_p[0] = sub(s2_p[0], mul(sd2, (sr * 0.22).clamp(1.2, 3.5)));
                            tier2_laterals.push(ConiferShoot {
                                pts: s2_p,
                                radii: s2_r,
                                weight: slen * 1.10,
                            });
                        }
                    }
                    tier1_laterals.push(ConiferShoot {
                        pts: sub_p,
                        radii: sub_r,
                        weight: l_len * (0.90 + 0.55 * trans),
                    });
                }
            }
            let mut laterals = tier1_laterals;
            laterals.extend(tier2_laterals);
            boughs.push(ConiferBough {
                pts: bp,
                radii: br,
                laterals,
                weight: b_len.max(cr * 0.24),
            });
        }
    }

    ConiferSkeleton {
        height: h,
        crown_z0,
        trunk_pts,
        trunk_radii,
        flare,
        twist,
        roots,
        boughs,
        grid,
    }
}

/// Pure-Rust photorealistic asymmetric conifer/spruce tree with one continuous closed woody
/// surface, exact `sample_polyline_by_z` whorls, complete woody leader to `h`, and dense fanned
/// 3D needle fascicles (`2.5–4.5 mm` wide, `25–55 mm` long) attached directly to woody shootlets.
#[allow(clippy::too_many_arguments)]
pub fn realistic_conifer_tree(
    name: &str,
    m_bark: Material,
    m_needle_deep: Material,
    m_needle_mid: Material,
    m_needle_tip: Material,
    height: f64,
    canopy_r: f64,
    detail: i32,
    seed: u64,
) -> Result<Vec<Part>, String> {
    let skel = build_conifer_skeleton(height, canopy_r, seed);
    let mut rng = Rng::new(seed ^ 0x5555_AAAA_3333_7777);

    let (bark_sides, bough_sides, twig_sides, max_lat_per_bough, axial_step, target_needles) = if detail >= 2 {
        (32usize, 10usize, 6usize, usize::MAX, 110.0, 18000usize)
    } else if detail == 1 {
        (20usize, 8usize, 5usize, 6usize, 170.0, 8400usize)
    } else {
        (14usize, 6usize, 5usize, 4usize, 250.0, 3400usize)
    };

    // 1. Trunk + sculpted root buttresses -> sliced flat at Z = 0.0
    let mut base_parts = Vec::with_capacity(1 + skel.roots.len());
    let (tp_ad, tr_ad) = resample_branch_adaptive(&skel.trunk_pts, &skel.trunk_radii, axial_step, 2);
    base_parts.push(make_branch_part(
        "pine_trunk", m_bark, &tp_ad, &tr_ad, skel.flare, 6, skel.twist * 0.55, 0.022, bark_sides, false,
    )?);
    for (ri, (rp, rr)) in skel.roots.iter().enumerate() {
        let (rp_ad, rr_ad) = resample_branch_adaptive(rp, rr, axial_step, 2);
        base_parts.push(make_branch_part(
            &format!("pine_root_{ri}"), m_bark, &rp_ad, &rr_ad, 0.28, 3, 0.0, 0.016, (bark_sides / 2).max(8), false,
        )?);
    }
    let mut trunk_acc = cut_ground_z0(merge_wood_batch("pine_trunk_base", base_parts)?)?;

    // 2. Build merged boughs (bough + its lateral woody shootlets) and merge into trunk in batches <= 16
    let mut merged_boughs = Vec::with_capacity(skel.boughs.len());
    let mut shoot_hosts: Vec<(&[V3], &[f64], f64, bool, bool)> = Vec::new();

    for (bi, bough) in skel.boughs.iter().enumerate() {
        let mut group = Vec::with_capacity(1 + bough.laterals.len());
        let (bp_ad, br_ad) = resample_branch_adaptive(&bough.pts, &bough.radii, axial_step, 2);
        group.push(make_branch_part(
            &format!("bough_{bi}"), m_bark, &bp_ad, &br_ad, 0.32, 3, 0.0, 0.012, bough_sides, false,
        )?);
        shoot_hosts.push((&bough.pts, &bough.radii, bough.weight, false, false));

        for (li, lat) in bough.laterals.iter().take(max_lat_per_bough).enumerate() {
            let (lp_ad, lr_ad) = resample_branch_adaptive(&lat.pts, &lat.radii, axial_step, 2);
            group.push(make_branch_part(
                &format!("lat_{bi}_{li}"), m_bark, &lp_ad, &lr_ad, 0.22, 3, 0.0, 0.0, twig_sides, false,
            )?);
            shoot_hosts.push((&lat.pts, &lat.radii, lat.weight, false, true));
        }
        merged_boughs.push(merge_wood_batch(&format!("bough_grp_{bi}"), group)?);
    }

    for (ci, chunk) in merged_boughs.chunks(16).enumerate() {
        let mut batch = Vec::with_capacity(1 + chunk.len());
        batch.push(trunk_acc);
        batch.extend(chunk.iter().cloned());
        trunk_acc = merge_wood_batch(&format!("pine_acc_{ci}"), batch)?;
    }
    trunk_acc.name = format!("{name}_bark");
    trunk_acc = clean_bark_mesh_and_uvs(trunk_acc)?;

    // Leader needle host sits directly along top 28% of trunk_pts (which extends to z = h)
    shoot_hosts.push((&skel.trunk_pts, &skel.trunk_radii, skel.height * 0.45, true, false));

    let total_w: f64 = shoot_hosts.iter().map(|h| h.2).sum::<f64>().max(1.0);
    let sun_dir = unit([0.42, 0.32, 0.85]);
    let mut needle_specs = Vec::with_capacity(target_needles + 64);
    let mut needle_collider = FoliageColliderGrid::new(65.0);
    let mut raw_needles = Vec::with_capacity(256);

    for (idx, &(pts, rad, w, is_leader, is_lateral)) in shoot_hosts.iter().enumerate() {
        let count = ((target_needles as f64 * w / total_w).round() as usize).max(if is_leader { 72 } else { 18 });
        let t_min = if is_leader {
            0.70
        } else if is_lateral {
            0.12
        } else {
            0.22
        };

        // Split non-leader shoots into an explicit compact terminal bud cluster (0.86..0.992) +
        // main shoot body (t_min..0.90), and iterate candidates in Van der Corput bit-reversed
        // order so accepted needles cover every shoot uniformly all the way to t_max.
        let mut sub_batches: Vec<(usize, f64, f64, u64)> = Vec::with_capacity(2);
        if is_leader {
            sub_batches.push((count, t_min, 0.992, seed ^ (idx as u64 * 131 + 17)));
        } else {
            let bud_count = (count / 4).clamp(6, 28).min(count);
            let body_count = count - bud_count;
            sub_batches.push((bud_count, 0.86, 0.992, seed ^ (idx as u64 * 131 + 911)));
            if body_count > 0 {
                sub_batches.push((body_count, t_min, 0.90, seed ^ (idx as u64 * 131 + 17)));
            }
        }

        let mut host_accepted = 0usize;
        for (batch_cap, b_tmin, b_tmax, b_seed) in sub_batches {
            if host_accepted >= count {
                break;
            }
            let cand_count = (batch_cap as f64 * 1.75).ceil() as usize;
            raw_needles.clear();
            append_conifer_branchlet(&mut raw_needles, pts, rad, cand_count, is_leader, b_tmin, b_tmax, b_seed);
            let mut order: Vec<usize> = (0..raw_needles.len()).collect();
            order.sort_by_key(|&k| k.reverse_bits());

            let mut batch_accepted = 0usize;
            for ni in order {
                if batch_accepted >= batch_cap || host_accepted >= count {
                    break;
                }
                let (origin, dir, up, length, width, thickness, dihedral_deg, arch, droop, t_pos) = raw_needles[ni];
                let (_, shoot_dir, _) = sample_polyline(pts, rad, t_pos.clamp(0.04, 0.992));
                let trans = skel.grid.transmittance(origin);
                let z_norm = ((origin[2] - skel.crown_z0) / (skel.height - skel.crown_z0).max(200.0)).clamp(0.0, 1.0);
                let mut placed: Option<LeafSpec> = None;
                for (attempt, &(yaw_off, len_scale)) in [
                    (0.0, 1.0),
                    (0.55, 0.92),
                    (-0.55, 0.92),
                    (1.20, 0.85),
                    (-1.20, 0.85),
                ]
                .iter()
                .enumerate()
                {
                    let d_try = if attempt == 0 {
                        dir
                    } else {
                        unit(rotate_around(dir, shoot_dir, yaw_off))
                    };
                    let l_try = (length * len_scale).clamp(28.0, 84.0);
                    let sun_align = dot(d_try, sun_dir) * 0.5 + 0.5;
                    let exposure = 0.62 * trans + 0.20 * sun_align + 0.18 * z_norm + rng.signed() * 0.05;
                    let cand = LeafSpec {
                        origin,
                        dir: d_try,
                        up,
                        length: l_try,
                        width,
                        thickness,
                        dihedral_deg,
                        arch: arch * len_scale,
                        droop: droop * len_scale,
                        exposure,
                        kind: FoliageKind::Needle,
                    };
                    let (vs, ts) = spec_mesh(&cand);
                    if needle_collider.try_insert(vs, ts) {
                        placed = Some(cand);
                        break;
                    }
                }
                if let Some(sp) = placed {
                    needle_specs.push(sp);
                    batch_accepted += 1;
                    host_accepted += 1;
                }
            }
        }
    }

    let mut parts = Vec::with_capacity(4);
    parts.push(trunk_acc);
    parts.extend(build_leaf_parts(
        needle_specs,
        &format!("{name}_needles_deep"),
        &format!("{name}_needles_mid"),
        &format!("{name}_needles_tip"),
        m_needle_deep,
        m_needle_mid,
        m_needle_tip,
    )?);
    Ok(parts)
}

/// Pure-Rust photorealistic deeply fluted 6-lobe root-buttress cut stump resting strictly on `Z = 0.0`.
///
/// Sculpted root buttresses are unioned with the trunk into 1 continuous closed bark outer surface,
/// and concentric growth rings are sculpted directly into the heartwood cut-face profile.
pub fn realistic_stump(
    name: &str,
    m_bark: Material,
    m_heart: Material,
    height: f64,
    radius: f64,
    detail: i32,
    seed: u64,
) -> Result<Vec<Part>, String> {
    let sh = height.max(250.0);
    let sr = radius.max(120.0);
    let mut rng = Rng::new(seed ^ 0x517C_C1B7_2722_0A95);

    let (sides, n_rings) = if detail >= 2 {
        (36usize, 5usize)
    } else if detail == 1 {
        (26usize, 3usize)
    } else {
        (18usize, 0usize)
    };

    let pts = vec![
        [0.0, 0.0, -8.0],
        [rng.signed() * sr * 0.02, rng.signed() * sr * 0.02, sh * 0.25],
        [rng.signed() * sr * 0.04, rng.signed() * sr * 0.04, sh * 0.62],
        [rng.signed() * sr * 0.03, rng.signed() * sr * 0.03, sh],
    ];
    let radii = vec![sr * 1.12, sr * 0.96, sr * 0.88, sr * 0.84];
    let flare = rng.range(0.88, 1.10);
    let twist = rng.range(0.30, 0.50) * if rng.next() > 0.5 { 1.0 } else { -1.0 };
    let furrow = rng.range(0.060, 0.084);

    let mut bark_parts = Vec::with_capacity(7);
    let (pts_ad, rad_ad) = resample_branch_adaptive(&pts, &radii, 120.0, 2);
    bark_parts.push(make_branch_part(
        "stump_trunk", m_bark, &pts_ad, &rad_ad, flare, 6, twist, furrow, sides, false,
    )?);
    for (ri, (rp, rr)) in build_root_buttresses(sr * 0.90, 5, &mut rng).into_iter().enumerate() {
        bark_parts.push(make_branch_part(
            &format!("stump_root_{ri}"), m_bark, &rp, &rr, 0.30, 3, 0.0, 0.030, (sides / 2).max(10), false,
        )?);
    }

    let mut bark_part = cut_ground_z0(merge_wood_batch(&format!("{name}_bark"), bark_parts)?)?;
    bark_part.name = format!("{name}_bark");
    let bark_part = clean_bark_mesh_and_uvs(bark_part)?;

    // Build heartwood cut face as 1 continuous closed ring/revolved profile with integrated growth-ring ridges
    let cx = pts[3][0];
    let cy = pts[3][1];
    let r_heart = sr * 0.72;
    let mut outline: Vec<(f64, f64)> = vec![
        (r_heart * 0.03, sh - 22.0),
        (r_heart, sh - 22.0),
        (r_heart, sh + 2.0),
    ];
    for ri in (0..n_rings).rev() {
        let frac = 0.16 + 0.54 * (ri + 1) as f64 / (n_rings + 1) as f64;
        let r_mid = r_heart * frac;
        let rw = (sr * 0.020).clamp(3.0, 10.0);
        outline.push((r_mid + rw, sh + 2.0));
        outline.push((r_mid + rw * 0.5, sh + 4.5));
        outline.push((r_mid - rw * 0.5, sh + 4.5));
        outline.push(((r_mid - rw).max(r_heart * 0.06), sh + 2.0));
    }
    outline.push((r_heart * 0.03, sh + 2.0));
    let heart_part = Part::ring(
        &format!("{name}_heart"),
        m_heart,
        crate::Frame::at([cx, cy, 0.0], [0.0, 0.0, 1.0]),
        &outline,
        sides,
    );
    let heart_faults = heart_part.faults();
    if !heart_faults.is_empty() {
        return Err(format!("realistic_stump {name}_heart: {}", heart_faults.join("; ")));
    }

    Ok(vec![bark_part, heart_part])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::touch;

    fn mats() -> (Material, Material, Material, Material, Material) {
        (
            Material::new("M_Bark", [0.22, 0.16, 0.11], 0.0, 0.90).of("bark_fissured"),
            Material::new("M_LeafDeep", [0.08, 0.16, 0.06], 0.0, 0.62).of("leaf_broad"),
            Material::new("M_LeafMid", [0.15, 0.27, 0.10], 0.0, 0.62).of("leaf_broad"),
            Material::new("M_LeafSun", [0.25, 0.36, 0.14], 0.0, 0.62).of("leaf_broad"),
            Material::new("M_Heart", [0.56, 0.42, 0.26], 0.0, 0.78).of("wood"),
        )
    }

    fn total_tris(parts: &[Part]) -> usize {
        parts.iter().map(|p| p.t.len()).sum()
    }

    fn min_z(parts: &[Part]) -> f64 {
        parts.iter().map(|p| p.bounds().0[2]).fold(f64::INFINITY, f64::min)
    }

    fn max_z(parts: &[Part]) -> f64 {
        parts.iter().map(|p| p.bounds().1[2]).fold(f64::NEG_INFINITY, f64::max)
    }

    fn max_gap_to_bark(bark: &Part, foliage: &[Part]) -> f64 {
        let bark_bvh = crate::bvh::MeshBvh::from_part(bark);
        let mut worst = 0.0f64;
        for fp in foliage {
            for comp in fp.connected_components() {
                let comp_bvh = crate::bvh::MeshBvh::from_part(&comp);
                worst = worst.max(touch::min_distance_bvh(bark, &bark_bvh, &comp, &comp_bvh));
            }
        }
        worst
    }

    fn needle_transverse_width(comp: &Part) -> f64 {
        if comp.v.len() < 4 {
            return 0.0;
        }
        let origin = comp.v[0];
        let far = *comp.v.iter().max_by(|a, b| len(sub(**a, origin)).total_cmp(&len(sub(**b, origin)))).unwrap();
        let axis = unit(sub(far, origin));
        let u = side(axis);
        let v = cross(axis, u);
        let (mut u0, mut u1, mut v0, mut v1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for &pt in &comp.v {
            let d = sub(pt, origin);
            let pu = dot(d, u);
            let pv = dot(d, v);
            u0 = u0.min(pu); u1 = u1.max(pu);
            v0 = v0.min(pv); v1 = v1.max(pv);
        }
        (u1 - u0).max(v1 - v0)
    }

    #[test]
    fn sample_polyline_uses_arc_length_and_sample_polyline_by_z_places_whorl_accurately() {
        let h = 5800.0;
        let pts = vec![
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 50.0],
            [0.0, 0.0, h * 0.28],
            [0.0, 0.0, h * 0.56],
            [0.0, 0.0, h * 0.82],
            [0.0, 0.0, h],
        ];
        let radii = vec![240.0, 200.0, 150.0, 100.0, 50.0, 4.0];

        // Arc-length parameterization at t = 0.18 on a straight vertical line must land at 0.18 * h = 1044 mm
        let (p_arc, _, _) = sample_polyline(&pts, &radii, 0.18);
        assert!((p_arc[2] - 1044.0).abs() < 1e-6, "arc-length t=0.18 gave z={}", p_arc[2]);

        // Z-based query at 1044 mm must land exactly at 1044 mm
        let (p_z, _, r_z) = sample_polyline_by_z(&pts, &radii, 1044.0);
        assert!((p_z[2] - 1044.0).abs() < 1e-6, "sample_polyline_by_z gave z={}", p_z[2]);
        assert!(r_z > 150.0 && r_z < 200.0);

        // Verify conifer skeleton whorl 1 attaches near ~1,044 mm for height = 5800
        let skel = build_conifer_skeleton(5800.0, 1800.0, 7);
        let z_whorl1 = skel.boughs[0].pts[1][2];
        assert!(
            (z_whorl1 - 1044.0).abs() < 220.0,
            "whorl 1 z={z_whorl1:.1} mm far from nominal ~1044 mm"
        );
        // Verify leader trunk reaches full requested height h
        let z_leader_top = skel.trunk_pts.last().unwrap()[2];
        assert!((z_leader_top - 5800.0).abs() < 1e-6, "leader top z={z_leader_top}");
    }

    #[test]
    fn deciduous_tree_valid_one_skin_zero_detached_leaves_and_height_target() {
        let (bark, deep, mid, sun, _) = mats();
        for seed in [1u64, 7] {
            let mut prev_tris = 0;
            let mut prev_bounds: Option<(V3, V3)> = None;
            for dl in [0, 1, 2] {
                let parts = realistic_deciduous_tree("oak", bark, deep, mid, sun, 5600.0, 2000.0, dl, seed).unwrap();
                for p in &parts {
                    assert!(p.faults().is_empty(), "seed={seed} dl={dl} {}: {:?}", p.name, p.faults());
                    assert!(p.volume() > 0.0, "seed={seed} dl={dl} {}: vol={}", p.name, p.volume());
                }
                let bark_p = &parts[0];
                assert_eq!(bark_p.connected_components().len(), 1, "seed={seed} dl={dl} bark not 1 shell");
                assert_eq!(bark_p.interior_or_non_manifold_check(), None, "seed={seed} dl={dl} bark interior/non-manifold");

                let mz = min_z(&parts);
                assert!(mz.abs() < 1e-2, "seed={seed} dl={dl}: min_z={mz}");
                let top_z = max_z(&parts);
                assert!(
                    (top_z - 5600.0).abs() <= 5600.0 * 0.05,
                    "seed={seed} dl={dl}: height {top_z:.1} outside 5600 ± 5%"
                );

                // Verify 0% detached leaves (using touch::attachment_connected at draft and full component scan at all LODs)
                if dl == 0 {
                    touch::attachment_connected(&parts, &["oak_bark"], &["oak_leaves"], None, 1.0)
                        .unwrap_or_else(|e| panic!("seed={seed} dl={dl}: {e}"));
                } else {
                    let gap = max_gap_to_bark(bark_p, &parts[1..]);
                    assert!(gap <= 1.0, "seed={seed} dl={dl}: detached leaf gap {gap:.3} mm > 1.0 mm");
                }

                // Verify deterministic LOD skeleton consistency (bounding envelope stability across LODs)
                let cur_bounds = crate::bounds(&parts);
                if let Some((plo, phi)) = prev_bounds {
                    for k in 0..3 {
                        assert!((cur_bounds.0[k] - plo[k]).abs() < 350.0, "dl={dl} lo[{k}] drifted");
                        assert!((cur_bounds.1[k] - phi[k]).abs() < 350.0, "dl={dl} hi[{k}] drifted");
                    }
                }
                prev_bounds = Some(cur_bounds);

                let tris = total_tris(&parts);
                assert!(tris > prev_tris, "seed={seed} dl={dl}: tris {tris} <= prev {prev_tris}");
                prev_tris = tris;
            }
        }
    }

    #[test]
    fn conifer_tree_valid_one_skin_narrow_needles_and_zero_detached_shoots() {
        let (bark, deep, mid, sun, _) = mats();
        for seed in [7u64, 11] {
            let mut prev_tris = 0;
            for dl in [0, 1, 2] {
                let parts = realistic_conifer_tree("pine", bark, deep, mid, sun, 5800.0, 1800.0, dl, seed).unwrap();
                for p in &parts {
                    assert!(p.faults().is_empty(), "seed={seed} dl={dl} {}: {:?}", p.name, p.faults());
                    assert!(p.volume() > 0.0, "seed={seed} dl={dl} {}: vol={}", p.name, p.volume());
                }
                let bark_p = &parts[0];
                assert_eq!(bark_p.connected_components().len(), 1, "seed={seed} dl={dl} pine bark not 1 shell");
                assert_eq!(bark_p.interior_or_non_manifold_check(), None, "seed={seed} dl={dl} pine bark interior/non-manifold");

                let mz = min_z(&parts);
                assert!(mz.abs() < 1e-2, "seed={seed} dl={dl}: min_z={mz}");
                let bark_top = bark_p.bounds().1[2];
                assert!(bark_top >= 5790.0, "seed={seed} dl={dl}: woody leader stopped short at {bark_top:.1}");

                // Verify every individual needle is narrow (<= 12 mm; no 128 mm broadleaf diamonds!)
                for fp in &parts[1..] {
                    for comp in fp.connected_components() {
                        let w = needle_transverse_width(&comp);
                        assert!(
                            w <= 12.0,
                            "seed={seed} dl={dl}: needle `{}` transverse width {w:.2} mm > 12 mm",
                            comp.name
                        );
                    }
                }

                if dl == 0 {
                    touch::attachment_connected(&parts, &["pine_bark"], &["pine_needles"], None, 1.0)
                        .unwrap_or_else(|e| panic!("seed={seed} dl={dl}: {e}"));
                } else {
                    let gap = max_gap_to_bark(bark_p, &parts[1..]);
                    assert!(gap <= 1.0, "seed={seed} dl={dl}: detached needle gap {gap:.3} mm > 1.0 mm");
                }

                let tris = total_tris(&parts);
                assert!(tris > prev_tris, "seed={seed} dl={dl}: tris {tris} <= prev {prev_tris}");
                prev_tris = tris;
            }
        }
    }

    #[test]
    fn stump_valid_across_details_and_seeds() {
        let (bark, _, _, _, heart) = mats();
        for seed in [5u64, 17] {
            let mut prev_tris = 0;
            for dl in [0, 1, 2] {
                let parts = realistic_stump("stump", bark, heart, 950.0, 340.0, dl, seed).unwrap();
                for p in &parts {
                    assert!(p.faults().is_empty(), "seed={seed} dl={dl} {}: {:?}", p.name, p.faults());
                    assert!(p.volume() > 0.0, "seed={seed} dl={dl} {}: vol={}", p.name, p.volume());
                    assert_eq!(p.connected_components().len(), 1, "seed={seed} dl={dl} {} not 1 shell", p.name);
                    assert_eq!(p.interior_or_non_manifold_check(), None, "seed={seed} dl={dl} {} interior/non-manifold", p.name);
                }
                let mz = min_z(&parts);
                assert!(mz.abs() < 1e-2, "seed={seed} dl={dl}: min_z={mz}");
                let tris = total_tris(&parts);
                assert!(tris > prev_tris, "seed={seed} dl={dl}: tris {tris} <= prev {prev_tris}");
                prev_tris = tris;
            }
        }
    }
}
