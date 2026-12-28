//! Booleans on closed solids (Manifold, ported to Rust): cut holes and recesses into a part, or join parts into one.
//! The result is closed by construction; it is checked again with `faults` like every other part.
use crate::*;
use std::collections::HashMap;
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{Error, MeshGL64};

// The UVs go through the boolean as vertex properties, so that a cut part keeps the texture layout it was made with
// (no seam where a projection would change axis) and a cut wall takes its cutter's layout.
fn to_m(p: &Part) -> Result<Manifold, String> {
    let mut g = MeshGL64::default();
    g.num_prop = 5;
    let mut split: HashMap<(u32, [u64; 2]), u64> = HashMap::new();
    let mut first: Vec<Option<u64>> = vec![None; p.v.len()];
    for (t, uv) in p.t.iter().zip(&p.uv) {
        for k in 0..3 {
            let (i, u) = (t[k], uv[k]);
            let next = (g.vert_properties.len() / 5) as u64;
            let id = *split.entry((i, u.map(f64::to_bits))).or_insert_with(|| {
                let v = p.v[i as usize];
                g.vert_properties.extend([v[0], v[1], v[2], u[0], u[1]]);
                match first[i as usize] { Some(f) => { g.merge_from_vert.push(next); g.merge_to_vert.push(f); } None => first[i as usize] = Some(next) }
                next
            });
            g.tri_verts.push(id);
        }
    }
    let m = Manifold::from_mesh_gl64(&g);
    if m.status() != Error::NoError { return Err(format!("{}: cannot be used in a boolean ({:?})", p.name, m.status())); }
    Ok(m)
}
fn back(m: &Manifold, like: &Part) -> Result<Part, String> {
    // crumbs and needles are closed up here, a hundredth of a millimetre first. Where three round surfaces cross near one
    // curve (a weld bead round a tube joint) that can leave a needle or an open edge: then a coarser distance, still well
    // under any detail the engine draws, is tried. Manifold's own collapse comes last: it moves an edge's end along the
    // surface and keeps the old UV, which sheared the texture on every tube of a joined frame
    let mut first = None;
    for own in [true, false] {
        for tol in [0.01, 0.03, 0.1] {
            match back_as(m, like, Some(tol), own) { Ok(p) => return Ok(p), Err(e) => { first.get_or_insert(e); } }
        }
    }
    back_as(m, like, None, true).map_err(|_| first.unwrap())
}
fn back_as(m: &Manifold, like: &Part, collapse: Option<f64>, own: bool) -> Result<Part, String> {
    if m.status() != Error::NoError { return Err(format!("{}: the boolean failed ({:?})", like.name, m.status())); }
    // where two round surfaces cross, the boolean leaves sliver triangles with no area: no UV packer can give those
    // texels, so they are collapsed (by a hundredth of a millimetre, well below any detail the engine draws)
    let g = m.get_mesh_gl64(0);
    let n = g.num_prop as usize;
    let sliver = !own && collapse.is_some() && n >= 5 && g.tri_verts.chunks(3).any(|c| {
        let p = |k: usize| { let o = c[k] as usize * n; [g.vert_properties[o], g.vert_properties[o + 1], g.vert_properties[o + 2]] };
        // a needle: its height over its longest side is under a hundredth of a millimetre
        let (a, b, c) = (p(0), p(1), p(2));
        let long = len(sub(b, a)).max(len(sub(c, a))).max(len(sub(c, b)));
        len(cross(sub(b, a), sub(c, a))) < 0.01 * long
    });
    let g = if sliver { m.simplify(collapse.unwrap()).get_mesh_gl64(0) } else { g };
    let n = g.num_prop as usize;
    if n < 5 { return Err(format!("{}: the boolean lost the texture layout", like.name)); }
    // one vertex per place, however many layouts meet there: the shading stays smooth across a UV seam. Places under a
    // thousandth of a millimetre apart are one place: a boolean leaves such pairs, and the triangle between them has no UV area
    let mut cells: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    let mut v: Vec<V3> = vec![];
    let at: Vec<u32> = g.vert_properties.chunks(n).map(|c| {
        let q = [c[0], c[1], c[2]];
        let k = q.map(|x| (x * 1000.0).floor() as i64);
        for d in 0..27i64 {
            let nk = [k[0] + d % 3 - 1, k[1] + d / 3 % 3 - 1, k[2] + d / 9 - 1];
            if let Some(ids) = cells.get(&nk) { if let Some(&i) = ids.iter().find(|&&i| len(sub(v[i as usize], q)) < 1e-3) { return i; } }
        }
        v.push(q); let i = (v.len() - 1) as u32; cells.entry(k).or_default().push(i); i
    }).collect();
    let mut merged: Vec<u32> = at.clone();
    for (f, t) in g.merge_from_vert.iter().zip(&g.merge_to_vert) { merged[*f as usize] = at[*t as usize]; }
    // crumbs: a tube end butting into another tube leaves triangles a few thousandths of a millimetre across, too
    // small for a texel; an edge shorter than the collapse distance is closed up, its two ends made one place
    if let Some(tol) = collapse {
        let mut up: Vec<u32> = (0..v.len() as u32).collect();
        fn top(up: &mut Vec<u32>, i: u32) -> u32 { let mut i = i; while up[i as usize] != i { up[i as usize] = up[up[i as usize] as usize]; i = up[i as usize]; } i }
        for c in g.tri_verts.chunks(3) {
            for k in 0..3 {
                let (a, b) = (merged[c[k] as usize], merged[c[(k + 1) % 3] as usize]);
                if a != b && len(sub(v[a as usize], v[b as usize])) < tol {
                    let (ra, rb) = (top(&mut up, a), top(&mut up, b));
                    if ra != rb { up[rb as usize] = ra; }
                }
            }
        }
        for m in merged.iter_mut() { *m = top(&mut up, *m); }
    }
    let mut p = Part::new(&like.name, like.material);
    p.v = v;
    for c in g.tri_verts.chunks(3) {
        let t = [0, 1, 2].map(|k| merged[c[k] as usize]);
        // a triangle with two corners on one place has no area and no texels; its two real edges cancel, so it goes
        if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] { continue; }
        p.t.push(t);
        p.uv.push([0, 1, 2].map(|k| { let o = c[k] as usize * n; [g.vert_properties[o + 3], g.vert_properties[o + 4]] }));
    }
    if p.t.is_empty() { return Err(format!("{}: nothing is left after the cut", like.name)); }
    flip_needles(&mut p);
    lay_flat_faces(&mut p);
    meet(&mut p);
    let f = p.faults();
    if f.is_empty() { Ok(p) } else { Err(f.join("; ")) }
}
/// Closing up a crumb moves a corner by up to a tenth of a millimetre, but each triangle round it keeps the place in the
/// layout that it had: neighbours then miss each other by a hair, which an unwrapper takes for a seam (a tube came out
/// as a hundred strips). Places in the layout that belong to one corner and are that close are made one.
fn meet(p: &mut Part) {
    const HAIR: f64 = 0.2 / UV_TILE_MM;
    let turn = |u: &[[f64; 2]; 3]| (u[1][0] - u[0][0]) * (u[2][1] - u[0][1]) - (u[2][0] - u[0][0]) * (u[1][1] - u[0][1]);
    let mut at: Vec<Vec<[f64; 2]>> = vec![vec![]; p.v.len()];
    // the biggest triangles say where a corner lies
    let mut by: Vec<usize> = (0..p.t.len()).collect();
    by.sort_by(|&a, &b| turn(&p.uv[b]).abs().total_cmp(&turn(&p.uv[a]).abs()));
    for i in by {
        let old = p.uv[i];
        let new = [0, 1, 2].map(|k| at[p.t[i][k] as usize].iter().copied().find(|q| (q[0] - old[k][0]).hypot(q[1] - old[k][1]) < HAIR).unwrap_or(old[k]));
        // a sliver that would fold or vanish keeps its own
        if turn(&new) * turn(&old) > 0.0 && turn(&new).abs() > 1e-13 { p.uv[i] = new; }
        for k in 0..3 { let l = &mut at[p.t[i][k] as usize]; if !l.contains(&p.uv[i][k]) { l.push(p.uv[i][k]); } }
    }
}
/// A triangle's height over its longest side, and which side that is (from corner k to k + 1).
fn needle(p: &Part, t: [u32; 3]) -> (f64, usize) {
    let q = t.map(|i| p.v[i as usize]);
    let l = [0, 1, 2].map(|k| len(sub(q[(k + 1) % 3], q[k])));
    let k = (0..3).max_by(|&a, &b| l[a].total_cmp(&l[b])).unwrap();
    (len(cross(sub(q[1], q[0]), sub(q[2], q[0]))) / l[k].max(1e-12), k)
}
/// A needle whose third corner lies on its own longest side has no area, and no short side to close up. The side is
/// turned over with the triangle behind it: the corner then splits that triangle in two, and the needle is gone. The
/// surface moves by the needle's height at most, under a hundredth of a millimetre.
fn flip_needles(p: &mut Part) {
    const FLAT: f64 = 0.01;
    for _ in 0..8 {
        let mut edge: HashMap<(u32, u32), usize> = HashMap::new();
        for (i, t) in p.t.iter().enumerate() { for k in 0..3 { edge.insert((t[k], t[(k + 1) % 3]), i); } }
        let mut touched = vec![false; p.t.len()];
        let mut any = false;
        for i in 0..p.t.len() {
            let (h, k) = needle(p, p.t[i]);
            if touched[i] || h >= FLAT { continue; }
            let (a, b, c) = (p.t[i][k], p.t[i][(k + 1) % 3], p.t[i][(k + 2) % 3]);
            let Some(&j) = edge.get(&(b, a)) else { continue };
            if touched[j] || j == i { continue; }
            let m = (0..3).find(|&m| p.t[j][m] == b).unwrap();
            let d = p.t[j][(m + 2) % 3];
            // c and d already joined: the turned side would be there twice
            if d == c || edge.contains_key(&(c, d)) || edge.contains_key(&(d, c)) { continue; }
            let (new1, new2) = ([a, d, c], [d, b, c]);
            if needle(p, new1).0.min(needle(p, new2).0) <= h.min(needle(p, p.t[j]).0) { continue; }
            // the corner's place in the other triangle's layout
            let (va, vb, vc) = (p.v[a as usize], p.v[b as usize], p.v[c as usize]);
            let s = (dot(sub(vc, va), sub(vb, va)) / dot(sub(vb, va), sub(vb, va))).clamp(0.0, 1.0);
            let (ub, ua, ud) = (p.uv[j][m], p.uv[j][(m + 1) % 3], p.uv[j][(m + 2) % 3]);
            let uc = [ua[0] + s * (ub[0] - ua[0]), ua[1] + s * (ub[1] - ua[1])];
            (p.t[i], p.uv[i]) = (new1, [ua, ud, uc]);
            (p.t[j], p.uv[j]) = (new2, [ud, ub, uc]);
            touched[i] = true; touched[j] = true; any = true;
            // the edge map is stale round these two until the next pass
            for t in [new1, new2] { for k in 0..3 { edge.insert((t[k], t[(k + 1) % 3]), usize::MAX); } }
            for x in [a, b, c, d] { for (q, t) in p.t.iter().enumerate() { if t.contains(&x) { touched[q] = true; } } }
        }
        if !any { break; }
    }
}
/// A boolean draws a flat face again with fewer triangles and drops the points inside it. An end that was laid out in rings
/// then has only its rim left, all at one V: no texels, or a smear. Such a face gets a plain flat layout at true size.
fn lay_flat_faces(p: &mut Part) {
    let n = p.t.len();
    let normal: Vec<Option<V3>> = p.t.iter().map(|&t| (needle(p, t).0 > 1e-3).then(|| { let [a, b, c] = t.map(|i| p.v[i as usize]); unit(cross(sub(b, a), sub(c, a))) })).collect();
    let flat = p.flat_faces();
    // the least a millimetre of the face gets, in any direction, as a share of the true size
    let least = |i: usize| {
        let [a, b, c] = p.t[i].map(|i| p.v[i as usize]);
        let u = p.uv[i].map(|u| [u[0] * UV_TILE_MM, u[1] * UV_TILE_MM]);
        let (e, f) = (sub(b, a), sub(c, a));
        let x = unit(e); let (l, fx) = (len(e), dot(f, x)); let fy = len(sub(f, mul(x, fx)));
        let col = |k: usize| { let (p, q) = (u[1][k] - u[0][k], u[2][k] - u[0][k]); (p / l, (q - fx * p / l) / fy) };
        let ((a, b), (c, d)) = (col(0), col(1));
        let (s, det) = (a * a + b * b + c * c + d * d, (a * d - b * c).abs());
        let big = ((s + (s * s - 4.0 * det * det).max(0.0).sqrt()) / 2.0).sqrt();
        if big > 0.0 { det / big } else { 0.0 }
    };
    let bad: std::collections::HashSet<usize> = (0..n).filter(|&i| normal[i].is_some() && least(i) < 0.1).map(|i| flat[i]).collect();
    let area = |i: usize| { let [a, b, c] = p.t[i].map(|k| p.v[k as usize]); len(cross(sub(b, a), sub(c, a))) };
    // where triangle j's layout puts the corners of triangle i
    let carry = |j: usize, i: usize| {
        let [a, b, c] = p.t[j].map(|k| p.v[k as usize]);
        let (e, f, w) = (sub(b, a), sub(c, a), p.uv[j]);
        let z = cross(e, f); let d = dot(z, z);
        p.t[i].map(|k| {
            let q = sub(p.v[k as usize], a);
            let (s, t) = (dot(cross(q, f), z) / d, dot(cross(e, q), z) / d);
            [0, 1].map(|m| w[0][m] + s * (w[1][m] - w[0][m]) + t * (w[2][m] - w[0][m]))
        })
    };
    // a face that is still laid out as one piece keeps it, and its few bad triangles carry that layout on. One facet of a
    // tube laid out afresh would be cut off from its neighbours, a seam down each side of it
    let mut lead: HashMap<usize, usize> = HashMap::new();   // the biggest good triangle of each bad face
    for i in 0..n {
        if !bad.contains(&flat[i]) || normal[i].is_none() || least(i) < 0.5 { continue; }
        let l = lead.entry(flat[i]).or_insert(i);
        if area(i) > area(*l) { *l = i; }
    }
    let fits = |j: usize, i: usize| carry(j, i).iter().zip(&p.uv[i]).all(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) * UV_TILE_MM < 0.1);
    let mut share: HashMap<usize, (f64, f64)> = HashMap::new();   // area of the face, and of what fits its lead
    for i in 0..n {
        let Some(&j) = lead.get(&flat[i]) else { continue };
        let s = share.entry(flat[i]).or_default();
        s.0 += area(i); if fits(j, i) { s.1 += area(i); }
    }
    let uv: Vec<(usize, [[f64; 2]; 3])> = (0..n).filter(|&i| bad.contains(&flat[i])).filter_map(|i| {
        let r = flat[i];
        match lead.get(&r) {
            Some(&j) if share[&r].1 > 0.9 * share[&r].0 => (!fits(j, i)).then(|| (i, carry(j, i))),
            _ => {
                let z = normal[r].unwrap(); let x = side(z); let y = cross(z, x);
                Some((i, p.t[i].map(|k| { let q = p.v[k as usize]; [dot(q, x) / UV_TILE_MM, dot(q, y) / UV_TILE_MM] })))
            }
        }
    }).collect();
    for (i, w) in uv { p.uv[i] = w; }
}
/// The mesh with edges closed up that stray under `tol` mm (decimation, to compare with regenerating).
pub fn decimate(p: &Part, tol: f64) -> Result<Part, String> { back(&to_m(p)?.simplify(tol), p) }
/// Every sharp convex edge (flatter than `min_deg` is left) rounded over radius `r`: a cutter is swept along each closed
/// loop of them, its section the sliver between the edge and the arc tangent to both faces. Works on what a boolean left,
/// where there is no bevel. Loops only: an edge that ends at a corner of three is left sharp and counted.
pub fn soften(p: &Part, r: f64, min_deg: f64) -> Result<(Part, usize, usize), String> {
    let steps = quality::steps(3, r, std::f64::consts::FRAC_PI_2).clamp(1, 8);
    let normal: Vec<V3> = p.t.iter().map(|t| { let [a, b, c] = t.map(|i| p.v[i as usize]); unit(cross(sub(b, a), sub(c, a))) }).collect();
    let mut edge: HashMap<(u32, u32), usize> = HashMap::new();
    for (i, t) in p.t.iter().enumerate() { for k in 0..3 { edge.insert((t[k], t[(k + 1) % 3]), i); } }
    // sharp convex edges, directed as in the triangle on their left
    let mut next: HashMap<u32, Vec<(u32, V3, V3)>> = HashMap::new();
    let mut deg: HashMap<u32, usize> = HashMap::new();
    let mut keys: Vec<(u32, u32)> = edge.keys().copied().filter(|&(a, b)| a < b).collect();
    keys.sort_unstable();
    for (a, b) in keys {
        let (Some(&i), Some(&j)) = (edge.get(&(a, b)), edge.get(&(b, a))) else { continue };
        let (n, m) = (normal[i], normal[j]);
        if dot(n, m) > min_deg.to_radians().cos() || dot(cross(n, m), sub(p.v[b as usize], p.v[a as usize])) <= 0.0 { continue; }
        next.entry(a).or_default().push((b, n, m));
        next.entry(b).or_default().push((a, m, n));
        *deg.entry(a).or_default() += 1; *deg.entry(b).or_default() += 1;
    }
    let mut used: std::collections::HashSet<(u32, u32)> = Default::default();
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    let (mut tools, mut loops, mut left) = (vec![], 0, 0);
    for s in starts {
        if deg[&s] != 2 { continue; }
        let mut path: Vec<(u32, V3, V3)> = vec![];
        let mut at = s;
        loop {
            let Some(&(to, n, m)) = next[&at].iter().find(|e| !used.contains(&(at.min(e.0), at.max(e.0)))) else { break };
            used.insert((at.min(to), at.max(to)));
            path.push((at, n, m));
            at = to;
            if at == s || deg[&at] != 2 { break; }
        }
        if at != s || path.len() < 3 { left += path.len(); continue; }
        // points closer than a tenth of the radius make a section cross itself
        let mut q: Vec<(V3, V3, V3)> = vec![];
        for &(i, n, m) in &path { let v = p.v[i as usize]; if q.last().is_none_or(|l| len(sub(l.0, v)) > 0.1 * r) { q.push((v, n, m)); } }
        if q.len() > 1 && len(sub(q[0].0, q[q.len() - 1].0)) <= 0.1 * r { q.pop(); }
        if q.len() < 3 { left += path.len(); continue; }
        tools.push(fillet_tool(&q, r, steps));
        loops += 1;
    }
    left += edge.keys().filter(|&&(a, b)| a < b && deg.get(&a).is_some_and(|&d| d != 2) && deg.get(&b).is_some_and(|&d| d != 2)).filter(|&&(a, b)| next.get(&a).is_some_and(|n| n.iter().any(|e| e.0 == b)) && !used.contains(&(a, b))).count();
    if tools.is_empty() { return Ok((p.clone(), 0, left)); }
    let mut m = to_m(p)?;
    for t in &tools { m = m.difference(&to_m(t)?); }
    Ok((back(&m, p)?, loops, left))
}
/// A closed loop of (point, normal on one side, normal on the other) to the ring that shaves that edge to radius r.
fn fillet_tool(q: &[(V3, V3, V3)], r: f64, steps: usize) -> Part {
    let n = q.len();
    let mut p = Part::new("fillet", FITTING);
    let mut along = vec![0.0; n + 1];
    for i in 0..n { along[i + 1] = along[i] + len(sub(q[(i + 1) % n].0, q[i].0)); }
    let ns = steps + 2;                               // the arc's points and one outside the edge
    for i in 0..n {
        let (v, prev, next) = (q[i].0, q[(i + n - 1) % n].0, q[(i + 1) % n].0);
        let t = unit(add(unit(sub(v, prev)), unit(sub(next, v))));
        // the two face normals at this point, from the edges either side, square to the path
        let square = |x: V3| unit(sub(x, mul(t, dot(x, t))));
        let a = square(add(q[i].1, q[(i + n - 1) % n].1));
        let b = square(add(q[i].2, q[(i + n - 1) % n].2));
        let c = dot(a, b).clamp(-0.9, 0.999);
        // the ball of radius r touching both faces from inside, its middle r from each
        let o = sub(v, mul(add(a, b), r / (1.0 + c)));
        let angle = c.acos();
        for k in 0..=steps {
            let s = k as f64 / steps as f64;
            let d = mul(add(mul(a, ((1.0 - s) * angle).sin()), mul(b, (s * angle).sin())), 1.0 / angle.sin());
            // a hair outside at the two tangent points, so the cutter crosses each face and does not lie in it
            let out = if k == 0 || k == steps { 0.004 } else { 0.0 };
            p.v.push(add(o, mul(d, r + out)));
        }
        p.v.push(add(v, mul(add(a, b), 0.75 * r / (1.0 + c))));
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let mut around = 0.0;
        for k in 0..ns {
            let k1 = (k + 1) % ns;
            let step = len(sub(p.v[i * ns + k1], p.v[i * ns + k]));
            let quad = [i * ns + k, i * ns + k1, j * ns + k1, j * ns + k].map(|x| x as u32);
            p.quad(quad, [[around, along[i]], [around + step, along[i]], [around + step, along[i + 1]], [around, along[i + 1]]]);
            around += step;
        }
    }
    p.outward()
}
/// `part` minus every cutter.
pub fn cut(part: &Part, cutters: &[Part]) -> Result<Part, String> {
    let mut m = to_m(part)?;
    for c in cutters { m = m.difference(&to_m(c)?); }
    back(&m, part)
}
/// All parts as one solid, named and painted as the first.
pub fn join(parts: &[Part]) -> Result<Part, String> {
    let mut m = to_m(&parts[0])?;
    for p in &parts[1..] { m = m.union(&to_m(p)?); }
    back(&m, &parts[0])
}
/// Exact boolean intersection volume between two closed solids (0.0 when disjoint).
pub fn intersection_volume(a: &Part, b: &Part) -> Result<f64, String> {
    let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
    if (0..3).any(|k| a0[k] >= b1[k] || b0[k] >= a1[k]) {
        return Ok(0.0);
    }
    Ok(to_m(a)?.intersection(&to_m(b)?).volume())
}

