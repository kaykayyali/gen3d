// A fitter's bench of timber: a thick plank top on four posts with rails, two drawers with brass pulls, a low shelf,
// a cast bench vise at the front left, an oil can on the top, and the works' tool board on the wall behind.
// The middle is the origin in x and y, the floor is z = 0, the wall is at +y, the front is -y.
import "_works" as n;
fn help() {
    #{ role: "archetype", makes: "a timber fitter's bench with drawers, a bench vise and a tool board on the wall behind",
       fits: #{ kind: "bench", min: [1000, 600, 1500], max: [2200, 950, 2200], clear: 800, styles: ["industrial", "old works"], ports: [] },
       units: "mm",
       fields: #{ box: "[width, depth, height] (1600, 750, 1800)", board: "true: the tool board behind it (true)" },
       example: #{ box: [1600, 750, 1800] } }
}
fn make(s) {
    n::fields(s, ["box", "board"]);
    let b = n::opt(s, "box", [1600.0, 750.0, 1800.0]).map(|x| num(x)); let w = b[0]; let d = b[1]; let h = b[2];
    if w < 1000.0 || d < 600.0 || h < 1500.0 { throw `the box ${b} is too small for a bench: it takes 1000 x 600 x 1500`; }
    let wd = n::wood(); let ir = n::iron(); let bs = n::bright(); let br = n::brass(); let F = [0.0, -1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let m = model();
    let bd = n::lo(d, 800.0) - 30.0 - 160.0; let yb = d / 2.0 - 30.0; let yf = yb - bd; let yc = (yb + yf) / 2.0; let zt = 880.0; let tt = 62.0; let L = w - 20.0;   // the top: back and front edge, its top, its thickness
    for i in 0..3 { let pw = bd / 3.0; m.add(n::block(`top_plank${i}`, wd, [0.0, yf + pw * (i.to_float() + 0.5), zt - tt / 2.0], L, pw - 2.0, tt, 3.0)); }
    let px = L / 2.0 - 110.0; let py = bd / 2.0 - 90.0; let ps = 95.0;
    for gx in [-1.0, 1.0] { for gy in [-1.0, 1.0] { m.add(n::crate(`post${gx}_${gy}`, wd, [gx * px, yc + gy * py, (zt - tt) / 2.0], ps, ps, zt - tt)); } }
    for gy in [-1.0, 1.0] { m.add(n::crate(`rail${gy}`, wd, [0.0, yc + gy * py, zt - tt - 65.0], 2.0 * px - ps + 4.0, 34.0, 130.0)); m.add(n::crate(`low_rail${gy}`, wd, [0.0, yc + gy * py, 215.0], 2.0 * px - ps + 4.0, 34.0, 90.0)); }
    for gx in [-1.0, 1.0] { m.add(n::crate(`end_rail${gx}`, wd, [gx * px, yc, zt - tt - 65.0], 34.0, 2.0 * py - ps + 4.0, 130.0)); m.add(n::crate(`low_end_rail${gx}`, wd, [gx * px, yc, 215.0], 34.0, 2.0 * py - ps + 4.0, 90.0)); }
    m.add(n::crate("shelf", wd, [0.0, yc, 272.0], 2.0 * px + ps - 10.0, 2.0 * py + ps - 10.0, 24.0));
    // drawers: a case under the top at the right, two fronts with pulls
    let cw = n::lo(0.46 * L, 760.0); let cx = px - ps / 2.0 - cw / 2.0 - 6.0; let ch = 190.0; let zc = zt - tt - 130.0 - ch / 2.0 + 128.0;
    m.add(n::crate("drawer_case", wd, [cx, yc - 20.0, zc - 66.0], cw, 2.0 * py - ps - 50.0, ch));
    for g in [-1.0, 1.0] { let x = cx + g * cw / 4.0; let y = yc - py - 16.0;
        m.add(n::block(`drawer${g}`, wd, [x, y - 20.0, zc - 66.0], cw / 2.0 - 10.0, 24.0, ch - 14.0, 2.0));
        m.add(tube(`drawer_pull${g}`, br, [[x - 55.0, y - 31.0, zc - 66.0], [x - 55.0, y - 62.0, zc - 66.0], [x + 55.0, y - 62.0, zc - 66.0], [x + 55.0, y - 31.0, zc - 66.0]], 6.0, 10));
        for e in [-1.0, 1.0] { m.add(lathe(`drawer_rose${g}_${e}`, br, [x + e * 55.0, y - 32.0, zc - 66.0], F, [[0.0, 0.0], [15.0, 0.0], [11.0, 5.0], [0.0, 5.0]], 10)); } }
    // the vise: fixed jaw on the top's front edge, sliding jaw in front of it, a screw with a bar handle
    let vx = -px + 150.0; let jw = 150.0; let jh = 95.0;
    m.add(n::cast("vise_body", ir, [vx, yf + 85.0, zt + 34.0], 120.0, 190.0, 68.0, 8.0)); m.add(n::corners("vise_bolt", bs, [vx, yf + 110.0, zt + 2.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], Z, 170.0, 120.0, 24.0, 12.0));
    m.add(n::crate("vise_foot", ir, [vx, yf + 110.0, zt + 5.0], 210.0, 160.0, 10.0));
    m.add(n::cast("vise_jaw_fixed", ir, [vx, yf + 14.0, zt + 34.0 + jh / 2.0 - 20.0], jw, 44.0, jh + 40.0, 6.0));
    m.add(n::cast("vise_jaw_slide", ir, [vx, yf - 62.0, zt + 34.0 + jh / 2.0 - 20.0], jw, 44.0, jh + 40.0, 6.0));
    // steel cheeks let 1 into the jaws' faces, clear of their edges
    for q in [[1.0, yf - 11.0], [-1.0, yf - 37.0]] { m.add(n::crate(`vise_cheek${q[0]}`, bs, [vx, q[1], zt + jh + 15.0], jw - 6.0, 8.0, 34.0)); }
    m.add(n::crate("vise_slide", ir, [vx, yf - 20.0, zt + 30.0], 62.0, 170.0, 50.0));
    m.add(rod("vise_screw", bs, [vx, yf - 60.0, zt + 30.0], [vx, yf - 150.0, zt + 30.0], 13.0, 10)); m.add(n::drum("vise_boss", ir, [vx, yf - 84.0, zt + 30.0], F, 26.0, 0.0, 44.0, 12));
    m.add(rod("vise_bar", bs, [vx, yf - 138.0, zt - 80.0], [vx, yf - 138.0, zt + 150.0], 7.5, 10)); for e in [-80.0, 150.0] { m.add(n::orb(`vise_bar_end${e}`, bs, [vx, yf - 138.0, zt + e], 12.0, 10)); }
    // on the top and behind it
    m.place("oil_can", gen("grease_can", #{ radius: 60, height: 130 }).moved([px - 120.0, yb - 130.0, zt]));
    m.add(n::crate("tray", wd, [0.25 * L - 60.0, yb - 150.0, zt + 9.0], 300.0, 190.0, 18.0)); for g in [-1.0, 1.0] { m.add(n::crate(`tray_side${g}`, wd, [0.25 * L - 60.0, yb - 150.0 + g * 88.0, zt + 34.0], 300.0, 14.0, 50.0)); m.add(n::crate(`tray_end${g}`, wd, [0.25 * L - 60.0 + g * 143.0, yb - 150.0, zt + 34.0], 14.0, 162.0, 50.0)); }
    if n::opt(s, "board", true) { let bh = n::lo(600.0, h - 1060.0); let bw = n::lo(L - 200.0, 1100.0); m.place("tool_board", gen("tool_board", #{ size: [bw, bh] }).moved([0.0, d / 2.0, h - bh - 20.0])); }
    m
}
