// Universal cantilevered bracket arm / gooseneck / gallows arm source part (System 3 of 4; D-10, D-11, D-14, D-15).
// Supports upsweep_arc, gooseneck, angled_knee, and straight profiles across round, octagonal, box_chamfered,
// i_beam, and timber_beam sections with tapered_sweep parallel-transport frames (zero twist through vertical).
// Canonical frame: root mating plane at Z = 0 facing -Z (except slip_socket: vertical pole-top bore at [0,0,0]
// facing [0,-1,0] to mate structural_post.top [0,0,+1] upright at roll=0); arm reaches +Z, rises +Y.
import "_works" as n;

fn help() {
    #{ role: "sub_assembly",
       makes: "a universal cantilevered bracket arm, gooseneck arch, mitered box-beam knee boom, or timber gallows arm with bolted/spigot/slip-socket/round-flange root mounts, under-strut/over-tie/knee-gusset bracing, and tenon/drop-pendant/flange/clevis tips",
       fits: #{ kind: "bracket_arm", min: [60, 60, 250], max: [600, 2200, 3600], styles: ["civil", "industrial", "sci-fi", "frontier"], ports: ["root", "tip"] },
       units: "mm",
       fields: #{
           profile_kind: "arm centerline profile: upsweep_arc, gooseneck, angled_knee, or straight (upsweep_arc)",
           section: "cross-section: round, octagonal, box_chamfered, i_beam, or timber_beam (round)",
           reach: "horizontal outward reach along +Z in mm, 250..3600 (1400)",
           rise: "vertical rise along +Y in mm, -400..1600 (420)",
           bend_r: "optional bend radius in mm validated by validate_pipe_bend (auto)",
           root_size: "root cross-section depth in mm, 32..240 (88)",
           tip_size: "tip cross-section depth in mm, 24..root_size (60)",
           arms: "number of arms: 1 or 2 (1; mirror_pair on flange mounts, 180 deg opposing on slip_socket)",
           root_kind: "root attachment: bolted_flange, slip_socket, spigot, or round_flange (bolted_flange)",
           root_flange_w: "root bolted_flange width X (or OD for round_flange) in mm, 60..420 (160)",
           root_flange_h: "root bolted_flange height Y in mm, 60..420 (200)",
           root_port_size: "optional root port nominal diameter in mm (derived from flange or root_size)",
           brace_kind: "structural bracing: none, under_strut, over_tie, or knee_gusset (under_strut)",
           tip_kind: "tip termination: tenon, drop_pendant, flange, or clevis_lug (tenon)",
           tip_d: "tip port nominal diameter in mm, 24..180 (60; 120 flange; 48 clevis_lug)",
           fastener_m: "ISO metric fastener diameter M: 6, 8, 10, 12, 16, or 20 (10)",
           material_kind: "primary material: galv_steel, cast_iron, anodized_alu, or timber (galv_steel)",
           paint: "optional paint override name from _works palette",
           trim: "optional fastener/hardware trim paint override"
       },
       places: #{
           root: "root mating port at [0, 0, 0] facing -Z (or [0, -1, 0] for slip_socket)",
           tip: "tip attachment port at arm end (pole_top, pendant_mount, flange, or clevis)",
           arm_top: "clear accessory mounting site on upper horizontal boom face (angled_knee / straight)"
       },
       example: #{ profile_kind: "upsweep_arc", section: "octagonal", reach: 1400, rise: 420, root_size: 88, tip_size: 60, root_kind: "bolted_flange", root_flange_w: 156, root_flange_h: 320, brace_kind: "under_strut", tip_kind: "tenon", tip_d: 60, fastener_m: 10, material_kind: "galv_steel" } }
}

// ---- 2D CCW cross-section builders (matched vertex counts start -> end for tapered_sweep)

fn chamfer_rect_2d(hx, hy, c) {
    let cc = n::lo(c, n::lo(hx, hy) * 0.44);
    [
        [hx - cc, -hy], [hx, -hy + cc],
        [hx, hy - cc], [hx - cc, hy],
        [-hx + cc, hy], [-hx, hy - cc],
        [-hx, -hy + cc], [-hx + cc, -hy]
    ]
}

fn circle_2d(r, sides) {
    let pts = [];
    for i in 0..sides {
        let a = 2.0 * PI() * i.to_float() / sides.to_float();
        pts.push([r * a.cos(), r * a.sin()]);
    }
    pts
}

fn section_2d(section, sz, dl) {
    let h = sz * 0.5;
    if section == "round" {
        let sides = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 10 };
        return circle_2d(h, sides);
    }
    if section == "octagonal" {
        let pts = [];
        for i in 0..8 {
            let a = PI() / 8.0 + 2.0 * PI() * i.to_float() / 8.0;
            pts.push([h * a.cos(), h * a.sin()]);
        }
        return pts;
    }
    if section == "box_chamfered" {
        return chamfer_rect_2d(h * 0.88, h, h * 0.22);
    }
    if section == "timber_beam" {
        return chamfer_rect_2d(h * 0.84, h, h * 0.12);
    }
    // i_beam: 12-point rolled wide-flange CCW section
    let hx = h * 0.86;
    let tf = n::hi(4.0, sz * 0.14);
    let hw = n::hi(3.0, sz * 0.08);
    [
        [-hx, -h], [hx, -h], [hx, -h + tf],
        [hw, -h + tf], [hw, h - tf],
        [hx, h - tf], [hx, h], [-hx, h],
        [-hx, h - tf], [-hw, h - tf],
        [-hw, -h + tf], [-hx, -h + tf]
    ]
}

fn is_valid_metric(mv) {
    for allowed in [6.0, 8.0, 10.0, 12.0, 16.0, 20.0] {
        if (mv - allowed).abs() < 0.01 { return true; }
    }
    false
}

// Compute cumulative arc length and linearly sample a 3D polyline at fraction `u` in [0..1].
fn sample_path(path, u) {
    let cum = [0.0];
    let total = 0.0;
    for i in 1..path.len() {
        let d = vlen(vsub(path[i], path[i - 1]));
        total += d;
        cum.push(total);
    }
    if total < 1e-6 {
        return #{ pos: path[0], dir: [0.0, 0.0, 1.0], u: 0.0 };
    }
    let target = total * n::hi(0.0, n::lo(1.0, u));
    for i in 1..path.len() {
        if cum[i] >= target || i == path.len() - 1 {
            let seg = n::hi(1e-6, cum[i] - cum[i - 1]);
            let t = (target - cum[i - 1]) / seg;
            let p = vadd(path[i - 1], vmul(vsub(path[i], path[i - 1]), t));
            let d = vunit(vsub(path[i], path[i - 1]));
            return #{ pos: p, dir: d, u: target / total };
        }
    }
    #{ pos: path[path.len() - 1], dir: [0.0, 0.0, 1.0], u: 1.0 }
}

