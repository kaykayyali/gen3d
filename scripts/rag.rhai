// An oily cleaning rag: lying crumpled on a flat (lies on z = 0), or hanging from a hook (hang: true; the hook is the origin, the rag hangs down from it against a wall at +y).
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "a cleaning rag, lying or hanging",
       units: "mm",
       fields: #{ size: "about (260)", hang: "true or false (false)", seed: "which crumple (1)" },
       example: #{ size: 260 } }
}
fn make(s) {
    n::fields(s, ["size", "hang", "seed"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let a = n::opt(s, "size", 260.0); let cl = n::cloth(); let sd = n::opt(s, "seed", 1.0); let j = |k| (((sd * 12.9898 + k * 78.233).sin() * 43758.5453) % 1.0).abs();
    if n::opt(s, "hang", false) {
        let o = |hw, th, z, k| { let q = []; for i in 0..5 { let x = -hw + 2.0 * hw * i.to_float() / 4.0; q.push([x, -th * (0.6 + 0.8 * j.call(i.to_float() + k))]); } for i in 0..5 { let x = hw - 2.0 * hw * i.to_float() / 4.0; q.push([x, 0.0]); } [q, z] };
        m.add(loft("rag", cl, [o.call(0.16 * a, 10.0, -1.2 * a, 1.0), o.call(0.3 * a, 26.0, -1.02 * a, 2.0), o.call(0.24 * a, 34.0, -0.6 * a, 3.0), o.call(0.13 * a, 30.0, -0.25 * a, 4.0), o.call(0.05 * a, 22.0, -0.03 * a, 5.0), o.call(0.03 * a, 12.0, 0.03 * a, 6.0)]).moved([0.0, 12.0, 0.0]));
    } else {
        // folds run out from the middle: ridges deepest half way up, the hem spread flat, the outline never round
        let p1 = 6.2832 * j.call(1.0); let p2 = 6.2832 * j.call(2.0); let p3 = 6.2832 * j.call(3.0);
        let o = |s0, deep, turn, z| { let q = []; for k in 0..28 { let t = 2.0 * PI() * k.to_float() / 28.0; let rr = s0 * 0.5 * (1.0 + 0.12 * (2.0 * t + p1).sin() + deep * (5.0 * t + p2 + turn).sin() + 0.6 * deep * (8.0 * t + p3 - turn).sin()); q.push([rr * t.cos(), 0.78 * rr * t.sin()]); } [q, z] };
        let h = 0.17 * a;
        m.add(loft("rag", cl, [o.call(0.94 * a, 0.06, 0.0, 0.0), o.call(0.98 * a, 0.08, 0.1, 0.12 * h), o.call(0.74 * a, 0.17, 0.3, 0.42 * h), o.call(0.5 * a, 0.24, 0.6, 0.72 * h), o.call(0.26 * a, 0.22, 1.0, 0.94 * h), o.call(0.08 * a, 0.1, 1.3, h)]));
    }
    m
}
