// PROTOTYPE parts of a steel doorset, for door.rhai: `import "_door" as k;`. Sizes in mm, from door.md.
// c: the doorset's fixed sizes, faces and materials. lf: one leaf: xh the x of its hinge edge, sx +1 when it runs to +x,
// L its width, tag "" or "2". u counts along the leaf from its hinge edge.
fn lo(a, b) { if a < b { a } else { b } }
fn hi(a, b) { if a > b { a } else { b } }
fn given(s, key, d) { if s.contains(key) && s[key] != () { s[key] } else { d } }
// a colour as six hex digits, for a material's name
fn hex(c) {
    let d = "0123456789ABCDEF"; let s = "";
    for x in c { let v = (lo(hi(x, 0.0), 1.0) * 255.0).round().to_int(); s += d.sub_string(v / 16, 1); s += d.sub_string(v % 16, 1); }
    s
}
fn blk(n, m, x0, x1, y0, y1, z0, z1) { block(n, m, [lo(x0, x1), lo(y0, y1), lo(z0, z1)], [hi(x0, x1), hi(y0, y1), hi(z0, z1)]) }
// a box on the leaf, from u0 to u1 along it
fn ub(n, m, lf, u0, u1, y0, y1, z0, z1) { blk(n, m, lf.xh + lf.sx * u0, lf.xh + lf.sx * u1, y0, y1, z0, z1) }
// an upright bar with its four long edges chamfered
fn bar_z(n, m, x0, x1, y0, y1, z0, z1, ch) { slab(n, m, hi(x0, x1) - lo(x0, x1), y1 - y0, z1 - z0, ch, 0.0).moved([(x0 + x1) / 2.0, (y0 + y1) / 2.0, z0]) }
// the same lying along x
fn bar_x(n, m, x0, x1, y0, y1, z0, z1, ch) { slab(n, m, z1 - z0, y1 - y0, x1 - x0, ch, 0.0).turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 90.0).moved([x0, (y0 + y1) / 2.0, (z0 + z1) / 2.0]) }
fn rect(w, h) { [[w / 2.0, -h / 2.0], [w / 2.0, h / 2.0], [-w / 2.0, h / 2.0], [-w / 2.0, -h / 2.0]] }
// degrees of the direction (dx, dy)
fn heading(dx, dy) { let a = (dx / (dx * dx + dy * dy).sqrt()).acos() * 180.0 / PI(); if dy < 0.0 { -a } else { a } }

