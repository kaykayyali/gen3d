// A generating set of about 1930, put together from part generators: foundation_block with a flywheel pit, bed_frame on spring_mounts, crankcase, engine_cylinders with valve gear, camshaft_housing with fuel pump, flyball_governor, lubricator, flywheel, pedestal_bearing, shaft_coupling, dynamo, silencer, day_tank; this file adds what joins them: crankshaft, manifold, fuel, oil and water pipes. Crankshaft along x: flywheel at -x, dynamo at +x; working side -y. Ports: in and out (cooling water, both look to -x behind the flywheel), flue (top of the silencer), power (the dynamo).
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "an old oil-engine generating set on a sprung bed and a concrete block",
       fits: #{ kind: "machine", min: [2300, 1200, 1900], max: [3200, 1600, 2400], clear: 900, styles: ["industrial", "old works"], ports: ["in", "out", "power", "flue"] },
       units: "mm",
       fields: #{ box: "[length along the shaft, depth, height: the silencer ends there] (2400, 1300, 2150)", cylinders: "2 or 3 (2)", flywheel: "radius (640)", flue: "[x, y] of the silencer and its flue ([0, 490])" },
       example: #{ box: [2400, 1300, 2150] } }
}
fn make(s) {
    n::fields(s, ["box", "cylinders", "flywheel", "flue"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let bx = n::opt(s, "box", [2400.0, 1300.0, 2150.0]); let w = num(bx[0]); let d = num(bx[1]); let ztop = num(bx[2]); let nc = n::opt(s, "cylinders", 2.0).to_int(); let R = n::opt(s, "flywheel", 640.0);
    let fl = n::opt(s, "flue", [0.0, 490.0]); let sx = num(fl[0]); let sy = num(fl[1]);
    let ox = n::oxblood(); let st = n::steel(); let ir = n::iron(); let br = n::brass(); let cu = n::copper(); let bs = n::bright();
    let pitch = 430.0; let cl = pitch * nc.to_float(); let cd = 500.0; let xf = -cl / 2.0 - 130.0; let xb = xf - 340.0; let bh = 350.0;
    // foundation, bed
    m.place("block", gen("foundation_block", #{ size: [w - 40.0, n::lo(d - 60.0, 1000.0), bh], pits: [[xf, 0.0, 260.0, 0.66 * R, R - 400.0]] }));
    let xd = cl / 2.0 + 230.0; let dl = 470.0; let b0 = xb - 150.0; let b1 = xd + dl + 30.0; let bl = b1 - b0; let bc = (b0 + b1) / 2.0;
    m.place("bed", gen("bed_frame", #{ length: bl, plates: [[xb - bc, 300.0], [-bc, cl + 40.0], [xd + dl / 2.0 - bc, dl + 50.0]], mounts: [-bl / 2.0 + 60.0, -bl / 6.0, bl / 6.0, bl / 2.0 - 60.0] }).moved([bc, 0.0, bh]));
    let zt = bh + 210.0; let za = zt + 250.0; let zc = zt + 450.0;
    // engine: crankcase, cylinders, camshaft housing
    let xs = []; for i in 0..nc { xs.push(-cl / 2.0 + pitch * (i.to_float() + 0.5)); }
    m.place("crankcase", gen("crankcase", #{ length: cl, depth: cd, cylinders: xs }).moved([0.0, 0.0, zt]));
    let hc = 430.0; let hh = 115.0; let zh = zc + hc; let zr = zh + hh; let k = 0;
    m.place("camshaft", gen("camshaft_housing", #{ length: cl - 100.0, plungers: xs.map(|x| x * 0.28) }).moved([0.0, -cd / 2.0 + 5.0, zc - 150.0]));
    for x in xs { k += 1;
        m.place(`cylinder${k}`, gen("engine_cylinder", #{ height: hc, head: hh, rods: 20.0, rod_y: -cd / 2.0 + 60.0 }).moved([x, 0.0, zc]));
        // fuel: from this cylinder's plunger up the working face to the injector
        m.add(tube(`fuel_pipe${k}`, cu, [[x * 0.28, -cd / 2.0 - 57.0, zc + 132.0], [x * 0.28, -cd / 2.0 - 57.0, zc + 170.0], [x * 0.6, -202.0, zc + 170.0], [x * 0.6, -202.0, zr + 40.0], [x * 0.6, -60.0, zr + 125.0], [x, 0.0, zr + 125.0], [x, 0.0, zr + 100.0]], 4.0, 5)); }
    // governor and its rod to the fuel pump; lubricator and two oil lines; oil gauge
    let gx = cl / 2.0 - 100.0; let gy = -cd / 2.0 - 60.0; let gz = zc - 22.0;
    m.place("governor", gen("flyball_governor", #{ height: 250.0 }).moved([gx, gy, gz]));
    m.add(rod("governor_rod", bs, [gx - 20.0, gy, gz + 60.0], [110.0, gy, zc + 40.0], 4.5, 5));
    let lx = -cl / 2.0 + 100.0; let ly = -cd / 2.0 - 70.0; let lz = zc - 10.0;
    m.place("lubricator", gen("lubricator", #{ feeds: 4 }).moved([lx, ly, lz]));
    m.add(tube("oil_line1", cu, [[lx - 56.0, ly, lz + 158.0], [lx - 56.0, ly, lz + 185.0], [lx - 56.0, -170.0, lz + 185.0], [xs[0] - 85.0, -170.0, lz + 185.0], [xs[0] - 85.0, -170.0, zc + 250.0], [xs[0] - 85.0, -120.0, zc + 250.0]], 3.0, 4));
    m.add(tube("oil_line2", cu, [[lx + 56.0, ly, lz + 158.0], [lx + 56.0, ly, lz + 172.0], [lx + 56.0, -cd / 2.0 + 20.0, lz + 172.0], [lx + 56.0, -cd / 2.0 + 20.0, zc + 6.0], [xs[nc - 1] - 85.0, -cd / 2.0 + 20.0, zc + 6.0], [xs[nc - 1] - 85.0, -170.0, zc + 6.0], [xs[nc - 1] - 85.0, -170.0, zc + 250.0], [xs[nc - 1] - 85.0, -128.0, zc + 250.0]], 3.0, 4));
    m.add(n::gauge("oil_gauge", [-90.0, -cd / 2.0 - 122.0, zc + 30.0], F, 42.0));
    m.add(rod("oil_gauge_stem", cu, [-90.0, -cd / 2.0 - 112.0, zc - 20.0], [-90.0, -cd / 2.0 - 112.0, zc + 0.0], 5.0, 5));
    // exhaust: manifold along the back, a pipe to the silencer, the silencer up to the flue
    let ym = 330.0; let zm = zh + 55.0;
    for q in [[xs[0] - 35.0, -1.0], [xs[nc - 1] + 175.0, 1.0]] { m.add(n::band(`manifold_end${q[1]}`, ir, [q[0] - 7.0, ym, zm], X, 0.0, 78.0, 0.0, 14.0, 14)); m.add(n::ring(`manifold_end_bolt${q[1]}`, n::bright(), [q[0] + q[1] * 7.0, ym, zm], [q[1], 0.0, 0.0], 66.0, 6, 16.0, 7.0)); }
    m.add(rod("manifold", ir, [xs[0] - 35.0, ym, zm], [xs[nc - 1] + 175.0, ym, zm], 62.0, 14));
    let ex = n::lo(n::hi(sx, xs[0]), xs[nc - 1] + 120.0); let eb = n::lo(78.0, (sy - ym).abs() / 2.05);
    if (sy - ym).abs() > 120.0 && (sx - ex).abs() < 1.0 { m.add(tube("exhaust_riser", ir, c::elbows([[ex, ym, zm], [ex, ym, zm + 170.0], [sx, sy, zm + 170.0], [sx, sy, zm + 262.0]], eb).path, 52.0, 14)); }
    else { m.add(tube("exhaust_riser", ir, [[ex, ym, zm], [ex, ym, zm + 120.0], [sx, sy, zm + 190.0], [sx, sy, zm + 262.0]], 52.0, 14)); }
    m.add(n::band("exhaust_riser_collar", ir, [ex, ym, zm + 58.0], Z, 0.0, 70.0, 0.0, 14.0, 14));
    let zq = zm + 250.0;
    m.place("silencer", gen("silencer", #{ length: ztop - zq }).moved([sx, sy, zq]));
    for sgn in [-1.0, 1.0] { m.add(rod(`silencer_stay${sgn}`, st, [sx + sgn * 120.0, sy - 40.0, zq + 0.5 * (ztop - zq)], [sx + sgn * 215.0, 140.0, zh + 20.0], 9.0, 6)); }
    m.port("flue", [sx, sy, ztop], Z, #{ kind: "flue", size: 200.0 });
    // cooling water (thermosiphon, to a tank beyond the flywheel): collector above the heads, rail at the jackets; both run back past
    // the flywheel at y = wy and end in flanges that look to -x
    let zw = zr + 180.0; let yw = 200.0; let wy = R + 120.0; let wx = xf + 130.0; let dn = 40.0; let rw = 24.15; let fl = n::flange_len(rw);
    let po = [wx, wy, zw]; let pin = [wx, wy, zc - 20.0]; let xr = xs[0] - 115.0;
    m.add(tube("water_collector", cu, [[xs[nc - 1] + 115.0, yw, zw], [xr, yw, zw], [xr, wy, zw], [wx + fl - 4.0, wy, zw]], 20.0, 10));
    m.add(n::flange("water_out_flange", br, po, [-1.0, 0.0, 0.0], rw, 4)); m.port("out", po, [-1.0, 0.0, 0.0], #{ kind: "flange", size: dn });
    m.add(tube("water_in_rail", cu, [[xs[nc - 1], 250.0, zc - 20.0], [xr, 250.0, zc - 20.0], [xr, wy, zc - 20.0], [wx + fl - 4.0, wy, zc - 20.0]], 20.0, 10));
    m.add(n::flange("water_in_flange", br, pin, [-1.0, 0.0, 0.0], rw, 4)); m.port("in", pin, [-1.0, 0.0, 0.0], #{ kind: "flange", size: dn });
    for q in [[zw, "out"], [zc - 20.0, "in"]] { m.add(rod(`water_stay_${q[1]}`, st, [xr, 520.0, q[0] - 20.0], [xr, 520.0, zt + 10.0], 9.0, 6)); }
    // the running gear: crankshaft, flywheel, outboard bearing, coupling, dynamo
    m.add(rod("crankshaft", bs, [xb - 110.0, 0.0, za], [cl / 2.0 + 150.0, 0.0, za], 45.0, 14));
    m.place("flywheel", gen("flywheel", #{ radius: R }).moved([xf, 0.0, za]));
    m.place("pedestal", gen("pedestal_bearing", #{ axis: 250.0 }).moved([xb, 0.0, zt]));
    m.add(n::oilcup("main_oilcup", [-cl / 2.0, 0.0, za + 106.0], 16.0));
    m.place("coupling", gen("shaft_coupling", #{ radius: 150.0 }).moved([cl / 2.0 + 157.0, 0.0, za]));
    m.place("dynamo", gen("dynamo", #{ radius: 245.0, length: dl, axis: 250.0 }).moved([xd + dl / 2.0, 0.0, za]));
    m.port("power", [xd + dl / 2.0 + 114.0, 149.45, za + 233.25], X, #{ kind: "cable", size: 20.0 });
    // fuel: the day tank on its column at the working side of the dynamo, and the line to the fuel pump
    let fx = xd + 130.0; let fy = -400.0; let fz = 1210.0;
    m.place("day_tank", gen("day_tank", #{ height: fz }).moved([fx, fy, bh]));
    let ck = [fx - 152.0, fy, bh + fz - 112.0 - 46.0];
    m.add(tube("fuel_line", cu, [ck, [ck[0], fy, zc + 40.0], [ck[0], -cd / 2.0 - 57.0, zc + 40.0], [108.0, -cd / 2.0 - 57.0, zc + 40.0]], 4.5, 5));
    m
}
