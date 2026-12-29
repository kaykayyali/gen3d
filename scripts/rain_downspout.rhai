// Exterior commercial warehouse rainwater conductor / downspout assembly:
// flared collector hopper head (K3 loft_frames), hollow round or rectangular swan-neck pipe (hollow_tube / profile_sweep),
// beaded slip-joint collars, bolted wall standoff straps, and bottom kick-out splash shoe or drain boot.
// Wall mounting plane at Y = 0, pipe stands proud toward exterior -Y, bottom at Z = 0, top hopper rim at Z = height.
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "an exterior warehouse rainwater downspout with flared collector hopper, hollow swan-neck pipe, slip-joint collars, wall standoff straps and discharge shoe",
       fits: #{ kind: "downspout", min: [120, 120, 1200], max: [400, 600, 6000], styles: ["industrial", "old works"], ports: ["eave_inlet", "wall_mount"] },
       units: "mm",
       fields: #{
           height: "total vertical height from ground to hopper rim in mm (3400)",
           radius: "pipe outer radius in mm (48)",
           offset: "upper swan-neck overhang offset outward from wall in mm (180)",
           section: "round (hollow cylindrical pipe) or square (rectangular sheet-metal downspout) (round)",
           shoe: "kickout (angled splash discharge) or drain (vertical ground drain boot) (kickout)",
           paint: "paint of the sheet-metal pipe and hopper (galv)",
           brackets: "paint of the wall standoff strap brackets (steel)",
           seed: "not used"
       },
       example: #{ height: 3400, radius: 48, offset: 180, section: "round", shoe: "kickout", paint: "galv" } }
}

