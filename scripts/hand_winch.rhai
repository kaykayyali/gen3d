// A hand crab winch: two cast A cheeks on a base frame, a rope drum with flanges and wound wire rope, a spur wheel on the drum driven by a pinion on the crank shaft, two crank handles with bone grips, a ratchet wheel with its pawl, tie rods with nuts. Stands on z = 0; the drum is along x; the cranks are at both ends.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ makes: "a hand crab winch: cheeks, drum with rope, gear, pawl, two cranks",
       units: "mm",
       fields: #{ width: "between the cheeks (420)", drum: "radius of the drum (90)", height: "of the drum shaft (330)", wraps: "turns of rope on the drum (9)", paint: "of the cheeks (oxblood)" },
       example: #{ width: 420, drum: 90 } }
}
fn make(s) {
    n::fields(s, ["width", "drum", "height", "wraps", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let w = n::opt(s, "width", 420.0); let rd = n::opt(s, "drum", 90.0); let zd = n::opt(s, "height", 330.0); let wraps = n::opt(s, "wraps", 9.0).to_int(); let ox = n::paint(n::opt(s, "paint", "oxblood")); let st = n::steel(); let bs = n::bright();
    let zc = zd + 2.1 * rd; let yc = -1.5 * rd; let rw = 1.9 * rd; let rp = 0.55 * rd; let t = 22.0;
    for sgn in [-1.0, 1.0] { let x = sgn * (w / 2.0 + t / 2.0); let nm = if sgn < 0.0 { "l" } else { "r" };
        m.add(n::crate(`cheek_foot_${nm}`, ox, [x, 0.0, 12.0], t + 50.0, 5.2 * rd, 24.0));
        m.add(c::bar(`cheek_front_${nm}`, ox, [x, (yc - 2.3 * rd) / 2.0, (zc + 20.0) / 2.0], n::unit([0.0, yc + 2.3 * rd, zc - 20.0]), [sgn, 0.0, 0.0], n::dist([0.0, -2.3 * rd, 20.0], [0.0, yc, zc]) + 40.0, 60.0, t));
        m.add(c::bar(`cheek_back_${nm}`, ox, [x, (yc + 2.3 * rd) / 2.0, (zc + 20.0) / 2.0], n::unit([0.0, yc - 2.3 * rd, zc - 20.0]), [sgn, 0.0, 0.0], n::dist([0.0, 2.3 * rd, 20.0], [0.0, yc, zc]) + 40.0, 60.0, t));
        m.add(n::drum(`drum_boss_${nm}`, ox, [x - t / 2.0 - 4.0, 0.0, zd], X, 0.5 * rd, 0.0, t + 8.0, 12));
        m.add(n::drum(`crank_boss_${nm}`, ox, [x - t / 2.0 - 4.0, yc, zc], X, 0.42 * rd, 0.0, t + 8.0, 12));
        for y in [-2.2 * rd, 2.2 * rd] { m.add(n::hex(`foot_bolt_${nm}${y}`, bs, [x + sgn * 22.0, y, 24.0], Z, 27.0, 13.0)); }
        // crank: arm and grip, one up, one down
        let xa = sgn * (w / 2.0 + t + 40.0); let up = sgn * 0.9 * rw;
        m.add(c::bar(`crank_arm_${nm}`, st, [xa, yc, zc + up / 2.0], Z, [sgn, 0.0, 0.0], n::hi(up, -up) + 40.0, 36.0, 14.0));
        m.add(rod(`crank_grip_${nm}`, n::bone(), [xa, yc, zc + up], [xa + sgn * 130.0, yc, zc + up], 16.0, 8)); }
    for q in [[-2.2 * rd, 30.0, "a"], [2.2 * rd, 30.0, "b"], [0.5 * (yc + 2.3 * rd), 0.5 * (zc + 20.0), "c"]] {
        m.add(rod(`tie_${q[2]}`, bs, [-w / 2.0 - t - 14.0, q[0], q[1]], [w / 2.0 + t + 14.0, q[0], q[1]], 9.0, 6));
        for sgn in [-1.0, 1.0] { m.add(n::hex(`tie_nut_${q[2]}${sgn}`, bs, [sgn * (w / 2.0 + t), q[0], q[1]], [sgn, 0.0, 0.0], 27.0, 13.0)); } }
    m.add(rod("drum_shaft", bs, [-w / 2.0 - t - 10.0, 0.0, zd], [w / 2.0 + t + 10.0, 0.0, zd], 0.22 * rd, 10));
    let dl = w - 110.0; let x0 = -w / 2.0 + 20.0;
    m.add(lathe("drum", st, [x0, 0.0, zd], X, [[0.0, 0.0], [1.6 * rd, 0.0], [1.6 * rd, 12.0], [rd, 16.0], [rd, dl - 16.0], [1.6 * rd, dl - 12.0], [1.6 * rd, dl], [0.0, dl]], 24));
    let p = []; let per = 8; let rr = rd + 7.0; let span = n::lo(wraps.to_float() * 15.0, dl - 60.0);
    for i in 0..(wraps * per + 1) { let a = 2.0 * PI() * i.to_float() / per.to_float(); p.push([x0 + 30.0 + span * i.to_float() / (wraps * per).to_float(), rr * a.cos(), zd + rr * a.sin()]); }
    let e = p[p.len() - 1]; p.push([e[0], e[1] + 1.0, e[2] - 0.0]); p.push([e[0], rr, zd - 2.6 * rd]);
    m.add(tube("rope", n::galv(), p, 6.5, 5));
    // gear: spur wheel on the drum, pinion on the crank shaft, both with teeth as a toothed rim
    let xg = w / 2.0 - 60.0;
    m.add(n::drum("spur_wheel", st, [xg, 0.0, zd], X, rw - 10.0, 0.0, 34.0, 28));
    m.add(n::ring("spur_teeth", st, [xg, 0.0, zd], X, rw - 4.0, 28, 16.0, 34.0));
    m.add(rod("crank_shaft", bs, [-w / 2.0 - t - 54.0, yc, zc], [w / 2.0 + t + 54.0, yc, zc], 0.2 * rd, 10));
    m.add(n::drum("pinion", st, [xg - 4.0, yc, zc], X, rp, 0.0, 42.0, 12));
    m.add(n::drum("ratchet", st, [-w / 2.0 + 24.0, yc, zc], X, 0.6 * rd, 0.0, 16.0, 10));
    m.add(c::bar("pawl", bs, [-w / 2.0 + 32.0, yc + 0.75 * rd, zc + 0.5 * rd], n::unit([0.0, -0.6, -0.5]), X, 0.9 * rd, 16.0, 12.0));
    m.add(rod("pawl_pin", bs, [-w / 2.0 - 4.0, yc + 1.05 * rd, zc + 0.75 * rd], [-w / 2.0 + 44.0, yc + 1.05 * rd, zc + 0.75 * rd], 6.0, 6));
    m
}
