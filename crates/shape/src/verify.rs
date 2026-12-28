//! Pure-Rust millisecond geometry, UV, leak, and stability verification engine (`gen3d check --proof`).
use crate::bvh::MeshBvh;
use crate::*;
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct VerifyOpts {
    pub tex_size: u32,
    pub leak_res: usize,
    pub ground_tol_mm: f64,
    pub connect_gap_mm: f64,
    pub uv_overlap_texels: f64,
    pub max_uv_stretch: f64,
    pub uv_packed: bool,
}

impl Default for VerifyOpts {
    fn default() -> Self {
        Self {
            tex_size: 2048,
            leak_res: 96,
            ground_tol_mm: 2.0,
            connect_gap_mm: crate::touch::TOUCH_MM,
            uv_overlap_texels: 0.25,
            max_uv_stretch: 2.0,
            uv_packed: false,
        }
    }
}

/// Matching `mesh_check.py`: MIN_AREA = 1e-12 m² = 1e-6 mm² (`cross.length <= 2 * MIN_AREA`).
const DEGEN_CROSS_MM2: f64 = 2.0e-6;
/// Matching `mesh_check.py`: DIST = 1e-5 m = 0.01 mm.
const COPLANAR_DIST_MM: f64 = 0.01;
/// Matching `mesh_check.py`: ANGLE = 0.99999.
const COPLANAR_COS: f64 = 0.99999;
/// Matching `mesh_check.py`: `abs((b-a) x (c-a)) <= 1e-10` -> `|tri_area_2d| <= 5e-11`.
const ZERO_UV_AREA: f64 = 5.0e-11;

