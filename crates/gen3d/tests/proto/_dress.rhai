// PROTOTYPE helpers for the dressing generators (furniture and small things): `import "_dress" as d;`
// Front is -y, back is +y. Everything is in mm.

// a box between two opposite corners, its edges rounded by bev (0: sharp, cheap)
fn bx(n, m, a, b, bev) {
    // a small sharp box goes through the boolean, which lays it out as 12 triangles instead of over a hundred
    // bevels cost a few hundred triangles each and nobody sees them on a part under 100 mm
    if b[0] - a[0] < 100.0 && b[1] - a[1] < 100.0 && b[2] - a[2] < 100.0 { bev = 0.0; }
    if bev == 0.0 { return cut(slab(n, m, b[0] - a[0], b[1] - a[1], b[2] - a[2], 0.0, 0.0), []).moved([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]]); }
    slab(n, m, b[0] - a[0], b[1] - a[1], b[2] - a[2], 1.2 * bev, bev).moved([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]])
}
// a convex outline of [y, z] points, drawn out from x0 to x1
fn prism_x(n, m, pts, x0, x1) { loft(n, m, [[pts, 0.0], [pts, x1 - x0]]).turned([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], 120.0).moved([x0, 0.0, 0.0]) }
// a convex outline of [x, z] points, drawn out from y0 (front) to y1
fn prism_y(n, m, pts, y0, y1) { loft(n, m, [[pts, 0.0], [pts, y1 - y0]]).turned([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 90.0).moved([0.0, y1, 0.0]) }
// a screw or bolt head on a face that looks to the front (-y)
fn screw(n, x, y, z, r) { rod(n, screw_steel(), [x, y - 0.5 * r, z], [x, y + 1.0, z], r) }
fn pick(seed, k, list) { list[(dice(seed, k) * list.len()).to_int() % list.len()] }
fn which(seed, k, n) { (dice(seed, k) * n).to_int() % n }
fn rubber() { mat("M_Dress_Rubber", [0.025, 0.025, 0.028], 0.0, 0.75, "rubber") }
fn dark() { mat("M_Dress_Shadow", [0.008, 0.008, 0.009], 0.0, 0.9) }
fn zinc() { mat("M_Dress_Zinc", [0.6, 0.62, 0.62], 0.85, 0.38, "galvanized") }
fn chrome() { mat("M_Dress_Chrome", [0.75, 0.76, 0.78], 1.0, 0.2, "chrome") }
fn white() { mat("M_Dress_White", [0.78, 0.78, 0.74], 0.0, 0.5, "print") }
fn yellow() { mat("M_Dress_SignYellow", [0.85, 0.55, 0.01], 0.0, 0.45, "print") }
fn black() { mat("M_Dress_SignBlack", [0.012, 0.012, 0.012], 0.0, 0.5, "print") }
fn red() { mat("M_Dress_Red", [0.5, 0.022, 0.015], 0.1, 0.32, "powder_coat") }
// the yellow warning triangle with a flash, on a face that looks to -y; y is that face, (x, z) its middle, s its side
fn warning(tag, x, y, z, s) {
    let m = [];
    let h = 0.866 * s; let z0 = z - h / 2.0;
    m.push(prism_y(`${tag}_edge`, black(), [[x - s / 2.0, z0], [x + s / 2.0, z0], [x, z0 + h]], y - 2.0, y + 1.0));
    m.push(prism_y(`${tag}_field`, yellow(), [[x - 0.41 * s, z0 + 0.052 * s], [x + 0.41 * s, z0 + 0.052 * s], [x, z0 + h - 0.1 * s]], y - 2.8, y - 1.0));
    m.push(prism_y(`${tag}_flash_a`, black(), [[x - 0.11 * s, z0 + 0.33 * s], [x + 0.03 * s, z0 + 0.58 * s], [x + 0.1 * s, z0 + 0.57 * s], [x + 0.03 * s, z0 + 0.33 * s]], y - 3.6, y - 2.0));
    m.push(prism_y(`${tag}_flash_b`, black(), [[x - 0.07 * s, z0 + 0.35 * s], [x + 0.1 * s, z0 + 0.35 * s], [x - 0.02 * s, z0 + 0.09 * s]], y - 3.7, y - 2.1));
    m
}
// a padlock hanging from a staple at (x, y, z), y the face it hangs on
fn padlock(tag, x, y, z) {
    let m = [];
    let brass = mat("M_Dress_Brass", [0.72, 0.5, 0.16], 1.0, 0.35, "brass");
    m.push(tube(`${tag}_shackle`, chrome(), [[x - 9.0, y - 11.0, z - 26.0], [x - 9.0, y - 11.0, z - 9.0], [x - 6.0, y - 11.0, z - 3.0], [x, y - 11.0, z], [x + 6.0, y - 11.0, z - 3.0], [x + 9.0, y - 11.0, z - 9.0], [x + 9.0, y - 11.0, z - 26.0]], 3.0));
    m.push(bx(`${tag}_body`, brass, [x - 16.0, y - 19.0, z - 52.0], [x + 16.0, y - 3.0, z - 23.0], 3.0));
    m
}
