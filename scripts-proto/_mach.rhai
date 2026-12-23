// PROTOTYPE. Parts the machines share (pump, tank, valve): paints by role, outlines, bolts, a gauge, a name plate,
// a lifting eye, a foot-mounted motor. `import "_mach" as k;`
import "_conn" as c;

fn lo(a, b) { if a < b { a } else { b } }
fn hi(a, b) { if a > b { a } else { b } }
fn rad(d) { d * PI() / 180.0 }
// the angle of [x, y] in degrees, 0 to 360
fn ang(y, x) { let l = (x * x + y * y).sqrt(); if l < 1e-9 { return 0.0; } let a = (x / l).acos() * 180.0 / PI(); if y < 0.0 { 360.0 - a } else { a } }

// ---- paint: a material's name is its identity, so the colour is part of the name ---------------------------------
fn hx(x) { let d = "0123456789abcdef"; let v = (x * 255.0 + 0.5).to_int(); if v < 0 { v = 0; } if v > 255 { v = 255; } `${d[v / 16]}${d[v % 16]}` }
fn paint(role, rgb, metal, rough) { mat(`M_${role}_${hx(rgb[0])}${hx(rgb[1])}${hx(rgb[2])}`, rgb, metal, rough, if metal > 0.8 { "steel" } else { "enamel" }) }
// The roles' colours: one of the sets by the seed, then what the spec's `colors` says.
fn sets() {
    [#{ body: [0.04, 0.17, 0.38], base: [0.07, 0.07, 0.08], hardware: [0.72, 0.73, 0.75], accent: [0.80, 0.56, 0.03] },
     #{ body: [0.09, 0.28, 0.17], base: [0.09, 0.28, 0.17], hardware: [0.72, 0.73, 0.75], accent: [0.78, 0.30, 0.04] },
     #{ body: [0.40, 0.43, 0.45], base: [0.10, 0.11, 0.12], hardware: [0.10, 0.10, 0.11], accent: [0.60, 0.07, 0.05] },
     #{ body: [0.46, 0.10, 0.07], base: [0.08, 0.08, 0.09], hardware: [0.72, 0.73, 0.75], accent: [0.80, 0.56, 0.03] },
     #{ body: [0.70, 0.66, 0.52], base: [0.20, 0.22, 0.24], hardware: [0.60, 0.61, 0.62], accent: [0.05, 0.22, 0.50] },
     #{ body: [0.05, 0.30, 0.36], base: [0.06, 0.07, 0.08], hardware: [0.72, 0.73, 0.75], accent: [0.62, 0.08, 0.06] }]
}
fn colors(seed, over) {
    let all = sets(); let p = all[(dice(seed, 91.0) * all.len()).to_int() % all.len()];
    if over != () {
        if type_of(over) != "map" { throw "colors is a map of role to [r, g, b], the roles are body, base, hardware, accent"; }
        for r in over.keys() {
            if !p.contains(r) { throw `colors has no role ${r}; the roles are body, base, hardware, accent`; }
            if type_of(over[r]) != "array" || over[r].len() != 3 { throw `colors.${r} is [r, g, b], each 0 to 1`; }
            p[r] = [num(over[r][0]), num(over[r][1]), num(over[r][2])];
        }
    }
    p
}
// The materials every machine uses, from the roles' colours.
fn mats(what, p) {
    #{ body: paint(`${what}_Body`, p.body, 0.15, 0.5), base: paint(`${what}_Base`, p.base, 0.2, 0.6), hw: paint(`${what}_Hardware`, p.hardware, 1.0, 0.35),
       accent: paint(`${what}_Accent`, p.accent, 0.1, 0.5), shaft: mat("M_Shaft_Steel", [0.62, 0.63, 0.65], 1.0, 0.25, "steel"), dark: mat("M_Grille_Dark", [0.02, 0.02, 0.022], 0.2, 0.8, "powder_coat"),
       brass: mat("M_Brass", [0.72, 0.58, 0.28], 1.0, 0.3, "brass"), rubber: mat("M_Rubber", [0.035, 0.035, 0.04], 0.0, 0.8, "rubber"), plate: mat("M_Nameplate", [0.80, 0.80, 0.78], 1.0, 0.4, "brushed_steel"),
       ink: mat("M_Nameplate_Ink", [0.03, 0.03, 0.035], 0.2, 0.6, "print"), dial: mat("M_Dial", [0.90, 0.90, 0.86], 0.0, 0.5, "print"), needle: mat("M_Needle", [0.70, 0.05, 0.04], 0.0, 0.5, "print"),
       case_: mat("M_Gauge_Case", [0.05, 0.05, 0.055], 0.6, 0.35, "powder_coat"), concrete: mat("M_Concrete", [0.50, 0.49, 0.46], 0.0, 0.9, "concrete"), glass: mat("M_Sight_Glass", [0.55, 0.70, 0.72], 0.1, 0.08) }
}

