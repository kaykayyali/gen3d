// Planar-faceted granite boulder cluster, stratified cliff outcrop, or glowing mineral crystal deposit.
// Uses pure-Rust K6 `faceted_solid`; rests flat on Z = 0 with embeddable base and top Sites.
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a planar-faceted granite boulder cluster, stratified cliff outcrop, or glowing hexagonal crystal deposit on stone plinth",
       fits: #{ kind: "rock", min: [400, 400, 250], max: [6000, 6000, 5000], styles: ["industrial", "old works"], ports: [] },
       units: "mm",
       fields: #{
           style: "boulder, cliff, or crystal_deposit (boulder)",
           size: "[width, depth, height] in mm, 400..6000 x 400..6000 x 250..5000 ([1800, 1400, 1150])",
           count: "number of boulder/crystal cluster members, 1 to 6 (4)",
           seed: "deterministic layout seed, 1 to 999 (11)",
           paint: "optional rock paint override",
           trim: "optional crystal/strata accent override"
       },
       places: #{ base: "embeddable flat bottom site at Z = 0", top: "highest ledge/crest site" },
       example: #{ style: "boulder", size: [1800, 1400, 1150], count: 4, seed: 11 } }
}

fn crystal_prism(nm, m, o, dir, r, h, sides) {
    let ud = vunit(dir);
    let ring = [];
    for i in 0..sides {
        let a = 2.0 * PI() * i.to_float() / sides.to_float();
        ring.push([r * a.cos(), r * a.sin()]);
    }
    let tip = [];
    for i in 0..sides {
        let a = 2.0 * PI() * i.to_float() / sides.to_float();
        tip.push([r * 0.14 * a.cos(), r * 0.14 * a.sin()]);
    }
    let mid = [];
    for i in 0..sides {
        let a = 2.0 * PI() * i.to_float() / sides.to_float();
        mid.push([r * 0.90 * a.cos(), r * 0.90 * a.sin()]);
    }
    loft_frames(nm, m, [
        [o, ud, ring],
        [n::at(o, ud, h * 0.72), ud, mid],
        [n::at(o, ud, h), ud, tip]
    ], true)
}