/// How a group of parts moves against the rest: about a line, in degrees, or along a direction, in mm. `from` and `to` count
/// from where the parts are now.
#[derive(Clone, Debug)]
pub struct Motion { pub parts: Vec<String>, pub turn: bool, pub o: V3, pub axis: V3, pub from: f64, pub to: f64 }

/// Validate that every motion references existing parts and that overlapping motions form a strict containment hierarchy (no partial crossing overlaps).
pub fn validate_motions(parts: &[Part], motions: &[Motion]) -> Result<(), String> {
    use std::collections::BTreeSet;
    let present: std::collections::HashSet<&str> = parts.iter().map(|p| p.name.as_str()).collect();
    let mut sets: Vec<BTreeSet<&str>> = Vec::with_capacity(motions.len());
    for (mi, mot) in motions.iter().enumerate() {
        if mot.parts.is_empty() {
            return Err(format!("motion {mi} has no parts"));
        }
        for pn in &mot.parts {
            if !present.contains(pn.as_str()) {
                return Err(format!("{pn} is said to move, but there is no such part"));
            }
        }
        sets.push(mot.parts.iter().map(String::as_str).collect());
    }
    for i in 0..sets.len() {
        for j in (i + 1)..sets.len() {
            if sets[i].is_disjoint(&sets[j]) { continue; }
            if !(sets[i].is_subset(&sets[j]) || sets[j].is_subset(&sets[i])) {
                return Err(format!("ambiguous motion membership: motions {i} and {j} partially overlap without strict nesting"));
            }
        }
    }
    Ok(())
}

