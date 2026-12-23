// TEST PIECE for review/test_metal.py: the same brass at metalness 1.0, 0.9 and 0.0, and an open box behind a pane.
// Baked, the first plate mirrors, the last one is paint, and what stands in the box shows through the glass.
import "_dress" as d;
fn help() {
    #{ makes: "TEST PIECE: three brass plates of falling metalness and a glazed box with something in it",
       fields: #{ size: "how wide, mm (400)" },
       example: #{ size: 400 } }
}
fn make(s) {
    let w = if s.contains("size") { num(s.size) } else { 400.0 }; if w < 200.0 { throw "size is at least 200"; }
    let paint = mat("M_Test_Paint", [0.21, 0.03, 0.028], 0.1, 0.5, "powder_coat"); let steel = mat("M_Test_Steel", [0.55, 0.56, 0.57], 1.0, 0.3);
    let m = model(); let h = 0.5 * w; let D = 0.3 * w; let t = 8.0; let x = w / 2.0;
    // a box, open to the front (-y)
    m.add(d::bx("back", paint, [-x, D - t, 0.0], [x, D, h], 0.0)); m.add(d::bx("floor", paint, [-x, 0.0, 0.0], [x, D, t], 0.0)); m.add(d::bx("roof", paint, [-x, 0.0, h - t], [x, D, h], 0.0));
    for sg in [-1.0, 1.0] { let a = sg * x; let b = sg * (x - t); m.add(d::bx(`side${sg}`, paint, [min(a, b), 0.0, 0.0], [max(a, b), D, h], 0.0)); }
    m.add(rod("post", steel, [0.0, D / 2.0, t - 1.0], [0.0, D / 2.0, 0.8 * h], 0.05 * w));
    m.add(d::bx("pane", mat("M_Test_Glass", [0.75, 0.8, 0.78], 0.0, 0.08), [-x + t - 1.0, 6.0, t - 1.0], [x - t + 1.0, 10.0, h - t + 1.0], 0.0));
    // three plates standing on the roof
    for k in 0..3 {
        let c = (k - 1) * 0.32 * w; let q = [["M_Test_Brass_100", 1.0], ["M_Test_Brass_090", 0.9], ["M_Test_Brass_000", 0.0]][k];
        m.add(rod(`disc${k}`, mat(q[0], [0.62, 0.45, 0.16], q[1], 0.35, "brass"), [c, D / 2.0 - 10.0, h + 0.13 * w], [c, D / 2.0 + 10.0, h + 0.13 * w], 0.14 * w));
    }
    m
}
