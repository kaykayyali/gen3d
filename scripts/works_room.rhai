// A machine room put together from a plan: each machine is a generator stood at its place and turned, each service run a call of service_run along its given line. Nothing is routed or moved here: the plan says where things are (a surveyor, or plan/plant.py from a rooms file). shell is a stand-in of floor and walls for a picture, never for a package.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "scene", makes: "a machine room from a plan: machines at their places and service runs along given lines",
       units: "mm",
       fields: #{ machines: "list of #{ name, gen, spec, at: [x, y, z], turn: degrees about z }", runs: "list of #{ name, ...the fields of service_run }", shell: "list of [x0, y0, z0, x1, y1, z1]: plain concrete boxes as stand-in for floor and walls" },
       example: #{ machines: [#{ name: "winch", gen: "hand_winch", spec: #{}, at: [0, 0, 0], turn: 0 }], runs: [#{ name: "W1", kind: "pipe", size: 60, points: [[600, 0, 0], [600, 0, 1200], [-800, 0, 1200]] }] } }
}
fn make(s) {
    n::fields(s, ["machines", "runs", "shell"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    for q in n::opt(s, "machines", []) { let t = if q.contains("turn") { num(q.turn) } else { 0.0 }; let a = q.at;
        m.place(q.name, gen(q.gen, q.spec).turned([0.0, 0.0, 0.0], Z, t).moved([num(a[0]), num(a[1]), num(a[2])])); }
    for q in n::opt(s, "runs", []) { let sp = #{}; for k in q.keys() { if k != "name" { sp[k] = q[k]; } } m.place(q.name, gen("service_run", sp)); }
    let k = 0; for b in n::opt(s, "shell", []) { k += 1; let x0 = num(b[0]); let y0 = num(b[1]); let z0 = num(b[2]); let x1 = num(b[3]); let y1 = num(b[4]); let z1 = num(b[5]);
        m.add(n::crate(`shell${k}`, n::concrete(), [(x0 + x1) / 2.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0], x1 - x0, y1 - y0, z1 - z0)); }
    m
}
