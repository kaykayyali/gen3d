// Modular industrial warehouse street-frontage wall bay (Panel B archetype: corrugated steel & exposed steel I-beam columns
// over a heavy cast-concrete/masonry lower dado plinth on the 4000 x 3600 x 250 mm bay grid).
// Spans X in [-w/2..+w/2], Y in [-t/2..+t/2] (exterior face at -Y), Z in [0..h].
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "archetype",
       makes: "a modular industrial warehouse wall bay with concrete lower dado, corrugated steel cladding, exposed I-beam columns, roof coping, conduit and snap-port cutouts",
       fits: #{ kind: "wall_bay", min: [1800, 150, 2600], max: [6000, 450, 5000], styles: ["industrial", "old works"], ports: ["bay_left", "bay_right", "bay_top"] },
       units: "mm",
       fields: #{
           box: "[bay width, wall thickness, floor-to-floor height] in mm ([4000, 250, 3600])",
           layout: "clerestory, shutter, door_window, or solid (clerestory)",
           cladding: "paint of the upper corrugated cladding (galv)",
           frame: "paint of the exposed steel I-beam columns, girts and roof coping (steel)",
           dado: "paint of the lower masonry/concrete wall and dado plinth (concrete)",
           dado_height: "height of lower concrete dado in mm, 0 for full-height corrugated (900)",
           conduit: "true to add exterior galvanized electrical conduit and junction box (true)",
           seed: "not used: bays snap identically along a street"
       },
       places: #{
           sign_band: "site sign_band on the exterior header fascia for workshop signage",
           awning_mount: "site awning_mount on the exterior face for a street_awning"
       },
       example: #{ box: [4000, 250, 3600], layout: "clerestory", cladding: "galv", frame: "steel", dado: "concrete" } }
}

