// A concrete machine foundation: a chamfered block with pits cut into its top (a flywheel pit, a trench). Stands on z = 0, middle at x = y = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a concrete foundation block for a machine, with pits",
       units: "mm",
       fields: #{ size: "[length, width, height] (needed)", pits: "list of [x, y, length, width, depth] cut down from the top", bevel: "chamfer of the top edges (18)" },
       example: #{ size: [2360, 1000, 350], pits: [[-560, 0, 260, 420, 240]] } }
}
fn make(s) {
    n::fields(s, ["size", "pits", "bevel"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let sz = s.size; let l = num(sz[0]); let w = num(sz[1]); let h = num(sz[2]); let b = n::opt(s, "bevel", 18.0);
    let raw = slab("block_raw", n::concrete(), l, w, h, 0.0, b); let cuts = [];
    for p in n::opt(s, "pits", []) { cuts.push(slab("pit", n::concrete(), num(p[2]), num(p[3]), num(p[4]) + 1.0, 0.0, 0.0).moved([num(p[0]), num(p[1]), h - num(p[4])])); }
    m.add((if cuts.len() > 0 { cut(raw, cuts) } else { raw }).named("block"));
    m.report("top", h);
    m
}
