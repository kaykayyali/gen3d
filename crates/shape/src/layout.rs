//! Universal spatial placement, pattern, radial/mirror symmetry, and typed port-snapping mechanics.
//! Pure geometric primitives shared by Rust generators and Rhai bindings (no asset-specific assumptions).
use crate::{dot, len, mul, poly, sub, unit, Part, Port, V3, Xf};

/// Build an orthonormal right-handed `(u, v, n)` basis from a non-zero normal/axis vector.
fn basis(normal: V3, who: &str) -> Result<(V3, V3, V3), String> {
    if !normal.iter().all(|c| c.is_finite()) {
        return Err(format!("{who}: normal/axis contains non-finite value {normal:?}"));
    }
    let l = len(normal);
    if l < 1e-6 {
        return Err(format!("{who}: normal/axis must be non-zero (got length {l:.3e})"));
    }
    let xf = Xf::face(normal);
    Ok((xf.x, xf.y, xf.z))
}

/// Generate `count` evenly spaced `(position, radial_dir)` pairs on a circle around `origin`
/// in the plane perpendicular to `normal`.
///
/// When `phase_deg` is `None`, defaults to `180.0 / count as f64` so fasteners straddle
/// principal centerlines (e.g., `count = 4` -> 45°, 135°, 225°, 315°).
pub fn pattern_circle(
    origin: V3,
    normal: V3,
    radius: f64,
    count: usize,
    phase_deg: Option<f64>,
) -> Result<Vec<(V3, V3)>, String> {
    if count == 0 {
        return Err("pattern_circle: count must be >= 1 (got 0)".into());
    }
    if !radius.is_finite() || radius <= 0.0 {
        return Err(format!("pattern_circle: radius must be > 0.0 mm (got {radius})"));
    }
    let phase = phase_deg.unwrap_or(180.0 / count as f64);
    if !phase.is_finite() {
        return Err(format!("pattern_circle: phase_deg must be finite (got {phase})"));
    }
    let (u, v, _n) = basis(normal, "pattern_circle")?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let a = (phase + 360.0 * i as f64 / count as f64).to_radians();
        let (s, c) = a.sin_cos();
        let rdir = unit([
            u[0] * c + v[0] * s,
            u[1] * c + v[1] * s,
            u[2] * c + v[2] * s,
        ]);
        let pos = [
            origin[0] + rdir[0] * radius,
            origin[1] + rdir[1] * radius,
            origin[2] + rdir[2] * radius,
        ];
        out.push((pos, rdir));
    }
    Ok(out)
}

/// Distribution mode for [`pattern_rect`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RectPatternMode {
    /// Evenly spaced points along the outer perimeter (no duplicate corners).
    Perimeter,
    /// Full `cols x rows` rectangular grid.
    Grid,
    /// Four inset corner points in CCW order.
    Corners,
}

impl RectPatternMode {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "perimeter" => Ok(RectPatternMode::Perimeter),
            "grid" => Ok(RectPatternMode::Grid),
            "corners" => Ok(RectPatternMode::Corners),
            other => Err(format!(
                "pattern_rect: mode must be 'perimeter', 'grid', or 'corners' (got '{other}')"
            )),
        }
    }
}

