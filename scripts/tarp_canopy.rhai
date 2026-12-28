// Canvas field A-frame survival tent, 4-pole camp awning canopy, or lean-to tarp simulated with
// pure-Rust XPBD cloth (`sim_cloth_canopy_ex` / `sim_cloth_panels_coupled`) for seated ridgepoles,
// bounded awning sag, coupled seams, cut brass grommet eyelets, multi-panel texel density, and
// shared `_rigging.rhai` anchors.
import "_works" as n;
import "_standards" as std;
import "_rigging" as rig;

fn help() {
    #{ role: "sub_assembly",
       makes: "a canvas A-frame survival tent, 4-pole camp awning canopy, or lean-to tarp with catenary sag, grommets, guy ropes, and stakes",
       fits: #{ kind: "canopy", min: [1200, 1200, 900], max: [6600, 6600, 3500], styles: ["industrial", "old works"], ports: ["pole_fl", "pole_fr", "pole_bl", "pole_br", "pole_f", "pole_b"] },
       units: "mm",
       fields: #{
           style: "a_frame_tent, pole_awning, or lean_to (a_frame_tent)",
           size: "[width, depth, height] in mm, 1200..6000 x 1200..6000 x 900..3400 ([2200, 2400, 1450])",
           sag: "catenary canvas sag in mm, 15 to 200 (95 for tent/lean_to, 110 for awning)",
           guys: "true to add angled guy ropes and ground stakes (true)",
           paint: "optional canvas cloth paint override",
           trim: "optional pole wood/metal paint override"
       },
       places: #{ floor: "interior sheltered ground site at Z = 0", ridge_top: "top ridge line site (a_frame_tent)", rear_anchor: "rear eave anchor site (lean_to)" },
       example: #{ style: "a_frame_tent", size: [2200, 2400, 1450], sag: 95, guys: true } }
}

