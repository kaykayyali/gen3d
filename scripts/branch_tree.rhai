// Stylized low-poly deciduous tree, tiered conifer pine, or flared cut tree stump.
// Uses pure-Rust K7 `branch_skeleton`/`tapered_tube` and K6 `faceted_solid`. Rests flat on Z = 0.
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a stylized low-poly deciduous tree with flared branching trunk, tiered conifer pine, or cut tree stump",
       fits: #{ kind: "tree", min: [600, 600, 600], max: [7400, 7400, 12500], styles: ["industrial", "old works"], ports: [] },
       units: "mm",
       fields: #{
           style: "deciduous, conifer, or dead_stump (deciduous)",
           height: "tree height in mm, 600 to 12000 (5600)",
           canopy_r: "canopy outer radius in mm, 600 to 3600 (2000)",
           seed: "deterministic branching/canopy seed, 1 to 999 (7)",
           paint: "optional bark paint override",
           trim: "optional foliage paint override"
       },
       places: #{ base: "ground root site at Z = 0", canopy_top: "topmost crown site" },
       example: #{ style: "deciduous", height: 5600, canopy_r: 2000, seed: 7 } }
}

fn star_ring(ro, ri, spikes) {
    let pts = [];
    let total = spikes * 2;
    for i in 0..total {
        let a = 2.0 * PI() * i.to_float() / total.to_float();
        let r = if i % 2 == 0 { ro } else { ri };
        pts.push([r * a.cos(), r * a.sin()]);
    }
    pts
}

