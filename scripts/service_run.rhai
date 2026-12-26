// One service run drawn along a centre line that somebody else has fixed (a plan, a surveyor, another generator): a pipe with long elbows, welds, end flanges, gate valves, flow tags; a round sheet duct with gored elbows, seam bands, a cone at its start, collars; a ladder cable tray with rungs and cables; or a conduit with saddles. Rod hangers to the ceiling and sleeves through walls where they are asked. The line is kept exactly; only the corners are rounded. Units mm, the frame of whoever calls.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a pipe, duct, cable tray or conduit along a given centre line, with its fittings",
       units: "mm",
       fields: #{ corners: "round | sharp (round); sharp for a line whose corners are not right angles: no elbows", kind: "pipe | duct | tray | conduit (needed)", points: "[[x, y, z] ...] the centre line, right-angled corners (needed)", size: "outer diameter; tray: [width, height] (needed)", paint: "(pipe oxblood, duct galv, tray and conduit steel)", bend: "radius of the corners (pipe 1.5 x, duct 1 x, conduit 4 x the diameter)", start: "plain | flange | union | cap | collar | cone (plain); cone: a duct that starts smaller; union: a nut where a flange has no room", end: "plain | flange | union | cap | collar (plain)", cone: "[diameter it starts with, length] for start cone", ceiling: "z the hangers reach up to", hangers: "list of [x, y, z] on level stretches: a rod hanger there (tray: a trapeze)", sleeves: "list of [[x, y, z] on the face of the wall, [dx, dy, dz] through it, thickness]", valves: "pipe: list of [[x, y, z] its middle, [d] along the pipe, [w] the way the wheel looks, optional z a chain hangs to: a chain wheel]", tags: "pipe: list of [[x, y, z], [d] the way of the flow, [n] the side it is read from]", saddles: "conduit: list of [[x, y, z], [n] out of the wall, [d] along it, distance to the wall]", cables: "tray: how many cables lie in it, of different thickness, sagging between the rungs and tied at the ends (7)", trim: "paint of valve wheels and tag plates (brass)", tees: "pipe: list of [[x, y, z] on the pipe, [d] the way the branch leaves, diameter of the branch]: a welded branch boss with a collar", brackets: "pipe: list of [[x, y, z] on the pipe, [n] level, towards the wall, distance to the wall, optional 0 for no strut]: an arm out of the wall with a strut and a U-bolt", lagged: "pipe: true for a pipe wrapped in canvas lagging: wire bands round it about every 60 cm, size is the lagging's outside (false)" },
       example: #{ kind: "pipe", size: 110, points: [[0, 0, 0], [0, 0, 900], [1500, 0, 900]], start: "flange", ceiling: 1300, hangers: [[900, 0, 900]], valves: [[[0, 0, 400], [0, 0, 1], [0, -1, 0]]], tags: [[[1000, 0, 900], [1, 0, 0], [0, -1, 0]]] } }
}
// fewer steps in a bend: a point of the path stays only where the line has turned by lim (radians) since the last one kept
fn thin(p, lim) {
    let n_ = p.len(); if n_ < 4 { return p; } let q = [p[0]]; let last = p[0];
    for i in 1..(n_ - 1) { let a = vunit(vsub(p[i], last)); let b = vunit(vsub(p[i + 1], p[i])); let c_ = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        if c_ < lim.cos() { q.push(p[i]); last = p[i]; } }
    q.push(p[n_ - 1]); q
}
fn make(s) {
    n::fields(s, ["corners", "kind", "points", "size", "paint", "bend", "start", "end", "cone", "ceiling", "hangers", "sleeves", "valves", "tags", "saddles", "cables", "trim", "lagged", "brackets", "tees"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let kind = s.kind; let pts = []; for p in s.points { pts.push([num(p[0]), num(p[1]), num(p[2])]); }
    if pts.len() < 2 { throw "points needs a start and an end"; }
    let tray = kind == "tray"; let r = if tray { 0.0 } else { num(s.size) / 2.0 };
    let m0 = n::paint(n::opt(s, "paint", if kind == "pipe" { "oxblood" } else if kind == "duct" { "galv" } else { "steel" })); let st = n::steel(); let bs = n::bright(); let tr = n::paint(n::opt(s, "trim", "brass"));
    let top = n::opt(s, "ceiling", 0.0); let nlast = pts.len() - 1;
    let d0 = vunit(vsub(pts[1], pts[0])); let d1 = vunit(vsub(pts[nlast], pts[nlast - 1])); let sta = n::opt(s, "start", "plain"); let en = n::opt(s, "end", "plain");
    if kind == "pipe" || kind == "conduit" {
        let R = n::opt(s, "bend", if kind == "pipe" { 3.0 * r } else { 8.0 * r }); let sides = if r < 12.0 { 6 } else if r < 30.0 { 10 } else if r < 60.0 { 12 } else { 16 };
        let e = if n::opt(s, "corners", "round") == "sharp" { #{ path: c::clean(pts), welds: [], bends: 0 } } else { c::elbows(pts, R) };
        m.add(tube("line", m0, thin(e.path, 0.3), r, sides));
        if kind == "pipe" {
            let k = 0; for wd in e.welds { k += 1; m.add(c::weld(`weld${k}`, m0, wd[0], wd[1], r)); }
            if n::opt(s, "lagged", false) { let k = 0; for i in 0..nlast { let dd = vunit(vsub(pts[i + 1], pts[i])); let a = if i == 0 { pts[i] } else { n::at(pts[i], dd, R) }; let b = if i == nlast - 1 { pts[i + 1] } else { n::at(pts[i + 1], dd, -R) };
                let l = n::dist(a, b); if vlen(vsub(vunit(vsub(b, a)), dd)) > 0.1 { continue; } let kk = n::hi(1.0, (l / 600.0).round()).to_int();
                for j in 0..(kk + 1) { k += 1; m.add(n::band(`lag_band${k}`, st, n::at(a, dd, n::hi(4.0, n::lo(l - 24.0, l * j.to_float() / kk.to_float() - 10.0))), dd, r - 2.0, r + 8.0, 0.0, 20.0, sides)); } } }
            let tk = 0; for q in n::opt(s, "tees", []) { tk += 1; let p = q[0].map(|x| num(x)); let w = vunit(q[1].map(|x| num(x))); let rb = num(q[2]) / 2.0;
                m.add(lathe(`tee${tk}`, m0, p, w, [[0.0, 0.0], [rb + 5.0, 0.0], [rb + 5.0, r + 0.35 * rb + 4.0], [rb + 9.0, r + 0.35 * rb + 4.0], [rb + 9.0, r + 0.35 * rb + 12.0], [0.0, r + 0.35 * rb + 12.0]], 10)); }
            let bk = 0; for q in n::opt(s, "brackets", []) { bk += 1; let p = q[0].map(|x| num(x)); let w = vunit(q[1].map(|x| num(x))); let re = num(q[2]); let za = p[2] - r - 16.0; let a = [p[0], p[1], za];
                m.add(n::sq(`bracket${bk}_arm`, st, n::at(a, w, -r - 30.0), n::at(a, w, re), 30.0));
                if q.len() < 4 || num(q[3]) > 0.5 { m.add(n::sq(`bracket${bk}_strut`, st, vadd(n::at(a, w, re - 12.0), [0.0, 0.0, -0.8 * re]), n::at(a, w, 0.1 * re), 22.0)); }
                m.add(n::sq(`bracket${bk}_plate`, st, vadd(n::at(a, w, re - 5.0), [0.0, 0.0, -0.8 * re - 40.0]), vadd(n::at(a, w, re - 5.0), [0.0, 0.0, 40.0]), 44.0));
                let dd = vcross(w, [0.0, 0.0, 1.0]); m.add(n::band(`bracket${bk}_ubolt`, bs, n::at(p, dd, -7.0), dd, r - 1.0, r + 6.0, 0.0, 14.0, sides)); }
            let fk = if r < 40.0 { 4 } else { 8 };
            if sta == "flange" { m.add(n::flange("start_flange", m0, pts[0], vmul(d0, -1.0), r, fk)); } else if sta == "cap" { m.add(c::end_cap("start", m0, pts[0], vmul(d0, -1.0), r)); }
            if en == "flange" { m.add(n::flange("end_flange", m0, pts[nlast], d1, r, fk)); } else if en == "cap" { m.add(c::end_cap("end", m0, pts[nlast], d1, r)); }
            // a union: a hexagon nut on a collar, where a pipe screws into a vessel and a flange would not clear what is beside it
            if sta == "union" { m.add(lathe("start_union", bs, pts[0], d0, [[0.0, 0.0], [1.45 * r, 0.0], [1.45 * r, 0.5 * r + 6.0], [1.18 * r, 0.5 * r + 6.0], [1.18 * r, r + 14.0], [0.0, r + 14.0]], 6)); }
            if en == "union" { m.add(lathe("end_union", bs, pts[nlast], vmul(d1, -1.0), [[0.0, 0.0], [1.45 * r, 0.0], [1.45 * r, 0.5 * r + 6.0], [1.18 * r, 0.5 * r + 6.0], [1.18 * r, r + 14.0], [0.0, r + 14.0]], 6)); }
            k = 0; for v in n::opt(s, "valves", []) { k += 1; m.add(n::valve_x(`valve${k}`, v[0].map(|x| num(x)), v[1].map(|x| num(x)), v[2].map(|x| num(x)), r, m0, tr, if v.len() > 3 { num(v[3]) } else { () })); }
            k = 0; for t in n::opt(s, "tags", []) { k += 1; m.add(c::flow_tag(`tag${k}`, t[0].map(|x| num(x)), t[1].map(|x| num(x)), t[2].map(|x| num(x)), r, tr, tr, st)); }
        } else {
            let k = 0; for q in n::opt(s, "saddles", []) { k += 1; m.add(c::wall_clip(`saddle${k}`, q[0].map(|x| num(x)), q[1].map(|x| num(x)), q[2].map(|x| num(x)), r, num(q[3]), st)); }
        }
    } else if kind == "duct" {
        let R = n::opt(s, "bend", 2.0 * r); let path = []; let seams = []; let first = pts[0];
        if sta == "cone" { let cn = s.cone; let l = num(cn[1]); let r0 = num(cn[0]) / 2.0;
            m.add(lathe("cone", m0, pts[0], d0, [[0.0, 0.0], [r0, 0.0], [r0, 0.15 * l], [r, 0.85 * l], [r, l + 1.0], [0.0, l + 1.0]], 16));
            seams.push([pts[0], d0, r0]); first = n::at(pts[0], d0, l); seams.push([first, d0, r]); }
        path.push(first);
        for i in 1..nlast { let din = vunit(vsub(pts[i], pts[i - 1])); let dout = vunit(vsub(pts[i + 1], pts[i])); let a = n::at(pts[i], din, -R); let cc = n::at(a, dout, R);
            seams.push([a, din, r]); seams.push([n::at(pts[i], dout, R), dout, r]);
            for k in 0..4 { let t = PI() / 2.0 * k.to_float() / 3.0; path.push(vadd(cc, vadd(vmul(dout, -R * t.cos()), vmul(din, R * t.sin())))); } }
        path.push(pts[nlast]);
        m.add(tube("line", m0, c::clean_near(path), r, 16));
        // a seam band at each end of an elbow and about every metre of a straight stretch
        let prev = first;
        for i in 1..(nlast + 1) { let din = vunit(vsub(pts[i], pts[i - 1])); let a = if i == 1 { first } else { n::at(pts[i - 1], din, R) }; let b = if i == nlast { pts[i] } else { n::at(pts[i], din, -R) };
            let l = n::dist(a, b); let k = (l / 1100.0).to_int(); for j in 0..k { seams.push([n::at(a, din, l * (j.to_float() + 1.0) / (k.to_float() + 1.0)), din, r]); } }
        let k = 0; for q in seams { k += 1; m.add(n::band(`seam${k}`, m0, n::at(q[0], q[1], -14.0), q[1], q[2] - 2.0, q[2] + 5.0, 0.0, 28.0, 16)); }
        if sta == "collar" { m.add(n::band("start_collar", m0, pts[0], d0, r - 2.0, r + 45.0, 0.0, 8.0, 20)); m.add(n::ring("start_collar_bolt", bs, n::at(pts[0], d0, 8.0), d0, r + 26.0, 8, 17.0, 8.0)); }
        if en == "collar" { m.add(n::band("end_collar", m0, n::at(pts[nlast], d1, -8.0), d1, r - 2.0, r + 45.0, 0.0, 8.0, 20)); m.add(n::ring("end_collar_bolt", bs, n::at(pts[nlast], d1, -8.0), vmul(d1, -1.0), r + 26.0, 8, 17.0, 8.0)); }
    } else if tray {
        let w = num(s.size[0]); let h = num(s.size[1]); let Zu = [0.0, 0.0, 1.0]; let us = []; let ds = [];
        for i in 0..nlast { let d = vunit(vsub(pts[i + 1], pts[i])); ds.push(d); us.push(if d[2].abs() > 0.9 { () } else { vcross(Zu, d) }); }
        for i in 0..nlast { if us[i] == () { let j = i; let got = (); for q in 0..nlast { if i + q < nlast && us[i + q] != () { got = us[i + q]; break; } if i >= q && us[i - q] != () { got = us[i - q]; break; } } us[i] = if got == () { [1.0, 0.0, 0.0] } else { got }; } }
        // a line beside the centre line, o to the side: the corners are where the two offset lines meet
        let side = |o| { let q = []; for i in 0..(nlast + 1) { let a = if i == 0 { us[0] } else { us[i - 1] }; let b = if i == nlast { us[nlast - 1] } else { us[i] };
            q.push(if vlen(vsub(a, b)) < 0.01 { n::at(pts[i], a, o) } else { n::at(n::at(pts[i], a, o), b, o) }); } q };
        for sg in [-1.0, 1.0] { let q = side.call(sg * w / 2.0); for i in 0..nlast { let nn = vcross(ds[i], us[i]); let l = n::dist(q[i], q[i + 1]);
            m.add(c::bar(`rail${sg}_${i}`, m0, vmul(vadd(q[i], q[i + 1]), 0.5), ds[i], us[i], l + 4.0, h, 4.0)); } }
        for i in 0..nlast { let l = n::dist(pts[i], pts[i + 1]); let k = n::hi(1.0, (l / 300.0).round()).to_int(); let nn = vcross(ds[i], us[i]);
            for j in 0..k { let c0 = n::at(n::at(pts[i], ds[i], l * (j.to_float() + 0.5) / k.to_float()), nn, -h / 2.0 + 6.0); m.add(n::sq(`rung${i}_${j}`, m0, n::at(c0, us[i], -w / 2.0), n::at(c0, us[i], w / 2.0), 12.0)); } }
        // cables of different thickness lie on the rungs, sag between them, and are gathered and tied where the tray ends
        let nc = n::opt(s, "cables", 7.0).to_int(); let rad = [0.075, 0.045, 0.06, 0.035, 0.085, 0.05, 0.04, 0.07, 0.055]; let tot = 0.0; for q in 0..nc { tot += 2.0 * rad[q % 9] * w; }
        let f = n::lo(1.0, 0.8 * w / tot); let gap = (0.88 * w - f * tot) / (nc + 1).to_float(); let x = -0.44 * w; let ns_ = [];
        for i in 0..nlast { ns_.push(vcross(ds[i], us[i])); }
        let off = |o, e| { let q = []; for i in 0..(nlast + 1) { let a = if i == 0 { 0 } else { i - 1 }; let b = if i == nlast { nlast - 1 } else { i }; let p = pts[i];
            p = if vlen(vsub(us[a], us[b])) < 0.01 { n::at(p, us[a], o) } else { n::at(n::at(p, us[a], o), us[b], o) };
            p = if vlen(vsub(ns_[a], ns_[b])) < 0.01 { n::at(p, ns_[a], e) } else { n::at(n::at(p, ns_[a], e), ns_[b], e) }; q.push(p); } q };
        let mid = off.call(0.0, -h / 2.0 + 12.0 + 0.06 * w);
        for q in 0..nc { let rc = f * rad[q % 9] * w; x += gap + rc; let raw = c::elbows(off.call(x, -h / 2.0 + 12.0 + rc), 40.0).path; x += rc; let path = []; let np = raw.len(); let sag = 5.0 + 110.0 * (0.09 - rad[q % 9]);
            for i in 0..np { let a = raw[i];
                if i == 0 { a = vadd(mid[0], vmul(vsub(a, mid[0]), 0.4)); } if i == np - 1 { a = vadd(mid[nlast], vmul(vsub(a, mid[nlast]), 0.4)); }
                path.push(a); if i == np - 1 { break; } let b = raw[i + 1]; let l = n::dist(raw[i], b); let dz = (b[2] - raw[i][2]).abs();
                if l > 260.0 { let d = vunit(vsub(b, raw[i]));
                    if dz < 1.0 { let kk = n::hi(1.0, (l / 300.0).round()).to_int(); for j in 1..(2 * kk) { let pp = n::at(raw[i], d, l * j.to_float() / (2 * kk).to_float()); if j % 2 == 1 { pp = [pp[0], pp[1], pp[2] - sag]; } path.push(pp); } }
                    else { path.push(n::at(raw[i], d, 180.0)); path.push(n::at(raw[i], d, l - 180.0)); } } }
            m.add(tube(`cable${q}`, n::rubber(), c::clean_near(path), rc, 4)); }
        for e in [[0, 0, 1.0], [nlast, nlast - 1, -1.0]] { let o = n::at(mid[e[0]], ds[e[1]], e[2] * 60.0); m.add(c::bar(`tie${e[2]}`, n::cloth(), o, ds[e[1]], us[e[1]], 22.0, 0.2 * w, 0.46 * w)); }
        for i in 0..nlast { let l = n::dist(pts[i], pts[i + 1]); let kk = (l / 1500.0).to_int(); for j in 0..kk { let o = n::at(n::at(pts[i], ds[i], l * (j.to_float() + 0.5) / kk.to_float()), ns_[i], -h / 2.0 + 12.0 + 0.17 * w + 2.0);
            m.add(c::bar(`strap${i}_${j}`, n::cloth(), o, ds[i], us[i], 18.0, 3.0, 0.9 * w)); } }
    } else { throw `kind is pipe, duct, tray or conduit; not ${kind}`; }
    let k = 0;
    for hp in n::opt(s, "hangers", []) { k += 1; let p = [num(hp[0]), num(hp[1]), num(hp[2])]; let d = [1.0, 0.0, 0.0];
        for i in 0..nlast { let a = pts[i]; let b = pts[i + 1]; if n::dist(a, p) + n::dist(p, b) < n::dist(a, b) + 1.0 { d = vunit(vsub(b, a)); } }
        if tray { let w = num(s.size[0]); let h = num(s.size[1]); let u = vcross([0.0, 0.0, 1.0], d);
            let tc = [p[0], p[1], p[2] - h / 2.0 - 12.0]; m.add(n::sq(`trapeze${k}`, st, n::at(tc, u, -w / 2.0 - 35.0), n::at(tc, u, w / 2.0 + 35.0), 24.0));
            for sg in [-1.0, 1.0] { let q = n::at(p, u, sg * (w / 2.0 + 22.0)); m.add(rod(`trapeze${k}_rod${sg}`, bs, [q[0], q[1], p[2] - h / 2.0 - 24.0], [q[0], q[1], top], 5.0, 6)); m.add(n::hex(`trapeze${k}_nut${sg}`, bs, [q[0], q[1], p[2] - h / 2.0 - 20.0], [0.0, 0.0, -1.0], 17.0, 8.0)); }
        } else { m.add(c::rod_hanger(`hanger${k}`, p, d, r, top, st, bs)); } }
    k = 0;
    for q in n::opt(s, "sleeves", []) { k += 1; let o = q[0].map(|x| num(x)); let d = q[1].map(|x| num(x)); let t = num(q[2]);
        if tray { let w = num(s.size[0]); let h = num(s.size[1]); let u = vcross([0.0, 0.0, 1.0], d);
            for sg in [-1.0, 1.0] { m.add(c::bar(`sleeve${k}_side${sg}`, st, n::at(n::at(o, u, sg * (w / 2.0 + 14.0)), d, -3.0), [0.0, 0.0, 1.0], d, h + 56.0, 12.0, 6.0)); m.add(c::bar(`sleeve${k}_rail${sg}`, st, n::at(vadd(o, [0.0, 0.0, sg * (h / 2.0 + 22.0)]), d, -3.0), u, d, w + 40.0, 12.0, 6.0)); }
        } else { m.add(n::sleeve(`sleeve${k}`, st, o, d, r)); } }
    m.port("start", pts[0], vmul(d0, -1.0), #{ kind: kind, size: if tray { num(s.size[0]) } else { 2.0 * r }, gender: "sym", radius: if tray { num(s.size[0]) / 2.0 } else { r } });
    m.port("end", pts[nlast], d1, #{ kind: kind, size: if tray { num(s.size[0]) } else { 2.0 * r }, gender: "sym", radius: if tray { num(s.size[0]) / 2.0 } else { r } });
    m
}
