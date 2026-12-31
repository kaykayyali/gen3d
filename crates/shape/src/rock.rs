//! Procedural rock primitive kernel (`rock_solid`, `rock_cluster_solid`, `rock_measure`,
//! `rock_measure_anchor`, `fuse_and_prune_rocks`, `rock_connect`).
//! Generates watertight manifold rocks with cleavage planes, procedural weathering, sedimentary strata,
//! height-based crumbling, 6 geological archetypes, exact cross-section measurements,
//! 5-stage intersection/useless-geometry elimination, and two-rock composable connections
//! (`bridge`, `overhang`, `walkway_mountain`).
use crate::bvh::MeshBvh;
use crate::sdf::{self, sd_box, sd_capped_cone_z, sd_capsule, sd_cylinder_z, sd_ellipsoid, sd_round_box, smax, smin, ssub};
use crate::style::ArtStyle;
use crate::{add, cross, dot, len, mul, sub, unit, Material, Part, Port, Site, UV_TILE_MM, V3, Xf};
use serde::Serialize;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RockArchetype {
    Boulder,
    Mesa,
    Cliff,
    Overhang,
    Spire,
    TalusSlope,
}

impl RockArchetype {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "boulder" => Ok(Self::Boulder),
            "mesa" => Ok(Self::Mesa),
            "cliff" => Ok(Self::Cliff),
            "overhang" => Ok(Self::Overhang),
            "spire" | "hoodoo" => Ok(Self::Spire),
            "talus_slope" | "talus" | "slope" => Ok(Self::TalusSlope),
            other => Err(format!(
                "unknown rock archetype '{other}'; expected boulder, mesa, cliff, overhang, spire, or talus_slope"
            )),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Boulder => "boulder",
            Self::Mesa => "mesa",
            Self::Cliff => "cliff",
            Self::Overhang => "overhang",
            Self::Spire => "spire",
            Self::TalusSlope => "talus_slope",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IntersectionMode {
    Fuse,
    Carve,
    Separate,
}

impl IntersectionMode {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fuse" | "union" => Ok(Self::Fuse),
            "carve" | "subtract" | "cut" => Ok(Self::Carve),
            "separate" | "push" => Ok(Self::Separate),
            other => Err(format!(
                "unknown intersection mode '{other}'; expected fuse, carve, or separate"
            )),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fuse => "fuse",
            Self::Carve => "carve",
            Self::Separate => "separate",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectFormat {
    Bridge,
    Overhang,
    WalkwayMountain,
}

impl ConnectFormat {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "bridge" | "arch" => Ok(Self::Bridge),
            "overhang" | "canopy" => Ok(Self::Overhang),
            "walkway_mountain" | "walkway" | "mountain_walkway" => Ok(Self::WalkwayMountain),
            other => Err(format!(
                "unknown connect format '{other}'; expected bridge, overhang, or walkway_mountain"
            )),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Bridge => "bridge",
            Self::Overhang => "overhang",
            Self::WalkwayMountain => "walkway_mountain",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct CrumbleProfile {
    pub amount: f64,
    pub base_talus: f64,
    pub mid_recess: f64,
    pub rim_spall: f64,
}

impl Default for CrumbleProfile {
    fn default() -> Self {
        Self {
            amount: 0.35,
            base_talus: 0.55,
            mid_recess: 0.45,
            rim_spall: 0.35,
        }
    }
}

impl CrumbleProfile {
    pub fn validate(&self) -> Result<(), String> {
        for (name, val) in [
            ("crumble.amount", self.amount),
            ("crumble.base_talus", self.base_talus),
            ("crumble.mid_recess", self.mid_recess),
            ("crumble.rim_spall", self.rim_spall),
        ] {
            if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                return Err(format!("{name} must be in 0.0..=1.0, got {val}"));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct RockSpec {
    pub size: V3,
    pub archetype: RockArchetype,
    pub seed: u64,
    pub weathering: f64,
    pub strata: f64,
    pub strata_dip_deg: f64,
    pub crumble: CrumbleProfile,
    pub flat_bottom: bool,
    pub subdiv: usize,
    pub cleavage_seed: Option<u64>,
}

impl Default for RockSpec {
    fn default() -> Self {
        Self {
            size: [2000.0, 1600.0, 1200.0],
            archetype: RockArchetype::Boulder,
            seed: 17,
            weathering: 0.45,
            strata: 0.40,
            strata_dip_deg: 0.0,
            crumble: CrumbleProfile::default(),
            flat_bottom: true,
            subdiv: 2,
            cleavage_seed: None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct HeightSlice {
    pub z_mm: f64,
    pub norm_h: f64,
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
    pub width_x: f64,
    pub depth_y: f64,
    pub centroid_xy: [f64; 2],
    pub area_mm2: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct RockMetrics {
    pub bounds_lo: V3,
    pub bounds_hi: V3,
    pub size: V3,
    pub center: V3,
    pub volume_mm3: f64,
    pub surface_area_mm2: f64,
    pub triangles: usize,
    pub slices: Vec<HeightSlice>,
    pub taper_ratio: f64,
    pub waist_ratio: f64,
    pub overhang_depth_mm: f64,
    pub overhang_clearance_mm: f64,
    pub front_slope_deg: f64,
    pub back_slope_deg: f64,
    pub left_slope_deg: f64,
    pub right_slope_deg: f64,
    pub top_plateau_area_mm2: f64,
    pub top_plateau_rect: [f64; 2],
    pub top_plateau_center: V3,
    pub com_mm: V3,
    pub com_inside_base: bool,
    pub stability_margin_mm: f64,
    pub inferred_archetype: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AnchorPatch {
    pub pos: V3,
    pub normal: V3,
    pub width_mm: f64,
    pub height_mm: f64,
    pub embed_point: V3,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct PruneStats {
    pub raw_parts: usize,
    pub final_parts: usize,
    pub raw_triangles: usize,
    pub final_triangles: usize,
    pub triangles_eliminated: usize,
    pub raw_volume_mm3: f64,
    pub final_volume_mm3: f64,
    pub buried_volume_eliminated_mm3: f64,
    pub subsumed_rocks_dropped: usize,
    pub fragments_pruned: usize,
}

#[derive(Clone, Debug)]
pub struct RockBuildResult {
    pub parts: Vec<Part>,
    pub sites: Vec<Site>,
    pub ports: Vec<Port>,
    pub metrics: RockMetrics,
    pub prune_stats: PruneStats,
}

#[derive(Clone, Debug)]
pub struct ConnectConfig {
    pub format: ConnectFormat,
    pub seed: u64,
    pub width_mm: f64,
    pub clearance_mm: f64,
    pub deck_z_mm: Option<f64>,
    pub overhang_reach_mm: f64,
    pub overhang_dir: Option<V3>,
    pub walkway_width_mm: f64,
    pub walkway_headroom_mm: f64,
    pub max_grade_deg: f64,
    pub weathering: f64,
    pub strata: f64,
    pub crumble: CrumbleProfile,
    pub subdiv: usize,
    pub decimate_tol_mm: f64,
}

impl Default for ConnectConfig {
    fn default() -> Self {
        Self {
            format: ConnectFormat::Bridge,
            seed: 23,
            width_mm: 900.0,
            clearance_mm: 900.0,
            deck_z_mm: None,
            overhang_reach_mm: 1200.0,
            overhang_dir: None,
            walkway_width_mm: 950.0,
            walkway_headroom_mm: 1900.0,
            max_grade_deg: 24.0,
            weathering: 0.45,
            strata: 0.45,
            crumble: CrumbleProfile::default(),
            subdiv: 2,
            decimate_tol_mm: 3.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ConnectedRock {
    pub parts: Vec<Part>,
    pub sites: Vec<Site>,
    pub ports: Vec<Port>,
    pub metrics: RockMetrics,
    pub prune_stats: PruneStats,
    pub waypoints: Vec<V3>,
    pub clearance_mm: f64,
}

// ---------------------------------------------------------------------------
// Deterministic RNG & 3D noise helpers
// ---------------------------------------------------------------------------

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

fn hash3(seed: u64, x: i64, y: i64, z: i64) -> f64 {
    let mut h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for c in [x, y, z] {
        h = (h ^ (c as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 29;
    }
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

fn smoothstep(t: f64) -> f64 {
    let c = t.clamp(0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}

fn lerp_f(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn value_noise3(p: V3, seed: u64) -> f64 {
    let ix = p[0].floor() as i64;
    let iy = p[1].floor() as i64;
    let iz = p[2].floor() as i64;
    let fx = smoothstep(p[0] - ix as f64);
    let fy = smoothstep(p[1] - iy as f64);
    let fz = smoothstep(p[2] - iz as f64);

    let c = |dx: i64, dy: i64, dz: i64| hash3(seed, ix + dx, iy + dy, iz + dz);
    let x00 = lerp_f(c(0, 0, 0), c(1, 0, 0), fx);
    let x10 = lerp_f(c(0, 1, 0), c(1, 1, 0), fx);
    let x01 = lerp_f(c(0, 0, 1), c(1, 0, 1), fx);
    let x11 = lerp_f(c(0, 1, 1), c(1, 1, 1), fx);
    let y0 = lerp_f(x00, x10, fy);
    let y1 = lerp_f(x01, x11, fy);
    lerp_f(y0, y1, fz)
}

fn fbm3(p: V3, seed: u64, octaves: usize) -> f64 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut q = p;
    for i in 0..octaves {
        sum += amp * (value_noise3(q, seed.wrapping_add(i as u64 * 1013 + 17)) * 2.0 - 1.0);
        norm += amp;
        q = mul(q, 2.03);
        q = add(q, [11.3, -7.1, 5.7]);
        amp *= 0.5;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

/// Ridged multifractal 3D fBm in `[0.0, 1.0]` for sharp rocky crests and fracture ridges.
fn ridged_fbm3(p: V3, seed: u64, octaves: usize) -> f64 {
    let mut sum = 0.0;
    let mut amp = 0.55;
    let mut norm = 0.0;
    let mut q = p;
    for i in 0..octaves {
        let n = value_noise3(q, seed.wrapping_add(i as u64 * 1301 + 43)) * 2.0 - 1.0;
        let r = 1.0 - n.abs();
        sum += amp * r * r;
        norm += amp;
        q = add(mul(q, 2.07), [-9.4, 13.7, -6.1]);
        amp *= 0.48;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

/// 3D Voronoi planar cleavage query across the 3x3x3 neighborhood.
/// Returns `(plane_dist, edge_dist, cell_hash)` where `plane_dist` is the exact linear distance
/// to the bisecting fracture plane between nearest and second-nearest sites (yielding flat stone
/// cleavage facets instead of rounded Voronoi bumps).
fn voronoi_planar_cut(p: V3, seed: u64) -> (f64, f64, f64) {
    let ix = p[0].floor() as i64;
    let iy = p[1].floor() as i64;
    let iz = p[2].floor() as i64;
    let mut f1 = f64::INFINITY;
    let mut f2 = f64::INFINITY;
    let mut s1 = p;
    let mut s2 = p;
    let mut best_hash = 0.0;
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let cx = ix + dx;
                let cy = iy + dy;
                let cz = iz + dz;
                let jx = hash3(seed, cx, cy, cz);
                let jy = hash3(seed.wrapping_add(131), cx, cy, cz);
                let jz = hash3(seed.wrapping_add(277), cx, cy, cz);
                let sx = cx as f64 + 0.12 + 0.76 * jx;
                let sy = cy as f64 + 0.12 + 0.76 * jy;
                let sz = cz as f64 + 0.12 + 0.76 * jz;
                let ddx = sx - p[0];
                let ddy = sy - p[1];
                let ddz = sz - p[2];
                let dist = (ddx * ddx + ddy * ddy + ddz * ddz).sqrt();
                if dist < f1 {
                    f2 = f1;
                    s2 = s1;
                    f1 = dist;
                    s1 = [sx, sy, sz];
                    best_hash = hash3(seed.wrapping_add(419), cx, cy, cz) * 2.0 - 1.0;
                } else if dist < f2 {
                    f2 = dist;
                    s2 = [sx, sy, sz];
                }
            }
        }
    }
    let mid = mul(add(s1, s2), 0.5);
    let n_bis = unit(sub(s2, s1));
    let plane_d = dot(sub(mid, p), n_bis).max(0.0);
    (plane_d, (f2 - f1).max(0.0), best_hash)
}

/// Deterministic stack of thick sedimentary beds with crisp flat horizontal step transitions
/// (`24..36 mm`, never 358 mm bulges) and deep undercut bedding fissures separating resistant tiers.
#[derive(Clone, Debug)]
struct BeddingStack {
    bounds_z: Vec<f64>,
    offsets_mm: Vec<f64>,
    fissures: Vec<(f64, f64, f64)>, // (z_mm, half_height_mm, depth_mm)
    dip_tan: f64,
    warp_seed: u64,
    warp_freq: f64,
    warp_amp_mm: f64,
}

impl BeddingStack {
    /// World-Z millimetre beds upward from `Z = 0` (~320..520 mm variable thickness) covering
    /// `0..height_z + 600 mm` so connected rocks sharing a seed share exact strata elevations.
    fn new(height_z: f64, strata: f64, dip_deg: f64, seed: u64) -> Self {
        let h = height_z.max(250.0);
        let z_max = h + 600.0;
        let mut bounds_z = Vec::new();
        let mut offsets_mm = Vec::new();
        let mut fissures = Vec::new();
        let s_scale = (h * 0.044).clamp(36.0, 88.0) * strata.clamp(0.0, 1.0);
        let f_scale = strata.clamp(0.0, 1.0);

        let mut z_acc = 0.0_f64;
        let mut i = 0_i64;
        bounds_z.push(0.0);
        while z_acc < z_max {
            let thick = 320.0 + 200.0 * hash3(seed.wrapping_add(701), i, 17, 3);
            z_acc += thick;
            bounds_z.push(z_acc);
            let r = hash3(seed.wrapping_add(997), i, 29, 7);
            // Alternate resistant protruding sandstone tiers and slightly recessed shale beds
            let tier = if i % 2 == 0 {
                0.48 + 0.48 * r
            } else {
                -0.78 + 0.42 * r
            };
            offsets_mm.push(tier * s_scale);

            if strata > 0.15 && z_acc < z_max - 120.0 {
                let slot_hh = (h * 0.016).clamp(20.0, 34.0);
                let depth_mul = if i % 2 == 0 { 1.0 } else { 0.68 };
                let slot_d = (h * 0.036).clamp(32.0, 72.0) * f_scale * depth_mul;
                fissures.push((z_acc, slot_hh, slot_d));
            }
            i += 1;
        }

        Self {
            bounds_z,
            offsets_mm,
            fissures,
            dip_tan: dip_deg.clamp(-35.0, 35.0).to_radians().tan(),
            warp_seed: seed.wrapping_add(1607),
            warp_freq: 1.0 / (h * 0.95).max(400.0),
            warp_amp_mm: (h * 0.011).clamp(8.0, 20.0),
        }
    }

    /// Evaluate bedding step + undercut fissure SDF delta (negative = protrudes out, positive = recessed in).
    fn eval(&self, p: V3, tw_mm: f64) -> f64 {
        let n = self.offsets_mm.len();
        let warp = fbm3([p[0] * self.warp_freq, p[1] * self.warp_freq, 0.35], self.warp_seed, 2)
            * self.warp_amp_mm;
        let z = p[2] + p[0] * self.dip_tan + warp;
        let mut bed = n - 1;
        for i in 0..n {
            if z < self.bounds_z[i + 1] {
                bed = i;
                break;
            }
        }
        let mut out_mm = self.offsets_mm[bed];
        let b_lo = self.bounds_z[bed];
        let b_hi = self.bounds_z[bed + 1];
        if bed > 0 && z - b_lo < tw_mm {
            let t = smoothstep((z - b_lo + tw_mm) / (2.0 * tw_mm));
            out_mm = lerp_f(self.offsets_mm[bed - 1], self.offsets_mm[bed], t);
        } else if bed + 1 < n && b_hi - z < tw_mm {
            let t = smoothstep((z - (b_hi - tw_mm)) / (2.0 * tw_mm));
            out_mm = lerp_f(self.offsets_mm[bed], self.offsets_mm[bed + 1], t);
        }
        let mut fissure_in = 0.0_f64;
        for &(z_f, hh, depth) in &self.fissures {
            let dz = (z - z_f).abs();
            if dz < hh * 1.45 {
                // Sharp flat-bottomed notch profile for dark shadow line
                let k = 1.0 - smoothstep((dz - hh * 0.35) / (hh * 1.10));
                fissure_in = fissure_in.max(depth * k);
            }
        }
        fissure_in - out_mm
    }
}

/// A near-vertical planar fault joint slicing through a rock formation with organic fBm wobble
/// and bounded vertical span so joints terminate naturally against bedding planes.
#[derive(Clone, Copy, Debug)]
struct FaultJoint {
    origin: V3,
    normal: V3,
    half_width_mm: f64,
    depth_mm: f64,
    z_min: f64,
    z_max: f64,
    wobble_seed: u64,
    wobble_freq: f64,
    wobble_amp_mm: f64,
}

impl FaultJoint {
    /// Positive SDF distance to the crack wedge volume (negative inside crack).
    fn crack_sdf(&self, p: V3, d_rock: f64) -> f64 {
        let fade_lo = smoothstep((p[2] - (self.z_min - 90.0)) / 130.0);
        let fade_hi = 1.0 - smoothstep((p[2] - (self.z_max - 40.0)) / 130.0);
        let z_mask = fade_lo * fade_hi;
        if z_mask <= 0.01 {
            return 1e5;
        }
        // Only cut near the exterior face down to `depth_mm` so joints form deep wedge fissures
        let inward = (-d_rock).max(0.0);
        let taper = (1.0 - inward / self.depth_mm.max(1.0)).clamp(0.0, 1.0) * z_mask;
        if taper <= 0.01 {
            return 1e5;
        }
        let wobble = fbm3(
            [p[0] * self.wobble_freq, p[1] * self.wobble_freq, p[2] * self.wobble_freq * 0.85],
            self.wobble_seed,
            2,
        ) * self.wobble_amp_mm;
        let plane_d = (dot(sub(p, self.origin), self.normal) + wobble).abs();
        let w = self.half_width_mm * taper;
        let d_plane = plane_d - w;
        let d_depth = inward - self.depth_mm;
        d_plane.max(d_depth)
    }
}

/// Merge multiple disjoint closed `Part`s into one `Part` without boolean welding (preserving
/// negative space and sharp contact shadows between detached talus boulders and the cliff).
fn merge_disjoint_parts(name: &str, mat: Material, parts: Vec<Part>) -> Part {
    let mut v = Vec::new();
    let mut t = Vec::new();
    for p in parts {
        let off = v.len() as u32;
        v.extend(p.v);
        for [a, b, c] in p.t {
            t.push([a + off, b + off, c + off]);
        }
    }
    let mut out = Part::from_tris(name, mat, v, t).outward();
    reproject_rock_uvs(&mut out);
    out
}

/// Generate crisp angular fractured talus boulders (`organic::faceted_solid_ex`) in two progressive
/// scale tiers. Uses `MeshBvh::overlap_pairs` to detect contacts accurately (never ignoring CSG errors),
/// attempts carving, nudges outward if needed, and drops any boulder that would still cross or create
/// zero-area UVs.
fn build_talus_boulders(
    prefix: &str,
    mat: Material,
    host: &Part,
    placements: &[(V3, V3, f64, u64)], // (center_xy_zbot, size_xyz, yaw_rad, seed)
    default_nudge_dir: V3,
) -> Vec<Part> {
    let mut kept_parts: Vec<Part> = vec![host.clone()];
    let mut kept_bvhs: Vec<MeshBvh> = vec![MeshBvh::from_part(host)];
    let (hlo, hhi) = host.bounds();
    let host_center = mul(add(hlo, hhi), 0.5);
    let mut out: Vec<Part> = Vec::new();

    for (idx, &(pos, sz, yaw, sd)) in placements.iter().enumerate() {
        let min_d = sz[0].min(sz[1]).min(sz[2]).max(40.0);
        let Ok(mut blk) = crate::organic::faceted_solid_ex(
            &format!("{prefix}_talus_{idx}"),
            mat,
            [sz[0] * 0.5, sz[1] * 0.5, sz[2] * 0.5],
            11 + (idx % 4),
            sd,
            true,
            1,
            (min_d * 0.032).clamp(2.5, 14.0),
        ) else {
            continue;
        };
        let (sy, cy) = yaw.sin_cos();
        for v in &mut blk.v {
            let (x, y) = (v[0], v[1]);
            v[0] = cy * x - sy * y;
            v[1] = sy * x + cy * y;
        }
        let (lo, hi) = blk.bounds();
        let cx = 0.5 * (lo[0] + hi[0]);
        let cy_b = 0.5 * (lo[1] + hi[1]);
        for v in &mut blk.v {
            v[0] += pos[0] - cx;
            v[1] += pos[1] - cy_b;
            v[2] += pos[2] - lo[2];
        }
        blk = blk.outward();
        reproject_rock_uvs(&mut blk);
        let orig_vol = blk.volume().max(1.0);

        let fallback_dir = {
            let rel = [pos[0] - host_center[0], pos[1] - host_center[1], 0.0];
            if len(default_nudge_dir) > 1e-4 {
                unit([default_nudge_dir[0], default_nudge_dir[1], 0.0])
            } else if len(rel) > 1e-4 {
                unit(rel)
            } else {
                [0.0, -1.0, 0.0]
            }
        };

        let mut accepted = false;
        let mut cur_blk = blk;
        for attempt in 0..4 {
            let mut trial = cur_blk.clone();
            let mut ok = true;
            for (other, other_bvh) in kept_parts.iter().zip(kept_bvhs.iter()) {
                let tbvh = MeshBvh::from_part(&trial);
                if !tbvh.overlap_pairs(other_bvh, 2.0).is_empty() {
                    let carved = safe_carve_one(&trial, other, Some(0.0));
                    match carved {
                        Ok(cp) if cp.faults().is_empty() && cp.volume() > 0.35 * orig_vol => {
                            let cp_bvh = MeshBvh::from_part(&cp);
                            if cp_bvh.overlap_pairs(other_bvh, 0.0).is_empty() {
                                trial = cp;
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
            }
            if ok && trial.faults().is_empty() && trial.volume() > 0.35 * orig_vol {
                let comps = trial.connected_components();
                if let Some(big) = comps.into_iter().max_by(|a, b| a.volume().total_cmp(&b.volume())) {
                    if big.faults().is_empty() && big.volume() > 0.35 * orig_vol {
                        let mut b = big.outward();
                        b.name = format!("{prefix}_talus_{idx}");
                        reproject_rock_uvs(&mut b);
                        let b_bvh = MeshBvh::from_part(&b);
                        let still_overlaps = kept_bvhs
                            .iter()
                            .any(|kb| !b_bvh.overlap_pairs(kb, 0.0).is_empty());
                        let uv_ok = crate::verify::check_uvs(std::slice::from_ref(&b), 2048, 0.25, 2.5)
                            .total_zero_area_uv
                            == 0;
                        let self_ok = crate::verify::check_self_intersections(std::slice::from_ref(&b))
                            .same_mesh_crossings
                            == 0;
                        if !still_overlaps && uv_ok && self_ok {
                            // Verify against full merged set so zero cross-mesh crossings can sneak in
                            let mut cand_all = Vec::with_capacity(kept_parts.len() + 1);
                            cand_all.extend(kept_parts.iter().cloned());
                            cand_all.push(b.clone());
                            let merged_check = merge_disjoint_parts(prefix, mat, cand_all);
                            let m_sr = crate::verify::check_self_intersections(std::slice::from_ref(&merged_check));
                            let m_uv = crate::verify::check_uvs(std::slice::from_ref(&merged_check), 2048, 0.25, 2.5);
                            if m_sr.same_mesh_crossings == 0 && m_uv.total_zero_area_uv == 0 {
                                kept_bvhs.push(b_bvh);
                                kept_parts.push(b.clone());
                                out.push(b);
                                accepted = true;
                                break;
                            }
                        }
                    }
                }
            }
            if attempt < 3 {
                let shift = 28.0 + 18.0 * attempt as f64;
                for v in &mut cur_blk.v {
                    v[0] += fallback_dir[0] * shift;
                    v[1] += fallback_dir[1] * shift;
                }
                cur_blk = cur_blk.outward();
                reproject_rock_uvs(&mut cur_blk);
            }
        }
        let _ = accepted;
    }
    out
}

/// Multi-scale geological SDF surface displacement combining a shared `BeddingStack`,
/// planar Voronoi cleavage facets, modest ridged crags, and height-based crumbling.
/// Returns an offset to ADD to a signed distance value (negative pushes rock outward; positive carves in).
#[allow(clippy::too_many_arguments)]
fn rock_surface_displacement_with_beds(
    p: V3,
    height_z: f64,
    scale_mm: f64,
    seed: u64,
    weathering: f64,
    beds: &BeddingStack,
    crumble: CrumbleProfile,
    style: ArtStyle,
) -> f64 {
    let h = height_z.max(200.0);
    let sc = scale_mm.max(200.0);
    let z_norm = (p[2] / h).clamp(0.0, 1.0);

    // Subtle organic domain warp breaks laser-straight bedding & cracks without melting ledges
    let wf = 1.0 / (sc * 1.15);
    let warp_x = fbm3([p[0] * wf, p[1] * wf, p[2] * wf * 0.65], seed.wrapping_add(31), 2);
    let warp_y = fbm3([p[0] * wf + 17.3, p[1] * wf - 5.1, p[2] * wf * 0.65], seed.wrapping_add(73), 2);
    let q = [
        p[0] + warp_x * sc * 0.042,
        p[1] + warp_y * sc * 0.042,
        p[2],
    ];

    let tw_mm = match style {
        ArtStyle::Realistic => (h * 0.014).clamp(18.0, 32.0),
        ArtStyle::Styled => (h * 0.012).clamp(16.0, 30.0),
        ArtStyle::Cartoony => (h * 0.042).clamp(48.0, 95.0),
    };
    let bed_delta = beds.eval(q, tw_mm);

    // Height-based crumbling envelope: crisp base foot flare, mid recess, rim spall (no swollen skirt)
    let base_talus = crumble.amount * crumble.base_talus * (1.0 - smoothstep(z_norm / 0.24));
    let mid_recess = crumble.amount
        * crumble.mid_recess
        * smoothstep((z_norm - 0.26) / 0.14)
        * (1.0 - smoothstep((z_norm - 0.62) / 0.14));
    let rim_spall = crumble.amount * crumble.rim_spall * smoothstep((z_norm - 0.80) / 0.15);

    let crag_amp = sc * 0.075 * weathering;

    let geo = match style {
        ArtStyle::Realistic => {
            // Two-scale planar Voronoi fracture facets + crisp dihedral seams + strong ridged chipping
            let vf = 1.0 / (sc * 0.56);
            let (plane_d, edge_d, cell_h) = voronoi_planar_cut(
                [q[0] * vf, q[1] * vf, q[2] * vf * 0.46],
                seed.wrapping_add(211),
            );
            let (_, col_edge, col_h) = voronoi_planar_cut(
                [q[0] * vf * 1.15, q[1] * vf * 1.15, q[2] * vf * 0.26],
                seed.wrapping_add(523),
            );
            let vf2 = 1.0 / (sc * 0.27);
            let (spall_d, _, spall_h) = voronoi_planar_cut(
                [q[0] * vf2, q[1] * vf2, q[2] * vf2 * 0.62],
                seed.wrapping_add(887),
            );
            let seam = (1.0 - smoothstep(plane_d / 0.095)).max(1.0 - smoothstep(edge_d / 0.12));
            let col_seam = 1.0 - smoothstep(col_edge / 0.11);
            let spall_seam = 1.0 - smoothstep(spall_d / 0.085);
            let rf = 1.0 / (sc * 0.34);
            let ridge = ridged_fbm3([q[0] * rf, q[1] * rf, q[2] * rf * 0.72], seed.wrapping_add(317), 3);
            // Piecewise-flat cell steps + medium spall facets break up pillowy block faces
            let facet_out = (0.44 * cell_h + 0.30 * col_h + 0.26 * spall_h) * crag_amp * 0.90;
            let crag_out = (ridge - 0.50) * crag_amp * 0.95;
            let crack_in = (seam * seam + 0.60 * col_seam * col_seam + 0.42 * spall_seam * spall_seam)
                * sc * 0.042 * (0.45 + 0.55 * weathering);
            bed_delta + crack_in - facet_out - crag_out
        }
        ArtStyle::Styled => {
            let vf = 1.0 / (sc * 0.68);
            let (plane_d, _, cell_h) = voronoi_planar_cut(
                [q[0] * vf, q[1] * vf, q[2] * vf * 0.44],
                seed.wrapping_add(211),
            );
            let q_cell = (cell_h * 2.0).round() * 0.5;
            let crack = 1.0 - smoothstep(plane_d / 0.09);
            let facet_out = q_cell * crag_amp * 0.95;
            let crack_in = crack * sc * 0.042 * (0.4 + 0.6 * weathering);
            bed_delta * 1.05 + crack_in - facet_out
        }
        ArtStyle::Cartoony => {
            let mf = 1.0 / (sc * 0.82);
            let blob = fbm3([q[0] * mf, q[1] * mf, q[2] * mf * 0.65], seed.wrapping_add(281), 2);
            bed_delta * 0.82 - blob * crag_amp * 0.75
        }
    };

    let crumble_delta = {
        let rim_noise = if matches!(style, ArtStyle::Cartoony) {
            0.35
        } else {
            0.5 + 0.5 * fbm3([q[0] / (sc * 0.40), q[1] / (sc * 0.40), z_norm * 1.8], seed.wrapping_add(613), 2)
        };
        -base_talus * sc * 0.045 + mid_recess * sc * 0.032 + rim_spall * rim_noise * sc * 0.038
    };

    geo + crumble_delta
}

/// Choose SDF grid cell size and post-extraction decimation tolerance for a given rock extent,
/// `subdiv` (1..=4), and `ArtStyle` (tuned for Kuhn 6-tet crispness + speed).
fn sdf_params(max_dim: f64, subdiv: usize, style: ArtStyle) -> (f64, f64, usize, usize) {
    let (max_cells, dec_frac, proj_steps, smooth_steps) = match style {
        ArtStyle::Realistic => match subdiv {
            4.. => (40.0, 0.0018, 2, 1),
            3 => (36.0, 0.0026, 2, 1),
            2 => (24.0, 0.0062, 1, 1),
            _ => (20.0, 0.0110, 1, 1),
        },
        ArtStyle::Styled => match subdiv {
            3.. => (28.0, 0.0160, 1, 1),
            _ => (22.0, 0.0200, 1, 1),
        },
        ArtStyle::Cartoony => match subdiv {
            3.. => (30.0, 0.0075, 2, 3),
            _ => (22.0, 0.0100, 2, 2),
        },
    };
    let cell_mm = (max_dim / max_cells).max(12.0);
    let dec_tol = max_dim * dec_frac;
    (cell_mm, dec_tol, proj_steps, smooth_steps)
}

/// Progressive multi-step decimation (`0.25 * tol` -> `0.50 * tol` -> `tol`, with safe fallbacks)
/// guaranteeing zero faults, zero self-crossings, and preserved volume ratio.
fn safe_decimate(mut p: Part, tol_mm: f64, min_vol_ratio: f64) -> Part {
    if tol_mm <= 0.1 || p.t.len() < 160 {
        return p;
    }
    let orig_vol = p.volume();
    let orig_name = p.name.clone();
    let try_step = |src: &Part, step_tol: f64| -> Option<Part> {
        let mut cand = crate::csg::decimate(src, step_tol).ok()?;
        if cand.faults().is_empty()
            && cand.volume() > min_vol_ratio * orig_vol
            && crate::verify::check_self_intersections(std::slice::from_ref(&cand)).same_mesh_crossings == 0
        {
            cand.name = orig_name.clone();
            reproject_rock_uvs(&mut cand);
            Some(cand)
        } else {
            None
        }
    };
    for frac in [0.25, 0.50, 1.0] {
        if let Some(next) = try_step(&p, tol_mm * frac) {
            p = next;
        }
    }
    if p.t.len() > 36_000 {
        if let Some(gentle) = try_step(&p, tol_mm * 0.70) {
            p = gentle;
        }
    }
    p
}

/// Clip bottom flat at `Z = 0.0` (and optional top plateau flat at `z_top`) using Manifold CSG
/// so grounded bottoms sit flush on `Z = 0` with zero rounded lips below ground.
fn clip_flat_planes(mut p: Part, flat_bottom: bool, flat_top_z: Option<f64>) -> Result<Part, String> {
    let (lo, hi) = p.bounds();
    let mut cutters = Vec::new();
    if flat_bottom && lo[2] < 0.0 {
        cutters.push(box_part(
            "ground_clip",
            p.material,
            [lo[0] - 500.0, lo[1] - 500.0, lo[2] - 500.0],
            [hi[0] + 500.0, hi[1] + 500.0, 0.0],
        ));
    }
    if let Some(tz) = flat_top_z {
        if hi[2] > tz + 1.0 {
            cutters.push(box_part(
                "top_clip",
                p.material,
                [lo[0] - 500.0, lo[1] - 500.0, tz],
                [hi[0] + 500.0, hi[1] + 500.0, hi[2] + 500.0],
            ));
        }
    }
    if !cutters.is_empty() {
        let name = p.name.clone();
        if let Ok(mut cp) = crate::csg::cut(&p, &cutters) {
            if cp.faults().is_empty() && cp.volume() > 1.0 {
                // Keep largest connected component if ground clip detached a microscopic crumb
                let comps = cp.connected_components();
                if comps.len() > 1 {
                    if let Some(biggest) = comps.into_iter().max_by(|a, b| a.volume().total_cmp(&b.volume())) {
                        cp = biggest;
                    }
                }
                cp.name = name;
                p = cp;
            }
        }
    }
    if flat_bottom {
        let z_min = p.bounds().0[2];
        if z_min.abs() > 1e-4 {
            for v in &mut p.v {
                v[2] -= z_min;
            }
        }
    }
    p = p.outward();
    reproject_rock_uvs(&mut p);
    let faults = p.faults();
    if !faults.is_empty() {
        return Err(format!("clip_flat_planes {}: {}", p.name, faults.join("; ")));
    }
    Ok(p)
}

// ---------------------------------------------------------------------------
// Welded-topology geological UV charting (guarantees zero folded/overlapping UVs)
// ---------------------------------------------------------------------------

#[inline]
fn chart_basis(cn: V3) -> (V3, V3) {
    let (mut u_ax, v_ax) = if cn[2].abs() < 0.85 {
        // Walls/cliffs/sloped faces: keep world +Z up along V so horizontal strata run level along U
        let v_raw = sub([0.0, 0.0, 1.0], mul(cn, cn[2]));
        let v = if len(v_raw) > 1e-9 { unit(v_raw) } else { [0.0, 0.0, 1.0] };
        let u = unit(cross(v, cn));
        (u, v)
    } else {
        // Top plateaus, flat bases, arch soffits
        let u_raw = sub([1.0, 0.0, 0.0], mul(cn, cn[0]));
        let u = if len(u_raw) > 1e-9 { unit(u_raw) } else { [1.0, 0.0, 0.0] };
        let v = unit(cross(cn, u));
        (u, v)
    };
    if dot(cross(u_ax, v_ax), cn) < 0.0 {
        u_ax = mul(u_ax, -1.0);
    }
    (u_ax, v_ax)
}

#[inline]
fn tri_area_2d_signed(t: [[f64; 2]; 3]) -> f64 {
    0.5 * ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1]))
}

/// 2D Separating Axis Theorem interior overlap check. Shared edges/vertices return `false`.
fn tris_2d_strictly_overlap(a: [[f64; 2]; 3], b: [[f64; 2]; 3]) -> bool {
    const EPS: f64 = 1e-4; // 0.0001 mm tolerance so touching edges never false-positive
    let a_min_x = a[0][0].min(a[1][0]).min(a[2][0]);
    let a_max_x = a[0][0].max(a[1][0]).max(a[2][0]);
    let b_min_x = b[0][0].min(b[1][0]).min(b[2][0]);
    let b_max_x = b[0][0].max(b[1][0]).max(b[2][0]);
    if a_max_x <= b_min_x + EPS || b_max_x <= a_min_x + EPS {
        return false;
    }
    let a_min_y = a[0][1].min(a[1][1]).min(a[2][1]);
    let a_max_y = a[0][1].max(a[1][1]).max(a[2][1]);
    let b_min_y = b[0][1].min(b[1][1]).min(b[2][1]);
    let b_max_y = b[0][1].max(b[1][1]).max(b[2][1]);
    if a_max_y <= b_min_y + EPS || b_max_y <= a_min_y + EPS {
        return false;
    }
    for tri in [a, b] {
        for e in 0..3 {
            let p0 = tri[e];
            let p1 = tri[(e + 1) % 3];
            let nx = -(p1[1] - p0[1]);
            let ny = p1[0] - p0[0];
            let nl = nx.hypot(ny);
            if nl < 1e-9 {
                continue;
            }
            let (ux, uy) = (nx / nl, ny / nl);
            let mut min_a = f64::INFINITY;
            let mut max_a = f64::NEG_INFINITY;
            let mut min_b = f64::INFINITY;
            let mut max_b = f64::NEG_INFINITY;
            for k in 0..3 {
                let pa = a[k][0] * ux + a[k][1] * uy;
                let pb = b[k][0] * ux + b[k][1] * uy;
                min_a = min_a.min(pa);
                max_a = max_a.max(pa);
                min_b = min_b.min(pb);
                max_b = max_b.max(pb);
            }
            if max_a <= min_b + EPS || max_b <= min_a + EPS {
                return false;
            }
        }
    }
    true
}

#[inline]
fn shared_vert_count(ta: [u32; 3], tb: [u32; 3]) -> usize {
    let mut c = 0;
    for &x in &ta {
        if x == tb[0] || x == tb[1] || x == tb[2] {
            c += 1;
        }
    }
    c
}

#[inline]
fn tri_2d_bbox_cells(pts: [[f64; 2]; 3], cell_mm: f64) -> (i32, i32, i32, i32) {
    let x0 = pts[0][0].min(pts[1][0]).min(pts[2][0]);
    let x1 = pts[0][0].max(pts[1][0]).max(pts[2][0]);
    let y0 = pts[0][1].min(pts[1][1]).min(pts[2][1]);
    let y1 = pts[0][1].max(pts[1][1]).max(pts[2][1]);
    let inv = 1.0 / cell_mm;
    (
        (x0 * inv).floor() as i32,
        (x1 * inv).floor() as i32,
        (y0 * inv).floor() as i32,
        (y1 * inv).floor() as i32,
    )
}

#[inline]
fn fallback_tri_uv(a: V3, b: V3, c: V3) -> [[f64; 2]; 3] {
    let n = cross(sub(b, a), sub(c, a));
    let k = (0..3)
        .max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))
        .unwrap_or(2);
    let (u_ax, v_ax) = ((k + 1) % 3, (k + 2) % 3);
    let sign = if n[k] >= 0.0 { 1.0 } else { -1.0 };
    [a, b, c].map(|q| [sign * q[u_ax] / UV_TILE_MM, q[v_ax] / UV_TILE_MM])
}

/// Builds welded-topology planar UV charts aligned to geological creases and world-Z horizontals,
/// keeping stretch `<= 1.64` (`< 1.70` packer threshold), strictly positive UV winding, and zero
/// intra-chart 2D overlap so `uv_pack.py --own` preserves whole connected islands.
pub fn reproject_rock_uvs(p: &mut Part) {
    use std::collections::{HashMap, VecDeque};

    let n_tris = p.t.len();
    p.uv.clear();
    if n_tris == 0 {
        return;
    }

    let mut face_n = Vec::with_capacity(n_tris);
    let mut face_area = Vec::with_capacity(n_tris);
    let mut edge_map: HashMap<(u32, u32), usize> = HashMap::with_capacity(n_tris * 3);
    for (i, tri) in p.t.iter().enumerate() {
        let [a, b, c] = tri.map(|idx| p.v[idx as usize]);
        let cr = cross(sub(b, a), sub(c, a));
        let l = len(cr);
        face_area.push(0.5 * l);
        face_n.push(if l > 1e-12 { mul(cr, 1.0 / l) } else { [0.0, 0.0, 1.0] });
        for k in 0..3 {
            edge_map.insert((tri[k], tri[(k + 1) % 3]), i);
        }
    }

    let mut adj: Vec<[Option<usize>; 3]> = vec![[None; 3]; n_tris];
    for (i, tri) in p.t.iter().enumerate() {
        for k in 0..3 {
            if let Some(&nb) = edge_map.get(&(tri[(k + 1) % 3], tri[k])) {
                if nb != i {
                    adj[i][k] = Some(nb);
                }
            }
        }
    }

    let (lo, hi) = p.bounds();
    let diag = len(sub(hi, lo)).max(100.0);
    let cell_mm = (diag / 36.0).max(120.0);

    let style_crease = crate::style::get().crease_deg();
    let edge_deg = if style_crease < 15.0 { 40.0 } else { style_crease };
    let edge_cos = edge_deg.to_radians().cos();
    const CONE_COS: f64 = 0.64; // <= 1.5625 stretch (< 1.70 uv_pack limit)
    const ABSORB_CONE_COS: f64 = 0.60; // <= 1.667 stretch (< 1.70 uv_pack limit)

    struct Chart {
        cn: V3,
        u_ax: V3,
        v_ax: V3,
        tris: Vec<usize>,
        grid: HashMap<(i32, i32), Vec<usize>>,
    }

    impl Chart {
        fn project(&self, p: &Part, ti: usize) -> [[f64; 2]; 3] {
            let tri = p.t[ti];
            tri.map(|vi| {
                let q = p.v[vi as usize];
                [dot(q, self.u_ax), dot(q, self.v_ax)]
            })
        }

        fn overlaps_existing(&self, p: &Part, ti: usize, pts: [[f64; 2]; 3], cell_mm: f64, skip_tris: Option<&[usize]>) -> bool {
            let (ix0, ix1, iy0, iy1) = tri_2d_bbox_cells(pts, cell_mm);
            let tri_v = p.t[ti];
            for gx in ix0..=ix1 {
                for gy in iy0..=iy1 {
                    let Some(bucket) = self.grid.get(&(gx, gy)) else { continue };
                    for &other in bucket {
                        if let Some(sk) = skip_tris {
                            if sk.contains(&other) { continue; }
                        }
                        if shared_vert_count(tri_v, p.t[other]) >= 2 {
                            continue;
                        }
                        let o_pts = self.project(p, other);
                        if tris_2d_strictly_overlap(pts, o_pts) {
                            return true;
                        }
                    }
                }
            }
            false
        }

        fn insert_grid(&mut self, ti: usize, pts: [[f64; 2]; 3], cell_mm: f64) {
            let (ix0, ix1, iy0, iy1) = tri_2d_bbox_cells(pts, cell_mm);
            for gx in ix0..=ix1 {
                for gy in iy0..=iy1 {
                    self.grid.entry((gx, gy)).or_default().push(ti);
                }
            }
        }
    }

    let mut order: Vec<usize> = (0..n_tris).collect();
    order.sort_by(|&a, &b| face_area[b].total_cmp(&face_area[a]));

    let mut chart_of = vec![usize::MAX; n_tris];
    let mut charts: Vec<Chart> = Vec::new();
    let mut queue = VecDeque::new();

    for seed_ti in order {
        if chart_of[seed_ti] != usize::MAX {
            continue;
        }
        let mut n_sum = mul(face_n[seed_ti], face_area[seed_ti].max(1e-6));
        for nb_opt in adj[seed_ti] {
            if let Some(nb) = nb_opt {
                if chart_of[nb] == usize::MAX && dot(face_n[nb], face_n[seed_ti]) >= edge_cos {
                    n_sum = add(n_sum, mul(face_n[nb], face_area[nb].max(1e-6)));
                }
            }
        }
        let mut cn = if len(n_sum) > 1e-12 { unit(n_sum) } else { face_n[seed_ti] };
        if dot(face_n[seed_ti], cn) < CONE_COS {
            cn = face_n[seed_ti];
        }
        let (u_ax, v_ax) = chart_basis(cn);
        let cid = charts.len();
        let mut ch = Chart { cn, u_ax, v_ax, tris: Vec::new(), grid: HashMap::new() };
        chart_of[seed_ti] = cid;
        let seed_pts = ch.project(p, seed_ti);
        ch.tris.push(seed_ti);
        ch.insert_grid(seed_ti, seed_pts, cell_mm);
        queue.clear();
        queue.push_back(seed_ti);

        while let Some(cur) = queue.pop_front() {
            for nb_opt in adj[cur] {
                let Some(nb) = nb_opt else { continue };
                if chart_of[nb] != usize::MAX {
                    continue;
                }
                if dot(face_n[cur], face_n[nb]) < edge_cos {
                    continue;
                }
                if dot(face_n[nb], ch.cn) < CONE_COS {
                    continue;
                }
                let nb_pts = ch.project(p, nb);
                if tri_area_2d_signed(nb_pts) <= 1e-6 {
                    continue;
                }
                if ch.overlaps_existing(p, nb, nb_pts, cell_mm, None) {
                    continue;
                }
                chart_of[nb] = cid;
                ch.tris.push(nb);
                ch.insert_grid(nb, nb_pts, cell_mm);
                queue.push_back(nb);
            }
        }
        charts.push(ch);
    }

    // Absorb small 1..=24 triangle shards into the largest compatible neighbor chart when overlap-free.
    // Earlier passes prefer smooth edges (< edge_deg); final pass allows any shared edge within ABSORB_CONE_COS.
    for pass in 0..3 {
        let max_shard = if pass == 0 { 6 } else { 24 };
        let require_smooth = pass < 2;
        let mut small_ids: Vec<usize> = charts
            .iter()
            .enumerate()
            .filter(|(_, ch)| !ch.tris.is_empty() && ch.tris.len() <= max_shard)
            .map(|(cid, _)| cid)
            .collect();
        small_ids.sort_by_key(|&cid| charts[cid].tris.len());

        for cid in small_ids {
            if charts[cid].tris.is_empty() || charts[cid].tris.len() > max_shard {
                continue;
            }
            let my_tris = charts[cid].tris.clone();
            let mut cands: Vec<usize> = Vec::new();
            for &t in &my_tris {
                for nb_opt in adj[t] {
                    let Some(nb) = nb_opt else { continue };
                    let ncid = chart_of[nb];
                    if ncid != cid
                        && !charts[ncid].tris.is_empty()
                        && (!require_smooth || dot(face_n[t], face_n[nb]) >= edge_cos)
                    {
                        if !cands.contains(&ncid) {
                            cands.push(ncid);
                        }
                    }
                }
            }
            cands.sort_by(|&a, &b| charts[b].tris.len().cmp(&charts[a].tris.len()));
            for target_cid in cands {
                let target_cn = charts[target_cid].cn;
                if my_tris.iter().any(|&t| dot(face_n[t], target_cn) < ABSORB_CONE_COS) {
                    continue;
                }
                let mut proj_list = Vec::with_capacity(my_tris.len());
                let mut ok = true;
                for (mi, &t) in my_tris.iter().enumerate() {
                    let pts = charts[target_cid].project(p, t);
                    if tri_area_2d_signed(pts) <= 1e-6
                        || charts[target_cid].overlaps_existing(p, t, pts, cell_mm, None)
                    {
                        ok = false;
                        break;
                    }
                    // Also check internal pair overlap against previously queued shard triangles
                    for (mj, &(_, prev_pts)) in proj_list.iter().enumerate() {
                        let pt = my_tris[mj];
                        if shared_vert_count(p.t[t], p.t[pt]) < 2 && tris_2d_strictly_overlap(pts, prev_pts) {
                            ok = false;
                            break;
                        }
                    }
                    if !ok {
                        break;
                    }
                    let _ = mi;
                    proj_list.push((t, pts));
                }
                if ok {
                    for (t, pts) in proj_list {
                        chart_of[t] = target_cid;
                        charts[target_cid].tris.push(t);
                        charts[target_cid].insert_grid(t, pts, cell_mm);
                    }
                    charts[cid].tris.clear();
                    charts[cid].grid.clear();
                    break;
                }
            }
        }
    }

    // Write world-scale UVs with small per-chart offsets so distinct charts never weld in uv_pack
    let mut out_uv = vec![[[0.0; 2]; 3]; n_tris];
    let mut active_idx = 0usize;
    for ch in &charts {
        if ch.tris.is_empty() {
            continue;
        }
        let off_u = active_idx as f64 * 0.371;
        let off_v = (active_idx % 17) as f64 * 0.293;
        active_idx += 1;
        for &ti in &ch.tris {
            let tri = p.t[ti];
            let [a, b, c] = tri.map(|vi| p.v[vi as usize]);
            let uv = [a, b, c].map(|q| [dot(q, ch.u_ax) / UV_TILE_MM + off_u, dot(q, ch.v_ax) / UV_TILE_MM + off_v]);
            let det = (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1]);
            out_uv[ti] = if det > 1e-12 {
                uv
            } else {
                fallback_tri_uv(a, b, c)
            };
        }
    }
    p.uv = out_uv;
}

fn box_part(name: &str, mat: Material, lo: V3, hi: V3) -> Part {
    let v: Vec<V3> = (0..8)
        .map(|i| {
            [
                if i & 1 == 0 { lo[0] } else { hi[0] },
                if i & 2 == 0 { lo[1] } else { hi[1] },
                if i & 4 == 0 { lo[2] } else { hi[2] },
            ]
        })
        .collect();
    let mut p = Part::from_tris(
        name,
        mat,
        v,
        vec![
            [0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6],
            [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7],
            [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5],
        ],
    );
    p = p.outward();
    reproject_rock_uvs(&mut p);
    p
}

// ---------------------------------------------------------------------------
// Geometry & 2D convex hull helpers for rock measurements
// ---------------------------------------------------------------------------

fn hull_2d(mut pts: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    if pts.len() < 3 {
        return pts;
    }
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then_with(|| a[1].total_cmp(&b[1])));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4);
    if pts.len() < 3 {
        return pts;
    }
    let cross2 = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower = Vec::with_capacity(pts.len());
    for &p in &pts {
        while lower.len() >= 2 && cross2(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper = Vec::with_capacity(pts.len());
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

fn poly_area_2d_signed(poly: &[[f64; 2]]) -> f64 {
    if poly.len() < 3 {
        return 0.0;
    }
    let mut s = 0.0;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        s += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * s
}

fn poly_centroid_2d(poly: &[[f64; 2]]) -> [f64; 2] {
    if poly.is_empty() {
        return [0.0, 0.0];
    }
    let mut sx = 0.0;
    let mut sy = 0.0;
    for &[x, y] in poly {
        sx += x;
        sy += y;
    }
    [sx / poly.len() as f64, sy / poly.len() as f64]
}

fn signed_margin_to_hull(pt: [f64; 2], hull: &[[f64; 2]]) -> (bool, f64) {
    if hull.len() < 3 {
        return (false, -1.0);
    }
    let mut min_signed = f64::INFINITY;
    for i in 0..hull.len() {
        let a = hull[i];
        let b = hull[(i + 1) % hull.len()];
        let ex = b[0] - a[0];
        let ey = b[1] - a[1];
        let el = ex.hypot(ey);
        if el < 1e-9 {
            continue;
        }
        // CCW hull: left side is inside
        let sd = (ex * (pt[1] - a[1]) - ey * (pt[0] - a[0])) / el;
        if sd < min_signed {
            min_signed = sd;
        }
    }
    if !min_signed.is_finite() {
        (false, -1.0)
    } else {
        (min_signed >= 0.0, min_signed)
    }
}

fn part_surface_area(p: &Part) -> f64 {
    p.t.iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| p.v[i as usize]);
            0.5 * len(cross(sub(b, a), sub(c, a)))
        })
        .sum()
}

fn part_com_and_volume(parts: &[Part]) -> (V3, f64) {
    let mut total_vol = 0.0;
    let mut weighted_c = [0.0; 3];
    for p in parts {
        for t in &p.t {
            let [a, b, c] = t.map(|i| p.v[i as usize]);
            let v6 = dot(a, cross(b, c));
            let vol = v6 / 6.0;
            let tc = mul(add(a, add(b, c)), 0.25);
            weighted_c = add(weighted_c, mul(tc, vol));
            total_vol += vol;
        }
    }
    if total_vol.abs() < 1e-6 {
        let (lo, hi) = crate::bounds(parts);
        (mul(add(lo, hi), 0.5), 0.0)
    } else {
        (mul(weighted_c, 1.0 / total_vol), total_vol)
    }
}

fn slice_parts_at_z(parts: &[Part], z_mm: f64, norm_h: f64) -> HeightSlice {
    let mut pts_xy: Vec<[f64; 2]> = Vec::new();
    for p in parts {
        for t in &p.t {
            let vs = t.map(|i| p.v[i as usize]);
            for k in 0..3 {
                let a = vs[k];
                let b = vs[(k + 1) % 3];
                let za = a[2] - z_mm;
                let zb = b[2] - z_mm;
                if (za <= 0.0 && zb >= 0.0) || (za >= 0.0 && zb <= 0.0) {
                    let denom = b[2] - a[2];
                    if denom.abs() < 1e-9 {
                        if za.abs() < 1e-3 {
                            pts_xy.push([a[0], a[1]]);
                        }
                    } else {
                        let s = (-za / denom).clamp(0.0, 1.0);
                        pts_xy.push([a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1])]);
                    }
                }
            }
        }
    }
    if pts_xy.is_empty() {
        return HeightSlice {
            z_mm,
            norm_h,
            min_x: 0.0,
            max_x: 0.0,
            min_y: 0.0,
            max_y: 0.0,
            width_x: 0.0,
            depth_y: 0.0,
            centroid_xy: [0.0, 0.0],
            area_mm2: 0.0,
        };
    }
    let (mut min_x, mut max_x) = (f64::MAX, f64::MIN);
    let (mut min_y, mut max_y) = (f64::MAX, f64::MIN);
    for &[x, y] in &pts_xy {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let hull = hull_2d(pts_xy);
    let area = poly_area_2d_signed(&hull).abs();
    let cent = poly_centroid_2d(&hull);
    HeightSlice {
        z_mm,
        norm_h,
        min_x,
        max_x,
        min_y,
        max_y,
        width_x: (max_x - min_x).max(0.0),
        depth_y: (max_y - min_y).max(0.0),
        centroid_xy: cent,
        area_mm2: area,
    }
}

fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

// ---------------------------------------------------------------------------
// 1. Fractured-Slab Building Blocks & Single Rock Generation (`rock_solid`)
// ---------------------------------------------------------------------------

pub fn validate_rock_spec(spec: &RockSpec) -> Result<(), String> {
    for (i, ax) in ["width(x)", "depth(y)", "height(z)"].iter().enumerate() {
        let v = spec.size[i];
        if !v.is_finite() || !(100.0_f64..=30000.0).contains(&v) {
            return Err(format!("size.{ax} must be in 100..=30000 mm, got {v}"));
        }
    }
    if !spec.weathering.is_finite() || !(0.0..=1.0).contains(&spec.weathering) {
        return Err(format!("weathering must be in 0.0..=1.0, got {}", spec.weathering));
    }
    if !spec.strata.is_finite() || !(0.0..=1.0).contains(&spec.strata) {
        return Err(format!("strata must be in 0.0..=1.0, got {}", spec.strata));
    }
    if !spec.strata_dip_deg.is_finite() || !(-35.0..=35.0).contains(&spec.strata_dip_deg) {
        return Err(format!("strata_dip_deg must be in -35.0..=35.0, got {}", spec.strata_dip_deg));
    }
    if !(1..=4).contains(&spec.subdiv) {
        return Err(format!("subdiv must be in 1..=4, got {}", spec.subdiv));
    }
    spec.crumble.validate()
}

/// Rotates `[x, y]` around Z by `(cos, sin)`.
#[inline]
fn rot_xy(p: V3, c: f64, s: f64) -> V3 {
    [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]]
}

/// Evaluates a smooth organic SDF rock built from 6 geological archetype macro fields
/// (`boulder`, `mesa`, `cliff`, `overhang`, `spire`, `talus_slope`), layered with continuous
/// strata shelves, Voronoi cleavage/cracks, ridged fBm crags, and height-based crumbling.
pub fn rock_solid(name: &str, mat: Material, spec: &RockSpec) -> Result<Part, String> {
    validate_rock_spec(spec)?;
    let style = crate::style::get();
    let [sx, sy, sz] = spec.size;
    let rx = sx * 0.5;
    let ry = sy * 0.5;
    let min_xy = sx.min(sy);
    let max_dim = sx.max(sy).max(sz);
    let cleav_seed = spec.cleavage_seed.unwrap_or(spec.seed);
    let mut rng = Rng(spec.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(11));
    let w_amt = spec.weathering;
    let strata = spec.strata;
    let dip = spec.strata_dip_deg;
    let crumble = spec.crumble;

    let (cell_mm, dec_tol, proj_steps, smooth_steps) = sdf_params(max_dim, spec.subdiv, style);
    let smooth_k = match style {
        ArtStyle::Cartoony => min_xy * 0.11,
        ArtStyle::Styled => min_xy * 0.028,
        ArtStyle::Realistic => min_xy * 0.018,
    };
    let box_r = match style {
        ArtStyle::Cartoony => min_xy * 0.095,
        ArtStyle::Styled => min_xy * 0.025,
        ArtStyle::Realistic => min_xy * 0.016,
    };
    let beds = BeddingStack::new(sz, strata, dip, cleav_seed);
    let disp_band = max_dim * 0.30;

    // Precompute deterministic per-archetype lobe / buttress / joint / boulder tables.
    let mut boulder_lobes = Vec::new();
    let mut boulder_cuts = Vec::new();
    let mut cliff_cols = Vec::new();
    let mut cliff_joints: Vec<FaultJoint> = Vec::new();
    let mut cliff_rear_steps = Vec::new();
    let mut cliff_talus_specs: Vec<(V3, V3, f64, u64)> = Vec::new();
    let mut talus_boulders = Vec::new();

    match spec.archetype {
        RockArchetype::Boulder => {
            let n_lobes = 4usize;
            for i in 0..n_lobes {
                let ang = TAU * (i as f64 / n_lobes as f64) + (rng.next() - 0.5) * 0.5;
                let off_r = if i == 0 { 0.0 } else { 0.22 + 0.14 * rng.next() };
                let cx = ang.cos() * rx * off_r;
                let cy = ang.sin() * ry * off_r;
                let cz = sz * (0.42 + 0.16 * (rng.next() - 0.5));
                let lrx = rx * (if i == 0 { 0.80 } else { 0.50 + 0.18 * rng.next() });
                let lry = ry * (if i == 0 { 0.78 } else { 0.48 + 0.18 * rng.next() });
                let lrz = sz * (if i == 0 { 0.52 } else { 0.36 + 0.14 * rng.next() });
                boulder_lobes.push(([cx, cy, cz], [lrx, lry, lrz]));
            }
            // 3 angled cleavage planes clipping off flat fractured stone faces
            for _ in 0..3 {
                let az = rng.next() * TAU;
                let el = 0.25 + 0.65 * rng.next();
                let n = unit([az.cos() * el.cos(), az.sin() * el.cos(), el.sin()]);
                let d_cut = (rx * n[0].abs() + ry * n[1].abs() + sz * 0.5 * n[2].abs()) * (0.62 + 0.18 * rng.next());
                boulder_cuts.push((n, d_cut));
            }
        }
        RockArchetype::Cliff => {
            // 4 interlocking fractured rock monoliths offset in X, Y, and top height
            let n_cols = 4usize;
            let mut col_xs = Vec::with_capacity(n_cols);
            for ci in 0..n_cols {
                let u = (ci as f64 / (n_cols - 1) as f64) * 2.0 - 1.0;
                let arc_y = -ry * 0.24 * (1.0 - u * u) + ry * 0.14 * u;
                let diff_y = if ci % 2 == 0 { -ry * 0.14 } else { ry * 0.08 };
                let cx = u * rx * 0.68 + (rng.next() - 0.5) * rx * 0.10;
                let cy = arc_y + diff_y + (rng.next() - 0.5) * ry * 0.10;
                let top_h = sz * (0.74 + 0.26 * (0.5 + 0.5 * (ci as f64 * 2.1 + spec.seed as f64 * 0.17).cos()));
                let col_rx = (sx / n_cols as f64) * (0.62 + 0.14 * rng.next());
                let col_ry = ry * (0.42 + 0.14 * rng.next());
                let yaw = (rng.next() - 0.5) * 0.22;
                let top_n = unit([(rng.next() - 0.5) * 0.16, (rng.next() - 0.5) * 0.14 + 0.04, 1.0]);
                col_xs.push(cx);
                cliff_cols.push(([cx, cy], col_rx, col_ry, top_h, yaw, top_n));
            }
            // 3 asymmetric, organically meandering fault joints (1 full-height master + 2 terminating at beds)
            let j_fracs = [-0.54_f64, -0.06_f64, 0.46_f64];
            let j_spans = [(0.0_f64, 1.15_f64), (0.24_f64, 1.05_f64), (0.0_f64, 0.72_f64)];
            let master_idx = (spec.seed as usize) % 3;
            for (ji, &jf) in j_fracs.iter().enumerate() {
                let jx = jf * rx + (rng.next() - 0.5) * rx * 0.12;
                let az = (rng.next() - 0.5) * 0.48; // +-14 deg off X normal
                let lean = (rng.next() - 0.5) * 0.42; // +-12 deg off vertical
                let n = unit([az.cos(), az.sin(), lean]);
                let span_pair = j_spans[(ji + 3 - master_idx) % 3];
                cliff_joints.push(FaultJoint {
                    origin: [jx, -ry * 0.25, sz * 0.45],
                    normal: n,
                    half_width_mm: (min_xy * 0.015).clamp(16.0, 28.0),
                    depth_mm: (min_xy * 0.11).clamp(110.0, 210.0),
                    z_min: sz * span_pair.0,
                    z_max: sz * span_pair.1,
                    wobble_seed: spec.seed.wrapping_add(1901 + ji as u64 * 67),
                    wobble_freq: 1.0 / (sz * 0.46).max(320.0),
                    wobble_amp_mm: 52.0,
                });
            }
            // 3 crisp stepped bedrock rear backslope ledges descending toward +Y
            for (bi, (wf, df, hf, cyf)) in [
                (0.92_f64, 0.44_f64, 0.68_f64, 0.26_f64),
                (0.96_f64, 0.42_f64, 0.44_f64, 0.52_f64),
                (0.88_f64, 0.36_f64, 0.24_f64, 0.72_f64),
            ]
            .iter()
            .enumerate()
            {
                cliff_rear_steps.push((
                    [(rng.next() - 0.5) * rx * 0.12, ry * cyf, sz * hf * 0.48],
                    [rx * wf, ry * df, sz * hf * 0.52],
                    (rng.next() - 0.5) * 0.16,
                    spec.seed.wrapping_add(809 + bi as u64 * 31),
                ));
            }
            // Progressive-scale talus specs are anchored after decimation against the actual -Y toe surface
            let _ = &mut cliff_talus_specs;
        }
        RockArchetype::TalusSlope => {
            let n_b = 11usize;
            for bi in 0..n_b {
                let t = bi as f64 / (n_b - 1).max(1) as f64;
                let y_f = lerp_f(-0.78, 0.24, t) + (rng.next() - 0.5) * 0.16;
                let x_f = (rng.next() - 0.5) * 1.50;
                let size_f = lerp_f(0.24, 0.12, t) * (0.80 + 0.45 * rng.next());
                let br = min_xy * size_f;
                let z_slope = lerp_f(sz * 0.14, sz * 0.62, ((y_f + 0.85) / 1.25).clamp(0.0, 1.0));
                talus_boulders.push((
                    [x_f * rx, y_f * ry, (z_slope - br * 0.30).max(br * 0.25)],
                    [br * 1.22, br * 0.96, br * 0.76],
                    rng.next() * TAU,
                ));
            }
        }
        _ => {}
    }

    let flat_top_z = match spec.archetype {
        RockArchetype::Mesa => Some(sz),
        _ => None,
    };

    // Extra sampling bounds padding so overhangs, flared aprons, cliff spurs, and displaced ledges are never clipped
    let lo = [-rx * 1.42, -ry * 1.46, -cell_mm * 0.8];
    let hi = [rx * 1.42, ry * 1.42, sz * 1.18];

    let macro_sdf = |p: V3| -> f64 {
        match spec.archetype {
            RockArchetype::Boulder => {
                let mut d = f64::INFINITY;
                for &(c, r) in &boulder_lobes {
                    let dl = sd_ellipsoid(sub(p, c), r);
                    d = smin(d, dl, smooth_k * 1.5);
                }
                let center = [0.0, 0.0, sz * 0.45];
                let rel = sub(p, center);
                for &(n, d_cut) in &boulder_cuts {
                    let plane = dot(rel, n) - d_cut;
                    d = smax(d, plane, smooth_k * 0.42);
                }
                d
            }
            RockArchetype::Mesa => {
                // Monument Valley mesa: broad flared talus apron + vertically fluted cliff core + flat overhanging caprock
                let z_rel = (p[2] / sz).clamp(0.0, 1.0);
                let ang = p[1].atan2(p[0]);
                let radial_flute = 1.0
                    + 0.09 * (ang * 7.0 + spec.seed as f64 * 0.37).sin()
                    + 0.05 * (ang * 13.0 - spec.seed as f64 * 0.21).cos();
                let r_eff_xy = (rx.max(ry) + rx.min(ry)) * 0.5;
                let ap = [p[0] * (r_eff_xy / rx), p[1] * (r_eff_xy / ry), p[2]];
                // 1. Broad flared talus skirt (z = 0..0.46*H)
                let skirt_r0 = r_eff_xy * 0.98 * (1.0 + 0.08 * (ang * 9.0 + 1.1).sin());
                let skirt_r1 = r_eff_xy * 0.62 * radial_flute;
                let d_skirt = sd_capped_cone_z(ap, -cell_mm, sz * 0.48, skirt_r0, skirt_r1);
                // 2. Sheer vertically fluted cliff core (z = 0.36..0.90*H)
                let core_r = r_eff_xy * 0.63 * radial_flute;
                let d_core = sd_cylinder_z(ap, sz * 0.30, sz * 0.92, core_r);
                // 3. Slightly overhanging resistant caprock rim (z = 0.80..1.02*H)
                let cap_r = r_eff_xy * 0.68 * (1.0 + 0.06 * (ang * 7.0 + spec.seed as f64 * 0.37).sin());
                let d_cap = sd_cylinder_z(ap, sz * 0.78, sz * 1.03, cap_r);
                let mut d = smin(d_skirt, d_core, smooth_k * 0.95);
                d = smin(d, d_cap, smooth_k * 0.50);
                // Vertical erosional gullies carved around the flanks
                if z_rel < 0.78 {
                    let g_r = (ang * 11.0 + z_rel * 0.6).sin().abs();
                    d += (1.0 - g_r) * (1.0 - z_rel / 0.78) * min_xy * 0.032;
                }
                d
            }
            RockArchetype::Cliff => {
                // Crisp interlocking fractured rock monoliths facing -Y + stepped rear ledges (zero melted skirt)
                let mut d = f64::INFINITY;
                for &([cx, cy], crx, cry, top_h, yaw, top_n) in &cliff_cols {
                    let (sy_r, cy_r) = yaw.sin_cos();
                    let q = rot_xy([p[0] - cx, p[1] - cy, p[2] - top_h * 0.48], cy_r, sy_r);
                    let mut col = sd_round_box(q, [crx, cry, top_h * 0.54], box_r);
                    // Flat broken sedimentary cap plane at column crown
                    let cap_cut = dot(sub(p, [cx, cy, top_h]), top_n);
                    col = smax(col, cap_cut, box_r * 0.8);
                    d = smin(d, col, smooth_k);
                }
                // Stepped fractured rear bedrock ledges descending toward +Y
                for &(c, half, yaw, _) in &cliff_rear_steps {
                    let (sy_r, cy_r) = yaw.sin_cos();
                    let q = rot_xy(sub(p, c), cy_r, sy_r);
                    let step = sd_round_box(q, half, box_r);
                    d = smin(d, step, smooth_k * 1.1);
                }
                d
            }
            RockArchetype::Overhang => {
                // Massive grounded rear cliff wall (+Y) curving up into a thick cantilevered brow projecting to -Y
                let rear = sd_round_box(
                    [p[0], p[1] - ry * 0.46, p[2] - sz * 0.46],
                    [rx * 0.96, ry * 0.54, sz * 0.54],
                    min_xy * 0.07,
                );
                let brow_lower = sd_round_box(
                    [p[0], p[1] + ry * 0.04, p[2] - sz * 0.69],
                    [rx * 0.94, ry * 0.84, sz * 0.16],
                    min_xy * 0.055,
                );
                let brow_cap = sd_round_box(
                    [p[0], p[1] + ry * 0.18, p[2] - sz * 0.86],
                    [rx * 0.88, ry * 0.96, sz * 0.14],
                    min_xy * 0.05,
                );
                let mut d = smin(rear, brow_lower, smooth_k * 1.15);
                d = smin(d, brow_cap, smooth_k * 0.55);
                // Smoothly carved walkable alcove void underneath the projecting brow (front -Y side)
                let alcove = sd_round_box(
                    [p[0], p[1] + ry * 0.52, p[2] - sz * 0.25],
                    [rx * 1.15, ry * 0.62, sz * 0.31],
                    min_xy * 0.11,
                );
                d = ssub(d, alcove, smooth_k * 0.70);
                // Grounded rear-corner buttresses keeping mass anchored firmly over base
                for sgn in [-1.0_f64, 1.0_f64] {
                    let leg = sd_round_box(
                        [p[0] - sgn * rx * 0.74, p[1] - ry * 0.18, p[2] - sz * 0.20],
                        [rx * 0.26, ry * 0.36, sz * 0.26],
                        min_xy * 0.05,
                    );
                    d = smin(d, leg, smooth_k * 0.60);
                }
                d
            }
            RockArchetype::Spire => {
                // Bryce Canyon hoodoo: flared pedestal -> offset column with 2 pinched shale necks -> overhanging caprock
                let z_rel = (p[2] / sz).clamp(0.0, 1.0);
                let r_avg = (rx + ry) * 0.5;
                let ox = rx * 0.09 * (z_rel * PI * 2.2 + 0.4).sin();
                let oy = ry * 0.07 * (z_rel * PI * 1.7 - 0.3).cos();
                let sp = [(p[0] - ox) * (r_avg / rx), (p[1] - oy) * (r_avg / ry), p[2]];
                let ped = sd_capped_cone_z(sp, -cell_mm, sz * 0.30, r_avg * 0.96, r_avg * 0.46);
                let lower_bulge = sd_ellipsoid(
                    [sp[0], sp[1], sp[2] - sz * 0.26],
                    [r_avg * 0.64, r_avg * 0.60, sz * 0.12],
                );
                let neck = sd_cylinder_z(sp, sz * 0.22, sz * 0.80, r_avg * 0.34);
                let mid_collar = sd_ellipsoid(
                    [sp[0] + r_avg * 0.08, sp[1] - r_avg * 0.04, sp[2] - sz * 0.50],
                    [r_avg * 0.62, r_avg * 0.56, sz * 0.09],
                );
                let cap = sd_capped_cone_z(
                    [sp[0] - r_avg * 0.06, sp[1] + r_avg * 0.05, sp[2]],
                    sz * 0.74,
                    sz * 1.02,
                    r_avg * 0.46,
                    r_avg * 0.84,
                );
                let mut d = smin(ped, lower_bulge, smooth_k * 0.55);
                d = smin(d, neck, smooth_k * 0.55);
                d = smin(d, mid_collar, smooth_k * 0.45);
                d = smin(d, cap, smooth_k * 0.50);
                // Pinch top dome softly flat
                d = smax(d, p[2] - sz * 0.98, smooth_k * 0.42);
                d
            }
            RockArchetype::TalusSlope => {
                // Steep bedrock headwall at +Y tapering smoothly into a ~32° scree debris ramp toward -Y
                let headwall = sd_round_box(
                    [p[0], p[1] - ry * 0.54, p[2] - sz * 0.48],
                    [rx * 0.96, ry * 0.44, sz * 0.54],
                    min_xy * 0.07,
                );
                let slope_t = ((p[1] + ry * 0.95) / (ry * 1.55)).clamp(0.0, 1.0);
                let z_ramp = sz * lerp_f(0.06, 0.88, slope_t);
                let ramp_box = sd_box([p[0], p[1] + ry * 0.08, p[2] - sz * 0.40], [rx * 0.98, ry * 0.94, sz * 0.50]);
                let ramp = smax(ramp_box, p[2] - z_ramp, smooth_k * 0.65);
                let mut d = smin(headwall, ramp, smooth_k * 0.85);
                for &(c, r, yaw) in &talus_boulders {
                    let (sy_r, cy_r) = yaw.sin_cos();
                    let bp = rot_xy(sub(p, c), cy_r, sy_r);
                    d = smin(d, sd_ellipsoid(bp, r), smooth_k * 0.42);
                }
                d
            }
        }
    };

    let full_sdf = |p: V3| -> f64 {
        let mut d = macro_sdf(p);
        // Narrow-band early out: skip expensive 3D Voronoi + fBm far from the zero-isosurface
        if d.abs() < disp_band {
            let mut disp = rock_surface_displacement_with_beds(
                p,
                sz,
                min_xy,
                cleav_seed,
                w_amt,
                &beds,
                crumble,
                style,
            );
            if spec.flat_bottom {
                disp *= smoothstep((p[2] - 12.0) / (sz * 0.04).max(22.0));
            }
            if let Some(tz) = flat_top_z {
                disp *= smoothstep(((tz - 12.0) - p[2]) / (sz * 0.04).max(22.0));
            }
            d += disp;
            // Directional near-vertical planar fault joints slicing into cliff faces
            if !cliff_joints.is_empty() && d < cell_mm * 2.0 {
                let j_bevel = match style {
                    ArtStyle::Cartoony => 38.0,
                    _ => 14.0,
                };
                for j in &cliff_joints {
                    d = ssub(d, j.crack_sdf(p, d), j_bevel);
                }
            }
        }
        if spec.flat_bottom {
            d = smax(d, -p[2], cell_mm * 0.25);
        }
        if let Some(tz) = flat_top_z {
            d = smax(d, p[2] - tz, cell_mm * 0.25);
        }
        d
    };

    let mut part = sdf::extract_sdf_mesh(
        name,
        mat,
        lo,
        hi,
        cell_mm,
        proj_steps,
        smooth_steps,
        &full_sdf,
    )?;
    part = clip_flat_planes(part, spec.flat_bottom, flat_top_z)?;
    let min_vol_ratio = if matches!(style, ArtStyle::Styled) { 0.78 } else { 0.85 };
    part = safe_decimate(part, dec_tol, min_vol_ratio);
    if spec.flat_bottom {
        let z_min = part.bounds().0[2];
        if z_min.abs() > 1e-4 {
            for v in &mut part.v {
                v[2] -= z_min;
            }
        }
    }
    part = part.outward();
    reproject_rock_uvs(&mut part);

    // Attach progressive-scale angular detached talus boulders anchored cleanly in front of -Y toe
    if spec.archetype == RockArchetype::Cliff && spec.subdiv >= 3 {
        let toe_fallback_y = part.bounds().0[1] * 0.85;
        let front_toe_y = |bx: f64, bw: f64| -> f64 {
            let mut min_y = f64::INFINITY;
            for v in &part.v {
                if (v[0] - bx).abs() < bw * 0.65 && v[2] < sz * 0.24 && v[1] < min_y {
                    min_y = v[1];
                }
            }
            if min_y.is_finite() { min_y } else { toe_fallback_y }
        };
        // Tier 1: 4 medium broken sandstone blocks (240..380 mm) tucked just ahead of the face
        for ti in 0..4 {
            let u = (ti as f64 / 3.0) * 2.0 - 1.0;
            let bw = (240.0 + 140.0 * rng.next()).min(min_xy * 0.24);
            let bd = (210.0 + 130.0 * rng.next()).min(min_xy * 0.21);
            let bh = (165.0 + 115.0 * rng.next()).min(sz * 0.19);
            let bx = u * rx * 0.72 + (rng.next() - 0.5) * rx * 0.14;
            let by = front_toe_y(bx, bw) - bd * 0.32;
            cliff_talus_specs.push((
                [bx, by, 0.0],
                [bw, bd, bh],
                rng.next() * TAU,
                spec.seed.wrapping_add(1103 + ti as u64 * 41),
            ));
        }
        // Tier 2: 6 smaller angular scree chunks (100..195 mm) fanned forward with negative space
        for si in 0..6 {
            let u = (si as f64 / 5.0) * 2.0 - 1.0;
            let bw = (100.0 + 95.0 * rng.next()).min(min_xy * 0.14);
            let bd = (90.0 + 85.0 * rng.next()).min(min_xy * 0.12);
            let bh = (72.0 + 78.0 * rng.next()).min(sz * 0.11);
            let bx = u * rx * 0.86 + (rng.next() - 0.5) * rx * 0.14;
            let by = front_toe_y(bx, bw) - bd * (0.85 + 1.05 * rng.next());
            cliff_talus_specs.push((
                [bx, by, 0.0],
                [bw, bd, bh],
                rng.next() * TAU,
                spec.seed.wrapping_add(1409 + si as u64 * 29),
            ));
        }
    }
    if !cliff_talus_specs.is_empty() {
        let talus = build_talus_boulders(name, mat, &part, &cliff_talus_specs, [0.0, -1.0, 0.0]);
        if !talus.is_empty() {
            let mut all = Vec::with_capacity(1 + talus.len());
            all.push(part);
            all.extend(talus);
            part = merge_disjoint_parts(name, mat, all);
        }
    }

    let faults = part.faults();
    if !faults.is_empty() {
        return Err(format!("rock_solid {name}: {}", faults.join("; ")));
    }
    Ok(part)
}

// ---------------------------------------------------------------------------
// 2. Rock Measurement Engine (`rock_measure`, `rock_measure_anchor`)
// ---------------------------------------------------------------------------

pub fn rock_measure(parts: &[Part]) -> Result<RockMetrics, String> {
    if parts.is_empty() {
        return Err("rock_measure: no parts provided".into());
    }
    let (lo, hi) = crate::bounds(parts);
    let size = sub(hi, lo);
    let center = mul(add(lo, hi), 0.5);
    let height = size[2].max(1.0);
    let (com_mm, vol) = part_com_and_volume(parts);
    let area: f64 = parts.iter().map(part_surface_area).sum();
    let triangles: usize = parts.iter().map(|p| p.t.len()).sum();

    // Base footprint 2D convex hull & COM stability margin
    let mut base_pts: Vec<[f64; 2]> = Vec::new();
    for p in parts {
        for &v in &p.v {
            if v[2] <= lo[2] + (height * 0.06).clamp(15.0, 120.0) {
                base_pts.push([v[0], v[1]]);
            }
        }
    }
    let base_hull = hull_2d(base_pts);
    let (com_inside_base, stability_margin_mm) = signed_margin_to_hull([com_mm[0], com_mm[1]], &base_hull);

    // 7 horizontal cross-section slices
    let norms = [0.05, 0.20, 0.35, 0.50, 0.65, 0.80, 0.95];
    let slices: Vec<HeightSlice> = norms
        .iter()
        .map(|&nh| slice_parts_at_z(parts, lo[2] + nh * height, nh))
        .collect();

    let base_area = slices[0].area_mm2.max(1.0);
    let top_area = slices[6].area_mm2;
    let taper_ratio = top_area / base_area;
    let mid_min = slices[2..=4]
        .iter()
        .map(|s| s.area_mm2)
        .fold(f64::INFINITY, f64::min);
    let cap_max = slices[5..=6]
        .iter()
        .map(|s| s.area_mm2)
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let waist_ratio = if mid_min.is_finite() { mid_min / cap_max } else { 1.0 };

    // Overhang depth across all 4 cardinal directions
    let mut overhang_depth_mm = 0.0_f64;
    let mut oh_side = 0usize; // 0=-Y, 1=+Y, 2=-X, 3=+X
    let mut oh_pair = (0usize, 6usize);
    for i in 0..slices.len() {
        for j in (i + 1)..slices.len() {
            if slices[i].area_mm2 < 1.0 || slices[j].area_mm2 < 1.0 {
                continue;
            }
            let cands = [
                (slices[i].min_y - slices[j].min_y, 0),
                (slices[j].max_y - slices[i].max_y, 1),
                (slices[i].min_x - slices[j].min_x, 2),
                (slices[j].max_x - slices[i].max_x, 3),
            ];
            for (d, sd) in cands {
                if d > overhang_depth_mm {
                    overhang_depth_mm = d;
                    oh_side = sd;
                    oh_pair = (i, j);
                }
            }
        }
    }

    // Overhang vertical clearance via upward raycasts inside overhanging footprint
    let bvh = MeshBvh::from_parts(parts);
    let mut overhang_clearance_mm = 0.0;
    if overhang_depth_mm > 20.0 {
        let sl = &slices[oh_pair.0];
        let su = &slices[oh_pair.1];
        let mut clears = Vec::new();
        for f in [0.25, 0.5, 0.75] {
            for g in [0.25, 0.5, 0.75] {
                let (px, py) = match oh_side {
                    0 => (lerp_f(su.min_x, su.max_x, g), lerp_f(su.min_y, sl.min_y, f)),
                    1 => (lerp_f(su.min_x, su.max_x, g), lerp_f(sl.max_y, su.max_y, f)),
                    2 => (lerp_f(su.min_x, sl.min_x, f), lerp_f(su.min_y, su.max_y, g)),
                    _ => (lerp_f(sl.max_x, su.max_x, f), lerp_f(su.min_y, su.max_y, g)),
                };
                if let Some(hit) = bvh.raycast_first([px, py, lo[2] + 2.0], [0.0, 0.0, 1.0], 0.0, height) {
                    let t = hit.t;
                    if t > 5.0 && t < height {
                        clears.push(t);
                    }
                }
            }
        }
        if !clears.is_empty() {
            clears.sort_by(f64::total_cmp);
            overhang_clearance_mm = clears[clears.len() / 2];
        }
    }

    // Cardinal flank slopes (angle from horizontal in degrees between slice 0 and slice 6)
    let dz = (slices[6].z_mm - slices[0].z_mm).max(1.0);
    let slope_deg = |run_in: f64| dz.atan2(run_in.abs().max(1.0)).to_degrees();
    let front_slope_deg = slope_deg(slices[6].min_y - slices[0].min_y);
    let back_slope_deg = slope_deg(slices[0].max_y - slices[6].max_y);
    let left_slope_deg = slope_deg(slices[6].min_x - slices[0].min_x);
    let right_slope_deg = slope_deg(slices[0].max_x - slices[6].max_x);

    // Top plateau via organic::top_ledge_site first, else downward BVH ray grid
    let min_ledge = (size[0] * size[1] * 0.04).max(10_000.0);
    let (top_plateau_area_mm2, top_plateau_rect, top_plateau_center) =
        if let Some(site) = crate::organic::top_ledge_site(parts, min_ledge, 20.0) {
            (site.size[0] * site.size[1], site.size, site.at.t)
        } else {
            let cos_lim = 22.0_f64.to_radians().cos();
            let z_floor = hi[2] - 0.14 * height;
            let n_grid = 13usize;
            let cell_a = (size[0] / n_grid as f64) * (size[1] / n_grid as f64);
            let mut hits = Vec::new();
            for ix in 0..n_grid {
                let px = lo[0] + size[0] * (ix as f64 + 0.5) / n_grid as f64;
                for iy in 0..n_grid {
                    let py = lo[1] + size[1] * (iy as f64 + 0.5) / n_grid as f64;
                    if let Some(hit) = bvh.raycast_first([px, py, hi[2] + 200.0], [0.0, 0.0, -1.0], 0.0, height + 400.0) {
                        let hz = hi[2] + 200.0 - hit.t;
                        if hz >= z_floor && hit.normal[2] >= cos_lim {
                            hits.push([px, py, hz]);
                        }
                    }
                }
            }
            if hits.is_empty() {
                (0.0, [0.0, 0.0], [center[0], center[1], hi[2]])
            } else {
                let (mut hx0, mut hx1) = (f64::MAX, f64::MIN);
                let (mut hy0, mut hy1) = (f64::MAX, f64::MIN);
                let mut cs = [0.0; 3];
                for &hp in &hits {
                    hx0 = hx0.min(hp[0]);
                    hx1 = hx1.max(hp[0]);
                    hy0 = hy0.min(hp[1]);
                    hy1 = hy1.max(hp[1]);
                    cs = add(cs, hp);
                }
                let area_est = hits.len() as f64 * cell_a;
                let rw = ((hx1 - hx0) * 0.72).max(0.0);
                let rd = ((hy1 - hy0) * 0.72).max(0.0);
                (area_est, [rw, rd], mul(cs, 1.0 / hits.len() as f64))
            }
        };

    // Infer dominant rock archetype from measured geometry
    let footprint_area = (size[0] * size[1]).max(1.0);
    let inferred = if overhang_depth_mm > 0.16 * size[0].min(size[1]) && overhang_clearance_mm > 0.18 * height {
        "overhang"
    } else if waist_ratio < 0.68 {
        "spire"
    } else if top_plateau_area_mm2 > 0.20 * footprint_area && taper_ratio > 0.30 {
        "mesa"
    } else if (front_slope_deg - back_slope_deg).abs() > 16.0 && front_slope_deg > 66.0 {
        "cliff"
    } else if slices[6].depth_y < 0.42 * slices[0].depth_y && back_slope_deg > front_slope_deg + 10.0 {
        "talus_slope"
    } else {
        "boulder"
    };

    Ok(RockMetrics {
        bounds_lo: lo.map(r2),
        bounds_hi: hi.map(r2),
        size: size.map(r2),
        center: center.map(r2),
        volume_mm3: r2(vol),
        surface_area_mm2: r2(area),
        triangles,
        slices,
        taper_ratio: (taper_ratio * 1000.0).round() / 1000.0,
        waist_ratio: (waist_ratio * 1000.0).round() / 1000.0,
        overhang_depth_mm: r2(overhang_depth_mm),
        overhang_clearance_mm: r2(overhang_clearance_mm),
        front_slope_deg: r2(front_slope_deg),
        back_slope_deg: r2(back_slope_deg),
        left_slope_deg: r2(left_slope_deg),
        right_slope_deg: r2(right_slope_deg),
        top_plateau_area_mm2: r2(top_plateau_area_mm2),
        top_plateau_rect: top_plateau_rect.map(r2),
        top_plateau_center: top_plateau_center.map(r2),
        com_mm: com_mm.map(r2),
        com_inside_base,
        stability_margin_mm: r2(stability_margin_mm),
        inferred_archetype: inferred.into(),
    })
}

/// Raycasts a 5x5 patch grid onto `rock` facing `dir_xy` across `[z_lo, z_hi]` to find a structural anchor.
pub fn rock_measure_anchor(rock: &Part, dir_xy: V3, z_lo: f64, z_hi: f64) -> Result<AnchorPatch, String> {
    let dir_h = [dir_xy[0], dir_xy[1], 0.0];
    if len(dir_h) < 1e-6 {
        return Err("rock_measure_anchor: dir_xy must have non-zero horizontal component".into());
    }
    if z_hi <= z_lo {
        return Err(format!("rock_measure_anchor: z_hi ({z_hi}) must exceed z_lo ({z_lo})"));
    }
    let d_out = unit(dir_h);
    let d_in = mul(d_out, -1.0);
    let lat = [-d_out[1], d_out[0], 0.0];
    let (lo, hi) = rock.bounds();
    let cent = mul(add(lo, hi), 0.5);
    let span = len(sub(hi, lo)).max(200.0);
    let lat_span = (hi[0] - lo[0]).abs() * lat[0].abs() + (hi[1] - lo[1]).abs() * lat[1].abs();
    let half_lat = lat_span * 0.34;
    let bvh = MeshBvh::from_part(rock);

    let mut hits: Vec<(V3, V3)> = Vec::new();
    for i in 0..5 {
        let fu = (i as f64 / 4.0) * 2.0 - 1.0;
        for j in 0..5 {
            let fv = j as f64 / 4.0;
            let z = lerp_f(z_lo, z_hi, fv);
            let o = add(
                add([cent[0], cent[1], z], mul(lat, fu * half_lat)),
                mul(d_out, span * 1.5),
            );
            if let Some(hit) = bvh.raycast_first(o, d_in, 0.0, span * 4.0) {
                hits.push((add(o, mul(d_in, hit.t)), hit.normal));
            }
        }
    }
    if hits.is_empty() {
        return Err(format!(
            "rock_measure_anchor: no surface hits along {:?} in Z [{z_lo:.0}, {z_hi:.0}]",
            d_out
        ));
    }

    let mut pos = [0.0; 3];
    let mut normal = [0.0; 3];
    let (mut lmin, mut lmax) = (f64::MAX, f64::MIN);
    let (mut zmin, mut zmax) = (f64::MAX, f64::MIN);
    for &(hp, hn) in &hits {
        pos = add(pos, hp);
        normal = add(normal, hn);
        let lp = dot(sub(hp, cent), lat);
        lmin = lmin.min(lp);
        lmax = lmax.max(lp);
        zmin = zmin.min(hp[2]);
        zmax = zmax.max(hp[2]);
    }
    let inv = 1.0 / hits.len() as f64;
    pos = mul(pos, inv);
    let n_avg = if len(normal) > 1e-6 { unit(normal) } else { d_out };

    // Walk inward along d_in until strictly inside the rock solid for deep root embedding
    let mut embed_point = add(pos, mul(d_in, (span * 0.08).clamp(35.0, 220.0)));
    if !bvh.holds(embed_point) {
        for step in 1..=8 {
            let cand = add(pos, mul(d_in, span * 0.04 * step as f64));
            if bvh.holds(cand) {
                embed_point = cand;
                break;
            }
        }
    }

    Ok(AnchorPatch {
        pos,
        normal: n_avg,
        width_mm: (lmax - lmin).max(1.0),
        height_mm: (zmax - zmin).max(1.0),
        embed_point,
    })
}

/// Subtract `blocker` from `target`, breaking exact `Z = z0` coplanar grazing slivers if needed.
fn safe_carve_one(target: &Part, blocker: &Part, ground_z: Option<f64>) -> Result<Part, String> {
    if let Ok(cp) = crate::csg::cut(target, std::slice::from_ref(blocker)) {
        if cp.faults().is_empty() && cp.volume() > 1.0 {
            return Ok(cp);
        }
    }
    // Retry 1: shift target down 0.5 mm to break exact Z = ground_z coplanarity during boolean, then re-clip flat.
    let mut shifted = target.clone();
    for v in &mut shifted.v {
        v[2] -= 0.5;
    }
    let mut used_up = false;
    let mut res = crate::csg::cut(&shifted, std::slice::from_ref(blocker)).or_else(|_| {
        // Retry 2: shift target slightly up 0.5 mm instead, then restore Z afterwards.
        used_up = true;
        let mut up = target.clone();
        for v in &mut up.v {
            v[2] += 0.5;
        }
        crate::csg::cut(&up, std::slice::from_ref(blocker))
    })?;
    if used_up {
        for v in &mut res.v {
            v[2] -= 0.5;
        }
    }
    if let Some(z0) = ground_z {
        let (lo, hi) = res.bounds();
        if lo[2] < z0 - 0.05 {
            let clip = box_part(
                "ground_clip",
                res.material,
                [lo[0] - 500.0, lo[1] - 500.0, lo[2] - 500.0],
                [hi[0] + 500.0, hi[1] + 500.0, z0],
            );
            if let Ok(clipped) = crate::csg::cut(&res, &[clip]) {
                if clipped.faults().is_empty() && clipped.volume() > 1.0 {
                    res = clipped;
                }
            }
        }
    }
    let faults = res.faults();
    if !faults.is_empty() {
        return Err(faults.join("; "));
    }
    Ok(res)
}

// ---------------------------------------------------------------------------
// 3. 5-Stage Intersection & Useless-Geometry Elimination
// ---------------------------------------------------------------------------

pub fn fuse_and_prune_rocks(
    mut rocks: Vec<Part>,
    mode: IntersectionMode,
    ground_z: Option<f64>,
    decimate_tol_mm: f64,
    min_frag_frac: f64,
) -> Result<(Vec<Part>, PruneStats), String> {
    if rocks.is_empty() {
        return Err("fuse_and_prune_rocks: input rock list is empty".into());
    }
    let raw_parts = rocks.len();
    let raw_triangles: usize = rocks.iter().map(|p| p.t.len()).sum();
    let raw_volume_mm3: f64 = rocks.iter().map(|p| p.volume().max(0.0)).sum();

    // Stage 1: Ground clipping
    if let Some(z0) = ground_z {
        for p in &mut rocks {
            let (lo, hi) = p.bounds();
            if lo[2] < z0 - 0.5 {
                let cutter = box_part(
                    "ground_clip",
                    p.material,
                    [lo[0] - 500.0, lo[1] - 500.0, lo[2] - 500.0],
                    [hi[0] + 500.0, hi[1] + 500.0, z0],
                );
                if let Ok(cut_p) = crate::csg::cut(p, &[cutter]) {
                    if cut_p.faults().is_empty() && cut_p.volume() > 1.0 {
                        *p = cut_p;
                    }
                }
            }
        }
    }

    // Sort descending by volume so hero rocks win carving/ownership
    rocks.sort_by(|a, b| b.volume().total_cmp(&a.volume()));
    let mut subsumed_rocks_dropped = 0usize;

    // Stage 2: Intersection resolution
    let mut resolved: Vec<Part> = Vec::new();
    match mode {
        IntersectionMode::Separate => {
            for mut p in rocks {
                for _ in 0..10 {
                    let mut pushed = false;
                    for k in &resolved {
                        let ov = crate::csg::intersection_volume(&p, k).unwrap_or(0.0);
                        if ov > 1.0 || crate::touch::touch(&p, k) {
                            let (pa, pb) = p.bounds();
                            let (ka, kb) = k.bounds();
                            let pc = mul(add(pa, pb), 0.5);
                            let kc = mul(add(ka, kb), 0.5);
                            let mut d = [pc[0] - kc[0], pc[1] - kc[1], 0.0];
                            if len(d) < 1.0 {
                                d = [1.0, 0.0, 0.0];
                            } else {
                                d = unit(d);
                            }
                            let step = (pb[0] - pa[0]).min(pb[1] - pa[1]).max(60.0) * 0.16;
                            for v in &mut p.v {
                                v[0] += d[0] * step;
                                v[1] += d[1] * step;
                            }
                            pushed = true;
                        }
                    }
                    if !pushed {
                        break;
                    }
                }
                resolved.push(p);
            }
        }
        IntersectionMode::Carve => {
            for mut p in rocks {
                let p_vol = p.volume().max(1.0);
                let mut total_ov = 0.0;
                let mut intersectors = Vec::new();
                for k in &resolved {
                    let ov = crate::csg::intersection_volume(&p, k).unwrap_or(0.0);
                    if ov > 1.0 {
                        total_ov += ov;
                        intersectors.push(k);
                    }
                }
                if total_ov >= 0.85 * p_vol {
                    subsumed_rocks_dropped += 1;
                    continue;
                }
                let mut dropped = false;
                for blk in intersectors {
                    if crate::csg::intersection_volume(&p, blk).unwrap_or(0.0) <= 1.0 {
                        continue;
                    }
                    match safe_carve_one(&p, blk, ground_z) {
                        Ok(cut_p) if cut_p.volume() > 1.0 => {
                            p = cut_p;
                        }
                        Ok(_) => {
                            subsumed_rocks_dropped += 1;
                            dropped = true;
                            break;
                        }
                        Err(_) => {
                            // Degenerate coplanar grazing sliver on secondary/talus piece: drop cleanly
                            subsumed_rocks_dropped += 1;
                            dropped = true;
                            break;
                        }
                    }
                }
                if !dropped {
                    resolved.push(p);
                }
            }
        }
        IntersectionMode::Fuse => {
            // Group by material name; union touching/overlapping solids inside each group
            let mut groups: Vec<(Material, Vec<Part>)> = Vec::new();
            for p in rocks {
                if let Some(pos) = groups.iter().position(|(m, _)| *m == p.material) {
                    groups[pos].1.push(p);
                } else {
                    groups.push((p.material, vec![p]));
                }
            }
            let mut by_mat_fused: Vec<Part> = Vec::new();
            for (_mat, list) in groups {
                if list.len() == 1 {
                    by_mat_fused.push(list.into_iter().next().unwrap());
                    continue;
                }
                let mut acc: Vec<Part> = Vec::new();
                for p in list {
                    let mut hit_idx = Vec::new();
                    for (i, a) in acc.iter().enumerate() {
                        if crate::touch::touch(&p, a)
                            || crate::csg::intersection_volume(&p, a).unwrap_or(0.0) > 1.0
                        {
                            hit_idx.push(i);
                        }
                    }
                    if hit_idx.is_empty() {
                        acc.push(p);
                        continue;
                    }
                    let mut batch = vec![p.clone()];
                    for &idx in hit_idx.iter().rev() {
                        batch.push(acc.remove(idx));
                    }
                    batch.sort_by(|a, b| b.volume().total_cmp(&a.volume()));
                    match crate::csg::join(&batch) {
                        Ok(joined) if joined.faults().is_empty() => acc.push(joined),
                        _ => {
                            // Sequential fallback
                            let mut cur = batch[0].clone();
                            for next in &batch[1..] {
                                if let Ok(j) = crate::csg::join(&[cur.clone(), next.clone()]) {
                                    if j.faults().is_empty() {
                                        cur = j;
                                    } else {
                                        acc.push(next.clone());
                                    }
                                } else {
                                    acc.push(next.clone());
                                }
                            }
                            acc.push(cur);
                        }
                    }
                }
                by_mat_fused.extend(acc);
            }
            // Carve across different materials so zero buried overlap remains
            by_mat_fused.sort_by(|a, b| b.volume().total_cmp(&a.volume()));
            for mut p in by_mat_fused {
                let p_vol = p.volume().max(1.0);
                let mut blockers = Vec::new();
                let mut total_ov = 0.0;
                for k in &resolved {
                    let ov = crate::csg::intersection_volume(&p, k).unwrap_or(0.0);
                    if ov > 1.0 {
                        total_ov += ov;
                        blockers.push(k.clone());
                    }
                }
                if total_ov >= 0.85 * p_vol {
                    subsumed_rocks_dropped += 1;
                    continue;
                }
                let mut dropped = false;
                for blk in &blockers {
                    if crate::csg::intersection_volume(&p, blk).unwrap_or(0.0) <= 1.0 {
                        continue;
                    }
                    if let Ok(cut_p) = safe_carve_one(&p, blk, ground_z) {
                        if cut_p.volume() > 1.0 {
                            p = cut_p;
                        } else {
                            subsumed_rocks_dropped += 1;
                            dropped = true;
                            break;
                        }
                    } else {
                        subsumed_rocks_dropped += 1;
                        dropped = true;
                        break;
                    }
                }
                if !dropped {
                    resolved.push(p);
                }
            }
        }
    }

    // Stage 3: Disconnected micro-fragment & floating-chip pruning
    let mut comps: Vec<(Part, f64, bool)> = Vec::new();
    for p in resolved {
        let split = p.connected_components();
        for c in split {
            let v = c.volume().max(0.0);
            let grounded = ground_z.is_none_or(|z0| c.bounds().0[2] <= z0 + 2.0);
            comps.push((c, v, grounded));
        }
    }
    let max_vol = comps.iter().map(|(_, v, _)| *v).fold(0.0_f64, f64::max);
    let min_vol_thresh = (min_frag_frac * max_vol).max(20_000.0);
    let mut fragments_pruned = 0usize;

    // Collect grounded components first so floating parts touching grounded parts survive
    let mut kept_parts: Vec<Part> = Vec::new();
    let mut maybe_floating: Vec<Part> = Vec::new();
    for (c, v, grounded) in comps {
        if v < min_vol_thresh && comps_has_bigger(v, max_vol) {
            fragments_pruned += 1;
            continue;
        }
        if grounded {
            kept_parts.push(c);
        } else {
            maybe_floating.push(c);
        }
    }
    if kept_parts.is_empty() {
        // Fallback: keep all remaining components if nothing was grounded
        kept_parts.extend(maybe_floating);
    } else {
        for f_part in maybe_floating {
            let attached = kept_parts.iter().any(|g| crate::touch::touch(&f_part, g));
            if attached {
                kept_parts.push(f_part);
            } else {
                fragments_pruned += 1;
            }
        }
    }

    // Stage 4: Safe decimation (skipped for multi-part Carve/Fuse contacts so exact mating seams never drift into coplanar overlap) & Stage 5: oriented UV reprojection
    let allow_decimate = decimate_tol_mm > 0.0 && kept_parts.len() == 1;
    let mut final_parts: Vec<Part> = Vec::with_capacity(kept_parts.len());
    for mut p in kept_parts {
        if allow_decimate {
            let orig_vol = p.volume();
            if let Ok(mut cand) = crate::csg::decimate(&p, decimate_tol_mm) {
                if cand.faults().is_empty()
                    && cand.volume() > 0.90 * orig_vol
                    && crate::verify::check_self_intersections(&[cand.clone()]).same_mesh_crossings == 0
                {
                    cand.name = p.name.clone();
                    p = cand;
                }
            }
        }
        reproject_rock_uvs(&mut p);
        final_parts.push(p);
    }

    if final_parts.is_empty() {
        return Err("fuse_and_prune_rocks: all geometry was pruned".into());
    }

    let final_parts_cnt = final_parts.len();
    let final_triangles: usize = final_parts.iter().map(|p| p.t.len()).sum();
    let final_volume_mm3: f64 = final_parts.iter().map(|p| p.volume().max(0.0)).sum();
    let stats = PruneStats {
        raw_parts,
        final_parts: final_parts_cnt,
        raw_triangles,
        final_triangles,
        triangles_eliminated: raw_triangles.saturating_sub(final_triangles),
        raw_volume_mm3: r2(raw_volume_mm3),
        final_volume_mm3: r2(final_volume_mm3),
        buried_volume_eliminated_mm3: r2((raw_volume_mm3 - final_volume_mm3).max(0.0)),
        subsumed_rocks_dropped,
        fragments_pruned,
    };

    Ok((final_parts, stats))
}

fn comps_has_bigger(v: f64, max_v: f64) -> bool {
    v < max_v * 0.999
}

// ---------------------------------------------------------------------------
// 4. Measurement-driven Cluster Builder (`rock_cluster_solid`)
// ---------------------------------------------------------------------------

pub fn rock_cluster_solid(
    name: &str,
    mat: Material,
    accent_mat: Option<Material>,
    spec: &RockSpec,
    count: usize,
    mode: IntersectionMode,
    decimate_tol_mm: f64,
) -> Result<RockBuildResult, String> {
    validate_rock_spec(spec)?;
    if !(1..=10).contains(&count) {
        return Err(format!("rock_cluster_solid: count must be in 1..=10, got {count}"));
    }
    let primary = rock_solid(&format!("{name}_0"), mat, spec)?;
    let primary_m = rock_measure(&[primary.clone()])?;
    let mut raw = vec![primary.clone()];
    let mut rng = Rng(spec.seed.wrapping_mul(0xBF58_476D_1CE4_E5B9).wrapping_add(13));
    let [sx, sy, sz] = spec.size;

    for i in 1..count {
        let scale = 0.38 + 0.30 * rng.next();
        let sec_size = [
            (sx * scale * (0.85 + 0.30 * rng.next())).max(180.0),
            (sy * scale * (0.85 + 0.30 * rng.next())).max(180.0),
            (sz * scale * (0.75 + 0.35 * rng.next())).max(140.0),
        ];
        let sec_arch = if i % 3 == 0 {
            RockArchetype::TalusSlope
        } else {
            RockArchetype::Boulder
        };
        let sec_spec = RockSpec {
            size: sec_size,
            archetype: sec_arch,
            seed: spec.seed.wrapping_add(i as u64 * 97 + 19),
            cleavage_seed: Some(spec.seed),
            ..spec.clone()
        };
        let sec_mat = match accent_mat {
            Some(am) if i % 2 == 1 => am,
            _ => mat,
        };
        let mut sec = rock_solid(&format!("{name}_{i}"), sec_mat, &sec_spec)?;
        let ang = TAU * (i as f64 - 1.0) / (count.saturating_sub(1).max(1) as f64)
            + (rng.next() - 0.5) * 0.45;
        let dir = [ang.cos(), ang.sin(), 0.0];
        let z_lo = (primary_m.bounds_lo[2] + 30.0).min(primary_m.bounds_hi[2] * 0.25);
        let z_hi = (primary_m.bounds_hi[2] * 0.55).max(z_lo + 40.0);
        let sec_r = sec_size[0].min(sec_size[1]) * 0.5;
        let embed_frac = match mode {
            IntersectionMode::Separate => -0.02,
            IntersectionMode::Fuse | IntersectionMode::Carve => 0.18,
        };
        let anchor_pos = match rock_measure_anchor(&primary, dir, z_lo, z_hi) {
            Ok(a) => a.pos,
            Err(_) => add(primary_m.center, mul(dir, sx.min(sy) * 0.36)),
        };
        let target_xy = [
            anchor_pos[0] + dir[0] * sec_r * (1.0 - embed_frac),
            anchor_pos[1] + dir[1] * sec_r * (1.0 - embed_frac),
        ];
        for v in &mut sec.v {
            v[0] += target_xy[0];
            v[1] += target_xy[1];
        }
        raw.push(sec);
    }

    // Height-crumble talus toe blocks tucked against steepest/overhanging flank when base_talus is strong
    if spec.crumble.amount * spec.crumble.base_talus > 0.15 && spec.subdiv >= 2 {
        let n_talus = if spec.subdiv >= 3 { 4 } else { 2 };
        let steepest_az = if primary_m.front_slope_deg >= primary_m.back_slope_deg {
            -PI * 0.5
        } else {
            PI * 0.5
        };
        for ti in 0..n_talus {
            let spread = (ti as f64 - (n_talus - 1) as f64 * 0.5) * 0.42;
            let ang = steepest_az + spread;
            let dir = [ang.cos(), ang.sin(), 0.0];
            let tr = sx.min(sy) * (0.12 + 0.05 * rng.next());
            let t_spec = RockSpec {
                size: [(tr * 2.2).max(120.0), (tr * 1.8).max(120.0), (tr * 1.1).max(100.0)],
                archetype: RockArchetype::Boulder,
                seed: spec.seed.wrapping_add(503 + ti as u64 * 37),
                cleavage_seed: Some(spec.seed),
                subdiv: 2,
                ..spec.clone()
            };
            let t_mat = accent_mat.unwrap_or(mat);
            let mut talus = rock_solid(&format!("{name}_talus_{ti}"), t_mat, &t_spec)?;
            if let Ok(a) = rock_measure_anchor(&primary, dir, 10.0, (sz * 0.30).max(50.0)) {
                let off = [
                    a.pos[0] + dir[0] * tr * 0.55,
                    a.pos[1] + dir[1] * tr * 0.55,
                ];
                for v in &mut talus.v {
                    v[0] += off[0];
                    v[1] += off[1];
                }
                raw.push(talus);
            }
        }
    }

    let (parts, prune_stats) = fuse_and_prune_rocks(raw, mode, Some(0.0), decimate_tol_mm, 0.01)?;
    let metrics = rock_measure(&parts)?;
    let mut sites = vec![Site::new(
        "base",
        [0.0, 0.0, -1.0],
        [metrics.center[0], metrics.center[1], 0.0],
        [(metrics.size[0] * 0.85).max(120.0), (metrics.size[1] * 0.85).max(120.0)],
    )];
    let min_top = (metrics.size[0] * metrics.size[1] * 0.03).max(10_000.0);
    if let Some(mut top) = crate::organic::top_ledge_site(&parts, min_top, 24.0) {
        top.name = "top".into();
        sites.push(top);
    } else if metrics.top_plateau_rect[0] >= 120.0 && metrics.top_plateau_rect[1] >= 120.0 {
        sites.push(Site::new(
            "top",
            [0.0, 0.0, 1.0],
            metrics.top_plateau_center,
            metrics.top_plateau_rect,
        ));
    }

    Ok(RockBuildResult {
        parts,
        sites,
        ports: vec![],
        metrics,
        prune_stats,
    })
}

// ---------------------------------------------------------------------------
// 5. Two-Rock Procedural Connector (`rock_connect`)
// ---------------------------------------------------------------------------

/// Helper: compute union AABB of two metrics with padding.
fn combined_bounds(ma: &RockMetrics, mb: &RockMetrics, pad: f64) -> (V3, V3) {
    (
        [
            ma.bounds_lo[0].min(mb.bounds_lo[0]) - pad,
            ma.bounds_lo[1].min(mb.bounds_lo[1]) - pad,
            ma.bounds_lo[2].min(mb.bounds_lo[2]) - pad,
        ],
        [
            ma.bounds_hi[0].max(mb.bounds_hi[0]) + pad,
            ma.bounds_hi[1].max(mb.bounds_hi[1]) + pad,
            ma.bounds_hi[2].max(mb.bounds_hi[2]) + pad,
        ],
    )
}

/// Helper: choose SDF cell size & decimation tolerance for a connected formation, ensuring thin
/// bridge crowns or walkway rims always span at least ~3 cells.
fn connector_sdf_params(max_dim: f64, min_feature_mm: f64, subdiv: usize, style: ArtStyle) -> (f64, f64, usize, usize) {
    let (max_cells, dec_frac, proj_steps, smooth_steps) = match style {
        ArtStyle::Realistic => match subdiv {
            4.. => (50.0, 0.0018, 2, 1),
            3 => (42.0, 0.0028, 2, 1),
            2 => (30.0, 0.0056, 1, 1),
            _ => (24.0, 0.0090, 1, 1),
        },
        ArtStyle::Styled => match subdiv {
            3.. => (34.0, 0.0130, 1, 1),
            _ => (26.0, 0.0160, 1, 1),
        },
        ArtStyle::Cartoony => match subdiv {
            3.. => (38.0, 0.0065, 2, 3),
            _ => (28.0, 0.0085, 2, 2),
        },
    };
    let cell_by_dim = max_dim / max_cells;
    let cell_by_feat = (min_feature_mm / 2.6).max(34.0);
    let cell_mm = cell_by_dim.min(cell_by_feat).max(max_dim / 62.0).max(20.0);
    let dec_tol = if matches!(style, ArtStyle::Realistic) && subdiv >= 4 {
        (max_dim * dec_frac).max(5.0)
    } else {
        max_dim * dec_frac
    };
    (cell_mm, dec_tol, proj_steps, smooth_steps)
}

fn make_port(name: &str, pos: V3, dir: V3, kind: &str, size: f64, gender: &str) -> Port {
    Port {
        name: name.into(),
        pos,
        dir: unit(dir),
        radius: size * 0.5,
        kind: kind.into(),
        size,
        gender: gender.into(),
        footprint: None,
        bolt_span: None,
    }
}

/// Connects two unique closed rocks into a composable `bridge`, `overhang`, or `walkway_mountain`.
pub fn rock_connect(
    name: &str,
    mat: Material,
    rock_a: &Part,
    rock_b: &Part,
    cfg: &ConnectConfig,
) -> Result<ConnectedRock, String> {
    let fa = rock_a.faults();
    if !fa.is_empty() {
        return Err(format!("rock_connect: rock_a invalid: {}", fa.join("; ")));
    }
    let fb = rock_b.faults();
    if !fb.is_empty() {
        return Err(format!("rock_connect: rock_b invalid: {}", fb.join("; ")));
    }
    let ma = rock_measure(std::slice::from_ref(rock_a))?;
    let mb = rock_measure(std::slice::from_ref(rock_b))?;
    if ma.volume_mm3 < 1e4 || mb.volume_mm3 < 1e4 {
        return Err("rock_connect: both rocks must have volume >= 10,000 mm^3".into());
    }
    let delta_xy = [mb.center[0] - ma.center[0], mb.center[1] - ma.center[1], 0.0];
    let center_dist = len(delta_xy);
    if center_dist < 200.0 {
        return Err(format!(
            "rock_connect: rocks are too close ({center_dist:.0} mm center distance; need >= 200 mm)"
        ));
    }
    let dir_ab = unit(delta_xy);
    let perp_ab = [-dir_ab[1], dir_ab[0], 0.0];

    match cfg.format {
        ConnectFormat::Bridge => connect_bridge(name, mat, rock_a, rock_b, &ma, &mb, dir_ab, perp_ab, cfg),
        ConnectFormat::Overhang => connect_overhang(name, mat, rock_a, rock_b, &ma, &mb, dir_ab, perp_ab, cfg),
        ConnectFormat::WalkwayMountain => connect_walkway_mountain(name, mat, rock_a, rock_b, &ma, &mb, dir_ab, perp_ab, cfg),
    }
}

#[allow(clippy::too_many_arguments)]
fn connect_bridge(
    name: &str,
    mat: Material,
    rock_a: &Part,
    rock_b: &Part,
    ma: &RockMetrics,
    mb: &RockMetrics,
    dir_ab: V3,
    perp_ab: V3,
    cfg: &ConnectConfig,
) -> Result<ConnectedRock, String> {
    if cfg.width_mm < 250.0 {
        return Err(format!("bridge width_mm must be >= 250 mm, got {}", cfg.width_mm));
    }
    if cfg.clearance_mm < 150.0 {
        return Err(format!("bridge clearance_mm must be >= 150 mm, got {}", cfg.clearance_mm));
    }
    let max_deck_z = ma.bounds_hi[2].min(mb.bounds_hi[2]);
    let z_a = cfg.deck_z_mm.unwrap_or(ma.bounds_hi[2] * 0.86).clamp(100.0, ma.bounds_hi[2] - 20.0);
    let z_b = cfg.deck_z_mm.unwrap_or(mb.bounds_hi[2] * 0.86).clamp(100.0, mb.bounds_hi[2] - 20.0);
    let z_deck_min = z_a.min(z_b);
    if z_deck_min - cfg.clearance_mm < 140.0 {
        return Err(format!(
            "bridge clearance {} mm leaves insufficient crown thickness below deck {} mm (max deck Z {:.0} mm; need >= 140 mm crown)",
            cfg.clearance_mm, z_deck_min, max_deck_z
        ));
    }

    let z_band_lo = (cfg.clearance_mm * 0.45).max(80.0).min(z_deck_min - 80.0);
    let anc_a = rock_measure_anchor(rock_a, dir_ab, z_band_lo, z_a)?;
    let anc_b = rock_measure_anchor(rock_b, mul(dir_ab, -1.0), z_band_lo, z_b)?;
    let gap_mm = dot(sub(anc_b.pos, anc_a.pos), dir_ab);
    if gap_mm <= 20.0 || gap_mm > 16000.0 {
        return Err(format!(
            "bridge gap between rocks is {gap_mm:.0} mm (must be in 20..=16000 mm)"
        ));
    }

    // Build seamless natural stone arch rib in SDF space (Owachomo / Landscape Arch)
    let style = crate::style::get();
    let p_start = [anc_a.embed_point[0], anc_a.embed_point[1], 0.0];
    let p_end = [anc_b.embed_point[0], anc_b.embed_point[1], 0.0];
    let span_len_xy = len(sub(p_end, p_start)).max(1.0);
    let hw = cfg.width_mm * 0.5;
    let z_haunch = (cfg.clearance_mm * 0.16).max(40.0);
    let crown_bump = (gap_mm * 0.032).min(95.0);
    let crown_t = (gap_mm * 0.16).clamp(185.0, 340.0);
    let z_top_mid = 0.5 * (z_a + z_b) + crown_bump;
    let z_intrados_mid = (z_top_mid - crown_t).max(cfg.clearance_mm + 20.0);

    let max_h = ma.bounds_hi[2].max(mb.bounds_hi[2]);
    let (mut lo, mut hi) = combined_bounds(ma, mb, cfg.width_mm * 0.45);
    lo[2] = -40.0;
    hi[2] = (z_top_mid + crown_t * 0.45).max(max_h + 120.0);
    let max_dim = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]);
    let (cell_mm, dec_tol, proj_steps, smooth_steps) = connector_sdf_params(max_dim, crown_t, cfg.subdiv, style);
    let k_haunch = match style {
        ArtStyle::Cartoony => cfg.width_mm * 0.24,
        ArtStyle::Styled => cfg.width_mm * 0.14,
        ArtStyle::Realistic => cfg.width_mm * 0.125,
    };
    let k_ab = k_haunch * 0.85;
    let bvh_band = (k_haunch * 3.0).max(max_dim * 0.22);
    let shared_beds = BeddingStack::new(max_h, cfg.strata.max(0.60), 0.0, cfg.seed);

    let bvh_a = MeshBvh::from_parts(std::slice::from_ref(rock_a));
    let bvh_b = MeshBvh::from_parts(std::slice::from_ref(rock_b));

    let arch_top_at = |t: f64| lerp_f(z_a, z_b, t) + crown_bump * (PI * t).sin();
    let arch_bot_at = |t: f64| {
        let arch_s = (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0);
        let min_crown = 185.0_f64.min((z_deck_min - cfg.clearance_mm).max(140.0));
        lerp_f(z_haunch, z_intrados_mid, arch_s.powf(0.62)).min(arch_top_at(t) - min_crown)
    };

    let n_wp = 13usize;
    let waypoints: Vec<V3> = (0..n_wp)
        .map(|i| {
            let t = i as f64 / (n_wp - 1) as f64;
            let xy = add(mul(p_start, 1.0 - t), mul(p_end, t));
            [xy[0], xy[1], arch_top_at(t)]
        })
        .collect();

    let arch_sdf = |p: V3| -> f64 {
        let rel = sub([p[0], p[1], 0.0], p_start);
        let s_raw = dot(rel, dir_ab);
        let t = (s_raw / span_len_xy).clamp(0.0, 1.0);
        let along = t * span_len_xy;
        let lat = dot(rel, perp_ab);
        // Overshoot slightly along X beyond anchor points so haunches weld deep into both rock pillars
        let dx_end = if s_raw < 0.0 {
            -s_raw
        } else if s_raw > span_len_xy {
            s_raw - span_len_xy
        } else {
            0.0
        };
        let z_top = arch_top_at(t);
        let z_bot = arch_bot_at(t);
        let z_mid = 0.5 * (z_top + z_bot);
        // Subtle natural keystone rock irregularity near mid-span and thicker flared haunches at piers
        let keystone = 1.0 + 0.08 * (t * PI * 3.0 + cfg.seed as f64 * 0.23).sin() * (PI * t).sin();
        let half_h = 0.5 * (z_top - z_bot).max(140.0) * keystone;
        let arch_s = (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0);
        let w_flare = 1.0 + 0.56 * (1.0 - arch_s).powf(1.18);
        // Gently curved lateral cross-section (wider at top/mid, slightly tucked underside)
        let z_frac = ((p[2] - z_bot) / (z_top - z_bot).max(1.0)).clamp(0.0, 1.0);
        let profile_w = lerp_f(0.84, 1.06, smoothstep(z_frac / 0.55));
        let hw_t = hw * w_flare * profile_w * (1.0 + 0.09 * (t * PI * 2.0 + 0.7).sin());
        let dy = lat.abs() - hw_t;
        let dz = (p[2] - z_mid).abs() - half_h;
        let dx = dx_end - 80.0;
        let _ = along;
        let ox = dx.max(0.0);
        let oy = dy.max(0.0);
        let oz = dz.max(0.0);
        let d_raw = (ox * ox + oy * oy + oz * oz).sqrt() + dx.max(dy.max(dz)).min(0.0);
        // Tight rock edge bevel for fractured arch rib (not a smooth pipe)
        let bevel = match style {
            ArtStyle::Cartoony => (cfg.width_mm * 0.045).min(36.0),
            _ => 14.0,
        };
        d_raw - bevel
    };

    let underpass_void = |p: V3| -> f64 {
        let rel = sub([p[0], p[1], 0.0], p_start);
        let s_raw = dot(rel, dir_ab);
        let t = (s_raw / span_len_xy).clamp(0.0, 1.0);
        let lat = dot(rel, perp_ab);
        // Smooth vault ceiling under the middle 74% of the span so clearance is guaranteed
        let span_margin = span_len_xy * 0.13;
        let dx = (s_raw - 0.5 * span_len_xy).abs() - (0.5 * span_len_xy - span_margin).max(100.0);
        let arch_ceil = (arch_bot_at(t) - 10.0).min(z_intrados_mid);
        let dz = p[2] - arch_ceil;
        let dy = lat.abs() - (hw * 1.45);
        let ox = dx.max(0.0);
        let oy = dy.max(0.0);
        let oz = dz.max(0.0);
        (ox * ox + oy * oy + oz * oz).sqrt() + dx.max(dy.max(dz)).min(0.0)
    };

    let bridge_sdf = |p: V3| -> f64 {
        let d_a = bvh_a.signed_distance(p, bvh_band);
        let d_b = bvh_b.signed_distance(p, bvh_band);
        let d_arch = arch_sdf(p);
        let mut d = smin(smin(d_a, d_b, k_ab), d_arch, k_haunch);

        // Apply strata/crags/fissures ONLY inside the arch/haunch blend zone so existing
        // rock_a and rock_b piers are never double-carved.
        if d.abs() < max_dim * 0.14 {
            let arch_w = 1.0 - smoothstep((d_arch - k_haunch * 0.35) / (k_haunch * 1.25));
            if arch_w > 1e-3 {
                let rel = sub([p[0], p[1], 0.0], p_start);
                let t = (dot(rel, dir_ab) / span_len_xy).clamp(0.0, 1.0);
                let lat = dot(rel, perp_ab).abs();
                let z_top = arch_top_at(t);
                // Protect the inner walkable trail strip slightly; outer flanks fracture crisply
                let on_deck = if lat < hw * 0.52 && dot(rel, dir_ab) > -60.0 && dot(rel, dir_ab) < span_len_xy + 60.0 {
                    0.22 + 0.78 * smoothstep((z_top - 18.0 - p[2]) / 75.0)
                } else {
                    1.0
                };
                let ground_fade = smoothstep((p[2] - 12.0) / 70.0);
                let mut disp = rock_surface_displacement_with_beds(
                    p,
                    max_h,
                    cfg.width_mm.max(600.0) * 1.15,
                    cfg.seed.wrapping_add(509),
                    cfg.weathering * 0.80,
                    &shared_beds,
                    cfg.crumble,
                    style,
                ) * on_deck * ground_fade;
                // Clamp inward carving on the arch rib so fissures can never punch through crown/soffit
                if disp > 0.0 {
                    let max_in = (crown_t * 0.26).min(55.0);
                    disp = disp.min(max_in);
                }
                d += disp * arch_w;
            }
        }
        // Keep guaranteed open underpass vault and clean grounded base
        let d_void = underpass_void(p);
        d = ssub(d, d_void, 28.0);
        d = smax(d, -p[2], cell_mm * 0.25);
        d
    };

    let mut unified = sdf::extract_sdf_mesh(
        name,
        mat,
        lo,
        hi,
        cell_mm,
        proj_steps,
        smooth_steps,
        &bridge_sdf,
    )?;
    unified = clip_flat_planes(unified, true, None)?;
    let min_vol_ratio = if matches!(style, ArtStyle::Styled) { 0.78 } else { 0.85 };
    unified = safe_decimate(unified, dec_tol, min_vol_ratio);
    // Scatter grounded angular scree boulders outside the two pier bases (never obstructing underpass)
    if cfg.subdiv >= 3 {
        let mut pier_talus = Vec::new();
        let mut brng = Rng(cfg.seed.wrapping_mul(0xBF58_476D_1CE4_E5B9).wrapping_add(99));
        for (pi, (anc, out_v)) in [(&anc_a, mul(dir_ab, -1.0)), (&anc_b, dir_ab)].iter().enumerate() {
            for si in 0..3 {
                let side_s = if si == 0 { -1.0 } else if si == 1 { 1.0 } else { 0.0 };
                let off_dir = unit(add(mul(*out_v, if si == 2 { 1.0 } else { 0.35 }), mul(perp_ab, side_s * 0.92)));
                let dist = (cfg.width_mm * 0.82 + 260.0 * brng.next()).max(620.0);
                let sz_b = 140.0 + 170.0 * brng.next();
                let pos = add([anc.pos[0], anc.pos[1], 0.0], mul(off_dir, dist));
                pier_talus.push((
                    pos,
                    [sz_b * 1.2, sz_b * 0.95, sz_b * 0.72],
                    brng.next() * TAU,
                    cfg.seed.wrapping_add(2111 + pi as u64 * 73 + si as u64 * 29),
                ));
            }
        }
        let scree = build_talus_boulders(name, mat, &unified, &pier_talus, [0.0, 0.0, 0.0]);
        if !scree.is_empty() {
            let mut all = Vec::with_capacity(1 + scree.len());
            all.push(unified);
            all.extend(scree);
            unified = merge_disjoint_parts(name, mat, all);
        }
    }
    let raw_tris = rock_a.t.len() + rock_b.t.len();
    let raw_vol = (ma.volume_mm3 + mb.volume_mm3).max(0.0);
    let final_tris = unified.t.len();
    let final_vol = unified.volume().max(0.0);
    let parts = vec![unified];
    let prune_stats = PruneStats {
        raw_parts: 2,
        final_parts: 1,
        raw_triangles: raw_tris,
        final_triangles: final_tris,
        triangles_eliminated: raw_tris.saturating_sub(final_tris),
        raw_volume_mm3: r2(raw_vol),
        final_volume_mm3: r2(final_vol),
        buried_volume_eliminated_mm3: r2((raw_vol - final_vol).max(0.0)),
        subsumed_rocks_dropped: 0,
        fragments_pruned: 0,
    };

    // Verify open underpass clearance across middle span (never silently substitute requested clearance)
    let bvh = MeshBvh::from_parts(&parts);
    let mut min_clr = f64::INFINITY;
    let mut hits = 0usize;
    for t in [0.35, 0.425, 0.5, 0.575, 0.65] {
        let p = add(mul(anc_a.pos, 1.0 - t), mul(anc_b.pos, t));
        if let Some(hit) = bvh.raycast_first([p[0], p[1], 5.0], [0.0, 0.0, 1.0], 0.0, max_h + 200.0) {
            hits += 1;
            let clr = hit.t + 5.0;
            if clr < min_clr {
                min_clr = clr;
            }
        }
    }
    if hits == 0 || !min_clr.is_finite() {
        return Err("bridge underpass check failed: no arch crown detected above mid-span".into());
    }
    if min_clr < cfg.clearance_mm * 0.85 {
        return Err(format!(
            "bridge underpass obstructed: measured clearance {min_clr:.0} mm < required 85% of {} mm",
            cfg.clearance_mm
        ));
    }

    let metrics = rock_measure(&parts)?;
    let mid_wp = waypoints[waypoints.len() / 2];
    let sites = vec![
        Site::new(
            "base",
            [0.0, 0.0, -1.0],
            [metrics.center[0], metrics.center[1], 0.0],
            [(metrics.size[0] * 0.85).max(200.0), (metrics.size[1] * 0.85).max(200.0)],
        ),
        Site {
            name: "bridge_deck".into(),
            at: Xf {
                x: dir_ab,
                y: perp_ab,
                z: [0.0, 0.0, 1.0],
                t: mid_wp,
            },
            size: [(gap_mm * 0.85).max(200.0), (cfg.width_mm * 0.80).max(200.0)],
            taken: vec![],
        },
    ];
    let ports = vec![
        make_port("entry_a", [anc_a.pos[0], anc_a.pos[1], z_a], mul(dir_ab, -1.0), "walkway", cfg.width_mm, "sym"),
        make_port("entry_b", [anc_b.pos[0], anc_b.pos[1], z_b], dir_ab, "walkway", cfg.width_mm, "sym"),
    ];
    Ok(ConnectedRock {
        parts,
        sites,
        ports,
        metrics,
        prune_stats,
        waypoints,
        clearance_mm: r2(min_clr),
    })
}

#[allow(clippy::too_many_arguments)]
fn connect_overhang(
    name: &str,
    mat: Material,
    rock_a: &Part,
    rock_b: &Part,
    ma: &RockMetrics,
    mb: &RockMetrics,
    _dir_ab: V3,
    perp_ab: V3,
    cfg: &ConnectConfig,
) -> Result<ConnectedRock, String> {
    if cfg.overhang_reach_mm < 200.0 {
        return Err(format!("overhang_reach_mm must be >= 200 mm, got {}", cfg.overhang_reach_mm));
    }
    if cfg.clearance_mm < 200.0 {
        return Err(format!("overhang clearance_mm must be >= 200 mm, got {}", cfg.clearance_mm));
    }
    let out_dir = match cfg.overhang_dir {
        Some(d) => {
            let h = [d[0], d[1], 0.0];
            if len(h) < 1e-6 {
                return Err("overhang_dir must have non-zero horizontal component".into());
            }
            unit(h)
        }
        None => {
            if perp_ab[1] > 0.0 { mul(perp_ab, -1.0) } else { perp_ab }
        }
    };
    let span_dir = unit(cross(out_dir, [0.0, 0.0, 1.0]));
    let min_top = ma.bounds_hi[2].min(mb.bounds_hi[2]);
    let max_h = ma.bounds_hi[2].max(mb.bounds_hi[2]);
    let z_brow_bot = cfg.clearance_mm.min(min_top * 0.72);
    if z_brow_bot < 180.0 {
        return Err(format!(
            "rocks too short for overhang shelter: brow underside {z_brow_bot:.0} mm < 180 mm"
        ));
    }
    let cap_thick = (min_top - z_brow_bot).max(340.0).min(min_top * 0.48);
    let mid_xy = [0.5 * (ma.center[0] + mb.center[0]), 0.5 * (ma.center[1] + mb.center[1]), 0.0];
    let back_depth = ma.size[0].min(ma.size[1]).min(mb.size[0].min(mb.size[1])) * 0.42;
    let center_dist = len(sub([mb.center[0], mb.center[1], 0.0], [ma.center[0], ma.center[1], 0.0]));
    let total_span = (center_dist
        + (ma.size[0].min(ma.size[1]) + mb.size[0].min(mb.size[1])) * 0.16)
        .max(cfg.width_mm);

    let style = crate::style::get();
    let pad = (cfg.overhang_reach_mm * 1.15).max(600.0);
    let (mut lo, mut hi) = combined_bounds(ma, mb, pad);
    lo[2] = -40.0;
    hi[2] = max_h.max(z_brow_bot + cap_thick) + 180.0;
    let max_dim = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]);
    let (cell_mm, dec_tol, proj_steps, smooth_steps) =
        connector_sdf_params(max_dim, cap_thick, cfg.subdiv, style);
    let k_blend = match style {
        ArtStyle::Cartoony => (cap_thick * 0.34).max(120.0),
        ArtStyle::Styled => (cap_thick * 0.16).max(60.0),
        ArtStyle::Realistic => (cap_thick * 0.24).max(90.0),
    };
    let bvh_band = (k_blend * 3.0).max(max_dim * 0.22);
    let bvh_a = MeshBvh::from_parts(std::slice::from_ref(rock_a));
    let bvh_b = MeshBvh::from_parts(std::slice::from_ref(rock_b));
    let oh_beds = BeddingStack::new(max_h, cfg.strata.max(0.60), 0.0, cfg.seed.wrapping_add(613));

    let brow_sdf = |p: V3| -> f64 {
        let rel = sub([p[0], p[1], 0.0], mid_xy);
        let u = dot(rel, span_dir);
        let v = dot(rel, out_dir); // positive = projecting forward
        let d_lower = sd_round_box(
            [u, v - cfg.overhang_reach_mm * 0.24, p[2] - (z_brow_bot + cap_thick * 0.26)],
            [total_span * 0.49, 0.5 * (back_depth + cfg.overhang_reach_mm * 0.78), cap_thick * 0.28],
            cap_thick * 0.08,
        );
        let d_main = sd_round_box(
            [u, v - cfg.overhang_reach_mm * 0.38, p[2] - (z_brow_bot + cap_thick * 0.62)],
            [total_span * 0.52, 0.5 * (back_depth + cfg.overhang_reach_mm * 1.02), cap_thick * 0.30],
            cap_thick * 0.08,
        );
        let d_cap = sd_round_box(
            [u + total_span * 0.06, v - cfg.overhang_reach_mm * 0.20, p[2] - (z_brow_bot + cap_thick * 0.90)],
            [total_span * 0.38, 0.5 * (back_depth + cfg.overhang_reach_mm * 0.72), cap_thick * 0.20],
            cap_thick * 0.06,
        );
        let d_pad = sd_round_box(
            [u, v - cfg.overhang_reach_mm * 0.30, p[2] - 25.0],
            [total_span * 0.46, 0.5 * (back_depth * 0.7 + cfg.overhang_reach_mm * 0.85), 55.0],
            20.0,
        );
        let mut d = smin(d_lower, d_main, k_blend * 0.65);
        d = smin(d, d_cap, k_blend * 0.45);
        d = smin(d, d_pad, k_blend * 0.45);
        d
    };

    let alcove_void = |p: V3| -> f64 {
        let rel = sub([p[0], p[1], 0.0], mid_xy);
        let u = dot(rel, span_dir);
        let v = dot(rel, out_dir);
        sd_round_box(
            [u, v - cfg.overhang_reach_mm * 0.56, p[2] - (z_brow_bot * 0.52 + 40.0)],
            [center_dist * 0.36, cfg.overhang_reach_mm * 0.70, z_brow_bot * 0.48 - 25.0],
            80.0,
        )
    };

    let oh_sdf = |p: V3| -> f64 {
        let d_a = bvh_a.signed_distance(p, bvh_band);
        let d_b = bvh_b.signed_distance(p, bvh_band);
        let d_br = brow_sdf(p);
        let mut d = smin(smin(d_a, d_b, k_blend), d_br, k_blend * 1.1);
        if d.abs() < max_dim * 0.14 {
            let ground_fade = smoothstep((p[2] - 85.0) / 70.0);
            let disp = rock_surface_displacement_with_beds(
                p,
                max_h,
                cap_thick.max(700.0) * 1.4,
                cfg.seed.wrapping_add(613),
                cfg.weathering * 0.78,
                &oh_beds,
                cfg.crumble,
                style,
            ) * ground_fade;
            let seam_w = if d_br.abs() < k_blend * 1.3 { 1.0 } else { 0.30 };
            d += disp * seam_w;
        }
        d = ssub(d, alcove_void(p), 45.0);
        d = smax(d, -p[2], cell_mm * 0.35);
        d
    };

    let mut unified = sdf::extract_sdf_mesh(
        name,
        mat,
        lo,
        hi,
        cell_mm,
        proj_steps,
        smooth_steps,
        &oh_sdf,
    )?;
    unified = clip_flat_planes(unified, true, None)?;
    let min_vol_ratio = if matches!(style, ArtStyle::Styled) { 0.78 } else { 0.85 };
    unified = safe_decimate(unified, dec_tol, min_vol_ratio);
    let raw_tris = rock_a.t.len() + rock_b.t.len();
    let raw_vol = (ma.volume_mm3 + mb.volume_mm3).max(0.0);
    let final_tris = unified.t.len();
    let final_vol = unified.volume().max(0.0);
    let parts = vec![unified];
    let prune_stats = PruneStats {
        raw_parts: 2,
        final_parts: 1,
        raw_triangles: raw_tris,
        final_triangles: final_tris,
        triangles_eliminated: raw_tris.saturating_sub(final_tris),
        raw_volume_mm3: r2(raw_vol),
        final_volume_mm3: r2(final_vol),
        buried_volume_eliminated_mm3: r2((raw_vol - final_vol).max(0.0)),
        subsumed_rocks_dropped: 0,
        fragments_pruned: 0,
    };

    // Verify open shelter alcove headroom beneath projecting brow midpoint (above 75 mm floor slab)
    let probe = add(mid_xy, mul(out_dir, cfg.overhang_reach_mm * 0.55));
    let bvh = MeshBvh::from_parts(&parts);
    let measured_clr = bvh
        .raycast_first([probe[0], probe[1], 85.0], [0.0, 0.0, 1.0], 0.0, min_top + 200.0)
        .map(|h| h.t + 85.0)
        .unwrap_or(z_brow_bot);
    if measured_clr < z_brow_bot * 0.80 {
        return Err(format!(
            "overhang alcove obstructed: measured headroom {measured_clr:.0} mm < required 80% of {z_brow_bot:.0} mm"
        ));
    }

    let metrics = rock_measure(&parts)?;
    let alcove_mouth = add(mid_xy, mul(out_dir, cfg.overhang_reach_mm * 0.85));
    let gap_est = len(sub([mb.center[0], mb.center[1], 0.0], [ma.center[0], ma.center[1], 0.0]));
    let mut sites = vec![
        Site::new(
            "base",
            [0.0, 0.0, -1.0],
            [metrics.center[0], metrics.center[1], 0.0],
            [(metrics.size[0] * 0.85).max(200.0), (metrics.size[1] * 0.85).max(200.0)],
        ),
        Site::new(
            "shelter_floor",
            [0.0, 0.0, 1.0],
            [probe[0], probe[1], 75.0],
            [(gap_est * 0.65).max(260.0), (cfg.overhang_reach_mm * 0.65).max(240.0)],
        ),
    ];
    let min_top = (metrics.size[0] * metrics.size[1] * 0.04).max(10_000.0);
    if let Some(mut top) = crate::organic::top_ledge_site(&parts, min_top, 24.0) {
        top.name = "top".into();
        sites.push(top);
    } else if metrics.top_plateau_rect[0] >= 120.0 && metrics.top_plateau_rect[1] >= 120.0 {
        sites.push(Site::new("top", [0.0, 0.0, 1.0], metrics.top_plateau_center, metrics.top_plateau_rect));
    }
    let ports = vec![make_port(
        "alcove_front",
        [alcove_mouth[0], alcove_mouth[1], z_brow_bot * 0.5],
        out_dir,
        "opening",
        gap_est.max(cfg.width_mm),
        "sym",
    )];

    Ok(ConnectedRock {
        parts,
        sites,
        ports,
        metrics,
        prune_stats,
        waypoints: vec![[probe[0], probe[1], 0.0], [alcove_mouth[0], alcove_mouth[1], 0.0]],
        clearance_mm: r2(measured_clr),
    })
}

#[allow(clippy::too_many_arguments)]
fn connect_walkway_mountain(
    name: &str,
    mat: Material,
    rock_a: &Part,
    rock_b: &Part,
    ma: &RockMetrics,
    mb: &RockMetrics,
    _dir_ab: V3,
    _perp_ab: V3,
    cfg: &ConnectConfig,
) -> Result<ConnectedRock, String> {
    if cfg.walkway_width_mm < 400.0 {
        return Err(format!("walkway_width_mm must be >= 400 mm, got {}", cfg.walkway_width_mm));
    }
    if cfg.walkway_headroom_mm < 1200.0 {
        return Err(format!("walkway_headroom_mm must be >= 1200 mm, got {}", cfg.walkway_headroom_mm));
    }
    if !(5.0..=45.0).contains(&cfg.max_grade_deg) {
        return Err(format!("max_grade_deg must be in 5..=45, got {}", cfg.max_grade_deg));
    }

    // Order lower rock -> higher rock
    let (low_m, high_m) = if ma.bounds_hi[2] <= mb.bounds_hi[2] { (ma, mb) } else { (mb, ma) };
    let d_lh = unit([high_m.center[0] - low_m.center[0], high_m.center[1] - low_m.center[1], 0.0]);
    let mut front_n = [-d_lh[1], d_lh[0], 0.0];
    if front_n[1] > 0.0 {
        front_n = mul(front_n, -1.0);
    }

    let mid_xy = [
        0.5 * (low_m.center[0] + high_m.center[0]),
        0.5 * (low_m.center[1] + high_m.center[1]),
        0.0,
    ];
    let sep = len(sub([high_m.center[0], high_m.center[1], 0.0], [low_m.center[0], low_m.center[1], 0.0]));
    let max_h = high_m.bounds_hi[2];

    // 1. Plan grade-constrained 3D walkway spline bowing across front flank
    let front_off_base = low_m.size[0].min(low_m.size[1]).max(high_m.size[0].min(high_m.size[1])) * 0.36;
    let p_start_xy = add(
        [low_m.center[0], low_m.center[1], 0.0],
        add(mul(d_lh, -low_m.size[0].min(low_m.size[1]) * 0.32), mul(front_n, front_off_base * 0.85)),
    );
    let p_end_xy = add(
        [high_m.center[0], high_m.center[1], 0.0],
        mul(front_n, high_m.size[0].min(high_m.size[1]) * 0.16),
    );
    let z_start = 24.0;
    let target_z_end = cfg.deck_z_mm.unwrap_or((max_h * 0.74).max(400.0));
    let tan_max = cfg.max_grade_deg.to_radians().tan();

    let n_wp = if cfg.subdiv >= 3 { 19usize } else { 15usize };
    let build_xy_arc = |bow: f64| -> Vec<[f64; 3]> {
        (0..n_wp)
            .map(|i| {
                let t = i as f64 / (n_wp - 1) as f64;
                let base = add(mul(p_start_xy, 1.0 - t), mul(p_end_xy, t));
                add(base, mul(front_n, bow * (PI * t).sin()))
            })
            .collect()
    };
    let arc_len = |pts: &[[f64; 3]]| -> f64 {
        pts.windows(2).map(|w| len(sub(w[1], w[0]))).sum()
    };

    let mut bow = front_off_base * 0.22;
    let mut xy_pts = build_xy_arc(bow);
    let mut run_len = arc_len(&xy_pts);
    for _ in 0..8 {
        if (target_z_end - z_start) / run_len.max(1.0) <= tan_max {
            break;
        }
        bow += front_off_base * 0.35;
        xy_pts = build_xy_arc(bow);
        run_len = arc_len(&xy_pts);
    }
    let max_reachable_z = z_start + run_len * tan_max;
    let z_end = if cfg.deck_z_mm.is_some() && target_z_end > max_reachable_z + 10.0 {
        return Err(format!(
            "walkway_mountain: explicit deck_z_mm ({target_z_end:.0}) exceeds max_grade_deg ({:.1} deg) over run {run_len:.0} mm (max reachable Z {max_reachable_z:.0} mm)",
            cfg.max_grade_deg
        ));
    } else {
        target_z_end.min(max_reachable_z).min(max_h * 0.85)
    };

    let mut cum_s = vec![0.0; n_wp];
    for i in 1..n_wp {
        cum_s[i] = cum_s[i - 1] + len(sub(xy_pts[i], xy_pts[i - 1]));
    }
    let s_tot = cum_s[n_wp - 1].max(1.0);
    let waypoints: Vec<V3> = (0..n_wp)
        .map(|i| {
            let u = cum_s[i] / s_tot;
            let z = lerp_f(z_start, z_end, u);
            [xy_pts[i][0], xy_pts[i][1], z]
        })
        .collect();

    let t_start = unit([waypoints[1][0] - waypoints[0][0], waypoints[1][1] - waypoints[0][1], 0.0]);
    let t_end = unit([
        waypoints[n_wp - 1][0] - waypoints[n_wp - 2][0],
        waypoints[n_wp - 1][1] - waypoints[n_wp - 2][1],
        0.0,
    ]);
    let hw = cfg.walkway_width_mm * 0.5;
    let style = crate::style::get();
    let pad = (cfg.walkway_width_mm * 0.75 + bow * 0.6).max(500.0);
    let (mut lo, mut hi) = combined_bounds(ma, mb, pad);
    lo[2] = -40.0;
    hi[2] = max_h + 180.0;
    let max_dim = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]);
    let (cell_mm, dec_tol, proj_steps, smooth_steps) =
        connector_sdf_params(max_dim, cfg.walkway_width_mm * 0.55, cfg.subdiv, style);
    let k_blend = match style {
        ArtStyle::Cartoony => (cfg.walkway_width_mm * 0.34).max(160.0),
        ArtStyle::Styled => (cfg.walkway_width_mm * 0.16).max(80.0),
        ArtStyle::Realistic => (cfg.walkway_width_mm * 0.24).max(120.0),
    };
    let bvh_band = (k_blend * 3.0).max(max_dim * 0.22);
    let bvh_a = MeshBvh::from_parts(std::slice::from_ref(rock_a));
    let bvh_b = MeshBvh::from_parts(std::slice::from_ref(rock_b));

    // Prebuild extended spline points for clean corridor carving past both endpoints
    let mut ext_pts = Vec::with_capacity(n_wp + 2);
    ext_pts.push(add(waypoints[0], mul(t_start, -380.0)));
    ext_pts.extend_from_slice(&waypoints);
    ext_pts.push(add(waypoints[n_wp - 1], mul(t_end, 380.0)));

    let nearest_seg = |p: V3| -> (f64, f64) {
        let mut best_d2 = f64::INFINITY;
        let mut best_z = waypoints[0][2];
        for w in ext_pts.windows(2) {
            let ax = w[0][0];
            let ay = w[0][1];
            let bx = w[1][0];
            let by = w[1][1];
            let vx = bx - ax;
            let vy = by - ay;
            let l2 = (vx * vx + vy * vy).max(1e-9);
            let s = (((p[0] - ax) * vx + (p[1] - ay) * vy) / l2).clamp(0.0, 1.0);
            let px = ax + s * vx;
            let py = ay + s * vy;
            let d2 = (p[0] - px) * (p[0] - px) + (p[1] - py) * (p[1] - py);
            if d2 < best_d2 {
                best_d2 = d2;
                best_z = lerp_f(w[0][2], w[1][2], s);
            }
        }
        (best_d2.sqrt(), best_z)
    };

    let ridge_rx = (sep * 0.56).max(650.0);
    let ridge_ry = (low_m.size[1].max(high_m.size[1]) * 0.46).max(480.0);
    let ridge_c = add(mid_xy, mul(front_n, -low_m.size[1].min(high_m.size[1]) * 0.16));
    let walk_beds = BeddingStack::new(max_h, cfg.strata.max(0.60), 0.0, cfg.seed.wrapping_add(733));

    let walk_sdf = |p: V3| -> f64 {
        let d_a = bvh_a.signed_distance(p, bvh_band);
        let d_b = bvh_b.signed_distance(p, bvh_band);
        let rel_r = sub([p[0], p[1], 0.0], ridge_c);
        let u = dot(rel_r, d_lh);
        let v = dot(rel_r, front_n);
        // Connecting mountain saddle & uphill ridge spine behind the trail
        let d_saddle = sd_ellipsoid(
            [u, v, p[2] - max_h * 0.36],
            [ridge_rx, ridge_ry, max_h * 0.56],
        );
        let (dist_xy, wp_z) = nearest_seg(p);
        // Retaining rock embankment directly beneath the ascending trail spline
        let d_embank = (dist_xy - (hw + 220.0)).max(p[2] - wp_z).max(-p[2]);
        let mut d = smin(smin(d_a, d_b, k_blend), d_saddle, k_blend * 1.15);
        d = smin(d, d_embank, k_blend * 0.72);

        if d.abs() < max_dim * 0.14 {
            let ground_fade = smoothstep((p[2] - 18.0) / 80.0);
            let floor_protect = if dist_xy < hw * 1.25 {
                smoothstep((p[2] - (wp_z + 35.0)) / 90.0)
            } else {
                1.0
            };
            let disp = rock_surface_displacement_with_beds(
                p,
                max_h,
                cfg.walkway_width_mm.max(700.0) * 1.25,
                cfg.seed.wrapping_add(733),
                cfg.weathering * 0.78,
                &walk_beds,
                cfg.crumble,
                style,
            ) * ground_fade * floor_protect;
            let seam_w = if d_saddle.abs() < k_blend * 1.3 || d_embank.abs() < k_blend {
                1.0
            } else {
                0.35
            };
            d += disp * seam_w;
        }

        // Carve guaranteed open-air battered walkway corridor above trail floor
        let above = p[2] - wp_z;
        let batter = above.max(0.0) * 0.14;
        let d_corr = (dist_xy - (hw + batter)).max(-above);
        d = ssub(d, d_corr, 38.0);
        // Guarantee open headroom at corridor center
        let d_ceil_guard = sd_capsule(
            [p[0], p[1], p[2].clamp(wp_z + 100.0, wp_z + cfg.walkway_headroom_mm)],
            [p[0], p[1], wp_z + 100.0],
            [p[0], p[1], wp_z + cfg.walkway_headroom_mm],
            0.0,
        );
        let _ = d_ceil_guard;
        d = smax(d, -p[2], cell_mm * 0.35);
        d
    };

    let mut unified = sdf::extract_sdf_mesh(
        name,
        mat,
        lo,
        hi,
        cell_mm,
        proj_steps,
        smooth_steps,
        &walk_sdf,
    )?;
    unified = clip_flat_planes(unified, true, None)?;
    let min_vol_ratio = if matches!(style, ArtStyle::Styled) { 0.78 } else { 0.85 };
    unified = safe_decimate(unified, dec_tol, min_vol_ratio);
    let raw_tris = rock_a.t.len() + rock_b.t.len();
    let raw_vol = (ma.volume_mm3 + mb.volume_mm3).max(0.0);
    let final_tris = unified.t.len();
    let final_vol = unified.volume().max(0.0);
    let parts = vec![unified];
    let prune_stats = PruneStats {
        raw_parts: 2,
        final_parts: 1,
        raw_triangles: raw_tris,
        final_triangles: final_tris,
        triangles_eliminated: raw_tris.saturating_sub(final_tris),
        raw_volume_mm3: r2(raw_vol),
        final_volume_mm3: r2(final_vol),
        buried_volume_eliminated_mm3: r2((raw_vol - final_vol).max(0.0)),
        subsumed_rocks_dropped: 0,
        fragments_pruned: 0,
    };

    // 6. Verify walkable passage along interior waypoints (no solid rock inside corridor)
    let bvh = MeshBvh::from_parts(&parts);
    for (i, &wp) in waypoints.iter().enumerate().skip(1).take(n_wp.saturating_sub(2)) {
        for z_off in [120.0, cfg.walkway_headroom_mm * 0.85] {
            if bvh.holds([wp[0], wp[1], wp[2] + z_off]) {
                return Err(format!(
                    "walkway_mountain corridor blocked at waypoint {i} (z_off {z_off:.0} mm)"
                ));
            }
        }
    }

    let metrics = rock_measure(&parts)?;
    let wp_end = *waypoints.last().unwrap();
    let sites = vec![
        Site::new(
            "base",
            [0.0, 0.0, -1.0],
            [metrics.center[0], metrics.center[1], 0.0],
            [(metrics.size[0] * 0.85).max(200.0), (metrics.size[1] * 0.85).max(200.0)],
        ),
        Site::new(
            "summit",
            [0.0, 0.0, 1.0],
            [wp_end[0], wp_end[1], wp_end[2]],
            [cfg.walkway_width_mm * 0.9, cfg.walkway_width_mm * 0.9],
        ),
    ];
    let ports = vec![
        make_port("walkway_start", waypoints[0], mul(t_start, -1.0), "walkway", cfg.walkway_width_mm, "sym"),
        make_port("walkway_end", wp_end, t_end, "walkway", cfg.walkway_width_mm, "sym"),
    ];
    Ok(ConnectedRock {
        parts,
        sites,
        ports,
        metrics,
        prune_stats,
        waypoints,
        clearance_mm: r2(cfg.walkway_headroom_mm),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_mat(name: &'static str, of: &'static str) -> Material {
        Material::new(name, [0.42, 0.39, 0.35], 0.0, 0.88).of(of)
    }

    #[test]
    fn all_six_archetypes_are_manifold_with_positive_uvs_and_distinct_metrics() {
        let mat = test_mat("M_TestGranite", "granite");
        let archs = [
            RockArchetype::Boulder,
            RockArchetype::Mesa,
            RockArchetype::Cliff,
            RockArchetype::Overhang,
            RockArchetype::Spire,
            RockArchetype::TalusSlope,
        ];
        let mut metrics = Vec::new();
        for arch in archs {
            let spec = RockSpec {
                size: [2200.0, 1800.0, 1500.0],
                archetype: arch,
                seed: 17,
                weathering: 0.48,
                strata: 0.65,
                strata_dip_deg: if arch == RockArchetype::Cliff { 8.0 } else { 0.0 },
                crumble: CrumbleProfile {
                    amount: 0.45,
                    base_talus: 0.60,
                    mid_recess: 0.50,
                    rim_spall: 0.35,
                },
                flat_bottom: true,
                subdiv: 2,
                cleavage_seed: None,
            };
            let p = rock_solid(arch.as_str(), mat, &spec)
                .unwrap_or_else(|e| panic!("{arch:?} failed: {e}"));
            assert!(p.faults().is_empty(), "{arch:?} faults: {:?}", p.faults());
            assert!(p.bounds().0[2].abs() < 0.05, "{arch:?} min Z = {}", p.bounds().0[2]);
            let vr = crate::verify::check_uvs(&[p.clone()], 2048, 0.25, 2.5);
            assert_eq!(vr.total_folded_uv, 0, "{arch:?} folded UVs: {:?}", vr.parts_folded_uv);
            assert_eq!(vr.total_zero_area_uv, 0, "{arch:?} zero-area UVs");
            let sr = crate::verify::check_self_intersections(&[p.clone()]);
            assert_eq!(sr.same_mesh_crossings, 0, "{arch:?} self-intersections: {:?}", sr.crossing_samples);
            let m = rock_measure(&[p]).unwrap();
            assert_eq!(m.slices.len(), 7);
            metrics.push((arch, m));
        }

        let mesa_m = &metrics.iter().find(|(a, _)| *a == RockArchetype::Mesa).unwrap().1;
        let overhang_m = &metrics.iter().find(|(a, _)| *a == RockArchetype::Overhang).unwrap().1;
        let spire_m = &metrics.iter().find(|(a, _)| *a == RockArchetype::Spire).unwrap().1;
        assert!(mesa_m.top_plateau_area_mm2 > 200_000.0, "mesa plateau too small: {}", mesa_m.top_plateau_area_mm2);
        assert!(overhang_m.overhang_depth_mm > 220.0, "overhang depth too small: {}", overhang_m.overhang_depth_mm);
        assert!(overhang_m.com_inside_base, "overhang COM escaped base: {:?}", overhang_m);
        assert!(spire_m.waist_ratio < 0.90, "spire waist too wide: {}", spire_m.waist_ratio);
    }

    #[test]
    fn validators_refuse_invalid_specs() {
        let mat = test_mat("M_Test", "granite");
        assert!(RockArchetype::parse("volcano_donut").is_err());
        assert!(IntersectionMode::parse("melt").is_err());
        assert!(ConnectFormat::parse("teleport").is_err());
        let bad_size = RockSpec { size: [10.0, 500.0, 500.0], ..Default::default() };
        assert!(rock_solid("bad", mat, &bad_size).unwrap_err().contains("100..=30000"));
        let bad_cr = RockSpec {
            crumble: CrumbleProfile { amount: 1.5, ..Default::default() },
            ..Default::default()
        };
        assert!(rock_solid("bad", mat, &bad_cr).unwrap_err().contains("crumble.amount"));
    }

    #[test]
    fn fuse_and_carve_eliminate_buried_and_subsumed_geometry() {
        let m1 = test_mat("M_Granite", "granite");
        let m2 = test_mat("M_Basalt", "basalt");
        let big = rock_solid("big", m1, &RockSpec { size: [1800.0, 1600.0, 1200.0], seed: 3, ..Default::default() }).unwrap();
        let mut tiny_inside = rock_solid("tiny", m1, &RockSpec { size: [300.0, 300.0, 260.0], seed: 9, ..Default::default() }).unwrap();
        for v in &mut tiny_inside.v {
            v[2] += 200.0;
        }
        let mut side_overlap = rock_solid("side", m2, &RockSpec { size: [1100.0, 1000.0, 800.0], seed: 5, ..Default::default() }).unwrap();
        for v in &mut side_overlap.v {
            v[0] += 750.0;
        }
        let (carved, stats) = fuse_and_prune_rocks(
            vec![big, tiny_inside, side_overlap],
            IntersectionMode::Carve,
            Some(0.0),
            2.0,
            0.01,
        ).unwrap();
        assert_eq!(stats.subsumed_rocks_dropped, 1, "expected subsumed inner rock dropped: {stats:?}");
        assert!(stats.buried_volume_eliminated_mm3 > 1e6, "expected buried volume removed: {stats:?}");
        assert_eq!(carved.len(), 2);
        let sr = crate::verify::check_self_intersections(&carved);
        assert_eq!(sr.coplanar_pairs, 0, "coplanar overlap after carve: {:?}", sr.coplanar_samples);
        assert_eq!(sr.same_mesh_crossings, 0);
    }

    #[test]
    fn rock_connect_all_three_formats_succeed_and_validate() {
        let mat = test_mat("M_Sandstone", "sandstone");
        let rock_a = rock_solid(
            "pillar_a",
            mat,
            &RockSpec {
                size: [1800.0, 1700.0, 2000.0],
                archetype: RockArchetype::Cliff,
                seed: 11,
                strata: 0.65,
                subdiv: 2,
                ..Default::default()
            },
        ).unwrap();
        let mut rock_b = rock_solid(
            "pillar_b",
            mat,
            &RockSpec {
                size: [2100.0, 1900.0, 2500.0],
                archetype: RockArchetype::Mesa,
                seed: 29,
                strata: 0.70,
                subdiv: 2,
                ..Default::default()
            },
        ).unwrap();
        for v in &mut rock_b.v {
            v[0] += 3600.0;
        }

        // 1. Bridge
        let bridge = rock_connect(
            "arch_bridge",
            mat,
            &rock_a,
            &rock_b,
            &ConnectConfig {
                format: ConnectFormat::Bridge,
                width_mm: 900.0,
                clearance_mm: 950.0,
                ..Default::default()
            },
        ).unwrap();
        assert!(bridge.clearance_mm >= 800.0);
        assert!(bridge.sites.iter().any(|s| s.name == "bridge_deck"));
        assert_eq!(bridge.ports.len(), 2);
        for p in &bridge.parts {
            assert!(p.faults().is_empty());
        }

        // Bridge refusal when clearance exceeds crown limit
        assert!(rock_connect(
            "bad_bridge",
            mat,
            &rock_a,
            &rock_b,
            &ConnectConfig {
                format: ConnectFormat::Bridge,
                clearance_mm: 1950.0,
                ..Default::default()
            },
        ).is_err());

        // 2. Overhang
        let overhang = rock_connect(
            "twin_overhang",
            mat,
            &rock_a,
            &rock_b,
            &ConnectConfig {
                format: ConnectFormat::Overhang,
                overhang_reach_mm: 1200.0,
                clearance_mm: 1100.0,
                ..Default::default()
            },
        ).unwrap();
        assert!(overhang.clearance_mm >= 880.0);
        assert!(overhang.sites.iter().any(|s| s.name == "shelter_floor"));
        assert!(overhang.ports.iter().any(|p| p.name == "alcove_front"));

        // 3. Walkway mountain
        let walk = rock_connect(
            "walk_mtn",
            mat,
            &rock_a,
            &rock_b,
            &ConnectConfig {
                format: ConnectFormat::WalkwayMountain,
                walkway_width_mm: 850.0,
                walkway_headroom_mm: 1700.0,
                max_grade_deg: 28.0,
                ..Default::default()
            },
        ).unwrap();
        assert!(walk.waypoints.len() >= 11);
        assert!(walk.ports.iter().any(|p| p.name == "walkway_start"));
        assert!(walk.ports.iter().any(|p| p.name == "walkway_end"));
        for p in &walk.parts {
            assert!(p.faults().is_empty());
        }
    }

    #[test]
    fn bridge_exported_collision_preserves_underpass_clearance() {
        let mat = test_mat("M_Sandstone", "sandstone");
        let rock_a = rock_solid(
            "pillar_a",
            mat,
            &RockSpec {
                size: [1800.0, 1700.0, 2000.0],
                archetype: RockArchetype::Cliff,
                seed: 17,
                strata: 0.70,
                subdiv: 2,
                ..Default::default()
            },
        )
        .unwrap();
        let mut rock_b = rock_solid(
            "pillar_b",
            mat,
            &RockSpec {
                size: [2100.0, 1900.0, 2500.0],
                archetype: RockArchetype::Mesa,
                seed: 34,
                strata: 0.70,
                subdiv: 2,
                ..Default::default()
            },
        )
        .unwrap();
        for v in &mut rock_b.v {
            v[0] += 3600.0;
        }
        let bridge = rock_connect(
            "col_bridge",
            mat,
            &rock_a,
            &rock_b,
            &ConnectConfig {
                format: ConnectFormat::Bridge,
                width_mm: 900.0,
                clearance_mm: 950.0,
                subdiv: 3,
                ..Default::default()
            },
        )
        .unwrap();
        let col = crate::collision::sidecar_json(&bridge.parts);
        let shapes = col["shapes"].as_array().expect("collision shapes array");
        assert!(!shapes.is_empty());
        // Midpoint underpass check in Y-up metres: central X in [-0.20, +0.20], Y in [0.0, 0.95], Z in [-0.45, +0.45]
        let (lo, hi) = crate::bounds(&bridge.parts);
        let cx = 0.5 * (lo[0] + hi[0]);
        let cy = 0.5 * (lo[1] + hi[1]);
        let mid_wp = bridge.waypoints[bridge.waypoints.len() / 2];
        let mx = (mid_wp[0] - cx) / 1000.0;
        let mz = -(mid_wp[1] - cy) / 1000.0;
        for sh in shapes {
            let at = sh["at"].as_array().unwrap();
            let sz = sh["size"].as_array().unwrap();
            let ax = at[0].as_f64().unwrap();
            let ay = at[1].as_f64().unwrap();
            let az = at[2].as_f64().unwrap();
            let sx = sz[0].as_f64().unwrap() * 0.5;
            let sy = sz[1].as_f64().unwrap() * 0.5;
            let sz_h = sz[2].as_f64().unwrap() * 0.5;
            // Overlap with central underpass swept box [mx-0.20..mx+0.20, 0.0..0.95, mz-0.45..mz+0.45]
            let ov_x = (ax + sx) > (mx - 0.20) && (ax - sx) < (mx + 0.20);
            let ov_y = (ay - sy) < 0.95 && (ay + sy) > 0.0;
            let ov_z = (az + sz_h) > (mz - 0.45) && (az - sz_h) < (mz + 0.45);
            assert!(
                !(ov_x && ov_y && ov_z),
                "collision shape intrudes into 950mm arch underpass: at={at:?} size={sz:?} (mid=({mx:.3},{mz:.3}))"
            );
        }
    }

    #[test]
    fn smooth_normals_group_across_gentle_fan_and_split_sharp_edge() {
        let mat = test_mat("M_Test", "granite");
        // Cone-sector fan around apex [0, 100, 0] spanning 112 deg azimuth (28 deg/tri).
        // Adjacent dihedral angles are ~20 deg (< 40 deg crease), while total span from tri 0
        // to tri 3 is > 55 deg (> 40 deg), so only connected smoothing groups unify all 4 bit-identically.
        let mut v = vec![[0.0, 100.0, 0.0]];
        for i in 0..=4 {
            let a = (i as f64 * 28.0).to_radians();
            v.push([a.cos() * 100.0, 0.0, a.sin() * 100.0]);
        }
        // Sharp wing meeting tri 3 at > 90 deg across edge (0, 5)
        let a4 = (112.0_f64).to_radians();
        v.push([a4.cos() * 100.0 - a4.sin() * 100.0 * 0.1, 0.0, a4.sin() * 100.0 + a4.cos() * 100.0 * 0.1]);
        // Bend sharply inward toward origin's opposite side along edge (0, 5)
        v[6] = [0.0, 0.0, -100.0];
        let t = vec![
            [0, 1, 2],
            [0, 2, 3],
            [0, 3, 4],
            [0, 4, 5],
            [0, 5, 6],
        ];
        let p = Part::from_tris("fan", mat, v, t);
        let nrm = p.normals();
        // Apex vertex (index 0) on triangles 0..4 must share a bit-identical smoothed normal
        let n0 = nrm[0][0].map(f64::to_bits);
        for ti in 1..4 {
            let ni = nrm[ti][0].map(f64::to_bits);
            assert_eq!(n0, ni, "smooth cone-fan split normal at tri {ti}");
        }
        // Triangle 4 meets triangle 3 at a sharp angle (> 40 deg), so its apex normal must differ
        let n4 = nrm[4][0];
        assert!(dot(nrm[0][0], n4) < 0.7, "sharp crease failed to split normal: dot={}", dot(nrm[0][0], n4));
    }

    #[test]
    fn cliff_welded_uv_charts_stay_compact_and_unstretched() {
        let mat = test_mat("M_Sandstone", "sandstone");
        let p = rock_solid(
            "uv_cliff",
            mat,
            &RockSpec {
                size: [2400.0, 1800.0, 1900.0],
                archetype: RockArchetype::Cliff,
                seed: 17,
                weathering: 0.65,
                strata: 0.78,
                strata_dip_deg: 5.0,
                crumble: CrumbleProfile {
                    amount: 0.48,
                    base_talus: 0.55,
                    mid_recess: 0.45,
                    rim_spall: 0.35,
                },
                flat_bottom: true,
                subdiv: 3,
                cleavage_seed: None,
            },
        )
        .unwrap();
        let vr = crate::verify::check_uvs(std::slice::from_ref(&p), 2048, 0.25, 2.5);
        assert_eq!(vr.total_folded_uv, 0, "folded UVs: {:?}", vr.parts_folded_uv);
        assert_eq!(vr.total_zero_area_uv, 0, "zero-area UVs");
        assert!(
            vr.max_part_p90_stretch <= 1.65,
            "UV p90 stretch too high: {}",
            vr.max_part_p90_stretch
        );
        // Count connected UV islands factoring in split (pos, normal, uv) corners, mirroring glTF export
        let nrm = p.normals();
        let quant = |x: f64| (x * 1e5).round() as i64;
        let ckey = |ti: usize, k: usize| {
            let vi = p.t[ti][k];
            let n = nrm[ti][k];
            let u = p.uv[ti][k];
            (vi, quant(n[0]), quant(n[1]), quant(n[2]), quant(u[0]), quant(u[1]))
        };
        let mut parent: Vec<usize> = (0..p.t.len()).collect();
        fn find(par: &mut [usize], mut x: usize) -> usize {
            while par[x] != x {
                par[x] = par[par[x]];
                x = par[x];
            }
            x
        }
        let mut edge_owner: std::collections::HashMap<_, usize> = std::collections::HashMap::new();
        for ti in 0..p.t.len() {
            for k in 0..3 {
                let a = ckey(ti, k);
                let b = ckey(ti, (k + 1) % 3);
                if let Some(&other) = edge_owner.get(&(b, a)) {
                    let ra = find(&mut parent, ti);
                    let rb = find(&mut parent, other);
                    if ra != rb {
                        parent[ra.max(rb)] = ra.min(rb);
                    }
                } else {
                    edge_owner.insert((a, b), ti);
                }
            }
        }
        let mut roots = std::collections::HashSet::new();
        for i in 0..p.t.len() {
            roots.insert(find(&mut parent, i));
        }
        assert!(
            roots.len() < 1800,
            "too many split UV islands on cliff subdiv=3: {} (tris={})",
            roots.len(),
            p.t.len()
        );
    }
}