// ---------------------------------------------------------------- frame and threshold
fn frame(c, xl, xr, yw, H) {
    let p = [];
    let deep = c.yb - (c.yf + c.R);
    let ys = if deep >= 100.0 { c.yb - 48.0 } else { c.yb };       // a second rebate at the back when the wall has the depth
    for sg in [-1.0, 1.0] {
        let x0 = if sg < 0.0 { xl } else { xr }; let i = -sg;
        p.push(bar_z("frame", c.frame, x0 + sg * c.T, x0 + i * c.J, c.yf, yw, 0.0, H + c.T, 2.5));
        p.push(blk("b", c.frame, x0, x0 + i * c.J, yw - 1.0, c.yb, 0.0, H));
        p.push(blk("s", c.frame, x0 + i * (c.J - 1.0), x0 + i * (c.J + c.S), c.yf + c.R, ys, 0.0, H - c.J + 1.0));
    }
    p.push(bar_x("hc", c.frame, xl - c.T, xr + c.T, c.yf, yw, H - c.J, H + c.T, 2.5));
    p.push(blk("hb", c.frame, xl, xr, yw - 1.0, c.yb, H - c.J, H));
    p.push(blk("hs", c.frame, xl + c.J - 1.0, xr - c.J + 1.0, c.yf + c.R, ys, H - c.J - c.S, H - c.J + 1.0));
    let f = join(p);
    // the head is mitred into the jambs: a hair line across each corner of the face, as the weld is dressed
    let w = c.J + c.T; let grooves = [];
    for sg in [-1.0, 1.0] {
        let cx = (if sg < 0.0 { xl } else { xr }) + sg * (c.T - c.J) / 2.0; let cz = H + (c.T - c.J) / 2.0;
        grooves.push(blk("x", c.frame, cx - 0.75 * w, cx + 0.75 * w, c.yf - 2.0, c.yf + 0.7, cz - 0.7, cz + 0.7).turned([cx, 0.0, cz], [0.0, 1.0, 0.0], sg * 45.0));
    }
    cut(f, grooves)
}
// the seal the leaf shuts against: a rubber strip on the face of the stop, up both jambs and across the head
fn seal(c, xl, xr, H) {
    let m = mat("M_Door_Seal", [0.025, 0.025, 0.03], 0.0, 0.85, "rubber"); let y0 = c.yf + c.tl + 0.6; let y1 = c.yf + c.R + 0.5;
    let p = [blk("seal", m, xl + c.J + 2.0, xr - c.J - 2.0, y0, y1, H - c.J - c.S + 2.0, H - c.J - 2.0)];
    for sg in [-1.0, 1.0] { let x0 = if sg < 0.0 { xl } else { xr }; p.push(blk("s", m, x0 - sg * (c.J + 2.0), x0 - sg * (c.J + c.S - 2.0), y0, y1, c.th, H - c.J - 2.0)); }
    join(p).named("seal")
}
// a saddle between the jambs: one strip under the leaf, one behind it between the stops
fn threshold(c, xl, xr) {
    let a = bar_x("threshold", c.steel, xl + c.J, xr - c.J, c.yf + 1.0, c.yf + c.R - 1.0, 0.0, c.th, 3.0);
    let b = bar_x("t", c.steel, xl + c.J + c.S, xr - c.J - c.S, c.yf + c.R - 2.0, lo(c.yb, c.yf + c.R + 70.0), 0.0, c.th, 3.0);
    join([a, b]).named("threshold")
}

// ---------------------------------------------------------------- a butt hinge: [the half on the frame, the half on the leaf]
// 127 high, five knuckles on one pin with button tips. Each half is a plate (on the jamb's rebate, on the leaf's edge) with
// necks to its own knuckles; the tips belong to the frame's half (the pin itself is never seen, so it is not made).
fn hinge(c, lf, zc, name) {
    let ax = lf.xh - lf.sx * c.g / 2.0; let ay = c.yf - c.rb; let h = 127.0; let z0 = zc - h / 2.0; let kh = h / 5.0; let play = 0.15;
    let r = c.rb; let on_frame = []; let on_leaf = [];
    for i in 0..5 {
        let a = z0 + i * kh + play; let b = z0 + (i + 1) * kh - play; let ln = b - a;
        let kn = lathe("k", c.steel, [ax, ay, a], [0.0, 0.0, 1.0], [[3.4, 0.0], [r - 0.6, 0.0], [r, 0.6], [r, ln - 0.6], [r - 0.6, ln], [3.4, ln]]);
        let d = if i % 2 == 0 { -lf.sx } else { lf.sx };
        let neck = blk("n", c.steel, ax + d * 1.0, ax + d * 4.0, ay + 3.7, c.yf + 1.0, a, b);
        if i % 2 == 0 { on_frame.push(kn); on_frame.push(neck); } else { on_leaf.push(kn); on_leaf.push(neck); }
    }
    for side in [-1.0, 1.0] {
        let d = side * lf.sx;
        let plate = blk("p", c.steel, ax + d * 1.0, ax + d * 4.0, c.yf, c.yf + 40.0, z0, z0 + h);
        let list = [plate];
        for f in [0.15, 0.5, 0.85] { list.push(lathe("s", c.steel, [ax + d * 1.05, c.yf + (if f == 0.5 { 29.0 } else { 19.0 }), z0 + f * h], [-d, 0.0, 0.0], [[0.0, 0.0], [4.6, 0.0], [0.0, 0.6]])); }
        if side < 0.0 { on_frame += list; } else { on_leaf += list; }
    }
    let tip = [[0.0, 0.0], [r, 0.0], [r, 1.2], [0.82 * r, 3.6], [0.45 * r, 5.0], [0.0, 5.4]];
    on_frame.push(lathe("tip", c.steel, [ax, ay, z0 + h - 0.7], [0.0, 0.0, 1.0], tip));
    on_frame.push(lathe("tip", c.steel, [ax, ay, z0 + 0.7], [0.0, 0.0, -1.0], tip));
    [join(on_frame).named(`${name}_frame`), join(on_leaf).named(`${name}_leaf`)]
}

