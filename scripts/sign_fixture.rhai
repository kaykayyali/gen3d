// Street sign board (octagon/diamond/rect), visored 3-lens traffic signal head, or illuminated lightbox.
// Faces -Y; rear mounting bracket extends to +Y for direct snap onto pole_mast.sign_mount or walls.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a street traffic sign plate, visored 3-lens traffic signal head, or illuminated lightbox with pole-conforming saddle or wall bracket",
       fits: #{ kind: "sign", min: [280, 90, 260], max: [2400, 560, 1600], styles: ["industrial", "old works"], ports: ["mount"] },
       units: "mm",
       fields: #{
           style: "road_sign, traffic_signal, or lightbox (traffic_signal)",
           shape: "octagon, diamond, or rect for road_sign (octagon)",
           size: "[width, height] in mm, 300..2400 x 260..1600 ([600, 600])",
           bracket: "pole, wall, or none (pole)",
           state: "active traffic_signal lens or lightbox lamp: red, amber, green, all, or off (green)",
           pole_r: "optional target pole radius at sign_mount in mm (93.554)",
           pole_taper: "optional target pole radial taper dr/dz in mm/mm (0.010306)",
           paint: "optional housing/face paint override",
           trim: "optional border/bracket paint override",
           text: "optional raised 3D lettering string for road_sign or lightbox (\"\")"
       },
       places: #{ face: "front face site looking along -Y" },
       example: #{ style: "traffic_signal", shape: "octagon", size: [340, 960], bracket: "pole", state: "green" } }
}

fn reg_poly(sides, r, rot_deg) {
    let pts = [];
    for i in 0..sides {
        let a = (rot_deg + 360.0 * i.to_float() / sides.to_float()) * PI() / 180.0;
        pts.push([r * a.cos(), r * a.sin()]);
    }
    pts
}

// Pole-conforming curved saddle clamp + U-bolt strap sized to the local tapered pole radius `r_local`
// around shared pole centerline `y_center = y_mate + sr_ref`.
// Gives <= 0.44 mm fit tolerance on both the front saddle arc and rear U-bolt inner face with 0 mm3 penetration.
fn pole_clamp(tag, m_clamp, m_bolt, y_center, r_local, z_pos, dl) {
    let ps = [];
    let clamp_h = 36.0;
    let r_fit = r_local + 0.25;
    let max_ang = 52.0;
    let segs = arc_steps(12, r_fit, 2.0 * max_ang);
    let saddle_t = 10.0;
    let r_out = r_fit + saddle_t;

    // 2D crescent cross-section in XY (extruded along Z)
    let prof = [];
    for k in 0..=segs {
        let a = (-max_ang + 2.0 * max_ang * k.to_float() / segs.to_float()) * PI() / 180.0;
        prof.push([r_fit * a.sin(), y_center - r_fit * a.cos()]);
    }
    for k in 0..=segs {
        let idx = segs - k;
        let a = (-max_ang + 2.0 * max_ang * idx.to_float() / segs.to_float()) * PI() / 180.0;
        prof.push([r_out * a.sin(), y_center - r_out * a.cos()]);
    }
    ps.push(extrude(`${tag}_saddle`, m_clamp, prof, clamp_h).moved([0.0, 0.0, z_pos - clamp_h * 0.5]));

    // Flat front mounting boss bridging curved saddle front face to mounting arm
    let y_saddle_front = y_center - r_fit;
    ps.push(hw::bevel_box(`${tag}_pad`, m_clamp, [0.0, y_saddle_front - 9.0, z_pos], 64.0, 14.0, clamp_h, 2.5));

    // Side clamping flange ears + U-bolt strap wrapping tightly around local pole radius
    let r_wire = 5.0;
    let r_ub = r_fit + r_wire; // inner U-bolt face radius == r_fit (0.25 mm nominal clearance)
    let x_ear_in = r_fit * 0.82;
    let x_ear_out = r_ub + 13.0;
    let ear_w = x_ear_out - x_ear_in;
    let ear_cx = (x_ear_in + x_ear_out) * 0.5;
    let ear_d = 16.0;
    let y_ear_back = y_center - r_fit * 0.595;
    let ear_cy = y_ear_back - ear_d * 0.5;
    let y_ear_front = y_ear_back - ear_d;
    for sx in [-1.0, 1.0] {
        ps.push(hw::bevel_box(`${tag}_ear_${sx.round().to_int()}`, m_clamp, [sx * ear_cx, ear_cy, z_pos], ear_w, ear_d, clamp_h, 2.0));
    }

    let u_segs = arc_steps(14, r_ub, 180.0);
    let u_sides = if dl >= 2 { 10 } else if dl == 1 { 8 } else { 6 };
    let u_pts = [];
    u_pts.push([-r_ub, y_ear_front - 8.0, z_pos]);
    for k in 0..=u_segs {
        let a = (180.0 - 180.0 * k.to_float() / u_segs.to_float()) * PI() / 180.0;
        u_pts.push([r_ub * a.cos(), y_center + r_ub * a.sin(), z_pos]);
    }
    u_pts.push([r_ub, y_ear_front - 8.0, z_pos]);
    ps.push(tube(`${tag}_ubolt_0`, m_bolt, u_pts, r_wire, u_sides));
    if dl >= 1 {
        for sx in [-1.0, 1.0] {
            ps.append(hw::bolt_washer(`${tag}_nut_0_${sx.round().to_int()}`, m_bolt, [sx * r_ub, y_ear_front, z_pos], [0.0, -1.0, 0.0], 11.0, 7.0));
        }
    }
    ps
}

