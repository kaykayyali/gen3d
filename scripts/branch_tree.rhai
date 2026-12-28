// Photorealistic botanical tree/conifer/stump (in realistic mode) or upgraded stylized
// low-poly organic tree (in styled/cartoony mode). Rests flat on Z = 0.
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a photorealistic botanical deciduous tree, conifer pine, or fluted stump (realistic) or stylized organic tree (styled/cartoony)",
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
    let mode = art_style();
    let has_paint = s.contains("paint") && s.paint != ();
    let has_trim = s.contains("trim") && s.trim != ();
    let m = model();

    if mode == "realistic" {
        let m_bark = if has_paint {
            n::paint(s.paint)
        } else {
            mat("M_Tree_Bark", [0.22, 0.16, 0.11], 0.0, 0.90, "bark_fissured")
        };

        if st == "deciduous" {
            let m_deep = if has_trim { n::paint(s.trim) } else { mat("M_Leaf_Deep", [0.08, 0.16, 0.06], 0.0, 0.56, "leaf_broad") };
            let m_mid  = if has_trim { n::paint(s.trim) } else { mat("M_Leaf_Mid",  [0.15, 0.27, 0.10], 0.0, 0.56, "leaf_broad") };
            let m_sun  = if has_trim { n::paint(s.trim) } else { mat("M_Leaf_Sun",  [0.25, 0.36, 0.14], 0.0, 0.56, "leaf_broad") };
            m.add(realistic_deciduous_tree("tree", m_bark, m_deep, m_mid, m_sun, h, cr, dl, seed));
        } else if st == "conifer" {
            let m_deep = if has_trim { n::paint(s.trim) } else { mat("M_Needle_Deep", [0.05, 0.12, 0.06], 0.0, 0.58, "needle_evergreen") };
            let m_mid  = if has_trim { n::paint(s.trim) } else { mat("M_Needle_Mid",  [0.09, 0.19, 0.09], 0.0, 0.58, "needle_evergreen") };
            let m_tip  = if has_trim { n::paint(s.trim) } else { mat("M_Needle_Tip",  [0.15, 0.26, 0.12], 0.0, 0.58, "needle_evergreen") };
            m.add(realistic_conifer_tree("pine", m_bark, m_deep, m_mid, m_tip, h, cr, dl, seed));
        } else {
            let sh = n::lo(h, 1400.0);
            let sr = n::hi(220.0, n::lo(cr * 0.22, sh * 0.42));
            let m_heart = mat("M_Tree_Heartwood", [0.56, 0.42, 0.26], 0.0, 0.72, "sealed_hardwood");
            m.add(realistic_stump("stump", m_bark, m_heart, sh, sr, dl, seed));
        }
    } else {
        // Upgraded stylized / cartoony organic trees: continuous fluted root-flared trunks + richer canopies
        let sides = if dl >= 2 { 16 } else if dl == 1 { 12 } else { 10 };
        let m_bark = if has_paint {
            n::paint(s.paint)
        } else {
            mat("M_Tree_Bark", [0.28, 0.19, 0.12], 0.0, 0.88, "bark_fissured")
        };
        let foliage_of = if st == "conifer" { "needle_evergreen" } else { "leaf_broad" };
        let foliage_rough = if st == "conifer" { 0.58 } else { 0.56 };
        let m_leaf_a = if has_trim {
            n::paint(s.trim)
        } else {
            mat("M_Foliage_A", [0.22, 0.40, 0.16], 0.0, foliage_rough, foliage_of)
        };
        let m_leaf_b = if has_trim {
            n::paint(s.trim)
        } else {
            mat("M_Foliage_B", [0.30, 0.48, 0.20], 0.0, foliage_rough, foliage_of)
        };
        let trunk_r = n::hi(120.0, n::lo(h * 0.064, cr * 0.23));

        if st == "deciduous" {
            let fork_z = h * 0.44;
            let top_z = h * 0.70;
            let lean_x = (dice(seed, 1) - 0.5) * trunk_r * 1.4;
            let lean_y = (dice(seed, 2) - 0.5) * trunk_r * 1.4;
            // Continuous 6-lobe fluted root-flared trunk resting strictly flat on Z = 0
            let trunk_pts = [
                [0.0, 0.0, 0.0],
                [0.0, 0.0, trunk_r * 0.9],
                [lean_x * 0.35, lean_y * 0.35, fork_z * 0.55],
                [lean_x * 0.72, lean_y * 0.72, fork_z],
                [lean_x * 0.55, lean_y * 0.55, top_z]
            ];
            let trunk_rad = [trunk_r * 1.15, trunk_r * 0.96, trunk_r * 0.78, trunk_r * 0.62, trunk_r * 0.30];
            m.add(fluted_branch("trunk", m_bark, trunk_pts, trunk_rad, 0.82, 6, 0.42, 0.055, sides));

            let n_limbs = if dl >= 2 { 6 } else if dl == 1 { 5 } else { 4 };
            let tips = [[lean_x * 0.5, lean_y * 0.5, h * 0.80]];
            let branches = [];
            for i in 0..n_limbs {
                let a = 2.0 * PI() * i.to_float() / n_limbs.to_float() + (dice(seed, 50 + i * 7) - 0.5) * 0.65;
                let lz0 = fork_z * (0.80 + 0.34 * dice(seed, 80 + i));
                let reach = cr * (0.48 + 0.24 * dice(seed, 100 + i));
                let tz = h * (0.60 + 0.20 * dice(seed, 120 + i));
                let tip = [lean_x * 0.5 + reach * a.cos(), lean_y * 0.5 + reach * a.sin(), tz];
                let mid = [lean_x * 0.55 + reach * 0.50 * a.cos(), lean_y * 0.55 + reach * 0.50 * a.sin(), (lz0 + tz) * 0.48];
                branches.push([[[lean_x * 0.62, lean_y * 0.62, lz0], mid, tip], [trunk_r * 0.42, trunk_r * 0.26, trunk_r * 0.13]]);
                tips.push(tip);
                // Add offset sub-cluster anchor for fuller asymmetric stylized crown
                if i % 2 == 0 || dl >= 1 {
                    let sub_a = a + (if i % 2 == 0 { 0.42 } else { -0.42 });
                    let sub_r = reach * 0.72;
                    tips.push([lean_x * 0.5 + sub_r * sub_a.cos(), lean_y * 0.5 + sub_r * sub_a.sin(), tz + cr * 0.14]);
                }
            }
            m.add(branch_skeleton("limbs", m_bark, branches, if dl >= 1 { 8 } else { 6 }));

            let planes = if dl >= 2 { 20 } else if dl == 1 { 14 } else { 9 };
            for i in 0..tips.len() {
                let tp = tips[i];
                let lr = if i == 0 { cr * 0.54 } else { cr * (0.30 + 0.16 * dice(seed, 200 + i)) };
                let squash_z = 0.68 + 0.16 * dice(seed, 300 + i);
                let lobe_m = if i % 2 == 0 { m_leaf_a } else { m_leaf_b };
                m.add(faceted_solid(`canopy_${i}`, lobe_m, [lr, lr * (0.86 + 0.20 * dice(seed, 400 + i)), lr * squash_z], planes, seed * 23 + i * 17, false).moved(tp));
            }
        } else if st == "conifer" {
            let br = [[0.0, 0.0, 0.0], [0.0, 0.0, trunk_r * 0.8], [0.0, 0.0, h * 0.38], [0.0, 0.0, h * 0.92]];
            m.add(fluted_branch("pine_trunk", m_bark, br, [trunk_r * 1.12, trunk_r * 0.92, trunk_r * 0.60, trunk_r * 0.12], 0.78, 6, 0.35, 0.05, sides));

            // Asymmetric tilted serrated star-polygon bough tiers
            let tiers = if dl >= 2 { 7 } else if dl == 1 { 6 } else { 5 };
            let spikes = if dl >= 2 { 11 } else if dl == 1 { 9 } else { 7 };
            for i in 0..tiers {
                let t = i.to_float() / (tiers - 1).to_float();
                let z0 = h * (0.18 + t * 0.64) + (dice(seed, 10 + i) - 0.5) * h * 0.025;
                let z1 = z0 + h * (0.26 - t * 0.08);
                let ro = cr * (0.90 - t * 0.60) * (0.90 + 0.16 * dice(seed, 30 + i));
                let ri = ro * 0.58;
                let bot = star_ring(ro, ri, spikes);
                let top = star_ring(ro * 0.14, ri * 0.14, spikes);
                let tier_m = if i % 2 == 0 { m_leaf_a } else { m_leaf_b };
                let max_tilt = n::lo(6.0, (0.45 * z0 / n::hi(ro, 1.0)) * 57.2957795);
                let tilt_x = (dice(seed, 60 + i) - 0.5) * max_tilt;
                let tilt_y = (dice(seed, 80 + i) - 0.5) * max_tilt;
                let off_x = (dice(seed, 110 + i) - 0.5) * cr * 0.08;
                let off_y = (dice(seed, 130 + i) - 0.5) * cr * 0.08;
                m.add(loft(`bough_${i}`, tier_m, [[bot, z0], [top, z1]])
                    .turned([0.0, 0.0, z0], [0.0, 0.0, 1.0], i.to_float() * 37.0 + dice(seed, 150 + i) * 20.0)
                    .turned([0.0, 0.0, z0], [1.0, 0.0, 0.0], tilt_x)
                    .turned([0.0, 0.0, z0], [0.0, 1.0, 0.0], tilt_y)
                    .moved([off_x, off_y, 0.0]));
            }
        } else {
            let sh = n::lo(h, 1400.0);
            let sr = n::hi(220.0, n::lo(cr * 0.22, sh * 0.42));
            let spts = [[0.0, 0.0, 0.0], [0.0, 0.0, sh * 0.35], [0.0, 0.0, sh]];
            let srad = [sr * 1.15, sr * 0.96, sr * 0.86];
            m.add(fluted_branch("stump", m_bark, spts, srad, 0.95, 6, 0.42, 0.065, sides));
            let m_cut = mat("M_Tree_Heartwood", [0.64, 0.49, 0.30], 0.0, 0.72, "sealed_hardwood");
            m.add(n::drum("cut_face", m_cut, [0.0, 0.0, sh - 8.0], [0.0, 0.0, 1.0], sr * 0.78, 0.0, 16.0, sides));
            if dl >= 1 {
                m.add(n::band("growth_ring_1", m_bark, [0.0, 0.0, sh + 7.0], [0.0, 0.0, 1.0], sr * 0.48, sr * 0.54, 0.0, 4.0, sides));
                m.add(n::band("growth_ring_2", m_bark, [0.0, 0.0, sh + 7.0], [0.0, 0.0, 1.0], sr * 0.20, sr * 0.26, 0.0, 4.0, sides));
            }
        }
    }

    let bb = bounds_of(m);
    // Measure actual trunk root footprint near Z = 0 via horizontal inward surface_hit rays
    let probe_r = n::hi(cr, 800.0) + 600.0;
    let r_min_x = 1e9; let r_max_x = -1e9;
    let r_min_y = 1e9; let r_max_y = -1e9;
    let r_hits = 0;
    for k in 0..8 {
        let a = 2.0 * PI() * k.to_float() / 8.0;
        let ca = a.cos();
        let sa = a.sin();
        let hit = surface_hit(m, [probe_r * ca, probe_r * sa, 8.0], [-ca, -sa, 0.0]);
        if hit != () {
            let hx = hit.pos[0];
            let hy = hit.pos[1];
            if hx < r_min_x { r_min_x = hx; }
            if hx > r_max_x { r_max_x = hx; }
            if hy < r_min_y { r_min_y = hy; }
            if hy > r_max_y { r_max_y = hy; }
            r_hits += 1;
        }
    }
    let root_cx = if r_hits >= 4 { 0.5 * (r_min_x + r_max_x) } else { 0.0 };
    let root_cy = if r_hits >= 4 { 0.5 * (r_min_y + r_max_y) } else { 0.0 };
    let fallback_root = n::hi(180.0, cr * 0.35);
    let root_sx = if r_hits >= 4 { n::hi(120.0, r_max_x - r_min_x) } else { fallback_root };
    let root_sy = if r_hits >= 4 { n::hi(120.0, r_max_y - r_min_y) } else { fallback_root };
    m.site("base", [0.0, 0.0, -1.0], [root_cx, root_cy, 0.0], [root_sx, root_sy]);

    // Derive canopy_top Site directly from actual finished canopy/wood top
    let top_z = bb[1][2];
    let top_x = 0.5 * (bb[0][0] + bb[1][0]);
    let top_y = 0.5 * (bb[0][1] + bb[1][1]);
    let top_sz = [n::lo(cr * 0.45, (bb[1][0] - bb[0][0]) * 0.35), n::lo(cr * 0.45, (bb[1][1] - bb[0][1]) * 0.35)];
    if st == "dead_stump" {
        let z_probe = n::hi(20.0, top_z - 16.0);
        let t_min_x = 1e9; let t_max_x = -1e9;
        let t_min_y = 1e9; let t_max_y = -1e9;
        let t_hits = 0;
        for k in 0..8 {
            let a = 2.0 * PI() * k.to_float() / 8.0;
            let ca = a.cos();
            let sa = a.sin();
            let hit = surface_hit(m, [probe_r * ca, probe_r * sa, z_probe], [-ca, -sa, 0.0]);
            if hit != () {
                let hx = hit.pos[0];
                let hy = hit.pos[1];
                if hx < t_min_x { t_min_x = hx; }
                if hx > t_max_x { t_max_x = hx; }
                if hy < t_min_y { t_min_y = hy; }
                if hy > t_max_y { t_max_y = hy; }
                t_hits += 1;
            }
        }
        if t_hits >= 4 {
            top_x = 0.5 * (t_min_x + t_max_x);
            top_y = 0.5 * (t_min_y + t_max_y);
            top_sz = [n::hi(120.0, (t_max_x - t_min_x) * 0.72), n::hi(120.0, (t_max_y - t_min_y) * 0.72)];
        } else {
            top_x = root_cx;
            top_y = root_cy;
            top_sz = [n::hi(120.0, cr * 0.22), n::hi(120.0, cr * 0.22)];
        }
        let best_stump_z = -1e9;
        for pt in [[top_x, top_y], [top_x - 40.0, top_y], [top_x + 40.0, top_y], [top_x, top_y - 40.0], [top_x, top_y + 40.0]] {
            let z = top_surface_at(m, pt[0], pt[1]);
            if z != () && z > best_stump_z { best_stump_z = z; }
        }
        if best_stump_z > 0.0 { top_z = best_stump_z; }
    } else {
        let best_z = -1e9;
        let z0 = top_surface_at(m, 0.0, 0.0);
        if z0 != () && z0 > best_z { best_z = z0; top_x = 0.0; top_y = 0.0; }
        let span_x = bb[1][0] - bb[0][0];
        let span_y = bb[1][1] - bb[0][1];
        for ix in 0..7 {
            let x = bb[0][0] + span_x * (ix.to_float() + 0.5) / 7.0;
            for iy in 0..7 {
                let y = bb[0][1] + span_y * (iy.to_float() + 0.5) / 7.0;
                let z = top_surface_at(m, x, y);
                if z != () && z > best_z { best_z = z; top_x = x; top_y = y; }
            }
        }
    }
    m.site("canopy_top", [0.0, 0.0, 1.0], [top_x, top_y, top_z], top_sz);

    m.report("branch_tree", #{ style: st, height: h, canopy_r: cr, seed: seed });
    m
}
