// A portal frame of rolled channel for a narrow service lane cut through rock: two legs against the walls, a beam under the roof, knee plates, base plates bolted to the floor.
// It stands across the lane: x across, y along the lane, z up, the floor at 0, its middle at x 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a steel portal frame across a service lane: two channel legs, a beam, knee plates and base plates",
       units: "mm",
       fields: #{ span: "between the two walls (1000)", height: "top of the beam (3000)", width: "of the channel along the lane (100)", depth: "of the legs out from the wall, and of the beam (80, beam 100)", paint: "(steel)" },
       example: #{ span: 1000, height: 3000 } }
}
fn make(s) {
    n::fields(s, ["span", "height", "width", "depth", "paint"]);
    let sp = n::opt(s, "span", 1000.0); let ht = n::opt(s, "height", 3000.0); let w = n::opt(s, "width", 100.0); let dp = n::opt(s, "depth", 80.0); let bd = dp + 20.0;
    if sp < 4.0 * dp || ht < 6.0 * bd { throw "span is at least four leg depths and height six beam depths"; }
    let m0 = n::paint(n::opt(s, "paint", "steel")); let bs = n::bright(); let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let t = 9.0;
    let m = model(); let lz = ht - bd;
    for sg in [-1.0, 1.0] { let xw = sg * sp / 2.0;                    // the wall's face
        m.add(c::bar(`leg${sg}_web`, m0, [xw - sg * t / 2.0, 0.0, lz / 2.0 + 5.0], Z, X, lz - 10.0, w, t));
        for e in [-1.0, 1.0] { m.add(c::bar(`leg${sg}_flange${e}`, m0, [xw - sg * dp / 2.0, e * (w / 2.0 - t / 2.0), lz / 2.0 + 5.0], Z, X, lz - 10.0, t, dp)); }
        m.add(c::bar(`leg${sg}_base`, m0, [xw - sg * (dp / 2.0 + 15.0), 0.0, 6.0], X, Y, dp + 30.0, 12.0, w + 70.0));
        for e in [-1.0, 1.0] { m.add(n::hex(`leg${sg}_anchor${e}`, bs, [xw - sg * (dp / 2.0 + 10.0), e * (w / 2.0 + 20.0), 12.0], Z, 24.0, 12.0)); }
        // knee plate: a triangle between leg and beam, on the channel's back
        let kx = xw - sg * dp; let g = 2.6 * dp;
        m.add(loft(`knee${sg}`, m0, [[[[kx, lz], [kx - sg * g, lz], [kx, lz - g]], -t / 2.0], [[[kx, lz], [kx - sg * g, lz], [kx, lz - g]], t / 2.0]]).turned([0.0, 0.0, 0.0], X, 90.0));
        for q in [[0.25, 0.25], [0.6, 0.18], [0.18, 0.6]] { m.add(n::hex(`knee${sg}_rivet${q[0]}`, bs, [kx - sg * g * q[0], -t / 2.0, lz - g * q[1]], [0.0, -1.0, 0.0], 20.0, 8.0)); }
        for q in [0.2, 0.5, 0.8] { m.add(n::hex(`leg${sg}_cleat${q}`, bs, [xw - sg * dp, 0.0, lz * q], [-sg, 0.0, 0.0], 22.0, 9.0)); }
    }
    m.add(c::bar("beam_web", m0, [0.0, 0.0, ht - t / 2.0], X, Y, sp, t, w));
    for e in [-1.0, 1.0] { m.add(c::bar(`beam_flange${e}`, m0, [0.0, e * (w / 2.0 - t / 2.0), ht - bd / 2.0], X, Y, sp, bd, t)); }
    m
}
