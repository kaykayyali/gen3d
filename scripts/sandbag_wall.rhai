// Stacked burlap sandbag defensive wall (straight or curved) or slumped full grain/cement sack pile.
// Alternates two warm burlap cloth materials so every bag reads clearly and stays well inside CSG limits.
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

fn bag_ring(hw, hh, segs) {
    let pts = [];
    for i in 0..segs {
        let a = 2.0 * PI() * i.to_float() / segs.to_float();
        let x = hw * a.cos();
        let y = hh * a.sin();
        // Flatten underside (+Y in local frame since Frame::at along +X maps y = -Z)
        if y > hh * 0.65 { y = hh * 0.72; }
        pts.push([x, y]);
    }
    pts
}

fn sandbag(nm, m, c, bag_l, bag_w, bag_h, segs, yaw_deg) {
    let hl = bag_l * 0.5;
    let hw = bag_w * 0.5;
    let hh = bag_h * 0.5;
    let zc = hh * 0.7488;
    let rings = [
        [[-hl, 0.0, zc], [1.0, 0.0, 0.0], bag_ring(hw * 0.66, hh * 0.28, segs)],
        [[-hl * 0.76, 0.0, zc], [1.0, 0.0, 0.0], bag_ring(hw * 0.96, hh * 0.92, segs)],
        [[0.0, 0.0, zc], [1.0, 0.0, 0.0], bag_ring(hw, hh * 1.04, segs)],
        [[hl * 0.76, 0.0, zc], [1.0, 0.0, 0.0], bag_ring(hw * 0.96, hh * 0.92, segs)],
        [[hl, 0.0, zc], [1.0, 0.0, 0.0], bag_ring(hw * 0.66, hh * 0.28, segs)]
    ];
    loft_frames(nm, m, rings, true).turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], yaw_deg).moved(c)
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
    let segs = if dl >= 2 { 14 } else if dl == 1 { 10 } else { 7 };
    let m_a = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Burlap_A", [0.56, 0.47, 0.34], 0.0, 0.96, "cloth") };
    let m_b = mat("M_Burlap_B", [0.50, 0.42, 0.30], 0.0, 0.96, "cloth");
    let m_c = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { mat("M_Burlap_Cover", [0.42, 0.38, 0.28], 0.0, 0.94, "cloth") };
    let m_twine = n::lagging();
    let m = model();

    let bag_l = 520.0;
    let bag_w = 340.0;
    let bag_h = 162.0;

    if st == "sack_pile" {
        let planes = if dl >= 2 { 20 } else if dl == 1 { 14 } else { 8 };
        let positions = [[0.0, 0.0, 0.0, 260.0], [380.0, 140.0, 0.0, 235.0], [-360.0, 180.0, 0.0, 225.0], [160.0, -320.0, 0.0, 210.0]];
        let n_sacks = n::lo(courses.to_float(), 4.0).round().to_int();
        for i in 0..n_sacks {
            let p = positions[i];
            let r = p[3];
            let sh = r * 1.95;
            let sm = if i % 2 == 0 { m_a } else { m_b };
            m.add(faceted_solid(`sack_body_${i}`, sm, [r, r * 0.88, sh * 0.56], planes, seed * 31 + i * 19, true).moved([p[0], p[1], 0.0]));
            // Gathered neck collar + twine tie + flared sack mouth
            let nz = sh * 0.86;
            m.add(lathe(`sack_neck_${i}`, sm, [p[0], p[1], nz], [0.0, 0.0, 1.0], [
                [0.0, -40.0], [r * 0.44, -20.0], [r * 0.24, 18.0], [r * 0.48, 86.0], [0.0, 72.0]
            ], segs));
            m.add(n::band(`sack_tie_${i}`, m_twine, [p[0], p[1], nz + 8.0], [0.0, 0.0, 1.0], r * 0.20, r * 0.30, 0.0, 18.0, segs));
        }
        m.port("left", [-580.0, 0.0, 240.0], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 360.0, gender: "sym", radius: 60.0 });
        m.port("right", [600.0, 0.0, 240.0], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 360.0, gender: "sym", radius: 60.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [1200.0, 900.0]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, 520.0], [600.0, 500.0]);
        m.report("sandbag_wall", #{ style: st, count: n_sacks, seed: seed });
    } else {
        // Running-bond courses along straight or circular arc
        let total_h = courses.to_float() * (bag_h * 0.84);
        let eff_curve = if st == "curved_bunker" && curve_d == 0.0 { 48.0 } else { curve_d };
        let has_curve = eff_curve.abs() > 2.0;
        let arc_rad = eff_curve * PI() / 180.0;
        let R = if has_curve { len_x / arc_rad } else { 0.0 };

        let cols = n::hi(2.0, (len_x / (bag_l * 0.90)).round()).round().to_int();
        let mut_idx = 0;
        for row in 0..courses {
            let rz = row.to_float() * (bag_h * 0.84);
            let n_row = if row % 2 == 1 { n::hi(2.0, cols - 1.0).round().to_int() } else { cols };
            for col in 0..n_row {
                let u = if n_row == 1 { 0.0 } else { (col.to_float() / (n_row - 1).to_float()) - 0.5 };
                let x_arc = u * (len_x - bag_l * 0.86);
                let jy = (dice(seed, row * 31 + col * 13) - 0.5) * 18.0;
                let jyaw = (dice(seed, row * 17 + col * 29) - 0.5) * 5.0;
                let pos = [x_arc, jy, rz];
                let yaw = jyaw;
                if has_curve {
                    let th = x_arc / R;
                    pos = [R * th.sin(), R * (1.0 - th.cos()) + jy, rz];
                    yaw = -th * 180.0 / PI() + jyaw;
                }
                let bm = if (row + col) % 2 == 0 { m_a } else { m_b };
                // Alternate material + slight shrinkage along pitch so individual bags stay distinct & fast in CSG
                m.add(sandbag(`bag_${row}_${col}`, bm, pos, bag_l * 0.98, bag_w, bag_h, segs, yaw));
                mut_idx += 1;
            }
        }
        // Draped rain cover strip on curved_bunker at medium/hero detail
        if st == "curved_bunker" && dl >= 1 {
            let cw = len_x * 0.62;
            let cz = total_h + 4.0;
            m.add(drape_canopy("top_cover", m_c, [[-cw * 0.5, -bag_w * 0.45, cz], [cw * 0.5, -bag_w * 0.45, cz], [cw * 0.5, bag_w * 0.45, cz], [-cw * 0.5, bag_w * 0.45, cz]], if dl >= 2 { 10 } else { 6 }, 5, 22.0, 6.0, 10.0));
        }

        m.port("left", [-len_x * 0.5, 0.0, total_h * 0.5], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: bag_w, gender: "sym", radius: 64.0 });
        m.port("right", [len_x * 0.5, 0.0, total_h * 0.5], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: bag_w, gender: "sym", radius: 64.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [len_x, bag_w]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, total_h], [len_x * 0.85, bag_w * 0.8]);
        m.report("sandbag_wall", #{ style: st, length: len_x, courses: courses, curve_deg: eff_curve, bags: mut_idx });
    }
    m
}
