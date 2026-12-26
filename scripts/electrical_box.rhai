// Reusable cast NEMA electrical junction, disconnect or switch box with beveled enclosure, perimeter rubber gasket,
// corner mounting ears, cover hinge & latch clasp, ribbed industrial cable glands, and ergonomic disconnect lever.
// Back mounting plane sits at Z = 0 facing -Z; enclosure protrudes along +Z.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a reusable cast NEMA electrical junction, disconnect or switch box with beveled body, gasket seam, mounting ears, cable glands and optional ergonomic disconnect handle",
       fits: #{ kind: "electrical_box", min: [90, 110, 48], max: [500, 650, 220], styles: ["industrial", "old works"], ports: ["conduit_bottom", "conduit_top"] },
       units: "mm",
       fields: #{
           size: "[width X, height Y, depth Z] in mm ([130, 165, 74])",
           style: "junction, disconnect or switch (junction)",
           lever: "true to add side disconnect operating lever on +X face (true for disconnect, false otherwise)",
           glands: "conduit gland placement: bottom, top, both or none (both)",
           paint: "paint of enclosure body (iron)",
           trim: "paint of screws and conduit glands (bright)"
       },
       places: #{
           back: "back mounting plane at Z = 0 facing -Z",
           front: "front cover face at Z = depth facing +Z"
       },
       example: #{ size: [150, 195, 68], style: "disconnect", lever: true, glands: "bottom", paint: "steel", trim: "bright" } }
}

