// PROTOTYPE filler, not a finished generator: a motor and pump on a base, with a handwheel (another generator) and two pipe ports.
import "_proto" as pr;
import "_conn" as c;
fn help() {
    #{ makes: "PROTOTYPE: a pump set that fits a box",
       fits: #{ kind: "machine", min: [800, 500, 700], max: [1600, 900, 1400], clear: 800, styles: ["industrial"], ports: ["in", "out", "power"] },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number, another pump" },
       example: #{ box: [1200, 700, 1200], seed: 3 } }
}
fn make(s) {
    let a = pr::ask(s);
    let pi = (dice(a.seed, 1) * 5.0).to_int() % 5;
    let paint = mat(`M_Pump_Paint_${pi}`, pr::paints()[pi], 0.1, 0.55, "enamel");
    let steel = fitting();
    let dark = mat("M_Pump_Dark", [0.07, 0.07, 0.08], 0.3, 0.6, "enamel");
    let flip = if dice(a.seed, 2) < 0.5 { 1.0 } else { -1.0 };
    let base_h = 90.0;
    let r = pr::lo(0.36 * a.d, pr::lo(0.3 * (a.h - base_h), 0.16 * a.w));
    let zc = base_h + 1.25 * r;
    let m = model();
    m.add(slab("base", dark, 0.96 * a.w, 0.9 * a.d, base_h, 20.0, 6.0));
    // motor along x, with fins
    let x0 = -0.44 * a.w * flip; let ml = 0.42 * a.w;
    let ax = [flip, 0.0, 0.0];
    let fins = 4 + (dice(a.seed, 3) * 5.0).to_int();
    let o = [[0.0, 0.0], [0.75 * r, 0.0], [0.92 * r, 0.06 * ml]];
    for k in 0..fins { let t = 0.1 + 0.8 * k / fins; let u = 0.8 / fins; o.push([0.92 * r, t * ml]); o.push([r, (t + 0.15 * u) * ml]); o.push([r, (t + 0.6 * u) * ml]); o.push([0.92 * r, (t + 0.75 * u) * ml]); }
    o.push([0.92 * r, 0.94 * ml]); o.push([0.7 * r, ml]); o.push([0.0, ml]);
    m.add(lathe("motor", paint, [x0, 0.0, zc], ax, o));
    m.add(slab("motor_foot", paint, 0.3 * a.w, 1.5 * r, zc - base_h, 10.0, 4.0).moved([x0 + flip * ml / 2.0, 0.0, base_h - 2.0]));
    // shaft, coupling guard, volute
    let xv = 0.2 * a.w * flip; let vl = 0.2 * a.w; let vr = 1.18 * r;
    m.add(rod("shaft", steel, [x0 + flip * (ml - 5.0), 0.0, zc], [xv, 0.0, zc], 0.16 * r));
    m.add(lathe("coupling", steel, [x0 + flip * (ml + 0.02 * a.w), 0.0, zc], ax, [[0.0, 0.0], [0.4 * r, 0.0], [0.45 * r, 0.02 * a.w], [0.45 * r, 0.08 * a.w], [0.4 * r, 0.1 * a.w], [0.0, 0.1 * a.w]]));
    m.add(lathe("volute", paint, [xv - flip * vl / 2.0, 0.0, zc], ax, [[0.0, 0.0], [0.6 * vr, 0.0], [vr, 0.18 * vl], [vr, 0.82 * vl], [0.7 * vr, vl], [0.0, vl]]));
    m.add(slab("pump_foot", paint, 0.9 * vl, 1.4 * r, zc - base_h, 10.0, 4.0).moved([xv, 0.0, base_h - 2.0]));
    // outlet up, inlet out of the end
    let pr_ = 0.3 * r; let top = a.h - 10.0;
    m.add(rod("outlet", paint, [xv, 0.0, zc], [xv, 0.0, top - 20.0], pr_));
    m.add(lathe("outlet_flange", steel, [xv, 0.0, top - 24.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [1.7 * pr_, 0.0], [1.7 * pr_, 24.0], [0.0, 24.0]]));
    m.port("out", [xv, 0.0, top], [0.0, 0.0, 1.0], #{ kind: "flange", size: c::dn_within(pr_) });
    let xe = flip * (a.w / 2.0 - 6.0);
    m.add(rod("inlet", paint, [xv, 0.0, zc], [xe - flip * 20.0, 0.0, zc], 1.2 * pr_));
    m.add(lathe("inlet_flange", steel, [xe - flip * 24.0, 0.0, zc], ax, [[0.0, 0.0], [2.0 * pr_, 0.0], [2.0 * pr_, 24.0], [0.0, 24.0]]));
    m.port("in", [xe, 0.0, zc], ax, #{ kind: "flange", size: c::dn_within(1.2 * pr_) });
    m.port("power", [x0 + flip * 0.5 * ml, 0.0, zc + r], [0.0, 0.0, 1.0], #{ kind: "cable", size: 14.0 });
    // a valve handwheel on the front of the volute: another generator, called by name
    let wr = pr::lo(0.55 * r, a.d / 2.0 - vr + 0.5 * r);
    let yw = -pr::lo(a.d / 2.0 - 20.0, vr + 0.5 * r);
    m.add(rod("valve_stem", steel, [xv, 0.0, zc], [xv, yw, zc], 0.1 * r));
    let wheel = gen("spoked_wheel", #{ radius: wr, width: 0.16 * wr, axis: "y", spokes: 8, cross: 0, tyre: 0 });
    m.place("valve", wheel.moved([xv, yw + 0.1 * wr, zc]));
    m
}
