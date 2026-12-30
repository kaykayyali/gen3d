// Universal vertical structural post / pole / pedestal source part (System 1 of 4; D-10, D-11, D-14, D-15).
// Pure vertical load-bearing member ONLY: zero hardcoded bracket arms, luminaires, cross-arms, or signs.
// Stands upright along +Z from Z = 0 to Z = height, centered at (0, 0).
import "_works" as n;

fn help() {
    #{ role: "sub_assembly",
       makes: "a universal vertical structural post, pole, or pedestal (round, octagonal, hex, square_chamfered, fluted, or h_beam) with flanged plate, molded plinth, concrete collar, or timber saddle shoe, optional recessed handhole, and tenon/flange/socket/cap top termination",
       fits: #{ kind: "structural_post", min: [160, 160, 600], max: [1200, 1200, 12000], styles: ["industrial", "civil", "sci-fi", "frontier"], ports: ["base", "top"] },
       units: "mm",
       fields: #{
           height: "total height from Z = 0 to top port plane in mm, 600 to 12000 (6000)",
           base_r: "outer shaft radius or half-width at base in mm, 40 to 280 (120)",
           top_r: "optional upper shaft radius in mm, 24 to base_r (0.54*base_r tapered, 0.78*base_r stepped, base_r straight)",
           section: "cross-section: round, octagonal, hex, square_chamfered, fluted, or h_beam (octagonal)",
           profile: "axial transition: tapered, stepped, or straight (tapered)",
           base_kind: "base assembly: flanged_plate, pedestal_plinth, concrete_collar, or timber_shoe (flanged_plate)",
           material_kind: "shaft material: galv_steel, painted_steel, cast_iron, concrete, or timber (galv_steel)",
           handhole: "access opening: none, recessed_oval, or recessed_rect (recessed_oval; none for timber)",
           top_kind: "top termination: tenon, flange, socket, or cap (tenon)",
           mount_rings: "optional array of fractional (0..1) or absolute mm heights for clamp collar bands ([])",
           ring_band: "true to draw solid clamp collar band and ears at mount_rings; false emits bare-shaft datum ports for external clamp_collar (true)",
           radial_sites: "true to emit face_<i>_back/_left/_right sites in addition to face_<i>_front (false)",
           paint: "optional paint override name from _works palette",
           trim: "optional fastener/hardware trim paint override (bright)"
       },
       places: #{
           base: "base mating port at Z = 0 facing -Z",
           top: "top termination port at Z = height facing +Z",
           face_0_front: "unobstructed tangent mounting site facing -Y at operator reach (<= 1.9 m)",
           service_front: "operator/service reach mounting site facing -Y (0.9..1.9 m)",
           sign_front: "pedestrian-clearance mid-mast signage site facing -Y (2.2..3.4 m when height >= 3 m)",
           crest_front: "upper structural mast mounting site facing -Y near top of shaft (luminaires, arms, cameras)"
       },
       example: #{ height: 6000, base_r: 120, section: "octagonal", profile: "tapered", base_kind: "flanged_plate", material_kind: "galv_steel", handhole: "recessed_oval", top_kind: "tenon" } }
}

// 2D CCW chamfered rectangle outline centered at (0, 0).
fn chamfer_rect(hx, hy, c) {
    let cc = n::lo(c, n::lo(hx, hy) * 0.45);
    [
        [hx - cc, -hy], [hx, -hy + cc],
        [hx, hy - cc], [hx - cc, hy],
        [-hx + cc, hy], [-hx, hy - cc],
        [-hx, -hy + cc], [-hx + cc, -hy]
    ]
}

// 2D CCW circle outline of radius `r` with `n` points.
fn circle2d(r, sides) {
    let pts = [];
    for i in 0..sides {
        let a = 2.0 * PI() * i.to_float() / sides.to_float();
        pts.push([r * a.cos(), r * a.sin()]);
    }
    pts
}

// 2D CCW cross-section outline for every supported structural_post section.
// Octagonal/hex are rotated so flat faces align strictly with ±Y (for clean face_0_front tangent sites).
fn section_outline(section, r, dl) {
    if section == "octagonal" {
        let pts = [];
        for i in 0..8 {
            let a = PI() / 8.0 + 2.0 * PI() * i.to_float() / 8.0;
            pts.push([r * a.cos(), r * a.sin()]);
        }
        return pts;
    }
    if section == "hex" {
        let pts = [];
        for i in 0..6 {
            let a = PI() / 6.0 + 2.0 * PI() * i.to_float() / 6.0;
            pts.push([r * a.cos(), r * a.sin()]);
        }
        return pts;
    }
    if section == "square_chamfered" {
        return chamfer_rect(r, r, r * 0.14);
    }
    if section == "round" {
        let sides = if dl >= 2 { 32 } else if dl == 1 { 20 } else { 12 };
        return circle2d(r, sides);
    }
    if section == "fluted" {
        let nf = if dl >= 2 { 12 } else if dl == 1 { 10 } else { 8 };
        // Enough arc segments per concave flute so turn angle stays < 40 deg crease angle at dl >= 1
        let arc_n = if dl >= 2 { 6 } else if dl == 1 { 5 } else { 4 };
        let dth = 2.0 * PI() / nf.to_float();
        let half_flute = dth * 0.34;
        let depth = n::lo(r * 0.11, r * (half_flute).sin() * 0.72);
        let pts = [];
        for i in 0..nf {
            let mid = PI() / 2.0 + dth * i.to_float();
            // Outer flat arris ridge before flute
            let a_start = mid - half_flute;
            let a_end = mid + half_flute;
            for k in 0..=arc_n {
                let t = k.to_float() / arc_n.to_float();
                let a = a_start + (a_end - a_start) * t;
                // Smooth concave semicircular dip
                let dip = (PI() * t).sin();
                let ri = r - depth * dip;
                pts.push([ri * a.cos(), ri * a.sin()]);
            }
        }
        return pts;
    }
    // h_beam: 12-point CCW rolled wide-flange section (full 2*r flange width facing ±Y)
    let tf = n::hi(10.0, n::lo(28.0, r * 0.16));
    let hw = n::hi(4.0, n::lo(10.0, r * 0.055));
    [
        [-r, -r], [r, -r], [r, -r + tf],
        [hw, -r + tf], [hw, r - tf],
        [r, r - tf], [r, r], [-r, r],
        [-r, r - tf], [-hw, r - tf],
        [-hw, -r + tf], [-r, -r + tf]
    ]
}

