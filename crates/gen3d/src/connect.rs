//! PROTOTYPE (agent/whiteboi/pipes): the systems of a filled room. The ports of the filled boxes are joined into lines
//! (supply, discharge, outlet, drains, power), every run is given a way that hits nothing, and the plan is handed to
//! `room_systems.rhai`, which draws it with the fittings of `_conn.rhai`. Brief: crates/gen3d/tests/proto/systems.md.
//! Rust plans and checks; the look of every fitting is in the scripts.
use crate::compose::Block;
use serde_json::{json, Value};
use shape::*;
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::PI;

const GAP: f64 = 25.0;
const LANE0: f64 = 340.0;
const PITCH: f64 = 300.0;
const TRAY_W: f64 = 150.0;
const TRAY_H: f64 = 60.0;
/// along a wall, counter-clockwise seen from above: south, east, north, west
const U: [V3; 4] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]];
/// out of that wall, into the room
const N: [V3; 4] = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]];
const WALLS: [&str; 4] = ["s", "e", "n", "w"];
const UP: V3 = [0.0, 0.0, 1.0];

/// `GEN3D_OPEN=s,w` leaves walls out of the picture.
pub fn open_wall(w: &str) -> bool { std::env::var("GEN3D_OPEN").is_ok_and(|v| v.split(',').any(|x| x.trim() == w)) }

#[derive(Clone, Debug)]
struct Size { dn: f64, od: f64, big: f64, bend: f64, len: f64, valve: f64, reducer: f64 }
impl Size { fn r(&self) -> f64 { self.od / 2.0 } }
/// The pipe sizes, from the scripts' own table (conn_sizes.rhai reports _conn.rhai's).
fn sizes() -> Result<Vec<Size>, Vec<String>> {
    let m = crate::scene::call("conn_sizes", &json!({}))?;
    let rows = m.report["sizes"].as_array().cloned().unwrap_or_default();
    let v: Vec<Size> = rows.iter().filter_map(|r| Some(Size { dn: r["dn"].as_f64()?, od: r["od"].as_f64()?, big: r["D"].as_f64()?, bend: r["R"].as_f64()?, len: r["len"].as_f64()?, valve: r["valve"].as_f64()?, reducer: r["reducer"].as_f64()? })).collect();
    if v.len() < 3 { return Err(vec!["conn_sizes reports no size table".into()]); }
    Ok(v)
}

#[derive(Clone, Debug)]
struct Bx { id: String, kind: String, lo: V3, hi: V3, front: V3, clear: Option<(V3, V3)>, near: Option<(V3, V3)>, wall: Option<usize> }
#[derive(Clone, Debug)]
struct Ob { lo: V3, hi: V3, id: String }
/// A stretch of a run: a line with a thickness.
#[derive(Clone, Debug)]
pub struct Cap { a: V3, b: V3, r: f64, /** may cross its own machine's box */ own_ok: bool, /** may touch the runs it joins */ join: bool, /** goes through a wall in a sleeve */ sleeve: bool }
#[derive(Clone, Debug)]
pub struct Run { id: String, what: &'static str, caps: Vec<Cap>, own: Option<String>, joins: Vec<String> }
#[derive(Clone, Debug)]
struct Pt { name: String, owner: String, pname: String, pos: V3, dir: V3, kind: String, size: f64 }

struct Ring { c: [V3; 4], l: [f64; 4], z: f64 }
impl Ring {
    fn new(w: f64, d: f64, off: f64, z: f64) -> Ring { let (a, b) = (w / 2.0 - off, d / 2.0 - off); Ring { c: [[-a, -b, z], [a, -b, z], [a, b, z], [-a, b, z]], l: [2.0 * a, 2.0 * b, 2.0 * a, 2.0 * b], z } }
    fn at(&self, j: usize, t: f64) -> V3 { add(self.c[j], mul(U[j], t)) }
    fn s(&self, j: usize, t: f64) -> f64 { self.l[..j].iter().sum::<f64>() + t }
    fn total(&self) -> f64 { self.l.iter().sum() }
    fn foot(&self, j: usize, p: V3) -> f64 { dot(sub(p, self.c[j]), U[j]) }
    /// the point at s (any number), and its wall
    fn pos(&self, s: f64) -> (usize, f64) { let mut s = s.rem_euclid(self.total()); for j in 0..4 { if s <= self.l[j] { return (j, s); } s -= self.l[j]; } (3, self.l[3]) }
    fn p(&self, s: f64) -> V3 { let (j, t) = self.pos(s); self.at(j, t) }
    /// corners passed when going from s0 by `far` (signed), then the end
    fn walk(&self, s0: f64, far: f64) -> Vec<V3> {
        let mut out = vec![];
        let mut cs: Vec<f64> = (0..4).flat_map(|j| { let c = self.s(j, 0.0); [c - self.total(), c, c + self.total(), c + 2.0 * self.total()] }).collect();
        cs.sort_by(|a, b| a.total_cmp(b));
        if far < 0.0 { cs.reverse(); }
        for c in cs { let k = (c - s0) * far.signum(); if k > 1.0 && k < far.abs() - 1.0 { out.push(self.p(c)); } }
        out.push(self.p(s0 + far));
        out
    }
}

fn lo3(a: V3, b: V3) -> V3 { [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])] }
fn hi3(a: V3, b: V3) -> V3 { [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])] }
fn grow(lo: V3, hi: V3, d: f64) -> (V3, V3) { ([lo[0] - d, lo[1] - d, lo[2] - d], [hi[0] + d, hi[1] + d, hi[2] + d]) }
fn overlap(a: &(V3, V3), lo: V3, hi: V3) -> bool { (0..3).all(|i| a.0[i] < hi[i] && lo[i] < a.1[i]) }
/// Does the stretch a-b, r thick, come into the box? Square stretches exactly; slanted ones in short pieces.
fn seg_hits(a: V3, b: V3, r: f64, lo: V3, hi: V3) -> bool {
    let d = sub(b, a);
    let off = (0..3).filter(|&i| d[i].abs() > 0.5).count();
    let n = if off <= 1 { 1 } else { (len(d) / 40.0).ceil() as usize };
    (0..n).any(|k| { let (p, q) = (lerp(a, b, k as f64 / n as f64), lerp(a, b, (k + 1) as f64 / n as f64)); overlap(&grow(lo3(p, q), hi3(p, q), r), lo, hi) })
}
fn pt_box(p: V3, lo: V3, hi: V3) -> f64 { len([(lo[0] - p[0]).max(p[0] - hi[0]).max(0.0), (lo[1] - p[1]).max(p[1] - hi[1]).max(0.0), (lo[2] - p[2]).max(p[2] - hi[2]).max(0.0)]) }
fn seg_box(a: V3, b: V3, lo: V3, hi: V3) -> f64 { let n = (len(sub(b, a)) / 15.0).ceil().max(1.0) as usize; (0..=n).map(|k| pt_box(lerp(a, b, k as f64 / n as f64), lo, hi)).fold(f64::MAX, f64::min) }
fn seg_seg(p1: V3, q1: V3, p2: V3, q2: V3) -> f64 {
    let (d1, d2, r) = (sub(q1, p1), sub(q2, p2), sub(p1, p2));
    let (a, e, f) = (dot(d1, d1), dot(d2, d2), dot(d2, r));
    let (s, t);
    if a <= 1e-9 && e <= 1e-9 { return len(r); }
    if a <= 1e-9 { s = 0.0; t = (f / e).clamp(0.0, 1.0); } else {
        let c = dot(d1, r);
        if e <= 1e-9 { t = 0.0; s = (-c / a).clamp(0.0, 1.0); } else {
            let b = dot(d1, d2); let den = a * e - b * b;
            let mut s0 = if den > 1e-9 { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.0 };
            let mut t0 = (b * s0 + f) / e;
            if t0 < 0.0 { t0 = 0.0; s0 = (-c / a).clamp(0.0, 1.0); } else if t0 > 1.0 { t0 = 1.0; s0 = ((b - c) / a).clamp(0.0, 1.0); }
            s = s0; t = t0;
        }
    }
    len(sub(add(p1, mul(d1, s)), add(p2, mul(d2, t))))
}
/// The corners of a route rounded with bends of one radius: the dense middle line, a weld at each end of a bend, the length.
fn fillet(p: &[V3], rad: f64) -> (Vec<V3>, Vec<(V3, V3)>, f64) {
    let (mut out, mut welds) = (vec![p[0]], vec![]);
    for i in 1..p.len() - 1 {
        let (din, dout) = (unit(sub(p[i], p[i - 1])), unit(sub(p[i + 1], p[i])));
        let c = dot(din, dout).clamp(-1.0, 1.0);
        let th = c.acos();
        if th < 1e-3 { continue; }
        let t = rad * (th / 2.0).tan();
        let s = sub(p[i], mul(din, t));
        let n = unit(sub(dout, mul(din, c)));
        let ctr = add(s, mul(n, rad));
        let k = ((th / (PI / 12.0)).ceil() as usize).max(2);
        for q in 0..=k { let a = th * q as f64 / k as f64; out.push(add(ctr, add(mul(n, -rad * a.cos()), mul(din, rad * a.sin())))); }
        welds.push((s, din)); welds.push((add(p[i], mul(dout, t)), dout));
    }
    out.push(*p.last().unwrap());
    let mut q: Vec<V3> = vec![out[0]];
    for v in out.into_iter().skip(1) { if len(sub(v, *q.last().unwrap())) > 0.5 { q.push(v); } }
    let l = q.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
    (q, welds, l)
}
/// A soft curve from a (leaving along ta) to b (arriving along tb), as a cable hangs between two glands.
fn bezier(a: V3, ta: V3, b: V3, tb: V3, k: f64, n: usize) -> Vec<V3> {
    let (c1, c2) = (add(a, mul(ta, k)), sub(b, mul(tb, k)));
    (0..=n).map(|i| { let t = i as f64 / n as f64; let u = 1.0 - t; add(add(mul(a, u * u * u), mul(c1, 3.0 * u * u * t)), add(mul(c2, 3.0 * u * t * t), mul(b, t * t * t))) }).collect()
}
fn axis(d: V3) -> Option<V3> { (0..3).find(|&i| d[i].abs() > 0.985).map(|i| { let mut v = [0.0; 3]; v[i] = d[i].signum(); v }) }
/// how far from p along d until the box is left (0 outside it)
fn exit(p: V3, d: V3, lo: V3, hi: V3) -> f64 {
    if (0..3).any(|i| p[i] < lo[i] - 1.0 || p[i] > hi[i] + 1.0) { return 0.0; }
    (0..3).filter(|&i| d[i].abs() > 0.5).map(|i| if d[i] > 0.0 { hi[i] - p[i] } else { p[i] - lo[i] }).fold(f64::MAX, f64::min).max(0.0)
}

#[derive(Clone, Debug)]
struct Valve { c: V3, d: V3, w: V3, reach: bool, leg: usize }
#[derive(Clone, Debug)]
struct Route { pts: Vec<V3>, valve: Option<Valve>, cost: f64, seg: usize, s: f64, dn: usize, reducer: bool, bends: usize }
struct Line { name: &'static str, lane: usize, members: Vec<(usize, bool)>, exit: bool, inflow: bool, bdn: usize, tdn: usize, ring: Ring, off: f64, routes: Vec<(usize, bool, Route)>, pts: Vec<V3>, id: String }

struct Plan<'a> {
    b: &'a Block, w: f64, d: f64, h: f64, sz: Vec<Size>, bx: Vec<Bx>, obs: Vec<Ob>, runs: Vec<Run>, fixtures: Vec<Ob>,
    items: BTreeMap<&'static str, Vec<Value>>, conns: Vec<Value>, open: Vec<Value>, notes: Vec<String>, zbop: f64, zt: f64, extra: Vec<Part>, look: Vec<Value>,
}

fn boxes(b: &Block) -> Vec<Bx> {
    b.boxes.iter().map(|s| {
        let x = Xf::shift(s.at).after(&Xf::turn([0.0, 0.0, s.turn]));
        let rect = |y0: f64, y1: f64, z0: f64, z1: f64| { let (p, q) = (x.p([-s.size[0] / 2.0, y0, 0.0]), x.p([s.size[0] / 2.0, y1, 0.0])); ([p[0].min(q[0]), p[1].min(q[1]), z0], [p[0].max(q[0]), p[1].max(q[1]), z1]) };
        let (lo, hi) = rect(-s.size[1] / 2.0, s.size[1] / 2.0, s.at[2], s.at[2] + s.size[2]);
        let door = s.kind == "door";
        let top = if door { s.size[2] + 60.0 } else { 2000.0 };
        let near = if door { 0.0 } else { 400.0f64.min(s.clear) };
        Bx { id: s.id.clone(), kind: s.kind.clone(), lo, hi, front: x.dir([0.0, -1.0, 0.0]),
            clear: (s.clear > near + 1.0).then(|| rect(-s.size[1] / 2.0 - s.clear, -s.size[1] / 2.0 - near, 0.0, top)),
            near: (near > 0.0).then(|| rect(-s.size[1] / 2.0 - near, -s.size[1] / 2.0, 0.0, top)),
            wall: s.wall.as_deref().and_then(|w| WALLS.iter().position(|x| *x == w)) }
    }).collect()
}

