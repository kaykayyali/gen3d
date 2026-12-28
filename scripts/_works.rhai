// Old machine works (about 1900 to 1940): shared paints and small parts for the machine-part generators. `import "_works" as n;`  Units mm.
// Oxblood, bone enamel, brass, dark steel (wall-concept/DESIGN.md, wing-concept/DESIGN.md). Quality owns the final paint: names are the contract.
fn oxblood() { mat("M_NIND_Oxblood", [0.21, 0.03, 0.028], 0.1, 0.5, "enamel") }
fn bone() { mat("M_NIND_BoneEnamel", [0.57, 0.49, 0.35], 0.0, 0.35, "enamel") }
fn brass() { mat("M_NIND_Brass", [0.62, 0.45, 0.16], 1.0, 0.35, "brass") }
fn steel() { mat("M_NIND_DarkSteel", [0.10, 0.105, 0.11], 0.9, 0.5, "steel") }
fn iron() { mat("M_NIND_CastIron", [0.06, 0.06, 0.065], 0.6, 0.7, "cast_iron") }
fn copper() { mat("M_NIND_Copper", [0.55, 0.27, 0.14], 1.0, 0.4, "copper") }
fn bright() { mat("M_NIND_BrightSteel", [0.55, 0.56, 0.57], 1.0, 0.3, "ground_steel") }
fn concrete() { mat("M_NIND_Concrete", [0.36, 0.35, 0.33], 0.0, 0.9, "concrete") }
fn slate() { mat("M_NIND_Slate", [0.035, 0.04, 0.045], 0.0, 0.55, "print") }
fn rubber() { mat("M_NIND_Rubber", [0.03, 0.03, 0.03], 0.0, 0.85, "rubber") }
fn glass() { mat("M_NIND_Glass", [0.75, 0.8, 0.78], 0.0, 0.08, "glass") }
fn cloth() { mat("M_NIND_Rag", [0.36, 0.31, 0.22], 0.0, 0.95, "cloth") }
fn lagging() { mat("M_NIND_Lagging", [0.44, 0.41, 0.34], 0.0, 0.9, "cloth") }
fn wood() { mat("M_NIND_OiledWood", [0.16, 0.1, 0.055], 0.0, 0.7, "wood") }
fn galv() { mat("M_NIND_Galvanised", [0.42, 0.44, 0.45], 0.9, 0.45, "galvanized") }
fn paint_of(name, col, metal, rough, of) { mat(name, col, metal, rough, of) }

