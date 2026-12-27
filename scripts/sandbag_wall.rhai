// Stacked burlap sandbag defensive wall (straight or curved) or slumped full grain/cement sack pile.
// Uses pure-Rust XPBD soft-body simulation (`sim_cloth_bag` for pinched lying sandbags and tied
// standing grain sacks, `sim_cloth_sheet` for the curved_bunker draped rain cover).
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a straight or curved stacked burlap sandbag defensive wall or slumped full grain/cement sack pile",
       fits: #{ kind: "sandbag", min: [900, 380, 300], max: [3800, 1400, 1400], styles: ["industrial", "old works"], ports: ["left", "right"] },
       units: "mm",
       fields: #{
           style: "straight_wall, curved_bunker, or sack_pile (straight_wall)",
           length: "wall length along X in mm, 900 to 3600 (2200)",
           courses: "number of stacked sandbag courses, 2 to 6 (4)",
           curve_deg: "arc bend angle in degrees for wall styles, -90 to 90 (0)",
           seed: "deterministic bag jitter seed, 1 to 999 (5)",
           paint: "optional burlap color override",
           trim: "optional rain-cover/twine override"
       },
       places: #{ base: "ground contact site at Z = 0", top: "top parapet resting site" },
       example: #{ style: "straight_wall", length: 2200, courses: 4, curve_deg: 0, seed: 5 } }
}

fn arc_pt(s, off, z, R, has_curve) {
    if has_curve {
        let th = s / R;
        let cs = th.cos();
        let sn = th.sin();
        // Tangent is [cs, sn]; radial normal across wall width is [-sn, cs]
        [R * sn - sn * off, R * (1.0 - cs) + cs * off, z]
    } else {
        [s, off, z]
    }
}

