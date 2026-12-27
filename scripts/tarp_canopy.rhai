// Canvas field A-frame survival tent, 4-pole camp awning canopy, or lean-to tarp simulated with
// pure-Rust XPBD cloth (`sim_cloth_canopy` / `sim_cloth_sheet`) for real catenary scallops,
// diagonal tension folds, ridgepole wrapping, parted hanging entry flaps, and high angled guy ropes.
import "_works" as n;
import "_standards" as std;

fn help() {
    #{ role: "sub_assembly",
       makes: "a canvas A-frame survival tent, 4-pole camp awning canopy, or lean-to tarp with catenary sag, grommets, guy ropes, and stakes",
       fits: #{ kind: "canopy", min: [1200, 1200, 900], max: [6600, 6600, 3500], styles: ["industrial", "old works"], ports: ["pole_fl", "pole_fr", "pole_bl", "pole_br"] },
       units: "mm",
       fields: #{
           style: "a_frame_tent, pole_awning, or lean_to (a_frame_tent)",
           size: "[width, depth, height] in mm, 1200..6000 x 1200..6000 x 900..3400 ([2200, 2400, 1450])",
           sag: "catenary canvas sag in mm, 15 to 200 (75)",
           guys: "true to add angled guy ropes and ground stakes (true)",
           paint: "optional canvas cloth paint override",
           trim: "optional pole wood/metal paint override"
       },
       places: #{ floor: "interior sheltered ground site at Z = 0", ridge_top: "top ridge line site" },
       example: #{ style: "a_frame_tent", size: [2200, 2400, 1450], sag: 75, guys: true } }
}

fn gable_grid(w, y, h, z0, nu, nv) {
    let grid = [];
    for i in 0..nu {
        let u = i.to_float() / (nu - 1).to_float();
        let z = z0 + u * (h - z0);
        let hw = w * 0.5 * (1.0 - u * 0.90);
        let row = [];
        for j in 0..nv {
            let v = j.to_float() / (nv - 1).to_float();
            let x = -hw + 2.0 * hw * v;
            row.push([x, y, z]);
        }
        grid.push(row);
    }
    grid
}

