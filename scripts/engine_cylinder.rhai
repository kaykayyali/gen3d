// One cylinder of an upright oil engine: water jacket with foot and head flanges, a head with eight studs, the injector, two valves with springs, rockers on posts and push rods down the working side (-y), an exhaust stub and two water stubs to the back (+y). Stands on z = 0 (the top of the crankcase).
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "an engine cylinder with head, injector and valve gear",
       units: "mm",
       fields: #{ radius: "of the jacket (150)", height: "of the jacket (430)", head: "height of the head (115)", rods: "how far below the foot the push rods end (20)", rod_y: "where they end, y (-190)", exhaust: "y where the exhaust stub ends (330)", water: "[y of the inlet stub, y of the outlet stub] (250, 200)", paint: "of the jacket (steel)", trim: "of the head (oxblood)" },
       example: #{ radius: 150, height: 430 } }
}
fn make(s) {
    n::fields(s, ["radius", "height", "head", "rods", "rod_y", "exhaust", "water", "paint", "trim"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let r = n::opt(s, "radius", 150.0); let hc = n::opt(s, "height", 430.0); let hh = n::opt(s, "head", 115.0); let rz = n::opt(s, "rods", 20.0); let ry = n::opt(s, "rod_y", -190.0); let ey = n::opt(s, "exhaust", 330.0);
    let st = n::paint(n::opt(s, "paint", "steel")); let ox = n::paint(n::opt(s, "trim", "oxblood")); let bs = n::bright(); let br = n::brass(); let cu = n::copper();
    m.add(lathe("jacket", st, [0.0, 0.0, 0.0], Z, [[0.0, 0.0], [r + 40.0, 0.0], [r + 40.0, 26.0], [r + 6.0, 30.0], [r, 44.0], [r, 0.45 * hc], [r + 8.0, 0.45 * hc + 4.0], [r + 8.0, 0.45 * hc + 26.0], [r, 0.45 * hc + 30.0], [r, hc - 44.0], [r + 6.0, hc - 30.0], [r + 34.0, hc - 26.0], [r + 34.0, hc], [0.0, hc]], 20));
    m.add(n::ring("foot_nut", bs, [0.0, 0.0, 26.0], Z, r + 22.0, 8, 27.0, 14.0));
    m.add(lathe("head", ox, [0.0, 0.0, hc], Z, [[0.0, 0.0], [r + 34.0, 0.0], [r + 34.0, 24.0], [r + 4.0, 30.0], [r - 6.0, hh - 14.0], [r - 30.0, hh], [0.0, hh]], 20));
    m.add(n::ring("head_nut", bs, [0.0, 0.0, hc + 24.0], Z, r + 18.0, 8, 27.0, 15.0));
    let zr = hc + hh;
    m.add(lathe("injector", br, [0.0, 0.0, zr], Z, [[0.0, 0.0], [26.0, 0.0], [26.0, 30.0], [16.0, 36.0], [16.0, 80.0], [22.0, 84.0], [22.0, 100.0], [8.0, 106.0], [0.0, 106.0]], 10));
    for sx in [-1.0, 1.0] { let nm = if sx < 0.0 { "in" } else { "ex" }; let xv = sx * 78.0;
        m.add(n::spring(`valve_spring_${nm}`, bs, [xv, 45.0, zr], 17.0, 3.5, 66.0, 4.0));
        m.add(rod(`valve_cap_${nm}`, bs, [xv, 45.0, zr + 62.0], [xv, 45.0, zr + 72.0], 21.0, 10));
        m.add(c::bar(`rocker_${nm}`, st, [xv, -30.0, zr + 86.0], Y, Z, 190.0, 26.0, 22.0));
        m.add(rod(`pushrod_${nm}`, bs, [xv, -118.0, zr + 80.0], [xv, ry, -rz], 7.0, 6));
        m.add(n::cast(`rocker_post_${nm}`, ox, [xv, -30.0, zr + 39.0], 34.0, 50.0, 78.0, 5.0)); }
    m.add(rod("rocker_shaft", bs, [-110.0, -30.0, zr + 86.0], [110.0, -30.0, zr + 86.0], 9.0, 10));
    m.add(rod("exhaust_stub", n::iron(), [60.0, r - 30.0, hc + 55.0], [60.0, ey, hc + 55.0], 42.0, 14));
    m.add(n::band("exhaust_stub_flange", n::iron(), [60.0, r + 2.0, hc + 55.0], Y, 0.0, 66.0, 0.0, 14.0, 14));
    let wy = n::opt(s, "water", [250.0, 200.0]);
    m.add(tube("water_out", cu, [[-70.0, 90.0, zr - 10.0], [-70.0, 150.0, zr + 150.0], [-70.0, num(wy[1]), zr + 180.0]], 13.0, 10));
    m.add(tube("water_in", cu, [[0.0, r - 10.0, 80.0], [0.0, num(wy[0]), 80.0], [0.0, num(wy[0]), -20.0]], 13.0, 10));
    m.report("top", zr); m.report("injector", [0.0, 0.0, zr + 100.0]); m.report("exhaust", [60.0, ey, hc + 55.0]); m.report("water_out", [-70.0, num(wy[1]), zr + 180.0]); m.report("water_in", [0.0, num(wy[0]), -20.0]);
    m
}
