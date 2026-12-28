// The camshaft housing along the working side of an engine: a cast box with an end cover each side, the fuel pump block on it with one plunger a cylinder. Its back (+y) lies on the crankcase at y = 0; stands on z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a camshaft housing with a fuel pump block and plungers",
       units: "mm",
       fields: #{ length: "(760)", depth: "(110)", height: "(130)", plungers: "list of x on the pump block ([-60, 60])", paint: "(steel)" },
       example: #{ length: 760 } }
}
fn make(s) {
    n::fields(s, ["length", "depth", "height", "plungers", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let l = n::opt(s, "length", 760.0); let d = n::opt(s, "depth", 110.0); let h = n::opt(s, "height", 130.0); let st = n::paint(n::opt(s, "paint", "steel"));
    m.add(slab("cam_box", st, l, d, h, 14.0, 5.0).moved([0.0, -d / 2.0, 0.0]));
    for x in [-l / 2.0, l / 2.0 - 16.0] { m.add(n::drum(`cam_end${x}`, st, [x - 6.0, -d / 2.0, h / 2.0], X, 40.0, 0.0, 28.0, 12)); }
    m.add(n::cast("fuel_pump", n::brass(), [0.0, -d / 2.0 - 7.0, h + 58.0], 210.0, 80.0, 120.0, 6.0));
    let py = -d / 2.0 - 7.0; let br = n::brass(); let bs = n::bright();
    m.add(n::cast("fuel_pump_lid", br, [0.0, py, h + 123.0], 222.0, 92.0, 10.0, 3.0));
    m.add(n::corners("fuel_pump_lid_screw", bs, [0.0, py, h + 128.0], X, Y, Z, 196.0, 66.0, 10.0, 4.0));
    m.add(n::band("fuel_pump_sight_bezel", br, [-55.0, py - 40.0, h + 60.0], F, 0.0, 22.0, 0.0, 7.0, 10));
    m.add(rod("fuel_pump_sight_glass", n::glass(), [-55.0, py - 45.0, h + 60.0], [-55.0, py - 49.0, h + 60.0], 15.0, 10));
    m.add(rod("fuel_pump_bleed", br, [70.0, py - 40.0, h + 85.0], [70.0, py - 58.0, h + 85.0], 7.0, 6));
    m.add(n::sq("fuel_pump_bleed_key", br, [70.0, py - 54.0, h + 72.0], [70.0, py - 54.0, h + 98.0], 6.0));
    m.add(c::bar("fuel_pump_plate", bs, [45.0, py - 41.0, h + 40.0], X, F, 70.0, 26.0, 2.0));
    let k = 0; for xx in n::opt(s, "plungers", [-60.0, 60.0]) { k += 1; let x = num(xx); m.add(rod(`fuel_plunger${k}`, n::bright(), [x, -d / 2.0 - 7.0, h + 116.0], [x, -d / 2.0 - 7.0, h + 156.0], 15.0, 10)); }
    m
}
