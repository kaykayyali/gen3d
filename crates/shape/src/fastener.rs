//! ISO metric fasteners (ISO 4014 hex bolts, ISO 4032 hex nuts, ISO 7089 washers, ISO 4762 socket caps),
//! domed structural rivets, and bolted-joint pitch/edge clearance validators.
use crate::{len, poly, sub, unit, Frame, Material, Part, V3};
use std::f64::consts::TAU;

/// Standard ISO metric fastener dimensions (millimetres) and minimum bolted-joint clearances.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IsoBoltSpec {
    pub m: f64,
    pub pitch: f64,
    pub af: f64,
    pub head_h: f64,
    pub nut_h: f64,
    pub washer_od: f64,
    pub washer_t: f64,
    pub socket_d: f64,
    pub socket_k: f64,
    pub allen_s: f64,
    pub rivet_d: f64,
    pub rivet_h: f64,
    /// Minimum distance from fastener centerline to plate edge (`1.5 * M`).
    pub min_edge: f64,
    /// Minimum center-to-center spacing between adjacent fasteners (`2.5 * M`).
    pub min_pitch: f64,
}

pub const ISO_BOLT_SPECS: [IsoBoltSpec; 8] = [
    IsoBoltSpec { m: 6.0,  pitch: 1.00, af: 10.0, head_h: 4.0,  nut_h: 5.2,  washer_od: 12.0, washer_t: 1.6, socket_d: 10.0, socket_k: 6.0,  allen_s: 5.0,  rivet_d: 10.5, rivet_h: 4.0,  min_edge: 9.0,  min_pitch: 15.0 },
    IsoBoltSpec { m: 8.0,  pitch: 1.25, af: 13.0, head_h: 5.3,  nut_h: 6.8,  washer_od: 16.0, washer_t: 1.6, socket_d: 13.0, socket_k: 8.0,  allen_s: 6.0,  rivet_d: 14.0, rivet_h: 5.2,  min_edge: 12.0, min_pitch: 20.0 },
    IsoBoltSpec { m: 10.0, pitch: 1.50, af: 16.0, head_h: 6.4,  nut_h: 8.4,  washer_od: 20.0, washer_t: 2.0, socket_d: 16.0, socket_k: 10.0, allen_s: 8.0,  rivet_d: 17.5, rivet_h: 6.5,  min_edge: 15.0, min_pitch: 25.0 },
    IsoBoltSpec { m: 12.0, pitch: 1.75, af: 18.0, head_h: 7.5,  nut_h: 10.8, washer_od: 24.0, washer_t: 2.5, socket_d: 18.0, socket_k: 12.0, allen_s: 10.0, rivet_d: 21.0, rivet_h: 7.8,  min_edge: 18.0, min_pitch: 30.0 },
    IsoBoltSpec { m: 16.0, pitch: 2.00, af: 24.0, head_h: 10.0, nut_h: 14.8, washer_od: 30.0, washer_t: 3.0, socket_d: 24.0, socket_k: 16.0, allen_s: 14.0, rivet_d: 27.0, rivet_h: 10.4, min_edge: 24.0, min_pitch: 40.0 },
    IsoBoltSpec { m: 20.0, pitch: 2.50, af: 30.0, head_h: 12.5, nut_h: 18.0, washer_od: 37.0, washer_t: 3.0, socket_d: 30.0, socket_k: 20.0, allen_s: 17.0, rivet_d: 33.0, rivet_h: 13.0, min_edge: 30.0, min_pitch: 50.0 },
    IsoBoltSpec { m: 24.0, pitch: 3.00, af: 36.0, head_h: 15.0, nut_h: 21.5, washer_od: 44.0, washer_t: 4.0, socket_d: 36.0, socket_k: 24.0, allen_s: 19.0, rivet_d: 39.0, rivet_h: 15.6, min_edge: 36.0, min_pitch: 60.0 },
    IsoBoltSpec { m: 30.0, pitch: 3.50, af: 46.0, head_h: 18.7, nut_h: 25.6, washer_od: 56.0, washer_t: 4.0, socket_d: 45.0, socket_k: 30.0, allen_s: 22.0, rivet_d: 48.0, rivet_h: 19.5, min_edge: 45.0, min_pitch: 75.0 },
];

