// Modular vehicle ladder frame, exposed undercarriage, sculpted multi-section lofted body shell,
// steering wheel-carrier frames, and recessed cab interior (pickup, van, sedan, or trailer).
// Faces +Y centered at X = 0; exposes wheel_hub axle Ports and cargo/armor Sites.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a sculpted pickup, van, sedan, or trailer chassis and body shell with exposed undercarriage, cut bed wheel tubs, steering wheel-carrier frames, cab interior, and flush wheel_hub ports",
       fits: #{ kind: "vehicle", min: [1500, 2400, 700], max: [2600, 6900, 2900], styles: ["industrial", "old works"], ports: ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"] },
       units: "mm",
       fields: #{
           style: "pickup, van, sedan, or trailer (pickup)",
           length: "overall body length along Y in mm, 2400 to 6800 (5000)",
           width: "body width along X in mm, 1500 to 2400 (1920)",
           clearance: "axle center height Z in mm, 220 to 500 (370)",
           wheels: "true to auto-mount vehicle_wheel instances on all axle ports (false)",
           brake_rotor: "true to fit ventilated disc brakes on mounted wheels (true, false on trailer)",
           paint: "optional body shell paint override",
           trim: "optional frame/bumper paint override"
       },
       places: #{ bed: "rear cargo deck site", roof_rack: "cab roof mounting site", front_bumper: "front bumper armor site", base: "ground reference site" },
       example: #{ style: "pickup", length: 5000, width: 1920, clearance: 370, wheels: false } }
}

// Extrude a 2D (Y, Z) side profile spanning X from x0 to x0 + thick.
fn extrude_yz(nm, m, pts_yz, x0, thick, bev) {
    extrude_beveled(nm, m, pts_yz, thick, bev)
        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
        .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
        .moved([x0, 0.0, 0.0])
}

// Curved wheel-arch fender flare built with beveled concave U-extrusion wrapping arch opening cleanly on side `sx` (-1 or +1).
fn fender_flare(nm, m, cy, arch_r, arch_top_hw, sill_z, arch_z, x_in_abs, thick, lip_w, bev, dl, sx) {
    let pts = [
        [cy - arch_r, sill_z],
        [cy - arch_top_hw, arch_z],
        [cy + arch_top_hw, arch_z],
        [cy + arch_r, sill_z],
        [cy + arch_r + lip_w, sill_z],
        [cy + arch_top_hw + lip_w * 0.80, arch_z + lip_w],
        [cy - arch_top_hw - lip_w * 0.80, arch_z + lip_w],
        [cy - arch_r - lip_w, sill_z]
    ];
    let part = extrude_yz(nm, m, pts, x_in_abs, thick, if dl >= 1 { bev } else { 0.0 });
    if sx < 0.0 { part.mirrored([1.0, 0.0, 0.0]) } else { part }
}

// Open D-ring tow shackle (clevis bracket + closed loop_tube ring with real clear eye).
fn tow_shackle(nm, m_body, m_pin, o, dir_y, dl) {
    let ps = [];
    let sy = if dir_y >= 0.0 { 1.0 } else { -1.0 };
    ps.push(hw::bevel_box(`${nm}_clevis`, m_body, [o[0], o[1] + sy * 12.0, o[2]], 36.0, 34.0, 38.0, 3.0));
    let pts = [
        [o[0] - 18.0, o[1] + sy * 20.0, o[2]],
        [o[0] - 20.0, o[1] + sy * 48.0, o[2]],
        [o[0], o[1] + sy * 62.0, o[2]],
        [o[0] + 20.0, o[1] + sy * 48.0, o[2]],
        [o[0] + 18.0, o[1] + sy * 20.0, o[2]]
    ];
    ps.push(tube(`${nm}_ring`, m_pin, pts, 8.5, if dl >= 2 { 10 } else { 6 }));
    ps.push(rod(`${nm}_pin`, m_pin, [o[0] - 24.0, o[1] + sy * 20.0, o[2]], [o[0] + 24.0, o[1] + sy * 20.0, o[2]], 9.0, 8));
    ps
}

// Build a sculpted right-side (+X) flank via multi-station longitudinal loft_frames_ex along +Y.
// Local frame along +Y has x = +X, y = -Z.
fn sculpted_flank_r(nm, m, y0, y1, x_in, x_out, z_bot0, z_bot1, z_top0, z_top1, nose_taper, dl) {
    let stations = [0.0, 0.25, 0.55, 0.85, 1.0];
    let rings = [];
    for t in stations {
        let y = y0 + (y1 - y0) * t;
        let zb = z_bot0 + (z_bot1 - z_bot0) * t;
        let zt = z_top0 + (z_top1 - z_top0) * t;
        let zh = zt - zb;
        let taper = if t > 0.82 { nose_taper * ((t - 0.82) / 0.18) } else { 0.0 };
        let xo_top = x_out - 4.0 - taper;
        let xo_mid = x_out + 6.0 - taper * 0.7;
        let xo_bot = x_out - 22.0 - taper * 0.5;
        let z_mid = zb + zh * 0.36;
        let z_sh = zb + zh * 0.82;
        // CCW in (local_x = +X, local_y = -Z) where -zt < -zb
        let sec = [
            [x_in, -zb],
            [x_in, -zt],
            [xo_top, -zt],
            [xo_mid, -z_sh],
            [xo_mid + 2.0, -z_mid],
            [xo_bot, -zb]
        ];
        rings.push([[0.0, y, 0.0], [0.0, 1.0, 0.0], sec]);
    }
    let bev = if dl >= 1 { 6.0 } else { 3.0 };
    loft_frames_ex(nm, m, rings, true, bev)
}

