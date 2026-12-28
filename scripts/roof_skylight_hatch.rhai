// Curb-mounted industrial warehouse roof skylight or hinged steel ladder-access roof hatch (Bilco/Karp proportions).
// Bottom mounting flange rests at Z = 0 on a roof deck slab.
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a curb-mounted industrial wired-glass roof skylight or hinged steel ladder-access roof hatch with hollow insulated curb and outward mounting flange",
       fits: #{ kind: "roof_curb", min: [600, 600, 180], max: [3000, 2400, 1500], styles: ["industrial", "old works"], ports: ["deck_mount"], swings: true },
       moves: "in hatch mode, the cover lid pivots open on its rear strap hinges",
       units: "mm",
       fields: #{
           kind: "skylight or hatch (skylight)",
           size: "[width X, depth Y] clear opening in mm ([1200, 1200] skylight, [914, 762] hatch)",
           curb_h: "height of insulated steel curb above roof membrane in mm, 150 to 450 (280)",
           open: "hatch lid opening angle in degrees, 0 shut to 95 (0)",
           cols: "vertical mullion bays for skylight, 0 for auto (0)",
           frame: "paint of the steel curb and glazing frame (steel)",
           lid: "paint of the hatch cover lid (galv)",
           seed: "not used"
       },
       example: #{ kind: "hatch", size: [914, 762], curb_h: 305, open: 35, frame: "steel", lid: "galv" } }
}

