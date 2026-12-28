// Modular straight or curved linear path deck segment (`road_2lane`, `rail_track`, `conveyor_bed`)
// via profile_sweep with matching start/end `path_end` ports. Lies on Z = 0, runs along +Y.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a modular straight or curved linear path deck (2-lane road with curbs/sidewalks, gravel ballast rail track, or roller conveyor bed) with matching end ports",
       fits: #{ kind: "path_deck", min: [400, 1000, 120], max: [12000, 12000, 1200], styles: ["industrial", "old works"], ports: ["start", "end"] },
       units: "mm",
       fields: #{
           mode: "road_2lane, rail_track, or conveyor_bed (road_2lane)",
           length: "centerline arc length along +Y in mm, 1200 to 8000 (4000)",
           turn_deg: "total horizontal bend angle in degrees, -90 to 90 (0)",
           curbs: "true to add raised curbs and sidewalks on road_2lane (true)",
           markings: "true to add dashed center lane stripes on road_2lane (true)",
           paint: "optional override for primary deck/frame paint",
           trim: "optional override for curbs/rails/rollers paint"
       },
       places: #{ top: "deck top surface site centered at mid-span" },
       example: #{ mode: "road_2lane", length: 4000, turn_deg: 0, curbs: true, markings: true } }
}

// Convert intuitive [x_right, z_up] CCW section into profile_sweep along +Y (where Frame::at has x=+X, y=-Z).
fn up_prof(pts2) {
    let out = [];
    let i = pts2.len();
    while i > 0 {
        i -= 1;
        out.push([pts2[i][0], -pts2[i][1]]);
    }
    out
}

// Compute sampled centerline points [[x, y, z], ...] and tangent dirs [[tx, ty, 0], ...] for length L and turn_deg.
fn sample_path(len_y, turn_deg, segs) {
    let pts = [];
    let tans = [];
    let n = if segs < 2 { 2 } else { segs };
    if turn_deg.abs() < 0.5 {
        for i in 0..=n {
            let t = i.to_float() / n.to_float();
            pts.push([0.0, len_y * t, 0.0]);
            tans.push([0.0, 1.0, 0.0]);
        }
    } else {
        let ang = turn_deg * PI() / 180.0;
        let R = len_y / ang; // signed radius (+ = turns right toward +X)
        for i in 0..=n {
            let th = ang * i.to_float() / n.to_float();
            pts.push([R * (1.0 - th.cos()), R * th.sin(), 0.0]);
            tans.push([th.sin(), th.cos(), 0.0]);
        }
    }
    #{ pts: pts, tans: tans }
}

