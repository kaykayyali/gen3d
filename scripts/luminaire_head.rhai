// Universal luminaire head / optical enclosure source part (System 4 of 4; D-10, D-11, D-14, D-15).
// Supports cobra_aero, bell_cage, flood_pod, and carriage_lantern across side_slip, pendant_thread,
// flange_yoke, bail_eye, and post_top mounts with zero-delta typed Port/Site alignment to bracket_arm.tip
// and structural_post.top.
// Canonical frame: +Z = UP, mount_in at [0, 0, 0]. Horizontal mounts (side_slip, flange_yoke) point
// mount_in.dir = [0, +1, 0] so Xf::align_dirs([0, +1, 0], [0, +1, 0]) == Xf::ID, extending head along -Y.
import "_works" as n;

fn help() {
    #{ role: "sub_assembly",
       makes: "a universal luminaire head and optical enclosure (cobra_aero streetlight, bell_cage vapor-tight pendant, flood_pod gimballed 2x2 array, or carriage_lantern) with typed mount_in ports snapping to bracket_arm.tip and structural_post.top",
       fits: #{ kind: "luminaire_head", min: [140, 140, 90], max: [700, 850, 550], styles: ["civil", "industrial", "sci-fi", "frontier"], ports: ["mount_in"] },
       units: "mm",
       fields: #{
           body_kind: "enclosure architecture: cobra_aero, bell_cage, flood_pod, or carriage_lantern (cobra_aero)",
           mount_kind: "mount interface: side_slip, pendant_thread, flange_yoke, bail_eye, or post_top (per body_kind)",
           optic_kind: "optical lens/glass: refractor_dome, well_glass, multi_lens, or paned_glass (per body_kind)",
           guard_kind: "glare/glass guard: none, wire_cage, visor_hood, or mullion_frame (per body_kind)",
           fin_count: "heatsink cooling fins, 0..18 (6 cobra_aero, 9 flood_pod, 0 others)",
           tilt_deg: "pitch angle inside yoke in deg, -60..60 (flange_yoke only; negative tilts downward toward -Z)",
           lit: "true for active emissive_optic glow, false for unlit optic (true)",
           photocell: "true for ANSI NEMA twist-lock photocell dome on +Z crown (true cobra_aero, false others)",
           width: "enclosure width X in mm, 140..700 (body-specific)",
           length: "enclosure length Y in mm, 140..850 (body-specific)",
           height: "enclosure height Z in mm, 90..550 (body-specific)",
           mount_d: "nominal mating port diameter in mm, 24..180 (60 side_slip/post_top, 48 pendant_thread/bail_eye, 120 flange_yoke)",
           fastener_m: "ISO metric fastener size M: 6, 8, 10, or 12 (8)",
           material_kind: "primary housing material: galv_steel, cast_iron, anodized_alu, or powder_coat (body-specific)",
           paint: "optional paint override name from _works palette",
           trim: "optional trim/hardware paint override"
       },
       places: #{
           mount_in: "typed root mating port at [0, 0, 0]",
           photocell_top: "clear [82, 82] upward crown site when photocell is false (cobra_aero, flood_pod)"
       },
       example: #{ body_kind: "cobra_aero", mount_kind: "side_slip", optic_kind: "refractor_dome", guard_kind: "none", fin_count: 6, photocell: true, lit: true, mount_d: 60, material_kind: "galv_steel" } }
}

fn chamfer_rect_2d(hx, hy, c) {
    let cc = n::lo(c, n::lo(hx, hy) * 0.44);
    [
        [hx - cc, -hy], [hx, -hy + cc],
        [hx, hy - cc], [hx - cc, hy],
        [-hx + cc, hy], [-hx, hy - cc],
        [-hx, -hy + cc], [-hx + cc, -hy]
    ]
}

fn rect_2d(hx, hy) {
    [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]]
}

fn circle_2d(r, sides) {
    let pts = [];
    for i in 0..sides {
        let a = 2.0 * PI() * i.to_float() / sides.to_float();
        pts.push([r * a.cos(), r * a.sin()]);
    }
    pts
}

// Municipal flat-bellied cobra cross-section with crisp lateral shoulder chine ridge for loft_frames.
// Frame::at(o, [0, 1, 0]) maps local +x -> world +X and local +y -> world -Z, so negate z here.
fn cobra_section_2d(hx, z_bot, z_top, chine_t, crown_segs) {
    let pts = [];
    let z_span = z_top - z_bot;
    let z_ch = z_bot + z_span * chine_t;
    let bel_hx = hx * 0.78;
    let arch_h = z_top - z_ch;
    // Start at right shoulder chine, arch smoothly over +Z crown to left chine
    for i in 0..=crown_segs {
        let a = PI() * i.to_float() / crown_segs.to_float();
        let x = hx * a.cos();
        let sa = a.sin();
        let z = z_ch + arch_h * (n::hi(0.0, sa) ** 0.86);
        pts.push([x, -z]);
    }
    // Left angled lower cheek -> flat horizontal belly -> right angled lower cheek
    pts.push([-bel_hx, -z_bot]);
    pts.push([bel_hx, -z_bot]);
    pts
}

// Interpolate cobra station [hx, zb, zt] at normalized t in 0..1 from st_specs table.
fn lerp_cobra_station(st_specs, t_query) {
    let n_s = st_specs.len();
    if t_query <= st_specs[0][0] {
        return [st_specs[0][1], st_specs[0][2], st_specs[0][3]];
    }
    if t_query >= st_specs[n_s - 1][0] {
        let last = st_specs[n_s - 1];
        return [last[1], last[2], last[3]];
    }
    for i in 0..(n_s - 1) {
        let a = st_specs[i];
        let b = st_specs[i + 1];
        if t_query >= a[0] && t_query <= b[0] {
            let u = (t_query - a[0]) / n::hi(1e-6, b[0] - a[0]);
            return [
                a[1] + (b[1] - a[1]) * u,
                a[2] + (b[2] - a[2]) * u,
                a[3] + (b[3] - a[3]) * u
            ];
        }
    }
    let last = st_specs[n_s - 1];
    [last[1], last[2], last[3]]
}

fn is_valid_metric(mv) {
    for allowed in [6.0, 8.0, 10.0, 12.0] {
        if (mv - allowed).abs() < 0.01 { return true; }
    }
    false
}

// Stepped 3-stage ANSI C136.10 NEMA twist-lock photocell (base collar + primary cap + sensor window).
fn photocell_dome_parts(m_primary, m_hw, m_optic, cx, cy, z_base, dl) {
    let sides = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 10 };
    [
        // Metallic twist-lock receptacle collar embedded -3.5 mm into housing crown
        lathe("pc_receptacle", m_hw, [cx, cy, z_base - 3.5], [0.0, 0.0, 1.0], [
            [0.0, 0.0], [34.0, 0.0], [34.0, 9.5], [31.5, 11.5], [18.0, 11.5], [18.0, 16.0], [0.0, 16.0]
        ], sides),
        // Stepped housing-matched NEMA sensor cap seated 1.5 mm above collar ledge (avoids coplanar faces)
        lathe("pc_cap", m_primary, [cx, cy, z_base + 9.5], [0.0, 0.0, 1.0], [
            [0.0, 0.0], [31.5, 0.0], [31.5, 6.0], [29.5, 7.5], [29.5, 29.0], [25.5, 33.5], [0.0, 34.5]
        ], sides),
        // Inset north-facing (-Y) translucent sensor eye window protruding +1.8 mm proud
        extrude_beveled("pc_window", m_optic, chamfer_rect_2d(12.0, 6.5, 2.5), 5.0, 0.8)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([cx, cy - 26.5, z_base + 27.5])
    ]
}

