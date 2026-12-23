// PROTOTYPE filler: a switch cabinet: a body with a screen or gauges, a control panel and an access hatch on its front (three Rust generators).
import "_proto" as pr;
fn help() {
    #{ makes: "PROTOTYPE: a control cabinet that fits a box",
       fits: #{ kind: "cabinet", min: [500, 350, 1100], max: [1200, 700, 2200], clear: 800, styles: ["industrial"], ports: ["cable"] },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number, another cabinet" },
       example: #{ box: [800, 500, 1900], seed: 5 } }
}
fn make(s) {
    let a = pr::ask(s);
    let pi = (dice(a.seed, 1) * 4.0).to_int() % 4;
    let paint = mat(`M_Cabinet_Paint_${pi}`, [[0.55, 0.57, 0.55], [0.2, 0.3, 0.45], [0.62, 0.42, 0.08], [0.3, 0.33, 0.3]][pi], 0.2, 0.5);
    let dark = mat("M_Cabinet_Plinth", [0.06, 0.06, 0.07], 0.2, 0.7);
    let out = pr::lo(0.16 * a.w, 0.3 * a.d);                                  // how far the front fittings may stand out
    let bd = a.d - out; let by = out / 2.0;
    let m = model();
    m.add(slab("plinth", dark, 0.94 * a.w, 0.9 * bd, 100.0, 6.0, 0.0).moved([0.0, by, 0.0]));
    m.add(slab("body", paint, a.w - 4.0, bd, a.h - 100.0 - 30.0, 14.0, 6.0).moved([0.0, by, 98.0]));
    m.add(rod("gland", fitting(), [0.25 * a.w, by, a.h - 34.0], [0.25 * a.w, by, a.h - 2.0], 28.0));
    m.port("cable", [0.25 * a.w, by, a.h - 2.0], [0.0, 0.0, 1.0], #{ kind: "cable", size: 28.0 });
    let fy = by - bd / 2.0 + 1.0;                     // the front face
    let fw = 0.8 * a.w; let hh = a.h - 130.0;
    let z0 = 100.0;
    // from the top: a screen or gauges, controls, a hatch; each a share of the front
    let top_gen = pr::pick(a.seed, 2, ["display", "gauges", "display"]);
    let t_h = pr::lo(0.24 * hh, 0.8 * fw);
    let c_h = pr::lo(0.2 * hh, 0.6 * fw);
    let tz = z0 + hh - 0.06 * hh - t_h / 2.0;
    let top_spec = if top_gen == "display" { #{ size: [fw, t_h], style: pr::pick(a.seed, 3, ["wave", "bars", "text", "radar"]), seed: a.seed, high: pr::lo(out - 4.0, 0.11 * t_h * 2.0) } } else { #{ size: [fw, t_h], seed: a.seed } };
    m.place("top", gen(top_gen, top_spec).faced([0.0, -1.0, 0.0], [0.0, fy, tz]));
    let cz = tz - t_h / 2.0 - 0.04 * hh - c_h / 2.0;
    let rows = [pr::pick(a.seed, 4, ["lamps", "buttons"]), pr::pick(a.seed, 5, ["knobs", "switches", "sliders"])];
    m.place("controls", gen("controls", #{ size: [fw, c_h], rows: rows, seed: a.seed }).faced([0.0, -1.0, 0.0], [0.0, fy, cz]));
    let h_h = cz - c_h / 2.0 - 0.05 * hh - (z0 + 0.06 * hh);
    if h_h > 250.0 { m.place("hatch", gen("hatch", #{ size: [fw, h_h], seed: a.seed }).faced([0.0, -1.0, 0.0], [0.0, fy, z0 + 0.06 * hh + h_h / 2.0])); }
    m
}
