// Commercial louvered rooftop HVAC condenser unit on twin steel curb rails, composing Wave 0 reusable sub-assemblies:
// `louver_bank` (front/back intake grilles), `axial_fan` (recessed top shroud + rotating impeller + guard),
// and `electrical_box` (side disconnect switch with conduit port).
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;

fn help() {
    #{ makes: "a commercial rooftop HVAC condenser unit on steel curb rails composed from louver_bank, axial_fan and electrical_box sub-assemblies",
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

    let rail_h = 74.0;
    let body_h = h - rail_h - 32.0;
    let body_z0 = rail_h;
    let body_z1 = body_z0 + body_h;
    let m = model();

    // ---- 1. Twin steel curb mounting rails (Z = 0..rail_h)
    let ry = d * 0.36;
    let rail_l = n::crate("curb_rail_f", mt, [0.0, -ry, rail_h / 2.0], w + 80.0, 76.0, rail_h);
    m.add(rail_l);
    m.add(rail_l.mirrored([0.0, 1.0, 0.0]).named("curb_rail_b"));

    // ---- 2. Main cabinet core + recessed dark coil floor + corner steel channel posts
    let top_t = 32.0;
    let plenum_d = 96.0;
    m.add(n::crate("cabinet_base", mp, [0.0, 0.0, body_z0 + (body_h - plenum_d) / 2.0], w - 12.0, d - 12.0, body_h - plenum_d));
    m.add(n::crate("plenum_floor", ir, [0.0, 0.0, body_z1 - plenum_d + 8.0], w - 24.0, d - 24.0, 16.0));
    for gx in [-1.0, 1.0] {
        for gy in [-1.0, 1.0] {
            m.add(n::crate(`corner_post_${gx}_${gy}`, mt, [gx * (w / 2.0 - 22.0), gy * (d / 2.0 - 22.0), body_z0 + body_h / 2.0], 44.0, 44.0, body_h));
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

    // ---- 4. Top panel extruded with circular fan cutout hole(s) (K1) + composed `axial_fan` sub-assembly
    let fan_r = if fans == 1 {
        n::lo(w, d) * 0.34
    } else {
        n::lo(w * 0.21, d * 0.34)
    };
    let hole_steps = std::circle_sides(fan_r);
    let fxs = if fans == 1 { [0.0] } else { [-w * 0.24, w * 0.24] };
    let top_outer = arch::rect2(0.0, 0.0, w + 16.0, d + 16.0);
    let holes = [];
    for fx in fxs { holes.push(std::circle_poly(fx, 0.0, fan_r, hole_steps)); }
    m.add(extrude("top_deck", mp, top_outer, holes, top_t).moved([0.0, 0.0, body_z1]));

    let shroud_h = 56.0;
    let fan_z = body_z1 + top_t - 4.0;
    let plenum_top = body_z1 - plenum_d + 16.0;
    // `axial_fan` hub underside sits at local Z = 2.0; drop reaches down flush onto plenum_top
    let hub_drop = (fan_z - plenum_top) + 2.0;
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

    // ---- 5. Side electrical disconnect box composed via `electrical_box` + dual copper refrigerant line stubs (+X end)
    let ex = w / 2.0;
    let ebox_y = -d * 0.20;
    let ebox_z = body_z0 + body_h * 0.62;
    let ebox_h = n::lo(195.0, n::hi(120.0, body_h * 0.42));
    m.site("disconnect_mount", [1.0, 0.0, 0.0], [ex - 6.0, ebox_y, ebox_z], [160.0, ebox_h]);
    let dbox = gen("electrical_box", #{ size: [150.0, ebox_h, 68.0], style: "disconnect", lever: true, glands: "bottom", paint: trim_nm, trim: "bright" });
    m.on_site("disconnect", dbox, "disconnect_mount", #{ sink: 4.0 });

    let sz_pipe = body_z0 + 135.0;
    m.add(rod("stub_suction", cu, [ex - 14.0, d * 0.16, sz_pipe], [ex + 115.0, d * 0.16, sz_pipe], 18.0, 10));
    m.add(rod("stub_liquid", cu, [ex - 14.0, d * 0.28, sz_pipe], [ex + 115.0, d * 0.28, sz_pipe], 11.0, 10));

    m.port("suction", [ex + 115.0, d * 0.16, sz_pipe], [1.0, 0.0, 0.0], #{ kind: "pipe", size: 32.0, gender: "male", radius: 18.0 });
    m.port("liquid", [ex + 115.0, d * 0.28, sz_pipe], [1.0, 0.0, 0.0], #{ kind: "pipe", size: 20.0, gender: "male", radius: 11.0 });
    let dp = m.port_info("disconnect.conduit_bottom");
    m.port("power", dp.pos, dp.dir, #{ kind: "conduit", size: 25.0, gender: "female", radius: 12.5 });
    m.report("ac_unit", #{ width: w, depth: d, height: h, fans: fans });
    m
}
