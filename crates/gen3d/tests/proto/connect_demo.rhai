// PROTOTYPE. connect: ["pump.out", "tank.in"] with no waypoints: the two ports are mated (reducer or refusal), the pipe finds
// an orthogonal way clear of the other things, and gets its flanges, elbows, welds and posts.
import "_lib" as lib;
import "_conn" as c;

fn help() {
    #{
        makes: "PROTOTYPE: a pump, a cabinet in the way and a tank, and every pair of ports named in connect joined by a routed pipe with flanges, a reducer where sizes differ, long-radius elbows, welds and posts",
        units: "mm; floor z = 0",
        fields: #{ connect: "list of [port, port]; the ports are pump.out, tank.in, tank.drain, pump.shaft (needed)", pump_dn: "DN of pump.out; default 80", tank_dn: "DN of tank.in; default 100", cabinet: "false leaves the cabinet out; default true", cabinet_at: "[x, y] of the cabinet; default [1150, 250]" },
        places: #{},
        example: #{ connect: [["pump.out", "tank.in"]] }
    }
}
fn us(x) { let t = x; t.replace(".", "_"); t }
fn make(s) {
    lib::only(s, ["connect", "pump_dn", "tank_dn", "cabinet", "cabinet_at"]);
    let ca = lib::or(s, "cabinet_at", [1150.0, 250.0]);
    let pdn = lib::or(s, "pump_dn", 80.0); let tdn = lib::or(s, "tank_dn", 100.0);
    let fp = c::flange(pdn); let ft = c::flange(tdn);
    let steel = mat("M_Pipe", [0.16, 0.33, 0.55], 0.3, 0.5, "enamel"); let bolt = mat("M_Bolt", [0.72, 0.73, 0.75], 1.0, 0.35, "steel");
    let rubber = mat("M_Gasket", [0.05, 0.05, 0.05], 0.0, 0.8, "rubber"); let grey = mat("M_Support", [0.45, 0.46, 0.48], 0.6, 0.6, "steel");
    let green = mat("M_Machine", [0.20, 0.38, 0.27], 0.3, 0.55, "enamel"); let white = mat("M_Tank", [0.78, 0.78, 0.74], 0.2, 0.5, "enamel");
    let m = model(); let X = [1.0, 0.0, 0.0]; let Z = [0.0, 0.0, 1.0];
    // --- the things; each says its ports
    m.add(slab("pump_base", grey, 760.0, 320.0, 60.0, 8.0, 2.0));
    m.add(lathe("pump_motor", green, [-340.0, 0.0, 210.0], X, [[0.0, 0.0], [120.0, 0.0], [130.0, 12.0], [130.0, 380.0], [60.0, 395.0], [60.0, 470.0], [0.0, 470.0]]));
    m.add(lathe("pump_volute", green, [130.0, 0.0, 210.0], X, [[0.0, 0.0], [150.0, 0.0], [165.0, 20.0], [165.0, 110.0], [150.0, 130.0], [45.0, 160.0], [45.0, 215.0], [0.0, 215.0]]));
    m.add(rod("pump_nozzle", green, [200.0, 0.0, 210.0], [200.0, 0.0, 460.0 - fp.g / 2.0 - fp.C + 1.0], fp.od / 2.0));
    m.add(slab("pump_foot", green, 300.0, 240.0, 70.0, 6.0, 2.0).moved([120.0, 0.0, 50.0]));
    m.add(slab("motor_foot", green, 300.0, 220.0, 50.0, 6.0, 2.0).moved([-150.0, 0.0, 50.0]));
    let tc = [2700.0, 1500.0];
    m.add(lathe("tank", white, [tc[0], tc[1], 250.0], Z, [[0.0, 60.0], [300.0, 20.0], [470.0, 0.0], [500.0, 40.0], [500.0, 1700.0], [470.0, 1760.0], [300.0, 1820.0], [0.0, 1850.0]]));
    for q in 0..4 { let a = PI() / 2.0 * q.to_float() + PI() / 4.0; m.add(rod(`tank_leg${q}`, grey, [tc[0] + 420.0 * a.cos(), tc[1] + 420.0 * a.sin(), 0.0], [tc[0] + 420.0 * a.cos(), tc[1] + 420.0 * a.sin(), 300.0], 30.0)); }
    let tin = [tc[0] - 660.0, tc[1], 1500.0];
    m.add(rod("tank_nozzle", white, [tc[0] - 400.0, tc[1], 1500.0], [tin[0] + ft.g / 2.0 + ft.C - 1.0, tc[1], 1500.0], ft.od / 2.0));
    let boxes = [[[-360.0, -170.0, 0.0], [400.0, 170.0, 380.0], "pump"], [[tc[0] - 500.0, tc[1] - 500.0, 0.0], [tc[0] + 500.0, tc[1] + 500.0, 2100.0], "tank"]];
    if lib::or(s, "cabinet", true) {
        m.add(slab("cabinet", grey, 700.0, 800.0, 1800.0, 12.0, 4.0).moved([ca[0], ca[1], 0.0]));
        boxes.push([[ca[0] - 350.0, ca[1] - 400.0, 0.0], [ca[0] + 350.0, ca[1] + 400.0, 1800.0], "cabinet"]);
    }
    let ports = #{
        "pump.out": #{ name: "pump.out", pos: [200.0, 0.0, 460.0], dir: Z, kind: "flange", size: pdn, gender: "sym" },
        "tank.in": #{ name: "tank.in", pos: tin, dir: [-1.0, 0.0, 0.0], kind: "flange", size: tdn, gender: "sym" },
        "tank.drain": #{ name: "tank.drain", pos: [tc[0], tc[1] - 520.0, 400.0], dir: [0.0, -1.0, 0.0], kind: "barb", size: 25.0, gender: "male" },
        "pump.shaft": #{ name: "pump.shaft", pos: [-340.0, 0.0, 210.0], dir: [-1.0, 0.0, 0.0], kind: "shaft", size: 28.0, gender: "male" }
    };
    for k in ports.keys() { let p = ports[k]; m.port(us(k), p.pos, p.dir, #{ kind: p.kind, size: p.size, gender: p.gender }); }
    // --- the connections
    let bill = []; let n = 0;
    for pair in lib::need(s, "connect") {
        for k in pair { if !ports.contains(k) { throw `there is no port ${k}; the ports are ${ports.keys()}`; } }
        let a = ports[pair[0]]; let b = ports[pair[1]]; let how = c::mate(a, b); let t = `run${n}`; n += 1;
        let fa = c::flange(a.size); let fb = c::flange(b.size);
        let line = if fa.dn > fb.dn { fa } else { fb }; let r = line.od / 2.0;      // the line takes the bigger size; the reducer sits at the small port
        let la = c::flange_len(fa) + if fa.dn < line.dn { c::reducer_len(line.dn) } else { 0.0 };
        let lb = c::flange_len(fb) + if fb.dn < line.dn { c::reducer_len(line.dn) } else { 0.0 };
        let pts = c::route(a, b, la + 20.0 + line.R, lb + 20.0 + line.R, boxes, r, line.R, 50.0, [2000.0, 2300.0]);
        for e in [[a, fa, la], [b, fb, lb]] {
            let p = e[0]; let f = e[1];
            m.add(c::flange_joint(`${t}_${us(p.name)}`, p.pos, p.dir, f, steel, bolt, rubber, false));
            m.add(c::weld(`${t}_${us(p.name)}_weld`, steel, c::at(p.pos, p.dir, c::flange_len(f)), p.dir, f.od / 2.0));
            if f.dn < line.dn { m.add(c::reducer(`${t}_${us(p.name)}`, steel, c::at(p.pos, p.dir, e[2]), vmul(p.dir, -1.0), line.dn, f.dn)); bill.push(`reducer DN${line.dn.to_int()} x ${f.dn.to_int()} at ${p.name}`); }
        }
        let q = pts; q[0] = c::at(a.pos, a.dir, la - 1.0); q[q.len() - 1] = c::at(b.pos, b.dir, lb - 1.0);
        let el = c::elbows(q, line.R);
        m.add(tube(`${t}_pipe`, steel, el.path, r));
        let w = 0; for wd in el.welds { m.add(c::weld(`${t}_weld${w}`, steel, wd[0], wd[1], r)); w += 1; }
        let sup = c::supports(t, pts, r, 1500.0, boxes, grey, bolt); m.add(sup);
        let len = 0.0; for i in 0..pts.len() - 1 { len += vlen(vsub(pts[i + 1], pts[i])); }
        bill.push(`${pair[0]} to ${pair[1]}: DN${line.dn.to_int()} pipe, ${lib::round1(len)} mm on centre, ${el.bends} elbows 90 LR, 2 flanged joints (${fa.n.to_int()} x M${fa.M.to_int()}, ${fb.n.to_int()} x M${fb.M.to_int()}), ${sup.len() / 4} posts`);
        m.report(`${t}_route`, pts);
        boxes.push([[-1e9, -1e9, -1e9], [-1e9, -1e9, -1e9], t]);
    }
    m.report("bill", bill);
    m
}