/// Look up an [`IsoBoltSpec`] by nominal metric diameter `M` (`6, 8, 10, 12, 16, 20, 24, 30`).
pub fn iso_bolt_spec(size_m: f64) -> Result<IsoBoltSpec, String> {
    if !size_m.is_finite() {
        return Err(format!("fastener size must be finite (got {size_m})"));
    }
    ISO_BOLT_SPECS
        .iter()
        .copied()
        .find(|s| (s.m - size_m).abs() < 1e-3)
        .ok_or_else(|| {
            format!(
                "unsupported ISO metric fastener size M{size_m}; supported sizes are M6, M8, M10, M12, M16, M20, M24, M30"
            )
        })
}

fn check_normal(normal: V3, who: &str) -> Result<V3, String> {
    if !normal.iter().all(|c| c.is_finite()) || len(normal) < 1e-6 {
        return Err(format!("{who}: normal must be finite and non-zero (got {normal:?})"));
    }
    Ok(unit(normal))
}

/// Safe inner axis radius avoiding zero-area pole triangles in [`Part::ring`].
fn axis_r(big: f64) -> f64 {
    (0.03 * big).max(0.25)
}

/// ISO 7089 plain washer + ISO 4014 hex bolt head (+ chamfered crown cap at `detail_level >= 2`).
/// Embedded `-1.0 mm` into the mating plane for clean CSG union.
pub fn hex_bolt_washer(
    name: &str,
    mat: Material,
    origin: V3,
    normal: V3,
    size_m: f64,
    detail_level: i64,
) -> Result<Vec<Part>, String> {
    let spec = iso_bolt_spec(size_m)?;
    let n = check_normal(normal, &format!("hex_bolt_washer '{name}'"))?;
    let fr = Frame::at(origin, n);
    let r_hex = spec.af / 3.0_f64.sqrt();

    if detail_level <= 0 {
        return Ok(vec![Part::rod(name, mat, fr, r_hex, -1.0, spec.head_h, 6)]);
    }

    let rw = spec.washer_od * 0.5;
    let wt = spec.washer_t;
    let w_sides = if detail_level >= 2 { 18 } else { 12 };
    let mut parts = Vec::with_capacity(if detail_level >= 2 { 3 } else { 2 });
    // Solid washer cylinder avoids degenerate 0.25mm pinhole sliver UVs during hero CSG union
    parts.push(Part::rod(&format!("{name}_w"), mat, fr, rw, -1.0, wt, w_sides));
    parts.push(Part::rod(
        &format!("{name}_h"),
        mat,
        fr,
        r_hex,
        wt - 0.5,
        wt + spec.head_h,
        6,
    ));
    if detail_level >= 2 {
        let cap_h = (spec.head_h * 0.14).max(0.6);
        let z0 = wt + spec.head_h - 0.4;
        let z1 = wt + spec.head_h + cap_h;
        let r_b = spec.af * 0.48;
        let r_t = spec.af * 0.36;
        let ring_b: Vec<[f64; 2]> = (0..12).map(|k| { let a = TAU * k as f64 / 12.0; [r_b * a.cos(), r_b * a.sin()] }).collect();
        let ring_t: Vec<[f64; 2]> = (0..12).map(|k| { let a = TAU * k as f64 / 12.0; [r_t * a.cos(), r_t * a.sin()] }).collect();
        parts.push(poly::loft_frames(
            &format!("{name}_c"),
            mat,
            &[
                (Frame::at(fr.p(0.0, 0.0, z0), n), ring_b),
                (Frame::at(fr.p(0.0, 0.0, z1), n), ring_t),
            ],
            true,
        )?);
    }
    Ok(parts)
}