// ---------------------------------------------------------------- the leaf, its construction and its hardware
// a pressed panel, cut into the front or the back: [the cutter, the field]. The cutter sinks a tray 9 deep with sides at 45
// degrees; the field is raised again in its middle, 6 high, as a fielded panel is pressed
fn frustum(c, w0, h0, w1, h1, z0, z1) { loft("x", c.paint, [[rect(w0, h0), z0], [rect(w0, h0), z0 + 2.0], [rect(w1, h1), z1]]).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0) }
fn pocket(c, lf, u0, u1, z0, z1, front) {
    let pw = u1 - u0; let ph = z1 - z0; let dep = 9.0; let m = 55.0;
    let cutter = frustum(c, pw, ph, pw - 2.0 * dep, ph - 2.0 * dep, -2.0, dep);
    // the field stands on the tray's floor: built from below it, so the two join
    let field = frustum(c, pw - 2.0 * m, ph - 2.0 * m, pw - 2.0 * m - 14.0, ph - 2.0 * m - 14.0, -dep - 2.0, -dep + 6.0).turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 180.0);
    let at = [lf.xh + lf.sx * (u0 + u1) / 2.0, if front { c.yf } else { c.yf + c.tl }, (z0 + z1) / 2.0];
    if front { [cutter.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 180.0).moved(at), field.turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 180.0).moved(at)] } else { [cutter.moved(at), field.moved(at)] }
}
// four bars round a hole u0..u1, z0..z1: `out` beyond its edge and `inn` over it, from y0 to y1
fn frame4(n, m, lf, u0, u1, z0, z1, out, inn, y0, y1) {
    [ub(n, m, lf, u0 - out, u1 + out, y0, y1, z0 - out, z0 + inn), ub(n, m, lf, u0 - out, u1 + out, y0, y1, z1 - inn, z1 + out),
     ub(n, m, lf, u0 - out, u0 + inn, y0, y1, z0 + inn - 1.0, z1 - inn + 1.0), ub(n, m, lf, u1 - inn, u1 + out, y0, y1, z0 + inn - 1.0, z1 - inn + 1.0)]
}
// a rivet head on a face at y, standing out along dir (-1 to the room)
fn dome(m, x, y, z, dir, r) { lathe("r", m, [x, y - dir * 0.6, z], [0.0, dir, 0.0], [[0.0, 0.0], [r, 0.0], [0.8 * r, 0.42 * r], [0.0, 0.62 * r]]) }

