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
    let lid_m = if n::lo(w, h) >= 220.0 { 8.0 } else { 6.0 };
    let fspec = iso_bolt_spec(lid_m);
    let bolt_inset = n::hi(13.0, fspec.washer_od * 0.5 + 8.0);
    let bx = w * 0.5 - bolt_inset;
    let by = h * 0.5 - bolt_inset;
    let lid_bolt_pts = pattern_rect([0.0, 0.0, d], [0.0, 0.0, 1.0], w, h, 2, 2, bolt_inset, "corners");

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
        // Raised chamfered-corner (octagonal) cast perimeter stiffening rib routed strictly INSIDE the 4 corner bolt pads
        let rx = w * 0.5 - 10.0;
        let ry = h * 0.5 - 10.0;
        let rib_w = n::hi(4.5, n::lo(6.5, n::lo(w, h) * 0.045));
        let r_clear = fspec.washer_od * 0.5 + 4.5;
        let s_out = (bx + by) - r_clear * 1.41421356;
        let cx_out = s_out - ry;
        let cy_out = s_out - rx;
        let r_out = [
            [-cx_out, -ry], [cx_out, -ry],
            [rx, -cy_out], [rx, cy_out],
            [cx_out, ry], [-cx_out, ry],
            [-rx, cy_out], [-rx, -cy_out]
        ];
        let rx_in = rx - rib_w;
        let ry_in = ry - rib_w;
        let s_in = s_out - rib_w * 1.41421356;
        let cx_in = s_in - ry_in;
        let cy_in = s_in - rx_in;
        let r_in = [
            [-cx_in, -ry_in], [cx_in, -ry_in],
            [rx_in, -cy_in], [rx_in, cy_in],
            [cx_in, ry_in], [-cx_in, ry_in],
            [-rx_in, cy_in], [-rx_in, -cy_in]
        ];
        m.add(extrude_beveled("lid_rib", mp, r_out, [r_in], 3.2, 0.9).moved([0.0, 0.0, d - 1.0]));

        // Machine-enforce lid bolt-to-rib clearance (4 straight bars + 4 diagonal chamfer midpoints)
        let dmx = (cx_out + rx) * 0.5;
        let dmy = (cy_out + ry) * 0.5;
        let rib_obs = [
            [[-cx_out, ry - rib_w, d], [cx_out, ry, d + 2.2]],
            [[-cx_out, -ry, d], [cx_out, -ry + rib_w, d + 2.2]],
            [[rx - rib_w, -cy_out, d], [rx, cy_out, d + 2.2]],
            [[-rx, -cy_out, d], [-rx + rib_w, cy_out, d + 2.2]],
            [[dmx - 1.5, dmy - 1.5, d], [dmx + 1.5, dmy + 1.5, d + 2.2]],
            [[-dmx - 1.5, dmy - 1.5, d], [-dmx + 1.5, dmy + 1.5, d + 2.2]],
            [[dmx - 1.5, -dmy - 1.5, d], [dmx + 1.5, -dmy + 1.5, d + 2.2]],
            [[-dmx - 1.5, -dmy - 1.5, d], [-dmx + 1.5, -dmy + 1.5, d + 2.2]]
        ];
        validate_fastener_clearance(lid_bolt_pts, [0.0, 0.0, 1.0], lid_m, "hex_bolt_washer", lid_t, false, rib_obs);

        if st != "switch" {
            let np_h = n::lo(h * 0.14, 24.0);
            let np_top = h * 0.22 + np_h * 0.5;
            let np_max_w = n::hi(24.0, (n::lo(rx_in, s_in - np_top) - 4.0) * 2.0);
            let np_w = n::lo(n::lo(w * 0.56, 86.0), np_max_w);
            m.add(hw::bevel_box("nameplate", n::brass(), [0.0, h * 0.22, d + 1.2], np_w, np_h, 2.8, 0.8));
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

    // 4 corner ISO lid fasteners (shared coordinates with lid_rib)
    for i in 0..lid_bolt_pts.len() {
        m.add(hex_bolt_washer(`lid_bolt_${i}`, bs, lid_bolt_pts[i], [0.0, 0.0, 1.0], lid_m, dl));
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
