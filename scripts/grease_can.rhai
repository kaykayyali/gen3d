// A grease or oil can of tinplate: a drum with rolled rims, a cone top with a screw cap and a spout, a strap handle at the back. Stands on z = 0; the spout looks to -y.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a tin oil can with spout, cap and handle",
       units: "mm",
       fields: #{ radius: "(70)", height: "of the drum (150)", paint: "(galv)" },
       example: #{ radius: 70, height: 150 } }
}
fn make(s) {
    n::fields(s, ["radius", "height", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let r = n::opt(s, "radius", 70.0); let h = n::opt(s, "height", 150.0); let p = n::paint(n::opt(s, "paint", "galv")); let br = n::brass();
    m.add(lathe("drum", p, [0.0, 0.0, 0.0], Z, [[0.0, 0.0], [r + 3.0, 0.0], [r + 3.0, 7.0], [r, 9.0], [r, h - 9.0], [r + 3.0, h - 7.0], [r + 3.0, h], [0.45 * r, h + 0.45 * r], [0.2 * r, h + 0.5 * r], [0.0, h + 0.5 * r]], 14));
    m.add(rod("cap", br, [0.0, 0.0, h + 0.5 * r - 2.0], [0.0, 0.0, h + 0.5 * r + 16.0], 0.24 * r, 10));
    m.add(tube("spout", p, [[0.0, -0.55 * r, h + 0.2 * r], [0.0, -1.3 * r, h + 0.9 * r], [0.0, -2.4 * r, h + 1.1 * r]], 0.07 * r + 2.0, 10));
    m.add(tube("handle", p, [[0.0, r - 3.0, 0.85 * h], [0.0, r + 0.55 * r, 0.85 * h], [0.0, r + 0.55 * r, 0.25 * h], [0.0, r - 3.0, 0.25 * h]], 5.0, 10));
    m.add(c::bar("label", n::bone(), [0.0, -r - 0.3, 0.5 * h], X, F, 0.9 * r, 0.4 * h, 1.2));
    m
}