fn make(s) {
    n::fields(s, ["height", "radius", "offset", "section", "shoe", "paint", "brackets"]);
    let h = n::opt(s, "height", 3400.0);
    let r = n::opt(s, "radius", 48.0);
    let off = n::opt(s, "offset", 180.0);
    if h < 1200.0 || h > 6000.0 { throw `height must be 1200..6000 mm, not ${h}`; }
    if r < 30.0 || r > 80.0 { throw `radius must be 30..80 mm, not ${r}`; }
    if off < 60.0 || off > 400.0 { throw `offset must be 60..400 mm, not ${off}`; }
    let sec_kind = n::opt(s, "section", "round");
    if sec_kind != "round" && sec_kind != "square" { throw `section must be round or square, not ${sec_kind}`; }
    let shoe = n::opt(s, "shoe", "kickout");
    if shoe != "kickout" && shoe != "drain" { throw `shoe must be kickout or drain, not ${shoe}`; }

    let mp = n::paint(n::opt(s, "paint", "galv"));
    let mb = n::paint(n::opt(s, "brackets", "steel"));
    let bs = n::bright();
    let ir = n::iron();

    let standoff = r + 32.0;        // pipe centerline distance from wall Y = 0
    let y_run = -standoff;          // vertical pipe centerline Y
    let y_eave = y_run - off;       // upper eave collector centerline Y
    let hopper_h = 220.0;
    let z_hop_bot = h - hopper_h;
    let swan_drop = n::lo(off * 1.15, 320.0);
    let z_swan_bot = z_hop_bot - swan_drop - 60.0;
    let z_shoe_bend = if shoe == "kickout" { 240.0 } else { 140.0 };
    let wall_t = n::hi(5.0, r * 0.14);
    let dl = detail_level();
    let psides = if dl >= 2 { 22 } else if art_style() == "cartoony" { 10 } else if art_style() == "styled" { 12 } else { 18 };

    let m = model();

    // ---- 1. Main pipe path (swan-neck at top -> straight vertical run -> bottom kick-out shoe or ground boot)
    let pts = [];
    if shoe == "kickout" {
        pts.push([0.0, y_run - r * 2.4, 82.0]);
        pts.push([0.0, y_run, z_shoe_bend]);
    } else {
        pts.push([0.0, y_run, 100.0]);
    }
    pts.push([0.0, y_run, z_swan_bot]);
    pts.push([0.0, y_eave, z_hop_bot - 60.0]);
    pts.push([0.0, y_eave, z_hop_bot + 14.0]);

    if sec_kind == "round" {
        m.add(hollow_tube("conductor_pipe", mp, pts, r, wall_t, psides));
    } else {
        // Rectangular architectural downspout swept via K2 profile_sweep (outer solid box profile)
        let sq_sec = arch::rect2(0.0, 0.0, r * 1.85, r * 1.85);
        m.add(profile_sweep("conductor_pipe", mp, sq_sec, pts, false));
    }

    // Ground cast-iron drain boot (when shoe == "drain") or flared splash rim (when shoe == "kickout")
    if shoe == "drain" {
        let prof = if dl >= 1 {
            [[0.0, 0.0], [r * 1.58, 0.0], [r * 1.58, 22.0], [r * 1.44, 34.0], [r * 1.28, 38.0],
             [r * 1.28, 76.0], [r * 1.38, 82.0], [r * 1.38, 94.0], [r * 1.28, 100.0],
             [r * 1.28, 128.0], [r * 1.44, 134.0], [r * 1.44, 152.0], [0.0, 152.0]]
        } else {
            [[0.0, 0.0], [r * 1.55, 0.0], [r * 1.55, 28.0], [r * 1.28, 36.0], [r * 1.28, 128.0], [r * 1.42, 134.0], [r * 1.42, 152.0], [0.0, 152.0]]
        };
        m.add(lathe("drain_boot", ir, [0.0, y_run, 0.0], [0.0, 0.0, 1.0], prof, psides));
    } else {
        // Beaded discharge lip collar at kick-out mouth
        let p0 = pts[0]; let p1 = pts[1];
        let d_out = vunit(vsub(p0, p1));
        m.add(n::band("shoe_lip", mp, vadd(p0, vmul(d_out, -24.0)), d_out, r - wall_t * 0.6, r + 6.0, 0.0, 26.0, psides));
    }

    // ---- 2. Flared collector hopper head at top eave via K3 loft_frames (box rim tapering to throat)
    let hop_top_w = r * 5.2;
    let hop_top_d = r * 3.8;
    let hop_mid_w = r * 4.4;
    let hop_mid_d = r * 3.1;
    let hop_bot_w = r * 2.25;
    let hop_bot_d = r * 2.25;
    let hop_rings = [
        [[0.0, y_eave, z_hop_bot], [0.0, 0.0, 1.0], arch::rect2(0.0, 0.0, hop_bot_d, hop_bot_w)],
        [[0.0, y_eave, z_hop_bot + hopper_h * 0.42], [0.0, 0.0, 1.0], arch::rect2(0.0, 0.0, hop_mid_d, hop_mid_w)],
        [[0.0, y_eave, h - 22.0], [0.0, 0.0, 1.0], arch::rect2(0.0, 0.0, hop_top_d, hop_top_w)],
        [[0.0, y_eave, h], [0.0, 0.0, 1.0], arch::rect2(0.0, 0.0, hop_top_d + 24.0, hop_top_w + 24.0)]
    ];
    m.add(loft_frames("collector_hopper", mp, hop_rings, true));
    // Dark leaf-screen recess plate inside hopper rim
    m.add(n::crate("hopper_screen", ir, [0.0, y_eave, h + 2.0], hop_top_w - 28.0, hop_top_d - 28.0, 6.0));
    // Hopper rear wall-mounting bracket strap back to facade Y = 0
    let stay_y_front = y_eave + 12.0;
    let stay_y_back = -5.0;
    let stay_d = stay_y_back - stay_y_front;
    let stay_cy = 0.5 * (stay_y_front + stay_y_back);
    if dl >= 1 {
        m.add(hw::bevel_box("hopper_stay", mb, [0.0, stay_cy, h - 55.0], 38.0, stay_d, 28.0, 2.5));
        m.add(hw::bevel_box("hopper_wall_plate", mb, [0.0, -7.0, h - 55.0], 100.0, 14.0, 68.0, 2.5));
        for gx in [-1.0, 1.0] {
            m.add(hw::bolt_washer(`hopper_bolt_${gx}`, bs, [gx * 34.0, -14.0, h - 55.0], [0.0, -1.0, 0.0], 14.0, 8.0));
        }
    } else {
        m.add(n::crate("hopper_stay", mb, [0.0, stay_cy, h - 55.0], 36.0, stay_d, 28.0));
        m.add(n::crate("hopper_wall_plate", mb, [0.0, -6.0, h - 55.0], 96.0, 12.0, 64.0));
    }

    // ---- 3. Slip-joint beaded collars & bolted wall standoff strap brackets along vertical shaft
    let run_z0 = z_shoe_bend + 260.0;
    let run_z1 = z_swan_bot - 140.0;
    let run_len = run_z1 - run_z0;
    let n_br = if run_len > 200.0 { (run_len / 950.0).ceiling().to_int() + 1 } else { 1 };
    if n_br < 2 { n_br = 2; }
    for i in 0..n_br {
        let bz = if run_len > 120.0 { run_z0 + run_len * i.to_float() / (n_br - 1).to_float() } else { (z_shoe_bend + z_swan_bot) / 2.0 };
        // Pipe strap collar
        if sec_kind == "round" {
            m.add(n::band(`strap_ring_${i}`, mb, [0.0, y_run, bz - 16.0], [0.0, 0.0, 1.0], r - 2.0, r + 9.0, 0.0, 32.0, psides));
        } else if dl >= 1 {
            m.add(hw::bevel_box(`strap_ring_${i}`, mb, [0.0, y_run, bz], r * 1.85 + 18.0, r * 1.85 + 18.0, 32.0, 2.5));
        } else {
            m.add(n::crate(`strap_ring_${i}`, mb, [0.0, y_run, bz], r * 1.85 + 16.0, r * 1.85 + 16.0, 32.0));
        }
        // Standoff shank + wall backing ear plate + twin hex bolts (mirrored left->right)
        let stem_y_front = if sec_kind == "round" { y_run + r + 3.0 } else { y_run + r * 0.925 + 3.0 };
        let stem_y_back = -5.0;
        let stem_d = stem_y_back - stem_y_front;
        let stem_cy = 0.5 * (stem_y_front + stem_y_back);
        if dl >= 1 {
            m.add(hw::bevel_box(`strap_stem_${i}`, mb, [0.0, stem_cy, bz], 28.0, stem_d, 28.0, 2.2));
            m.add(hw::bevel_box(`strap_plate_${i}`, mb, [0.0, -7.0, bz], r * 2.8 + 46.0, 14.0, 48.0, 2.5));
            for gx in [-1.0, 1.0] {
                m.add(hw::bolt_washer(`strap_bolt_${i}_${gx}`, bs, [gx * (r * 1.1 + 14.0), -14.0, bz], [0.0, -1.0, 0.0], 14.0, 8.0));
            }
        } else {
            m.add(n::crate(`strap_stem_${i}`, mb, [0.0, stem_cy, bz], 26.0, stem_d, 28.0));
            m.add(n::crate(`strap_plate_${i}`, mb, [0.0, -7.0, bz], r * 2.8 + 44.0, 14.0, 44.0));
            let bl = n::hex(`strap_bolt_l_${i}`, bs, [-(r * 1.1 + 14.0), -14.0, bz], [0.0, -1.0, 0.0], 16.0, 9.0);
            m.add(bl);
            m.add(bl.mirrored([1.0, 0.0, 0.0]).named(`strap_bolt_r_${i}`));
        }
    }

    // Slip-joint sectional pipe coupling collars midway between brackets
    if run_len > 700.0 {
        let mid_z = (run_z0 + run_z1) / 2.0;
        if sec_kind == "round" {
            m.add(n::band("slip_collar", mp, [0.0, y_run, mid_z - 22.0], [0.0, 0.0, 1.0], r - 1.0, r + 6.0, 0.0, 44.0, psides));
        } else if dl >= 1 {
            m.add(hw::bevel_box("slip_collar", mp, [0.0, y_run, mid_z], r * 1.85 + 12.0, r * 1.85 + 12.0, 44.0, 2.5));
        } else {
            m.add(n::crate("slip_collar", mp, [0.0, y_run, mid_z], r * 1.85 + 10.0, r * 1.85 + 10.0, 44.0));
        }
    }

    m.port("eave_inlet", [0.0, y_eave, h], [0.0, 0.0, 1.0], #{ kind: "gutter", size: r * 2.0, gender: "female", radius: r });
    m.port("wall_mount", [0.0, 0.0, h * 0.5], [0.0, 1.0, 0.0], #{ kind: "wall_mount", size: r * 2.0, gender: "male", radius: r });
    m.report("downspout", #{ height: h, radius: r, offset: off, section: sec_kind, shoe: shoe, brackets: n_br });
    m
}
