// Reusable heavy barrel-knuckle strap hinge with rounded-crown beveled ear cheeks, triangular gusset webs,
// brass bearing washers, tapered round-tipped beveled strap leaf, and washer-headed fasteners.
// Hinge pin axis is centered at [0, 0, 0] along +X; leaf extends toward -Y and pivots UPWARD (+Z) on -open degrees about +X.
import "_works" as n;
import "_standards" as std;
import "_hardware" as hw;

fn help() {
    #{ role: "sub_assembly",
       makes: "a reusable surface-mounted heavy barrel-knuckle strap hinge with rounded beveled ears, gussets, brass bearing washers and tapered swinging leaf",
       fits: #{ kind: "hinge", min: [50, 80, 40], max: [200, 520, 220], styles: ["industrial", "old works"], ports: ["pivot"], swings: true },
       moves: "the tapered strap leaf and barrel knuckle pivot about the X hinge pin",
       units: "mm",
       fields: #{
           leaf_len: "length of moving strap leaf along -Y in mm, 80 to 450 (140)",
           leaf_w: "width of strap leaf along X in mm, 36 to 100 (48)",
           knuckle_r: "outer radius of barrel knuckle in mm, 10 to 24 (14)",
           knuckle_w: "barrel knuckle length along X in mm, 40 to 120 (64)",
           reach: "fixed bracket reach along -Y behind hinge pin in mm, 24 to 120 (52)",
           drop: "fixed bracket drop below hinge pin in mm, 28 to 90 (44)",
           open: "leaf opening angle in degrees, 0 to 120 (0)",
           paint: "paint of ears, bracket, knuckle and leaf (steel)",
           trim: "paint of fastener bolt heads (bright)"
       },
       places: #{
           host_mount: "fixed bracket rear face at Y = -reach facing -Y",
           leaf_mount: "top face of swinging strap leaf facing +Z (swung with leaf)"
       },
       example: #{ leaf_len: 140, leaf_w: 48, knuckle_r: 14, knuckle_w: 64, reach: 52, drop: 44, open: 35, paint: "steel", trim: "bright" } }
}

