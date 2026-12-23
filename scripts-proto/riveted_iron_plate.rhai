// Prototype: Cast-iron coffered wall lining plate (SM_NIND_Hall_LiningPlate) in Gen3D Rhai!
// Runs on UNMODIFIED gen3d main (ecc4b4c) via:
//   GEN3D_SCRIPTS=scripts-proto ./target/release/gen3d make riveted_iron_plate spec.json --out plate.glb
// Units: mm. Exact Hall plate frame: X in [-598.5, +598.5], Y in [0, +164.3] (inward +Y), Z in [1.5, 1198.5].
// Demonstrates what today's gen3d engine ALREADY achieves for the hardest piece in the family (4 deep R=112mm
// rounded pockets via single-skin tray loft, scalloped cross ribs curving to half height, crossing grout boss +
// square-drive plug, 4 circular corner bosses + M36 bolts, 16 M30 perimeter hex bolts + washers) AND exposes
// the small engine gaps documented in docs/briefs/riveted_iron_lining.md!

import "_lib" as lib;

fn help() {
    #{
        makes: "a bolted coffered cast-iron bunker lining plate (1200/950/850/600/450 x 1200 mm) with deep rounded pockets, scalloped cross ribs, grout plug and M30/M36 bolts",
        units: "mm; back face on y = 0, interior relief along +y, bottom on z = 0, centred in x",
        fields: #{
            width: "plate width in mm (450 to 1200, default 1200; >= 1050 gets 4 pockets, < 1050 gets 2)",
            height: "plate height in mm (default 1200)",
            depth: "flange depth in mm (default 120; use 114 for 150 mm Front arrivals slim plate)",
            slim: "boolean: true reduces bolt height so total depth stays <= 150 mm (default false)"
        },
        example: #{ width: 1200, height: 1200, depth: 120, slim: false },
        places: []
    }
}

// Sample a closed CCW rounded rectangle centred at (0, 0), 4 corners x (c_segs + 1) points
fn rounded_rect_pts(hx, hz, rad, c_segs) {
    let corners = [
        [ hx - rad,  hz - rad, 0.0,           PI() * 0.5 ],
        [-hx + rad,  hz - rad, PI() * 0.5,    PI()       ],
        [-hx + rad, -hz + rad, PI(),          PI() * 1.5 ],
        [ hx - rad, -hz + rad, PI() * 1.5,    PI() * 2.0 ]
    ];
    let pts = [];
    for c in corners {
        let cx = c[0]; let cz = c[1]; let a0 = c[2]; let a1 = c[3];
        for k in 0..(c_segs + 1) {
            let a = a0 + (a1 - a0) * (k.to_float() / c_segs.to_float());
            pts.push([cx + rad * a.cos(), cz + rad * a.sin()]);
        }
    }
    pts
}

// Project rounded-inner vertices radially onto the outer rectangle [-hx_o..hx_o] x [-hz_o..hz_o]
// so outer flange ring & inner pocket rings have exact 1-to-1 vertex correspondence for Part::loft!
fn outer_matched_pts(hx_o, hz_o, inner_pts) {
    let out = [];
    for p in inner_pts {
        let dx = p[0];
        let dz = p[1];
        let ax = if dx.abs() > 1e-6 { dx.abs() } else { 1e-6 };
        let az = if dz.abs() > 1e-6 { dz.abs() } else { 1e-6 };
        let t = lib::lo(hx_o / ax, hz_o / az);
        out.push([dx * t, dz * t]);
    }
    out
}

// 6-sided chamfered hex bolt + circular washer standing on (bx, by, bz) facing +Y!
// (Workaround for missing `sides` parameter on rod()/lathe() in gen-script main.)
fn hex_bolt_plus_y(nm, m, bx, by, bz, shank_r) {
    let wt = lib::hi(4.5, shank_r * 0.34);
    let hh = shank_r * 1.35;
    let hr = shank_r * 1.72;
    let wr = shank_r * 2.15;
    // Washer (lathe along +Y)
    let washer = lathe(
        `${nm}_w`, m, [bx, by, bz], [0.0, 1.0, 0.0],
        [[0.0, -1.5], [wr, -1.5], [wr, wt], [0.0, wt]]
    );
    // 6-point hex head built along +Z via loft, then turned -90 deg about X so +Z -> +Y!
    let h0 = []; let h1 = [];
    for k in 0..6 {
        let a = PI() * (k.to_float() / 3.0);
        h0.push([hr * a.cos(), hr * a.sin()]);
        h1.push([hr * 0.86 * a.cos(), hr * 0.86 * a.sin()]);
    }
    let ch = hh * 0.16;
    let head_z = loft(`${nm}_h`, m, [
        [h0, wt - 1.0],
        [h0, wt + hh - ch],
        [h1, wt + hh]
    ]);
    let head = head_z.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0).moved([bx, by, bz]);
    [washer, head]
}

