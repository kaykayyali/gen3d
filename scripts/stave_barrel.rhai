// A staved wooden barrel: bent planks held by iron hoops, with a boarded lid or a sunk head, bung and tap.
// The staves are one skin with a groove at every joint. Stands on the ends of its staves at Z = 0; the front looks along -Y.
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a bilged wooden barrel of separate-looking staves under riveted iron hoops, with a hinged boarded lid or a sunk head, clamps, a bung and a tap",
       fits: #{ kind: "vessel", min: [320, 320, 400], max: [1300, 1300, 1700], styles: ["old works", "rustic"], ports: [] },
       units: "mm",
       fields: #{
           height: "overall height in mm, 400 to 1600 (880)",
           belly: "diameter at the middle in mm, 320 to 1200 (650)",
           ends: "diameter at both ends in mm, 0.7 to 0.95 of the belly (533)",
           staves: "number of staves, 12 to 32 (24)",
           hoops: "number of hoops, 4 to 8 (6), or their middles as a list of heights from 0 to 1",
           hoop_w: "height of a hoop in mm, 20 to 90 (45)",
           lid: "true for a boarded lid that turns on its back edge, false for a sunk head (false)",
           open_deg: "how far the lid stands open, 0 to 110 (0)",
           clamps: "true for two iron clamps that hold the lid at the front; needs lid (false)",
           bung: "true for a bung in the belly (true)",
           tap: "true for a brass tap near the foot (false)",
           wood: "colour of the staves, #rrggbb, or a paint name (wood)",
           lid_wood: "colour of the lid and the bung, the same way (the staves')",
           iron: "colour of hoops and clamps, the same way (iron)",
           clamp: "colour of clamps and ring pull, the same way (the hoops')",
           trim: "colour of rivets, the same way (bright)",
           handle: "colour of the tap's handle, the same way (oxblood)",
           bung_rim: "colour of the ring round the bung, the same way (iron)",
           brass: "colour of the tap, the same way (brass)",
           wood_of: "what the wood is made of, a name in materials.yaml (wood)",
           lid_of: "what the lid and the bung are made of (the staves')",
           trim_of: "what the tap is made of (brass)",
           iron_of: "what hoops, clamps and rivets are made of (cast_iron)",
           seed: "not used"
       },
       moves: "the lid turns on its back edge",
       example: #{ height: 880, belly: 650, ends: 533, staves: 24, hoops: 6, tap: true } }
}

fn channel(hex, i) {
    let c = parse_int(hex.sub_string(i, 2), 16).to_float() / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055) ** 2.4 }
}
fn colour(name, c, metal, rough, of) {
    if !c.starts_with("#") { return n::paint(c); }
    if c.len() != 7 { throw `a colour is #rrggbb or a paint name, not ${c}`; }
    mat(name, [channel(c, 1), channel(c, 3), channel(c, 5)], metal, rough, of)
}
fn within(what, v, lo, hi) { if v < lo || v > hi { throw `${what} must be ${lo}..${hi}, not ${v}`; } v }
fn yes(s, k, d) { if s.contains(k) && s[k] != () { s[k] } else { d } }
// a point on the wall: r out, a degrees round from the front towards +X, z up
fn on(r, a, z) { [r * (a * PI() / 180.0).sin(), -r * (a * PI() / 180.0).cos(), z] }

