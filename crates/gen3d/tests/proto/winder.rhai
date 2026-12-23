// PROTOTYPE filler: a winding bench: a toothed drum between bearings (Rust generator) on a table, with a hand lever (Rhai generator).
import "_proto" as pr;
fn help() {
    #{ makes: "PROTOTYPE: a gear winder on a bench that fits a box",
       fits: #{ kind: "machine", min: [900, 600, 1000], max: [1600, 900, 1500], clear: 800, styles: ["industrial"], ports: [], swings: true },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number, another winder" },
       example: #{ box: [1300, 800, 1300], seed: 4 } }
}
fn make(s) {
    let a = pr::ask(s);
    let pi = (dice(a.seed, 1) * 5.0).to_int() % 5;
    let paint = mat(`M_Winder_Paint_${pi}`, pr::paints()[pi], 0.1, 0.6, "enamel");
    let steel = fitting();
    // the machine is painted where nothing runs on it: its bed and bearings in a dark machine colour, some of its wheels in the
    // bench's own; teeth, shafts and bushes stay bare and get scratched
    let hue = [[0.05, 0.13, 0.1], [0.3, 0.05, 0.03], [0.05, 0.09, 0.17], [0.32, 0.2, 0.03]][(dice(a.seed, 8) * 4.0).to_int() % 4];
    let bed = mat(`M_Winder_Bed_${(dice(a.seed, 8) * 4.0).to_int() % 4}`, hue, 0.1, 0.5, "enamel");
    let bronze = mat("M_Winder_Bronze", [0.5, 0.3, 0.12], 1.0, 0.42, "brass");
    let bench = 0.5 * a.h; let top = 50.0;
    let m = model();
    m.add(slab("bench_top", paint, 0.98 * a.w, 0.95 * a.d, top, 12.0, 5.0).moved([0.0, 0.0, bench - top]));
    for sx in [-1.0, 1.0] { for sy in [-1.0, 1.0] { m.add(slab(`leg${sx}${sy}`, paint, 70.0, 70.0, bench - top + 4.0, 6.0, 0.0).moved([sx * (0.45 * a.w - 35.0), sy * (0.42 * a.d - 35.0), 0.0])); } }
    m.add(slab("shelf", paint, 0.86 * a.w, 0.8 * a.d, 30.0, 8.0, 3.0).moved([0.0, 0.0, 0.18 * a.h]));
    // the drum: as high as the box leaves over the bench
    let dw = 0.62 * a.w; let dd = pr::lo(0.6 * a.d, (a.h - bench) / 0.98);
    let drum = gen("rotors", #{ size: [dw, dd], count: 3 + (dice(a.seed, 2) * 5.0).to_int(), seed: a.seed }).painted("M_Kit_Body", bed).painted("M_Kit_Dark", bed).painted("M_Kit_Accent", bronze).painted("M_Kit_Light", bronze).painted("M_Kit_Screen", steel);
    let side = if dice(a.seed, 3) < 0.5 { 1.0 } else { -1.0 };
    m.place("drum", drum.moved([-side * 0.14 * a.w, 0.05 * a.d, bench - 1.0]));
    // the lever, on the free end of the bench, swinging to the front
    let ll = pr::lo(0.3 * a.h, a.h - bench - 60.0);
    let lever = gen("lever", #{ length: ll, angle: -30.0 + 50.0 * dice(a.seed, 4), axis: "x", grip: pr::pick(a.seed, 5, ["ball", "bar", "knob"]) });
    let lx = side * 0.36 * a.w;
    m.add(slab("lever_post", steel, 60.0, 90.0, 90.0, 6.0, 3.0).moved([lx - 45.0, -0.2 * a.d, bench - 2.0]));
    m.place("lever", lever.moved([lx - 15.0, -0.2 * a.d, bench + 60.0]));
    m
}
