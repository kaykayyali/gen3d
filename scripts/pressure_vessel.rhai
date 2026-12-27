// Pressurized gas cylinder, stamped-steel X-rib fuel jerrycan, or compact fire-extinguisher tank.
// Stands upright on Z = 0 centered at (0, 0), exposing top_valve Port plus base and top Sites.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a pressurized steel gas cylinder, stamped-steel fuel jerrycan, or extinguisher tank with protective collar and valve fittings",
       fits: #{ kind: "vessel", min: [160, 160, 380], max: [540, 540, 1700], styles: ["industrial", "old works"], ports: ["top_valve"] },
       units: "mm",
       fields: #{
           style: "cylinder, jerrycan, or extinguisher_tank (cylinder)",
           radius: "cylinder/tank body radius in mm, 80 to 260 (115)",
           height: "overall vessel height in mm, 380 to 1650 (1350)",
           guard: "true to add protective neck guard collar on cylinders (true)",
           paint: "optional body paint override",
           trim: "optional valve/fitting paint override"
       },
       places: #{ base: "floor contact site at Z = 0", top: "top rim/handle site" },
       example: #{ style: "cylinder", radius: 115, height: 1350, guard: true } }
}

fn make(s) {
    n::fields(s, ["style", "radius", "height", "guard", "paint", "trim"]);
    let st = n::opt(s, "style", "cylinder");
    let r = n::opt(s, "radius", 115.0);
    let h = n::opt(s, "height", 1350.0);
    let has_guard = if s.contains("guard") && s.guard != () { s.guard } else { true };
    if st != "cylinder" && st != "jerrycan" && st != "extinguisher_tank" {
        throw `style must be cylinder, jerrycan, or extinguisher_tank; not ${st}`;
    }
    if r < 80.0 || r > 260.0 { throw `radius must be 80..260 mm, not ${r}`; }
    if h < 380.0 || h > 1650.0 { throw `height must be 380..1650 mm, not ${h}`; }

    let dl = detail_level();
    let sides = if dl >= 2 { 28 } else if dl == 1 { 18 } else { 12 };
    let m = model();

    if st == "cylinder" {
        let m_body = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Vessel_Teal", [0.16, 0.36, 0.42], 0.25, 0.42, "enamel") };
        let m_val = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::brass() };
        let m_hw = n::steel();

        let foot_h = n::lo(55.0, h * 0.06);
        let dome_h = r * 1.15;
        let neck_h = n::lo(52.0, h * 0.06);
        let body_top = h - 180.0;
        let sh_z = body_top - dome_h;
        if sh_z <= foot_h + 120.0 { throw `height ${h} is too short for radius ${r} cylinder`; }

        // Rolled foot ring (sits on Z = 0)
        m.add(n::band("foot_ring", m_body, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], r * 0.78, r * 0.94, 0.0, foot_h + 14.0, sides));
        // Domed tank shell with rounded bottom + hemispherical-like shoulder + neck boss
        let prof = [
            [0.0, foot_h * 0.42],
            [r * 0.56, foot_h * 0.42],
            [r * 0.88, foot_h * 0.82],
            [r, foot_h * 1.4],
            [r, sh_z]
        ];
        let segs = if dl >= 2 { 7 } else if dl == 1 { 5 } else { 3 };
        for i in 1..segs {
            let a = (PI() * 0.5) * i.to_float() / segs.to_float();
            prof.push([r * 0.34 + (r * 0.66) * a.cos(), sh_z + dome_h * a.sin()]);
        }
        prof.push([r * 0.34, body_top]);
        prof.push([r * 0.34, body_top + neck_h]);
        prof.push([0.0, body_top + neck_h]);
        m.add(lathe("shell_body", m_body, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], prof, sides));

        // Rolled weld bead bands at medium/hero detail
        if dl >= 1 {
            m.add(n::band("weld_band_lo", m_body, [0.0, 0.0, foot_h * 1.4 + 40.0], [0.0, 0.0, 1.0], r - 2.0, r + 4.0, 0.0, 12.0, sides));
            m.add(n::band("weld_band_hi", m_body, [0.0, 0.0, sh_z - 16.0], [0.0, 0.0, 1.0], r - 2.0, r + 4.0, 0.0, 12.0, sides));
        }

        // Protective steel collar ring with dual uprights
        if has_guard {
            let cr_in = r * 0.44;
            let cr_out = r * 0.58;
            let cz0 = body_top - 10.0;
            let cz1 = h - 8.0;
            m.add(n::band("neck_collar_base", m_body, [0.0, 0.0, cz0], [0.0, 0.0, 1.0], r * 0.31, cr_out, 0.0, 26.0, sides));
            m.add(n::band("guard_ring", m_body, [0.0, 0.0, cz1 - 56.0], [0.0, 0.0, 1.0], cr_in, cr_out, 0.0, 56.0, sides));
            for g in [-1.0, 1.0] {
                let px = g * (cr_in + cr_out) * 0.5;
                m.add(rod(`guard_post_${g}`, m_body, [px, 0.0, cz0 + 18.0], [px, 0.0, cz1 - 46.0], (cr_out - cr_in) * 0.52, if dl >= 2 { 12 } else { 8 }));
            }
        }

        // Brass valve assembly + side outlet + spoked handwheel
        let vz = body_top + neck_h - 4.0;
        m.add(n::hex("valve_hex", m_val, [0.0, 0.0, vz], [0.0, 0.0, 1.0], r * 0.30, 32.0));
        m.add(rod("valve_stem", m_val, [0.0, 0.0, vz + 26.0], [0.0, 0.0, vz + 106.0], r * 0.11, 10));
        m.add(rod("valve_outlet", m_val, [0.0, 0.0, vz + 52.0], [0.0, -r * 0.42, vz + 52.0], r * 0.095, 10));
        m.add(n::hex("valve_nut", m_val, [0.0, -r * 0.34, vz + 52.0], [0.0, -1.0, 0.0], r * 0.22, 16.0));
        let wz = vz + 102.0;
        let wr = n::lo(r * 0.38, 46.0);
        if dl >= 1 {
            m.add(n::band("wheel_rim", m_hw, [0.0, 0.0, wz - 6.0], [0.0, 0.0, 1.0], wr * 0.72, wr, 0.0, 12.0, if dl >= 2 { 20 } else { 12 }));
            for k in 0..3 {
                let a = 2.0 * PI() * k.to_float() / 3.0;
                m.add(rod(`wheel_spoke_${k}`, m_hw, [0.0, 0.0, wz], [wr * 0.85 * a.cos(), wr * 0.85 * a.sin(), wz], 4.5, 6));
            }
        } else {
            m.add(rod("wheel_cap", m_hw, [0.0, 0.0, wz - 6.0], [0.0, 0.0, wz + 6.0], wr * 0.9, 10));
        }

        m.port("top_valve", [0.0, -r * 0.42, vz + 52.0], [0.0, -1.0, 0.0], #{ kind: "pipe_port", size: 22.0, gender: "male", radius: 14.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [r * 1.9, r * 1.9]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [r, r]);
        m.report("pressure_vessel", #{ style: st, radius: r, height: h });
    } else if st == "jerrycan" {
        let m_body = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Jerry_Olive", [0.22, 0.25, 0.14], 0.15, 0.50, "enamel") };
        let m_hw = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::steel() };
        let cw = 340.0;
        let cd = 165.0;
        let ch = n::lo(n::hi(h, 390.0), 560.0);
        let top_h = ch - 52.0;

        // Main chamfered stamped-steel body resting on Z = 0
        let body = hw::bevel_box("can_body", m_body, [0.0, 0.0, top_h * 0.5], cw, cd, top_h, 12.0);
        m.add(body);
        // Bottom rolled lip seam
        m.add(hw::bevel_box("can_seam_bot", m_body, [0.0, 0.0, 14.0], cw + 10.0, cd + 10.0, 22.0, 4.0));
        // Mirrored front & back recessed X-rib stiffeners
        let rib_w = cw * 0.62;
        let rib_h = top_h * 0.58;
        let diag = (rib_w * rib_w + rib_h * rib_h).sqrt();
        let ang = (rib_h / rib_w).atan() * 180.0 / PI();
        let z_mid = top_h * 0.48;
        for side_y in [-1.0, 1.0] {
            let py = side_y * (cd * 0.5 - 2.0);
            m.add(n::crate(`xrib_a_${side_y}`, m_body, [0.0, py, z_mid], diag, 12.0, 22.0).turned([0.0, 0.0, z_mid], [0.0, 1.0, 0.0], ang));
            m.add(n::crate(`xrib_b_${side_y}`, m_body, [0.0, py, z_mid], diag, 12.0, 22.0).turned([0.0, 0.0, z_mid], [0.0, 1.0, 0.0], -ang));
            if dl >= 1 {
                m.add(hw::bevel_box(`rib_box_${side_y}`, m_body, [0.0, py, z_mid], cw * 0.24, 14.0, top_h * 0.22, 3.0));
            }
        }
        // Triple tubular top carry handle
        for hx in [-46.0, 0.0, 46.0] {
            let pts = [
                [-cw * 0.40, hx, top_h - 10.0],
                [-cw * 0.34, hx, ch - 8.0],
                [cw * 0.14, hx, ch - 8.0],
                [cw * 0.22, hx, top_h - 10.0]
            ];
            m.add(tube(`handle_${hx.round().to_int()}`, m_body, pts, 9.5, if dl >= 2 { 12 } else { 8 }));
        }
        // Angled filler neck + flip cap spout
        let sp_o = [cw * 0.34, 0.0, top_h - 8.0];
        let sp_d = [0.42, 0.0, 0.90];
        m.add(rod("spout_neck", m_body, sp_o, n::at(sp_o, sp_d, 64.0), 26.0, sides));
        m.add(n::drum("spout_cap", m_hw, n::at(sp_o, sp_d, 58.0), sp_d, 31.0, 0.0, 18.0, sides));
        if dl >= 1 {
            m.add(rod("cap_lever", m_hw, n::at(sp_o, sp_d, 68.0), [cw * 0.32, 0.0, top_h + 74.0], 5.5, 6));
        }

        m.port("top_valve", n::at(sp_o, sp_d, 76.0), sp_d, #{ kind: "pipe_port", size: 48.0, gender: "male", radius: 26.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [cw, cd]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, ch], [cw * 0.7, cd]);
        m.report("pressure_vessel", #{ style: st, width: cw, depth: cd, height: ch });
    } else {
        // extinguisher_tank
        let m_body = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { n::oxblood() };
        let m_hw = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::brass() };
        let er = n::lo(r, 110.0);
        let eh = n::lo(n::hi(h, 460.0), 820.0);
        let boot_h = 46.0;
        let sh_z = eh - 155.0 - er * 0.78;
        m.add(n::drum("rubber_boot", n::rubber(), [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], er + 4.0, 0.0, boot_h, sides));
        let prof = [[0.0, boot_h - 6.0], [er, boot_h - 6.0], [er, sh_z]];
        for i in 1..5 {
            let a = (PI() * 0.5) * i.to_float() / 5.0;
            prof.push([er * 0.28 + er * 0.72 * a.cos(), sh_z + er * 0.78 * a.sin()]);
        }
        prof.push([er * 0.28, eh - 120.0]);
        prof.push([0.0, eh - 120.0]);
        m.add(lathe("tank_body", m_body, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], prof, sides));

        let vz = eh - 124.0;
        m.add(n::hex("valve_body", m_hw, [0.0, 0.0, vz], [0.0, 0.0, 1.0], er * 0.44, 52.0));
        m.add(rod("grip_lower", n::iron(), [0.0, -4.0, vz + 26.0], [0.0, -er * 1.15, vz + 8.0], 7.0, 6));
        m.add(rod("grip_upper", n::iron(), [0.0, -4.0, vz + 48.0], [0.0, -er * 1.12, vz + 78.0], 7.0, 6));
        if dl >= 1 {
            m.add(n::gauge("pressure_gauge", [er * 0.22, 0.0, vz + 26.0], [1.0, 0.0, 0.0], 20.0));
        }
        // Discharge hose & flared horn
        let hose_pts = [
            [0.0, er * 0.22, vz + 28.0],
            [0.0, er * 1.18, vz - 28.0],
            [0.0, er * 1.24, eh * 0.36],
            [0.0, er * 1.18, boot_h + 100.0]
        ];
        m.add(tube("hose", n::rubber(), hose_pts, 10.5, if dl >= 2 { 12 } else { 8 }));
        m.add(lathe("horn", n::rubber(), [0.0, er * 1.18, boot_h + 105.0], [0.0, 0.0, -1.0], [
            [0.0, 0.0], [12.0, 0.0], [28.0, 88.0], [22.0, 88.0], [10.0, 10.0], [0.0, 10.0]
        ], if dl >= 2 { 16 } else { 10 }));

        m.port("top_valve", [0.0, er * 0.22, vz + 28.0], [0.0, 1.0, 0.0], #{ kind: "pipe_port", size: 22.0, gender: "male", radius: 12.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [er * 2.1, er * 2.1]);
        m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, eh], [er, er]);
        m.report("pressure_vessel", #{ style: st, radius: er, height: eh });
    }
    m
}