/// Where a moving part cuts into one that stays: its name, the other's, how far along and how much, mm3. Parts may touch.
/// Looked at every 5 degrees, or in 36 steps of a slide, and at both ends.
pub fn strikes(parts: &[Part], m: &Motion) -> Result<Option<(String, String, f64, f64)>, String> {
    const SLACK: f64 = 1.0;
    if let Some(n) = m.parts.iter().find(|n| !parts.iter().any(|p| &p.name == *n)) { return Err(format!("{n} is said to move, but there is no such part")); }
    let (go, stay): (Vec<&Part>, Vec<&Part>) = parts.iter().partition(|p| m.parts.contains(&p.name));
    let fixed = stay.iter().map(|p| Ok((p.bounds(), to_m(p)?))).collect::<Result<Vec<_>, String>>()?;
    let steps = if m.turn { ((m.to - m.from).abs() / 5.0).ceil().max(1.0) as usize } else { 36 };
    for i in 0..=steps {
        let k = m.from + (m.to - m.from) * i as f64 / steps as f64;
        let x = if m.turn { Xf::about(m.o, m.axis, k) } else { Xf::shift(mul(unit(m.axis), k)) };
        for p in &go {
            let mut q = (*p).clone();
            for v in &mut q.v { *v = x.p(*v); }
            let (a, b) = q.bounds();
            let mut solid = None;
            for (s, ((c, d), f)) in stay.iter().zip(&fixed) {
                if (0..3).any(|j| a[j] >= d[j] || b[j] <= c[j]) { continue; }
                if solid.is_none() { solid = Some(to_m(&q)?); }
                let vol = solid.as_ref().unwrap().intersection(f).volume();
                if vol > SLACK { return Ok(Some((p.name.clone(), s.name.clone(), k, vol))); }
            }
        }
    }
    Ok(None)
}

