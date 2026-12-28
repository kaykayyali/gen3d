//! Anything turned about the z axis from an outline of [radius, height] points. Teeth make it a gear, a rotor or a knurled knob.
use serde::Deserialize;
use serde_json::{json, Value};
use shape::*;
use std::f64::consts::TAU;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// [radius, height] from bottom to top. Repeat the first point at the end for a ring with a hole.
    pub outline: Vec<[f64; 2]>,
    /// Teeth or knurls on every point further out than `teeth_from`.
    #[serde(default)]
    pub teeth: usize,
    /// Tooth depth, mm.
    #[serde(default)]
    pub depth: f64,
    #[serde(default)]
    pub teeth_from: f64,
    #[serde(default)]
    pub sides: Option<usize>,
}

pub fn make(s: &Spec) -> Result<Made, Vec<String>> {
    let mut o = s.outline.clone();
    let mut bad = vec![];
    if o.len() < 2 { return Err(vec!["outline needs at least two [radius, height] points".into()]); }
    let closed = o.len() > 3 && o[0] == o[o.len() - 1];
    if closed { o.pop(); }
    let top = o.iter().map(|p| p[0]).fold(0.0, f64::max);
    // a closed outline that touches the axis is a solid piece written round to its start: start and end it on the axis
    let on_axis = o.iter().position(|p| p[0].abs() < 1e-3 * top);
    let ring = closed && on_axis.is_none();
    if let (true, Some(k)) = (closed, on_axis) {
        let after = (k + 1) % o.len();
        let k = if o[after][0].abs() < 1e-3 * top { after } else { k };
        o.rotate_left(k);
    }
    for i in 1..o.len() { if (o[i][0] - o[i - 1][0]).hypot(o[i][1] - o[i - 1][1]) < 1e-4 * top { bad.push(format!("outline points {} and {i} are the same", i - 1)); } }
    let inner = if ring { &o[..] } else { &o[1..o.len() - 1] };
    if inner.iter().any(|p| p[0] < 1e-3 * top) || o.iter().any(|p| p[0] < 0.0) { bad.push("radius must be above 0, except at the first and last point of a solid piece".into()); }
    let depth = if s.teeth > 0 && s.depth == 0.0 { 0.06 * top } else { s.depth };
    if s.teeth > 0 && !(depth > 0.0 && depth < 0.8 * top) { bad.push(format!("depth {} must be above 0 and below {:.1}", depth, 0.8 * top)); }
    if s.teeth > 400 { bad.push("teeth: at most 400".into()); }
    let sides = s.sides.unwrap_or(48);
    if !(3..=512).contains(&sides) { bad.push("sides must be between 3 and 512".into()); }
    if !bad.is_empty() { return Err(bad); }
    // four corners per tooth, so that tops and gaps are straight
    let ang: Vec<(f64, bool)> = if s.teeth > 0 {
        (0..s.teeth).flat_map(|k| [(0.0, false), (0.42, false), (0.5, true), (0.92, true)].map(|(f, low)| ((k as f64 + f) / s.teeth as f64 * TAU, low))).collect()
    } else { (0..sides).map(|k| (TAU * k as f64 / sides as f64, false)).collect() };
    let round = |r: f64| ang.iter().map(|&(a, low)| { let q = if low && r > s.teeth_from && r - depth > 0.02 * top { r - depth } else { r }; [q * a.cos(), q * a.sin()] }).collect::<Vec<_>>();
    let mat = Material::new("M_Turned_Metal", [0.3, 0.3, 0.34], 1.0, 0.35);
    let part = if ring { Part::hoop("turned", mat, &o.iter().map(|p| (round(p[0]), p[1])).collect::<Vec<_>>()) } else {
        // an end point on the axis becomes the flat or pointed end itself
        let n = o.len();
        let eps = 2e-3 * top;
        for i in [0, n - 1] { if o[i][0] < eps { o[i][0] = eps; } }
        Part::loft("turned", mat, &o.iter().map(|p| (round(p[0]), p[1])).collect::<Vec<_>>())
    };
    // a flat top is a place for the next thing
    let n = o.len();
    let flat = if ring { None } else if n > 2 && (o[n - 1][1] - o[n - 2][1]).abs() < 1e-6 { Some((o[n - 2][0], o[n - 1][1])) } else if o[n - 1][0] > 3e-3 * top { Some((o[n - 1][0], o[n - 1][1])) } else { None };
    let sites = flat.map(|(r, h)| Site::new("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [1.41 * r, 1.41 * r])).into_iter().collect();
    Ok(finish(vec![part], vec![], vec![])?.with(sites))
}
pub fn help() -> Value {
    json!({"name": "turned", "role": "primitive", "makes": "anything round about an axis: rotor, gear, dial, motor, ring, post, dome, orb", "units": "mm; the axis is z", "fields": {
        "outline": "[[radius, height], ...] from bottom to top (needed); repeat the first point at the end for a ring with a hole", "teeth": "number of teeth or knurls", "depth": "tooth depth",
        "teeth_from": "only points with a larger radius get teeth", "sides": "3 to 512, default 48; 6 makes a hexagon"},
        "example": {"outline": [[0, 0], [30, 0], [30, 12], [10, 12], [10, 20], [0, 20]], "teeth": 24, "depth": 3, "teeth_from": 20}})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn solids_rings_and_gears_are_closed() {
        let m = |o: Vec<[f64; 2]>, teeth, depth| make(&Spec { outline: o, teeth, depth, teeth_from: 8.0, sides: Some(256) }).ok().unwrap();
        let v = m(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [0.0, 5.0]], 0, 0.0).parts[0].volume();
        assert!((v / (std::f64::consts::PI * 500.0) - 1.0).abs() < 0.002, "{v}");
        let v = m(vec![[5.0, 0.0], [10.0, 0.0], [10.0, 5.0], [5.0, 5.0], [5.0, 0.0]], 0, 0.0).parts[0].volume();
        assert!((v / (std::f64::consts::PI * 375.0) - 1.0).abs() < 0.002, "{v}");
        m(vec![[0.0, 0.0], [30.0, 0.0], [30.0, 12.0], [10.0, 12.0], [10.0, 20.0], [0.0, 20.0]], 24, 3.0);
        m(vec![[5.0, 0.0], [10.0, 0.0], [10.0, 5.0], [5.0, 5.0], [5.0, 0.0]], 12, 1.0);
    }
}
