//! Phase 2 pure-Rust manifold geometry kernels:
//! - `extrude_poly`: arbitrary concave 2D polygon with inner holes -> closed solid with ear-clipped caps & continuous side UVs
//! - `profile_sweep`: arbitrary 2D cross-section swept along a 3D path (open or closed) with planar miter compensation
//! - `loft_frames`: general 3D loft across arbitrarily oriented `Frame`s with ear-clipped end caps
//! - `mirror`: reflection across a plane with winding + UV handedness preservation
use crate::{dot, frames, len, loop_frames, mul, sub, unit, Frame, Material, Part, V3};

type P2 = [f64; 2];

fn area2(poly: &[P2]) -> f64 {
    let n = poly.len();
    let mut s = 0.0;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        s += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * s
}

fn cross2(a: P2, b: P2, c: P2) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn dist2(a: P2, b: P2) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// Remove consecutive duplicate vertices and collinear intermediate vertices.
fn clean_ring(raw: &[P2]) -> Result<Vec<P2>, String> {
    let mut out: Vec<P2> = Vec::with_capacity(raw.len());
    for &p in raw {
        if out.last().is_none_or(|&q| dist2(p, q) > 1e-6) {
            out.push(p);
        }
    }
    if out.len() > 1 && dist2(out[0], *out.last().unwrap()) <= 1e-6 {
        out.pop();
    }
    if out.len() < 3 {
        return Err("polygon needs at least 3 distinct points".into());
    }
    Ok(out)
}

fn seg_intersect_strict(a: P2, b: P2, c: P2, d: P2) -> bool {
    let o1 = cross2(a, b, c);
    let o2 = cross2(a, b, d);
    let o3 = cross2(c, d, a);
    let o4 = cross2(c, d, b);
    const EPS: f64 = 1e-9;
    (o1 * o2 < -EPS) && (o3 * o4 < -EPS)
}

fn self_intersects(poly: &[P2]) -> bool {
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 { continue; }
            if seg_intersect_strict(a, b, poly[j], poly[(j + 1) % n]) {
                return true;
            }
        }
    }
    false
}