fn make(s) {
    n::fields(s, ["style", "length", "courses", "curve_deg", "seed", "paint", "trim"]);
    let st = n::opt(s, "style", "straight_wall");
    let len_x = n::opt(s, "length", 2200.0);
    let courses = n::opt(s, "courses", 4.0).round().to_int();
    let curve_d = n::opt(s, "curve_deg", if st == "curved_bunker" { 48.0 } else { 0.0 });
    let seed = n::opt(s, "seed", 5.0).round().to_int();
    if st != "straight_wall" && st != "curved_bunker" && st != "sack_pile" {
        throw `style must be straight_wall, curved_bunker, or sack_pile; not ${st}`;
    }
    if len_x < 900.0 || len_x > 3600.0 { throw `length must be 900..3600 mm, not ${len_x}`; }
    if courses < 2 || courses > 6 { throw `courses must be 2..6, not ${courses}`; }
    if curve_d < -90.0 || curve_d > 90.0 { throw `curve_deg must be -90..90, not ${curve_d}`; }
    if seed < 1 || seed > 999 { throw `seed must be 1..999, not ${seed}`; }

    let dl = detail_level();
    let bag_nu = if dl >= 2 { 16 } else if dl == 1 { 12 } else { 8 };
    let bag_nv = if dl >= 2 { 10 } else if dl == 1 { 8 } else { 6 };
    let twine_segs = if dl >= 2 { 14 } else if dl == 1 { 10 } else { 8 };
    let m_a = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Burlap_A", [0.56, 0.47, 0.34], 0.0, 0.96, "cloth") };
    let m_b = mat("M_Burlap_B", [0.50, 0.42, 0.30], 0.0, 0.96, "cloth");
    let m_c = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { mat("M_Burlap_Cover", [0.42, 0.38, 0.28], 0.0, 0.94, "cloth") };
    let m_twine = n::lagging();
    let m = model();

    let bag_l = 520.0;
    let bag_w = 340.0;
    let bag_h = 162.0;
    let course_pitch = bag_h * 0.62;

    if st == "sack_pile" {
        // Varied slumped upright grain/cement sacks with tied cinched necks and twine bands
        let specs = [
            [0.0, 0.0, 500.0, 440.0, 680.0, 12.0],
            [390.0, 130.0, 455.0, 405.0, 600.0, -34.0],
            [-365.0, 175.0, 440.0, 390.0, 560.0, 52.0],
            [145.0, -325.0, 420.0, 380.0, 520.0, -18.0]
        ];
        let n_sacks = n::hi(3.0, n::lo(courses.to_float(), 4.0)).round().to_int();
        let s_nu = if dl >= 2 { 18 } else if dl == 1 { 14 } else { 10 };
        let s_nv = if dl >= 2 { 26 } else if dl == 1 { 18 } else { 14 };
        for i in 0..n_sacks {
            let sp = specs[i];
            let sl = sp[2];
            let sw = sp[3];
            let sh = sp[4];
            let syaw = sp[5] + (dice(seed, i * 41 + 7) - 0.5) * 28.0;
            let sm = if i % 2 == 0 { m_a } else { m_b };
            let s_seed = seed * 37 + i * 19 + 3;
            m.add(
                sim_cloth_bag(`sack_body_${i}`, sm, sl, sw, sh, s_nu, s_nv, s_seed, true)
                    .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], syaw)
                    .moved([sp[0], sp[1], 0.0])
            );
            // Twine tie collar wrapped snugly around the XPBD cinched neck (~0.784 * height)
            let min_w = n::lo(sl, sw);
            let neck_r = min_w * 0.195;
            let tie_z = sh * 0.784 - 10.0;
            m.add(n::band(`sack_tie_${i}`, m_twine, [sp[0], sp[1], tie_z], [0.0, 0.0, 1.0], neck_r * 0.76, neck_r * 1.18, 0.0, 20.0, twine_segs));
        }
        m.port("left", [-580.0, 0.0, 240.0], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 360.0, gender: "sym", radius: 60.0 });
        m.port("right", [600.0, 0.0, 240.0], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 360.0, gender: "sym", radius: 60.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [1200.0, 900.0]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, 680.0], [600.0, 500.0]);
        m.report("sandbag_wall", #{ style: st, count: n_sacks, seed: seed });
    } else {
        // Tightly overlapping staggered running-bond courses of XPBD pinched burlap sandbags
        let top_z = (courses - 1).to_float() * course_pitch + bag_h;
        let eff_curve = if st == "curved_bunker" && curve_d == 0.0 { 48.0 } else { curve_d };
        let has_curve = eff_curve.abs() > 2.0;
        let arc_rad = eff_curve * PI() / 180.0;
        let R = if has_curve { len_x / arc_rad } else { 0.0 };

        let cols = n::hi(2.0, (len_x / (bag_l * 0.88)).round()).round().to_int();
        let mut_idx = 0;
        for row in 0..courses {
            // Bottom course sits dead-flush at Z = 0.0
            let rz = row.to_float() * course_pitch;
            let n_row = if row % 2 == 1 { n::hi(2.0, cols - 1.0).round().to_int() } else { cols };
            for col in 0..n_row {
                let u = if n_row == 1 { 0.0 } else { (col.to_float() / (n_row - 1).to_float()) - 0.5 };
                let s_arc = u * (len_x - bag_l * 0.84);
                let jy = (dice(seed, row * 31 + col * 13) - 0.5) * 16.0;
                let jyaw = (dice(seed, row * 17 + col * 29) - 0.5) * 6.0;
                let jlen = bag_l * (0.96 + (dice(seed, row * 11 + col * 23) - 0.5) * 0.06);
                let pos = arc_pt(s_arc, jy, rz, R, has_curve);
                let yaw = if has_curve { (s_arc / R) * 180.0 / PI() + jyaw } else { jyaw };
                let bm = if (row + col) % 2 == 0 { m_a } else { m_b };
                let b_seed = seed * 97 + row * 31 + col * 13 + 1;
                m.add(
                    sim_cloth_bag(`bag_${row}_${col}`, bm, jlen, bag_w, bag_h, bag_nu, bag_nv, b_seed, false)
                        .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], yaw)
                        .moved(pos)
                );
                mut_idx += 1;
            }
        }

        // Curved XPBD draped rain cover seated cleanly above settled top bag domes
        if st == "curved_bunker" && dl >= 1 {
            let cw = len_x * 0.68;
            let cu = if dl >= 2 { 15 } else { 11 };
            let cv = if dl >= 2 { 9 } else { 7 };
            let settled_h = bag_h * 0.87;
            let cover_z = (courses - 1).to_float() * course_pitch + settled_h + 14.0;
            let grid = [];
            for i in 0..cu {
                let u = i.to_float() / (cu - 1).to_float();
                let s_arc = (u - 0.5) * cw;
                let row_pts = [];
                for j in 0..cv {
                    let v = j.to_float() / (cv - 1).to_float();
                    let ov = v * 2.0 - 1.0;
                    let aov = ov.abs();
                    let sign = if ov < 0.0 { -1.0 } else { 1.0 };
                    let off = 0.0;
                    let z = cover_z;
                    if aov <= 0.42 {
                        off = (ov / 0.42) * (bag_w * 0.50);
                        z = cover_z;
                    } else {
                        let k = (aov - 0.42) / 0.58;
                        off = sign * (bag_w * 0.50 + k * 28.0);
                        z = cover_z - k * (bag_h * 1.40);
                    }
                    row_pts.push(arc_pt(s_arc, off, z, R, has_curve));
                }
                grid.push(row_pts);
            }

            // Curved-arc crest capsule colliders matching the actual top course domes
            let caps = [];
            let n_segs = 5;
            for k in 0..n_segs {
                let s0 = ((k.to_float() / n_segs.to_float()) - 0.5) * (cw * 1.04);
                let s1 = (((k + 1).to_float() / n_segs.to_float()) - 0.5) * (cw * 1.04);
                for side_off in [-bag_w * 0.28, bag_w * 0.28] {
                    let a = arc_pt(s0, side_off, cover_z - 36.0, R, has_curve);
                    let b = arc_pt(s1, side_off, cover_z - 36.0, R, has_curve);
                    caps.push([a, b, 32.0]);
                }
            }

            // Pin along the centerline crest so the cover hugs the curved wall with natural draped flanks
            let mid_v = (cv - 1) / 2;
            let pins = [
                [0, mid_v],
                [cu / 4, mid_v],
                [cu / 2, mid_v],
                [(3 * cu) / 4, mid_v],
                [cu - 1, mid_v]
            ];
            m.add(sim_cloth_sheet(
                "bunker_cover",
                m_c,
                grid, pins,
                caps, [], 0.0,
                1.018, 9810.0,
                [80.0, 180.0, 0.0],
                0.22,
                if dl >= 2 { 65 } else { 45 },
                10.0,
                seed * 53 + 7
            ));
        }

        m.port("left", [-len_x * 0.5, 0.0, top_z * 0.5], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: bag_w, gender: "sym", radius: 64.0 });
        m.port("right", [len_x * 0.5, 0.0, top_z * 0.5], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: bag_w, gender: "sym", radius: 64.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [len_x, bag_w]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, top_z], [len_x * 0.85, bag_w * 0.8]);
        m.report("sandbag_wall", #{ style: st, length: len_x, courses: courses, curve_deg: eff_curve, bags: mut_idx });
    }
    m
}
