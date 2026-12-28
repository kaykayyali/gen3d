// A switchboard of about 1930, put together from part generators: panel_meter, knife_switch, cartridge_fuse; this file adds the slate in its angle-iron frame on four wall stays, the main lever, a nameplate and the glands. Back (the wall) at +y, bottom at z = 0. Ports: cable, cable2 ... (the glands on top), feed (the gland underneath).
import "_works" as n;
import "_conn" as c;
fn help() {
    #{ role: "archetype", makes: "an old slate switchboard on wall stays: meters, knife switches, fuses",
       fits: #{ kind: "panel", min: [500, 100, 600], max: [1400, 300, 1300], clear: 600, styles: ["industrial", "old works"], ports: ["cable", "feed"] },
       units: "mm",
       fields: #{ box: "[width, depth, height]: handles stand about 30 further out than a depth of 120 (650, 120, 900)", meters: "(3)", switches: "in a row; there are two rows (4)", open: "list of switch numbers that stand open, counted along the rows ([2, 8])", top: "list of [x, y]: glands on top", feed: "[x, y]: gland underneath" },
       example: #{ box: [650, 120, 900], top: [[0, -20], [-175, -20]], feed: [-295, 20] } }
}
fn make(s) {
    n::fields(s, ["box", "meters", "switches", "open", "top", "feed"]);
    let X = [1.0, 0.0, 0.0]; let Y = [0.0, 1.0, 0.0]; let Z = [0.0, 0.0, 1.0]; let F = [0.0, -1.0, 0.0];
    let m = model();
    let bx = n::opt(s, "box", [650.0, 120.0, 900.0]); let w = num(bx[0]); let d = num(bx[1]); let h = num(bx[2]); let nm_ = n::opt(s, "meters", 3.0).to_int(); let nsw = n::opt(s, "switches", 4.0).to_int(); let open = n::opt(s, "open", [2, 8]);
    let sl = n::slate(); let st = n::steel(); let bs = n::bright(); let br = n::brass(); let bo = n::bone();
    let yf = d / 2.0 - 83.0;                                    // the slate's front: 55 of stays, 28 of slate
    m.add(n::crate("slate", sl, [0.0, yf + 13.0, h / 2.0], w - 50.0, 26.0, h - 50.0));
    // the rails end inside the uprights and the uprights inside the rails, and the frame stands proud of the slate at the back too: no two faces lie in one plane
    for z in [16.0, h - 16.0] { m.add(n::sq(`frame_h${z}`, st, [-w / 2.0 + 8.0, yf + 13.0, z], [w / 2.0 - 8.0, yf + 13.0, z], 32.0)); }
    for x in [-w / 2.0 + 16.0, w / 2.0 - 16.0] { m.add(n::sq(`frame_v${x}`, st, [x, yf + 12.0, 6.0], [x, yf + 12.0, h - 6.0], 32.0)); }
    let i = 0;
    for x in [-w / 2.0 + 14.0, w / 2.0 - 14.0] { for z in [40.0, h - 40.0] { i += 1;
        m.add(rod(`stay${i}`, st, [x, yf + 30.0, z], [x, d / 2.0 - 6.0, z], 11.0, 6));
        m.add(n::sq(`stay_plate${i}`, st, [x, d / 2.0 - 6.0, z], [x, d / 2.0, z], 60.0));
        m.add(n::hex(`frame_bolt${i}`, bs, [x, yf - 10.0, z], F, 19.0, 9.0)); } }
    let rm = n::lo(0.3 * w / nm_.to_float(), 78.0); let zm = h - 70.0 - rm;
    for k in 0..nm_ { let x = if nm_ > 1 { -0.3 * w + 0.6 * w * k.to_float() / (nm_ - 1).to_float() } else { 0.0 }; m.place(`meter${k + 1}`, gen("panel_meter", #{ radius: rm }).faced(F, [x, yf, zm])); }
    let rows = [zm - rm - 150.0, zm - rm - 330.0]; let nsw_ = 0;
    for z in rows { for j in 0..nsw { nsw_ += 1; let x = if nsw > 1 { -0.36 * w + 0.72 * w * j.to_float() / (nsw - 1).to_float() } else { 0.0 };
        m.place(`switch${nsw_}`, gen("knife_switch", #{ open: if open.contains(nsw_) { 55.0 } else { 0.0 } }).faced(F, [x, yf, z])); } }
    let zf = n::hi(70.0, rows[1] - 170.0);
    for j in 0..5 { m.place(`fuse${j + 1}`, gen("cartridge_fuse", #{ length: 72.0 }).faced(F, [-0.36 * w + 0.13 * w * j.to_float(), yf, zf])); }
    let xl = 0.34 * w;
    m.add(n::crate("main_base", st, [xl, yf - 10.0, zf + 10.0], 80.0, 20.0, 150.0));
    m.add(rod("main_lever", bs, [xl, yf - 20.0, zf - 30.0], [xl, yf - 76.0, zf + 60.0], 8.0, 6));
    m.add(n::orb("main_knob", bo, [xl, yf - 76.0, zf + 60.0], 18.0, 10));
    m.add(c::bar("nameplate", br, [-0.02 * w, yf - 2.0, zf + 84.0], X, F, 150.0, 36.0, 4.0));
    let k = 0;
    for q in n::opt(s, "top", [[0.0, d / 2.0 - 80.0]]) { k += 1; let px = num(q[0]); let py = num(q[1]);
        m.add(n::crate(`bus_box${k}`, st, [px, py, h + 20.0], 150.0, 60.0, 40.0));
        m.port(if k == 1 { "cable" } else { `cable${k}` }, [px, py, h + 40.0], Z, #{ kind: "cable", size: 28.0 }); }
    if s.contains("feed") && s.feed != () { let px = num(s.feed[0]); let py = num(s.feed[1]);
        m.add(n::crate("feed_box", st, [px, py, -20.0], 90.0, 60.0, 40.0));
        m.add(rod("feed_gland", br, [px, py, -40.0], [px, py, -70.0], 22.0, 10));
        m.port("feed", [px, py, -70.0], [0.0, 0.0, -1.0], #{ kind: "cable", size: 40.0 }); }
    m
}
