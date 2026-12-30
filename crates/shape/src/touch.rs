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

    /// Split a Part into triangle-connected surface components (joining corners within 1e-4 mm across UV seams).
    pub fn connected_components(&self) -> Vec<Part> {
        use std::collections::HashMap;
        if self.t.is_empty() { return vec![]; }
        let mut corner_map: HashMap<[i64; 3], usize> = HashMap::new();
        let mut vert_group = vec![0usize; self.v.len()];
        for (vi, &p) in self.v.iter().enumerate() {
            let k = p.map(|x| (x * 1e4).round() as i64);
            let next = corner_map.len();
            vert_group[vi] = *corner_map.entry(k).or_insert(next);
        }
        let n_tri = self.t.len();
        let mut up: Vec<usize> = (0..n_tri).collect();
        fn top(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i { up[i] = up[up[i]]; i = up[i]; }
            i
        }
        let mut owner_of_vg: HashMap<usize, usize> = HashMap::new();
        for (ti, t) in self.t.iter().enumerate() {
            for &vi in t {
                let vg = vert_group[vi as usize];
                if let Some(&prev) = owner_of_vg.get(&vg) {
                    let (a, b) = (top(&mut up, prev), top(&mut up, ti));
                    up[a.max(b)] = a.min(b);
                } else {
                    owner_of_vg.insert(vg, ti);
                }
            }
        }
        let mut buckets: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut roots: Vec<usize> = Vec::new();
        for ti in 0..n_tri {
            let r = top(&mut up, ti);
            if !buckets.contains_key(&r) { roots.push(r); }
            buckets.entry(r).or_default().push(ti);
        }
        let multi = roots.len() > 1;
        roots.into_iter().enumerate().map(|(ci, r)| {
            let tris = &buckets[&r];
            let mut remap: HashMap<u32, u32> = HashMap::new();
            let mut out = Part {
                name: if multi { format!("{}#{ci}", self.name) } else { self.name.clone() },
                material: self.material,
                v: vec![],
                t: Vec::with_capacity(tris.len()),
                uv: Vec::with_capacity(tris.len()),
            };
            for &ti in tris {
                let t = self.t[ti];
                let nt = t.map(|vi| *remap.entry(vi).or_insert_with(|| {
                    out.v.push(self.v[vi as usize]);
                    (out.v.len() - 1) as u32
                }));
                out.t.push(nt);
                out.uv.push(self.uv[ti]);
            }
            out
        }).collect()
    }

    /// Detect open/non-manifold edges or buried internal shells inside an outer skin.
    pub fn interior_or_non_manifold_check(&self) -> Option<String> {
        use std::collections::HashMap;
        let mut e: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &self.t {
            for k in 0..3 { *e.entry((t[k], t[(k + 1) % 3])).or_default() += 1; }
        }
        let bad = e.iter().filter(|(&(a, b), &c)| c != 1 || e.get(&(b, a)) != Some(&1)).count();
        if bad > 0 {
            return Some(format!("{}: {bad} open or non-manifold edges", self.name));
        }
        let comps = self.connected_components();
        if comps.len() > 1 {
            for i in 0..comps.len() {
                for j in 0..comps.len() {
                    if i == j || comps[i].v.is_empty() { continue; }
                    if comps[j].holds(comps[i].v[0]) {
                        return Some(format!("{}: buried interior shell `{}` inside `{}`", self.name, comps[i].name, comps[j].name));
                    }
                }
            }
        }
        None
    }
}

/// Verify that all non-separable parts form one physically connected assembly
/// (either `touch(a, b)` or `min_distance(a, b) <= max_gap_mm`).
pub fn assembly_connected(parts: &[Part], separable: &[&str], max_gap_mm: f64) -> Result<(), String> {
    if parts.len() <= 1 {
        return Ok(());
    }
    let sep: std::collections::HashSet<&str> = separable.iter().copied().collect();
    let active: Vec<&Part> = parts.iter().filter(|p| !sep.contains(p.name.as_str())).collect();
    if active.len() <= 1 {
        return Ok(());
    }
    let bvhs: Vec<crate::bvh::MeshBvh> = active.iter().map(|p| crate::bvh::MeshBvh::from_part(p)).collect();
    let bounds: Vec<(V3, V3)> = active.iter().map(|p| p.bounds()).collect();
    let reach = max_gap_mm.max(TOUCH_MM);
    let reach_sq = reach * reach;
    let mut visited = vec![false; active.len()];
    let mut q = std::collections::VecDeque::from([0usize]);
    visited[0] = true;
    while let Some(i) = q.pop_front() {
        for j in 0..active.len() {
            if visited[j] {
                continue;
            }
            if crate::bvh::aabb_aabb_dist_sq(bounds[i].0, bounds[i].1, bounds[j].0, bounds[j].1) > reach_sq {
                continue;
            }
            let d = min_distance_bvh(active[i], &bvhs[i], active[j], &bvhs[j]);
            if d <= reach {
                visited[j] = true;
                q.push_back(j);
            }
        }
    }
    let floating: Vec<&str> = active
        .iter()
        .enumerate()
        .filter(|(i, _)| !visited[*i])
        .map(|(_, p)| p.name.as_str())
        .collect();
    if !floating.is_empty() {
        return Err(format!("floating/disconnected parts (gap > {max_gap_mm} mm): {floating:?}"));
    }
    Ok(())
}

pub(crate) fn min_distance_bvh(a: &Part, ba: &crate::bvh::MeshBvh, b: &Part, bb: &crate::bvh::MeshBvh) -> f64 {
    if a.v.is_empty() || b.v.is_empty() {
        return f64::MAX;
    }
    let (a_b, b_b) = (a.bounds(), b.bounds());
    let inside = |p: &Part, q_bvh: &crate::bvh::MeshBvh, (p0, p1): (V3, V3), (q0, q1): (V3, V3)| {
        (0..3).all(|k| p0[k] >= q0[k] && p1[k] <= q1[k]) && q_bvh.holds(p.v[0])
    };
    if inside(a, bb, a_b, b_b) || inside(b, ba, b_b, a_b) {
        return 0.0;
    }
    ba.min_distance_to(bb)
}

/// True when two solids touch, cross, or one lies inside the other.
pub fn touch(a: &Part, b: &Part) -> bool {
    let ((a0, a1), (b0, b1)) = (a.bounds(), b.bounds());
    if (0..3).any(|i| a0[i].max(b0[i]) - TOUCH_MM > a1[i].min(b1[i]) + TOUCH_MM) {
        return false;
    }
    let ba = crate::bvh::MeshBvh::from_part(a);
    let bb = crate::bvh::MeshBvh::from_part(b);
    for (ia, ib) in ba.overlap_pairs(&bb, TOUCH_MM) {
        let s = ba.tris[ia].pts;
        let t = bb.tris[ib].pts;
        for (p, q) in [(s, t), (t, s)] {
            for k in 0..3 {
                if len(sub(p[k], on_tri(p[k], q))) <= TOUCH_MM {
                    return true;
                }
                let d = sub(p[(k + 1) % 3], p[k]);
                if hit(p[k], d, q).is_some_and(|x| (0.0..=1.0).contains(&x)) {
                    return true;
                }
            }
        }
    }
    let inside = |p: &Part, q_bvh: &crate::bvh::MeshBvh, (p0, p1): (V3, V3), (q0, q1): (V3, V3)| {
        (0..3).all(|k| p0[k] >= q0[k] && p1[k] <= q1[k]) && q_bvh.holds(p.v[0])
    };
    inside(a, &bb, (a0, a1), (b0, b1)) || inside(b, &ba, (b0, b1), (a0, a1))
}

/// Nearest distance between two solids' surfaces, roughly (from corners), and where.
pub fn apart(a: &Part, b: &Part) -> f64 {
    let step = (a.v.len() / 60).max(1);
    a.v.iter().step_by(step).map(|&p| len(sub(p, b.nearest(p).0))).fold(f64::MAX, f64::min)
}