fn point_in_poly(pt: P2, poly: &[P2]) -> bool {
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

fn point_in_tri(p: P2, a: P2, b: P2, c: P2) -> bool {
    const EPS: f64 = -1e-9;
    cross2(a, b, p) >= EPS && cross2(b, c, p) >= EPS && cross2(c, a, p) >= EPS
}

/// Bridge inner CW holes into the outer CCW loop using the standard Eberly rightmost-vertex horizontal-ray bridge.
/// Returns a combined list of 2D vertices and a single CCW simple polygon index ring ready for ear-clipping.
fn bridge_holes(outer: &[P2], holes: &[Vec<P2>]) -> Result<(Vec<P2>, Vec<usize>), String> {
    let mut pts: Vec<P2> = outer.to_vec();
    let mut ring: Vec<usize> = (0..outer.len()).collect();
    if holes.is_empty() {
        return Ok((pts, ring));
    }

    // Append hole vertices in input order so `pts` stays aligned with `[outer, holes[0], holes[1], ...]`.
    let mut hole_bases = Vec::with_capacity(holes.len());
    for h in holes {
        hole_bases.push(pts.len());
        pts.extend_from_slice(h);
    }

    // Order holes from largest max-x to smallest so each bridge only intersects outer edges or already-bridged holes.
    let mut order: Vec<(usize, usize, f64)> = holes.iter().enumerate().map(|(hi, h)| {
        let (mi, mp) = h.iter().enumerate().max_by(|a, b| a.1[0].total_cmp(&b.1[0])).unwrap();
        (hi, mi, mp[0])
    }).collect();
    order.sort_by(|a, b| b.2.total_cmp(&a.2));

    for (hi, h_max_local, _) in order {
        let hole = &holes[hi];
        let base = hole_bases[hi];
        let m = hole[h_max_local]; // rightmost point of this hole

        // Cast ray +X from `m` to find nearest intersection with current `ring` edges
        let mut best_x = f64::MAX;
        let mut best_edge: Option<(usize, P2)> = None;
        let rn = ring.len();
        for ri in 0..rn {
            let a = pts[ring[ri]];
            let b = pts[ring[(ri + 1) % rn]];
            // Edge must straddle m.y going upwards (CCW interior is to the left -> right boundary goes upwards)
            if (a[1] <= m[1] && b[1] > m[1]) || (b[1] <= m[1] && a[1] > m[1]) {
                let t = (m[1] - a[1]) / (b[1] - a[1]);
                let ix = a[0] + t * (b[0] - a[0]);
                if ix >= m[0] - 1e-9 && ix < best_x {
                    best_x = ix;
                    best_edge = Some((ri, [ix, m[1]]));
                }
            }
        }
        let Some((ei, inter)) = best_edge else {
            return Err(format!("hole {hi} is not strictly inside the outer polygon"));
        };
        let va_pos = ei;
        let vb_pos = (ei + 1) % rn;
        let va = pts[ring[va_pos]];
        let vb = pts[ring[vb_pos]];
        // Candidate visible vertex P on the intersected edge: whichever endpoint has larger X (or exact hit vertex)
        let mut cand_pos = if (va[1] - m[1]).abs() < 1e-9 && va[0] >= m[0] - 1e-9 {
            va_pos
        } else if (vb[1] - m[1]).abs() < 1e-9 && vb[0] >= m[0] - 1e-9 {
            vb_pos
        } else if va[0] >= vb[0] {
            va_pos
        } else {
            vb_pos
        };
        let p_cand = pts[ring[cand_pos]];

        // Check if any reflex vertex of `ring` lies inside triangle (m, inter, p_cand)
        if dist2(inter, p_cand) > 1e-9 {
            let tri_ccw = cross2(m, inter, p_cand) > 0.0;
            let (t0, t1, t2) = if tri_ccw { (m, inter, p_cand) } else { (m, p_cand, inter) };
            let mut best_ang = f64::MAX;
            let mut best_d = f64::MAX;
            let mut found = None;
            for ri in 0..rn {
                if ri == cand_pos { continue; }
                let prev = pts[ring[(ri + rn - 1) % rn]];
                let cur = pts[ring[ri]];
                let next = pts[ring[(ri + 1) % rn]];
                if dist2(cur, m) < 1e-9 || dist2(cur, p_cand) < 1e-9 { continue; }
                // Reflex vertex in CCW polygon has cross2(prev, cur, next) < 0
                if cross2(prev, cur, next) >= 1e-9 { continue; }
                if point_in_tri(cur, t0, t1, t2) {
                    let dx = cur[0] - m[0];
                    let dy = (cur[1] - m[1]).abs();
                    let ang = dy.atan2(dx.max(1e-12));
                    let d = dist2(m, cur);
                    if ang < best_ang - 1e-9 || ((ang - best_ang).abs() <= 1e-9 && d < best_d) {
                        best_ang = ang;
                        best_d = d;
                        found = Some(ri);
                    }
                }
            }
            if let Some(ri) = found {
                cand_pos = ri;
            }
        }

        // Splice hole into `ring` at `cand_pos`:
        // ... -> ring[cand_pos] -> hole[h_max..end..h_max] -> ring[cand_pos] -> ...
        let mut new_ring = Vec::with_capacity(rn + hole.len() + 2);
        new_ring.extend_from_slice(&ring[..=cand_pos]);
        for k in 0..=hole.len() {
            new_ring.push(base + (h_max_local + k) % hole.len());
        }
        new_ring.push(ring[cand_pos]);
        new_ring.extend_from_slice(&ring[cand_pos + 1..]);
        ring = new_ring;
    }

    Ok((pts, ring))
}

/// Robust ear-clipping triangulation of a CCW simple polygon (possibly with zero-width hole bridges).
/// Returns triangles as `[usize; 3]` indices into `pts`.
pub fn triangulate_2d(outer_raw: &[P2], holes_raw: &[Vec<P2>]) -> Result<(Vec<P2>, Vec<[usize; 3]>), String> {
    let mut outer = clean_ring(outer_raw)?;
    if area2(&outer).abs() < 1e-6 {
        return Err("outer polygon has zero area".into());
    }
    if area2(&outer) < 0.0 {
        outer.reverse();
    }
    if self_intersects(&outer) {
        return Err("outer polygon crosses itself".into());
    }

    let mut holes: Vec<Vec<P2>> = Vec::with_capacity(holes_raw.len());
    for (hi, hr) in holes_raw.iter().enumerate() {
        let mut h = clean_ring(hr)?;
        if area2(&h).abs() < 1e-6 {
            return Err(format!("hole {hi} has zero area"));
        }
        if area2(&h) > 0.0 {
            h.reverse(); // holes must be CW
        }
        if self_intersects(&h) {
            return Err(format!("hole {hi} crosses itself"));
        }
        for &p in &h {
            if !point_in_poly(p, &outer) {
                return Err(format!("hole {hi} point {p:?} lies outside the outer polygon"));
            }
        }
        for (oi, a) in outer.iter().enumerate() {
            let b = outer[(oi + 1) % outer.len()];
            for (ji, c) in h.iter().enumerate() {
                let d = h[(ji + 1) % h.len()];
                if seg_intersect_strict(*a, b, *c, d) {
                    return Err(format!("hole {hi} crosses the outer polygon"));
                }
            }
        }
        for (prev_i, prev_h) in holes.iter().enumerate() {
            if point_in_poly(h[0], prev_h) || point_in_poly(prev_h[0], &h) {
                return Err(format!("hole {hi} overlaps hole {prev_i}"));
            }
            for (ai, a) in h.iter().enumerate() {
                let b = h[(ai + 1) % h.len()];
                for (bi, c) in prev_h.iter().enumerate() {
                    let d = prev_h[(bi + 1) % prev_h.len()];
                    if seg_intersect_strict(*a, b, *c, d) {
                        return Err(format!("hole {hi} crosses hole {prev_i}"));
                    }
                }
            }
        }
        holes.push(h);
    }

    let (pts, mut poly) = bridge_holes(&outer, &holes)?;
    let mut tris = Vec::with_capacity(poly.len().saturating_sub(2));
    let mut guard = poly.len() * poly.len() + 16;

    while poly.len() > 3 && guard > 0 {
        guard -= 1;
        let n = poly.len();
        let mut clipped = false;
        // Prefer the ear with the best minimum angle (largest normalized area / perimeter^2) to avoid slivers
        let mut best: Option<(usize, f64)> = None;
        for i in 0..n {
            let i0 = poly[(i + n - 1) % n];
            let i1 = poly[i];
            let i2 = poly[(i + 1) % n];
            let (a, b, c) = (pts[i0], pts[i1], pts[i2]);
            let cr = cross2(a, b, c);
            if cr <= 1e-10 { continue; }
            let mut empty = true;
            for j in 0..n {
                let idx = poly[j];
                if idx == i0 || idx == i1 || idx == i2 { continue; }
                let p = pts[idx];
                if dist2(p, a) < 1e-9 || dist2(p, b) < 1e-9 || dist2(p, c) < 1e-9 { continue; }
                if point_in_tri(p, a, b, c) {
                    empty = false;
                    break;
                }
            }
            if empty {
                let perim = dist2(a, b) + dist2(b, c) + dist2(c, a);
                let score = cr / (perim * perim).max(1e-12);
                if best.is_none_or(|(_, s)| score > s) {
                    best = Some((i, score));
                }
            }
        }
        if let Some((bi, _)) = best {
            let i0 = poly[(bi + n - 1) % n];
            let i1 = poly[bi];
            let i2 = poly[(bi + 1) % n];
            tris.push([i0, i1, i2]);
            poly.remove(bi);
            clipped = true;
        }
        if !clipped {
            // Fallback: remove any zero-area collinear vertex so ear-clipping can continue
            let mut removed = false;
            for i in 0..n {
                let a = pts[poly[(i + n - 1) % n]];
                let b = pts[poly[i]];
                let c = pts[poly[(i + 1) % n]];
                if cross2(a, b, c).abs() <= 1e-10 {
                    poly.remove(i);
                    removed = true;
                    break;
                }
            }
            if !removed {
                return Err("polygon triangulation stalled (check for touching or degenerate loops)".into());
            }
        }
    }
    if poly.len() == 3 {
        let (a, b, c) = (pts[poly[0]], pts[poly[1]], pts[poly[2]]);
        if cross2(a, b, c) > 1e-10 {
            tris.push([poly[0], poly[1], poly[2]]);
        }
    }
    if tris.is_empty() {
        return Err("polygon produced no triangles".into());
    }
    Ok((pts, tris))
}

/// K1: Extrude an arbitrary (concave OK) 2D outer polygon with zero or more inner hole loops along +Z from `0` to `height`.
pub fn extrude_poly(name: &str, material: Material, outer_raw: &[P2], holes_raw: &[Vec<P2>], height: f64) -> Result<Part, String> {
    if height <= 1e-6 {
        return Err(format!("extrude {name}: height must be above 0, not {height}"));
    }
    let mut outer = clean_ring(outer_raw)?;
    if area2(&outer) < 0.0 { outer.reverse(); }
    let mut holes: Vec<Vec<P2>> = Vec::with_capacity(holes_raw.len());
    for hr in holes_raw {
        let mut h = clean_ring(hr)?;
        if area2(&h) > 0.0 { h.reverse(); }
        holes.push(h);
    }
    let (pts, cap_tris) = triangulate_2d(&outer, &holes)?;

    let mut p = Part::new(name, material);
    // Vertex layout: 0..n = bottom (z = 0), n..2n = top (z = height)
    let n = pts.len() as u32;
    for &q in &pts { p.v.push([q[0], q[1], 0.0]); }
    for &q in &pts { p.v.push([q[0], q[1], height]); }

    // Bottom cap (downward normal -> reversed winding) and top cap (upward normal -> CCW)
    for &[i0, i1, i2] in &cap_tris {
        let (a, b, c) = (pts[i0], pts[i1], pts[i2]);
        p.tri([i0 as u32, i2 as u32, i1 as u32], [a, c, b]);
        p.tri([n + i0 as u32, n + i1 as u32, n + i2 as u32], [a, b, c]);
    }

    // Side walls for outer loop (CCW -> outward normal) and each hole loop (CW -> inward-facing cavity normal)
    let mut loop_start = 0usize;
    let all_loops: Vec<&[P2]> = std::iter::once(outer.as_slice()).chain(holes.iter().map(Vec::as_slice)).collect();
    for ring in all_loops {
        let rn = ring.len();
        let mut u = vec![0.0; rn + 1];
        for k in 0..rn { u[k + 1] = u[k] + dist2(ring[k], ring[(k + 1) % rn]); }
        for k in 0..rn {
            let a = (loop_start + k) as u32;
            let b = (loop_start + (k + 1) % rn) as u32;
            p.quad([a, b, n + b, n + a], [[u[k], 0.0], [u[k + 1], 0.0], [u[k + 1], height], [u[k], height]]);
        }
        loop_start += rn;
    }

    Ok(p.outward())
}

/// Fillet every corner (convex or concave) of a 2D polygon with a circular arc clamped to avoid edge overlap.
pub fn fillet_poly(raw: &[P2], radius: f64, steps: usize) -> Result<Vec<P2>, String> {
    let pts = clean_ring(raw)?;
    if radius <= 1e-6 {
        return Ok(pts);
    }
    let n = pts.len();
    let mut out: Vec<P2> = Vec::with_capacity(n * (steps.clamp(1, 8) + 1));
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];
        let e0 = [curr[0] - prev[0], curr[1] - prev[1]];
        let e1 = [next[0] - curr[0], next[1] - curr[1]];
        let l0 = e0[0].hypot(e0[1]);
        let l1 = e1[0].hypot(e1[1]);
        if l0 < 1e-6 || l1 < 1e-6 { continue; }
        let u0 = [e0[0] / l0, e0[1] / l0];
        let u1 = [e1[0] / l1, e1[1] / l1];
        let dot_u = (u0[0] * u1[0] + u0[1] * u1[1]).clamp(-1.0, 1.0);
        let turn = dot_u.acos();
        if turn < 1e-3 || turn > std::f64::consts::PI - 1e-3 {
            out.push(curr);
            continue;
        }
        let tan_half = (0.5 * turn).tan();
        let d = (radius * tan_half).min(0.42 * l0.min(l1));
        if d < 1e-4 {
            out.push(curr);
            continue;
        }
        let r_eff = d / tan_half;
        let t_start = [curr[0] - u0[0] * d, curr[1] - u0[1] * d];
        let cr = u0[0] * u1[1] - u0[1] * u1[0];
        let sgn = if cr >= 0.0 { 1.0 } else { -1.0 };
        let n0 = [-sgn * u0[1], sgn * u0[0]];
        let center = [t_start[0] + n0[0] * r_eff, t_start[1] + n0[1] * r_eff];
        let a0 = (t_start[1] - center[1]).atan2(t_start[0] - center[0]);
        let k = crate::quality::steps(steps.clamp(1, 8), r_eff, turn).clamp(1, 12);
        for s in 0..=k {
            let a = a0 + sgn * turn * (s as f64 / k as f64);
            let q = [center[0] + r_eff * a.cos(), center[1] + r_eff * a.sin()];
            if out.last().is_none_or(|&last| dist2(last, q) > 1e-5) {
                out.push(q);
            }
        }
    }
    clean_ring(&out)
}

