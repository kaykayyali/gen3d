// PROTOTYPE. An end-suction centrifugal pump set: volute pump, spacer coupling under a guard and a foot-mounted motor on a
// common baseplate on a plinth. The brief is pump.md. The box picks a size class; hardware is never scaled.
import "_proto" as pr;
import "_lib" as lib;
import "_conn" as c;
import "_mach" as k;

fn help() {
    #{ makes: "PROTOTYPE: an end-suction centrifugal pump set that fits a box: volute casing with flanged suction (axial) and discharge (up), bearing bracket, coupling under a guard, finned motor with terminal box, baseplate on a plinth; four size classes, DN40 to DN150",
       units: "mm; the shaft lies along x, the floor is z = 0, the front (gauge, oiler, name plates) is -y",
       fits: #{ kind: "machine", min: [900, 450, 600], max: [1600, 900, 1400], clear: 800, styles: ["industrial"], ports: ["in", "out", "power"] },
       fields: #{ box: "[width, depth, height]: the set is the biggest class that fits and may use less", style: "industrial", seed: "another number, another set",
                  size: "the class by name instead of by the box: 50-40-160, 80-50-200, 100-80-250, 150-100-315", motor: "left or right: the end the motor is at",
                  discharge: "centreline or tangential", base: "channel or folded", colors: "role -> [r, g, b] for body, base, hardware, accent" },
       example: #{ box: [1200, 700, 1200], seed: 3 } }
}
// suction DN, discharge DN, impeller radius, casing width, suction face to discharge line, discharge line to shaft end, shaft above base,
// discharge flange above shaft, shaft diameter, distance between shaft ends, motor frame, base width and height, nuts on the cover
fn classes() {
    [#{ name: "50-40-160", dns: 50.0, dnd: 40.0, ri: 80.0, bv: 62.0, a: 80.0, f: 290.0, h1: 132.0, h2: 160.0, sh: 24.0, gap: 100.0, H: 100.0, bw: 340.0, bh: 80.0, nb: 8, bm: 12.0, am: 12.0, gr: 31.5 },
     #{ name: "80-50-200", dns: 80.0, dnd: 50.0, ri: 100.0, bv: 76.0, a: 100.0, f: 340.0, h1: 160.0, h2: 200.0, sh: 32.0, gap: 100.0, H: 132.0, bw: 400.0, bh: 100.0, nb: 8, bm: 12.0, am: 12.0, gr: 31.5 },
     #{ name: "100-80-250", dns: 100.0, dnd: 80.0, ri: 125.0, bv: 112.0, a: 125.0, f: 430.0, h1: 200.0, h2: 250.0, sh: 42.0, gap: 140.0, H: 160.0, bw: 480.0, bh: 120.0, nb: 12, bm: 16.0, am: 16.0, gr: 50.0 },
     #{ name: "150-100-315", dns: 150.0, dnd: 100.0, ri: 157.0, bv: 142.0, a: 140.0, f: 480.0, h1: 250.0, h2: 315.0, sh: 48.0, gap: 140.0, H: 200.0, bw: 580.0, bh: 140.0, nb: 12, bm: 16.0, am: 16.0, gr: 50.0 }]
}
// what a class takes: the casing's radii, where the base starts and ends along the shaft, the footprint
fn sized(q) {
    let fr = k::frame(q.H); let fd = k::cast(q.dnd);
    q.R0 = 1.1 * q.ri; q.g = 0.6 * q.ri; q.R1 = q.R0 + q.g; q.rn = 0.62 * fd.od;
    q.tM = q.a + q.f + q.gap + fr.E;                                         // the motor's drive-end face
    q.tb0 = q.a - q.bv / 2.0 - 14.0; q.tb1 = q.tM + fr.LB - 0.52 * q.H + 40.0;
    q.t_lo = k::lo(0.0, q.tb0 - 40.0); q.t_hi = q.tb1 + 40.0;
    q.len = q.t_hi - q.t_lo; q.dep = q.bw + 80.0; q.high = q.bh + q.h1 + q.h2 + 2.0 * q.gr - 20.0;   // without the plinth
    q.dep_tang = 2.0 * (q.R1 - q.rn + fd.D / 2.0 + 40.0 + 0.4 * q.gr);          // the gauge stands in front of the discharge flange
    q
}
// The casing's outline round the shaft, [y, z]: a snail that grows by g from the tongue (at 100 degrees) over `span` degrees,
// and the root of the discharge neck between y = a and b up to H. d: drawn in by this much. sd: -1 mirrors it.
fn casing(R0, g, a, b, H, span, d, sd) {
    let angs = []; let n = 96;
    for i in 0..n { angs.push(360.0 * i.to_float() / n.to_float()); }
    for cn in [[b, H], [a, H]] { let q = k::ang(cn[1], cn[0]); angs.push(q - 0.45); angs.push(q + 0.45); }
    angs.sort();
    let o = [];
    for q in angs {
        let th = q - 100.0; if th < 0.0 { th += 360.0; }
        let r = R0 - d + g * (if th <= span + 0.01 { th / span } else { 0.0 });
        let cs = k::rad(q).cos(); let sn = k::rad(q).sin();
        if sn > 0.01 {
            let ex = H / sn; let en = 0.0;
            if cs > 1e-6 { ex = k::lo(ex, (b - d) / cs); } else if cs < -1e-6 && a + d < 0.0 { ex = k::lo(ex, (a + d) / cs); }
            if a + d > 0.0 { en = if cs > 1e-6 { (a + d) / cs } else { 1e9 }; }
            if en <= ex && ex > r { r = ex; }
        }
        o.push([sd * r * cs, r * sn]);
    }
    o
}
fn snail_r(q, deg, span) { let th = deg - 100.0; if th < 0.0 { th += 360.0; } q.R0 + q.g * (if th <= span { th / span } else { 0.0 }) }

fn make(s) {
    lib::only(s, ["box", "style", "seed", "size", "motor", "discharge", "base", "colors"]);
    let b = pr::ask(s); let sd_ = b.seed;
    // ---- the class: the biggest that fits the box, now and then one smaller
    let fit = [];
    for q0 in classes() { let q = sized(q0); if q.len <= b.w && q.dep <= b.d && q.high + 100.0 <= b.h { fit.push(q); } }
    let q = ();
    if s.contains("size") && s.size != () {
        for q0 in classes() { if q0.name == s.size { q = sized(q0); } }
        if q == () { throw `there is no size ${s.size}; the sizes are 50-40-160, 80-50-200, 100-80-250, 150-100-315`; }
        if q.len > b.w || q.dep > b.d || q.high + 100.0 > b.h { throw `a ${q.name} set is ${lib::round1(q.len)} x ${lib::round1(q.dep)} x ${lib::round1(q.high + 100.0)}: the box ${b.w} x ${b.d} x ${b.h} is too small for it`; }
    } else {
        if fit.len() == 0 { let z = sized(classes()[0]); throw `the smallest set (${z.name}) is ${lib::round1(z.len)} x ${lib::round1(z.dep)} x ${lib::round1(z.high + 100.0)}: the box ${b.w} x ${b.d} x ${b.h} is too small`; }
        q = fit[fit.len() - 1];
        if fit.len() > 1 && dice(sd_, 11.0) < 0.3 { q = fit[fit.len() - 2]; }
    }
    // ---- the choices
    let dx = if lib::or(s, "motor", if dice(sd_, 2.0) < 0.5 { "right" } else { "left" }) == "left" { -1.0 } else { 1.0 };
    if s.contains("motor") && s.motor != () { lib::one_of("motor", s.motor, ["left", "right"]); }
    let tang = lib::one_of("discharge", lib::or(s, "discharge", if dice(sd_, 3.0) < 0.45 { "tangential" } else { "centreline" }), ["centreline", "tangential"]) == "tangential";
    if tang && q.dep_tang > b.d { if s.contains("discharge") { throw `a tangential discharge on a ${q.name} needs ${lib::round1(q.dep_tang)} of depth, the box has ${b.d}: take centreline`; } tang = false; }
    let lean = if dice(sd_, 4.0) < 0.6 { 1.0 } else { -1.0 };                // the tangential nozzle stands to the back or the front
    let channel = lib::one_of("base", lib::or(s, "base", if dice(sd_, 5.0) < 0.5 { "channel" } else { "folded" }), ["channel", "folded"]) == "channel";
    let ph = if q.high + 150.0 <= b.h && dice(sd_, 6.0) < 0.5 { 150.0 } else { 100.0 };
    let fins = 24 + 4 * (dice(sd_, 7.0) * 4.0).to_int();
    let gland = if dice(sd_, 8.0) < 0.6 { "back" } else { "end" };
    let mt = k::mats("Pump", k::colors(sd_, lib::or(s, "colors", ())));
    let fr = k::frame(q.H); let fs = k::cast(q.dns); let fd = k::cast(q.dnd);

    let m = model(); let A = [dx, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let xs = -dx * (q.t_lo + q.t_hi) / 2.0;
    let zb = ph + q.bh; let zc = zb + q.h1;
    let R0 = q.R0; let R1 = q.R1; let bv = q.bv; let rn = q.rn;
    let P = |t| [xs + dx * t, 0.0, zc];

    // ---- plinth and baseplate
    let x0 = xs + dx * q.tb0; let x1 = xs + dx * q.tb1; let hw = q.bw / 2.0;
    m.add(k::block("plinth", mt.concrete, [xs + dx * (q.tb0 - 40.0), -hw - 40.0, 0.0], [xs + dx * (q.tb1 + 40.0), hw + 40.0, ph], 6.0, 10.0));
    let ax_ = [q.tb0 + 70.0, q.tb1 - 70.0]; if q.tb1 - q.tb0 > 1000.0 { ax_.push((q.tb0 + q.tb1) / 2.0); }
    let cross = [[q.a - bv / 2.0 - 14.0, q.a + bv / 2.0 + 30.0], [q.tM + 0.2 * q.H, q.tM + 0.2 * q.H + 0.36 * q.H], [q.tM + fr.LB - 0.86 * q.H, q.tM + fr.LB - 0.5 * q.H]];
    let tsf = q.a + q.f - 2.4 * q.sh - 34.0;                                 // where the bracket's support foot stands
    cross.push([tsf - 40.0, tsf + 40.0]);
    if channel {
        let cf = 0.5 * q.bh + 5.0; let tw = 7.0; let tf = 9.0; let i = 0;
        for sy in [-1.0, 1.0] {
            m.add(k::block(`base_web${i}`, mt.base, [x0, sy * (hw - cf), ph], [x1, sy * (hw - cf + tw), zb], 0.0, 0.0));
            m.add(k::block(`base_flange_top${i}`, mt.base, [x0, sy * (hw - cf), zb - tf], [x1, sy * hw, zb], 2.0, 1.5));
            m.add(k::block(`base_flange_bottom${i}`, mt.base, [x0, sy * (hw - cf), ph], [x1, sy * hw, ph + tf], 2.0, 1.5));
            for t in ax_ { m.add(k::anchor(`anchor${i}_${ax_.index_of(t)}`, mt.hw, [xs + dx * t, sy * (hw - cf / 2.0 + tw / 2.0), ph + tf], q.am)); }
            i += 1;
        }
        i = 0;
        for cr in cross { m.add(k::block(`base_cross${i}`, mt.base, [xs + dx * cr[0], -hw + cf - 1.0, zb - 0.72 * q.bh], [xs + dx * cr[1], hw - cf + 1.0, zb], 2.0, 1.5)); i += 1; }
    } else {
        let deck = k::block("base", mt.base, [x0, -hw, ph], [x1, hw, zb], 5.0, 7.0);
        let holes = [];
        for t in [q.tb0 + 0.2 * (q.tb1 - q.tb0), q.tb0 + 0.8 * (q.tb1 - q.tb0)] { holes.push(rod("hole", mt.base, [xs + dx * t, -hw - 5.0, ph + 0.5 * q.bh], [xs + dx * t, hw + 5.0, ph + 0.5 * q.bh], 0.22 * q.bh)); }
        // grout holes in the deck, between the pump and the motor
        for t in [q.a + 0.45 * q.f, q.a + 0.75 * q.f] { holes.push(rod("grout", mt.base, [xs + dx * t, hw - 0.3 * q.bw, zb - 0.6 * q.bh], [xs + dx * t, hw - 0.3 * q.bw, zb + 5.0], 0.2 * q.bh + 8.0)); }
        m.add(cut(deck, holes));
        let i = 0;
        for sy in [-1.0, 1.0] { for t in ax_ {
            m.add(k::block(`base_lug${i}`, mt.base, [xs + dx * t - 38.0, sy * (hw - 4.0), ph], [xs + dx * t + 38.0, sy * (hw + 38.0), ph + 12.0], 4.0, 1.0));
            m.add(k::anchor(`anchor${i}`, mt.hw, [xs + dx * t, sy * (hw + 18.0), ph + 12.0], q.am)); i += 1;
        } }
    }

    // ---- the pump: suction nozzle, casing, discharge
    let tfl = c::flange_len(fs); let tf0 = q.a - bv / 2.0;
    m.add(k::holed(c::flange_own("in_flange", mt.body, P.call(0.0), vmul(A, -1.0), fs), P.call(0.0), vmul(A, -1.0), fs));
    m.port("in", P.call(0.0), vmul(A, -1.0), #{ kind: "flange", size: q.dns });
    let rs = 0.62 * fs.od;
    m.add(lathe("suction", mt.body, P.call(0.0), A, [[0.0, tfl - 4.0], [rs, tfl - 4.0], [rs, tfl + 0.25 * (tf0 - tfl)], [0.6 * R0, tf0 - 0.1 * bv], [0.9 * R0, tf0 + 2.0], [0.9 * R0, tf0 + 0.3 * bv], [0.0, tf0 + 0.3 * bv]]));
    let span = if tang { 260.0 } else { 340.0 };
    let na = if tang { R1 - 2.0 * rn } else { -rn }; let nb_ = if tang { R1 } else { rn };
    let sdy = if tang { lean } else { if dice(sd_, 9.0) < 0.5 { 1.0 } else { -1.0 } };
    let yo = if tang { sdy * (R1 - rn) } else { 0.0 };
    let fld = c::flange_len(fd); let Hn = 0.5 * (R1 + q.h2 - fld);
    let rbv = 0.4 * bv; let rings = [];
    for i in 0..5 { let an = PI() / 2.0 * i.to_float() / 4.0; rings.push([casing(R0, q.g, na, nb_, Hn, span, rbv * (1.0 - an.sin()), sdy), xs + dx * (tf0 + rbv * (1.0 - an.cos()))]); }
    for i in 0..5 { let an = PI() / 2.0 * (4 - i).to_float() / 4.0; rings.push([casing(R0, q.g, na, nb_, Hn, span, rbv * (1.0 - an.sin()), sdy), xs + dx * (tf0 + bv - rbv * (1.0 - an.cos()))]); }
    m.add(k::xloft("volute", mt.body, rings).moved([0.0, 0.0, zc]));
    let no = [xs + dx * q.a, yo, zc];
    m.add(lathe("discharge", mt.body, no, Z, [[0.0, 0.3 * R0], [rn, 0.3 * R0], [rn, q.h2 - fld + 2.0], [0.0, q.h2 - fld + 2.0]]));
    m.add(k::holed(c::flange_own("out_flange", mt.body, [no[0], yo, zc + q.h2], Z, fd), [no[0], yo, zc + q.h2], Z, fd));
    m.port("out", [no[0], yo, zc + q.h2], Z, #{ kind: "flange", size: q.dnd });
    // gauge on a stand-off in front of the discharge flange; drain plug below, vent plug on the shoulder
    let zg = zc + q.h2 - fld - 24.0; let yg = yo - fd.D / 2.0 - 34.0;
    m.add(rod("gauge_nipple", mt.brass, [no[0], yo - rn + 3.0, zg], [no[0], yg, zg], 7.0));
    m.add(c::aim(slab("gauge_elbow", mt.brass, 22.0, 22.0, 24.0, 3.0, 1.5), [no[0], yg, zg - 12.0], Z));
    m.add(k::gauge("gauge", [no[0], yg, zg + 11.0], F, q.gr, 0.35 + 0.4 * dice(sd_, 12.0), mt));
    m.add(k::plug("drain_plug", mt.hw, [no[0], 0.0, zc - snail_r(q, 270.0, span) + 2.0], [0.0, 0.0, -1.0], 12.0));
    let rv = snail_r(q, 140.0, span); let dv = [0.0, -sdy * k::rad(40.0).cos(), k::rad(40.0).sin()];
    m.add(k::plug("vent_plug", mt.hw, vadd(no, vadd([0.0, -yo, 0.0], vmul(dv, rv - 2.0))), dv, 10.0));
    // casing feet on the base
    let i = 0;
    for sy in [-1.0, 1.0] {
        m.add(k::block(`casing_foot${i}`, mt.body, [xs + dx * (q.a - 0.42 * bv), sy * 0.5 * R0, zb + 10.0], [xs + dx * (q.a + 0.42 * bv), sy * 0.95 * R0, zc - 0.45 * R0], 5.0, 2.0));
        m.add(k::block(`casing_foot_plate${i}`, mt.body, [xs + dx * (q.a - 0.5 * bv - 12.0), sy * 0.45 * R0, zb], [xs + dx * (q.a + 0.5 * bv + 12.0), sy * (0.95 * R0 + 36.0), zb + 14.0], 5.0, 2.0));
        m.add(k::bolt(`casing_foot_bolt${i}`, mt.hw, [xs + dx * q.a, sy * (0.95 * R0 + 18.0), zb + 14.0], Z, q.bm)); i += 1;
    }

    // ---- casing cover, lantern, bearing bracket
    let tc0 = q.a + bv / 2.0 - 2.0; let rcv = R0 - 3.0; let tcv = 0.3 * q.ri; let lant = 0.55 * q.ri; let rbh = 0.42 * q.ri + 16.0;
    let ub0 = tcv + lant; let tend = q.a + q.f - 2.4 * q.sh; let ub1 = tend - tc0;
    m.add(lathe("cover", mt.body, P.call(tc0), A, [[0.0, 0.0], [rcv, 0.0], [rcv, tcv - 2.0], [rcv - 2.0, tcv], [0.74 * rcv, tcv], [0.7 * rcv, tcv + 5.0], [rbh + 12.0, ub0 - 4.0], [rbh + 12.0, ub0 + 12.0], [rbh, ub0 + 16.0],
        [rbh, ub1 - 18.0], [rbh + 10.0, ub1 - 14.0], [rbh + 10.0, ub1], [0.62 * rbh, ub1], [0.56 * rbh, ub1 + 7.0], [0.0, ub1 + 7.0]]));
    m.add(k::bolt_ring("cover_nut", mt.hw, P.call(tc0 + tcv), A, 1.74 * rcv, q.nb, q.bm, true, 0.5));
    m.add(k::bolt_ring("bearing_cover_bolt", mt.hw, P.call(tend), A, 1.62 * rbh + 10.0, if q.ri > 110.0 { 6 } else { 4 }, 8.0, false, 0.5));
    // ribs of the lantern, top and both sides
    let i = 0;
    for dg in [90.0, 210.0, 330.0] { let d = [0.0, k::rad(dg).cos(), k::rad(dg).sin()]; let u = P.call(tc0 + tcv + 0.5 * lant);
        m.add(tube(`lantern_rib${i}`, mt.body, [vadd(P.call(tc0 + tcv - 1.0), vmul(d, 0.8 * rcv)), vadd(P.call(tc0 + ub0 + 2.0), vmul(d, rbh + 6.0))], 0.06 * q.ri + 3.0)); i += 1; }
    m.add(rod("pump_shaft", mt.shaft, P.call(tend - 1.0), P.call(q.a + q.f), q.sh / 2.0));
    // support foot of the bracket
    let wsf = 1.7 * rbh;
    m.add(k::block("bracket_leg", mt.body, [xs + dx * (tsf - 8.0), -wsf / 2.0, zb + 8.0], [xs + dx * (tsf + 8.0), wsf / 2.0, zc - 0.3 * rbh], 3.0, 1.5));
    m.add(k::block("bracket_foot", mt.body, [xs + dx * (tsf - 34.0), -wsf / 2.0 - 36.0, zb], [xs + dx * (tsf + 34.0), wsf / 2.0 + 36.0, zb + 12.0], 5.0, 2.0));
    for sy in [-1.0, 1.0] { m.add(k::bolt(`bracket_bolt${if sy < 0.0 { 0 } else { 1 }}`, mt.hw, [xs + dx * tsf, sy * (wsf / 2.0 + 18.0), zb + 12.0], Z, 12.0)); }
    // oiler, breather, name plate on a pad
    let um = tc0 + 0.5 * (ub0 + ub1); let ul = ub1 - ub0;
    let ox = xs + dx * (um - 0.22 * ul); let oy = -rbh - 24.0; let oz = zc - 0.3 * rbh;
    m.add(rod("oiler_stem", mt.brass, [ox, -0.9 * rbh, oz], [ox, oy, oz], 5.0));
    m.add(c::hexnut("oiler_base", mt.brass, [ox, oy, oz - 9.0], Z, 19.0, 0.0, 16.0));
    m.add(lathe("oiler_glass", mt.glass, [ox, oy, oz + 6.5], Z, [[0.0, 0.0], [12.0, 0.0], [15.0, 6.0], [15.0, 30.0], [9.0, 40.0], [0.0, 40.0]]));
    m.add(k::plug("breather", mt.hw, [xs + dx * um, 0.0, zc + rbh - 1.5], Z, 12.0));
    m.add(lathe("breather_cap", mt.hw, [xs + dx * um, 0.0, zc + rbh + 7.0], Z, [[0.0, 0.0], [5.0, 0.0], [5.0, 8.0], [9.0, 8.0], [9.0, 16.0], [0.0, 16.0]]));
    let px = xs + dx * (um + 0.2 * ul); let pw = k::lo(0.42 * ul, 80.0); let pp = 0.5 * pw;
    m.add(k::block("plate_pad", mt.body, [px - pw / 2.0 - 5.0, -rbh - 3.0, zc - pp / 2.0 - 5.0], [px + pw / 2.0 + 5.0, -rbh + 0.3 * rbh, zc + pp / 2.0 + 5.0], 3.0, 1.0));
    m.add(k::plate("pump_plate", [px, -rbh - 3.0, zc], F, pw, pp, mt));

    // ---- spacer coupling and its guard
    let sh = q.sh; let lh = 1.1 * sh; let cr = 1.9 * sh;
    m.add(lathe("coupling", mt.shaft, P.call(q.a + q.f - lh), A, [[0.0, 0.0], [0.95 * sh, 0.0], [0.95 * sh, lh - 10.0], [cr, lh - 10.0], [cr, lh + 3.0], [0.9 * sh, lh + 3.0], [0.9 * sh, lh + q.gap - 3.0], [cr, lh + q.gap - 3.0],
        [cr, lh + q.gap + 10.0], [0.95 * sh, lh + q.gap + 10.0], [0.95 * sh, 2.0 * lh + q.gap], [0.0, 2.0 * lh + q.gap]]));
    for e in [[lh + 3.5, 0], [lh + q.gap - 9.5, 1]] { m.add(lathe(`coupling_element${e[1]}`, mt.rubber, P.call(q.a + q.f - lh), A, [[0.95 * sh, e[0]], [cr + 2.0, e[0]], [cr + 2.0, e[0] + 6.0], [0.95 * sh, e[0] + 6.0]])); }
    let tg0 = tend + 14.0; let tg1 = q.tM - 0.1 * q.H - 8.0; let rg = cr + 24.0; let gt = 3.0;
    let arch = |r, zlow, t0, t1| { let o = [[-r, zlow - zc]]; for i in 0..25 { let an = PI() * (1.0 - i.to_float() / 24.0); o.push([r * an.cos(), r * an.sin()]); } o.push([r, zlow - zc]); k::xloft("guard", mt.accent, [[o, xs + dx * t0], [o, xs + dx * t1]]).moved([0.0, 0.0, zc]) };
    let cutters = [arch.call(rg - gt, zb - 5.0, tg0 - 5.0, tg1 + 5.0)];
    let ns = ((tg1 - tg0 - 30.0) / 34.0).to_int();
    for i in 0..ns { let t = tg0 + 0.5 * (tg1 - tg0) + (i.to_float() - (ns - 1).to_float() / 2.0) * 34.0;
        cutters.push(k::block("slot", mt.accent, [xs + dx * t - 6.0, -rg - 10.0, zc - 0.5 * rg], [xs + dx * t + 6.0, rg + 10.0, zc + 0.35 * rg], 5.5, 0.0)); }
    m.add(cut(arch.call(rg, zb, tg0, tg1), cutters));
    i = 0;
    for sy in [-1.0, 1.0] {
        m.add(k::block(`guard_foot${i}`, mt.accent, [xs + dx * tg0, sy * (rg - 1.0), zb], [xs + dx * tg1, sy * (rg + 30.0), zb + gt], 2.0, 0.0));
        for t in [tg0 + 18.0, tg1 - 18.0] { m.add(k::bolt(`guard_bolt${i}`, mt.hw, [xs + dx * t, sy * (rg + 15.0), zb + gt], Z, 8.0)); i += 1; }
    }

    // ---- the motor on its risers
    let mo = k::motor("motor", P.call(q.tM), A, fr, fins, gland, mt);
    m.add(mo.parts);
    m.port("power", mo.power[0], mo.power[1], #{ kind: "cable", size: fr.cable });
    i = 0;
    for sy in [-1.0, 1.0] { m.add(k::block(`motor_riser${i}`, mt.base, [xs + dx * (q.tM + mo.feet[0] - 8.0), sy * 0.52 * q.H, zb], [xs + dx * (q.tM + mo.feet[1] + 8.0), sy * 1.04 * q.H, zc - q.H], 3.0, 1.5)); i += 1; }

    m.report("class", q.name);
    m.report("design", #{ motor: if dx > 0.0 { "right" } else { "left" }, discharge: if tang { "tangential" } else { "centreline" }, base: if channel { "channel" } else { "folded" }, plinth: ph, fins: fins, gland: gland, motor_kw: fr.kw, used: [q.len, q.dep, zc + q.h2] });
    m
}