impl Plan<'_> {
    fn item(&mut self, g: &'static str, v: Value) {
        // one place of each kind of fitting, for whoever wants to look at it closely
        let t = v["t"].as_str().unwrap_or("").to_string();
        let at = if v["o"].is_array() { v["o"].clone() } else if t == "cable" || t == "conduit" { v["path"].as_array().and_then(|a| a.last().cloned()).unwrap_or(Value::Null) } else { Value::Null };
        let key = if t == "mate" && v["cover"] == true { "blind".to_string() } else if t == "arm" && v["pipes"].as_array().is_some_and(|a| a.is_empty()) { "tray_arm".into() } else { t };
        if at.is_array() && !self.look.iter().any(|l| l["name"] == key.as_str()) { self.look.push(json!({"name": key, "at": at})); }
        self.items.entry(g).or_default().push(v);
    }
    fn bx(&self, id: &str) -> Option<&Bx> { self.bx.iter().find(|b| b.id == id) }
    fn inside(&self, p: V3, r: f64) -> bool { p[0].abs() <= self.w / 2.0 - r && p[1].abs() <= self.d / 2.0 - r && p[2] >= r - 0.5 && p[2] <= self.h - r }
    /// what a stretch would hit, if anything; `ok` names what it may touch
    fn hit(&self, a: V3, b: V3, r: f64, ok: &dyn Fn(&str) -> bool) -> Option<String> {
        if !self.inside(a, r + 5.0) || !self.inside(b, r + 5.0) { return Some("a wall, the floor or the ceiling".into()); }
        self.obs.iter().find(|o| !ok(&o.id) && seg_hits(a, b, r + GAP, o.lo, o.hi)).map(|o| o.id.clone())
    }
    fn block(&mut self, id: &str, a: V3, b: V3, r: f64) {
        let d = sub(b, a);
        let n = if (0..3).filter(|&i| d[i].abs() > 0.5).count() <= 1 { 1 } else { (len(d) / 60.0).ceil() as usize };
        for k in 0..n { let (p, q) = (lerp(a, b, k as f64 / n as f64), lerp(a, b, (k + 1) as f64 / n as f64)); let (lo, hi) = grow(lo3(p, q), hi3(p, q), r); self.obs.push(Ob { lo, hi, id: id.into() }); }
    }
    fn who(&self, id: &str) -> String {
        let (k, n) = id.split_once(':').unwrap_or(("", id));
        match k { "box" => n.to_string(), "clear" | "near" => format!("the clear space of {n}"), "door" => format!("the swing of {n}"), "run" => format!("the pipe of {n}"), "lane" => "another header".into(), "keep" => format!("the port {n}"), _ => id.to_string() }
    }

    /// One branch: from a port to a header's lane, in the plainest shape that is clear. Else why not.
    fn branch(&self, p: &Pt, ring: &Ring, lane: usize, dn: usize, tdn: usize, tees: &[f64]) -> Result<Route, String> {
        let (sz, ps) = (&self.sz[dn], self.sz.iter().find(|s| s.dn == p.size).unwrap());
        let (rb, bend, rt, zc) = (sz.r(), sz.bend, self.sz[tdn].r(), ring.z);
        let reducer = ps.dn < sz.dn;
        let l0 = ps.len + if reducer { sz.reducer } else { 0.0 } + 15.0;
        let own = self.bx(&p.owner).ok_or("its machine is not a box of the room")?;
        let dir = axis(p.dir).ok_or_else(|| format!("it points askew ({:.2}, {:.2}, {:.2}); turn it square to the room", p.dir[0], p.dir[1], p.dir[2]))?;
        let mut pre: Vec<Vec<V3>> = vec![];
        if dir[2] > 0.5 { pre.push(vec![p.pos]); } else if dir[2] < -0.5 { return Err("it points down; a line port must point up or sideways".into()); } else {
            let out = exit(p.pos, dir, own.lo, own.hi);
            // the riser stands where its bend is clear of the machine's own box; then further out by a valve's length, and
            // by a pipe's width at a time, so that nozzles one above the other get risers side by side
            let near = (l0 + bend + 15.0).max(out + rb + bend + 5.0);
            let step = 2.0 * rb + GAP + 20.0;
            for v in [0.0, sz.valve + 30.0, step, 2.0 * step, 3.0 * step, sz.valve + 30.0 + step, 4.0 * step, sz.valve + 30.0 + 2.0 * step] { let s = near + v; let q = add(p.pos, mul(dir, s)); if !pre.iter().any(|x: &Vec<V3>| len(sub(x[1], q)) < 1.0) { pre.push(vec![p.pos, q]); } }
        }
        let zb0 = zc - rt - 30.0 - bend;
        let cover = |extra: f64| -> f64 { let mut ss: Vec<f64> = tees.iter().copied().chain([extra]).collect(); ss.sort_by(|a, b| a.total_cmp(b)); let n = ss.len(); if n < 2 { 0.0 } else { ring.total() - (1..n).map(|k| ss[k] - ss[k - 1]).fold(ss[0] + ring.total() - ss[n - 1], f64::max) } };
        let had = if tees.len() < 2 { 0.0 } else { cover(tees[0]) };
        let cz = self.sz[tdn].bend + rb + 60.0;
        let (mut best, mut why): (Option<Route>, HashMap<String, usize>) = (None, HashMap::new());
        for pr in &pre {
            let q = *pr.last().unwrap();
            let up = |z: f64| [q[0], q[1], z];
            for j in 0..4 {
                let f = ring.foot(j, q);
                let mut ts: Vec<f64> = (-15..=15).map(|k| (f + 100.0 * k as f64).clamp(cz, ring.l[j] - cz)).collect();
                ts.dedup_by(|a, b| (*a - *b).abs() < 1.0);
                for (t, zb) in ts.iter().flat_map(|t| [(*t, zb0), (*t, zb0 - 2.0 * rb - 60.0)]) {
                    if zb < zb0 && zb < 1950.0 { continue; }
                    let mut tp = ring.at(j, t);
                    let (mut dn_, da) = (dot(sub(tp, q), N[j]), dot(sub(tp, q), U[j]));
                    if dn_.abs() < 6.0 { tp = sub(tp, mul(N[j], dn_)); dn_ = 0.0; }
                    let (tb, tz) = ([tp[0], tp[1], zb], [tp[0], tp[1], zc]);
                    let mut cands: Vec<(Vec<V3>, f64)> = vec![];
                    if zb < zb0 { if da.abs() >= 1.0 && dn_ != 0.0 { cands.push((vec![up(zb), add(up(zb), mul(N[j], dn_)), tb, tz], 250.0)); cands.push((vec![up(zb), add(up(zb), mul(U[j], da)), tb, tz], 250.0)); } else if dn_ != 0.0 { cands.push((vec![up(zb), tb, tz], 250.0)); } }
                    else if da.abs() < 1.0 {
                        if dn_ == 0.0 { cands.push((vec![tz], 0.0)); } else {
                            if dn_.abs() <= 500.0 { for deg in [45.0f64, 30.0, 22.5, 15.0, 10.0] {
                                let th = deg.to_radians(); let t_ = bend * (th / 2.0).tan(); let zu = zc - rt - 25.0 - t_;
                                if dn_.abs() / th.sin() < 2.0 * t_ + 10.0 { continue; }
                                cands.push((vec![up(zu - dn_.abs() / th.tan()), [tp[0], tp[1], zu], tz], 100.0)); break;
                            } }
                            cands.push((vec![up(zb), tb, tz], 0.0));
                        }
                    } else if dn_ == 0.0 { cands.push((vec![up(zb), tb, tz], 600.0)); } else {
                        let m1 = add(up(zb), mul(N[j], dn_)); let m2 = add(up(zb), mul(U[j], da));
                        cands.push((vec![up(zb), m1, tb, tz], 0.0)); cands.push((vec![up(zb), m2, tb, tz], 0.0));
                        // a port a little off its header's line: along the wall beside the line, then a slanted piece up into it
                        if dn_.abs() <= 500.0 { for deg in [45.0f64, 30.0, 22.5, 15.0, 10.0] {
                            let th = deg.to_radians(); let t_ = bend * (th / 2.0).tan(); let zu = zc - rt - 25.0 - t_;
                            if dn_.abs() / th.sin() < 2.0 * t_ + 10.0 { continue; }
                            let zj = zu - dn_.abs() / th.tan();
                            cands.push((vec![up(zj), add(up(zj), mul(U[j], da)), [tp[0], tp[1], zu], tz], 150.0)); break;
                        } }
                    }
                    for (tail, extra) in cands {
                        let mut pts = pr.clone(); pts.extend(tail);
                        // a point on a straight line between its neighbours is no corner
                        let mut k = 1; while k + 1 < pts.len() { if len(cross(sub(pts[k], pts[k - 1]), sub(pts[k + 1], pts[k]))) < 1.0 && dot(sub(pts[k], pts[k - 1]), sub(pts[k + 1], pts[k])) > 0.0 { pts.remove(k); } else { k += 1; } }
                        match self.try_route(p, own, pts, dn, rt, l0, lane, bend) {
                            Ok(mut r) => { r.cost += extra + 0.2 * (t - f).abs() + 0.35 * (cover(ring.s(j, t)) - had); r.seg = j; r.s = ring.s(j, t); r.reducer = reducer; if best.as_ref().is_none_or(|b| r.cost < b.cost) { best = Some(r); } }
                            Err(e) => *why.entry(e).or_default() += 1,
                        }
                    }
                }
            }
        }
        best.ok_or_else(|| { let mut w: Vec<(String, usize)> = why.into_iter().collect(); w.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0))); w.first().map(|x| x.0.clone()).unwrap_or("no way was tried".into()) })
    }
    #[allow(clippy::too_many_arguments)]
    fn try_route(&self, p: &Pt, own: &Bx, pts: Vec<V3>, dn: usize, rt: f64, l0: f64, lane: usize, bend: f64) -> Result<Route, String> {
        let sz = &self.sz[dn]; let rb = sz.r();
        let n = pts.len();
        let mut tan = vec![0.0; n];
        for i in 1..n - 1 {
            let c = dot(unit(sub(pts[i], pts[i - 1])), unit(sub(pts[i + 1], pts[i])));
            if c < -0.2 { return Err("the way would turn back on itself".into()); }
            tan[i] = bend * (c.clamp(-1.0, 1.0).acos() / 2.0).tan();
        }
        let legs = n - 1;
        let free = |i: usize| -> (f64, f64) { let l = len(sub(pts[i + 1], pts[i])); (tan[i] + if i == 0 { l0 } else { 5.0 }, l - tan[i + 1] - if i == legs - 1 { rt + 20.0 } else { 5.0 }) };
        for i in 0..legs { let (a, b) = free(i); if b < a { return Err(format!("there is no room for the bends: a stretch of {:.0} mm needs {:.0} more", len(sub(pts[i + 1], pts[i])), a - b)); } }
        if legs >= 2 && len(sub(pts[1], pts[0])) - tan[1] < exit(p.pos, unit(sub(pts[1], pts[0])), own.lo, own.hi) + rb { return Err("its first bend would be inside its own machine".into()); }
        let own_id = format!("box:{}", p.owner); let near_id = format!("near:{}", p.owner); let keep = format!("keep:{}", p.name); let lane_id = format!("lane:{lane}");
        let ok = |i: usize| { let (o, ne, k, l) = (own_id.clone(), near_id.clone(), keep.clone(), lane_id.clone()); move |id: &str| id == k || id == ne || (i == 0 && id == o) || (i + 2 >= legs && id == l) };
        for i in 0..legs { if let Some(x) = self.hit(pts[i], if i == legs - 1 { sub(pts[i + 1], [0.0, 0.0, rt + rb]) } else { pts[i + 1] }, rb, &ok(i)) { return Err(format!("{} is in the way", self.who(&x))); } }
        // a branch crosses under another header, it does not run along under it: every tee from that header would be shut
        for i in 0..legs {
            let (a, b) = (pts[i], pts[i + 1]);
            if (a[2] - b[2]).abs() > 1.0 || len(sub(b, a)) < 1500.0 { continue; }
            let k = if (a[0] - b[0]).abs() > (a[1] - b[1]).abs() { 0 } else { 1 };
            for o in self.obs.iter().filter(|o| o.id.starts_with("lane:") && o.id != lane_id && o.lo[2] > a[2]) {
                if o.hi[k] - o.lo[k] < o.hi[1 - k] - o.lo[1 - k] { continue; }
                let along = a[k].max(b[k]).min(o.hi[k]) - a[k].min(b[k]).max(o.lo[k]);
                if along > 1500.0 && a[1 - k] > o.lo[1 - k] - rb - 60.0 && a[1 - k] < o.hi[1 - k] + rb + 60.0 { return Err("it would run along under another header".into()); }
            }
        }
        // the valve: on an upright stretch at hand height if there is one, else on a level stretch low down, else high up
        let lv = sz.valve + 30.0;
        let mut valve: Option<(f64, Valve)> = None;
        for i in 0..legs {
            let (a, b) = free(i); if b - a < lv { continue; }
            let d = unit(sub(pts[i + 1], pts[i]));
            let at = |s: f64| add(pts[i], mul(d, s));
            let (s, score, w) = if d[2].abs() > 0.9 {
                let (z0, z1) = (at(a + lv / 2.0)[2].min(at(b - lv / 2.0)[2]), at(a + lv / 2.0)[2].max(at(b - lv / 2.0)[2]));
                let z = 1300.0f64.clamp(z0, z1);
                ((z - pts[i][2]) / d[2], (z - 1300.0).abs(), own.front)
            } else if d[2].abs() < 0.1 {
                let z = pts[i][2];
                let side = cross(UP, d); let w = if z <= 1700.0 { UP } else if dot(side, [-pts[i][0], -pts[i][1], 0.0]) > 0.0 { side } else { mul(side, -1.0) };
                (a + lv / 2.0, if z <= 1700.0 { 200.0 + (z - 1100.0).abs() * 0.3 } else { 900.0 + (z - 1300.0).abs() }, w)
            } else { continue };
            let c = at(s);
            let (ob, wr) = (sz.big / 2.0, 1.15 * sz.dn);
            let tip = add(c, mul(w, 2.3 * sz.od + 20.0));
            if self.hit(sub(c, mul(d, sz.valve / 2.0)), add(c, mul(d, sz.valve / 2.0)), ob, &ok(i)).is_some() || self.hit(c, tip, wr, &ok(0)).is_some() { continue; }
            if valve.as_ref().is_none_or(|v| score < v.0) { valve = Some((score, Valve { c, d, w, reach: c[2] <= 1800.0, leg: i })); }
        }
        let length: f64 = (0..legs).map(|i| len(sub(pts[i + 1], pts[i]))).sum();
        let cost = length + 300.0 * (n - 2) as f64 + match &valve { None => 1500.0, Some((s, _)) => *s };
        Ok(Route { pts, valve: valve.map(|v| v.1), cost, seg: 0, s: 0.0, dn, reducer: false, bends: n - 2 })
    }

    /// The parts of one pipe: the tube, a bead at each bend, and what the audit needs.
    fn pipe(&mut self, g: &'static str, id: &str, svc: &str, pts: &[V3], rad: f64, r: f64, own: Option<String>, joins: Vec<String>, join_r: f64, sleeve_first: Option<V3>) -> (f64, Vec<V3>) {
        let (last_join, tip) = (join_r > 0.0, *pts.last().unwrap());
        let (path, welds, l) = fillet(pts, rad);
        self.item(g, json!({"t": "pipe", "svc": svc, "r": r, "path": path}));
        for (o, d) in welds { self.item(g, json!({"t": "weld", "svc": svc, "o": o, "d": d, "r": r})); }
        let axis0 = unit(sub(pts[1], pts[0]));
        let on_axis = |q: V3| len(cross(sub(q, pts[0]), axis0)) < 1.5;
        let last = pts[pts.len() - 2];
        let on_last = |q: V3| len(cross(sub(q, last), unit(sub(pts[pts.len() - 1], last)))) < 1.5 && dot(sub(q, last), sub(pts[pts.len() - 1], last)) > -1.0;
        let mut caps = vec![];
        for w in path.windows(2) {
            let (mut a, b) = (w[0], w[1]);
            let mut sl = false;
            if let Some(inn) = sleeve_first { if on_axis(a) && on_axis(b) && dot(sub(inn, a), axis0) > 0.0 {
                // the stretch through the wall is its own piece
                let inn = add(inn, mul(axis0, r + 5.0));
                if dot(sub(inn, b), axis0) < -1.0 { caps.push(Cap { a, b: inn, r, own_ok: false, join: false, sleeve: true }); a = inn; } else { sl = true; }
            } }
            caps.push(Cap { a, b, r, own_ok: own.is_some() && on_axis(a) && on_axis(b), join: last_join && ((on_last(a) && on_last(b)) || len(sub(a, tip)).max(len(sub(b, tip))) < join_r), sleeve: sl });
        }
        self.runs.push(Run { id: id.into(), what: "pipe", caps, own, joins });
        (l, path)
    }
    /// A plate with an arrow on the longest clear straight of a route.
    fn tag(&mut self, g: &'static str, svc: &str, pts: &[V3], rad: f64, r: f64, forward: bool, keep: &[(V3, f64)], face: Option<V3>, min: f64) {
        let mut best: Option<(f64, V3, V3)> = None;
        for i in 0..pts.len() - 1 {
            let d = unit(sub(pts[i + 1], pts[i])); let l = len(sub(pts[i + 1], pts[i]));
            if d[2].abs() > 0.1 && d[2].abs() < 0.9 { continue; }
            let (a, b) = (if i == 0 { 160.0 } else { rad + 150.0 }, l - rad - 150.0);
            let mut s = a + 130.0;
            while s <= b - 130.0 {
                let c = add(pts[i], mul(d, s));
                let room = keep.iter().map(|(k, kr)| len(sub(*k, c)) - kr).fold(f64::MAX, f64::min);
                let score = room.min(s - a).min(b - s);
                if score > min && best.as_ref().is_none_or(|x| score > x.0) { best = Some((score.min(900.0) + if d[2].abs() > 0.9 { 200.0 } else { 0.0 }, c, d)); }
                s += 60.0;
            }
        }
        if let Some((_, c, d)) = best {
            let n = if d[2].abs() > 0.9 { face.unwrap_or([0.0, -1.0, 0.0]) } else { let s = cross(UP, d); if dot(s, [-c[0], -c[1], 0.0]) > 0.0 { s } else { mul(s, -1.0) } };
            if dot(n, d).abs() < 0.01 { self.item(g, json!({"t": "tag", "svc": svc, "o": c, "d": if forward { d } else { mul(d, -1.0) }, "n": n, "r": r})); }
        }
    }
}

