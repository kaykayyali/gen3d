//! Do things really hold together? Exact contact between solids, the nearest point of a surface, and what a ray hits.
use crate::*;

/// Solids closer than this count as touching, mm.
pub const TOUCH_MM: f64 = 0.6;

/// Nearest point of a triangle to p.
pub fn on_tri(p: V3, [a, b, c]: [V3; 3]) -> V3 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 { return a; }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 { return b; }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 { return add(a, mul(ab, d1 / (d1 - d3))); }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 { return c; }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 { return add(a, mul(ac, d2 / (d2 - d6))); }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 { return add(b, mul(sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)))); }
    let k = 1.0 / (va + vb + vc);
    add(a, add(mul(ab, vb * k), mul(ac, vc * k)))
}
/// How far along o + t*d the triangle is hit.
pub fn hit(o: V3, d: V3, [a, b, c]: [V3; 3]) -> Option<f64> {
    let (e1, e2) = (sub(b, a), sub(c, a));
    let h = cross(d, e2);
    let det = dot(e1, h);
    if det.abs() < 1e-12 { return None; }
    let s = sub(o, a);
    let u = dot(s, h) / det;
    let q = cross(s, e1);
    let v = dot(d, q) / det;
    if u < -1e-9 || v < -1e-9 || u + v > 1.0 + 1e-9 { return None; }
    Some(dot(e2, q) / det)
}

impl Part {
    fn tri_at(&self, i: usize) -> [V3; 3] { self.t[i].map(|k| self.v[k as usize]) }
    /// Nearest point of this solid's surface to p, and the face's outward direction there.
    pub fn nearest(&self, p: V3) -> (V3, V3) {
        let mut best = (f64::MAX, p, [0.0, 0.0, 1.0]);
        for i in 0..self.t.len() {
            let t = self.tri_at(i);
            let q = on_tri(p, t);
            let d = len(sub(p, q));
            if d < best.0 - 1e-9 { best = (d, q, unit(cross(sub(t[1], t[0]), sub(t[2], t[0])))); }
        }
        (best.1, best.2)
    }
    /// First surface hit from o along d.
    pub fn shoot(&self, o: V3, d: V3) -> Option<(f64, V3)> {
        (0..self.t.len()).filter_map(|i| { let t = self.tri_at(i); hit(o, d, t).filter(|&x| x > -1e-6).map(|x| (x, unit(cross(sub(t[1], t[0]), sub(t[2], t[0]))))) }).min_by(|a, b| a.0.total_cmp(&b.0))
    }
    pub fn holds(&self, p: V3) -> bool {
        let d = unit([0.3128, 0.5477, 0.7763]);
        (0..self.t.len()).filter(|&i| hit(p, d, self.tri_at(i)).is_some_and(|x| x > 0.0)).count() % 2 == 1
    }
}

/// True when two solids touch, cross, or one lies inside the other.
pub fn touch(a: &Part, b: &Part) -> bool {
    let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
    let (lo, hi): (Vec<f64>, Vec<f64>) = (0..3).map(|i| (a0[i].max(b0[i]) - TOUCH_MM, a1[i].min(b1[i]) + TOUCH_MM)).unzip();
    if (0..3).any(|i| lo[i] > hi[i]) { return false; }
    let pick = |p: &Part| (0..p.t.len()).map(|i| p.tri_at(i)).filter(|t| (0..3).all(|k| t.iter().any(|v| v[k] >= lo[k]) && t.iter().any(|v| v[k] <= hi[k]))).collect::<Vec<_>>();
    let (ta, tb) = (pick(a), pick(b));
    let bx = |t: &[V3; 3]| { let mut o = ([f64::MAX; 3], [f64::MIN; 3]); for v in t { for k in 0..3 { o.0[k] = o.0[k].min(v[k]); o.1[k] = o.1[k].max(v[k]); } } o };
    let bb: Vec<_> = tb.iter().map(bx).collect();
    for s in &ta {
        let (s0, s1) = bx(s);
        for (t, (t0, t1)) in tb.iter().zip(&bb) {
            if (0..3).any(|k| s0[k] > t1[k] + TOUCH_MM || t0[k] > s1[k] + TOUCH_MM) { continue; }
            for (p, q) in [(s, t), (t, s)] {
                for k in 0..3 {
                    if len(sub(p[k], on_tri(p[k], *q))) <= TOUCH_MM { return true; }
                    let d = sub(p[(k + 1) % 3], p[k]);
                    if hit(p[k], d, *q).is_some_and(|x| (0.0..=1.0).contains(&x)) { return true; }
                }
            }
        }
    }
    let inside = |p: &Part, q: &Part, (p0, p1): (V3, V3), (q0, q1): (V3, V3)| (0..3).all(|k| p0[k] >= q0[k] && p1[k] <= q1[k]) && q.holds(p.v[0]);
    inside(a, b, (a0, a1), (b0, b1)) || inside(b, a, (b0, b1), (a0, a1))
}

/// Nearest distance between two solids' surfaces, roughly (from corners), and where.
pub fn apart(a: &Part, b: &Part) -> f64 {
    let step = (a.v.len() / 60).max(1);
    a.v.iter().step_by(step).map(|&p| len(sub(p, b.nearest(p).0))).fold(f64::MAX, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    const M: Material = FITTING;
    #[test]
    fn contact_is_exact() {
        let cube = |x: f64, s: f64| Part::loft("c", M, &[(cut_rect(s, s, 0.0).into_iter().map(|q| [q[0] + x, q[1]]).collect(), 0.0), (cut_rect(s, s, 0.0).into_iter().map(|q| [q[0] + x, q[1]]).collect(), s)]);
        assert!(touch(&cube(0.0, 10.0), &cube(10.3, 10.0)));                // 0.3 mm gap
        assert!(!touch(&cube(0.0, 10.0), &cube(12.0, 10.0)));               // 2 mm gap
        let mut small = cube(0.0, 2.0);
        for v in &mut small.v { v[2] += 4.0; }
        assert!(touch(&cube(0.0, 10.0), &small));                           // buried inside
        // a hoop round a block: their boxes overlap completely, yet they do not touch
        let f = Frame::at([0.0, 0.0, 5.0], [0.0, 0.0, 1.0]);
        let hoop = Part::ring("r", M, f, &[(20.0, -1.0), (22.0, -1.0), (22.0, 1.0), (20.0, 1.0)], 48);
        assert!(!touch(&cube(0.0, 10.0), &hoop));
        assert!((apart(&hoop, &cube(0.0, 10.0)) - 13.0).abs() < 2.1);
    }
}
