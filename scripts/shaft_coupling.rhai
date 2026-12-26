// A flanged shaft coupling: two discs bolted together, a boss each side. Its joint is the origin; the shaft is along x.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a flanged shaft coupling",
       units: "mm",
       fields: #{ radius: "(150)", bolts: "(6)", paint: "(steel)" },
       example: #{ radius: 150 } }
}
fn make(s) {
    n::fields(s, ["radius", "bolts", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let r = n::opt(s, "radius", 150.0); let k = n::opt(s, "bolts", 6.0).to_int(); let st = n::paint(n::opt(s, "paint", "steel"));
    m.add(n::drum("half_a", st, [-37.0, 0.0, 0.0], X, r, 0.0, 34.0, 20)); m.add(n::drum("half_b", st, [3.0, 0.0, 0.0], X, r, 0.0, 34.0, 20));
    m.add(lathe("boss_a", st, [-37.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [[0.0, 0.0], [0.45 * r, 0.0], [0.4 * r, 40.0], [0.0, 40.0]], 14)); m.add(lathe("boss_b", st, [37.0, 0.0, 0.0], X, [[0.0, 0.0], [0.45 * r, 0.0], [0.4 * r, 40.0], [0.0, 40.0]], 14));
    m.add(n::ring("bolt", n::bright(), [37.0, 0.0, 0.0], X, 0.75 * r, k, 24.0, 12.0)); m.add(n::ring("nut", n::bright(), [-37.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 0.75 * r, k, 24.0, 12.0));
    m.port("a", [-77.0, 0.0, 0.0], [-1.0, 0.0, 0.0], #{ kind: "shaft", size: 0.8 * r, gender: "sym", radius: 0.4 * r });
    m.port("b", [77.0, 0.0, 0.0], X, #{ kind: "shaft", size: 0.8 * r, gender: "sym", radius: 0.4 * r });
    m
}