/// The whole layer: parts are added to the room, the report says what was joined to what, and what was not and why.
pub fn systems(b: &Block, ports: &[Port], parts: &mut Vec<Part>) -> Value {
    let t0 = std::time::Instant::now();
    if std::env::var("GEN3D_SYSTEMS").is_ok_and(|v| v == "0") { return json!({"off": "GEN3D_SYSTEMS=0"}); }
    let sz = match sizes() { Ok(s) => s, Err(e) => return json!({"errors": e}) };
    let [w, d, h] = b.room;
    let mut p = Plan { b, w, d, h, sz, bx: boxes(b), obs: vec![], runs: vec![], fixtures: vec![], items: BTreeMap::new(), conns: vec![], open: vec![], notes: vec![], zbop: (h - 480.0).clamp(2140.0, 2900.0), zt: 0.0, extra: vec![], look: vec![] };
    for x in p.bx.clone() {
        if x.kind == "door" { p.obs.push(Ob { lo: x.lo, hi: [x.hi[0], x.hi[1], x.hi[2] + 60.0], id: format!("door:{}", x.id) }); if let Some(c) = x.clear { p.obs.push(Ob { lo: c.0, hi: c.1, id: format!("door:{}", x.id) }); } continue; }
        p.obs.push(Ob { lo: x.lo, hi: x.hi, id: format!("box:{}", x.id) });
        if let Some(c) = x.clear { p.obs.push(Ob { lo: c.0, hi: c.1, id: format!("clear:{}", x.id) }); }
        if let Some(c) = x.near { p.obs.push(Ob { lo: c.0, hi: c.1, id: format!("near:{}", x.id) }); }
    }
    let pts: Vec<Pt> = ports.iter().filter(|q| !q.kind.is_empty()).map(|q| Pt { name: q.name.clone(), owner: q.name.split('.').next().unwrap_or("").into(), pname: q.name.rsplit('.').next().unwrap_or("").into(), pos: q.pos, dir: unit(q.dir), kind: q.kind.clone(), size: q.size }).collect();
    let has = |owner: &str, n: &str| pts.iter().any(|q| q.owner == owner && q.pname == n);
    // every flange keeps the space in front of it free for its own pipe
    // (one that points up keeps the air above it as far as the headers: a neighbour's branch must not cross over it)
    for q in pts.iter().filter(|q| q.kind == "flange") { let e = add(q.pos, mul(q.dir, if q.dir[2] > 0.9 { (p.zbop - 200.0 - q.pos[2]).max(320.0) } else { 320.0 })); let (lo, hi) = grow(lo3(q.pos, e), hi3(q.pos, e), 60.0); p.obs.push(Ob { lo, hi, id: format!("keep:{}", q.name) }); }

    // ---- the lines
    let dn_of = |p: &Plan, q: &Pt| p.sz.iter().position(|s| s.dn == q.size);
    let mut lines: Vec<Line> = vec![];
    let (mut drains, mut reliefs) = (vec![], vec![]);
    let mut left: Vec<(usize, String, String)> = vec![];
    let mut groups: [Vec<(usize, bool)>; 3] = [vec![], vec![], vec![]];
    for (i, q) in pts.iter().enumerate().filter(|(_, q)| q.kind == "flange") {
        if dn_of(&p, q).is_none() { left.push((i, format!("DN{} is no pipe size of the table", q.size), "give it a size of _conn.rhai's table".into())); continue; }
        let pump = has(&q.owner, "power");
        match q.pname.as_str() {
            "drain" => drains.push(i),
            "in" if pump => groups[0].push((i, true)),
            "in" | "top" => groups[1].push((i, true)),
            "out" if pump => groups[1].push((i, false)),
            "out" => groups[2].push((i, false)),
            "relief" => reliefs.push(i),
            n => left.push((i, format!("no rule says what a port named {n} is for"), "name it in, out, drain or relief".into())),
        }
    }
    for (k, name) in ["supply", "discharge", "outlet"].into_iter().enumerate() {
        let m = std::mem::take(&mut groups[k]);
        if m.is_empty() { continue; }
        let lane = lines.len();
        let bdn = m.iter().map(|x| dn_of(&p, &pts[x.0]).unwrap()).max().unwrap();
        let tdn = if m.len() < 2 { bdn } else { (bdn + 1).min(p.sz.len() - 1) };
        let (ins, outs) = (m.iter().filter(|x| x.1).count(), m.iter().filter(|x| !x.1).count());
        let off = LANE0 + PITCH * lane as f64;
        let ring = Ring::new(w, d, off, p.zbop + p.sz[tdn].r());
        p.zt = p.zt.max(p.zbop + 2.0 * p.sz[tdn].r());
        lines.push(Line { name, lane, exit: k != 1 || ins == 0 || outs == 0, inflow: k == 0 || (k == 1 && outs == 0), bdn, tdn, ring, off, members: m, routes: vec![], pts: vec![], id: format!("header:{name}") });
    }
    // every lane is kept free all round until the headers' true extents are known
    for l in &lines { for j in 0..4 { let (a, e) = (l.ring.c[j], l.ring.c[(j + 1) % 4]); let (lo, hi) = grow(lo3(a, e), hi3(a, e), p.sz[l.tdn].r()); p.obs.push(Ob { lo, hi, id: format!("lane:{}", l.lane) }); } }

    // ---- branches, the nearest to its lane first
    for li in 0..lines.len() {
        let mut order: Vec<(f64, usize, bool)> = lines[li].members.iter().map(|&(i, to)| { let q = &pts[i]; ((0..4).map(|j| dot(sub(q.pos, lines[li].ring.c[j]), N[j]).abs()).fold(f64::MAX, f64::min), i, to) }).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, i, to) in order {
            let q = &pts[i];
            // the line's size with a reducer at a smaller port; if that finds no way, the port's own size
            let pd = dn_of(&p, q).unwrap();
            let dn = lines[li].bdn.min(pd + 1);
            let tees: Vec<f64> = lines[li].routes.iter().map(|r| r.2.s).collect();
            let got = p.branch(q, &lines[li].ring, lines[li].lane, dn, lines[li].tdn, &tees).or_else(|e| if dn != pd { p.branch(q, &lines[li].ring, lines[li].lane, pd, lines[li].tdn, &tees).map_err(|_| e) } else { Err(e) });
            match got {
                Ok(r) => {
                    let dn = r.dn;
                    let (rb, rt) = (p.sz[dn].r(), p.sz[lines[li].tdn].r());
                    let id = format!("run:{}", q.name);
                    for k in 0..r.pts.len() - 1 { let e = if k == r.pts.len() - 2 { sub(r.pts[k + 1], [0.0, 0.0, rt + rb + GAP + 5.0]) } else { r.pts[k + 1] }; p.block(&id, r.pts[k], e, rb); }
                    if let Some(v) = &r.valve { let s = p.sz[dn].clone(); let (a, e, t) = (sub(v.c, mul(v.d, s.valve / 2.0)), add(v.c, mul(v.d, s.valve / 2.0)), add(v.c, mul(v.w, 2.3 * s.od + 20.0))); p.block(&id, a, e, s.big / 2.0); p.block(&id, v.c, t, 1.15 * s.dn); }
                    lines[li].routes.push((i, to, r));
                    // its own pipe stands there now: the space that was kept for it is given up
                    let keep = format!("keep:{}", q.name); p.obs.retain(|o| o.id != keep);
                }
                Err(e) => left.push((i, e.clone(), fix_for(&e))),
            }
        }
    }

    // ---- headers: how far each runs and where it leaves the room
    let mut done: Vec<Ob> = vec![];
    for li in 0..lines.len() {
        let l = &lines[li];
        if l.routes.is_empty() { continue; }
        let (st, rt, total) = (p.sz[l.tdn].clone(), p.sz[l.tdn].r(), l.ring.total());
        let tees: Vec<(f64, f64)> = l.routes.iter().map(|r| (r.2.s, p.sz[r.2.dn].r())).collect();
        let corners: Vec<f64> = (0..4).map(|j| l.ring.s(j, 0.0)).collect();
        // an end must not stop inside a corner's bend
        let settle = |s0: f64, far: f64| -> f64 { let mut far = far; for c in corners.iter().flat_map(|c| [*c - total, *c, *c + total, *c + 2.0 * total]) { let k = (c - s0) * far.signum(); if far.abs() > k - 1.0 && far.abs() < k + st.bend + 140.0 && k > 1.0 { far = far.signum() * (k + st.bend + 140.0); } } far };
        let clear = |p: &Plan, pts: &[V3], done: &[Ob]| -> bool { pts.windows(2).all(|s| !done.iter().any(|o| seg_hits(s[0], s[1], rt + GAP, o.lo, o.hi))) && pts.windows(2).all(|s| !p.obs.iter().any(|o| (o.id.starts_with("box:") || o.id.starts_with("door:")) && seg_hits(s[0], s[1], rt + GAP, o.lo, o.hi))) };
        let mut best: Option<(f64, Vec<V3>, bool)> = None;
        if l.exit || tees.len() < 2 {
            for c in 0..4 { for sg in [1.0f64, -1.0] {
                let s0 = corners[c];
                let far = settle(s0, sg * tees.iter().map(|t| ((t.0 - s0) * sg).rem_euclid(total) + t.1 + 170.0).fold(0.0, f64::max));
                let u = if sg > 0.0 { U[c] } else { mul(U[(c + 3) % 4], -1.0) };
                let wall_in = sub(l.ring.c[c], mul(u, l.off));
                let wi = if sg > 0.0 { (c + 3) % 4 } else { c };
                // not through a door's head
                if p.bx.iter().any(|x| x.kind == "door" && x.wall == Some(wi) && pt_box(wall_in, x.lo, [x.hi[0], x.hi[1], x.hi[2] + 400.0]) < rt + 250.0) { continue; }
                let mut pts = vec![sub(wall_in, mul(u, b.wall + 70.0))];
                pts.extend(l.ring.walk(s0, far));
                let inner: Vec<V3> = std::iter::once(add(wall_in, mul(u, 10.0))).chain(pts[1..].iter().copied()).collect();
                if !clear(&p, &inner, &done) { continue; }
                if best.as_ref().is_none_or(|x| far.abs() < x.0) { best = Some((far.abs(), pts, true)); }
            } }
            if best.is_none() { p.notes.push(format!("the {} header cannot leave the room: every way out crosses another header or a door; it is closed at both ends", l.name)); }
        }
        if best.is_none() {
            let mut ss: Vec<f64> = tees.iter().map(|t| t.0).collect(); ss.sort_by(|a, b| a.total_cmp(b));
            let (mut gap, mut at) = (ss[0] + total - ss[ss.len() - 1], 0);
            for k in 1..ss.len() { if ss[k] - ss[k - 1] > gap { gap = ss[k] - ss[k - 1]; at = k; } }
            let (s0, s1) = (ss[at], ss[(at + ss.len() - 1) % ss.len()]);
            let span = (s1 - s0).rem_euclid(total);
            let a0 = s0 - 260.0;
            let far = settle(a0, span + 520.0);
            let mut pts = vec![l.ring.p(a0)]; pts.extend(l.ring.walk(a0, far));
            best = Some((far, pts, false));
        }
        let (_, hp, leaves) = best.unwrap();
        for s in hp.windows(2) { let (lo, hi) = grow(lo3(s[0], s[1]), hi3(s[0], s[1]), rt); done.push(Ob { lo, hi, id: l.id.clone() }); }
        { let (e, dd) = (hp[hp.len() - 1], unit(sub(hp[hp.len() - 1], hp[hp.len() - 2]))); let (a, z) = (sub(e, mul(dd, st.len)), add(e, mul(dd, 45.0))); let (lo, hi) = grow(lo3(a, z), hi3(a, z), st.big / 2.0); done.push(Ob { lo, hi, id: format!("{}:end", l.id) }); }
        let (name, id, svc, tdn, inflow) = (l.name, l.id.clone(), l.name, l.tdn, l.inflow);
        let n = hp.len();
        let (d0, d1) = (unit(sub(hp[1], hp[0])), unit(sub(hp[n - 1], hp[n - 2])));
        let fl = p.sz[tdn].len;
        // the far end is a blind flange; a header that does not leave starts with a welded cap
        let mut body = hp.clone();
        body[n - 1] = sub(hp[n - 1], mul(d1, fl - 2.0));
        let wall_in = add(hp[0], mul(d0, b.wall + 70.0));
        p.pipe(name, &id, svc, &body, p.sz[tdn].bend, rt, None, vec![], 0.0, leaves.then_some(wall_in));
        p.item(name, json!({"t": "joint", "svc": svc, "dn": p.sz[tdn].dn, "o": hp[n - 1], "d": d1, "cover": true}));
        if leaves { p.item(name, json!({"t": "sleeve", "o": wall_in, "d": mul(d0, -1.0), "r": rt, "wall": b.wall})); } else { p.item(name, json!({"t": "cap", "svc": svc, "o": hp[0], "d": mul(d0, -1.0), "r": rt})); }
        p.runs.last_mut().unwrap().caps.push(Cap { a: hp[n - 1], b: add(hp[n - 1], mul(d1, 30.0)), r: p.sz[tdn].big / 2.0, own_ok: false, join: false, sleeve: false });
        let length: f64 = hp.windows(2).map(|s| len(sub(s[1], s[0]))).sum();
        p.conns.push(json!({"from": if leaves { format!("wall {}", wall_name(wall_in, w, d)) } else { "closed end".into() }, "to": format!("{} branches", tees.len()), "what": format!("{name} header"), "size": format!("DN{}", p.sz[tdn].dn), "length_mm": length.round(), "bends": n - 2, "flow": if !leaves { "between its branches" } else if inflow { "into the room" } else { "out of the room" }}));
        lines[li].pts = hp;
    }
    p.obs.retain(|o| !o.id.starts_with("lane:"));
    for o in done { p.obs.push(o); }

    // ---- the branches as parts
    for li in 0..lines.len() {
        let (name, tdn, hid) = (lines[li].name, lines[li].tdn, lines[li].id.clone());
        let routes = std::mem::take(&mut lines[li].routes);
        for (i, to, r) in &routes {
            let q = &pts[*i];
            let (s, ps) = (p.sz[r.dn].clone(), p.sz[dn_of(&p, q).unwrap()].clone());
            let d0 = unit(sub(r.pts[1], r.pts[0]));
            let n = r.pts.len();
            let mut body = r.pts.clone();
            let start = ps.len + if r.reducer { s.reducer } else { 0.0 };
            body[0] = add(r.pts[0], mul(d0, start - 2.0));
            body[n - 1] = sub(r.pts[n - 1], [0.0, 0.0, 2.0]);
            let id = format!("run:{}", q.name);
            let (length, _) = p.pipe(name, &id, name, &body, s.bend, s.r(), Some(q.owner.clone()), vec![hid.clone()], p.sz[tdn].r() + s.r() + 80.0, None);
            // the flange on the machine's own half takes part of the first stretch
            p.runs.last_mut().unwrap().caps.push(Cap { a: r.pts[0], b: add(r.pts[0], mul(d0, start)), r: ps.big / 2.0, own_ok: true, join: false, sleeve: false });
            p.item(name, json!({"t": "mate", "svc": name, "dn": ps.dn, "o": q.pos, "d": d0, "cover": false}));
            if r.reducer { p.item(name, json!({"t": "reducer", "svc": name, "o": add(q.pos, mul(d0, start)), "d": mul(d0, -1.0), "big": s.dn, "small": ps.dn})); }
            p.item(name, json!({"t": "saddle", "svc": name, "o": r.pts[n - 1], "along": U[r.seg], "d": [0.0, 0.0, -1.0], "rt": p.sz[tdn].r(), "rb": s.r()}));
            let mut keep: Vec<(V3, f64)> = vec![];
            if let Some(v) = &r.valve {
                p.item(name, json!({"t": "valve", "svc": name, "dn": s.dn, "o": v.c, "d": v.d, "w": v.w}));
                keep.push((v.c, s.valve / 2.0 + 60.0));
                let own_ok = v.leg == 0;
                let run = p.runs.last_mut().unwrap();
                run.caps.push(Cap { a: sub(v.c, mul(v.d, s.valve / 2.0)), b: add(v.c, mul(v.d, s.valve / 2.0)), r: s.big / 2.0, own_ok, join: false, sleeve: false });
                run.caps.push(Cap { a: v.c, b: add(v.c, mul(v.w, 2.3 * s.od)), r: 1.15 * s.dn, own_ok: true, join: false, sleeve: false });
            }
            let face = p.bx(&q.owner).map(|x| x.front);
            p.tag(name, name, &r.pts, s.bend, s.r(), !*to, &keep, face, 60.0);
            // a rod from the ceiling over a long level stretch
            for k in 1..n - 2 {
                let (a, e) = (r.pts[k], r.pts[k + 1]);
                let l = len(sub(e, a));
                if (a[2] - e[2]).abs() > 1.0 || l < 2.0 * s.bend + 500.0 { continue; }
                let dd = unit(sub(e, a));
                let cnt = (l / 2200.0).ceil() as usize;
                for c in 0..cnt {
                    let s0 = l * (c as f64 + 0.5) / cnt as f64;
                    for sh in [0.0, 150.0, -150.0, 300.0, -300.0] {
                        let c0 = add(a, mul(dd, s0 + sh));
                        if s0 + sh < s.bend + 60.0 || s0 + sh > l - s.bend - 60.0 { continue; }
                        let (lo, hi) = ([c0[0] - 8.0, c0[1] - 8.0, c0[2] + s.r() + 10.0], [c0[0] + 8.0, c0[1] + 8.0, h]);
                        if p.obs.iter().any(|o| o.id != id && overlap(&(lo, hi), o.lo, o.hi)) || p.fixtures.iter().any(|o| overlap(&grow(lo, hi, 40.0), o.lo, o.hi)) { continue; }
                        p.item("supports", json!({"t": "hanger", "o": c0, "d": dd, "r": s.r(), "top": h}));
                        p.fixtures.push(Ob { lo, hi, id: format!("hanger:{}", q.name) });
                        break;
                    }
                }
            }
            let valve = match &r.valve { Some(v) if v.reach => format!("gate valve at {:.1} m", v.c[2] / 1000.0), Some(v) => format!("gate valve at {:.1} m, above reach (the port is at {:.1} m)", v.c[2] / 1000.0, q.pos[2] / 1000.0), None => "no valve: no straight stretch is long enough for one".into() };
            let (a, z) = (q.name.clone(), format!("{name} header"));
            p.conns.push(json!({"from": if *to { &z } else { &a }, "to": if *to { &a } else { &z }, "what": format!("{name} branch"), "size": format!("DN{}", s.dn), "length_mm": length.round(), "bends": r.bends, "valve": valve, "reducer": if r.reducer { json!(format!("DN{} x {} at the port", s.dn, ps.dn)) } else { Value::Null }}));
        }
        lines[li].routes = routes;
    }

    // ---- drains: each to a gully of its own
    for i in drains {
        let q = &pts[i];
        match drain(&mut p, q, false) { Ok(()) => {}, Err(e) => left.push((i, e.clone(), fix_for(&e))) }
    }
    // ---- a safety valve blows off through its own pipe to a gully
    for i in reliefs {
        let q = &pts[i];
        match drain(&mut p, q, true) { Ok(()) => {}, Err(e) => left.push((i, e.clone(), fix_for(&e))) }
    }

    // ---- what nothing joins gets a blind flange
    for (i, why, fix) in &left {
        let q = &pts[*i];
        let mut blank = "none";
        if let Some(s) = p.sz.iter().find(|s| s.dn == q.size).cloned() {
            let (own, near) = (format!("box:{}", q.owner), format!("near:{}", q.owner)); let keep = format!("keep:{}", q.name);
            let e = add(q.pos, mul(q.dir, 42.0));
            if p.hit(add(q.pos, mul(q.dir, 4.0)), e, s.big / 2.0 - GAP + 4.0, &|id| id == own || id == near || id == keep).is_none() {
                p.item("blinds", json!({"t": "mate", "svc": "blank", "dn": s.dn, "o": q.pos, "d": q.dir, "cover": true}));
                p.runs.push(Run { id: format!("blind:{}", q.name), what: "blind", caps: vec![Cap { a: q.pos, b: e, r: s.big / 2.0, own_ok: true, join: false, sleeve: false }], own: Some(q.owner.clone()), joins: vec![] });
                p.block(&format!("run:{}", q.name), q.pos, e, s.big / 2.0);
                blank = "blind flange";
            }
        }
        p.open.push(json!({"port": q.name, "kind": q.kind, "size": q.size, "why": why, "fix": fix, "closed_with": blank}));
    }

    arms(&mut p, &lines);
    for l in &lines {
        if l.pts.is_empty() { continue; }
        let keep: Vec<(V3, f64)> = l.routes.iter().map(|r| (*r.2.pts.last().unwrap(), 260.0)).chain(p.fixtures.iter().filter(|f| f.id.starts_with("arm")).map(|f| (mul(add(f.lo, f.hi), 0.5), 420.0))).collect();
        let closed = !l.exit && l.routes.len() >= 2;
        let fwd = if closed { let m = |to: bool| { let v: Vec<f64> = l.routes.iter().filter(|r| r.1 == to).map(|r| dot(sub(*r.2.pts.last().unwrap(), l.pts[0]), unit(sub(l.pts[1], l.pts[0])))).collect(); v.iter().sum::<f64>() / v.len().max(1) as f64 }; m(true) > m(false) } else { l.inflow };
        let (bend, r) = (p.sz[l.tdn].bend, p.sz[l.tdn].r());
        p.tag(l.name, l.name, &l.pts, bend, r, fwd, &keep, None, 40.0);
    }
    cables(&mut p, &pts);

    // ---- check everything, take out what fails, draw the rest
    let bad = audit(b, &p.runs, &p.fixtures);
    let flange: Vec<&Pt> = pts.iter().filter(|q| q.kind == "flange" || q.kind == "cable").collect();
    let joined = flange.iter().filter(|q| !p.open.iter().any(|o| o["port"] == q.name.as_str())).count();
    let mut tris = 0;
    let mut faults = vec![];
    for (g, items) in &p.items {
        match crate::scene::call("room_systems", &json!({"items": items})) {
            Ok(m) => {
                // one part a material: a room has thousands of bolts
                let mut by: BTreeMap<&'static str, Part> = BTreeMap::new();
                for q in m.parts {
                    let f = q.faults(); if !f.is_empty() { faults.extend(f); continue; }
                    let t = by.entry(q.material.name).or_insert_with(|| Part { name: format!("sys.{g}.{}", q.material.name.trim_start_matches("M_")), material: q.material, v: vec![], t: vec![], uv: vec![] });
                    let o = t.v.len() as u32;
                    t.v.extend(q.v); t.t.extend(q.t.iter().map(|x| [x[0] + o, x[1] + o, x[2] + o])); t.uv.extend(q.uv);
                }
                for (_, q) in by { tris += q.t.len(); parts.push(q); }
            }
            Err(e) => faults.extend(e.into_iter().map(|x| format!("{g}: {x}"))),
        }
    }
    for q in std::mem::take(&mut p.extra) { tris += q.t.len(); parts.push(q); }
    json!({
        "look": p.look, "connections": p.conns, "not_connected": p.open, "notes": p.notes, "hits": bad, "faults": faults,
        "ports": {"all": flange.len(), "joined": joined, "closed_with_a_reason": p.open.len()},
        "triangles": tris, "ms": t0.elapsed().as_millis() as u64,
    })
}
fn wall_name(p: V3, w: f64, d: f64) -> &'static str { if p[1] <= -d / 2.0 + 1.0 { "south" } else if p[0] >= w / 2.0 - 1.0 { "east" } else if p[1] >= d / 2.0 - 1.0 { "north" } else { "west" } }
fn fix_for(e: &str) -> String {
    if e.contains("no room for the bends") { "move the machine so that the port is 300 mm or more off the header's line, or lower the port".into() }
    else if e.contains("is in the way") { format!("move {} or this machine by 300 mm", e.trim_end_matches(" is in the way")) }
    else if e.contains("a wall, the floor or the ceiling") { "move the machine 300 mm off the wall, or turn the port into the room".into() }
    else if e.contains("run along under another header") { "move the machine nearer to the middle of its wall, so that its branch reaches its own header without a long run".into() }
    else { "see the reason".into() }
}

