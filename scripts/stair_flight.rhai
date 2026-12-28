// Modular industrial straight stair flight (OSHA 175 mm rise / 270 mm run defaults)
// with C-channel/solid/open stringers, beveled anti-slip treads, optional top/bottom landings,
// bolted anchor baseplates, and slope-ready handrail Sites. Bottom sits at Z = 0, ascends along +Y.
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a modular industrial straight stair flight with stringers, beveled anti-slip treads, optional landings, anchor baseplates and handrail sites",
       fits: #{ kind: "stair", min: [600, 900, 500], max: [2600, 9500, 5200], styles: ["industrial", "old works"], ports: ["bottom", "top"] },
       units: "mm",
       fields: #{
           width: "clear tread width along X in mm, 600 to 2400 (1000)",
           steps: "number of risers, 3 to 24 (10)",
           rise: "riser height in mm, 150 to 205 (175)",
           run: "tread going depth in mm, 220 to 340 (270)",
           material: "steel, concrete, or timber (steel)",
           stringer: "channel, solid, or open (channel)",
           landing_bot: "true to add bottom landing plate (true)",
           landing_top: "true to add top landing plate (true)",
           paint: "paint of stringers and anchor brackets (steel)",
           tread: "paint of stair treads and landings (galv)"
       },
       places: #{
           rail_left: "slope-oriented handrail mount site along left stringer",
           rail_right: "slope-oriented handrail mount site along right stringer"
       },
       example: #{ width: 1000, steps: 10, rise: 175, run: 270, material: "steel", stringer: "channel", landing_bot: true, landing_top: true } }
}

