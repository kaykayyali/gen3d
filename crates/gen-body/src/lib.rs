//! A body: one plain solid to build a machine on, with no lid and no hinge. Its plan is a rectangle with round or cut corners; seen from the side it may
//! narrow towards the top (taper), widen in the middle (bulge) or follow any outline of straight stretches (profile). Top and bottom edges are rounded.
//! It stands on z = 0, centred; the front faces -y. Every straight stretch of every side is a flat site, and so are the top, the bottom and the corners.
use serde::Deserialize;
use serde_json::{json, Value};
use shape::*;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// Width (x), depth (y), height (z), mm. Width and depth are at the bottom, before any taper or bulge.
    pub size: V3,
    /// Radius of the upright corners seen from above, mm. Half the short side makes the ends fully round.
    #[serde(default)]
    pub round: f64,
    /// 45 degree cut of the upright corners instead, mm.
    #[serde(default)]
    pub cut: f64,
    /// Radius of the top and bottom edges, mm. Default 4 % of the smallest size.
    #[serde(default)]
    pub edge: Option<f64>,
    /// Width and depth at the top as a share of the bottom: 0.8 narrows it, 1.2 widens it.
    #[serde(default = "one")]
    pub taper: f64,
    /// Extra width from 30 to 70 % of the height, as a share: 0.1 is a barrel, -0.1 a waist.
    #[serde(default)]
    pub bulge: f64,
    /// Instead of taper and bulge: [[share of the height, scale], ...] from 0 to 1, straight between the points.
    #[serde(default)]
    pub profile: Vec<[f64; 2]>,
}
fn one() -> f64 { 1.0 }

/// How far a flat thing may stand off a curved wall at its edges and still count as resting on it, mm.
const SAG: f64 = 0.6;

