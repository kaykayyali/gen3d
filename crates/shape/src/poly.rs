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

/// Shared waypoint + radius + tangent-consumption validation for [`validate_pipe_bend`] and [`fillet_path_3d`].
/// Returns `(turn_angle_rad, tangent_len_mm, d_in, d_out)` for each interior corner.
fn check_pipe_tangents(waypoints: &[V3], radii: &[f64]) -> Result<Vec<(f64, f64, V3, V3)>, String> {
    if waypoints.len() < 2 {
        return Err(format!(
            "pipe path needs at least 2 waypoints (got {})",
            waypoints.len()
        ));
    }
    for (i, w) in waypoints.iter().enumerate() {
        if !w.iter().all(|c| c.is_finite()) {
            return Err(format!("waypoint {i} contains non-finite value {w:?}"));
        }
    }
    let expected_r = waypoints.len().saturating_sub(2);
    if radii.len() != expected_r {
        return Err(format!(
            "radii length ({}) must equal interior corner count ({expected_r} for {} waypoints)",
            radii.len(),
            waypoints.len()
        ));
    }
    let mut seg_lens = Vec::with_capacity(waypoints.len() - 1);
    for i in 0..waypoints.len() - 1 {
        let l = len(sub(waypoints[i + 1], waypoints[i]));
        if l < 1e-3 {
            return Err(format!(
                "segment {i} is too short ({l:.4} mm < 0.001 mm minimum)"
            ));
        }
        seg_lens.push(l);
    }
    let mut corners = Vec::with_capacity(expected_r);
    for k in 0..expected_r {
        let i = k + 1;
        let r = radii[k];
        if !r.is_finite() || r < 0.0 {
            return Err(format!(
                "corner {i}: bend radius must be finite and >= 0 mm (got {r})"
            ));
        }
        let d_in = unit(sub(waypoints[i], waypoints[i - 1]));
        let d_out = unit(sub(waypoints[i + 1], waypoints[i]));
        let turn = dot(d_in, d_out).clamp(-1.0, 1.0).acos();
        let t_k = if turn > 1e-3 {
            let half = turn * 0.5;
            if half.cos().abs() < 1e-6 {
                return Err(format!(
                    "corner {i}: 180 deg reversal cannot be filleted with a single circular arc"
                ));
            }
            let t = r * half.tan();
            if !t.is_finite() {
                return Err(format!("corner {i}: tangent length is non-finite for radius {r:.2} mm"));
            }
            t
        } else {
            0.0
        };
        corners.push((turn, t_k, d_in, d_out));
    }
    for s in 0..seg_lens.len() {
        let t_prev = if s == 0 { 0.0 } else { corners[s - 1].1 };
        let t_next = if s + 1 == seg_lens.len() { 0.0 } else { corners[s].1 };
        if t_prev + t_next > seg_lens[s] + 1e-6 {
            return Err(format!(
                "pipe bend tangent overlap on segment {s}: t_prev ({t_prev:.2} mm) + t_next ({t_next:.2} mm) = {:.2} mm > segment length {:.2} mm",
                t_prev + t_next,
                seg_lens[s]
            ));
        }
    }
    Ok(corners)
}

/// Validate a 3D bent pipe/boom centerline against minimum bend radius (`min_clr_ratio * section_depth_mm`)
/// and adjacent tangent consumption (`t_prev + t_next <= seg_len`). `min_clr_ratio = 0.0` permits sharp miters.
pub fn validate_pipe_bend(
    waypoints: &[V3],
    radii: &[f64],
    section_depth_mm: f64,
    min_clr_ratio: f64,
) -> Result<(), String> {
    if !section_depth_mm.is_finite() || section_depth_mm < 0.0 {
        return Err(format!(
            "validate_pipe_bend: section_depth_mm must be finite and >= 0 (got {section_depth_mm})"
        ));
    }
    if !min_clr_ratio.is_finite() || min_clr_ratio < 0.0 {
        return Err(format!(
            "validate_pipe_bend: min_clr_ratio must be finite and >= 0 (got {min_clr_ratio})"
        ));
    }
    let corners = check_pipe_tangents(waypoints, radii)?;
    let min_r = min_clr_ratio * section_depth_mm;
    for (k, &(turn, _, _, _)) in corners.iter().enumerate() {
        if turn > 1e-3 && radii[k] < min_r - 1e-6 {
            return Err(format!(
                "pipe bend violation at corner {}: bend radius {:.2} mm < minimum {:.2} mm ({min_clr_ratio:.2} * section_depth {section_depth_mm:.1} mm)",
                k + 1,
                radii[k],
                min_r
            ));
        }
    }
    Ok(())
}

/// Replace each interior corner of a 3D polyline with an exact tangent circular arc whose
/// chord-sagitta error stays `<= arc_tol_mm.max(0.25)`. Refuses overlapping tangents (never clamps `radii`).
pub fn fillet_path_3d(
    waypoints: &[V3],
    radii: &[f64],
    arc_tol_mm: f64,
) -> Result<Vec<V3>, String> {
    if !arc_tol_mm.is_finite() || arc_tol_mm <= 0.0 {
        return Err(format!("fillet_path_3d: arc_tol_mm must be finite and > 0 (got {arc_tol_mm})"));
    }
    let corners = check_pipe_tangents(waypoints, radii)?;
    let tol = arc_tol_mm.max(0.25);
    let push_uniq = |out: &mut Vec<V3>, pt: V3| {
        if out.last().is_none_or(|&prev| len(sub(pt, prev)) > 1e-4) {
            out.push(pt);
        }
    };
    let mut out = Vec::with_capacity(waypoints.len() * 8);
    out.push(waypoints[0]);
    for (k, &(turn, t_k, d_in, d_out)) in corners.iter().enumerate() {
        let p = waypoints[k + 1];
        let r = radii[k];
        if turn <= 1e-3 || r <= 1e-4 {
            push_uniq(&mut out, p);
            continue;
        }
        let u_raw = sub(d_out, mul(d_in, dot(d_out, d_in)));
        let u_plane = unit(u_raw);
        let p_start = sub(p, mul(d_in, t_k));
        let center = crate::add(p_start, mul(u_plane, r));
        let e0 = mul(u_plane, -1.0);
        let cos_max = (1.0 - tol / r).clamp(-1.0, 1.0);
        let dphi_max = (2.0 * cos_max.acos()).max(1e-4);
        let min_steps = (turn / dphi_max).ceil() as usize;
        let steps = crate::quality::steps(min_steps.clamp(2, 64), r, turn).clamp(2, 96);
        for s in 0..=steps {
            let phi = turn * (s as f64 / steps as f64);
            let (sp, cp) = phi.sin_cos();
            let q = crate::add(center, crate::add(mul(e0, r * cp), mul(d_in, r * sp)));
            push_uniq(&mut out, q);
        }
    }
    push_uniq(&mut out, *waypoints.last().unwrap());
    Ok(out)
}

