// Timber store shelving of an old works: board uprights, plank shelves, a back rail under each, loaded with tins,
// wooden crates, cartons and folded cloths. The middle is the origin in x and y, the floor is z = 0, the wall is at +y.
import "_works" as n;
fn help() {
    #{ role: "archetype", makes: "timber store shelving loaded with tins, crates, cartons and cloths",
       fits: #{ kind: "shelf", min: [800, 350, 1600], max: [2000, 700, 2500], clear: 700, styles: ["industrial", "old works"], ports: [] },
       units: "mm",
       fields: #{ box: "[width, depth, height] (1200, 500, 2000)", seed: "another number, another load", load: "true: things on the shelves (true)" },
       example: #{ box: [1200, 500, 2000], seed: 6 } }
}
fn make(s) {
    n::fields(s, ["box", "load"]);
    let b = n::opt(s, "box", [1200.0, 500.0, 2000.0]).map(|x| num(x)); let w = b[0]; let d = b[1]; let h = b[2]; let seed = n::opt(s, "seed", 1.0);
    if w < 800.0 || d < 350.0 || h < 1600.0 { throw `the box ${b} is too small for shelving: it takes 800 x 350 x 1600`; }
    let wd = n::wood(); let m = model(); let Z = [0.0, 0.0, 1.0];
    let sd = n::lo(d, 560.0) - 20.0; let yb = d / 2.0 - 10.0; let yc = yb - sd / 2.0; let hh = n::lo(h, 2300.0) - 10.0; let tb = 30.0;
    let nb = if w > 1350.0 { 2 } else { 1 }; let bw = (w - 20.0 - tb) / nb.to_float();        // bays, one bay from upright to upright
    for i in 0..(nb + 1) { m.add(n::crate(`upright${i}`, wd, [-(w - 20.0 - tb) / 2.0 + bw * i.to_float(), yc, hh / 2.0], tb, sd, hh)); }
    let nl = n::lo(6.0, ((hh - 150.0) / 340.0).floor()).to_int(); let pitch = (hh - 150.0 - 28.0) / (nl - 1).to_float();
    let k = 0;
    for bay in 0..nb { let xc = -(w - 20.0 - tb) / 2.0 + bw * (bay.to_float() + 0.5); let iw = bw - tb;
        for lv in 0..nl { let z = 150.0 + pitch * lv.to_float(); k += 1;
            m.add(n::crate(`shelf${bay}_${lv}`, wd, [xc, yc, z + 14.0], iw + 4.0, sd - 6.0, 28.0));
            m.add(n::crate(`back_rail${bay}_${lv}`, wd, [xc, yb - 11.0, z - 30.0], iw + 4.0, 22.0, 60.0));
            if !n::opt(s, "load", true) || lv == nl - 1 && hh - z < 250.0 { continue; }
            let zs = z + 28.0; let room = if lv == nl - 1 { 330.0 } else { pitch - 50.0 }; let what = (dice(seed, 10 * k) * 4.0).to_int(); let x = xc - iw / 2.0 + 30.0; let j = 0;
            while x < xc + iw / 2.0 - 60.0 { j += 1; let r = dice(seed, 10 * k + j);
                if what == 0 {                                                  // tins: a drum with a rolled rim and a lid
                    let rr = 55.0 + 40.0 * r; let th = n::lo(room - 20.0, 150.0 + 120.0 * dice(seed, 10 * k + j + 5)); if x + 2.0 * rr > xc + iw / 2.0 - 20.0 { break; }
                    let pm = if r > 0.6 { n::galv() } else if r > 0.3 { n::bone() } else { n::oxblood() };
                    m.add(lathe(`tin${k}_${j}`, pm, [x + rr, yc - 0.12 * sd + 60.0 * (r - 0.5), zs], Z, [[0.0, 0.0], [rr, 0.0], [rr, th - 10.0], [rr + 3.0, th - 10.0], [rr + 3.0, th - 3.0], [0.6 * rr, th], [0.2 * rr, th + 3.0], [0.2 * rr, th + 14.0], [0.0, th + 14.0]], 16));
                    x += 2.0 * rr + 18.0 + 30.0 * r;
                } else if what == 1 {                                           // a crate: boards with a batten at each end
                    let cw = n::lo(iw - 60.0, 380.0 + 160.0 * r); let ch = n::lo(room - 20.0, 200.0 + 60.0 * r); let cd = n::lo(sd - 60.0, 330.0); if x + cw > xc + iw / 2.0 - 15.0 { break; }
                    m.add(n::crate(`crate${k}_${j}`, n::lagging(), [x + cw / 2.0, yc - 10.0, zs + ch / 2.0], cw, cd, ch));
                    for g in [-1.0, 1.0] { m.add(n::crate(`crate${k}_${j}_batten${g}`, wd, [x + cw / 2.0 + g * (cw / 2.0 - 40.0), yc - 10.0 - cd / 2.0 - 8.0, zs + ch / 2.0], 55.0, 16.0, ch)); }
                    x += cw + 30.0;
                } else if what == 2 {                                           // cartons, one on another
                    let cw = 220.0 + 120.0 * r; if x + cw > xc + iw / 2.0 - 15.0 { break; } let ch = 110.0 + 50.0 * r; let nn = n::lo(3.0, ((room - 20.0) / ch).floor()).to_int();
                    for q in 0..nn { m.add(n::crate(`carton${k}_${j}_${q}`, n::cloth(), [x + cw / 2.0 + 6.0 * (dice(seed, 10 * k + j + q) - 0.5), yc - 20.0, zs + ch * (q.to_float() + 0.5)], cw, n::lo(sd - 80.0, 300.0), ch - 3.0)); }
                    x += cw + 26.0;
                } else {                                                        // folded cloths in a pile
                    let cw = 260.0 + 80.0 * r; if x + cw > xc + iw / 2.0 - 15.0 { break; } let nn = n::lo(5.0, ((room - 20.0) / 34.0).floor()).to_int();
                    for q in 0..nn { m.add(n::block(`cloth${k}_${j}_${q}`, if q % 2 == 0 { n::lagging() } else { n::cloth() }, [x + cw / 2.0, yc - 30.0 + 8.0 * (dice(seed, 10 * k + j + q) - 0.5), zs + 34.0 * (q.to_float() + 0.5)], cw - 8.0 * dice(seed, 7 * q + j), 280.0, 32.0, 10.0)); }
                    x += cw + 30.0;
                } } } }
    m.report("design", #{ bays: nb, shelves: nl });
    m
}