/// Distribute points in `frame`'s local XY plane over rectangle `w x h` inset by `inset` on each edge.
pub fn pattern_rect(
    frame: &Xf,
    w: f64,
    h: f64,
    cols: usize,
    rows: usize,
    inset: f64,
    mode: RectPatternMode,
) -> Result<Vec<V3>, String> {
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return Err(format!("pattern_rect: width and height must be > 0.0 mm (got {w} x {h})"));
    }
    if !inset.is_finite() || inset < 0.0 {
        return Err(format!("pattern_rect: inset must be >= 0.0 mm (got {inset})"));
    }
    if 2.0 * inset >= w {
        return Err(format!(
            "pattern_rect: 2 * inset ({:.2} mm) must be < width ({w:.2} mm)",
            2.0 * inset
        ));
    }
    if 2.0 * inset >= h {
        return Err(format!(
            "pattern_rect: 2 * inset ({:.2} mm) must be < height ({h:.2} mm)",
            2.0 * inset
        ));
    }
    let iw = w - 2.0 * inset;
    let ih = h - 2.0 * inset;
    let hx = iw * 0.5;
    let hy = ih * 0.5;

    let mut local: Vec<[f64; 2]> = Vec::new();
    match mode {
        RectPatternMode::Corners => {
            local.extend([[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]]);
        }
        RectPatternMode::Grid => {
            if cols == 0 || rows == 0 {
                return Err(format!(
                    "pattern_rect (grid): cols ({cols}) and rows ({rows}) must both be >= 1"
                ));
            }
            local.reserve(cols * rows);
            for r in 0..rows {
                let y = if rows == 1 { 0.0 } else { -hy + ih * r as f64 / (rows - 1) as f64 };
                for c in 0..cols {
                    let x = if cols == 1 { 0.0 } else { -hx + iw * c as f64 / (cols - 1) as f64 };
                    local.push([x, y]);
                }
            }
        }
        RectPatternMode::Perimeter => {
            if cols < 2 || rows < 2 {
                return Err(format!(
                    "pattern_rect (perimeter): cols ({cols}) and rows ({rows}) must both be >= 2"
                ));
            }
            local.reserve(2 * (cols + rows) - 4);
            for c in 0..cols {
                let x = -hx + iw * c as f64 / (cols - 1) as f64;
                local.push([x, -hy]);
            }
            for r in 1..rows {
                let y = -hy + ih * r as f64 / (rows - 1) as f64;
                local.push([hx, y]);
            }
            for c in (0..cols - 1).rev() {
                let x = -hx + iw * c as f64 / (cols - 1) as f64;
                local.push([x, hy]);
            }
            for r in (1..rows - 1).rev() {
                let y = -hy + ih * r as f64 / (rows - 1) as f64;
                local.push([-hx, y]);
            }
        }
    }
    Ok(local.into_iter().map(|[x, y]| frame.p([x, y, 0.0])).collect())
}

/// Clone `parts` into `count` equally spaced angular instances rotated about `(origin, axis)`
/// starting at `phase_deg`. Appends `_{i}` to each instance's part names.
pub fn array_radial(
    parts: &[Part],
    origin: V3,
    axis: V3,
    count: usize,
    phase_deg: f64,
) -> Result<Vec<Part>, String> {
    if count == 0 {
        return Err("array_radial: count must be >= 1 (got 0)".into());
    }
    if !phase_deg.is_finite() {
        return Err(format!("array_radial: phase_deg must be finite (got {phase_deg})"));
    }
    let (_u, _v, ax) = basis(axis, "array_radial")?;
    let mut out = Vec::with_capacity(parts.len() * count);
    for i in 0..count {
        let deg = phase_deg + 360.0 * i as f64 / count as f64;
        let xf = Xf::about(origin, ax, deg);
        for p in parts {
            let mut q = p.clone();
            q.name = format!("{}_{i}", p.name);
            for v in &mut q.v {
                *v = xf.p(*v);
            }
            out.push(q);
        }
    }
    Ok(out)
}

/// Keep the original `parts` and append reflected copies across the plane `(origin, normal)`
/// using [`poly::mirror_part`] (preserving outward winding and UV handedness), appending `_mir`.
pub fn mirror_pair(parts: &[Part], origin: V3, normal: V3) -> Vec<Part> {
    let mut out = Vec::with_capacity(parts.len() * 2);
    for p in parts {
        out.push(p.clone());
        let mut q = poly::mirror_part(p, origin, normal);
        q.name = format!("{}_mir", p.name);
        out.push(q);
    }
    out
}