/// Shift every edge of a 2D loop along its left normal by `inset` (inward for CCW outer, outward for CW hole).
fn offset_loop(ring: &[P2], inset: f64) -> Result<Vec<P2>, String> {
    let n = ring.len();
    if n < 3 {
        return Err("offset_loop needs >= 3 points".into());
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = ring[(i + n - 1) % n];
        let curr = ring[i];
        let next = ring[(i + 1) % n];
        let e0 = [curr[0] - prev[0], curr[1] - prev[1]];
        let e1 = [next[0] - curr[0], next[1] - curr[1]];
        let l0 = e0[0].hypot(e0[1]);
        let l1 = e1[0].hypot(e1[1]);
        if l0 < 1e-9 || l1 < 1e-9 {
            return Err("offset_loop hit degenerate edge".into());
        }
        let u0 = [e0[0] / l0, e0[1] / l0];
        let u1 = [e1[0] / l1, e1[1] / l1];
        let n0 = [-u0[1], u0[0]];
        let n1 = [-u1[1], u1[0]];
        let denom = u0[0] * u1[1] - u0[1] * u1[0];
        let mut cand = if denom.abs() < 1e-6 {
            [curr[0] + n0[0] * inset, curr[1] + n0[1] * inset]
        } else {
            let dp = [(n1[0] - n0[0]) * inset, (n1[1] - n0[1]) * inset];
            let t = (dp[0] * u1[1] - dp[1] * u1[0]) / denom;
            [curr[0] + n0[0] * inset + u0[0] * t, curr[1] + n0[1] * inset + u0[1] * t]
        };
        let off = [cand[0] - curr[0], cand[1] - curr[1]];
        let ol = off[0].hypot(off[1]);
        let max_miter = 2.2 * inset;
        if ol > max_miter && ol > 1e-9 {
            let k = max_miter / ol;
            cand = [curr[0] + off[0] * k, curr[1] + off[1] * k];
        }
        out.push(cand);
    }
    Ok(out)
}

