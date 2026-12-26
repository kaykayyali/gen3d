// A cast machine bed: two girders along x and a cross plate under each machine, carried on spring mounts (generator spring_mount). The foundation is at z = 0; report top is where the machines stand.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a cast bed of two girders and cross plates on spring mounts",
       units: "mm",
       fields: #{ length: "(needed)", gauge: "between the middles of the girders (580)", girder: "[width, height] (120, 90)", plates: "list of [x, length]: a cross plate under each machine", mounts: "list of x: a spring mount under each girder there", spring: "height of the mounts (120)", paint: "(oxblood)" },
       example: #{ length: 2160, plates: [[-900, 300], [0, 900], [860, 520]], mounts: [-1040, -330, 330, 1000] } }
}
fn make(s) {
    n::fields(s, ["length", "gauge", "girder", "plates", "mounts", "spring", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let l = num(s.length); let g = n::opt(s, "gauge", 580.0); let gd = n::opt(s, "girder", [120.0, 90.0]); let gw = num(gd[0]); let gh = num(gd[1]); let sh = n::opt(s, "spring", 120.0); let p = n::paint(n::opt(s, "paint", "oxblood"));
    for sgn in [-1.0, 1.0] { let nm = if sgn < 0.0 { "f" } else { "b" };
        m.add(slab(`girder_${nm}`, p, l, gw, gh, 10.0, 6.0).moved([0.0, sgn * g / 2.0, sh]));
        let k = 0; for x in n::opt(s, "mounts", []) { k += 1; m.place(`mount_${nm}${k}`, gen("spring_mount", #{ height: sh, carries: gh, paint: n::opt(s, "paint", "oxblood") }).moved([num(x), sgn * g / 2.0, 0.0])); } }
    let k = 0; for q in n::opt(s, "plates", []) { k += 1; m.add(slab(`plate${k}`, p, num(q[1]), g - gw + 20.0, gh - 20.0, 6.0, 4.0).moved([num(q[0]), 0.0, sh + 10.0])); }
    m.report("top", sh + gh);
    m
}
