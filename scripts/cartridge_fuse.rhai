// A porcelain cartridge fuse in two brass clips. Made lying down: z is out of the panel, y is up it; the clips stand on z = 0.
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "sub_assembly", makes: "a porcelain fuse in two clips",
       units: "mm",
       fields: #{ length: "(72)", radius: "(13)" },
       example: #{ length: 72 } }
}
fn make(s) {
    n::fields(s, ["length", "radius"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let l = n::opt(s, "length", 72.0); let r = n::opt(s, "radius", 13.0);
    let dl = detail_level();
    let fs = if dl >= 2 { 20 } else if dl == 1 { 14 } else { 10 };
    m.add(rod("fuse", n::bone(), [0.0, -l / 2.0, 20.0], [0.0, l / 2.0, 20.0], r, fs));
    if dl >= 1 {
        for sy in [-1.0, 1.0] {
            m.add(n::band(`cap${sy}`, n::brass(), [0.0, sy * (l / 2.0 - 12.0), 20.0], [0.0, sy, 0.0], r - 1.5, r + 1.8, 0.0, 12.0, fs));
        }
    }
    for y in [-l / 2.0 - 4.0, l / 2.0 + 4.0] { m.add(n::sq(`clip${y}`, n::brass(), [0.0, y, 0.0], [0.0, y, 26.0], 14.0)); }
    m.site("back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [2.0 * r, l + 16.0]);
    m
}