fn leaf(c, lf, active) {
    let L = lf.L; let yf = c.yf; let yk = c.yf + c.tl; let zb = c.zb; let zt = c.zt; let ym = c.yf + c.tl / 2.0;
    let body = slab("leaf", c.paint, L, c.tl, zt - zb, 2.0, 1.5).moved([lf.xh + lf.sx * L / 2.0, ym, zb]);
    let cuts = []; let adds = []; let mv = []; let off = 0.0;
    let sign = [L / 2.0, lo(1620.0, zt - 420.0), lo(360.0, L - 320.0), 220.0];
    let v = (dice(c.seed, 11) * 3.0).to_int() % 3;
    if c.cons == "panel" {
        // stiles 130, a lock rail behind the handle, a deep bottom rail
        let st = 130.0; let z0 = zb + 230.0; let r0 = 920.0; let r1 = 1120.0; let z1 = zt - st;
        let f = [];
        if v == 2 && L >= 700.0 { let um = L / 2.0; for q in [[z0, r0], [r1, z1]] { f.push([st, um - 55.0, q[0], q[1]]); f.push([um + 55.0, L - st, q[0], q[1]]); } }
        else if v == 1 { let zm = (r1 + z1) / 2.0; f = [[st, L - st, z0, r0], [st, L - st, r1, zm - 55.0], [st, L - st, zm + 55.0, z1]]; }
        else { f = [[st, L - st, z0, r0], [st, L - st, r1, z1]]; }
        for q in f { for front in [true, false] { let pk = pocket(c, lf, q[0], q[1], q[2], q[3], front); cuts.push(pk[0]); adds.push(pk[1]); } }
    } else if c.cons == "louvre" {
        // a bank low in the leaf, as plant rooms have; some seeds a second one high
        let banks = [[zb + 250.0, lo(870.0, zb + 250.0 + 0.34 * (zt - zb))]];
        if v != 1 && zt - 260.0 - 1230.0 >= 300.0 { banks.push([1230.0, zt - 260.0]); sign = [L / 2.0, 1050.0, lo(260.0, L - 420.0), 130.0]; }
        let u0 = 120.0; let u1 = L - 120.0;
        for bk in banks {
            cuts.push(ub("x", c.paint, lf, u0, u1, yf - 5.0, yk + 5.0, bk[0], bk[1]));
            let nb = ((bk[1] - bk[0]) / 36.0).to_int();
            for kb in 0..nb {
                let zc = bk[0] + (kb + 0.5) * (bk[1] - bk[0]) / nb;
                adds.push(ub("b", c.paint, lf, u0 - 2.0, u1 + 2.0, ym - 23.0, ym + 23.0, zc - 1.3, zc + 1.3).turned([0.0, ym, zc], [1.0, 0.0, 0.0], 38.0));
            }
            adds += frame4("f", c.paint, lf, u0, u1, bk[0], bk[1], 22.0, 5.0, yf - 4.0, yf + 1.0);
            adds += frame4("f", c.paint, lf, u0, u1, bk[0], bk[1], 22.0, 5.0, yk - 1.0, yk + 4.0);
        }
    } else if c.cons == "vision" {
        sign = [L / 2.0, 700.0, lo(360.0, L - 320.0), 200.0];
        if v == 2 {
            // a porthole: a round light in a bolted ring
            let R = lo(190.0, L / 2.0 - 150.0); let x = lf.xh + lf.sx * L / 2.0; let z = lo(1560.0, zt - 330.0);
            cuts.push(rod("x", c.paint, [x, yf - 5.0, z], [x, yk + 5.0, z], R));
            mv.push(rod(`lite${lf.tag}`, c.glass, [x, ym - 3.0, z], [x, ym + 3.0, z], R + 3.0));
            for d in [-1.0, 1.0] {
                let y = if d < 0.0 { yf } else { yk };
                let ring = [lathe("ring", c.steel, [x, y - d * 0.5, z], [0.0, d, 0.0], [[R - 12.0, 0.0], [R + 24.0, 0.0], [R + 24.0, 3.5], [R + 20.0, 6.5], [R - 12.0, 6.5]])];
                for kq in 0..8 { let q = (kq + 0.5) * PI() / 4.0; ring.push(dome(c.steel, x + (R + 8.0) * q.cos(), y + d * 6.0, z + (R + 8.0) * q.sin(), d, 5.5)); }
                mv.push(join(ring).named(`lite_bead${lf.tag}_${if d < 0.0 { "front" } else { "back" }}`));
            }
        } else {
            // a slit by the lock edge, or the upper half glazed
            let q = if v == 0 { [L - 280.0, L - 130.0, 1230.0, lo(zt - 260.0, 2030.0)] } else { [130.0, L - 130.0, 1230.0, zt - 230.0] };
            cuts.push(ub("x", c.paint, lf, q[0], q[1], yf - 5.0, yk + 5.0, q[2], q[3]));
            mv.push(ub(`lite${lf.tag}`, c.glass, lf, q[0] - 3.0, q[1] + 3.0, ym - 3.0, ym + 3.0, q[2] - 3.0, q[3] + 3.0));
            let bead = frame4("b", c.frame, lf, q[0], q[1], q[2], q[3], 20.0, 9.0, yf - 5.0, yf + 1.0) + frame4("b", c.frame, lf, q[0], q[1], q[2], q[3], 20.0, 9.0, yk - 1.0, yk + 5.0);
            // the beads hold the glass: a web inside the hole ties both sides into one part
            bead += frame4("b", c.frame, lf, q[0], q[1], q[2], q[3], 0.5, 2.5, yf, yk);
            mv.push(join(bead).named(`lite_bead${lf.tag}`));
        }
    } else if c.cons == "plate" {
        // three straps across the plate, the middle one above the lock; a brace between them rising from the hinge side; rivets on all
        let t = 10.0;
        let leds = [[35.0, L - 35.0, zb + 110.0, zb + 230.0], [35.0, L - 35.0, 1210.0, 1330.0], [35.0, L - 35.0, zt - 300.0, zt - 180.0]];
        for q in leds {
            adds.push(ub("l", c.paint, lf, q[0], q[1], yf - t, yf + 1.0, q[2], q[3]));
            let nr = lo(hi(((q[1] - q[0]) / 115.0).to_int(), 3), 12);
            for kr in 0..nr { adds.push(dome(c.paint, lf.xh + lf.sx * (q[0] + (kr + 0.5) * (q[1] - q[0]) / nr), yf - t, (q[2] + q[3]) / 2.0, -1.0, 10.0)); }
        }
        for q in [[leds[0][3], leds[1][2]], [leds[1][3], leds[2][2]]] {
            let ua = 95.0; let ue = L - 195.0; let dx = lf.sx * (ue - ua); let dz = q[1] - q[0]; let len = (dx * dx + dz * dz).sqrt();
            let cx = lf.xh + lf.sx * (ua + ue) / 2.0; let cz = (q[0] + q[1]) / 2.0; let al = heading(dx, dz);
            adds.push(blk("br", c.paint, cx - len / 2.0, cx + len / 2.0, yf - t + 0.5, yf + 1.0, cz - 45.0, cz + 45.0).turned([cx, 0.0, cz], [0.0, 1.0, 0.0], -al));
            for f in [0.25, 0.5, 0.75] { adds.push(dome(c.paint, cx + (f - 0.5) * dx, yf - t + 0.5, cz + (f - 0.5) * dz, -1.0, 10.0)); }
        }
        sign = [L / 2.0, lo(1620.0, zt - 420.0), lo(300.0, L - 360.0), 160.0];
    }
    if cuts.len() > 0 { body = cut(body, cuts); }
    if adds.len() > 0 { body = join([body] + adds); }
    mv.push(body.named(`leaf${lf.tag}`));

    // hardware: the full set on the active leaf; the other leaf of a pair only what both carry
    let zh = 1020.0;
    if c.hw == "panic" {
        mv += panic_back(c, lf);
        if c.cons != "plate" { mv.push(ub(`kick${lf.tag}_front`, c.steel, lf, 30.0, L - 30.0, yf - 1.5, yf + 0.5, zb + 12.0, zb + 212.0)); }
    }
    if !active {
        // the leaf that stays shut is held by two flush bolts let into its meeting edge
        for z in [zt - 230.0, zb + 60.0] { mv.push(ub(`flushbolt${lf.tag}_${if z > 1000.0 { "top" } else { "bottom" }}`, c.steel, lf, L - 0.6, L + 0.7, yf + 11.0, yf + 34.0, z, z + 170.0)); }
    }
    if active {
        mv.push(join([ub("latch", c.steel, lf, L - 0.6, L + 0.7, yf + 10.0, yf + 35.0, zh - 110.0, zh + 70.0), ub("bolt", c.steel, lf, L - 1.0, L + 1.5, yf + 16.0, yf + 29.0, zh - 8.0, zh + 8.0)]).named("latch"));
        if c.hw == "lever" {
            mv.push(lever(c, lf, true, dice(c.seed, 12) < 0.5, "handle_front"));
            mv.push(lever(c, lf, false, false, "handle_back"));
        } else if c.hw == "panic" {
            mv.push(pull(c, lf));
        } else {
            mv.push(wheel(c, lf, off));
            mv.push(lever(c, lf, false, false, "handle_back"));
        }
    }
    #{ mv: mv, off: off, sign: sign }
}

