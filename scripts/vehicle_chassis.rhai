// Modular vehicle ladder frame and continuous sculpted body shell (pickup, van, sedan, or trailer).
// Faces +Y centered at X = 0; exposes wheel_hub axle Ports and cargo/armor Sites.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a sculpted pickup, van, sedan, or trailer chassis and body shell with real carved wheel arches, recessed glass, and wheel_hub axle ports",
       fits: #{ kind: "vehicle", min: [1500, 2400, 700], max: [2600, 6900, 2900], styles: ["industrial", "old works"], ports: ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"] },
       units: "mm",
       fields: #{
           style: "pickup, van, sedan, or trailer (pickup)",
           length: "overall body length along Y in mm, 2400 to 6800 (5000)",
           width: "body width along X in mm, 1500 to 2400 (1920)",
           clearance: "axle center height Z in mm, 220 to 500 (370)",
           wheels: "true to auto-mount vehicle_wheel instances on all axle ports (false)",
           paint: "optional body shell paint override",
           trim: "optional frame/bumper paint override"
       },
       places: #{ bed: "rear cargo deck site", roof_rack: "cab roof mounting site", front_bumper: "front bumper armor site", base: "ground reference site" },
       example: #{ style: "pickup", length: 5000, width: 1920, clearance: 370, wheels: false } }
}

// Extrude a 2D (Y, Z) side profile spanning X from x0 to x0 + thick.
// +90 X maps (u,v,w) -> (u,-w,v); +90 Z maps that -> (w,u,v) => X=w, Y=u, Z=v.
fn extrude_yz(nm, m, pts_yz, x0, thick, bev) {
    extrude_beveled(nm, m, pts_yz, thick, bev)
        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
        .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
        .moved([x0, 0.0, 0.0])
}

// Chamfered U-shaped wheel-arch fender flare wrapping front, top, and rear edges of a carved arch cutout.
fn fender_flare(nm, m, cy, arch_r, arch_top_hw, sill_z, arch_z, x_in, thick, lip_w, bev) {
    let pts = [
        [cy - arch_r, sill_z],
        [cy - arch_top_hw, arch_z],
        [cy + arch_top_hw, arch_z],
        [cy + arch_r, sill_z],
        [cy + arch_r + lip_w, sill_z],
        [cy + arch_top_hw + lip_w * 0.85, arch_z + lip_w],
        [cy - arch_top_hw - lip_w * 0.85, arch_z + lip_w],
        [cy - arch_r - lip_w, sill_z]
    ];
    extrude_yz(nm, m, pts, x_in, thick, bev)
}

