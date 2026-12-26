// A closed chain or belt round two or more wheels (sprockets, pulleys) that lie in one plane: straight runs along the
// outer tangents and an arc round every wheel on the outside of the group. A chain is roller pins a pitch apart joined
// by plates, in turn inner and outer; a belt is one closed band (or a round cord). The wheels themselves are not made.
import "_lib" as lib;

fn help() {
    #{
        role: "sub_assembly", makes: "a closed roller chain or drive belt wrapped round two or more sprockets or pulleys in one plane (the wheels are not made)",
        units: "mm, in the item's own space; the loop lies in the plane of the wheel centres",
        fields: #{
            wheels: "[{at: [x, y, z], radius}] 2 to 12 wheels, all in one plane (needed); radius is where a chain's pins or a belt's inside face run",
            style: "chain or belt; default chain",
            width: "along the axles, 2 to 200; default 8 for a chain, 20 for a belt",
            pitch: "chain: pin to pin, default 12.7; the loop gets a whole even number of links, so the pitch used (reported) differs a little",
            thickness: "belt: default a quarter of the width; the same as the width makes a round cord",
            axis: "[x, y, z] direction of the axles; only needed when all wheels are in one line: default level and square to that line"
        },
        places: #{ wheel: "site wheel_<i> at each wheel's centre, facing along the axles" },
        moves: "every link turns on its pins, so the links stay parts of their own and are not merged into one skin",
        example: #{ wheels: [#{ at: [0, 0, 0], radius: 90 }, #{ at: [0, 420, 30], radius: 35 }], style: "chain", width: 8 }
    }
}

// An angle brought into 0 .. 2 pi; a hair under a full turn is no turn.
fn turn(x) {
    let t = x % (2.0 * PI());
    if t < 0.0 { t += 2.0 * PI(); }
    if t > 2.0 * PI() - 1e-7 { 0.0 } else { t }
}
// Round the outside of circles [x, y, r], anticlockwise from the lowest: each visit is [wheel, heading in, heading out].
fn wrap(c) {
    let s = 0;
    for i in 0..c.len() { if c[i][1] - c[i][2] < c[s][1] - c[s][2] { s = i; } }
    let out = [];
    let i = s; let phi = 0.0;
    for guard in 0..4 * c.len() + 4 {
        // back at the start the loop may close; any wheel reached by a smaller turn comes first
        let best = -1; let bt = if i == s && out.len() > 0 { turn(-phi) } else { 7.0 }; let bd = 0.0;
        for j in 0..c.len() {
            if j == i { continue; }
            let dx = c[j][0] - c[i][0]; let dy = c[j][1] - c[i][1];
            let l = (dx * dx + dy * dy).sqrt();
            let t = turn(atan(dy, dx) - ((c[i][2] - c[j][2]) / l).acos() + PI() / 2.0 - phi);
            if t < bt - 1e-9 || (best >= 0 && t < bt + 1e-9 && l > bd) { best = j; bt = t; bd = l; }
        }
        if best < 0 { out[0][1] = phi; return out; }
        out.push([i, phi, phi + bt]);
        phi += bt; i = best;
    }
    throw "generator fault in chain_loop.rhai, please report: the wrap did not close";
}
// The closed path at `off` outside the wheels, as 2D points; it starts where the first arc starts.
fn outline(c, vis, off) {
    let pts = [];
    for v in vis {
        let w = c[v[0]]; let sw = turn(v[2] - v[1]);
        let k = lib::hi(1.0, (sw / 0.1).ceiling()).to_int();
        for q in 0..=k {
            let a = v[1] - PI() / 2.0 + sw * q / k;
            pts.push([w[0] + (w[2] + off) * a.cos(), w[1] + (w[2] + off) * a.sin()]);
            if sw < 1e-6 { break; }
        }
    }
    pts
}
// A part made flat (x, y, up z) stood in the loop's plane: x to u, z to n, its origin to o.
fn stand(p, f) {
    let x = [1.0, 0.0, 0.0]; let o = [0.0, 0.0, 0.0];
    let ax = vcross([0.0, 0.0, 1.0], f.n);
    let d = atan(vlen(ax), f.n[2]) * 180.0 / PI();
    if vlen(ax) < 1e-9 { ax = x; }
    let q = p.turned(o, ax, d);
    x = turn_point(x, o, ax, d);
    q.turned(o, f.n, atan(vdot(vcross(x, f.u), f.n), vdot(x, f.u)) * 180.0 / PI()).moved(f.o)
}
fn p3(f, p) { vadd(f.o, vadd(vmul(f.u, p[0]), vmul(f.v, p[1]))) }

