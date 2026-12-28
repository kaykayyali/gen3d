// The air vessel of a pump: a tall column on a bolted foot with a domed brass cap, and a pressure gauge on a syphon at its front (-y). Stands on z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a tall pump air vessel with a brass cap and a gauge",
       units: "mm",
       fields: #{ radius: "(80)", height: "(900)", gauge: "true or false (true)", paint: "(oxblood)" },
       example: #{ radius: 80, height: 900 } }
}
fn make(s) {
    n::fields(s, ["radius", "height", "gauge", "paint"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let ra = n::opt(s, "radius", 80.0); let ha = n::opt(s, "height", 900.0); let ox = n::paint(n::opt(s, "paint", "oxblood")); let br = n::brass();
    m.add(lathe("column", ox, [0.0, 0.0, 0.0], Z, [[0.0, 0.0], [ra + 30.0, 0.0], [ra + 30.0, 18.0], [ra, 26.0], [ra, ha - 150.0], [ra + 6.0, ha - 146.0], [ra + 6.0, ha - 126.0], [ra, ha - 122.0], [0.0, ha - 122.0]], 18));
    m.add(lathe("cap", br, [0.0, 0.0, ha - 124.0], Z, [[0.0, 0.0], [ra + 2.0, 0.0], [ra + 2.0, 30.0], [0.85 * ra, 70.0], [0.5 * ra, 100.0], [16.0, 112.0], [16.0, 130.0], [26.0, 134.0], [26.0, 150.0], [0.0, 150.0]], 18));
    m.add(n::ring("foot_bolt", n::bright(), [0.0, 0.0, 18.0], Z, ra + 15.0, 6, 19.0, 10.0));
    if n::opt(s, "gauge", true) { let gz = 0.5 * ha;
        m.add(tube("gauge_syphon", n::copper(), [[0.0, -ra + 4.0, gz], [0.0, -ra - 40.0, gz], [0.0, -ra - 40.0, gz + 30.0], [-26.0, -ra - 40.0, gz + 50.0], [0.0, -ra - 40.0, gz + 70.0], [0.0, -ra - 40.0, gz + 100.0]], 5.0, 5));
        m.add(n::gauge("gauge", [0.0, -ra - 54.0, gz + 146.0], F, 48.0)); }
    m
}