/// Sweep a linearly tapered 2D cross-section (`sec_start` -> `sec_end` by arc length) along a 3D path
/// using rotation-minimizing parallel-transport frames seeded from `up_hint` (never calls `side()` mid-path,
/// so vertical `180°` goosenecks through `[0, 0, ±1]` stay twist-free). Delegates to [`loft_frames`].
pub fn tapered_sweep(
    name: &str,
    material: Material,
    sec_start: &[P2],
    sec_end: &[P2],
    path: &[V3],
    up_hint: V3,
) -> Result<Part, String> {
    if path.len() < 2 {
        return Err(format!("tapered_sweep '{name}': path needs at least 2 points (got {})", path.len()));
    }
    for (i, w) in path.iter().enumerate() {
        if !w.iter().all(|c| c.is_finite()) {
            return Err(format!("tapered_sweep '{name}': path point {i} is non-finite {w:?}"));
        }
    }
    if !up_hint.iter().all(|c| c.is_finite()) || len(up_hint) < 1e-6 {
        return Err(format!("tapered_sweep '{name}': up_hint must be finite and non-zero (got {up_hint:?})"));
    }
    if sec_start.len() < 3 || sec_start.len() != sec_end.len() {
        return Err(format!(
            "tapered_sweep '{name}': sec_start ({}) and sec_end ({}) must have matching vertex counts >= 3",
            sec_start.len(),
            sec_end.len()
        ));
    }
    for i in 0..path.len() - 1 {
        if len(sub(path[i + 1], path[i])) < 1e-6 {
            return Err(format!("tapered_sweep '{name}': duplicate consecutive path points at index {i}"));
        }
    }
    let mut s0 = sec_start.to_vec();
    let mut s1 = sec_end.to_vec();
    if area2(&s0).abs() < 1e-6 || area2(&s1).abs() < 1e-6 {
        return Err(format!("tapered_sweep '{name}': start or end cross-section has zero area"));
    }
    if area2(&s0) < 0.0 { s0.reverse(); }
    if area2(&s1) < 0.0 { s1.reverse(); }
    if self_intersects(&s0) || self_intersects(&s1) {
        return Err(format!("tapered_sweep '{name}': cross-section crosses itself"));
    }

    let m = path.len();
    let n = s0.len();
    let mut s_arc = vec![0.0; m];
    for i in 1..m {
        s_arc[i] = s_arc[i - 1] + len(sub(path[i], path[i - 1]));
    }
    let s_total = s_arc[m - 1].max(1e-6);

    let mut tans = Vec::with_capacity(m);
    for i in 0..m {
        let t = if i == 0 {
            unit(sub(path[1], path[0]))
        } else if i + 1 == m {
            unit(sub(path[m - 1], path[m - 2]))
        } else {
            let d_in = unit(sub(path[i], path[i - 1]));
            let d_out = unit(sub(path[i + 1], path[i]));
            let sum = crate::add(d_in, d_out);
            if len(sum) < 1e-6 { d_in } else { unit(sum) }
        };
        tans.push(t);
    }

    // Seed orthonormal right-handed frame at path[0] from up_hint
    let z0 = tans[0];
    let uh = unit(up_hint);
    let y0 = if dot(uh, z0).abs() > 0.99 {
        crate::side(z0)
    } else {
        unit(sub(uh, mul(z0, dot(uh, z0))))
    };
    let x0 = unit(crate::cross(y0, z0));
    let mut frs = Vec::with_capacity(m);
    frs.push(Frame { o: path[0], x: x0, y: y0, z: z0 });

    // Parallel-transport (double reflection) forward — never flips mid-path
    for i in 1..m {
        let prev = frs[i - 1];
        let v1 = sub(path[i], path[i - 1]);
        let c1 = dot(v1, v1).max(1e-18);
        let rx = sub(prev.x, mul(v1, 2.0 / c1 * dot(v1, prev.x)));
        let rt = sub(prev.z, mul(v1, 2.0 / c1 * dot(v1, prev.z)));
        let v2 = sub(tans[i], rt);
        let c2 = dot(v2, v2);
        let x_raw = if c2 < 1e-18 { rx } else { sub(rx, mul(v2, 2.0 / c2 * dot(v2, rx))) };
        let x = unit(sub(x_raw, mul(tans[i], dot(x_raw, tans[i]))));
        let y = unit(crate::cross(tans[i], x));
        frs.push(Frame { o: path[i], x, y, z: tans[i] });
    }

    // Build linearly interpolated + planar-mitered rings
    let mut rings: Vec<(Frame, Vec<P2>)> = Vec::with_capacity(m);
    for i in 0..m {
        let u = s_arc[i] / s_total;
        let sec: Vec<P2> = (0..n)
            .map(|k| [s0[k][0] + (s1[k][0] - s0[k][0]) * u, s0[k][1] + (s1[k][1] - s0[k][1]) * u])
            .collect();
        if i == 0 || i + 1 == m {
            rings.push((frs[i], sec));
            continue;
        }
        let d_in = unit(sub(path[i], path[i - 1]));
        let d_out = unit(sub(path[i + 1], path[i]));
        let cos_bend = dot(d_in, d_out).clamp(-1.0, 1.0);
        let half_cos = ((1.0 + cos_bend) * 0.5).max(0.0).sqrt();
        if half_cos > 0.9999 {
            rings.push((frs[i], sec));
            continue;
        }
        let stretch = (1.0 / half_cos.max(0.4)).min(2.5);
        let bend_3d = sub(d_out, d_in);
        let bx = dot(bend_3d, frs[i].x);
        let by = dot(bend_3d, frs[i].y);
        let bl = bx.hypot(by);
        if bl < 1e-9 {
            rings.push((frs[i], sec));
            continue;
        }
        let (ux, uy) = (bx / bl, by / bl);
        let mitered: Vec<P2> = sec
            .iter()
            .map(|&[x, y]| {
                let proj = x * ux + y * uy;
                let add_p = proj * (stretch - 1.0);
                [x + add_p * ux, y + add_p * uy]
            })
            .collect();
        rings.push((frs[i], mitered));
    }

    loft_frames(name, material, &rings, true)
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

fn catmull_rom_v3(p0: V3, p1: V3, p2: V3, p3: V3, u: f64) -> V3 {
    let dt = |a: V3, b: V3| len(sub(b, a)).max(1e-3).sqrt();
    let t0 = 0.0;
    let t1 = t0 + dt(p0, p1);
    let t2 = t1 + dt(p1, p2);
    let t3 = t2 + dt(p2, p3);
    let t = t1 + (t2 - t1) * u;
    let blend = |a: V3, b: V3, ta: f64, tb: f64| -> V3 {
        let w = (t - ta) / (tb - ta).max(1e-9);
        [
            a[0] + (b[0] - a[0]) * w,
            a[1] + (b[1] - a[1]) * w,
            a[2] + (b[2] - a[2]) * w,
        ]
    };
    let a1 = blend(p0, p1, t0, t1);
    let a2 = blend(p1, p2, t1, t2);
    let a3 = blend(p2, p3, t2, t3);
    let b1 = blend(a1, a2, t0, t2);
    let b2 = blend(a2, a3, t1, t3);
    blend(b1, b2, t1, t2)
}

fn catmull_rom_p2(p0: P2, p1: P2, p2: P2, p3: P2, u: f64) -> P2 {
    let r = catmull_rom_v3([p0[0], p0[1], 0.0], [p1[0], p1[1], 0.0], [p2[0], p2[1], 0.0], [p3[0], p3[1], 0.0], u);
    [r[0], r[1]]
}

/// P4-K1: Smooth centripetal Catmull-Rom spline loft across sparse `(Frame, Vec<P2>)` control stations.
/// Subdivides each span into `subdiv_per_span` rings with Gram-Schmidt orthonormalized frames,
/// falling back to linear vertex interpolation on any span whose spline ring would self-intersect.
pub fn loft_spline(
    name: &str,
    material: Material,
    control_rings: &[(Frame, Vec<P2>)],
    subdiv_per_span: usize,
    caps: bool,
    end_bevel_mm: f64,
) -> Result<Part, String> {
    if control_rings.len() < 2 {
        return Err(format!("loft_spline {name}: needs at least 2 control rings"));
    }
    let n = control_rings[0].1.len();
    if n < 3 || control_rings.iter().any(|r| r.1.len() != n) {
        return Err(format!("loft_spline {name}: every ring must have the same point count (>= 3)"));
    }
    let sub_n = subdiv_per_span.max(1);
    if control_rings.len() == 2 || sub_n == 1 {
        return loft_frames_ex(name, material, control_rings, caps, end_bevel_mm);
    }

    let m = control_rings.len();
    let phantom_frame = |a: &Frame, b: &Frame| Frame {
        o: sub(mul(a.o, 2.0), b.o),
        x: unit(sub(mul(a.x, 2.0), b.x)),
        y: unit(sub(mul(a.y, 2.0), b.y)),
        z: unit(sub(mul(a.z, 2.0), b.z)),
    };
    let phantom_ring = |a: &[P2], b: &[P2]| -> Vec<P2> {
        a.iter().zip(b.iter()).map(|(pa, pb)| [2.0 * pa[0] - pb[0], 2.0 * pa[1] - pb[1]]).collect()
    };

    let mut dense: Vec<(Frame, Vec<P2>)> = Vec::with_capacity((m - 1) * sub_n + 1);
    for i in 0..m - 1 {
        let f0 = if i == 0 { phantom_frame(&control_rings[0].0, &control_rings[1].0) } else { control_rings[i - 1].0 };
        let f1 = control_rings[i].0;
        let f2 = control_rings[i + 1].0;
        let f3 = if i + 2 == m { phantom_frame(&control_rings[m - 1].0, &control_rings[m - 2].0) } else { control_rings[i + 2].0 };

        let r0 = if i == 0 { phantom_ring(&control_rings[0].1, &control_rings[1].1) } else { control_rings[i - 1].1.clone() };
        let r1 = &control_rings[i].1;
        let r2 = &control_rings[i + 1].1;
        let r3 = if i + 2 == m { phantom_ring(&control_rings[m - 1].1, &control_rings[m - 2].1) } else { control_rings[i + 2].1.clone() };

        // Check whether spline rings stay simple across this span; otherwise use safe linear blend
        let mut span_rings: Vec<Vec<P2>> = Vec::with_capacity(sub_n);
        let mut bad_span = false;
        for s in 0..sub_n {
            if s == 0 {
                span_rings.push(r1.clone());
                continue;
            }
            let u = s as f64 / sub_n as f64;
            let sec: Vec<P2> = (0..n).map(|k| catmull_rom_p2(r0[k], r1[k], r2[k], r3[k], u)).collect();
            if self_intersects(&sec) || area2(&sec).abs() < 1e-4 {
                bad_span = true;
                break;
            }
            span_rings.push(sec);
        }
        if bad_span {
            span_rings.clear();
            for s in 0..sub_n {
                let u = s as f64 / sub_n as f64;
                let sec: Vec<P2> = (0..n).map(|k| [r1[k][0] + (r2[k][0] - r1[k][0]) * u, r1[k][1] + (r2[k][1] - r1[k][1]) * u]).collect();
                span_rings.push(sec);
            }
        }

        for (s, sec) in span_rings.into_iter().enumerate() {
            if s == 0 {
                dense.push((f1, sec));
                continue;
            }
            let u = s as f64 / sub_n as f64;
            let o = catmull_rom_v3(f0.o, f1.o, f2.o, f3.o, u);
            let z_raw = catmull_rom_v3(f0.z, f1.z, f2.z, f3.z, u);
            let z = if len(z_raw) < 1e-6 { unit(f1.z) } else { unit(z_raw) };
            let x_raw = catmull_rom_v3(f0.x, f1.x, f2.x, f3.x, u);
            let x_proj = sub(x_raw, mul(z, dot(x_raw, z)));
            let x = if len(x_proj) < 1e-6 { crate::side(z) } else { unit(x_proj) };
            let y = crate::cross(z, x);
            dense.push((Frame { o, x, y, z }, sec));
        }
    }
    dense.push(control_rings[m - 1].clone());
    loft_frames_ex(name, material, &dense, caps, end_bevel_mm)
}

/// P4-K2: Revolve a closed 2D `(r, z)` polygon around `+Z` with vertical circumferential flutes,
/// ribs, or sinusoidal prismatic waves modulated by a smooth cosine axial envelope.
#[allow(clippy::too_many_arguments)]
pub fn lathe_fluted(
    name: &str,
    material: Material,
    profile_rz: &[P2],
    sides: usize,
    flutes: usize,
    depth_mm: f64,
    mode: &str,
    z_range: [f64; 2],
    fade_mm: f64,
) -> Result<Part, String> {
    if !matches!(mode, "flute" | "rib" | "sine") {
        return Err(format!("lathe_fluted {name}: mode must be 'flute', 'rib', or 'sine' (got '{mode}')"));
    }
    if !depth_mm.is_finite() || depth_mm < 0.0 {
        return Err(format!("lathe_fluted {name}: depth_mm must be finite and >= 0 (got {depth_mm})"));
    }
    let mut prof = clean_ring(profile_rz)?;
    if prof.iter().any(|p| p[0] < -1e-6) {
        return Err(format!("lathe_fluted {name}: profile radii must be >= 0"));
    }
    if area2(&prof).abs() < 1e-6 {
        return Err(format!("lathe_fluted {name}: profile has zero area"));
    }
    if area2(&prof) < 0.0 {
        prof.reverse();
    }
    let max_r = prof.iter().map(|p| p[0]).fold(0.0, f64::max);
    let min_r = prof.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    let axis_floor = (0.03 * max_r).max(0.25);
    for p in &mut prof {
        if p[0] < axis_floor {
            p[0] = axis_floor;
        }
    }

    let z_lo = z_range[0].min(z_range[1]);
    let z_hi = z_range[0].max(z_range[1]);
    let fade = fade_mm.max(0.0);
    // Subdivide sparse vertical/sloped edges crossing [z_lo..z_hi] so axial fade & flutes appear on coarse profiles
    if flutes > 0 && depth_mm > 1e-6 && z_hi > z_lo + 1e-3 {
        let step_z = (fade.max(6.0) * 0.5).min(((z_hi - z_lo).max(12.0)) / 10.0).max(2.5);
        let mut dense_prof: Vec<P2> = Vec::with_capacity(prof.len() * 3);
        let n0 = prof.len();
        for i in 0..n0 {
            let a = prof[i];
            let b = prof[(i + 1) % n0];
            dense_prof.push(a);
            let dz = (b[1] - a[1]).abs();
            let e_lo = a[1].min(b[1]);
            let e_hi = a[1].max(b[1]);
            if dz > step_z && e_hi >= z_lo - 1e-6 && e_lo <= z_hi + 1e-6 {
                let steps = (dz / step_z).ceil() as usize;
                for s in 1..steps {
                    let t = s as f64 / steps as f64;
                    dense_prof.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
                }
            }
        }
        prof = dense_prof;
    }
    let total_sides = sides.max((flutes * 6).max(16)).clamp(16, 256);
    let m = prof.len();

    // Identify outer-wall vertices eligible for fluting & enforce minimum wall guard vs inner vertices at similar Z
    let hollow_like = min_r > axis_floor + 0.5 && (max_r - min_r) > 1.0;
    let mut modulate: Vec<bool> = vec![false; m];
    let mut min_allowed_r: Vec<f64> = vec![axis_floor; m];
    let z_span = prof.iter().map(|p| p[1]).fold(f64::MIN, f64::max) - prof.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let z_tol = (z_span * 0.25).max(6.0);
    for i in 0..m {
        let (ri, zi) = (prof[i][0], prof[i][1]);
        if ri <= axis_floor + 0.5 || zi < z_lo - 1e-6 || zi > z_hi + 1e-6 {
            continue;
        }
        if hollow_like {
            // Compare against nearby Z radii; outer vertices lie above the local midpoint
            let mut lmin = ri;
            let mut lmax = ri;
            for q in &prof {
                if (q[1] - zi).abs() <= z_tol {
                    lmin = lmin.min(q[0]);
                    lmax = lmax.max(q[0]);
                }
            }
            if lmax - lmin > 0.8 && ri >= 0.5 * (lmin + lmax) {
                modulate[i] = true;
                min_allowed_r[i] = (lmin + 0.6).max(axis_floor + 0.2);
            } else if lmax - lmin <= 0.8 {
                modulate[i] = true;
                min_allowed_r[i] = axis_floor + 0.2;
            }
        } else if ri >= max_r * 0.45 {
            modulate[i] = true;
            min_allowed_r[i] = axis_floor + 0.2;
        }
    }

    let env_at = |z: f64| -> f64 {
        if z < z_lo || z > z_hi || flutes == 0 || depth_mm <= 1e-6 {
            return 0.0;
        }
        if fade <= 1e-6 {
            return 1.0;
        }
        let e0 = ((z - z_lo) / fade).clamp(0.0, 1.0);
        let e1 = ((z_hi - z) / fade).clamp(0.0, 1.0);
        let s = e0.min(e1);
        0.5 - 0.5 * (std::f64::consts::PI * s).cos()
    };

    let wave_at = |theta: f64| -> f64 {
        if flutes == 0 { return 0.0; }
        let f = flutes as f64;
        match mode {
            "flute" => -(0.5 * f * theta).sin().abs(),
            "rib" => (0.5 * f * theta).sin().abs().powf(1.4),
            _ => 0.5 * (f * theta).sin(),
        }
    };

    // Precompute profile arc-length V coordinate and circumference U scale
    let mut vs = vec![0.0; m + 1];
    for j in 0..m {
        vs[j + 1] = vs[j] + dist2(prof[j], prof[(j + 1) % m]);
    }
    let circ_ref = std::f64::consts::TAU * max_r.max(1.0);

    let mut p = Part::new(name, material);
    for i in 0..total_sides {
        let theta = std::f64::consts::TAU * i as f64 / total_sides as f64;
        let (st, ct) = theta.sin_cos();
        let w = wave_at(theta);
        for j in 0..m {
            let (mut r, z) = (prof[j][0], prof[j][1]);
            if modulate[j] {
                let dr = env_at(z) * depth_mm * w;
                r = (r + dr).max(min_allowed_r[j]);
            }
            p.v.push([r * ct, r * st, z]);
        }
    }

    for i in 0..total_sides {
        let i1 = (i + 1) % total_sides;
        let u0 = circ_ref * i as f64 / total_sides as f64;
        let u1 = circ_ref * (i + 1) as f64 / total_sides as f64;
        for j in 0..m {
            let j1 = (j + 1) % m;
            let a = (i * m + j) as u32;
            let b = (i1 * m + j) as u32;
            let c = (i1 * m + j1) as u32;
            let d = (i * m + j1) as u32;
            p.quad([a, b, c, d], [[u0, vs[j]], [u1, vs[j]], [u1, vs[j + 1]], [u0, vs[j + 1]]]);
        }
    }
    Ok(p.outward())
}

/// P4-K3: Hollow cylindrical or conical sheet-metal shell with radially punched rectangular or
/// arch-topped through-slots (ventilated chimneys, barrel shrouds, muzzle brakes, machine guards).
#[allow(clippy::too_many_arguments)]
pub fn punched_shell(
    name: &str,
    material: Material,
    r_bot: f64,
    r_top: f64,
    wall_t: f64,
    height: f64,
    sides: usize,
    slot_count: usize,
    slot_w: f64,
    slot_h: f64,
    slot_z: f64,
    arched: bool,
) -> Result<Part, String> {
    if !r_bot.is_finite() || !r_top.is_finite() || !wall_t.is_finite() || !height.is_finite() {
        return Err(format!("punched_shell {name}: dimensions must be finite"));
    }
    if wall_t < 0.8 {
        return Err(format!("punched_shell {name}: wall_t ({wall_t:.2} mm) must be >= 0.8 mm"));
    }
    if r_bot <= wall_t + 1.0 || r_top <= wall_t + 1.0 {
        return Err(format!("punched_shell {name}: r_bot ({r_bot:.1}) and r_top ({r_top:.1}) must exceed wall_t + 1.0"));
    }
    if height <= 1.0 {
        return Err(format!("punched_shell {name}: height ({height:.1}) must be > 1.0 mm"));
    }

    let n_sides = sides.max(24).clamp(24, 192);
    let outline = [
        (r_bot - wall_t, 0.0),
        (r_bot, 0.0),
        (r_top, height),
        (r_top - wall_t, height),
    ];
    let shell = Part::ring(name, material, Frame::at([0.0; 3], [0.0, 0.0, 1.0]), &outline, n_sides);
    if slot_count == 0 {
        return Ok(shell);
    }
    if slot_w <= 1.0 || slot_h <= 1.0 {
        return Err(format!("punched_shell {name}: slot_w ({slot_w:.1}) and slot_h ({slot_h:.1}) must be > 1.0 mm"));
    }
    if slot_z - slot_h * 0.5 < 0.5 || slot_z + slot_h * 0.5 > height - 0.5 {
        return Err(format!("punched_shell {name}: slot band Z [{:.1}..{:.1}] must lie inside [0.5..{:.1}]", slot_z - slot_h * 0.5, slot_z + slot_h * 0.5, height - 0.5));
    }
    let t_at = (slot_z / height).clamp(0.0, 1.0);
    let r_outer_slot = r_bot + (r_top - r_bot) * t_at;
    let circ = std::f64::consts::TAU * r_outer_slot;
    if (slot_w * slot_count as f64) >= circ * 0.88 {
        return Err(format!("punched_shell {name}: {slot_count} slots of width {slot_w:.1} mm leave insufficient web around {circ:.1} mm circumference"));
    }

    let hw = slot_w * 0.5;
    let hh = slot_h * 0.5;
    let slot_poly: Vec<P2> = if arched && slot_h > slot_w * 0.55 {
        let ar = hw;
        let y_spring = hh - ar;
        let mut pts = vec![[-hw, -hh], [hw, -hh]];
        let segs = 8;
        for k in 0..=segs {
            let a = std::f64::consts::PI * k as f64 / segs as f64;
            pts.push([ar * a.cos(), y_spring + ar * a.sin()]);
        }
        pts
    } else {
        vec![[-hw, -hh], [hw, -hh], [hw, hh], [-hw, hh]]
    };

    let r_min = r_bot.min(r_top) - wall_t;
    let r_max = r_bot.max(r_top);
    let depth = (r_max - r_min) + 12.0;
    let mut base_punch = extrude_poly(&format!("{name}_punch"), material, &slot_poly, &[], depth)?;
    // Rotate +90° about X so 2D [x, y] stands upright in world [X, Z] (arch on top) and +Z -> -Y
    let rx = crate::Xf::about([0.0; 3], [1.0, 0.0, 0.0], 90.0);
    for v in &mut base_punch.v {
        let q = rx.p(*v);
        *v = [q[0], q[1] + (r_max + 6.0), q[2] + slot_z];
    }
    let cutters = crate::layout::array_radial(&[base_punch], [0.0; 3], [0.0, 0.0, 1.0], slot_count, 0.0)?;
    let mut out = crate::csg::cut(&shell, &cutters)?;
    out.name = name.into();
    Ok(out)
}

/// P4-K4: Array of drafted, root-filleted, tip-beveled cooling fins or cast ribs along `X`,
/// seated `-1.0 mm` into `Z = 0` for watertight Boolean union onto curved or flat housings.
#[allow(clippy::too_many_arguments)]
pub fn fin_bank(
    name: &str,
    material: Material,
    count: usize,
    pitch: f64,
    length_y: f64,
    height_z: f64,
    root_t: f64,
    tip_t: f64,
    root_fillet: f64,
    tip_bevel: f64,
    end_taper_y: f64,
) -> Result<Vec<Part>, String> {
    if count == 0 {
        return Err(format!("fin_bank {name}: count must be >= 1"));
    }
    if pitch <= root_t * 0.5 || length_y <= 2.0 || height_z <= 2.0 || root_t < 1.0 || tip_t < 0.6 {
        return Err(format!("fin_bank {name}: invalid dimensions (pitch={pitch}, len={length_y}, h={height_z}, root_t={root_t}, tip_t={tip_t})"));
    }
    if tip_t > root_t + 1e-6 {
        return Err(format!("fin_bank {name}: tip_t ({tip_t:.2}) must be <= root_t ({root_t:.2})"));
    }
    let rf = root_fillet.max(0.0).min(height_z * 0.35);
    let tb = tip_bevel.max(0.0).min(height_z * 0.25).min(tip_t * 0.42);
    let et = end_taper_y.max(0.0).min(length_y * 0.40);
    let hr = root_t * 0.5;
    let ht = tip_t * 0.5;
    let base_w = hr + rf;

    let make_sec = |scale_h: f64| -> Vec<P2> {
        let hz = (height_z * scale_h).max(2.0);
        let rf_s = rf.min(hz * 0.32);
        let tb_s = tb.min(hz * 0.24).min(ht * 0.42);
        let z_root = -1.0;
        let z_fil = rf_s;
        let z_bev = (hz - tb_s).max(z_fil + 0.3);
        let tip_top = (ht - tb_s * 0.65).max(0.25);
        vec![
            [-base_w, z_root],
            [base_w, z_root],
            [base_w, 0.0],
            [hr, z_fil],
            [ht, z_bev],
            [tip_top, hz],
            [-tip_top, hz],
            [-ht, z_bev],
            [-hr, z_fil],
            [-base_w, 0.0],
        ]
    };

    let hy = length_y * 0.5;
    let mid_sec = make_sec(1.0);
    let end_sec = if et > 0.5 { make_sec(0.58) } else { mid_sec.clone() };
    let fr_at = |y: f64| Frame { o: [0.0, y, 0.0], x: [1.0, 0.0, 0.0], y: [0.0, 0.0, 1.0], z: [0.0, -1.0, 0.0] };
    let mut rings = vec![];
    if et > 0.5 {
        rings.push((fr_at(-hy), end_sec.clone()));
        rings.push((fr_at(-hy + et), mid_sec.clone()));
        rings.push((fr_at(hy - et), mid_sec));
        rings.push((fr_at(hy), end_sec));
    } else {
        rings.push((fr_at(-hy), mid_sec.clone()));
        rings.push((fr_at(hy), mid_sec));
    }

    let base_fin = loft_frames(&format!("{name}_0"), material, &rings, true)?;
    let x0 = -0.5 * (count - 1) as f64 * pitch;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let mut f = base_fin.clone();
        f.name = format!("{name}_{i}");
        let dx = x0 + i as f64 * pitch;
        for v in &mut f.v {
            v[0] += dx;
        }
        out.push(f);
    }
    Ok(out)
}