pub struct MergeResult {
    pub parts: Vec<Part>,
    pub motions: Vec<Motion>,
    pub not_merged: Vec<String>,
    pub seams: Vec<V3>,
    pub regions: HashMap<String, String>,
}

/// Merge touching intersecting parts per `(motion_group_signature, material, region)` while preserving
/// separable parts and remapping motion part lists and region tags deterministically.
pub fn merge_with_identity(
    parts: Vec<Part>,
    motions: &[Motion],
    separable: &[String],
    regions: &HashMap<String, String>,
) -> Result<MergeResult, String> {
    validate_motions(&parts, motions)?;
    let n = parts.len();
    let sep_set: std::collections::HashSet<&str> = separable.iter().map(String::as_str).collect();
    let sigs: Vec<Vec<usize>> = parts.iter().map(|p| {
        motions.iter().enumerate().filter(|(_, mot)| mot.parts.iter().any(|pn| pn == &p.name)).map(|(mi, _)| mi).collect()
    }).collect();
    fn reg_of<'a>(name: &'a str, regions: &'a HashMap<String, String>) -> Option<&'a str> {
        regions.get(name).map(String::as_str).or_else(|| name.split_once('.').map(|(pfx, _)| pfx))
    }

    let boxes: Vec<(V3, V3)> = parts.iter().map(Part::bounds).collect();
    let solid: Vec<Option<Manifold>> = parts.iter().map(|p| to_m(p).ok()).collect();
    let (mut up, mut seams): (Vec<usize>, Vec<V3>) = ((0..n).collect(), vec![]);
    fn top(up: &mut [usize], mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i]; } i }
    for i in 0..n {
        if sep_set.contains(parts[i].name.as_str()) { continue; }
        for j in (i + 1)..n {
            if sep_set.contains(parts[j].name.as_str()) { continue; }
            if parts[i].material != parts[j].material || sigs[i] != sigs[j] || reg_of(&parts[i].name, regions) != reg_of(&parts[j].name, regions) || top(&mut up, i) == top(&mut up, j) { continue; }
            if (0..3).any(|k| boxes[i].0[k] >= boxes[j].1[k] || boxes[j].0[k] >= boxes[i].1[k]) { continue; }
            let (Some(a), Some(b)) = (&solid[i], &solid[j]) else { continue };
            let both = a.intersection(b);
            if both.volume() > 0.01 {
                let g = both.get_mesh_gl64(0); let p = g.num_prop as usize;
                let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
                for v in g.vert_properties.chunks(p) { for k in 0..3 { lo[k] = lo[k].min(v[k]); hi[k] = hi[k].max(v[k]); } }
                seams.push(mul(add(lo, hi), 0.5));
                let (i, j) = (top(&mut up, i), top(&mut up, j)); up[i.max(j)] = i.min(j);
            }
        }
    }
    let (mut out, mut left) = (vec![], vec![]);
    let mut remap: HashMap<String, String> = HashMap::new();
    for r in 0..n {
        let mut of: Vec<&Part> = (0..n).filter(|&i| top(&mut up, i) == r).map(|i| &parts[i]).collect();
        if of.is_empty() { continue; }
        of.sort_by(|a, b| b.volume().total_cmp(&a.volume()));
        if of.len() == 1 {
            remap.insert(of[0].name.clone(), of[0].name.clone());
            out.push(of[0].clone());
            continue;
        }
        let all: Vec<Part> = of.iter().map(|p| (*p).clone()).collect();
        match join(&all) {
            Ok(p) => {
                for src in &all { remap.insert(src.name.clone(), p.name.clone()); }
                out.push(p);
            }
            // one at a time: whatever will not go on cleanly stays a part of its own
            // (a big group is not tried one by one: every try costs the whole of what is there already)
            Err(_) if all.len() > 40 => {
                left.extend(all[1..].iter().map(|p| p.name.clone()));
                for src in &all { remap.insert(src.name.clone(), src.name.clone()); }
                out.extend(all);
            }
            Err(_) => {
                let (mut one, mut own) = (all[0].clone(), vec![]);
                remap.insert(all[0].name.clone(), one.name.clone());
                for p in &all[1..] {
                    match join(&[one.clone(), p.clone()]) {
                        Ok(q) => { one = q; remap.insert(p.name.clone(), one.name.clone()); }
                        Err(_) => { left.push(p.name.clone()); remap.insert(p.name.clone(), p.name.clone()); own.push(p.clone()); }
                    }
                }
                out.push(one); out.extend(own);
            }
        }
    }
    let mut new_motions = Vec::with_capacity(motions.len());
    for mot in motions {
        let mut m2 = mot.clone();
        let mut seen = std::collections::HashSet::new();
        let mut new_parts = Vec::new();
        for pn in &mot.parts {
            let mapped = remap.get(pn).cloned().unwrap_or_else(|| pn.clone());
            if seen.insert(mapped.clone()) { new_parts.push(mapped); }
        }
        m2.parts = new_parts;
        new_motions.push(m2);
    }
    let mut new_regions = HashMap::new();
    for (orig, reg) in regions {
        let mapped = remap.get(orig).cloned().unwrap_or_else(|| orig.clone());
        new_regions.entry(mapped).or_insert_with(|| reg.clone());
    }
    Ok(MergeResult { parts: out, motions: new_motions, not_merged: left, seams, regions: new_regions })
}

