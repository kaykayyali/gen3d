// Reusable tertiary mechanical hardware kit for high-fidelity manufactured detail (D-14, Lever 2).
// Adapts cleanly across detail_level(): 0 = draft/styled low-poly, 1 = game/cartoony, 2 = hero/AAA.
// Private helper module — not a public generator.
import "_works" as n;
import "_standards" as std;

// Beveled, corner-filleted box centered at `c` with size (sx, sy, sz).
fn bevel_box(nm, m, c, sx, sy, sz, bevel) {
    let hw = sx / 2.0; let hd = sy / 2.0;
    let rect = [[-hw, -hd], [hw, -hd], [hw, hd], [-hw, hd]];
    let r = n::lo(bevel * 2.2, n::lo(sx, sy) * 0.18);
    let outline = if detail_level() >= 1 && r > 1.5 {
        fillet_poly(rect, r, if detail_level() >= 2 { 3 } else { 2 })
    } else {
        rect
    };
    extrude_beveled(nm, m, outline, sz, bevel).moved([c[0], c[1], c[2] - sz / 2.0])
}

// Flat washer + hex bolt head (+ chamfered tip cap at hero detail). Returns Array of Part.
fn bolt_washer(nm, m, o, d, af, h) {
    let ud = n::unit(d);
    let ps = [];
    if detail_level() >= 1 {
        let wt = n::hi(1.6, h * 0.24);
        ps.push(lathe(`${nm}_w`, m, o, ud, [[0.0, -1.0], [af * 0.86, -1.0], [af * 0.86, wt], [0.0, wt]], if detail_level() >= 2 { 16 } else { 10 }));
        ps.push(rod(`${nm}_h`, m, n::at(o, ud, wt - 0.5), n::at(o, ud, wt + h * 0.82), af / 1.732, 6));
        if detail_level() >= 2 {
            ps.push(lathe(`${nm}_c`, m, n::at(o, ud, wt + h * 0.82 - 0.5), ud, [[0.0, 0.0], [af * 0.44, 0.0], [af * 0.32, h * 0.20], [0.0, h * 0.20]], 12));
        }
    } else {
        ps.push(n::hex(nm, m, o, ud, af, h));
    }
    ps
}

// Industrial multi-step cable gland along `d`: hex locknut + threaded neck + compression hex nut + strain-relief boot.
fn cable_gland(nm, body_m, nut_m, o, d, r, len) {
    let ud = n::unit(d);
    let ps = [];
    if detail_level() >= 1 {
        let s1 = len * 0.28;
        let s2 = len * 0.54;
        let s3 = len * 0.78;
        // Hex locknut seated -2 mm inside host wall
        ps.push(rod(`${nm}_lk`, nut_m, n::at(o, ud, -2.0), n::at(o, ud, s1), r * 1.24, 6));
        // Stepped cylindrical threaded neck
        ps.push(lathe(`${nm}_nk`, body_m, o, ud, [
            [0.0, s1 - 1.0], [r * 0.96, s1 - 1.0], [r * 0.96, s2 + 1.0], [0.0, s2 + 1.0]
        ], if detail_level() >= 2 { 18 } else { 12 }));
        // Compression hex nut
        ps.push(rod(`${nm}_cp`, nut_m, n::at(o, ud, s2), n::at(o, ud, s3), r * 1.18, 6));
        // Domed strain-relief boot
        ps.push(lathe(`${nm}_bt`, n::rubber(), o, ud, [
            [0.0, s3 - 1.0], [r * 0.86, s3 - 1.0], [r * 0.72, s3 + len * 0.14],
            [r * 0.52, len], [0.0, len]
        ], if detail_level() >= 2 { 16 } else { 10 }));
    } else {
        ps.push(rod(nm, body_m, n::at(o, ud, -2.0), n::at(o, ud, len * 0.85), r, 8));
    }
    ps
}

// Rounded-tip beveled mounting flange ear protruding radially in the XY plane along angle `ang_deg` from origin `o` (base Z = o[2]).
fn mount_ear_xy(nm, m, bolt_m, o, ang_deg, w, reach, thick, with_bolt) {
    let hw = w / 2.0;
    let tab = [[-hw, -12.0], [hw, -12.0], [hw, reach], [-hw, reach]];
    let prof = fillet_poly(tab, hw * 0.88, if detail_level() >= 2 { 4 } else { 2 });
    let bev = n::lo(thick * 0.22, 3.0);
    let ear = extrude_beveled(nm, m, prof, thick, bev)
        .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], ang_deg - 90.0)
        .moved(o);
    let ps = [ear];
    if with_bolt {
        let a = ang_deg * PI() / 180.0;
        let br = reach - hw * 0.75;
        let bo = [o[0] + br * a.cos(), o[1] + br * a.sin(), o[2] + thick];
        ps.append(bolt_washer(`${nm}_b`, bolt_m, bo, [0.0, 0.0, 1.0], n::lo(w * 0.42, 16.0), n::hi(6.0, thick * 0.55)));
    }
    ps
}

// Right-triangle chamfered gusset plate standing in local (Y = reach along +Y, Z = rise along +Z), thickness along X centered at `o`.
fn gusset_yz(nm, m, o, len_y, len_z, thick, bevel) {
    let flat = n::hi(4.0, n::lo(len_y, len_z) * 0.14);
    let tri = [[0.0, 0.0], [len_y, 0.0], [len_y, flat], [flat, len_z], [0.0, len_z]];
    // +90 X maps (u,v,w) -> (u,-w,v); +90 Z maps that -> (w,u,v) => X=w, Y=u, Z=v
    extrude_beveled(nm, m, tri, thick, bevel)
        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
        .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
        .moved([o[0] - thick / 2.0, o[1], o[2]])
}

// Closed CCW 2D Z-profile rain-hook louver blade section for `profile_sweep` along +X.
// Recall shape::frames along +X has local x = -Y (height), local y = -Z (projection out).
// Use `[up_y, proj_z]` intuitively and pass flipped internally by caller.
fn z_louver_profile(depth, thick) {
    let d = depth;
    let t = thick;
    let lip = n::hi(5.0, d * 0.24);
    let h = d * 0.92;
    [
        [-h * 0.48, 0.0],
        [-h * 0.48 + lip, 0.0],
        [-h * 0.48 + lip, t],
        [-h * 0.48 + t, t],
        [h * 0.48, d - t],
        [h * 0.48, d - t - lip],
        [h * 0.48 + t, d - t - lip],
        [h * 0.48 + t, d],
        [h * 0.48 - t, d],
        [-h * 0.48, t]
    ]
}