/// P4-K5: Sweep a canonical mitered structural profile (`"l_angle"`, `"u_channel"`, `"t_mullion"`,
/// or `"rebate"` glazing frame) along an open or closed 3D polygon loop using exact planar miters.
pub fn mitered_frame(
    name: &str,
    material: Material,
    kind: &str,
    dims: [f64; 4],
    loop_pts: &[V3],
    closed: bool,
) -> Result<Part, String> {
    let [w, d, t, lip] = dims;
    if !dims.iter().all(|x| x.is_finite()) || w <= 2.0 || d <= 2.0 || t <= 0.5 {
        return Err(format!("mitered_frame {name}: dims [width, depth, thick, lip] must be finite and positive (got {dims:?})"));
    }
    if t >= 0.45 * w.min(d) {
        return Err(format!("mitered_frame {name}: thickness {t:.2} mm must be < 0.45 * min(w, d)"));
    }
    let hw = w * 0.5;
    let hd = d * 0.5;
    let sec: Vec<P2> = match kind {
        "l_angle" => vec![
            [-hw, -hd],
            [hw, -hd],
            [hw, -hd + t],
            [-hw + t, -hd + t],
            [-hw + t, hd],
            [-hw, hd],
        ],
        "u_channel" => vec![
            [-hw, -hd],
            [hw, -hd],
            [hw, hd],
            [hw - t, hd],
            [hw - t, -hd + t],
            [-hw + t, -hd + t],
            [-hw + t, hd],
            [-hw, hd],
        ],
        "t_mullion" => {
            let ht = t * 0.5;
            vec![
                [-hw, -hd],
                [hw, -hd],
                [hw, -hd + t],
                [ht, -hd + t],
                [ht, hd],
                [-ht, hd],
                [-ht, -hd + t],
                [-hw, -hd + t],
            ]
        }
        "rebate" => {
            let l = lip.clamp(t * 0.5, (w - t).min(d - t) * 0.85);
            vec![
                [-hw, -hd],
                [hw, -hd],
                [hw, hd - l],
                [hw - l, hd - l],
                [hw - l, hd],
                [-hw, hd],
            ]
        }
        other => {
            return Err(format!("mitered_frame {name}: unknown kind '{other}' (expected l_angle, u_channel, t_mullion, or rebate)"));
        }
    };
    profile_sweep(name, material, &sec, loop_pts, closed)
}