/// ISO 7089 plain washer + ISO 4032 hex nut + chamfered protruding stud tip.
/// When `leveling_nut` is true, adds a matching lower leveling nut seated directly beneath the plate
/// plane (`z < 0` relative to `origin`) connected by a solid stud shank.
pub fn anchor_stud(
    name: &str,
    mat: Material,
    origin: V3,
    normal: V3,
    size_m: f64,
    stickout: f64,
    leveling_nut: bool,
    detail_level: i64,
) -> Result<Vec<Part>, String> {
    let spec = iso_bolt_spec(size_m)?;
    let n = check_normal(normal, &format!("anchor_stud '{name}'"))?;
    if !stickout.is_finite() || stickout < 0.0 {
        return Err(format!(
            "anchor_stud '{name}': stickout must be >= 0.0 mm (got {stickout})"
        ));
    }
    let fr = Frame::at(origin, n);
    let r_hex = spec.af / 3.0_f64.sqrt();
    let r_stud = spec.m * 0.48;
    let proj = if stickout > 0.0 { stickout } else { spec.m * 0.5 };
    let sides = if detail_level >= 2 { 18 } else if detail_level == 1 { 12 } else { 8 };
    let mut parts = Vec::new();

    if detail_level <= 0 {
        let z_nut = spec.nut_h;
        parts.push(Part::rod(&format!("{name}_n"), mat, fr, r_hex, -1.0, z_nut, 6));
        parts.push(Part::rod(&format!("{name}_t"), mat, fr, r_stud, z_nut - 1.0, z_nut + proj, sides));
        if leveling_nut {
            parts.push(Part::rod(&format!("{name}_ln"), mat, fr, r_hex, -(spec.nut_h + 0.5), 0.5, 6));
        }
        return Ok(parts);
    }

    let rw = spec.washer_od * 0.5;
    let wt = spec.washer_t;
    let r_w_in = axis_r(rw);
    parts.push(Part::ring(
        &format!("{name}_w"),
        mat,
        fr,
        &[(r_w_in, -1.0), (rw, -1.0), (rw, wt), (r_w_in, wt)],
        sides,
    ));
    let z_nut0 = wt - 0.5;
    let z_nut1 = wt + spec.nut_h;
    parts.push(Part::rod(&format!("{name}_n"), mat, fr, r_hex, z_nut0, z_nut1, 6));

    let z_stud_top = z_nut1 + proj;
    let cham = (spec.m * 0.14).min(proj * 0.35);
    if cham >= 0.4 {
        let r_a = axis_r(r_stud);
        parts.push(Part::ring(
            &format!("{name}_t"),
            mat,
            fr,
            &[
                (r_a, z_nut1 - 1.0),
                (r_stud, z_nut1 - 1.0),
                (r_stud, z_stud_top - cham),
                ((r_stud - cham).max(r_a + 0.2), z_stud_top),
                (r_a, z_stud_top),
            ],
            sides,
        ));
    } else {
        parts.push(Part::rod(&format!("{name}_t"), mat, fr, r_stud, z_nut1 - 1.0, z_stud_top, sides));
    }

    if leveling_nut {
        let zl0 = -(wt + spec.nut_h);
        let zl1 = -wt + 0.5;
        parts.push(Part::ring(
            &format!("{name}_lw"),
            mat,
            fr,
            &[(r_w_in, -wt), (rw, -wt), (rw, 0.5), (r_w_in, 0.5)],
            sides,
        ));
        parts.push(Part::rod(&format!("{name}_ln"), mat, fr, r_hex, zl0, zl1, 6));
    }
    Ok(parts)
}

/// ISO 4762 socket-head cap screw (SHCS). When `counterbore` is true, seats the head sub-flush
/// (`-0.5 mm`) and returns an oversized cylindrical clearance cutter (`dk + clearance`, depth `k + 1.2 mm`).
pub fn socket_cap(
    name: &str,
    mat: Material,
    origin: V3,
    normal: V3,
    size_m: f64,
    counterbore: bool,
    detail_level: i64,
) -> Result<(Vec<Part>, Option<Part>), String> {
    let spec = iso_bolt_spec(size_m)?;
    let n = check_normal(normal, &format!("socket_cap '{name}'"))?;
    let fr = Frame::at(origin, n);
    let rk = spec.socket_d * 0.5;
    let k = spec.socket_k;
    let sides = if detail_level >= 2 { 24 } else if detail_level == 1 { 16 } else { 10 };

    let clearance = (0.08 * spec.m).clamp(0.8, 2.0);
    let recess = if counterbore { 0.5 } else { 0.0 };
    let cb_d = k + recess + 0.7;
    let z_bot = if counterbore { -(cb_d - 0.2) } else { -1.0 };
    let z_top = if counterbore { -recess } else { k };

    let mut parts = Vec::with_capacity(2);
    if detail_level <= 0 {
        parts.push(Part::rod(name, mat, fr, rk, z_bot, z_top, sides));
    } else {
        let sock_d = (k * 0.45).clamp(2.0, k - 1.5);
        let z_mid = z_top - sock_d;
        // Solid lower cylindrical body
        parts.push(Part::rod(&format!("{name}_body"), mat, fr, rk, z_bot, z_mid + 0.4, sides));
        // Upper collar with exact hexagonal Allen socket built cleanly via extrude_poly (no CSG risk)
        let r_s = (spec.allen_s / 3.0_f64.sqrt()).min(rk * 0.72);
        let outer: Vec<[f64; 2]> = (0..sides)
            .map(|i| {
                let a = TAU * i as f64 / sides as f64;
                [rk * a.cos(), rk * a.sin()]
            })
            .collect();
        let hole: Vec<[f64; 2]> = (0..6)
            .map(|i| {
                let a = TAU * i as f64 / 6.0;
                [r_s * a.cos(), r_s * a.sin()]
            })
            .collect();
        let mut collar = poly::extrude_poly(&format!("{name}_head"), mat, &outer, &[hole], sock_d)?;
        for v in &mut collar.v {
            *v = fr.p(v[0], v[1], v[2] + z_mid);
        }
        parts.push(collar);
    }

    let cutter = if counterbore {
        Some(Part::rod(
            &format!("{name}_cbore"),
            mat,
            fr,
            rk + clearance,
            -cb_d,
            1.5,
            sides,
        ))
    } else {
        None
    };
    Ok((parts, cutter))
}

