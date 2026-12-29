//! Pure-Rust deterministic XPBD (Extended Position Based Dynamics) cloth and soft-body kernels:
//! - `sim_cloth_sheet` / `sim_cloth_sheet_ex`: area-weighted mass, `1/dt^2`-scaled orthotropic
//!   warp/weft/shear constraints, discrete dihedral bending, area-dependent aerodynamic wind,
//!   adaptive attachment subdivision, vertex-face & edge-edge self-collision, capsule/box/floor/BVH
//!   mesh colliders, friction, and final thickened-shell validation (`ClothSolveResult`).
//! - `sim_cloth_canopy` / `sim_cloth_canopy_ex` / `sim_cloth_panels_coupled`: explicit ridge collider
//!   selection, bounded secant/bisection sag inverse-solve, solved edge/attachment frames, and
//!   coupled multi-panel seam stitching & cross-panel collision.
//! - `sim_cloth_bag` / `sim_cloth_bag_ex` / `sim_cloth_wall`: paired sewn-panel lying sandbags with
//!   pinched perimeter flange & 4 corner ears, upright sacks with folded annular gathered mouths and
//!   exposed `neck_ring`, coupled multi-course load-transferring settling keeping all bags separate,
//!   and BVH-colliding rain-cover drape.
use crate::organic::drape_sheet_uv;
use crate::touch::{hit, on_tri};
use crate::{add, cross, dot, len, lerp, mul, sub, unit, Frame, Material, Part, V3, UV_TILE_MM};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

const BAG_WEAR_MM: f64 = 240.0;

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

/// Solved boundary and ridge coordinates exposed for panel stitching and rigging attachment.
#[derive(Clone, Debug, Default)]
pub struct ClothEdgeFrames {
    pub u_lo: Vec<V3>,
    pub u_hi: Vec<V3>,
    pub v_lo: Vec<V3>,
    pub v_hi: Vec<V3>,
    pub u_mid: Vec<V3>,
    pub corners: [V3; 4],
}

/// Structured solver diagnostics and output geometry from `sim_cloth_*_ex`.
#[derive(Clone)]
pub struct ClothSolveResult {
    pub part: Part,
    pub grid: Vec<Vec<V3>>,
    pub rest_uv_mm: Vec<Vec<[f64; 2]>>,
    pub attachment_frames: Vec<(String, Frame)>,
    pub edge_frames: ClothEdgeFrames,
    pub max_strain: f64,
    pub residual_disp_mm: f64,
    pub max_penetration_mm: f64,
    pub center_sag_mm: f64,
    pub converged: bool,
}

impl std::fmt::Debug for ClothSolveResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let frames: Vec<(&str, V3)> = self.attachment_frames.iter().map(|(k, fr)| (k.as_str(), fr.o)).collect();
        f.debug_struct("ClothSolveResult")
            .field("part", &self.part.name)
            .field("grid_dims", &(self.grid.len(), self.grid.first().map_or(0, Vec::len)))
            .field("attachment_frames", &frames)
            .field("edge_frames", &self.edge_frames)
            .field("max_strain", &self.max_strain)
            .field("residual_disp_mm", &self.residual_disp_mm)
            .field("max_penetration_mm", &self.max_penetration_mm)
            .field("center_sag_mm", &self.center_sag_mm)
            .field("converged", &self.converged)
            .finish()
    }
}

/// Configuration for `sim_cloth_sheet_ex`.
#[derive(Clone, Debug)]
pub struct ClothSolveConfig {
    pub slack: f64,
    pub warp_stiff: f64,
    pub weft_stiff: f64,
    pub shear_stiff: f64,
    pub bend_stiff: f64,
    pub areal_density: f64,
    pub gravity: f64,
    pub wind: V3,
    pub friction: f64,
    pub iters: usize,
    pub substeps: usize,
    pub thickness: f64,
    pub seed: u64,
    pub adaptive_subdivide: bool,
    pub max_pin_cell_mm: f64,
    pub self_collision: bool,
    pub perimeter_scale: f64,
    pub max_allowed_penetration_mm: f64,
    pub max_allowed_strain: f64,
    pub bvh_pad_extra_mm: f64,
    pub preserve_rest_bend: bool,
}

impl Default for ClothSolveConfig {
    fn default() -> Self {
        Self {
            slack: 1.0,
            warp_stiff: 0.9992,
            weft_stiff: 0.9990,
            shear_stiff: 0.96,
            bend_stiff: 0.25,
            areal_density: 4.5e-7,
            gravity: 9810.0,
            wind: [0.0, 0.0, 0.0],
            friction: 0.38,
            iters: 80,
            substeps: 3,
            thickness: 3.0,
            seed: 1,
            adaptive_subdivide: true,
            max_pin_cell_mm: 140.0,
            self_collision: true,
            perimeter_scale: 1.0,
            max_allowed_penetration_mm: 1.5,
            max_allowed_strain: 0.32,
            bvh_pad_extra_mm: 0.0,
            preserve_rest_bend: false,
        }
    }
}

/// Configuration for `sim_cloth_canopy_ex`.
#[derive(Clone, Debug)]
pub struct CanopyConfig {
    pub corners: [V3; 4],
    pub nu: usize,
    pub nv: usize,
    pub pin_mode: String,
    pub ridge_collider_idx: Option<usize>,
    pub target_sag_mm: Option<f64>,
    pub slack: f64,
    pub wind: V3,
    pub iters: usize,
    pub thickness: f64,
    pub seed: u64,
    pub adaptive_subdivide: bool,
}

/// Panel specification for coupled multi-panel simulation (`sim_cloth_panels_coupled`).
#[derive(Clone, Debug)]
pub struct ClothPanelSpec {
    pub name: String,
    pub material: Material,
    pub grid_init: Vec<Vec<V3>>,
    pub pins: Vec<(usize, usize)>,
    pub slack: f64,
    pub bend_stiff: f64,
    pub wind: V3,
    pub thickness: f64,
    pub seed: u64,
}

/// Paired seam constraint stitching vertex `uv_a` on `panel_a` to `uv_b` on `panel_b`.
#[derive(Clone, Copy, Debug)]
pub struct ClothSeamLink {
    pub panel_a: usize,
    pub uv_a: (usize, usize),
    pub panel_b: usize,
    pub uv_b: (usize, usize),
    pub rest_offset_mm: f64,
    pub stiffness: f64,
}

/// Bag closure style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BagClosure {
    SewnSeam,
    TiedNeck,
}

/// Physical soft-body bag parameters.
#[derive(Clone, Debug)]
pub struct BagConfig {
    pub length: f64,
    pub width: f64,
    pub height: f64,
    pub nu: usize,
    pub nv: usize,
    pub seed: u64,
    pub upright: bool,
    pub fill_fraction: f64,
    pub granular_stiffness: f64,
    pub seam_stiffness: f64,
    pub closure: BagClosure,
    pub friction: f64,
    pub compression_history: f64,
}

impl BagConfig {
    pub fn lying(length: f64, width: f64, height: f64, nu: usize, nv: usize, seed: u64) -> Self {
        Self {
            length,
            width,
            height,
            nu,
            nv,
            seed,
            upright: false,
            fill_fraction: 0.88,
            granular_stiffness: 0.78,
            seam_stiffness: 0.94,
            closure: BagClosure::SewnSeam,
            friction: 0.62,
            compression_history: 0.0,
        }
    }

    pub fn upright(length: f64, width: f64, height: f64, nu: usize, nv: usize, seed: u64) -> Self {
        Self {
            length,
            width,
            height,
            nu,
            nv,
            seed,
            upright: true,
            fill_fraction: 0.86,
            granular_stiffness: 0.72,
            seam_stiffness: 0.90,
            closure: BagClosure::TiedNeck,
            friction: 0.60,
            compression_history: 0.0,
        }
    }
}

/// Solved bag output including deformed neck contour ring for upright sacks.
#[derive(Clone, Debug)]
pub struct BagSolveResult {
    pub part: Part,
    pub neck_ring: Vec<V3>,
    pub neck_center: V3,
    pub neck_radius_mm: f64,
    pub settled_height_mm: f64,
    pub compression_history: f64,
}

/// One bag placement in a coupled multi-course wall solve (`sim_cloth_wall`).
#[derive(Clone, Debug)]
pub struct WallBagSpec {
    pub name: String,
    pub material: Material,
    pub course: usize,
    pub center_xy: [f64; 2],
    pub yaw_deg: f64,
    pub base_z_hint: f64,
    pub config: BagConfig,
}

/// Optional rain-cover draped directly over the settled bag triangle BVH.
#[derive(Clone, Debug)]
pub struct WallCoverSpec {
    pub name: String,
    pub material: Material,
    pub grid_init: Vec<Vec<V3>>,
    pub rest_uv_mm: Option<Vec<Vec<[f64; 2]>>>,
    pub pins: Vec<(usize, usize)>,
    pub wind: V3,
    pub slack: f64,
    pub bend_stiff: f64,
    pub iters: usize,
    pub thickness: f64,
    pub seed: u64,
}

/// Coupled sandbag wall solve configuration.
#[derive(Clone, Debug)]
pub struct WallConfig {
    pub floor_z: f64,
    pub settle_iters: usize,
    pub cover: Option<WallCoverSpec>,
}

impl Default for WallConfig {
    fn default() -> Self {
        Self {
            floor_z: 0.0,
            settle_iters: 26,
            cover: None,
        }
    }
}

/// Output of coupled multi-course sandbag wall simulation (`sim_cloth_wall`).
#[derive(Clone, Debug)]
pub struct WallSolveResult {
    pub bags: Vec<BagSolveResult>,
    pub cover: Option<ClothSolveResult>,
    pub max_bag_penetration_mm: f64,
    pub max_cover_gap_mm: f64,
    pub cover_penetration_mm: f64,
    pub course_compressions: Vec<f64>,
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
fn tri_area(a: V3, b: V3, c: V3) -> f64 {
    0.5 * len(cross(sub(b, a), sub(c, a)))
}

#[inline]
fn aabb_pt_dist_sq(p: V3, lo: V3, hi: V3) -> f64 {
    let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
    let dy = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
    let dz = (lo[2] - p[2]).max(p[2] - hi[2]).max(0.0);
    dx * dx + dy * dy + dz * dz
}

#[inline]
fn ray_aabb_hit(o: V3, inv_d: V3, lo: V3, hi: V3) -> bool {
    let mut tmin = 0.0_f64;
    let mut tmax = f64::INFINITY;
    for k in 0..3 {
        let t1 = (lo[k] - o[k]) * inv_d[k];
        let t2 = (hi[k] - o[k]) * inv_d[k];
        let (a, b) = if t1 < t2 { (t1, t2) } else { (t2, t1) };
        tmin = tmin.max(a);
        tmax = tmax.min(b);
        if tmax < tmin {
            return false;
        }
    }
    true
}

#[derive(Clone, Copy)]
struct BvhTri {
    pts: [V3; 3],
    nrm: V3,
    lo: V3,
    hi: V3,
    center: V3,
}

#[derive(Clone)]
struct BvhNode {
    lo: V3,
    hi: V3,
    left: usize,
    right: usize,
    start: usize,
    count: usize,
}

/// Fast triangle BVH collider built from one or more closed triangle meshes (`&[Part]`).
#[derive(Clone)]
pub struct ClothMeshBvh {
    tris: Vec<BvhTri>,
    nodes: Vec<BvhNode>,
    part_bounds: Vec<(V3, V3)>,
}

impl ClothMeshBvh {
    pub fn from_parts(parts: &[Part]) -> Self {
        let mut tris = Vec::new();
        let mut part_bounds = Vec::with_capacity(parts.len());
        for p in parts {
            part_bounds.push(p.bounds());
            for t in &p.t {
                let pts = [p.v[t[0] as usize], p.v[t[1] as usize], p.v[t[2] as usize]];
                let cr = cross(sub(pts[1], pts[0]), sub(pts[2], pts[0]));
                if len(cr) < 1e-8 {
                    continue;
                }
                let nrm = unit(cr);
                let mut lo = [f64::MAX; 3];
                let mut hi = [f64::MIN; 3];
                for q in &pts {
                    for k in 0..3 {
                        lo[k] = lo[k].min(q[k]);
                        hi[k] = hi[k].max(q[k]);
                    }
                }
                let center = mul(add(pts[0], add(pts[1], pts[2])), 1.0 / 3.0);
                tris.push(BvhTri { pts, nrm, lo, hi, center });
            }
        }
        let mut nodes = Vec::new();
        if !tris.is_empty() {
            let n = tris.len();
            Self::build_node(&mut tris, &mut nodes, 0, n);
        }
        Self { tris, nodes, part_bounds }
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    fn build_node(tris: &mut [BvhTri], nodes: &mut Vec<BvhNode>, start: usize, end: usize) -> usize {
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        let mut clo = [f64::MAX; 3];
        let mut chi = [f64::MIN; 3];
        for t in &tris[start..end] {
            for k in 0..3 {
                lo[k] = lo[k].min(t.lo[k]);
                hi[k] = hi[k].max(t.hi[k]);
                clo[k] = clo[k].min(t.center[k]);
                chi[k] = chi[k].max(t.center[k]);
            }
        }
        let count = end - start;
        let idx = nodes.len();
        nodes.push(BvhNode { lo, hi, left: 0, right: 0, start, count });
        if count <= 6 {
            return idx;
        }
        let ext = [chi[0] - clo[0], chi[1] - clo[1], chi[2] - clo[2]];
        let axis = if ext[0] >= ext[1] && ext[0] >= ext[2] {
            0
        } else if ext[1] >= ext[2] {
            1
        } else {
            2
        };
        if ext[axis] < 1e-6 {
            return idx;
        }
        let mid = start + count / 2;
        tris[start..end].select_nth_unstable_by(count / 2, |a, b| a.center[axis].total_cmp(&b.center[axis]));
        let left = Self::build_node(tris, nodes, start, mid);
        let right = Self::build_node(tris, nodes, mid, end);
        nodes[idx].left = left;
        nodes[idx].right = right;
        nodes[idx].count = 0;
        idx
    }

    /// Returns `(closest_point, tri_normal, unsigned_distance)` within `max_dist`.
    pub fn closest_surface(&self, p: V3, max_dist: f64) -> Option<(V3, V3, f64)> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best_d2 = max_dist * max_dist;
        let mut best_q = p;
        let mut best_n = [0.0, 0.0, 1.0];
        let mut found = false;
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let ni = stack[sp];
            let node = &self.nodes[ni];
            if aabb_pt_dist_sq(p, node.lo, node.hi) > best_d2 {
                continue;
            }
            if node.count > 0 {
                for t in &self.tris[node.start..node.start + node.count] {
                    if aabb_pt_dist_sq(p, t.lo, t.hi) > best_d2 {
                        continue;
                    }
                    let q = on_tri(p, t.pts);
                    let diff = sub(p, q);
                    let d2 = dot(diff, diff);
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_q = q;
                        best_n = t.nrm;
                        found = true;
                    }
                }
            } else {
                let d_l = aabb_pt_dist_sq(p, self.nodes[node.left].lo, self.nodes[node.left].hi);
                let d_r = aabb_pt_dist_sq(p, self.nodes[node.right].lo, self.nodes[node.right].hi);
                if d_l < d_r {
                    if d_r <= best_d2 && sp < 64 { stack[sp] = node.right; sp += 1; }
                    if d_l <= best_d2 && sp < 64 { stack[sp] = node.left; sp += 1; }
                } else {
                    if d_l <= best_d2 && sp < 64 { stack[sp] = node.left; sp += 1; }
                    if d_r <= best_d2 && sp < 64 { stack[sp] = node.right; sp += 1; }
                }
            }
        }
        if found {
            Some((best_q, best_n, best_d2.sqrt()))
        } else {
            None
        }
    }

    /// Vertical downward raycast `-Z` returning smallest positive hit distance `t`, if any.
    pub fn raycast_down(&self, o: V3) -> Option<f64> {
        if self.nodes.is_empty() {
            return None;
        }
        let d = [0.0, 0.0, -1.0];
        let inv_d = [1.0e12, 1.0e12, -1.0];
        let mut best_t = f64::INFINITY;
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if !ray_aabb_hit(o, inv_d, node.lo, node.hi) {
                continue;
            }
            if node.count > 0 {
                for t in &self.tris[node.start..node.start + node.count] {
                    if o[0] >= t.lo[0] - 1e-4 && o[0] <= t.hi[0] + 1e-4
                        && o[1] >= t.lo[1] - 1e-4 && o[1] <= t.hi[1] + 1e-4
                    {
                        if let Some(th) = hit(o, d, t.pts) {
                            if th > 0.0 && th < best_t {
                                best_t = th;
                            }
                        }
                    }
                }
            } else if sp < 63 {
                stack[sp] = node.left;
                stack[sp + 1] = node.right;
                sp += 2;
            }
        }
        if best_t.is_finite() { Some(best_t) } else { None }
    }

    /// Vertical upward raycast `+Z` returning smallest positive hit distance `t`, if any.
    pub fn raycast_up(&self, o: V3) -> Option<f64> {
        if self.nodes.is_empty() {
            return None;
        }
        let d = [0.0, 0.0, 1.0];
        let inv_d = [1.0e12, 1.0e12, 1.0];
        let mut best_t = f64::INFINITY;
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if !ray_aabb_hit(o, inv_d, node.lo, node.hi) {
                continue;
            }
            if node.count > 0 {
                for t in &self.tris[node.start..node.start + node.count] {
                    if o[0] >= t.lo[0] - 1e-4 && o[0] <= t.hi[0] + 1e-4
                        && o[1] >= t.lo[1] - 1e-4 && o[1] <= t.hi[1] + 1e-4
                    {
                        if let Some(th) = hit(o, d, t.pts) {
                            if th > 0.0 && th < best_t {
                                best_t = th;
                            }
                        }
                    }
                }
            } else if sp < 63 {
                stack[sp] = node.left;
                stack[sp + 1] = node.right;
                sp += 2;
            }
        }
        if best_t.is_finite() { Some(best_t) } else { None }
    }

    /// Odd-parity ray cast test whether `p` lies strictly inside the closed BVH meshes.
    pub fn holds(&self, p: V3) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inside_any_box = self.part_bounds.iter().any(|(lo, hi)| {
            p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1] && p[2] >= lo[2] && p[2] <= hi[2]
        });
        if !inside_any_box {
            return false;
        }
        let d = unit([0.3128, 0.5477, 0.7763]);
        let inv_d = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
        let mut hits = 0usize;
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;
        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if !ray_aabb_hit(p, inv_d, node.lo, node.hi) {
                continue;
            }
            if node.count > 0 {
                for t in &self.tris[node.start..node.start + node.count] {
                    if ray_aabb_hit(p, inv_d, t.lo, t.hi) && hit(p, d, t.pts).is_some_and(|x| x > 0.0) {
                        hits += 1;
                    }
                }
            } else {
                if sp < 63 {
                    stack[sp] = node.left;
                    stack[sp + 1] = node.right;
                    sp += 2;
                }
            }
        }
        hits % 2 == 1
    }

    /// Signed distance-like penetration: positive if `p` is inside or within `pad` of the surface.
    pub fn penetration_depth(&self, p: V3, pad: f64) -> Option<(V3, V3, f64)> {
        let (q, n, d) = self.closest_surface(p, pad + 80.0)?;
        let side_sign = dot(sub(p, q), n);
        if side_sign < 0.0 && self.holds(p) {
            return Some((q, n, d + pad));
        }
        if d < pad {
            let push_dir = if d > 1e-6 && side_sign >= 0.0 {
                unit(sub(p, q))
            } else {
                n
            };
            return Some((q, push_dir, pad - d));
        }
        None
    }

    pub fn resolve_exterior(&self, p: &mut V3, pad: f64) -> bool {
        if let Some((q, push_dir, _)) = self.penetration_depth(*p, pad) {
            *p = add(q, mul(push_dir, pad));
            return true;
        }
        false
    }
}

#[derive(Clone, Copy)]
struct DistConstraint {
    a: usize,
    b: usize,
    rest: f64,
    alpha: f64, // physical compliance (s^2 / kg); scaled by 1 / dt^2 in solver
}

#[derive(Clone, Copy)]
struct BendConstraint {
    p0: usize,
    p1: usize,
    p2: usize,
    p3: usize,
    rest_angle: f64,
    alpha: f64, // physical bending compliance (s^2 / (kg * mm^2)); scaled by 1 / dt^2 in solver
}

/// XPBD distance constraint projection with `alpha_tilde = alpha / dt^2`.
#[inline]
fn solve_distance_dt(pos: &mut [V3], inv_m: &[f64], c: &DistConstraint, lambda: &mut f64, dt2: f64) {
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
    let alpha_tilde = c.alpha / dt2;
    let err = d - c.rest;
    let dl = (-err - alpha_tilde * *lambda) / (w_sum + alpha_tilde);
    *lambda += dl;
    let corr = mul(delta, dl / d);
    if wa > 0.0 {
        pos[c.a] = sub(pos[c.a], mul(corr, wa));
    }
    if wb > 0.0 {
        pos[c.b] = add(pos[c.b], mul(corr, wb));
    }
}

/// Discrete shell dihedral-angle XPBD constraint projection (`alpha_tilde = alpha / dt^2`).
#[inline]
fn solve_dihedral_bend(pos: &mut [V3], inv_m: &[f64], b: &BendConstraint, lambda: &mut f64, dt2: f64) {
    let w0 = inv_m[b.p0];
    let w1 = inv_m[b.p1];
    let w2 = inv_m[b.p2];
    let w3 = inv_m[b.p3];
    if w0 + w1 + w2 + w3 <= 1e-12 {
        return;
    }
    let p0 = pos[b.p0];
    let e = sub(pos[b.p1], p0);
    let el = len(e);
    if el < 1e-4 {
        return;
    }
    let e_unit = mul(e, 1.0 / el);
    let a = sub(pos[b.p2], p0);
    let bv = sub(pos[b.p3], p0);
    let c1 = cross(e, a);
    let c2 = cross(bv, e);
    let a1 = len(c1);
    let a2 = len(c2);
    if a1 < 1e-3 || a2 < 1e-3 {
        return;
    }
    let n1 = mul(c1, 1.0 / a1);
    let n2 = mul(c2, 1.0 / a2);

    let cos_t = dot(n1, n2).clamp(-1.0, 1.0);
    let sin_t = dot(cross(n1, n2), e_unit);
    let theta = sin_t.atan2(cos_t);
    let err = theta - b.rest_angle;
    if err.abs() < 1e-6 {
        return;
    }

    let g2 = mul(n1, -el / a1);
    let g3 = mul(n2, -el / a2);
    let u2 = dot(a, e) / (el * a1);
    let u3 = dot(bv, e) / (el * a2);
    let g1 = add(mul(n1, u2), mul(n2, u3));
    let g0 = mul(add(g1, add(g2, g3)), -1.0);

    let w_sum = w0 * dot(g0, g0) + w1 * dot(g1, g1) + w2 * dot(g2, g2) + w3 * dot(g3, g3);
    if w_sum <= 1e-16 {
        return;
    }
    let alpha_tilde = b.alpha / dt2;
    let dl = (-err - alpha_tilde * *lambda) / (w_sum + alpha_tilde);
    // Clamp per-step angular impulse so inverted sliver folds cannot destabilize solver
    let max_step = el * 0.25;
    let max_g = len(g0).max(len(g1)).max(len(g2)).max(len(g3)).max(1e-9);
    let max_w = w0.max(w1).max(w2).max(w3).max(1e-12);
    let dl_clamped = dl.clamp(-max_step / (max_w * max_g), max_step / (max_w * max_g));
    *lambda += dl_clamped;

    if w0 > 0.0 { pos[b.p0] = add(pos[b.p0], mul(g0, w0 * dl_clamped)); }
    if w1 > 0.0 { pos[b.p1] = add(pos[b.p1], mul(g1, w1 * dl_clamped)); }
    if w2 > 0.0 { pos[b.p2] = add(pos[b.p2], mul(g2, w2 * dl_clamped)); }
    if w3 > 0.0 { pos[b.p3] = add(pos[b.p3], mul(g3, w3 * dl_clamped)); }
}

/// Push particle outside capsule `(a, b, r + pad)`, returning `(hit, penetration)`.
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

