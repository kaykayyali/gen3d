//! Exact `gen3d.collision/1` sidecar JSON generator beside exported `.glb` models.
//! Converts gen3d mm Z-up geometry into Y-up metres centered at the overall bounding-box bottom centre,
//! decomposes rigid parts into per-member collision shapes (`box`, `cylinder`, `roller`, with optional
//! intrinsic XYZ Euler `turn` degrees for oriented members), skips fine non-collidable details, and
//! splits sparse/hollow/L-shaped members so every solid surface lies within 0.1 m of a shape and no
//! shape protrudes more than 0.1 m into empty air.
use crate::{add, dot, len, mul, sub, Part, V3};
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

fn r2(x: f64) -> f64 {
    let v = (x * 100.0).round() / 100.0;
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

/// Convert intrinsic XYZ Euler angles (degrees) into a 3x3 rotation matrix `R = Rx * Ry * Rz`.
fn xyz_deg_to_mat(turn: [f64; 3]) -> [[f64; 3]; 3] {
    let (sx, cx) = turn[0].to_radians().sin_cos();
    let (sy, cy) = turn[1].to_radians().sin_cos();
    let (sz, cz) = turn[2].to_radians().sin_cos();
    [
        [cy * cz, -cy * sz, sy],
        [sx * sy * cz + cx * sz, -sx * sy * sz + cx * cz, -sx * cy],
        [-cx * sy * cz + sx * sz, cx * sy * sz + sx * cz, cx * cy],
    ]
}

/// Extract intrinsic XYZ Euler angles (degrees) from a right-handed orthonormal matrix `R` (rows).
fn rotation_matrix_to_xyz_deg(r: [[f64; 3]; 3]) -> [f64; 3] {
    let sy = r[0][2].clamp(-1.0, 1.0);
    let ry = sy.asin();
    let cy = ry.cos();
    let (rx, rz) = if cy.abs() > 1e-6 {
        ((-r[1][2]).atan2(r[2][2]), (-r[0][1]).atan2(r[0][0]))
    } else {
        (r[2][1].atan2(r[1][1]), 0.0)
    };
    let clean = |rad: f64| {
        let d = r2(rad.to_degrees());
        if d.abs() < 0.5 { 0.0 } else { d }
    };
    [clean(rx), clean(ry), clean(rz)]
}

/// Apply `R^T * v` (inverse rotation of `R`).
fn mat_t_mul_vec(r: [[f64; 3]; 3], v: V3) -> V3 {
    [
        r[0][0] * v[0] + r[1][0] * v[1] + r[2][0] * v[2],
        r[0][1] * v[0] + r[1][1] * v[1] + r[2][1] * v[2],
        r[0][2] * v[0] + r[1][2] * v[1] + r[2][2] * v[2],
    ]
}

/// Apply `R * v`.
fn mat_mul_vec(r: [[f64; 3]; 3], v: V3) -> V3 {
    [
        r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2],
        r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2],
        r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2],
    ]
}