fn make(s) {
    lib::only(s, ["wheels", "style", "width", "pitch", "thickness", "axis"]);
    let ws = lib::need(s, "wheels");
    if type_of(ws) != "array" || ws.len() < 2 || ws.len() > 12 { throw "wheels is a list of 2 to 12 {at: [x, y, z], radius}"; }
    let style = lib::one_of("style", lib::or(s, "style", "chain"), ["chain", "belt"]);
    let chain = style == "chain";
    let w = lib::within("width", lib::or(s, "width", if chain { 8.0 } else { 20.0 }), 2.0, 200.0);
    let pitch = lib::within("pitch", lib::or(s, "pitch", 12.7), 4.0, 100.0);
    let th = if chain { 0.0 } else { lib::within("thickness", lib::or(s, "thickness", lib::hi(1.0, 0.25 * w)), 1.0, w) };
    if chain && s.contains("thickness") { throw "thickness is for a belt; a chain takes width and pitch"; }
    if !chain && s.contains("pitch") { throw "pitch is for a chain; a belt takes width and thickness"; }
    let bad = [];
    for i in 0..ws.len() {
        let q = ws[i];
        if type_of(q) != "map" || !q.contains("at") || !q.contains("radius") || type_of(q.at) != "array" || q.at.len() != 3 { throw `wheel ${i} must be {at: [x, y, z], radius}`; }
        let least = if chain { pitch } else { 2.0 * th };
        if lib::within(`wheel ${i} radius`, q.radius, 1.0, 5000.0) < least { bad.push(`wheel ${i} radius ${q.radius} is too small for this ${style}: use ${least} or more (a chain's pitch, twice a belt's thickness), or a finer ${if chain { "pitch" } else { "thickness" }}`); }
    }
    // the plane: square to the axis given, else through three wheels not in a line, else level and square to the line
    let o = ws[0].at;
    let n = [0.0, 0.0, 0.0]; let u = [0.0, 0.0, 0.0];
    for q in ws { let d = vsub(q.at, o); if vlen(d) > vlen(u) { u = d; } }
    if vlen(u) < 1e-6 { throw "all the wheels are at the same point: move them apart"; }
    for q in ws { let x = vcross(u, vsub(q.at, o)); if vlen(x) > vlen(n) { n = x; } }
    if s.contains("axis") {
        if type_of(s.axis) != "array" || s.axis.len() != 3 || vlen(s.axis) < 1e-6 { throw "axis is [x, y, z], not all 0"; }
        n = s.axis;
    } else if vlen(n) < 1e-3 * vlen(u) * vlen(u) {
        n = vcross([0.0, 0.0, 1.0], u);
        if vlen(n) < 1e-6 * vlen(u) { n = [1.0, 0.0, 0.0]; }
    }
    n = vunit(n);
    u = vunit(vsub(u, vmul(n, vdot(u, n))));
    let f = #{ o: o, n: n, u: u, v: vcross(n, u) };
    let c = [];
    for i in 0..ws.len() {
        let d = vsub(ws[i].at, o);
        let out = vdot(d, n);
        if out.abs() > 0.5 { bad.push(`wheel ${i} is ${lib::round1(out.abs())} out of the plane of the others: a loop runs in one plane, so move it by that along [${lib::round1(n[0])}, ${lib::round1(n[1])}, ${lib::round1(n[2])}]${if s.contains("axis") { " or change axis" } else { "" }}`); }
        c.push([vdot(d, f.u), vdot(d, f.v), ws[i].radius]);
        for j in 0..i {
            let l = ((c[i][0] - c[j][0]) ** 2 + (c[i][1] - c[j][1]) ** 2).sqrt();
            if l < c[i][2] + c[j][2] { bad.push(`wheels ${j} and ${i} overlap: their centres are ${lib::round1(l)} apart and their radii add up to ${lib::round1(c[i][2] + c[j][2])}; move them apart or make them smaller`); }
        }
    }
    if bad.len() > 0 { throw bad; }

    let vis = wrap(c);
    let mid = outline(c, vis, if chain { 0.0 } else { th / 2.0 });
    let k = mid.len();
    let total = 0.0;
    for i in 0..k { total += vlen(vsub(p3(f, mid[(i + 1) % k]), p3(f, mid[i]))); }
    let m = model();
    let touched = []; let wraps = #{};
    for v in vis { touched.push(v[0]); wraps[`wheel_${v[0]}`] = (lib::or(wraps, `wheel_${v[0]}`, 0.0) + turn(v[2] - v[1]) * 180.0 / PI()).round(); }
    if !chain {
        let rubber = mat("M_Belt", [0.04, 0.04, 0.04], 0.0, 0.85);
        if th > 0.99 * w {
            // a round cord: one tube that starts and ends half way along the last straight, so no bend meets its ends
            let line = [vmul(vadd(p3(f, mid[k - 1]), p3(f, mid[0])), 0.5)];
            for p in mid { line.push(p3(f, p)); }
            line.push(line[0]);
            m.add(tube("belt", rubber, line, w / 2.0));
        } else {
            // a flat band: the outside outline as a solid, the inside one cut out of it
            let outer = loft("belt", rubber, [[outline(c, vis, th), -w / 2.0], [outline(c, vis, th), w / 2.0]]);
            let inner = loft("belt", rubber, [[outline(c, vis, 0.0), -w], [outline(c, vis, 0.0), w]]);
            m.add(stand(cut(outer, [inner]), f).named("belt"));
        }
    } else {
        // links: a whole even number, so inner and outer plates alternate all the way round
        let links = (2.0 * lib::hi(2.0, (total / pitch / 2.0).round())).to_int();
        if links > 240 { throw `the loop is ${total.round()} long, ${links} links of pitch ${pitch}; 240 is the most: use a pitch of ${lib::round1(total / 240.0 + 0.05)} or more, or bring the wheels closer`; }
        let p = total / links;
        let steel = mat("M_Chain", [0.45, 0.46, 0.48], 1.0, 0.4);
        let tp = 0.13 * w; let wi = w - 4.0 * tp; let out = 0.5 * tp;
        // pins every pitch along the path
        let pins = []; let run = 0.0; let next = 0.0;
        for i in 0..k {
            let a = p3(f, mid[i]); let b = p3(f, mid[(i + 1) % k]); let l = vlen(vsub(b, a));
            while pins.len() < links && next <= run + l { pins.push(vadd(a, vmul(vsub(b, a), (next - run) / l))); next += p; }
            run += l;
        }
        for i in 0..links {
            let a = pins[i]; let b = pins[(i + 1) % links];
            let fl = #{ o: vmul(vadd(a, b), 0.5), n: n, u: vunit(vsub(b, a)) };
            let z = if i % 2 == 0 { wi / 2.0 } else { w / 2.0 - tp };
            let plate = slab(`plate_${i}`, steel, vlen(vsub(b, a)) + 0.8 * p, 0.66 * p, tp, 0.22 * p, 0.0);
            m.add(stand(plate.moved([0.0, 0.0, z]), fl).named(`plate_${i}a`));
            m.add(stand(plate.moved([0.0, 0.0, -z - tp]), fl).named(`plate_${i}b`));
            m.add(lathe(`roller_${i}`, steel, vsub(a, vmul(n, w / 2.0 + out)), n, [[0.0, 0.0], [0.15 * p, 0.0], [0.15 * p, out + 2.0 * tp], [0.3 * p, out + 2.0 * tp],
                [0.3 * p, out + 2.0 * tp + wi], [0.15 * p, out + 2.0 * tp + wi], [0.15 * p, w + 2.0 * out], [0.0, w + 2.0 * out]]));
        }
        m.report("links", links);
        m.report("pitch_used_mm", (p * 1000.0).round() / 1000.0);
    }
    m.report("path_length_mm", lib::round1(total));
    m.report("wrap_degrees", wraps);
    let idle = [];
    for i in 0..ws.len() {
        m.site(`wheel_${i}`, n, ws[i].at, [2.0 * ws[i].radius, 2.0 * ws[i].radius]);
        if !touched.contains(i) { idle.push(i); }
    }
    if idle.len() > 0 { m.report("wheels_not_touched", idle); }
    m.report("axis", n);
    m
}
