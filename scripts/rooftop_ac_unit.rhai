// Commercial louvered rooftop HVAC condenser unit on twin steel curb rails, with recessed circular top fan shroud(s)
// (K1 extrude with circular hole), rotating pitched impeller blades (MOTION_0_turn), concentric wire guard rings,
// side electrical disconnect box, and copper refrigerant stub ports.
import "_works" as n;
import "_arch" as arch;

fn help() {
    #{ makes: "a commercial rooftop HVAC condenser unit on steel curb rails with louvered sides, recessed top fan shroud(s), rotating impeller blades, wire guard rings and copper line ports",
       fits: #{ kind: "hvac", min: [700, 600, 550], max: [2200, 1600, 1300], styles: ["industrial", "old works"], ports: ["suction", "liquid", "power"], swings: true },
       moves: "the top condenser fan impeller spins about +Z",
       units: "mm",
       fields: #{
           box: "[width X, depth Y, height Z] in mm ([1150, 950, 820])",
           fans: "1 or 2 top fan shrouds (1)",
           angle: "impeller rotation angle in degrees, 0 to 360 (0)",
           paint: "paint of the main sheet-metal cabinet (galv)",
           trim: "paint of curb rails, shroud, corner posts and disconnect box (steel)",
           seed: "not used"
       },
       example: #{ box: [1150, 950, 820], fans: 1, angle: 25, paint: "galv", trim: "steel" } }
}

fn circle_poly(cx, cy, r, steps) {
    let pts = [];
    for i in 0..steps {
        let a = 2.0 * PI() * i.to_float() / steps.to_float();
        pts.push([cx + r * a.cos(), cy + r * a.sin()]);
    }
    pts
}

