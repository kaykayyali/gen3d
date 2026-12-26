// A flyball governor: a base, a spindle, two brass balls on links, a sliding cap. Stands on z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a flyball governor",
       units: "mm",
       fields: #{ height: "(250)", reach: "of the balls from the spindle (74)", ball: "radius (30)", paint: "of the base (oxblood)" },
       example: #{ height: 250 } }
}
fn make(s) {
    n::fields(s, ["height", "reach", "ball", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let h = n::opt(s, "height", 250.0); let rc = n::opt(s, "reach", 74.0); let rb = n::opt(s, "ball", 30.0); let bs = n::bright(); let br = n::brass();
    m.add(n::drum("base", n::paint(n::opt(s, "paint", "oxblood")), [0.0, 0.0, 0.0], Z, 42.0, 0.0, 50.0, 12));
    m.add(rod("spindle", bs, [0.0, 0.0, 45.0], [0.0, 0.0, h], 8.0, 10));
    for sgn in [-1.0, 1.0] {
        m.add(n::orb(`ball${sgn}`, br, [sgn * rc, 0.0, 0.56 * h], rb, 10));
        m.add(rod(`link_up${sgn}`, bs, [0.0, 0.0, 0.93 * h], [sgn * rc, 0.0, 0.56 * h], 4.5, 5));
        m.add(rod(`link_low${sgn}`, bs, [0.0, 0.0, 0.28 * h], [sgn * rc, 0.0, 0.56 * h], 4.5, 5)); }
    m.add(rod("cap", br, [0.0, 0.0, 0.91 * h], [0.0, 0.0, 0.91 * h + 30.0], 20.0, 10));
    m.port("base", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "mount", size: 84.0, gender: "male", radius: 42.0 });
    m
}