// Contoured industrial disconnect handle: cylindrical pivot boss, offset steel arm, chamfered rubber grip sleeve.
// Pivot hub protrudes along +Z from `o`; arm sweeps up toward +Y and out along +Z.
fn handle_grip(nm, shaft_m, grip_m, o, arm_len, grip_len, r) {
    let ps = [];
    let hub_h = r * 2.0;
    ps.push(lathe(`${nm}_hub`, shaft_m, o, [0.0, 0.0, 1.0], [
        [0.0, -4.0], [r * 1.45, -4.0], [r * 1.45, hub_h * 0.35],
        [r * 1.10, hub_h * 0.55], [r * 1.10, hub_h], [0.0, hub_h]
    ], if detail_level() >= 2 { 16 } else { 10 }));
    // Offset steel crank arm
    let p0 = [o[0], o[1], o[2] + hub_h * 0.72];
    let p1 = [o[0] + r * 0.9, o[1] + arm_len, o[2] + hub_h + arm_len * 0.45];
    ps.push(rod(`${nm}_arm`, shaft_m, p0, p1, r * 0.62, 8));
    // Ergonomic wider rubber grip sleeve
    let g_dir = [0.0, 1.0, 0.08];
    ps.push(lathe(`${nm}_grip`, grip_m, p1, g_dir, [
        [0.0, -4.0], [r * 0.85, -4.0], [r * 1.08, 4.0],
        [r * 1.08, grip_len - 5.0], [r * 0.82, grip_len], [0.0, grip_len]
    ], if detail_level() >= 2 { 16 } else { 10 }));
    ps
}

// Twisted, cambered, tapered axial-fan blade built with `loft_frames` along +X from `r_root` to `r_tip`.
fn airfoil_blade(nm, m, r_root, r_tip, z_mid, root_w, tip_w, thick, root_deg, tip_deg) {
    let stations = [0.0, 0.32, 0.68, 1.0];
    let rings = [];
    for t in stations {
        let rx = r_root + (r_tip - r_root) * t;
        // Slight chord bulge mid-span like real stamped industrial condenser blades
        let bulge = 1.0 + 0.14 * (PI() * t).sin();
        let chord = (root_w + (tip_w - root_w) * t) * bulge;
        let hc = chord * 0.5;
        let ht = thick * (0.55 - 0.18 * t);
        let camber = chord * 0.075 * (0.65 + 0.35 * t);
        let ang = (root_deg + (tip_deg - root_deg) * t) * PI() / 180.0;
        let ca = ang.cos();
        let sa = ang.sin();
        // 8-point closed cambered airfoil section in local XY (chord along X, thickness/camber along Y), rotated by pitch angle
        let raw = [
            [-hc, 0.0],
            [-hc * 0.55, ht * 1.15 + camber * 0.85],
            [0.0, ht * 1.25 + camber],
            [hc * 0.55, ht * 0.75 + camber * 0.55],
            [hc, 0.0],
            [hc * 0.55, -ht * 0.55 + camber * 0.45],
            [0.0, -ht * 0.75 + camber * 0.65],
            [-hc * 0.55, -ht * 0.65 + camber * 0.55]
        ];
        let rot = [];
        for pt in raw {
            rot.push([pt[0] * ca - pt[1] * sa, pt[0] * sa + pt[1] * ca]);
        }
        rings.push([[rx, 0.0, z_mid], [1.0, 0.0, 0.0], rot]);
    }
    loft_frames(nm, m, rings, true)
}

// Local orthonormal frame from surface normal `n`: returns `[x_ax, y_ax, z_ax]` where `z_ax = unit(n)`.
fn face_frame(n) {
    let z = n::unit(n);
    let y = if z[2].abs() > 0.99 {
        [0.0, if z[2] >= 0.0 { 1.0 } else { -1.0 }, 0.0]
    } else {
        n::unit(vsub([0.0, 0.0, 1.0], vmul(z, z[2])))
    };
    let x = n::unit(vcross(y, z));
    [x, y, z]
}

