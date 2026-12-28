// A row of works lockers after a changing room of 1941: tall narrow steel lockers side by side under one top, each door
// with pressed louvres above and below, three hinges, a hasp with a padlock and a brass number plate. On a recessed plinth.
// The middle of the row is the origin in x and y, the floor is z = 0, the doors look to -y.
import "_works" as n;
fn help() {
    #{ role: "archetype", makes: "a row of steel works lockers with louvred doors, hasps, padlocks and number plates",
       fits: #{ kind: "locker", min: [320, 420, 1800], max: [2400, 650, 2300], clear: 700, styles: ["industrial", "old works"], ports: [] },
       units: "mm",
       fields: #{ box: "[width, depth, height] (1200, 500, 1900)", first: "the number on the first door, 1 to 90 (1)", paint: "(steel)", seed: "which doors have lost their padlock" },
       example: #{ box: [1200, 500, 1900], first: 12 } }
}
// a digit of seven bars, w wide and h high, its middle at c on the plane y = c[1]
fn digit(nm, m, ch, c, w, h) {
    let t = 0.2 * w; let A = [0.0, h / 2.0 - t / 2.0, w, t]; let G = [0.0, 0.0, w, t]; let D = [0.0, -h / 2.0 + t / 2.0, w, t];
    let Fq = [-w / 2.0 + t / 2.0, h / 4.0, t, h / 2.0]; let Bq = [w / 2.0 - t / 2.0, h / 4.0, t, h / 2.0]; let E = [-w / 2.0 + t / 2.0, -h / 4.0, t, h / 2.0]; let C = [w / 2.0 - t / 2.0, -h / 4.0, t, h / 2.0];
    let bars = switch ch { 0 => [A, Bq, C, D, E, Fq], 1 => [Bq, C], 2 => [A, Bq, G, E, D], 3 => [A, Bq, G, C, D], 4 => [Fq, G, Bq, C], 5 => [A, Fq, G, C, D], 6 => [A, Fq, G, E, C, D], 7 => [A, Bq, C], 8 => [A, Bq, C, D, E, Fq, G], _ => [A, Bq, C, D, Fq, G] };
    let ps = []; let k = 0;
    for q in bars { k += 1; ps.push(n::crate(`${nm}_${k}`, m, [c[0] + q[0], c[1], c[2] + q[1]], q[2], 1.6, q[3])); }
    ps
}
fn make(s) {
    n::fields(s, ["box", "first", "paint"]);
    let b = n::opt(s, "box", [1200.0, 500.0, 1900.0]).map(|x| num(x)); let w = b[0]; let d = b[1]; let h = b[2];
    if w < 320.0 || d < 420.0 || h < 1800.0 { throw `the box ${b} is too small for a locker: it takes 320 x 420 x 1800`; }
    let seed = n::opt(s, "seed", 1.0); let first = n::opt(s, "first", 1.0).to_int();
    if first < 1 || first > 90 { throw `first is 1 to 90, not ${first}`; }
    let pa = n::paint(n::opt(s, "paint", "steel")); let bs = n::bright(); let br = n::brass(); let ir = n::iron(); let sl = n::slate();
    let F = [0.0, -1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let m = model();
    let nd = n::lo(8.0, n::hi(1.0, (w / 300.0).floor())).to_int(); let tw = w - 8.0; let dw = tw / nd.to_float();   // doors, row width, one locker
    let hh = n::lo(h, 2000.0); let base = 90.0; let top = hh - 12.0; let back = d / 2.0; let dd = n::lo(d, 520.0); let face = back - dd + 22.0;   // the body's front; the doors stand 20 in front of it
    m.add(n::crate("plinth", pa, [0.0, (face + 40.0 + back) / 2.0, base / 2.0], tw - 30.0, back - face - 40.0, base));
    m.add(n::crate("carcass", pa, [0.0, (face + back) / 2.0, (base + top) / 2.0], tw, back - face, top - base));
    m.add(n::crate("top", pa, [0.0, (face - 22.0 + back) / 2.0, top + 6.0], tw + 8.0, back - face + 22.0, 12.0));
    let yd = face - 9.0; let yo = face - 18.0;                                // the door's middle and front
    for i in 0..nd { let x = -tw / 2.0 + dw * (i.to_float() + 0.5); let tg = `d${i + 1}`; let hw = dw - 8.0; let z0 = base + 8.0; let z1 = top - 8.0;
        m.add(n::crate(`${tg}_door`, pa, [x, yd, (z0 + z1) / 2.0], hw, 18.0, z1 - z0));
        // louvres: three pressed slats above and three below, each a wedge standing out at its lower edge
        let lw = 0.62 * hw; let k = 0;
        for zc in [z1 - 150.0, z1 - 205.0, z1 - 260.0, z0 + 260.0, z0 + 205.0, z0 + 150.0] { k += 1;
            m.add(loft(`${tg}_louvre${k}`, pa, [[[[-lw / 2.0, 0.0], [lw / 2.0, 0.0], [lw / 2.0, 9.0], [-lw / 2.0, 9.0]], 0.0], [[[-lw / 2.0 + 6.0, 0.0], [lw / 2.0 - 6.0, 0.0], [lw / 2.0 - 6.0, 1.5], [-lw / 2.0 + 6.0, 1.5]], 30.0]]).moved([x, yo - 8.5, zc - 15.0]));
            m.add(n::crate(`${tg}_slot${k}`, sl, [x, yo - 0.6, zc - 17.0], lw - 14.0, 1.4, 5.0)); }
        for e in [0.12, 0.5, 0.88] { m.add(rod(`${tg}_hinge${e}`, pa, [x - hw / 2.0 - 1.0, yo - 5.0, z0 + (z1 - z0) * e - 32.0], [x - hw / 2.0 - 1.0, yo - 5.0, z0 + (z1 - z0) * e + 32.0], 6.5, 10)); }
        // hasp on the door, staple on the next door's edge or the frame, padlock through it
        let xl = x + hw / 2.0 - 34.0; let zl = base + 0.52 * (top - base);
        m.add(n::crate(`${tg}_hasp`, ir, [xl + 4.0, yo - 2.0, zl], 62.0, 4.0, 30.0)); m.add(n::hex(`${tg}_hasp_rivet`, ir, [xl - 16.0, yo - 3.0, zl], F, 12.0, 4.0));
        m.add(tube(`${tg}_staple`, bs, [[xl + 22.0, yo - 2.0, zl + 9.0], [xl + 22.0, yo - 20.0, zl + 9.0], [xl + 22.0, yo - 20.0, zl - 9.0], [xl + 22.0, yo - 2.0, zl - 9.0]], 3.0, 6));
        if dice(seed, i + 3) > 0.22 {
            m.add(tube(`${tg}_shackle`, bs, [[xl + 11.0, yo - 13.0, zl - 26.0], [xl + 11.0, yo - 13.0, zl - 2.0], [xl + 33.0, yo - 13.0, zl - 2.0], [xl + 33.0, yo - 13.0, zl - 26.0]], 3.2, 6));
            m.add(n::cast(`${tg}_padlock`, br, [xl + 22.0, yo - 13.0, zl - 44.0], 40.0, 15.0, 38.0, 3.0)); }
        // number plate: brass, the number in slate bars
        let zn = z1 - 70.0; let num_ = first + i; let pw = 74.0; m.add(n::crate(`${tg}_plate`, br, [x, yo - 1.2, zn], pw, 2.4, 40.0));
        for g in [-1.0, 1.0] { m.add(rod(`${tg}_plate_pin${g}`, bs, [x + g * (pw / 2.0 - 7.0), yo - 2.0, zn], [x + g * (pw / 2.0 - 7.0), yo - 4.4, zn], 2.6, 6)); }
        let ds = if num_ > 9 { [num_ / 10, num_ % 10] } else { [num_] }; let k = 0;
        for dg in ds { m.add(digit(`${tg}_n${k}`, sl, dg, [x + (k.to_float() - (ds.len() - 1).to_float() / 2.0) * 21.0, yo - 2.9, zn], 13.0, 24.0)); k += 1; } }
    m.report("design", #{ doors: nd, door_width: dw, used: [tw + 8.0, back - face + 22.0, hh] });
    m
}
