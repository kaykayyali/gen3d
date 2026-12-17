//! Booleans on closed solids (Manifold, ported to Rust): cut holes and recesses into a part, or join parts into one.
//! The result is closed by construction; it is checked again with `faults` like every other part.
use crate::*;
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{Error, MeshGL64};

fn to_m(p: &Part) -> Result<Manifold, String> {
    let mut g = MeshGL64::default();
    g.num_prop = 3;
    g.vert_properties = p.v.iter().flat_map(|v| v.to_vec()).collect();
    g.tri_verts = p.t.iter().flat_map(|t| t.iter().map(|&i| i as u64)).collect();
    let m = Manifold::from_mesh_gl64(&g);
    if m.status() != Error::NoError { return Err(format!("{}: cannot be used in a boolean ({:?})", p.name, m.status())); }
    Ok(m)
}
fn back(m: &Manifold, like: &Part) -> Result<Part, String> {
    if m.status() != Error::NoError { return Err(format!("{}: the boolean failed ({:?})", like.name, m.status())); }
    let g = m.get_mesh_gl64(0);
    let n = g.num_prop as usize;
    let v: Vec<V3> = g.vert_properties.chunks(n).map(|c| [c[0], c[1], c[2]]).collect();
    let t: Vec<[u32; 3]> = g.tri_verts.chunks(3).map(|c| [c[0] as u32, c[1] as u32, c[2] as u32]).collect();
    if t.is_empty() { return Err(format!("{}: nothing is left after the cut", like.name)); }
    let p = Part::from_tris(&like.name, like.material, v, t);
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
