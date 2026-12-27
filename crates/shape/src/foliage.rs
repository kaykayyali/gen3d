//! Photorealistic botanical tree, conifer, and stump geometry engine.
//!
//! Produces pure-Rust watertight closed manifold meshes with:
//! - Multi-order Weber-Penn-style asymmetric fluted branching skeletons packed into a single
//!   multi-shell bark `Part` (zero CSG merge overhead, strictly flat `Z = 0` root flare).
//! - True 3D volumetric closed-manifold folded ovate leaf blades and conifer needle-frond
//!   shoots (8-triangle octahedron-topology solids with V-dihedral midrib lift, positive
//!   signed volume, and midrib-aligned real-scale UVs) sorted into three light-exposure
//!   material buckets (`deep`, `mid`, `sun`/`tip`).
//! - Zero flat 2-poly cards, zero sphere/icosphere blobs.

use crate::{add, cross, dot, frames, len, mul, side, sub, unit, Material, Part, UV_TILE_MM, V3};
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

/// Append one closed variable-radius fluted organic branch/trunk shell into shared mesh buffers.
///
/// Each shell allocates fresh vertex indices so multiple shells safely pack into a single
/// multi-shell watertight manifold `Part` with zero CSG overhead. When `flat_base` is true and
/// the first segment is vertical-ish (`|z_dir| > 0.5`), all bottom-ring vertices and the bottom
/// cap center are clamped strictly onto `pts[0][2]` so the base rests dead-flush on the ground.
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
    let furrow_freq = n_flutes as f64 * 2.0 + 1.0;
    let fs = frames(pts);

    let mut s = vec![0.0; m];
    for i in 1..m {
        s[i] = s[i - 1] + len(sub(pts[i], pts[i - 1]));
    }
    let s_tot = s[m - 1].max(1e-6);

    let clamp_base = flat_base && fs[0].z[2].abs() > 0.5;
    let base_v = verts.len() as u32;
    let tri_start = tris.len();

    let mut mean_r_sum = 0.0;
    for (i, fr) in fs.iter().enumerate() {
        let t = (s[i] / s_tot).clamp(0.0, 1.0);
        let base_r = radii[i].max(1.5);
        mean_r_sum += base_r;
        let flare_env = flare * (1.0 - t).powf(2.6);
        for k in 0..n {
            let theta = TAU * k as f64 / n as f64;
            let lobe = (n_flutes as f64 * theta + twist * t).cos().max(0.0).powf(0.8);
            let flare_term = flare_env * (0.45 + 0.55 * lobe);
            let furrow_term = furrow * (furrow_freq * theta + twist * 1.6 * t).sin();
            let scale = (1.0 + flare_term + furrow_term).max(0.45);
            let r = (base_r * scale).max(1.5);
            let mut p = fr.p(r * theta.cos(), r * theta.sin(), 0.0);
            if i == 0 && clamp_base {
                p[2] = pts[0][2];
            }
            verts.push(p);
        }
    }

    let mean_r = (mean_r_sum / m as f64).max(1.5);
    let circ = (mean_r * TAU).max(12.0);
    let uv_inv = 1.0 / UV_TILE_MM;

    for i in 0..m - 1 {
        let v0 = s[i] * uv_inv;
        let v1 = s[i + 1] * uv_inv;
        for k in 0..n {
            let k1 = (k + 1) % n;
            let a = base_v + (i * n + k) as u32;
            let b = base_v + (i * n + k1) as u32;
            let c = base_v + ((i + 1) * n + k1) as u32;
            let d = base_v + ((i + 1) * n + k) as u32;
            let u0 = (circ * k as f64 / n as f64) * uv_inv;
            let u1 = (circ * (k + 1) as f64 / n as f64) * uv_inv;
            tris.push([a, b, c]);
            uvs.push([[u0, v0], [u1, v0], [u1, v1]]);
            tris.push([a, c, d]);
            uvs.push([[u0, v0], [u1, v1], [u0, v1]]);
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
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    let mut uvs = Vec::new();
    append_branch_shell(
        &mut verts, &mut tris, &mut uvs, pts, radii, flare, flutes, twist, furrow, sides, true,
    )?;
    let part = Part { name: name.into(), material, v: verts, t: tris, uv: uvs };
    let faults = part.faults();
    if !faults.is_empty() {
        return Err(format!("fluted_branch {name}: {}", faults.join("; ")));
    }
    Ok(part)
}

/// Append a single closed 8-triangle watertight folded ovate 3D leaf blade (6 vertices, 12 edges).
///
/// The left and right blade halves lift upward by `dihedral_deg` (typically 22°–28° for broad leaves,
/// 28°–36° for conifer needle-frond shoots) so directional sunlight illuminates each half differently.
/// The midrib spine ridge and bottom keel are separated by `thickness` (3–5 mm) giving strictly
/// positive volume: `V = (1/3) * length * (width/2) * thickness`.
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
    let l = length.max(18.0);
    let hw = (width * 0.5).max(6.0);
    let ht = (thickness * 0.5).max(1.5);
    let fwd = unit(dir);
    let mut up_ref = up_hint;
    if dot(fwd, unit(up_ref)).abs() > 0.96 {
        up_ref = side(fwd);
    }
    // Right-handed frame (fwd, left, up): cross(fwd, left) == up
    let left = unit(cross(up_ref, fwd));
    let up = cross(fwd, left);

    let wing_z = hw * dihedral_deg.to_radians().sin();
    let mid_x = 0.44 * l;
    let spine_x = 0.46 * l;

    let locals: [[f64; 3]; 6] = [
        [0.0, 0.0, 0.0],                       // 0: petiole base
        [mid_x, hw, wing_z + arch * 0.35],     // 1: left mid-blade (+V dihedral lift)
        [mid_x, -hw, wing_z + arch * 0.35],    // 2: right mid-blade (+V dihedral lift)
        [l, 0.0, -droop],                      // 3: drooping/curled apex tip
        [spine_x, 0.0, arch + ht],             // 4: top midrib spine ridge
        [spine_x, 0.0, arch - ht],             // 5: bottom midrib keel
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

    // Closed octahedron-topology 8 triangles (4 top, 4 bottom), strictly outward in (fwd, left, up).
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

/// Internal queued 3D leaf or conifer needle-frond shoot awaiting exposure-sorted material bucketing.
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
}

/// Sort queued leaves by light exposure and split into 3 single-material closed manifold `Part`s.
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
        let mut verts = Vec::with_capacity(group.len() * 6);
        let mut tris = Vec::with_capacity(group.len() * 8);
        let mut uvs = Vec::with_capacity(group.len() * 8);
        for lf in group {
            append_leaf_3d(
                &mut verts, &mut tris, &mut uvs,
                lf.origin, lf.dir, lf.up,
                lf.length, lf.width, lf.thickness,
                lf.dihedral_deg, lf.arch, lf.droop,
            );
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

/// Evaluate point and approximate unit tangent along a polyline at normalized parameter `t` in `[0, 1]`.
fn sample_polyline(pts: &[V3], radii: &[f64], t: f64) -> (V3, V3, f64) {
    let segs = pts.len() - 1;
    let f = (t.clamp(0.0, 1.0)) * segs as f64;
    let idx = (f.floor() as usize).min(segs - 1);
    let lt = f - idx as f64;
    let p = add(mul(pts[idx], 1.0 - lt), mul(pts[idx + 1], lt));
    let d = unit(sub(pts[idx + 1], pts[idx]));
    let r = radii[idx] * (1.0 - lt) + radii[idx + 1] * lt;
    (p, d, r)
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
        // Quadratic blend of elevation angle for phototropic upward curve or conifer droop-then-upturn.
        let omt = 1.0 - t;
        let elev = omt * omt * elev_start + 2.0 * omt * t * elev_mid + t * t * elev_end;
        cur_az += rng.signed() * sway;
        let ce = elev.cos();
        let dir = [cur_az.cos() * ce, cur_az.sin() * ce, elev.sin()];
        cur = add(cur, mul(dir, step));
        pts.push(cur);
        // Subtle natural concave taper from fork flare to tip.
        let tr = r0 + (r1 - r0) * t.powf(0.82);
        radii.push(tr.max(1.5));
    }
    (pts, radii)
}

/// Populate a twig/bough tip cluster with an organic rosette spray of true 3D curved leaves.
#[allow(clippy::too_many_arguments)]
fn emit_leaf_rosette(
    out: &mut Vec<LeafSpec>,
    center: V3,
    twig_dir: V3,
    count: usize,
    leaf_len_base: f64,
    spread_r: f64,
    tree_h: f64,
    canopy_r: f64,
    crown_z0: f64,
    rng: &mut Rng,
) {
    let td = unit(twig_dir);
    let u = side(td);
    let v = cross(td, u);
    let golden_angle = 2.399_963_229_728_653;
    let az_base = rng.range(0.0, TAU);
    for i in 0..count {
        let frac = if count <= 1 { 0.5 } else { i as f64 / (count - 1) as f64 };
        let az = az_base + i as f64 * golden_angle + rng.signed() * 0.36;
        let radial = add(mul(u, az.cos()), mul(v, az.sin()));

        // Place leaf origins along a tight spray sphere/cone around the twig tip with small natural gaps.
        let along = (frac - 0.35) * spread_r * 0.9 + rng.signed() * spread_r * 0.25;
        let out_dist = spread_r * (0.28 + 0.72 * rng.next().sqrt());
        let origin = add(center, add(mul(td, along), mul(radial, out_dist)));

        // Outward-and-slightly-upward fan with natural drooping variation.
        let pitch_bias = rng.range(-0.42, 0.76);
        let leaf_dir = unit(add(mul(radial, 0.78), add(mul(td, 0.42), [0.0, 0.0, pitch_bias])));
        let roll = rng.signed() * 0.45;
        let up_hint = unit(add([0.0, 0.0, 1.0], mul(cross(leaf_dir, [0.0, 0.0, 1.0]), roll)));

        let l_len = leaf_len_base * rng.range(0.76, 1.24);
        let l_wid = l_len * rng.range(0.54, 0.72);
        let l_thick = rng.range(3.2, 5.2);
        let dihedral = rng.range(22.0, 28.0);
        let arch = l_len * rng.range(0.05, 0.11);
        let droop = l_len * rng.range(0.08, 0.19);

        let z_norm = ((origin[2] - crown_z0) / (tree_h - crown_z0).max(200.0)).clamp(0.0, 1.0);
        let r_norm = (origin[0].hypot(origin[1]) / canopy_r.max(200.0)).clamp(0.0, 1.2);
        let exposure = 0.56 * z_norm + 0.44 * r_norm + rng.signed() * 0.14;

        out.push(LeafSpec {
            origin,
            dir: leaf_dir,
            up: up_hint,
            length: l_len,
            width: l_wid,
            thickness: l_thick,
            dihedral_deg: dihedral,
            arch,
            droop,
            exposure,
        });
    }
}

/// Pure-Rust photorealistic asymmetric deciduous tree with Weber-Penn orders 0–3 and true 3D folded leaves.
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
    let h = height.max(800.0);
    let cr = canopy_r.max(500.0);
    let mut rng = Rng::new(seed ^ 0xD1B5_4A32_D192_ED03);

    let (bark_sides, twig_sides, n_primary, n_boughs_per_limb, add_order3, target_leaves) = if detail >= 2 {
        (20usize, 8usize, 8usize, 4usize, true, 2800usize)
    } else if detail == 1 {
        (14usize, 6usize, 7usize, 3usize, true, 1600usize)
    } else {
        (10usize, 5usize, 5usize, 3usize, false, 800usize)
    };

    let trunk_r = (h * 0.044).min(cr * 0.17).max(65.0);
    let crown_z0 = h * rng.range(0.28, 0.38);
    let lean_az = rng.range(0.0, TAU);
    let lean_x = lean_az.cos() * trunk_r * rng.range(0.8, 1.8);
    let lean_y = lean_az.sin() * trunk_r * rng.range(0.8, 1.8);

    // Order 0: gnarled leaning fluted trunk with vertical base segment at exact Z = 0.0
    let trunk_pts = vec![
        [0.0, 0.0, 0.0],
        [0.0, 0.0, trunk_r * 0.90],
        [lean_x * 0.28 + rng.signed() * trunk_r * 0.25, lean_y * 0.28 + rng.signed() * trunk_r * 0.25, h * 0.18],
        [lean_x * 0.65 + rng.signed() * trunk_r * 0.30, lean_y * 0.65 + rng.signed() * trunk_r * 0.30, h * 0.34],
        [lean_x * 0.90 + rng.signed() * trunk_r * 0.35, lean_y * 0.90 + rng.signed() * trunk_r * 0.35, h * 0.50],
        [lean_x * 0.72 + rng.signed() * trunk_r * 0.30, lean_y * 0.72 + rng.signed() * trunk_r * 0.30, h * 0.64],
    ];
    let trunk_radii = vec![
        trunk_r * 1.25,
        trunk_r * 0.96,
        trunk_r * 0.80,
        trunk_r * 0.66,
        trunk_r * 0.46,
        trunk_r * 0.24,
    ];

    let mut b_verts = Vec::new();
    let mut b_tris = Vec::new();
    let mut b_uvs = Vec::new();

    let flare = rng.range(0.95, 1.25);
    let twist = rng.range(0.32, 0.58) * if rng.next() > 0.5 { 1.0 } else { -1.0 };
    append_branch_shell(
        &mut b_verts, &mut b_tris, &mut b_uvs,
        &trunk_pts, &trunk_radii, flare, 6, twist, 0.068, bark_sides, true,
    )?;

    // Track twig tip anchors for foliage rosettes: (tip_pos, tip_dir, weight)
    let mut leaf_anchors: Vec<(V3, V3, f64)> = Vec::new();

    // Order 1: primary scaffold limbs (wide asymmetric 46°–74° split, phototropic curve)
    let limb_segs = if detail >= 2 { 5 } else { 4 };
    let bough_segs = if detail >= 2 { 4 } else { 3 };
    let az_offset = rng.range(0.0, TAU);
    let inv_area = 1.0 / (n_primary as f64).sqrt();

    for i in 0..n_primary {
        let t_attach = rng.range(0.36, 0.88);
        let (p_trunk, _t_dir, r_parent) = sample_polyline(&trunk_pts, &trunk_radii, t_attach);
        // Push limb slightly up/inward so its base cap is deeply embedded inside the trunk.
        let az = az_offset + TAU * i as f64 / n_primary as f64 + rng.signed() * 0.42;
        let split_from_vert = rng.range(46.0, 74.0_f64).to_radians();
        let elev_start = (std::f64::consts::FRAC_PI_2 - split_from_vert).max(0.22);
        let elev_mid = elev_start + rng.range(-0.10, 0.16);
        let elev_end = elev_start + rng.range(0.06, 0.34);

        let is_crown = i == n_primary - 1;
        let reach = if is_crown {
            cr * rng.range(0.46, 0.68)
        } else {
            cr * rng.range(0.82, 1.14) * (1.10 - 0.18 * t_attach)
        };
        let r0 = (r_parent * (0.64 + 0.38 * inv_area)).min(r_parent * 0.92).max(16.0);
        let r1 = (r0 * 0.28).max(8.0);
        let (l_pts, l_rad) = build_curved_branch(
            p_trunk, az, reach,
            if is_crown { elev_start.max(0.92) } else { elev_start },
            if is_crown { elev_mid.max(1.02) } else { elev_mid },
            if is_crown { elev_end.max(1.08) } else { elev_end },
            r0, r1, limb_segs, 0.18, &mut rng,
        );
        append_branch_shell(
            &mut b_verts, &mut b_tris, &mut b_uvs,
            &l_pts, &l_rad, 0.18, 4, rng.signed() * 0.3, 0.04, (bark_sides - 2).max(7), false,
        )?;

        // Order 2: secondary boughs forking outward into varied sub-crown clusters
        let side_sign = if i % 2 == 0 { 1.0 } else { -1.0 };
        for j in 0..n_boughs_per_limb {
            let bt = rng.range(0.38, 0.96);
            let (p_limb, dir_limb, r_limb) = sample_polyline(&l_pts, &l_rad, bt);
            let base_az = dir_limb[1].atan2(dir_limb[0]);
            let fork_dir = if j == n_boughs_per_limb - 1 {
                rng.signed() * 0.35
            } else {
                side_sign * (if j % 2 == 0 { 1.0 } else { -1.0 }) * rng.range(0.45, 0.95)
            };
            let b_az = base_az + fork_dir;
            let b_len = cr * rng.range(0.30, 0.52) * (1.0 - 0.25 * bt);
            let base_elev = dir_limb[2].clamp(-0.9, 0.9).asin();
            let b_r0 = (r_limb * 0.78).max(9.0);
            let b_r1 = (b_r0 * 0.32).max(4.0);
            let (b_pts, b_rad) = build_curved_branch(
                p_limb, b_az, b_len,
                base_elev + rng.range(-0.18, 0.24),
                base_elev + rng.range(-0.08, 0.32),
                base_elev + rng.range(0.05, 0.42),
                b_r0, b_r1, bough_segs, 0.22, &mut rng,
            );
            append_branch_shell(
                &mut b_verts, &mut b_tris, &mut b_uvs,
                &b_pts, &b_rad, 0.10, 3, 0.0, 0.025, twig_sides, false,
            )?;

            for &(bt_anc, bw) in &[(0.55, 0.72), (0.85, 0.90), (1.0, 1.05)] {
                let (bp, bd, _) = sample_polyline(&b_pts, &b_rad, bt_anc);
                leaf_anchors.push((bp, bd, bw));
            }

            if add_order3 {
                // Order 3: fine terminal twigs radiating through crown exterior
                let n_twigs = if detail >= 2 { 4 } else { 3 };
                for _k in 0..n_twigs {
                    let tt = rng.range(0.48, 1.0);
                    let (p_bough, dir_bough, r_bough) = sample_polyline(&b_pts, &b_rad, tt);
                    let tw_az = dir_bough[1].atan2(dir_bough[0]) + rng.signed() * 1.15;
                    let tw_elev = dir_bough[2].clamp(-0.85, 0.85).asin() + rng.range(-0.22, 0.48);
                    let tw_len = cr * rng.range(0.14, 0.28);
                    let tw_r0 = (r_bough * 0.72).max(4.0);
                    let tw_r1 = (tw_r0 * 0.36).max(2.0);
                    let (tw_pts, tw_rad) = build_curved_branch(
                        p_bough, tw_az, tw_len,
                        tw_elev, tw_elev + rng.range(-0.08, 0.18), tw_elev + rng.range(-0.05, 0.26),
                        tw_r0, tw_r1, 2, 0.15, &mut rng,
                    );
                    append_branch_shell(
                        &mut b_verts, &mut b_tris, &mut b_uvs,
                        &tw_pts, &tw_rad, 0.0, 3, 0.0, 0.0, 5, false,
                    )?;
                    let (mid, mdir, _) = sample_polyline(&tw_pts, &tw_rad, 0.60);
                    let (tip, tdir, _) = sample_polyline(&tw_pts, &tw_rad, 1.0);
                    leaf_anchors.push((mid, mdir, 0.75));
                    leaf_anchors.push((tip, tdir, 1.0));
                }
            }
        }
        // Crown along the outer third of each primary limb so interior dome stays layered and lush
        for &(lt_anc, lw) in &[(0.72, 0.85), (1.0, 1.15)] {
            let (ltip, ldir, _) = sample_polyline(&l_pts, &l_rad, lt_anc);
            leaf_anchors.push((ltip, ldir, lw));
        }
    }

    // Add a central leader spray slightly above the trunk top so no unnatural bald hole sits overhead
    let (top_p, _top_d, _) = sample_polyline(&trunk_pts, &trunk_radii, 1.0);
    let leader_len = (h * 0.24).max(320.0);
    let (ld_pts, ld_rad) = build_curved_branch(
        top_p, rng.range(0.0, TAU), leader_len,
        1.18, 1.24, 1.10, trunk_radii[trunk_radii.len() - 1] * 0.82, 5.0, 3, 0.14, &mut rng,
    );
    append_branch_shell(
        &mut b_verts, &mut b_tris, &mut b_uvs,
        &ld_pts, &ld_rad, 0.0, 3, 0.0, 0.02, twig_sides, false,
    )?;
    for &lt in &[0.55, 0.80, 1.0] {
        let (lp, ld, _) = sample_polyline(&ld_pts, &ld_rad, lt);
        leaf_anchors.push((lp, ld, 1.1));
    }

    let bark_part = Part {
        name: format!("{name}_bark"),
        material: m_bark,
        v: b_verts,
        t: b_tris,
        uv: b_uvs,
    };
    let bark_faults = bark_part.faults();
    if !bark_faults.is_empty() {
        return Err(format!("realistic_deciduous_tree {name}_bark: {}", bark_faults.join("; ")));
    }

    // Distribute target leaf count across all rosette anchors proportional to anchor weight
    let w_sum: f64 = leaf_anchors.iter().map(|a| a.2).sum::<f64>().max(1.0);
    let scale_factor = (cr / 2000.0).clamp(0.55, 1.75);
    let leaf_len_base = if detail >= 2 {
        175.0 * scale_factor
    } else if detail == 1 {
        205.0 * scale_factor
    } else {
        235.0 * scale_factor
    };
    let spread_r = (if detail >= 2 { 300.0 } else if detail == 1 { 340.0 } else { 380.0 }) * scale_factor;

    let mut leaf_specs = Vec::with_capacity(target_leaves + 64);
    let mut assigned = 0usize;
    for (idx, &(pos, dir, w)) in leaf_anchors.iter().enumerate() {
        let count = if idx + 1 == leaf_anchors.len() {
            target_leaves.saturating_sub(assigned).max(4)
        } else {
            ((target_leaves as f64 * w / w_sum).round() as usize).max(4)
        };
        assigned += count;
        emit_leaf_rosette(
            &mut leaf_specs, pos, dir, count, leaf_len_base, spread_r,
            h, cr, crown_z0, &mut rng,
        );
    }

    let mut parts = Vec::with_capacity(4);
    parts.push(bark_part);
    let leaf_parts = build_leaf_parts(
        leaf_specs,
        &format!("{name}_leaves_deep"),
        &format!("{name}_leaves_mid"),
        &format!("{name}_leaves_sun"),
        m_leaf_deep,
        m_leaf_mid,
        m_leaf_sun,
    )?;
    parts.extend(leaf_parts);
    Ok(parts)
}

