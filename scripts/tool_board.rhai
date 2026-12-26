// The tool board of a fitter, on a wall: an oiled plank back on two battens, a shelf, pegs, and on them three open spanners of rising size, a ball-pein hammer, a long-spout oil can on the shelf and a rag on a hook. Back (the wall) at +y, lower edge at z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a wall tool board with spanners, hammer, oil can and rag",
       units: "mm",
       fields: #{ size: "[width, height] (800, 600)", spanners: "(3)", rag: "true or false (true)" },
       example: #{ size: [800, 600] } }
}
fn make(s) {
    n::fields(s, ["size", "spanners", "rag"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let sz = n::opt(s, "size", [800.0, 600.0]); let w = num(sz[0]); let h = num(sz[1]); let wd = n::wood(); let bs = n::bright(); let st = n::steel(); let yb = -44.0;
    for q in [-0.33, 0.0, 0.33] { m.add(c::bar(`plank${q}`, wd, [q * w, -32.0, h / 2.0], X, F, 0.325 * w, h, 22.0)); }
    for x in [-0.4 * w, 0.4 * w] { m.add(n::sq(`batten${x}`, wd, [x, -11.0, 20.0], [x, -11.0, h - 20.0], 22.0)); }
    m.add(c::bar("shelf", wd, [0.0, yb - 60.0, 0.12 * h], X, Z, w, 130.0, 20.0));
    for x in [-0.42 * w, 0.42 * w] { m.add(n::sq(`shelf_bracket${x}`, st, [x, yb - 4.0, 0.12 * h - 90.0], [x, yb - 110.0, 0.12 * h - 10.0], 10.0)); }
    let ns_ = n::opt(s, "spanners", 3.0).to_int();
    for k in 0..ns_ { let x = -0.4 * w + 0.13 * w * k.to_float(); let l = 0.3 * h + 0.07 * h * k.to_float(); let jw = 34.0 + 9.0 * k.to_float(); let zt = 0.88 * h;
        m.add(rod(`peg${k}`, bs, [x, yb + 6.0, zt], [x, yb - 30.0, zt], 4.0, 10));
        m.add(c::bar(`spanner${k}_shank`, bs, [x, yb - 14.0, zt - l / 2.0 - 0.3 * jw], Z, F, l, 0.42 * jw, 5.0));
        for e in [0.0, 1.0] { let zc = zt - e * (l + 0.6 * jw); for g in [-1.0, 1.0] { m.add(c::bar(`spanner${k}_jaw${e}${g}`, bs, [x + g * 0.36 * jw, yb - 14.0, zc + (if e == 0.0 { 0.25 } else { -0.25 }) * jw], Z, F, 0.9 * jw, 0.26 * jw, 5.0)); } } }
    let hx = 0.12 * w; let hz = 0.86 * h;
    for g in [-1.0, 1.0] { m.add(rod(`hammer_peg${g}`, bs, [hx + g * 22.0, yb + 6.0, hz - 26.0], [hx + g * 22.0, yb - 44.0, hz - 26.0], 4.0, 10)); }
    m.add(rod("hammer_haft", wd, [hx, yb - 22.0, hz - 0.45 * h], [hx, yb - 22.0, hz + 6.0], 11.0, 10));
    m.add(n::sq("hammer_head", st, [hx - 46.0, yb - 22.0, hz], [hx + 36.0, yb - 22.0, hz], 30.0));
    m.add(n::orb("hammer_pein", st, [hx + 44.0, yb - 22.0, hz], 15.0, 10));
    let ox = 0.3 * w; let oz = 0.12 * h + 10.0;
    m.add(lathe("oilcan", n::brass(), [ox, yb - 62.0, oz], Z, [[0.0, 0.0], [44.0, 0.0], [46.0, 6.0], [46.0, 34.0], [20.0, 60.0], [7.0, 66.0], [0.0, 66.0]], 12));
    m.add(tube("oilcan_spout", n::brass(), [[ox, yb - 62.0, oz + 62.0], [ox, yb - 62.0, oz + 150.0], [ox - 50.0, yb - 62.0, oz + 215.0]], 4.5, 10));
    m.add(tube("oilcan_handle", n::brass(), [[ox + 42.0, yb - 62.0, oz + 30.0], [ox + 80.0, yb - 62.0, oz + 40.0], [ox + 70.0, yb - 62.0, oz + 6.0], [ox + 44.0, yb - 62.0, oz + 6.0]], 4.0, 10));
    if n::opt(s, "rag", true) { let rx = 0.36 * w; let rz = 0.8 * h;
        m.add(tube("rag_hook", bs, [[rx, yb + 6.0, rz], [rx, yb - 30.0, rz], [rx, yb - 30.0, rz + 16.0]], 4.0, 10));
        m.place("rag", gen("rag", #{ size: 0.3 * h, hang: true }).moved([rx, yb - 46.0, rz + 4.0])); }
    for x in [-0.4 * w, 0.4 * w] { for z in [40.0, h - 40.0] { m.add(n::hex(`screw${x}${z}`, bs, [x, yb, z], F, 16.0, 6.0)); } }
    m
}
