// Universal symmetric structural rail / ladder / machinery-skid / rover-spine / timber wagon underframe
// (Object 2, System 1 of 4; D-10, D-11, D-14, D-15, D-47).
// Orientation: +Y front, -Y rear, ±X symmetric rails centered at X = ±gauge/2, +Z up.
// Lowest resting surface sits at Z = 0.0 (`base` Site).
// Collision separation: left/right rails use `m_frame` and remain disjoint across X = 0 while
// dropped-belly sub-rails remain disjoint on `m_cradle` across X = 0 and crossmembers, gussets,
// outriggers, straps, and endplates use `m_hw` / `m_cradle` so rigid CSG merges cleanly
// (`not_merged: []`) and `gen3d.collision/1` wraps tight per-rail boxes.
import "_works" as n;

fn help() {
    #{ role: "sub_assembly",
       makes: "a universal symmetric structural rail frame (ladder chassis, industrial I-girder skid, sci-fi rover spine, or timber wagon underframe) with filleted structural_section rails, S-bend front planform taper, twist-free kick-up or 2-level dropped-belly sub-frames, validated coined web lightening holes and CNC pockets, flush-coped/bolted/riveted crossmembers, lateral outriggers/floor anchor tabs/K-trusses, and 2D-backed canonical Port/Site contracts",
       fits: #{ kind: "structural_frame", min: [560, 1600, 90], max: [2200, 7600, 620], styles: ["civil", "industrial", "sci-fi", "frontier"], ports: ["front_mount", "rear_mount", "axle_front", "axle_rear", "outrigger_l_0", "outrigger_r_0"] },
       units: "mm",
       fields: #{
           length: "longitudinal rail span along Y in mm, 1600..7200 (4200)",
           gauge: "center-to-center mid/rear rail spacing along X in mm, 560..1600 (860)",
           rail_h: "rail section height in mm, 90..260 (140)",
           rail_w: "rail section width in mm, 45..130 (65)",
           wall_t: "web/flange wall thickness in mm, 4..16 (10 for i_girder, 6 otherwise)",
           section: "rail cross-section: lipped_channel, c_channel, i_girder, box_tube, or timber_beam (lipped_channel)",
           profile: "elevation profile: flat, kickup_rear, double_kickup, or dropped_belly (double_kickup)",
           kickup_h: "kick-up or belly-drop offset in mm, 0..220 (0 for flat, 95 otherwise)",
           front_taper: "planform front-bay inward waisting ratio 0.0..0.30 (0.22 for lipped_channel double_kickup when L>=2800 and front clearance>=280, else 0.0)",
           crossmembers: "cross-bracing style: gusseted_channel, tubular_k, x_brace, or bolstered_timber (auto per section)",
           cradle: "true to add stamped U-cradle, recessed sump pan, or lower belly payload sub-frame (auto)",
           front_end: "front interface: bumper_horns, splice_plate, shackle_lugs, or a_tongue (bumper_horns)",
           rear_end: "rear interface: bumper_horns, splice_plate, or shackle_lugs (bumper_horns)",
           outriggers: "lateral bracket type: none, body_perch, side_flange, anchor_tabs, or stake_pockets (body_perch)",
           outrigger_pairs: "symmetric outrigger pairs along rails, 0..4 (0 for none, 2 otherwise)",
           web_holes: "coined lightening holes per straight mid-rail bay, 0..8 (4 for lipped_channel/box_tube, 0 otherwise; refused on timber_beam)",
           web_pockets: "true to mill CNC rectangular weight-relief pockets (box_tube) or stamp kick-up stiffening embosses (lipped_channel); refused on timber_beam (auto: box_tube)",
           fastener_m: "ISO metric fastener size M: 8, 10, 12, or 16 (10)",
           material_kind: "primary material: ecoat_steel, oxide_steel, anodized_alloy, or oiled_timber (auto per section)",
           paint: "optional primary paint override from _works palette",
           trim: "optional hardware/fastener paint override"
       },
       places: #{
           front_mount: "front flange (2D backed) or clevis port facing +Y",
           rear_mount: "rear flange (2D backed) or clevis port facing -Y",
           axle_front: "front axle/bogie saddle flange port facing -Z",
           axle_rear: "rear axle/bogie saddle flange port facing -Z",
           deck_front: "supported front upper deck site facing +Z",
           deck_mid: "supported mid upper deck site facing +Z",
           deck_rear: "supported rear upper deck site facing +Z",
           belly_bay: "dropped cradle / sump pan / belly sub-frame floor site facing +Z (when cradle or dropped_belly)",
           rail_web_l: "clear left outer rail web site facing -X",
           rail_web_r: "clear right outer rail web site facing +X",
           base: "resting contact plane site at Z = 0 facing -Z"
       },
       example: #{ length: 3900, gauge: 920, rail_h: 145, rail_w: 68, section: "lipped_channel", profile: "double_kickup", kickup_h: 105, front_taper: 0.22, crossmembers: "tubular_k", cradle: true, front_end: "bumper_horns", rear_end: "bumper_horns", outriggers: "body_perch", outrigger_pairs: 2, web_holes: 5, web_pockets: true, fastener_m: 10, material_kind: "ecoat_steel" } }
}

// ---- Geometry & validation helpers

fn chamfer_rect_2d(hx, hy, c) {
    let cc = n::lo(c, n::lo(hx, hy) * 0.42);
    [
        [hx - cc, -hy], [hx, -hy + cc],
        [hx, hy - cc], [hx - cc, hy],
        [-hx + cc, hy], [-hx, hy - cc],
        [-hx, -hy + cc], [-hx + cc, -hy]
    ]
}

fn pill_2d(hl, hh, segs) {
    let r = n::lo(hh, hl * 0.85);
    let sx = hl - r;
    let pts = [];
    for k in 0..(segs + 1) {
        let a = -PI() * 0.5 + PI() * k.to_float() / segs.to_float();
        pts.push([sx + r * a.cos(), r * a.sin()]);
    }
    for k in 0..(segs + 1) {
        let a = PI() * 0.5 + PI() * k.to_float() / segs.to_float();
        pts.push([-sx + r * a.cos(), r * a.sin()]);
    }
    pts
}

fn is_valid_m(mv) {
    for a in [8.0, 10.0, 12.0, 16.0] {
        if (mv - a).abs() < 0.01 { return true; }
    }
    false
}

fn clamp_v(v, lo, hi) {
    if v < lo { lo } else if v > hi { hi } else { v }
}

fn seg_len(a, b) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dz = b[2] - a[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

// Compute safe per-corner fillet radii so adjacent tangents never overlap on any valid sweep length.
fn safe_fillet_radii(wp, desired_r) {
    let cnt = wp.len();
    if cnt <= 2 { return []; }
    let rad = [];
    for i in 1..(cnt - 1) {
        let a = wp[i - 1];
        let b = wp[i];
        let c = wp[i + 1];
        let l0 = seg_len(a, b);
        let l1 = seg_len(b, c);
        if l0 < 1e-4 || l1 < 1e-4 {
            rad.push(0.0);
            continue;
        }
        let u0 = [(b[0] - a[0]) / l0, (b[1] - a[1]) / l0, (b[2] - a[2]) / l0];
        let u1 = [(c[0] - b[0]) / l1, (c[1] - b[1]) / l1, (c[2] - b[2]) / l1];
        let d = clamp_v(u0[0] * u1[0] + u0[1] * u1[1] + u0[2] * u1[2], -0.9999, 0.9999);
        let turn = d.acos();
        if turn < 0.02 {
            rad.push(0.0);
            continue;
        }
        let half_t = (turn * 0.5).tan();
        let max_tan = 0.36 * n::lo(l0, l1);
        let r_cap = max_tan / half_t;
        rad.push(n::lo(desired_r, r_cap));
    }
    rad
}

// Exact 3D polyline query returning [x_at_y, z_at_y] along a Y-monotonic filleted rail path.
fn rail_xz_at(path, y) {
    if y <= path[0][1] { return [path[0][0], path[0][2]]; }
    let last = path.len() - 1;
    if y >= path[last][1] { return [path[last][0], path[last][2]]; }
    for i in 0..last {
        let a = path[i];
        let b = path[i + 1];
        if y >= a[1] && y <= b[1] {
            let dy = b[1] - a[1];
            if dy < 1e-6 { return [a[0], a[2]]; }
            let t = (y - a[1]) / dy;
            return [a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t];
        }
    }
    [path[last][0], path[last][2]]
}

// Build [wp, rad, bay_y0, bay_y1] for the right rail (+X), including optional front planform S-bend taper.
// For `dropped_belly`, the main upper rail stays straight at Z = kickup_h while the 45°-swept lower
// belly sub-frame rails are constructed separately on `m_cradle` (disjoint across X = 0).
fn build_rail_waypoints(L, x_r, profile, kickup_h, rail_h, rail_w, front_taper) {
    let hy = L * 0.5;
    let x_f = x_r * (1.0 - front_taper);
    let has_taper = front_taper > 0.001;
    let br = n::lo(n::hi(n::hi(rail_h, rail_w) * 1.15, 95.0), n::lo(L * 0.07, 290.0));

    if profile == "flat" || kickup_h <= 1.0 || profile == "dropped_belly" {
        let z0 = if profile == "dropped_belly" { kickup_h } else { 0.0 };
        if !has_taper {
            return #{
                wp: [[x_r, -hy, z0], [x_r, hy, z0]],
                rad: [],
                bay_y0: -hy * 0.36,
                bay_y1: hy * 0.36
            };
        }
        let yt0 = hy * 0.14;
        let yt1 = hy * 0.46;
        let wp = [
            [x_r, -hy, z0],
            [x_r, yt0, z0],
            [x_f, yt1, z0],
            [x_f, hy, z0]
        ];
        let rad = safe_fillet_radii(wp, br);
        return #{
            wp: wp,
            rad: rad,
            bay_y0: -hy * 0.48,
            bay_y1: yt0 - 45.0
        };
    }

    if profile == "kickup_rear" {
        let y_r0 = -hy * 0.42;
        let y_r1 = -hy * 0.14;
        let wp = if has_taper {
            [
                [x_r, -hy, kickup_h],
                [x_r, y_r0, kickup_h],
                [x_r, y_r1, 0.0],
                [x_r, hy * 0.14, 0.0],
                [x_f, hy * 0.46, 0.0],
                [x_f, hy, 0.0]
            ]
        } else {
            [
                [x_r, -hy, kickup_h],
                [x_r, y_r0, kickup_h],
                [x_r, y_r1, 0.0],
                [x_r, hy, 0.0]
            ]
        };
        let rad = safe_fillet_radii(wp, br);
        return #{
            wp: wp,
            rad: rad,
            bay_y0: y_r1 + 55.0,
            bay_y1: if has_taper { hy * 0.14 - 45.0 } else { hy * 0.42 }
        };
    }

    // double_kickup: smooth arches over rear and front axles, optional S-bend waisting into front bay
    let y_r_top0 = -hy * 0.80;
    let y_r_top1 = -hy * 0.54;
    let y_r_bot  = -hy * 0.32;
    let y_f_bot  = if has_taper { hy * 0.14 } else { hy * 0.32 };
    let y_f_top0 = if has_taper { hy * 0.48 } else { hy * 0.52 };
    let y_f_top1 = hy * 0.80;
    let wp = [
        [x_r, -hy, kickup_h * 0.42],
        [x_r, y_r_top0, kickup_h],
        [x_r, y_r_top1, kickup_h],
        [x_r, y_r_bot, 0.0],
        [x_r, y_f_bot, 0.0],
        [x_f, y_f_top0, kickup_h],
        [x_f, y_f_top1, kickup_h],
        [x_f, hy, kickup_h * 0.48]
    ];
    let rad = safe_fillet_radii(wp, br);
    #{
        wp: wp,
        rad: rad,
        bay_y0: y_r_bot + 62.0,
        bay_y1: y_f_bot - 58.0
    }
}

// Sleek machined bezel collar for box_tube (1.8 mm low chamfer) or stamped coined lip for sheet channels.
fn coined_collar(nm, m, pos, axis, hole_d, wall_t, is_machined, dl) {
    let r_in = hole_d * 0.5 + 0.45;
    let r_lip = r_in + (if is_machined { n::hi(3.5, n::lo(6.5, hole_d * 0.11)) } else { n::hi(4.5, n::lo(9.5, hole_d * 0.15)) });
    let lip_h = if is_machined { 1.8 } else { n::hi(2.8, n::lo(6.5, wall_t * 0.72)) };
    let sides = if dl >= 2 { 24 } else { 14 };
    if is_machined {
        lathe(nm, m, pos, axis, [
            [r_in, -wall_t * 0.30],
            [r_lip, -wall_t * 0.30],
            [r_lip, 0.7],
            [r_in + 1.8, lip_h],
            [r_in, lip_h]
        ], sides)
    } else {
        lathe(nm, m, pos, axis, [
            [r_in, -wall_t * 0.35],
            [r_lip, -wall_t * 0.35],
            [r_lip, 1.4],
            [r_in + 3.0, lip_h],
            [r_in, lip_h]
        ], sides)
    }
}

// Forged twin-ear clevis jaw oriented along `dir_y` (+1 front, -1 rear) with vertical through-pin
// sized cleanly for `carriage_lantern` bail_eye (`size: 48`, inner gap `24 mm`, pin `Ø10 mm`).
fn clevis_jaw(nm, m_body, m_pin, origin, dir_y, tall_pin, dl) {
    let sy = if dir_y >= 0.0 { 1.0 } else { -1.0 };
    let gap = if tall_pin { 28.0 } else { 24.0 };
    let ear_t = if tall_pin { 15.0 } else { 12.0 };
    let ear_l = if tall_pin { 86.0 } else { 60.0 };
    let ear_h = if tall_pin { 62.0 } else { 44.0 };
    let pin_y_local = if tall_pin { 56.0 } else { 38.0 };
    let total_w = gap + 2.0 * ear_t;
    let raw = [];
    raw.push(extrude_beveled(`${nm}_heel`, m_body, chamfer_rect_2d(total_w * 0.5, 18.0, 4.0), ear_h, 2.0)
        .moved([0.0, 2.0, -ear_h * 0.5]));
    let cheek_poly = [
        [0.0, -ear_h * 0.5],
        [ear_l - ear_h * 0.45, -ear_h * 0.5],
        [ear_l, -ear_h * 0.22],
        [ear_l, ear_h * 0.22],
        [ear_l - ear_h * 0.45, ear_h * 0.5],
        [0.0, ear_h * 0.5]
    ];
    for sx in [-1.0, 1.0] {
        let x0 = if sx > 0.0 { gap * 0.5 } else { -(gap * 0.5 + ear_t) };
        let ck = extrude_beveled(`${nm}_cheek_${if sx > 0.0 { "r" } else { "l" }}`, m_body, cheek_poly, ear_t, 1.8)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
            .moved([x0 + ear_t, 2.0, 0.0]);
        raw.push(ck);
    }
    let p_sides = if dl >= 2 { 16 } else { 10 };
    let z_bot = if tall_pin { -(ear_h * 0.5 + 52.0) } else { -(ear_h * 0.5 + 14.0) };
    let z_top = if tall_pin { ear_h * 0.5 + 48.0 } else { ear_h * 0.5 + 12.0 };
    let pin_r = if tall_pin { 8.0 } else { 5.6 };
    raw.push(rod(`${nm}_pin`, m_pin, [0.0, pin_y_local, z_bot], [0.0, pin_y_local, z_top], pin_r, p_sides));
    raw.push(rod(`${nm}_pin_hd`, m_pin, [0.0, pin_y_local, z_top - 6.0], [0.0, pin_y_local, z_top + 14.0], pin_r * 2.0, 6));
    if tall_pin {
        raw.push(rod(`${nm}_pin_collar`, m_pin, [0.0, pin_y_local, ear_h * 0.5 + 1.0], [0.0, pin_y_local, ear_h * 0.5 + 10.0], pin_r * 1.9, 12));
        raw.push(rod(`${nm}_pin_bot`, m_pin, [0.0, pin_y_local, z_bot - 5.0], [0.0, pin_y_local, z_bot + 5.0], pin_r * 1.5, 10));
    }

    let ps = [];
    for p in raw {
        let q = if sy < 0.0 { p.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 180.0) } else { p };
        ps.push(q.moved(origin));
    }
    #{ parts: ps, pin_pos: [origin[0], origin[1] + sy * pin_y_local, origin[2]] }
}