/// Button / domed structural rivet head embedded `-1.0 mm` into the mating plane.
pub fn rivet_domed(
    name: &str,
    mat: Material,
    origin: V3,
    normal: V3,
    size_m: f64,
    detail_level: i64,
) -> Result<Part, String> {
    let spec = iso_bolt_spec(size_m)?;
    let n = check_normal(normal, &format!("rivet_domed '{name}'"))?;
    let fr = Frame::at(origin, n);
    let r = spec.rivet_d * 0.5;
    let h = spec.rivet_h;
    let sides = if detail_level >= 2 { 20 } else if detail_level == 1 { 12 } else { 8 };
    let arc_n = if detail_level >= 2 { 6 } else if detail_level == 1 { 4 } else { 3 };
    let r_a = axis_r(r);

    let mut outline = Vec::with_capacity(arc_n + 3);
    outline.push((r_a, -1.0));
    outline.push((r, -1.0));
    for i in 0..=arc_n {
        let a = std::f64::consts::FRAC_PI_2 * i as f64 / arc_n as f64;
        let ri = (r * a.cos()).max(r_a);
        let zi = h * a.sin();
        outline.push((ri, zi));
    }
    Ok(Part::ring(name, mat, fr, &outline, sides))
}

/// Validate minimum center-to-center pitch (`2.5 * M`) across all fastener pairs, and optional
/// minimum edge distance (`1.5 * M`) on a centered rectangular plate (`[hx, hy]` half-extents)
/// or circular plate (`radius`).
pub fn validate_fastener_pattern(
    points: &[V3],
    size_m: f64,
    plate_half_extents: Option<[f64; 2]>,
    plate_radius: Option<f64>,
) -> Result<(), String> {
    let spec = iso_bolt_spec(size_m)?;
    for i in 0..points.len() {
        for j in (i + 1)..points.len() {
            let d = len(sub(points[j], points[i]));
            if d < spec.min_pitch - 1e-6 {
                return Err(format!(
                    "fastener pattern violation (M{}): pair ({i}, {j}) pitch {d:.2} mm < min_pitch {:.2} mm (2.5 * M)",
                    spec.m as i32, spec.min_pitch
                ));
            }
        }
    }
    if let Some([hx, hy]) = plate_half_extents {
        for (i, p) in points.iter().enumerate() {
            let dx = hx - p[0].abs();
            let dy = hy - p[1].abs();
            let edge = dx.min(dy);
            if edge < spec.min_edge - 1e-6 {
                return Err(format!(
                    "fastener pattern violation (M{}): fastener {i} at ({:.1}, {:.1}) has edge distance {edge:.2} mm < min_edge {:.2} mm (1.5 * M) on plate half-extents [{hx:.1}, {hy:.1}]",
                    spec.m as i32, p[0], p[1], spec.min_edge
                ));
            }
        }
    }
    if let Some(pr) = plate_radius {
        for (i, p) in points.iter().enumerate() {
            let r_pt = p[0].hypot(p[1]);
            let edge = pr - r_pt;
            if edge < spec.min_edge - 1e-6 {
                return Err(format!(
                    "fastener pattern violation (M{}): fastener {i} at ({:.1}, {:.1}) has edge distance {edge:.2} mm < min_edge {:.2} mm (1.5 * M) on circular plate radius {pr:.1} mm",
                    spec.m as i32, p[0], p[1], spec.min_edge
                ));
            }
        }
    }
    Ok(())
}

