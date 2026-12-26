// A fire hose cabinet of sheet steel on a wall: a carcass with a framed door, a round glass in a brass ring to see the hose is there, hinges, a turn handle, a plate.
// Origin: the middle of the bottom, z up; the door looks to the front (-y), the wall is behind (+y).
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a fire hose cabinet on a wall: steel carcass, framed door with a round glass, hinges, handle, plate",
       units: "mm",
       fields: #{ size: "[width, depth, height] ([320, 200, 600])", paint: "(oxblood)", trim: "(brass)" },
       example: #{ size: [320, 200, 600] } }
}
fn make(s) {
    n::fields(s, ["size", "paint", "trim"]);
    let sz = if s.contains("size") { s.size } else { [320.0, 200.0, 600.0] }; let w = num(sz[0]); let d = num(sz[1]); let h = num(sz[2]);
    if w < 200.0 || d < 100.0 || h < 300.0 { throw "size is at least 200 x 100 x 300"; }
    let m0 = n::paint(n::opt(s, "paint", "oxblood")); let tr = n::paint(n::opt(s, "trim", "brass")); let F = [0.0, -1.0, 0.0]; let X = [1.0, 0.0, 0.0]; let Z = [0.0, 0.0, 1.0];
    let m = model(); let yf = -d / 2.0;
    let rg = 0.26 * w; let zc = 0.62 * h;
    // the carcass is a box of 3 mm sheet, open to the door; the door has a round opening behind its glass, so the hose shows
    let room = n::crate("room", m0, [0.0, 4.0 - 6.0, h / 2.0], w - 6.0, d - 8.0 - 6.0, h - 6.0);
    m.add(cut(n::crate("carcass", m0, [0.0, 4.0, h / 2.0], w, d - 8.0, h), [room]));
    let eye = rod("eye", m0, [0.0, yf - 6.0, zc], [0.0, yf + 12.0, zc], rg - 5.0, 24);
    m.add(cut(n::crate("door", m0, [0.0, yf + 2.0, h / 2.0], w - 16.0, 8.0, h - 16.0), [eye]));
    // the hose, flat canvas rolled on itself, hung on a peg behind the glass
    let rh = (0.36 * w).min(0.5 * (d - 40.0) + 60.0);
    m.add(lathe("hose", n::lagging(), [0.0, yf + 22.0, zc - 0.1 * rh], F, [[0.25 * rh, 0.0], [rh, 0.0], [rh, -(d - 60.0).min(70.0)], [0.25 * rh, -(d - 60.0).min(70.0)]], 24));
    m.add(rod("hose_peg", n::steel(), [0.0, yf + 20.0, zc - 0.1 * rh], [0.0, d / 2.0 - 5.0, zc - 0.1 * rh], 0.22 * rh, 12));
    for sg in [-1.0, 1.0] { m.add(n::crate(`door_stile${sg}`, m0, [sg * (w / 2.0 - 24.0), yf - 3.0, h / 2.0], 26.0, 6.0, h - 30.0)); m.add(n::crate(`door_rail${sg}`, m0, [0.0, yf - 3.0, h / 2.0 + sg * (h / 2.0 - 28.0)], w - 74.0, 6.0, 26.0)); }
    m.add(lathe("glass_ring", tr, [0.0, yf - 2.0, zc], F, [[rg - 4.0, 0.0], [rg + 12.0, 0.0], [rg + 12.0, 5.0], [rg + 6.0, 9.0], [rg - 4.0, 9.0]], 20));
    m.add(lathe("glass", n::glass(), [0.0, yf - 2.0, zc], F, [[0.0, 2.0], [rg - 3.0, 2.0], [rg - 3.0, 6.0], [0.0, 6.0]], 20));
    m.add(n::ring("glass_screw", n::bright(), [0.0, yf - 10.0, zc], F, rg + 1.0, 6, 8.0, 4.0));
    for q in [0.2, 0.8] { m.add(rod(`hinge${q}`, n::steel(), [-w / 2.0 + 4.0, yf - 4.0, h * q - 26.0], [-w / 2.0 + 4.0, yf - 4.0, h * q + 26.0], 6.0, 10)); }
    m.add(rod("handle_boss", tr, [w / 2.0 - 24.0, yf - 5.0, 0.42 * h], [w / 2.0 - 24.0, yf - 20.0, 0.42 * h], 9.0, 10)); m.add(n::crate("handle", tr, [w / 2.0 - 24.0, yf - 22.0, 0.42 * h - 22.0], 12.0, 6.0, 60.0));
    m.add(n::crate("plate", tr, [0.0, yf - 1.0, 0.24 * h], 0.5 * w, 3.0, 0.09 * h));
    for sg in [-1.0, 1.0] { m.add(n::crate(`lug${sg}`, n::steel(), [sg * (w / 2.0 - 30.0), d / 2.0 - 3.5, h + 14.0], 40.0, 6.0, 34.0)); m.add(n::hex(`lug_bolt${sg}`, n::bright(), [sg * (w / 2.0 - 30.0), d / 2.0 - 6.0, h + 18.0], F, 17.0, 7.0)); }
    m
}
