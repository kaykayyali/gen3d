// PROTOTYPE. A water manifold: a header with flanged branches on a pitch, each with a gate valve and an elbow out.
import "_lib" as lib;
import "_conn" as c;

fn help() {
    #{
        makes: "PROTOTYPE: a pipe manifold: a header on posts, a flanged inlet, a blind flange, and branches on a pitch that clears the flanges, each with a gate valve and a long-radius elbow to a flanged outlet (EN 1092-1 PN16)",
        units: "mm; the header lies along x, the floor is z = 0, outlets face +y, handwheels -y",
        fields: #{ branches: "how many, 1 to 8 (needed)", branch_dn: "DN of the branches, 50 to 150; default 100", header_dn: "DN of the header; default one size above the branches", valve: "true or false; default true", valve_style: "gate (default), ball or butterfly: the valve generator makes it", height: "header centre above the floor; default 600" },
        places: #{},
        example: #{ branches: 3, branch_dn: 100 }
    }
}
fn make(s) {
    lib::only(s, ["branches", "branch_dn", "header_dn", "valve", "valve_style", "height"]);
    let n = lib::within("branches", lib::need(s, "branches"), 1.0, 8.0).to_int();
    let bdn = lib::or(s, "branch_dn", 100.0); let ds = c::dns();
    if !ds.contains(bdn) || bdn < 50.0 || bdn > 150.0 { throw `branch_dn ${bdn} must be one of 50, 80, 100, 150`; }
    let hdn = lib::or(s, "header_dn", ds[ds.index_of(bdn) + 1]);
    if hdn < bdn { throw `the header DN${hdn} is smaller than its branches DN${bdn}: make it DN${bdn} or more`; }
    let valve = lib::or(s, "valve", true); let hc = lib::or(s, "height", 600.0);
    let fb = c::flange(bdn); let fh = c::flange(hdn); let rb = fb.od / 2.0; let rh = fh.od / 2.0;
    // one valve from the valve generator, stood in the riser: flow up, stem and handwheel to the front (-y); every branch gets a copy
    let v = (); let wheel = 0.0; let vff = 0.0;
    if valve {
        v = gen("valve", #{ dn: bdn, style: lib::or(s, "valve_style", "gate"), colors: #{ body: [0.16, 0.33, 0.55], accent: [0.65, 0.08, 0.06], hardware: [0.72, 0.73, 0.75] } })
            .turned([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], -90.0).turned([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 90.0);
        let vb = v.bounds(); wheel = vb[1][0] - vb[0][0]; vff = vb[1][2] - vb[0][2] + fb.g;      // its flange faces stand a gasket apart from the mating planes
    }
    let pitch = lib::hi(fb.D + 100.0, if valve { wheel + 50.0 } else { 0.0 });     // flange to flange 100 clear for the spanner; handwheels 50 apart
    let x0 = -(n - 1).to_float() * pitch / 2.0 - fb.D / 2.0 - 180.0; let x1 = -x0;
    let steel = mat("M_Pipe", [0.16, 0.33, 0.55], 0.3, 0.5, "enamel"); let bolt = mat("M_Bolt", [0.72, 0.73, 0.75], 1.0, 0.35, "galvanized");
    let rubber = mat("M_Gasket", [0.05, 0.05, 0.05], 0.0, 0.8, "rubber");
    let grey = mat("M_Support", [0.45, 0.46, 0.48], 0.6, 0.6, "galvanized");
    let m = model(); let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0];
    let fl = c::flange_len(fh);
    m.add(rod("header", steel, [x0 + fl - 1.0, 0.0, hc], [x1 - fl + 1.0, 0.0, hc], rh));
    m.add(c::flange_half("inlet_flange", steel, [x0 - fh.g / 2.0, 0.0, hc], X, fh, false));
    m.add(c::weld("inlet_weld", steel, [x0 + fl, 0.0, hc], X, rh));
    m.port("inlet", [x0 - fh.g / 2.0, 0.0, hc], [-1.0, 0.0, 0.0], #{ kind: "flange", size: hdn });
    m.add(c::flange_joint("end", [x1, 0.0, hc], X, fh, steel, bolt, rubber, true));
    m.add(c::weld("end_weld", steel, [x1 - fl, 0.0, hc], X, rh));
    m.add(c::supports("post", [[x0, 0.0, hc], [x1, 0.0, hc]], rh, 3000.0, [], grey, bolt));
    let flb = c::flange_len(fb);
    for i in 0..n {
        let x = (i.to_float() - (n - 1).to_float() / 2.0) * pitch; let t = `b${i + 1}`;
        let za = hc + rh + 90.0 + flb;                                       // mating plane of the first joint
        m.add(rod(`${t}_stub`, steel, [x, 0.0, hc], [x, 0.0, za - flb + 1.0], rb));
        let sad = [];                                                       // the weld where the branch meets the header follows the saddle
        for q in 0..28 { let a = 2.0 * PI() * q.to_float() / 28.0; let y = (rb + 2.0) * a.sin(); sad.push([x + (rb + 2.0) * a.cos(), y, hc + (rh * rh - y * y).sqrt() + 1.0]); }
        m.add(loop_tube(`${t}_saddle_weld`, steel, sad, 5.0));
        m.add(c::weld(`${t}_weld0`, steel, [x, 0.0, za - flb], Z, rb));
        let zt = za;
        if valve {
            // the valve brings its own two flange halves: each joint adds the pipe's half, the gasket and the bolts
            zt = za + vff;
            m.add(c::flange_mate(`${t}_j1`, [x, 0.0, za], [0.0, 0.0, -1.0], fb, steel, bolt, rubber, false));
            m.place(`${t}_valve`, v.moved([x, 0.0, za + vff / 2.0]));
            m.add(c::flange_mate(`${t}_j2`, [x, 0.0, zt], Z, fb, steel, bolt, rubber, false));
        } else {
            m.add(c::flange_joint(`${t}_j1`, [x, 0.0, za], Z, fb, steel, bolt, rubber, false));
        }
        let zc = zt + flb + 20.0 + fb.R; let ye = fb.R + 20.0 + flb;
        let el = c::elbows([[x, 0.0, zt + flb - 1.0], [x, 0.0, zc], [x, ye - flb + 1.0, zc]], fb.R);
        m.add(tube(`${t}_pipe`, steel, el.path, rb));
        m.add(c::weld(`${t}_weld1`, steel, [x, 0.0, zt + flb], Z, rb));
        for wd in el.welds { m.add(c::weld(`${t}_weld_e${el.welds.index_of(wd)}`, steel, wd[0], wd[1], rb)); }
        m.add(c::weld(`${t}_weld2`, steel, [x, ye - flb, zc], Y, rb));
        m.add(c::flange_half(`${t}_out_flange`, steel, [x, ye + fb.g / 2.0, zc], [0.0, -1.0, 0.0], fb, false));
        m.port(`out_${i + 1}`, [x, ye + fb.g / 2.0, zc], Y, #{ kind: "flange", size: bdn });
    }
    m.report("pitch", pitch); m.report("header", [x1 - x0, hdn]);
    m
}
