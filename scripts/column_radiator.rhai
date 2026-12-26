// A cast-iron column radiator: sections of two columns each, nippled together top and bottom, on two pairs of feet, with a wheel valve at one end and an air cock at the other.
// Origin: the middle of the floor under it, z up; its length lies along x, the wall is behind (+y).
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a cast-iron column radiator: sections of two columns, feet, wheel valve, air cock",
       units: "mm",
       fields: #{ length: "(560)", height: "top of the sections over the floor (920)", depth: "(170)", feet: "height of the feet (80)", paint: "(bone)", trim: "valve and air cock (brass)", feed: "[x, y, rise] where the flow pipe comes down on it and how far over the top it ends (120): an angle valve there on the top header (none: a wheel valve at the end)" },
       example: #{ length: 560, height: 920, depth: 170 } }
}
fn make(s) {
    n::fields(s, ["length", "height", "depth", "feet", "paint", "trim", "feed"]);
    let l = n::opt(s, "length", 560.0); let h = n::opt(s, "height", 920.0); let d = n::opt(s, "depth", 170.0); let ft = n::opt(s, "feet", 80.0);
    if l < 180.0 || h < 300.0 + ft || d < 90.0 { throw "length is at least 180, height 300 over the feet, depth 90"; }
    let m0 = n::paint(n::opt(s, "paint", "bone")); let tr = n::paint(n::opt(s, "trim", "brass")); let X = [1.0, 0.0, 0.0]; let Z = [0.0, 0.0, 1.0];
    let m = model(); let k = n::hi(3.0, ((l - 30.0) / 58.0).floor()).to_int(); let p = (l - 30.0) / k.to_float(); let rc = n::lo(0.24 * d, 0.46 * p); let yc = d / 2.0 - rc - 4.0; let zh = 0.9 * rc + 6.0;
    let x0 = -l / 2.0 + 15.0 + p / 2.0; let hh = h - ft;
    for i in 0..k { let x = x0 + p * i.to_float();
        for sg in [-1.0, 1.0] { m.add(lathe(`column${i}_${sg}`, m0, [x, sg * yc, ft], Z, [[0.0, 0.0], [0.7 * rc, 0.0], [rc, 0.35 * rc], [rc, hh - 0.5 * rc], [0.7 * rc, hh - 0.12 * rc], [0.0, hh]], 10)); }
 }
    for q in [ft + zh, h - zh] { m.add(rod(`header${q}`, m0, [-l / 2.0 + 15.0, 0.0, q], [l / 2.0 - 15.0, 0.0, q], 0.62 * rc, 10));
        for sg in [-1.0, 1.0] { m.add(n::hex(`plug${q}_${sg}`, m0, [sg * (l / 2.0 - 15.0), 0.0, q], [sg, 0.0, 0.0], 1.5 * rc, 12.0)); } }
    for sg in [-1.0, 1.0] { let x = x0 + (if sg < 0.0 { 0.0 } else { p * (k - 1).to_float() });
        for e in [-1.0, 1.0] { m.add(lathe(`foot${sg}_${e}`, m0, [x, e * yc, 0.0], Z, [[0.0, 0.0], [1.1 * rc, 0.0], [1.1 * rc, 8.0], [0.5 * rc, 0.5 * ft], [0.75 * rc, ft + 2.0], [0.0, ft + 2.0]], 10)); } }
    // the valve where the flow comes in, at the top of one end; the air cock at the other
    let vx = -l / 2.0 + 3.0; let vz = h - zh;
    if s.contains("feed") { let fx = num(s.feed[0]); let fy = num(s.feed[1]); let rv = 0.5 * rc + 4.0; let rise = if s.feed.len() > 2 { n::hi(100.0, num(s.feed[2])) } else { 120.0 };
        m.add(rod("feed_body", tr, [fx, fy, vz], [fx, fy, h + rise], rv, 10)); m.add(n::hex("feed_union", tr, [fx, fy, h + rise - 22.0], Z, 2.6 * rv, 20.0)); m.add(lathe("feed_valve", tr, [fx, fy, h + 26.0], Z, [[0.0, 0.0], [1.5 * rv, 0.0], [1.8 * rv, 12.0], [1.8 * rv, 44.0], [1.5 * rv, 56.0], [0.0, 56.0]], 10));
        if fy.abs() > 2.0 { m.add(rod("feed_arm", tr, [fx, fy, vz], [fx, 0.0, vz], rv, 10)); }
        let sd = if fx < 0.0 { -1.0 } else { 1.0 }; m.add(rod("feed_bonnet", tr, [fx, fy, h + 54.0], [fx + sd * (rv + 44.0), fy, h + 54.0], 8.0, 10));
        m.add(lathe("feed_wheel", tr, [fx + sd * (rv + 44.0), fy, h + 54.0], [sd, 0.0, 0.0], [[0.0, 0.0], [24.0, 0.0], [28.0, 4.0], [24.0, 9.0], [0.0, 9.0]], 10));
        m.add(rod("air_cock", tr, [l / 2.0 - 4.0, 0.0, vz], [l / 2.0 + 14.0, 0.0, vz], 6.0, 10)); m.add(n::crate("air_cock_key", tr, [l / 2.0 + 16.0, 0.0, vz], 4.0, 5.0, 18.0));
        m.port("in", [fx, fy, h + rise], Z, #{ kind: "pipe", size: 2.0 * rv }); return m; }
    m.add(rod("valve_body", tr, [vx - 44.0, 0.0, vz], [vx, 0.0, vz], 0.5 * rc + 4.0, 10)); m.add(rod("valve_bonnet", tr, [vx - 24.0, 0.0, vz], [vx - 24.0, -0.5 * rc - 34.0, vz], 9.0, 10));
    m.add(lathe("valve_wheel", tr, [vx - 24.0, -0.5 * rc - 34.0, vz], [0.0, -1.0, 0.0], [[0.0, 0.0], [26.0, 0.0], [30.0, 4.0], [26.0, 9.0], [0.0, 9.0]], 10));
    m.add(rod("air_cock", tr, [l / 2.0 - 4.0, 0.0, vz], [l / 2.0 + 14.0, 0.0, vz], 6.0, 10)); m.add(n::crate("air_cock_key", tr, [l / 2.0 + 16.0, 0.0, vz], 4.0, 5.0, 18.0));
    m.port("in", [vx - 44.0, 0.0, vz], [-1.0, 0.0, 0.0], #{ kind: "pipe", size: rc + 8.0 });
    m
}
