// The crankcase (engine block) of an upright engine: a cast box with a bolted foot, an inspection door on both sides under each cylinder (handle on the working side, -y), and a main-bearing housing at each end. Stands on z = 0; the crankshaft runs along x at height axis; the cylinders stand on its top.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "an engine crankcase with foot, inspection doors and main bearings",
       units: "mm",
       fields: #{ length: "(860)", depth: "(500)", height: "(450)", axis: "height of the crankshaft (250)", cylinders: "list of x: a door pair under each ([-215, 215])", paint: "of the case (steel)", trim: "of doors (oxblood)" },
       example: #{ length: 860, cylinders: [-215, 215] } }
}
fn make(s) {
    n::fields(s, ["length", "depth", "height", "axis", "cylinders", "paint", "trim"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let cl = n::opt(s, "length", 860.0); let cd = n::opt(s, "depth", 500.0); let ch = n::opt(s, "height", 450.0); let za = n::opt(s, "axis", 250.0); let st = n::paint(n::opt(s, "paint", "steel")); let ox = n::paint(n::opt(s, "trim", "oxblood")); let bs = n::bright();
    m.add(slab("case", st, cl, cd, ch, 40.0, 12.0));
    m.add(slab("foot", st, cl + 80.0, cd + 90.0, 28.0, 8.0, 4.0));
    for sgn in [-1.0, 1.0] { for i in 0..4 { let x = -cl / 2.0 + 30.0 + (cl - 60.0) * i.to_float() / 3.0; m.add(n::hex(`foot_bolt${sgn}_${i}`, bs, [x, sgn * (cd / 2.0 + 24.0), 28.0], Z, 27.0, 13.0)); } }
    let k = 0;
    for xx in n::opt(s, "cylinders", [-215.0, 215.0]) { k += 1; let x = num(xx);
        for sgn in [-1.0, 1.0] { let nm = if sgn < 0.0 { "f" } else { "b" }; let o = [x, sgn * (cd / 2.0 + 5.0), za + 10.0]; let f = [0.0, sgn, 0.0];
            m.add(c::bar(`door${k}${nm}`, ox, o, X, f, 300.0, 250.0, 12.0));
            let i = 0; for a in [-130.0, 0.0, 130.0] { for b in [-105.0, 105.0] { i += 1; m.add(n::hex(`door${k}${nm}_bolt${i}`, bs, [x + a, o[1] + sgn * 5.0, o[2] + b], f, 19.0, 9.0)); } } }
        m.add(tube(`door${k}_handle`, bs, [[x - 50.0, -cd / 2.0 - 10.0, za + 10.0], [x - 50.0, -cd / 2.0 - 45.0, za + 10.0], [x + 50.0, -cd / 2.0 - 45.0, za + 10.0], [x + 50.0, -cd / 2.0 - 10.0, za + 10.0]], 6.0, 6)); }
    for sgn in [-1.0, 1.0] { let x = sgn * cl / 2.0; let d = [sgn, 0.0, 0.0];
        m.add(n::drum(`main_bearing${sgn}`, st, [x - sgn * 26.0, 0.0, za], d, 110.0, 0.0, 52.0, 16));
        m.add(n::ring(`main_bearing_bolt${sgn}`, bs, [x + sgn * 26.0, 0.0, za], d, 86.0, 6, 22.0, 10.0)); }
    m.add(c::bar("nameplate", n::brass(), [0.0, -cd / 2.0 - 1.5, 90.0], X, F, 190.0, 70.0, 4.0));
    m.report("top", ch); m.report("axis", za);
    m
}