/// The parts of one rigid thing with one skin each: parts of one material that run into each other become one solid, named
/// as the biggest of them, and what was buried between them is gone (a weld bead was three quarters inside its tubes: triangles and
/// texture nobody sees). Parts that only touch stay apart. A join that would leave a fault is not made; its part is named.
/// Last come the places where parts ran into each other: no two parts meet there any more, so a review has to be told.
pub fn merge(parts: Vec<Part>) -> (Vec<Part>, Vec<String>, Vec<V3>) {
    let r = merge_with_identity(parts, &[], &[], &HashMap::new()).unwrap();
    (r.parts, r.not_merged, r.seams)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_hole_and_a_recess_take_out_what_they_should_and_stay_closed() {
        let slab = Part::loft("slab", FITTING, &[(cut_rect(200.0, 100.0, 5.0), 0.0), (cut_rect(200.0, 100.0, 5.0), 20.0)]);
        let up = Frame { o: [50.0, 0.0, 0.0], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0] };
        let hole = Part::rod("hole", FITTING, up, 5.0, -1.0, 21.0, 32);
        let pocket = Part::loft("pocket", FITTING, &[(cut_rect(60.0, 40.0, 4.0), 15.0), (cut_rect(60.0, 40.0, 4.0), 25.0)]);
        let pocket = Part { v: pocket.v.iter().map(|v| add(*v, [-50.0, 0.0, 0.0])).collect(), ..pocket };
        let r = cut(&slab, &[hole.clone(), pocket.clone()]).unwrap();
        let want = slab.volume() - Part::rod("h", FITTING, up, 5.0, 0.0, 20.0, 32).volume() - 5.0 * (60.0 * 40.0 - 2.0 * 16.0);
        assert!((r.volume() - want).abs() < 1e-6 * want, "{} {}", r.volume(), want);
        assert!(r.faults().is_empty());
        assert!(join(&[slab, hole]).unwrap().faults().is_empty());
    }
    #[test]
    fn merge_makes_one_skin_of_what_runs_into_each_other_and_leaves_the_rest() {
        let up = |x: f64| Frame { o: [x, 0.0, 0.0], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0] };
        let other = Material::new("M_other", [0.5; 3], 0.0, 0.5);
        let (a, b) = (Part::rod("post", FITTING, up(0.0), 10.0, 0.0, 100.0, 32), Part::rod("bead", FITTING, up(8.0), 6.0, 40.0, 60.0, 32));
        let (away, foot) = (Part::rod("away", FITTING, up(60.0), 5.0, 0.0, 50.0, 32), Part::rod("foot", other, up(0.0), 12.0, -5.0, 10.0, 32));
        let (m, left, seams) = merge(vec![b.clone(), a.clone(), away, foot]);
        assert!(left.is_empty());
        assert!(seams.len() == 1 && len(sub(seams[0], [6.0, 0.0, 50.0])) < 0.1, "{seams:?}");
        let mut names: Vec<&str> = m.iter().map(|p| p.name.as_str()).collect(); names.sort();
        assert_eq!(names, ["away", "foot", "post"]);
        let post = m.iter().find(|p| p.name == "post").unwrap();
        assert!(post.volume() < a.volume() + b.volume() - 100.0, "the buried part of the bead is still counted");
        assert!(post.faults().is_empty());
    }

    #[test]
    fn merge_with_identity_preserves_motion_groups_separables_and_regions() {
        let bx = |name: &str, m: Material, x0: f64, x1: f64| {
            let mut p = Part::loft(name, m, &[(cut_rect(x1 - x0, 20.0, 0.0), 0.0), (cut_rect(x1 - x0, 20.0, 0.0), 20.0)]);
            let cx = (x0 + x1) * 0.5;
            for v in &mut p.v { v[0] += cx; }
            p
        };
        // Carrier (Motion 0) contains caliper + tire + hub; Wheel spin (Motion 1) contains tire + hub; chassis is static
        let parts = vec![
            bx("chassis", FITTING, 0.0, 20.0),
            bx("caliper", FITTING, 15.0, 35.0), // touches chassis AND tire/hub, but is in Motion 0 only
            bx("tire", FITTING, 30.0, 50.0),    // in Motion 0 & 1
            bx("hub", FITTING, 45.0, 65.0),     // in Motion 0 & 1 -> merges with tire!
            bx("bag_0", FITTING, 100.0, 120.0), // separable!
            bx("bag_1", FITTING, 115.0, 135.0), // touches bag_0 with same material, must stay separate!
        ];
        let motions = vec![
            Motion { parts: vec!["caliper".into(), "tire".into(), "hub".into()], turn: true, o: [25.0, 0.0, 10.0], axis: [0.0, 0.0, 1.0], from: -28.0, to: 28.0 },
            Motion { parts: vec!["tire".into(), "hub".into()], turn: true, o: [45.0, 0.0, 10.0], axis: [1.0, 0.0, 0.0], from: 0.0, to: 360.0 },
        ];
        let sep = vec!["bag_0".to_string(), "bag_1".to_string()];
        let mr = merge_with_identity(parts, &motions, &sep, &HashMap::new()).unwrap();
        let names: Vec<&str> = mr.parts.iter().map(|p| p.name.as_str()).collect();
        // chassis, caliper, merged(tire+hub), bag_0, bag_1 = 5 parts
        assert_eq!(mr.parts.len(), 5, "got {names:?}");
        assert!(names.contains(&"chassis"));
        assert!(names.contains(&"caliper"));
        assert!(names.contains(&"bag_0") && names.contains(&"bag_1"));
        assert_eq!(mr.motions[1].parts.len(), 1);
        assert_eq!(mr.motions[0].parts.len(), 2);

        // Partial crossing overlap is rejected
        let bad_motions = vec![
            Motion { parts: vec!["chassis".into(), "caliper".into()], turn: true, o: [0.0; 3], axis: [0.0, 0.0, 1.0], from: 0.0, to: 10.0 },
            Motion { parts: vec!["caliper".into(), "tire".into()], turn: true, o: [0.0; 3], axis: [0.0, 0.0, 1.0], from: 0.0, to: 10.0 },
        ];
        assert!(validate_motions(&mr.parts, &bad_motions).is_err());
    }
}
