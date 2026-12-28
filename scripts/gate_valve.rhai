// A flanged gate valve of the old kind: body, bolted bonnet, rising stem, a handwheel with four spokes, a bolted flange joint at each end. Its middle is the origin; the pipe runs along x; the wheel looks to -y. (The same valve inside a run: service_run, field valves.)
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a flanged gate valve with a handwheel",
       units: "mm",
       fields: #{ dn: "nominal size 25 to 200, for a place in a pipe run: then the pipe is that size's, the ends are the ports a and b, and no pipe stubs stand out", stem: "front (the wheel looks to -y) or up (front)", size: "outer diameter of the pipe (110)", paint: "of the body (oxblood)", trim: "of the wheel (brass)" },
       example: #{ size: 110 } }
}
fn make(s) {
    n::fields(s, ["dn", "stem", "size", "paint", "trim"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let st = n::opt(s, "stem", "front"); if st != "front" && st != "up" { throw `stem is front or up, not ${st}`; } let F = if st == "up" { Z } else { F };
    let body_m = n::paint(n::opt(s, "paint", "oxblood"));
    let trim_m = n::paint(n::opt(s, "trim", "brass"));
    if "dn" in s {
        if "size" in s { throw "give dn or size, not both"; }
        // Authoritative EN 1092-1 PN16 / EN 558 series 14 dimensions from _conn.rhai so ports and mating flanges agree
        let f = c::flange(num(s.dn));
        let ff = f.ff; let od = f.od; let rp = od / 2.0; let e = ff / 2.0;
        let a = [-e, 0.0, 0.0]; let b = [e, 0.0, 0.0];
        m.add(c::flange_own("valve_fl_a", body_m, a, [-1.0, 0.0, 0.0], f));
        m.add(c::flange_own("valve_fl_b", body_m, b, X, f));
        let body_l = n::hi(0.32 * ff, ff - 2.0 * (f.g / 2.0 + f.C) + 8.0);
        m.add(lathe("valve_body", body_m, [-body_l / 2.0, 0.0, 0.0], X, [[0.0, 0.0], [0.55 * od, 0.0], [0.8 * od, 0.28 * body_l], [0.8 * od, 0.72 * body_l], [0.55 * od, body_l], [0.0, body_l]], c::ns(0.8 * od)));
        m.add(lathe("valve_bonnet", body_m, [0.0, 0.0, 0.0], F, [[0.0, 0.0], [0.52 * od, 0.0], [0.52 * od, 0.95 * od], [0.72 * od, 0.95 * od], [0.72 * od, 0.95 * od + 14.0], [0.35 * od, 0.95 * od + 18.0], [0.21 * od, 1.5 * od], [0.0, 1.5 * od]], c::ns(0.72 * od)));
        let k = if rp < 40.0 { 4 } else { 8 };
        m.add(n::ring("valve_bonnet_bolt", n::bright(), n::at([0.0, 0.0, 0.0], F, 0.95 * od + 14.0), F, 0.61 * od, k, 0.1 * od + 8.0, 0.06 * od + 4.0));
        m.add(rod("valve_stem", n::bright(), n::at([0.0, 0.0, 0.0], F, 1.45 * od), n::at([0.0, 0.0, 0.0], F, 2.35 * od + 12.0), 0.09 * od, 10));
        let wc = n::at([0.0, 0.0, 0.0], F, 2.3 * od); let uv = n::perp(F); let R = 2.3 * rp + 20.0;
        let ws = arc_steps(32, R, 360.0); let p = [];
        for q in 0..ws { let t = 2.0 * PI() * q.to_float() / ws.to_float(); p.push(vadd(wc, vadd(vmul(uv[0], R * t.cos()), vmul(uv[1], R * t.sin())))); }
        m.add(loop_tube("valve_wheel", trim_m, p, 0.14 * rp + 4.0, 10));
        let sr = R * (PI() / ws.to_float()).cos();
        for q in 0..4 { let t = PI() / 2.0 * q.to_float() + 0.4; m.add(rod(`valve_spoke${q}`, trim_m, wc, vadd(wc, vadd(vmul(uv[0], sr * t.cos()), vmul(uv[1], sr * t.sin()))), 0.09 * rp + 2.5, 4)); }
        m.add(rod("valve_wheel_hub", trim_m, n::at(wc, F, -0.16 * rp - 5.0), n::at(wc, F, 0.16 * rp + 5.0), 0.34 * rp + 4.0, 10));
        m.port("a", a, [-1.0, 0.0, 0.0], #{ kind: "flange", size: num(s.dn), gender: "sym", radius: f.D / 2.0 });
        m.port("b", b, X, #{ kind: "flange", size: num(s.dn), gender: "sym", radius: f.D / 2.0 });
        m.report("length", ff);
        m.report("flange_od", f.D);
        return m;
    }
    let r = n::opt(s, "size", 110.0) / 2.0; let over = 60.0;
    let half_l = n::valve_len(r) / 2.0 + over;
    m.add(n::valve("valve", [0.0, 0.0, 0.0], X, F, r, body_m, trim_m));
    m.add(rod("stub", body_m, [-half_l, 0.0, 0.0], [half_l, 0.0, 0.0], r, 16));
    m.port("a", [-half_l, 0.0, 0.0], [-1.0, 0.0, 0.0], #{ kind: "pipe", size: 2.0 * r, gender: "sym", radius: r });
    m.port("b", [half_l, 0.0, 0.0], X, #{ kind: "pipe", size: 2.0 * r, gender: "sym", radius: r });
    m.report("length", n::valve_len(r));
    m
}
