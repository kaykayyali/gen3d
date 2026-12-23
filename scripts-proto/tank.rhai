// PROTOTYPE filler: an upright pressure tank on legs with a gauge panel (a Rust generator) on its front.
import "_proto" as pr;
import "_conn" as c;
fn help() {
    #{ makes: "PROTOTYPE: an upright tank that fits a box",
       fits: #{ kind: "machine", min: [700, 600, 1200], max: [1300, 1300, 2400], clear: 700, styles: ["industrial"], ports: ["top", "drain"] },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number, another tank" },
       example: #{ box: [900, 900, 1900], seed: 2 } }
}
fn make(s) {
    let a = pr::ask(s);
    let pi = (dice(a.seed, 1) * 5.0).to_int() % 5;
    let paint = mat(`M_Tank_Paint_${pi}`, pr::paints()[pi], 0.2, 0.5, "enamel");
    let steel = fitting();
    let r = 0.42 * pr::lo(a.w, a.d);
    let leg = 0.14 * a.h; let top = a.h - 0.06 * a.h; let body = top - leg;
    let dome = if dice(a.seed, 2) < 0.5 { 0.5 * r } else { 0.15 * r };
    let o = [[0.0, 0.0], [0.5 * r, 0.25 * dome], [0.85 * r, 0.6 * dome], [r, dome]];
    let bands = 1 + (dice(a.seed, 3) * 3.0).to_int();
    for k in 0..bands { let z = dome + (body - 2.0 * dome) * (k + 1) / (bands + 1); o.push([r, z - 25.0]); o.push([1.03 * r, z - 20.0]); o.push([1.03 * r, z + 20.0]); o.push([r, z + 25.0]); }
    o.push([r, body - dome]); o.push([0.85 * r, body - 0.6 * dome]); o.push([0.5 * r, body - 0.25 * dome]); o.push([0.0, body]);
    let m = model();
    m.add(lathe("shell", paint, [0.0, 0.0, leg], [0.0, 0.0, 1.0], o));
    for k in 0..4 { let c = turn_point([0.72 * r, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 45.0 + 90.0 * k); m.add(rod(`leg${k}`, steel, [c[0], c[1], 0.0], [c[0], c[1], leg + 0.7 * dome], 0.05 * r + 8.0)); }
    m.add(rod("top_pipe", steel, [0.0, 0.0, top - 0.5 * dome], [0.0, 0.0, a.h - 4.0], 0.12 * r));
    m.port("top", [0.0, 0.0, a.h - 4.0], [0.0, 0.0, 1.0], #{ kind: "flange", size: c::dn_within(0.12 * r) });
    m.add(rod("drain_pipe", steel, [0.0, 0.0, leg + 0.3 * dome], [0.0, 0.0, 0.3 * leg], 0.08 * r));
    m.port("drain", [0.0, 0.0, 0.3 * leg], [0.0, 0.0, -1.0], #{ kind: "flange", size: 25.0 });
    // gauges on a bracket at the front, at eye height when the tank is tall enough
    let gw = 0.7 * r; let gz = pr::lo(1500.0, leg + 0.6 * body);
    let n = 1 + (dice(a.seed, 4) * 2.0).to_int();
    let g = gen("gauges", #{ size: [gw, gw / n], count: n, seed: a.seed });
    m.add(slab("gauge_bracket", steel, 0.5 * gw, 0.12 * r, 40.0, 4.0, 2.0).moved([0.0, -0.98 * r, gz - 20.0]));
    m.place("gauges", g.faced([0.0, -1.0, 0.0], [0.0, -1.02 * r, gz]));
    m
}
