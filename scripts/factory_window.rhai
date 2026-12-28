// Industrial rolled-steel multi-pane warehouse / clerestory sash window with mitered perimeter surround,
// sloped exterior sill, T-mullions, recessed glass, and a hinged top-hung awning vent sash (MOTION_0_turn).
// Fits opening [-w/2..+w/2], Y in [-t/2..+t/2] (exterior face at -Y), Z in [0..h].
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "an industrial steel-sash multi-pane clerestory or workshop window with mitered surround, weathered sill, glazing and a hinged awning vent sash",
       fits: #{ kind: "window", min: [600, 100, 500], max: [4000, 450, 2600], styles: ["industrial", "old works"], ports: ["opening_mount"], swings: true },
       moves: "the top-hung awning vent sash tilts outward on its upper hinge",
       units: "mm",
       fields: #{
           box: "[opening width, wall thickness, opening height] in mm ([2800, 250, 900])",
           cols: "number of vertical pane columns, 0 for auto (0)",
           rows: "number of horizontal pane rows, 0 for auto (0)",
           open: "degrees the awning vent tilts outward, 0 shut to 45 (0)",
           frame: "paint of the steel sash and perimeter frame (steel)",
           sill: "paint of the sloped exterior sill (concrete)",
           seed: "not used"
       },
       example: #{ box: [2800, 250, 900], open: 22, frame: "steel", sill: "concrete" } }
}