/// K1b: Extrude an arbitrary (concave OK) 2D polygon with optional inner holes along +Z with quarter-round/chamfered top & bottom bevels.
pub fn extrude_beveled(name: &str, material: Material, outer_raw: &[P2], holes_raw: &[Vec<P2>], height: f64, bevel: f64) -> Result<Part, String> {
    if height <= 1e-6 {
        return Err(format!("extrude_beveled {name}: height must be above 0, not {height}"));
    }
    let (b_raw, steps) = crate::style::get().slab_bevel(bevel, height);
    if b_raw <= 1e-6 {
        return extrude_poly(name, material, outer_raw, holes_raw, height);
    }
    let mut outer = clean_ring(outer_raw)?;
    if area2(&outer) < 0.0 { outer.reverse(); }
    let mut holes: Vec<Vec<P2>> = Vec::with_capacity(holes_raw.len());
    for hr in holes_raw {
        let mut h = clean_ring(hr)?;
        if area2(&h) > 0.0 { h.reverse(); }
        holes.push(h);
    }
    let outer_area = area2(&outer);

    // Clamp bevel so neither outer nor any hole self-intersects or flips sign at full inset
    let mut b = b_raw.min(0.42 * height);
    let mut safe_ok = false;
    for _ in 0..5 {
        let ok_o = offset_loop(&outer, b).ok().filter(|r| !self_intersects(r) && area2(r) > 0.05 * outer_area);
        let ok_h = holes.iter().all(|h| {
            let ha = area2(h);
            offset_loop(h, b).ok().is_some_and(|r| !self_intersects(&r) && area2(&r) < 0.5 * ha)
        });
        if ok_o.is_some() && ok_h {
            if let Some(oi) = ok_o {
                let hi_ok = holes.iter().all(|h| {
                    offset_loop(h, b).ok().is_some_and(|r| r.iter().all(|&pt| point_in_poly(pt, &oi)))
                });
                if hi_ok { safe_ok = true; break; }
            }
        }
        b *= 0.5;
    }
    if !safe_ok || b <= 1e-4 {
        return extrude_poly(name, material, outer_raw, holes_raw, height);
    }

    // Profile levels: (inset, z) from bottom cap (inset=b, z=0) -> vertical walls -> top cap (inset=b, z=height)
    let mut levels: Vec<(f64, f64)> = Vec::with_capacity(2 * (steps + 1));
    for k in 0..=steps {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
        levels.push((b * (1.0 - a.sin()), b * (1.0 - a.cos())));
    }
    for k in (0..=steps).rev() {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
        levels.push((b * (1.0 - a.sin()), height - b * (1.0 - a.cos())));
    }

    let outer_in = offset_loop(&outer, b)?;
    let holes_in: Vec<Vec<P2>> = holes.iter().map(|h| offset_loop(h, b)).collect::<Result<_, _>>()?;
    let (cap_pts, cap_tris) = triangulate_2d(&outer_in, &holes_in)?;

    let mut p = Part::new(name, material);
    let nl = levels.len();
    let nc = cap_pts.len() as u32;
    // Cap vertices: 0..nc = bottom (z = 0), nc..2*nc = top (z = height)
    for &q in &cap_pts { p.v.push([q[0], q[1], 0.0]); }
    for &q in &cap_pts { p.v.push([q[0], q[1], height]); }
    for &[i0, i1, i2] in &cap_tris {
        let (a, b2, c) = (cap_pts[i0], cap_pts[i1], cap_pts[i2]);
        p.tri([i0 as u32, i2 as u32, i1 as u32], [a, c, b2]);
        p.tri([nc + i0 as u32, nc + i1 as u32, nc + i2 as u32], [a, b2, c]);
    }

    // Side & bevel quad strips for outer loop and each hole loop, sharing cap vertices at li == 0 and li == nl - 1
    let all_loops: Vec<&[P2]> = std::iter::once(outer.as_slice()).chain(holes.iter().map(Vec::as_slice)).collect();
    let mut vs = vec![0.0; nl];
    for li in 1..nl {
        vs[li] = vs[li - 1] + (levels[li].0 - levels[li - 1].0).hypot(levels[li].1 - levels[li - 1].1);
    }
    let mut cap_start = 0u32;
    for ring in all_loops {
        let rn = ring.len();
        let mid_base = p.v.len() as u32;
        let mut rings_2d: Vec<Vec<P2>> = Vec::with_capacity(nl);
        for (li, &(ins, z)) in levels.iter().enumerate() {
            let r2 = if ins <= 1e-9 { ring.to_vec() } else { offset_loop(ring, ins)? };
            if li > 0 && li + 1 < nl {
                for &q in &r2 { p.v.push([q[0], q[1], z]); }
            }
            rings_2d.push(r2);
        }
        let vid = |li: usize, k: usize| -> u32 {
            if li == 0 {
                cap_start + k as u32
            } else if li + 1 == nl {
                nc + cap_start + k as u32
            } else {
                mid_base + ((li - 1) * rn + k) as u32
            }
        };
        for li in 0..nl - 1 {
            let r0 = &rings_2d[li];
            let r1 = &rings_2d[li + 1];
            let mut u0 = vec![0.0; rn + 1];
            let mut u1 = vec![0.0; rn + 1];
            for k in 0..rn {
                u0[k + 1] = u0[k] + dist2(r0[k], r0[(k + 1) % rn]);
                u1[k + 1] = u1[k] + dist2(r1[k], r1[(k + 1) % rn]);
            }
            for k in 0..rn {
                let k1 = (k + 1) % rn;
                p.quad(
                    [vid(li, k), vid(li, k1), vid(li + 1, k1), vid(li + 1, k)],
                    [[u0[k], vs[li]], [u0[k1], vs[li]], [u1[k1], vs[li + 1]], [u1[k], vs[li + 1]]],
                );
            }
        }
        cap_start += rn as u32;
    }

    Ok(p.outward())
}
/// Every ring must have the same point count (>= 3). End caps use ear-clipping (safe for concave outlines).
pub fn loft_frames(name: &str, material: Material, rings: &[(Frame, Vec<P2>)], caps: bool) -> Result<Part, String> {
    if rings.len() < 2 {
        return Err(format!("loft_frames {name}: needs at least 2 rings"));
    }
    let n = rings[0].1.len();
    if n < 3 || rings.iter().any(|r| r.1.len() != n) {
        return Err(format!("loft_frames {name}: every ring must have the same point count (>= 3)"));
    }
    let flip = area2(&rings[0].1) < 0.0;
    let m = rings.len();
    let mut p = Part::new(name, material);
    let mut oriented: Vec<Vec<P2>> = Vec::with_capacity(m);
    for (fr, sec) in rings {
        let mut s = sec.clone();
        if flip { s.reverse(); }
        for &q in &s { p.v.push(fr.p(q[0], q[1], 0.0)); }
        oriented.push(s);
    }

    // Continuous U along each ring perimeter, V along ring-to-ring arc length
    let us: Vec<Vec<f64>> = (0..m).map(|i| {
        let mut u = vec![0.0; n + 1];
        for k in 0..n {
            let a = p.v[i * n + k];
            let b = p.v[i * n + (k + 1) % n];
            u[k + 1] = u[k] + len(sub(b, a));
        }
        u
    }).collect();
    let mut vs = vec![0.0; m];
    for i in 1..m {
        let step: f64 = (0..n).map(|k| len(sub(p.v[i * n + k], p.v[(i - 1) * n + k]))).sum::<f64>() / n as f64;
        vs[i] = vs[i - 1] + step.max(1e-6);
    }

    for i in 0..m - 1 {
        for k in 0..n {
            let k1 = (k + 1) % n;
            let a = (i * n + k) as u32;
            let b = (i * n + k1) as u32;
            let c = ((i + 1) * n + k1) as u32;
            let d = ((i + 1) * n + k) as u32;
            p.quad([a, b, c, d], [[us[i][k], vs[i]], [us[i][k + 1], vs[i]], [us[i + 1][k + 1], vs[i + 1]], [us[i + 1][k], vs[i + 1]]]);
        }
    }

    if caps {
        let (pts0, tris0) = triangulate_2d(&oriented[0], &[])?;
        for &[i0, i1, i2] in &tris0 {
            p.tri([i0 as u32, i2 as u32, i1 as u32], [pts0[i0], pts0[i2], pts0[i1]]);
        }
        let last_off = ((m - 1) * n) as u32;
        let (pts1, tris1) = triangulate_2d(&oriented[m - 1], &[])?;
        for &[i0, i1, i2] in &tris1 {
            p.tri([last_off + i0 as u32, last_off + i1 as u32, last_off + i2 as u32], [pts1[i0], pts1[i1], pts1[i2]]);
        }
    } else {
        // Close last ring back to ring 0 (closed loop sweep)
        let last_step: f64 = (0..n).map(|k| len(sub(p.v[k], p.v[(m - 1) * n + k]))).sum::<f64>() / n as f64;
        let v_end = vs[m - 1] + last_step.max(1e-6);
        for k in 0..n {
            let k1 = (k + 1) % n;
            let a = ((m - 1) * n + k) as u32;
            let b = ((m - 1) * n + k1) as u32;
            let c = k1 as u32;
            let d = k as u32;
            p.quad([a, b, c, d], [[us[m - 1][k], vs[m - 1]], [us[m - 1][k + 1], vs[m - 1]], [us[0][k + 1], v_end], [us[0][k], v_end]]);
        }
    }

    Ok(p.outward())
}