/// Exact surface-to-surface minimum distance between two solids (0.0 if intersecting/contained).
pub fn min_distance(a: &Part, b: &Part) -> f64 {
    if a.v.is_empty() || b.v.is_empty() {
        return f64::MAX;
    }
    let ba = crate::bvh::MeshBvh::from_part(a);
    let bb = crate::bvh::MeshBvh::from_part(b);
    min_distance_bvh(a, &ba, b, &bb)
}

#[derive(Clone, Debug)]
pub enum ConnectorProfile {
    CircularFlange { radius_mm: f64, tol_mm: f64 },
    RectangularPlate { half_x_mm: f64, half_y_mm: f64, tol_mm: f64 },
    TongueSocket { key_width_mm: f64, clearance_mm: f64 },
    SaddleClamp { pole_radius_mm: f64, tol_mm: f64 },
    NominalSize { size_mm: f64, tol_mm: f64 },
}

/// Validates physical mating-plane contact between assembly `a` and `b`:
/// requires opposing surface normals, overlapping bearing region `>= min_bearing_fraction`,
/// connector-specific profile compatibility, and normal separation `<= max_gap_mm`.
pub fn mating_contact(
    a: &[Part],
    b: &[Part],
    plane_origin: V3,
    plane_normal: V3,
    max_gap_mm: f64,
    min_radius_mm: f64,
    min_bearing_fraction: f64,
    expected_profile: Option<&ConnectorProfile>,
) -> Result<(), String> {
    if a.is_empty() || b.is_empty() {
        return Err("mating_contact: empty part group".into());
    }
    if len(plane_normal) < 1e-9 {
        return Err("mating_contact: zero plane normal".into());
    }
    let n = unit(plane_normal);
    let u = side(n);
    let v = cross(n, u);

    // Build bearing sample grid in local (u, v) around plane_origin
    let (sample_pts, exp_rx, exp_ry): (Vec<[f64; 2]>, f64, f64) = match expected_profile {
        Some(ConnectorProfile::RectangularPlate { half_x_mm, half_y_mm, .. }) => {
            let mut pts = Vec::with_capacity(81);
            for ix in -4..=4 {
                for iy in -4..=4 {
                    pts.push([*half_x_mm * ix as f64 / 4.5, *half_y_mm * iy as f64 / 4.5]);
                }
            }
            (pts, *half_x_mm, *half_y_mm)
        }
        Some(ConnectorProfile::CircularFlange { radius_mm, .. }) => {
            let mut pts = vec![[0.0, 0.0]];
            for (rf, cnt) in [(0.35, 8), (0.65, 12), (0.88, 16)] {
                let rr = radius_mm * rf;
                for k in 0..cnt {
                    let ang = std::f64::consts::TAU * k as f64 / cnt as f64;
                    pts.push([rr * ang.cos(), rr * ang.sin()]);
                }
            }
            (pts, *radius_mm, *radius_mm)
        }
        Some(ConnectorProfile::TongueSocket { key_width_mm, .. }) => {
            let mut pts = Vec::with_capacity(32);
            for sx in [-1.0, 1.0] {
                for ix in 0..4 {
                    let ux = sx * key_width_mm * (0.55 + 0.80 * ix as f64 / 3.0);
                    for iy in 0..4 {
                        let vy = key_width_mm * (-0.45 + 0.90 * iy as f64 / 3.0);
                        pts.push([ux, vy]);
                    }
                }
            }
            (pts, key_width_mm * 1.35, key_width_mm * 0.45)
        }
        Some(ConnectorProfile::SaddleClamp { pole_radius_mm, .. }) => {
            let r = pole_radius_mm * 0.85;
            let mut pts = Vec::with_capacity(49);
            for ix in -3..=3 {
                for iy in -3..=3 {
                    pts.push([r * ix as f64 / 3.5, r * iy as f64 / 3.5]);
                }
            }
            (pts, r, r)
        }
        Some(ConnectorProfile::NominalSize { size_mm, .. }) => {
            let r = (size_mm * 0.5).max(min_radius_mm).max(2.0);
            let mut pts = vec![[0.0, 0.0]];
            for (rf, cnt) in [(0.45, 8), (0.85, 12)] {
                let rr = r * rf;
                for k in 0..cnt {
                    let ang = std::f64::consts::TAU * k as f64 / cnt as f64;
                    pts.push([rr * ang.cos(), rr * ang.sin()]);
                }
            }
            (pts, r, r)
        }
        None => {
            let r = min_radius_mm.max(4.0);
            let mut pts = vec![[0.0, 0.0]];
            for (rf, cnt) in [(0.45, 8), (0.85, 12)] {
                let rr = r * rf;
                for k in 0..cnt {
                    let ang = std::f64::consts::TAU * k as f64 / cnt as f64;
                    pts.push([rr * ang.cos(), rr * ang.sin()]);
                }
            }
            (pts, r, r)
        }
    };

    let collect_hits = |parts: &[Part], want_sign: f64, uv: [f64; 2]| -> Vec<f64> {
        let ray_o = add(plane_origin, add(mul(u, uv[0]), mul(v, uv[1])));
        let mut ts = Vec::new();
        for p in parts {
            for ti in 0..p.t.len() {
                let tri = p.tri_at(ti);
                let fnrm = unit(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])));
                if dot(fnrm, n) * want_sign < 0.45 { continue; }
                if let Some(t) = hit(ray_o, n, tri) {
                    ts.push(t);
                }
            }
        }
        ts
    };

    let gap_limit = match expected_profile {
        Some(ConnectorProfile::TongueSocket { clearance_mm, .. }) => max_gap_mm.max(*clearance_mm),
        _ => max_gap_mm,
    };

    let mut best_report = String::new();
    let mut best_frac = -1.0f64;
    for (sign_a, sign_b) in [(1.0, -1.0), (-1.0, 1.0)] {
        let mut valid_pts: Vec<[f64; 2]> = Vec::new();
        let mut gaps: Vec<f64> = Vec::new();
        let mut max_measured_gap = 0.0f64;
        let mut both_overlap = 0usize;
        for &uv in &sample_pts {
            let ta_all = collect_hits(a, sign_a, uv);
            let tb_all = collect_hits(b, sign_b, uv);
            if ta_all.is_empty() || tb_all.is_empty() { continue; }
            both_overlap += 1;
            // Pick the pair (ta, tb) nearest to the mating plane (min |ta| + |tb|, or smallest gap near 0)
            let mut best_pair: Option<(f64, f64, f64)> = None;
            for &ta in &ta_all {
                for &tb in &tb_all {
                    let g = (tb - ta) * sign_a;
                    let score = g.abs() + 0.05 * (ta.abs().min(tb.abs()));
                    if best_pair.is_none_or(|bp| score < bp.2) {
                        best_pair = Some((ta, tb, score));
                    }
                }
            }
            if let Some((ta, tb, _)) = best_pair {
                let g = (tb - ta) * sign_a;
                let anchor_dist = ta.abs().min(tb.abs());
                // Mating plane must be near at least one face (within 25 mm + gap_limit) so far-away planes don't pass
                if anchor_dist <= gap_limit + 25.0 && g >= -gap_limit - 0.5 && g <= gap_limit {
                    valid_pts.push(uv);
                    gaps.push(g.abs());
                    max_measured_gap = max_measured_gap.max(g.abs());
                } else {
                    max_measured_gap = max_measured_gap.max(g.abs().max(anchor_dist));
                }
            }
        }
        let frac = valid_pts.len() as f64 / sample_pts.len() as f64;
        if frac > best_frac {
            best_frac = frac;
            best_report = format!(
                "bearing_fraction={:.2} (need >= {:.2}), overlap_samples={both_overlap}/{}, max_gap={max_measured_gap:.2} mm (limit {gap_limit:.2} mm)",
                frac, min_bearing_fraction, sample_pts.len()
            );
        }
        if frac < min_bearing_fraction || valid_pts.is_empty() { continue; }

        // Reject single-point / narrow-sliver contact via radial span of valid bearing points
        let c = [
            valid_pts.iter().map(|q| q[0]).sum::<f64>() / valid_pts.len() as f64,
            valid_pts.iter().map(|q| q[1]).sum::<f64>() / valid_pts.len() as f64,
        ];
        let max_r = valid_pts.iter().map(|q| (q[0] - c[0]).hypot(q[1] - c[1])).fold(0.0, f64::max);
        if min_radius_mm > 0.0 && max_r < min_radius_mm * 0.5 {
            best_report = format!("mating bearing radius {max_r:.2} mm < required min_radius_mm {min_radius_mm:.2} mm");
            continue;
        }

        // Connector-specific profile checks
        if let Some(prof) = expected_profile {
            let (mut ux0, mut ux1, mut vy0, mut vy1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
            for q in &valid_pts {
                ux0 = ux0.min(q[0]); ux1 = ux1.max(q[0]);
                vy0 = vy0.min(q[1]); vy1 = vy1.max(q[1]);
            }
            match prof {
                ConnectorProfile::CircularFlange { radius_mm, tol_mm } => {
                    if max_r + *tol_mm < *radius_mm * 0.72 {
                        best_report = format!("CircularFlange contact radius {max_r:.2} mm < expected {radius_mm:.2} ± {tol_mm:.2} mm");
                        continue;
                    }
                }
                ConnectorProfile::RectangularPlate { half_x_mm, half_y_mm, tol_mm } => {
                    let hx = (ux1 - ux0) * 0.5;
                    let hy = (vy1 - vy0) * 0.5;
                    if hx + *tol_mm < *half_x_mm * 0.70 || hy + *tol_mm < *half_y_mm * 0.70 {
                        best_report = format!("RectangularPlate span ({hx:.1}x{hy:.1}) < expected ({half_x_mm:.1}x{half_y_mm:.1}) ± {tol_mm:.1} mm");
                        continue;
                    }
                }
                ConnectorProfile::SaddleClamp { pole_radius_mm, tol_mm } => {
                    if max_r + *tol_mm < *pole_radius_mm * 0.45 {
                        best_report = format!("SaddleClamp bearing span {max_r:.2} mm too narrow for pole radius {pole_radius_mm:.2} mm");
                        continue;
                    }
                }
                ConnectorProfile::NominalSize { size_mm, tol_mm } => {
                    let span = (ux1 - ux0).max(vy1 - vy0);
                    if span + *tol_mm < *size_mm * 0.55 {
                        best_report = format!("NominalSize bearing span {span:.2} mm < expected {size_mm:.2} ± {tol_mm:.2} mm");
                        continue;
                    }
                }
                ConnectorProfile::TongueSocket { .. } => {}
            }
        }
        let _ = (exp_rx, exp_ry);
        return Ok(());
    }
    Err(format!("mating_contact failed at {:?}: {best_report}", plane_origin))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactMode {
    Seated,
    Rotating,
    Welded,
    Inserted,
    Embedded,
}

/// Boolean intersection volume (mm3) between two closed solids.
pub fn intersection_volume(a: &Part, b: &Part) -> Result<f64, String> {
    crate::csg::intersection_volume(a, b)
}

/// Enforces that no pair across `group_a` and `group_b` exceeds `max_vol_mm3` under `mode`.
pub fn no_penetration(
    group_a: &[Part],
    group_b: &[Part],
    mode: ContactMode,
    max_vol_mm3: f64,
) -> Result<(), String> {
    for a in group_a {
        for b in group_b {
            let vol = intersection_volume(a, b)?;
            if vol > max_vol_mm3 {
                return Err(format!(
                    "forbidden {:?} intersection between `{}` and `{}`: {vol:.2} mm3 > max {max_vol_mm3:.2} mm3",
                    mode, a.name, b.name
                ));
            }
        }
    }
    Ok(())
}

/// Verifies every sub-shell of every dependent part connects to a matching anchor part through the optional attachment zone within `max_gap_mm`.
pub fn attachment_connected(
    parts: &[Part],
    anchor_prefixes: &[&str],
    dependent_prefixes: &[&str],
    attachment_zone_fn: Option<&dyn Fn(&Part, &Part) -> bool>,
    max_gap_mm: f64,
) -> Result<(), String> {
    if anchor_prefixes.is_empty() || dependent_prefixes.is_empty() {
        return Err("attachment_connected: anchor_prefixes and dependent_prefixes must be non-empty".into());
    }
    let anchors: Vec<&Part> = parts.iter().filter(|p| anchor_prefixes.iter().any(|pfx| p.name.starts_with(pfx))).collect();
    if anchors.is_empty() {
        return Err(format!("attachment_connected: no anchor parts matched prefixes {anchor_prefixes:?}"));
    }
    let dependents: Vec<&Part> = parts.iter().filter(|p| dependent_prefixes.iter().any(|pfx| p.name.starts_with(pfx))).collect();
    if dependents.is_empty() {
        return Err(format!("attachment_connected: no dependent parts matched prefixes {dependent_prefixes:?}"));
    }
    let anc_bvhs: Vec<crate::bvh::MeshBvh> = anchors.iter().map(|a| crate::bvh::MeshBvh::from_part(a)).collect();
    for dep in dependents {
        let comps = dep.connected_components();
        if comps.is_empty() {
            return Err(format!("attachment_connected: dependent `{}` has no triangles", dep.name));
        }
        for comp in comps {
            let comp_bvh = crate::bvh::MeshBvh::from_part(&comp);
            let mut best_gap = f64::MAX;
            let mut ok = false;
            for (ai, &anc) in anchors.iter().enumerate() {
                if let Some(zone) = attachment_zone_fn {
                    if !zone(anc, &comp) { continue; }
                }
                let d = min_distance_bvh(anc, &anc_bvhs[ai], &comp, &comp_bvh);
                best_gap = best_gap.min(d);
                if d <= max_gap_mm {
                    ok = true;
                    break;
                }
            }
            if !ok {
                return Err(format!(
                    "attachment_connected: `{}` is detached from anchors {:?} (min gap {best_gap:.2} mm > {max_gap_mm:.2} mm)",
                    comp.name, anchor_prefixes
                ));
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OpeningKind {
    ThroughPassage,
    BlindRecess { min_depth_mm: f64 },
    OccupiedSocket { seated_part_prefix: &'static str },
}

/// Conservative multi-ring aperture clearance check for passages, recesses, and occupied sockets.
pub fn opening_clear(
    parts: &[Part],
    origin: V3,
    dir: V3,
    aperture_radius_mm: f64,
    depth_mm: f64,
    kind: OpeningKind,
) -> Result<(), String> {
    if len(dir) < 1e-9 || aperture_radius_mm <= 0.0 || depth_mm <= 0.0 {
        return Err("opening_clear: invalid origin/dir/radius/depth".into());
    }
    let d = unit(dir);
    let u = side(d);
    let v = cross(d, u);
    let mut offsets: Vec<[f64; 2]> = vec![[0.0, 0.0]];
    for (rf, cnt) in [(0.45, 6), (0.88, 12)] {
        let rr = aperture_radius_mm * rf;
        for k in 0..cnt {
            let a = std::f64::consts::TAU * k as f64 / cnt as f64;
            offsets.push([rr * a.cos(), rr * a.sin()]);
        }
    }

    let (check_parts, seated_parts): (Vec<&Part>, Vec<&Part>) = match kind {
        OpeningKind::OccupiedSocket { seated_part_prefix } => {
            parts.iter().partition(|p| !p.name.starts_with(seated_part_prefix))
        }
        _ => (parts.iter().collect(), vec![]),
    };
    if let OpeningKind::OccupiedSocket { seated_part_prefix } = kind {
        if seated_parts.is_empty() {
            return Err(format!("opening_clear: OccupiedSocket expected seated parts matching `{seated_part_prefix}`"));
        }
        let mut seated_inside = false;
        'outer: for &sp in &seated_parts {
            for &uv in &offsets {
                let p0 = add(origin, add(mul(u, uv[0]), mul(v, uv[1])));
                for frac in [0.25, 0.5, 0.75] {
                    if sp.holds(add(p0, mul(d, depth_mm * frac))) {
                        seated_inside = true;
                        break 'outer;
                    }
                }
                if sp.shoot(p0, d).is_some_and(|(t, _)| t <= depth_mm) {
                    seated_inside = true;
                    break 'outer;
                }
            }
        }
        if !seated_inside {
            return Err(format!("opening_clear: OccupiedSocket `{seated_part_prefix}` does not occupy the socket"));
        }
    }

    let req_clear_depth = match kind {
        OpeningKind::BlindRecess { min_depth_mm } => min_depth_mm.min(depth_mm),
        _ => depth_mm,
    };
    let eps = 0.6_f64.min(req_clear_depth * 0.1);
    for &uv in &offsets {
        let p0 = add(origin, add(mul(u, uv[0]), mul(v, uv[1])));
        let ray_start = add(p0, mul(d, eps));
        let span = (req_clear_depth - 2.0 * eps).max(0.5);
        for &p in &check_parts {
            for frac in [0.15, 0.5, 0.85] {
                if p.holds(add(ray_start, mul(d, span * frac))) {
                    return Err(format!("opening_clear: `{}` blocks opening interior near {:?}", p.name, uv));
                }
            }
            if let Some((t, _)) = p.shoot(ray_start, d) {
                if t < span {
                    return Err(format!("opening_clear: `{}` obstructs opening at depth {t:.2} mm (< {req_clear_depth:.2} mm)", p.name));
                }
            }
        }
        if let OpeningKind::BlindRecess { .. } = kind {
            let backed = check_parts.iter().any(|p| p.shoot(ray_start, d).is_some_and(|(t, _)| t <= depth_mm + 8.0));
            if !backed {
                return Err("opening_clear: BlindRecess has no solid backing wall within depth_mm".into());
            }
        }
    }
    Ok(())
}

/// Validates minimum swept clearance across single or combined/nested motion groups against stationary parts.
pub fn swept_clearance(
    parts: &[Part],
    motions: &[crate::csg::Motion],
    min_clearance_mm: f64,
) -> Result<(), String> {
    crate::csg::validate_motions(parts, motions)?;
    if motions.is_empty() { return Ok(()); }
    let moving_names: std::collections::HashSet<&str> = motions.iter().flat_map(|m| m.parts.iter().map(String::as_str)).collect();
    let (moving, stay): (Vec<Part>, Vec<Part>) = parts.iter().cloned().partition(|p| moving_names.contains(p.name.as_str()));
    swept_clearance_between(&moving, &stay, motions, min_clearance_mm)
}

/// Validates swept clearance of `moving` parts under `motions` against `stationary` parts (supporting nested/combined DOFs).
pub fn swept_clearance_between(
    moving: &[Part],
    stationary: &[Part],
    motions: &[crate::csg::Motion],
    min_clearance_mm: f64,
) -> Result<(), String> {
    if moving.is_empty() || stationary.is_empty() || motions.is_empty() { return Ok(()); }
    // Order motions from parent (largest part set) to child (smallest part set) so transforms compose naturally
    let mut order: Vec<usize> = (0..motions.len()).collect();
    order.sort_by(|&a, &b| motions[b].parts.len().cmp(&motions[a].parts.len()).then(a.cmp(&b)));

    // Group connected/nested motion chains so overlapping motions sweep their Cartesian envelope
    let mut visited = vec![false; order.len()];
    let mut chains: Vec<Vec<usize>> = Vec::new();
    for idx in 0..order.len() {
        if visited[idx] { continue; }
        let mut chain = vec![order[idx]];
        visited[idx] = true;
        let mut changed = true;
        while changed {
            changed = false;
            for j in 0..order.len() {
                if visited[j] { continue; }
                let mj = &motions[order[j]];
                let shares = chain.iter().any(|&ci| motions[ci].parts.iter().any(|p| mj.parts.contains(p)));
                if shares {
                    chain.push(order[j]);
                    visited[j] = true;
                    changed = true;
                }
            }
        }
        chains.push(chain);
    }

    let step_vals = |m: &crate::csg::Motion, cap: usize| -> Vec<f64> {
        let base = if m.turn { ((m.to - m.from).abs() / 5.0).ceil().max(4.0) as usize } else { 12 };
        let n = base.min(cap).max(2);
        (0..=n).map(|i| m.from + (m.to - m.from) * i as f64 / n as f64).collect()
    };

    for chain in chains {
        let cap = match chain.len() {
            1 => 72,
            2 => 12,
            _ => 6,
        };
        let vals_per_motion: Vec<Vec<f64>> = chain.iter().map(|&mi| step_vals(&motions[mi], cap)).collect();
        let chain_parts: Vec<&Part> = moving.iter().filter(|p| chain.iter().any(|&mi| motions[mi].parts.contains(&p.name))).collect();
        let mut combo = vec![0usize; chain.len()];
        loop {
            for p in &chain_parts {
                let mut q = (*p).clone();
                // Apply child-to-parent (or parent-after-child in global coords: compose from child to parent)
                for pos in (0..chain.len()).rev() {
                    let mi = chain[pos];
                    let mot = &motions[mi];
                    if !mot.parts.contains(&p.name) { continue; }
                    let k = vals_per_motion[pos][combo[pos]];
                    let x = if mot.turn { Xf::about(mot.o, mot.axis, k) } else { Xf::shift(mul(unit(mot.axis), k)) };
                    for v in &mut q.v { *v = x.p(*v); }
                }
                let (a0, a1) = q.bounds();
                for s in stationary {
                    let (b0, b1) = s.bounds();
                    let pad = min_clearance_mm.max(1.0);
                    if (0..3).any(|j| a0[j] > b1[j] + pad || b0[j] > a1[j] + pad) { continue; }
                    let vol = intersection_volume(&q, s)?;
                    if vol > 1.0 {
                        return Err(format!("swept_clearance: `{}` penetrates `{}` by {vol:.2} mm3", q.name, s.name));
                    }
                    if min_clearance_mm > 0.0 {
                        let d = min_distance(&q, s);
                        if d < min_clearance_mm {
                            return Err(format!("swept_clearance: `{}` clearance to `{}` is {d:.2} mm (< {min_clearance_mm:.2} mm)", q.name, s.name));
                        }
                    }
                }
            }
            // Advance odometer
            let mut carry = true;
            for pos in (0..chain.len()).rev() {
                if carry {
                    combo[pos] += 1;
                    if combo[pos] >= vals_per_motion[pos].len() { combo[pos] = 0; }
                    else { carry = false; }
                }
            }
            if carry { break; }
        }
    }
    Ok(())
}

/// Validates that `site` is backed by a contiguous coplanar upward-facing support patch (`Part::flat_faces`),
/// has unobstructed vertical clearance `clearance_above_mm`, and can accommodate `child_footprint` outside `site.taken`.
pub fn site_valid(
    parts: &[Part],
    site: &Site,
    max_surface_offset_mm: f64,
    min_support_fraction: f64,
    clearance_above_mm: f64,
    child_footprint: Option<[f64; 2]>,
) -> Result<(), String> {
    use std::collections::HashMap;
    if site.size[0] <= 0.0 || site.size[1] <= 0.0 {
        return Err(format!("site_valid `{}`: non-positive size {:?}", site.name, site.size));
    }
    if let Some([cw, ch]) = child_footprint {
        if cw > site.size[0] + 0.01 || ch > site.size[1] + 0.01 {
            return Err(format!("site_valid `{}`: child footprint {cw:.1}x{ch:.1} exceeds site {:?}", site.name, site.size));
        }
        if site.nearest_free(0.0, 0.0, cw * 0.5, ch * 0.5).is_none() {
            return Err(format!("site_valid `{}`: no unobstructed room for {cw:.1}x{ch:.1} outside taken {:?}", site.name, site.taken));
        }
    }
    let flats: Vec<Vec<usize>> = parts.iter().map(Part::flat_faces).collect();
    let n = unit(site.at.z);
    let nx = 11usize;
    let ny = 11usize;
    let mut patch_counts: HashMap<(usize, usize), usize> = HashMap::new();
    let mut cell_patch = vec![vec![None::<(usize, usize)>; nx]; ny];
    let mut total = 0usize;
    for iy in 0..ny {
        let v = ((iy as f64 + 0.5) / ny as f64 - 0.5) * site.size[1];
        for ix in 0..nx {
            let u = ((ix as f64 + 0.5) / nx as f64 - 0.5) * site.size[0];
            total += 1;
            let p0 = site.at.p([u, v, 0.0]);
            if clearance_above_mm > 1.0 {
                let ray_o = add(p0, mul(n, 1.0));
                let span = clearance_above_mm - 1.0;
                for p in parts {
                    if p.holds(add(p0, mul(n, (clearance_above_mm * 0.5).max(1.5)))) {
                        return Err(format!("site_valid `{}`: `{}` occupies clearance volume above site", site.name, p.name));
                    }
                    if let Some((t, _)) = p.shoot(ray_o, n) {
                        if t < span {
                            return Err(format!("site_valid `{}`: `{}` obstructs clearance {t:.1} mm above site (< {clearance_above_mm:.1} mm)", site.name, p.name));
                        }
                    }
                }
            }
            let ray_top = add(p0, mul(n, max_surface_offset_mm + 2.0));
            let ray_dir = mul(n, -1.0);
            let mut best: Option<(f64, usize, usize)> = None;
            for (pi, p) in parts.iter().enumerate() {
                for ti in 0..p.t.len() {
                    let tri = p.tri_at(ti);
                    let fnrm = unit(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])));
                    if dot(fnrm, n) < 0.85 { continue; }
                    if let Some(t) = hit(ray_top, ray_dir, tri) {
                        let offset = (max_surface_offset_mm + 2.0 - t).abs();
                        if offset <= max_surface_offset_mm && best.is_none_or(|b| offset < b.0) {
                            best = Some((offset, pi, flats[pi][ti]));
                        }
                    }
                }
            }
            if let Some((_, pi, fid)) = best {
                *patch_counts.entry((pi, fid)).or_default() += 1;
                cell_patch[iy][ix] = Some((pi, fid));
            }
        }
    }
    let best_patch = patch_counts.iter().max_by_key(|(_, &c)| c).map(|(&k, &c)| (k, c));
    let Some((best_key, best_count)) = best_patch else {
        return Err(format!("site_valid `{}`: no coplanar upward-facing support within {max_surface_offset_mm:.2} mm", site.name));
    };
    let frac = best_count as f64 / total as f64;
    if frac < min_support_fraction {
        return Err(format!("site_valid `{}`: contiguous flat support fraction {frac:.2} < required {min_support_fraction:.2}", site.name));
    }
    if let Some([cw, ch]) = child_footprint {
        // Verify at least one unobstructed footprint window of [cw, ch] has >= 70% support on that contiguous flat patch
        let need_cols = ((cw / site.size[0]) * nx as f64).floor().max(1.0) as usize;
        let need_rows = ((ch / site.size[1]) * ny as f64).floor().max(1.0) as usize;
        if need_cols <= nx && need_rows <= ny {
            let mut found_window = false;
            for r0 in 0..=(ny - need_rows) {
                for c0 in 0..=(nx - need_cols) {
                    let cx = (((c0 as f64 + need_cols as f64 * 0.5) / nx as f64) - 0.5) * site.size[0];
                    let cy = (((r0 as f64 + need_rows as f64 * 0.5) / ny as f64) - 0.5) * site.size[1];
                    if !site.free(cx, cy, cw * 0.48, ch * 0.48) { continue; }
                    let mut hits = 0usize;
                    for rr in r0..r0 + need_rows {
                        for cc in c0..c0 + need_cols {
                            if cell_patch[rr][cc] == Some(best_key) { hits += 1; }
                        }
                    }
                    if hits * 10 >= need_cols * need_rows * 7 {
                        found_window = true;
                        break;
                    }
                }
                if found_window { break; }
            }
            if !found_window {
                return Err(format!("site_valid `{}`: no unobstructed contiguous support patch fits child footprint {cw:.1}x{ch:.1}", site.name));
            }
        }
    }
    Ok(())
}

/// Validates true 2D ground contact patch area, XY span, and centroid alignment (never accepting isolated point extrema).
pub fn ground_contact_valid(
    parts: &[Part],
    site: Option<&Site>,
    max_z_offset_mm: f64,
    min_span_x_mm: f64,
    min_span_y_mm: f64,
    min_contact_area_mm2: f64,
) -> Result<(), String> {
    if parts.is_empty() { return Err("ground_contact_valid: no parts".into()); }
    let (lo, _) = bounds(parts);
    let ref_z = site.map(|s| s.at.t[2]).unwrap_or(0.0);
    if (lo[2] - ref_z).abs() > max_z_offset_mm {
        return Err(format!("ground_contact_valid: lowest Z {:.2} mm differs from expected {:.2} mm by > {max_z_offset_mm:.2} mm", lo[2], ref_z));
    }
    let z_cut = lo[2] + max_z_offset_mm;
    let clip_tri_z = |tri: [V3; 3]| -> Vec<V3> {
        let mut poly = tri.to_vec();
        let mut out = Vec::new();
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            let ina = a[2] <= z_cut;
            let inb = b[2] <= z_cut;
            if ina { out.push(a); }
            if ina != inb {
                let t = (z_cut - a[2]) / (b[2] - a[2]);
                out.push(lerp(a, b, t));
            }
        }
        std::mem::swap(&mut poly, &mut out);
        poly
    };
    let mut area_sum = 0.0f64;
    let mut cx_sum = 0.0f64;
    let mut cy_sum = 0.0f64;
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in parts {
        for ti in 0..p.t.len() {
            let tri = p.tri_at(ti);
            if tri[0][2] > z_cut && tri[1][2] > z_cut && tri[2][2] > z_cut { continue; }
            let fnrm = unit(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])));
            if fnrm[2] > 0.25 { continue; } // ignore upward-facing inner floors near ground
            let poly = clip_tri_z(tri);
            if poly.len() < 3 { continue; }
            for q in &poly {
                min_x = min_x.min(q[0]); max_x = max_x.max(q[0]);
                min_y = min_y.min(q[1]); max_y = max_y.max(q[1]);
            }
            let mut pa = 0.0f64;
            let mut pcx = 0.0f64;
            let mut pcy = 0.0f64;
            for k in 0..poly.len() {
                let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
                let cr = a[0] * b[1] - b[0] * a[1];
                pa += cr;
                pcx += (a[0] + b[0]) * cr;
                pcy += (a[1] + b[1]) * cr;
            }
            let area = (pa * 0.5).abs();
            if area > 1e-6 {
                area_sum += area;
                cx_sum += (pcx / (3.0 * pa)) * area;
                cy_sum += (pcy / (3.0 * pa)) * area;
            }
        }
    }
    if area_sum < min_contact_area_mm2 {
        return Err(format!("ground_contact_valid: contact area {area_sum:.1} mm2 < required {min_contact_area_mm2:.1} mm2"));
    }
    let sx = if max_x > min_x { max_x - min_x } else { 0.0 };
    let sy = if max_y > min_y { max_y - min_y } else { 0.0 };
    if sx < min_span_x_mm || sy < min_span_y_mm {
        return Err(format!("ground_contact_valid: contact span {sx:.1}x{sy:.1} mm < required {min_span_x_mm:.1}x{min_span_y_mm:.1} mm"));
    }
    if let Some(s) = site {
        let cx = cx_sum / area_sum.max(1e-9);
        let cy = cy_sum / area_sum.max(1e-9);
        let d = sub([cx, cy, s.at.t[2]], s.at.t);
        let u = dot(d, s.at.x).abs();
        let v = dot(d, s.at.y).abs();
        if u > s.size[0] * 0.5 + 1.0 || v > s.size[1] * 0.5 + 1.0 {
            return Err(format!("ground_contact_valid: contact centroid ({cx:.1},{cy:.1}) lies outside site `{}`", s.name));
        }
    }
    Ok(())
}