// Local orthonormal frame matching Rust's `shape::Frame::at(o, z)`: [fx, fy, fz].
fn frame_at_axes(z) {
    let uz = n::unit(z);
    let ref_v = if uz[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let fx = n::unit(vcross(uz, ref_v));
    let fy = n::unit(vcross(uz, fx));
    [fx, fy, uz]
}

// Transform a 2D polygon defined in `face_frame(z_ax)`'s `(x_ax, y_ax)` coordinates into
// `Frame::at(o, z_ax)`'s `(fx, fy)` coordinates so `loft_frames` / `loft_frames_ex` align exactly with `pt3`.
fn orient_sec(sec, x_ax, y_ax, z_ax) {
    let f = frame_at_axes(z_ax);
    let fx = f[0]; let fy = f[1];
    let c00 = vdot(x_ax, fx); let c01 = vdot(y_ax, fx);
    let c10 = vdot(x_ax, fy); let c11 = vdot(y_ax, fy);
    let out = [];
    for pt in sec {
        out.push([pt[0] * c00 + pt[1] * c01, pt[0] * c10 + pt[1] * c11]);
    }
    out
}

// Orient a part built in local (+X, +Y, +Z) into world `[x_ax, y_ax, z_ax]` at `o`?
// Note: Rhai Parts have `moved`/`turned`; for axis-aligned or planar orientations we build directly with `Frame`
// via `loft_frames` or `lathe`/`rod`/`turned` around `o`.

// Seated flush socket-head cap screw + hex recess inside a cut counterbored pocket at `pocket_pos` facing `d`.
// Returns `#{ cutter, parts }`. Cut host with `s.cutter` and add `s.parts` so top sits flush/recessed below `pocket_pos`.
fn counterbored_screw(nm, m, pocket_pos, d, head_r, head_h) {
    let ud = n::unit(d);
    let hr = n::hi(2.2, head_r);
    let hh = n::hi(2.0, head_h);
    let clear_r = hr + n::lo(1.2, hr * 0.25);
    let sides = if detail_level() >= 2 { 20 } else if detail_level() == 1 { 14 } else { 8 };

    // Counterbore pocket cutter extending above surface (+2.5 mm) down to -(hh + 1.2 mm)
    let cutter = rod(`${nm}_cbore`, m, n::at(pocket_pos, ud, -(hh + 1.2)), n::at(pocket_pos, ud, 2.5), clear_r, sides);

    // Seated socket-head cap screw strictly <= -0.35 mm below pocket_pos
    let top_off = -0.35;
    let bot_off = -(hh + 1.4);
    let hex_d = n::lo(hh * 0.48, hr * 0.65);
    let prof = if detail_level() >= 1 {
        [
            [0.0, bot_off],
            [hr, bot_off],
            [hr, top_off - 0.5],
            [hr * 0.86, top_off],
            [hr * 0.52, top_off],
            [hr * 0.48, top_off - hex_d],
            [0.0, top_off - hex_d]
        ]
    } else {
        [[0.0, bot_off], [hr, bot_off], [hr, top_off], [0.0, top_off]]
    };
    let ps = [lathe(nm, m, pocket_pos, ud, prof, sides)];
    if detail_level() >= 2 {
        // Inner 6-sided hex socket wall ring for sharp close-up reading
        ps.push(rod(`${nm}_hex`, m, n::at(pocket_pos, ud, top_off - hex_d), n::at(pocket_pos, ud, top_off - 0.55), hr * 0.46, 6));
    }
    #{ cutter: cutter, parts: ps }
}

// Shared trapezoidal/tapered interlocking key profile emitting `#{ male_part, female_cutter }`.
// `origin` is on the mating plane; `dir` points outward along the male protrusion (`0..key_d`).
// `female_cutter` cuts `-4.0..(key_d + clearance)` along `dir` with `clearance` margin on width and height.
fn interlock_pair(nm, m, origin, dir, key_w, key_d, key_h, clearance) {
    let ud = n::unit(dir);
    let kw = n::hi(12.0, key_w);
    let kd = n::hi(8.0, key_d);
    let kh = n::hi(12.0, key_h);
    let cl = n::hi(0.5, clearance);
    let embed = n::hi(8.0, kd * 0.28);

    // Tapered chamfered trapezoid cross-section (wider base -> narrower tip so male slides cleanly into socket)
    let make_sec = |w, h, tap| {
        let hw = w * 0.5 * tap;
        let hh = h * 0.5 * tap;
        let ch = n::lo(hw, hh) * 0.24;
        [
            [-hw + ch, -hh],
            [hw - ch, -hh],
            [hw, -hh + ch],
            [hw, hh - ch],
            [hw - ch, hh],
            [-hw + ch, hh],
            [-hw, hh - ch],
            [-hw, -hh + ch]
        ]
    };

    let male_rings = [
        [n::at(origin, ud, -embed), ud, make_sec.call(kw, kh, 1.0)],
        [n::at(origin, ud, 0.0), ud, make_sec.call(kw, kh, 0.98)],
        [n::at(origin, ud, kd), ud, make_sec.call(kw, kh, 0.82)]
    ];
    let male_part = loft_frames_ex(`${nm}_male`, m, male_rings, true, n::lo(3.0, kw * 0.06));

    let fem_rings = [
        [n::at(origin, ud, -4.0), ud, make_sec.call(kw + 2.0 * cl, kh + 2.0 * cl, 1.0)],
        [n::at(origin, ud, kd + cl), ud, make_sec.call(kw + 2.0 * cl, kh + 2.0 * cl, 0.85)]
    ];
    let female_cutter = loft_frames(`${nm}_fem_cut`, m, fem_rings, true);
    #{ male_part: male_part, female_cutter: female_cutter }
}

// Recessed service hatch with perimeter frame, rubber gasket lip, hinged panel with reveal, external hinges,
// and quarter-turn latches, oriented at `o` facing `normal`. Returns Array of Part.
fn service_hatch(nm, frame_m, door_m, hw_m, o, normal, w, h, thick) {
    let dl = detail_level();
    let ax = face_frame(normal);
    let x_ax = ax[0]; let y_ax = ax[1]; let z_ax = ax[2];
    let n = z_ax;
    let t = n::hi(6.0, thick);
    let fw = n::hi(14.0, n::lo(w, h) * 0.065);
    let reveal = 3.0;
    let iw = w - 2.0 * fw;
    let ih = h - 2.0 * fw;
    if iw < 40.0 || ih < 40.0 { throw `service_hatch ${nm}: w=${w}, h=${h} too small`; }

    let ps = [];
    // Helper to build a framed rectangular ring via loft_frames along `n`
    let pt3 = |lx, ly, lz| vadd(o, vadd(vmul(x_ax, lx), vadd(vmul(y_ax, ly), vmul(n, lz))));

    // Outer perimeter frame (4 mitered/overlapping rails so interior opening stays truly recessed)
    let fz0 = -t * 0.35;
    let fz1 = t * 0.65;
    let bar = |bnm, bm, cx, cy, sx, sy, z0, z1| {
        let hsx = sx * 0.5; let hsy = sy * 0.5;
        let sec = orient_sec([[-hsx, -hsy], [hsx, -hsy], [hsx, hsy], [-hsx, hsy]], x_ax, y_ax, n);
        let p0 = pt3.call(cx, cy, z0);
        let p1 = pt3.call(cx, cy, z1);
        loft_frames_ex(bnm, bm, [[p0, n, sec], [p1, n, sec]], true, n::lo(1.5, t * 0.15))
    };

    // Frame top, bottom, left, right rails
    ps.push(bar.call(`${nm}_ft`, frame_m, 0.0, (h - fw) * 0.5, w, fw, fz0, fz1));
    ps.push(bar.call(`${nm}_fb`, frame_m, 0.0, -(h - fw) * 0.5, w, fw, fz0, fz1));
    ps.push(bar.call(`${nm}_fl`, frame_m, -(w - fw) * 0.5, 0.0, fw, ih, fz0, fz1));
    ps.push(bar.call(`${nm}_fr`, frame_m, (w - fw) * 0.5, 0.0, fw, ih, fz0, fz1));

    // Recessed perimeter gasket lip inside frame
    let gw = n::hi(4.0, fw * 0.35);
    let gz0 = fz0;
    let gz1 = t * 0.25;
    let m_gask = n::rubber();
    ps.push(bar.call(`${nm}_gt`, m_gask, 0.0, (ih - gw) * 0.5, iw, gw, gz0, gz1));
    ps.push(bar.call(`${nm}_gb`, m_gask, 0.0, -(ih - gw) * 0.5, iw, gw, gz0, gz1));
    ps.push(bar.call(`${nm}_gl`, m_gask, -(iw - gw) * 0.5, 0.0, gw, ih - 2.0 * gw, gz0, gz1));
    ps.push(bar.call(`${nm}_gr`, m_gask, (iw - gw) * 0.5, 0.0, gw, ih - 2.0 * gw, gz0, gz1));

    // Hinged door panel with crisp reveal gap inside frame
    let dw = iw - 2.0 * reveal;
    let dh = ih - 2.0 * reveal;
    let dz0 = gz1 - 0.5;
    let dz1 = fz1 + t * 0.22;
    let d_sec = orient_sec([[-dw * 0.5, -dh * 0.5], [dw * 0.5, -dh * 0.5], [dw * 0.5, dh * 0.5], [-dw * 0.5, dh * 0.5]], x_ax, y_ax, n);
    ps.push(loft_frames_ex(`${nm}_door`, door_m, [[pt3.call(0.0, 0.0, dz0), n, d_sec], [pt3.call(0.0, 0.0, dz1), n, d_sec]], true, n::lo(2.0, t * 0.18)));

    // External barrel hinges along left edge
    if dl >= 1 {
        let n_h = if h > 550.0 { 3 } else { 2 };
        let hr = n::lo(6.5, fw * 0.35);
        for k in 0..n_h {
            let hy = -dh * 0.34 + dh * 0.68 * (k.to_float() / (n_h - 1).to_float());
            let ho = pt3.call(-iw * 0.5 - hr * 0.35, hy, (dz0 + dz1) * 0.5);
            ps.push(rod(`${nm}_hinge_${k}`, hw_m, vsub(ho, vmul(y_ax, 18.0)), vadd(ho, vmul(y_ax, 18.0)), hr, if dl >= 2 { 12 } else { 8 }));
            ps.push(bar.call(`${nm}_hleaf_${k}`, hw_m, -iw * 0.5 + 10.0, hy, 22.0, 26.0, dz1 - 1.5, dz1 + 3.0));
        }
        // Quarter-turn cam latches on right edge
        let n_l = if h > 550.0 { 2 } else { 1 };
        for k in 0..n_l {
            let ly = if n_l == 1 { 0.0 } else { (k.to_float() * 2.0 - 1.0) * dh * 0.24 };
            let lo_pt = pt3.call(dw * 0.5 - 22.0, ly, dz1);
            let lr = n::lo(11.0, fw * 0.55);
            ps.push(lathe(`${nm}_latch_${k}`, hw_m, lo_pt, n, [
                [0.0, -1.0], [lr, -1.0], [lr, 3.5], [lr * 0.62, 3.5], [lr * 0.62, 6.5], [0.0, 6.5]
            ], if dl >= 2 { 16 } else { 10 }));
            if dl >= 2 {
                ps.push(bar.call(`${nm}_ls_${k}`, hw_m, dw * 0.5 - 22.0, ly, 4.0, lr * 1.15, dz1 + 5.5, dz1 + 8.5));
            }
        }
    }
    ps
}

// Stepped optical lens module (housing bezel, rubber gasket, internal emitter disc, convex Fresnel lens,
// and optional thin formed curved_shell visor) at `o` pointing along `dir`. Returns Array of Part.
fn optical_lens_module(nm, housing_m, gasket_m, lens_m, o, dir, r, depth, lit_color, lit_strength, visor_len, with_visor) {
    let dl = detail_level();
    let ud = n::unit(dir);
    let sides = if dl >= 2 { 28 } else if dl == 1 { 18 } else { 12 };
    let R = n::hi(12.0, r);
    let D = n::hi(12.0, depth);
    let r_bore = R * 0.78;
    let r_gask = R * 0.85;
    let ps = [];

    // Stepped bezel housing
    ps.push(lathe(`${nm}_bezel`, housing_m, o, ud, [
        [r_bore, -D * 0.35],
        [R, -D * 0.35],
        [R, D * 0.42],
        [R * 0.94, D * 0.55],
        [r_bore * 0.96, D * 0.55],
        [r_bore * 0.96, 0.0],
        [0.0, 0.0],
        [0.0, -D * 0.35]
    ], sides));

    // Recessed rubber gasket ring
    if dl >= 1 {
        ps.push(lathe(`${nm}_gasket`, gasket_m, o, ud, [
            [r_bore * 0.88, D * 0.04],
            [r_gask, D * 0.04],
            [r_gask, D * 0.28],
            [r_bore * 0.88, D * 0.28]
        ], sides));
    }

    // Internal emitter disc behind lens (keyed by color/strength so identical lamps share one texture set)
    let cr = (lit_color[0] * 100.0).round().to_int();
    let cg = (lit_color[1] * 100.0).round().to_int();
    let cb = (lit_color[2] * 100.0).round().to_int();
    let cs = (lit_strength * 10.0).round().to_int();
    let m_emit = if lit_strength > 0.01 {
        mat_lit(`M_Optic_Emit_${cr}_${cg}_${cb}_${cs}`, lit_color, 0.0, 0.16, lit_color, lit_strength, "emissive_optic")
    } else {
        mat(`M_Optic_Dark_${cr}_${cg}_${cb}`, [lit_color[0] * 0.18, lit_color[1] * 0.18, lit_color[2] * 0.18], 0.0, 0.22, "optical_polycarbonate")
    };
    ps.push(lathe(`${nm}_emitter`, m_emit, o, ud, [
        [0.0, D * 0.02], [r_bore * 0.86, D * 0.02], [r_bore * 0.86, D * 0.12], [0.0, D * 0.12]
    ], sides));

    // Convex Fresnel/faceted optical lens clearing emitter disc cleanly
    let l_z0 = D * 0.22;
    let l_dome = n::lo(R * 0.18, D * 0.32);
    let lr = r_bore * 0.90;
    let lens_prof = if dl >= 2 {
        [
            [0.0, l_z0],
            [lr, l_z0],
            [lr, l_z0 + l_dome * 0.25],
            [lr * 0.72, l_z0 + l_dome * 0.58],
            [lr * 0.68, l_z0 + l_dome * 0.50],
            [lr * 0.42, l_z0 + l_dome * 0.82],
            [lr * 0.38, l_z0 + l_dome * 0.74],
            [0.0, l_z0 + l_dome]
        ]
    } else {
        [[0.0, l_z0], [lr, l_z0], [lr, l_z0 + l_dome * 0.3], [0.0, l_z0 + l_dome]]
    };
    ps.push(lathe(`${nm}_lens`, lens_m, o, ud, lens_prof, sides));

    // Optional thin formed curved_shell visor hood
    if with_visor && visor_len > 2.0 {
        let v_steps = if dl >= 2 { 16 } else if dl == 1 { 10 } else { 6 };
        let v_wall = n::hi(2.4, n::lo(3.5, R * 0.04));
        let vr = R * 0.96;
        let arc = [];
        for k in 0..=v_steps {
            let a = (-15.0 + 210.0 * k.to_float() / v_steps.to_float()) * PI() / 180.0;
            arc.push([vr * a.cos(), vr * a.sin()]);
        }
        let visor = curved_shell(`${nm}_visor`, housing_m, arc, visor_len, v_wall, if dl >= 1 { 3.5 } else { 0.0 }, v_steps);
        // Local curved_shell has apex at +Y and extrusion along +Z.
        // Turn +90 around X -> apex goes to +Z, extrusion goes to -Y.
        let v1 = visor.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0);
        let h_len = (ud[0] * ud[0] + ud[1] * ud[1]).sqrt();
        let v2 = if h_len > 1e-4 {
            let yaw = ud[0].atan(-ud[1]) * 180.0 / PI();
            v1.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], yaw)
        } else {
            v1
        };
        let v3 = if ud[2].abs() > 1e-4 {
            if h_len > 1e-4 {
                let pitch_ax = n::unit(vcross([ud[0] / h_len, ud[1] / h_len, 0.0], [0.0, 0.0, 1.0]));
                let pitch_deg = ud[2].atan(h_len) * 180.0 / PI();
                v2.turned([0.0, 0.0, 0.0], pitch_ax, -pitch_deg)
            } else {
                v2.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], if ud[2] > 0.0 { -90.0 } else { 90.0 })
            }
        } else {
            v2
        };
        ps.push(v3.moved(n::at(o, ud, D * 0.28)));
    }
    ps
}

