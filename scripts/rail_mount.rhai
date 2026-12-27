// Modular weapon/tactical accessory hardware: Picatinny rail section, scope optic, baffled suppressor, or vertical foregrip.
// Oriented along +Y, Z-up, exposing typed picatinny_rail / muzzle_thread Ports for snap-on composition.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a MIL-STD-1913 Picatinny accessory rail section or quick-detach scope optic, baffled suppressor, or foregrip with typed ports",
       fits: #{ kind: "weapon_mod", min: [22, 60, 16], max: [85, 420, 145], styles: ["industrial", "old works"], ports: ["rail_top", "rail_clamp", "muzzle_in"] },
       units: "mm",
       fields: #{
           style: "rail_section, scope_optic, suppressor, or foregrip (rail_section)",
           length: "length along Y in mm, 0 for default or 60 to 420 (0)",
           slots: "recoil lug slot count on rail_section, 4 to 22 (12)",
           paint: "optional matte body paint override",
           trim: "optional fastener/glass trim override"
       },
       places: #{ bottom: "mounting underside site" },
       example: #{ style: "rail_section", length: 0, slots: 12 } }
}

fn make(s) {
    n::fields(s, ["style", "length", "slots", "paint", "trim"]);
    let st = n::opt(s, "style", "rail_section");
    let raw_l = n::opt(s, "length", 0.0);
    let slots = n::opt(s, "slots", 12.0).round().to_int();
    if st != "rail_section" && st != "scope_optic" && st != "suppressor" && st != "foregrip" {
        throw `style must be rail_section, scope_optic, suppressor, or foregrip; not ${st}`;
    }
    if raw_l != 0.0 && (raw_l < 60.0 || raw_l > 420.0) { throw `length must be 0 or 60..420 mm, not ${raw_l}`; }
    if slots < 4 || slots > 22 { throw `slots must be 4..22, not ${slots}`; }

    let dl = detail_level();
    let m_body = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Anodized_Black", [0.06, 0.065, 0.07], 0.82, 0.36, "steel") };
    let m_hw = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::bright() };
    let sides = if dl >= 2 { 28 } else if dl == 1 { 18 } else { 12 };
    let m = model();

    if st == "rail_section" {
        let L = if raw_l > 0.0 { raw_l } else { (slots.to_float() * 10.0) + 12.0 };
        let rw = 21.2;
        let base_h = 8.0;
        let tooth_h = 3.8;
        // Dovetail base bar extruded along Y (via +90 X -> Y=-w, so use +90 X then move Y=L/2)
        let dove = [
            [-rw * 0.42, 0.0],
            [rw * 0.42, 0.0],
            [rw * 0.42, base_h * 0.55],
            [rw * 0.50, base_h],
            [-rw * 0.50, base_h],
            [-rw * 0.42, base_h * 0.55]
        ];
        m.add(extrude("rail_base", m_body, dove, L).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, L * 0.5, 0.0]));
        // Transverse recoil lugs along top face (count scaled modestly to keep CSG crisp & fast)
        let n_lug = n::lo(slots.to_float(), 22.0).round().to_int();
        let pitch = (L - 8.0) / n_lug.to_float();
        let tw = pitch * 0.52;
        for i in 0..n_lug {
            let py = -L * 0.5 + 4.0 + (i.to_float() + 0.5) * pitch;
            m.add(n::crate(`lug_${i}`, m_body, [0.0, py, base_h + tooth_h * 0.5 - 1.0], rw, tw, tooth_h + 2.0));
        }
        if dl >= 1 {
            for sy in [-L * 0.36, 0.0, L * 0.36] {
                m.add(hw::bolt_washer(`rail_screw_${sy.round().to_int()}`, m_hw, [0.0, sy, base_h + tooth_h - 1.5], [0.0, 0.0, 1.0], 5.5, 2.5));
            }
        }
        m.port("rail_top", [0.0, 0.0, base_h + tooth_h], [0.0, 0.0, 1.0], #{ kind: "picatinny_rail", size: rw, gender: "male", radius: rw * 0.5 });
        m.site("bottom", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [rw, L]);
        m.report("rail_mount", #{ style: st, length: L, slots: n_lug });
    } else if st == "scope_optic" {
        let L = if raw_l > 0.0 { raw_l } else { 280.0 };
        let cz = 48.0;
        let obj_r = 25.0;
        let tube_r = 15.5;
        let eye_r = 21.0;
        // Turned stepped aluminum scope body along +Y
        let prof = [
            [0.0, -L * 0.5], [eye_r, -L * 0.5], [eye_r, -L * 0.30],
            [tube_r, -L * 0.22], [tube_r, L * 0.22],
            [obj_r, L * 0.34], [obj_r, L * 0.5], [0.0, L * 0.5]
        ];
        m.add(lathe("scope_body", m_body, [0.0, 0.0, cz], [0.0, 1.0, 0.0], prof, sides));
        m.add(n::drum("lens_front", n::glass(), [0.0, L * 0.5 - 3.0, cz], [0.0, 1.0, 0.0], obj_r * 0.82, 0.0, 6.0, sides));
        m.add(n::drum("lens_rear", n::glass(), [0.0, -L * 0.5 - 3.0, cz], [0.0, 1.0, 0.0], eye_r * 0.78, 0.0, 6.0, sides));
        // Central elevation & windage turrets
        m.add(hw::bevel_box("turret_saddle", m_body, [0.0, 0.0, cz], 36.0, 38.0, 36.0, 4.0));
        m.add(n::drum("turret_elev", m_body, [0.0, 0.0, cz + 14.0], [0.0, 0.0, 1.0], 11.5, 0.0, 19.0, if dl >= 2 { 20 } else { 10 }));
        m.add(n::drum("turret_wind", m_body, [14.0, 0.0, cz], [1.0, 0.0, 0.0], 11.5, 0.0, 19.0, if dl >= 2 { 20 } else { 10 }));
        // Dual split Picatinny mount rings resting down to Z = 0
        for ry in [-L * 0.16, L * 0.16] {
            m.add(n::band(`ring_${ry.round().to_int()}`, m_body, [0.0, ry - 11.0, cz], [0.0, 1.0, 0.0], tube_r - 1.5, tube_r + 6.5, 0.0, 22.0, sides));
            m.add(hw::bevel_box(`clamp_${ry.round().to_int()}`, m_body, [0.0, ry, cz * 0.40], 26.0, 24.0, cz * 0.80, 2.5));
            if dl >= 1 {
                m.add(hw::bolt_washer(`cross_b_${ry.round().to_int()}`, m_hw, [13.0, ry, 10.0], [1.0, 0.0, 0.0], 8.0, 5.0));
            }
        }
        m.port("rail_clamp", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "picatinny_rail", size: 21.2, gender: "female", radius: 12.0 });
        m.site("bottom", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [26.0, L * 0.4]);
        m.report("rail_mount", #{ style: st, length: L });
    } else if st == "suppressor" {
        let L = if raw_l > 0.0 { raw_l } else { 180.0 };
        let r = 19.5;
        let cz = r + 2.0;
        let prof = [
            [0.0, -L * 0.5], [r * 1.12, -L * 0.5], [r * 1.12, -L * 0.36],
            [r, -L * 0.34], [r, L * 0.46], [r * 0.88, L * 0.5], [0.0, L * 0.5]
        ];
        m.add(lathe("sup_body", m_body, [0.0, 0.0, cz], [0.0, 1.0, 0.0], prof, sides));
        m.add(n::drum("muzzle_bore", n::iron(), [0.0, L * 0.5 - 4.0, cz], [0.0, 1.0, 0.0], 6.5, 0.0, 5.0, 12));
        if dl >= 1 {
            let n_rib = if dl >= 2 { 6 } else { 4 };
            for i in 0..n_rib {
                let py = -L * 0.24 + i.to_float() * (L * 0.56 / (n_rib - 1).to_float());
                m.add(n::band(`rib_${i}`, m_body, [0.0, py, cz], [0.0, 1.0, 0.0], r - 2.0, r + 1.8, 0.0, 7.0, sides));
            }
        }
        m.port("muzzle_in", [0.0, -L * 0.5, cz], [0.0, -1.0, 0.0], #{ kind: "muzzle_thread", size: 14.0, gender: "female", radius: 14.0 });
        m.port("muzzle_out", [0.0, L * 0.5, cz], [0.0, 1.0, 0.0], #{ kind: "muzzle_thread", size: 14.0, gender: "male", radius: 14.0 });
        m.site("bottom", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [r * 2.0, L]);
        m.report("rail_mount", #{ style: st, length: L, radius: r });
    } else {
        // foregrip hanging downward from top Picatinny clamp (Z = 0..108)
        let gz = 108.0;
        m.add(hw::bevel_box("grip_clamp", m_body, [0.0, 0.0, gz - 12.0], 30.0, 78.0, 24.0, 3.0));
        if dl >= 1 {
            m.add(hw::bolt_washer("fg_bolt", m_hw, [15.0, 0.0, gz - 12.0], [1.0, 0.0, 0.0], 8.0, 5.0));
        }
        let rings = [
            [[0.0, 10.0, gz - 20.0], [0.0, 0.0, 1.0], [[-13.0, -24.0], [13.0, -24.0], [13.0, 26.0], [-13.0, 26.0]]],
            [[0.0, -4.0, 48.0], [0.0, 0.0, 1.0], [[-12.5, -18.0], [12.5, -18.0], [12.5, 22.0], [-12.5, 22.0]]],
            [[0.0, -12.0, 0.0], [0.0, 0.0, 1.0], [[-11.5, -16.0], [11.5, -16.0], [11.5, 19.0], [-11.5, 19.0]]]
        ];
        m.add(loft_frames("grip_body", m_body, rings, true));
        m.port("rail_clamp", [0.0, 0.0, gz], [0.0, 0.0, 1.0], #{ kind: "picatinny_rail", size: 21.2, gender: "female", radius: 12.0 });
        m.site("bottom", [0.0, 0.0, -1.0], [0.0, -12.0, 0.0], [26.0, 40.0]);
        m.report("rail_mount", #{ style: st, height: gz });
    }
    m
}