/// Emit 3D tapered evergreen needle-frond shoot blades fanning along a conifer bough or sub-shoot.
#[allow(clippy::too_many_arguments)]
fn emit_conifer_shoots(
    out: &mut Vec<LeafSpec>,
    pts: &[V3],
    radii: &[f64],
    count: usize,
    shoot_len_base: f64,
    tree_h: f64,
    canopy_r: f64,
    crown_z0: f64,
    is_leader: bool,
    rng: &mut Rng,
) {
    if count == 0 {
        return;
    }
    let up_world = [0.0, 0.0, 1.0];
    for i in 0..count {
        let frac = (i as f64 + rng.range(0.15, 0.85)) / count as f64;
        let t = if is_leader { frac } else { 0.08 + 0.92 * frac };
        let (p, dir, r_b) = sample_polyline(pts, radii, t);
        let lat_right = unit(cross(dir, if dir[2].abs() > 0.92 { [1.0, 0.0, 0.0] } else { up_world }));
        let lat_up = cross(lat_right, dir);

        // Cycle left, right, upper-left, and upper-right tufts fanning forward at 35°–65°.
        let side_sel = i % 4;
        let fan_angle = rng.range(35.0, 65.0_f64).to_radians();
        let pitch_up = if is_leader { rng.range(0.28, 0.65) } else { rng.range(-0.14, 0.34) };
        let out_vec = if is_leader {
            let az = i as f64 * 2.399_96 + rng.signed() * 0.3;
            let horiz = [az.cos(), az.sin(), 0.0];
            unit(add(mul(dir, 0.65), mul(horiz, 0.78)))
        } else {
            let wing = match side_sel {
                0 => lat_right,
                1 => mul(lat_right, -1.0),
                2 => unit(add(mul(lat_right, 0.65), mul(lat_up, 0.76))),
                _ => unit(add(mul(lat_right, -0.65), mul(lat_up, 0.76))),
            };
            unit(add(mul(dir, fan_angle.cos()), add(mul(wing, fan_angle.sin()), mul(lat_up, pitch_up))))
        };

        let origin = add(p, mul(out_vec, (r_b * 0.45).min(12.0)));
        let taper_env = 1.16 - 0.46 * t;
        let s_len = shoot_len_base * taper_env * rng.range(0.80, 1.24);
        let s_wid = s_len * rng.range(0.44, 0.60);
        let s_thick = rng.range(3.2, 5.4);
        let dihedral = rng.range(28.0, 36.0);
        let arch = s_len * rng.range(0.06, 0.13);
        let droop = s_len * rng.range(0.02, 0.10);

        let z_norm = ((origin[2] - crown_z0) / (tree_h - crown_z0).max(200.0)).clamp(0.0, 1.0);
        let r_norm = (origin[0].hypot(origin[1]) / canopy_r.max(200.0)).clamp(0.0, 1.2);
        let exposure = 0.50 * z_norm + 0.38 * r_norm + 0.12 * t + rng.signed() * 0.12;

        out.push(LeafSpec {
            origin,
            dir: out_vec,
            up: lat_up,
            length: s_len,
            width: s_wid,
            thickness: s_thick,
            dihedral_deg: dihedral,
            arch,
            droop,
            exposure,
        });
    }
}

