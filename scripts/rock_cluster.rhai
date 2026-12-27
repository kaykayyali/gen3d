// Planar-faceted stone boulder cluster, stratified cliff outcrop, or glowing hexagonal crystal deposit.
// Uses pure-Rust K6 `faceted_solid`; rests flat on Z = 0 with embeddable base and top Sites.
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a planar-faceted stone boulder cluster, stratified cliff outcrop, or glowing hexagonal crystal deposit on cleaved basalt plinth",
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

// Multi-faceted hexagonal crystal prism with slight mid-shaft flare and crisp pyramidal termination point.
fn crystal_prism(nm, m, o, dir, r, h, sides, phase) {
    let ud = vunit(dir);
    let make_ring = |rad, ph| {
        let pts = [];
        for i in 0..sides {
            let a = ph + 2.0 * PI() * i.to_float() / sides.to_float();
            pts.push([rad * a.cos(), rad * a.sin()]);
        }
        pts
    };
    let r0 = make_ring.call(r * 0.96, phase);
    let r1 = make_ring.call(r * 1.04, phase);
    let r2 = make_ring.call(r * 0.92, phase);
    let r3 = make_ring.call(n::hi(2.0, r * 0.05), phase);
    loft_frames(nm, m, [
        [o, ud, r0],
        [n::at(o, ud, h * 0.42), ud, r1],
        [n::at(o, ud, h * 0.74), ud, r2],
        [n::at(o, ud, h), ud, r3]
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
    let planes = if dl >= 2 { 24 } else if dl == 1 { 18 } else { 12 };
    let m_rock = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Granite_Mid", [0.38, 0.39, 0.40], 0.0, 0.90, "stone") };
    let m_dark = mat("M_Basalt_Dark", [0.20, 0.21, 0.23], 0.0, 0.88, "stone");
    let m_slate = mat("M_Slate_Cool", [0.30, 0.32, 0.31], 0.0, 0.92, "stone");
    let m = model();

    if st == "boulder" {
        // Dramatic geological height/width contrast: tall monolith + shoulder + low foreground slab + side rocks + scree
        let hero_r = [w * 0.32, d * 0.32, h * 0.62];
        m.add(faceted_solid("rock_main", m_rock, hero_r, planes, seed * 13, true).moved([-w * 0.04, d * 0.06, 0.0]));
        if cnt >= 2 {
            // Leaning secondary shoulder boulder tucked against the right flank
            let s_r = [w * 0.23, d * 0.25, h * 0.39];
            m.add(faceted_solid("rock_shoulder", m_slate, s_r, planes - 2, seed * 23 + 7, true).moved([w * 0.25, -d * 0.04, 0.0]));
        }
        if cnt >= 3 {
            // Low wide foreground slab grounding the cluster silhouette
            let slab_r = [w * 0.27, d * 0.19, h * 0.21];
            m.add(faceted_solid("rock_slab", m_rock, slab_r, planes - 2, seed * 37 + 11, true).moved([-w * 0.06, -d * 0.24, 0.0]));
        }
        if cnt >= 4 {
            // Companion left boulder
            let c_r = [w * 0.19, d * 0.21, h * 0.30];
            m.add(faceted_solid("rock_side", m_dark, c_r, planes - 2, seed * 43 + 19, true).moved([-w * 0.29, -d * 0.06, 0.0]));
        }
        for i in 4..cnt {
            let ang = 2.0 * PI() * (i.to_float() / cnt.to_float()) + dice(seed, i * 3) * 0.65;
            let dist = n::lo(w, d) * (0.28 + 0.14 * dice(seed, i * 5));
            let sc = 0.28 + 0.24 * dice(seed, i * 7);
            let sub_r = [hero_r[0] * sc * 1.15, hero_r[1] * sc, hero_r[2] * sc * 0.72];
            let sub_m = if i % 2 == 0 { m_slate } else { m_dark };
            m.add(faceted_solid(`rock_${i}`, sub_m, sub_r, planes - 2, seed * 17 + i * 29, true)
                .moved([dist * ang.cos(), dist * ang.sin(), 0.0]));
        }
        // Angular scree chips tucked around boulder bases at game/hero detail
        if dl >= 1 {
            let n_chips = if dl >= 2 { 6 } else { 3 };
            for i in 0..n_chips {
                let ang = 2.0 * PI() * (i.to_float() + 0.25) / n_chips.to_float() + dice(seed, i * 19) * 0.3;
                let cr = n::lo(w, d) * (0.065 + 0.03 * dice(seed, i * 23));
                let cm = if i % 2 == 0 { m_dark } else { m_slate };
                m.add(faceted_solid(`scree_${i}`, cm, [cr * 1.3, cr * 0.9, cr * 0.58], 9, seed * 41 + i * 7, true)
                    .moved([w * 0.39 * ang.cos(), d * 0.36 * ang.sin(), 0.0]));
            }
        }
    } else if st == "cliff" {
        // Bold stepped stratified outcrop with dark recessed shadow crevices and overhanging upper ledge
        let tiers = if dl >= 2 { 4 } else { 3 };
        let tier_h = h / tiers.to_float();
        let lean_x = (dice(seed, 5) - 0.5) * 0.18;
        let lean_y = -0.14;
        for i in 0..tiers {
            let t = i.to_float() / tiers.to_float();
            // Slight flare at upper overhang strata for authentic cliff silhouette
            let flare = if i == tiers - 1 { 1.06 } else { 1.0 - t * 0.16 };
            let sc_x = flare;
            let sc_y = flare * (1.0 - t * 0.12);
            let off_x = (dice(seed, i * 11) - 0.5) * w * 0.14 + lean_x * w * t;
            let off_y = (dice(seed, i * 13) - 0.5) * d * 0.10 + lean_y * d * t;
            let rz = tier_h * 0.58;
            let z0 = i.to_float() * tier_h * 0.72;
            let sm = if i % 2 == 0 { m_rock } else { m_slate };
            m.add(faceted_solid(`strata_${i}`, sm, [w * 0.46 * sc_x, d * 0.40 * sc_y, rz], planes, seed * 31 + i * 19, true)
                .moved([off_x, off_y, z0]));
            if i < tiers - 1 {
                // Recessed dark shadow crevice slab binding adjacent strata layers
                m.add(faceted_solid(`crevice_${i}`, m_dark, [w * 0.38 * sc_x, d * 0.31 * sc_y, tier_h * 0.28], 12, seed * 53 + i * 13, true)
                    .moved([off_x * 0.9, off_y * 0.9, z0 + tier_h * 0.56]));
            }
        }
        // Grounded base buttress rocks at game/hero detail
        if dl >= 1 {
            m.add(faceted_solid("cliff_buttress_l", m_dark, [w * 0.19, d * 0.20, h * 0.24], 12, seed * 61 + 3, true).moved([-w * 0.34, -d * 0.14, 0.0]));
            m.add(faceted_solid("cliff_buttress_r", m_slate, [w * 0.18, d * 0.18, h * 0.18], 12, seed * 67 + 9, true).moved([w * 0.33, -d * 0.18, 0.0]));
        }
    } else {
        // crystal_deposit: wide cleaved dark basalt plinth erupting with sharp hexagonal faceted crystal spires
        let m_crys = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { glow("M_Crystal_Teal", [0.14, 0.90, 0.86], 2.6) };
        let base_h = n::lo(h * 0.28, 280.0);
        m.add(faceted_solid("crystal_plinth", m_dark, [w * 0.46, d * 0.44, base_h * 0.65], planes, seed * 19, true));
        if dl >= 1 {
            // Flanking fractured stone wedges gripping the crystal base
            m.add(faceted_solid("plinth_wedge_l", m_slate, [w * 0.20, d * 0.20, base_h * 0.48], 10, seed * 29 + 5, true).moved([-w * 0.28, -d * 0.14, 0.0]));
            m.add(faceted_solid("plinth_wedge_r", m_slate, [w * 0.18, d * 0.18, base_h * 0.42], 10, seed * 31 + 9, true).moved([w * 0.29, d * 0.12, 0.0]));
        }

        let spire_r = n::lo(w, d) * 0.135;
        let main_ph = dice(seed, 3) * PI() / 3.0;
        // Central tall hero hexagonal prism with sharp pyramidal termination
        m.add(crystal_prism("crystal_main", m_crys, [0.0, 0.0, base_h * 0.42], [0.03, -0.04, 1.0], spire_r, h * 0.88, 6, main_ph));

        // Mid tilted radiating cluster (6 at dl==0, 6..8 at dl==1, 6..8 at dl==2)
        let n_mid = if dl >= 1 { n::hi(6.0, cnt.to_float() + 2.0).round().to_int() } else { 6 };
        for i in 0..n_mid {
            let a = 2.0 * PI() * i.to_float() / n_mid.to_float() + dice(seed, i * 9) * 0.35;
            let tilt = 0.26 + 0.26 * dice(seed, i * 5);
            let dir = [tilt * a.cos(), tilt * a.sin(), 1.0];
            let pr = spire_r * (0.52 + 0.26 * dice(seed, i * 13));
            let ph = h * (0.42 + 0.28 * dice(seed, i * 17));
            let ox = spire_r * 0.95 * a.cos();
            let oy = spire_r * 0.95 * a.sin();
            let fph = dice(seed, i * 23) * PI() / 3.0;
            m.add(crystal_prism(`crystal_mid_${i}`, m_crys, [ox, oy, base_h * 0.34], dir, pr, ph, 6, fph));
        }

        // Sharp low radiating micro shards at hero detail (total spires: 7 draft, 7..9 game, 11..13 hero)
        if dl >= 2 {
            let n_micro = 4;
            for i in 0..n_micro {
                let a = 2.0 * PI() * (i.to_float() + 0.5) / n_micro.to_float() + dice(seed, i * 31) * 0.45;
                let tilt = 0.44 + 0.24 * dice(seed, i * 37);
                let dir = [tilt * a.cos(), tilt * a.sin(), 1.0];
                let pr = spire_r * (0.28 + 0.14 * dice(seed, i * 41));
                let ph = h * (0.20 + 0.14 * dice(seed, i * 43));
                let ox = spire_r * 1.65 * a.cos();
                let oy = spire_r * 1.65 * a.sin();
                let fph = dice(seed, i * 47) * PI() / 3.0;
                m.add(crystal_prism(`crystal_shard_${i}`, m_crys, [ox, oy, base_h * 0.30], dir, pr, ph, 6, fph));
            }
        }
    }

    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, d]);
    m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [w * 0.4, d * 0.4]);
    m.report("rock_cluster", #{ style: st, size: sz, count: cnt, seed: seed });
    m
}