// a lever on a rose with its cylinder below, or both on one long plate; it points to the hinges and returns to the door
fn lever(c, lf, front, long, name) {
    let x = lf.xh + lf.sx * (lf.L - 60.0); let z = 1020.0; let hx = -lf.sx;
    let y = if front { c.yf } else { c.yf + c.tl }; let d = if front { -1.0 } else { 1.0 };
    let p = [lathe("rose", c.steel, [x, y - d * 0.5, z], [0.0, d, 0.0], [[0.0, 0.0], [26.0, 0.0], [26.0, 4.0], [23.5, 7.5], [11.5, 7.5], [10.5, 10.5], [10.5, 36.0], [0.0, 36.0]])];
    let path = [[x, y + d * 30.0, z]];
    for a in 0..=6 { let g = a * PI() / 12.0; path.push([x + hx * 14.0 - hx * 14.0 * g.cos(), y + d * 52.0 + d * 14.0 * g.sin(), z]); }
    path.push([x + hx * 118.0, y + d * 66.0, z]);
    for a in 1..=5 { let g = a * PI() / 12.0; path.push([x + hx * 118.0 + hx * 12.0 * g.sin(), y + d * 54.0 + d * 12.0 * g.cos(), z]); }
    p.push(tube("lever", c.steel, path, 9.5));
    let key = [];
    if long {
        p.push(bar_z("plate", c.steel, x - 23.0, x + 23.0, lo(y - d * 0.5, y + d * 8.0), hi(y - d * 0.5, y + d * 8.0), z - 170.0, z + 80.0, 3.0));
        p.push(lathe("cyl", c.steel, [x, y, z - 78.0], [0.0, d, 0.0], [[0.0, 0.0], [8.5, 0.0], [8.5, 11.5], [0.0, 11.5]]));
        for zz in [z - 155.0, z + 65.0] { p.push(lathe("screw", c.steel, [x, y + d * 7.5, zz], [0.0, d, 0.0], [[0.0, 0.0], [4.5, 0.0], [3.0, 1.6], [0.0, 1.8]])); }
        key = [x, y + d * 11.5, z - 78.0];
    } else {
        // the cylinder has a rose of its own under the lever's
        p.push(lathe("cyl", c.steel, [x, y - d * 0.5, z - 72.0], [0.0, d, 0.0], [[0.0, 0.0], [16.0, 0.0], [16.0, 3.5], [14.0, 6.5], [8.5, 6.5], [8.5, 10.0], [0.0, 10.0]]));
        key = [x, y + d * 9.5, z - 72.0];
    }
    // the keyway: a slot sawn into the plug's face
    cut(join(p), [blk("x", c.steel, key[0] - 0.9, key[0] + 0.9, key[1] - 2.0, key[1] + 2.0, key[2] - 5.5, key[2] + 3.0)]).named(name)
}