/// Pure-Rust photorealistic asymmetric conifer/spruce tree with irregular whorls and 3D needle-frond shoots.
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
    let h = height.max(900.0);
    let cr = canopy_r.max(450.0);
    let mut rng = Rng::new(seed ^ 0x94D0_49BB_1331_11EB);

    let (bark_sides, bough_sides, n_whorls, target_shoots) = if detail >= 2 {
        (20usize, 7usize, 14usize, 2800usize)
    } else if detail == 1 {
        (14usize, 6usize, 11usize, 1500usize)
    } else {
        (10usize, 5usize, 8usize, 750usize)
    };

    let trunk_r = (h * 0.038).min(cr * 0.16).max(58.0);
    let crown_z0 = h * 0.18;
    let sway_az = rng.range(0.0, TAU);
    let sway_amp = trunk_r * rng.range(0.4, 1.1);

    // Tall fluted tapering trunk with strictly vertical base segment at exact Z = 0.0
    let trunk_pts = vec![
        [0.0, 0.0, 0.0],
        [0.0, 0.0, trunk_r * 0.85],
        [sway_az.cos() * sway_amp * 0.35, sway_az.sin() * sway_amp * 0.35, h * 0.28],
        [sway_az.cos() * sway_amp * 0.72 + rng.signed() * trunk_r * 0.18, sway_az.sin() * sway_amp * 0.72, h * 0.56],
        [sway_az.cos() * sway_amp * 0.40, sway_az.sin() * sway_amp * 0.40 + rng.signed() * trunk_r * 0.16, h * 0.82],
        [rng.signed() * trunk_r * 0.12, rng.signed() * trunk_r * 0.12, h * 0.96],
    ];
    let trunk_radii = vec![
        trunk_r * 1.14,
        trunk_r * 0.96,
        trunk_r * 0.72,
        trunk_r * 0.46,
        trunk_r * 0.20,
        6.0,
    ];

    let mut b_verts = Vec::new();
    let mut b_tris = Vec::new();
    let mut b_uvs = Vec::new();
    append_branch_shell(
        &mut b_verts, &mut b_tris, &mut b_uvs,
        &trunk_pts, &trunk_radii, rng.range(0.70, 0.88), 6, rng.signed() * 0.35, 0.062, bark_sides, true,
    )?;

    // Collect every branch polyline that receives 3D needle-frond shoots: (pts, radii, weight, is_leader)
    let mut shoot_hosts: Vec<(Vec<V3>, Vec<f64>, f64, bool)> = Vec::new();

    let golden_az = 2.399_963_229_728_653;
    let mut az_spin = rng.range(0.0, TAU);
    let bough_segs = if detail >= 2 { 4 } else { 3 };

    for wi in 0..n_whorls {
        let wt = wi as f64 / (n_whorls - 1).max(1) as f64;
        let z_attach = (h * (0.18 + 0.77 * wt) + rng.signed() * h * 0.018).clamp(h * 0.16, h * 0.95);
        let t_trunk = (z_attach / (h * 0.96)).clamp(0.10, 0.96);
        let (p_trunk, _, r_trunk) = sample_polyline(&trunk_pts, &trunk_radii, t_trunk);

        let n_br = if wt < 0.35 {
            if detail >= 2 { 6 } else { 5 }
        } else if wt < 0.72 {
            if detail >= 1 { 5 } else { 4 }
        } else {
            4
        };
        let env_len = cr * (1.0 - wt.powf(0.92) * 0.86);
        // Classic spruce/pine droop-to-upturn profile near bottom, angled up near apex.
        let elev_base_start = -0.34 + wt * 0.74;
        let elev_base_mid = -0.24 + wt * 0.78;
        let elev_base_end = 0.06 + wt * 0.64;

        az_spin += golden_az;
        for bi in 0..n_br {
            let az = az_spin + TAU * bi as f64 / n_br as f64 + rng.signed() * 0.38;
            let b_len = (env_len * rng.range(0.80, 1.18)).max(110.0);
            let b_r0 = (r_trunk * rng.range(0.24, 0.36)).max(5.0);
            let b_r1 = (b_r0 * 0.24).max(2.5);
            // Prevent drooping lower boughs from ever dipping below Z = 0 on short, wide conifers.
            let min_elev = -((p_trunk[2] * 0.65) / b_len).clamp(0.0, 0.90).asin();
            let es = (elev_base_start + rng.signed() * 0.12).max(min_elev);
            let em = (elev_base_mid + rng.signed() * 0.10).max(min_elev * 0.65);
            let ee = (elev_base_end + rng.signed() * 0.14).max(0.04);

            let (bp, br) = build_curved_branch(
                p_trunk, az, b_len, es, em, ee, b_r0, b_r1, bough_segs, 0.12, &mut rng,
            );
            append_branch_shell(
                &mut b_verts, &mut b_tris, &mut b_uvs,
                &bp, &br, 0.12, 3, 0.0, 0.02, bough_sides, false,
            )?;

            // Lateral sub-shoots along lower & mid boughs for lush realistic silhouettes
            let n_lat = if wt < 0.55 {
                if detail >= 2 { 4 } else if detail == 1 { 2 } else { 2 }
            } else if wt < 0.80 && detail >= 1 {
                2
            } else {
                0
            };
            for li in 0..n_lat {
                let side_s = if li % 2 == 0 { 1.0 } else { -1.0 };
                let lt = 0.34 + 0.44 * (li / 2) as f64 / ((n_lat / 2).max(1) as f64) + rng.range(0.0, 0.12);
                let (lp, ld, lr) = sample_polyline(&bp, &br, lt.clamp(0.28, 0.82));
                let laz = ld[1].atan2(ld[0]) + side_s * rng.range(0.55, 0.92);
                let l_len = b_len * rng.range(0.28, 0.46) * (1.0 - 0.30 * lt);
                let l_min_elev = -((lp[2] * 0.65) / l_len.max(1.0)).clamp(0.0, 0.90).asin();
                let lelev = (ld[2].clamp(-0.85, 0.85).asin() + rng.range(-0.08, 0.20)).max(l_min_elev);
                let l_r0 = (lr * 0.72).max(3.5);
                let (sub_p, sub_r) = build_curved_branch(
                    lp, laz, l_len, lelev, lelev + 0.08, lelev + 0.18,
                    l_r0, 2.0, 2, 0.10, &mut rng,
                );
                append_branch_shell(
                    &mut b_verts, &mut b_tris, &mut b_uvs,
                    &sub_p, &sub_r, 0.0, 3, 0.0, 0.0, 5, false,
                )?;
                shoot_hosts.push((sub_p, sub_r, l_len, false));
            }
            shoot_hosts.push((bp, br, b_len, false));
        }
    }

    // Leader spire shoot host along top 12% of trunk
    let (sp0, _, sr0) = sample_polyline(&trunk_pts, &trunk_radii, 0.86);
    let (sp1, _, sr1) = sample_polyline(&trunk_pts, &trunk_radii, 1.0);
    let spire_pts = vec![sp0, [sp1[0], sp1[1], h]];
    let spire_rad = vec![sr0.max(4.0), sr1.max(2.5)];
    shoot_hosts.push((spire_pts, spire_rad, h * 0.24, true));

    let bark_part = Part {
        name: format!("{name}_bark"),
        material: m_bark,
        v: b_verts,
        t: b_tris,
        uv: b_uvs,
    };
    let bark_faults = bark_part.faults();
    if !bark_faults.is_empty() {
        return Err(format!("realistic_conifer_tree {name}_bark: {}", bark_faults.join("; ")));
    }

    let total_w: f64 = shoot_hosts.iter().map(|h| h.2).sum::<f64>().max(1.0);
    let scale_factor = (cr / 2000.0).clamp(0.55, 1.75);
    let shoot_len_base = (if detail >= 2 { 300.0 } else if detail == 1 { 350.0 } else { 400.0 }) * scale_factor;

    let mut shoots = Vec::with_capacity(target_shoots + 64);
    let mut assigned = 0usize;
    for (idx, (pts, rad, w, is_leader)) in shoot_hosts.iter().enumerate() {
        let count = if idx + 1 == shoot_hosts.len() {
            target_shoots.saturating_sub(assigned).max(6)
        } else {
            ((target_shoots as f64 * *w / total_w).round() as usize).max(3)
        };
        assigned += count;
        emit_conifer_shoots(
            &mut shoots, pts, rad, count, shoot_len_base, h, cr, crown_z0, *is_leader, &mut rng,
        );
    }

    let mut parts = Vec::with_capacity(4);
    parts.push(bark_part);
    parts.extend(build_leaf_parts(
        shoots,
        &format!("{name}_needles_deep"),
        &format!("{name}_needles_mid"),
        &format!("{name}_needles_tip"),
        m_needle_deep,
        m_needle_mid,
        m_needle_tip,
    )?);
    Ok(parts)
}