#[inline]
fn capsule_penetration(p: V3, cap: &ClothCapsule) -> f64 {
    let ab = sub(cap.b, cap.a);
    let ab2 = dot(ab, ab);
    let t = if ab2 > 1e-12 {
        (dot(sub(p, cap.a), ab) / ab2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = add(cap.a, mul(ab, t));
    (cap.r - len(sub(p, closest))).max(0.0)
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

#[inline]
fn box_penetration(p: V3, b: &ClothBox) -> f64 {
    if p[0] > b.lo[0] && p[0] < b.hi[0] && p[1] > b.lo[1] && p[1] < b.hi[1] && p[2] > b.lo[2] && p[2] < b.hi[2] {
        let dx = (p[0] - b.lo[0]).min(b.hi[0] - p[0]);
        let dy = (p[1] - b.lo[1]).min(b.hi[1] - p[1]);
        let dz = (p[2] - b.lo[2]).min(b.hi[2] - p[2]);
        dx.min(dy).min(dz)
    } else {
        0.0
    }
}

fn apply_friction(p: &mut V3, prev: &mut V3, friction: f64) {
    let disp = sub(*p, *prev);
    let keep = (1.0 - friction).clamp(0.0, 1.0);
    *prev = sub(*p, mul(disp, keep));
}

#[inline]
fn closest_seg_seg(p0: V3, p1: V3, q0: V3, q1: V3) -> (f64, f64, V3, V3) {
    let d1 = sub(p1, p0);
    let d2 = sub(q1, q0);
    let r = sub(p0, q0);
    let a = dot(d1, d1);
    let e = dot(d2, d2);
    let f = dot(d2, r);
    let (s, t) = if a <= 1e-12 && e <= 1e-12 {
        (0.0, 0.0)
    } else if a <= 1e-12 {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = dot(d1, r);
        if e <= 1e-12 {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = dot(d1, d2);
            let denom = a * e - b * b;
            let mut s = if denom.abs() > 1e-12 { ((b * f - c * e) / denom).clamp(0.0, 1.0) } else { 0.0 };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    (s, t, add(p0, mul(d1, s)), add(q0, mul(d2, t)))
}

/// Convert normalized stiffness in `(0, 1]` into physical inverse stiffness compliance `alpha` (`s^2 / kg`).
#[inline]
fn stiff_to_phys_alpha(stiff: f64, ref_mass: f64) -> f64 {
    let s = stiff.clamp(0.02, 0.9995);
    // At s -> 0.996, compliance ~ 4e-3 / (ref_mass / dt_ref^2); at lower s, softer.
    let rel = (1.0 - s) / s;
    rel * (1.2e-4 / ref_mass.max(1e-7))
}

fn compute_rest_uv_grid(grid: &[Vec<V3>]) -> Vec<Vec<[f64; 2]>> {
    let nu = grid.len();
    let nv = grid[0].len();
    let mut u_acc = vec![0.0; nu];
    for i in 1..nu {
        let avg_du: f64 = (0..nv).map(|j| len(sub(grid[i][j], grid[i - 1][j]))).sum::<f64>() / nv as f64;
        u_acc[i] = u_acc[i - 1] + avg_du.max(1e-4);
    }
    let mut v_acc = vec![0.0; nv];
    for j in 1..nv {
        let avg_dv: f64 = (0..nu).map(|i| len(sub(grid[i][j], grid[i][j - 1]))).sum::<f64>() / nu as f64;
        v_acc[j] = v_acc[j - 1] + avg_dv.max(1e-4);
    }
    let mut uv = Vec::with_capacity(nu);
    for i in 0..nu {
        let mut row = Vec::with_capacity(nv);
        for j in 0..nv {
            row.push([u_acc[i], v_acc[j]]);
        }
        uv.push(row);
    }
    uv
}

/// Adaptive grid subdivision near pinned vertices so grommets, corners, and poles receive denser mesh resolution.
fn subdivide_near_pins(
    grid_init: &[Vec<V3>],
    rest_uv: &[Vec<[f64; 2]>],
    pins: &[(usize, usize)],
    max_cell_mm: f64,
) -> (Vec<Vec<V3>>, Vec<Vec<[f64; 2]>>, Vec<(usize, usize)>) {
    let nu = grid_init.len();
    let nv = grid_init[0].len();
    if pins.is_empty() || nu >= 36 || nv >= 36 {
        return (grid_init.to_vec(), rest_uv.to_vec(), pins.to_vec());
    }
    let mut pin_u = vec![false; nu];
    let mut pin_v = vec![false; nv];
    for &(u, v) in pins {
        if u < nu { pin_u[u] = true; }
        if v < nv { pin_v[v] = true; }
    }
    let full_u = pin_u.iter().filter(|&&b| b).count() >= nu.saturating_sub(1);
    let full_v = pin_v.iter().filter(|&&b| b).count() >= nv.saturating_sub(1);
    let mut split_u = vec![false; nu - 1];
    if !full_u {
        for u in 0..nu - 1 {
            if pin_u[u] || pin_u[u + 1] {
                let max_du = (0..nv).map(|v| len(sub(grid_init[u + 1][v], grid_init[u][v]))).fold(0.0, f64::max);
                if max_du > max_cell_mm {
                    split_u[u] = true;
                }
            }
        }
    }
    let mut split_v = vec![false; nv - 1];
    if !full_v {
        for v in 0..nv - 1 {
            if pin_v[v] || pin_v[v + 1] {
                let max_dv = (0..nu).map(|u| len(sub(grid_init[u][v + 1], grid_init[u][v]))).fold(0.0, f64::max);
                if max_dv > max_cell_mm {
                    split_v[v] = true;
                }
            }
        }
    }
    if !split_u.iter().any(|&b| b) && !split_v.iter().any(|&b| b) {
        return (grid_init.to_vec(), rest_uv.to_vec(), pins.to_vec());
    }

    // Build U-refined grid first
    let mut u_map = vec![0usize; nu];
    let mut g_u: Vec<Vec<V3>> = Vec::with_capacity(nu * 2);
    let mut uv_u: Vec<Vec<[f64; 2]>> = Vec::with_capacity(nu * 2);
    for u in 0..nu {
        u_map[u] = g_u.len();
        g_u.push(grid_init[u].clone());
        uv_u.push(rest_uv[u].clone());
        if u + 1 < nu && split_u[u] && g_u.len() + (nu - u) < 40 {
            let mid_row: Vec<V3> = (0..nv).map(|v| lerp(grid_init[u][v], grid_init[u + 1][v], 0.5)).collect();
            let mid_uv: Vec<[f64; 2]> = (0..nv).map(|v| [
                0.5 * (rest_uv[u][v][0] + rest_uv[u + 1][v][0]),
                0.5 * (rest_uv[u][v][1] + rest_uv[u + 1][v][1]),
            ]).collect();
            g_u.push(mid_row);
            uv_u.push(mid_uv);
        }
    }

    // Build V-refined grid
    let mut v_map = vec![0usize; nv];
    let mut out_g: Vec<Vec<V3>> = vec![Vec::with_capacity(nv * 2); g_u.len()];
    let mut out_uv: Vec<Vec<[f64; 2]>> = vec![Vec::with_capacity(nv * 2); g_u.len()];
    for v in 0..nv {
        v_map[v] = out_g[0].len();
        for ui in 0..g_u.len() {
            out_g[ui].push(g_u[ui][v]);
            out_uv[ui].push(uv_u[ui][v]);
        }
        if v + 1 < nv && split_v[v] && out_g[0].len() + (nv - v) < 40 {
            for ui in 0..g_u.len() {
                out_g[ui].push(lerp(g_u[ui][v], g_u[ui][v + 1], 0.5));
                out_uv[ui].push([
                    0.5 * (uv_u[ui][v][0] + uv_u[ui][v + 1][0]),
                    0.5 * (uv_u[ui][v][1] + uv_u[ui][v + 1][1]),
                ]);
            }
        }
    }

    let mapped_pins: Vec<(usize, usize)> = pins
        .iter()
        .filter(|&&(u, v)| u < nu && v < nv)
        .map(|&(u, v)| (u_map[u], v_map[v]))
        .collect();
    (out_g, out_uv, mapped_pins)
}

/// Build interior edge dihedral bending constraints for a `nu x nv` quad grid triangulated along `(u,v)-(u+1,v+1)`.
fn build_grid_bend_constraints(
    nu: usize,
    nv: usize,
    pos: &[V3],
    inv_m: &[f64],
    alpha_bend: f64,
    preserve_rest_bend: bool,
) -> Vec<BendConstraint> {
    let idx = |u: usize, v: usize| u * nv + v;
    let mut out = Vec::with_capacity(nu * nv * 3);
    let mut push_b = |p0: usize, p1: usize, p2: usize, p3: usize| {
        if inv_m[p0] == 0.0 && inv_m[p1] == 0.0 && inv_m[p2] == 0.0 && inv_m[p3] == 0.0 {
            return;
        }
        let e = sub(pos[p1], pos[p0]);
        let el = len(e);
        if el < 1e-4 {
            return;
        }
        let e_unit = mul(e, 1.0 / el);
        let c1 = cross(e, sub(pos[p2], pos[p0]));
        let c2 = cross(sub(pos[p3], pos[p0]), e);
        let a1 = len(c1);
        let a2 = len(c2);
        if a1 < 1e-3 || a2 < 1e-3 {
            return;
        }
        let n1 = mul(c1, 1.0 / a1);
        let n2 = mul(c2, 1.0 / a2);
        let rest_angle = dot(cross(n1, n2), e_unit).atan2(dot(n1, n2).clamp(-1.0, 1.0));
        let ra = if preserve_rest_bend { rest_angle } else { 0.0 };
        out.push(BendConstraint { p0, p1, p2, p3, rest_angle: ra, alpha: alpha_bend });
    };

    for u in 0..nu - 1 {
        for v in 0..nv - 1 {
            // Diagonal inside quad (u,v)-(u+1,v+1): tri1=(u,v),(u+1,v+1),(u+1,v) and tri2=(u,v),(u,v+1),(u+1,v+1)
            push_b(idx(u, v), idx(u + 1, v + 1), idx(u + 1, v), idx(u, v + 1));
            // Vertical interior edge along v: between quad (u-1, v) and quad (u, v)
            if u + 2 < nu {
                // Edge (u+1, v) -> (u+1, v+1)
                push_b(idx(u + 1, v), idx(u + 1, v + 1), idx(u + 2, v + 1), idx(u, v));
            }
            // Horizontal interior edge along u:
            if v + 2 < nv {
                // Edge (u, v+1) -> (u+1, v+1)
                push_b(idx(u, v + 1), idx(u + 1, v + 1), idx(u, v), idx(u + 1, v + 2));
            }
        }
    }
    out
}

/// Resolve vertex-triangle AND edge-edge self-collision across a triangle mesh using a spatial hash grid.
fn resolve_mesh_self_collision(
    pos: &mut [V3],
    prev: &mut [V3],
    rest_pos: &[V3],
    inv_m: &[f64],
    tris: &[[usize; 3]],
    edges: &[(usize, usize)],
    min_sep: f64,
    friction: f64,
) {
    if tris.is_empty() || min_sep <= 0.1 {
        return;
    }
    let cell = (min_sep * 2.5).max(12.0);
    let inv_cell = 1.0 / cell;
    let sep2 = min_sep * min_sep;

    let mut tri_grid: BTreeMap<[i64; 3], Vec<usize>> = BTreeMap::new();
    for (ti, t) in tris.iter().enumerate() {
        let [a, b, c] = [pos[t[0]], pos[t[1]], pos[t[2]]];
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        for q in [a, b, c] {
            for k in 0..3 {
                lo[k] = lo[k].min(q[k] - min_sep);
                hi[k] = hi[k].max(q[k] + min_sep);
            }
        }
        let ix0 = (lo[0] * inv_cell).floor() as i64;
        let ix1 = (hi[0] * inv_cell).floor() as i64;
        let iy0 = (lo[1] * inv_cell).floor() as i64;
        let iy1 = (hi[1] * inv_cell).floor() as i64;
        let iz0 = (lo[2] * inv_cell).floor() as i64;
        let iz1 = (hi[2] * inv_cell).floor() as i64;
        if (ix1 - ix0 + 1) * (iy1 - iy0 + 1) * (iz1 - iz0 + 1) > 64 {
            continue;
        }
        for ix in ix0..=ix1 {
            for iy in iy0..=iy1 {
                for iz in iz0..=iz1 {
                    tri_grid.entry([ix, iy, iz]).or_default().push(ti);
                }
            }
        }
    }

    // 1. Vertex-Triangle collision
    for vi in 0..pos.len() {
        if inv_m[vi] == 0.0 {
            continue;
        }
        let p = pos[vi];
        let key = [
            (p[0] * inv_cell).floor() as i64,
            (p[1] * inv_cell).floor() as i64,
            (p[2] * inv_cell).floor() as i64,
        ];
        let Some(cands) = tri_grid.get(&key) else { continue; };
        for &ti in cands {
            let t = tris[ti];
            if t[0] == vi || t[1] == vi || t[2] == vi {
                continue;
            }
            // Skip triangles within rest proximity (adjacent mesh region)
            let rp = rest_pos[vi];
            if len(sub(rp, rest_pos[t[0]])) < min_sep * 1.45
                || len(sub(rp, rest_pos[t[1]])) < min_sep * 1.45
                || len(sub(rp, rest_pos[t[2]])) < min_sep * 1.45
            {
                continue;
            }
            let tri_p = [pos[t[0]], pos[t[1]], pos[t[2]]];
            let q = on_tri(pos[vi], tri_p);
            let diff = sub(pos[vi], q);
            let d2 = dot(diff, diff);
            if d2 < sep2 {
                let d = d2.sqrt();
                let n = if d > 1e-6 {
                    mul(diff, 1.0 / d)
                } else {
                    unit(cross(sub(tri_p[1], tri_p[0]), sub(tri_p[2], tri_p[0])))
                };
                let pen = min_sep - d;
                let wv = inv_m[vi];
                let wt = (inv_m[t[0]] + inv_m[t[1]] + inv_m[t[2]]) / 3.0;
                let w_sum = wv + wt;
                if w_sum > 1e-12 {
                    let s_v = wv / w_sum;
                    let s_t = wt / w_sum;
                    pos[vi] = add(pos[vi], mul(n, pen * s_v));
                    for &k in &t {
                        if inv_m[k] > 0.0 {
                            pos[k] = sub(pos[k], mul(n, pen * s_t * (inv_m[k] / (wt * 3.0).max(1e-12))));
                        }
                    }
                    apply_friction(&mut pos[vi], &mut prev[vi], friction * 0.5);
                }
            }
        }
    }

    // 2. Edge-Edge collision via spatial hash of edges
    let mut edge_grid: BTreeMap<[i64; 3], Vec<usize>> = BTreeMap::new();
    for (ei, &(a, b)) in edges.iter().enumerate() {
        let pa = pos[a];
        let pb = pos[b];
        let ix0 = ((pa[0].min(pb[0]) - min_sep) * inv_cell).floor() as i64;
        let ix1 = ((pa[0].max(pb[0]) + min_sep) * inv_cell).floor() as i64;
        let iy0 = ((pa[1].min(pb[1]) - min_sep) * inv_cell).floor() as i64;
        let iy1 = ((pa[1].max(pb[1]) + min_sep) * inv_cell).floor() as i64;
        let iz0 = ((pa[2].min(pb[2]) - min_sep) * inv_cell).floor() as i64;
        let iz1 = ((pa[2].max(pb[2]) + min_sep) * inv_cell).floor() as i64;
        if (ix1 - ix0 + 1) * (iy1 - iy0 + 1) * (iz1 - iz0 + 1) > 48 {
            continue;
        }
        for ix in ix0..=ix1 {
            for iy in iy0..=iy1 {
                for iz in iz0..=iz1 {
                    edge_grid.entry([ix, iy, iz]).or_default().push(ei);
                }
            }
        }
    }

    for cell_edges in edge_grid.values() {
        if cell_edges.len() < 2 {
            continue;
        }
        let m = cell_edges.len().min(32);
        for i in 0..m {
            let e1 = edges[cell_edges[i]];
            for j in (i + 1)..m {
                let e2 = edges[cell_edges[j]];
                if e1.0 == e2.0 || e1.0 == e2.1 || e1.1 == e2.0 || e1.1 == e2.1 {
                    continue;
                }
                if inv_m[e1.0] + inv_m[e1.1] + inv_m[e2.0] + inv_m[e2.1] <= 1e-12 {
                    continue;
                }
                // Skip rest-adjacent edges
                if len(sub(rest_pos[e1.0], rest_pos[e2.0])) < min_sep * 1.45
                    || len(sub(rest_pos[e1.1], rest_pos[e2.1])) < min_sep * 1.45
                {
                    continue;
                }
                let (s, t, c1, c2) = closest_seg_seg(pos[e1.0], pos[e1.1], pos[e2.0], pos[e2.1]);
                let diff = sub(c1, c2);
                let d2 = dot(diff, diff);
                if d2 < sep2 && d2 > 1e-12 {
                    let d = d2.sqrt();
                    let n = mul(diff, 1.0 / d);
                    let pen = min_sep - d;
                    let w_a0 = inv_m[e1.0] * (1.0 - s);
                    let w_a1 = inv_m[e1.1] * s;
                    let w_b0 = inv_m[e2.0] * (1.0 - t);
                    let w_b1 = inv_m[e2.1] * t;
                    let w_tot = w_a0 * (1.0 - s) + w_a1 * s + w_b0 * (1.0 - t) + w_b1 * t;
                    if w_tot > 1e-12 {
                        let k = pen / w_tot;
                        if inv_m[e1.0] > 0.0 { pos[e1.0] = add(pos[e1.0], mul(n, k * w_a0)); }
                        if inv_m[e1.1] > 0.0 { pos[e1.1] = add(pos[e1.1], mul(n, k * w_a1)); }
                        if inv_m[e2.0] > 0.0 { pos[e2.0] = sub(pos[e2.0], mul(n, k * w_b0)); }
                        if inv_m[e2.1] > 0.0 { pos[e2.1] = sub(pos[e2.1], mul(n, k * w_b1)); }
                    }
                }
            }
        }
    }
}

fn validate_finite(pos: &[V3], who: &str) -> Result<(), String> {
    for (i, p) in pos.iter().enumerate() {
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
            return Err(format!("{who}: non-finite vertex position at index {i}: {p:?}"));
        }
    }
    Ok(())
}

fn compute_edge_frames(grid: &[Vec<V3>]) -> (ClothEdgeFrames, Vec<(String, Frame)>) {
    let nu = grid.len();
    let nv = grid[0].len();
    let mid_u = nu / 2;
    let mid_v = nv / 2;
    let u_lo: Vec<V3> = grid[0].clone();
    let u_hi: Vec<V3> = grid[nu - 1].clone();
    let v_lo: Vec<V3> = (0..nu).map(|u| grid[u][0]).collect();
    let v_hi: Vec<V3> = (0..nu).map(|u| grid[u][nv - 1]).collect();
    let u_mid: Vec<V3> = grid[mid_u].clone();
    let corners = [
        grid[0][0],
        grid[nu - 1][0],
        grid[nu - 1][nv - 1],
        grid[0][nv - 1],
    ];
    let edge_frames = ClothEdgeFrames { u_lo, u_hi, v_lo, v_hi, u_mid, corners };

    let tangent_v = |u: usize, v: usize| {
        if v + 1 < nv {
            unit(sub(grid[u][v + 1], grid[u][v]))
        } else {
            unit(sub(grid[u][v], grid[u][v - 1]))
        }
    };
    let attachment_frames = vec![
        ("corner_00".into(), Frame::at(corners[0], tangent_v(0, 0))),
        ("corner_10".into(), Frame::at(corners[1], tangent_v(nu - 1, 0))),
        ("corner_11".into(), Frame::at(corners[2], tangent_v(nu - 1, nv - 1))),
        ("corner_01".into(), Frame::at(corners[3], tangent_v(0, nv - 1))),
        ("ridge_front".into(), Frame::at(grid[mid_u][0], tangent_v(mid_u, 0))),
        ("ridge_back".into(), Frame::at(grid[mid_u][nv - 1], tangent_v(mid_u, nv - 1))),
        ("mid_u0".into(), Frame::at(grid[0][mid_v], tangent_v(0, mid_v))),
        ("mid_u1".into(), Frame::at(grid[nu - 1][mid_v], tangent_v(nu - 1, mid_v))),
        ("mid_v0".into(), Frame::at(grid[mid_u][0], [1.0, 0.0, 0.0])),
        ("mid_v1".into(), Frame::at(grid[mid_u][nv - 1], [1.0, 0.0, 0.0])),
    ];
    (edge_frames, attachment_frames)
}

fn validate_shell_penetrations(
    part: &Part,
    pinned_pts: &[V3],
    capsules: &[ClothCapsule],
    boxes: &[ClothBox],
    floor_z: Option<f64>,
    mesh_bvh: Option<&ClothMeshBvh>,
    thickness: f64,
) -> f64 {
    let mut max_pen = 0.0_f64;
    let pin_skip_r2 = (thickness * 1.15).powi(2);
    for &v in &part.v {
        // If caller explicitly placed a pin inside a collider, skip pin-vicinity false positives only if pinned inside
        let near_pin = pinned_pts.iter().any(|&pp| {
            let d = sub(v, pp);
            dot(d, d) < pin_skip_r2
        });
        if near_pin {
            continue;
        }
        for cap in capsules {
            max_pen = max_pen.max(capsule_penetration(v, cap));
        }
        for bx in boxes {
            max_pen = max_pen.max(box_penetration(v, bx));
        }
        if let Some(fz) = floor_z {
            max_pen = max_pen.max((fz - v[2]).max(0.0));
        }
        if let Some(bvh) = mesh_bvh {
            if let Some((_, _, pen)) = bvh.penetration_depth(v, 0.0) {
                max_pen = max_pen.max(pen);
            }
        }
    }
    max_pen
}

fn enforce_capsule_clearance(
    grid: &mut [Vec<V3>],
    pins: &[(usize, usize)],
    capsules: &[ClothCapsule],
    thickness: f64,
) {
    if capsules.is_empty() || grid.len() < 2 || grid[0].len() < 2 {
        return;
    }
    let nu = grid.len();
    let nv = grid[0].len();
    let ht = thickness * 0.5;
    let pad_vert = ht + 0.85;
    let pad_edge = ht + 0.65;
    let mut is_pin = vec![vec![false; nv]; nu];
    for &(u, v) in pins {
        if u < nu && v < nv {
            is_pin[u][v] = true;
        }
    }
    let push_point_from_cap = |pt: V3, cap: &ClothCapsule, min_d: f64| -> Option<V3> {
        let ab = sub(cap.b, cap.a);
        let ab2 = dot(ab, ab);
        let t = if ab2 > 1e-12 {
            (dot(sub(pt, cap.a), ab) / ab2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let closest = add(cap.a, mul(ab, t));
        let diff = sub(pt, closest);
        let d = len(diff);
        if d < min_d {
            let n = if d > 1e-6 { mul(diff, 1.0 / d) } else { [0.0, 0.0, 1.0] };
            Some(mul(n, min_d - d))
        } else {
            None
        }
    };

    for _pass in 0..3 {
        for u in 0..nu {
            for v in 0..nv {
                if is_pin[u][v] {
                    continue;
                }
                for cap in capsules {
                    if let Some(corr) = push_point_from_cap(grid[u][v], cap, cap.r + pad_vert) {
                        grid[u][v] = add(grid[u][v], corr);
                    }
                }
            }
        }
        for u in 0..nu {
            for v in 0..nv {
                let mut nbrs: Vec<(usize, usize)> = Vec::with_capacity(3);
                if u + 1 < nu { nbrs.push((u + 1, v)); }
                if v + 1 < nv { nbrs.push((u, v + 1)); }
                if u + 1 < nu && v + 1 < nv { nbrs.push((u + 1, v + 1)); }
                for (nu2, nv2) in nbrs {
                    if is_pin[u][v] && is_pin[nu2][nv2] {
                        continue;
                    }
                    for &t_s in &[0.25_f64, 0.50, 0.75] {
                        let q_pt = lerp(grid[u][v], grid[nu2][nv2], t_s);
                        for cap in capsules {
                            if let Some(corr) = push_point_from_cap(q_pt, cap, cap.r + pad_edge) {
                                match (is_pin[u][v], is_pin[nu2][nv2]) {
                                    (false, false) => {
                                        grid[u][v] = add(grid[u][v], corr);
                                        grid[nu2][nv2] = add(grid[nu2][nv2], corr);
                                    }
                                    (true, false) => {
                                        grid[nu2][nv2] = add(grid[nu2][nv2], corr);
                                    }
                                    (false, true) => {
                                        grid[u][v] = add(grid[u][v], corr);
                                    }
                                    (true, true) => {}
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut vn_raw = vec![vec![[0.0; 3]; nv]; nu];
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
                vn_raw[u][v] = add(vn_raw[u][v], qn);
                vn_raw[u + 1][v] = add(vn_raw[u + 1][v], qn);
                vn_raw[u + 1][v + 1] = add(vn_raw[u + 1][v + 1], qn);
                vn_raw[u][v + 1] = add(vn_raw[u][v + 1], qn);
            }
        }
        let vn: Vec<Vec<V3>> = vn_raw
            .into_iter()
            .map(|row| row.into_iter().map(|n| if len(n) > 1e-8 { unit(n) } else { [0.0, 0.0, 1.0] }).collect())
            .collect();
        for u in 0..nu {
            for v in 0..nv {
                if is_pin[u][v] {
                    continue;
                }
                for cap in capsules {
                    for sign in [-1.0_f64, 1.0_f64] {
                        let fpt = add(grid[u][v], mul(vn[u][v], sign * ht));
                        if let Some(corr) = push_point_from_cap(fpt, cap, cap.r + 0.55) {
                            grid[u][v] = add(grid[u][v], corr);
                        }
                    }
                }
            }
        }
    }
}

/// Full XPBD cloth sheet simulation returning structured diagnostics (`ClothSolveResult`).
#[allow(clippy::too_many_arguments)]
pub fn sim_cloth_sheet_ex(
    name: &str,
    material: Material,
    grid_init: &[Vec<V3>],
    pins: &[(usize, usize)],
    capsules: &[ClothCapsule],
    boxes: &[ClothBox],
    floor_z: Option<f64>,
    mesh_bvh: Option<&ClothMeshBvh>,
    cfg: &ClothSolveConfig,
) -> Result<ClothSolveResult, String> {
    let nu0 = grid_init.len();
    if nu0 < 2 {
        return Err(format!("sim_cloth_sheet {name}: grid needs at least 2 rows"));
    }
    let nv0 = grid_init[0].len();
    if nv0 < 2 || grid_init.iter().any(|row| row.len() != nv0) {
        return Err(format!("sim_cloth_sheet {name}: grid rows must be uniform with >= 2 columns"));
    }
    if cfg.thickness < 2.0 {
        return Err(format!("sim_cloth_sheet {name}: thickness must be >= 2 mm, got {}", cfg.thickness));
    }

    let base_uv_mm = compute_rest_uv_grid(grid_init);
    let (grid_sub, rest_uv_mm, pins_sub) = if cfg.adaptive_subdivide {
        subdivide_near_pins(grid_init, &base_uv_mm, pins, cfg.max_pin_cell_mm)
    } else {
        (grid_init.to_vec(), base_uv_mm, pins.to_vec())
    };

    let nu = grid_sub.len();
    let nv = grid_sub[0].len();
    let n = nu * nv;
    let idx = |u: usize, v: usize| u * nv + v;
    let slack = cfg.slack.clamp(0.955, 1.30);
    let iters = cfg.iters.clamp(20, 500);
    let substeps = cfg.substeps.clamp(1, 6);
    let pad = cfg.thickness * 0.56;
    let pad_bvh = cfg.thickness * 0.5 + if cfg.bvh_pad_extra_mm > 0.0 {
        cfg.bvh_pad_extra_mm
    } else {
        0.06 * cfg.thickness
    };

    let mut pos: Vec<V3> = Vec::with_capacity(n);
    for row in &grid_sub {
        pos.extend_from_slice(row);
    }
    validate_finite(&pos, name)?;
    let rest_pos = pos.clone();

    // Triangle list & represented triangle area per vertex (`m_i = sum(area_tri / 3) * areal_density`).
    let mut tris: Vec<[usize; 3]> = Vec::with_capacity((nu - 1) * (nv - 1) * 2);
    let mut area_v = vec![0.0_f64; n];
    for u in 0..nu - 1 {
        for v in 0..nv - 1 {
            let (i00, i10, i11, i01) = (idx(u, v), idx(u + 1, v), idx(u + 1, v + 1), idx(u, v + 1));
            tris.push([i00, i10, i11]);
            tris.push([i00, i11, i01]);
            let a1 = tri_area(pos[i00], pos[i10], pos[i11]);
            let a2 = tri_area(pos[i00], pos[i11], pos[i01]);
            for k in [i00, i10, i11] {
                area_v[k] += a1 / 3.0;
            }
            for k in [i00, i11, i01] {
                area_v[k] += a2 / 3.0;
            }
        }
    }

    let mut total_area = 0.0;
    let mut avg_edge_sum = 0.0;
    let mut edge_cnt = 0usize;
    for u in 0..nu {
        for v in 0..nv {
            if u + 1 < nu {
                avg_edge_sum += len(sub(pos[idx(u + 1, v)], pos[idx(u, v)]));
                edge_cnt += 1;
            }
            if v + 1 < nv {
                avg_edge_sum += len(sub(pos[idx(u, v + 1)], pos[idx(u, v)]));
                edge_cnt += 1;
            }
        }
    }
    let avg_edge = if edge_cnt > 0 { (avg_edge_sum / edge_cnt as f64).max(2.0) } else { 50.0 };
    for &a in &area_v {
        total_area += a;
    }
    let mean_area = (total_area / n as f64).max(1.0);
    let ref_mass = (mean_area * cfg.areal_density).max(1e-7);

    let mut is_pin = vec![false; n];
    for &(u, v) in &pins_sub {
        if u < nu && v < nv {
            is_pin[idx(u, v)] = true;
        }
    }
    let mut inv_m = vec![0.0_f64; n];
    for i in 0..n {
        if !is_pin[i] {
            let m_i = (area_v[i].max(mean_area * 0.15) * cfg.areal_density).max(1e-8);
            inv_m[i] = 1.0 / m_i;
        }
    }

    let alpha_warp = stiff_to_phys_alpha(cfg.warp_stiff, ref_mass);
    let alpha_weft = stiff_to_phys_alpha(cfg.weft_stiff, ref_mass);
    let alpha_shear = stiff_to_phys_alpha(cfg.shear_stiff, ref_mass);
    let bend_rigidity = cfg.bend_stiff.clamp(0.02, 0.95) * cfg.areal_density * 1.2e7;
    let alpha_bend = 1.0 / bend_rigidity.max(1e-6);

    let mut constraints: Vec<DistConstraint> = Vec::with_capacity(n * 4);
    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(n * 3);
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
                let on_perim = v == 0 || v == nv - 1;
                let sc = if on_perim { cfg.perimeter_scale } else { slack };
                push_c(idx(u, v), idx(u + 1, v), alpha_warp, sc);
                edges.push((idx(u, v), idx(u + 1, v)));
            }
            if v + 1 < nv {
                let on_perim = u == 0 || u == nu - 1;
                let sc = if on_perim { cfg.perimeter_scale } else { slack };
                push_c(idx(u, v), idx(u, v + 1), alpha_weft, sc);
                edges.push((idx(u, v), idx(u, v + 1)));
            }
            if u + 1 < nu && v + 1 < nv {
                push_c(idx(u, v), idx(u + 1, v + 1), alpha_shear, slack);
                push_c(idx(u + 1, v), idx(u, v + 1), alpha_shear, slack);
            }
        }
    }
    let bend_constraints = build_grid_bend_constraints(nu, nv, &pos, &inv_m, alpha_bend, cfg.preserve_rest_bend);

    // Deterministic SplitMix64 micro-perturbation on free particles to break planar symmetry cleanly
    // (disabled when draping over an organic 3D mesh BVH so settled vertices aren't kicked upward).
    let mut rng = Rng::new(cfg.seed);
    let pert_amp = if mesh_bvh.is_some() { 0.0 } else { (avg_edge * 0.012).min(3.0) };
    for i in 0..n {
        if inv_m[i] > 0.0 {
            pos[i][0] += rng.signed() * pert_amp;
            pos[i][1] += rng.signed() * pert_amp;
            pos[i][2] += rng.signed() * pert_amp * 0.5;
        }
    }

    let mut prev = pos.clone();
    let mut lambdas = vec![0.0_f64; constraints.len()];
    let mut bend_lambdas = vec![0.0_f64; bend_constraints.len()];
    let mut f_acc = vec![[0.0; 3]; n];

    let dt_frame = 0.018_f64;
    let dt = dt_frame / substeps as f64;
    let dt2 = dt * dt;
    let damp = 0.92_f64.powf(1.0 / substeps as f64);
    let max_step = (avg_edge * 0.30).max(3.5);
    let accel_g = [0.0, 0.0, -cfg.gravity];
    let has_wind = len(cfg.wind) > 1e-6;

    let mut residual_disp_mm = 0.0_f64;
    let self_sep = (cfg.thickness * 1.04).max(3.2);

    for step in 0..iters {
        let mut step_max_disp = 0.0_f64;
        let phase = step as f64 * 0.14;

        for substep in 0..substeps {
            // 1. Area-weighted aerodynamic wind & gravity forces
            f_acc.fill([0.0; 3]);
            for i in 0..n {
                if inv_m[i] > 0.0 {
                    let m_i = 1.0 / inv_m[i];
                    f_acc[i] = mul(accel_g, m_i);
                }
            }
            if has_wind {
                for t in &tris {
                    let [ia, ib, ic] = *t;
                    if inv_m[ia] == 0.0 && inv_m[ib] == 0.0 && inv_m[ic] == 0.0 {
                        continue;
                    }
                    let [pa, pb, pc] = [pos[ia], pos[ib], pos[ic]];
                    let cr = cross(sub(pb, pa), sub(pc, pa));
                    let a2 = len(cr);
                    if a2 < 1e-6 {
                        continue;
                    }
                    let area = 0.5 * a2;
                    let nrm = mul(cr, 1.0 / a2);
                    let va = mul(sub(pos[ia], prev[ia]), 1.0 / dt);
                    let vb = mul(sub(pos[ib], prev[ib]), 1.0 / dt);
                    let vc = mul(sub(pos[ic], prev[ic]), 1.0 / dt);
                    let v_tri = mul(add(va, add(vb, vc)), 1.0 / 3.0);
                    let flutter = 0.88 + 0.12 * (phase + (ia as f64) * 0.31).sin();
                    let w_eff = mul(cfg.wind, flutter);
                    // F_wind ~ tri_area * dot(v_rel, n) * n (plus mild tangential drag)
                    let proj = dot(w_eff, nrm);
                    let f_aero = mul(
                        add(mul(nrm, proj * 0.82), mul(w_eff, 0.18)),
                        area * cfg.areal_density,
                    );
                    let f_damp = mul(nrm, -dot(v_tri, nrm) * area * cfg.areal_density * 0.35);
                    let f_share = mul(add(f_aero, f_damp), 1.0 / 3.0);
                    for k in [ia, ib, ic] {
                        if inv_m[k] > 0.0 {
                            f_acc[k] = add(f_acc[k], f_share);
                        }
                    }
                }
            }

            for i in 0..n {
                if inv_m[i] == 0.0 {
                    continue;
                }
                let vel = clamp_len(mul(sub(pos[i], prev[i]), damp), max_step);
                let disp = clamp_len(add(vel, mul(f_acc[i], dt2 * inv_m[i])), max_step);
                prev[i] = pos[i];
                pos[i] = add(pos[i], disp);
            }

            // 2. XPBD distance + dihedral bending constraint solves
            lambdas.fill(0.0);
            bend_lambdas.fill(0.0);
            let gs_passes = if step < 10 && substep == 0 { 16 } else { 10 };
            for gp in 0..gs_passes {
                if (step + gp) % 2 == 0 {
                    for ci in 0..constraints.len() {
                        solve_distance_dt(&mut pos, &inv_m, &constraints[ci], &mut lambdas[ci], dt2);
                    }
                    for bi in 0..bend_constraints.len() {
                        solve_dihedral_bend(&mut pos, &inv_m, &bend_constraints[bi], &mut bend_lambdas[bi], dt2);
                    }
                } else {
                    for ci in (0..constraints.len()).rev() {
                        solve_distance_dt(&mut pos, &inv_m, &constraints[ci], &mut lambdas[ci], dt2);
                    }
                    for bi in (0..bend_constraints.len()).rev() {
                        solve_dihedral_bend(&mut pos, &inv_m, &bend_constraints[bi], &mut bend_lambdas[bi], dt2);
                    }
                }

                // 3. External colliders (capsules, boxes, floor, BVH mesh) + contact friction
                for i in 0..n {
                    if inv_m[i] == 0.0 {
                        continue;
                    }
                    let mut hit_c = false;
                    for cap in capsules {
                        if collide_capsule(&mut pos[i], cap, pad) {
                            hit_c = true;
                        }
                    }
                    for bx in boxes {
                        if collide_box(&mut pos[i], bx, pad) {
                            hit_c = true;
                        }
                    }
                    if let Some(fz) = floor_z {
                        let min_z = fz + pad;
                        if pos[i][2] < min_z {
                            pos[i][2] = min_z;
                            hit_c = true;
                        }
                    }
                    if let Some(bvh) = mesh_bvh {
                        if bvh.resolve_exterior(&mut pos[i], pad_bvh) {
                            hit_c = true;
                        }
                    }
                    if hit_c {
                        apply_friction(&mut pos[i], &mut prev[i], cfg.friction);
                    }
                }
            }

            // Push triangle edge midpoints cleanly outside BVH mesh once per substep without injecting bounce velocity
            if let Some(bvh) = mesh_bvh {
                let pad_mid = (cfg.thickness * 0.5 + 0.005).min(pad_bvh);
                for &(ea, eb) in &edges {
                    let wa = inv_m[ea];
                    let wb = inv_m[eb];
                    if wa + wb <= 1e-12 {
                        continue;
                    }
                    let mid = mul(add(pos[ea], pos[eb]), 0.5);
                    if let Some((q, push_dir, _)) = bvh.penetration_depth(mid, pad_mid) {
                        let target = add(q, mul(push_dir, pad_mid));
                        let delta = sub(target, mid);
                        let d_a = dot(sub(target, pos[ea]), push_dir).max(0.0);
                        let d_b = dot(sub(target, pos[eb]), push_dir).max(0.0);
                        let (wa_e, wb_e) = if d_a + d_b > 1e-6 {
                            (wa * d_a, wb * d_b)
                        } else {
                            (wa, wb)
                        };
                        let ws = wa_e + wb_e;
                        if ws > 1e-12 {
                            if wa_e > 0.0 {
                                let corr = mul(delta, (wa_e / ws).min(0.75));
                                pos[ea] = add(pos[ea], corr);
                                prev[ea] = add(prev[ea], corr);
                            }
                            if wb_e > 0.0 {
                                let corr = mul(delta, (wb_e / ws).min(0.75));
                                pos[eb] = add(pos[eb], corr);
                                prev[eb] = add(prev[eb], corr);
                            }
                        }
                    }
                }
            }

            // 4. Self-collision once per substep (vertex-triangle & edge-edge)
            if cfg.self_collision && (substep == substeps - 1 || step < 6) {
                resolve_mesh_self_collision(
                    &mut pos,
                    &mut prev,
                    &rest_pos,
                    &inv_m,
                    &tris,
                    &edges,
                    self_sep,
                    cfg.friction,
                );
            }
        }

        validate_finite(&pos, name)?;
        for i in 0..n {
            if inv_m[i] > 0.0 {
                step_max_disp = step_max_disp.max(len(sub(pos[i], prev[i])));
            }
        }
        residual_disp_mm = step_max_disp;
    }

    // Final collider projection + edge-midpoint + constraint relaxation + thickened-shell clearance
    for pass in 0..2 {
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
            if let Some(bvh) = mesh_bvh {
                bvh.resolve_exterior(&mut pos[i], pad_bvh);
            }
        }
        if pass == 0 {
            if let Some(bvh) = mesh_bvh {
                let pad_mid = (cfg.thickness * 0.5 + 0.005).min(pad_bvh);
                for &(ea, eb) in &edges {
                    let wa = inv_m[ea];
                    let wb = inv_m[eb];
                    if wa + wb <= 1e-12 {
                        continue;
                    }
                    let mid = mul(add(pos[ea], pos[eb]), 0.5);
                    if let Some((q, push_dir, _)) = bvh.penetration_depth(mid, pad_mid) {
                        let target = add(q, mul(push_dir, pad_mid));
                        let delta = sub(target, mid);
                        let d_a = dot(sub(target, pos[ea]), push_dir).max(0.0);
                        let d_b = dot(sub(target, pos[eb]), push_dir).max(0.0);
                        let (wa_e, wb_e) = if d_a + d_b > 1e-6 {
                            (wa * d_a, wb * d_b)
                        } else {
                            (wa, wb)
                        };
                        let ws = wa_e + wb_e;
                        if ws > 1e-12 {
                            if wa_e > 0.0 {
                                pos[ea] = add(pos[ea], mul(delta, (wa_e / ws).min(0.75)));
                            }
                            if wb_e > 0.0 {
                                pos[eb] = add(pos[eb], mul(delta, (wb_e / ws).min(0.75)));
                            }
                        }
                    }
                }
            }
            for gp in 0..3 {
                lambdas.fill(0.0);
                if gp % 2 == 0 {
                    for ci in 0..constraints.len() {
                        solve_distance_dt(&mut pos, &inv_m, &constraints[ci], &mut lambdas[ci], dt2);
                    }
                } else {
                    for ci in (0..constraints.len()).rev() {
                        solve_distance_dt(&mut pos, &inv_m, &constraints[ci], &mut lambdas[ci], dt2);
                    }
                }
            }
        }
    }
    if mesh_bvh.is_some() || floor_z.is_some() {
        // Normal-aware thickened face lift matching `drape_sheet_uv` quad normals until zero vertices penetrate
        let ht = cfg.thickness * 0.5;
        for _lpass in 0..24 {
            let mut moved = false;
            let mut v_nrm = vec![[0.0; 3]; n];
            for u in 0..nu - 1 {
                for v in 0..nv - 1 {
                    let i00 = idx(u, v);
                    let i10 = idx(u + 1, v);
                    let i11 = idx(u + 1, v + 1);
                    let i01 = idx(u, v + 1);
                    let qn = add(
                        cross(sub(pos[i10], pos[i00]), sub(pos[i01], pos[i00])),
                        cross(sub(pos[i11], pos[i10]), sub(pos[i01], pos[i10])),
                    );
                    for k in [i00, i10, i11, i01] {
                        v_nrm[k] = add(v_nrm[k], qn);
                    }
                }
            }
            for i in 0..n {
                if inv_m[i] == 0.0 {
                    continue;
                }
                let nrm = if len(v_nrm[i]) > 1e-8 { unit(v_nrm[i]) } else { [0.0, 0.0, 1.0] };
                for sign in [-1.0_f64, 1.0_f64] {
                    let face_pt = add(pos[i], mul(nrm, sign * ht));
                    if let Some(bvh) = mesh_bvh {
                        if let Some((q, push_dir, _)) = bvh.penetration_depth(face_pt, 0.06) {
                            let target = add(q, mul(push_dir, 0.06));
                            pos[i] = add(pos[i], sub(target, face_pt));
                            moved = true;
                        }
                    }
                    if let Some(fz) = floor_z {
                        let face_pt2 = add(pos[i], mul(nrm, sign * ht));
                        if face_pt2[2] < fz + 0.06 {
                            pos[i][2] += (fz + 0.06) - face_pt2[2];
                            moved = true;
                        }
                    }
                }
            }
            if !moved {
                break;
            }
        }
    }
    validate_finite(&pos, name)?;

    let mut max_strain = 0.0_f64;
    for c in &constraints {
        if c.rest > 1e-4 {
            let d = len(sub(pos[c.b], pos[c.a]));
            max_strain = max_strain.max((d - c.rest).abs() / c.rest);
        }
    }

    let mut grid_out: Vec<Vec<V3>> = Vec::with_capacity(nu);
    for u in 0..nu {
        let mut row = Vec::with_capacity(nv);
        for v in 0..nv {
            row.push(pos[idx(u, v)]);
        }
        grid_out.push(row);
    }
    enforce_capsule_clearance(&mut grid_out, &pins_sub, capsules, cfg.thickness);

    let part = drape_sheet_uv(name, material, &grid_out, Some(&rest_uv_mm), cfg.thickness)?;
    let pinned_pts: Vec<V3> = pins_sub.iter().filter(|&&(u, v)| u < nu && v < nv).map(|&(u, v)| grid_out[u][v]).collect();
    let max_penetration_mm = validate_shell_penetrations(
        &part,
        &pinned_pts,
        capsules,
        boxes,
        floor_z,
        mesh_bvh,
        cfg.thickness,
    );

    let (edge_frames, attachment_frames) = compute_edge_frames(&grid_out);
    let c_ref = lerp(
        lerp(edge_frames.corners[0], edge_frames.corners[1], 0.5),
        lerp(edge_frames.corners[3], edge_frames.corners[2], 0.5),
        0.5,
    );
    let c_solved = grid_out[nu / 2][nv / 2];
    let center_sag_mm = (c_ref[2] - c_solved[2]).max(0.0);

    let converged = max_strain <= cfg.max_allowed_strain && max_penetration_mm <= cfg.max_allowed_penetration_mm;
    if !converged {
        return Err(format!(
            "sim_cloth_sheet {name}: solver failed convergence/clearance gate (max_strain={max_strain:.3} [limit {:.2}], max_penetration_mm={max_penetration_mm:.2} [limit {:.2}])",
            cfg.max_allowed_strain, cfg.max_allowed_penetration_mm
        ));
    }

    Ok(ClothSolveResult {
        part,
        grid: grid_out,
        rest_uv_mm,
        attachment_frames,
        edge_frames,
        max_strain,
        residual_disp_mm,
        max_penetration_mm,
        center_sag_mm,
        converged,
    })
}

/// Deterministic XPBD cloth sheet simulation on a `nu x nv` grid (backward-compatible entrypoint).
/// Forces are in mm/s² (e.g. `gravity = 9810.0`, `wind = [400.0, 150.0, 0.0]`).
/// Returns a closed watertight 2-manifold thickened shell via `crate::organic::drape_sheet_uv`.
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
    let cfg = ClothSolveConfig {
        slack,
        bend_stiff: bend_stiff.clamp(0.05, 0.85),
        gravity,
        wind,
        iters,
        thickness,
        seed,
        ..Default::default()
    };
    sim_cloth_sheet_ex(name, material, grid_init, pins, capsules, boxes, floor_z, None, &cfg).map(|r| r.part)
}

/// Auto-select the longitudinal horizontal ridgepole collider among `capsules` when `ridge_collider_idx` is `None`.
/// Explicitly excludes tall vertical upright poles so the tent roof never floats above the ridgepole.
fn select_ridge_capsule(
    capsules: &[ClothCapsule],
    ridge_dir: V3,
    ridge_collider_idx: Option<usize>,
) -> Result<Option<usize>, String> {
    if let Some(idx) = ridge_collider_idx {
        if idx >= capsules.len() {
            return Err(format!(
                "sim_cloth_canopy: ridge_collider_idx {idx} out of bounds ({} capsules)",
                capsules.len()
            ));
        }
        return Ok(Some(idx));
    }
    let rd = unit(ridge_dir);
    let mut best: Option<(usize, f64)> = None;
    for (i, c) in capsules.iter().enumerate() {
        let ab = sub(c.b, c.a);
        let l = len(ab);
        if l < 1e-4 {
            continue;
        }
        let dir = mul(ab, 1.0 / l);
        let horiz = dir[2].abs() < 0.45;
        let aligned = dot(dir, rd).abs() > 0.70;
        if horiz && aligned {
            let top = c.a[2].max(c.b[2]) + c.r;
            if best.is_none_or(|b| top > b.1) {
                best = Some((i, top));
            }
        }
    }
    Ok(best.map(|b| b.0))
}

/// Resample a 3D edge curve to `n` evenly indexed points (helper for stitching gables/flaps to solved roof edges).
pub fn stitch_edge_to_curve(edge_pts: &[V3], target_n: usize) -> Vec<V3> {
    if edge_pts.is_empty() || target_n == 0 {
        return vec![];
    }
    if target_n == 1 || edge_pts.len() == 1 {
        return vec![edge_pts[0]; target_n];
    }
    let m = edge_pts.len();
    let mut out = Vec::with_capacity(target_n);
    for k in 0..target_n {
        let u = (k as f64 / (target_n - 1) as f64) * (m - 1) as f64;
        let i0 = (u.floor() as usize).min(m - 2);
        let f = u - i0 as f64;
        out.push(lerp(edge_pts[i0], edge_pts[i0 + 1], f));
    }
    out
}

fn build_canopy_grid_and_pins(
    name: &str,
    corners: [V3; 4],
    nu_in: usize,
    nv_in: usize,
    pin_mode: &str,
    capsules: &[ClothCapsule],
    ridge_collider_idx: Option<usize>,
    thickness: f64,
) -> Result<(Vec<Vec<V3>>, Vec<(usize, usize)>, f64, Option<f64>), String> {
    let [c00, c10, c11, c01] = corners;
    let nv = nv_in.clamp(3, 32);
    let mut nu = nu_in.clamp(3, 32);
    let mut grid: Vec<Vec<V3>> = Vec::new();
    let mut pins: Vec<(usize, usize)> = Vec::new();
    let bend_stiff;
    let mut ridge_z_opt = None;

    if pin_mode == "ridge_drape" {
        if nu % 2 == 0 {
            nu += 1;
        }
        nu = nu.clamp(5, 31);
        let mid_u = nu / 2;
        let mid_v = nv / 2;
        let ground_z = (c00[2] + c10[2] + c11[2] + c01[2]) * 0.25;
        let width_avg = (len(sub(c10, c00)) + len(sub(c11, c01))) * 0.5;
        let ridge_dir = sub(lerp(c01, c11, 0.5), lerp(c00, c10, 0.5));
        let ridge_idx = select_ridge_capsule(capsules, ridge_dir, ridge_collider_idx)?;
        let ridge_z = if let Some(ri) = ridge_idx {
            let cap = capsules[ri];
            cap.a[2].max(cap.b[2]) + cap.r + thickness * 0.5 + 0.85
        } else {
            ground_z + width_avg * 0.65
        };
        ridge_z_opt = Some(ridge_z);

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

        // Pin ridge lashing ties along the ridgepole (prevents lateral wind slip off the round pole while leaving spans free to seat)
        if ridge_idx.is_some() {
            for v in [0usize, nv / 4, mid_v, (3 * (nv - 1)) / 4, nv - 1] {
                if !pins.contains(&(mid_u, v)) {
                    pins.push((mid_u, v));
                }
            }
        } else {
            for v in 0..nv {
                pins.push((mid_u, v));
            }
        }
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
                bend_stiff = 0.28;
            }
            "corners_and_mid" => {
                pins.extend_from_slice(&[
                    (0, 0), (nu - 1, 0), (nu - 1, nv - 1), (0, nv - 1),
                    (nu / 2, 0), (nu / 2, nv - 1), (0, nv / 2), (nu - 1, nv / 2),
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
    Ok((grid, pins, bend_stiff, ridge_z_opt))
}

/// Upgraded canopy/tent XPBD solver with explicit ridge collider ID, bounded sag inverse-solve,
/// and structured `ClothSolveResult` containing solved edge/attachment frames.
pub fn sim_cloth_canopy_ex(
    name: &str,
    material: Material,
    cfg: &CanopyConfig,
    capsules: &[ClothCapsule],
    boxes: &[ClothBox],
    floor_z: Option<f64>,
) -> Result<ClothSolveResult, String> {
    let (grid, pins, bend_stiff, ridge_z_opt) = build_canopy_grid_and_pins(
        name,
        cfg.corners,
        cfg.nu,
        cfg.nv,
        &cfg.pin_mode,
        capsules,
        cfg.ridge_collider_idx,
        cfg.thickness,
    )?;

    let run_with_slack = |s: f64, perim_s: f64| -> Result<ClothSolveResult, String> {
        let sc = ClothSolveConfig {
            slack: s,
            bend_stiff,
            wind: cfg.wind,
            iters: cfg.iters,
            thickness: cfg.thickness,
            seed: cfg.seed,
            adaptive_subdivide: cfg.adaptive_subdivide,
            perimeter_scale: perim_s,
            ..Default::default()
        };
        let mut res = sim_cloth_sheet_ex(name, material, &grid, &pins, capsules, boxes, floor_z, None, &sc)?;
        if let Some(rz) = ridge_z_opt {
            // For ridge_drape, measure center sag on the mid-slope rather than ridge-to-corner center
            let ng = res.grid.len();
            let mv = res.grid[0].len() / 2;
            let q_u = ng / 4;
            let ref_z = 0.5 * (rz + 0.5 * (cfg.corners[0][2] + cfg.corners[3][2]));
            res.center_sag_mm = (ref_z - res.grid[q_u][mv][2]).max(0.0);
        }
        Ok(res)
    };

    if let Some(target_sag) = cfg.target_sag_mm {
        if target_sag < 5.0 {
            return Err(format!("sim_cloth_canopy_ex {name}: target_sag_mm ({target_sag}) must be >= 5 mm"));
        }
        let tol = (target_sag * 0.10).max(2.0);
        let tight_tol = (target_sag * 0.04).max(1.5);
        let perim_for = |s: f64| (0.965 + 0.30 * (s - 0.965)).clamp(0.960, 1.005);
        let mut s_lo = 0.962_f64;
        let mut s_hi = 1.120_f64;
        let mut res_lo = run_with_slack(s_lo, perim_for(s_lo))?;
        let mut res_hi = run_with_slack(s_hi, perim_for(s_hi))?;

        if target_sag < res_lo.center_sag_mm - tol || target_sag > res_hi.center_sag_mm + tol {
            return Err(format!(
                "sim_cloth_canopy_ex {name}: requested target_sag_mm={target_sag:.1} mm is infeasible (achievable range [{:.1}, {:.1}] mm)",
                res_lo.center_sag_mm, res_hi.center_sag_mm
            ));
        }
        if (res_lo.center_sag_mm - target_sag).abs() <= tight_tol {
            return Ok(res_lo);
        }
        if (res_hi.center_sag_mm - target_sag).abs() <= tight_tol {
            return Ok(res_hi);
        }

        let mut best = if (res_lo.center_sag_mm - target_sag).abs() < (res_hi.center_sag_mm - target_sag).abs() {
            res_lo.clone()
        } else {
            res_hi.clone()
        };

        for _ in 0..10 {
            let denom = res_hi.center_sag_mm - res_lo.center_sag_mm;
            let frac = if denom.abs() > 1e-3 {
                ((target_sag - res_lo.center_sag_mm) / denom).clamp(0.15, 0.85)
            } else {
                0.5
            };
            let s_mid = s_lo + (s_hi - s_lo) * frac;
            let res_mid = run_with_slack(s_mid, perim_for(s_mid))?;
            if (res_mid.center_sag_mm - target_sag).abs() < (best.center_sag_mm - target_sag).abs() {
                best = res_mid.clone();
            }
            if (res_mid.center_sag_mm - target_sag).abs() <= tight_tol {
                return Ok(res_mid);
            }
            if res_mid.center_sag_mm < target_sag {
                s_lo = s_mid;
                res_lo = res_mid;
            } else {
                s_hi = s_mid;
                res_hi = res_mid;
            }
        }
        if (best.center_sag_mm - target_sag).abs() > tol {
            return Err(format!(
                "sim_cloth_canopy_ex {name}: bounded inverse-solve did not converge within ±10% (target={target_sag:.1} mm, achieved={:.1} mm)",
                best.center_sag_mm
            ));
        }
        Ok(best)
    } else {
        run_with_slack(cfg.slack, 1.0)
    }
}

/// High-level XPBD cloth canopy/tent generator (backward-compatible entrypoint).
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
    let cfg = CanopyConfig {
        corners,
        nu,
        nv,
        pin_mode: pin_mode.to_string(),
        ridge_collider_idx: None,
        target_sag_mm: None,
        slack,
        wind,
        iters,
        thickness,
        seed,
        adaptive_subdivide: true,
    };
    sim_cloth_canopy_ex(name, material, &cfg, capsules, boxes, floor_z).map(|r| r.part)
}

/// Coupled multi-panel XPBD solver: simulates multiple cloth panels simultaneously with paired seam
/// constraints (`ClothSeamLink`), cross-panel & self-collision, and pole/box/floor colliders.
pub fn sim_cloth_panels_coupled(
    panels: &[ClothPanelSpec],
    seams: &[ClothSeamLink],
    capsules: &[ClothCapsule],
    boxes: &[ClothBox],
    floor_z: Option<f64>,
    gravity: f64,
    iters: usize,
) -> Result<Vec<ClothSolveResult>, String> {
    if panels.is_empty() {
        return Err("sim_cloth_panels_coupled: need at least 1 panel".into());
    }
    let mut offsets = Vec::with_capacity(panels.len());
    let mut dims = Vec::with_capacity(panels.len());
    let mut rest_uvs = Vec::with_capacity(panels.len());
    let mut pos: Vec<V3> = Vec::new();
    let mut is_pin: Vec<bool> = Vec::new();
    let mut total_tris_est = 0usize;

    for spec in panels {
        let nu = spec.grid_init.len();
        if nu < 2 {
            return Err(format!("sim_cloth_panels_coupled {}: nu < 2", spec.name));
        }
        let nv = spec.grid_init[0].len();
        if nv < 2 || spec.grid_init.iter().any(|r| r.len() != nv) {
            return Err(format!("sim_cloth_panels_coupled {}: non-uniform grid", spec.name));
        }
        if spec.thickness < 2.0 {
            return Err(format!("sim_cloth_panels_coupled {}: thickness < 2 mm", spec.name));
        }
        let off = pos.len();
        offsets.push(off);
        dims.push((nu, nv));
        rest_uvs.push(compute_rest_uv_grid(&spec.grid_init));
        for row in &spec.grid_init {
            pos.extend_from_slice(row);
        }
        let mut pflags = vec![false; nu * nv];
        for &(u, v) in &spec.pins {
            if u < nu && v < nv {
                pflags[u * nv + v] = true;
            }
        }
        is_pin.extend(pflags);
        total_tris_est += (nu - 1) * (nv - 1) * 2;
    }

    let n = pos.len();
    validate_finite(&pos, "sim_cloth_panels_coupled")?;
    let rest_pos = pos.clone();
    let areal_density = 4.5e-7_f64;

    let mut tris: Vec<[usize; 3]> = Vec::with_capacity(total_tris_est);
    let mut area_v = vec![0.0_f64; n];
    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(n * 3);
    let mut avg_edge_sum = 0.0;
    let mut edge_cnt = 0usize;

    for (pi, &(nu, nv)) in dims.iter().enumerate() {
        let off = offsets[pi];
        let pid = |u: usize, v: usize| off + u * nv + v;
        for u in 0..nu - 1 {
            for v in 0..nv - 1 {
                let (i00, i10, i11, i01) = (pid(u, v), pid(u + 1, v), pid(u + 1, v + 1), pid(u, v + 1));
                tris.push([i00, i10, i11]);
                tris.push([i00, i11, i01]);
                let a1 = tri_area(pos[i00], pos[i10], pos[i11]);
                let a2 = tri_area(pos[i00], pos[i11], pos[i01]);
                for k in [i00, i10, i11] { area_v[k] += a1 / 3.0; }
                for k in [i00, i11, i01] { area_v[k] += a2 / 3.0; }
            }
        }
        for u in 0..nu {
            for v in 0..nv {
                if u + 1 < nu {
                    avg_edge_sum += len(sub(pos[pid(u + 1, v)], pos[pid(u, v)]));
                    edge_cnt += 1;
                    edges.push((pid(u, v), pid(u + 1, v)));
                }
                if v + 1 < nv {
                    avg_edge_sum += len(sub(pos[pid(u, v + 1)], pos[pid(u, v)]));
                    edge_cnt += 1;
                    edges.push((pid(u, v), pid(u, v + 1)));
                }
            }
        }
    }

    let avg_edge = if edge_cnt > 0 { (avg_edge_sum / edge_cnt as f64).max(2.0) } else { 50.0 };
    let mean_area = (area_v.iter().sum::<f64>() / n as f64).max(1.0);
    let ref_mass = (mean_area * areal_density).max(1e-7);
    let mut inv_m = vec![0.0_f64; n];
    for i in 0..n {
        if !is_pin[i] {
            inv_m[i] = 1.0 / (area_v[i].max(mean_area * 0.15) * areal_density).max(1e-8);
        }
    }

    let mut constraints: Vec<DistConstraint> = Vec::with_capacity(n * 4 + seams.len());
    let mut bend_constraints: Vec<BendConstraint> = Vec::with_capacity(n * 2);
    let mut vert_panel = vec![0usize; n];
    for (pi, spec) in panels.iter().enumerate() {
        let (nu, nv) = dims[pi];
        let off = offsets[pi];
        let pid = |u: usize, v: usize| off + u * nv + v;
        for u in 0..nu {
            for v in 0..nv {
                vert_panel[pid(u, v)] = pi;
            }
        }
        let aw = stiff_to_phys_alpha(0.9992, ref_mass);
        let ash = stiff_to_phys_alpha(0.96, ref_mass);
        let sl = spec.slack.clamp(0.96, 1.25);
        for u in 0..nu {
            for v in 0..nv {
                if u + 1 < nu {
                    let a = pid(u, v);
                    let b = pid(u + 1, v);
                    if inv_m[a] > 0.0 || inv_m[b] > 0.0 {
                        let d = len(sub(pos[b], pos[a]));
                        if d > 1e-4 { constraints.push(DistConstraint { a, b, rest: d * sl, alpha: aw }); }
                    }
                }
                if v + 1 < nv {
                    let a = pid(u, v);
                    let b = pid(u, v + 1);
                    if inv_m[a] > 0.0 || inv_m[b] > 0.0 {
                        let d = len(sub(pos[b], pos[a]));
                        if d > 1e-4 { constraints.push(DistConstraint { a, b, rest: d * sl, alpha: aw }); }
                    }
                }
                if u + 1 < nu && v + 1 < nv {
                    let (a, b, c, d_i) = (pid(u, v), pid(u + 1, v + 1), pid(u + 1, v), pid(u, v + 1));
                    if inv_m[a] > 0.0 || inv_m[b] > 0.0 {
                        let d = len(sub(pos[b], pos[a]));
                        if d > 1e-4 { constraints.push(DistConstraint { a, b, rest: d * sl, alpha: ash }); }
                    }
                    if inv_m[c] > 0.0 || inv_m[d_i] > 0.0 {
                        let d = len(sub(pos[d_i], pos[c]));
                        if d > 1e-4 { constraints.push(DistConstraint { a: c, b: d_i, rest: d * sl, alpha: ash }); }
                    }
                }
            }
        }
        let ab = 1.0 / (spec.bend_stiff.clamp(0.02, 0.95) * areal_density * 1.2e7).max(1e-6);
        let mut pb = build_grid_bend_constraints(nu, nv, &pos[off..off + nu * nv], &inv_m[off..off + nu * nv], ab, false);
        for bc in &mut pb {
            bc.p0 += off;
            bc.p1 += off;
            bc.p2 += off;
            bc.p3 += off;
        }
        bend_constraints.extend(pb);
    }

    // Paired seam constraints between panels
    let mut stitch_pairs: Vec<(usize, usize)> = Vec::new();
    for link in seams {
        if link.panel_a >= panels.len() || link.panel_b >= panels.len() {
            return Err("sim_cloth_panels_coupled: seam link panel index out of range".into());
        }
        let (nua, nva) = dims[link.panel_a];
        let (nub, nvb) = dims[link.panel_b];
        if link.uv_a.0 >= nua || link.uv_a.1 >= nva || link.uv_b.0 >= nub || link.uv_b.1 >= nvb {
            return Err("sim_cloth_panels_coupled: seam link uv index out of range".into());
        }
        let va = offsets[link.panel_a] + link.uv_a.0 * nva + link.uv_a.1;
        let vb = offsets[link.panel_b] + link.uv_b.0 * nvb + link.uv_b.1;
        let seam_alpha = if link.rest_offset_mm <= 1e-3 && link.stiffness >= 0.98 {
            stitch_pairs.push((va, vb));
            0.0
        } else {
            stiff_to_phys_alpha(link.stiffness.clamp(0.5, 0.9995), ref_mass)
        };
        constraints.push(DistConstraint {
            a: va,
            b: vb,
            rest: link.rest_offset_mm.max(0.0),
            alpha: seam_alpha,
        });
    }

    let mut prev = pos.clone();
    let mut lambdas = vec![0.0_f64; constraints.len()];
    let mut bend_lambdas = vec![0.0_f64; bend_constraints.len()];
    let mut f_acc = vec![[0.0; 3]; n];
    let iters = iters.clamp(20, 400);
    let substeps = 2usize;
    let dt = 0.018 / substeps as f64;
    let dt2 = dt * dt;
    let damp = 0.92_f64.powf(1.0 / substeps as f64);
    let max_step = (avg_edge * 0.30).max(3.5);
    let max_t = panels.iter().map(|p| p.thickness).fold(3.0, f64::max);
    let self_sep = (max_t * 1.04).max(3.2);

    let mut residual = 0.0_f64;
    for step in 0..iters {
        let mut step_max_disp = 0.0_f64;
        for substep in 0..substeps {
            f_acc.fill([0.0; 3]);
            for i in 0..n {
                if inv_m[i] > 0.0 {
                    let m_i = 1.0 / inv_m[i];
                    let w_acc = panels[vert_panel[i]].wind;
                    f_acc[i] = mul(add([0.0, 0.0, -gravity], w_acc), m_i);
                }
            }
            for i in 0..n {
                if inv_m[i] == 0.0 { continue; }
                let vel = clamp_len(mul(sub(pos[i], prev[i]), damp), max_step);
                let disp = clamp_len(add(vel, mul(f_acc[i], dt2 * inv_m[i])), max_step);
                prev[i] = pos[i];
                pos[i] = add(pos[i], disp);
            }
            lambdas.fill(0.0);
            bend_lambdas.fill(0.0);
            for gp in 0..8 {
                if (step + gp) % 2 == 0 {
                    for ci in 0..constraints.len() {
                        solve_distance_dt(&mut pos, &inv_m, &constraints[ci], &mut lambdas[ci], dt2);
                    }
                    for bi in 0..bend_constraints.len() {
                        solve_dihedral_bend(&mut pos, &inv_m, &bend_constraints[bi], &mut bend_lambdas[bi], dt2);
                    }
                } else {
                    for ci in (0..constraints.len()).rev() {
                        solve_distance_dt(&mut pos, &inv_m, &constraints[ci], &mut lambdas[ci], dt2);
                    }
                    for bi in (0..bend_constraints.len()).rev() {
                        solve_dihedral_bend(&mut pos, &inv_m, &bend_constraints[bi], &mut bend_lambdas[bi], dt2);
                    }
                }
                for i in 0..n {
                    if inv_m[i] == 0.0 { continue; }
                    let pad = panels[vert_panel[i]].thickness * 0.56;
                    let mut hit_c = false;
                    for cap in capsules {
                        if collide_capsule(&mut pos[i], cap, pad) { hit_c = true; }
                    }
                    for bx in boxes {
                        if collide_box(&mut pos[i], bx, pad) { hit_c = true; }
                    }
                    if let Some(fz) = floor_z {
                        if pos[i][2] < fz + pad {
                            pos[i][2] = fz + pad;
                            hit_c = true;
                        }
                    }
                    if hit_c { apply_friction(&mut pos[i], &mut prev[i], 0.38); }
                }
            }
            if substep == substeps - 1 {
                resolve_mesh_self_collision(&mut pos, &mut prev, &rest_pos, &inv_m, &tris, &edges, self_sep, 0.38);
            }
        }
        validate_finite(&pos, "sim_cloth_panels_coupled")?;
        for i in 0..n {
            if inv_m[i] > 0.0 { step_max_disp = step_max_disp.max(len(sub(pos[i], prev[i]))); }
        }
        residual = step_max_disp;
    }

    // Final exact seam lock for stitched zero-gap pairs
    for _ in 0..3 {
        for &(va, vb) in &stitch_pairs {
            let wa = inv_m[va];
            let wb = inv_m[vb];
            let ws = wa + wb;
            if ws <= 1e-12 {
                continue;
            }
            let mid = lerp(pos[va], pos[vb], wa / ws);
            if wa > 0.0 { pos[va] = mid; }
            if wb > 0.0 { pos[vb] = mid; }
        }
        for i in 0..n {
            if inv_m[i] == 0.0 { continue; }
            let pad = panels[vert_panel[i]].thickness * 0.56;
            for cap in capsules { collide_capsule(&mut pos[i], cap, pad); }
            for bx in boxes { collide_box(&mut pos[i], bx, pad); }
            if let Some(fz) = floor_z {
                if pos[i][2] < fz + pad { pos[i][2] = fz + pad; }
            }
        }
    }

    let mut grids_out: Vec<Vec<Vec<V3>>> = Vec::with_capacity(panels.len());
    for (pi, spec) in panels.iter().enumerate() {
        let (nu, nv) = dims[pi];
        let off = offsets[pi];
        let mut grid_out = Vec::with_capacity(nu);
        for u in 0..nu {
            let mut row = Vec::with_capacity(nv);
            for v in 0..nv {
                row.push(pos[off + u * nv + v]);
            }
            grid_out.push(row);
        }
        enforce_capsule_clearance(&mut grid_out, &spec.pins, capsules, spec.thickness);
        grids_out.push(grid_out);
    }
    for link in seams {
        if link.rest_offset_mm <= 1e-3 && link.stiffness >= 0.98 {
            let va = grids_out[link.panel_a][link.uv_a.0][link.uv_a.1];
            let vb = grids_out[link.panel_b][link.uv_b.0][link.uv_b.1];
            if len(sub(va, vb)) > 1e-4 {
                let higher = if va[2] >= vb[2] { va } else { vb };
                grids_out[link.panel_a][link.uv_a.0][link.uv_a.1] = higher;
                grids_out[link.panel_b][link.uv_b.0][link.uv_b.1] = higher;
            }
        }
    }

    let mut results = Vec::with_capacity(panels.len());
    for (pi, spec) in panels.iter().enumerate() {
        let (nu, nv) = dims[pi];
        let off = offsets[pi];
        let grid_out = grids_out[pi].clone();
        let part = drape_sheet_uv(&spec.name, spec.material, &grid_out, Some(&rest_uvs[pi]), spec.thickness)?;
        let pinned_pts: Vec<V3> = spec.pins.iter().filter(|&&(u, v)| u < nu && v < nv).map(|&(u, v)| grid_out[u][v]).collect();
        let max_pen = validate_shell_penetrations(&part, &pinned_pts, capsules, boxes, floor_z, None, spec.thickness);
        let (edge_frames, attachment_frames) = compute_edge_frames(&grid_out);
        let c_ref = lerp(
            lerp(edge_frames.corners[0], edge_frames.corners[1], 0.5),
            lerp(edge_frames.corners[3], edge_frames.corners[2], 0.5),
            0.5,
        );
        let center_sag_mm = (c_ref[2] - grid_out[nu / 2][nv / 2][2]).max(0.0);
        let mut p_strain = 0.0_f64;
        for u in 0..nu {
            for v in 0..nv {
                if u + 1 < nu {
                    let r = len(sub(rest_pos[off + (u + 1) * nv + v], rest_pos[off + u * nv + v])) * spec.slack;
                    if r > 1e-4 {
                        let d = len(sub(grid_out[u + 1][v], grid_out[u][v]));
                        p_strain = p_strain.max((d - r).abs() / r);
                    }
                }
            }
        }
        if max_pen > 2.0 {
            return Err(format!("sim_cloth_panels_coupled {}: shell penetration {max_pen:.2} mm > 2.0 mm", spec.name));
        }
        results.push(ClothSolveResult {
            part,
            grid: grid_out,
            rest_uv_mm: rest_uvs[pi].clone(),
            attachment_frames,
            edge_frames,
            max_strain: p_strain,
            residual_disp_mm: residual,
            max_penetration_mm: max_pen,
            center_sag_mm,
            converged: p_strain < 0.25 && max_pen <= 2.0,
        });
    }
    Ok(results)
}

#[inline]
fn soft_pow(x: f64, p: f64) -> f64 {
    x.signum() * x.abs().powf(p)
}

struct BagSimState {
    name: String,
    material: Material,
    pos: Vec<V3>,
    prev: Vec<V3>,
    inv_m: Vec<f64>,
    tris: Vec<[u32; 3]>,
    uvs: Vec<[[f64; 2]; 3]>,
    constraints: Vec<DistConstraint>,
    lambdas: Vec<f64>,
    press_w: Vec<f64>,
    neck_ring_ids: Vec<usize>,
    config: BagConfig,
    course: usize,
    bvh_cache: Option<ClothMeshBvh>,
}

impl BagSimState {
    fn build_lying(name: &str, material: Material, cfg: &BagConfig, course: usize, center_xy: [f64; 2], yaw_deg: f64, base_z: f64) -> Self {
        let nu_p = cfg.nu.clamp(8, 28);
        let nv_p = cfg.nv.clamp(8, 32);
        let mut rng = Rng::new(cfg.seed.wrapping_add(313));
        let hl = cfg.length * 0.5;
        let hw = cfg.width * 0.5;
        let fill = cfg.fill_fraction.clamp(0.45, 1.0);
        let comp = cfg.compression_history.clamp(0.0, 0.6);
        let hh = cfg.height * 0.5 * (0.68 + 0.32 * fill) * (1.0 - 0.18 * comp);
        let flange_half = (cfg.height * 0.018).clamp(2.0, 3.2);

        let p_a = rng.signed() * TAU;
        let p_b = rng.signed() * TAU;
        let yaw_tw = rng.signed() * 0.022;
        let bulge_bias = rng.signed() * 0.05;

        let panel_n = nu_p * nv_p;
        let n = panel_n * 2;
        let top_id = |i: usize, j: usize| i * nv_p + j;
        let bot_id = |i: usize, j: usize| panel_n + i * nv_p + j;

        let mut pos = vec![[0.0; 3]; n];
        let mut inv_m = vec![1.0_f64; n];
        let mut press_w = vec![0.0_f64; n];

        let (sy, cy) = yaw_deg.to_radians().sin_cos();
        let to_world = |lx: f64, ly: f64, lz: f64| -> V3 {
            [
                center_xy[0] + lx * cy - ly * sy,
                center_xy[1] + lx * sy + ly * cy,
                base_z + lz,
            ]
        };

        // Concentrate outer ring right inside the narrow (<= 6-8 mm) sewn perimeter seam
        // so the stuffed belly swells smoothly from a crisp stitched lip instead of a wide ravioli skirt.
        let seam_u = 1.0 - (7.5 / hl).clamp(0.025, 0.065);
        let seam_v = 1.0 - (7.0 / hw).clamp(0.030, 0.075);
        let u_param = |i: usize| -> f64 {
            if i == 0 {
                -1.0
            } else if i == nu_p - 1 {
                1.0
            } else {
                -seam_u + (2.0 * seam_u) * ((i - 1) as f64 / (nu_p - 3) as f64)
            }
        };
        let v_param = |j: usize| -> f64 {
            if j == 0 {
                -1.0
            } else if j == nv_p - 1 {
                1.0
            } else {
                -seam_v + (2.0 * seam_v) * ((j - 1) as f64 / (nv_p - 3) as f64)
            }
        };

        let seam_z = hh * 0.72;
        for i in 0..nu_p {
            let u = u_param(i);
            let au = u.abs();
            let env_u = (1.0 - au.powf(2.8)).max(0.0).powf(0.42);
            let mid_swell = 1.0 + bulge_bias * (u * PI).cos();
            let yc = yaw_tw * cfg.length * u;

            for j in 0..nv_p {
                let v = v_param(j);
                let av = v.abs();
                let corner_t = au.powi(4) * av.powi(4);
                let ear_flare_x = 1.0 + 0.038 * corner_t;
                let ear_flare_y = 1.0 - 0.045 * au.powi(4) * (1.0 - av.powi(2)) + 0.045 * corner_t;
                let env_v = (1.0 - av.powf(2.8)).max(0.0).powf(0.42);

                // Low-frequency interior fullness only (zero high-frequency sawtooth on perimeter seam)
                let pleat = 0.018 * hh * (au * au) * (2.0 * v + p_b).cos() * env_u * env_v;
                let fullness = 1.0
                    + 0.024 * (u * PI * 0.5).cos() * (v * PI * 0.5).cos()
                    + 0.014 * (2.0 * u + p_a).sin() * env_u * env_v;

                let lx = u * hl * ear_flare_x;
                let ly = yc + v * hw * ear_flare_y * mid_swell * fullness;
                let dome_t = (hh - flange_half).max(1.0) * env_u * env_v;
                let dome_b = (hh * 0.72 - flange_half).max(1.0) * env_u * env_v;

                let zt = (seam_z + flange_half + dome_t + pleat).max(flange_half * 2.0);
                let zb = (seam_z - flange_half - dome_b + pleat * 0.35).max(0.0);

                let ti = top_id(i, j);
                let bi = bot_id(i, j);
                pos[ti] = to_world(lx, ly, zt);
                pos[bi] = to_world(lx, ly, zb);

                let is_perim = i == 0 || i == nu_p - 1 || j == 0 || j == nv_p - 1;
                let w_p = if is_perim { 0.12 } else { (env_u * env_v).max(0.25) };
                press_w[ti] = w_p;
                press_w[bi] = w_p * 0.85;
                inv_m[ti] = if is_perim { 0.30 } else { 1.0 };
                inv_m[bi] = if is_perim { 0.30 } else { 0.85 };
            }
        }

        // Build paired top/bottom panel triangles + perimeter flange wall with non-overlapping rest-space UVs
        let mut tris = Vec::with_capacity((nu_p - 1) * (nv_p - 1) * 4 + (nu_p + nv_p - 2) * 4);
        let mut uvs = Vec::with_capacity(tris.capacity());
        let u_mm = |i: usize| 0.5 * (u_param(i) + 1.0) * cfg.length;
        let v_mm = |j: usize| 0.5 * (v_param(j) + 1.0) * cfg.width;
        let bot_v_off = cfg.width + 32.0;

        let mut push_tri = |a: u32, b: u32, c: u32, uva: [f64; 2], uvb: [f64; 2], uvc: [f64; 2]| {
            tris.push([a, b, c]);
            uvs.push([
                [uva[0] / UV_TILE_MM, uva[1] / UV_TILE_MM],
                [uvb[0] / UV_TILE_MM, uvb[1] / UV_TILE_MM],
                [uvc[0] / UV_TILE_MM, uvc[1] / UV_TILE_MM],
            ]);
        };

        for i in 0..nu_p - 1 {
            for j in 0..nv_p - 1 {
                let (t00, t10, t11, t01) = (top_id(i, j) as u32, top_id(i + 1, j) as u32, top_id(i + 1, j + 1) as u32, top_id(i, j + 1) as u32);
                let (u0, u1) = (u_mm(i), u_mm(i + 1));
                let (v0, v1) = (v_mm(j), v_mm(j + 1));
                push_tri(t00, t10, t11, [u0, v0], [u1, v0], [u1, v1]);
                push_tri(t00, t11, t01, [u0, v0], [u1, v1], [u0, v1]);

                let (b00, b10, b11, b01) = (bot_id(i, j) as u32, bot_id(i + 1, j) as u32, bot_id(i + 1, j + 1) as u32, bot_id(i, j + 1) as u32);
                let (bv0, bv1) = (bot_v_off + v0, bot_v_off + v1);
                push_tri(b00, b11, b10, [u0, bv0], [u1, bv1], [u1, bv0]);
                push_tri(b00, b01, b11, [u0, bv0], [u0, bv1], [u1, bv1]);
            }
        }

        // Perimeter seam loop (CCW around XY)
        let mut perim: Vec<(usize, usize)> = Vec::with_capacity(2 * (nu_p + nv_p - 2));
        for i in 0..nu_p - 1 { perim.push((i, 0)); }
        for j in 0..nv_p - 1 { perim.push((nu_p - 1, j)); }
        for i in (1..nu_p).rev() { perim.push((i, nv_p - 1)); }
        for j in (1..nv_p).rev() { perim.push((0, j)); }
        let seam_v0 = bot_v_off + cfg.width + 32.0;
        let seam_v1 = seam_v0 + 2.0 * flange_half;
        let mut s_acc = 0.0_f64;
        for k in 0..perim.len() {
            let (ia, ja) = perim[k];
            let (ib, jb) = perim[(k + 1) % perim.len()];
            let ta = top_id(ia, ja) as u32;
            let tb = top_id(ib, jb) as u32;
            let ba = bot_id(ia, ja) as u32;
            let bb = bot_id(ib, jb) as u32;
            let ds = len(sub(pos[tb as usize], pos[ta as usize])).max(1.0);
            push_tri(ta, ba, bb, [s_acc, seam_v1], [s_acc, seam_v0], [s_acc + ds, seam_v0]);
            push_tri(ta, bb, tb, [s_acc, seam_v1], [s_acc + ds, seam_v0], [s_acc + ds, seam_v1]);
            s_acc += ds;
        }

        // Constraints: panel warp/weft/shear + pinched seam thickness links
        let seam_alpha = stiff_to_phys_alpha(cfg.seam_stiffness.clamp(0.5, 0.995), 0.05);
        let cloth_alpha = stiff_to_phys_alpha(0.92, 0.05);
        let shear_alpha = stiff_to_phys_alpha(0.74, 0.05);
        let mut constraints = Vec::with_capacity(n * 4);
        let mut add_c = |a: usize, b: usize, alpha: f64| {
            let d = len(sub(pos[b], pos[a]));
            if d > 1e-3 {
                constraints.push(DistConstraint { a, b, rest: d, alpha });
            }
        };
        for i in 0..nu_p {
            for j in 0..nv_p {
                let is_seam = i == 0 || i == nu_p - 1 || j == 0 || j == nv_p - 1;
                let al = if is_seam { seam_alpha } else { cloth_alpha };
                if i + 1 < nu_p {
                    add_c(top_id(i, j), top_id(i + 1, j), al);
                    add_c(bot_id(i, j), bot_id(i + 1, j), al);
                }
                if j + 1 < nv_p {
                    add_c(top_id(i, j), top_id(i, j + 1), al);
                    add_c(bot_id(i, j), bot_id(i, j + 1), al);
                }
                if i + 1 < nu_p && j + 1 < nv_p {
                    add_c(top_id(i, j), top_id(i + 1, j + 1), shear_alpha);
                    add_c(top_id(i + 1, j), top_id(i, j + 1), shear_alpha);
                    add_c(bot_id(i, j), bot_id(i + 1, j + 1), shear_alpha);
                    add_c(bot_id(i + 1, j), bot_id(i, j + 1), shear_alpha);
                }
                let gran = cfg.granular_stiffness.clamp(0.1, 1.0);
                if is_seam || (i as f64 / (nu_p - 1) as f64 - 0.5).abs() > 0.39 {
                    // Keep sewn flange seam and transverse end closures pinched together
                    add_c(top_id(i, j), bot_id(i, j), seam_alpha);
                }
                // Mesh-resolution-independent longitudinal crown bending (~100-140 mm span)
                let bag_bend_alpha = stiff_to_phys_alpha((0.62 + 0.20 * gran).clamp(0.62, 0.84), 0.05);
                let bag_arch_alpha = stiff_to_phys_alpha((0.52 + 0.20 * gran).clamp(0.52, 0.74), 0.05);
                let dx_mm = cfg.length / ((nu_p - 1).max(1) as f64);
                if i + 2 < nu_p {
                    add_c(top_id(i, j), top_id(i + 2, j), bag_bend_alpha);
                }
                if dx_mm * 3.0 <= 145.0 && i + 3 < nu_p {
                    add_c(top_id(i, j), top_id(i + 3, j), bag_arch_alpha);
                }
            }
        }

        let prev = pos.clone();
        let lambdas = vec![0.0_f64; constraints.len()];
        Self {
            name: name.to_string(),
            material,
            pos,
            prev,
            inv_m,
            tris,
            uvs,
            constraints,
            lambdas,
            press_w,
            neck_ring_ids: vec![],
            config: cfg.clone(),
            course,
            bvh_cache: None,
        }
    }

    fn build_upright(name: &str, material: Material, cfg: &BagConfig) -> Self {
        let nu = cfg.nu.clamp(8, 28);
        let nv = cfg.nv.clamp(8, 32);
        let mut rng = Rng::new(cfg.seed.wrapping_add(7919));

        let rx0 = cfg.length * 0.5;
        let ry0 = cfg.width * 0.5;
        let min_r = rx0.min(ry0);
        let lean_x = rng.signed() * min_r * 0.08;
        let lean_y = rng.signed() * min_r * 0.08;
        let flute_n = 5.0 + (rng.next_f64() * 2.0).floor();
        let flute_ph = rng.next_f64() * TAU;
        let flute_ph2 = rng.next_f64() * TAU;
        let fill = cfg.fill_fraction.clamp(0.5, 1.0);

        // Ring station layout:
        // 0..r_neck: base -> plump belly -> shoulder -> cinched neck (r_neck)
        // r_neck+1..r_lip: flared gathered outer mouth up to rolled crest
        // r_lip+1..total_rings-1: rolled lip -> inward-returning inner funnel wall descending into cinched throat
        let body_rings = nu.max(9);
        let lip_rings = 3usize;
        let funnel_rings = 4usize;
        let ring_count = body_rings + lip_rings + funnel_rings;
        let r_neck = ((body_rings - 1) as f64 * 0.78).round() as usize;
        let r_lip = body_rings + lip_rings - 1;

        let body_count = ring_count * nv;
        let pole_a = body_count;
        let pole_b = body_count + 1;
        let n = body_count + 2;
        let vid = |r: usize, s: usize| r * nv + (s % nv);

        let mut pos = vec![[0.0; 3]; n];
        let mut inv_m = vec![1.0_f64; n];
        let mut press_w = vec![0.0_f64; n];
        let mut ring_s_mm = vec![0.0_f64; ring_count];

        let neck_r_scale = 0.36;
        let rim_wall = (min_r * 0.06).clamp(8.0, 14.0);
        let rim_half = rim_wall * 0.5;
        let throat_z = cfg.height * 0.74;
        // Exact body top radius at t = 1.0 so rolled lip joins smoothly without step
        let body_top_rs = (0.88
            + 0.22 * fill * (-((1.0_f64 - 0.30) / 0.34).powi(2)).exp()
            - 0.38
            - 0.16 * (-((1.0_f64 - 0.78) / 0.09).powi(2)).exp()
            + 0.14 * 0.88)
            .max(neck_r_scale);
        let lip_arc_c = body_top_rs - rim_half / min_r;
        let lip_inner_rs = (body_top_rs - rim_wall / min_r).max(0.24);

        let mut prev_r_avg = 0.0;
        let mut prev_z = 0.0;
        for r in 0..ring_count {
            let (rad_scale, z_pos, flute_amp, press, inv_scale) = if r < body_rings {
                let t = r as f64 / (body_rings - 1) as f64;
                let bell = (-((t - 0.30) / 0.34).powi(2)).exp();
                let neck = (-((t - 0.78) / 0.09).powi(2)).exp();
                let shoulder = if t > 0.48 && t <= 0.78 {
                    let u = (t - 0.48) / 0.30;
                    u * u * (3.0 - 2.0 * u)
                } else if t > 0.78 {
                    1.0
                } else {
                    0.0
                };
                let flare = if t > 0.78 {
                    let f = (t - 0.78) / 0.22;
                    f.powf(1.2) * (1.0 - 0.12 * f * f)
                } else {
                    0.0
                };
                let rs = (0.88 + 0.22 * fill * bell - 0.38 * shoulder - 0.16 * neck + 0.14 * flare).max(neck_r_scale);
                let zp = cfg.height * (t * 0.96);
                let fa = 0.014 + 0.028 * shoulder + 0.032 * neck + 0.024 * flare;
                let pr = if t < 0.12 { 0.45 } else if t < 0.56 { 1.0 * fill } else if t < 0.80 { 0.12 } else { 0.0 };
                let iv = if t < 0.10 { 0.25 } else if t < 0.58 { 1.0 } else if t < 0.84 { 0.16 * (1.0 - 0.4 * neck) } else { 0.10 };
                (rs, zp, fa, pr, iv)
            } else if r <= r_lip {
                // Smooth 180-degree rolled lip from outer crest up over rim and into inner mouth
                let f = (r - body_rings + 1) as f64 / lip_rings as f64;
                let ang = f * PI;
                let rs = lip_arc_c + (rim_half / min_r) * ang.cos();
                let zp = cfg.height * 0.96 + rim_half * ang.sin();
                (rs.max(0.22), zp, 0.022 * (1.0 - 0.45 * f), 0.0, 0.06)
            } else {
                // Inward-returning inner funnel wall descending cleanly inside the cinched throat
                let f = (r - r_lip) as f64 / funnel_rings as f64;
                let rs = lip_inner_rs + (0.14 - lip_inner_rs) * f;
                let zp = cfg.height * 0.96 + (throat_z - cfg.height * 0.96) * f;
                (rs.max(0.10), zp, 0.014 * (1.0 - f), 0.0, 0.04)
            };

            let t_norm = (z_pos / cfg.height).clamp(0.0, 1.0);
            let cx = lean_x * t_norm * t_norm;
            let cy = lean_y * t_norm * t_norm;
            press_w[r * nv..(r + 1) * nv].fill(press);

            let r_avg = min_r * rad_scale;
            if r > 0 {
                ring_s_mm[r] = ring_s_mm[r - 1] + (r_avg - prev_r_avg).hypot(z_pos - prev_z);
            }
            prev_r_avg = r_avg;
            prev_z = z_pos;

            for k in 0..nv {
                let th = TAU * k as f64 / nv as f64;
                let sq = soft_pow(th.cos(), 0.88);
                let sqy = soft_pow(th.sin(), 0.88);
                let flute = 1.0
                    + flute_amp * (flute_n * th + flute_ph + t_norm * 1.4).sin()
                    + flute_amp * 0.35 * ((flute_n + 2.0) * th + flute_ph2).cos();
                let rx = rx0 * rad_scale * flute;
                let ry = ry0 * rad_scale * flute;
                let dz = if r >= r_neck && r <= r_lip {
                    cfg.height * 0.010 * (flute_n * th + flute_ph).cos()
                } else {
                    0.0
                };
                pos[vid(r, k)] = [cx + sq * rx, cy + sqy * ry, (z_pos + dz).max(0.0)];
                inv_m[vid(r, k)] = inv_scale;
            }
        }

        pos[pole_a] = [0.0, 0.0, 0.0];
        inv_m[pole_a] = 0.0;
        pos[pole_b] = [lean_x, lean_y, throat_z - cfg.height * 0.025];
        inv_m[pole_b] = 0.02;

        // Closed 2-manifold triangles + seam-free cylindrical UVs
        let circ_avg = TAU * min_r * 0.72;
        let u_total = (circ_avg / BAG_WEAR_MM).round().max(1.0) * BAG_WEAR_MM;
        let mut tris = Vec::with_capacity(nv * 2 + (ring_count - 1) * nv * 2);
        let mut uvs = Vec::with_capacity(tris.capacity());
        let mut push_tri = |a: u32, b: u32, c: u32, uva: [f64; 2], uvb: [f64; 2], uvc: [f64; 2]| {
            tris.push([a, b, c]);
            uvs.push([
                [uva[0] / UV_TILE_MM, uva[1] / UV_TILE_MM],
                [uvb[0] / UV_TILE_MM, uvb[1] / UV_TILE_MM],
                [uvc[0] / UV_TILE_MM, uvc[1] / UV_TILE_MM],
            ]);
        };

        for k in 0..nv {
            let k1 = (k + 1) % nv;
            let u0 = u_total * k as f64 / nv as f64;
            let u1 = u_total * (k + 1) as f64 / nv as f64;
            push_tri(
                pole_a as u32,
                vid(0, k1) as u32,
                vid(0, k) as u32,
                [0.5 * (u0 + u1), -rx0 * 0.4],
                [u1, 0.0],
                [u0, 0.0],
            );
        }
        for r in 0..ring_count - 1 {
            for k in 0..nv {
                let k1 = (k + 1) % nv;
                let u0 = u_total * k as f64 / nv as f64;
                let u1 = u_total * (k + 1) as f64 / nv as f64;
                let (v0, v1) = (ring_s_mm[r], ring_s_mm[r + 1]);
                let a = vid(r, k) as u32;
                let b = vid(r, k1) as u32;
                let c = vid(r + 1, k1) as u32;
                let d = vid(r + 1, k) as u32;
                push_tri(a, b, c, [u0, v0], [u1, v0], [u1, v1]);
                push_tri(a, c, d, [u0, v0], [u1, v1], [u0, v1]);
            }
        }
        let s_last = ring_s_mm[ring_count - 1];
        for k in 0..nv {
            let k1 = (k + 1) % nv;
            let u0 = u_total * k as f64 / nv as f64;
            let u1 = u_total * (k + 1) as f64 / nv as f64;
            push_tri(
                pole_b as u32,
                vid(ring_count - 1, k) as u32,
                vid(ring_count - 1, k1) as u32,
                [0.5 * (u0 + u1), s_last + 40.0],
                [u0, s_last],
                [u1, s_last],
            );
        }

        let alpha_struct = stiff_to_phys_alpha(cfg.seam_stiffness.clamp(0.5, 0.99), 0.08);
        let alpha_shear = stiff_to_phys_alpha(0.72, 0.08);
        let mut constraints = Vec::with_capacity(ring_count * nv * 4);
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

        let jitter = (cfg.width.min(cfg.length).min(cfg.height) * 0.01).min(2.5);
        for i in 0..body_count {
            if inv_m[i] > 0.2 {
                pos[i][0] += rng.signed() * jitter;
                pos[i][1] += rng.signed() * jitter;
                pos[i][2] += rng.signed() * jitter * 0.4;
            }
        }

        let neck_ring_ids: Vec<usize> = (0..nv).map(|k| vid(r_neck, k)).collect();
        let prev = pos.clone();
        let lambdas = vec![0.0_f64; constraints.len()];
        Self {
            name: name.to_string(),
            material,
            pos,
            prev,
            inv_m,
            tris,
            uvs,
            constraints,
            lambdas,
            press_w,
            neck_ring_ids,
            config: cfg.clone(),
            course: 0,
            bvh_cache: None,
        }
    }

    fn step_internal(&mut self, floor_z: f64, dt: f64, damp: f64, max_step: f64) {
        let dt2 = dt * dt;
        let n = self.pos.len();
        let mut normals = vec![[0.0; 3]; n];
        let vol: f64 = self.tris.iter().map(|t| {
            let [a, b, c] = t.map(|i| self.pos[i as usize]);
            dot(a, cross(b, c)) / 6.0
        }).sum();
        let flip = vol < 0.0;

        for t in &self.tris {
            let [ia, ib, ic] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let fnrm = cross(sub(self.pos[ib], self.pos[ia]), sub(self.pos[ic], self.pos[ia]));
            let fnrm = if flip { mul(fnrm, -1.0) } else { fnrm };
            normals[ia] = add(normals[ia], fnrm);
            normals[ib] = add(normals[ib], fnrm);
            normals[ic] = add(normals[ic], fnrm);
        }

        let fill = self.config.fill_fraction.clamp(0.45, 1.0);
        let gran = self.config.granular_stiffness.clamp(0.1, 1.0);
        let press_mag = if self.config.upright { 2400.0 * fill } else { 2250.0 * fill * (0.7 + 0.3 * gran) };
        let grav_mag = if self.config.upright { 1450.0 } else { 1550.0 };

        for i in 0..n {
            if self.inv_m[i] <= 0.0 {
                continue;
            }
            let vel = clamp_len(mul(sub(self.pos[i], self.prev[i]), damp), max_step);
            let nrm = if len(normals[i]) > 1e-6 { unit(normals[i]) } else { [0.0, 0.0, 1.0] };
            let rp = self.press_w[i];
            let p_force = mul(nrm, press_mag * rp);
            let g_force = [0.0, 0.0, -grav_mag * (0.4 + 0.6 * rp)];
            let disp = clamp_len(add(vel, mul(add(g_force, p_force), dt2 * self.inv_m[i])), max_step);
            self.prev[i] = self.pos[i];
            self.pos[i] = add(self.pos[i], disp);
        }

        self.lambdas.fill(0.0);
        for sp in 0..2 {
            if sp % 2 == 0 {
                for ci in 0..self.constraints.len() {
                    solve_distance_dt(&mut self.pos, &self.inv_m, &self.constraints[ci], &mut self.lambdas[ci], dt2);
                }
            } else {
                for ci in (0..self.constraints.len()).rev() {
                    solve_distance_dt(&mut self.pos, &self.inv_m, &self.constraints[ci], &mut self.lambdas[ci], dt2);
                }
            }
            for i in 0..n {
                if self.pos[i][2] < floor_z {
                    self.pos[i][2] = floor_z;
                    apply_friction(&mut self.pos[i], &mut self.prev[i], self.config.friction);
                }
            }
        }
    }

    fn relax_constraints(&mut self, floor_z: f64, passes: usize, dt: f64) {
        let dt2 = dt * dt;
        for sp in 0..passes {
            self.lambdas.fill(0.0);
            if sp % 2 == 0 {
                for ci in 0..self.constraints.len() {
                    solve_distance_dt(&mut self.pos, &self.inv_m, &self.constraints[ci], &mut self.lambdas[ci], dt2);
                }
            } else {
                for ci in (0..self.constraints.len()).rev() {
                    solve_distance_dt(&mut self.pos, &self.inv_m, &self.constraints[ci], &mut self.lambdas[ci], dt2);
                }
            }
            for i in 0..self.pos.len() {
                if self.pos[i][2] < floor_z {
                    self.pos[i][2] = floor_z;
                }
            }
        }
    }

    fn bounds(&self) -> (V3, V3) {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for p in &self.pos {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (lo, hi)
    }

    fn to_part(&self) -> Part {
        let mut p = Part::new(&self.name, self.material);
        p.v = self.pos.clone();
        p.t = self.tris.clone();
        p.uv = self.uvs.clone();
        p.outward()
    }

    fn rebuild_bvh(&mut self) {
        let p = self.to_part();
        self.bvh_cache = Some(ClothMeshBvh::from_parts(&[p]));
    }

    fn finish(self) -> Result<BagSolveResult, String> {
        validate_finite(&self.pos, &self.name)?;
        let part = self.to_part();
        let faults = part.faults();
        if !faults.is_empty() {
            return Err(format!("sim_cloth_bag {}: {}", self.name, faults.join("; ")));
        }
        let (lo, hi) = part.bounds();
        let settled_height_mm = hi[2] - lo[2];
        let neck_ring: Vec<V3> = self.neck_ring_ids.iter().map(|&id| part.v[id]).collect();
        let (neck_center, neck_radius_mm) = if neck_ring.is_empty() {
            ([0.0; 3], 0.0)
        } else {
            let mut c = [0.0; 3];
            for &q in &neck_ring {
                c = add(c, q);
            }
            c = mul(c, 1.0 / neck_ring.len() as f64);
            let max_r = neck_ring.iter().map(|&q| (q[0] - c[0]).hypot(q[1] - c[1])).fold(0.0, f64::max);
            (c, max_r)
        };
        Ok(BagSolveResult {
            part,
            neck_ring,
            neck_center,
            neck_radius_mm,
            settled_height_mm,
            compression_history: self.config.compression_history,
        })
    }
}

/// Upgraded soft-body bag/sack simulation returning `BagSolveResult` (including `neck_ring` for upright sacks).
pub fn sim_cloth_bag_ex(name: &str, material: Material, cfg: &BagConfig) -> Result<BagSolveResult, String> {
    if cfg.length < 20.0 || cfg.width < 20.0 || cfg.height < 20.0 {
        return Err(format!("sim_cloth_bag {name}: dimensions must all be >= 20 mm"));
    }
    let mut sim = if cfg.upright {
        BagSimState::build_upright(name, material, cfg)
    } else {
        BagSimState::build_lying(name, material, cfg, 0, [0.0, 0.0], 0.0, 0.0)
    };
    let dt = 0.016_f64;
    let iters = if cfg.upright { 28 } else { 24 };
    let damp = 0.74_f64;
    let max_step = (cfg.width.min(cfg.length) * 0.045).max(3.0);
    for _ in 0..iters {
        sim.step_internal(0.0, dt, damp, max_step);
    }
    // Enforce grounding strictly at Z = 0.0
    let min_z = sim.pos.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    if min_z.is_finite() {
        for p in &mut sim.pos {
            p[2] -= min_z;
        }
    }
    sim.finish()
}

/// Deterministic XPBD pressurized soft-body burlap bag / grain sack resting on `Z = 0.0` (backward-compatible entrypoint).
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
    let cfg = if upright {
        BagConfig::upright(length, width, height, nu, nv, seed)
    } else {
        BagConfig::lying(length, width, height, nu, nv, seed)
    };
    sim_cloth_bag_ex(name, material, &cfg).map(|r| r.part)
}

/// Vertically seat every bag in `course` downward until it makes tight contact (`<= 0.02 mm`) with
/// supporting lower-course bags (`course < c`) without penetrating them.
fn seat_course_onto_lower_bags(bags: &mut [BagSimState], c: usize, floor_z: f64) {
    if c == 0 {
        return;
    }
    let indices: Vec<usize> = (0..bags.len()).filter(|&i| bags[i].course == c).collect();
    for i in indices {
        bags[i].rebuild_bvh();
        let Some(bvh_i) = bags[i].bvh_cache.clone() else { continue; };
        let bi = bags[i].bounds();

        // Candidate supporting bags in courses < c overlapping in XY (or all in c - 1 as fallback)
        let mut sup: Vec<usize> = (0..bags.len())
            .filter(|&j| {
                if bags[j].course >= c {
                    return false;
                }
                let bj = bags[j].bounds();
                bi.0[0] <= bj.1[0] + 25.0
                    && bj.0[0] <= bi.1[0] + 25.0
                    && bi.0[1] <= bj.1[1] + 25.0
                    && bj.0[1] <= bi.1[1] + 25.0
            })
            .collect();
        if sup.is_empty() {
            sup = (0..bags.len()).filter(|&j| bags[j].course + 1 == c).collect();
        }
        if sup.is_empty() {
            continue;
        }
        for &j in &sup {
            bags[j].rebuild_bvh();
        }

        let mut already_touching = false;
        let mut min_gap_z = f64::INFINITY;
        for &j in &sup {
            let Some(ref bvh_j) = bags[j].bvh_cache else { continue; };
            for &p in &bags[i].pos {
                if bvh_j.penetration_depth(p, 0.08).is_some() {
                    already_touching = true;
                    break;
                }
                if let Some(t) = bvh_j.raycast_down([p[0], p[1], p[2] + 0.25]) {
                    let z_hit = (p[2] + 0.25) - t;
                    let gap = p[2] - z_hit;
                    if gap >= -0.05 {
                        min_gap_z = min_gap_z.min(gap.max(0.0));
                    }
                }
            }
            if already_touching {
                break;
            }
            for &q in &bags[j].pos {
                if bvh_i.penetration_depth(q, 0.08).is_some() {
                    already_touching = true;
                    break;
                }
                if let Some(t) = bvh_i.raycast_up([q[0], q[1], q[2] - 0.25]) {
                    let z_hit = (q[2] - 0.25) + t;
                    let gap = z_hit - q[2];
                    if gap >= -0.05 {
                        min_gap_z = min_gap_z.min(gap.max(0.0));
                    }
                }
            }
            if already_touching {
                break;
            }
        }

        if !already_touching && !min_gap_z.is_finite() {
            for &j in &sup {
                let Some(ref bvh_j) = bags[j].bvh_cache else { continue; };
                for &p in &bags[i].pos {
                    if let Some((q, _, _)) = bvh_j.closest_surface(p, 250.0) {
                        if p[2] > q[2] {
                            min_gap_z = min_gap_z.min(p[2] - q[2]);
                        }
                    }
                }
            }
        }

        if !already_touching && min_gap_z.is_finite() && min_gap_z > 0.06 {
            let max_drop = (bi.0[2] - floor_z).max(0.0);
            let dz = (min_gap_z - 0.05).max(0.0).min(max_drop);
            if dz > 1e-4 {
                for p in &mut bags[i].pos {
                    p[2] -= dz;
                }
                for p in &mut bags[i].prev {
                    p[2] -= dz;
                }
                bags[i].rebuild_bvh();
            }
        }
    }
}

/// Coupled multi-body sandbag wall solver with bidirectional course load transfer, compression history,
/// non-penetration resolution keeping every individual bag `Part` separate, and BVH rain-cover drape.
pub fn sim_cloth_wall(specs: &[WallBagSpec], wall_cfg: &WallConfig) -> Result<WallSolveResult, String> {
    if specs.is_empty() {
        return Err("sim_cloth_wall: specs cannot be empty".into());
    }
    for sp in specs {
        if sp.config.length < 20.0 || sp.config.width < 20.0 || sp.config.height < 20.0 {
            return Err(format!("sim_cloth_wall {}: dimensions must all be >= 20 mm", sp.name));
        }
    }

    let mut bags: Vec<BagSimState> = specs
        .iter()
        .map(|sp| {
            let cfg = sp.config.clone();
            if cfg.upright {
                BagSimState::build_upright(&sp.name, sp.material, &cfg)
            } else {
                // Pre-initialize lower courses slightly compressed when upper courses rest on them
                BagSimState::build_lying(
                    &sp.name,
                    sp.material,
                    &cfg,
                    sp.course,
                    sp.center_xy,
                    sp.yaw_deg,
                    sp.base_z_hint,
                )
            }
        })
        .collect();

    let max_course = bags.iter().map(|b| b.course).max().unwrap_or(0);
    // Compute overburden count per bag (how many upper courses overlap XY footprint)
    let mut overburden = vec![0.0_f64; bags.len()];
    for i in 0..bags.len() {
        let bi = bags[i].bounds();
        let mut load = 0.0_f64;
        for j in 0..bags.len() {
            if bags[j].course > bags[i].course {
                let bj = bags[j].bounds();
                let ov_x = (bi.1[0].min(bj.1[0]) - bi.0[0].max(bj.0[0])).max(0.0);
                let ov_y = (bi.1[1].min(bj.1[1]) - bi.0[1].max(bj.0[1])).max(0.0);
                if ov_x > 10.0 && ov_y > 10.0 {
                    let frac = (ov_x * ov_y) / ((bi.1[0] - bi.0[0]) * (bi.1[1] - bi.0[1])).max(1.0);
                    load += frac.min(1.0);
                }
            }
        }
        overburden[i] = load;
    }

    let dt = 0.015_f64;
    let damp = 0.72_f64;
    let iters = wall_cfg.settle_iters.clamp(10, 60);

    // Track initial heights to report compression per course
    let init_heights: Vec<f64> = bags.iter().map(|b| {
        let (lo, hi) = b.bounds();
        (hi[2] - lo[2]).max(1.0)
    }).collect();

    for step in 0..iters {
        // 1. Step internal granular + overburden physics per bag
        for (bi, bag) in bags.iter_mut().enumerate() {
            let max_step = (bag.config.width.min(bag.config.length) * 0.04).max(2.5);
            // Apply overburden vertical squash & lateral Poisson bulge on lower bags
            let ob = overburden[bi];
            if ob > 0.01 && step < iters - 4 {
                let gran = bag.config.granular_stiffness.clamp(0.1, 1.0);
                let squash = (ob.min(2.4) * 0.085 / gran) / iters as f64;
                bag.config.compression_history = (bag.config.compression_history + squash).min(0.45);
                let (lo, hi) = bag.bounds();
                let z_mid = 0.5 * (lo[2] + hi[2]);
                let cx = 0.5 * (lo[0] + hi[0]);
                let cy = 0.5 * (lo[1] + hi[1]);
                for p in &mut bag.pos {
                    if p[2] > z_mid {
                        p[2] -= squash * (p[2] - lo[2]) * 0.65;
                    }
                    // Subtle lateral granular bulge conserving volume under vertical compression
                    p[0] += (p[0] - cx) * squash * 0.18;
                    p[1] += (p[1] - cy) * squash * 0.18;
                }
            }
            bag.step_internal(wall_cfg.floor_z, dt, damp, max_step);
        }

        // 2. Refresh BVHs and resolve coupled multi-body contact with bidirectional load transfer
        for bag in &mut bags {
            bag.rebuild_bvh();
        }
        // Process courses bottom-up so lower supports settle against floor and upper courses seat onto lower courses
        for c in 0..=max_course {
            for i in 0..bags.len() {
                if bags[i].course != c {
                    continue;
                }
                let bi = bags[i].bounds();
                for j in 0..bags.len() {
                    if i == j {
                        continue;
                    }
                    // Only resolve against lower or same-course overlapping bags from bottom-up,
                    // while transferring reaction fraction onto lower bag `j`
                    if bags[j].course > bags[i].course {
                        continue;
                    }
                    if bags[j].course == bags[i].course && j > i {
                        continue;
                    }
                    let bj = bags[j].bounds();
                    if bi.0[0] > bj.1[0] + 1.5 || bj.0[0] > bi.1[0] + 1.5
                        || bi.0[1] > bj.1[1] + 1.5 || bj.0[1] > bi.1[1] + 1.5
                        || bi.0[2] > bj.1[2] + 1.5 || bj.0[2] > bi.1[2] + 1.5
                    {
                        continue;
                    }
                    if bags[j].course == bags[i].course {
                        // Proportional same-course horizontal abutment compression (prevents end-seam straddling)
                        let ci = mul(add(bi.0, bi.1), 0.5);
                        let cj = mul(add(bj.0, bj.1), 0.5);
                        let d_raw = [ci[0] - cj[0], ci[1] - cj[1], 0.0];
                        if len(d_raw) > 1.0 {
                            let dir_ij = unit(d_raw);
                            let max_j = bags[j].pos.iter().map(|&p| dot(p, dir_ij)).fold(f64::NEG_INFINITY, f64::max);
                            let min_i = bags[i].pos.iter().map(|&p| dot(p, dir_ij)).fold(f64::INFINITY, f64::min);
                            if max_j > min_i - 0.04 {
                                let split_d = 0.5 * (max_j + min_i);
                                let anchor_j = dot(cj, dir_ij);
                                let target_max_j = split_d - 0.02;
                                if max_j > anchor_j + 1.0 && target_max_j > anchor_j + 1.0 {
                                    let sj = (target_max_j - anchor_j) / (max_j - anchor_j);
                                    for p in &mut bags[j].pos {
                                        let d = dot(*p, dir_ij);
                                        if d > anchor_j {
                                            *p = add(*p, mul(dir_ij, (sj - 1.0) * (d - anchor_j)));
                                        }
                                    }
                                    bags[j].rebuild_bvh();
                                }
                                let anchor_i = dot(ci, dir_ij);
                                let target_min_i = split_d + 0.02;
                                if anchor_i > min_i + 1.0 && anchor_i > target_min_i + 1.0 {
                                    let si = (anchor_i - target_min_i) / (anchor_i - min_i);
                                    for p in &mut bags[i].pos {
                                        let d = dot(*p, dir_ij);
                                        if d < anchor_i {
                                            *p = add(*p, mul(dir_ij, (1.0 - si) * (anchor_i - d)));
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        let Some(bvh_j) = bags[j].bvh_cache.clone() else { continue; };
                        let gran_j = bags[j].config.granular_stiffness.clamp(0.1, 1.0);
                        let fric = 0.5 * (bags[i].config.friction + bags[j].config.friction);
                        let mut load_transfer_z = 0.0_f64;
                        let mut contact_count = 0usize;
                        let n_i = bags[i].pos.len();
                        for vi in 0..n_i {
                            if let Some((q, mut n, pen)) = bvh_j.penetration_depth(bags[i].pos[vi], 0.02) {
                                if n[2] < 0.0 {
                                    n = unit([n[0], n[1], n[2].abs().max(0.35)]);
                                }
                                let push = add(q, mul(n, 0.02));
                                let delta = sub(push, bags[i].pos[vi]);
                                let react_frac = if step < iters - 4 {
                                    (0.15 / gran_j).clamp(0.05, 0.25)
                                } else {
                                    0.0
                                };
                                let bag_i = &mut bags[i];
                                bag_i.pos[vi] = add(bag_i.pos[vi], mul(delta, 1.0 - react_frac));
                                apply_friction(&mut bag_i.pos[vi], &mut bag_i.prev[vi], fric);
                                if pen > 0.0 {
                                    load_transfer_z += delta[2].max(0.0) * react_frac;
                                    contact_count += 1;
                                }
                            }
                        }
                        if contact_count > 0 && load_transfer_z > 1e-4 {
                            let avg_drop = (load_transfer_z / contact_count as f64).min(2.5);
                            let bj_z0 = bj.0[2];
                            let bj_h = (bj.1[2] - bj.0[2]).max(1.0);
                            for p in &mut bags[j].pos {
                                let fz = ((p[2] - bj_z0) / bj_h).clamp(0.0, 1.0);
                                p[2] = (p[2] - avg_drop * fz).max(wall_cfg.floor_z);
                            }
                            bags[j].config.compression_history =
                                (bags[j].config.compression_history + avg_drop / bj_h).min(0.5);
                        }
                    }
                }
                // Re-enforce floor clamp and refresh BVH for higher courses
                for p in &mut bags[i].pos {
                    if p[2] < wall_cfg.floor_z {
                        p[2] = wall_cfg.floor_z;
                    }
                }
                bags[i].rebuild_bvh();
            }
        }
        if step == iters / 2 || step + 1 == iters {
            for c in 1..=max_course {
                seat_course_onto_lower_bags(&mut bags, c, wall_cfg.floor_z);
            }
        }
    }

    // Final strict bidirectional pairwise non-penetration sweep (course 0..=max_course)
    for pass in 0..7 {
        for c in 0..=max_course {
            for i in 0..bags.len() {
                if bags[i].course != c {
                    continue;
                }
                for p in &mut bags[i].pos {
                    if p[2] < wall_cfg.floor_z {
                        p[2] = wall_cfg.floor_z;
                    }
                }
                let mut bi = bags[i].bounds();
                for j in 0..bags.len() {
                    if i == j {
                        continue;
                    }
                    if bags[j].course > bags[i].course || (bags[j].course == bags[i].course && j > i) {
                        continue;
                    }
                    let bj = bags[j].bounds();
                    if bi.0[0] > bj.1[0] + 1.5 || bj.0[0] > bi.1[0] + 1.5
                        || bi.0[1] > bj.1[1] + 1.5 || bj.0[1] > bi.1[1] + 1.5
                        || bi.0[2] > bj.1[2] + 1.5 || bj.0[2] > bi.1[2] + 1.5
                    {
                        continue;
                    }
                    if bags[j].course == bags[i].course {
                        let ci = mul(add(bi.0, bi.1), 0.5);
                        let cj = mul(add(bj.0, bj.1), 0.5);
                        let d_raw = [ci[0] - cj[0], ci[1] - cj[1], 0.0];
                        if len(d_raw) > 1.0 {
                            let dir_ij = unit(d_raw);
                            let max_j = bags[j].pos.iter().map(|&p| dot(p, dir_ij)).fold(f64::NEG_INFINITY, f64::max);
                            let min_i = bags[i].pos.iter().map(|&p| dot(p, dir_ij)).fold(f64::INFINITY, f64::min);
                            if max_j > min_i - 0.04 {
                                let split_d = 0.5 * (max_j + min_i);
                                let anchor_j = dot(cj, dir_ij);
                                let target_max_j = split_d - 0.02;
                                if max_j > anchor_j + 1.0 && target_max_j > anchor_j + 1.0 {
                                    let sj = (target_max_j - anchor_j) / (max_j - anchor_j);
                                    for p in &mut bags[j].pos {
                                        let d = dot(*p, dir_ij);
                                        if d > anchor_j {
                                            *p = add(*p, mul(dir_ij, (sj - 1.0) * (d - anchor_j)));
                                        }
                                    }
                                    bags[j].rebuild_bvh();
                                }
                                let anchor_i = dot(ci, dir_ij);
                                let target_min_i = split_d + 0.02;
                                if anchor_i > min_i + 1.0 && anchor_i > target_min_i + 1.0 {
                                    let si = (anchor_i - target_min_i) / (anchor_i - min_i);
                                    for p in &mut bags[i].pos {
                                        let d = dot(*p, dir_ij);
                                        if d < anchor_i {
                                            *p = add(*p, mul(dir_ij, (1.0 - si) * (anchor_i - d)));
                                        }
                                    }
                                }
                            }
                        }
                        bi = bags[i].bounds();
                        continue;
                    }
                    // 1. Push upper bag `i` vertices out of lower bag `j` (never pushing downward beneath `j`)
                    bags[j].rebuild_bvh();
                    if let Some(bvh_j) = bags[j].bvh_cache.clone() {
                        for vi in 0..bags[i].pos.len() {
                            if let Some((q, mut n, _)) = bvh_j.penetration_depth(bags[i].pos[vi], 0.08) {
                                if n[2] < 0.0 {
                                    n = unit([n[0], n[1], n[2].abs().max(0.35)]);
                                }
                                bags[i].pos[vi] = add(q, mul(n, 0.08));
                            }
                        }
                    }
                    // 2. Check lower bag `j` vertices against upper bag `i`
                    bags[i].rebuild_bvh();
                    if let Some(bvh_i) = bags[i].bvh_cache.clone() {
                        let mut lift_events: Vec<(V3, V3)> = Vec::new();
                        for vj in 0..bags[j].pos.len() {
                            if let Some((q, n, pen)) = bvh_i.penetration_depth(bags[j].pos[vj], 0.08) {
                                let lift_dir = if n[2] > 0.0 { [0.0, 0.0, 1.0] } else { mul(n, -1.0) };
                                lift_events.push((q, mul(lift_dir, pen)));
                            }
                        }
                        if !lift_events.is_empty() {
                            let r_infl = (bags[i].config.width * 0.35).max(45.0);
                            let r2 = r_infl * r_infl;
                            for v_u in &mut bags[i].pos {
                                let mut disp = [0.0; 3];
                                let mut w_sum = 0.0_f64;
                                for &(q, d) in &lift_events {
                                    let diff = sub(*v_u, q);
                                    let d2 = dot(diff, diff);
                                    if d2 < r2 {
                                        let w = (-d2 / (r2 * 0.35)).exp();
                                        disp = add(disp, mul(d, w));
                                        w_sum += w;
                                    }
                                }
                                if w_sum > 1e-6 {
                                    *v_u = add(*v_u, mul(disp, 1.0 / w_sum.max(1.0)));
                                }
                            }
                            for (q, d) in lift_events {
                                let d_len = len(d);
                                if d_len < 1e-6 { continue; }
                                let d_dir = mul(d, 1.0 / d_len);
                                for v_u in &mut bags[i].pos {
                                    let dd = dot(sub(*v_u, q), sub(*v_u, q));
                                    if dd < 5625.0 {
                                        let proj = dot(sub(*v_u, q), d_dir);
                                        if proj < d_len {
                                            *v_u = add(*v_u, mul(d_dir, d_len - proj));
                                        }
                                    }
                                }
                            }
                            bags[i].rebuild_bvh();
                        }
                    }
                    bi = bags[i].bounds();
                }
            }
        }
        if pass < 3 {
            for bag in &mut bags {
                bag.relax_constraints(wall_cfg.floor_z, 3, dt);
            }
        }
    }
    for c in 1..=max_course {
        seat_course_onto_lower_bags(&mut bags, c, wall_cfg.floor_z);
    }
    // Clean 2-pass symmetric contact sweep at 0.04 mm clearance (vertices + triangle midpoints + lower-bag peaks)
    for _fpass in 0..2 {
        for c in 1..=max_course {
            for i in 0..bags.len() {
                if bags[i].course != c {
                    continue;
                }
                let mut bi = bags[i].bounds();
                for j in 0..bags.len() {
                    if bags[j].course >= c {
                        continue;
                    }
                    let bj = bags[j].bounds();
                    if bi.0[0] > bj.1[0] + 1.5 || bj.0[0] > bi.1[0] + 1.5
                        || bi.0[1] > bj.1[1] + 1.5 || bj.0[1] > bi.1[1] + 1.5
                        || bi.0[2] > bj.1[2] + 1.5 || bj.0[2] > bi.1[2] + 1.5
                    {
                        continue;
                    }
                    bags[j].rebuild_bvh();
                    if let Some(bvh_j) = bags[j].bvh_cache.clone() {
                        for vi in 0..bags[i].pos.len() {
                            if let Some((q, mut n, _)) = bvh_j.penetration_depth(bags[i].pos[vi], 0.04) {
                                if n[2] < 0.0 {
                                    n = unit([n[0], n[1], n[2].abs().max(0.35)]);
                                }
                                bags[i].pos[vi] = add(q, mul(n, 0.04));
                            }
                        }
                        let tri_count = bags[i].tris.len();
                        for ti in 0..tri_count {
                            let tri = bags[i].tris[ti];
                            for e in 0..3 {
                                let (ia, ib) = (tri[e] as usize, tri[(e + 1) % 3] as usize);
                                let mid = mul(add(bags[i].pos[ia], bags[i].pos[ib]), 0.5);
                                if let Some((q, mut n, _)) = bvh_j.penetration_depth(mid, 0.04) {
                                    if n[2] < 0.0 {
                                        n = unit([n[0], n[1], n[2].abs().max(0.35)]);
                                    }
                                    let delta = sub(add(q, mul(n, 0.04)), mid);
                                    let corr = mul(delta, 0.55);
                                    bags[i].pos[ia] = add(bags[i].pos[ia], corr);
                                    bags[i].pos[ib] = add(bags[i].pos[ib], corr);
                                }
                            }
                        }
                    }
                    bags[i].rebuild_bvh();
                    if let Some(bvh_i) = bags[i].bvh_cache.clone() {
                        for vj in 0..bags[j].pos.len() {
                            if let Some((q, n, pen)) = bvh_i.penetration_depth(bags[j].pos[vj], 0.04) {
                                let lift_dir = if n[2] > 0.0 { [0.0, 0.0, 1.0] } else { mul(n, -1.0) };
                                let d = mul(lift_dir, pen);
                                for v_u in &mut bags[i].pos {
                                    let diff = sub(*v_u, q);
                                    if dot(diff, diff) < 3600.0 {
                                        let proj = dot(diff, lift_dir);
                                        if proj < pen {
                                            *v_u = add(*v_u, mul(lift_dir, pen - proj));
                                        }
                                    }
                                }
                                let _ = d;
                            }
                        }
                    }
                    bi = bags[i].bounds();
                }
                bags[i].rebuild_bvh();
            }
        }
    }

    let mut bag_results = Vec::with_capacity(bags.len());
    let mut course_sums = vec![(0.0_f64, 0usize); max_course + 1];
    for (idx_b, bag) in bags.into_iter().enumerate() {
        let course = bag.course;
        let res = bag.finish()?;
        let ratio = (1.0 - res.settled_height_mm / init_heights[idx_b]).max(0.0);
        let comp = res.compression_history.max(ratio);
        course_sums[course].0 += comp;
        course_sums[course].1 += 1;
        bag_results.push(res);
    }

    let course_compressions: Vec<f64> = course_sums
        .into_iter()
        .map(|(s, c)| if c > 0 { s / c as f64 } else { 0.0 })
        .collect();

    // Measure residual symmetric pairwise bag penetration (using BVH surface check)
    let mut max_bag_penetration_mm = 0.0_f64;
    let bag_parts: Vec<Part> = bag_results.iter().map(|b| b.part.clone()).collect();
    let bag_bvhs: Vec<ClothMeshBvh> = bag_parts.iter().map(|p| ClothMeshBvh::from_parts(std::slice::from_ref(p))).collect();
    for i in 0..bag_parts.len() {
        let bi = bag_parts[i].bounds();
        for j in (i + 1)..bag_parts.len() {
            let bj = bag_parts[j].bounds();
            if bi.0[0] > bj.1[0] || bj.0[0] > bi.1[0]
                || bi.0[1] > bj.1[1] || bj.0[1] > bi.1[1]
                || bi.0[2] > bj.1[2] || bj.0[2] > bi.1[2]
            {
                continue;
            }
            for &v in &bag_parts[i].v {
                if let Some((_, _, pen)) = bag_bvhs[j].penetration_depth(v, 0.0) {
                    max_bag_penetration_mm = max_bag_penetration_mm.max(pen);
                }
            }
            for &v in &bag_parts[j].v {
                if let Some((_, _, pen)) = bag_bvhs[i].penetration_depth(v, 0.0) {
                    max_bag_penetration_mm = max_bag_penetration_mm.max(pen);
                }
            }
        }
    }

    // Drape optional rain cover directly over the actual settled bag triangle BVH
    let mut cover_res = None;
    let mut max_cover_gap_mm = 0.0_f64;
    let mut cover_penetration_mm = 0.0_f64;

    if let Some(cspec) = &wall_cfg.cover {
        let bag_bvh = ClothMeshBvh::from_parts(&bag_parts);
        let bag_top_z = bag_parts.iter().map(|p| p.bounds().1[2]).fold(wall_cfg.floor_z, f64::max);

        // Increase cover grid resolution along u/v until chord sagitta stays below 2 mm over convex bag shoulders.
        let mut cover_grid = cspec.grid_init.clone();
        let mut cover_pins = cspec.pins.clone();
        let mut cover_uv = cspec.rest_uv_mm.clone();
        loop {
            if cover_grid.len() < 2 || cover_grid[0].len() < 2 {
                break;
            }
            let nu0 = cover_grid.len();
            let nv0 = cover_grid[0].len();
            let mid_v0 = nv0 / 2;
            let mid_u0 = nu0 / 2;
            let max_u_edge = (0..nu0 - 1)
                .map(|u| len(sub(cover_grid[u + 1][mid_v0], cover_grid[u][mid_v0])))
                .fold(0.0_f64, f64::max);
            let max_v_edge = (0..nv0 - 1)
                .map(|v| len(sub(cover_grid[mid_u0][v + 1], cover_grid[mid_u0][v])))
                .fold(0.0_f64, f64::max);
            let sub_u = (nu0 * 2 - 1 <= 97) && (nu0 < 23 || max_u_edge > 30.0);
            let sub_v = (nv0 * 2 - 1 <= 35) && (nv0 < 15 || max_v_edge > 45.0);
            if !sub_u && !sub_v {
                break;
            }
            let nu1 = if sub_u { 2 * nu0 - 1 } else { nu0 };
            let nv1 = if sub_v { 2 * nv0 - 1 } else { nv0 };
            let mut sub_g = vec![vec![[0.0; 3]; nv1]; nu1];
            for i in 0..nu1 {
                let (i0, i1, fi) = if sub_u {
                    let a = i / 2;
                    (a, (a + 1).min(nu0 - 1), if i % 2 == 0 { 0.0 } else { 0.5 })
                } else {
                    (i, i, 0.0)
                };
                for j in 0..nv1 {
                    let (j0, j1, fj) = if sub_v {
                        let b = j / 2;
                        (b, (b + 1).min(nv0 - 1), if j % 2 == 0 { 0.0 } else { 0.5 })
                    } else {
                        (j, j, 0.0)
                    };
                    let a = lerp(cover_grid[i0][j0], cover_grid[i1][j0], fi);
                    let b = lerp(cover_grid[i0][j1], cover_grid[i1][j1], fi);
                    sub_g[i][j] = lerp(a, b, fj);
                }
            }
            if let Some(ref uvs0) = cover_uv {
                if uvs0.len() == nu0 && uvs0[0].len() == nv0 {
                    let mut sub_uv = vec![vec![[0.0; 2]; nv1]; nu1];
                    for i in 0..nu1 {
                        let (i0, i1, fi) = if sub_u {
                            let a = i / 2;
                            (a, (a + 1).min(nu0 - 1), if i % 2 == 0 { 0.0 } else { 0.5 })
                        } else {
                            (i, i, 0.0)
                        };
                        for j in 0..nv1 {
                            let (j0, j1, fj) = if sub_v {
                                let b = j / 2;
                                (b, (b + 1).min(nv0 - 1), if j % 2 == 0 { 0.0 } else { 0.5 })
                            } else {
                                (j, j, 0.0)
                            };
                            let ax = uvs0[i0][j0][0] * (1.0 - fi) + uvs0[i1][j0][0] * fi;
                            let ay = uvs0[i0][j0][1] * (1.0 - fi) + uvs0[i1][j0][1] * fi;
                            let bx = uvs0[i0][j1][0] * (1.0 - fi) + uvs0[i1][j1][0] * fi;
                            let by = uvs0[i0][j1][1] * (1.0 - fi) + uvs0[i1][j1][1] * fi;
                            sub_uv[i][j] = [ax * (1.0 - fj) + bx * fj, ay * (1.0 - fj) + by * fj];
                        }
                    }
                    cover_uv = Some(sub_uv);
                }
            }
            for p in &mut cover_pins {
                *p = (if sub_u { p.0 * 2 } else { p.0 }, if sub_v { p.1 * 2 } else { p.1 });
            }
            cover_grid = sub_g;
        }

        // Preserve undeformed rest-space UVs before conformal crown initialization
        if cover_uv.is_none() && !cover_grid.is_empty() && !cover_grid[0].is_empty() {
            let nu_c = cover_grid.len();
            let nv_c = cover_grid[0].len();
            let mut uv_auto = vec![vec![[0.0; 2]; nv_c]; nu_c];
            for u in 0..nu_c {
                for v in 0..nv_c {
                    let u_mm = if u == 0 {
                        0.0
                    } else {
                        uv_auto[u - 1][v][0] + len(sub(cover_grid[u][v], cover_grid[u - 1][v]))
                    };
                    let v_mm = if v == 0 {
                        0.0
                    } else {
                        uv_auto[u][v - 1][1] + len(sub(cover_grid[u][v], cover_grid[u][v - 1]))
                    };
                    uv_auto[u][v] = [u_mm, v_mm];
                }
            }
            cover_uv = Some(uv_auto);
        }

        // Conformally drape the entire top crown band onto settled bag BVH so heavy tarp follows bag
        // contours across seams and shoulders rather than tenting on high vertices.
        let pad_bvh = cspec.thickness * 0.5 + 0.02;
        let ray_z = bag_top_z + 120.0;
        if !cover_grid.is_empty() && !cover_grid[0].is_empty() {
            let nu_c = cover_grid.len();
            let nv_c = cover_grid[0].len();
            let max_cover_z = cover_grid
                .iter()
                .flat_map(|r| r.iter())
                .map(|p| p[2])
                .fold(f64::NEG_INFINITY, f64::max);
            let mut is_crown = vec![vec![false; nv_c]; nu_c];
            let mut has_direct = vec![vec![false; nv_c]; nu_c];
            let mut z_direct = vec![vec![0.0_f64; nv_c]; nu_c];
            for u in 0..nu_c {
                for v in 0..nv_c {
                    let p = cover_grid[u][v];
                    if p[2] >= max_cover_z - 18.0 {
                        is_crown[u][v] = true;
                        if let Some(t_hit) = bag_bvh.raycast_down([p[0], p[1], ray_z]) {
                            let zh = ray_z - t_hit;
                            if zh >= bag_top_z - 125.0 {
                                has_direct[u][v] = true;
                                z_direct[u][v] = zh + pad_bvh;
                            } else {
                                // Deep inter-bag seam down to lower courses: bridge smoothly without plunging
                                z_direct[u][v] = (zh + pad_bvh).max(bag_top_z - 80.0 + pad_bvh);
                            }
                        } else if let Some((q, _, _)) = bag_bvh.closest_surface([p[0], p[1], bag_top_z - 20.0], 160.0) {
                            z_direct[u][v] = q[2].max(bag_top_z - 80.0) + pad_bvh;
                        } else {
                            z_direct[u][v] = p[2];
                        }
                    }
                }
            }
            // For crack cells without direct top-course hit, bridge smoothly between immediate u±1 neighbors (clamped >= z_direct)
            let mut z_fill = z_direct.clone();
            for _ in 0..3 {
                let prev_f = z_fill.clone();
                for u in 0..nu_c {
                    for v in 0..nv_c {
                        if is_crown[u][v] && !has_direct[u][v] {
                            let mut acc = 0.0;
                            let mut w = 0.0;
                            if u > 0 && is_crown[u - 1][v] {
                                acc += prev_f[u - 1][v];
                                w += 1.0;
                            }
                            if u + 1 < nu_c && is_crown[u + 1][v] {
                                acc += prev_f[u + 1][v];
                                w += 1.0;
                            }
                            if w > 0.0 {
                                z_fill[u][v] = (acc / w).max(z_direct[u][v]);
                            }
                        }
                    }
                }
            }
            // Keep direct hits exact so smoothing never bridges across bag dips;
            // only smooth non-direct crack-fill cells (`!has_direct`).
            let mut z_smooth = z_fill;
            for u in 0..nu_c {
                for v in 0..nv_c {
                    if is_crown[u][v] && !has_direct[u][v] {
                        let mut acc = z_smooth[u][v] * 2.0;
                        let mut w = 2.0;
                        if u > 0 && is_crown[u - 1][v] {
                            acc += z_smooth[u - 1][v];
                            w += 1.0;
                        }
                        if u + 1 < nu_c && is_crown[u + 1][v] {
                            acc += z_smooth[u + 1][v];
                            w += 1.0;
                        }
                        z_smooth[u][v] = (acc / w).max(z_direct[u][v]);
                    }
                }
            }
            // Clamp outer `!has_direct` crown edges never to horn above adjacent interior crown rows
            let mid_vc = nv_c / 2;
            for u in 0..nu_c {
                for v in (0..mid_vc).rev() {
                    if is_crown[u][v] && !has_direct[u][v] && is_crown[u][v + 1] {
                        z_smooth[u][v] = z_smooth[u][v].min(z_smooth[u][v + 1]);
                    }
                }
                for v in (mid_vc + 1)..nv_c {
                    if is_crown[u][v] && !has_direct[u][v] && is_crown[u][v - 1] {
                        z_smooth[u][v] = z_smooth[u][v].min(z_smooth[u][v - 1]);
                    }
                }
            }
            for u in 0..nu_c {
                let mut fc = None;
                let mut lc = None;
                let mut old_zf = 0.0_f64;
                let mut old_zl = 0.0_f64;
                for v in 0..nv_c {
                    if is_crown[u][v] {
                        if fc.is_none() {
                            fc = Some(v);
                            old_zf = cover_grid[u][v][2];
                        }
                        lc = Some(v);
                        old_zl = cover_grid[u][v][2];
                        cover_grid[u][v][2] = z_smooth[u][v];
                    }
                }
                // Translate each hanging skirt rigidly by its crown shoulder delta so skirts preserve
                // natural overhang without stretching edge `(fc, fc-1)` or folding upside-down.
                if let Some(f) = fc {
                    let dz_f = cover_grid[u][f][2] - old_zf;
                    for v in 0..f {
                        cover_grid[u][v][2] = (cover_grid[u][v][2] + dz_f).max(wall_cfg.floor_z + pad_bvh);
                    }
                    if f > 0 && cover_grid[u][f][2] < cover_grid[u][f - 1][2] + 8.0 {
                        cover_grid[u][f][2] = (cover_grid[u][f - 1][2] + 8.0).max(z_direct[u][f]);
                    }
                }
                if let Some(l) = lc {
                    let dz_l = cover_grid[u][l][2] - old_zl;
                    for v in (l + 1)..nv_c {
                        cover_grid[u][v][2] = (cover_grid[u][v][2] + dz_l).max(wall_cfg.floor_z + pad_bvh);
                    }
                    if l + 1 < nv_c && cover_grid[u][l][2] < cover_grid[u][l + 1][2] + 8.0 {
                        cover_grid[u][l][2] = (cover_grid[u][l + 1][2] + 8.0).max(z_direct[u][l]);
                    }
                }
                // Clear hanging skirt vertices that start inside bulged bag bellies BEFORE rest lengths are built
                // so BVH contact does not stretch weft/shear and pull the crown off saddles.
                let c_mid = cover_grid[u][nv_c / 2];
                for v in 0..nv_c {
                    if !is_crown[u][v] {
                        if let Some((q, n, _)) = bag_bvh.penetration_depth(cover_grid[u][v], pad_bvh + 0.5) {
                            let lat_dir = [cover_grid[u][v][0] - c_mid[0], cover_grid[u][v][1] - c_mid[1], 0.0];
                            let push_dir = if len(lat_dir) > 1.0 && n[2].abs() < 0.75 {
                                unit([lat_dir[0], lat_dir[1], n[2].max(0.0) * 0.25])
                            } else {
                                n
                            };
                            let mut pushed = add(q, mul(push_dir, pad_bvh + 0.5));
                            if let Some(f) = fc {
                                if v < f {
                                    pushed[2] = pushed[2].min(cover_grid[u][f][2] - 8.0);
                                }
                            }
                            if let Some(l) = lc {
                                if v > l {
                                    pushed[2] = pushed[2].min(cover_grid[u][l][2] - 8.0);
                                }
                            }
                            cover_grid[u][v] = pushed;
                        }
                    }
                }
            }
        }
        for &(pu, pv) in &cover_pins {
            if pu < cover_grid.len() && pv < cover_grid[0].len() {
                let p = cover_grid[pu][pv];
                if let Some(t_hit) = bag_bvh.raycast_down([p[0], p[1], ray_z]) {
                    cover_grid[pu][pv][2] = ray_z - t_hit + pad_bvh;
                }
            }
        }

        let cfg = ClothSolveConfig {
            slack: 1.002,
            warp_stiff: 0.995,
            weft_stiff: 0.995,
            shear_stiff: 0.85,
            bend_stiff: 0.08,
            gravity: 9810.0,
            wind: cspec.wind,
            friction: 0.64,
            iters: cspec.iters.max(180),
            substeps: 3,
            thickness: cspec.thickness,
            seed: cspec.seed,
            adaptive_subdivide: false,
            self_collision: true,
            max_allowed_penetration_mm: 0.05,
            bvh_pad_extra_mm: 0.02,
            preserve_rest_bend: true,
            ..Default::default()
        };
        let mut res = sim_cloth_sheet_ex(
            &cspec.name,
            cspec.material,
            &cover_grid,
            &cover_pins,
            &[],
            &[],
            Some(wall_cfg.floor_z),
            Some(&bag_bvh),
            &cfg,
        )?;

        // Gentle post-solve crown-seating pass on !pinned top-crown vertices (removes local guitar-string
        // bridging <= 6 mm over steep bag shoulders while keeping deep inter-bag drapes & UVs intact).
        let nu_c = res.grid.len();
        let nv_c = res.grid[0].len();
        let ht = cspec.thickness * 0.5;
        for u in 0..nu_c {
            for v in 0..nv_c {
                if cover_pins.contains(&(u, v)) {
                    continue;
                }
                let p = res.grid[u][v];
                if let Some(t_hit) = bag_bvh.raycast_down([p[0], p[1], ray_z]) {
                    let zh = ray_z - t_hit;
                    if zh >= bag_top_z - 38.0 {
                        if let Some((q, n, d)) = bag_bvh.closest_surface(p, 16.0) {
                            let gap = d - ht;
                            if gap > 0.20 && gap <= 6.0 && p[2] > q[2] - 1.0 {
                                let dir = if d > 1e-6 { unit(sub(p, q)) } else { n };
                                let target = add(q, mul(dir, pad_bvh + 0.05));
                                res.grid[u][v] = lerp(p, target, 0.92);
                            }
                        }
                    }
                }
            }
        }
        // Re-enforce BVH clearance across vertices (all), skirt triangle edge midpoints & centroids,
        // and symmetric bag-vertex vs cover-shell checks (prevents skirt-flank boolean intersections
        // such as cover vs course-2 end bags while preserving <= 2 mm crown seating).
        let mid_v_c = nv_c / 2;
        let uv_final = cover_uv
            .as_ref()
            .filter(|u| u.len() == nu_c && u[0].len() == nv_c)
            .cloned();
        if let Some(ref custom_uv) = uv_final {
            res.rest_uv_mm = custom_uv.clone();
        }

        let compute_quad_normals = |g: &[Vec<V3>]| -> Vec<Vec<V3>> {
            let mut vn = vec![vec![[0.0; 3]; nv_c]; nu_c];
            for u in 0..nu_c - 1 {
                for v in 0..nv_c - 1 {
                    let p00 = g[u][v];
                    let p10 = g[u + 1][v];
                    let p11 = g[u + 1][v + 1];
                    let p01 = g[u][v + 1];
                    let qn = add(
                        cross(sub(p10, p00), sub(p01, p00)),
                        cross(sub(p11, p10), sub(p01, p10)),
                    );
                    vn[u][v] = add(vn[u][v], qn);
                    vn[u + 1][v] = add(vn[u + 1][v], qn);
                    vn[u + 1][v + 1] = add(vn[u + 1][v + 1], qn);
                    vn[u][v + 1] = add(vn[u][v + 1], qn);
                }
            }
            for u in 0..nu_c {
                for v in 0..nv_c {
                    vn[u][v] = if len(vn[u][v]) > 1e-8 { unit(vn[u][v]) } else { [0.0, 0.0, 1.0] };
                }
            }
            vn
        };

        for _outer in 0..24 {
            // 2. Cover quad inner/mid edge samples (outward along `vn` only)
            // + Vertex-only bag_bvh & floor convergence check before building shell.
            for _lpass in 0..10 {
                let mut moved = false;
                let vn_v = compute_quad_normals(&res.grid);
                for u in 0..nu_c - 1 {
                    for v in 0..nv_c - 1 {
                        let pts = [(u, v), (u + 1, v), (u + 1, v + 1), (u, v + 1)];
                        let pairs = [(0usize, 1usize), (1, 2), (2, 3), (3, 0), (0, 2)];
                        for (ia, ib) in pairs {
                            let (ua, va) = pts[ia];
                            let (ub, vb) = pts[ib];
                            let skip_a = cover_pins.contains(&(ua, va))
                                || (va == mid_v_c && res.grid[ua][va][2] >= bag_top_z - 38.0);
                            let skip_b = cover_pins.contains(&(ub, vb))
                                || (vb == mid_v_c && res.grid[ub][vb][2] >= bag_top_z - 38.0);
                            if skip_a && skip_b {
                                continue;
                            }
                            let in_a = sub(res.grid[ua][va], mul(vn_v[ua][va], ht));
                            let in_b = sub(res.grid[ub][vb], mul(vn_v[ub][vb], ht));
                            let pad_edge = if res.grid[ua][va][2].min(res.grid[ub][vb][2]) >= bag_top_z - 38.0 {
                                0.08
                            } else {
                                0.14
                            };
                            for t in [0.25_f64, 0.5, 0.75] {
                                for mid in [lerp(in_a, in_b, t), lerp(res.grid[ua][va], res.grid[ub][vb], t)] {
                                    if let Some((q, push_dir, _)) = bag_bvh.penetration_depth(mid, pad_edge) {
                                        let delta = sub(add(q, mul(push_dir, pad_edge)), mid);
                                        if !skip_a && dot(delta, vn_v[ua][va]) > 0.0 {
                                            res.grid[ua][va] = add(res.grid[ua][va], mul(delta, 1.0 - t));
                                            moved = true;
                                        }
                                        if !skip_b && dot(delta, vn_v[ub][vb]) > 0.0 {
                                            res.grid[ub][vb] = add(res.grid[ub][vb], mul(delta, t));
                                            moved = true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                for u in 0..nu_c {
                    for v in 0..nv_c {
                        if cover_pins.contains(&(u, v))
                            || (v == mid_v_c && res.grid[u][v][2] >= bag_top_z - 38.0)
                        {
                            continue;
                        }
                        for sign in [-1.0_f64, 1.0_f64] {
                            let fp = add(res.grid[u][v], mul(vn_v[u][v], sign * ht));
                            if let Some((q, push_dir, _)) = bag_bvh.penetration_depth(fp, 0.06) {
                                let delta = sub(add(q, mul(push_dir, 0.06)), fp);
                                res.grid[u][v] = add(res.grid[u][v], delta);
                                moved = true;
                            }
                            let fp2 = add(res.grid[u][v], mul(vn_v[u][v], sign * ht));
                            if fp2[2] < wall_cfg.floor_z + 0.06 {
                                res.grid[u][v][2] += (wall_cfg.floor_z + 0.06) - fp2[2];
                                moved = true;
                            }
                        }
                    }
                }
                if !moved {
                    break;
                }
            }

            res.part = drape_sheet_uv(&cspec.name, cspec.material, &res.grid, uv_final.as_deref(), cspec.thickness)?;
            // 3. Symmetric bag-vertex/triangle vs built cover-shell BVH check:
            // locate the exact cover quad(s) intersecting each bag point via `on_tri`.
            let vn = compute_quad_normals(&res.grid);
            let cover_bvh = ClothMeshBvh::from_parts(std::slice::from_ref(&res.part));
            let cov_bnd = res.part.bounds();
            let mut bag_hits: Vec<(usize, V3, f64)> = Vec::new();
            for (bi, bp) in bag_parts.iter().enumerate() {
                let bb = bp.bounds();
                if bb.0[0] > cov_bnd.1[0] + 1.0 || cov_bnd.0[0] > bb.1[0] + 1.0
                    || bb.0[1] > cov_bnd.1[1] + 1.0 || cov_bnd.0[1] > bb.1[1] + 1.0
                    || bb.0[2] > cov_bnd.1[2] + 1.0 || cov_bnd.0[2] > bb.1[2] + 1.0
                {
                    continue;
                }
                for &bv in &bp.v {
                    if let Some((_, _, pen)) = cover_bvh.penetration_depth(bv, 0.02) {
                        if pen > 0.002 {
                            bag_hits.push((bi, bv, pen + 0.14));
                        }
                    }
                }
                for tri in &bp.t {
                    let [a, b, c] = tri.map(|k| bp.v[k as usize]);
                    for k in 1..=7 {
                        let t = k as f64 / 8.0;
                        for sp in [lerp(a, b, t), lerp(b, c, t), lerp(c, a, t)] {
                            if let Some((_, _, pen)) = cover_bvh.penetration_depth(sp, 0.02) {
                                if pen > 0.002 {
                                    bag_hits.push((bi, sp, pen + 0.14));
                                }
                            }
                        }
                    }
                    let cent = mul(add(a, add(b, c)), 1.0 / 3.0);
                    if let Some((_, _, pen)) = cover_bvh.penetration_depth(cent, 0.02) {
                        if pen > 0.002 {
                            bag_hits.push((bi, cent, pen + 0.14));
                        }
                    }
                }
            }
            if bag_hits.is_empty() {
                break;
            }
            let mut quad_bounds = vec![vec![([0.0; 3], [0.0; 3]); nv_c - 1]; nu_c - 1];
            for u in 0..nu_c - 1 {
                for v in 0..nv_c - 1 {
                    let ps = [res.grid[u][v], res.grid[u + 1][v], res.grid[u + 1][v + 1], res.grid[u][v + 1]];
                    let mut lo = [f64::MAX; 3];
                    let mut hi = [f64::MIN; 3];
                    for p in ps {
                        for k in 0..3 {
                            lo[k] = lo[k].min(p[k] - ht - 2.0);
                            hi[k] = hi[k].max(p[k] + ht + 2.0);
                        }
                    }
                    quad_bounds[u][v] = (lo, hi);
                }
            }
            let mut best_push = vec![vec![([0.0; 3], 0.0_f64); nv_c]; nu_c];
            for (bi, bv, lift) in bag_hits {
                let mut hit_quads: Vec<(usize, usize)> = Vec::new();
                let mut fallback_quad = (0usize, 0usize);
                let mut fallback_d2 = f64::MAX;
                for u in 0..nu_c - 1 {
                    for v in 0..nv_c - 1 {
                        let (lo, hi) = quad_bounds[u][v];
                        if bv[0] < lo[0] || bv[0] > hi[0]
                            || bv[1] < lo[1] || bv[1] > hi[1]
                            || bv[2] < lo[2] || bv[2] > hi[2]
                        {
                            continue;
                        }
                        let p00 = res.grid[u][v];
                        let p10 = res.grid[u + 1][v];
                        let p11 = res.grid[u + 1][v + 1];
                        let p01 = res.grid[u][v + 1];
                        let q0 = on_tri(bv, [p00, p10, p11]);
                        let q1 = on_tri(bv, [p00, p11, p01]);
                        let d2 = dot(sub(bv, q0), sub(bv, q0)).min(dot(sub(bv, q1), sub(bv, q1)));
                        if d2 < fallback_d2 {
                            fallback_d2 = d2;
                            fallback_quad = (u, v);
                        }
                        if d2 <= (ht + 1.2) * (ht + 1.2) {
                            hit_quads.push((u, v));
                        }
                    }
                }
                if hit_quads.is_empty() && fallback_d2 < f64::MAX {
                    hit_quads.push(fallback_quad);
                }
                for (qu, qv) in hit_quads {
                    for u in qu..=qu + 1 {
                        for v in qv..=qv + 1 {
                            if cover_pins.contains(&(u, v))
                                || (v == mid_v_c && res.grid[u][v][2] >= bag_top_z - 38.0)
                            {
                                continue;
                            }
                            let mut push_dir = vn[u][v];
                            if let Some((q_b, n_b, _)) = bag_bvhs[bi].closest_surface(res.grid[u][v], 120.0) {
                                let cand_dir = unit(if dot(sub(res.grid[u][v], q_b), n_b) >= 0.0 {
                                    n_b
                                } else {
                                    sub(res.grid[u][v], q_b)
                                });
                                if dot(cand_dir, vn[u][v]) >= 0.35 {
                                    push_dir = cand_dir;
                                }
                            }
                            let mag = lift;
                            let cand = add(res.grid[u][v], mul(push_dir, mag));
                            if bag_bvh.penetration_depth(cand, 0.04).is_some()
                                && bag_bvh.penetration_depth(add(res.grid[u][v], mul(vn[u][v], mag)), 0.04).is_none()
                            {
                                push_dir = vn[u][v];
                            }
                            if mag > best_push[u][v].1 {
                                best_push[u][v] = (mul(push_dir, mag), mag);
                            }
                        }
                    }
                }
            }
            for u in 0..nu_c {
                for v in 0..nv_c {
                    if best_push[u][v].1 > 0.0 {
                        res.grid[u][v] = add(res.grid[u][v], best_push[u][v].0);
                        if res.grid[u][v][2] < wall_cfg.floor_z + ht + 0.06 {
                            res.grid[u][v][2] = wall_cfg.floor_z + ht + 0.06;
                        }
                    }
                }
            }
            if _outer == 23 {
                for _lpass in 0..12 {
                    let mut moved = false;
                    let vn_fin = compute_quad_normals(&res.grid);
                    for u in 0..nu_c {
                        for v in 0..nv_c {
                            if cover_pins.contains(&(u, v)) {
                                continue;
                            }
                            let is_crown = v == mid_v_c && res.grid[u][v][2] >= bag_top_z - 35.0;
                            let margin = if is_crown { 0.12 } else { 0.35 };
                            for sign in [-1.0_f64, 1.0_f64] {
                                let fp = add(res.grid[u][v], mul(vn_fin[u][v], sign * ht));
                                if let Some((q, raw_dir, pen)) = bag_bvh.penetration_depth(fp, margin) {
                                    let push_dir = if dot(raw_dir, vn_fin[u][v]) > 0.15 {
                                        raw_dir
                                    } else {
                                        vn_fin[u][v]
                                    };
                                    let step = if dot(raw_dir, vn_fin[u][v]) > 0.15 {
                                        sub(add(q, mul(push_dir, margin)), fp)
                                    } else {
                                        mul(vn_fin[u][v], pen.min(margin + 2.0))
                                    };
                                    res.grid[u][v] = add(res.grid[u][v], step);
                                    moved = true;
                                }
                                if fp[2] < wall_cfg.floor_z + margin {
                                    res.grid[u][v][2] += (wall_cfg.floor_z + margin) - fp[2];
                                    moved = true;
                                }
                            }
                        }
                    }
                    if !moved {
                        break;
                    }
                }
                res.part = drape_sheet_uv(&cspec.name, cspec.material, &res.grid, uv_final.as_deref(), cspec.thickness)?;
            }
        }

        // Clear any actual shell-vertex penetrations (> 0.0 mm on `res.part.v`) before boolean guard.
        for _vpass in 0..8 {
            let mut moved = false;
            let total_c = nu_c * nv_c;
            for u in 0..nu_c {
                for v in 0..nv_c {
                    if cover_pins.contains(&(u, v)) {
                        continue;
                    }
                    let tidx = u * nv_c + v;
                    let bidx = total_c + tidx;
                    for &p_shell in &[res.part.v[tidx], res.part.v[bidx]] {
                        if let Some((q, push_dir, pen)) = bag_bvh.penetration_depth(p_shell, 0.0) {
                            let delta = sub(add(q, mul(push_dir, 0.02)), p_shell);
                            let step = if len(delta) > pen { delta } else { mul(push_dir, pen + 0.02) };
                            res.grid[u][v] = add(res.grid[u][v], step);
                            moved = true;
                        }
                        if p_shell[2] < wall_cfg.floor_z {
                            res.grid[u][v][2] += (wall_cfg.floor_z + 0.02) - p_shell[2];
                            moved = true;
                        }
                    }
                }
            }
            if !moved {
                break;
            }
            res.part = drape_sheet_uv(&cspec.name, cspec.material, &res.grid, uv_final.as_deref(), cspec.thickness)?;
        }

        // Coupled boolean-volume + shell-vertex penetration polish (<= 3 rounds):
        // `_bpass` eliminates boolean overlaps > 0.8 mm3, `_fpass` clears any remaining
        // intersections with cross-sectional + end-cap bulk moves, and `_post_vpass` clears
        // residual shell-vertex penetration while guarding overlapping bag volumes <= 1.8 mm3.
        for _polish in 0..3 {
        let mut bpass_stalled = vec![false; bag_parts.len()];
        for _bpass in 0..8 {
            let mut any_improved = false;
            let mut any_remaining = false;
            for (bi, bp) in bag_parts.iter().enumerate() {
                if bpass_stalled[bi] {
                    continue;
                }
                let cov_bnd = res.part.bounds();
                let bb = bp.bounds();
                if bb.0[0] > cov_bnd.1[0] + 0.5 || cov_bnd.0[0] > bb.1[0] + 0.5
                    || bb.0[1] > cov_bnd.1[1] + 0.5 || cov_bnd.0[1] > bb.1[1] + 0.5
                    || bb.0[2] > cov_bnd.1[2] + 0.5 || cov_bnd.0[2] > bb.1[2] + 0.5
                {
                    continue;
                }
                let vol = crate::csg::intersection_volume(&res.part, bp).unwrap_or(0.0);
                if vol <= 0.8 {
                    continue;
                }
                any_remaining = true;
                let vn_cur = compute_quad_normals(&res.grid);
                let mut quad_bounds = vec![vec![([0.0; 3], [0.0; 3]); nv_c - 1]; nu_c - 1];
                for u in 0..nu_c - 1 {
                    for v in 0..nv_c - 1 {
                        let ps = [res.grid[u][v], res.grid[u + 1][v], res.grid[u + 1][v + 1], res.grid[u][v + 1]];
                        let mut lo = [f64::MAX; 3];
                        let mut hi = [f64::MIN; 3];
                        for p in ps {
                            for k in 0..3 {
                                lo[k] = lo[k].min(p[k] - ht - 2.5);
                                hi[k] = hi[k].max(p[k] + ht + 2.5);
                            }
                        }
                        quad_bounds[u][v] = (lo, hi);
                    }
                }
                let mut hit_pts: Vec<(V3, V3, f64)> = Vec::new();
                // 1) Built cover triangle edges, centroids & vertices inside `bag_bvhs[bi]`
                for tri in &res.part.t {
                    let [pa, pb, pc] = tri.map(|k| res.part.v[k as usize]);
                    let t_lo = [
                        pa[0].min(pb[0]).min(pc[0]),
                        pa[1].min(pb[1]).min(pc[1]),
                        pa[2].min(pb[2]).min(pc[2]),
                    ];
                    let t_hi = [
                        pa[0].max(pb[0]).max(pc[0]),
                        pa[1].max(pb[1]).max(pc[1]),
                        pa[2].max(pb[2]).max(pc[2]),
                    ];
                    if t_lo[0] > bb.1[0] + 1.0 || bb.0[0] > t_hi[0] + 1.0
                        || t_lo[1] > bb.1[1] + 1.0 || bb.0[1] > t_hi[1] + 1.0
                        || t_lo[2] > bb.1[2] + 1.0 || bb.0[2] > t_hi[2] + 1.0
                    {
                        continue;
                    }
                    let cent = mul(add(pa, add(pb, pc)), 1.0 / 3.0);
                    if let Some((_, pdir, pen)) = bag_bvhs[bi].penetration_depth(cent, 0.04) {
                        hit_pts.push((cent, pdir, pen + 0.16));
                    }
                    for k in 0..=8 {
                        let t = k as f64 / 8.0;
                        for sp in [lerp(pa, pb, t), lerp(pb, pc, t), lerp(pc, pa, t)] {
                            if let Some((_, pdir, pen)) = bag_bvhs[bi].penetration_depth(sp, 0.04) {
                                hit_pts.push((sp, pdir, pen + 0.16));
                            }
                        }
                    }
                }
                // 2) Bag vertices/edges/centroids inside `res.part`
                let cov_bvh = ClothMeshBvh::from_parts(std::slice::from_ref(&res.part));
                for &bv in &bp.v {
                    if let Some((_, _, pen)) = cov_bvh.penetration_depth(bv, 0.04) {
                        if let Some((_, n_b, _)) = bag_bvhs[bi].closest_surface(bv, 30.0) {
                            hit_pts.push((bv, n_b, pen + 0.16));
                        }
                    }
                }
                for tri in &bp.t {
                    let [a, b, c] = tri.map(|k| bp.v[k as usize]);
                    let t_lo = [
                        a[0].min(b[0]).min(c[0]),
                        a[1].min(b[1]).min(c[1]),
                        a[2].min(b[2]).min(c[2]),
                    ];
                    let t_hi = [
                        a[0].max(b[0]).max(c[0]),
                        a[1].max(b[1]).max(c[1]),
                        a[2].max(b[2]).max(c[2]),
                    ];
                    if t_lo[0] > cov_bnd.1[0] + 1.0 || cov_bnd.0[0] > t_hi[0] + 1.0
                        || t_lo[1] > cov_bnd.1[1] + 1.0 || cov_bnd.0[1] > t_hi[1] + 1.0
                        || t_lo[2] > cov_bnd.1[2] + 1.0 || cov_bnd.0[2] > t_hi[2] + 1.0
                    {
                        continue;
                    }
                    let cent = mul(add(a, add(b, c)), 1.0 / 3.0);
                    if let Some((_, _, pen)) = cov_bvh.penetration_depth(cent, 0.04) {
                        if let Some((_, n_b, _)) = bag_bvhs[bi].closest_surface(cent, 30.0) {
                            hit_pts.push((cent, n_b, pen + 0.16));
                        }
                    }
                    for k in 1..=7 {
                        let t = k as f64 / 8.0;
                        for sp in [lerp(a, b, t), lerp(b, c, t), lerp(c, a, t)] {
                            if let Some((_, _, pen)) = cov_bvh.penetration_depth(sp, 0.04) {
                                if let Some((_, n_b, _)) = bag_bvhs[bi].closest_surface(sp, 30.0) {
                                    hit_pts.push((sp, n_b, pen + 0.16));
                                }
                            }
                        }
                    }
                }
                if hit_pts.is_empty() && vol > 1.5 {
                    let bary_wts: [(f64, f64, f64); 4] = [
                        (0.5, 0.25, 0.25),
                        (0.25, 0.5, 0.25),
                        (0.25, 0.25, 0.5),
                        (0.33, 0.33, 0.34),
                    ];
                    for tri in &res.part.t {
                        let [pa, pb, pc] = tri.map(|k| res.part.v[k as usize]);
                        let t_lo = [pa[0].min(pb[0]).min(pc[0]), pa[1].min(pb[1]).min(pc[1]), pa[2].min(pb[2]).min(pc[2])];
                        let t_hi = [pa[0].max(pb[0]).max(pc[0]), pa[1].max(pb[1]).max(pc[1]), pa[2].max(pb[2]).max(pc[2])];
                        if t_lo[0] > bb.1[0] + 1.0 || bb.0[0] > t_hi[0] + 1.0
                            || t_lo[1] > bb.1[1] + 1.0 || bb.0[1] > t_hi[1] + 1.0
                            || t_lo[2] > bb.1[2] + 1.0 || bb.0[2] > t_hi[2] + 1.0
                        {
                            continue;
                        }
                        for (wa, wb, wc) in bary_wts {
                            let sp = add(mul(pa, wa), add(mul(pb, wb), mul(pc, wc)));
                            if let Some((_, pdir, pen)) = bag_bvhs[bi].penetration_depth(sp, 0.04) {
                                hit_pts.push((sp, pdir, pen + 0.16));
                            }
                        }
                    }
                    for tri in &bp.t {
                        let [a, b, c] = tri.map(|k| bp.v[k as usize]);
                        let t_lo = [a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1]), a[2].min(b[2]).min(c[2])];
                        let t_hi = [a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1]), a[2].max(b[2]).max(c[2])];
                        if t_lo[0] > cov_bnd.1[0] + 1.0 || cov_bnd.0[0] > t_hi[0] + 1.0
                            || t_lo[1] > cov_bnd.1[1] + 1.0 || cov_bnd.0[1] > t_hi[1] + 1.0
                            || t_lo[2] > cov_bnd.1[2] + 1.0 || cov_bnd.0[2] > t_hi[2] + 1.0
                        {
                            continue;
                        }
                        for (wa, wb, wc) in bary_wts {
                            let sp = add(mul(a, wa), add(mul(b, wb), mul(c, wc)));
                            if let Some((_, _, pen)) = cov_bvh.penetration_depth(sp, 0.04) {
                                if let Some((_, n_b, _)) = bag_bvhs[bi].closest_surface(sp, 30.0) {
                                    hit_pts.push((sp, n_b, pen + 0.16));
                                }
                            }
                        }
                    }
                }
                let mut best_push = vec![vec![([0.0; 3], 0.0_f64); nv_c]; nu_c];
                let mut best_push_vn = vec![vec![([0.0; 3], 0.0_f64); nv_c]; nu_c];
                let mut any_lifted = false;
                for &(hp, pdir, mag) in &hit_pts {
                    let mut hit_q: Vec<(usize, usize)> = Vec::new();
                    let mut best_q = (0usize, 0usize);
                    let mut best_d2 = f64::MAX;
                    for u in 0..nu_c - 1 {
                        for v in 0..nv_c - 1 {
                            let (lo, hi) = quad_bounds[u][v];
                            if hp[0] < lo[0] || hp[0] > hi[0]
                                || hp[1] < lo[1] || hp[1] > hi[1]
                                || hp[2] < lo[2] || hp[2] > hi[2]
                            {
                                continue;
                            }
                            let p00 = res.grid[u][v];
                            let p10 = res.grid[u + 1][v];
                            let p11 = res.grid[u + 1][v + 1];
                            let p01 = res.grid[u][v + 1];
                            let q0 = on_tri(hp, [p00, p10, p11]);
                            let q1 = on_tri(hp, [p00, p11, p01]);
                            let d2 = dot(sub(hp, q0), sub(hp, q0)).min(dot(sub(hp, q1), sub(hp, q1)));
                            if d2 < best_d2 {
                                best_d2 = d2;
                                best_q = (u, v);
                            }
                            if d2 <= (ht + 1.8) * (ht + 1.8) {
                                hit_q.push((u, v));
                            }
                        }
                    }
                    if hit_q.is_empty() && best_d2 < f64::MAX {
                        hit_q.push(best_q);
                    }
                    for (qu, qv) in hit_q {
                        for u in qu..=qu + 1 {
                            for v in qv..=qv + 1 {
                                if cover_pins.contains(&(u, v)) {
                                    continue;
                                }
                                let push_mag = (mag * 1.1).max(0.35);
                                let clamp_dir_mag = |dir: V3| -> f64 {
                                    if v == mid_v_c && res.grid[u][v][2] >= bag_top_z - 38.0 {
                                        let d0 = bag_bvh
                                            .closest_surface(res.grid[u][v], 250.0)
                                            .map(|(_, _, d)| d - ht)
                                            .unwrap_or(1.97);
                                        let headroom = (1.97 - d0).max(0.0);
                                        let eff = push_mag.min(headroom);
                                        if eff <= 1e-4 {
                                            return 0.0;
                                        }
                                        let cand = add(res.grid[u][v], mul(dir, eff));
                                        let d1 = bag_bvh
                                            .closest_surface(cand, 250.0)
                                            .map(|(_, _, d)| d - ht)
                                            .unwrap_or(999.0);
                                        if d1 <= 1.98 { eff } else { 0.0 }
                                    } else {
                                        push_mag
                                    }
                                };
                                let m_pdir = clamp_dir_mag(pdir);
                                if m_pdir > best_push[u][v].1 {
                                    best_push[u][v] = (mul(pdir, m_pdir), m_pdir);
                                    any_lifted = true;
                                }
                                let m_vn = clamp_dir_mag(vn_cur[u][v]);
                                if m_vn > best_push_vn[u][v].1 {
                                    best_push_vn[u][v] = (mul(vn_cur[u][v], m_vn), m_vn);
                                    any_lifted = true;
                                }
                            }
                        }
                    }
                }
                if !any_lifted {
                    continue;
                }
                let saved_grid = res.grid.clone();
                let saved_part = res.part.clone();
                let mut accepted = false;
                'try_push: for push_field in [&best_push, &best_push_vn] {
                    for scale in [1.0_f64, 0.5, 0.25, 0.1, 0.04] {
                        res.grid = saved_grid.clone();
                        for u in 0..nu_c {
                            for v in 0..nv_c {
                                if push_field[u][v].1 > 0.0 {
                                    res.grid[u][v] = add(res.grid[u][v], mul(push_field[u][v].0, scale));
                                    if res.grid[u][v][2] < wall_cfg.floor_z + ht + 0.06 {
                                        res.grid[u][v][2] = wall_cfg.floor_z + ht + 0.06;
                                    }
                                }
                            }
                        }
                        let cand_part = drape_sheet_uv(&cspec.name, cspec.material, &res.grid, uv_final.as_deref(), cspec.thickness)?;
                        let new_vol = crate::csg::intersection_volume(&cand_part, bp).unwrap_or(0.0);
                        if new_vol < vol - 1e-4 {
                            res.part = cand_part;
                            accepted = true;
                            any_improved = true;
                            for (bj, bjp) in bag_parts.iter().enumerate() {
                                let bjb = bjp.bounds();
                                if bjb.0[0] <= bb.1[0] + 250.0 && bb.0[0] <= bjb.1[0] + 250.0
                                    && bjb.0[1] <= bb.1[1] + 250.0 && bb.0[1] <= bjb.1[1] + 250.0
                                {
                                    bpass_stalled[bj] = false;
                                }
                            }
                            break 'try_push;
                        }
                    }
                }
                if !accepted {
                    res.grid = saved_grid;
                    res.part = saved_part;
                    bpass_stalled[bi] = true;
                }
            }
            if !any_remaining || !any_improved {
                break;
            }
        }

        // Post-`_bpass` surgical cleanup (<= 8 passes) for any residual bag > 0.8 mm3
        // where normal `_bpass` exited early (e.g. edge-edge crossings or multi-vertex rejection).
        let mut bag_vols: Vec<f64> = bag_parts
            .iter()
            .map(|bp| {
                let cov_bnd = res.part.bounds();
                let bb = bp.bounds();
                if bb.0[0] > cov_bnd.1[0] + 0.5 || cov_bnd.0[0] > bb.1[0] + 0.5
                    || bb.0[1] > cov_bnd.1[1] + 0.5 || cov_bnd.0[1] > bb.1[1] + 0.5
                    || bb.0[2] > cov_bnd.1[2] + 0.5 || cov_bnd.0[2] > bb.1[2] + 0.5
                {
                    0.0
                } else {
                    crate::csg::intersection_volume(&res.part, bp).unwrap_or(0.0)
                }
            })
            .collect();
        let mut fpass_stalled = vec![false; bag_parts.len()];
        for _fpass in 0..8 {
            let mut any_f_improved = false;
            for (bi, bp) in bag_parts.iter().enumerate() {
                if fpass_stalled[bi] {
                    continue;
                }
                let cov_bnd = res.part.bounds();
                let bb = bp.bounds();
                if bb.0[0] > cov_bnd.1[0] + 0.5 || cov_bnd.0[0] > bb.1[0] + 0.5
                    || bb.0[1] > cov_bnd.1[1] + 0.5 || cov_bnd.0[1] > bb.1[1] + 0.5
                    || bb.0[2] > cov_bnd.1[2] + 0.5 || cov_bnd.0[2] > bb.1[2] + 0.5
                {
                    bag_vols[bi] = 0.0;
                    continue;
                }
                let vol = crate::csg::intersection_volume(&res.part, bp).unwrap_or(0.0);
                bag_vols[bi] = vol;
                if vol <= 0.8 {
                    continue;
                }
                {
                    let total_c = nu_c * nv_c;
                    let pad_tri = ht + 1.5;
                    let mut bp_tris: Vec<([V3; 3], V3, V3)> = Vec::new();
                    for tri in &bp.t {
                        let pts = tri.map(|k| bp.v[k as usize]);
                        let lo = [
                            pts[0][0].min(pts[1][0]).min(pts[2][0]),
                            pts[0][1].min(pts[1][1]).min(pts[2][1]),
                            pts[0][2].min(pts[1][2]).min(pts[2][2]),
                        ];
                        let hi = [
                            pts[0][0].max(pts[1][0]).max(pts[2][0]),
                            pts[0][1].max(pts[1][1]).max(pts[2][1]),
                            pts[0][2].max(pts[1][2]).max(pts[2][2]),
                        ];
                        if lo[0] <= cov_bnd.1[0] + pad_tri && cov_bnd.0[0] <= hi[0] + pad_tri
                            && lo[1] <= cov_bnd.1[1] + pad_tri && cov_bnd.0[1] <= hi[1] + pad_tri
                            && lo[2] <= cov_bnd.1[2] + pad_tri && cov_bnd.0[2] <= hi[2] + pad_tri
                        {
                            bp_tris.push((pts, lo, hi));
                        }
                    }

                    let mut all_hit_verts: BTreeSet<(usize, usize)> = BTreeSet::new();
                    let mut cand_map: BTreeMap<(usize, usize), (u8, f64)> = BTreeMap::new();
                    let mut raw_edges: BTreeMap<((usize, usize), (usize, usize)), (u8, f64)> = BTreeMap::new();
                    for tri in &res.part.t {
                        let tri_pts = tri.map(|k| res.part.v[k as usize]);
                        let t_lo = [
                            tri_pts[0][0].min(tri_pts[1][0]).min(tri_pts[2][0]),
                            tri_pts[0][1].min(tri_pts[1][1]).min(tri_pts[2][1]),
                            tri_pts[0][2].min(tri_pts[1][2]).min(tri_pts[2][2]),
                        ];
                        let t_hi = [
                            tri_pts[0][0].max(tri_pts[1][0]).max(tri_pts[2][0]),
                            tri_pts[0][1].max(tri_pts[1][1]).max(tri_pts[2][1]),
                            tri_pts[0][2].max(tri_pts[1][2]).max(tri_pts[2][2]),
                        ];
                        if t_lo[0] > bb.1[0] + pad_tri || bb.0[0] > t_hi[0] + pad_tri
                            || t_lo[1] > bb.1[1] + pad_tri || bb.0[1] > t_hi[1] + pad_tri
                            || t_lo[2] > bb.1[2] + pad_tri || bb.0[2] > t_hi[2] + pad_tri
                        {
                            continue;
                        }
                        let mut crosses = false;
                        for &(btri, blo, bhi) in &bp_tris {
                            if t_lo[0] > bhi[0] + 0.05 || blo[0] > t_hi[0] + 0.05
                                || t_lo[1] > bhi[1] + 0.05 || blo[1] > t_hi[1] + 0.05
                                || t_lo[2] > bhi[2] + 0.05 || blo[2] > t_hi[2] + 0.05
                            {
                                continue;
                            }
                            for k in 0..3 {
                                let d1 = sub(tri_pts[(k + 1) % 3], tri_pts[k]);
                                if hit(tri_pts[k], d1, btri).is_some_and(|x| (-1e-4..=1.0 + 1e-4).contains(&x)) {
                                    crosses = true;
                                    break;
                                }
                                let d2 = sub(btri[(k + 1) % 3], btri[k]);
                                if hit(btri[k], d2, tri_pts).is_some_and(|x| (-1e-4..=1.0 + 1e-4).contains(&x)) {
                                    crosses = true;
                                    break;
                                }
                            }
                            if crosses {
                                break;
                            }
                        }
                        let cent = mul(add(tri_pts[0], add(tri_pts[1], tri_pts[2])), 1.0 / 3.0);
                        let tri_pen = crosses
                            || [
                                tri_pts[0],
                                tri_pts[1],
                                tri_pts[2],
                                lerp(tri_pts[0], tri_pts[1], 0.5),
                                lerp(tri_pts[1], tri_pts[2], 0.5),
                                lerp(tri_pts[2], tri_pts[0], 0.5),
                                cent,
                            ]
                            .iter()
                            .any(|&pt| bag_bvhs[bi].penetration_depth(pt, 0.04).is_some());
                        let near = tri_pen
                            || [tri_pts[0], tri_pts[1], tri_pts[2], cent].iter().any(|&pt| {
                                bag_bvhs[bi].closest_surface(pt, ht + 1.5).is_some()
                            });
                        if !near {
                            continue;
                        }
                        let base_rank = if crosses { 1u8 } else { 2u8 };
                        let mut tri_uvs: Vec<(usize, usize)> = Vec::with_capacity(3);
                        for &vi in tri {
                            let g_idx = (vi as usize) % total_c;
                            let u = g_idx / nv_c;
                            let v = g_idx % nv_c;
                            if cover_pins.contains(&(u, v)) {
                                continue;
                            }
                            if tri_pen {
                                all_hit_verts.insert((u, v));
                            }
                            let tidx = g_idx;
                            let bidx = total_c + g_idx;
                            let max_pen = [res.part.v[bidx], res.part.v[tidx], res.grid[u][v]]
                                .iter()
                                .filter_map(|&pt| bag_bvhs[bi].penetration_depth(pt, 0.0).map(|(_, _, pen)| pen))
                                .fold(0.0_f64, f64::max);
                            let (rank, sort_key) = if max_pen > 0.0 {
                                (0u8, -max_pen)
                            } else {
                                let dist = bag_bvhs[bi]
                                    .closest_surface(res.part.v[bidx], 250.0)
                                    .map(|(_, _, d)| d)
                                    .unwrap_or(999.0);
                                (base_rank, dist)
                            };
                            cand_map
                                .entry((u, v))
                                .and_modify(|e| {
                                    if (rank, sort_key) < *e {
                                        *e = (rank, sort_key);
                                    }
                                })
                                .or_insert((rank, sort_key));
                            if !tri_uvs.contains(&(u, v)) {
                                tri_uvs.push((u, v));
                            }
                        }
                        for a_i in 0..tri_uvs.len() {
                            for b_i in (a_i + 1)..tri_uvs.len() {
                                let p1 = tri_uvs[a_i];
                                let p2 = tri_uvs[b_i];
                                if p1.0.abs_diff(p2.0) <= 1 && p1.1.abs_diff(p2.1) <= 1 {
                                    let key = if p1 < p2 { (p1, p2) } else { (p2, p1) };
                                    let (r0, k0) = cand_map[&key.0];
                                    let (r1, k1) = cand_map[&key.1];
                                    let erank = r0.min(r1);
                                    let ed = k0 + k1;
                                    raw_edges
                                        .entry(key)
                                        .and_modify(|e| {
                                            if (erank, ed) < *e {
                                                *e = (erank, ed);
                                            }
                                        })
                                        .or_insert((erank, ed));
                                }
                            }
                        }
                    }

                    // Symmetric check: bag vertices inside `cov_bvh` -> collect enclosing unpinned quad corners
                    let cov_bvh = ClothMeshBvh::from_parts(std::slice::from_ref(&res.part));
                    let mut quad_bounds = vec![vec![([0.0; 3], [0.0; 3]); nv_c - 1]; nu_c - 1];
                    for u in 0..nu_c - 1 {
                        for v in 0..nv_c - 1 {
                            let ps = [res.grid[u][v], res.grid[u + 1][v], res.grid[u + 1][v + 1], res.grid[u][v + 1]];
                            let mut lo = [f64::MAX; 3];
                            let mut hi = [f64::MIN; 3];
                            for p in ps {
                                for k in 0..3 {
                                    lo[k] = lo[k].min(p[k] - ht - 2.5);
                                    hi[k] = hi[k].max(p[k] + ht + 2.5);
                                }
                            }
                            quad_bounds[u][v] = (lo, hi);
                        }
                    }
                    for &bv in &bp.v {
                        if cov_bvh.penetration_depth(bv, 0.04).is_some() {
                            for u in 0..nu_c - 1 {
                                for v in 0..nv_c - 1 {
                                    let (lo, hi) = quad_bounds[u][v];
                                    if bv[0] < lo[0] || bv[0] > hi[0]
                                        || bv[1] < lo[1] || bv[1] > hi[1]
                                        || bv[2] < lo[2] || bv[2] > hi[2]
                                    {
                                        continue;
                                    }
                                    let p00 = res.grid[u][v];
                                    let p10 = res.grid[u + 1][v];
                                    let p11 = res.grid[u + 1][v + 1];
                                    let p01 = res.grid[u][v + 1];
                                    let q0 = on_tri(bv, [p00, p10, p11]);
                                    let q1 = on_tri(bv, [p00, p11, p01]);
                                    let d2 = dot(sub(bv, q0), sub(bv, q0)).min(dot(sub(bv, q1), sub(bv, q1)));
                                    if d2 <= (ht + 2.5) * (ht + 2.5) {
                                        for cu in u..=u + 1 {
                                            for cv in v..=v + 1 {
                                                if !cover_pins.contains(&(cu, cv)) {
                                                    all_hit_verts.insert((cu, cv));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let mut ranked_verts: Vec<((usize, usize), (u8, f64))> = cand_map.into_iter().collect();
                    ranked_verts.sort_by(|a, b| a.1.0.cmp(&b.1.0).then_with(|| a.1.1.total_cmp(&b.1.1)));
                    ranked_verts.truncate(if vol > 25.0 { 36 } else { 20 });
                    let local_verts: Vec<(usize, usize)> = ranked_verts.iter().map(|&(uv, _)| uv).collect();

                    let mut ranked_edges: Vec<(((usize, usize), (usize, usize)), (u8, f64))> = raw_edges
                        .into_iter()
                        .filter(|&(k, _)| local_verts.contains(&k.0) && local_verts.contains(&k.1))
                        .collect();
                    ranked_edges.sort_by(|a, b| a.1.0.cmp(&b.1.0).then_with(|| a.1.1.total_cmp(&b.1.1)));
                    let local_edges: Vec<((usize, usize), (usize, usize))> =
                        ranked_edges.into_iter().map(|(k, _)| k).collect();

                    let try_nudge_verts = |cur_grid: &[Vec<V3>],
                                           cur_part: &Part,
                                           cur_vn: &[Vec<V3>],
                                           cur_bi_vol: f64,
                                           cur_bag_vols: &[f64],
                                           moves: &[(usize, usize, V3, f64)]|
                     -> Result<Option<(Vec<Vec<V3>>, Part, f64, Vec<(usize, f64)>)>, String> {
                        let mut cand_grid = cur_grid.to_vec();
                        let mut moved_uvs: Vec<(usize, usize)> = Vec::new();
                        for &(u, v, dir, mag) in moves {
                            let p = cur_grid[u][v];
                            let mut eff = mag;
                            if v == mid_v_c && p[2] >= bag_top_z - 38.0 {
                                let d0 = bag_bvh
                                    .closest_surface(p, 250.0)
                                    .map(|(_, _, d)| {
                                        if bag_bvh.holds(p) { -d - ht } else { d - ht }
                                    })
                                    .unwrap_or(1.97);
                                eff = eff.min((1.97 - d0).max(0.0));
                                if eff <= 1e-4 {
                                    continue;
                                }
                                let probe = add(p, mul(dir, eff));
                                let d1 = bag_bvh
                                    .closest_surface(probe, 250.0)
                                    .map(|(_, _, d)| {
                                        if bag_bvh.holds(probe) { -d - ht } else { d - ht }
                                    })
                                    .unwrap_or(999.0);
                                if d1 > 1.98 {
                                    continue;
                                }
                            }
                            let mut cand = add(p, mul(dir, eff));
                            if cand[2] < wall_cfg.floor_z + ht + 0.06 {
                                cand[2] = wall_cfg.floor_z + ht + 0.06;
                            }
                            let fp0 = sub(p, mul(cur_vn[u][v], ht));
                            let pen0 = bag_bvh.penetration_depth(fp0, 0.0).map(|(_, _, x)| x).unwrap_or(0.0);
                            let fp1 = sub(cand, mul(cur_vn[u][v], ht));
                            let pen1 = bag_bvh.penetration_depth(fp1, 0.0).map(|(_, _, x)| x).unwrap_or(0.0);
                            if pen1 > pen0 + 0.35 {
                                continue;
                            }
                            cand_grid[u][v] = cand;
                            moved_uvs.push((u, v));
                        }
                        if moved_uvs.is_empty() {
                            return Ok(None);
                        }
                        let cand_part = drape_sheet_uv(&cspec.name, cspec.material, &cand_grid, uv_final.as_deref(), cspec.thickness)?;
                        for &(u, v) in &moved_uvs {
                            let tidx = u * nv_c + v;
                            let bidx = total_c + tidx;
                            for idx in [bidx, tidx] {
                                let p0 = bag_bvh.penetration_depth(cur_part.v[idx], 0.0).map(|(_, _, x)| x).unwrap_or(0.0);
                                let p1 = bag_bvh.penetration_depth(cand_part.v[idx], 0.0).map(|(_, _, x)| x).unwrap_or(0.0);
                                if p1 > p0 + 0.35 {
                                    return Ok(None);
                                }
                            }
                        }
                        let new_vol = crate::csg::intersection_volume(&cand_part, bp).unwrap_or(0.0);
                        if new_vol >= cur_bi_vol - 1e-4 {
                            return Ok(None);
                        }
                        let mut patch_lo = [f64::MAX; 3];
                        let mut patch_hi = [f64::MIN; 3];
                        for &(mu, mv) in &moved_uvs {
                            for du in mu.saturating_sub(1)..=(mu + 1).min(nu_c - 1) {
                                for dv in mv.saturating_sub(1)..=(mv + 1).min(nv_c - 1) {
                                    for pt in [cur_grid[du][dv], cand_grid[du][dv]] {
                                        for k in 0..3 {
                                            patch_lo[k] = patch_lo[k].min(pt[k] - ht - 1.5);
                                            patch_hi[k] = patch_hi[k].max(pt[k] + ht + 1.5);
                                        }
                                    }
                                }
                            }
                        }
                        let mut checked_nb = 0usize;
                        let mut nb_updates: Vec<(usize, f64)> = Vec::new();
                        for (bj, bjp) in bag_parts.iter().enumerate().rev() {
                            if bj == bi {
                                continue;
                            }
                            let bjb = bjp.bounds();
                            if bjb.0[0] > patch_hi[0] || patch_lo[0] > bjb.1[0]
                                || bjb.0[1] > patch_hi[1] || patch_lo[1] > bjb.1[1]
                                || bjb.0[2] > patch_hi[2] || patch_lo[2] > bjb.1[2]
                            {
                                continue;
                            }
                            checked_nb += 1;
                            if checked_nb > 8 {
                                break;
                            }
                            let old_j = cur_bag_vols[bj];
                            let new_j = crate::csg::intersection_volume(&cand_part, bjp).unwrap_or(0.0);
                            if (old_j <= 1.8 && new_j > 1.8)
                                || (old_j > 1.8 && new_j > old_j * 1.25 + 10.0)
                                || (new_j + new_vol > old_j + cur_bi_vol + 1e-4)
                            {
                                return Ok(None);
                            }
                            nb_updates.push((bj, new_j));
                        }
                        Ok(Some((cand_grid, cand_part, new_vol, nb_updates)))
                    };

                    let mut cur_vol = vol;
                    let mut cur_vn = compute_quad_normals(&res.grid);
                    let dir_away = |grid: &[Vec<V3>], vn: &[Vec<V3>], u: usize, v: usize| -> V3 {
                        let p = grid[u][v];
                        bag_bvhs[bi]
                            .closest_surface(p, 80.0)
                            .map(|(qb, nb, d)| {
                                if bag_bvhs[bi].holds(p) || d <= 1e-4 {
                                    nb
                                } else {
                                    unit(sub(p, qb))
                                }
                            })
                            .unwrap_or(vn[u][v])
                    };
                    let dir_away_safe = |grid: &[Vec<V3>], vn: &[Vec<V3>], u: usize, v: usize, non_down: bool| -> V3 {
                        let p = grid[u][v];
                        let d0 = dir_away(grid, vn, u, v);
                        let mut d = d0;
                        if non_down && d[2] < 0.0 {
                            d[2] = 0.0;
                        }
                        let mut bisector_sum = d0;
                        for (bj, bjp) in bag_parts.iter().enumerate() {
                            if bj == bi {
                                continue;
                            }
                            let bjb = bjp.bounds();
                            if p[0] < bjb.0[0] - 28.0 || p[0] > bjb.1[0] + 28.0
                                || p[1] < bjb.0[1] - 28.0 || p[1] > bjb.1[1] + 28.0
                                || p[2] < bjb.0[2] - 28.0 || p[2] > bjb.1[2] + 28.0
                            {
                                continue;
                            }
                            if let Some((qj, nj, dj)) = bag_bvhs[bj].closest_surface(p, 28.0) {
                                let n_away_j = if bag_bvhs[bj].holds(p) || dj <= 1e-4 {
                                    nj
                                } else {
                                    unit(sub(p, qj))
                                };
                                bisector_sum = add(bisector_sum, n_away_j);
                                let dp = dot(d, n_away_j);
                                if dp < 0.0 {
                                    d = sub(d, mul(n_away_j, dp));
                                }
                            }
                        }
                        if non_down && d[2] < 0.0 {
                            d[2] = 0.0;
                        }
                        if len(d) > 0.12 {
                            unit(d)
                        } else if len(bisector_sum) > 0.12 {
                            let mut b = unit(bisector_sum);
                            if non_down && b[2] < 0.0 {
                                b[2] = 0.0;
                                if len(b) > 0.12 {
                                    b = unit(b);
                                } else {
                                    b = [0.0, 0.0, 1.0];
                                }
                            }
                            b
                        } else {
                            [0.0, 0.0, 1.0]
                        }
                    };

                    // 1) Cross-sectional + seam-aware bulk step over ALL unpinned enclosing quad corners `(u, v)`
                    // (with deduplicated fallbacks to `rank <= 1` and top-12 deepest vertices):
                    // tries seam-safe `dir_away` (clamped non-downward and projected away from adjacent
                    // lower/neighbor bags `bj != bi`), cross-sectional perpendicular directions, and raw
                    // `dir_away` / `cur_vn`.
                    if !all_hit_verts.is_empty() {
                        let hit_all: Vec<(usize, usize)> = all_hit_verts.iter().copied().collect();
                        let hit_core: Vec<(usize, usize)> = ranked_verts
                            .iter()
                            .filter(|(_, (r, _))| *r <= 1)
                            .map(|&(uv, _)| uv)
                            .collect();
                        let hit_top12: Vec<(usize, usize)> = ranked_verts
                            .iter()
                            .take(12)
                            .map(|&(uv, _)| uv)
                            .collect();
                        let mut subsets: Vec<&[(usize, usize)]> = Vec::with_capacity(3);
                        subsets.push(&hit_all);
                        if !hit_core.is_empty() && hit_core.len() != hit_all.len() {
                            subsets.push(&hit_core);
                        }
                        if !hit_top12.is_empty()
                            && hit_top12.len() != hit_all.len()
                            && hit_top12.len() != hit_core.len()
                        {
                            subsets.push(&hit_top12);
                        }
                        let proj_perp = |u: usize, v: usize, mode: u8| -> V3 {
                            let p = res.grid[u][v];
                            if v == mid_v_c && p[2] >= bag_top_z - 35.0 {
                                return [0.0, 0.0, 1.0];
                            }
                            let u_prev = u.saturating_sub(1);
                            let u_next = (u + 1).min(nu_c - 1);
                            let t_u_raw = sub(res.grid[u_next][mid_v_c], res.grid[u_prev][mid_v_c]);
                            let t_u_xy = {
                                let h = [t_u_raw[0], t_u_raw[1], 0.0];
                                if len(h) > 1e-6 { unit(h) } else { [1.0, 0.0, 0.0] }
                            };
                            let p_spine = res.grid[u][mid_v_c];
                            let lat_raw = [p[0] - p_spine[0], p[1] - p_spine[1], 0.0];
                            let lat_perp = sub(lat_raw, mul(t_u_xy, dot(lat_raw, t_u_xy)));
                            let l_lat = len(lat_perp);
                            let lat_def = if l_lat > 1e-4 {
                                unit(add(lat_perp, [0.0, 0.0, 0.45 * l_lat]))
                            } else {
                                [0.0, 0.0, 1.0]
                            };
                            match mode {
                                0 => dir_away_safe(&res.grid, &cur_vn, u, v, true),
                                1 => dir_away_safe(&res.grid, &cur_vn, u, v, false),
                                2 => {
                                    let raw = dir_away(&res.grid, &cur_vn, u, v);
                                    let mut d = sub(raw, mul(t_u_xy, dot(raw, t_u_xy)));
                                    if d[2] < 0.0 { d[2] = 0.0; }
                                    if len(d) > 0.1 { unit(d) } else { lat_def }
                                }
                                3 => {
                                    let raw = cur_vn[u][v];
                                    let mut d = sub(raw, mul(t_u_xy, dot(raw, t_u_xy)));
                                    if d[2] < 0.0 { d[2] = 0.0; }
                                    if len(d) > 0.1 { unit(d) } else { lat_def }
                                }
                                4 => dir_away(&res.grid, &cur_vn, u, v),
                                _ => cur_vn[u][v],
                            }
                        };
                        'bulk_done: for subset in subsets {
                            for mode in 0u8..=5u8 {
                                let cross_dirs: Vec<(usize, usize, V3)> = subset
                                    .iter()
                                    .map(|&(u, v)| (u, v, proj_perp(u, v, mode)))
                                    .collect();
                                for &scale in &[15.0_f64, 10.0, 5.0, 2.5, 1.2, 0.5, 0.2] {
                                    let mut cand_grid = res.grid.clone();
                                    let mut moved_uvs: Vec<(usize, usize)> = Vec::new();
                                    for &(u, v, dir) in &cross_dirs {
                                        let p = res.grid[u][v];
                                        let mut eff = scale;
                                        if v == mid_v_c && p[2] >= bag_top_z - 35.0 {
                                            let d0 = bag_bvh
                                                .closest_surface(p, 250.0)
                                                .map(|(_, _, d)| if bag_bvh.holds(p) { -d - ht } else { d - ht })
                                                .unwrap_or(1.97);
                                            eff = eff.min((1.97 - d0).max(0.0));
                                            if eff <= 1e-4 {
                                                continue;
                                            }
                                            let probe = add(p, mul(dir, eff));
                                            let d1 = bag_bvh
                                                .closest_surface(probe, 250.0)
                                                .map(|(_, _, d)| if bag_bvh.holds(probe) { -d - ht } else { d - ht })
                                                .unwrap_or(999.0);
                                            if d1 > 1.97 {
                                                continue;
                                            }
                                        }
                                        let mut cand = add(p, mul(dir, eff));
                                        if cand[2] < wall_cfg.floor_z + ht + 0.06 {
                                            cand[2] = wall_cfg.floor_z + ht + 0.06;
                                        }
                                        cand_grid[u][v] = cand;
                                        moved_uvs.push((u, v));
                                    }
                                    if moved_uvs.is_empty() {
                                        continue;
                                    }
                                    let cand_part = drape_sheet_uv(&cspec.name, cspec.material, &cand_grid, uv_final.as_deref(), cspec.thickness)?;
                                    let new_vol = crate::csg::intersection_volume(&cand_part, bp).unwrap_or(0.0);
                                    if new_vol >= cur_vol - 1e-4 {
                                        continue;
                                    }
                                    let mut patch_lo = [f64::MAX; 3];
                                    let mut patch_hi = [f64::MIN; 3];
                                    for &(mu, mv) in &moved_uvs {
                                        for du in mu.saturating_sub(1)..=(mu + 1).min(nu_c - 1) {
                                            for dv in mv.saturating_sub(1)..=(mv + 1).min(nv_c - 1) {
                                                for pt in [res.grid[du][dv], cand_grid[du][dv]] {
                                                    for k in 0..3 {
                                                        patch_lo[k] = patch_lo[k].min(pt[k] - ht - 1.5);
                                                        patch_hi[k] = patch_hi[k].max(pt[k] + ht + 1.5);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    let mut nb_ok = true;
                                    let mut old_sum = cur_vol;
                                    let mut new_sum = new_vol;
                                    let mut nb_updates: Vec<(usize, f64)> = Vec::new();
                                    for (bj, bjp) in bag_parts.iter().enumerate() {
                                        if bj == bi {
                                            continue;
                                        }
                                        let bjb = bjp.bounds();
                                        if bjb.0[0] > patch_hi[0] || patch_lo[0] > bjb.1[0]
                                            || bjb.0[1] > patch_hi[1] || patch_lo[1] > bjb.1[1]
                                            || bjb.0[2] > patch_hi[2] || patch_lo[2] > bjb.1[2]
                                        {
                                            continue;
                                        }
                                        let old_j = bag_vols[bj];
                                        let new_j = crate::csg::intersection_volume(&cand_part, bjp).unwrap_or(0.0);
                                        if (old_j <= 1.8 && new_j > 1.8)
                                            || (old_j > 1.8 && new_j > old_j * 1.25 + 10.0)
                                        {
                                            nb_ok = false;
                                            break;
                                        }
                                        old_sum += old_j;
                                        new_sum += new_j;
                                        nb_updates.push((bj, new_j));
                                    }
                                    if nb_ok && new_sum < old_sum - 1e-4 {
                                        res.grid = cand_grid;
                                        res.part = cand_part;
                                        cur_vol = new_vol;
                                        bag_vols[bi] = new_vol;
                                        for (bj, nj) in nb_updates {
                                            if (nj - bag_vols[bj]).abs() > 0.05 {
                                                fpass_stalled[bj] = false;
                                            }
                                            bag_vols[bj] = nj;
                                        }
                                        cur_vn = compute_quad_normals(&res.grid);
                                        any_f_improved = true;
                                        break 'bulk_done;
                                    }
                                }
                            }
                        }
                    }
                    // 2) Single-vertex nudges over <= 20 local vertices (only for small slivers cur_vol <= 15)
                    if cur_vol > 0.8 && cur_vol <= 15.0 {
                        let mut vert_cands = local_verts.clone();
                        for &uv in &all_hit_verts {
                            if !vert_cands.contains(&uv) {
                                vert_cands.push(uv);
                            }
                        }
                        let mags: &[f64] = if cur_vol > 15.0 { &[8.0, 3.5, 1.2, 0.4] } else { &[0.8, 0.25] };
                        for &(u, v) in vert_cands.iter().take(20) {
                            let vn_d = cur_vn[u][v];
                            let ds_up = dir_away_safe(&res.grid, &cur_vn, u, v, true);
                            let ds_free = dir_away_safe(&res.grid, &cur_vn, u, v, false);
                            let da_d = dir_away(&res.grid, &cur_vn, u, v);
                            let mut dirs = vec![ds_up];
                            for cand_d in [ds_free, da_d, vn_d] {
                                if dirs.iter().all(|&ex| dot(ex, cand_d) < 0.92) {
                                    dirs.push(cand_d);
                                }
                            }
                            if let Some((qa, na, da)) = bag_bvh.closest_surface(res.grid[u][v], 80.0) {
                                let all_d = if bag_bvh.holds(res.grid[u][v]) || da <= 1e-4 {
                                    na
                                } else {
                                    unit(sub(res.grid[u][v], qa))
                                };
                                let bis = add(da_d, all_d);
                                if len(bis) > 0.1 {
                                    let b_unit = unit(bis);
                                    if dirs.iter().all(|&ex| dot(ex, b_unit) < 0.92) {
                                        dirs.push(b_unit);
                                    }
                                }
                            }
                            let mut improved_v = false;
                            for d in dirs {
                                for &mag in mags {
                                    let moves = [(u, v, d, mag)];
                                    if let Some((cg, cp, nv, nb_upd)) = try_nudge_verts(&res.grid, &res.part, &cur_vn, cur_vol, &bag_vols, &moves)? {
                                        res.grid = cg;
                                        res.part = cp;
                                        cur_vol = nv;
                                        bag_vols[bi] = nv;
                                        for (bj, nj) in nb_upd {
                                            if (nj - bag_vols[bj]).abs() > 0.05 {
                                                fpass_stalled[bj] = false;
                                            }
                                            bag_vols[bj] = nj;
                                        }
                                        cur_vn = compute_quad_normals(&res.grid);
                                        any_f_improved = true;
                                        improved_v = true;
                                        break;
                                    }
                                }
                                if improved_v {
                                    break;
                                }
                            }
                            if cur_vol <= 0.8 {
                                break;
                            }
                        }
                    }
                    // 3) Single-quad-edge (u,v) + neighbor nudges (only for small slivers cur_vol <= 15)
                    if cur_vol > 0.8 && cur_vol <= 15.0 {
                        let mags: &[f64] = if cur_vol > 15.0 { &[8.0, 3.5, 1.2, 0.4] } else { &[0.8, 0.25] };
                        for &(va, vb) in local_edges.iter().take(16) {
                            let mut improved_e = false;
                            for dir_mode in 0u8..=2u8 {
                                let (da, db) = match dir_mode {
                                    0 => (
                                        dir_away_safe(&res.grid, &cur_vn, va.0, va.1, true),
                                        dir_away_safe(&res.grid, &cur_vn, vb.0, vb.1, true),
                                    ),
                                    1 => (
                                        dir_away(&res.grid, &cur_vn, va.0, va.1),
                                        dir_away(&res.grid, &cur_vn, vb.0, vb.1),
                                    ),
                                    _ => (cur_vn[va.0][va.1], cur_vn[vb.0][vb.1]),
                                };
                                for &mag in mags {
                                    let moves = [(va.0, va.1, da, mag), (vb.0, vb.1, db, mag)];
                                    if let Some((cg, cp, nv, nb_upd)) = try_nudge_verts(&res.grid, &res.part, &cur_vn, cur_vol, &bag_vols, &moves)? {
                                        res.grid = cg;
                                        res.part = cp;
                                        cur_vol = nv;
                                        bag_vols[bi] = nv;
                                        for (bj, nj) in nb_upd {
                                            if (nj - bag_vols[bj]).abs() > 0.05 {
                                                fpass_stalled[bj] = false;
                                            }
                                            bag_vols[bj] = nj;
                                        }
                                        cur_vn = compute_quad_normals(&res.grid);
                                        any_f_improved = true;
                                        improved_e = true;
                                        break;
                                    }
                                }
                                if improved_e {
                                    break;
                                }
                            }
                            if cur_vol <= 0.8 {
                                break;
                            }
                        }
                    }
                    if cur_vol >= vol - 1e-4 {
                        fpass_stalled[bi] = true;
                    }
                }
            }
            if !any_f_improved {
                break;
            }
        }

        let mut any_v_moved = false;
        for _post_vpass in 0..16 {
            let mut moved = false;
            let vn_post = compute_quad_normals(&res.grid);
            let total_c = nu_c * nv_c;
            for u in 0..nu_c {
                for v in 0..nv_c {
                    if cover_pins.contains(&(u, v)) {
                        continue;
                    }
                    let tidx = u * nv_c + v;
                    let bidx = total_c + tidx;
                    for &p_shell in &[res.part.v[tidx], res.part.v[bidx]] {
                        if let Some((q, push_dir, pen)) = bag_bvh.penetration_depth(p_shell, 0.0) {
                            let use_push = pen <= 12.0 || dot(push_dir, vn_post[u][v]) > -0.25;
                            let safe_dir = if use_push { push_dir } else { vn_post[u][v] };
                            let delta = sub(add(q, mul(safe_dir, 0.012)), p_shell);
                            let step = if use_push && len(delta) > pen {
                                delta
                            } else {
                                mul(safe_dir, pen + 0.012)
                            };
                            res.grid[u][v] = add(res.grid[u][v], step);
                            moved = true;
                            any_v_moved = true;
                        }
                        if p_shell[2] < wall_cfg.floor_z {
                            res.grid[u][v][2] += (wall_cfg.floor_z + 0.012) - p_shell[2];
                            moved = true;
                            any_v_moved = true;
                        }
                    }
                }
            }
            if !moved {
                break;
            }
            res.part = drape_sheet_uv(&cspec.name, cspec.material, &res.grid, uv_final.as_deref(), cspec.thickness)?;
        }
        if !any_v_moved {
            break;
        }
        }

        // Deterministic multi-pass fast batch outward+up (`+Z` + `lat_perp`) total-overlap reducer after `_polish`
        {
            let total_c = nu_c * nv_c;
            let pad_tri = ht + 1.5;
            for _red_pass in 0..8 {
            let mut any_reduced = false;
            for (bi, bp) in bag_parts.iter().enumerate() {
                let cov_bnd = res.part.bounds();
                let bb = bp.bounds();
                if bb.0[0] > cov_bnd.1[0] + 0.5 || cov_bnd.0[0] > bb.1[0] + 0.5
                    || bb.0[1] > cov_bnd.1[1] + 0.5 || cov_bnd.0[1] > bb.1[1] + 0.5
                    || bb.0[2] > cov_bnd.1[2] + 0.5 || cov_bnd.0[2] > bb.1[2] + 0.5
                {
                    continue;
                }
                let cur_vol = crate::csg::intersection_volume(&res.part, bp).unwrap_or(0.0);
                if cur_vol <= 1.8 {
                    continue;
                }
                let mut bp_tris: Vec<([V3; 3], V3, V3)> = Vec::new();
                for tri in &bp.t {
                    let pts = tri.map(|k| bp.v[k as usize]);
                    let lo = [
                        pts[0][0].min(pts[1][0]).min(pts[2][0]),
                        pts[0][1].min(pts[1][1]).min(pts[2][1]),
                        pts[0][2].min(pts[1][2]).min(pts[2][2]),
                    ];
                    let hi = [
                        pts[0][0].max(pts[1][0]).max(pts[2][0]),
                        pts[0][1].max(pts[1][1]).max(pts[2][1]),
                        pts[0][2].max(pts[1][2]).max(pts[2][2]),
                    ];
                    if lo[0] <= cov_bnd.1[0] + pad_tri && cov_bnd.0[0] <= hi[0] + pad_tri
                        && lo[1] <= cov_bnd.1[1] + pad_tri && cov_bnd.0[1] <= hi[1] + pad_tri
                        && lo[2] <= cov_bnd.1[2] + pad_tri && cov_bnd.0[2] <= hi[2] + pad_tri
                    {
                        bp_tris.push((pts, lo, hi));
                    }
                }
                let mut offending: BTreeMap<(usize, usize), f64> = BTreeMap::new();
                for u in 0..nu_c {
                    for v in 0..nv_c {
                        if cover_pins.contains(&(u, v)) {
                            continue;
                        }
                        let tidx = u * nv_c + v;
                        let bidx = total_c + tidx;
                        let max_p = [res.grid[u][v], res.part.v[tidx], res.part.v[bidx]]
                            .iter()
                            .filter_map(|&pt| bag_bvhs[bi].penetration_depth(pt, pad_tri).map(|(_, _, x)| x))
                            .fold(0.0_f64, f64::max);
                        if max_p > 0.0 {
                            offending.insert((u, v), max_p);
                        }
                    }
                }
                for tri in &res.part.t {
                    let tri_pts = tri.map(|k| res.part.v[k as usize]);
                    let t_lo = [
                        tri_pts[0][0].min(tri_pts[1][0]).min(tri_pts[2][0]),
                        tri_pts[0][1].min(tri_pts[1][1]).min(tri_pts[2][1]),
                        tri_pts[0][2].min(tri_pts[1][2]).min(tri_pts[2][2]),
                    ];
                    let t_hi = [
                        tri_pts[0][0].max(tri_pts[1][0]).max(tri_pts[2][0]),
                        tri_pts[0][1].max(tri_pts[1][1]).max(tri_pts[2][1]),
                        tri_pts[0][2].max(tri_pts[1][2]).max(tri_pts[2][2]),
                    ];
                    if t_lo[0] > bb.1[0] + pad_tri || bb.0[0] > t_hi[0] + pad_tri
                        || t_lo[1] > bb.1[1] + pad_tri || bb.0[1] > t_hi[1] + pad_tri
                        || t_lo[2] > bb.1[2] + pad_tri || bb.0[2] > t_hi[2] + pad_tri
                    {
                        continue;
                    }
                    let cent = mul(add(tri_pts[0], add(tri_pts[1], tri_pts[2])), 1.0 / 3.0);
                    let mut tri_pen = [
                        tri_pts[0],
                        tri_pts[1],
                        tri_pts[2],
                        lerp(tri_pts[0], tri_pts[1], 0.5),
                        lerp(tri_pts[1], tri_pts[2], 0.5),
                        lerp(tri_pts[2], tri_pts[0], 0.5),
                        cent,
                    ]
                    .iter()
                    .filter_map(|&pt| bag_bvhs[bi].penetration_depth(pt, pad_tri).map(|(_, _, x)| x))
                    .fold(0.0_f64, f64::max);
                    if tri_pen <= 0.0 {
                        'chk_x2: for &(btri, blo, bhi) in &bp_tris {
                            if t_lo[0] > bhi[0] + 0.05 || blo[0] > t_hi[0] + 0.05
                                || t_lo[1] > bhi[1] + 0.05 || blo[1] > t_hi[1] + 0.05
                                || t_lo[2] > bhi[2] + 0.05 || blo[2] > t_hi[2] + 0.05
                            {
                                continue;
                            }
                            for k in 0..3 {
                                let d1 = sub(tri_pts[(k + 1) % 3], tri_pts[k]);
                                if hit(tri_pts[k], d1, btri).is_some_and(|x| (-1e-4..=1.0 + 1e-4).contains(&x)) {
                                    tri_pen = 1.0;
                                    break 'chk_x2;
                                }
                                let d2 = sub(btri[(k + 1) % 3], btri[k]);
                                if hit(btri[k], d2, tri_pts).is_some_and(|x| (-1e-4..=1.0 + 1e-4).contains(&x)) {
                                    tri_pen = 1.0;
                                    break 'chk_x2;
                                }
                            }
                        }
                    }
                    if tri_pen > 0.0 {
                        for &vi in tri {
                            let g_idx = (vi as usize) % total_c;
                            let u = g_idx / nv_c;
                            let v = g_idx % nv_c;
                            if !cover_pins.contains(&(u, v)) {
                                offending.entry((u, v)).and_modify(|e| *e = e.max(tri_pen)).or_insert(tri_pen);
                            }
                        }
                    }
                }
                let cov_bvh = ClothMeshBvh::from_parts(std::slice::from_ref(&res.part));
                let mut q_bnds = vec![vec![([0.0; 3], [0.0; 3]); nv_c - 1]; nu_c - 1];
                for u in 0..nu_c - 1 {
                    for v in 0..nv_c - 1 {
                        let ps = [res.grid[u][v], res.grid[u + 1][v], res.grid[u + 1][v + 1], res.grid[u][v + 1]];
                        let mut lo = [f64::MAX; 3];
                        let mut hi = [f64::MIN; 3];
                        for p in ps {
                            for k in 0..3 {
                                lo[k] = lo[k].min(p[k] - ht - 2.5);
                                hi[k] = hi[k].max(p[k] + ht + 2.5);
                            }
                        }
                        q_bnds[u][v] = (lo, hi);
                    }
                }
                for &bv in &bp.v {
                    if let Some((_, _, bv_pen)) = cov_bvh.penetration_depth(bv, 0.04) {
                        for u in 0..nu_c - 1 {
                            for v in 0..nv_c - 1 {
                                let (lo, hi) = q_bnds[u][v];
                                if bv[0] < lo[0] || bv[0] > hi[0]
                                    || bv[1] < lo[1] || bv[1] > hi[1]
                                    || bv[2] < lo[2] || bv[2] > hi[2]
                                {
                                    continue;
                                }
                                let p00 = res.grid[u][v];
                                let p10 = res.grid[u + 1][v];
                                let p11 = res.grid[u + 1][v + 1];
                                let p01 = res.grid[u][v + 1];
                                let q0 = on_tri(bv, [p00, p10, p11]);
                                let q1 = on_tri(bv, [p00, p11, p01]);
                                let d2 = dot(sub(bv, q0), sub(bv, q0)).min(dot(sub(bv, q1), sub(bv, q1)));
                                if d2 <= (ht + 2.5) * (ht + 2.5) {
                                    let p_eff = (bv_pen + ht + 0.5).max(1.0);
                                    for cu in u..=u + 1 {
                                        for cv in v..=v + 1 {
                                            if !cover_pins.contains(&(cu, cv)) {
                                                offending.entry((cu, cv)).and_modify(|e| *e = e.max(p_eff)).or_insert(p_eff);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if offending.is_empty() {
                    continue;
                }
                let mut moves: Vec<(usize, usize, V3, f64)> = Vec::with_capacity(offending.len());
                for (&(u, v), &pen_depth) in &offending {
                    let p = res.grid[u][v];
                    let mut mag = pen_depth.max(1.0) + 2.5;
                    let dir = if v == mid_v_c && p[2] >= bag_top_z - 35.0 {
                        let d0 = bag_bvh
                            .closest_surface(p, 250.0)
                            .map(|(_, _, d)| if bag_bvh.holds(p) { -d - ht } else { d - ht })
                            .unwrap_or(1.97);
                        mag = mag.min((1.97 - d0).max(0.0));
                        [0.0, 0.0, 1.0]
                    } else {
                        let u_prev = u.saturating_sub(1);
                        let u_next = (u + 1).min(nu_c - 1);
                        let t_u_raw = sub(res.grid[u_next][mid_v_c], res.grid[u_prev][mid_v_c]);
                        let t_u_xy = {
                            let h = [t_u_raw[0], t_u_raw[1], 0.0];
                            if len(h) > 1e-6 { unit(h) } else { [1.0, 0.0, 0.0] }
                        };
                        let p_spine = res.grid[u][mid_v_c];
                        let lat_raw = [p[0] - p_spine[0], p[1] - p_spine[1], 0.0];
                        let lat_perp = sub(lat_raw, mul(t_u_xy, dot(lat_raw, t_u_xy)));
                        let l_lat = len(lat_perp);
                        unit(add(lat_perp, [0.0, 0.0, l_lat.max(12.0)]))
                    };
                    if mag > 1e-4 {
                        moves.push((u, v, dir, mag));
                    }
                }
                if moves.is_empty() {
                    continue;
                }
                let mut patch_lo = [f64::MAX; 3];
                let mut patch_hi = [f64::MIN; 3];
                for &(mu, mv, dir, mag) in &moves {
                    for du in mu.saturating_sub(1)..=(mu + 1).min(nu_c - 1) {
                        for dv in mv.saturating_sub(1)..=(mv + 1).min(nv_c - 1) {
                            let p0 = res.grid[du][dv];
                            let p1 = add(p0, mul(dir, mag));
                            for pt in [p0, p1] {
                                for k in 0..3 {
                                    patch_lo[k] = patch_lo[k].min(pt[k] - ht - 2.0);
                                    patch_hi[k] = patch_hi[k].max(pt[k] + ht + 2.0);
                                }
                            }
                        }
                    }
                }
                let patch_bags: Vec<usize> = bag_parts
                    .iter()
                    .enumerate()
                    .filter_map(|(bj, bjp)| {
                        if bj == bi {
                            return Some(bj);
                        }
                        let bjb = bjp.bounds();
                        if bjb.0[0] > patch_hi[0] || patch_lo[0] > bjb.1[0]
                            || bjb.0[1] > patch_hi[1] || patch_lo[1] > bjb.1[1]
                            || bjb.0[2] > patch_hi[2] || patch_lo[2] > bjb.1[2]
                        {
                            None
                        } else {
                            Some(bj)
                        }
                    })
                    .collect();
                let old_vols: Vec<(usize, f64)> = patch_bags
                    .iter()
                    .map(|&bj| {
                        let v = if bj == bi {
                            cur_vol
                        } else {
                            crate::csg::intersection_volume(&res.part, &bag_parts[bj]).unwrap_or(0.0)
                        };
                        (bj, v)
                    })
                    .collect();
                let old_total: f64 = old_vols.iter().map(|&(_, v)| v).sum();

                for &frac in &[1.0_f64, 0.65, 0.35, 0.15] {
                    let mut cand_grid = res.grid.clone();
                    for &(u, v, dir, mag) in &moves {
                        let mut cand = add(cand_grid[u][v], mul(dir, mag * frac));
                        if cand[2] < wall_cfg.floor_z + ht + 0.06 {
                            cand[2] = wall_cfg.floor_z + ht + 0.06;
                        }
                        cand_grid[u][v] = cand;
                    }
                    let cand_part = drape_sheet_uv(&cspec.name, cspec.material, &cand_grid, uv_final.as_deref(), cspec.thickness)?;
                    let mut new_total = 0.0_f64;
                    let mut spike_bad = false;
                    for &(bj, old_j) in &old_vols {
                        let nj = crate::csg::intersection_volume(&cand_part, &bag_parts[bj]).unwrap_or(0.0);
                        if bj != bi && nj > old_j + 25.0 {
                            spike_bad = true;
                            break;
                        }
                        new_total += nj;
                    }
                    if !spike_bad && new_total < old_total - 0.1 {
                        res.grid = cand_grid;
                        res.part = cand_part;
                        any_reduced = true;
                        break;
                    }
                }
            }
            if !any_reduced {
                break;
            }
            }
        }

        let pinned_pts: Vec<V3> = cover_pins
            .iter()
            .filter(|&&(u, v)| u < nu_c && v < nv_c)
            .map(|&(u, v)| res.grid[u][v])
            .collect();
        res.max_penetration_mm = validate_shell_penetrations(
            &res.part,
            &pinned_pts,
            &[],
            &[],
            Some(wall_cfg.floor_z),
            Some(&bag_bvh),
            cspec.thickness,
        );
        let (ef, af) = compute_edge_frames(&res.grid);
        res.edge_frames = ef;
        res.attachment_frames = af;

        // Measure centerline gap between cover bottom face and top-course bag crowns
        let mid_v = nv_c / 2;
        let ray_z = bag_top_z + 120.0;
        let mut crown_samples = 0usize;
        for u in 0..nu_c {
            let p_mid = res.grid[u][mid_v];
            if let Some(t_hit) = bag_bvh.raycast_down([p_mid[0], p_mid[1], ray_z]) {
                let z_hit = ray_z - t_hit;
                if z_hit >= bag_top_z - 35.0 {
                    crown_samples += 1;
                    if let Some((_, _, d)) = bag_bvh.closest_surface(p_mid, 250.0) {
                        let surface_gap = (d - cspec.thickness * 0.5).max(0.0);
                        max_cover_gap_mm = max_cover_gap_mm.max(surface_gap);
                    }
                }
            }
        }
        if crown_samples == 0 {
            if let Some((_, _, d)) = bag_bvh.closest_surface(res.grid[nu_c / 2][mid_v], 250.0) {
                max_cover_gap_mm = (d - cspec.thickness * 0.5).max(0.0);
            }
        }
        cover_penetration_mm = res.max_penetration_mm;
        cover_res = Some(res);
    }

    Ok(WallSolveResult {
        bags: bag_results,
        cover: cover_res,
        max_bag_penetration_mm,
        max_cover_gap_mm,
        cover_penetration_mm,
        course_compressions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::touch::intersection_volume;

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
            assert!(hi[2] - lo[2] > 20.0, "{mode}: expected measurable drape sag, got dz={}", hi[2] - lo[2]);
            assert!(lo[2] >= -1e-2, "{mode}: fell below floor z0={}", lo[2]);
        }

        // ridge_drape tent over a ridgepole capsule + taller upright poles
        let tent_corners = [
            [-1100.0, -1200.0, 26.0],
            [1100.0, -1200.0, 26.0],
            [1100.0, 1200.0, 26.0],
            [-1100.0, 1200.0, 26.0],
        ];
        let ridge = ClothCapsule {
            a: [0.0, -1220.0, 1410.0],
            b: [0.0, 1220.0, 1410.0],
            r: 32.0,
        };
        let pole_f = ClothCapsule {
            a: [0.0, -1152.0, 0.0],
            b: [0.0, -1152.0, 1408.0],
            r: 31.0,
        };
        let tent = sim_cloth_canopy(
            "ridge_drape",
            mat,
            tent_corners,
            14, // even count should auto-bump to odd 15
            13,
            "ridge_drape",
            &[ridge, pole_f],
            &[],
            Some(0.0),
            1.02,
            [280.0, 90.0, 0.0],
            80,
            3.2,
            7,
        )
        .unwrap();
        assert!(tent.faults().is_empty(), "ridge_drape: {:?}", tent.faults());
        assert!(tent.volume() > 0.0, "ridge_drape: vol={}", tent.volume());
        let (lo, hi) = tent.bounds();
        assert!(hi[2] > 1440.0, "ridge_drape: ridge should clear capsule, hi_z={}", hi[2]);
        assert!(lo[2] >= -1e-2, "ridge_drape: should stay above floor, lo_z={}", lo[2]);
    }

    #[test]
    fn explicit_ridge_seating_eliminates_123mm_floating_roof() {
        let mat = test_cloth();
        let corners = [
            [-1100.0, -1200.0, 26.0],
            [1100.0, -1200.0, 26.0],
            [1100.0, 1200.0, 26.0],
            [-1100.0, 1200.0, 26.0],
        ];
        let ridge_z = 1416.0;
        let ridge_r = 28.5;
        let ridge = ClothCapsule { a: [0.0, -1236.0, ridge_z], b: [0.0, 1236.0, ridge_z], r: ridge_r };
        let pole_f = ClothCapsule { a: [0.0, -1152.0, 0.0], b: [0.0, -1152.0, ridge_z - 2.0], r: 31.0 };
        let pole_b = ClothCapsule { a: [0.0, 1152.0, 0.0], b: [0.0, 1152.0, ridge_z - 2.0], r: 31.0 };
        // Also prove auto-selection ignores taller vertical upright poles even when ridgepole is not index 0
        let tall_pole_f = ClothCapsule { a: [0.0, -1245.0, 0.0], b: [0.0, -1245.0, 1560.0], r: 31.0 };
        let tall_pole_b = ClothCapsule { a: [0.0, 1245.0, 0.0], b: [0.0, 1245.0, 1560.0], r: 31.0 };
        assert_eq!(
            select_ridge_capsule(&[tall_pole_f, ridge, tall_pole_b], [0.0, 1.0, 0.0], None).unwrap(),
            Some(1)
        );

        for ridge_idx in [None, Some(0)] {
            let cfg = CanopyConfig {
                corners,
                nu: 15,
                nv: 15,
                pin_mode: "ridge_drape".into(),
                ridge_collider_idx: ridge_idx,
                target_sag_mm: None,
                slack: 1.015,
                wind: [220.0, 60.0, 0.0],
                iters: 75,
                thickness: 3.2,
                seed: 11,
                adaptive_subdivide: true,
            };
            let res = sim_cloth_canopy_ex("tent_roof", mat, &cfg, &[ridge, pole_f, pole_b], &[], Some(0.0)).unwrap();
            assert!(res.converged);
            assert!(res.max_penetration_mm <= 1.5, "pen={}", res.max_penetration_mm);
            let ridge_top = ridge_z + ridge_r;
            let mid_v = res.edge_frames.u_mid.len() / 2;
            let roof_mid = res.edge_frames.u_mid[mid_v];
            let inner_gap = (roof_mid[2] - cfg.thickness * 0.5) - ridge_top;
            assert!(inner_gap.abs() <= 2.0, "roof inner surface gap to ridgepole = {inner_gap:.2} mm (> 2.0 mm)");
        }
    }

    #[test]
    fn bounded_awning_sag_calibrates_within_10_percent_and_rejects_infeasible() {
        let mat = test_cloth();
        let corners = [
            [-1400.0, -1200.0, 2100.0],
            [1400.0, -1200.0, 2100.0],
            [1400.0, 1200.0, 2100.0],
            [-1400.0, 1200.0, 2100.0],
        ];
        let cfg = CanopyConfig {
            corners,
            nu: 15,
            nv: 15,
            pin_mode: "corners".into(),
            ridge_collider_idx: None,
            target_sag_mm: Some(110.0),
            slack: 1.01,
            wind: [140.0, 70.0, 0.0],
            iters: 65,
            thickness: 3.2,
            seed: 23,
            adaptive_subdivide: false,
        };
        let res = sim_cloth_canopy_ex("pole_awning", mat, &cfg, &[], &[], Some(0.0)).unwrap();
        assert!(res.converged);
        assert!(
            (res.center_sag_mm - 110.0).abs() <= 11.0,
            "expected sag 110 ± 11 mm, got {:.2} mm",
            res.center_sag_mm
        );

        let bad_cfg = CanopyConfig {
            target_sag_mm: Some(1100.0),
            ..cfg
        };
        assert!(sim_cloth_canopy_ex("bad_awning", mat, &bad_cfg, &[], &[], Some(0.0)).is_err());
    }

    #[test]
    fn coupled_panels_stitch_to_roof_edges_without_pole_penetration() {
        let mat = test_cloth();
        let corners = [
            [-1000.0, -1100.0, 30.0],
            [1000.0, -1100.0, 30.0],
            [1000.0, 1100.0, 30.0],
            [-1000.0, 1100.0, 30.0],
        ];
        let ridge = ClothCapsule { a: [0.0, -1120.0, 1380.0], b: [0.0, 1120.0, 1380.0], r: 28.0 };
        let roof_cfg = CanopyConfig {
            corners,
            nu: 13,
            nv: 13,
            pin_mode: "ridge_drape".into(),
            ridge_collider_idx: Some(0),
            target_sag_mm: None,
            slack: 1.01,
            wind: [180.0, 60.0, 0.0],
            iters: 60,
            thickness: 3.0,
            seed: 5,
            adaptive_subdivide: false,
        };
        let roof = sim_cloth_canopy_ex("tent_roof", mat, &roof_cfg, &[ridge], &[], Some(0.0)).unwrap();
        // Stitch rear_gable top seam to solved rear roof edge `v_hi`
        let rear_edge = &roof.edge_frames.v_hi;
        let g_nu = 7usize;
        let g_nv = rear_edge.len();
        let mut g_grid = Vec::with_capacity(g_nu);
        for i in 0..g_nu {
            let u = i as f64 / (g_nu - 1) as f64;
            let mut row = Vec::with_capacity(g_nv);
            for j in 0..g_nv {
                let top = rear_edge[j];
                let bot = [top[0], top[1], 30.0];
                row.push(lerp(bot, top, u));
            }
            g_grid.push(row);
        }
        let mut g_pins = vec![(0, 0), (0, g_nv - 1), (0, g_nv / 2)];
        for j in 0..g_nv {
            g_pins.push((g_nu - 1, j));
        }

        let panels = vec![
            ClothPanelSpec {
                name: "tent_roof".into(),
                material: mat,
                grid_init: roof.grid.clone(),
                pins: vec![(0, 0), (0, g_nv - 1), (g_nv - 1, 0), (g_nv - 1, g_nv - 1), (roof.grid.len() / 2, 0), (roof.grid.len() / 2, g_nv - 1)],
                slack: 1.005,
                bend_stiff: 0.22,
                wind: [180.0, 60.0, 0.0],
                thickness: 3.0,
                seed: 5,
            },
            ClothPanelSpec {
                name: "rear_gable".into(),
                material: mat,
                grid_init: g_grid,
                pins: g_pins,
                slack: 1.01,
                bend_stiff: 0.22,
                wind: [0.0, 140.0, 0.0],
                thickness: 3.0,
                seed: 19,
            },
        ];
        let r_nv = roof.grid[0].len();
        let seams: Vec<ClothSeamLink> = (0..roof.grid.len())
            .map(|ui| ClothSeamLink {
                panel_a: 0,
                uv_a: (ui, r_nv - 1),
                panel_b: 1,
                uv_b: (g_nu - 1, ui),
                rest_offset_mm: 0.0,
                stiffness: 0.99,
            })
            .collect();
        let coupled = sim_cloth_panels_coupled(&panels, &seams, &[ridge], &[], Some(0.0), 9810.0, 50).unwrap();
        assert_eq!(coupled.len(), 2);
        for c in &coupled {
            assert!(c.part.faults().is_empty(), "{:?}", c.part.faults());
            assert!(c.converged);
        }
        // Verify stitched vertices stayed locked together within 1.0 mm
        for ui in 0..coupled[0].grid.len() {
            let p_roof = coupled[0].grid[ui][r_nv - 1];
            let p_gable = coupled[1].grid[g_nu - 1][ui];
            assert!(len(sub(p_roof, p_gable)) < 1.0, "seam gap at {ui} = {}", len(sub(p_roof, p_gable)));
        }
    }

    #[test]
    fn cloth_bag_lying_and_upright_across_seeds() {
        let mat = test_cloth();
        for seed in 1..=6u64 {
            let lying_cfg = BagConfig::lying(520.0, 340.0, 165.0, 14, 16, seed);
            let lying_res = sim_cloth_bag_ex("sandbag", mat, &lying_cfg).unwrap();
            let lying = &lying_res.part;
            assert!(lying.faults().is_empty(), "lying seed {seed}: {:?}", lying.faults());
            assert!(lying.volume() > 1e6, "lying seed {seed}: vol={}", lying.volume());
            let (lo, hi) = lying.bounds();
            assert!(lo[2].abs() < 1e-2, "lying seed {seed}: min_z={}", lo[2]);
            assert!(hi[2] > 100.0 && hi[2] < 240.0, "lying seed {seed}: max_z={}", hi[2]);
            // Verify non-overlapping top & bottom panel UV regions
            let top_max_v = lying.uv[0][0][1];
            assert!(top_max_v < 1.0);

            let up_cfg = BagConfig::upright(480.0, 420.0, 660.0, 14, 16, seed);
            let up_res = sim_cloth_bag_ex("sack", mat, &up_cfg).unwrap();
            let upright = &up_res.part;
            assert!(upright.faults().is_empty(), "upright seed {seed}: {:?}", upright.faults());
            assert!(upright.volume() > 1e7, "upright seed {seed}: vol={}", upright.volume());
            let (ulo, uhi) = upright.bounds();
            assert!(ulo[2].abs() < 1e-2, "upright seed {seed}: min_z={}", ulo[2]);
            assert!(uhi[2] > 500.0, "upright seed {seed}: max_z={}", uhi[2]);
            // Folded annular mouth: deep throat vertex (last vertex) sits well below lip rim peak
            let throat_z = upright.v[upright.v.len() - 1][2];
            assert!(
                throat_z < uhi[2] - 0.12 * 660.0,
                "expected deep concave throat depression, throat_z={throat_z:.1} vs rim_z={:.1}",
                uhi[2]
            );
            assert_eq!(up_res.neck_ring.len(), 16);
            assert!(up_res.neck_radius_mm > 50.0 && up_res.neck_radius_mm < 180.0);
        }
    }

    #[test]
    fn coupled_sandbag_wall_and_bvh_cover_seat_cleanly() {
        let mat_a = test_cloth();
        let mat_b = Material::new("M_Burlap_Cover", [0.42, 0.38, 0.28], 0.0, 0.94).of("cloth");
        let mut specs = Vec::new();
        let bag_l = 520.0;
        let bag_w = 340.0;
        let bag_h = 162.0;
        let pitch = bag_h * 0.68;

        for course in 0..2usize {
            let cols = if course == 0 { 3 } else { 2 };
            for col in 0..cols {
                let x = if cols == 3 {
                    (col as f64 - 1.0) * (bag_l * 0.92)
                } else {
                    (col as f64 - 0.5) * (bag_l * 0.92)
                };
                specs.push(WallBagSpec {
                    name: format!("bunker_bag_{}", specs.len()),
                    material: mat_a,
                    course,
                    center_xy: [x, 0.0],
                    yaw_deg: 0.0,
                    base_z_hint: course as f64 * pitch,
                    config: BagConfig::lying(bag_l, bag_w, bag_h, 12, 14, (course * 10 + col + 1) as u64),
                });
            }
        }

        // Initial rain cover spanning top course bags
        let cu = 13usize;
        let cv = 9usize;
        let cover_z = pitch + bag_h * 0.95;
        let mut cgrid = Vec::with_capacity(cu);
        for i in 0..cu {
            let x = (i as f64 / (cu - 1) as f64 - 0.5) * 900.0;
            let mut row = Vec::with_capacity(cv);
            for j in 0..cv {
                let ov = (j as f64 / (cv - 1) as f64) * 2.0 - 1.0;
                let aov = ov.abs();
                let sgn = if ov < 0.0 { -1.0 } else { 1.0 };
                let (off, z) = if aov <= 0.45 {
                    ((ov / 0.45) * (bag_w * 0.48), cover_z)
                } else {
                    let k = (aov - 0.45) / 0.55;
                    (sgn * (bag_w * 0.48 + k * 35.0), cover_z - k * bag_h * 1.15)
                };
                row.push([x, off, z]);
            }
            cgrid.push(row);
        }

        let wcfg = WallConfig {
            floor_z: 0.0,
            settle_iters: 18,
            cover: Some(WallCoverSpec {
                name: "bunker_cover".into(),
                material: mat_b,
                grid_init: cgrid,
                rest_uv_mm: None,
                pins: vec![],
                wind: [40.0, 90.0, 0.0],
                slack: 1.035,
                bend_stiff: 0.06,
                iters: 80,
                thickness: 4.0,
                seed: 7,
            }),
        };

        let wres = sim_cloth_wall(&specs, &wcfg).unwrap();
        assert_eq!(wres.bags.len(), 5);
        for b in &wres.bags {
            assert!(b.part.faults().is_empty(), "{}: {:?}", b.part.name, b.part.faults());
        }
        assert!(
            wres.max_bag_penetration_mm <= 1.2,
            "bag interpenetration = {:.2} mm",
            wres.max_bag_penetration_mm
        );
        // Boolean check between overlapping adjacent bags in courses
        for i in 0..wres.bags.len() {
            for j in (i + 1)..wres.bags.len() {
                let vol = intersection_volume(&wres.bags[i].part, &wres.bags[j].part).unwrap();
                assert!(vol <= 15.0, "bag {i} vs {j} intersection volume {vol:.2} mm3");
            }
        }
        // Lower course experiences more compression than upper course
        assert!(wres.course_compressions[0] >= wres.course_compressions[1]);

        let cov = wres.cover.as_ref().unwrap();
        assert!(cov.part.faults().is_empty(), "cover: {:?}", cov.part.faults());
        assert!(
            wres.max_cover_gap_mm <= 2.0,
            "cover centerline gap = {:.2} mm",
            wres.max_cover_gap_mm
        );
        assert!(
            wres.cover_penetration_mm <= 1e-6,
            "cover penetration = {:.4} mm (must be 0.0)",
            wres.cover_penetration_mm
        );
    }

    #[test]
    fn curved_bunker_4_courses_18_bags_cover_seating() {
        let mat_b = Material::new("M_Burlap_Wall", [0.46, 0.41, 0.31], 0.0, 0.88).of("cloth");
        let mat_c = Material::new("M_Canvas_Wall", [0.32, 0.35, 0.25], 0.0, 0.80).of("cloth");
        let len_x = 2200.0_f64;
        let courses = 4usize;
        let curve_deg = 48.0_f64;
        let seed = 5u64;
        let bag_l = 520.0_f64;
        let bag_w = 340.0_f64;
        let bag_h = 162.0_f64;
        let course_pitch = bag_h * 0.66;
        let th_rad = curve_deg.to_radians();
        let r_curve = len_x / th_rad;
        let arc_pt = |s: f64, off: f64, z: f64| -> V3 {
            let th = s / r_curve;
            let (sn, cs) = th.sin_cos();
            [r_curve * sn - sn * off, r_curve * (1.0 - cs) + cs * off, z]
        };
        let dice = |s: u64, idx: u64| -> f64 {
            let mut x = s.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(idx.wrapping_mul(0xBF58_476D_1CE4_E5B9));
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((x ^ (x >> 31)) as f64) / (u64::MAX as f64)
        };

        let n_even = (len_x / bag_l).round().max(2.0) as usize;
        let step_s = len_x / n_even as f64;
        let mut specs = Vec::new();
        let mut courses_idx = Vec::new();
        let mut b_idx = 0usize;
        for c in 0..courses {
            let odd = c % 2 == 1;
            let z0 = c as f64 * course_pitch;
            let n_row = if odd { n_even + 1 } else { n_even };
            for i in 0..n_row {
                let is_half = odd && (i == 0 || i + 1 == n_row);
                let base_len = if is_half { step_s * 0.50 } else { step_s };
                let s_c = if !odd {
                    -len_x * 0.5 + (i as f64 + 0.5) * step_s
                } else if i == 0 {
                    -len_x * 0.5 + step_s * 0.25
                } else if i + 1 == n_row {
                    len_x * 0.5 - step_s * 0.25
                } else {
                    -len_x * 0.5 + i as f64 * step_s
                };
                let jy = (dice(seed, c as u64 * 31 + i as u64 * 13) - 0.5) * 14.0;
                let jyaw = (dice(seed, c as u64 * 17 + i as u64 * 29) - 0.5) * 5.0;
                let jlen = base_len * (0.985 + (dice(seed, c as u64 * 11 + i as u64 * 23) - 0.5) * 0.025);
                let yaw = (s_c / r_curve).to_degrees() + jyaw;
                let p = arc_pt(s_c, jy, z0);
                let b_nu = if is_half { 9 } else { 14 };
                let mut cfg = BagConfig::lying(
                    jlen,
                    bag_w,
                    bag_h,
                    b_nu,
                    16,
                    seed * 97 + c as u64 * 31 + i as u64 * 13 + 1,
                );
                cfg.fill_fraction = 0.86 + (dice(seed, c as u64 * 37 + i as u64 * 19) - 0.5) * 0.06;
                cfg.granular_stiffness = 0.78;
                cfg.seam_stiffness = 0.94;
                cfg.friction = 0.62;
                courses_idx.push(c);
                specs.push(WallBagSpec {
                    name: format!("bunker_bag_{b_idx}"),
                    material: mat_b,
                    course: c,
                    center_xy: [p[0], p[1]],
                    yaw_deg: yaw,
                    base_z_hint: z0,
                    config: cfg,
                });
                b_idx += 1;
            }
        }
        assert_eq!(specs.len(), 18);

        let cw = len_x * 0.94;
        let cu = 25usize;
        let cover_z = (courses - 1) as f64 * course_pitch + bag_h * 0.925;
        let mut checked_bags = false;
        for (cv, wind_v, slack_c, bend_c, iters_c) in [
            (13usize, 15.0, 1.045, 0.03, 135usize),
            (15usize, 20.0, 1.035, 0.02, 160usize),
        ] {
            let mut grid = Vec::with_capacity(cu);
            let mut rest_uv_mm = Vec::with_capacity(cu);
            for i in 0..cu {
                let u = i as f64 / (cu - 1) as f64;
                let s_arc = (u - 0.5) * cw;
                let u_mm = u * cw;
                let mut row_pts = Vec::with_capacity(cv);
                let mut uv_row = Vec::with_capacity(cv);
                let mut v_acc = 0.0_f64;
                let mut prev_ov = [0.0_f64; 2];
                for j in 0..cv {
                    let v = j as f64 / (cv - 1) as f64;
                    let ov = v * 2.0 - 1.0;
                    let aov = ov.abs();
                    let sign = if ov < 0.0 { -1.0 } else { 1.0 };
                    let (off, z) = if aov <= 0.45 {
                        ((ov / 0.45) * (bag_w * 0.50), cover_z)
                    } else {
                        let k = (aov - 0.45) / 0.55;
                        (sign * (bag_w * 0.50 + k * 34.0), cover_z - k * (bag_h * 1.12))
                    };
                    if j > 0 {
                        let doff = off - prev_ov[0];
                        let dz = z - prev_ov[1];
                        v_acc += (doff * doff + dz * dz).sqrt();
                    }
                    prev_ov = [off, z];
                    row_pts.push(arc_pt(s_arc, off, z));
                    uv_row.push([u_mm, v_acc]);
                }
                grid.push(row_pts);
                rest_uv_mm.push(uv_row);
            }

            let wcfg = WallConfig {
                floor_z: 0.0,
                settle_iters: 20,
                cover: Some(WallCoverSpec {
                    name: "bunker_cover".into(),
                    material: mat_c,
                    grid_init: grid,
                    rest_uv_mm: Some(rest_uv_mm),
                    pins: vec![],
                    wind: [0.0, wind_v, 0.0],
                    slack: slack_c,
                    bend_stiff: bend_c,
                    iters: iters_c,
                    thickness: 3.8,
                    seed: seed * 53 + 7,
                }),
            };

            let wres = sim_cloth_wall(&specs, &wcfg).unwrap();
            assert_eq!(wres.bags.len(), 18);
            if !checked_bags {
                let bag_bvhs: Vec<ClothMeshBvh> = wres
                    .bags
                    .iter()
                    .map(|b| ClothMeshBvh::from_parts(std::slice::from_ref(&b.part)))
                    .collect();
                for i in 0..wres.bags.len() {
                    let b = &wres.bags[i];
                    assert!(b.part.faults().is_empty(), "{}: {:?}", b.part.name, b.part.faults());
                    if courses_idx[i] >= 1 {
                        let mut min_d = f64::INFINITY;
                        let mut touches = false;
                        for j in 0..wres.bags.len() {
                            if courses_idx[j] < courses_idx[i] {
                                if crate::touch::touch(&b.part, &wres.bags[j].part) {
                                    touches = true;
                                }
                                for &p in &b.part.v {
                                    if let Some((_, _, d)) = bag_bvhs[j].closest_surface(p, 250.0) {
                                        min_d = min_d.min(d);
                                    }
                                }
                                for &q in &wres.bags[j].part.v {
                                    if let Some((_, _, d)) = bag_bvhs[i].closest_surface(q, 250.0) {
                                        min_d = min_d.min(d);
                                    }
                                }
                            }
                        }
                        assert!(
                            touches && min_d <= 0.20,
                            "{} (course {}) touches={touches}, min_d={min_d:.2} mm above supporting lower bags",
                            b.part.name,
                            courses_idx[i],
                        );
                    }
                }
                checked_bags = true;
            }
            assert!(
                wres.max_bag_penetration_mm <= 1.2,
                "4-course bag interpenetration (cv={cv}) = {:.2} mm",
                wres.max_bag_penetration_mm
            );
            assert!(
                wres.max_cover_gap_mm <= 2.0,
                "4-course curved_bunker cover gap (cv={cv}) = {:.2} mm (limit <= 2.0 mm)",
                wres.max_cover_gap_mm
            );
            assert!(
                wres.cover_penetration_mm <= 1e-6,
                "4-course curved_bunker cover penetration (cv={cv}) = {:.4} mm (must be 0.0)",
                wres.cover_penetration_mm
            );
            let cov_part = &wres.cover.as_ref().unwrap().part;
            for b in &wres.bags {
                let vol = intersection_volume(cov_part, &b.part).unwrap();
                assert!(
                    vol <= 2.0,
                    "cv={cv}: cover vs {} boolean intersection volume = {vol:.2} mm3 (limit <= 2.0 mm3)",
                    b.part.name
                );
            }
        }
    }

    #[test]
    fn non_finite_input_fails_loudly() {
        let mat = test_cloth();
        let bad_grid = vec![
            vec![[0.0, 0.0, 100.0], [f64::NAN, 100.0, 100.0]],
            vec![[100.0, 0.0, 100.0], [100.0, 100.0, 100.0]],
        ];
        assert!(sim_cloth_sheet_ex("nan_test", mat, &bad_grid, &[(0, 0)], &[], &[], None, None, &ClothSolveConfig::default()).is_err());
    }
}
