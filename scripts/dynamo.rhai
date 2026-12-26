// A dynamo or motor of the open-frame age: a barrel with ribbed end bells and bolts, two cast feet, a lifting eye, a brass bearing cap with an oil cup, a nameplate, a terminal box with a brass lid and a gland (port power). The shaft is along x through the origin; the drive end is -x; the feet reach down to z = -axis.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a dynamo or motor: barrel, end bells, feet, terminal box",
       units: "mm",
       fields: #{ sides: "round the barrel (28)", radius: "(245)", length: "(470)", axis: "height of the shaft above the feet (250)", terminal: "where the box sits: back or top (back)", gland: "the way the gland looks: x, -x or up (x)", shaft: "how far the shaft stands out at the drive end (110)", paint: "(oxblood)" },
       example: #{ radius: 245, length: 470, axis: 250 } }
}
fn make(s) {
    n::fields(s, ["sides", "radius", "length", "axis", "terminal", "gland", "shaft", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let dr = n::opt(s, "radius", 245.0); let dl = n::opt(s, "length", 470.0); let za = n::opt(s, "axis", 250.0); let ox = n::paint(n::opt(s, "paint", "oxblood")); let bs = n::bright(); let br = n::brass(); let st = n::steel();
    let x0 = -dl / 2.0; let e = n::lo(0.3 * dr, 0.24 * dl);                 // the end bells never meet: a short fat machine gets shorter bells
    let O = [x0, 0.0, 0.0]; let k = dr / 245.0;
    m.add(rod("shaft", bs, [x0 - n::opt(s, "shaft", 110.0), 0.0, 0.0], [dl / 2.0 + 0.24 * dr, 0.0, 0.0], 0.13 * dr, 12));
    m.add(lathe("barrel", ox, O, X, [[0.0, 0.0], [0.37 * dr, 0.0], [0.8 * dr, 0.35 * e], [0.95 * dr, 0.8 * e], [dr, e], [dr, 1.5 * e], [dr + 10.0 * k, 1.55 * e], [dr + 10.0 * k, 1.9 * e], [dr, 1.95 * e], [dr, dl - 1.95 * e], [dr + 10.0 * k, dl - 1.9 * e], [dr + 10.0 * k, dl - 1.55 * e], [dr, dl - 1.5 * e], [dr, dl - e], [0.95 * dr, dl - 0.8 * e], [0.8 * dr, dl - 0.35 * e], [0.37 * dr, dl], [0.0, dl]], n::opt(s, "sides", 28.0).to_int()));
    m.add(rod("bearing_cap", br, [dl / 2.0 - 4.0, 0.0, 0.0], [dl / 2.0 + 0.13 * dr, 0.0, 0.0], 0.29 * dr, 12));
    m.add(n::ring("end_bolt_a", bs, [x0 + 0.84 * e, 0.0, 0.0], [-1.0, 0.0, 0.0], 0.88 * dr, 8, 22.0 * k, 9.0 * k));
    m.add(n::ring("end_bolt_b", bs, [dl / 2.0 - 0.84 * e, 0.0, 0.0], X, 0.88 * dr, 8, 22.0 * k, 9.0 * k));
    for sgn in [-1.0, 1.0] { let fl = 0.36 * dl; let fw = 45.0 * k;
        m.add(loft(`foot${sgn}`, ox, [[[[-fl, -fw], [fl, -fw], [fl, fw], [-fl, fw]], 0.0], [[[-fl, -fw], [fl, -fw], [fl, fw], [-fl, fw]], 22.0 * k], [[[-fl + 20.0 * k, -0.45 * fw], [fl - 20.0 * k, -0.45 * fw], [fl - 20.0 * k, 0.45 * fw], [-fl + 20.0 * k, 0.45 * fw]], 40.0 * k], [[[-fl + 20.0 * k, -0.45 * fw], [fl - 20.0 * k, -0.45 * fw], [fl - 20.0 * k, 0.45 * fw], [-fl + 20.0 * k, 0.45 * fw]], za - 0.6 * dr]]).moved([0.0, sgn * 0.78 * dr, -za]));
        for a in [-0.28 * dl, 0.28 * dl] { m.add(n::hex(`foot_bolt${sgn}_${a}`, bs, [a, sgn * (0.78 * dr + 15.0 * k), -za + 22.0 * k], Z, 27.0 * k, 13.0 * k)); } }
    m.add(n::oilcup("oilcup", [dl / 2.0 + 0.06 * dr, 0.0, 0.27 * dr], 14.0 * k));
    m.add(tube("eye", bs, [[-24.0 * k, 0.0, dr - 4.0], [-24.0 * k, 0.0, dr + 40.0 * k], [24.0 * k, 0.0, dr + 40.0 * k], [24.0 * k, 0.0, dr - 4.0]], 8.0 * k, 6));
    let top = n::opt(s, "terminal", "back") == "top"; let bw = 170.0 * k; let bd = 120.0 * k; let bh = 110.0 * k;
    let tb = if top { [0.3 * dl, 0.0, dr - 12.0 * k] } else { [0.0, 0.61 * dr, 0.85 * dr - 30.0 * k] };
    m.add(n::cast("terminal_box", st, [tb[0], tb[1], tb[2] + bh / 2.0], bw, bd, bh, 5.0 * k));
    m.add(c::bar("terminal_lid", br, [tb[0], tb[1], tb[2] + bh + 2.0], X, Z, bw - 20.0 * k, bd - 20.0 * k, 5.0));
    m.add(n::corners("terminal_screw", bs, [tb[0], tb[1], tb[2] + bh + 4.0], X, Y, Z, bw - 44.0 * k, bd - 44.0 * k, 10.0 * k, 4.0));
    let g = n::opt(s, "gland", "x"); let gd = if g == "up" { Z } else if g == "-x" { [-1.0, 0.0, 0.0] } else { X };
    let gp = if g == "up" { [tb[0] - 0.25 * bw, tb[1], tb[2] + bh] } else { [tb[0] + gd[0] * (bw / 2.0 - 3.0), tb[1], tb[2] + bh / 2.0] };
    m.add(rod("terminal_gland", br, gp, n::at(gp, gd, 32.0 * k), 20.0 * k, 10));
    m.port("power", n::at(gp, gd, 32.0 * k), gd, #{ kind: "cable", size: 20.0 });
    m.add(c::bar("nameplate", br, [0.0, -dr - 1.0, 0.0], X, F, 0.6 * dr, 0.25 * dr, 4.0));
    m
}