// ---- outlines and lofts ------------------------------------------------------------------------------------------
fn circle(r, n) { let o = []; for i in 0..n { let a = 2.0 * PI() * i.to_float() / n.to_float(); o.push([r * a.cos(), r * a.sin()]); } o }
// rounded rectangle, s steps a corner: 4 (s + 1) points
fn rrect(w, d, r, s) {
    let o = []; let cx = [w / 2.0 - r, -w / 2.0 + r, -w / 2.0 + r, w / 2.0 - r]; let cy = [d / 2.0 - r, d / 2.0 - r, -d / 2.0 + r, -d / 2.0 + r];
    for q in 0..4 { for i in 0..(s + 1) { let a = PI() / 2.0 * (q.to_float() + i.to_float() / s.to_float()); o.push([cx[q] + r * a.cos(), cy[q] + r * a.sin()]); } }
    o
}
// a loft along x: rings of [outline of [y, z], x]
fn xloft(n, m, rings) { loft(n, m, rings).turned([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], 120.0) }
// a loft along y: rings of [outline of [z, x], y]
fn yloft(n, m, rings) { loft(n, m, rings).turned([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], 240.0) }
// a part made lying (its face up, +z) stood against a level direction d at o: its y points up, its x to the viewer's right
fn stand(p, o, d) { p.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], ang(d[1], d[0]) + 90.0).moved(o) }
// a box from corner to corner
fn block(n, m, a, b, corner, bevel) { slab(n, m, (b[0] - a[0]).abs(), (b[1] - a[1]).abs(), (b[2] - a[2]).abs(), corner, bevel).moved([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, lo(a[2], b[2])]) }
// a short cast hub instead of the weld neck: for flanges that are one casting with their body
fn cast(dn) { let f = c::flange(dn); f.hub = 0.8 * f.C; f }

// a flange's own half with its bore and its bolt holes (straddling the centre lines, as the mating half's bolts do); o, d as for flange_own
fn holed(part, o, d, f) {
    let uv = c::perp(d); let hs = []; let ring = circle(f.M / 2.0 + 1.0, 14);      // 14 sides: a 22 mm hole needs no more, and 24 holes add up
    for i in 0..f.n.to_int() { let a = 2.0 * PI() * (i.to_float() + 0.5) / f.n; let p = vadd(o, vadd(vmul(uv[0], f.K / 2.0 * a.cos()), vmul(uv[1], f.K / 2.0 * a.sin()))); hs.push(c::aim(loft("hole", fitting(), [[ring, -f.C - f.g / 2.0 - 3.0], [ring, 3.0]]), p, d)); }
    hs.push(rod("bore", fitting(), c::at(o, d, 3.0), c::at(o, d, -f.g / 2.0 - f.C - 0.5 * f.hub), 0.42 * f.od - 2.0));
    cut(part, hs)
}

