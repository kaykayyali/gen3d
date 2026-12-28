// The valve chest of a plunger pump: a cast box with a round bolted cover for each valve on its front (-y). Stands on z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a pump valve chest with bolted valve covers",
       units: "mm",
       fields: #{ size: "[width, depth, height] (210, 190, 380)", covers: "(2)", paint: "(steel)", trim: "of the covers (oxblood)" },
       example: #{ size: [210, 190, 380], covers: 2 } }
}
fn make(s) {
    n::fields(s, ["size", "covers", "paint", "trim"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let sz = n::opt(s, "size", [210.0, 190.0, 380.0]); let w = num(sz[0]); let d = num(sz[1]); let h = num(sz[2]); let k = n::opt(s, "covers", 2.0).to_int(); let rc = n::lo(0.31 * w, 0.4 * h / k.to_float());
    m.add(n::cast("chest", n::paint(n::opt(s, "paint", "steel")), [0.0, 0.0, h / 2.0], w, d, h, 12.0));
    for i in 0..k { let z = h * (i.to_float() + 0.5) / k.to_float();
        m.add(lathe(`cover${i}`, n::paint(n::opt(s, "trim", "oxblood")), [0.0, -d / 2.0, z], F, [[0.0, 0.0], [rc, 0.0], [rc, 14.0], [0.6 * rc, 22.0], [0.0, 26.0]], 14));
        m.add(n::ring(`cover_bolt${i}`, n::bright(), [0.0, -d / 2.0 - 14.0, z], F, 0.79 * rc, 4, 19.0, 9.0)); }
    m
}