fn make(s) {
    n::fields(s, [
        "body_kind", "mount_kind", "optic_kind", "guard_kind",
        "fin_count", "tilt_deg", "lit", "photocell",
        "width", "length", "height", "mount_d", "fastener_m",
        "material_kind", "paint", "trim"
    ]);

    // ---- 1. Parse enums & defaults
    let body_kind = n::opt(s, "body_kind", "cobra_aero");
    if !["cobra_aero", "bell_cage", "flood_pod", "carriage_lantern"].contains(body_kind) {
        throw `luminaire_head: unknown body_kind '${body_kind}'; expected cobra_aero, bell_cage, flood_pod, or carriage_lantern`;
    }

    let def_mount = if body_kind == "cobra_aero" { "side_slip" }
        else if body_kind == "bell_cage" { "pendant_thread" }
        else if body_kind == "flood_pod" { "flange_yoke" }
        else { "bail_eye" };
    let mount_kind = n::opt(s, "mount_kind", def_mount);
    if !["side_slip", "pendant_thread", "flange_yoke", "bail_eye", "post_top"].contains(mount_kind) {
        throw `luminaire_head: unknown mount_kind '${mount_kind}'; expected side_slip, pendant_thread, flange_yoke, bail_eye, or post_top`;
    }

    let def_optic = if body_kind == "cobra_aero" { "refractor_dome" }
        else if body_kind == "bell_cage" { "well_glass" }
        else if body_kind == "flood_pod" { "multi_lens" }
        else { "paned_glass" };
    let optic_kind = n::opt(s, "optic_kind", def_optic);
    if !["refractor_dome", "well_glass", "multi_lens", "paned_glass"].contains(optic_kind) {
        throw `luminaire_head: unknown optic_kind '${optic_kind}'; expected refractor_dome, well_glass, multi_lens, or paned_glass`;
    }

    let def_guard = if body_kind == "bell_cage" { "wire_cage" }
        else if body_kind == "flood_pod" { "visor_hood" }
        else if body_kind == "carriage_lantern" { "mullion_frame" }
        else { "none" };
    let guard_kind = n::opt(s, "guard_kind", def_guard);
    if !["none", "wire_cage", "visor_hood", "mullion_frame"].contains(guard_kind) {
        throw `luminaire_head: unknown guard_kind '${guard_kind}'; expected none, wire_cage, visor_hood, or mullion_frame`;
    }

    let def_fins = if body_kind == "cobra_aero" { 6.0 }
        else if body_kind == "flood_pod" { 9.0 }
        else { 0.0 };
    let fin_count = n::opt(s, "fin_count", def_fins).round();
    if fin_count < 0.0 || fin_count > 18.0 {
        throw `luminaire_head: fin_count must be 0..18 (got ${fin_count})`;
    }

    let def_tilt = if mount_kind == "flange_yoke" { -25.0 } else { 0.0 };
    let tilt_deg = n::opt(s, "tilt_deg", def_tilt);
    if tilt_deg < -60.0 || tilt_deg > 60.0 {
        throw `luminaire_head: tilt_deg must be -60..60 deg (got ${tilt_deg})`;
    }

    let lit = if s.contains("lit") && s.lit != () { s.lit } else { true };
    let def_pc = body_kind == "cobra_aero" && (mount_kind == "side_slip" || mount_kind == "post_top");
    let photocell = if s.contains("photocell") && s.photocell != () { s.photocell } else { def_pc };

    let def_w = if body_kind == "cobra_aero" { 270.0 }
        else if body_kind == "bell_cage" { 300.0 }
        else if body_kind == "flood_pod" { 360.0 }
        else { 240.0 };
    let def_l = if body_kind == "cobra_aero" { 560.0 }
        else if body_kind == "bell_cage" { 300.0 }
        else if body_kind == "flood_pod" { 175.0 }
        else { 240.0 };
    let def_h = if body_kind == "cobra_aero" { 135.0 }
        else if body_kind == "bell_cage" { 380.0 }
        else if body_kind == "flood_pod" { 240.0 }
        else { 460.0 };
    let width = n::opt(s, "width", def_w);
    let length = n::opt(s, "length", def_l);
    let height = n::opt(s, "height", def_h);
    if width < 140.0 || width > 700.0 {
        throw `luminaire_head: width must be 140..700 mm (got ${width})`;
    }
    if length < 140.0 || length > 850.0 {
        throw `luminaire_head: length must be 140..850 mm (got ${length})`;
    }
    if height < 90.0 || height > 550.0 {
        throw `luminaire_head: height must be 90..550 mm (got ${height})`;
    }

    let def_md = if mount_kind == "flange_yoke" { 120.0 }
        else if mount_kind == "pendant_thread" || mount_kind == "bail_eye" { 48.0 }
        else { 60.0 };
    let mount_d = n::opt(s, "mount_d", def_md);
    if mount_d < 24.0 || mount_d > 180.0 {
        throw `luminaire_head: mount_d must be 24..180 mm (got ${mount_d})`;
    }

    let fastener_m = n::opt(s, "fastener_m", 8.0);
    if !is_valid_metric(fastener_m) {
        throw `luminaire_head: unsupported fastener_m M${fastener_m}; expected 6, 8, 10, or 12`;
    }

    let def_mat = if body_kind == "cobra_aero" { "galv_steel" }
        else if body_kind == "flood_pod" { "anodized_alu" }
        else { "cast_iron" };
    let mat_kind = n::opt(s, "material_kind", def_mat);
    if !["galv_steel", "cast_iron", "anodized_alu", "powder_coat"].contains(mat_kind) {
        throw `luminaire_head: unknown material_kind '${mat_kind}'; expected galv_steel, cast_iron, anodized_alu, or powder_coat`;
    }

    // ---- 2. Physical refusals (all 9 brief rules enforced loudly)
    if mount_kind != "flange_yoke" && tilt_deg.abs() > 0.01 {
        throw `luminaire_head: tilt_deg (${tilt_deg} deg) must be 0 on non-yoke mount_kind '${mount_kind}'`;
    }
    if fin_count > 0.0 && (body_kind == "bell_cage" || body_kind == "carriage_lantern") {
        throw `luminaire_head: fin_count (${fin_count.round()}) must be 0 on body_kind '${body_kind}'`;
    }
    if photocell && (mount_kind == "pendant_thread" || mount_kind == "bail_eye" || body_kind == "bell_cage" || body_kind == "carriage_lantern") {
        throw `luminaire_head: photocell=true is not valid on body_kind '${body_kind}' / mount_kind '${mount_kind}' (no flat dorsal photocell crown)`;
    }
    if mount_kind == "flange_yoke" && mount_d < 80.0 {
        throw `luminaire_head: mount_kind 'flange_yoke' requires mount_d >= 80 mm (got ${mount_d} mm)`;
    }

    // ---- 3. Lean semantic materials (<= 4 total; verified materials.yaml `of` substances)
    let m_primary = if s.contains("paint") && s.paint != () {
        n::paint(s.paint)
    } else if mat_kind == "galv_steel" {
        mat("M_Lum_Galv", [0.48, 0.50, 0.52], 0.90, 0.40, "galvanized")
    } else if mat_kind == "cast_iron" {
        mat("M_Lum_CastIron", [0.09, 0.095, 0.10], 0.72, 0.58, "cast_iron")
    } else if mat_kind == "anodized_alu" {
        mat("M_Lum_Anodized", [0.22, 0.24, 0.27], 0.82, 0.34, "anodized_aluminum")
    } else {
        mat("M_Lum_Painted", [0.16, 0.20, 0.24], 0.25, 0.42, "powder_coat")
    };

    let m_hw = if s.contains("trim") && s.trim != () {
        n::paint(s.trim)
    } else if body_kind == "carriage_lantern" {
        mat("M_Lum_Brass", [0.64, 0.47, 0.18], 1.0, 0.32, "brass")
    } else if mat_kind == "galv_steel" {
        mat("M_Lum_HW_Galv", [0.66, 0.68, 0.70], 1.0, 0.28, "galvanized")
    } else {
        mat("M_Lum_HW_Steel", [0.62, 0.64, 0.66], 1.0, 0.28, "ground_steel")
    };

    let m_optic = if optic_kind == "refractor_dome" {
        mat("M_Lum_Poly", [0.86, 0.91, 0.96], 0.0, 0.06, "optical_polycarbonate")
    } else {
        mat("M_Lum_Glass", [0.82, 0.88, 0.92], 0.0, 0.06, "glass")
    };

    let m_emit = if lit {
        if body_kind == "bell_cage" || body_kind == "carriage_lantern" {
            mat_lit("M_Lum_Glow", [0.95, 0.72, 0.34], 0.0, 0.20, [1.0, 0.66, 0.22], 5.5, "emissive_optic")
        } else if body_kind == "flood_pod" {
            mat_lit("M_Lum_Glow", [0.90, 0.95, 1.0], 0.0, 0.18, [0.78, 0.92, 1.0], 6.0, "emissive_optic")
        } else {
            mat_lit("M_Lum_Glow", [0.98, 0.95, 0.86], 0.0, 0.16, [1.0, 0.94, 0.78], 7.5, "emissive_optic")
        }
    } else {
        m_hw
    };

    let dl = detail_level();
    let m = model();

    // ---- 4. Build body + mount in canonical +Z-up frame
    if body_kind == "cobra_aero" {
        let z_off = if mount_kind == "post_top" { n::hi(108.0, height * 0.34 + 92.0) } else { 0.0 };
        let y_shift = if mount_kind == "post_top" { length * 0.02 + 2.0 } else { 0.0 };
        let s_sides = if dl >= 2 { 28 } else if dl == 1 { 18 } else { 10 };
        let br = mount_d * 0.5;
        let or_s = br + 8.0;

        if mount_kind == "post_top" {
            let z_neck_top = (-height * 0.34 + z_off) + height * 0.50;
            let neck_h = n::hi(48.0, z_neck_top - 74.0);
            m.add(extrude("pt_collar", m_primary, circle_2d(or_s, s_sides), [circle_2d(br, s_sides)], 124.0).moved([0.0, 0.0, -46.0]));
            m.add(lathe("pt_stop", m_primary, [0.0, 0.0, -1.5], [0.0, 0.0, 1.0], [
                [0.0, 0.0], [or_s, 0.0], [or_s, 18.0], [0.0, 18.0]
            ], s_sides));
            m.add(lathe("pt_neck", m_primary, [0.0, 0.0, 74.0], [0.0, 0.0, 1.0], [
                [0.0, 0.0], [or_s, 0.0], [or_s * 1.12, 22.0], [or_s * 1.08, neck_h], [0.0, neck_h]
            ], s_sides));
            let sb = hex_bolt_washer("pt_set", m_hw, [or_s, 0.0, -22.0], [1.0, 0.0, 0.0], n::lo(8.0, fastener_m), dl);
            m.add(mirror_pair(sb, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            m.port("mount_in", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "pole_top", size: mount_d, gender: "female", radius: br });
        } else {
            // Clean cylindrical side_slip sleeve wrapping [0, 0..+84, 0] facing [0, +1, 0] (Xf::align_dirs == Xf::ID)
            let sleeve = extrude("slip_sleeve", m_primary, circle_2d(or_s, s_sides), [circle_2d(br, s_sides)], 100.0)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
                .moved([0.0, -18.0, 0.0]);
            m.add(sleeve);
            // Machined front lip collar ring on slip sleeve
            m.add(lathe("slip_lip", m_primary, [0.0, 72.0, 0.0], [0.0, 1.0, 0.0], [
                [br + 1.0, 0.0], [or_s + 2.5, 0.0], [or_s + 2.5, 8.0], [or_s + 0.5, 10.0], [br + 1.0, 10.0]
            ], s_sides));
            // Bore bulkhead cap cleanly closing rear of sleeve inside sculpted tail
            m.add(lathe("slip_bulkhead", m_primary, [0.0, -28.0, 0.0], [0.0, 1.0, 0.0], [
                [0.0, 0.0], [or_s + 3.0, 0.0], [or_s + 1.0, 18.0], [0.0, 18.0]
            ], s_sides));
            // Twin underside -Z clamping bosses + ISO hex set-bolts
            for cy in [24.0, 58.0] {
                m.add(rod(`clamp_boss_${cy.round().to_int()}`, m_primary, [0.0, cy, -(or_s - 4.0)], [0.0, cy, -(or_s + 10.0)], 11.0, 10));
                m.add(hex_bolt_washer(`clamp_bolt_${cy.round().to_int()}`, m_hw, [0.0, cy, -(or_s + 10.0)], [0.0, 0.0, -1.0], n::lo(8.0, fastener_m), dl));
            }
            m.port("mount_in", [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], #{ kind: "pole_top", size: mount_d, gender: "female", radius: br });
        }

        // Wide-shouldered, flat-bellied municipal cobra housing (no rectangular brick heel, no pointy torpedo nose!)
        let crown_segs = if dl >= 2 { 12 } else if dl == 1 { 8 } else { 6 };
        let hw_max = width * 0.5;
        let z_bot_ref = -height * 0.34 + z_off;
        let z_top_ref = height * 0.66 + z_off;
        let z_mid = 0.5 * (z_bot_ref + z_top_ref);
        let z_span = z_top_ref - z_bot_ref;
        let z_belly = z_mid - z_span * 0.34;
        let z_crown = z_mid + z_span * 0.58;
        let chine_t = 0.34;

        let hx0 = if mount_kind == "post_top" { hw_max * 0.48 } else { n::lo(hw_max * 0.96, or_s + 4.0) };
        let zb0 = if mount_kind == "post_top" { z_belly + z_span * 0.08 } else { n::lo(z_belly, -(or_s + 2.0)) };
        let zt0 = if mount_kind == "post_top" { z_mid + z_span * 0.32 } else { n::hi(z_mid + z_span * 0.34, or_s + 3.0) };
        let y_tail_start = if mount_kind == "post_top" { y_shift } else { 6.0 };

        // [t_along_length, half_width, z_bottom, z_top]
        let st_specs = [
            [0.00, hx0, zb0, zt0],
            [0.10, n::hi(hx0, hw_max * 0.64), n::lo(zb0, z_belly), z_mid + z_span * 0.44],
            [0.20, hw_max * 0.88, z_belly, z_mid + z_span * 0.53],
            [0.32, hw_max * 0.98, z_belly, z_crown - 2.0],
            [0.50, hw_max * 1.00, z_belly, z_crown],
            [0.70, hw_max * 0.98, z_belly, z_crown - 1.5],
            [0.84, hw_max * 0.90, z_belly, z_mid + z_span * 0.48],
            [0.92, hw_max * 0.72, z_belly + z_span * 0.02, z_mid + z_span * 0.34],
            [0.97, hw_max * 0.46, z_belly + z_span * 0.06, z_mid + z_span * 0.16],
            [1.00, hw_max * 0.22, z_belly + z_span * 0.09, z_mid + z_span * 0.02]
        ];
        let loft_rings = [];
        for si in 0..st_specs.len() {
            let st = st_specs[si];
            let yy = if si == 0 { y_tail_start } else { y_shift - length * st[0] };
            loft_rings.push([[0.0, yy, 0.0], [0.0, 1.0, 0.0], cobra_section_2d(st[1], st[2], st[3], chine_t, crown_segs)]);
        }
        let sp_sub = if dl >= 2 { 4 } else if dl == 1 { 3 } else { 1 };
        m.add(loft_spline_beveled("cobra_shell", m_primary, loft_rings, sp_sub, true, 1.5));

        // Transverse arched wrap-over dorsal cooling ribs with 5-station flared cast roots on forward crown (t = 0.46..0.88)
        let f_n = fin_count.to_int();
        if f_n > 0 {
            let t_f0 = 0.46;
            let t_f1 = 0.87;
            let y_span_f = length * (t_f1 - t_f0);
            let y_pitch = if f_n == 1 { y_span_f } else { y_span_f / (f_n - 1).to_float() };
            let rib_hy = n::lo(0.28 * y_pitch, n::hi(2.2, n::lo(5.8, length * 0.011)));
            let arch_n = if dl >= 2 { 10 } else if dl == 1 { 8 } else { 6 };
            for fi in 0..f_n {
                let ft = if f_n == 1 { 0.5 * (t_f0 + t_f1) } else { t_f0 + (t_f1 - t_f0) * fi.to_float() / (f_n - 1).to_float() };
                let fy = y_shift - length * ft;
                let st_i = lerp_cobra_station(st_specs, ft);
                let hx_i = st_i[0];
                let zb_i = st_i[1];
                let zt_i = st_i[2];
                let z_ch_i = zb_i + (zt_i - zb_i) * chine_t;
                let arch_h = zt_i - z_ch_i;
                let rib_h_c = n::hi(4.0, n::lo(9.0, height * 0.062));
                if arch_h > 6.0 {
                    // Build 5-station root-flared cast arch section (Frame::at [0,1,0]: local y = -world z)
                    let make_rib_poly = |h_scale| {
                        let poly = [];
                        for ai in 0..=arch_n {
                            let a = PI() * (0.14 + 0.72 * ai.to_float() / arch_n.to_float());
                            let ca = a.cos();
                            let sa = a.sin();
                            let z_surf = z_ch_i + arch_h * (n::hi(0.0, sa) ** 0.86);
                            let h_proud = n::hi(0.9, rib_h_c * (0.32 + 0.68 * sa) * h_scale);
                            poly.push([hx_i * ca, -(z_surf + h_proud)]);
                        }
                        for ai in 0..=arch_n {
                            let k = arch_n - ai;
                            let a = PI() * (0.14 + 0.72 * k.to_float() / arch_n.to_float());
                            let z_surf = z_ch_i + arch_h * (n::hi(0.0, a.sin()) ** 0.86);
                            poly.push([hx_i * a.cos() * 0.96, -(z_surf - 4.5)]);
                        }
                        poly
                    };
                    let r_root = make_rib_poly.call(0.32);
                    let r_shld = make_rib_poly.call(0.88);
                    let r_mid = make_rib_poly.call(1.0);
                    m.add(loft_frames(`fin_${fi}`, m_primary, [
                        [[0.0, fy + rib_hy * 1.65, 0.0], [0.0, 1.0, 0.0], r_root],
                        [[0.0, fy + rib_hy * 0.85, 0.0], [0.0, 1.0, 0.0], r_shld],
                        [[0.0, fy, 0.0], [0.0, 1.0, 0.0], r_mid],
                        [[0.0, fy - rib_hy * 0.85, 0.0], [0.0, 1.0, 0.0], r_shld],
                        [[0.0, fy - rib_hy * 1.65, 0.0], [0.0, 1.0, 0.0], r_root]
                    ], true));
                }
            }
        }

        // Underside hinged cast driver/service door panel (t = 0.09..0.29) + twin rear hinge barrels + toggle latch
        let sd_t0 = 0.09;
        let sd_t1 = 0.29;
        let sd_yc = y_shift - length * 0.5 * (sd_t0 + sd_t1);
        let sd_l = n::hi(32.0, length * (sd_t1 - sd_t0));
        let sd_w = n::hi(42.0, width * 0.44);
        m.add(extrude_beveled("service_door", m_primary, chamfer_rect_2d(sd_w * 0.5, sd_l * 0.5, 10.0), 6.2, 1.0)
            .moved([0.0, sd_yc, z_belly - 2.2]));
        let sd_hinge_y = y_shift - length * sd_t0;
        for hx_s in [-1.0, 1.0] {
            m.add(rod(`sd_hinge_${hx_s.round().to_int()}`, m_hw, [hx_s * sd_w * 0.28 - 9.0, sd_hinge_y, z_belly - 2.4], [hx_s * sd_w * 0.28 + 9.0, sd_hinge_y, z_belly - 2.4], 3.4, 8));
        }
        let latch_y = y_shift - length * 0.28;
        m.add(rod("rear_latch_pin", m_hw, [-18.0, latch_y, z_belly - 2.8], [18.0, latch_y, z_belly - 2.8], 3.8, 8));
        m.add(extrude_beveled("rear_latch", m_hw, chamfer_rect_2d(16.0, 11.0, 2.5), 8.0, 1.0)
            .moved([0.0, latch_y, z_belly - 9.0]));

        // Stepped ANSI C136.10 NEMA photocell or clear photocell_top Site on crown (at t = 0.30)
        let pc_t = 0.30;
        let pc_y = y_shift - length * pc_t;
        let pc_st = lerp_cobra_station(st_specs, pc_t);
        let pc_z = pc_st[2];
        if photocell {
            m.add(photocell_dome_parts(m_primary, m_hw, m_optic, 0.0, pc_y, pc_z, dl));
        } else {
            m.add(extrude_beveled("pc_pad", m_primary, chamfer_rect_2d(44.0, 44.0, 8.0), 16.0, 1.2)
                .moved([0.0, pc_y, pc_z - 13.0]));
            m.site("photocell_top", [0.0, 0.0, 1.0], [0.0, pc_y, pc_z + 3.0], [82.0, 82.0]);
        }

        // Flush underside optical bay (only 9.0 mm below z_belly!) with discrete multi-LED matrix & clear cover
        let opt_y = y_shift - length * 0.57;
        let bezel_w = width * 0.72;
        let bezel_l = length * 0.50;
        let b_out = chamfer_rect_2d(bezel_w * 0.5, bezel_l * 0.5, bezel_w * 0.22);
        let b_in = chamfer_rect_2d(bezel_w * 0.41, bezel_l * 0.42, bezel_w * 0.17);
        // Slim 9 mm skirt below z_belly, embedded +5 mm up into cobra_shell -> single merged skin
        m.add(extrude_beveled("optic_bezel", m_primary, b_out, [b_in], 14.0, 1.2)
            .moved([0.0, opt_y, z_belly - 9.0]));

        // Metallic MCPCB LED reflector board rabbeted into optic_bezel wall (0.6 mm below cobra_shell)
        let inner_w = bezel_w * 0.78;
        let inner_l = bezel_l * 0.80;
        m.add(extrude("led_board", m_hw, chamfer_rect_2d(bezel_w * 0.43, bezel_l * 0.44, bezel_w * 0.18), 2.0)
            .moved([0.0, opt_y, z_belly - 2.6]));

        // Discrete organized multi-LED emitter lens domes (disjoint, clear behind flat optical glass)
        let max_cols = if dl >= 2 { 4 } else if dl == 1 { 3 } else { 2 };
        let max_rows = if dl >= 2 { 7 } else if dl == 1 { 5 } else { 3 };
        let cols = n::hi(2.0, n::lo(max_cols.to_float(), (inner_w / 22.0).floor())).round().to_int();
        let rows = n::hi(2.0, n::lo(max_rows.to_float(), (inner_l / 22.0).floor())).round().to_int();
        let span_x = inner_w * 0.68;
        let span_y = inner_l * 0.68;
        let pitch_x = if cols <= 1 { 20.0 } else { span_x / (cols - 1).to_float() };
        let pitch_y = if rows <= 1 { 20.0 } else { span_y / (rows - 1).to_float() };
        let led_r = n::hi(2.8, n::lo(6.5, n::lo(pitch_x, pitch_y) * 0.34));
        let led_sides = if dl >= 2 { 12 } else if dl == 1 { 8 } else { 6 };
        for ri in 0..rows {
            let ly = opt_y - span_y * 0.5 + pitch_y * ri.to_float();
            for ci in 0..cols {
                let lx = -span_x * 0.5 + pitch_x * ci.to_float();
                m.add(lathe(`led_${ri}_${ci}`, m_emit, [lx, ly, z_belly - 1.4], [0.0, 0.0, -1.0], [
                    [0.0, 0.0], [led_r, 0.0], [led_r * 0.94, 1.8], [led_r * 0.62, 3.3], [0.0, 3.8]
                ], led_sides));
            }
        }

        // Flat low-profile clear optical cover rabbeted into optic_bezel lip & 0.8 mm clear of LED tips
        m.add(extrude("refractor_dome", m_optic, chamfer_rect_2d(bezel_w * 0.43, bezel_l * 0.44, bezel_w * 0.18), 2.3)
            .moved([0.0, opt_y, z_belly - 8.3]));
    } else if body_kind == "bell_cage" {
        let z_off = if mount_kind == "post_top" { height + 82.0 } else { 0.0 };
        let s_sides = if dl >= 2 { 32 } else if dl == 1 { 20 } else { 12 };

        if mount_kind == "post_top" {
            let br = mount_d * 0.5;
            let or_s = br + 8.0;
            m.add(extrude("pt_collar", m_primary, circle_2d(or_s, s_sides), [circle_2d(br, s_sides)], 124.0).moved([0.0, 0.0, -46.0]));
            m.add(lathe("pt_stop", m_primary, [0.0, 0.0, -1.5], [0.0, 0.0, 1.0], [
                [0.0, 0.0], [or_s, 0.0], [or_s, 18.0], [0.0, 18.0]
            ], s_sides));
            m.add(lathe("pt_base_cap", m_primary, [0.0, 0.0, 74.0], [0.0, 0.0, 1.0], [
                [0.0, 0.0], [or_s + 8.0, 0.0], [or_s + 14.0, 14.0], [0.0, 14.0]
            ], s_sides));
            m.add(rod("pt_stem", m_hw, [0.0, 0.0, 82.0], [0.0, 0.0, z_off - n::hi(260.0, height * 0.76) - 22.0], 10.0, 12));
            let sb = hex_bolt_washer("pt_set", m_hw, [or_s, 0.0, -22.0], [1.0, 0.0, 0.0], n::lo(8.0, fastener_m), dl);
            m.add(mirror_pair(sb, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            m.port("mount_in", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "pole_top", size: mount_d, gender: "female", radius: br });
        } else {
            m.port("mount_in", [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], #{ kind: "pendant_mount", size: mount_d, gender: "female", radius: mount_d * 0.5 });
        }

        // Fluted sand-cast neck gallery with proud vertical collar flange ABOVE bell_dome (+10 mm upward overlap onto nozzle)
        let gal_r_top = mount_d * 0.5 + 12.0;
        let gal_r_bot = n::hi(gal_r_top + 18.0, width * 0.21);
        m.add(lathe("bell_gallery", m_primary, [0.0, 0.0, z_off], [0.0, 0.0, 1.0], [
            [0.0, -64.0],
            [gal_r_bot + 4.0, -64.0],
            [gal_r_bot + 9.0, -58.0],
            [gal_r_bot + 9.0, -46.0],
            [gal_r_bot, -44.0],
            [gal_r_top + 4.0, -14.0],
            [gal_r_top + 4.0, 10.0],
            [0.0, 10.0]
        ], s_sides));

        // 8 (6 at dl==0) integral drafted sand-cast vertical flutes blending widely into gallery cone
        // Frame::at(o, [0, 0, 1]) maps local +x -> world +Y, local +y -> world -X.
        let g_r_top = gal_r_top + 4.0;
        let g_r_bot = gal_r_bot;
        let rib_bot = [[g_r_bot - 4.0, -8.5], [g_r_bot + 4.4, -2.4], [g_r_bot + 4.4, 2.4], [g_r_bot - 4.0, 8.5]];
        let rib_top = [[g_r_top - 4.0, -6.5], [g_r_top + 3.8, -2.0], [g_r_top + 3.8, 2.0], [g_r_top - 4.0, 6.5]];
        let g_rib = loft_frames("gal_rib", m_primary, [
            [[0.0, 0.0, z_off - 47.0], [0.0, 0.0, 1.0], rib_bot],
            [[0.0, 0.0, z_off - 12.0], [0.0, 0.0, 1.0], rib_top]
        ], true);
        let flute_n = if dl >= 1 { 8 } else { 6 };
        m.add(array_radial(g_rib, [0.0, 0.0, z_off], [0.0, 0.0, 1.0], flute_n, 0.0));

        // 4 radial M6 rim set-screws seated cleanly on the vertical collar rim ABOVE bell_dome
        if dl >= 1 {
            for ri in 0..4 {
                let a = (22.5 + 90.0 * ri.to_float()) * PI() / 180.0;
                let rn = [a.cos(), a.sin(), 0.0];
                let rp = [(gal_r_bot + 9.0) * a.cos(), (gal_r_bot + 9.0) * a.sin(), z_off - 52.0];
                m.add(hex_bolt_washer(`gal_screw_${ri}`, m_hw, rp, rn, n::lo(6.0, fastener_m), dl));
            }
        }

        // Thick-walled (6 mm) hollow RLM bell reflector dome starting cleanly BELOW collar flange
        let bell_r = width * 0.5;
        let r_g = n::lo(68.0, width * 0.24);
        let wall_t = 6.0;
        let bell_z_top = z_off - 58.0;
        let bell_z_bot = z_off - n::hi(140.0, height * 0.44);
        let b_mid_z = 0.5 * (bell_z_top + bell_z_bot);
        m.add(lathe("bell_dome", m_primary, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [gal_r_bot, bell_z_top + 4.0],
            [gal_r_bot + 4.0, bell_z_top - 2.0],
            [bell_r * 0.72, b_mid_z + 16.0],
            [bell_r, bell_z_bot + 10.0],
            [bell_r + 3.0, bell_z_bot + 2.0],
            [bell_r, bell_z_bot],
            [bell_r - wall_t, bell_z_bot + 4.0],
            [bell_r * 0.72 - wall_t, b_mid_z + 12.0],
            [gal_r_bot - wall_t, bell_z_top - 6.0],
            [gal_r_bot - wall_t, bell_z_top + 4.0]
        ], s_sides));

        // Hollow rounded-bottom well_glass jar with crisp vertical prismatic ribs (P4 lathe_fluted)
        let j_z_top = z_off - 70.0;
        let j_z_bot = z_off - n::hi(260.0, height * 0.76);
        let j_wall = 5.0;
        let r_in = r_g - j_wall;
        if r_in < 20.0 {
            throw `luminaire_head: bell_cage width (${width} mm) too narrow for hollow well_glass wall`;
        }
        let j_mid = 0.5 * (j_z_top + j_z_bot);
        let j_span = j_z_top - j_z_bot;
        let g_prof = [
            [r_in, j_z_top + 4.0],
            [r_g, j_z_top + 4.0],
            [r_g, j_z_bot + 42.0],
            [r_g * 0.94, j_z_bot + 26.0],
            [r_g * 0.78, j_z_bot + 13.0],
            [r_g * 0.50, j_z_bot + 4.0],
            [0.0, j_z_bot],
            [0.0, j_z_bot + j_wall + 1.0],
            [r_in * 0.48, j_z_bot + j_wall + 4.0],
            [r_in * 0.76, j_z_bot + j_wall + 12.0],
            [r_in * 0.92, j_z_bot + j_wall + 24.0],
            [r_in, j_z_bot + 42.0]
        ];
        let g_flutes = if dl >= 2 { 20 } else if dl == 1 { 16 } else { 10 };
        let g_sides = if dl >= 2 { 120 } else if dl == 1 { 96 } else { 60 };
        let well_glass = lathe_fluted("well_glass", m_optic, g_prof, g_sides, #{
            flutes: g_flutes,
            depth: 2.5,
            mode: "rib",
            z_range: [j_z_bot + 38.0, j_z_top - 8.0],
            fade: 9.0
        });
        m.add(well_glass);

        // Internal Edison socket cup + clear bulb envelope + slender glowing vertical filament core
        m.add(rod("lamp_stem", m_hw, [0.0, 0.0, j_z_top + 4.0], [0.0, 0.0, j_z_top - 32.0], 11.0, 12));
        m.add(lathe("lamp_socket", m_hw, [0.0, 0.0, j_z_top - 52.0], [0.0, 0.0, 1.0], [
            [0.0, 0.0], [16.5, 0.0], [17.5, 6.0], [15.5, 14.0], [17.0, 22.0], [0.0, 24.0]
        ], if dl >= 2 { 18 } else { 12 }));
        let b_r = n::lo(25.0, r_in - 10.0);
        if r_in - b_r < 6.0 {
            throw `luminaire_head: lamp bulb clearance (${r_in - b_r} mm) < required 6.0 mm inside well_glass`;
        }
        let b_z0 = j_z_top - 48.0;
        let b_z1 = n::hi(j_z_bot + 30.0, b_z0 - 88.0);
        let b_mid = 0.5 * (b_z0 + b_z1);
        m.add(lathe("bulb_glass", m_optic, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, b_z0], [13.0, b_z0], [b_r * 0.80, b_z0 - 20.0],
            [b_r, b_mid - 8.0], [b_r * 0.72, b_z1 + 10.0], [0.0, b_z1]
        ], if dl >= 2 { 20 } else { 12 }));
        // Slender glowing Edison filament cage core strictly inside bulb_glass
        let f_r = n::hi(3.5, n::lo(6.2, b_r * 0.28));
        m.add(lathe("lamp_bulb", m_emit, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, b_z0 - 10.0], [f_r * 0.78, b_z0 - 14.0], [f_r, b_mid - 6.0],
            [f_r * 0.88, b_z1 + 16.0], [0.0, b_z1 + 13.0]
        ], if dl >= 2 { 12 } else { 8 }));

        // Heavy wire_cage guard (true >= 8 mm 3D clearance outside ribbed fluted glass shell, anchored cleanly outside dome collar)
        if guard_kind == "wire_cage" {
            let cage_clear = 20.0;
            if cage_clear < 8.0 {
                throw `luminaire_head: wire_cage radial inner clearance (${cage_clear} mm) < 8.0 mm`;
            }
            let cage_r = r_g + cage_clear;
            let wr = if dl >= 1 { 3.2 } else { 2.8 };
            let w_sides = if dl >= 2 { 10 } else { 6 };
            let cage_parts = [];

            for h_spec in [
                [j_z_top - j_span * 0.28, cage_r],
                [j_mid, cage_r + 1.5],
                [j_z_bot + 10.0, cage_r * 0.94]
            ] {
                let hz = h_spec[0];
                let hr = h_spec[1];
                let h_pts = [];
                let hn = if dl >= 2 { 28 } else { 16 };
                for hi_k in 0..hn {
                    let a = 2.0 * PI() * hi_k.to_float() / hn.to_float();
                    h_pts.push([hr * a.cos(), hr * a.sin(), hz]);
                }
                let hoop = loop_tube(`cage_hoop_${hz.round().to_int()}`, m_hw, h_pts, wr, w_sides);
                cage_parts.push(hoop);
            }
            let hub_z = j_z_bot - 30.0;
            let hub = lathe("cage_hub", m_hw, [0.0, 0.0, hub_z - 3.0], [0.0, 0.0, 1.0], [
                [0.0, 0.0], [16.0, 0.0], [16.0, 7.0], [0.0, 7.0]
            ], 12);
            cage_parts.push(hub);
            let r_cnt = if dl >= 1 { 8 } else { 6 };
            // Compute outer bell_dome slope Z at r_wire_out so rib top embeds into the 6mm underside wall
            // without ever poking through the sloped outer dome skin!
            let rib_top_r = n::hi(r_g + 16.0, n::lo(bell_r * 0.72 - 3.0, cage_r));
            let r_w_out = rib_top_r + wr + 1.5;
            let dome_r0 = gal_r_bot + 4.0;
            let dome_z0 = bell_z_top - 2.0;
            let dome_r1 = bell_r * 0.72;
            let dome_z1 = b_mid_z + 16.0;
            let dome_r2 = bell_r;
            let dome_z2 = bell_z_bot + 10.0;
            let z_outer = if r_w_out <= dome_r0 {
                dome_z0
            } else if r_w_out <= dome_r1 {
                dome_z0 + (dome_z1 - dome_z0) * ((r_w_out - dome_r0) / n::hi(1.0, dome_r1 - dome_r0))
            } else {
                let u_d = n::lo(1.0, (r_w_out - dome_r1) / n::hi(1.0, dome_r2 - dome_r1));
                dome_z1 + (dome_z2 - dome_z1) * u_d
            };
            let z_rib_top = n::lo(z_outer - 2.5, j_z_top - 6.0);
            let z_rib_w1 = n::lo(z_rib_top - 10.0, j_z_top - j_span * 0.22);
            let rib_wp = [
                [rib_top_r, 0.0, z_rib_top],
                [cage_r, 0.0, z_rib_w1],
                [cage_r + 1.5, 0.0, j_mid],
                [cage_r * 0.94, 0.0, j_z_bot + 10.0],
                [cage_r * 0.72, 0.0, j_z_bot - 22.0],
                [10.0, 0.0, hub_z + 1.0]
            ];
            let rib_path = fillet_path_3d(rib_wp, 14.0, if dl >= 2 { 1.2 } else { 3.0 });
            let rib_one = tube("cage_rib", m_hw, rib_path, wr, w_sides);
            let ribs = array_radial(rib_one, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], r_cnt, 0.0);
            cage_parts.append(ribs);
            // Enforce real 3D triangle-to-triangle clearance (>= 8.0 mm) against fluted well_glass
            validate_clearance(well_glass, cage_parts, 8.0, "wire_cage_to_well_glass");
            m.add(cage_parts);
        }
    } else if body_kind == "flood_pod" {
        let pod_w = width;
        let pod_l = length;
        let pod_h = height;
        let s_sides = if dl >= 2 { 32 } else if dl == 1 { 20 } else { 12 };

        // Yoke clearance check accounting for rear (+24 mm) and dorsal (+14 mm) drafted fin_bank fins
        let visor_proj = if guard_kind == "visor_hood" { n::hi(48.0, pod_h * 0.30) } else { 0.0 };
        let tr = tilt_deg.abs() * PI() / 180.0;
        let rear_fin_proj = if fin_count > 0.0 { 24.0 } else { 0.0 };
        let top_fin_proj = if fin_count > 0.0 && pod_l >= 120.0 { 14.0 } else { 0.0 };
        let half_len_rot = (pod_l * 0.5 + rear_fin_proj) * tr.cos() + (pod_h * 0.5 + top_fin_proj) * tr.sin();
        let yoke_depth = n::hi(pod_l * 0.72 + 64.0, 204.0);
        if mount_kind == "flange_yoke" && yoke_depth < half_len_rot + 25.0 {
            throw `luminaire_head: rotated flood_pod clips yoke crossbar at tilt_deg=${tilt_deg} (yoke_depth ${yoke_depth.round()} mm < required ${(half_len_rot + 25.0).round()} mm)`;
        }

        let yoke_pivot_y = if mount_kind == "post_top" { 0.0 } else { -yoke_depth };
        let yoke_pivot_z = if mount_kind == "post_top" { pod_h * 0.5 + 114.0 } else { 0.0 };
        let yoke_chk_parts = [];

        if mount_kind == "post_top" {
            let br = mount_d * 0.5;
            let or_s = br + 8.0;
            m.add(extrude("pt_collar", m_primary, circle_2d(or_s, s_sides), [circle_2d(br, s_sides)], 124.0).moved([0.0, 0.0, -46.0]));
            m.add(lathe("pt_stop", m_primary, [0.0, 0.0, -1.5], [0.0, 0.0, 1.0], [
                [0.0, 0.0], [or_s, 0.0], [or_s, 18.0], [0.0, 18.0]
            ], s_sides));
            let sb = hex_bolt_washer("pt_set", m_hw, [or_s, 0.0, -22.0], [1.0, 0.0, 0.0], n::lo(8.0, fastener_m), dl);
            m.add(mirror_pair(sb, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            let y_cross = block("yoke_cross", m_hw, [-(pod_w * 0.5 + 26.0), -26.0, 74.0], [pod_w * 0.5 + 26.0, 26.0, 92.0]);
            yoke_chk_parts.push(y_cross);
            m.add(y_cross);
            let pt_arm_len = (yoke_pivot_z - 80.0 + 26.0);
            let ya_outer = chamfer_rect_2d(pt_arm_len * 0.5, 25.0, 7.0);
            let y_arm = if pt_arm_len >= 100.0 {
                let slot = chamfer_rect_2d(pt_arm_len * 0.5 - 32.0, 10.5, 4.5);
                slot.reverse();
                extrude_beveled("yoke_arm", m_hw, ya_outer, [slot], 14.0, 1.4)
            } else {
                extrude_beveled("yoke_arm", m_hw, ya_outer, 14.0, 1.4)
            };
            let y_arm_p = y_arm.turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
                .moved([pod_w * 0.5 + 10.0, 0.0, 0.5 * (78.0 + yoke_pivot_z + 20.0)]);
            let y_arms = mirror_pair(y_arm_p, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
            yoke_chk_parts.append(y_arms);
            m.add(y_arms);
            let p_boss = lathe("yoke_boss", m_hw, [pod_w * 0.5 + 23.5, yoke_pivot_y, yoke_pivot_z], [1.0, 0.0, 0.0], [
                [0.0, 0.0], [17.0, 0.0], [17.0, 4.5], [14.5, 6.0], [0.0, 6.0]
            ], 20);
            m.add(mirror_pair(p_boss, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            let p_bolt = hex_bolt_washer("yoke_pivot", m_hw, [pod_w * 0.5 + 29.5, yoke_pivot_y, yoke_pivot_z], [1.0, 0.0, 0.0], n::lo(10.0, fastener_m), dl);
            m.add(mirror_pair(p_bolt, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            m.add(rod("yoke_axle", m_hw, [-(pod_w * 0.5 + 14.0), yoke_pivot_y, yoke_pivot_z], [pod_w * 0.5 + 14.0, yoke_pivot_y, yoke_pivot_z], 10.0, 10));
            m.port("mount_in", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "pole_top", size: mount_d, gender: "female", radius: br });
        } else {
            // Circular flange disc (y = 0 .. -14) swallowing bracket_arm's protruding 7.6 mm bolt heads
            let fr = mount_d * 0.5;
            let ft = 14.0;
            let f_disc = lathe("flange_disc", m_hw, [0.0, 0.0, 0.0], [0.0, -1.0, 0.0], [
                [0.0, 0.0], [fr, 0.0], [fr, ft - 1.5], [fr - 1.5, ft], [0.0, ft]
            ], s_sides);
            yoke_chk_parts.push(f_disc);
            m.add(f_disc);
            let spec_m8 = iso_bolt_spec(8.0);
            let b_r = n::lo(fr - spec_m8.min_edge - 2.0, fr * 0.78);
            let b_ring = pattern_circle([0.0, -ft, 0.0], [0.0, -1.0, 0.0], b_r, 8);
            for bi in 0..b_ring.len() {
                m.add(hex_bolt_washer(`flange_bolt_${bi}`, m_hw, b_ring[bi].pos, [0.0, -1.0, 0.0], 8.0, dl));
            }
            // Twin chamfered skeletonized CNC U-yoke arms with inner weight-relief cutout slot + pivot bosses
            let y_x_in = pod_w * 0.5 + 10.0;
            let y_t = 14.0;
            let y_cross = extrude_beveled("yoke_cross", m_hw, chamfer_rect_2d(y_x_in + y_t, 28.0, 6.0), 18.0, 1.8)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([0.0, -11.0, 0.0]);
            yoke_chk_parts.push(y_cross);
            m.add(y_cross);
            let arm_len = yoke_depth - 20.0;
            let arm_outer = chamfer_rect_2d(arm_len * 0.5 + 22.0, 27.0, 12.0);
            let ya_raw = if arm_len >= 58.0 {
                let s_hx = (arm_len - 22.0) * 0.5;
                let s_hy = 12.0;
                let slot = chamfer_rect_2d(s_hx, s_hy, 5.0);
                // Shift slot slightly toward +lx (crossbar side) so pivot boss keeps extra solid steel meat
                let slot_shifted = [];
                for pt in slot { slot_shifted.push([pt[0] + 6.0, pt[1]]); }
                slot_shifted.reverse();
                extrude_beveled("yoke_arm", m_hw, arm_outer, [slot_shifted], y_t, 1.8)
            } else {
                extrude_beveled("yoke_arm", m_hw, arm_outer, y_t, 1.8)
            };
            let ya = ya_raw.turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([y_x_in, -(22.0 + arm_len * 0.5), 0.0]);
            let y_arms = mirror_pair(ya, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
            yoke_chk_parts.append(y_arms);
            m.add(y_arms);
            // Stepped cylindrical pivot boss collars + CNC degree-index disc & locking set-screws
            let p_idx = lathe("yoke_index_disc", m_hw, [y_x_in + y_t - 0.5, yoke_pivot_y, 0.0], [1.0, 0.0, 0.0], [
                [0.0, 0.0], [21.0, 0.0], [21.0, 3.2], [19.0, 4.4], [0.0, 4.4]
            ], 24);
            m.add(mirror_pair(p_idx, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            let p_boss = lathe("yoke_boss", m_hw, [y_x_in + y_t + 3.5, yoke_pivot_y, 0.0], [1.0, 0.0, 0.0], [
                [0.0, 0.0], [14.5, 0.0], [14.5, 4.0], [12.5, 5.2], [0.0, 5.2]
            ], 20);
            m.add(mirror_pair(p_boss, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            let p_bolt = hex_bolt_washer("yoke_pivot", m_hw, [y_x_in + y_t + 8.5, yoke_pivot_y, 0.0], [1.0, 0.0, 0.0], n::lo(10.0, fastener_m), dl);
            m.add(mirror_pair(p_bolt, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            if dl >= 1 {
                for l_ang in [0.0, 180.0] {
                    let la = l_ang * PI() / 180.0;
                    let ls = socket_cap(`yoke_lock_${l_ang.round().to_int()}`, m_hw, [y_x_in + y_t + 3.2, yoke_pivot_y + 17.5 * la.cos(), 17.5 * la.sin()], [1.0, 0.0, 0.0], 6.0, false, dl);
                    m.add(mirror_pair(ls.parts, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
            }
            let p_stub = rod("yoke_axle", m_hw, [-(y_x_in + 4.0), yoke_pivot_y, 0.0], [y_x_in + 4.0, yoke_pivot_y, 0.0], 10.0, 10);
            m.add(p_stub);
            m.port("mount_in", [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], #{ kind: "flange", size: mount_d, gender: "sym", radius: fr });
        }

        // Build flood_pod around local origin [0,0,0] (front optic faces -Y), then pitch by -tilt_deg about +X!
        let pitch_ang = -tilt_deg;
        let pod_parts = [];
        let phw = pod_w * 0.5;
        let phl = pod_l * 0.5;
        let phh = pod_h * 0.5;
        let bez_rim = n::hi(18.0, n::lo(26.0, n::lo(pod_w, pod_h) * 0.15));

        let body_d = pod_l - 26.0;
        let body_out = chamfer_rect_2d(phw, phh, n::lo(pod_w, pod_h) * 0.08);
        let p_body = extrude_beveled("pod_body", m_primary, body_out, body_d, 3.0)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([0.0, phl, 0.0]);
        pod_parts.push(p_body);

        // Substantial recessed perimeter cast bezel frame (28 mm deep) with counterbored M6 SHCS screws
        let bez_in = chamfer_rect_2d(phw - bez_rim, phh - bez_rim, n::lo(pod_w, pod_h) * 0.05);
        let p_bez = extrude_beveled("pod_bezel", m_primary, body_out, [bez_in], 28.0, 2.5)
            .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
            .moved([0.0, -phl + 28.0, 0.0]);
        pod_parts.push(p_bez);

        // 8 perimeter counterbored M6 socket_cap screws on front bezel frame (4 corners at dl>=0, +4 mid-edges at dl>=1)
        let b_sc_m = 6.0;
        let cx_off = phw - bez_rim * 0.62;
        let cz_off = phh - bez_rim * 0.62;
        for sx in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                let sc = socket_cap(`bez_c_${sx.round().to_int()}_${sz.round().to_int()}`, m_hw, [sx * cx_off, -phl, sz * cz_off], [0.0, -1.0, 0.0], b_sc_m, true, dl);
                pod_parts.append(sc.parts);
            }
        }
        if dl >= 1 {
            for mz in [-1.0, 1.0] {
                pod_parts.append(socket_cap(`bez_mz_${mz.round().to_int()}`, m_hw, [0.0, -phl, mz * (phh - bez_rim * 0.5)], [0.0, -1.0, 0.0], b_sc_m, true, dl).parts);
            }
            for mx in [-1.0, 1.0] {
                pod_parts.append(socket_cap(`bez_mx_${mx.round().to_int()}`, m_hw, [mx * (phw - bez_rim * 0.5), -phl, 0.0], [0.0, -1.0, 0.0], b_sc_m, true, dl).parts);
            }
        }

        // Rear (+Y) AND Dorsal (+Z) drafted root-filleted CNC heatsink fin_banks (P4 fin_bank) + Side (±X) cooling ribs
        let f_n = fin_count.to_int();
        if f_n > 0 {
            let f_span = pod_w * 0.78;
            let f_pitch = if f_n == 1 { 20.0 } else { f_span / (f_n - 1).to_float() };
            let r_root_t = n::hi(3.4, n::lo(7.0, f_pitch * 0.42));
            let r_tip_t = n::hi(2.0, r_root_t * 0.56);
            let r_fins = fin_bank("pod_rfin", m_primary, #{
                count: f_n,
                pitch: f_pitch,
                length: n::hi(36.0, pod_h - 38.0),
                height: 23.0,
                root_t: r_root_t,
                tip_t: r_tip_t,
                root_fillet: n::lo(2.0, (f_pitch - r_root_t) * 0.30),
                tip_bevel: 0.9,
                end_taper: 14.0
            });
            for rf in r_fins {
                pod_parts.push(rf.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0).moved([0.0, phl - 1.5, 0.0]));
            }
            if pod_l >= 120.0 {
                let d_span = pod_w * 0.72;
                let d_pitch = if f_n == 1 { 20.0 } else { d_span / (f_n - 1).to_float() };
                let d_root_t = n::hi(3.0, n::lo(6.4, d_pitch * 0.42));
                let d_tip_t = n::hi(1.8, d_root_t * 0.58);
                let d_fins = fin_bank("pod_tfin", m_primary, #{
                    count: f_n,
                    pitch: d_pitch,
                    length: n::hi(40.0, pod_l - 42.0),
                    height: 13.0,
                    root_t: d_root_t,
                    tip_t: d_tip_t,
                    root_fillet: n::lo(1.8, (d_pitch - d_root_t) * 0.30),
                    tip_bevel: 0.8,
                    end_taper: 12.0
                });
                for df in d_fins {
                    pod_parts.push(df.moved([0.0, 10.0, phh - 1.5]));
                }
            }
        }
        // 3 horizontal CNC cooling strakes on each left/right flank (±X)
        if pod_l >= 120.0 && pod_h >= 120.0 {
            let side_z_span = pod_h * 0.52;
            for si in 0..3 {
                let sz = -side_z_span * 0.5 + side_z_span * si.to_float() / 2.0;
                let sr = block(`pod_srib_${si}`, m_primary, [phw - 3.5, -phl + 32.0, sz - 4.0], [phw + 4.5, phl - 12.0, sz + 4.0]);
                pod_parts.append(mirror_pair(sr, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }
        }

        // Enlarged full-aperture 2x2 stepped parabolic TIR reflector cups behind clear glass
        let inner_hw = phw - bez_rim;
        let inner_hh = phh - bez_rim;
        let rx_off = inner_hw * 0.49;
        let rz_off = inner_hh * 0.50;
        let cup_r = n::lo(inner_hw * 0.46, inner_hh * 0.47);
        let y_back_cup = -phl + 29.5;
        let y_cup_front = -phl + 13.5;
        let y_glass_back = -phl + 11.0;  // 2.5 mm gap in front of reflector cups
        let y_glass_front = -phl + 7.5;  // 7.5 mm deep recess behind bezel lip -phl
        if y_cup_front - y_glass_back < 1.8 || y_glass_front - (-phl) < 2.0 {
            throw `luminaire_head: flood_pod optical glass separation < 1.8 mm`;
        }
        for gx in [-1.0, 1.0] {
            for gz in [-1.0, 1.0] {
                let cx = gx * rx_off;
                let cz = gz * rz_off;
                pod_parts.push(lathe(`cup_${gx.round().to_int()}_${gz.round().to_int()}`, m_hw, [cx, y_back_cup, cz], [0.0, -1.0, 0.0], [
                    [cup_r * 0.30, 0.0],
                    [cup_r * 0.56, 4.8],
                    [cup_r * 0.80, 10.2],
                    [cup_r, 15.0],
                    [cup_r, 16.0],
                    [cup_r * 0.88, 16.0],
                    [cup_r * 0.30, 1.5]
                ], if dl >= 2 { 24 } else { 14 }));
                pod_parts.push(lathe(`led_${gx.round().to_int()}_${gz.round().to_int()}`, m_emit, [cx, y_back_cup + 1.0, cz], [0.0, -1.0, 0.0], [
                    [0.0, 0.0], [cup_r * 0.44, 0.0], [cup_r * 0.36, 5.5], [0.0, 8.0]
                ], if dl >= 2 { 16 } else { 10 }));
            }
        }
        pod_parts.push(block("pod_glass", m_optic, [-(phw - bez_rim + 2.5), y_glass_front, -(phh - bez_rim + 2.5)], [phw - bez_rim + 2.5, y_glass_back, phh - bez_rim + 2.5]));

        // Substantial cast-alloy 3-sided glare visor_hood (7.0 mm wall, 1.6 mm bevel)
        if guard_kind == "visor_hood" {
            let vt = 7.0;
            let v_top = extrude_beveled("visor_top", m_primary, chamfer_rect_2d(phw + 2.0, visor_proj * 0.5 + 9.0, 7.0), vt, 1.6)
                .moved([0.0, -phl - visor_proj * 0.5 + 4.5, phh - vt + 0.5]);
            pod_parts.push(v_top);
            let wing_pts = [
                [-phl - visor_proj + 1.0, phh - 1.5],
                [-phl + 11.0, phh - 1.5],
                [-phl + 11.0, -phh * 0.28],
                [-phl - 5.0, -phh * 0.28]
            ];
            let wing = extrude_beveled("visor_side", m_primary, wing_pts, vt, 1.6)
                .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0)
                .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                .moved([phw - vt + 2.0, 0.0, 0.0]);
            pod_parts.append(mirror_pair(wing, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        }

        let moved_pod = [];
        for p in pod_parts {
            moved_pod.push(p.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], pitch_ang).moved([0.0, yoke_pivot_y, yoke_pivot_z]));
        }
        // Validate real 3D triangle clearance between tilted pod (with fins & visor) and U-yoke
        if yoke_chk_parts.len() > 0 {
            validate_clearance(moved_pod, yoke_chk_parts, 4.0, "flood_pod_to_yoke");
        }
        m.add(moved_pod);
        if photocell {
            let pc_z_top = yoke_pivot_z + phh + top_fin_proj;
            m.add(photocell_dome_parts(m_primary, m_hw, m_optic, 0.0, yoke_pivot_y, pc_z_top, dl));
        } else {
            m.site("photocell_top", [0.0, 0.0, 1.0], [0.0, yoke_pivot_y, yoke_pivot_z + phh + top_fin_proj], [82.0, 82.0]);
        }
    } else {
        // carriage_lantern: open forged oval bail_eye + 10-slot chimney + ogee bell roof + corner-mullion brass latch & hinges + hurricane globe
        let z_base = if mount_kind == "post_top" { height + 72.0 } else { 0.0 };
        let s_sides = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 10 };
        let top_hw = width * 0.44;
        let bot_hw = width * 0.32;
        let cupola_top_off = n::lo(76.0, height * 0.16);
        let roof_z_top = z_base - n::lo(104.0, height * 0.22);
        let eaves_z = z_base - n::lo(180.0, height * 0.38);
        let sill_z = z_base - height * 0.76;
        let basin_z_bot = z_base - height;

        if mount_kind == "bail_eye" {
            // Open forged oval ring in YZ plane centered at [0, 0, -4.0] (clears cross-pin & < 22 mm jaw / < 18 mm ceiling)
            let ring_pts = [];
            let rn = if dl >= 2 { 24 } else { 16 };
            let ry = 13.0;
            let rz = 15.8;
            let cy_z = -4.0;
            let rw = 3.6;
            for ri in 0..rn {
                let a = 2.0 * PI() * ri.to_float() / rn.to_float();
                ring_pts.push([0.0, ry * a.cos(), cy_z + rz * a.sin()]);
            }
            m.add(loop_tube("bail_eye", m_primary, ring_pts, rw, if dl >= 2 { 10 } else { 8 }));
            // Forged crown saddle collar + twin opposing M6 rivets anchoring bail_eye into cupola neck
            let neck_bot = -(cupola_top_off - 16.0);
            let neck_top = n::lo(-18.5, neck_bot + 12.0);
            if neck_top > cy_z - rz - 4.0 {
                m.add(lathe("bail_staple", m_primary, [0.0, 0.0, cy_z - rz - 6.0], [0.0, 0.0, 1.0], [
                    [0.0, 0.0], [11.5, 0.0], [12.0, 5.2], [9.5, 9.0], [0.0, 9.0]
                ], 16));
                m.add(lathe("bail_collar", m_primary, [0.0, 0.0, cy_z - rz - 8.5], [0.0, 0.0, 1.0], [
                    [0.0, 0.0], [16.0, 0.0], [16.0, 4.5], [13.5, 6.2], [0.0, 6.2]
                ], 16));
                if dl >= 1 {
                    let brv = rivet_domed("bail_riv", m_hw, [15.5, 0.0, cy_z - rz - 6.2], [1.0, 0.0, 0.0], 6.0, dl);
                    m.add(mirror_pair(brv, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                }
                m.add(lathe("bail_neck", m_primary, [0.0, 0.0, neck_bot], [0.0, 0.0, 1.0], [
                    [0.0, 0.0], [26.0, 0.0], [22.0, (neck_top - neck_bot) * 0.45], [10.0, neck_top - neck_bot], [0.0, neck_top - neck_bot]
                ], s_sides));
            } else {
                m.add(lathe("bail_neck", m_primary, [0.0, 0.0, -(cupola_top_off - 16.0)], [0.0, 0.0, 1.0], [
                    [0.0, 0.0], [24.0, 0.0], [18.0, cupola_top_off * 0.35], [10.0, cupola_top_off - 28.0], [10.0, cupola_top_off - 16.0], [0.0, cupola_top_off - 16.0]
                ], s_sides));
            }
            m.port("mount_in", [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], #{ kind: "clevis", size: mount_d, gender: "male", radius: mount_d * 0.5 });
        } else {
            let br = mount_d * 0.5;
            let or_s = br + 8.0;
            m.add(extrude("pt_collar", m_primary, circle_2d(or_s, s_sides), [circle_2d(br, s_sides)], 124.0).moved([0.0, 0.0, -46.0]));
            m.add(lathe("pt_stop", m_primary, [0.0, 0.0, -1.5], [0.0, 0.0, 1.0], [
                [0.0, 0.0], [or_s, 0.0], [or_s, 18.0], [0.0, 18.0]
            ], s_sides));
            m.add(lathe("pt_cap", m_primary, [0.0, 0.0, 70.0], [0.0, 0.0, 1.0], [
                [0.0, 0.0], [or_s + 4.0, 0.0], [or_s + 6.0, 14.0], [or_s * 0.72, 30.0], [0.0, 30.0]
            ], s_sides));
            let sb = hex_bolt_washer("pt_set", m_hw, [or_s, 0.0, -22.0], [1.0, 0.0, 0.0], n::lo(8.0, fastener_m), dl);
            m.add(mirror_pair(sb, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            m.add(lathe("pt_finial", m_primary, [0.0, 0.0, z_base - cupola_top_off + 14.0], [0.0, 0.0, 1.0], [
                [0.0, 0.0], [26.0, 0.0], [18.0, 22.0], [10.0, 40.0], [0.0, 48.0]
            ], s_sides));
            m.port("mount_in", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "pole_top", size: mount_d, gender: "female", radius: br });
        }

        // Punched upright-arched ventilated chimney crown (P4 punched_shell) + turned bell cupola cap
        m.add(lathe("cupola_cap", m_primary, [0.0, 0.0, z_base - cupola_top_off], [0.0, 0.0, 1.0], [
            [0.0, 0.0], [48.0, 0.0], [52.0, 6.0], [44.0, 14.0], [26.0, 21.0], [0.0, 22.0]
        ], s_sides));
        let neck_h = n::hi(14.0, (z_base - cupola_top_off + 4.0) - roof_z_top);
        let shell_h = neck_h + 4.0;
        let slot_n = if dl >= 1 { 10 } else { 6 };
        let slot_h = n::hi(6.0, n::lo(shell_h * 0.62, shell_h - 6.0));
        let slot_w = n::hi(4.5, n::lo(11.0, (2.0 * PI() * 33.0 / slot_n.to_float()) * 0.42));
        m.add(punched_shell("cupola_neck", m_primary, #{
            r_bot: 36.0,
            r_top: 32.0,
            wall_t: 3.5,
            height: shell_h,
            sides: if dl >= 2 { 40 } else { 30 },
            slot_count: slot_n,
            slot_w: slot_w,
            slot_h: slot_h,
            slot_z: shell_h * 0.5,
            arched: true
        }).moved([0.0, 0.0, roof_z_top - 2.0]));

        // Balanced curved ogee/bell 4-sided cupola roof (P4 loft_spline) + modest cornice eaves
        let roof_rise = roof_z_top - eaves_z;
        let eaves_h = n::lo(10.0, roof_rise * 0.20);
        let z_ogee = eaves_z + roof_rise * 0.48;
        let hw_eaves = top_hw + 11.0;
        let hw_ogee = 44.0 + (hw_eaves - 44.0) * 0.44;
        m.add(loft_spline("cupola_roof", m_primary, [
            [[0.0, 0.0, eaves_z - 10.0], [0.0, 0.0, 1.0], rect_2d(top_hw + 6.0, top_hw + 6.0)],
            [[0.0, 0.0, eaves_z], [0.0, 0.0, 1.0], rect_2d(hw_eaves, hw_eaves)],
            [[0.0, 0.0, eaves_z + eaves_h], [0.0, 0.0, 1.0], rect_2d(hw_eaves, hw_eaves)],
            [[0.0, 0.0, z_ogee], [0.0, 0.0, 1.0], rect_2d(hw_ogee, hw_ogee)],
            [[0.0, 0.0, roof_z_top + 4.0], [0.0, 0.0, 1.0], rect_2d(45.0, 45.0)]
        ], if dl >= 1 { 2 } else { 1 }, true));
        // 4 subtle corner cornice rivet bosses along eaves edge
        if dl >= 1 {
            let rv = rivet_domed("eave_riv", m_hw, [hw_eaves - 9.0, hw_eaves - 9.0, eaves_z + eaves_h * 0.5], [1.0, 1.0, 0.0], 6.0, dl);
            m.add(array_radial(rv, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 4, 0.0));
        }

        // Sturdy chamfered square cast-iron corner mullions (+4 mm overlap into cornice & sill -> 1 merged iron skin!)
        let mul_hw = 7.5;
        let m_sec = chamfer_rect_2d(mul_hw, mul_hw, 1.8);
        let mc = [
            [top_hw, top_hw, eaves_z + 4.0],
            [bot_hw, bot_hw, sill_z - 4.0]
        ];
        let one_mul = tapered_sweep("mullion", m_primary, m_sec, m_sec, mc, [1.0, 0.0, 0.0]);
        m.add(array_radial(one_mul, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 4, 0.0));

        // Planar-mitered rebate upper & lower iron glazing frames (15 mm P4 mitered_frame) + solid sill floor pan
        let er = top_hw + 1.5;
        let sr = bot_hw + 1.5;
        m.add(mitered_frame("eaves_ring", m_primary, "rebate", [15.0, 15.0, 3.8, 4.8], [
            [-er, -er, eaves_z - 8.5], [er, -er, eaves_z - 8.5],
            [er, er, eaves_z - 8.5], [-er, er, eaves_z - 8.5]
        ], true));
        m.add(mitered_frame("sill_frame", m_primary, "rebate", [15.0, 15.0, 3.8, 4.8], [
            [-sr, -sr, sill_z - 4.5], [sr, -sr, sill_z - 4.5],
            [sr, sr, sill_z - 4.5], [-sr, sr, sill_z - 4.5]
        ], true));
        m.add(extrude("sill_plate", m_primary, rect_2d(bot_hw + 6.0, bot_hw + 6.0), 10.0)
            .moved([0.0, 0.0, sill_z - 10.0]));

        // Corner-mullion-anchored brass door latch (+X,+Y) & 2 butt-hinges (+X,-Y) — zero floating parts!
        let cage_h = eaves_z - sill_z;
        let mid_z = 0.5 * (eaves_z + sill_z);
        let mid_hw = bot_hw + (top_hw - bot_hw) * (mid_z - sill_z) / n::hi(1.0, cage_h);
        let hz_span = n::lo(42.0, cage_h * 0.25);

        // Shaped brass turn-catch latch anchored directly onto front-right corner mullion (+mid_hw, +mid_hw)
        m.add(extrude_beveled("door_latch_plate", m_hw, chamfer_rect_2d(7.5, 11.0, 2.0), 18.0, 0.8)
            .moved([mid_hw + 1.5, mid_hw + 0.5, mid_z - 9.0]));
        m.add(extrude_beveled("door_latch_lever", m_hw, chamfer_rect_2d(10.0, 3.2, 1.2), 4.5, 0.6)
            .moved([mid_hw + 7.5, mid_hw + 3.5, mid_z - 2.2]));

        // 2 brass butt-hinges anchored directly onto front-left corner mullion (+hw(z), -hw(z))
        for hz_off in [-hz_span, hz_span] {
            let hz = mid_z + hz_off;
            let hw_z = bot_hw + (top_hw - bot_hw) * (hz - sill_z) / n::hi(1.0, cage_h);
            m.add(extrude_beveled(`hinge_leaf_${hz_off.round().to_int()}`, m_hw, chamfer_rect_2d(5.0, 5.5, 1.2), 14.0, 0.6)
                .moved([hw_z + 1.0, -(hw_z - 1.0), hz - 7.0]));
            m.add(rod(`door_hinge_${hz_off.round().to_int()}`, m_hw, [hw_z + 5.0, -(hw_z + 1.0), hz - 9.0], [hw_z + 5.0, -(hw_z + 1.0), hz + 9.0], 3.8, 8));
        }

        // 4 tilted trapezoidal clear glass side panes (4 mm thick, rabbeted +2.5 mm into mullions)
        let pane_top_z = eaves_z - 12.0;
        let pane_bot_z = sill_z + 3.0;
        let p_one = loft_frames("glass_pane", m_optic, [
            [[0.0, bot_hw - 1.5, pane_bot_z], [0.0, 0.0, 1.0], [[-2.0, -bot_hw + 2.5], [2.0, -bot_hw + 2.5], [2.0, bot_hw - 2.5], [-2.0, bot_hw - 2.5]]],
            [[0.0, top_hw - 1.5, pane_top_z], [0.0, 0.0, 1.0], [[-2.0, -top_hw + 2.5], [2.0, -top_hw + 2.5], [2.0, top_hw - 2.5], [-2.0, top_hw - 2.5]]]
        ], true);
        m.add(array_radial(p_one, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 4, 0.0));

        // Wider stepped brass oil burner fount + inner clear glass hurricane chimney + warm-amber flame core
        let clear_h = pane_top_z - pane_bot_z;
        let burn_h = n::lo(54.0, clear_h * 0.40);
        let burn_sc = burn_h / 54.0;
        let r_fount = n::lo(42.0, bot_hw * 0.56);
        m.add(lathe("oil_burner", m_hw, [0.0, 0.0, sill_z + 2.0], [0.0, 0.0, 1.0], [
            [0.0, 0.0],
            [r_fount * 0.78, 0.0],
            [r_fount, 14.0 * burn_sc],
            [r_fount * 0.92, 26.0 * burn_sc],
            [r_fount * 0.46, 36.0 * burn_sc],
            [r_fount * 0.54, 46.0 * burn_sc],
            [r_fount * 0.36, burn_h],
            [0.0, burn_h]
        ], s_sides));

        let flame_r = n::hi(4.5, n::lo(12.5, bot_hw - 30.0));
        let flame_z0 = sill_z + burn_h - 1.0;
        let flame_h = n::hi(12.0, n::lo(58.0, (pane_top_z - flame_z0) * 0.62));
        let fl_sc = flame_h / 58.0;
        m.add(lathe("flame_core", m_emit, [0.0, 0.0, flame_z0], [0.0, 0.0, 1.0], [
            [0.0, 0.0], [flame_r * 0.68, 8.0 * fl_sc], [flame_r, 22.0 * fl_sc], [flame_r * 0.48, 42.0 * fl_sc], [0.0, flame_h]
        ], if dl >= 2 { 18 } else { 10 }));

        // Clear glass hurricane chimney globe around flame (disjoint outside flame & inside glass panes)
        let globe_r = n::lo(bot_hw - 14.0, flame_r + 12.0);
        let globe_top = n::lo(pane_top_z - 6.0, flame_z0 + flame_h + 24.0);
        let globe_h = globe_top - (sill_z + burn_h - 2.0);
        if globe_r >= flame_r + 4.5 && globe_h >= flame_h + 10.0 {
            let g_sc = globe_h;
            m.add(lathe("hurricane_globe", m_optic, [0.0, 0.0, sill_z + burn_h - 2.0], [0.0, 0.0, 1.0], [
                [0.0, 0.0],
                [r_fount * 0.38, 0.0],
                [globe_r, g_sc * 0.28],
                [globe_r * 0.94, g_sc * 0.50],
                [globe_r * 0.56, g_sc * 0.78],
                [globe_r * 0.50, g_sc],
                [0.0, g_sc]
            ], if dl >= 2 { 22 } else { 14 }));
        }

        // Turned bottom cast-iron oil basin + finial knob (strictly monotonic Z across all heights 90..550)
        let basin_top = sill_z - 8.0;
        let basin_h = n::hi(12.0, basin_top - basin_z_bot);
        m.add(lathe("oil_basin", m_primary, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
            [0.0, basin_z_bot],
            [11.0, basin_z_bot + basin_h * 0.16],
            [7.0, basin_z_bot + basin_h * 0.32],
            [bot_hw * 0.65, basin_z_bot + basin_h * 0.58],
            [bot_hw + 2.0, basin_top],
            [0.0, basin_top]
        ], s_sides));
    }

    m.report("luminaire_head", #{
        body_kind: body_kind,
        mount_kind: mount_kind,
        optic_kind: optic_kind,
        guard_kind: guard_kind,
        fin_count: fin_count,
        tilt_deg: tilt_deg,
        lit: lit,
        photocell: photocell,
        width: width,
        length: length,
        height: height,
        mount_d: mount_d,
        material_kind: mat_kind,
        detail: dl
    });
    m
}