fn make(s) {
    n::fields(s, ["style", "size", "count", "seed", "paint", "trim"]);
    let st = n::opt(s, "style", "boulder");
    let sz = n::opt(s, "size", [1800.0, 1400.0, 1150.0]);
    let cnt = n::opt(s, "count", 4.0).round().to_int();
    let seed = n::opt(s, "seed", 11.0).round().to_int();
    if st != "boulder" && st != "cliff" && st != "crystal_deposit" {
        throw `style must be boulder, cliff, or crystal_deposit; not ${st}`;
    }
    let w = sz[0]; let d = sz[1]; let h = sz[2];
    if w < 400.0 || w > 6000.0 || d < 400.0 || d > 6000.0 || h < 250.0 || h > 5000.0 {
        throw `size must be 400..6000 x 400..6000 x 250..5000 mm, not ${w} x ${d} x ${h}`;
    }
    if cnt < 1 || cnt > 6 { throw `count must be 1..6, not ${cnt}`; }
    if seed < 1 || seed > 999 { throw `seed must be 1..999, not ${seed}`; }

    let dl = detail_level();
    let planes = if dl >= 2 { 26 } else if dl == 1 { 16 } else { 10 };
    let m_rock = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Granite_Mid", [0.40, 0.41, 0.42], 0.0, 0.90, "concrete") };
    let m_dark = mat("M_Basalt_Dark", [0.22, 0.23, 0.25], 0.0, 0.88, "concrete");
    let m = model();

    if st == "boulder" {
        let hero_r = [w * 0.34, d * 0.36, h * 0.62];
        m.add(faceted_solid("rock_main", m_rock, hero_r, planes, seed * 13, true));
        for i in 1..cnt {
            let ang = 2.0 * PI() * (i.to_float() / cnt.to_float()) + dice(seed, i * 3) * 0.7;
            let dist = n::lo(w, d) * (0.24 + 0.14 * dice(seed, i * 5));
            let sc = 0.38 + 0.32 * dice(seed, i * 7);
            let sub_r = [hero_r[0] * sc * 1.15, hero_r[1] * sc, hero_r[2] * sc * 0.82];
            let dx = dist * ang.cos();
            let dy = dist * ang.sin();
            m.add(faceted_solid(`rock_${i}`, if i % 2 == 0 { m_rock } else { m_dark }, sub_r, planes - 2, seed * 17 + i * 29, true).moved([dx, dy, 0.0]));
        }
        // Small scree chips at game/hero detail
        if dl >= 1 {
            let n_chips = if dl >= 2 { 5 } else { 3 };
            for i in 0..n_chips {
                let ang = 2.0 * PI() * (i.to_float() + 0.3) / n_chips.to_float();
                let cr = n::lo(w, d) * 0.085;
                m.add(faceted_solid(`scree_${i}`, m_dark, [cr * 1.2, cr, cr * 0.65], 8, seed * 41 + i * 7, true)
                    .moved([w * 0.38 * ang.cos(), d * 0.38 * ang.sin(), 0.0]));
            }
        }
    } else if st == "cliff" {
        let tiers = if dl >= 2 { 4 } else { 3 };
        let tier_h = h / tiers.to_float();
        for i in 0..tiers {
            let t = i.to_float() / tiers.to_float();
            let sc_x = 1.0 - t * 0.24;
            let sc_y = 1.0 - t * 0.28;
            let off_x = (dice(seed, i * 11) - 0.5) * w * 0.16;
            let off_y = (dice(seed, i * 13) - 0.5) * d * 0.14;
            let rz = tier_h * 0.72;
            let z0 = i.to_float() * tier_h * 0.78;
            m.add(faceted_solid(`strata_${i}`, if i % 2 == 0 { m_rock } else { m_dark }, [w * 0.48 * sc_x, d * 0.42 * sc_y, rz], planes, seed * 31 + i * 19, true)
                .moved([off_x, off_y, z0]));
        }
    } else {
        // crystal_deposit: basalt plinth + radiating hexagonal glow prisms
        let m_crys = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { glow("M_Crystal_Teal", [0.14, 0.90, 0.86], 2.6) };
        let base_h = n::lo(h * 0.28, 300.0);
        m.add(faceted_solid("crystal_plinth", m_dark, [w * 0.44, d * 0.42, base_h * 0.68], planes, seed * 19, true));
        let n_prisms = n::hi(5.0, cnt.to_float() + (if dl >= 2 { 4.0 } else if dl == 1 { 2.0 } else { 0.0 })).round().to_int();
        // Central hero spire
        let spire_r = n::lo(w, d) * 0.12;
        m.add(crystal_prism("crystal_main", m_crys, [0.0, 0.0, base_h * 0.45], [0.04, -0.05, 1.0], spire_r, h * 0.86, 6));
        for i in 1..n_prisms {
            let a = 2.0 * PI() * (i.to_float() - 1.0) / (n_prisms - 1).to_float() + dice(seed, i * 9) * 0.35;
            let tilt = 0.28 + 0.32 * dice(seed, i * 5);
            let dir = [tilt * a.cos(), tilt * a.sin(), 1.0];
            let pr = spire_r * (0.48 + 0.34 * dice(seed, i * 13));
            let ph = h * (0.36 + 0.34 * dice(seed, i * 17));
            let ox = spire_r * 0.9 * a.cos();
            let oy = spire_r * 0.9 * a.sin();
            m.add(crystal_prism(`crystal_${i}`, m_crys, [ox, oy, base_h * 0.38], dir, pr, ph, 6));
        }
    }

    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, d]);
    m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [w * 0.4, d * 0.4]);
    m.report("rock_cluster", #{ style: st, size: sz, count: cnt, seed: seed });
    m
}