/// K2: Sweep an arbitrary (concave OK) 2D cross-section along a 3D path (open or closed loop)
/// with planar miter compensation at corners so frames, cornices, curbs, and I-beams hold exact width through bends.
pub fn profile_sweep(name: &str, material: Material, section_raw: &[P2], path: &[V3], closed: bool) -> Result<Part, String> {
    let mut sec = clean_ring(section_raw)?;
    if area2(&sec).abs() < 1e-6 {
        return Err(format!("profile_sweep {name}: cross-section has zero area"));
    }
    if area2(&sec) < 0.0 { sec.reverse(); }
    if self_intersects(&sec) {
        return Err(format!("profile_sweep {name}: cross-section crosses itself"));
    }
    let min_pts = if closed { 3 } else { 2 };
    if path.len() < min_pts {
        return Err(format!("profile_sweep {name}: needs at least {min_pts} path points"));
    }
    let seg_count = if closed { path.len() } else { path.len() - 1 };
    for i in 0..seg_count {
        if len(sub(path[(i + 1) % path.len()], path[i])) < 1e-6 {
            return Err(format!("profile_sweep {name}: two path points in a row are the same"));
        }
    }

    let frs = if closed { loop_frames(path) } else { frames(path) };
    let m = frs.len();
    let mut rings: Vec<(Frame, Vec<P2>)> = Vec::with_capacity(m);

    for i in 0..m {
        let fr = frs[i];
        let is_corner = closed || (i > 0 && i + 1 < m);
        if !is_corner {
            rings.push((fr, sec.clone()));
            continue;
        }
        let d_in = unit(sub(path[i], path[(i + m - 1) % m]));
        let d_out = unit(sub(path[(i + 1) % m], path[i]));
        let cos_bend = dot(d_in, d_out).clamp(-1.0, 1.0);
        // Planar miter stretch along the bend plane vector in the frame's XY plane
        let half_cos = ((1.0 + cos_bend) * 0.5).max(0.0).sqrt();
        if half_cos > 0.9999 {
            rings.push((fr, sec.clone()));
            continue;
        }
        // Clamp extreme hairpin miters to 2.5x to prevent fold-over self-intersections
        let stretch = (1.0 / half_cos.max(0.4)).min(2.5);
        // Bend direction projected onto frame's XY plane (parallel to d_out - d_in)
        let bend_3d = sub(d_out, d_in);
        let bx = dot(bend_3d, fr.x);
        let by = dot(bend_3d, fr.y);
        let bl = bx.hypot(by);
        if bl < 1e-9 {
            rings.push((fr, sec.clone()));
            continue;
        }
        let (ux, uy) = (bx / bl, by / bl);
        // Stretch only the component of each section point along (ux, uy)
        let mitered: Vec<P2> = sec.iter().map(|&[x, y]| {
            let proj = x * ux + y * uy;
            let add_p = proj * (stretch - 1.0);
            [x + add_p * ux, y + add_p * uy]
        }).collect();
        rings.push((fr, mitered));
    }

    loft_frames(name, material, &rings, !closed)
}

