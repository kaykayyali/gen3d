// Shared modular architectural construction kit (underscore-prefixed helper library, not a public generator).
// Uses K1 (`extrude` with holes), K2 (`profile_sweep`), K3 (`loft_frames`), and K4 (`mirrored`) on the 4000 x 3600 x 250 mm bay grid.
// Conventions: bay spans X in [-w/2..+w/2], stands on Z = 0..h, exterior / street face is at -Y (y = -t/2), interior at +Y (y = +t/2).

// Style-aware architectural rib pitch and depth so realistic/styled/cartoony each read at their intended silhouette scale.
fn rib_pitch() {
    switch art_style() {
        "styled" => 205.0,
        "cartoony" => 250.0,
        _ => 165.0
    }
}
fn rib_depth() {
    switch art_style() {
        "styled" => 28.0,
        "cartoony" => 34.0,
        _ => 24.0
    }
}

// Standard 2D rectangle outline centred at (cx, cz) with size (rw, rh), CCW.
fn rect2(cx, cz, rw, rh) {
    let hw = rw / 2.0; let hh = rh / 2.0;
    [[cx - hw, cz - hh], [cx + hw, cz - hh], [cx + hw, cz + hh], [cx - hw, cz + hh]]
}

// Arched opening outline (flat bottom at z0, straight jambs to z_spring, semicircular arch to z0 + rh), CCW.
fn arch2(cx, z0, rw, rh, steps) {
    let hw = rw / 2.0;
    let r = hw;
    let zs = if rh > r + 40.0 { z0 + rh - r } else { z0 + 40.0 };
    let pts = [[cx - hw, z0], [cx + hw, z0]];
    let n = if steps < 4 { 4 } else { steps };
    for i in 0..=n {
        let a = PI() * i.to_float() / n.to_float();
        pts.push([cx + r * a.cos(), zs + r * a.sin()]);
    }
    pts
}

// Build an upright wall panel along X (width w, height h, thickness t) with arbitrary 2D hole cutouts in (x, z).
// Lies centred on X = 0, Y in [-t/2..+t/2], Z in [0..h].
fn wall_with_holes(nm, m, w, h, t, holes) {
    let outer = [[-w / 2.0, 0.0], [w / 2.0, 0.0], [w / 2.0, h], [-w / 2.0, h]];
    wall_poly_with_holes(nm, m, outer, holes, t)
}

// Build an upright wall panel from an arbitrary (concave OK) 2D outer polygon in (x, z) plus inner holes.
// Extrudes thickness t centred on Y = 0 (exterior at -t/2, interior at +t/2).
fn wall_poly_with_holes(nm, m, outer, holes, t) {
    // Extrude in XY (where local Y -> +Z and local Z -> -Y after +90 deg X rotation), then shift +t/2 in Y.
    extrude(nm, m, outer, holes, t)
        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
        .moved([0.0, t / 2.0, 0.0])
}

// Swept architectural cornice / coping / plinth moulding along X from x0 to x1 at (y, z).
// profile2d uses intuitive [proj_out_toward_minus_y, height_up_toward_plus_z].
// Because shape::frames along +X has local x = -Y and local y = -Z, we flip the 2nd coordinate internally.
fn trim_run_x(nm, m, profile2d, x0, x1, y, z) {
    let sec = [];
    for pt in profile2d { sec.push([pt[0], -pt[1]]); }
    profile_sweep(nm, m, sec, [[x0, y, z], [x1, y, z]], false)
}

// Closed rectangular window/door surround frame in the XZ plane at depth y, centred at (cx, cz).
// section2d uses [offset_toward_minus_y, offset_outward_from_opening_center].
fn surround_xz(nm, m, section2d, cx, y, cz, rw, rh) {
    let hw = rw / 2.0; let hh = rh / 2.0;
    let path = [
        [cx - hw, y, cz - hh],
        [cx + hw, y, cz - hh],
        [cx + hw, y, cz + hh],
        [cx - hw, y, cz + hh]
    ];
    profile_sweep(nm, m, section2d, path, true)
}

// Standard steel I-beam cross-section (width w, depth d, flange thickness tf, web thickness tw).
// When swept along +Z, local x = +Y (depth) and local y = -X (flange width).
fn ibeam_section(depth_y, width_x, tf, tw) {
    let hd = depth_y / 2.0; let hw = width_x / 2.0; let htw = tw / 2.0;
    [
        [-hd, -hw], [hd, -hw], [hd, -hw + tf], [htw, -hw + tf],
        [htw, hw - tf], [hd, hw - tf], [hd, hw], [-hd, hw],
        [-hd, hw - tf], [-htw, hw - tf], [-htw, -hw + tf], [-hd, -hw + tf]
    ]
}