/// Self-contained 3x3 symmetric Jacobi eigensolver returning right-handed orthonormal column axes.
fn pca_axes_yup(tris_yup: &[[V3; 3]]) -> Option<[V3; 3]> {
    let mut sum_w = 0.0;
    let mut mean = [0.0; 3];
    for tri in tris_yup {
        let e1 = sub(tri[1], tri[0]);
        let e2 = sub(tri[2], tri[0]);
        let w = len(crate::cross(e1, e2)) * 0.5;
        if w <= 1e-12 {
            continue;
        }
        let c = mul(add(add(tri[0], tri[1]), tri[2]), 1.0 / 3.0);
        mean = add(mean, mul(c, w));
        sum_w += w;
    }
    if sum_w <= 1e-12 {
        return None;
    }
    mean = mul(mean, 1.0 / sum_w);

    let mut a = [[0.0; 3]; 3];
    for tri in tris_yup {
        let e1 = sub(tri[1], tri[0]);
        let e2 = sub(tri[2], tri[0]);
        let w = len(crate::cross(e1, e2)) * 0.5;
        if w <= 1e-12 {
            continue;
        }
        let c = sub(mul(add(add(tri[0], tri[1]), tri[2]), 1.0 / 3.0), mean);
        for i in 0..3 {
            for j in 0..3 {
                a[i][j] += w * c[i] * c[j];
            }
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            a[i][j] /= sum_w;
        }
    }

    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..24 {
        let mut p = 0usize;
        let mut q = 1usize;
        let mut best = a[0][1].abs();
        if a[0][2].abs() > best {
            best = a[0][2].abs();
            p = 0;
            q = 2;
        }
        if a[1][2].abs() > best {
            best = a[1][2].abs();
            p = 1;
            q = 2;
        }
        if best < 1e-12 {
            break;
        }
        let diff = a[q][q] - a[p][p];
        let t = if diff.abs() < 1e-15 {
            1.0
        } else {
            let phi = diff / (2.0 * a[p][q]);
            let sign = if phi >= 0.0 { 1.0 } else { -1.0 };
            sign / (phi.abs() + (phi * phi + 1.0).sqrt())
        };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;

        let app = a[p][p];
        let aqq = a[q][q];
        let apq = a[p][q];
        a[p][p] = c * c * app - 2.0 * s * c * apq + s * s * aqq;
        a[q][q] = s * s * app + 2.0 * s * c * apq + c * c * aqq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for r in 0..3 {
            if r != p && r != q {
                let arp = a[r][p];
                let arq = a[r][q];
                a[r][p] = c * arp - s * arq;
                a[p][r] = a[r][p];
                a[r][q] = s * arp + c * arq;
                a[q][r] = a[r][q];
            }
        }
        for r in 0..3 {
            let vrp = v[r][p];
            let vrq = v[r][q];
            v[r][p] = c * vrp - s * vrq;
            v[r][q] = s * vrp + c * vrq;
        }
    }

    let c0 = [v[0][0], v[1][0], v[2][0]];
    let c1 = [v[0][1], v[1][1], v[2][1]];
    let mut c2 = [v[0][2], v[1][2], v[2][2]];
    let det = dot(c0, crate::cross(c1, c2));
    if det < 0.0 {
        c2 = mul(c2, -1.0);
    }
    Some([c0, c1, c2])
}

