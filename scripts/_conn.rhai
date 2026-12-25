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
// Sides of a round thing of radius r in a room: it is seen from metres away, and a room holds hundreds of them.
fn ns(r) { if r < 12.0 { 10 } else if r < 30.0 { 16 } else if r < 70.0 { 24 } else if r < 130.0 { 32 } else { 40 } }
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
// a six-sided rod: 20 triangles, where a loft of the hexagon made 168
fn hexnut(n, m, o, d, af, z0, z1) { rod(n, m, at(o, d, z0), at(o, d, z1), af / 2.0 / (PI() / 6.0).cos(), 6) }

// ---- the joints ------------------------------------------------------------------------------------------------
// One flange with its weld-neck hub, face at o, hub running along d. blind: a flat cover instead of a hub.
fn flange_half(n, m, o, d, f, blind) {
    let g2 = f.g / 2.0; let rr = (f.K - f.M - 6.0) / 2.0;
    let prof = if blind { [[0.0, g2], [rr, g2], [rr, g2 + 2.0], [f.D / 2.0, g2 + 2.0], [f.D / 2.0, g2 + f.C - 1.5], [f.D / 2.0 - 1.5, g2 + f.C], [0.0, g2 + f.C]] }
        else { [[0.0, g2], [rr, g2], [rr, g2 + 2.0], [f.D / 2.0, g2 + 2.0], [f.D / 2.0, g2 + f.C - 1.5], [f.D / 2.0 - 1.5, g2 + f.C], [f.neck / 2.0 + 3.0, g2 + f.C], [f.neck / 2.0, g2 + f.C + 3.0], [f.od / 2.0, g2 + f.C + f.hub], [0.0, g2 + f.C + f.hub]] };
    lathe(n, m, o, d, prof, ns(f.D / 2.0))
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
    ps.push(lathe(`${tag}_gasket`, rubber, o, d, [[0.0, -f.g / 2.0 - 0.3], [(f.K - f.M) / 2.0, -f.g / 2.0 - 0.3], [(f.K - f.M) / 2.0, f.g / 2.0 + 0.3], [0.0, f.g / 2.0 + 0.3]], ns(f.D / 2.0)));
    let uv = perp(d); let n = f.n.to_int(); let back = f.g / 2.0 + f.C;
    let hh = 0.64 * f.M; let nh = 0.84 * f.M;
    for k in 0..n {
        let a = 2.0 * PI() * (k.to_float() + 0.5) / f.n;                   // bolt holes straddle the centre lines
        let c = vadd(o, vadd(vmul(uv[0], f.K / 2.0 * a.cos()), vmul(uv[1], f.K / 2.0 * a.sin())));
        ps.push(hexnut(`${tag}_head${k}`, bolt, c, d, f.af, -back - hh, -back + 0.5));
        ps.push(hexnut(`${tag}_nut${k}`, bolt, c, d, f.af, back - 0.5, back + nh));
        if f.M >= 20.0 { ps.push(rod(`${tag}_thread${k}`, bolt, at(c, d, back + nh - 1.0), at(c, d, back + nh + 0.35 * f.M), 0.46 * f.M, 10)); }   // a small bolt's thread end is not seen in a room
    }
    ps
}
// A butt weld round a pipe of radius r at o.
fn weld(n, m, o, d, r) {
    let w = 0.035 * r + 2.5; let h = 0.02 * r + 1.2;
    lathe(n, m, o, d, [[r - 1.0, -w], [r + 0.75 * h, -0.55 * w], [r + h, 0.0], [r + 0.75 * h, 0.55 * w], [r - 1.0, w]], ns(r))
}
// Concentric reducer from the big size at o to the small one along d; length per ASME B16.9.
fn reducer_len(big) { if big <= 40.0 { 64.0 } else if big == 50.0 { 76.0 } else if big == 80.0 { 89.0 } else if big == 100.0 { 102.0 } else if big == 150.0 { 140.0 } else { 152.0 } }
fn reducer(tag, m, o, d, big, small) {
    let r1 = flange(big).od / 2.0; let r2 = flange(small).od / 2.0; let l = reducer_len(big);
    [lathe(`${tag}_reducer`, m, o, d, [[0.0, -1.0], [r1, -1.0], [r1, 0.12 * l], [0.5 * (r1 + r2) + 0.35 * (r1 - r2), 0.36 * l], [0.5 * (r1 + r2) - 0.35 * (r1 - r2), 0.64 * l], [r2, 0.88 * l], [r2, l + 1.0], [0.0, l + 1.0]], ns(r1)),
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

// ---- what a room's systems are made of (room_systems.rhai draws a plan made by connect.rs with these) --------------
// A part made about the origin, its z turned to n and its x to d (n and d square to each other), then moved to o.
fn laid(p, o, n, d) {
    let q = aim(p, [0.0, 0.0, 0.0], n);
    let z = [0.0, 0.0, 1.0]; let c = vdot(z, n);
    let x = if c > 0.9999 { [1.0, 0.0, 0.0] } else if c < -0.9999 { [1.0, 0.0, 0.0] } else { turn_point([1.0, 0.0, 0.0], [0.0, 0.0, 0.0], vunit(vcross(z, n)), c.acos() * 180.0 / PI()) };
    let cs = lo(1.0, hi(-1.0, vdot(x, d)));
    let a = cs.acos() * 180.0 / PI();
    if vdot(vcross(x, d), n) < 0.0 { a = -a; }
    q.turned([0.0, 0.0, 0.0], n, a).moved(o)
}
fn rect(x, y) { [[-x / 2.0, -y / 2.0], [x / 2.0, -y / 2.0], [x / 2.0, y / 2.0], [-x / 2.0, y / 2.0]] }
// A plain box: its middle c, x along d (sx long), z along n (sz), the third side sy.
fn bar(nm, m, c, d, n, sx, sy, sz) { laid(loft(nm, m, [[rect(sx, sy), -sz / 2.0], [rect(sx, sy), sz / 2.0]]), c, n, d) }
// A gate valve between two bolted joints. o: its middle, d: along the pipe, w: the way the stem and handwheel point.
// It takes valve_len(f) of the pipe.
fn valve_len(f) { f.ff + 2.0 * flange_len(f) }
fn gate_valve(tag, o, d, w, f, steel, bolt, rubber, red) {
    let ff = f.ff; let od = f.od; let a = at(o, d, -ff / 2.0); let wheel = 2.3 * f.dn;
    let ps = flange_joint(`${tag}_j1`, a, d, f, steel, bolt, rubber, false);
    ps.append(flange_joint(`${tag}_j2`, at(o, d, ff / 2.0), d, f, steel, bolt, rubber, false));
    ps.push(lathe(`${tag}_body`, steel, a, d, [[0.0, 0.2 * ff], [0.55 * od, 0.2 * ff], [0.8 * od, 0.36 * ff], [0.8 * od, 0.64 * ff], [0.55 * od, 0.8 * ff], [0.0, 0.8 * ff]], ns(0.8 * od)));
    ps.push(lathe(`${tag}_bonnet`, steel, o, w, [[0.0, 0.0], [0.5 * od, 0.0], [0.5 * od, 0.95 * od], [0.72 * od, 0.95 * od], [0.72 * od, 0.95 * od + 16.0], [0.34 * od, 0.95 * od + 16.0], [0.2 * od, 1.5 * od], [0.0, 1.5 * od]], ns(0.72 * od)));
    ps.push(rod(`${tag}_stem`, bolt, at(o, w, 1.45 * od), at(o, w, 2.3 * od + 14.0), 0.09 * od, 10));
    let wc = at(o, w, 2.3 * od); let uv = perp(w); let ring = [];
    for q in 0..20 { let t = 2.0 * PI() * q.to_float() / 20.0; ring.push(vadd(wc, vadd(vmul(uv[0], wheel / 2.0 * t.cos()), vmul(uv[1], wheel / 2.0 * t.sin())))); }
    ps.push(loop_tube(`${tag}_wheel`, red, ring, 9.0, 10));
    ps.push(lathe(`${tag}_wheel_hub`, red, at(wc, w, -12.0), w, [[0.0, 0.0], [0.2 * od, 0.0], [0.2 * od, 24.0], [0.0, 24.0]], 12));
    for q in 0..4 { let t = PI() / 2.0 * q.to_float() + PI() / 4.0; ps.push(rod(`${tag}_spoke${q}`, red, wc, vadd(wc, vadd(vmul(uv[0], (wheel / 2.0 - 2.0) * t.cos()), vmul(uv[1], (wheel / 2.0 - 2.0) * t.sin()))), 6.0, 6)); }
    ps.push(weld(`${tag}_weld_a`, steel, at(o, d, -ff / 2.0 - flange_len(f)), d, od / 2.0));
    ps.push(weld(`${tag}_weld_b`, steel, at(o, d, ff / 2.0 + flange_len(f)), d, od / 2.0));
    ps
}
// The bead where a branch of radius rb leaves a header of radius rt. o: on the header's axis, t: along the header, b: the way the branch goes.
fn saddle_weld(nm, m, o, t, b, rt, rb) {
    let s = vcross(t, b); let pts = []; let q = lo(rb + 2.0, rt - 1.0);
    for k in 0..16 { let a = 2.0 * PI() * k.to_float() / 16.0; let y = q * a.sin(); pts.push(vadd(o, vadd(vmul(t, (rb + 2.0) * a.cos()), vadd(vmul(s, y), vmul(b, (rt * rt - y * y).sqrt() + 1.0))))); }
    loop_tube(nm, m, pts, 4.5, 6)
}
// A dished cap welded on the end of a pipe. o: the end, d: outwards.
fn end_cap(tag, m, o, d, r) {
    [lathe(`${tag}_cap`, m, o, d, [[0.0, -2.0], [r, -2.0], [r, 0.25 * r], [0.86 * r, 0.45 * r], [0.5 * r, 0.58 * r], [0.0, 0.62 * r]], ns(r)), weld(`${tag}_cap_weld`, m, o, d, r)]
}
// Where a pipe of radius r goes through a wall t thick. o: on the room's face of the wall, d: out through it.
fn wall_sleeve(tag, o, d, r, t, steel, plate) {
    let back = vmul(d, -1.0);
    let esc = [[r + 1.0, -1.0], [r + 52.0, -1.0], [r + 52.0, 4.0], [r + 44.0, 9.0], [r + 14.0, 9.0], [r + 14.0, 26.0], [r + 1.0, 26.0]];
    [lathe(`${tag}_sleeve`, steel, at(o, d, -20.0), d, [[r + 3.0, 0.0], [r + 11.0, 0.0], [r + 11.0, t + 40.0], [r + 3.0, t + 40.0]], ns(r + 11.0)),
     lathe(`${tag}_esc_in`, plate, o, back, esc, ns(r + 52.0)), lathe(`${tag}_esc_out`, plate, at(o, d, t), d, esc, ns(r + 52.0))]
}
// A strut arm out of a wall that parallel pipes rest on. o: on the wall, at the level of the pipes' undersides; n: out of the
// wall; a: along it; pipes: [[distance from the wall, radius], ...]. Back plate with four anchors, a U-bolt a pipe.
fn wall_arm(tag, o, n, a, len, pipes, steel, bolt) {
    let up = [0.0, 0.0, 1.0]; let ps = [];
    ps.push(bar(`${tag}_arm`, steel, vadd(at(o, n, len / 2.0 + 4.0), [0.0, 0.0, -20.5]), n, up, len, 41.0, 41.0));
    ps.push(bar(`${tag}_plate`, steel, vadd(at(o, n, 4.0), [0.0, 0.0, -20.5]), a, n, 130.0, 150.0, 8.0));
    ps.push(bar(`${tag}_web`, steel, vadd(at(o, n, 50.0), [0.0, 0.0, -56.0]), n, a, 92.0, 30.0, 6.0));
    for sa in [-1.0, 1.0] { for sz in [-1.0, 1.0] { ps.push(hexnut(`${tag}_anchor${sa}${sz}`, bolt, vadd(at(at(o, a, sa * 48.0), n, 8.0), [0.0, 0.0, -20.5 + sz * 56.0]), n, 19.0, -0.5, 9.0)); } }
    let k = 0;
    for p in pipes {
        let r = p[1]; let c = vadd(at(o, n, p[0]), [0.0, 0.0, r]); let ub = r + 5.0; let u = [];
        u.push(vadd(c, vadd(vmul(n, -ub), [0.0, 0.0, -r - 55.0])));
        for q in 0..9 { let t = PI() * q.to_float() / 8.0; u.push(vadd(c, vadd(vmul(n, -ub * t.cos()), [0.0, 0.0, ub * t.sin()]))); }
        u.push(vadd(c, vadd(vmul(n, ub), [0.0, 0.0, -r - 55.0])));
        ps.push(tube(`${tag}_ubolt${k}`, bolt, u, 5.0, 10));
        for sd in [-1.0, 1.0] { ps.push(hexnut(`${tag}_unut${k}${sd}`, bolt, vadd(at(o, n, p[0] + sd * ub), [0.0, 0.0, -41.0]), [0.0, 0.0, -1.0], 16.0, -0.5, 8.0)); }
        k += 1;
    }
    ps
}
// A rod from the ceiling with a band round a level pipe. c: the pipe's middle there, d: along it, top: the ceiling.
fn rod_hanger(tag, c, d, r, top, steel, bolt) {
    let up = [0.0, 0.0, 1.0];
    [lathe(`${tag}_band`, steel, at(c, d, -16.0), d, [[r + 0.5, 0.0], [r + 5.0, 0.0], [r + 5.0, 32.0], [r + 0.5, 32.0]], ns(r)),
     hexnut(`${tag}_yoke`, steel, vadd(c, [0.0, 0.0, r + 3.0]), up, 26.0, 0.0, 30.0),
     rod(`${tag}_rod`, bolt, vadd(c, [0.0, 0.0, r + 28.0]), [c[0], c[1], top - 5.0], 6.0, 10),
     bar(`${tag}_plate`, steel, [c[0], c[1], top - 4.0], d, up, 90.0, 90.0, 8.0),
     hexnut(`${tag}_nut`, bolt, [c[0], c[1], top - 8.0], [0.0, 0.0, -1.0], 19.0, -0.5, 10.0)]
}
// What is in the pipe and which way it flows: a band round it and a plate with an arrow. o: on the axis, d: the way of
// the flow, n: the side the plate is read from.
fn flow_tag(tag, o, d, n, r, band, plate, ink) {
    let w = lo(90.0, hi(44.0, 1.25 * r)); let a = 0.13 * w; let b = 0.34 * w;
    [lathe(`${tag}_band`, band, at(o, d, -150.0), d, [[r + 0.4, 0.0], [r + 2.2, 0.0], [r + 2.2, 50.0], [r + 0.4, 50.0]], ns(r)),
     laid(loft(`${tag}_plate`, plate, [[rect(210.0, w), 0.0], [rect(210.0, w), 4.0]]), at(o, n, r - 1.5), n, d),
     laid(loft(`${tag}_shaft`, ink, [[rect(95.0, 2.0 * a), 3.5], [rect(95.0, 2.0 * a), 5.5]]), at(at(o, n, r - 1.5), d, -30.0), n, d),
     laid(loft(`${tag}_head`, ink, [[[[0.0, -b], [58.0, 0.0], [0.0, b]], 3.5], [[[0.0, -b], [58.0, 0.0], [0.0, b]], 5.5]]), at(at(o, n, r - 1.5), d, 17.0), n, d)]
}
// A floor gully under a drain. o: on the floor.
fn gully(tag, o, iron, dark) {
    let x = [1.0, 0.0, 0.0]; let up = [0.0, 0.0, 1.0];
    let ps = [bar(`${tag}_frame`, iron, vadd(o, [0.0, 0.0, 3.0]), x, up, 240.0, 240.0, 6.0), bar(`${tag}_pit`, dark, vadd(o, [0.0, 0.0, 4.0]), x, up, 200.0, 200.0, 5.0)];
    for k in 0..5 { ps.push(bar(`${tag}_bar${k}`, iron, vadd(o, [0.0, -72.0 + 36.0 * k.to_float(), 6.0]), x, up, 200.0, 14.0, 6.0)); }
    ps
}
// A saddle that holds a conduit or cable of radius r on a wall. c: its middle, n: out of the wall, d: along it, off: c from the wall.
fn wall_clip(tag, c, n, d, r, off, steel) {
    [lathe(`${tag}_strap`, steel, at(c, d, -9.0), d, [[r + 0.3, 0.0], [r + 2.5, 0.0], [r + 2.5, 18.0], [r + 0.3, 18.0]], ns(r)),
     bar(`${tag}_foot`, steel, at(c, n, -off / 2.0), d, n, 18.0, 2.0 * r + 26.0, off)]
}
