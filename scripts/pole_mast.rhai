// Tapered steel or timber street lamp / utility pole mast on a gusseted bolted anchor baseplate,
// with optional recessed service_hatch wiring panel, cantilever luminaire arm(s), or insulator cross-arm bracket.
// Stands upright along +Z from Z = 0 to Z = height, centered at (0, 0).
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a tapered galvanized steel or timber pole mast on a gusseted bolted baseplate with optional cantilever luminaire arm(s) or utility cross-arm",
       fits: #{ kind: "pole", min: [250, 250, 2400], max: [2600, 1800, 12800], styles: ["industrial", "old works"], ports: ["base", "top", "sign_mount"] },
       units: "mm",
       fields: #{
           height: "pole height Z = 0..height in mm, 2400 to 12000 (6000)",
           base_r: "base shaft radius in mm, 80 to 220 (120)",
           material: "galv, steel, or timber (galv)",
           base: "octagon, round, or flanged (octagon)",
           arm: "none, cantilever, double, or cross_arm (cantilever)",
           access_hatch: "true to add lower recessed wiring hatch door (true)",
           paint: "optional paint override for mast and arm",
           trim: "optional paint override for base hardware and bolts"
       },
       places: #{ sign_mount: "sign mounting face site at ~2600 mm facing -Y" },
       example: #{ height: 6000, base_r: 120, material: "galv", base: "octagon", arm: "cantilever", access_hatch: true } }
}

