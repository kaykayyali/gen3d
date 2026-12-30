//! Tubular runs. A pipe, a hose, a cable, a wire, a rope and a string are the same thing: a section carried along a path through the points that hold it.
//! They differ in stiffness (how gently they may bend), slack (how much longer they are than the straight line) and section.
//! Sag is the exact hanging curve (a catenary) of the given length, so the same input always gives the same shape; no simulation runs.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use shape::*;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Pipe, Hose, Cable, Wire, Rope, String, Neon }

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum End { Plain, Cap, Flange, Connector }

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub kind: Kind,
    /// Outer radius, mm.
    pub radius: f64,
    /// Where it starts, every point that holds it, where it ends, mm.
    pub points: Vec<V3>,
    /// Extra length between two holding points, as a share of the straight distance (0.05 = 5 % longer). One number, or one per span. Not for pipes.
    #[serde(default)]
    pub slack: Option<Slack>,
    /// How far each span hangs below the straight line between its two points, mm. One number, or one per span. Instead of slack.
    #[serde(default)]
    pub sag: Option<Slack>,
    /// Radius of a pipe's bends, mm.
    #[serde(default)]
    pub bend_radius: Option<f64>,
    /// The tightest bend allowed, mm, when it must be wider than the kind needs (a bundle's lead, so that the
    /// cables on the inside of its bends still bend gently enough).
    #[serde(default)]
    pub min_bend: Option<f64>,
    /// Wall thickness of a pipe or hose, mm.
    #[serde(default)]
    pub wall: Option<f64>,
    /// Ribs along a hose.
    #[serde(default)]
    pub ribbed: bool,
    /// Clamps with a mounting plate, reaching towards this direction: at every holding point between the ends, or on a pipe's straight stretches.
    #[serde(default)]
    pub clamps: Option<V3>,
    /// Distance from the middle of the run to the mounting surface, mm.
    #[serde(default)]
    pub standoff: Option<f64>,
    #[serde(default = "plain")]
    pub start: End,
    #[serde(default = "plain")]
    pub end: End,
    /// Sides of the round section.
    #[serde(default)]
    pub sides: Option<usize>,
    #[serde(default)]
    pub max_triangles: Option<usize>,
}
fn plain() -> End { End::Plain }

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum Slack { All(f64), Each(Vec<f64>) }

struct Preset { rigid: bool, smooth: f64, min_bend: f64, sides: usize, slack: f64, mat: Material }

fn preset(k: Kind) -> Preset {
    let m = Material::new;
    let p = |rigid, smooth, min_bend, sides, slack, mat| Preset { rigid, smooth, min_bend, sides, slack, mat };
    match k {
        Kind::Pipe => p(true, 0.0, 1.5, 32, 0.0, m("M_Pipe_Steel", [0.55, 0.56, 0.58], 1.0, 0.38)),
        Kind::Neon => p(true, 0.0, 1.5, 16, 0.0, Material::glow("M_Neon", [0.1, 0.9, 1.0], 8.0)),
        Kind::Hose => p(false, 7.0, 4.0, 24, 0.05, m("M_Hose_Rubber", [0.035, 0.035, 0.04], 0.0, 0.7)),
        Kind::Cable => p(false, 6.0, 4.0, 16, 0.04, m("M_Cable_Sheath", [0.02, 0.02, 0.022], 0.0, 0.5)),
        Kind::Wire => p(false, 4.0, 3.0, 12, 0.02, m("M_Wire_Copper", [0.72, 0.38, 0.2], 1.0, 0.35)),
        Kind::Rope => p(false, 3.0, 2.0, 24, 0.08, m("M_Rope_Hemp", [0.42, 0.3, 0.17], 0.0, 0.95)),
        Kind::String => p(false, 2.0, 1.5, 8, 0.1, m("M_String_Cotton", [0.75, 0.7, 0.6], 0.0, 0.95)),
    }
}

