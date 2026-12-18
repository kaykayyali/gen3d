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
    // the collapse can fold a UV seam flat; then the mesh as the boolean left it is the better of the two. Where three
    // round surfaces cross near one curve (a weld bead round a tube joint) a hundredth of a millimetre can leave a
    // needle or an open edge: then a coarser collapse, still well under any detail the engine draws, is tried
    let mut first = None;
    for tol in [0.01, 0.03, 0.1] {
        match back_as(m, like, Some(tol)) { Ok(p) => return Ok(p), Err(e) => { first.get_or_insert(e); } }
    }
    back_as(m, like, None).map_err(|_| first.unwrap())
}
fn back_as(m: &Manifold, like: &Part, collapse: Option<f64>) -> Result<Part, String> {
    if m.status() != Error::NoError { return Err(format!("{}: the boolean failed ({:?})", like.name, m.status())); }
    // where two round surfaces cross, the boolean leaves sliver triangles with no area: no UV packer can give those
    // texels, so they are collapsed (by a hundredth of a millimetre, well below any detail the engine draws)
    let g = m.get_mesh_gl64(0);
    let n = g.num_prop as usize;
    let sliver = collapse.is_some() && n >= 5 && g.tri_verts.chunks(3).any(|c| {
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
    let f = p.faults();
    if f.is_empty() { Ok(p) } else { Err(f.join("; ")) }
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
}