/// A drain, or the discharge of a safety valve, down to its own floor gully. A safety valve's pipe has no valve in it:
/// nothing may be able to shut it.
fn drain(p: &mut Plan, q: &Pt, relief: bool) -> Result<(), String> {
    let s = p.sz.iter().find(|s| s.dn == q.size).cloned().unwrap();
    let dir = axis(q.dir).ok_or("it points askew")?;
    let own = p.bx(&q.owner).cloned().ok_or("its machine is not a box of the room")?;
    let (own_id, near, keep) = (format!("box:{}", q.owner), format!("near:{}", q.owner), format!("keep:{}", q.name));
    let ok = |id: &str| id == own_id || id == near || id == keep;
    let end = 26.0;
    let id = format!("run:{}", q.name);
    if dir[2] > 0.5 { return Err(if relief { "a safety valve's outlet that points up fills with water" } else { "a drain that points up cannot run dry" }.into()); }
    let floor_free = |p: &Plan, g: V3| { let gl = ([g[0] - 120.0, g[1] - 120.0, 0.0], [g[0] + 120.0, g[1] + 120.0, 12.0]); !(p.obs.iter().any(|o| o.id.starts_with("box:") && o.id != own_id && overlap(&gl, o.lo, o.hi)) || p.fixtures.iter().any(|o| o.id.starts_with("gully:") && overlap(&gl, o.lo, o.hi)) || g[0].abs() > p.w / 2.0 - 130.0 || g[1].abs() > p.d / 2.0 - 130.0) };
    let (pts, valve): (Vec<V3>, Option<Valve>) = if dir[2] < -0.5 {
        (vec![q.pos, [q.pos[0], q.pos[1], end]], None)
    } else {
        let out = exit(q.pos, dir, own.lo, own.hi);
        let mut got = None;
        // with a valve on the stub, then without; then further out, where the floor or the way down may be free
        let step = 2.0 * s.r() + GAP + 250.0;
        for (v, more) in if relief { vec![(0.0, 0.0), (0.0, step), (0.0, 2.0 * step)] } else { vec![(s.valve + 30.0, 0.0), (0.0, 0.0), (s.valve + 30.0, step), (0.0, step), (0.0, 2.0 * step)] } {
            // the elbow down begins outside the machine's own box: only the straight piece on the port's axis may be inside
            let st = (s.len + 15.0 + v + s.bend + 10.0).max(out + s.r() + s.bend + 5.0) + more;
            let e = add(q.pos, mul(dir, st));
            if q.pos[2] - end < s.bend + 30.0 { return Err(format!("it is {:.0} mm above the floor; an elbow down needs {:.0}", q.pos[2], s.bend + 30.0 + end)); }
            if let Some(x) = p.hit(add(q.pos, mul(dir, 2.0)), e, s.r(), &ok).or_else(|| p.hit(e, [e[0], e[1], end + s.r() + 6.0], s.r(), &|id: &str| id == near || id == keep)) { got = Some(Err(format!("{} is in the way", p.who(&x)))); continue; }
            let c = add(q.pos, mul(dir, s.len + 15.0 + v / 2.0));
            let valve = (v > 0.0 && p.hit(c, add(c, [0.0, 0.0, 2.3 * s.od + 20.0]), 1.15 * s.dn, &ok).is_none()).then(|| Valve { c, d: dir, w: UP, reach: true, leg: 0 });
            if v > 0.0 && valve.is_none() { continue; }
            if !floor_free(p, [e[0], e[1], end]) { got = Some(Err("there is no floor free for its gully".into())); continue; }
            got = Some(Ok((vec![q.pos, e, [e[0], e[1], end]], valve)));
            break;
        }
        got.unwrap_or(Err("no way down".into()))?
    };
    let g = *pts.last().unwrap();
    let gl = ([g[0] - 120.0, g[1] - 120.0, 0.0], [g[0] + 120.0, g[1] + 120.0, 12.0]);
    if !floor_free(p, g) { return Err("there is no floor free for its gully".into()); }
    p.item("drain", json!({"t": "gully", "o": [g[0], g[1], 0.0]}));
    p.fixtures.push(Ob { lo: gl.0, hi: gl.1, id: format!("gully:{}", q.name) });
    let d0 = unit(sub(pts[1], pts[0]));
    let fall = len(sub(pts[1], pts[0]));
    let mut length = 0.0;
    if pts.len() > 2 || fall > s.len + 25.0 {
        let mut body = pts.clone(); body[0] = add(pts[0], mul(d0, s.len - 2.0));
        length = p.pipe("drain", &id, "drain", &body, s.bend, s.r(), Some(q.owner.clone()), vec![], 0.0, None).0;
        p.item("drain", json!({"t": "mate", "svc": "drain", "dn": s.dn, "o": q.pos, "d": d0, "cover": false}));
        p.runs.last_mut().unwrap().caps.push(Cap { a: pts[0], b: add(pts[0], mul(d0, s.len)), r: s.big / 2.0, own_ok: true, join: false, sleeve: false });
        for k in 0..pts.len() - 1 { p.block(&id, pts[k], pts[k + 1], s.r()); }
        if let Some(v) = &valve {
            p.item("drain", json!({"t": "valve", "svc": "drain", "dn": s.dn, "o": v.c, "d": v.d, "w": v.w}));
            let run = p.runs.last_mut().unwrap();
            run.caps.push(Cap { a: sub(v.c, mul(v.d, s.valve / 2.0)), b: add(v.c, mul(v.d, s.valve / 2.0)), r: s.big / 2.0, own_ok: true, join: false, sleeve: false });
            p.block(&id, v.c, add(v.c, mul(v.w, 2.3 * s.od + 20.0)), 1.15 * s.dn);
        }
    }
    p.conns.push(json!({"from": q.name, "to": "floor gully", "what": if relief { "safety valve's discharge, open over the gully, no valve in it" } else if length > 0.0 { "drain" } else { "drain, an open fall into the gully under it" }, "size": format!("DN{}", s.dn), "length_mm": if length > 0.0 { length.round() } else { fall.round() }, "bends": pts.len() - 2, "valve": if valve.is_some() { "gate valve on the stub" } else { "none" }}));
    Ok(())
}

