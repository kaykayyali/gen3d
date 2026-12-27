//! Pure-Rust deterministic XPBD (Extended Position Based Dynamics) cloth and soft-body kernels:
//! - `sim_cloth_sheet`: simulates any `nu x nv` initial grid with structural, shear, and 2-hop bend
//!   constraints, pins, capsule/box/floor colliders, gravity, and wind; wraps result in `drape_sheet`.
//! - `sim_cloth_canopy`: builds common tent/awning/flap/ridge-drape pin layouts and calls `sim_cloth_sheet`.
//! - `sim_cloth_bag`: simulates closed granular-filled burlap sandbags (lying with pinched ears) and
//!   standing slumped grain/cement sacks (wide belly, cinched tied neck, ruffled cupped mouth).
use crate::organic::drape_sheet;
use crate::{add, cross, dot, len, lerp, mul, sub, unit, Material, Part, V3};
use std::f64::consts::TAU;

/// Line-segment capsule collider in millimetres.
#[derive(Clone, Copy, Debug)]
pub struct ClothCapsule {
    pub a: V3,
    pub b: V3,
    pub r: f64,
}

/// Axis-aligned bounding-box collider in millimetres.
#[derive(Clone, Copy, Debug)]
pub struct ClothBox {
    pub lo: V3,
    pub hi: V3,
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0xBF58_476D_1CE4_E5B9))
    }
    fn next_f64(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn signed(&mut self) -> f64 {
        self.next_f64() * 2.0 - 1.0
    }
}

#[derive(Clone, Copy)]
struct DistConstraint {
    a: usize,
    b: usize,
    rest: f64,
    alpha: f64, // compliance / dt^2
}

#[inline]
fn clamp_len(v: V3, max_l: f64) -> V3 {
    let l = len(v);
    if l > max_l && l > 1e-12 {
        mul(v, max_l / l)
    } else {
        v
    }
}

#[inline]
fn solve_distance(pos: &mut [V3], inv_m: &[f64], c: &DistConstraint, lambda: &mut f64) {
    let wa = inv_m[c.a];
    let wb = inv_m[c.b];
    let w_sum = wa + wb;
    if w_sum <= 1e-12 {
        return;
    }
    let delta = sub(pos[c.b], pos[c.a]);
    let d = len(delta);
    if d < 1e-8 {
        return;
    }
    let err = d - c.rest;
    let dl = (-err - c.alpha * *lambda) / (w_sum + c.alpha);
    *lambda += dl;
    let corr = mul(delta, dl / d);
    if wa > 0.0 {
        pos[c.a] = sub(pos[c.a], mul(corr, wa));
    }
    if wb > 0.0 {
        pos[c.b] = add(pos[c.b], mul(corr, wb));
    }
}