// a D pull on a plate, with the cylinder under it: the room side of an exit door
fn pull(c, lf) {
    let x = lf.xh + lf.sx * (lf.L - 70.0); let z = 1050.0; let y = c.yf;
    let p = [blk("plate", c.steel, x - 36.0, x + 36.0, y - 3.0, y + 0.5, z - 185.0, z + 150.0)];
    let path = [[x, y - 1.0, z - 105.0]]; let q = 22.0; let out = 62.0;
    for a in 0..=6 { let g = a * PI() / 12.0; path.push([x, y - out + q - q * g.sin(), z - 105.0 + q - q * g.cos()]); }
    for a in 0..=6 { let g = a * PI() / 12.0; path.push([x, y - out + q - q * g.cos(), z + 105.0 - q + q * g.sin()]); }
    path.push([x, y - 1.0, z + 105.0]);
    p.push(tube("pull", c.steel, path, 11.0));
    for zz in [z - 105.0, z + 105.0] { p.push(lathe("foot", c.steel, [x, y - 2.0, zz], [0.0, -1.0, 0.0], [[0.0, 0.0], [19.0, 0.0], [19.0, 3.0], [15.0, 6.0], [0.0, 6.0]])); }
    p.push(lathe("cyl", c.steel, [x, y - 2.0, z - 155.0], [0.0, -1.0, 0.0], [[0.0, 0.0], [15.0, 0.0], [15.0, 4.0], [13.0, 7.0], [8.5, 7.0], [8.5, 10.0], [0.0, 10.0]]));
    join(p).named("handle_front")
}

