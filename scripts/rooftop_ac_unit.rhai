// Commercial louvered rooftop HVAC condenser unit on steel curb rails with anti-vibration pads, closed upper plenum walls,
// beveled overhanging top deck, recessed service door, flanged brass stub valves, and composed Wave 0 sub-assemblies:
// `louver_bank` (front/back), `axial_fan` (bell-mouth top shroud + airfoil impeller), `electrical_box` (disconnect switch).
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "archetype",
       makes: "a commercial rooftop HVAC condenser unit on steel curb rails composed from louver_bank, axial_fan and electrical_box sub-assemblies",
       fits: #{ kind: "hvac", min: [700, 600, 550], max: [2200, 1600, 1300], styles: ["industrial", "old works"], ports: ["suction", "liquid", "power"], swings: true },
       moves: "the top condenser fan impeller(s) spin about +Z",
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

    let paint_nm = n::opt(s, "paint", "galv");
    let trim_nm = n::opt(s, "trim", "steel");
    let mp = n::paint(paint_nm);
    let mt = n::paint(trim_nm);
    let cu = n::copper();
    let ir = n::iron();
    let bs = n::bright();
    let dl = detail_level();

    let rail_h = 74.0;
    let pad_h = if dl >= 1 { 12.0 } else { 0.0 };
    let body_h = h - rail_h - 32.0;
    let body_z0 = rail_h;
    let body_z1 = body_z0 + body_h;
    let m = model();

    // ---- 1. Twin steel curb mounting rails + anti-vibration rubber isolator pads & end anchor bolts
    let ry = d * 0.36;
    let rail_l = if dl >= 1 {
        hw::bevel_box("curb_rail_f", mt, [0.0, -ry, (rail_h - pad_h) / 2.0], w + 80.0, 76.0, rail_h - pad_h, 2.5)
    } else {
        n::crate("curb_rail_f", mt, [0.0, -ry, rail_h / 2.0], w + 80.0, 76.0, rail_h)
    };
    m.add(rail_l);
    m.add(rail_l.mirrored([0.0, 1.0, 0.0]).named("curb_rail_b"));
    if dl >= 1 {
        for gx in [-1.0, 1.0] {
            for gy in [-1.0, 1.0] {
                m.add(n::crate(`iso_pad_${gx}_${gy}`, n::rubber(), [gx * (w * 0.38), gy * ry, rail_h - pad_h / 2.0], 110.0, 74.0, pad_h + 4.0));
                m.add(hw::bolt_washer(`rail_bolt_${gx}_${gy}`, bs, [gx * (w / 2.0 + 22.0), gy * ry, rail_h - pad_h], [0.0, 0.0, 1.0], 14.0, 7.0));
            }
        }
    }

    // ---- 2. Main cabinet core + CLOSED upper plenum perimeter collar (no side-panel gap!) + corner steel posts
    let top_t = 32.0;
    let plenum_d = 96.0;
    let cw = w - 12.0;
    let cd = d - 12.0;
    m.add(n::crate("cabinet_base", mp, [0.0, 0.0, body_z0 + (body_h - plenum_d) / 2.0], cw, cd, body_h - plenum_d));
    // Hollow extruded plenum wall framing the recessed dark coil floor all the way up to `body_z1`
    let p_wall_t = 44.0;
    let p_outer = arch::rect2(0.0, 0.0, cw, cd);
    let p_inner = arch::rect2(0.0, 0.0, cw - 2.0 * p_wall_t, cd - 2.0 * p_wall_t);
    m.add(extrude("plenum_wall", mp, p_outer, [p_inner], plenum_d + 4.0).moved([0.0, 0.0, body_z1 - plenum_d - 2.0]));
    m.add(n::crate("plenum_floor", ir, [0.0, 0.0, body_z1 - plenum_d + 8.0], cw - 12.0, cd - 12.0, 16.0));
    for gx in [-1.0, 1.0] {
        for gy in [-1.0, 1.0] {
            m.add(n::crate(`corner_post_${gx}_${gy}`, mt, [gx * (w / 2.0 - 22.0), gy * (d / 2.0 - 22.0), body_z0 + body_h / 2.0], 44.0, 44.0, body_h));
        }
    }

    // Recessed access service door & grab handle on blank -X end wall
    if dl >= 1 {
        let dw = n::lo(cd * 0.62, 520.0);
        let dh = n::lo(body_h - 140.0, 560.0);
        if dh >= 220.0 {
            let dz = body_z0 + body_h * 0.50;
            m.add(hw::bevel_box("svc_door", mp, [-w / 2.0 - 1.0, 0.0, dz], 14.0, dw, dh, 2.5));
            m.add(tube("svc_handle", ir, [[-w / 2.0 - 7.0, dw * 0.34, dz - 52.0], [-w / 2.0 - 28.0, dw * 0.34, dz - 52.0], [-w / 2.0 - 28.0, dw * 0.34, dz + 52.0], [-w / 2.0 - 7.0, dw * 0.34, dz + 52.0]], 5.5, 8));
            for gy in [-1.0, 1.0] {
                m.add(hw::bolt_washer(`svc_latch_${gy}`, bs, [-w / 2.0 - 8.0, dw * 0.36, dz + gy * (dh * 0.30)], [-1.0, 0.0, 0.0], 12.0, 5.0));
            }
        }
    }

    // ---- 3. Side louver banks composed via `louver_bank` on front (-Y) and back (+Y) Sites
    let lz0 = body_z0 + 58.0;
    let lz1 = body_z1 - 58.0;
    let lw_span = w - 140.0;
    let lh_span = lz1 - lz0;
    let lzc = (lz0 + lz1) / 2.0;
    if lh_span >= 200.0 && lw_span >= 300.0 {
        m.site("louver_front", [0.0, -1.0, 0.0], [0.0, -d / 2.0 + 6.0, lzc], [lw_span, lh_span]);
        m.site("louver_back", [0.0, 1.0, 0.0], [0.0, d / 2.0 - 6.0, lzc], [lw_span, lh_span]);
        let lb = gen("louver_bank", #{ size: [lw_span, lh_span], depth: 30.0, angle: 24.0, framed: false, paint: trim_nm, trim: trim_nm });
        m.on_site("louvers_f", lb, "louver_front", #{ sink: 4.0 });
        m.on_site("louvers_b", lb, "louver_back", #{ sink: 4.0 });
    }

    // ---- 4. Beveled overhanging top panel with circular fan cutout hole(s) + composed `axial_fan` sub-assembly
    let fan_r = if fans == 1 {
        n::lo(w, d) * 0.34
    } else {
        n::lo(w * 0.21, d * 0.34)
    };
    let hole_steps = if dl >= 2 { 36 } else if dl == 1 { 24 } else { std::circle_sides(fan_r) };
    let fxs = if fans == 1 { [0.0] } else { [-w * 0.24, w * 0.24] };
    let top_outer = arch::rect2(0.0, 0.0, w + 24.0, d + 24.0);
    let holes = [];
    for fx in fxs { holes.push(std::circle_poly(fx, 0.0, fan_r, hole_steps)); }
    if dl >= 1 {
        m.add(extrude_beveled("top_deck", mp, top_outer, holes, top_t, 3.0).moved([0.0, 0.0, body_z1]));
        for gx in [-1.0, 1.0] {
            for gy in [-1.0, 1.0] {
                m.add(hw::bolt_washer(`deck_bolt_${gx}_${gy}`, bs, [gx * (w / 2.0 - 12.0), gy * (d / 2.0 - 12.0), body_z1 + top_t], [0.0, 0.0, 1.0], 13.0, 6.0));
            }
        }
    } else {
        m.add(extrude("top_deck", mp, top_outer, holes, top_t).moved([0.0, 0.0, body_z1]));
    }

    let shroud_h = 56.0;
    let fan_z = body_z1 + top_t - 4.0;
    let plenum_top = body_z1 - plenum_d + 16.0;
    // Matches `axial_fan`'s hub_z0 (10.0 at detail >= 1 and sh >= 48, else 2.0)
    let hub_z0 = if dl >= 1 { 10.0 } else { 2.0 };
    let hub_drop = (fan_z - plenum_top) + hub_z0;
    let fi = 0;
    for fx in fxs {
        fi += 1;
        let sn = `top_fan_${fi}`;
        m.site(sn, [0.0, 0.0, 1.0], [fx, 0.0, fan_z], [2.0 * fan_r, 2.0 * fan_r]);
        let fan = gen("axial_fan", #{
            radius: fan_r,
            shroud_h: shroud_h,
            blades: 5,
            angle: ang,
            guard: true,
            hub_drop: n::hi(0.0, n::lo(180.0, hub_drop)),
            paint: trim_nm,
            trim: "iron"
        });
        m.on_site(`fan_${fi}`, fan, sn);
    }

    // ---- 5. Side electrical disconnect box composed via `electrical_box` + copper stubs with rubber grommets & brass valves
    let ex = w / 2.0;
    let ebox_y = -d * 0.20;
    let ebox_z = body_z0 + body_h * 0.62;
    let ebox_h = n::lo(195.0, n::hi(120.0, body_h * 0.42));
    m.site("disconnect_mount", [1.0, 0.0, 0.0], [ex - 6.0, ebox_y, ebox_z], [160.0, ebox_h]);
    let dbox = gen("electrical_box", #{ size: [150.0, ebox_h, 68.0], style: "disconnect", lever: true, glands: "bottom", paint: trim_nm, trim: "bright" });
    m.on_site("disconnect", dbox, "disconnect_mount", #{ sink: 4.0 });

    let sz_pipe = body_z0 + 135.0;
    m.add(rod("stub_suction", cu, [ex - 14.0, d * 0.16, sz_pipe], [ex + 115.0, d * 0.16, sz_pipe], 18.0, if dl >= 2 { 20 } else { 10 }));
    m.add(rod("stub_liquid", cu, [ex - 14.0, d * 0.28, sz_pipe], [ex + 115.0, d * 0.28, sz_pipe], 11.0, if dl >= 2 { 20 } else { 10 }));
    if dl >= 1 {
        // Wall grommets + hex service valve collars on the copper stubs
        m.add(rod("grommet_s", n::rubber(), [ex - 8.0, d * 0.16, sz_pipe], [ex + 12.0, d * 0.16, sz_pipe], 28.0, 14));
        m.add(rod("grommet_l", n::rubber(), [ex - 8.0, d * 0.28, sz_pipe], [ex + 12.0, d * 0.28, sz_pipe], 20.0, 14));
        m.add(rod("svc_nut_s", n::brass(), [ex + 32.0, d * 0.16, sz_pipe], [ex + 54.0, d * 0.16, sz_pipe], 24.0, 6));
        m.add(rod("svc_nut_l", n::brass(), [ex + 32.0, d * 0.28, sz_pipe], [ex + 54.0, d * 0.28, sz_pipe], 16.0, 6));
    }

    m.port("suction", [ex + 115.0, d * 0.16, sz_pipe], [1.0, 0.0, 0.0], #{ kind: "pipe", size: 32.0, gender: "male", radius: 18.0 });
    m.port("liquid", [ex + 115.0, d * 0.28, sz_pipe], [1.0, 0.0, 0.0], #{ kind: "pipe", size: 20.0, gender: "male", radius: 11.0 });
    let dp = m.port_info("disconnect.conduit_bottom");
    m.port("power", dp.pos, dp.dir, #{ kind: "conduit", size: 25.0, gender: "female", radius: 12.5 });
    m.report("ac_unit", #{ width: w, depth: d, height: h, fans: fans, detail: dl });
    m
}
