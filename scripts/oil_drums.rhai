// Steel oil drums of 200 litres on a stillage of angle iron: each drum with two rolling hoops, rolled chimes, a sunk head,
// a bung and a vent. One to four in a row. The middle is the origin in x and y, the floor is z = 0.
import "_works" as n;
fn help() {
    #{ role: "archetype", makes: "one to four steel oil drums on a steel stillage",
       fits: #{ kind: "drums", min: [720, 720, 1100], max: [2600, 1500, 1800], clear: 600, styles: ["industrial", "old works"], ports: [] },
       units: "mm",
       fields: #{ box: "[width, depth, height] (1400, 800, 1200)", seed: "another number, other paints and which way the bungs stand" },
       example: #{ box: [1400, 800, 1200], seed: 3 } }
}
fn make(s) {
    n::fields(s, ["box"]);
    let b = n::opt(s, "box", [1400.0, 800.0, 1200.0]).map(|x| num(x)); let w = b[0]; let d = b[1]; let h = b[2]; let seed = n::opt(s, "seed", 1.0);
    if w < 720.0 || d < 720.0 || h < 1100.0 { throw `the box ${b} is too small for a drum: it takes 720 x 720 x 1100`; }
    let st = n::steel(); let bs = n::bright(); let Z = [0.0, 0.0, 1.0]; let m = model();
    let R = 292.0; let H = 880.0; let nd = n::lo(4.0, ((w - 60.0) / (2.0 * R + 30.0)).floor()).to_int(); let pitch = 2.0 * R + 30.0; let sh = 150.0; let sl = pitch * nd.to_float() + 40.0; let sw = 2.0 * R + 60.0;
    // the stillage: two angle rails, cross bars, feet
    for g in [-1.0, 1.0] { m.add(n::crate(`rail${g}`, st, [0.0, g * (sw / 2.0 - 30.0), sh - 30.0], sl, 60.0, 8.0)); m.add(n::crate(`rail_web${g}`, st, [0.0, g * (sw / 2.0 - 4.0), sh - 4.0], sl, 8.0, 60.0)); }
    let nc = nd + 1; for i in 0..nc { let x = -sl / 2.0 + 30.0 + (sl - 60.0) * i.to_float() / nd.to_float();
        m.add(n::crate(`cross${i}`, st, [x, 0.0, sh - 38.0], 50.0, sw - 16.0, 8.0));
        for g in [-1.0, 1.0] { m.add(n::crate(`foot${i}_${g}`, st, [x, g * (sw / 2.0 - 30.0), (sh - 34.0) / 2.0], 50.0, 50.0, sh - 34.0)); m.add(n::crate(`foot_plate${i}_${g}`, st, [x, g * (sw / 2.0 - 30.0), 4.0], 110.0, 110.0, 8.0)); } }
    let paints = ["oxblood", "galv", "steel", "bone", "iron"];
    for i in 0..nd { let x = -pitch * (nd - 1).to_float() / 2.0 + pitch * i.to_float(); let pm = n::paint(paints[(dice(seed, i + 1) * 5.0).to_int() % 5]); let O = [x, 0.0, sh - 26.0];
        let c = 12.0;                                                        // the chime stands 12 over the head
        m.add(lathe(`drum${i}`, pm, O, Z, [[0.0, c], [R - 14.0, c], [R - 14.0, 0.0], [R, 0.0], [R + 4.0, 6.0], [R + 4.0, 20.0], [R, 26.0], [R, 0.31 * H], [R + 9.0, 0.31 * H + 14.0], [R + 9.0, 0.31 * H + 34.0], [R, 0.31 * H + 48.0], [R, 0.64 * H], [R + 9.0, 0.64 * H + 14.0], [R + 9.0, 0.64 * H + 34.0], [R, 0.64 * H + 48.0], [R, H - 26.0], [R + 4.0, H - 20.0], [R + 4.0, H - 6.0], [R, H], [R - 14.0, H], [R - 14.0, H - c], [0.0, H - c]], 32));
        let a = 2.0 * PI() * dice(seed, i + 20); let bx = x + 0.68 * R * a.cos(); let by = 0.68 * R * a.sin(); let zt = sh - 26.0 + H - c;
        m.add(lathe(`bung${i}`, bs, [bx, by, zt - 1.0], Z, [[0.0, 0.0], [36.0, 0.0], [36.0, 8.0], [28.0, 8.0], [28.0, 12.0], [0.0, 12.0]], 12)); m.add(n::hex(`bung_key${i}`, bs, [bx, by, zt + 10.0], Z, 22.0, 8.0));
        m.add(lathe(`vent${i}`, bs, [x - 0.68 * R * a.cos(), -0.68 * R * a.sin(), zt - 1.0], Z, [[0.0, 0.0], [18.0, 0.0], [18.0, 9.0], [0.0, 9.0]], 10)); }
    m.report("design", #{ drums: nd });
    m
}
