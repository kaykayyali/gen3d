// Street sign board (octagon/diamond/rect), visored 3-lens traffic signal head, or illuminated lightbox.
// Faces -Y; rear mounting bracket extends to +Y for direct snap onto pole_mast.sign_mount or walls.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a street traffic sign plate, visored 3-lens traffic signal head, or illuminated lightbox with pole or wall rear bracket",
       fits: #{ kind: "sign", min: [280, 90, 260], max: [2400, 520, 1600], styles: ["industrial", "old works"], ports: ["mount"] },
       units: "mm",
       fields: #{
           style: "road_sign, traffic_signal, or lightbox (traffic_signal)",
           shape: "octagon, diamond, or rect for road_sign (octagon)",
           size: "[width, height] in mm, 300..2400 x 260..1600 ([600, 600])",
           bracket: "pole, wall, or none (pole)",
           paint: "optional housing/face paint override",
           trim: "optional border/bracket paint override"
       },
       places: #{ face: "front face site looking along -Y" },
       example: #{ style: "traffic_signal", shape: "octagon", size: [340, 960], bracket: "pole" } }
}

fn reg_poly(sides, r, rot_deg) {
    let pts = [];
    for i in 0..sides {
        let a = (rot_deg + 360.0 * i.to_float() / sides.to_float()) * PI() / 180.0;
        pts.push([r * a.cos(), r * a.sin()]);
    }
    pts
}

