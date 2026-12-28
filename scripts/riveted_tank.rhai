// A riveted upright tank on four cast legs: dished ends, lap seams with rivets, a manhole with bolts and a sight glass between two brass cocks on its front (-y), a filler with a lid on top, a drain cock underneath, and flanged nozzles where asked (each a port). Stands on z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a riveted upright tank on legs with manhole, sight glass and nozzles",
       fits: #{ kind: "machine", min: [700, 600, 1200], max: [1300, 1300, 2400], clear: 700, styles: ["industrial", "old works"], ports: ["in", "out", "drain", "relief"] },
       units: "mm",
       fields: #{ box: "[width, depth, height] of a place in a room: the tank is the biggest that fits, with nozzles in, out, drain and relief (then radius, height and reach are not given)", radius: "(350)", height: "over all (2100)", legs: "height of the legs (330)", seams: "rows of rivets (3)", rivets: "in a row (18)", nozzles: "list of [name, height, side (1: +x, -1: -x), DN]", reach: "how far a nozzle face is from the middle (radius + 50)", paint: "(bone)", trim: "of the legs (oxblood)" },
       example: #{ radius: 350, height: 2100, nozzles: [["hot", 1850, 1, 40], ["cold", 700, 1, 40]] } }
}
fn make(s) {
    n::fields(s, ["box", "radius", "height", "legs", "seams", "rivets", "nozzles", "reach", "paint", "trim"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let r = n::opt(s, "radius", 350.0); let h = n::opt(s, "height", 2100.0); let leg = n::opt(s, "legs", 330.0); let reach = n::opt(s, "reach", r + 50.0);
    let noz = n::opt(s, "nozzles", []); let nr0 = 18.0;
    if "box" in s {                                                      // a place in a room: the measures and the four nozzles follow from it
        if "radius" in s || "height" in s || "reach" in s { throw "give the box, or radius, height and reach, not both"; }
        let b = s.box.map(|x| num(x));
        if b[0] < 700.0 || b[1] < 600.0 || b[2] < 1200.0 { throw `the box ${b} is too small for a tank: it takes 700 x 600 x 1200`; }
        r = n::lo(n::lo(b[0] / 2.0 - 54.0, b[1] / 2.0 - 64.0), 600.0); reach = r + 50.0; h = n::lo(b[2], 2400.0) - 2.0; leg = n::lo(leg, 0.2 * h);
        nr0 = (2.0 * PI() * r / 122.0).round(); let dn = if r < 300.0 { 40 } else if r < 450.0 { 50 } else { 80 }; let b0 = h - 90.0 - leg;
        if noz.len() == 0 { noz = [["in", leg + 0.8 * b0, 1, dn], ["out", leg + 0.24 * b0, -1, dn], ["drain", leg + 0.3 * r + 50.0, 1, 25], ["relief", leg + 0.86 * b0, -1, 40]]; } }
    let bo = n::paint(n::opt(s, "paint", "bone")); let ox = n::paint(n::opt(s, "trim", "oxblood")); let bs = n::bright(); let br = n::brass();
    let top = h - 90.0; let body = top - leg; let dome = 0.32 * r;
    let o = [[0.0, 0.0], [0.55 * r, 0.3 * dome], [0.88 * r, 0.65 * dome], [r, dome]]; let rows = []; let ns = n::opt(s, "seams", 3.0).to_int();
    for i in 0..ns { let z = dome + 20.0 + (body - 2.0 * dome - 40.0) * (if ns > 1 { i.to_float() / (ns - 1).to_float() } else { 0.5 }); rows.push(z); o.push([r, z - 34.0]); o.push([r + 5.0, z - 32.0]); o.push([r + 5.0, z + 32.0]); o.push([r, z + 34.0]); }
    o.push([r, body - dome]); o.push([0.88 * r, body - 0.65 * dome]); o.push([0.55 * r, body - 0.3 * dome]); o.push([0.0, body]);
    m.add(lathe("shell", bo, [0.0, 0.0, leg], Z, o, 24));
    let k = 0; let nr = n::opt(s, "rivets", nr0).to_int();
    for z in rows { k += 1; for i in 0..nr { let a = 2.0 * PI() * (i.to_float() + 0.5) / nr.to_float(); m.add(rod(`rivet${k}_${i}`, bo, [(r + 3.0) * a.cos(), (r + 3.0) * a.sin(), leg + z], [(r + 11.0) * a.cos(), (r + 11.0) * a.sin(), leg + z], 9.0, 10)); } }
    for i in 0..4 {
        let p = turn_point([0.8 * r, 0.0, 0.0], [0.0, 0.0, 0.0], Z, 45.0 + 90.0 * i);
        m.add(loft(`leg${i}`, ox, [[[[-70.0, -70.0], [70.0, -70.0], [70.0, 70.0], [-70.0, 70.0]], 0.0], [[[-70.0, -70.0], [70.0, -70.0], [70.0, 70.0], [-70.0, 70.0]], 18.0], [[[-32.0, -32.0], [32.0, -32.0], [32.0, 32.0], [-32.0, 32.0]], 40.0], [[[-32.0, -32.0], [32.0, -32.0], [32.0, 32.0], [-32.0, 32.0]], leg + 0.72 * dome]]).turned([0.0, 0.0, 0.0], Z, 45.0 + 90.0 * i).moved([p[0], p[1], 0.0]));
        m.add(n::hex(`leg_bolt${i}`, bs, [p[0] * 1.14, p[1] * 1.14, 18.0], Z, 27.0, 13.0)); }
    let zm = leg + 0.36 * body;
    m.add(lathe("manhole", bo, [0.0, -r + 14.0, zm], F, [[0.0, 0.0], [190.0, 0.0], [190.0, 52.0], [150.0, 56.0], [120.0, 72.0], [0.0, 76.0]], 20));
    m.add(n::ring("manhole_bolt", bs, [0.0, -r - 38.0, zm], F, 170.0, 10, 24.0, 12.0));
    m.add(c::bar("plate", br, [0.0, -r - 3.0, leg + 0.62 * body], X, F, 170.0, 80.0, 4.0));
    let ag = -0.62; let gx = r * ag.sin(); let gy = -r * ag.cos(); let nx = ag.sin(); let ny = -ag.cos(); let g0 = leg + 0.5 * body; let g1 = leg + 0.86 * body;
    for z in [g0, g1] {
        m.add(rod(`glass_cock${z}`, br, [gx * 0.98, gy * 0.98, z], [gx + 62.0 * nx, gy + 62.0 * ny, z], 13.0, 10));
        m.add(rod(`glass_cock_body${z}`, br, [gx + 62.0 * nx, gy + 62.0 * ny, z - 22.0], [gx + 62.0 * nx, gy + 62.0 * ny, z + 22.0], 19.0, 10));
        m.add(rod(`glass_cock_key${z}`, br, [gx + 62.0 * nx, gy + 62.0 * ny, z], [gx + 105.0 * nx, gy + 105.0 * ny, z], 6.0, 10)); }
    m.add(rod("sight_glass", n::glass(), [gx + 62.0 * nx, gy + 62.0 * ny, g0 + 20.0], [gx + 62.0 * nx, gy + 62.0 * ny, g1 - 20.0], 9.0, 10));
    for q in [-1.0, 1.0] { m.add(rod(`glass_guard${q}`, bs, [gx + 62.0 * nx + q * 20.0 * ny, gy + 62.0 * ny - q * 20.0 * nx, g0 + 20.0], [gx + 62.0 * nx + q * 20.0 * ny, gy + 62.0 * ny - q * 20.0 * nx, g1 - 20.0], 3.0, 10)); }
    m.add(lathe("filler", bo, [0.0, 0.0, top - 0.3 * dome], Z, [[0.0, 0.0], [90.0, 0.0], [90.0, 0.3 * dome + 40.0], [104.0, 0.3 * dome + 44.0], [104.0, 0.3 * dome + 62.0], [0.0, 0.3 * dome + 70.0]], 16));
    m.add(rod("filler_knob", br, [0.0, 0.0, top + 68.0], [0.0, 0.0, top + 88.0], 16.0, 10));
    for q in noz { let side = num(q[2]); let z = num(q[1]); let rn = c::flange(num(q[3])).od / 2.0; let po = [side * reach, 0.0, z];
        m.add(rod(`${q[0]}_stub`, bo, [side * (r - 10.0), 0.0, z], [po[0] - side * (n::flange_len(rn) - 4.0), 0.0, z], rn, 12));
        m.add(n::band(`${q[0]}_pad`, bo, [side * (r - 4.0), 0.0, z], [side, 0.0, 0.0], 0.0, rn + 26.0, 0.0, 12.0, 12));
        m.add(n::flange(`${q[0]}_flange`, bo, po, [side, 0.0, 0.0], rn, 4));
        m.port(q[0], po, [side, 0.0, 0.0], #{ kind: "flange", size: num(q[3]) }); }
    m.add(rod("drain_stub", bo, [0.0, 0.0, leg + 0.2 * dome], [0.0, 0.0, leg - 70.0], 17.0, 10));
    m.add(rod("drain_cock", br, [0.0, -24.0, leg - 100.0], [0.0, 24.0, leg - 100.0], 24.0, 10));
    m.add(n::crate("drain_key", br, [0.0, -34.0, leg - 100.0], 80.0, 10.0, 14.0));
    m.add(rod("drain_plug", br, [0.0, 0.0, leg - 120.0], [0.0, 0.0, leg - 150.0], 14.0, 6));
    m
}
