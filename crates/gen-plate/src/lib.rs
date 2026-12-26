//! A flat slab with cut corners and bevelled edges, lying on z = 0 and centred. With `slots` its top carries raised bars, which makes a vent or a grille.
use serde::Deserialize;
use serde_json::{json, Value};
use shape::*;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// Width and height, mm.
    pub size: [f64; 2],
    pub thickness: f64,
    /// How much of each corner is cut off at 45 degrees, mm.
    #[serde(default)]
    pub corner: f64,
    /// Bevel along the top edges, mm. Default 12 % of the thickness.
    #[serde(default)]
    pub bevel: Option<f64>,
    /// Raised bars across the top: a vent.
    #[serde(default)]
    pub bars: usize,
}

pub fn make(s: &Spec) -> Result<Made, Vec<String>> {
    let ([x, y], t) = (s.size, s.thickness);
    let m = x.min(y);
    let mut bad = vec![];
    if !(0.5..=20000.0).contains(&x) || !(0.5..=20000.0).contains(&y) || !(0.1..=20000.0).contains(&t) { bad.push("size must be 0.5 to 20000 mm and thickness 0.1 to 20000 mm".to_string()); return Err(bad); }
    if s.corner < 0.0 || s.corner > 0.49 * m { bad.push(format!("corner {} must be between 0 and {:.2} for this size", s.corner, 0.49 * m)); }
    let most = (0.45 * t).min(0.2 * m);
    let b = s.bevel.unwrap_or((0.12 * t).min(0.1 * m));
    if b < 0.0 || b > most { bad.push(format!("bevel {b} must be between 0 and {most:.2} (0.45 x thickness, 0.2 x the short side)")); }
    if s.bars > 200 { bad.push("bars: at most 200".into()); }
    if !bad.is_empty() { return Err(bad); }
    let c = s.corner.max(0.6 * b);
    let b = b.max(1e-3 * t);
    let mut parts = vec![Part::loft("plate", Material::new("M_Panel", [0.08, 0.08, 0.1], 0.9, 0.4), &[(cut_rect(x, y, c), 0.0), (cut_rect(x, y, c), t - b), (inset(x, y, c, b), t)])];
    let pitch = 0.8 * y / s.bars.max(1) as f64;
    for k in 0..s.bars {
        let (w, h) = (0.82 * x, 0.5 * pitch);
        let o = |d: f64| inset(w, h, 0.2 * h, d).into_iter().map(|q| [q[0], q[1] + (k as f64 + 0.5 - s.bars as f64 / 2.0) * pitch]).collect::<Vec<_>>();
        let up = (0.5 * h).min(0.6 * t).max(0.2);
        parts.push(Part::loft(&format!("bar{k}"), FITTING, &[(o(0.0), 0.6 * t), (o(0.0), t + 0.6 * up), (o(0.25 * up.min(0.4 * h)), t + up)]));
    }
    let mut sites = vec![];
    if s.bars == 0 { sites.push(Site::new("top", [0.0, 0.0, 1.0], [0.0, 0.0, t], [x - 2.0 * b, y - 2.0 * b])); }
    let h = t - b;
    if h >= 6.0 {
        for (n, d, m, w) in [("left", [-1.0, 0.0, 0.0], [-x / 2.0, 0.0, h / 2.0], y), ("right", [1.0, 0.0, 0.0], [x / 2.0, 0.0, h / 2.0], y), ("lower", [0.0, -1.0, 0.0], [0.0, -y / 2.0, h / 2.0], x), ("upper", [0.0, 1.0, 0.0], [0.0, y / 2.0, h / 2.0], x)] {
            if w - 2.0 * c > 2.0 { sites.push(Site::new(n, d, m, [w - 2.0 * c, h])); }
        }
    }
    Ok(finish(parts, vec![], vec![])?.with(sites))
}
pub fn help() -> Value {
    json!({"name": "plate", "role": "primitive", "makes": "a slab with cut corners and a bevel: panel, housing, button, screen; with bars a vent", "units": "mm; lies on z = 0, centred", "fields": {
        "size": "[width, height] (needed)", "thickness": "(needed)", "corner": "45 degree corner cut, up to 0.49 x the short side", "bevel": "top edge bevel, default 0.12 x thickness", "bars": "number of raised bars over the whole top; such a vent has no top to build on, so make a housing plain and put a small vent plate on it"},
        "example": {"size": [120, 60], "thickness": 6, "corner": 10, "bars": 6}})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn volume_is_right_and_vents_are_closed() {
        let m = make(&Spec { size: [100.0, 50.0], thickness: 10.0, corner: 10.0, bevel: Some(0.0), bars: 5 }).ok().unwrap();
        assert!((m.parts[0].volume() - (5000.0 - 200.0) * 10.0).abs() < 40.0, "{}", m.parts[0].volume());
        assert!(make(&Spec { size: [100.0, 50.0], thickness: 10.0, corner: 40.0, bevel: None, bars: 0 }).is_err());
    }
}