/// Append a thin closed annular ring shell (used for concentric growth rings on cut stumps).
#[allow(clippy::too_many_arguments)]
fn append_growth_ring(
    verts: &mut Vec<V3>,
    tris: &mut Vec<[u32; 3]>,
    uvs: &mut Vec<[[f64; 2]; 3]>,
    r_inner: f64,
    r_outer: f64,
    z0: f64,
    z1: f64,
    sides: usize,
    seed: u64,
) {
    let n = sides.clamp(12, 64);
    let mut rng = Rng::new(seed);
    let phase = rng.range(0.0, TAU);
    let uv_inv = 1.0 / UV_TILE_MM;
    let base = verts.len() as u32;
    let tri_start = tris.len();

    let wobble = |theta: f64| 1.0 + 0.045 * (3.0 * theta + phase).sin() + 0.025 * (5.0 * theta - phase).cos();
    for k in 0..n {
        let th = TAU * k as f64 / n as f64;
        let w = wobble(th);
        let (s, c) = th.sin_cos();
        verts.push([r_inner * w * c, r_inner * w * s, z0]);
        verts.push([r_outer * w * c, r_outer * w * s, z0]);
        verts.push([r_outer * w * c, r_outer * w * s, z1]);
        verts.push([r_inner * w * c, r_inner * w * s, z1]);
    }
    for k in 0..n {
        let k1 = (k + 1) % n;
        let a = base + (k * 4) as u32;
        let b = base + (k1 * 4) as u32;
        let quads = [
            [a + 1, b + 1, b + 2, a + 2], // outer wall
            [b + 0, a + 0, a + 3, b + 3], // inner wall
            [a + 3, a + 2, b + 2, b + 3], // top
            [b + 0, b + 1, a + 1, a + 0], // bottom
        ];
        for q in quads {
            let p = q.map(|idx| verts[idx as usize]);
            let norm = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let ax = (0..3).max_by(|&i, &j| norm[i].abs().total_cmp(&norm[j].abs())).unwrap();
            let (u_ax, v_ax) = ((ax + 1) % 3, (ax + 2) % 3);
            let q_uv = p.map(|pt| [pt[u_ax] * uv_inv, pt[v_ax] * uv_inv]);
            tris.push([q[0], q[1], q[2]]);
            uvs.push([q_uv[0], q_uv[1], q_uv[2]]);
            tris.push([q[0], q[2], q[3]]);
            uvs.push([q_uv[0], q_uv[2], q_uv[3]]);
        }
    }
    ensure_shell_outward(verts, tris, uvs, tri_start, [0.0, 0.0, (z0 + z1) * 0.5]);
}