// Find sample along polyline closest to target Z coordinate.
fn sample_path_at_z(path, z_target) {
    let best_i = 0;
    let best_dz = 1e9;
    let cum = [0.0];
    let total = 0.0;
    for i in 1..path.len() {
        total += vlen(vsub(path[i], path[i - 1]));
        cum.push(total);
    }
    for i in 1..path.len() {
        let z0 = path[i - 1][2];
        let z1 = path[i][2];
        if (z0 <= z_target && z1 >= z_target) || (z0 >= z_target && z1 <= z_target) {
            let dz = z1 - z0;
            let t = if dz.abs() < 1e-6 { 0.5 } else { (z_target - z0) / dz };
            let p = vadd(path[i - 1], vmul(vsub(path[i], path[i - 1]), t));
            let d = vunit(vsub(path[i], path[i - 1]));
            let s_cur = cum[i - 1] + vlen(vsub(p, path[i - 1]));
            return #{ pos: p, dir: d, u: s_cur / n::hi(1e-6, total) };
        }
        let dist = (z1 - z_target).abs();
        if dist < best_dz {
            best_dz = dist;
            best_i = i;
        }
    }
    let d = vunit(vsub(path[best_i], path[n::hi(0, best_i - 1)]));
    #{ pos: path[best_i], dir: d, u: cum[best_i] / n::hi(1e-6, total) }
}

// Build a clean wrapped collar band around an arm cross-section at `pos` oriented along `dir`.
fn wrap_collar(nm, mat_hw, pos, dir, sz, len_mm, thick_mm) {
    let half = sz * 0.5 + thick_mm;
    let prof = chamfer_rect_2d(half * 0.90, half, half * 0.16);
    let p = extrude_beveled(nm, mat_hw, prof, len_mm, n::lo(1.6, thick_mm * 0.25))
        .moved([0.0, 0.0, -len_mm * 0.5]);
    // Orient local +Z onto dir in the YZ plane (tilt about +X)
    let pitch_deg = (-dir[1]).atan(dir[2]) * 180.0 / PI();
    p.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], pitch_deg).moved(pos)
}