// Flat-face radial distance along -Y for exact Site & handhole seating.
fn flat_dist(r, section) {
    if section == "octagonal" { r * (PI() / 8.0).cos() }
    else if section == "hex" { r * (PI() / 6.0).cos() }
    else { r }
}

// Unobstructed tangent Site width facing -Y.
fn site_width(r, section) {
    if section == "h_beam" { 2.0 * r }
    else if section == "octagonal" { 2.0 * r * (PI() / 8.0).sin() }
    else if section == "hex" { r }
    else if section == "square_chamfered" { 2.0 * (r - r * 0.14) }
    else { 2.0 * r * 0.85 }
}

// Axial radius at height z.
fn radius_at(z, profile, base_r, top_r, shaft_z0, shaft_z1, step_z) {
    if profile == "straight" { return base_r; }
    if profile == "stepped" {
        return if z < step_z { base_r } else { top_r };
    }
    let span = n::hi(1.0, shaft_z1 - shaft_z0);
    let t = (z - shaft_z0) / span;
    if t < 0.0 { t = 0.0; }
    if t > 1.0 { t = 1.0; }
    base_r + (top_r - base_r) * t
}

// Pick nearest valid ISO metric fastener diameter <= target_m.
fn pick_metric(target_m) {
    if target_m >= 24.0 { 24.0 }
    else if target_m >= 20.0 { 20.0 }
    else if target_m >= 16.0 { 16.0 }
    else if target_m >= 12.0 { 12.0 }
    else if target_m >= 10.0 { 10.0 }
    else if target_m >= 8.0 { 8.0 }
    else { 6.0 }
}

fn build_shaft_segment(nm, mat, section, r0, r1, z0, z1, dl) {
    let h = z1 - z0;
    if h <= 1.0 { throw `shaft segment ${nm} height must be > 1 mm, not ${h}`; }
    // H-beam is concave/non-star-shaped -> always use ear-clipped extrude
    if section == "h_beam" {
        return extrude(nm, mat, section_outline("h_beam", r0, dl), h).moved([0.0, 0.0, z0]);
    }
    if (r0 - r1).abs() < 1e-4 && section == "fluted" {
        return extrude(nm, mat, section_outline("fluted", r0, dl), h).moved([0.0, 0.0, z0]);
    }
    let o0 = section_outline(section, r0, dl);
    let o1 = section_outline(section, r1, dl);
    loft(nm, mat, [[o0, z0], [o1, z1]])
}

