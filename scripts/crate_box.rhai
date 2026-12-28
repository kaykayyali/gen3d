// Modular industrial shipping crate, hinged olive/steel equipment trunk, or ammo can.
// When lidded (open/shut), composes Wave 0 `strap_hinge` x2 folded into 1 unified MOTION_0_turn pivot.
// Bottom sits at Z = 0, centered in XY, front latch faces -Y.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a modular shipping crate, hinged equipment trunk or ammo can with corner bracing, side pull handles, draw-latch clasp and unified strap_hinge lid motion",
       fits: #{ kind: "crate", min: [240, 200, 170], max: [2500, 1700, 1500], styles: ["industrial", "old works"], ports: [], swings: true },
       moves: "when lidded, the top lid pivots open on rear strap hinges",
       units: "mm",
       fields: #{
           size: "[width X, depth Y, height Z] in mm ([800, 520, 460])",
           style: "timber_crate, steel_trunk, or ammo_can (steel_trunk)",
           lid: "open, shut, or none (shut)",
           open_deg: "lid opening angle in degrees, 0 to 115 (0)",
           handles: "true to add recessed/tubular side carry handles (true)",
           latch: "true to add front draw-latch clasp(s) (true)",
           paint: "optional body paint override",
           trim: "optional corner brackets and hardware paint override"
       },
       places: #{
           top: "stackable top surface site",
           inside_floor: "interior floor site when lidded",
           front: "front stencil/label face facing -Y",
           base: "floor contact site at Z = 0"
       },
       example: #{ size: [800, 520, 460], style: "steel_trunk", lid: "open", open_deg: 42, handles: true, latch: true } }
}

