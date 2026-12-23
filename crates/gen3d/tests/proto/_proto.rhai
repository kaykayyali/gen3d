// PROTOTYPE helpers for box-fitting generators: `import "_proto" as pr;`
// The spec of every generator that declares `fits`: {box: [w, d, h], style, seed}.
fn ask(s) {
    if !s.contains("box") || type_of(s.box) != "array" || s.box.len() != 3 { throw "box is [width, depth, height] in mm"; }
    #{ w: num(s.box[0]), d: num(s.box[1]), h: num(s.box[2]), seed: if s.contains("seed") && s.seed != () { num(s.seed) } else { 1.0 }, style: if s.contains("style") && s.style != () { s.style } else { "" } }
}
fn lo(a, b) { if a < b { a } else { b } }
fn hi(a, b) { if a > b { a } else { b } }
// one of a list, by the k-th throw of the seed
fn pick(seed, k, list) { list[(dice(seed, k) * list.len()).to_int() % list.len()] }
fn paints() { [[0.16, 0.33, 0.24], [0.62, 0.42, 0.08], [0.2, 0.3, 0.45], [0.45, 0.14, 0.1], [0.4, 0.42, 0.4]] }
