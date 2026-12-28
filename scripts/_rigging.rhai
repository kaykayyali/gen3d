// Shared rigging, grommet, tensioned rope, ground stake, and pole collar kit (D-10 / D-11).
// Private helper module — not a public generator.
import "_works" as n;

// Cut cylinder + rolled brass eyelet grommet ring at `pos` oriented along `normal`.
// Returns `#{ cutter, eyelet }`. Callers cut canvas/sheet with `g.cutter` and add `g.eyelet`.
fn grommet_eyelet(nm, brass_m, pos, normal, hole_r, flange_r, thick) {
    let un = n::unit(normal);
    let hr = n::hi(2.0, hole_r);
    let fr = n::hi(hr + 2.5, flange_r);
    let ht = n::hi(1.2, thick * 0.5);
    let cut_half = ht + 10.0;
    let cutter = rod(`${nm}_cut`, brass_m, n::at(pos, un, -cut_half), n::at(pos, un, cut_half), hr, if detail_level() >= 2 { 20 } else { 12 });

    let lip_t = n::hi(1.6, thick * 0.28);
    let wall_t = n::lo(2.2, (fr - hr) * 0.32);
    let sides = if detail_level() >= 2 { 24 } else if detail_level() == 1 { 16 } else { 10 };
    let z0 = -ht - lip_t;
    let z1 = ht + lip_t;
    let prof = if detail_level() >= 1 {
        let rm = (hr + fr) * 0.5;
        [
            [hr, z0 * 0.92],
            [hr + wall_t, z0],
            [fr - wall_t * 0.5, z0],
            [fr, z0 * 0.55],
            [fr, -ht * 0.5],
            [rm, -ht * 0.45],
            [rm, ht * 0.45],
            [fr, ht * 0.5],
            [fr, z1 * 0.55],
            [fr - wall_t * 0.5, z1],
            [hr + wall_t, z1],
            [hr, z1 * 0.92]
        ]
    } else {
        [[hr, z0], [fr, z0], [fr, z1], [hr, z1]]
    };
    let eyelet = lathe(nm, brass_m, pos, un, prof, sides);
    #{ cutter: cutter, eyelet: eyelet }
}

// Catenary-sagging cord from `start` to `end` with optional end splice/loop collars.
// Returns Array of Part.
fn rope_span(nm, rope_m, start, end, sag_mm, r, with_loops) {
    let delta = vsub(end, start);
    let span = vlen(delta);
    if span < 2.0 { return []; }
    let dl = detail_level();
    let segs = if dl >= 2 { 14 } else if dl == 1 { 10 } else { 6 };
    let sides = if dl >= 2 { 8 } else if dl == 1 { 6 } else { 5 };
    let sag = n::lo(n::hi(0.0, sag_mm), span * 0.25);

    let pts = [];
    for i in 0..=segs {
        let t = i.to_float() / segs.to_float();
        let p = [
            start[0] + delta[0] * t,
            start[1] + delta[1] * t,
            start[2] + delta[2] * t - 4.0 * sag * t * (1.0 - t)
        ];
        pts.push(p);
    }

    let ps = [tube(nm, rope_m, pts, r, sides)];
    if with_loops && dl >= 1 && span > r * 8.0 {
        let d_start = n::unit(vsub(pts[1], pts[0]));
        let d_end = n::unit(vsub(pts[segs - 1], pts[segs]));
        let col_len = n::lo(r * 3.8, span * 0.12);
        let col_sides = if dl >= 2 { 12 } else { 8 };
        ps.push(lathe(`${nm}_whip_a`, rope_m, start, d_start, [
            [0.0, -r * 0.4], [r * 1.38, -r * 0.4], [r * 1.46, col_len * 0.5], [r * 1.24, col_len], [0.0, col_len]
        ], col_sides));
        ps.push(lathe(`${nm}_whip_b`, rope_m, end, d_end, [
            [0.0, -r * 0.4], [r * 1.38, -r * 0.4], [r * 1.46, col_len * 0.5], [r * 1.24, col_len], [0.0, col_len]
        ], col_sides));
    }
    ps
}

