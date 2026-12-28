// Forged workshop and survival hand tools: hammer, wrench, axe, crowbar, shovel, or pickaxe.
// Lies flat on Z >= 0 along +Y, exposing grip (hand_grip) and hang (peg_hook) Ports plus bounds-derived base Site.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a forged workshop or survival hand tool (hammer, wrench, axe, crowbar, shovel, or pickaxe) with ergonomic handle and grip/hang ports",
       fits: #{ kind: "tool", min: [28, 200, 18], max: [280, 1420, 140], styles: ["industrial", "old works"], ports: ["grip", "hang"] },
       units: "mm",
       fields: #{
           style: "hammer, wrench, axe, crowbar, shovel, or pickaxe (hammer)",
           length: "total length in mm, 0 for ergonomic default or 200 to 1400 (0)",
           paint: "optional handle paint/material override",
           trim: "optional steel head paint override"
       },
       places: #{ base: "resting contact site at lowest Z derived from finished geometry" },
       example: #{ style: "hammer", length: 0 } }
}

fn oval_ring(rx, ry, sides) {
    let pts = [];
    for i in 0..sides {
        let a = 2.0 * PI() * i.to_float() / sides.to_float();
        pts.push([rx * a.cos(), ry * a.sin()]);
    }
    pts
}

fn chamfer_rect(hw, hh, ch) {
    let c = n::lo(ch, n::lo(hw, hh) * 0.45);
    if c <= 0.1 {
        return [[-hw, -hh], [hw, -hh], [hw, hh], [-hw, hh]];
    }
    [
        [-hw + c, -hh], [hw - c, -hh], [hw, -hh + c], [hw, hh - c],
        [hw - c, hh], [-hw + c, hh], [-hw, hh - c], [-hw, -hh + c]
    ]
}

fn star_12_poly(r_out, r_in) {
    let pts = [];
    for i in 0..24 {
        let a = 2.0 * PI() * i.to_float() / 24.0;
        let r = if i % 2 == 0 { r_out } else { r_in };
        pts.push([r * a.cos(), r * a.sin()]);
    }
    pts
}

fn eye_socket_cutter(nm, m, hy, hz, rx, ry, half_len, sides) {
    let y0 = hy - half_len - 3.0;
    let y1 = hy;
    let y2 = hy + half_len + 3.0;
    loft_frames(nm, m, [
        [[0.0, y0, hz], [0.0, 1.0, 0.0], oval_ring(rx + 0.15, ry + 0.15, sides)],
        [[0.0, y1, hz], [0.0, 1.0, 0.0], oval_ring(rx - 0.15, ry - 0.15, sides)],
        [[0.0, y2, hz], [0.0, 1.0, 0.0], oval_ring(rx - 0.30, ry - 0.30, sides)]
    ], true)
}

