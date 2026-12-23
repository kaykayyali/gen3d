// PROTOTYPE. A flanged isolating valve: rising-stem gate, lever ball or butterfly. The brief is valve.md.
// Flow along x through the origin, stem up; ports a (-x) and b (+x) on the flange faces.
import "_lib" as lib;
import "_conn" as c;
import "_mach" as k;

fn help() {
    #{ makes: "PROTOTYPE: a flanged valve DN25 to DN200 (EN 1092-1 PN16): a rising-stem gate valve with bonnet, gland, yoke, threaded stem and handwheel; a two-piece ball valve with lever; or a double-flanged butterfly valve; gear operator on quarter-turn valves from DN150",
       units: "mm; flow along x through the origin, the stem up (+z), the operator's side is -y",
       fields: #{ dn: "nominal size: 25, 40, 50, 80, 100, 150, 200 (needed)", style: "gate (default), ball or butterfly", open: "0 shut to 1 open; default 1: a gate's stem stands up by one DN, a lever lies along the pipe",
                  seed: "picks the palette", colors: "role -> [r, g, b] for body, base, hardware, accent (the handwheel or grip)" },
       places: #{},
       example: #{ dn: 100, style: "gate" } }
}
// by DN: handwheel, centre to handwheel (shut), stem, bonnet bolts n and M
fn gate_row(dn) {
    let t = #{ "25": [120.0, 205.0, 14.0, 4, 10.0], "40": [140.0, 255.0, 16.0, 4, 12.0], "50": [160.0, 295.0, 18.0, 4, 12.0], "80": [200.0, 375.0, 22.0, 6, 12.0],
               "100": [250.0, 445.0, 24.0, 6, 16.0], "150": [320.0, 585.0, 28.0, 8, 16.0], "200": [400.0, 735.0, 32.0, 8, 16.0] };
    t[c::key(dn)]
}
fn short_ff(dn) { #{ "25": 100.0, "40": 106.0, "50": 108.0, "80": 114.0, "100": 127.0, "150": 140.0, "200": 152.0 }[c::key(dn)] }
// a spoked handwheel about the axis d at o: rim, spokes, hub, nut
fn handwheel(tag, o, d, W, spokes, bore, mt) {
    let uv = c::perp(d); let ps = []; let pts = []; let rr = W / 2.0; let tr = 0.03 * W + 4.0; let circle8 = k::circle(0.7 * tr, 8);
    let np = if W < 220.0 { 20 } else { 24 };
    for i in 0..np { let a = 2.0 * PI() * i.to_float() / np.to_float(); pts.push(vadd(o, vadd(vmul(uv[0], rr * a.cos()), vmul(uv[1], rr * a.sin())))); }
    ps.push(loop_tube(`${tag}_rim`, mt.accent, pts, tr));
    for i in 0..spokes { let a = 2.0 * PI() * (i.to_float() + 0.25) / spokes.to_float(); let e = vadd(vmul(uv[0], a.cos()), vmul(uv[1], a.sin())); ps.push(c::aim(loft(`${tag}_spoke${i}`, mt.accent, [[circle8, 0.0], [circle8, rr - 1.0]]), o, e)); }
    ps.push(lathe(`${tag}_hub`, mt.accent, o, d, [[0.0, -0.045 * W - 6.0], [bore + 0.035 * W + 5.0, -0.045 * W - 6.0], [bore + 0.035 * W + 5.0, 0.03 * W + 4.0], [0.0, 0.03 * W + 4.0]]));
    ps
}
// a worm gear operator on a quarter-turn valve: box on the pad at `top`, input shaft and handwheel to the front
fn gearbox(tag, top, size, mt) {
    let g = 70.0 + 0.45 * size; let ps = [slab(`${tag}_gearbox`, mt.body, g, g, 0.62 * g, 8.0, 3.0).moved(top)];
    ps.push(lathe(`${tag}_gear_cover`, mt.body, [top[0], top[1], top[2] + 0.62 * g - 1.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [0.42 * g, 0.0], [0.42 * g, 6.0], [0.12 * g, 9.0], [0.0, 9.0]]));
    ps.push(k::block(`${tag}_pointer`, mt.accent, [top[0] - 0.3 * g, top[1] - 4.0, top[2] + 0.62 * g + 7.0], [top[0] + 0.3 * g, top[1] + 4.0, top[2] + 0.62 * g + 11.0], 2.0, 0.0));
    let sx = top[0] + 0.24 * g; let sz = top[2] + 0.3 * g; let W = 120.0 + 0.6 * size;
    ps.push(lathe(`${tag}_gear_boss`, mt.body, [sx, top[1] - g / 2.0 + 2.0, sz], [0.0, -1.0, 0.0], [[0.0, 0.0], [0.16 * g, 0.0], [0.13 * g, 0.2 * g], [0.0, 0.2 * g]]));
    ps.push(rod(`${tag}_gear_shaft`, mt.shaft, [sx, top[1] - g / 2.0, sz], [sx, top[1] - g / 2.0 - 0.75 * g, sz], 8.0));
    ps.append(handwheel(`${tag}_wheel`, [sx, top[1] - g / 2.0 - 0.7 * g, sz], [0.0, -1.0, 0.0], W, 3, 8.0, mt));
    ps
}
// a lever on the stem at `top`, lying along the level direction d: bar, grip, nut
fn lever(tag, top, d, L, mt) {
    let t = [-d[1], d[0], 0.0]; let ps = []; let w = 13.0;
    let bar = |n, m, a, b, hw, z0, z1| { let o = []; for q in [[a, -hw], [b, -hw], [b, hw], [a, hw]] { o.push([top[0] + d[0] * q[0] + t[0] * q[1], top[1] + d[1] * q[0] + t[1] * q[1]]); } loft(n, m, [[o, top[2] + z0], [o, top[2] + z1]]) };
    ps.push(bar.call(`${tag}_lever`, mt.hw, -22.0, 0.56 * L, w, 0.0, 6.0));
    ps.push(bar.call(`${tag}_grip`, mt.accent, 0.5 * L, L, w + 3.0, -3.0, 9.0));
    ps.push(c::hexnut(`${tag}_nut`, mt.hw, [top[0], top[1], top[2] + 5.5], [0.0, 0.0, 1.0], 19.0, 0.0, 9.0));
    ps
}

fn make(s) {
    lib::only(s, ["dn", "style", "open", "seed", "colors"]);
    let dn = lib::need(s, "dn"); let f = k::cast(dn);                        // refuses a DN that is not in the table
    let style = lib::one_of("style", lib::or(s, "style", "gate"), ["gate", "ball", "butterfly"]);
    let open = lib::within("open", lib::or(s, "open", 1.0), 0.0, 1.0);
    let mt = k::mats("Valve", k::colors(lib::or(s, "seed", 1.0), lib::or(s, "colors", ())));
    let m = model(); let X = [1.0, 0.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let od = f.od; let fl = c::flange_len(f);
    let ff = if style == "butterfly" { short_ff(dn) } else { f.ff };
    let body = [];
    for e in [-1.0, 1.0] { let o = [e * ff / 2.0, 0.0, 0.0]; let d = [e, 0.0, 0.0];
        body.push(k::holed(c::flange_own(if e < 0.0 { "a_flange" } else { "b_flange" }, mt.body, o, d, f), o, d, f));
        m.port(if e < 0.0 { "a" } else { "b" }, o, d, #{ kind: "flange", size: dn });
    }
    let run = ff / 2.0 - fl + 3.0; let high = 0.0; let reach = 0.0;
    if style == "gate" {
        let row = gate_row(dn); let W = row[0]; let Hc = row[1]; let sd = row[2]; let nb = row[3]; let bm = row[4];
        body.push(lathe("run", mt.body, [0.0, 0.0, 0.0], X, [[0.0, -run], [0.6 * od, -run], [0.6 * od, run], [0.0, run]]));
        // the chest the wedge lifts into, up to the body's flange; the bonnet with its own flange on top
        let wx = k::lo(0.5 * ff, ff - 2.0 * f.C - 30.0); let wy = 1.42 * od + 8.0; let rc = 0.22 * wx; let zf = 0.78 * od + 18.0; let tf = 0.55 * f.C + 3.0; let lip = 1.9 * bm + 6.0;
        let rr = |kx, ky| k::rrect(kx * wx, ky * wy, k::lo(kx * wx, ky * wy) * 0.3, 4);
        body.push(loft("chest", mt.body, [[rr.call(0.45, 0.5), -0.74 * od - 4.0], [rr.call(0.8, 0.86), -0.62 * od], [rr.call(1.0, 1.0), -0.36 * od], [rr.call(1.0, 1.0), zf - tf + 1.0]]));
        let fo = k::rrect(wx + 2.0 * lip, wy + 2.0 * lip, 0.8 * lip, 4);
        body.push(loft("body_flange", mt.body, [[fo, zf - tf], [fo, zf]]));
        m.add(join(body));
        let z1 = zf + 1.5 + tf; let rs = 0.62 * sd + 9.0; let z2 = z1 + 0.5 * od + 14.0; let z3 = z2 + 0.3 * od + 16.0;
        let bon = [loft("bonnet_flange", mt.body, [[fo, zf + 1.5], [fo, z1]])];
        bon.push(loft("bonnet", mt.body, [[rr.call(1.0, 1.0), z1 - 1.0], [rr.call(0.92, 0.9), z1 + 0.3 * (z2 - z1)], [k::rrect(2.3 * rs, 2.3 * rs, 1.14 * rs, 4), z2]]));
        bon.push(lathe("stuffing_box", mt.body, [0.0, 0.0, z2 - 2.0], Z, [[0.0, 0.0], [rs, 0.0], [rs, z3 - z2 - 2.0], [rs + 3.0, z3 - z2 + 2.0], [0.0, z3 - z2 + 2.0]]));
        // bolts through both flanges, spread along the two long sides (and the short ones from 6)
        let bp = []; let ex = wx / 2.0 + lip / 2.0; let ey = wy / 2.0 + lip / 2.0;
        if nb == 4 { bp = [[ex, ey], [-ex, ey], [-ex, -ey], [ex, -ey]]; } else if nb == 6 { bp = [[ex, ey], [-ex, ey], [-ex, -ey], [ex, -ey], [ex, 0.0], [-ex, 0.0]]; }
        else { bp = [[ex, ey], [-ex, ey], [-ex, -ey], [ex, -ey], [ex, 0.3 * ey], [-ex, 0.3 * ey], [ex, -0.3 * ey], [-ex, -0.3 * ey]]; }
        let i = 0;
        for p in bp { m.add(c::hexnut(`bonnet_bolt${i}`, mt.hw, [p[0], p[1], z1 - 0.5], Z, k::af(bm), 0.0, 0.64 * bm)); 
            i += 1; }
        // gland: follower and an oval flange on two studs
        let gz = z3 + 12.0; let gx = rs + 13.0;
        m.add(lathe("gland", mt.brass, [0.0, 0.0, z3], Z, [[0.0, 0.0], [0.72 * rs, 0.0], [0.72 * rs, 12.0], [0.0, 12.0]]));
        m.add(loft("gland_flange", mt.hw, [[k::rrect(2.0 * gx + 22.0, 26.0, 12.5, 4), gz], [k::rrect(2.0 * gx + 22.0, 26.0, 12.5, 4), gz + 8.0]]));
        for e in [-1.0, 1.0] { m.add(rod(`gland_stud${if e < 0.0 { 0 } else { 1 }}`, mt.hw, [e * gx, 0.0, z3 - 14.0], [e * gx, 0.0, gz + 20.0], 4.0)); m.add(c::hexnut(`gland_nut${if e < 0.0 { 0 } else { 1 }}`, mt.hw, [e * gx, 0.0, gz + 7.5], Z, 13.0, 0.0, 7.0));
            bon.push(lathe(`gland_lug${if e < 0.0 { 0 } else { 1 }}`, mt.body, [e * gx, 0.0, z3 - 16.0], Z, [[0.0, 0.0], [9.0, 0.0], [9.0, 14.0], [0.0, 14.0]])); }
        // yoke: two arms from the bonnet's shoulders to the bush under the handwheel
        let zw = Hc; let zy = zw - 0.045 * W - 12.0; let ya = k::hi(0.36 * wy, rs + 20.0); let ar = 0.07 * od + 6.0;
        for e in [-1.0, 1.0] { bon.push(tube(`yoke_arm${if e < 0.0 { 0 } else { 1 }}`, mt.body, [[0.0, e * 0.36 * wy, z1 + 0.25 * (z2 - z1)], [0.0, e * ya, z3 + 4.0], [0.0, e * ya, zy - 6.0]], ar)); }
        bon.push(k::block("yoke_bridge", mt.body, [-ar - 2.0, -ya - ar, zy - 16.0], [ar + 2.0, ya + ar, zy], 3.0, 1.5));
        bon.push(lathe("yoke_bush", mt.body, [0.0, 0.0, zy - 22.0], Z, [[0.0, 0.0], [0.75 * sd + 9.0, 0.0], [0.75 * sd + 9.0, 26.0], [0.0, 26.0]]));
        m.add(join(bon));
        m.add(lathe("yoke_nut", mt.brass, [0.0, 0.0, zy + 3.0], Z, [[0.0, 0.0], [0.7 * sd + 4.0, 0.0], [0.7 * sd + 4.0, 5.0], [0.0, 5.0]]));
        m.add(handwheel("wheel", [0.0, 0.0, zw], Z, W, if dn <= 50.0 { 3 } else { 5 }, sd / 2.0, mt));
        m.add(c::hexnut("wheel_nut", mt.hw, [0.0, 0.0, zw + 0.03 * W + 3.5], Z, k::af(sd * 0.7), 0.0, 0.5 * sd));
        // the stem: plain through the gland, threaded above; it rises by one DN when open
        let top = zw + 0.03 * W + 14.0 + 0.5 * sd + open * dn; let t0 = z3 + 30.0; let n = ((top - t0 - 4.0) / (6.0 + 0.12 * sd)).to_int(); let pitch = (top - t0 - 4.0) / n.to_float();
        m.add(rod("stem", mt.shaft, [0.0, 0.0, z2], [0.0, 0.0, t0 + 1.0], sd / 2.0));
        let th = [[k::circle(sd / 2.0, 8), t0]];                            // a trapezoidal thread drawn as rings, eight sides
        for i in 0..n { let z = t0 + pitch * i.to_float(); th.push([k::circle(sd / 2.0 - 0.06 * sd - 0.6, 8), z + 0.5 * pitch]); th.push([k::circle(sd / 2.0, 8), z + pitch]); }
        th.push([k::circle(sd / 2.0 - 2.0, 8), top]);
        m.add(loft("stem_thread", mt.shaft, th));
        high = top; reach = W / 2.0 + 0.03 * W + 4.0;
        m.report("handwheel", W);
    } else {
        let quarter = if open >= 0.5 { X } else { [0.0, -1.0, 0.0] }; let zp = 0.0; let L = if dn <= 50.0 { 130.0 + 2.0 * dn } else { 110.0 + 2.9 * dn };
        if style == "ball" {
            // the belly round the ball, the bolted joint of the two body halves, the mounting pad
            let rb = 0.86 * od + 6.0; let o = [[0.0, -run], [0.6 * od, -run]]; let n = 12; let xj = 0.5 * (rb * 0.55 + run);
            let x0 = k::lo(run - 4.0, (rb * rb - 0.36 * od * od).sqrt());
            for i in 0..(n + 1) { let x = -x0 + 2.0 * x0 * i.to_float() / n.to_float(); o.push([k::hi(0.6 * od, (rb * rb - x * x).sqrt()), x]); }
            o.push([0.6 * od, run]); o.push([0.0, run]);
            body.push(lathe("belly", mt.body, [0.0, 0.0, 0.0], X, o));
            let rj = rb + 0.9 * 12.0 + 8.0; let xk = k::lo(0.42 * rb, run - 22.0);
            body.push(lathe("body_joint", mt.body, [xk, 0.0, 0.0], X, [[0.0, 0.0], [rj, 0.0], [rj, 11.0], [0.0, 11.0]]));
            body.push(lathe("cap_joint", mt.body, [xk + 12.5, 0.0, 0.0], X, [[0.0, 0.0], [rj, 0.0], [rj, 11.0], [0.0, 11.0]]));
            let nj = if dn <= 50.0 { 4 } else if dn <= 100.0 { 6 } else { 8 };
            m.add(k::bolt_ring("joint_nut", mt.hw, [xk + 23.5, 0.0, 0.0], X, 2.0 * rb + 22.0, nj, 12.0, true, 0.5));
            m.add(k::bolt_ring("joint_head", mt.hw, [xk, 0.0, 0.0], [-1.0, 0.0, 0.0], 2.0 * rb + 22.0, nj, 12.0, false, 0.5));
            zp = rb + 14.0;
            body.push(lathe("pad", mt.body, [0.0, 0.0, rb - 8.0], Z, [[0.0, 0.0], [0.3 * od + 14.0, 0.0], [0.3 * od + 14.0, 14.0], [0.3 * od + 20.0, 14.0], [0.3 * od + 20.0, 22.0], [0.0, 22.0]]));
        } else {
            // a body barely longer than its flanges, the neck up to the pad
            let rb = 0.62 * od + 6.0; zp = f.D / 2.0 + 0.2 * dn + 45.0;
            body.push(lathe("ring", mt.body, [0.0, 0.0, 0.0], X, [[0.0, -run], [rb, -run], [rb, run], [0.0, run]]));
            let nw = k::lo(0.6 * ff, 0.3 * od + 30.0);
            body.push(loft("neck", mt.body, [[k::rrect(nw, 1.3 * nw, 0.3 * nw, 4), 0.5 * rb], [k::rrect(nw, 1.3 * nw, 0.3 * nw, 4), zp - 10.0]]));
            body.push(loft("pad", mt.body, [[k::rrect(nw + 34.0, 1.3 * nw + 34.0, 8.0, 4), zp - 10.0], [k::rrect(nw + 34.0, 1.3 * nw + 34.0, 8.0, 4), zp]]));
            body.push(lathe("shaft_boss", mt.body, [0.0, 0.0, -0.5 * rb], [0.0, 0.0, -1.0], [[0.0, 0.0], [0.5 * nw, 0.0], [0.5 * nw, 0.5 * rb + 0.16 * od + 8.0], [0.0, 0.5 * rb + 0.16 * od + 8.0]]));
        }
        m.add(join(body));
        if dn >= 150.0 { m.add(gearbox("gear", [0.0, 0.0, zp], dn, mt)); high = zp + 0.62 * (70.0 + 0.45 * dn) + 12.0; reach = 0.0; }
        else {
            m.add(rod("stem", mt.shaft, [0.0, 0.0, zp - 4.0], [0.0, 0.0, zp + 24.0], 0.07 * dn + 6.0));
            if style == "butterfly" {
                // the notch plate the lever's trigger locks in
                let pl = []; for i in 0..13 { let a = k::rad(-97.5 + 195.0 * i.to_float() / 12.0); pl.push([62.0 * a.cos(), 62.0 * a.sin()]); }
                m.add(loft("notch_plate", mt.hw, [[pl, zp + 1.0], [pl, zp + 5.0]]).turned([0.0, 0.0, 0.0], Z, -45.0));
                for i in 0..7 { let a = k::rad(-90.0 + 15.0 * i.to_float()); m.add(rod(`notch${i}`, mt.dark, [56.0 * a.cos(), 56.0 * a.sin(), zp + 4.0], [56.0 * a.cos(), 56.0 * a.sin(), zp + 5.6], 2.6)); }
            } else {
                m.add(lathe("stop_plate", mt.hw, [0.0, 0.0, zp + 1.0], Z, [[0.0, 0.0], [0.3 * od + 18.0, 0.0], [0.3 * od + 18.0, 4.0], [0.0, 4.0]]));
                m.add(rod("stop_pin", mt.hw, [0.3 * od + 10.0, 0.3 * od + 10.0, zp - 2.0], [0.3 * od + 10.0, 0.3 * od + 10.0, zp + 16.0], 4.0));
            }
            m.add(lever("lever", [0.0, 0.0, zp + 14.0], quarter, L, mt));
            high = zp + 30.0; reach = L;
            m.report("lever", L);
        }
    }
    m.report("face_to_face", ff); m.report("height", high); m.report("style", style);
    m
}
