// A small fuel day tank lying on a saddle on a column: two straps, a brass filler cap, a cock underneath (report cock: where the fuel line starts). The column stands on z = 0; the tank lies along x.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a small fuel tank on a column with cap and cock",
       units: "mm",
       fields: #{ radius: "(112)", length: "(380)", height: "of the middle of the tank (1210)", paint: "of the tank (bone)", trim: "of column and saddle (oxblood)" },
       example: #{ radius: 112, length: 380, height: 1210 } }
}
fn make(s) {
    n::fields(s, ["radius", "length", "height", "paint", "trim"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let r = n::opt(s, "radius", 112.0); let l = n::opt(s, "length", 380.0); let fz = n::opt(s, "height", 1210.0); let bo = n::paint(n::opt(s, "paint", "bone")); let ox = n::paint(n::opt(s, "trim", "oxblood")); let br = n::brass();
    m.add(rod("column", ox, [0.0, 0.0, 0.0], [0.0, 0.0, fz - r + 12.0], 24.0, 10));
    m.add(n::band("column_foot", ox, [0.0, 0.0, 0.0], Z, 0.0, 70.0, 0.0, 16.0, 10));
    m.add(n::ring("column_bolt", n::bright(), [0.0, 0.0, 16.0], Z, 52.0, 4, 22.0, 10.0));
    m.add(lathe("tank", bo, [-l / 2.0, 0.0, fz], X, [[0.0, 0.0], [0.62 * r, 4.0], [r, 30.0], [r, l - 30.0], [0.62 * r, l - 4.0], [0.0, l]], 16));
    for x in [-0.29 * l, 0.29 * l] { m.add(n::band(`strap${x}`, n::steel(), [x - 12.0, 0.0, fz], X, r - 2.0, r + 4.0, 0.0, 24.0, 16)); }
    m.add(n::crate("saddle", ox, [0.0, 0.0, fz - r + 4.0], 0.68 * l, 90.0, 16.0));
    m.add(rod("cap", br, [0.16 * l, 0.0, fz + r - 4.0], [0.16 * l, 0.0, fz + r + 28.0], 26.0, 10));
    m.add(rod("cock", br, [-0.4 * l, 0.0, fz - r + 4.0], [-0.4 * l, 0.0, fz - r - 48.0], 10.0, 6));
    m.add(n::crate("cock_key", br, [-0.4 * l, 0.0, fz - r - 22.0], 12.0, 56.0, 8.0));
    m
}
