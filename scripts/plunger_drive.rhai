// The working end of a plunger pump: a barrel on a bolted foot with a brass gland, the plunger rod and crosshead, an A frame over it carrying a crank disc and a belt pulley on one shaft with two bearings and oil cups, and the connecting rod. The barrel stands on z = 0; the crank shaft is along y. Report pulley: [y of its belt, height of the shaft, radius].
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a pump barrel with plunger, A frame, crank disc and pulley",
       units: "mm",
       fields: #{ radius: "of the barrel (90)", height: "of the barrel (500)", frame: "crank shaft above the barrel (330)", pulley: "radius (165)", pulley_side: "1: the pulley is at +y, -1: at -y (1)", paint: "of barrel and disc (steel)", trim: "of frame and pulley (oxblood)" },
       example: #{ radius: 90, height: 500 } }
}
fn make(s) {
    n::fields(s, ["radius", "height", "frame", "pulley", "pulley_side", "paint", "trim"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let rp = n::opt(s, "radius", 90.0); let hp = n::opt(s, "height", 500.0); let zk = hp + n::opt(s, "frame", 330.0); let rpu = n::opt(s, "pulley", 165.0); let e = n::opt(s, "pulley_side", 1.0);
    let st = n::paint(n::opt(s, "paint", "steel")); let ox = n::paint(n::opt(s, "trim", "oxblood")); let bs = n::bright(); let br = n::brass(); let rk = 1.45 * rp;
    m.add(lathe("barrel", st, [0.0, 0.0, 0.0], Z, [[0.0, 0.0], [rp + 36.0, 0.0], [rp + 36.0, 22.0], [rp, 30.0], [rp, hp - 30.0], [rp + 28.0, hp - 22.0], [rp + 28.0, hp], [0.0, hp]], 20));
    m.add(n::ring("barrel_bolt", bs, [0.0, 0.0, 22.0], Z, rp + 20.0, 6, 24.0, 12.0));
    m.add(lathe("gland", br, [0.0, 0.0, hp], Z, [[0.0, 0.0], [56.0, 0.0], [56.0, 16.0], [36.0, 20.0], [36.0, 60.0], [0.0, 60.0]], 12));
    for q in [-1.0, 1.0] {
        m.add(rod(`leg_a${q}`, ox, [-1.55 * rp, q * rp, 0.0], [-40.0, q * rp, zk], 20.0, 10));
        m.add(rod(`leg_b${q}`, ox, [1.55 * rp, q * rp, 0.0], [40.0, q * rp, zk], 20.0, 10));
        m.add(n::cast(`bearing${q}`, ox, [0.0, q * rp, zk], 130.0, 50.0, 90.0, 8.0));
        m.add(n::oilcup(`oilcup${q}`, [0.0, q * rp, zk + 45.0], 13.0)); }
    m.add(rod("crank_shaft", bs, [0.0, -e * (rp + 40.0), zk], [0.0, e * (rp + 60.0), zk], 22.0, 10));
    m.add(n::drum("crank_disc", st, [0.0, -e * 30.0 - 13.0, zk], Y, rk, 0.0, 26.0, 20));
    m.add(rod("crank_pin", bs, [0.62 * rk, -e * 34.0, zk], [0.62 * rk, e * 22.0, zk], 13.0, 10));
    m.add(rod("connecting_rod", bs, [0.62 * rk, e * 12.0, zk], [0.0, e * 12.0, hp + 130.0], 12.0, 10));
    m.add(rod("plunger_rod", bs, [0.0, 0.0, hp + 50.0], [0.0, 0.0, hp + 150.0], 16.0, 10));
    m.add(n::crate("crosshead", st, [0.0, e * 6.0, hp + 130.0], 60.0, 46.0, 44.0));
    let yb = e * (rp + 35.0);
    m.add(lathe("pulley", ox, [0.0, yb - 26.0, zk], Y, [[0.0, 0.0], [rpu, 0.0], [rpu + 6.0, 6.0], [rpu, 12.0], [rpu, 40.0], [rpu + 6.0, 46.0], [rpu, 52.0], [0.0, 52.0]], 24));
    m.report("pulley", [yb, zk, rpu]);
    m
}