// Forged cylinder/vessel valve assembly with bonnet hex, gland nut, recessed outlet bore, spoked handwheel,
// and optional slim formed-sheet collar guard with attachment feet.
// Returns `#{ parts, outlet_pos, outlet_dir, top_z, wheel_r, guard_inner_r }`.
fn valve_assembly(nm, body_m, trim_m, wheel_m, o, axis, size, with_guard, guard_m) {
    let dl = detail_level();
    let ax = n::unit(axis);
    let sides = if dl >= 2 { 22 } else if dl == 1 { 14 } else { 10 };
    let vr = n::hi(20.0, n::lo(size * 0.26, 34.0));
    let body_h = vr * 2.1;
    let bonnet_h = vr * 0.72;
    let stem_top = body_h + vr * 1.35;
    let wheel_z_off = stem_top - vr * 0.18;
    let wheel_r = n::hi(26.0, n::lo(size * 0.34, 42.0));

    let ps = [];
    // Forged body casting
    ps.push(lathe(`${nm}_body`, body_m, o, ax, [
        [0.0, -4.0],
        [vr * 0.78, -4.0],
        [vr * 0.84, body_h * 0.32],
        [vr, body_h * 0.44],
        [vr, body_h * 0.78],
        [vr * 0.68, body_h],
        [0.0, body_h]
    ], sides));

    // Bonnet hex + packing gland nut
    ps.push(rod(`${nm}_bonnet`, body_m, n::at(o, ax, body_h * 0.72), n::at(o, ax, body_h + bonnet_h * 0.6), vr * 0.64, 6));
    ps.push(rod(`${nm}_gland`, trim_m, n::at(o, ax, body_h + bonnet_h * 0.5), n::at(o, ax, body_h + bonnet_h), vr * 0.46, 6));

    // Side outlet with recessed bore
    let out_dir = if ax[2].abs() > 0.9 { [0.0, -1.0, 0.0] } else { n::perp(ax)[0] };
    let out_len = n::hi(32.0, vr * 1.45);
    let out_r = vr * 0.46;
    let out_bore = out_r * 0.58;
    let out_o = n::at(o, ax, body_h * 0.58);
    let outlet_pos = n::at(out_o, out_dir, out_len);
    ps.push(lathe(`${nm}_outlet`, body_m, out_o, out_dir, [
        [0.0, 0.0],
        [out_r, 0.0],
        [out_r, out_len * 0.62],
        [out_r * 1.18, out_len * 0.64],
        [out_r * 1.18, out_len],
        [out_bore, out_len],
        [out_bore, out_len * 0.55],
        [0.0, out_len * 0.55]
    ], sides));
    if dl >= 1 {
        ps.push(rod(`${nm}_outhex`, trim_m, n::at(out_o, out_dir, out_len * 0.62), n::at(out_o, out_dir, out_len * 0.96), out_r * 1.24, 6));
    }

    // Stem + spoked handwheel
    ps.push(rod(`${nm}_stem`, trim_m, n::at(o, ax, body_h + bonnet_h * 0.8), n::at(o, ax, stem_top), vr * 0.20, 10));
    let wc = n::at(o, ax, wheel_z_off);
    ps.push(lathe(`${nm}_hub`, wheel_m, n::at(wc, ax, -5.0), ax, [
        [0.0, 0.0], [vr * 0.42, 0.0], [vr * 0.36, 11.0], [0.0, 11.0]
    ], 10));
    if dl >= 1 {
        let uv = n::perp(ax);
        let ws = if dl >= 2 { 20 } else { 12 };
        let rim_pts = [];
        for k in 0..ws {
            let a = 2.0 * PI() * k.to_float() / ws.to_float();
            rim_pts.push(vadd(wc, vadd(vmul(uv[0], wheel_r * a.cos()), vmul(uv[1], wheel_r * a.sin()))));
        }
        ps.push(loop_tube(`${nm}_wheel`, wheel_m, rim_pts, 4.5, if dl >= 2 { 8 } else { 6 }));
        let sr = wheel_r * (PI() / ws.to_float()).cos();
        for k in 0..3 {
            let a = 2.0 * PI() * k.to_float() / 3.0;
            ps.push(rod(`${nm}_spoke_${k}`, wheel_m, wc, vadd(wc, vadd(vmul(uv[0], sr * a.cos()), vmul(uv[1], sr * a.sin()))), 3.6, 6));
        }
    } else {
        ps.push(rod(`${nm}_wheel_d`, wheel_m, n::at(wc, ax, -4.5), n::at(wc, ax, 4.5), wheel_r, 10));
    }

    // Optional slim formed-sheet collar guard clearing handwheel rim by >= 10 mm radially
    let guard_inner_r = wheel_r + 12.0;
    let guard_wall = 4.5;
    let guard_h = stem_top + 28.0;
    if with_guard {
        let arc_steps = if dl >= 2 { 22 } else if dl == 1 { 14 } else { 10 };
        let arc = [];
        // Leave front window (-55..-125 deg around -Y outlet) open so valve outlet & handwheel remain accessible
        for k in 0..=arc_steps {
            let a = (-45.0 + 270.0 * k.to_float() / arc_steps.to_float()) * PI() / 180.0;
            arc.push([o[0] + guard_inner_r * a.cos(), o[1] + guard_inner_r * a.sin()]);
        }
        let collar = curved_shell(`${nm}_guard`, guard_m, arc, guard_h, guard_wall, if dl >= 1 { 4.0 } else { 0.0 }, arc_steps);
        ps.push(collar.moved([0.0, 0.0, o[2] - 24.0]));
        // Two welded mounting feet tying collar base down onto tank shoulder
        for ang_deg in [30.0, 150.0] {
            let a = ang_deg * PI() / 180.0;
            let fx = o[0] + (guard_inner_r + guard_wall * 0.5) * a.cos();
            let fy = o[1] + (guard_inner_r + guard_wall * 0.5) * a.sin();
            ps.push(bevel_box(`${nm}_foot_${ang_deg.round().to_int()}`, guard_m, [fx, fy, o[2] - 20.0], 24.0, 24.0, 16.0, 2.0));
        }
    }

    let top_pt = n::at(o, ax, if with_guard { guard_h - 24.0 } else { stem_top + 6.0 });
    #{
        parts: ps,
        outlet_pos: outlet_pos,
        outlet_dir: out_dir,
        top_z: top_pt[2],
        wheel_r: wheel_r,
        guard_inner_r: guard_inner_r
    }
}