fn make(s) {
    n::fields(s, ["style", "length", "width", "clearance", "wheels", "brake_rotor", "paint", "trim"]);
    let st = n::opt(s, "style", "pickup");
    let L = n::opt(s, "length", if st == "trailer" { 3400.0 } else if st == "sedan" { 4500.0 } else { 5000.0 });
    let W = n::opt(s, "width", 1920.0);
    let axle_z = n::opt(s, "clearance", 370.0);
    let with_wheels = if s.contains("wheels") && s.wheels != () { s.wheels } else { false };
    let use_rotor = if s.contains("brake_rotor") && s.brake_rotor != () { s.brake_rotor } else { st != "trailer" };
    if st != "pickup" && st != "van" && st != "sedan" && st != "trailer" {
        throw `style must be pickup, van, sedan, or trailer; not ${st}`;
    }
    if L < 2400.0 || L > 6800.0 { throw `length must be 2400..6800 mm, not ${L}`; }
    if W < 1500.0 || W > 2400.0 { throw `width must be 1500..2400 mm, not ${W}`; }
    if axle_z < 220.0 || axle_z > 500.0 { throw `clearance must be 220..500 mm, not ${axle_z}`; }

    let dl = detail_level();
    // Sub-material UV splits across distinct recipes (automotive_paint, painted_sheet_steel, tire_rubber, automotive_glass, optical_polycarbonate, chrome)
    let m_cab = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Veh_Cab", [0.34, 0.42, 0.50], 0.16, 0.22, "automotive_paint") };
    let m_hood = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Veh_Hood", [0.34, 0.42, 0.50], 0.16, 0.22, "automotive_paint") };
    let m_doors_l = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Veh_Doors_L", [0.34, 0.42, 0.50], 0.16, 0.22, "automotive_paint") };
    let m_doors_r = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Veh_Doors_R", [0.34, 0.42, 0.50], 0.16, 0.22, "automotive_paint") };
    let m_bed_ext_l = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Veh_Bed_Ext_L", [0.34, 0.42, 0.50], 0.16, 0.22, "automotive_paint") };
    let m_bed_ext_r = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Veh_Bed_Ext_R", [0.34, 0.42, 0.50], 0.16, 0.22, "automotive_paint") };
    let m_bed = mat("M_Veh_Bed", [0.13, 0.135, 0.145], 0.08, 0.46, "painted_sheet_steel");
    let m_floorpan = mat("M_Veh_Floorpan", [0.14, 0.145, 0.155], 0.10, 0.48, "painted_sheet_steel");
    let m_frame = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { mat("M_Veh_Frame", [0.11, 0.115, 0.125], 0.35, 0.56, "painted_sheet_steel") };
    let m_bumper = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { mat("M_Veh_Bumper", [0.12, 0.125, 0.135], 0.38, 0.50, "painted_sheet_steel") };
    let m_coil = mat("M_Veh_Coil", [0.46, 0.10, 0.08], 0.12, 0.38, "painted_sheet_steel");
    let m_trim = mat("M_Veh_Trim", [0.06, 0.062, 0.065], 0.0, 0.80, "tire_rubber");
    let m_int = mat("M_Veh_Interior", [0.24, 0.23, 0.22], 0.0, 0.68, "plastic");
    let m_glass = mat("M_Veh_Glass", [0.78, 0.88, 0.92], 0.0, 0.05, "automotive_glass");
    let m_mirror = mat("M_Mirror_Glass", [0.84, 0.87, 0.90], 1.0, 0.04, "chrome");
    let m_lens_clr = mat("M_Veh_Lens", [0.88, 0.91, 0.95], 0.0, 0.08, "optical_polycarbonate");
    let m_lens_red = mat("M_Veh_TailLens", [0.76, 0.06, 0.05], 0.0, 0.12, "optical_polycarbonate");
    let m_lens_amb = mat("M_Veh_AmberLens", [0.88, 0.45, 0.04], 0.0, 0.12, "optical_polycarbonate");
    let m_retro = mat("M_Veh_Retro", [0.92, 0.10, 0.05], 0.0, 0.15, "retroreflector");
    let m = model();

    // Query real vehicle_wheel hub contract so port size, radius, and mating flange plane match identically!
    let wheel_d = axle_z * 2.0;
    let wheel_r = axle_z;
    let w_st = if st == "trailer" { "trailer" } else if st == "pickup" { "offroad" } else { "street" };
    let w_width = if st == "trailer" { 220.0 } else { 245.0 };
    let tire_hw = w_width * 0.5;
    let wh = gen("vehicle_wheel", #{ diameter: wheel_d, width: w_width, style: w_st, brake_rotor: use_rotor });
    let hp = wh.port_info("hub");
    let wheel_hub_off = -hp.pos[0];
    let hub_port_size = hp.size;
    let hub_port_r = hp.radius;

    let wheel_center_x = W * 0.5 - 16.0 - tire_hw;
    let p_off = wheel_center_x - wheel_hub_off;
    let kr = n::lo(42.0, hub_port_r * 0.54);
    let steer_x_abs = p_off - kr * 0.65 - 4.0;
    let dx_inner = (wheel_center_x - tire_hw) - steer_x_abs;
    let steer_rad = 28.0 * PI() / 180.0;
    let inner_swing_x = steer_x_abs + dx_inner * steer_rad.cos() - wheel_r * steer_rad.sin();

    let rail_hw = if st == "trailer" {
        n::lo(W * 0.23, wheel_center_x - tire_hw - 70.0)
    } else {
        n::lo(W * 0.21, inner_swing_x - 76.0)
    };
    if rail_hw < 165.0 {
        throw `width ${W} mm is too narrow for ${wheel_d} mm wheel steering clearance (rail_hw=${rail_hw})`;
    }
    let well_hw_f = n::hi(rail_hw + 48.0, inner_swing_x - 22.0);
    let well_hw_r = n::hi(rail_hw + 52.0, wheel_center_x - tire_hw - 26.0);

    let frame_z = axle_z + 150.0;
    let fy = L * 0.30;
    let ry = -L * 0.30;

    // ---- 1. Exposed ladder frame rails + crossmembers + axles/diffs + suspension corners + driveshaft
    let frame_y0 = if st == "trailer" { -L * 0.44 } else { -L * 0.46 };
    let frame_y1 = if st == "trailer" { L * 0.36 } else { L * 0.46 };
    for sx in [-rail_hw, rail_hw] {
        m.add(hw::bevel_box(`frame_rail_${sx.round().to_int()}`, m_frame, [sx, (frame_y0 + frame_y1) * 0.5, frame_z], 76.0, frame_y1 - frame_y0, 112.0, 5.0));
    }
    for cy in [frame_y0 + 180.0, 0.0, frame_y1 - 180.0] {
        m.add(hw::bevel_box(`xmem_${cy.round().to_int()}`, m_frame, [0.0, cy, frame_z], rail_hw * 2.0, 78.0, 84.0, 4.0));
    }

    // Rear solid axle (or trailer axle) + flush mounting flanges + leaf-spring suspension + brake carrier gusset
    let rear_ay = if st == "trailer" { 0.0 } else { ry };
    let axle_tr = n::hi(26.0, hub_port_r / 2.8);
    let dr_r = n::hi(18.0, axle_tr) * 2.9;
    m.add(hw::axle_unit("axle_r", m_frame, [0.0, rear_ay, axle_z], p_off - 4.0, axle_tr, st != "trailer"));
    for sx in [-1.0, 1.0] {
        let sx_i = sx.round().to_int();
        m.add(n::drum(`hub_flange_r_${sx_i}`, n::bright(), [sx * (p_off - 12.0), rear_ay, axle_z], [sx, 0.0, 0.0], hub_port_r, 0.0, 12.0, if dl >= 2 { 20 } else { 12 }));
        if use_rotor && with_wheels {
            // Structural brake backing gusset connecting rear axle tube/flange solidly up to wheel caliper_mount
            m.add(hw::bevel_box(`rear_brk_gusset_${sx_i}`, m_frame, [sx * (p_off - 10.0), rear_ay, axle_z + hub_port_r * 0.72], 14.0, 40.0, hub_port_r * 0.85, 2.0));
        }
        if dl >= 1 {
            m.add(hw::suspension_corner(
                `susp_r_${sx_i}`,
                m_frame,
                m_coil,
                [sx * rail_hw, rear_ay, frame_z - 22.0],
                [sx * rail_hw, rear_ay, axle_z + axle_tr * 0.85],
                38.0,
                16.0,
                true
            ));
        }
    }

    // Front steerable axle, C-yoke kingpin trunnions, transfer case + connected driveshafts, coilovers, and steering carriers
    let carrier_fl_parts = [];
    let carrier_fr_parts = [];
    if st != "trailer" {
        // Front axle center housing + differential + steering C-yokes bridging to kingpin trunnions (0 mm gap, 0 mm3 swept overlap)
        let front_beam_hw = steer_x_abs - 44.0;
        m.add(rod("axle_f_beam", m_frame, [-front_beam_hw, fy, axle_z], [front_beam_hw, fy, axle_z], 28.0, if dl >= 2 { 14 } else { 8 }));
        m.add(n::drum("diff_f", m_frame, [0.0, fy - 24.0, axle_z], [0.0, 1.0, 0.0], 96.0, -56.0, 118.0, if dl >= 2 { 14 } else { 10 }));
        // Transfer case anchored into center crossmember xmem_0 + front/rear U-jointed driveshafts seated cleanly inside both diffs
        m.add(hw::bevel_box("transfer_case", m_frame, [0.0, 0.0, (frame_z + axle_z + 24.0) * 0.5], 190.0, 290.0, (frame_z - axle_z) + 52.0, 16.0));
        m.add(rod("driveshaft_f", m_frame, [0.0, fy - 52.0, axle_z + 16.0], [0.0, 110.0, axle_z + 32.0], 24.0, if dl >= 2 { 12 } else { 8 }));
        m.add(rod("driveshaft", m_frame, [0.0, -110.0, axle_z + 32.0], [0.0, rear_ay + dr_r * 0.58, axle_z + 6.0], 26.0, if dl >= 2 { 12 } else { 8 }));
        if dl >= 1 {
            let ex_x = -rail_hw * 0.42;
            let ex_z = frame_z - 28.0;
            m.add(tube("exhaust_pipe", n::bright(), [
                [ex_x, fy - 160.0, ex_z],
                [ex_x, 0.0, ex_z],
                [ex_x, ry - 120.0, ex_z],
                [ex_x - 75.0, frame_y0 + 30.0, ex_z - 16.0]
            ], 22.0, 8));
            m.add(n::drum("muffler", n::bright(), [ex_x, -120.0, ex_z], [0.0, 1.0, 0.0], 54.0, -190.0, 190.0, 12));
        }

        for sx in [-1.0, 1.0] {
            let sx_i = sx.round().to_int();
            let ko = [sx * steer_x_abs, fy, axle_z];
            let kingpin_h = n::lo(136.0, n::hi(90.0, wheel_r * 0.37));
            let bj_tip = kingpin_h * 0.5 + 10.0;
            let wc = hw::wheel_carrier(`carrier_f_${sx_i}`, m_frame, ko, sx, kr, kingpin_h);
            for p in wc.parts {
                m.add(p);
                if sx < 0.0 { carrier_fl_parts.push(p.name); } else { carrier_fr_parts.push(p.name); }
            }
            // Precision hub bearing flange bridging carrier spindle dead-flush to wheel hub plane (sx * p_off)
            let sp_x0 = sx * (steer_x_abs + kr * 0.36);
            let sp_len = p_off - (steer_x_abs + kr * 0.36);
            let fl = n::drum(`carrier_flange_${sx_i}`, n::bright(), [sp_x0, fy, axle_z], [sx, 0.0, 0.0], hub_port_r, 0.0, sp_len, if dl >= 2 { 20 } else { 12 });
            m.add(fl);
            if sx < 0.0 { carrier_fl_parts.push(fl.name); } else { carrier_fr_parts.push(fl.name); }
            if use_rotor && with_wheels {
                let gus_z0 = axle_z + n::lo(24.0, bj_tip * 0.40);
                let gus_z1 = axle_z + n::lo(bj_tip - 3.0, hub_port_r * 0.88);
                if gus_z1 > gus_z0 + 4.0 {
                    let c_ear = hw::bevel_box(`carrier_brk_gusset_${sx_i}`, m_frame, [sx * (p_off - 8.0), fy, (gus_z0 + gus_z1) * 0.5], 12.0, 36.0, gus_z1 - gus_z0, 2.0);
                    m.add(c_ear);
                    if sx < 0.0 { carrier_fl_parts.push(c_ear.name); } else { carrier_fr_parts.push(c_ear.name); }
                }
            }

            // Static C-yoke arms bridging axle_f_beam cleanly to co-axial upper/lower kingpin trunnions at z = axle_z ± bj_tip
            // Yoke neck sits at ±(bj_tip + 16.0) (radius 14 -> 2 mm clear of bj_±1 AND strictly inside wheel_barrel ID across +-28 deg!)
            let trun_r = n::lo(13.0, kr * 0.34);
            let yoke_x_in = sx * (steer_x_abs - 50.0);
            for sz in [-1.0, 1.0] {
                let sz_i = sz.round().to_int();
                let z_bj_tip = axle_z + sz * bj_tip;
                let z_trun_out = axle_z + sz * (bj_tip + 30.0);
                let z_yoke = axle_z + sz * (bj_tip + 16.0);
                m.add(rod(`yoke_arm_${sx_i}_${sz_i}`, m_frame, [sx * (front_beam_hw - 8.0), fy, axle_z], [yoke_x_in, fy, z_yoke], 15.0, 8));
                m.add(rod(`yoke_neck_${sx_i}_${sz_i}`, m_frame, [yoke_x_in, fy, z_yoke], [sx * steer_x_abs, fy, z_yoke], 14.0, 8));
                m.add(rod(`yoke_pin_${sx_i}_${sz_i}`, m_frame, [sx * steer_x_abs, fy, z_bj_tip], [sx * steer_x_abs, fy, z_trun_out], trun_r, 12));
                if dl >= 1 {
                    // Upper/lower control links from frame rail directly into stationary C-yoke outer elbow
                    m.add(rod(`ctrl_arm_${sx_i}_${sz_i}`, m_frame,
                        [sx * rail_hw, fy - 70.0 * sz, frame_z - 42.0 + sz * 22.0],
                        [yoke_x_in, fy, z_yoke], 13.0, 8));
                }
            }
            if dl >= 1 {
                // Front coilover suspension corner strictly inboard of steered tire swing
                m.add(hw::suspension_corner(
                    `susp_f_${sx_i}`,
                    m_frame,
                    m_coil,
                    [sx * (rail_hw + 16.0), fy, frame_z + 28.0],
                    [sx * (rail_hw + 22.0), fy, axle_z + 22.0],
                    28.0,
                    14.0,
                    false
                ));
            }
        }
        // Static tie-rod cross-link connecting left & right front axle steering tabs cleanly inboard of steered wheel barrel swing
        if dl >= 1 {
            let tr_x = front_beam_hw - 26.0;
            let tr_y = fy - 44.0;
            let tr_z = axle_z - 42.0;
            m.add(rod("tie_rod_f", m_frame, [-tr_x, tr_y, tr_z], [tr_x, tr_y, tr_z], 12.0, 8));
            for sx in [-1.0, 1.0] {
                m.add(rod(`tie_tab_${sx.round().to_int()}`, m_frame, [sx * tr_x, fy, axle_z], [sx * tr_x, tr_y, tr_z], 13.0, 8));
            }
        }
    }

    if st == "trailer" {
        // Flatbed timber plank deck seated flush on frame/cross-sills (cut around wheel wells) + headache rack + A-frame tow tongue + bracketed fenders + rear light bar + optics + reflectors
        let deck_z = frame_z + 86.0; // bottom at frame_z + 54.0, overlapping frame_rail top (frame_z + 56.0) by 2 mm
        let deck_l = L * 0.80;
        let mid_y = -L * 0.04;
        let max_arch_ov = L * 0.20;
        let tr_arch_r = n::lo(n::hi(wheel_r + 42.0, wheel_d * 0.58), max_arch_ov);
        let tr_arch_hw = tr_arch_r * 0.72;
        let tr_sill_z = n::hi(120.0, axle_z - wheel_d * 0.06);
        let tr_arch_z = axle_z + wheel_r + 55.0;
        let deck_well_x = wheel_center_x - tire_hw - 26.0;
        let raw_deck = hw::bevel_box("trailer_deck", n::paint_of("M_Trailer_Deck", [0.40, 0.25, 0.13], 0.0, 0.50, "sealed_hardwood"), [0.0, mid_y, deck_z], W, deck_l, 64.0, 5.0);
        let tr_cut_l = block("tr_cut_l", m_frame, [-W * 0.5 - 40.0, -tr_arch_r - 12.0, deck_z - 50.0], [-deck_well_x, tr_arch_r + 12.0, deck_z + 50.0]);
        let tr_cut_r = block("tr_cut_r", m_frame, [deck_well_x, -tr_arch_r - 12.0, deck_z - 50.0], [W * 0.5 + 40.0, tr_arch_r + 12.0, deck_z + 50.0]);
        m.add(cut(raw_deck, [tr_cut_l, tr_cut_r]));
        for sy in [mid_y - deck_l * 0.46, -tr_arch_r - 40.0, tr_arch_r + 40.0, mid_y + deck_l * 0.44] {
            m.add(hw::bevel_box(`deck_sill_${sy.round().to_int()}`, m_frame, [0.0, sy, frame_z + 40.0], W * 0.96, 48.0, 38.0, 3.0));
        }
        m.add(hw::bevel_box("trailer_rear_bar", m_frame, [0.0, -L * 0.44 + 20.0, deck_z - 14.0], W * 0.96, 48.0, 56.0, 4.0));
        m.add(hw::bevel_box("trailer_lip_f", m_frame, [0.0, mid_y + deck_l * 0.5, deck_z + 115.0], W - 4.0, 42.0, 270.0, 4.0));
        for sx in [-1.0, 1.0] {
            let sx_i = sx.round().to_int();
            m.add(rod(`tongue_${sx_i}`, m_frame, [sx * rail_hw, frame_y1 - 240.0, frame_z], [0.0, L * 0.52, frame_z], 38.0, 8));
            let fx_in = wheel_center_x - tire_hw - 14.0;
            m.add(fender_flare(`fender_${sx_i}`, m_frame, 0.0, tr_arch_r, tr_arch_hw, tr_sill_z, tr_arch_z, fx_in, tire_hw * 2.0 + 28.0, 42.0, 6.0, dl, sx));
            for sy in [-1.0, 1.0] {
                let by = sy * (tr_arch_r + 22.0);
                let bx0 = rail_hw;
                let bx1 = fx_in + 44.0;
                m.add(hw::bevel_box(`fender_mnt_${sx_i}_${sy.round().to_int()}`, m_frame, [sx * (bx0 + bx1) * 0.5, by, (tr_sill_z + deck_z) * 0.5 + 8.0], bx1 - bx0 + 12.0, 44.0, deck_z - tr_sill_z + 16.0, 3.0));
            }
            // Unlit optical_polycarbonate taillights + retroreflectors seated flush into rear bar & deck side
            m.add(hw::vehicle_optics(`tl_${sx_i}`, m_trim, m_trim, m_lens_red, [sx * (W * 0.36), -L * 0.44 + 2.0, deck_z - 12.0], [0.0, -1.0, 0.0], 110.0, 66.0, [0.76, 0.06, 0.05], 0.0));
            m.add(hw::reflector_marker(`ref_r_${sx_i}`, m_frame, m_retro, n::bright(), [sx * (W * 0.44), -L * 0.44 + 2.0, deck_z - 12.0], [0.0, -1.0, 0.0], 86.0, 38.0, 10.0));
            if dl >= 1 {
                m.add(hw::reflector_marker(`ref_s_${sx_i}`, m_frame, m_retro, n::bright(), [sx * (W * 0.50 - 2.0), -L * 0.36, deck_z - 4.0], [sx, 0.0, 0.0], 86.0, 32.0, 10.0));
            }
        }
        m.add(n::drum("coupler_ball", n::bright(), [0.0, L * 0.52, frame_z + 28.0], [0.0, 0.0, 1.0], 34.0, -28.0, 34.0, 10));
        if dl >= 1 {
            m.add(tow_shackle("tow_eye", m_frame, n::bright(), [0.0, L * 0.52, frame_z - 28.0], 1.0, dl));
        }

        m.port("wheel_l", [-p_off, 0.0, axle_z], [-1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: hub_port_size, gender: "female", radius: hub_port_r });
        m.port("wheel_r", [p_off, 0.0, axle_z], [1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: hub_port_size, gender: "female", radius: hub_port_r });
        m.site("bed", [0.0, 0.0, 1.0], [0.0, mid_y, deck_z + 32.0], [(deck_well_x - 16.0) * 2.0, deck_l * 0.94]);
        m.site("roof_rack", [0.0, 0.0, 1.0], [0.0, mid_y, deck_z + 32.0], [(deck_well_x - 16.0) * 2.0, deck_l * 0.8]);
        m.site("front_bumper", [0.0, 1.0, 0.0], [0.0, L * 0.52, frame_z], [200.0, 120.0]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [W, L]);
        if with_wheels {
            let wh_l = wh.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 180.0);
            m.snap("w_l", wh_l, "hub", "wheel_l");
            m.snap("w_r", wh, "hub", "wheel_r");
        }
        m.report("vehicle_chassis", #{ style: st, length: L, width: W, axle_z: axle_z, track_half_w: p_off, brake_rotor: use_rotor, wheelbase_f: 0.0, wheelbase_r: 0.0 });
        return m;
    }

    // ---- 2. Multi-section lofted body flanks with cut wheel arches, panel reveals & wheel-well liners
    let y_rear = -L * 0.48;
    let y_front = L * 0.48;
    let arch_r_f = n::lo(L * 0.172, n::hi(wheel_d * 0.59, wheel_r * 0.883 + (tire_hw + wheel_hub_off + kr * 0.65 + 4.0) * 0.470 + 28.0));
    let arch_r_r = n::lo(L * 0.160, wheel_d * 0.56);
    let arch_hw_f = arch_r_f * 0.72;
    let arch_hw_r = arch_r_r * 0.70;
    let sill_z = n::hi(120.0, axle_z - wheel_d * 0.14);
    let arch_z = axle_z + wheel_r + 55.0; // 35 mm suspension jounce + 20 mm radial margin
    let belt_z = arch_z + (if st == "sedan" { 155.0 } else { 225.0 });
    let nose_z = belt_z - (if st == "van" { 130.0 } else { 95.0 });
    let rear_bot_z = sill_z + 36.0;
    let rear_top_z = if st == "sedan" { belt_z - 48.0 } else { belt_z };
    let cowl_y = if st == "van" { L * 0.34 } else { L * 0.15 };
    let cab_y0 = if st == "van" { y_rear } else if st == "sedan" { -L * 0.25 } else { -L * 0.06 };
    let roof_z = belt_z + (if st == "van" { 980.0 } else if st == "sedan" { 540.0 } else { 640.0 });
    let body_hw = W * 0.5;
    let flank_t = n::lo(104.0, W * 0.062);
    let inner_w = (body_hw - flank_t) * 2.0 + 30.0;

    // Split front/cab flanks vs rear bed/quarter flanks cleanly away from wheel arches (2-4 mm panel reveal)
    let split_y = if st == "pickup" {
        cab_y0
    } else if st == "sedan" {
        ry + arch_r_r + 36.0
    } else {
        n::lo(cowl_y - 780.0, fy - arch_r_f - 30.0)
    };
    let reveal_gap = 4.0;
    // Offset flank arch cuts 2.5 mm wider/higher than fender_flare inner lip so cut metal and flare never share coplanar faces
    let arch_cut_f = [
        [fy - arch_r_f - 2.5, sill_z - 40.0],
        [fy - arch_hw_f - 2.5, arch_z + 2.5],
        [fy + arch_hw_f + 2.5, arch_z + 2.5],
        [fy + arch_r_f + 2.5, sill_z - 40.0]
    ];
    let arch_cut_r = [
        [ry - arch_r_r - 2.5, sill_z - 40.0],
        [ry - arch_hw_r - 2.5, arch_z + 2.5],
        [ry + arch_hw_r + 2.5, arch_z + 2.5],
        [ry + arch_r_r + 2.5, sill_z - 40.0]
    ];
    let fc_r = extrude_yz("arch_cut_f", m_doors_r, arch_cut_f, body_hw - flank_t - 40.0, flank_t + 80.0, 0.0);
    let rc_r = extrude_yz("arch_cut_r", m_bed_ext_r, arch_cut_r, body_hw - flank_t - 40.0, flank_t + 80.0, 0.0);

    // Front/door sculpted flank (split_y + reveal/2 .. y_front)
    let t_split = (split_y - y_rear) / (y_front - y_rear);
    let z_split_top = rear_top_z + (belt_z - rear_top_z) * n::lo(1.0, t_split / ((cowl_y - y_rear) / (y_front - y_rear)));
    let raw_f_r = sculpted_flank_r("flank_f_r", m_doors_r, split_y + reveal_gap * 0.5, y_front, body_hw - flank_t, body_hw, sill_z, sill_z + 24.0, z_split_top, nose_z, 18.0, dl);
    let cut_f_r = cut(raw_f_r, [fc_r]);
    let raw_f_l = sculpted_flank_r("flank_f_l", m_doors_l, split_y + reveal_gap * 0.5, y_front, body_hw - flank_t, body_hw, sill_z, sill_z + 24.0, z_split_top, nose_z, 18.0, dl).mirrored([1.0, 0.0, 0.0]);
    let cut_f_l = cut(raw_f_l, [fc_r.mirrored([1.0, 0.0, 0.0])]).named("flank_f_l");
    m.add(cut_f_l);
    m.add(cut_f_r);

    // Rear bed/quarter sculpted flank (y_rear .. split_y - reveal/2)
    let raw_r_r = sculpted_flank_r("flank_r_r", m_bed_ext_r, y_rear, split_y - reveal_gap * 0.5, body_hw - flank_t, body_hw, rear_bot_z, sill_z, rear_top_z, z_split_top, 0.0, dl);
    let cut_r_r = cut(raw_r_r, [rc_r]);
    let raw_r_l = sculpted_flank_r("flank_r_l", m_bed_ext_l, y_rear, split_y - reveal_gap * 0.5, body_hw - flank_t, body_hw, rear_bot_z, sill_z, rear_top_z, z_split_top, 0.0, dl).mirrored([1.0, 0.0, 0.0]);
    let cut_r_l = cut(raw_r_l, [rc_r.mirrored([1.0, 0.0, 0.0])]).named("flank_r_l");
    m.add(cut_r_l);
    m.add(cut_r_r);

    // Stamped sheet-metal cab floorpan seated strictly ABOVE ladder frame (Z >= frame_z + 40)
    // Exposes ladder frame rails, crossmembers, axles, diffs, and suspension below!
    let floor_z = frame_z + 52.0; // spans [frame_z + 40 .. frame_z + 64]
    let cab_floor_hw = n::lo(well_hw_f, well_hw_r) - 12.0;
    let cab_fl_y0 = if st == "pickup" { cab_y0 + 10.0 } else { y_rear + 48.0 };
    let cab_fl_y1 = cowl_y + 40.0;
    m.add(hw::bevel_box("cab_floorpan", m_floorpan, [0.0, (cab_fl_y0 + cab_fl_y1) * 0.5, floor_z], cab_floor_hw * 2.0, cab_fl_y1 - cab_fl_y0, 24.0, 3.0));

    // Wheel-well liner walls with real arched axle/suspension pass-through cutouts + ceilings + fender flares
    for sx in [-1.0, 1.0] {
        let sx_i = sx.round().to_int();
        // Front wheel well (arched pass-through cutout around front axle beam, C-yoke, and control arms)
        let ww_f = body_hw - well_hw_f - 12.0;
        let raw_wf = hw::bevel_box(`well_wall_f_${sx_i}`, m_trim, [sx * well_hw_f, fy, (sill_z + arch_z) * 0.5 + 10.0], 26.0, arch_r_f * 2.05, arch_z - sill_z + 40.0, 3.0);
        let wf_tunnel_z = n::lo(arch_z - 12.0, axle_z + 115.0);
        let wf_cut = block(`wf_tun_${sx_i}`, m_trim, [sx * well_hw_f - 30.0, fy - 160.0, sill_z - 50.0], [sx * well_hw_f + 30.0, fy + 160.0, wf_tunnel_z]);
        m.add(cut(raw_wf, [wf_cut]));
        m.add(hw::bevel_box(`well_top_f_${sx_i}`, m_trim, [sx * (well_hw_f + ww_f * 0.5), fy, arch_z + 18.0], ww_f + 16.0, arch_r_f * 1.98, 28.0, 3.0));

        // Rear wheel well (arched pass-through cutout over rear axle tube + bump-stop clearance: 0 axle-to-liner penetration!)
        let ww_r = body_hw - well_hw_r - 12.0;
        let raw_wr = hw::bevel_box(`well_wall_r_${sx_i}`, m_trim, [sx * well_hw_r, ry, (sill_z + arch_z) * 0.5 + 10.0], 26.0, arch_r_r * 2.05, arch_z - sill_z + 40.0, 3.0);
        let wr_tunnel_z = n::lo(arch_z - 12.0, axle_z + axle_tr + 110.0);
        let wr_cut = block(`wr_tun_${sx_i}`, m_trim, [sx * well_hw_r - 30.0, ry - (axle_tr + 95.0), sill_z - 50.0], [sx * well_hw_r + 30.0, ry + (axle_tr + 95.0), wr_tunnel_z]);
        m.add(cut(raw_wr, [wr_cut]));
        m.add(hw::bevel_box(`well_top_r_${sx_i}`, m_trim, [sx * (well_hw_r + ww_r * 0.5), ry, arch_z + 18.0], ww_r + 16.0, arch_r_r * 1.98, 28.0, 3.0));
        if dl >= 1 {
            let fx_in = body_hw - 10.0;
            m.add(fender_flare(`flare_f_${sx_i}`, m_trim, fy, arch_r_f, arch_hw_f, sill_z, arch_z, fx_in, 50.0, 42.0, 6.0, dl, sx));
            m.add(fender_flare(`flare_r_${sx_i}`, m_trim, ry, arch_r_r, arch_hw_r, sill_z, arch_z, fx_in, 50.0, 42.0, 6.0, dl, sx));
        }
    }

    // Sloped hood deck sitting strictly above front wheel-well tops (Z >= arch_z + 26) and recessed 2.5 mm below fender tops (zero coplanar faces)
    let hood_nose_bot = arch_z + 26.0;
    let hood_cowl_bot = n::hi(arch_z + 26.0, belt_z - 120.0);
    let hood_w = (body_hw - flank_t) * 2.0 + 16.0;
    let hood_yz = [
        [cowl_y - 10.0, hood_cowl_bot],
        [y_front - 16.0, hood_nose_bot],
        [y_front - 20.0, nose_z - 2.5],
        [cowl_y + 120.0, belt_z - 14.5],
        [cowl_y - 10.0, belt_z - 2.5]
    ];
    m.add(extrude_yz("hood_deck", m_hood, hood_yz, -hood_w * 0.5, hood_w, 7.0));
    if dl >= 1 {
        let bulge_yz = [
            [cowl_y + 20.0, belt_z - 38.0],
            [y_front - 76.0, nose_z - 14.0],
            [y_front - 108.0, nose_z + 16.0],
            [cowl_y + 115.0, belt_z + 14.0],
            [cowl_y + 20.0, belt_z + 16.0]
        ];
        m.add(extrude_yz("hood_bulge", m_hood, bulge_yz, -W * 0.21, W * 0.42, 6.0));
    }

    // Front fascia with REAL cut radiator grille recess + composed louver_bank + optical_lens_module headlights & taillights
    let fascia_bot_z = frame_z - 20.0;
    let fascia_top_z = nose_z - 3.5;
    let fascia_h = fascia_top_z - fascia_bot_z;
    let fascia_mid_z = (fascia_bot_z + fascia_top_z) * 0.5;
    let raw_fascia = hw::bevel_box("front_fascia", m_hood, [0.0, y_front - 52.0, fascia_mid_z], hood_w, 92.0, fascia_h, 5.0);
    let grille_w = n::hi(320.0, W * 0.48);
    let grille_h = n::hi(210.0, fascia_h * 0.58);
    let grille_z = nose_z - grille_h * 0.5 - 32.0;
    let grille_cut = hw::bevel_box("grille_cavity", m_hood, [0.0, y_front - 10.0, grille_z], grille_w + 8.0, 52.0, grille_h + 8.0, 4.0);
    m.add(cut(raw_fascia, [grille_cut]));

    // Compose reusable louver_bank inside recessed radiator cavity
    let grille_louver = gen("louver_bank", #{ size: [grille_w, grille_h], depth: 28.0, slats: if dl >= 1 { 6 } else { 4 }, angle: 28.0, framed: true, paint: "steel", trim: "iron" })
        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
        .moved([0.0, y_front - 28.0, grille_z]);
    m.place("grille", grille_louver);

    let lamp_r = n::lo(78.0, (inner_w - grille_w) * 0.24);
    for sx in [-1.0, 1.0] {
        let sx_i = sx.round().to_int();
        // Lit optical polycarbonate headlights + unlit amber turn signals
        m.add(hw::vehicle_optics(`headlight_${sx_i}`, m_trim, m_trim, m_lens_clr, [sx * W * 0.365, y_front - 12.0, grille_z + 18.0], [0.0, 1.0, 0.0], lamp_r * 2.0, lamp_r * 1.4, [1.0, 0.94, 0.78], 3.2));
        if dl >= 1 {
            m.add(hw::vehicle_optics(`signal_${sx_i}`, m_trim, m_trim, m_lens_amb, [sx * W * 0.365, y_front - 10.0, grille_z - lamp_r * 0.95], [0.0, 1.0, 0.0], lamp_r * 1.35, 42.0, [0.88, 0.45, 0.04], 0.0));
        }
        // Unlit optical polycarbonate taillights + rear retroreflectors
        m.add(hw::vehicle_optics(`taillight_${sx_i}`, m_trim, m_trim, m_lens_red, [sx * (body_hw - 72.0), y_rear + 4.0, (rear_bot_z + rear_top_z) * 0.5 + 85.0], [0.0, -1.0, 0.0], 96.0, 160.0, [0.76, 0.06, 0.05], 0.0));
        if dl >= 1 {
            m.add(hw::reflector_marker(`rear_ref_${sx_i}`, m_frame, m_retro, n::bright(), [sx * (body_hw - 72.0), y_rear - 2.0, (rear_bot_z + rear_top_z) * 0.5 - 32.0], [0.0, -1.0, 0.0], 82.0, 36.0, 10.0));
        }
    }

    // Steel front & rear utility bumpers (with cut rear step/plate recess + hitch receiver) + open C/D-ring tow shackles
    let fb_z = frame_z - 38.0;
    m.add(hw::bevel_box("front_bumper", m_bumper, [0.0, y_front + 54.0, fb_z], W * 1.02, 148.0, 162.0, 12.0));
    let rb_z = frame_z - 28.0;
    let raw_rb = hw::bevel_box("rear_bumper", m_bumper, [0.0, y_rear - 46.0, rb_z], W * 1.01, 128.0, 154.0, 12.0);
    if dl >= 1 {
        let rb_cut = block("rb_step_cut", m_bumper, [-210.0, y_rear - 120.0, rb_z - 12.0], [210.0, y_rear - 48.0, rb_z + 90.0]);
        m.add(cut(raw_rb, [rb_cut]));
        m.add(hw::bevel_box("hitch_recv", m_frame, [0.0, y_rear - 58.0, rb_z - 76.0], 82.0, 144.0, 74.0, 4.0));
        m.add(hw::bevel_box("hitch_collar", n::bright(), [0.0, y_rear - 128.0, rb_z - 76.0], 94.0, 18.0, 86.0, 3.0));
    } else {
        m.add(raw_rb);
    }
    if dl >= 1 {
        for sx in [-1.0, 1.0] {
            m.add(tow_shackle(`tow_shackle_${sx.round().to_int()}`, m_frame, n::bright(), [sx * rail_hw, y_front + 124.0, fb_z - 16.0], 1.0, dl));
        }
    }

    // ---- 3. Recessed cab interior + 3D A/B/C pillars + thin automotive_glass glazing + attached mirrors + cowl wipers
    let gh_y1 = if st == "van" { cowl_y - 120.0 } else { cowl_y - 310.0 };
    let gh_y0 = if st == "van" { y_rear + 40.0 } else if st == "sedan" { cab_y0 + 190.0 } else { cab_y0 + 55.0 };
    let b_hw = W * 0.465;
    let t_hw = W * 0.405;

    // Cab firewall, cowl scuttle panel & rear cab bulkhead below beltline (keeps upper cabin hollow for real interior!)
    m.add(hw::bevel_box("cab_firewall", m_floorpan, [0.0, cowl_y - 20.0, (floor_z + belt_z - 4.0) * 0.5], cab_floor_hw * 2.0, 48.0, belt_z - 4.0 - floor_z, 4.0));
    m.add(hw::bevel_box("cowl_panel", m_hood, [0.0, cowl_y - 10.0, belt_z - 10.0], inner_w - 6.0, 44.0, 18.0, 3.0));
    if st == "pickup" {
        m.add(hw::bevel_box("cab_rear_wall", m_cab, [0.0, cab_y0 + 26.0, (floor_z + belt_z - 4.0) * 0.5], inner_w - 6.0, 48.0, belt_z - 4.0 - floor_z, 4.0));
    }

    // Cab interior (firewall-anchored dashboard, center console, spoked steering column + wheel, floor-mounted seats)
    if dl >= 1 {
        let dash_y = cowl_y - 125.0;
        let dash_z = belt_z - 90.0;
        m.add(hw::bevel_box("cab_dash", m_int, [0.0, dash_y, dash_z], inner_w - 6.0, 260.0, 180.0, 12.0));
        m.add(hw::bevel_box("cab_console", m_int, [0.0, dash_y - 140.0, (floor_z + dash_z) * 0.5], 210.0, 340.0, dash_z - floor_z + 10.0, 10.0));
        // Steering column anchored inside cab_dash -> hub + 3 radial spokes -> steering wheel rim
        let st_x = -cab_floor_hw * 0.48;
        let st_c0 = [st_x, dash_y + 40.0, dash_z - 30.0];
        let st_c1 = [st_x, dash_y - 210.0, dash_z + 115.0];
        m.add(rod("steer_col", m_int, st_c0, st_c1, 22.0, 8));
        let col_dir = n::unit([st_c1[0] - st_c0[0], st_c1[1] - st_c0[1], st_c1[2] - st_c0[2]]);
        m.add(n::drum("steer_hub", m_int, st_c1, col_dir, 46.0, -24.0, 18.0, 10));
        let sw_pts = [];
        for k in 0..12 {
            let a = 2.0 * PI() * k.to_float() / 12.0;
            sw_pts.push([st_c1[0] + 155.0 * a.cos(), st_c1[1] - 90.0 * a.sin(), st_c1[2] + 125.0 * a.sin()]);
        }
        m.add(loop_tube("steer_wheel", m_int, sw_pts, 16.0, 8));
        for sk in [0, 6, 9] {
            m.add(rod(`steer_spoke_${sk}`, m_int, st_c1, sw_pts[sk], 13.0, 6));
        }

        let seat_y = (cab_y0 + cowl_y) * 0.5 - 80.0;
        let seat_z = floor_z + 120.0;
        for sx in [-1.0, 1.0] {
            let sx_i = sx.round().to_int();
            let sx_pos = sx * cab_floor_hw * 0.48;
            // Seat rails solidly anchored from cab_floorpan (floor_z + 4) up into seat_base (floor_z + 72)
            for rx in [-145.0, 145.0] {
                m.add(hw::bevel_box(`seat_rail_${sx_i}_${rx.round().to_int()}`, m_frame, [sx_pos + rx, seat_y, floor_z + 40.0], 34.0, 390.0, 74.0, 3.0));
            }
            m.add(hw::bevel_box(`seat_base_${sx_i}`, m_int, [sx_pos, seat_y, seat_z], 420.0, 440.0, 120.0, 14.0));
            m.add(hw::bevel_box(`seat_back_${sx_i}`, m_int, [sx_pos, seat_y - 175.0, seat_z + 235.0], 400.0, 110.0, 460.0, 16.0)
                .turned([sx_pos, seat_y - 175.0, seat_z + 60.0], [1.0, 0.0, 0.0], 14.0));
            for hx in [-58.0, 58.0] {
                m.add(rod(`hr_post_${sx_i}_${hx.round().to_int()}`, n::bright(), [sx_pos + hx, seat_y - 225.0, seat_z + 430.0], [sx_pos + hx, seat_y - 235.0, seat_z + 490.0], 8.0, 6));
            }
            m.add(hw::bevel_box(`headrest_${sx_i}`, m_int, [sx_pos, seat_y - 235.0, seat_z + 520.0], 210.0, 85.0, 150.0, 18.0));
        }
    }

    // Thin automotive_glass windshield, rear window, and side window panes seated cleanly inside pillars (zero gaps!)
    let gl_t = 12.0;
    let ws_hw0 = b_hw - 26.0;
    let ws_hw1 = t_hw - 22.0;
    let ws_y0 = cowl_y - 26.0;
    let ws_z0 = belt_z - 12.0;
    let ws_y1 = gh_y1 + 6.0;
    let ws_z1 = roof_z - 36.0;
    let ws_dy = ws_y0 - ws_y1;
    let ws_dz = ws_z1 - ws_z0;
    let ws_len = (ws_dy * ws_dy + ws_dz * ws_dz).sqrt();
    let ws_deg = 90.0 + (ws_dy / ws_dz).atan() * 180.0 / PI();
    m.add(extrude("glass_windshield", m_glass, [[-ws_hw0, 0.0], [ws_hw0, 0.0], [ws_hw1, ws_len], [-ws_hw1, ws_len]], gl_t)
        .moved([0.0, 0.0, -gl_t * 0.5])
        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], ws_deg)
        .moved([0.0, ws_y0, ws_z0]));
    // Rear cab window (pickup & sedan)
    if st == "pickup" || st == "sedan" {
        let gr_hw0 = b_hw - 26.0;
        let gr_hw1 = t_hw - 22.0;
        let gr_y0 = cab_y0 + 28.0;
        let gr_z0 = belt_z - 12.0;
        let gr_y1 = gh_y0 + 4.0;
        let gr_z1 = roof_z - 36.0;
        let gr_dy = gr_y1 - gr_y0;
        let gr_dz = gr_z1 - gr_z0;
        let gr_len = (gr_dy * gr_dy + gr_dz * gr_dz).sqrt();
        let gr_deg = 90.0 - (gr_dy / gr_dz).atan() * 180.0 / PI();
        m.add(extrude("glass_rear", m_glass, [[-gr_hw0, 0.0], [gr_hw0, 0.0], [gr_hw1, gr_len], [-gr_hw1, gr_len]], gl_t)
            .moved([0.0, 0.0, -gl_t * 0.5])
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], gr_deg)
            .moved([0.0, gr_y0, gr_z0]));
    }
    // Side windows seated cleanly inside A/B/C pillars, beltline sill, and roof cap (0.0 mm gap)
    let sw_y0_b = if st == "van" { cowl_y - 780.0 } else { cab_y0 + 24.0 };
    let sw_y0_t = if st == "van" { cowl_y - 780.0 } else { gh_y0 + 8.0 };
    for sx in [-1.0, 1.0] {
        let sx_i = sx.round().to_int();
        let sw_b = [[sx * (b_hw - 24.0), sw_y0_b], [sx * (b_hw - 12.0), sw_y0_b], [sx * (b_hw - 12.0), cowl_y - 20.0], [sx * (b_hw - 24.0), cowl_y - 20.0]];
        let sw_t = [[sx * (t_hw - 20.0), sw_y0_t], [sx * (t_hw - 8.0), sw_y0_t], [sx * (t_hw - 8.0), gh_y1 - 2.0], [sx * (t_hw - 20.0), gh_y1 - 2.0]];
        m.add(loft(`glass_side_${sx_i}`, m_glass, [[sw_b, belt_z - 14.0], [sw_t, roof_z - 40.0]]));
    }

    // Sculpted solid roof cap overlapping top of pillars
    let rf_b = [[-t_hw - 10.0, gh_y0 - 12.0], [t_hw + 10.0, gh_y0 - 12.0], [t_hw + 10.0, gh_y1 + 16.0], [-t_hw - 10.0, gh_y1 + 16.0]];
    let rf_t = [[-t_hw + 14.0, gh_y0 + 8.0], [t_hw - 14.0, gh_y0 + 8.0], [t_hw - 14.0, gh_y1 - 8.0], [-t_hw + 14.0, gh_y1 - 8.0]];
    m.add(loft("cab_roof", m_cab, [[rf_b, roof_z - 64.0], [rf_t, roof_z]]));

    // Beltline window-sill rim + 3D A/B/C pillars
    m.add(hw::bevel_box("cab_belt_rim_l", m_doors_l, [-b_hw + 16.0, (cab_y0 + cowl_y) * 0.5, belt_z - 6.0], 34.0, cowl_y - cab_y0 + 18.0, 38.0, 4.0));
    m.add(hw::bevel_box("cab_belt_rim_r", m_doors_r, [b_hw - 16.0, (cab_y0 + cowl_y) * 0.5, belt_z - 6.0], 34.0, cowl_y - cab_y0 + 18.0, 38.0, 4.0));
    for sx in [-1.0, 1.0] {
        let sx_i = sx.round().to_int();
        m.add(n::sq(`pillar_a_${sx_i}`, m_cab, [sx * (b_hw - 18.0), cowl_y - 16.0, belt_z - 8.0], [sx * (t_hw - 12.0), gh_y1 + 2.0, roof_z - 38.0], 74.0));
        m.add(n::sq(`pillar_c_${sx_i}`, m_cab, [sx * (b_hw - 18.0), cab_y0 + 20.0, belt_z - 8.0], [sx * (t_hw - 12.0), gh_y0 + 4.0, roof_z - 38.0], 92.0));
        if st == "sedan" || st == "van" {
            let bp_y = if st == "van" { cowl_y - 780.0 } else { (cab_y0 + cowl_y) * 0.52 };
            m.add(n::sq(`pillar_b_${sx_i}`, m_cab, [sx * (b_hw - 14.0), bp_y, belt_z - 8.0], [sx * (t_hw - 10.0), bp_y - 20.0, roof_z - 38.0], 74.0));
        }
        if dl >= 1 {
            // Side mirror & arm anchored directly onto actual door beltline surface via surface_hit + reflective chrome mirror glass inset
            let m_y = cowl_y - 200.0;
            let flank_part = if sx < 0.0 { cut_f_l } else { cut_f_r };
            let hit_res = surface_hit(flank_part, [sx * (body_hw + 80.0), m_y, belt_z - 32.0], [-sx, 0.0, 0.0]);
            let anchor_x = if hit_res != () { hit_res.pos[0] - sx * 12.0 } else { sx * (body_hw - 18.0) };
            let anchor_z = if hit_res != () { hit_res.pos[2] } else { belt_z - 32.0 };
            m.add(hw::bevel_box(`mirror_mount_${sx_i}`, m_trim, [anchor_x + sx * 12.0, m_y, anchor_z], 28.0, 62.0, 48.0, 4.0));
            m.add(rod(`mirror_arm_${sx_i}`, m_trim, [anchor_x, m_y, anchor_z], [sx * (body_hw + 65.0), m_y, belt_z + 125.0], 15.0, 8));
            m.add(hw::bevel_box(`mirror_${sx_i}`, m_trim, [sx * (body_hw + 96.0), m_y, belt_z + 145.0], 112.0, 74.0, 132.0, 10.0));
            m.add(hw::bevel_box(`mirror_glass_${sx_i}`, m_mirror, [sx * (body_hw + 96.0), m_y - 34.0, belt_z + 145.0], 92.0, 12.0, 112.0, 2.0));
            m.add(hw::bevel_box(`handle_${sx_i}`, m_trim, [sx * (body_hw + 8.0), cowl_y - 660.0, belt_z - 120.0], 24.0, 142.0, 32.0, 4.0));
        }
    }
    if dl >= 1 {
        // Cowl-mounted windshield wiper pivots + arms + blades seated flush on outer glass_windshield plane
        let wn_y = ws_dz / ws_len;
        let wn_z = ws_dy / ws_len;
        let wt_y = -ws_dy / ws_len;
        let wt_z = ws_dz / ws_len;
        let off_glass = gl_t * 0.5 + 3.5;
        for sx in [-1.0, 1.0] {
            let sx_i = sx.round().to_int();
            let piv_x = if sx < 0.0 { -W * 0.28 } else { W * 0.02 };
            let b_x0 = if sx < 0.0 { -W * 0.30 } else { W * 0.01 };
            let b_x1 = if sx < 0.0 { -W * 0.04 } else { W * 0.28 };
            let bx_mid = (b_x0 + b_x1) * 0.5;
            let p_cowl = [piv_x, cowl_y - 14.0, belt_z - 10.0];
            let p_top = [piv_x, ws_y0 + wt_y * 22.0 + wn_y * (off_glass + 4.0), ws_z0 + wt_z * 22.0 + wn_z * (off_glass + 4.0)];
            let p_b0 = [b_x0, ws_y0 + wt_y * 58.0 + wn_y * off_glass, ws_z0 + wt_z * 58.0 + wn_z * off_glass];
            let p_b1 = [b_x1, ws_y0 + wt_y * 86.0 + wn_y * off_glass, ws_z0 + wt_z * 86.0 + wn_z * off_glass];
            let p_arm_end = [bx_mid, (p_b0[1] + p_b1[1]) * 0.5 + wn_y * 2.0, (p_b0[2] + p_b1[2]) * 0.5 + wn_z * 2.0];
            m.add(rod(`wiper_piv_${sx_i}`, m_trim, p_cowl, p_top, 11.0, 8));
            m.add(rod(`wiper_arm_${sx_i}`, m_trim, p_top, p_arm_end, 6.5, 6));
            m.add(n::sq(`wiper_${sx_i}`, m_trim, p_b0, p_b1, 12.0));
        }
    }

    // ---- 4. Rear body cavity with CUT bed_floor wheel-well openings + stamped wheel tubs
    let bed_site_c = [0.0, -L * 0.27, arch_z];
    let bed_sz = [well_hw_r * 1.85, L * 0.40];
    if st == "pickup" {
        let b_y0 = y_rear + 24.0;
        let b_y1 = cab_y0 - 4.0;
        let b_len = b_y1 - b_y0;
        let b_mid = (b_y0 + b_y1) * 0.5;
        let bed_floor_z = frame_z + 65.0; // spans [frame_z + 49 .. frame_z + 81]
        let bf_thick = 32.0;

        // Cut real wheel-well openings out of bed_floor around rear tire envelopes (+55 mm travel/margin)
        // Inset bed_floor X slightly vs tailgate and embed cleanly into flank inner walls (zero coplanar faces)
        let raw_bed_floor = hw::bevel_box("bed_floor", m_bed, [0.0, b_mid, bed_floor_z], inner_w + 4.0, b_len - 4.0, bf_thick, 3.0);
        let tub_in_x = well_hw_r - 12.0;
        let tub_y0 = ry - arch_r_r - 8.0;
        let tub_y1 = ry + arch_r_r + 8.0;
        let tub_cut_l = block("tub_cut_l", m_bed, [-body_hw - 40.0, tub_y0, bed_floor_z - 30.0], [-tub_in_x, tub_y1, bed_floor_z + 30.0]);
        let tub_cut_r = block("tub_cut_r", m_bed, [tub_in_x, tub_y0, bed_floor_z - 30.0], [body_hw + 40.0, tub_y1, bed_floor_z + 30.0]);
        m.add(cut(raw_bed_floor, [tub_cut_l, tub_cut_r]));

        // Connected stamped sheet-metal wheel tubs sealing cut openings over rear tires
        let tub_roof_z = arch_z + 24.0;
        for sx in [-1.0, 1.0] {
            let sx_i = sx.round().to_int();
            let x_wall = sx * (tub_in_x - 8.0);
            let tub_w = (body_hw - flank_t + 10.0) - (tub_in_x - 16.0);
            let x_mid = sx * ((tub_in_x - 16.0) + tub_w * 0.5);
            // Vertical inner tub wall closing the bed-floor cut edge up to tub_roof_z
            m.add(hw::bevel_box(`bed_tub_wall_${sx_i}`, m_bed, [x_wall, ry, (bed_floor_z + tub_roof_z) * 0.5], 18.0, (tub_y1 - tub_y0) + 12.0, tub_roof_z - bed_floor_z + 18.0, 3.0));
            // Sloped/arched wheel tub top cap sealing from inner tub wall out to bed inner flank
            let tub_hood_yz = [
                [tub_y0 - 6.0, bed_floor_z - 12.0],
                [ry - arch_hw_r - 12.0, tub_roof_z],
                [ry + arch_hw_r + 12.0, tub_roof_z],
                [tub_y1 + 6.0, bed_floor_z - 12.0],
                [tub_y1 + 6.0, bed_floor_z + 12.0],
                [ry + arch_hw_r + 8.0, tub_roof_z + 22.0],
                [ry - arch_hw_r - 8.0, tub_roof_z + 22.0],
                [tub_y0 - 6.0, bed_floor_z + 12.0]
            ];
            let tx0 = if sx > 0.0 { tub_in_x - 16.0 } else { -(body_hw - flank_t + 10.0) };
            m.add(extrude_yz(`bed_tub_top_${sx_i}`, m_bed, tub_hood_yz, tx0, tub_w, 3.0));
        }

        m.add(hw::bevel_box("bed_bulkhead", m_bed, [0.0, b_y1 - 30.0, (bed_floor_z + belt_z - 3.0) * 0.5], inner_w - 4.0, 56.0, belt_z - 3.0 - bed_floor_z, 5.0));
        let raw_tg = hw::bevel_box("tailgate", m_hood, [0.0, b_y0 + 36.0, (bed_floor_z - 4.0 + belt_z) * 0.5], inner_w + 12.0, 72.0, belt_z - (bed_floor_z - 4.0), 7.0);
        if dl >= 1 {
            let tg_pocket = block("tg_pocket", m_hood, [-108.0, b_y0 - 12.0, belt_z - 164.0], [108.0, b_y0 + 20.0, belt_z - 96.0]);
            m.add(cut(raw_tg, [tg_pocket]));
            m.add(hw::bevel_box("tg_bezel", m_trim, [0.0, b_y0 + 18.0, belt_z - 130.0], 204.0, 14.0, 58.0, 2.5));
            m.add(hw::bevel_box("tg_handle", n::bright(), [0.0, b_y0 + 8.0, belt_z - 130.0], 156.0, 18.0, 26.0, 3.0));
            for sx in [-1.0, 1.0] {
                let sx_i = sx.round().to_int();
                m.add(n::drum(`tg_hinge_${sx_i}`, n::bright(), [sx * (inner_w * 0.45), b_y0 + 8.0, bed_floor_z + 16.0], [sx, 0.0, 0.0], 16.0, -24.0, 24.0, 10));
                m.add(hw::bevel_box(`bed_cap_${sx_i}`, m_trim, [sx * (body_hw - flank_t * 0.5), b_mid, belt_z + 10.0], flank_t + 6.0, b_len, 22.0, 3.0));
            }
        } else {
            m.add(raw_tg);
        }
        bed_site_c = [0.0, b_mid, bed_floor_z + bf_thick * 0.5];
        bed_sz = [(tub_in_x - 20.0) * 2.0, b_len * 0.88];
    } else if st == "sedan" {
        let t_y0 = y_rear + 24.0;
        let t_y1 = cab_y0 + 48.0;
        let trunk_floor_z = frame_z + 62.0;
        m.add(hw::bevel_box("trunk_deck", m_hood, [0.0, (t_y0 + t_y1) * 0.5, (arch_z + 24.0 + rear_top_z) * 0.5], inner_w + 16.0, t_y1 - t_y0, rear_top_z - arch_z - 24.0, 9.0));
        m.add(hw::bevel_box("trunk_floor", m_bed, [0.0, (t_y0 + t_y1) * 0.5, trunk_floor_z], (well_hw_r - 12.0) * 2.0, t_y1 - t_y0, 26.0, 3.0));
        bed_site_c = [0.0, (t_y0 + t_y1) * 0.5, rear_top_z];
        bed_sz = [inner_w * 0.84, (t_y1 - t_y0) * 0.84];
    } else {
        // Enclosed cargo van upper side panels behind B-pillars + roof ribs + rear cargo floorpan
        let vp_y0 = y_rear + 48.0;
        let vp_y1 = cowl_y - 780.0;
        let vp_b = [[-b_hw, vp_y0], [b_hw, vp_y0], [b_hw, vp_y1], [-b_hw, vp_y1]];
        let vp_t = [[-t_hw, vp_y0 + 20.0], [t_hw, vp_y0 + 20.0], [t_hw, vp_y1 - 20.0], [-t_hw, vp_y1 - 20.0]];
        m.add(loft("van_cargo_shell", m_bed_ext_r, [[vp_b, belt_z - 10.0], [vp_t, roof_z - 40.0]]));
        if dl >= 1 {
            for k in 0..4 {
                let ry_r = gh_y0 + 360.0 + k.to_float() * ((gh_y1 - gh_y0 - 650.0) / 3.0);
                m.add(hw::bevel_box(`van_rib_${k}`, m_cab, [0.0, ry_r, roof_z + 16.0], t_hw * 1.84, 58.0, 32.0, 4.0));
            }
        }
        bed_site_c = [0.0, (gh_y0 + gh_y1) * 0.5, roof_z];
        bed_sz = [t_hw * 1.7, (gh_y1 - gh_y0) * 0.8];
    }

    // Export 4 wheel_hub axle ports matching vehicle_wheel hub contract identically!
    m.port("wheel_fl", [-p_off, fy, axle_z], [-1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: hub_port_size, gender: "female", radius: hub_port_r });
    m.port("wheel_fr", [p_off, fy, axle_z], [1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: hub_port_size, gender: "female", radius: hub_port_r });
    m.port("wheel_rl", [-p_off, ry, axle_z], [-1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: hub_port_size, gender: "female", radius: hub_port_r });
    m.port("wheel_rr", [p_off, ry, axle_z], [1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: hub_port_size, gender: "female", radius: hub_port_r });

    if with_wheels {
        let wh_l = wh.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 180.0);
        m.snap("w_fl", wh_l, "hub", "wheel_fl");
        m.snap("w_fr", wh, "hub", "wheel_fr");
        m.snap("w_rl", wh_l, "hub", "wheel_rl");
        m.snap("w_rr", wh, "hub", "wheel_rr");

        // Establish nested motion hierarchy on front wheels:
        // Parent steering frame (`±28°` about kingpin upright) owns [carrier, stationary caliper + mount, wheel_spin_parts...]
        // Child spin motion (`0..360°` about hub axle) owns ONLY [wheel_spin_parts...]!
        let spin_fl = m.take_motion_parts("w_fl");
        let steer_fl = [];
        steer_fl.append(carrier_fl_parts);
        if use_rotor {
            steer_fl.push("w_fl.caliper");
            steer_fl.push("w_fl.caliper_bracket");
            steer_fl.push("w_fl.caliper_mount");
        }
        steer_fl.append(spin_fl);
        m.turns(steer_fl, [-steer_x_abs, fy, axle_z], [0.0, 0.0, 1.0], -28.0, 28.0);
        m.turns(spin_fl, [-wheel_center_x, fy, axle_z], [1.0, 0.0, 0.0], 0.0, 360.0);

        let spin_fr = m.take_motion_parts("w_fr");
        let steer_fr = [];
        steer_fr.append(carrier_fr_parts);
        if use_rotor {
            steer_fr.push("w_fr.caliper");
            steer_fr.push("w_fr.caliper_bracket");
            steer_fr.push("w_fr.caliper_mount");
        }
        steer_fr.append(spin_fr);
        m.turns(steer_fr, [steer_x_abs, fy, axle_z], [0.0, 0.0, 1.0], -28.0, 28.0);
        m.turns(spin_fr, [wheel_center_x, fy, axle_z], [1.0, 0.0, 0.0], 0.0, 360.0);
    }

    m.site("bed", [0.0, 0.0, 1.0], bed_site_c, bed_sz);
    m.site("roof_rack", [0.0, 0.0, 1.0], [0.0, (gh_y0 + gh_y1) * 0.5, roof_z], [t_hw * 1.7, (gh_y1 - gh_y0) * 0.85]);
    m.site("front_bumper", [0.0, 1.0, 0.0], [0.0, y_front + 128.0, fb_z], [W * 0.96, 162.0]);
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [W, L]);
    m.report("vehicle_chassis", #{ style: st, length: L, width: W, axle_z: axle_z, track_half_w: p_off, brake_rotor: use_rotor, wheelbase_f: fy, wheelbase_r: ry });
    m
}
