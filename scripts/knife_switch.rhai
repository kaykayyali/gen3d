// A knife switch for a slate panel: a bone base, two brass jaws, a copper blade on its hinge and a bone grip; open swings the blade out. Made lying down: z is out of the panel, y is up it, the base lies on z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a knife switch: base, jaws, blade and grip",
       units: "mm",
       fields: #{ open: "degrees the blade is swung out (0)", length: "of the base (130)" },
       example: #{ open: 0 } }
}
fn make(s) {
    n::fields(s, ["open", "length"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let a = n::opt(s, "open", 0.0); let l = n::opt(s, "length", 130.0); let k = l / 130.0; let bo = n::bone(); let br = n::brass();
    let dl = detail_level();
    if dl >= 1 {
        m.add(n::cast("base", bo, [0.0, 0.0, 6.0], 46.0 * k, l, 12.0, 2.5));
    } else {
        m.add(n::crate("base", bo, [0.0, 0.0, 6.0], 46.0 * k, l, 12.0));
    }
    m.add(n::sq("jaw_top", br, [0.0, 44.0 * k, 11.0], [0.0, 44.0 * k, 37.0], 20.0 * k)); m.add(n::sq("jaw_low", br, [0.0, -44.0 * k, 11.0], [0.0, -44.0 * k, 37.0], 20.0 * k));
    let hinge = [0.0, -44.0 * k, 30.0];
    m.add(n::crate("blade", n::copper(), [0.0, 6.0 * k, 30.0], 5.0, 112.0 * k, 18.0).turned(hinge, X, a));
    m.add(rod("grip", bo, [0.0, 56.0 * k, 36.0], [0.0, 56.0 * k, 78.0], 9.0 * k, if dl >= 2 { 16 } else { 10 }).turned(hinge, X, a));
    m.site("back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [46.0 * k, l]);
    m
}
