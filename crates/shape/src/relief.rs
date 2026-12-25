//! Broken lips and worn dips on a flat face of a closed part: poured concrete has no ruler lines.
//! The depth at a point comes from where the point is, the seed and the lips' numbers, never from the mesh. The mesh
//! only samples it, so a part made with a small limit and one made with a large limit lie on each other.
use crate::{add, cross, dot, len, mul, sub, unit, Part, V3};
use std::collections::{BinaryHeap, HashMap, HashSet};

/// One kind of damage. `mm`: deepest push. `size`: width of one lump. `within`: only nearer than this to an edge of the
/// face, deepest at the edge (None: the whole face). `amount`: share of the places that are damaged at all, 0 to 1.
/// `edges`: a box; only edges of the face inside it count (None: all).
#[derive(Clone, Debug)]
pub struct Lip { pub mm: f64, pub size: f64, pub within: Option<f64>, pub amount: f64, pub edges: Option<(V3, V3)> }

fn hash(seed: u64, c: [i64; 3], salt: u64) -> f64 {
    let mut z = seed.wrapping_mul(0x9E3779B97F4A7C15) ^ salt.wrapping_mul(0xD1B54A32D192ED03);
    for k in c { z = (z ^ (k as u64).wrapping_mul(0xBF58476D1CE4E5B9)).wrapping_mul(0x94D049BB133111EB); z ^= z >> 29; }
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}
/// Smooth lumps one `cell` wide, 0 to 1, the same at the same place whatever asks.
fn lumps(p: V3, cell: f64, seed: u64, salt: u64) -> f64 {
    let q = p.map(|x| x / cell);
    let i = q.map(|x| x.floor() as i64);
    let s = [0, 1, 2].map(|k| { let t = q[k] - i[k] as f64; t * t * (3.0 - 2.0 * t) });
    let mut v = 0.0;
    for c in 0..8 {
        let o = [c & 1, (c >> 1) & 1, (c >> 2) & 1];
        let w: f64 = (0..3).map(|k| if o[k] == 1 { s[k] } else { 1.0 - s[k] }).product();
        v += w * hash(seed, [i[0] + o[0] as i64, i[1] + o[1] as i64, i[2] + o[2] as i64], salt);
    }
    v
}
/// The value that the share `amount` of all places lies above: measured once on fixed points, not on the mesh.
fn level(amount: f64) -> f64 {
    let mut v: Vec<f64> = (0..2048).map(|k| lumps([k as f64 * 7.31, k as f64 * 3.17 + 0.5, k as f64 * 1.93 + 0.25], 1.0, 1, 2)).collect();
    v.sort_by(f64::total_cmp);
    v[(((1.0 - amount) * 2047.0).round() as usize).min(2047)]
}
fn to_segment(p: V3, a: V3, b: V3) -> f64 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-18)).clamp(0.0, 1.0);
    len(sub(p, add(a, mul(ab, t))))
}
fn to_triangle(p: V3, [a, b, c]: [V3; 3]) -> f64 {
    let n = unit(cross(sub(b, a), sub(c, a)));
    let q = sub(p, mul(n, dot(sub(p, a), n)));
    let inside = [(a, b), (b, c), (c, a)].iter().all(|&(u, w)| dot(cross(sub(w, u), sub(q, u)), n) >= 0.0);
    if inside { dot(sub(p, a), n).abs() } else { to_segment(p, a, b).min(to_segment(p, b, c)).min(to_segment(p, c, a)) }
}
#[derive(PartialEq)]
struct Cand { l: f64, a: u32, b: u32, mid: V3 }
impl Eq for Cand {}
impl Ord for Cand {
    // the longest first; equal lengths by where the middle is, so the order never depends on a table's order
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.l.total_cmp(&o.l).then(self.mid[0].total_cmp(&o.mid[0])).then(self.mid[1].total_cmp(&o.mid[1])).then(self.mid[2].total_cmp(&o.mid[2]))
    }
}
impl PartialOrd for Cand { fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }

/// How deep the face is pushed in at `p`: from the place, the seed and the lips alone. A chip is a facet: deepest at the
/// edge, rising in a straight line to where it ends on the face, so its inner line is crisp. How far a chip reaches in
/// and how deep it is there change together along the edge with the lumps, so every facet has the slope mm in within and none
/// stands as a cliff; where the lumps lie under the level of `amount` there is no chip at all.
fn depth(p: V3, seed: u64, lips: &[Lip], rims: &[Vec<(V3, V3)>], levels: &[f64]) -> f64 {
    let mut d: f64 = 0.0;
    for (k, l) in lips.iter().enumerate() {
        let q = lumps(p, l.size, seed, 10 * k as u64 + 1);
        let s = if l.amount >= 1.0 { 0.3 + 0.7 * q } else { ((q - levels[k]) / (1.0 - levels[k]).max(1e-9)).clamp(0.0, 1.0) };
        if s <= 0.0 { continue }
        d = d.max(match l.within {
            None => l.mm * s,
            Some(w) => { let reach = w * s; let e = rims[k].iter().map(|&(a, b)| to_segment(p, a, b)).fold(f64::INFINITY, f64::min); if e >= reach { continue } l.mm * s * (1.0 - e / reach) }
        });
    }
    d
}

/// The part with the flat face at `at` broken and worn as the lips say, in at most `limit` triangles.
pub fn relief(part: &Part, seed: u64, at: V3, limit: usize, lips: &[Lip]) -> Result<Part, String> { broken(part, seed, at, limit, lips).map(|(p, _)| p) }
/// The same, and where each corner was before it was pushed.
fn broken(part: &Part, seed: u64, at: V3, limit: usize, lips: &[Lip]) -> Result<(Part, Vec<V3>), String> {
    let name = &part.name;
    if lips.is_empty() { return Err(format!("relief {name}: it needs at least one entry in lips")); }
    for l in lips {
        if !(l.mm > 0.0 && l.size > 0.0) || l.within.is_some_and(|w| w <= 0.0) || !(0.0..=1.0).contains(&l.amount) {
            return Err(format!("relief {name}: mm, size and within are above 0 and amount is 0 to 1, not mm {} size {} within {:?} amount {}", l.mm, l.size, l.within, l.amount));
        }
    }
    if part.t.len() > limit { return Err(format!("relief {name}: the part has {} triangles already, the limit is {limit}", part.t.len())); }
    let mut p = part.clone();
    let tri = |p: &Part, i: usize| p.t[i].map(|k| p.v[k as usize]);
    // the face that is meant: the flat one nearest to `at`
    let (first, far) = (0..p.t.len()).map(|i| (i, to_triangle(at, tri(&p, i)))).min_by(|a, b| a.1.total_cmp(&b.1)).ok_or_else(|| format!("relief {name}: the part is empty"))?;
    let flat = p.flat_faces();
    let [a, b, c] = tri(&p, first);
    let n = unit(cross(sub(b, a), sub(c, a)));
    if far > 1.0 { return Err(format!("relief {name}: no face at {at:?}, the nearest is {far:.1} mm away")); }
    let mut in_face: Vec<bool> = flat.iter().map(|&g| g == flat[first]).collect();
    // its edges: where the face meets a face of another direction
    let mut owner: HashMap<(u32, u32), usize> = HashMap::new();
    for (i, t) in p.t.iter().enumerate() { for k in 0..3 { owner.insert((t[k], t[(k + 1) % 3]), i); } }
    let mut rim: Vec<(V3, V3)> = vec![];
    for (i, t) in p.t.iter().enumerate() { if in_face[i] { for k in 0..3 {
        let (u, w) = (t[k], t[(k + 1) % 3]);
        match owner.get(&(w, u)) { Some(&j) if in_face[j] => {}, Some(_) => rim.push((p.v[u as usize], p.v[w as usize])), None => return Err(format!("relief {name}: the part is not closed")) }
    } } }
    let rims: Vec<Vec<(V3, V3)>> = lips.iter().map(|l| match l.edges {
        None => rim.clone(),
        Some((lo, hi)) => { let inside = |q: V3| (0..3).all(|k| q[k] >= lo[k].min(hi[k]) - 1e-6 && q[k] <= lo[k].max(hi[k]) + 1e-6); rim.iter().copied().filter(|&(a, b)| inside(a) && inside(b)).collect() }
    }).collect();
    for (k, l) in lips.iter().enumerate() { if l.within.is_some() && rims[k].is_empty() { return Err(format!("relief {name}: lip {} names edges, and no edge of the face lies inside its box", k + 1)); } }
    let levels: Vec<f64> = lips.iter().map(|l| level(l.amount)).collect();
    // the walls under the face's edges go down with the lip and fade out over `fade`, well above whatever lies below
    let down = |q: V3| -dot(sub(q, a), n);
    let flat_on = |q: V3| add(q, mul(n, down(q)));
    let on_face: HashSet<u32> = p.t.iter().zip(&in_face).filter(|(_, &f)| f).flat_map(|(t, _)| t.iter().copied()).collect();
    let mut wall: Vec<bool> = p.t.iter().zip(&in_face).map(|(t, &f)| !f && t.iter().any(|v| on_face.contains(v))).collect();
    let under = p.t.iter().zip(&wall).filter(|(_, &w)| w).flat_map(|(t, _)| t.iter().map(|&v| down(p.v[v as usize]))).filter(|&h| h > 1e-6).fold(f64::INFINITY, f64::min);
    let fade = (0.9 * under).min(3.0 * lips.iter().map(|l| l.mm).fold(0.0, f64::max));
    let mut was: Vec<V3> = p.t.iter().map(|t| { let [a, b, c] = t.map(|k| p.v[k as usize]); unit(cross(sub(b, a), sub(c, a))) }).collect();
    // a finer mesh where something happens: the longest edge is halved first, and both triangles at it, so the part stays closed
    let cell = lips.iter().map(|l| l.size / 2.0).fold(f64::INFINITY, f64::min);
    let wanted = |m: V3, l: f64| l > cell && { let m = flat_on(m); lips.iter().zip(&rims).any(|(lip, r)| match lip.within { None => true, Some(w) => r.iter().any(|&(a, b)| to_segment(m, a, b) < w + l / 2.0) }) };
    let mut heap = BinaryHeap::new();
    let offer = |heap: &mut BinaryHeap<Cand>, p: &Part, a: u32, b: u32| {
        let (x, y) = (p.v[a as usize], p.v[b as usize]);
        let (l, mid) = (len(sub(y, x)), mul(add(x, y), 0.5));
        if down(x).min(down(y)) < fade && wanted(mid, l) { heap.push(Cand { l, a: a.min(b), b: a.max(b), mid }); }
    };
    for (i, t) in p.t.clone().iter().enumerate() { if in_face[i] || wall[i] { for k in 0..3 { let o = owner[&(t[(k + 1) % 3], t[k])]; if t[k] < t[(k + 1) % 3] || !(in_face[o] || wall[o]) { offer(&mut heap, &p, t[k], t[(k + 1) % 3]); } } } }
    // An edge is halved only when it is the longest of both triangles at it; else their longest goes first. Without
    // that, a triangle whose longest edge lies outside the lip is halved on its short sides for ever and ends as a needle.
    while let Some(Cand { l, a, b, mid }) = heap.pop() {
        if p.t.len() + 2 > limit { break }
        let (Some(&i), Some(&j)) = (owner.get(&(a, b)), owner.get(&(b, a))) else { continue };   // halved already
        let longer = [i, j].iter().flat_map(|&q| { let t = p.t[q]; (0..3).map(move |k| (t[k], t[(k + 1) % 3])) })
            .map(|(x, y)| (len(sub(p.v[y as usize], p.v[x as usize])), x, y)).filter(|c| c.0 > l * (1.0 + 1e-9)).max_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((ll, x, y)) = longer {
            heap.push(Cand { l: ll, a: x.min(y), b: x.max(y), mid: mul(add(p.v[x as usize], p.v[y as usize]), 0.5) });
            heap.push(Cand { l, a, b, mid });
            continue
        }
        let m = p.v.len() as u32;
        p.v.push(mid);
        for (i, (u, w)) in [(i, (a, b)), (j, (b, a))] {
            let k = (0..3).find(|&k| p.t[i][k] == u && p.t[i][(k + 1) % 3] == w).expect("the table of edges is kept");
            let (t, uv) = (p.t[i], p.uv[i]);
            let (o, uo) = (t[(k + 2) % 3], uv[(k + 2) % 3]);
            let um = [(uv[k][0] + uv[(k + 1) % 3][0]) / 2.0, (uv[k][1] + uv[(k + 1) % 3][1]) / 2.0];
            p.t[i] = [u, m, o]; p.uv[i] = [uv[k], um, uo];
            let new = p.t.len();
            p.t.push([m, w, o]); p.uv.push([um, uv[(k + 1) % 3], uo]); in_face.push(in_face[i]); wall.push(wall[i]); was.push(was[i]);
            owner.remove(&(u, w));
            for (x, y, to) in [(u, m, i), (m, o, i), (o, u, i), (m, w, new), (w, o, new), (o, m, new)] { owner.insert((x, y), to); }
            if in_face[i] || wall[i] { offer(&mut heap, &p, m, o); }
        }
        if in_face[i] || in_face[j] || wall[i] || wall[j] { offer(&mut heap, &p, a, m); offer(&mut heap, &p, m, b); }
    }
    // push the face in: down only. A point of a wall goes down with the face above it, less the deeper it lies, so
    // that the wall neither folds nor moves what is under it.
    let mut ids: Vec<u32> = p.t.iter().zip(in_face.iter().zip(&wall)).filter(|(_, (&f, &w))| f || w).flat_map(|(t, _)| t.iter().copied()).collect();
    ids.sort(); ids.dedup();
    let rest = p.v.clone();
    let mut push: HashMap<u32, f64> = HashMap::new();
    for &v in &ids {
        let h = down(rest[v as usize]);
        if h >= fade { continue }
        let d = depth(flat_on(rest[v as usize]), seed, lips, &rims, &levels).min(0.8 * fade) * (1.0 - h.max(0.0) / fade);
        if d > 0.0 { push.insert(v, d); }
    }
    // a mesh too coarse to follow a chip would fold a wall: there the chip is left out, never the wall folded
    loop {
        for (&v, &d) in &push { p.v[v as usize] = sub(rest[v as usize], mul(n, d)); }
        let folded: Vec<usize> = (0..p.t.len()).filter(|&i| (in_face[i] || wall[i]) && { let [a, b, c] = p.t[i].map(|k| p.v[k as usize]); dot(unit(cross(sub(b, a), sub(c, a))), was[i]) < 0.05 }).collect();
        if folded.is_empty() { break }
        let mut back = 0;
        for &i in &folded { for v in p.t[i] { if push.remove(&v).is_some() { p.v[v as usize] = rest[v as usize]; back += 1; } } }
        if back == 0 { return Err(format!("relief {name}: {} triangles of a wall would fold; give it a higher limit or a smaller mm", folded.len())); }
    }
    Ok((p, rest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{csg, Material};
    struct Dice(u64);
    impl Dice {
        fn next(&mut self) -> f64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((self.0 >> 11) as f64) / (1u64 << 53) as f64 }
        fn f(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.next() }
    }
    fn block(a: V3, b: V3) -> Part {
        let v: Vec<V3> = (0..8).map(|i| [if i & 1 == 0 { a[0] } else { b[0] }, if i & 2 == 0 { a[1] } else { b[1] }, if i & 4 == 0 { a[2] } else { b[2] }]).collect();
        let m = Material::new("concrete", [0.5; 3], 0.0, 0.9);
        Part::from_tris("bay", m, v, vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]])
    }
    /// A floor bay with its top at 0 and a gutter cut along one side: the gutter's bottom looks up too.
    fn bay(d: &mut Dice) -> (Part, f64) {
        let (w, th, g) = (d.f(2000.0, 3000.0), d.f(150.0, 250.0), d.f(150.0, 300.0));
        let b = block([-w / 2.0, -w / 2.0, -th], [w / 2.0, w / 2.0, 0.0]);
        (csg::cut(&b, &[block([w / 2.0 - 400.0 - g, -w, -d.f(80.0, 120.0)], [w / 2.0 - 400.0, w, 50.0])]).expect("the gutter is cut"), w)
    }
    fn lips(d: &mut Dice, w: f64) -> Vec<Lip> {
        let mut l = vec![Lip { mm: d.f(3.0, 30.0), size: d.f(30.0, 400.0), within: Some(d.f(20.0, 200.0)), amount: d.f(0.0, 1.0), edges: None }];
        if d.next() < 0.5 { l.push(Lip { mm: d.f(1.0, 6.0), size: d.f(100.0, 600.0), within: None, amount: 1.0, edges: None }); }
        if d.next() < 0.5 { l.push(Lip { mm: d.f(5.0, 40.0), size: d.f(40.0, 200.0), within: Some(d.f(30.0, 120.0)), amount: 1.0, edges: Some(([0.0, -w, -1.0], [w, w, 1.0])) }); }
        l
    }
    fn many() -> usize { std::env::var("SWEEP_N").ok().and_then(|s| s.parse().ok()).unwrap_or(200) }
    fn seed() -> u64 { std::env::var("SWEEP_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1) }

    #[test]
    fn sweep_a_broken_bay_stays_closed_never_rises_keeps_its_limit_and_is_the_same_for_the_same_seed() {
        let mut d = Dice(seed());
        let mut moved = 0;
        for i in 0..many() {
            let (b, w) = bay(&mut d);
            let (l, limit, s) = (lips(&mut d, w), d.f(60.0, 6000.0) as usize, d.f(0.0, 1e6) as u64);
            let at = [-w / 4.0, 0.0, 0.0];
            let r = relief(&b, s, at, limit.max(b.t.len()), &l).unwrap_or_else(|e| panic!("bay {i}: {e}"));
            assert!(r.faults().is_empty(), "bay {i}: {:?} with {l:?}", r.faults());
            assert!(r.v.iter().all(|v| v[2] <= 1e-9), "bay {i}: something rose above the face");
            assert!(r.t.len() <= limit.max(b.t.len()), "bay {i}: {} triangles, the limit is {limit}", r.t.len());
            assert!(r.volume() <= b.volume() * (1.0 + 1e-12), "bay {i}: it grew");
            for t in &r.t { let [a, b, c] = t.map(|k| r.v[k as usize]); let m = unit(cross(sub(b, a), sub(c, a))); let mid = mul(add(a, add(b, c)), 1.0 / 3.0);
                for k in 0..2 { if [a, b, c].iter().all(|q| (q[k] - a[k]).abs() < 1e-9) && a[k].abs() > w / 2.0 - 1.0 { assert!(m[k] * mid[k] > 0.0, "bay {i}: a triangle of an outer wall is folded"); } } }
            let again = relief(&b, s, at, limit.max(b.t.len()), &l).unwrap();
            assert!(again.v == r.v && again.t == r.t, "bay {i}: the same seed gave another mesh");
            let lo = r.v.iter().map(|v| v[2]).filter(|&z| z > -50.0 && z < -1e-6).count();
            if lo > 0 { moved += 1; }
            // the gutter's bottom looks up too and is another face: it keeps its height
            let bottoms: Vec<f64> = b.v.iter().map(|v| v[2]).filter(|&z| z < -1e-6 && z > -130.0).collect();
            for z in bottoms { assert!(r.v.iter().any(|v| (v[2] - z).abs() < 1e-9), "bay {i}: the gutter's bottom moved"); }
        }
        assert!(moved * 10 >= many() * 7, "only {moved} of {} bays were broken at all", many());
    }

    #[test]
    fn sweep_the_coarse_part_lies_on_the_fine_one() {
        let mut d = Dice(seed() + 7);
        let (mut left, mut all, mut fine_left, mut fine_all) = (0, 0, 0, 0);
        for i in 0..many().min(60) {
            let (b, w) = bay(&mut d);
            let (l, s) = (lips(&mut d, w), d.f(0.0, 1e6) as u64);
            let at = [-w / 4.0, 0.0, 0.0];
            let (coarse, rest) = broken(&b, s, at, 240, &l).unwrap();
            let (fine, fine_rest) = broken(&b, s, at, 20000, &l).unwrap();
            assert!(fine.t.len() >= coarse.t.len());
            fine_left += fine.v.iter().zip(&fine_rest).filter(|(v, r)| v == r).count(); fine_all += fine.v.len();
            // every corner of the coarse part is a corner of the fine one, at the same place; or one of the two stayed
            // where it was, because its mesh could not follow a chip there without folding a wall
            let have: HashSet<[u64; 3]> = fine.v.iter().map(|v| v.map(f64::to_bits)).collect();
            let off = coarse.v.iter().zip(&rest).filter(|(v, r)| !have.contains(&v.map(f64::to_bits)) && v != r && !have.contains(&r.map(f64::to_bits))).count();
            assert!(off == 0, "bay {i}: {off} of {} corners of the coarse part are neither on the fine one nor where they were", coarse.v.len());
            left += coarse.v.iter().zip(&rest).filter(|(v, r)| !have.contains(&v.map(f64::to_bits)) && v == r).count(); all += coarse.v.len();
        }
        println!("coarse corners that differ from the fine part: {left} of {all}; fine corners not pushed at all: {fine_left} of {fine_all}");
        assert!(left * 10 <= all, "{left} of {all} corners of the coarse parts were left unpushed: too many chips are lost");
    }

    #[test]
    fn it_says_what_is_wrong() {
        let (b, _) = bay(&mut Dice(3));
        let lip = Lip { mm: 8.0, size: 40.0, within: Some(30.0), amount: 1.0, edges: None };
        assert!(relief(&b, 1, [0.0, 0.0, 500.0], 2000, &[lip.clone()]).unwrap_err().contains("no face at"));
        assert!(relief(&b, 1, [0.0, 0.0, 0.0], 5, &[lip.clone()]).unwrap_err().contains("the limit is 5"));
        assert!(relief(&b, 1, [0.0, 0.0, 0.0], 2000, &[]).unwrap_err().contains("at least one"));
        assert!(relief(&b, 1, [0.0, 0.0, 0.0], 2000, &[Lip { edges: Some(([9e3, 9e3, 9e3], [9e3 + 1.0, 9e3 + 1.0, 9e3 + 1.0])), ..lip.clone() }]).unwrap_err().contains("no edge of the face"));
        assert!(relief(&b, 1, [0.0, 0.0, 0.0], 2000, &[Lip { amount: 1.5, ..lip }]).unwrap_err().contains("amount is 0 to 1"));
    }
}