fn make(s) {
    n::fields(s, ["style", "length", "paint", "trim"]);
    let st = n::opt(s, "style", "hammer");
    let raw_l = n::opt(s, "length", 0.0);
    if st != "hammer" && st != "wrench" && st != "axe" && st != "crowbar" && st != "shovel" && st != "pickaxe" {
        throw `style must be hammer, wrench, axe, crowbar, shovel, or pickaxe; not ${st}`;
    }
    if raw_l != 0.0 && (raw_l < 200.0 || raw_l > 1400.0) {
        throw `length must be 0 or 200..1400 mm, not ${raw_l}`;
    }
    let dl = detail_level();
    let m_wood = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Tool_Hickory", [0.54, 0.34, 0.17], 0.0, 0.46, "sealed_hardwood") };
    let m_endgrain = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Tool_EndGrain", [0.14, 0.08, 0.04], 0.0, 0.78, "sealed_hardwood") };
    let m_forged = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { mat("M_Forged_Steel", [0.16, 0.165, 0.175], 0.88, 0.56, "forged_steel") };
    let m_ground = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { mat("M_Ground_Steel", [0.58, 0.59, 0.61], 0.96, 0.24, "ground_steel") };
    let m_wedge = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { mat("M_Wedge_Steel", [0.11, 0.115, 0.125], 0.90, 0.42, "forged_steel") };
    let segs = if dl >= 2 { 16 } else if dl == 1 { 12 } else { 8 };
    let m = model();

    let L = if raw_l > 0.0 { raw_l } else if st == "hammer" { 340.0 } else if st == "wrench" { 260.0 } else if st == "axe" { 680.0 } else if st == "crowbar" { 600.0 } else if st == "shovel" { 1120.0 } else { 860.0 };
    let z0 = 20.0;
    let grip_pt = [0.0, L * 0.24, z0];
    let hang_pt = [0.0, L * 0.88, z0];

    if st == "hammer" {
        let hz = 16.5;
        let hy = L - 20.5; // eye center; cheek Y=[hy-19, hy+19], wedge tip reaches Y=L exact
        let tenon_rx = 13.5;
        let tenon_ry = 9.5;
        let tenon_len = 38.0;
        let handle_y0 = 5.0;
        let h_len = hy + 19.0 - handle_y0; // handle top sits at hy + 19.0

        // 1) Ergonomic hardwood handle (skipping undersized built-in wedge h_parts[1]) + smooth tangent-blended butt dome + end-grain cap + seated hammer_handle_wedge
        let h_parts = hw::ergonomic_handle("hammer_handle", m_wood, [0.0, handle_y0, hz], [0.0, 1.0, 0.0], h_len, 17.0, 12.2, tenon_rx + 0.45, tenon_ry + 0.45, tenon_len, m_forged);
        m.add(h_parts[0]);
        let butt_segs = segs;
        m.add(loft_frames("hammer_butt_dome", m_wood, [
            [[0.0, 0.0, hz], [0.0, 1.0, 0.0], oval_ring(4.2, 3.0, butt_segs)],
            [[0.0, 1.5, hz], [0.0, 1.0, 0.0], oval_ring(8.6, 6.2, butt_segs)],
            [[0.0, 4.0, hz], [0.0, 1.0, 0.0], oval_ring(12.6, 9.1, butt_segs)],
            [[0.0, 7.5, hz], [0.0, 1.0, 0.0], oval_ring(15.8, 11.4, butt_segs)],
            [[0.0, 12.0, hz], [0.0, 1.0, 0.0], oval_ring(17.7, 12.7, butt_segs)],
            [[0.0, 16.7, hz], [0.0, 1.0, 0.0], oval_ring(18.22, 13.07, butt_segs)],
            [[0.0, 24.0, hz], [0.0, 1.0, 0.0], oval_ring(17.92, 12.90, butt_segs)],
            [[0.0, 32.0, hz], [0.0, 1.0, 0.0], oval_ring(17.45, 12.65, butt_segs)],
            [[0.0, 36.0, hz], [0.0, 1.0, 0.0], oval_ring(16.80, 12.20, butt_segs)]
        ], true));
        // Distinct dark end-grain wood face seated tightly against steel eye wall (0.25 mm proud of handle tenon top)
        m.add(loft_frames("tenon_endgrain", m_endgrain, [
            [[0.0, hy + 17.5, hz], [0.0, 1.0, 0.0], oval_ring(tenon_rx - 0.05, tenon_ry + 0.10, butt_segs)],
            [[0.0, hy + 19.25, hz], [0.0, 1.0, 0.0], oval_ring(tenon_rx - 0.05, tenon_ry + 0.10, butt_segs)]
        ], true));
        // Single full-span tapered steel wedge seated firmly into steel eye wall along ±Z (Z = ±9.45 vs eye top ±9.22)
        m.add(loft_frames("hammer_handle_wedge", m_wedge, [
            [[0.0, hy + 2.0, hz], [0.0, 1.0, 0.0], [[-1.7, -9.45], [1.7, -9.45], [1.7, 9.45], [-1.7, 9.45]]],
            [[0.0, hy + 20.5, hz], [0.0, 1.0, 0.0], [[-4.2, -9.45], [4.2, -9.45], [4.2, 9.45], [-4.2, 9.45]]]
        ], true));

        // 2) Continuous forged steel head: cheek + eye collar + octagonal/cylindrical poll neck + curved V-slot claw
        let cheek_poly = fillet_poly([[-21.0, hy - 19.0], [22.0, hy - 19.0], [22.0, hy + 19.0], [-21.0, hy + 19.0]], 7.5, if dl >= 2 { 4 } else { 2 });
        let head_cheek = extrude_beveled("head_cheek", m_forged, cheek_poly, 31.0, 3.0).moved([0.0, 0.0, hz - 15.5]);
        let poll_neck = lathe("poll_neck", m_forged, [15.0, hy, hz], [1.0, 0.0, 0.0], [
            [0.0, 0.0], [14.5, 0.0], [13.8, 10.0], [11.8, 22.0], [15.5, 36.0], [16.5, 48.0], [0.0, 48.0]
        ], if dl >= 2 { 18 } else if dl == 1 { 12 } else { 8 });

        // Curved, tapered forged claw blank (-X side) tapering smoothly into ground chisel tips
        let claw_forged = loft_frames("claw_forged", m_forged, [
            [[-14.0, hy, hz], [-1.0, 0.0, 0.0], chamfer_rect(11.0, 15.0, 2.5)],
            [[-28.0, hy - 1.5, hz], [-0.99, -0.14, 0.0], chamfer_rect(9.0, 14.5, 2.0)],
            [[-42.0, hy - 5.5, hz], [-0.95, -0.32, 0.0], chamfer_rect(7.0, 13.8, 1.6)],
            [[-54.0, hy - 12.5, hz], [-0.87, -0.50, 0.0], chamfer_rect(4.8, 12.8, 1.1)],
            [[-63.0, hy - 20.5, hz], [-0.74, -0.67, 0.0], chamfer_rect(2.8, 12.0, 0.65)],
            [[-67.5, hy - 25.8, hz], [-0.67, -0.74, 0.0], chamfer_rect(1.9, 11.3, 0.45)]
        ], true);
        let claw_tips = loft_frames("claw_tips", m_ground, [
            [[-64.0, hy - 21.5, hz], [-0.72, -0.69, 0.0], chamfer_rect(2.1, 11.4, 0.50)],
            [[-68.0, hy - 26.4, hz], [-0.66, -0.75, 0.0], chamfer_rect(1.85, 11.2, 0.45)],
            [[-72.0, hy - 32.0, hz], [-0.62, -0.78, 0.0], chamfer_rect(1.1, 10.6, 0.28)]
        ], true);

        // Tapered V-slot cutter narrowing toward the eye and widening toward the chisel tips
        let v_slot = loft_frames("claw_v_slot", m_forged, [
            [[-32.0, hy - 2.4, hz], [-0.98, -0.20, 0.0], chamfer_rect(18.0, 0.65, 0.0)],
            [[-42.0, hy - 5.5, hz], [-0.95, -0.32, 0.0], chamfer_rect(18.0, 1.40, 0.0)],
            [[-54.0, hy - 12.5, hz], [-0.87, -0.50, 0.0], chamfer_rect(18.0, 2.40, 0.0)],
            [[-64.0, hy - 21.5, hz], [-0.72, -0.69, 0.0], chamfer_rect(18.0, 3.40, 0.0)],
            [[-68.5, hy - 27.0, hz], [-0.66, -0.75, 0.0], chamfer_rect(18.0, 3.78, 0.0)],
            [[-77.0, hy - 38.5, hz], [-0.62, -0.78, 0.0], chamfer_rect(18.0, 4.40, 0.0)]
        ], true);
        // Offset V-slot cutter for claw_tips (>= 0.25 mm wider in overlap) so cut slot faces are never coplanar with claw_forged
        let v_slot_tips = loft_frames("claw_v_slot_tips", m_ground, [
            [[-63.5, hy - 21.0, hz], [-0.72, -0.69, 0.0], chamfer_rect(18.0, 3.65, 0.0)],
            [[-68.5, hy - 27.0, hz], [-0.66, -0.75, 0.0], chamfer_rect(18.0, 4.05, 0.0)],
            [[-77.0, hy - 38.5, hz], [-0.62, -0.78, 0.0], chamfer_rect(18.0, 4.40, 0.0)]
        ], true);

        // Cut real tapered eye socket + V-slot out of unified forged head
        let eye_cut = eye_socket_cutter("eye_cut", m_forged, hy, hz, tenon_rx, tenon_ry, 19.0, segs);
        let head_solid = join([head_cheek, poll_neck, claw_forged]);
        m.add(cut(head_solid, [eye_cut, v_slot]));
        m.add(cut(claw_tips, [v_slot_tips]));

        // Ground steel striking face cap
        m.add(lathe("poll_face", m_ground, [62.0, hy, hz], [1.0, 0.0, 0.0], [
            [0.0, 0.0], [16.5, 0.0], [16.5, 4.5], [14.8, 6.5], [0.0, 6.5]
        ], if dl >= 2 { 20 } else if dl == 1 { 14 } else { 8 }));

        grip_pt = [0.0, L * 0.28, hz];
        // Physically valid hang point in open cradle pocket under poll neck (outside wood & steel)
        hang_pt = [28.0, hy - 28.0, hz];
    } else if st == "wrench" {
        let wz = 8.0;
        let hw_b = n::lo(L * 0.055, 16.0);
        let shank_len = L * 0.72;
        let shank_blank = hw::bevel_box("wrench_shank", m_forged, [0.0, L * 0.5, wz], hw_b * 1.9, shank_len, 11.0, 2.0);
        if dl >= 1 {
            // Real recessed I-beam shank panels cut into both top and bottom faces
            let rec_top = hw::bevel_box("shank_rec_t", m_forged, [0.0, L * 0.5, wz + 5.2], hw_b * 0.92, shank_len * 0.74, 4.2, 0.8);
            let rec_bot = hw::bevel_box("shank_rec_b", m_forged, [0.0, L * 0.5, wz - 5.2], hw_b * 0.92, shank_len * 0.74, 4.2, 0.8);
            m.add(cut(shank_blank, [rec_top, rec_bot]));
        } else {
            m.add(shank_blank);
        }
        // Open-end C-jaw at +Y
        let jw = hw_b * 2.1;
        let jaw = [
            [-jw * 0.9, 0.0], [jw * 0.9, 0.0], [jw * 1.15, jw * 1.1],
            [jw * 0.65, jw * 1.7], [jw * 0.35, jw * 1.45], [jw * 0.42, jw * 0.65],
            [-jw * 0.42, jw * 0.65], [-jw * 0.35, jw * 1.45], [-jw * 0.65, jw * 1.7],
            [-jw * 1.15, jw * 1.1]
        ];
        m.add(extrude_beveled("open_jaw", m_ground, jaw, 14.0, 1.5).moved([0.0, L * 0.80, wz - 7.0]));

        // Closed ring box-end at -Y with real cut 12-point (or hex at draft) internal bore
        let ro = jw * 0.95;
        let ri = ro * 0.58;
        let box_boss = n::drum("box_end", m_ground, [0.0, L * 0.12, wz - 8.0], [0.0, 0.0, 1.0], ro, 0.0, 16.0, if dl >= 2 { 24 } else { 12 });
        let bore_cut = if dl >= 1 {
            extrude("bore_12pt", m_ground, star_12_poly(ri * 1.06, ri * 0.92), 20.0).moved([0.0, L * 0.12, wz - 10.0])
        } else {
            rod("bore_hex", m_ground, [0.0, L * 0.12, wz - 10.0], [0.0, L * 0.12, wz + 10.0], ri, 6)
        };
        m.add(cut(box_boss, [bore_cut]));
        grip_pt = [0.0, L * 0.48, wz];
        hang_pt = [0.0, L * 0.12, wz];
    } else if st == "axe" {
        let az = 18.0;
        let hy = L - 64.0;
        let eye_rx = 22.0;
        let eye_ry = 11.5;
        let eye_len = 56.0;
        let a_parts = hw::ergonomic_handle("axe_helve", m_wood, [0.0, 0.0, az], [0.0, 1.0, 0.0], hy + 28.0, 22.0, 13.5, eye_rx + 0.45, eye_ry + 0.45, eye_len, m_forged);
        m.add(a_parts[0]);
        m.add(loft_frames("axe_helve_wedge", m_wedge, [
            [[0.0, hy + 4.0, az], [0.0, 1.0, 0.0], [[-2.0, -11.4], [2.0, -11.4], [2.0, 11.4], [-2.0, 11.4]]],
            [[0.0, hy + 29.4, az], [0.0, 1.0, 0.0], [[-5.2, -11.4], [5.2, -11.4], [5.2, 11.4], [-5.2, 11.4]]]
        ], true));

        // Forged axe head body with real cut tapered eye socket + ground cutting bit
        let blade_body = loft_frames("axe_head", m_forged, [
            [[-30.0, hy, az], [1.0, 0.0, 0.0], [[-28.0, -18.0], [28.0, -18.0], [28.0, 18.0], [-28.0, 18.0]]],
            [[26.0, hy, az], [1.0, 0.0, 0.0], [[-32.0, -16.0], [32.0, -16.0], [32.0, 16.0], [-32.0, 16.0]]],
            [[96.0, hy, az], [1.0, 0.0, 0.0], [[-58.0, -11.0], [54.0, -11.0], [54.0, 11.0], [-58.0, 11.0]]],
            [[124.0, hy, az], [1.0, 0.0, 0.0], [[-65.0, -7.0], [60.0, -7.0], [60.0, 7.0], [-65.0, 7.0]]]
        ], true);
        let eye_cut = eye_socket_cutter("axe_eye_cut", m_forged, hy, az, eye_rx, eye_ry, 29.0, segs);
        m.add(cut(blade_body, [eye_cut]));

        m.add(loft_frames("axe_edge", m_ground, [
            [[120.0, hy, az], [1.0, 0.0, 0.0], [[-64.0, -7.5], [59.0, -7.5], [59.0, 7.5], [-64.0, 7.5]]],
            [[148.0, hy, az], [1.0, 0.0, 0.0], [[-72.0, -1.6], [64.0, -1.6], [64.0, 1.6], [-72.0, 1.6]]]
        ], true));

        grip_pt = [0.0, L * 0.25, az];
        hang_pt = [42.0, hy - 58.0, az];
    } else if st == "crowbar" {
        let cz = 10.4;
        let hex_r = 12.0;
        let sec = oval_ring(hex_r, hex_r, 6);
        let path = [
            [0.0, 0.0, cz],
            [0.0, L * 0.78, cz],
            [24.0, L * 0.90, cz],
            [68.0, L * 0.94, cz],
            [86.0, L * 0.85, cz]
        ];
        m.add(profile_sweep("crowbar_shaft", m_forged, sec, path, false));
        // Flat pry chisel tip at Y = 0
        m.add(loft_frames("pry_tip", m_ground, [
            [[0.0, 4.0, cz], [0.0, -1.0, 0.0], chamfer_rect(12.0, 10.0, 1.5)],
            [[0.0, -34.0, cz], [0.0, -1.0, 0.0], chamfer_rect(16.0, 2.2, 0.5)]
        ], true));
        // Ground gooseneck nail-puller tip with V-notch at end of hook
        let gn_tip = loft_frames("gooseneck_tip", m_ground, [
            [[84.0, L * 0.86, cz], [0.58, -0.81, 0.0], chamfer_rect(12.0, 9.5, 1.2)],
            [[98.0, L * 0.78, cz], [0.58, -0.81, 0.0], chamfer_rect(15.0, 2.0, 0.4)]
        ], true);
        if dl >= 1 {
            let vcut = loft_frames("gn_vslot", m_ground, [
                [[90.0, L * 0.82, cz], [0.58, -0.81, 0.0], chamfer_rect(12.0, 1.2, 0.0)],
                [[102.0, L * 0.75, cz], [0.58, -0.81, 0.0], chamfer_rect(12.0, 3.6, 0.0)]
            ], true);
            m.add(cut(gn_tip, [vcut]));
        } else {
            m.add(gn_tip);
        }
        grip_pt = [0.0, L * 0.40, cz];
        hang_pt = [42.0, L * 0.83, cz];
    } else if st == "shovel" {
        let sz = 26.0;
        m.add(rod("shovel_shaft", m_wood, [0.0, 110.0, sz], [0.0, L * 0.76, sz], 17.5, segs));
        // D-grip handle at Y = 0..120
        m.add(hw::bevel_box("d_grip_base", m_forged, [0.0, 110.0, sz], 44.0, 36.0, 34.0, 4.0));
        for gx in [-1.0, 1.0] {
            m.add(rod(`d_arm_${gx}`, m_wood, [gx * 16.0, 108.0, sz], [gx * 52.0, 16.0, sz], 12.0, if dl >= 2 { 12 } else { 8 }));
        }
        m.add(rod("d_crossbar", m_wood, [-58.0, 16.0, sz], [58.0, 16.0, sz], 14.0, if dl >= 2 { 14 } else { 10 }));

        // Steel socket ferrule + rolled top shoulder step + true curved dished steel blade via curved_shell
        m.add(rod("socket", m_forged, [0.0, L * 0.70, sz], [0.0, L * 0.83, sz - 5.0], 21.0, segs));
        let dish_steps = if dl >= 2 { 12 } else if dl == 1 { 8 } else { 5 };
        let dish_arc = [];
        let bw = 104.0;
        for k in 0..=dish_steps {
            let u = -1.0 + 2.0 * k.to_float() / dish_steps.to_float();
            let x = u * bw;
            let y = -22.0 * u * u;
            dish_arc.push([x, y]);
        }
        let blade_len = L * 0.25;
        let blade_y0 = L * 0.75;
        // curved_shell extrudes +Z; turning -90 X maps (x, y, z) -> (x, z, -y) so concave opens upward (+Z)
        let blade_raw = curved_shell("shovel_blade", m_ground, dish_arc, blade_len, 2.8, 0.0, dish_steps)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
            .moved([0.0, blade_y0, sz - 18.0]);

        // Tapered spade point cut cleanly on both front corners
        let trim_l = hw::bevel_box("spade_trim_l", m_ground, [0.0, 0.0, 0.0], 140.0, 180.0, 80.0, 0.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], -36.0)
            .moved([-92.0, blade_y0 + blade_len * 0.92, sz - 6.0]);
        let trim_r = hw::bevel_box("spade_trim_r", m_ground, [0.0, 0.0, 0.0], 140.0, 180.0, 80.0, 0.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 36.0)
            .moved([92.0, blade_y0 + blade_len * 0.92, sz - 6.0]);
        m.add(cut(blade_raw, [trim_l, trim_r]));

        // Rolled top foot-step flange bar at blade top edge
        if dl >= 1 {
            for sx in [-1.0, 1.0] {
                m.add(hw::bevel_box(`foot_step_${sx.round().to_int()}`, m_forged, [sx * 58.0, blade_y0 + 6.0, sz + 2.0], 68.0, 16.0, 8.0, 1.5));
            }
        }
        grip_pt = [0.0, 16.0, sz];
        hang_pt = [0.0, 58.0, sz];
    } else {
        // pickaxe
        let pz = 23.0;
        let hy = L - 33.0;
        let eye_rx = 22.0;
        let eye_ry = 14.5;
        let eye_len = 62.0;
        let p_parts = hw::ergonomic_handle("pick_haft", m_wood, [0.0, 0.0, pz], [0.0, 1.0, 0.0], hy + 31.0, 22.0, 15.0, eye_rx + 0.45, eye_ry + 0.45, eye_len, m_forged);
        m.add(p_parts[0]);
        m.add(loft_frames("pick_haft_wedge", m_wedge, [
            [[0.0, hy + 6.0, pz], [0.0, 1.0, 0.0], [[-2.2, -14.4], [2.2, -14.4], [2.2, 14.4], [-2.2, 14.4]]],
            [[0.0, hy + 32.5, pz], [0.0, 1.0, 0.0], [[-5.6, -14.4], [5.6, -14.4], [5.6, 14.4], [-5.6, 14.4]]]
        ], true));

        let eye_poly = fillet_poly([[-34.0, hy - 31.0], [34.0, hy - 31.0], [34.0, hy + 31.0], [-34.0, hy + 31.0]], 11.0, if dl >= 2 { 4 } else { 2 });
        let pick_eye = extrude_beveled("pick_eye", m_forged, eye_poly, 46.0, 5.0).moved([0.0, 0.0, pz - 23.0]);
        let pick_spike = loft_frames("pick_spike", m_forged, [
            [[-30.0, hy, pz], [-1.0, 0.0, 0.0], chamfer_rect(18.0, 14.0, 3.0)],
            [[-205.0, hy - 20.0, pz], [-1.0, 0.0, 0.0], chamfer_rect(6.5, 5.5, 1.2)]
        ], true);
        let pick_adze = loft_frames("pick_adze", m_forged, [
            [[30.0, hy, pz], [1.0, 0.0, 0.0], chamfer_rect(18.0, 14.0, 3.0)],
            [[195.0, hy - 16.0, pz], [1.0, 0.0, 0.0], chamfer_rect(34.0, 5.0, 1.0)]
        ], true);

        let eye_cut = eye_socket_cutter("pick_eye_cut", m_forged, hy, pz, eye_rx, eye_ry, 33.0, segs);
        let pick_solid = join([pick_eye, pick_spike, pick_adze]);
        m.add(cut(pick_solid, [eye_cut]));

        // Ground hardened spike tip & adze cutting bit
        m.add(loft_frames("spike_tip", m_ground, [
            [[-200.0, hy - 19.5, pz], [-1.0, 0.0, 0.0], chamfer_rect(7.0, 6.0, 1.2)],
            [[-228.0, hy - 22.5, pz], [-1.0, 0.0, 0.0], chamfer_rect(3.0, 2.5, 0.5)]
        ], true));
        m.add(loft_frames("adze_bit", m_ground, [
            [[190.0, hy - 15.5, pz], [1.0, 0.0, 0.0], chamfer_rect(34.5, 5.4, 1.0)],
            [[218.0, hy - 18.0, pz], [1.0, 0.0, 0.0], chamfer_rect(38.0, 2.0, 0.4)]
        ], true));

        grip_pt = [0.0, L * 0.32, pz];
        hang_pt = [42.0, hy - 44.0, pz];
    }

    // Derive base Site and reported length directly from finished geometry bounds
    let b = bounds_of(m);
    let span_x = b[1][0] - b[0][0];
    let span_y = b[1][1] - b[0][1];
    let mid_x = (b[0][0] + b[1][0]) * 0.5;
    let mid_y = (b[0][1] + b[1][1]) * 0.5;
    let rep_len = (span_y * 10.0).round() / 10.0;

    m.port("grip", grip_pt, [0.0, 0.0, 1.0], #{ kind: "hand_grip", size: 32.0, gender: "male", radius: 16.0 });
    m.port("hang", hang_pt, [0.0, 0.0, 1.0], #{ kind: "peg_hook", size: 42.0, gender: "female", radius: 18.0 });
    m.site("base", [0.0, 0.0, -1.0], [mid_x, mid_y, b[0][2]], [span_x, span_y]);
    m.report("hand_tool", #{ style: st, length: rep_len });
    m
}
