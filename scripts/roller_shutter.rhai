// Industrial galvanized slatted warehouse rolling loading-bay shutter door with bolted U-channel side guides,
// overhead sheet-steel coil hood box, interlocking horizontal slats, bottom T-bar astragal + rubber seal + pull handles,
// side key-switch or hand-chain hoist, and vertical slide motion (MOTION_0_slide).
// Fits opening [-w/2..+w/2], Y in [-t/2..+t/2] (exterior face at -Y), Z in [0..h].
import "_works" as n;
import "_arch" as arch;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "an industrial rolling warehouse loading-bay shutter with bolted side guide channels, overhead hood box, profiled steel slats and vertical slide motion",
       fits: #{ kind: "door", min: [1200, 120, 1800], max: [4500, 450, 4000], clear: 400, trim: 80, styles: ["industrial", "old works"], ports: ["opening_mount"] },
       moves: "the slatted steel curtain slides vertically inside the side guide tracks",
       units: "mm",
       fields: #{
           box: "[opening width, wall thickness, opening height] in mm ([2600, 250, 2700])",
           open: "fraction raised, 0.0 fully shut to 0.85 open (0.0)",
           curtain: "paint of the interlocking shutter slats (galv)",
           frame: "paint of the side guide channels, hood box and bottom bar (steel)",
           hoist: "switch, chain, or none (switch)",
           seed: "not used"
       },
       example: #{ box: [2600, 250, 2700], open: 0.30, curtain: "galv", frame: "steel", hoist: "switch" } }
}