/// Validates Port and Site names, kinds, genders, directions, frame orientations, occupancy, and positions across LODs.
pub fn lod_interfaces_consistent(lods: &[(&str, &Made)], pos_tol_mm: f64) -> Result<(), String> {
    if lods.len() < 2 { return Ok(()); }
    let (ref_name, ref_m) = lods[0];
    for &(lname, lm) in &lods[1..] {
        if ref_m.ports.len() != lm.ports.len() {
            return Err(format!("lod_interfaces_consistent: port count mismatch {ref_name}={} vs {lname}={}", ref_m.ports.len(), lm.ports.len()));
        }
        for rp in &ref_m.ports {
            let Some(lp) = lm.ports.iter().find(|p| p.name == rp.name) else {
                return Err(format!("lod_interfaces_consistent: `{lname}` missing port `{}` present in `{ref_name}`", rp.name));
            };
            if rp.kind != lp.kind || rp.gender != lp.gender {
                return Err(format!("lod_interfaces_consistent: port `{}` kind/gender mismatch ({}/{}) vs ({}/{})", rp.name, rp.kind, rp.gender, lp.kind, lp.gender));
            }
            if (rp.size - lp.size).abs() > 0.02 * rp.size.max(lp.size) + 0.5 {
                return Err(format!("lod_interfaces_consistent: port `{}` size {:.1} vs {:.1}", rp.name, rp.size, lp.size));
            }
            if (rp.radius - lp.radius).abs() > 0.02 * rp.radius.max(lp.radius) + 0.5 {
                return Err(format!("lod_interfaces_consistent: port `{}` radius {:.1} vs {:.1}", rp.name, rp.radius, lp.radius));
            }
            if dot(unit(rp.dir), unit(lp.dir)) < 0.995 {
                return Err(format!("lod_interfaces_consistent: port `{}` dir {:?} vs {:?}", rp.name, rp.dir, lp.dir));
            }
            if len(sub(rp.pos, lp.pos)) > pos_tol_mm {
                return Err(format!("lod_interfaces_consistent: port `{}` pos shifted {:.2} mm > {pos_tol_mm:.2} mm", rp.name, len(sub(rp.pos, lp.pos))));
            }
        }
        if ref_m.sites.len() != lm.sites.len() {
            return Err(format!("lod_interfaces_consistent: site count mismatch {ref_name}={} vs {lname}={}", ref_m.sites.len(), lm.sites.len()));
        }
        for rs in &ref_m.sites {
            let Some(ls) = lm.sites.iter().find(|s| s.name == rs.name) else {
                return Err(format!("lod_interfaces_consistent: `{lname}` missing site `{}` present in `{ref_name}`", rs.name));
            };
            if dot(unit(rs.at.z), unit(ls.at.z)) < 0.995 || dot(unit(rs.at.x), unit(ls.at.x)) < 0.995 {
                return Err(format!("lod_interfaces_consistent: site `{}` frame orientation changed between `{ref_name}` and `{lname}`", rs.name));
            }
            if len(sub(rs.at.t, ls.at.t)) > pos_tol_mm {
                return Err(format!("lod_interfaces_consistent: site `{}` pos shifted {:.2} mm > {pos_tol_mm:.2} mm", rs.name, len(sub(rs.at.t, ls.at.t))));
            }
            if (rs.size[0] - ls.size[0]).abs() > 0.02 * rs.size[0].max(1.0) + 2.0 || (rs.size[1] - ls.size[1]).abs() > 0.02 * rs.size[1].max(1.0) + 2.0 {
                return Err(format!("lod_interfaces_consistent: site `{}` size {:?} vs {:?}", rs.name, rs.size, ls.size));
            }
            if rs.taken.len() != ls.taken.len() {
                return Err(format!("lod_interfaces_consistent: site `{}` occupancy count {} vs {}", rs.name, rs.taken.len(), ls.taken.len()));
            }
        }
    }
    Ok(())
}