// Rolled steel H/I-beam oriented with flanges parallel to the wall (flange width along X, web along Y) when swept along +Z.
fn column_ibeam_section(width_x, depth_y, tf, tw) {
    // Along +Z: local x = +Y (depth_y), local y = -X (width_x). Flanges sit at x = +-depth_y/2 spanning y = [-width_x/2..+width_x/2].
    let hd = depth_y / 2.0; let hw = width_x / 2.0; let htw = tw / 2.0;
    [
        [-hd, -hw], [-hd + tf, -hw], [-hd + tf, -htw], [hd - tf, -htw],
        [hd - tf, -hw], [hd, -hw], [hd, hw], [hd - tf, hw],
        [hd - tf, htw], [-hd + tf, htw], [-hd + tf, hw], [-hd, hw]
    ]
}

// Stepped masonry/steel coping or cornice profile in [proj_out, height_up].
fn cornice_section(proj, height) {
    [
        [0.0, 0.0], [0.35 * proj, 0.0], [0.35 * proj, 0.32 * height],
        [0.70 * proj, 0.32 * height], [0.70 * proj, 0.65 * height],
        [proj, 0.65 * height], [proj, height], [0.0, height]
    ]
}

// Flat-backed vertical trapezoidal box-rib corrugated wall cladding spanning X in [x0..x1], Z in [z0..z1].
// Back face sits at y_back; troughs at y_back - base_t, crests project outward to y_back - base_t - depth.
fn corrugated_wall_band(nm, m, x0, x1, y_back, z0, z1, pitch, depth, base_t) {
    let span = x1 - x0;
    let h = z1 - z0;
    if span <= 4.0 || h <= 4.0 { throw `corrugated_wall_band ${nm}: zero span`; }
    let n = (span / pitch).round().to_int();
    if n < 1 { n = 1; }
    let p = span / n.to_float();
    let yt = y_back - base_t;
    let yc = yt - depth;
    // Build monotone non-self-intersecting 2D polygon in XY (extruded along +Z by h, then moved to z0)
    let pts = [[x0, yt]];
    for i in 0..n {
        let xa = x0 + i.to_float() * p;
        pts.push([xa + 0.16 * p, yt]);
        pts.push([xa + 0.28 * p, yc]);
        pts.push([xa + 0.62 * p, yc]);
        pts.push([xa + 0.74 * p, yt]);
        pts.push([xa + p, yt]);
    }
    pts.push([x1, y_back]);
    pts.push([x0, y_back]);
    extrude(nm, m, pts, [], h).moved([0.0, 0.0, z0])
}

// Double-sided sloped corrugated roof sheet spanning X in [-w/2..+w/2], Y in [-depth..0] (before pitch tilt).
// Built as a strictly monotone shifted 2D band in XZ extruded along Y (via X-rotation) so both top and underside show ribs.
fn corrugated_roof_sheet(nm, m, w, depth, pitch, rib_d, thick) {
    let n = (w / pitch).round().to_int();
    if n < 2 { n = 2; }
    let p = w / n.to_float();
    let x0 = -w / 2.0;
    let top = [[x0, thick]];
    let bot = [[x0, 0.0]];
    for i in 0..n {
        let xa = x0 + i.to_float() * p;
        let xs = [xa + 0.14 * p, xa + 0.26 * p, xa + 0.64 * p, xa + 0.76 * p, xa + p];
        let zs = [0.0, rib_d, rib_d, 0.0, 0.0];
        for k in 0..5 {
            top.push([xs[k], zs[k] + thick]);
            bot.push([xs[k], zs[k]]);
        }
    }
    let poly = [];
    for pt in bot { poly.push(pt); }
    let k = top.len() - 1;
    while k >= 0 {
        poly.push(top[k]);
        k -= 1;
    }
    // Extrude in local XY (where local Y = Z thickness/rib height) along +Z by `depth`, then rotate +90 deg about X
    // so local Y -> +Z and local Z -> -Y (sheet extends from y = 0 out to y = -depth).
    extrude(nm, m, poly, [], depth).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
}

// Standard modular architectural bay snap ports: left (-X), right (+X), top (+Z).
// Note: Rhai passes custom types by value, so callers reassign `m = arch::add_bay_ports(m, ...)`.
fn add_bay_ports(m, w, h, t) {
    m.port("bay_left", [-w / 2.0, 0.0, h / 2.0], [-1.0, 0.0, 0.0], #{ kind: "arch_bay", size: h, gender: "sym", radius: t / 2.0 });
    m.port("bay_right", [w / 2.0, 0.0, h / 2.0], [1.0, 0.0, 0.0], #{ kind: "arch_bay", size: h, gender: "sym", radius: t / 2.0 });
    m.port("bay_top", [0.0, 0.0, h], [0.0, 0.0, 1.0], #{ kind: "arch_stack", size: w, gender: "sym", radius: t / 2.0 });
    m
}
