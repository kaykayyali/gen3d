// Forged workshop and survival hand tools: hammer, wrench, axe, crowbar, shovel, or pickaxe.
// Lies flat on Z >= 0 along +Y, exposing grip (hand_grip) and hang (peg_hook) Ports plus base Site.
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
       places: #{ base: "resting contact site at Z = 0" },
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
    let m_wood = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { mat("M_Tool_Hickory", [0.56, 0.39, 0.22], 0.0, 0.62, "wood") };
    let m_steel = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::bright() };
    let m_dark = n::steel();
    let segs = if dl >= 2 { 16 } else if dl == 1 { 12 } else { 8 };
    let m = model();

    let L = if raw_l > 0.0 { raw_l } else if st == "hammer" { 340.0 } else if st == "wrench" { 260.0 } else if st == "axe" { 680.0 } else if st == "crowbar" { 600.0 } else if st == "shovel" { 1120.0 } else { 860.0 };
    let z0 = 20.0;
    let grip_pt = [0.0, L * 0.24, z0];
    let hang_pt = [0.0, L * 0.88, z0];

    if st == "hammer" {
        let hz = 18.0;
        let hy = L - 28.0;
        let rings = [
            [[0.0, 0.0, hz], [0.0, 1.0, 0.0], oval_ring(19.0, 13.0, segs)],
            [[0.0, L * 0.25, hz], [0.0, 1.0, 0.0], oval_ring(17.0, 12.0, segs)],
            [[0.0, L * 0.65, hz], [0.0, 1.0, 0.0], oval_ring(14.5, 11.0, segs)],
            [[0.0, L - 10.0, hz], [0.0, 1.0, 0.0], oval_ring(16.0, 12.0, segs)]
        ];
        m.add(loft_frames("hammer_handle", m_wood, rings, true));
        // Forged eye collar + striking poll/face + curved split V-claw
        m.add(hw::bevel_box("head_eye", m_steel, [0.0, hy, hz], 38.0, 34.0, 30.0, 4.0));
        m.add(lathe("poll_face", m_steel, [16.0, hy, hz], [1.0, 0.0, 0.0], [
            [0.0, 0.0], [15.0, 0.0], [13.0, 26.0], [18.0, 42.0], [18.0, 56.0], [15.0, 60.0], [0.0, 60.0]
        ], if dl >= 2 { 16 } else { 8 }));
        // Split curved claw extending toward -X
        let claw_p = [[-14.0, -14.0], [-42.0, -10.0], [-68.0, 10.0], [-58.0, 16.0], [-36.0, 2.0], [-14.0, 12.0]];
        for gz in [-10.0, 2.0] {
            m.add(extrude_beveled(`claw_${gz.round().to_int()}`, m_steel, claw_p, 8.0, 1.5).moved([0.0, hy, hz + gz]));
        }
        grip_pt = [0.0, L * 0.28, hz];
        hang_pt = [0.0, hy, hz];
    } else if st == "wrench" {
        let wz = 8.0;
        let hw_b = n::lo(L * 0.055, 16.0);
        m.add(hw::bevel_box("wrench_shank", m_steel, [0.0, L * 0.5, wz], hw_b * 1.9, L * 0.72, 11.0, 2.0));
        if dl >= 1 {
            m.add(hw::bevel_box("shank_recess", m_dark, [0.0, L * 0.5, wz + 5.5], hw_b * 0.9, L * 0.52, 4.0, 1.0));
        }
        // Open-end C-jaw at +Y
        let jw = hw_b * 2.1;
        let jaw = [
            [-jw * 0.9, 0.0], [jw * 0.9, 0.0], [jw * 1.15, jw * 1.1],
            [jw * 0.65, jw * 1.7], [jw * 0.35, jw * 1.45], [jw * 0.42, jw * 0.65],
            [-jw * 0.42, jw * 0.65], [-jw * 0.35, jw * 1.45], [-jw * 0.65, jw * 1.7],
            [-jw * 1.15, jw * 1.1]
        ];
        m.add(extrude_beveled("open_jaw", m_steel, jaw, 14.0, 1.5).moved([0.0, L * 0.80, wz - 7.0]));
        // Closed ring box-end at -Y
        let ro = jw * 0.95;
        let ri = ro * 0.58;
        m.add(n::band("box_end", m_steel, [0.0, L * 0.12, wz - 8.0], [0.0, 0.0, 1.0], ri, ro, 0.0, 16.0, if dl >= 2 { 24 } else { 12 }));
        grip_pt = [0.0, L * 0.48, wz];
        hang_pt = [0.0, L * 0.12, wz];
    } else if st == "axe" {
        let az = 18.0;
        let rings = [
            [[-16.0, 0.0, az], [0.0, 1.0, 0.0], oval_ring(26.0, 14.0, segs)],
            [[0.0, L * 0.25, az], [0.0, 1.0, 0.0], oval_ring(20.0, 13.0, segs)],
            [[10.0, L * 0.58, az], [0.0, 1.0, 0.0], oval_ring(19.0, 12.5, segs)],
            [[0.0, L - 22.0, az], [0.0, 1.0, 0.0], oval_ring(22.0, 13.5, segs)]
        ];
        m.add(loft_frames("axe_helve", m_wood, rings, true));
        // Flared wedge blade forged from steel
        let hy = L - 64.0;
        let blade_rings = [
            [[-28.0, hy, az], [1.0, 0.0, 0.0], [[-30.0, -18.0], [30.0, -18.0], [30.0, 18.0], [-30.0, 18.0]]],
            [[26.0, hy, az], [1.0, 0.0, 0.0], [[-34.0, -16.0], [34.0, -16.0], [34.0, 16.0], [-34.0, 16.0]]],
            [[96.0, hy, az], [1.0, 0.0, 0.0], [[-62.0, -11.0], [56.0, -11.0], [56.0, 11.0], [-62.0, 11.0]]],
            [[144.0, hy, az], [1.0, 0.0, 0.0], [[-72.0, -3.5], [64.0, -3.5], [64.0, 3.5], [-72.0, 3.5]]]
        ];
        m.add(loft_frames("axe_head", m_dark, blade_rings, true));
        if dl >= 1 {
            m.add(hw::bevel_box("axe_cheek_edge", m_steel, [132.0, hy, az], 28.0, 130.0, 11.0, 2.0));
        }
        grip_pt = [0.0, L * 0.25, az];
        hang_pt = [0.0, hy, az];
    } else if st == "crowbar" {
        let cz = 12.0;
        let hex_r = 12.0;
        let sec = oval_ring(hex_r, hex_r, 6);
        let path = [
            [0.0, 0.0, cz],
            [0.0, L * 0.78, cz],
            [24.0, L * 0.90, cz],
            [68.0, L * 0.94, cz],
            [86.0, L * 0.85, cz]
        ];
        m.add(profile_sweep("crowbar_shaft", m_dark, sec, path, false));
        // Flat pry chisel tip at Y = 0
        m.add(loft_frames("pry_tip", m_steel, [
            [[0.0, 4.0, cz], [0.0, -1.0, 0.0], [[-12.0, -10.0], [12.0, -10.0], [12.0, 10.0], [-12.0, 10.0]]],
            [[0.0, -34.0, cz], [0.0, -1.0, 0.0], [[-16.0, -4.0], [16.0, -4.0], [16.0, 4.0], [-16.0, 4.0]]]
        ], true));
        grip_pt = [0.0, L * 0.40, cz];
        hang_pt = [68.0, L * 0.90, cz];
    } else if st == "shovel" {
        let sz = 22.0;
        m.add(rod("shovel_shaft", m_wood, [0.0, 110.0, sz], [0.0, L * 0.74, sz], 17.5, segs));
        // D-grip handle at Y = 0..120
        m.add(hw::bevel_box("d_grip_base", m_dark, [0.0, 110.0, sz], 44.0, 36.0, 34.0, 4.0));
        for gx in [-1.0, 1.0] {
            m.add(rod(`d_arm_${gx}`, m_wood, [gx * 16.0, 108.0, sz], [gx * 52.0, 16.0, sz], 12.0, 8));
        }
        m.add(rod("d_crossbar", m_wood, [-58.0, 16.0, sz], [58.0, 16.0, sz], 14.0, 10));
        // Steel socket ferrule + dished shovel blade
        m.add(rod("socket", m_dark, [0.0, L * 0.70, sz], [0.0, L * 0.80, sz - 6.0], 22.0, segs));
        m.add(loft_frames("shovel_blade", m_steel, [
            [[0.0, L * 0.78, sz - 8.0], [0.0, 1.0, 0.0], [[-88.0, -8.0], [88.0, -8.0], [96.0, 12.0], [-96.0, 12.0]]],
            [[0.0, L * 0.92, sz - 12.0], [0.0, 1.0, 0.0], [[-102.0, -10.0], [102.0, -10.0], [108.0, 8.0], [-108.0, 8.0]]],
            [[0.0, L, sz - 12.0], [0.0, 1.0, 0.0], [[-42.0, -5.0], [42.0, -5.0], [42.0, 4.0], [-42.0, 4.0]]]
        ], true));
        grip_pt = [0.0, 16.0, sz];
        hang_pt = [0.0, L * 0.78, sz];
    } else {
        // pickaxe
        let pz = 23.0;
        m.add(loft_frames("pick_haft", m_wood, [
            [[0.0, 0.0, pz], [0.0, 1.0, 0.0], oval_ring(21.0, 14.0, segs)],
            [[0.0, L * 0.50, pz], [0.0, 1.0, 0.0], oval_ring(23.0, 16.0, segs)],
            [[0.0, L - 16.0, pz], [0.0, 1.0, 0.0], oval_ring(26.0, 18.0, segs)]
        ], true));
        let hy = L - 58.0;
        m.add(hw::bevel_box("pick_eye", m_dark, [0.0, hy, pz], 68.0, 56.0, 46.0, 6.0));
        // Pointed pick spike (-X) + mattock adze blade (+X)
        m.add(loft_frames("pick_spike", m_steel, [
            [[-30.0, hy, pz], [-1.0, 0.0, 0.0], [[-18.0, -14.0], [18.0, -14.0], [18.0, 14.0], [-18.0, 14.0]]],
            [[-225.0, hy - 22.0, pz], [-1.0, 0.0, 0.0], [[-6.0, -5.0], [6.0, -5.0], [6.0, 5.0], [-6.0, 5.0]]]
        ], true));
        m.add(loft_frames("pick_adze", m_steel, [
            [[30.0, hy, pz], [1.0, 0.0, 0.0], [[-18.0, -14.0], [18.0, -14.0], [18.0, 14.0], [-18.0, 14.0]]],
            [[215.0, hy - 18.0, pz], [1.0, 0.0, 0.0], [[-38.0, -4.0], [38.0, -4.0], [38.0, 4.0], [-38.0, 4.0]]]
        ], true));
        grip_pt = [0.0, L * 0.32, pz];
        hang_pt = [0.0, hy, pz];
    }

    m.port("grip", grip_pt, [0.0, 0.0, 1.0], #{ kind: "hand_grip", size: 32.0, gender: "male", radius: 16.0 });
    m.port("hang", hang_pt, [0.0, 0.0, 1.0], #{ kind: "peg_hook", size: 42.0, gender: "female", radius: 18.0 });
    m.site("base", [0.0, 0.0, -1.0], [0.0, L * 0.5, 0.0], [90.0, L]);
    m.report("hand_tool", #{ style: st, length: L });
    m
}