/// Measured surface-to-surface clearance (mm) between two solid groups.
/// Returns a negative value (`-vol.cbrt()`) when any pair intersects (`> 0.05 mm3`),
/// otherwise the minimum exact BVH triangle-to-triangle distance.
pub fn surface_clearance(a: &[Part], b: &[Part]) -> Result<f64, String> {
    Ok(surface_clearance_pair(a, b)?.0)
}

fn surface_clearance_pair(a: &[Part], b: &[Part]) -> Result<(f64, String, String), String> {
    if a.is_empty() || b.is_empty() {
        return Err("surface_clearance: both part groups must be non-empty".into());
    }
    let mut best = f64::MAX;
    let mut best_a = String::new();
    let mut best_b = String::new();
    for pa in a {
        for pb in b {
            let vol = intersection_volume(pa, pb).unwrap_or(0.0);
            if vol > 0.05 {
                let d = -vol.cbrt();
                if d < best {
                    best = d;
                    best_a = pa.name.clone();
                    best_b = pb.name.clone();
                }
            } else {
                let d = min_distance(pa, pb);
                if d < best {
                    best = d;
                    best_a = pa.name.clone();
                    best_b = pb.name.clone();
                }
            }
        }
    }
    Ok((best, best_a, best_b))
}

/// Fail loudly when measured surface-to-surface clearance between `a` and `b` falls below `min_mm`.
pub fn require_clearance(a: &[Part], b: &[Part], min_mm: f64, label: &str) -> Result<f64, String> {
    if !min_mm.is_finite() || min_mm < 0.0 {
        return Err(format!("require_clearance '{label}': min_mm must be finite and >= 0 (got {min_mm})"));
    }
    let (d, na, nb) = surface_clearance_pair(a, b)?;
    if d < min_mm {
        if d < 0.0 {
            return Err(format!(
                "clearance violation '{label}': `{na}` intersects `{nb}` (equivalent overlap {:.2} mm; require >= {min_mm:.2} mm)",
                -d
            ));
        }
        return Err(format!(
            "clearance violation '{label}': `{na}` to `{nb}` measured {d:.2} mm < required {min_mm:.2} mm"
        ));
    }
    Ok(d)
}