fn make(s) {
    n::fields(s, ["style", "height", "canopy_r", "seed", "paint", "trim"]);
    let st = n::opt(s, "style", "deciduous");
    let h = n::opt(s, "height", if st == "dead_stump" { 950.0 } else { 5600.0 });
    let cr = n::opt(s, "canopy_r", 2000.0);
    let seed = n::opt(s, "seed", 7.0).round().to_int();
    if st != "deciduous" && st != "conifer" && st != "dead_stump" {
        throw `style must be deciduous, conifer, or dead_stump; not ${st}`;
    }
    if h < 600.0 || h > 12000.0 { throw `height must be 600..12000 mm, not ${h}`; }
    if cr < 600.0 || cr > 3600.0 { throw `canopy_r must be 600..3600 mm, not ${cr}`; }
    if seed < 1 || seed > 999 { throw `seed must be 1..999, not ${seed}`; }

    let dl = detail_level();
    let sides = if dl >= 2 { 14 } else if dl == 1 { 10 } else { 7 };
    let m_bark = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Tree_Bark", [0.28, 0.19, 0.12], 0.0, 0.88, "wood") };
    let m_leaf_a = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { mat("M_Foliage_A", [0.24, 0.42, 0.18], 0.0, 0.82, "wall_paint") };
    let m_leaf_b = mat("M_Foliage_B", [0.32, 0.50, 0.22], 0.0, 0.82, "wall_paint");
    let m = model();

    let trunk_r = n::hi(120.0, n::lo(h * 0.068, cr * 0.24));

    if st == "deciduous" {
        let fork_z = h * 0.46;
        let top_z = h * 0.72;
        let branches = [
            // Main trunk starts vertically on Z = 0 so its base cap rests dead-flush on the ground
            [[[0.0, 0.0, 0.0], [0.0, 0.0, trunk_r * 1.0], [trunk_r * 0.25, -trunk_r * 0.15, fork_z * 0.55], [0.0, 0.0, fork_z], [-trunk_r * 0.2, trunk_r * 0.15, top_z]],
             [trunk_r * 1.18, trunk_r * 0.98, trunk_r * 0.80, trunk_r * 0.64, trunk_r * 0.34]]
        ];
        // Root buttresses flaring onto Z = 0 (kept >= 0 so base never pokes below ground)
        let n_roots = if dl >= 2 { 5 } else { 4 };
        for i in 0..n_roots {
            let a = 2.0 * PI() * i.to_float() / n_roots.to_float() + dice(seed, i * 3) * 0.35;
            let tip_r = trunk_r * 0.16;
            branches.push([
                [[trunk_r * 0.45 * a.cos(), trunk_r * 0.45 * a.sin(), trunk_r * 1.4],
                 [trunk_r * 1.35 * a.cos(), trunk_r * 1.35 * a.sin(), trunk_r * 0.48],
                 [trunk_r * 2.15 * a.cos(), trunk_r * 2.15 * a.sin(), tip_r]],
                [trunk_r * 0.44, trunk_r * 0.32, tip_r]
            ]);
        }
        // Primary limbs (+ upper forks at dl >= 1)
        let n_limbs = if dl >= 2 { 5 } else { 4 };
        let tips = [[0.0, 0.0, h * 0.78]];
        for i in 0..n_limbs {
            let a = 2.0 * PI() * i.to_float() / n_limbs.to_float() + dice(seed, 50 + i * 7) * 0.55;
            let lz0 = fork_z * (0.85 + 0.22 * dice(seed, 80 + i));
            let reach = cr * (0.52 + 0.18 * dice(seed, 100 + i));
            let tz = h * (0.64 + 0.14 * dice(seed, 120 + i));
            let tip = [reach * a.cos(), reach * a.sin(), tz];
            let mid = [reach * 0.54 * a.cos(), reach * 0.54 * a.sin(), (lz0 + tz) * 0.52];
            branches.push([[[0.0, 0.0, lz0], mid, tip], [trunk_r * 0.42, trunk_r * 0.26, trunk_r * 0.14]]);
            tips.push(tip);
        }
        m.add(branch_skeleton("trunk", m_bark, branches, sides));

        // Faceted foliage canopy lobes on each branch tip + crown
        let planes = if dl >= 2 { 22 } else if dl == 1 { 14 } else { 8 };
        for i in 0..tips.len() {
            let tp = tips[i];
            let lr = if i == 0 { cr * 0.56 } else { cr * (0.36 + 0.12 * dice(seed, 200 + i)) };
            let lobe_m = if i % 2 == 0 { m_leaf_a } else { m_leaf_b };
            m.add(faceted_solid(`canopy_${i}`, lobe_m, [lr, lr * 0.94, lr * 0.74], planes, seed * 23 + i * 17, false).moved(tp));
        }
    } else if st == "conifer" {
        let br = [[0.0, 0.0, 0.0], [0.0, 0.0, h * 0.35], [0.0, 0.0, h * 0.92]];
        m.add(tapered_tube("pine_trunk", m_bark, br, [trunk_r * 1.15, trunk_r * 0.65, trunk_r * 0.12], sides));
        // Root flare at Z = 0
        let n_roots = if dl >= 1 { 4 } else { 0 };
        for i in 0..n_roots {
            let a = 2.0 * PI() * i.to_float() / n_roots.to_float();
            m.add(tapered_tube(`pine_root_${i}`, m_bark,
                [[trunk_r * 0.3 * a.cos(), trunk_r * 0.3 * a.sin(), trunk_r * 1.1], [trunk_r * 1.8 * a.cos(), trunk_r * 1.8 * a.sin(), 0.0]],
                [trunk_r * 0.42, trunk_r * 0.15], 8));
        }
        // Serrated star-polygon bough tiers
        let tiers = if dl >= 2 { 6 } else if dl == 1 { 5 } else { 4 };
        let spikes = if dl >= 2 { 11 } else if dl == 1 { 9 } else { 7 };
        for i in 0..tiers {
            let t = i.to_float() / (tiers - 1).to_float();
            let z0 = h * (0.20 + t * 0.62);
            let z1 = z0 + h * (0.26 - t * 0.08);
            let ro = cr * (0.86 - t * 0.56);
            let ri = ro * 0.62;
            let bot = star_ring(ro, ri, spikes);
            let top = star_ring(ro * 0.16, ri * 0.16, spikes);
            let tier_m = if i % 2 == 0 { m_leaf_a } else { m_leaf_b };
            m.add(loft(`bough_${i}`, tier_m, [[bot, z0], [top, z1]]).turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], i.to_float() * 23.0));
        }
    } else {
        // dead_stump
        let sh = n::lo(h, 1400.0);
        let sr = n::hi(220.0, n::lo(cr * 0.22, sh * 0.42));
        let branches = [
            [[[0.0, 0.0, 0.0], [0.0, 0.0, sh * 0.45], [0.0, 0.0, sh]], [sr * 1.32, sr * 0.96, sr * 0.88]]
        ];
        for i in 0..5 {
            let a = 2.0 * PI() * i.to_float() / 5.0 + dice(seed, i * 11) * 0.28;
            let tip_r = sr * 0.16;
            branches.push([
                [[sr * 0.4 * a.cos(), sr * 0.4 * a.sin(), sh * 0.46],
                 [sr * 1.38 * a.cos(), sr * 1.38 * a.sin(), sh * 0.22],
                 [sr * 2.05 * a.cos(), sr * 2.05 * a.sin(), tip_r]],
                [sr * 0.48, sr * 0.34, tip_r]
            ]);
        }
        m.add(branch_skeleton("stump", m_bark, branches, sides));
        // Lighter heartwood cut face & growth rings
        let m_cut = mat("M_Heartwood", [0.64, 0.49, 0.30], 0.0, 0.72, "wood");
        m.add(n::drum("cut_face", m_cut, [0.0, 0.0, sh - 8.0], [0.0, 0.0, 1.0], sr * 0.80, 0.0, 16.0, sides));
        if dl >= 1 {
            m.add(n::band("growth_ring_1", m_bark, [0.0, 0.0, sh + 7.0], [0.0, 0.0, 1.0], sr * 0.48, sr * 0.54, 0.0, 4.0, sides));
            m.add(n::band("growth_ring_2", m_bark, [0.0, 0.0, sh + 7.0], [0.0, 0.0, 1.0], sr * 0.20, sr * 0.26, 0.0, 4.0, sides));
        }
    }

    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [cr * 0.8, cr * 0.8]);
    m.site("canopy_top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [cr * 0.5, cr * 0.5]);
    m.report("branch_tree", #{ style: st, height: h, canopy_r: cr, seed: seed });
    m
}
