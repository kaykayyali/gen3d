// Modular industrial warehouse roof bay (4000 x 4000 mm grid, bottom Z = 0 snaps directly to workshop_wall_bay.bay_top).
// Supports flat parapet (with steel coping cap, scupper notch, and optional skylight/hatch cutout) as well as low-pitch
// corrugated steel shed and gable roofs with ridge cap, fascia bargeboards, and exposed steel purlins/beams.
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "archetype",
       makes: "a modular warehouse roof bay supporting flat parapet (with coping, scupper and optional opening cutout) or low-pitch corrugated shed/gable roofs",
       fits: #{ kind: "roof_bay", min: [2000, 2000, 150], max: [6000, 6000, 2800], styles: ["industrial", "old works"], ports: ["bay_bottom", "bay_left", "bay_right", "eave_front"] },
       units: "mm",
       fields: #{
           box: "[bay width X, bay depth Y, structural deck thickness Z] in mm ([4000, 4000, 200])",
           mode: "flat, shed, or gable (flat)",
           pitch: "roof slope in degrees for shed/gable, 5 to 25 (12)",
           parapet_h: "parapet height above deck in mm for flat mode, 300 to 1200 (550)",
           parapets: "which flat edges carry parapet walls: front, sides, back, all, or none (front)",
           opening: "optional deck cutout: none, skylight, or hatch (none)",
           deck: "paint of the concrete deck and parapet masonry (concrete)",
           roof: "paint of the corrugated shed/gable roof sheets (galv)",
           trim: "paint of steel coping caps, ridge caps, bargeboards and beams (steel)",
           seed: "not used"
       },
       places: #{ roof_deck: "site roof_deck on the top flat slab for skylights, hatches, AC units or water tanks" },
       example: #{ box: [4000, 4000, 200], mode: "flat", parapet_h: 550, parapets: "front", opening: "skylight" } }
}

