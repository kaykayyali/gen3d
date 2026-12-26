// A pedestal (plummer) bearing for the outboard end of a shaft: a cast A foot, the bearing shell, a cap held by two studs, an oil cup, four foot bolts. Stands on z = 0; the shaft is along x at height axis.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a pedestal bearing with cap and oil cup",
       units: "mm",
       fields: #{ axis: "height of the shaft (250)", shell: "radius of the bearing shell (92)", length: "of the shell along the shaft (160)", paint: "(oxblood)" },
       example: #{ axis: 250 } }
}
fn make(s) {
    n::fields(s, ["axis", "shell", "length", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let za = n::opt(s, "axis", 250.0); let rs = n::opt(s, "shell", 92.0); let l = n::opt(s, "length", 160.0); let ox = n::paint(n::opt(s, "paint", "oxblood")); let bs = n::bright();
    m.add(loft("foot", ox, [[[[-120.0, -210.0], [120.0, -210.0], [120.0, 210.0], [-120.0, 210.0]], 0.0], [[[-110.0, -200.0], [110.0, -200.0], [110.0, 200.0], [-110.0, 200.0]], 26.0], [[[-70.0, -110.0], [70.0, -110.0], [70.0, 110.0], [-70.0, 110.0]], 60.0], [[[-70.0, -95.0], [70.0, -95.0], [70.0, 95.0], [-70.0, 95.0]], za - 70.0]]));
    m.add(n::drum("shell", n::steel(), [-l / 2.0, 0.0, za], X, rs, 0.0, l, 16));
    m.add(c::bar("cap", ox, [0.0, 0.0, za + rs], Y, Z, 2.7 * rs, 150.0, 36.0));
    for sgn in [-1.0, 1.0] { m.add(n::stud(`cap_stud${sgn}`, bs, [0.0, sgn * 1.08 * rs, za + rs + 18.0], Z, 30.0, 16.0)); for x in [-70.0, 70.0] { m.add(n::bolt(`foot_bolt${sgn}_${x}`, bs, [x, sgn * 170.0, 26.0], Z, 30.0, 14.0)); } }
    m.add(n::oilcup("oilcup", [0.0, 0.0, za + rs + 18.0], 20.0));
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [240.0, 420.0]);
    m.port("shaft_a", [-l / 2.0, 0.0, za], [-1.0, 0.0, 0.0], #{ kind: "shaft", size: rs, gender: "female", radius: rs * 0.5 });
    m.port("shaft_b", [l / 2.0, 0.0, za], X, #{ kind: "shaft", size: rs, gender: "female", radius: rs * 0.5 });
    m
}
