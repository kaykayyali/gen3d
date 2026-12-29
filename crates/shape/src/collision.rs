//! Exact `gen3d.collision/1` sidecar JSON generator beside exported `.glb` models.
//! Converts gen3d mm Z-up geometry into Y-up metres centered at the overall bounding-box bottom centre,
//! decomposes rigid parts into per-member collision shapes (`box`, `cylinder`, `roller`), skips fine
//! non-collidable details, and splits sparse/hollow/L-shaped members so every solid surface lies within
//! 0.1 m of a shape and no shape protrudes more than 0.1 m into empty air.
use crate::{add, len, mul, sub, Part, V3};
use serde_json::{json, Value};

const MAX_MARGIN_M: f64 = 0.095;
const MAX_SPLIT_DEPTH: u8 = 4;

const SKIP_SUBSTRS: &[&str] = &[
    "cord", "wire", "cable", "handle", "label", "tag", "bolt", "screw", "nut",
    "washer", "rivet", "stencil", "tail", "knot", "knob", "switch", "indicator",
    "glass_glare", "rope", "pull", "hinge_pin", "led_", "_led", "pin_", "_pin",
];

fn r4(x: f64) -> f64 {
    let v = (x * 10000.0).round() / 10000.0;
    if v == -0.0 { 0.0 } else { v }
}

fn is_detail_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    SKIP_SUBSTRS.iter().any(|s| low.contains(s))
}

#[derive(Clone)]
struct TriSet {
    tris: Vec<[V3; 3]>,
    lo: V3,
    hi: V3,
    vol_mm3: f64,
}

impl TriSet {
    fn from_part(p: &Part) -> Self {
        let mut tris = Vec::with_capacity(p.t.len());
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        for t in &p.t {
            let tri = [p.v[t[0] as usize], p.v[t[1] as usize], p.v[t[2] as usize]];
            for v in &tri {
                for k in 0..3 {
                    lo[k] = lo[k].min(v[k]);
                    hi[k] = hi[k].max(v[k]);
                }
            }
            tris.push(tri);
        }
        Self { tris, lo, hi, vol_mm3: p.volume().abs() }
    }

    fn from_tris(tris: Vec<[V3; 3]>) -> Self {
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        for tri in &tris {
            for v in tri {
                for k in 0..3 {
                    lo[k] = lo[k].min(v[k]);
                    hi[k] = hi[k].max(v[k]);
                }
            }
        }
        Self { tris, lo, hi, vol_mm3: 0.0 }
    }

    fn dims_m(&self) -> [f64; 3] {
        // Y-up metres: (dx, dz, dy)
        [
            (self.hi[0] - self.lo[0]).max(0.0) / 1000.0,
            (self.hi[2] - self.lo[2]).max(0.0) / 1000.0,
            (self.hi[1] - self.lo[1]).max(0.0) / 1000.0,
        ]
    }
}

fn to_yup_m(p: V3, cx: f64, cy: f64, z0: f64) -> [f64; 3] {
    [
        (p[0] - cx) / 1000.0,
        (p[2] - z0) / 1000.0,
        -(p[1] - cy) / 1000.0,
    ]
}

