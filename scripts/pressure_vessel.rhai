// Pressurized gas cylinder, stamped-steel X-rib fuel jerrycan, or compact fire-extinguisher tank.
// Stands upright on Z = 0 centered at (0, 0), exposing top_valve Port plus base Site.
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
       places: #{ base: "floor contact site at Z = 0" },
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
        let m_body = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Vessel_Teal", [0.16, 0.36, 0.42], 0.02, 0.42, "enamel") };
        let m_guard = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Vessel_Guard", [0.16, 0.36, 0.42], 0.02, 0.42, "powder_coat") };
        let m_val = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::brass() };
        let m_val_trim = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { mat("M_Valve_Chrome", [0.76, 0.78, 0.80], 1.0, 0.22, "chrome") };
        let m_hw = n::iron();

        let vr = n::hi(20.0, n::lo(r * 0.26, 34.0));
        let wheel_r_est = n::hi(26.0, n::lo(r * 0.34, 42.0));
        let guard_in_est = wheel_r_est + 15.0;
        let collar_r = n::lo(r * 0.82, n::hi(r * 0.42, guard_in_est + 14.0));
        let boss_r = n::hi(vr * 0.92, r * 0.25);

        let foot_h = n::lo(55.0, h * 0.06);
        let dome_h = r * 1.15;
        let stem_top_off = vr * 3.45;
        // Seat valve assembly at vz so overall top (guard or handwheel) aligns cleanly with requested h
        let body_top = h - stem_top_off - 32.0;
        let vz = body_top + 28.0;
        let sh_z = body_top - dome_h;
        if sh_z <= foot_h + 110.0 { throw `height ${h} is too short for radius ${r} cylinder`; }

        // Slim formed-steel foot ring (Z = 0) with cut drainage slots
        let foot_ro = r * 0.93;
        let foot_ri = n::hi(r * 0.84, foot_ro - 8.5);
        let foot_raw = n::band("foot_ring", m_body, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], foot_ri, foot_ro, 0.0, foot_h + 14.0, sides);
        let slot_w = n::hi(14.0, r * 0.14);
        let slot_h = n::lo(16.0, foot_h * 0.48);
        let slot_cutters = [];
        for k in 0..4 {
            let ang = 45.0 + 90.0 * k.to_float();
            let c = n::crate(`foot_slot_${k}`, m_body, [0.0, (foot_ri + foot_ro) * 0.5, slot_h * 0.45], slot_w, (foot_ro - foot_ri) + 14.0, slot_h + 2.0)
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], ang);
            slot_cutters.push(c);
        }
        m.add(cut(foot_raw, slot_cutters));

        // Domed tank shell with welded neck collar ring and threaded boss
        let prof = [
            [0.0, foot_h * 0.42],
            [r * 0.56, foot_h * 0.42],
            [r * 0.88, foot_h * 0.82],
            [r, foot_h * 1.4],
            [r, sh_z]
        ];
        let segs = if dl >= 2 { 8 } else if dl == 1 { 5 } else { 3 };
        for i in 1..=segs {
            let a = (PI() * 0.5) * i.to_float() / segs.to_float();
            prof.push([collar_r + (r - collar_r) * a.cos(), sh_z + dome_h * a.sin()]);
        }
        prof.push([collar_r, body_top + 14.0]);
        prof.push([boss_r, body_top + 14.0]);
        prof.push([boss_r, vz]);
        prof.push([0.0, vz]);
        m.add(lathe("shell_body", m_body, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], prof, sides));

        // Rounded girth weld beads replacing flat rectangular straps
        if dl >= 1 {
            m.add(n::weld_bead("weld_band_lo", m_body, #{ o: [0.0, 0.0, foot_h * 1.4 + 40.0], axis: [0.0, 0.0, 1.0], r: r }, 6.5, 2.0));
            m.add(n::weld_bead("weld_band_hi", m_body, #{ o: [0.0, 0.0, sh_z - 8.0], axis: [0.0, 0.0, 1.0], r: r }, 6.5, 2.0));
            m.add(n::weld_bead("weld_neck", m_body, #{ o: [0.0, 0.0, body_top + 2.0], axis: [0.0, 0.0, 1.0], r: collar_r * 0.96 }, 5.5, 1.8));
        }

        // Forged brass valve assembly + deep hollow outlet bore across valve_body, valve_outlet, and valve_outhex
        let val = hw::valve_assembly("valve", m_val, m_val_trim, m_hw, [0.0, 0.0, vz], [0.0, 0.0, 1.0], r, false, m_guard);
        let out_o = [0.0, 0.0, vz + vr * 2.1 * 0.58];
        let out_len = n::hi(32.0, vr * 1.45);
        let out_bore = vr * 0.46 * 0.58;
        let bore_sides = if dl >= 2 { 20 } else { 12 };
        let bore_cutter_brass = rod("valve_bore_brass", m_val, n::at(out_o, val.outlet_dir, out_len * 0.40), n::at(out_o, val.outlet_dir, out_len + 2.0), out_bore, bore_sides);
        let bore_cutter_hex = rod("valve_bore_hex", m_val_trim, n::at(out_o, val.outlet_dir, out_len * 0.50), n::at(out_o, val.outlet_dir, out_len + 2.0), out_bore + 1.2, bore_sides);
        for p in val.parts {
            if p.name == "valve_outhex" {
                m.add(cut(p, [bore_cutter_hex]));
            } else if p.name == "valve_body" || p.name == "valve_outlet" {
                m.add(cut(p, [bore_cutter_brass]));
            } else {
                m.add(p);
            }
        }

        // Slim 4.5 mm rolled-lip collar guard widened to guarantee >= 9.0 mm true surface-to-surface wheel clearance
        let wheel_tube_r = if dl >= 1 { 4.5 } else { 0.0 };
        let guard_inner_r = val.wheel_r + 15.0;
        let guard_wall = 4.5;
        let guard_h = stem_top_off + 28.0;
        let top_z = if has_guard {
            let arc_steps = if dl >= 2 { 24 } else if dl == 1 { 14 } else { 10 };
            let arc = [];
            for k in 0..=arc_steps {
                let a = (-45.0 + 270.0 * k.to_float() / arc_steps.to_float()) * PI() / 180.0;
                arc.push([guard_inner_r * a.cos(), guard_inner_r * a.sin()]);
            }
            let collar = curved_shell("valve_guard", m_guard, arc, guard_h, guard_wall, if dl >= 1 { 4.0 } else { 0.0 }, arc_steps);
            m.add(collar.moved([0.0, 0.0, vz - 24.0]));
            for ang_deg in [30.0, 150.0] {
                let a = ang_deg * PI() / 180.0;
                let fx = (guard_inner_r + guard_wall * 0.5) * a.cos();
                let fy = (guard_inner_r + guard_wall * 0.5) * a.sin();
                m.add(hw::bevel_box(`valve_foot_${ang_deg.round().to_int()}`, m_guard, [fx, fy, vz - 20.0], 24.0, 24.0, 16.0, 2.0));
            }
            vz + guard_h - 24.0
        } else {
            val.top_z
        };
        let true_wheel_clear = guard_inner_r - (val.wheel_r + wheel_tube_r);
        if true_wheel_clear < 9.0 {
            throw `guard true radial surface clearance ${true_wheel_clear} mm < 9.0 mm`;
        }

        m.port("top_valve", val.outlet_pos, val.outlet_dir, #{ kind: "pipe_port", size: 22.0, gender: "male", radius: n::hi(10.0, vr * 0.46) });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [r * 1.9, r * 1.9]);
        // Only advertise a solid horizontal top site when unobstructed solid seating exists outside valve & handwheel
        let clear_r = n::hi(boss_r, val.wheel_r + wheel_tube_r + 6.0);
        if !has_guard && collar_r - clear_r >= 30.0 {
            let pad_r = (collar_r + clear_r) * 0.5;
            let pad_w = (collar_r - clear_r) * 0.72;
            if pad_w >= 24.0 {
                m.site("top", [0.0, 0.0, 1.0], [0.0, pad_r, body_top + 14.0], [pad_w, pad_w]);
            }
        }
        m.report("pressure_vessel", #{
            style: st,
            radius: r,
            height: h,
            guard: has_guard,
            guard_top_z: top_z,
            wheel_clearance_mm: true_wheel_clear
        });
    } else if st == "jerrycan" {
        let m_body = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Jerry_Olive", [0.22, 0.25, 0.14], 0.02, 0.48, "painted_sheet_steel") };
        let m_hw = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::steel() };
        let cw = 340.0;
        let cd = 165.0;
        let ch = n::lo(n::hi(h, 390.0), 560.0);
        let top_h = ch - 52.0;

        // Chamfered stamped-steel body with recessed side panel pockets
        let body_raw = hw::bevel_box("can_body", m_body, [0.0, 0.0, top_h * 0.5], cw, cd, top_h, 12.0);
        let pan_w = cw * 0.74;
        let pan_h = top_h * 0.68;
        let z_mid = top_h * 0.48;
        let pocket_rect = fillet_poly([[-pan_w * 0.5, -pan_h * 0.5], [pan_w * 0.5, -pan_h * 0.5], [pan_w * 0.5, pan_h * 0.5], [-pan_w * 0.5, pan_h * 0.5]], 18.0, if dl >= 2 { 4 } else { 2 });
        let pkt_d = 9.0;
        let pkt_l = extrude("pkt_l", m_body, pocket_rect, pkt_d)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([0.0, -cd * 0.5 + 4.5, z_mid]);
        let pkt_r = extrude("pkt_r", m_body, pocket_rect, pkt_d)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([0.0, cd * 0.5 + pkt_d - 4.5, z_mid]);
        m.add(cut(body_raw, [pkt_l, pkt_r]));

        // Bottom rolled lip seam
        m.add(hw::bevel_box("can_seam_bot", m_body, [0.0, 0.0, 14.0], cw + 10.0, cd + 10.0, 22.0, 4.0));

        // Single non-intersecting pressed beveled X-rib polygon seated cleanly in each side pocket
        let ax = cw * 0.30;
        let az = top_h * 0.27;
        let tw = 24.0;
        let ix = 34.0;
        let iz = 30.0;
        let x_raw = [
            [0.0, -iz], [ax - tw, -az], [ax, -az], [ax, -az + tw],
            [ix, 0.0],
            [ax, az - tw], [ax, az], [ax - tw, az],
            [0.0, iz],
            [-ax + tw, az], [-ax, az], [-ax, az - tw],
            [-ix, 0.0],
            [-ax, -az + tw], [-ax, -az], [-ax + tw, -az]
        ];
        let x_poly = if dl >= 1 { fillet_poly(x_raw, 6.0, if dl >= 2 { 3 } else { 2 }) } else { x_raw };
        let rib_t = 9.0;
        let rib_bev = if dl >= 1 { 2.8 } else { 0.8 };
        for side_y in [-1.0, 1.0] {
            let py = side_y * (cd * 0.5 - 4.5);
            let rib = extrude_beveled(`xrib_${side_y.round().to_int()}`, m_body, x_poly, rib_t, rib_bev)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([0.0, if side_y < 0.0 { py + 2.5 } else { py + rib_t - 2.5 }, z_mid]);
            m.add(rib);
        }

        // Triple tubular top carry handle
        let h_sides = if dl >= 2 { 14 } else if dl == 1 { 10 } else { 6 };
        for hx in [-46.0, 0.0, 46.0] {
            let pts = [
                [-cw * 0.40, hx, top_h - 10.0],
                [-cw * 0.34, hx, ch - 8.0],
                [cw * 0.14, hx, ch - 8.0],
                [cw * 0.22, hx, top_h - 10.0]
            ];
            m.add(tube(`handle_${hx.round().to_int()}`, m_body, pts, 9.5, h_sides));
        }

        // Angled filler neck + cam-lock spout cap
        let sp_o = [cw * 0.34, 0.0, top_h - 8.0];
        let sp_d = n::unit([0.42, 0.0, 0.90]);
        m.add(rod("spout_neck", m_body, sp_o, n::at(sp_o, sp_d, 64.0), 26.0, sides));
        m.add(n::drum("spout_cap", m_hw, n::at(sp_o, sp_d, 58.0), sp_d, 31.0, 0.0, 18.0, sides));
        if dl >= 1 {
            m.add(rod("cap_lever", m_hw, n::at(sp_o, sp_d, 68.0), [cw * 0.32, 0.0, top_h + 74.0], 5.5, 6));
        }

        m.port("top_valve", n::at(sp_o, sp_d, 76.0), sp_d, #{ kind: "pipe_port", size: 48.0, gender: "male", radius: 26.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [cw, cd]);
        m.report("pressure_vessel", #{ style: st, width: cw, depth: cd, height: ch });
    } else {
        // extinguisher_tank
        let m_body = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Extinguisher_Red", [0.42, 0.04, 0.035], 0.02, 0.35, "enamel") };
        let m_hw = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::brass() };
        let er = n::lo(r, 110.0);
        let eh = n::lo(n::hi(h, 460.0), 820.0);
        let boot_h = 46.0;
        let sh_z = eh - 155.0 - er * 0.78;
        m.add(n::drum("rubber_boot", n::rubber(), [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], er + 4.0, 0.0, boot_h, sides));
        let prof = [[0.0, boot_h - 6.0], [er, boot_h - 6.0], [er, sh_z]];
        let dsegs = if dl >= 2 { 8 } else if dl == 1 { 5 } else { 3 };
        for i in 1..=dsegs {
            let a = (PI() * 0.5) * i.to_float() / dsegs.to_float();
            prof.push([er * 0.28 + er * 0.72 * a.cos(), sh_z + er * 0.78 * a.sin()]);
        }
        prof.push([er * 0.28, eh - 118.0]);
        prof.push([0.0, eh - 118.0]);
        m.add(lathe("tank_body", m_body, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], prof, sides));

        let vz = eh - 122.0;
        let vr = er * 0.24;
        // Forged brass valve body + bonnet + squeeze levers
        m.add(lathe("valve_body", m_hw, [0.0, 0.0, vz], [0.0, 0.0, 1.0], [
            [0.0, -4.0], [vr * 1.18, -4.0], [vr * 1.18, 12.0], [vr * 0.96, 18.0],
            [vr * 0.96, 40.0], [vr * 0.72, 46.0], [vr * 0.72, 54.0], [0.0, 54.0]
        ], if dl >= 2 { 16 } else { 10 }));
        if dl >= 1 {
            m.add(n::hex("valve_collar", m_hw, [0.0, 0.0, vz], [0.0, 0.0, 1.0], vr * 1.95, 13.0));
        }
        m.add(rod("grip_lower", n::iron(), [0.0, -4.0, vz + 26.0], [0.0, -er * 1.12, vz + 8.0], 7.0, if dl >= 2 { 10 } else { 6 }));
        m.add(rod("grip_upper", n::iron(), [0.0, -4.0, vz + 48.0], [0.0, -er * 1.10, vz + 78.0], 7.0, if dl >= 2 { 10 } else { 6 }));
        // Pressure gauge mounted proud on a brass stem outside the valve body (includes glass lens)
        let g_x = vr * 1.02 + 12.0;
        m.add(rod("gauge_stem", m_hw, [vr * 0.5, 0.0, vz + 26.0], [g_x + 2.0, 0.0, vz + 26.0], 6.5, 8));
        m.add(n::gauge("pressure_gauge", [g_x, 0.0, vz + 26.0], [1.0, 0.0, 0.0], 19.0));

        // Crimp ferrule + discharge hose + tank retaining clip + flared horn
        let out_o = [0.0, vr * 0.85, vz + 26.0];
        let out_end = [0.0, vr * 0.85 + 24.0, vz + 26.0];
        m.add(lathe("hose_ferrule", m_hw, out_o, [0.0, 1.0, 0.0], [
            [0.0, -4.0], [14.0, -4.0], [14.0, 22.0], [11.5, 24.0], [0.0, 24.0]
        ], if dl >= 2 { 14 } else { 8 }));
        let hose_pts = [
            [0.0, out_end[1] - 4.0, vz + 26.0],
            [0.0, er * 1.14, vz - 28.0],
            [0.0, er * 1.18, eh * 0.36],
            [0.0, er * 1.14, boot_h + 108.0]
        ];
        m.add(tube("hose", n::rubber(), hose_pts, 10.5, if dl >= 2 { 12 } else { 8 }));
        m.add(hw::bevel_box("hose_clip", n::iron(), [0.0, er * 1.06, eh * 0.38], 24.0, 28.0, 18.0, 2.0));
        m.add(lathe("horn", n::rubber(), [0.0, er * 1.14, boot_h + 112.0], [0.0, 0.0, -1.0], [
            [0.0, 0.0], [12.0, 0.0], [28.0, 88.0], [22.0, 88.0], [10.0, 10.0], [0.0, 10.0]
        ], if dl >= 2 { 18 } else { 10 }));

        m.port("top_valve", out_end, [0.0, 1.0, 0.0], #{ kind: "pipe_port", size: 22.0, gender: "male", radius: 12.0 });
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [er * 2.1, er * 2.1]);
        m.report("pressure_vessel", #{ style: st, radius: er, height: eh });
    }
    m
}
