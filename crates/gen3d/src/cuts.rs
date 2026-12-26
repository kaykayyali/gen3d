//! Cuts: shapes taken out of the item they are placed on, with the boolean core. A recess (a pocket with a bevelled lip and a floor site that
//! other items can go on), a hole (round, through or blind, with a flange ring), a vent (a row of rounded slots) and a groove (a seam round a
//! panel). Made lying on z = 0 = the host's surface, going into -z. Parts named cutter_ are taken out of the host; the rest stay as parts.
use serde::Deserialize;
use serde_json::{json, Value};
use shape::*;
use std::f64::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub shape: String,
    /// [width, height] mm; set by fill from the cell.
    pub size: [f64; 2],
    #[serde(default)]
    pub depth: Option<f64>,
    #[serde(default)]
    pub corner: Option<f64>,
    /// vent: how many slots.
    #[serde(default)]
    pub count: Option<usize>,
    /// groove: how wide the seam is.
    #[serde(default)]
    pub width: Option<f64>,
    /// hole: a flange ring round it (default true).
    #[serde(default)]
    pub lip: Option<bool>,
}
pub const SHAPES: [&str; 4] = ["recess", "hole", "vent", "groove"];
const ABOVE: f64 = 8.0; // cutters stand this far out of the surface, so that a curved wall is cut cleanly
const LIP: Material = Material::new("M_Cut_Lip", [0.5, 0.51, 0.53], 1.0, 0.35);

/// A rounded rectangle, centred, counter-clockwise, 6 points a corner.
pub fn round_rect(w: f64, h: f64, r: f64) -> Vec<[f64; 2]> {
    let r = r.clamp(0.01, 0.4999 * w.min(h));
    let c = [(w / 2.0 - r, h / 2.0 - r, 0.0), (-w / 2.0 + r, h / 2.0 - r, FRAC_PI_2), (-w / 2.0 + r, -h / 2.0 + r, 2.0 * FRAC_PI_2), (w / 2.0 - r, -h / 2.0 + r, 3.0 * FRAC_PI_2)];
    let n = quality::steps(5, r, FRAC_PI_2);
    c.iter().flat_map(|&(x, y, a0)| (0..=n).map(move |k| { let a = a0 + FRAC_PI_2 * k as f64 / n as f64; [x + r * a.cos(), y + r * a.sin()] })).collect()
}
fn grow(o: &[[f64; 2]], w: f64, h: f64, d: f64) -> Vec<[f64; 2]> { o.iter().map(|p| [p[0] * (w + 2.0 * d) / w, p[1] * (h + 2.0 * d) / h]).collect() }