fn make(s) {
    n::fields(s, ["style", "shape", "size", "bracket", "paint", "trim"]);
    let st = n::opt(s, "style", "traffic_signal");
    let sh = n::opt(s, "shape", "octagon");
    let br = n::opt(s, "bracket", "pole");
    let sz = n::opt(s, "size", if st == "traffic_signal" { [340.0, 960.0] } else { [600.0, 600.0] });
    if st != "road_sign" && st != "traffic_signal" && st != "lightbox" {
        throw `style must be road_sign, traffic_signal, or lightbox; not ${st}`;
    }
    if sh != "octagon" && sh != "diamond" && sh != "rect" {
        throw `shape must be octagon, diamond, or rect; not ${sh}`;
    }
    if br != "pole" && br != "wall" && br != "none" {
        throw `bracket must be pole, wall, or none; not ${br}`;
    }
    let w = sz[0]; let h = sz[1];
    if w < 280.0 || w > 2400.0 || h < 260.0 || h > 1600.0 {
        throw `size must be 280..2400 x 260..1600 mm, not ${w} x ${h}`;
    }

    let dl = detail_level();
    let m = model();
    let m_back = n::galv();
    let m_dark = n::iron();
    let m_yell = mat("M_Sign_Yellow", [0.85, 0.62, 0.08], 0.05, 0.36, "safety_paint");
    let m_red = mat("M_Sign_Red", [0.68, 0.08, 0.07], 0.05, 0.36, "safety_paint");
    let m_wht = mat("M_Sign_White", [0.86, 0.86, 0.84], 0.0, 0.42, "enamel");

    let t_rim = std::style_scale(14.0, 1.35, 1.6);
    let mid_z = h * 0.5;
    let back_y = 0.0;
    let face_y = 0.0;

    if st == "road_sign" {
        let m_face = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else if sh == "diamond" { m_yell } else { m_red };
        let m_rim = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else if sh == "diamond" { m_dark } else { m_wht };
        let rad = n::lo(w, h) * 0.5;
        let outer = if sh == "octagon" {
            reg_poly(8, rad, 22.5)
        } else if sh == "diamond" {
            reg_poly(4, rad, 0.0)
        } else {
            [[-w * 0.5, -h * 0.5], [w * 0.5, -h * 0.5], [w * 0.5, h * 0.5], [-w * 0.5, h * 0.5]]
        };
        let scale_in = (rad - t_rim * 1.4) / rad;
        let inner = [];
        for p in outer { inner.push([p[0] * scale_in, p[1] * scale_in]); }
        let plate_t = if dl >= 1 { 16.0 } else { 12.0 };
        // Back aluminum sheet + front face + raised border rim standing in XZ facing -Y
        m.add(extrude("sign_plate", m_back, outer, plate_t * 0.6).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, plate_t * 0.6, mid_z]));
        m.add(extrude("sign_face", m_face, inner, 8.0).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, 0.0, mid_z]));
        m.add(extrude("sign_border", m_rim, outer, [inner], 11.0).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, 2.0, mid_z]));
        back_y = plate_t * 0.6;
        face_y = -9.0;
        if br != "none" {
            let chan_h = h * 0.62;
            m.add(hw::bevel_box("rear_channel", m_back, [0.0, back_y + 18.0, mid_z], 48.0, 38.0, chan_h, 3.0));
            let b_depth = if br == "pole" { 56.0 } else { 24.0 };
            for bz in [mid_z - chan_h * 0.34, mid_z + chan_h * 0.34] {
                m.add(hw::bevel_box(`clamp_${bz.round().to_int()}`, m_dark, [0.0, back_y + 36.0 + b_depth * 0.5, bz], 92.0, b_depth, 36.0, 2.5));
                if dl >= 1 {
                    for bx in [-32.0, 32.0] {
                        m.add(hw::bolt_washer(`clamp_b_${bz.round().to_int()}_${bx.round().to_int()}`, n::bright(), [bx, back_y + 36.0, bz], [0.0, -1.0, 0.0], 11.0, 8.0));
                    }
                }
            }
            back_y = back_y + 36.0 + b_depth;
        }
    } else if st == "traffic_signal" {
        let m_hs = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { m_dark };
        let m_bp = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { m_yell };
        let hd = n::lo(n::hi(w * 0.72, 220.0), 340.0);
        // Yellow backplate frame
        let bp_w = w + 76.0;
        let bp_h = h + 76.0;
        m.add(hw::bevel_box("backplate", m_bp, [0.0, hd * 0.5, mid_z], bp_w, 22.0, bp_h, 6.0));
        // Dark beveled signal housing
        m.add(hw::bevel_box("signal_housing", m_hs, [0.0, 0.0, mid_z], w, hd, h, 14.0));
        // 3 stacked visored lenses: red (top), amber (mid), green (bottom)
        let lens_r = n::lo(w * 0.34, h * 0.13);
        let pitch = h * 0.305;
        let lens_sides = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 10 };
        let cols = [
            glow("M_Sig_Red", [1.0, 0.12, 0.08], 3.8),
            glow("M_Sig_Amber", [1.0, 0.62, 0.08], 3.4),
            glow("M_Sig_Green", [0.10, 0.92, 0.32], 3.4)
        ];
        for i in 0..3 {
            let lz = mid_z + (1.0 - i.to_float()) * pitch;
            m.add(n::band(`bezel_${i}`, m_hs, [0.0, -hd * 0.5, lz], [0.0, -1.0, 0.0], lens_r * 0.92, lens_r * 1.12, -8.0, 20.0, lens_sides));
            m.add(n::drum(`lens_${i}`, cols[i], [0.0, -hd * 0.5, lz], [0.0, -1.0, 0.0], lens_r * 0.94, -4.0, 12.0, lens_sides));
            // Deep top curved sun visor hood (C-arch from -20° to +200° over upper half)
            let v_len = lens_r * 1.35;
            let v_segs = if dl >= 2 { 10 } else if dl == 1 { 7 } else { 5 };
            let r_in = lens_r * 1.02;
            let r_out = lens_r * 1.14;
            let hood = [];
            for k in 0..(v_segs + 1) {
                let a = (-15.0 + 210.0 * k.to_float() / v_segs.to_float()) * PI() / 180.0;
                hood.push([r_out * a.cos(), r_out * a.sin()]);
            }
            for k in 0..(v_segs + 1) {
                let idx = v_segs - k;
                let a = (-15.0 + 210.0 * idx.to_float() / v_segs.to_float()) * PI() / 180.0;
                hood.push([r_in * a.cos(), r_in * a.sin()]);
            }
            m.add(extrude(`visor_${i}`, m_hs, hood, v_len).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, -hd * 0.5 + 8.0, lz]));
        }
        back_y = hd * 0.5 + 11.0;
        face_y = -hd * 0.5 - lens_r * 1.35;
        if br != "none" {
            let arm_len = if br == "pole" { 130.0 } else { 52.0 };
            for sz_m in [mid_z - h * 0.42, mid_z + h * 0.42] {
                m.add(rod(`mount_arm_${sz_m.round().to_int()}`, m_hs, [0.0, back_y - 8.0, sz_m], [0.0, back_y + arm_len, sz_m], 20.0, if dl >= 2 { 14 } else { 8 }));
                m.add(hw::bevel_box(`mount_flange_${sz_m.round().to_int()}`, m_hs, [0.0, back_y + arm_len, sz_m], 110.0, 22.0, 110.0, 4.0));
                if dl >= 1 {
                    for fx in [-36.0, 36.0] {
                        for fz in [-36.0, 36.0] {
                            m.add(hw::bolt_washer(`mb_${sz_m.round().to_int()}_${fx.round().to_int()}_${fz.round().to_int()}`, n::bright(), [fx, back_y + arm_len - 11.0, sz_m + fz], [0.0, -1.0, 0.0], 11.0, 8.0));
                        }
                    }
                }
            }
            back_y = back_y + arm_len + 11.0;
        }
    } else {
        // lightbox
        let m_hs = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { n::galv() };
        let m_glow = glow("M_Lightbox_Glow", [0.95, 0.92, 0.80], 2.8);
        let ld = 140.0;
        m.add(hw::bevel_box("lb_body", m_hs, [0.0, 0.0, mid_z], w, ld, h, 8.0));
        m.add(n::crate("lb_face", m_glow, [0.0, -ld * 0.5 - 2.0, mid_z], w - 52.0, 10.0, h - 52.0));
        if dl >= 1 {
            m.add(hw::cable_gland("lb_gland", n::steel(), n::bright(), [w * 0.34, 0.0, 0.0], [0.0, 0.0, -1.0], 14.0, 44.0));
            for cx in [-1.0, 1.0] {
                for cz in [-1.0, 1.0] {
                    m.add(hw::bolt_washer(`lb_b_${cx}_${cz}`, n::bright(), [cx * (w * 0.5 - 16.0), -ld * 0.5, mid_z + cz * (h * 0.5 - 16.0)], [0.0, -1.0, 0.0], 10.0, 7.0));
                }
            }
        }
        back_y = ld * 0.5;
        face_y = -ld * 0.5 - 7.0;
        if br != "none" {
            let bl = if br == "pole" { 74.0 } else { 26.0 };
            m.add(hw::bevel_box("lb_bracket", m_dark, [0.0, back_y + bl * 0.5, mid_z], w * 0.55, bl, 90.0, 3.0));
            back_y += bl;
        }
    }

    m.port("mount", [0.0, back_y, mid_z], [0.0, 1.0, 0.0], #{ kind: "sign_mount", size: 120.0, gender: "male", radius: 48.0 });
    m.site("face", [0.0, -1.0, 0.0], [0.0, face_y, mid_z], [w, h]);
    m.report("sign_fixture", #{ style: st, shape: sh, width: w, height: h, bracket: br });
    m
}
