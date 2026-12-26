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