// Sculpted scalloped cross rib: thick & full flange height at outer flange, curving down to HALF height at crossing!
// Built along Z via loft (every slice is a convex drafted & filleted arch section), then rotated onto the plate!
fn scalloped_rib(nm, m, span_half, t_skin, y_edge, y_mid, vertical, zc) {
    let n_st = 14;
    let rings = [];
    for k in 0..(n_st + 1) {
        let u = -1.0 + 2.0 * (k.to_float() / n_st.to_float());
        let au = u.abs();
        let sc = span_half * u;
        let y_top = y_mid + (y_edge - y_mid) * (au ** 2.2);
        let flare = au ** 4.0;
        let hw_top = 12.5 + 23.5 * flare;
        let hw_mid = hw_top + 9.5 + 11.5 * flare;
        let hw_bot = hw_top + 24.5 + 24.0 * flare;
        let y_fil = t_skin + 18.5;
        let y_base = t_skin - 3.0; // embed 3 mm inside skin for clean Manifold CSG union!
        // Strictly convex CCW cross-section in XY plane (X = rib half-width, Y = outward relief depth)
        let sec = [
            [-hw_bot, y_base],
            [ hw_bot, y_base],
            [ hw_mid, y_fil],
            [ hw_top, y_top - 4.5],
            [ hw_top * 0.35, y_top],
            [-hw_top * 0.35, y_top],
            [-hw_top, y_top - 4.5],
            [-hw_mid, y_fil]
        ];
        rings.push([sec, sc]);
    }
    let rib_z = loft(nm, m, rings);
    if vertical {
        // Already runs along Z with relief in +Y -> shift Z up by zc!
        rib_z.moved([0.0, 0.0, zc])
    } else {
        // Turn 90 deg about Y so spine Z -> X, relief stays in +Y -> shift Z up by zc!
        rib_z.turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0).moved([0.0, 0.0, zc])
    }
}