fn make(s) {
    n::fields(s, ["leaf_len", "leaf_w", "knuckle_r", "knuckle_w", "reach", "drop", "open", "paint", "trim"]);
    let ll = n::opt(s, "leaf_len", 140.0);
    let lw = n::opt(s, "leaf_w", 48.0);
    let kr = n::opt(s, "knuckle_r", 14.0);
    let kw = n::opt(s, "knuckle_w", 64.0);
    let reach = n::opt(s, "reach", 52.0);
    let drop = n::opt(s, "drop", 44.0);
    let deg = n::opt(s, "open", 0.0);
    if ll < 80.0 || ll > 450.0 { throw `leaf_len must be 80..450 mm, not ${ll}`; }
    if lw < 36.0 || lw > 100.0 { throw `leaf_w must be 36..100 mm, not ${lw}`; }
    if kr < 10.0 || kr > 24.0 { throw `knuckle_r must be 10..24 mm, not ${kr}`; }
    if kw < 40.0 || kw > 120.0 { throw `knuckle_w must be 40..120 mm, not ${kw}`; }
    if reach < 24.0 || reach > 120.0 { throw `reach must be 24..120 mm, not ${reach}`; }
    if drop < kr + 18.0 || drop > 90.0 { throw `drop must be ${kr + 18.0}..90 mm, not ${drop}`; }
    if deg < 0.0 || deg > 120.0 { throw `open must be 0..120 degrees, not ${deg}`; }

    let mp = n::paint(n::opt(s, "paint", "steel"));
    let bs = n::paint(n::opt(s, "trim", "bright"));
    let dl = detail_level();
    let ear_t = std::style_scale(16.0, 1.15, 1.25);
    let leaf_t = std::style_scale(14.0, 1.15, 1.25);
    let plate_t = std::style_scale(16.0, 1.15, 1.25);

    // Ensure barrel span covers at least leaf_w so rotating leaf clears ears mathematically at every angle 0..120 deg
    let eff_kw = n::hi(kw, lw);
    let washer_t = if dl >= 1 { 1.6 } else { 0.0 };
    let ear_gap = 0.15 + washer_t; // inner brass bearing washer leaves 0.15 mm clearance to knuckle
    let ear_x = eff_kw / 2.0 + ear_gap + ear_t / 2.0;
    let brk_w = eff_kw + 2.0 * (ear_gap + ear_t);

    let m = model();
    let fixed = [];
    let mv = [];

    // ---- 1. Fixed lower beveled mounting bracket, rounded-crown ear cheeks, gussets & brass bearing washers
    let brk_y0 = -reach;
    let brk_y1 = kr + 6.0;
    let brk_d = brk_y1 - brk_y0;
    let brk_yc = (brk_y0 + brk_y1) / 2.0;
    if dl >= 1 {
        fixed.push(hw::bevel_box("bracket_plate", mp, [0.0, brk_yc, -drop + plate_t / 2.0], brk_w, brk_d, plate_t, 2.2));
    } else {
        fixed.push(n::crate("bracket_plate", mp, [0.0, brk_yc, -drop + plate_t / 2.0], brk_w, brk_d, plate_t));
    }

    let ear_top = kr * 0.55;
    let ear_z0 = -drop + plate_t - 4.0;
    let ear_h = ear_top - ear_z0;
    let ear_d = kr * 2.0 + 4.0;
    for g in [-1.0, 1.0] {
        if dl >= 1 {
            // Chamfered top-corner ear cheek profile in YZ, extruded along X
            let ey = ear_d / 2.0;
            let raw_ear = [[-ey, ear_z0], [ey, ear_z0], [ey, ear_top], [-ey, ear_top]];
            let ear_prof = fillet_poly(raw_ear, n::lo(6.0, ear_h * 0.25), 2);
            let ear_p = extrude_beveled(`ear_${g}`, mp, ear_prof, ear_t, 1.8)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                .moved([g * ear_x - ear_t / 2.0, 0.0, 0.0]);
            fixed.push(ear_p);
            // Thin brass bearing washer on inner face of ear (0.15 mm clearance to rotating knuckle)
            let wx = g * (eff_kw / 2.0 + 0.15 + washer_t * 0.5);
            fixed.push(rod(`ear_washer_${g}`, n::brass(), [wx - g * washer_t * 0.5, 0.0, 0.0], [wx + g * washer_t * 0.5, 0.0, 0.0], kr * 0.86, 16));
            // External hinge pin end cap on outer face of ear
            let px = g * (ear_x + ear_t / 2.0);
            fixed.push(rod(`pin_cap_${g}`, bs, [px - g * 1.5, 0.0, 0.0], [px + g * 4.5, 0.0, 0.0], kr * 0.52, 12));
        } else {
            fixed.push(n::crate(`ear_${g}`, mp, [g * ear_x, 0.0, ear_z0 + ear_h / 2.0], ear_t, ear_d, ear_h));
        }
        // Rear anchor bolts on bracket plate
        fixed.append(hw::bolt_washer(`brk_bolt_${g}`, bs, [g * (brk_w * 0.30), brk_y0 + 16.0, -drop + plate_t], [0.0, 0.0, 1.0], 15.0, 8.5));
    }
    // Triangular chamfered gusset webs linking ear cheeks back to Y = -reach
    if reach > kr + 10.0 {
        let gw_d = reach - kr * 0.55;
        let gus_h = n::lo(24.0, ear_h * 0.65);
        for g in [-1.0, 1.0] {
            if dl >= 1 {
                // Gusset rises at back of ear (-kr * 0.55) and slopes down toward -reach
                let gp = hw::gusset_yz(`ear_web_${g}`, mp, [g * ear_x, -kr * 0.55, -drop + plate_t - 1.5], gw_d, gus_h, ear_t * 0.85, 1.2)
                    .mirrored([0.0, -kr * 0.55, 0.0], [0.0, 1.0, 0.0]);
                fixed.push(gp);
            } else {
                let gw_yc = -reach + gw_d / 2.0;
                fixed.push(n::crate(`ear_web_${g}`, mp, [g * ear_x, gw_yc, -drop + plate_t + 8.0], ear_t, gw_d + 4.0, 18.0));
            }
        }
    }

    // ---- 2. Moving barrel knuckle + tapered, round-tipped beveled strap leaf
    mv.push(rod("knuckle", mp, [-eff_kw / 2.0, 0.0, 0.0], [eff_kw / 2.0, 0.0, 0.0], kr, if dl >= 2 { 24 } else { 12 }));
    let leaf_z = kr * 0.55;
    if dl >= 1 {
        let tip_w = lw * 0.78;
        let strap_raw = [[-lw / 2.0, 0.0], [lw / 2.0, 0.0], [tip_w / 2.0, -ll], [-tip_w / 2.0, -ll]];
        let strap_prof = fillet_poly(strap_raw, tip_w * 0.36, if dl >= 2 { 4 } else { 2 });
        mv.push(extrude_beveled("leaf", mp, strap_prof, leaf_t, 2.0).moved([0.0, 0.0, leaf_z]));
    } else {
        mv.push(n::crate("leaf", mp, [0.0, -ll / 2.0, leaf_z + leaf_t / 2.0], lw, ll, leaf_t));
    }
    let nb = if ll >= 220.0 { 3 } else { 2 };
    for i in 0..nb {
        let by = -ll * (0.34 + 0.48 * i.to_float() / (nb - 1).to_float());
        mv.append(hw::bolt_washer(`leaf_bolt_${i}`, bs, [0.0, by, leaf_z + leaf_t], [0.0, 0.0, 1.0], 13.5, 7.5));
    }

    let ang = -deg;
    let turned = [];
    for p in mv { turned.push(p.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], ang)); }
    m.add(fixed);
    m.add(turned);
    m.turns(turned, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -ang, -120.0 - ang);
    m.port("pivot", [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], #{ kind: "hinge_pivot", size: 2.0 * kr, gender: "sym", radius: kr });
    m.site("host_mount", [0.0, -1.0, 0.0], [0.0, brk_y0, -drop + plate_t / 2.0], [brk_w, plate_t]);
    m.site("leaf_mount", [0.0, 0.0, 1.0], [0.0, -ll / 2.0, leaf_z + leaf_t], [lw, ll]);
    m.swing("leaf_mount", [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], ang);
    m.report("strap_hinge", #{ leaf_len: ll, leaf_w: lw, knuckle_r: kr, knuckle_w: eff_kw, open_deg: deg, detail: dl });
    m
}