// ---- hardware (true sizes, never scaled) -------------------------------------------------------------------------
fn af(M) { if M <= 6.0 { 10.0 } else if M <= 8.0 { 13.0 } else if M <= 10.0 { 16.0 } else if M <= 12.0 { 18.0 } else if M <= 16.0 { 24.0 } else if M <= 20.0 { 30.0 } else if M <= 24.0 { 36.0 } else { 46.0 } }
// hex heads (or nuts on studs) on a circle K about the axis d at o
fn bolt_ring(tag, m, o, d, K, n, M, stud, phase) {
    let uv = c::perp(d); let ps = [];
    for i in 0..n {
        let a = 2.0 * PI() * (i.to_float() + phase) / n.to_float();
        let p = vadd(o, vadd(vmul(uv[0], K / 2.0 * a.cos()), vmul(uv[1], K / 2.0 * a.sin())));
        ps.push(c::hexnut(`${tag}${i}`, m, p, d, af(M), -0.5, if stud { 0.84 * M } else { 0.64 * M }));
        if stud { ps.push(rod(`${tag}_stud${i}`, m, c::at(p, d, 0.5 * M), c::at(p, d, 1.25 * M), 0.46 * M)); }
    }
    ps
}
// a hex head on a washer, standing along d on the surface at o
fn bolt(tag, m, o, d, M) {
    [lathe(`${tag}_washer`, m, o, d, [[0.0, -0.5], [1.05 * M, -0.5], [1.05 * M, 0.16 * M], [0.0, 0.16 * M]]), c::hexnut(tag, m, c::at(o, d, 0.16 * M - 0.3), d, af(M), 0.0, 0.64 * M)]
}
// an anchor: washer, nut and the end of the stud, standing up from a base at o
fn anchor(tag, m, o, M) {
    let z = [0.0, 0.0, 1.0];
    [lathe(`${tag}_washer`, m, o, z, [[0.0, -0.5], [1.25 * M, -0.5], [1.25 * M, 0.2 * M], [0.0, 0.2 * M]]), c::hexnut(`${tag}_nut`, m, c::at(o, z, 0.2 * M - 0.3), z, af(M), 0.0, 0.84 * M),
     rod(`${tag}_stud`, m, c::at(o, z, 0.5 * M), c::at(o, z, 1.9 * M), 0.46 * M)]
}
// a hex plug screwed into a wall at o, head along d
fn plug(tag, m, o, d, M) { [lathe(`${tag}_boss`, m, o, d, [[0.0, -2.0], [0.95 * M, -2.0], [0.95 * M, 0.25 * M], [0.0, 0.25 * M]]), c::hexnut(tag, m, c::at(o, d, 0.25 * M - 0.3), d, af(M), 0.0, 0.55 * M)] }
// a lifting eye bolt screwed into the top at o; its ring stands in the plane of z and the level direction ax
fn eye(tag, m, o, r, ax) {
    let t = 0.3 * r + 2.0; let cz = 1.3 * t + r + t; let pts = [];
    for i in 0..16 { let a = 2.0 * PI() * i.to_float() / 16.0; pts.push([o[0] + ax[0] * (r + t) * a.cos(), o[1] + ax[1] * (r + t) * a.cos(), o[2] + cz + (r + t) * a.sin()]); }
    [lathe(`${tag}_collar`, m, o, [0.0, 0.0, 1.0], [[0.0, -1.0], [2.0 * t, -1.0], [2.0 * t, 0.5 * t], [1.1 * t, 1.5 * t], [0.0, 1.5 * t]]), loop_tube(tag, m, pts, t)]
}
// A pressure gauge: screwed in at `base`, standing up on its stem, the dial of radius r facing the level direction `face`. turn: 0 to 1, where the needle stands.
fn gauge(tag, base, face, r, turn, mt) {
    let z = [0.0, 0.0, 1.0]; let ctr = [base[0], base[1], base[2] + 0.55 * r + r]; let right = vcross(z, face); let ps = [];
    ps.push(c::hexnut(`${tag}_hex`, mt.brass, base, z, 0.5 * r + 6.0, 0.0, 0.3 * r));
    ps.push(rod(`${tag}_stem`, mt.brass, [base[0], base[1], base[2] + 0.3 * r - 1.0], [ctr[0], ctr[1], ctr[2] - 0.9 * r], 0.16 * r));
    ps.push(lathe(`${tag}_case`, mt.case_, ctr, face, [[0.0, -0.4 * r], [0.9 * r, -0.4 * r], [r, -0.3 * r], [r, 0.3 * r], [0.96 * r, 0.37 * r], [0.88 * r, 0.37 * r], [0.88 * r, 0.3 * r], [0.0, 0.3 * r]]));
    ps.push(lathe(`${tag}_dial`, mt.dial, ctr, face, [[0.0, 0.29 * r], [0.87 * r, 0.29 * r], [0.87 * r, 0.31 * r], [0.0, 0.31 * r]]));
    let on = c::at(ctr, face, 0.31 * r);
    for i in 0..7 { let a = rad(225.0 - 45.0 * i.to_float()); let d = vadd(vmul(right, a.cos()), vmul(z, a.sin())); ps.push(rod(`${tag}_tick${i}`, mt.ink, c::at(on, d, 0.62 * r), c::at(on, d, 0.82 * r), 0.022 * r + 0.5)); }
    let a = rad(225.0 - 270.0 * turn); let d = vadd(vmul(right, a.cos()), vmul(z, a.sin()));
    ps.push(rod(`${tag}_needle`, mt.needle, c::at(c::at(on, d, -0.18 * r), face, 0.03 * r), c::at(c::at(on, d, 0.72 * r), face, 0.03 * r), 0.028 * r + 0.5));
    ps.push(lathe(`${tag}_pin`, mt.needle, on, face, [[0.0, -0.5], [0.09 * r, -0.5], [0.07 * r, 0.09 * r], [0.0, 0.09 * r]]));
    ps
}
// A riveted name plate w wide, h high on a wall facing the level direction `face`, its middle at o; three lines of lettering.
fn plate(tag, o, face, w, h, mt) {
    let ps = [stand(slab(tag, mt.plate, w, h, 1.6, 0.06 * h + 1.0, 0.0), c::at(o, face, -0.4), face)];
    let right = vcross([0.0, 0.0, 1.0], face); let i = 0;
    for sx in [-1.0, 1.0] { for sz in [-1.0, 1.0] {
        let p = vadd(o, vadd(vmul(right, sx * (w / 2.0 - 0.09 * h - 2.0)), [0.0, 0.0, sz * (h / 2.0 - 0.09 * h - 2.0)]));
        ps.push(lathe(`${tag}_rivet${i}`, mt.plate, c::at(p, face, 1.0), face, [[0.0, 0.0], [0.035 * h + 1.0, 0.0], [0.025 * h + 0.6, 0.02 * h + 0.6], [0.0, 0.02 * h + 0.8]])); i += 1;
    } }
    let rows = [[0.62, 0.24, 0.16], [0.5, 0.0, 0.09], [0.66, -0.2, 0.09]];
    for q in 0..3 { let rw = rows[q]; ps.push(stand(slab(`${tag}_line${q}`, mt.ink, rw[0] * w, rw[2] * h, 0.8, 0.0, 0.0), vadd(c::at(o, face, 1.0), [0.0, 0.0, rw[1] * h]), face)); }
    ps
}