/// Wall arms under the headers: one arm carries every header that passes it, 1.8 m apart or less.
fn arms(p: &mut Plan, lines: &[Line]) {
    for j in 0..4 {
        let half = if j % 2 == 0 { p.w / 2.0 } else { p.d / 2.0 };
        let depth = if j % 2 == 0 { p.d / 2.0 } else { p.w / 2.0 };
        // (from, to along the wall, distance from it, radius, header)
        let mut legs: Vec<(f64, f64, f64, f64, String)> = vec![];
        for l in lines { let st = &p.sz[l.tdn]; for (k, s) in l.pts.windows(2).enumerate() {
            let dd = unit(sub(s[1], s[0]));
            let off = dot(s[0], N[j]) + depth;
            if dot(dd, U[j]).abs() < 0.99 || (off - l.off).abs() > 2.0 { continue; }
            let (a, e) = (dot(s[0], U[j]), dot(s[1], U[j]));
            let last = k == l.pts.len() - 2;
            let (lo, hi) = (a.min(e) + st.bend + 80.0, a.max(e) - st.bend - 80.0);
            let (lo, hi) = if !last { (lo, hi) } else if e > a { (lo, e - st.big / 2.0 - 160.0) } else { (e + st.big / 2.0 + 160.0, hi) };
            let (lo, hi) = (lo.max(-half + 250.0), hi.min(half - 250.0));
            if hi > lo { legs.push((lo, hi, l.off, st.r(), l.id.clone())); }
        } }
        if legs.is_empty() { continue; }
        let (u0, u1) = (legs.iter().map(|l| l.0).fold(f64::MAX, f64::min), legs.iter().map(|l| l.1).fold(f64::MIN, f64::max));
        let n = ((u1 - u0) / 1800.0).ceil().max(1.0) as usize;
        let at: Vec<f64> = if u1 - u0 < 500.0 { vec![(u0 + u1) / 2.0] } else { (0..=n).map(|k| u0 + (u1 - u0) * k as f64 / n as f64).collect() };
        for (k, u) in at.into_iter().enumerate() {
            for sh in [0.0, 140.0, -140.0, 280.0, -280.0, 420.0, -420.0] {
                let u = u + sh;
                let on: Vec<&(f64, f64, f64, f64, String)> = legs.iter().filter(|l| u >= l.0 - 1.0 && u <= l.1 + 1.0).collect();
                if on.is_empty() { continue; }
                let reach = on.iter().map(|l| l.2 + l.3).fold(0.0, f64::max) + 70.0;
                let o = add(add(mul(U[j], u), mul(N[j], -depth)), [0.0, 0.0, p.zbop]);
                let (a, e) = (add(add(o, mul(U[j], -65.0)), [0.0, 0.0, -100.0]), add(add(o, mul(U[j], 65.0)), mul(N[j], reach)));
                let (lo, hi) = (lo3(a, e), hi3(a, e));
                let mine = |id: &str| on.iter().any(|l| l.4 == id);
                if p.obs.iter().any(|x| !mine(&x.id) && !x.id.starts_with("clear:") && !x.id.starts_with("near:") && !x.id.starts_with("keep:") && overlap(&grow(lo, hi, 10.0), x.lo, x.hi)) { continue; }
                let mut pipes: Vec<(f64, f64)> = on.iter().map(|l| (l.2, l.3)).collect(); pipes.sort_by(|a, b| a.0.total_cmp(&b.0));
                p.item("supports", json!({"t": "arm", "o": o, "n": N[j], "a": U[j], "len": reach, "pipes": pipes.iter().map(|x| json!([x.0, x.1])).collect::<Vec<_>>()}));
                p.fixtures.push(Ob { lo: [lo[0], lo[1], p.zbop - 41.0], hi: [hi[0], hi[1], p.zbop], id: format!("arm:{}{k}", WALLS[j]) });
                p.obs.push(Ob { lo, hi, id: format!("arm:{}{k}", WALLS[j]) });
                break;
            }
        }
    }
}

/// The tray's middle line between two places on it (x: mm from its start), `lat` to the side (plus: into the room).
fn tray_pts(ring: &Ring, s0: f64, sg: f64, x1: f64, x2: f64, lat: f64, z: f64) -> Vec<V3> {
    // at a corner the side is that of the wall the stretch runs along
    let at = |x: f64, to: f64| { let (j, _) = ring.pos(s0 + sg * (x + 0.5 * (to - x).signum())); let q = add(ring.p(s0 + sg * x), mul(N[j], lat)); [q[0], q[1], z] };
    let mut out = vec![at(x1, x2)];
    let mut cs: Vec<(f64, usize)> = (0..4).flat_map(|j| { let c = ring.s(j, 0.0); [-1.0, 0.0, 1.0, 2.0].map(|k| (((c + k * ring.total()) - s0) * sg, j)) }).filter(|c| c.0 > x1.min(x2) + 1.0 && c.0 < x1.max(x2) - 1.0).collect();
    cs.sort_by(|a, b| a.0.total_cmp(&b.0));
    if x2 < x1 { cs.reverse(); }
    for (_, j) in cs { let q = add(ring.c[j], mul(add(N[(j + 3) % 4], N[j]), lat)); out.push([q[0], q[1], z]); }
    out.push(at(x2, x1));
    out
}
struct Drop { port: usize, wall: usize, /** along the wall's tray line */ t: f64, /** where the cable leaves the tray's level: straight above the gland (wall), or the conduit's mouth */ top: V3, across: bool, conduit: Vec<V3>, /** the cable after `top` */ tail: Vec<V3>, parts: Vec<Part>, bx: Option<(V3, V3)>, src: Option<usize>, x: f64 }

