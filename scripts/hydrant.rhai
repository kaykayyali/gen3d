// A fire hydrant valve on the end of a pipe that comes down a wall: the valve in the drop, a bend to the front, the hose coupling with its lugs, a cap on a chain.
// Origin: the end of the pipe that feeds it, z up; the outlet looks to the front (-y), the wall is behind (+y).
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a wall hydrant: valve in the drop, bend to the front, hose coupling with a cap on a chain",
       units: "mm",
       fields: #{ pipe: "outer diameter of the feed (100)", paint: "(oxblood)", trim: "wheel, coupling and cap (brass)" },
       example: #{ pipe: 100 } }
}
fn make(s) {
    n::fields(s, ["pipe", "paint", "trim"]);
    let r = n::opt(s, "pipe", 100.0) / 2.0; if r < 20.0 || r > 90.0 { throw "pipe is 40 to 180 across"; }
    let m0 = n::paint(n::opt(s, "paint", "oxblood")); let tr = n::paint(n::opt(s, "trim", "brass")); let F = [0.0, -1.0, 0.0]; let D = [0.0, 0.0, -1.0];
    let m = model(); let vl = n::valve_len(r); let R = 1.5 * r; let zb = -vl - R - 8.0;
    m.add(n::valve("valve", [0.0, 0.0, -vl / 2.0], D, F, r, m0, tr));
    let e = c::elbows([[0.0, 0.0, -vl + 2.0], [0.0, 0.0, zb], [0.0, -R - 0.6 * r, zb]], R);
    m.add(tube("bend", m0, e.path, r, 16));
    let o = [0.0, -R - 0.6 * r, zb];
    m.add(lathe("coupling", tr, o, F, [[0.0, -1.0], [r + 4.0, -1.0], [r + 4.0, 10.0], [r + 14.0, 10.0], [r + 14.0, 34.0], [r + 6.0, 38.0], [r + 6.0, 52.0], [0.0, 52.0]], 16));
    for sg in [-1.0, 1.0] { m.add(c::bar(`lug${sg}`, tr, [sg * (r + 19.0), o[1] - 22.0, zb], F, [1.0, 0.0, 0.0], 20.0, 16.0, 14.0)); }
    m.add(lathe("cap", tr, n::at(o, F, 52.0), F, [[0.0, -1.0], [r + 10.0, -1.0], [r + 10.0, 16.0], [0.4 * r, 22.0], [0.4 * r, 34.0], [0.0, 34.0]], 16));
    m.add(tube("cap_chain", n::bright(), [[0.0, o[1] - 80.0, zb + 0.4 * r], [0.0, o[1] - 70.0, zb + r + 30.0], [0.0, o[1] + 20.0, zb + r + 14.0], [0.0, -r - 2.0, zb + R]], 2.5, 10));
    m.port("in", [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], #{ kind: "pipe", size: 2.0 * r });
    m
}
