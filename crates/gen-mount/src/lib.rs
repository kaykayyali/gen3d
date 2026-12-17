//! Mounts: what holds a round run to a surface. Given the middle of the run, its direction and the point of the surface, a mount always reaches both.
use serde::Deserialize;
use shape::*;

#[derive(Clone, Copy, PartialEq, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style { Clip, Block, Bracket }
pub const STYLES: &str = "clip (ring, post and round foot), block (solid block with a strap), bracket (base plate with two screws, rib and ring)";

pub fn make(style: Style, r: f64, p: V3, along: V3, surface: V3) -> Vec<Part> {
    let away = len(sub(surface, p));
    let ring = |k: f64, w: f64| Part::ring("ring", FITTING, Frame::at(p, along), &[(0.94 * r, -w), (k * r, -w), (k * r, w), (0.94 * r, w)], 24);
    let f = Frame::at(p, sub(surface, p));
    // a slab whose top points away from the surface, its long side across the run
    let slab = |name: &str, x: f64, y: f64, from: f64, to: f64| {
        let z = mul(f.z, -1.0);
        let u = unit(sub(along, mul(z, dot(along, z))));
        let base = Xf { x: cross(u, z), y: u, z, t: add(p, mul(f.z, to)) };
        let h = to - from;
        let mut q = Part::loft(name, FITTING, &[(cut_rect(x, y, 0.15 * x.min(y)), 0.0), (cut_rect(x, y, 0.15 * x.min(y)), 0.85 * h), (inset(x, y, 0.15 * x.min(y), 0.1 * h.min(x.min(y))), h)]);
        for v in &mut q.v { *v = base.p(*v); }
        q
    };
    let w = (0.9 * r).max(1.5);
    let down = away + 0.4;
    match style {
        Style::Clip => {
            let mut o = vec![ring(1.55, w)];
            if away > 1.45 * r { o.push(Part::rod("post", FITTING, f, (0.5 * r).max(0.8), 1.2 * r, down, 12)); }
            o.push(Part::rod("foot", FITTING, f, (1.3 * r).max(2.0), (away - 0.5 * r).max(1.05 * r), down, 12));
            o
        }
        Style::Block => vec![ring(1.4, 0.7 * w), slab("block", 3.0 * r, 2.6 * w, (0.97 * r).min(away - 0.1 * r), down)],
        Style::Bracket => {
            let t = (0.35 * r).max(1.0).min(0.4 * (away - 0.9 * r).max(0.5));
            let (bx, by) = (5.2 * r, 2.6 * r);
            let mut o = vec![ring(1.5, w), slab("rib", 1.2 * r, 1.6 * w, 1.2 * r.min(away - t), down - 0.3 * t), slab("base", bx, by, down - t - 0.4, down)];
            let z = mul(f.z, -1.0);
            let u = unit(sub(along, mul(z, dot(along, z))));
            let across = cross(u, z);
            for s in [-1.0, 1.0] {
                let c = add(add(p, mul(f.z, away - t)), mul(across, s * 0.38 * bx));
                o.push(Part::rod("screw", FITTING, Frame::at(c, z), 0.42 * r, -0.2 * t, 0.35 * r, 6));
            }
            o
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_style_reaches_the_run_and_the_wall() {
        for style in [Style::Clip, Style::Block, Style::Bracket] {
            for (r, gap) in [(1.0, 5.0), (4.0, 10.0), (4.0, 30.0), (20.0, 26.0)] {
                let wall = Part::loft("wall", FITTING, &[(cut_rect(400.0, 400.0, 0.0), -20.0), (cut_rect(400.0, 400.0, 0.0), 0.0)]);
                let tube = Part::rod("tube", FITTING, Frame::at([0.0, 0.0, gap], [1.0, 0.0, 0.0]), r, -100.0, 100.0, 24);
                let m = make(style, r, [0.0, 0.0, gap], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
                assert!(m.iter().all(|p| p.faults().is_empty()), "{style:?} {r} {gap} {:?}", m.iter().flat_map(|p| p.faults()).collect::<Vec<_>>());
                assert!(m.iter().any(|p| touch::touch(p, &wall)) && m.iter().any(|p| touch::touch(p, &tube)), "{style:?} {r} {gap}");
                for a in &m { assert!(m.iter().any(|b| b.name != a.name && touch::touch(a, b)) || touch::touch(a, &wall), "{style:?} {r} {gap} {}", a.name); }
            }
        }
    }
}