fn make(s) {
    n::fields(s, ["size", "style", "lid", "open_deg", "handles", "latch", "paint", "trim"]);
    let sz = if s.contains("size") && s.size != () { s.size.map(|x| num(x)) } else { [800.0, 520.0, 460.0] };
    if sz.len() != 3 { throw `size must be [width, depth, height] in mm, not ${sz}`; }
    let w = sz[0]; let d = sz[1]; let h = sz[2];
    if w < 250.0 || w > 2400.0 || d < 220.0 || d > 1600.0 || h < 180.0 || h > 1400.0 {
        throw `size must be 250..2400 x 220..1600 x 180..1400 mm, not ${sz}`;
    }
    let style_k = n::opt(s, "style", "steel_trunk");
    if style_k != "timber_crate" && style_k != "steel_trunk" && style_k != "ammo_can" {
        throw `style must be timber_crate, steel_trunk, or ammo_can; not ${style_k}`;
    }
    let lid_k = n::opt(s, "lid", "shut");
    if lid_k != "open" && lid_k != "shut" && lid_k != "none" { throw `lid must be open, shut, or none; not ${lid_k}`; }
    let deg = if lid_k == "open" { n::opt(s, "open_deg", 40.0) } else if lid_k == "shut" { n::opt(s, "open_deg", 0.0) } else { 0.0 };
    if deg < 0.0 || deg > 115.0 { throw `open_deg must be 0..115, not ${deg}`; }
    let has_handles = if s.contains("handles") && s.handles != () { s.handles } else { true };
    let has_latch = if s.contains("latch") && s.latch != () { s.latch } else { true };

    let def_p = if style_k == "timber_crate" { "wood" } else if style_k == "ammo_can" { "oxblood" } else { "steel" };
    let def_t = if style_k == "timber_crate" { "steel" } else { "iron" };
    let trim_nm = n::opt(s, "trim", def_t);
    let mb = n::paint(n::opt(s, "paint", def_p));
    let mt = n::paint(trim_nm);
    let bs = n::bright();
    let dl = detail_level();

    let wall_t = if style_k == "timber_crate" { 24.0 } else { 14.0 };
    let lid_h = if lid_k == "none" { 0.0 } else { n::lo(48.0, h * 0.16) };
    let body_h = h - lid_h;
    let m = model();
    let fixed = [];

    // ---- 1. Bottom runners (timber_crate) or body shell (hollow when lidded, closed solid when lid=none)
    let base_z = if style_k == "timber_crate" { 32.0 } else { 0.0 };
    if style_k == "timber_crate" {
        for gx in [-1.0, 1.0] {
            if dl >= 1 {
                fixed.push(hw::bevel_box(`skid_${gx}`, mb, [gx * (w * 0.5 - 52.0), 0.0, 16.0], 78.0, d - 16.0, 32.0, 2.5));
            } else {
                fixed.push(n::crate(`skid_${gx}`, mb, [gx * (w * 0.5 - 52.0), 0.0, 16.0], 78.0, d - 16.0, 32.0));
            }
        }
    }
    let bh = body_h - base_z;
    if lid_k == "none" {
        if dl >= 1 {
            fixed.push(hw::bevel_box("body_solid", mb, [0.0, 0.0, base_z + bh * 0.5], w, d, bh, 3.5));
        } else {
            fixed.push(n::crate("body_solid", mb, [0.0, 0.0, base_z + bh * 0.5], w, d, bh));
        }
    } else {
        // Hollow box: floor slab + 4 perimeter walls via extrude with hole
        fixed.push(n::crate("body_floor", mb, [0.0, 0.0, base_z + wall_t * 0.5], w, d, wall_t));
        let outer = [[-w * 0.5, -d * 0.5], [w * 0.5, -d * 0.5], [w * 0.5, d * 0.5], [-w * 0.5, d * 0.5]];
        let inner = [[-(w * 0.5 - wall_t), -(d * 0.5 - wall_t)], [w * 0.5 - wall_t, -(d * 0.5 - wall_t)], [w * 0.5 - wall_t, d * 0.5 - wall_t], [-(w * 0.5 - wall_t), d * 0.5 - wall_t]];
        fixed.push(extrude("body_walls", mb, outer, [inner], bh - wall_t + 2.0).moved([0.0, 0.0, base_z + wall_t - 2.0]));
    }

    // ---- 2. Corner steel bracing brackets / timber edge cleats + rivets at detail_level >= 1
    let c_w = n::lo(52.0, n::lo(w, d) * 0.14);
    let c_t = if style_k == "timber_crate" { 10.0 } else { 6.0 };
    for gx in [-1.0, 1.0] {
        for gy in [-1.0, 1.0] {
            let cx = gx * (w * 0.5 - c_w * 0.42);
            let cy = gy * (d * 0.5 + c_t * 0.42);
            for gz in [base_z + c_w * 0.5, body_h - c_w * 0.5] {
                if dl >= 1 {
                    fixed.push(hw::bevel_box(`cbr_x_${gx}_${gy}_${gz.round().to_int()}`, mt, [cx, cy, gz], c_w, c_t, c_w * 0.65, 1.5));
                    if dl >= 2 {
                        fixed.append(hw::bolt_washer(`criv_${gx}_${gy}_${gz.round().to_int()}`, bs, [cx, gy * (d * 0.5 + c_t * 0.8), gz], [0.0, gy, 0.0], 9.0, 4.5));
                    }
                } else {
                    fixed.push(n::crate(`cbr_x_${gx}_${gy}_${gz.round().to_int()}`, mt, [cx, cy, gz], c_w, c_t, c_w * 0.65));
                }
            }
        }
    }

    // ---- 3. Side tubular pull handles & front draw-latch strike plates
    if has_handles {
        let h_z = base_z + bh * 0.64;
        let h_span = n::lo(110.0, d * 0.42);
        let h_l = tube("handle_l", mt, [[-w * 0.5, -h_span * 0.5, h_z], [-w * 0.5 - 32.0, -h_span * 0.5, h_z], [-w * 0.5 - 32.0, h_span * 0.5, h_z], [-w * 0.5, h_span * 0.5, h_z]], 7.0, if dl >= 2 { 10 } else { 6 });
        fixed.push(h_l);
        fixed.push(h_l.mirrored([1.0, 0.0, 0.0]).named("handle_r"));
        if dl >= 1 {
            let hp_l = hw::bevel_box("hplate_l", mt, [-w * 0.5 - 4.0, 0.0, h_z], 10.0, h_span + 34.0, 44.0, 2.0);
            fixed.push(hp_l);
            fixed.push(hp_l.mirrored([1.0, 0.0, 0.0]).named("hplate_r"));
        }
    }
    if has_latch && lid_k != "none" {
        let xs = if w >= 600.0 { [-w * 0.28, w * 0.28] } else { [0.0] };
        for (lx, li) in xs {
            if dl >= 1 {
                fixed.push(hw::bevel_box(`latch_body_${li}`, mt, [lx, -(d * 0.5 + 8.0), body_h - 32.0], 34.0, 18.0, 52.0, 2.0));
            } else {
                fixed.push(n::crate(`latch_body_${li}`, mt, [lx, -(d * 0.5 + 7.0), body_h - 32.0], 32.0, 16.0, 50.0));
            }
        }
    }

    // ---- 4. Optional hinged lid composed with Wave 0 `strap_hinge` x2 into 1 unified MOTION_0_turn pivot
    if lid_k != "none" {
        let lw = w + 18.0;
        let ld = d + 18.0;
        let hy = ld * 0.5 + 24.0;
        // Hinge axis sits flush with (or below) lid bottom face so lid always swings upward clear of ear_web
        let hz = body_h;
        let hinge_o = [0.0, hy, hz];
        let mv = [];
        if dl >= 1 {
            mv.push(hw::bevel_box("lid_slab", mb, [0.0, 0.0, body_h + lid_h * 0.5], lw, ld, lid_h, 3.5));
            // Stiffening top lid ribs
            for rx in [-lw * 0.30, lw * 0.30] {
                mv.push(hw::bevel_box(`lid_rib_${rx.round().to_int()}`, mt, [rx, 0.0, body_h + lid_h + 5.0], 34.0, ld - 48.0, 12.0, 2.0));
            }
        } else {
            mv.push(n::crate("lid_slab", mb, [0.0, 0.0, body_h + lid_h * 0.5], lw, ld, lid_h));
        }
        if has_latch {
            let xs = if w >= 600.0 { [-w * 0.28, w * 0.28] } else { [0.0] };
            for (lx, li) in xs {
                mv.push(n::crate(`latch_hook_${li}`, bs, [lx, -(ld * 0.5 + 4.0), body_h + lid_h * 0.35], 22.0, 14.0, 26.0));
            }
        }
        let ang = -deg;
        let turned = [];
        for p in mv { turned.push(p.turned(hinge_o, [1.0, 0.0, 0.0], ang)); }
        m.add(fixed);
        m.add(turned);

        let h_reach = (hy - d * 0.5) + 12.0;
        let sh_child = gen("strap_hinge", #{
            leaf_len: n::lo(110.0, d * 0.30),
            leaf_w: n::lo(44.0, w * 0.14),
            knuckle_r: 12.0,
            knuckle_w: n::lo(56.0, w * 0.18),
            reach: h_reach,
            drop: 48.0,
            open: deg,
            paint: trim_nm,
            trim: "bright"
        });
        let hx = n::lo(w * 0.30, w * 0.5 - 56.0);
        m.place("hinge_l", sh_child.moved([-hx, hy, hz]));
        m.place("hinge_r", sh_child.moved([hx, hy, hz]));
        let move_group = turned;
        move_group.append(m.take_motion_parts("hinge_l"));
        move_group.append(m.take_motion_parts("hinge_r"));
        m.turns(move_group, hinge_o, [1.0, 0.0, 0.0], -ang, -115.0 - ang);
        m.site("inside_floor", [0.0, 0.0, 1.0], [0.0, 0.0, base_z + wall_t], [w - 2.0 * wall_t, d - 2.0 * wall_t]);
    } else {
        m.add(fixed);
    }

    m.site("top", [0.0, 0.0, 1.0], [0.0, 0.0, h], [w, d]);
    m.site("front", [0.0, -1.0, 0.0], [0.0, -d * 0.5, base_z + bh * 0.5], [w * 0.8, bh * 0.7]);
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, d]);
    m.report("crate_box", #{ size: [w, d, h], style: style_k, lid: lid_k, open_deg: deg });
    m
}
