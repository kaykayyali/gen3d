// A motor-driven centrifugal pump set of about 1910: a snail casing with its cover and stuffing box, suction along the shaft,
// discharge up, a pedestal bearing, a flanged coupling and an open-frame motor, all on one cast baseplate on a plinth.
// The shaft lies along x, the pump end is -x, the floor is z = 0, the front (gauge, nameplate) is -y. The box is never
// filled by stretching: the set is as big as the tightest of the box's three sizes lets it be.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a centrifugal pump set of about 1910: snail casing, pedestal bearing, coupling and open-frame motor on a cast baseplate",
       fits: #{ kind: "machine", min: [1000, 550, 800], max: [1800, 1000, 1500], clear: 800, styles: ["industrial", "old works"], ports: ["in", "out", "power"] },
       units: "mm",
       fields: #{ box: "[width, depth, height] (1200, 700, 1200)", plinth: "height of the concrete under the baseplate (100)", paint: "(oxblood)", trim: "cocks, gland, plates (brass)" },
       example: #{ box: [1200, 700, 1200] } }
}
// the snail round the shaft, [across, up]: from the tongue it grows from R0 to R1; the gap back to the tongue is the root of the discharge
fn snail(R0, R1, k) {
    let o = []; let n_ = arc_steps(48, R1, 360.0);
    for i in 0..n_ { let q = 360.0 * i.to_float() / n_.to_float(); let r = if q >= 100.0 { R0 + (R1 - R0) * (q - 100.0) / 260.0 } else { R1 - (R1 - R0) * (q / 100.0).sqrt() * 0.6 - (R1 - R0) * 0.4 * q / 100.0 };
        let a = q * PI() / 180.0; o.push([k * r * a.sin(), -k * r * a.cos()]); }
    o
}
fn make(s) {
    n::fields(s, ["box", "plinth", "paint", "trim"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0]; let B = [-1.0, 0.0, 0.0];
    let b = n::opt(s, "box", [1200.0, 700.0, 1200.0]).map(|x| num(x)); let w = b[0]; let d = b[1]; let h = b[2]; let ph = n::opt(s, "plinth", 100.0);
    if w < 1000.0 || d < 550.0 || h < 800.0 { throw `the box ${b} is too small for a pump set: it takes 1000 x 550 x 800`; }
    let ox = n::paint(n::opt(s, "paint", "oxblood")); let tr = n::paint(n::opt(s, "trim", "brass")); let bs = n::bright(); let ir = n::iron(); let m = model();
    // ---- one measure, R: the casing's largest radius
    let bh = 60.0;                                                           // the baseplate
    let R = n::lo(n::lo((h - ph - bh - 60.0) / 2.95, (d - 150.0) / 2.3), (w - 120.0) / 6.1); let R0 = 0.72 * R;
    let dr = 0.86 * R; let dl = 2.15 * dr; let a = R + 18.0; let za = ph + bh + a;   // motor radius, length; shaft above the baseplate; shaft above the floor
    let bv = 0.62 * R; let sn = 0.75 * R; let pz = 0.95 * R; let cz = 0.55 * R;      // casing width, suction neck, room for the pedestal, for the coupling
    let L = sn + bv + pz + cz + dl + 0.24 * dr; let x0 = -L / 2.0;                    // x0: the suction flange's face
    let xc = x0 + sn + bv / 2.0; let xp = xc + bv / 2.0 + 0.55 * pz; let xk = xc + bv / 2.0 + pz + cz / 2.0; let xm = xc + bv / 2.0 + pz + cz + dl / 2.0;
    let dns = if R < 150.0 { 65.0 } else if R < 190.0 { 80.0 } else if R < 240.0 { 100.0 } else { 125.0 }; let dnd = if dns < 70.0 { 50.0 } else if dns < 90.0 { 65.0 } else if dns < 110.0 { 80.0 } else { 100.0 };
    let rs = 0.55 * dns; let rd = 0.55 * dnd;
    // ---- plinth and baseplate
    let bl = L - sn + 70.0; let bx = x0 + sn - 30.0 + bl / 2.0; let bw = n::lo(d - 110.0, 2.0 * dr + 150.0);
    m.place("plinth", gen("foundation_block", #{ size: [bl + 90.0, bw + 90.0, ph], pits: [] }).moved([bx, 0.0, 0.0]));
    m.add(n::cast("baseplate", ir, [bx, 0.0, ph + bh / 2.0], bl, bw, bh, 10.0));
    m.add(n::cast("baseplate_rim", ir, [bx, 0.0, ph + 9.0], bl + 44.0, bw + 44.0, 18.0, 5.0));
    let k = 0; for ex in [-0.42, 0.0, 0.42] { for ey in [-1.0, 1.0] { k += 1; m.add(n::stud(`holding_bolt${k}`, bs, [bx + ex * bl, ey * (bw / 2.0 + 11.0), ph + 18.0], Z, 30.0, 16.0)); } }
    // ---- the casing: snail, cover with its nuts, suction neck and flange, discharge neck and flange
    let C = [xc, 0.0, za];
    m.add(loft("casing", ox, [[snail(R0, R, 0.86), -bv / 2.0], [snail(R0, R, 1.0), -bv / 2.0 + 0.16 * bv], [snail(R0, R, 1.0), bv / 2.0 - 0.16 * bv], [snail(R0, R, 0.86), bv / 2.0]]).turned([0.0, 0.0, 0.0], Y, 90.0).moved(C));
    let yn = -(R - rd - 10.0); let zt = za + R + 0.62 * R;                         // the discharge rises at the front, tangent to the snail
    m.add(lathe("discharge_neck", ox, [xc, yn, za], Z, [[0.0, 0.0], [rd + 12.0, 0.0], [rd + 12.0, zt - za - 30.0], [0.0, zt - za - 30.0]], 20));
    m.add(n::flange("discharge_flange", ox, [xc, yn, zt], Z, rd, 4)); m.port("out", [xc, yn, zt], Z, #{ kind: "flange", size: dnd });
    m.add(lathe("cover", ox, [xc - bv / 2.0, 0.0, za], B, [[0.0, 0.0], [0.78 * R0, 0.0], [0.78 * R0, 14.0], [0.5 * R0, 20.0], [rs + 16.0, 0.3 * sn], [rs + 10.0, sn - 20.0], [0.0, sn - 20.0]], 28));
    m.add(n::ring("cover_nut", bs, [xc - bv / 2.0 - 14.0, 0.0, za], B, 0.68 * R0, 10, 0.1 * R0 + 8.0, 0.05 * R0 + 5.0));
    m.add(n::flange("suction_flange", ox, [x0, 0.0, za], B, rs, if dns < 90.0 { 4 } else { 8 })); m.port("in", [x0, 0.0, za], B, #{ kind: "flange", size: dns });
    m.add(lathe("stuffing_box", ox, [xc + bv / 2.0 - 3.0, 0.0, za], X, [[0.0, 0.0], [0.6 * R0, 0.0], [0.6 * R0, 15.0], [0.3 * R0, 25.0], [0.24 * R0, 0.32 * pz + 3.0], [0.0, 0.32 * pz + 3.0]], 20));
    m.add(lathe("gland", tr, [xc + bv / 2.0 + 0.32 * pz - 2.0, 0.0, za], X, [[0.0, 0.0], [0.3 * R0, 0.0], [0.3 * R0, 10.0], [0.17 * R0, 14.0], [0.17 * R0, 26.0], [0.0, 26.0]], 16));
    for g in [-1.0, 1.0] { m.add(n::stud(`gland_stud${g}`, bs, [xc + bv / 2.0 + 0.32 * pz + 8.0, g * 0.235 * R0, za], X, 0.07 * R0 + 8.0, 6.0)); }
    // feet of the casing: two cast webs down to the baseplate
    for g in [-1.0, 1.0] { m.add(loft(`casing_foot${g}`, ox, [[[[-0.2 * bv, -22.0], [0.2 * bv, -22.0], [0.2 * bv, 22.0], [-0.2 * bv, 22.0]], 0.0], [[[-0.2 * bv, -16.0], [0.2 * bv, -16.0], [0.2 * bv, 16.0], [-0.2 * bv, 16.0]], a - 0.75 * R0], [[[-0.2 * bv, -16.0 - g * 0.3 * R0], [0.2 * bv, -16.0 - g * 0.3 * R0], [0.2 * bv, 16.0 - g * 0.3 * R0], [-0.2 * bv, 16.0 - g * 0.3 * R0]], a - 0.3 * R0]]).moved([xc, g * 0.62 * R0, ph + bh]));
        m.add(n::cast(`casing_pad${g}`, ox, [xc, g * 0.62 * R0, ph + bh + 9.0], 0.75 * bv, 0.42 * R0, 18.0, 4.0));
        for e in [-1.0, 1.0] { m.add(n::hex(`casing_bolt${g}_${e}`, bs, [xc + e * 0.27 * bv, g * 0.62 * R0 + g * 0.13 * R0, ph + bh + 18.0], Z, 24.0, 12.0)); } }
    // small things on the casing: priming cup with its cock, air cock, drain plug, gauge on the discharge, nameplate
    let pt = [xc, 0.0, za + R0 + (R - R0) * 0.3 - 8.0];
    m.add(rod("priming_stem", tr, pt, n::at(pt, Z, 46.0), 9.0, 10)); m.add(rod("priming_cock", tr, n::at(pt, Z, 20.0), vadd(n::at(pt, Z, 20.0), [0.0, -40.0, 0.0]), 6.5, 10));
    m.add(lathe("priming_cup", tr, n::at(pt, Z, 44.0), Z, [[0.0, 0.0], [10.0, 0.0], [34.0, 30.0], [34.0, 36.0], [29.0, 36.0], [8.0, 8.0], [0.0, 8.0]], 16));
    m.add(n::hex("drain_plug", tr, [xc, 0.0, za - R + 4.0], [0.0, 0.0, -1.0], 26.0, 14.0));
    let gp = [xc, yn - rd - 12.0, zt - 0.2 * R];
    m.add(rod("gauge_stem", tr, vadd(gp, [0.0, 4.0, 0.0]), vadd(gp, [0.0, -34.0, 0.0]), 6.0, 10)); m.add(rod("gauge_riser", tr, vadd(gp, [0.0, -30.0, -4.0]), vadd(gp, [0.0, -30.0, 46.0]), 6.0, 10));
    m.add(n::gauge("gauge", vadd(gp, [0.0, -30.0, 46.0 + 0.11 * R + 10.0]), F, 0.11 * R + 12.0));
    m.add(c::bar("nameplate", tr, [bx - 0.12 * bl, -bw / 2.0 - 1.0, ph + bh / 2.0 + 6.0], X, F, 0.62 * R, 30.0, 4.0));
    // ---- shaft, pedestal bearing, coupling, motor
    m.add(rod("pump_shaft", bs, [xc, 0.0, za], [xk, 0.0, za], 0.105 * R, 14));
    m.place("pedestal", gen("pedestal_bearing", #{ axis: a, shell: 0.27 * R, length: 0.5 * pz }).moved([xp, 0.0, ph + bh]));
    m.place("coupling", gen("shaft_coupling", #{ radius: 0.42 * dr, bolts: 6 }).moved([xk, 0.0, za]));
    m.place("motor", gen("dynamo", #{ radius: dr, length: dl, axis: a, shaft: cz / 2.0 + 10.0, paint: n::opt(s, "paint", "oxblood") }).moved([xm, 0.0, za]));
    let q = dr / 245.0; m.port("power", [xm + 85.0 * q - 3.0 + 32.0 * q, 0.61 * dr, za + 0.85 * dr - 30.0 * q + 55.0 * q], X, #{ kind: "cable", size: 20.0 });
    m.report("design", #{ casing_radius: R, suction: dns, discharge: dnd, shaft_height: za, used: [L, bw + 90.0, zt] });
    m
}