/// One outline seen from above, with a fixed number of points whatever its size, so that outlines can be lofted.
fn outline(w: f64, d: f64, round: f64, cut: f64, n: usize) -> Vec<[f64; 2]> {
    if cut > 0.0 { return cut_rect(w, d, cut); }
    let r = round.clamp(0.05, 0.499 * w.min(d));
    let mut o = vec![];
    for (k, (sx, sy)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].iter().enumerate() {
        let (cx, cy) = (sx * (w / 2.0 - r), sy * (d / 2.0 - r));
        for j in 0..=n {
            let a = (k as f64 - 1.0 + j as f64 / n as f64) * std::f64::consts::FRAC_PI_2;
            o.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    o
}

pub fn make(s: &Spec) -> Result<Made, Vec<String>> {
    let [w, d, h] = s.size;
    let m = w.min(d);
    if [w, d, h].iter().any(|v| !(20.0..=20000.0).contains(v)) { return Err(vec!["size must be 20 to 20000 mm each way".into()]); }
    let mut bad = vec![];
    let e = s.edge.unwrap_or(0.04 * m.min(h));
    if s.round < 0.0 || s.round > 0.5 * m { bad.push(format!("round {} must be between 0 and {:.1} (half the short side)", s.round, 0.5 * m)); }
    if s.cut < 0.0 || s.cut > 0.35 * m { bad.push(format!("cut {} must be between 0 and {:.1}", s.cut, 0.35 * m)); }
    if s.round > 0.0 && s.cut > 0.0 { bad.push("give round or cut, not both".into()); }
    if !(0.0..=0.25 * m.min(h)).contains(&e) { bad.push(format!("edge {e} must be between 0 and {:.1}", 0.25 * m.min(h))); }
    if !(0.3..=2.0).contains(&s.taper) { bad.push(format!("taper {} must be between 0.3 and 2", s.taper)); }
    if !(-0.3..=0.4).contains(&s.bulge) { bad.push(format!("bulge {} must be between -0.3 and 0.4", s.bulge)); }
    let knots: Vec<[f64; 2]> = if !s.profile.is_empty() {
        if s.taper != 1.0 || s.bulge != 0.0 { bad.push("give profile or taper and bulge, not both".into()); }
        let p = &s.profile;
        if p.len() < 2 || p[0][0] != 0.0 || p[p.len() - 1][0] != 1.0 { bad.push("profile goes from share 0 to share 1, at least two points".into()); }
        if p.windows(2).any(|q| q[1][0] < q[0][0]) { bad.push("profile shares must not go down".into()); }
        if p.windows(2).any(|q| q[1] == q[0]) { bad.push("profile has the same point twice".into()); }
        if p.iter().any(|q| !(0.2..=3.0).contains(&q[1])) { bad.push("profile scales must be between 0.2 and 3".into()); }
        p.clone()
    } else {
        let t = |z: f64| 1.0 + (s.taper - 1.0) * z;
        if s.bulge == 0.0 { vec![[0.0, 1.0], [1.0, s.taper]] } else { vec![[0.0, 1.0], [0.3, t(0.3) + s.bulge], [0.7, t(0.7) + s.bulge], [1.0, s.taper]] }
    };
    if !bad.is_empty() { return Err(bad); }
    // the scale at a height; at a step, the lower side of it
    let scale = |z: f64| {
        let u = (z / h).clamp(0.0, 1.0);
        let i = knots.iter().rposition(|k| k[0] <= u).unwrap_or(0).min(knots.len() - 2);
        let i = if knots[i][0] == u && i > 0 && knots[i - 1][0] == u { i - 1 } else { i };
        let (a, b) = (knots[i], knots[i + 1]);
        if b[0] - a[0] < 1e-12 { a[1] } else { a[1] + (b[1] - a[1]) * (u - a[0]) / (b[0] - a[0]) }
    };
    let smallest = knots.iter().map(|k| k[1]).fold(f64::MAX, f64::min);
    if 2.0 * e > smallest * m - 1.0 { return Err(vec![format!("edge {e} is too big for the narrowest part, {:.0} mm across", smallest * m)]); }
    // the outline at a height, given its scale and how far the rounded edge pulls it in
    // every ring has the same number of points, set by the widest corner
    let round_steps = quality::steps(12, s.round.max(0.05) * knots.iter().map(|k| k[1]).fold(0.0, f64::max), std::f64::consts::FRAC_PI_2);
    let ring = |sc: f64, inn: f64, z: f64| (outline(w * sc - 2.0 * inn, d * sc - 2.0 * inn, s.round * sc - inn, s.cut * sc - inn * (2.0 - 2f64.sqrt()), round_steps), z);
    // the straight stretches between the rounded edges: (height, scale), steps give two at one height
    let mut mid: Vec<(f64, f64)> = vec![(e, scale(e))];
    for (i, k) in knots.iter().enumerate() {
        let z = k[0] * h;
        if z > e + 1e-6 && z < h - e - 1e-6 {
            let below = if i > 0 && knots[i - 1][0] == k[0] { knots[i - 1][1] } else { k[1] };
            if below != k[1] { mid.push((z, below)); }
            mid.push((z, k[1]));
        }
    }
    mid.push((h - e, scale(h - e)));
    let mut rings = vec![];
    let steps = if e > 0.0 { quality::steps(6, e, std::f64::consts::FRAC_PI_2) } else { 0 };
    for j in 0..steps { let a = std::f64::consts::FRAC_PI_2 * j as f64 / steps as f64; rings.push(ring(scale(e - e * a.cos()), e - e * a.sin(), e - e * a.cos())); }
    for &(z, sc) in &mid { rings.push(ring(sc, 0.0, z)); }
    for j in (0..steps).rev() { let a = std::f64::consts::FRAC_PI_2 * j as f64 / steps as f64; let z = h - e + e * a.cos(); rings.push(ring(scale(z), e - e * a.sin(), z)); }
    rings.dedup_by(|a, b| (a.1 - b.1).abs() < 1e-9 && a.0 == b.0);
    let body = Part::loft("body", Material::new("M_Body_Shell", [0.06, 0.06, 0.07], 0.8, 0.4), &rings);

    // sites: each straight stretch of a side is one, if it stands more than it lies
    let mut sites = vec![];
    let bands: Vec<(f64, f64, f64, f64)> = mid.windows(2).filter(|q| q[1].0 - q[0].0 > 1e-6).map(|q| (q[0].0, q[1].0, q[0].1, q[1].1)).collect();
    // straight stretches in a row with the same slope are one
    let mut merged: Vec<(f64, f64, f64, f64)> = vec![];
    for b in bands {
        if let Some(l) = merged.last_mut() {
            let slope = |q: &(f64, f64, f64, f64)| (q.3 - q.2) / (q.1 - q.0);
            if (l.1 - b.0).abs() < 1e-9 && (l.3 - b.2).abs() < 1e-9 && (slope(l) - slope(&b)).abs() < 1e-9 { l.1 = b.1; l.3 = b.3; continue; }
        }
        merged.push(b);
    }
    let tall = |b: &(f64, f64, f64, f64)| b.1 - b.0;
    let keep: Vec<(f64, f64, f64, f64)> = merged.into_iter().filter(|b| tall(b) >= (0.08 * h).max(10.0)).collect();
    let main = keep.iter().enumerate().max_by(|a, b| tall(a.1).total_cmp(&tall(b.1)).then(b.0.cmp(&a.0))).map(|x| x.0);
    // a band on a wall through the point `at(scale)` seen from above, facing `out`: its outward direction, its middle and its height
    // and how far its two ends are shifted sideways, which the width loses (a tapered corner of a long body runs slanted)
    let lay = |b: &(f64, f64, f64, f64), out: V3, at: &dyn Fn(f64) -> V3| -> Option<(V3, V3, f64, f64)> {
        let (p0, p1) = (at(b.2), at(b.3));
        let c = add(sub(p1, p0), [0.0, 0.0, b.1 - b.0]);
        let across = cross([0.0, 0.0, 1.0], out);
        let mut n = unit(cross(across, c));
        if dot(n, out) < 0.0 { n = mul(n, -1.0); }
        if n[2].abs() > 0.5f64.sqrt() { return None; }
        let skew = dot(c, across);
        Some((n, add(mul(add(p0, p1), 0.5), [0.0, 0.0, (b.0 + b.1) / 2.0]), (dot(c, c) - skew * skew).sqrt(), skew.abs()))
    };
    let arc = |r: f64| if r > 0.0 { 2.0 * (r * SAG - SAG * SAG / 4.0).max(0.0).sqrt() } else { 0.0 };
    for (side, out, across) in [("front", [0.0, -1.0, 0.0], w), ("back", [0.0, 1.0, 0.0], w), ("left", [-1.0, 0.0, 0.0], d), ("right", [1.0, 0.0, 0.0], d)] {
        let (mut low, mut high) = (0, 0);
        for (i, b) in keep.iter().enumerate() {
            let name = match main { Some(k) if k == i => side.to_string(), Some(k) if i < k => { low += 1; if low == 1 { format!("{side}_low") } else { format!("{side}_low{low}") } }
                _ => { high += 1; if high == 1 { format!("{side}_high") } else { format!("{side}_high{high}") } } };
            let half = if out[0] == 0.0 { d / 2.0 } else { w / 2.0 };
            let Some((n, at, tall, _)) = lay(b, out, &|sc| mul(out, half * sc)) else { continue };
            let sc = b.2.min(b.3);
            let flat = if s.cut > 0.0 { (across - 2.0 * s.cut) * sc } else { (across - 2.0 * s.round) * sc + arc(s.round * sc) };
            let wide = flat.min(across * sc);
            if wide < 4.0 { continue; }
            sites.push(Site::new(&name, n, at, [wide, tall]));
        }
    }
    if let Some(k) = main {
        let b = &keep[k];
        for (name, sx, sy) in [("corner_front_left", -1.0, -1.0), ("corner_front_right", 1.0, -1.0), ("corner_back_left", -1.0, 1.0), ("corner_back_right", 1.0, 1.0)] {
            let out = unit([sx, sy, 0.0]);
            let sc = b.2.min(b.3);
            let (r, wide) = if s.cut > 0.0 {
                (Box::new(move |q: f64| [sx * (w / 2.0 - s.cut / 2.0) * q, sy * (d / 2.0 - s.cut / 2.0) * q, 0.0]) as Box<dyn Fn(f64) -> V3>, s.cut * sc * 2f64.sqrt())
            } else if s.round > 0.0 {
                (Box::new(move |q: f64| [sx * (w / 2.0 - s.round * (1.0 - 0.5f64.sqrt())) * q, sy * (d / 2.0 - s.round * (1.0 - 0.5f64.sqrt())) * q, 0.0]) as Box<dyn Fn(f64) -> V3>, arc(s.round * sc))
            } else { continue };
            let Some((n, at, tall, skew)) = lay(b, out, &*r) else { continue };
            let wide = wide - skew;
            if wide < 6.0 { continue; }
            sites.push(Site::new(name, n, at, [wide, tall]));
        }
    }
    // top and bottom: the largest rectangle inside the outline
    for (name, z, face) in [("top", h, [0.0, 0.0, 1.0]), ("bottom", 0.0, [0.0, 0.0, -1.0])] {
        let sc = scale(z);
        let (rw, rd) = (w * sc - 2.0 * e, d * sc - 2.0 * e);
        let shrink = if s.cut > 0.0 { (s.cut * sc - e * (2.0 - 2f64.sqrt())).max(0.0) } else { 0.586 * (s.round * sc - e).max(0.0) };
        sites.push(Site::new(name, face, [0.0, 0.0, z], [rw - shrink, rd - shrink]));
    }
    let mut made = finish(vec![body], vec![], vec![])?.with(sites);
    made.report["widest"] = json!((w * knots.iter().map(|k| k[1]).fold(0.0, f64::max) * 10.0).round() / 10.0);
    Ok(made)
}

pub fn help() -> Value {
    json!({"name": "body", "role": "primitive", "makes": "a plain solid body to build on, no lid or hinge: rounded, tapered, barrel-shaped or any outline of straight stretches", "units": "mm; stands on z = 0, centred, front faces -y",
        "fields": {"size": "[width, depth, height] at the bottom (needed)", "round": "radius of the upright corners seen from above; half the short side makes the ends fully round",
            "cut": "45 degree cut of the upright corners instead of round", "edge": "radius of the top and bottom edges, default 4 % of the smallest size",
            "taper": "width and depth at the top as a share of the bottom, 0.3 to 2, default 1", "bulge": "extra width from 30 to 70 % of the height, -0.3 to 0.4: 0.1 is a barrel, -0.1 a waist",
            "profile": "instead of taper and bulge: [[share of the height, scale], ...] from share 0 to 1, straight between points; two points at one share make a step"},
        "sites": "every straight stretch of each side is a flat site: front, back, left, right for the tallest stretch, front_low, front_high and so on for the others; corner_front_left and the other corners when round or cut; top; bottom (legs, skids and wheels go there)",
        "example": {"size": [400, 600, 300], "round": 60, "edge": 18, "taper": 0.85}})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spec(v: Value) -> Spec { serde_json::from_value(v).unwrap() }
    fn site<'a>(m: &'a Made, n: &str) -> &'a Site { m.sites.iter().find(|s| s.name == n).unwrap_or_else(|| panic!("no site {n}: {:?}", m.sites.iter().map(|s| &s.name).collect::<Vec<_>>())) }
    /// The site lies on the surface: its middle and its four corners are no further from the body than the allowed sag.
    fn on_body(m: &Made, s: &Site) {
        let p = &m.parts[0];
        for (x, y) in [(0.0, 0.0), (-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            let q = s.at.p([x * s.size[0], y * s.size[1], 0.0]);
            let gap = len(sub(p.nearest(q).0, q));
            assert!(gap <= SAG + 0.05, "{:?} {}: corner {x},{y} is {gap:.2} mm off the body", m.report["box"], s.name);
        }
    }
    #[test]
    fn plain_rounded_tapered_and_barrel_bodies_are_closed_and_their_sites_lie_on_them() {
        for v in [json!({"size": [400, 600, 300]}), json!({"size": [400, 600, 300], "round": 60, "edge": 18, "taper": 0.85}), json!({"size": [300, 300, 500], "cut": 40, "bulge": 0.12}),
                  json!({"size": [300, 300, 300], "round": 150}), json!({"size": [500, 300, 400], "round": 40, "profile": [[0, 1], [0.4, 1], [0.4, 0.8], [1, 0.7]]})] {
            let m = make(&spec(v.clone())).unwrap_or_else(|e| panic!("{v}: {e:?}"));
            assert!(m.parts[0].faults().is_empty());
            for s in &m.sites { if s.name != "bottom" && s.name != "top" { on_body(&m, s); } }
            for n in ["front", "back", "left", "right", "top", "bottom"] { site(&m, n); }
        }
    }
    #[test]
    fn a_taper_tilts_the_walls_and_a_barrel_gives_three_stretches() {
        let m = make(&spec(json!({"size": [400, 600, 300], "round": 60, "taper": 0.7}))).unwrap();
        let f = site(&m, "front");
        assert!(f.at.z[2] > 0.1 && f.at.z[1] < -0.9, "{:?}", f.at.z);
        let b = make(&spec(json!({"size": [300, 300, 500], "cut": 40, "bulge": 0.12}))).unwrap();
        for n in ["front", "front_low", "front_high", "corner_back_left"] { site(&b, n); }
        assert!(site(&b, "front").at.z[2].abs() < 1e-9);
    }
    #[test]
    fn a_fully_round_end_still_has_a_narrow_flat_band() {
        let m = make(&spec(json!({"size": [300, 300, 300], "round": 150}))).unwrap();
        let f = site(&m, "front");
        assert!(f.size[0] > 10.0 && f.size[0] < 40.0, "{:?}", f.size);
    }
    #[test]
    fn wrong_specs_say_what_would_work() {
        let e = make(&spec(json!({"size": [400, 600, 300], "round": 30, "cut": 20}))).err().unwrap();
        assert!(e.iter().any(|x| x.contains("not both")));
        let e = make(&spec(json!({"size": [400, 600, 300], "profile": [[0, 1], [0.5, 1]]}))).err().unwrap();
        assert!(e.iter().any(|x| x.contains("share 0 to share 1")));
    }
}