// the back of an exit door: a cross bar on two housings, as far out as the wall's depth lets it, and a kick plate
fn panic_back(c, lf) {
    let L = lf.L; let yk = c.yf + c.tl; let z = 1020.0;
    let out = lo(72.0, c.D / 2.0 - yk - 15.0);
    let p = [];
    for u in [75.0, L - 75.0] {
        let x = lf.xh + lf.sx * u;
        p.push(slab("house", c.steel, 60.0, lo(40.0, out), 120.0, 6.0, 3.0).moved([x, yk + lo(40.0, out) / 2.0 - 0.5, z - 60.0]));
        p.push(blk("arm", c.steel, x - 9.0, x + 9.0, yk + 10.0, yk + out, z - 15.0, z + 15.0));
    }
    p.push(rod("bar", c.steel, [lf.xh + lf.sx * 58.0, yk + out, z], [lf.xh + lf.sx * (L - 58.0), yk + out, z], 13.0));
    [join(p).named(`pushbar${lf.tag}`), ub(`kick${lf.tag}_back`, c.steel, lf, 30.0, L - 30.0, yk - 0.5, yk + 1.5, c.zb + 12.0, c.zb + 212.0)]
}

// a handwheel on a hub in the middle of the leaf, driving two lock bars that run in guides to both edges
fn wheel(c, lf, off) {
    let L = lf.L; let x = lf.xh + lf.sx * L / 2.0; let z = 1050.0; let y = c.yf - off;
    let R = lo(150.0, L / 2.0 - 110.0);
    let p = [lathe("hub", c.steel, [x, y + 0.5, z], [0.0, -1.0, 0.0], [[0.0, 0.0], [58.0, 0.0], [58.0, 6.0], [50.0, 10.0], [31.0, 12.0], [27.0, 30.0], [25.0, 62.0], [31.0, 64.0], [31.0, 80.0], [21.0, 86.0], [0.0, 86.0]])];
    let rim = []; let n = arc_steps(28, R, 360.0);
    for i in 0..n { let g = i * 2.0 * PI() / n; rim.push([x + R * g.cos(), y - 72.0, z + R * g.sin()]); }
    p.push(loop_tube("rim", c.steel, rim, 10.0));
    for i in 0..5 { let g = PI() / 2.0 + i * 2.0 * PI() / 5.0; p.push(rod("spoke", c.steel, [x + 18.0 * g.cos(), y - 70.0, z + 18.0 * g.sin()], [x + R * g.cos(), y - 72.0, z + R * g.sin()], 6.5)); }
    for q in [[45.0, L / 2.0 - 40.0, 100.0], [L / 2.0 + 40.0, L - 45.0, L - 150.0]] {
        p.push(ub("bar", c.steel, lf, q[0], q[1], y - 22.0, y - 11.5, z - 15.0, z + 15.0));
        p.push(ub("guide", c.steel, lf, q[2], q[2] + 50.0, y - 25.0, c.yf + 0.5, z - 34.0, z + 34.0));
    }
    join(p).named("handle_wheel")
}