fn lerp3(a, b, t) {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn slice_grid(grid, u0, u1, v0, v1) {
    let sub_g = [];
    for u in u0..=u1 {
        let row = [];
        for v in v0..=v1 {
            row.push(grid[u][v]);
        }
        sub_g.push(row);
    }
    sub_g
}

// Thin canvas corner reinforcement patch flush on the solved cloth surface frame `sf` (`t_cloth` thick).
fn corner_patch(nm, mat_p, sf, t_cloth, patch_r) {
    let az = sf.z;
    let r = patch_r;
    let sec = [[-r, -r], [r, -r], [r, r], [-r, r]];
    let p0 = n::at(sf.o, az, -t_cloth - 0.6);
    let p1 = n::at(sf.o, az, 0.9);
    loft_frames_ex(nm, mat_p, [[p0, az, sec], [p1, az, sec]], true, 0.6)
}

// Folded canvas hem strip swept along an edge curve `pts`.
fn hem_strip(nm, mat_h, pts, t_cloth) {
    if pts.len() < 2 { return []; }
    let hw = 7.0;
    let ht = t_cloth * 0.85;
    let sec = [[-hw, -ht], [hw, -ht], [hw, ht], [-hw, ht]];
    [profile_sweep(nm, mat_h, sec, pts, false)]
}

// Slice a curve point array for multi-panel hem density.
fn slice_pts(pts, i0, i1) {
    let out = [];
    for i in i0..=i1 { out.push(pts[i]); }
    out
}

// Anchored guy rope split cleanly at brass tensioner sleeves when > 900 mm so rope UV density stays >= 2.0 texels/mm.
fn rigged_guy(nm, rope_base_nm, stake_m, splice_m, attach_p, stake_p, rope_r, sag_mm, p_sides, dl) {
    let out = [];
    let d_ax = [attach_p[0] - stake_p[0], attach_p[1] - stake_p[1], attach_p[2] - stake_p[2]];
    let stk = rig::ground_stake(`${nm}_stake`, stake_m, stake_p, d_ax, 220.0, 7.0);
    for p in stk.parts { out.push(p); }
    let end_p = stk.eye_pos;
    let span_v = vsub(end_p, attach_p);
    let span_len = vlen(span_v);
    let n_segs = if dl >= 2 && span_len > 900.0 {
        let ns = (span_len / 850.0 + 0.999).to_int();
        if ns < 2 { 2 } else { ns }
    } else {
        1
    };
    if n_segs == 1 {
        let rm = mat(rope_base_nm, [0.56, 0.48, 0.34], 0.0, 0.92, "cord_hemp");
        for p in rig::rope_span(`${nm}_rope`, rm, attach_p, end_p, sag_mm, rope_r, dl >= 1) { out.push(p); }
    } else {
        let u_dir = n::unit(span_v);
        let pts = [];
        for k in 0..=n_segs {
            let t = k.to_float() / n_segs.to_float();
            let p = lerp3(attach_p, end_p, t);
            p[2] -= 4.0 * sag_mm * t * (1.0 - t);
            pts.push(p);
        }
        for k in 0..n_segs {
            let p0 = if k == 0 { pts[k] } else { vadd(pts[k], vmul(u_dir, 12.0)) };
            let p1 = if k == n_segs - 1 { pts[k + 1] } else { vsub(pts[k + 1], vmul(u_dir, 12.0)) };
            let rm = mat(`${rope_base_nm}_S${k}`, [0.56, 0.48, 0.34], 0.0, 0.92, "cord_hemp");
            let seg_sag = sag_mm / (n_segs.to_float() * n_segs.to_float());
            for p in rig::rope_span(`${nm}_rope_s${k}`, rm, p0, p1, seg_sag, rope_r, false) { out.push(p); }
            if k < n_segs - 1 {
                let jp = pts[k + 1];
                out.push(rod(`${nm}_runner_${k}`, splice_m, vsub(jp, vmul(u_dir, 18.0)), vadd(jp, vmul(u_dir, 18.0)), rope_r * 1.6, p_sides));
            }
        }
    }
    out
}

// Distance from 2D point `(cx, cz)` to segment `(p0x, p0z)-(p1x, p1z)`.
fn pt_seg_dist2(cx, cz, p0x, p0z, p1x, p1z) {
    let dx = p1x - p0x;
    let dz = p1z - p0z;
    let l2 = dx * dx + dz * dz;
    let t = if l2 > 1e-9 { (((cx - p0x) * dx + (cz - p0z) * dz) / l2) } else { 0.0 };
    let tc = if t < 0.0 { 0.0 } else if t > 1.0 { 1.0 } else { t };
    let qx = p0x + tc * dx;
    let qz = p0z + tc * dz;
    [(((qx - cx) * (qx - cx) + (qz - cz) * (qz - cz))).sqrt(), tc]
}

fn make(s) {
    n::fields(s, ["style", "size", "sag", "guys", "paint", "trim"]);
    let st = n::opt(s, "style", "a_frame_tent");
    let sz = n::opt(s, "size", if st == "pole_awning" { [2800.0, 2400.0, 2100.0] } else { [2200.0, 2400.0, 1450.0] });
    let sag = n::opt(s, "sag", if st == "pole_awning" { 110.0 } else { 95.0 });
    let with_guys = if s.contains("guys") && s.guys != () { s.guys } else { true };
    if st != "a_frame_tent" && st != "pole_awning" && st != "lean_to" {
        throw `style must be a_frame_tent, pole_awning, or lean_to; not ${st}`;
    }
    let w = sz[0]; let d = sz[1]; let h = sz[2];
    if w < 1200.0 || w > 6000.0 || d < 1200.0 || d > 6000.0 || h < 900.0 || h > 3400.0 {
        throw `size must be 1200..6000 x 1200..6000 x 900..3400 mm, not ${w} x ${d} x ${h}`;
    }
    if sag < 15.0 || sag > 200.0 { throw `sag must be 15..200 mm, not ${sag}`; }

    let dl = detail_level();
    let nu = if dl >= 2 { 21 } else if dl == 1 { 15 } else { 11 };
    let nv = if dl >= 2 { 21 } else if dl == 1 { 15 } else { 11 };
    let iters = if dl >= 2 { 90 } else if dl == 1 { 68 } else { 44 };
    let t_cloth = 3.2;

    let has_paint = s.contains("paint") && s.paint != ();
    let m_canvas = |nm, col| {
        if has_paint { n::paint(s.paint) } else { mat(nm, col, 0.0, 0.94, "canvas_heavy") }
    };
    let m_roof = m_canvas.call("M_Tent_Roof", [0.48, 0.44, 0.30]);
    let m_flap = m_canvas.call("M_Tent_Flaps", [0.46, 0.42, 0.28]);
    let m_pole = if s.contains("trim") && s.trim != () { n::paint(s.trim) } else { n::wood() };
    let m_rope_fl = mat("M_Tent_Rope_FL", [0.56, 0.48, 0.34], 0.0, 0.92, "cord_hemp");
    let m_rope_fr = mat("M_Tent_Rope_FR", [0.56, 0.48, 0.34], 0.0, 0.92, "cord_hemp");
    let m_rope_bl = mat("M_Tent_Rope_BL", [0.56, 0.48, 0.34], 0.0, 0.92, "cord_hemp");
    let m_rope_br = mat("M_Tent_Rope_BR", [0.56, 0.48, 0.34], 0.0, 0.92, "cord_hemp");
    let m_stake = n::steel();
    let m_brass = n::brass();
    let p_sides = if dl >= 2 { 16 } else if dl == 1 { 12 } else { 8 };
    let m = model();

    let hw = w * 0.5;
    let hd = d * 0.5;

    if st == "a_frame_tent" {
        let pole_r = std::style_scale(31.0, 1.05, 1.15);
        // Dense grid along ridge and length so sloped canvas chord clears circular ridgepole cleanly
        let t_nu = if dl >= 2 { 29 } else if dl == 1 { 21 } else { 15 };
        let t_nv = if dl >= 2 { 25 } else if dl == 1 { 19 } else { 13 };
        let hem_z = 54.0;
        let skirt_z = 16.0;
        let ridge_r = pole_r * 0.88;
        let ridge_cz = h - ridge_r - t_cloth * 1.06 - 2.0;
        let pole_y_off = hd - pole_r - 16.0;
        let ridge_y_ext = hd - 28.0;

        for py in [-pole_y_off, pole_y_off] {
            let pnm = if py < 0.0 { "pole_f" } else { "pole_b" };
            m.add(rod(pnm, m_pole, [0.0, py, 0.0], [0.0, py, ridge_cz], pole_r, p_sides));
            if dl >= 1 {
                m.add(lathe(`${pnm}_socket`, m_stake, [0.0, py, ridge_cz - ridge_r * 1.6], [0.0, 0.0, 1.0], [
                    [pole_r - 1.0, 0.0], [pole_r + 5.0, 0.0], [pole_r + 5.0, ridge_r * 1.9], [pole_r - 1.0, ridge_r * 1.9]
                ], p_sides));
            }
        }
        m.add(rod("ridge_pole", m_pole, [0.0, -ridge_y_ext, ridge_cz], [0.0, ridge_y_ext, ridge_cz], ridge_r, p_sides));

        // Collider 0 MUST be ridge_pole (passed explicitly via `ridge_collider_idx: 0`)
        let caps = [
            [[0.0, -ridge_y_ext, ridge_cz], [0.0, ridge_y_ext, ridge_cz], ridge_r],
            [[0.0, -pole_y_off, 0.0], [0.0, -pole_y_off, ridge_cz], pole_r],
            [[0.0, pole_y_off, 0.0], [0.0, pole_y_off, ridge_cz], pole_r]
        ];

        let slope_slack = 1.003 + (sag / 200.0) * 0.014;
        let roof_res = sim_cloth_canopy_ex(
            "tent_roof",
            m_roof,
            [[-hw, -hd, hem_z], [hw, -hd, hem_z], [hw, hd, hem_z], [-hw, hd, hem_z]],
            t_nu, t_nv,
            "ridge_drape",
            caps, [], 0.0,
            #{
                ridge_collider_idx: 0,
                slack: slope_slack,
                wind: [180.0, 45.0, 0.0],
                iters: iters,
                thickness: t_cloth,
                seed: 11,
                adaptive_subdivide: false
            }
        );

        let r_grid = roof_res.grid;
        let r_nu = r_grid.len();
        let r_nv = r_grid[0].len();

        // Locate exact ridge crest index, center `mid_u` on ridgepole, and iterate `pt_seg_dist2` clearance on `mid_u ± 1` shoulders
        let mid_u = (r_nu - 1) / 2;
        let best_rz = -1.0e9;
        for u in 0..r_nu {
            if r_grid[u][0][2] > best_rz {
                best_rz = r_grid[u][0][2];
                mid_u = u;
            }
        }
        let z_crest = ridge_cz + ridge_r + t_cloth * 0.5 + 1.8;
        let min_clear_r = ridge_r + t_cloth * 0.5 + 1.2;
        for j in 0..r_nv {
            r_grid[mid_u][j][0] = 0.0;
            r_grid[mid_u][j][2] = z_crest;
            r_grid[mid_u - 1][j][0] = n::lo(r_grid[mid_u - 1][j][0], -62.0);
            r_grid[mid_u + 1][j][0] = n::hi(r_grid[mid_u + 1][j][0], 62.0);
            for u_adj in [mid_u - 1, mid_u + 1] {
                for _it in 0..10 {
                    let res_d = pt_seg_dist2(0.0, ridge_cz, 0.0, z_crest, r_grid[u_adj][j][0], r_grid[u_adj][j][2]);
                    let d_cur = res_d[0];
                    let tc = res_d[1];
                    if d_cur < min_clear_r {
                        let lift = (min_clear_r - d_cur) / n::hi(0.10, tc);
                        r_grid[u_adj][j][2] += lift + 0.25;
                    }
                }
            }
        }
        let v_lo = [];
        let v_hi = [];
        for u in 0..r_nu {
            v_lo.push(r_grid[u][0]);
            v_hi.push(r_grid[u][r_nv - 1]);
        }

        // Build rear_gable grid anchored directly to solved roof rear edge `v_hi`
        let g_nu = if dl >= 2 { 7 } else if dl == 1 { 6 } else { 5 };
        let g_nv = r_nu;
        let g_grid = [];
        for i in 0..g_nu {
            let u = i.to_float() / (g_nu - 1).to_float();
            let row = [];
            for j in 0..g_nv {
                let top = v_hi[j];
                let bot = [top[0], top[1], skirt_z];
                row.push(lerp3(bot, top, u));
            }
            g_grid.push(row);
        }
        let g_pins = [];
        for j in 0..g_nv {
            g_pins.push([0, j]);
        }

        // Build parted front door flaps (flap_l, flap_r) anchored directly to solved front roof edge `v_lo`
        let f_nu = if dl >= 2 { 5 } else if dl == 1 { 5 } else { 4 };
        let fl_nv = mid_u + 1;
        let fr_nv = r_nu - mid_u;

        let fl_grid = [];
        for i in 0..f_nu {
            let u = i.to_float() / (f_nu - 1).to_float();
            let row = [];
            for j in 0..fl_nv {
                let t_j = if fl_nv > 1 { j.to_float() / (fl_nv - 1).to_float() } else { 0.0 };
                let top = v_lo[j];
                let bot = lerp3([-hw, -hd, skirt_z], [-hw * 0.28, -hd - 34.0, skirt_z + 6.0], t_j);
                row.push(lerp3(bot, top, u));
            }
            fl_grid.push(row);
        }
        let fl_pins = [[0, 0], [0, fl_nv - 1]];

        let fr_grid = [];
        for i in 0..f_nu {
            let u = i.to_float() / (f_nu - 1).to_float();
            let row = [];
            for j in 0..fr_nv {
                let t_j = if fr_nv > 1 { j.to_float() / (fr_nv - 1).to_float() } else { 0.0 };
                let top = v_lo[mid_u + j];
                let bot = lerp3([hw * 0.28, -hd - 34.0, skirt_z + 6.0], [hw, -hd, skirt_z], t_j);
                row.push(lerp3(bot, top, u));
            }
            fr_grid.push(row);
        }
        let fr_pins = [[0, 0], [0, fr_nv - 1]];

        // Pin ALL j along `mid_u` and `mid_u ± 1` saddle plus eave corners/mids so coupled panels never pull crest into ridgepole
        let roof_pins = [
            [0, 0], [0, r_nv / 2], [0, r_nv - 1],
            [r_nu - 1, 0], [r_nu - 1, r_nv / 2], [r_nu - 1, r_nv - 1]
        ];
        for j in 0..r_nv {
            roof_pins.push([mid_u, j]);
            roof_pins.push([mid_u - 1, j]);
            roof_pins.push([mid_u + 1, j]);
        }
        let seams = [];
        for ui in 0..r_nu {
            seams.push(#{ panel_a: 0, uv_a: [ui, r_nv - 1], panel_b: 1, uv_b: [g_nu - 1, ui], rest_offset_mm: 0.0, stiffness: 0.995 });
        }
        for j in 0..fl_nv {
            seams.push(#{ panel_a: 0, uv_a: [j, 0], panel_b: 2, uv_b: [f_nu - 1, j], rest_offset_mm: 0.0, stiffness: 0.995 });
        }
        for j in 0..fr_nv {
            seams.push(#{ panel_a: 0, uv_a: [mid_u + j, 0], panel_b: 3, uv_b: [f_nu - 1, j], rest_offset_mm: 0.0, stiffness: 0.995 });
        }

        let flap_slack = 1.001 + (sag / 200.0) * 0.004;
        let coupled = sim_cloth_panels_coupled([
            #{ name: "tent_roof", mat: m_roof, grid: r_grid, pins: roof_pins, slack: 1.0, bend_stiff: 0.22, wind: [110.0, 35.0, 0.0], thickness: t_cloth, seed: 11 },
            #{ name: "rear_gable", mat: m_flap, grid: g_grid, pins: g_pins, slack: flap_slack, bend_stiff: 0.42, wind: [0.0, 35.0, 0.0], thickness: t_cloth, seed: 19 },
            #{ name: "flap_l", mat: m_flap, grid: fl_grid, pins: fl_pins, slack: flap_slack, bend_stiff: 0.60, wind: [-45.0, -75.0, 0.0], thickness: t_cloth, seed: 31 },
            #{ name: "flap_r", mat: m_flap, grid: fr_grid, pins: fr_pins, slack: flap_slack, bend_stiff: 0.60, wind: [45.0, -75.0, 0.0], thickness: t_cloth, seed: 37 }
        ], seams, caps, [], 0.0, 9810.0, if dl >= 1 { 42 } else { 26 });

        let s_roof = coupled[0];
        let s_gable = coupled[1];
        let s_fl = coupled[2];
        let s_fr = coupled[3];
        let roof_part = s_roof.part;
        let sg = s_roof.grid;

        // Split rear_gable, flap_l, flap_r into stitched panel materials for >= 1.333 texels/mm canvas density
        if dl >= 2 {
            let g_ib = [[0, 3, "0"], [3, g_nu - 1, "1"]];
            let g_jb = [[0, 7, "L0"], [7, mid_u, "L1"], [mid_u, 21, "R1"], [21, g_nv - 1, "R0"]];
            for gi in g_ib {
                for gj in g_jb {
                    let m_g = m_canvas.call(`M_Tent_Gable_${gj[2]}_${gi[2]}`, [0.46, 0.42, 0.28]);
                    m.add(drape_sheet(`rear_gable_${gj[2]}_${gi[2]}`, m_g, slice_grid(s_gable.grid, gi[0], gi[1], gj[0], gj[1]), t_cloth));
                }
            }
            let f_ib = [[0, 2, "0"], [2, f_nu - 1, "1"]];
            let fl_jb = [[0, 7, "0"], [7, fl_nv - 1, "1"]];
            let fr_jb = [[0, 7, "0"], [7, fr_nv - 1, "1"]];
            for fi in f_ib {
                for fj in fl_jb {
                    let m_fl_mat = m_canvas.call(`M_Tent_Flap_L_${fj[2]}_${fi[2]}`, [0.46, 0.42, 0.28]);
                    m.add(drape_sheet(`flap_l_${fj[2]}_${fi[2]}`, m_fl_mat, slice_grid(s_fl.grid, fi[0], fi[1], fj[0], fj[1]), t_cloth));
                }
                for fj in fr_jb {
                    let m_fr_mat = m_canvas.call(`M_Tent_Flap_R_${fj[2]}_${fi[2]}`, [0.46, 0.42, 0.28]);
                    m.add(drape_sheet(`flap_r_${fj[2]}_${fi[2]}`, m_fr_mat, slice_grid(s_fr.grid, fi[0], fi[1], fj[0], fj[1]), t_cloth));
                }
            }
        } else {
            m.add(s_gable.part);
            m.add(s_fl.part);
            m.add(s_fr.part);
        }

        // Actual solved attachment anchor points on the cloth (inset 24 mm inside panel edges for clean cut grommets)
        let inset_pt = |u_i, v_j, du_in, dv_in| {
            let p0 = sg[u_i][v_j];
            let res = p0;
            if du_in != 0 {
                let pu = sg[u_i + du_in][v_j];
                res = vadd(res, vmul(n::unit(vsub(pu, p0)), 24.0));
            }
            if dv_in != 0 {
                let pv = sg[u_i][v_j + dv_in];
                res = vadd(res, vmul(n::unit(vsub(pv, p0)), 24.0));
            }
            res
        };

        let anchor_specs = [
            ["fl", inset_pt.call(0, 0, 1, 1)],
            ["fr", inset_pt.call(r_nu - 1, 0, -1, 1)],
            ["bl", inset_pt.call(0, r_nv - 1, 1, -1)],
            ["br", inset_pt.call(r_nu - 1, r_nv - 1, -1, -1)],
            ["ml", inset_pt.call(0, r_nv / 2, 1, 0)],
            ["mr", inset_pt.call(r_nu - 1, r_nv / 2, -1, 0)],
            ["slope_l", sg[5][r_nv / 2]],
            ["slope_r", sg[r_nu - 6][r_nv / 2]],
            ["ridge_fl", inset_pt.call(mid_u, 0, -1, 1)],
            ["ridge_fr", inset_pt.call(mid_u, 0, 1, 1)],
            ["ridge_bl", inset_pt.call(mid_u, r_nv - 1, -1, -1)],
            ["ridge_br", inset_pt.call(mid_u, r_nv - 1, 1, -1)]
        ];

        let panel_cutters = [];
        let grom_positions = #{};
        for spec in anchor_specs {
            let tag = spec[0];
            let near_p = spec[1];
            let sf = surface_frame(roof_part, near_p, [0.0, 0.0, 1.0]);
            let g_mid = if sf != () { vadd(sf.o, vmul(sf.z, -t_cloth * 0.5)) } else { near_p };
            let g_nrm = if sf != () { sf.z } else { [0.0, 0.0, 1.0] };
            grom_positions[tag] = g_mid;
            if dl >= 1 {
                let grom = rig::grommet_eyelet(`grom_${tag}`, m_brass, g_mid, g_nrm, 6.0, 14.5, t_cloth);
                panel_cutters.push([tag, grom.cutter]);
                m.add(grom.eyelet);
                if dl >= 2 && sf != () && (tag == "fl" || tag == "fr" || tag == "bl" || tag == "br") {
                    m.add(corner_patch(`patch_${tag}`, m_flap, sf, t_cloth, 22.0));
                }
            }
        }

        // Split tent_roof into stitched multi-panel materials at hero (4 u-bands x 5 v-strips = 20 panels) so canvas hits >= 1.333 texels/mm
        if dl >= 2 {
            let u_bounds = [[0, 7, "L0"], [7, mid_u, "L1"], [mid_u, r_nu - 8, "R1"], [r_nu - 8, r_nu - 1, "R0"]];
            let v_bounds = [[0, 5, "F0"], [5, 10, "F1"], [10, 15, "M"], [15, 20, "B1"], [20, r_nv - 1, "B0"]];
            for ub in u_bounds {
                for vb in v_bounds {
                    let pname = `tent_roof_${ub[2]}_${vb[2]}`;
                    let pmat = m_canvas.call(`M_Tent_Roof_${ub[2]}_${vb[2]}`, [0.48, 0.44, 0.30]);
                    let p_sub = drape_sheet(pname, pmat, slice_grid(sg, ub[0], ub[1], vb[0], vb[1]), t_cloth);
                    let cuts_here = [];
                    for pc in panel_cutters {
                        let gp = grom_positions[pc[0]];
                        let bnd = bounds_of(p_sub);
                        if gp[0] >= bnd[0][0] - 20.0 && gp[0] <= bnd[1][0] + 20.0 && gp[1] >= bnd[0][1] - 20.0 && gp[1] <= bnd[1][1] + 20.0 {
                            cuts_here.push(pc[1]);
                        }
                    }
                    if cuts_here.len() > 0 {
                        m.add(cut(p_sub, cuts_here));
                    } else {
                        m.add(p_sub);
                    }
                }
            }
        } else {
            if dl >= 1 && panel_cutters.len() > 0 {
                let cs = [];
                for pc in panel_cutters { cs.push(pc[1]); }
                m.add(cut(roof_part, cs));
            } else {
                m.add(roof_part);
            }
        }

        if dl >= 2 {
            let h_mid = r_nv / 2;
            m.add(hem_strip("hem_lf", m_canvas.call("M_Tent_Hem_LF", [0.46, 0.42, 0.28]), slice_pts(s_roof.edge_frames.u_lo, 0, h_mid), t_cloth));
            m.add(hem_strip("hem_lb", m_canvas.call("M_Tent_Hem_LB", [0.46, 0.42, 0.28]), slice_pts(s_roof.edge_frames.u_lo, h_mid, r_nv - 1), t_cloth));
            m.add(hem_strip("hem_rf", m_canvas.call("M_Tent_Hem_RF", [0.46, 0.42, 0.28]), slice_pts(s_roof.edge_frames.u_hi, 0, h_mid), t_cloth));
            m.add(hem_strip("hem_rb", m_canvas.call("M_Tent_Hem_RB", [0.46, 0.42, 0.28]), slice_pts(s_roof.edge_frames.u_hi, h_mid, r_nv - 1), t_cloth));
        }

        if with_guys {
            m.add(rigged_guy("guy_rf_-1", "M_Tent_Rope_RF_L", m_stake, m_brass, grom_positions["ridge_fl"], [-(hw + 260.0), -(hd + 520.0), 0.0], 4.4, 12.0, p_sides, dl));
            m.add(rigged_guy("guy_rf_1", "M_Tent_Rope_RF_R", m_stake, m_brass, grom_positions["ridge_fr"], [hw + 260.0, -(hd + 520.0), 0.0], 4.4, 12.0, p_sides, dl));
            m.add(rigged_guy("guy_rb_-1", "M_Tent_Rope_RB_L", m_stake, m_brass, grom_positions["ridge_bl"], [-(hw + 260.0), hd + 520.0, 0.0], 4.4, 12.0, p_sides, dl));
            m.add(rigged_guy("guy_rb_1", "M_Tent_Rope_RB_R", m_stake, m_brass, grom_positions["ridge_br"], [hw + 260.0, hd + 520.0, 0.0], 4.4, 12.0, p_sides, dl));

            for pair in [
                ["fl", -1.0, -hd], ["fr", 1.0, -hd],
                ["ml", -1.0, 0.0], ["mr", 1.0, 0.0],
                ["bl", -1.0, hd], ["br", 1.0, hd]
            ] {
                let tag = pair[0];
                let sx = pair[1] * (hw + 95.0);
                let sy = pair[2];
                m.add(rigged_guy(`peg_${tag}`, `M_Tent_Peg_${tag}`, m_stake, m_brass, grom_positions[tag], [sx, sy, 0.0], 4.0, 3.0, p_sides, dl));
            }
            m.add(rigged_guy("guy_mid_l", "M_Tent_Rope_MidL", m_stake, m_brass, grom_positions["slope_l"], [-(hw + 460.0), 0.0, 0.0], 4.4, 12.0, p_sides, dl));
            m.add(rigged_guy("guy_mid_r", "M_Tent_Rope_MidR", m_stake, m_brass, grom_positions["slope_r"], [hw + 460.0, 0.0, 0.0], 4.4, 12.0, p_sides, dl));
        }

        let ridge_crest_pt = sg[mid_u][r_nv / 2];
        m.port("pole_f", [0.0, -pole_y_off, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: pole_r * 2.0, gender: "male", radius: pole_r });
        m.port("pole_b", [0.0, pole_y_off, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: pole_r * 2.0, gender: "male", radius: pole_r });
        m.site("floor", [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [w * 0.84, d * 0.84]);
        m.site("ridge_top", [0.0, 0.0, 1.0], [ridge_crest_pt[0], ridge_crest_pt[1], ridge_crest_pt[2] + t_cloth * 0.5], [pole_r * 2.0, d * 0.90]);
        m.report("tarp_canopy", #{ style: st, size: sz, sag: sag, guys: with_guys, ridge_z: ridge_crest_pt[2] });
    } else if st == "pole_awning" {
        let awning_pole_r = std::style_scale(34.0, 1.05, 1.12);
        let px_abs = hw * 0.96;
        let py_abs = hd * 0.96;

        // Solve bounded canopy sag first so corner poles, finial caps, and ports align concentrically under solved grommet holes
        let aw_nu = if dl >= 2 { 17 } else if dl == 1 { 13 } else { 9 };
        let aw_nv = if dl >= 2 { 17 } else if dl == 1 { 13 } else { 9 };
        let aw_iters = if dl >= 2 { 65 } else if dl == 1 { 55 } else { 42 };
        let awning_res = sim_cloth_canopy_ex(
            "awning_tarp",
            m_roof,
            [[-px_abs, -py_abs, h], [px_abs, -py_abs, h], [px_abs, py_abs, h], [-px_abs, py_abs, h]],
            aw_nu, aw_nv,
            "corners",
            [], [], 0.0,
            #{
                target_sag_mm: sag,
                wind: [140.0, 70.0, 0.0],
                iters: aw_iters,
                thickness: t_cloth,
                seed: 23,
                adaptive_subdivide: false
            }
        );

        let ap = awning_res.part;
        let ag = awning_res.grid;
        let a_nu = ag.len();
        let a_nv = ag[0].len();
        let corner_specs = [
            ["fl", -1.0, -1.0, 0, 0, 1, 1, m_rope_fl],
            ["fr", 1.0, -1.0, a_nu - 1, 0, -1, 1, m_rope_fr],
            ["br", 1.0, 1.0, a_nu - 1, a_nv - 1, -1, -1, m_rope_br],
            ["bl", -1.0, 1.0, 0, a_nv - 1, 1, -1, m_rope_bl]
        ];

        let grom_cutters = [];
        let grom_pos_map = #{};
        let off = n::hi(480.0, n::lo(780.0, h * 0.36));

        for ci in corner_specs {
            let tag = ci[0];
            let gx = ci[1]; let gy = ci[2];
            let ui = ci[3]; let vj = ci[4];
            let du = ci[5]; let dv = ci[6];
            let rope_m = ci[7];

            let p0 = ag[ui][vj];
            let pu = n::unit(vsub(ag[ui + du][vj], p0));
            let pv = n::unit(vsub(ag[ui][vj + dv], p0));
            let near_p = vadd(p0, vadd(vmul(pu, 22.0), vmul(pv, 22.0)));
            let sf = surface_frame(ap, near_p, [0.0, 0.0, 1.0]);
            let g_mid = if sf != () { vadd(sf.o, vmul(sf.z, -t_cloth * 0.5)) } else { near_p };
            let g_nrm = if sf != () { sf.z } else { [0.0, 0.0, 1.0] };
            grom_pos_map[tag] = g_mid;

            // Concentric pole, cap finial pin (r=7.2 inside hole_r=9.0), collar, guy rope, and Port aligned directly at grommet axis
            let px = g_mid[0];
            let py = g_mid[1];
            let pole_top_z = g_mid[2] - t_cloth * 0.5 - 2.0;
            m.add(rod(`corner_pole_${tag}`, m_pole, [px, py, 0.0], [px, py, pole_top_z], awning_pole_r, p_sides));
            if dl >= 1 {
                m.add(lathe(`pole_cap_${tag}`, m_stake, [px, py, pole_top_z - 16.0], [0.0, 0.0, 1.0], [
                    [0.0, 0.0], [awning_pole_r + 3.0, 0.0], [awning_pole_r + 3.0, 15.5], [7.2, 17.5], [7.2, 34.0], [0.0, 36.0]
                ], p_sides));
                let grom = rig::grommet_eyelet(`grom_${tag}`, m_brass, g_mid, g_nrm, 9.0, 17.5, t_cloth);
                grom_cutters.push([tag, grom.cutter]);
                m.add(grom.eyelet);
                if dl >= 2 && sf != () {
                    m.add(corner_patch(`patch_${tag}`, m_flap, sf, t_cloth, 24.0));
                }
            }
            let col = rig::pole_collar(`collar_${tag}`, m_stake, [px, py, pole_top_z - 28.0], [0.0, 0.0, 1.0], awning_pole_r, 4.5, [gx, gy, 0.0]);
            m.add(col.parts);
            if with_guys {
                let sx = gx * (px_abs + off);
                let sy = gy * (py_abs + off);
                m.add(rigged_guy(`guy_${tag}`, `M_Awning_Rope_${tag}`, m_stake, m_brass, col.eye_pos, [sx, sy, 0.0], 4.8, 14.0, p_sides, dl));
            }
            m.port(`pole_${tag}`, [px, py, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: awning_pole_r * 2.0, gender: "male", radius: awning_pole_r });
        }

        // Split awning into 4x4 stitched canvas panel materials at hero so every canvas panel achieves >= 1.333 texels/mm
        if dl >= 2 {
            let u_b = [[0, 4, "0"], [4, 8, "1"], [8, 12, "2"], [12, a_nu - 1, "3"]];
            let v_b = [[0, 4, "0"], [4, 8, "1"], [8, 12, "2"], [12, a_nv - 1, "3"]];
            for ub in u_b {
                for vb in v_b {
                    let pname = `awning_${ub[2]}_${vb[2]}`;
                    let pmat = m_canvas.call(`M_Awning_${ub[2]}_${vb[2]}`, [0.48, 0.44, 0.30]);
                    let p_sub = drape_sheet(pname, pmat, slice_grid(ag, ub[0], ub[1], vb[0], vb[1]), t_cloth);
                    let cuts_here = [];
                    for gc in grom_cutters {
                        let gp = grom_pos_map[gc[0]];
                        let bnd = bounds_of(p_sub);
                        if gp[0] >= bnd[0][0] - 20.0 && gp[0] <= bnd[1][0] + 20.0 && gp[1] >= bnd[0][1] - 20.0 && gp[1] <= bnd[1][1] + 20.0 {
                            cuts_here.push(gc[1]);
                        }
                    }
                    if cuts_here.len() > 0 {
                        m.add(cut(p_sub, cuts_here));
                    } else {
                        m.add(p_sub);
                    }
                }
            }
            let hu_mid = a_nv / 2;
            let hv_mid = a_nu / 2;
            m.add(hem_strip("hem_u0_0", m_canvas.call("M_Awning_Hem_U0_0", [0.46, 0.42, 0.28]), slice_pts(awning_res.edge_frames.u_lo, 0, hu_mid), t_cloth));
            m.add(hem_strip("hem_u0_1", m_canvas.call("M_Awning_Hem_U0_1", [0.46, 0.42, 0.28]), slice_pts(awning_res.edge_frames.u_lo, hu_mid, a_nv - 1), t_cloth));
            m.add(hem_strip("hem_u1_0", m_canvas.call("M_Awning_Hem_U1_0", [0.46, 0.42, 0.28]), slice_pts(awning_res.edge_frames.u_hi, 0, hu_mid), t_cloth));
            m.add(hem_strip("hem_u1_1", m_canvas.call("M_Awning_Hem_U1_1", [0.46, 0.42, 0.28]), slice_pts(awning_res.edge_frames.u_hi, hu_mid, a_nv - 1), t_cloth));
            m.add(hem_strip("hem_v0_0", m_canvas.call("M_Awning_Hem_V0_0", [0.46, 0.42, 0.28]), slice_pts(awning_res.edge_frames.v_lo, 0, hv_mid), t_cloth));
            m.add(hem_strip("hem_v0_1", m_canvas.call("M_Awning_Hem_V0_1", [0.46, 0.42, 0.28]), slice_pts(awning_res.edge_frames.v_lo, hv_mid, a_nu - 1), t_cloth));
            m.add(hem_strip("hem_v1_0", m_canvas.call("M_Awning_Hem_V1_0", [0.46, 0.42, 0.28]), slice_pts(awning_res.edge_frames.v_hi, 0, hv_mid), t_cloth));
            m.add(hem_strip("hem_v1_1", m_canvas.call("M_Awning_Hem_V1_1", [0.46, 0.42, 0.28]), slice_pts(awning_res.edge_frames.v_hi, hv_mid, a_nu - 1), t_cloth));
        } else if dl >= 1 && grom_cutters.len() > 0 {
            let cs = [];
            for gc in grom_cutters { cs.push(gc[1]); }
            m.add(cut(ap, cs));
        } else {
            m.add(ap);
        }

        m.site("floor", [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [w * 0.84, d * 0.84]);
        m.report("tarp_canopy", #{ style: st, size: sz, sag: sag, center_sag_mm: awning_res.center_sag_mm, guys: with_guys });
    } else {
        // lean_to
        let lean_pole_r = std::style_scale(32.0, 1.05, 1.12);
        let px_abs = hw * 0.96;
        let fy = -hd * 0.96;
        let by = hd * 0.96;
        let low_h = n::hi(440.0, h * 0.34);
        let bar_r = lean_pole_r * 0.85;
        let bar_z = h - bar_r - t_cloth * 1.06;
        let front_edge_z = bar_z + bar_r + t_cloth * 0.56;
        let rear_bar_r = lean_pole_r * 0.78;
        let rear_bar_z = low_h - rear_bar_r - t_cloth * 1.06;
        let rear_edge_z = rear_bar_z + rear_bar_r + t_cloth * 0.56;

        let caps = [
            [[-px_abs, fy, bar_z], [px_abs, fy, bar_z], bar_r],
            [[-px_abs, by, rear_bar_z], [px_abs, by, rear_bar_z], rear_bar_r]
        ];
        let collars_f = [];
        let collars_b = [];
        for gx in [-1.0, 1.0] {
            let fx = gx * px_abs;
            m.add(rod(`front_pole_${gx.round().to_int()}`, m_pole, [fx, fy, 0.0], [fx, fy, bar_z], lean_pole_r, p_sides));
            m.add(rod(`rear_pole_${gx.round().to_int()}`, m_pole, [fx, by, 0.0], [fx, by, rear_bar_z], lean_pole_r * 0.88, p_sides));
            if dl >= 1 {
                m.add(lathe(`fsock_${gx.round().to_int()}`, m_stake, [fx, fy, bar_z - bar_r * 1.5], [0.0, 0.0, 1.0], [
                    [lean_pole_r - 1.0, 0.0], [lean_pole_r + 4.5, 0.0], [lean_pole_r + 4.5, bar_r * 1.8], [lean_pole_r - 1.0, bar_r * 1.8]
                ], p_sides));
                m.add(lathe(`rsock_${gx.round().to_int()}`, m_stake, [fx, by, rear_bar_z - rear_bar_r * 1.5], [0.0, 0.0, 1.0], [
                    [lean_pole_r * 0.88 - 1.0, 0.0], [lean_pole_r * 0.88 + 4.0, 0.0], [lean_pole_r * 0.88 + 4.0, rear_bar_r * 1.8], [lean_pole_r * 0.88 - 1.0, rear_bar_r * 1.8]
                ], p_sides));
            }
            caps.push([[fx, fy, 0.0], [fx, fy, bar_z], lean_pole_r * 0.94]);
            caps.push([[fx, by, 0.0], [fx, by, rear_bar_z], lean_pole_r * 0.84]);
            let cf = rig::pole_collar(`collar_f_${gx.round().to_int()}`, m_stake, [fx, fy, bar_z - 26.0], [0.0, 0.0, 1.0], lean_pole_r, 4.5, [gx, -1.0, 0.0]);
            let cb = rig::pole_collar(`collar_b_${gx.round().to_int()}`, m_stake, [fx, by, rear_bar_z - 22.0], [0.0, 0.0, 1.0], lean_pole_r * 0.88, 4.0, [gx, 1.0, 0.0]);
            m.add(cf.parts);
            m.add(cb.parts);
            collars_f.push([gx, cf.eye_pos]);
            collars_b.push([gx, cb.eye_pos]);
        }
        m.add(rod("front_bar", m_pole, [-px_abs, fy, bar_z], [px_abs, fy, bar_z], bar_r, p_sides));
        m.add(rod("rear_bar", m_pole, [-px_abs, by, rear_bar_z], [px_abs, by, rear_bar_z], rear_bar_r, p_sides));

        let lean_slack = 1.003 + (sag / 200.0) * 0.014;
        let lean_res = sim_cloth_canopy_ex(
            "lean_tarp",
            m_roof,
            [[-px_abs, fy, front_edge_z], [px_abs, fy, front_edge_z], [px_abs, by, rear_edge_z], [-px_abs, by, rear_edge_z]],
            nu, nv,
            "corners_and_mid",
            caps, [], 0.0,
            #{
                slack: lean_slack,
                wind: [180.0, 140.0, 0.0],
                iters: iters,
                thickness: t_cloth,
                seed: 37,
                adaptive_subdivide: false
            }
        );

        let lp = lean_res.part;
        let lg = lean_res.grid;
        let l_nu = lg.len();
        let l_nv = lg[0].len();
        let l_cutters = [];
        if dl >= 1 {
            let corner_idx = [
                ["fl", 0, 0, 1, 1],
                ["fr", l_nu - 1, 0, -1, 1],
                ["br", l_nu - 1, l_nv - 1, -1, -1],
                ["bl", 0, l_nv - 1, 1, -1]
            ];
            for ci in corner_idx {
                let tag = ci[0];
                let ui = ci[1]; let vj = ci[2];
                let du = ci[3]; let dv = ci[4];
                let p0 = lg[ui][vj];
                let pu = n::unit(vsub(lg[ui + du][vj], p0));
                let pv = n::unit(vsub(lg[ui][vj + dv], p0));
                let near_p = vadd(p0, vadd(vmul(pu, 22.0), vmul(pv, 22.0)));
                let sf = surface_frame(lp, near_p, [0.0, 0.0, 1.0]);
                let g_mid = if sf != () { vadd(sf.o, vmul(sf.z, -t_cloth * 0.5)) } else { near_p };
                let g_nrm = if sf != () { sf.z } else { [0.0, 0.0, 1.0] };
                let grom = rig::grommet_eyelet(`grom_${tag}`, m_brass, g_mid, g_nrm, 6.5, 15.0, t_cloth);
                l_cutters.push(grom.cutter);
                m.add(grom.eyelet);
                if dl >= 2 && sf != () {
                    m.add(corner_patch(`patch_${tag}`, m_flap, sf, t_cloth, 22.0));
                }
            }
        }
        if dl >= 1 && l_cutters.len() > 0 {
            m.add(cut(lp, l_cutters));
        } else {
            m.add(lp);
        }
        if dl >= 2 {
            m.add(hem_strip("hem_u0", m_flap, lean_res.edge_frames.u_lo, t_cloth));
            m.add(hem_strip("hem_u1", m_flap, lean_res.edge_frames.u_hi, t_cloth));
        }

        if with_guys {
            let off_f = n::hi(460.0, n::lo(720.0, h * 0.36));
            for cf in collars_f {
                let gx = cf[0];
                let rm = if gx < 0.0 { m_rope_fl } else { m_rope_fr };
                m.add(rig::guy_rig(`guy_f_${gx.round().to_int()}`, rm, m_stake, cf[1], [gx * (px_abs + off_f), fy - off_f, 0.0], 4.6, 12.0));
            }
            for cb in collars_b {
                let gx = cb[0];
                let rm = if gx < 0.0 { m_rope_bl } else { m_rope_br };
                m.add(rig::guy_rig(`guy_b_${gx.round().to_int()}`, rm, m_stake, cb[1], [gx * (px_abs + 320.0), by + 320.0, 0.0], 4.4, 8.0));
            }
        }

        m.port("pole_fl", [-px_abs, fy, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: lean_pole_r * 2.0, gender: "male", radius: lean_pole_r });
        m.port("pole_fr", [px_abs, fy, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: lean_pole_r * 2.0, gender: "male", radius: lean_pole_r });
        m.port("pole_bl", [-px_abs, by, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: lean_pole_r * 1.76, gender: "male", radius: lean_pole_r * 0.88 });
        m.port("pole_br", [px_abs, by, 0.0], [0.0, 0.0, -1.0], #{ kind: "anchor_post", size: lean_pole_r * 1.76, gender: "male", radius: lean_pole_r * 0.88 });
        m.site("rear_anchor", [0.0, 1.0, 0.0], [0.0, by, rear_edge_z], [w * 0.90, 60.0]);
        m.site("floor", [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [w * 0.84, d * 0.84]);
        m.report("tarp_canopy", #{ style: st, size: sz, sag: sag, guys: with_guys });
    }
    m
}