// ---- a foot-mounted TEFC motor (IEC B3) -------------------------------------------------------------------------------
// IEC frame sizes: H shaft height, LB length of the body from the drive-end shield to the end of the fan cowl, E and D the shaft's
// end, cable the supply cable. Typed from memory of the IEC 60072 tables and a maker's list.
fn frame(H) {
    let t = #{ "100": #{ LB: 300.0, E: 60.0, D: 28.0, cable: 10.0, kw: 3.0, M: 10.0 }, "132": #{ LB: 400.0, E: 80.0, D: 38.0, cable: 12.0, kw: 7.5, M: 10.0 },
               "160": #{ LB: 540.0, E: 110.0, D: 42.0, cable: 16.0, kw: 15.0, M: 12.0 }, "200": #{ LB: 660.0, E: 110.0, D: 55.0, cable: 20.0, kw: 30.0, M: 16.0 } };
    let f = t[c::key(H)]; f.H = H; f
}
// o: the shaft centre on the face of the drive-end shield; ax: [1, 0, 0] or [-1, 0, 0], the way the body runs from there
// (the shaft end points the other way). gland: "back" (+y) or "end". Returns #{parts, power: [pos, dir], feet: [x0, x1], foot_y}.
fn motor(tag, o, ax, fr, fins, gland, mt) {
    let H = fr.H; let LB = fr.LB; let s = ax[0]; let ps = []; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0];
    let rb = 0.80 * H; let rf = 0.93 * H; let u0 = 0.2 * H; let u1 = LB - 0.5 * H;
    ps.push(rod(`${tag}_shaft`, mt.shaft, c::at(o, ax, -fr.E), c::at(o, ax, 0.02 * H), fr.D / 2.0));
    ps.push(lathe(`${tag}_shield`, mt.body, o, ax, [[0.0, -0.1 * H], [0.26 * H, -0.1 * H], [0.3 * H, -0.07 * H], [0.3 * H, 0.0], [0.52 * H, 0.02 * H], [0.84 * H, 0.1 * H], [0.9 * H, 0.14 * H], [0.9 * H, 0.3 * H], [0.0, 0.3 * H]]));
    // the frame: fins along the shaft, cut to a square envelope, none where the terminal box sits
    let rings = [];
    // (the fins cross the shield's rim and the cowl's front well away from any corner: a fin that grazed one left the join with a sliver)
    for st in [[u0, 0.25], [u0 + 0.07 * H, 1.0], [u1 - 0.08 * H, 1.0], [u1 + 0.04 * H, 0.5]] {
        let ol = []; let pitch = 360.0 / fins.to_float();
        for i in 0..fins {
            let a = pitch * (i.to_float() + 0.5); let cs = rad(a).cos().abs(); let sn = rad(a).sin().abs();
            let tip = lo(1.16 * rf, 0.95 * H / hi(cs, sn));
            if (a - 90.0).abs() < 32.0 { tip = rb + 1.0; }
            let r1 = rb + (tip - rb) * st[1];
            for q in [[-0.30, rb], [-0.14, r1], [0.14, r1], [0.30, rb]] { let b = rad(a + q[0] * pitch); ol.push([q[1] * b.cos(), q[1] * b.sin()]); }
        }
        rings.push([ol, o[0] + s * st[0]]);
    }
    ps.push(xloft(`${tag}_frame`, mt.body, rings).moved([0.0, o[1], o[2]]));
    // fan cowl with its grille
    let ce = LB; let rc = 0.96 * H;
    ps.push(lathe(`${tag}_cowl`, mt.body, o, ax, [[0.0, u1 - 0.02 * H], [rc, u1 - 0.02 * H], [rc, ce - 0.08 * H], [0.9 * rc, ce], [0.66 * rc, ce], [0.66 * rc, ce - 0.035 * H], [0.0, ce - 0.035 * H]]));
    ps.push(lathe(`${tag}_grille`, mt.dark, o, ax, [[0.0, ce - 0.045 * H], [0.655 * rc, ce - 0.045 * H], [0.655 * rc, ce - 0.03 * H], [0.0, ce - 0.03 * H]]));
    for q in 0..3 { let r = (0.14 + 0.18 * q.to_float()) * rc; ps.push(lathe(`${tag}_grille_ring${q}`, mt.body, o, ax, [[r - 0.022 * H, ce - 0.04 * H], [r + 0.022 * H, ce - 0.04 * H], [r + 0.022 * H, ce - 0.008 * H], [r - 0.022 * H, ce - 0.008 * H]])); }
    let ge = c::at(o, ax, ce - 0.02 * H);
    ps.push(rod(`${tag}_grille_bar0`, mt.body, vadd(ge, [0.0, -0.68 * rc, 0.0]), vadd(ge, [0.0, 0.68 * rc, 0.0]), 0.02 * H));
    ps.push(rod(`${tag}_grille_bar1`, mt.body, vadd(ge, [0.0, 0.0, -0.68 * rc]), vadd(ge, [0.0, 0.0, 0.68 * rc]), 0.02 * H));
    for q in 0..4 { let a = rad(45.0 + 90.0 * q.to_float()); ps.append(plug(`${tag}_cowl_screw${q}`, mt.hw, vadd(c::at(o, ax, u1 + 0.12 * H), [0.0, rc * a.cos(), rc * a.sin()]), [0.0, a.cos(), a.sin()], 5.0)); }
    // feet: two bars along the shaft, a web up to the frame, four bolts
    let fa = u0 + 0.04 * H; let fb = u1 - 0.02 * H; let fy = 0.80 * H; let bi = 0;
    for sy in [-1.0, 1.0] {
        ps.push(block(`${tag}_foot${if sy < 0.0 { 0 } else { 1 }}`, mt.body, [o[0] + s * fa, o[1] + sy * 0.56 * H, o[2] - H], [o[0] + s * fb, o[1] + sy * 1.0 * H, o[2] - 0.87 * H], 4.0, 2.0));
        ps.push(block(`${tag}_foot_web${if sy < 0.0 { 0 } else { 1 }}`, mt.body, [o[0] + s * (fa + 0.05 * H), o[1] + sy * 0.50 * H, o[2] - 0.9 * H], [o[0] + s * (fb - 0.05 * H), o[1] + sy * 0.68 * H, o[2] - 0.5 * H], 3.0, 0.0));
        for u in [fa + 0.14 * H, fb - 0.14 * H] { ps.append(bolt(`${tag}_foot_bolt${bi}`, mt.hw, [o[0] + s * u, o[1] + sy * 0.86 * H, o[2] - 0.87 * H], Z, fr.M)); bi += 1; }
    }
    // terminal box on top: body, lid, four screws, the gland
    let tw = 0.84 * H; let td = 0.78 * H; let th = 0.4 * H; let tu = u0 + 0.42 * (u1 - u0); let tz = o[2] + 0.74 * H;
    let tc = [o[0] + s * tu, o[1], tz];
    ps.push(slab(`${tag}_terminal_box`, mt.body, tw, td, th, 8.0, 3.0).moved(tc));
    ps.push(slab(`${tag}_terminal_lid`, mt.body, tw + 6.0, td + 6.0, 0.07 * H, 10.0, 2.0).moved([tc[0], tc[1], tz + th - 1.0]));
    let top = tz + th + 0.07 * H - 1.0; let si = 0;
    for sx in [-1.0, 1.0] { for sy in [-1.0, 1.0] { ps.push(lathe(`${tag}_lid_screw${si}`, screw_steel(), [tc[0] + sx * (tw / 2.0 - 9.0), tc[1] + sy * (td / 2.0 - 9.0), top - 0.5], Z, [[0.0, 0.0], [4.5, 0.0], [4.5, 1.6], [3.0, 3.4], [0.0, 3.4]])); si += 1; } }
    let g = c::gland_for(fr.cable); let gd = if gland == "end" { ax } else { Y };
    let gpos = vadd([tc[0], tc[1], tz + 0.55 * th], if gland == "end" { vmul(ax, tw / 2.0) } else { [0.0, td / 2.0, 0.0] });
    ps.append(c::gland(`${tag}_gland`, gpos, gd, g, fr.cable, mt.brass, mt.rubber));
    ps.append(plate(`${tag}_plate`, [tc[0], tc[1] - td / 2.0, tz + 0.52 * th], [0.0, -1.0, 0.0], 0.5 * tw, 0.42 * th, mt));
    // lifting eye between the box and the drive end
    if H >= 132.0 { ps.append(eye(`${tag}_eye`, mt.hw, [o[0] + s * (u0 + 0.09 * H), o[1], o[2] + rb - 1.0], 0.08 * H, [1.0, 0.0, 0.0])); }
    #{ parts: ps, power: [c::at(gpos, gd, g.len), gd], feet: [fa, fb], foot_y: fy, top: top + 3.4, end: LB }
}