fn make(s) {
    n::fields(s, ["style", "shape", "size", "bracket", "state", "pole_r", "pole_taper", "paint", "trim", "text"]);
    let st = n::opt(s, "style", "traffic_signal");
    let sh = n::opt(s, "shape", "octagon");
    let br = n::opt(s, "bracket", "pole");
    let sig_state = n::opt(s, "state", "green");
    let txt = n::opt(s, "text", "");
    let sr_ref = n::opt(s, "pole_r", 93.554);
    let taper_slope = n::opt(s, "pole_taper", 0.010306);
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
    if sig_state != "red" && sig_state != "amber" && sig_state != "green" && sig_state != "all" && sig_state != "off" {
        throw `state must be red, amber, green, all, or off; not ${sig_state}`;
    }
    if sr_ref < 40.0 || sr_ref > 250.0 {
        throw `pole_r must be 40..250 mm, not ${sr_ref}`;
    }
    let w = sz[0]; let h = sz[1];
    if w < 280.0 || w > 2400.0 || h < 260.0 || h > 1600.0 {
        throw `size must be 280..2400 x 260..1600 mm, not ${w} x ${h}`;
    }

    let dl = detail_level();
    let is_real = art_style() == "realistic";
    let m = model();
    let m_back = n::galv();
    let m_dark = mat("M_Signal_Housing", [0.07, 0.075, 0.08], 0.02, 0.42, "painted_sheet_steel");
    let m_bp_def = mat("M_Signal_Backplate", [0.84, 0.61, 0.08], 0.02, 0.38, "powder_coat");
    let m_yell = mat("M_Sign_Yellow", [0.85, 0.62, 0.08], 0.02, 0.36, "safety_paint");
    let m_red = mat("M_Sign_Red", [0.68, 0.08, 0.07], 0.02, 0.36, "safety_paint");
    let m_wht = mat("M_Sign_White", [0.86, 0.86, 0.84], 0.0, 0.42, "enamel");

    let t_rim = std::style_scale(14.0, 1.35, 1.6);
    let mid_z = h * 0.5;
    let back_y = 0.0;
    let face_y = 0.0;

    if st == "road_sign" {
        let face_of = if is_real { "retroreflector" } else { "safety_paint" };
        let rim_of = if is_real { "retroreflector" } else { "enamel" };
        let m_face = if s.contains("paint") && s.paint != () {
            n::paint(s.paint)
        } else if sh == "diamond" {
            mat("M_Sign_Face_Yellow", [0.86, 0.64, 0.07], 0.0, if is_real { 0.24 } else { 0.36 }, face_of)
        } else {
            mat("M_Sign_Face_Red", [0.70, 0.08, 0.06], 0.0, if is_real { 0.24 } else { 0.36 }, face_of)
        };
        let m_rim = if s.contains("trim") && s.trim != () {
            n::paint(s.trim)
        } else if sh == "diamond" {
            m_dark
        } else {
            mat("M_Sign_Rim_White", [0.88, 0.88, 0.86], 0.0, if is_real { 0.24 } else { 0.40 }, rim_of)
        };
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
        let plate_t = if dl >= 1 { 10.0 } else { 8.0 };
        m.add(extrude("sign_plate", m_back, outer, plate_t).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, plate_t, mid_z]));
        m.add(extrude("sign_face", m_face, inner, 6.0).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, 0.0, mid_z]));
        m.add(extrude("sign_border", m_rim, outer, [inner], 9.0).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, 1.0, mid_z]));
        if txt != "" {
            let lines = txt.split("\n");
            let max_chars = 1;
            for ln in lines {
                if ln.len() > max_chars { max_chars = ln.len(); }
            }
            let avail_w = if sh == "diamond" { rad * 1.02 } else if sh == "octagon" { rad * 1.38 } else { w * 0.78 };
            let avail_h = if sh == "diamond" { rad * 0.76 } else if sh == "octagon" { rad * 1.10 } else { h * 0.68 };
            let est_w_units = max_chars.to_float() * 0.78;
            let est_h_units = lines.len().to_float() * 1.35 - 0.35;
            let th_mm = n::hi(28.0, n::lo(avail_w / est_w_units, avail_h / est_h_units));
            let glyphs = text_mesh("sign_text", m_rim, txt, th_mm, 8.0, 0.14);
            for gp in glyphs {
                m.add(gp.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, -4.0, mid_z]));
            }
        }
        back_y = plate_t;
        face_y = if txt != "" { -12.0 } else { -8.0 };
        if br != "none" {
            let chan_h = h * 0.62;
            m.add(hw::bevel_box("rear_channel", m_back, [0.0, back_y + 18.0, mid_z], 48.0, 38.0, chan_h, 3.0));
            if br == "pole" {
                let y_mate = back_y + 50.0;
                m.add(pole_clamp("rs_clamp_c", m_dark, n::bright(), y_mate + sr_ref, sr_ref, mid_z, dl));
                back_y = y_mate;
            } else {
                let bzs = [mid_z - chan_h * 0.34, mid_z + chan_h * 0.34];
                for ci in 0..bzs.len() {
                    let bz = bzs[ci];
                    m.add(hw::bevel_box(`wall_plate_${ci}`, m_dark, [0.0, back_y + 44.0, bz], 96.0, 18.0, 40.0, 2.5));
                    if dl >= 1 {
                        for bx in [-32.0, 32.0] {
                            m.add(hw::bolt_washer(`wall_b_${ci}_${bx.round().to_int()}`, n::bright(), [bx, back_y + 35.0, bz], [0.0, -1.0, 0.0], 11.0, 8.0));
                        }
                    }
                }
                back_y = back_y + 53.0;
            }
        }
    } else if st == "traffic_signal" {
        let custom_paint = s.contains("paint") && s.paint != ();
        let m_bp = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { m_bp_def };
        let m_mount = if custom_paint { n::paint(s.paint) } else { mat("M_Signal_Mount", [0.075, 0.08, 0.085], 0.02, 0.44, "painted_sheet_steel") };
        let hd = n::lo(n::hi(w * 0.72, 220.0), 340.0);

        // Slim 3-panel formed-sheet backplate (4.5 mm wall with 16 mm perimeter return flange & hem, restrained powder-coat wear)
        // Split into 3 stacked UV sets (upper/mid/lower) with 2 mm stamped horizontal seam grooves for high texel density
        let bp_w = w + 76.0;
        let bp_h = h + 76.0;
        let bp_bay_h = bp_h / 3.0;
        let bp_sec_h = bp_bay_h - 2.0;
        let bp_rect = [[-bp_w * 0.5, -bp_sec_h * 0.5], [bp_w * 0.5, -bp_sec_h * 0.5], [bp_w * 0.5, bp_sec_h * 0.5], [-bp_w * 0.5, bp_sec_h * 0.5]];
        let bp_outline = fillet_poly(bp_rect, 8.0, if dl >= 2 { 3 } else { 2 });
        let custom_trim = s.contains("trim") && s.trim != ();
        for bi in 0..3 {
            let m_bp = if custom_trim {
                n::paint(s.trim)
            } else {
                mat(`M_Signal_Backplate_${bi}`, [0.84, 0.61, 0.08], 0.02, 0.38, "powder_coat")
            };
            let bp_z = mid_z + (1.0 - bi.to_float()) * bp_bay_h;
            let bp_sheet = formed_sheet(`backplate_${bi}`, m_bp, bp_outline, 4.5, 16.0, 8.0, 4.0)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([0.0, hd * 0.5 + 12.0, bp_z]);
            m.add(bp_sheet);
        }

        // 3 stacked signal compartments separated by clean 4 mm reveal seams + rear coupling spine + side latches
        let pitch = h * 0.305;
        let comp_h = pitch - 4.0;
        let spine_w = w * 0.60;
        let spine_d = hd * 0.48;
        m.add(hw::bevel_box("housing_spine", m_mount, [0.0, hd * 0.5 - spine_d * 0.5 - 2.0, mid_z], spine_w, spine_d, h * 0.88, 4.0));

        let lens_r = n::lo(w * 0.35, comp_h * 0.40);
        let visor_len = lens_r * 1.35;
        let lens_depth = 34.0;
        let r_bore = lens_r * 0.78;
        let lr = r_bore * 0.90;

        let active_flags = switch sig_state {
            "red" => [true, false, false],
            "amber" => [false, true, false],
            "green" => [false, false, true],
            "all" => [true, true, true],
            _ => [false, false, false],
        };
        let lens_defs = [
            ["red", [0.65, 0.06, 0.04], [1.0, 0.12, 0.06], 3.8],
            ["amber", [0.68, 0.36, 0.04], [1.0, 0.60, 0.06], 3.4],
            ["green", [0.06, 0.55, 0.18], [0.10, 0.92, 0.32], 3.4],
        ];

        for i in 0..3 {
            let lz = mid_z + (1.0 - i.to_float()) * pitch;
            // Per-compartment UV material splits preserve high texel density across housing & visor surfaces
            let m_comp = if custom_paint {
                n::paint(s.paint)
            } else {
                mat(`M_Signal_Housing_${i}`, [0.07, 0.075, 0.08], 0.02, 0.42, "painted_sheet_steel")
            };
            let m_visor = if custom_paint {
                n::paint(s.paint)
            } else {
                mat(`M_Signal_Visor_${i}`, [0.045, 0.048, 0.052], 0.02, 0.56, "powder_coat")
            };
            m.add(hw::bevel_box(`comp_box_${i}`, m_comp, [0.0, 0.0, lz], w, hd, comp_h, 12.0));
            if dl >= 1 {
                // Side door hinges on -X and quarter-turn latches on +X
                m.add(rod(`comp_hinge_${i}`, m_comp, [-w * 0.5 - 3.0, -hd * 0.34, lz - 24.0], [-w * 0.5 - 3.0, -hd * 0.34, lz + 24.0], 5.5, 8));
                m.add(hw::bevel_box(`comp_latch_${i}`, n::bright(), [w * 0.5 + 2.0, -hd * 0.32, lz], 8.0, 14.0, 26.0, 1.5));
            }

            let def = lens_defs[i];
            let ltag = def[0];
            let base_col = def[1];
            let lit_col = def[2];
            let strength = def[3];
            let is_on = active_flags[i];
            let m_lens = if is_on {
                mat_lit(`M_Sig_${ltag}_On`, base_col, 0.0, 0.12, lit_col, 1.55, "optical_polycarbonate")
            } else {
                mat(`M_Sig_${ltag}_Off`, [base_col[0] * 0.24, base_col[1] * 0.24, base_col[2] * 0.24], 0.0, 0.18, "optical_polycarbonate")
            };
            let opt_o = [0.0, -hd * 0.5 + 2.0, lz];
            m.add(hw::optical_lens_module(
                `sig_${i}`,
                m_visor,
                n::rubber(),
                m_lens,
                opt_o,
                [0.0, -1.0, 0.0],
                lens_r,
                lens_depth,
                lit_col,
                if is_on { strength } else { 0.0 },
                visor_len,
                true
            ));
            // Stepped dark visor-baffle inner rim + dimmer concentric Fresnel ring to break up flat uniform disc glow
            let b_sides = if dl >= 2 { 28 } else if dl == 1 { 18 } else { 12 };
            m.add(lathe(`sig_${i}_baffle_rim`, m_visor, opt_o, [0.0, -1.0, 0.0], [
                [lr * 0.88, 14.0],
                [r_bore * 0.98, 14.0],
                [r_bore * 0.98, 20.5],
                [lr * 0.90, 20.5]
            ], b_sides));
            if dl >= 1 {
                let m_fresnel = if is_on {
                    mat_lit(`M_Sig_${ltag}_Ring_On`, [base_col[0] * 0.55, base_col[1] * 0.55, base_col[2] * 0.55], 0.0, 0.16, lit_col, 0.55, "optical_polycarbonate")
                } else {
                    mat(`M_Sig_${ltag}_Ring_Off`, [base_col[0] * 0.16, base_col[1] * 0.16, base_col[2] * 0.16], 0.0, 0.22, "optical_polycarbonate")
                };
                // Stepped concentric Fresnel ring seated solidly into both the convex lens (back) and baffle_rim (outer perimeter)
                m.add(lathe(`sig_${i}_fresnel_ring`, m_fresnel, opt_o, [0.0, -1.0, 0.0], [
                    [lr * 0.48, 13.2],
                    [lr * 0.88, 10.5],
                    [lr * 0.93, 10.5],
                    [lr * 0.93, 18.0],
                    [lr * 0.85, 18.0],
                    [lr * 0.85, 16.2],
                    [lr * 0.74, 17.8],
                    [lr * 0.74, 16.0],
                    [lr * 0.62, 17.5],
                    [lr * 0.62, 15.8],
                    [lr * 0.48, 17.2]
                ], b_sides));
            }
        }

        let rear_face_y = hd * 0.5 + 4.0;
        back_y = hd * 0.5 + 12.0;
        face_y = -hd * 0.5 + 2.0 - lens_depth * 0.28 - visor_len;
        if br != "none" {
            if br == "pole" {
                let arm_len = 122.5;
                let y_mate = rear_face_y + arm_len;
                let y_pole_center = y_mate + sr_ref;
                // Each clamp conforms directly to the pole's actual local tapered radius around shared centerline y_pole_center
                let cl_specs = [
                    ["c", mid_z, sr_ref],
                    ["0", mid_z - h * 0.34, sr_ref + (h * 0.34) * taper_slope],
                    ["1", mid_z + h * 0.34, sr_ref - (h * 0.34) * taper_slope]
                ];
                for cs in cl_specs {
                    let ctag = cs[0];
                    let sz_m = cs[1];
                    let r_loc = cs[2];
                    let arm_end_y = y_pole_center - (r_loc + 0.25) - 8.0;
                    m.add(rod(`mount_arm_${ctag}`, m_mount, [0.0, rear_face_y - 12.0, sz_m], [0.0, arm_end_y, sz_m], 20.0, if dl >= 2 { 14 } else { 8 }));
                    m.add(pole_clamp(`sig_clamp_${ctag}`, m_mount, n::bright(), y_pole_center, r_loc, sz_m, dl));
                }
                back_y = y_mate;
            } else {
                let arm_len = 52.0;
                let szs = [mid_z - h * 0.36, mid_z + h * 0.36];
                for ci in 0..szs.len() {
                    let sz_m = szs[ci];
                    m.add(rod(`mount_arm_${ci}`, m_mount, [0.0, rear_face_y - 12.0, sz_m], [0.0, rear_face_y + arm_len, sz_m], 20.0, if dl >= 2 { 14 } else { 8 }));
                    m.add(hw::bevel_box(`mount_flange_${ci}`, m_mount, [0.0, rear_face_y + arm_len, sz_m], 110.0, 20.0, 110.0, 4.0));
                    if dl >= 1 {
                        for fx in [-36.0, 36.0] {
                            for fz in [-36.0, 36.0] {
                                m.add(hw::bolt_washer(`mb_${ci}_${fx.round().to_int()}_${fz.round().to_int()}`, n::bright(), [fx, rear_face_y + arm_len - 10.0, sz_m + fz], [0.0, -1.0, 0.0], 11.0, 8.0));
                            }
                        }
                    }
                }
                back_y = rear_face_y + arm_len + 10.0;
            }
        }
    } else {
        // lightbox
        let m_hs = if s.contains("paint") && s.paint != () { n::paint(s.paint) } else { n::galv() };
        let lb_on = sig_state != "off";
        let m_face = if lb_on {
            mat_lit("M_Lightbox_On", [0.90, 0.88, 0.78], 0.0, 0.16, [0.95, 0.92, 0.80], 2.8, "optical_polycarbonate")
        } else {
            mat("M_Lightbox_Off", [0.68, 0.68, 0.64], 0.0, 0.20, "optical_polycarbonate")
        };
        let ld = 140.0;
        m.add(hw::bevel_box("lb_body", m_hs, [0.0, 0.0, mid_z], w, ld, h, 8.0));
        m.add(hw::bevel_box("lb_bezel", m_dark, [0.0, -ld * 0.5 - 3.0, mid_z], w - 24.0, 14.0, h - 24.0, 3.0));
        m.add(n::crate("lb_face", m_face, [0.0, -ld * 0.5 - 7.0, mid_z], w - 56.0, 10.0, h - 56.0));
        if txt != "" {
            let lines = txt.split("\n");
            let max_chars = 1;
            for ln in lines {
                if ln.len() > max_chars { max_chars = ln.len(); }
            }
            let avail_w = (w - 84.0) * 0.88;
            let avail_h = (h - 84.0) * 0.78;
            let est_w_units = max_chars.to_float() * 0.78;
            let est_h_units = lines.len().to_float() * 1.35 - 0.35;
            let th_mm = n::hi(28.0, n::lo(avail_w / est_w_units, avail_h / est_h_units));
            let glyphs = text_mesh("lb_text", m_dark, txt, th_mm, 8.0, 0.14);
            for gp in glyphs {
                m.add(gp.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, -ld * 0.5 - 10.0, mid_z]));
            }
        }
        if dl >= 1 {
            m.add(hw::cable_gland("lb_gland", n::steel(), n::bright(), [w * 0.34, 0.0, 0.0], [0.0, 0.0, -1.0], 14.0, 44.0));
            for cx in [-1.0, 1.0] {
                for cz in [-1.0, 1.0] {
                    m.add(hw::bolt_washer(`lb_b_${cx}_${cz}`, n::bright(), [cx * (w * 0.5 - 18.0), -ld * 0.5 - 6.0, mid_z + cz * (h * 0.5 - 18.0)], [0.0, -1.0, 0.0], 10.0, 7.0));
                }
            }
        }
        back_y = ld * 0.5;
        face_y = if txt != "" { -ld * 0.5 - 18.0 } else { -ld * 0.5 - 12.0 };
        if br != "none" {
            if br == "pole" {
                let y_mate = back_y + 70.0;
                m.add(hw::bevel_box("lb_standoff", m_dark, [0.0, back_y + 32.0, mid_z], 88.0, 66.0, 76.0, 3.0));
                m.add(pole_clamp("lb_clamp", m_dark, n::bright(), y_mate + sr_ref, sr_ref, mid_z, dl));
                back_y = y_mate;
            } else {
                let bl = 24.0;
                m.add(hw::bevel_box("lb_bracket", m_dark, [0.0, back_y + bl * 0.5, mid_z], w * 0.55, bl, 90.0, 3.0));
                back_y += bl;
            }
        }
    }

    m.port("mount", [0.0, back_y, mid_z], [0.0, 1.0, 0.0], #{ kind: "sign_mount", size: 120.0, gender: "male", radius: 48.0 });
    m.site("face", [0.0, -1.0, 0.0], [0.0, face_y, mid_z], [w, h]);
    m.report("sign_fixture", #{ style: st, shape: sh, width: w, height: h, bracket: br, state: sig_state });
    m
}
