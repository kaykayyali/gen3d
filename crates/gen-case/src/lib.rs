//! A case: a hollow body and a hollow lid on a hinge, opened by any angle, with a lock on the front. It stands on z = 0, centred; the front faces -y.
//! Put things on the lid with the place "lid": they are given as if the lid were closed and swing with it.
use serde::Deserialize;
use serde_json::{json, Value};
use shape::*;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// Width (x), depth (y), height (z) when closed, mm.
    pub size: V3,
    /// How much of the height is lid, mm.
    pub lid: f64,
    pub wall: f64,
    /// 45 degree cut of the four upright corners, mm.
    #[serde(default)]
    pub corner: f64,
    /// How far the lid is open, degrees. 0 is closed.
    #[serde(default)]
    pub open: f64,
    /// Heights of grooves round the body, mm from the floor.
    #[serde(default)]
    pub grooves: Vec<f64>,
    #[serde(default = "yes")]
    pub lock: bool,
}
fn yes() -> bool { true }

pub fn make(s: &Spec) -> Result<Made, Vec<String>> {
    let ([x, y, h], t, c) = (s.size, s.wall, s.corner);
    let mut bad = vec![];
    if [x, y, h].iter().any(|v| !(20.0..=20000.0).contains(v)) { return Err(vec!["size must be 20 to 20000 mm each way".into()]); }
    if !(0.02 * x.min(y)..=0.2 * x.min(y)).contains(&t) { bad.push(format!("wall {t} must be between {:.1} and {:.1}", 0.02 * x.min(y), 0.2 * x.min(y))); }
    if !(2.5 * t..=h - 3.0 * t).contains(&s.lid) { bad.push(format!("lid {} must be between {:.1} and {:.1}", s.lid, 2.5 * t, h - 3.0 * t)); }
    if c < 0.0 || c > 0.35 * x.min(y) { bad.push(format!("corner {c} must be between 0 and {:.1}", 0.35 * x.min(y))); }
    if !(0.0..=180.0).contains(&s.open) { bad.push("open must be 0 to 180 degrees".into()); }
    let b = h - s.lid;
    let e = 0.18 * t;
    let g = 0.35 * t;
    let mut gr = s.grooves.clone();
    gr.sort_by(f64::total_cmp);
    if gr.iter().any(|&z| z < 2.0 * e + g || z > b - 2.0 * e - g) || gr.windows(2).any(|w| w[1] - w[0] < 2.5 * g) { bad.push(format!("grooves must lie between {:.1} and {:.1}, at least {:.1} apart", 2.0 * e + g, b - 2.0 * e - g, 2.5 * g)); }
    if !bad.is_empty() { return Err(bad); }
    let o = |d: f64| inset(x, y, c.max(1.2 * t), d);
    let shell = |name: &str, top: f64, floor: f64, gr: &[f64], z: &dyn Fn(f64) -> f64| {
        let mut r = vec![(o(e), z(0.0)), (o(0.0), z(e))];
        for &q in gr { r.extend([(o(0.0), z(q - g)), (o(g), z(q - 0.5 * g)), (o(g), z(q + 0.5 * g)), (o(0.0), z(q + g))]); }
        r.extend([(o(0.0), z(top - e)), (o(e), z(top)), (o(t - e), z(top)), (o(t), z(top - e)), (o(t), z(floor))]);
        Part::loft(name, Material::new("M_Case_Shell", [0.05, 0.05, 0.07], 0.85, 0.35), &r)
    };
    let gap = 0.12 * t;
    let mut parts = vec![shell("body", b - gap, t, &gr, &|z| z)];
    // the lid is the same tray upside down; everything that swings is collected first
    let mut lid = vec![shell("lid", s.lid, t, &[], &|z| h - z)];
    // hinge: five knuckles on one pin behind the back wall, at the gap between body and lid
    let r = 0.75 * t;
    let axis = [0.0, y / 2.0 + r, b - gap / 2.0];
    let along = |px: f64| Frame { o: [px, axis[1], axis[2]], x: [0.0, 1.0, 0.0], y: [0.0, 0.0, 1.0], z: [1.0, 0.0, 0.0] };
    let wide = 0.2 * x;
    for (k, cx) in [(0, -0.28 * x), (1, 0.28 * x)] {
        let n = 5; let w = wide / n as f64;
        parts.push(Part::rod(&format!("hinge{k}_pin"), FITTING, along(cx), 0.35 * r, -wide / 2.0 - 0.3 * r, wide / 2.0 + 0.3 * r, 20));
        for j in 0..n {
            let (a, z) = (-wide / 2.0 + w * j as f64 + 0.03 * w, -wide / 2.0 + w * (j + 1) as f64 - 0.03 * w);
            // 0.42 * r bore clears 0.35 * r pin even under low-poly `styled` chord faceting
            let q = Part::ring(&format!("hinge{k}_knuckle{j}"), FITTING, along(cx), &[(0.42 * r, a), (0.9 * r, a), (r, a + 0.1 * r), (r, z - 0.1 * r), (0.9 * r, z), (0.42 * r, z)], 24);
            // each knuckle has a leaf on the wall it belongs to
            let up = j % 2 == 1;
            let (lo, hi) = if up { (axis[2] + 0.2 * r, axis[2] + 3.2 * r) } else { (axis[2] - 3.2 * r, axis[2] - 0.2 * r) };
            let mut f = Part::loft(&format!("hinge{k}_leaf{j}"), FITTING, &[(cut_rect(z - a, hi - lo, 0.1 * w), 0.0), (cut_rect(z - a, hi - lo, 0.1 * w), 0.45 * r), (inset(z - a, hi - lo, 0.1 * w, 0.1 * r), 0.55 * r)]);
            let put = Xf { t: [cx + (a + z) / 2.0, y / 2.0 - 0.02 * t, (lo + hi) / 2.0], ..Xf::face([0.0, 1.0, 0.0]) };
            for v in &mut f.v { *v = put.p(*v); }
            if up { lid.push(q); lid.push(f); } else { parts.push(q); parts.push(f); }
        }
    }
    if s.lock {
        let (w, front) = (0.16 * x, Xf::face([0.0, -1.0, 0.0]));
        let put = |p: &mut Part, at: V3| { let f = Xf { t: at, ..front }; for v in &mut p.v { *v = f.p(*v); } };
        let hh = (0.55 * b).min(w);
        let zc = b - 0.12 * hh - hh / 2.0;
        let mut base = Part::loft("lock_base", FITTING, &[(cut_rect(w, hh, 0.22 * w), 0.0), (cut_rect(w, hh, 0.22 * w), 0.9 * t), (inset(w, hh, 0.22 * w, 0.25 * t), 1.15 * t)]);
        put(&mut base, [0.0, -y / 2.0 + 0.02 * t, zc]);
        let fr = Frame { o: [0.0, -y / 2.0 - 1.1 * t, zc - 0.06 * hh], x: [1.0, 0.0, 0.0], y: [0.0, 0.0, 1.0], z: [0.0, -1.0, 0.0] };
        let q = 0.27 * hh;
        parts.push(base);
        parts.push(Part::ring("lock_ring", Material::glow("M_Lock_Light", [1.0, 0.2, 0.5], 6.0), fr, &[(0.86 * q, 0.0), (1.02 * q, 0.0), (1.02 * q, 0.22 * t), (0.86 * q, 0.22 * t)], 40));
        parts.push(Part::ring("lock_dial", FITTING, fr, &[(0.3 * q, 0.0), (0.82 * q, 0.0), (0.82 * q, 0.4 * t), (0.7 * q, 0.6 * t), (0.3 * q, 0.6 * t)], 40));
        parts.push(Part::rod("lock_core", Material::new("M_Lock_Core", [0.02, 0.02, 0.025], 0.2, 0.2), fr, 0.31 * q, -0.1 * t, 0.35 * t, 24));
        // the hasp hangs from the lid over the top of the lock
        let mut hasp = Part::loft("lock_hasp", FITTING, &[(cut_rect(0.5 * w, 0.7 * s.lid, 0.1 * w), 0.0), (cut_rect(0.5 * w, 0.7 * s.lid, 0.1 * w), 0.8 * t), (inset(0.5 * w, 0.7 * s.lid, 0.1 * w, 0.2 * t), 1.0 * t)]);
        put(&mut hasp, [0.0, -y / 2.0 + 0.02 * t, b + 0.38 * s.lid]);
        lid.push(hasp);
    }
    let swing = Xf::shift(axis).after(&Xf::turn([-s.open, 0.0, 0.0])).after(&Xf::shift(mul(axis, -1.0)));
    for p in &mut lid { for v in &mut p.v { *v = swing.p(*v); } }
    let go = csg::Motion { parts: lid.iter().map(|p| p.name.clone()).collect(), turn: true, o: axis, axis: [1.0, 0.0, 0.0], from: s.open, to: s.open - 130.0 };
    parts.extend(lid);
    if let Some((a, b, at, vol)) = csg::strikes(&parts, &go).map_err(|e| vec![e])? { return Err(vec![format!("generator fault in case, please report: {a} cuts into {b} by {vol:.0} mm3, {:.0} degrees open", s.open - at)]); }
    // where other things go: the walls, the cut corners, the floor inside and the lid, with the hinge and the lock already taken
    let c2 = c.max(1.2 * t);
    let (top, l) = (b - gap, s.lid);
    let mut sites = vec![];
    {
        let (w, d, hb) = (x - 2.0 * c2, y - 2.0 * c2, top - 2.0 * e);
        let zb = top / 2.0;
        let mut front = Site::new("front", [0.0, -1.0, 0.0], [0.0, -y / 2.0, zb], [w, hb]);
        if s.lock { let lw = 0.16 * x; let hh = (0.55 * b).min(lw); let zc = b - 0.12 * hh - hh / 2.0 - zb; front = front.taken([-lw / 2.0, zc - hh / 2.0, lw / 2.0, zc + hh / 2.0]); }
        let mut back = Site::new("back", [0.0, 1.0, 0.0], [0.0, y / 2.0, zb], [w, hb]);
        for cx in [-0.28 * x, 0.28 * x] { back = back.taken([cx - wide / 2.0 - r, top / 2.0 - 3.6 * r, cx + wide / 2.0 + r, top / 2.0 + 10.0]); }
        sites.extend([front, back, Site::new("left", [-1.0, 0.0, 0.0], [-x / 2.0, 0.0, zb], [d, hb]), Site::new("right", [1.0, 0.0, 0.0], [x / 2.0, 0.0, zb], [d, hb])]);
        let (cw, k) = (c2 * 2f64.sqrt(), c2 / 2.0);
        for (n, sx, sy) in [("corner_front_left", -1.0, -1.0), ("corner_front_right", 1.0, -1.0), ("corner_back_left", -1.0, 1.0), ("corner_back_right", 1.0, 1.0)] {
            sites.push(Site::new(n, [sx, sy, 0.0], [sx * (x / 2.0 - k), sy * (y / 2.0 - k), zb], [cw, hb]));
        }
        let i = [x - 2.0 * t - 0.2 * t, y - 2.0 * t - 0.2 * t];
        sites.push(Site::new("inside_floor", [0.0, 0.0, 1.0], [0.0, 0.0, t], i));
        let hi = top - t - 2.0 * e;
        for (n, q, at, ww) in [("inside_back", [0.0, -1.0, 0.0], [0.0, y / 2.0 - t, t + hi / 2.0], i[0]), ("inside_front", [0.0, 1.0, 0.0], [0.0, -y / 2.0 + t, t + hi / 2.0], i[0]),
                               ("inside_left", [1.0, 0.0, 0.0], [-x / 2.0 + t, 0.0, t + hi / 2.0], i[1]), ("inside_right", [-1.0, 0.0, 0.0], [x / 2.0 - t, 0.0, t + hi / 2.0], i[1])] { sites.push(Site::new(n, q, at, [ww - 2.0 * c2, hi])); }
        let zl = h - l / 2.0;
        let mut lids = vec![Site::new("lid_top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [x - 2.0 * e, y - 2.0 * e]), Site::new("lid_inside", [0.0, 0.0, -1.0], [0.0, 0.0, h - t], i),
            Site::new("lid_front", [0.0, -1.0, 0.0], [0.0, -y / 2.0, zl], [w, l - 2.0 * e]), Site::new("lid_left", [-1.0, 0.0, 0.0], [-x / 2.0, 0.0, zl], [d, l - 2.0 * e]), Site::new("lid_right", [1.0, 0.0, 0.0], [x / 2.0, 0.0, zl], [d, l - 2.0 * e]),
            Site::new("lid_corner_front_left", [-1.0, -1.0, 0.0], [-(x / 2.0 - k), -(y / 2.0 - k), zl], [cw, l - 2.0 * e]), Site::new("lid_corner_front_right", [1.0, -1.0, 0.0], [x / 2.0 - k, -(y / 2.0 - k), zl], [cw, l - 2.0 * e])];
        if s.lock { let hw = 0.08 * x; lids[2].taken.push([-hw / 2.0, -0.5 * l, hw / 2.0, 0.23 * l]); }
        for q in &mut lids { q.at = swing.after(&q.at); }
        sites.extend(lids);
    }
    let mut m = finish(parts, vec![], vec![("lid".into(), swing)])?.with(sites);
    let i = [x - 2.0 * t, y - 2.0 * t];
    m.report["inside"] = json!({"width_depth": i, "floor_z": t, "rim_z": b - gap, "lid_ceiling_z_when_closed": h - t});
    m.report["hinge_axis"] = json!({"y": axis[1], "z": axis[2]});
    Ok(m)
}
pub fn help() -> Value {
    json!({"name": "case", "role": "primitive", "makes": "a box with a hinged lid, hinge and front lock", "units": "mm; stands on z = 0, centred, front faces -y", "fields": {
        "size": "[width, depth, closed height] (needed)", "lid": "height of the lid (needed)", "wall": "wall thickness, 0.02 to 0.2 x the short side (needed)", "corner": "45 degree cut of the upright corners",
        "open": "0 to 180 degrees", "grooves": "[heights] of grooves round the body", "lock": "true or false, default true"},
        "places": {"lid": "give positions as if the lid were closed; they swing with it"}, "example": {"size": [420, 300, 250], "lid": 80, "wall": 12, "corner": 26, "open": 105, "grooves": [60]}})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn open_and_closed_cases_are_sound_and_the_lid_fits() {
        let s = |open| Spec { size: [420.0, 300.0, 250.0], lid: 80.0, wall: 12.0, corner: 26.0, open, grooves: vec![60.0], lock: true };
        let m = make(&s(0.0)).ok().unwrap();
        let find = |n: &str| m.parts.iter().find(|p| p.name == n).unwrap().bounds();
        let (a, b) = (find("body"), find("lid"));
        assert!(b.0[2] > a.1[2] && b.0[2] - a.1[2] < 3.0 && (b.1[2] - 250.0).abs() < 1e-9, "{a:?} {b:?}");
        for d in [45.0, 105.0, 180.0] { make(&s(d)).ok().unwrap(); }
    }
}