// Heavy rounded twin-ear forged lifting/towing clevis lug on an I-girder corner end-bolster plate.
fn rail_end_clevis(nm, m_body, m_pin, pos, dir_y, ear_h, reach, dl) {
    let sy = if dir_y >= 0.0 { 1.0 } else { -1.0 };
    let gap = 38.0;
    let et = 17.0;
    let r_tip = ear_h * 0.44;
    let xc_tip = reach - r_tip;
    let cheek_poly = [[0.0, -r_tip]];
    let arc_n = if dl >= 2 { 8 } else { 5 };
    for k in 0..(arc_n + 1) {
        let a = -PI() * 0.5 + PI() * k.to_float() / arc_n.to_float();
        cheek_poly.push([xc_tip + r_tip * a.cos(), r_tip * a.sin()]);
    }
    cheek_poly.push([0.0, r_tip]);
    let ps = [];
    for sx in [-1.0, 1.0] {
        let cx = if sy > 0.0 {
            if sx > 0.0 { pos[0] + gap * 0.5 + et } else { pos[0] - gap * 0.5 }
        } else {
            if sx > 0.0 { pos[0] + gap * 0.5 } else { pos[0] - gap * 0.5 - et }
        };
        let ck = extrude_beveled(`${nm}_ck_${sx.round().to_int()}`, m_body, cheek_poly, et, 2.2)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], if sy > 0.0 { 90.0 } else { -90.0 })
            .moved([cx, pos[1] - sy * 5.0, pos[2]]);
        ps.push(ck);
    }
    let pin_y = pos[1] + sy * xc_tip;
    let psides = if dl >= 2 { 18 } else { 12 };
    let pin_x0 = pos[0] - (gap * 0.5 + et + 20.0);
    let pin_x1 = pos[0] + (gap * 0.5 + et + 20.0);
    ps.push(rod(`${nm}_pin`, m_pin, [pin_x0, pin_y, pos[2]], [pin_x1, pin_y, pos[2]], 14.0, psides));
    ps.push(rod(`${nm}_pin_hd`, m_pin, [pin_x1 - 5.0, pin_y, pos[2]], [pin_x1 + 12.0, pin_y, pos[2]], 21.0, 6));
    ps.push(rod(`${nm}_cotter`, m_pin, [pin_x0 + 6.0, pin_y, pos[2] - 24.0], [pin_x0 + 6.0, pin_y, pos[2] + 24.0], 3.4, 6));
    ps
}

fn push_p(buf, item) {
    if type_of(item) == "array" {
        for q in item {
            if type_of(q) == "array" {
                for r in q { buf.push(r); }
            } else {
                buf.push(q);
            }
        }
    } else {
        buf.push(item);
    }
    buf
}

