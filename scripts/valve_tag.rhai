// An enamel tag that says what a valve shuts: a small plate with a rim, hung by a wire loop from the pipe above it.
// Origin: the middle of the pipe it hangs from, z up; the plate looks to the front (-y) and hangs in front of whatever is below.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "an enamel valve tag on a wire loop, hung from a pipe",
       units: "mm",
       fields: #{ size: "[width, height] of the plate ([70, 45])", pipe: "outer diameter of the pipe it hangs from (50)", drop: "from the pipe's middle to the plate's top (60)", front: "how far the plate hangs in front of the pipe's middle (30)", paint: "(bone)", trim: "rim (brass)", text: "what stands on it, raised strokes: letters C D H L O T, digits 1 to 4, blank (none: two bars)" },
       example: #{ size: [70, 45], pipe: 50 } }
}
// the strokes of a character in a cell 1 wide and 2 high: [x0, z0, x1, z1] each
fn glyph(c) {
    let A = [0.0, 2.0, 1.0, 2.0]; let B = [1.0, 2.0, 1.0, 1.0]; let C = [1.0, 1.0, 1.0, 0.0]; let D = [0.0, 0.0, 1.0, 0.0]; let E = [0.0, 1.0, 0.0, 0.0]; let F = [0.0, 2.0, 0.0, 1.0]; let G = [0.0, 1.0, 1.0, 1.0]; let M = [0.5, 2.0, 0.5, 0.0];
    switch c { "C" => [A, F, E, D], "O" => [A, B, C, D, E, F], "L" => [F, E, D], "D" => [F, E, [0.0, 2.0, 0.55, 2.0], [0.0, 0.0, 0.55, 0.0], [0.55, 2.0, 1.0, 1.4], [1.0, 1.4, 1.0, 0.6], [1.0, 0.6, 0.55, 0.0]],
        "H" => [F, E, B, C, G], "T" => [A, M], "1" => [M], "2" => [A, B, G, E, D], "3" => [A, B, C, D, G], "4" => [F, G, B, C], " " => [], _ => throw `text: letters C D H L O T, digits 1 to 4 and blank; not ${c}` }
}
fn make(s) {
    n::fields(s, ["size", "pipe", "drop", "front", "paint", "trim", "text"]);
    let sz = if s.contains("size") { s.size } else { [70.0, 45.0] }; let w = num(sz[0]); let h = num(sz[1]); let r = n::opt(s, "pipe", 50.0) / 2.0; let dr = n::opt(s, "drop", 60.0); let fr = n::opt(s, "front", 30.0);
    if w < 30.0 || h < 20.0 || dr < r + 8.0 { throw "the plate is at least 30 x 20 and hangs below the pipe"; }
    let m0 = n::paint(n::opt(s, "paint", "bone")); let tr = n::paint(n::opt(s, "trim", "brass")); let m = model(); let zt = -dr; let y = -fr;
    m.add(n::crate("plate", m0, [0.0, y, zt - h / 2.0], w, 2.5, h));
    m.add(n::crate("rim_top", tr, [0.0, y - 1.0, zt - 2.0], w + 4.0, 4.0, 5.0)); m.add(n::crate("rim_bottom", tr, [0.0, y - 1.0, zt - h + 2.0], w + 4.0, 4.0, 5.0));
    if s.contains("text") { let tx = s.text; let nch = tx.len(); let cw = n::lo(0.11 * w, 0.82 * w / (1.3 * nch.to_float())); let chh = n::lo(0.42 * h, 2.0 * cw); let sw = 0.2 * cw; let x = -(1.3 * cw * nch.to_float() - 0.3 * cw) / 2.0; let zb = zt - h / 2.0 - chh / 2.0; let k = 0;
        for ch in tx { for g in glyph(ch.to_string()) { k += 1; m.add(n::sq(`stroke${k}`, n::slate(), [x + g[0] * cw, y - 1.8, zb + g[1] * chh / 2.0], [x + g[2] * cw, y - 1.8, zb + g[3] * chh / 2.0], sw)); } x += 1.3 * cw; }
    } else { m.add(n::crate("line1", n::slate(), [0.0, y - 1.6, zt - 0.36 * h], 0.7 * w, 1.2, 0.14 * h)); m.add(n::crate("line2", n::slate(), [-0.1 * w, y - 1.6, zt - 0.66 * h], 0.5 * w, 1.2, 0.1 * h)); }
    // up from the plate, once round the pipe (18 degrees a step, so it lies on the pipe) and past its own start
    let path = [[0.0, y, zt - 4.0], [0.0, y, zt + 8.0]]; let rw = r + 1.4;
    for i in 0..21 { let t = PI() * i.to_float() / 10.0; path.push([0.25 * i.to_float(), -rw * t.cos(), rw * t.sin()]); }
    m.add(tube("wire", n::bright(), path, 1.3, if detail_level() >= 2 { 14 } else if detail_level() == 1 { 10 } else { 8 }));
    m.port("pipe", [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], #{ kind: "pipe_clamp", size: 2.0 * r, gender: "female", radius: r });
    m
}