fn make(s) {
    n::fields(s, ["box", "cols", "rows", "open", "frame", "sill"]);
    let b = if s.contains("box") && s.box != () { s.box.map(|x| num(x)) } else { [2800.0, 250.0, 900.0] };
    if b.len() != 3 { throw `box must be [width, thickness, height] in mm, not ${b}`; }
    let w = b[0]; let t = b[1]; let h = b[2];
    if w < 600.0 || w > 4000.0 || t < 100.0 || t > 450.0 || h < 500.0 || h > 2600.0 {
        throw `factory_window expects width 600..4000, thickness 100..450, height 500..2600, not ${b}`;
    }
    let deg = n::opt(s, "open", 0.0);
    if deg < 0.0 || deg > 45.0 { throw `open must be 0..45 degrees, not ${deg}`; }

    let cols = n::opt(s, "cols", 0.0).round().to_int();
    if cols == 0 {
        cols = (w / 560.0).round().to_int();
        if cols < 2 { cols = 2; }
        if cols > 8 { cols = 8; }
    } else if cols < 1 || cols > 10 {
        throw `cols must be 1..10, not ${cols}`;
    }
    let rows = n::opt(s, "rows", 0.0).round().to_int();
    if rows == 0 {
        rows = (h / 450.0).round().to_int();
        if rows < 1 { rows = 1; }
        if rows > 5 { rows = 5; }
    } else if rows < 1 || rows > 6 {
        throw `rows must be 1..6, not ${rows}`;
    }

    let mf = n::paint(n::opt(s, "frame", "steel"));
    let ms = n::paint(n::opt(s, "sill", "concrete"));
    let gl = n::glass();
    let br = n::brass();
    let bs = n::bright();

    let ye = -t / 2.0;          // exterior wall face
    let yi = t / 2.0;           // interior wall face
    let sash_y = ye + 58.0;     // recessed steel sash centerline
    let frame_w = 42.0;         // perimeter frame width inside opening
    let mull_w = if art_style() == "cartoony" { 34.0 } else { 24.0 };
    let mull_d = 46.0;

    let m = model();
    let fixed = [];
    let mv = [];
    let dl = detail_level();

    // ---- 1. Closed mitered steel perimeter surround frame via K2 profile_sweep (surround_xz)
    // Section in [offset_toward_minus_y, offset_outward_from_opening_center]:
    // Lining spans full wall depth (from -t to +20 mm proud on exterior), exterior flange laps 28 mm onto wall.
    let sec = [
        [-t, 0.0],
        [0.0, 0.0],
        [0.0, 28.0],
        [20.0, 28.0],
        [20.0, -frame_w],
        [-t, -frame_w]
    ];
    fixed.push(arch::surround_xz("perimeter_frame", mf, sec, 0.0, ye, h / 2.0, w, h));
    if dl >= 1 {
        // Chamfered corner gusset plates + bolts on exterior surround flange
        for gx in [-1.0, 1.0] {
            for gz in [0.0, 1.0] {
                let cx = gx * (w / 2.0 - 12.0);
                let cz = if gz == 0.0 { 16.0 } else { h - 16.0 };
                fixed.push(hw::bevel_box(`corner_gus_${gx}_${gz}`, mf, [cx, ye - 23.0, cz], 58.0, 8.0, 58.0, 2.0));
                fixed.append(hw::bolt_washer(`corner_bolt_${gx}_${gz}`, bs, [cx, ye - 27.0, cz], [0.0, -1.0, 0.0], 11.0, 6.0));
            }
        }
    }

    // ---- 2. Sloped weathered exterior sill with drip overhang (K2 profile_sweep via trim_run_x)
    let sill_sec = if dl >= 1 {
        [
            [-t * 0.45, -28.0],
            [76.0, -28.0],
            [76.0, -10.0],
            [68.0, -10.0],
            [68.0, 4.0],
            [74.0, 12.0],
            [0.0, 34.0],
            [-t * 0.45, 34.0]
        ]
    } else {
        [
            [-t * 0.45, -24.0],
            [72.0, -24.0],
            [72.0, 12.0],
            [0.0, 32.0],
            [-t * 0.45, 32.0]
        ]
    };
    fixed.push(arch::trim_run_x("exterior_sill", ms, sill_sec, -w / 2.0 - 42.0, w / 2.0 + 42.0, ye, 0.0));

    // ---- 3. Interior grid bounds inside perimeter frame
    let iw = w - 2.0 * frame_w;
    let ih = h - 2.0 * frame_w;
    let x0 = -iw / 2.0;
    let z0 = frame_w;
    let cw = iw / cols.to_float();
    let rh = ih / rows.to_float();

    // Pick center column (and top or single row) for the operable top-hung awning vent sash
    let vent_c = cols / 2;
    let vent_r = rows - 1;

    // Vertical steel T-mullions
    for c in 1..cols {
        let mx = x0 + c.to_float() * cw;
        fixed.push(n::crate(`mullion_v${c}`, mf, [mx, sash_y, h / 2.0], mull_w, mull_d, ih));
        // Outer T-rib cap on exterior face for crisp industrial shadow line
        fixed.push(n::crate(`mullion_vc${c}`, mf, [mx, sash_y - mull_d / 2.0 - 4.0, h / 2.0], mull_w * 0.48, 8.0, ih));
    }
    // Horizontal steel transoms
    for r in 1..rows {
        let mz = z0 + r.to_float() * rh;
        fixed.push(n::crate(`transom_h${r}`, mf, [0.0, sash_y, mz], iw, mull_d, mull_w));
        fixed.push(n::crate(`transom_hc${r}`, mf, [0.0, sash_y - mull_d / 2.0 - 4.0, mz], iw, 8.0, mull_w * 0.48));
    }

    // ---- 4. Fixed glazing panes (every cell except the operable vent cell)
    for c in 0..cols {
        for r in 0..rows {
            if c == vent_c && r == vent_r { continue; }
            let px0 = x0 + c.to_float() * cw + if c > 0 { mull_w / 2.0 } else { 0.0 };
            let px1 = x0 + (c + 1).to_float() * cw - if c + 1 < cols { mull_w / 2.0 } else { 0.0 };
            let pz0 = z0 + r.to_float() * rh + if r > 0 { mull_w / 2.0 } else { 0.0 };
            let pz1 = z0 + (r + 1).to_float() * rh - if r + 1 < rows { mull_w / 2.0 } else { 0.0 };
            let pw = px1 - px0; let ph = pz1 - pz0;
            if pw > 30.0 && ph > 30.0 {
                // Seat glass 3 mm into the steel mullion/frame rabbet on every side (different material so never merged, zero air gap)
                fixed.push(n::crate(`pane_${c}_${r}`, gl, [(px0 + px1) / 2.0, sash_y + 4.0, (pz0 + pz1) / 2.0], pw + 6.0, 8.0, ph + 6.0));
            }
        }
    }

    // ---- 5. Operable top-hung awning vent sash (tilts outward toward -Y about top hinge axis +X)
    let vx0 = x0 + vent_c.to_float() * cw + if vent_c > 0 { mull_w / 2.0 } else { 0.0 };
    let vx1 = x0 + (vent_c + 1).to_float() * cw - if vent_c + 1 < cols { mull_w / 2.0 } else { 0.0 };
    let vz0 = z0 + vent_r.to_float() * rh + if vent_r > 0 { mull_w / 2.0 } else { 0.0 };
    let vz1 = z0 + (vent_r + 1).to_float() * rh - if vent_r + 1 < rows { mull_w / 2.0 } else { 0.0 };
    let vcx = (vx0 + vx1) / 2.0;
    let vcz = (vz0 + vz1) / 2.0;
    let gap = 6.0;
    let vw = (vx1 - vx0) - 2.0 * gap;
    let vh = (vz1 - vz0) - 2.0 * gap;
    let bar = 20.0;
    let vy = sash_y - 10.0; // vent sash sits slightly proud on exterior side so it swings cleanly outward without clipping fixed mullions

    // Vent sub-frame (4 mitered bars via K2 surround_xz, or crisp outer bars)
    if vw > 80.0 && vh > 80.0 {
        let vsec = [[-16.0, 0.0], [16.0, 0.0], [16.0, -bar], [-16.0, -bar]];
        mv.push(arch::surround_xz("vent_frame", mf, vsec, vcx, vy, vcz, vw, vh));
        mv.push(n::crate("vent_glass", gl, [vcx, vy + 2.0, vcz], vw - 2.0 * bar + 4.0, 8.0, vh - 2.0 * bar + 4.0));
        // Brass cam latch handle mounted on the interior face of the bottom vent rail, scaled to stay strictly inside narrow vents
        let lz = vz0 + gap + bar * 0.65;
        let arm_x = n::lo(48.0, vw * 0.32);
        let base_w = n::lo(32.0, vw * 0.40);
        if dl >= 1 {
            mv.push(hw::bevel_box("vent_latch_base", br, [vcx, vy + 19.0, lz], base_w, 12.0, 18.0, 2.0));
            mv.push(rod("vent_latch_arm", br, [vcx, vy + 23.0, lz], [vcx + arm_x, vy + 36.0, lz + 22.0], 5.5, 10));
            mv.push(lathe("vent_latch_knob", br, [vcx + arm_x, vy + 36.0, lz + 22.0], [0.0, 1.0, 0.5], [[0.0, -2.0], [8.5, -2.0], [9.5, 6.0], [6.5, 12.0], [0.0, 14.0]], 12));
        } else {
            mv.push(n::crate("vent_latch_base", br, [vcx, vy + 19.0, lz], base_w, 12.0, 16.0));
            mv.push(rod("vent_latch_arm", br, [vcx, vy + 23.0, lz], [vcx + arm_x, vy + 36.0, lz + 22.0], 5.5, 8));
        }
        // Upper hinge pins on left & right of vent top rail
        let hinge_o = [vcx, vy - 16.0, vz1 - gap];
        for g in [-1.0, 1.0] {
            let hx = vcx + g * (vw * 0.36);
            mv.push(rod(`vent_hinge_${g}`, bs, [hx - 14.0, hinge_o[1], hinge_o[2]], [hx + 14.0, hinge_o[1], hinge_o[2]], 6.0, if dl >= 2 { 12 } else { 8 }));
        }
        // Rotate vent outward toward -Y: rotating about +X by -deg tilts points below hinge_o (z < hinge_z) toward -Y!
        // Check right-hand rule: +X cross (0, 0, -1) = (0, +1, 0), so negative angle about +X moves (0, 0, -1) toward -Y!
        let ang = -deg;
        let turned = [];
        for p in mv { turned.push(p.turned(hinge_o, [1.0, 0.0, 0.0], ang)); }
        m.add(fixed);
        m.add(turned);
        m.turns(turned, hinge_o, [1.0, 0.0, 0.0], -ang, -45.0 - ang);
        m.report("vent_hinge", #{ point: hinge_o, axis: [1.0, 0.0, 0.0], opened_by: deg });
    } else {
        m.add(fixed);
    }

    m.port("opening_mount", [0.0, 0.0, h / 2.0], [0.0, 1.0, 0.0], #{ kind: "opening", size: w, gender: "male", radius: t / 2.0 });
    m.report("panes", #{ cols: cols, rows: rows, width: w, height: h });
    m
}