/// The hanging curve of length `l` from a to b, sampled about every `step` mm. None when the span is too close to vertical to hang.
pub fn hang(a: V3, b: V3, l: f64, step: f64) -> Option<Vec<V3>> {
    let (dx, dy, h) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let (d, chord) = (dx.hypot(dy), len(sub(b, a)));
    let n = ((l / step).ceil() as usize).clamp(8, 2000);
    if l <= chord * (1.0 + 1e-9) { return Some((0..=n).map(|i| lerp(a, b, i as f64 / n as f64)).collect()); }
    if d < 0.02 * chord { return None; }
    // sinh(x)/x = sqrt(l^2 - h^2)/d gives the curve's scale c = d/(2x)
    let k = (l * l - h * h).sqrt() / d;
    let (mut lo, mut hi) = (1e-9, 1.0);
    while f64::sinh(hi) / hi < k { hi *= 2.0; }
    for _ in 0..200 { let m = (lo + hi) / 2.0; if f64::sinh(m) / m < k { lo = m } else { hi = m } }
    let c = d / (lo + hi);
    let x0 = d / 2.0 - c * (h / l).atanh();                        // where the lowest point of the curve lies, from a
    let s0 = c * ((0.0 - x0) / c).sinh();
    Some((0..=n).map(|i| {                                          // even steps along the curve
        let x = if i == 0 { 0.0 } else if i == n { d } else { x0 + c * ((s0 + l * i as f64 / n as f64) / c).asinh() };
        let z = c * (((x - x0) / c).cosh() - (x0 / c).cosh());
        [a[0] + dx * x / d, a[1] + dy * x / d, a[2] + z]
    }).collect())
}

fn drop_of(c: &[V3]) -> f64 {
    let (a, ab) = (c[0], sub(c[c.len() - 1], c[0]));
    c.iter().map(|q| a[2] + ab[2] * dot(sub(*q, a), [ab[0], ab[1], 0.0]) / (ab[0] * ab[0] + ab[1] * ab[1]).max(1e-12) - q[2]).fold(0.0, f64::max)
}
/// The slack that makes a span hang `sag` mm below its straight line.
pub fn slack_for(a: V3, b: V3, sag: f64) -> Option<f64> {
    if sag <= 0.0 { return Some(0.0); }
    let chord = len(sub(b, a));
    let (mut lo, mut hi) = (0.0, 0.001);
    while drop_of(&hang(a, b, chord * (1.0 + hi), chord / 400.0)?) < sag { hi *= 2.0; if hi > 50.0 { return None; } }
    for _ in 0..50 { let m = (lo + hi) / 2.0; if drop_of(&hang(a, b, chord * (1.0 + m), chord / 400.0)?) < sag { lo = m } else { hi = m } }
    Some((lo + hi) / 2.0)
}

/// Straight runs joined by true arcs of radius r.
fn bent(p: &[V3], r: f64) -> Result<Vec<V3>, String> {
    let n = p.len();
    let mut cut = vec![0.0; n];
    for i in 1..n - 1 {
        let turn = dot(unit(sub(p[i], p[i - 1])), unit(sub(p[i + 1], p[i]))).clamp(-1.0, 1.0).acos();
        if turn > 150f64.to_radians() { return Err(format!("the pipe folds back on itself at point {i} (turn {:.0} degrees); move that point or add one more", turn.to_degrees())); }
        cut[i] = r * (turn / 2.0).tan();
    }
    for i in 0..n - 1 {
        let l = len(sub(p[i + 1], p[i]));
        if cut[i] + cut[i + 1] > l + 1e-9 {
            return Err(format!("bend_radius {r:.1} does not fit between points {i} and {}; at most {:.1} fits, or move the points further apart", i + 1, r * l / (cut[i] + cut[i + 1]) * 0.999));
        }
    }
    let mut out = vec![p[0]];
    for i in 1..n - 1 {
        let (u, v) = (unit(sub(p[i], p[i - 1])), unit(sub(p[i + 1], p[i])));
        let turn = dot(u, v).clamp(-1.0, 1.0).acos();
        if turn < 1e-4 { out.push(p[i]); continue; }
        let a = sub(p[i], mul(u, cut[i]));
        let w = unit(sub(v, mul(u, dot(u, v))));
        let c = add(a, mul(w, r));
        let m = ((turn.to_degrees() / 7.5).ceil() as usize).max(2);
        for k in 0..=m { let t = turn * k as f64 / m as f64; out.push(add(c, add(mul(u, r * t.sin()), mul(w, -r * t.cos())))); }
    }
    out.push(p[n - 1]);
    let mut q: Vec<V3> = vec![];
    for x in out { if q.last().map_or(true, |l| len(sub(x, *l)) > 1e-6) { q.push(x); } }
    Ok(q)
}