/// Validate counterbore floor thickness (`plate_t >= socket_k + 2.5 mm`) and ensure every fastener's
/// washer/head envelope plus `2.0 mm` tool clearance stays clear of obstacle AABBs `(lo, hi)`.
pub fn validate_fastener_clearance(
    points: &[V3],
    normal: V3,
    size_m: f64,
    kind: &str,
    plate_t: f64,
    counterbore: bool,
    obstacles: &[(V3, V3)],
) -> Result<(), String> {
    let spec = iso_bolt_spec(size_m)?;
    let n = check_normal(normal, "validate_fastener_clearance")?;
    let (env_r, head_top) = match kind {
        "hex_bolt_washer" => (spec.washer_od * 0.5, spec.washer_t + spec.head_h),
        "anchor_stud" => (spec.washer_od * 0.5, spec.washer_t + spec.nut_h + spec.m * 0.5),
        "socket_cap" => (spec.socket_d * 0.5, if counterbore { 1.0 } else { spec.socket_k }),
        "rivet_domed" => (spec.rivet_d * 0.5, spec.rivet_h),
        other => {
            return Err(format!(
                "validate_fastener_clearance: unknown fastener kind '{other}'; expected hex_bolt_washer, anchor_stud, socket_cap, or rivet_domed"
            ));
        }
    };
    if counterbore && kind == "socket_cap" {
        let min_t = spec.socket_k + 2.5;
        if !plate_t.is_finite() || plate_t < min_t - 1e-6 {
            return Err(format!(
                "counterbore floor violation (M{} socket_cap): plate_t {plate_t:.2} mm < required {min_t:.2} mm (socket_k {:.1} + 2.5 mm margin)",
                spec.m as i32, spec.socket_k
            ));
        }
    }
    let tool_margin = 2.0;
    let req_r = env_r + tool_margin;
    let fr = crate::Xf::face(n);
    let n_lo = if counterbore && kind == "socket_cap" { -spec.socket_k } else { -0.5 };
    let n_hi = head_top.max(1.0);

    for (fi, &p) in points.iter().enumerate() {
        for (oi, &(lo, hi)) in obstacles.iter().enumerate() {
            let (mut u_lo, mut u_hi) = (f64::MAX, f64::MIN);
            let (mut v_lo, mut v_hi) = (f64::MAX, f64::MIN);
            let (mut z_lo, mut z_hi) = (f64::MAX, f64::MIN);
            for sx in [lo[0], hi[0]] {
                for sy in [lo[1], hi[1]] {
                    for sz in [lo[2], hi[2]] {
                        let d = sub([sx, sy, sz], p);
                        let u = crate::dot(d, fr.x);
                        let v = crate::dot(d, fr.y);
                        let z = crate::dot(d, fr.z);
                        u_lo = u_lo.min(u);
                        u_hi = u_hi.max(u);
                        v_lo = v_lo.min(v);
                        v_hi = v_hi.max(v);
                        z_lo = z_lo.min(z);
                        z_hi = z_hi.max(z);
                    }
                }
            }
            if z_hi < n_lo || z_lo > n_hi {
                continue;
            }
            let du = if 0.0 < u_lo { u_lo } else if 0.0 > u_hi { -u_hi } else { 0.0 };
            let dv = if 0.0 < v_lo { v_lo } else if 0.0 > v_hi { -v_hi } else { 0.0 };
            let dist_c = du.hypot(dv);
            if dist_c < req_r - 1e-6 {
                let gap = dist_c - env_r;
                return Err(format!(
                    "fastener clearance violation (M{} {kind}): fastener {fi} at ({:.1}, {:.1}, {:.1}) vs obstacle {oi} has gap {gap:.2} mm (center dist {dist_c:.2} mm) < required {tool_margin:.2} mm tool margin (envelope radius {env_r:.2} + {tool_margin:.2} = {req_r:.2} mm)",
                    spec.m as i32, p[0], p[1], p[2]
                ));
            }
        }
    }
    Ok(())
}

fn point_in_poly_2d(pt: [f64; 2], poly: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        if ((a[1] > pt[1]) != (b[1] > pt[1]))
            && (pt[0] < (b[0] - a[0]) * (pt[1] - a[1]) / (b[1] - a[1]) + a[0])
        {
            inside = !inside;
        }
    }
    inside
}