fn make(s) {
    n::fields(s, ["style", "size", "sag", "guys", "paint", "trim"]);
    let st = n::opt(s, "style", "a_frame_tent");
    let sz = n::opt(s, "size", if st == "pole_awning" { [2800.0, 2400.0, 2100.0] } else { [2200.0, 2400.0, 1450.0] });
    let sag = n::opt(s, "sag", 75.0);
    let with_guys = if s.contains("guys") && s.guys != () { s.guys } else { true };
    if st != "a_frame_tent" && st != "pole_awning" && st != "lean_to" {
        throw `style must be a_frame_tent, pole_awning, or lean_to; not ${st}`;
    }
    let w = sz[0]; let d = sz[1]; let h = sz[2];
    if w < 1200.0 || w > 6000.0 || d < 1200.0 || d > 6000.0 || h < 900.0 || h > 3400.0 {
        throw `size must be 1200..6000 x 1200..6000 x 900..3400 mm, not ${w} x ${d} x ${h}`;
    }
    if sag < 15.0 || sag > 200.0 { throw `sag must be 15..200 mm, not ${sag}`; }

    let dl = detail_level();
    let nu = if dl >= 2 { 22 } else if dl == 1 { 16 } else { 10 };
    let nv = if dl >= 2 { 22 } else if dl == 1 { 16 } else { 10 };
    let iters = if dl >= 2 { 95 } else if dl == 1 { 70 } else { 42 };
    let t_cloth = 14.0;
    // Map user `sag` (15..200 mm) to authentic taut camp-canvas XPBD rest-length slack
    let slack = 1.006 + (sag / 200.0) * 0.026;
    let flap_slack = 1.006 + (sag / 200.0) * 0.024;

    let m_canvas = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Tent_Canvas", [0.48, 0.44, 0.30], 0.0, 0.94, "cloth") };
    let m_pole = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::wood() };
    let m_rope = n::lagging();
    let m_stake = n::steel();
    let p_sides = if dl >= 2 { 12 } else { 8 };
    let m = model();

    let hw = w * 0.5;
    let hd = d * 0.5;
    let pole_r = std::style_scale(31.0, 1.05, 1.15);

    if st == "a_frame_tent" {
        let t_nu = if dl >= 2 { 23 } else if dl == 1 { 17 } else { 11 };
        let t_nv = if dl >= 2 { 19 } else if dl == 1 { 15 } else { 11 };
        let hem_z = 26.0;
        let ridge_cz = h - pole_r * 1.10;
        let ridge_r = pole_r * 0.92;
        let ridge_top_z = ridge_cz + ridge_r + t_cloth * 0.62;

        // Thick front & rear vertical timber poles extending cleanly above the ridge crest
        for py in [-hd * 0.96, hd * 0.96] {
            m.add(rod(`pole_${py.round().to_int()}`, m_pole, [0.0, py, 0.0], [0.0, py, h + 85.0], pole_r, p_sides));
        }
        m.add(rod("ridge_pole", m_pole, [0.0, -hd * 1.03, ridge_cz], [0.0, hd * 1.03, ridge_cz], ridge_r, p_sides));

        // Capsule colliders: ridgepole + front/rear upright poles
        let caps = [
            [[0.0, -hd * 1.03, ridge_cz], [0.0, hd * 1.03, ridge_cz], ridge_r],
            [[0.0, -hd * 0.96, 0.0], [0.0, -hd * 0.96, h + 85.0], pole_r],
            [[0.0, hd * 0.96, 0.0], [0.0, hd * 0.96, h + 85.0], pole_r]
        ];

        // ONE continuous XPBD canvas sheet draped over the central ridgepole
        m.add(sim_cloth_canopy(
            "tent_roof",
            m_canvas,
            [[-hw, -hd, hem_z], [hw, -hd, hem_z], [hw, hd, hem_z], [-hw, hd, hem_z]],
            t_nu, t_nv,
            "ridge_drape",
            caps, [], 0.0,
            slack,
            [280.0, 90.0, 0.0],
            iters, t_cloth, 11
        ));

        // XPBD rear triangular gable canvas wall
        let g_nu = if dl >= 2 { 13 } else if dl == 1 { 9 } else { 6 };
        let g_nv = if dl >= 2 { 13 } else if dl == 1 { 9 } else { 6 };
        let g_grid = gable_grid(w * 0.96, hd - 18.0, ridge_top_z - 14.0, hem_z, g_nu, g_nv);
        let g_pins = [];
        for i in 0..g_nu {
            g_pins.push([i, 0]);
            g_pins.push([i, g_nv - 1]);
        }
        for j in 0..g_nv {
            g_pins.push([g_nu - 1, j]);
        }
        g_pins.push([0, (g_nv - 1) / 2]);
        m.add(sim_cloth_sheet(
            "rear_gable",
            m_canvas,
            g_grid, g_pins,
            caps, [], 0.0,
            flap_slack, 9810.0,
            [0.0, 240.0, 0.0],
            0.22,
            if dl >= 1 { 60 } else { 36 },
            t_cloth, 19
        ));

        // Parted front entry door flaps with natural ripples (attached along front gable slope)
        let f_nu = if dl >= 2 { 12 } else if dl == 1 { 9 } else { 6 };
        let f_nv = if dl >= 2 { 12 } else if dl == 1 { 9 } else { 6 };
        m.add(sim_cloth_canopy(
            "flap_l",
            m_canvas,
            [[-hw * 0.94, -hd + 8.0, hem_z], [-hw * 0.22, -hd - 34.0, hem_z + 6.0], [0.0, -hd + 8.0, ridge_top_z - 12.0], [-hw * 0.48, -hd + 8.0, ridge_top_z * 0.52 + 12.0]],
            f_nu, f_nv,
            "top_and_one_corner",
            [], [], 0.0,
            flap_slack,
            [-160.0, -280.0, 0.0],
            if dl >= 1 { 56 } else { 36 },
            t_cloth, 31
        ));
        m.add(sim_cloth_canopy(
            "flap_r",
            m_canvas,
            [[hw * 0.94, -hd + 8.0, hem_z], [hw * 0.22, -hd - 34.0, hem_z + 6.0], [0.0, -hd + 8.0, ridge_top_z - 12.0], [hw * 0.48, -hd + 8.0, ridge_top_z * 0.52 + 12.0]],
            f_nu, f_nv,
            "top_and_one_corner",
            [], [], 0.0,
            flap_slack,
            [160.0, -280.0, 0.0],
            if dl >= 1 { 56 } else { 36 },
            t_cloth, 37
        ));

        if dl >= 1 {
            for gx in [-hw, hw] {
                for gy in [-hd, hd] {
                    m.add(n::band(`grommet_${gx.round().to_int()}_${gy.round().to_int()}`, n::brass(), [gx, gy, hem_z - 4.0], [0.0, 0.0, 1.0], 8.0, 21.0, 0.0, 16.0, 10));
                }
            }
        }
        if with_guys {
            // Diagonal guy ropes from top ridge ends down at ~40-48 deg to ground stakes
            let guy_z = h - 40.0;
            for gx in [-1.0, 1.0] {
                for gy in [-1.0, 1.0] {
                    let ax = gx * pole_r * 0.85;
                    let ay = gy * (hd + 6.0);
                    let sx = gx * (hw + 260.0);
                    let sy = gy * (hd + 520.0);
                    m.add(rod(`guy_top_${gx}_${gy}`, m_rope, [ax, ay, guy_z], [sx, sy, 42.0], 6.5, 6));
                    m.add(rod(`stake_top_${gx}_${gy}`, m_stake, [sx, sy, 0.0], [sx + gx * 48.0, sy + gy * 48.0, 138.0], 11.0, 6));
                }
                // Short ground hem pegs at the 3 stake pins along each side
                for py in [-hd, 0.0, hd] {
                    let px = gx * (hw + 55.0);
                    m.add(rod(`peg_${gx}_${py.round().to_int()}`, m_stake, [px, py, 0.0], [px + gx * 28.0, py, 105.0], 9.0, 6));
                }
                // Mid-side guy line to keep billowing slope anchored
                let mx = gx * (hw + 460.0);
                m.add(rod(`guy_mid_${gx}`, m_rope, [gx * hw * 0.56, 0.0, h * 0.44], [mx, 0.0, 42.0], 6.0, 6));
                m.add(rod(`stake_mid_${gx}`, m_stake, [mx, 0.0, 0.0], [mx + gx * 42.0, 0.0, 128.0], 10.5, 6));
            }
        }
    } else if st == "pole_awning" {
        let awning_pole_r = std::style_scale(34.0, 1.05, 1.12);
        let caps = [];
        for gx in [-1.0, 1.0] {
            for gy in [-1.0, 1.0] {
                let px = gx * hw * 0.96;
                let py = gy * hd * 0.96;
                m.add(rod(`corner_pole_${gx}_${gy}`, m_pole, [px, py, 0.0], [px, py, h + 95.0], awning_pole_r, p_sides));
                caps.push([[px, py, h - 240.0], [px, py, h + 95.0], awning_pole_r * 0.95]);
                if dl >= 1 {
                    m.add(n::band(`grom_${gx}_${gy}`, n::brass(), [px, py, h - 18.0], [0.0, 0.0, 1.0], awning_pole_r * 0.85, awning_pole_r * 1.40, 0.0, 26.0, 10));
                }
                if with_guys {
                    // Guy ropes from top of all 4 poles angling cleanly down to ground stakes
                    let off = n::hi(480.0, n::lo(780.0, h * 0.36));
                    let sx = gx * (hw + off);
                    let sy = gy * (hd + off);
                    m.add(rod(`guy_${gx}_${gy}`, m_rope, [px, py, h - 28.0], [sx, sy, 38.0], 7.0, 6));
                    m.add(rod(`stake_${gx}_${gy}`, m_stake, [sx, sy, 0.0], [sx + gx * 55.0, sy + gy * 55.0, 148.0], 11.5, 6));
                }
            }
        }
        let awning_slack = 1.001 + (sag / 200.0) * 0.008;
        let a_grid = [];
        for i in 0..nu {
            let u = i.to_float() / (nu - 1).to_float();
            let x = -hw + 2.0 * hw * u;
            let row = [];
            for j in 0..nv {
                let v = j.to_float() / (nv - 1).to_float();
                let y = -hd + 2.0 * hd * v;
                row.push([x, y, h]);
            }
            a_grid.push(row);
        }
        let a_pins = [[0, 0], [nu - 1, 0], [nu - 1, nv - 1], [0, nv - 1]];
        m.add(sim_cloth_sheet(
            "awning_tarp",
            m_canvas,
            a_grid, a_pins,
            caps, [], 0.0,
            awning_slack, 1800.0,
            [180.0, 90.0, 0.0],
            0.40,
            iters, t_cloth, 23
        ));
    } else {
        // lean_to
        let lean_pole_r = std::style_scale(32.0, 1.05, 1.12);
        let low_h = n::hi(440.0, h * 0.34);
        let caps = [];
        for gx in [-1.0, 1.0] {
            let fx = gx * hw * 0.96;
            m.add(rod(`front_pole_${gx}`, m_pole, [fx, -hd * 0.96, 0.0], [fx, -hd * 0.96, h + 75.0], lean_pole_r, p_sides));
            m.add(rod(`rear_pole_${gx}`, m_pole, [fx, hd * 0.96, 0.0], [fx, hd * 0.96, low_h + 60.0], lean_pole_r * 0.88, p_sides));
            caps.push([[fx, -hd * 0.96, h - 220.0], [fx, -hd * 0.96, h + 75.0], lean_pole_r * 0.95]);
            caps.push([[fx, hd * 0.96, 0.0], [fx, hd * 0.96, low_h + 60.0], lean_pole_r * 0.85]);
            if with_guys {
                let off_f = n::hi(460.0, n::lo(720.0, h * 0.36));
                let sx = gx * (hw + off_f);
                let sy = -hd - off_f;
                m.add(rod(`guy_f_${gx}`, m_rope, [fx, -hd * 0.96, h - 26.0], [sx, sy, 38.0], 6.5, 6));
                m.add(rod(`stake_f_${gx}`, m_stake, [sx, sy, 0.0], [sx + gx * 48.0, sy - 48.0, 140.0], 11.0, 6));
                let rx = gx * (hw + 320.0);
                let ry = hd + 320.0;
                m.add(rod(`guy_b_${gx}`, m_rope, [fx, hd * 0.96, low_h - 14.0], [rx, ry, 34.0], 6.0, 6));
                m.add(rod(`stake_b_${gx}`, m_stake, [rx, ry, 0.0], [rx + gx * 36.0, ry + 36.0, 120.0], 10.0, 6));
            }
        }
        let bar_z = h - lean_pole_r * 0.95;
        m.add(rod("front_bar", m_pole, [-hw * 1.03, -hd * 0.96, bar_z], [hw * 1.03, -hd * 0.96, bar_z], lean_pole_r * 0.86, p_sides));
        caps.push([[-hw * 1.03, -hd * 0.96, bar_z], [hw * 1.03, -hd * 0.96, bar_z], lean_pole_r * 0.86]);
        m.add(sim_cloth_canopy(
            "lean_tarp",
            m_canvas,
            [[-hw, -hd, h], [hw, -hd, h], [hw, hd, low_h], [-hw, hd, low_h]],
            nu, nv,
            "corners_and_mid",
            caps, [], 0.0,
            slack,
            [240.0, 180.0, 0.0],
            iters, t_cloth, 37
        ));
    }

    m.port("pole_fl", [-hw * 0.96, -hd * 0.96, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: 44.0, gender: "male", radius: pole_r });
    m.port("pole_fr", [hw * 0.96, -hd * 0.96, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: 44.0, gender: "male", radius: pole_r });
    m.port("pole_bl", [-hw * 0.96, hd * 0.96, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: 44.0, gender: "male", radius: pole_r });
    m.port("pole_br", [hw * 0.96, hd * 0.96, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: 44.0, gender: "male", radius: pole_r });
    m.site("floor", [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [w * 0.88, d * 0.88]);
    m.site("ridge_top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [w * 0.4, d]);
    m.report("tarp_canopy", #{ style: st, size: sz, sag: sag, guys: with_guys });
    m
}