fn make(s) {
    n::fields(s, ["box", "fans", "angle", "paint", "trim"]);
    let b = if s.contains("box") && s.box != () { s.box.map(|x| num(x)) } else { [1150.0, 950.0, 820.0] };
    if b.len() != 3 { throw `box must be [width, depth, height] in mm, not ${b}`; }
    let w = b[0]; let d = b[1]; let h = b[2];
    if w < 700.0 || w > 2200.0 || d < 600.0 || d > 1600.0 || h < 550.0 || h > 1300.0 {
        throw `rooftop_ac_unit expects box 700..2200 x 600..1600 x 550..1300 mm, not ${b}`;
    }
    let fans = n::opt(s, "fans", 1.0).round().to_int();
    if fans != 1 && fans != 2 { throw `fans must be 1 or 2, not ${fans}`; }
    let ang = n::opt(s, "angle", 0.0);

    let mp = n::paint(n::opt(s, "paint", "galv"));
    let mt = n::paint(n::opt(s, "trim", "steel"));
    let cu = n::copper();
    let ir = n::iron();
    let bs = n::bright();

    let rail_h = 74.0;
    let body_h = h - rail_h - 32.0;
    let body_z0 = rail_h;
    let body_z1 = body_z0 + body_h;
    let m = model();
    let fixed = [];

    // ---- 1. Twin steel curb mounting rails with end bolt tabs (Z = 0..rail_h)
    let ry = d * 0.36;
    let rail_l = n::crate("curb_rail_f", mt, [0.0, -ry, rail_h / 2.0], w + 80.0, 76.0, rail_h);
    fixed.push(rail_l);
    fixed.push(rail_l.mirrored([0.0, 1.0, 0.0]).named("curb_rail_b"));

    // ---- 2. Main cabinet core + corner steel channel posts (mirrored) + recessed dark coil floor below impeller
    let top_t = 32.0;
    let plenum_d = 96.0;
    fixed.push(n::crate("cabinet_base", mp, [0.0, 0.0, body_z0 + (body_h - plenum_d) / 2.0], w - 12.0, d - 12.0, body_h - plenum_d));
    // Recessed dark coil plenum walls around perimeter & floor (fan hub sits 18 mm above plenum floor, zero collision!)
    fixed.push(n::crate("plenum_floor", ir, [0.0, 0.0, body_z1 - plenum_d + 8.0], w - 24.0, d - 24.0, 16.0));
    // Corner trim posts
    for gx in [-1.0, 1.0] {
        for gy in [-1.0, 1.0] {
            fixed.push(n::crate(`corner_post_${gx}_${gy}`, mt, [gx * (w / 2.0 - 22.0), gy * (d / 2.0 - 22.0), body_z0 + body_h / 2.0], 44.0, 44.0, body_h));
        }
    }

    // ---- 3. Side louver banks on front (-Y) and back (+Y) faces (style-aware density)
    let n_louv = switch art_style() {
        "cartoony" => 5,
        "styled" => 7,
        _ => 10
    };
    let lz0 = body_z0 + 82.0;
    let lz1 = body_z1 - 80.0;
    let lw_span = w - 140.0;
    if lz1 > lz0 + 80.0 {
        for i in 0..n_louv {
            let lz = lz0 + (lz1 - lz0) * i.to_float() / (n_louv - 1).to_float();
            // Seat inner edge 4 mm into cabinet face so louvers are strictly attached in strict scene checks
            let slat = n::crate(`louver_f_${i}`, mt, [0.0, -d / 2.0 - 4.0, lz], lw_span, 30.0, 18.0)
                .turned([0.0, -d / 2.0, lz], [1.0, 0.0, 0.0], 24.0);
            fixed.push(slat);
            fixed.push(slat.mirrored([0.0, 1.0, 0.0]).named(`louver_b_${i}`));
        }
    }

    // ---- 4. Top panel extruded with circular fan cutout hole(s) (K1!), shroud collar, wire guard & rotating impeller
    let hole_steps = if art_style() == "cartoony" { 12 } else if art_style() == "styled" { 16 } else { 24 };
    let fan_r = if fans == 1 {
        n::lo(w, d) * 0.34
    } else {
        n::lo(w * 0.21, d * 0.34)
    };
    let fxs = if fans == 1 { [0.0] } else { [-w * 0.24, w * 0.24] };
    let top_outer = arch::rect2(0.0, 0.0, w + 16.0, d + 16.0);
    let holes = [];
    for fx in fxs { holes.push(circle_poly(fx, 0.0, fan_r, hole_steps)); }
    fixed.push(extrude("top_deck", mp, top_outer, holes, top_t).moved([0.0, 0.0, body_z1]));

    let mv = [];
    let fi = 0;
    for fx in fxs {
        fi += 1;
        // Raised steel shroud ring framing the circular cutout
        let shroud_h = 56.0;
        fixed.push(n::band(`fan_shroud_${fi}`, mt, [fx, 0.0, body_z1 + top_t - 4.0], [0.0, 0.0, 1.0], fan_r - 2.0, fan_r + 22.0, 0.0, shroud_h, hole_steps));
        // Concentric wire guard rings sitting at the top rim of the shroud (clear of pitched blades for every fan radius)
        let gz = body_z1 + top_t + shroud_h - 6.0;
        for frac in [0.42, 0.72, 0.96] {
            let rg = fan_r * frac;
            let pts = [];
            for k in 0..hole_steps {
                let a = 2.0 * PI() * k.to_float() / hole_steps.to_float();
                pts.push([fx + rg * a.cos(), rg * a.sin(), gz]);
            }
            fixed.push(loop_tube(`guard_ring_${fi}_${frac}`, ir, pts, 4.5, 6));
        }
        // Two crossed guard support wires anchored onto the shroud collar
        fixed.push(rod(`guard_bar_x_${fi}`, ir, [fx - fan_r - 12.0, 0.0, gz], [fx + fan_r + 12.0, 0.0, gz], 5.0, 6));
        fixed.push(rod(`guard_bar_y_${fi}`, ir, [fx, -fan_r - 12.0, gz], [fx, fan_r + 12.0, gz], 5.0, 6));

        // Rotating impeller assembly (sits cleanly inside top_deck hole & raised shroud, clear of plenum floor, shroud & guard).
        // Each blade uses `mt` and embeds its root across the full hub center so CSG/scene contact checks see a solid rotor.
        let fz = body_z1 + 10.0;
        let hub_r = n::hi(36.0, fan_r * 0.24);
        let hub = rod(`fan_hub_${fi}`, ir, [fx, 0.0, fz - 22.0], [fx, 0.0, fz + 22.0], hub_r, 12);
        mv.push(hub);
        // Short center shaft dropping from hub underside into the plenum floor (flush at fz - 22 so zero overlap, zero gap!)
        fixed.push(rod(`fan_mount_shaft_${fi}`, ir, [fx, 0.0, body_z1 - plenum_d + 10.0], [fx, 0.0, fz - 22.0], 14.0, 8));
        let n_blades = 5;
        // Extend blade root `-14 mm` past hub center so even the rotated corners stay embedded inside `fan_hub`
        for bi in 0..n_blades {
            let a = ang + 360.0 * bi.to_float() / n_blades.to_float();
            let r_out = fan_r - 34.0;
            let bl = n::crate(`fan_blade_${fi}_${bi}`, mt, [fx + r_out * 0.5 - 7.0, 0.0, fz + 4.0], r_out + 14.0, n::lo(76.0, fan_r * 0.24), 10.0)
                .turned([fx, 0.0, fz + 4.0], [1.0, 0.0, 0.0], 14.0)
                .turned([fx, 0.0, fz + 4.0], [0.0, 0.0, 1.0], a);
            mv.push(bl);
        }
    }

    // ---- 5. Side electrical disconnect box & dual copper refrigerant line stubs (+X end)
    let ex = w / 2.0;
    fixed.push(n::cast("disconnect_box", mt, [ex + 22.0, -d * 0.20, body_z0 + body_h * 0.62], 68.0, 150.0, 195.0, 5.0));
    fixed.push(rod("disconnect_lever", ir, [ex + 54.0, -d * 0.20, body_z0 + body_h * 0.64], [ex + 82.0, -d * 0.20, body_z0 + body_h * 0.64 + 36.0], 7.0, 6));
    let sz_pipe = body_z0 + 135.0;
    fixed.push(rod("stub_suction", cu, [ex - 14.0, d * 0.16, sz_pipe], [ex + 115.0, d * 0.16, sz_pipe], 18.0, 10));
    fixed.push(rod("stub_liquid", cu, [ex - 14.0, d * 0.28, sz_pipe], [ex + 115.0, d * 0.28, sz_pipe], 11.0, 10));

    m.add(fixed);
    m.add(mv);
    if fans == 1 {
        m.turns(mv, [0.0, 0.0, body_z1 + 8.0], [0.0, 0.0, 1.0], 0.0, 360.0);
    }
    m.port("suction", [ex + 115.0, d * 0.16, sz_pipe], [1.0, 0.0, 0.0], #{ kind: "pipe", size: 32.0, gender: "male", radius: 18.0 });
    m.port("liquid", [ex + 115.0, d * 0.28, sz_pipe], [1.0, 0.0, 0.0], #{ kind: "pipe", size: 20.0, gender: "male", radius: 11.0 });
    m.port("power", [ex + 22.0, -d * 0.20, body_z0 + body_h * 0.62 - 97.5], [0.0, 0.0, -1.0], #{ kind: "conduit", size: 25.0, gender: "female", radius: 12.5 });
    m.report("ac_unit", #{ width: w, depth: d, height: h, fans: fans });
    m
}
