//! Reusable triangle BVH for fast exact closest-point, raycast, overlap, and branch-and-bound distance queries.
use crate::*;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(Clone, Copy, Debug)]
pub struct BvhTri {
    pub part_idx: usize,
    pub tri_idx: usize,
    pub pts: [V3; 3],
    pub nrm: V3,
    pub uv: [[f64; 2]; 3],
    pub lo: V3,
    pub hi: V3,
    pub center: V3,
}

#[derive(Clone, Debug)]
pub struct BvhNode {
    pub lo: V3,
    pub hi: V3,
    pub left: usize,
    pub right: usize,
    pub start: usize,
    pub count: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct ClosestHit {
    pub point: V3,
    pub normal: V3,
    pub dist: f64,
    pub part_idx: usize,
    pub tri_idx: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub t: f64,
    pub normal: V3,
    pub part_idx: usize,
    pub tri_idx: usize,
}

/// Fast AABB-hierarchy BVH over one or more `Part` meshes.
#[derive(Clone, Debug)]
pub struct MeshBvh {
    pub tris: Vec<BvhTri>,
    pub nodes: Vec<BvhNode>,
    pub part_bounds: Vec<(V3, V3)>,
}

#[inline]
pub fn aabb_point_dist_sq(lo: V3, hi: V3, p: V3) -> f64 {
    let dx = (lo[0] - p[0]).max(p[0] - hi[0]).max(0.0);
    let dy = (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0);
    let dz = (lo[2] - p[2]).max(p[2] - hi[2]).max(0.0);
    dx * dx + dy * dy + dz * dz
}

#[inline]
pub fn aabb_aabb_dist_sq(a_lo: V3, a_hi: V3, b_lo: V3, b_hi: V3) -> f64 {
    let dx = (a_lo[0] - b_hi[0]).max(b_lo[0] - a_hi[0]).max(0.0);
    let dy = (a_lo[1] - b_hi[1]).max(b_lo[1] - a_hi[1]).max(0.0);
    let dz = (a_lo[2] - b_hi[2]).max(b_lo[2] - a_hi[2]).max(0.0);
    dx * dx + dy * dy + dz * dz
}

#[inline]
fn aabb_overlap_pad(a_lo: V3, a_hi: V3, b_lo: V3, b_hi: V3, pad: f64) -> bool {
    a_lo[0] <= b_hi[0] + pad
        && b_lo[0] <= a_hi[0] + pad
        && a_lo[1] <= b_hi[1] + pad
        && b_lo[1] <= a_hi[1] + pad
        && a_lo[2] <= b_hi[2] + pad
        && b_lo[2] <= a_hi[2] + pad
}

#[inline]
fn ray_aabb_slab(o: V3, d: V3, lo: V3, hi: V3, mut tmin: f64, mut tmax: f64) -> Option<f64> {
    for k in 0..3 {
        if d[k].abs() < 1e-18 {
            if o[k] < lo[k] || o[k] > hi[k] {
                return None;
            }
        } else {
            let inv = 1.0 / d[k];
            let mut t1 = (lo[k] - o[k]) * inv;
            let mut t2 = (hi[k] - o[k]) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmax < tmin {
                return None;
            }
        }
    }
    Some(tmin)
}

/// Exact squared distance between two 3D line segments `[p1, q1]` and `[p2, q2]` (Ericson, RTCD).
pub fn seg_seg_dist_sq(p1: V3, q1: V3, p2: V3, q2: V3) -> f64 {
    let d1 = sub(q1, p1);
    let d2 = sub(q2, p2);
    let r = sub(p1, p2);
    let a = dot(d1, d1);
    let e = dot(d2, d2);
    let f = dot(d2, r);
    let eps = 1e-18;
    let (s, t) = if a <= eps && e <= eps {
        (0.0, 0.0)
    } else if a <= eps {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = dot(d1, r);
        if e <= eps {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = dot(d1, d2);
            let denom = a * e - b * b;
            let mut s = if denom.abs() > eps {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    let c1 = add(p1, mul(d1, s));
    let c2 = add(p2, mul(d2, t));
    let diff = sub(c1, c2);
    dot(diff, diff)
}

/// Exact squared surface-to-surface distance between two triangles (0.0 if they intersect).
pub fn tri_tri_dist_sq(a: [V3; 3], b: [V3; 3]) -> f64 {
    for (p, q) in [(a, b), (b, a)] {
        for k in 0..3 {
            let d = sub(p[(k + 1) % 3], p[k]);
            if crate::touch::hit(p[k], d, q).is_some_and(|x| (-1e-9..=1.0 + 1e-9).contains(&x)) {
                return 0.0;
            }
        }
    }
    let mut best = f64::MAX;
    for k in 0..3 {
        let pa = crate::touch::on_tri(a[k], b);
        let da = sub(a[k], pa);
        best = best.min(dot(da, da));
        let pb = crate::touch::on_tri(b[k], a);
        let db = sub(b[k], pb);
        best = best.min(dot(db, db));
    }
    for i in 0..3 {
        for j in 0..3 {
            let d2 = seg_seg_dist_sq(a[i], a[(i + 1) % 3], b[j], b[(j + 1) % 3]);
            if d2 < best {
                best = d2;
            }
        }
    }
    best
}

#[derive(Clone, Copy)]
struct HeapEntry {
    d2: f64,
    a: usize,
    b: usize,
}
impl PartialEq for HeapEntry {
    fn eq(&self, o: &Self) -> bool {
        self.d2 == o.d2
    }
}
impl Eq for HeapEntry {}
impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for HeapEntry {
    fn cmp(&self, o: &Self) -> Ordering {
        // Min-heap: smaller distance has higher priority.
        o.d2.total_cmp(&self.d2)
    }
}

impl MeshBvh {
    pub fn from_part(part: &Part) -> Self {
        Self::from_parts(std::slice::from_ref(part))
    }

    pub fn from_parts(parts: &[Part]) -> Self {
        let total_tris: usize = parts.iter().map(|p| p.t.len()).sum();
        let mut tris = Vec::with_capacity(total_tris);
        let mut part_bounds = Vec::with_capacity(parts.len());
        for (pi, p) in parts.iter().enumerate() {
            part_bounds.push(p.bounds());
            for (ti, t) in p.t.iter().enumerate() {
                let pts = [p.v[t[0] as usize], p.v[t[1] as usize], p.v[t[2] as usize]];
                let cr = cross(sub(pts[1], pts[0]), sub(pts[2], pts[0]));
                let area2 = len(cr);
                if area2 < 1e-12 {
                    continue;
                }
                let nrm = mul(cr, 1.0 / area2);
                let mut lo = [f64::MAX; 3];
                let mut hi = [f64::MIN; 3];
                for q in &pts {
                    for k in 0..3 {
                        lo[k] = lo[k].min(q[k]);
                        hi[k] = hi[k].max(q[k]);
                    }
                }
                let center = mul(add(pts[0], add(pts[1], pts[2])), 1.0 / 3.0);
                let uv = p.uv.get(ti).copied().unwrap_or([[0.0; 2]; 3]);
                tris.push(BvhTri { part_idx: pi, tri_idx: ti, pts, nrm, uv, lo, hi, center });
            }
        }
        let mut nodes = Vec::new();
        if !tris.is_empty() {
            let n = tris.len();
            Self::build_node(&mut tris, &mut nodes, 0, n);
        }
        Self { tris, nodes, part_bounds }
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    pub fn root_bounds(&self) -> Option<(V3, V3)> {
        self.nodes.first().map(|n| (n.lo, n.hi))
    }

    fn build_node(tris: &mut [BvhTri], nodes: &mut Vec<BvhNode>, start: usize, end: usize) -> usize {
        let mut lo = [f64::MAX; 3];
        let mut hi = [f64::MIN; 3];
        let mut clo = [f64::MAX; 3];
        let mut chi = [f64::MIN; 3];
        for t in &tris[start..end] {
            for k in 0..3 {
                lo[k] = lo[k].min(t.lo[k]);
                hi[k] = hi[k].max(t.hi[k]);
                clo[k] = clo[k].min(t.center[k]);
                chi[k] = chi[k].max(t.center[k]);
            }
        }
        let count = end - start;
        let idx = nodes.len();
        nodes.push(BvhNode { lo, hi, left: 0, right: 0, start, count });
        if count <= 6 {
            return idx;
        }
        let ext = [chi[0] - clo[0], chi[1] - clo[1], chi[2] - clo[2]];
        let axis = if ext[0] >= ext[1] && ext[0] >= ext[2] {
            0
        } else if ext[1] >= ext[2] {
            1
        } else {
            2
        };
        if ext[axis] < 1e-9 {
            return idx;
        }
        let mid = start + count / 2;
        tris[start..end].select_nth_unstable_by(count / 2, |a, b| a.center[axis].total_cmp(&b.center[axis]));
        let left = Self::build_node(tris, nodes, start, mid);
        let right = Self::build_node(tris, nodes, mid, end);
        nodes[idx].left = left;
        nodes[idx].right = right;
        nodes[idx].count = 0;
        idx
    }

    /// Nearest triangle surface point to `p` within `max_dist`.
    pub fn closest_point(&self, p: V3, max_dist: f64) -> Option<ClosestHit> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best_d2 = max_dist * max_dist;
        let mut best: Option<ClosestHit> = None;
        let mut stack = Vec::with_capacity(64);
        let root_d2 = aabb_point_dist_sq(self.nodes[0].lo, self.nodes[0].hi, p);
        if root_d2 <= best_d2 {
            stack.push((0usize, root_d2));
        }
        while let Some((ni, d2_lb)) = stack.pop() {
            if d2_lb > best_d2 {
                continue;
            }
            let node = &self.nodes[ni];
            if node.count > 0 {
                for t in &self.tris[node.start..node.start + node.count] {
                    if aabb_point_dist_sq(t.lo, t.hi, p) > best_d2 {
                        continue;
                    }
                    let q = crate::touch::on_tri(p, t.pts);
                    let diff = sub(p, q);
                    let d2 = dot(diff, diff);
                    if d2 < best_d2 || (best.is_none() && d2 <= best_d2) {
                        best_d2 = d2;
                        best = Some(ClosestHit {
                            point: q,
                            normal: t.nrm,
                            dist: d2.sqrt(),
                            part_idx: t.part_idx,
                            tri_idx: t.tri_idx,
                        });
                    }
                }
            } else {
                let dl = aabb_point_dist_sq(self.nodes[node.left].lo, self.nodes[node.left].hi, p);
                let dr = aabb_point_dist_sq(self.nodes[node.right].lo, self.nodes[node.right].hi, p);
                if dl <= dr {
                    if dr <= best_d2 {
                        stack.push((node.right, dr));
                    }
                    if dl <= best_d2 {
                        stack.push((node.left, dl));
                    }
                } else {
                    if dl <= best_d2 {
                        stack.push((node.left, dl));
                    }
                    if dr <= best_d2 {
                        stack.push((node.right, dr));
                    }
                }
            }
        }
        best
    }

    /// Nearest ray hit along `o + t * d` with `t_min <= t <= t_max`.
    pub fn raycast_first(&self, o: V3, d: V3, t_min: f64, t_max: f64) -> Option<RayHit> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best_t = t_max;
        let mut best: Option<RayHit> = None;
        let mut stack = Vec::with_capacity(64);
        if let Some(th) = ray_aabb_slab(o, d, self.nodes[0].lo, self.nodes[0].hi, t_min, best_t) {
            stack.push((0usize, th));
        }
        while let Some((ni, th_lb)) = stack.pop() {
            if th_lb > best_t {
                continue;
            }
            let node = &self.nodes[ni];
            if node.count > 0 {
                for t in &self.tris[node.start..node.start + node.count] {
                    if let Some(ht) = crate::touch::hit(o, d, t.pts) {
                        if ht >= t_min && ht <= best_t {
                            best_t = ht;
                            best = Some(RayHit {
                                t: ht,
                                normal: t.nrm,
                                part_idx: t.part_idx,
                                tri_idx: t.tri_idx,
                            });
                        }
                    }
                }
            } else {
                let hl = ray_aabb_slab(o, d, self.nodes[node.left].lo, self.nodes[node.left].hi, t_min, best_t);
                let hr = ray_aabb_slab(o, d, self.nodes[node.right].lo, self.nodes[node.right].hi, t_min, best_t);
                match (hl, hr) {
                    (Some(a), Some(b)) if a <= b => {
                        stack.push((node.right, b));
                        stack.push((node.left, a));
                    }
                    (Some(a), Some(b)) => {
                        stack.push((node.left, a));
                        stack.push((node.right, b));
                    }
                    (Some(a), None) => stack.push((node.left, a)),
                    (None, Some(b)) => stack.push((node.right, b)),
                    (None, None) => {}
                }
            }
        }
        best
    }

    /// Count forward ray intersections (`t > 0.0`) for odd/even containment queries.
    pub fn raycast_count(&self, o: V3, d: V3) -> usize {
        if self.nodes.is_empty() {
            return 0;
        }
        let mut count = 0usize;
        let mut stack = Vec::with_capacity(64);
        if ray_aabb_slab(o, d, self.nodes[0].lo, self.nodes[0].hi, 0.0, f64::MAX).is_some() {
            stack.push(0usize);
        }
        while let Some(ni) = stack.pop() {
            let node = &self.nodes[ni];
            if node.count > 0 {
                for t in &self.tris[node.start..node.start + node.count] {
                    if crate::touch::hit(o, d, t.pts).is_some_and(|x| x > 0.0) {
                        count += 1;
                    }
                }
            } else {
                if ray_aabb_slab(o, d, self.nodes[node.left].lo, self.nodes[node.left].hi, 0.0, f64::MAX).is_some() {
                    stack.push(node.left);
                }
                if ray_aabb_slab(o, d, self.nodes[node.right].lo, self.nodes[node.right].hi, 0.0, f64::MAX).is_some() {
                    stack.push(node.right);
                }
            }
        }
        count
    }

    /// Fast odd/even point-in-solid test matching `Part::holds`.
    pub fn holds(&self, p: V3) -> bool {
        let d = unit([0.3128, 0.5477, 0.7763]);
        self.raycast_count(p, d) % 2 == 1
    }

    /// Signed distance from `p` to the nearest triangle surface (negative inside, positive outside).
    /// Points outside the root AABB skip the odd/even `holds` raycast completely.
    pub fn signed_distance(&self, p: V3, max_dist: f64) -> f64 {
        if self.nodes.is_empty() {
            return max_dist;
        }
        let root = &self.nodes[0];
        let box_d2 = aabb_point_dist_sq(root.lo, root.hi, p);
        if box_d2 > 0.0 {
            if box_d2 > max_dist * max_dist {
                return max_dist;
            }
            return self.closest_point(p, max_dist).map(|h| h.dist).unwrap_or(max_dist);
        }
        let d = self.closest_point(p, max_dist).map(|h| h.dist).unwrap_or(max_dist);
        if self.holds(p) { -d } else { d }
    }

    /// Dual-BVH broadphase returning pairs `(self_idx, other_idx)` into `self.tris` and `other.tris`
    /// whose AABBs overlap within `pad`.
    pub fn overlap_pairs(&self, other: &MeshBvh, pad: f64) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        if self.nodes.is_empty() || other.nodes.is_empty() {
            return out;
        }
        let mut stack = vec![(0usize, 0usize)];
        while let Some((ia, ib)) = stack.pop() {
            let na = &self.nodes[ia];
            let nb = &other.nodes[ib];
            if !aabb_overlap_pad(na.lo, na.hi, nb.lo, nb.hi, pad) {
                continue;
            }
            match (na.count > 0, nb.count > 0) {
                (true, true) => {
                    for i in na.start..na.start + na.count {
                        let ta = &self.tris[i];
                        for j in nb.start..nb.start + nb.count {
                            let tb = &other.tris[j];
                            if aabb_overlap_pad(ta.lo, ta.hi, tb.lo, tb.hi, pad) {
                                out.push((i, j));
                            }
                        }
                    }
                }
                (false, true) => {
                    stack.push((na.left, ib));
                    stack.push((na.right, ib));
                }
                (true, false) => {
                    stack.push((ia, nb.left));
                    stack.push((ia, nb.right));
                }
                (false, false) => {
                    let ext_a = (na.hi[0] - na.lo[0]) + (na.hi[1] - na.lo[1]) + (na.hi[2] - na.lo[2]);
                    let ext_b = (nb.hi[0] - nb.lo[0]) + (nb.hi[1] - nb.lo[1]) + (nb.hi[2] - nb.lo[2]);
                    if ext_a >= ext_b {
                        stack.push((na.left, ib));
                        stack.push((na.right, ib));
                    } else {
                        stack.push((ia, nb.left));
                        stack.push((ia, nb.right));
                    }
                }
            }
        }
        out
    }

    /// Dual-BVH self-broadphase returning unique pairs `(i, j)` with `i < j` into `self.tris`.
    pub fn self_overlap_pairs(&self) -> Vec<(usize, usize)> {
        self.self_overlap_pairs_pad(1e-7)
    }

    /// Dual-BVH self-broadphase returning unique pairs `(i, j)` with `i < j` whose AABBs overlap within `pad`.
    pub fn self_overlap_pairs_pad(&self, pad: f64) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        if self.nodes.is_empty() {
            return out;
        }
        let mut stack = vec![(0usize, 0usize)];
        while let Some((ia, ib)) = stack.pop() {
            let na = &self.nodes[ia];
            let nb = &self.nodes[ib];
            if ia != ib && !aabb_overlap_pad(na.lo, na.hi, nb.lo, nb.hi, pad) {
                continue;
            }
            if ia == ib {
                if na.count > 0 {
                    let end = na.start + na.count;
                    for i in na.start..end {
                        for j in i + 1..end {
                            if aabb_overlap_pad(self.tris[i].lo, self.tris[i].hi, self.tris[j].lo, self.tris[j].hi, pad) {
                                out.push((i, j));
                            }
                        }
                    }
                } else {
                    stack.push((na.left, na.left));
                    stack.push((na.right, na.right));
                    stack.push((na.left, na.right));
                }
            } else {
                match (na.count > 0, nb.count > 0) {
                    (true, true) => {
                        for i in na.start..na.start + na.count {
                            for j in nb.start..nb.start + nb.count {
                                if aabb_overlap_pad(self.tris[i].lo, self.tris[i].hi, self.tris[j].lo, self.tris[j].hi, pad) {
                                    out.push(if i < j { (i, j) } else { (j, i) });
                                }
                            }
                        }
                    }
                    (false, true) => {
                        stack.push((na.left, ib));
                        stack.push((na.right, ib));
                    }
                    (true, false) => {
                        stack.push((ia, nb.left));
                        stack.push((ia, nb.right));
                    }
                    (false, false) => {
                        let ext_a = (na.hi[0] - na.lo[0]) + (na.hi[1] - na.lo[1]) + (na.hi[2] - na.lo[2]);
                        let ext_b = (nb.hi[0] - nb.lo[0]) + (nb.hi[1] - nb.lo[1]) + (nb.hi[2] - nb.lo[2]);
                        if ext_a >= ext_b {
                            stack.push((na.left, ib));
                            stack.push((na.right, ib));
                        } else {
                            stack.push((ia, nb.left));
                            stack.push((ia, nb.right));
                        }
                    }
                }
            }
        }
        out
    }

    /// Exact surface-to-surface minimum distance between two BVHs using branch-and-bound.
    pub fn min_distance_to(&self, other: &MeshBvh) -> f64 {
        if self.nodes.is_empty() || other.nodes.is_empty() {
            return f64::MAX;
        }
        let root_d2 = aabb_aabb_dist_sq(self.nodes[0].lo, self.nodes[0].hi, other.nodes[0].lo, other.nodes[0].hi);
        let mut heap = BinaryHeap::new();
        heap.push(HeapEntry { d2: root_d2, a: 0, b: 0 });
        let mut best_d2 = f64::MAX;
        while let Some(cur) = heap.pop() {
            if cur.d2 >= best_d2 {
                break;
            }
            let na = &self.nodes[cur.a];
            let nb = &other.nodes[cur.b];
            match (na.count > 0, nb.count > 0) {
                (true, true) => {
                    for ta in &self.tris[na.start..na.start + na.count] {
                        for tb in &other.tris[nb.start..nb.start + nb.count] {
                            let lb = aabb_aabb_dist_sq(ta.lo, ta.hi, tb.lo, tb.hi);
                            if lb >= best_d2 {
                                continue;
                            }
                            let d2 = tri_tri_dist_sq(ta.pts, tb.pts);
                            if d2 < best_d2 {
                                best_d2 = d2;
                                if best_d2 <= 1e-18 {
                                    return 0.0;
                                }
                            }
                        }
                    }
                }
                (false, true) => {
                    let dl = aabb_aabb_dist_sq(self.nodes[na.left].lo, self.nodes[na.left].hi, nb.lo, nb.hi);
                    let dr = aabb_aabb_dist_sq(self.nodes[na.right].lo, self.nodes[na.right].hi, nb.lo, nb.hi);
                    if dl < best_d2 {
                        heap.push(HeapEntry { d2: dl, a: na.left, b: cur.b });
                    }
                    if dr < best_d2 {
                        heap.push(HeapEntry { d2: dr, a: na.right, b: cur.b });
                    }
                }
                (true, false) => {
                    let dl = aabb_aabb_dist_sq(na.lo, na.hi, other.nodes[nb.left].lo, other.nodes[nb.left].hi);
                    let dr = aabb_aabb_dist_sq(na.lo, na.hi, other.nodes[nb.right].lo, other.nodes[nb.right].hi);
                    if dl < best_d2 {
                        heap.push(HeapEntry { d2: dl, a: cur.a, b: nb.left });
                    }
                    if dr < best_d2 {
                        heap.push(HeapEntry { d2: dr, a: cur.a, b: nb.right });
                    }
                }
                (false, false) => {
                    let ext_a = (na.hi[0] - na.lo[0]) + (na.hi[1] - na.lo[1]) + (na.hi[2] - na.lo[2]);
                    let ext_b = (nb.hi[0] - nb.lo[0]) + (nb.hi[1] - nb.lo[1]) + (nb.hi[2] - nb.lo[2]);
                    if ext_a >= ext_b {
                        let dl = aabb_aabb_dist_sq(self.nodes[na.left].lo, self.nodes[na.left].hi, nb.lo, nb.hi);
                        let dr = aabb_aabb_dist_sq(self.nodes[na.right].lo, self.nodes[na.right].hi, nb.lo, nb.hi);
                        if dl < best_d2 {
                            heap.push(HeapEntry { d2: dl, a: na.left, b: cur.b });
                        }
                        if dr < best_d2 {
                            heap.push(HeapEntry { d2: dr, a: na.right, b: cur.b });
                        }
                    } else {
                        let dl = aabb_aabb_dist_sq(na.lo, na.hi, other.nodes[nb.left].lo, other.nodes[nb.left].hi);
                        let dr = aabb_aabb_dist_sq(na.lo, na.hi, other.nodes[nb.right].lo, other.nodes[nb.right].hi);
                        if dl < best_d2 {
                            heap.push(HeapEntry { d2: dl, a: cur.a, b: nb.left });
                        }
                        if dr < best_d2 {
                            heap.push(HeapEntry { d2: dr, a: cur.a, b: nb.right });
                        }
                    }
                }
            }
        }
        best_d2.sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_p(name: &str, lo: V3, hi: V3) -> Part {
        let [x0, y0, z0] = lo;
        let [x1, y1, z1] = hi;
        let v = vec![
            [x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0],
            [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1],
        ];
        let t = vec![
            [0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7],
            [0, 1, 5], [0, 5, 4], [2, 3, 7], [2, 7, 6],
            [0, 4, 7], [0, 7, 3], [1, 2, 6], [1, 6, 5],
        ];
        Part::from_tris(name, FITTING, v, t)
    }

    #[test]
    fn bvh_closest_ray_holds_match_brute_force() {
        let a = Part::rod("cyl", FITTING, Frame::at([10.0, -5.0, 0.0], [0.0, 0.0, 1.0]), 25.0, 0.0, 80.0, 24);
        let bvh = MeshBvh::from_part(&a);
        for p in [
            [10.0, -5.0, 40.0],
            [100.0, 0.0, 40.0],
            [34.0, -5.0, 10.0],
            [36.0, -5.0, 10.0],
            [10.0, -5.0, -20.0],
        ] {
            let (bf_pt, _) = a.nearest(p);
            let bv = bvh.closest_point(p, f64::MAX).unwrap();
            assert!((len(sub(p, bf_pt)) - bv.dist).abs() < 1e-6, "p={p:?}");
            assert_eq!(a.holds(p), bvh.holds(p), "holds p={p:?}");
        }
        let rays = [
            ([100.0, -5.0, 40.0], [-1.0, 0.0, 0.0]),
            ([10.0, -5.0, 200.0], [0.0, 0.0, -1.0]),
            ([200.0, 200.0, 200.0], [1.0, 0.0, 0.0]),
        ];
        for (o, d) in rays {
            let bf = a.shoot(o, d).map(|x| x.0);
            let bv = bvh.raycast_first(o, d, -1e-6, f64::MAX).map(|x| x.t);
            match (bf, bv) {
                (Some(x), Some(y)) => assert!((x - y).abs() < 1e-6, "o={o:?} d={d:?}"),
                (None, None) => {}
                other => panic!("mismatch {other:?}"),
            }
        }
    }

    #[test]
    fn bvh_min_distance_and_overlap_pairs_exact() {
        let a = box_p("a", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let b = box_p("b", [13.5, 2.0, 2.0], [20.0, 8.0, 8.0]);
        let c = box_p("c", [9.0, 2.0, 2.0], [15.0, 8.0, 8.0]);
        let (ba, bb, bc) = (MeshBvh::from_part(&a), MeshBvh::from_part(&b), MeshBvh::from_part(&c));
        assert!((ba.min_distance_to(&bb) - 3.5).abs() < 1e-6);
        assert!(ba.min_distance_to(&bc) < 1e-6);
        assert!(ba.overlap_pairs(&bb, 0.6).is_empty());
        assert!(!ba.overlap_pairs(&bc, 0.6).is_empty());
    }

    #[test]
    fn bvh_signed_distance_unit_box() {
        let b = box_p("u", [0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let bvh = MeshBvh::from_part(&b);
        // Deep inside
        assert!((bvh.signed_distance([5.0, 5.0, 5.0], 50.0) + 5.0).abs() < 1e-6);
        assert!((bvh.signed_distance([2.0, 5.0, 5.0], 50.0) + 2.0).abs() < 1e-6);
        // On surface
        assert!(bvh.signed_distance([0.0, 5.0, 5.0], 50.0).abs() < 1e-6);
        // Outside (within root AABB? No, outside -> skips holds raycast)
        assert!((bvh.signed_distance([13.0, 5.0, 5.0], 50.0) - 3.0).abs() < 1e-6);
        // Beyond max_dist
        assert!((bvh.signed_distance([100.0, 5.0, 5.0], 20.0) - 20.0).abs() < 1e-6);
    }
}