/// Compute the rigid [`Xf`] that seats `child_port.pos` onto `target_pos`, aligns `child_port.dir`
/// anti-parallel to `target_dir`, and rolls by `roll_deg` about `target_dir`.
pub fn snap_port(
    child_port: &Port,
    target_pos: V3,
    target_dir: V3,
    roll_deg: f64,
) -> Result<Xf, String> {
    if !roll_deg.is_finite() {
        return Err(format!("snap_port: roll_deg must be finite (got {roll_deg})"));
    }
    let (_, _, cd) = basis(child_port.dir, &format!("snap_port (child '{}')", child_port.name))?;
    let (_, _, td) = basis(target_dir, "snap_port (target)")?;
    let anti = mul(td, -1.0);
    let mut rot = Xf::align_dirs(cd, anti);
    if roll_deg.abs() > 1e-9 {
        rot = Xf::about([0.0; 3], td, roll_deg).after(&rot);
    }
    let t = sub(target_pos, rot.dir(child_port.pos));
    Ok(Xf { t, ..rot })
}

/// Project a child port's optional 2D `bolt_span` and `footprint` onto a host port's `footprint`
/// plane after applying rigid transform `xf`. Returns `(bolt_margin_mm, flange_margin_mm)` where
/// each `[mx, my]` is the minimum edge backing margin in mm (`>= 0` backed, `< 0` overhanging).
pub fn port_backing_margins(
    child_port: &Port,
    target_port: &Port,
    xf: &Xf,
) -> (Option<[f64; 2]>, Option<[f64; 2]>) {
    let Some([hw, hh]) = target_port.footprint else {
        return (None, None);
    };
    let child_frame = Xf::face(child_port.dir);
    let host_frame = Xf::face(target_port.dir);
    let ux = xf.dir(child_frame.x);
    let uy = xf.dir(child_frame.y);
    let a_xx = dot(ux, host_frame.x).abs();
    let a_xy = dot(uy, host_frame.x).abs();
    let a_yx = dot(ux, host_frame.y).abs();
    let a_yy = dot(uy, host_frame.y).abs();
    let proj_margin = |[w, h]: [f64; 2]| -> [f64; 2] {
        let hx = 0.5 * w;
        let hy = 0.5 * h;
        let proj_hx = a_xx * hx + a_xy * hy;
        let proj_hy = a_yx * hx + a_yy * hy;
        [0.5 * hw - proj_hx, 0.5 * hh - proj_hy]
    };
    let bolt_m = child_port.bolt_span.map(proj_margin);
    let flange_m = child_port.footprint.map(proj_margin);
    (bolt_m, flange_m)
}

