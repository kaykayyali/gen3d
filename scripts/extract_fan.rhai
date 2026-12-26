// An extract fan of about 1930, put together from part generators: foundation_block as its plinth and fan_ring; this file adds a sheet plenum on the ring with a stiffening angle and two round duct collars on top: in (takes a duct) and out (leaves upward). The mouth with its guard looks to the room (-y); back at +y. Ports: in, out, power.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "an old extract fan in a cast ring on a plinth, with plenum and two duct collars",
       fits: #{ kind: "machine", min: [700, 560, 1400], max: [1100, 900, 2000], clear: 700, styles: ["industrial", "old works"], ports: ["power", "in", "out"] },
       units: "mm",
       fields: #{ box: "[width, depth, height: the collars end there] (800, 610, 1550)", inlet: "[x, y, diameter] of the collar that takes the duct ([200, 55, 400])", outlet: "[x, y, diameter] of the collar that leaves upward ([-220, 55, 300])", plinth: "height (420)" },
       example: #{ box: [800, 610, 1550], inlet: [200, 55, 400], outlet: [-220, 55, 300] } }
}
fn make(s) {
    n::fields(s, ["box", "inlet", "outlet", "plinth"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let bx = n::opt(s, "box", [800.0, 610.0, 1550.0]); let w = num(bx[0]); let d = num(bx[1]); let h = num(bx[2]); let ph = n::opt(s, "plinth", 420.0);
    let inl = n::opt(s, "inlet", [200.0, 55.0, 400.0]); let outl = n::opt(s, "outlet", [-220.0, 55.0, 300.0]); let ga = n::galv(); let st = n::steel(); let bs = n::bright();
    m.place("plinth", gen("foundation_block", #{ size: [w - 60.0, d - 40.0, ph], bevel: 14.0 }));
    let R = n::lo(n::lo(w / 2.0 - 60.0, 340.0), (h - ph - 330.0) / 2.0); let zc = ph + R + 70.0; let dep = d - 150.0;
    m.place("fan", gen("fan_ring", #{ radius: R, depth: dep }).moved([0.0, 0.0, zc]));
    m.port("power", [-(R + 4.0) * 0.7071 - 30.0, 0.0, zc + (R + 4.0) * 0.7071 + 100.0], Z, #{ kind: "cable", size: 16.0 });
    let zt = zc + R + 20.0; let pz = h - 120.0; let py = num(inl[1]) - 25.0;
    m.add(n::cast("plenum", ga, [0.0, py, (zt - 60.0 + pz) / 2.0], w - 30.0, d - 110.0, pz - zt + 60.0, 12.0));
    m.add(n::crate("plenum_angle", st, [0.0, py, zt + 40.0], w - 14.0, d - 94.0, 30.0));
    for q in [[inl, "in"], [outl, "out"]] { let r = num(q[0][2]) / 2.0; let o = [num(q[0][0]), num(q[0][1]), pz - 10.0];
        m.add(lathe(`collar_${q[1]}`, ga, o, Z, [[0.0, 0.0], [r + 40.0, 0.0], [r + 40.0, 14.0], [r, 18.0], [r, h - pz - 12.0], [r + 22.0, h - pz - 12.0], [r + 22.0, h - pz + 10.0], [0.0, h - pz + 10.0]], 24));
        m.add(n::ring(`collar_${q[1]}_bolt`, bs, [o[0], o[1], h - 22.0], [0.0, 0.0, -1.0], r + 12.0, 8, 17.0, 8.0));
        m.port(q[1], [o[0], o[1], h], Z, #{ kind: "duct", size: 2.0 * r }); }
    m
}