fn make(s) {
    n::fields(s, ["box", "layout", "cladding", "frame", "dado", "dado_height", "conduit"]);
    let b = if s.contains("box") && s.box != () { s.box.map(|x| num(x)) } else { [4000.0, 250.0, 3600.0] };
    if b.len() != 3 { throw `box must be [width, thickness, height] in mm, not ${b}`; }
    let w = b[0]; let t = b[1]; let h = b[2];
    if w < 1800.0 || w > 6000.0 || t < 150.0 || t > 450.0 || h < 2600.0 || h > 5000.0 {
        throw `workshop_wall_bay expects width 1800..6000, thickness 150..450, height 2600..5000, not ${b}`;
    }
    let layout = n::opt(s, "layout", "clerestory");
    if layout != "clerestory" && layout != "shutter" && layout != "door_window" && layout != "solid" {
        throw `layout must be clerestory, shutter, door_window, or solid; not ${layout}`;
    }
    let dado_h = n::opt(s, "dado_height", 900.0);
    if dado_h < 0.0 || dado_h > h - 1200.0 {
        throw `dado_height must be 0..${h - 1200.0}, not ${dado_h}`;
    }
    let has_conduit = if s.contains("conduit") && s.conduit != () { s.conduit } else { true };

    let clad_nm = n::opt(s, "cladding", "galv");
    let frame_nm = n::opt(s, "frame", "steel");
    let dado_nm = n::opt(s, "dado", "concrete");
    let mc = n::paint(clad_nm);
    let mf = n::paint(frame_nm);
    let md = n::paint(dado_nm);

    let hw = w / 2.0;
    let ye = -t / 2.0;               // exterior masonry wall face
    let col_w = 180.0;               // exposed I-beam flange width along X
    let col_d = t + 44.0;            // stands 22 mm proud of both exterior and interior faces
    let col_x = hw - col_w / 2.0;    // edge column centerline inside [-hw..+hw]
    let clear_l = -hw + col_w;       // clear cladding span between edge I-beams
    let clear_r = hw - col_w;
    let clear_w = clear_r - clear_l;
    let coping_h = 160.0;
    let clad_top = h - coping_h;
    let pitch = arch::rib_pitch();
    let rdepth = arch::rib_depth();
    let base_t = 12.0;

    let m = model();

    // ---- 1. Structural 250 mm core wall with exact K1 cutouts (concave outer for ground openings, inner holes for windows)
    // Core wall terminates at `clad_top` so the steel `roof_fascia` beam caps it cleanly with zero coplanar z-fighting on rear/top faces.
    let outer = [[-hw, 0.0], [hw, 0.0], [hw, clad_top], [-hw, clad_top]];
    let holes = [];
    // Track opening rectangles [x0, x1, z0, z1] so cladding and dado stop cleanly at openings
    let win_open = ();
    let door_open = ();

    if layout == "clerestory" {
        let ow = n::lo(w - 900.0, 2800.0);
        let oh = n::lo(950.0, h * 0.27);
        let oz0 = h - coping_h - oh - 320.0;
        let oz1 = oz0 + oh;
        holes.push(arch::rect2(0.0, (oz0 + oz1) / 2.0, ow, oh));
        win_open = [-ow / 2.0, ow / 2.0, oz0, oz1];
        m.port("opening_window", [0.0, 0.0, (oz0 + oz1) / 2.0], [0.0, -1.0, 0.0], #{ kind: "opening", size: ow, gender: "female", radius: t / 2.0 });
    } else if layout == "shutter" {
        let ow = n::lo(w - 1100.0, 2600.0);
        let oh = n::lo(h - 700.0, 2700.0);
        outer = [
            [-hw, 0.0], [-ow / 2.0, 0.0], [-ow / 2.0, oh], [ow / 2.0, oh], [ow / 2.0, 0.0],
            [hw, 0.0], [hw, clad_top], [-hw, clad_top]
        ];
        door_open = [-ow / 2.0, ow / 2.0, 0.0, oh];
        m.port("opening_shutter", [0.0, 0.0, oh / 2.0], [0.0, -1.0, 0.0], #{ kind: "opening", size: ow, gender: "female", radius: t / 2.0 });
    } else if layout == "door_window" {
        let dw = n::lo(1000.0, clear_w * 0.34);
        let dh = n::lo(2150.0, h - 750.0);
        let dx0 = clear_l + 220.0;
        let dx1 = dx0 + dw;
        outer = [
            [-hw, 0.0], [dx0, 0.0], [dx0, dh], [dx1, dh], [dx1, 0.0],
            [hw, 0.0], [hw, clad_top], [-hw, clad_top]
        ];
        door_open = [dx0, dx1, 0.0, dh];
        m.port("opening_door", [(dx0 + dx1) / 2.0, 0.0, dh / 2.0], [0.0, -1.0, 0.0], #{ kind: "opening", size: dw, gender: "female", radius: t / 2.0 });
        let rem_l = dx1 + 260.0;
        let rem_r = clear_r - 200.0;
        if rem_r - rem_l >= 700.0 {
            let ww = n::lo(1500.0, rem_r - rem_l);
            let wcx = (rem_l + rem_r) / 2.0;
            let wz0 = n::hi(dado_h + 120.0, 1050.0);
            let wz1 = n::lo(wz0 + 1350.0, clad_top - 260.0);
            if wz1 - wz0 >= 500.0 {
                holes.push(arch::rect2(wcx, (wz0 + wz1) / 2.0, ww, wz1 - wz0));
                win_open = [wcx - ww / 2.0, wcx + ww / 2.0, wz0, wz1];
                m.port("opening_window", [wcx, 0.0, (wz0 + wz1) / 2.0], [0.0, -1.0, 0.0], #{ kind: "opening", size: ww, gender: "female", radius: t / 2.0 });
            }
        }
    }

    m.add(arch::wall_poly_with_holes("core_wall", md, outer, holes, t));

    // ---- 2. Exposed steel I-beam edge columns composed from `structural_column`
    let edge_col = gen("structural_column", #{
        height: clad_top,
        section: "ibeam",
        width: col_w,
        depth: col_d,
        baseplate: true,
        cap: false,
        bolts: true,
        paint: frame_nm
    });
    m.place("col_left", edge_col.moved([-col_x, 0.0, 0.0]));
    m.place("col_right", edge_col.moved([col_x, 0.0, 0.0]));

    // ---- 3. Lower exterior concrete dado plinth + sloped concrete drip cap
    let dl = detail_level();
    let clad_z0 = 0.0;
    if dado_h > 0.0 {
        clad_z0 = dado_h + 52.0;
        let dado_t = 28.0; // stands 28 mm proud of core wall on street side
        let cap_sec = [[0.0, 0.0], [dado_t + 16.0, 0.0], [dado_t + 16.0, 26.0], [0.0, 52.0]];
        if door_open == () {
            if dl >= 1 {
                m.add(hw::bevel_box("dado_plinth", md, [0.0, ye - dado_t / 2.0, dado_h / 2.0], clear_w, dado_t, dado_h, 4.0));
            } else {
                m.add(n::crate("dado_plinth", md, [0.0, ye - dado_t / 2.0, dado_h / 2.0], clear_w, dado_t, dado_h));
            }
            m.add(arch::trim_run_x("dado_cap", md, cap_sec, clear_l, clear_r, ye, dado_h));
        } else {
            let dx0 = door_open[0]; let dx1 = door_open[1];
            if dx0 - clear_l > 40.0 {
                let lw = dx0 - clear_l;
                if dl >= 1 {
                    m.add(hw::bevel_box("dado_plinth_l", md, [(clear_l + dx0) / 2.0, ye - dado_t / 2.0, dado_h / 2.0], lw, dado_t, dado_h, 4.0));
                } else {
                    m.add(n::crate("dado_plinth_l", md, [(clear_l + dx0) / 2.0, ye - dado_t / 2.0, dado_h / 2.0], lw, dado_t, dado_h));
                }
                m.add(arch::trim_run_x("dado_cap_l", md, cap_sec, clear_l, dx0, ye, dado_h));
            }
            if clear_r - dx1 > 40.0 {
                let rw = clear_r - dx1;
                if dl >= 1 {
                    m.add(hw::bevel_box("dado_plinth_r", md, [(dx1 + clear_r) / 2.0, ye - dado_t / 2.0, dado_h / 2.0], rw, dado_t, dado_h, 4.0));
                } else {
                    m.add(n::crate("dado_plinth_r", md, [(dx1 + clear_r) / 2.0, ye - dado_t / 2.0, dado_h / 2.0], rw, dado_t, dado_h));
                }
                m.add(arch::trim_run_x("dado_cap_r", md, cap_sec, dx1, clear_r, ye, dado_h));
            }
        }
    }

    // ---- 4. Upper corrugated steel wall cladding bands (cleanly framing around openings with zero overlap)
    if layout == "solid" {
        m.add(arch::corrugated_wall_band("clad_main", mc, clear_l, clear_r, ye, clad_z0, clad_top, pitch, rdepth, base_t));
        // Intermediate steel horizontal girt + vertical stiffener mullion on solid bay
        let gz = clad_z0 + (clad_top - clad_z0) * 0.52;
        m.add(n::crate("mid_girt", mf, [0.0, ye - base_t - rdepth - 14.0, gz], clear_w, 28.0, 90.0));
        m.add(profile_sweep("mid_stiffener", mf, arch::column_ibeam_section(100.0, 76.0, 10.0, 8.0), [[0.0, ye - 38.0, clad_z0], [0.0, ye - 38.0, clad_top]], false));
    } else if layout == "clerestory" {
        let wx0 = win_open[0]; let wx1 = win_open[1]; let wz0 = win_open[2]; let wz1 = win_open[3];
        // Lower full-width band below clerestory sill
        if wz0 - clad_z0 > 60.0 {
            m.add(arch::corrugated_wall_band("clad_below", mc, clear_l, clear_r, ye, clad_z0, wz0 - 45.0, pitch, rdepth, base_t));
        }
        // Left & right side bands flanking clerestory
        if wx0 - clear_l > 60.0 {
            m.add(arch::corrugated_wall_band("clad_left", mc, clear_l, wx0 - 10.0, ye, wz0 - 45.0, wz1 + 45.0, pitch, rdepth, base_t));
        }
        if clear_r - wx1 > 60.0 {
            m.add(arch::corrugated_wall_band("clad_right", mc, wx1 + 10.0, clear_r, ye, wz0 - 45.0, wz1 + 45.0, pitch, rdepth, base_t));
        }
        // Upper header band above clerestory lintel
        if clad_top - (wz1 + 45.0) > 40.0 {
            m.add(arch::corrugated_wall_band("clad_head", mc, clear_l, clear_r, ye, wz1 + 45.0, clad_top, pitch, rdepth, base_t));
        }
        // Heavy steel sill flashing and drip lintel header spanning the full bay (Panel B horizontal lines)
        let sill_sec = [[0.0, 0.0], [rdepth + 46.0, 0.0], [rdepth + 46.0, 18.0], [0.0, 45.0]];
        m.add(arch::trim_run_x("clerestory_sill_band", mf, sill_sec, clear_l, clear_r, ye, wz0 - 45.0));
        let head_sec = [[0.0, 0.0], [rdepth + 40.0, 0.0], [rdepth + 40.0, 45.0], [0.0, 45.0]];
        m.add(arch::trim_run_x("clerestory_head_band", mf, head_sec, clear_l, clear_r, ye, wz1));
    } else if layout == "shutter" {
        let sx0 = door_open[0]; let sx1 = door_open[1]; let sh = door_open[3];
        if sx0 - clear_l > 60.0 {
            m.add(arch::corrugated_wall_band("clad_jamb_l", mc, clear_l, sx0 - 15.0, ye, clad_z0, sh, pitch, rdepth, base_t));
        }
        if clear_r - sx1 > 60.0 {
            m.add(arch::corrugated_wall_band("clad_jamb_r", mc, sx1 + 15.0, clear_r, ye, clad_z0, sh, pitch, rdepth, base_t));
        }
        if clad_top - (sh + 120.0) > 40.0 {
            m.add(arch::corrugated_wall_band("clad_header", mc, clear_l, clear_r, ye, sh + 120.0, clad_top, pitch, rdepth, base_t));
        }
        // Heavy steel box lintel over loading-bay shutter
        if dl >= 1 {
            m.add(hw::bevel_box("shutter_lintel", mf, [0.0, ye - (rdepth + 32.0) / 2.0, sh + 60.0], clear_w, rdepth + 32.0, 120.0, 4.0));
        } else {
            m.add(n::crate("shutter_lintel", mf, [0.0, ye - (rdepth + 32.0) / 2.0, sh + 60.0], clear_w, rdepth + 32.0, 120.0));
        }
        // Concrete/steel corner wheel-guard bumper posts flanking the shutter jambs (mirrored)
        let bsides = if dl >= 2 { 20 } else if dl == 1 { 16 } else { 12 };
        let guard_l = rod("bollard_l", mf, [sx0 - 110.0, ye - 110.0, 0.0], [sx0 - 110.0, ye - 110.0, 720.0], 52.0, bsides);
        m.add(guard_l);
        m.add(guard_l.mirrored([1.0, 0.0, 0.0]).named("bollard_r"));
        if dl >= 1 {
            let bp_l = hw::bevel_box("bollard_bp_l", mf, [sx0 - 110.0, ye - 110.0, 10.0], 150.0, 150.0, 20.0, 3.0);
            m.add(bp_l);
            m.add(bp_l.mirrored([1.0, 0.0, 0.0]).named("bollard_bp_r"));
            let cap_l = lathe("bollard_cap_l", mf, [sx0 - 110.0, ye - 110.0, 718.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [54.0, 0.0], [54.0, 14.0], [34.0, 34.0], [0.0, 42.0]], bsides);
            m.add(cap_l);
            m.add(cap_l.mirrored([1.0, 0.0, 0.0]).named("bollard_cap_r"));
        }
    } else if layout == "door_window" {
        let dx0 = door_open[0]; let dx1 = door_open[1]; let dh = door_open[3];
        if dx0 - clear_l > 50.0 {
            m.add(arch::corrugated_wall_band("clad_far_l", mc, clear_l, dx0 - 10.0, ye, clad_z0, clad_top, pitch, rdepth, base_t));
        }
        // Above door header
        if clad_top - (dh + 70.0) > 40.0 {
            m.add(arch::corrugated_wall_band("clad_above_door", mc, dx0 - 10.0, dx1 + 10.0, ye, dh + 70.0, clad_top, pitch, rdepth, base_t));
        }
        m.add(n::crate("door_lintel", mf, [(dx0 + dx1) / 2.0, ye - (rdepth + 26.0) / 2.0, dh + 35.0], (dx1 - dx0) + 120.0, rdepth + 26.0, 70.0));
        if win_open != () {
            let wx0 = win_open[0]; let wx1 = win_open[1]; let wz0 = win_open[2]; let wz1 = win_open[3];
            if wx0 - (dx1 + 10.0) > 40.0 {
                m.add(arch::corrugated_wall_band("clad_mid_pier", mc, dx1 + 10.0, wx0 - 10.0, ye, clad_z0, clad_top, pitch, rdepth, base_t));
            }
            if wz0 - clad_z0 > 40.0 {
                m.add(arch::corrugated_wall_band("clad_win_below", mc, wx0 - 10.0, wx1 + 10.0, ye, clad_z0, wz0 - 40.0, pitch, rdepth, base_t));
            }
            if clad_top - (wz1 + 50.0) > 40.0 {
                m.add(arch::corrugated_wall_band("clad_win_above", mc, wx0 - 10.0, wx1 + 10.0, ye, wz1 + 50.0, clad_top, pitch, rdepth, base_t));
            }
            if clear_r - (wx1 + 10.0) > 40.0 {
                m.add(arch::corrugated_wall_band("clad_far_r", mc, wx1 + 10.0, clear_r, ye, clad_z0, clad_top, pitch, rdepth, base_t));
            }
            m.add(n::crate("win_lintel", mf, [(wx0 + wx1) / 2.0, ye - (rdepth + 26.0) / 2.0, wz1 + 25.0], (wx1 - wx0) + 100.0, rdepth + 26.0, 50.0));
            m.add(n::crate("win_sill", md, [(wx0 + wx1) / 2.0, ye - (rdepth + 36.0) / 2.0, wz0 - 20.0], (wx1 - wx0) + 100.0, rdepth + 36.0, 40.0));
        } else if clear_r - (dx1 + 10.0) > 40.0 {
            m.add(arch::corrugated_wall_band("clad_right_all", mc, dx1 + 10.0, clear_r, ye, clad_z0, clad_top, pitch, rdepth, base_t));
        }
    }

    // ---- 5. Roofline stepped steel coping & fascia beam spanning full width [-hw..+hw] (K2 profile_sweep)
    let fascia_sec = [
        [-t, 0.0], [rdepth + 56.0, 0.0], [rdepth + 56.0, 44.0],
        [rdepth + 74.0, 44.0], [rdepth + 74.0, coping_h], [-t, coping_h]
    ];
    m.add(arch::trim_run_x("roof_fascia", mf, fascia_sec, -hw, hw, ye, clad_top));

    // ---- 6. Exterior galvanized electrical conduit run + composed `electrical_box` junction box
    if has_conduit {
        let cx = clear_r - 135.0;
        let cy = ye - base_t - rdepth;
        let bz = n::hi(dado_h + 420.0, 1450.0);
        m.site("conduit_mount", [0.0, -1.0, 0.0], [cx, cy, bz], [140.0, 180.0]);
        let jbox = gen("electrical_box", #{ size: [130.0, 165.0, 74.0], style: "junction", glands: "both", paint: "iron", trim: "bright" });
        m.on_site("junction_box", jbox, "conduit_mount", #{ sink: 18.0 });
        let conduit_y = cy - 19.0;
        let rise_top = clad_top - 110.0;
        if rise_top > bz + 200.0 {
            m.add(tube("conduit_riser", n::galv(), [[cx, conduit_y, bz + 82.0], [cx, conduit_y, rise_top], [cx - 260.0, conduit_y, rise_top]], 14.0, 8));
            for frac in [0.28, 0.68] {
                let sz = bz + 82.0 + (rise_top - bz - 82.0) * frac;
                if dl >= 1 {
                    m.add(hw::bevel_box(`conduit_clip_${frac}`, mf, [cx, conduit_y + 14.0, sz], 58.0, 26.0, 24.0, 2.2));
                    for gx in [-1.0, 1.0] {
                        m.add(hw::bolt_washer(`conduit_bolt_${frac}_${gx}`, n::bright(), [cx + gx * 20.0, conduit_y + 1.0, sz], [0.0, -1.0, 0.0], 10.0, 6.0));
                    }
                } else {
                    m.add(n::crate(`conduit_clip_${frac}`, mf, [cx, conduit_y + 14.0, sz], 54.0, 26.0, 22.0));
                }
            }
        }
        if bz > 350.0 {
            m.add(tube("conduit_drop", n::galv(), [[cx, conduit_y, bz - 82.0], [cx, conduit_y, 180.0], [cx, ye + 10.0, 180.0]], 14.0, 8));
        }
    }

    // ---- 7. Modular snap ports & mounting sites
    m = arch::add_bay_ports(m, w, h, t);
    m.site("sign_band", [0.0, -1.0, 0.0], [0.0, ye - rdepth - 76.0, clad_top + coping_h * 0.55], [w * 0.65, coping_h * 0.65]);
    m.site("awning_mount", [0.0, -1.0, 0.0], [0.0, ye - rdepth - 14.0, n::lo(h - 700.0, 2550.0)], [clear_w * 0.85, 220.0]);
    m.report("bay_grid", #{ width: w, thickness: t, height: h, layout: layout, dado_height: dado_h });
    m
}