fn make(s) {
    n::fields(s, ["height", "base_r", "material", "base", "arm", "access_hatch", "paint", "trim"]);
    let h = n::opt(s, "height", 6000.0);
    let br = n::opt(s, "base_r", 120.0);
    let mat_k = n::opt(s, "material", "galv");
    let base_k = n::opt(s, "base", "octagon");
    let arm_k = n::opt(s, "arm", "cantilever");
    if h < 2400.0 || h > 12000.0 { throw `height must be 2400..12000 mm, not ${h}`; }
    if br < 80.0 || br > 220.0 { throw `base_r must be 80..220 mm, not ${br}`; }
    if mat_k != "galv" && mat_k != "steel" && mat_k != "timber" { throw `material must be galv, steel, or timber; not ${mat_k}`; }
    if base_k != "octagon" && base_k != "round" && base_k != "flanged" { throw `base must be octagon, round, or flanged; not ${base_k}`; }
    if arm_k != "none" && arm_k != "cantilever" && arm_k != "double" && arm_k != "cross_arm" { throw `arm must be none, cantilever, double, or cross_arm; not ${arm_k}`; }
    let has_hatch = if s.contains("access_hatch") && s.access_hatch != () { s.access_hatch } else { true };

    let def_p = if mat_k == "timber" { "wood" } else { mat_k };
    let mp = n::paint(n::opt(s, "paint", def_p));
    let mhw = if mat_k == "timber" { n::steel() } else { mp };
    let mt = n::paint(n::opt(s, "trim", "bright"));
    let dl = detail_level();

    let tr = br * 0.54;
    let sides = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 10 };
    let bp_h = 30.0;
    let bp_r = br * 1.95;
    let m = model();

    // ---- 1. Bolted baseplate + anchor bolts + radial stiffener gussets
    let bp_sides = if base_k == "octagon" { 8 } else if base_k == "flanged" { 4 } else { sides };
    if dl >= 1 && base_k != "octagon" {
        m.add(lathe("baseplate", mhw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [bp_r, 0.0], [bp_r, bp_h - 4.0], [bp_r - 4.0, bp_h], [0.0, bp_h]], bp_sides));
    } else {
        m.add(rod("baseplate", mhw, [0.0, 0.0, 0.0], [0.0, 0.0, bp_h], bp_r, bp_sides));
    }
    let n_bolts = if base_k == "flanged" { 4 } else { 8 };
    for i in 0..n_bolts {
        let a = 2.0 * PI() * (i.to_float() + 0.5) / n_bolts.to_float();
        let bx = (bp_r * 0.78) * a.cos();
        let by = (bp_r * 0.78) * a.sin();
        if dl >= 1 {
            m.add(hw::bolt_washer(`anchor_b_${i}`, mt, [bx, by, bp_h], [0.0, 0.0, 1.0], 22.0, 16.0));
        } else {
            m.add(n::hex(`anchor_b_${i}`, mt, [bx, by, bp_h], [0.0, 0.0, 1.0], 22.0, 16.0));
        }
    }
    // Welded radial base gusset plates (between bolts)
    let n_gus = if dl >= 1 { 4 } else { 2 };
    for i in 0..n_gus {
        let ang_d = 360.0 * i.to_float() / n_gus.to_float();
        if dl >= 1 {
            m.add(hw::gusset_yz(`base_gus_${i}`, mhw, [0.0, br - 10.0, bp_h - 2.0], bp_r * 0.54, n::hi(220.0, br * 2.2), 16.0, 2.5)
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], ang_d));
        } else {
            m.add(n::crate(`base_gus_${i}`, mhw, [0.0, br + 24.0, bp_h + 90.0], 18.0, 56.0, 180.0)
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], ang_d));
        }
    }

    // ---- 2. Tapered mast shaft + finial cap + lower wiring service_hatch (second distinct host per D-11)
    let shaft_prof = [[0.0, bp_h - 4.0], [br, bp_h - 4.0], [tr, h - 18.0], [tr * 1.15, h - 12.0], [tr * 1.15, h + 14.0], [0.0, h + 28.0]];
    m.add(lathe("mast_shaft", mp, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], shaft_prof, sides));
    if has_hatch {
        let hz = n::lo(950.0, h * 0.24);
        let hr = br + (tr - br) * (hz / h);
        let hatch_w = n::hi(88.0, hr * 0.96);
        let hatch_h = n::hi(240.0, n::lo(320.0, h * 0.12));
        // Welded collar boss seating the flat service_hatch frame cleanly into the tapered shaft
        m.add(hw::bevel_box("hatch_boss", mhw, [0.0, -(hr - 10.0), hz], hatch_w + 4.0, 28.0, hatch_h + 4.0, 2.0));
        m.add(hw::service_hatch("access_hatch", mhw, mhw, mt, [0.0, -(hr + 4.0), hz], [0.0, -1.0, 0.0], hatch_w, hatch_h, 10.0));
    }

    // ---- 3. Optional cantilever luminaire arm(s) OR utility cross-arm bracket
    let arm_z = h - 420.0;
    let arm_r = br + (tr - br) * (arm_z / h);
    let reach = 1350.0;
    if arm_k == "cantilever" || arm_k == "double" {
        let dirs = if arm_k == "double" { [-1.0, 1.0] } else { [-1.0] };
        for g in dirs {
            let pts = [
                [0.0, g * (arm_r - 8.0), arm_z],
                [0.0, g * (reach * 0.36), arm_z + 240.0],
                [0.0, g * (reach * 0.78), arm_z + 330.0],
                [0.0, g * reach, arm_z + 310.0]
            ];
            m.add(tube(`arm_${g}`, mhw, pts, std::style_scale(28.0, 1.15, 1.25), sides));
            // Diagonal under-arm brace strut + clamp collar
            m.add(rod(`arm_brace_${g}`, mhw, [0.0, g * (arm_r - 4.0), arm_z - 280.0], [0.0, g * (reach * 0.42), arm_z + 250.0], 16.0, if dl >= 2 { 12 } else { 8 }));
            if dl >= 1 {
                m.add(n::band(`arm_collar_${g}`, mhw, [0.0, 0.0, arm_z - 34.0], [0.0, 0.0, 1.0], arm_r - 2.0, arm_r + 16.0, 0.0, 68.0, sides));
                m.add(hw::bevel_box(`luminaire_head_${g}`, mhw, [0.0, g * (reach + 80.0), arm_z + 290.0], 210.0, 360.0, 82.0, 8.0));
                m.add(n::crate(`luminaire_lens_${g}`, glow("M_Pole_Lens", [1.0, 0.88, 0.65], 4.0, "optical_polycarbonate"), [0.0, g * (reach + 80.0), arm_z + 246.0], 160.0, 280.0, 10.0));
            }
        }
        m.port("arm_tip", [0.0, -reach, arm_z + 250.0], [0.0, 0.0, -1.0], #{ kind: "lamp_mount", size: 220.0, gender: "female", radius: 40.0 });
    } else if arm_k == "cross_arm" {
        let ca_z = h - 760.0;
        let ca_r = br + (tr - br) * (ca_z / h);
        let ca_w = 1580.0;
        if dl >= 1 {
            m.add(hw::bevel_box("cross_arm", mhw, [0.0, -(ca_r + 42.0), ca_z], ca_w, 92.0, 110.0, 4.0));
            m.add(n::band("ca_collar", mhw, [0.0, 0.0, ca_z - 34.0], [0.0, 0.0, 1.0], ca_r - 2.0, ca_r + 16.0, 0.0, 68.0, sides));
        } else {
            m.add(n::crate("cross_arm", mhw, [0.0, -(ca_r + 42.0), ca_z], ca_w, 88.0, 105.0));
        }
        for g in [-1.0, 1.0] {
            m.add(rod(`ca_brace_${g}`, mhw, [0.0, -(ca_r + 8.0), ca_z - 380.0], [g * ca_w * 0.30, -(ca_r + 36.0), ca_z - 40.0], 14.0, 8));
        }
        // 4 ceramic insulator bells along top of cross-arm
        for ix in [-640.0, -290.0, 290.0, 640.0] {
            m.add(lathe(`insulator_${ix.round().to_int()}`, n::bone(), [ix, -(ca_r + 42.0), ca_z + 52.0], [0.0, 0.0, 1.0], [
                [0.0, 0.0], [18.0, 0.0], [18.0, 44.0], [44.0, 56.0], [32.0, 82.0], [42.0, 96.0], [22.0, 132.0], [0.0, 138.0]
            ], if dl >= 2 { 16 } else { 10 }));
        }
        m.port("arm_tip", [0.0, -(ca_r + 42.0), ca_z + 55.0], [0.0, 0.0, 1.0], #{ kind: "lamp_mount", size: ca_w, gender: "female", radius: 48.0 });
    }

    let sz = n::lo(2600.0, h * 0.48);
    let sr = br + (tr - br) * ((sz - (bp_h - 4.0)) / ((h - 18.0) - (bp_h - 4.0)));
    m.port("base", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "pole_base", size: bp_r * 2.0, gender: "male", radius: bp_r });
    m.port("top", [0.0, 0.0, h + 28.0], [0.0, 0.0, 1.0], #{ kind: "pole_top", size: tr * 2.0, gender: "female", radius: tr });
    m.port("sign_mount", [0.0, -sr, sz], [0.0, -1.0, 0.0], #{ kind: "sign_mount", size: 120.0, gender: "female", radius: sr });
    m.site("sign_mount", [0.0, -1.0, 0.0], [0.0, -sr, sz], [840.0, n::lo(1100.0, h * 0.44)]);
    m.report("pole_mast", #{ height: h, base_r: br, top_r: tr, material: mat_k, base: base_k, arm: arm_k });
    m
}
