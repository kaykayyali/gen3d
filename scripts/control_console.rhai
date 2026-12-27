// Industrial/sci-fi angled operator control console desk, vented server rack cabinet, or wall HMI kiosk.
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
           kit_insert: "true to populate gen-kit display and keyboard modules on angled_desk (true)",
           paint: "optional enclosure paint override",
           trim: "optional door/hardware paint override"
       },
       places: #{ screen_bay: "upper angled screen mount site", control_deck: "sloped operator keyboard/control site", top: "top roof site", base: "floor contact site" },
       example: #{ style: "angled_desk", size: [1200, 760, 1320], kit_insert: true } }
}

fn make(s) {
    n::fields(s, ["style", "size", "kit_insert", "paint", "trim"]);
    let st = n::opt(s, "style", "angled_desk");
    let sz = n::opt(s, "size", if st == "server_rack" { [720.0, 820.0, 2050.0] } else if st == "wall_kiosk" { [520.0, 260.0, 620.0] } else { [1200.0, 760.0, 1320.0] });
    let kit_on = if s.contains("kit_insert") && s.kit_insert != () { s.kit_insert } else { true };
    if st != "angled_desk" && st != "server_rack" && st != "wall_kiosk" {
        throw `style must be angled_desk, server_rack, or wall_kiosk; not ${st}`;
    }
    let w = sz[0]; let d = sz[1]; let h = sz[2];
    if w < 400.0 || w > 2400.0 || d < 220.0 || d > 1400.0 || h < 450.0 || h > 2400.0 {
        throw `size must be 400..2400 x 220..1400 x 450..2400 mm, not ${w} x ${d} x ${h}`;
    }

    let dl = detail_level();
    let m_body = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Console_Steel", [0.18, 0.20, 0.22], 0.65, 0.44, "powder_coat") };
    let m_trim = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::iron() };
    let m = model();

    if st == "angled_desk" {
        let base_h = 80.0;
        let deck_z = n::lo(h * 0.58, 860.0);
        let deck_lip = deck_z - 55.0;
        // Side elevation profile in YZ plane (Y = front -d/2 to back +d/2, Z = 0..h)
        let prof = [
            [-d * 0.44, base_h - 6.0],
            [d * 0.48, base_h - 6.0],
            [d * 0.48, h],
            [d * 0.04, h],
            [-d * 0.14, deck_z],
            [-d * 0.50, deck_lip],
            [-d * 0.50, deck_lip - 76.0],
            [-d * 0.44, deck_lip - 110.0]
        ];
        // Extrude along X via +90 X then +90 Z => X=w, Y=u, Z=v
        let cab = extrude("console_body", m_body, prof, w)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
            .moved([-w * 0.5, 0.0, 0.0]);
        m.add(cab);
        // Skid base plinth + front/rear feet resting cleanly at Z = 0
        for sx in [-w * 0.44, w * 0.44] {
            m.add(hw::bevel_box(`skid_${sx.round().to_int()}`, m_trim, [sx, 0.0, base_h * 0.5], 88.0, d * 0.94, base_h, 4.0));
        }
        m.add(hw::bevel_box("kick_plate", m_trim, [0.0, -d * 0.40, base_h * 0.5], w * 0.88, 32.0, base_h - 14.0, 2.0));

        // Slatted front louver vents & rear service door + cable glands
        let n_lv = if dl >= 2 { 6 } else { 4 };
        for i in 0..n_lv {
            let lz = base_h + 110.0 + i.to_float() * 34.0;
            if lz < deck_lip - 170.0 {
                m.add(n::crate(`louver_${i}`, m_trim, [0.0, -d * 0.45, lz], w * 0.52, 16.0, 14.0));
            }
        }
        if dl >= 1 {
            m.add(hw::bevel_box("rear_door", m_trim, [0.0, d * 0.48 + 4.0, h * 0.48], w * 0.82, 16.0, h * 0.72, 3.0));
            m.add(hw::cable_gland("gland_l", n::steel(), n::bright(), [-w * 0.30, d * 0.48, base_h + 90.0], [0.0, 1.0, 0.0], 16.0, 48.0));
            m.add(hw::cable_gland("gland_r", n::steel(), n::bright(), [w * 0.30, d * 0.48, base_h + 90.0], [0.0, 1.0, 0.0], 16.0, 48.0));
        }

        // Angled turret frame & control deck bezels
        let scr_c = [0.0, -d * 0.05, (deck_z + h) * 0.5];
        let scr_ang = ((-d * 0.14 - d * 0.04) / (h - deck_z)).atan() * 180.0 / PI(); // tilt forward
        let deck_c = [0.0, -d * 0.32, (deck_z + deck_lip) * 0.5];
        let deck_pitch = ((deck_z - deck_lip) / (d * 0.36)).atan() * 180.0 / PI();
        let bezel_w = w * 0.80;
        let bezel_h = n::hi(180.0, (h - deck_z) * 0.72);
        let deck_w = w * 0.82;
        let deck_d = n::hi(140.0, d * 0.32);

        if kit_on {
            let disp = gen("display", #{ size: [n::lo(bezel_w * 0.62, 520.0), n::lo(bezel_h * 0.72, 340.0)], seed: 3 });
            m.place("disp", disp.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 72.0).moved([0.0, -d * 0.045, scr_c[2]]));
            let kb = gen("keyboard", #{ size: [n::lo(deck_w * 0.55, 420.0), n::lo(deck_d * 0.65, 160.0)], seed: 5 });
            let kb_y = -d * 0.32;
            let kb_z = deck_lip + (kb_y + d * 0.50) / (d * 0.36) * (deck_z - deck_lip) - 4.0;
            m.place("kb", kb.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], deck_pitch).moved([-w * 0.14, kb_y, kb_z]));
        } else {
            m.add(hw::bevel_box("screen_bezel", m_trim, scr_c, bezel_w, 26.0, bezel_h, 6.0).turned(scr_c, [1.0, 0.0, 0.0], scr_ang));
            m.add(n::crate("screen_glass", glow("M_Console_Screen", [0.16, 0.58, 0.65], 1.8), [0.0, -d * 0.068, scr_c[2]], bezel_w * 0.82, 12.0, bezel_h * 0.78).turned(scr_c, [1.0, 0.0, 0.0], scr_ang));
        }
        // Physical push buttons & E-stop seated firmly into the sloped operator deck
        let e_y = -d * 0.32;
        let e_z = deck_lip + (e_y + d * 0.50) / (d * 0.36) * (deck_z - deck_lip) - 6.0;
        let e_stop_o = [w * 0.30, e_y, e_z];
        m.add(n::drum("estop_base", mat("M_Estop_Yell", [0.88, 0.68, 0.05], 0.0, 0.4, "plastic"), e_stop_o, [0.0, -0.15, 0.98], 26.0, -14.0, 14.0, 12));
        m.add(n::drum("estop_cap", mat("M_Estop_Red", [0.76, 0.08, 0.06], 0.0, 0.35, "plastic"), e_stop_o, [0.0, -0.15, 0.98], 20.0, 10.0, 32.0, 12));
        let n_btns = if dl >= 2 { 5 } else { 3 };
        for i in 0..n_btns {
            let bx = w * 0.16 + i.to_float() * 32.0;
            let by = -d * 0.25;
            let bz = deck_lip + (by + d * 0.50) / (d * 0.36) * (deck_z - deck_lip) - 4.0;
            if bx < w * 0.40 {
                m.add(n::drum(`btn_${i}`, glow(if i == 0 { "M_LED_Grn" } else { "M_LED_Amb" }, if i == 0 { [0.12, 0.92, 0.32] } else { [1.0, 0.65, 0.10] }, 2.2), [bx, by, bz], [0.0, -0.15, 0.98], 8.0, -10.0, 10.0, 8));
            }
        }
        if dl >= 2 {
            m.add(n::gauge("deck_gauge", [-w * 0.30, -d * 0.05, scr_c[2] + 20.0], [0.0, -0.96, 0.24], 42.0));
        }

        m.site("screen_bay", [0.0, -0.96, 0.24], [0.0, -d * 0.06, scr_c[2]], [bezel_w, bezel_h]);
        m.site("control_deck", [0.0, -0.15, 0.98], [0.0, -d * 0.32, deck_c[2] + 10.0], [deck_w, deck_d]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, d * 0.26, h], [w * 0.92, d * 0.44]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, d]);
        m.port("conduit_in", [w * 0.30, d * 0.48 + 46.0, base_h + 90.0], [0.0, 1.0, 0.0], #{ kind: "conduit", size: 32.0, gender: "female", radius: 18.0 });
        m.report("control_console", #{ style: st, width: w, depth: d, height: h, kit_insert: kit_on });
    } else if st == "server_rack" {
        let foot_h = 44.0;
        let cab_h = h - foot_h;
        // 4 leveling feet on Z = 0
        for fx in [-1.0, 1.0] {
            for fy in [-1.0, 1.0] {
                m.add(n::drum(`rack_foot_${fx}_${fy}`, m_trim, [fx * (w * 0.44), fy * (d * 0.44), 0.0], [0.0, 0.0, 1.0], 26.0, 0.0, foot_h + 6.0, 10));
            }
        }
        // Main cabinet enclosure + framed front/rear bezels
        m.add(hw::bevel_box("rack_shell", m_body, [0.0, 0.0, foot_h + cab_h * 0.5], w, d, cab_h, 8.0));
        m.add(hw::bevel_box("rack_door_frame", m_trim, [0.0, -d * 0.5 - 6.0, foot_h + cab_h * 0.5], w * 0.92, 22.0, cab_h * 0.94, 4.0));
        // Stacked chassis blades + status LEDs
        let n_u = if dl >= 2 { 10 } else if dl == 1 { 7 } else { 5 };
        let u_h = (cab_h * 0.84) / n_u.to_float();
        let m_led = glow("M_Rack_LED", [0.15, 0.90, 0.52], 2.5);
        for i in 0..n_u {
            let uz = foot_h + cab_h * 0.10 + (i.to_float() + 0.5) * u_h;
            m.add(n::crate(`blade_${i}`, m_body, [0.0, -d * 0.5 - 18.0, uz], w * 0.78, 12.0, u_h * 0.78));
            if dl >= 1 {
                m.add(n::crate(`led_${i}`, m_led, [-w * 0.30, -d * 0.5 - 24.0, uz], 16.0, 6.0, 8.0));
            }
        }
        // Door pull handle on right edge
        m.add(rod("door_handle", n::bright(), [w * 0.40, -d * 0.5 - 32.0, h * 0.46], [w * 0.40, -d * 0.5 - 32.0, h * 0.56], 9.0, 8));
        m.add(rod("door_h_top", n::bright(), [w * 0.40, -d * 0.5 - 10.0, h * 0.56], [w * 0.40, -d * 0.5 - 32.0, h * 0.56], 7.0, 6));
        m.add(rod("door_h_bot", n::bright(), [w * 0.40, -d * 0.5 - 10.0, h * 0.46], [w * 0.40, -d * 0.5 - 32.0, h * 0.46], 7.0, 6));

        m.site("screen_bay", [0.0, -1.0, 0.0], [0.0, -d * 0.5 - 24.0, h * 0.5], [w * 0.78, cab_h * 0.84]);
        m.site("control_deck", [0.0, -1.0, 0.0], [0.0, -d * 0.5 - 24.0, h * 0.35], [w * 0.78, 220.0]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [w, d]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, d]);
        m.port("conduit_in", [0.0, 0.0, h], [0.0, 0.0, 1.0], #{ kind: "conduit", size: 40.0, gender: "female", radius: 24.0 });
        m.report("control_console", #{ style: st, width: w, depth: d, height: h });
    } else {
        // wall_kiosk
        m.add(hw::bevel_box("kiosk_body", m_body, [0.0, 0.0, h * 0.5], w, d, h, 8.0));
        m.add(hw::bevel_box("kiosk_bezel", m_trim, [0.0, -d * 0.5 - 4.0, h * 0.62], w * 0.78, 18.0, h * 0.48, 4.0));
        m.add(n::crate("kiosk_scr", glow("M_Kiosk_Scr", [0.18, 0.62, 0.72], 2.0), [0.0, -d * 0.5 - 14.0, h * 0.62], w * 0.66, 8.0, h * 0.36));
        m.add(n::drum("kiosk_estop", mat("M_Estop_Red", [0.76, 0.08, 0.06], 0.0, 0.35, "plastic"), [w * 0.24, -d * 0.5, h * 0.22], [0.0, -1.0, 0.0], 22.0, 0.0, 26.0, 12));
        for gx in [-1.0, 1.0] {
            for gz in [h * 0.16, h * 0.84] {
                m.add(hw::mount_ear_xy(`ear_${gx}_${gz.round().to_int()}`, m_trim, n::bright(), [gx * w * 0.5, d * 0.5 - 10.0, gz], if gx < 0.0 { 180.0 } else { 0.0 }, 36.0, 38.0, 12.0, true));
            }
        }
        if dl >= 1 {
            m.add(hw::cable_gland("kg_l", n::steel(), n::bright(), [-w * 0.22, 0.0, 0.0], [0.0, 0.0, -1.0], 14.0, 42.0));
            m.add(hw::cable_gland("kg_r", n::steel(), n::bright(), [w * 0.22, 0.0, 0.0], [0.0, 0.0, -1.0], 14.0, 42.0));
        }
        m.site("screen_bay", [0.0, -1.0, 0.0], [0.0, -d * 0.5 - 16.0, h * 0.62], [w * 0.72, h * 0.42]);
        m.site("control_deck", [0.0, -1.0, 0.0], [0.0, -d * 0.5 - 6.0, h * 0.22], [w * 0.78, h * 0.28]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [w, d]);
        m.site("base", [0.0, 1.0, 0.0], [0.0, d * 0.5, h * 0.5], [w, h]);
        m.port("conduit_in", [-w * 0.22, 0.0, -40.0], [0.0, 0.0, -1.0], #{ kind: "conduit", size: 28.0, gender: "female", radius: 16.0 });
        m.report("control_console", #{ style: st, width: w, depth: d, height: h });
    }
    m
}