fn make(s) {
    n::fields(s, ["mode", "length", "turn_deg", "curbs", "markings", "paint", "trim"]);
    let mode = n::opt(s, "mode", "road_2lane");
    if mode != "road_2lane" && mode != "rail_track" && mode != "conveyor_bed" {
        throw `mode must be road_2lane, rail_track, or conveyor_bed; not ${mode}`;
    }
    let len_y = n::opt(s, "length", 4000.0);
    let turn_deg = n::opt(s, "turn_deg", 0.0);
    if len_y < 1200.0 || len_y > 8000.0 { throw `length must be 1200..8000 mm, not ${len_y}`; }
    if turn_deg < -90.0 || turn_deg > 90.0 { throw `turn_deg must be -90..90, not ${turn_deg}`; }
    let has_curbs = if s.contains("curbs") && s.curbs != () { s.curbs } else { true };
    let has_marks = if s.contains("markings") && s.markings != () { s.markings } else { true };

    let dl = detail_level();
    let segs = if turn_deg.abs() < 0.5 { 2 } else if dl >= 2 { 16 } else if dl == 1 { 10 } else { 6 };
    let sp = sample_path(len_y, turn_deg, segs);
    let pts = sp.pts;
    let tans = sp.tans;
    let m = model();

    let total_w = 0.0;
    let deck_z = 0.0;
    let road_m = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { n::slate() };
    let conc_m = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::concrete() };
    let steel_m = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::steel() };
    let wood_m = n::wood();
    let bs = n::bright();

    if mode == "road_2lane" {
        // Along +Y: profile_sweep frame has local x = -X (across left-to-right negated), local y = +Z (up)
        let road_hw = 3000.0;
        let sw_w = if has_curbs { 1100.0 } else { 0.0 };
        let h_sub = 120.0;
        let crown = std::style_scale(45.0, 1.25, 1.45);
        total_w = 2.0 * (road_hw + sw_w);
        deck_z = h_sub + crown;

        // Roadbed asphalt deck with slight crown
        let road_prof = up_prof([
            [-road_hw, 0.0], [road_hw, 0.0], [road_hw, h_sub],
            [0.0, h_sub + crown], [-road_hw, h_sub]
        ]);
        m.add(profile_sweep("asphalt_deck", road_m, road_prof, pts, false));

        if has_curbs {
            let curb_h = std::style_scale(145.0, 1.15, 1.3);
            let bev = 22.0;
            // Left & right raised beveled curbs + sidewalk slabs
            for g in [-1.0, 1.0] {
                let x0 = g * road_hw;
                let x1 = g * (road_hw + 220.0);
                let x2 = g * (road_hw + sw_w);
                let curb_prof = up_prof(if g > 0.0 {
                    [[x0 - 8.0, 0.0], [x2, 0.0], [x2, h_sub + curb_h], [x0 + bev, h_sub + curb_h], [x0 - 8.0, h_sub + curb_h - bev]]
                } else {
                    [[x2, 0.0], [x0 + 8.0, 0.0], [x0 + 8.0, h_sub + curb_h - bev], [x0 - bev, h_sub + curb_h], [x2, h_sub + curb_h]]
                });
                m.add(profile_sweep(`curb_walk_${g}`, conc_m, curb_prof, pts, false));
            }
            // Sidewalk expansion-joint scoring bars at hero detail
            if dl >= 2 {
                let n_j = (len_y / 1300.0).round().to_int();
                if n_j >= 2 {
                    for i in 1..n_j {
                        let idx = ((i.to_float() / n_j.to_float()) * segs.to_float()).round().to_int();
                        let p = pts[idx]; let t = tans[idx];
                        let rx = t[1]; let ry = -t[0];
                        for g in [-1.0, 1.0] {
                            let sx = p[0] + rx * g * (road_hw + sw_w * 0.52);
                            let sy = p[1] + ry * g * (road_hw + sw_w * 0.52);
                            let j_bar = hw::bevel_box(`sw_joint_${i}_${g}`, road_m, [sx, sy, h_sub + curb_h + 1.0], sw_w - 60.0, 16.0, 6.0, 1.5)
                                .turned([sx, sy, h_sub + curb_h + 1.0], [0.0, 0.0, 1.0], -(t[0].atan(t[1])) * 180.0 / PI());
                            m.add(j_bar);
                        }
                    }
                }
            }
        }
        if has_marks {
            // Center dashed painted lane stripes seated 2 mm into crowned asphalt
            let n_dash = (len_y / 950.0).round().to_int();
            if n_dash < 2 { n_dash = 2; }
            let stride = len_y / n_dash.to_float();
            let d_len = stride * 0.54;
            for i in 0..n_dash {
                let s_mid = (i.to_float() + 0.5) * stride;
                let frac = s_mid / len_y;
                let p = if turn_deg.abs() < 0.5 {
                    [0.0, s_mid, 0.0]
                } else {
                    let ang = turn_deg * PI() / 180.0;
                    let R = len_y / ang;
                    let th = ang * frac;
                    [R * (1.0 - th.cos()), R * th.sin(), 0.0]
                };
                let yaw = if turn_deg.abs() < 0.5 { 0.0 } else { -turn_deg * frac };
                let dash = n::crate(`lane_dash_${i}`, n::bone(), [p[0], p[1], deck_z + 2.0], std::style_scale(140.0, 1.25, 1.5), d_len, 10.0)
                    .turned([p[0], p[1], deck_z + 2.0], [0.0, 0.0, 1.0], yaw);
                m.add(dash);
            }
        }
    } else if mode == "rail_track" {
        let gauge_half = 717.5; // standard 1435 mm rail gauge
        let ballast_h = 160.0;
        let slp_h = 110.0;
        let rail_h = 138.0;
        total_w = 3000.0;
        deck_z = ballast_h + slp_h + rail_h;

        // Trapezoidal crushed gravel ballast prism
        let bal_prof = up_prof([[-1500.0, 0.0], [1500.0, 0.0], [1220.0, ballast_h], [-1220.0, ballast_h]]);
        m.add(profile_sweep("ballast_bed", conc_m, bal_prof, pts, false));

        // Dual steel rails swept continuously along exact centerline offsets
        let rail_prof = up_prof([
            [-58.0, 0.0], [58.0, 0.0], [58.0, 18.0], [14.0, 26.0],
            [14.0, rail_h - 32.0], [36.0, rail_h - 24.0], [36.0, rail_h],
            [-36.0, rail_h], [-36.0, rail_h - 24.0], [-14.0, rail_h - 32.0],
            [-14.0, 26.0], [-58.0, 18.0]
        ]);
        for g in [-1.0, 1.0] {
            let r_pts = [];
            for i in 0..=segs {
                let p = pts[i]; let t = tans[i];
                let rx = t[1]; let ry = -t[0];
                r_pts.push([p[0] + rx * g * gauge_half, p[1] + ry * g * gauge_half, ballast_h + slp_h - 4.0]);
            }
            m.add(profile_sweep(`rail_${g}`, steel_m, rail_prof, r_pts, false));
        }

        // Timber sleepers + optional bolted tie plates at detail_level >= 1
        let n_slp = (len_y / 600.0).round().to_int();
        if n_slp < 2 { n_slp = 2; }
        for i in 0..n_slp {
            let frac = (i.to_float() + 0.5) / n_slp.to_float();
            let p = if turn_deg.abs() < 0.5 {
                [0.0, len_y * frac, 0.0]
            } else {
                let ang = turn_deg * PI() / 180.0;
                let R = len_y / ang;
                let th = ang * frac;
                [R * (1.0 - th.cos()), R * th.sin(), 0.0]
            };
            let yaw = if turn_deg.abs() < 0.5 { 0.0 } else { -turn_deg * frac };
            let t_ang = (turn_deg * frac) * PI() / 180.0;
            let rx = t_ang.cos(); let ry = -t_ang.sin();
            if dl >= 1 {
                m.add(hw::bevel_box(`sleeper_${i}`, wood_m, [p[0], p[1], ballast_h + slp_h * 0.5 - 8.0], 2350.0, 220.0, slp_h + 12.0, 6.0)
                    .turned([p[0], p[1], ballast_h + slp_h * 0.5 - 8.0], [0.0, 0.0, 1.0], yaw));
                for g in [-1.0, 1.0] {
                    let tx = p[0] + rx * g * gauge_half;
                    let ty = p[1] + ry * g * gauge_half;
                    m.add(hw::bevel_box(`tie_plate_${i}_${g}`, n::iron(), [tx, ty, ballast_h + slp_h + 2.0], 175.0, 160.0, 18.0, 2.5)
                        .turned([tx, ty, ballast_h + slp_h + 2.0], [0.0, 0.0, 1.0], yaw));
                    if dl >= 2 {
                        for sg in [-1.0, 1.0] {
                            m.add(hw::bolt_washer(`clip_${i}_${g}_${sg}`, bs, [tx + rx * sg * 68.0, ty + ry * sg * 68.0, ballast_h + slp_h + 11.0], [0.0, 0.0, 1.0], 14.0, 9.0));
                        }
                    }
                }
            } else {
                m.add(n::crate(`sleeper_${i}`, wood_m, [p[0], p[1], ballast_h + slp_h * 0.5 - 8.0], 2350.0, 220.0, slp_h + 12.0)
                    .turned([p[0], p[1], ballast_h + slp_h * 0.5 - 8.0], [0.0, 0.0, 1.0], yaw));
            }
        }
    } else {
        // Industrial roller conveyor bed with steel C-channel side frames, support legs, and arrayed rollers
        let bed_w = 720.0;
        let bed_h = 760.0;
        total_w = bed_w + 100.0;
        deck_z = bed_h;
        let c_prof = up_prof([[-24.0, 0.0], [24.0, 0.0], [24.0, 20.0], [-8.0, 20.0], [-8.0, 100.0], [24.0, 100.0], [24.0, 120.0], [-24.0, 120.0]]);
        for g in [-1.0, 1.0] {
            let f_pts = [];
            for i in 0..=segs {
                let p = pts[i]; let t = tans[i];
                let rx = t[1]; let ry = -t[0];
                f_pts.push([p[0] + rx * g * (bed_w * 0.5 + 18.0), p[1] + ry * g * (bed_w * 0.5 + 18.0), bed_h - 120.0]);
            }
            let prof_use = if g < 0.0 {
                up_prof([[24.0, 0.0], [-24.0, 0.0], [-24.0, 120.0], [24.0, 120.0], [24.0, 100.0], [-8.0, 100.0], [-8.0, 20.0], [24.0, 20.0]])
            } else { c_prof };
            m.add(profile_sweep(`conv_rail_${g}`, steel_m, prof_use, f_pts, false));
        }
        // Roller array across width
        let n_roll = (len_y / 210.0).round().to_int();
        if n_roll < 4 { n_roll = 4; }
        let rsides = if dl >= 2 { 18 } else if dl == 1 { 12 } else { 8 };
        for i in 0..n_roll {
            let frac = (i.to_float() + 0.5) / n_roll.to_float();
            let p = if turn_deg.abs() < 0.5 {
                [0.0, len_y * frac, 0.0]
            } else {
                let ang = turn_deg * PI() / 180.0;
                let R = len_y / ang;
                let th = ang * frac;
                [R * (1.0 - th.cos()), R * th.sin(), 0.0]
            };
            let t_ang = (turn_deg * frac) * PI() / 180.0;
            let rx = t_ang.cos(); let ry = -t_ang.sin();
            let rz = bed_h - 46.0;
            let p0 = [p[0] - rx * (bed_w * 0.5 + 16.0), p[1] - ry * (bed_w * 0.5 + 16.0), rz];
            let p1 = [p[0] + rx * (bed_w * 0.5 + 16.0), p[1] + ry * (bed_w * 0.5 + 16.0), rz];
            m.add(rod(`roller_${i}`, bs, p0, p1, 34.0, rsides));
        }
        // Vertical floor support leg frames (2 or 3 pairs)
        let n_leg = if len_y > 3200.0 { 3 } else { 2 };
        for i in 0..n_leg {
            let frac = if n_leg == 2 { if i == 0 { 0.14 } else { 0.86 } } else { 0.12 + 0.76 * i.to_float() / (n_leg - 1).to_float() };
            let p = if turn_deg.abs() < 0.5 {
                [0.0, len_y * frac, 0.0]
            } else {
                let ang = turn_deg * PI() / 180.0;
                let R = len_y / ang;
                let th = ang * frac;
                [R * (1.0 - th.cos()), R * th.sin(), 0.0]
            };
            let t_ang = (turn_deg * frac) * PI() / 180.0;
            let rx = t_ang.cos(); let ry = -t_ang.sin();
            for g in [-1.0, 1.0] {
                let lx = p[0] + rx * g * (bed_w * 0.5 + 18.0);
                let ly = p[1] + ry * g * (bed_w * 0.5 + 18.0);
                m.add(n::crate(`leg_${i}_${g}`, steel_m, [lx, ly, (bed_h - 116.0) * 0.5], 54.0, 54.0, bed_h - 116.0));
                if dl >= 1 {
                    m.add(hw::bevel_box(`leg_fp_${i}_${g}`, steel_m, [lx, ly, 9.0], 112.0, 112.0, 18.0, 2.5));
                }
            }
            m.add(rod(`leg_cross_${i}`, steel_m, [p[0] - rx * (bed_w * 0.5 + 18.0), p[1] - ry * (bed_w * 0.5 + 18.0), 220.0], [p[0] + rx * (bed_w * 0.5 + 18.0), p[1] + ry * (bed_w * 0.5 + 18.0), 220.0], 20.0, 8));
        }
    }

    let p_end = pts[segs];
    let t_end = tans[segs];
    let p_mid = pts[segs / 2];
    m.port("start", pts[0], [0.0, -1.0, 0.0], #{ kind: "path_end", size: total_w, gender: "sym", radius: total_w * 0.5 });
    m.port("end", p_end, t_end, #{ kind: "path_end", size: total_w, gender: "sym", radius: total_w * 0.5 });
    m.site("top", [0.0, 0.0, 1.0], [p_mid[0], p_mid[1], deck_z], [total_w * 0.9, len_y * 0.9]);
    m.report("path_deck", #{ mode: mode, length: len_y, turn_deg: turn_deg, width: total_w, deck_z: deck_z });
    m
}
