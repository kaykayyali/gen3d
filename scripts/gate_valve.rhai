// A flanged gate valve of the old kind: body, bolted bonnet, rising stem, a handwheel with four spokes, a bolted flange joint at each end. Its middle is the origin; the pipe runs along x; the wheel looks to -y. (The same valve inside a run: service_run, field valves.)
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ makes: "a flanged gate valve with a handwheel",
       units: "mm",
       fields: #{ size: "outer diameter of the pipe (110)", paint: "of the body (oxblood)", trim: "of the wheel (brass)" },
       example: #{ size: 110 } }
}
fn make(s) {
    n::fields(s, ["size", "paint", "trim"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let r = n::opt(s, "size", 110.0) / 2.0;
    m.add(n::valve("valve", [0.0, 0.0, 0.0], X, F, r, n::paint(n::opt(s, "paint", "oxblood")), n::paint(n::opt(s, "trim", "brass"))));
    m.add(rod("stub", n::paint(n::opt(s, "paint", "oxblood")), [-n::valve_len(r) / 2.0 - 60.0, 0.0, 0.0], [n::valve_len(r) / 2.0 + 60.0, 0.0, 0.0], r, 16));
    m.report("length", n::valve_len(r));
    m
}