fn lo(a, b) { if a < b { a } else { b } }
fn hi(a, b) { if a > b { a } else { b } }
fn at(o, d, t) { vadd(o, vmul(d, t)) }
fn perp(d) { let h = if d[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }; let u = vunit(vcross(d, h)); [u, vcross(d, u)] }
// a box by its middle and size
fn block(nm, m, c, sx, sy, sz, corner) { slab(nm, m, sx, sy, sz, corner, lo(3.0, corner)).moved([c[0], c[1], c[2] - sz / 2.0]) }
// a hex head or nut: six-sided rod standing out of o along d
fn hex(nm, m, o, d, af, h) { rod(nm, m, at(o, d, -1.0), at(o, d, h), af / 1.732, 6) }
// a bolt head with washer (and chamfered tip cap at hero detail); falls back to plain hex at detail_level() == 0
fn bolt(nm, m, o, d, af, h) {
    let ud = unit(d);
    let ps = [];
    if detail_level() >= 1 {
        let wt = hi(1.5, h * 0.24);
        let ws = if detail_level() >= 2 { 16 } else { 10 };
        ps.push(lathe(`${nm}_w`, m, o, ud, [[0.0, -1.2], [af * 0.82, -1.2], [af * 0.82, wt], [0.0, wt]], ws));
        ps.push(rod(`${nm}_h`, m, at(o, ud, wt - 0.5), at(o, ud, wt + h * 0.82), af / 1.732, 6));
        if detail_level() >= 2 {
            ps.push(lathe(`${nm}_c`, m, at(o, ud, wt + h * 0.82 - 0.5), ud, [[0.0, 0.0], [af * 0.44, 0.0], [af * 0.32, h * 0.20], [0.0, h * 0.20]], 12));
        }
    } else {
        ps.push(hex(nm, m, o, ud, af, h));
    }
    ps
}
// a stud with its nut: washer at game/hero, thread end above
fn stud(nm, m, o, d, af, h) {
    let ud = unit(d);
    let ps = [];
    if detail_level() >= 1 {
        let wt = hi(1.4, h * 0.22);
        let ws = if detail_level() >= 2 { 14 } else { 10 };
        ps.push(lathe(`${nm}_w`, m, o, ud, [[0.0, -1.5], [af * 0.72, -1.5], [af * 0.72, wt], [0.0, wt]], ws));
        ps.push(rod(nm, m, at(o, ud, wt - 0.5), at(o, ud, h), af / 1.732, 6));
        ps.push(rod(`${nm}_t`, m, at(o, ud, h - 1.0), at(o, ud, h + 0.45 * af), 0.3 * af, if detail_level() >= 2 { 12 } else { 6 }));
    } else {
        ps.push(hex(nm, m, o, ud, af, h));
        ps.push(rod(`${nm}_t`, m, at(o, ud, h - 1.0), at(o, ud, h + 0.45 * af), 0.3 * af, 6));
    }
    ps
}
// k hexes/bolts on a circle of radius r about o, axis d
fn ring(nm, m, o, d, r, k, af, h) {
    let uv = perp(d); let ps = [];
    for i in 0..k { let a = 2.0 * PI() * (i.to_float() + 0.5) / k.to_float(); ps.append(bolt(`${nm}${i}`, m, vadd(o, vadd(vmul(uv[0], r * a.cos()), vmul(uv[1], r * a.sin()))), d, af, h)); }
    ps
}
// hexes/bolts at the four corners of a plate (sx by sy about o, u and v its edges), standing along d
fn corners(nm, m, o, u, v, d, sx, sy, af, h) {
    let ps = []; let i = 0;
    for a in [-1.0, 1.0] { for b in [-1.0, 1.0] { ps.append(bolt(`${nm}${i}`, m, vadd(o, vadd(vmul(u, a * sx / 2.0), vmul(v, b * sy / 2.0))), d, af, h)); i += 1; } }
    ps
}
// a coil spring standing on o, axis z
fn spring(nm, m, o, r, wire, h, turns) {
    let dl = detail_level();
    let per = if dl >= 2 { 12 } else if dl == 1 { 8 } else { 6 };
    let wsides = if dl >= 2 { 8 } else if dl == 1 { 6 } else { 4 };
    let p = []; let n = (turns * per).to_int();
    for i in 0..(n + 1) { let a = 2.0 * PI() * i.to_float() / per.to_float(); p.push([o[0] + r * a.cos(), o[1] + r * a.sin(), o[2] + wire + (h - 2.0 * wire) * i.to_float() / n.to_float()]); }
    tube(nm, m, p, wire, wsides)
}
// a flat ring (washer, flange, band): inner ri, outer ro, from z0 to z1 along d; outer chamfer at hero detail
fn band(nm, m, o, d, ri, ro, z0, z1, sides) {
    if detail_level() >= 2 && (ro - ri) >= 6.0 && (z1 - z0) >= 6.0 {
        let c = lo(2.0, lo(ro - ri, z1 - z0) * 0.18);
        lathe(nm, m, o, d, [[ri, z0], [ro - c, z0], [ro, z0 + c], [ro, z1 - c], [ro - c, z1], [ri, z1]], sides)
    } else {
        lathe(nm, m, o, d, [[ri, z0], [ro, z0], [ro, z1], [ri, z1]], sides)
    }
}
// a solid disc or cylinder with a small chamfer
fn drum(nm, m, o, d, r, z0, z1, sides) { let c = lo(4.0, 0.1 * r); lathe(nm, m, o, d, [[0.0, z0], [r - c, z0], [r, z0 + c], [r, z1 - c], [r - c, z1], [0.0, z1]], sides) }
// a round gauge: brass case, bone dial, recessed glass cover lens, on a stem from o along d (face looks along f)
fn gauge(nm, o, f, r) {
    let gs = if detail_level() >= 2 { 28 } else if detail_level() == 1 { 20 } else { 14 };
    let ps = [lathe(`${nm}_case`, brass(), o, f, [[0.0, -0.5 * r], [0.9 * r, -0.5 * r], [r, -0.3 * r], [r, 0.145 * r], [0.86 * r, 0.145 * r], [0.86 * r, 0.0], [0.0, 0.0]], gs),
     lathe(`${nm}_dial`, bone(), o, f, [[0.0, -0.02 * r], [0.85 * r, -0.02 * r], [0.85 * r, 0.03 * r], [0.0, 0.03 * r]], gs),
     rod(`${nm}_hand`, slate(), at(o, f, 0.07 * r), vadd(at(o, f, 0.07 * r), vadd(vmul(perp(f)[1], 0.62 * r), vmul(perp(f)[0], 0.3 * r))), 0.035 * r, 4),
     lathe(`${nm}_glass`, glass(), o, f, [[0.0, 0.112 * r], [0.855 * r, 0.112 * r], [0.855 * r, 0.130 * r], [0.0, 0.130 * r]], gs)];
    ps.append(dial_print(nm, o, f, r)); ps
}
// the print of a dial: nine marks on an arc, a boss in the middle, a maker's bar underneath
fn dial_print(nm, o, f, r) {
    let uv = perp(f); let u = uv[0]; let v = uv[1]; if v[2] < -0.5 { v = vmul(v, -1.0); } let ps = []; let c0 = at(o, f, 0.03 * r);
    for k in 0..9 { let a = (-120.0 + 30.0 * k.to_float()) * PI() / 180.0; let dir = vadd(vmul(v, a.cos()), vmul(u, a.sin())); let long = if k % 4 == 0 { 0.56 } else { 0.66 };
        ps.push(sq(`${nm}_mark${k}`, slate(), at(c0, dir, long * r), at(c0, dir, 0.8 * r), 0.045 * r)); }
    ps.push(rod(`${nm}_boss`, brass(), c0, at(c0, f, 0.07 * r), 0.1 * r, 6));
    ps.push(sq(`${nm}_maker`, slate(), vadd(at(c0, v, -0.42 * r), vmul(u, -0.22 * r)), vadd(at(c0, v, -0.42 * r), vmul(u, 0.22 * r)), 0.05 * r));
    ps
}
// an oil cup: brass body, lid, on a short stem
fn oilcup(nm, o, r) { lathe(nm, brass(), o, [0.0, 0.0, 1.0], [[0.0, 0.0], [0.3 * r, 0.0], [0.3 * r, 0.8 * r], [r, 1.0 * r], [r, 2.3 * r], [0.75 * r, 2.5 * r], [0.2 * r, 2.6 * r], [0.2 * r, 2.9 * r], [0.0, 2.9 * r]], 10) }
// a ball scaled by detail_level()
fn orb(nm, m, o, r, sides) {
    let dl = detail_level();
    let rings = if dl >= 2 { 10 } else if dl == 1 { 7 } else { 6 };
    let ss = if dl >= 2 { hi(sides.to_float(), 18.0).to_int() } else if dl == 1 { hi(sides.to_float(), 12.0).to_int() } else { sides };
    let p = [[0.0, -r]]; for i in 1..rings { let a = PI() * (i.to_float() / rings.to_float() - 0.5); p.push([r * a.cos(), r * a.sin()]); } p.push([0.0, r]); lathe(nm, m, o, [0.0, 0.0, 1.0], p, ss)
}
// a plain box by its middle: 12 triangles
fn crate(nm, m, c, sx, sy, sz) { loft(nm, m, [[[[-sx / 2.0, -sy / 2.0], [sx / 2.0, -sy / 2.0], [sx / 2.0, sy / 2.0], [-sx / 2.0, sy / 2.0]], -sz / 2.0], [[[-sx / 2.0, -sy / 2.0], [sx / 2.0, -sy / 2.0], [sx / 2.0, sy / 2.0], [-sx / 2.0, sy / 2.0]], sz / 2.0]]).moved(c) }
// a box with its top edges broken: corner-filleted + beveled at game/hero, lean 28-tri loft at draft/styled
fn cast(nm, m, c, sx, sy, sz, b) {
    if detail_level() >= 1 && b > 1.0 && sx > 3.5 * b && sy > 3.5 * b && sz > 3.5 * b {
        let hw = sx / 2.0; let hd = sy / 2.0;
        let rect = [[-hw, -hd], [hw, -hd], [hw, hd], [-hw, hd]];
        let r = lo(b * 1.35, lo(sx, sy) * 0.16);
        let outline = if r > 1.5 { fillet_poly(rect, r, if detail_level() >= 2 { 3 } else { 2 }) } else { rect };
        let bev = lo(b, lo(lo(sx, sy), sz) * 0.22);
        extrude_beveled(nm, m, outline, sz, bev).moved([c[0], c[1], c[2] - sz / 2.0])
    } else {
        let r = |x, y| [[-x / 2.0, -y / 2.0], [x / 2.0, -y / 2.0], [x / 2.0, y / 2.0], [-x / 2.0, y / 2.0]];
        loft(nm, m, [[r.call(sx, sy), -sz / 2.0], [r.call(sx, sy), sz / 2.0 - b], [r.call(sx - 2.0 * b, sy - 2.0 * b), sz / 2.0]]).moved(c)
    }
}
// a paint by its name; a generator's `paint` field
fn paint(name) {
    switch name { "oxblood" => oxblood(), "bone" => bone(), "brass" => brass(), "steel" => steel(), "iron" => iron(), "copper" => copper(), "bright" => bright(),
        "concrete" => concrete(), "slate" => slate(), "galv" => galv(), "rubber" => rubber(), "cloth" => cloth(), "wood" => wood(), "lagging" => lagging(), _ => throw `paint is one of oxblood, bone, brass, steel, iron, copper, bright, concrete, slate, galv, rubber, cloth, wood, lagging; not ${name}` }
}
// a field or its default; numbers come back as floats
fn opt(s, k, d) { if s.contains(k) && s[k] != () { if type_of(s[k]) == "i64" { s[k].to_float() } else { s[k] } } else { d } }
fn fields(s, allowed) { let bad = []; for k in s.keys() { if !allowed.contains(k) && k != "style" && k != "seed" { bad.push(k); } } if bad.len() > 0 { throw `unknown field(s) ${bad}; the fields are ${allowed}`; } }
// a flat belt round two pulleys in the plane y = y0: a at [x, z] radius ra, b at [x, z] radius rb
fn belt(nm, a, ra, b, rb, y0, r) {
    let pts = []; let dx = b[0] - a[0]; let dz = b[1] - a[1]; let base = dz.atan(dx);
    for i in 0..9 { let t = base + PI() / 2.0 + PI() * i.to_float() / 8.0; pts.push([a[0] + (ra + r / 2.0) * t.cos(), y0, a[1] + (ra + r / 2.0) * t.sin()]); }
    for i in 0..7 { let t = base - PI() / 2.0 + PI() * i.to_float() / 6.0; pts.push([b[0] + (rb + r / 2.0) * t.cos(), y0, b[1] + (rb + r / 2.0) * t.sin()]); }
    loop_tube(nm, rubber(), pts, r, 4)
}
fn dist(a, b) { let x = b[0] - a[0]; let y = b[1] - a[1]; let z = b[2] - a[2]; (x * x + y * y + z * z).sqrt() }
fn unit(v) { let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt(); [v[0] / l, v[1] / l, v[2] / l] }
// --- light fittings (a room has dozens; _conn's are drawn for a close look and cost four times as much)
// a square bar from a to b, side s: 16 triangles where a small box costs 112
fn sq(nm, m, a, b, s) { rod(nm, m, a, b, s * 0.7071, 4).turned(a, vunit(vsub(b, a)), 45.0) }
// a pipe flange with its bolt heads at o, the pipe leaving along -d: face at o
fn flange(nm, m, o, d, rp, k) {
    let ro = rp + 22.0 + 0.35 * rp; let t = 10.0 + 0.12 * rp; let back = [-d[0], -d[1], -d[2]];
    let sides = if detail_level() >= 2 { 24 } else if detail_level() >= 1 { 16 } else { 12 };
    let prof = if detail_level() >= 1 && t >= 6.0 {
        let c = lo(2.5, t * 0.22);
        [[0.0, 0.0], [ro - c, 0.0], [ro, c], [ro, t - c], [ro - c, t], [rp + 6.0, t + 4.0], [rp + 3.0, t + 0.5 * rp + 8.0], [0.0, t + 0.5 * rp + 8.0]]
    } else {
        [[0.0, 0.0], [ro, 0.0], [ro, t], [rp + 6.0, t + 4.0], [rp + 3.0, t + 0.5 * rp + 8.0], [0.0, t + 0.5 * rp + 8.0]]
    };
    let ps = [lathe(nm, m, o, back, prof, sides)];
    ps.append(ring(`${nm}_bolt`, bright(), at(o, back, t), back, (ro + rp) / 2.0 + 2.0, k, 0.3 * (ro - rp) + 8.0, 0.2 * (ro - rp) + 4.0));
    ps
}
fn flange_len(rp) { 10.0 + 0.12 * rp + 0.5 * rp + 8.0 }
// where a pipe or duct of radius r goes through a wall or ceiling: the plate and collar on the room's side. o: on the face, d: into it
fn sleeve(nm, m, o, d, r) {
    let back = [-d[0], -d[1], -d[2]]; let k = if r < 40.0 { 4 } else { 6 };
    let ps = [lathe(nm, m, at(o, d, 2.0), back, [[r + 1.0, 0.0], [r + 46.0, 0.0], [r + 46.0, 6.0], [r + 12.0, 8.0], [r + 12.0, 26.0], [r + 1.0, 26.0]], if r < 40.0 { 12 } else { 16 })];
    ps.append(ring(`${nm}_anchor`, bright(), at(o, back, 4.0), back, r + 30.0, k, 17.0, 7.0));
    ps
}
// a gate valve in a pipe of radius rp. o: its middle, d: along the pipe, w: the way the stem and handwheel look. Takes valve_len(rp).
fn valve_len(rp) { 2.6 * rp + 2.0 * flange_len(rp) + 40.0 }
fn valve(tag, o, d, w, rp, body, trim) { valve_x(tag, o, d, w, rp, body, trim, ()) }
// chain: () for a handwheel, or the height z the chain hangs down to: a chain wheel for a valve out of reach
fn valve_x(tag, o, d, w, rp, body, trim, chain) {
    let h = valve_len(rp) / 2.0; let back = [-d[0], -d[1], -d[2]]; let ps = []; let k = if rp < 40.0 { 4 } else { 8 };
    for q in [[d, "a"], [back, "b"]] { let e = at(o, q[0], h);
        ps.append(flange(`${tag}_${q[1]}1`, body, e, q[0], rp, k)); ps.append(flange(`${tag}_${q[1]}2`, body, e, [-q[0][0], -q[0][1], -q[0][2]], rp, 0)); }
    let l = 2.0 * h - 2.0 * flange_len(rp) + 10.0;
    ps.push(lathe(`${tag}_body`, body, at(o, back, l / 2.0), d, [[0.0, 0.0], [rp + 4.0, 0.0], [1.5 * rp, 0.22 * l], [1.5 * rp, 0.78 * l], [rp + 4.0, l], [0.0, l]], 14));
    ps.push(lathe(`${tag}_bonnet`, body, o, w, [[0.0, 0.0], [1.05 * rp, 0.0], [1.05 * rp, 1.9 * rp], [1.45 * rp, 1.9 * rp], [1.45 * rp, 1.9 * rp + 14.0], [0.7 * rp, 1.9 * rp + 18.0], [0.42 * rp, 3.0 * rp], [0.0, 3.0 * rp]], 12));
    ps.append(ring(`${tag}_bonnet_bolt`, bright(), at(o, w, 1.9 * rp + 14.0), w, 1.22 * rp, k, 0.2 * rp + 8.0, 0.12 * rp + 4.0));
    ps.push(rod(`${tag}_stem`, bright(), at(o, w, 2.9 * rp), at(o, w, 4.7 * rp + 12.0), 0.18 * rp, 10));
    let wc = at(o, w, 4.6 * rp); let uv = perp(w); let R = 2.3 * rp + 20.0; let p = [];
    if chain != () { let u = uv[0]; let R2 = R + 30.0; let zl = chain + 0.0; let q = [];
        for k in 0..9 { let t = PI() * k.to_float() / 8.0; q.push(vadd(wc, vadd(vmul(u, (R2 + 6.0) * t.cos()), [0.0, 0.0, (R2 + 6.0) * t.sin()]))); }
        for k in 0..9 { let t = PI() + PI() * k.to_float() / 8.0; q.push(vadd([wc[0], wc[1], zl + R2 + 6.0], vadd(vmul(u, (R2 + 6.0) * t.cos()), [0.0, 0.0, (R2 + 6.0) * t.sin()]))); }
        ps.push(loop_tube(`${tag}_chain`, steel(), q, 5.0, 4));
        ps.push(lathe(`${tag}_chainwheel`, trim, at(wc, w, -14.0), w, [[R2 - 26.0, 0.0], [R2 + 14.0, 0.0], [R2 + 14.0, 6.0], [R2, 9.0], [R2, 19.0], [R2 + 14.0, 22.0], [R2 + 14.0, 28.0], [R2 - 26.0, 28.0]], 20));
        for g in [-1.0, 1.0] { ps.push(sq(`${tag}_chain_guide${g}`, body, vadd(at(wc, w, -30.0), vmul(u, g * (R2 + 6.0))), vadd(at(wc, w, -30.0), vadd(vmul(u, g * (R2 + 6.0)), [0.0, 0.0, -0.9 * R2])), 14.0)); }
        ps.push(sq(`${tag}_chain_guide_bar`, body, vadd(at(wc, w, -30.0), vmul(u, -R2 - 13.0)), vadd(at(wc, w, -30.0), vmul(u, R2 + 13.0)), 14.0));
        R = R2 - 26.0; }
    let ws = arc_steps(32, R, 360.0);                                    // the rim is as round as the quality level asks
    for q in 0..ws { let t = 2.0 * PI() * q.to_float() / ws.to_float(); p.push(vadd(wc, vadd(vmul(uv[0], R * t.cos()), vmul(uv[1], R * t.sin())))); }
    if chain == () { ps.push(loop_tube(`${tag}_wheel`, trim, p, 0.14 * rp + 4.0, 10)); }
    let sr = R * (PI() / ws.to_float()).cos();
    for q in 0..4 { let t = PI() / 2.0 * q.to_float() + 0.4; ps.push(rod(`${tag}_spoke${q}`, trim, wc, vadd(wc, vadd(vmul(uv[0], sr * t.cos()), vmul(uv[1], sr * t.sin()))), 0.09 * rp + 2.5, 4)); }
    ps.push(rod(`${tag}_wheel_hub`, trim, at(wc, w, -0.16 * rp - 5.0), at(wc, w, 0.16 * rp + 5.0), 0.34 * rp + 4.0, 10));
    ps
}

