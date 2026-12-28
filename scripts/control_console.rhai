// Industrial/sci-fi angled operator control desk console, vented server rack cabinet, or wall HMI kiosk.
// Hosts gen-kit display/keyboard modules on angled_desk when kit_insert is true.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "an angled steel operator control desk console (hosting gen-kit display/keyboard modules), vented server rack cabinet, or wall HMI kiosk",
       fits: #{ kind: "console", min: [400, 220, 450], max: [2400, 1400, 2400], styles: ["industrial", "old works"], ports: ["conduit_in"] },
       units: "mm",
       fields: #{
           style: "angled_desk, server_rack, or wall_kiosk (angled_desk)",
           size: "[width, depth, height] in mm ([1200, 760, 1320])",
           posture: "auto, seated, or standing for angled_desk (auto selects seated when deck <= 820 mm)",
           kit_insert: "true to populate gen-kit display and keyboard modules on angled_desk (true)",
           paint: "optional enclosure paint override",
           trim: "optional door/hardware paint override"
       },
       places: #{ screen_bay: "upper angled screen mount site", control_deck: "sloped operator keyboard/control site", top: "top roof site", base: "floor/wall mount contact site" },
       example: #{ style: "angled_desk", size: [1200, 760, 1320], kit_insert: true } }
}