fn dist_to_segment_2d(pt: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let l2 = abx * abx + aby * aby;
    let t = if l2 < 1e-12 {
        0.0
    } else {
        (((pt[0] - a[0]) * abx + (pt[1] - a[1]) * aby) / l2).clamp(0.0, 1.0)
    };
    let qx = a[0] + abx * t;
    let qy = a[1] + aby * t;
    (pt[0] - qx).hypot(pt[1] - qy)
}

/// Polygon-aware fastener pattern validator: checks pair pitch (`>= 2.5 * M`), verifies each
/// fastener `[x, y]` lies strictly inside `outline_2d`, and enforces minimum distance to every
/// polygon edge (`>= 1.5 * M`) — catching bolts overhanging chamfered corners or octagons.
pub fn validate_fastener_pattern_poly(
    points: &[V3],
    size_m: f64,
    outline_2d: &[[f64; 2]],
) -> Result<(), String> {
    let spec = iso_bolt_spec(size_m)?;
    if outline_2d.len() < 3 {
        return Err(format!(
            "validate_fastener_pattern_poly: outline_2d needs >= 3 points (got {})",
            outline_2d.len()
        ));
    }
    validate_fastener_pattern(points, size_m, None, None)?;
    let n = outline_2d.len();
    for (i, p) in points.iter().enumerate() {
        let pt = [p[0], p[1]];
        if !point_in_poly_2d(pt, outline_2d) {
            return Err(format!(
                "fastener pattern violation (M{}): fastener {i} at ({:.1}, {:.1}) lies outside polygon outline",
                spec.m as i32, pt[0], pt[1]
            ));
        }
        let mut min_d = f64::MAX;
        let mut best_e = 0usize;
        for ei in 0..n {
            let d = dist_to_segment_2d(pt, outline_2d[ei], outline_2d[(ei + 1) % n]);
            if d < min_d {
                min_d = d;
                best_e = ei;
            }
        }
        if min_d < spec.min_edge - 1e-6 {
            return Err(format!(
                "fastener pattern violation (M{}): fastener {i} at ({:.1}, {:.1}) has edge distance {min_d:.2} mm to edge {best_e} < min_edge {:.2} mm (1.5 * M)",
                spec.m as i32, pt[0], pt[1], spec.min_edge
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{layout, ZINC};

    #[test]
    fn all_fastener_constructors_are_closed_across_detail_levels() {
        for dl in [0, 1, 2] {
            let hb = hex_bolt_washer("hb", ZINC, [0.0; 3], [0.0, 0.0, 1.0], 20.0, dl).unwrap();
            for p in &hb {
                assert!(p.faults().is_empty(), "hex_bolt_washer dl={dl}: {:?}", p.faults());
            }
            let st = anchor_stud("st", ZINC, [0.0; 3], [0.0, 0.0, 1.0], 20.0, 12.0, true, dl).unwrap();
            for p in &st {
                assert!(p.faults().is_empty(), "anchor_stud dl={dl}: {:?}", p.faults());
            }
            let (sc, cb) = socket_cap("sc", ZINC, [0.0; 3], [0.0, 0.0, 1.0], 16.0, true, dl).unwrap();
            for p in &sc {
                assert!(p.faults().is_empty(), "socket_cap dl={dl}: {:?}", p.faults());
            }
            let (_, hi) = crate::bounds(&sc);
            assert!(hi[2] <= -0.35, "counterbored socket_cap must sit sub-flush, got {hi:?}");
            assert!(cb.unwrap().faults().is_empty(), "socket_cap cutter dl={dl}");

            let rv = rivet_domed("rv", ZINC, [0.0; 3], [0.0, 0.0, 1.0], 10.0, dl).unwrap();
            assert!(rv.faults().is_empty(), "rivet_domed dl={dl}: {:?}", rv.faults());
        }
    }

    #[test]
    fn validate_fastener_pattern_red_and_green() {
        // Green: valid M20 4-bolt flange (pitch ~226 mm >= 50 mm, edge = 40 mm >= 30 mm)
        let f = crate::Xf::shift([0.0, 0.0, 30.0]);
        let ok_pts = layout::pattern_rect(&f, 400.0, 400.0, 2, 2, 40.0, layout::RectPatternMode::Corners).unwrap();
        assert!(validate_fastener_pattern(&ok_pts, 20.0, Some([200.0, 200.0]), None).is_ok());

        // Red: overlapping pitch (< 2.5 * M20 = 50 mm)
        let bad_pitch = [[0.0, 0.0, 0.0], [35.0, 0.0, 0.0]];
        let ep = validate_fastener_pattern(&bad_pitch, 20.0, None, None).unwrap_err();
        assert!(ep.contains("35.00") && ep.contains("50.00") && ep.contains("M20"), "bad pitch err: {ep}");

        // Red: overhanging edge (< 1.5 * M20 = 30 mm) on rectangular plate
        let bad_edge = [[185.0, 0.0, 0.0]];
        let ee = validate_fastener_pattern(&bad_edge, 20.0, Some([200.0, 200.0]), None).unwrap_err();
        assert!(ee.contains("15.00") && ee.contains("30.00") && ee.contains("M20"), "bad edge err: {ee}");

        // Red: overhanging edge on circular plate
        let bad_circ = [[125.0, 0.0, 0.0]];
        let ec = validate_fastener_pattern(&bad_circ, 20.0, None, Some(150.0)).unwrap_err();
        assert!(ec.contains("25.00") && ec.contains("30.00") && ec.contains("M20"), "bad circ err: {ec}");

        // Red: unsupported metric size
        assert!(iso_bolt_spec(14.0).is_err());
        assert!(validate_fastener_pattern(&ok_pts, 14.0, None, None).is_err());
    }

    #[test]
    fn validate_fastener_clearance_and_poly_red_and_green() {
        // Green: M12 counterbored socket_cap on 22 mm plate (>= 12 + 2.5 = 14.5 mm), gusset clear
        let pts = [[70.0, 90.0, 22.0], [-70.0, 90.0, 22.0]];
        let clear_gus = [([-6.0, -80.0, 22.0], [6.0, 80.0, 90.0])];
        assert!(validate_fastener_clearance(&pts, [0.0, 0.0, 1.0], 12.0, "socket_cap", 22.0, true, &clear_gus).is_ok());

        // Red: thin counterbore plate (10 mm < 12 + 2.5 = 14.5 mm)
        let e_cb = validate_fastener_clearance(&pts, [0.0, 0.0, 1.0], 12.0, "socket_cap", 10.0, true, &[]).unwrap_err();
        assert!(e_cb.contains("10.00") && e_cb.contains("14.50") && e_cb.contains("M12"), "bad cbore err: {e_cb}");

        // Green: surface-mounted socket_cap on 10 mm plate allowed (counterbore=false)
        assert!(validate_fastener_clearance(&pts, [0.0, 0.0, 1.0], 12.0, "socket_cap", 10.0, false, &[]).is_ok());

        // Red: gusset overlaps M12 hex washer envelope (env_r=12 + 2=14 mm required)
        let bad_gus = [([58.0, 80.0, 22.0], [66.0, 100.0, 90.0])];
        let e_obs = validate_fastener_clearance(&pts, [0.0, 0.0, 1.0], 12.0, "hex_bolt_washer", 22.0, false, &bad_gus).unwrap_err();
        assert!(e_obs.contains("fastener 0") && e_obs.contains("obstacle 0") && e_obs.contains("14.00"), "bad obs err: {e_obs}");

        // Chamfered 200x200 rect (45 deg corner cut of 45 mm)
        let cham = [
            [55.0, -100.0], [100.0, -55.0], [100.0, 55.0], [55.0, 100.0],
            [-55.0, 100.0], [-100.0, 55.0], [-100.0, -55.0], [-55.0, -100.0],
        ];
        // Green: M12 bolt tucked safely inside chamfer (dist to diagonal > 18 mm)
        assert!(validate_fastener_pattern_poly(&[[55.0, 55.0, 0.0]], 12.0, &cham).is_ok());

        // Red: M12 bolt inside bounding rect [-100..100]^2 but overhanging 45 deg chamfer!
        let e_poly = validate_fastener_pattern_poly(&[[78.0, 78.0, 0.0]], 12.0, &cham).unwrap_err();
        assert!(e_poly.contains("outside") || e_poly.contains("edge distance"), "bad poly err: {e_poly}");

        // Red: M12 bolt inside chamfer polygon but too close to diagonal edge (< 18 mm)
        let e_edge = validate_fastener_pattern_poly(&[[68.0, 68.0, 0.0]], 12.0, &cham).unwrap_err();
        assert!(e_edge.contains("18.00") && e_edge.contains("M12"), "bad poly edge err: {e_edge}");
    }
}