// Ergonomic hardwood handle with domed butt, palm swell, relieved neck, shouldered tenon, and top wedge.
// Built along `dir` from `o` (butt) to `o + dir * length` (tenon tip). Returns Array of Part.
fn ergonomic_handle(nm, wood_m, o, dir, length, r_x, r_y, tenon_rx, tenon_ry, tenon_len, wedge_m) {
    let dl = detail_level();
    let ud = n::unit(dir);
    let L = n::hi(80.0, length);
    let t_len = n::lo(L * 0.35, n::hi(12.0, tenon_len));
    let n_pts = if dl >= 2 { 16 } else if dl == 1 { 12 } else { 8 };

    let ellip = |rx, ry| {
        let pts = [];
        for k in 0..n_pts {
            let a = 2.0 * PI() * k.to_float() / n_pts.to_float();
            pts.push([rx * a.cos(), ry * a.sin()]);
        }
        pts
    };

    let neck_z = L - t_len;
    let stations = [
        [0.0, 0.58, 0.58],
        [L * 0.035, 1.06, 1.06],
        [L * 0.14, 1.00, 1.02],
        [L * 0.28, 1.08, 1.08],
        [L * 0.55, 0.84, 0.86],
        [neck_z * 0.88, 0.78, 0.82],
        [neck_z - 4.0, 0.96, 0.98]
    ];
    let rings = [];
    for st in stations {
        rings.push([n::at(o, ud, st[0]), ud, ellip.call(r_x * st[1], r_y * st[2])]);
    }
    // Shouldered tenon entering eye socket
    rings.push([n::at(o, ud, neck_z), ud, ellip.call(tenon_rx, tenon_ry)]);
    rings.push([n::at(o, ud, L), ud, ellip.call(tenon_rx * 0.96, tenon_ry * 0.96)]);

    let ps = [loft_frames_ex(nm, wood_m, rings, true, n::lo(3.0, n::lo(r_x, r_y) * 0.20))];
    // Driven top steel wedge expanding tenon inside eye
    let w_h = n::lo(t_len * 0.55, 18.0);
    let w_rings = [
        [n::at(o, ud, L - w_h), ud, [[-tenon_rx * 0.10, -tenon_ry * 0.78], [tenon_rx * 0.10, -tenon_ry * 0.78], [tenon_rx * 0.10, tenon_ry * 0.78], [-tenon_rx * 0.10, tenon_ry * 0.78]]],
        [n::at(o, ud, L + 1.2), ud, [[-tenon_rx * 0.28, -tenon_ry * 0.82], [tenon_rx * 0.28, -tenon_ry * 0.82], [tenon_rx * 0.28, tenon_ry * 0.82], [-tenon_rx * 0.28, tenon_ry * 0.82]]]
    ];
    ps.push(loft_frames(`${nm}_wedge`, wedge_m, w_rings, true));
    ps
}

