// Universal fastened mounting plate, tapered split clamp collar / U-bolt saddle, and gusseted shelf/socket bracket
// (System 2 of 4; D-10, D-11, D-14, D-15).
// Coordinate frames:
//   flat_plate / gusset_bracket: back mating plane at Z = 0 facing -Z (mount_back), protrudes along +Z.
//   clamp_collar: shaft axis along +Z centered at (0, 0, 0), band spans Z = -height/2..+height/2;
//                 flat mounting pad faces -Y (matching structural_post face_0_front); collar_bore faces [0, 0, -1].
import "_works" as n;

fn help() {
    #{ role: "mount",
       makes: "a universal bolted/riveted flat plate, tapered split clamp collar or U-bolt saddle, and gusseted shelf/socket bracket with ISO metric fasteners, polygon-aware edge/pitch clearance checks, optional rubber gasket, counterbored SHCS pockets, and typed Port/Site contracts",
       fits: #{ kind: "fastened_plate", min: [60, 60, 6], max: [800, 800, 600], styles: ["civil", "industrial", "sci-fi", "frontier"], ports: ["mount_back", "bracket_out", "collar_bore", "receiver_out"] },
       units: "mm",
       fields: #{
           form: "mount architecture: flat_plate, clamp_collar, or gusset_bracket (flat_plate)",
           shape: "plate contour for flat_plate/gusset_bracket: rect_chamfered, rect_rounded, octagonal, or round (rect_chamfered)",
           width: "plate width X (or OD for round/octagonal) in mm, 60..800 (200)",
           height: "plate height Y in mm, 60..800 (200); collar band height Z for clamp_collar, 40..300 (110)",
           thickness: "plate, backplate, or collar band wall thickness in mm, 6..60 (14)",
           fastener_kind: "ISO fastener: hex_bolt_washer, socket_cap, rivet_domed, or anchor_stud (hex_bolt_washer)",
           fastener_m: "ISO metric diameter M: 6, 8, 10, 12, 16, 20, 24, or 30 (10)",
           pattern: "fastener layout: corners, perimeter, grid, or circle (corners)",
           cols: "rectangular pattern columns, 1..8 (>= 2 for perimeter) (2)",
           rows: "rectangular pattern rows, 1..8 (>= 2 for perimeter) (2)",
           bolt_count: "circular pattern fastener count, 3..16 (6)",
           inset: "edge inset for patterns in mm, >= 0 (auto clearing min_edge and chamfers)",
           counterbore: "true for sub-flush counterbored socket_cap recess pockets (false; true for socket_cap when thickness >= k + 2.5)",
           gasket: "true to add recessed perimeter black rubber gasket on mating face (false)",
           boss_h: "optional raised central standoff boss height in mm, 0..80 (0)",
           gussets: "symmetric stiffening gussets: 0, 2, or 4 (0; 2 for gusset_bracket)",
           clamp_mode: "clamp_collar mechanism: split_two_bolt or u_bolt_saddle (split_two_bolt)",
           shaft_section: "host shaft section for clamp_collar: round, octagonal, hex, or square_chamfered (round)",
           shaft_d_bot: "host shaft OD at collar bottom (-height/2) in mm, 40..560 (160)",
           shaft_d_top: "host shaft OD at collar top (+height/2) in mm, 40..shaft_d_bot (shaft_d_bot)",
           pad_w: "flat front mounting pad width for clamp_collar in mm, 60..420 (max(150, shaft_d_bot * 0.95))",
           pad_h: "flat front mounting pad height for clamp_collar in mm, 60..420 (max(180, height * 1.4))",
           shelf_d: "outward projection of shelf or receiver socket in mm, 60..500 (180)",
           shelf_t: "shelf plate or receiver socket wall thickness in mm, 6..40 (12)",
           receiver_kind: "gusset_bracket outward interface: shelf, round_socket, or rect_socket (shelf)",
           receiver_d: "inner bore or width of receiver socket in mm, 24..220 (60)",
           material_kind: "primary material: galv_steel, painted_steel, cast_iron, or anodized_alu (galv_steel)",
           paint: "optional paint override name from _works palette",
           trim: "optional fastener/hardware trim paint override"
       },
       places: #{
           mount_back: "back mating site at Z = 0 facing -Z (flat_plate, gusset_bracket)",
           mount_front: "clear front mounting site facing +Z (flat_plate)",
           bracket_out: "typed outward mount port (flat_plate, clamp_collar)",
           collar_bore: "typed mount_ring female port at (0, 0, 0) facing -Z (clamp_collar)",
           pad_front: "dead-flush flat front pad site facing -Y (clamp_collar)",
           shelf_top: "unobstructed shelf upper site facing +Y (gusset_bracket shelf)",
           receiver_out: "typed outward socket/flange port (gusset_bracket)"
       },
       example: #{ form: "flat_plate", shape: "rect_chamfered", width: 220, height: 280, thickness: 22, fastener_kind: "socket_cap", fastener_m: 12, counterbore: true, gasket: true, pattern: "corners", boss_h: 12, gussets: 2, material_kind: "anodized_alu" } }
}

// ---- 2D outline helpers (strictly CCW)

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

fn plate_outline_2d(shape, w, h, dl) {
    let hx = w * 0.5;
    let hy = h * 0.5;
    let m = n::lo(w, h);
    if shape == "rect_chamfered" {
        return chamfer_rect_2d(hx, hy, m * 0.08);
    }
    if shape == "rect_rounded" {
        let r = m * 0.12;
        let steps = if dl >= 2 { 5 } else if dl == 1 { 3 } else { 2 };
        return fillet_poly([[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]], r, steps);
    }
    if shape == "octagonal" {
        let r = m * 0.5;
        let pts = [];
        for i in 0..8 {
            let a = PI() / 8.0 + 2.0 * PI() * i.to_float() / 8.0;
            pts.push([r * a.cos(), r * a.sin()]);
        }
        return pts;
    }
    // round
    let sides = if dl >= 2 { 36 } else if dl == 1 { 24 } else { 14 };
    circle_2d(m * 0.5, sides)
}

fn rect_2d(hx, hy) {
    [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]]
}

// Offset an axis-scaled radial outline cleanly (for perimeter rubber gasket rim).
fn scale_outline(pts, sx, sy) {
    let out = [];
    for p in pts {
        out.push([p[0] * sx, p[1] * sy]);
    }
    out
}