fn arc(p: &[V3]) -> Vec<f64> { let mut s = vec![0.0]; for w in p.windows(2) { s.push(s[s.len() - 1] + len(sub(w[1], w[0]))); } s }
fn at(p: &[V3], s: &[f64], x: f64) -> V3 {
    let x = x.clamp(0.0, s[s.len() - 1]);
    let i = s.partition_point(|&v| v < x).clamp(1, s.len() - 1);
    lerp(p[i - 1], p[i], if s[i] > s[i - 1] { (x - s[i - 1]) / (s[i] - s[i - 1]) } else { 0.0 })
}

/// Stiffness: round off the path over `reach` mm, then lift it back so that it still passes exactly through every holding point.
fn stiffen(p: &[V3], hold: &[f64], reach: f64, step: f64) -> (Vec<V3>, Vec<usize>) {
    let s = arc(p);
    let total = s[s.len() - 1];
    // one sample falls exactly on every holding point
    let (mut xs, mut idx) = (vec![0.0], vec![0]);
    for w in hold.windows(2) { let n = (((w[1] - w[0]) / step).ceil() as usize).max(4); for k in 1..=n { xs.push(w[0] + (w[1] - w[0]) * k as f64 / n as f64); } idx.push(xs.len() - 1); }
    let look = |x: f64| { // past the ends the path is mirrored through the end point, which keeps the ends where they are
        if x < 0.0 { sub(mul(p[0], 2.0), at(p, &s, -x)) } else if x > total { sub(mul(p[p.len() - 1], 2.0), at(p, &s, 2.0 * total - x)) } else { at(p, &s, x) } };
    let fine = ((6.0 * reach / step).ceil() as i32).max(12); // closer than the steps along the path, else every sample leaves a small kink
    let soft = |x: f64| { let (mut o, mut w) = ([0.0; 3], 0.0);
        for k in -fine..=fine { let t = 3.0 * k as f64 / fine as f64; let g = (-t * t / 2.0).exp(); o = add(o, mul(look(x + t * reach), g)); w += g; } mul(o, 1.0 / w) };
    let off: Vec<V3> = hold.iter().zip(&idx).map(|(&h, _)| sub(at(p, &s, h), soft(h))).collect();
    let q = xs.iter().map(|&x| {
        let mut o = soft(x);
        for (j, &h) in hold.iter().enumerate() {
            // a smooth bump around each holding point that has died out at its neighbours
            let room = if x < h { if j > 0 { h - hold[j - 1] } else { f64::MAX } } else if j + 1 < hold.len() { hold[j + 1] - h } else { f64::MAX };
            let t = (x - h).abs() / (4.0 * reach).min(room);
            if t < 1.0 { o = add(o, mul(off[j], (1.0 - t * t).powi(3))); }
        }
        o
    }).collect();
    (q, idx)
}

/// Tightest bend of a path, mm, and where.
fn tightest(p: &[V3]) -> (f64, usize) {
    let mut best = (f64::MAX, 0);
    for i in 1..p.len() - 1 {
        let (a, b, c) = (len(sub(p[i], p[i - 1])), len(sub(p[i + 1], p[i])), len(sub(p[i + 1], p[i - 1])));
        let area2 = len(cross(sub(p[i], p[i - 1]), sub(p[i + 1], p[i])));
        if area2 > 1e-9 { let r = a * b * c / (2.0 * area2); if r < best.0 { best = (r, i); } }
    }
    best
}

