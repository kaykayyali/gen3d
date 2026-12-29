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

/// Triangulate pre-cleaned loops without dropping or reordering vertices so `pts` stays aligned with
/// `[outer, holes[0], holes[1], ...]`.
fn triangulate_2d_exact(outer_in: &[P2], holes_in: &[Vec<P2>]) -> Result<(Vec<P2>, Vec<[usize; 3]>), String> {
    let mut outer = outer_in.to_vec();
    if outer.len() < 3 {
        return Err("outer polygon needs at least 3 distinct points".into());
    }
    if area2(&outer).abs() < 1e-6 {
        return Err("outer polygon has zero area".into());
    }
    if area2(&outer) < 0.0 {
        outer.reverse();
    }
    if self_intersects(&outer) {
        return Err("outer polygon crosses itself".into());
    }

    let mut holes: Vec<Vec<P2>> = Vec::with_capacity(holes_in.len());
    for (hi, hr) in holes_in.iter().enumerate() {
        if hr.len() < 3 {
            return Err(format!("hole {hi} needs at least 3 distinct points"));
        }
        let mut h = hr.clone();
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

/// Robust ear-clipping triangulation of a CCW simple polygon (possibly with zero-width hole bridges).
/// Returns triangles as `[usize; 3]` indices into `pts`.
pub fn triangulate_2d(outer_raw: &[P2], holes_raw: &[Vec<P2>]) -> Result<(Vec<P2>, Vec<[usize; 3]>), String> {
    let outer = clean_ring(outer_raw)?;
    let holes: Vec<Vec<P2>> = holes_raw.iter().map(|h| clean_ring(h)).collect::<Result<_, _>>()?;
    triangulate_2d_exact(&outer, &holes)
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
    let (pts, cap_tris) = triangulate_2d_exact(&outer, &holes)?;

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

    // Clamp bevel so neither outer nor any hole self-intersects, flips sign, crosses, or loses vertices at full inset
    let mut b = b_raw.min(0.42 * height);
    let mut safe_ok = false;
    let mut cap_cache: Option<(Vec<P2>, Vec<[usize; 3]>)> = None;
    let expected_cap_verts = outer.len() + holes.iter().map(Vec::len).sum::<usize>();
    for _ in 0..8 {
        let ok_o = offset_loop(&outer, b).ok().filter(|r| !self_intersects(r) && area2(r) > 0.05 * outer_area);
        let ok_hs: Option<Vec<Vec<P2>>> = holes.iter().map(|h| {
            let ha = area2(h);
            offset_loop(h, b).ok().filter(|r| !self_intersects(r) && area2(r) < 0.5 * ha)
        }).collect();
        if let (Some(oi), Some(hs)) = (ok_o, ok_hs) {
            if let Ok((cpts, ctris)) = triangulate_2d_exact(&oi, &hs) {
                if cpts.len() == expected_cap_verts {
                    cap_cache = Some((cpts, ctris));
                    safe_ok = true;
                    break;
                }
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

    let (cap_pts, cap_tris) = cap_cache.unwrap();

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

    let out = p.outward();
    // If degenerate ear-clipping or bevel offsetting left a bad edge, fall back to a clean unbeveled extrusion
    if out.faults().iter().any(|f| f.contains("not closed")) {
        return extrude_poly(name, material, outer_raw, holes_raw, height);
    }
    Ok(out)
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

/// K3b: `loft_frames` with optional controlled end-cap bevels/edge breaks (`end_bevel_mm`).
/// Preserves exact start and end station positions while inserting smooth beveled transitions.
pub fn loft_frames_ex(
    name: &str,
    material: Material,
    rings: &[(Frame, Vec<P2>)],
    caps: bool,
    end_bevel_mm: f64,
) -> Result<Part, String> {
    if !caps || end_bevel_mm <= 1e-4 || rings.len() < 2 {
        return loft_frames(name, material, rings, caps);
    }
    let b_raw = crate::style::get().slab_bevel(end_bevel_mm, 100.0).0;
    let steps = crate::style::get().slab_bevel(end_bevel_mm, 100.0).1.clamp(1, 6);
    if b_raw <= 1e-4 {
        return loft_frames(name, material, rings, caps);
    }
    let len0 = len(sub(rings[1].0.o, rings[0].0.o));
    let len1 = len(sub(rings[rings.len() - 1].0.o, rings[rings.len() - 2].0.o));
    let mut b = b_raw.min(0.35 * len0.min(len1));
    if b <= 1e-4 {
        return loft_frames(name, material, rings, caps);
    }

    let flip0 = area2(&rings[0].1) < 0.0;
    let mut sec0 = clean_ring(&rings[0].1)?;
    let mut sec1 = clean_ring(&rings[rings.len() - 1].1)?;
    if flip0 { sec0.reverse(); }
    if area2(&sec1) < 0.0 { sec1.reverse(); }
    if sec0.len() != rings[0].1.len() || sec1.len() != rings[rings.len() - 1].1.len() {
        return loft_frames(name, material, rings, caps);
    }

    let mut safe = false;
    for _ in 0..5 {
        let ok0 = offset_loop(&sec0, b).ok().is_some_and(|r| !self_intersects(&r) && area2(&r) > 0.05 * area2(&sec0));
        let ok1 = offset_loop(&sec1, b).ok().is_some_and(|r| !self_intersects(&r) && area2(&r) > 0.05 * area2(&sec1));
        if ok0 && ok1 { safe = true; break; }
        b *= 0.5;
    }
    if !safe || b <= 1e-4 {
        return loft_frames(name, material, rings, caps);
    }

    let mut out: Vec<(Frame, Vec<P2>)> = Vec::with_capacity(rings.len() + 2 * steps);
    let f0 = rings[0].0;
    let d0 = unit(sub(rings[1].0.o, f0.o));
    for k in 0..=steps {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
        let ins = b * (1.0 - a.sin());
        let off = b * (1.0 - a.cos());
        let fr = Frame { o: crate::add(f0.o, mul(d0, off)), ..f0 };
        let sec = if ins <= 1e-6 { rings[0].1.clone() } else {
            let mut r = offset_loop(&sec0, ins)?;
            if flip0 { r.reverse(); }
            r
        };
        out.push((fr, sec));
    }
    for r in &rings[1..rings.len() - 1] {
        out.push(r.clone());
    }
    let fn_last = rings[rings.len() - 1].0;
    let d1 = unit(sub(fn_last.o, rings[rings.len() - 2].0.o));
    for k in (0..=steps).rev() {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
        let ins = b * (1.0 - a.sin());
        let off = b * (1.0 - a.cos());
        let fr = Frame { o: sub(fn_last.o, mul(d1, off)), ..fn_last };
        let sec = if ins <= 1e-6 { rings[rings.len() - 1].1.clone() } else {
            let mut r = offset_loop(&sec1, ins)?;
            if flip0 { r.reverse(); }
            r
        };
        out.push((fr, sec));
    }
    loft_frames(name, material, &out, true)
}

/// Project `near` onto `part`'s nearest surface point and build a local orthonormal material-coordinate `Frame`
/// (`z` = outward surface normal, `y` = `up_hint` projected onto tangent plane, `x = cross(y, z)`).
pub fn surface_frame(part: &Part, near: V3, up_hint: V3) -> Option<Frame> {
    if part.t.is_empty() { return None; }
    let (pos, nrm) = part.nearest(near);
    let z = unit(nrm);
    let proj = sub(up_hint, mul(z, dot(up_hint, z)));
    let y = if len(proj) > 1e-6 { unit(proj) } else { crate::side(z) };
    let x = unit(crate::cross(y, z));
    Some(Frame { o: pos, x, y, z })
}

/// K9: Thin formed sheet-metal panel with bent peripheral flanges, optional return hems, and corner relief notches.
/// `outline_2d` lies on XY; the top face sits at `Z = flange_depth_mm.max(wall_mm)` with flanges bending down to `Z = 0`.
pub fn formed_sheet(
    name: &str,
    material: Material,
    outline_2d: &[P2],
    wall_mm: f64,
    flange_depth_mm: f64,
    return_lip_mm: f64,
    bend_r_mm: f64,
) -> Result<Part, String> {
    if wall_mm < 0.4 {
        return Err(format!("formed_sheet {name}: wall_mm must be >= 0.4 mm, got {wall_mm}"));
    }
    let mut outer = clean_ring(outline_2d)?;
    let outer_area_raw = area2(&outer);
    if outer_area_raw.abs() < 1e-3 {
        return Err(format!("formed_sheet {name}: outline has zero area"));
    }
    if outer_area_raw < 0.0 { outer.reverse(); }
    if self_intersects(&outer) {
        return Err(format!("formed_sheet {name}: outline crosses itself"));
    }
    let outer_area = area2(&outer);

    if flange_depth_mm <= wall_mm + 0.5 {
        return extrude_beveled(name, material, &outer, &[], wall_mm, bend_r_mm.min(0.35 * wall_mm));
    }

    let mut wall = wall_mm;
    let h = flange_depth_mm;
    let mut lip = if return_lip_mm > 0.5 && h > 2.0 * wall + 1.0 { return_lip_mm.max(wall + 0.5) } else { 0.0 };
    let mut b_top = bend_r_mm.clamp(0.0, (h - wall) * 0.45);
    let mut b_bot = if lip > wall + 0.5 {
        (bend_r_mm * 0.65).clamp(0.0, ((h - wall) * 0.35).min((lip - wall) * 0.45))
    } else {
        0.0
    };

    let mut safe = false;
    for _ in 0..6 {
        let max_ins = lip.max(wall + b_top);
        let ok = offset_loop(&outer, max_ins).ok().is_some_and(|r| {
            !self_intersects(&r)
                && area2(&r) > 0.04 * outer_area
                && r.iter().all(|&pt| point_in_poly(pt, &outer))
        });
        if ok {
            safe = true;
            break;
        }
        lip *= 0.65;
        if lip <= wall + 0.5 { lip = 0.0; }
        b_top *= 0.6;
        b_bot *= 0.6;
        wall = (wall * 0.85).max(0.5);
    }
    if !safe {
        return Err(format!("formed_sheet {name}: outline too narrow for formed flanges/return lip"));
    }

    let mut levels: Vec<(f64, f64)> = Vec::new();
    let push_lv = |lv: &mut Vec<(f64, f64)>, ins: f64, z: f64| {
        if lv.last().is_none_or(|&(pi, pz)| (pi - ins).hypot(pz - z) > 1e-4) {
            lv.push((ins, z));
        }
    };

    if b_top > 1e-3 {
        let steps = crate::quality::steps(4, b_top, std::f64::consts::FRAC_PI_2).clamp(1, 8);
        for k in 0..=steps {
            let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
            push_lv(&mut levels, b_top * (1.0 - a.sin()), h - b_top * (1.0 - a.cos()));
        }
    } else {
        push_lv(&mut levels, 0.0, h);
    }
    push_lv(&mut levels, 0.0, b_bot);

    if lip > 0.0 {
        if b_bot > 1e-3 {
            let steps = crate::quality::steps(3, b_bot, std::f64::consts::FRAC_PI_2).clamp(1, 6);
            for k in 1..=steps {
                let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
                push_lv(&mut levels, b_bot * (1.0 - a.cos()), b_bot * (1.0 - a.sin()));
            }
        } else {
            push_lv(&mut levels, 0.0, 0.0);
        }
        push_lv(&mut levels, lip, 0.0);
        push_lv(&mut levels, lip, wall);
        let b_bot_in = (b_bot - wall).max(0.0);
        if b_bot_in > 1e-3 {
            let steps = crate::quality::steps(3, b_bot_in, std::f64::consts::FRAC_PI_2).clamp(1, 6);
            for k in 0..=steps {
                let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
                push_lv(&mut levels, wall + b_bot_in * (1.0 - a.sin()), wall + b_bot_in * (1.0 - a.cos()));
            }
        } else {
            push_lv(&mut levels, wall, wall);
        }
    } else {
        push_lv(&mut levels, 0.0, 0.0);
        push_lv(&mut levels, wall, 0.0);
    }

    let b_top_in = (b_top - wall).max(0.0);
    push_lv(&mut levels, wall, h - wall - b_top_in);
    if b_top_in > 1e-3 {
        let steps = crate::quality::steps(3, b_top_in, std::f64::consts::FRAC_PI_2).clamp(1, 6);
        for k in 1..=steps {
            let a = std::f64::consts::FRAC_PI_2 * k as f64 / steps as f64;
            push_lv(&mut levels, wall + b_top_in * (1.0 - a.cos()), h - wall - b_top_in * (1.0 - a.sin()));
        }
    } else {
        push_lv(&mut levels, wall, h - wall);
    }

    let nl = levels.len();
    let rn = outer.len();
    let mut rings_2d: Vec<Vec<P2>> = Vec::with_capacity(nl);
    for &(ins, _) in &levels {
        let r2 = if ins <= 1e-9 { outer.clone() } else { offset_loop(&outer, ins)? };
        if self_intersects(&r2) || area2(&r2) <= 1e-3 {
            return Err(format!("formed_sheet {name}: inset {ins:.2} mm collapsed outline"));
        }
        rings_2d.push(r2);
    }

    let (cap_top_pts, cap_top_tris) = triangulate_2d(&rings_2d[0], &[])?;
    let (cap_bot_pts, cap_bot_tris) = triangulate_2d(&rings_2d[nl - 1], &[])?;
    if cap_top_pts.len() != rn || cap_bot_pts.len() != rn {
        return Err(format!("formed_sheet {name}: cap triangulation vertex mismatch"));
    }

    let mut p = Part::new(name, material);
    let nc = rn as u32;
    for &q in &cap_top_pts { p.v.push([q[0], q[1], levels[0].1]); }
    for &q in &cap_bot_pts { p.v.push([q[0], q[1], levels[nl - 1].1]); }
    for &[i0, i1, i2] in &cap_top_tris {
        p.tri([i0 as u32, i1 as u32, i2 as u32], [cap_top_pts[i0], cap_top_pts[i1], cap_top_pts[i2]]);
    }
    for &[i0, i1, i2] in &cap_bot_tris {
        p.tri([nc + i0 as u32, nc + i2 as u32, nc + i1 as u32], [cap_bot_pts[i0], cap_bot_pts[i2], cap_bot_pts[i1]]);
    }

    let mid_base = p.v.len() as u32;
    for li in 1..nl - 1 {
        let z = levels[li].1;
        for &q in &rings_2d[li] { p.v.push([q[0], q[1], z]); }
    }
    let mut vs = vec![0.0; nl];
    for li in 1..nl {
        vs[li] = vs[li - 1] + (levels[li].0 - levels[li - 1].0).hypot(levels[li].1 - levels[li - 1].1);
    }
    let vid = |li: usize, k: usize| -> u32 {
        if li == 0 { k as u32 }
        else if li + 1 == nl { nc + k as u32 }
        else { mid_base + ((li - 1) * rn + k) as u32 }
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
                [vid(li, k1), vid(li, k), vid(li + 1, k), vid(li + 1, k1)],
                [[u0[k1], vs[li]], [u0[k], vs[li]], [u1[k], vs[li + 1]], [u1[k1], vs[li + 1]]],
            );
        }
    }
    p = p.outward();

    // Add real corner relief notches below the top bend when flanges + return hem are present
    let z_notch_top = h - wall - b_top * 0.65 - 0.5;
    if lip > 0.0 && z_notch_top > wall + 1.5 {
        let r_notch = (wall * 0.85).clamp(1.2, 3.5);
        let mut cutters = Vec::new();
        for i in 0..rn {
            let prev = outer[(i + rn - 1) % rn];
            let curr = outer[i];
            let next = outer[(i + 1) % rn];
            let e0 = [curr[0] - prev[0], curr[1] - prev[1]];
            let e1 = [next[0] - curr[0], next[1] - curr[1]];
            let l0 = e0[0].hypot(e0[1]);
            let l1 = e1[0].hypot(e1[1]);
            if l0 < 3.0 * r_notch || l1 < 3.0 * r_notch { continue; }
            let d = ((e0[0] * e1[0] + e0[1] * e1[1]) / (l0 * l1)).clamp(-1.0, 1.0);
            if d.acos().to_degrees() < 35.0 { continue; }
            let fr = Frame::at([curr[0], curr[1], -0.5], [0.0, 0.0, 1.0]);
            cutters.push(Part::rod(&format!("{name}_notch_{i}"), material, fr, r_notch, 0.0, z_notch_top + 0.5, 10));
        }
        if !cutters.is_empty() {
            if let Ok(notched) = crate::csg::cut(&p, &cutters) {
                if notched.faults().is_empty() && notched.volume() > 0.5 * p.volume() {
                    p = notched;
                }
            }
        }
    }

    let faults = p.faults();
    if !faults.is_empty() {
        return Err(format!("formed_sheet {name}: {}", faults.join("; ")));
    }
    Ok(p)
}

/// K10: Adaptive curved sheet shell along `arc_pts` extruded along `+Z` to `height_mm` with thickness `wall_mm`
/// and an optional smooth rolled leading lip (`lip_mm`) at `Z = height_mm`.
pub fn curved_shell(
    name: &str,
    material: Material,
    arc_pts: &[P2],
    height_mm: f64,
    wall_mm: f64,
    lip_mm: f64,
    steps: usize,
) -> Result<Part, String> {
    let mut pts: Vec<P2> = Vec::with_capacity(arc_pts.len());
    for &q in arc_pts {
        if pts.last().is_none_or(|&prev| dist2(prev, q) > 1e-5) {
            pts.push(q);
        }
    }
    if pts.len() < 2 {
        return Err(format!("curved_shell {name}: needs at least 2 distinct arc points"));
    }
    if height_mm <= 0.5 || wall_mm < 0.4 {
        return Err(format!("curved_shell {name}: height_mm ({height_mm}) > 0.5 and wall_mm ({wall_mm}) >= 0.4 required"));
    }

    let lip_r = if lip_mm > 0.4 { lip_mm.min(height_mm * 0.32) } else { 0.0 };
    let mut prof: Vec<P2> = Vec::new();
    if lip_r > 0.4 {
        let n_lip = crate::quality::steps(steps.max(4), lip_r, std::f64::consts::PI).clamp(3, 12);
        prof.push([0.0, 0.0]);
        prof.push([wall_mm, 0.0]);
        prof.push([wall_mm, height_mm - 2.0 * lip_r]);
        let cz = height_mm - lip_r;
        for k in 1..=n_lip {
            let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * k as f64 / n_lip as f64;
            prof.push([wall_mm + lip_r * a.cos(), cz + lip_r * a.sin()]);
        }
        prof.push([0.0, height_mm]);
    } else {
        let eb = (wall_mm * 0.15).min(0.6).min(height_mm * 0.18);
        if eb > 0.15 {
            prof.push([eb, 0.0]);
            prof.push([wall_mm - eb, 0.0]);
            prof.push([wall_mm, eb]);
            prof.push([wall_mm, height_mm - eb]);
            prof.push([wall_mm - eb, height_mm]);
            prof.push([eb, height_mm]);
            prof.push([0.0, height_mm - eb]);
            prof.push([0.0, eb]);
        } else {
            prof.push([0.0, 0.0]);
            prof.push([wall_mm, 0.0]);
            prof.push([wall_mm, height_mm]);
            prof.push([0.0, height_mm]);
        }
    }

    let unit2 = |v: P2| -> P2 {
        let l = v[0].hypot(v[1]);
        if l < 1e-12 { [1.0, 0.0] } else { [v[0] / l, v[1] / l] }
    };
    let m = pts.len();
    let mut rings: Vec<(Frame, Vec<P2>)> = Vec::with_capacity(m);
    for i in 0..m {
        let t_in = if i > 0 {
            unit2([pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]])
        } else {
            unit2([pts[1][0] - pts[0][0], pts[1][1] - pts[0][1]])
        };
        let t_out = if i + 1 < m {
            unit2([pts[i + 1][0] - pts[i][0], pts[i + 1][1] - pts[i][1]])
        } else {
            unit2([pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]])
        };
        let t_sum = [t_in[0] + t_out[0], t_in[1] + t_out[1]];
        let t = if t_sum[0].hypot(t_sum[1]) > 1e-6 { unit2(t_sum) } else { t_out };
        let n = [t[1], -t[0]];
        let cos_b = (t_in[0] * t_out[0] + t_in[1] * t_out[1]).clamp(-1.0, 1.0);
        let stretch = if i == 0 || i + 1 == m {
            1.0
        } else {
            (1.0 / ((1.0 + cos_b) * 0.5).max(0.25).sqrt()).min(2.0)
        };
        let fr = Frame {
            o: [pts[i][0], pts[i][1], 0.0],
            x: [n[0], n[1], 0.0],
            y: [0.0, 0.0, 1.0],
            z: [t[0], t[1], 0.0],
        };
        let sec: Vec<P2> = prof.iter().map(|&[ox, oz]| [ox * stretch, oz]).collect();
        rings.push((fr, sec));
    }

    loft_frames(name, material, &rings, true)
}

/// Closed watertight tapered curved-wall band lofted from `r_bot` to `r_top` across
/// `Z = -height/2 .. +height/2` with wall thickness `wall_t` (inner radii `r_bot..r_top`,
/// outer radii `r_bot + wall_t .. r_top + wall_t`). Continuous arc-length UVs scaled by
/// `UV_TILE_MM` inside `Part::quad`. Handles full 360° rings and partial arcs cleanly.
#[allow(clippy::too_many_arguments)]
pub fn tapered_arc_band(
    name: &str,
    material: Material,
    r_bot: f64,
    r_top: f64,
    height: f64,
    wall_t: f64,
    arc_start_deg: f64,
    arc_span_deg: f64,
    steps: usize,
) -> Result<Part, String> {
    if !r_bot.is_finite() || r_bot <= 0.0 {
        return Err(format!("tapered_arc_band '{name}': r_bot must be > 0 mm (got {r_bot})"));
    }
    if !r_top.is_finite() || r_top <= 0.0 {
        return Err(format!("tapered_arc_band '{name}': r_top must be > 0 mm (got {r_top})"));
    }
    if !height.is_finite() || height <= 1.0 {
        return Err(format!("tapered_arc_band '{name}': height must be > 1 mm (got {height})"));
    }
    if !wall_t.is_finite() || wall_t < 1.0 {
        return Err(format!("tapered_arc_band '{name}': wall_t must be >= 1 mm (got {wall_t})"));
    }
    if !arc_start_deg.is_finite() {
        return Err(format!("tapered_arc_band '{name}': arc_start_deg must be finite (got {arc_start_deg})"));
    }
    if !arc_span_deg.is_finite() || arc_span_deg <= 5.0 || arc_span_deg > 360.0 {
        return Err(format!(
            "tapered_arc_band '{name}': arc_span_deg must be within (5, 360] deg (got {arc_span_deg})"
        ));
    }
    if steps < 4 {
        return Err(format!("tapered_arc_band '{name}': steps must be >= 4 (got {steps})"));
    }

    let is_full = (arc_span_deg - 360.0).abs() < 1e-6;
    let span_rad = arc_span_deg.to_radians();
    let start_rad = arc_start_deg.to_radians();
    let hz = height * 0.5;
    let r_bi = r_bot;
    let r_bo = r_bot + wall_t;
    let r_ti = r_top;
    let r_to = r_top + wall_t;
    let r_mid_in = 0.5 * (r_bi + r_ti);
    let r_mid_out = 0.5 * (r_bo + r_to);
    let slant = (r_top - r_bot).hypot(height);

    let cols = if is_full { steps } else { steps + 1 };
    let mut p = Part::new(name, material);
    // Vertex layout per column i: [ib, ob, ot, it]
    p.v.reserve(cols * 4);
    for i in 0..cols {
        let a = start_rad + span_rad * (i as f64 / steps as f64);
        let (s, c) = a.sin_cos();
        p.v.push([r_bi * c, r_bi * s, -hz]);
        p.v.push([r_bo * c, r_bo * s, -hz]);
        p.v.push([r_to * c, r_to * s, hz]);
        p.v.push([r_ti * c, r_ti * s, hz]);
    }

    let segs = steps;
    for i in 0..segs {
        let i1 = if is_full { (i + 1) % cols } else { i + 1 };
        let b0 = (i * 4) as u32;
        let b1 = (i1 * 4) as u32;
        let a0 = span_rad * (i as f64 / steps as f64);
        let a1 = span_rad * ((i + 1) as f64 / steps as f64);
        let uo0 = r_mid_out * a0;
        let uo1 = r_mid_out * a1;
        let ui0 = r_mid_in * a0;
        let ui1 = r_mid_in * a1;
        let um0 = 0.5 * (uo0 + ui0);
        let um1 = 0.5 * (uo1 + ui1);

        // Outer wall (radially outward)
        p.quad([b0 + 1, b1 + 1, b1 + 2, b0 + 2], [[uo0, 0.0], [uo1, 0.0], [uo1, slant], [uo0, slant]]);
        // Inner wall (radially inward)
        p.quad([b0 + 3, b1 + 3, b1, b0], [[ui0, slant], [ui1, slant], [ui1, 0.0], [ui0, 0.0]]);
        // Top annular face (+Z)
        p.quad([b0 + 2, b1 + 2, b1 + 3, b0 + 3], [[um0, 0.0], [um1, 0.0], [um1, wall_t], [um0, wall_t]]);
        // Bottom annular face (-Z)
        p.quad([b0, b1, b1 + 1, b0 + 1], [[um0, 0.0], [um1, 0.0], [um1, wall_t], [um0, wall_t]]);
    }

    if !is_full {
        // Start cap (normal -T)
        p.quad([0, 1, 2, 3], [[0.0, 0.0], [wall_t, 0.0], [wall_t, slant], [0.0, slant]]);
        // End cap (normal +T)
        let e = ((cols - 1) * 4) as u32;
        p.quad([e + 1, e, e + 3, e + 2], [[0.0, 0.0], [wall_t, 0.0], [wall_t, slant], [0.0, slant]]);
    }

    let out = p.outward();
    let faults = out.faults();
    if !faults.is_empty() {
        return Err(format!("tapered_arc_band '{name}': {}", faults.join("; ")));
    }
    Ok(out)
}

/// K11: Connected multi-row conformal tire tread wrapped onto a toroidal/cylindrical tire carcass (`+X` axle at `[0,0,0]`).
/// Produces interleaved central and shoulder lug patterns with tapered grooves, root fillets, and outer radius `<= outer_r`.
pub fn conformal_tread(
    name: &str,
    material: Material,
    outer_r: f64,
    width: f64,
    rows: usize,
    pitches: usize,
    lug_depth: f64,
    groove_taper: f64,
    root_fillet: f64,
    seed: u64,
) -> Result<Part, String> {
    if outer_r < 50.0 || width < 20.0 {
        return Err(format!("conformal_tread {name}: outer_r ({outer_r}) >= 50 and width ({width}) >= 20 required"));
    }
    if rows == 0 || pitches < 4 || lug_depth <= 0.5 || lug_depth >= outer_r * 0.35 {
        return Err(format!("conformal_tread {name}: invalid rows={rows}, pitches={pitches}, lug_depth={lug_depth}"));
    }
    let dl = crate::quality::detail_level();
    let p_count = pitches.clamp(4, 48);
    let r_count = rows.clamp(1, 7);
    let n_theta = match dl {
        0 => (p_count * 4).clamp(32, 96),
        1 => (p_count * 6).clamp(48, 160),
        _ => (p_count * 8).clamp(64, 224),
    };
    let n_x = (r_count * 6 + 6).clamp(12, 48);
    let hw = width * 0.5;
    let base_embed = (lug_depth * 0.55).clamp(3.0, 12.0);
    let shoulder_drop = (lug_depth * 0.45).min(outer_r * 0.025);
    let taper_w = groove_taper.clamp(0.5, lug_depth * 0.85);
    let fillet_w = root_fillet.clamp(0.5, lug_depth * 0.85);

    // Deterministic per-row phase and skew offsets from seed
    let mut h = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x517C_C1B7_2722_0A95);
    let mut next_f = || -> f64 {
        h = h.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = h;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    let jitter: Vec<f64> = (0..r_count).map(|_| (next_f() - 0.5) * 0.14).collect();

    let circ = std::f64::consts::TAU * outer_r;
    let pitch_mm = circ / p_count as f64;
    let row_w = (width * 0.90) / r_count as f64;
    let groove_x_half = (row_w * 0.14).clamp(2.0, 9.0);
    let groove_t_half = (pitch_mm * 0.16).clamp(3.0, 14.0);

    let carcass_r = |x: f64| -> f64 {
        let u = (x.abs() / hw).clamp(0.0, 1.0);
        let edge_t = ((u - 0.68) / 0.32).clamp(0.0, 1.0);
        (outer_r - lug_depth) - shoulder_drop * edge_t * edge_t
    };

    let lug_height = |theta: f64, x: f64| -> f64 {
        let u_norm = (x / (width * 0.45) + 1.0) * 0.5; // 0..1 across tread band
        if u_norm <= 0.0 || u_norm >= 1.0 {
            return 0.0;
        }
        let rf = u_norm * r_count as f64;
        let ri = (rf.floor() as usize).min(r_count - 1);
        let local_x = (rf - ri as f64 - 0.5) * row_w;
        // Signed axial distance inside this row's block
        let dx_in = row_w * 0.5 - groove_x_half - local_x.abs();

        // Interleave odd/even rows by half a pitch and alternate chevron skew toward shoulders
        let row_rel = ri as f64 - (r_count as f64 - 1.0) * 0.5;
        let skew = if r_count > 1 { row_rel.signum() * 0.35 } else { 0.0 };
        let phase = (if ri % 2 == 1 { 0.5 } else { 0.0 }) + jitter[ri];
        let s_theta = (theta / std::f64::consts::TAU) * p_count as f64 + phase + (local_x / row_w) * skew;
        let frac_t = s_theta - s_theta.floor() - 0.5; // -0.5..+0.5 within pitch
        let dt_in = (0.5 - frac_t.abs()) * pitch_mm - groove_t_half;

        // Smooth chamfered min distance inside lug footprint (gives tapered grooves + root fillets)
        let d_lug = dx_in.min(dt_in);
        let t = ((d_lug + fillet_w) / (fillet_w + taper_w)).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        (lug_depth * smooth).clamp(0.0, lug_depth)
    };

    // Build closed cross-section loop indices:
    // 0..n_x = outer surface x from -hw to +hw
    // n_x..2*n_x = inner carcass surface x from +hw back to -hw
    let loop_len = 2 * n_x;
    let xs: Vec<f64> = (0..n_x).map(|j| -hw + width * j as f64 / (n_x - 1) as f64).collect();
    let mut p = Part::new(name, material);
    let mut prof_v: Vec<Vec<f64>> = vec![vec![0.0; loop_len + 1]; n_theta];

    for i in 0..n_theta {
        let th = std::f64::consts::TAU * i as f64 / n_theta as f64;
        let (st, ct) = th.sin_cos();
        let mut ring_pts: Vec<V3> = Vec::with_capacity(loop_len);
        for j in 0..n_x {
            let x = xs[j];
            let r = (carcass_r(x) + lug_height(th, x)).min(outer_r);
            ring_pts.push([x, r * ct, r * st]);
        }
        for j in (0..n_x).rev() {
            let x = xs[j];
            let r = (carcass_r(x) - base_embed).max(10.0);
            ring_pts.push([x, r * ct, r * st]);
        }
        let mut s = 0.0;
        prof_v[i][0] = 0.0;
        for k in 0..loop_len {
            s += len(sub(ring_pts[(k + 1) % loop_len], ring_pts[k]));
            prof_v[i][k + 1] = s;
        }
        p.v.extend(ring_pts);
    }

    let u_step = (circ / 240.0).round().max(1.0) * 240.0 / n_theta as f64;
    for i in 0..n_theta {
        let i1 = (i + 1) % n_theta;
        let (u0, u1) = (u_step * i as f64, u_step * (i + 1) as f64);
        for k in 0..loop_len {
            let k1 = (k + 1) % loop_len;
            let q = [
                (i * loop_len + k) as u32,
                (i1 * loop_len + k) as u32,
                (i1 * loop_len + k1) as u32,
                (i * loop_len + k1) as u32,
            ];
            p.quad(q, [[u0, prof_v[i][k]], [u1, prof_v[i1][k]], [u1, prof_v[i1][k1]], [u0, prof_v[i][k1]]]);
        }
    }
    p = p.outward();
    let faults = p.faults();
    if !faults.is_empty() {
        return Err(format!("conformal_tread {name}: {}", faults.join("; ")));
    }
    Ok(p)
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

    #[test]
    fn extrude_beveled_holed_flange_repro_23() {
        // I-beam flange / concave outline with a 4-point rectangular hole across all art styles (#23)
        let prev = crate::style::get();
        let cases: Vec<(&str, Vec<P2>, Vec<Vec<P2>>, f64, f64)> = vec![
            (
                "ibeam_flange_hole",
                vec![
                    [-60.0, -40.0], [60.0, -40.0], [60.0, -28.0], [10.0, -28.0],
                    [10.0, 28.0], [60.0, 28.0], [60.0, 40.0], [-60.0, 40.0],
                    [-60.0, 28.0], [-10.0, 28.0], [-10.0, -28.0], [-60.0, -28.0],
                ],
                vec![vec![[-5.0, -12.0], [5.0, -12.0], [5.0, 12.0], [-5.0, 12.0]]],
                16.0,
                2.0,
            ),
            (
                "ibeam_flange_cw_outer_ccw_hole",
                vec![
                    [-60.0, -40.0], [-60.0, -28.0], [-10.0, -28.0], [-10.0, 28.0],
                    [-60.0, 28.0], [-60.0, 40.0], [60.0, 40.0], [60.0, 28.0],
                    [10.0, 28.0], [10.0, -28.0], [60.0, -28.0], [60.0, -40.0],
                ],
                vec![vec![[-4.0, -10.0], [4.0, -10.0], [4.0, 10.0], [-4.0, 10.0]]],
                12.0,
                1.5,
            ),
            (
                "flange_collinear_edge_with_hole",
                vec![[-60.0, -40.0], [0.0, -40.0], [60.0, -40.0], [60.0, 40.0], [-60.0, 40.0]],
                vec![vec![[-20.0, -15.0], [20.0, -15.0], [20.0, 15.0], [-20.0, 15.0]]],
                16.0,
                2.0,
            ),
            (
                "flange_hole_bridge_hits_vertex",
                vec![[-60.0, -40.0], [60.0, -40.0], [60.0, 0.0], [60.0, 40.0], [-60.0, 40.0]],
                vec![vec![[-20.0, -15.0], [20.0, -15.0], [20.0, 0.0], [-20.0, 0.0]]],
                16.0,
                2.0,
            ),
            (
                "ibeam_flange_hole_large_bevel",
                vec![
                    [-80.0, -50.0], [80.0, -50.0], [80.0, -34.0], [12.0, -34.0],
                    [12.0, 34.0], [80.0, 34.0], [80.0, 50.0], [-80.0, 50.0],
                    [-80.0, 34.0], [-12.0, 34.0], [-12.0, -34.0], [-80.0, -34.0],
                ],
                vec![vec![[-6.0, -16.0], [6.0, -16.0], [6.0, 16.0], [-6.0, 16.0]]],
                20.0,
                4.0,
            ),
            (
                "multi_hole_flange",
                vec![[-100.0, -60.0], [100.0, -60.0], [100.0, 60.0], [-100.0, 60.0]],
                vec![
                    vec![[-60.0, -20.0], [-20.0, -20.0], [-20.0, 20.0], [-60.0, 20.0]],
                    vec![[20.0, -20.0], [60.0, -20.0], [60.0, 20.0], [20.0, 20.0]],
                ],
                18.0,
                2.5,
            ),
            (
                "hole_in_upper_flange_notch",
                vec![
                    [-60.0, -40.0], [60.0, -40.0], [60.0, -10.0], [20.0, -10.0],
                    [20.0, 10.0], [60.0, 10.0], [60.0, 40.0], [-60.0, 40.0],
                ],
                vec![vec![[-40.0, -12.0], [-10.0, -12.0], [-10.0, 12.0], [-40.0, 12.0]]],
                16.0,
                2.5,
            ),
        ];
        for (label, outer, holes, h, bev) in cases {
            for st in [crate::style::ArtStyle::Realistic, crate::style::ArtStyle::Styled, crate::style::ArtStyle::Cartoony] {
                crate::style::set(st);
                let p = extrude_beveled(label, FITTING, &outer, &holes, h, bev)
                    .unwrap_or_else(|e| panic!("{label} {st:?} err: {e}"));
                let f = p.faults();
                assert!(f.is_empty(), "{label} {st:?} faults: {f:?}");
            }
        }
        crate::style::set(prev);
    }

    #[test]
    fn formed_sheet_with_flanges_return_hem_and_notches_is_closed() {
        let outline = vec![[-300.0, -200.0], [300.0, -200.0], [300.0, 200.0], [-300.0, 200.0]];
        let panel = formed_sheet("panel", FITTING, &outline, 2.5, 32.0, 14.0, 4.0).unwrap();
        assert!(panel.faults().is_empty(), "{:?}", panel.faults());
        assert!(panel.volume() > 0.0);
        let (lo, hi) = panel.bounds();
        assert!(lo[2].abs() < 1e-3 && (hi[2] - 32.0).abs() < 1e-3, "{lo:?} {hi:?}");

        let flat_panel = formed_sheet("flat_panel", FITTING, &outline, 3.0, 0.0, 0.0, 1.5).unwrap();
        assert!(flat_panel.faults().is_empty(), "{:?}", flat_panel.faults());
    }

    #[test]
    fn curved_shell_with_rolled_lip_and_loft_frames_ex_are_closed() {
        let mut arc = Vec::new();
        for i in 0..=12 {
            let a = std::f64::consts::PI * i as f64 / 12.0;
            arc.push([120.0 * a.cos(), 120.0 * a.sin()]);
        }
        let visor = curved_shell("visor", FITTING, &arc, 140.0, 3.0, 6.0, 8).unwrap();
        assert!(visor.faults().is_empty(), "{:?}", visor.faults());
        assert!(visor.volume() > 0.0);
        let (_, hi) = visor.bounds();
        assert!((hi[2] - 140.0).abs() < 1e-3);

        let r0 = vec![[-40.0, -30.0], [40.0, -30.0], [40.0, 30.0], [-40.0, 30.0]];
        let r1 = vec![[-28.0, -22.0], [28.0, -22.0], [28.0, 22.0], [-28.0, 22.0]];
        let f0 = Frame::at([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let f1 = Frame::at([0.0, 0.0, 120.0], [0.0, 0.0, 1.0]);
        let lofted = loft_frames_ex("flank", FITTING, &[(f0, r0), (f1, r1)], true, 2.5).unwrap();
        assert!(lofted.faults().is_empty(), "{:?}", lofted.faults());
        let sf = surface_frame(&lofted, [50.0, 0.0, 60.0], [0.0, 0.0, 1.0]).unwrap();
        assert!(len(sf.z) > 0.99);
    }

    #[test]
    fn conformal_tread_has_bounded_outer_radius_and_is_connected_manifold() {
        let outer_r = 370.0;
        let tread = conformal_tread("tread", FITTING, outer_r, 245.0, 4, 14, 14.0, 3.5, 2.5, 7).unwrap();
        assert!(tread.faults().is_empty(), "{:?}", tread.faults());
        assert!(tread.volume() > 0.0);
        let max_r = tread.v.iter().map(|v| v[1].hypot(v[2])).fold(0.0, f64::max);
        assert!(max_r <= outer_r + 0.25, "tread outer radius {max_r:.3} > {outer_r} + 0.25");
        assert!(max_r >= outer_r - 2.0, "tread outer radius {max_r:.3} unexpectedly recessed");
    }

    #[test]
    fn tapered_arc_band_red_and_green() {
        // Green: full 360 deg tapered ring matches analytical frustum shell volume (within facet chord error)
        let (r_bot, r_top, h, wt) = (81.5, 80.0, 110.0, 10.0);
        let full = tapered_arc_band("band_full", FITTING, r_bot, r_top, h, wt, 0.0, 360.0, 48).unwrap();
        assert!(full.faults().is_empty(), "full band faults: {:?}", full.faults());
        let ro_b = r_bot + wt;
        let ro_t = r_top + wt;
        let v_out = std::f64::consts::PI / 3.0 * h * (ro_b * ro_b + ro_b * ro_t + ro_t * ro_t);
        let v_in = std::f64::consts::PI / 3.0 * h * (r_bot * r_bot + r_bot * r_top + r_top * r_top);
        let expected = v_out - v_in;
        assert!((full.volume() - expected).abs() < 0.02 * expected, "vol={} expected={expected}", full.volume());
        let (lo, hi) = full.bounds();
        assert!((lo[2] + h * 0.5).abs() < 1e-6 && (hi[2] - h * 0.5).abs() < 1e-6);

        // Green: partial 170 deg tapered half-collar
        let half = tapered_arc_band("band_half", FITTING, 105.4, 103.9, 140.0, 8.0, 5.0, 170.0, 24).unwrap();
        assert!(half.faults().is_empty(), "half band faults: {:?}", half.faults());
        assert!(half.volume() > 0.0);

        // Red: bad inputs return actionable errors
        assert!(tapered_arc_band("b", FITTING, 0.0, 80.0, 100.0, 8.0, 0.0, 180.0, 12).is_err());
        assert!(tapered_arc_band("b", FITTING, 80.0, -5.0, 100.0, 8.0, 0.0, 180.0, 12).is_err());
        assert!(tapered_arc_band("b", FITTING, 80.0, 80.0, 1.0, 8.0, 0.0, 180.0, 12).is_err());
        assert!(tapered_arc_band("b", FITTING, 80.0, 80.0, 100.0, 0.5, 0.0, 180.0, 12).is_err());
        assert!(tapered_arc_band("b", FITTING, 80.0, 80.0, 100.0, 8.0, 0.0, 5.0, 12).is_err());
        assert!(tapered_arc_band("b", FITTING, 80.0, 80.0, 100.0, 8.0, 0.0, 365.0, 12).is_err());
        assert!(tapered_arc_band("b", FITTING, 80.0, 80.0, 100.0, 8.0, 0.0, 180.0, 3).is_err());
    }
}
