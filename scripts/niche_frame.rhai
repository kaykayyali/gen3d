// The steel lining of a niche in a wall: an angle frame round the opening, a sill plate, and a rail along the back to clip pipes to.
// Origin: the middle of the opening's bottom edge on the wall's face, z up; the niche goes back to +y.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "the steel frame of a wall niche: angle round the opening, sill plate, back rail",
       units: "mm",
       fields: #{ size: "[width, height] of the opening ([1800, 800])", depth: "of the niche (200)", paint: "(steel)" },
       example: #{ size: [1800, 800], depth: 200 } }
}
fn make(s) {
    n::fields(s, ["size", "depth", "paint"]);
    let sz = if s.contains("size") { s.size } else { [1800.0, 800.0] }; let w = num(sz[0]); let h = num(sz[1]); let d = n::opt(s, "depth", 200.0);
    if w < 300.0 || h < 300.0 || d < 80.0 { throw "the opening is at least 300 x 300 and 80 deep"; }
    let m0 = n::paint(n::opt(s, "paint", "steel")); let bs = n::bright(); let m = model(); let a = 40.0; let t = 5.0;
    // the angle: one leg on the wall's face, one into the reveal
    for q in [[0.0, -a / 2.0, w + 2.0 * a], [0.0, h + a / 2.0, w + 2.0 * a]] { m.add(n::crate(`face_h${q[1]}`, m0, [q[0], -t / 2.0, q[1]], q[2], t, a)); }
    for sg in [-1.0, 1.0] { m.add(n::crate(`face_v${sg}`, m0, [sg * (w / 2.0 + a / 2.0), -t / 2.0, h / 2.0], a, t, h)); m.add(n::crate(`reveal_v${sg}`, m0, [sg * (w / 2.0 - t / 2.0), a / 2.0, h / 2.0], t, a, h)); }
    m.add(n::crate("sill", m0, [0.0, d / 2.0, t / 2.0], w - 2.0 * t, d, t)); m.add(n::crate("head", m0, [0.0, a / 2.0, h - t / 2.0], w - 2.0 * t, a, t));
    m.add(n::crate("back_rail", m0, [0.0, d - 6.0, 0.86 * h], w - 20.0, 8.0, 36.0));
    for sg in [-1.0, 1.0] { for q in [0.12, 0.5, 0.88] { m.add(n::hex(`screw${sg}_${q}`, bs, [sg * (w / 2.0 + a / 2.0), -t, h * q], [0.0, -1.0, 0.0], 14.0, 5.0)); } }
    for q in [-0.4, -0.13, 0.13, 0.4] { m.add(n::hex(`screw_top${q}`, bs, [w * q, -t, h + a / 2.0], [0.0, -1.0, 0.0], 14.0, 5.0)); m.add(n::hex(`screw_bottom${q}`, bs, [w * q, -t, -a / 2.0], [0.0, -1.0, 0.0], 14.0, 5.0)); }
    m
}
