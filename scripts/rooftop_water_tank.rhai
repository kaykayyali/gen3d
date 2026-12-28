// Classic New York City staved-wood & iron-hooped rooftop water tank on a braced 4-leg steel trestle frame
// composing Wave 0 reusable sub-assemblies: 4x `structural_column` legs and `ladder_section` access ladder.
// Trestle baseplates rest at Z = 0.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "archetype",
       makes: "a classic staved-wood and iron-hooped NYC rooftop water tank on a braced 4-leg steel trestle composed from structural_column and ladder_section sub-assemblies",
       fits: #{ kind: "water_tank", min: [2200, 2200, 4600], max: [4600, 4600, 9600], styles: ["industrial", "old works"], ports: ["riser_bottom"] },
       units: "mm",
       fields: #{
           diameter: "barrel outer diameter in mm, 2200 to 4200 (3000)",
           barrel_h: "cylindrical stave barrel height in mm, 2200 to 4000 (2800)",
           leg_h: "trestle clearance below barrel dunnage deck in mm, 1800 to 4800 (2400)",
           hoops: "number of iron tension hoops, 5 to 10 (7)",
           ladder: "true to add side steel access ladder (true)",
           wood: "paint of the staved barrel and timber deck (wood)",
           frame: "paint of the steel trestle legs, bracing, dunnage and hoops (steel)",
           roof: "paint of the conical tar-paper roof (slate)",
           seed: "not used"
       },
       example: #{ diameter: 3000, barrel_h: 2800, leg_h: 2400, hoops: 7, ladder: true } }
}