fn make(s) {
    n::fields(s, ["size", "style", "lever", "glands", "paint", "trim"]);
    let sz = if s.contains("size") && s.size != () { s.size.map(|x| num(x)) } else { [130.0, 165.0, 74.0] };
    if sz.len() != 3 { throw `size must be [width, height, depth] in mm, not ${sz}`; }
    let w = sz[0]; let h = sz[1]; let d = sz[2];
    if w < 90.0 || w > 500.0 || h < 110.0 || h > 650.0 || d < 48.0 || d > 220.0 {
        throw `electrical_box expects size 90..500 x 110..650 x 48..220 mm, not ${sz}`;
    }
    let st = n::opt(s, "style", "junction");
    if st != "junction" && st != "disconnect" && st != "switch" {
        throw `style must be junction, disconnect or switch, not ${st}`;
    }
    let has_lever = if s.contains("lever") && s.lever != () { s.lever } else { st == "disconnect" };
    let glands = n::opt(s, "glands", "both");
    if glands != "bottom" && glands != "top" && glands != "both" && glands != "none" {
        throw `glands must be bottom, top, both or none, not ${glands}`;
    }

    let mp = n::paint(n::opt(s, "paint", if st == "junction" { "iron" } else { "steel" }));
    let bs = n::paint(n::opt(s, "trim", "bright"));
    let ir = n::iron();
    let dl = detail_level();

    let m = model();

    // ---- 1. Beveled cast enclosure body + perimeter rubber gasket + overlapping beveled lid
    let lid_t = if dl >= 1 { 12.0 } else { 8.0 };
    let gask_t = if dl >= 1 { 3.5 } else { 0.0 };
    let body_d = d - lid_t - gask_t;
    if dl >= 1 {
        let cr = n::lo(10.0, n::lo(w, h) * 0.12);
        let body_out = fillet_poly([[-w / 2.0, -h / 2.0], [w / 2.0, -h / 2.0], [w / 2.0, h / 2.0], [-w / 2.0, h / 2.0]], cr, if dl >= 2 { 3 } else { 2 });
        m.add(extrude_beveled("body", mp, body_out, body_d, 3.0));
        // Recessed rubber gasket ring separating body and cover
        let gw = w - 6.0; let gh = h - 6.0;
        let g_out = fillet_poly([[-gw / 2.0, -gh / 2.0], [gw / 2.0, -gh / 2.0], [gw / 2.0, gh / 2.0], [-gw / 2.0, gh / 2.0]], n::hi(2.0, cr - 2.0), 2);
        m.add(extrude("gasket", n::rubber(), g_out, gask_t + 2.0).moved([0.0, 0.0, body_d - 1.0]));
        // Overlapping beveled cover lid
        let lw = w + 4.0; let lh = h + 4.0;
        let lid_out = fillet_poly([[-lw / 2.0, -lh / 2.0], [lw / 2.0, -lh / 2.0], [lw / 2.0, lh / 2.0], [-lw / 2.0, lh / 2.0]], cr + 1.0, if dl >= 2 { 3 } else { 2 });
        m.add(extrude_beveled("lid", mp, lid_out, lid_t, 2.8).moved([0.0, 0.0, body_d + gask_t]));
        // Raised lid perimeter rib + brass nameplate
        let rw = w - 26.0; let rh = h - 26.0;
        let r_out = [[-rw / 2.0, -rh / 2.0], [rw / 2.0, -rh / 2.0], [rw / 2.0, rh / 2.0], [-rw / 2.0, rh / 2.0]];
        let r_in = [[-rw / 2.0 + 7.0, -rh / 2.0 + 7.0], [rw / 2.0 - 7.0, -rh / 2.0 + 7.0], [rw / 2.0 - 7.0, rh / 2.0 - 7.0], [-rw / 2.0 + 7.0, rh / 2.0 - 7.0]];
        m.add(extrude_beveled("lid_rib", mp, r_out, [r_in], 3.5, 1.0).moved([0.0, 0.0, d - 1.0]));
        if st != "switch" {
            m.add(hw::bevel_box("nameplate", n::brass(), [0.0, h * 0.22, d + 1.2], n::lo(w * 0.56, 86.0), n::lo(h * 0.14, 24.0), 2.8, 0.8));
        }
        // 4 corner wall-mounting flange ears (Z = 0..8)
        let ear_w = n::lo(26.0, h * 0.18);
        for gx in [-1.0, 1.0] {
            for gy in [-1.0, 1.0] {
                let eo = [gx * (w / 2.0 - 2.0), gy * (h * 0.34), 0.0];
                let ang = if gx > 0.0 { 0.0 } else { 180.0 };
                m.add(hw::mount_ear_xy(`wall_ear_${gx}_${gy}`, mp, bs, eo, ang, ear_w, 22.0, 8.0, true));
            }
        }
        // Twin cover hinge knuckles (-X) and draw-latch clasp (+X)
        for hy in [-h * 0.26, h * 0.26] {
            m.add(rod(`cover_hinge_${hy.round().to_int()}`, ir, [-w / 2.0 - 3.5, hy - 14.0, body_d + gask_t * 0.5], [-w / 2.0 - 3.5, hy + 14.0, body_d + gask_t * 0.5], 5.5, 8));
        }
        m.add(hw::bevel_box("lid_latch", bs, [w / 2.0 + 3.0, 0.0, body_d + gask_t], 10.0, 26.0, 18.0, 1.5));
    } else {
        m.add(n::cast("body", mp, [0.0, 0.0, body_d / 2.0], w, h, body_d, 6.0));
        m.add(n::crate("lid", mp, [0.0, 0.0, body_d + lid_t / 2.0], w - 12.0, h - 12.0, lid_t));
    }

    // 4 corner lid fasteners (washer + hex bolt at med/hero)
    let af = std::style_scale(14.0, 1.15, 1.3);
    for gx in [-1.0, 1.0] {
        for gy in [-1.0, 1.0] {
            let bo = [gx * (w / 2.0 - 17.0), gy * (h / 2.0 - 17.0), d];
            m.add(hw::bolt_washer(`lid_bolt_${gx}_${gy}`, bs, bo, [0.0, 0.0, 1.0], af, 6.5));
        }
    }

    // ---- 2. Style-specific face / side operating hardware
    if has_lever {
        let ly = h * 0.14;
        let lz = d * 0.56;
        if dl >= 1 {
            let arm_len = n::lo(48.0, h * 0.28);
            let grip_len = n::lo(44.0, h * 0.24);
            let hp = hw::handle_grip("disc_handle", ir, n::oxblood(), [0.0, 0.0, 0.0], arm_len, grip_len, 8.0);
            for p in hp {
                m.add(p.turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0).moved([w / 2.0 - 1.0, ly, lz]));
            }
            // Padlock hasp lug beside handle hub
            m.add(hw::bevel_box("padlock_lug", bs, [w / 2.0 + 6.0, ly - 24.0, lz], 14.0, 8.0, 22.0, 1.2));
        } else {
            m.add(rod("lever_hub", ir, [w / 2.0 - 4.0, ly, lz], [w / 2.0 + 18.0, ly, lz], 11.0, 8));
            m.add(rod("lever_arm", ir, [w / 2.0 + 14.0, ly, lz], [w / 2.0 + 26.0, ly + 42.0, lz + 26.0], 7.0, 6));
        }
    }
    if st == "switch" {
        m.add(hw::bevel_box("switch_bezel", ir, [0.0, 0.0, d + 4.0], w * 0.34, h * 0.32, 9.0, 1.8));
        m.add(rod("switch_toggle", n::oxblood(), [0.0, -h * 0.04, d + 6.0], [0.0, h * 0.08, d + 28.0], 7.0, 8));
    }

    // ---- 3. Industrial multi-step cable glands at bottom (-Y) / top (+Y)
    let gr = std::style_scale(15.0, 1.1, 1.25);
    let gl = if dl >= 1 { 26.0 } else { 16.0 };
    if glands == "bottom" || glands == "both" {
        m.add(hw::cable_gland("gland_bottom", bs, n::brass(), [0.0, -h / 2.0, body_d * 0.50], [0.0, -1.0, 0.0], gr, gl));
    }
    if glands == "top" || glands == "both" {
        m.add(hw::cable_gland("gland_top", bs, n::brass(), [0.0, h / 2.0, body_d * 0.50], [0.0, 1.0, 0.0], gr, gl));
    }

    m.site("back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, h]);
    m.site("front", [0.0, 0.0, 1.0], [0.0, 0.0, d], [w - 16.0, h - 16.0]);
    m.port("conduit_bottom", [0.0, -h / 2.0 - if glands == "bottom" || glands == "both" { gl } else { 0.0 }, body_d * 0.50], [0.0, -1.0, 0.0], #{ kind: "conduit", size: 25.0, gender: "female", radius: 12.5 });
    m.port("conduit_top", [0.0, h / 2.0 + if glands == "top" || glands == "both" { gl } else { 0.0 }, body_d * 0.50], [0.0, 1.0, 0.0], #{ kind: "conduit", size: 25.0, gender: "female", radius: 12.5 });
    m.report("electrical_box", #{ width: w, height: h, depth: d, style: st, lever: has_lever, glands: glands, detail: dl });
    m
}