// Lipped housing + inset `retroreflector` lens + mounting bolts at `o` facing `normal`. Returns Array of Part.
fn reflector_marker(nm, housing_m, lens_m, bolt_m, o, normal, w, h, thick) {
    let dl = detail_level();
    let ax = face_frame(normal);
    let x_ax = ax[0]; let y_ax = ax[1]; let z_ax = ax[2];
    let t = n::hi(4.0, thick);
    let rim = n::hi(4.0, n::lo(w, h) * 0.10);
    let iw = n::hi(8.0, w - 2.0 * rim);
    let ih = n::hi(6.0, h - 2.0 * rim);
    let pt3 = |lx, ly, lz| vadd(o, vadd(vmul(x_ax, lx), vadd(vmul(y_ax, ly), vmul(z_ax, lz))));

    let ps = [];
    // Recessed lipped housing frame + backing plate
    let back_sec = orient_sec([[-w * 0.5, -h * 0.5], [w * 0.5, -h * 0.5], [w * 0.5, h * 0.5], [-w * 0.5, h * 0.5]], x_ax, y_ax, z_ax);
    ps.push(loft_frames_ex(`${nm}_back`, housing_m, [
        [pt3.call(0.0, 0.0, -2.0), z_ax, back_sec],
        [pt3.call(0.0, 0.0, t * 0.55), z_ax, back_sec]
    ], true, 1.5));

    let bar = |bnm, cx, cy, sx, sy| {
        let sec = orient_sec([[-sx * 0.5, -sy * 0.5], [sx * 0.5, -sy * 0.5], [sx * 0.5, sy * 0.5], [-sx * 0.5, sy * 0.5]], x_ax, y_ax, z_ax);
        loft_frames_ex(bnm, housing_m, [[pt3.call(cx, cy, t * 0.45), z_ax, sec], [pt3.call(cx, cy, t), z_ax, sec]], true, 1.0)
    };
    ps.push(bar.call(`${nm}_rt`, 0.0, (h - rim) * 0.5, w, rim));
    ps.push(bar.call(`${nm}_rb`, 0.0, -(h - rim) * 0.5, w, rim));
    ps.push(bar.call(`${nm}_rl`, -(w - rim) * 0.5, 0.0, rim, ih));
    ps.push(bar.call(`${nm}_rr`, (w - rim) * 0.5, 0.0, rim, ih));

    // Inset retroreflector prism face
    let l_sec = orient_sec([[-iw * 0.5 + 1.0, -ih * 0.5 + 1.0], [iw * 0.5 - 1.0, -ih * 0.5 + 1.0], [iw * 0.5 - 1.0, ih * 0.5 - 1.0], [-iw * 0.5 + 1.0, ih * 0.5 - 1.0]], x_ax, y_ax, z_ax);
    ps.push(loft_frames(`${nm}_lens`, lens_m, [
        [pt3.call(0.0, 0.0, t * 0.48), z_ax, l_sec],
        [pt3.call(0.0, 0.0, t * 0.85), z_ax, l_sec]
    ], true));

    if dl >= 1 {
        for sx in [-1.0, 1.0] {
            let bo = pt3.call(sx * (w * 0.5 - rim * 0.5), 0.0, t);
            ps.append(bolt_washer(`${nm}_b_${sx.round().to_int()}`, bolt_m, bo, z_ax, n::lo(rim * 0.75, 8.0), 4.0));
        }
    }
    ps
}