/// What a cable or a conduit would touch: a box, a pipe, a clear space, a support, a cable already laid. None: it is free.
fn touch(p: &Plan, laid: &[(V3, V3, f64)], path: &[V3], r: f64, ok: &dyn Fn(&str) -> bool) -> Option<String> {
    for s in path.windows(2) {
        let (lo, hi) = grow(lo3(s[0], s[1]), hi3(s[0], s[1]), r + 3.0);
        for q in [s[0], s[1]] { if q[0].abs() > p.w / 2.0 - r - 1.0 || q[1].abs() > p.d / 2.0 - r - 1.0 || q[2] < r || q[2] > p.h - r - 1.0 { return Some("a wall, the floor or the ceiling".into()); } }
        if let Some(o) = p.obs.iter().chain(&p.fixtures).find(|o| !ok(&o.id) && overlap(&(lo, hi), o.lo, o.hi) && seg_box(s[0], s[1], o.lo, o.hi) < r + 3.0) { return Some(o.id.clone()); }
        if laid.iter().any(|c| (0..3).all(|k| c.0[k].min(c.1[k]) - c.2 < hi[k] && c.0[k].max(c.1[k]) + c.2 > lo[k]) && seg_seg(s[0], s[1], c.0, c.1) < r + c.2 + 3.0) { return Some("cable:".into()); }
    }
    None
}