// Polygonal half-collar band cross-section (CCW) wrapping either rear (+Y, side_sign = +1)
// or front (-Y, side_sign = -1) half of a tapered polygonal shaft with wall thickness `wall_t`
// and split half-gap `gap` along Y = 0.
fn half_poly_section(section, r_in, wall_t, side_sign, gap) {
    let r_out = r_in + wall_t;
    let half_ang = if section == "octagonal" {
        [PI() / 8.0, 3.0 * PI() / 8.0, 5.0 * PI() / 8.0, 7.0 * PI() / 8.0]
    } else if section == "hex" {
        [PI() / 6.0, PI() / 2.0, 5.0 * PI() / 6.0]
    } else {
        // square_chamfered
        []
    };

    let outer = [];
    let inner = [];

    if section == "square_chamfered" {
        let c = r_in * 0.14;
        let co = r_out * 0.14;
        if side_sign > 0.0 {
            outer = [[r_out, gap], [r_out, r_out - co], [r_out - co, r_out], [-r_out + co, r_out], [-r_out, r_out - co], [-r_out, gap]];
            inner = [[r_in, gap], [r_in, r_in - c], [r_in - c, r_in], [-r_in + c, r_in], [-r_in, r_in - c], [-r_in, gap]];
        } else {
            outer = [[-r_out, -gap], [-r_out, -r_out + co], [-r_out + co, -r_out], [r_out - co, -r_out], [r_out, -r_out + co], [r_out, -gap]];
            inner = [[-r_in, -gap], [-r_in, -r_in + c], [-r_in + c, -r_in], [r_in - c, -r_in], [r_in, -r_in + c], [r_in, -gap]];
        }
    } else if side_sign > 0.0 {
        let x_edge_in = r_in * (half_ang[0]).cos();
        let x_edge_out = r_out * (half_ang[0]).cos();
        outer.push([x_edge_out, gap]);
        for a in half_ang {
            outer.push([r_out * a.cos(), r_out * a.sin()]);
        }
        outer.push([-x_edge_out, gap]);

        inner.push([x_edge_in, gap]);
        for a in half_ang {
            inner.push([r_in * a.cos(), r_in * a.sin()]);
        }
        inner.push([-x_edge_in, gap]);
    } else {
        let x_edge_in = r_in * (half_ang[0]).cos();
        let x_edge_out = r_out * (half_ang[0]).cos();
        outer.push([-x_edge_out, -gap]);
        for a in half_ang {
            let am = a + PI();
            outer.push([r_out * am.cos(), r_out * am.sin()]);
        }
        outer.push([x_edge_out, -gap]);

        inner.push([-x_edge_in, -gap]);
        for a in half_ang {
            let am = a + PI();
            inner.push([r_in * am.cos(), r_in * am.sin()]);
        }
        inner.push([x_edge_in, -gap]);
    }

    // Concatenate outer CCW then inner reversed to form a single simple C-shaped ring section
    let loop_pts = [];
    for p in outer { loop_pts.push(p); }
    let idx = inner.len() - 1;
    while idx >= 0 {
        loop_pts.push(inner[idx]);
        idx -= 1;
    }
    loop_pts
}

// Radial flat-face distance to outer surface along -Y for a given shaft section.
fn shaft_flat_dist(r, section) {
    if section == "octagonal" { r * (PI() / 8.0).cos() }
    else if section == "hex" { r * (PI() / 6.0).cos() }
    else { r }
}

// Envelope radius of an ISO fastener head/washer for clearance calculations.
fn fastener_env_r(spec, kind) {
    if kind == "hex_bolt_washer" || kind == "anchor_stud" { spec.washer_od * 0.5 }
    else if kind == "socket_cap" { spec.socket_d * 0.5 }
    else { spec.rivet_d * 0.5 }
}

// Place one ISO fastener instance at `pos` with outward `normal`. Returns #{ parts, cutter }.
fn build_fastener(nm, mat_f, pos, normal, size_m, kind, counterbore, dl) {
    if kind == "hex_bolt_washer" {
        return #{ parts: hex_bolt_washer(nm, mat_f, pos, normal, size_m, dl), cutter: () };
    }
    if kind == "anchor_stud" {
        return #{ parts: anchor_stud(nm, mat_f, pos, normal, size_m, size_m * 0.65, false, dl), cutter: () };
    }
    if kind == "socket_cap" {
        return socket_cap(nm, mat_f, pos, normal, size_m, counterbore, dl);
    }
    #{ parts: [rivet_domed(nm, mat_f, pos, normal, size_m, dl)], cutter: () }
}

// Build a visible perimeter black rubber gasket ring seated along the back mating plane (Z = 0..4 mm).
// Extends slightly proud of the plate outer edge (no z-fighting with Z = 0 back face).
fn build_gasket(m_gasket, outline, w, h, thickness) {
    let g_t = n::lo(4.0, thickness * 0.45);
    let pad_x = (w + 5.0) / w;
    let pad_y = (h + 5.0) / h;
    let in_x = n::hi(0.55, (w - 14.0) / w);
    let in_y = n::hi(0.55, (h - 14.0) / h);
    let g_out = scale_outline(outline, pad_x, pad_y);
    let g_in = scale_outline(outline, in_x, in_y);
    extrude("gasket", m_gasket, g_out, [g_in], g_t)
}

// Check valid integer enum values cleanly.
fn is_valid_metric(mv) {
    for allowed in [6.0, 8.0, 10.0, 12.0, 16.0, 20.0, 24.0, 30.0] {
        if (mv - allowed).abs() < 0.01 { return true; }
    }
    false
}

