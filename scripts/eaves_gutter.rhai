// Continuous bay-spanning sheet-metal eaves gutter (box U-profile or half-round C-profile) via K2 profile_sweep,
// with fascia hanger brackets, optional end caps (mirrored), and hollow drop outlet tube matching rain_downspout.
// Rear mounting plane sits at Y = 0; gutter projects outward to -Y; bottom rim sits near Z = 0.
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a continuous sheet-metal eaves gutter (box or half-round) with bolted fascia hanger brackets, optional end caps and hollow drop outlet matching rain_downspout",
       fits: #{ kind: "gutter", min: [1000, 100, 90], max: [6000, 300, 420], styles: ["industrial", "old works"], ports: ["wall_mount", "downspout_out"] },
       units: "mm",
       fields: #{
           length: "gutter length along X in mm, 1000 to 6000 (4000)",
           width: "trough projection outward in mm, 100 to 240 (160)",
           depth: "trough height in mm, 90 to 200 (130)",
           section: "box or half_round (box)",
           outlet: "left, center, right, or none (left)",
           closed_ends: "true to close left & right trough ends (true)",
           paint: "paint of the gutter trough and outlet (galv)",
           brackets: "paint of fascia hanger brackets (steel)",
           seed: "not used"
       },
       example: #{ length: 4000, width: 160, depth: 130, section: "box", outlet: "left", closed_ends: true } }
}