/// Power: a ladder tray high on the walls; from every cabinet the cables go up the wall and over the tray's rail; at every
/// machine a cable leaves over the rail, down the wall in conduit to a junction box, and on in a slack bend to the port.
/// A machine away from the walls gets a conduit across from the tray and a drop. Every path is tried against what is
/// already there; a path that is not free is not laid, and the report says what was in the way.
fn cables(p: &mut Plan, pts: &[Pt]) {
    let loads: Vec<usize> = pts.iter().enumerate().filter(|(_, q)| q.kind == "cable" && q.pname == "power").map(|x| x.0).collect();
    let srcs: Vec<usize> = pts.iter().enumerate().filter(|(_, q)| q.kind == "cable" && q.pname == "cable").map(|x| x.0).collect();
    let open = |q: &Pt, why: String, fix: &str| json!({"port": q.name, "kind": q.kind, "size": q.size, "why": why, "fix": fix, "closed_with": "none"});
    for q in pts.iter().filter(|q| q.kind == "cable" && q.pname != "power" && q.pname != "cable") { p.open.push(open(q, format!("no rule says what a cable port named {} is for", q.pname), "name it power (it takes) or cable (it gives)")); }
    if loads.is_empty() && srcs.is_empty() { return; }
    let (w, d, h) = (p.w, p.d, p.h);
    // the tray: wide enough for a lane a cable, above every header
    let tw = (40.0 + 20.0 * (loads.len() + srcs.len()) as f64).clamp(TRAY_W, 320.0);
    let toff = 75.0 + tw / 2.0;
    let zt = (p.zt.max(p.zbop) + 50.0).max(h - 230.0).min(h - 125.0);
    let ring = Ring::new(w, d, toff, zt);
    let depth = |j: usize| if j % 2 == 0 { d / 2.0 } else { w / 2.0 };
    let wall_pt = |j: usize, u: f64, off: f64, z: f64| add(add(mul(U[j], u), mul(N[j], off - depth(j))), [0.0, 0.0, z]);
    let on = |j: usize, t: f64, off: f64, z: f64| { let q = add(ring.at(j, t), mul(N[j], off - toff)); [q[0], q[1], z] };
    let zx = zt + TRAY_H + 20.0;
    let who = |p: &Plan, id: &str| if id.starts_with("cable:") { "another cable".to_string() } else { p.who(id) };
    let none: [(V3, V3, f64); 0] = [];
    let mut boxes: HashMap<u64, (Vec<Part>, Vec<Port>)> = HashMap::new();
    let mut drops: Vec<Drop> = vec![];
    for &i in &loads {
        let q = &pts[i];
        let Some(own) = p.bx(&q.owner).cloned() else { continue };
        let r = q.size / 2.0;
        let (own_id, near, clear) = (format!("box:{}", q.owner), format!("near:{}", q.owner), format!("clear:{}", q.owner));
        let mine = |id: &str| id == own_id || id == near || id == clear || id.starts_with("keep:");
        let space = |id: &str| id == near || id == clear || id.starts_with("keep:");
        let mut why = String::from("no wall is near and nothing is free above it");
        let mut got: Option<Drop> = None;
        let e = sub(q.pos, mul(q.dir, 6.0));
        // a port that faces a near wall: the slack cable's bend is no deeper than the room in front of the port
        let ahead = (0..3).filter(|&i| q.dir[i].abs() > 0.05).map(|i| (if q.dir[i] > 0.0 { [w / 2.0, d / 2.0, h][i] - e[i] } else { e[i] + [w / 2.0, d / 2.0, 0.0][i] }) / q.dir[i].abs()).fold(f64::MAX, f64::min) - r - 10.0;
        if let Some(j) = own.wall {
            let jb = boxes.entry(q.size as u64).or_insert_with(|| crate::scene::call("cable_junction", &json!({"entries": {"top": [q.size], "bottom": [q.size]}})).map(|m| (m.parts, m.ports)).unwrap_or_default()).clone();
            let (u0, u1) = { let (a, e) = (dot(own.lo, U[j]), dot(own.hi, U[j])); (a.min(e), a.max(e)) };
            let up_ = dot(q.pos, U[j]);
            let mut cands = vec![];
            let above = (own.hi[2] + 230.0).max(1450.0);
            if above <= zt - 330.0 { for s in [0.0, 150.0, -150.0, 300.0, -300.0] { let u = up_ + s; if u > u0 + 90.0 && u < u1 - 90.0 { cands.push((u, above)); } } }
            let mut sides = [u0, u1]; if (up_ - u1).abs() < (up_ - u0).abs() { sides.reverse(); }
            for k in [170.0, 320.0, 470.0] { for (n, u) in sides.iter().enumerate() { cands.push((u + if (n == 0) == (sides[0] < sides[1]) { -k } else { k }, 1450.0)); } }
            for (u, z) in cands {
                if jb.1.len() < 2 || u.abs() > (if j % 2 == 0 { w } else { d }) / 2.0 - toff - 260.0 { continue; }
                let c = wall_pt(j, u, 0.0, z);
                let x = Xf { x: cross(mul(N[j], -1.0), UP), y: mul(N[j], -1.0), z: UP, t: c };
                let (lo, hi) = { let (a, e) = (add(add(c, mul(U[j], -75.0)), [0.0, 0.0, -90.0]), add(add(add(c, mul(U[j], 75.0)), mul(N[j], 85.0)), [0.0, 0.0, 90.0])); (lo3(a, e), hi3(a, e)) };
                if let Some(o) = p.obs.iter().chain(&p.fixtures).find(|o| !space(&o.id) && overlap(&grow(lo, hi, 15.0), o.lo, o.hi)) { why = format!("{} is where its junction box would hang", who(p, &o.id)); continue; }
                let port = |n: &str| jb.1.iter().find(|k| k.name.starts_with(n)).map(|k| (x.p(k.pos), x.dir(k.dir)));
                let (Some((gt, _)), Some((gb, gbd))) = (port("top"), port("bottom")) else { continue };
                let top = [gt[0], gt[1], zt + TRAY_H + r + 10.0];
                let conduit = vec![[gt[0], gt[1], zt - 40.0], add(gt, [0.0, 0.0, 22.0])];
                if let Some(o) = touch(p, &none, &[top, conduit[1]], 12.5, &space) { why = format!("{} is in the way of the conduit down the wall", who(p, &o)); continue; }
                let slack = bezier(gb, gbd, e, mul(q.dir, -1.0), (len(sub(e, gb)) * 0.45).clamp(70.0, 420.0).min(ahead.max(30.0)), 18);
                if let Some(o) = touch(p, &none, &slack, r, &mine) { why = format!("{} is between its junction box and the port", who(p, &o)); continue; }
                let mut tail = vec![add(gt, [0.0, 0.0, -8.0]), add(gb, [0.0, 0.0, 8.0])];
                tail.extend(slack);
                let parts = jb.0.iter().cloned().map(|mut part| { for v in &mut part.v { *v = x.p(*v); } part.name = format!("jb{}.{}", drops.len(), part.name); part }).collect();
                got = Some(Drop { port: i, wall: j, t: ring.foot(j, gt), top, across: false, conduit, tail, parts, bx: Some((lo, hi)), src: None, x: 0.0 });
                break;
            }
        }
        if got.is_none() {
            let over0 = if q.dir[2].abs() > 0.5 { q.pos } else { add(q.pos, mul(q.dir, 260.0)) };
            let mut best: Option<(f64, Drop)> = None;
            for (j, sh) in (0..4).flat_map(|j| [[0.0, 0.0, 0.0], [260.0, 0.0, 0.0], [-260.0, 0.0, 0.0], [0.0, 260.0, 0.0], [0.0, -260.0, 0.0]].map(|sh| (j, sh))) {
                let over = add(over0, sh);
                let t = ring.foot(j, over);
                if t < 300.0 || t > ring.l[j] - 300.0 { continue; }
                let a = on(j, t, toff + tw / 2.0 + 14.0, zx);
                let bq = [over[0], over[1], zx];
                if dot(sub(bq, a), N[j]) < 200.0 { continue; }
                let cq = [over[0], over[1], (q.pos[2] + 380.0).min(zx - 200.0)];
                let (path, _, l) = fillet(&[a, bq, cq], 70.0);
                if let Some(o) = touch(p, &none, &path, 12.5, &mine) { why = format!("{} is in the way of the conduit across from the tray", who(p, &o)); continue; }
                let slack = bezier(cq, [0.0, 0.0, -1.0], e, mul(q.dir, -1.0), (len(sub(e, cq)) * 0.4).clamp(60.0, 300.0).min(ahead.max(30.0)), 14);
                if let Some(o) = touch(p, &none, &slack, r, &mine) { why = format!("{} is between the drop and the port", who(p, &o)); continue; }
                let l = l + 4.0 * len(sh);
                if best.as_ref().is_none_or(|x| l < x.0) { let mut tail = path.clone(); tail.extend(slack.into_iter().skip(1)); best = Some((l, Drop { port: i, wall: j, t, top: a, across: true, conduit: path, tail, parts: vec![], bx: None, src: None, x: 0.0 })); }
            }
            got = best.map(|x| x.1);
        }
        match got {
            Some(dr) => {
                let id = format!("cable:{}", q.name);
                if let Some((lo, hi)) = dr.bx { p.obs.push(Ob { lo, hi, id: id.clone() }); }
                for s in dr.conduit.windows(2) { p.block(&id, s[0], s[1], 12.5); }
                if !dr.across { p.block(&id, dr.top, dr.conduit[0], 12.5); }
                drops.push(dr);
            }
            None => p.open.push(open(q, why, "free 200 mm of wall beside the machine, or the space above its port")),
        }
    }
    // cabinets: where each one's cables reach the tray
    let mut feeds: Vec<(usize, usize, f64)> = vec![];
    for &i in &srcs {
        let q = &pts[i];
        let Some(own) = p.bx(&q.owner).cloned() else { continue };
        let j = own.wall.unwrap_or_else(|| (0..4).min_by(|a, b| (dot(q.pos, N[*a]) + depth(*a)).total_cmp(&(dot(q.pos, N[*b]) + depth(*b)))).unwrap());
        if q.dir[2] < 0.5 || dot(q.pos, N[j]) + depth(j) > 900.0 || q.pos[2] > zt - 250.0 { p.open.push(open(q, "its cable port does not point up within 900 mm of a wall, under the tray".into(), "put the port on top, near the back")); continue; }
        feeds.push((i, j, ring.foot(j, q.pos).clamp(300.0, ring.l[j] - 300.0)));
    }
    if drops.is_empty() && feeds.is_empty() { return; }
    // who feeds whom: the nearest cabinet along the tray; with no cabinet, or one that feeds nothing, the tray leaves the room
    let total = ring.total();
    let around = |a: f64, b: f64| { let k = (a - b).rem_euclid(total); k.min(total - k) };
    for dr in &mut drops { let s = ring.s(dr.wall, dr.t); dr.src = feeds.iter().enumerate().min_by(|a, b| around(ring.s(a.1.1, a.1.2), s).total_cmp(&around(ring.s(b.1.1, b.1.2), s))).map(|x| x.0); }
    let idle: Vec<usize> = (0..feeds.len()).filter(|k| !drops.iter().any(|d| d.src == Some(*k))).collect();
    let leaves = feeds.is_empty() || !idle.is_empty();
    let marks: Vec<f64> = drops.iter().map(|d| ring.s(d.wall, d.t)).chain(feeds.iter().map(|f| ring.s(f.1, f.2))).collect();
    let corners: Vec<f64> = (0..4).map(|j| ring.s(j, 0.0)).collect();
    let (mut s0, mut sg, mut far) = (0.0, 1.0, 0.0);
    let mut out_wall: Option<usize> = None;
    if leaves {
        let mut best: Option<(f64, f64, f64, usize)> = None;
        for c in 0..4 { for g in [1.0f64, -1.0] {
            let f = marks.iter().map(|m| ((m - corners[c]) * g).rem_euclid(total)).fold(0.0, f64::max) + 330.0;
            let u = if g > 0.0 { U[c] } else { mul(U[(c + 3) % 4], -1.0) };
            let wi = if g > 0.0 { (c + 3) % 4 } else { c };
            let wall_in = sub(ring.c[c], mul(u, toff));
            let (lo, hi) = grow(lo3(wall_in, add(wall_in, mul(u, toff))), hi3(wall_in, add(wall_in, mul(u, toff + 300.0))), tw / 2.0 + 20.0);
            if p.bx.iter().any(|x| x.kind == "door" && x.wall == Some(wi) && pt_box(wall_in, x.lo, [x.hi[0], x.hi[1], x.hi[2] + 600.0]) < 300.0) { continue; }
            if p.obs.iter().chain(&p.fixtures).any(|o| !o.id.starts_with("clear:") && !o.id.starts_with("near:") && !o.id.starts_with("keep:") && !o.id.starts_with("cable:") && overlap(&(lo, hi), [o.lo[0], o.lo[1], o.lo[2] - TRAY_H - 30.0], [o.hi[0], o.hi[1], o.hi[2] + 45.0])) { continue; }
            if best.as_ref().is_none_or(|x| f < x.0) { best = Some((f, corners[c], g, wi)); }
        } }
        match best { Some((f, c, g, wi)) => { s0 = c; sg = g; far = f; out_wall = Some(wi); } None => p.notes.push("the cable tray cannot leave the room: a door or a pipe is at every corner".into()) }
    }
    if out_wall.is_none() {
        let mut ss = marks.clone(); ss.sort_by(|a, b| a.total_cmp(b));
        let (mut gap, mut at) = (ss[0] + total - ss[ss.len() - 1], 0);
        for k in 1..ss.len() { if ss[k] - ss[k - 1] > gap { gap = ss[k] - ss[k - 1]; at = k; } }
        s0 = ss[at] - 330.0; sg = 1.0; far = (ss[(at + ss.len() - 1) % ss.len()] - ss[at]).rem_euclid(total) + 660.0;
    }
    let xof = |s: f64| ((s - s0) * sg).rem_euclid(total);
    let x_out = -(toff + p.b.wall + 60.0);
    let x_first = if out_wall.is_some() { -(toff + 10.0) } else { 0.0 };
    // a conduit across was planned before the tray's extent was known: one that would come down through the tray is given up
    let tray: Vec<(V3, V3)> = tray_line(&ring, s0, sg, x_first, far, 0.0, zt).windows(2).map(|s| { let (lo, hi) = grow(lo3(s[0], s[1]), hi3(s[0], s[1]), tw / 2.0 + 3.0); ([lo[0], lo[1], zt], [hi[0], hi[1], zt + TRAY_H]) }).collect();
    let mut k = 0;
    while k < drops.len() {
        if drops[k].across && drops[k].conduit.windows(2).any(|s| tray.iter().any(|t| seg_hits(s[0], s[1], 12.5, t.0, t.1))) {
            let dr = drops.remove(k);
            let id = format!("cable:{}", pts[dr.port].name);
            p.obs.retain(|o| o.id != id);
            p.open.push(open(&pts[dr.port], "the tray runs over the place where its conduit from the other wall would come down".into(), "free 200 mm of wall beside the machine for its junction box"));
        } else { k += 1; }
    }
    // the cables, each in its own lane of the tray
    for dr in &mut drops { dr.x = xof(ring.s(dr.wall, dr.t)); }
    drops.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.port.cmp(&b.port)));
    let nd = drops.len();
    let n_all = nd + if out_wall.is_some() { idle.len() } else { 0 };
    let lane_of = |k: usize| -> f64 { if n_all < 2 { 0.0 } else { (k as f64 / (n_all as f64 - 1.0) - 0.5) * (tw - 40.0).min(24.0 * (n_all as f64 - 1.0)) } };
    let mut jobs: Vec<(Option<usize>, Option<usize>, f64, f64, usize)> = vec![];   // (cabinet, drop, from x, to x, lane)
    for (k, dr) in drops.iter().enumerate() { jobs.push((dr.src, Some(k), dr.src.map_or(x_out, |f| xof(ring.s(feeds[f].1, feeds[f].2))), dr.x, k)); }
    for (n, f) in idle.iter().enumerate() { if out_wall.is_some() { jobs.push((Some(*f), None, xof(ring.s(feeds[*f].1, feeds[*f].2)), x_out, nd + n)); } else { p.open.push(open(&pts[feeds[*f].0], "nothing in the room takes power from it and the tray cannot leave the room".into(), "see the notes")); } }
    let mut laid: Vec<(V3, V3, f64)> = vec![];
    let mut fed = vec![0usize; feeds.len()];
    let mut done = vec![false; nd];
    for (src, drop, xa, xb, lane) in jobs {
        let lat = lane_of(lane);
        let r = drop.map_or(7.0, |k| pts[drops[k].port].size / 2.0);
        let (zc, zh) = (zt + 14.0 + r + 0.5, zt + TRAY_H + r + 10.0);
        let name_to = drop.map(|k| pts[drops[k].port].name.clone());
        let name_from = src.map(|f| pts[feeds[f].0].name.clone());
        let owners: Vec<String> = name_to.iter().chain(&name_from).map(|n| n.split('.').next().unwrap_or("").to_string()).collect();
        let my = format!("cable:{}", name_to.clone().unwrap_or_default());
        let ok = |id: &str| id.starts_with("keep:") || id.starts_with("tray:") || id == my || id.split_once(':').is_some_and(|(k, n)| (k == "box" || k == "near" || k == "clear") && owners.iter().any(|o| o == n));
        // the way out of the tray does not change; the way in is tried at a few places along the wall
        let exit: Option<(f64, Vec<V3>)> = drop.map(|k| {
            let dr = &drops[k];
            let dirn = if dr.x >= xa { 1.0 } else { -1.0 };
            let run = ((dr.x - xa).abs() * 0.4).min(170.0);
            let at = |x: f64, z: f64| { let v = tray_line(&ring, s0, sg, x, x + 1.0, lat, z); v[0] };
            let hz = if dr.across { zx } else { zh };
            let hop = on(dr.wall, dr.t, toff + lat, hz);
            let (c2, c1) = (at(dr.x - dirn * (run + 60.0), zc), at(dr.x - dirn * run, zc));
            let mut v = if dr.across { vec![c2, c1, hop, dr.top] } else { vec![c2, c1, hop, [dr.top[0], dr.top[1], hz], dr.tail[0]] };
            let (mut dense, _, _) = fillet(&v, 22.0f64.min(0.45 * len(sub(v[3], hop))));
            v.clear();
            if dr.across { dense.pop(); dense.extend(dr.tail.iter().copied()); } else { dense.extend(dr.tail.iter().copied().skip(1)); }
            (dr.x - dirn * (run + 60.0), dense)
        });
        let mut why = String::new();
        let mut path: Option<(Vec<V3>, usize, f64)> = None;   // points, how many belong to the rise, bends in the tray
        let tries: Vec<f64> = if src.is_some() { [0.0, 40.0, -40.0, 80.0, -80.0, 130.0, -130.0, 190.0, -190.0, 260.0, -260.0, 340.0, -340.0, 430.0, -430.0].to_vec() } else { vec![0.0] };
        for sh in tries {
            let mut v: Vec<V3> = vec![];
            let mut rise = 0;
            let x_end = exit.as_ref().map_or(xb, |e| e.0);
            let mut x_from = xa;
            if let Some(f) = src {
                let (q, j) = (&pts[feeds[f].0], feeds[f].1);
                let k = fed[f] as f64;
                let side = 36.0 * ((k + 1.0) / 2.0).floor() * if fed[f] % 2 == 0 { 1.0 } else { -1.0 };
                let xe = xa + sh + side;
                let dirn = if x_end >= xe { 1.0 } else { -1.0 };
                let run = ((x_end - xe).abs() * 0.4).min(170.0);
                let (jj, t) = ring.pos(s0 + sg * xe);
                let (j2, _) = ring.pos(s0 + sg * (xe + dirn * (run + 60.0)));
                if jj != j || j2 != j || t < 120.0 || t > ring.l[j] - 120.0 || (x_end - xe).abs() < 150.0 { why = "its cabinet is too close to the corner or to the drop".into(); continue; }
                let start = add(sub(q.pos, [0.0, 0.0, 6.0]), mul(U[j], sg * side * 0.5));
                let dist = len(sub(on(j, t, 28.0, start[2]), start));
                let z1 = (start[2] + (0.8 * dist).max(220.0)).min(zh - 120.0);
                let at = |x: f64, z: f64| { let v = tray_line(&ring, s0, sg, x, x + 1.0, lat, z); v[0] };
                v = bezier(start, UP, on(j, t, 28.0, z1), UP, (0.45 * dist).clamp(60.0, 400.0), 14);
                let (dense, _, _) = fillet(&[on(j, t, 28.0, z1), on(j, t, 28.0, zh), on(j, t, toff + lat, zh), at(xe + dirn * run, zc), at(xe + dirn * (run + 60.0), zc)], 22.0);
                v.extend(dense.into_iter().skip(1));
                rise = v.len() - 4;
                x_from = xe + dirn * (run + 60.0);
            }
            let tray = tray_line(&ring, s0, sg, x_from, x_end, lat, zc);
            let bends = tray.len() - 2;
            let (dense, _, _) = fillet(&tray, 45.0);
            v.extend(dense.into_iter().skip(if v.is_empty() { 0 } else { 1 }));
            if let Some(e) = &exit { v.extend(e.1.iter().copied().skip(1)); }
            let mut clean: Vec<V3> = vec![v[0]];
            let mut rise2 = 0;
            for (i, q) in v.iter().enumerate().skip(1) { if len(sub(*q, *clean.last().unwrap())) > 0.8 { clean.push(*q); } if i == rise { rise2 = clean.len() - 1; } }
            let inside: Vec<V3> = clean.iter().copied().filter(|q| q[0].abs() < w / 2.0 - r - 2.0 && q[1].abs() < d / 2.0 - r - 2.0).collect();
            match touch(p, &laid, &inside, r, &ok) { Some(o) => why = format!("{} is in the way of its cable", who(p, &o)), None => { path = Some((clean, rise2, bends as f64)); break; } }
        }
        let Some((clean, rise, bends)) = path else {
            if let Some(k) = drop { p.open.push(open(&pts[drops[k].port], why, "move what is in the way off the wall above the cabinet or the machine by 200 mm")); p.obs.retain(|o| o.id != my); }
            else if let Some(f) = src { p.open.push(open(&pts[feeds[f].0], why, "free the wall above the cabinet")); }
            continue;
        };
        if let Some(f) = src { fed[f] += 1; }
        if let Some(k) = drop { done[k] = true; }
        for s in clean.windows(2) { laid.push((s[0], s[1], r)); }
        p.item("cables", json!({"t": "cable", "path": clean, "r": r}));
        let length: f64 = clean.windows(2).map(|s| len(sub(s[1], s[0]))).sum();
        let id = format!("cable:{}", name_to.clone().or(name_from.clone()).unwrap_or_default());
        let cap = |s: &[V3], own_ok: bool, join: bool| Cap { a: s[0], b: s[1], r, own_ok, join, sleeve: s[0][0].abs() > w / 2.0 - r - 1.0 || s[0][1].abs() > d / 2.0 - r - 1.0 || s[1][0].abs() > w / 2.0 - r - 1.0 || s[1][1].abs() > d / 2.0 - r - 1.0 };
        let n_tail = drop.map_or(0, |k| if drops[k].across { 15 } else { 19 });
        let mut caps: Vec<Cap> = clean.windows(2).enumerate().skip(rise).map(|(i, s)| cap(s, i + 1 + n_tail >= clean.len(), false)).collect();
        if rise > 0 {
            let q = &pts[feeds[src.unwrap()].0];
            p.runs.push(Run { id: format!("feed:{}", id.trim_start_matches("cable:")), what: "cable", caps: clean[..=rise].windows(2).map(|s| cap(s, true, true)).collect(), own: Some(q.owner.clone()), joins: vec![id.clone()] });
            // cleats up the wall, and the wall stretch is kept free of the tray's arms
            let (a, e) = (clean[14], clean[rise.min(clean.len() - 1)]);
            let j = feeds[src.unwrap()].1;
            let top = [a[0], a[1], zh - 40.0];
            p.block(&id, a, top, r + 4.0);
            let n = ((top[2] - a[2]) / 450.0).ceil().max(1.0) as usize;
            for c in 0..n { let o = lerp(a, top, (c as f64 + 0.5) / n as f64); p.item("cables", json!({"t": "clip", "o": o, "n": N[j], "d": UP, "r": r, "off": 28.0})); }
            let _ = e;
        }
        if let Some(k) = drop {
            let dr = &mut drops[k];
            p.item("cables", json!({"t": "conduit", "path": dr.conduit, "r": 12.5}));
            for s in dr.conduit.windows(2) { caps.push(Cap { a: s[0], b: s[1], r: 12.5, own_ok: true, join: false, sleeve: false }); }
            p.extra.append(&mut dr.parts);
            if let Some((lo, hi)) = dr.bx { p.fixtures.push(Ob { lo, hi, id: format!("jb:{}", pts[dr.port].name) }); }
            if !dr.across {
                let (a, e) = (dr.conduit[0], dr.conduit[1]);
                let n = ((a[2] - e[2]) / 520.0).ceil().max(1.0) as usize;
                for c in 0..n { let o = lerp(a, e, (c as f64 + 0.5) / n as f64); p.item("cables", json!({"t": "clip", "o": o, "n": N[dr.wall], "d": UP, "r": 12.5, "off": dot(o, N[dr.wall]) + depth(dr.wall)})); }
            } else {
                let a = dr.conduit[0];
                let e = dr.conduit.iter().copied().filter(|v| (v[2] - a[2]).abs() < 1.0).last().unwrap_or(a);
                let l = len(sub(e, a));
                let n = (l / 1500.0).ceil().max(1.0) as usize;
                for c in 0..n { let o = lerp(a, e, (c as f64 + 0.6) / n as f64); if l > 500.0 { p.item("cables", json!({"t": "hanger", "o": o, "d": unit(sub(e, a)), "r": 12.5, "top": h})); } }
            }
        }
        p.runs.push(Run { id: id.clone(), what: "cable", caps, own: name_to.as_ref().map(|n| n.split('.').next().unwrap_or("").to_string()), joins: vec![] });
        let outside = out_wall.map_or("wall", |j| ["the south wall", "the east wall", "the north wall", "the west wall"][j]);
        let via = drop.map_or("tray", |k| if drops[k].across { "tray, conduit across and down, slack cable" } else { "tray, conduit down the wall, junction box, slack cable" });
        p.conns.push(json!({"from": name_from.clone().unwrap_or(format!("{outside} (tray)")), "to": name_to.clone().unwrap_or(format!("{outside} (tray)")), "what": "power cable", "size": format!("{} mm", 2.0 * r), "length_mm": length.round(), "bends": bends + if drop.is_some() { 2.0 } else { 0.0 }, "via": via}));
    }
    for (f, n) in fed.iter().enumerate() { if *n == 0 && !idle.contains(&f) { p.open.push(open(&pts[feeds[f].0], "none of its cables could be laid".into(), "see the machines it feeds")); } }
    // the tray: two rails, a rung every 300, an arm under it every 1.5 m
    for lat in [-tw / 2.0, tw / 2.0] { for s in tray_line(&ring, s0, sg, x_first, far, lat, zt + TRAY_H / 2.0).windows(2) {
        p.item("cables", json!({"t": "bar", "m": "tray", "a": s[0], "b": s[1], "n": UP, "sy": 3.0, "sz": TRAY_H}));
        let (lo, hi) = grow(lo3(s[0], s[1]), hi3(s[0], s[1]), 2.0); p.fixtures.push(Ob { lo: [lo[0], lo[1], zt], hi: [hi[0], hi[1], zt + TRAY_H], id: "tray:rail".into() });
    } }
    for s in tray_line(&ring, s0, sg, x_first, far, 0.0, zt).windows(2) {
        let (dd, l) = (unit(sub(s[1], s[0])), len(sub(s[1], s[0])));
        let side = cross(UP, dd);
        let n = (l / 300.0).floor().max(1.0) as usize;
        for k in 0..n { let c = add(s[0], mul(dd, l * (k as f64 + 0.5) / n as f64)); p.item("cables", json!({"t": "bar", "m": "tray", "a": add(add(c, mul(side, -tw / 2.0)), [0.0, 0.0, 7.0]), "b": add(add(c, mul(side, tw / 2.0)), [0.0, 0.0, 7.0]), "n": UP, "sy": 22.0, "sz": 14.0})); }
        let (lo, hi) = grow(lo3(s[0], s[1]), hi3(s[0], s[1]), tw / 2.0);
        p.fixtures.push(Ob { lo: [lo[0], lo[1], zt], hi: [hi[0], hi[1], zt + 14.0], id: "tray:bed".into() });
    }
    let mut x = 150.0;
    while x < far {
        for sh in [0.0, 120.0, -120.0, 240.0, -240.0, 360.0, -360.0] {
            let (j, t) = ring.pos(s0 + sg * (x + sh));
            if t < 200.0 || t > ring.l[j] - 200.0 || x + sh < 60.0 || x + sh > far - 60.0 { continue; }
            let o = on(j, t, 0.0, zt);
            let (a, e) = (add(add(o, mul(U[j], -70.0)), [0.0, 0.0, -100.0]), add(add(o, mul(U[j], 70.0)), mul(N[j], toff + tw / 2.0 + 20.0)));
            let (lo, hi) = (lo3(a, e), hi3(a, e));
            if p.obs.iter().chain(&p.fixtures).any(|k| !k.id.starts_with("clear:") && !k.id.starts_with("near:") && !k.id.starts_with("keep:") && !k.id.starts_with("tray:") && overlap(&grow(lo, hi, 12.0), k.lo, k.hi)) { continue; }
            p.item("cables", json!({"t": "arm", "o": o, "n": N[j], "a": U[j], "len": toff + tw / 2.0 + 20.0, "pipes": []}));
            p.fixtures.push(Ob { lo: [lo[0], lo[1], zt - 41.0], hi: [hi[0], hi[1], zt - 0.5], id: "arm:tray".into() });
            break;
        }
        x += 1500.0;
    }
    if out_wall.is_some() {
        let v = tray_line(&ring, s0, sg, -(toff - 4.0), 1.0, 0.0, zt + TRAY_H / 2.0);
        let side = cross(UP, unit(sub(v[1], v[0])));
        p.item("cables", json!({"t": "bar", "m": "plate", "a": add(v[0], mul(side, -tw / 2.0 - 45.0)), "b": add(v[0], mul(side, tw / 2.0 + 45.0)), "n": UP, "sy": 8.0, "sz": TRAY_H + 70.0}));
    }
    let _ = done;
}
fn tray_line(ring: &Ring, s0: f64, sg: f64, x1: f64, x2: f64, lat: f64, z: f64) -> Vec<V3> {
    // before its first corner the tray may come through the wall, outside the ring: walk from 0 and push that end out
    let mut v = tray_pts(ring, s0, sg, x1.max(0.0), x2.max(0.0), lat, z);
    let e = tray_pts(ring, s0, sg, 0.0, 1.0, lat, z);
    let d = unit(sub(e[1], e[0]));
    if x1 < 0.0 { v[0] = add(v[0], mul(d, x1)); }
    if x2 < 0.0 { let n = v.len() - 1; v[n] = add(v[n], mul(d, x2)); }
    v
}