/// Validate `kind`, `gender`, `size` (5%), circular `radius` (10%), and 2D `footprint`/`bolt_span`
/// backing compatibility between two typed [`Port`]s, then compute the rigid mating [`Xf`] via [`snap_port`].
pub fn snap_port_to(
    child_port: &Port,
    target_port: &Port,
    roll_deg: f64,
) -> Result<Xf, String> {
    if !child_port.kind.is_empty() && !target_port.kind.is_empty() && child_port.kind != target_port.kind {
        return Err(format!(
            "port kind mismatch: child {} is {} but host {} is {}",
            child_port.name, child_port.kind, target_port.name, target_port.kind
        ));
    }
    if (child_port.gender == "male" && target_port.gender == "male")
        || (child_port.gender == "female" && target_port.gender == "female")
    {
        return Err(format!(
            "port gender conflict: both {} and {} are {}",
            child_port.name, target_port.name, child_port.gender
        ));
    }
    let has_2d_pad_contract = child_port.footprint.is_some()
        && target_port.footprint.is_some()
        && (target_port.gender == "female" || child_port.gender == "male");
    if !has_2d_pad_contract && child_port.size > 0.0 && target_port.size > 0.0 {
        let rel = (child_port.size - target_port.size).abs() / child_port.size.max(target_port.size);
        if rel > 0.05 {
            return Err(format!(
                "port size mismatch: child {} ({:.1} mm) vs host {} ({:.1} mm) exceeds 5% tolerance",
                child_port.name, child_port.size, target_port.name, target_port.size
            ));
        }
    }
    if child_port.radius > 0.0
        && target_port.radius > 0.0
        && matches!(
            child_port.kind.as_str(),
            "wheel_hub"
                | "pipe"
                | "pipe_port"
                | "conduit"
                | "shaft"
                | "pole_top"
                | "pole_base"
                | "pole_socket"
                | "mount_ring"
        )
    {
        let rrel = (child_port.radius - target_port.radius).abs()
            / child_port.radius.max(target_port.radius);
        if rrel > 0.10 {
            return Err(format!(
                "port radius mismatch: child {} ({:.1} mm) vs host {} ({:.1} mm) exceeds 10% tolerance",
                child_port.name, child_port.radius, target_port.name, target_port.radius
            ));
        }
    }
    let xf = snap_port(child_port, target_port.pos, target_port.dir, roll_deg)?;
    if let Some([hw, hh]) = target_port.footprint {
        let (bolt_m, flange_m) = port_backing_margins(child_port, target_port, &xf);
        if let Some([mx, my]) = bolt_m {
            if mx < -0.5 || my < -0.5 {
                let over_x = (-mx).max(0.0);
                let over_y = (-my).max(0.0);
                let bs = child_port.bolt_span.unwrap();
                return Err(format!(
                    "unsupported bolt centers / port bolt_span overhang: child {} (bolt_span {:.1}x{:.1} mm, roll {:.1}°) overhangs host {} pad ({:.1}x{:.1} mm) by ({:.1}, {:.1}) mm",
                    child_port.name, bs[0], bs[1], roll_deg, target_port.name, hw, hh, over_x, over_y
                ));
            }
        }
        if target_port.gender == "female" || target_port.gender.is_empty() {
            if let Some([fx, fy]) = flange_m {
                let tol_x = (0.04 * hw).max(3.0);
                let tol_y = (0.04 * hh).max(3.0);
                if fx < -tol_x || fy < -tol_y {
                    let proj_w = hw - 2.0 * fx;
                    let proj_h = hh - 2.0 * fy;
                    let over_x = (-fx).max(0.0);
                    let over_y = (-fy).max(0.0);
                    return Err(format!(
                        "port footprint overhang: child {} projected flange ({:.1}x{:.1} mm, roll {:.1}°) overhangs host {} pad ({:.1}x{:.1} mm) by ({:.1}, {:.1}) mm",
                        child_port.name, proj_w, proj_h, roll_deg, target_port.name, hw, hh, over_x, over_y
                    ));
                }
            }
        }
    }
    // Sanity invariant: aligned directions are anti-parallel
    debug_assert!(dot(unit(xf.dir(child_port.dir)), unit(target_port.dir)) < -0.999);
    Ok(xf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dot, FITTING};

    #[test]
    fn pattern_circle_defaults_to_centerline_straddling() {
        let pts = pattern_circle([0.0, 0.0, 10.0], [0.0, 0.0, 1.0], 100.0, 4, None).unwrap();
        assert_eq!(pts.len(), 4);
        let expected_deg = [45.0_f64, 135.0, 225.0, 315.0];
        for (i, ((pos, dir), deg)) in pts.iter().zip(expected_deg).enumerate() {
            let (s, c) = deg.to_radians().sin_cos();
            assert!((pos[0] - 100.0 * c).abs() < 1e-6, "idx {i}: {pos:?}");
            assert!((pos[1] - 100.0 * s).abs() < 1e-6, "idx {i}: {pos:?}");
            assert!((pos[2] - 10.0).abs() < 1e-6, "idx {i}: {pos:?}");
            assert!((dir[0] - c).abs() < 1e-6 && (dir[1] - s).abs() < 1e-6);
        }
        // Reject invalid inputs
        assert!(pattern_circle([0.0; 3], [0.0, 0.0, 1.0], 100.0, 0, None).is_err());
        assert!(pattern_circle([0.0; 3], [0.0, 0.0, 1.0], -5.0, 4, None).is_err());
        assert!(pattern_circle([0.0; 3], [0.0; 3], 100.0, 4, None).is_err());
    }

    #[test]
    fn pattern_rect_covers_corners_grid_and_perimeter_modes() {
        let f = Xf::shift([10.0, 20.0, 30.0]);
        let corners = pattern_rect(&f, 400.0, 300.0, 2, 2, 50.0, RectPatternMode::Corners).unwrap();
        assert_eq!(corners.len(), 4);
        assert!((corners[0][0] - (-140.0)).abs() < 1e-6 && (corners[0][1] - (-80.0)).abs() < 1e-6);
        assert!((corners[2][0] - 160.0).abs() < 1e-6 && (corners[2][1] - 120.0).abs() < 1e-6);

        let grid = pattern_rect(&f, 400.0, 300.0, 3, 2, 50.0, RectPatternMode::Grid).unwrap();
        assert_eq!(grid.len(), 6);

        let perim = pattern_rect(&f, 400.0, 300.0, 4, 3, 40.0, RectPatternMode::Perimeter).unwrap();
        assert_eq!(perim.len(), 2 * (4 + 3) - 4);

        // Red: inset >= half extent, bad cols/rows
        assert!(pattern_rect(&f, 200.0, 200.0, 2, 2, 100.0, RectPatternMode::Corners).is_err());
        assert!(pattern_rect(&f, 200.0, 200.0, 1, 2, 10.0, RectPatternMode::Perimeter).is_err());
        assert!(pattern_rect(&f, 200.0, 200.0, 0, 2, 10.0, RectPatternMode::Grid).is_err());
    }

    #[test]
    fn array_radial_and_mirror_pair_preserve_closedness_and_symmetry() {
        let gus = Part::rod("gus", FITTING, crate::Frame::at([100.0, 0.0, 0.0], [0.0, 0.0, 1.0]), 12.0, 0.0, 80.0, 8);
        let arr = array_radial(std::slice::from_ref(&gus), [0.0; 3], [0.0, 0.0, 1.0], 4, 0.0).unwrap();
        assert_eq!(arr.len(), 4);
        assert_eq!(arr[0].name, "gus_0");
        assert_eq!(arr[3].name, "gus_3");
        for p in &arr {
            assert!(p.faults().is_empty(), "{:?}", p.faults());
        }
        let mir = mirror_pair(std::slice::from_ref(&gus), [0.0; 3], [1.0, 0.0, 0.0]);
        assert_eq!(mir.len(), 2);
        assert_eq!(mir[1].name, "gus_mir");
        assert!(mir[1].faults().is_empty(), "{:?}", mir[1].faults());
        let (lo0, hi0) = mir[0].bounds();
        let (lo1, hi1) = mir[1].bounds();
        assert!((lo0[0] + hi1[0]).abs() < 1e-6 && (hi0[0] + lo1[0]).abs() < 1e-6);
        assert!(array_radial(&[gus], [0.0; 3], [0.0, 0.0, 1.0], 0, 0.0).is_err());
    }

    #[test]
    fn snap_port_aligns_anti_parallel_and_rejects_mismatched_kind() {
        let mut child = Port::new("in", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], 30.0);
        child.kind = "pole_top".into();
        child.size = 60.0;
        child.gender = "female".into();

        let mut host_ok = Port::new("top", [0.0, 0.0, 6000.0], [0.0, 0.0, 1.0], 30.0);
        host_ok.kind = "pole_top".into();
        host_ok.size = 60.0;
        host_ok.gender = "male".into();

        let xf = snap_port_to(&child, &host_ok, 90.0).expect("compatible ports snap");
        assert!(len(sub(xf.p(child.pos), host_ok.pos)) < 1e-6);
        assert!(dot(unit(xf.dir(child.dir)), unit(host_ok.dir)) < -0.9999);

        // Red: kind mismatch
        let mut host_bad = host_ok.clone();
        host_bad.kind = "flange".into();
        let err = snap_port_to(&child, &host_bad, 0.0).unwrap_err();
        assert!(err.contains("pole_top") && err.contains("flange"), "bad diagnostic: {err}");

        // Red: gender conflict
        let mut host_fem = host_ok.clone();
        host_fem.gender = "female".into();
        assert!(snap_port_to(&child, &host_fem, 0.0).is_err());

        // Red: size mismatch > 5%
        let mut host_big = host_ok.clone();
        host_big.size = 76.0;
        assert!(snap_port_to(&child, &host_big, 0.0).is_err());
    }

    #[test]
    fn snap_port_validates_2d_footprint_and_bolt_backing_under_roll() {
        // Host pad matches g1_civil baseline (160x200) vs upgraded (200x360)
        let mk_host = |w: f64, h: f64| {
            let mut p = Port::new("bracket_out", [0.0, -120.0, 1800.0], [0.0, -1.0, 0.0], w.min(h) * 0.5);
            p.kind = "bracket_mount".into();
            p.size = w.min(h);
            p.gender = "female".into();
            p.footprint = Some([w, h]);
            p
        };
        let mk_child = |w: f64, h: f64, bx: f64, by: f64| {
            let mut p = Port::new("root", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], w.min(h) * 0.5);
            p.kind = "bracket_mount".into();
            p.size = w.min(h);
            p.gender = "male".into();
            p.footprint = Some([w, h]);
            p.bolt_span = Some([bx, by]);
            p
        };

        // Green: 200x360 host backs 156x320 flange with bolt_span [126, 282]
        let arm_g1 = mk_child(156.0, 320.0, 126.0, 282.0);
        let pad_ok = mk_host(200.0, 360.0);
        let xf = snap_port_to(&arm_g1, &pad_ok, 0.0).expect("backed flange passes");
        let (bm, fm) = port_backing_margins(&arm_g1, &pad_ok, &xf);
        assert!(bm.unwrap()[0] > 30.0 && bm.unwrap()[1] > 30.0, "bolt margin {bm:?}");
        assert!(fm.unwrap()[0] > 20.0 && fm.unwrap()[1] > 18.0, "flange margin {fm:?}");

        // Red: parked e04ed81 g1_civil overhang (160x200 pad vs 156x320 flange, 282mm bolt span)
        let pad_g1_bad = mk_host(160.0, 200.0);
        let err_g1 = snap_port_to(&arm_g1, &pad_g1_bad, 0.0).unwrap_err();
        assert!(err_g1.contains("bolt_span overhang") || err_g1.contains("unsupported bolt"), "bad g1 err: {err_g1}");

        // Red: parked e04ed81 g4_frontier overhang (170x220 pad vs 166x280 flange, 242mm bolt span)
        let pad_g4_bad = mk_host(170.0, 220.0);
        let arm_g4 = mk_child(166.0, 280.0, 130.0, 242.0);
        let err_g4 = snap_port_to(&arm_g4, &pad_g4_bad, 0.0).unwrap_err();
        assert!(err_g4.contains("bolt_span overhang") || err_g4.contains("unsupported bolt"), "bad g4 err: {err_g4}");

        // Red under 90 deg roll: 156x320 rotated onto 200x360 exceeds X width (320 > 200)
        let err_roll = snap_port_to(&arm_g1, &pad_ok, 90.0).unwrap_err();
        assert!(err_roll.contains("90.0°"), "roll diagnostic missing: {err_roll}");
    }
}
