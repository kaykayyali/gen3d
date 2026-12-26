// An axial fan in a cast ring: two bolted flanges, two feet with bolts, a wire guard over the mouth (-y), a hub with blades set at an angle, and the motor behind it on three arms. The middle of the ring is the origin; the shaft is along y; the feet reach down to z = -(radius + 70).
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "an axial fan in a cast ring with guard, blades and motor",
       units: "mm",
       fields: #{ radius: "of the ring inside (340)", depth: "of the ring (460)", blades: "(6)", guard: "true or false (true)", paint: "of ring and blades (steel)", trim: "of hub and motor (oxblood)" },
       example: #{ radius: 340, depth: 460 } }
}
fn make(s) {
    n::fields(s, ["radius", "depth", "blades", "guard", "paint", "trim"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let R = n::opt(s, "radius", 340.0); let dep = n::opt(s, "depth", 460.0); let nb = n::opt(s, "blades", 6.0).to_int(); let st = n::paint(n::opt(s, "paint", "steel")); let ox = n::paint(n::opt(s, "trim", "oxblood")); let bs = n::bright();
    let y0 = -dep / 2.0; let O = [0.0, y0, 0.0];
    m.add(lathe("casing", st, O, Y, [[R - 12.0, 0.0], [R + 38.0, 0.0], [R + 38.0, 16.0], [R, 20.0], [R, dep - 20.0], [R + 38.0, dep - 16.0], [R + 38.0, dep], [R - 12.0, dep]], 24));
    m.add(n::ring("flange_bolt", bs, O, F, R + 20.0, 12, 24.0, 12.0));
    for sgn in [-1.0, 1.0] {
        m.add(n::cast(`foot${sgn}`, st, [sgn * (R - 60.0), 0.0, -R - 25.0], 150.0, dep, 90.0, 10.0));
        for y in [-dep / 2.0 + 40.0, dep / 2.0 - 40.0] { m.add(n::hex(`foot_bolt${sgn}_${y}`, bs, [sgn * (R - 10.0), y, -R + 20.0], Z, 30.0, 14.0)); } }
    if n::opt(s, "guard", true) {
        for q in [[0.33, "a"], [0.62, "b"], [0.9, "c"]] { let rr = q[0] * R; let p = []; for i in 0..16 { let a = 2.0 * PI() * i.to_float() / 16.0; p.push([rr * a.cos(), y0 - 14.0, rr * a.sin()]); } m.add(loop_tube(`guard_${q[1]}`, bs, p, 4.0, 4)); }
        m.add(rod("guard_boss", bs, [0.0, y0 - 12.0, 0.0], [0.0, y0 - 2.0, 0.0], 0.12 * R, 10));
        for i in 0..8 { let a = PI() / 4.0 * i.to_float() + 0.39; m.add(rod(`guard_stay${i}`, bs, [0.1 * R * a.cos(), y0 - 7.5, 0.1 * R * a.sin()], [(R + 6.0) * a.cos(), y0 - 7.5, (R + 6.0) * a.sin()], 4.0, 4)); } }
    m.add(lathe("hub", ox, [0.0, y0 + 30.0, 0.0], Y, [[0.0, 0.0], [50.0, 0.0], [95.0, 30.0], [95.0, 110.0], [0.0, 110.0]], 14));
    for i in 0..nb {
        let blade = loft(`blade${i}`, st, [[[[-55.0, -4.0], [55.0, -4.0], [55.0, 4.0], [-55.0, 4.0]], 80.0], [[[-0.32 * R, -3.0], [0.32 * R, -3.0], [0.32 * R, 3.0], [-0.32 * R, 3.0]], R - 22.0]]);
        m.add(blade.turned([0.0, 0.0, 0.0], Z, 32.0).moved([0.0, y0 + 85.0, 0.0]).turned([0.0, y0 + 85.0, 0.0], Y, 360.0 * i.to_float() / nb.to_float())); }
    m.add(lathe("motor", ox, [0.0, y0 + 150.0, 0.0], Y, [[0.0, 0.0], [120.0, 0.0], [130.0, 14.0], [130.0, 170.0], [90.0, 215.0], [0.0, 215.0]], 16));
    for i in 0..3 { let a = 2.0 * PI() * i.to_float() / 3.0 + 0.52; m.add(rod(`motor_arm${i}`, st, [120.0 * a.cos(), y0 + 250.0, 120.0 * a.sin()], [R * a.cos(), y0 + 250.0, R * a.sin()], 14.0, 6)); }
    let tx = -(R + 4.0) * 0.7071; let tz = (R + 4.0) * 0.7071;
    m.add(n::cast("terminal", st, [tx - 30.0, 0.0, tz + 30.0], 120.0, 110.0, 90.0, 5.0));
    m.add(c::bar("terminal_lid", n::brass(), [tx - 30.0, -56.0, tz + 30.0], X, F, 96.0, 66.0, 4.0));
    m.add(rod("gland", n::brass(), [tx - 30.0, 0.0, tz + 70.0], [tx - 30.0, 0.0, tz + 100.0], 18.0, 10));
    m.port("power", [tx - 30.0, 0.0, tz + 100.0], Z, #{ kind: "cable", size: 16.0 });
    m
}