pub fn make(s: &Spec) -> Result<Made, Vec<String>> {
    let pre = preset(s.kind);
    let mb = (pre.min_bend * s.radius).max(s.min_bend.unwrap_or(0.0));
    let r = s.radius;
    let mut bad = vec![];
    if !(0.2..=1000.0).contains(&r) { bad.push(format!("radius {r} is outside 0.2 to 1000 mm")); }
    if s.points.len() < 2 { bad.push("points: at least a start and an end are needed".into()); }
    if s.points.iter().flatten().any(|x| !x.is_finite()) { bad.push("points: every coordinate must be a number".into()); }
    if !bad.is_empty() { return Err(bad); }
    let spans = s.points.len() - 1;
    for i in 0..spans { let l = len(sub(s.points[i + 1], s.points[i])); if l < 4.0 * r { bad.push(format!("points {i} and {} are {l:.1} mm apart; keep at least {:.1} (4 x radius)", i + 1, 4.0 * r)); } }
    let each = |x: &Slack| match x { Slack::All(v) => vec![*v; spans], Slack::Each(v) => v.clone() };
    let mut slack = s.slack.as_ref().map_or(vec![pre.slack; spans], each);
    if let Some(g) = &s.sag {
        let g = each(g);
        if s.slack.is_some() { bad.push("give sag or slack, not both".into()); }
        if pre.rigid { bad.push("a pipe or neon tube is rigid and does not sag; use hose, cable, wire, rope or string for that".into()); }
        else if g.len() != spans { bad.push(format!("sag has {} numbers but there are {spans} spans", g.len())); }
        else if g.iter().any(|x| !(0.0..=1e6).contains(x)) { bad.push("sag is in mm and must not be negative".into()); }
        else { for i in 0..spans { match slack_for(s.points[i], s.points[i + 1], g[i]) { Some(x) => slack[i] = x, None => bad.push(format!("span {i} cannot hang {} mm: it is too steep or too short", g[i])) } } }
    }
    if slack.len() != spans { bad.push(format!("slack has {} numbers but there are {spans} spans", slack.len())); }
    if s.sag.is_none() && slack.iter().any(|x| !(0.0..=3.0).contains(x)) { bad.push("slack must be between 0 and 3".into()); }
    if pre.rigid && slack.iter().any(|&x| x > 0.0) { bad.push("a pipe or neon tube is rigid and has no slack; use hose, cable, wire, rope or string for that".into()); }
    if !pre.rigid && s.bend_radius.is_some() { bad.push("bend_radius is for pipes; flexible kinds bend by themselves".into()); }
    if s.ribbed && s.kind != Kind::Hose { bad.push("ribbed is for a hose".into()); }
    let hollow = matches!(s.kind, Kind::Pipe | Kind::Hose);
    let wall = match s.wall { Some(_) if !hollow => { bad.push("wall is for a pipe or a hose".into()); None }
        Some(w) if !(0.02 * r..=0.8 * r).contains(&w) => { bad.push(format!("wall {w} must be between {:.2} and {:.2} for radius {r}", 0.02 * r, 0.8 * r)); None }
        Some(w) => Some(w), None => hollow.then_some(if s.kind == Kind::Pipe { 0.12 * r } else { 0.2 * r }) };
    let sides = s.sides.unwrap_or(pre.sides);
    if !(6..=128).contains(&sides) { bad.push("sides must be between 6 and 128".into()); }
    let stand = s.standoff.unwrap_or(3.0 * r);
    if s.clamps.is_some() && stand < 1.6 * r { bad.push(format!("standoff {stand} is inside the clamp; use at least {:.1}", 1.6 * r)); }
    if !bad.is_empty() { return Err(bad); }

    let mut warn: Vec<String> = vec![];
    let (path, hold_ix, sag) = if pre.rigid {
        let b = s.bend_radius.unwrap_or(3.0 * r);
        if b < mb { return Err(vec![format!("bend_radius {b} is too tight; use at least {:.1} (1.5 x radius)", mb)]); }
        (bent(&s.points, b).map_err(|e| vec![e])?, vec![], vec![0.0; spans])
    } else {
        let step = (r * 0.7).max(0.15);
        let shortest = (0..spans).map(|i| len(sub(s.points[i + 1], s.points[i]))).fold(f64::MAX, f64::min);
        let start = (pre.smooth * r).min(shortest / 6.0);
        let mut curve = |i: usize, a: V3, b: V3| { let l = len(sub(b, a)) * (1.0 + slack[i]);
            hang(a, b, l, step).unwrap_or_else(|| { let w = format!("span {i} is almost vertical, so its slack cannot hang; it is drawn straight"); if !warn.contains(&w) { warn.push(w); } hang(a, b, 0.0, step).unwrap() }) };
        // where the run turns sharply over a holding point it lies on it in a short arc, like a rope over a hook
        let first: Vec<Vec<V3>> = (0..spans).map(|i| curve(i, s.points[i], s.points[i + 1])).collect();
        let mut rest = vec![[0.0; 3]; spans + 1];
        for k in 1..spans {
            let (a, b) = (&first[k - 1], &first[k]);
            let (u, v) = (unit(sub(a[a.len() - 1], a[a.len() - 2])), unit(sub(b[1], b[0])));
            if dot(u, v) < 0.6 {
                let e = add(u, v);
                let e = if len(e) > 0.25 { unit(e) } else { let h = cross(u, [0.0, 0.0, 1.0]); if len(h) > 0.2 { unit(h) } else { side(u) } };
                let room = len(sub(s.points[k], s.points[k - 1])).min(len(sub(s.points[k + 1], s.points[k])));
                rest[k] = mul(e, (1.3 * mb).max(1.6 * start).min(0.22 * room));
            }
        }
        let (mut p, mut hold, mut sag) = (vec![s.points[0]], vec![0.0], vec![]);
        for i in 0..spans {
            let (a, b) = (add(s.points[i], rest[i]), sub(s.points[i + 1], rest[i + 1]));
            let c = curve(i, a, b);
            sag.push(drop_of(&c));
            if len(rest[i]) > 0.0 { p.push(a); }
            p.extend(&c[1..]);
            if len(rest[i + 1]) > 0.0 { p.push(s.points[i + 1]); }
            hold.push(*arc(&p).last().unwrap());
        }
        // stiffer until no bend is tighter than this kind allows
        let mut reach = start;
        let (mut q, mut ix) = stiffen(&p, &hold, reach, step);
        for _ in 0..12 { if tightest(&q).0 >= mb || reach >= shortest / 2.0 { break; } reach = (reach * 1.25).min(shortest / 2.0); (q, ix) = stiffen(&p, &hold, reach, step); }
        (q, ix, sag)
    };
    let total = *arc(&path).last().unwrap();
    let (tight, where_) = tightest(&path);
    if tight < mb * 0.98 {
        return Err(vec![format!("it would bend to a radius of {tight:.1} mm near {:?}, but a {} of radius {r} needs {:.1}; use less slack, a smaller radius, or move the points further apart",
            path[where_].map(|x| x.round()), serde_json::to_value(s.kind).unwrap().as_str().unwrap(), mb)]);
    }
    // does it run into itself?
    let sa = arc(&path);
    let m = ((total / r).ceil() as usize).clamp(2, 3000);
    let dots: Vec<V3> = (0..=m).map(|i| at(&path, &sa, total * i as f64 / m as f64)).collect();
    let gap = (std::f64::consts::PI * mb).max(4.0 * r);
    for i in 0..dots.len() { for j in i + 1..dots.len() { if (j - i) as f64 * total / m as f64 > gap && len(sub(dots[i], dots[j])) < 1.9 * r {
        return Err(vec![format!("it runs into itself near {:?}; move the points apart or use less slack", dots[i].map(|x| x.round()))]);
    } } }

    let f = frames(&path);
    let name = |x: &str| format!("{}_{x}", serde_json::to_value(s.kind).unwrap().as_str().unwrap());
    let tube = match s.kind {
        Kind::Rope | Kind::String => { // three strands laid round each other, as one solid
            let lay = 7.0 * r; let a0 = sa.clone();
            Part::sweep(&name("body"), pre.mat, &f, sides, None, move |i, a| { let t = (1.5 * (a - a0[i] / lay * std::f64::consts::TAU)).cos().abs(); r * (0.72 + 0.28 * t.sqrt()) })
        }
        Kind::Hose if s.ribbed => { let a0 = sa.clone(); let pitch = 2.8 * r / 2.0;
            Part::sweep(&name("body"), pre.mat, &f, sides, wall, move |i, _| r * (0.93 + 0.07 * (a0[i] / pitch * std::f64::consts::TAU).cos())) }
        _ => Part::sweep(&name("body"), pre.mat, &f, sides, wall, |_, _| r),
    };
    let mut parts = vec![tube];
    let fit = sides.max(24);
    let collar = |nm: String, fr: Frame, ro: f64, h0: f64, h1: f64| { let e = (0.12 * (ro - r)).min(0.1 * (h1 - h0)).max(0.02 * r); let ri = 0.96 * r;
        Part::ring(&nm, FITTING, fr, &[(ri, h0), (ro - e, h0), (ro, h0 + e), (ro, h1 - e), (ro - e, h1), (ri, h1)], fit) };
    let last = f.len() - 1;
    let mut ports = vec![];
    for (e, i, nm) in [(s.start, 0, "start"), (s.end, last, "end")] {
        let z = if i == 0 { mul(f[i].z, -1.0) } else { f[i].z };       // out of the run
        let fr = Frame { o: f[i].o, x: f[i].x, y: cross(z, f[i].x), z };
        match e {
            End::Plain => {}
            End::Cap => { parts.push(collar(name(&format!("{nm}_cap_rim")), fr, 1.2 * r, -1.2 * r, 0.05 * r)); parts.push(Part::rod(&name(&format!("{nm}_cap")), FITTING, fr, 1.2 * r, 0.04 * r, 0.3 * r, fit)); }
            End::Flange => {
                parts.push(collar(name(&format!("{nm}_flange")), fr, 1.9 * r, -0.35 * r, 0.0));
                parts.push(collar(name(&format!("{nm}_flange_neck")), fr, 1.25 * r, -1.1 * r, -0.3 * r));
                for k in 0..6 { let a = std::f64::consts::TAU * k as f64 / 6.0; let g = Frame { o: fr.p(1.58 * r * a.cos(), 1.58 * r * a.sin(), 0.0), ..fr };
                    parts.push(Part::rod(&name(&format!("{nm}_bolt{k}")), FITTING, g, 0.16 * r, -0.55 * r, -0.3 * r, 6)); }
            }
            End::Connector => { parts.push(collar(name(&format!("{nm}_boot")), fr, 1.35 * r, -3.0 * r, -0.9 * r)); parts.push(Part::rod(&name(&format!("{nm}_plug")), FITTING, fr, 1.6 * r, -1.0 * r, 1.5 * r, fit)); }
        }
        let reach = match e { End::Connector => 1.5 * r, End::Cap => 0.3 * r, _ => 0.0 };
        ports.push(Port::new(nm, fr.p(0.0, 0.0, reach), z, r));
    }
    if let Some(d) = s.clamps {
        let d = unit(d);
        // flexible runs are held at their holding points; a pipe is held in the middle of its straight stretches, never on a bend
        let spots: Vec<(usize, Frame)> = if pre.rigid {
            f.windows(2).filter(|w| len(sub(w[1].o, w[0].o)) >= 8.0 * r).map(|w| Frame { o: lerp(w[0].o, w[1].o, 0.5), ..Frame::at(w[0].o, sub(w[1].o, w[0].o)) }).enumerate().map(|(k, g)| (k + 1, g)).collect()
        } else { (1..spans).map(|k| (k, f[hold_ix[k]])).collect() };
        for (k, g) in spots {
            let w = unit(sub(d, mul(g.z, dot(d, g.z))));
            if dot(d, g.z).abs() > 0.8 { warn.push(format!("no clamp {k}: the run goes straight towards the mounting direction there")); continue; }
            parts.push(collar(name(&format!("clamp{k}")), g, 1.35 * r, -0.6 * r, 0.6 * r));
            let post = Frame::at(g.o, w);
            parts.push(Part::rod(&name(&format!("clamp{k}_post")), FITTING, post, 0.4 * r, 1.2 * r, stand - 0.15 * r, 16));
            parts.push(Part::rod(&name(&format!("clamp{k}_plate")), FITTING, post, 1.3 * r, stand - 0.25 * r, stand, fit));
        }
    }
    let tris: usize = parts.iter().map(|p| p.t.len()).sum();
    let limit = s.max_triangles.unwrap_or(60_000);
    let faults: Vec<String> = parts.iter().flat_map(|p| p.faults()).collect();
    if !faults.is_empty() { return Err(faults.into_iter().map(|x| format!("generator fault, please report: {x}")).collect()); }
    if tris > limit { return Err(vec![format!("{tris} triangles is over the limit of {limit}; use fewer sides (now {sides}) or a shorter run")]); }
    let miss = if pre.rigid { 0.0 } else { s.points.iter().zip(&hold_ix).map(|(p, &i)| len(sub(*p, path[i]))).fold(0.0, f64::max) };
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in &parts { let (a, b) = p.bounds(); for i in 0..3 { lo[i] = lo[i].min(a[i]); hi[i] = hi[i].max(b[i]); } }
    let r2 = |x: f64| (x * 100.0).round() / 100.0;
    let report = json!({"ok": true, "kind": s.kind, "length_mm": r2(total), "box": [lo.map(r2), hi.map(r2)], "sag_mm": sag.iter().map(|&x| r2(x)).collect::<Vec<_>>(),
        "tightest_bend_mm": if tight < 1e6 { json!(r2(tight)) } else { json!("straight") }, "misses_a_holding_point_by_mm": r2(miss), "triangles": tris,
        "parts": parts.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), "every_part_closed": true, "ports": ports, "warnings": warn});
    Ok(Made { parts, ports, frames: vec![], sites: vec![], path, motions: vec![], traces: vec![], report })
}

