// Stacked burlap sandbag defensive wall (straight or curved) or slumped full grain/cement sack pile.
// Uses pure-Rust XPBD coupled multi-body settling (`sim_cloth_wall` with BVH-draped `bunker_cover`
// and 18 preserved separable bags) and upright folded-mouth sacks (`sim_cloth_bag_ex`) with
// helical `cord_hemp` neck ties seated cleanly on the deformed neck contour.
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
    let bag_nu = if dl >= 2 { 14 } else if dl == 1 { 12 } else { 8 };
    let bag_nv = if dl >= 2 { 16 } else if dl == 1 { 12 } else { 8 };
    let has_paint = s.contains("paint") && s.paint != ();
    let has_trim = s.contains("trim") && s.trim != ();
    let m_a = if has_paint { n::paint(s.paint) } else { mat("M_Burlap_A", [0.56, 0.47, 0.34], 0.0, 0.94, "burlap_jute") };
    let m_b = if has_paint { n::paint(s.paint) } else { mat("M_Burlap_B", [0.50, 0.42, 0.30], 0.0, 0.94, "burlap_jute") };
    let m_c = if has_trim { n::paint(s.trim) } else { mat("M_Burlap_Cover", [0.42, 0.38, 0.28], 0.0, 0.94, "canvas_heavy") };
    let m_twine_a = mat("M_Burlap_Cord_A", [0.58, 0.50, 0.35], 0.0, 0.92, "cord_hemp");
    let m_twine_b = mat("M_Burlap_Cord_B", [0.58, 0.50, 0.35], 0.0, 0.92, "cord_hemp");
    let m = model();

    let bag_l = 520.0;
    let bag_w = 340.0;
    let bag_h = 162.0;
    let course_pitch = bag_h * 0.66;

    if st == "sack_pile" {
        // Varied slumped upright grain/cement sacks with folded annular mouths and helical cord ties
        let specs = [
            [0.0, 0.0, 500.0, 440.0, 680.0, 12.0],
            [465.0, 155.0, 455.0, 405.0, 600.0, -34.0],
            [-440.0, 200.0, 440.0, 390.0, 560.0, 52.0],
            [185.0, -455.0, 420.0, 380.0, 520.0, -18.0]
        ];
        let n_sacks = n::hi(3.0, n::lo(courses.to_float(), 4.0)).round().to_int();
        let s_nu = if dl >= 2 { 28 } else if dl == 1 { 20 } else { 14 };
        let s_nv = if dl >= 2 { 32 } else if dl == 1 { 30 } else { 22 };
        let cord_r = 2.8;
        let cord_turns = 1.5;
        let pts_per_turn = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 12 };
        let cord_sides = if dl >= 1 { 4 } else { 3 };
        let total_pts = (cord_turns * pts_per_turn.to_float()).round().to_int();

        for i in 0..n_sacks {
            let sp = specs[i];
            let sl = sp[2];
            let sw = sp[3];
            let sh = sp[4];
            let syaw = sp[5] + (dice(seed, i * 41 + 7) - 0.5) * 28.0;
            let sm = if i % 2 == 0 { m_a } else { m_b };
            let s_seed = seed * 37 + i * 19 + 3;
            let bag_res = sim_cloth_bag_ex(`sack_body_${i}`, sm, #{
                upright: true,
                length: sl,
                width: sw,
                height: sh,
                nu: s_nu,
                nv: s_nv,
                seed: s_seed,
                fill_fraction: 0.86,
                granular_stiffness: 0.72,
                seam_stiffness: 0.90,
                friction: 0.60,
                closure: "tied_neck"
            });

            let sack_part = bag_res.part
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], syaw)
                .moved([sp[0], sp[1], 0.0]);
            m.add(sack_part);
            m.separable(sack_part);
            m.region(sack_part, `sack_${i}`);

            // Transform neck center into world coordinates and trace exact surface_hit at each azimuth & height
            let m_tw = if i < 2 { m_twine_a } else { m_twine_b };
            let nc_w = vadd(turn_point(bag_res.neck_center, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], syaw), [sp[0], sp[1], 0.0]);
            let pitch_dz = 6.0;
            let fall_r = bag_res.neck_radius_mm * 0.85;
            let half_step = PI() / pts_per_turn.to_float();
            let chord_margin = 1.0 / half_step.cos();
            let cord_pts = [];
            for k in 0..=total_pts {
                let t = k.to_float() / total_pts.to_float();
                let th = 2.0 * PI() * cord_turns * t;
                let ux = th.cos();
                let uy = th.sin();
                let zk = nc_w[2] + (t - 0.5) * 2.0 * pitch_dz;
                let r_req = 0.0;
                let any_hit = false;
                for dth in [-half_step, -half_step * 0.5, 0.0, half_step * 0.5, half_step] {
                    let ths = th + dth;
                    let uxs = ths.cos();
                    let uys = ths.sin();
                    for dz_frac in [-0.90, -0.45, 0.0, 0.45, 0.90] {
                        let dz = cord_r * dz_frac;
                        let rad_dz = cord_r * (1.0 - dz_frac * dz_frac).sqrt();
                        let hit_res = surface_hit(sack_part, [nc_w[0] + uxs * 360.0, nc_w[1] + uys * 360.0, zk + dz], [-uxs, -uys, 0.0]);
                        if hit_res != () {
                            let hr = (hit_res.pos[0] - nc_w[0]) * uxs + (hit_res.pos[1] - nc_w[1]) * uys;
                            let cand = hr * chord_margin + rad_dz + 0.48;
                            if !any_hit || cand > r_req { r_req = cand; any_hit = true; }
                        }
                    }
                }
                let r_safe = if any_hit { r_req } else { (fall_r + cord_r) * chord_margin };
                cord_pts.push([nc_w[0] + ux * r_safe, nc_w[1] + uy * r_safe, zk]);
            }
            m.add(tube(`sack_tie_${i}`, m_tw, cord_pts, cord_r, cord_sides));

            if dl >= 1 {
                // Knot bulge & twin short tail ends seated directly onto the outer wrap
                let k_pt = cord_pts[cord_pts.len() - 1];
                let k_rad = n::unit([k_pt[0] - nc_w[0], k_pt[1] - nc_w[1], 0.0]);
                let k_tan = [-k_rad[1], k_rad[0], 0.0];
                let knot_c = vadd(k_pt, vmul(k_rad, cord_r * 0.45));
                m.add(rod(`sack_knot_${i}`, m_tw, vsub(knot_c, vmul(k_tan, 5.5)), vadd(knot_c, vmul(k_tan, 5.5)), cord_r * 1.28, cord_sides));
                for sgn in [-1.0, 1.0] {
                    let t_pts = [
                        knot_c,
                        vadd(knot_c, vadd(vmul(k_rad, 13.0), vadd(vmul(k_tan, sgn * 12.0), [0.0, 0.0, -18.0])))
                    ];
                    m.add(tube(`sack_tail_${i}_${sgn.round().to_int()}`, m_tw, t_pts, cord_r * 0.72, cord_sides));
                }
            }
        }
        let bnd = bounds_of(m);
        let top_z = bnd[1][2];
        m.port("left", [bnd[0][0], 0.0, 240.0], [-1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 360.0, gender: "sym", radius: 60.0 });
        m.port("right", [bnd[1][0], 0.0, 240.0], [1.0, 0.0, 0.0], #{ kind: "barrier_chain", size: 360.0, gender: "sym", radius: 60.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [1200.0, 900.0]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, top_z], [600.0, 500.0]);
        m.report("sandbag_wall", #{ style: st, count: n_sacks, seed: seed });
    } else {
        // Arc-length running bond packing with half-bag stagger and shortened flush end bags (4+5+4+5 = 18 bags at default length)
        let eff_curve = if st == "curved_bunker" && curve_d == 0.0 { 48.0 } else { curve_d };
        let has_curve = eff_curve.abs() > 2.0;
        let arc_rad = eff_curve * PI() / 180.0;
        let R = if has_curve { len_x / arc_rad } else { 0.0 };

        let n_even = n::hi(2.0, (len_x / bag_l).round()).round().to_int();
        let full_len = len_x / n_even.to_float();
        let bag_specs = [];
        let b_idx = 0;

        for row in 0..courses {
            let rz = row.to_float() * course_pitch;
            let is_odd = row % 2 == 1;
            let n_row = if is_odd { n_even + 1 } else { n_even };
            for col in 0..n_row {
                let s_arc = 0.0;
                let base_len = full_len;
                if is_odd {
                    if col == 0 {
                        s_arc = -len_x * 0.5 + full_len * 0.25;
                        base_len = full_len * 0.50;
                    } else if col == n_row - 1 {
                        s_arc = len_x * 0.5 - full_len * 0.25;
                        base_len = full_len * 0.50;
                    } else {
                        s_arc = -len_x * 0.5 + col.to_float() * full_len;
                        base_len = full_len;
                    }
                } else {
                    s_arc = -len_x * 0.5 + (col.to_float() + 0.5) * full_len;
                    base_len = full_len;
                }
                let jy = (dice(seed, row * 31 + col * 13) - 0.5) * 14.0;
                let jyaw = (dice(seed, row * 17 + col * 29) - 0.5) * 5.0;
                let jlen = base_len * (0.985 + (dice(seed, row * 11 + col * 23) - 0.5) * 0.025);
                let pos = arc_pt(s_arc, jy, rz, R, has_curve);
                let yaw = if has_curve { (s_arc / R) * 180.0 / PI() + jyaw } else { jyaw };
                let bm = if (row + col) % 2 == 0 { m_a } else { m_b };
                let b_seed = seed * 97 + row * 31 + col * 13 + 1;
                let b_name = if st == "curved_bunker" { `bunker_bag_${b_idx}` } else { `wall_bag_${b_idx}` };
                let b_nu = if is_odd && (col == 0 || col == n_row - 1) { n::hi(8.0, (bag_nu.to_float() * 0.65).round()).round().to_int() } else { bag_nu };

                bag_specs.push(#{
                    name: b_name,
                    mat: bm,
                    course: row,
                    center_xy: [pos[0], pos[1]],
                    yaw_deg: yaw,
                    base_z_hint: rz,
                    length: jlen,
                    width: bag_w,
                    height: bag_h,
                    nu: b_nu,
                    nv: bag_nv,
                    seed: b_seed,
                    fill_fraction: 0.86 + (dice(seed, row * 37 + col * 19) - 0.5) * 0.06,
                    granular_stiffness: 0.78,
                    seam_stiffness: 0.94,
                    friction: 0.62,
                    closure: "sewn_seam"
                });
                b_idx += 1;
            }
        }

        // Curved BVH-colliding rain cover for curved_bunker — preserved at ALL detail levels including draft (dl == 0)
        let cover_opt = ();
        if st == "curved_bunker" {
            let cw = len_x * 0.94;
            let cu = if dl >= 2 { 25 } else if dl == 1 { 23 } else { 13 };
            let cv = if dl >= 2 { 15 } else if dl == 1 { 15 } else { 9 };
            let cover_z = (courses - 1).to_float() * course_pitch + bag_h * 0.925;
            let grid = [];
            let rest_uv_mm = [];
            for i in 0..cu {
                let u = i.to_float() / (cu - 1).to_float();
                let s_arc = (u - 0.5) * cw;
                let u_mm = u * cw;
                let row_pts = [];
                let uv_row = [];
                let v_acc = 0.0;
                let prev_ov = [0.0, 0.0];
                for j in 0..cv {
                    let v = j.to_float() / (cv - 1).to_float();
                    let ov = v * 2.0 - 1.0;
                    let aov = ov.abs();
                    let sign = if ov < 0.0 { -1.0 } else { 1.0 };
                    let off = 0.0;
                    let z = cover_z;
                    if aov <= 0.45 {
                        off = (ov / 0.45) * (bag_w * 0.50);
                        z = cover_z;
                    } else {
                        let k = (aov - 0.45) / 0.55;
                        off = sign * (bag_w * 0.50 + k * 34.0);
                        z = cover_z - k * (bag_h * 1.12);
                    }
                    if j > 0 {
                        let doff = off - prev_ov[0];
                        let dz = z - prev_ov[1];
                        v_acc += (doff * doff + dz * dz).sqrt();
                    }
                    prev_ov = [off, z];
                    row_pts.push(arc_pt(s_arc, off, z, R, has_curve));
                    uv_row.push([u_mm, v_acc]);
                }
                grid.push(row_pts);
                rest_uv_mm.push(uv_row);
            }
            cover_opt = #{
                name: "bunker_cover",
                mat: m_c,
                grid_init: grid,
                rest_uv_mm: rest_uv_mm,
                pins: [],
                wind: [0.0, 20.0, 0.0],
                slack: 1.035,
                bend_stiff: 0.02,
                iters: if dl >= 2 { 160 } else if dl == 1 { 120 } else { 80 },
                thickness: 3.8,
                seed: seed * 53 + 7
            };
        }

        let wall = sim_cloth_wall(bag_specs, #{
            floor_z: 0.0,
            settle_iters: if dl >= 2 { 20 } else if dl == 1 { 16 } else { 12 },
            cover: cover_opt
        });

        for b in wall.bags {
            m.add(b.part);
            m.separable(b.part);
            m.region(b.part, b.part.name);
        }
        if wall.cover != () {
            m.add(wall.cover.part);
        }

        let top_z = bounds_of(m)[1][2];
        let mid_z = top_z * 0.5;
        let left_pos = arc_pt(-len_x * 0.5, 0.0, mid_z, R, has_curve);
        let right_pos = arc_pt(len_x * 0.5, 0.0, mid_z, R, has_curve);
        let th_l = if has_curve { (-len_x * 0.5) / R } else { 0.0 };
        let th_r = if has_curve { (len_x * 0.5) / R } else { 0.0 };
        let left_dir = [-th_l.cos(), -th_l.sin(), 0.0];
        let right_dir = [th_r.cos(), th_r.sin(), 0.0];

        m.port("left", left_pos, left_dir, #{ kind: "barrier_chain", size: bag_w, gender: "sym", radius: 64.0 });
        m.port("right", right_pos, right_dir, #{ kind: "barrier_chain", size: bag_w, gender: "sym", radius: 64.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [len_x, bag_w]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, top_z], [len_x * 0.45, bag_w * 0.72]);
        m.report("sandbag_wall", #{
            style: st,
            length: len_x,
            courses: courses,
            curve_deg: eff_curve,
            bags: b_idx,
            max_bag_penetration_mm: wall.max_bag_penetration_mm,
            max_cover_gap_mm: wall.max_cover_gap_mm,
            cover_penetration_mm: wall.cover_penetration_mm
        });
    }
    m
}