fn make(s) {
    n::fields(s, [
        "height", "base_r", "top_r", "section", "profile",
        "base_kind", "material_kind", "handhole", "top_kind",
        "mount_rings", "ring_band", "radial_sites", "paint", "trim"
    ]);

    let height = n::opt(s, "height", 6000.0);
    let base_r = n::opt(s, "base_r", 120.0);
    let section = n::opt(s, "section", "octagonal");
    let profile = n::opt(s, "profile", "tapered");
    let base_kind = n::opt(s, "base_kind", "flanged_plate");
    let mat_kind = n::opt(s, "material_kind", "galv_steel");
    let def_hh = if mat_kind == "timber" { "none" } else { "recessed_oval" };
    let handhole = n::opt(s, "handhole", def_hh);
    let top_kind = n::opt(s, "top_kind", "tenon");
    let radial_sites = if s.contains("radial_sites") && s.radial_sites != () { s.radial_sites } else { false };
    let ring_band = if s.contains("ring_band") && s.ring_band != () {
        if s.ring_band.type_of() != "bool" {
            throw `structural_post: ring_band must be a boolean (got ${s.ring_band})`;
        }
        s.ring_band
    } else { true };

    // ---- 1. Strict parameter validation & actionable refusals
    if height < 600.0 || height > 12000.0 {
        throw `structural_post: height must be 600..12000 mm (got ${height})`;
    }
    if base_r < 40.0 || base_r > 280.0 {
        throw `structural_post: base_r must be 40..280 mm (got ${base_r})`;
    }
    if !["round", "octagonal", "hex", "square_chamfered", "fluted", "h_beam"].contains(section) {
        throw `structural_post: unknown section '${section}'; expected round, octagonal, hex, square_chamfered, fluted, or h_beam`;
    }
    if !["tapered", "stepped", "straight"].contains(profile) {
        throw `structural_post: unknown profile '${profile}'; expected tapered, stepped, or straight`;
    }
    if !["flanged_plate", "pedestal_plinth", "concrete_collar", "timber_shoe"].contains(base_kind) {
        throw `structural_post: unknown base_kind '${base_kind}'; expected flanged_plate, pedestal_plinth, concrete_collar, or timber_shoe`;
    }
    if !["galv_steel", "painted_steel", "cast_iron", "concrete", "timber"].contains(mat_kind) {
        throw `structural_post: unknown material_kind '${mat_kind}'; expected galv_steel, painted_steel, cast_iron, concrete, or timber`;
    }
    if !["none", "recessed_oval", "recessed_rect"].contains(handhole) {
        throw `structural_post: unknown handhole '${handhole}'; expected none, recessed_oval, or recessed_rect`;
    }
    if !["tenon", "flange", "socket", "cap"].contains(top_kind) {
        throw `structural_post: unknown top_kind '${top_kind}'; expected tenon, flange, socket, or cap`;
    }

    let def_top_r = if profile == "straight" { base_r }
        else if profile == "stepped" { n::hi(24.0, base_r * 0.78) }
        else { n::hi(24.0, base_r * 0.54) };
    let top_r = if s.contains("top_r") && s.top_r != () { num(s.top_r) } else { def_top_r };
    if top_r < 24.0 || top_r > base_r {
        throw `structural_post: top_r (${top_r} mm) must be within 24..${base_r} mm (base_r)`;
    }
    if profile == "straight" && (top_r - base_r).abs() > 0.01 {
        throw `structural_post: profile 'straight' requires top_r (${top_r} mm) == base_r (${base_r} mm)`;
    }
    if handhole != "none" && mat_kind == "timber" {
        throw `structural_post: invalid combo material_kind 'timber' with handhole '${handhole}'; solid timber poles cannot carry recessed steel handhole pockets`;
    }
    if base_kind == "timber_shoe" && (mat_kind == "concrete" || mat_kind == "cast_iron") {
        throw `structural_post: invalid combo base_kind 'timber_shoe' with material_kind '${mat_kind}'; saddle shoes clamp timber/steel posts only`;
    }
    if section == "h_beam" && (mat_kind == "timber" || mat_kind == "concrete" || profile == "tapered") {
        throw `structural_post: invalid combo section 'h_beam' with material_kind '${mat_kind}' and profile '${profile}'; rolled H-beams must be straight/stepped metal`;
    }
    if section == "fluted" && mat_kind == "timber" {
        throw `structural_post: invalid combo section 'fluted' with material_kind 'timber'`;
    }
    if section == "fluted" && handhole == "recessed_rect" && base_r < 75.0 {
        throw `structural_post: section 'fluted' with handhole 'recessed_rect' requires base_r >= 75 mm (got ${base_r} mm) to clear flutes`;
    }

    // ---- 2. Lean semantic materials (<= 4 per post; verified materials.yaml `of` substances)
    let m_primary = if s.contains("paint") && s.paint != () {
        n::paint(s.paint)
    } else if mat_kind == "galv_steel" {
        mat("M_Post_Galv", [0.46, 0.48, 0.50], 0.90, 0.42, "galvanized")
    } else if mat_kind == "painted_steel" {
        mat("M_Post_Painted", [0.16, 0.20, 0.23], 0.25, 0.44, "powder_coat")
    } else if mat_kind == "cast_iron" {
        mat("M_Post_CastIron", [0.08, 0.085, 0.09], 0.72, 0.58, "cast_iron")
    } else if mat_kind == "concrete" {
        mat("M_Post_Concrete", [0.40, 0.39, 0.36], 0.0, 0.88, "precast_concrete")
    } else {
        mat("M_Post_Timber", [0.22, 0.14, 0.08], 0.0, 0.76, "wood")
    };

    let m_hw = if mat_kind == "galv_steel" {
        m_primary
    } else if mat_kind == "timber" || mat_kind == "concrete" {
        mat("M_Post_GalvHW", [0.46, 0.48, 0.50], 0.90, 0.42, "galvanized")
    } else {
        mat("M_Post_SteelHW", [0.14, 0.15, 0.16], 0.88, 0.46, "steel")
    };

    let m_fast = if s.contains("trim") && s.trim != () {
        n::paint(s.trim)
    } else {
        mat("M_Post_Fastener", [0.64, 0.65, 0.66], 1.0, 0.28, "ground_steel")
    };

    let m_pad = if mat_kind == "concrete" {
        m_primary
    } else {
        mat("M_Post_ConcretePad", [0.42, 0.41, 0.38], 0.0, 0.88, "precast_concrete")
    };

    let m_gasket = mat("M_Post_Gasket", [0.03, 0.03, 0.035], 0.0, 0.86, "rubber");

    let dl = detail_level();
    let m = model();

    // ---- 3. Compute zone heights
    let top_clear = if top_kind == "tenon" { 130.0 }
        else if top_kind == "flange" { 48.0 }
        else if top_kind == "socket" { 105.0 }
        else { 45.0 };
    let shaft_z1 = height - if top_kind == "tenon" { 110.0 }
        else if top_kind == "flange" { n::hi(16.0, n::lo(26.0, top_r * 0.20)) }
        else if top_kind == "socket" { 80.0 }
        else { n::hi(18.0, top_r * 0.28) };

    let bp_hw = n::hi(base_r * 1.95, base_r + 80.0);
    let bp_span = bp_hw * 2.0;
    let bp_outer_r = bp_hw;
    let shaft_z0 = 0.0;
    let base_clear = 0.0;

    // ---- 4. Base assemblies (using shape::layout & shape::fastener directly)
    if base_kind == "flanged_plate" {
        let m_size = if base_r >= 95.0 { 20.0 } else if base_r >= 65.0 { 16.0 } else { 12.0 };
        let spec = iso_bolt_spec(m_size);
        let use_cbore = (section == "h_beam") || (mat_kind == "painted_steel");
        let bp_t = n::hi(22.0, n::lo(36.0, base_r * 0.24));
        // Ensure counterbore pocket never breaks through underside (flange_t >= socket_k + 2 mm)
        if use_cbore {
            bp_t = n::hi(bp_t, spec.socket_k + 4.0);
        }
        let bp_cham = bp_hw * 0.14;
        let bp_out = chamfer_rect(bp_hw, bp_hw, bp_cham);
        let bp = if dl >= 1 {
            extrude_beveled("baseplate", m_hw, bp_out, bp_t, n::lo(3.0, bp_t * 0.12))
        } else {
            extrude("baseplate", m_hw, bp_out, bp_t)
        };

        // Inset must clear both chamfered edge (min_edge) and shaft/gussets
        let inset = n::hi(spec.min_edge + 10.0, bp_hw * 0.22);
        let bolt_pts = pattern_rect([0.0, 0.0, bp_t], [0.0, 0.0, 1.0], bp_span, bp_span, 2, 2, inset, "corners");
        validate_fastener_pattern_rect(bolt_pts, m_size, bp_hw, bp_hw);

        if use_cbore {
            let cutters = [];
            for i in 0..bolt_pts.len() {
                let sc = socket_cap(`base_sc_${i}`, m_fast, bolt_pts[i], [0.0, 0.0, 1.0], m_size, true, dl);
                if sc.cutter != () { cutters.push(sc.cutter); }
                m.add(sc.parts);
            }
            if cutters.len() > 0 {
                bp = cut(bp, cutters);
            }
        } else {
            for i in 0..bolt_pts.len() {
                m.add(anchor_stud(`base_stud_${i}`, m_fast, bolt_pts[i], [0.0, 0.0, 1.0], m_size, m_size * 0.65, false, dl));
            }
        }
        m.add(bp);

        // 4 radial stiffener gussets straddling the 45°/135°/225°/315° corner fasteners
        let gus_h = n::hi(120.0, n::lo(base_r * 1.9, height * 0.16));
        let gus_t = n::hi(10.0, n::lo(18.0, base_r * 0.13));
        if section == "h_beam" {
            // Flange gussets along ±Y (attached to outer flange faces) + web gussets along ±X (attached to web)
            let web_hw = n::hi(4.0, n::lo(10.0, base_r * 0.055));
            let f_reach = n::hi(32.0, bp_hw - base_r - 22.0);
            let f_flat = n::hi(8.0, f_reach * 0.22);
            let f_prof = [[base_r - 6.0, 0.0], [base_r + f_reach, 0.0], [base_r + f_reach, f_flat], [base_r + f_flat * 0.5, gus_h], [base_r - 6.0, gus_h]];
            let fg_y = (if dl >= 1 { extrude_beveled("base_gusset_f", m_hw, f_prof, gus_t, n::lo(2.0, gus_t * 0.18)) } else { extrude("base_gusset_f", m_hw, f_prof, gus_t) })
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                .moved([-gus_t * 0.5, 0.0, bp_t - 2.0]);
            m.add(mirror_pair(fg_y, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]));

            let w_reach = n::hi(40.0, bp_hw - web_hw - 22.0);
            let w_flat = n::hi(8.0, w_reach * 0.18);
            let w_prof = [[web_hw - 2.0, 0.0], [web_hw + w_reach, 0.0], [web_hw + w_reach, w_flat], [web_hw + w_flat * 0.5, gus_h], [web_hw - 2.0, gus_h]];
            let wg_x = (if dl >= 1 { extrude_beveled("base_gusset_w", m_hw, w_prof, gus_t, n::lo(2.0, gus_t * 0.18)) } else { extrude("base_gusset_w", m_hw, w_prof, gus_t) })
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([0.0, gus_t * 0.5, bp_t - 2.0]);
            m.add(mirror_pair(wg_x, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        } else {
            let gus_reach = n::hi(32.0, bp_hw - base_r - 22.0);
            let gus_flat = n::hi(8.0, gus_reach * 0.22);
            let gus_prof = [[base_r - 6.0, 0.0], [base_r + gus_reach, 0.0], [base_r + gus_reach, gus_flat], [base_r + gus_flat * 0.5, gus_h], [base_r - 6.0, gus_h]];
            let gus_base = if dl >= 1 {
                extrude_beveled("base_gusset", m_hw, gus_prof, gus_t, n::lo(2.0, gus_t * 0.18))
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .moved([0.0, gus_t * 0.5, bp_t - 2.0])
            } else {
                extrude("base_gusset", m_hw, gus_prof, gus_t)
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .moved([0.0, gus_t * 0.5, bp_t - 2.0])
            };
            m.add(array_radial(gus_base, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 4, 0.0));
        }

        bp_outer_r = (bp_hw - bp_cham * 0.5) * 1.414;
        shaft_z0 = bp_t - 4.0;
        base_clear = bp_t + gus_h + 24.0;
    } else if base_kind == "pedestal_plinth" {
        let plinth_h = n::hi(180.0, n::lo(780.0, height * 0.17));
        let bp_r = base_r * 1.90;
        let pad_h = 28.0;
        let collar_h = n::hi(30.0, base_r * 0.30);
        let neck_r = base_r * 1.24;
        let drum_lo = base_r * 1.48;
        let drum_hi = base_r * 1.36;
        let m_size = pick_metric(base_r * 0.16);
        let spec = iso_bolt_spec(m_size);
        let bolt_r = n::lo(bp_r - spec.min_edge - 8.0, bp_r * 0.80);

        // Classic 8-sided octagon: vertices at 0°,45°,90°... so flat faces center on 22.5°,67.5°...
        // matching pattern_circle(count=8) default phase_deg=22.5° dead-center on every flat.
        let oct_ring = |rr| {
            let pts = [];
            for oi in 0..8 {
                let oa = 2.0 * PI() * oi.to_float() / 8.0;
                pts.push([rr * oa.cos(), rr * oa.sin()]);
            }
            pts
        };

        let skirt_top = plinth_h - collar_h;
        let h_span = n::hi(80.0, skirt_top - pad_h);

        // 1. Chamfered octagonal base flange pad
        m.add(loft("plinth_pad", m_primary, [
            [oct_ring.call(bp_r), 0.0],
            [oct_ring.call(bp_r), pad_h - 6.0],
            [oct_ring.call(bp_r - 8.0), pad_h]
        ]));

        // 8 straddling fasteners via default pattern_circle phase_deg (22.5°) centered on the 8 flats
        let bolt_ring = pattern_circle([0.0, 0.0, pad_h], [0.0, 0.0, 1.0], bolt_r, 8);
        let bolt_pts = bolt_ring.map(|item| item.pos);
        validate_fastener_pattern_circle(bolt_pts, m_size, bp_r * (PI() / 8.0).cos());
        for i in 0..bolt_pts.len() {
            m.add(hex_bolt_washer(`plinth_b_${i}`, m_fast, bolt_pts[i], [0.0, 0.0, 1.0], m_size, dl));
        }

        // 2. Stepped lower torus / molding ring (separate loft -> crisp 90° horizontal creases)
        let z_foot = pad_h + h_span * 0.14;
        let z_bead = z_foot + n::hi(14.0, h_span * 0.07);
        m.add(loft("plinth_foot", m_primary, [
            [oct_ring.call(bp_r * 0.74), pad_h - 2.0],
            [oct_ring.call(bp_r * 0.74), z_foot]
        ]));
        m.add(loft("plinth_torus", m_primary, [
            [oct_ring.call(bp_r * 0.76), z_foot - 2.0],
            [oct_ring.call(bp_r * 0.76), z_bead - 5.0],
            [oct_ring.call(drum_lo + 4.0), z_bead + 2.0]
        ]));

        // 3. Gently tapered octagonal pedestal drum
        let z_cap0 = pad_h + h_span * 0.78;
        m.add(loft("plinth_drum", m_primary, [
            [oct_ring.call(drum_lo), z_bead - 2.0],
            [oct_ring.call(drum_hi), z_cap0 + 2.0]
        ]));

        // 4. Upper astragal / capital molding ring with crisp shelf steps
        let z_cap1 = z_cap0 + n::hi(16.0, h_span * 0.09);
        m.add(loft("plinth_astragal", m_primary, [
            [oct_ring.call(drum_hi + 10.0), z_cap0 - 2.0],
            [oct_ring.call(drum_hi + 10.0), z_cap1],
            [oct_ring.call(neck_r), z_cap1 + (skirt_top - z_cap1) * 0.35]
        ]));
        m.add(loft("plinth_neck", m_primary, [
            [oct_ring.call(neck_r), z_cap1],
            [oct_ring.call(neck_r), skirt_top + 2.0]
        ]));

        // 5. Crisp-creased octagonal transition collar overlapping 3 mm into plinth cap AND shaft
        // Two stepped sharp-edged bands (90° shelf creases, no shallow slope -> zero smooth-shading darkening)
        let col_mid_z = skirt_top + collar_h * 0.50;
        m.add(loft("plinth_collar_lo", m_hw, [
            [oct_ring.call(neck_r + 8.0), skirt_top - 3.0],
            [oct_ring.call(neck_r + 8.0), col_mid_z]
        ]));
        m.add(loft("plinth_collar_hi", m_hw, [
            [oct_ring.call(base_r + 12.0), col_mid_z - 3.0],
            [oct_ring.call(base_r + 12.0), plinth_h + 14.0]
        ]));

        bp_outer_r = bp_r;
        shaft_z0 = plinth_h - 3.0;
        base_clear = plinth_h + 38.0;
    } else if base_kind == "concrete_collar" {
        let pier_h = n::hi(160.0, n::lo(520.0, height * 0.10));
        let pier_r = base_r * 1.80;
        let sides = if dl >= 2 { 28 } else if dl == 1 { 18 } else { 12 };
        m.add(lathe("concrete_pier", m_pad, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, 0.0],
            [pier_r, 0.0],
            [pier_r, pier_h - 24.0],
            [pier_r * 0.88, pier_h],
            [0.0, pier_h]
        ], sides));
        // Anchor flange ring embracing shaft
        let fl_r = base_r * 1.48;
        let fl_t = 22.0;
        m.add(lathe("collar_flange", m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, pier_h - 3.0],
            [fl_r, pier_h - 3.0],
            [fl_r, pier_h + fl_t - 3.0],
            [fl_r - 3.0, pier_h + fl_t],
            [0.0, pier_h + fl_t]
        ], sides));
        let m_size = pick_metric(base_r * 0.13);
        let spec = iso_bolt_spec(m_size);
        let bolt_r = n::lo(fl_r - spec.min_edge - 4.0, (fl_r + base_r) * 0.5);
        let b_ring = pattern_circle([0.0, 0.0, pier_h + fl_t], [0.0, 0.0, 1.0], bolt_r, 6);
        let b_pts = b_ring.map(|item| item.pos);
        validate_fastener_pattern_circle(b_pts, m_size, fl_r);
        for i in 0..b_pts.len() {
            m.add(hex_bolt_washer(`collar_b_${i}`, m_fast, b_pts[i], [0.0, 0.0, 1.0], m_size, dl));
        }

        bp_outer_r = pier_r;
        shaft_z0 = pier_h - 18.0;
        base_clear = pier_h + fl_t + 36.0;
    } else {
        // timber_shoe: concrete footing pad + galvanized U-channel saddle + cross through-bolts (mirror_pair)
        let pad_h = n::hi(140.0, n::lo(320.0, height * 0.08));
        let pad_r = base_r * 1.75;
        let sides = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 10 };
        m.add(lathe("shoe_pad", m_pad, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, 0.0],
            [pad_r, 0.0],
            [pad_r, pad_h - 18.0],
            [pad_r * 0.90, pad_h],
            [0.0, pad_h]
        ], sides));

        let shoe_t = 14.0;
        let shoe_hw = base_r + 48.0;
        let shoe_out = chamfer_rect(shoe_hw, base_r * 0.85, 16.0);
        m.add(extrude("shoe_plate", m_hw, shoe_out, shoe_t).moved([0.0, 0.0, pad_h - 2.0]));

        let m_base = pick_metric(base_r * 0.12);
        let spec_b = iso_bolt_spec(m_base);
        let b_inset = n::hi(spec_b.min_edge + 2.0, 20.0);
        let b_pts = pattern_rect([0.0, 0.0, pad_h + shoe_t - 2.0], [0.0, 0.0, 1.0], shoe_hw * 2.0, base_r * 1.70, 2, 2, b_inset, "corners");
        validate_fastener_pattern_rect(b_pts, m_base, shoe_hw, base_r * 0.85);
        for i in 0..b_pts.len() {
            m.add(anchor_stud(`shoe_anch_${i}`, m_fast, b_pts[i], [0.0, 0.0, 1.0], m_base, m_base * 0.6, false, dl));
        }

        // U-saddle vertical ears wrapped tightly against ±X timber butt sides via mirror_pair
        let ear_t = 10.0;
        let ear_h = n::hi(180.0, n::lo(340.0, base_r * 2.2));
        let ear_w = base_r * 1.32;
        let ear_z0 = pad_h + shoe_t - 4.0;
        let ear_pos = block("shoe_ear", m_hw, [base_r - 3.0, -ear_w * 0.5, ear_z0], [base_r - 3.0 + ear_t, ear_w * 0.5, ear_z0 + ear_h]);
        m.add(mirror_pair(ear_pos, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

        // 2 horizontal cross through-bolts embedded through both ears and timber butt via mirror_pair
        let m_thru = pick_metric(base_r * 0.11);
        for (fz, bi) in [0.34, 0.72] {
            let bz = ear_z0 + ear_h * fz;
            let shank = rod(`shoe_shank_${bi}`, m_fast, [-(base_r + ear_t), 0.0, bz], [base_r + ear_t, 0.0, bz], m_thru * 0.45, 8);
            m.add(shank);
            let head = hex_bolt_washer(`shoe_bolt_${bi}`, m_fast, [base_r - 3.0 + ear_t, 0.0, bz], [1.0, 0.0, 0.0], m_thru, dl);
            m.add(mirror_pair(head, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        }

        bp_outer_r = pad_r;
        shaft_z0 = pad_h + shoe_t - 2.0;
        base_clear = ear_z0 + ear_h + 24.0;
    }

    // ---- 5. Vertical shaft (tapered, stepped with swaged collar, or straight)
    let step_z = shaft_z0 + (shaft_z1 - shaft_z0) * 0.42;
    if profile == "straight" {
        m.add(build_shaft_segment("shaft", m_primary, section, base_r, base_r, shaft_z0, shaft_z1, dl));
    } else if profile == "tapered" {
        m.add(build_shaft_segment("shaft", m_primary, section, base_r, top_r, shaft_z0, shaft_z1, dl));
    } else {
        // stepped: lower segment + swaged transition collar (overlapping 3 mm into both) + upper segment
        let c_h = n::hi(24.0, n::lo(52.0, (base_r - top_r) * 1.4));
        m.add(build_shaft_segment("shaft_lo", m_primary, section, base_r, base_r, shaft_z0, step_z + 2.0, dl));
        m.add(build_shaft_segment("shaft_hi", m_primary, section, top_r, top_r, step_z - 2.0, shaft_z1, dl));
        let col_sides = if section == "octagonal" { 8 } else if section == "hex" { 6 } else if dl >= 2 { 28 } else { 18 };
        if section == "h_beam" {
            m.add(extrude_beveled("step_collar", m_hw, chamfer_rect(base_r + 6.0, base_r + 6.0, base_r * 0.12), c_h, 3.0).moved([0.0, 0.0, step_z - c_h * 0.5]));
        } else {
            m.add(lathe("step_collar", m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
                [0.0, step_z - c_h * 0.5 - 3.0],
                [base_r + 6.0, step_z - c_h * 0.5 - 3.0],
                [base_r + 6.0, step_z - 2.0],
                [top_r + 7.0, step_z + c_h * 0.5 + 3.0],
                [0.0, step_z + c_h * 0.5 + 3.0]
            ], col_sides));
        }
    }

    // ---- 6. Optional recessed handhole facing -Y (embedded across tapered shaft [z_lo, z_hi])
    // Raised hollow perimeter collar rim protrudes cleanly from shaft; gasket + cover plate sit
    // recessed 3.5 mm strictly behind the outer rim lip, with counterbored M6 socket_cap screws.
    let hh_lo = -1.0;
    let hh_hi = -1.0;
    if handhole != "none" {
        let hh_h = n::hi(140.0, n::lo(290.0, height * 0.08));
        let hh_z_raw = n::lo(950.0, height * 0.24);
        let hh_z = n::hi(hh_z_raw, base_clear + hh_h * 0.5 + 16.0);
        if hh_z + hh_h * 0.5 + 30.0 > height - top_clear {
            throw `structural_post: height (${height} mm) too short to fit handhole above base zone (${base_clear.round()} mm)`;
        }
        hh_lo = hh_z - hh_h * 0.5;
        hh_hi = hh_z + hh_h * 0.5;
        let r_lo = flat_dist(radius_at(hh_lo, profile, base_r, top_r, shaft_z0, shaft_z1, step_z), section);
        let r_hi = flat_dist(radius_at(hh_hi, profile, base_r, top_r, shaft_z0, shaft_z1, step_z), section);
        let r_mid = (r_lo + r_hi) * 0.5;
        let hh_w = n::hi(60.0, n::lo(124.0, r_mid * 0.92));

        let rim_wall = n::hi(8.0, n::lo(11.0, hh_w * 0.14));
        let recess = 3.5;
        let cover_t = 9.5; // >= M6 socket_k (6.0) + 2.0 mm floor behind counterbore
        let rim_lip_y = -(n::hi(r_lo, r_hi) + 22.0); // outermost face of raised collar rim
        let cover_front_y = rim_lip_y + recess;      // cover face recessed 3.5 mm inside rim
        let cover_back_y = cover_front_y + cover_t;  // rim_lip_y + 13.0
        let back_y = -(r_hi - 22.0);                 // buried 22 mm inside narrow top of shaft
        let cr = if handhole == "recessed_oval" { hh_w * 0.45 } else { n::lo(12.0, hh_w * 0.14) };
        let steps_c = if dl >= 2 { 4 } else { 2 };

        let b_out = fillet_poly([[-hh_w * 0.5, -hh_h * 0.5], [hh_w * 0.5, -hh_h * 0.5], [hh_w * 0.5, hh_h * 0.5], [-hh_w * 0.5, hh_h * 0.5]], cr, steps_c);
        let hole_w = hh_w - 2.0 * rim_wall;
        let hole_h = hh_h - 2.0 * rim_wall;
        let hole_cr = n::hi(2.0, cr - rim_wall);
        let h_in = fillet_poly([[-hole_w * 0.5, -hole_h * 0.5], [hole_w * 0.5, -hole_h * 0.5], [hole_w * 0.5, hole_h * 0.5], [-hole_w * 0.5, hole_h * 0.5]], hole_cr, steps_c);

        // Solid backing frame boss running from inside the pocket back into the tapered shaft
        let boss_start_y = cover_back_y - 1.0;
        let boss_d = back_y - boss_start_y;
        let boss = extrude("handhole_boss", m_hw, b_out, boss_d);
        m.add(boss.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0).moved([0.0, boss_start_y, hh_z]));

        // Raised hollow perimeter collar rim (wall thickness 8..11 mm) framing the recessed cover
        let rim_d = (cover_back_y + 2.0) - rim_lip_y;
        let rim = if dl >= 1 {
            extrude_beveled("handhole_rim", m_hw, b_out, [h_in], rim_d, n::lo(1.6, rim_wall * 0.16))
        } else {
            extrude("handhole_rim", m_hw, b_out, [h_in], rim_d)
        };
        m.add(rim.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0).moved([0.0, rim_lip_y, hh_z]));

        // Dark perimeter rubber gasket seated inside the hollow collar framing the recessed cover
        let g_front_y = cover_front_y + 1.0;
        let g_d = (cover_back_y + 1.5) - g_front_y;
        let g_out = fillet_poly([[-(hole_w + 0.4) * 0.5, -(hole_h + 0.4) * 0.5], [(hole_w + 0.4) * 0.5, -(hole_h + 0.4) * 0.5], [(hole_w + 0.4) * 0.5, (hole_h + 0.4) * 0.5], [-(hole_w + 0.4) * 0.5, (hole_h + 0.4) * 0.5]], hole_cr, steps_c);
        m.add(extrude("handhole_gasket", m_gasket, g_out, g_d).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0).moved([0.0, g_front_y, hh_z]));

        // Recessed cover plate seated inside gasket/collar, with counterbored M6 socket_cap fasteners
        let cw = hole_w - 4.4;
        let ch = hole_h - 4.4;
        let c_out = fillet_poly([[-cw * 0.5, -ch * 0.5], [cw * 0.5, -ch * 0.5], [cw * 0.5, ch * 0.5], [-cw * 0.5, ch * 0.5]], n::hi(2.0, hole_cr - 2.2), steps_c);
        let cover = if dl >= 1 {
            extrude_beveled("handhole_cover", m_primary, c_out, cover_t, 1.2)
        } else {
            extrude("handhole_cover", m_primary, c_out, cover_t)
        };
        cover = cover.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0).moved([0.0, cover_front_y, hh_z]);

        let hh_cutters = [];
        for (sz_off, si) in [-ch * 0.34, ch * 0.34] {
            let f_pos = [0.0, cover_front_y, hh_z + sz_off];
            if dl >= 1 {
                let sc = socket_cap(`hh_screw_${si}`, m_fast, f_pos, [0.0, -1.0, 0.0], 6.0, true, dl);
                if sc.cutter != () { hh_cutters.push(sc.cutter); }
                m.add(sc.parts);
            } else {
                m.add(rivet_domed(`hh_riv_${si}`, m_fast, f_pos, [0.0, -1.0, 0.0], 6.0, dl));
            }
        }
        if hh_cutters.len() > 0 {
            cover = cut(cover, hh_cutters);
        }
        m.add(cover);
    }

    // ---- 7. Mount rings (fractional 0..1 or absolute mm) with typed ring_<i> Ports
    let rings_raw = if s.contains("mount_rings") && s.mount_rings != () { s.mount_rings } else { [] };
    let ring_zs = [];
    for rv in rings_raw {
        let v = num(rv);
        if v < 0.0 {
            throw `structural_post: mount_rings entry must be >= 0 (got ${v})`;
        }
        let rz = if v <= 1.0 { v * height } else { v };
        if rz < base_clear + 26.0 {
            throw `structural_post: mount_ring at ${rz.round()} mm falls inside base zone (clear above ${(base_clear + 26.0).round()} mm)`;
        }
        if rz > height - top_clear - 26.0 {
            throw `structural_post: mount_ring at ${rz.round()} mm exceeds top clearance (max ${(height - top_clear - 26.0).round()} mm)`;
        }
        if hh_lo >= 0.0 && rz >= hh_lo - 40.0 && rz <= hh_hi + 40.0 {
            throw `structural_post: mount_ring at ${rz.round()} mm overlaps handhole frame (${(hh_lo - 40.0).round()}..${(hh_hi + 40.0).round()} mm)`;
        }
        ring_zs.push(rz);
    }
    ring_zs.sort();
    for i in 1..ring_zs.len() {
        if ring_zs[i] - ring_zs[i - 1] < 120.0 {
            throw `structural_post: mount_rings at ${ring_zs[i - 1].round()} and ${ring_zs[i].round()} mm are closer than minimum 120 mm`;
        }
    }
    for i in 0..ring_zs.len() {
        let rz = ring_zs[i];
        let rr = radius_at(rz, profile, base_r, top_r, shaft_z0, shaft_z1, step_z);
        if ring_band {
            let band_t = n::hi(8.0, n::lo(16.0, rr * 0.14));
            let band_h = 46.0;
            let sides = if section == "octagonal" { 8 } else if section == "hex" { 6 } else if dl >= 2 { 24 } else { 16 };
            if section == "h_beam" {
                m.add(extrude_beveled(`ring_band_${i}`, m_hw, chamfer_rect(rr + band_t, rr + band_t, rr * 0.12), band_h, 2.5).moved([0.0, 0.0, rz - band_h * 0.5]));
            } else {
                m.add(lathe(`ring_band_${i}`, m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
                    [0.0, rz - band_h * 0.5],
                    [rr + band_t, rz - band_h * 0.5],
                    [rr + band_t, rz + band_h * 0.5],
                    [0.0, rz + band_h * 0.5]
                ], sides));
            }
            // Twin clamping ears + bolts via mirror_pair
            let ear = block(`ring_ear_${i}`, m_hw, [rr + band_t - 4.0, -14.0, rz - 18.0], [rr + band_t + 18.0, 14.0, rz + 18.0]);
            m.add(mirror_pair(ear, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            let rb = hex_bolt_washer(`ring_bolt_${i}`, m_fast, [rr + band_t + 18.0, 0.0, rz], [1.0, 0.0, 0.0], 10.0, dl);
            m.add(mirror_pair(rb, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            let outer_r = rr + band_t;
            m.port(`ring_${i}`, [0.0, 0.0, rz], [0.0, 0.0, 1.0], #{ kind: "mount_ring", size: outer_r * 2.0, gender: "male", radius: outer_r });
        } else {
            // Bare-shaft datum port for external clamp_collar (no pre-built solid band or ears)
            m.port(`ring_${i}`, [0.0, 0.0, rz], [0.0, 0.0, 1.0], #{ kind: "mount_ring", size: rr * 2.0, gender: "male", radius: rr });
        }
    }

    // ---- 8. Top termination & typed `top` Port
    let top_sides = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 12 };
    if top_kind == "tenon" {
        let tenon_d = if top_r >= 35.0 { 60.0 } else { n::hi(28.0, n::lo(60.0, top_r * 1.45)) };
        let tenon_r = tenon_d * 0.5;
        let col_r = n::hi(top_r + 6.0, tenon_r + 10.0);
        m.add(lathe("top_tenon", m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, shaft_z1 - 4.0],
            [col_r, shaft_z1 - 4.0],
            [col_r, shaft_z1 + 14.0],
            [tenon_r, shaft_z1 + 22.0],
            [tenon_r, height - 3.0],
            [tenon_r - 3.0, height],
            [0.0, height]
        ], top_sides));
        m.port("top", [0.0, 0.0, height], [0.0, 0.0, 1.0], #{ kind: "pole_top", size: tenon_d, gender: "male", radius: tenon_r });
    } else if top_kind == "flange" {
        let fl_t = n::hi(16.0, n::lo(26.0, top_r * 0.20));
        let fl_od = n::hi(160.0, top_r * 2.75);
        let fl_r = fl_od * 0.5;
        m.add(lathe("top_flange", m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, shaft_z1 - 4.0],
            [fl_r, shaft_z1 - 4.0],
            [fl_r, height - 2.0],
            [fl_r - 2.0, height],
            [0.0, height]
        ], top_sides));
        let m_tf = pick_metric(fl_r * 0.14);
        let spec_tf = iso_bolt_spec(m_tf);
        let bolt_r = n::lo(fl_r - spec_tf.min_edge - 4.0, (fl_r + top_r) * 0.5);
        let b_ring = pattern_circle([0.0, 0.0, height], [0.0, 0.0, 1.0], bolt_r, 6);
        let b_pts = b_ring.map(|item| item.pos);
        validate_fastener_pattern_circle(b_pts, m_tf, fl_r);
        for i in 0..b_pts.len() {
            m.add(hex_bolt_washer(`top_fl_b_${i}`, m_fast, b_pts[i], [0.0, 0.0, 1.0], m_tf, dl));
        }
        m.port("top", [0.0, 0.0, height], [0.0, 0.0, 1.0], #{ kind: "flange", size: fl_od, gender: "sym", radius: fl_r });
    } else if top_kind == "socket" {
        let sock_h = 92.0;
        let bore_d = top_r * 1.28;
        let bore_r = bore_d * 0.5;
        let outer_r = n::hi(top_r + 12.0, bore_r + 16.0);
        let sock_z0 = height - sock_h;
        // Solid lower floor seat closing bottom of socket bore cleanly onto shaft
        m.add(lathe("top_socket_seat", m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, sock_z0 - 12.0],
            [outer_r, sock_z0 - 12.0],
            [outer_r, sock_z0 + 14.0],
            [0.0, sock_z0 + 14.0]
        ], top_sides));
        // Hollow open receiver sleeve built with extrude + circular bore hole
        let sleeve = extrude("top_socket_wall", m_hw, circle2d(outer_r, top_sides), [circle2d(bore_r, top_sides)], sock_h - 10.0)
            .moved([0.0, 0.0, sock_z0 + 10.0]);
        m.add(sleeve);
        // Opposite set-screw bosses via mirror_pair
        let boss = rod("sock_boss", m_hw, [outer_r - 4.0, 0.0, height - 34.0], [outer_r + 14.0, 0.0, height - 34.0], 13.0, 10);
        m.add(mirror_pair(boss, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        let sbolt = hex_bolt_washer("sock_set", m_fast, [outer_r + 14.0, 0.0, height - 34.0], [1.0, 0.0, 0.0], 10.0, dl);
        m.add(mirror_pair(sbolt, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        m.port("top", [0.0, 0.0, height], [0.0, 0.0, 1.0], #{ kind: "pole_socket", size: bore_d, gender: "female", radius: bore_r });
    } else {
        // cap: beveled domed weather cap closing the top cleanly at Z = height
        let cap_r = top_r * 1.12;
        let cap_z0 = shaft_z1 - 4.0;
        m.add(lathe("top_cap", m_hw, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, cap_z0],
            [cap_r, cap_z0],
            [cap_r, height - 10.0],
            [cap_r * 0.72, height - 2.0],
            [0.0, height]
        ], top_sides));
        m.port("top", [0.0, 0.0, height], [0.0, 0.0, 1.0], #{ kind: "pole_cap", size: top_r * 2.0, gender: "male", radius: top_r });
    }

    // ---- 9. Typed base Port
    m.port("base", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "pole_base", size: bp_span, gender: "male", radius: bp_outer_r });

    // ---- 10. Compute clear tangent mounting Sites on shaft
    let blocked = [];
    if hh_lo >= 0.0 {
        blocked.push([hh_lo - 40.0, hh_hi + 40.0]);
    }
    if ring_band {
        for rz in ring_zs {
            blocked.push([rz - 35.0, rz + 35.0]);
        }
    }
    // Sort blocked intervals by start Z (insertion sort; portable across Rhai versions)
    for i in 1..blocked.len() {
        let key = blocked[i];
        let j = i - 1;
        while j >= 0 && blocked[j][0] > key[0] {
            blocked[j + 1] = blocked[j];
            j -= 1;
        }
        blocked[j + 1] = key;
    }

    let cursor = base_clear;
    let max_z = height - top_clear;
    let clear_bands = [];
    for b in blocked {
        if b[0] > cursor + 120.0 {
            clear_bands.push([cursor, n::lo(b[0], max_z)]);
        }
        if b[1] > cursor { cursor = b[1]; }
    }
    if max_z > cursor + 120.0 {
        clear_bands.push([cursor, max_z]);
    }

    // Choose the largest unobstructed band for face_0_front (preferring mid-low band if >= 400 mm for ergonomics)
    let best_band = [base_clear, max_z];
    let best_h = -1.0;
    for bd in clear_bands {
        let bh = bd[1] - bd[0];
        if bh > best_h {
            best_h = bh;
            best_band = bd;
        }
    }
    let band_h = n::hi(120.0, best_band[1] - best_band[0]);
    let site_z = n::lo(best_band[0] + band_h * 0.5, 1900.0);
    if site_z < best_band[0] + 100.0 { site_z = (best_band[0] + best_band[1]) * 0.5; }
    let r_site = radius_at(site_z, profile, base_r, top_r, shaft_z0, shaft_z1, step_z);
    let sr = flat_dist(r_site, section);
    let sw = site_width(r_site, section);

    m.site("face_0_front", [0.0, -1.0, 0.0], [0.0, -sr, site_z], [sw, band_h]);
    if radial_sites {
        m.site("face_0_back", [0.0, 1.0, 0.0], [0.0, sr, site_z], [sw, band_h]);
        m.site("face_0_left", [-1.0, 0.0, 0.0], [-sr, 0.0, site_z], [sw, band_h]);
        m.site("face_0_right", [1.0, 0.0, 0.0], [sr, 0.0, site_z], [sw, band_h]);
    }

    // Functional elevation zone sites (P3): service_front, sign_front, crest_front
    let zone_specs = [
        ["service", 900.0, 1900.0, false, 700.0]
    ];
    if height >= 3000.0 {
        zone_specs.push(["sign", 2200.0, n::lo(3400.0, height * 0.72), false, 900.0]);
    }
    zone_specs.push(["crest", n::hi(base_clear, max_z - 900.0), max_z, true, 650.0]);

    let service_site_z = -1.0;
    let sign_site_z = -1.0;
    let crest_site_z = -1.0;
    for zs in zone_specs {
        let zname = zs[0];
        let z_want_lo = zs[1];
        let z_want_hi = zs[2];
        let target_top = zs[3];
        let max_h = zs[4];
        let best_z0 = -1.0;
        let best_z1 = -1.0;
        let best_ov = -1.0;
        for bd in clear_bands {
            let ov0 = n::hi(bd[0], z_want_lo);
            let ov1 = n::lo(bd[1], z_want_hi);
            let ov = ov1 - ov0;
            if ov >= 160.0 && (ov > best_ov || (target_top && ov1 > best_z1)) {
                best_ov = ov;
                best_z0 = ov0;
                best_z1 = ov1;
            }
        }
        if best_ov < 160.0 { continue; }
        let zh = n::lo(max_h, best_z1 - best_z0);
        let zc = if target_top { best_z1 - zh * 0.5 } else { (best_z0 + best_z1) * 0.5 };
        let rz = radius_at(zc, profile, base_r, top_r, shaft_z0, shaft_z1, step_z);
        let rdist = flat_dist(rz, section);
        let rw = site_width(rz, section);
        m.site(`${zname}_front`, [0.0, -1.0, 0.0], [0.0, -rdist, zc], [rw, zh]);
        if radial_sites {
            m.site(`${zname}_back`, [0.0, 1.0, 0.0], [0.0, rdist, zc], [rw, zh]);
            m.site(`${zname}_left`, [-1.0, 0.0, 0.0], [-rdist, 0.0, zc], [rw, zh]);
            m.site(`${zname}_right`, [1.0, 0.0, 0.0], [rdist, 0.0, zc], [rw, zh]);
        }
        if zname == "service" { service_site_z = zc; }
        else if zname == "sign" { sign_site_z = zc; }
        else if zname == "crest" { crest_site_z = zc; }
    }

    m.report("structural_post", #{
        height: height,
        base_r: base_r,
        top_r: top_r,
        section: section,
        profile: profile,
        base_kind: base_kind,
        material_kind: mat_kind,
        handhole: handhole,
        top_kind: top_kind,
        mount_rings: ring_zs,
        ring_band: ring_band,
        service_site_z: service_site_z,
        sign_site_z: sign_site_z,
        crest_site_z: crest_site_z
    });
    m
}
