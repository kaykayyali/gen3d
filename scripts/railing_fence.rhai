// Modular post-and-rail handrail and perimeter security fence bay with bolted baseplates,
// horizontal rails, collar sleeves, optional toe-kick plate, and slope support for stair_flight.
// Spans X in [-length/2..+length/2], bottom posts sit on Z = 0, centered on Y = 0.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a modular industrial post-and-rail handrail or security fence bay with bolted baseplates, collar sleeves, optional toe-kick and stair slope support",
       fits: #{ kind: "railing", min: [500, 80, 750], max: [4200, 420, 3200], styles: ["industrial", "old works"], ports: ["left", "right"] },
       units: "mm",
       fields: #{
           length: "bay center-to-center length along X in mm, 600 to 4000 (2000)",
           height: "rail or fence height above Z = 0 in mm, 800 to 2600 (1020)",
           style: "industrial_tube, picket, mesh_frame, balcony, or barbed_security (industrial_tube)",
           slope_deg: "rail slope angle along +X in degrees, -40 to 40 (0)",
           toe_kick: "true to add bottom steel kick-plate on flat industrial_tube (false)",
           paint: "paint of posts and rails (steel)",
           trim: "paint of infill bars, collars and fasteners (galv)"
       },
       places: #{ base: "ground anchor plane at Z = 0 facing -Z" },
       example: #{ length: 2000, height: 1020, style: "industrial_tube", slope_deg: 0, toe_kick: true, paint: "steel", trim: "galv" } }
}

