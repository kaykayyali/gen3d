// A cast drip tray on the floor: a plate with a raised rim. Lies on z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a cast drip tray with a rim",
       units: "mm",
       fields: #{ size: "[length, width] (420, 380)", rim: "height (44)", paint: "(iron)" },
       example: #{ size: [420, 380] } }
}
fn make(s) {
    n::fields(s, ["size", "rim", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let sz = n::opt(s, "size", [420.0, 380.0]); let tw = num(sz[0]); let td = num(sz[1]); let rim = n::opt(s, "rim", 44.0); let ir = n::paint(n::opt(s, "paint", "iron"));
    m.add(n::crate("floor", ir, [0.0, 0.0, 6.0], tw, td, 12.0));
    let k = 0; for q in [[0.0, -td / 2.0 + 10.0, tw, 20.0], [0.0, td / 2.0 - 10.0, tw, 20.0], [-tw / 2.0 + 10.0, 0.0, 20.0, td], [tw / 2.0 - 10.0, 0.0, 20.0, td]] { k += 1; m.add(n::cast(`rim${k}`, ir, [q[0], q[1], 12.0 + rim / 2.0 - 1.0], q[2], q[3], rim, 6.0)); }
    m
}