fn make(s) {
    n::fields(s, ["style", "size", "posture", "kit_insert", "paint", "trim"]);
    let st = n::opt(s, "style", "angled_desk");
    let sz = n::opt(s, "size", if st == "server_rack" { [720.0, 820.0, 2050.0] } else if st == "wall_kiosk" { [520.0, 260.0, 620.0] } else { [1200.0, 760.0, 1320.0] });
    let posture = n::opt(s, "posture", "auto");
    let kit_on = if s.contains("kit_insert") && s.kit_insert != () { s.kit_insert } else { true };
    if st != "angled_desk" && st != "server_rack" && st != "wall_kiosk" {
        throw `style must be angled_desk, server_rack, or wall_kiosk; not ${st}`;
    }
    if posture != "auto" && posture != "seated" && posture != "standing" {
        throw `posture must be auto, seated, or standing; not ${posture}`;
    }
    let w = sz[0]; let d = sz[1]; let h = sz[2];
    if w < 400.0 || w > 2400.0 || d < 220.0 || d > 1400.0 || h < 450.0 || h > 2400.0 {
        throw `size must be 400..2400 x 220..1400 x 450..2400 mm, not ${w} x ${d} x ${h}`;
    }

    let dl = detail_level();
    let has_paint_ovr = s.contains("paint") && s.paint != ();
    let mk_pc = |nm| if has_paint_ovr { n::paint(s.paint) } else { mat(nm, [0.18, 0.20, 0.22], 0.02, 0.48, "powder_coat") };
    let m_body = mk_pc.call("M_Console_Steel");
    let m_body_b = mk_pc.call("M_Console_Steel_B");
    let m_body_hi = mk_pc.call("M_Console_Steel_Up");
    let m_side_r = mk_pc.call("M_Console_SideR");
    let m_side_r_b = mk_pc.call("M_Console_SideR_B");
    let m_side_r_hi = mk_pc.call("M_Console_SideR_Up");
    let m_turret_l = mk_pc.call("M_Console_Turret_L");
    let m_turret_r = mk_pc.call("M_Console_Turret_R");
    let m_deck_l = mk_pc.call("M_Console_Deck_L");
    let m_deck_r = mk_pc.call("M_Console_Deck_R");
    let m_front_l = mk_pc.call("M_Console_Front_L");
    let m_front_r = mk_pc.call("M_Console_Front_R");
    let m_apron_l = mk_pc.call("M_Console_Apron_L");
    let m_apron_r = mk_pc.call("M_Console_Apron_R");
    let m_rear_bl = mk_pc.call("M_Console_Rear_BL");
    let m_rear_br = mk_pc.call("M_Console_Rear_BR");
    let m_rear_tl = mk_pc.call("M_Console_Rear_TL");
    let m_rear_tr = mk_pc.call("M_Console_Rear_TR");
    let m_hatch_door = mk_pc.call("M_Console_HatchDoor");
    let has_trim_ovr = s.contains("trim") && s.trim != ();
    let m_trim = if has_trim_ovr { n::paint(s.trim) } else { mat("M_Console_Plinth", [0.06, 0.06, 0.065], 0.6, 0.7, "forged_steel") };
    let m_hatch_frame = if has_trim_ovr { m_trim } else { mat("M_Console_HatchFrame", [0.06, 0.06, 0.065], 0.6, 0.7, "forged_steel") };
    let m_hw_chrome = mat("M_Console_Chrome", [0.76, 0.78, 0.80], 1.0, 0.22, "chrome");
    let m_dark = mat("M_Console_Reveal", [0.06, 0.065, 0.07], 0.05, 0.55, "enamel");
    let m = model();

    if st == "angled_desk" {
        let base_h = n::lo(80.0, h * 0.08);
        let auto_dz = n::lo(h * 0.58, 940.0);
        let is_seated = if posture == "seated" { true } else if posture == "standing" { false } else { auto_dz <= 820.0 };
        let deck_z = if is_seated {
            n::lo(h - 240.0, n::lo(n::hi(h * 0.58, std::desk_h() - 30.0), 820.0))
        } else {
            n::lo(h - 240.0, n::hi(std::bench_h() - 40.0, n::lo(h * 0.62, 980.0)))
        };
        let deck_slope_drop = n::lo(55.0, d * 0.10);
        let deck_lip = deck_z - deck_slope_drop;
        let apron_h = n::lo(58.0, deck_lip * 0.10);
        let z_under = deck_lip - apron_h;

        let y_front = -d * 0.50;
        let y_back = d * 0.48;
        let y_turret_bot = -d * 0.14;
        let y_turret_top = d * 0.04;
        let knee_depth = if is_seated { n::lo(d * 0.52, n::hi(230.0, d * 0.34)) } else { n::lo(72.0, d * 0.10) };
        let y_skirt = y_front + knee_depth;
        if is_seated && d >= 560.0 && knee_depth < 220.0 {
            throw `seated angled_desk depth ${d} mm gives only ${knee_depth} mm knee recess (< 220 mm)`;
        }
        if y_back - y_skirt < 120.0 {
            throw `depth ${d} mm leaves insufficient rear pedestal depth`;
        }

        // Exact sloped plane equations for turret and deck
        let dy_t = y_turret_top - y_turret_bot;
        let dz_t = h - deck_z;
        let len_t = (dy_t * dy_t + dz_t * dz_t).sqrt();
        let T_t = [0.0, dy_t / len_t, dz_t / len_t];
        let N_t = [0.0, -dz_t / len_t, dy_t / len_t];
        let turret_pitch_deg = dz_t.atan(dy_t) * 180.0 / PI();

        let dy_d = y_turret_bot - y_front;
        let dz_d = deck_z - deck_lip;
        let len_d = (dy_d * dy_d + dz_d * dz_d).sqrt();
        if len_d > 580.0 {
            throw `console depth ${d} mm creates excessive reach ${len_d} mm on control deck`;
        }
        let T_d = [0.0, dy_d / len_d, dz_d / len_d];
        let N_d = [0.0, -dz_d / len_d, dy_d / len_d];
        let deck_pitch_deg = dz_d.atan(dy_d) * 180.0 / PI();

        // Multi-panel enclosure: inner structural chassis + beveled side cheek panels (3 mm reveal) + discrete face panels
        let side_t = 18.0;
        let reveal = 3.0;
        let inner_w = w - 2.0 * side_t;
        let core_in = 5.0;
        let prof_inner = [
            [y_skirt + core_in, base_h - 5.0],
            [y_back - core_in, base_h - 5.0],
            [y_back - core_in, h - 6.0],
            [y_turret_top, h - 6.0],
            [y_turret_bot, deck_z - core_in],
            [y_front + core_in, deck_lip - core_in],
            [y_front + core_in, z_under + core_in],
            [y_skirt + core_in, z_under + core_in]
        ];
        let core_raw = extrude("console_core", m_dark, prof_inner, inner_w + 8.0)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
            .moved([-(inner_w + 8.0) * 0.5, 0.0, 0.0]);

        // Determine front louver cavity and rear service hatch dimensions before cutting core
        let z_lv_bot = base_h + 24.0;
        let z_lv_top = z_under - 24.0;
        let avail_lv_h = z_lv_top - z_lv_bot;
        let has_louver = inner_w * 0.58 >= 300.0 && avail_lv_h >= 220.0;
        let lv_w = n::lo(inner_w * 0.56, inner_w - 60.0);
        let lv_h = n::lo(avail_lv_h * 0.72, 340.0);
        let lv_z = (z_lv_bot + z_lv_top) * 0.5;

        let hatch_w = n::lo(inner_w * 0.74, 720.0);
        let hatch_h = n::lo(h * 0.44, h - base_h - 240.0);
        let hatch_z = base_h + 170.0 + hatch_h * 0.5;
        let has_hatch = hatch_w >= 140.0 && hatch_h >= 160.0 && hatch_z + hatch_h * 0.5 < h - 30.0;

        let core_cutters = [];
        if has_louver {
            core_cutters.push(n::crate("lv_cav", m_dark, [0.0, y_skirt + 22.0, lv_z], lv_w - 28.0, 52.0, lv_h - 28.0));
        }
        if has_hatch {
            core_cutters.push(n::crate("hatch_cav", m_dark, [0.0, y_back - 16.0, hatch_z], hatch_w - 30.0, 40.0, hatch_h - 30.0));
        }
        let console_core = if core_cutters.is_empty() { core_raw } else { cut(core_raw, core_cutters) };

        // Left & right formed/beveled side cheek panels split into front/rear lower pedestal + upper turret cheeks (1.5 mm seams)
        let y_side_split = n::lo(y_back - 30.0, n::hi(y_turret_bot + 20.0, (y_skirt + y_back) * 0.5));
        let prof_side_lo_f = [
            [y_skirt, base_h - 6.0],
            [y_side_split - 1.5, base_h - 6.0],
            [y_side_split - 1.5, deck_z - 1.5],
            [y_turret_bot, deck_z - 1.5],
            [y_front, deck_lip],
            [y_front, z_under],
            [y_skirt, z_under]
        ];
        let prof_side_lo_b = [
            [y_side_split, base_h - 6.0],
            [y_back, base_h - 6.0],
            [y_back, deck_z - 1.5],
            [y_side_split, deck_z - 1.5]
        ];
        let prof_side_hi = [
            [y_turret_bot, deck_z],
            [y_back, deck_z],
            [y_back, h],
            [y_turret_top, h]
        ];
        let side_bev = if dl >= 1 { 4.0 } else { 1.5 };
        for sx in [-1.0, 1.0] {
            let tag = if sx < 0.0 { "l" } else { "r" };
            let x_pos = if sx < 0.0 { -w * 0.5 } else { w * 0.5 - side_t };
            let mat_lo_f = if sx < 0.0 { m_body } else { m_side_r };
            let mat_lo_b = if sx < 0.0 { m_body_b } else { m_side_r_b };
            let mat_hi = if sx < 0.0 { m_body_hi } else { m_side_r_hi };
            m.add(extrude_beveled(`side_panel_${tag}`, mat_lo_f, prof_side_lo_f, side_t, side_bev)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                .moved([x_pos, 0.0, 0.0]));
            m.add(extrude_beveled(`side_panel_${tag}_b`, mat_lo_b, prof_side_lo_b, side_t, side_bev)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                .moved([x_pos, 0.0, 0.0]));
            m.add(extrude_beveled(`side_panel_${tag}_hi`, mat_hi, prof_side_hi, side_t, side_bev)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                .moved([x_pos, 0.0, 0.0]));
        }
        m.add(console_core);

        // Distinct beveled exterior panels with 1.5-4 mm reveals (split per panel half for >= 1.333 texels/mm powder_coat density)
        let pw = inner_w - 6.0;
        let pw_sub = pw - 2.0;
        let seam = 1.5;
        let hw_main = (pw - seam) * 0.5;
        let hx_main = (hw_main + seam) * 0.5;
        let hw_sub = (pw_sub - seam) * 0.5;
        let hx_sub = (hw_sub + seam) * 0.5;
        let pt_t = 12.0;
        let p_bev = if dl >= 1 { 2.5 } else { 0.8 };

        // 1. Front skirt panels L/R (with louver cutout) + composed louver_bank
        let skirt_h = z_under - base_h + 6.0;
        let skirt_cz = (base_h + z_under) * 0.5;
        let sk_cut = if has_louver {
            n::crate("sk_cut", m_front_l, [0.0, y_skirt + pt_t * 0.5, lv_z], lv_w - 32.0, pt_t + 10.0, lv_h - 32.0)
        } else { () };
        for sx in [-1.0, 1.0] {
            let tag = if sx < 0.0 { "l" } else { "r" };
            let mf = if sx < 0.0 { m_front_l } else { m_front_r };
            let sk_p = hw::bevel_box(`front_skirt_${tag}`, mf, [sx * hx_sub, y_skirt + pt_t * 0.5, skirt_cz], hw_sub, pt_t, skirt_h, p_bev);
            m.add(if has_louver { cut(sk_p, [sk_cut]) } else { sk_p });
        }
        if has_louver {
            let lv = gen("louver_bank", #{ size: [lv_w, lv_h], depth: 26.0, framed: true, paint: "steel", trim: "iron" });
            m.place("louver", lv.faced([0.0, -1.0, 0.0], [0.0, y_skirt + 4.0, lv_z]));
        }

        // 2. Cantilevered deck apron fascia & under-deck soffit panels L/R (wider soffit/fascia seam so x faces avoid deck_panel cut plane)
        let seam_sof = 3.0;
        let hw_sof = (pw_sub - seam_sof) * 0.5;
        let hx_sof = (hw_sof + seam_sof) * 0.5;
        for sx in [-1.0, 1.0] {
            let tag = if sx < 0.0 { "l" } else { "r" };
            let ma = if sx < 0.0 { m_apron_l } else { m_apron_r };
            m.add(hw::bevel_box(`deck_fascia_${tag}`, ma, [sx * hx_sof, y_front + pt_t * 0.5, z_under + (apron_h - 4.0) * 0.5], hw_sof, pt_t, apron_h - 4.0, p_bev));
            m.add(hw::bevel_box(`knee_soffit_${tag}`, ma, [sx * hx_sof, (y_front + y_skirt) * 0.5, z_under + 6.0], hw_sof, knee_depth - 4.0, 12.0, 2.0));
        }

        // 3. Top roof panels L/R (recessed 1.5 mm clear of rear_panel) & 4-quadrant rear back panels (with service hatch cutout)
        let roof_y0 = y_turret_top + 2.0;
        let roof_y1 = y_back - pt_t - 1.5;
        let roof_d = n::hi(40.0, roof_y1 - roof_y0);
        let roof_cy = (roof_y0 + roof_y1) * 0.5;
        m.add(hw::bevel_box("top_panel_l", m_deck_l, [-hx_main, roof_cy, h - 6.0], hw_main, roof_d, 12.0, p_bev));
        m.add(hw::bevel_box("top_panel_r", m_deck_r, [hx_main, roof_cy, h - 6.0], hw_main, roof_d, 12.0, p_bev));

        let rear_z0 = base_h + 3.0;
        let rear_z1 = h - 3.0;
        let rear_split_z = if has_hatch { hatch_z } else { (rear_z0 + rear_z1) * 0.5 };
        let r_bot_h = n::hi(40.0, rear_split_z - seam * 0.5 - rear_z0);
        let r_bot_cz = (rear_z0 + rear_split_z - seam * 0.5) * 0.5;
        let r_top_h = n::hi(40.0, rear_z1 - (rear_split_z + seam * 0.5));
        let r_top_cz = (rear_split_z + seam * 0.5 + rear_z1) * 0.5;
        let r_cut = if has_hatch {
            n::crate("rear_cut", m_rear_bl, [0.0, y_back - pt_t * 0.5, hatch_z], hatch_w - 36.0, pt_t + 10.0, hatch_h - 36.0)
        } else { () };
        let r_quads = [
            ["rear_panel_bl", m_rear_bl, -hx_sub, r_bot_cz, r_bot_h],
            ["rear_panel_br", m_rear_br, hx_sub, r_bot_cz, r_bot_h],
            ["rear_panel_tl", m_rear_tl, -hx_sub, r_top_cz, r_top_h],
            ["rear_panel_tr", m_rear_tr, hx_sub, r_top_cz, r_top_h]
        ];
        for rq in r_quads {
            let rp = hw::bevel_box(rq[0], rq[1], [rq[2], y_back - pt_t * 0.5, rq[3]], hw_sub, pt_t, rq[4], p_bev);
            m.add(if has_hatch { cut(rp, [r_cut]) } else { rp });
        }
        if has_hatch {
            m.add(hw::service_hatch("rear_hatch", m_hatch_frame, m_hatch_door, m_hw_chrome, [0.0, y_back - 2.0, hatch_z], [0.0, 1.0, 0.0], hatch_w, hatch_h, 14.0));
        }

        // 4. Exact sloped control deck panels L/R & turret panels L/R
        let deck_c = [0.0, (y_front + y_turret_bot) * 0.5, (deck_lip + deck_z) * 0.5];
        m.add(hw::bevel_box("deck_panel_l", m_deck_l, [-hx_main, 0.0, -5.0], hw_main, len_d - 4.0, 12.0, p_bev)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], deck_pitch_deg)
            .moved(deck_c));
        m.add(hw::bevel_box("deck_panel_r", m_deck_r, [hx_main, 0.0, -5.0], hw_main, len_d - 4.0, 12.0, p_bev)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], deck_pitch_deg)
            .moved(deck_c));
        let scr_c = [0.0, (y_turret_bot + y_turret_top) * 0.5, (deck_z + h) * 0.5];
        m.add(hw::bevel_box("turret_panel_l", m_turret_l, [-hx_main, 0.0, -5.0], hw_main, len_t - 4.0, 12.0, p_bev)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], turret_pitch_deg)
            .moved(scr_c));
        m.add(hw::bevel_box("turret_panel_r", m_turret_r, [hx_main, 0.0, -5.0], hw_main, len_t - 4.0, 12.0, p_bev)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], turret_pitch_deg)
            .moved(scr_c));

        // Skid base plinth + kick plate + seated overhang support gussets
        let skid_len = y_back - y_skirt + 24.0;
        let skid_cy = (y_skirt + y_back) * 0.5;
        for sx in [-w * 0.44, w * 0.44] {
            m.add(hw::bevel_box(`skid_${sx.round().to_int()}`, m_trim, [sx, skid_cy, base_h * 0.5], 88.0, skid_len, base_h, 4.0));
        }
        m.add(hw::bevel_box("kick_plate", m_trim, [0.0, y_skirt + 18.0, base_h * 0.5], w * 0.86, 32.0, base_h - 12.0, 2.0));
        if is_seated && dl >= 1 {
            let g_reach = n::lo(knee_depth * 0.72, 220.0);
            let g_rise = n::lo(160.0, z_under - base_h - 40.0);
            if g_reach >= 80.0 && g_rise >= 80.0 {
                for sx in [-w * 0.44, w * 0.44] {
                    m.add(hw::gusset_yz(`knee_gusset_${sx.round().to_int()}`, m_trim, [sx, y_skirt, z_under - g_rise], g_reach, g_rise, 14.0, 2.5)
                        .mirrored([0.0, y_skirt, 0.0], [0.0, 1.0, 0.0]));
                }
            }
        }

        // Cable glands preserved across ALL detail levels (including dl == 0)
        m.add(hw::cable_gland("gland_l", n::steel(), m_hw_chrome, [-w * 0.30, y_back, base_h + 75.0], [0.0, 1.0, 0.0], 16.0, 48.0));
        m.add(hw::cable_gland("gland_r", n::steel(), m_hw_chrome, [w * 0.30, y_back, base_h + 75.0], [0.0, 1.0, 0.0], 16.0, 48.0));

        // Sites on exact turret and deck plane equations
        let bezel_w = pw;
        let bezel_h = n::hi(120.0, len_t * 0.84);
        let deck_w = pw;
        let deck_d = n::hi(110.0, len_d * 0.88);
        m.site("screen_bay", N_t, scr_c, [bezel_w, bezel_h]);
        m.site("control_deck", N_d, deck_c, [deck_w, deck_d]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, roof_cy, h], [pw, roof_d]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, skid_cy, 0.0], [w, skid_len]);

        // Populate kit modules via on_site (reserves taken on screen_bay and control_deck)
        // Reassign kit ferrous paint roles to non-rusting polymer and brushed/anodized materials
        let disp_w = n::lo(bezel_w * 0.56, 520.0);
        let disp_h = n::lo(bezel_h * 0.78, 340.0);
        if kit_on {
            let m_disp_bezel = mat("M_Disp_Bezel", [0.09, 0.10, 0.12], 0.72, 0.38, "brushed_steel");
            let m_disp_btn = mat("M_Disp_Button", [0.025, 0.028, 0.032], 0.0, 0.45, "plastic");
            let m_disp_scr = mat("M_Disp_Screen", [0.01, 0.02, 0.03], 0.0, 0.10, "emissive_optic");
            let m_kit_trim = mat("M_Kit_Brushed", [0.36, 0.38, 0.40], 0.90, 0.32, "brushed_steel");
            let m_key_poly = mat("M_Keycap_Poly", [0.12, 0.13, 0.15], 0.0, 0.44, "plastic");
            let m_key_dark = mat("M_Keycap_Dark", [0.028, 0.032, 0.038], 0.0, 0.50, "plastic");
            let disp = gen("display", #{ size: [disp_w, disp_h], seed: 3 })
                .painted("M_Kit_Body", m_disp_bezel)
                .painted("M_Kit_Dark", m_disp_btn)
                .painted("M_Kit_Metal", m_kit_trim)
                .painted("M_Kit_Screen", m_disp_scr);
            m.on_site("disp", disp, "screen_bay", #{ pos: [0.5, 0.5], sink: 2.0 });
            let kb_w = n::lo(deck_w * 0.50, 420.0);
            let kb_d = n::lo(deck_d * 0.68, 165.0);
            let kb = gen("keyboard", #{ size: [kb_w, kb_d], seed: 5 })
                .painted("M_Kit_Body", m_key_poly)
                .painted("M_Kit_Dark", m_key_dark)
                .painted("M_Kit_Metal", m_kit_trim);
            m.on_site("kb", kb, "control_deck", #{ pos: [0.34, 0.5], sink: 2.0 });
        } else {
            let scr_m = mat_lit("M_Console_Screen", [0.08, 0.25, 0.30], 0.0, 0.14, [0.16, 0.58, 0.65], 1.8, "emissive_optic");
            m.add(hw::bevel_box("screen_bezel", m_trim, [0.0, 0.0, 10.0], disp_w, disp_h, 24.0, 5.0)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], turret_pitch_deg)
                .moved(scr_c));
            m.add(n::crate("screen_glass", scr_m, [0.0, 0.0, 18.0], disp_w * 0.84, disp_h * 0.78, 10.0)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], turret_pitch_deg)
                .moved(scr_c));
        }

        // Mushroom-profile E-stop + collared indicator buttons seated exactly on the control deck plane
        let s_e = len_d * 0.46;
        let e_stop_o = [w * 0.28, y_front + T_d[1] * s_e, deck_lip + T_d[2] * s_e];
        let m_yel = mat("M_Estop_Yell", [0.88, 0.68, 0.05], 0.0, 0.40, "plastic");
        let m_red = mat("M_Estop_Red", [0.76, 0.08, 0.06], 0.0, 0.32, "plastic");
        let es_sides = if dl >= 2 { 20 } else if dl == 1 { 14 } else { 10 };
        m.add(lathe("estop_collar", m_yel, e_stop_o, N_d, [
            [0.0, -4.0], [27.0, -4.0], [27.0, 7.0], [24.0, 11.0], [15.0, 11.0], [15.0, 2.0], [0.0, 2.0]
        ], es_sides));
        m.add(lathe("estop_mushroom", m_red, e_stop_o, N_d, [
            [0.0, 1.0], [9.0, 1.0], [9.0, 17.0], [21.5, 19.0], [22.0, 24.0], [18.5, 31.0], [10.0, 34.0], [0.0, 34.0]
        ], es_sides));

        let n_btns = if dl >= 2 { 5 } else { 3 };
        let s_b = len_d * 0.74;
        let m_grn = mat_lit("M_LED_Grn", [0.06, 0.32, 0.12], 0.0, 0.18, [0.12, 0.92, 0.32], 2.2, "emissive_optic");
        let m_amb = mat_lit("M_LED_Amb", [0.38, 0.22, 0.04], 0.0, 0.18, [1.0, 0.65, 0.10], 2.2, "emissive_optic");
        for i in 0..n_btns {
            let bx = w * 0.16 + i.to_float() * 32.0;
            if bx < w * 0.40 {
                let bo = [bx, y_front + T_d[1] * s_b, deck_lip + T_d[2] * s_b];
                if dl >= 1 {
                    m.add(lathe(`btn_bezel_${i}`, m_trim, bo, N_d, [
                        [0.0, -3.5], [11.5, -3.5], [11.5, 3.5], [9.0, 5.5], [0.0, 5.5]
                    ], if dl >= 2 { 14 } else { 10 }));
                }
                m.add(lathe(`btn_${i}`, if i == 0 { m_grn } else { m_amb }, bo, N_d, [
                    [0.0, -1.5], [8.2, -1.5], [8.2, 8.5], [6.4, 11.0], [0.0, 11.0]
                ], if dl >= 2 { 14 } else { 8 }));
            }
        }

        // Analog dial gauge on left turret bay (with glass lens, never colliding with disp)
        let gauge_room = (bezel_w * 0.5 - disp_w * 0.5) - 16.0;
        if dl >= 1 && gauge_room >= 52.0 {
            let gr = n::lo(40.0, gauge_room * 0.42);
            let gx = -(disp_w * 0.5 + 14.0 + gr);
            let gauge_o = [gx, scr_c[1] + N_t[1] * 12.0, scr_c[2] + N_t[2] * 12.0];
            m.add(n::gauge("deck_gauge", gauge_o, N_t, gr));
        }

        m.port("conduit_in", [w * 0.30, y_back + 46.0, base_h + 75.0], [0.0, 1.0, 0.0], #{ kind: "conduit", size: 32.0, gender: "female", radius: 18.0 });
        m.report("control_console", #{
            style: st,
            posture: if is_seated { "seated" } else { "standing" },
            deck_z: deck_z,
            knee_recess_mm: knee_depth,
            turret_deg: turret_pitch_deg,
            deck_deg: deck_pitch_deg,
            width: w,
            depth: d,
            height: h,
            kit_insert: kit_on
        });
    } else if st == "server_rack" {
        let foot_h = 44.0;
        let cab_h = h - foot_h;
        let post_w = n::lo(46.0, w * 0.08);
        let wall_t = 16.0;
        let reveal = 3.0;
        let bay_w = w - 2.0 * post_w;
        let bay_h = cab_h - 2.0 * post_w;

        // 4 leveling feet on Z = 0
        for fx in [-1.0, 1.0] {
            for fy in [-1.0, 1.0] {
                m.add(n::drum(`rack_foot_${fx}_${fy}`, m_trim, [fx * (w * 0.44), fy * (d * 0.44), 0.0], [0.0, 0.0, 1.0], 26.0, 0.0, foot_h + 6.0, 10));
            }
        }

        // Open-fronted structural rack enclosure with cut bay cavity so rails and deep blade chassis sit inside
        let shell_h = cab_h - 6.0;
        let shell_raw = hw::bevel_box("rack_shell", m_dark, [0.0, 0.0, foot_h + shell_h * 0.5], w - 2.0 * reveal, d - 2.0 * reveal, shell_h, 6.0);
        let bay_cut = n::crate("bay_cut", m_dark, [0.0, -d * 0.10, foot_h + shell_h * 0.5], bay_w, d * 0.82, bay_h);
        m.add(cut(shell_raw, [bay_cut]));

        // Side panels with 3 mm perimeter reveals & rear service hatch
        let sp_bev = if dl >= 1 { 3.0 } else { 1.0 };
        for sx in [-1.0, 1.0] {
            m.add(hw::bevel_box(`rack_side_${if sx < 0.0 { "l" } else { "r" }}`, m_body, [sx * (w * 0.5 - wall_t * 0.5), 0.0, foot_h + cab_h * 0.5], wall_t, d - 28.0, cab_h - 28.0, sp_bev));
        }
        m.add(hw::bevel_box("rack_top_cap", m_body, [0.0, 0.0, h - 10.0], w, d, 20.0, 4.0));
        if dl >= 1 {
            let rh_w = n::lo(w * 0.76, 560.0);
            let rh_h = n::lo(cab_h * 0.78, 1600.0);
            m.add(hw::service_hatch("rack_rear_hatch", m_hatch_frame, m_hatch_door, m_hw_chrome, [0.0, d * 0.5 - 2.0, foot_h + cab_h * 0.5], [0.0, 1.0, 0.0], rh_w, rh_h, 14.0));
        }

        // Internal EIA rack mounting rails + deep blade chassis units + optical status LEDs
        for rx in [-1.0, 1.0] {
            m.add(n::crate(`rack_rail_${if rx < 0.0 { "l" } else { "r" }}`, n::steel(), [rx * (bay_w * 0.5 - 10.0), -d * 0.5 + 34.0, foot_h + cab_h * 0.5], 26.0, 28.0, bay_h + 6.0));
        }
        let n_u = if dl >= 2 { 10 } else if dl == 1 { 7 } else { 5 };
        let blade_zone_h = bay_h * 0.68;
        let blade_z0 = foot_h + post_w + bay_h * 0.28;
        let u_h = blade_zone_h / n_u.to_float();
        let blade_d = n::lo(d * 0.72, 540.0);
        let m_led = mat_lit("M_Rack_LED", [0.08, 0.32, 0.18], 0.0, 0.16, [0.15, 0.90, 0.52], 2.5, "emissive_optic");
        for i in 0..n_u {
            let uz = blade_z0 + (i.to_float() + 0.5) * u_h;
            m.add(hw::bevel_box(`blade_${i}`, m_body, [0.0, -d * 0.5 + 38.0 + blade_d * 0.5, uz], bay_w - 16.0, blade_d, u_h * 0.80, 2.0));
            if dl >= 1 {
                m.add(n::crate(`led_${i}`, m_led, [-bay_w * 0.34, -d * 0.5 + 36.0, uz], 16.0, 6.0, 8.0));
                m.add(n::crate(`pull_${i}`, n::bright(), [bay_w * 0.34, -d * 0.5 + 33.0, uz], 10.0, 12.0, u_h * 0.46));
            }
        }

        // Front vented perimeter door frame + composed lower louver_bank + pull handle
        let df_t = 18.0;
        let df_y = -d * 0.5 + 4.0;
        let door_w = w - 2.0 * reveal;
        let door_h = cab_h - 2.0 * reveal;
        m.add(hw::bevel_box("door_rail_l", m_trim, [-(door_w - post_w) * 0.5, df_y, foot_h + cab_h * 0.5], post_w, df_t, door_h, 3.0));
        m.add(hw::bevel_box("door_rail_r", m_trim, [(door_w - post_w) * 0.5, df_y, foot_h + cab_h * 0.5], post_w, df_t, door_h, 3.0));
        let dt_h = post_w - 4.0;
        m.add(hw::bevel_box("door_rail_t", m_trim, [0.0, df_y, foot_h + cab_h - reveal - dt_h * 0.5], door_w - 2.0 * post_w + 4.0, df_t - 2.0, dt_h, 3.0));
        m.add(hw::bevel_box("door_rail_b", m_trim, [0.0, df_y, foot_h + reveal + post_w * 0.5], door_w - 2.0 * post_w + 4.0, df_t - 2.0, post_w, 3.0));

        let lv_w = door_w - 2.0 * post_w + 6.0;
        let lv_h = n::lo(bay_h * 0.25, 420.0);
        if lv_w >= 300.0 && lv_h >= 200.0 {
            let lv_z = foot_h + post_w + lv_h * 0.5;
            let lv = gen("louver_bank", #{ size: [lv_w, lv_h], depth: 24.0, framed: true, paint: "steel", trim: "iron" });
            m.place("rack_louver", lv.faced([0.0, -1.0, 0.0], [0.0, df_y + 4.0, lv_z]));
        }

        // Door pull handle anchored directly on right stile (door_rail_r)
        let hx = (door_w - post_w) * 0.5;
        m.add(rod("door_handle", n::bright(), [hx, df_y - 24.0, h * 0.46], [hx, df_y - 24.0, h * 0.56], 9.0, 8));
        m.add(rod("door_h_top", n::bright(), [hx, df_y, h * 0.56], [hx, df_y - 24.0, h * 0.56], 7.0, 6));
        m.add(rod("door_h_bot", n::bright(), [hx, df_y, h * 0.46], [hx, df_y - 24.0, h * 0.46], 7.0, 6));

        // Top roof cable gland preserved at all LODs (offset to rear corner so top center remains open)
        m.add(hw::cable_gland("rack_gland", n::steel(), n::bright(), [w * 0.28, d * 0.30, h], [0.0, 0.0, 1.0], 20.0, 48.0));

        m.site("screen_bay", [0.0, -1.0, 0.0], [0.0, df_y - 12.0, foot_h + cab_h * 0.58], [bay_w * 0.88, blade_zone_h]);
        m.site("control_deck", [0.0, -1.0, 0.0], [0.0, df_y - 12.0, foot_h + cab_h * 0.35], [bay_w * 0.88, 220.0]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [w, d]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, d]);
        m.port("conduit_in", [w * 0.28, d * 0.30, h + 46.0], [0.0, 0.0, 1.0], #{ kind: "conduit", size: 40.0, gender: "female", radius: 24.0 });
        m.report("control_console", #{ style: st, width: w, depth: d, height: h });
    } else {
        // wall_kiosk
        let reveal = 3.0;
        let body_raw = hw::bevel_box("kiosk_body", m_body, [0.0, 0.0, h * 0.5], w, d, h, 8.0);
        let bz_w = w * 0.78;
        let bz_h = h * 0.48;
        let bz_z = h * 0.62;
        let scr_w = bz_w - 40.0;
        let scr_h = bz_h - 40.0;
        // Cut real recessed display cavity into front face
        let scr_cav = n::crate("scr_cav", m_body, [0.0, -d * 0.5 + 8.0, bz_z], scr_w, 26.0, scr_h);
        m.add(cut(body_raw, [scr_cav]));

        // Protective perimeter bezel frame around display cavity
        let fw = 22.0;
        m.add(hw::bevel_box("kiosk_bz_t", m_trim, [0.0, -d * 0.5 - 2.0, bz_z + (bz_h - fw) * 0.5], bz_w, 14.0, fw, 3.0));
        m.add(hw::bevel_box("kiosk_bz_b", m_trim, [0.0, -d * 0.5 - 2.0, bz_z - (bz_h - fw) * 0.5], bz_w, 14.0, fw, 3.0));
        m.add(hw::bevel_box("kiosk_bz_l", m_trim, [-(bz_w - fw) * 0.5, -d * 0.5 - 2.0, bz_z], fw, 16.0, bz_h - 2.0 * fw + 4.0, 3.0));
        m.add(hw::bevel_box("kiosk_bz_r", m_trim, [(bz_w - fw) * 0.5, -d * 0.5 - 2.0, bz_z], fw, 16.0, bz_h - 2.0 * fw + 4.0, 3.0));

        // Recessed emissive display panel + protective glazing inside bezel
        let m_kscr = mat_lit("M_Kiosk_Scr", [0.08, 0.25, 0.30], 0.0, 0.14, [0.18, 0.62, 0.72], 2.0, "emissive_optic");
        let m_glass = mat("M_Kiosk_Glass", [0.78, 0.84, 0.86], 0.0, 0.06, "automotive_glass");
        m.add(n::crate("kiosk_scr", m_kscr, [0.0, -d * 0.5 + 18.0, bz_z], scr_w + 4.0, 8.0, scr_h + 4.0));
        m.add(n::crate("kiosk_glass", m_glass, [0.0, -d * 0.5 + 4.0, bz_z], scr_w + 8.0, 5.0, scr_h + 8.0));

        // Mushroom E-stop + collared indicator buttons on lower control face
        let es_o = [w * 0.24, -d * 0.5, h * 0.22];
        let m_yel = mat("M_Estop_Yell", [0.88, 0.68, 0.05], 0.0, 0.40, "plastic");
        let m_red = mat("M_Estop_Red", [0.76, 0.08, 0.06], 0.0, 0.32, "plastic");
        let es_sides = if dl >= 2 { 18 } else if dl == 1 { 12 } else { 10 };
        m.add(lathe("kiosk_estop_collar", m_yel, es_o, [0.0, -1.0, 0.0], [
            [0.0, -3.0], [25.0, -3.0], [25.0, 6.0], [22.0, 9.0], [13.0, 9.0], [13.0, 1.0], [0.0, 1.0]
        ], es_sides));
        m.add(lathe("kiosk_estop", m_red, es_o, [0.0, -1.0, 0.0], [
            [0.0, 0.0], [8.5, 0.0], [8.5, 14.0], [19.5, 16.0], [20.0, 21.0], [16.5, 27.0], [8.5, 29.5], [0.0, 29.5]
        ], es_sides));

        let m_kled = mat_lit("M_Kiosk_LED", [0.06, 0.32, 0.12], 0.0, 0.18, [0.12, 0.92, 0.32], 2.2, "emissive_optic");
        for i in 0..3 {
            let bx = -w * 0.26 + i.to_float() * 44.0;
            let bo = [bx, -d * 0.5, h * 0.22];
            if dl >= 1 {
                m.add(lathe(`k_btn_bz_${i}`, m_trim, bo, [0.0, -1.0, 0.0], [
                    [0.0, -3.5], [11.0, -3.5], [11.0, 3.0], [8.5, 5.0], [0.0, 5.0]
                ], 10));
            }
            m.add(lathe(`k_btn_${i}`, m_kled, bo, [0.0, -1.0, 0.0], [
                [0.0, -1.5], [7.8, -1.5], [7.8, 7.5], [6.0, 9.5], [0.0, 9.5]
            ], 10));
        }

        // Flush rear wall-mount flange plate, rubber gasket seal, and bolted mounting ears at Y = d/2
        m.add(hw::bevel_box("wall_mount_plate", m_trim, [0.0, d * 0.5 - 3.0, h * 0.5], w - 2.0 * reveal, 10.0, h - 2.0 * reveal, 2.5));
        m.add(n::crate("wall_gasket", n::rubber(), [0.0, d * 0.5 + 1.5, h * 0.5], w - 24.0, 4.0, h - 24.0));
        for gx in [-1.0, 1.0] {
            for gz in [h * 0.16, h * 0.84] {
                m.add(hw::mount_ear_xy(`ear_${gx}_${gz.round().to_int()}`, m_trim, n::bright(), [gx * w * 0.5, d * 0.5 - 10.0, gz], if gx < 0.0 { 180.0 } else { 0.0 }, 36.0, 38.0, 12.0, true));
            }
        }

        // Cable glands preserved across ALL detail levels (including dl == 0)
        m.add(hw::cable_gland("kg_l", n::steel(), n::bright(), [-w * 0.22, 0.0, 0.0], [0.0, 0.0, -1.0], 14.0, 42.0));
        m.add(hw::cable_gland("kg_r", n::steel(), n::bright(), [w * 0.22, 0.0, 0.0], [0.0, 0.0, -1.0], 14.0, 42.0));

        m.site("screen_bay", [0.0, -1.0, 0.0], [0.0, -d * 0.5 - 6.0, bz_z], [bz_w, bz_h]);
        m.site("control_deck", [0.0, -1.0, 0.0], [0.0, -d * 0.5 - 2.0, h * 0.22], [w * 0.78, h * 0.28]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [w, d]);
        m.site("base", [0.0, 1.0, 0.0], [0.0, d * 0.5 + 3.5, h * 0.5], [w, h]);
        m.port("conduit_in", [-w * 0.22, 0.0, -40.0], [0.0, 0.0, -1.0], #{ kind: "conduit", size: 28.0, gender: "female", radius: 16.0 });
        m.report("control_console", #{ style: st, width: w, depth: d, height: h });
    }
    m
}