pub fn make(s: &Spec) -> Result<Made, Vec<String>> {
    let [w, h] = s.size;
    let mut bad = vec![];
    if !SHAPES.contains(&s.shape.as_str()) { bad.push(format!("shape {} is not known; cuts are {}", s.shape, SHAPES.join(", "))); }
    if !(4.0..=3000.0).contains(&w) || !(4.0..=3000.0).contains(&h) { bad.push("size must be 4 to 3000 mm".into()); }
    if !bad.is_empty() { return Err(bad); }
    let short = w.min(h);
    let mut parts = vec![];
    let mut sites = vec![];
    match s.shape.as_str() {
        "recess" => {
            let d = s.depth.unwrap_or((0.06 * short).clamp(3.0, 30.0));
            let r = s.corner.unwrap_or(0.12 * short);
            let bev = (0.35 * d).min(0.1 * short);                 // the lip is bevelled at 45 degrees
            let o = round_rect(w - 2.0 * bev, h - 2.0 * bev, r);
            parts.push(Part::loft("cutter_recess", LIP, &[(o.clone(), -d), (o.clone(), -bev), (grow(&o, w - 2.0 * bev, h - 2.0 * bev, bev), 0.0), (grow(&o, w - 2.0 * bev, h - 2.0 * bev, bev + ABOVE), ABOVE)]));
            sites.push(Site { name: "floor".into(), at: Xf::shift([0.0, 0.0, -d]), size: [w - 2.0 * bev, h - 2.0 * bev], taken: vec![] });
        }
        "hole" => {
            let r = short / 2.0;
            let d = s.depth.unwrap_or(4.0 * r);
            let lip = s.lip.unwrap_or(true);
            let f = Frame { o: [0.0; 3], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0] };
            let hr = if lip { 0.78 * r } else { r };
            parts.push(Part::ring("cutter_hole", LIP, f, &[(hr, -d), (hr, ABOVE), (0.01, ABOVE), (0.01, -d)], 40));
            if lip {
                let t = (0.12 * r).clamp(1.0, 8.0);
                parts.push(Part::ring("lip", LIP, f, &[(hr - 0.3, -2.0 * t), (hr + 0.05, -2.0 * t), (hr + 0.05, -0.3), (r, -0.3), (r, 0.6 * t), (0.94 * r, t), (hr + 0.2 * t, t), (hr - 0.3, 0.7 * t)], 40));
            }
        }
        "vent" => {
            let (long, across, along_x) = if w >= h { (w, h, true) } else { (h, w, false) };
            let sw = (0.06 * long).clamp(3.0, 0.35 * across);
            let n = s.count.unwrap_or(((long / (2.4 * sw)).floor() as usize).clamp(2, 40));
            if n == 0 || n as f64 * sw * 1.4 > long { return Err(vec![format!("vent: {n} slots of {sw:.0} mm do not fit in {long:.0} mm")]); }
            let d = s.depth.unwrap_or((1.5 * sw).min(25.0));
            for k in 0..n {
                let c = -long / 2.0 + long * (k as f64 + 0.5) / n as f64;
                let o: Vec<[f64; 2]> = round_rect(sw, across, 0.499 * sw).into_iter().map(|p| if along_x { [p[0] + c, p[1]] } else { [p[1], p[0] + c] }).collect();
                parts.push(Part::loft(&format!("cutter_slot{k}"), LIP, &[(o.clone(), -d), (o, ABOVE)]));
            }
        }
        "groove" => {
            let g = s.width.unwrap_or((0.012 * short).clamp(1.2, 5.0));
            let d = s.depth.unwrap_or(1.2 * g);
            let r = s.corner.unwrap_or(0.1 * short);
            let outer = round_rect(w, h, r);
            let inner = round_rect(w - 2.0 * g, h - 2.0 * g, (r - g).max(0.5));
            let a = Part::loft("cutter_groove", LIP, &[(outer.clone(), -d), (outer, ABOVE)]);
            let b = Part::loft("x", LIP, &[(inner.clone(), -d - 1.0), (inner, ABOVE + 1.0)]);
            parts.push(csg::cut(&a, &[b]).map_err(|e| vec![e])?);
            sites.push(Site { name: "panel".into(), at: Xf::ID, size: [w - 2.0 * g, h - 2.0 * g], taken: vec![] });
        }
        _ => unreachable!(),
    }
    let _ = TAU;
    Ok(finish(parts, vec![], vec![])?.with(sites))
}

pub fn help() -> Value {
    json!({"name": "cut", "role": "primitive", "makes": "a shape cut out of the item it is placed on: recess (a pocket with a bevelled lip; its floor is a site, <name>.floor), hole (round, with a flange; depth for blind), vent (a row of rounded slots), groove (a seam round a panel; inside it is a site, <name>.panel)",
        "units": "mm",
        "place it": "to: a cell, with fill; size comes from the cell", "fields": {"shape": SHAPES.join(", "), "depth": "mm into the surface", "corner": "mm", "count": "vent slots", "width": "groove width mm", "lip": "hole flange, default true"},
        "example": {"name": "bay", "gen": "cut", "spec": {"shape": "recess", "depth": 12}, "to": "body.back:2,1-2,3", "fill": 0.9}})
}
