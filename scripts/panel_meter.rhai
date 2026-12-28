// A round panel meter: a brass case, a bone dial, a hand. Made lying down: z is out of the panel; the back of the case is at z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a round brass panel meter",
       units: "mm",
       fields: #{ radius: "(70)" },
       example: #{ radius: 70 } }
}
fn make(s) {
    n::fields(s, ["radius"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let r = n::opt(s, "radius", 70.0);
    m.add(n::gauge("meter", [0.0, 0.0, 0.5 * r], Z, r));
    m.site("back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [2.0 * r, 2.0 * r]);
    m
}
