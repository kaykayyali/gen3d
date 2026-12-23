// A porcelain cartridge fuse in two brass clips. Made lying down: z is out of the panel, y is up it; the clips stand on z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ makes: "a porcelain fuse in two clips",
       units: "mm",
       fields: #{ length: "(72)", radius: "(13)" },
       example: #{ length: 72 } }
}
fn make(s) {
    n::fields(s, ["length", "radius"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let l = n::opt(s, "length", 72.0); let r = n::opt(s, "radius", 13.0);
    m.add(rod("fuse", n::bone(), [0.0, -l / 2.0, 20.0], [0.0, l / 2.0, 20.0], r, 10));
    for y in [-l / 2.0 - 4.0, l / 2.0 + 4.0] { m.add(n::sq(`clip${y}`, n::brass(), [0.0, y, 0.0], [0.0, y, 26.0], 14.0)); }
    m
}