fn make(s) {
    n::fields(s, ["length", "height", "style", "slope_deg", "toe_kick", "paint", "trim"]);
    let len_x = n::opt(s, "length", 2000.0);
    let h = n::opt(s, "height", std::handrail_h());
    let style_k = n::opt(s, "style", "industrial_tube");
    let slope_deg = n::opt(s, "slope_deg", 0.0);
    if len_x < 600.0 || len_x > 4000.0 { throw `length must be 600..4000 mm, not ${len_x}`; }
    if h < 800.0 || h > 2600.0 { throw `height must be 800..2600 mm, not ${h}`; }
    if style_k != "industrial_tube" && style_k != "picket" && style_k != "mesh_frame" && style_k != "balcony" && style_k != "barbed_security" {
        throw `style must be industrial_tube, picket, mesh_frame, balcony, or barbed_security; not ${style_k}`;
    }
    if slope_deg < -40.0 || slope_deg > 40.0 { throw `slope_deg must be -40..40, not ${slope_deg}`; }
    let has_toe = if s.contains("toe_kick") && s.toe_kick != () { s.toe_kick } else { false };

    let mp = n::paint(n::opt(s, "paint", "steel"));
    let mt = n::paint(n::opt(s, "trim", "galv"));
    let bs = n::bright();
    let dl = detail_level();

    let hw_x = len_x / 2.0;
    let slope_rad = slope_deg * PI() / 180.0;
    let tan_s = slope_rad.tan();
    // Shift base up if sloped downward so lowest post base sits strictly at Z = 0
    let z_shift = (hw_x * tan_s).abs();
    let post_r = std::style_scale(if style_k == "barbed_security" { 30.0 } else { 24.0 }, 1.15, 1.28);
    let rail_r = std::style_scale(20.0, 1.15, 1.28);
    let sides = if dl >= 2 { 16 } else if dl == 1 { 12 } else { 8 };
    let n_posts = if len_x > 2600.0 { 3 } else { 2 };
    let m = model();

    let post_xs = [];
    for i in 0..n_posts {
        post_xs.push(-hw_x + len_x * i.to_float() / (n_posts - 1).to_float());
    }

    // ---- 1. Vertical posts on bolted square baseplates with top dome caps
    for (px, pi) in post_xs {
        let pz0 = z_shift + px * tan_s;
        let pz1 = pz0 + h;
        let is_sq = style_k == "picket" || style_k == "mesh_frame" || style_k == "barbed_security";
        if is_sq {
            let ps = post_r * 1.9;
            if dl >= 1 {
                m.add(hw::bevel_box(`post_${pi}`, mp, [px, 0.0, (pz0 + pz1) * 0.5], ps, ps, h, 3.0));
                m.add(hw::bevel_box(`post_cap_${pi}`, mp, [px, 0.0, pz1 + 6.0], ps + 12.0, ps + 12.0, 14.0, 3.0));
            } else {
                m.add(n::crate(`post_${pi}`, mp, [px, 0.0, (pz0 + pz1) * 0.5], ps, ps, h));
            }
        } else {
            m.add(rod(`post_${pi}`, mp, [px, 0.0, pz0], [px, 0.0, pz1], post_r, sides));
            if dl >= 1 {
                m.add(n::drum(`post_cap_${pi}`, mp, [px, 0.0, pz1 - 2.0], [0.0, 0.0, 1.0], post_r * 1.22, 0.0, 14.0, sides));
            }
        }
        // Bolted anchor baseplate
        let bpw = post_r * 4.4;
        if dl >= 1 {
            m.add(hw::bevel_box(`bp_${pi}`, mp, [px, 0.0, pz0 + 8.0], bpw, bpw, 16.0, 2.5));
            for gx in [-1.0, 1.0] {
                for gy in [-1.0, 1.0] {
                    m.add(hw::bolt_washer(`bp_b_${pi}_${gx}_${gy}`, bs, [px + gx * bpw * 0.32, gy * bpw * 0.32, pz0 + 16.0], [0.0, 0.0, 1.0], 12.0, 8.0));
                }
            }
        } else {
            m.add(n::crate(`bp_${pi}`, mp, [px, 0.0, pz0 + 8.0], bpw, bpw, 16.0));
        }
    }

    // ---- 2. Sloped horizontal rails + collar fitting sleeves at posts
    let rail_fracs = if style_k == "industrial_tube" { [0.52, 0.96] } else if style_k == "balcony" { [0.16, 0.96] } else { [0.18, 0.88] };
    for (rf, ri) in rail_fracs {
        let z0 = z_shift - hw_x * tan_s + h * rf;
        let z1 = z_shift + hw_x * tan_s + h * rf;
        m.add(rod(`rail_${ri}`, mp, [-hw_x, 0.0, z0], [hw_x, 0.0, z1], rail_r, sides));
        if dl >= 1 {
            for (px, pi) in post_xs {
                let pz = z_shift + px * tan_s + h * rf;
                m.add(n::band(`collar_${ri}_${pi}`, mt, [px, 0.0, pz - post_r - 6.0], [0.0, 0.0, 1.0], post_r - 1.5, post_r + 8.5, 0.0, 2.0 * post_r + 12.0, sides));
            }
        }
    }

    // Optional toe-kick plate (on flat or gently sloped industrial_tube rails)
    if has_toe && style_k == "industrial_tube" && slope_deg.abs() < 1.0 {
        let tz = z_shift + 82.0;
        if dl >= 1 {
            m.add(hw::bevel_box("toe_kick", mp, [0.0, 0.0, tz], len_x, 12.0, 110.0, 2.0));
        } else {
            m.add(n::crate("toe_kick", mp, [0.0, 0.0, tz], len_x, 10.0, 110.0));
        }
    }

    // ---- 3. Style-specific infill pickets / mesh bars / security outriggers
    if style_k == "picket" || style_k == "balcony" || style_k == "mesh_frame" || style_k == "barbed_security" {
        let pitch = if style_k == "mesh_frame" { 130.0 } else if style_k == "barbed_security" { 150.0 } else { 115.0 };
        let n_bars = ((len_x - 160.0) / pitch).round().to_int();
        if n_bars < 2 { n_bars = 2; }
        let bar_r = std::style_scale(if style_k == "mesh_frame" { 5.5 } else { 8.5 }, 1.15, 1.3);
        let bsides = if dl >= 2 { 10 } else { 6 };
        let rf_lo = rail_fracs[0];
        let rf_hi = rail_fracs[1];
        for i in 1..n_bars {
            let bx = -hw_x + len_x * i.to_float() / n_bars.to_float();
            let bz_base = z_shift + bx * tan_s;
            let z_lo = bz_base + h * rf_lo;
            let z_hi = bz_base + h * if style_k == "picket" { 0.98 } else { rf_hi };
            m.add(rod(`infill_${i}`, mt, [bx, 0.0, z_lo], [bx, 0.0, z_hi], bar_r, bsides));
            if style_k == "picket" && dl >= 1 {
                m.add(lathe(`finial_${i}`, mt, [bx, 0.0, z_hi - 2.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [bar_r * 1.45, 0.0], [0.0, 32.0]], 8));
            }
        }
        if style_k == "mesh_frame" {
            // Horizontal mesh wire crossbars
            let z_lo = h * rf_lo;
            let z_hi = h * rf_hi;
            let n_h = ((z_hi - z_lo) / 180.0).round().to_int();
            if n_h < 2 { n_h = 2; }
            for k in 1..n_h {
                let f = rf_lo + (rf_hi - rf_lo) * k.to_float() / n_h.to_float();
                m.add(rod(`mesh_h_${k}`, mt, [-hw_x, 0.0, z_shift - hw_x * tan_s + h * f], [hw_x, 0.0, z_shift + hw_x * tan_s + h * f], 4.5, bsides));
            }
        }
        if style_k == "barbed_security" {
            // Angled V-outrigger arms atop posts + 3 tension security wire strands
            let arm_len = 260.0;
            for (px, pi) in post_xs {
                let pz1 = z_shift + px * tan_s + h;
                m.add(rod(`outrigger_${pi}`, mp, [px, 0.0, pz1 - 8.0], [px, -arm_len * 0.68, pz1 + arm_len * 0.72], 14.0, bsides));
            }
            for s_i in 1..=3 {
                let t = s_i.to_float() / 3.0;
                let wy = -arm_len * 0.68 * t;
                let wz_off = h + arm_len * 0.72 * t;
                m.add(rod(`wire_${s_i}`, bs, [-hw_x, wy, z_shift - hw_x * tan_s + wz_off], [hw_x, wy, z_shift + hw_x * tan_s + wz_off], 4.0, bsides));
            }
        }
    }

    m.port("left", [-hw_x, 0.0, z_shift - hw_x * tan_s + h * 0.5], [-1.0, 0.0, 0.0], #{ kind: "rail_join", size: h, gender: "sym", radius: rail_r });
    m.port("right", [hw_x, 0.0, z_shift + hw_x * tan_s + h * 0.5], [1.0, 0.0, 0.0], #{ kind: "rail_join", size: h, gender: "sym", radius: rail_r });
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [len_x, post_r * 4.4]);
    m.report("railing_fence", #{ length: len_x, height: h, style: style_k, slope_deg: slope_deg, posts: n_posts });
    m
}