fn make(s) {
    n::fields(s, ["style", "length", "width", "clearance", "wheels", "paint", "trim"]);
    let st = n::opt(s, "style", "pickup");
    let L = n::opt(s, "length", if st == "trailer" { 3400.0 } else if st == "sedan" { 4500.0 } else { 5000.0 });
    let W = n::opt(s, "width", 1920.0);
    let axle_z = n::opt(s, "clearance", 370.0);
    let with_wheels = if s.contains("wheels") && s.wheels != () { s.wheels } else { false };
    if st != "pickup" && st != "van" && st != "sedan" && st != "trailer" {
        throw `style must be pickup, van, sedan, or trailer; not ${st}`;
    }
    if L < 2400.0 || L > 6800.0 { throw `length must be 2400..6800 mm, not ${L}`; }
    if W < 1500.0 || W > 2400.0 { throw `width must be 1500..2400 mm, not ${W}`; }
    if axle_z < 220.0 || axle_z > 500.0 { throw `clearance must be 220..500 mm, not ${axle_z}`; }

    let dl = detail_level();
    let m_body = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Veh_Body", [0.56, 0.58, 0.60], 0.25, 0.42, "enamel") };
    let m_frame = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::iron() };
    let m_trim = mat("M_Veh_Trim", [0.10, 0.105, 0.11], 0.12, 0.68, "rubber");
    let m_glass = mat("M_Veh_Glass", [0.09, 0.13, 0.17], 0.15, 0.10, "glass");
    let m_hl = glow("M_Veh_Headlight", [1.0, 0.94, 0.78], 3.2);
    let m_tl = glow("M_Veh_Taillight", [0.96, 0.12, 0.08], 2.8);
    let m_amber = glow("M_Veh_Amber", [1.0, 0.52, 0.08], 2.2);
    let m = model();

    let wheel_d = axle_z * 2.0;
    let tire_hw = if st == "trailer" { 110.0 } else { 122.5 };
    let wheel_hub_off = tire_hw * 0.56;
    let track_hw = W * 0.5 - tire_hw - wheel_hub_off - 20.0;
    let rail_hw = W * 0.25;
    let frame_z = axle_z + 150.0;
    let fy = L * 0.30;
    let ry = -L * 0.30;

    // ---- 1. Ladder frame rails + crossmembers + solid axle(s) + suspension + brake flanges
    let frame_y0 = if st == "trailer" { -L * 0.44 } else { -L * 0.46 };
    let frame_y1 = if st == "trailer" { L * 0.36 } else { L * 0.46 };
    for sx in [-rail_hw, rail_hw] {
        m.add(hw::bevel_box(`frame_rail_${sx.round().to_int()}`, m_frame, [sx, (frame_y0 + frame_y1) * 0.5, frame_z], 86.0, frame_y1 - frame_y0, 124.0, 5.0));
    }
    for cy in [frame_y0 + 180.0, 0.0, frame_y1 - 180.0] {
        m.add(n::crate(`xmem_${cy.round().to_int()}`, m_frame, [0.0, cy, frame_z], rail_hw * 2.0, 84.0, 96.0));
    }
    let axle_ys = if st == "trailer" { [0.0] } else { [fy, ry] };
    for ay in axle_ys {
        m.add(rod(`axle_${ay.round().to_int()}`, m_frame, [-track_hw, ay, axle_z], [track_hw, ay, axle_z], 36.0, if dl >= 2 { 14 } else { 8 }));
        if st != "trailer" {
            m.add(n::drum(`diff_${ay.round().to_int()}`, m_frame, [0.0, ay - 26.0, axle_z], [0.0, 1.0, 0.0], 112.0, -68.0, 136.0, 10));
        }
        for sx in [-1.0, 1.0] {
            m.add(n::drum(`hub_flange_${ay.round().to_int()}_${sx}`, n::bright(), [sx * track_hw, ay, axle_z], [sx, 0.0, 0.0], 122.0, -28.0, 14.0, if dl >= 2 { 16 } else { 10 }));
            if dl >= 1 {
                m.add(n::crate(`spring_${ay.round().to_int()}_${sx}`, m_frame, [sx * rail_hw, ay, (axle_z + frame_z) * 0.5], 72.0, 520.0, frame_z - axle_z + 20.0));
                if st != "trailer" {
                    m.add(rod(`shock_${ay.round().to_int()}_${sx}`, n::bright(), [sx * (rail_hw + 52.0), ay + 64.0, axle_z + 18.0], [sx * (rail_hw + 22.0), ay + 36.0, frame_z + 55.0], 18.0, 8));
                }
            }
        }
    }

    if st == "trailer" {
        // Flatbed timber plank deck + headache rack + A-frame tow tongue + curved fenders + taillights
        let deck_z = frame_z + 102.0;
        let deck_l = L * 0.80;
        let mid_y = -L * 0.04;
        m.add(hw::bevel_box("trailer_deck", n::wood(), [0.0, mid_y, deck_z], W, deck_l, 68.0, 5.0));
        m.add(hw::bevel_box("trailer_lip_f", m_frame, [0.0, mid_y + deck_l * 0.5, deck_z + 115.0], W, 42.0, 270.0, 4.0));
        let max_arch_ov = L * 0.16;
        let tr_arch_r = n::lo(wheel_d * 0.56, max_arch_ov);
        let tr_arch_hw = tr_arch_r * 0.64;
        let tr_sill_z = n::hi(120.0, axle_z - wheel_d * 0.06);
        let tr_arch_z = axle_z + wheel_d * 0.57;
        for sx in [-1.0, 1.0] {
            m.add(rod(`tongue_${sx}`, m_frame, [sx * rail_hw, frame_y1 - 240.0, frame_z], [0.0, L * 0.52, frame_z], 38.0, 8));
            let fx_in = if sx > 0.0 { W * 0.5 - 245.0 } else { -W * 0.5 - 15.0 };
            m.add(fender_flare(`fender_${sx}`, m_frame, 0.0, tr_arch_r, tr_arch_hw, tr_sill_z, tr_arch_z, fx_in, 260.0, 44.0, 6.0));
            m.add(n::crate(`tl_${sx}`, m_tl, [sx * (W * 0.36), -L * 0.44 - 6.0, deck_z - 12.0], 150.0, 18.0, 68.0));
        }
        m.add(n::drum("coupler_ball", n::bright(), [0.0, L * 0.52, frame_z + 28.0], [0.0, 0.0, 1.0], 34.0, -28.0, 34.0, 10));
        m.port("wheel_l", [-track_hw - 12.0, 0.0, axle_z], [-1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: 220.0, gender: "female", radius: 120.0 });
        m.port("wheel_r", [track_hw + 12.0, 0.0, axle_z], [1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: 220.0, gender: "female", radius: 120.0 });
        m.site("bed", [0.0, 0.0, 1.0], [0.0, mid_y, deck_z + 34.0], [W * 0.94, deck_l * 0.94]);
        m.site("roof_rack", [0.0, 0.0, 1.0], [0.0, mid_y, deck_z + 34.0], [W * 0.9, deck_l * 0.8]);
        m.site("front_bumper", [0.0, 1.0, 0.0], [0.0, L * 0.52, frame_z], [200.0, 120.0]);
        m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [W, L]);
        if with_wheels {
            let wl = gen("vehicle_wheel", #{ diameter: wheel_d, width: 220.0, style: "trailer", brake_rotor: false });
            m.snap("w_l", wl.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 180.0), "hub", "wheel_l");
            m.snap("w_r", wl, "hub", "wheel_r");
        }
        m.report("vehicle_chassis", #{ style: st, length: L, width: W, axle_z: axle_z, track_half_w: track_hw, wheelbase_f: 0.0, wheelbase_r: 0.0 });
        return m;
    }

    // ---- 2. Continuous sculpted side-profile body with REAL carved trapezoidal wheel arches (pickup / van / sedan)
    let y_rear = -L * 0.48;
    let y_front = L * 0.48;
    let max_arch_ov = L * 0.155;
    let arch_r = n::lo(wheel_d * 0.56, max_arch_ov);
    let arch_top_hw = arch_r * 0.64;
    let sill_z = n::hi(120.0, axle_z - wheel_d * 0.14);
    let arch_z = axle_z + wheel_d * 0.57;
    let belt_z = arch_z + (if st == "sedan" { 155.0 } else { 225.0 });
    let nose_z = belt_z - (if st == "van" { 130.0 } else { 95.0 });
    let rear_bot_z = sill_z + 36.0;
    let rear_top_z = if st == "sedan" { belt_z - 48.0 } else { belt_z };
    let cowl_y = if st == "van" { L * 0.34 } else { L * 0.15 };
    let cab_y0 = if st == "van" { y_rear } else if st == "sedan" { -L * 0.25 } else { -L * 0.06 };
    let roof_z = belt_z + (if st == "van" { 980.0 } else if st == "sedan" { 540.0 } else { 640.0 });
    let body_hw = W * 0.5;
    let flank_t = n::lo(110.0, W * 0.065);
    let well_hw = n::hi(rail_hw + 58.0, track_hw - tire_hw - 30.0);

    // One continuous side-profile polygon with low rocker sill, carved arches, sloped hood nose, continuous waist
    let flank_yz = [
        [y_rear, rear_bot_z],
        [ry - arch_r, sill_z],
        [ry - arch_top_hw, arch_z],
        [ry + arch_top_hw, arch_z],
        [ry + arch_r, sill_z],
        [fy - arch_r, sill_z],
        [fy - arch_top_hw, arch_z],
        [fy + arch_top_hw, arch_z],
        [fy + arch_r, sill_z],
        [y_front - 20.0, sill_z + 24.0],
        [y_front, sill_z + 110.0],
        [y_front - 18.0, nose_z],
        [cowl_y + 120.0, belt_z - 12.0],
        [cowl_y, belt_z],
        [y_rear, rear_top_z]
    ];
    let flank_bev = if dl >= 1 { 10.0 } else { 5.0 };
    m.add(extrude_yz("body_flank_l", m_body, flank_yz, -body_hw, flank_t, flank_bev));
    m.add(extrude_yz("body_flank_r", m_body, flank_yz, body_hw - flank_t, flank_t, flank_bev));

    // Inner floor tub & dark recessed wheel-well liner walls + ceilings (prevents ever seeing through wheel wells!)
    m.add(n::crate("underbody_pan", m_trim, [0.0, 0.0, sill_z + 145.0], well_hw * 2.04, L * 0.90, 210.0));
    let well_w = body_hw - well_hw - 12.0;
    for ay in [fy, ry] {
        let ay_i = ay.round().to_int();
        for sx in [-1.0, 1.0] {
            m.add(n::crate(`well_wall_${ay_i}_${sx}`, m_trim, [sx * well_hw, ay, (sill_z + arch_z) * 0.5 + 10.0], 34.0, arch_r * 2.15, arch_z - sill_z + 45.0));
            m.add(n::crate(`well_top_${ay_i}_${sx}`, m_trim, [sx * (well_hw + well_w * 0.5), ay, arch_z + 22.0], well_w + 18.0, arch_r * 2.05, 34.0));
            if dl >= 1 {
                let fx_in = if sx > 0.0 { body_hw - 26.0 } else { -body_hw - 32.0 };
                m.add(fender_flare(`flare_${ay_i}_${sx}`, m_trim, ay, arch_r, arch_top_hw, sill_z, arch_z, fx_in, 58.0, 44.0, 7.0));
            }
        }
    }

    // Sloped hood deck spanning seamlessly between left & right front fenders + optional center power-bulge
    let hood_yz = [
        [cowl_y - 10.0, nose_z - 170.0],
        [y_front - 14.0, nose_z - 150.0],
        [y_front - 18.0, nose_z],
        [cowl_y + 120.0, belt_z - 12.0],
        [cowl_y - 10.0, belt_z]
    ];
    let inner_w = (body_hw - flank_t) * 2.0 + 36.0;
    m.add(extrude_yz("hood_deck", m_body, hood_yz, -inner_w * 0.5, inner_w, 8.0));
    if dl >= 1 {
        let bulge_yz = [
            [cowl_y + 20.0, belt_z - 42.0],
            [y_front - 72.0, nose_z - 16.0],
            [y_front - 105.0, nose_z + 18.0],
            [cowl_y + 115.0, belt_z + 16.0],
            [cowl_y + 20.0, belt_z + 18.0]
        ];
        m.add(extrude_yz("hood_bulge", m_body, bulge_yz, -W * 0.21, W * 0.42, 7.0));
    }

    // Front bulkhead, recessed dark radiator grille with horizontal slats, headlights, corner signals, steel bumpers
    let fascia_mid_z = (sill_z + 140.0 + nose_z) * 0.5;
    let fascia_h = nose_z - (sill_z + 115.0);
    m.add(n::crate("front_fascia", m_body, [0.0, y_front - 52.0, fascia_mid_z], inner_w, 92.0, fascia_h));
    let grille_w = W * 0.54;
    let grille_h = fascia_h * 0.62;
    let grille_z = nose_z - grille_h * 0.5 - 38.0;
    m.add(hw::bevel_box("grille_frame", m_trim, [0.0, y_front - 10.0, grille_z], grille_w, 42.0, grille_h, 6.0));
    if dl >= 1 {
        for k in 0..3 {
            let sz = grille_z + (k.to_float() - 1.0) * (grille_h * 0.28);
            m.add(n::crate(`grille_slat_${k}`, m_frame, [0.0, y_front + 8.0, sz], grille_w * 0.90, 20.0, 18.0));
        }
    }
    for sx in [-1.0, 1.0] {
        // Recessed headlight bezel + warm glowing lens + amber turn signal
        m.add(hw::bevel_box(`hl_bezel_${sx}`, m_trim, [sx * W * 0.365, y_front - 8.0, grille_z + 18.0], 228.0, 42.0, 152.0, 5.0));
        m.add(n::crate(`headlight_${sx}`, m_hl, [sx * W * 0.365, y_front + 6.0, grille_z + 18.0], 188.0, 26.0, 118.0));
        if dl >= 1 {
            m.add(n::crate(`signal_${sx}`, m_amber, [sx * W * 0.365, y_front + 6.0, grille_z - 72.0], 178.0, 22.0, 42.0));
        }
        // Taillight cluster inset on rear corners
        m.add(n::crate(`taillight_${sx}`, m_tl, [sx * (body_hw - 72.0), y_rear - 4.0, (rear_bot_z + rear_top_z) * 0.5 + 85.0], 96.0, 26.0, 210.0));
        if dl >= 1 {
            m.add(n::crate(`reverse_${sx}`, m_hl, [sx * (body_hw - 72.0), y_rear - 2.0, (rear_bot_z + rear_top_z) * 0.5 - 28.0], 84.0, 24.0, 56.0));
        }
    }

    // Heavy chamfered steel front & rear utility bumpers + tow-hook rings
    let fb_z = sill_z + 92.0;
    m.add(hw::bevel_box("front_bumper", m_frame, [0.0, y_front + 54.0, fb_z], W * 1.03, 158.0, 178.0, 14.0));
    m.add(hw::bevel_box("rear_bumper", m_frame, [0.0, y_rear - 46.0, sill_z + 108.0], W * 1.02, 134.0, 162.0, 12.0));
    if dl >= 1 {
        for sx in [-1.0, 1.0] {
            m.add(n::crate(`tow_hook_${sx}`, n::bright(), [sx * rail_hw, y_front + 136.0, fb_z - 16.0], 42.0, 58.0, 32.0));
        }
    }

    // ---- 3. Tapered cab greenhouse with real 3D A/B/C pillars and recessed tinted glazing
    let gh_y1 = if st == "van" { cowl_y - 120.0 } else { cowl_y - 310.0 };
    let gh_y0 = if st == "van" { y_rear + 40.0 } else if st == "sedan" { cab_y0 + 190.0 } else { cab_y0 + 55.0 };
    let b_hw = W * 0.47;
    let t_hw = W * 0.405;
    let gl_inset = 22.0;

    // Lower cab/door inner core sealing between flanks below the beltline
    if st != "pickup" {
        m.add(n::crate("cab_lower_fill", m_body, [0.0, (cab_y0 + cowl_y) * 0.5, belt_z - 220.0], inner_w, cowl_y - cab_y0, 440.0));
    } else {
        m.add(n::crate("cab_lower_fill", m_body, [0.0, (cab_y0 + cowl_y) * 0.5, (sill_z + belt_z) * 0.5 + 30.0], inner_w, cowl_y - cab_y0 + 10.0, belt_z - sill_z - 60.0));
    }

    // Recessed dark tinted glass core inside the pillars
    let gl_b = [[-b_hw + gl_inset, cab_y0 + gl_inset], [b_hw - gl_inset, cab_y0 + gl_inset], [b_hw - gl_inset, cowl_y - gl_inset], [-b_hw + gl_inset, cowl_y - gl_inset]];
    let gl_t = [[-t_hw + gl_inset, gh_y0 + gl_inset], [t_hw - gl_inset, gh_y0 + gl_inset], [t_hw - gl_inset, gh_y1 - gl_inset], [-t_hw + gl_inset, gh_y1 - gl_inset]];
    m.add(loft("cab_glass_core", m_glass, [[gl_b, belt_z - 12.0], [gl_t, roof_z - 54.0]]));

    // Sculpted solid roof cap overlapping top of pillars
    let rf_b = [[-t_hw - 10.0, gh_y0 - 12.0], [t_hw + 10.0, gh_y0 - 12.0], [t_hw + 10.0, gh_y1 + 16.0], [-t_hw - 10.0, gh_y1 + 16.0]];
    let rf_t = [[-t_hw + 14.0, gh_y0 + 8.0], [t_hw - 14.0, gh_y0 + 8.0], [t_hw - 14.0, gh_y1 - 8.0], [-t_hw + 14.0, gh_y1 - 8.0]];
    m.add(loft("cab_roof", m_body, [[rf_b, roof_z - 66.0], [rf_t, roof_z]]));

    // Crisp beltline window-sill rim + 3D A/C (and B for van/sedan) pillars
    m.add(n::crate("cab_belt_rim", m_body, [0.0, (cab_y0 + cowl_y) * 0.5, belt_z - 6.0], b_hw * 2.02, cowl_y - cab_y0 + 24.0, 44.0));
    for sx in [-1.0, 1.0] {
        // A-pillar
        m.add(n::sq(`pillar_a_${sx}`, m_body, [sx * (b_hw - 18.0), cowl_y - 16.0, belt_z - 4.0], [sx * (t_hw - 12.0), gh_y1 + 2.0, roof_z - 38.0], 78.0));
        // C-pillar (rear corner)
        m.add(n::sq(`pillar_c_${sx}`, m_body, [sx * (b_hw - 18.0), cab_y0 + 20.0, belt_z - 4.0], [sx * (t_hw - 12.0), gh_y0 + 4.0, roof_z - 38.0], 98.0));
        if st == "sedan" || st == "van" {
            let bp_y = if st == "van" { cowl_y - 780.0 } else { (cab_y0 + cowl_y) * 0.52 };
            m.add(n::sq(`pillar_b_${sx}`, m_body, [sx * (b_hw - 14.0), bp_y, belt_z - 4.0], [sx * (t_hw - 10.0), bp_y - 20.0, roof_z - 38.0], 78.0));
        }
        if dl >= 1 {
            // Side mirror & arm + recessed door handle
            let m_y = cowl_y - 180.0;
            m.add(hw::bevel_box(`mirror_${sx}`, m_trim, [sx * (body_hw + 96.0), m_y, belt_z + 150.0], 112.0, 76.0, 134.0, 6.0));
            m.add(rod(`mirror_arm_${sx}`, m_trim, [sx * (b_hw - 12.0), m_y, belt_z + 115.0], [sx * (body_hw + 55.0), m_y, belt_z + 135.0], 15.0, 6));
            m.add(hw::bevel_box(`handle_${sx}`, m_trim, [sx * (body_hw + 8.0), cowl_y - 680.0, belt_z - 120.0], 26.0, 146.0, 34.0, 4.0));
        }
    }
    // Subtle windshield wipers at dl >= 1
    if dl >= 1 {
        m.add(n::sq("wiper_l", m_trim, [-W * 0.28, cowl_y - 12.0, belt_z + 24.0], [-W * 0.04, cowl_y - 18.0, belt_z + 42.0], 16.0));
        m.add(n::sq("wiper_r", m_trim, [W * 0.02, cowl_y - 12.0, belt_z + 24.0], [W * 0.28, cowl_y - 18.0, belt_z + 42.0], 16.0));
    }

    // ---- 4. Rear body cavity / enclosed cargo van / sedan trunk
    let bed_site_c = [0.0, -L * 0.27, arch_z];
    let bed_sz = [inner_w * 0.88, L * 0.40];
    if st == "pickup" {
        let b_y0 = y_rear;
        let b_y1 = cab_y0 + 18.0;
        let b_len = b_y1 - b_y0;
        let b_mid = (b_y0 + b_y1) * 0.5;
        let bed_floor_z = frame_z + 90.0;
        // Dark bedliner floor + inner front bulkhead + painted tailgate + matte bed-rail caps
        m.add(hw::bevel_box("bed_floor", m_trim, [0.0, b_mid, bed_floor_z], inner_w + 16.0, b_len, 72.0, 4.0));
        m.add(hw::bevel_box("bed_bulkhead", m_body, [0.0, b_y1 - 36.0, (bed_floor_z + belt_z) * 0.5], inner_w, 72.0, belt_z - bed_floor_z, 6.0));
        m.add(hw::bevel_box("tailgate", m_body, [0.0, b_y0 + 42.0, (bed_floor_z + belt_z) * 0.5], inner_w + 20.0, 84.0, belt_z - bed_floor_z, 8.0));
        if dl >= 1 {
            m.add(n::crate("tg_handle", m_trim, [0.0, b_y0 - 4.0, belt_z - 130.0], 190.0, 26.0, 48.0));
            for sx in [-1.0, 1.0] {
                m.add(n::crate(`bed_cap_${sx}`, m_trim, [sx * (body_hw - flank_t * 0.5), b_mid, belt_z + 10.0], flank_t + 8.0, b_len, 22.0));
            }
        }
        bed_site_c = [0.0, b_mid, bed_floor_z + 36.0];
        bed_sz = [inner_w * 0.86, b_len * 0.90];
    } else if st == "sedan" {
        let t_y0 = y_rear;
        let t_y1 = cab_y0 + 60.0;
        m.add(hw::bevel_box("trunk_deck", m_body, [0.0, (t_y0 + t_y1) * 0.5, (sill_z + 180.0 + rear_top_z) * 0.5], inner_w + 20.0, t_y1 - t_y0, rear_top_z - sill_z - 180.0, 10.0));
        bed_site_c = [0.0, (t_y0 + t_y1) * 0.5, rear_top_z];
        bed_sz = [inner_w * 0.86, (t_y1 - t_y0) * 0.86];
    } else {
        // Enclosed cargo van solid upper side panels behind the B-pillars + roof ribs
        let vp_y0 = y_rear + 48.0;
        let vp_y1 = cowl_y - 780.0;
        let vp_l = vp_y1 - vp_y0;
        let vp_mid = (vp_y0 + vp_y1) * 0.5;
        let vp_h = roof_z - belt_z - 24.0;
        let vp_b = [[-b_hw, vp_y0], [b_hw, vp_y0], [b_hw, vp_y1], [-b_hw, vp_y1]];
        let vp_t = [[-t_hw, vp_y0 + 20.0], [t_hw, vp_y0 + 20.0], [t_hw, vp_y1 - 20.0], [-t_hw, vp_y1 - 20.0]];
        m.add(loft("van_cargo_shell", m_body, [[vp_b, belt_z - 10.0], [vp_t, roof_z - 40.0]]));
        if dl >= 1 {
            for k in 0..4 {
                let ry_r = gh_y0 + 360.0 + k.to_float() * ((gh_y1 - gh_y0 - 650.0) / 3.0);
                m.add(hw::bevel_box(`van_rib_${k}`, m_body, [0.0, ry_r, roof_z + 16.0], t_hw * 1.84, 58.0, 32.0, 4.0));
            }
        }
        bed_site_c = [0.0, (gh_y0 + gh_y1) * 0.5, roof_z];
        bed_sz = [t_hw * 1.7, (gh_y1 - gh_y0) * 0.8];
    }

    // Export 4 wheel_hub axle ports
    let p_off = track_hw + 12.0;
    m.port("wheel_fl", [-p_off, fy, axle_z], [-1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: 240.0, gender: "female", radius: 125.0 });
    m.port("wheel_fr", [p_off, fy, axle_z], [1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: 240.0, gender: "female", radius: 125.0 });
    m.port("wheel_rl", [-p_off, ry, axle_z], [-1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: 240.0, gender: "female", radius: 125.0 });
    m.port("wheel_rr", [p_off, ry, axle_z], [1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: 240.0, gender: "female", radius: 125.0 });

    if with_wheels {
        let w_st = if st == "pickup" { "offroad" } else { "street" };
        let wh = gen("vehicle_wheel", #{ diameter: wheel_d, width: 245.0, style: w_st, brake_rotor: false });
        let wh_l = wh.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 180.0);
        m.snap("w_fl", wh_l, "hub", "wheel_fl");
        m.snap("w_fr", wh, "hub", "wheel_fr");
        m.snap("w_rl", wh_l, "hub", "wheel_rl");
        m.snap("w_rr", wh, "hub", "wheel_rr");
    }

    m.site("bed", [0.0, 0.0, 1.0], bed_site_c, bed_sz);
    m.site("roof_rack", [0.0, 0.0, 1.0], [0.0, (gh_y0 + gh_y1) * 0.5, roof_z], [t_hw * 1.7, (gh_y1 - gh_y0) * 0.85]);
    m.site("front_bumper", [0.0, 1.0, 0.0], [0.0, y_front + 132.0, fb_z], [W * 0.96, 178.0]);
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [W, L]);
    m.report("vehicle_chassis", #{ style: st, length: L, width: W, axle_z: axle_z, track_half_w: track_hw, wheelbase_f: fy, wheelbase_r: ry });
    m
}