fn make(s) {
    n::fields(s, ["width", "steps", "rise", "run", "material", "stringer", "landing_bot", "landing_top", "paint", "tread"]);
    let w = n::opt(s, "width", 1000.0);
    let steps = n::opt(s, "steps", 10.0).round().to_int();
    let rise = n::opt(s, "rise", std::stair_rise());
    let run = n::opt(s, "run", std::stair_run());
    if w < 600.0 || w > 2400.0 { throw `width must be 600..2400 mm, not ${w}`; }
    if steps < 3 || steps > 24 { throw `steps must be 3..24, not ${steps}`; }
    if rise < 150.0 || rise > 205.0 { throw `rise must be 150..205 mm, not ${rise}`; }
    if run < 220.0 || run > 340.0 { throw `run must be 220..340 mm, not ${run}`; }
    let mat_k = n::opt(s, "material", "steel");
    if mat_k != "steel" && mat_k != "concrete" && mat_k != "timber" { throw `material must be steel, concrete, or timber; not ${mat_k}`; }
    let str_k = n::opt(s, "stringer", "channel");
    if str_k != "channel" && str_k != "solid" && str_k != "open" { throw `stringer must be channel, solid, or open; not ${str_k}`; }
    let lbot = if s.contains("landing_bot") && s.landing_bot != () { s.landing_bot } else { true };
    let ltop = if s.contains("landing_top") && s.landing_top != () { s.landing_top } else { true };

    let def_p = if mat_k == "concrete" { "concrete" } else if mat_k == "timber" { "wood" } else { "steel" };
    let def_t = if mat_k == "concrete" { "concrete" } else if mat_k == "timber" { "wood" } else { "galv" };
    let mp = n::paint(n::opt(s, "paint", def_p));
    let mt = n::paint(n::opt(s, "tread", def_t));
    let bs = n::bright();
    let dl = detail_level();

    let total_run = run * steps.to_float();
    let total_h = rise * steps.to_float();
    let hw = w / 2.0;
    let tread_t = std::style_scale(if mat_k == "concrete" { 48.0 } else { 36.0 }, 1.15, 1.28);
    let str_t = std::style_scale(if mat_k == "concrete" { 90.0 } else { 58.0 }, 1.15, 1.25);
    let str_d = n::hi(rise * 1.18, 195.0);
    let bot_ext = if lbot { 360.0 } else { 0.0 };
    let top_ext = if ltop { 360.0 } else { 0.0 };
    let m = model();

    // ---- 1. Solid concrete stair block OR twin stringers (left built, right mirrored)
    if str_k == "solid" {
        // Sawtooth profile extruded along X from -hw to +hw
        let prof = [[0.0, 0.0], [total_run, 0.0], [total_run, total_h]];
        for i in 0..steps {
            let k = steps - 1 - i;
            let z_top = (k + 1).to_float() * rise;
            let y_front = k.to_float() * run;
            prof.push([y_front, z_top]);
            prof.push([y_front, z_top - rise]);
        }
        // Build closed polygon in [y, z] extruded along X via 2 rotations (+90 X then -90 Z maps x->-Y, y->+Z, z->-X; use +90 Z so x->+Y, z->+X)
        let body = extrude("stair_solid", mp, prof, [], w)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
            .moved([-hw, 0.0, 0.0]);
        m.add(body);
    } else {
        // Stringer spine polygon in YZ [y, z] (channel keeps heavier side skirt; open is slimmer spine)
        let depth_lo = if str_k == "channel" { str_d } else { str_d * 0.62 };
        let s_ang = total_h.atan(total_run);
        let dz = depth_lo / s_ang.cos();
        let y_back = total_run + if ltop { top_ext } else { 0.0 };
        let p_str = [
            [0.0, 0.0],
            [total_run, total_h - rise],
            [y_back, total_h - rise],
            [y_back, total_h],
            [total_run - 20.0, total_h],
            [0.0, n::hi(rise, depth_lo * 0.72)]
        ];
        // Build clean sloped stringer beam polygon strictly above Z = 0 enclosing every tread & bolt
        let slope_poly = [
            [0.0, 0.0],
            [n::hi(120.0, run * 0.65), 0.0],
            [total_run, total_h - rise],
            [y_back, total_h - rise],
            [y_back, total_h + 12.0],
            [total_run - run * 0.72, total_h + 12.0],
            [0.0, n::hi(rise * 1.6 + 60.0, dz * 0.75)]
        ];
        let str_x = hw + str_t / 2.0 - 6.0;
        let sl = extrude("stringer_l", mp, slope_poly, [], str_t)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
            .moved([-str_x - str_t / 2.0, 0.0, 0.0]);
        m.add(sl);
        m.add(sl.mirrored([1.0, 0.0, 0.0]).named("stringer_r"));

        // C-channel outer web flange lips at detail_level >= 1
        if str_k == "channel" && dl >= 1 {
            let lip_l = extrude("str_lip_l", mp, [
                [0.0, 0.0], [n::hi(120.0, run * 0.65), 0.0],
                [total_run, total_h - rise], [y_back, total_h - rise],
                [y_back, total_h - rise + 24.0], [total_run - 8.0, total_h - rise + 24.0],
                [n::hi(96.0, run * 0.55), 24.0], [0.0, 24.0]
            ], [], 18.0)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                .moved([-str_x - str_t / 2.0 - 16.0, 0.0, 0.0]);
            m.add(lip_l);
            m.add(lip_l.mirrored([1.0, 0.0, 0.0]).named("str_lip_r"));
        }

        // Bolted anchor baseplates at lower foot (Z = 0)
        let bp_w = str_t + 68.0;
        let bp_d = n::hi(170.0, run * 0.72);
        for gx in [-1.0, 1.0] {
            let bx = gx * str_x;
            if dl >= 1 {
                m.add(hw::bevel_box(`foot_bp_${gx}`, mp, [bx, bp_d * 0.42, 11.0], bp_w, bp_d, 22.0, 3.0));
                for by in [bp_d * 0.14, bp_d * 0.72] {
                    m.add(hw::bolt_washer(`foot_b_${gx}_${by.round().to_int()}`, bs, [bx, by, 22.0], [0.0, 0.0, 1.0], 16.0, 10.0));
                }
            } else {
                m.add(n::crate(`foot_bp_${gx}`, mp, [bx, bp_d * 0.42, 11.0], bp_w, bp_d, 22.0));
            }
        }
    }

    // ---- 2. Individual anti-slip treads (embedded into stringers for tight CSG union)
    let nosing = 22.0;
    for i in 0..steps {
        let z_top = (i + 1).to_float() * rise;
        let y0 = i.to_float() * run - nosing;
        let td = run + nosing;
        let cy = y0 + td * 0.5;
        let cz = z_top - tread_t * 0.5;
        if dl >= 1 {
            m.add(hw::bevel_box(`tread_${i}`, mt, [0.0, cy, cz], w + 14.0, td, tread_t, 3.0));
            // Tread end mounting bolts embedded cleanly on outer stringer faces
            if str_k != "solid" {
                let bx = hw + str_t - 10.0;
                for gx in [-1.0, 1.0] {
                    m.add(hw::bolt_washer(`tread_b_${i}_${gx}`, bs, [gx * bx, cy, cz - 12.0], [gx, 0.0, 0.0], 13.0, 7.0));
                }
            }
            if dl >= 2 && mat_k == "steel" {
                // Raised anti-slip nosing grip bars across each tread
                let nr = 3;
                for r in 0..nr {
                    let ry = y0 + 26.0 + r.to_float() * 24.0;
                    m.add(n::crate(`tread_rib_${i}_${r}`, mt, [0.0, ry, z_top + 2.0], w - 56.0, 8.0, 4.0));
                }
            }
        } else {
            m.add(n::crate(`tread_${i}`, mt, [0.0, cy, cz], w + 12.0, td, tread_t));
        }
    }

    // ---- 3. Optional bottom & top landing plates
    if lbot {
        let lcy = -bot_ext * 0.5 + 10.0;
        let lw = w + if str_k == "solid" { 0.0 } else { str_t * 2.0 };
        if dl >= 1 {
            m.add(hw::bevel_box("landing_bot", mt, [0.0, lcy, tread_t * 0.5], lw, bot_ext + 20.0, tread_t, 3.5));
        } else {
            m.add(n::crate("landing_bot", mt, [0.0, lcy, tread_t * 0.5], lw, bot_ext + 20.0, tread_t));
        }
    }
    if ltop {
        let lcy = total_run + top_ext * 0.5;
        let lw = w + if str_k == "solid" { 0.0 } else { str_t * 2.0 };
        if dl >= 1 {
            m.add(hw::bevel_box("landing_top", mt, [0.0, lcy, total_h - tread_t * 0.5], lw, top_ext + 20.0, tread_t, 3.5));
        } else {
            m.add(n::crate("landing_top", mt, [0.0, lcy, total_h - tread_t * 0.5], lw, top_ext + 20.0, tread_t));
        }
    }

    let slope_len = (total_run * total_run + total_h * total_h).sqrt();
    let y_start = if lbot { -bot_ext } else { 0.0 };
    let y_end = total_run + if ltop { top_ext } else { 0.0 };
    m.port("bottom", [0.0, y_start, 0.0], [0.0, -1.0, 0.0], #{ kind: "stair_end", size: w, gender: "male", radius: w * 0.5 });
    m.port("top", [0.0, y_end, total_h], [0.0, 1.0, 0.0], #{ kind: "stair_end", size: w, gender: "female", radius: w * 0.5 });
    let rx = hw + if str_k == "solid" { -40.0 } else { str_t * 0.5 };
    m.site("rail_left", [0.0, 0.0, 1.0], [-rx, total_run * 0.5, total_h * 0.5], [str_t, slope_len]);
    m.site("rail_right", [0.0, 0.0, 1.0], [rx, total_run * 0.5, total_h * 0.5], [str_t, slope_len]);
    m.report("stair_flight", #{ width: w, steps: steps, rise: rise, run: run, total_h: total_h, total_run: total_run, slope_deg: (total_h.atan(total_run) * 180.0 / PI()) });
    m
}
