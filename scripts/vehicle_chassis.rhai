// Modular vehicle ladder frame and faceted body shell (pickup, van, sedan, or trailer).
// Faces +Y centered at X = 0; exposes wheel_hub axle Ports and cargo/armor Sites.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a faceted low-poly pickup, van, sedan, or trailer chassis and body shell with wheel_hub axle ports and cargo sites",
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
    let m_glass = mat("M_Veh_Glass", [0.10, 0.14, 0.18], 0.15, 0.10, "glass");
    let m_hl = glow("M_Veh_Headlight", [1.0, 0.94, 0.78], 3.2);
    let m_tl = glow("M_Veh_Taillight", [0.96, 0.12, 0.08], 2.8);
    let m = model();

    let wheel_d = axle_z * 2.0;
    let track_hw = W * 0.44;
    let rail_hw = W * 0.25;
    let frame_z = axle_z + 170.0;
    let sill_z = frame_z + 65.0;
    let fy = L * 0.30;
    let ry = -L * 0.30;

    // ---- 1. Ladder frame rails + crossmembers + solid axle(s) + hub flanges
    let frame_y0 = if st == "trailer" { -L * 0.44 } else { -L * 0.46 };
    let frame_y1 = if st == "trailer" { L * 0.36 } else { L * 0.47 };
    for sx in [-rail_hw, rail_hw] {
        m.add(hw::bevel_box(`frame_rail_${sx.round().to_int()}`, m_frame, [sx, (frame_y0 + frame_y1) * 0.5, frame_z], 90.0, frame_y1 - frame_y0, 130.0, 5.0));
    }
    for cy in [frame_y0 + 180.0, 0.0, frame_y1 - 180.0] {
        m.add(n::crate(`xmem_${cy.round().to_int()}`, m_frame, [0.0, cy, frame_z], rail_hw * 2.0, 88.0, 100.0));
    }
    let axle_ys = if st == "trailer" { [0.0] } else { [fy, ry] };
    for ay in axle_ys {
        m.add(rod(`axle_${ay.round().to_int()}`, m_frame, [-track_hw, ay, axle_z], [track_hw, ay, axle_z], 38.0, if dl >= 2 { 14 } else { 8 }));
        if st != "trailer" {
            m.add(n::drum(`diff_${ay.round().to_int()}`, m_frame, [0.0, ay - 30.0, axle_z], [0.0, 1.0, 0.0], 115.0, -70.0, 140.0, 10));
        }
        for sx in [-1.0, 1.0] {
            m.add(n::drum(`hub_flange_${ay.round().to_int()}_${sx}`, n::bright(), [sx * track_hw, ay, axle_z], [sx, 0.0, 0.0], 125.0, -28.0, 14.0, if dl >= 2 { 16 } else { 10 }));
            if dl >= 1 {
                m.add(n::crate(`spring_${ay.round().to_int()}_${sx}`, m_frame, [sx * rail_hw, ay, (axle_z + frame_z) * 0.5], 76.0, 540.0, frame_z - axle_z + 24.0));
            }
        }
    }

    if st == "trailer" {
        // Flatbed deck + A-frame tow tongue + corner stake pockets + taillights
        let deck_z = sill_z + 40.0;
        let deck_l = L * 0.80;
        m.add(hw::bevel_box("trailer_deck", n::wood(), [0.0, -L * 0.04, deck_z], W, deck_l, 72.0, 5.0));
        m.add(hw::bevel_box("trailer_lip_f", m_frame, [0.0, -L * 0.04 + deck_l * 0.5, deck_z + 110.0], W, 42.0, 260.0, 4.0));
        for sx in [-1.0, 1.0] {
            m.add(rod(`tongue_${sx}`, m_frame, [sx * rail_hw, frame_y1 - 240.0, frame_z], [0.0, L * 0.52, frame_z], 40.0, 8));
            m.add(hw::bevel_box(`fender_${sx}`, m_frame, [sx * (W * 0.44), 0.0, axle_z + wheel_d * 0.56], W * 0.16, wheel_d * 1.18, 42.0, 4.0));
            m.add(n::crate(`tl_${sx}`, m_tl, [sx * (W * 0.36), -L * 0.44 - 6.0, deck_z - 12.0], 160.0, 18.0, 72.0));
        }
        m.add(n::drum("coupler_ball", n::bright(), [0.0, L * 0.52, frame_z + 28.0], [0.0, 0.0, 1.0], 34.0, -28.0, 34.0, 10));
        m.port("wheel_l", [-track_hw - 12.0, 0.0, axle_z], [-1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: 220.0, gender: "female", radius: 120.0 });
        m.port("wheel_r", [track_hw + 12.0, 0.0, axle_z], [1.0, 0.0, 0.0], #{ kind: "wheel_hub", size: 220.0, gender: "female", radius: 120.0 });
        m.site("bed", [0.0, 0.0, 1.0], [0.0, -L * 0.04, deck_z + 36.0], [W * 0.94, deck_l * 0.94]);
        m.site("roof_rack", [0.0, 0.0, 1.0], [0.0, -L * 0.04, deck_z + 36.0], [W * 0.9, deck_l * 0.8]);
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

    // ---- 2. Faceted body shell for pickup / van / sedan (raised cleanly above wheel arches)
    let belt_z = sill_z + (if st == "sedan" { 510.0 } else { 610.0 });
    let hood_y1 = L * 0.48;
    let cowl_y = if st == "van" { L * 0.34 } else { L * 0.16 };
    let cab_y0 = if st == "van" { -L * 0.46 } else if st == "sedan" { -L * 0.24 } else { -L * 0.06 };
    let roof_z = belt_z + (if st == "van" { 1080.0 } else if st == "sedan" { 560.0 } else { 660.0 });
    let cab_hw = W * 0.48;
    let body_z = sill_z + (belt_z - sill_z) * 0.5;
    let lower_h = belt_z - sill_z;

    // Front steel bumper + tow hooks + grille + headlights
    m.add(hw::bevel_box("front_bumper", m_frame, [0.0, hood_y1 + 52.0, sill_z + 110.0], W * 1.02, 160.0, 190.0, 12.0));
    m.add(hw::bevel_box("rear_bumper", m_frame, [0.0, -L * 0.48 - 44.0, sill_z + 110.0], W * 1.01, 130.0, 165.0, 10.0));
    m.add(hw::bevel_box("front_grille", m_frame, [0.0, hood_y1 + 12.0, body_z + 40.0], W * 0.56, 36.0, lower_h * 0.54, 6.0));
    for sx in [-1.0, 1.0] {
        m.add(n::crate(`headlight_${sx}`, m_hl, [sx * W * 0.36, hood_y1 + 18.0, body_z + 60.0], 240.0, 26.0, 130.0));
        m.add(n::crate(`taillight_${sx}`, m_tl, [sx * W * 0.42, -L * 0.48 - 10.0, body_z + 80.0], 110.0, 24.0, 220.0));
    }

    // Center raised floor tub between wheel arches + hood bonnet
    m.add(hw::bevel_box("center_tub", m_body, [0.0, (cowl_y + hood_y1) * 0.5, belt_z - 120.0], W * 0.96, hood_y1 - cowl_y, 260.0, 14.0));
    // Sculpted cab lower waist + arched rocker sills
    let waist_l = if st == "van" { cab_y0 } else { cab_y0 };
    m.add(hw::bevel_box("cab_lower", m_body, [0.0, (waist_l + cowl_y) * 0.5, belt_z - 220.0], W, cowl_y - waist_l, 460.0, 12.0));
    // Inner core bridge spanning between front & rear axle lines inside wheel wells
    m.add(n::crate("chassis_pan", m_frame, [0.0, 0.0, frame_z + 90.0], W * 0.58, L * 0.92, 160.0));

    // Cab greenhouse (tapered loft from beltline to roof)
    let gh_y1 = if st == "van" { cowl_y - 110.0 } else { cowl_y - 260.0 };
    let gh_y0 = if st == "van" { cab_y0 + 30.0 } else if st == "sedan" { cab_y0 + 180.0 } else { cab_y0 + 40.0 };
    let hw_b = cab_hw * 0.98;
    let hw_t = cab_hw * 0.86;
    let bot_ring = [[-hw_b, belt_z - 20.0], [hw_b, belt_z - 20.0], [hw_b, belt_z + 20.0], [-hw_b, belt_z + 20.0]];
    // Build loft_frames along +Z directly with 2 rectangular rings for crisp faceted greenhouse
    let b_pts = [[-hw_b, cab_y0], [hw_b, cab_y0], [hw_b, cowl_y], [-hw_b, cowl_y]];
    let t_pts = [[-hw_t, gh_y0], [hw_t, gh_y0], [hw_t, gh_y1], [-hw_t, gh_y1]];
    m.add(loft("cab_greenhouse", m_body, [[b_pts, belt_z - 25.0], [t_pts, roof_z]]));
    // Windshield & side glass recessed slightly outside greenhouse planes as crisp tinted panels
    let ws_c = [0.0, (cowl_y + gh_y1) * 0.5 + 14.0, (belt_z + roof_z) * 0.5];
    let ws_ang = ((cowl_y - gh_y1) / (roof_z - belt_z)).atan() * 180.0 / PI();
    let dy_ws = cowl_y - gh_y1;
    let dz_ws = roof_z - belt_z;
    let ws_h = (dy_ws * dy_ws + dz_ws * dz_ws).sqrt() * 0.82;
    m.add(n::crate("windshield", m_glass, ws_c, hw_t * 1.82, 24.0, ws_h).turned(ws_c, [1.0, 0.0, 0.0], ws_ang));
    for sx in [-1.0, 1.0] {
        let sg_y = if st == "van" { cowl_y - 390.0 } else { (gh_y0 + gh_y1) * 0.5 };
        let sg_l = if st == "van" { 620.0 } else { (gh_y1 - gh_y0) * 0.86 };
        let lean = ((hw_b - hw_t) / (roof_z - belt_z)).atan() * 180.0 / PI();
        let sg_c = [sx * (hw_b + hw_t) * 0.5, sg_y, (belt_z + roof_z) * 0.5];
        m.add(n::crate(`side_glass_${sx}`, m_glass, sg_c, 22.0, sg_l, (roof_z - belt_z) * 0.72).turned(sg_c, [0.0, 1.0, 0.0], -sx * lean));
        if dl >= 1 {
            // Side mirror & door handle
            m.add(hw::bevel_box(`mirror_${sx}`, m_frame, [sx * (cab_hw + 82.0), cowl_y - 180.0, belt_z + 145.0], 96.0, 74.0, 128.0, 6.0));
            m.add(rod(`mirror_arm_${sx}`, m_frame, [sx * (cab_hw - 10.0), cowl_y - 180.0, belt_z + 120.0], [sx * (cab_hw + 55.0), cowl_y - 180.0, belt_z + 120.0], 14.0, 6));
            m.add(hw::bevel_box(`handle_${sx}`, m_frame, [sx * (W * 0.5 + 10.0), cowl_y - 680.0, belt_z - 120.0], 24.0, 140.0, 32.0, 4.0));
        }
    }

    // Rear body module
    let bed_z = sill_z + 340.0;
    let bed_site_c = [0.0, -L * 0.27, bed_z];
    let bed_sz = [W * 0.86, L * 0.40];
    if st == "pickup" {
        let b_y0 = -L * 0.48;
        let b_y1 = cab_y0 + 18.0;
        let b_len = b_y1 - b_y0;
        let b_mid = (b_y0 + b_y1) * 0.5;
        // Hollow pickup bed walls + floor + tailgate
        m.add(hw::bevel_box("bed_floor", m_body, [0.0, b_mid, sill_z + 250.0], W * 0.90, b_len, 90.0, 6.0));
        for sx in [-1.0, 1.0] {
            m.add(hw::bevel_box(`bed_side_${sx}`, m_body, [sx * (W * 0.46), b_mid, belt_z - 80.0], 140.0, b_len, 320.0, 10.0));
            if dl >= 1 {
                m.add(hw::bevel_box(`flare_f_${sx}`, m_frame, [sx * (W * 0.48), fy, axle_z + wheel_d * 0.50], 120.0, wheel_d * 1.12, 62.0, 6.0));
                m.add(hw::bevel_box(`flare_r_${sx}`, m_frame, [sx * (W * 0.48), ry, axle_z + wheel_d * 0.50], 120.0, wheel_d * 1.12, 62.0, 6.0));
            }
        }
        m.add(hw::bevel_box("tailgate", m_body, [0.0, b_y0 + 42.0, belt_z - 90.0], W * 0.92, 86.0, 320.0, 8.0));
        bed_site_c = [0.0, b_mid, sill_z + 295.0];
        bed_sz = [W * 0.80, b_len * 0.92];
    } else if st == "sedan" {
        let t_y0 = -L * 0.48;
        let t_y1 = cab_y0 + 60.0;
        m.add(hw::bevel_box("trunk_box", m_body, [0.0, (t_y0 + t_y1) * 0.5, belt_z - 120.0], W * 0.98, t_y1 - t_y0, 280.0, 12.0));
        bed_site_c = [0.0, (t_y0 + t_y1) * 0.5, belt_z + 20.0];
        bed_sz = [W * 0.86, (t_y1 - t_y0) * 0.86];
    } else {
        // van roof ribbed ribs
        if dl >= 1 {
            for k in 0..4 {
                let ry_r = cab_y0 + 360.0 + k.to_float() * ((cowl_y - cab_y0 - 650.0) / 3.0);
                m.add(hw::bevel_box(`van_rib_${k}`, m_body, [0.0, ry_r, roof_z + 18.0], hw_t * 1.88, 60.0, 34.0, 4.0));
            }
        }
        bed_site_c = [0.0, (gh_y0 + gh_y1) * 0.5, roof_z];
        bed_sz = [hw_t * 1.7, (gh_y1 - gh_y0) * 0.8];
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
    m.site("roof_rack", [0.0, 0.0, 1.0], [0.0, (gh_y0 + gh_y1) * 0.5, roof_z], [hw_t * 1.7, (gh_y1 - gh_y0) * 0.85]);
    m.site("front_bumper", [0.0, 1.0, 0.0], [0.0, hood_y1 + 132.0, sill_z + 110.0], [W * 0.96, 180.0]);
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [W, L]);
    m.report("vehicle_chassis", #{ style: st, length: L, width: W, axle_z: axle_z, track_half_w: track_hw, wheelbase_f: fy, wheelbase_r: ry });
    m
}