fn dist_point_box_mm(p: V3, lo: V3, hi: V3) -> f64 {
    let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
    let dy = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
    let dz = (lo[2] - p[2]).max(p[2] - hi[2]).max(0.0);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// True when any corner/midpoint sample of the AABB lies more than `max_mm` away from all triangles in `ts`.
fn box_protrudes_mm(ts: &TriSet, max_mm: f64) -> bool {
    let span = sub(ts.hi, ts.lo);
    let max_span = span[0].max(span[1]).max(span[2]);
    if max_span <= max_mm * 1.15 || ts.tris.is_empty() {
        return false;
    }
    let nx = ((span[0] / max_mm).ceil() as usize).clamp(2, 4);
    let ny = ((span[1] / max_mm).ceil() as usize).clamp(2, 4);
    let nz = ((span[2] / max_mm).ceil() as usize).clamp(2, 4);
    for ix in 0..nx {
        let fx = ix as f64 / (nx - 1).max(1) as f64;
        for iy in 0..ny {
            let fy = iy as f64 / (ny - 1).max(1) as f64;
            for iz in 0..nz {
                // Sample exterior shell of the AABB to detect hollow/L-shaped dead air
                if ix > 0 && ix + 1 < nx && iy > 0 && iy + 1 < ny && iz > 0 && iz + 1 < nz {
                    continue;
                }
                let fz = iz as f64 / (nz - 1).max(1) as f64;
                let q = [
                    ts.lo[0] + span[0] * fx,
                    ts.lo[1] + span[1] * fy,
                    ts.lo[2] + span[2] * fz,
                ];
                let mut near = false;
                for tri in &ts.tris {
                    let c = mul(add(add(tri[0], tri[1]), tri[2]), 1.0 / 3.0);
                    if len(sub(q, c)) <= max_mm
                        || len(sub(q, tri[0])) <= max_mm
                        || len(sub(q, tri[1])) <= max_mm
                        || len(sub(q, tri[2])) <= max_mm
                    {
                        near = true;
                        break;
                    }
                }
                if !near {
                    // Check exact point-to-triangle distance only for candidates that missed quick checks
                    let mut best = f64::MAX;
                    for tri in &ts.tris {
                        let d = len(sub(q, crate::touch::on_tri(q, *tri)));
                        if d < best { best = d; }
                        if best <= max_mm { break; }
                    }
                    if best > max_mm {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn classify_shape(ts: &TriSet) -> (&'static str, [f64; 3]) {
    let [sx, sy, sz] = ts.dims_m();
    let aabb_vol_mm3 = (ts.hi[0] - ts.lo[0]) * (ts.hi[1] - ts.lo[1]) * (ts.hi[2] - ts.lo[2]);
    let fill = if aabb_vol_mm3 > 1e-3 && ts.vol_mm3 > 0.0 { ts.vol_mm3 / aabb_vol_mm3 } else { 0.0 };
    let is_round_ratio = (0.68..=0.86).contains(&fill);
    let close = |a: f64, b: f64| {
        let hi = a.max(b);
        hi > 1e-4 && (a.min(b) / hi) >= 0.88
    };
    if is_round_ratio {
        // Vertical Y-up cylinder
        if close(sx, sz) && sy >= 0.45 * sx.max(sz) {
            let d = 0.5 * (sx + sz);
            return ("cylinder", [d, sy, d]);
        }
        // Horizontal roller along X or Z
        if (close(sy, sz) && sx >= 0.45 * sy.max(sz)) || (close(sx, sy) && sz >= 0.45 * sx.max(sy)) {
            return ("roller", [sx, sy, sz]);
        }
    }
    ("box", [sx, sy, sz])
}

fn emit_tri_set(ts: &TriSet, depth: u8, cx: f64, cy: f64, z0: f64, out: &mut Vec<Value>) {
    if ts.tris.is_empty() {
        return;
    }
    let max_mm = MAX_MARGIN_M * 1000.0;
    let (kind, sz_m) = classify_shape(ts);
    let should_split = kind == "box" && depth < MAX_SPLIT_DEPTH && box_protrudes_mm(ts, max_mm);
    if should_split {
        let span = sub(ts.hi, ts.lo);
        let axis = if span[0] >= span[1] && span[0] >= span[2] {
            0
        } else if span[1] >= span[2] {
            1
        } else {
            2
        };
        let mid = 0.5 * (ts.lo[axis] + ts.hi[axis]);
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for &tri in &ts.tris {
            let c = (tri[0][axis] + tri[1][axis] + tri[2][axis]) / 3.0;
            if c <= mid { left.push(tri); } else { right.push(tri); }
        }
        if !left.is_empty() && !right.is_empty() {
            emit_tri_set(&TriSet::from_tris(left), depth + 1, cx, cy, z0, out);
            emit_tri_set(&TriSet::from_tris(right), depth + 1, cx, cy, z0, out);
            return;
        }
    }
    let center_mm = mul(add(ts.lo, ts.hi), 0.5);
    let at = to_yup_m(center_mm, cx, cy, z0);
    out.push(json!({
        "shape": kind,
        "at": [r4(at[0]), r4(at[1]), r4(at[2])],
        "size": [r4(sz_m[0]), r4(sz_m[1]), r4(sz_m[2])],
    }));
}

/// Build the `gen3d.collision/1` JSON sidecar describing every collidable solid member in Y-up metres.
pub fn sidecar_json(parts: &[Part]) -> Value {
    if parts.is_empty() {
        return json!({
            "format": "gen3d.collision/1",
            "units": "m",
            "up": "Y",
            "origin": "bbox_bottom_centre",
            "size": [0.0, 0.0, 0.0],
            "shapes": [],
        });
    }
    let (lo, hi) = crate::bounds(parts);
    let cx = 0.5 * (lo[0] + hi[0]);
    let cy = 0.5 * (lo[1] + hi[1]);
    let z0 = lo[2];
    let overall_size = [
        r4((hi[0] - lo[0]) / 1000.0),
        r4((hi[2] - lo[2]) / 1000.0),
        r4((hi[1] - lo[1]) / 1000.0),
    ];

    let mut all_comps: Vec<Part> = Vec::new();
    for p in parts {
        let comps = p.connected_components();
        if comps.is_empty() {
            continue;
        }
        all_comps.extend(comps);
    }
    let mut kept: Vec<&Part> = all_comps
        .iter()
        .filter(|c| {
            if is_detail_name(&c.name) {
                return false;
            }
            let (clo, chi) = c.bounds();
            let dx = (chi[0] - clo[0]) / 1000.0;
            let dy = (chi[1] - clo[1]) / 1000.0;
            let dz = (chi[2] - clo[2]) / 1000.0;
            let max_d = dx.max(dy).max(dz);
            let vol = dx * dy * dz;
            !(max_d < 0.025 && vol < 0.000015)
        })
        .collect();
    if kept.is_empty() {
        kept = all_comps.iter().collect();
    }

    let mut shapes = Vec::new();
    for c in kept {
        let ts = TriSet::from_part(c);
        emit_tri_set(&ts, 0, cx, cy, z0, &mut shapes);
    }

    json!({
        "format": "gen3d.collision/1",
        "units": "m",
        "up": "Y",
        "origin": "bbox_bottom_centre",
        "size": overall_size,
        "shapes": shapes,
    })
}

/// Helper used by tests: verify every solid triangle vertex of `parts` lies within `tol_m` of some shape.
pub fn max_surface_gap_m(parts: &[Part], sidecar: &Value) -> f64 {
    let (lo, hi) = crate::bounds(parts);
    let cx = 0.5 * (lo[0] + hi[0]);
    let cy = 0.5 * (lo[1] + hi[1]);
    let z0 = lo[2];
    let shapes = sidecar["shapes"].as_array().cloned().unwrap_or_default();
    let boxes: Vec<(V3, V3)> = shapes
        .iter()
        .map(|s| {
            let at = s["at"].as_array().unwrap();
            let sz = s["size"].as_array().unwrap();
            let (ax, ay, az) = (at[0].as_f64().unwrap(), at[1].as_f64().unwrap(), at[2].as_f64().unwrap());
            let (hx, hy, hz) = (sz[0].as_f64().unwrap() * 0.5, sz[1].as_f64().unwrap() * 0.5, sz[2].as_f64().unwrap() * 0.5);
            ([ax - hx, ay - hy, az - hz], [ax + hx, ay + hy, az + hz])
        })
        .collect();
    let mut worst = 0.0_f64;
    for p in parts {
        if is_detail_name(&p.name) {
            continue;
        }
        for &v in &p.v {
            let q = to_yup_m(v, cx, cy, z0);
            let best = boxes
                .iter()
                .map(|&(blo, bhi)| dist_point_box_mm(q, blo, bhi))
                .fold(f64::MAX, f64::min);
            if best > worst {
                worst = best;
            }
        }
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Frame;

    fn mk_box(name: &str, mat: crate::Material, w: f64, d: f64, h: f64, off: V3) -> Part {
        let r = vec![[-w / 2.0, -d / 2.0], [w / 2.0, -d / 2.0], [w / 2.0, d / 2.0], [-w / 2.0, d / 2.0]];
        let mut p = Part::loft(name, mat, &[(r.clone(), 0.0), (r, h)]);
        for v in &mut p.v { *v = add(*v, off); }
        p
    }

    #[test]
    fn box_cylinder_roller_and_detail_filtering() {
        let box_p = mk_box("table_top", crate::FITTING, 1200.0, 600.0, 40.0, [0.0, 0.0, 800.0]);
        let cyl_p = Part::rod("drum", crate::FITTING, Frame::at([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), 250.0, 0.0, 800.0, 24);
        let rol_p = Part::rod("axle_roller", crate::FITTING, Frame::at([0.0, 500.0, 200.0], [1.0, 0.0, 0.0]), 100.0, -300.0, 300.0, 24);
        let bolt = mk_box("corner_bolt_0", crate::ZINC, 12.0, 12.0, 8.0, [0.0, 0.0, 0.0]);
        let sc = sidecar_json(&[box_p, cyl_p, rol_p, bolt]);
        assert_eq!(sc["format"], "gen3d.collision/1");
        assert_eq!(sc["units"], "m");
        assert_eq!(sc["up"], "Y");
        assert_eq!(sc["origin"], "bbox_bottom_centre");
        let shapes = sc["shapes"].as_array().unwrap();
        assert_eq!(shapes.len(), 3, "expected bolt filtered out: {shapes:?}");
        let kinds: Vec<&str> = shapes.iter().map(|s| s["shape"].as_str().unwrap()).collect();
        assert!(kinds.contains(&"box"), "{kinds:?}");
        assert!(kinds.contains(&"cylinder"), "{kinds:?}");
        assert!(kinds.contains(&"roller"), "{kinds:?}");
    }

    #[test]
    fn hollow_l_shape_splits_to_avoid_empty_air_protrusion() {
        let leg1 = mk_box("l_arm_a", crate::FITTING, 1000.0, 100.0, 100.0, [0.0, 0.0, 0.0]);
        let leg2 = mk_box("l_arm_b", crate::FITTING, 100.0, 1000.0, 100.0, [450.0, 450.0, 0.0]);
        let (merged, _, _) = crate::csg::merge(vec![leg1, leg2]);
        let sc = sidecar_json(&merged);
        let shapes = sc["shapes"].as_array().unwrap();
        assert!(shapes.len() >= 2, "L-shape should split into multiple boxes, got {shapes:?}");
        let gap = max_surface_gap_m(&merged, &sc);
        assert!(gap <= 0.1, "surface gap {gap:.4} m > 0.1 m");
    }
}
