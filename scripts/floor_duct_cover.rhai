// Chequer plates over a cable duct in the floor: plates of one length in a row along x, each with a lifting hole and four countersunk screws, in an angle frame. Lies on z = 0, middle at the origin.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "cover plates over a floor cable duct",
       units: "mm",
       fields: #{ length: "(needed)", width: "(160)", plate: "length of one plate (450)" },
       example: #{ length: 1340, width: 160 } }
}
fn make(s) {
    n::fields(s, ["length", "width", "plate"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let l = num(s.length); let w = n::opt(s, "width", 160.0); let pl = n::opt(s, "plate", 450.0); let k = n::hi(1.0, (l / pl).round()).to_int(); let e = l / k.to_float(); let st = n::steel();
    for g in [-1.0, 1.0] { m.add(n::sq(`frame${g}`, st, [-l / 2.0, g * (w / 2.0 + 5.0), 1.0], [l / 2.0, g * (w / 2.0 + 5.0), 1.0], 10.0)); }
    for i in 0..k { let x = -l / 2.0 + e * (i.to_float() + 0.5);
        m.add(c::bar(`plate${i}`, st, [x, 0.0, 3.0], X, Z, e - 6.0, w, 6.0));
        m.add(n::corners(`plate${i}_screw`, n::bright(), [x, 0.0, 6.0], X, Y, Z, e - 50.0, w - 36.0, 12.0, 1.5));
        m.add(n::band(`plate${i}_ring`, n::bright(), [x, 0.0, 6.0], Z, 8.0, 15.0, 0.0, 1.5, 10)); }
    m
}