/// Push particle outside capsule `(a, b, r + pad)`, returning whether contact occurred.
#[inline]
fn collide_capsule(p: &mut V3, cap: &ClothCapsule, pad: f64) -> bool {
    let ab = sub(cap.b, cap.a);
    let ab2 = dot(ab, ab);
    let t = if ab2 > 1e-12 {
        (dot(sub(*p, cap.a), ab) / ab2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = add(cap.a, mul(ab, t));
    let diff = sub(*p, closest);
    let d = len(diff);
    let min_d = cap.r + pad;
    if d < min_d {
        let n = if d > 1e-8 { mul(diff, 1.0 / d) } else { [0.0, 0.0, 1.0] };
        *p = add(closest, mul(n, min_d));
        return true;
    }
    false
}

/// Push particle outside inflated AABB `[lo - pad, hi + pad]`, returning whether contact occurred.
#[inline]
fn collide_box(p: &mut V3, b: &ClothBox, pad: f64) -> bool {
    let lo = [b.lo[0] - pad, b.lo[1] - pad, b.lo[2] - pad];
    let hi = [b.hi[0] + pad, b.hi[1] + pad, b.hi[2] + pad];
    if p[0] > lo[0] && p[0] < hi[0] && p[1] > lo[1] && p[1] < hi[1] && p[2] > lo[2] && p[2] < hi[2] {
        let d_lo = [p[0] - lo[0], p[1] - lo[1], p[2] - lo[2]];
        let d_hi = [hi[0] - p[0], hi[1] - p[1], hi[2] - p[2]];
        let mut best_axis = 0usize;
        let mut best_dist = d_lo[0];
        let mut best_val = lo[0];
        for k in 0..3 {
            if d_lo[k] < best_dist {
                best_dist = d_lo[k];
                best_axis = k;
                best_val = lo[k];
            }
            if d_hi[k] < best_dist {
                best_dist = d_hi[k];
                best_axis = k;
                best_val = hi[k];
            }
        }
        p[best_axis] = best_val;
        return true;
    }
    false
}

fn apply_friction(p: &mut V3, prev: &mut V3, friction: f64) {
    let disp = sub(*p, *prev);
    let keep = (1.0 - friction).clamp(0.0, 1.0);
    *prev = sub(*p, mul(disp, keep));
}

/// Convert normalized stiffness in `(0, 1]` to XPBD `alpha = compliance / dt^2`.
/// Higher stiffness -> smaller `alpha` (tighter constraint).
#[inline]
fn stiff_to_alpha(stiff: f64) -> f64 {
    let s = stiff.clamp(0.02, 0.999);
    (1.0 - s) * 0.45
}

/// Deterministic XPBD cloth sheet simulation on a `nu x nv` grid.
/// Forces are in mm/s² (e.g. `gravity = 9810.0`, `wind = [400.0, 150.0, 0.0]`).
/// Returns a closed watertight 2-manifold thickened shell via `crate::organic::drape_sheet`.
#[allow(clippy::too_many_arguments)]
pub fn sim_cloth_sheet(
    name: &str,
    material: Material,
    grid_init: &[Vec<V3>],
    pins: &[(usize, usize)],
    capsules: &[ClothCapsule],
    boxes: &[ClothBox],
    floor_z: Option<f64>,
    slack: f64,
    gravity: f64,
    wind: V3,
    bend_stiff: f64,
    iters: usize,
    thickness: f64,
    seed: u64,
) -> Result<Part, String> {
    let nu = grid_init.len();
    if nu < 2 {
        return Err(format!("sim_cloth_sheet {name}: grid needs at least 2 rows"));
    }
    let nv = grid_init[0].len();
    if nv < 2 || grid_init.iter().any(|row| row.len() != nv) {
        return Err(format!("sim_cloth_sheet {name}: grid rows must be uniform with >= 2 columns"));
    }
    if thickness < 2.0 {
        return Err(format!("sim_cloth_sheet {name}: thickness must be >= 2 mm, got {thickness}"));
    }

    let n = nu * nv;
    let idx = |u: usize, v: usize| u * nv + v;
    let slack = slack.clamp(1.0, 1.25);
    let iters = iters.clamp(20, 400);
    let bend_stiff = bend_stiff.clamp(0.05, 0.85);
    let pad = thickness * 0.56;

    let mut pos: Vec<V3> = Vec::with_capacity(n);
    for row in grid_init {
        pos.extend_from_slice(row);
    }

    // Average structural edge length for scale-aware perturbation and displacement clamping.
    let mut edge_sum = 0.0;
    let mut edge_cnt = 0usize;
    for u in 0..nu {
        for v in 0..nv {
            if u + 1 < nu {
                edge_sum += len(sub(pos[idx(u + 1, v)], pos[idx(u, v)]));
                edge_cnt += 1;
            }
            if v + 1 < nv {
                edge_sum += len(sub(pos[idx(u, v + 1)], pos[idx(u, v)]));
                edge_cnt += 1;
            }
        }
    }
    let avg_edge = if edge_cnt > 0 { (edge_sum / edge_cnt as f64).max(1.0) } else { 50.0 };

    let mut inv_m = vec![1.0; n];
    for &(u, v) in pins {
        if u < nu && v < nv {
            inv_m[idx(u, v)] = 0.0;
        }
    }

    // Build structural (inextensible canvas), shear (diagonal), and 2-hop bending constraints.
    let alpha_struct = stiff_to_alpha(0.996);
    let alpha_shear = stiff_to_alpha(0.97);
    let alpha_bend = stiff_to_alpha(bend_stiff);

    let mut constraints: Vec<DistConstraint> = Vec::with_capacity(n * 6);
    let mut push_c = |a: usize, b: usize, alpha: f64, rest_scale: f64| {
        if inv_m[a] == 0.0 && inv_m[b] == 0.0 {
            return;
        }
        let d = len(sub(pos[b], pos[a]));
        if d > 1e-4 {
            constraints.push(DistConstraint { a, b, rest: d * rest_scale, alpha });
        }
    };

    for u in 0..nu {
        for v in 0..nv {
            if u + 1 < nu {
                push_c(idx(u, v), idx(u + 1, v), alpha_struct, slack);
            }
            if v + 1 < nv {
                push_c(idx(u, v), idx(u, v + 1), alpha_struct, slack);
            }
            if u + 1 < nu && v + 1 < nv {
                push_c(idx(u, v), idx(u + 1, v + 1), alpha_shear, slack);
                push_c(idx(u + 1, v), idx(u, v + 1), alpha_shear, slack);
            }
            if u + 2 < nu {
                push_c(idx(u, v), idx(u + 2, v), alpha_bend, slack);
            }
            if v + 2 < nv {
                push_c(idx(u, v), idx(u, v + 2), alpha_bend, slack);
            }
        }
    }

    // Deterministic SplitMix64 symmetry-breaking micro-perturbation on free particles.
    let mut rng = Rng::new(seed);
    let pert_amp = (avg_edge * 0.015).min(4.0);
    for i in 0..n {
        if inv_m[i] > 0.0 {
            pos[i][0] += rng.signed() * pert_amp;
            pos[i][1] += rng.signed() * pert_amp;
            pos[i][2] += rng.signed() * pert_amp * 0.6;
        }
    }

    let mut prev = pos.clone();
    let mut lambdas = vec![0.0; constraints.len()];
    let dt = 0.020_f64;
    let dt2 = dt * dt;
    let damp = 0.915_f64;
    let max_step = (avg_edge * 0.36).max(4.0);
    let accel_g = [0.0, 0.0, -gravity];
    let has_wind = len(wind) > 1e-6;
    let wind_dir = if has_wind { unit(wind) } else { [0.0, 0.0, 0.0] };
    let wind_mag = len(wind);

    // Pre-allocate normals buffer when wind is active so cloth catches wind orthogonally.
    let mut normals = if has_wind { vec![[0.0; 3]; n] } else { vec![] };

    for step in 0..iters {
        // Compute gentle surface normals for aerodynamic wind pressure.
        if has_wind {
            normals.fill([0.0; 3]);
            for u in 0..nu - 1 {
                for v in 0..nv - 1 {
                    let p00 = pos[idx(u, v)];
                    let p10 = pos[idx(u + 1, v)];
                    let p11 = pos[idx(u + 1, v + 1)];
                    let p01 = pos[idx(u, v + 1)];
                    let qn = add(
                        cross(sub(p10, p00), sub(p01, p00)),
                        cross(sub(p11, p10), sub(p01, p10)),
                    );
                    normals[idx(u, v)] = add(normals[idx(u, v)], qn);
                    normals[idx(u + 1, v)] = add(normals[idx(u + 1, v)], qn);
                    normals[idx(u + 1, v + 1)] = add(normals[idx(u + 1, v + 1)], qn);
                    normals[idx(u, v + 1)] = add(normals[idx(u, v + 1)], qn);
                }
            }
        }

        let phase = step as f64 * 0.14;
        for i in 0..n {
            if inv_m[i] == 0.0 {
                continue;
            }
            let vel = clamp_len(mul(sub(pos[i], prev[i]), damp), max_step);
            let mut acc = accel_g;
            if has_wind {
                let nrm = if len(normals[i]) > 1e-6 { unit(normals[i]) } else { [0.0, 0.0, 1.0] };
                // Combine steady cross-pressure with normal-projected gust so even flat sheets billow slightly.
                let flutter = 0.85 + 0.15 * (phase + (i as f64) * 0.37).sin();
                let proj = dot(nrm, wind_dir).abs();
                let w_scale = flutter * (0.45 + 0.55 * proj);
                acc = add(acc, mul(wind_dir, wind_mag * w_scale));
            }
            let disp = clamp_len(add(vel, mul(acc, dt2)), max_step);
            prev[i] = pos[i];
            pos[i] = add(pos[i], disp);
        }

        // XPBD Gauss-Seidel constraint projection (alternating forward / backward sweep).
        lambdas.fill(0.0);
        let sub_passes = if step < 8 { 8 } else { 5 };
        for sp in 0..sub_passes {
            if (step + sp) % 2 == 0 {
                for ci in 0..constraints.len() {
                    solve_distance(&mut pos, &inv_m, &constraints[ci], &mut lambdas[ci]);
                }
            } else {
                for ci in (0..constraints.len()).rev() {
                    solve_distance(&mut pos, &inv_m, &constraints[ci], &mut lambdas[ci]);
                }
            }
            // Enforce colliders on free vertices after each sub-pass.
            for i in 0..n {
                if inv_m[i] == 0.0 {
                    continue;
                }
                let mut hit = false;
                for cap in capsules {
                    if collide_capsule(&mut pos[i], cap, pad) {
                        hit = true;
                    }
                }
                for bx in boxes {
                    if collide_box(&mut pos[i], bx, pad) {
                        hit = true;
                    }
                }
                if let Some(fz) = floor_z {
                    let min_z = fz + pad;
                    if pos[i][2] < min_z {
                        pos[i][2] = min_z;
                        hit = true;
                    }
                }
                if hit {
                    apply_friction(&mut pos[i], &mut prev[i], 0.35);
                }
            }
        }
    }

    // Final safety pass ensuring free vertices sit outside all colliders and floor.
    for i in 0..n {
        if inv_m[i] == 0.0 {
            continue;
        }
        for cap in capsules {
            collide_capsule(&mut pos[i], cap, pad);
        }
        for bx in boxes {
            collide_box(&mut pos[i], bx, pad);
        }
        if let Some(fz) = floor_z {
            let min_z = fz + pad;
            if pos[i][2] < min_z {
                pos[i][2] = min_z;
            }
        }
    }

    // Guard against extreme displacement / inverted fold spikes before handing off to drape_sheet.
    let mut grid_out: Vec<Vec<V3>> = Vec::with_capacity(nu);
    for u in 0..nu {
        let mut row = Vec::with_capacity(nv);
        for v in 0..nv {
            let p = pos[idx(u, v)];
            if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
                row.push(grid_init[u][v]);
            } else {
                row.push(p);
            }
        }
        grid_out.push(row);
    }

    drape_sheet(name, material, &grid_out, thickness)
}

/// High-level XPBD cloth canopy/tent generator with preset pin layouts:
/// - `"corners"`: 4 corner anchors
/// - `"corners_and_mid"`: 4 corners + 4 edge midpoints
/// - `"top_edge_and_bottom_pins"`: full top edge (`v = nv-1`) + 3–5 discrete stake pins along `v = 0`
/// - `"top_and_one_corner"`: full top edge (`v = nv-1`) + lower corner `(0, 0)` (hanging parted entry flaps)
/// - `"ridge_drape"`: continuous single-sheet tent draped over a central ridgepole running along `v` at `u = nu/2`
///   with ground/eave corners `[fl, fr, br, bl]`. Ridge peak Z is derived from the highest capsule top + thickness
///   offset (or `avg_ground_z + 0.65 * avg_width` when `capsules` is empty). Pins `(nu/2, 0)`, `(nu/2, nv-1)` and
///   discrete stake pins along `u = 0` and `u = nu-1` (`v = 0, nv/2, nv-1`).
#[allow(clippy::too_many_arguments)]
pub fn sim_cloth_canopy(
    name: &str,
    material: Material,
    corners: [V3; 4],
    nu: usize,
    nv: usize,
    pin_mode: &str,
    capsules: &[ClothCapsule],
    boxes: &[ClothBox],
    floor_z: Option<f64>,
    slack: f64,
    wind: V3,
    iters: usize,
    thickness: f64,
    seed: u64,
) -> Result<Part, String> {
    let [c00, c10, c11, c01] = corners;
    let nv = nv.clamp(3, 32);
    let mut nu = nu.clamp(3, 32);
    let mut grid: Vec<Vec<V3>> = Vec::new();
    let mut pins: Vec<(usize, usize)> = Vec::new();
    let bend_stiff;

    if pin_mode == "ridge_drape" {
        // Ensure odd column count so the central ridge crest sits cleanly on `u = nu / 2`.
        if nu % 2 == 0 {
            nu += 1;
        }
        nu = nu.clamp(5, 31);
        let mid_u = nu / 2;
        let mid_v = nv / 2;

        let ground_z = (c00[2] + c10[2] + c11[2] + c01[2]) * 0.25;
        let width_avg = (len(sub(c10, c00)) + len(sub(c11, c01))) * 0.5;
        let ridge_z = if let Some(cap_top) = capsules
            .iter()
            .map(|c| c.a[2].max(c.b[2]) + c.r)
            .reduce(f64::max)
        {
            cap_top + thickness * 0.62
        } else {
            ground_z + width_avg * 0.65
        };

        let mut rf = lerp(c00, c10, 0.5);
        let mut rb = lerp(c01, c11, 0.5);
        rf[2] = ridge_z;
        rb[2] = ridge_z;

        grid.reserve(nu);
        for i in 0..nu {
            let (pf, pb) = if i <= mid_u {
                let t = i as f64 / mid_u as f64;
                (lerp(c00, rf, t), lerp(c01, rb, t))
            } else {
                let t = (i - mid_u) as f64 / (nu - 1 - mid_u) as f64;
                (lerp(rf, c10, t), lerp(rb, c11, t))
            };
            let mut row = Vec::with_capacity(nv);
            for j in 0..nv {
                let v = j as f64 / (nv - 1) as f64;
                row.push(lerp(pf, pb, v));
            }
            grid.push(row);
        }

        // Pin entire ridge crest along the ridgepole so canvas stays taut over the pole while slopes drape naturally.
        for v in 0..nv {
            pins.push((mid_u, v));
        }
        // Discrete ground stake pins along both hems leave bays free to scallop naturally.
        for &su in &[0usize, nu - 1] {
            pins.push((su, 0));
            pins.push((su, mid_v));
            pins.push((su, nv - 1));
        }
        bend_stiff = 0.22;
    } else {
        grid.reserve(nu);
        for i in 0..nu {
            let u = i as f64 / (nu - 1) as f64;
            let p0 = lerp(c00, c10, u);
            let p1 = lerp(c01, c11, u);
            let mut row = Vec::with_capacity(nv);
            for j in 0..nv {
                let v = j as f64 / (nv - 1) as f64;
                row.push(lerp(p0, p1, v));
            }
            grid.push(row);
        }
        match pin_mode {
            "corners" => {
                pins.extend_from_slice(&[(0, 0), (nu - 1, 0), (nu - 1, nv - 1), (0, nv - 1)]);
                bend_stiff = 0.26;
            }
            "corners_and_mid" => {
                pins.extend_from_slice(&[
                    (0, 0),
                    (nu - 1, 0),
                    (nu - 1, nv - 1),
                    (0, nv - 1),
                    (nu / 2, 0),
                    (nu / 2, nv - 1),
                    (0, nv / 2),
                    (nu - 1, nv / 2),
                ]);
                bend_stiff = 0.26;
            }
            "top_edge_and_bottom_pins" => {
                for u in 0..nu {
                    pins.push((u, nv - 1));
                }
                pins.push((0, 0));
                pins.push((nu - 1, 0));
                pins.push(((nu - 1) / 2, 0));
                if nu >= 11 {
                    pins.push(((nu - 1) / 4, 0));
                    pins.push((3 * (nu - 1) / 4, 0));
                }
                bend_stiff = 0.22;
            }
            "top_and_one_corner" => {
                for u in 0..nu {
                    pins.push((u, nv - 1));
                }
                pins.push((0, 0));
                bend_stiff = 0.20;
            }
            other => {
                return Err(format!(
                    "sim_cloth_canopy {name}: unknown pin_mode '{other}' (expected corners, corners_and_mid, top_edge_and_bottom_pins, top_and_one_corner, or ridge_drape)"
                ));
            }
        }
    }

    sim_cloth_sheet(
        name,
        material,
        &grid,
        &pins,
        capsules,
        boxes,
        floor_z,
        slack,
        9810.0,
        wind,
        bend_stiff,
        iters,
        thickness,
        seed,
    )
}

#[inline]
fn soft_pow(x: f64, p: f64) -> f64 {
    x.signum() * x.abs().powf(p)
}

/// Deterministic XPBD pressurized soft-body burlap bag / grain sack strictly resting on `Z = 0.0`.
/// - `upright == false`: lying sandbag with pinched sewn flat ears at both X ends, slumped flat belly.
/// - `upright == true`: standing slumped grain/cement sack with wide belly sag, cinched neck collar
///   at `~0.80 * height` (`radius ~0.21 * min(length, width)`), fluted cloth folds, and closed cupped mouth.
#[allow(clippy::too_many_arguments)]
pub fn sim_cloth_bag(
    name: &str,
    material: Material,
    length: f64,
    width: f64,
    height: f64,
    nu: usize,
    nv: usize,
    seed: u64,
    upright: bool,
) -> Result<Part, String> {
    if length < 20.0 || width < 20.0 || height < 20.0 {
        return Err(format!("sim_cloth_bag {name}: dimensions must all be >= 20 mm"));
    }
    let nu = nu.clamp(5, 28);
    let nv = nv.clamp(6, 32);
    let mut rng = Rng::new(seed.wrapping_add(if upright { 7919 } else { 313 }));

    let ring_count = nu;
    let body_count = ring_count * nv;
    let pole_a = body_count;
    let pole_b = body_count + 1;
    let n = body_count + 2;
    let vid = |r: usize, s: usize| r * nv + (s % nv);

    let mut pos = vec![[0.0; 3]; n];
    let mut inv_m = vec![1.0; n];
    let mut ring_press = vec![1.0; ring_count];
    let mut ring_t = vec![0.0; ring_count];

    if !upright {
        let hl = length * 0.5;
        let hw = width * 0.5;
        let hh = height * 0.5;
        let yaw_tw = rng.signed() * 0.035;
        let ear_z = hh * 0.76;
        let p_mid_a = rng.signed() * TAU;
        let p_mid_b = rng.signed() * TAU;
        let bulge_bias = rng.signed() * 0.08;

        for r in 0..ring_count {
            let s = (r as f64 + 1.0) / (ring_count as f64 + 1.0);
            let u = s * 2.0 - 1.0; // -1..1 along X
            let u2 = u * u;
            ring_t[r] = s;

            let x = u * hl * 0.94;
            // Slightly narrower sewn ear profile along Y, dramatically flattened in Z at ends.
            let ry_env = (1.0 - 0.16 * u2 * u2).max(0.76);
            let rz_env = (1.0 - 0.84 * u2 * u2).max(0.14);
            let is_ear = u.abs() > 0.78;
            ring_press[r] = if is_ear { 0.18 } else { 1.0 - 0.55 * u2 };

            // Gentle central organic waist/bulge asymmetry per seed.
            let mid_swell = 1.0 + bulge_bias * (u * std::f64::consts::PI).cos();
            let yc = yaw_tw * length * u;

            for k in 0..nv {
                let th = TAU * k as f64 / nv as f64;
                let cy = soft_pow(th.cos(), 0.76);
                let sz = soft_pow(th.sin(), 0.82);

                let crease = 1.0
                    + 0.045 * (3.0 * th + u * 2.5 + p_mid_a).sin() * (0.4 + 0.6 * u2)
                    + 0.025 * (5.0 * th - u * 4.0 + p_mid_b).sin() * (0.3 + 0.7 * u2);

                let y = yc + cy * hw * ry_env * mid_swell * crease;
                let mut z = ear_z + sz * hh * rz_env * crease;
                // Slightly flatten underside right away so settling starts stable.
                if sz < -0.25 {
                    z = ear_z + sz * hh * rz_env * 0.74;
                }
                z = z.max(0.0);
                pos[vid(r, k)] = [x, y, z];
            }
        }
        pos[pole_a] = [-hl, -yaw_tw * length, ear_z];
        pos[pole_b] = [hl, yaw_tw * length, ear_z];
        // Lightly stabilize the sewn ear tip centers so the bag keeps its crisp length.
        inv_m[pole_a] = 0.08;
        inv_m[pole_b] = 0.08;
    } else {
        // Upright slumped grain/cement sack with pinched neck collar and cupped ruffled mouth.
        let rx0 = length * 0.5;
        let ry0 = width * 0.5;
        let min_r = rx0.min(ry0);
        let lean_x = rng.signed() * min_r * 0.10;
        let lean_y = rng.signed() * min_r * 0.10;
        let flute_n = 5.0 + (rng.next_f64() * 2.0).floor();
        let flute_ph = rng.next_f64() * TAU;
        let flute_ph2 = rng.next_f64() * TAU;

        for r in 0..ring_count {
            let t = r as f64 / (ring_count as f64 - 1.0); // 0 = base, 1 = top ruffled rim
            ring_t[r] = t;

            // Smooth physical silhouette: wide heavy seated base -> slumped plump belly ->
            // sharply cinched tied neck collar centered at t = 0.80 -> ruffled flared mouth.
            let bell = (-((t - 0.30) / 0.34).powi(2)).exp();
            let neck = (-((t - 0.80) / 0.095).powi(2)).exp();
            let flare = if t > 0.80 {
                let f = (t - 0.80) / 0.20;
                f.powf(1.25) * (1.0 - 0.22 * f * f)
            } else {
                0.0
            };
            let shoulder = if t > 0.50 && t <= 0.80 {
                let u = (t - 0.50) / 0.30;
                u * u * (3.0 - 2.0 * u)
            } else if t > 0.80 {
                1.0
            } else {
                0.0
            };

            let rad_scale = (0.88 + 0.24 * bell - 0.38 * shoulder - 0.14 * neck + 0.11 * flare).max(0.36);
            let z_frac = t * 0.98;
            let press = if t < 0.12 {
                0.55
            } else if t < 0.58 {
                1.05
            } else if t < 0.82 {
                0.18
            } else {
                0.06
            };
            let flute_amp = 0.015 + 0.028 * shoulder + 0.028 * neck + 0.022 * flare;
            let inv_scale = if t < 0.10 {
                0.28
            } else if t < 0.58 {
                1.0
            } else if t < 0.85 {
                0.18 * (1.0 - 0.5 * neck)
            } else {
                0.14
            };

            ring_press[r] = press;
            let cx = lean_x * t * t;
            let cy = lean_y * t * t;
            let z_base = height * z_frac;

            for k in 0..nv {
                let th = TAU * k as f64 / nv as f64;
                let sq = soft_pow(th.cos(), 0.88);
                let sqy = soft_pow(th.sin(), 0.88);
                let flute = 1.0
                    + flute_amp * (flute_n * th + flute_ph + t * 1.4).sin()
                    + flute_amp * 0.35 * ((flute_n + 2.0) * th + flute_ph2).cos();
                let rx = rx0 * rad_scale * flute;
                let ry = ry0 * rad_scale * flute;
                // Subtle soft cloth height ripple along the upper gathered rim
                let dz = if t > 0.80 {
                    height * 0.014 * ((t - 0.80) / 0.20) * (flute_n * th + flute_ph).cos()
                } else {
                    0.0
                };
                pos[vid(r, k)] = [cx + sq * rx, cy + sqy * ry, (z_base + dz).max(0.0)];
                inv_m[vid(r, k)] = inv_scale;
            }
        }
        // Bottom center flat on ground; top center deeply cupped inside the gathered cloth mouth.
        pos[pole_a] = [0.0, 0.0, 0.0];
        inv_m[pole_a] = 0.0;
        pos[pole_b] = [lean_x, lean_y, height * 0.86];
        inv_m[pole_b] = 0.02;
    }

    // Build closed triangle connectivity (consistent outward winding verified via Part::outward()).
    let mut tris: Vec<[u32; 3]> = Vec::with_capacity(nv * 2 + (ring_count - 1) * nv * 2);
    for k in 0..nv {
        let k1 = (k + 1) % nv;
        tris.push([pole_a as u32, vid(0, k1) as u32, vid(0, k) as u32]);
    }
    for r in 0..ring_count - 1 {
        for k in 0..nv {
            let k1 = (k + 1) % nv;
            let a = vid(r, k) as u32;
            let b = vid(r, k1) as u32;
            let c = vid(r + 1, k1) as u32;
            let d = vid(r + 1, k) as u32;
            tris.push([a, b, c]);
            tris.push([a, c, d]);
        }
    }
    for k in 0..nv {
        let k1 = (k + 1) % nv;
        tris.push([pole_b as u32, vid(ring_count - 1, k) as u32, vid(ring_count - 1, k1) as u32]);
    }

    // XPBD distance constraints (circumferential, axial, diagonal shear).
    let alpha_struct = stiff_to_alpha(0.88);
    let alpha_shear = stiff_to_alpha(0.72);
    let mut constraints: Vec<DistConstraint> = Vec::with_capacity(ring_count * nv * 4);
    let mut add_c = |a: usize, b: usize, alpha: f64| {
        if inv_m[a] == 0.0 && inv_m[b] == 0.0 {
            return;
        }
        let d = len(sub(pos[b], pos[a]));
        if d > 1e-3 {
            constraints.push(DistConstraint { a, b, rest: d, alpha });
        }
    };
    for r in 0..ring_count {
        for k in 0..nv {
            let k1 = (k + 1) % nv;
            add_c(vid(r, k), vid(r, k1), alpha_struct);
            if r + 1 < ring_count {
                add_c(vid(r, k), vid(r + 1, k), alpha_struct);
                add_c(vid(r, k), vid(r + 1, k1), alpha_shear);
                add_c(vid(r, k1), vid(r + 1, k), alpha_shear);
            }
        }
    }
    for k in 0..nv {
        add_c(pole_a, vid(0, k), alpha_struct);
        add_c(pole_b, vid(ring_count - 1, k), alpha_struct);
    }

    // Slight seeded symmetry-breaking jitter on free vertices.
    let jitter = (width.min(length).min(height) * 0.012).min(3.0);
    for i in 0..body_count {
        if inv_m[i] > 0.2 {
            pos[i][0] += rng.signed() * jitter;
            pos[i][1] += rng.signed() * jitter;
            pos[i][2] += rng.signed() * jitter * 0.5;
        }
    }

    // Soft-body XPBD settle: gravity + downward-biased granular inflation + floor friction.
    let mut prev = pos.clone();
    let mut lambdas = vec![0.0; constraints.len()];
    let mut normals = vec![[0.0; 3]; n];
    let dt = 0.016_f64;
    let dt2 = dt * dt;
    let iters = if upright { 28 } else { 26 };
    let damp = 0.74_f64;
    let max_step = (width.min(length) * 0.045).max(3.0);
    let grav_mag = if upright { 1500.0 } else { 1200.0 };
    let press_mag = if upright { 2400.0 } else { 3200.0 };

    // Ensure initial outward orientation before computing pressure normals.
    let flip_normals = {
        let vol: f64 = tris
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| pos[i as usize]);
                dot(a, cross(b, c)) / 6.0
            })
            .sum();
        vol < 0.0
    };

    for step in 0..iters {
        // Compute smooth vertex normals for granular internal pressure.
        normals.fill([0.0; 3]);
        for t in &tris {
            let [ia, ib, ic] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let fnrm = cross(sub(pos[ib], pos[ia]), sub(pos[ic], pos[ia]));
            let fnrm = if flip_normals { mul(fnrm, -1.0) } else { fnrm };
            normals[ia] = add(normals[ia], fnrm);
            normals[ib] = add(normals[ib], fnrm);
            normals[ic] = add(normals[ic], fnrm);
        }

        for r in 0..ring_count {
            let rp = ring_press[r];
            for k in 0..nv {
                let i = vid(r, k);
                if inv_m[i] <= 0.0 {
                    continue;
                }
                let vel = clamp_len(mul(sub(pos[i], prev[i]), damp), max_step);
                let nrm = if len(normals[i]) > 1e-6 { unit(normals[i]) } else { [0.0, 0.0, 1.0] };
                // Push slightly stronger horizontally in the lower belly so heavy fill slumps wide.
                let belly_w = if upright {
                    (1.15 - ring_t[r] * 0.8).clamp(0.1, 1.15)
                } else {
                    1.0
                };
                let p_force = mul(nrm, press_mag * rp * belly_w);
                let g_force = [0.0, 0.0, -grav_mag * (0.4 + 0.6 * rp)];
                let disp = clamp_len(add(vel, mul(add(g_force, p_force), dt2 * inv_m[i])), max_step);
                prev[i] = pos[i];
                pos[i] = add(pos[i], disp);
            }
        }

        // XPBD Gauss-Seidel passes.
        lambdas.fill(0.0);
        for sp in 0..2 {
            if (step + sp) % 2 == 0 {
                for ci in 0..constraints.len() {
                    solve_distance(&mut pos, &inv_m, &constraints[ci], &mut lambdas[ci]);
                }
            } else {
                for ci in (0..constraints.len()).rev() {
                    solve_distance(&mut pos, &inv_m, &constraints[ci], &mut lambdas[ci]);
                }
            }
            for i in 0..n {
                if pos[i][2] < 0.0 {
                    pos[i][2] = 0.0;
                    apply_friction(&mut pos[i], &mut prev[i], 0.55);
                }
            }
        }
    }

    // Ground strictly at Z = 0.0 after settling.
    let min_z = pos.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    if min_z.is_finite() {
        for p in &mut pos {
            p[2] -= min_z;
        }
    }

    let part = Part::from_tris(name, material, pos, tris).outward();
    let faults = part.faults();
    if !faults.is_empty() {
        return Err(format!("sim_cloth_bag {name}: {}", faults.join("; ")));
    }
    Ok(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cloth() -> Material {
        Material::new("M_TestCloth", [0.48, 0.44, 0.30], 0.0, 0.94).of("cloth")
    }

    #[test]
    fn cloth_canopy_all_pin_modes_and_capsule_collider() {
        let mat = test_cloth();
        let corners = [
            [-1100.0, -1200.0, 1800.0],
            [1100.0, -1200.0, 1800.0],
            [1100.0, 1200.0, 1800.0],
            [-1100.0, 1200.0, 1800.0],
        ];
        let cap = ClothCapsule {
            a: [0.0, -1250.0, 1740.0],
            b: [0.0, 1250.0, 1740.0],
            r: 36.0,
        };
        let bx = ClothBox {
            lo: [-200.0, -200.0, 1200.0],
            hi: [200.0, 200.0, 1600.0],
        };

        for mode in [
            "corners",
            "corners_and_mid",
            "top_edge_and_bottom_pins",
            "top_and_one_corner",
        ] {
            let p = sim_cloth_canopy(
                mode,
                mat,
                corners,
                12,
                12,
                mode,
                &[cap],
                &[bx],
                Some(0.0),
                1.08,
                [420.0, 180.0, 0.0],
                70,
                14.0,
                42,
            )
            .unwrap();
            assert!(p.faults().is_empty(), "{mode}: {:?}", p.faults());
            assert!(p.volume() > 0.0, "{mode}: vol={}", p.volume());
            let (lo, hi) = p.bounds();
            assert!(hi[2] - lo[2] > 60.0, "{mode}: expected measurable drape sag, got dz={}", hi[2] - lo[2]);
            assert!(lo[2] >= -1e-2, "{mode}: fell below floor z0={}", lo[2]);
        }

        // ridge_drape tent over a ridgepole capsule
        let tent_corners = [
            [-1100.0, -1200.0, 16.0],
            [1100.0, -1200.0, 16.0],
            [1100.0, 1200.0, 16.0],
            [-1100.0, 1200.0, 16.0],
        ];
        let ridge = ClothCapsule {
            a: [0.0, -1220.0, 1410.0],
            b: [0.0, 1220.0, 1410.0],
            r: 32.0,
        };
        let tent = sim_cloth_canopy(
            "ridge_drape",
            mat,
            tent_corners,
            14, // even count should auto-bump to odd 15
            13,
            "ridge_drape",
            &[ridge],
            &[],
            Some(0.0),
            1.07,
            [360.0, 80.0, 0.0],
            80,
            14.0,
            7,
        )
        .unwrap();
        assert!(tent.faults().is_empty(), "ridge_drape: {:?}", tent.faults());
        assert!(tent.volume() > 0.0, "ridge_drape: vol={}", tent.volume());
        let (lo, hi) = tent.bounds();
        assert!(hi[2] > 1420.0, "ridge_drape: ridge should clear capsule, hi_z={}", hi[2]);
        assert!(lo[2] >= -1e-2, "ridge_drape: should stay above floor, lo_z={}", lo[2]);
    }

    #[test]
    fn cloth_bag_lying_and_upright_across_seeds() {
        let mat = test_cloth();
        for seed in 1..=10u64 {
            let lying = sim_cloth_bag("sandbag", mat, 520.0, 340.0, 165.0, 12, 8, seed, false).unwrap();
            assert!(lying.faults().is_empty(), "lying seed {seed}: {:?}", lying.faults());
            assert!(lying.volume() > 1e6, "lying seed {seed}: vol={}", lying.volume());
            let (lo, hi) = lying.bounds();
            assert!(lo[2].abs() < 1e-2, "lying seed {seed}: min_z={}", lo[2]);
            assert!(hi[2] > 100.0 && hi[2] < 240.0, "lying seed {seed}: max_z={}", hi[2]);

            let upright = sim_cloth_bag("sack", mat, 480.0, 420.0, 660.0, 12, 10, seed, true).unwrap();
            assert!(upright.faults().is_empty(), "upright seed {seed}: {:?}", upright.faults());
            assert!(upright.volume() > 1e7, "upright seed {seed}: vol={}", upright.volume());
            let (ulo, uhi) = upright.bounds();
            assert!(ulo[2].abs() < 1e-2, "upright seed {seed}: min_z={}", ulo[2]);
            assert!(uhi[2] > 500.0, "upright seed {seed}: max_z={}", uhi[2]);
        }
    }
}