/// Filleted 2D structural cross-section ring (`"c_channel"`, `"lipped_channel"`, `"i_girder"`,
/// `"hat_channel"`, or `"box_chamfer"`) centered on `x ∈ [-width/2..+width/2]`,
/// `y ∈ [-height/2..+height/2]`, strictly CCW and non-self-intersecting.
///
/// `dims = [height, width, web_t, flange_t, lip_or_chamfer]`.
/// For `"c_channel"` / `"lipped_channel"`, the solid flat back web sits at `x = -width/2` and the
/// channel opens toward `+x` so that sweeping along `+Y` with `up_hint = +Z` places the flat web
/// outboard (`+X`) on the right rail and the open mouth inboard toward crossmembers.
pub fn structural_section(kind: &str, dims: [f64; 5], fillet_steps: usize) -> Result<Vec<P2>, String> {
    let [h, w, web_t, fl_t, lip_or_ch] = dims;
    if !dims.iter().all(|v| v.is_finite()) {
        return Err(format!("structural_section({kind}): dims must be finite (got {dims:?})"));
    }
    if h <= 4.0 || w <= 4.0 || web_t <= 0.5 || fl_t <= 0.5 {
        return Err(format!(
            "structural_section({kind}): invalid positive dims [h={h}, w={w}, web_t={web_t}, fl_t={fl_t}]"
        ));
    }
    let hh = h * 0.5;
    let hw = w * 0.5;
    let raw: Vec<P2> = match kind {
        "c_channel" => {
            if web_t >= w * 0.70 {
                return Err(format!("structural_section(c_channel): web_t ({web_t:.2}) must be < 0.70 * width ({:.2})", w * 0.70));
            }
            if 2.0 * fl_t >= h * 0.78 {
                return Err(format!("structural_section(c_channel): 2 * flange_t ({:.2}) must be < 0.78 * height ({:.2})", 2.0 * fl_t, h * 0.78));
            }
            vec![
                [-hw, -hh],
                [hw, -hh],
                [hw, -hh + fl_t],
                [-hw + web_t, -hh + fl_t],
                [-hw + web_t, hh - fl_t],
                [hw, hh - fl_t],
                [hw, hh],
                [-hw, hh],
            ]
        }
        "lipped_channel" => {
            if web_t >= w * 0.70 {
                return Err(format!("structural_section(lipped_channel): web_t ({web_t:.2}) must be < 0.70 * width ({:.2})", w * 0.70));
            }
            if lip_or_ch < fl_t * 1.05 {
                return Err(format!("structural_section(lipped_channel): lip ({lip_or_ch:.2}) must be >= 1.05 * flange_t ({:.2})", fl_t * 1.05));
            }
            if 2.0 * (fl_t + lip_or_ch) > h * 0.86 {
                return Err(format!(
                    "structural_section(lipped_channel): 2 * (flange_t + lip) ({:.2}) exceeds 0.86 * height ({:.2}) leaving insufficient open mouth",
                    2.0 * (fl_t + lip_or_ch),
                    h * 0.86
                ));
            }
            vec![
                [-hw, -hh],
                [hw, -hh],
                [hw, -hh + fl_t + lip_or_ch],
                [hw - web_t, -hh + fl_t + lip_or_ch],
                [hw - web_t, -hh + fl_t],
                [-hw + web_t, -hh + fl_t],
                [-hw + web_t, hh - fl_t],
                [hw - web_t, hh - fl_t],
                [hw - web_t, hh - fl_t - lip_or_ch],
                [hw, hh - fl_t - lip_or_ch],
                [hw, hh],
                [-hw, hh],
            ]
        }
        "i_girder" => {
            if web_t >= w * 0.72 {
                return Err(format!("structural_section(i_girder): web_t ({web_t:.2}) must be < 0.72 * width ({:.2})", w * 0.72));
            }
            if 2.0 * fl_t >= h * 0.78 {
                return Err(format!("structural_section(i_girder): 2 * flange_t ({:.2}) must be < 0.78 * height ({:.2})", 2.0 * fl_t, h * 0.78));
            }
            let wt2 = web_t * 0.5;
            let r_root = (if lip_or_ch > 0.5 { lip_or_ch } else { 1.15 * web_t.max(fl_t) })
                .clamp(1.5, 15.0)
                .min(0.42 * (hw - wt2))
                .min(0.28 * (h - 2.0 * fl_t));
            let r_out = if fillet_steps >= 1 {
                (0.22 * web_t.min(fl_t)).clamp(0.5, 2.6).min(0.35 * fl_t).min(0.35 * (hw - wt2))
            } else {
                0.0
            };
            let push_arc = |pts: &mut Vec<P2>, cx: f64, cy: f64, r: f64, a0: f64, a1: f64, segs: usize| {
                for s in 0..=segs {
                    let a = a0 + (a1 - a0) * (s as f64 / segs as f64);
                    pts.push([cx + r * a.cos(), cy + r * a.sin()]);
                }
            };
            let mut pts = Vec::new();
            let o_segs = fillet_steps.clamp(1, 3);
            let r_segs = if fillet_steps >= 1 { 4 } else { 1 };
            let push_outer = |pts: &mut Vec<P2>, x: f64, y: f64, cx: f64, cy: f64, a0: f64, a1: f64| {
                if r_out >= 0.5 {
                    push_arc(pts, cx, cy, r_out, a0, a1, o_segs);
                } else {
                    pts.push([x, y]);
                }
            };
            let fp2 = std::f64::consts::FRAC_PI_2;
            let pi = std::f64::consts::PI;
            // Bottom flange outer-left -> outer-right -> inner-right tip
            push_outer(&mut pts, -hw, -hh, -hw + r_out, -hh + r_out, pi, 1.5 * pi);
            push_outer(&mut pts, hw, -hh, hw - r_out, -hh + r_out, -fp2, 0.0);
            push_outer(&mut pts, hw, -hh + fl_t, hw - r_out, -hh + fl_t - r_out, 0.0, fp2);
            // Bottom-right concave root fillet
            push_arc(&mut pts, wt2 + r_root, -hh + fl_t + r_root, r_root, -fp2, -pi, r_segs);
            // Top-right concave root fillet
            push_arc(&mut pts, wt2 + r_root, hh - fl_t - r_root, r_root, pi, fp2, r_segs);
            // Top flange inner-right tip -> outer-right -> outer-left -> inner-left tip
            push_outer(&mut pts, hw, hh - fl_t, hw - r_out, hh - fl_t + r_out, -fp2, 0.0);
            push_outer(&mut pts, hw, hh, hw - r_out, hh - r_out, 0.0, fp2);
            push_outer(&mut pts, -hw, hh, -hw + r_out, hh - r_out, fp2, pi);
            push_outer(&mut pts, -hw, hh - fl_t, -hw + r_out, hh - fl_t + r_out, pi, 1.5 * pi);
            // Top-left concave root fillet
            push_arc(&mut pts, -wt2 - r_root, hh - fl_t - r_root, r_root, fp2, 0.0, r_segs);
            // Bottom-left concave root fillet
            push_arc(&mut pts, -wt2 - r_root, -hh + fl_t + r_root, r_root, 0.0, -fp2, r_segs);
            // Bottom flange inner-left tip
            push_outer(&mut pts, -hw, -hh + fl_t, -hw + r_out, -hh + fl_t - r_out, fp2, pi);
            pts
        }
        "hat_channel" => {
            let t = web_t;
            if 4.0 * t >= w * 0.85 {
                return Err(format!("structural_section(hat_channel): 4 * web_t ({:.2}) must be < 0.85 * width ({:.2})", 4.0 * t, w * 0.85));
            }
            if 2.0 * t >= h * 0.78 {
                return Err(format!("structural_section(hat_channel): 2 * web_t ({:.2}) must be < 0.78 * height ({:.2})", 2.0 * t, h * 0.78));
            }
            let tab_w = (w * 0.24).max(t * 1.4).min(hw - t * 1.2);
            let crown_hw = hw - tab_w;
            vec![
                [-hw, -hh],
                [-crown_hw + t, -hh],
                [-crown_hw + t, hh - t],
                [crown_hw - t, hh - t],
                [crown_hw - t, -hh],
                [hw, -hh],
                [hw, -hh + t],
                [crown_hw, -hh + t],
                [crown_hw, hh],
                [-crown_hw, hh],
                [-crown_hw, -hh + t],
                [-hw, -hh + t],
            ]
        }
        "box_chamfer" => {
            let c = lip_or_ch.clamp(1.0, 0.35 * w.min(h));
            vec![
                [-hw + c, -hh],
                [hw - c, -hh],
                [hw, -hh + c],
                [hw, hh - c],
                [hw - c, hh],
                [-hw + c, hh],
                [-hw, hh - c],
                [-hw, -hh + c],
            ]
        }
        other => {
            return Err(format!(
                "structural_section: unknown kind '{other}' (expected c_channel, lipped_channel, i_girder, hat_channel, or box_chamfer)"
            ));
        }
    };

    let mut out = if kind != "box_chamfer" && kind != "i_girder" && fillet_steps >= 1 {
        let r_fillet = (0.28 * web_t.min(fl_t)).clamp(0.5, 4.0);
        if r_fillet >= 0.5 {
            fillet_poly(&raw, r_fillet, fillet_steps.clamp(1, 6)).unwrap_or(raw)
        } else {
            raw
        }
    } else {
        raw
    };
    if area2(&out) < 0.0 {
        out.reverse();
    }
    if self_intersects(&out) {
        return Err(format!("structural_section({kind}): generated profile self-intersects for dims {dims:?}"));
    }
    Ok(out)
}

