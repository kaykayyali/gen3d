// Modular weapon/tactical accessory hardware: Picatinny rail section, scope optic, baffled suppressor, or vertical foregrip.
// Oriented along +Y, Z-up, exposing typed picatinny_rail / muzzle_thread Ports for snap-on composition.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a MIL-STD-1913 Picatinny accessory rail section or quick-detach scope optic, baffled suppressor, or foregrip with typed ports",
       fits: #{ kind: "weapon_mod", min: [22, 60, 16], max: [85, 420, 145], styles: ["industrial", "old works"], ports: ["rail_top", "rail_clamp", "muzzle_in", "muzzle_out"] },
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
    let m_body = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Anodized_Black", [0.06, 0.065, 0.07], 0.82, 0.34, "anodized_aluminum") };
    let m_hw = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { mat("M_Hardware_Stainless", [0.18, 0.19, 0.20], 0.90, 0.28, "brushed_steel") };
    let m_lens = mat("M_Optic_Lens", [0.32, 0.56, 0.72], 0.0, 0.06, "optical_polycarbonate");
    let sides = if dl >= 2 { 28 } else if dl == 1 { 18 } else { 12 };
    let m = model();

    if st == "rail_section" {
        let L = if raw_l > 0.0 { raw_l } else { (slots.to_float() * 10.0) + 12.0 };
        let rw = 21.2;
        let base_h = 7.5;
        let tooth_h = 4.3;
        let rail_h = base_h + tooth_h; // 11.8 mm exact
        let ch = 0.55;
        let base_w = 16.0;
        let neck_w = 15.6;

        // MIL-STD-1913 Picatinny dovetail cross-section matching hw::rail_clamp_interface with 0.55 mm edge-break chamfers
        let rail_sec = [
            [-base_w * 0.5 + ch, 0.0],
            [base_w * 0.5 - ch, 0.0],
            [base_w * 0.5, ch],
            [base_w * 0.5, 3.0],
            [neck_w * 0.5, 5.2],
            [neck_w * 0.5, 7.2],
            [rw * 0.5, 9.2],
            [rw * 0.5, rail_h - ch],
            [rw * 0.5 - ch, rail_h],
            [-rw * 0.5 + ch, rail_h],
            [-rw * 0.5, rail_h - ch],
            [-rw * 0.5, 9.2],
            [-neck_w * 0.5, 7.2],
            [-neck_w * 0.5, 5.2],
            [-base_w * 0.5, 3.0],
            [-base_w * 0.5, ch]
        ];
        // +90 X maps (x, y, z) -> (x, -z, y); shift Y by +L/2 so Y spans [-L/2, +L/2] and Z spans [0, 11.8]
        let rail_blank = extrude_beveled("rail_body", m_body, rail_sec, L, ch)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([0.0, L * 0.5, 0.0]);

        let n_slots = n::lo(slots.to_float(), 22.0).round().to_int();
        let pitch = (L - 12.0) / n_slots.to_float(); // 10.0 mm nominal MIL-STD-1913 pitch; n_slots == actual cut slots
        let slot_w = pitch * 0.51; // >= 5.1 mm clears hw::rail_clamp_interface 4.8 mm recoil_lug cleanly
        let cutters = [];
        let slot_ys = [];
        for k in 0..n_slots {
            let sy = (k.to_float() - (n_slots.to_float() - 1.0) * 0.5) * pitch;
            slot_ys.push(sy);
            cutters.push(hw::bevel_box(`slot_${k}`, m_body, [0.0, sy, base_h + tooth_h * 0.5 + 1.0], rw + 4.0, slot_w, tooth_h + 2.0, 0.45));
        }

        // Seated counterbored socket-head screws inside slot floors (top <= 7.15 mm, well below Z=11.8!)
        // Cut a true recessed 6-sided hex socket void into each screw head instead of adding a raised solid hex plug.
        let screw_idxs = if n_slots >= 5 { [0, n_slots / 2, n_slots - 1] } else { [0, n_slots - 1] };
        let hr = 2.8;
        let hh = 2.6;
        let hex_d = n::lo(hh * 0.48, hr * 0.65);
        for si in screw_idxs {
            let sy = slot_ys[si];
            let cb = hw::counterbored_screw(`rail_screw_${si}`, m_hw, [0.0, sy, base_h], [0.0, 0.0, 1.0], hr, hh);
            cutters.push(cb.cutter);
            let hex_void = rod(`rail_screw_hexvoid_${si}`, m_hw, [0.0, sy, base_h - 0.35 - hex_d - 0.25], [0.0, sy, base_h + 0.5], hr * 0.60, 6);
            m.add(cut(cb.parts[0], [hex_void]));
        }

        m.add(cut(rail_blank, cutters));
        m.port("rail_top", [0.0, 0.0, rail_h], [0.0, 0.0, 1.0], #{ kind: "picatinny_rail", size: rw, gender: "male", radius: rw * 0.5 });
        m.site("bottom", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [base_w, L]);
        m.report("rail_mount", #{ style: st, length: L, slots: n_slots });
    } else if st == "scope_optic" {
        let L = if raw_l > 0.0 { raw_l } else { 280.0 };
        let clamp_z = 9.8; // xnut outer radius 6.4 at clamp_z - 3.4 sits flush at Z = 0.0
        let cz = 58.0;
        let obj_r = 25.0;
        let tube_r = 15.5;
        let eye_r = 21.0;

        // Turned stepped aluminum scope body along +Y with recessed ocular and objective lens bores
        let prof = [
            [eye_r * 0.78, -L * 0.5],
            [eye_r, -L * 0.5],
            [eye_r, -L * 0.30],
            [tube_r, -L * 0.22],
            [tube_r, L * 0.22],
            [obj_r, L * 0.34],
            [obj_r, L * 0.5],
            [obj_r * 0.84, L * 0.5],
            [obj_r * 0.84, L * 0.5 - 14.0],
            [0.0, L * 0.5 - 14.0],
            [0.0, -L * 0.5 + 10.0],
            [eye_r * 0.78, -L * 0.5 + 10.0]
        ];
        m.add(lathe("scope_body", m_body, [0.0, 0.0, cz], [0.0, 1.0, 0.0], prof, sides));
        m.add(n::drum("lens_front", m_lens, [0.0, L * 0.5 - 12.0, cz], [0.0, 1.0, 0.0], obj_r * 0.82, 0.0, 5.0, sides));
        m.add(n::drum("lens_rear", m_lens, [0.0, -L * 0.5 + 4.0, cz], [0.0, 1.0, 0.0], eye_r * 0.76, 0.0, 5.0, sides));

        if dl >= 1 {
            // Zoom magnification throw collar
            m.add(n::band("zoom_ring", m_body, [0.0, -L * 0.29, cz], [0.0, 1.0, 0.0], eye_r - 1.5, eye_r + 1.8, 0.0, 14.0, sides));
            m.add(hw::bevel_box("throw_lever", m_body, [eye_r + 2.0, -L * 0.29 + 7.0, cz + 6.0], 7.0, 8.0, 10.0, 1.2));
        }

        // Central elevation & windage turrets with chamfered caps
        m.add(hw::bevel_box("turret_saddle", m_body, [0.0, 0.0, cz], 36.0, 38.0, 36.0, 3.5));
        let tsides = if dl >= 2 { 22 } else if dl == 1 { 14 } else { 10 };
        m.add(lathe("turret_elev", m_body, [0.0, 0.0, cz + 14.0], [0.0, 0.0, 1.0], [
            [0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [11.8, 7.0], [11.8, 17.5], [10.5, 19.0], [0.0, 19.0]
        ], tsides));
        m.add(lathe("turret_wind", m_body, [14.0, 0.0, cz], [1.0, 0.0, 0.0], [
            [0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [11.8, 7.0], [11.8, 17.5], [10.5, 19.0], [0.0, 19.0]
        ], tsides));

        // Dual split Picatinny mount rings using shared hw::rail_clamp_interface (aligned to 10 mm slot centers ±45 mm when L >= 140)
        let ring_ys = if L >= 140.0 { [-45.0, 45.0] } else { [-L * 0.16, L * 0.16] };
        let r_steps = if dl >= 2 { 12 } else if dl == 1 { 8 } else { 6 };
        let r_wall = 5.5;
        let r_in = tube_r - 0.4;
        let r_w = 22.0;
        let r_mid = tube_r + r_wall * 0.5;
        let idx = 0;
        for ry in ring_ys {
            // Lower dovetail clamp saddle + jaw + recoil cross-lug + cross-bolt
            m.add(hw::rail_clamp_interface(`clamp_${idx}`, m_body, m_hw, [0.0, ry, clamp_z], 24.0, 4, true));
            // Pedestal riser bridging clamp saddle top (Z = clamp_z + 9.8) to lower ring bottom
            let ped_z0 = clamp_z + 9.2;
            let ped_z1 = cz - r_in - r_wall * 0.5;
            m.add(hw::bevel_box(`ped_${idx}`, m_body, [0.0, ry, (ped_z0 + ped_z1) * 0.5], 22.0, 22.0, ped_z1 - ped_z0, 1.5));

            // Split lower & upper half-rings with visible 3.2 mm horizontal clamping gap at Z = cz
            let lo_arc = [];
            let hi_arc = [];
            for k in 0..=r_steps {
                let a_lo = (186.0 + 168.0 * k.to_float() / r_steps.to_float()) * PI() / 180.0;
                lo_arc.push([r_in * a_lo.cos(), -r_in * a_lo.sin()]);
                let a_hi = (6.0 + 168.0 * k.to_float() / r_steps.to_float()) * PI() / 180.0;
                hi_arc.push([r_in * a_hi.cos(), -r_in * a_hi.sin()]);
            }
            // curved_shell extrudes +Z; turned([1,0,0], -90) maps (x, y, z) -> (x, z, -y)
            m.add(curved_shell(`ring_lo_${idx}`, m_body, lo_arc, r_w, r_wall, 0.0, r_steps)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
                .moved([0.0, ry - r_w * 0.5, cz]));
            m.add(curved_shell(`ring_hi_${idx}`, m_body, hi_arc, r_w, r_wall, 0.0, r_steps)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
                .moved([0.0, ry - r_w * 0.5, cz]));

            // Split clamping flange ears + vertical ring cap screws across the clamping gap
            for sx in [-1.0, 1.0] {
                let ex = sx * (r_mid + 5.8);
                m.add(hw::bevel_box(`ear_lo_${idx}_${sx.round().to_int()}`, m_body, [ex, ry, cz - 4.8], 10.0, r_w, 6.4, 0.8));
                m.add(hw::bevel_box(`ear_hi_${idx}_${sx.round().to_int()}`, m_body, [ex, ry, cz + 4.8], 10.0, r_w, 6.4, 0.8));
                if dl >= 1 {
                    let b_ys = if dl >= 2 { [ry - 5.2, ry + 5.2] } else { [ry] };
                    for by in b_ys {
                        m.add(rod(`cap_bolt_${idx}_${sx.round().to_int()}_${by.round().to_int()}`, m_hw, [ex, by, cz - 8.2], [ex, by, cz + 9.2], 2.0, if dl >= 2 { 10 } else { 6 }));
                    }
                }
            }
            idx += 1;
        }
        m.port("rail_clamp", [0.0, 0.0, clamp_z], [0.0, 0.0, -1.0], #{ kind: "picatinny_rail", size: 21.2, gender: "female", radius: 10.6 });
        m.site("bottom", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [35.2, L * 0.4]);
        m.report("rail_mount", #{ style: st, length: L });
    } else if st == "suppressor" {
        let L = if raw_l > 0.0 { raw_l } else { 180.0 };
        let r = 19.5;
        let cz = r * 1.14;
        // Outer suppressor profile with stepped mounting collar and chamfered muzzle cap
        let prof = [
            [0.0, -L * 0.5],
            [r * 1.14, -L * 0.5],
            [r * 1.14, -L * 0.36],
            [r, -L * 0.33],
            [r, L * 0.46],
            [r * 0.86, L * 0.5],
            [0.0, L * 0.5]
        ];
        let sup_blank = lathe("sup_body", m_body, [0.0, 0.0, cz], [0.0, 1.0, 0.0], prof, sides);
        // Cut real threaded rear mounting bore AND recessed front endcap/baffle aperture cavity
        let rear_cut = lathe("sup_rear_bore", m_body, [0.0, 0.0, cz], [0.0, 1.0, 0.0], [
            [0.0, -L * 0.5 - 2.0], [8.8, -L * 0.5 - 2.0], [8.8, -L * 0.5 + 4.0],
            [7.2, -L * 0.5 + 5.0], [7.2, -L * 0.5 + 24.0], [0.0, -L * 0.5 + 24.0]
        ], sides);
        let front_cut = lathe("sup_front_cav", m_body, [0.0, 0.0, cz], [0.0, 1.0, 0.0], [
            [0.0, L * 0.5 - 32.0], [5.4, L * 0.5 - 32.0], [5.4, L * 0.5 - 10.0],
            [11.8, L * 0.5 - 5.0], [11.8, L * 0.5 + 2.0], [0.0, L * 0.5 + 2.0]
        ], sides);
        m.add(cut(sup_blank, [rear_cut, front_cut]));

        if dl >= 1 {
            // Internal recessed steel baffle ring seated inside front cavity (open r = 5.4 mm center bore)
            m.add(lathe("baffle_front", m_hw, [0.0, L * 0.5 - 12.0, cz], [0.0, 1.0, 0.0], [
                [5.4, 0.0], [11.2, 0.0], [11.2, 3.0], [7.5, 5.5], [5.4, 5.5]
            ], sides));
            // Cooling / reinforcement ribs + collar wrench flats
            let n_rib = if dl >= 2 { 6 } else { 4 };
            for i in 0..n_rib {
                let py = -L * 0.24 + i.to_float() * (L * 0.56 / (n_rib - 1).to_float());
                m.add(n::band(`rib_${i}`, m_body, [0.0, py, cz], [0.0, 1.0, 0.0], r - 2.0, r + 1.8, 0.0, 7.0, sides));
            }
            for sx in [-1.0, 1.0] {
                m.add(hw::bevel_box(`collar_flat_${sx.round().to_int()}`, m_body, [sx * (r * 1.10), -L * 0.43, cz], 4.0, L * 0.10, 14.0, 0.8));
            }
        }
        m.port("muzzle_in", [0.0, -L * 0.5, cz], [0.0, -1.0, 0.0], #{ kind: "muzzle_thread", size: 14.0, gender: "female", radius: 14.0 });
        m.port("muzzle_out", [0.0, L * 0.5, cz], [0.0, 1.0, 0.0], #{ kind: "muzzle_thread", size: 14.0, gender: "male", radius: 14.0 });
        m.site("bottom", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [r * 2.0, L]);
        m.report("rail_mount", #{ style: st, length: L, radius: r });
    } else {
        // foregrip with shared hw::rail_clamp_interface oriented so jaws open UPWARD (+Z) at Z = gz-9.8..gz
        let gz = 108.0;
        let clamp_z = gz - 9.8;
        let clamp_ps = hw::rail_clamp_interface("fg_clamp", m_body, m_hw, [0.0, 0.0, clamp_z], 48.0, 4, true);
        for cp in clamp_ps {
            m.add(cp.turned([0.0, 0.0, clamp_z], [0.0, 1.0, 0.0], 180.0));
        }
        // Ergonomic contoured cylindrical grip body from Z = 0 up into saddle base (Z = gz - 15.0)
        let g_top = clamp_z - 7.5;
        let g_prof = if dl >= 1 {
            [
                [0.0, 0.0], [11.5, 0.0], [14.5, 4.0], [15.0, 18.0],
                [14.2, 34.0], [15.8, 52.0], [14.5, 70.0], [13.8, g_top - 6.0],
                [16.0, g_top], [0.0, g_top]
            ]
        } else {
            [[0.0, 0.0], [13.5, 0.0], [15.2, 46.0], [15.5, g_top], [0.0, g_top]]
        };
        m.add(lathe("grip_body", m_body, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], g_prof, sides));
        if dl >= 1 {
            let n_grooves = if dl >= 2 { 5 } else { 3 };
            for i in 0..n_grooves {
                let rz = 20.0 + i.to_float() * ((g_top - 30.0) / (n_grooves - 1).to_float());
                m.add(n::band(`fg_rib_${i}`, m_body, [0.0, 0.0, rz], [0.0, 0.0, 1.0], 13.0, 16.4, 0.0, 3.2, sides));
            }
        }
        m.port("rail_clamp", [0.0, 5.0, clamp_z], [0.0, 0.0, 1.0], #{ kind: "picatinny_rail", size: 21.2, gender: "female", radius: 10.6 });
        m.site("bottom", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [32.0, 32.0]);
        m.report("rail_mount", #{ style: st, height: gz });
    }
    m
}
