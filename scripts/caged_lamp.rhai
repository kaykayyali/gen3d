// Caged well-glass lamps on conduit, as in old works: a conduit run under the ceiling on saddles, a round box where each
// lamp hangs, a cast gallery, a ribbed glass jar over the bulb and a wire guard round it. The box's top is the ceiling;
// the run lies along x through the middle; one lamp, or two when the box is 1400 wide or more.
import "_works" as n;
fn help() {
    #{ role: "archetype", makes: "caged well-glass lamps hanging from a conduit run under the ceiling",
       fits: #{ kind: "lamp", min: [620, 180, 100], max: [2200, 500, 1500], clear: 0, styles: ["industrial", "old works"], ports: [] },
       units: "mm",
       fields: #{ box: "[width, depth, height]: its top is the ceiling (1300, 300, 450)", lit: "true: the bulb glows (true)", paint: "of the cast parts (iron)" },
       example: #{ box: [1300, 300, 450] } }
}
fn ring_pts(o, r, k) { let p = []; for i in 0..k { let a = 2.0 * PI() * i.to_float() / k.to_float(); p.push([o[0] + r * a.cos(), o[1] + r * a.sin(), o[2]]); } p }
fn make(s) {
    n::fields(s, ["box", "lit", "paint"]);
    let b = n::opt(s, "box", [1300.0, 300.0, 450.0]).map(|x| num(x)); let w = b[0]; let d = b[1]; let h = b[2];
    if w < 620.0 || d < 180.0 || h < 100.0 { throw `the box ${b} is too small for a lamp: it takes 620 x 180 x 100`; }
    let ir = n::paint(n::opt(s, "paint", "iron")); let gv = n::galv(); let bs = n::bright(); let gl = n::glass();
    let bulb = if n::opt(s, "lit", true) { glow("M_NIND_LampGlow", [1.0, 0.78, 0.48], 5.0) } else { n::bone() };
    let Z = [0.0, 0.0, 1.0]; let D = [0.0, 0.0, -1.0]; let X = [1.0, 0.0, 0.0]; let m = model();
    let zc = h - 22.0; let rc = 10.0;                                        // the conduit's middle, its radius
    let k = (n::lo(d - 40.0, 150.0) / 150.0);                                 // a narrow box takes a smaller lamp
    let drop = n::lo(n::hi(0.0, h - 60.0 - 290.0 * k), 260.0);                // stem under the box, when the box is high enough
    let flat = h < 60.0 + 215.0 * k;                                          // too low for a jar: a bulkhead dish instead
    m.add(rod("conduit", gv, [-w / 2.0, 0.0, zc], [w / 2.0, 0.0, zc], rc, 10));
    let xs = if w >= 1400.0 { [-w / 4.0, w / 4.0] } else { [0.0] };
    let sx = if w >= 1400.0 { [-w / 2.0 + 90.0, 0.0, w / 2.0 - 90.0] } else { [-w / 2.0 + 90.0, w / 2.0 - 90.0] };
    let q = 0; for x in sx { q += 1; m.add(n::crate(`saddle${q}`, gv, [x, 0.0, h - 2.0], 22.0, 62.0, 4.0));
        m.add(tube(`saddle${q}_strap`, gv, [[x, -rc - 3.0, h - 3.0], [x, -rc - 3.0, zc], [x, 0.0, zc - rc - 3.0], [x, rc + 3.0, zc], [x, rc + 3.0, h - 3.0]], 2.5, 6));
        for g in [-1.0, 1.0] { m.add(n::hex(`saddle${q}_screw${g}`, bs, [x, g * 24.0, h - 4.0], D, 9.0, 3.0)); } }
    let q = 0; for x in xs { q += 1; let tg = `lamp${q}`; let zb = zc - 24.0;       // under the box
        m.add(n::drum(`${tg}_box`, ir, [x, 0.0, zc], D, 34.0, -22.0, 24.0, 16));
        for g in [-1.0, 1.0] { m.add(rod(`${tg}_spout${g}`, ir, [x + g * 30.0, 0.0, zc], [x + g * 50.0, 0.0, zc], rc + 4.0, 10)); }
        let zt = zb - drop;
        if drop > 0.0 { m.add(rod(`${tg}_stem`, gv, [x, 0.0, zb + 2.0], [x, 0.0, zt - 2.0], rc, 10)); }
        let O = [x, 0.0, zt];
        if flat { let k0 = k; let k = n::lo(k0, (zt - 26.0) / 54.0);          // shallower when the box is low
            m.add(lathe(`${tg}_gallery`, ir, O, D, [[0.0, -2.0], [70.0 * k, -2.0], [78.0 * k, 10.0], [78.0 * k, 22.0], [0.0, 22.0]], 20));
            m.add(lathe(`${tg}_glass`, gl, n::at(O, D, 20.0), D, [[0.0, 0.0], [62.0 * k, 0.0], [52.0 * k, 24.0 * k], [26.0 * k, 38.0 * k], [0.0, 40.0 * k]], 20));
            for a in [0.0, 60.0, 120.0] { let c = (a * PI() / 180.0).cos(); let sn = (a * PI() / 180.0).sin(); let R = 74.0 * k;
                m.add(tube(`${tg}_wire${a}`, gv, [[x + R * c, R * sn, zt - 20.0], [x + 0.8 * R * c, 0.8 * R * sn, zt - 20.0 - 36.0 * k], [x, 0.0, zt - 20.0 - 52.0 * k], [x - 0.8 * R * c, -0.8 * R * sn, zt - 20.0 - 36.0 * k], [x - R * c, -R * sn, zt - 20.0]], 2.2, 6)); }
        } else {
            let R = 52.0 * k; let jl = 150.0 * k;                                    // the jar's radius and length
            m.add(lathe(`${tg}_gallery`, ir, O, D, [[0.0, -2.0], [30.0 * k, -2.0], [34.0 * k, 22.0 * k], [R + 14.0, 36.0 * k], [R + 14.0, 60.0 * k], [R + 4.0, 66.0 * k], [0.0, 66.0 * k]], 24));
            for a in [45.0, 165.0, 285.0] { let c = (a * PI() / 180.0).cos(); let sn = (a * PI() / 180.0).sin(); m.add(n::hex(`${tg}_wing${a}`, bs, [x + (R + 13.0) * c, (R + 13.0) * sn, zt - 48.0 * k], [c, sn, 0.0], 12.0, 9.0)); }
            let G = n::at(O, D, 62.0 * k);
            m.add(lathe(`${tg}_glass`, gl, G, D, [[0.0, 0.0], [R, 0.0], [R, 0.62 * jl], [0.8 * R, 0.86 * jl], [0.42 * R, 0.98 * jl], [0.0, jl]], 24));
            for e in [0.14, 0.3, 0.46] { m.add(n::band(`${tg}_rib${e}`, gl, G, D, R - 1.0, R + 2.5, e * jl - 4.0, e * jl + 4.0, 24)); }
            m.add(n::orb(`${tg}_bulb`, bulb, n::at(G, D, 0.42 * jl), 0.55 * R, 10));
            // the guard: a hoop at the gallery, one half way, eight wires down to a small ring under the jar
            let Rg = R + 12.0; let zg = zt - 60.0 * k;
            m.add(loop_tube(`${tg}_hoop_top`, gv, ring_pts([x, 0.0, zg], Rg, 20), 2.6, 6));
            m.add(loop_tube(`${tg}_hoop_mid`, gv, ring_pts([x, 0.0, zg - 0.55 * jl], Rg, 20), 2.6, 6));
            m.add(loop_tube(`${tg}_hoop_end`, gv, ring_pts([x, 0.0, zg - jl - 16.0], 0.3 * Rg, 10), 2.6, 6));
            for i in 0..8 { let a = PI() / 4.0 * i.to_float() + 0.2; let c = a.cos(); let sn = a.sin();
                m.add(tube(`${tg}_wire${i}`, gv, [[x + Rg * c, Rg * sn, zg + 6.0], [x + Rg * c, Rg * sn, zg - 0.62 * jl], [x + 0.82 * Rg * c, 0.82 * Rg * sn, zg - 0.88 * jl], [x + 0.3 * Rg * c, 0.3 * Rg * sn, zg - jl - 16.0]], 2.2, 6)); }
        } }
    m.report("design", #{ lamps: xs.len(), drop: drop, kind: if flat { "bulkhead" } else { "well glass" } });
    m
}
