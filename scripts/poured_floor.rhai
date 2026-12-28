// A poured concrete floor: bays with bitumen joints, and a gutter along the walls with a rebate its grating lies in. Top at z = 0, middle at x = y = 0.
import "_works" as n;
fn help() {
    #{ role: "archetype", makes: "a poured concrete floor in bays, with joints and a gutter along the walls",
       units: "mm",
       fields: #{ size: "[length, width] between the walls (needed)", lines_x: "where the joints across the length are (every `bay`)", lines_y: "the same for the width (every `bay`)", bay: "greatest bay when the lines are not given (2400)",
           skirt: "how far it runs on under the walls (400)", thick: "thickness (200)", joint: "width of a joint (12)", bevel: "tooled edge of a bay (6)",
           gutter: "#{from: from the wall (205), width (210), depth (120), ledge: what the grating rests on, each side (25), rebate: how deep the grating lies (30)}, or false", bridges: "where the gutter stops for a way: list of [\"front\", \"back\", \"left\" or \"right\", from, to]; front is -y, left is -x" },
       example: #{ size: [6000, 4800], bay: 2400 } }
}
fn lines(len, bay) { let k = n::hi((len / bay).ceiling(), 1.0); let out = []; for i in 1..k.to_int() { out.push(-len / 2.0 + len * i.to_float() / k); } out }
// a box from corner to corner; w widens its top edge for a lip that is not a knife
fn box(nm, m, x0, y0, x1, y1, z0, z1, w) {
    let r = |a, b, c, d| [[a, b], [c, b], [c, d], [a, d]];
    if w > 0.0 { loft(nm, m, [[r.call(x0, y0, x1, y1), z0], [r.call(x0, y0, x1, y1), z1 - w - 1.0], [r.call(x0 - w - 1.0, y0 - w - 1.0, x1 + w + 1.0, y1 + w + 1.0), z1]]) } else { loft(nm, m, [[r.call(x0, y0, x1, y1), z0], [r.call(x0, y0, x1, y1), z1]]) }
}
// what is left of [a, b] without the bridges of one side
fn runs(a, b, side, bridges) {
    let out = [[a, b]];
    for q in bridges { if q[0] != side { continue; } let p = num(q[1]); let e = num(q[2]); let next = []; for r in out { if e <= r[0] || p >= r[1] { next.push(r); continue; } if p > r[0] { next.push([r[0], p]); } if e < r[1] { next.push([e, r[1]]); } } out = next; }
    out
}
fn make(s) {
    n::fields(s, ["size", "lines_x", "lines_y", "bay", "skirt", "thick", "joint", "bevel", "gutter", "bridges"]);
    let L = num(s.size[0]); let W = num(s.size[1]); let sk = n::opt(s, "skirt", 400.0); let t = n::opt(s, "thick", 200.0); let j = n::opt(s, "joint", 12.0); let bv = n::opt(s, "bevel", 6.0); let bay = n::opt(s, "bay", 2400.0); if bv < 0.0 || bv > 20.0 { throw `bevel ${bv} must be between 0 and 20`; }
    if t < 80.0 { throw `thick ${t} is less than a floor that carries machines (80)`; } if j < 4.0 || j > 40.0 { throw `joint ${j} must be between 4 and 40`; }
    let X = n::opt(s, "lines_x", lines(L, bay)); let Y = n::opt(s, "lines_y", lines(W, bay));
    let xs = [-L / 2.0 - sk] + X.map(|v| num(v)) + [L / 2.0 + sk]; let ys = [-W / 2.0 - sk] + Y.map(|v| num(v)) + [W / 2.0 + sk];
    for v in [xs, ys] { for i in 1..v.len() { if v[i] - v[i - 1] < 300.0 + sk { throw `joints at ${v[i - 1]} and ${v[i]}: a bay needs at least ${300.0 + sk}, and the lines must rise`; } } }
    let m = model(); let c = n::concrete(); let g = n::opt(s, "gutter", #{}); let br = n::opt(s, "bridges", []); let cuts = [];      // [x0, y0, x1, y1, depth, lip]
    if g != false {
        let f = n::opt(g, "from", 205.0); let w = n::opt(g, "width", 210.0); let d = n::opt(g, "depth", 120.0); let e = n::opt(g, "ledge", 25.0); let q = n::opt(g, "rebate", 30.0); let a = L / 2.0 - f; let b = W / 2.0 - f;
        if d > t - 40.0 { throw `a gutter ${d} deep leaves less than 40 of a floor ${t} thick`; } if q >= d || 2.0 * e >= w { throw "the rebate must be shallower than the gutter, and its two ledges narrower"; }
        if n::lo(L, W) < 2.0 * (f + w) + 300.0 { throw `a gutter ${w} wide, ${f} from the wall, leaves less than 300 of floor in a room ${n::lo(L, W)} wide`; }
        for p in br { if !["front", "back", "left", "right"].contains(p[0]) { throw `a bridge is on the front, back, left or right, not ${p[0]}`; } }
        // front and back run through to the corners; the sides end in them
        for r in runs(-a, a, "front", br) { cuts.push([r[0], -b, r[1], -b + w, q, bv]); cuts.push([r[0] + e, -b + e, r[1] - e, -b + w - e, d, 0.0]); }
        for r in runs(-a, a, "back", br) { cuts.push([r[0], b - w, r[1], b, q, bv]); cuts.push([r[0] + e, b - w + e, r[1] - e, b - e, d, 0.0]); }
        for r in runs(-b, b, "left", br) { cuts.push([-a, r[0], -a + w, r[1], q, bv]); cuts.push([-a + e, r[0] + e, -a + w - e, r[1] - e, d, 0.0]); }
        for r in runs(-b, b, "right", br) { cuts.push([a - w, r[0], a, r[1], q, bv]); cuts.push([a - w + e, r[0] + e, a - e, r[1] - e, d, 0.0]); }
    }
    let tool = |k| box("tool", c, k[0], k[1], k[2], k[3], -k[4], 1.0, k[5]); let h = j / 2.0;
    for i in 1..xs.len() { for l in 1..ys.len() {
        let x0 = xs[i - 1] + (if i > 1 { h } else { 0.0 }); let x1 = xs[i] - (if i + 1 < xs.len() { h } else { 0.0 }); let y0 = ys[l - 1] + (if l > 1 { h } else { 0.0 }); let y1 = ys[l] - (if l + 1 < ys.len() { h } else { 0.0 });
        let q = |e| [[x0 + e, y0 + e], [x1 - e, y0 + e], [x1 - e, y1 - e], [x0 + e, y1 - e]]; let p = if bv > 0.0 { loft("bay", c, [[q.call(0.0), -t], [q.call(0.0), -bv], [q.call(bv), 0.0]]) } else { loft("bay", c, [[q.call(0.0), -t], [q.call(0.0), 0.0]]) }; let own = [];
        for k in cuts { if k[0] < x1 && k[2] > x0 && k[1] < y1 && k[3] > y0 { own.push(tool.call(k)); } }
        m.add((if own.len() > 0 { cut(p, own) } else { p }).named(`bay_${i}_${l}`));
    } }
    let tar = mat("M_NIND_Bitumen", [0.012, 0.011, 0.010], 0.0, 0.6); let bars = [];
    for i in 1..xs.len() - 1 { bars.push(box("tar", tar, xs[i] - h - 1.0, ys[0], xs[i] + h + 1.0, ys[ys.len() - 1], -50.0, -bv, 0.0)); }
    for l in 1..ys.len() - 1 { bars.push(box("tar", tar, xs[0], ys[l] - h - 1.0, xs[xs.len() - 1], ys[l] + h + 1.0, -50.0, -bv, 0.0)); }
    if bars.len() > 0 { let all = if bars.len() > 1 { join(bars) } else { bars[0] }; m.add((if cuts.len() > 0 { let ts = []; for k in cuts { ts.push(tool.call(k)); } cut(all, ts) } else { all }).named("joints")); }
    m.report("bays", (xs.len() - 1) * (ys.len() - 1)); m.report("top", 0.0);
    m
}