fn make(s) {
    n::fields(s, ["box", "open", "curtain", "frame", "hoist"]);
    let b = if s.contains("box") && s.box != () { s.box.map(|x| num(x)) } else { [2600.0, 250.0, 2700.0] };
    if b.len() != 3 { throw `box must be [width, thickness, height] in mm, not ${b}`; }
    let w = b[0]; let t = b[1]; let h = b[2];
    if w < 1200.0 || w > 4500.0 || t < 120.0 || t > 450.0 || h < 1800.0 || h > 4000.0 {
        throw `roller_shutter expects width 1200..4500, thickness 120..450, height 1800..4000, not ${b}`;
    }
    let open = n::opt(s, "open", 0.0);
    if open < 0.0 || open > 0.85 { throw `open must be 0.0..0.85, not ${open}`; }
    let hoist = n::opt(s, "hoist", "switch");
    if hoist != "switch" && hoist != "chain" && hoist != "none" {
        throw `hoist must be switch, chain, or none; not ${hoist}`;
    }

    let mc = n::paint(n::opt(s, "curtain", "galv"));
    let mf = n::paint(n::opt(s, "frame", "steel"));
    let rub = n::rubber();
    let bs = n::bright();
    let br = n::brass();
    let ir = n::iron();

    let hw = w / 2.0;
    let ye = -t / 2.0;          // exterior wall plane
    let track_y = ye - 42.0;    // curtain plane sits mounted on exterior jamb face
    let track_d = 68.0;
    let track_w = 72.0;
    let hood_h = 340.0;
    let hood_d = 340.0;

    let m = model();
    let fixed = [];
    let mv = [];
    let dl = detail_level();

    // ---- 1. Bolted U-channel side guide tracks (left via K2 profile_sweep along +Z, right via K4 mirrored)
    // Along +Z: local x = +Y (wall depth), local y = -X (so positive y is toward -X outer edge, negative y is toward opening center).
    let wall_t = 12.0;
    let hd = track_d / 2.0;
    let ch_sec = [
        [-hd, 0.0],
        [-hd, track_w],
        [hd, track_w],
        [hd, 0.0],
        [hd - wall_t, 0.0],
        [hd - wall_t, track_w - 22.0],
        [-hd + wall_t, track_w - 22.0],
        [-hd + wall_t, 0.0]
    ];
    let track_l = profile_sweep("guide_left", mf, ch_sec, [[-hw + 20.0, track_y, 0.0], [-hw + 20.0, track_y, h]], false);
    fixed.push(track_l);
    fixed.push(track_l.mirrored([1.0, 0.0, 0.0]).named("guide_right"));
    // Mounting flange backing strip + anchor bolts along each jamb (mirrored)
    let fl_l = n::crate("jamb_flange_l", mf, [-hw - track_w / 2.0, ye - 6.0, h / 2.0], track_w + 36.0, 12.0, h);
    fixed.push(fl_l);
    fixed.push(fl_l.mirrored([1.0, 0.0, 0.0]).named("jamb_flange_r"));
    let n_bolts = (h / 520.0).round().to_int();
    if n_bolts < 3 { n_bolts = 3; }
    for i in 0..n_bolts {
        let bz = 220.0 + (h - 440.0) * i.to_float() / (n_bolts - 1).to_float();
        if dl >= 1 {
            fixed.append(hw::bolt_washer(`jamb_bolt_l_${i}`, bs, [-hw - track_w + 14.0, ye - 12.0, bz], [0.0, -1.0, 0.0], 18.0, 10.0));
            fixed.append(hw::bolt_washer(`jamb_bolt_r_${i}`, bs, [hw + track_w - 14.0, ye - 12.0, bz], [0.0, -1.0, 0.0], 18.0, 10.0));
        } else {
            let bl = n::hex(`jamb_bolt_l_${i}`, bs, [-hw - track_w + 14.0, ye - 12.0, bz], [0.0, -1.0, 0.0], 20.0, 10.0);
            fixed.push(bl);
            fixed.push(bl.mirrored([1.0, 0.0, 0.0]).named(`jamb_bolt_r_${i}`));
        }
    }

    // ---- 2. Overhead coil hood box (sloped top shed + bolted end plates + shaft bearing bosses)
    let hood_w = w + 2.0 * track_w + 48.0;
    // Hood profile in [proj_out_toward_minus_y, height_up]: sloped top lid sheds rain away from wall
    let hood_sec = [
        [0.0, 0.0],
        [hood_d, 0.0],
        [hood_d, hood_h - 48.0],
        [0.0, hood_h]
    ];
    fixed.push(arch::trim_run_x("hood_box", mf, hood_sec, -hood_w / 2.0, hood_w / 2.0, ye, h));
    // Heavy bolted end plates + bearing bosses on left & right of hood box (mirrored)
    if dl >= 1 {
        let ep_l = hw::bevel_box("hood_end_l", mf, [-hood_w / 2.0 - 8.0, ye - hood_d / 2.0, h + hood_h / 2.0 - 12.0], 18.0, hood_d + 18.0, hood_h - 12.0, 3.0);
        fixed.push(ep_l);
        fixed.push(ep_l.mirrored([1.0, 0.0, 0.0]).named("hood_end_r"));
        let bsides = if dl >= 2 { 20 } else { 14 };
        let brg_l = lathe("hood_bearing_l", ir, [-hood_w / 2.0 - 14.0, ye - hood_d * 0.52, h + hood_h * 0.48], [-1.0, 0.0, 0.0], [
            [0.0, -2.0], [54.0, -2.0], [54.0, 12.0], [42.0, 16.0], [42.0, 28.0], [24.0, 32.0], [24.0, 42.0], [0.0, 42.0]
        ], bsides);
        fixed.push(brg_l);
        fixed.push(brg_l.mirrored([1.0, 0.0, 0.0]).named("hood_bearing_r"));
        for gy in [-1.0, 1.0] {
            for gz in [-1.0, 1.0] {
                fixed.append(hw::bolt_washer(`hood_bl_${gy}_${gz}`, bs, [-hood_w / 2.0 - 17.0, ye - hood_d * 0.5 + gy * (hood_d * 0.36), h + hood_h * 0.46 + gz * (hood_h * 0.34)], [-1.0, 0.0, 0.0], 13.0, 7.0));
                fixed.append(hw::bolt_washer(`hood_br_${gy}_${gz}`, bs, [hood_w / 2.0 + 17.0, ye - hood_d * 0.5 + gy * (hood_d * 0.36), h + hood_h * 0.46 + gz * (hood_h * 0.34)], [1.0, 0.0, 0.0], 13.0, 7.0));
            }
        }
    } else {
        let ep_l = n::crate("hood_end_l", mf, [-hood_w / 2.0 - 8.0, ye - hood_d / 2.0, h + hood_h / 2.0 - 12.0], 16.0, hood_d + 16.0, hood_h - 12.0);
        fixed.push(ep_l);
        fixed.push(ep_l.mirrored([1.0, 0.0, 0.0]).named("hood_end_r"));
        let brg_l = rod("hood_bearing_l", ir, [-hood_w / 2.0 - 14.0, ye - hood_d * 0.52, h + hood_h * 0.48], [-hood_w / 2.0 - 42.0, ye - hood_d * 0.52, h + hood_h * 0.48], 44.0, 12);
        fixed.push(brg_l);
        fixed.push(brg_l.mirrored([1.0, 0.0, 0.0]).named("hood_bearing_r"));
    }

    // ---- 3. Moving slatted steel curtain (slides cleanly inside guide channels with 6 mm clearance)
    let clear_h = h - 18.0;
    let lift = (open * clear_h).round();
    let vis_h = clear_h - lift; // visible curtain span below hood box
    let slat_pitch = if art_style() == "cartoony" { 105.0 } else { 78.0 };
    let bbar_h = 82.0;          // bottom T-bar astragal height
    let seal_h = 20.0;          // black rubber floor weatherseal height
    let slat_z0 = lift + seal_h + bbar_h;
    let slat_span = clear_h - slat_z0;
    let slat_w = w + 16.0;      // engages 8 mm inside each guide channel while staying 14 mm clear of channel back wall

    // Build single closed corrugated horizontal-slat curtain polygon in YZ (extruded along X) so all slats form one clean manifold mesh
    if slat_span > 40.0 {
        let n_slats = (slat_span / slat_pitch).round().to_int();
        if n_slats < 1 { n_slats = 1; }
        let sp = slat_span / n_slats.to_float();
        let yf = track_y - 14.0;   // front crest
        let yb = track_y + 12.0;   // back face (10 mm clear of guide channel walls)
        let ym = track_y - 4.0;    // slat joint groove
        // 2D polygon in [y, z] extruded along +X by slat_w
        let poly = [[yb, slat_z0]];
        for i in 0..n_slats {
            let za = slat_z0 + i.to_float() * sp;
            poly.push([ym, za + 0.08 * sp]);
            poly.push([yf, za + 0.25 * sp]);
            poly.push([yf, za + 0.78 * sp]);
            poly.push([ym, za + 0.94 * sp]);
        }
        poly.push([yb, slat_z0 + slat_span]);
        // Extrude in local XY (x -> Y, y -> Z) along +Z by slat_w, rotate so local Z -> +X, local X -> +Y, local Y -> +Z
        // Wait: use trim_run_x directly! Profile in [proj_out_toward_minus_y, height_up_z] swept along X from -slat_w/2 to +slat_w/2!
        let prof = [[-(yb - track_y), 0.0]];
        for i in 0..n_slats {
            let za = i.to_float() * sp;
            prof.push([4.0, za + 0.08 * sp]);
            prof.push([15.0, za + 0.25 * sp]);
            prof.push([15.0, za + 0.78 * sp]);
            prof.push([4.0, za + 0.94 * sp]);
        }
        prof.push([-(yb - track_y), slat_span]);
        mv.push(arch::trim_run_x("curtain_slats", mc, prof, -slat_w / 2.0, slat_w / 2.0, track_y, slat_z0));
    }

    // Heavy bottom T-bar astragal + black rubber floor weatherseal
    if dl >= 1 {
        mv.push(hw::bevel_box("bottom_bar", mf, [0.0, track_y, lift + seal_h + bbar_h / 2.0], slat_w, 34.0, bbar_h, 3.0));
        mv.push(hw::bevel_box("bottom_flange", mf, [0.0, track_y - 4.0, lift + seal_h + 7.0], slat_w - 60.0, 54.0, 14.0, 2.5));
    } else {
        mv.push(n::crate("bottom_bar", mf, [0.0, track_y, lift + seal_h + bbar_h / 2.0], slat_w, 34.0, bbar_h));
        mv.push(n::crate("bottom_flange", mf, [0.0, track_y - 4.0, lift + seal_h + 7.0], slat_w - 60.0, 54.0, 14.0));
    }
    mv.push(n::crate("bottom_seal", rub, [0.0, track_y, lift + seal_h / 2.0], w - 20.0, 24.0, seal_h));

    // Twin galvanized pull handles + center brass lock cylinder on bottom bar
    let hx = n::lo(w * 0.28, 620.0);
    let hz = lift + seal_h + bbar_h * 0.55;
    let pull_l = tube("pull_left", bs, [[-hx - 65.0, track_y - 16.0, hz], [-hx - 65.0, track_y - 54.0, hz], [-hx + 65.0, track_y - 54.0, hz], [-hx + 65.0, track_y - 16.0, hz]], 8.0, if dl >= 2 { 10 } else { 8 });
    mv.push(pull_l);
    mv.push(pull_l.mirrored([1.0, 0.0, 0.0]).named("pull_right"));
    if dl >= 1 {
        mv.push(hw::bevel_box("lock_escutcheon", br, [0.0, track_y - 19.0, hz], 48.0, 8.0, 56.0, 2.0));
        for gz in [-1.0, 1.0] {
            mv.push(rod(`lock_screw_${gz}`, bs, [0.0, track_y - 22.0, hz + gz * 20.0], [0.0, track_y - 26.0, hz + gz * 20.0], 3.5, 8));
        }
    } else {
        mv.push(n::crate("lock_escutcheon", br, [0.0, track_y - 19.0, hz], 48.0, 6.0, 54.0));
    }
    mv.push(rod("lock_cylinder", br, [0.0, track_y - 20.0, hz], [0.0, track_y - 28.0, hz], 11.0, if dl >= 2 { 14 } else { 10 }));

    // ---- 4. Optional side hoist (key-switch control box or hand-chain loop on right jamb)
    if hoist == "switch" {
        let sx = hw + track_w + 110.0;
        let sz = 1350.0;
        fixed.push(n::cast("key_switch_box", ir, [sx, ye - 32.0, sz], 92.0, 64.0, 150.0, 5.0));
        fixed.push(rod("key_switch_up", n::paint("oxblood"), [sx, ye - 62.0, sz + 28.0], [sx, ye - 74.0, sz + 28.0], 14.0, 10));
        fixed.push(rod("key_switch_dn", n::slate(), [sx, ye - 62.0, sz - 24.0], [sx, ye - 74.0, sz - 24.0], 14.0, 10));
        fixed.push(tube("switch_conduit", n::galv(), [[sx, ye - 22.0, sz + 72.0], [sx, ye - 22.0, h + 110.0], [hw + track_w + 16.0, ye - 22.0, h + 110.0]], 11.0, 8));
    } else if hoist == "chain" {
        let cx = hood_w / 2.0 + 36.0;
        let cy = ye - hood_d * 0.52;
        let cz_top = h + hood_h * 0.48;
        let cz_bot = 1150.0;
        let r_ch = 58.0;
        fixed.push(rod("chain_pocket_wheel", ir, [cx - 14.0, cy, cz_top], [cx + 14.0, cy, cz_top], r_ch, 14));
        let pts = [];
        for i in 0..7 {
            let a = PI() * i.to_float() / 6.0;
            pts.push([cx, cy + r_ch * a.cos(), cz_top + r_ch * a.sin()]);
        }
        for i in 0..7 {
            let a = PI() + PI() * i.to_float() / 6.0;
            pts.push([cx, cy + r_ch * a.cos(), cz_bot + r_ch * a.sin()]);
        }
        fixed.push(loop_tube("hoist_chain", bs, pts, 5.5, 6));
        fixed.push(n::crate("chain_cleat", mf, [hw + track_w + 55.0, ye - 26.0, 1280.0], 36.0, 52.0, 95.0));
    }

    m.add(fixed);
    m.add(mv);
    m.slides(mv, [0.0, track_y, lift], [0.0, 0.0, 1.0], -lift, 14.0);
    m.port("opening_mount", [0.0, 0.0, h / 2.0], [0.0, 1.0, 0.0], #{ kind: "opening", size: w, gender: "male", radius: t / 2.0 });
    m.report("shutter", #{ width: w, height: h, open_fraction: open, lift_mm: lift, hoist: hoist });
    m
}