/// Validate circular web lightening holes along a straight structural rail bay `[-span_len/2 .. +span_len/2]`.
/// Enforces AISC/SAE sizing (`d <= 0.62 * clear_web_h`), pairwise ligament pitch (`>= 1.5 * max(d_i, d_j)`),
/// and clear margin `end_clear` from bay ends, bend tangents, or gusset bolt zones.
pub fn validate_web_holes(
    span_len: f64,
    clear_web_h: f64,
    holes_y_d: &[[f64; 2]],
    end_clear: f64,
) -> Result<(), String> {
    if !span_len.is_finite() || !clear_web_h.is_finite() || !end_clear.is_finite() {
        return Err("validate_web_holes: span_len, clear_web_h, and end_clear must be finite".into());
    }
    if span_len <= 0.0 || clear_web_h <= 0.0 || end_clear < 0.0 {
        return Err(format!(
            "validate_web_holes: require span_len > 0 ({span_len}), clear_web_h > 0 ({clear_web_h}), end_clear >= 0 ({end_clear})"
        ));
    }
    if holes_y_d.is_empty() {
        return Ok(());
    }
    let max_d = 0.62 * clear_web_h;
    let half_span = 0.5 * span_len;
    for (i, &[y, d]) in holes_y_d.iter().enumerate() {
        if !y.is_finite() || !d.is_finite() {
            return Err(format!("validate_web_holes: hole {i} has non-finite [y, d] = [{y}, {d}]"));
        }
        if d < 4.0 {
            return Err(format!("validate_web_holes: hole {i} diameter {d:.1} mm must be >= 4.0 mm"));
        }
        if d > max_d + 1e-6 {
            return Err(format!(
                "validate_web_holes: hole {i} diameter {d:.1} mm exceeds 0.62 * clear_web_h ({max_d:.1} mm)"
            ));
        }
        let reach = y.abs() + 0.5 * d + end_clear;
        if reach > half_span + 1e-6 {
            return Err(format!(
                "validate_web_holes: hole {i} at y={y:.1} (d={d:.1} mm) encroaches into end_clear ({end_clear:.1} mm) of bay span {span_len:.1} mm (reach {reach:.1} > {half_span:.1})"
            ));
        }
    }
    for i in 0..holes_y_d.len() {
        for j in (i + 1)..holes_y_d.len() {
            let [yi, di] = holes_y_d[i];
            let [yj, dj] = holes_y_d[j];
            let pitch = (yi - yj).abs();
            let min_pitch = 1.5 * di.max(dj);
            if pitch < min_pitch - 1e-6 {
                return Err(format!(
                    "validate_web_holes: holes {i} and {j} pitch {pitch:.1} mm < minimum 1.5 * max_d ({min_pitch:.1} mm)"
                ));
            }
        }
    }
    Ok(())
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

    #[test]
    fn validate_pipe_bend_and_fillet_path_3d_red_and_green() {
        // Green: 90 deg bend with valid radius and plenty of tangent length
        let wp = [[0.0, 0.0, 0.0], [0.0, 0.0, 400.0], [0.0, 300.0, 400.0]];
        assert!(validate_pipe_bend(&wp, &[120.0], 60.0, 1.5).is_ok());
        // Green: sharp miter allowed when min_clr_ratio == 0.0
        assert!(validate_pipe_bend(&wp, &[0.0], 60.0, 0.0).is_ok());
        // Green: 2-waypoint straight line with empty radii
        assert!(validate_pipe_bend(&[[0.0, 0.0, 0.0], [0.0, 0.0, 200.0]], &[], 60.0, 1.5).is_ok());

        // Red: bend radius below minimum ratio (60 < 1.5 * 60 = 90)
        let err_r = validate_pipe_bend(&wp, &[60.0], 60.0, 1.5).unwrap_err();
        assert!(err_r.contains("60.00") && err_r.contains("90.00") && err_r.contains("corner 1"), "bad r err: {err_r}");

        // Red: overlapping tangents on short middle segment
        let wp_short = [[0.0, 0.0, 0.0], [0.0, 0.0, 200.0], [0.0, 150.0, 200.0], [0.0, 150.0, 400.0]];
        let err_t = validate_pipe_bend(&wp_short, &[100.0, 100.0], 40.0, 1.5).unwrap_err();
        assert!(err_t.contains("segment 1") && err_t.contains("200.00") && err_t.contains("150.00"), "bad t err: {err_t}");
        assert!(fillet_path_3d(&wp_short, &[100.0, 100.0], 1.0).is_err());

        // Green: fillet_path_3d emits exact tangent circular arc of radius 120 mm
        let arc = fillet_path_3d(&wp, &[120.0], 1.0).unwrap();
        assert!(arc.len() >= 6, "expected filleted arc vertices, got {}", arc.len());
        let center = [0.0, 120.0, 280.0];
        for p in &arc[1..arc.len() - 1] {
            let d = len(sub(*p, center));
            assert!((d - 120.0).abs() < 1e-4, "arc point {p:?} off radius 120 by {}", (d - 120.0).abs());
        }
        // Straight endpoints preserved
        assert!(len(sub(arc[0], wp[0])) < 1e-6 && len(sub(*arc.last().unwrap(), wp[2])) < 1e-6);
    }

    #[test]
    fn tapered_sweep_gooseneck_through_vertical_is_closed_and_twist_free() {
        // 180 deg vertical gooseneck: starts along +Z, passes through +Y (and test another passing through [0,0,1]!)
        let wp = [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 250.0],
            [0.0, 320.0, 250.0],
            [0.0, 320.0, 0.0],
        ];
        let path = fillet_path_3d(&wp, &[140.0, 140.0], 1.0).unwrap();
        let rect_s = [[-22.0, -34.0], [22.0, -34.0], [22.0, 34.0], [-22.0, 34.0]];
        let rect_e = [[-15.0, -22.0], [15.0, -22.0], [15.0, 22.0], [-15.0, 22.0]];
        let goose = tapered_sweep("goose", FITTING, &rect_s, &rect_e, &path, [0.0, 1.0, 0.0]).unwrap();
        assert!(goose.faults().is_empty(), "gooseneck faults: {:?}", goose.faults());
        assert!(goose.volume() > 0.0);

        // Also test a path starting vertical along +Z and arcing straight back along -Z (crosses tangent=[0,0,1])
        let wp_v = [
            [0.0, 0.0, 0.0],
            [0.0, 200.0, 0.0],
            [0.0, 200.0, 280.0],
            [0.0, -100.0, 280.0],
        ];
        let path_v = fillet_path_3d(&wp_v, &[120.0, 120.0], 1.0).unwrap();
        let goose_v = tapered_sweep("goose_v", FITTING, &rect_s, &rect_e, &path_v, [0.0, 0.0, 1.0]).unwrap();
        assert!(goose_v.faults().is_empty(), "vertical gooseneck faults: {:?}", goose_v.faults());
        assert!(goose_v.volume() > 0.0);
        // Check zero twist: vertices at end cap should have |x| == 15.0 (never rotated into |x| == 22..34!)
        let end_xs: Vec<f64> = goose_v.v.iter().rev().take(4).map(|v| v[0].abs()).collect();
        assert!(end_xs.iter().all(|&x| (x - 15.0).abs() < 0.05), "unexpected end-cap twist: {end_xs:?}");

        // Red: mismatched section lengths & zero up_hint
        assert!(tapered_sweep("bad", FITTING, &rect_s, &rect_e[..3], &path, [0.0, 1.0, 0.0]).is_err());
        assert!(tapered_sweep("bad", FITTING, &rect_s, &rect_e, &path, [0.0, 0.0, 0.0]).is_err());
    }

    #[test]
    fn p4_manufacturing_and_optical_kernels_are_closed_manifolds() {
        // 1. loft_spline: smooth curved dome housing from 4 sparse stations
        let oval = |rx: f64, ry: f64| -> Vec<P2> {
            (0..12).map(|k| {
                let a = std::f64::consts::TAU * k as f64 / 12.0;
                [rx * a.cos(), ry * a.sin()]
            }).collect()
        };
        let stations = vec![
            (Frame::at([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), oval(50.0, 34.0)),
            (Frame::at([0.0, 12.0, 60.0], [0.0, 0.15, 1.0]), oval(62.0, 44.0)),
            (Frame::at([0.0, 40.0, 130.0], [0.0, 0.35, 1.0]), oval(48.0, 36.0)),
            (Frame::at([0.0, 80.0, 180.0], [0.0, 0.55, 1.0]), oval(24.0, 18.0)),
        ];
        let ls = loft_spline("cobra_body", FITTING, &stations, 4, true, 1.5).unwrap();
        assert!(ls.faults().is_empty(), "loft_spline faults: {:?}", ls.faults());
        assert!(ls.volume() > 0.0);
        assert!(loft_spline("bad", FITTING, &stations[..1], 4, true, 0.0).is_err());

        // 2. lathe_fluted: hollow fluted prismatic jar + solid ribbed cylinder + sine wave
        let jar_prof = vec![[38.0, 0.0], [44.0, 0.0], [48.0, 100.0], [42.0, 100.0]];
        for mode in ["flute", "rib", "sine"] {
            let lf = lathe_fluted(&format!("jar_{mode}"), FITTING, &jar_prof, 72, 12, 2.4, mode, [10.0, 90.0], 8.0).unwrap();
            assert!(lf.faults().is_empty(), "lathe_fluted({mode}) faults: {:?}", lf.faults());
            assert!(lf.volume() > 0.0);
            if mode == "flute" {
                let mut rmin = f64::MAX;
                let mut rmax = f64::MIN;
                for v in &lf.v {
                    let r = v[0].hypot(v[1]);
                    if (v[2] - 50.0).abs() < 6.0 && r > 41.0 {
                        rmin = rmin.min(r);
                        rmax = rmax.max(r);
                    }
                }
                assert!(rmax - rmin >= 1.8, "lathe_fluted(flute) sparse profile lacked flutes: rmin={rmin:.2} rmax={rmax:.2}");
            }
        }
        assert!(lathe_fluted("bad_mode", FITTING, &jar_prof, 48, 8, 2.0, "zigzag", [0.0, 100.0], 4.0).is_err());

        // 3. punched_shell: ventilated lantern chimney with upright arched through-slots
        let ps = punched_shell("chimney", FITTING, 52.0, 46.0, 3.0, 90.0, 48, 8, 12.0, 28.0, 45.0, true).unwrap();
        assert!(ps.faults().is_empty(), "punched_shell faults: {:?}", ps.faults());
        assert!(ps.volume() > 0.0);
        // Slot center and upper arch center are open; upper corner outside arch radius is solid; bottom corner is open!
        assert!(ps.shoot([0.0, 0.0, 45.0], [0.0, 1.0, 0.0]).is_none(), "punched_shell slot at +Y is blocked!");
        assert!(ps.shoot([0.0, 0.0, 45.0 + 11.0], [0.0, 1.0, 0.0]).is_none(), "punched_shell upper arch center is blocked!");
        assert!(ps.shoot([5.4, 0.0, 45.0 + 13.2], [0.0, 1.0, 0.0]).is_some(), "punched_shell arch must be on TOP (+Z), corner should be solid!");
        assert!(ps.shoot([5.4, 0.0, 45.0 - 13.2], [0.0, 1.0, 0.0]).is_none(), "punched_shell bottom corner should be square/open!");
        assert!(punched_shell("bad_slot", FITTING, 50.0, 50.0, 3.0, 40.0, 36, 12, 40.0, 20.0, 20.0, false).is_err());

        // 4. fin_bank: drafted root-filleted cooling fins
        let fins = fin_bank("heatsink", FITTING, 6, 18.0, 140.0, 28.0, 6.0, 2.8, 2.4, 1.0, 18.0).unwrap();
        assert_eq!(fins.len(), 6);
        for f in &fins {
            assert!(f.faults().is_empty(), "fin_bank {} faults: {:?}", f.name, f.faults());
            assert!(f.volume() > 0.0);
        }
        assert!(fin_bank("bad_fin", FITTING, 4, 16.0, 100.0, 20.0, 3.0, 5.0, 1.0, 0.5, 8.0).is_err());

        // 5. mitered_frame: all 4 structural profile kinds around a closed glazing loop
        let sq = vec![[0.0, 0.0, 0.0], [180.0, 0.0, 0.0], [180.0, 0.0, 220.0], [0.0, 0.0, 220.0]];
        for kind in ["l_angle", "u_channel", "t_mullion", "rebate"] {
            let mf = mitered_frame(&format!("fr_{kind}"), FITTING, kind, [18.0, 16.0, 3.0, 6.0], &sq, true).unwrap();
            assert!(mf.faults().is_empty(), "mitered_frame({kind}) faults: {:?}", mf.faults());
            assert!(mf.volume() > 0.0);
        }
        assert!(mitered_frame("bad_fr", FITTING, "octo", [18.0, 16.0, 3.0, 6.0], &sq, true).is_err());
    }

    #[test]
    fn structural_section_and_validate_web_holes_red_and_green() {
        // Green: all 5 structural sections sweep cleanly along +Y with up_hint=+Z
        let path = vec![[0.0, 0.0, 0.0], [0.0, 600.0, 0.0]];
        let cases = [
            ("c_channel", [140.0, 65.0, 6.0, 8.0, 0.0]),
            ("lipped_channel", [140.0, 65.0, 6.0, 8.0, 20.0]),
            ("i_girder", [160.0, 90.0, 8.0, 10.0, 0.0]),
            ("hat_channel", [100.0, 120.0, 6.0, 6.0, 0.0]),
            ("box_chamfer", [130.0, 70.0, 6.0, 6.0, 9.0]),
        ];
        for (kind, dims) in cases {
            let sec = structural_section(kind, dims, 2)
                .unwrap_or_else(|e| panic!("structural_section({kind}) failed: {e}"));
            assert!(area2(&sec) > 0.0, "{kind} must be CCW");
            assert!(!self_intersects(&sec), "{kind} self-intersects");
            let swept = tapered_sweep(kind, FITTING, &sec, &sec, &path, [0.0, 0.0, 1.0])
                .unwrap_or_else(|e| panic!("tapered_sweep({kind}) failed: {e}"));
            assert!(swept.faults().is_empty(), "{kind} faults: {:?}", swept.faults());
            assert!(swept.volume() > 0.0);
        }

        // Verify lipped_channel orientation: solid flat web at world +X (x = +32.5), open mouth facing -X
        let lip = structural_section("lipped_channel", [140.0, 65.0, 6.0, 8.0, 20.0], 1).unwrap();
        let right_rail = tapered_sweep("rr", FITTING, &lip, &lip, &path, [0.0, 0.0, 1.0]).unwrap();
        assert!(right_rail.shoot([80.0, 300.0, 0.0], [-1.0, 0.0, 0.0]).is_some(), "right rail outer +X web must be solid");
        // Ray from inboard -X right into the open mouth stops only at the far inner web face (~x=+26.5)
        let hit_from_inboard = right_rail.shoot([-80.0, 300.0, 0.0], [1.0, 0.0, 0.0]).expect("hits inner face of outer web");
        let hit_x = -80.0 + hit_from_inboard.0;
        assert!(hit_x > 20.0, "expected open mouth reaching inner web at x~26.5, got hit_x={hit_x:.2}");

        // Red: bad structural_section inputs
        assert!(structural_section("unknown", [140.0, 65.0, 6.0, 8.0, 0.0], 2).is_err());
        assert!(structural_section("c_channel", [140.0, 65.0, 50.0, 8.0, 0.0], 2).is_err());
        assert!(structural_section("lipped_channel", [140.0, 65.0, 6.0, 8.0, 62.0], 2).is_err());
        assert!(structural_section("lipped_channel", [140.0, 65.0, 6.0, 8.0, 4.0], 2).is_err());

        // Green: 4 evenly spaced holes inside 700 mm bay, 120 mm clear web
        let good = [[-210.0, 64.0], [-70.0, 64.0], [70.0, 64.0], [210.0, 64.0]];
        assert!(validate_web_holes(700.0, 120.0, &good, 60.0).is_ok());

        // Red: oversized hole diameter (> 0.62 * 120 = 74.4)
        let err_d = validate_web_holes(700.0, 120.0, &[[0.0, 80.0]], 60.0).unwrap_err();
        assert!(err_d.contains("exceeds 0.62"), "unexpected err: {err_d}");

        // Red: tight pitch (< 1.5 * 64 = 96)
        let err_p = validate_web_holes(700.0, 120.0, &[[-40.0, 64.0], [40.0, 64.0]], 60.0).unwrap_err();
        assert!(err_p.contains("pitch"), "unexpected err: {err_p}");

        // Red: end clearance encroachment
        let err_e = validate_web_holes(700.0, 120.0, &[[290.0, 64.0]], 60.0).unwrap_err();
        assert!(err_e.contains("end_clear"), "unexpected err: {err_e}");
    }
}
