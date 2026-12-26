// An exhaust silencer pot, upright: an inlet flange underneath with bolts, the pot with two welded bands, and a flanged outlet on top for the flue (port flue). The inlet flange is at z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "an upright exhaust silencer with flanged inlet and outlet",
       units: "mm",
       fields: #{ radius: "of the pot (135)", length: "inlet flange to outlet flange (490)", inlet: "radius of the inlet pipe (52)", outlet: "radius of the flue it takes (100)", paint: "(iron)" },
       example: #{ radius: 135, length: 490 } }
}
fn make(s) {
    n::fields(s, ["radius", "length", "inlet", "outlet", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let r = n::opt(s, "radius", 135.0); let ql = n::opt(s, "length", 490.0); let ri = n::opt(s, "inlet", 52.0); let ro = n::opt(s, "outlet", 100.0); let ir = n::paint(n::opt(s, "paint", "iron")); let bs = n::bright();
    m.add(n::band("inlet_flange", ir, [0.0, 0.0, 0.0], Z, 0.0, ri + 32.0, 0.0, 28.0, 14));
    m.add(n::ring("inlet_bolt", bs, [0.0, 0.0, 28.0], Z, ri + 16.0, 6, 22.0, 11.0));
    m.add(lathe("pot", ir, [0.0, 0.0, 26.0], Z, [[0.0, 0.0], [ri + 18.0, 0.0], [r, 60.0], [r, 80.0], [r + 6.0, 84.0], [r + 6.0, 104.0], [r, 108.0], [r, ql - 136.0], [r + 6.0, ql - 132.0], [r + 6.0, ql - 112.0], [r, ql - 108.0], [r, ql - 88.0], [ro, ql - 48.0], [ro + 40.0, ql - 48.0], [ro + 40.0, ql - 26.0], [0.0, ql - 26.0]], 20));
    m.add(n::ring("outlet_bolt", bs, [0.0, 0.0, ql - 22.0], [0.0, 0.0, -1.0], ro + 22.0, 6, 22.0, 11.0));
    m.port("flue", [0.0, 0.0, ql], Z, #{ kind: "flue", size: 2.0 * ro });
    m
}