/// K4: Reflect a `Part` across the plane passing through `origin` with unit normal `normal`.
/// Preserves positive outward volume and UV orientation by flipping triangle & UV winding.
pub fn mirror_part(p: &Part, origin: V3, normal: V3) -> Part {
    let n = unit(normal);
    let mut q = p.clone();
    for v in &mut q.v {
        let d = sub(*v, origin);
        *v = sub(*v, mul(n, 2.0 * dot(d, n)));
    }
    for t in &mut q.t { t.swap(1, 2); }
    for u in &mut q.uv { u.swap(1, 2); }
    q
}

/// Reflect a 3D point across the plane `(origin, normal)`.
pub fn mirror_point(pt: V3, origin: V3, normal: V3) -> V3 {
    let n = unit(normal);
    let d = sub(pt, origin);
    sub(pt, mul(n, 2.0 * dot(d, n)))
}

/// Reflect a 3D direction vector across the plane with unit normal `normal`.
pub fn mirror_dir(dir: V3, normal: V3) -> V3 {
    let n = unit(normal);
    sub(dir, mul(n, 2.0 * dot(dir, n)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{csg, FITTING};

    #[test]
    fn extrude_concave_l_wall_with_two_window_holes_is_closed_and_exact_volume() {
        // L-shaped wall plan: 4000 x 3000 with 1000 x 1000 notch -> concave outer polygon
        let outer = vec![
            [0.0, 0.0], [4000.0, 0.0], [4000.0, 2000.0],
            [3000.0, 2000.0], [3000.0, 3000.0], [0.0, 3000.0],
        ];
        // Two rectangular window cutouts inside the wall
        let h1 = vec![[400.0, 900.0], [1400.0, 900.0], [1400.0, 2200.0], [400.0, 2200.0]];
        let h2 = vec![[1800.0, 900.0], [2600.0, 900.0], [2600.0, 2200.0], [1800.0, 2200.0]];
        let p = extrude_poly("wall", FITTING, &outer, &[h1, h2], 200.0).unwrap();
        assert!(p.faults().is_empty(), "{:?}", p.faults());
        let expected_area = (4000.0 * 3000.0 - 1000.0 * 1000.0) - (1000.0 * 1300.0) - (800.0 * 1300.0);
        let expected_vol = expected_area * 200.0;
        assert!((p.volume() - expected_vol).abs() < 1e-3 * expected_vol, "vol={} expected={}", p.volume(), expected_vol);
        // Must survive Manifold CSG cleanly
        let cut_box = extrude_poly("c", FITTING, &[[100.0, 100.0], [300.0, 100.0], [300.0, 300.0], [100.0, 300.0]], &[], 250.0).unwrap();
        let after = csg::cut(&p, &[cut_box]).unwrap();
        assert!(after.faults().is_empty(), "{:?}", after.faults());
        // Also verify mixed-vertex-count holes where hole[0] is to the left of hole[1] (triggers max-x reordering)
        let rect_l = vec![[300.0, 800.0], [1200.0, 800.0], [1200.0, 2100.0], [300.0, 2100.0]];
        let mut arch_r = vec![[1800.0, 600.0], [2700.0, 600.0]];
        for i in 0..=8 {
            let a = std::f64::consts::PI * i as f64 / 8.0;
            arch_r.push([2250.0 + 450.0 * a.cos(), 1650.0 + 450.0 * a.sin()]);
        }
        let mixed = extrude_poly("mixed_wall", FITTING, &outer, &[rect_l, arch_r], 200.0).unwrap();
        assert!(mixed.faults().is_empty(), "{:?}", mixed.faults());
        assert!(mixed.volume() > 0.0);
    }

    #[test]
    fn extrude_rejects_overlapping_or_outside_holes() {
        let outer = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
        let outside = vec![[80.0, 20.0], [120.0, 20.0], [120.0, 60.0], [80.0, 60.0]];
        assert!(extrude_poly("bad", FITTING, &outer, &[outside], 10.0).is_err());
        let self_x = vec![[0.0, 0.0], [100.0, 100.0], [100.0, 0.0], [0.0, 100.0]];
        assert!(extrude_poly("bow", FITTING, &self_x, &[], 10.0).is_err());
    }

    #[test]
    fn profile_sweep_closed_window_frame_and_open_ibeam_are_closed_and_mitered() {
        // Concave stepped cornice/moulding section swept around a closed rectangular window frame
        let moulding = vec![[-25.0, -20.0], [25.0, -20.0], [25.0, 0.0], [10.0, 0.0], [10.0, 20.0], [-25.0, 20.0]];
        let frame_path = vec![[0.0, 0.0, 0.0], [1200.0, 0.0, 0.0], [1200.0, 0.0, 1600.0], [0.0, 0.0, 1600.0]];
        let frame = profile_sweep("win_frame", FITTING, &moulding, &frame_path, true).unwrap();
        assert!(frame.faults().is_empty(), "{:?}", frame.faults());
        assert!(frame.volume() > 0.0);

        // Concave I-beam section swept along an open bent path
        let ibeam = vec![
            [-60.0, -80.0], [60.0, -80.0], [60.0, -65.0], [8.0, -65.0],
            [8.0, 65.0], [60.0, 65.0], [60.0, 80.0], [-60.0, 80.0],
            [-60.0, 65.0], [-8.0, 65.0], [-8.0, -65.0], [-60.0, -65.0],
        ];
        let beam_path = vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0], [2000.0, 0.0, 3000.0]];
        let beam = profile_sweep("portal_beam", FITTING, &ibeam, &beam_path, false).unwrap();
        assert!(beam.faults().is_empty(), "{:?}", beam.faults());
        assert!(beam.volume() > 0.0);
    }

    #[test]
    fn mirror_preserves_positive_volume_and_zero_faults() {
        let outer = vec![[100.0, 0.0], [300.0, 0.0], [300.0, 80.0], [160.0, 80.0], [160.0, 200.0], [100.0, 200.0]];
        let a = extrude_poly("bracket_r", FITTING, &outer, &[], 40.0).unwrap();
        let b = mirror_part(&a, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        assert!(b.faults().is_empty(), "{:?}", b.faults());
        assert!((a.volume() - b.volume()).abs() < 1e-3, "a={} b={}", a.volume(), b.volume());
        let (lo, hi) = b.bounds();
        assert!((lo[0] - (-300.0)).abs() < 1e-6 && (hi[0] - (-100.0)).abs() < 1e-6, "{lo:?} {hi:?}");
    }

    #[test]
    fn fillet_poly_and_extrude_beveled_work_across_styles() {
        let l_shape = vec![
            [0.0, 0.0], [200.0, 0.0], [200.0, 80.0],
            [90.0, 80.0], [90.0, 180.0], [0.0, 180.0],
        ];
        let filleted = fillet_poly(&l_shape, 12.0, 3).unwrap();
        assert!(filleted.len() > l_shape.len(), "expected filleted corners");
        assert!(!self_intersects(&filleted), "fillet_poly must not self-intersect");

        let rect = vec![[-100.0, -80.0], [100.0, -80.0], [100.0, 80.0], [-100.0, 80.0]];
        let hole = vec![[-40.0, -30.0], [40.0, -30.0], [40.0, 30.0], [-40.0, 30.0]];
        let prev = crate::style::get();
        for st in [crate::style::ArtStyle::Realistic, crate::style::ArtStyle::Styled, crate::style::ArtStyle::Cartoony] {
            crate::style::set(st);
            let p = extrude_beveled("bev_plate", FITTING, &rect, &[hole.clone()], 24.0, 3.5).unwrap();
            assert!(p.faults().is_empty(), "{st:?}: {:?}", p.faults());
            assert!(p.volume() > 0.0);
        }
        crate::style::set(prev);
        let pl = extrude_beveled("bev_l", FITTING, &filleted, &[], 20.0, 3.0).unwrap();
        assert!(pl.faults().is_empty(), "{:?}", pl.faults());
    }
}
