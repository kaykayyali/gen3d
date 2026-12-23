// PROTOTYPE (throwaway evidence, not a shipped generator). Typed connectors, the joint that finishes each kind, and an
// orthogonal pipe router. `import "_conn" as c;`
// Sizes: flanges EN 1092-1 PN16 (pipe OD per EN 10220), long-radius elbows and reducers ASME B16.9 / EN 10253,
// gate valves EN 558 series 14, cable glands EN 62444 metric. Values typed from memory of the tables: check before shipping.

fn lo(a, b) { if a < b { a } else { b } }
fn hi(a, b) { if a > b { a } else { b } }
fn key(x) { x.to_int().to_string() }

// DN -> pipe OD, flange OD D, bolt circle K, bolts n, bolt M, flange thickness C, gate valve face to face
fn flange(dn) {
    let t = #{
        "25": #{ od: 33.7, D: 115.0, K: 85.0, n: 4.0, M: 12.0, C: 18.0, ff: 120.0 },
        "40": #{ od: 48.3, D: 150.0, K: 110.0, n: 4.0, M: 16.0, C: 18.0, ff: 140.0 },
        "50": #{ od: 60.3, D: 165.0, K: 125.0, n: 4.0, M: 16.0, C: 18.0, ff: 150.0 },
        "80": #{ od: 88.9, D: 200.0, K: 160.0, n: 8.0, M: 16.0, C: 20.0, ff: 180.0 },
        "100": #{ od: 114.3, D: 220.0, K: 180.0, n: 8.0, M: 16.0, C: 20.0, ff: 190.0 },
        "150": #{ od: 168.3, D: 285.0, K: 240.0, n: 8.0, M: 20.0, C: 22.0, ff: 210.0 },
        "200": #{ od: 219.1, D: 340.0, K: 295.0, n: 12.0, M: 20.0, C: 24.0, ff: 230.0 }
    };
    let k = key(dn);
    if !t.contains(k) { throw `there is no flange DN${k}; the sizes are DN25, 40, 50, 80, 100, 150, 200`; }
    let f = t[k];
    f.dn = dn; f.hub = 2.4 * f.C; f.neck = f.od * 1.16; f.g = 2.0;         // weld-neck hub; 2 mm gasket
    f.af = if f.M == 12.0 { 18.0 } else if f.M == 16.0 { 24.0 } else { 30.0 };   // hex across flats, ISO 4032
    f.R = 1.5 * (if dn == 25.0 { 25.4 } else { dn * 1.016 });               // long-radius elbow, centre to face 1.5 x NPS
    f
}
fn dns() { [25.0, 40.0, 50.0, 80.0, 100.0, 150.0, 200.0] }
// Mx1.5 -> cable range it seals on, hex across flats. Ranges differ by maker (no standard fixes them): these follow
// the HellermannTyton / RS listings for M20 to M32; a shipped table takes one catalogue whole.
fn gland_for(cable) {
    let t = [[12.0, 3.0, 6.5, 15.0], [16.0, 5.0, 10.0, 20.0], [20.0, 6.0, 12.0, 24.0], [25.0, 12.0, 18.0, 30.0], [32.0, 18.0, 25.0, 40.0], [40.0, 22.0, 32.0, 50.0], [50.0, 30.0, 38.0, 60.0], [63.0, 34.0, 44.0, 70.0]];
    for g in t { if cable >= g[1] && cable <= g[2] { return #{ M: g[0], lo: g[1], hi: g[2], af: g[3], len: 1.25 * g[3] }; } }
    throw `no metric gland seals on a ${cable} mm cable: the range is 3 to 44 mm (M12 to M63)`;
}

// ---- what fits what --------------------------------------------------------------------------------------------
// a, b: #{name, kind, size, gender}. Returns #{joint, reducer: [big, small] or ()} or refuses, naming what would fit.
fn takes(p) {
    switch p.kind {
        "flange" => `a flange DN${key(p.size)} (any DN one or two steps away goes through a reducer)`,
        "gland" => `a cable of ${p.lo} to ${p.hi} mm`,
        "barb" => `a hose of ${key(p.size)} mm bore`,
        "shaft" => `a ${key(p.size)} mm bore (coupling, pulley, gear)`,
        _ => `a ${p.kind} of size ${key(p.size)}`
    }
}
fn mate(a, b) {
    if a.kind != b.kind { throw `${a.name} is a ${a.kind} and ${b.name} is a ${b.kind}: nothing joins them. ${a.name} takes ${takes(a)}; ${b.name} takes ${takes(b)}`; }
    if a.gender != "sym" && a.gender == b.gender { throw `${a.name} and ${b.name} are both ${a.gender}: put a ${if a.gender == "male" { "socket (female-female coupling)" } else { "nipple (male-male)" }} of size ${key(a.size)} between them`; }
    if a.size == b.size { return #{ joint: a.kind, reducer: () }; }
    if a.kind != "flange" { throw `${a.name} is size ${key(a.size)} and ${b.name} is ${key(b.size)}: only pipe flanges are reduced by themselves; ${b.name} takes ${takes(b)}`; }
    let d = dns(); let i = d.index_of(a.size); let j = d.index_of(b.size);
    if (i - j).abs() > 2 { throw `DN${key(a.size)} to DN${key(b.size)} is more than two pipe sizes: no single reducer is made; step it through DN${key(d[(i + j) / 2])}`; }
    #{ joint: "flange", reducer: [hi(a.size, b.size), lo(a.size, b.size)] }
}

// ---- placing ---------------------------------------------------------------------------------------------------
fn perp(d) {
    let a = if vdot(d, [0.0, 0.0, 1.0]).abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let u = vunit(vcross(a, d));
    [u, vcross(d, u)]
}
fn at(o, d, t) { vadd(o, vmul(d, t)) }
// a part built about the origin along +z, laid along d at o
fn aim(p, o, d) {
    let z = [0.0, 0.0, 1.0]; let c = vdot(z, d);
    let q = if c > 0.9999 { p } else if c < -0.9999 { p.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 180.0) } else { p.turned([0.0, 0.0, 0.0], vunit(vcross(z, d)), c.acos() * 180.0 / PI()) };
    q.moved(o)
}
fn hexo(af) { let r = af / 2.0 / (PI() / 6.0).cos(); let o = []; for k in 0..6 { let a = PI() / 3.0 * k.to_float(); o.push([r * a.cos(), r * a.sin()]); } o }
fn hexnut(n, m, o, d, af, z0, z1) { aim(loft(n, m, [[hexo(af), z0], [hexo(af), z1]]), o, d) }

// ---- the joints ------------------------------------------------------------------------------------------------
// One flange with its weld-neck hub, face at o, hub running along d. blind: a flat cover instead of a hub.
fn flange_half(n, m, o, d, f, blind) {
    let g2 = f.g / 2.0; let rr = (f.K - f.M - 6.0) / 2.0;
    let prof = if blind { [[0.0, g2], [rr, g2], [rr, g2 + 2.0], [f.D / 2.0, g2 + 2.0], [f.D / 2.0, g2 + f.C - 1.5], [f.D / 2.0 - 1.5, g2 + f.C], [0.0, g2 + f.C]] }
        else { [[0.0, g2], [rr, g2], [rr, g2 + 2.0], [f.D / 2.0, g2 + 2.0], [f.D / 2.0, g2 + f.C - 1.5], [f.D / 2.0 - 1.5, g2 + f.C], [f.neck / 2.0 + 3.0, g2 + f.C], [f.neck / 2.0, g2 + f.C + 3.0], [f.od / 2.0, g2 + f.C + f.hub], [0.0, g2 + f.C + f.hub]] };
    lathe(n, m, o, d, prof)
}
// A bolted, gasketed flange pair about the mating plane o; d points to the second side. cover: the second side is a blind flange.
// What it takes from the pipe on each side: flange_len(f).
fn flange_len(f) { f.g / 2.0 + f.C + f.hub }
fn flange_joint(tag, o, d, f, steel, bolt, rubber, cover) {
    let ps = flange_mate(tag, o, d, f, steel, bolt, rubber, cover);
    ps.push(flange_own(`${tag}_fl_a`, steel, o, d, f));
    ps
}
// The half that belongs to the thing with the port: it draws it itself, in its own paint. o: the mating plane, d: the way out.
fn flange_own(n, paint, o, d, f) { flange_half(n, paint, o, vmul(d, -1.0), f, false) }
// What a connection adds to a port whose owner has drawn its own half: the other flange, the gasket and the bolts through both.
fn flange_mate(tag, o, d, f, steel, bolt, rubber, cover) {
    let ps = [flange_half(`${tag}_fl_b`, steel, o, d, f, cover)];
    ps.push(lathe(`${tag}_gasket`, rubber, o, d, [[0.0, -f.g / 2.0 - 0.3], [(f.K - f.M) / 2.0, -f.g / 2.0 - 0.3], [(f.K - f.M) / 2.0, f.g / 2.0 + 0.3], [0.0, f.g / 2.0 + 0.3]]));
    let uv = perp(d); let n = f.n.to_int(); let back = f.g / 2.0 + f.C;
    let hh = 0.64 * f.M; let nh = 0.84 * f.M;
    for k in 0..n {
        let a = 2.0 * PI() * (k.to_float() + 0.5) / f.n;                   // bolt holes straddle the centre lines
        let c = vadd(o, vadd(vmul(uv[0], f.K / 2.0 * a.cos()), vmul(uv[1], f.K / 2.0 * a.sin())));
        ps.push(hexnut(`${tag}_head${k}`, bolt, c, d, f.af, -back - hh, -back + 0.5));
        ps.push(hexnut(`${tag}_nut${k}`, bolt, c, d, f.af, back - 0.5, back + nh));
        ps.push(rod(`${tag}_thread${k}`, bolt, at(c, d, back + nh - 1.0), at(c, d, back + nh + 0.35 * f.M), 0.46 * f.M));
    }
    ps
}
// A butt weld round a pipe of radius r at o.
fn weld(n, m, o, d, r) {
    let w = 0.035 * r + 2.5; let h = 0.02 * r + 1.2;
    lathe(n, m, o, d, [[r - 1.0, -w], [r + 0.75 * h, -0.55 * w], [r + h, 0.0], [r + 0.75 * h, 0.55 * w], [r - 1.0, w]])
}
// Concentric reducer from the big size at o to the small one along d; length per ASME B16.9.
fn reducer_len(big) { if big <= 40.0 { 64.0 } else if big == 50.0 { 76.0 } else if big == 80.0 { 89.0 } else if big == 100.0 { 102.0 } else if big == 150.0 { 140.0 } else { 152.0 } }
fn reducer(tag, m, o, d, big, small) {
    let r1 = flange(big).od / 2.0; let r2 = flange(small).od / 2.0; let l = reducer_len(big);
    [lathe(`${tag}_reducer`, m, o, d, [[0.0, -1.0], [r1, -1.0], [r1, 0.12 * l], [0.5 * (r1 + r2) + 0.35 * (r1 - r2), 0.36 * l], [0.5 * (r1 + r2) - 0.35 * (r1 - r2), 0.64 * l], [r2, 0.88 * l], [r2, l + 1.0], [0.0, l + 1.0]]),
     weld(`${tag}_weld_big`, m, o, d, r1), weld(`${tag}_weld_small`, m, at(o, d, l), d, r2)]
}
// A metric cable gland standing on a wall at o, mouth along d: hex body, thread, dome nut, seal. len: gland_for(cable).len
fn gland(tag, o, d, g, cable, brass, rubber) {
    let af = g.af; let z1 = 0.3 * af; let z2 = 0.42 * af; let z3 = 0.9 * af;
    [hexnut(`${tag}_body`, brass, o, d, af, -0.5, z1),
     lathe(`${tag}_thread`, brass, o, d, [[0.0, z1 - 0.5], [0.4 * af, z1 - 0.5], [0.4 * af, z2 + 0.5], [0.0, z2 + 0.5]]),
     hexnut(`${tag}_nut`, brass, o, d, 0.94 * af, z2, z3),
     lathe(`${tag}_dome`, brass, o, d, [[0.0, z3 - 0.5], [0.47 * af, z3 - 0.5], [0.44 * af, z3 + 0.08 * af], [cable / 2.0 + 0.12 * af, z3 + 0.26 * af], [cable / 2.0 + 0.1 * af, z3 + 0.3 * af], [0.0, z3 + 0.3 * af]]),
     lathe(`${tag}_seal`, rubber, o, d, [[0.0, z3 + 0.3 * af - 0.5], [cable / 2.0 + 1.5, z3 + 0.3 * af - 0.5], [cable / 2.0 + 1.0, 1.25 * af], [0.0, 1.25 * af]])]
}

// ---- pipe along a route ----------------------------------------------------------------------------------------
fn clean(pts) {
    let o = [pts[0]];
    for i in 1..pts.len() { if vlen(vsub(pts[i], o[o.len() - 1])) > 0.01 { o.push(pts[i]); } }
    let q = [o[0]];
    for i in 1..o.len() - 1 { if vlen(vcross(vsub(o[i], q[q.len() - 1]), vsub(o[i + 1], o[i]))) > 0.01 { q.push(o[i]); } }
    q.push(o[o.len() - 1]);
    q
}
// The corners of an orthogonal route become long-radius elbows. Returns #{path, welds: [[at, dir]], bends}.
fn elbows(pts, R) {
    let path = [pts[0]]; let welds = [];
    for i in 1..pts.len() - 1 {
        let din = vunit(vsub(pts[i], pts[i - 1])); let dout = vunit(vsub(pts[i + 1], pts[i]));
        let s = at(pts[i], din, -R); let c = at(s, dout, R);
        welds.push([s, din]); welds.push([at(pts[i], dout, R), dout]);
        for k in 0..7 { let t = PI() / 2.0 * k.to_float() / 6.0; path.push(vadd(c, vadd(vmul(dout, -R * t.cos()), vmul(din, R * t.sin())))); }
    }
    path.push(pts[pts.len() - 1]);
    #{ path: clean_near(path), welds: welds, bends: pts.len() - 2 }
}
fn clean_near(p) { let o = [p[0]]; for i in 1..p.len() { if vlen(vsub(p[i], o[o.len() - 1])) > 0.5 { o.push(p[i]); } } o }

// ---- the router ------------------------------------------------------------------------------------------------
// Does the straight piece a-b, r thick, pass through any box [lo, hi, name]? Returns the name or "".
fn blocked(a, b, boxes, r) {
    for x in boxes {
        let hit = true;
        for k in 0..3 { if hi(a[k], b[k]) + r < x[0][k] || lo(a[k], b[k]) - r > x[1][k] { hit = false; } }
        if hit { return x[2]; }
    }
    ""
}
// An orthogonal way from port a to port b (each #{pos, dir}), clear of the boxes, with room for an elbow at every corner.
// stub_a / stub_b: the straight length each end needs before it may turn. levels: heights a run may travel at.
fn route(a, b, stub_a, stub_b, boxes, r, R, clear, levels) {
    let p1 = at(a.pos, a.dir, stub_a); let p2 = at(b.pos, b.dir, stub_b);
    let cands = [];
    for perm in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let cur = p1; let pts = [a.pos, p1];
        for ax in perm { cur[ax] = p2[ax]; pts.push(cur); }
        pts.push(b.pos); cands.push(pts);
    }
    for z in levels {
        cands.push([a.pos, p1, [p1[0], p1[1], z], [p2[0], p1[1], z], [p2[0], p2[1], z], p2, b.pos]);
        cands.push([a.pos, p1, [p1[0], p1[1], z], [p1[0], p2[1], z], [p2[0], p2[1], z], p2, b.pos]);
    }
    let best = (); let cost = 1e18; let why = "";
    for c0 in cands {
        let c = clean(c0); let ok = true; let l = 0.0;
        for i in 0..c.len() - 1 {
            let d = vlen(vsub(c[i + 1], c[i])); l += d;
            let need = if i == 0 { stub_a - 1.0 } else if i == c.len() - 2 { stub_b - 1.0 } else { 2.0 * R + 10.0 };
            if d < need { ok = false; if why == "" { why = "a leg would be too short for its two elbows"; } }
            // the first and last legs start on their own item: only their far part is checked
            let s = if i == 0 { at(c[0], vunit(vsub(c[1], c[0])), lo(d, stub_a) - 1.0) } else { c[i] };
            let e = if i == c.len() - 2 { at(c[i + 1], vunit(vsub(c[i], c[i + 1])), lo(d, stub_b) - 1.0) } else { c[i + 1] };
            let who = blocked(s, e, boxes, r + clear);
            if who != "" { ok = false; why = `${who} is in the way`; }
            if lo(c[i][2], c[i + 1][2]) - r < 0.0 { ok = false; }
        }
        // a turn straight back on itself is not a route
        for i in 1..c.len() - 1 { if vdot(vsub(c[i], c[i - 1]), vsub(c[i + 1], c[i])) < -0.01 { ok = false; } }
        let k = l + 400.0 * (c.len() - 2).to_float();
        if ok && k < cost { best = c; cost = k; }
    }
    if best == () { throw `no orthogonal way between the two ports with ${R} mm elbows: ${why}; move one of them, or give a level above everything`; }
    best
}
// Posts under the level stretches of a route: base plate, post, saddle and U-bolt. span: the most between two posts.
fn supports(tag, pts, r, span, boxes, steel, bolt) {
    let ps = []; let n = 0;
    for i in 0..pts.len() - 1 {
        let a = pts[i]; let b = pts[i + 1]; let l = vlen(vsub(b, a));
        if (a[2] - b[2]).abs() > 0.01 || l < 700.0 || a[2] - r < 60.0 { continue; }
        let d = vunit(vsub(b, a)); let w = vcross(d, [0.0, 0.0, 1.0]);
        let k = hi(1.0, ((l - 500.0) / span).ceiling());
        for j in 0..(k.to_int() + 1) {
            let c = at(a, d, 250.0 + (l - 500.0) * j.to_float() / k);
            if blocked([c[0], c[1], 0.0], c, boxes, 80.0) != "" { continue; }
            let top = c[2] - r; let pr = hi(15.0, 0.33 * r);
            ps.push(slab(`${tag}_base${n}`, steel, 5.0 * pr, 5.0 * pr, 8.0, 6.0, 1.0).moved([c[0], c[1], 0.0]));
            ps.push(rod(`${tag}_post${n}`, steel, [c[0], c[1], 7.0], [c[0], c[1], top - 9.0], pr));
            ps.push(aim(slab(`${tag}_saddle${n}`, steel, 2.6 * r + 30.0, 40.0, 10.0, 3.0, 1.0), [c[0], c[1], top - 10.0], [0.0, 0.0, 1.0]).turned([c[0], c[1], 0.0], [0.0, 0.0, 1.0], if w[0].abs() > 0.5 { 0.0 } else { 90.0 }));
            let u = []; let ub = r + 4.0;
            u.push(vadd(c, vadd(vmul(w, -ub), [0.0, 0.0, -r - 16.0])));
            for q in 0..9 { let t = PI() * q.to_float() / 8.0; u.push(vadd(c, vadd(vmul(w, -ub * t.cos()), [0.0, 0.0, ub * t.sin()]))); }
            u.push(vadd(c, vadd(vmul(w, ub), [0.0, 0.0, -r - 16.0])));
            ps.push(tube(`${tag}_ubolt${n}`, bolt, u, 5.0));
            n += 1;
        }
    }
    ps
}
// The biggest pipe size whose pipe is no thicker than radius r (DN25 at least).
fn dn_within(r) { let b = 25.0; for d in dns() { if flange(d).od / 2.0 <= r { b = d; } } b }