// Shared Picatinny/dovetail rail 2D cross-section profile (width 21.2 mm nominal, height ~9.5 mm).
fn rail_profile_2d(base_w, top_w, h) {
    let hb = base_w * 0.5;
    let ht = top_w * 0.5;
    let neck = ht * 0.74;
    let ch = 0.7;
    [
        [-hb, 0.0],
        [hb, 0.0],
        [hb, h * 0.28],
        [neck, h * 0.44],
        [neck, h * 0.62],
        [ht, h * 0.76],
        [ht - ch, h],
        [-ht + ch, h],
        [-ht, h * 0.76],
        [-neck, h * 0.62],
        [-neck, h * 0.44],
        [-hb, h * 0.28]
    ]
}

// Convert intuitive [x_right, z_up] CCW section into profile_sweep along +Y (where Frame::at has x=+X, y=-Z).
fn up_prof(pts2) {
    let out = [];
    let i = pts2.len();
    while i > 0 {
        i -= 1;
        out.push([pts2[i][0], -pts2[i][1]]);
    }
    out
}

// Dovetail / Picatinny rail clamp cutter matching standard 21.2 mm rail width + clearance.
fn rail_clamp_cutter(nm, m, o, length, clearance) {
    let cl = n::hi(0.25, clearance);
    let sec = up_prof(rail_profile_2d(16.0 + 2.0 * cl, 21.2 + 2.0 * cl, 9.6 + cl));
    profile_sweep(nm, m, sec, [[o[0], o[1] - length * 0.5, o[2]], [o[0], o[1] + length * 0.5, o[2]]], false)
}

// Shared Picatinny/dovetail mounting clamp saddle + jaw + recoil lug + cross-bolts at `o` along +Y.
// Returns Array of Part.
fn rail_clamp_interface(nm, m, hw_m, o, length, slots, with_fasteners) {
    let dl = detail_level();
    let L = n::hi(22.0, length);
    let rw = 21.2;
    let cw = rw + 14.0;
    let ps = [];

    // Main upper saddle + fixed left jaw wrapping Picatinny dovetail
    let saddle_sec = up_prof([
        [-cw * 0.5, -6.5],
        [-rw * 0.5 + 1.8, -6.5],
        [-rw * 0.5 - 0.3, -2.5],
        [-rw * 0.5 + 1.6, 0.2],
        [cw * 0.5, 0.2],
        [cw * 0.5, 8.5],
        [cw * 0.5 - 1.2, 9.8],
        [-cw * 0.5 + 1.2, 9.8],
        [-cw * 0.5, 8.5]
    ]);
    ps.push(profile_sweep(`${nm}_saddle`, m, saddle_sec, [[o[0], o[1] - L * 0.5, o[2]], [o[0], o[1] + L * 0.5, o[2]]], false));

    // Separate right clamping jaw plate + integral recoil cross-lug
    let jaw_sec = up_prof([
        [rw * 0.5 - 1.6, -6.5],
        [cw * 0.5, -6.5],
        [cw * 0.5, -0.4],
        [rw * 0.5 + 0.3, -2.5]
    ]);
    ps.push(profile_sweep(`${nm}_jaw`, m, jaw_sec, [[o[0], o[1] - L * 0.46, o[2]], [o[0], o[1] + L * 0.46, o[2]]], false));
    ps.push(bevel_box(`${nm}_recoil_lug`, hw_m, [o[0], o[1], o[2] - 2.2], rw * 0.96, 4.8, 3.8, 0.4));

    if with_fasteners && dl >= 1 {
        let nb = if slots >= 6 || L >= 48.0 { 2 } else { 1 };
        for i in 0..nb {
            let by = if nb == 1 { o[1] } else { o[1] + (i.to_float() * 2.0 - 1.0) * L * 0.26 };
            ps.push(rod(`${nm}_xbolt_${i}`, hw_m, [o[0] - cw * 0.5 - 3.5, by, o[2] - 3.4], [o[0] + cw * 0.5 + 4.5, by, o[2] - 3.4], 3.2, 8));
            ps.push(rod(`${nm}_xnut_${i}`, hw_m, [o[0] + cw * 0.5 - 0.5, by, o[2] - 3.4], [o[0] + cw * 0.5 + 6.5, by, o[2] - 3.4], 6.4, 6));
        }
    }
    ps
}

// ---- Shared Vehicle Sub-Assemblies (D-10 / D-11: vehicle_wheel & vehicle_chassis variants) ----

