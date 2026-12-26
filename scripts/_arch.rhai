// Shared modular architectural construction kit (underscore-prefixed helper library, not a public generator).
// Uses K1 (`extrude` with holes), K2 (`profile_sweep`), and K4 (`mirrored`) on standardized snap-grid dimensions.
// Conventions: wall runs along X ([-w/2..+w/2]), stands on Z = 0..h, exterior face at -Y (y = -t/2), interior at +Y (y = +t/2).

// Standard 2D rectangle outline centred at (cx, cz) with size (rw, rh)
fn rect2(cx, cz, rw, rh) {
    let hw = rw / 2.0; let hh = rh / 2.0;
    [[cx - hw, cz - hh], [cx + hw, cz - hh], [cx + hw, cz + hh], [cx - hw, cz + hh]]
}

// Arched opening outline (flat bottom at z0, straight jambs to z_spring, semicircular arch to z0 + rh)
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
    // Extrude in XY (where Y = Z height, extruded Z = thickness t), then rotate +90 deg about X so local Y -> +Z and local Z -> -Y
    extrude(nm, m, outer, holes, t)
        .turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0)
        .moved([0.0, t / 2.0, 0.0])
}

// Swept architectural cornice / coping / plinth moulding along X from x0 to x1 at (y, z)
// profile2d: [[depth_out_y, height_z], ...]
fn trim_run_x(nm, m, profile2d, x0, x1, y, z) {
    profile_sweep(nm, m, profile2d, [[x0, y, z], [x1, y, z]], false)
}

// Closed rectangular window/door surround frame in the XZ plane at depth y, centred at (cx, cz)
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

// Standard steel I-beam cross-section (width w, depth d, flange thickness tf, web thickness tw)
fn ibeam_section(w, d, tf, tw) {
    let hw = w / 2.0; let hd = d / 2.0; let htw = tw / 2.0;
    [
        [-hw, -hd], [hw, -hd], [hw, -hd + tf], [htw, -hd + tf],
        [htw, hd - tf], [hw, hd - tf], [hw, hd], [-hw, hd],
        [-hw, hd - tf], [-htw, hd - tf], [-htw, -hd + tf], [-hw, -hd + tf]
    ]
}

// Stepped masonry cornice profile (protrudes forward & upward)
fn cornice_section(proj, height) {
    [
        [0.0, 0.0], [0.35 * proj, 0.0], [0.35 * proj, 0.32 * height],
        [0.70 * proj, 0.32 * height], [0.70 * proj, 0.65 * height],
        [proj, 0.65 * height], [proj, height], [0.0, height]
    ]
}

// Standard modular architectural bay snap ports: left (-X), right (+X), top (+Z)
// Note: Rhai passes custom types by value, so callers reassign `m = arch::add_bay_ports(m, ...)`.
fn add_bay_ports(m, w, h, t) {
    m.port("bay_left", [-w / 2.0, 0.0, h / 2.0], [-1.0, 0.0, 0.0], #{ kind: "arch_bay", size: h, gender: "sym", radius: t / 2.0 });
    m.port("bay_right", [w / 2.0, 0.0, h / 2.0], [1.0, 0.0, 0.0], #{ kind: "arch_bay", size: h, gender: "sym", radius: t / 2.0 });
    m.port("bay_top", [0.0, 0.0, h], [0.0, 0.0, 1.0], #{ kind: "arch_stack", size: w, gender: "sym", radius: t / 2.0 });
    m
}