// Pointed/driven ground stake at `pos` leaning along `tilt_dir` with forged top collar and eyelet ring.
// Returns `#{ parts, eye_pos }`.
fn ground_stake(nm, steel_m, pos, tilt_dir, len, r) {
    let dl = detail_level();
    let sides = if dl >= 2 { 12 } else if dl == 1 { 8 } else { 6 };
    let t_raw = if tilt_dir[2].abs() < 0.15 { [tilt_dir[0], tilt_dir[1], 2.2] } else { [tilt_dir[0], tilt_dir[1], tilt_dir[2].abs()] };
    let dir = n::unit(t_raw);
    let L = n::hi(45.0, len);
    let R = n::hi(4.0, r);

    let prof = if dl >= 1 {
        [
            [0.0, 0.0],
            [R * 0.62, 0.0],
            [R * 0.96, L * 0.16],
            [R * 0.96, L * 0.78],
            [R * 1.38, L * 0.82],
            [R * 1.38, L * 0.94],
            [R * 1.08, L],
            [0.0, L]
        ]
    } else {
        [[0.0, 0.0], [R * 0.78, 0.0], [R, L], [0.0, L]]
    };
    let ps = [lathe(nm, steel_m, pos, dir, prof, sides)];

    // Forged top eyelet loop centered above the head collar so ropes terminate dead-center in the eye
    let eye_r = n::hi(10.0, R * 1.35);
    let wire_r = n::hi(3.2, R * 0.42);
    let eye_pos = n::at(pos, dir, L + eye_r * 0.48);
    let uv = n::perp(dir);
    let u = uv[0];
    let ring_segs = if dl >= 2 { 12 } else { 8 };
    let ring_pts = [];
    for k in 0..ring_segs {
        let a = 2.0 * PI() * k.to_float() / ring_segs.to_float();
        ring_pts.push(vadd(eye_pos, vadd(vmul(u, eye_r * a.cos()), vmul(dir, eye_r * a.sin()))));
    }
    ps.push(loop_tube(`${nm}_eye`, steel_m, ring_pts, wire_r, if dl >= 2 { 8 } else { 6 }));

    #{ parts: ps, eye_pos: eye_pos }
}

// Clamping pole collar at `pos` around `axis` with protruding attachment eyelet toward `eye_dir`.
// Returns `#{ parts, eye_pos }`.
fn pole_collar(nm, m, pos, axis, r, thick, eye_dir) {
    let ax = n::unit(axis);
    let dl = detail_level();
    let sides = if dl >= 2 { 24 } else if dl == 1 { 16 } else { 10 };
    let t = n::hi(2.5, thick);
    let h = n::hi(16.0, t * 3.0);
    let ri = n::hi(4.0, r - 0.8);
    let ro = r + t;

    let perp_raw = vsub(eye_dir, vmul(ax, vdot(eye_dir, ax)));
    let ed = if vlen(perp_raw) > 1e-4 { n::unit(perp_raw) } else { n::perp(ax)[0] };

    let ps = [lathe(nm, m, n::at(pos, ax, -h * 0.5), ax, [
        [ri, 0.0], [ro, 0.0], [ro, h], [ri, h]
    ], sides)];

    let eye_r = n::hi(8.5, t * 1.6);
    let wire_r = n::hi(3.0, t * 0.65);
    let eye_pos = n::at(pos, ed, ro + eye_r * 0.72);
    let ring_segs = if dl >= 2 { 12 } else { 8 };
    let ring_pts = [];
    for k in 0..ring_segs {
        let a = 2.0 * PI() * k.to_float() / ring_segs.to_float();
        ring_pts.push(vadd(eye_pos, vadd(vmul(ed, eye_r * a.cos()), vmul(ax, eye_r * a.sin()))));
    }
    ps.push(loop_tube(`${nm}_eye`, m, ring_pts, wire_r, if dl >= 2 { 8 } else { 6 }));

    #{ parts: ps, eye_pos: eye_pos }
}

// Complete guy-line rig: places a tilted `ground_stake` at `anchor_pos` and connects a `rope_span`
// from exact `attach_pos` directly into the stake's `eye_pos`. Returns Array of Part.
fn guy_rig(nm, rope_m, stake_m, attach_pos, anchor_pos, r, sag_mm) {
    let hvec = [anchor_pos[0] - attach_pos[0], anchor_pos[1] - attach_pos[1], 0.0];
    let hdir = if vlen(hvec) > 1e-4 { n::unit(hvec) } else { [1.0, 0.0, 0.0] };
    let tilt = [hdir[0] * 0.38, hdir[1] * 0.38, 1.0];
    let stake_r = n::hi(9.5, r * 1.55);
    let stake = ground_stake(`${nm}_stake`, stake_m, anchor_pos, tilt, 155.0, stake_r);
    let ps = stake.parts;
    ps.append(rope_span(`${nm}_rope`, rope_m, attach_pos, stake.eye_pos, sag_mm, r, true));
    ps
}