// Solid axle tube spanning [-track_hw, +track_hw] along X at `center` with end flanges and optional differential housing.
fn axle_unit(nm, m_metal, center, track_hw, tube_r, with_diff) {
    let dl = detail_level();
    let sides = if dl >= 2 { 16 } else if dl == 1 { 12 } else { 8 };
    let tr = n::hi(18.0, tube_r);
    let ps = [
        rod(`${nm}_tube`, m_metal, [center[0] - track_hw, center[1], center[2]], [center[0] + track_hw, center[1], center[2]], tr, sides)
    ];
    for sx in [-1.0, 1.0] {
        let fx = center[0] + sx * track_hw;
        ps.push(lathe(`${nm}_flange_${sx.round().to_int()}`, n::bright(), [fx, center[1], center[2]], [sx, 0.0, 0.0], [
            [0.0, -24.0], [tr * 1.4, -24.0], [tr * 2.8, -12.0], [tr * 2.8, 2.0], [0.0, 2.0]
        ], sides));
    }
    if with_diff {
        let dr = tr * 2.9;
        ps.push(lathe(`${nm}_diff`, m_metal, [center[0], center[1] - dr * 0.25, center[2]], [0.0, 1.0, 0.0], [
            [0.0, -dr * 0.58], [dr * 0.68, -dr * 0.58], [dr, -dr * 0.20], [dr, dr * 0.35],
            [dr * 0.72, dr * 0.85], [dr * 0.48, dr * 1.08], [0.0, dr * 1.08]
        ], if dl >= 2 { 16 } else { 10 }));
    }
    ps
}

// Steering knuckle / wheel-carrier upright at `o` (`side_x` = -1 left or +1 right).
// Returns `#{ parts, hub_pos, hub_dir, caliper_pos }`.
fn wheel_carrier(nm, m_metal, o, side_x, knuckle_r, kingpin_h) {
    let dl = detail_level();
    let sx = if side_x < 0.0 { -1.0 } else { 1.0 };
    let kr = n::hi(26.0, knuckle_r);
    let kh = n::hi(90.0, kingpin_h);
    let hub_pos = [o[0] + sx * kr * 0.42, o[1], o[2]];
    let hub_dir = [sx, 0.0, 0.0];
    let caliper_pos = [o[0] + sx * kr * 0.15, o[1] - kr * 1.65, o[2] + kr * 0.45];

    let ps = [
        rod(`${nm}_upright`, m_metal, [o[0], o[1], o[2] - kh * 0.5], [o[0], o[1], o[2] + kh * 0.5], kr * 0.55, if dl >= 2 { 12 } else { 8 }),
        lathe(`${nm}_spindle`, m_metal, o, hub_dir, [
            [0.0, -kr * 0.3], [kr * 0.92, -kr * 0.3], [kr * 0.92, kr * 0.42], [0.0, kr * 0.42]
        ], if dl >= 2 { 16 } else { 10 })
    ];
    if dl >= 1 {
        // Upper/lower ball-joint bosses & caliper mounting lug
        for sz in [-0.5, 0.5] {
            ps.push(rod(`${nm}_bj_${sz.round().to_int()}`, m_metal, [o[0], o[1], o[2] + sz * kh - 10.0], [o[0], o[1], o[2] + sz * kh + 10.0], kr * 0.68, 10));
        }
        ps.push(rod(`${nm}_cal_arm`, m_metal, [o[0], o[1], o[2] + kr * 0.15], caliper_pos, kr * 0.34, 8));
    }
    #{ parts: ps, hub_pos: hub_pos, hub_dir: hub_dir, caliper_pos: caliper_pos }
}

// Vehicle suspension corner connecting `frame_pt` (upper) to `axle_pt` (lower):
// `is_leaf == true` creates arched multi-leaf pack + U-bolts; `false` creates coilover spring + damper.
fn suspension_corner(nm, m_frame, m_coil, frame_pt, axle_pt, spring_r, damper_r, is_leaf) {
    let dl = detail_level();
    let ps = [];
    if is_leaf {
        let span = 540.0;
        let n_leaves = if dl >= 2 { 3 } else { 2 };
        for i in 0..n_leaves {
            let l_span = span * (1.0 - 0.18 * i.to_float());
            let z_off = -i.to_float() * 11.0;
            let arch = 44.0;
            let pts = [];
            let segs = if dl >= 2 { 8 } else { 4 };
            for k in 0..=segs {
                let t = k.to_float() / segs.to_float() * 2.0 - 1.0;
                pts.push([axle_pt[0], axle_pt[1] + t * l_span * 0.5, axle_pt[2] + z_off + arch * (1.0 - t * t)]);
            }
            let sec = [[-26.0, -4.5], [26.0, -4.5], [26.0, 4.5], [-26.0, 4.5]];
            ps.push(profile_sweep(`${nm}_leaf_${i}`, m_frame, sec, pts, false));
        }
        // Damper strut from axle to frame
        ps.push(rod(`${nm}_shock`, m_coil, axle_pt, frame_pt, n::hi(12.0, damper_r), 8));
    } else {
        // Coilover damper + helical spring
        let h = (frame_pt[2] - axle_pt[2]).abs().max(90.0);
        let lo_z = n::lo(frame_pt[2], axle_pt[2]);
        let cx = (frame_pt[0] + axle_pt[0]) * 0.5;
        let cy = (frame_pt[1] + axle_pt[1]) * 0.5;
        ps.push(rod(`${nm}_body`, m_frame, [cx, cy, lo_z], [cx, cy, lo_z + h * 0.58], n::hi(14.0, damper_r * 1.25), 10));
        ps.push(rod(`${nm}_rod`, n::bright(), [cx, cy, lo_z + h * 0.45], [cx, cy, lo_z + h], n::hi(8.0, damper_r * 0.65), 8));
        if dl >= 1 {
            ps.push(n::spring(`${nm}_coil`, m_coil, [cx, cy, lo_z + h * 0.12], n::hi(26.0, spring_r), n::hi(5.5, spring_r * 0.18), h * 0.76, if dl >= 2 { 6.0 } else { 4.0 }));
        }
    }
    ps
}

// Vehicle lamp module (rectangular or round headlamp / taillight / trailer marker) built on `optical_lens_module`.
fn vehicle_optics(nm, body_m, gasket_m, lens_m, o, dir, w, h, lit_color, lit_strength) {
    let r = n::lo(w, h) * 0.48;
    let depth = n::hi(18.0, r * 0.45);
    optical_lens_module(nm, body_m, gasket_m, lens_m, o, dir, r, depth, lit_color, lit_strength, 0.0, false)
}