fn make(s) {
    n::fields(s, ["box", "mode", "pitch", "parapet_h", "parapets", "opening", "deck", "roof", "trim"]);
    let b = if s.contains("box") && s.box != () { s.box.map(|x| num(x)) } else { [4000.0, 4000.0, 200.0] };
    if b.len() != 3 { throw `box must be [width, depth, deck_t] in mm, not ${b}`; }
    let w = b[0]; let d = b[1]; let dt = b[2];
    if w < 2000.0 || w > 6000.0 || d < 2000.0 || d > 6000.0 || dt < 150.0 || dt > 300.0 {
        throw `warehouse_roof_bay expects width/depth 2000..6000 and deck_t 150..300, not ${b}`;
    }
    let mode = n::opt(s, "mode", "flat");
    if mode != "flat" && mode != "shed" && mode != "gable" { throw `mode must be flat, shed, or gable; not ${mode}`; }
    let pitch = n::opt(s, "pitch", 12.0);
    if pitch < 5.0 || pitch > 25.0 { throw `pitch must be 5..25 degrees, not ${pitch}`; }
    let ph = n::opt(s, "parapet_h", 550.0);
    if ph < 300.0 || ph > 1200.0 { throw `parapet_h must be 300..1200 mm, not ${ph}`; }
    let parapets = n::opt(s, "parapets", "front");
    if parapets != "front" && parapets != "sides" && parapets != "back" && parapets != "all" && parapets != "none" {
        throw `parapets must be front, sides, back, all, or none; not ${parapets}`;
    }
    let opening = n::opt(s, "opening", "none");
    if opening != "none" && opening != "skylight" && opening != "hatch" {
        throw `opening must be none, skylight, or hatch; not ${opening}`;
    }

    let md = n::paint(n::opt(s, "deck", "concrete"));
    let mr = n::paint(n::opt(s, "roof", "galv"));
    let mt = n::paint(n::opt(s, "trim", "steel"));

    let hw = w / 2.0;
    let hd = d / 2.0;
    let pt = 250.0; // matches workshop_wall_bay thickness exactly
    let dl = detail_level();
    let m = model();

    // ---- 1. Structural deck slab (extruded with optional exact hole cutout for skylight/hatch)
    let outer_xy = [[-hw, -hd], [hw, -hd], [hw, hd], [-hw, hd]];
    let holes = [];
    if opening == "skylight" && mode == "flat" {
        let ow = n::lo(1160.0, w - 1200.0);
        let od = n::lo(1160.0, d - 1200.0);
        holes.push(arch::rect2(0.0, 0.0, ow, od));
        m.port("opening_skylight", [0.0, 0.0, dt], [0.0, 0.0, 1.0], #{ kind: "roof_opening", size: ow, gender: "female", radius: ow / 2.0 });
    } else if opening == "hatch" && mode == "flat" {
        let ow = n::lo(914.0, w - 1200.0);
        let od = n::lo(762.0, d - 1200.0);
        holes.push(arch::rect2(0.0, 0.0, ow, od));
        m.port("opening_hatch", [0.0, 0.0, dt], [0.0, 0.0, 1.0], #{ kind: "roof_opening", size: ow, gender: "female", radius: ow / 2.0 });
    }
    m.add(extrude("deck_slab", md, outer_xy, holes, dt));

    // ---- 2. Roof silhouette: flat parapet OR pitched corrugated shed/gable
    if mode == "flat" {
        let has_front = parapets == "front" || parapets == "all";
        let has_back = parapets == "back" || parapets == "all";
        let has_sides = parapets == "sides" || parapets == "all";
        let cope_h = 68.0;
        let wall_h = ph - cope_h; // terminates cleanly under coping cap -> zero coplanar z-fighting
        let cope_sec = [
            [-28.0, 0.0], [pt + 28.0, 0.0], [pt + 28.0, 28.0],
            [pt + 16.0, cope_h], [-16.0, cope_h], [-28.0, 28.0]
        ];

        // Front street parapet (-Y) with centered scupper drain notch
        if has_front {
            let sc_w = 280.0;
            let sc_h = n::lo(150.0, wall_h * 0.45);
            let f_outer = [
                [-hw, 0.0], [hw, 0.0], [hw, wall_h],
                [sc_w / 2.0, wall_h], [sc_w / 2.0, wall_h - sc_h],
                [-sc_w / 2.0, wall_h - sc_h], [-sc_w / 2.0, wall_h], [-hw, wall_h]
            ];
            let f_wall = extrude("parapet_front", md, f_outer, [], pt)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([0.0, -hd + pt, dt]);
            m.add(f_wall);
            // Dark steel coping cap spanning full width (leaves tiny drip lip below scupper bottom via trim_run_x)
            m.add(arch::trim_run_x("coping_front", mt, cope_sec, -hw, hw, -hd + pt, dt + wall_h));
            if dl >= 1 {
                for sx in [-hw * 0.48, hw * 0.48] {
                    m.add(hw::bevel_box(`cope_splice_f_${sx}`, mt, [sx, -hd + pt * 0.5, dt + wall_h + cope_h + 4.0], 84.0, pt + 48.0, 14.0, 2.5));
                }
            }
            // Steel scupper liner chute projecting 55 mm proud of exterior face
            m.add(n::crate("scupper_lip", mt, [0.0, -hd - 24.0, dt + wall_h - sc_h - 10.0], sc_w + 32.0, 64.0, 20.0));
            if dl >= 1 {
                for g in [-1.0, 1.0] {
                    m.add(rod(`scupper_bar_${g}`, mt, [g * sc_w * 0.24, -hd - 10.0, dt + wall_h - sc_h - 4.0], [g * sc_w * 0.24, -hd - 10.0, dt + wall_h + 6.0], 6.0, 8));
                }
            }
        }

        // Back parapet (+Y)
        if has_back {
            m.add(n::crate("parapet_back", md, [0.0, hd - pt / 2.0, dt + wall_h / 2.0], w, pt, wall_h));
            m.add(arch::trim_run_x("coping_back", mt, cope_sec, -hw, hw, hd, dt + wall_h));
        }

        // Side parapets (-X and +X), shortened at ends already occupied by front/back parapets to avoid overlap
        if has_sides {
            let y0 = if has_front { -hd + pt } else { -hd };
            let y1 = if has_back { hd - pt } else { hd };
            let sy_len = y1 - y0;
            if sy_len > 100.0 {
                let s_l = n::crate("parapet_left", md, [-hw + pt / 2.0, (y0 + y1) / 2.0, dt + wall_h / 2.0], pt, sy_len, wall_h);
                m.add(s_l);
                m.add(s_l.mirrored([1.0, 0.0, 0.0]).named("parapet_right"));
                let sc_l = arch::trim_run_x("coping_left", mt, cope_sec, y0, y1, 0.0, dt + wall_h)
                    .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                    .moved([-hw + pt, 0.0, 0.0]);
                m.add(sc_l);
                m.add(sc_l.mirrored([1.0, 0.0, 0.0]).named("coping_right"));
            }
        }
        m.site("roof_deck", [0.0, 0.0, 1.0], [0.0, if has_front && !has_back { pt * 0.5 } else { 0.0 }, dt], [w - 900.0, d - 900.0]);
    } else if mode == "shed" {
        let rad = pitch * PI() / 180.0;
        let rise = d * rad.tan();
        let eave_ov = 260.0;
        let total_d = d + eave_ov;
        let slope_len = total_d / rad.cos();
        let rib_p = arch::rib_pitch();
        let rib_d = arch::rib_depth();
        let sheet_t = 14.0;
        let z_eave = dt + 140.0;
        let z_high = z_eave + rise;

        // Sloped corrugated roof deck rising from front (-hd - eave_ov) up to back (+hd)
        let roof = arch::corrugated_roof_sheet("shed_roof", mr, w + 16.0, slope_len, rib_p, rib_d, sheet_t)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], pitch)
            .moved([0.0, hd, z_high]);
        m.add(roof);

        // Front & back steel fascia beams + triangular side gable walls (mirrored left->right)
        m.add(n::crate("eave_fascia", mt, [0.0, -hd - eave_ov + 14.0, z_eave - eave_ov * rad.tan() + 18.0], w + 24.0, 28.0, 130.0));
        m.add(n::crate("back_fascia", mt, [0.0, hd - 20.0, (dt + z_high) / 2.0], w, 40.0, z_high - dt));
        let side_poly = [[-hd, dt], [hd, dt], [hd, z_high], [-hd, z_eave]];
        let side_l = extrude("shed_side_l", md, side_poly, [], 180.0)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], -90.0)
            .moved([-hw + 180.0, 0.0, 0.0]);
        m.add(side_l);
        m.add(side_l.mirrored([1.0, 0.0, 0.0]).named("shed_side_r"));
        // Steel bargeboard trim capping side edges
        m.add(n::crate("ridge_cap", mt, [0.0, hd - 32.0, z_high + rib_d + sheet_t + 16.0], w + 48.0, 130.0, 32.0));
    } else {
        // Gable mode: two symmetric pitched corrugated slopes meeting at Y = 0 ridge
        let rad = pitch * PI() / 180.0;
        let rise = hd * rad.tan();
        let eave_ov = 260.0;
        let half_span = hd + eave_ov;
        let slope_len = half_span / rad.cos();
        let rib_p = arch::rib_pitch();
        let rib_d = arch::rib_depth();
        let sheet_t = 14.0;
        let z_eave = dt + 140.0;
        let z_ridge = z_eave + rise;

        // Front half slope (-Y) + mirrored back half slope (+Y)
        let front_slope = arch::corrugated_roof_sheet("gable_slope_f", mr, w + 16.0, slope_len, rib_p, rib_d, sheet_t)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], pitch)
            .moved([0.0, 0.0, z_ridge]);
        m.add(front_slope);
        m.add(front_slope.mirrored([0.0, 1.0, 0.0]).named("gable_slope_b"));

        // Stepped ridge cap spanning full width over peak seam (K2 profile_sweep)
        let ridge_sec = [
            [-140.0, -32.0], [-140.0, 0.0], [0.0, 56.0], [140.0, 0.0], [140.0, -32.0], [0.0, 20.0]
        ];
        m.add(arch::trim_run_x("gable_ridge_cap", mt, ridge_sec, -hw - 16.0, hw + 16.0, 0.0, z_ridge + rib_d + sheet_t - 6.0));
        if dl >= 1 {
            let cap_l = hw::bevel_box("gable_ridge_cap_l", mt, [-hw - 20.0, 0.0, z_ridge + rib_d + sheet_t + 10.0], 18.0, 290.0, 52.0, 2.5);
            m.add(cap_l);
            m.add(cap_l.mirrored([1.0, 0.0, 0.0]).named("gable_ridge_cap_r"));
        }

        // Eave fascia beams (front mirrored to back)
        let f_z = z_eave - eave_ov * rad.tan() + 18.0;
        let fascia_f = n::crate("gable_fascia_f", mt, [0.0, -hd - eave_ov + 14.0, f_z], w + 24.0, 28.0, 128.0);
        m.add(fascia_f);
        m.add(fascia_f.mirrored([0.0, 1.0, 0.0]).named("gable_fascia_b"));

        // Triangular masonry/concrete gable infill walls on left & right edges (mirrored)
        let tri_poly = [[-hd, dt], [hd, dt], [hd, z_eave], [0.0, z_ridge], [-hd, z_eave]];
        let g_l = extrude("gable_end_l", md, tri_poly, [], 200.0)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], -90.0)
            .moved([-hw + 200.0, 0.0, 0.0]);
        m.add(g_l);
        m.add(g_l.mirrored([1.0, 0.0, 0.0]).named("gable_end_r"));
    }

    m.port("bay_bottom", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "arch_stack", size: w, gender: "sym", radius: pt / 2.0 });
    m.port("bay_left", [-hw, 0.0, dt / 2.0], [-1.0, 0.0, 0.0], #{ kind: "arch_bay", size: dt, gender: "sym", radius: hd });
    m.port("bay_right", [hw, 0.0, dt / 2.0], [1.0, 0.0, 0.0], #{ kind: "arch_bay", size: dt, gender: "sym", radius: hd });
    m.port("eave_front", [0.0, -hd, dt], [0.0, -1.0, 0.0], #{ kind: "gutter_mount", size: w, gender: "female", radius: 80.0 });
    m.report("roof_bay", #{ width: w, depth: d, deck_t: dt, mode: mode, opening: opening });
    m
}
