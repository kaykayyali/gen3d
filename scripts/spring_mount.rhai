// A coil-spring machine mount: a seat on the foundation, the spring, a cap under the bed, and the holding-down bolt with its nut above what it carries. Stands on z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a coil spring mount with seat, cap and holding-down bolt",
       units: "mm",
       fields: #{ height: "seat to cap (120)", radius: "of the coil (40)", wire: "radius of the wire (8)", turns: "(4)", carries: "thickness of what stands on it: the bolt goes through (90)", paint: "of seat and cap (oxblood)" },
       example: #{ height: 120, carries: 90 } }
}
fn make(s) {
    n::fields(s, ["height", "radius", "wire", "turns", "carries", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let h = n::opt(s, "height", 120.0); let r = n::opt(s, "radius", 40.0); let wire = n::opt(s, "wire", 8.0); let turns = n::opt(s, "turns", 4.0); let t = n::opt(s, "carries", 90.0); let p = n::paint(n::opt(s, "paint", "oxblood"));
    let dl = detail_level();
    let cs = if dl >= 2 { 22 } else if dl == 1 { 16 } else { 10 };
    m.add(rod("seat", p, [0.0, 0.0, 0.0], [0.0, 0.0, 14.0], r + 18.0, cs));
    m.add(n::spring("spring", n::steel(), [0.0, 0.0, 12.0], r, wire, h - 20.0, turns));
    m.add(rod("cap", p, [0.0, 0.0, h - 12.0], [0.0, 0.0, h + 1.0], r + 18.0, cs));
    m.add(rod("bolt", n::bright(), [0.0, 0.0, -2.0], [0.0, 0.0, h + t + 18.0], 0.22 * r, 6));
    m.add(n::bolt("nut", n::bright(), [0.0, 0.0, h + t], Z, 0.75 * r, 14.0));
    m.port("bottom", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "mount", size: 2.0 * (r + 18.0), gender: "male", radius: r + 18.0 });
    m.port("top", [0.0, 0.0, h], Z, #{ kind: "mount", size: 2.0 * (r + 18.0), gender: "female", radius: r + 18.0 });
    m
}