// ---------------------------------------------------------------- a closer: [the body on the leaf, the arm on the head]
// The body sits on the leaf's top corner by the hinges with its spindle up; a main arm and a forearm run above the leaf, in
// front of the head, to a shoe on the head's face. The elbow is solved for the angle the leaf stands at.
fn closer(c, lf, o, deg) {
    let zt = c.zt; let yf = c.yf;
    let xs = lf.xh + lf.sx * 115.0;
    let body = bar_x("cb", c.steel, lo(lf.xh + lf.sx * 70.0, lf.xh + lf.sx * 300.0), hi(lf.xh + lf.sx * 70.0, lf.xh + lf.sx * 300.0), yf - 46.0, yf + 0.5, zt - 74.0, zt - 10.0, 6.0);
    let bits = [body, rod("sp", c.steel, [xs, yf - 24.0, zt - 14.0], [xs, yf - 24.0, zt + 6.0], 7.0)];
    bits.push(lathe("cap", c.steel, [xs, yf - 45.5, zt - 42.0], [0.0, -1.0, 0.0], [[0.0, 0.0], [15.0, 0.0], [15.0, 2.0], [12.0, 4.0], [0.0, 4.0]]));
    for u in [150.0, 275.0] { bits.push(lathe("screw", c.steel, [lf.xh + lf.sx * u, yf - 45.5, zt - 42.0], [0.0, -1.0, 0.0], [[0.0, 0.0], [5.0, 0.0], [3.5, 1.6], [0.0, 1.8]])); }
    let moving = join(bits).named("closer_body");
    let p1 = turn_point([xs, yf - 24.0, 0.0], o, [0.0, 0.0, 1.0], deg);
    let p2 = [lf.xh + lf.sx * 330.0, yf - 18.0, 0.0];
    let a = 260.0; let b = 160.0;
    let dx = p2[0] - p1[0]; let dy = p2[1] - p1[1]; let d = (dx * dx + dy * dy).sqrt();
    if d > a + b - 2.0 { let f = d / (a + b - 2.0); a *= f; b *= f; }
    let a1 = (a * a - b * b + d * d) / (2.0 * d); let hh = hi(a * a - a1 * a1, 0.0).sqrt();
    let mx = p1[0] + a1 * dx / d; let my = p1[1] + a1 * dy / d;
    let e = if my - hh * dx / d < my + hh * dx / d { [mx + hh * dy / d, my - hh * dx / d] } else { [mx - hh * dy / d, my + hh * dx / d] };
    let fixed = [];
    for q in [[p1[0], p1[1], e[0], e[1], zt + 6.0, zt + 12.0], [e[0], e[1], p2[0], p2[1], zt + 13.0, zt + 19.0]] {
        let lx = q[2] - q[0]; let ly = q[3] - q[1]; let len = (lx * lx + ly * ly).sqrt();
        fixed.push(blk("arm", c.steel, -11.0, len + 11.0, -11.0, 11.0, q[4], q[5]).turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], heading(lx, ly)).moved([q[0], q[1], 0.0]));
    }
    fixed.push(rod("elbow", c.steel, [e[0], e[1], zt + 5.0], [e[0], e[1], zt + 21.0], 5.0));
    fixed.push(rod("cap", c.steel, [p1[0], p1[1], zt + 11.0], [p1[0], p1[1], zt + 15.0], 9.0));
    fixed.push(rod("pivot", c.steel, [p2[0], p2[1], zt + 12.0], [p2[0], p2[1], zt + 20.0], 5.0));
    fixed.push(blk("bracket", c.steel, p2[0] - 13.0, p2[0] + 13.0, yf - 31.0, yf - 6.0, zt + 19.0, zt + 25.0));
    fixed.push(blk("shoe", c.steel, p2[0] - 24.0, p2[0] + 24.0, yf - 7.0, yf, zt + 5.0, zt + 35.0));
    [moving, join(fixed).named("closer_arm")]
}
