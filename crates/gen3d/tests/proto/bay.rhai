// PROTOTYPE: a parent that knows nothing of its children. It asks the program for "a machine in this box" twice and
// stands the answers side by side on one plinth; their ports and sites come through as left.* and right.*.
import "_proto" as pr;
fn help() {
    #{ makes: "PROTOTYPE: two machines the program chooses, side by side on one plinth",
       fields: #{ box: "[width, depth, height]", style: "handed on to the machines", seed: "another number, other machines" },
       example: #{ box: [3000, 900, 1600], seed: 1 } }
}
fn make(s) {
    let a = pr::ask(s);
    let m = model();
    let ph = 60.0;
    m.add(slab("plinth", mat("M_Bay_Plinth", [0.3, 0.3, 0.32], 0.0, 0.8, "concrete"), a.w, a.d, ph, 10.0, 4.0));
    let k = 0;
    for side in [["left", -1.0], ["right", 1.0]] {
        k += 1;
        let c = fit(#{ kind: "machine", box: [a.w / 2.0 - 100.0, a.d - 100.0, a.h - ph], style: a.style, seed: a.seed * 10.0 + k });
        m.place(side[0], c.moved([side[1] * a.w / 4.0, 0.0, ph - 1.0]));
        m.report(side[0], c.gen);
    }
    m
}
