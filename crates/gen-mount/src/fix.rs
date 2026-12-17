//! Fixings: what holds an item to the surface it sits on. Screws in counterbored holes, domed rivets along the edges, or nuts on bolts.
//! A flat item (a plate) is fixed through itself; anything else gets two lugs at its foot, each fixed. Sizes follow the item.
use shape::csg;
use shape::*;

pub const FIXES: &str = "screws (socket heads in counterbored holes at the corners and along long edges), rivets (domed heads in rows along every edge), bolts (washer, nut and bolt end), none";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Screws, Rivets, Bolts }

/// Adds the fixings to an item lying on z = its lowest point, its top up. `parts[0]` is drilled. `flat`: fix through the item itself.
pub fn fix(style: &str, parts: &mut Vec<Part>, flat: bool) -> Result<(), String> {
    let kind = match style { "screws" => Kind::Screws, "rivets" => Kind::Rivets, "bolts" => Kind::Bolts, "none" => return Ok(()), _ => return Err(format!("fix {style} is not known; fixes are {FIXES}")) };
    let (lo, hi) = bounds(parts);
    let (w, d, h) = (hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    // where the fixings go, and the plate they go through
    let (spots, plate_t) = if flat {
        let t = h;
        let dia = size(kind, t, w.min(d));
        let inset = 1.6 * dia;
        if w < 4.0 * dia || d < 4.0 * dia { return Err(format!("it is too small for {style}: {w:.0} x {d:.0} mm, {style} of {dia:.1} mm need at least {:.0} x {:.0}", 4.0 * dia, 4.0 * dia)); }
        // a fixing near each corner; more only along an edge longer than the pitch (a hatch, a long skin)
        let pitch = match kind { Kind::Rivets => 160.0, _ => 260.0 };
        let mut s = vec![];
        let (ax, ay) = (w / 2.0 - inset, d / 2.0 - inset);
        let along = |half: f64| ((2.0 * half / pitch).floor() as usize).max(1);
        let (nx, ny) = (along(ax), along(ay));
        for i in 0..=nx { let x = -ax + 2.0 * ax * i as f64 / nx as f64; s.push([mid[0] + x, mid[1] - ay]); s.push([mid[0] + x, mid[1] + ay]); }
        for j in 1..ny { let y = -ay + 2.0 * ay * j as f64 / ny as f64; s.push([mid[0] - ax, mid[1] + y]); s.push([mid[0] + ax, mid[1] + y]); }
        (s, t)
    } else {
        // two lugs at the foot, at the ends of the long side
        let t = (0.08 * h.min(w.min(d))).clamp(2.0, 10.0);
        let dia = size(kind, t, 1e9);
        let (lx, ly) = (3.2 * dia, 2.6 * dia);
        let along_x = w >= d;
        let mut s = vec![];
        for sgn in [-1.0, 1.0] {
            let (c, sz) = if along_x { ([mid[0] + sgn * (w / 2.0 + ly / 2.0 - 0.4 * dia), mid[1]], [ly, lx]) } else { ([mid[0], mid[1] + sgn * (d / 2.0 + ly / 2.0 - 0.4 * dia)], [lx, ly]) };
            let lug = Part::loft("mount_lug", FITTING, &[(cut_rect(sz[0], sz[1], 0.25 * dia), lo[2]), (cut_rect(sz[0], sz[1], 0.25 * dia), lo[2] + 0.8 * t), (inset(sz[0], sz[1], 0.25 * dia, 0.2 * t), lo[2] + t)]);
            let lug = Part { v: lug.v.iter().map(|v| [v[0] + c[0], v[1] + c[1], v[2]]).collect(), ..lug };
            parts.push(lug);
            let off = if along_x { [sgn * 0.3 * dia, 0.0] } else { [0.0, sgn * 0.3 * dia] };
            s.push([c[0] + off[0], c[1] + off[1]]);
        }
        (s, t)
    };
    let dia = size(kind, plate_t, if flat { w.min(d) } else { 1e9 });
    let r = dia / 2.0;
    let (mut heads, mut holes) = (vec![], vec![]);
    let up = [0.0, 0.0, 1.0];
    for (i, p) in spots.iter().enumerate() {
        // the surface under the spot: the drilled part, or a lug; a spot in a cut or round corner moves in until it has a full head of material round it
        let top = |x: f64, y: f64| { let from = [x, y, hi[2] + 10.0]; parts.iter().filter_map(|q| q.shoot(from, [0.0, 0.0, -1.0]).map(|h| from[2] - h.0)).fold(f64::MIN, f64::max) };
        let ring = |x: f64, y: f64| { let z = top(x, y); z > f64::MIN && (!flat || (0..8).all(|k| { let a = k as f64 * std::f64::consts::FRAC_PI_4; (top(x + 1.2 * dia * a.cos(), y + 1.2 * dia * a.sin()) - z).abs() < 0.05 * dia + 0.01 })) };
        let Some(q) = (0..12).map(|k| { let t = k as f64 / 12.0; [p[0] + (mid[0] - p[0]) * t * 0.5, p[1] + (mid[1] - p[1]) * t * 0.5] }).find(|q| ring(q[0], q[1])) else { continue };
        let z = top(q[0], q[1]);
        let f = Frame::at([q[0], q[1], z], up);
        match kind {
            Kind::Screws => {
                let (hr, cb) = (0.85 * dia, 0.35 * dia);                   // head radius, counterbore depth
                holes.push(Part::rod("hole", FITTING, f, 1.12 * hr, -cb, 2.0, 32));
                heads.push(Part::ring(&format!("mount_screw{i}"), SCREW, f, &[(0.3 * hr, -cb - 0.2), (hr, -cb - 0.2), (hr, -cb + 0.6 * dia), (0.88 * hr, -cb + 0.72 * dia), (0.5 * hr, -cb + 0.72 * dia), (0.42 * hr, -cb + 0.35 * dia), (0.3 * hr, -cb + 0.35 * dia)], 24));
            }
            Kind::Rivets => {
                heads.push(Part::ring(&format!("mount_rivet{i}"), RIVET, f, &[(0.08 * dia, -0.15 * dia), (0.95 * dia, -0.15 * dia), (0.95 * dia, 0.05 * dia), (0.75 * dia, 0.35 * dia), (0.4 * dia, 0.5 * dia), (0.08 * dia, 0.54 * dia)], 20));
            }
            Kind::Bolts => {
                holes.push(Part::rod("hole", FITTING, f, 1.05 * r, -plate_t - 1.0, 1.0, 20));
                heads.push(Part::ring(&format!("mount_washer{i}"), ZINC, f, &[(1.05 * r, -0.1), (2.0 * r, -0.1), (2.0 * r, 0.18 * dia), (1.05 * r, 0.18 * dia)], 28));
                heads.push(Part::ring(&format!("mount_nut{i}"), ZINC, f, &[(r, 0.18 * dia), (1.8 * r, 0.18 * dia), (1.8 * r, 0.95 * dia), (r, 0.95 * dia)], 6));
                heads.push(Part::ring(&format!("mount_bolt{i}"), ZINC, f, &[(0.05 * r, -plate_t), (r, -plate_t), (r, 1.25 * dia), (0.8 * r, 1.45 * dia), (0.05 * r, 1.45 * dia)], 16));
            }
        }
    }
    if heads.is_empty() { return Err(format!("there is no surface on it to {style}")); }
    if !holes.is_empty() {
        // drill every part a hole touches (the item itself, or its lugs)
        for q in parts.iter_mut() {
            let (a, b) = q.bounds();
            let near: Vec<Part> = holes.iter().filter(|c| { let (x, y) = c.bounds(); (0..3).all(|k| x[k] <= b[k] && y[k] >= a[k]) }).cloned().collect();
            if !near.is_empty() { *q = csg::cut(q, &near)?; }
        }
    }
    parts.extend(heads);
    Ok(())
}

/// Fixing diameter from the thickness it goes through, mm.
fn size(kind: Kind, t: f64, short: f64) -> f64 {
    let d = match kind { Kind::Rivets => (0.6 * t).clamp(2.5, 8.0), _ => (0.8 * t).clamp(3.0, 12.0) };
    d.min(short / 6.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plate() -> Vec<Part> { vec![Part::loft("plate", FITTING, &[(cut_rect(200.0, 120.0, 10.0), 0.0), (cut_rect(200.0, 120.0, 10.0), 6.0)])] }
    #[test]
    fn every_fix_makes_closed_parts_and_drills_the_plate() {
        for s in ["screws", "rivets", "bolts"] {
            let mut p = plate();
            let v0 = p[0].volume();
            fix(s, &mut p, true).unwrap();
            assert!(p.iter().all(|q| q.faults().is_empty()), "{s}");
            assert!(p.len() > 4, "{s}: {}", p.len());
            if s != "rivets" { assert!(p[0].volume() < v0, "{s} drills"); }
        }
        let mut knob = vec![Part::rod("knob", FITTING, Frame::at([0.0; 3], [0.0, 0.0, 1.0]), 30.0, 0.0, 40.0, 32)];
        fix("bolts", &mut knob, false).unwrap();
        assert!(knob.iter().filter(|q| q.name == "mount_lug").count() == 2 && knob.iter().all(|q| q.faults().is_empty()));
        assert!(fix("glue", &mut plate(), true).unwrap_err().contains("screws"));
    }
}