fn make(s) {
    n::fields(s, ["length", "width", "depth", "section", "outlet", "closed_ends", "paint", "brackets"]);
    let len_x = n::opt(s, "length", 4000.0);
    let w = n::opt(s, "width", 160.0);
    let d = n::opt(s, "depth", 130.0);
    if len_x < 1000.0 || len_x > 6000.0 { throw `length must be 1000..6000 mm, not ${len_x}`; }
    if w < 100.0 || w > 240.0 { throw `width must be 100..240 mm, not ${w}`; }
    if d < 90.0 || d > 200.0 { throw `depth must be 90..200 mm, not ${d}`; }
    let sec_kind = n::opt(s, "section", "box");
    if sec_kind != "box" && sec_kind != "half_round" { throw `section must be box or half_round, not ${sec_kind}`; }
    let outlet = n::opt(s, "outlet", "left");
    if outlet != "left" && outlet != "center" && outlet != "right" && outlet != "none" {
        throw `outlet must be left, center, right, or none; not ${outlet}`;
    }
    let closed_ends = if s.contains("closed_ends") && s.closed_ends != () { s.closed_ends } else { true };

    let mp = n::paint(n::opt(s, "paint", "galv"));
    let mb = n::paint(n::opt(s, "brackets", "steel"));
    let bs = n::bright();

    let hw = len_x / 2.0;
    let t = 10.0; // manifold sheet wall thickness
    let z_base = if outlet == "none" { 0.0 } else { 110.0 };
    let dl = detail_level();
    let m = model();

    // ---- 1. Open-top closed-manifold trough profile in [proj_out_toward_minus_y, height_up]
    let prof = [];
    if sec_kind == "box" {
        if dl >= 1 {
            // Rolled front stiffening bead lip on box gutter profile
            prof = [
                [0.0, 0.0],
                [w, 0.0],
                [w, d - 12.0],
                [w + 10.0, d - 6.0],
                [w + 10.0, d + 4.0],
                [w - t, d + 4.0],
                [w - t, t],
                [t, t],
                [t, d],
                [0.0, d]
            ];
        } else {
            prof = [
                [0.0, 0.0],
                [w, 0.0],
                [w, d],
                [w - t, d],
                [w - t, t],
                [t, t],
                [t, d],
                [0.0, d]
            ];
        }
    } else {
        // Half-round C-trough (closed outer/inner semicircle)
        let steps = if dl >= 2 { 18 } else if art_style() == "cartoony" { 8 } else { 12 };
        let ro = w / 2.0;
        let ri = ro - t;
        let cy = w / 2.0;
        let cz = d;
        for i in 0..=steps {
            let a = PI() + PI() * i.to_float() / steps.to_float();
            prof.push([cy + ro * a.cos(), cz + (d - 4.0) * a.sin()]);
        }
        let k = steps;
        while k >= 0 {
            let a = PI() + PI() * k.to_float() / steps.to_float();
            prof.push([cy + ri * a.cos(), cz + (d - 4.0 - t) * a.sin()]);
            k -= 1;
        }
    }
    m.add(arch::trim_run_x("gutter_trough", mp, prof, -hw, hw, 0.0, z_base));

    // ---- 2. Optional end caps (left extruded/box, mirrored to right)
    if closed_ends {
        let cap_l = if dl >= 1 {
            hw::bevel_box("end_cap_l", mp, [-hw + 7.0, -w / 2.0, z_base + d / 2.0], 14.0, w, d, 2.5)
        } else {
            n::crate("end_cap_l", mp, [-hw + 7.0, -w / 2.0, z_base + d / 2.0], 14.0, w, d)
        };
        m.add(cap_l);
        m.add(cap_l.mirrored([1.0, 0.0, 0.0]).named("end_cap_r"));
    }

    // ---- 3. Evenly spaced steel fascia hanger brackets & hex anchor bolts along back plane Y = 0
    let n_br = (len_x / 950.0).ceiling().to_int() + 1;
    if n_br < 2 { n_br = 2; }
    for i in 0..n_br {
        let bx = -hw + 140.0 + (len_x - 280.0) * i.to_float() / (n_br - 1).to_float();
        if dl >= 1 {
            m.add(hw::bevel_box(`hanger_bar_${i}`, mb, [bx, -w / 2.0, z_base + d + 6.0], 28.0, w + 22.0, 12.0, 2.2));
            m.add(hw::bevel_box(`hanger_plate_${i}`, mb, [bx, -6.0, z_base + d * 0.52], 46.0, 14.0, d * 0.85, 2.2));
            m.add(hw::bolt_washer(`hanger_bolt_${i}`, bs, [bx, -13.0, z_base + d * 0.52], [0.0, -1.0, 0.0], 14.0, 8.0));
            m.add(hw::bevel_box(`hanger_hook_${i}`, mb, [bx, -w - 8.0, z_base + d * 0.55], 28.0, 14.0, d * 0.90, 2.2));
        } else {
            m.add(n::crate(`hanger_bar_${i}`, mb, [bx, -w / 2.0, z_base + d + 6.0], 26.0, w + 18.0, 12.0));
            m.add(n::crate(`hanger_plate_${i}`, mb, [bx, -6.0, z_base + d * 0.52], 44.0, 12.0, d * 0.85));
            m.add(n::hex(`hanger_bolt_${i}`, bs, [bx, -12.0, z_base + d * 0.52], [0.0, -1.0, 0.0], 16.0, 8.0));
            m.add(n::crate(`hanger_hook_${i}`, mb, [bx, -w - 6.0, z_base + d * 0.55], 26.0, 12.0, d * 0.90));
        }
    }

    // ---- 4. Optional hollow circular drop outlet matching rain_downspout.eave_inlet
    if outlet != "none" {
        let ox = if outlet == "left" { -hw + n::lo(240.0, len_x * 0.22) } else if outlet == "right" { hw - n::lo(240.0, len_x * 0.22) } else { 0.0 };
        let or = n::lo(48.0, w * 0.36);
        let osides = if dl >= 2 { 22 } else if dl == 1 { 16 } else { 14 };
        m.add(hollow_tube("drop_outlet", mp, [[ox, -w / 2.0, 0.0], [ox, -w / 2.0, z_base + 18.0]], or, 6.0, osides));
        m.add(n::band("outlet_collar", mb, [ox, -w / 2.0, z_base - 14.0], [0.0, 0.0, 1.0], or - 2.0, or + 14.0, 0.0, 26.0, osides));
        m.port("downspout_out", [ox, -w / 2.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "gutter", size: or * 2.0, gender: "male", radius: or });
    }

    m.port("wall_mount", [0.0, 0.0, z_base + d * 0.5], [0.0, 1.0, 0.0], #{ kind: "gutter_mount", size: len_x, gender: "male", radius: w / 2.0 });
    m.report("gutter", #{ length: len_x, width: w, depth: d, section: sec_kind, outlet: outlet, brackets: n_br });
    m
}