fn make(s) {
    n::fields(s, ["diameter", "barrel_h", "leg_h", "hoops", "ladder", "wood", "frame", "roof"]);
    let dia = n::opt(s, "diameter", 3000.0);
    let bh = n::opt(s, "barrel_h", 2800.0);
    let lh = n::opt(s, "leg_h", 2400.0);
    if dia < 2200.0 || dia > 4200.0 { throw `diameter must be 2200..4200 mm, not ${dia}`; }
    if bh < 2200.0 || bh > 4000.0 { throw `barrel_h must be 2200..4000 mm, not ${bh}`; }
    if lh < 1800.0 || lh > 4800.0 { throw `leg_h must be 1800..4800 mm, not ${lh}`; }
    let hoops = n::opt(s, "hoops", 7.0).round().to_int();
    if hoops < 5 || hoops > 10 { throw `hoops must be 5..10, not ${hoops}`; }
    let has_ladder = if s.contains("ladder") && s.ladder != () { s.ladder } else { true };

    let frame_nm = n::opt(s, "frame", "steel");
    let mw = n::paint(n::opt(s, "wood", "wood"));
    let mf = n::paint(frame_nm);
    let mr = n::paint(n::opt(s, "roof", "slate"));
    let ir = n::iron();
    let bs = n::bright();

    let r = dia / 2.0;
    let dunnage_h = 180.0;
    let deck_h = 90.0;
    let z_dunnage = lh;
    let z_deck = z_dunnage + dunnage_h;
    let z_bar0 = z_deck + deck_h;
    let z_bar1 = z_bar0 + bh;
    let cone_h = r * 0.56;
    let z_peak = z_bar1 + cone_h;
    let leg_off = r * 0.68;
    let dl = detail_level();

    let m = model();

    // ---- 1. Braced 4-leg steel trestle composed from `structural_column` (Z = 0..z_dunnage)
    let leg = gen("structural_column", #{
        height: z_dunnage,
        section: "ibeam",
        width: 150.0,
        depth: 150.0,
        baseplate: true,
        cap: false,
        bolts: true,
        paint: frame_nm
    });
    for gx in [-1.0, 1.0] {
        for gy in [-1.0, 1.0] {
            m.place(`leg_${gx}_${gy}`, leg.moved([gx * leg_off, gy * leg_off, 0.0]));
        }
    }
    // Horizontal girts & X-bracing diagonals on all 4 trestle bays
    let gz = lh * 0.50;
    for g in [-1.0, 1.0] {
        m.add(n::sq(`girt_x_${g}`, mf, [-leg_off, g * leg_off, gz], [leg_off, g * leg_off, gz], 68.0));
        m.add(n::sq(`girt_y_${g}`, mf, [g * leg_off, -leg_off, gz], [g * leg_off, leg_off, gz], 68.0));
        m.add(rod(`xb_x1_${g}`, mf, [-leg_off, g * leg_off, 80.0], [leg_off, g * leg_off, z_dunnage - 40.0], 20.0, 6));
        m.add(rod(`xb_x2_${g}`, mf, [leg_off, g * leg_off, 80.0], [-leg_off, g * leg_off, z_dunnage - 40.0], 20.0, 6));
        m.add(rod(`xb_y1_${g}`, mf, [g * leg_off, -leg_off, 80.0], [g * leg_off, leg_off, z_dunnage - 40.0], 20.0, 6));
        m.add(rod(`xb_y2_${g}`, mf, [g * leg_off, leg_off, 80.0], [g * leg_off, -leg_off, z_dunnage - 40.0], 20.0, 6));
    }

    // ---- 2. Upper steel dunnage beams & circular timber platform deck
    let d_span = dia * 0.96;
    for g in [-1.0, 1.0] {
        m.add(n::crate(`dunnage_main_${g}`, mf, [0.0, g * leg_off, z_dunnage + dunnage_h * 0.45], d_span, 140.0, dunnage_h * 0.9));
    }
    for i in -2..=2 {
        let bx = i.to_float() * (leg_off * 0.52);
        m.add(n::crate(`dunnage_cross_${i}`, mf, [bx, 0.0, z_dunnage + dunnage_h * 0.95], 90.0, d_span, 80.0));
    }
    let bar_sides = if art_style() == "cartoony" { 16 } else if art_style() == "styled" { 20 } else { 32 };
    m.add(n::drum("timber_deck", mw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], r + 95.0, z_deck, z_bar0, if art_style() == "cartoony" { 16 } else { 24 }));

    // ---- 3. Staved wooden barrel + vertical stave ribs + tensioned iron hoops & turnbuckle lugs
    m.add(lathe("barrel_core", mw, [0.0, 0.0, z_bar0], [0.0, 0.0, 1.0], [
        [0.0, 0.0], [r, 0.0], [r, bh], [0.0, bh]
    ], bar_sides));
    let n_staves = std::style_count(18, 18, 12);
    for i in 0..n_staves {
        let a = 2.0 * PI() * i.to_float() / n_staves.to_float();
        let sx = (r - 2.0) * a.cos();
        let sy = (r - 2.0) * a.sin();
        m.add(n::crate(`stave_rib_${i}`, mw, [sx, sy, z_bar0 + bh / 2.0], 24.0, 26.0, bh - 40.0)
            .turned([sx, sy, z_bar0 + bh / 2.0], [0.0, 0.0, 1.0], a * 180.0 / PI()));
    }
    for i in 0..hoops {
        let t = i.to_float() / (hoops - 1).to_float();
        let hz = z_bar0 + 110.0 + (bh - 220.0) * (t * t * 0.55 + t * 0.45);
        m.add(n::band(`hoop_${i}`, ir, [0.0, 0.0, hz - 22.0], [0.0, 0.0, 1.0], r - 6.0, r + 26.0, 0.0, 44.0, bar_sides));
        let la = 0.8 + i.to_float() * 0.72;
        let r_hoop = (r + 10.0) * (PI() / bar_sides.to_float()).cos();
        let lx = r_hoop * la.cos();
        let ly = r_hoop * la.sin();
        if dl >= 1 {
            let lug = hw::bevel_box(`hoop_lug_${i}`, bs, [lx, ly, hz], 74.0, 60.0, 62.0, 3.0)
                .turned([lx, ly, hz], [0.0, 0.0, 1.0], la * 180.0 / PI());
            m.add(lug);
            let tx = -la.sin(); let ty = la.cos();
            let rad_out = [la.cos(), la.sin(), 0.0];
            let lp = [lx + rad_out[0] * 22.0, ly + rad_out[1] * 22.0, hz];
            m.add(rod(`hoop_rod_${i}`, bs, [lp[0] - tx * 52.0, lp[1] - ty * 52.0, hz], [lp[0] + tx * 52.0, lp[1] + ty * 52.0, hz], 8.5, 8));
            m.add(hw::bolt_washer(`hoop_nut_a_${i}`, ir, [lp[0] + tx * 34.0, lp[1] + ty * 34.0, hz], [tx, ty, 0.0], 18.0, 12.0));
            m.add(hw::bolt_washer(`hoop_nut_b_${i}`, ir, [lp[0] - tx * 34.0, lp[1] - ty * 34.0, hz], [-tx, -ty, 0.0], 18.0, 12.0));
        } else {
            m.add(n::crate(`hoop_lug_${i}`, bs, [lx, ly, hz], 72.0, 56.0, 58.0)
                .turned([lx, ly, hz], [0.0, 0.0, 1.0], la * 180.0 / PI()));
        }
    }

    // ---- 4. Overhanging conical tar-paper roof + finial vent cap
    let roof_r = r + 185.0;
    m.add(lathe("conical_roof", mr, [0.0, 0.0, z_bar1], [0.0, 0.0, 1.0], [
        [0.0, -20.0], [roof_r, -20.0], [roof_r, 38.0], [r * 0.14, cone_h - 40.0], [0.0, cone_h]
    ], bar_sides));
    if dl >= 1 {
        m.add(n::band("finial_collar", ir, [0.0, 0.0, z_peak - 52.0], [0.0, 0.0, 1.0], 38.0, 118.0, 0.0, 44.0, 16));
    }
    m.add(rod("roof_finial", ir, [0.0, 0.0, z_peak - 30.0], [0.0, 0.0, z_peak + 170.0], 42.0, if dl >= 2 { 18 } else { 12 }));
    m.add(lathe("finial_cap", ir, [0.0, 0.0, z_peak + 160.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [95.0, 0.0], [0.0, 82.0]], if dl >= 2 { 18 } else { 12 }));

    // ---- 5. Central hollow insulated riser pipe + bolted floor flange
    let rp = 165.0;
    let rsides = if dl >= 2 { 22 } else { 14 };
    m.add(hollow_tube("riser_pipe", mf, [[0.0, 0.0, 32.0], [0.0, 0.0, z_deck + 20.0]], rp, 26.0, rsides));
    m.add(n::band("riser_flange", ir, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], rp - 26.0, rp + 62.0, 0.0, 36.0, rsides));
    if dl >= 1 {
        m.add(n::ring("riser_bolt", bs, [0.0, 0.0, 36.0], [0.0, 0.0, 1.0], rp + 36.0, 8, 22.0, 14.0));
    }

    // ---- 6. Side steel access ladder composed from `ladder_section` (mounted flush against -Y barrel wall)
    if has_ladder {
        let lad = gen("ladder_section", #{
            height: z_bar1 + 220.0,
            width: std::ladder_width(),
            standoff: std::ladder_standoff(),
            rung_pitch: std::ladder_rung_pitch(),
            cage: false,
            ties: [z_deck + 45.0, z_bar0 + bh * 0.45, z_bar1 - 140.0],
            paint: frame_nm,
            rungs: "bright"
        });
        // Place ladder back plane at Y = -r so ties anchor cleanly into barrel (-r) and deck (-(r+95))
        m.place("access_ladder", lad.moved([0.0, -r, 0.0]));
    }

    m.port("riser_bottom", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "pipe", size: 250.0, gender: "sym", radius: rp });
    m.report("water_tank", #{ diameter: dia, barrel_h: bh, leg_h: lh, total_h: z_peak + 242.0, hoops: hoops });
    m
}