#[derive(Clone, Debug, Serialize)]
pub struct MaterialUvReport {
    pub triangles: usize,
    pub zero_area_uv: usize,
    pub outside_0_1: usize,
    pub folded_uv: usize,
    pub p90_stretch: f64,
    pub max_stretch: f64,
    pub texels_per_mm: f64,
    pub overlap_pairs: usize,
    pub uv_occupancy: f64,
    pub mip_bleed_cells: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct UvCheckReport {
    pub tex_size: u32,
    pub total_zero_area_uv: usize,
    pub total_outside_0_1: usize,
    pub total_folded_uv: usize,
    pub total_overlap_pairs: usize,
    pub total_mip_bleed_cells: usize,
    pub min_uv_occupancy: f64,
    pub max_part_p90_stretch: f64,
    pub parts_folded_uv: BTreeMap<String, usize>,
    pub parts_over_stretch: BTreeMap<String, f64>,
    pub materials: BTreeMap<String, MaterialUvReport>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MeshProofReport {
    pub same_mesh_crossings: usize,
    pub coplanar_pairs: usize,
    pub same_mesh_coplanar_pairs: usize,
    pub degenerate_triangles: usize,
    pub crossing_samples: Vec<String>,
    pub coplanar_samples: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AxisLeak {
    pub axis: String,
    pub hit_fraction: f64,
    pub interior_void_cells: usize,
    pub interior_void_fraction: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct LeakReport {
    pub resolution: usize,
    pub max_interior_void_fraction: f64,
    pub total_interior_void_cells: usize,
    pub axes: Vec<AxisLeak>,
}

#[derive(Clone, Debug, Serialize)]
pub struct StabilityReport {
    pub com_mm: [f64; 3],
    pub ground_z_mm: f64,
    pub ground_hull_area_mm2: f64,
    pub com_inside_support: bool,
    pub stability_margin_mm: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct VerifyTimingsMs {
    pub faults: f64,
    pub connectivity: f64,
    pub self_intersections: f64,
    pub uvs: f64,
    pub leaks: f64,
    pub stability: f64,
    pub total: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct VerifyReport {
    pub ok_strict: bool,
    pub faults: Vec<String>,
    pub floating_parts: Option<String>,
    pub self_intersections: MeshProofReport,
    pub uvs: UvCheckReport,
    pub leaks: LeakReport,
    pub stability: StabilityReport,
    pub timings_ms: VerifyTimingsMs,
}

#[inline]
fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

#[inline]
fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

#[inline]
fn tri_area_2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
}

/// Sutherland-Hodgman clip of polygon `poly` against left side of directed line `p -> q`.
fn clip_poly_halfplane(poly: &[[f64; 2]], p: [f64; 2], q: [f64; 2]) -> Vec<[f64; 2]> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    if poly.is_empty() {
        return out;
    }
    let side = |x: [f64; 2]| (q[0] - p[0]) * (x[1] - p[1]) - (q[1] - p[1]) * (x[0] - p[0]);
    let mut prev = *poly.last().unwrap();
    let mut prev_s = side(prev);
    for &cur in poly {
        let cur_s = side(cur);
        if cur_s >= -1e-15 {
            if prev_s < -1e-15 {
                let denom = prev_s - cur_s;
                if denom.abs() > 1e-18 {
                    let t = prev_s / denom;
                    out.push([prev[0] + t * (cur[0] - prev[0]), prev[1] + t * (cur[1] - prev[1])]);
                }
            }
            out.push(cur);
        } else if prev_s >= -1e-15 {
            let denom = prev_s - cur_s;
            if denom.abs() > 1e-18 {
                let t = prev_s / denom;
                out.push([prev[0] + t * (cur[0] - prev[0]), prev[1] + t * (cur[1] - prev[1])]);
            }
        }
        prev = cur;
        prev_s = cur_s;
    }
    out
}

fn poly_area_2d(poly: &[[f64; 2]]) -> f64 {
    if poly.len() < 3 {
        return 0.0;
    }
    let mut s = 0.0;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        s += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * s.abs()
}

fn tri_overlap_area_2d(mut a: [[f64; 2]; 3], mut b: [[f64; 2]; 3]) -> f64 {
    if tri_area_2d(a[0], a[1], a[2]) < 0.0 {
        a.swap(1, 2);
    }
    if tri_area_2d(b[0], b[1], b[2]) < 0.0 {
        b.swap(1, 2);
    }
    let mut poly = vec![a[0], a[1], a[2]];
    for i in 0..3 {
        poly = clip_poly_halfplane(&poly, b[i], b[(i + 1) % 3]);
        if poly.len() < 3 {
            return 0.0;
        }
    }
    poly_area_2d(&poly)
}

#[derive(Clone, Copy)]
struct UvTri2 {
    lo: [f64; 2],
    hi: [f64; 2],
    c: [f64; 2],
    uv: [[f64; 2]; 3],
}

struct UvBvhNode {
    lo: [f64; 2],
    hi: [f64; 2],
    left: usize,
    right: usize,
    start: usize,
    count: usize,
}

fn build_uv_bvh(tris: &mut [UvTri2], nodes: &mut Vec<UvBvhNode>, start: usize, end: usize) -> usize {
    let mut lo = [f64::MAX; 2];
    let mut hi = [f64::MIN; 2];
    let mut clo = [f64::MAX; 2];
    let mut chi = [f64::MIN; 2];
    for t in &tris[start..end] {
        for k in 0..2 {
            lo[k] = lo[k].min(t.lo[k]);
            hi[k] = hi[k].max(t.hi[k]);
            clo[k] = clo[k].min(t.c[k]);
            chi[k] = chi[k].max(t.c[k]);
        }
    }
    let count = end - start;
    let idx = nodes.len();
    nodes.push(UvBvhNode { lo, hi, left: 0, right: 0, start, count });
    if count <= 8 {
        return idx;
    }
    let axis = if chi[0] - clo[0] >= chi[1] - clo[1] { 0 } else { 1 };
    if chi[axis] - clo[axis] < 1e-12 {
        return idx;
    }
    let mid = start + count / 2;
    tris[start..end].select_nth_unstable_by(count / 2, |a, b| a.c[axis].total_cmp(&b.c[axis]));
    let left = build_uv_bvh(tris, nodes, start, mid);
    let right = build_uv_bvh(tris, nodes, mid, end);
    nodes[idx].left = left;
    nodes[idx].right = right;
    nodes[idx].count = 0;
    idx
}

#[inline]
fn aabb2_overlap(a0: [f64; 2], a1: [f64; 2], b0: [f64; 2], b1: [f64; 2]) -> bool {
    a0[0] < b1[0] - 1e-12 && b0[0] < a1[0] - 1e-12 && a0[1] < b1[1] - 1e-12 && b0[1] < a1[1] - 1e-12
}

fn count_uv_overlaps(mut tris: Vec<UvTri2>, min_area: f64) -> usize {
    if tris.len() < 2 {
        return 0;
    }
    let mut nodes = Vec::new();
    let n = tris.len();
    build_uv_bvh(&mut tris, &mut nodes, 0, n);
    let mut overlaps = 0usize;
    let mut stack = vec![(0usize, 0usize)];
    while let Some((ia, ib)) = stack.pop() {
        let na = &nodes[ia];
        let nb = &nodes[ib];
        if ia != ib && !aabb2_overlap(na.lo, na.hi, nb.lo, nb.hi) {
            continue;
        }
        if ia == ib {
            if na.count > 0 {
                let end = na.start + na.count;
                for i in na.start..end {
                    for j in i + 1..end {
                        if aabb2_overlap(tris[i].lo, tris[i].hi, tris[j].lo, tris[j].hi)
                            && tri_overlap_area_2d(tris[i].uv, tris[j].uv) > min_area
                        {
                            overlaps += 1;
                        }
                    }
                }
            } else {
                stack.push((na.left, na.left));
                stack.push((na.right, na.right));
                stack.push((na.left, na.right));
            }
        } else {
            match (na.count > 0, nb.count > 0) {
                (true, true) => {
                    for i in na.start..na.start + na.count {
                        for j in nb.start..nb.start + nb.count {
                            if aabb2_overlap(tris[i].lo, tris[i].hi, tris[j].lo, tris[j].hi)
                                && tri_overlap_area_2d(tris[i].uv, tris[j].uv) > min_area
                            {
                                overlaps += 1;
                            }
                        }
                    }
                }
                (false, true) => {
                    stack.push((na.left, ib));
                    stack.push((na.right, ib));
                }
                (true, false) => {
                    stack.push((ia, nb.left));
                    stack.push((ia, nb.right));
                }
                (false, false) => {
                    let ea = (na.hi[0] - na.lo[0]) + (na.hi[1] - na.lo[1]);
                    let eb = (nb.hi[0] - nb.lo[0]) + (nb.hi[1] - nb.lo[1]);
                    if ea >= eb {
                        stack.push((na.left, ib));
                        stack.push((na.right, ib));
                    } else {
                        stack.push((ia, nb.left));
                        stack.push((ia, nb.right));
                    }
                }
            }
        }
    }
    overlaps
}

/// Closed-form 2×2 Jacobian singular-value anisotropy ratio (`sigma_max / sigma_min`).
fn uv_triangle_stretch(pts: [V3; 3], uv: [[f64; 2]; 3]) -> Option<f64> {
    let e = sub(pts[1], pts[0]);
    let g = sub(pts[2], pts[0]);
    let a = uv[1][0] - uv[0][0];
    let b = uv[1][1] - uv[0][1];
    let c = uv[2][0] - uv[0][0];
    let d = uv[2][1] - uv[0][1];
    let det = a * d - b * c;
    let world_area2 = len(cross(e, g));
    if world_area2 < 1e-12 || det.abs() < 1e-14 {
        return None;
    }
    let du = mul(sub(mul(e, d), mul(g, b)), 1.0 / det);
    let dv = mul(sub(mul(g, a), mul(e, c)), 1.0 / det);
    let m00 = dot(du, du);
    let m01 = dot(du, dv);
    let m11 = dot(dv, dv);
    let tr = m00 + m11;
    let disc = ((m00 - m11) * (m00 - m11) + 4.0 * m01 * m01).sqrt();
    let lam_max = 0.5 * (tr + disc);
    let lam_min = 0.5 * (tr - disc);
    if lam_min <= 1e-18 {
        return None;
    }
    Some((lam_max / lam_min).sqrt())
}

/// Per-material 2D UV occupancy and mip-1 bleed rasterizer (`R = min(tex_size, 1024)`).
/// Connected UV islands are grouped via union-find over quantized UV vertex keys (`1e-5`).
/// A cell touched by >= 2 distinct islands indicates a `< 2 px` gutter at 2048 (guaranteed mip-1 bleed).
fn rasterize_uv_occupancy_and_bleed(tris: &[UvTri2], grid_res: usize, grid: &mut Vec<u32>) -> (f64, usize) {
    if tris.is_empty() || grid_res == 0 {
        return (0.0, 0);
    }
    let n = tris.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            let px = parent[x];
            parent[x] = parent[px];
            x = px;
        }
        x
    }
    let mut vert_owner: std::collections::HashMap<(i64, i64), usize> = std::collections::HashMap::with_capacity(n * 2);
    for (ti, t) in tris.iter().enumerate() {
        for uv in &t.uv {
            let key = ((uv[0] * 1e5).round() as i64, (uv[1] * 1e5).round() as i64);
            if let Some(&other) = vert_owner.get(&key) {
                let ra = find(&mut parent, ti);
                let rb = find(&mut parent, other);
                if ra != rb {
                    parent[ra] = rb;
                }
            } else {
                vert_owner.insert(key, ti);
            }
        }
    }
    let mut island_id: Vec<u32> = Vec::with_capacity(n);
    let mut root_to_id: std::collections::HashMap<usize, u32> = std::collections::HashMap::new();
    let mut next_id = 1u32;
    for ti in 0..n {
        let r = find(&mut parent, ti);
        let id = *root_to_id.entry(r).or_insert_with(|| {
            let cur = next_id;
            next_id = next_id.saturating_add(1);
            cur
        });
        island_id.push(id);
    }

    let cells = grid_res * grid_res;
    grid.clear();
    grid.resize(cells, 0);
    let r_f = grid_res as f64;
    let max_i = (grid_res - 1) as isize;
    let mut occupied = 0usize;
    let mut bleed = 0usize;

    for (ti, t) in tris.iter().enumerate() {
        let owner = island_id[ti];
        let [a, mut b, mut c] = t.uv;
        let area2 = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area2.abs() <= 1e-16 {
            continue;
        }
        if area2 < 0.0 {
            std::mem::swap(&mut b, &mut c);
        }
        // Conservative cell bounds (a triangle intersecting any part of cell [px/R, (px+1)/R] x [py/R, (py+1)/R]).
        let x0 = ((t.lo[0] * r_f).floor() as isize).clamp(0, max_i) as usize;
        let x1 = ((t.hi[0] * r_f).ceil() as isize).clamp(0, max_i) as usize;
        let y0 = ((t.lo[1] * r_f).floor() as isize).clamp(0, max_i) as usize;
        let y1 = ((t.hi[1] * r_f).ceil() as isize).clamp(0, max_i) as usize;

        let e0x = b[0] - a[0];
        let e0y = b[1] - a[1];
        let e1x = c[0] - b[0];
        let e1y = c[1] - b[1];
        let e2x = a[0] - c[0];
        let e2y = a[1] - c[1];
        // Half-cell support margin for conservative square-cell intersection (catches sub-texel gutters straddling a cell boundary).
        let h_inv = 0.5 / r_f;
        let m0 = -h_inv * (e0x.abs() + e0y.abs()) - 1e-12;
        let m1 = -h_inv * (e1x.abs() + e1y.abs()) - 1e-12;
        let m2 = -h_inv * (e2x.abs() + e2y.abs()) - 1e-12;
        let eps = -1e-12;
        for py in y0..=y1 {
            let cy = (py as f64 + 0.5) / r_f;
            let row = py * grid_res;
            for px in x0..=x1 {
                let cx = (px as f64 + 0.5) / r_f;
                let w0 = e0x * (cy - a[1]) - e0y * (cx - a[0]);
                if w0 < m0 { continue; }
                let w1 = e1x * (cy - b[1]) - e1y * (cx - b[0]);
                if w1 < m1 { continue; }
                let w2 = e2x * (cy - c[1]) - e2y * (cx - c[0]);
                if w2 < m2 { continue; }
                if w0 >= eps && w1 >= eps && w2 >= eps {
                    occupied += 1;
                }
                let slot = &mut grid[row + px];
                if *slot == 0 {
                    *slot = owner;
                } else if *slot != owner && *slot != u32::MAX {
                    *slot = u32::MAX;
                    bleed += 1;
                }
            }
        }
    }
    // Note: `occupied` counts center-covered pixels; clamp <= cells in case of overlapping UV islands.
    (round3((occupied.min(cells)) as f64 / cells as f64), bleed)
}

/// Pure-Rust UV report matching `uv_report.py` + `mesh_check.py` (per-part folds & p90 stretch, per-material 2D BVH overlaps),
/// plus 2D rasterized UV occupancy and mip-1 bleed cell detection.
pub fn check_uvs(parts: &[Part], tex_size: u32, overlap_texels: f64, max_uv_stretch: f64) -> UvCheckReport {
    struct Accum {
        triangles: usize,
        zero_area_uv: usize,
        outside_0_1: usize,
        pos_wind: usize,
        neg_wind: usize,
        world_area: f64,
        uv_area: f64,
        stretches: Vec<f64>,
        uv_tris: Vec<UvTri2>,
    }
    let mut by_mat: BTreeMap<String, Accum> = BTreeMap::new();
    let mut parts_folded_uv: BTreeMap<String, usize> = BTreeMap::new();
    let mut parts_over_stretch: BTreeMap<String, f64> = BTreeMap::new();
    let mut total_outside = 0usize;
    let mut total_folded = 0usize;
    let mut max_part_p90 = 1.0_f64;

    for p in parts {
        let acc = by_mat.entry(p.material.name.to_string()).or_insert_with(|| Accum {
            triangles: 0,
            zero_area_uv: 0,
            outside_0_1: 0,
            pos_wind: 0,
            neg_wind: 0,
            world_area: 0.0,
            uv_area: 0.0,
            stretches: Vec::new(),
            uv_tris: Vec::new(),
        });
        let (mut p_pos, mut p_neg) = (0usize, 0usize);
        let mut p_stretches = Vec::new();
        for (tri, uv) in p.t.iter().zip(&p.uv) {
            let pts = tri.map(|k| p.v[k as usize]);
            let wa2 = len(cross(sub(pts[1], pts[0]), sub(pts[2], pts[0])));
            // Match mesh_check.py: skip degenerate 3D triangles for UV checks.
            if wa2 <= DEGEN_CROSS_MM2 {
                continue;
            }
            acc.triangles += 1;
            let wa = 0.5 * wa2;
            let sa = tri_area_2d(uv[0], uv[1], uv[2]);
            acc.world_area += wa;
            acc.uv_area += sa.abs();
            if uv.iter().any(|q| q[0] < -1e-6 || q[0] > 1.0 + 1e-6 || q[1] < -1e-6 || q[1] > 1.0 + 1e-6) {
                acc.outside_0_1 += 1;
                total_outside += 1;
            }
            if sa.abs() <= ZERO_UV_AREA {
                acc.zero_area_uv += 1;
                continue;
            }
            if sa > 0.0 {
                acc.pos_wind += 1;
                p_pos += 1;
            } else {
                acc.neg_wind += 1;
                p_neg += 1;
            }
            if let Some(st) = uv_triangle_stretch(pts, *uv) {
                acc.stretches.push(st);
                p_stretches.push(st);
            }
            // Match mesh_check.py: per-material UV overlap check skips tris strictly outside [0, 1].
            if uv.iter().all(|q| q[0] >= 0.0 && q[0] <= 1.0 && q[1] >= 0.0 && q[1] <= 1.0) {
                let lo = [uv[0][0].min(uv[1][0]).min(uv[2][0]), uv[0][1].min(uv[1][1]).min(uv[2][1])];
                let hi = [uv[0][0].max(uv[1][0]).max(uv[2][0]), uv[0][1].max(uv[1][1]).max(uv[2][1])];
                let c = [(uv[0][0] + uv[1][0] + uv[2][0]) / 3.0, (uv[0][1] + uv[1][1] + uv[2][1]) / 3.0];
                acc.uv_tris.push(UvTri2 { lo, hi, c, uv: *uv });
            }
        }
        let p_folded = p_pos.min(p_neg);
        if p_folded > 0 {
            *parts_folded_uv.entry(p.name.clone()).or_insert(0) += p_folded;
            total_folded += p_folded;
        }
        if !p_stretches.is_empty() {
            p_stretches.sort_by(f64::total_cmp);
            let idx = (p_stretches.len() - 1).min((p_stretches.len() as f64 * 0.90) as usize);
            let p90 = p_stretches[idx];
            max_part_p90 = max_part_p90.max(p90);
            if p90 > max_uv_stretch {
                parts_over_stretch.insert(p.name.clone(), round3(p90));
            }
        }
    }
    let min_overlap_area = overlap_texels / ((tex_size as f64) * (tex_size as f64));
    let grid_res = (tex_size as usize).clamp(64, 1024);
    let mut raster_grid: Vec<u32> = Vec::new();
    let mut materials = BTreeMap::new();
    let (mut total_zero, mut total_overlaps, mut total_bleed) = (0, 0, 0);
    let mut min_occ = 1.0_f64;
    let mut any_mat = false;
    for (name, mut acc) in by_mat {
        any_mat = true;
        acc.stretches.sort_by(f64::total_cmp);
        let p90 = if acc.stretches.is_empty() {
            1.0
        } else {
            let idx = (acc.stretches.len() - 1).min((acc.stretches.len() as f64 * 0.90) as usize);
            acc.stretches[idx]
        };
        let max_st = acc.stretches.last().copied().unwrap_or(1.0);
        let folded = acc.pos_wind.min(acc.neg_wind);
        let texels_per_mm = if acc.world_area > 1e-9 {
            (tex_size as f64) * (acc.uv_area / acc.world_area).sqrt()
        } else {
            0.0
        };
        let (uv_occupancy, mip_bleed_cells) = rasterize_uv_occupancy_and_bleed(&acc.uv_tris, grid_res, &mut raster_grid);
        let overlap_pairs = count_uv_overlaps(acc.uv_tris, min_overlap_area);
        total_zero += acc.zero_area_uv;
        total_overlaps += overlap_pairs;
        total_bleed += mip_bleed_cells;
        min_occ = min_occ.min(uv_occupancy);
        materials.insert(
            name,
            MaterialUvReport {
                triangles: acc.triangles,
                zero_area_uv: acc.zero_area_uv,
                outside_0_1: acc.outside_0_1,
                folded_uv: folded,
                p90_stretch: round3(p90),
                max_stretch: round3(max_st),
                texels_per_mm: round3(texels_per_mm),
                overlap_pairs,
                uv_occupancy,
                mip_bleed_cells,
            },
        );
    }
    UvCheckReport {
        tex_size,
        total_zero_area_uv: total_zero,
        total_outside_0_1: total_outside,
        total_folded_uv: total_folded,
        total_overlap_pairs: total_overlaps,
        total_mip_bleed_cells: total_bleed,
        min_uv_occupancy: if any_mat { min_occ } else { 0.0 },
        max_part_p90_stretch: round3(max_part_p90),
        parts_folded_uv,
        parts_over_stretch,
        materials,
    }
}

/// Pure-Rust BVH self-intersection, degenerate-triangle, and inter-part same-facing coplanar overlap check
/// matching `mesh_check.py`.
pub fn check_self_intersections(parts: &[Part]) -> MeshProofReport {
    let mut crossings = 0usize;
    let mut same_mesh_coplanar = 0usize;
    let mut degenerate = 0usize;
    let mut cross_samples = Vec::new();
    let mut cop_samples = Vec::new();
    let mut seen_cop_parts: HashSet<(usize, usize)> = HashSet::new();

    for p in parts {
        for tri in &p.t {
            let pts = tri.map(|k| p.v[k as usize]);
            if len(cross(sub(pts[1], pts[0]), sub(pts[2], pts[0]))) <= DEGEN_CROSS_MM2 {
                degenerate += 1;
            }
        }
    }

    let bvh = MeshBvh::from_parts(parts);
    for (i, j) in bvh.self_overlap_pairs_pad(COPLANAR_DIST_MM) {
        let ta = &bvh.tris[i];
        let tb = &bvh.tris[j];
        let ea2 = len(cross(sub(ta.pts[1], ta.pts[0]), sub(ta.pts[2], ta.pts[0])));
        let eb2 = len(cross(sub(tb.pts[1], tb.pts[0]), sub(tb.pts[2], tb.pts[0])));
        if ea2 <= DEGEN_CROSS_MM2 || eb2 <= DEGEN_CROSS_MM2 {
            continue;
        }
        if ta.part_idx != tb.part_idx {
            let pair = if ta.part_idx < tb.part_idx { (ta.part_idx, tb.part_idx) } else { (tb.part_idx, ta.part_idx) };
            if seen_cop_parts.contains(&pair) {
                continue;
            }
            let n_dot = dot(ta.nrm, tb.nrm);
            // Same-facing only (back-to-back contacts pass) matching mesh_check.py ANGLE=0.99999, DIST=0.01 mm.
            if n_dot < COPLANAR_COS {
                continue;
            }
            // Symmetric plane-distance check (order-independent across BVH leaves).
            let pd_ab = dot(sub(tb.pts[0], ta.pts[0]), ta.nrm).abs();
            let pd_ba = dot(sub(ta.pts[0], tb.pts[0]), tb.nrm).abs();
            if pd_ab.min(pd_ba) > COPLANAR_DIST_MM {
                continue;
            }
            let drop_axis = if ta.nrm[0].abs() >= ta.nrm[1].abs() && ta.nrm[0].abs() >= ta.nrm[2].abs() {
                0
            } else if ta.nrm[1].abs() >= ta.nrm[2].abs() {
                1
            } else {
                2
            };
            let proj = |q: V3| match drop_axis {
                0 => [q[1], q[2]],
                1 => [q[0], q[2]],
                _ => [q[0], q[1]],
            };
            if tri_overlap_area_2d(ta.pts.map(proj), tb.pts.map(proj)) > 1e-6 {
                seen_cop_parts.insert(pair);
                if cop_samples.len() < 8 {
                    cop_samples.push(format!("{} | {}", parts[pair.0].name, parts[pair.1].name));
                }
            }
            continue;
        }

        // Same-part self-intersection check (skip shared vertices & coplanar candidates).
        let p = &parts[ta.part_idx];
        let ia = p.t[ta.tri_idx];
        let ib = p.t[tb.tri_idx];
        if ia.iter().any(|va| ib.contains(va)) {
            continue;
        }
        let n_cross = len(cross(ta.nrm, tb.nrm));
        if n_cross < 1e-7 {
            if dot(sub(tb.pts[0], ta.pts[0]), ta.nrm).abs() < 1e-4 {
                let drop_axis = if ta.nrm[0].abs() >= ta.nrm[1].abs() && ta.nrm[0].abs() >= ta.nrm[2].abs() {
                    0
                } else if ta.nrm[1].abs() >= ta.nrm[2].abs() {
                    1
                } else {
                    2
                };
                let proj = |q: V3| match drop_axis {
                    0 => [q[1], q[2]],
                    1 => [q[0], q[2]],
                    _ => [q[0], q[1]],
                };
                if tri_overlap_area_2d(ta.pts.map(proj), tb.pts.map(proj)) > 1e-6 {
                    same_mesh_coplanar += 1;
                }
            }
            continue;
        }
        // Only check exact overlapping AABBs for non-coplanar crossings (avoids 0.01 mm pad false visits).
        if ta.lo[0] > tb.hi[0] + 1e-7 || tb.lo[0] > ta.hi[0] + 1e-7
            || ta.lo[1] > tb.hi[1] + 1e-7 || tb.lo[1] > ta.hi[1] + 1e-7
            || ta.lo[2] > tb.hi[2] + 1e-7 || tb.lo[2] > ta.hi[2] + 1e-7
        {
            continue;
        }
        let mut hits = Vec::new();
        for (a, b) in [(ta.pts, tb.pts), (tb.pts, ta.pts)] {
            for k in 0..3 {
                let d = sub(a[(k + 1) % 3], a[k]);
                let dl = len(d);
                if dl < 1e-9 {
                    continue;
                }
                if let Some(ht) = crate::touch::hit(a[k], d, b) {
                    if ht >= -1e-9 && ht <= 1.0 + 1e-9 {
                        let hp = add(a[k], mul(d, ht.clamp(0.0, 1.0)));
                        if !hits.iter().any(|h: &V3| len(sub(hp, *h)) < 1e-4) {
                            hits.push(hp);
                        }
                    }
                }
            }
        }
        if hits.len() >= 2 {
            let mut span = 0.0_f64;
            for a_i in 0..hits.len() {
                for b_i in a_i + 1..hits.len() {
                    span = span.max(len(sub(hits[a_i], hits[b_i])));
                }
            }
            // Match mesh_check.py: span > 1e-7 m = 1e-4 mm.
            if span > 1e-4 {
                crossings += 1;
                if cross_samples.len() < 8 {
                    cross_samples.push(format!("{}: tris {} & {} ({:.4} mm)", p.name, ta.tri_idx, tb.tri_idx, span));
                }
            }
        }
    }
    MeshProofReport {
        same_mesh_crossings: crossings,
        coplanar_pairs: seen_cop_parts.len(),
        same_mesh_coplanar_pairs: same_mesh_coplanar,
        degenerate_triangles: degenerate,
        crossing_samples: cross_samples,
        coplanar_samples: cop_samples,
    }
}

/// Shoot a 6-side orthographic ray grid through the assembly BVH to spot hollow floors or unsealed panels.
pub fn check_orthographic_leaks(parts: &[Part], res: usize) -> LeakReport {
    let res = res.max(8);
    let bvh = MeshBvh::from_parts(parts);
    let Some((lo, hi)) = bvh.root_bounds() else {
        return LeakReport {
            resolution: res,
            max_interior_void_fraction: 0.0,
            total_interior_void_cells: 0,
            axes: vec![],
        };
    };
    let ext = sub(hi, lo);
    let margin = (ext[0].max(ext[1]).max(ext[2]) * 0.1).max(1.0);
    let specs: [(&str, usize, usize, usize, f64); 6] = [
        ("+X", 0, 1, 2, -1.0),
        ("-X", 0, 1, 2, 1.0),
        ("+Y", 1, 0, 2, -1.0),
        ("-Y", 1, 0, 2, 1.0),
        ("+Z", 2, 0, 1, -1.0),
        ("-Z", 2, 0, 1, 1.0),
    ];
    let mut axes = Vec::with_capacity(6);
    let mut max_void_frac = 0.0_f64;
    let mut total_void = 0usize;
    for (name, ray_ax, u_ax, v_ax, sign) in specs {
        let mut grid = vec![false; res * res];
        let mut hit_count = 0usize;
        let mut d = [0.0; 3];
        d[ray_ax] = sign;
        let o_ray = if sign < 0.0 { hi[ray_ax] + margin } else { lo[ray_ax] - margin };
        for r in 0..res {
            let fv = (r as f64 + 0.5) / res as f64;
            let v_val = lo[v_ax] + ext[v_ax] * fv;
            for c in 0..res {
                let fu = (c as f64 + 0.5) / res as f64;
                let u_val = lo[u_ax] + ext[u_ax] * fu;
                let mut o = [0.0; 3];
                o[ray_ax] = o_ray;
                o[u_ax] = u_val;
                o[v_ax] = v_val;
                if bvh.raycast_first(o, d, 0.0, ext[ray_ax] + 2.0 * margin).is_some() {
                    grid[r * res + c] = true;
                    hit_count += 1;
                }
            }
        }
        let mut row_span: Vec<Option<(usize, usize)>> = vec![None; res];
        let mut col_span: Vec<Option<(usize, usize)>> = vec![None; res];
        for r in 0..res {
            for c in 0..res {
                if grid[r * res + c] {
                    row_span[r] = Some(match row_span[r] {
                        Some((a, b)) => (a.min(c), b.max(c)),
                        None => (c, c),
                    });
                    col_span[c] = Some(match col_span[c] {
                        Some((a, b)) => (a.min(r), b.max(r)),
                        None => (r, r),
                    });
                }
            }
        }
        let mut void_cells = 0usize;
        for r in 0..res {
            let Some((c0, c1)) = row_span[r] else { continue };
            for c in c0 + 1..c1 {
                if grid[r * res + c] {
                    continue;
                }
                if let Some((r0, r1)) = col_span[c] {
                    if r > r0 && r < r1 {
                        void_cells += 1;
                    }
                }
            }
        }
        let denom = (hit_count + void_cells).max(1) as f64;
        let vf = void_cells as f64 / denom;
        max_void_frac = max_void_frac.max(vf);
        total_void += void_cells;
        axes.push(AxisLeak {
            axis: name.to_string(),
            hit_fraction: round3(hit_count as f64 / (res * res) as f64),
            interior_void_cells: void_cells,
            interior_void_fraction: round3(vf),
        });
    }
    LeakReport {
        resolution: res,
        max_interior_void_fraction: round3(max_void_frac),
        total_interior_void_cells: total_void,
        axes,
    }
}

fn convex_hull_2d(mut pts: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    if pts.len() <= 2 {
        return pts;
    }
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
    if pts.len() <= 2 {
        return pts;
    }
    let cross2 = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lower = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && cross2(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross2(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Signed-tetrahedron center of mass vs 2D convex hull of bottom ground-contact vertices.
pub fn check_stability(parts: &[Part], ground_tol_mm: f64) -> StabilityReport {
    let mut total_vol = 0.0;
    let mut com_sum = [0.0; 3];
    let mut z_min = f64::MAX;
    for p in parts {
        for &v in &p.v {
            if v[2] < z_min {
                z_min = v[2];
            }
        }
        for t in &p.t {
            let [a, b, c] = t.map(|k| p.v[k as usize]);
            let v6 = dot(a, cross(b, c));
            total_vol += v6;
            for k in 0..3 {
                com_sum[k] += v6 * (a[k] + b[k] + c[k]) * 0.25;
            }
        }
    }
    let com = if total_vol.abs() > 1e-9 {
        mul(com_sum, 1.0 / total_vol)
    } else {
        let (lo, hi) = bounds(parts);
        mul(add(lo, hi), 0.5)
    };
    let mut ground_pts = Vec::new();
    if z_min < f64::MAX {
        for p in parts {
            for &v in &p.v {
                if v[2] <= z_min + ground_tol_mm {
                    ground_pts.push([v[0], v[1]]);
                }
            }
        }
    }
    let hull = convex_hull_2d(ground_pts);
    let area = poly_area_2d(&hull);
    let q = [com[0], com[1]];
    let (inside, margin) = if hull.len() >= 3 {
        let mut min_signed = f64::MAX;
        let mut all_in = true;
        for i in 0..hull.len() {
            let a = hull[i];
            let b = hull[(i + 1) % hull.len()];
            let e = [b[0] - a[0], b[1] - a[1]];
            let el = e[0].hypot(e[1]);
            if el < 1e-12 {
                continue;
            }
            let signed = (e[0] * (q[1] - a[1]) - e[1] * (q[0] - a[0])) / el;
            if signed < -1e-6 {
                all_in = false;
            }
            min_signed = min_signed.min(signed);
        }
        let m = if all_in {
            min_signed
        } else {
            // Negative distance to nearest hull edge when outside.
            let mut best = f64::MAX;
            for i in 0..hull.len() {
                let a = hull[i];
                let b = hull[(i + 1) % hull.len()];
                let e = [b[0] - a[0], b[1] - a[1]];
                let ll = e[0] * e[0] + e[1] * e[1];
                let t = if ll > 1e-12 { (((q[0] - a[0]) * e[0] + (q[1] - a[1]) * e[1]) / ll).clamp(0.0, 1.0) } else { 0.0 };
                let dx = q[0] - (a[0] + t * e[0]);
                let dy = q[1] - (a[1] + t * e[1]);
                best = best.min(dx.hypot(dy));
            }
            -best
        };
        (all_in, m)
    } else {
        (false, 0.0)
    };
    StabilityReport {
        com_mm: [round2(com[0]), round2(com[1]), round2(com[2])],
        ground_z_mm: if z_min < f64::MAX { round2(z_min) } else { 0.0 },
        ground_hull_area_mm2: round2(area),
        com_inside_support: inside,
        stability_margin_mm: round2(margin),
    }
}

/// Run the full pure-Rust verification suite with per-stage timing.
pub fn verify_assembly(parts: &[Part], separable: &[&str], opts: &VerifyOpts) -> VerifyReport {
    let t_all = Instant::now();

    let t0 = Instant::now();
    let faults: Vec<String> = parts.iter().flat_map(|p| p.faults()).collect();
    let ms_faults = t0.elapsed().as_secs_f64() * 1000.0;

    let t1 = Instant::now();
    let floating_parts = crate::touch::assembly_connected(parts, separable, opts.connect_gap_mm).err();
    let ms_conn = t1.elapsed().as_secs_f64() * 1000.0;

    let t2 = Instant::now();
    let self_intersections = check_self_intersections(parts);
    let ms_si = t2.elapsed().as_secs_f64() * 1000.0;

    let t3 = Instant::now();
    let uvs = check_uvs(parts, opts.tex_size, opts.uv_overlap_texels, opts.max_uv_stretch);
    let ms_uv = t3.elapsed().as_secs_f64() * 1000.0;

    let t4 = Instant::now();
    let leaks = check_orthographic_leaks(parts, opts.leak_res);
    let ms_leaks = t4.elapsed().as_secs_f64() * 1000.0;

    let t5 = Instant::now();
    let stability = check_stability(parts, opts.ground_tol_mm);
    let ms_stab = t5.elapsed().as_secs_f64() * 1000.0;

    let ok_strict = if opts.uv_packed {
        // Exact 8-gate parity with mesh_check.py --self-intersections --strict.
        self_intersections.same_mesh_crossings == 0
            && self_intersections.coplanar_pairs == 0
            && self_intersections.degenerate_triangles == 0
            && uvs.total_zero_area_uv == 0
            && uvs.total_outside_0_1 == 0
            && uvs.total_overlap_pairs == 0
            && uvs.total_folded_uv == 0
            && uvs.max_part_p90_stretch <= opts.max_uv_stretch
    } else {
        faults.is_empty()
            && floating_parts.is_none()
            && self_intersections.same_mesh_crossings == 0
            && self_intersections.coplanar_pairs == 0
            && self_intersections.degenerate_triangles == 0
            && uvs.total_zero_area_uv == 0
    };

    VerifyReport {
        ok_strict,
        faults,
        floating_parts,
        self_intersections,
        uvs,
        leaks,
        stability,
        timings_ms: VerifyTimingsMs {
            faults: round2(ms_faults),
            connectivity: round2(ms_conn),
            self_intersections: round2(ms_si),
            uvs: round2(ms_uv),
            leaks: round2(ms_leaks),
            stability: round2(ms_stab),
            total: round2(t_all.elapsed().as_secs_f64() * 1000.0),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_p(name: &str, lo: V3, hi: V3) -> Part {
        let [x0, y0, z0] = lo;
        let [x1, y1, z1] = hi;
        let v = vec![
            [x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0],
            [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1],
        ];
        let t = vec![
            [0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7],
            [0, 1, 5], [0, 5, 4], [2, 3, 7], [2, 7, 6],
            [0, 4, 7], [0, 7, 3], [1, 2, 6], [1, 6, 5],
        ];
        Part::from_tris(name, FITTING, v, t)
    }

    #[test]
    fn verify_catches_floating_and_passes_connected() {
        let a = box_p("a", [0.0, 0.0, 0.0], [20.0, 20.0, 10.0]);
        let b = box_p("b", [5.0, 5.0, 10.0], [15.0, 15.0, 20.0]);
        let f = box_p("f", [50.0, 0.0, 0.0], [60.0, 10.0, 10.0]);
        let r_ok = verify_assembly(&[a.clone(), b.clone()], &[], &VerifyOpts::default());
        assert!(r_ok.floating_parts.is_none());
        let r_bad = verify_assembly(&[a, b, f], &[], &VerifyOpts::default());
        assert!(r_bad.floating_parts.is_some());
        assert!(!r_bad.ok_strict);
    }

    #[test]
    fn verify_uvs_catches_zero_stretch_and_overlap() {
        let mut p = box_p("u", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        // Force valid non-overlapping unit square on first two tris, overlap on second tri, zero-area on third, stretched on fourth.
        for u in &mut p.uv {
            *u = [[0.01, 0.01], [0.05, 0.01], [0.01, 0.05]];
        }
        p.uv[2] = [[0.5, 0.5], [0.5, 0.5], [0.6, 0.6]];
        p.uv[3] = [[0.1, 0.1], [0.9, 0.1], [0.1, 0.11]];
        let rep = check_uvs(&[p], 2048, 0.25, 2.0);
        assert_eq!(rep.total_zero_area_uv, 1);
        assert!(rep.total_overlap_pairs >= 1);
        let m = rep.materials.values().next().unwrap();
        assert!(m.max_stretch > 2.0, "expected stretched UV, got {}", m.max_stretch);
    }

    #[test]
    fn verify_interpart_coplanar_vs_back_to_back_and_degen() {
        let a = box_p("a", [0.0, 0.0, 0.0], [20.0, 20.0, 10.0]);
        let b_contact = box_p("b", [2.0, 2.0, 10.0], [18.0, 18.0, 20.0]); // back-to-back contact at z=10
        let r_ok = check_self_intersections(&[a.clone(), b_contact]);
        assert_eq!(r_ok.coplanar_pairs, 0, "back-to-back contact must pass");
        assert_eq!(r_ok.degenerate_triangles, 0);

        let b_zfight = box_p("c", [2.0, 2.0, 0.0], [18.0, 18.0, 10.005]); // top face 0.005 mm from a's top face
        let r_bad = check_self_intersections(&[a.clone(), b_zfight]);
        assert_eq!(r_bad.coplanar_pairs, 1, "same-facing 0.005 mm overlap must fail");

        let mut d = box_p("d", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        d.v.push([0.0, 0.0, 0.0]);
        let base = (d.v.len() - 1) as u32;
        d.t.push([0, 0, base]);
        d.uv.push([[0.0, 0.0], [0.1, 0.0], [0.0, 0.1]]);
        let r_deg = check_self_intersections(&[d]);
        assert_eq!(r_deg.degenerate_triangles, 1);
    }

    #[test]
    fn verify_per_part_uv_fold_and_uv_packed_strict() {
        let mut p1 = box_p("p1", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let mut p2 = box_p("p2", [20.0, 0.0, 0.0], [30.0, 10.0, 10.0]);
        for (i, u) in p1.uv.iter_mut().enumerate() {
            let x = (i as f64) * 0.06;
            *u = [[x, 0.05], [x + 0.04, 0.05], [x, 0.09]];
        }
        // Opposite winding on p2 as a whole is NOT a fold when measured per-part!
        for (i, u) in p2.uv.iter_mut().enumerate() {
            let x = (i as f64) * 0.06;
            *u = [[x, 0.05], [x, 0.09], [x + 0.04, 0.05]];
        }
        let r_ok = check_uvs(&[p1.clone(), p2], 2048, 0.25, 2.0);
        assert_eq!(r_ok.total_folded_uv, 0, "opposite winding across separate parts is not a fold");

        // Flipping one triangle inside p1 IS a fold.
        p1.uv[0] = [p1.uv[0][0], p1.uv[0][2], p1.uv[0][1]];
        let r_fold = check_uvs(&[p1.clone()], 2048, 0.25, 2.0);
        assert_eq!(r_fold.total_folded_uv, 1);

        let vrep = verify_assembly(&[p1], &[], &VerifyOpts { uv_packed: true, ..Default::default() });
        assert!(!vrep.ok_strict, "uv_packed strict mode must fail on folded UV");
    }

    #[test]
    fn verify_uv_mip_bleed_distinguishes_gutter_vs_tight_islands() {
        // Two disjoint islands separated by 0.004 (~8 px at 2048, 4 cells at 1024) -> zero mip-1 bleed.
        let mut p_ok = box_p("ok_gut", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        p_ok.t.truncate(2);
        p_ok.uv = vec![
            [[0.10, 0.10], [0.20, 0.10], [0.10, 0.20]],
            [[0.204, 0.10], [0.304, 0.10], [0.204, 0.20]],
        ];
        let r_ok = check_uvs(&[p_ok], 2048, 0.25, 2.0);
        assert_eq!(r_ok.total_overlap_pairs, 0);
        assert_eq!(r_ok.total_mip_bleed_cells, 0);
        assert!(r_ok.min_uv_occupancy > 0.0);

        // Two disjoint vertical-edge islands 0.0002 apart (~0.4 px at 2048, sharing the same 1024 cell column) -> 0 polygon overlap, >0 mip-1 bleed.
        let mut p_bleed = box_p("tight_gut", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        p_bleed.t.truncate(2);
        p_bleed.uv = vec![
            [[0.10, 0.10], [0.1999, 0.10], [0.1999, 0.30]],
            [[0.2001, 0.10], [0.30, 0.10], [0.2001, 0.30]],
        ];
        let r_bleed = check_uvs(&[p_bleed], 2048, 0.25, 2.0);
        assert_eq!(r_bleed.total_overlap_pairs, 0, "non-overlapping polygons must not trigger polygon overlap");
        assert!(r_bleed.total_mip_bleed_cells > 0, "0.4 px gutter must trigger mip-1 bleed cell");
    }

    #[test]
    fn verify_self_intersections_catches_crossing_quad() {
        let mut a = box_p("cross", [0.0, 0.0, 0.0], [20.0, 20.0, 20.0]);
        let base = a.v.len() as u32;
        a.v.extend([[10.0, -5.0, 10.0], [10.0, 25.0, 10.0], [30.0, 10.0, 10.0]]);
        a.t.push([base, base + 1, base + 2]);
        a.uv.push([[0.0, 0.0], [0.1, 0.0], [0.0, 0.1]]);
        let rep = check_self_intersections(&[a]);
        assert!(rep.same_mesh_crossings >= 1, "expected self-intersection");
    }

    #[test]
    fn verify_leaks_spots_open_floor_hole_vs_sealed_box() {
        let sealed = box_p("sealed", [0.0, 0.0, 0.0], [40.0, 40.0, 20.0]);
        assert_eq!(check_orthographic_leaks(&[sealed], 32).total_interior_void_cells, 0);
        // Frame with hollow middle: rays along +Z/-Z pass right through the interior void.
        let p0 = box_p("w0", [0.0, 0.0, 0.0], [40.0, 5.0, 20.0]);
        let p1 = box_p("w1", [0.0, 35.0, 0.0], [40.0, 40.0, 20.0]);
        let p2 = box_p("w2", [0.0, 5.0, 0.0], [5.0, 35.0, 20.0]);
        let p3 = box_p("w3", [35.0, 5.0, 0.0], [40.0, 35.0, 20.0]);
        let lr = check_orthographic_leaks(&[p0, p1, p2, p3], 32);
        assert!(lr.total_interior_void_cells > 0, "expected interior void cells for hollow frame");
    }

    #[test]
    fn verify_stability_spots_overhanging_l_bracket() {
        let cube = box_p("cube", [-10.0, -10.0, 0.0], [10.0, 10.0, 20.0]);
        let sc = check_stability(&[cube], 1.0);
        assert!(sc.com_inside_support && sc.stability_margin_mm > 5.0);

        let foot = box_p("foot", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let arm = box_p("arm", [0.0, 0.0, 10.0], [100.0, 10.0, 20.0]);
        let sl = check_stability(&[foot, arm], 1.0);
        assert!(!sl.com_inside_support && sl.stability_margin_mm < 0.0);
    }
}