/// True when any exterior sample of the box `[lo, hi]` lies more than `max_d` away from all triangles.
fn box_protrudes(tris: &[[V3; 3]], lo: V3, hi: V3, max_d: f64) -> bool {
    let span = sub(hi, lo);
    let max_span = span[0].max(span[1]).max(span[2]);
    if max_span <= max_d * 1.15 || tris.is_empty() {
        return false;
    }
    let nx = ((span[0] / max_d).ceil() as usize).clamp(2, 4);
    let ny = ((span[1] / max_d).ceil() as usize).clamp(2, 4);
    let nz = ((span[2] / max_d).ceil() as usize).clamp(2, 4);
    for ix in 0..nx {
        let fx = ix as f64 / (nx - 1).max(1) as f64;
        for iy in 0..ny {
            let fy = iy as f64 / (ny - 1).max(1) as f64;
            for iz in 0..nz {
                if ix > 0 && ix + 1 < nx && iy > 0 && iy + 1 < ny && iz > 0 && iz + 1 < nz {
                    continue;
                }
                let fz = iz as f64 / (nz - 1).max(1) as f64;
                let q = [
                    lo[0] + span[0] * fx,
                    lo[1] + span[1] * fy,
                    lo[2] + span[2] * fz,
                ];
                let mut near = false;
                for tri in tris {
                    let c = mul(add(add(tri[0], tri[1]), tri[2]), 1.0 / 3.0);
                    if len(sub(q, c)) <= max_d
                        || len(sub(q, tri[0])) <= max_d
                        || len(sub(q, tri[1])) <= max_d
                        || len(sub(q, tri[2])) <= max_d
                    {
                        near = true;
                        break;
                    }
                }
                if !near {
                    let mut best = f64::MAX;
                    for tri in tris {
                        let d = len(sub(q, crate::touch::on_tri(q, *tri)));
                        if d < best {
                            best = d;
                        }
                        if best <= max_d {
                            break;
                        }
                    }
                    if best > max_d {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn classify_dims(sz: [f64; 3], vol_m3: f64) -> (&'static str, [f64; 3]) {
    let [sx, sy, sz_z] = sz;
    let box_vol = sx * sy * sz_z;
    let fill = if box_vol > 1e-12 && vol_m3 > 0.0 { vol_m3 / box_vol } else { 0.0 };
    let is_round_ratio = (0.68..=0.86).contains(&fill);
    let close = |a: f64, b: f64| {
        let hi = a.max(b);
        hi > 1e-4 && (a.min(b) / hi) >= 0.88
    };
    if is_round_ratio {
        if close(sx, sz_z) && sy >= 0.45 * sx.max(sz_z) {
            let d = 0.5 * (sx + sz_z);
            return ("cylinder", [d, sy, d]);
        }
        if (close(sy, sz_z) && sx >= 0.45 * sy.max(sz_z)) || (close(sx, sy) && sz_z >= 0.45 * sx.max(sy)) {
            return ("roller", [sx, sy, sz_z]);
        }
    }
    ("box", [sx, sy, sz_z])
}

/// Try fitting a tighter PCA-oriented bounding box in Y-up metres before splitting an axis-aligned box.
fn try_obb_yup(ts: &TriSet, cx: f64, cy: f64, z0: f64) -> Option<Value> {
    let tris_yup: Vec<[V3; 3]> = ts
        .tris
        .iter()
        .map(|tri| [to_yup_m(tri[0], cx, cy, z0), to_yup_m(tri[1], cx, cy, z0), to_yup_m(tri[2], cx, cy, z0)])
        .collect();
    let axes = pca_axes_yup(&tris_yup)?;
    // Require genuinely rotated frame (at least one axis >= 5 deg from world axes)
    let cos5 = 5.0_f64.to_radians().cos();
    let aligned = axes.iter().all(|ax| ax[0].abs().max(ax[1].abs()).max(ax[2].abs()) >= cos5);
    if aligned {
        return None;
    }

    let r_cols = [
        [axes[0][0], axes[1][0], axes[2][0]],
        [axes[0][1], axes[1][1], axes[2][1]],
        [axes[0][2], axes[1][2], axes[2][2]],
    ];
    let mut local_tris = Vec::with_capacity(tris_yup.len());
    let mut llo = [f64::MAX; 3];
    let mut lhi = [f64::MIN; 3];
    for tri in &tris_yup {
        let lt = [
            mat_t_mul_vec(r_cols, tri[0]),
            mat_t_mul_vec(r_cols, tri[1]),
            mat_t_mul_vec(r_cols, tri[2]),
        ];
        for v in &lt {
            for k in 0..3 {
                llo[k] = llo[k].min(v[k]);
                lhi[k] = lhi[k].max(v[k]);
            }
        }
        local_tris.push(lt);
    }

    let aabb_dims = ts.dims_m();
    let aabb_vol = aabb_dims[0] * aabb_dims[1] * aabb_dims[2];
    let obb_dims = [
        (lhi[0] - llo[0]).max(0.0),
        (lhi[1] - llo[1]).max(0.0),
        (lhi[2] - llo[2]).max(0.0),
    ];
    let obb_vol = obb_dims[0] * obb_dims[1] * obb_dims[2];
    if aabb_vol <= 1e-12 || obb_vol >= 0.70 * aabb_vol {
        return None;
    }
    if box_protrudes(&local_tris, llo, lhi, MAX_MARGIN_M) {
        return None;
    }

    let turn = rotation_matrix_to_xyz_deg(r_cols);
    let local_center = mul(add(llo, lhi), 0.5);
    let world_center = mat_mul_vec(r_cols, local_center);
    let vol_m3 = ts.vol_mm3 * 1e-9;
    let (kind, sz_m) = classify_dims(obb_dims, vol_m3);

    let mut obj = json!({
        "shape": kind,
        "at": [r4(world_center[0]), r4(world_center[1]), r4(world_center[2])],
        "size": [r4(sz_m[0]), r4(sz_m[1]), r4(sz_m[2])],
    });
    if turn.iter().any(|&a| a != 0.0) {
        obj["turn"] = json!([turn[0], turn[1], turn[2]]);
    }
    Some(obj)
}

fn emit_tri_set(ts: &TriSet, depth: u8, cx: f64, cy: f64, z0: f64, out: &mut Vec<Value>) {
    if ts.tris.is_empty() {
        return;
    }
    let max_mm = MAX_MARGIN_M * 1000.0;
    let (kind, sz_m) = classify_dims(ts.dims_m(), ts.vol_mm3 * 1e-9);
    let protrudes = kind == "box" && box_protrudes(&ts.tris, ts.lo, ts.hi, max_mm);
    if protrudes {
        if let Some(obb) = try_obb_yup(ts, cx, cy, z0) {
            out.push(obb);
            return;
        }
        if depth < MAX_SPLIT_DEPTH {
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

/// Helper used by tests and `gen3d audit`: worst distance (m) from any collidable mesh vertex to the nearest shape.
pub fn max_surface_gap_m(parts: &[Part], sidecar: &Value) -> f64 {
    let (lo, hi) = crate::bounds(parts);
    let cx = 0.5 * (lo[0] + hi[0]);
    let cy = 0.5 * (lo[1] + hi[1]);
    let z0 = lo[2];
    let shapes = sidecar["shapes"].as_array().cloned().unwrap_or_default();
    let oriented: Vec<(V3, V3, Option<[[f64; 3]; 3]>)> = shapes
        .iter()
        .map(|s| {
            let at = s["at"].as_array().unwrap();
            let sz = s["size"].as_array().unwrap();
            let center = [at[0].as_f64().unwrap(), at[1].as_f64().unwrap(), at[2].as_f64().unwrap()];
            let half = [sz[0].as_f64().unwrap() * 0.5, sz[1].as_f64().unwrap() * 0.5, sz[2].as_f64().unwrap() * 0.5];
            let rot = s.get("turn").and_then(|v| v.as_array()).map(|a| {
                xyz_deg_to_mat([a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()])
            });
            (center, half, rot)
        })
        .collect();
    let mut worst = 0.0_f64;
    for p in parts {
        if is_detail_name(&p.name) {
            continue;
        }
        for &v in &p.v {
            let q = to_yup_m(v, cx, cy, z0);
            let best = oriented
                .iter()
                .map(|&(center, half, rot)| {
                    let rel = sub(q, center);
                    let local = match rot {
                        Some(r) => mat_t_mul_vec(r, rel),
                        None => rel,
                    };
                    dist_point_box_mm(local, mul(half, -1.0), half)
                })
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
        for s in shapes {
            assert!(s.get("turn").is_none(), "axis-aligned shape must omit turn: {s}");
        }
        let kinds: Vec<&str> = shapes.iter().map(|s| s["shape"].as_str().unwrap()).collect();
        assert!(kinds.contains(&"box"), "{kinds:?}");
        assert!(kinds.contains(&"cylinder"), "{kinds:?}");
        assert!(kinds.contains(&"roller"), "{kinds:?}");
    }

    #[test]
    fn tilted_beam_emits_single_oriented_box_with_turn() {
        let mut beam = mk_box("brace", crate::FITTING, 1200.0, 80.0, 80.0, [0.0, 0.0, -40.0]);
        let (sa, ca) = 35.0_f64.to_radians().sin_cos();
        for v in &mut beam.v {
            let (x, z) = (v[0], v[2]);
            v[0] = ca * x - sa * z;
            v[2] = sa * x + ca * z;
        }
        let sc = sidecar_json(&[beam.clone()]);
        let shapes = sc["shapes"].as_array().unwrap();
        assert_eq!(shapes.len(), 1, "tilted beam should collapse to 1 OBB, got {shapes:?}");
        assert_eq!(shapes[0]["shape"], "box");
        let turn = shapes[0]["turn"].as_array().expect("OBB must emit turn");
        assert!(turn.iter().any(|x| x.as_f64().unwrap().abs() > 1.0), "expected non-zero turn: {turn:?}");
        let gap = max_surface_gap_m(&[beam], &sc);
        assert!(gap <= 0.02, "tilted beam surface gap {gap:.4} m > 0.02 m");
    }

    #[test]
    fn euler_round_trip_matches_matrix() {
        for turn in [[0.0, 35.0, 0.0], [18.0, -24.0, 42.0], [0.0, 0.0, 27.5]] {
            let r = xyz_deg_to_mat(turn);
            let back = rotation_matrix_to_xyz_deg(r);
            let r2_mat = xyz_deg_to_mat(back);
            let sample = [0.6, -0.3, 0.2];
            let d = len(sub(mat_mul_vec(r, sample), mat_mul_vec(r2_mat, sample)));
            assert!(d < 1e-3, "Euler round-trip drift {d} for {turn:?} -> {back:?}");
        }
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