fn make(s) {
    n::fields(s, [
        "length", "gauge", "rail_h", "rail_w", "wall_t",
        "section", "profile", "kickup_h", "front_taper",
        "crossmembers", "cradle",
        "front_end", "rear_end",
        "outriggers", "outrigger_pairs",
        "web_holes", "web_pockets", "fastener_m",
        "material_kind", "paint", "trim"
    ]);

    // ---- 1. Parameter parsing & strict physical refusals
    let L = n::opt(s, "length", 4200.0);
    let gauge = n::opt(s, "gauge", 860.0);
    let rail_h = n::opt(s, "rail_h", 140.0);
    let rail_w = n::opt(s, "rail_w", 65.0);
    if L < 1600.0 || L > 7200.0 { throw `structural_frame: length must be 1600..7200 mm (got ${L})`; }
    if gauge < 560.0 || gauge > 1600.0 { throw `structural_frame: gauge must be 560..1600 mm (got ${gauge})`; }
    if rail_h < 90.0 || rail_h > 260.0 { throw `structural_frame: rail_h must be 90..260 mm (got ${rail_h})`; }
    if rail_w < 45.0 || rail_w > 130.0 { throw `structural_frame: rail_w must be 45..130 mm (got ${rail_w})`; }
    if gauge - rail_w < 340.0 {
        throw `structural_frame: inner bay gap (${gauge - rail_w} mm) is too narrow (< 340 mm) for crossmembers/gussets`;
    }

    let section = n::opt(s, "section", "lipped_channel");
    if !["lipped_channel", "c_channel", "i_girder", "box_tube", "timber_beam"].contains(section) {
        throw `structural_frame: unknown section '${section}'; expected lipped_channel, c_channel, i_girder, box_tube, or timber_beam`;
    }

    let def_wt = if section == "i_girder" { 10.0 } else { 6.0 };
    let wall_t = n::opt(s, "wall_t", def_wt);
    if wall_t < 4.0 || wall_t > 16.0 { throw `structural_frame: wall_t must be 4..16 mm (got ${wall_t})`; }

    let profile = n::opt(s, "profile", "double_kickup");
    if !["flat", "kickup_rear", "double_kickup", "dropped_belly"].contains(profile) {
        throw `structural_frame: unknown profile '${profile}'; expected flat, kickup_rear, double_kickup, or dropped_belly`;
    }

    let def_kh = if profile == "flat" { 0.0 } else { 95.0 };
    let kickup_h = n::opt(s, "kickup_h", def_kh);
    if kickup_h < 0.0 || kickup_h > 220.0 { throw `structural_frame: kickup_h must be 0..220 mm (got ${kickup_h})`; }
    if profile == "flat" && kickup_h > 0.01 {
        throw `structural_frame: kickup_h must be 0 when profile is 'flat' (got ${kickup_h})`;
    }

    let def_taper = if section == "lipped_channel" && profile == "double_kickup" && L >= 2800.0 && gauge * 0.78 - rail_w >= 280.0 {
        0.22
    } else {
        0.0
    };
    let front_taper = n::opt(s, "front_taper", def_taper);
    if front_taper < 0.0 || front_taper > 0.30 {
        throw `structural_frame: front_taper must be 0.0..0.30 (got ${front_taper})`;
    }
    if front_taper > 0.001 && L < 2200.0 {
        throw `structural_frame: front_taper (${front_taper}) requires length >= 2200 mm (got ${L})`;
    }
    if front_taper > 0.001 && gauge * (1.0 - front_taper) - rail_w < 260.0 {
        throw `structural_frame: front_taper (${front_taper}) leaves front bay gap ${gauge * (1.0 - front_taper) - rail_w} mm (< 260 mm)`;
    }

    let def_xm = if section == "lipped_channel" {
        "tubular_k"
    } else if section == "box_tube" {
        "x_brace"
    } else if section == "timber_beam" {
        "bolstered_timber"
    } else {
        "gusseted_channel"
    };
    let crossmembers = n::opt(s, "crossmembers", def_xm);
    if !["gusseted_channel", "tubular_k", "x_brace", "bolstered_timber"].contains(crossmembers) {
        throw `structural_frame: unknown crossmembers '${crossmembers}'`;
    }

    let cradle = if s.contains("cradle") && s.cradle != () {
        s.cradle
    } else {
        crossmembers == "tubular_k" || crossmembers == "gusseted_channel" || profile == "dropped_belly"
    };

    let front_end = n::opt(s, "front_end", "bumper_horns");
    let rear_end = n::opt(s, "rear_end", "bumper_horns");
    if !["bumper_horns", "splice_plate", "shackle_lugs", "a_tongue"].contains(front_end) {
        throw `structural_frame: unknown front_end '${front_end}'`;
    }
    if rear_end == "a_tongue" {
        throw `structural_frame: front_end-only 'a_tongue' is refused on rear_end`;
    }
    if !["bumper_horns", "splice_plate", "shackle_lugs"].contains(rear_end) {
        throw `structural_frame: unknown rear_end '${rear_end}'`;
    }

    let outriggers = n::opt(s, "outriggers", "body_perch");
    if !["none", "body_perch", "side_flange", "anchor_tabs", "stake_pockets"].contains(outriggers) {
        throw `structural_frame: unknown outriggers '${outriggers}'`;
    }
    let def_op = if outriggers == "none" { 0.0 } else { 2.0 };
    let outrigger_pairs = n::opt(s, "outrigger_pairs", def_op).round().to_int();
    if outrigger_pairs < 0 || outrigger_pairs > 4 {
        throw `structural_frame: outrigger_pairs must be 0..4 (got ${outrigger_pairs})`;
    }
    if outriggers == "none" && outrigger_pairs != 0 {
        throw `structural_frame: outrigger_pairs must be 0 when outriggers is 'none' (got ${outrigger_pairs})`;
    }
    if outriggers != "none" && outrigger_pairs == 0 {
        throw `structural_frame: outrigger_pairs must be >= 1 when outriggers is '${outriggers}'`;
    }

    let def_wh = if section == "lipped_channel" || section == "box_tube" { 4.0 } else { 0.0 };
    let web_holes = n::opt(s, "web_holes", def_wh).round().to_int();
    if web_holes < 0 || web_holes > 8 {
        throw `structural_frame: web_holes must be 0..8 (got ${web_holes})`;
    }
    if section == "timber_beam" && web_holes > 0 {
        throw `structural_frame: web_holes (${web_holes}) are refused on solid 'timber_beam' rails`;
    }

    let web_pockets = if s.contains("web_pockets") && s.web_pockets != () {
        s.web_pockets
    } else {
        section == "box_tube"
    };
    if section == "timber_beam" && web_pockets {
        throw `structural_frame: web_pockets are refused on solid 'timber_beam' rails`;
    }

    let fastener_m = n::opt(s, "fastener_m", 10.0);
    if !is_valid_m(fastener_m) {
        throw `structural_frame: fastener_m must be 8, 10, 12, or 16 (got ${fastener_m})`;
    }
    let f_spec = iso_bolt_spec(fastener_m);

    let def_mat = if section == "timber_beam" {
        "oiled_timber"
    } else if section == "box_tube" {
        "anodized_alloy"
    } else if section == "i_girder" {
        "oxide_steel"
    } else {
        "ecoat_steel"
    };
    let mat_kind = n::opt(s, "material_kind", def_mat);
    if !["ecoat_steel", "oxide_steel", "anodized_alloy", "oiled_timber"].contains(mat_kind) {
        throw `structural_frame: unknown material_kind '${mat_kind}'`;
    }

    // ---- 2. Lean <= 5 semantic materials
    let dl = detail_level();
    let m_frame = if s.contains("paint") && s.paint != () {
        n::paint(s.paint)
    } else if mat_kind == "oiled_timber" {
        mat("M_Frame_Timber", [0.16, 0.095, 0.045], 0.0, 0.72, "wood")
    } else if mat_kind == "anodized_alloy" {
        mat("M_Frame_Alloy", [0.36, 0.38, 0.41], 1.0, 0.38, "anodized_aluminum")
    } else if mat_kind == "oxide_steel" {
        mat("M_Frame_Oxide", [0.095, 0.098, 0.105], 1.0, 0.50, "steel")
    } else {
        mat("M_Frame_ECoat", [0.025, 0.027, 0.030], 0.0, 0.38, "painted_sheet_steel")
    };
    let m_hw = if s.contains("trim") && s.trim != () {
        n::paint(s.trim)
    } else if mat_kind == "oiled_timber" {
        mat("M_Frame_Iron", [0.12, 0.124, 0.130], 1.0, 0.55, "forged_steel")
    } else if mat_kind == "anodized_alloy" {
        mat("M_Frame_HW_Alloy", [0.42, 0.44, 0.47], 1.0, 0.35, "anodized_aluminum")
    } else if mat_kind == "oxide_steel" {
        mat("M_Frame_HW_Steel", [0.135, 0.140, 0.148], 1.0, 0.46, "steel")
    } else {
        mat("M_Frame_HW_ECoat", [0.035, 0.038, 0.042], 0.0, 0.36, "painted_sheet_steel")
    };
    let m_cradle = if mat_kind == "oiled_timber" {
        mat("M_Frame_Timber_Deck", [0.135, 0.078, 0.036], 0.0, 0.74, "wood")
    } else if mat_kind == "anodized_alloy" {
        mat("M_Frame_Cradle_Alloy", [0.30, 0.32, 0.35], 1.0, 0.40, "anodized_aluminum")
    } else if mat_kind == "oxide_steel" {
        mat("M_Frame_Cradle", [0.032, 0.034, 0.038], 0.0, 0.72, "painted_sheet_steel")
    } else {
        mat("M_Frame_Cradle", [0.022, 0.024, 0.027], 0.0, 0.42, "painted_sheet_steel")
    };
    // Dark forged wrought iron bolts on oiled_timber frames; bright zinc/titanium elsewhere
    let m_fast = if mat_kind == "oiled_timber" {
        mat("M_Frame_Fast_Iron", [0.14, 0.145, 0.152], 1.0, 0.50, "forged_steel")
    } else if mat_kind == "anodized_alloy" {
        mat("M_Frame_Fast_Ti", [0.74, 0.76, 0.78], 1.0, 0.20, "brushed_steel")
    } else {
        mat("M_Frame_Fast_Zinc", [0.72, 0.74, 0.75], 1.0, 0.24, "galvanized")
    };
    let m_rubber = mat("M_Frame_Isolator", [0.032, 0.033, 0.036], 0.0, 0.86, "rubber");

    // ---- 3. Build swept right rail (+X) via structural_section + fillet_path_3d + tapered_sweep
    let parts_buf = [];
    let hy = L * 0.5;
    let x_r = gauge * 0.5;
    let fl_t = n::hi(wall_t, n::lo(rail_h * 0.14, wall_t * 1.25));
    let lip_h = if section == "lipped_channel" {
        n::hi(fl_t * 1.15, n::lo(rail_h * 0.14, 24.0))
    } else if section == "timber_beam" || section == "box_tube" {
        n::lo(rail_h, rail_w) * (if section == "timber_beam" { 0.07 } else { 0.12 })
    } else {
        0.0
    };
    let sec_kind = if section == "box_tube" || section == "timber_beam" { "box_chamfer" } else { section };
    let f_steps = if dl >= 2 { 3 } else if dl == 1 { 2 } else { 1 };
    let rail_sec = structural_section(sec_kind, [rail_h, rail_w, wall_t, fl_t, lip_h], f_steps);

    let r_plan = build_rail_waypoints(L, x_r, profile, kickup_h, rail_h, rail_w, front_taper);
    let wp = r_plan.wp;
    let rad = r_plan.rad;
    if rad.len() > 0 {
        validate_pipe_bend(wp, rad, n::hi(rail_h, rail_w), 0.0);
    }
    let rail_path = fillet_path_3d(wp, rad, if dl >= 2 { 1.5 } else { 4.0 });
    let rail_r = tapered_sweep("rail", m_frame, rail_sec, rail_sec, rail_path, [0.0, 0.0, 1.0]);

    // Helper returning exact solid web embed X & outer X at any Y coordinate along the filleted path
    let bay_y0 = r_plan.bay_y0;
    let bay_y1 = r_plan.bay_y1;
    let bay_len = n::hi(40.0, bay_y1 - bay_y0);
    let bay_mid_y = 0.5 * (bay_y0 + bay_y1);
    let bay_xz = rail_xz_at(rail_path, bay_mid_y);
    let bay_z = bay_xz[1];
    let clear_web_h = rail_h - 2.0 * fl_t - 4.0;

    // Crossmember longitudinal stations
    let bol_w = n::hi(96.0, rail_w * 1.05);
    let y_front_xm = if section == "timber_beam" {
        hy - n::lo(135.0, L * 0.055) - bol_w * 0.5
    } else if front_end == "bumper_horns" && front_taper > 0.001 {
        hy - n::lo(250.0, L * 0.075)
    } else if section == "i_girder" {
        hy - n::lo(170.0, L * 0.07)
    } else {
        hy * 0.88
    };
    let y_rear_xm = if section == "timber_beam" {
        -hy + n::lo(135.0, L * 0.055) + bol_w * 0.5
    } else if section == "i_girder" {
        -hy + n::lo(170.0, L * 0.07)
    } else {
        -hy * 0.88
    };
    let y_mid_f = if section == "i_girder" {
        n::lo(L * 0.165, y_front_xm - 260.0)
    } else {
        bay_mid_y + n::lo(bay_len * 0.48, L * 0.16)
    };
    let y_mid_r = if section == "i_girder" {
        -y_mid_f
    } else {
        bay_mid_y - n::lo(bay_len * 0.48, L * 0.16)
    };

    // ---- 4. Web lightening holes, CNC weight-relief pockets & wainwright timber relief
    let hole_cutters = [];
    let pocket_cutters = [];
    let collar_parts = [];
    let emboss_parts = [];

    if web_holes > 0 {
        let end_clear = n::hi(28.0, bay_len * 0.06);
        let avail = bay_len - 2.0 * end_clear;
        if avail < 24.0 {
            throw `structural_frame: straight mid-bay (${bay_len} mm) leaves insufficient room for ${web_holes} web_holes`;
        }
        let max_d_aisc = clear_web_h * 0.56;
        let max_d_pitch = if web_holes == 1 {
            avail * 0.80
        } else {
            avail / (1.0 + 1.58 * (web_holes.to_float() - 1.0))
        };
        let hole_d = n::lo(max_d_aisc, max_d_pitch);
        if hole_d < 10.0 {
            throw `structural_frame: ${web_holes} web_holes in bay ${bay_len} mm yield diameter ${hole_d} mm (< 10 mm)`;
        }
        let pitch = if web_holes == 1 { 0.0 } else { (avail - hole_d) / (web_holes.to_float() - 1.0) };
        let holes_yd = [];
        for hi in 0..web_holes {
            let hy_local = if web_holes == 1 {
                0.0
            } else {
                -0.5 * (avail - hole_d) + hi.to_float() * pitch
            };
            holes_yd.push([hy_local, hole_d]);
        }
        validate_web_holes(bay_len, clear_web_h, holes_yd, end_clear);

        let csides = if dl >= 2 { 24 } else { 14 };
        for hi in 0..web_holes {
            let wy = bay_mid_y + holes_yd[hi][0];
            let wxz = rail_xz_at(rail_path, wy);
            hole_cutters.push(rod(`web_cut_${hi}`, m_frame, [wxz[0] - rail_w * 0.65, wy, wxz[1]], [wxz[0] + rail_w * 0.65, wy, wxz[1]], hole_d * 0.5, csides));
            if dl >= 1 && !(section == "box_tube" && web_pockets) {
                let ox = if section == "i_girder" { wxz[0] + wall_t * 0.5 } else { wxz[0] + rail_w * 0.5 };
                let ix = if section == "i_girder" { wxz[0] - wall_t * 0.5 } else { wxz[0] - rail_w * 0.5 };
                collar_parts.push(coined_collar(`web_collar_out_${hi}`, m_hw, [ox, wy, wxz[1]], [1.0, 0.0, 0.0], hole_d, wall_t, section == "box_tube", dl));
                if section == "box_tube" || section == "i_girder" {
                    collar_parts.push(coined_collar(`web_collar_in_${hi}`, m_hw, [ix, wy, wxz[1]], [-1.0, 0.0, 0.0], hole_d, wall_t, section == "box_tube", dl));
                }
            }
        }
    }

    // CNC recessed rectangular weight-relief pockets along box_tube upper rails
    if web_pockets && section == "box_tube" && dl >= 1 {
        let p_depth = rail_w * 0.25;
        let p_h = n::hi(32.0, clear_web_h * 0.72);
        let seg_zones = if profile == "dropped_belly" {
            // Full straight upper rail divided into rear, mid, and front pocket zones
            let z_top = kickup_h;
            let mid_span = n::hi(120.0, hy * 0.58);
            let side_start = hy * 0.34;
            let side_end = hy - 145.0;
            let list = [[ -mid_span, mid_span, z_top, 5 ]];
            if side_end - side_start > 190.0 {
                list.push([side_start, side_end, z_top, 3]);
                list.push([-side_end, -side_start, z_top, 3]);
            }
            list
        } else {
            [[bay_y0 + 20.0, bay_y1 - 20.0, bay_z, n::hi(2.0, web_holes.to_float()).round().to_int()]]
        };
        let pid = 0;
        for sz in seg_zones {
            let y0 = sz[0];
            let y1 = sz[1];
            let z_c = sz[2];
            let cnt = sz[3];
            if y1 - y0 < 120.0 || cnt < 1 { continue; }
            let rib = 16.0;
            let cell_l = (y1 - y0 - rib * (cnt - 1).to_float()) / cnt.to_float();
            if cell_l < 42.0 { continue; }
            for ci in 0..cnt {
                let cy = y0 + cell_l * 0.5 + ci.to_float() * (cell_l + rib);
                let cxz = rail_xz_at(rail_path, cy);
                let r_p = n::lo(cell_l * 0.24, p_h * 0.24);
                let p_poly = chamfer_rect_2d(cell_l * 0.44, p_h * 0.5, r_p);
                // Cut outer and inner recessed CNC pockets leaving solid central rib web
                for sgn in [-1.0, 1.0] {
                    let px_in = cxz[0] + sgn * (rail_w * 0.5 - p_depth);
                    let px_out = cxz[0] + sgn * (rail_w * 0.5 + 4.0);
                    let x_start = n::lo(px_in, px_out);
                    let depth_tot = (px_out - px_in).abs();
                    pocket_cutters.push(
                        extrude_beveled(`cnc_pkt_${pid}_${sgn.round().to_int()}`, m_frame, p_poly, depth_tot, 1.0)
                            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                            .moved([x_start, cy, z_c])
                    );
                }
                // Extra lightening bore inside outer-bay CNC pockets (mid-bay already has validated web_holes)
                if profile == "dropped_belly" && cy.abs() > hy * 0.30 {
                    let bd = n::lo(p_h * 0.62, cell_l * 0.58);
                    if bd >= 20.0 {
                        hole_cutters.push(rod(`cnc_bore_${pid}`, m_frame, [cxz[0] - rail_w * 0.65, cy, z_c], [cxz[0] + rail_w * 0.65, cy, z_c], bd * 0.5, if dl >= 2 { 20 } else { 12 }));
                    }
                }
                pid += 1;
            }
        }
    }

    // Stamped oblong stiffening emboss ribs on lipped_channel kick-up webs
    if web_pockets && section == "lipped_channel" && profile == "double_kickup" && dl >= 1 {
        let emb_ys = [hy * 0.54, hy * 0.68, -hy * 0.54, -hy * 0.68];
        let emb_hl = n::lo(52.0, L * 0.015);
        let emb_hh = n::lo(19.0, clear_web_h * 0.22);
        let pill = pill_2d(emb_hl, emb_hh, 6);
        for ei in 0..emb_ys.len() {
            let ey = emb_ys[ei];
            // Avoid overlapping rail_web_r Site at -hy * 0.67
            if (ey + hy * 0.67).abs() < 190.0 { continue; }
            let exz = rail_xz_at(rail_path, ey);
            emboss_parts.push(
                extrude_beveled(`web_emb_${ei}`, m_frame, pill, 4.8, 1.4)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                    .moved([exz[0] + rail_w * 0.5 - 1.4, ey, exz[1]])
            );
        }
    }

    // Subtle wainwright chamfered top-edge relief on exposed oak sill bays
    if section == "timber_beam" && dl >= 1 {
        let relief_bays = [
            [y_rear_xm + bol_w * 0.5 + 24.0, bay_mid_y - bol_w * 0.5 - 24.0],
            [bay_mid_y + bol_w * 0.5 + 24.0, y_front_xm - bol_w * 0.5 - 24.0]
        ];
        for ri in 0..relief_bays.len() {
            let by0 = relief_bays[ri][0];
            let by1 = relief_bays[ri][1];
            let rlen = by1 - by0;
            if rlen < 160.0 { continue; }
            let cy = 0.5 * (by0 + by1);
            let cxz = rail_xz_at(rail_path, cy);
            let r_top = cxz[1] + rail_h * 0.5;
            let cut_l = rlen * 0.72;
            let bev_prof = [[rail_w * 0.5 - 12.0, 3.0], [rail_w * 0.5 + 6.0, 3.0], [rail_w * 0.5 + 6.0, -14.0]];
            pocket_cutters.push(
                extrude(`tim_rel_o_${ri}`, m_frame, bev_prof, cut_l)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
                    .moved([cxz[0], cy - cut_l * 0.5, r_top])
            );
            let bev_in = [[-rail_w * 0.5 + 12.0, 3.0], [-rail_w * 0.5 - 6.0, -14.0], [-rail_w * 0.5 - 6.0, 3.0]];
            pocket_cutters.push(
                extrude(`tim_rel_i_${ri}`, m_frame, bev_in, cut_l)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
                    .moved([cxz[0], cy - cut_l * 0.5, r_top])
            );
        }
    }

    let all_cutters = [];
    for hc in hole_cutters { all_cutters.push(hc); }
    for pc in pocket_cutters { all_cutters.push(pc); }
    if all_cutters.len() > 0 {
        rail_r = cut(rail_r, all_cutters);
    }

    // Open rectangular tube-end bumper horn aperture cut (replaces solid cap plate look on civil horns)
    let front_xz_end = rail_xz_at(rail_path, hy);
    let rear_xz_end = rail_xz_at(rail_path, -hy);

    parts_buf = push_p(parts_buf, mirror_pair(rail_r, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
    if collar_parts.len() > 0 {
        parts_buf = push_p(parts_buf, mirror_pair(collar_parts, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
    }
    if emboss_parts.len() > 0 {
        parts_buf = push_p(parts_buf, mirror_pair(emboss_parts, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
    }

    // Ground-datum helper: track ports alongside parts so Z = 0 shift moves all together
    let ports_rec = [];

    // Helper closures (inline via expressions) for exact rail web embedding at any Y
    let xm_embed_fn = |rx| {
        if section == "lipped_channel" || section == "c_channel" {
            rx + rail_w * 0.5 - wall_t * 0.5
        } else if section == "i_girder" {
            rx
        } else {
            rx - rail_w * 0.5 + 3.0
        }
    };

    // Track exact deck top heights for ray-valid deck_front/mid/rear Sites
    let deck_top_z_f = rail_xz_at(rail_path, y_front_xm)[1] + rail_h * 0.5;
    let deck_top_z_m = bay_z + rail_h * 0.5;
    let deck_top_z_r = rail_xz_at(rail_path, y_rear_xm)[1] + rail_h * 0.5;
    let belly_site_z = ();
    let belly_site_y = bay_mid_y;
    let belly_site_sz = [gauge - rail_w - 40.0, bay_len * 0.72];

    // ---- 5. Crossmembers & Drop Cradle / Sump Pan / X-Brace / 2-Level Dropped-Belly Sub-Frame
    let xm_h = n::lo(rail_h * 0.78, 128.0);
    let xm_w = n::hi(48.0, n::lo(rail_w * 1.15, 88.0));
    let gus_t = n::hi(6.0, wall_t * 0.9);
    let xm_ys = [y_rear_xm, y_mid_r, y_mid_f, y_front_xm];

    if crossmembers == "tubular_k" {
        // Front recessed winch/radiator crossmember + arched rear crossmember + riveted flared gussets
        for yi in [0, 3] {
            let cy = xm_ys[yi];
            let cxz = rail_xz_at(rail_path, cy);
            let cz = cxz[1];
            let rx = cxz[0];
            let ix = rx - rail_w * 0.5;
            let ex = xm_embed_fn.call(rx);
            let span = ex * 2.0;

            if yi == 0 && profile == "double_kickup" && dl >= 1 {
                // Stamped arched rear kick-up crossmember with central driveshaft clearance arch
                let arch_h = n::lo(42.0, rail_h * 0.30);
                let arch_hw = n::lo(160.0, ix * 0.52);
                let ch_w = xm_w * 0.88;
                let rear_arch_prof = [
                    [-ex, -xm_h * 0.44], [-arch_hw, -xm_h * 0.44], [-arch_hw * 0.55, -xm_h * 0.44 + arch_h],
                    [arch_hw * 0.55, -xm_h * 0.44 + arch_h], [arch_hw, -xm_h * 0.44], [ex, -xm_h * 0.44],
                    [ex, xm_h * 0.46], [arch_hw * 0.65, xm_h * 0.46 + arch_h * 0.55],
                    [-arch_hw * 0.65, xm_h * 0.46 + arch_h * 0.55], [-ex, xm_h * 0.46]
                ];
                let arch_xm = extrude_beveled(`xm_${yi}`, m_hw, rear_arch_prof, ch_w, 2.0)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .moved([0.0, cy + ch_w * 0.5, cz]);
                parts_buf = push_p(parts_buf, arch_xm);
            } else {
                let ch_sec = structural_section("c_channel", [xm_h, xm_w, wall_t, fl_t, 0.0], 1);
                let xm_part = extrude(`xm_${yi}`, m_hw, ch_sec, span)
                    .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .moved([-span * 0.5, cy, cz]);
                parts_buf = push_p(parts_buf, xm_part);
            }

            // Flared trapezoidal wrap-over corner gussets with domed rivets
            let g_w = n::hi(96.0, rail_w * 1.48);
            let g_l = n::hi(124.0, xm_w * 1.72);
            let gx_in = ix - g_w * 0.72;
            let gx_out = rx + rail_w * 0.44;
            let sy_dir = if yi == 0 { 1.0 } else { -1.0 };
            let flare_poly = [
                [gx_out, -xm_w * 0.48 * sy_dir],
                [gx_out, g_l * 0.52 * sy_dir],
                [gx_in, xm_w * 0.44 * sy_dir],
                [gx_in, -xm_w * 0.48 * sy_dir]
            ];
            let g_poly_ccw = if sy_dir < 0.0 {
                [flare_poly[3], flare_poly[2], flare_poly[1], flare_poly[0]]
            } else {
                flare_poly
            };
            let gus_top = extrude_beveled(`xm_gus_${yi}`, m_hw, g_poly_ccw, gus_t, 1.2)
                .moved([0.0, cy, cz + rail_h * 0.5 - 2.0]);
            parts_buf = push_p(parts_buf, mirror_pair(gus_top, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            if dl >= 1 {
                let gz_top = cz + rail_h * 0.5 + gus_t - 2.0;
                let riv_pts = [
                    [rx + rail_w * 0.16, cy - xm_w * 0.22 * sy_dir, gz_top],
                    [rx + rail_w * 0.16, cy + xm_w * 0.22 * sy_dir, gz_top],
                    [ix - 24.0, cy, gz_top],
                    [ix - 50.0, cy, gz_top],
                    [rx + rail_w * 0.14, cy + g_l * 0.36 * sy_dir, gz_top]
                ];
                for ri in 0..riv_pts.len() {
                    parts_buf = push_p(parts_buf, mirror_pair(rivet_domed(`xm_rv_${yi}_${ri}`, m_fast, riv_pts[ri], [0.0, 0.0, 1.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
            }
        }

        // Central round torsion cross-tube with end flange collars
        let tube_r = n::hi(22.0, n::lo(rail_h * 0.24, 38.0));
        let tsides = if dl >= 2 { 24 } else { 12 };
        let b_ex = xm_embed_fn.call(bay_xz[0]);
        parts_buf = push_p(parts_buf, rod("torsion_tube", m_hw, [-b_ex, bay_mid_y, bay_z], [b_ex, bay_mid_y, bay_z], tube_r, tsides));
        let fl_r = tube_r + 18.0;
        let fl_x = b_ex - wall_t * 0.4;
        let t_fl = extrude_beveled("torsion_fl", m_hw, chamfer_rect_2d(fl_r, fl_r, 10.0), 10.0, 1.2)
            .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], -90.0)
            .moved([fl_x, bay_mid_y, bay_z]);
        parts_buf = push_p(parts_buf, mirror_pair(t_fl, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        if dl >= 1 {
            let bpts = pattern_rect([fl_x - 10.0, bay_mid_y, bay_z], [-1.0, 0.0, 0.0], fl_r * 1.65, fl_r * 1.65, 2, 2, 9.0, "corners");
            for bi in 0..bpts.len() {
                parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`tfl_b_${bi}`, m_fast, bpts[bi], [-1.0, 0.0, 0.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }
        }

        // Rear mid arched stamped crossmember with flared gussets
        let mrxz = rail_xz_at(rail_path, y_mid_r);
        let mrex = xm_embed_fn.call(mrxz[0]);
        let ch_sec_m = structural_section("c_channel", [xm_h * 0.85, xm_w * 0.9, wall_t, fl_t, 0.0], 1);
        parts_buf = push_p(parts_buf, extrude("xm_mid_r", m_hw, ch_sec_m, mrex * 2.0)
            .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([-mrex, y_mid_r, mrxz[1]]));

        // Curved stamped U-channel front engine cradle with flanged bottom drain holes & motor-mount bosses
        if cradle {
            let y_cr = hy * 0.56;
            let cr_xz = rail_xz_at(rail_path, y_cr);
            let z_top = cr_xz[1];
            let rx = cr_xz[0];
            let ix = rx - rail_w * 0.5;
            let ex = xm_embed_fn.call(rx);
            let drop = n::hi(122.0, rail_h * 0.84);
            let cr_h = n::lo(68.0, rail_h * 0.48);
            let cr_w = n::hi(146.0, rail_w * 2.1);
            let flat_hw = n::hi(108.0, ix - 115.0);
            let z_bot = z_top - drop;
            let lip_h = 24.0;
            // Contoured U-channel beam profile in XZ extruded along Y with central flat saddle & angled wings
            let cr_prof = [
                [-ex - 2.0, z_top + cr_h * 0.52],
                [-ex + 18.0, z_top - cr_h * 0.05],
                [-flat_hw - 10.0, z_bot + cr_h * 0.68],
                [flat_hw + 10.0, z_bot + cr_h * 0.68],
                [ex - 18.0, z_top - cr_h * 0.05],
                [ex + 2.0, z_top + cr_h * 0.52],
                [ex + 2.0, z_top - cr_h * 0.16],
                [flat_hw + 16.0, z_bot],
                [-flat_hw - 16.0, z_bot],
                [-ex - 2.0, z_top - cr_h * 0.16]
            ];
            let cradle_body = extrude_beveled("engine_cradle_u", m_cradle, cr_prof, cr_w, 2.2)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([0.0, y_cr + cr_w * 0.5, 0.0]);
            // Cut front/rear stamped trough recess inside U-cradle + 2 flanged bottom drain holes
            let trough_cut = extrude_beveled("cr_trough_cut", m_cradle, chamfer_rect_2d(flat_hw * 0.92, cr_w * 0.34, 12.0), lip_h + 4.0, 1.0)
                .moved([0.0, y_cr, z_bot + cr_h * 0.68 - lip_h + 2.0]);
            let cr_cuts = [trough_cut];
            if dl >= 1 {
                let d_hd = n::lo(38.0, flat_hw * 0.42);
                for sx in [-1.0, 1.0] {
                    cr_cuts.push(rod(`cr_drain_${sx.round().to_int()}`, m_cradle, [sx * flat_hw * 0.46, y_cr, z_bot - 6.0], [sx * flat_hw * 0.46, y_cr, z_bot + cr_h + 8.0], d_hd * 0.5, 16));
                    parts_buf = push_p(parts_buf, coined_collar(`cr_dcollar_${sx.round().to_int()}`, m_hw, [sx * flat_hw * 0.46, y_cr, z_bot + 1.5], [0.0, 0.0, -1.0], d_hd, 6.0, false, dl));
                }
                // Angled motor-mount pads + bolts on sloped inner cradle wings
                let mm_x = flat_hw + (ex - flat_hw) * 0.46;
                let mm_z = z_bot + drop * 0.46;
                let mm_pad = extrude_beveled("cr_mm_pad", m_hw, chamfer_rect_2d(26.0, cr_w * 0.36, 5.0), 10.0, 1.2)
                    .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 26.0)
                    .moved([mm_x, y_cr, mm_z + 10.0]);
                parts_buf = push_p(parts_buf, mirror_pair(mm_pad, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer("cr_mm_b", m_fast, [mm_x - 3.0, y_cr, mm_z + 20.0], [0.438, 0.0, 0.899], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }
            cradle_body = cut(cradle_body, cr_cuts);
            parts_buf = push_p(parts_buf, cradle_body);

            // 4-bolt wrap-around rail saddle clamps
            let ear = extrude_beveled("engine_cradle_ear", m_hw, chamfer_rect_2d(rail_w * 0.56, cr_w * 0.56, 7.0), 12.0, 1.4)
                .moved([rx, y_cr, z_top + rail_h * 0.5 - 2.0]);
            parts_buf = push_p(parts_buf, mirror_pair(ear, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            if dl >= 1 {
                let eb = pattern_rect([rx, y_cr, z_top + rail_h * 0.5 + 10.0], [0.0, 0.0, 1.0], rail_w * 0.96, cr_w * 0.96, 2, 2, 12.0, "corners");
                for bi in 0..eb.len() {
                    parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`cr_ear_b_${bi}`, m_fast, eb[bi], [0.0, 0.0, 1.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
            }
            belly_site_z = z_bot + cr_h * 0.68 - lip_h;
            belly_site_y = y_cr;
            belly_site_sz = [flat_hw * 1.75, cr_w * 0.68];
        }
    } else if crossmembers == "gusseted_channel" {
        // 4 full-height flush-coped I-girder (or C-channel) cross-bearers forming an open 3-bay grid
        let flush_h = rail_h - 0.5;
        let flush_w = n::hi(78.0, rail_w * 0.96);
        let xm_sec_kind = if section == "i_girder" { "i_girder" } else { "c_channel" };
        let ch_sec = structural_section(xm_sec_kind, [flush_h, flush_w, wall_t, fl_t, 0.0], 1);
        for yi in 0..xm_ys.len() {
            let cy = xm_ys[yi];
            let cxz = rail_xz_at(rail_path, cy);
            let cz = cxz[1];
            let rx = cxz[0];
            let ix = rx - rail_w * 0.5;
            let ox = rx + rail_w * 0.5;
            let ex = xm_embed_fn.call(rx);
            let span = ex * 2.0;
            let xm_part = extrude(`xm_${yi}`, m_hw, ch_sec, span)
                .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([-span * 0.5, cy, cz]);
            parts_buf = push_p(parts_buf, xm_part);

            // Proud 4-bolt rectangular top splice plate joining flush girder flanges
            let gz_top = cz + rail_h * 0.5;
            let g_w = n::hi(98.0, rail_w * 1.18);
            let g_l = n::hi(124.0, flush_w * 1.24);
            let gx_c = rx - g_w * 0.14;
            let gus = extrude_beveled(`xm_gus_${yi}`, m_hw, chamfer_rect_2d(g_w * 0.5, g_l * 0.5, 8.0), gus_t, 1.4)
                .moved([gx_c, cy, gz_top - 1.2]);
            parts_buf = push_p(parts_buf, mirror_pair(gus, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            if dl >= 1 {
                let bpts = pattern_rect([gx_c, cy, gz_top + gus_t - 1.2], [0.0, 0.0, 1.0], g_w - 10.0, g_l - 10.0, 2, 2, f_spec.min_edge * 0.85, "corners");
                for bi in 0..bpts.len() {
                    parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`xm_tb_${yi}_${bi}`, m_fast, bpts[bi], [0.0, 0.0, 1.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
                // Vertical web shear-cleat plate tucked inside I-girder cavity + outer web stiffener plate & horizontal bolts
                let cw = n::hi(64.0, flush_w * 0.66);
                let ch = flush_h * 0.72;
                let cleat_x = if section == "i_girder" { rx - wall_t * 0.5 - gus_t * 0.5 } else { ix - gus_t * 0.45 };
                let web_clip = extrude_beveled(`xm_wclip_${yi}`, m_hw, chamfer_rect_2d(gus_t * 0.5, cw * 0.5, 3.0), ch, 1.0)
                    .moved([cleat_x, cy, cz - ch * 0.5]);
                parts_buf = push_p(parts_buf, mirror_pair(web_clip, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                let web_b_x = if section == "i_girder" { rx + wall_t * 0.5 } else { ox };
                let out_stiff = extrude_beveled(`xm_ostiff_${yi}`, m_hw, chamfer_rect_2d(gus_t * 0.45, cw * 0.56, 3.0), ch, 1.0)
                    .moved([web_b_x + gus_t * 0.35, cy, cz - ch * 0.5]);
                parts_buf = push_p(parts_buf, mirror_pair(out_stiff, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                for sz in [-1.0, 1.0] {
                    parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`xm_wb_${yi}_${sz.round().to_int()}`, m_fast, [web_b_x + gus_t * 0.80, cy, cz + sz * ch * 0.28], [1.0, 0.0, 0.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
            }
        }
        // Central deep beveled sheet-steel sump/drip pan recessed inside center bay with visible sloped sidewalls
        if cradle {
            let pan_y0 = y_mid_r + flush_w * 0.44;
            let pan_y1 = y_mid_f - flush_w * 0.44;
            let pan_len = n::hi(180.0, (pan_y1 - pan_y0) * 0.86);
            let m_xz = rail_xz_at(rail_path, bay_mid_y);
            let m_ix = m_xz[0] - rail_w * 0.5;
            let m_ex = xm_embed_fn.call(m_xz[0]);
            let pan_w = (m_ex + 2.0) * 2.0;
            let pan_t = n::hi(6.0, wall_t * 0.72);
            let pan_drop = n::lo(rail_h * 0.76, 140.0);
            let z_top = bay_z + rail_h * 0.5 - 30.0;
            let z_bot = z_top - pan_drop;
            let sump_outer = extrude_beveled("sump_pan_outer", m_cradle, chamfer_rect_2d(pan_w * 0.5, pan_len * 0.5, 6.0), pan_drop, 1.5)
                .moved([0.0, bay_mid_y, z_bot]);
            let in_top_x = n::hi(40.0, m_ix - pan_t - 10.0);
            let in_top_y = n::hi(40.0, pan_len * 0.5 - pan_t - 10.0);
            let in_bot_x = n::hi(28.0, in_top_x - pan_drop * 0.85);
            let in_bot_y = n::hi(28.0, in_top_y - pan_drop * 0.85);
            let sump_cavity = loft("sump_cavity", m_cradle, [
                [[[-in_bot_x, -in_bot_y], [in_bot_x, -in_bot_y], [in_bot_x, in_bot_y], [-in_bot_x, in_bot_y]], z_bot + pan_t],
                [[[-in_top_x, -in_top_y], [in_top_x, -in_top_y], [in_top_x, in_top_y], [-in_top_x, in_top_y]], z_top + 6.0]
            ]).moved([0.0, bay_mid_y, 0.0]);
            parts_buf = push_p(parts_buf, cut(sump_outer, [sump_cavity]).named("sump_pan"));
            belly_site_z = z_bot + pan_t;
            belly_site_y = bay_mid_y;
            belly_site_sz = [in_bot_x * 1.9, in_bot_y * 1.9];
        }
    } else if crossmembers == "x_brace" {
        // CNC-milled raised diagonal X-brace torsion deck + circular turret ring boss + 6-bolt corner saddle clamps
        let m_rx = bay_xz[0];
        let m_ix = m_rx - rail_w * 0.5;
        let xb_w = m_ix * 2.0 + 10.0;
        let xb_len = n::lo(bay_len * 0.94, xb_w * 1.18);
        let xb_t = n::hi(26.0, wall_t * 3.0);
        let xb_z = bay_z + rail_h * 0.5 - xb_t * 0.58;
        let arm_hw = n::hi(28.0, xb_w * 0.062);
        let cx_h = xb_w * 0.5;
        let cy_h = xb_len * 0.5;
        let outer_x = [[-cx_h, -cy_h], [cx_h, -cy_h], [cx_h, cy_h], [-cx_h, cy_h]];
        let in_x = cx_h - arm_hw * 1.55;
        let in_y = cy_h - arm_hw * 1.55;
        let h_f = [[-in_x * 0.78, in_y], [in_x * 0.78, in_y], [0.0, arm_hw * 1.65]];
        let h_b = [[0.0, -arm_hw * 1.65], [in_x * 0.78, -in_y], [-in_x * 0.78, -in_y]];
        let h_r = [[in_x, -in_y * 0.78], [in_x, in_y * 0.78], [arm_hw * 1.65, 0.0]];
        let h_l = [[-arm_hw * 1.65, 0.0], [-in_x, in_y * 0.78], [-in_x, -in_y * 0.78]];
        let holes = [h_f, h_b, h_r, h_l];
        let bore_r = n::lo(arm_hw * 1.18, 42.0);
        if dl >= 1 {
            let bore = [];
            for k in 0..16 {
                let a = 2.0 * PI() * k.to_float() / 16.0;
                bore.push([bore_r * a.cos(), bore_r * a.sin()]);
            }
            holes.push(bore);
        }
        let xb_plate = extrude_beveled("x_brace_truss", m_cradle, outer_x, holes, xb_t, if dl >= 1 { 2.0 } else { 0.8 })
            .moved([0.0, bay_mid_y, xb_z]);
        // Mill recessed CNC pockets along the 4 diagonal arms & center ring boss
        if dl >= 1 {
            let xb_cuts = [];
            let diag_ang = (in_y).atan(in_x) * 180.0 / PI();
            let diag_len = (in_x * in_x + in_y * in_y).sqrt() * 0.44;
            for sx in [-1.0, 1.0] {
                for sy in [-1.0, 1.0] {
                    let mid_r = 0.56;
                    let px = sx * in_x * mid_r;
                    let py = sy * in_y * mid_r;
                    let ang = sx * sy * diag_ang;
                    xb_cuts.push(
                        extrude_beveled(`xb_mill_${sx.round().to_int()}_${sy.round().to_int()}`, m_cradle, pill_2d(diag_len * 0.5, arm_hw * 0.34, 4), 7.0, 0.6)
                            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], ang)
                            .moved([px, bay_mid_y + py, xb_z + xb_t - 5.0])
                    );
                }
            }
            xb_plate = cut(xb_plate, xb_cuts);
            // Raised circular machined turret/sensor ring boss with 8 socket-cap screws
            let ring_r_in = bore_r + 1.0;
            let ring_r_out = ring_r_in + 26.0;
            let ring_h = 8.0;
            let ring_z = xb_z + xb_t - 1.5;
            parts_buf = push_p(parts_buf, n::band("xb_turret_ring", m_hw, [0.0, bay_mid_y, ring_z], [0.0, 0.0, 1.0], ring_r_in, ring_r_out, 0.0, ring_h, 24));
            let cpts = pattern_circle([0.0, bay_mid_y, ring_z + ring_h], [0.0, 0.0, 1.0], (ring_r_in + ring_r_out) * 0.5, 8, 22.5);
            for ci in 0..cpts.len() {
                let sc = socket_cap(`xb_ring_sc_${ci}`, m_fast, cpts[ci].pos, [0.0, 0.0, 1.0], 8.0, false, dl);
                parts_buf = push_p(parts_buf, sc.parts);
            }
        }
        parts_buf = push_p(parts_buf, xb_plate);

        // 6-bolt chamfered corner saddle clamping plates + outer clamp bars
        let pad_w = rail_w + 18.0;
        let pad_l = n::hi(96.0, arm_hw * 3.1);
        let pad_t = n::hi(12.0, xb_t * 0.65);
        for sy in [-1.0, 1.0] {
            let py_c = bay_mid_y + sy * (cy_h - pad_l * 0.34);
            let pxz = rail_xz_at(rail_path, py_c);
            let pad = extrude_beveled(`xb_pad_${sy.round().to_int()}`, m_hw, chamfer_rect_2d(pad_w * 0.5, pad_l * 0.5, 9.0), pad_t, 1.6)
                .moved([pxz[0], py_c, bay_z + rail_h * 0.5 - 1.5]);
            let side_bar = extrude_beveled(`xb_sbar_${sy.round().to_int()}`, m_hw, chamfer_rect_2d(6.0, pad_l * 0.44, 2.0), 34.0, 1.0)
                .moved([pxz[0] + rail_w * 0.5 + 3.0, py_c, bay_z + rail_h * 0.5 - 32.0]);
            let cut_list = [];
            if dl >= 1 {
                let bpts = pattern_rect([pxz[0], py_c, bay_z + rail_h * 0.5 + pad_t - 1.5], [0.0, 0.0, 1.0], pad_w - 8.0, pad_l - 8.0, 2, 3, 10.0, "grid");
                for bi in 0..bpts.len() {
                    let sc = socket_cap(`xb_sc_${sy.round().to_int()}_${bi}`, m_fast, bpts[bi], [0.0, 0.0, 1.0], fastener_m, dl >= 2 && pad_t >= fastener_m * 0.8, dl);
                    if sc.cutter != () { cut_list.push(sc.cutter); }
                    parts_buf = push_p(parts_buf, mirror_pair(sc.parts, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
                for bi in [-1.0, 1.0] {
                    parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`xb_sb_${sy.round().to_int()}_${bi.round().to_int()}`, m_fast, [pxz[0] + rail_w * 0.5 + 9.0, py_c + bi * pad_l * 0.24, bay_z + rail_h * 0.5 - 16.0], [1.0, 0.0, 0.0], 8.0, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
            }
            if cut_list.len() > 0 { pad = cut(pad, cut_list); }
            parts_buf = push_p(parts_buf, mirror_pair(pad, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            parts_buf = push_p(parts_buf, mirror_pair(side_bar, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        }

        // Front & rear CNC-pocketed bulkhead cross-ties
        for yi in [0, 3] {
            let cy = xm_ys[yi];
            let cxz = rail_xz_at(rail_path, cy);
            let ex = xm_embed_fn.call(cxz[0]);
            let bh = extrude_beveled(`bulkhead_${yi}`, m_hw, chamfer_rect_2d(xm_w * 0.48, xm_h * 0.48, 8.0), ex * 2.0, 2.0)
                .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
                .moved([-ex, cy, cxz[1]]);
            parts_buf = push_p(parts_buf, bh);
        }

        // 2-Level 45°-swept lower belly payload sub-frame cage (left/right disjoint `m_cradle` rails + `m_hw` cross-ribs)
        if cradle || profile == "dropped_belly" {
            let b_drop = if profile == "dropped_belly" { n::hi(56.0, kickup_h) } else { n::hi(60.0, rail_h * 0.48) };
            let b_h = n::hi(52.0, n::lo(rail_h * 0.66, b_drop * 0.42));
            let b_w = n::hi(44.0, rail_w * 0.78);
            let y_up = n::lo(hy * 0.52, bay_len * 0.90 + 290.0);
            let y_dn = n::lo(hy * 0.30, y_up - b_drop * 0.90 - 24.0);
            let b_rx = m_rx;
            let b_z_bot = if profile == "dropped_belly" { b_h * 0.5 } else { bay_z - rail_h * 0.5 - b_drop + b_h * 0.5 };
            let b_z_top = if profile == "dropped_belly" { kickup_h - rail_h * 0.5 + b_h * 0.34 } else { bay_z - rail_h * 0.5 + 14.0 };
            let b_sec = structural_section("box_chamfer", [b_h, b_w, 6.0, 6.0, 5.0], 1);
            let b_wp = [
                [b_rx, -y_up, b_z_top],
                [b_rx, -y_dn, b_z_bot],
                [b_rx, y_dn, b_z_bot],
                [b_rx, y_up, b_z_top]
            ];
            let b_rad = safe_fillet_radii(b_wp, n::hi(60.0, b_h * 1.15));
            let b_path = fillet_path_3d(b_wp, b_rad, if dl >= 2 { 1.8 } else { 4.5 });
            let b_rail = tapered_sweep("belly_rail", m_cradle, b_sec, b_sec, b_path, [0.0, 0.0, 1.0]);
            if dl >= 1 && y_dn * 2.0 > 180.0 {
                let b_cuts = [];
                let nb = 4;
                let rib_b = 14.0;
                let cell_bl = (y_dn * 1.72 - rib_b * (nb - 1).to_float()) / nb.to_float();
                if cell_bl > 40.0 {
                    for bi in 0..nb {
                        let by = -y_dn * 0.86 + cell_bl * 0.5 + bi.to_float() * (cell_bl + rib_b);
                        b_cuts.push(rod(`b_hole_${bi}`, m_cradle, [b_rx - b_w * 0.7, by, b_z_bot], [b_rx + b_w * 0.7, by, b_z_bot], n::lo(b_h * 0.28, cell_bl * 0.28), 14));
                    }
                    b_rail = cut(b_rail, b_cuts);
                }
            }
            parts_buf = push_p(parts_buf, mirror_pair(b_rail, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

            // 3 transverse CNC-slotted belly floor cross-ribs connecting left/right lower sub-rails
            let rib_ys = [-y_dn * 0.66, 0.0, y_dn * 0.66];
            let rib_span = (b_rx - b_w * 0.42) * 2.0;
            let rib_h = n::hi(22.0, b_h * 0.48);
            let rib_w = n::hi(56.0, b_w * 1.15);
            for ri in 0..rib_ys.len() {
                let ry = bay_mid_y + rib_ys[ri];
                let r_bar = extrude_beveled(`belly_rib_${ri}`, m_hw, chamfer_rect_2d(rib_span * 0.5, rib_w * 0.5, 5.0), rib_h, 1.4)
                    .moved([0.0, ry, b_z_bot - b_h * 0.5 + 2.0]);
                parts_buf = push_p(parts_buf, r_bar);
            }
            // Longitudinal keel runner supporting centered belly_bay cargo across the 3 cross-ribs
            parts_buf = push_p(parts_buf, extrude_beveled("belly_keel", m_hw, chamfer_rect_2d(34.0, y_dn * 0.78, 4.0), rib_h, 1.2)
                .moved([0.0, bay_mid_y, b_z_bot - b_h * 0.5 + 2.0]));
            // Vertical machined mid-bay struts tying upper main rail underside into lower belly sub-rail
            if b_z_top - b_z_bot > b_h * 0.85 {
                let st_h = (bay_z - rail_h * 0.5 + 10.0) - (b_z_bot + b_h * 0.5 - 10.0);
                if st_h > 20.0 {
                    for sy in [-1.0, 1.0] {
                        let strut = extrude_beveled(`belly_strut_${sy.round().to_int()}`, m_hw, chamfer_rect_2d(b_w * 0.42, 26.0, 4.0), st_h, 1.2)
                            .moved([b_rx, bay_mid_y + sy * y_dn * 0.66, b_z_bot + b_h * 0.5 - 10.0]);
                        parts_buf = push_p(parts_buf, mirror_pair(strut, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                    }
                }
            }
            belly_site_z = b_z_bot - b_h * 0.5 + 2.0 + rib_h;
            belly_site_y = bay_mid_y;
            belly_site_sz = [rib_span * 0.90, y_dn * 1.48];
        }
    } else {
        // bolstered_timber: 3 full-depth mortised oak cross-bolsters + dark forged 3-face U-band straps,
        // top T-straps, and 8 interior 90° L-angle iron corner brackets
        let bol_ys = [y_rear_xm, bay_mid_y, y_front_xm];
        let bol_h = rail_h * 0.96;
        let st_t = n::hi(7.5, wall_t * 0.95);
        for bi in 0..bol_ys.len() {
            let cy = bol_ys[bi];
            let cxz = rail_xz_at(rail_path, cy);
            let cz = cxz[1];
            let rx = cxz[0];
            let ix = rx - rail_w * 0.5;
            let ox = rx + rail_w * 0.5;
            let bol = extrude_beveled(`bolster_${bi}`, m_cradle, chamfer_rect_2d(ix - 1.5, bol_w * 0.5, 5.0), bol_h, 3.0)
                .moved([0.0, cy, cz + rail_h * 0.5 - bol_h]);
            parts_buf = push_p(parts_buf, bol);

            // 1. Full 3-face wrought-iron U-band wrapping top, outer face, and returning 38 mm under bottom
            let strap_w = rail_w + 16.0;
            let strap_l = bol_w + 18.0;
            let strap_top = extrude_beveled(`strap_top_${bi}`, m_hw, chamfer_rect_2d(strap_w * 0.5, strap_l * 0.5, 4.0), st_t, 1.0)
                .moved([rx, cy, cz + rail_h * 0.5 - 1.0]);
            let strap_side = extrude_beveled(`strap_side_${bi}`, m_hw, chamfer_rect_2d(st_t * 0.5, strap_l * 0.48, 3.0), rail_h + st_t * 1.4, 1.0)
                .moved([ox + st_t * 0.35, cy, cz - rail_h * 0.5 - st_t * 0.8]);
            let strap_bot = extrude_beveled(`strap_bot_${bi}`, m_hw, chamfer_rect_2d(26.0, strap_l * 0.46, 3.0), st_t, 0.9)
                .moved([ox - 20.0, cy, cz - rail_h * 0.5 - st_t * 0.8]);
            // 2. Top T-strap extension reaching inboard onto the oak cross-bolster
            let t_ext_l = 128.0;
            let t_strap = extrude_beveled(`strap_t_${bi}`, m_hw, chamfer_rect_2d(t_ext_l * 0.5, bol_w * 0.42, 4.0), st_t, 0.9)
                .moved([ix - t_ext_l * 0.48, cy, cz + rail_h * 0.5 - 1.0]);
            parts_buf = push_p(parts_buf, mirror_pair([strap_top, strap_side, strap_bot, t_strap], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

            if dl >= 1 {
                for sy in [-1.0, 1.0] {
                    parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`stb_top_${bi}_${sy.round().to_int()}`, m_fast, [rx, cy + sy * bol_w * 0.28, cz + rail_h * 0.5 + st_t - 1.0], [0.0, 0.0, 1.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                    parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`stb_sd_${bi}_${sy.round().to_int()}`, m_fast, [ox + st_t * 0.85, cy, cz + sy * rail_h * 0.24], [1.0, 0.0, 0.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
                parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`stb_te_${bi}`, m_fast, [ix - t_ext_l * 0.65, cy, cz + rail_h * 0.5 + st_t - 1.0], [0.0, 0.0, 1.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }

            // 3. Interior 90° forged L-angle corner brackets (8 inner corners across the 2 open bays)
            let side_dirs = if bi == 0 { [1.0] } else if bi == 2 { [-1.0] } else { [-1.0, 1.0] };
            let leg_l = 78.0;
            let br_h = n::lo(rail_h * 0.62, bol_h * 0.72);
            for sd in side_dirs {
                let raw_l = [[0.0, 0.0], [leg_l, 0.0], [leg_l, st_t * 1.2], [st_t * 1.2, st_t * 1.2], [st_t * 1.2, leg_l], [0.0, leg_l]];
                let l_br = extrude_beveled(`l_br_${bi}_${sd.round().to_int()}`, m_hw, raw_l, br_h, 1.0)
                    .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], if sd > 0.0 { 90.0 } else { 180.0 })
                    .moved([ix - 1.0, cy + sd * (bol_w * 0.5 - 1.0), cz - br_h * 0.42]);
                parts_buf = push_p(parts_buf, mirror_pair(l_br, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                if dl >= 1 {
                    let b_z = cz + br_h * 0.08;
                    parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`lbb_x_${bi}_${sd.round().to_int()}`, m_fast, [ix - 1.0 - st_t * 1.2, cy + sd * (bol_w * 0.5 + leg_l * 0.62), b_z], [-1.0, 0.0, 0.0], n::lo(10.0, fastener_m), dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                    parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`lbb_y_${bi}_${sd.round().to_int()}`, m_fast, [ix - 1.0 - leg_l * 0.62, cy + sd * (bol_w * 0.5 - 1.0 + st_t * 1.2), b_z], [0.0, sd, 0.0], n::lo(10.0, fastener_m), dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
            }
        }
    }

    // ---- 6. Lateral Outriggers (`body_perch`, `side_flange`, `anchor_tabs`, `stake_pockets`)
    if outriggers != "none" && outrigger_pairs > 0 {
        let out_ys = [];
        if outriggers == "stake_pockets" && outrigger_pairs == 3 && crossmembers == "bolstered_timber" {
            // Place in rear bay midpoint, center bolster flank (offset clear of U-strap!), and front bay midpoint
            out_ys.push(0.5 * (y_rear_xm + bay_mid_y));
            out_ys.push(bay_mid_y + bol_w * 0.5 + 145.0);
            out_ys.push(0.5 * (bay_mid_y + y_front_xm) + 60.0);
        } else if outriggers == "side_flange" && profile == "dropped_belly" && outrigger_pairs == 2 {
            // Front and rear quarter bays strictly clear of dropped-belly ramp
            out_ys.push(-hy * 0.63);
            out_ys.push(hy * 0.63);
        } else if outriggers == "anchor_tabs" && outrigger_pairs == 2 {
            out_ys.push(-hy * 0.54);
            out_ys.push(hy * 0.54);
        } else {
            let oy_span = n::lo(L * 0.66, bay_len * 0.92 + 560.0);
            let oy_min = n::hi(-hy * 0.66, bay_mid_y - oy_span * 0.5);
            let oy_max = n::lo(hy * 0.66, bay_mid_y + oy_span * 0.5);
            for oi in 0..outrigger_pairs {
                let oy = if outrigger_pairs == 1 {
                    bay_mid_y
                } else {
                    oy_min + (oy_max - oy_min) * (oi.to_float() / (outrigger_pairs - 1).to_float())
                };
                out_ys.push(oy);
            }
        }

        for oi in 0..out_ys.len() {
            let oy = out_ys[oi];
            let oxz = rail_xz_at(rail_path, oy);
            let oz = oxz[1];
            let rx = oxz[0];
            let outer_x = rx + rail_w * 0.5;

            if outriggers == "body_perch" {
                // Open-front stamped U-channel gusseted bracket + stepped 2-tier elastomer isolator + protruding lower stem
                let arm_l = n::hi(134.0, rail_w * 1.92);
                let pl = 122.0;
                let pw = 108.0;
                let brk_top_z = oz + rail_h * 0.30;
                let wt_b = 8.0;
                // Top horizontal shelf plate
                let shelf = extrude_beveled(`perch_sh_${oi}`, m_hw, chamfer_rect_2d(arm_l * 0.5, pl * 0.5, 10.0), wt_b, 1.2)
                    .moved([outer_x + arm_l * 0.5 - 3.0, oy, brk_top_z - wt_b]);
                // Twin front/rear tapered triangular gusset walls leaving center open U-cavity underneath
                let gus_p = [[0.0, -wt_b], [arm_l - 8.0, -wt_b], [arm_l - 12.0, -28.0], [22.0, -rail_h * 0.66], [0.0, -rail_h * 0.66]];
                let gus_f = extrude_beveled(`perch_gf_${oi}`, m_hw, gus_p, wt_b, 1.0)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .moved([outer_x - 2.5, oy + pl * 0.5 - 4.0, brk_top_z]);
                let gus_r = extrude_beveled(`perch_gr_${oi}`, m_hw, gus_p, wt_b, 1.0)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .moved([outer_x - 2.5, oy - pl * 0.5 + 4.0 + wt_b, brk_top_z]);
                parts_buf = push_p(parts_buf, mirror_pair([shelf, gus_f, gus_r], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

                let px_c = outer_x + arm_l * 0.56;
                let puck_h = 34.0;
                let puck_prof = [[0.0, -0.5], [44.0, -0.5], [44.0, 14.0], [36.0, 16.0], [36.0, puck_h], [0.0, puck_h]];
                let puck = lathe(`isolator_${oi}`, m_rubber, [px_c, oy, brk_top_z], [0.0, 0.0, 1.0], puck_prof, if dl >= 2 { 22 } else { 12 });
                let cap_w = rod(`iso_cap_${oi}`, m_fast, [px_c, oy, brk_top_z + puck_h - 0.5], [px_c, oy, brk_top_z + puck_h + 5.0], 28.0, if dl >= 2 { 18 } else { 10 });
                parts_buf = push_p(parts_buf, mirror_pair([puck, cap_w], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                if dl >= 1 {
                    parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`iso_b_${oi}`, m_fast, [px_c, oy, brk_top_z + puck_h + 5.0], [0.0, 0.0, 1.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                    // Lower protruding threaded stem + locknut underneath open U-channel shelf
                    parts_buf = push_p(parts_buf, mirror_pair(rod(`iso_stem_${oi}`, m_fast, [px_c, oy, brk_top_z - wt_b - 28.0], [px_c, oy, brk_top_z - wt_b + 2.0], fastener_m * 0.52, 10), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                    parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`iso_nut_${oi}`, m_fast, [px_c, oy, brk_top_z - wt_b], [0.0, 0.0, -1.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
                let pz_top = brk_top_z + puck_h + 5.0;
                ports_rec.push(#{ name: `outrigger_r_${oi}`, pos: [px_c, oy, pz_top], dir: [0.0, 0.0, 1.0], meta: #{ kind: "flange", size: n::lo(pw, pl), gender: "female", radius: n::lo(pw, pl) * 0.5, footprint: [pw, pl] } });
                ports_rec.push(#{ name: `outrigger_l_${oi}`, pos: [-px_c, oy, pz_top], dir: [0.0, 0.0, 1.0], meta: #{ kind: "flange", size: n::lo(pw, pl), gender: "female", radius: n::lo(pw, pl) * 0.5, footprint: [pw, pl] } });
            } else if outriggers == "anchor_tabs" {
                // Drilled Z = 0 floor-anchor flange tab welded flush along bottom outer I-girder flange
                let tab_w = 88.0;
                let tab_l = 196.0;
                let tab_t = n::hi(14.0, fl_t);
                let z_bot = oz - rail_h * 0.5;
                let tab_xc = outer_x + tab_w * 0.5 - 3.0;
                let tab_poly = chamfer_rect_2d(tab_w * 0.5 + 3.0, tab_l * 0.5, 8.0);
                let tab = extrude_beveled(`anch_tab_${oi}`, m_hw, tab_poly, tab_t, 1.6)
                    .moved([tab_xc, oy, z_bot + 0.5]);
                if dl >= 1 {
                    let h_cuts = [];
                    for hi in [-1.0, 0.0, 1.0] {
                        h_cuts.push(rod(`anch_h_${oi}_${hi.round().to_int()}`, m_hw, [outer_x + tab_w * 0.56, oy + hi * tab_l * 0.30, z_bot - 5.0], [outer_x + tab_w * 0.56, oy + hi * tab_l * 0.30, z_bot + tab_t + 5.0], 10.0, 14));
                    }
                    tab = cut(tab, h_cuts);
                    for bi in [-1.0, 1.0] {
                        parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`anch_b_${oi}_${bi.round().to_int()}`, m_fast, [outer_x - rail_w * 0.24, oy + bi * tab_l * 0.32, z_bot + tab_t + 0.5], [0.0, 0.0, 1.0], n::lo(12.0, fastener_m), dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                    }
                }
                parts_buf = push_p(parts_buf, mirror_pair(tab, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                let px_c = outer_x + tab_w * 0.5;
                let pz_top = z_bot + tab_t + 0.5;
                ports_rec.push(#{ name: `outrigger_r_${oi}`, pos: [px_c, oy, pz_top], dir: [0.0, 0.0, 1.0], meta: #{ kind: "flange", size: n::lo(tab_w, tab_l), gender: "female", radius: n::lo(tab_w, tab_l) * 0.5, footprint: [tab_w, tab_l], bolt_span: [tab_w - 34.0, tab_l - 44.0] } });
                ports_rec.push(#{ name: `outrigger_l_${oi}`, pos: [-px_c, oy, pz_top], dir: [0.0, 0.0, 1.0], meta: #{ kind: "flange", size: n::lo(tab_w, tab_l), gender: "female", radius: n::lo(tab_w, tab_l) * 0.5, footprint: [tab_w, tab_l], bolt_span: [tab_w - 34.0, tab_l - 44.0] } });
            } else if outriggers == "side_flange" {
                // Dramatic projecting open 2-window triangulated K-truss cantilevered pod outrigger with 4-bolt root flange & 6-bolt tip plate
                let arm_l = n::hi(285.0, rail_w * 3.5);
                let plate_y = 148.0;
                let plate_z = n::hi(134.0, rail_h * 1.02);
                let plate_t = 16.0;
                let arm_h = n::hi(124.0, rail_h * 0.92);
                let arm_x0 = if section == "i_girder" { rx } else { outer_x - 3.0 };
                let arm_span = outer_x + arm_l - arm_x0;
                let arm_thick = 38.0;
                // Root vertical mounting flange clamped against outer rail web
                let root_fl = extrude_beveled(`sfl_root_${oi}`, m_hw, chamfer_rect_2d(54.0, arm_h * 0.52, 7.0), 10.0, 1.2)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                    .moved([outer_x - 1.5, oy, oz]);
                parts_buf = push_p(parts_buf, mirror_pair(root_fl, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

                let arm_prof = [[0.0, -arm_h * 0.48], [arm_span, -arm_h * 0.30], [arm_span, arm_h * 0.42], [0.0, arm_h * 0.42]];
                let arm_holes = [];
                if dl >= 1 && arm_span > 110.0 {
                    let h1 = [[24.0, -arm_h * 0.24], [arm_span * 0.45, -arm_h * 0.14], [arm_span * 0.45, arm_h * 0.22], [24.0, arm_h * 0.22]];
                    let h2 = [[arm_span * 0.55, -arm_h * 0.14], [arm_span - 22.0, -arm_h * 0.06], [arm_span - 22.0, arm_h * 0.22], [arm_span * 0.55, arm_h * 0.22]];
                    arm_holes = [h1, h2];
                }
                let arm_part = extrude_beveled(`sfl_arm_${oi}`, m_hw, arm_prof, arm_holes, arm_thick, 1.8)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .moved([arm_x0, oy + arm_thick * 0.5, oz]);
                // Top chord stiffening bar across truss arm
                let top_chord = extrude_beveled(`sfl_chord_${oi}`, m_hw, chamfer_rect_2d(arm_span * 0.5, 24.0, 4.0), 12.0, 1.2)
                    .moved([arm_x0 + arm_span * 0.5, oy, oz + arm_h * 0.42 - 8.0]);
                parts_buf = push_p(parts_buf, mirror_pair([arm_part, top_chord], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

                let pl_x0 = outer_x + arm_l - 4.0;
                let pl_face_x = pl_x0 + plate_t;
                let sfl_pl = extrude_beveled(`sfl_plate_${oi}`, m_hw, chamfer_rect_2d(plate_y * 0.5, plate_z * 0.5, 11.0), plate_t, 1.8)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                    .moved([pl_x0, oy, oz]);
                parts_buf = push_p(parts_buf, mirror_pair(sfl_pl, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                let bs_y = plate_y - 2.0 * n::hi(f_spec.min_edge, 22.0);
                let bs_z = plate_z - 2.0 * n::hi(f_spec.min_edge, 20.0);
                if dl >= 1 {
                    let bpts = pattern_rect([pl_face_x, oy, oz], [1.0, 0.0, 0.0], plate_y, plate_z, 2, 3, n::hi(f_spec.min_edge, 20.0), "grid");
                    for bi in 0..bpts.len() {
                        parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`sfl_b_${oi}_${bi}`, m_fast, bpts[bi], [1.0, 0.0, 0.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                    }
                    let rbts = pattern_rect([outer_x + 8.5, oy, oz], [1.0, 0.0, 0.0], 96.0, arm_h * 0.96, 2, 2, 16.0, "corners");
                    for ri in 0..rbts.len() {
                        parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`sfl_rb_${oi}_${ri}`, m_fast, rbts[ri], [1.0, 0.0, 0.0], 8.0, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                    }
                }
                ports_rec.push(#{ name: `outrigger_r_${oi}`, pos: [pl_face_x, oy, oz], dir: [1.0, 0.0, 0.0], meta: #{ kind: "flange", size: n::lo(plate_y, plate_z), gender: "female", radius: n::lo(plate_y, plate_z) * 0.5, footprint: [plate_y, plate_z], bolt_span: [bs_y, bs_z] } });
                ports_rec.push(#{ name: `outrigger_l_${oi}`, pos: [-pl_face_x, oy, oz], dir: [-1.0, 0.0, 0.0], meta: #{ kind: "flange", size: n::lo(plate_y, plate_z), gender: "female", radius: n::lo(plate_y, plate_z) * 0.5, footprint: [plate_y, plate_z], bolt_span: [bs_y, bs_z] } });
            } else {
                // stake_pockets: heavy forged wrought-iron rectangular-bar U-loop pocket with stepped bolted ears
                let st_w = 166.0;
                let st_h = n::hi(62.0, rail_h * 0.40);
                let st_d = 92.0;
                let st_t = 14.0;
                let ear_w = 40.0;
                let u_poly = [
                    [0.0, -(st_w * 0.5 + ear_w)],
                    [st_t, -(st_w * 0.5 + ear_w)],
                    [st_t, -st_w * 0.5],
                    [st_d, -st_w * 0.5],
                    [st_d, st_w * 0.5],
                    [st_t, st_w * 0.5],
                    [st_t, st_w * 0.5 + ear_w],
                    [0.0, st_w * 0.5 + ear_w],
                    [0.0, st_w * 0.5 - st_t],
                    [st_d - st_t, st_w * 0.5 - st_t],
                    [st_d - st_t, -(st_w * 0.5 - st_t)],
                    [0.0, -(st_w * 0.5 - st_t)]
                ];
                let pkt = extrude_beveled(`stake_pkt_${oi}`, m_hw, u_poly, st_h, 1.4)
                    .moved([outer_x - 1.5, oy, oz - st_h * 0.5]);
                parts_buf = push_p(parts_buf, mirror_pair(pkt, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                if dl >= 1 {
                    for sy in [-1.0, 1.0] {
                        parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`sp_b_${oi}_${sy.round().to_int()}`, m_fast, [outer_x + st_t - 1.5, oy + sy * (st_w * 0.5 + ear_w * 0.5), oz], [1.0, 0.0, 0.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                    }
                }
                let face_x = outer_x + st_d - 1.5;
                ports_rec.push(#{ name: `outrigger_r_${oi}`, pos: [face_x, oy, oz], dir: [1.0, 0.0, 0.0], meta: #{ kind: "bracket_mount", size: st_h, gender: "female", radius: st_h * 0.5, footprint: [st_w, st_h], bolt_span: [st_w - 22.0, st_h * 0.4] } });
                ports_rec.push(#{ name: `outrigger_l_${oi}`, pos: [-face_x, oy, oz], dir: [-1.0, 0.0, 0.0], meta: #{ kind: "bracket_mount", size: st_h, gender: "female", radius: st_h * 0.5, footprint: [st_w, st_h], bolt_span: [st_w - 22.0, st_h * 0.4] } });
            }
        }
    }

    // ---- 7. End Interfaces (`front_end`, `rear_end`) & Centered Canonical Ports
    let z_front_end = front_xz_end[1];
    let x_front_end = front_xz_end[0];
    let z_rear_end = rear_xz_end[1];
    let x_rear_end = rear_xz_end[0];
    let ep_t = 14.0;
    let horn_w = rail_w + 48.0;
    let horn_h = rail_h + 24.0;
    let pad_w = n::hi(240.0, n::lo(gauge * 0.34, x_front_end * 1.45));
    let pad_h = n::lo(180.0, n::hi(120.0, rail_h * 0.94));

    // FRONT END
    if front_end == "bumper_horns" && front_taper > 0.001 && section != "timber_beam" {
        // Open twin projecting slotted 4-bolt bumper horns (NO solid center wall sealing the front!)
        let horn_outer = chamfer_rect_2d(horn_w * 0.5, horn_h * 0.5, 8.0);
        let horn_hole = chamfer_rect_2d(rail_w * 0.30, rail_h * 0.28, 5.0);
        let horn = extrude_beveled("front_horn", m_hw, horn_outer, [horn_hole], ep_t, 1.8)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
            .moved([x_front_end, hy - 2.0, z_front_end]);
        parts_buf = push_p(parts_buf, mirror_pair(horn, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        if dl >= 1 {
            let bpts = pattern_rect([x_front_end, hy + ep_t - 2.0, z_front_end], [0.0, 1.0, 0.0], horn_w, horn_h, 2, 2, n::hi(f_spec.min_edge, 18.0), "corners");
            for bi in 0..bpts.len() {
                parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`fh_b_${bi}`, m_fast, bpts[bi], [0.0, 1.0, 0.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }
        }
        // Centered winch/bumper mounting pad protruding cleanly from the RECESSED front crossmember
        let fxm_xz = rail_xz_at(rail_path, y_front_xm);
        let r_pad_y = y_front_xm + xm_w * 0.44;
        let f_pad = extrude_beveled("front_winch_pad", m_hw, chamfer_rect_2d(pad_w * 0.5, pad_h * 0.5, 10.0), ep_t, 1.8)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
            .moved([0.0, r_pad_y - 4.0, fxm_xz[1]]);
        parts_buf = push_p(parts_buf, f_pad);
        let bs_x = pad_w - 2.0 * n::hi(f_spec.min_edge, 22.0);
        let bs_z = pad_h - 2.0 * n::hi(f_spec.min_edge, 20.0);
        let fp_sz = n::lo(pad_w, pad_h);
        ports_rec.push(#{ name: "front_mount", pos: [0.0, r_pad_y + ep_t - 4.0, fxm_xz[1]], dir: [0.0, 1.0, 0.0], meta: #{ kind: "flange", size: fp_sz, gender: "female", radius: fp_sz * 0.5, footprint: [pad_w, pad_h], bolt_span: [bs_x, bs_z] } });
    } else if front_end == "bumper_horns" || front_end == "splice_plate" {
        let horn_cols = if front_end == "splice_plate" { 3 } else { 2 };
        let horn_hole = chamfer_rect_2d(rail_w * 0.28, rail_h * 0.26, 4.0);
        let horn = extrude_beveled("front_horn", m_hw, chamfer_rect_2d(horn_w * 0.5, horn_h * 0.5, 8.0), if front_end == "bumper_horns" && dl >= 1 { [horn_hole] } else { [] }, ep_t, 1.8)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
            .moved([x_front_end, hy - 2.0, z_front_end]);
        parts_buf = push_p(parts_buf, mirror_pair(horn, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        if dl >= 1 {
            let bpts = pattern_rect([x_front_end, hy + ep_t - 2.0, z_front_end], [0.0, 1.0, 0.0], horn_w, horn_h, 2, horn_cols, n::hi(f_spec.min_edge, 18.0), "grid");
            for bi in 0..bpts.len() {
                parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`fh_b_${bi}`, m_fast, bpts[bi], [0.0, 1.0, 0.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }
        }
        // CNC-pocketed bulkhead + twin lower recovery tow-eyes on splice_plate
        let ex_f = xm_embed_fn.call(x_front_end);
        let f_beam = extrude_beveled("front_tie_beam", m_hw, chamfer_rect_2d(ex_f, 36.0, 6.0), if front_end == "splice_plate" { rail_h * 0.72 } else { 44.0 }, 1.8)
            .moved([0.0, hy - 34.0, z_front_end - (if front_end == "splice_plate" { rail_h * 0.36 } else { 22.0 })]);
        if front_end == "splice_plate" && dl >= 1 {
            let bh_cuts = [];
            for sx in [-1.0, 1.0] {
                bh_cuts.push(rod(`fbh_eye_${sx.round().to_int()}`, m_hw, [sx * ex_f * 0.54, hy - 80.0, z_front_end], [sx * ex_f * 0.54, hy + 20.0, z_front_end], n::lo(24.0, rail_h * 0.20), 14));
            }
            f_beam = cut(f_beam, bh_cuts);
            // Lower recovery tow-loops under bulkhead corners
            let tow_eye = extrude_beveled("f_tow_eye", m_hw, chamfer_rect_2d(22.0, 32.0, 14.0), [chamfer_rect_2d(10.0, 16.0, 6.0)], 14.0, 1.2)
                .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
                .moved([x_front_end * 0.62 - 7.0, hy - 12.0, z_front_end - rail_h * 0.42]);
            parts_buf = push_p(parts_buf, mirror_pair(tow_eye, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        }
        parts_buf = push_p(parts_buf, f_beam);
        parts_buf = push_p(parts_buf, extrude_beveled("front_tie_bar", m_hw, chamfer_rect_2d(pad_w * 0.5, pad_h * 0.5, 10.0), ep_t, 1.8)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
            .moved([0.0, hy - 2.0, z_front_end]));
        let bs_x = pad_w - 2.0 * n::hi(f_spec.min_edge, 22.0);
        let bs_z = pad_h - 2.0 * n::hi(f_spec.min_edge, 20.0);
        let fp_sz = if front_end == "splice_plate" && pad_h <= 125.0 { pad_h } else { n::lo(pad_w, pad_h) };
        ports_rec.push(#{ name: "front_mount", pos: [0.0, hy + ep_t - 2.0, z_front_end], dir: [0.0, 1.0, 0.0], meta: #{ kind: "flange", size: fp_sz, gender: "female", radius: fp_sz * 0.5, footprint: [pad_w, pad_h], bolt_span: [bs_x, bs_z] } });
    } else if front_end == "shackle_lugs" {
        // Oversized corner lifting/towing clevis shackles on full-height girder end-bolster caps (NO miniature center hitch)
        let ep = extrude_beveled("front_ep", m_hw, chamfer_rect_2d(horn_w * 0.5, horn_h * 0.48, 8.0), ep_t, 1.8)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
            .moved([x_front_end, hy - 2.0, z_front_end]);
        parts_buf = push_p(parts_buf, mirror_pair(ep, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let lug = rail_end_clevis("front_lug", m_hw, m_fast, [x_front_end, hy + ep_t - 2.0, z_front_end], 1.0, n::lo(rail_h * 0.78, 128.0), 92.0, dl);
        parts_buf = push_p(parts_buf, mirror_pair(lug, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let fxm_xz = rail_xz_at(rail_path, y_front_xm);
        let f_pad_y = y_front_xm + xm_w * 0.48;
        let f_pad = extrude_beveled("front_end_pad", m_hw, chamfer_rect_2d(pad_w * 0.5, pad_h * 0.5, 10.0), ep_t, 1.6)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
            .moved([0.0, f_pad_y - 4.0, fxm_xz[1]]);
        parts_buf = push_p(parts_buf, f_pad);
        if dl >= 1 {
            let fpb = pattern_rect([0.0, f_pad_y + ep_t - 4.0, fxm_xz[1]], [0.0, 1.0, 0.0], pad_w, pad_h, 2, 2, 24.0, "corners");
            for bi in 0..fpb.len() {
                parts_buf = push_p(parts_buf, hex_bolt_washer(`fep_b_${bi}`, m_fast, fpb[bi], [0.0, 1.0, 0.0], n::lo(12.0, fastener_m), dl));
            }
        }
        let bs_x = pad_w - 2.0 * n::hi(f_spec.min_edge, 22.0);
        let bs_z = pad_h - 2.0 * n::hi(f_spec.min_edge, 20.0);
        ports_rec.push(#{ name: "front_mount", pos: [0.0, f_pad_y + ep_t - 4.0, fxm_xz[1]], dir: [0.0, 1.0, 0.0], meta: #{ kind: "flange", size: n::lo(pad_w, pad_h), gender: "female", radius: n::lo(pad_w, pad_h) * 0.5, footprint: [pad_w, pad_h], bolt_span: [bs_x, bs_z] } });
    } else {
        // a_tongue (front_end only): wainwright converging oak hounds + cross-stretcher + stepped iron saddle straps + forged nose & tall drop-pin clevis
        let tongue_len = n::hi(560.0, n::lo(920.0, L * 0.30));
        let tip_y = hy + tongue_len;
        let t_h = n::lo(rail_h * 0.72, 114.0);
        let t_w = n::lo(rail_w * 0.84, 82.0);
        let t_sec = structural_section("box_chamfer", [t_h, t_w, wall_t, wall_t, 5.0], 1);
        let fxm_xz = rail_xz_at(rail_path, y_front_xm);
        let hound_x0 = fxm_xz[0] * 0.74;
        let hound_y0 = y_front_xm - 10.0;
        let tip_x = n::hi(20.0, t_w * 0.5 + 3.0);
        let hound_path = [[hound_x0, hound_y0, z_front_end], [tip_x, tip_y - 16.0, z_front_end]];
        let hound_r = tapered_sweep("tongue_hound", m_frame, t_sec, t_sec, hound_path, [0.0, 0.0, 1.0]);
        parts_buf = push_p(parts_buf, mirror_pair(hound_r, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        // Intermediate oak cross-stretcher
        let strut_y = hy + tongue_len * 0.32;
        let frac = (strut_y - hound_y0) / (tip_y - 16.0 - hound_y0);
        let strut_hx = hound_x0 * (1.0 - frac) + tip_x * frac - 2.0;
        parts_buf = push_p(parts_buf, extrude_beveled("tongue_strut", m_cradle, chamfer_rect_2d(strut_hx, t_w * 0.50, 4.0), t_h * 0.84, 2.0)
            .moved([0.0, strut_y, z_front_end - t_h * 0.42]));
        // Stepped wrought-iron saddle straps wrapping over front bolster & angled EXACTLY along oak hounds
        let s_t = n::hi(8.0, wall_t * 0.9);
        let h_dx = tip_x - hound_x0;
        let h_dy = (tip_y - 16.0) - hound_y0;
        let h_ang = h_dx.atan(h_dy) * 180.0 / PI();
        let bol_front_y = y_front_xm + bol_w * 0.5;
        let f_b = (bol_front_y - hound_y0) / h_dy;
        let hx_bol = hound_x0 + h_dx * f_b;
        let sad_top = extrude_beveled("tongue_sad_top", m_hw, chamfer_rect_2d(t_w * 0.60, bol_w * 0.52, 4.0), s_t, 1.0)
            .moved([hx_bol, y_front_xm + 4.0, z_front_end + rail_h * 0.5 - 1.0]);
        let sad_drop = extrude_beveled("tongue_sad_drop", m_hw, chamfer_rect_2d(t_w * 0.60, s_t * 0.5, 3.0), (rail_h - t_h) * 0.5 + 14.0, 1.0)
            .moved([hx_bol, bol_front_y + 1.0, z_front_end + t_h * 0.42]);
        let y_mid_band = bol_front_y + 72.0;
        let f_mb = (y_mid_band - hound_y0) / h_dy;
        let hx_mb = hound_x0 + h_dx * f_mb;
        let sad_band = extrude_beveled("tongue_sad_band", m_hw, chamfer_rect_2d(t_w * 0.58, 72.0, 4.0), s_t, 1.0)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], -h_ang)
            .moved([hx_mb, y_mid_band, z_front_end + t_h * 0.5 - 1.0]);
        // Longitudinal outer iron reinforcement strap sitting perpendicularly proud on each oak hound outer cheek
        let h_rad = h_ang * PI() / 180.0;
        let hs_nx = h_rad.cos();
        let hs_ny = -h_rad.sin();
        let hs_tx = h_rad.sin();
        let hs_ty = h_rad.cos();
        let h_len_mid = (h_dx * h_dx + h_dy * h_dy).sqrt() * 0.42;
        let y_h_mid = hy + tongue_len * 0.42;
        let f_hm = (y_h_mid - hound_y0) / h_dy;
        let hx_hm = hound_x0 + h_dx * f_hm;
        let h_strap = extrude_beveled("tongue_hstrap", m_hw, chamfer_rect_2d(s_t * 0.48, h_len_mid * 0.5, 2.0), t_h * 0.46, 0.9)
            .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], -h_ang)
            .moved([hx_hm + hs_nx * (t_w * 0.50 + s_t * 0.36), y_h_mid + hs_ny * (t_w * 0.50 + s_t * 0.36), z_front_end - t_h * 0.23]);
        parts_buf = push_p(parts_buf, mirror_pair([sad_top, sad_drop, sad_band, h_strap], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        if dl >= 1 {
            parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer("tsad_b0", m_fast, [hx_bol, y_front_xm + 4.0, z_front_end + rail_h * 0.5 + s_t - 1.0], [0.0, 0.0, 1.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer("tsad_b1", m_fast, [hx_mb, y_mid_band, z_front_end + t_h * 0.5 + s_t - 1.0], [0.0, 0.0, 1.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            let hs_bx = hx_hm + hs_nx * (t_w * 0.50 + s_t * 0.84);
            let hs_by = y_h_mid + hs_ny * (t_w * 0.50 + s_t * 0.84);
            let bfs = [-0.30, 0.30];
            for bi in 0..2 {
                let off = bfs[bi] * h_len_mid;
                let bpos = [hs_bx + hs_tx * off, hs_by + hs_ty * off, z_front_end];
                parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`tstrap_b_${bi}`, m_fast, bpos, [hs_nx, hs_ny, 0.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }
        }
        // Long tapered forged iron nose shoe strap + bolts across both converging tips
        let shoe_len = n::hi(190.0, tongue_len * 0.28);
        let shoe_hx = n::hi(t_w * 0.72, tip_x + t_w * 0.5 + 4.0);
        parts_buf = push_p(parts_buf, extrude_beveled("tongue_shoe", m_hw, chamfer_rect_2d(shoe_hx, shoe_len * 0.5, 6.0), t_h + 16.0, 2.0)
            .moved([0.0, tip_y - shoe_len * 0.48, z_front_end - (t_h + 16.0) * 0.5]));
        if dl >= 1 {
            for k in 0..3 {
                let by = tip_y - shoe_len * 0.80 + k.to_float() * (shoe_len * 0.30);
                parts_buf = push_p(parts_buf, hex_bolt_washer(`tshoe_b_${k}`, m_fast, [0.0, by, z_front_end + (t_h + 16.0) * 0.5], [0.0, 0.0, 1.0], fastener_m, dl));
            }
        }
        let cv = clevis_jaw("front_hitch", m_hw, m_fast, [0.0, tip_y + 16.0, z_front_end], 1.0, true, dl);
        parts_buf = push_p(parts_buf, cv.parts);
        ports_rec.push(#{ name: "front_mount", pos: cv.pin_pos, dir: [0.0, 1.0, 0.0], meta: #{ kind: "clevis", size: 48.0, gender: "female", radius: 24.0 } });
    }

    // REAR END
    if section == "timber_beam" && rear_end == "bumper_horns" {
        // Leave rear overhanging squared oak sill horns exposed; mount wrought-iron draw-plate on rear bolster
        let rxm_xz = rail_xz_at(rail_path, y_rear_xm);
        let r_plate_y = y_rear_xm - bol_w * 0.5;
        let rp = extrude_beveled("rear_draw_plate", m_hw, chamfer_rect_2d(pad_w * 0.5, pad_h * 0.5, 10.0), ep_t, 1.6)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([0.0, r_plate_y + 2.0, rxm_xz[1]]);
        parts_buf = push_p(parts_buf, rp);
        if dl >= 1 {
            let bpts = pattern_rect([0.0, r_plate_y - ep_t + 2.0, rxm_xz[1]], [0.0, -1.0, 0.0], pad_w, pad_h, 2, 2, 24.0, "corners");
            for bi in 0..bpts.len() {
                parts_buf = push_p(parts_buf, hex_bolt_washer(`rdp_b_${bi}`, m_fast, bpts[bi], [0.0, -1.0, 0.0], fastener_m, dl));
            }
        }
        let bs_x = pad_w - 2.0 * n::hi(f_spec.min_edge, 22.0);
        let bs_z = pad_h - 2.0 * n::hi(f_spec.min_edge, 20.0);
        ports_rec.push(#{ name: "rear_mount", pos: [0.0, r_plate_y - ep_t + 2.0, rxm_xz[1]], dir: [0.0, -1.0, 0.0], meta: #{ kind: "flange", size: n::lo(pad_w, pad_h), gender: "female", radius: n::lo(pad_w, pad_h) * 0.5, footprint: [pad_w, pad_h], bolt_span: [bs_x, bs_z] } });
    } else if rear_end == "bumper_horns" || rear_end == "splice_plate" {
        let horn_cols = if rear_end == "splice_plate" { 3 } else { 2 };
        let horn_hole = chamfer_rect_2d(rail_w * 0.28, rail_h * 0.26, 4.0);
        let horn = extrude_beveled("rear_horn", m_hw, chamfer_rect_2d(horn_w * 0.5, horn_h * 0.5, 8.0), if rear_end == "bumper_horns" && dl >= 1 { [horn_hole] } else { [] }, ep_t, 1.8)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([x_rear_end, -hy + 2.0, z_rear_end]);
        parts_buf = push_p(parts_buf, mirror_pair(horn, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        if dl >= 1 {
            let bpts = pattern_rect([x_rear_end, -(hy + ep_t - 2.0), z_rear_end], [0.0, -1.0, 0.0], horn_w, horn_h, 2, horn_cols, n::hi(f_spec.min_edge, 18.0), "grid");
            for bi in 0..bpts.len() {
                parts_buf = push_p(parts_buf, mirror_pair(hex_bolt_washer(`rh_b_${bi}`, m_fast, bpts[bi], [0.0, -1.0, 0.0], fastener_m, dl), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }
        }
        let ex_r = xm_embed_fn.call(x_rear_end);
        let r_beam = extrude_beveled("rear_tie_beam", m_hw, chamfer_rect_2d(ex_r, 34.0, 6.0), 44.0, 1.8)
            .moved([0.0, -hy + 32.0, z_rear_end - 22.0]);
        parts_buf = push_p(parts_buf, r_beam);
        if !(rear_end == "bumper_horns" && front_taper > 0.001) {
            parts_buf = push_p(parts_buf, extrude_beveled("rear_tie_bar", m_hw, chamfer_rect_2d(pad_w * 0.5, pad_h * 0.5, 10.0), ep_t, 1.8)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([0.0, -hy + 2.0, z_rear_end]));
        } else {
            parts_buf = push_p(parts_buf, extrude_beveled("rear_tie_bar", m_hw, chamfer_rect_2d(pad_w * 0.5, pad_h * 0.5, 10.0), ep_t, 1.8)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([0.0, -hy + 2.0, z_rear_end]));
        }
        let bs_x = pad_w - 2.0 * n::hi(f_spec.min_edge, 22.0);
        let bs_z = pad_h - 2.0 * n::hi(f_spec.min_edge, 20.0);
        ports_rec.push(#{ name: "rear_mount", pos: [0.0, -(hy + ep_t - 2.0), z_rear_end], dir: [0.0, -1.0, 0.0], meta: #{ kind: "flange", size: n::lo(pad_w, pad_h), gender: "female", radius: n::lo(pad_w, pad_h) * 0.5, footprint: [pad_w, pad_h], bolt_span: [bs_x, bs_z] } });
    } else {
        let ep = extrude_beveled("rear_ep", m_hw, chamfer_rect_2d(horn_w * 0.5, horn_h * 0.48, 8.0), ep_t, 1.8)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([x_rear_end, -hy + 2.0, z_rear_end]);
        parts_buf = push_p(parts_buf, mirror_pair(ep, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let lug = rail_end_clevis("rear_lug", m_hw, m_fast, [x_rear_end, -(hy + ep_t - 2.0), z_rear_end], -1.0, n::lo(rail_h * 0.78, 128.0), 92.0, dl);
        parts_buf = push_p(parts_buf, mirror_pair(lug, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let rxm_xz = rail_xz_at(rail_path, y_rear_xm);
        let r_pad_y = y_rear_xm - xm_w * 0.48;
        let r_pad = extrude_beveled("rear_end_pad", m_hw, chamfer_rect_2d(pad_w * 0.5, pad_h * 0.5, 10.0), ep_t, 1.6)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([0.0, r_pad_y + 4.0, rxm_xz[1]]);
        parts_buf = push_p(parts_buf, r_pad);
        if dl >= 1 {
            let rpb = pattern_rect([0.0, r_pad_y - ep_t + 4.0, rxm_xz[1]], [0.0, -1.0, 0.0], pad_w, pad_h, 2, 2, 24.0, "corners");
            for bi in 0..rpb.len() {
                parts_buf = push_p(parts_buf, hex_bolt_washer(`rep_b_${bi}`, m_fast, rpb[bi], [0.0, -1.0, 0.0], n::lo(12.0, fastener_m), dl));
            }
        }
        let bs_x = pad_w - 2.0 * n::hi(f_spec.min_edge, 22.0);
        let bs_z = pad_h - 2.0 * n::hi(f_spec.min_edge, 20.0);
        ports_rec.push(#{ name: "rear_mount", pos: [0.0, r_pad_y - ep_t + 4.0, rxm_xz[1]], dir: [0.0, -1.0, 0.0], meta: #{ kind: "flange", size: n::lo(pad_w, pad_h), gender: "female", radius: n::lo(pad_w, pad_h) * 0.5, footprint: [pad_w, pad_h], bolt_span: [bs_x, bs_z] } });
    }

    // ---- 8. Axle / Bogie Saddle Perches (2D-backed downward flanges following tapered rails!)
    let ax_l = n::hi(120.0, rail_w * 1.85);
    let ax_t = 12.0;
    let y_ax_f = hy * 0.62;
    let y_ax_r = -hy * 0.62;
    let ax_fxz = rail_xz_at(rail_path, y_ax_f);
    let ax_rxz = rail_xz_at(rail_path, y_ax_r);
    let z_ax_f = ax_fxz[1] - rail_h * 0.5;
    let z_ax_r = ax_rxz[1] - rail_h * 0.5;
    let pad_ax_f = extrude_beveled("axle_pad_f", m_hw, chamfer_rect_2d(ax_l * 0.45, rail_w * 0.65, 6.0), ax_t, 1.2)
        .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
        .moved([ax_fxz[0], y_ax_f, z_ax_f - ax_t + 2.0]);
    let pad_ax_r = extrude_beveled("axle_pad_r", m_hw, chamfer_rect_2d(ax_l * 0.45, rail_w * 0.65, 6.0), ax_t, 1.2)
        .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
        .moved([ax_rxz[0], y_ax_r, z_ax_r - ax_t + 2.0]);
    parts_buf = push_p(parts_buf, mirror_pair(pad_ax_f, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
    parts_buf = push_p(parts_buf, mirror_pair(pad_ax_r, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

    let ax_wf = ax_fxz[0] * 2.0 + rail_w * 0.60;
    let ax_wr = ax_rxz[0] * 2.0 + rail_w * 0.60;
    ports_rec.push(#{ name: "axle_front", pos: [0.0, y_ax_f, z_ax_f - ax_t + 2.0], dir: [0.0, 0.0, -1.0], meta: #{ kind: "flange", size: n::lo(ax_wf, ax_l), gender: "female", radius: ax_l * 0.5, footprint: [ax_wf, ax_l], bolt_span: [ax_fxz[0] * 2.0, ax_l * 0.64] } });
    ports_rec.push(#{ name: "axle_rear", pos: [0.0, y_ax_r, z_ax_r - ax_t + 2.0], dir: [0.0, 0.0, -1.0], meta: #{ kind: "flange", size: n::lo(ax_wr, ax_l), gender: "female", radius: ax_l * 0.5, footprint: [ax_wr, ax_l], bolt_span: [ax_rxz[0] * 2.0, ax_l * 0.64] } });

    // ---- 9. Open Structural Sites (NO cover slabs hiding I-girders or oak joinery!) + Ground Datum (Z = 0.0)
    let m_raw = model();
    for pp in parts_buf {
        m_raw.add(pp);
    }
    let z_shift = -bounds_of(m_raw)[0][2];
    let m = model();
    for pp in parts_buf {
        m.add(pp.moved([0.0, 0.0, z_shift]));
    }
    for qp in ports_rec {
        m.port(qp.name, [qp.pos[0], qp.pos[1], qp.pos[2] + z_shift], qp.dir, qp.meta);
    }

    let deck_sz_x = gauge - rail_w * 0.35;
    let deck_sz_y = n::hi(260.0, n::lo(520.0, L * 0.16));
    let deck_y_f = if crossmembers == "gusseted_channel" {
        y_mid_f
    } else if crossmembers == "bolstered_timber" {
        bay_mid_y
    } else {
        y_front_xm
    };
    let deck_y_r = y_rear_xm;
    if crossmembers == "gusseted_channel" {
        deck_y_r = y_mid_r;
        deck_top_z_f = rail_xz_at(rail_path, y_mid_f)[1] + rail_h * 0.5;
        deck_top_z_r = rail_xz_at(rail_path, y_mid_r)[1] + rail_h * 0.5;
    } else if crossmembers == "bolstered_timber" {
        deck_top_z_f = rail_xz_at(rail_path, bay_mid_y)[1] + rail_h * 0.5;
        deck_top_z_r = rail_xz_at(rail_path, y_rear_xm)[1] + rail_h * 0.5;
    }
    m.site("deck_front", [0.0, 0.0, 1.0], [0.0, deck_y_f, deck_top_z_f + z_shift], [deck_sz_x, deck_sz_y]);
    m.site("deck_mid", [0.0, 0.0, 1.0], [0.0, bay_mid_y, deck_top_z_m + z_shift], [deck_sz_x, n::hi(180.0, bay_len * 0.65)]);
    m.site("deck_rear", [0.0, 0.0, 1.0], [0.0, deck_y_r, deck_top_z_r + z_shift], [deck_sz_x, deck_sz_y]);
    if belly_site_z != () {
        m.site("belly_bay", [0.0, 0.0, 1.0], [0.0, belly_site_y, belly_site_z + z_shift], belly_site_sz);
    }

    // Place rail_web_r / rail_web_l on a clear solid web bay (never over mid-bay web_holes or kick-up embosses)
    let web_y = if web_holes > 0 && profile == "double_kickup" {
        -hy * 0.67
    } else if web_holes > 0 && profile == "dropped_belly" {
        -hy * 0.72
    } else if web_holes > 0 && profile == "kickup_rear" {
        -hy * 0.70
    } else {
        bay_mid_y
    };
    let web_xz = rail_xz_at(rail_path, web_y);
    let web_outer_x = web_xz[0] + rail_w * 0.5;
    let web_span = if web_holes > 0 && profile != "flat" {
        n::hi(220.0, hy * 0.24)
    } else {
        n::hi(180.0, bay_len * 0.62)
    };
    let web_sz = [web_span, clear_web_h];
    m.site("rail_web_r", [1.0, 0.0, 0.0], [web_outer_x, web_y, web_xz[1] + z_shift], web_sz);
    m.site("rail_web_l", [-1.0, 0.0, 0.0], [-web_outer_x, web_y, web_xz[1] + z_shift], web_sz);

    let b_out = bounds_of(m);
    m.site("base", [0.0, 0.0, -1.0], [0.0, 0.0, b_out[0][2]], [b_out[1][0] - b_out[0][0], b_out[1][1] - b_out[0][1]]);

    m.report("structural_frame", #{
        length: L,
        gauge: gauge,
        rail_h: rail_h,
        rail_w: rail_w,
        wall_t: wall_t,
        section: section,
        profile: profile,
        kickup_h: kickup_h,
        front_taper: front_taper,
        crossmembers: crossmembers,
        cradle: cradle,
        front_end: front_end,
        rear_end: rear_end,
        outriggers: outriggers,
        outrigger_pairs: outrigger_pairs,
        web_holes: web_holes,
        web_pockets: web_pockets,
        fastener_m: fastener_m,
        material_kind: mat_kind,
        detail: dl
    });
    m
}