/// Pure-Rust photorealistic deeply fluted 6-lobe root-buttress cut stump resting strictly on `Z = 0.0`.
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
        [0.0, 0.0, 0.0],
        [rng.signed() * sr * 0.02, rng.signed() * sr * 0.02, sh * 0.25],
        [rng.signed() * sr * 0.04, rng.signed() * sr * 0.04, sh * 0.62],
        [rng.signed() * sr * 0.03, rng.signed() * sr * 0.03, sh],
    ];
    let radii = vec![sr * 1.12, sr * 0.96, sr * 0.88, sr * 0.84];
    let flare = rng.range(0.92, 1.14);
    let twist = rng.range(0.32, 0.54) * if rng.next() > 0.5 { 1.0 } else { -1.0 };
    let furrow = rng.range(0.062, 0.088);

    let mut b_verts = Vec::new();
    let mut b_tris = Vec::new();
    let mut b_uvs = Vec::new();
    append_branch_shell(
        &mut b_verts, &mut b_tris, &mut b_uvs,
        &pts, &radii, flare, 6, twist, furrow, sides, true,
    )?;

    // Growth rings sit slightly proud on top of the heartwood cut face at detail >= 1
    for ri in 0..n_rings {
        let frac = 0.16 + 0.52 * (ri + 1) as f64 / (n_rings + 1) as f64;
        let r_mid = sr * 0.72 * frac;
        let rw = (sr * 0.022).clamp(3.0, 11.0);
        append_growth_ring(
            &mut b_verts, &mut b_tris, &mut b_uvs,
            (r_mid - rw).max(6.0), r_mid + rw,
            sh + 1.0, sh + 4.5, sides, seed.wrapping_add(ri as u64 * 37),
        );
    }

    // Radial weathered crack ribs/wedges at detail >= 2 for crisp close-up realism
    if detail >= 2 {
        let n_cracks = 3;
        for ci in 0..n_cracks {
            let az = TAU * ci as f64 / n_cracks as f64 + rng.range(0.2, 0.9);
            let r_end = sr * rng.range(0.50, 0.68);
            let c_pts = vec![
                [r_end * 0.18 * az.cos(), r_end * 0.18 * az.sin(), sh + 2.5],
                [r_end * az.cos(), r_end * az.sin(), sh + 2.5],
            ];
            let c_rad = vec![4.5, 2.2];
            append_branch_shell(
                &mut b_verts, &mut b_tris, &mut b_uvs,
                &c_pts, &c_rad, 0.0, 3, 0.0, 0.0, 5, false,
            )?;
        }
    }

    let bark_part = Part {
        name: format!("{name}_bark"),
        material: m_bark,
        v: b_verts,
        t: b_tris,
        uv: b_uvs,
    };
    let bark_faults = bark_part.faults();
    if !bark_faults.is_empty() {
        return Err(format!("realistic_stump {name}_bark: {}", bark_faults.join("; ")));
    }

    // Heartwood cut face cap nestled cleanly inside the top bark rim
    let mut h_verts = Vec::new();
    let mut h_tris = Vec::new();
    let mut h_uvs = Vec::new();
    let h_pts = vec![
        [pts[3][0], pts[3][1], sh - 22.0],
        [pts[3][0], pts[3][1], sh + 2.0],
    ];
    let h_rad = vec![sr * 0.72, sr * 0.72];
    append_branch_shell(
        &mut h_verts, &mut h_tris, &mut h_uvs,
        &h_pts, &h_rad, 0.04, 6, twist * 0.25, 0.018, sides, false,
    )?;
    let heart_part = Part {
        name: format!("{name}_heart"),
        material: m_heart,
        v: h_verts,
        t: h_tris,
        uv: h_uvs,
    };
    let heart_faults = heart_part.faults();
    if !heart_faults.is_empty() {
        return Err(format!("realistic_stump {name}_heart: {}", heart_faults.join("; ")));
    }

    Ok(vec![bark_part, heart_part])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mats() -> (Material, Material, Material, Material, Material) {
        (
            Material::new("M_Bark", [0.22, 0.16, 0.11], 0.0, 0.90),
            Material::new("M_LeafDeep", [0.08, 0.16, 0.06], 0.0, 0.62),
            Material::new("M_LeafMid", [0.15, 0.27, 0.10], 0.0, 0.62),
            Material::new("M_LeafSun", [0.25, 0.36, 0.14], 0.0, 0.62),
            Material::new("M_Heart", [0.56, 0.42, 0.26], 0.0, 0.78),
        )
    }

    fn total_tris(parts: &[Part]) -> usize {
        parts.iter().map(|p| p.t.len()).sum()
    }

    fn min_z(parts: &[Part]) -> f64 {
        parts.iter().map(|p| p.bounds().0[2]).fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn deciduous_tree_valid_across_details_and_seeds() {
        let (bark, deep, mid, sun, _) = mats();
        for seed in [1u64, 7, 42] {
            let mut prev_tris = 0;
            for dl in [0, 1, 2] {
                let parts = realistic_deciduous_tree("oak", bark, deep, mid, sun, 5600.0, 2000.0, dl, seed).unwrap();
                for p in &parts {
                    assert!(p.faults().is_empty(), "seed={seed} dl={dl} {}: {:?}", p.name, p.faults());
                    assert!(p.volume() > 0.0, "seed={seed} dl={dl} {}: vol={}", p.name, p.volume());
                }
                let mz = min_z(&parts);
                assert!(mz.abs() < 1e-2, "seed={seed} dl={dl}: min_z={mz}");
                let tris = total_tris(&parts);
                assert!(tris > prev_tris, "seed={seed} dl={dl}: tris {tris} <= prev {prev_tris}");
                prev_tris = tris;
            }
        }
    }

    #[test]
    fn conifer_tree_valid_across_details_and_seeds() {
        let (bark, deep, mid, sun, _) = mats();
        for seed in [3u64, 11, 99] {
            let mut prev_tris = 0;
            for dl in [0, 1, 2] {
                let parts = realistic_conifer_tree("pine", bark, deep, mid, sun, 6400.0, 1900.0, dl, seed).unwrap();
                for p in &parts {
                    assert!(p.faults().is_empty(), "seed={seed} dl={dl} {}: {:?}", p.name, p.faults());
                    assert!(p.volume() > 0.0, "seed={seed} dl={dl} {}: vol={}", p.name, p.volume());
                }
                let mz = min_z(&parts);
                assert!(mz.abs() < 1e-2, "seed={seed} dl={dl}: min_z={mz}");
                let tris = total_tris(&parts);
                assert!(tris > prev_tris, "seed={seed} dl={dl}: tris {tris} <= prev {prev_tris}");
                prev_tris = tris;
            }
        }
    }

    #[test]
    fn stump_valid_across_details_and_seeds() {
        let (bark, _, _, _, heart) = mats();
        for seed in [5u64, 17, 123] {
            let mut prev_tris = 0;
            for dl in [0, 1, 2] {
                let parts = realistic_stump("stump", bark, heart, 950.0, 340.0, dl, seed).unwrap();
                for p in &parts {
                    assert!(p.faults().is_empty(), "seed={seed} dl={dl} {}: {:?}", p.name, p.faults());
                    assert!(p.volume() > 0.0, "seed={seed} dl={dl} {}: vol={}", p.name, p.volume());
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