fn make(s) {
    n::fields(s, [
        "form", "shape", "width", "height", "thickness",
        "fastener_kind", "fastener_m", "pattern", "cols", "rows", "bolt_count", "inset",
        "counterbore", "gasket", "boss_h", "gussets",
        "clamp_mode", "shaft_section", "shaft_d_bot", "shaft_d_top", "pad_w", "pad_h",
        "shelf_d", "shelf_t", "receiver_kind", "receiver_d",
        "material_kind", "paint", "trim"
    ]);

    // ---- 1. Parse parameters & strict validation
    let form = n::opt(s, "form", "flat_plate");
    if !["flat_plate", "clamp_collar", "gusset_bracket"].contains(form) {
        throw `fastened_plate: unknown form '${form}'; expected flat_plate, clamp_collar, or gusset_bracket`;
    }

    let shape = n::opt(s, "shape", "rect_chamfered");
    if !["rect_chamfered", "rect_rounded", "octagonal", "round"].contains(shape) {
        throw `fastened_plate: unknown shape '${shape}'; expected rect_chamfered, rect_rounded, octagonal, or round`;
    }

    let width = n::opt(s, "width", 200.0);
    let def_h = if form == "clamp_collar" { 110.0 } else { 200.0 };
    let height = n::opt(s, "height", def_h);
    let thickness = n::opt(s, "thickness", 14.0);

    if form != "clamp_collar" && (width < 60.0 || width > 800.0) {
        throw `fastened_plate: width must be 60..800 mm (got ${width})`;
    }
    if form == "clamp_collar" && (height < 40.0 || height > 300.0) {
        throw `fastened_plate: clamp_collar height must be 40..300 mm (got ${height})`;
    }
    if form != "clamp_collar" && (height < 60.0 || height > 800.0) {
        throw `fastened_plate: height must be 60..800 mm (got ${height})`;
    }
    if thickness < 6.0 || thickness > 60.0 {
        throw `fastened_plate: thickness must be 6..60 mm (got ${thickness})`;
    }

    let fastener_kind = n::opt(s, "fastener_kind", "hex_bolt_washer");
    if !["hex_bolt_washer", "socket_cap", "rivet_domed", "anchor_stud"].contains(fastener_kind) {
        throw `fastened_plate: unknown fastener_kind '${fastener_kind}'; expected hex_bolt_washer, socket_cap, rivet_domed, or anchor_stud`;
    }
    let fastener_m = n::opt(s, "fastener_m", 10.0);
    if !is_valid_metric(fastener_m) {
        throw `fastened_plate: unsupported fastener_m M${fastener_m}; expected 6, 8, 10, 12, 16, 20, 24, or 30`;
    }
    let spec = iso_bolt_spec(fastener_m);

    let pattern = n::opt(s, "pattern", "corners");
    if !["corners", "perimeter", "grid", "circle"].contains(pattern) {
        throw `fastened_plate: unknown pattern '${pattern}'; expected corners, perimeter, grid, or circle`;
    }
    let cols = n::opt(s, "cols", 2.0).round();
    let rows = n::opt(s, "rows", 2.0).round();
    let bolt_count = n::opt(s, "bolt_count", 6.0).round();
    if cols < 1.0 || cols > 8.0 || rows < 1.0 || rows > 8.0 {
        throw `fastened_plate: cols (${cols}) and rows (${rows}) must be 1..8`;
    }
    if pattern == "perimeter" && (cols < 2.0 || rows < 2.0) {
        throw `fastened_plate: pattern 'perimeter' requires cols >= 2 and rows >= 2 (got ${cols}x${rows})`;
    }
    if bolt_count < 3.0 || bolt_count > 16.0 {
        throw `fastened_plate: bolt_count must be 3..16 (got ${bolt_count})`;
    }

    let def_cbore = (fastener_kind == "socket_cap") && (thickness >= spec.socket_k + 2.5);
    let counterbore = if s.contains("counterbore") && s.counterbore != () { s.counterbore } else { def_cbore };
    if counterbore && fastener_kind != "socket_cap" {
        throw `fastened_plate: counterbore=true is only supported with fastener_kind='socket_cap' (got '${fastener_kind}')`;
    }
    if counterbore && thickness < spec.socket_k + 2.5 {
        throw `fastened_plate: counterbore floor violation (M${fastener_m.round()} socket_cap): thickness ${thickness} mm < required ${spec.socket_k + 2.5} mm (socket_k ${spec.socket_k} + 2.5 mm margin)`;
    }

    let gasket = if s.contains("gasket") && s.gasket != () { s.gasket } else { false };
    let boss_h = n::opt(s, "boss_h", 0.0);
    if boss_h < 0.0 || boss_h > 80.0 {
        throw `fastened_plate: boss_h must be 0..80 mm (got ${boss_h})`;
    }

    let def_gus = if form == "gusset_bracket" { 2.0 } else { 0.0 };
    let gussets = n::opt(s, "gussets", def_gus).round();
    if gussets != 0.0 && gussets != 2.0 && gussets != 4.0 {
        throw `fastened_plate: gussets must be 0, 2, or 4 (got ${gussets})`;
    }

    let clamp_mode = n::opt(s, "clamp_mode", "split_two_bolt");
    if !["split_two_bolt", "u_bolt_saddle"].contains(clamp_mode) {
        throw `fastened_plate: unknown clamp_mode '${clamp_mode}'; expected split_two_bolt or u_bolt_saddle`;
    }
    let shaft_section = n::opt(s, "shaft_section", "round");
    if !["round", "octagonal", "hex", "square_chamfered"].contains(shaft_section) {
        throw `fastened_plate: unknown shaft_section '${shaft_section}'; expected round, octagonal, hex, or square_chamfered`;
    }
    let shaft_d_bot = n::opt(s, "shaft_d_bot", 160.0);
    if shaft_d_bot < 40.0 || shaft_d_bot > 560.0 {
        throw `fastened_plate: shaft_d_bot must be 40..560 mm (got ${shaft_d_bot})`;
    }
    let shaft_d_top = n::opt(s, "shaft_d_top", shaft_d_bot);
    if shaft_d_top < 40.0 || shaft_d_top > 560.0 {
        throw `fastened_plate: shaft_d_top must be 40..560 mm (got ${shaft_d_top})`;
    }

    let pad_w = n::opt(s, "pad_w", n::hi(150.0, shaft_d_bot * 0.95));
    let pad_h = n::opt(s, "pad_h", n::hi(180.0, height * 1.4));
    if form == "clamp_collar" {
        if pad_w < 60.0 || pad_w > 420.0 || pad_h < 60.0 || pad_h > 420.0 {
            throw `fastened_plate: clamp_collar pad_w/pad_h must be 60..420 mm (got ${pad_w}x${pad_h})`;
        }
        if shaft_d_top > shaft_d_bot + 0.01 {
            throw `fastened_plate: clamp_collar inverted taper refused: shaft_d_top (${shaft_d_top} mm) > shaft_d_bot (${shaft_d_bot} mm)`;
        }
        if clamp_mode == "u_bolt_saddle" && shaft_section == "square_chamfered" {
            throw `fastened_plate: clamp_mode 'u_bolt_saddle' cannot clamp shaft_section 'square_chamfered'; use 'split_two_bolt' for square shafts`;
        }
        if clamp_mode == "u_bolt_saddle" && pad_w < shaft_d_bot * 0.5 {
            throw `fastened_plate: clamp_mode 'u_bolt_saddle' requires pad_w (${pad_w} mm) >= 0.5 * shaft_d_bot (${shaft_d_bot * 0.5} mm)`;
        }
        if clamp_mode == "u_bolt_saddle" && gasket {
            throw `fastened_plate: clamp_mode 'u_bolt_saddle' cannot use gasket=true (non-continuous sealing ring)`;
        }
    }

    let shelf_d = n::opt(s, "shelf_d", 180.0);
    let shelf_t = n::opt(s, "shelf_t", 12.0);
    let receiver_kind = n::opt(s, "receiver_kind", "shelf");
    let receiver_d = n::opt(s, "receiver_d", 60.0);
    if !["shelf", "round_socket", "rect_socket"].contains(receiver_kind) {
        throw `fastened_plate: unknown receiver_kind '${receiver_kind}'; expected shelf, round_socket, or rect_socket`;
    }
    if form == "gusset_bracket" {
        if shelf_d < 60.0 || shelf_d > 500.0 {
            throw `fastened_plate: shelf_d must be 60..500 mm (got ${shelf_d})`;
        }
        if shelf_t < 6.0 || shelf_t > 40.0 {
            throw `fastened_plate: shelf_t must be 6..40 mm (got ${shelf_t})`;
        }
        if receiver_d < 24.0 || receiver_d > 220.0 {
            throw `fastened_plate: receiver_d must be 24..220 mm (got ${receiver_d})`;
        }
        if receiver_kind != "shelf" && shelf_d < receiver_d + 20.0 {
            throw `fastened_plate: gusset_bracket (${receiver_kind}) requires shelf_d (${shelf_d} mm) >= receiver_d + 20 (${receiver_d + 20.0} mm)`;
        }
        if gussets == 0.0 && shelf_d > 240.0 {
            throw `fastened_plate: gusset_bracket with shelf_d ${shelf_d} mm > 240 mm requires gussets >= 2`;
        }
    }

    let mat_kind = n::opt(s, "material_kind", "galv_steel");
    if !["galv_steel", "painted_steel", "cast_iron", "anodized_alu"].contains(mat_kind) {
        throw `fastened_plate: unknown material_kind '${mat_kind}'; expected galv_steel, painted_steel, cast_iron, or anodized_alu`;
    }

    // ---- 2. Lean semantic materials (<= 4 total; verified materials.yaml `of` substances, no rust on nonferrous/anodized/rubber)
    let m_primary = if s.contains("paint") && s.paint != () {
        n::paint(s.paint)
    } else if mat_kind == "galv_steel" {
        mat("M_Plate_Galv", [0.48, 0.50, 0.52], 0.90, 0.40, "galvanized")
    } else if mat_kind == "painted_steel" {
        mat("M_Plate_Painted", [0.16, 0.20, 0.24], 0.25, 0.42, "powder_coat")
    } else if mat_kind == "cast_iron" {
        mat("M_Plate_CastIron", [0.10, 0.105, 0.11], 0.72, 0.58, "cast_iron")
    } else {
        mat("M_Plate_Anodized", [0.22, 0.24, 0.27], 0.82, 0.34, "anodized_aluminum")
    };

    let m_hw = if mat_kind == "galv_steel" {
        m_primary
    } else if mat_kind == "anodized_alu" {
        mat("M_Plate_HW_Anod", [0.28, 0.30, 0.33], 0.84, 0.36, "anodized_aluminum")
    } else {
        mat("M_Plate_HW_Steel", [0.14, 0.15, 0.16], 0.88, 0.46, "steel")
    };

    let m_fast = if s.contains("trim") && s.trim != () {
        n::paint(s.trim)
    } else if mat_kind == "galv_steel" {
        mat("M_Plate_Fast_Galv", [0.70, 0.72, 0.72], 1.0, 0.26, "galvanized")
    } else {
        mat("M_Plate_Fast_Steel", [0.64, 0.66, 0.68], 1.0, 0.26, "ground_steel")
    };

    let m_gasket = mat("M_Plate_Gasket", [0.028, 0.028, 0.032], 0.0, 0.88, "rubber");

    let dl = detail_level();
    let m = model();

    // ---- 3. Build requested form
    if form == "flat_plate" || form == "gusset_bracket" {
        let min_wh = n::lo(width, height);
        let eff_w = if shape == "round" || shape == "octagonal" { min_wh } else { width };
        let eff_h = if shape == "round" || shape == "octagonal" { min_wh } else { height };
        let outline = plate_outline_2d(shape, eff_w, eff_h, dl);

        // Auto inset clears min_edge on chamfered corners while leaving generous room inside bolts
        let auto_inset = if shape == "octagonal" && pattern == "circle" {
            let apothem = min_wh * 0.5 * (PI() / 8.0).cos();
            (min_wh * 0.5 - apothem) + spec.min_edge + 6.0
        } else {
            n::hi(spec.min_edge + 6.0, 0.105 * min_wh)
        };
        let inset = if s.contains("inset") && s.inset != () {
            let iv = num(s.inset);
            if iv < 0.0 { throw `fastened_plate: inset must be >= 0 mm (got ${iv})`; }
            iv
        } else {
            auto_inset
        };

        // Compute fastener coordinates on Z = thickness facing +Z
        let bolt_pts = [];
        if pattern == "circle" {
            let bolt_r = min_wh * 0.5 - inset;
            if bolt_r <= 2.0 {
                throw `fastened_plate: bolt circle radius (${bolt_r} mm) must be > 2 mm (plate min ${min_wh}, inset ${inset})`;
            }
            let ring = pattern_circle([0.0, 0.0, thickness], [0.0, 0.0, 1.0], bolt_r, bolt_count);
            bolt_pts = ring.map(|item| item.pos);
        } else {
            bolt_pts = pattern_rect([0.0, 0.0, thickness], [0.0, 0.0, 1.0], eff_w, eff_h, cols, rows, inset, pattern);
        }

        // Strict polygon-aware edge & pitch validation (catches chamfer/octagon corner overhangs!)
        validate_fastener_pattern_poly(bolt_pts, fastener_m, outline);

        // 2D bolt_span [bx, by] for mount_back port backing checks (D-47)
        let bp_min_x = bolt_pts[0][0];
        let bp_max_x = bolt_pts[0][0];
        let bp_min_y = bolt_pts[0][1];
        let bp_max_y = bolt_pts[0][1];
        for bp in bolt_pts {
            bp_min_x = n::lo(bp_min_x, bp[0]);
            bp_max_x = n::hi(bp_max_x, bp[0]);
            bp_min_y = n::lo(bp_min_y, bp[1]);
            bp_max_y = n::hi(bp_max_y, bp[1]);
        }
        let bspan_x = bp_max_x - bp_min_x;
        let bspan_y = bp_max_y - bp_min_y;
        let back_port_sz = n::lo(eff_w, eff_h);
        let back_port_meta = if bspan_x > 1.0 && bspan_y > 1.0 {
            #{ kind: "flange", size: back_port_sz, gender: "male", radius: back_port_sz * 0.5, footprint: [eff_w, eff_h], bolt_span: [bspan_x, bspan_y] }
        } else {
            #{ kind: "flange", size: back_port_sz, gender: "male", radius: back_port_sz * 0.5, footprint: [eff_w, eff_h] }
        };

        // Optional perimeter rubber gasket on mating face Z = 0
        let plate_z0 = 0.0;
        if gasket {
            m.add(build_gasket(m_gasket, outline, eff_w, eff_h, thickness));
            plate_z0 = 0.5;
        }

        // Plate body
        let plate_h = n::hi(2.0, thickness - plate_z0);
        let bev = if dl >= 1 { n::lo(2.6, plate_h * 0.14) } else { 0.0 };
        let plate_body = if bev > 0.3 {
            extrude_beveled("plate", m_primary, outline, plate_h, bev).moved([0.0, 0.0, plate_z0])
        } else {
            extrude("plate", m_primary, outline, plate_h).moved([0.0, 0.0, plate_z0])
        };

        let env_r = fastener_env_r(spec, fastener_kind);
        let obstacles = [];
        let clear_w = n::hi(24.0, eff_w - 2.0 * inset - 2.0 * (env_r + 2.0));
        let clear_h = n::hi(24.0, eff_h - 2.0 * inset - 2.0 * (env_r + 2.0));

        if form == "flat_plate" {
            // Optional raised central standoff boss + supporting gusset ribs
            let eff_boss_w = n::hi(30.0, n::lo(clear_w, eff_w * 0.72));
            let eff_boss_h = n::hi(30.0, n::lo(clear_h, eff_h * 0.78));
            if boss_h > 0.5 {
                let bhx = eff_boss_w * 0.5;
                let bhy = eff_boss_h * 0.5;
                let boss_out = if shape == "round" || shape == "octagonal" {
                    plate_outline_2d(shape, eff_boss_w, eff_boss_w, dl)
                } else {
                    chamfer_rect_2d(bhx, bhy, n::lo(eff_boss_w, eff_boss_h) * 0.06)
                };
                let boss = if dl >= 1 {
                    extrude_beveled("boss", m_hw, boss_out, boss_h + 1.0, n::lo(1.8, boss_h * 0.16)).moved([0.0, 0.0, thickness - 1.0])
                } else {
                    extrude("boss", m_hw, boss_out, boss_h + 1.0).moved([0.0, 0.0, thickness - 1.0])
                };
                m.add(boss);
                obstacles.push([[-bhx, -bhy, thickness], [bhx, bhy, thickness + boss_h]]);
            }

            if gussets > 0.0 {
                let g_t = n::hi(7.0, n::lo(12.0, eff_w * 0.045));
                let g_h = if boss_h > 0.5 { boss_h } else { n::hi(14.0, n::lo(38.0, eff_w * 0.15)) };
                let inner_x = if boss_h > 0.5 { eff_boss_w * 0.5 - 2.0 } else { n::hi(14.0, eff_w * 0.16) };
                let outer_x = n::hi(inner_x + 12.0, eff_w * 0.5 - 5.0);
                let g_prof = if boss_h > 0.5 {
                    [[inner_x, 0.0], [outer_x, 0.0], [outer_x, n::lo(4.0, g_h * 0.3)], [inner_x + (outer_x - inner_x) * 0.25, g_h], [inner_x, g_h]]
                } else {
                    [[inner_x, 0.0], [outer_x, 0.0], [outer_x, 5.0], [inner_x + 6.0, g_h], [inner_x, g_h]]
                };
                let g_raw = if dl >= 1 {
                    extrude_beveled("plate_gusset", m_hw, g_prof, g_t, n::lo(1.2, g_t * 0.15))
                } else {
                    extrude("plate_gusset", m_hw, g_prof, g_t)
                };
                let g_x = g_raw.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, g_t * 0.5, thickness - 1.0]);
                obstacles.push([[inner_x, -g_t * 0.5, thickness], [outer_x, g_t * 0.5, thickness + g_h]]);
                obstacles.push([[-outer_x, -g_t * 0.5, thickness], [-inner_x, g_t * 0.5, thickness + g_h]]);
                m.add(mirror_pair(g_x, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

                if gussets == 4.0 {
                    let inner_y = if boss_h > 0.5 { eff_boss_h * 0.5 - 2.0 } else { n::hi(14.0, eff_h * 0.16) };
                    let outer_y = n::hi(inner_y + 12.0, eff_h * 0.5 - 5.0);
                    let gy_prof = if boss_h > 0.5 {
                        [[inner_y, 0.0], [outer_y, 0.0], [outer_y, n::lo(4.0, g_h * 0.3)], [inner_y + (outer_y - inner_y) * 0.25, g_h], [inner_y, g_h]]
                    } else {
                        [[inner_y, 0.0], [outer_y, 0.0], [outer_y, 5.0], [inner_y + 6.0, g_h], [inner_y, g_h]]
                    };
                    let gy_raw = if dl >= 1 {
                        extrude_beveled("plate_gusset_y", m_hw, gy_prof, g_t, n::lo(1.2, g_t * 0.15))
                    } else {
                        extrude("plate_gusset_y", m_hw, gy_prof, g_t)
                    };
                    let g_y = gy_raw
                        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                        .turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0)
                        .moved([-g_t * 0.5, 0.0, thickness - 1.0]);
                    obstacles.push([[-g_t * 0.5, inner_y, thickness], [g_t * 0.5, outer_y, thickness + g_h]]);
                    obstacles.push([[-g_t * 0.5, -outer_y, thickness], [g_t * 0.5, -inner_y, thickness + g_h]]);
                    m.add(mirror_pair(g_y, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
                }
            }

            // Enforce counterbore floor thickness & fastener-vs-obstacle clearances
            validate_fastener_clearance(bolt_pts, [0.0, 0.0, 1.0], fastener_m, fastener_kind, thickness, counterbore, obstacles);

            let site_w = if boss_h > 0.5 { eff_boss_w } else { clear_w };
            let site_h = if boss_h > 0.5 { eff_boss_h } else { clear_h };
            let port_d = n::lo(site_w, site_h);

            m.site("mount_back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [eff_w, eff_h]);
            m.port("mount_back", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], back_port_meta);
            m.site("mount_front", [0.0, 0.0, 1.0], [0.0, 0.0, thickness + boss_h], [site_w, site_h]);
            m.port("bracket_out", [0.0, 0.0, thickness + boss_h], [0.0, 0.0, 1.0], #{ kind: "bracket_mount", size: port_d, gender: "female", radius: port_d * 0.5, footprint: [site_w, site_h] });
        } else {
            // gusset_bracket: perpendicular shelf OR hollow round_socket / rect_socket
            let g_t = n::hi(8.0, n::lo(14.0, eff_w * 0.045));
            let s_sides = if dl >= 2 { 32 } else if dl == 1 { 20 } else { 12 };

            if receiver_kind == "shelf" {
                let shelf_w = n::hi(44.0, n::lo(eff_w - 2.0 * inset - 2.0 * (env_r + 4.0), eff_w * 0.72));
                let sh_hx = shelf_w * 0.5;
                let shelf_y_top = 0.0;
                let shelf_y_bot = -shelf_t;
                let shelf_part = extrude_beveled("shelf", m_primary, chamfer_rect_2d(sh_hx, shelf_d * 0.5, 8.0), shelf_t, n::lo(1.8, shelf_t * 0.16))
                    .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
                    .moved([0.0, shelf_y_top, thickness + shelf_d * 0.5 - 2.0]);
                // Keep bottom/back overlapping cleanly into backplate
                m.add(block("shelf_root", m_hw, [-sh_hx, shelf_y_bot, thickness - 3.0], [sh_hx, shelf_y_top, thickness + 10.0]));
                m.add(shelf_part);
                obstacles.push([[-sh_hx, shelf_y_bot, thickness], [sh_hx, shelf_y_top, thickness + shelf_d]]);

                if gussets > 0.0 {
                    let g_drop = n::hi(28.0, n::lo(eff_h * 0.34, shelf_d * 0.75));
                    let g_len = n::hi(32.0, shelf_d * 0.78);
                    let g_flat = n::hi(8.0, n::lo(g_drop, g_len) * 0.18);
                    let g_prof = [[0.0, 0.0], [g_len, 0.0], [g_len, -g_flat], [g_flat, -g_drop], [0.0, -g_drop]];
                    let g_x_off = n::hi(g_t * 0.8, sh_hx - g_t * 0.7);
                    let gp = extrude_beveled("shelf_gusset", m_hw, g_prof, g_t, n::lo(1.2, g_t * 0.15))
                        .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], -90.0)
                        .moved([g_x_off + g_t * 0.5, shelf_y_bot + 1.0, thickness - 1.0]);
                    obstacles.push([[g_x_off - g_t * 0.5, shelf_y_bot - g_drop, thickness], [g_x_off + g_t * 0.5, shelf_y_bot + 1.0, thickness + g_len]]);
                    obstacles.push([[-(g_x_off + g_t * 0.5), shelf_y_bot - g_drop, thickness], [-(g_x_off - g_t * 0.5), shelf_y_bot + 1.0, thickness + g_len]]);
                    m.add(mirror_pair(gp, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

                    if gussets == 4.0 && sh_hx > g_t * 3.0 {
                        let gx2 = g_x_off * 0.34;
                        let gp2 = extrude_beveled("shelf_gusset_in", m_hw, g_prof, g_t, n::lo(1.2, g_t * 0.15))
                            .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], -90.0)
                            .moved([gx2 + g_t * 0.5, shelf_y_bot + 1.0, thickness - 1.0]);
                        obstacles.push([[gx2 - g_t * 0.5, shelf_y_bot - g_drop, thickness], [gx2 + g_t * 0.5, shelf_y_bot + 1.0, thickness + g_len]]);
                        obstacles.push([[-(gx2 + g_t * 0.5), shelf_y_bot - g_drop, thickness], [-(gx2 - g_t * 0.5), shelf_y_bot + 1.0, thickness + g_len]]);
                        m.add(mirror_pair(gp2, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                    }
                }

                validate_fastener_clearance(bolt_pts, [0.0, 0.0, 1.0], fastener_m, fastener_kind, thickness, counterbore, obstacles);

                m.site("mount_back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [eff_w, eff_h]);
                m.port("mount_back", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], back_port_meta);
                m.site("shelf_top", [0.0, 1.0, 0.0], [0.0, shelf_y_top, thickness + shelf_d * 0.5], [shelf_w, shelf_d]);
                m.port("receiver_out", [0.0, shelf_y_top, thickness + shelf_d * 0.5], [0.0, 1.0, 0.0], #{ kind: "flange", size: n::lo(shelf_w, shelf_d), gender: "female", radius: n::lo(shelf_w, shelf_d) * 0.5, footprint: [shelf_w, shelf_d] });
            } else {
                // round_socket or rect_socket: flared collar root + hollow open receiver bore + set-screw boss
                let bore_r = receiver_d * 0.5;
                let outer_r = bore_r + shelf_t;
                let root_r = n::lo(outer_r + 10.0, n::lo(eff_w, eff_h) * 0.34);
                let z_mouth = thickness + shelf_d;

                if receiver_kind == "round_socket" {
                    // Flared root disc closing back of bore solidly onto backplate
                    m.add(lathe("socket_root", m_primary, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [
                        [0.0, thickness - 3.0],
                        [root_r, thickness - 3.0],
                        [root_r, thickness + 12.0],
                        [outer_r, thickness + 20.0],
                        [0.0, thickness + 20.0]
                    ], s_sides));
                    // Hollow open receiver sleeve
                    let sleeve = extrude("socket_sleeve", m_primary, circle_2d(outer_r, s_sides), [circle_2d(bore_r, s_sides)], shelf_d - 12.0)
                        .moved([0.0, 0.0, thickness + 12.0]);
                    m.add(sleeve);
                    // Outer reinforcement muzzle collar (sleeves over outer_r, clear of inner bore wall)
                    let lip_h = n::lo(16.0, shelf_d * 0.14);
                    let lip_in_r = n::hi(bore_r + 1.0, outer_r - 2.0);
                    let lip = extrude("socket_lip", m_hw, circle_2d(outer_r + 3.5, s_sides), [circle_2d(lip_in_r, s_sides)], lip_h)
                        .moved([0.0, 0.0, z_mouth - lip_h + 0.6]);
                    m.add(lip);
                } else {
                    let oh = outer_r;
                    let ih = bore_r;
                    let r_out = chamfer_rect_2d(root_r, root_r, root_r * 0.16);
                    m.add(extrude_beveled("socket_root", m_primary, r_out, 16.0, 2.0).moved([0.0, 0.0, thickness - 3.0]));
                    let s_out = chamfer_rect_2d(oh, oh, oh * 0.14);
                    let s_in = rect_2d(ih, ih);
                    m.add(extrude("socket_sleeve", m_primary, s_out, [s_in], shelf_d - 10.0).moved([0.0, 0.0, thickness + 10.0]));
                    let lip_h = n::lo(16.0, shelf_d * 0.14);
                    let lip_in_h = n::hi(ih + 1.0, oh - 2.0);
                    m.add(extrude("socket_lip", m_hw, chamfer_rect_2d(oh + 3.0, oh + 3.0, oh * 0.14), [rect_2d(lip_in_h, lip_in_h)], lip_h).moved([0.0, 0.0, z_mouth - lip_h + 0.6]));
                }

                // Set-screw boss + hex clamping bolt on +Y top of receiver muzzle
                let set_z = z_mouth - n::lo(28.0, shelf_d * 0.24);
                m.add(rod("set_boss", m_hw, [0.0, outer_r - 3.0, set_z], [0.0, outer_r + 14.0, set_z], 11.0, 12));
                m.add(hex_bolt_washer("set_bolt", m_fast, [0.0, outer_r + 14.0, set_z], [0.0, 1.0, 0.0], 8.0, dl));

                obstacles.push([[-root_r, -root_r, thickness], [root_r, root_r, thickness + 20.0]]);

                if gussets > 0.0 {
                    // Reach stops strictly clear of perimeter fasteners
                    let max_rx = eff_w * 0.5 - inset - env_r - 6.0;
                    let g_reach = n::hi(18.0, n::lo(max_rx - outer_r, outer_r * 1.35));
                    let g_len = n::hi(32.0, shelf_d * 0.62);
                    let g_flat = n::hi(7.0, n::lo(g_reach, g_len) * 0.18);
                    let g_prof = [[outer_r - 3.0, 0.0], [outer_r + g_reach, 0.0], [outer_r + g_reach, g_flat], [outer_r + g_flat, g_len], [outer_r - 3.0, g_len]];
                    let gus = if dl >= 1 {
                        extrude_beveled("sock_gusset", m_hw, g_prof, g_t, n::lo(1.5, g_t * 0.16))
                    } else {
                        extrude("sock_gusset", m_hw, g_prof, g_t)
                    };
                    let g_base = gus.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, g_t * 0.5, thickness - 2.0]);

                    if gussets == 2.0 {
                        m.add(mirror_pair(g_base, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                        obstacles.push([[outer_r - 3.0, -g_t * 0.5, thickness], [outer_r + g_reach, g_t * 0.5, thickness + g_len]]);
                        obstacles.push([[-(outer_r + g_reach), -g_t * 0.5, thickness], [-(outer_r - 3.0), g_t * 0.5, thickness + g_len]]);
                    } else {
                        m.add(array_radial(g_base, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 4, 0.0));
                        obstacles.push([[outer_r - 3.0, -g_t * 0.5, thickness], [outer_r + g_reach, g_t * 0.5, thickness + g_len]]);
                        obstacles.push([[-(outer_r + g_reach), -g_t * 0.5, thickness], [-(outer_r - 3.0), g_t * 0.5, thickness + g_len]]);
                        obstacles.push([[-g_t * 0.5, outer_r - 3.0, thickness], [g_t * 0.5, outer_r + g_reach, thickness + g_len]]);
                        obstacles.push([[-g_t * 0.5, -(outer_r + g_reach), thickness], [g_t * 0.5, -(outer_r - 3.0), thickness + g_len]]);
                    }
                }

                validate_fastener_clearance(bolt_pts, [0.0, 0.0, 1.0], fastener_m, fastener_kind, thickness, counterbore, obstacles);

                let p_kind = if receiver_kind == "round_socket" { "pole_socket" } else { "bracket_mount" };
                m.site("mount_back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [eff_w, eff_h]);
                m.port("mount_back", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], back_port_meta);
                m.port("receiver_out", [0.0, 0.0, z_mouth], [0.0, 0.0, 1.0], #{ kind: p_kind, size: receiver_d, gender: "female", radius: bore_r });
            }
        }

        // Build fasteners & apply counterbore cuts to plate body
        let cutters = [];
        for i in 0..bolt_pts.len() {
            let f_res = build_fastener(`fast_${i}`, m_fast, bolt_pts[i], [0.0, 0.0, 1.0], fastener_m, fastener_kind, counterbore, dl);
            if f_res.cutter != () { cutters.push(f_res.cutter); }
            m.add(f_res.parts);
        }
        if cutters.len() > 0 {
            plate_body = cut(plate_body, cutters);
        }
        m.add(plate_body);
    } else {
        // ---- 4. clamp_collar: split_two_bolt or u_bolt_saddle wrapping round/poly/tapered shaft + dead-flush flat pad facing -Y
        let r_bot = shaft_d_bot * 0.5;
        let r_top = shaft_d_top * 0.5;
        let r_mid = 0.5 * (r_bot + r_top);
        let shaft_d_mid = r_mid * 2.0;
        let hz = height * 0.5;
        let arc_steps = if dl >= 2 { 28 } else if dl == 1 { 18 } else { 10 };
        let band_t = n::lo(thickness, 22.0);
        let pad_t = n::hi(10.0, n::lo(18.0, band_t * 0.95));
        let pad_proj = n::hi(22.0, n::lo(38.0, band_t * 1.9));
        let pad_y = r_bot + band_t + pad_proj; // flat front face sits at y = -pad_y

        // Optional inner elastomer liner ring for split_two_bolt when gasket=true
        let liner_t = if gasket && clamp_mode == "split_two_bolt" { 3.5 } else { 0.0 };
        let band_r_bot = r_bot + liner_t;
        let band_r_top = r_top + liner_t;

        if clamp_mode == "split_two_bolt" {
            let split_gap = n::hi(3.5, n::lo(7.0, r_mid * 0.06));
            let gap_deg = (split_gap / r_mid) * 180.0 / PI();

            if gasket {
                let l_span = 180.0 - 2.0 * gap_deg;
                if shaft_section == "round" {
                    m.add(tapered_arc_band("liner_back", m_gasket, r_bot, r_top, height * 0.94, liner_t, gap_deg, l_span, arc_steps));
                    m.add(tapered_arc_band("liner_front", m_gasket, r_bot, r_top, height * 0.94, liner_t, 180.0 + gap_deg, l_span, arc_steps));
                } else {
                    let lr_b = half_poly_section(shaft_section, r_bot, liner_t, 1.0, split_gap);
                    let lr_t = half_poly_section(shaft_section, r_top, liner_t, 1.0, split_gap);
                    m.add(loft_frames("liner_back", m_gasket, [[[0.0, 0.0, -hz * 0.94], [0.0, 0.0, 1.0], lr_b], [[0.0, 0.0, hz * 0.94], [0.0, 0.0, 1.0], lr_t]], true));
                    let lf_b = half_poly_section(shaft_section, r_bot, liner_t, -1.0, split_gap);
                    let lf_t = half_poly_section(shaft_section, r_top, liner_t, -1.0, split_gap);
                    m.add(loft_frames("liner_front", m_gasket, [[[0.0, 0.0, -hz * 0.94], [0.0, 0.0, 1.0], lf_b], [[0.0, 0.0, hz * 0.94], [0.0, 0.0, 1.0], lf_t]], true));
                }
            }

            if shaft_section == "round" {
                let h_span = 180.0 - 2.0 * gap_deg;
                m.add(tapered_arc_band("collar_back", m_primary, band_r_bot, band_r_top, height, band_t, gap_deg, h_span, arc_steps));
                m.add(tapered_arc_band("collar_front", m_primary, band_r_bot, band_r_top, height, band_t, 180.0 + gap_deg, h_span, arc_steps));
            } else {
                let rb = half_poly_section(shaft_section, band_r_bot, band_t, 1.0, split_gap);
                let rt = half_poly_section(shaft_section, band_r_top, band_t, 1.0, split_gap);
                m.add(loft_frames("collar_back", m_primary, [[[0.0, 0.0, -hz], [0.0, 0.0, 1.0], rb], [[0.0, 0.0, hz], [0.0, 0.0, 1.0], rt]], true));
                let fb = half_poly_section(shaft_section, band_r_bot, band_t, -1.0, split_gap);
                let ft = half_poly_section(shaft_section, band_r_top, band_t, -1.0, split_gap);
                m.add(loft_frames("collar_front", m_primary, [[[0.0, 0.0, -hz], [0.0, 0.0, 1.0], fb], [[0.0, 0.0, hz], [0.0, 0.0, 1.0], ft]], true));
            }

            // Twin clamping ears at ±X (rear +Y tab & front -Y tab across split gap) with opposing bolts
            let ear_x_in = shaft_flat_dist(band_r_top, shaft_section) - 2.0;
            let ear_reach = n::hi(28.0, spec.washer_od + 14.0);
            let ear_x_out = band_r_bot + band_t + ear_reach;
            let ear_h = height * 0.88;
            let ear_y_thick = n::hi(12.0, n::lo(20.0, band_t * 1.1));
            let ear_back = extrude_beveled(
                "ear_back",
                m_hw,
                chamfer_rect_2d((ear_x_out - ear_x_in) * 0.5, ear_h * 0.5, 5.0),
                ear_y_thick,
                n::lo(1.8, ear_y_thick * 0.16),
            ).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], -90.0)
             .moved([(ear_x_in + ear_x_out) * 0.5, split_gap, 0.0]);
            let ear_front = extrude_beveled(
                "ear_front",
                m_hw,
                chamfer_rect_2d((ear_x_out - ear_x_in) * 0.5, ear_h * 0.5, 5.0),
                ear_y_thick,
                n::lo(1.8, ear_y_thick * 0.16),
            ).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
             .moved([(ear_x_in + ear_x_out) * 0.5, -split_gap, 0.0]);
            m.add(mirror_pair(ear_back, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            m.add(mirror_pair(ear_front, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

            // Opposing clamping bolts spanning across both ears via mirror_pair
            let bolt_x = band_r_bot + band_t + ear_reach * 0.52;
            let bolt_zs = if height >= 95.0 { [-ear_h * 0.28, ear_h * 0.28] } else { [0.0] };
            for bi in 0..bolt_zs.len() {
                let bz = bolt_zs[bi];
                let shank = rod(`clamp_shank_${bi}`, m_fast, [bolt_x, -(split_gap + ear_y_thick), bz], [bolt_x, split_gap + ear_y_thick, bz], fastener_m * 0.46, 10);
                m.add(mirror_pair(shank, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                let nut_pos = hex_bolt_washer(`clamp_nut_${bi}`, m_fast, [bolt_x, split_gap + ear_y_thick, bz], [0.0, 1.0, 0.0], fastener_m, dl);
                m.add(mirror_pair(nut_pos, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
                let hd_pos = hex_bolt_washer(`clamp_hd_${bi}`, m_fast, [bolt_x, -(split_gap + ear_y_thick), bz], [0.0, -1.0, 0.0], fastener_m, dl);
                m.add(mirror_pair(hd_pos, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }
        } else {
            // u_bolt_saddle: contoured front saddle bridge + twin rear threaded U-bolts hugging tapered shaft
            let sad_gap = 6.0;
            let sad_gap_deg = (sad_gap / r_mid) * 180.0 / PI();
            if shaft_section == "round" {
                m.add(tapered_arc_band("saddle_shell", m_primary, r_bot, r_top, height, band_t, 180.0 + sad_gap_deg, 180.0 - 2.0 * sad_gap_deg, arc_steps));
            } else {
                let fb = half_poly_section(shaft_section, r_bot, band_t, -1.0, sad_gap);
                let ft = half_poly_section(shaft_section, r_top, band_t, -1.0, sad_gap);
                m.add(loft_frames("saddle_shell", m_primary, [[[0.0, 0.0, -hz], [0.0, 0.0, 1.0], fb], [[0.0, 0.0, hz], [0.0, 0.0, 1.0], ft]], true));
            }

            // Twin saddle ear flanges catching the U-bolt straight legs along ±X
            let u_r = n::hi(4.5, fastener_m * 0.48);
            let ear_x_in = shaft_flat_dist(r_top, shaft_section) - 2.0;
            let ear_x_out = r_bot + band_t + u_r * 2.0 + 18.0;
            let ear_y_front = -(sad_gap + band_t + 10.0);
            let ear_y_back = -(sad_gap - 4.0);
            let ear_t = ear_y_back - ear_y_front;
            let ear_h = height * 0.90;
            let sad_ear = extrude_beveled(
                "saddle_ear",
                m_hw,
                chamfer_rect_2d((ear_x_out - ear_x_in) * 0.5, ear_h * 0.5, 5.0),
                ear_t,
                n::lo(1.8, ear_t * 0.14),
            ).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
             .moved([(ear_x_in + ear_x_out) * 0.5, ear_y_back, 0.0]);
            m.add(mirror_pair(sad_ear, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));

            // Twin rear U-bolts conforming strictly to taper radius at each bolt height
            let u_zs = if height >= 85.0 { [-height * 0.28, height * 0.28] } else { [0.0] };
            let u_sides = if dl >= 2 { 16 } else if dl == 1 { 12 } else { 8 };
            let u_arc_n = if dl >= 2 { 20 } else if dl == 1 { 14 } else { 8 };
            for ui in 0..u_zs.len() {
                let uz = u_zs[ui];
                let tz = (uz + hz) / height;
                let r_z = r_bot + (r_top - r_bot) * tz;
                let u_center_r = r_z + u_r + 1.0;
                // Rear semicircle wrapping +Y half of shaft + straight legs through saddle ears
                let leg_end_y = ear_y_front - spec.washer_t - spec.nut_h - 2.0;
                let pts = [];
                pts.push([-u_center_r, leg_end_y, uz]);
                for k in 0..=u_arc_n {
                    let a = PI() - PI() * k.to_float() / u_arc_n.to_float();
                    pts.push([u_center_r * a.cos(), u_center_r * a.sin(), uz]);
                }
                pts.push([u_center_r, leg_end_y, uz]);
                m.add(tube(`ubolt_${ui}`, m_hw, pts, u_r, u_sides));

                // Side anchor nuts + washers seating on front face of saddle ears
                let n_pos = [u_center_r, ear_y_front, uz];
                let nut_res = anchor_stud(`ubolt_nut_${ui}`, m_fast, n_pos, [0.0, -1.0, 0.0], fastener_m, 4.0, false, dl);
                m.add(mirror_pair(nut_res, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }
        }

        // Solid contoured bridge neck joining collar front wall cleanly into dead-flush flat front mounting pad
        // Curved back hugs the collar wall across the full neck width (zero daylight gap & zero bore intrusion)
        let neck_w = n::lo(pad_w * 0.72, band_r_top * 1.48);
        let neck_h = n::lo(height * 0.90, pad_h * 0.88);
        let neck_r_embed = band_r_top + band_t * 0.35;
        let neck_y_front = -(pad_y - pad_t + 2.0);
        let bridge_pts = [];
        let br_hx = neck_w * 0.5;
        bridge_pts.push([-br_hx, neck_y_front]);
        bridge_pts.push([br_hx, neck_y_front]);
        let br_n = if dl >= 1 { 12 } else { 6 };
        let br_ang_sin = n::lo(0.92, br_hx / neck_r_embed);
        let br_a_max = br_ang_sin.asin();
        for k in 0..=br_n {
            let a = -PI() * 0.5 + br_a_max - 2.0 * br_a_max * (k.to_float() / br_n.to_float());
            let px = neck_r_embed * a.cos();
            let py = neck_r_embed * a.sin();
            bridge_pts.push([px, py]);
        }
        m.add(extrude("pad_bridge", m_hw, bridge_pts, neck_h).moved([0.0, 0.0, -neck_h * 0.5]));

        // Twin angled tapered side cheek gussets bracing wide mounting pad back to collar shell
        let pad_back_face_y = -(pad_y - pad_t);
        if pad_w > neck_w + 18.0 {
            let wing_t = n::hi(8.0, band_t * 0.8);
            let neck_y_edge = -((neck_r_embed * neck_r_embed - br_hx * br_hx).max(0.0).sqrt());
            let cheek_y_span = n::hi(14.0, neck_y_edge - pad_back_face_y + 3.0);
            let ch_prof = [[neck_w * 0.35, 0.0], [pad_w * 0.48, 0.0], [pad_w * 0.48, 4.0], [neck_w * 0.35 + 14.0, cheek_y_span], [neck_w * 0.35, cheek_y_span]];
            let cheek_z_list = if pad_h >= 120.0 { [-neck_h * 0.34, neck_h * 0.34] } else { [0.0] };
            for ci in 0..cheek_z_list.len() {
                let cz = cheek_z_list[ci];
                let ch = extrude_beveled(`pad_cheek_${ci}`, m_hw, ch_prof, wing_t, n::lo(1.2, wing_t * 0.14))
                    .moved([0.0, pad_back_face_y - 2.0, cz - wing_t * 0.5]);
                m.add(mirror_pair(ch, [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
            }
        }

        // Dead-flush flat front mounting pad (pad_w x pad_h) facing -Y
        let pad_out = chamfer_rect_2d(pad_w * 0.5, pad_h * 0.5, n::lo(pad_w, pad_h) * 0.08);
        let pad_part = if dl >= 1 {
            extrude_beveled("front_pad", m_primary, pad_out, pad_t, n::lo(2.0, pad_t * 0.14))
        } else {
            extrude("front_pad", m_primary, pad_out, pad_t)
        };
        pad_part = pad_part.turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, pad_back_face_y, 0.0]);
        m.add(pad_part);

        let port_sz = n::lo(pad_w, pad_h);
        m.port("collar_bore", [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], #{ kind: "mount_ring", size: shaft_d_mid, gender: "female", radius: r_mid });
        m.site("pad_front", [0.0, -1.0, 0.0], [0.0, -pad_y, 0.0], [pad_w, pad_h]);
        m.port("bracket_out", [0.0, -pad_y, 0.0], [0.0, -1.0, 0.0], #{ kind: "bracket_mount", size: port_sz, gender: "female", radius: port_sz * 0.5, footprint: [pad_w, pad_h] });
    }

    m.report("fastened_plate", #{
        form: form,
        shape: shape,
        width: width,
        height: height,
        thickness: thickness,
        fastener_kind: fastener_kind,
        fastener_m: fastener_m,
        pattern: pattern,
        counterbore: counterbore,
        gasket: gasket,
        boss_h: boss_h,
        gussets: gussets,
        clamp_mode: clamp_mode,
        shaft_section: shaft_section,
        shaft_d_bot: shaft_d_bot,
        shaft_d_top: shaft_d_top,
        pad_w: pad_w,
        pad_h: pad_h,
        receiver_kind: receiver_kind,
        receiver_d: receiver_d,
        material_kind: mat_kind,
        detail: dl
    });
    m
}
