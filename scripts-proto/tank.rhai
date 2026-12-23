// PROTOTYPE. An upright welded pressure tank: rolled shell, pressed heads, legs or a skirt, inspection opening, nozzles,
// safety valve, gauges, lifting lugs, name plate. The brief is tank.md. The box picks the diameter; hardware is never scaled.
import "_proto" as pr;
import "_lib" as lib;
import "_conn" as c;
import "_mach" as k;

fn help() {
    #{ makes: "PROTOTYPE: an upright pressure tank that fits a box: shell 400 to 1000 mm with torispherical, elliptical or hemispherical heads, weld seams, pipe legs, angle legs or a skirt, a handhole or a manway with davit, flanged nozzles, drain through an elbow, safety valve, pressure and level gauge, lifting lugs, name plate",
       units: "mm; floor z = 0; the front (opening, gauges, name plate) is -y, the nozzles point to the sides, the back (+y) stays clear",
       fits: #{ kind: "machine", min: [700, 600, 1200], max: [1300, 1300, 2400], clear: 700, styles: ["industrial"], ports: ["in", "out", "drain", "relief"] },
       fields: #{ box: "[width, depth, height]: the tank is the biggest diameter that fits and may use less", style: "industrial", seed: "another number, another tank",
                  diameter: "400, 500, 600, 800 or 1000 instead of by the box", heads: "torispherical, elliptical or hemispherical", support: "legs, angles or skirt",
                  inlet: "side or top (top from 600)", level_gauge: "true or false", colors: "role -> [r, g, b] for body, base, hardware, accent" },
       example: #{ box: [900, 900, 1900], seed: 2 } }
}
// a pressed head from the axis out to the tangent line: [[radius, depth below the tangent line]], deepest first
fn head(R, kind) {
    let o = [];
    if kind == "torispherical" {
        let Rc = 2.0 * R; let rk = 0.2 * R; let al = ((R - rk) / (Rc - rk)).asin(); let dep = Rc - ((Rc - rk) * (Rc - rk) - (R - rk) * (R - rk)).sqrt();
        for i in 0..7 { let p = al * i.to_float() / 6.0; o.push([Rc * p.sin(), dep - Rc * (1.0 - p.cos())]); }
        for i in 1..7 { let p = al + (PI() / 2.0 - al) * i.to_float() / 6.0; o.push([R - rk + rk * p.sin(), rk * p.cos()]); }
    } else {
        let dep = if kind == "hemispherical" { R } else { R / 2.0 };
        for i in 0..13 { let p = PI() / 2.0 * i.to_float() / 12.0; o.push([R * p.sin(), dep * p.cos()]); }
    }
    o
}
fn depth(R, kind) { head(R, kind)[0][1] }
// how far below the tangent line the head's skin is at radius r
fn head_at(R, kind, r) { let h = head(R, kind); for i in 1..h.len() { if h[i][0] >= r { let t = (r - h[i - 1][0]) / (h[i][0] - h[i - 1][0]); return h[i - 1][1] + t * (h[i][1] - h[i - 1][1]); } } 0.0 }
fn manway(dn) { let f = if dn == 400.0 { #{ od: 406.4, D: 580.0, K: 525.0, n: 16.0, M: 24.0, C: 32.0 } } else { #{ od: 508.0, D: 715.0, K: 650.0, n: 20.0, M: 30.0, C: 34.0 } };
    f.dn = dn; f.hub = 0.6 * f.C; f.neck = f.od * 1.05; f.g = 2.0; f.af = k::af(f.M); f }
// A nozzle out of the shell (axis at `ctr`, radius R) along the level angle `deg`: neck, the weld where it meets the shell, its own
// flange with holes, as one part. so: from the shell to the flange's face. Returns #{part, pos, dir}.
fn nozzle(tag, ctr, R, deg, so, f, mt) {
    let d = [k::rad(deg).cos(), k::rad(deg).sin(), 0.0]; let t = [-d[1], d[0], 0.0]; let r = f.od / 2.0; let face = c::at(ctr, d, R + so);
    let ps = [rod(`${tag}_neck`, mt.body, c::at(ctr, d, R - 0.5 * r - 10.0), c::at(face, d, -c::flange_len(f) + 1.0), r)];
    let sad = []; let n = 20;
    for i in 0..n { let a = 2.0 * PI() * i.to_float() / n.to_float(); let u = (r + 2.0) * a.cos(); sad.push(vadd(ctr, vadd(vmul(d, (R * R - u * u).sqrt() + 1.0), vadd(vmul(t, u), [0.0, 0.0, (r + 2.0) * a.sin()])))); }
    ps.push(loop_tube(`${tag}_weld`, mt.body, sad, 4.0 + 0.012 * r));
    ps.push(k::holed(c::flange_own(`${tag}_flange`, mt.body, face, d, f), face, d, f));
    #{ part: join(ps), pos: face, dir: d }
}
fn girth(tag, m, ctr, R) { lathe(tag, m, ctr, [0.0, 0.0, 1.0], [[R - 1.0, -8.0], [R + 2.4, -4.5], [R + 3.2, 0.0], [R + 2.4, 4.5], [R - 1.0, 8.0]]) }

fn make(s) {
    lib::only(s, ["box", "style", "seed", "diameter", "heads", "support", "inlet", "level_gauge", "colors"]);
    let b = pr::ask(s); let sd = b.seed;
    // ---- the choices
    let kind = lib::one_of("heads", lib::or(s, "heads", pr::pick(sd, 2.0, ["torispherical", "torispherical", "elliptical", "elliptical", "hemispherical"])), ["torispherical", "elliptical", "hemispherical"]);
    let sup = lib::one_of("support", lib::or(s, "support", pr::pick(sd, 3.0, ["legs", "legs", "angles", "skirt", "skirt"])), ["legs", "angles", "skirt"]);
    let pat = (dice(sd, 4.0) * 4.0).to_int() % 4;                           // sides of in and out: both left, both right, in right out left, in left out right
    let s_in = 0.0; let s_out = 0.0;
    let want_top = lib::one_of("inlet", lib::or(s, "inlet", if dice(sd, 5.0) < 0.4 { "top" } else { "side" }), ["side", "top"]) == "top";
    let lg = lib::or(s, "level_gauge", dice(sd, 6.0) < 0.7);
    let sg = if dice(sd, 7.0) < 0.5 { 1.0 } else { -1.0 };                   // which side of the front the level gauge is on
    // ---- the diameter: the biggest that fits
    let fit = []; let why = ""; let best = 0.0; let best_pat = pat;
    // the sides the seed picked, unless other sides let a bigger tank into the box
    for pt in [pat, (pat + 1) % 4, (pat + 2) % 4, (pat + 3) % 4, -1] {
    if pt == -1 { pt = best_pat; }
    s_in = [-1.0, 1.0, 1.0, -1.0][pt]; s_out = [-1.0, 1.0, -1.0, 1.0][pt]; fit = [];
    for pass in 0..2 { if pass == 1 { if fit.len() > 0 || s.contains("heads") { break; } kind = "torispherical"; }      // heads too deep for the box: the shallow ones
    for D in [400.0, 500.0, 600.0, 800.0, 1000.0] {
        let R = D / 2.0; let q = #{ D: D, R: R };
        q.dn = if D <= 400.0 { 40.0 } else if D <= 600.0 { 50.0 } else if D <= 800.0 { 80.0 } else { 100.0 };
        q.ddn = if D >= 1000.0 { 40.0 } else { 25.0 };
        q.so = if D <= 600.0 { 150.0 } else { 180.0 };
        q.top = want_top && D >= 600.0; q.big_psv = D >= 600.0;
        q.pad = if sup != "skirt" { 45.0 } else if D >= 800.0 { 60.0 } else { 55.0 };
        q.pf = if D <= 400.0 { 140.0 } else if D <= 600.0 { 190.0 } else { 240.0 };
        q.eL = if (!q.top && s_in < 0.0) || s_out < 0.0 { q.so } else { q.pad }; q.eR = if (!q.top && s_in > 0.0) || s_out > 0.0 { q.so } else { q.pad };
        q.dep = depth(R, kind); q.under = if D <= 600.0 { 300.0 } else { 350.0 };
        q.zb = q.dep + q.under; q.top_fit = if q.big_psv { 470.0 } else { 215.0 };
        q.L = k::lo(b.h - q.top_fit - q.dep - q.zb, 3.2 * D);
        if q.L < 0.8 * D && q.big_psv { q.big_psv = false; q.top_fit = 215.0; q.L = k::lo(b.h - q.top_fit - q.dep - q.zb, 3.2 * D); }      // a low box: the short screwed safety valve
        if D + q.eL + q.eR > b.w { why = `a ${D} tank with its nozzles is ${D + q.eL + q.eR} wide`; continue; }
        if D + q.pf + q.pad > b.d { why = `a ${D} tank with its opening is ${D + q.pf + q.pad} deep`; continue; }
        if q.L < 0.8 * D { why = `a ${D} tank with ${kind} heads, its support and safety valve needs ${lib::round1(q.top_fit + 2.0 * q.dep + q.under + 0.8 * D)} of height`; continue; }
        fit.push(q);
    } }
    if fit.len() > 0 && fit[fit.len() - 1].D > best { best = fit[fit.len() - 1].D; best_pat = pt; }
    }
    let q = ();
    if s.contains("diameter") && s.diameter != () { for z in fit { if z.D == s.diameter { q = z; } } if q == () { throw `a ${s.diameter} tank does not fit the box ${b.w} x ${b.d} x ${b.h} (${why}); the diameters are 400, 500, 600, 800, 1000`; } }
    else {
        if fit.len() == 0 { throw `no tank fits the box ${b.w} x ${b.d} x ${b.h}: ${why}`; }
        q = fit[fit.len() - 1]; if fit.len() > 1 && dice(sd, 11.0) < 0.25 { q = fit[fit.len() - 2]; }
    }
    let D = q.D; let R = q.R; let L = q.L; let zb = q.zb; let zt = zb + L; let dep = q.dep;
    let mt = k::mats("Tank", k::colors(sd, lib::or(s, "colors", ())));
    let cx = (q.eL - q.eR) / 2.0; let cy = (q.pf - q.pad) / 2.0;
    let m = model(); let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0]; let O = [cx, cy, 0.0];
    let fn_ = c::flange(q.dn); let fdr = c::flange(q.ddn);

    // ---- shell, heads and seams
    let hd = head(R, kind); let prof = [];
    for p in hd { prof.push([p[0], zb - p[1]]); }
    for i in 0..hd.len() { let p = hd[hd.len() - 1 - i]; prof.push([p[0], zt + p[1]]); }
    // Everything in the shell's paint that is welded to it is joined first, in clusters, and goes on the shell as one part: joined to
    // the shell one by one, each fitting had the whole shell rebuilt (0.4 s of a 1.1 s make).
    let shell = lathe("shell", mt.body, O, Z, prof); let bd = []; let seams = [];
    let courses = (L / 1500.0).ceiling().to_int(); let sf = 35.0;
    let zs = [zb + sf];                                                     // the head's straight flange ends in the first girth weld
    for i in 1..courses { zs.push(zb + L * i.to_float() / courses.to_float()); }
    zs.push(zt - sf);
    for i in 0..zs.len() { seams.push(girth(`girth_weld${i}`, mt.body, [cx, cy, zs[i]], R)); }
    for i in 0..zs.len() - 1 { let a = k::rad(if i % 2 == 0 { 270.0 + sg * 66.0 } else { 270.0 - sg * 68.0 }); seams.push(rod(`long_weld${i}`, mt.body, [cx + (R - 1.5) * a.cos(), cy + (R - 1.5) * a.sin(), zs[i] + 4.0], [cx + (R - 1.5) * a.cos(), cy + (R - 1.5) * a.sin(), zs[i + 1] - 4.0], 4.5)); }

    bd.push(join(seams));

    // ---- the support
    let am = if D >= 800.0 { 20.0 } else { 16.0 };
    if sup == "skirt" {
        let ring = lathe("skirt", mt.base, O, Z, [[R - 12.0, 8.0], [R - 4.0, 8.0], [R - 4.0, zb + 6.0], [R - 12.0, zb + 6.0]]);
        let dz = zb - dep - 40.0;                                            // the opening the drain leaves through, towards the out side
        let hole = k::block("opening", mt.base, [cx + s_out * (R - 60.0), cy - 0.3 * R, 70.0], [cx + s_out * (R + 30.0), cy + 0.3 * R, k::lo(dz + 120.0, zb - 40.0)], 0.0, 0.0);
        let vents = [hole];
        for a in [60.0, 180.0, 300.0] { let d = [k::rad(a).cos(), k::rad(a).sin(), 0.0]; vents.push(rod("vent", mt.base, [cx + d[0] * (R - 40.0), cy + d[1] * (R - 40.0), zb - 70.0], [cx + d[0] * (R + 20.0), cy + d[1] * (R + 20.0), zb - 70.0], 25.0)); }
        m.add(cut(ring, vents));
        m.add(lathe("skirt_base_ring", mt.base, O, Z, [[R - 40.0, 0.0], [R + q.pad - 4.0, 0.0], [R + q.pad - 4.0, 14.0], [R - 40.0, 14.0]]));
        let n = if D >= 800.0 { 8 } else { 6 };
        for i in 0..n { let a = 2.0 * PI() * (i.to_float() + 0.5) / n.to_float(); let ar = R + q.pad - 4.0 - 1.3 * am - 2.0; let p = [cx + ar * a.cos(), cy + ar * a.sin(), 14.0];
            m.add(k::anchor(`anchor${i}`, mt.hw, p, am));
            // a chair for each anchor: two triangular gussets from the base ring up the skirt
            for e in [-1.0, 1.0] { let g = (a + e * (1.5 * am + 10.0) / ar) * 180.0 / PI(); let tri = [[R - 8.0, 10.0], [R + q.pad - 8.0, 10.0], [R + q.pad - 8.0, 22.0], [R - 2.0, 130.0], [R - 8.0, 130.0]];
                m.add(loft(`skirt_gusset${i}_${if e < 0.0 { 0 } else { 1 }}`, mt.base, [[tri, -4.0], [tri, 4.0]]).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).turned([0.0, 0.0, 0.0], Z, g).moved(O)); }
        }
    } else {
        let n = if sup == "legs" && D <= 500.0 { 3 } else { 4 }; let lr = if D <= 500.0 { 30.2 } else if D <= 800.0 { 44.5 } else { 57.2 };
        for i in 0..n {
            let a = if n == 3 { k::rad(90.0 + 120.0 * i.to_float()) } else { k::rad(45.0 + 90.0 * i.to_float()) }; let d = [a.cos(), a.sin(), 0.0];
            if sup == "legs" {
                let rl = R - lr - 10.0; let p = [cx + rl * d[0], cy + rl * d[1], 0.0]; let ztop = zb - head_at(R, kind, rl - lr) + 12.0;
                m.add(rod(`leg${i}`, mt.base, [p[0], p[1], 10.0], [p[0], p[1], ztop], lr));
                m.add(lathe(`leg_weld${i}`, mt.base, [p[0], p[1], 14.0], Z, [[lr - 1.0, 0.0], [lr + 7.0, 0.0], [lr - 1.0, 8.0]]));
                let bp = slab(`leg_plate${i}`, mt.base, 2.0 * lr + 76.0, 2.0 * lr + 76.0, 14.0, 6.0, 1.5).turned([0.0, 0.0, 0.0], Z, a * 180.0 / PI()).moved(p);
                m.add(bp);
                for e in [-1.0, 1.0] { m.add(k::anchor(`anchor${i}_${if e < 0.0 { 0 } else { 1 }}`, mt.hw, [p[0] + e * (lr + 20.0) * -d[1], p[1] + e * (lr + 20.0) * d[0], 14.0], am)); }
            } else {
                // an angle leg on the shell: two plates at right angles, a pad on the shell, a base plate
                let w = if D <= 500.0 { 70.0 } else if D <= 800.0 { 90.0 } else { 110.0 }; let t = 0.1 * w + 1.0; let top = zb + k::lo(0.3 * L, 320.0); let deg = a * 180.0 / PI();
                let leg = [k::block(`angle_leg${i}`, mt.base, [R - 6.0, -w / 2.0, 10.0], [R - 6.0 + t, w / 2.0, top], 0.0, 0.0), k::block(`angle_leg_web${i}`, mt.base, [R - 6.0, -t / 2.0, 10.0], [R - 6.0 + w * 0.8, t / 2.0, top - 30.0], 0.0, 0.0),
                           k::block(`leg_plate${i}`, mt.base, [R - 40.0, -w / 2.0 - 30.0, 0.0], [R + w * 0.8 + 20.0, w / 2.0 + 30.0, 14.0], 6.0, 1.5),
                           k::block(`leg_pad${i}`, mt.body, [R - 12.0, -w / 2.0 - 25.0, zb + 10.0], [R - 2.0, w / 2.0 + 25.0, top + 25.0], 0.0, 0.0)];
                for pt in leg { let w_ = pt.turned([0.0, 0.0, 0.0], Z, deg).moved(O); if pt.name.starts_with("leg_pad") { bd.push(w_); } else { m.add(w_); } }
                for e in [-1.0, 1.0] { let lp = turn_point([R + 0.4 * w, e * (w / 2.0 + 12.0), 14.0], [0.0, 0.0, 0.0], Z, deg); m.add(k::anchor(`anchor${i}_${if e < 0.0 { 0 } else { 1 }}`, mt.hw, vadd(lp, O), am)); }
            }
        }
    }

    // ---- process nozzles: in, out, drain
    let z_in = zt - k::lo(0.18 * L, 260.0); let z_out = zb + k::lo(0.18 * L, 260.0);
    if q.top {
        let top = zt + dep + 150.0;
        bd.push(join([rod("in_neck", mt.body, [cx, cy, zt + dep - 20.0], [cx, cy, top - c::flange_len(fn_) + 1.0], fn_.od / 2.0),
            lathe("in_weld", mt.body, [cx, cy, zt + dep - 1.0], Z, [[fn_.od / 2.0 - 1.0, 0.0], [fn_.od / 2.0 + 8.0, 0.0], [fn_.od / 2.0 - 1.0, 9.0]]),
            k::holed(c::flange_own("in_flange", mt.body, [cx, cy, top], Z, fn_), [cx, cy, top], Z, fn_)]));
        m.port("in", [cx, cy, top], Z, #{ kind: "flange", size: q.dn });
    } else {
        let nz = nozzle("in", [cx, cy, z_in], R, if s_in > 0.0 { 0.0 } else { 180.0 }, q.so, fn_, mt); bd.push(nz.part);
        m.port("in", nz.pos, nz.dir, #{ kind: "flange", size: q.dn });
    }
    let nz = nozzle("out", [cx, cy, z_out], R, if s_out > 0.0 { 0.0 } else { 180.0 }, q.so, fn_, mt); bd.push(nz.part);
    m.port("out", nz.pos, nz.dir, #{ kind: "flange", size: q.dn });
    // the drain: down from the lowest point, a long-radius elbow, out to the side under the outlet
    let zlow = zb - dep; let zd = zlow - 60.0 - fdr.R; let xe = cx + s_out * (R + q.so); let dd = [s_out, 0.0, 0.0];
    let el = c::elbows([[cx, cy, zlow + 8.0], [cx, cy, zd], [xe - s_out * (c::flange_len(fdr) - 1.0), cy, zd]], fdr.R);
    let dr = [tube("drain_pipe", mt.body, el.path, fdr.od / 2.0)];
    let wi = 0; for wd in el.welds { dr.push(c::weld(`drain_weld${wi}`, mt.body, wd[0], wd[1], fdr.od / 2.0)); wi += 1; }
    dr.push(lathe("drain_boss", mt.body, [cx, cy, zlow + 2.0], [0.0, 0.0, -1.0], [[0.0, 0.0], [fdr.od / 2.0 + 12.0, 0.0], [fdr.od / 2.0 + 3.0, 14.0], [0.0, 14.0]]));
    dr.push(k::holed(c::flange_own("drain_flange", mt.body, [xe, cy, zd], dd, fdr), [xe, cy, zd], dd, fdr));
    bd.push(join(dr));
    m.port("drain", [xe, cy, zd], dd, #{ kind: "flange", size: q.ddn });

    // ---- the inspection opening on the front: a handhole, or a manway with handles and a davit
    let fm = if D >= 800.0 { manway(400.0) } else if D >= 500.0 { c::flange(150.0) } else { c::flange(100.0) };
    let mso = q.pf - fm.C - fm.g - (if D >= 800.0 { 58.0 } else { 37.0 });   // so that the cover's handles stay inside the front
    let zm = zb + k::hi(k::lo(0.42 * L, 700.0), fm.D / 2.0 + 45.0); let mo = [cx, cy - R - mso, zm];
    let op = [rod("opening_neck", mt.body, [cx, cy - R + fm.od / 2.0 + 10.0, zm], [cx, mo[1] + c::flange_len(fm) - 1.0, zm], fm.od / 2.0)];
    let sad = [];
    for i in 0..28 { let a = 2.0 * PI() * i.to_float() / 28.0; let u = (fm.od / 2.0 + 2.0) * a.cos(); sad.push([cx + u, cy - (R * R - u * u).sqrt() - 1.0, zm + (fm.od / 2.0 + 2.0) * a.sin()]); }
    op.push(loop_tube("opening_weld", mt.body, sad, 5.0));
    op.push(c::flange_own("opening_flange", mt.body, mo, F, fm));
    m.add(c::flange_mate("opening", mo, F, fm, mt.body, mt.hw, mt.rubber, true));
    let cf = mo[1] - fm.g / 2.0 - fm.C;                                      // the cover's outer face
    if D >= 800.0 {
        for e in [-1.0, 1.0] { let hp = []; for i in 0..9 { let a = PI() * i.to_float() / 8.0; hp.push([cx + e * 0.2 * fm.D, cf + 4.0 - 52.0 * a.sin(), zm + 60.0 * a.cos()]); } m.add(tube(`cover_handle${if e < 0.0 { 0 } else { 1 }}`, mt.hw, hp, 8.0)); }
        // davit: a post in a sleeve beside the neck, an arm over the cover, a hanger down to a lug on it
        let px = cx + sg * (fm.D / 2.0 + 42.0); let py = mo[1] + 70.0; let ztop = zm + fm.D / 2.0 + 70.0; let ey = cf - 30.0;
        op.push(k::block("davit_bracket", mt.body, [cx + sg * (fm.od / 2.0 - 15.0), py - 8.0, zm - 50.0], [px, py + 8.0, zm + 50.0], 0.0, 0.0));
        op.push(lathe("davit_sleeve", mt.body, [px, py, zm - 70.0], Z, [[0.0, 0.0], [27.0, 0.0], [27.0, 140.0], [0.0, 140.0]]));
        let path = [[px, py, zm - 90.0], [px, py, ztop - 60.0]];
        for i in 1..7 { let a = PI() / 2.0 * i.to_float() / 6.0; path.push([px + (cx - px) * 0.25 * (1.0 - a.cos()), py + (ey - py) * 0.25 * (1.0 - a.cos()), ztop - 60.0 + 60.0 * a.sin()]); }
        path.push([cx, ey, ztop]);
        m.add(tube("davit", mt.base, path, 19.0));
        m.add(rod("davit_hanger", mt.hw, [cx, ey, ztop + 14.0], [cx, ey, zm + 0.36 * fm.D], 7.0));
        m.add(c::hexnut("davit_nut", mt.hw, [cx, ey, ztop + 16.0], Z, 24.0, 0.0, 12.0));
        m.add(k::block("cover_lug", mt.body, [cx - 8.0, cf - 44.0, zm + 0.36 * fm.D - 26.0], [cx + 8.0, cf + 2.0, zm + 0.36 * fm.D + 22.0], 0.0, 0.0));
    } else {
        let hp = []; for i in 0..9 { let a = PI() * i.to_float() / 8.0; hp.push([cx + 0.2 * fm.D * a.cos(), cf + 4.0 - 34.0 * a.sin(), zm]); } m.add(tube("cover_handle", mt.hw, hp, 6.0));
    }

    bd.push(join(op));

    // ---- top: lifting lugs and the safety valve
    for e in [-1.0, 1.0] {
        let lx = cx + e * 0.68 * R; let lz = zt + head_at(R, kind, 0.68 * R + 40.0) - 12.0; let nm = `lifting_lug${if e < 0.0 { 0 } else { 1 }}`;
        let lug = loft(nm, mt.body, [[k::rrect(84.0, 150.0, 30.0, 4), -8.0], [k::rrect(84.0, 150.0, 30.0, 4), 8.0]]).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0);
        bd.push(cut(lug, [rod("eye", mt.body, [0.0, -12.0, 38.0], [0.0, 12.0, 38.0], 19.0)]).moved([lx, cy, lz + 40.0]));
    }
    let vr = if q.top { 0.55 * R } else { 0.0 }; let vp = [cx, cy + vr, zt + head_at(R, kind, vr)];
    if q.big_psv {
        // flanged spring safety valve DN25 x DN40: the tank's nozzle, the valve's body, bonnet, cap and lever, its outlet to the side
        let fi = c::flange(25.0); let fo = c::flange(40.0); let p0 = [vp[0], vp[1], zt + dep + 120.0]; let so_ = if q.top { -s_in } else { -s_in }; let od_ = [so_, 0.0, 0.0];
        bd.push(join([rod("relief_neck", mt.body, [vp[0], vp[1], vp[2] - 15.0], [p0[0], p0[1], p0[2] - c::flange_len(fi) + 1.0], fi.od / 2.0),
            lathe("relief_weld", mt.body, [vp[0], vp[1], vp[2] - 2.0], Z, [[fi.od / 2.0 - 1.0, 0.0], [fi.od / 2.0 + 7.0, 0.0], [fi.od / 2.0 - 1.0, 8.0]]),
            c::flange_own("relief_nozzle_flange", mt.body, p0, Z, fi)]));
        let fic = k::cast(25.0); let foc = k::cast(40.0);
        m.add(c::flange_mate("relief_inlet", p0, Z, fic, mt.accent, mt.hw, mt.rubber, false));
        let li = c::flange_len(fic); let bc = [p0[0], p0[1], p0[2] + 100.0];
        m.add(lathe("relief_body", mt.accent, p0, Z, [[0.0, li - 3.0], [22.0, li - 3.0], [24.0, 62.0], [44.0, 76.0], [48.0, 100.0], [44.0, 124.0], [36.0, 136.0], [50.0, 136.0], [50.0, 150.0], [0.0, 150.0]]));
        m.add(lathe("relief_outlet", mt.accent, bc, od_, [[0.0, 10.0], [31.0, 10.0], [31.0, 100.0 - c::flange_len(foc) + 3.0], [0.0, 100.0 - c::flange_len(foc) + 3.0]]));
        let po = c::at(bc, od_, 100.0);
        m.add(k::holed(c::flange_own("relief_flange", mt.accent, po, od_, foc), po, od_, foc));
        m.port("relief", po, od_, #{ kind: "flange", size: 40.0 });
        m.add(lathe("relief_bonnet", mt.accent, [p0[0], p0[1], p0[2] + 150.0], Z, [[0.0, -1.0], [50.0, -1.0], [50.0, 12.0], [33.0, 12.0], [33.0, 22.0], [30.0, 26.0], [30.0, 150.0], [24.0, 158.0], [0.0, 158.0]]));
        m.add(k::bolt_ring("relief_bonnet_nut", mt.hw, [p0[0], p0[1], p0[2] + 162.0], Z, 84.0, 4, 10.0, true, 0.5));
        m.add(lathe("relief_cap", mt.hw, [p0[0], p0[1], p0[2] + 306.0], Z, [[0.0, 0.0], [21.0, 0.0], [21.0, 30.0], [14.0, 38.0], [0.0, 38.0]]));
        m.add(k::block("relief_lever", mt.hw, [p0[0] - 6.0, p0[1] - 8.0, p0[2] + 322.0], [p0[0] - so_ * 95.0, p0[1] + 8.0, p0[2] + 330.0], 2.0, 1.0));
        m.add(k::plate("relief_plate", [p0[0], p0[1] - 30.0, p0[2] + 235.0], F, 40.0, 26.0, mt));
    } else {
        // screwed brass safety valve in a socket on top
        bd.push(lathe("relief_socket", mt.body, [vp[0], vp[1], vp[2] - 12.0], Z, [[0.0, 0.0], [24.0, 0.0], [24.0, 62.0], [0.0, 62.0]]));
        let p0 = [vp[0], vp[1], vp[2] + 50.0];
        m.add(c::hexnut("relief_hex", mt.brass, p0, Z, 36.0, -1.0, 22.0));
        m.add(lathe("relief_body", mt.brass, p0, Z, [[0.0, 20.0], [20.0, 20.0], [24.0, 34.0], [24.0, 62.0], [18.0, 70.0], [18.0, 118.0], [0.0, 118.0]]));
        m.add(rod("relief_outlet", mt.brass, [p0[0], p0[1], p0[2] + 48.0], [p0[0] - s_in * 52.0, p0[1], p0[2] + 48.0], 15.0));
        m.add(lathe("relief_cap", mt.accent, [p0[0], p0[1], p0[2] + 116.0], Z, [[0.0, 0.0], [21.0, 0.0], [21.0, 26.0], [12.0, 34.0], [0.0, 34.0]]));
        m.add(k::block("relief_lever", mt.accent, [p0[0] - 5.0, p0[1] - 6.0, p0[2] + 138.0], [p0[0] + s_in * 60.0, p0[1] + 6.0, p0[2] + 145.0], 2.0, 1.0));
    }

    // ---- front fittings: pressure gauge, level gauge, name plate on its bracket
    let gr = if D <= 500.0 { 31.5 } else { 50.0 };
    let ga = k::rad(270.0 + sg * 34.0); let gd = [ga.cos(), ga.sin(), 0.0]; let zg = k::lo(zt - 0.12 * L, 1650.0); let gp = [cx + gd[0] * (R + 58.0), cy + gd[1] * (R + 58.0), zg];
    m.add(rod("gauge_nipple", mt.brass, [cx + gd[0] * (R - 4.0), cy + gd[1] * (R - 4.0), zg], gp, 7.0));
    bd.push(lathe("gauge_boss", mt.body, [cx + gd[0] * (R - 3.0), cy + gd[1] * (R - 3.0), zg], gd, [[0.0, 0.0], [16.0, 0.0], [13.0, 12.0], [0.0, 12.0]]));
    m.add(c::hexnut("gauge_cock", mt.brass, [gp[0], gp[1], zg - 14.0], Z, 24.0, 0.0, 28.0));
    m.add(rod("gauge_cock_handle", mt.accent, [gp[0], gp[1], zg], [gp[0] + gd[0] * 34.0, gp[1] + gd[1] * 34.0, zg + 14.0], 4.0));
    m.add(k::gauge("gauge", [gp[0], gp[1], zg + 13.0], gd, gr, 0.3 + 0.4 * dice(sd, 12.0), mt));
    if lg {
        let la = k::rad(270.0 - sg * 40.0); let ld = [la.cos(), la.sin(), 0.0]; let lt = [-ld[1], ld[0], 0.0];
        let z1 = zb + 0.2 * L; let z2 = k::lo(zt - 0.2 * L, z1 + 900.0); let lp = [cx + ld[0] * (R + 62.0), cy + ld[1] * (R + 62.0), 0.0]; let i = 0;
        for z in [z1, z2] {
            m.add(rod(`level_nipple${i}`, mt.brass, [cx + ld[0] * (R - 4.0), cy + ld[1] * (R - 4.0), z], [lp[0], lp[1], z], 9.0));
            bd.push(lathe(`level_boss${i}`, mt.body, [cx + ld[0] * (R - 3.0), cy + ld[1] * (R - 3.0), z], ld, [[0.0, 0.0], [19.0, 0.0], [15.0, 14.0], [0.0, 14.0]]));
            m.add(c::hexnut(`level_cock${i}`, mt.brass, [lp[0], lp[1], z - 20.0], Z, 30.0, 0.0, 40.0));
            m.add(rod(`level_cock_handle${i}`, mt.accent, [lp[0], lp[1], z], [lp[0] + ld[0] * 40.0, lp[1] + ld[1] * 40.0, z + (if i == 0 { -16.0 } else { 16.0 })], 4.5));
            i += 1;
        }
        m.add(rod("level_glass", mt.glass, [lp[0], lp[1], z1 + 19.0], [lp[0], lp[1], z2 - 19.0], 9.0));
        for e in [-1.0, 1.0] { m.add(rod(`level_guard${if e < 0.0 { 0 } else { 1 }}`, mt.hw, [lp[0] + e * 17.0 * lt[0], lp[1] + e * 17.0 * lt[1], z1 + 10.0], [lp[0] + e * 17.0 * lt[0], lp[1] + e * 17.0 * lt[1], z2 - 10.0], 2.5)); }
    }
    // the name plate stands off the shell on a bracket, above the opening if there is room, else beside it under the gauge
    let pw = if D <= 500.0 { 110.0 } else { 160.0 }; let pz = zm + fm.D / 2.0 + (if D >= 800.0 { 150.0 } else { 50.0 }) + 0.35 * pw; let pa = 270.0;
    if pz + 0.4 * pw > zt - 20.0 { pa = 270.0 + sg * 34.0; pz = zg - 110.0 - 0.35 * pw; }
    let ok = pa == 270.0 || pz - 0.4 * pw > zm + fm.D / 2.0 + 10.0;
    if ok {
        let pd = [k::rad(pa).cos(), k::rad(pa).sin(), 0.0]; let pt = [-pd[1], pd[0], 0.0]; let pc = [cx + pd[0] * (R + 26.0), cy + pd[1] * (R + 26.0), pz];
        let br = [k::stand(slab("plate_bracket", mt.body, pw + 16.0, 0.62 * pw + 16.0, 4.0, 4.0, 0.0), c::at(pc, pd, -4.0), pd)];
        for e in [-1.0, 1.0] { let a = vadd(pc, vmul(pt, e * 0.3 * pw)); br.push(rod(`plate_post${if e < 0.0 { 0 } else { 1 }}`, mt.body, c::at(a, pd, -36.0), c::at(a, pd, -2.0), 6.0)); }
        bd.push(join(br));
        m.add(k::plate("name_plate", pc, pd, pw, 0.62 * pw, mt));
    }
    m.add(join(bd).named("fittings")); m.add(shell);
    m.report("diameter", D);
    m.report("design", #{ heads: kind, support: sup, shell: L, inlet: if q.top { "top" } else { "side" }, in_side: s_in, out_side: s_out, opening: if D >= 800.0 { "manway DN400" } else { `handhole DN${fm.dn.to_int()}` },
        relief: if q.big_psv { "flanged DN25 x DN40" } else { "screwed" }, level_gauge: lg, name_plate: ok, used: [D + q.eL + q.eR, D + q.pf + q.pad, zt + dep + q.top_fit] });
    m
}