fn make(s) {
    lib::only(s, ["width", "height", "depth", "slim"]);
    let w = lib::within("width", lib::or(s, "width", 1200.0), 400.0, 1400.0);
    let h = lib::within("height", lib::or(s, "height", 1200.0), 600.0, 1400.0);
    let slim = lib::or(s, "slim", false);
    let d_fl = lib::within("depth", lib::or(s, "depth", if slim { 114.0 } else { 120.0 }), 80.0, 160.0);

    let m_ox = mat("M_NIND_HallKit_OxbloodCast", [0.072, 0.010, 0.009], 0.14, 0.58);
    let m_iron = mat("M_NIND_HallKit_BareIron", [0.038, 0.040, 0.044], 0.88, 0.45);

    let hw = w * 0.5 - 1.5;
    let hh = h * 0.5 - 1.5;
    let zc = h * 0.5;
    let t_skin = 9.0;
    let w_fl = if w < 550.0 { 84.0 } else { 92.0 };
    let bolt_r = if slim { 12.5 } else { 15.0 };
    let boss_h = if slim { 7.0 } else { 13.0 };
    let corner_bolt_r = if slim { 13.0 } else { 18.5 };

    let in_x = hw - w_fl;
    let in_z = hh - w_fl;
    let r_cor = lib::lo(112.0, lib::lo(in_x * 0.72, in_z * 0.76));

    // 1. Deep coffered cast-iron tray body via ONE closed watertight Part::loft ("up, over and down inside"!)
    //    Built with depth along +Z, then turned -90 deg about X so back lies on Y=0 and relief faces +Y!
    let c_segs = 5;
    let r_front = rounded_rect_pts(in_x, in_z, r_cor, c_segs);
    let r_outer = outer_matched_pts(hw, hh, r_front);
    let r_lip   = rounded_rect_pts(in_x - 5.0,  in_z - 5.0,  lib::hi(10.0, r_cor - 5.0),  c_segs);
    let r_mid   = rounded_rect_pts(in_x - 20.0, in_z - 20.0, lib::hi(10.0, r_cor - 16.0), c_segs);
    let r_bot   = rounded_rect_pts(in_x - 44.0, in_z - 44.0, lib::hi(10.0, r_cor - 32.0), c_segs);

    let coffer_z = loft("plate_coffer", m_ox, [
        [r_outer, 0.0],
        [r_outer, d_fl],
        [r_front, d_fl],
        [r_lip,   d_fl - 7.0],
        [r_mid,   t_skin + 26.0],
        [r_bot,   t_skin]
    ]);
    let coffer = coffer_z.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0).moved([0.0, 0.0, zc]);

    let m = model();
    m.add(coffer);

    // 2. Sculpted scalloped ribs curving down to HALF height at the crossing (0, zc)!
    let y_rib_edge = d_fl - 1.5;
    let y_rib_mid = t_skin + (d_fl - t_skin) * 0.48;
    m.add(scalloped_rib("rib_horiz", m_ox, in_x + 6.0, t_skin, y_rib_edge, y_rib_mid, false, zc));
    if w >= 1050.0 {
        m.add(scalloped_rib("rib_vert", m_ox, in_z + 6.0, t_skin, y_rib_edge, y_rib_mid, true, zc));
    }

    // 3. Central cast grout boss (oxblood) + threaded iron collar, cap & 24 mm square-drive plug (bare iron)!
    let hub_h = (y_rib_mid - t_skin) + 11.0;
    let hub_r0 = if w >= 600.0 { 56.0 } else { 46.0 };
    let hub_r1 = if w >= 600.0 { 42.0 } else { 36.0 };
    m.add(lathe("grout_boss", m_ox, [0.0, t_skin - 3.0, zc], [0.0, 1.0, 0.0], [
        [0.0, 0.0], [hub_r0, 0.0], [hub_r1, hub_h + 3.0], [0.0, hub_h + 3.0]
    ]));
    let y_plug = t_skin + hub_h;
    m.add(lathe("grout_collar", m_iron, [0.0, y_plug - 1.0, zc], [0.0, 1.0, 0.0], [
        [25.0, 0.0], [38.0, 0.0], [38.0, 9.5], [25.0, 9.5]
    ]));
    m.add(lathe("grout_cap", m_iron, [0.0, y_plug - 2.0, zc], [0.0, 1.0, 0.0], [
        [0.0, 0.0], [24.0, 0.0], [24.0, 11.0], [0.0, 11.0]
    ]));
    let sq_z = slab("grout_drive", m_iron, 24.0, 24.0, 17.0, 2.0, 1.5);
    m.add(sq_z.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0).moved([0.0, y_plug + 7.0, zc]));

    // 4. Four circular corner bosses (oxblood) + oversized M36 corner hex bolts (bare iron)!
    let bx_off = hw - (if w < 550.0 { 72.0 } else { 80.5 });
    let bz_off = hh - 80.5;
    let boss_r = if w < 550.0 { 44.0 } else { 56.0 };
    let ci = 0;
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            let bx = sx * bx_off;
            let bz = zc + sz * bz_off;
            m.add(lathe(`cboss_${ci}`, m_ox, [bx, d_fl - 3.0, bz], [0.0, 1.0, 0.0], [
                [0.0, 0.0], [boss_r, 0.0], [boss_r * 0.88, boss_h + 3.0], [0.0, boss_h + 3.0]
            ]));
            m.add(hex_bolt_plus_y(`cbolt_${ci}`, m_iron, bx, d_fl + boss_h, bz, corner_bolt_r));
            ci += 1;
        }
    }

    // 5. Big M30 perimeter hex bolts + washers every 200 mm around all 4 flanges!
    let x_bolts = if w >= 1100.0 { [-300.0, -100.0, 100.0, 300.0] } else if w >= 800.0 { [-140.0, 140.0] } else { [0.0] };
    let bi = 0;
    for bx in x_bolts {
        m.add(hex_bolt_plus_y(`bt_${bi}`, m_iron, bx, d_fl, zc + hh - w_fl * 0.5, bolt_r));
        m.add(hex_bolt_plus_y(`bb_${bi}`, m_iron, bx, d_fl, zc - hh + w_fl * 0.5, bolt_r));
        bi += 1;
    }
    let z_bolts = [-300.0, -100.0, 100.0, 300.0];
    let si = 0;
    for dz in z_bolts {
        m.add(hex_bolt_plus_y(`br_${si}`, m_iron,  (hw - w_fl * 0.5), d_fl, zc + dz, bolt_r));
        m.add(hex_bolt_plus_y(`bl_${si}`, m_iron, -(hw - w_fl * 0.5), d_fl, zc + dz, bolt_r));
        si += 1;
    }

    m.site("back", [0.0, -1.0, 0.0], [0.0, 0.0, zc], [w, h]);
    m.site("front", [0.0, 1.0, 0.0], [0.0, d_fl, zc], [w, h]);
    m.report("target_asset", "SM_NIND_Hall_LiningPlate");
    m
}