/// Proportion and affinity-health audit metrics for mast/lamppost installations.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MastProportionReport {
    pub pole_height_mm: f64,
    pub highest_mount_z_mm: f64,
    pub dead_upper_shaft_ratio: f64,
    pub overhang_lowest_z_mm: Option<f64>,
    pub bolt_overhang_failures: usize,
}

/// Audit a composed mast assembly (`pole_prefix.*` + attached arms/plates/luminaires) for
/// dead upper pole stickout, pedestrian headroom clearance, and unsupported bolt overhangs.
pub fn audit_mast_installation(
    made: &crate::Made,
    pole_prefix: &str,
    shaft_clear_r_mm: f64,
    max_dead_top_ratio: f64,
    min_headroom_mm: f64,
) -> Result<MastProportionReport, String> {
    let pfx = format!("{pole_prefix}.");
    let pole_parts: Vec<&Part> = made.parts.iter().filter(|p| p.name.starts_with(&pfx)).collect();
    if pole_parts.is_empty() {
        return Err(format!("audit_mast_installation: no parts with prefix `{pfx}`"));
    }
    let (p_lo, p_hi) = (
        pole_parts.iter().map(|p| p.bounds().0[2]).fold(f64::MAX, f64::min),
        pole_parts.iter().map(|p| p.bounds().1[2]).fold(f64::MIN, f64::max),
    );
    let pole_height_mm = (p_hi - p_lo).max(1.0);
    let mut highest_mount_z_mm = p_lo;
    let mut bolt_overhang_failures = 0usize;
    for tr in &made.traces {
        if tr.host_endpoint.starts_with(&pfx) || tr.child.starts_with(&pfx) {
            highest_mount_z_mm = highest_mount_z_mm.max(tr.world_pos[2]);
        }
        if let Some([mx, my]) = tr.bolt_margin_mm {
            if mx < -0.5 || my < -0.5 {
                bolt_overhang_failures += 1;
            }
        }
    }
    // Fall back to attached non-pole parts' top mount elevation if traces were omitted
    if highest_mount_z_mm <= p_lo + 1.0 {
        for p in &made.parts {
            if !p.name.starts_with(&pfx) {
                highest_mount_z_mm = highest_mount_z_mm.max(p.bounds().1[2].min(p_hi));
            }
        }
    }
    let dead_upper_shaft_ratio = ((p_hi - highest_mount_z_mm).max(0.0)) / pole_height_mm;
    let mut overhang_lowest_z_mm: Option<f64> = None;
    for p in &made.parts {
        if p.name.starts_with(&pfx) {
            continue;
        }
        let (lo, hi) = p.bounds();
        let max_r = lo[0].abs().max(hi[0].abs()).hypot(lo[1].abs().max(hi[1].abs()));
        if max_r > shaft_clear_r_mm {
            overhang_lowest_z_mm = Some(match overhang_lowest_z_mm {
                Some(prev) => prev.min(lo[2]),
                None => lo[2],
            });
        }
    }
    let rep = MastProportionReport {
        pole_height_mm,
        highest_mount_z_mm,
        dead_upper_shaft_ratio,
        overhang_lowest_z_mm,
        bolt_overhang_failures,
    };
    if bolt_overhang_failures > 0 {
        return Err(format!(
            "audit_mast_installation: {bolt_overhang_failures} trace(s) have unsupported bolt overhang"
        ));
    }
    if dead_upper_shaft_ratio > max_dead_top_ratio {
        return Err(format!(
            "audit_mast_installation: dead upper shaft ratio {:.1}% exceeds {:.1}% (pole {:.0} mm, highest mount {:.0} mm)",
            dead_upper_shaft_ratio * 100.0,
            max_dead_top_ratio * 100.0,
            pole_height_mm,
            highest_mount_z_mm
        ));
    }
    if let Some(low_z) = overhang_lowest_z_mm {
        if low_z < min_headroom_mm {
            return Err(format!(
                "audit_mast_installation: overhanging hardware drops to Z={low_z:.0} mm < min headroom {min_headroom_mm:.0} mm"
            ));
        }
    }
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;
    const M: Material = FITTING;
    fn box_part(name: &str, lo: V3, hi: V3) -> Part {
        let v = (0..8).map(|i| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]).collect();
        Part::from_tris(name, M, v, vec![[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]])
    }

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

    #[test]
    fn mating_contact_rejects_gaps_single_point_touch_and_accepts_flush_flange() {
        let f_a = Frame::at([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        let f_b = Frame::at([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        let flange_a = Part::rod("flange_a", M, f_a, 100.0, -20.0, 0.0, 32);
        let flange_b_ok = Part::rod("flange_b", M, f_b, 100.0, 0.0, 20.0, 32);
        let flange_b_gap = Part::rod("flange_b", M, f_b, 100.0, 44.1, 64.1, 32);
        let pin_b = Part::rod("pin", M, f_b, 3.0, 0.0, 20.0, 16);
        let prof = ConnectorProfile::CircularFlange { radius_mm: 100.0, tol_mm: 5.0 };

        assert!(mating_contact(&[flange_a.clone()], &[flange_b_ok], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 2.0, 50.0, 0.7, Some(&prof)).is_ok());
        assert!(mating_contact(&[flange_a.clone()], &[flange_b_gap], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 2.0, 50.0, 0.7, Some(&prof)).is_err());
        assert!(mating_contact(&[flange_a], &[pin_b], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 2.0, 50.0, 0.7, Some(&prof)).is_err());

        // TongueSocket checks bearing shoulders surrounding a central tongue/recessed socket
        let key_w = 80.0;
        let male_shoulder = box_part("m_sh", [-100.0, -140.0, -60.0], [0.0, 140.0, 60.0]);
        let male_tongue = box_part("m_key", [0.0, -37.0, -50.0], [30.0, 37.0, 50.0]);
        let female_body = box_part("f_body", [0.0, -140.0, -60.0], [100.0, 140.0, 60.0]);
        let female_pocket = box_part("f_cut", [-2.0, -40.0, -55.0], [34.0, 40.0, 55.0]);
        let female_socket = crate::csg::cut(&female_body, &[female_pocket]).unwrap();
        let ts_prof = ConnectorProfile::TongueSocket { key_width_mm: key_w, clearance_mm: 3.0 };
        assert!(mating_contact(&[male_shoulder.clone(), male_tongue.clone()], &[female_socket.clone()], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 4.0, 40.0, 0.7, Some(&ts_prof)).is_ok());
        let female_gapped = Part { v: female_socket.v.iter().map(|v| [v[0] + 12.0, v[1], v[2]]).collect(), ..female_socket };
        assert!(mating_contact(&[male_shoulder, male_tongue], &[female_gapped], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 4.0, 40.0, 0.7, Some(&ts_prof)).is_err());
    }

    #[test]
    fn no_penetration_catches_overlap_and_allows_seated_contact() {
        let a = box_part("tire", [0.0, 0.0, 0.0], [100.0, 100.0, 100.0]);
        let b_pen = box_part("bed", [80.0, 0.0, 0.0], [180.0, 100.0, 100.0]);
        let b_ok = box_part("bed", [100.0, 0.0, 0.0], [200.0, 100.0, 100.0]);
        assert!(no_penetration(&[a.clone()], &[b_pen], ContactMode::Rotating, 1.0).is_err());
        assert!(no_penetration(&[a], &[b_ok], ContactMode::Seated, 1.0).is_ok());
    }

    #[test]
    fn attachment_connected_checks_prefixes_and_subshells() {
        let trunk = box_part("branch_trunk", [-10.0, -10.0, 0.0], [10.0, 10.0, 100.0]);
        let leaf_ok = box_part("leaf_ok", [10.0, -5.0, 40.0], [30.0, 5.0, 50.0]);
        let leaf_float = box_part("leaf_bad", [95.0, -5.0, 40.0], [120.0, 5.0, 50.0]);
        let combined_leaves = crate::csg::join(&[leaf_ok.clone(), leaf_float]).unwrap();
        // Empty prefix fails
        assert!(attachment_connected(&[trunk.clone(), leaf_ok.clone()], &["missing"], &["leaf"], None, 1.0).is_err());
        assert!(attachment_connected(&[trunk.clone(), leaf_ok.clone()], &["branch"], &["missing"], None, 1.0).is_err());
        // Connected passes
        assert!(attachment_connected(&[trunk.clone(), leaf_ok], &["branch"], &["leaf"], None, 1.0).is_ok());
        // Detached sub-shell inside merged leaf part fails!
        assert!(attachment_connected(&[trunk, combined_leaves], &["branch"], &["leaf"], None, 1.0).is_err());
    }

    #[test]
    fn opening_clear_distinguishes_solid_plug_from_through_hole_and_occupied_socket() {
        let slab = box_part("head", [-30.0, -30.0, 0.0], [30.0, 30.0, 40.0]);
        let hole = Part::rod("eye", M, Frame::at([0.0, 0.0, -1.0], [0.0, 0.0, 1.0]), 10.0, 0.0, 42.0, 24);
        let holed = crate::csg::cut(&slab, &[hole]).unwrap();
        assert!(opening_clear(&[slab.clone()], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 8.0, 40.0, OpeningKind::ThroughPassage).is_err());
        assert!(opening_clear(&[holed.clone()], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 8.0, 40.0, OpeningKind::ThroughPassage).is_ok());
        let tenon = Part::rod("handle_tenon", M, Frame::at([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), 9.5, 0.0, 40.0, 24);
        assert!(opening_clear(&[holed, tenon], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 8.0, 40.0, OpeningKind::OccupiedSocket { seated_part_prefix: "handle" }).is_ok());
    }

    #[test]
    fn site_valid_rejects_hollow_rim_and_obstructed_site_and_accepts_flat_patch() {
        let ring = Part::ring("guard", M, Frame::at([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), &[(45.0, 0.0), (50.0, 0.0), (50.0, 40.0), (45.0, 40.0)], 32);
        let hollow_top = Site::new("top", [0.0, 0.0, 1.0], [0.0, 0.0, 40.0], [90.0, 90.0]);
        assert!(site_valid(&[ring], &hollow_top, 2.0, 0.6, 50.0, Some([40.0, 40.0])).is_err());

        let deck = box_part("deck", [-100.0, -100.0, 0.0], [100.0, 100.0, 20.0]);
        let spire = box_part("spire", [-10.0, -10.0, 20.0], [10.0, 10.0, 100.0]);
        let ok_site = Site::new("top", [0.0, 0.0, 1.0], [0.0, 0.0, 20.0], [180.0, 180.0]);
        assert!(site_valid(&[deck.clone()], &ok_site, 2.0, 0.8, 50.0, Some([100.0, 100.0])).is_ok());
        assert!(site_valid(&[deck, spire], &ok_site, 2.0, 0.8, 50.0, Some([100.0, 100.0])).is_err());
    }

    #[test]
    fn ground_contact_valid_rejects_isolated_points_and_accepts_tread_patch() {
        let needle1 = box_part("p1", [-100.0, -1.0, 0.0], [-99.0, 0.0, 50.0]);
        let needle2 = box_part("p2", [99.0, -1.0, 0.0], [100.0, 0.0, 50.0]);
        assert!(ground_contact_valid(&[needle1, needle2], None, 2.0, 50.0, 50.0, 500.0).is_err());

        let pad = box_part("tread", [-100.0, -80.0, 0.0], [100.0, 80.0, 40.0]);
        let gsite = Site::new("ground", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [240.0, 200.0]);
        assert!(ground_contact_valid(&[pad], Some(&gsite), 2.0, 150.0, 120.0, 20_000.0).is_ok());
    }

    #[test]
    fn swept_clearance_detects_combined_steering_plus_spin_collision() {
        let wheel = box_part("wheel", [0.0, -100.0, 0.0], [40.0, 100.0, 200.0]);
        let fender = box_part("fender", [60.0, -120.0, 0.0], [90.0, 120.0, 220.0]);
        let m_steer = crate::csg::Motion {
            parts: vec!["wheel".into()],
            turn: true,
            o: [0.0, 0.0, 100.0],
            axis: [0.0, 0.0, 1.0],
            from: -35.0,
            to: 35.0,
        };
        assert!(swept_clearance_between(&[wheel], &[fender], &[m_steer], 2.0).is_err());
    }

    #[test]
    fn lod_interfaces_consistent_catches_dropped_sites_and_flipped_dirs() {
        let m0 = Made {
            parts: vec![box_part("p", [0.0; 3], [10.0; 3])],
            ports: vec![Port { name: "a".into(), pos: [0.0, 0.0, 10.0], dir: [0.0, 0.0, 1.0], radius: 5.0, kind: "pipe".into(), size: 10.0, gender: "male".into(), footprint: None, bolt_span: None }],
            frames: vec![],
            sites: vec![Site::new("top", [0.0, 0.0, 1.0], [5.0, 5.0, 10.0], [10.0, 10.0])],
            path: vec![],
            motions: vec![],
            traces: vec![],
            report: serde_json::Value::Null,
        };
        let m1_ok = Made {
            parts: m0.parts.clone(),
            ports: m0.ports.clone(),
            frames: vec![],
            sites: m0.sites.clone(),
            path: vec![],
            motions: vec![],
            traces: vec![],
            report: serde_json::Value::Null,
        };
        let mut m1_bad = Made {
            parts: m0.parts.clone(),
            ports: m0.ports.clone(),
            frames: vec![],
            sites: vec![],
            path: vec![],
            motions: vec![],
            traces: vec![],
            report: serde_json::Value::Null,
        };
        assert!(lod_interfaces_consistent(&[("hero", &m0), ("draft", &m1_ok)], 2.0).is_ok());
        assert!(lod_interfaces_consistent(&[("hero", &m0), ("draft", &m1_bad)], 2.0).is_err());
        m1_bad.sites = m0.sites.clone();
        m1_bad.ports[0].dir = [0.0, 1.0, 0.0];
        assert!(lod_interfaces_consistent(&[("hero", &m0), ("draft", &m1_bad)], 2.0).is_err());
    }

    #[test]
    fn interior_or_non_manifold_check_catches_buried_shell() {
        let outer = box_part("outer", [-20.0; 3], [20.0; 3]);
        let inner = box_part("inner", [-5.0; 3], [5.0; 3]);
        let mut combined = outer.clone();
        let base = combined.v.len() as u32;
        combined.v.extend(inner.v);
        combined.t.extend(inner.t.into_iter().map(|t| t.map(|k| k + base)));
        combined.uv.extend(inner.uv);
        assert!(outer.interior_or_non_manifold_check().is_none());
        assert!(combined.interior_or_non_manifold_check().is_some());
    }

    #[test]
    fn assembly_connected_detects_floating_and_ignores_separable() {
        let base = box_part("base", [-20.0, -20.0, 0.0], [20.0, 20.0, 10.0]);
        let stud = box_part("stud", [-5.0, -5.0, 10.2], [5.0, 5.0, 20.0]);
        let floating = box_part("floating", [50.0, 0.0, 0.0], [60.0, 10.0, 10.0]);
        assert!(assembly_connected(&[base.clone(), stud.clone()], &[], 0.6).is_ok());
        assert!(assembly_connected(&[base.clone(), stud.clone(), floating.clone()], &[], 0.6).is_err());
        assert!(assembly_connected(&[base, stud, floating], &["floating"], 0.6).is_ok());
    }

    #[test]
    fn surface_clearance_and_require_clearance_catch_tight_gaps_and_overlaps() {
        let a = box_part("lens", [0.0, 0.0, 0.0], [100.0, 100.0, 10.0]);
        let b_ok = box_part("cage_ok", [0.0, 0.0, 22.0], [100.0, 100.0, 26.0]);
        let b_tight = box_part("cage_tight", [0.0, 0.0, 11.4], [100.0, 100.0, 15.0]);
        let b_hit = box_part("cage_hit", [20.0, 20.0, 6.0], [80.0, 80.0, 18.0]);

        let d_ok = require_clearance(&[a.clone()], &[b_ok], 8.0, "cage_to_lens").unwrap();
        assert!((d_ok - 12.0).abs() < 0.05, "expected ~12 mm, got {d_ok}");
        let err_tight = require_clearance(&[a.clone()], &[b_tight], 8.0, "cage_to_lens").unwrap_err();
        assert!(err_tight.contains("1.40 mm") && err_tight.contains("8.00 mm"), "bad tight err: {err_tight}");
        let err_hit = require_clearance(&[a], &[b_hit], 2.0, "cage_to_lens").unwrap_err();
        assert!(err_hit.contains("intersects"), "bad hit err: {err_hit}");
    }

    #[test]
    fn hex_bolt_washer_on_lathe_disc_at_hero_has_zero_uv_faults() {
        let prev = crate::quality::tol();
        crate::quality::set(Some(0.02));
        let disc = Part::ring(
            "flange_disc",
            M,
            Frame::at([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            &[(1.8, 0.0), (60.0, 0.0), (60.0, 14.0), (1.8, 14.0)],
            48,
        );
        let bolt = crate::fastener::hex_bolt_washer("b0", crate::ZINC, [42.0, 0.0, 14.0], [0.0, 0.0, 1.0], 8.0, 2).unwrap();
        let mut all = vec![disc];
        all.extend(bolt);
        let joined = crate::csg::join(&all).unwrap();
        crate::quality::set(prev);
        let faults = joined.faults();
        assert!(faults.is_empty(), "hero bolted disc faults: {faults:?}");
    }
}