/// The check that knows nothing of how the ways were found: every stretch of every run against every box, door, clear
/// space, wall and other run. Returns what is hit; empty is a clean room.
fn audit(b: &Block, runs: &[Run], fixtures: &[Ob]) -> Vec<String> {
    let bx = boxes(b);
    let [w, d, h] = b.room;
    let mut bad = vec![];
    // whose it is: "gully:machine1.drain" belongs to the run and the machine of that port
    let of = |id: &str| id.split_once(':').map_or("", |x| x.1).to_string();
    let mut say = |s: String| if bad.len() < 40 && !bad.contains(&s) { bad.push(s) };
    for r in runs {
        for c in &r.caps {
            for x in &bx {
                let own = r.own.as_deref() == Some(x.id.as_str());
                if x.kind == "door" {
                    if seg_box(c.a, c.b, x.lo, x.hi) < c.r - 1.0 && !c.sleeve { say(format!("{} goes through {}", r.id, x.id)); }
                    if let Some(cl) = &x.clear { if seg_box(c.a, c.b, cl.0, cl.1) < c.r - 1.0 { say(format!("{} is in the swing of {}", r.id, x.id)); } }
                    continue;
                }
                if !(own && c.own_ok) && seg_box(c.a, c.b, x.lo, x.hi) < c.r - 1.0 { say(format!("{} goes through {}", r.id, x.id)); }
                if let Some(cl) = &x.clear { if !(own && r.what == "cable") && seg_box(c.a, c.b, cl.0, cl.1) < c.r - 1.0 { say(format!("{} is in the clear space of {}", r.id, x.id)); } }
                if let Some(cl) = &x.near { if !own && seg_box(c.a, c.b, cl.0, cl.1) < c.r - 1.0 { say(format!("{} is in the clear space of {}", r.id, x.id)); } }
            }
            if !c.sleeve { for q in [c.a, c.b] { if q[0].abs() > w / 2.0 - c.r + 1.0 || q[1].abs() > d / 2.0 - c.r + 1.0 || q[2] < c.r - 1.0 || q[2] > h - c.r + 1.0 { say(format!("{} goes into a wall, the floor or the ceiling at {:.0}, {:.0}, {:.0}", r.id, q[0], q[1], q[2])); } } }
            for f in fixtures { if of(&f.id) != of(&r.id) && seg_box(c.a, c.b, f.lo, f.hi) < c.r - 1.0 { say(format!("{} goes through {} near {:.0}, {:.0}, {:.0}", r.id, f.id, c.a[0], c.a[1], c.a[2])); } }
        }
    }
    for (i, r) in runs.iter().enumerate() {
        let (lo, hi) = r.caps.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |a, c| (lo3(a.0, lo3(sub(c.a, [c.r; 3]), sub(c.b, [c.r; 3]))), hi3(a.1, hi3(add(c.a, [c.r; 3]), add(c.b, [c.r; 3])))));
        for o in &runs[i + 1..] {
            let (j1, j2) = (r.joins.contains(&o.id), o.joins.contains(&r.id));
            'pair: for c in &r.caps { for e in &o.caps {
                if (c.join && j1) || (e.join && j2) { continue; }
                if (0..3).any(|k| e.a[k].min(e.b[k]) - e.r > hi[k] || e.a[k].max(e.b[k]) + e.r < lo[k]) { continue; }
                if seg_seg(c.a, c.b, e.a, e.b) < c.r + e.r - 1.0 { say(format!("{} and {} run through each other near {:.0}, {:.0}, {:.0}", r.id, o.id, c.a[0], c.a[1], c.a[2])); break 'pair; }
            } }
        }
    }
    for f in fixtures { for x in &bx { if x.kind != "door" && of(&f.id).split('.').next() != Some(x.id.as_str()) && overlap(&(f.lo, f.hi), x.lo, x.hi) { say(format!("{} is inside {}", f.id, x.id)); } } }
    bad
}

#[cfg(test)]
mod tests {
    use crate::compose::{block, fill, fit, Ask, How};
    /// The ready check: `cargo test --release sweep` (40 seeds, two rooms, about 20 s); a debug build does 4 seeds.
    #[test]
    fn sweep_nothing_runs_through_anything_and_nine_ports_in_ten_are_joined_or_closed_with_a_reason() {
        let r = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        // the same folders as the compose tests name, theirs for the looping generator included: the tests share the process
        std::env::set_var("GEN3D_SCRIPTS", format!("{r}/crates/gen3d/tests/proto;{r}/scripts;{}", std::env::temp_dir().join("gen3d_compose_loop").display()));
        gen_script::hooks(crate::scene::call, fit);
        let seeds: Vec<u64> = (1..=if cfg!(debug_assertions) { 4 } else { 40 }).collect();
        let jobs: Vec<(u64, [f64; 3])> = seeds.iter().flat_map(|s| [[7000.0, 5000.0, 2800.0], [10000.0, 6000.0, 3200.0]].map(|room| (*s, room))).collect();
        let n = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
        let rows: Vec<(u64, [f64; 3], serde_json::Value)> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..n).map(|k| { let jobs = &jobs; sc.spawn(move || jobs.iter().skip(k).step_by(n).map(|(seed, room)| {
                let b = block(&Ask { room: *room, topic: "maintenance".into(), seed: *seed, condition: serde_json::Value::Null }).unwrap();
                let m = fill(&b, &How { gray: false, only: None, walls: None, merge: false }).unwrap();
                (*seed, *room, m.report["systems"].clone())
            }).collect::<Vec<_>>()) }).collect();
            hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        let (mut all, mut ok, mut joined, mut tris, mut ms) = (0, 0, 0, 0u64, 0u64);
        let mut bad = vec![];
        for (seed, room, s) in &rows {
            for k in ["hits", "faults"] { for h in s[k].as_array().unwrap() { bad.push(format!("seed {seed} room {}: {h}", room[0])); } }
            all += s["ports"]["all"].as_u64().unwrap(); joined += s["ports"]["joined"].as_u64().unwrap();
            ok += s["ports"]["joined"].as_u64().unwrap() + s["ports"]["closed_with_a_reason"].as_u64().unwrap();
            tris = tris.max(s["triangles"].as_u64().unwrap()); ms = ms.max(s["ms"].as_u64().unwrap());
            for o in s["not_connected"].as_array().unwrap() { assert!(o["why"].as_str().is_some_and(|w| !w.is_empty()) && o["fix"].as_str().is_some_and(|w| !w.is_empty()), "seed {seed}: {o}"); }
        }
        let mut whys: std::collections::BTreeMap<String, usize> = Default::default();
        for (_, _, s) in &rows { for o in s["not_connected"].as_array().unwrap() { let k: String = format!("{} {}: {}", o["kind"].as_str().unwrap(), o["port"].as_str().unwrap().split('.').nth(1).unwrap_or(""), o["why"].as_str().unwrap()).chars().filter(|c| !c.is_ascii_digit()).collect(); *whys.entry(k).or_default() += 1; } }
        let mut whys: Vec<_> = whys.into_iter().collect(); whys.sort_by(|a, b| b.1.cmp(&a.1));
        for (k, n) in whys.iter().take(14) { println!("{n:4} {k}"); }
        let mut t: Vec<u64> = rows.iter().map(|r| r.2["triangles"].as_u64().unwrap()).collect(); t.sort();
        println!("triangles: middle {}, nine in ten under {}, most in seed {:?}", t[t.len() / 2], t[t.len() * 9 / 10], rows.iter().max_by_key(|r| r.2["triangles"].as_u64()).map(|r| (r.0, r.1[0])));
        println!("rooms {}, ports {all}, joined {joined} ({:.1}%), joined or closed with a reason {ok}, most triangles {tris}, slowest {ms} ms", rows.len(), 100.0 * joined as f64 / all as f64);
        assert!(bad.is_empty(), "{} of {} rooms:\n{}", bad.len(), rows.len(), bad.join("\n"));
        assert!(joined * 10 >= all * 9, "only {joined} of {all} ports are joined");
        assert!(ok == all && tris < 250_000);
    }
}