fn make(s) {
    n::fields(s, ["height", "belly", "ends", "staves", "hoops", "hoop_w", "lid", "open_deg", "clamps", "bung", "tap", "wood", "lid_wood", "iron", "clamp", "trim", "handle", "bung_rim", "brass", "wood_of", "lid_of", "trim_of", "iron_of"]);
    let h = within("height", n::opt(s, "height", 880.0), 400.0, 1600.0);
    let belly = within("belly", n::opt(s, "belly", 650.0), 320.0, 1200.0);
    let ends = n::opt(s, "ends", belly * 0.82);
    within("ends over belly", ends / belly, 0.7, 0.95);
    let k = within("staves", n::opt(s, "staves", 24.0), 12.0, 32.0).round().to_int();
    let hw = within("hoop_w", n::opt(s, "hoop_w", 45.0), 20.0, 90.0);
    let lid = yes(s, "lid", false);
    let deg = within("open_deg", n::opt(s, "open_deg", 0.0), 0.0, 110.0);
    let clamps = yes(s, "clamps", false);
    if clamps && !lid { throw "clamps hold a lid: set lid to true"; }
    let at = [];
    if type_of(s["hoops"] ?? 6) == "array" { for v in s.hoops { at.push(within("a hoop's height", num(v), 0.02, 0.98)); } }
    else {
        let c = within("hoops", n::opt(s, "hoops", 6.0), 4.0, 8.0).round().to_int();
        // two groups that leave the belly free
        let half = c / 2;
        for i in 0..half { let t = i.to_float() / (half - 1).to_float(); at.push(0.055 + 0.29 * t); at.push(0.945 - 0.29 * t); }
        if c % 2 == 1 { at.push(0.5); }
    }
    let wood_nm = yes(s, "wood", "wood");
    let of = yes(s, "wood_of", "wood");
    let iron_of = yes(s, "iron_of", "cast_iron");
    let mw = colour("M_BarrelStave", wood_nm, 0.0, 0.75, of);
    let ml = colour("M_BarrelLid", yes(s, "lid_wood", wood_nm), 0.0, 0.75, yes(s, "lid_of", of));
    let mi = colour("M_BarrelIron", yes(s, "iron", "iron"), 0.6, 0.6, iron_of);
    let mc = if s.contains("clamp") { colour("M_BarrelClamp", s.clamp, 0.6, 0.6, iron_of) } else { mi };
    let mt = colour("M_BarrelRivet", yes(s, "trim", "bright"), 0.9, 0.4, iron_of);
    let dl = detail_level();
    let R = |z| ends / 2.0 + (belly - ends) / 2.0 * (PI() * z / h).sin();

    let m = model();
    let thick = n::lo(38.0, belly * 0.05);
    let lid_t = if lid { 36.0 } else { 0.0 };
    let top = h - lid_t;

    // ---- staves: one skin, a groove at every joint, the top open down to the head
    let across = if dl >= 2 { 4 } else { 2 };
    let levels = if dl >= 2 { 20 } else if dl == 1 { 14 } else { 10 };
    let gw = n::hi(3.0, belly * 0.006) * std::style_scale(1.0, 1.2, 1.5);
    let gd = gw * 1.3;
    let half = 180.0 / k.to_float();
    let outline = |r, inner| {
        let pts = [];
        for i in 0..k {
            let mid = half + 2.0 * half * i.to_float();   // a joint looks to the front
            let lip = half - gw / r * 180.0 / PI();
            pts.push([mid - half, if inner { r } else { r - gd }]);
            for j in 0..=across { pts.push([mid - lip + 2.0 * lip * j.to_float() / across.to_float(), r]); }
        }
        pts.map(|q| [q[1] * (q[0] * PI() / 180.0).sin(), -q[1] * (q[0] * PI() / 180.0).cos()])
    };
    let up = [0.0, 0.0, 1.0];
    let rows = [];
    for i in 0..=levels { let z = top * i.to_float() / levels.to_float(); rows.push([[0.0, 0.0, z], up, outline.call(R.call(z), false)]); }
    let deep = if lid { h * 0.45 } else { n::lo(45.0, h * 0.06) };
    for z in [top, top - deep] { rows.push([[0.0, 0.0, z], up, outline.call(R.call(top) - thick, true)]); }
    m.add(loft_frames("staves", mw, rows, true));

    // ---- hoops, tight on the bulge, with rivets round them
    let sides = if dl >= 2 { 72 } else if dl == 1 { 48 } else { 36 };
    let proud = n::hi(4.0, belly * 0.012) * std::style_scale(1.0, 1.1, 1.3);
    let no = 0;
    for f in at {
        let zc = n::lo(f * h, top - 4.0 - hw / 2.0);   // a hoop stays under the lid and its hooks
        let z0 = zc - hw / 2.0; let z1 = z0 + hw;
        let a = R.call(z0); let b = R.call(z1);
        m.add(lathe(`hoop_${no}`, mi, [0.0, 0.0, 0.0], up, [[a - gd - 4.0, z0], [a + proud, z0], [b + proud, z1], [b - gd - 4.0, z1]], sides));
        {
            let rr = n::lo(hw * 0.18, 12.0);
            for j in 0..10 { let p = on(R.call(zc) + proud - rr * 0.35, -46.0 + 36.0 * j.to_float(), zc); m.add(ball(`rivet_${no}_${j}`, mt, p, rr)); }
        }
        no += 1;
    }

    // ---- clamps: straps that follow the staves
    let ca = 43.0;
    let cw = n::lo(56.0, belly * 0.06);
    let ct = proud + 10.0;
    let strap = |nm, pts, a| {
        // a profile in [out, up], given width and stood at a
        extrude(nm, mc, pts, cw).moved([0.0, 0.0, -cw / 2.0]).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).turned([0.0, 0.0, 0.0], up, a - 90.0)
    };
    let rl = R.call(h) - 24.0 * belly / 927.0;
    if clamps {
        for g in [-1.0, 1.0] {
            let pts = []; let back = [];
            for i in 0..=5 { let z = h - 0.094 * h + (top - 2.0 - (h - 0.094 * h)) * i.to_float() / 5.0; pts.push([R.call(z) + ct, z]); back.push([R.call(z) - 6.0, z]); }
            back.reverse();
            m.add(strap.call(`clamp_${g}`, pts + back, g * ca));
            let z = n::lo(h * 0.934, top - 6.0 - n::lo(13.0, cw * 0.24));   // clear of the lid's hook
            m.add(ball(`clamp_rivet_${g}`, mt, on(R.call(z) + ct - 3.0, g * ca, z), n::lo(13.0, cw * 0.24)));
        }
    }

    // ---- lid: boards with grooves between them, on the stave ends
    if lid {
        let boards = 4;
        let w = 2.0 * rl / boards.to_float();
        let piv = [0.0, R.call(top), top];
        let parts = [lathe("lid_board", ml, [0.0, 0.0, top + 0.5], up, [[0.0, 0.0], [rl, 0.0], [rl, lid_t - 8.0], [0.0, lid_t - 8.0]], sides)];
        for i in 0..boards {
            let x0 = -rl + w * i.to_float() + if i > 0 { gw / 2.0 } else { 0.0 };
            let x1 = -rl + w * (i + 1).to_float() - if i < boards - 1 { gw / 2.0 } else { 0.0 };
            let pts = [];
            let e = |x| (n::hi(0.0, rl * rl - x * x)).sqrt() - 0.5;
            let steps = 8;
            for j in 0..=steps { let x = x0 + (x1 - x0) * j.to_float() / steps.to_float(); if e.call(x) > 0.5 { pts.push([x, -e.call(x)]); } else { pts.push([x, 0.0]); } }
            for j in 0..=steps { let x = x1 - (x1 - x0) * j.to_float() / steps.to_float(); if e.call(x) > 0.5 { pts.push([x, e.call(x)]); } }
            parts.push(extrude(`lid_board_${i}`, ml, pts, 10.0).moved([0.0, 0.0, h - 10.0]));
        }
        let ring_r = belly * 0.054;
        let c = [belly * 0.115, belly * 0.066, h + 5.0];
        let hoop = [];
        for j in 0..18 { let a = 2.0 * PI() * j.to_float() / 18.0; hoop.push([c[0] + ring_r * a.cos(), c[1] + ring_r * a.sin(), c[2]]); }
        parts.push(loop_tube("lid_pull", mc, hoop, belly * 0.011, 10));
        if clamps {
            for g in [-1.0, 1.0] {
                let o = R.call(top) + ct;
                parts.push(strap.call(`lid_hook_${g}`, [[rl - 62.0, h - 4.0], [rl + 2.0, h - 4.0], [rl + 2.0, top + 2.0], [o, top + 2.0], [o, h + 12.0], [rl - 62.0, h + 12.0]], g * ca));
            }
        }
        parts = parts.map(|p| p.turned(piv, [1.0, 0.0, 0.0], -deg));
        m.add(parts);
        m.turns(parts, piv, [-1.0, 0.0, 0.0], -deg, 110.0 - deg);
    }

    // ---- bung and tap
    if yes(s, "bung", true) {
        let z = h * 0.49; let r = R.call(z); let a = -9.5; let q = belly * 0.056;
        m.add(rod("bung_rim", colour("M_BarrelBungRim", yes(s, "bung_rim", "iron"), 0.0, 0.7, yes(s, "lid_of", of)), on(r - 14.0, a, z), on(r + 6.0, a, z), q, 20));
        m.add(rod("bung_plug", ml, on(r - 8.0, a, z), on(r + 14.0, a, z), q * 0.62, 16));
    }
    if yes(s, "tap", false) {
        let br = colour("M_BarrelBrass", yes(s, "brass", "brass"), 1.0, 0.35, yes(s, "trim_of", "brass")); let red = colour("M_BarrelTap", yes(s, "handle", "oxblood"), 0.0, 0.5, "enamel");
        let z = h * 0.2; let r = R.call(z); let a = 6.2; let u = belly * 0.0296;
        let out = r + 4.2 * u;
        m.add(rod("tap_pipe", br, on(r - 10.0, a, z), on(out, a, z), u, 18));
        m.add(lathe("tap_spout", br, on(out - 1.3 * u, a, z - 2.8 * u), up, [[0.0, 0.0], [0.6 * u, 0.0], [0.95 * u, 2.6 * u], [0.0, 2.6 * u]], 16));
        m.add(rod("tap_stem", br, on(out - 1.6 * u, a, z), on(out - 1.6 * u, a, z + 1.4 * u), 0.45 * u, 12));
        m.add(slab("tap_handle", red, 2.9 * u, 0.95 * u, 1.8 * u, 4.0, 3.0).turned([0.0, 0.0, 0.0], up, a).moved(on(out - 1.6 * u, a, z + 1.1 * u)));
    }
    if !lid { m.site("top", up, [0.0, 0.0, h], [ends * 0.7, ends * 0.7]); }
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [ends * 0.7, ends * 0.7]);
    m.report("barrel", #{ height: h, belly: belly, ends: ends, staves: k, hoops: at.len() });
    m
}
