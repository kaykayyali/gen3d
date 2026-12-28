// A cast flywheel: rim, hub and tapered arms, a keyed boss. Its middle is the origin; the shaft is along x.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a cast flywheel with arms",
       units: "mm",
       fields: #{ radius: "(640)", width: "of the rim (170)", arms: "(6)", hub: "radius (120)", paint: "(oxblood)", sides: "round the rim (56)" },
       example: #{ radius: 640, width: 170, arms: 6 } }
}
fn make(s) {
    n::fields(s, ["radius", "width", "arms", "hub", "paint", "sides"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let R = n::opt(s, "radius", 640.0); let rw = n::opt(s, "width", 170.0); let arms = n::opt(s, "arms", 6.0).to_int(); let rh = n::opt(s, "hub", 120.0); let ox = n::paint(n::opt(s, "paint", "oxblood")); let dl = detail_level(); let sides = if s.contains("sides") { n::opt(s, "sides", 56.0).to_int() } else if dl >= 2 { 56 } else if dl == 1 { 36 } else { 24 };
    let hsides = if dl >= 2 { 24 } else if dl == 1 { 18 } else { 12 };
    let web = 0.15 * R; let O = [0.0, 0.0, 0.0];
    m.add(lathe("rim", ox, O, X, [[R - web, -rw / 2.0 + 8.0], [R - 24.0, -rw / 2.0], [R - 9.0, -rw / 2.0 + 5.0], [R - 2.0, -rw / 2.0 + 17.0], [R, -0.25 * rw], [R, 0.25 * rw], [R - 2.0, rw / 2.0 - 17.0], [R - 9.0, rw / 2.0 - 5.0], [R - 24.0, rw / 2.0], [R - web, rw / 2.0 - 8.0], [R - web - 15.0, 0.18 * rw], [R - web - 15.0, -0.18 * rw]], sides));
    m.add(lathe("hub", ox, O, X, [[0.0, -0.6 * rw], [0.8 * rh, -0.6 * rw], [rh, -0.4 * rw], [rh, 0.4 * rw], [0.8 * rh, 0.6 * rw], [0.0, 0.6 * rw]], hsides));
    for i in 0..arms { let a = 360.0 * i.to_float() / arms.to_float() + 15.0;
        m.add(loft(`arm${i}`, ox, [[[[-0.2 * rw, -0.43 * rh], [0.2 * rw, -0.43 * rh], [0.2 * rw, 0.43 * rh], [-0.2 * rw, 0.43 * rh]], 0.85 * rh], [[[-0.14 * rw, -0.32 * rh], [0.14 * rw, -0.32 * rh], [0.14 * rw, 0.32 * rh], [-0.14 * rw, 0.32 * rh]], R - web - 5.0]]).turned(O, X, a)); }
    m.add(n::drum("key_boss", n::bright(), [-0.6 * rw - 10.0, 0.0, 0.0], X, 0.52 * rh, 0.0, 14.0, hsides));
    m.port("hub_a", [-0.6 * rw, 0.0, 0.0], [-1.0, 0.0, 0.0], #{ kind: "shaft", size: rh, gender: "sym", radius: 0.5 * rh });
    m.port("hub_b", [0.6 * rw, 0.0, 0.0], X, #{ kind: "shaft", size: rh, gender: "sym", radius: 0.5 * rh });
    m
}