// Build a single arm assembly (centerline + sweep + brace + tip hardware + arm_top site if applicable).
// Returns #{ parts, tip_pos, tip_dir, tip_kind_port, tip_gender, tip_size, arm_top_site }.
fn build_arm_unit(
    tag, m_primary, m_hw, m_fast,
    profile_kind, section, reach, rise, bend_r_opt,
    root_size, tip_size, root_kind, root_flange_w, root_flange_h, root_port_size,
    brace_kind, tip_kind, tip_d, fastener_m, dl
) {
    let ps = [];
    let is_timber = section == "timber_beam";

    // Vertical anchor elevation of arm root on mounting face
    let arm_y0 = if root_kind == "bolted_flange" {
        if brace_kind == "under_strut" { root_flange_h * 0.24 }
        else if brace_kind == "over_tie" { -root_flange_h * 0.22 }
        else { 0.0 }
    } else if root_kind == "slip_socket" {
        92.0
    } else {
        0.0
    };

    // Slightly embed start inside root flange / collar / sleeve so CSG merges watertight
    let root_bore_r = root_port_size * 0.5;
    let sleeve_outer_r = root_bore_r + n::hi(10.0, root_size * 0.12);
    let root_fl_t = n::hi(12.0, n::lo(20.0, root_size * 0.20));
    let z_start = if root_kind == "bolted_flange" || root_kind == "round_flange" || root_kind == "spigot" { 4.0 }
        else { root_bore_r + 2.0 };

    // Build centerline waypoints & exact tangent circular arc path
    let wp = [];
    let path = [];
    let min_clr = if profile_kind == "angled_knee" { 0.0 } else { 1.5 };
    let arc_tol = if dl >= 2 { 0.6 } else if dl == 1 { 1.8 } else { 5.0 };

    if profile_kind == "straight" {
        wp = [[0.0, arm_y0, z_start], [0.0, arm_y0 + rise, reach]];
        validate_pipe_bend(wp, [], root_size, min_clr);
        path = wp;
    } else if profile_kind == "angled_knee" {
        // Short horizontal root stub exiting flange squarely so arm never protrudes behind Z=0 or clips upper bolts
        let z_stub = n::lo(reach * 0.24, n::hi(root_fl_t + 26.0, root_size * 0.72));
        let z_knee = n::hi(z_stub + 80.0, n::hi(root_size * 1.4, n::lo(reach * 0.36, 360.0)));
        if z_knee > reach - 100.0 { z_knee = n::hi(z_stub + 20.0, reach * 0.58); }
        wp = [[0.0, arm_y0, z_start], [0.0, arm_y0, z_stub], [0.0, arm_y0 + rise, z_knee], [0.0, arm_y0 + rise, reach]];
        let br = if bend_r_opt != () { bend_r_opt } else { 0.0 };
        validate_pipe_bend(wp, br, root_size, min_clr);
        path = if br > 0.5 { fillet_path_3d(wp, br, arc_tol) } else { wp };
    } else if profile_kind == "upsweep_arc" {
        let z1 = n::hi(z_start + 80.0, reach * 0.22);
        let z2 = n::hi(z1 + 100.0, reach * 0.72);
        wp = [
            [0.0, arm_y0, z_start],
            [0.0, arm_y0 + rise * 0.14, z1],
            [0.0, arm_y0 + rise, z2],
            [0.0, arm_y0 + rise, reach]
        ];
        // Compute safe auto bend radius clamped to shortest segment tangent budget
        let s0 = vlen(vsub(wp[1], wp[0]));
        let s1 = vlen(vsub(wp[2], wp[1]));
        let s2 = vlen(vsub(wp[3], wp[2]));
        let d0 = vunit(vsub(wp[1], wp[0]));
        let d1 = vunit(vsub(wp[2], wp[1]));
        let d2 = vunit(vsub(wp[3], wp[2]));
        let th1 = n::hi(-1.0, n::lo(1.0, vdot(d0, d1))).acos();
        let th2 = n::hi(-1.0, n::lo(1.0, vdot(d1, d2))).acos();
        let k1 = n::hi(0.05, (th1 * 0.5).tan());
        let k2 = n::hi(0.05, (th2 * 0.5).tan());
        let r_lim = n::lo(s0 / k1, n::lo(s1 / (k1 + k2), s2 / k2)) * 0.88;
        let br = if bend_r_opt != () {
            bend_r_opt
        } else {
            n::hi(1.5 * root_size, n::lo(n::hi(1.5 * root_size, 0.22 * reach), r_lim))
        };
        validate_pipe_bend(wp, br, root_size, min_clr);
        path = fillet_path_3d(wp, br, arc_tol);
    } else {
        // gooseneck: graceful horizontal-exit -> sweeping 180° arch -> vertical-downward drop
        let crest_y = n::hi(rise, root_size * 2.2 + 80.0);
        let drop_len = n::hi(tip_size * 2.0 + 40.0, crest_y * 0.48);
        let z_a = z_start + n::hi(root_size * 1.4, n::lo((reach - z_start) * 0.22, 130.0));
        let z_b = n::hi(z_a + 60.0, z_start + (reach - z_start) * 0.48);
        let z_c = reach;
        wp = [
            [0.0, arm_y0, z_start],
            [0.0, arm_y0, z_a],
            [0.0, arm_y0 + crest_y, z_b],
            [0.0, arm_y0 + crest_y, z_c],
            [0.0, arm_y0 + crest_y - drop_len, z_c]
        ];
        let s0 = vlen(vsub(wp[1], wp[0]));
        let s1 = vlen(vsub(wp[2], wp[1]));
        let s2 = vlen(vsub(wp[3], wp[2]));
        let s3 = vlen(vsub(wp[4], wp[3]));
        let d0 = vunit(vsub(wp[1], wp[0]));
        let d1 = vunit(vsub(wp[2], wp[1]));
        let d2 = vunit(vsub(wp[3], wp[2]));
        let d3 = vunit(vsub(wp[4], wp[3]));
        let k1 = n::hi(0.05, (n::hi(-1.0, n::lo(1.0, vdot(d0, d1))).acos() * 0.5).tan());
        let k2 = n::hi(0.05, (n::hi(-1.0, n::lo(1.0, vdot(d1, d2))).acos() * 0.5).tan());
        let k3 = n::hi(0.05, (n::hi(-1.0, n::lo(1.0, vdot(d2, d3))).acos() * 0.5).tan());
        let r_lim = n::lo(s0 / k1, n::lo(s1 / (k1 + k2), n::lo(s2 / (k2 + k3), s3 / k3))) * 0.90;
        let br = if bend_r_opt != () {
            bend_r_opt
        } else {
            n::lo(n::hi(1.5 * root_size, 0.34 * reach), r_lim)
        };
        validate_pipe_bend(wp, br, root_size, min_clr);
        path = fillet_path_3d(wp, br, arc_tol);
    }

    let sec_s = section_2d(section, root_size, dl);
    let sec_e = section_2d(section, tip_size, dl);
    ps.push(tapered_sweep(`${tag}_arm`, m_primary, sec_s, sec_e, path, [0.0, 1.0, 0.0]));

    // Root collar/gusset wrap on timber beam or angled_knee flange root
    if is_timber {
        let strap_w = n::hi(38.0, fastener_m * 3.4);
        let strap_t = 6.0;
        ps.push(wrap_collar(`${tag}_root_strap`, m_hw, [0.0, arm_y0, z_start + strap_w * 0.5 + 8.0], [0.0, 0.0, 1.0], root_size, strap_w, strap_t));
        let hb = hex_bolt_washer(`${tag}_rstrap_b`, m_fast, [root_size * 0.42 + strap_t, arm_y0, z_start + strap_w * 0.5 + 8.0], [1.0, 0.0, 0.0], fastener_m, dl);
        ps.append(mirror_pair(hb, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
    }

    // ---- Bracing (ZERO scroll_arch anywhere!)
    if brace_kind == "under_strut" {
        let attach_z = n::hi(z_start + 220.0, reach * 0.56);
        let sp = sample_path_at_z(path, attach_z);
        let cur_sz = root_size + (tip_size - root_size) * sp.u;
        let strut_y0 = if root_kind == "bolted_flange" { -root_flange_h * 0.30 } else { -120.0 };
        let z_lug_back = if root_kind == "slip_socket" { root_bore_r + 2.0 } else { 4.0 };
        let z_lug_front = if root_kind == "slip_socket" { sleeve_outer_r + 36.0 } else { root_fl_t + 36.0 };
        let z_lug_mid = 0.5 * (z_lug_back + z_lug_front);
        let z_lug_half = 0.5 * (z_lug_front - z_lug_back);
        let z_pin = z_lug_front - 14.0;
        let lug_p0 = [0.0, strut_y0, z_pin];
        let lug_p1 = [sp.pos[0], sp.pos[1] - cur_sz * 0.5 - 22.0, sp.pos[2]];

        if is_timber {
            // Chamfered 45° timber knee-brace strut + wrought-iron wrap strap with through-bolts
            let str_sz = n::hi(44.0, root_size * 0.68);
            let p_a = [0.0, strut_y0 - 4.0, z_lug_back + 4.0];
            let p_b = [sp.pos[0], sp.pos[1] - cur_sz * 0.25, sp.pos[2]];
            let t_sec = section_2d("timber_beam", str_sz, dl);
            ps.push(tapered_sweep(`${tag}_strut`, m_primary, t_sec, t_sec, [p_a, p_b], [0.0, 1.0, 0.0]));
            // Wrap-around steel collar strap clamping mid-beam knee join
            let sw = n::hi(44.0, fastener_m * 3.8);
            ps.push(wrap_collar(`${tag}_mid_strap`, m_hw, sp.pos, sp.dir, cur_sz, sw, 6.0));
            let mb = hex_bolt_washer(`${tag}_mstrap_b`, m_fast, [cur_sz * 0.42 + 6.0, sp.pos[1], sp.pos[2]], [1.0, 0.0, 0.0], fastener_m, dl);
            ps.append(mirror_pair(mb, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            // Lower steel anchor stirrup on flange/post root
            let low_lug = block(`${tag}_low_shoe`, m_hw, [-str_sz * 0.52, strut_y0 - str_sz * 0.55, z_lug_back], [str_sz * 0.52, strut_y0 + str_sz * 0.55, z_lug_front + 6.0]);
            ps.push(low_lug);
            let lb = hex_bolt_washer(`${tag}_lshoe_b`, m_fast, [str_sz * 0.52, strut_y0, z_pin], [1.0, 0.0, 0.0], fastener_m, dl);
            ps.append(mirror_pair(lb, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        } else {
            // Twin clevis lugs + ISO hex pivot pin at root lower plate + tubular diagonal strut + under-arm wrap collar & clevis
            let c_gap = n::hi(12.0, root_size * 0.16);
            let lug_t = 8.0;
            let ear_prof = chamfer_rect_2d(z_lug_half, 20.0, 6.0);
            let ear_raw = extrude_beveled(`${tag}_root_lug`, m_hw, ear_prof, lug_t, 1.4)
                .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
                .moved([c_gap, strut_y0, z_lug_mid]);
            ps.append(mirror_pair(ear_raw, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            ps.push(rod(`${tag}_root_pin`, m_fast, [-(c_gap + lug_t + 3.0), strut_y0, z_pin], [c_gap + lug_t + 3.0, strut_y0, z_pin], fastener_m * 0.48, 10));
            let rb = hex_bolt_washer(`${tag}_root_pb`, m_fast, [c_gap + lug_t, strut_y0, z_pin], [1.0, 0.0, 0.0], fastener_m, dl);
            ps.append(mirror_pair(rb, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

            // Wrap-around under-arm clamp collar + lower clevis lug + pin
            let col_w = n::hi(38.0, cur_sz * 0.62);
            ps.push(wrap_collar(`${tag}_strut_collar`, m_hw, sp.pos, sp.dir, cur_sz, col_w, 6.0));
            let ear_u = extrude_beveled(`${tag}_arm_lug`, m_hw, chamfer_rect_2d(18.0, 18.0, 5.0), lug_t, 1.2)
                .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
                .moved([c_gap, lug_p1[1] + 6.0, lug_p1[2]]);
            ps.append(mirror_pair(ear_u, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            ps.push(rod(`${tag}_arm_pin`, m_fast, [-(c_gap + lug_t + 3.0), lug_p1[1], lug_p1[2]], [c_gap + lug_t + 3.0, lug_p1[1], lug_p1[2]], fastener_m * 0.48, 10));
            let ub = hex_bolt_washer(`${tag}_arm_pb`, m_fast, [c_gap + lug_t, lug_p1[1], lug_p1[2]], [1.0, 0.0, 0.0], fastener_m, dl);
            ps.append(mirror_pair(ub, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

            // Tubular diagonal compression strut joining both clevis pins solidly
            let s_rad = n::hi(12.0, root_size * 0.19);
            let s_sides = if dl >= 2 { 18 } else if dl == 1 { 12 } else { 8 };
            ps.push(rod(`${tag}_strut`, m_primary, lug_p0, lug_p1, s_rad, s_sides));
        }
    } else if brace_kind == "over_tie" {
        let attach_z = n::hi(z_start + 240.0, reach * 0.62);
        let sp = sample_path_at_z(path, attach_z);
        let cur_sz = root_size + (tip_size - root_size) * sp.u;
        let tie_y0 = if root_kind == "bolted_flange" { root_flange_h * 0.34 } else { 155.0 };
        let z_lug_back = if root_kind == "slip_socket" { root_bore_r + 2.0 } else { 4.0 };
        let z_lug_front = if root_kind == "slip_socket" { sleeve_outer_r + 32.0 } else { root_fl_t + 32.0 };
        let z_lug_mid = 0.5 * (z_lug_back + z_lug_front);
        let z_lug_half = 0.5 * (z_lug_front - z_lug_back);
        let p0 = [0.0, tie_y0, z_lug_front - 12.0];
        let p1 = [sp.pos[0], sp.pos[1] + cur_sz * 0.5 + 18.0, sp.pos[2]];

        let c_gap = 10.0;
        let lug_t = 7.0;
        let ear_r = extrude_beveled(`${tag}_tie_lug`, m_hw, chamfer_rect_2d(z_lug_half, 18.0, 5.0), lug_t, 1.2)
            .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
            .moved([c_gap, tie_y0, z_lug_mid]);
        ps.append(mirror_pair(ear_r, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        ps.push(wrap_collar(`${tag}_tie_collar`, m_hw, sp.pos, sp.dir, cur_sz, 36.0, 6.0));
        let ear_u = extrude_beveled(`${tag}_tie_alug`, m_hw, chamfer_rect_2d(16.0, 16.0, 4.0), lug_t, 1.2)
            .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
            .moved([c_gap, p1[1] - 4.0, p1[2]]);
        ps.append(mirror_pair(ear_u, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

        let t_rad = n::hi(7.5, root_size * 0.11);
        ps.push(rod(`${tag}_tie_rod`, m_fast, p0, p1, t_rad, if dl >= 1 { 12 } else { 8 }));
        // Central forged turnbuckle barrel
        let mid = vmul(vadd(p0, p1), 0.5);
        let td = vunit(vsub(p1, p0));
        ps.push(rod(`${tag}_turnbuckle`, m_hw, vsub(mid, vmul(td, 36.0)), vadd(mid, vmul(td, 36.0)), t_rad * 1.9, 6));
    } else if brace_kind == "knee_gusset" {
        let g_t = n::hi(8.0, n::lo(12.0, root_size * 0.13));
        if profile_kind == "angled_knee" && wp.len() >= 4 {
            // Symmetric bolted chamfered side cheek gusset plates straddling the upper mitered knee corner (wp[2])
            // Compute exact interpolated beam half-width at the knee so cheeks seat flush with zero gap
            let k_pt = wp[2];
            let sp_k = sample_path_at_z(path, k_pt[2]);
            let sz_k = root_size + (tip_size - root_size) * sp_k.u;
            let k_hx_factor = if section == "timber_beam" { 0.42 } else if section == "i_beam" { 0.43 } else if section == "box_chamfered" { 0.44 } else { 0.46 };
            let cheek_r_x = sz_k * k_hx_factor - 2.0;
            let k_w = n::hi(85.0, root_size * 1.35);
            let k_h = n::hi(70.0, root_size * 1.10);
            let g_prof = [[-k_w * 0.55, -k_h * 0.60], [k_w * 0.65, -k_h * 0.22], [k_w * 0.65, k_h * 0.48], [-k_w * 0.45, k_h * 0.48], [-k_w * 0.72, -k_h * 0.05]];
            let cheek = extrude_beveled(`${tag}_knee_cheek`, m_hw, g_prof, g_t, n::lo(1.5, g_t * 0.18))
                .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], -90.0)
                .moved([cheek_r_x + g_t, k_pt[1], k_pt[2]]);
            ps.append(mirror_pair(cheek, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            // 4 corner bolts per cheek plate via mirror_pair
            if dl >= 1 {
                for bo in [[-k_w * 0.30, k_h * 0.25], [k_w * 0.40, k_h * 0.25], [-k_w * 0.28, -k_h * 0.25], [k_w * 0.40, -k_h * 0.05]] {
                    let b = hex_bolt_washer(`${tag}_kb_${bo[0].round().to_int()}_${bo[1].round().to_int()}`, m_fast, [cheek_r_x + g_t, k_pt[1] + bo[1], k_pt[2] + bo[0]], [1.0, 0.0, 0.0], n::lo(8.0, fastener_m), dl);
                    ps.append(mirror_pair(b, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
            }
            // Omit horizontal root_gus on pitched angled_knee arms (prevents floating wings & bolt grazing)
        } else if vunit(vsub(wp[1], wp[0]))[1].abs() < 0.20 {
            // Standard triangular under-root stiffening gusset (only when root segment is nearly horizontal)
            let g_drop = n::hi(50.0, n::lo(140.0, root_size * 1.45));
            let g_len = n::hi(90.0, n::lo(240.0, reach * 0.25));
            let g_prof = [[0.0, 0.0], [g_len, 0.0], [g_len, -10.0], [14.0, -g_drop], [0.0, -g_drop]];
            let gus = extrude_beveled(`${tag}_root_gus`, m_hw, g_prof, g_t, 1.4)
                .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], -90.0)
                .moved([g_t * 0.5, arm_y0 - root_size * 0.42, 6.0]);
            ps.push(gus);
        }
    }

    // ---- Proud accessory mounting pad on flat upper boom face (metal angled_knee / straight only; skipped on timber_beam)
    let arm_top_site = ();
    if !is_timber && (profile_kind == "angled_knee" || profile_kind == "straight") && reach >= 500.0 && rise.abs() <= 450.0 {
        let z_boom_mid = if profile_kind == "angled_knee" {
            (wp[2][2] + reach) * 0.5
        } else {
            reach * 0.55
        };
        let sp_t = sample_path_at_z(path, z_boom_mid);
        let pad_l = n::hi(90.0, n::lo(190.0, reach * 0.20));
        let mid_collar_z = if brace_kind == "under_strut" { n::hi(z_start + 220.0, reach * 0.56) }
            else if brace_kind == "over_tie" { n::hi(z_start + 240.0, reach * 0.62) }
            else { -1e6 };
        let clear_of_collar = (z_boom_mid - mid_collar_z).abs() >= pad_l * 0.5 + 32.0;
        if sp_t.dir[2].abs() > 0.96 && clear_of_collar {
            let b_sz = root_size + (tip_size - root_size) * sp_t.u;
            let pad_w = n::hi(44.0, b_sz * 0.80);
            let pad_y0 = sp_t.pos[1] + b_sz * 0.5 - 1.0;
            let pad_t = 3.0; // proud by +2.0 mm over boom top face
            ps.push(extrude_beveled(`${tag}_top_pad`, m_hw, chamfer_rect_2d(pad_w * 0.5, pad_l * 0.5, 5.0), pad_t, 0.8)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
                .moved([0.0, pad_y0, sp_t.pos[2]]));
            arm_top_site = #{ pos: [0.0, pad_y0 + pad_t, sp_t.pos[2]], dir: [0.0, 1.0, 0.0], size: [pad_w, pad_l] };
        }
    }

    // ---- Tip termination & exact typed port
    let tip_end = path[path.len() - 1];
    let tip_tan = vunit(vsub(tip_end, path[path.len() - 2]));
    let tip_sides = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 10 };
    let tip_pos = tip_end;
    let tip_dir = tip_tan;
    let tip_port_kind = "pole_top";
    let tip_gender = "male";

    if tip_kind == "tenon" {
        let tr = tip_d * 0.5;
        let t_len = n::hi(65.0, n::lo(110.0, tip_d * 1.6));
        let col_r = n::hi(tip_size * 0.5 + 3.0, tr + 6.0);
        ps.push(lathe(`${tag}_tip_collar`, m_hw, vsub(tip_end, vmul(tip_tan, 12.0)), tip_tan, [
            [0.0, 0.0], [col_r, 0.0], [col_r, 18.0], [tr, 24.0], [0.0, 24.0]
        ], tip_sides));
        ps.push(lathe(`${tag}_tip_tenon`, m_hw, tip_end, tip_tan, [
            [0.0, -4.0], [tr, -4.0], [tr, t_len - 2.5], [tr - 2.5, t_len], [0.0, t_len]
        ], tip_sides));
        tip_pos = vadd(tip_end, vmul(tip_tan, t_len));
        tip_dir = tip_tan;
        tip_port_kind = "pole_top";
        tip_gender = "male";
    } else if tip_kind == "drop_pendant" {
        let pr = tip_d * 0.5;
        let pd_dir = [0.0, -1.0, 0.0];
        let drop_h = n::hi(42.0, tip_d * 1.1);
        // Stepped flanged threaded pendant nozzle hanging straight downward
        ps.push(lathe(`${tag}_pendant_nozzle`, m_hw, vadd(tip_end, [0.0, 6.0, 0.0]), pd_dir, [
            [0.0, 0.0],
            [n::hi(pr + 12.0, tip_size * 0.58), 0.0],
            [n::hi(pr + 12.0, tip_size * 0.58), 16.0],
            [pr + 5.0, 22.0],
            [pr + 5.0, drop_h - 14.0],
            [pr, drop_h - 12.0],
            [pr, drop_h - 2.0],
            [pr - 2.0, drop_h],
            [0.0, drop_h]
        ], tip_sides));
        tip_pos = vadd(vadd(tip_end, [0.0, 6.0, 0.0]), vmul(pd_dir, drop_h));
        tip_dir = pd_dir;
        tip_port_kind = "pendant_mount";
        tip_gender = "male";
    } else if tip_kind == "flange" {
        let fr = tip_d * 0.5;
        let ft = n::hi(12.0, tip_d * 0.12);
        let pitch_deg = (-tip_tan[1]).atan(tip_tan[2]) * 180.0 / PI();
        let f_disc = lathe(`${tag}_tip_flange`, m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, -4.0], [fr, -4.0], [fr, ft - 1.8], [fr - 1.8, ft], [0.0, ft]
        ], if dl >= 2 { 28 } else { 18 });
        ps.push(f_disc.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], pitch_deg).moved(tip_end));
        let b_cnt = if dl >= 1 && tip_d >= 90.0 { 8 } else { 4 };
        let bm = if tip_d >= 110.0 { 8.0 } else { 6.0 };
        let bs_spec = iso_bolt_spec(bm);
        let br_pt = n::lo(fr - bs_spec.min_edge - 2.0, fr * 0.78);
        if br_pt > 8.0 && dl >= 1 {
            let b_ring = pattern_circle([0.0, 0.0, ft], [0.0, 0.0, 1.0], br_pt, b_cnt);
            for bi in 0..b_ring.len() {
                let bp = b_ring[bi].pos;
                let hb = hex_bolt_washer(`${tag}_tfl_b_${bi}`, m_fast, bp, [0.0, 0.0, 1.0], bm, dl);
                for q in hb {
                    ps.push(q.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], pitch_deg).moved(tip_end));
                }
            }
        }
        tip_pos = vadd(tip_end, vmul(tip_tan, ft));
        tip_dir = tip_tan;
        tip_port_kind = "flange";
        tip_gender = "sym";
    } else {
        // clevis_lug: tip strap band + twin rounded wrought-iron cheek plates + cross-pin hanging under tip
        let sw = n::hi(42.0, tip_d * 0.85);
        let strap_pos = vsub(tip_end, vmul(tip_tan, sw * 0.5 + 8.0));
        ps.push(wrap_collar(`${tag}_tip_strap`, m_hw, strap_pos, tip_tan, tip_size, sw, 6.0));
        let c_gap = n::hi(12.0, tip_d * 0.25);
        let lug_t = 7.0;
        let yoke_y = strap_pos[1] - tip_size * 0.5 - 6.0;
        ps.push(block(`${tag}_clevis_yoke`, m_hw, [-(c_gap + lug_t), yoke_y - 10.0, strap_pos[2] - 20.0], [c_gap + lug_t, yoke_y + 4.0, strap_pos[2] + 20.0]));
        let drop_c = n::hi(42.0, tip_d * 0.88);
        let cheek_p = extrude_beveled(`${tag}_clevis_ear`, m_hw, chamfer_rect_2d(18.0, drop_c * 0.5, 8.0), lug_t, 1.2)
            .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
            .moved([c_gap + lug_t, yoke_y - 6.0 - drop_c * 0.5, strap_pos[2]]);
        ps.append(mirror_pair(cheek_p, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let pin_y = yoke_y - drop_c + 12.0;
        ps.push(rod(`${tag}_clevis_pin`, m_fast, [-(c_gap + lug_t + 3.0), pin_y, strap_pos[2]], [c_gap + lug_t + 3.0, pin_y, strap_pos[2]], fastener_m * 0.48, 10));
        let cb = hex_bolt_washer(`${tag}_cpin_b`, m_fast, [c_gap + lug_t, pin_y, strap_pos[2]], [1.0, 0.0, 0.0], fastener_m, dl);
        ps.append(mirror_pair(cb, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        tip_pos = [0.0, pin_y, strap_pos[2]];
        tip_dir = [0.0, -1.0, 0.0];
        tip_port_kind = "clevis";
        tip_gender = "female";
    }

    #{
        parts: ps,
        tip_pos: tip_pos,
        tip_dir: tip_dir,
        tip_port_kind: tip_port_kind,
        tip_gender: tip_gender,
        tip_size: tip_d,
        arm_top_site: arm_top_site
    }
}

fn make(s) {
    n::fields(s, [
        "profile_kind", "section", "reach", "rise", "bend_r",
        "root_size", "tip_size", "arms",
        "root_kind", "root_flange_w", "root_flange_h", "root_port_size",
        "brace_kind", "tip_kind", "tip_d", "fastener_m",
        "material_kind", "paint", "trim"
    ]);

    // ---- 1. Strict parameter validation & physical refusals
    let profile_kind = n::opt(s, "profile_kind", "upsweep_arc");
    if !["upsweep_arc", "gooseneck", "angled_knee", "straight"].contains(profile_kind) {
        throw `bracket_arm: unknown profile_kind '${profile_kind}'; expected upsweep_arc, gooseneck, angled_knee, or straight`;
    }
    let section = n::opt(s, "section", "round");
    if !["round", "octagonal", "box_chamfered", "i_beam", "timber_beam"].contains(section) {
        throw `bracket_arm: unknown section '${section}'; expected round, octagonal, box_chamfered, i_beam, or timber_beam`;
    }
    let reach = n::opt(s, "reach", 1400.0);
    if reach < 250.0 || reach > 3600.0 {
        throw `bracket_arm: reach must be 250..3600 mm (got ${reach})`;
    }
    let rise = n::opt(s, "rise", 420.0);
    if rise < -400.0 || rise > 1600.0 {
        throw `bracket_arm: rise must be -400..1600 mm (got ${rise})`;
    }
    let root_size = n::opt(s, "root_size", 88.0);
    if root_size < 32.0 || root_size > 240.0 {
        throw `bracket_arm: root_size must be 32..240 mm (got ${root_size})`;
    }
    let tip_size = n::opt(s, "tip_size", n::lo(60.0, root_size));
    if tip_size < 24.0 || tip_size > root_size + 0.01 {
        throw `bracket_arm: tip_size (${tip_size} mm) must be within 24..${root_size} mm (root_size)`;
    }
    let arms = n::opt(s, "arms", 1.0).round();
    if arms != 1.0 && arms != 2.0 {
        throw `bracket_arm: arms must be 1 or 2 (got ${arms})`;
    }

    let root_kind = n::opt(s, "root_kind", "bolted_flange");
    if !["bolted_flange", "slip_socket", "spigot", "round_flange"].contains(root_kind) {
        throw `bracket_arm: unknown root_kind '${root_kind}'; expected bolted_flange, slip_socket, spigot, or round_flange`;
    }
    let root_flange_w = n::opt(s, "root_flange_w", 160.0);
    let root_flange_h = n::opt(s, "root_flange_h", 200.0);
    if (root_kind == "bolted_flange" || root_kind == "round_flange") && (root_flange_w < 60.0 || root_flange_w > 420.0 || root_flange_h < 60.0 || root_flange_h > 420.0) {
        throw `bracket_arm: root_flange_w/h must be 60..420 mm (got ${root_flange_w}x${root_flange_h})`;
    }

    let brace_kind = n::opt(s, "brace_kind", "under_strut");
    if !["none", "under_strut", "over_tie", "knee_gusset"].contains(brace_kind) {
        throw `bracket_arm: unknown brace_kind '${brace_kind}'; expected none, under_strut, over_tie, or knee_gusset`;
    }
    let tip_kind = n::opt(s, "tip_kind", "tenon");
    if !["tenon", "drop_pendant", "flange", "clevis_lug"].contains(tip_kind) {
        throw `bracket_arm: unknown tip_kind '${tip_kind}'; expected tenon, drop_pendant, flange, or clevis_lug`;
    }
    let def_tip_d = if tip_kind == "flange" { 120.0 } else if tip_kind == "clevis_lug" { 48.0 } else { 60.0 };
    let tip_d = n::opt(s, "tip_d", def_tip_d);
    if tip_d < 24.0 || tip_d > 180.0 {
        throw `bracket_arm: tip_d must be 24..180 mm (got ${tip_d})`;
    }
    let fastener_m = n::opt(s, "fastener_m", 10.0);
    if !is_valid_metric(fastener_m) {
        throw `bracket_arm: unsupported fastener_m M${fastener_m}; expected 6, 8, 10, 12, 16, or 20`;
    }
    let spec = iso_bolt_spec(fastener_m);

    let mat_kind = n::opt(s, "material_kind", "galv_steel");
    if !["galv_steel", "cast_iron", "anodized_alu", "timber"].contains(mat_kind) {
        throw `bracket_arm: unknown material_kind '${mat_kind}'; expected galv_steel, cast_iron, anodized_alu, or timber`;
    }

    let def_root_port_size = if root_kind == "bolted_flange" { n::lo(root_flange_w, root_flange_h) }
        else if root_kind == "round_flange" { root_flange_w }
        else { root_size };
    let root_port_size = if s.contains("root_port_size") && s.root_port_size != () {
        num(s.root_port_size)
    } else {
        def_root_port_size
    };
    if root_port_size <= 0.0 {
        throw `bracket_arm: root_port_size must be > 0 mm (got ${root_port_size})`;
    }

    let bend_r_opt = if s.contains("bend_r") && s.bend_r != () { num(s.bend_r) } else { () };

    // Physical compatibility refusals
    if section == "timber_beam" && (profile_kind == "upsweep_arc" || profile_kind == "gooseneck") {
        throw `bracket_arm: section 'timber_beam' cannot be bent into '${profile_kind}'; use 'straight' or 'angled_knee'`;
    }
    if section == "i_beam" && (profile_kind == "gooseneck" || mat_kind == "timber") {
        throw `bracket_arm: invalid combo section 'i_beam' with profile_kind '${profile_kind}' and material_kind '${mat_kind}'`;
    }
    if (brace_kind == "under_strut" || brace_kind == "over_tie") && (root_kind == "spigot" || root_kind == "round_flange") {
        throw `bracket_arm: brace_kind '${brace_kind}' requires root_kind 'bolted_flange' or 'slip_socket' (got '${root_kind}')`;
    }
    if (brace_kind == "under_strut" || brace_kind == "over_tie") && root_kind == "bolted_flange" && root_flange_h < root_size + 140.0 {
        throw `bracket_arm: brace_kind '${brace_kind}' requires root_flange_h (${root_flange_h} mm) >= root_size + 140 (${root_size + 140.0} mm) to clear anchor lug`;
    }
    if (brace_kind == "under_strut" || brace_kind == "over_tie") && reach < 450.0 {
        throw `bracket_arm: brace_kind '${brace_kind}' requires reach >= 450 mm (got ${reach} mm)`;
    }
    if root_kind == "spigot" && root_port_size > root_size * 1.1 + 0.01 {
        throw `bracket_arm: root_kind 'spigot' root_port_size (${root_port_size} mm) exceeds 1.1 * root_size (${root_size * 1.1} mm)`;
    }

    // ---- 2. Lean semantic materials (<= 4 total; verified materials.yaml `of` substances)
    let m_primary = if s.contains("paint") && s.paint != () {
        n::paint(s.paint)
    } else if mat_kind == "galv_steel" {
        mat("M_Arm_Galv", [0.48, 0.50, 0.52], 0.90, 0.40, "galvanized")
    } else if mat_kind == "cast_iron" {
        mat("M_Arm_CastIron", [0.10, 0.105, 0.11], 0.72, 0.58, "cast_iron")
    } else if mat_kind == "anodized_alu" {
        mat("M_Arm_Anodized", [0.22, 0.24, 0.27], 0.82, 0.34, "anodized_aluminum")
    } else {
        mat("M_Arm_Timber", [0.26, 0.16, 0.09], 0.0, 0.74, "wood")
    };

    let m_hw = if mat_kind == "galv_steel" {
        m_primary
    } else if mat_kind == "anodized_alu" {
        mat("M_Arm_HW_Anod", [0.28, 0.30, 0.33], 0.84, 0.36, "anodized_aluminum")
    } else if mat_kind == "timber" {
        mat("M_Arm_HW_Iron", [0.09, 0.095, 0.10], 0.76, 0.56, "cast_iron")
    } else {
        mat("M_Arm_HW_Steel", [0.14, 0.15, 0.16], 0.88, 0.46, "steel")
    };

    let m_fast = if s.contains("trim") && s.trim != () {
        n::paint(s.trim)
    } else if mat_kind == "galv_steel" {
        mat("M_Arm_Fast_Galv", [0.70, 0.72, 0.72], 1.0, 0.26, "galvanized")
    } else {
        mat("M_Arm_Fast_Steel", [0.64, 0.66, 0.68], 1.0, 0.26, "ground_steel")
    };

    let dl = detail_level();
    let m = model();

    // ---- 3. Build root attachment hardware (mating plane at Z = 0, or Y = 0 for slip_socket)
    let root_pos = [0.0, 0.0, 0.0];
    let root_dir = [0.0, 0.0, -1.0];
    let root_port_kind = "bracket_mount";
    let root_gender = "male";
    let root_footprint = ();
    let root_bolt_span = ();

    if root_kind == "bolted_flange" {
        let fl_t = n::hi(12.0, n::lo(20.0, root_size * 0.20));
        let fl_out = chamfer_rect_2d(root_flange_w * 0.5, root_flange_h * 0.5, n::lo(root_flange_w, root_flange_h) * 0.08);
        let fl_part = if dl >= 1 {
            extrude_beveled("root_flange", m_hw, fl_out, fl_t, n::lo(2.0, fl_t * 0.14))
        } else {
            extrude("root_flange", m_hw, fl_out, fl_t)
        };
        m.add(fl_part);

        let inset = n::hi(spec.min_edge + 4.0, 0.11 * n::lo(root_flange_w, root_flange_h));
        let bolt_pts = pattern_rect([0.0, 0.0, fl_t], [0.0, 0.0, 1.0], root_flange_w, root_flange_h, 2, 2, inset, "corners");
        validate_fastener_pattern_poly(bolt_pts, fastener_m, fl_out);
        root_footprint = [root_flange_w, root_flange_h];
        let bx_max = 0.0;
        let by_max = 0.0;
        for bp in bolt_pts {
            bx_max = n::hi(bx_max, bp[0].abs());
            by_max = n::hi(by_max, bp[1].abs());
        }
        root_bolt_span = [2.0 * bx_max + spec.washer_od, 2.0 * by_max + spec.washer_od];

        let arm_y0_chk = if brace_kind == "under_strut" { root_flange_h * 0.24 }
            else if brace_kind == "over_tie" { -root_flange_h * 0.22 }
            else { 0.0 };
        let arm_hx = root_size * 0.44;
        let arm_hy = root_size * 0.50;
        let root_obs = [[[-arm_hx, arm_y0_chk - arm_hy, fl_t], [arm_hx, arm_y0_chk + arm_hy, fl_t + 30.0]]];
        validate_fastener_clearance(bolt_pts, [0.0, 0.0, 1.0], fastener_m, "hex_bolt_washer", fl_t, false, root_obs);

        for bi in 0..bolt_pts.len() {
            m.add(hex_bolt_washer(`root_bolt_${bi}`, m_fast, bolt_pts[bi], [0.0, 0.0, 1.0], fastener_m, dl));
        }
        root_pos = [0.0, 0.0, 0.0];
        root_dir = [0.0, 0.0, -1.0];
        root_port_kind = "bracket_mount";
        root_gender = "male";
    } else if root_kind == "round_flange" {
        let fl_t = n::hi(12.0, n::lo(22.0, root_size * 0.22));
        let fl_r = root_flange_w * 0.5;
        let fl_sides = if dl >= 2 { 32 } else if dl == 1 { 20 } else { 12 };
        m.add(lathe("root_flange", m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, 0.0], [fl_r, 0.0], [fl_r, fl_t - 2.0], [fl_r - 2.0, fl_t], [0.0, fl_t]
        ], fl_sides));

        let b_cnt = if dl >= 1 && root_flange_w >= 140.0 { 6 } else { 4 };
        let b_r = fl_r - spec.min_edge - 4.0;
        root_footprint = [root_flange_w, root_flange_w];
        if b_r > root_size * 0.5 + spec.washer_od * 0.5 + 2.0 {
            let b_ring = pattern_circle([0.0, 0.0, fl_t], [0.0, 0.0, 1.0], b_r, b_cnt);
            let b_pts = b_ring.map(|it| it.pos);
            validate_fastener_pattern_poly(b_pts, fastener_m, circle_2d(fl_r, 24));
            let r_bx = 0.0;
            let r_by = 0.0;
            for bp in b_pts {
                r_bx = n::hi(r_bx, bp[0].abs());
                r_by = n::hi(r_by, bp[1].abs());
            }
            root_bolt_span = [2.0 * r_bx + spec.washer_od, 2.0 * r_by + spec.washer_od];
            let r_obs = [[[-root_size * 0.48, -root_size * 0.48, fl_t], [root_size * 0.48, root_size * 0.48, fl_t + 30.0]]];
            validate_fastener_clearance(b_pts, [0.0, 0.0, 1.0], fastener_m, "hex_bolt_washer", fl_t, false, r_obs);
            for bi in 0..b_pts.len() {
                m.add(hex_bolt_washer(`root_bolt_${bi}`, m_fast, b_pts[bi], [0.0, 0.0, 1.0], fastener_m, dl));
            }
        }
        root_pos = [0.0, 0.0, 0.0];
        root_dir = [0.0, 0.0, -1.0];
        root_port_kind = "flange";
        root_gender = "sym";
    } else if root_kind == "spigot" {
        // Stepped shoulder stop-collar flush at Z = 0..18 + narrower insertion spigot stub Z = -56..0
        let sp_r = n::lo(root_size * 0.46, root_port_size * 0.46);
        let col_r = n::hi(root_size * 0.56, sp_r + 10.0);
        let sp_sides = if dl >= 2 { 28 } else if dl == 1 { 18 } else { 12 };
        m.add(lathe("root_spigot_shoulder", m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, 0.0], [col_r, 0.0], [col_r, 14.0], [root_size * 0.52, 20.0], [0.0, 20.0]
        ], sp_sides));
        m.add(lathe("root_spigot_pin", m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, -56.0], [sp_r - 2.0, -56.0], [sp_r, -54.0], [sp_r, 2.0], [0.0, 2.0]
        ], sp_sides));
        root_pos = [0.0, 0.0, 0.0];
        root_dir = [0.0, 0.0, -1.0];
        root_port_kind = "pole_socket";
        root_gender = "male";
    } else {
        // slip_socket: upright vertical hollow sleeve centered at (0, 0, 0), bore opens at Y = 0 facing [0, -1, 0]
        let bore_r = root_port_size * 0.5;
        let outer_r = bore_r + n::hi(10.0, root_size * 0.12);
        let sock_h = if brace_kind == "under_strut" || brace_kind == "over_tie" { 340.0 } else { 165.0 };
        let sock_y0 = if brace_kind == "under_strut" { -160.0 } else { -12.0 };
        let sock_y1 = sock_y0 + sock_h;
        let s_sides = if dl >= 2 { 28 } else if dl == 1 { 18 } else { 12 };

        // Hollow sleeve opening downward along -Y
        let sleeve = extrude("slip_sleeve", m_hw, circle_2d(outer_r, s_sides), [circle_2d(bore_r, s_sides)], sock_h - 14.0)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
            .moved([0.0, sock_y0, 0.0]);
        m.add(sleeve);
        // Solid weather cap closing top of vertical slip-socket sleeve
        m.add(lathe("slip_cap", m_hw, [0.0, sock_y1 - 16.0, 0.0], [0.0, 1.0, 0.0], [
            [0.0, 0.0], [outer_r + 2.0, 0.0], [outer_r + 2.0, 16.0], [outer_r * 0.72, 24.0], [0.0, 24.0]
        ], s_sides));
        // Twin opposing set-screw bosses & hex bolts via mirror_pair
        let sb_y = sock_y0 + 48.0;
        let sboss = rod("slip_boss", m_hw, [outer_r - 3.0, sb_y, 0.0], [outer_r + 14.0, sb_y, 0.0], 12.0, 10);
        m.add(mirror_pair(sboss, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let sbolt = hex_bolt_washer("slip_set", m_fast, [outer_r + 14.0, sb_y, 0.0], [1.0, 0.0, 0.0], n::lo(10.0, fastener_m), dl);
        m.add(mirror_pair(sbolt, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

        root_pos = [0.0, 0.0, 0.0];
        root_dir = [0.0, -1.0, 0.0];
        root_port_kind = "pole_top";
        root_gender = "female";
    }

    // ---- 4. Build arm unit(s)
    let arm_res = build_arm_unit(
        "a0", m_primary, m_hw, m_fast,
        profile_kind, section, reach, rise, bend_r_opt,
        root_size, tip_size, root_kind, root_flange_w, root_flange_h, root_port_size,
        brace_kind, tip_kind, tip_d, fastener_m, dl
    );

    if arms == 1.0 {
        m.add(arm_res.parts);
        m.port("tip", arm_res.tip_pos, arm_res.tip_dir, #{ kind: arm_res.tip_port_kind, size: arm_res.tip_size, gender: arm_res.tip_gender, radius: arm_res.tip_size * 0.5 });
        if arm_res.arm_top_site != () {
            let st = arm_res.arm_top_site;
            m.site("arm_top", st.dir, st.pos, st.size);
        }
    } else if root_kind == "slip_socket" {
        // 180 deg opposing twin arms around vertical Y axis
        let arms_ref = arm_res.parts;
        // Pass through explicit port coords and keep root_lug solidly attached inside sleeve
        m.add(array_radial(arms_ref, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 2, 0.0));
        m.port("tip", arm_res.tip_pos, arm_res.tip_dir, #{ kind: arm_res.tip_port_kind, size: arm_res.tip_size, gender: arm_res.tip_gender, radius: arm_res.tip_size * 0.5 });
        m.port("tip_1", [-arm_res.tip_pos[0], arm_res.tip_pos[1], -arm_res.tip_pos[2]], [-arm_res.tip_dir[0], arm_res.tip_dir[1], -arm_res.tip_dir[2]], #{ kind: arm_res.tip_port_kind, size: arm_res.tip_size, gender: arm_res.tip_gender, radius: arm_res.tip_size * 0.5 });
    } else {
        // Twin laterally offset arms on flange mounts via mirror_pair across X = 0
        let x_off = n::hi(root_size * 0.62, root_flange_w * 0.24);
        let shifted = [];
        for p in arm_res.parts {
            shifted.push(p.moved([x_off, 0.0, 0.0]));
        }
        m.add(mirror_pair(shifted, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        m.port("tip", [arm_res.tip_pos[0] + x_off, arm_res.tip_pos[1], arm_res.tip_pos[2]], arm_res.tip_dir, #{ kind: arm_res.tip_port_kind, size: arm_res.tip_size, gender: arm_res.tip_gender, radius: arm_res.tip_size * 0.5 });
        m.port("tip_1", [-(arm_res.tip_pos[0] + x_off), arm_res.tip_pos[1], arm_res.tip_pos[2]], arm_res.tip_dir, #{ kind: arm_res.tip_port_kind, size: arm_res.tip_size, gender: arm_res.tip_gender, radius: arm_res.tip_size * 0.5 });
    }

    let root_meta = #{ kind: root_port_kind, size: root_port_size, gender: root_gender, radius: root_port_size * 0.5 };
    if root_footprint != () { root_meta.footprint = root_footprint; }
    if root_bolt_span != () { root_meta.bolt_span = root_bolt_span; }
    m.port("root", root_pos, root_dir, root_meta);

    m.report("bracket_arm", #{
        profile_kind: profile_kind,
        section: section,
        reach: reach,
        rise: rise,
        root_size: root_size,
        tip_size: tip_size,
        arms: arms,
        root_kind: root_kind,
        root_flange_w: root_flange_w,
        root_flange_h: root_flange_h,
        root_port_size: root_port_size,
        brace_kind: brace_kind,
        tip_kind: tip_kind,
        tip_d: tip_d,
        material_kind: mat_kind,
        detail: dl
    });
    m
}