// Revolved or swept curved C-profile weld bead (`width_mm` wide, `height_mm` proud).
// `pts_or_ring` can be:
// - Map `#{ o: [x,y,z], axis: [dx,dy,dz], r: radius }` for a revolved cylindrical girth weld
// - Array of `[x,y,z]` points (if first and last points coincide within 0.5 mm, sweeps a closed ring).
fn weld_bead(nm, m, pts_or_ring, width_mm, height_mm) {
    let w = hi(3.0, width_mm);
    let h = hi(1.0, height_mm);
    let hw = w * 0.5;
    if type_of(pts_or_ring) == "map" {
        let o = pts_or_ring.o;
        let ax = unit(pts_or_ring.axis);
        let r = pts_or_ring.r;
        let sides = if detail_level() >= 2 { 32 } else if detail_level() == 1 { 20 } else { 14 };
        let embed = lo(1.6, h * 0.75);
        let prof = [
            [r - embed, -hw],
            [r + h * 0.45, -hw * 0.88],
            [r + h * 0.92, -hw * 0.42],
            [r + h, 0.0],
            [r + h * 0.92, hw * 0.42],
            [r + h * 0.45, hw * 0.88],
            [r - embed, hw]
        ];
        return lathe(nm, m, o, ax, prof, sides);
    }
    let pts = pts_or_ring;
    if pts.len() < 2 { throw `weld_bead ${nm}: needs at least 2 points or #{o, axis, r}`; }
    let closed = pts.len() >= 4 && dist(pts[0], pts[pts.len() - 1]) < 0.5;
    let path = if closed { pts.extract(0, pts.len() - 1) } else { pts };
    let sec = [
        [-h, -hw * 0.38],
        [-h * 0.45, -hw * 0.88],
        [0.0, -hw],
        [h * 0.45, -hw * 0.88],
        [h, -hw * 0.38],
        [h, hw * 0.38],
        [h * 0.45, hw * 0.88],
        [0.0, hw],
        [-h * 0.45, hw * 0.88],
        [-h, hw * 0.38]
    ];
    profile_sweep(nm, m, sec, path, closed)
}

fn weld_bead_ring(nm, m, pts, width_mm, height_mm) {
    if pts.len() < 3 { throw `weld_bead_ring ${nm}: needs at least 3 points`; }
    let w = hi(3.0, width_mm);
    let h = hi(1.0, height_mm);
    let hw = w * 0.5;
    let sec = [
        [-h, -hw * 0.38],
        [-h * 0.45, -hw * 0.88],
        [0.0, -hw],
        [h * 0.45, -hw * 0.88],
        [h, -hw * 0.38],
        [h, hw * 0.38],
        [h * 0.45, hw * 0.88],
        [0.0, hw],
        [-h * 0.45, hw * 0.88],
        [-h, hw * 0.38]
    ];
    profile_sweep(nm, m, sec, pts, true)
}
