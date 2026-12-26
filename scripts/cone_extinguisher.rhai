// A cone fire extinguisher of the 1920s on its wall bracket: a red cone, point up, with a strap handle, a brass nozzle at
// the point and a striking knob under the base, hung in a black iron bracket with a cup; its instruction plate on the
// cone; a notice plate on the wall above. The wall is at +y, the box's lower edge is z = 0, its middle x = 0.
import "_works" as n;
fn help() {
    #{ role: "archetype", makes: "a cone fire extinguisher on its wall bracket with a notice plate above",
       fits: #{ kind: "wallitem", min: [280, 210, 900], max: [700, 400, 1500], clear: 500, styles: ["industrial", "old works"], ports: [] },
       units: "mm",
       fields: #{ box: "[width, depth, height] (350, 250, 1000)", paint: "of the cone (oxblood)", sign: "true: the notice plate above (true)" },
       example: #{ box: [350, 250, 1000] } }
}
fn make(s) {
    n::fields(s, ["box", "paint", "sign"]);
    let b = n::opt(s, "box", [350.0, 250.0, 1000.0]).map(|x| num(x)); let w = b[0]; let d = b[1]; let h = b[2];
    if w < 280.0 || d < 210.0 || h < 900.0 { throw `the box ${b} is too small for an extinguisher: it takes 280 x 210 x 900`; }
    let rd = n::paint(n::opt(s, "paint", "oxblood")); let ir = n::iron(); let br = n::brass(); let bs = n::bright(); let bn = n::bone(); let sl = n::slate();
    let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0]; let m = model(); let yw = d / 2.0;
    let R = n::lo(92.0, n::lo(0.3 * w, 0.5 * (d - 60.0))); let Hc = 5.6 * R; let z0 = 70.0; let yc = yw - 34.0 - R;      // base radius, height, the base's level, the axis
    // the cone: a rounded base ring, the long taper, a brass collar and nozzle
    m.add(lathe("cone", rd, [0.0, yc, z0], Z, [[0.0, 10.0], [0.75 * R, 0.0], [0.97 * R, 12.0], [R, 34.0], [R, 60.0], [0.97 * R, 66.0], [0.955 * R, 70.0], [0.955 * R, 78.0], [0.97 * R, 82.0], [0.16 * R, Hc - 40.0], [0.0, Hc - 40.0]], 28));
    m.add(lathe("nozzle", br, [0.0, yc, z0 + Hc - 44.0], Z, [[0.0, 0.0], [0.2 * R, 0.0], [0.2 * R, 14.0], [0.13 * R, 18.0], [0.13 * R, 40.0], [0.17 * R, 44.0], [0.17 * R, 52.0], [0.0, 52.0]], 12));
    m.add(lathe("knob", bs, [0.0, yc, z0 + 6.0], [0.0, 0.0, -1.0], [[0.0, 0.0], [0.2 * R, 0.0], [0.2 * R, 16.0], [0.3 * R, 20.0], [0.3 * R, 34.0], [0.0, 38.0]], 12));
    let zh = z0 + 0.36 * Hc; let rh = R * (1.0 - 0.36 * 0.84) + 2.0;                 // the handle on the cone's side
    m.add(tube("handle", ir, [[rh - 4.0, yc, zh + 70.0], [rh + 44.0, yc, zh + 60.0], [rh + 50.0, yc, zh - 50.0], [rh + 8.0, yc, zh - 70.0]], 8.0, 10));
    // the instruction plate: bone enamel, lying on the cone's front, lines of lettering and a roundel
    let tilt = (0.81 * R / (Hc - 122.0)).atan() * 180.0 / PI(); let zp = z0 + 0.42 * Hc; let rp = R * (1.0 - 0.42 * 0.84);
    let plate = [n::crate("plate", bn, [0.0, yc - rp - 1.5, zp], 1.05 * rp, 5.0, 1.9 * R), lathe("plate_roundel", br, [0.0, yc - rp - 3.0, zp + 0.5 * R], F, [[0.0, 0.0], [0.24 * R, 0.0], [0.24 * R, 2.0], [0.2 * R, 3.0], [0.0, 3.0]], 14)];
    for i in 0..5 { plate.push(n::crate(`plate_line${i}`, sl, [0.0, yc - rp - 4.3, zp + 0.1 * R - 0.19 * R * i.to_float()], rp * (0.8 - 0.06 * (i % 2).to_float()), 1.4, 0.07 * R)); }
    for p in plate { m.add(p.turned([0.0, yc - rp, zp], [1.0, 0.0, 0.0], -tilt)); }
    // the bracket: a strap on the wall, a cup under the base, a ring round the cone near its point
    let zb = z0 - 48.0; let ztop = z0 + 0.8 * Hc;
    m.add(n::crate("strap", ir, [0.0, yw - 4.0, (zb + ztop + 60.0) / 2.0], 44.0, 8.0, ztop + 60.0 - zb));
    for z in [zb + 40.0, ztop + 30.0] { m.add(n::hex(`strap_screw${z}`, bs, [0.0, yw - 8.0, z], F, 16.0, 6.0)); }
    m.add(n::crate("cup_arm", ir, [0.0, (yw + yc) / 2.0, zb + 5.0], 40.0, yw - yc + 20.0, 10.0));
    m.add(lathe("cup", ir, [0.0, yc, zb], Z, [[0.34 * R, 0.0], [0.6 * R, 0.0], [0.82 * R, 46.0], [0.76 * R, 46.0], [0.56 * R, 8.0], [0.34 * R, 8.0]], 20));
    let rr = R * (1.0 - 0.8 * 0.84) + 9.0;
    m.add(n::band("top_ring", ir, [0.0, yc, ztop], Z, rr - 5.0, rr + 3.0, -12.0, 12.0, 20)); m.add(n::crate("top_arm", ir, [0.0, (yw + yc + rr) / 2.0, ztop], 40.0, yw - yc - rr + 6.0, 10.0));
    if n::opt(s, "sign", true) && h - (z0 + Hc + 30.0) > 150.0 { let sh = n::lo(170.0, h - (z0 + Hc + 40.0)); let sw = n::lo(w - 40.0, 260.0); let zs = h - sh / 2.0 - 8.0;
        m.add(n::crate("sign", bn, [0.0, yw - 3.0, zs], sw, 6.0, sh)); m.add(n::crate("sign_band", rd, [0.0, yw - 6.6, zs + 0.28 * sh], sw - 24.0, 1.4, 0.26 * sh));
        for i in 0..2 { m.add(n::crate(`sign_line${i}`, sl, [0.0, yw - 6.6, zs - 0.08 * sh - 0.2 * sh * i.to_float()], (sw - 50.0) * (1.0 - 0.3 * i.to_float()), 1.4, 0.09 * sh)); }
        for gx in [-1.0, 1.0] { for gz in [-1.0, 1.0] { m.add(rod(`sign_screw${gx}_${gz}`, bs, [gx * (sw / 2.0 - 12.0), yw - 5.0, zs + gz * (sh / 2.0 - 12.0)], [gx * (sw / 2.0 - 12.0), yw - 9.0, zs + gz * (sh / 2.0 - 12.0)], 4.0, 6)); } } }
    m
}