fn make(s) {
    n::fields(s, ["kind", "size", "curb_h", "open", "cols", "frame", "lid"]);
    let kind = n::opt(s, "kind", "skylight");
    if kind != "skylight" && kind != "hatch" { throw `kind must be skylight or hatch, not ${kind}`; }
    let def_sz = if kind == "hatch" { [914.0, 762.0] } else { [1200.0, 1200.0] };
    let sz = if s.contains("size") && s.size != () { s.size.map(|x| num(x)) } else { def_sz };
    if sz.len() != 2 { throw `size must be [width, depth] in mm, not ${sz}`; }
    let w = sz[0]; let d = sz[1];
    if w < 600.0 || w > 3000.0 || d < 600.0 || d > 2400.0 {
        throw `roof_skylight_hatch expects size 600..3000 x 600..2400 mm, not ${sz}`;
    }
    let ch = n::opt(s, "curb_h", if kind == "hatch" { 305.0 } else { 260.0 });
    if ch < 150.0 || ch > 450.0 { throw `curb_h must be 150..450 mm, not ${ch}`; }
    let deg = n::opt(s, "open", 0.0);
    if deg < 0.0 || deg > 95.0 { throw `open must be 0..95 degrees, not ${deg}`; }

    let frame_nm = n::opt(s, "frame", "steel");
    let mf = n::paint(frame_nm);
    let ml = n::paint(n::opt(s, "lid", "galv"));
    let gl = n::glass();
    let bs = n::bright();
    let br = n::brass();

    let wall_t = 48.0;
    let fl_w = 85.0;
    let ow = w + 2.0 * wall_t;
    let od = d + 2.0 * wall_t;
    let dl = detail_level();
    let m = model();
    let fixed = [];

    // ---- 1. Hollow insulated steel curb + outward base mounting flange with anchor bolts
    let flange_outer = arch::rect2(0.0, 0.0, ow + 2.0 * fl_w, od + 2.0 * fl_w);
    let inner_hole = arch::rect2(0.0, 0.0, w, d);
    fixed.push(extrude("curb_flange", mf, flange_outer, [inner_hole], 16.0));
    let curb_outer = arch::rect2(0.0, 0.0, ow, od);
    fixed.push(extrude("curb_body", mf, curb_outer, [inner_hole], ch));
    // Anchor bolts along base flange corners
    fixed.append(n::corners("flange_bolt", bs, [0.0, 0.0, 16.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], ow + fl_w, od + fl_w, 20.0, 10.0));

    if kind == "skylight" {
        let cols = n::opt(s, "cols", 0.0).round().to_int();
        if cols == 0 {
            cols = (w / 620.0).round().to_int();
            if cols < 2 { cols = 2; }
            if cols > 5 { cols = 5; }
        } else if cols < 1 || cols > 6 {
            throw `cols must be 1..6, not ${cols}`;
        }
        // Closed mitered steel glazing perimeter frame capping the curb (K2 profile_sweep)
        let f_h = 54.0;
        let f_sec = [
            [-12.0, -wall_t - 10.0],
            [f_h, -wall_t - 10.0],
            [f_h, 24.0],
            [0.0, 24.0],
            [0.0, -wall_t],
            [-12.0, -wall_t]
        ];
        // Build clean horizontal mitered frame loop via profile_sweep around XY path at z = ch
        let path = [
            [-ow / 2.0 - 8.0, -od / 2.0 - 8.0, ch],
            [ow / 2.0 + 8.0, -od / 2.0 - 8.0, ch],
            [ow / 2.0 + 8.0, od / 2.0 + 8.0, ch],
            [-ow / 2.0 - 8.0, od / 2.0 + 8.0, ch]
        ];
        // Simple upright perimeter frame members for zero miter twist ambiguity on flat skylights
        let fw = 52.0;
        for g in [-1.0, 1.0] {
            fixed.push(n::crate(`glaze_rail_x_${g}`, mf, [0.0, g * (od / 2.0 - fw / 2.0 + 12.0), ch + 28.0], ow + 24.0, fw, 56.0));
            fixed.push(n::crate(`glaze_rail_y_${g}`, mf, [g * (ow / 2.0 - fw / 2.0 + 12.0), 0.0, ch + 28.0], fw, od - 2.0 * fw + 24.0, 56.0));
        }
        // Raised steel glazing mullions & rabbeted glass panes (+6 mm seated into mullions -> zero loose parts)
        let iw = ow - 2.0 * fw + 24.0;
        let id = od - 2.0 * fw + 24.0;
        let cw = iw / cols.to_float();
        let mull_w = if art_style() == "cartoony" { 40.0 } else { 30.0 };
        for c in 1..cols {
            let mx = -iw / 2.0 + c.to_float() * cw;
            if dl >= 1 {
                fixed.push(hw::bevel_box(`sky_mullion_${c}`, mf, [mx, 0.0, ch + 34.0], mull_w, id, 46.0, 2.5));
                for gy in [-1.0, 1.0] {
                    fixed.append(hw::bolt_washer(`sky_mbolt_${c}_${gy}`, bs, [mx, gy * (id * 0.46), ch + 57.0], [0.0, 0.0, 1.0], 11.0, 6.0));
                }
            } else {
                fixed.push(n::crate(`sky_mullion_${c}`, mf, [mx, 0.0, ch + 34.0], mull_w, id, 46.0));
            }
        }
        for c in 0..cols {
            let px0 = -iw / 2.0 + c.to_float() * cw + if c > 0 { mull_w / 2.0 } else { 0.0 };
            let px1 = -iw / 2.0 + (c + 1).to_float() * cw - if c + 1 < cols { mull_w / 2.0 } else { 0.0 };
            fixed.push(n::crate(`sky_glass_${c}`, gl, [(px0 + px1) / 2.0, 0.0, ch + 26.0], (px1 - px0) + 12.0, id + 12.0, 14.0));
        }
        m.add(fixed);
        m.report("skylight", #{ width: w, depth: d, curb_h: ch, cols: cols });
    } else {
        // Hinged steel roof hatch lid pivoting about rear edge (+Y = ld/2 + 22).
        // The rear hinge axis sits at Z = ch + 10 (top of curb), while the fixed bracket sits below Z = ch - 28
        // so the front & rear downturned rain skirts swing UP cleanly with zero collision across 0..95 deg.
        let lw = ow + 52.0;
        let ld = od + 52.0;
        let lid_t = 34.0;
        let hy = ld / 2.0 + 22.0;
        let hz = ch + 10.0;
        let hinge_o = [0.0, hy, hz];
        let mv = [];
        // Main lid slab + downturned perimeter rain skirt (flush with curb outer edge on front/sides, rear stops at lid edge)
        if dl >= 1 {
            mv.push(hw::bevel_box("hatch_lid", ml, [0.0, 0.0, ch + 10.0 + lid_t / 2.0], lw, ld, lid_t, 4.0));
        } else {
            mv.push(n::crate("hatch_lid", ml, [0.0, 0.0, ch + 10.0 + lid_t / 2.0], lw, ld, lid_t));
        }
        mv.push(n::crate("hatch_skirt_front", ml, [0.0, -(ld / 2.0 - 9.0), ch - 6.0], lw, 18.0, 34.0));
        for g in [-1.0, 1.0] {
            mv.push(n::crate(`hatch_skirt_y_${g}`, ml, [g * (lw / 2.0 - 9.0), 0.0, ch - 6.0], 18.0, ld - 18.0, 34.0));
        }
        // Top stiffening ribs & exterior grab handle
        let n_ribs = if lw > 1200.0 { 3 } else { 2 };
        for i in 0..n_ribs {
            let rx = -lw * 0.28 + lw * 0.56 * i.to_float() / (n_ribs - 1).to_float();
            if dl >= 1 {
                mv.push(hw::bevel_box(`hatch_rib_${i}`, ml, [rx, 0.0, ch + 10.0 + lid_t + 8.0], 46.0, ld - 120.0, 16.0, 2.5));
                for gy in [-1.0, 1.0] {
                    mv.append(hw::bolt_washer(`hatch_rib_b_${i}_${gy}`, bs, [rx, gy * (ld * 0.36), ch + 10.0 + lid_t + 16.0], [0.0, 0.0, 1.0], 10.0, 6.0));
                }
            } else {
                mv.push(n::crate(`hatch_rib_${i}`, ml, [rx, 0.0, ch + 10.0 + lid_t + 8.0], 42.0, ld - 120.0, 16.0));
            }
        }
        mv.push(tube("hatch_pull", bs, [[-80.0, -ld / 2.0 + 75.0, ch + 10.0 + lid_t], [-80.0, -ld / 2.0 + 75.0, ch + 10.0 + lid_t + 48.0], [80.0, -ld / 2.0 + 75.0, ch + 10.0 + lid_t + 48.0], [80.0, -ld / 2.0 + 75.0, ch + 10.0 + lid_t]], 8.0, if dl >= 2 { 10 } else { 8 }));
        if dl >= 1 {
            mv.push(hw::bevel_box("hatch_latch", br, [0.0, -ld / 2.0 - 12.0, ch + 2.0], 56.0, 24.0, 40.0, 2.5));
            // Folded spring-assist damper rails mounted cleanly under the lid frame (pivots with lid, clears curb inner wall)
            let dx_in = w / 2.0 - 42.0;
            for g in [-1.0, 1.0] {
                mv.push(rod(`lid_assist_cyl_${g}`, mf, [g * dx_in, d * 0.24, ch - 8.0], [g * dx_in, -d * 0.08, ch - 8.0], 13.0, 12));
                mv.push(rod(`lid_assist_rod_${g}`, bs, [g * dx_in, -d * 0.08, ch - 8.0], [g * dx_in, -d * 0.34, ch - 8.0], 7.5, 10));
                mv.push(hw::bevel_box(`lid_assist_br_${g}`, mf, [g * dx_in, d * 0.24, ch + 2.0], 24.0, 32.0, 22.0, 2.0));
                mv.push(hw::bevel_box(`lid_assist_tip_${g}`, mf, [g * dx_in, -d * 0.34, ch + 2.0], 24.0, 28.0, 22.0, 2.0));
                // Lower fixed curb anchor brackets seated below the swing arc
                fixed.push(hw::bevel_box(`curb_stop_${g}`, mf, [g * (w / 2.0 - 10.0), 0.0, ch * 0.42], 24.0, 48.0, 42.0, 2.0));
            }
        } else {
            mv.push(n::crate("hatch_latch", br, [0.0, -ld / 2.0 - 12.0, ch + 2.0], 54.0, 24.0, 38.0));
        }
        // Negative angle about +X rotates -Y points (the front of the lid) UPWARD toward +Z!
        let ang = -deg;
        let turned = [];
        for p in mv { turned.push(p.turned(hinge_o, [1.0, 0.0, 0.0], ang)); }
        m.add(fixed);
        m.add(turned);
        // Rear strap hinges composed from Wave 0 `strap_hinge` sub-assembly, folded into the hatch lid's single pivot group
        let h_reach = (hy - od / 2.0) + 18.0;
        let sh_child = gen("strap_hinge", #{
            leaf_len: 85.0,
            leaf_w: 48.0,
            knuckle_r: 14.0,
            knuckle_w: 64.0,
            reach: h_reach,
            drop: 44.0,
            open: deg,
            paint: frame_nm,
            trim: "bright"
        });
        m.place("hinge_l", sh_child.moved([-lw * 0.34, hy, hz]));
        m.place("hinge_r", sh_child.moved([lw * 0.34, hy, hz]));
        let move_group = turned;
        move_group.append(m.take_motion_parts("hinge_l"));
        move_group.append(m.take_motion_parts("hinge_r"));
        m.turns(move_group, hinge_o, [1.0, 0.0, 0.0], -ang, -95.0 - ang);
        m.report("hatch", #{ width: w, depth: d, curb_h: ch, open_deg: deg });
    }

    m.port("deck_mount", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "roof_opening", size: w, gender: "male", radius: w / 2.0 });
    m
}