pub fn help() -> Value {
    json!({"name": "run", "role": "primitive", "makes": "pipe, hose, cable, wire, rope or string through the points that hold it", "units": "mm, z up", "fields": {
        "kind": "pipe | hose | cable | wire | rope | string | neon (needed); neon is a glowing glass tube that bends like a pipe", "radius": "outer radius, 0.2 to 1000 (needed)",
        "points": "[[x,y,z], ...] start, end, and between them only places where something holds the run (a clamp, hook or post; for a pipe: its corners). Never add a point in the air to make it hang; use sag. At least 4 x radius apart (needed)",
        "sag": "how far it hangs below the straight line between two points, in mm; one number or one per span; 0 is pulled tight; not for pipe. The easiest way to say how much it hangs",
        "slack": "instead of sag: extra length per span: 0 is tight, 0.05 is 5 % longer than straight; one number or one per span; not for pipe. Defaults: hose 0.05, cable 0.04, wire 0.02, rope 0.08, string 0.1",
        "bend_radius": "pipe only, default 3 x radius, at least 1.5 x radius", "wall": "pipe and hose, default 0.12 and 0.2 x radius", "ribbed": "hose only, true or false",
        "clamps": "[x,y,z] direction of the wall or ceiling: puts a clamp with a post and plate at every point between the ends (a pipe: in the middle of each straight stretch)", "standoff": "run middle to the mounting surface, default 3 x radius",
        "start": "plain | cap | flange | connector", "end": "plain | cap | flange | connector", "sides": "6 to 128", "max_triangles": "default 60000"},
        "example": {"kind": "cable", "radius": 8, "points": [[0, 0, 1000], [600, 0, 1050], [1400, 0, 900]], "sag": [60, 150], "clamps": [0, 0, 1], "start": "connector"}})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spec(j: Value) -> Spec { serde_json::from_value(j).unwrap() }
    fn ok(j: Value) -> Made { make(&spec(j.clone())).unwrap_or_else(|e| panic!("{j}: {e:?}")) }

    #[test]
    fn hanging_curve_has_the_asked_length_and_ends() {
        for (b, k) in [([1000.0, 0.0, 0.0], 1.001), ([1000.0, 0.0, 0.0], 1.5), ([300.0, 400.0, -250.0], 1.2), ([50.0, 0.0, 800.0], 1.3)] {
            let l = len(b) * k;
            let c = hang([0.0; 3], b, l, 0.5).unwrap();
            assert!(len(sub(*c.last().unwrap(), b)) < 1e-6, "{b:?}");
            assert!((arc(&c).last().unwrap() / l - 1.0).abs() < 1e-4, "{} {l}", arc(&c).last().unwrap());
        }
    }
    #[test]
    fn sag_matches_the_textbook_parabola_when_small() { // s^2 = 3/8 * span * extra length
        let c = hang([0.0; 3], [1000.0, 0.0, 0.0], 1001.0, 1.0).unwrap();
        let low = -c.iter().map(|p| p[2]).fold(0.0, f64::min);
        assert!((low - (0.375f64 * 1000.0 * 1.0).sqrt()).abs() < 0.1, "{low}");
    }
    #[test]
    fn sag_in_millimetres_is_what_you_get() {
        for (b, g) in [([3000.0, 0.0, 1800.0], 150.0), ([6000.0, 0.0, 1800.0], 600.0), ([900.0, 300.0, 1300.0], 80.0)] {
            let m = ok(json!({"kind": "cable", "radius": 8, "points": [[0.0, 0.0, 1800.0], b], "sag": g}));
            assert!((m.report["sag_mm"][0].as_f64().unwrap() - g).abs() < 0.5, "{} {g}", m.report["sag_mm"]);
        }
    }
    #[test]
    fn every_kind_is_closed_and_passes_its_holding_points() {
        for k in ["hose", "cable", "wire", "rope", "string"] {
            let m = ok(json!({"kind": k, "radius": 8, "points": [[0,0,900],[500,0,1000],[1100,200,800],[1500,200,1000]], "clamps": [0,0,1], "start": "connector", "end": "cap"}));
            assert!(m.report["misses_a_holding_point_by_mm"].as_f64().unwrap() < 0.01);
            assert!(m.parts.iter().all(|p| p.faults().is_empty() && p.volume() > 0.0));
        }
        ok(json!({"kind": "hose", "radius": 20, "ribbed": true, "points": [[0,0,900],[900,0,900]], "slack": 0.1}));
    }
    #[test]
    fn pipe_volume_is_the_textbook_one() { // Pappus: section area x length of the middle line
        let m = ok(json!({"kind": "pipe", "radius": 20, "wall": 4, "sides": 128, "points": [[0,0,0],[500,0,0],[500,400,0],[500,400,300]], "bend_radius": 80}));
        let want = std::f64::consts::PI * (400.0 - 256.0) * (1200.0 - 4.0 * 80.0 + std::f64::consts::PI * 80.0);
        assert!((m.parts[0].volume() / want - 1.0).abs() < 0.003, "{} {want}", m.parts[0].volume());
    }
    #[test]
    fn bad_input_says_what_would_work() {
        let e = |j| make(&spec(j)).err().unwrap().join(" ");
        assert!(e(json!({"kind": "pipe", "radius": 20, "points": [[0,0,0],[100,0,0],[100,100,0]], "bend_radius": 150})).contains("at most"));
        assert!(e(json!({"kind": "pipe", "radius": 20, "points": [[0,0,0],[500,0,0]], "slack": 0.1})).contains("rigid"));
        assert!(e(json!({"kind": "cable", "radius": 20, "points": [[0,0,0],[10,0,0]]})).contains("apart"));
        assert!(e(json!({"kind": "cable", "radius": 10, "points": [[0,0,0],[60,0,0]], "slack": 2.5})).contains("slack"));
    }
    #[test]
    fn random_specs_are_sound_or_refused() {
        let mut x = 20261216u64;
        let mut u = |a: f64, b: f64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; a + (b - a) * (x % 1_000_000) as f64 / 1e6 };
        let (mut made, mut refused) = (0, 0);
        let mut why = std::collections::BTreeMap::<String, i32>::new();
        for i in 0..600 {
            let k = ["pipe", "hose", "cable", "wire", "rope", "string"][i % 6];
            let n = 2 + (u(0.0, 4.0) as usize);
            let pts: Vec<V3> = (0..n).map(|_| [u(0.0, 2000.0), u(0.0, 2000.0), u(0.0, 2000.0)]).collect();
            let mut j = json!({"kind": k, "radius": u(1.0, 25.0), "points": pts, "clamps": [0, 0, 1], "start": "flange", "end": "connector", "max_triangles": 1_000_000});
            if k != "pipe" { j["slack"] = json!(u(0.0, 0.5)); }
            match make(&spec(j.clone())) {
                Ok(m) => { made += 1; assert!(m.parts.iter().all(|p| p.faults().is_empty()), "{j}"); assert!(m.report["misses_a_holding_point_by_mm"].as_f64().unwrap() < 0.01, "{j}"); }
                Err(e) => { refused += 1; *why.entry(format!("{k}: {}", &e[0][..24.min(e[0].len())])).or_insert(0) += 1; assert!(e.iter().all(|x| !x.contains("generator fault")), "{j} {e:?}"); }
            }
        }
        println!("made {made}, refused {refused}: {why:#?}");
        assert!(made > 300, "made {made}, refused {refused}");
    }
}
