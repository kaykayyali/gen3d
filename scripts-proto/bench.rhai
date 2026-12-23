// PROTOTYPE dressing: a workbench with a drawer unit, a vise and a tool panel.
import "_dress" as d;
fn help() {
    #{ makes: "PROTOTYPE: a workbench with drawers, a vise and a panel of hand tools",
       fits: #{ kind: "bench", min: [1000, 600, 1500], max: [2200, 950, 2200], clear: 800, styles: ["industrial"], ports: [] },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number, another bench" },
       example: #{ box: [1600, 750, 1800], seed: 2 } }
}
// the tools hang on the panel face at y, their top at (x, z)
fn hammer(t, x, y, z) {
    let wood = mat("M_Bench_Handle_Ash", [0.42, 0.23, 0.08], 0.0, 0.55, "wood");
    this.add(rod(`${t}_shaft`, wood, [x, y - 18.0, z - 30.0], [x, y - 18.0, z - 310.0], 13.0));
    this.add(rod(`${t}_grip`, d::rubber(), [x, y - 18.0, z - 215.0], [x, y - 18.0, z - 315.0], 17.0));
    this.add(d::bx(`${t}_head`, fitting(), [x - 40.0, y - 33.0, z - 38.0], [x + 35.0, y - 5.0, z - 6.0], 4.0));
    this.add(rod(`${t}_face`, fitting(), [x + 33.0, y - 19.0, z - 22.0], [x + 58.0, y - 19.0, z - 22.0], 17.0));
    this.add(d::prism_y(`${t}_peen`, fitting(), [[x - 38.0, z - 36.0], [x - 66.0, z - 24.0], [x - 66.0, z - 18.0], [x - 38.0, z - 8.0]], y - 30.0, y - 8.0));
}
fn spanner(t, x, y, z, l) {
    let c = d::chrome(); let r = 0.085 * l;
    this.add(d::bx(`${t}_bar`, c, [x - 0.3 * r - 2.0, y - 11.0, z - l + 1.5 * r], [x + 0.3 * r + 2.0, y - 4.0, z - 1.5 * r], 0.0));
    let zr = z - l + r;
    this.add(lathe(`${t}_ring`, c, [x, y - 3.0, zr], [0.0, -1.0, 0.0], [[0.58 * r, 0.0], [r, 0.0], [r, 10.0], [0.58 * r, 10.0]]));
    let zj = z - 1.15 * r;
    this.add(cut(rod(`${t}_jaw`, c, [x, y - 13.0, zj], [x, y - 3.0, zj], 1.15 * r), [d::bx("mouth", c, [x - 0.5 * r, y - 30.0, zj - 0.15 * r], [x + 0.5 * r, y + 10.0, zj + 2.0 * r], 0.0)]));
}
fn driver(t, x, y, z, l, grip) {
    this.add(lathe(`${t}_handle`, grip, [x, y - 19.0, z - 0.44 * l], [0.0, 0.0, 1.0], [[0.0, 0.0], [13.0, 0.03 * l], [11.0, 0.14 * l], [16.0, 0.24 * l], [11.0, 0.44 * l], [0.0, 0.44 * l]]));
    this.add(rod(`${t}_blade`, fitting(), [x, y - 19.0, z - 0.43 * l], [x, y - 19.0, z - l], 4.5));
    this.add(d::bx(`${t}_clip`, d::black(), [x - 13.0, y - 24.0, z - 0.52 * l], [x + 13.0, y + 1.0, z - 0.47 * l], 0.0));
}
fn saw(t, x, y, z) {
    let wood = mat("M_Bench_Handle_Ash", [0.42, 0.23, 0.08], 0.0, 0.55, "wood");
    this.add(d::prism_y(`${t}_blade`, fitting(), [[x - 45.0, z - 110.0], [x - 22.0, z - 500.0], [x + 30.0, z - 500.0], [x + 75.0, z - 110.0]], y - 6.0, y - 3.0));
    let g = cut(d::prism_y(`${t}_handle`, wood, [[x - 60.0, z - 120.0], [x + 85.0, z - 120.0], [x + 60.0, z - 15.0], [x - 35.0, z - 15.0]], y - 26.0, y - 3.0),
        [d::bx("hole", wood, [x - 22.0, y - 60.0, z - 85.0], [x + 45.0, y + 10.0, z - 45.0], 8.0)]);
    this.add(g);
}
fn pliers(t, x, y, z, grip) {
    for s in [-1.0, 1.0] {
        this.add(tube(`${t}_arm${s}`, fitting(), [[x - s * 5.0, y - 10.0, z - 10.0], [x + s * 5.0, y - 10.0, z - 65.0], [x + s * 16.0, y - 10.0, z - 100.0]], 6.0));
        this.add(tube(`${t}_grip${s}`, grip, [[x + s * 16.0, y - 10.0, z - 96.0], [x + s * 24.0, y - 10.0, z - 135.0], [x + s * 22.0, y - 10.0, z - 185.0]], 9.0));
    }
    this.add(rod(`${t}_rivet`, d::black(), [x, y - 19.0, z - 55.0], [x, y - 2.0, z - 55.0], 8.0));
}
fn vise(x, y, z, paint) {
    // y: the front edge of the bench top; the jaws run along x
    let steel = fitting();
    this.add(rod("vise_swivel", paint, [x, y + 75.0, z - 2.0], [x, y + 75.0, z + 28.0], 72.0));
    this.add(d::bx("vise_body", paint, [x - 45.0, y - 5.0, z + 24.0], [x + 45.0, y + 145.0, z + 82.0], 14.0));
    this.add(d::prism_x("vise_back", paint, [[y + 18.0, z + 70.0], [y + 100.0, z + 70.0], [y + 55.0, z + 162.0], [y + 18.0, z + 162.0]], x - 62.0, x + 62.0));
    this.add(d::bx("vise_front", paint, [x - 62.0, y - 62.0, z + 40.0], [x + 62.0, y - 22.0, z + 162.0], 9.0));
    this.add(d::bx("vise_slide", steel, [x - 26.0, y - 40.0, z + 46.0], [x + 26.0, y + 20.0, z + 74.0], 0.0));
    this.add(d::bx("vise_jaw_a", d::black(), [x - 63.0, y - 24.0, z + 136.0], [x + 63.0, y - 15.0, z + 164.0], 0.0));
    this.add(d::bx("vise_jaw_b", d::black(), [x - 63.0, y + 11.0, z + 136.0], [x + 63.0, y + 20.0, z + 164.0], 0.0));
    this.add(d::bx("vise_anvil", steel, [x - 36.0, y + 96.0, z + 80.0], [x + 36.0, y + 140.0, z + 90.0], 0.0));
    this.add(rod("vise_boss", paint, [x, y - 78.0, z + 62.0], [x, y - 60.0, z + 62.0], 24.0));
    this.add(rod("vise_bar", d::chrome(), [x - 92.0, y - 72.0, z + 40.0], [x + 92.0, y - 72.0, z + 84.0], 7.0));
    for s in [-1.0, 1.0] { this.add(rod(`vise_knob${s}`, d::chrome(), [x + s * 86.0, y - 72.0, z + 62.0 + s * 20.6], [x + s * 100.0, y - 72.0, z + 62.0 + s * 24.0], 11.0)); }
}
fn make(s) {
    let w = num(s.box[0]); let dp = num(s.box[1]); let h = num(s.box[2]);
    let seed = if s.contains("seed") && s.seed != () { num(s.seed) } else { 1.0 };
    let pi = d::which(seed, 1, 4);
    let frame = mat(`M_Bench_Frame_${pi}`, [[0.035, 0.11, 0.22], [0.1, 0.11, 0.12], [0.05, 0.14, 0.09], [0.3, 0.32, 0.33]][pi], 0.3, 0.45, "powder_coat");
    let fronts = mat(`M_Bench_Front_${pi}`, [[0.3, 0.33, 0.35], [0.45, 0.06, 0.03], [0.4, 0.43, 0.38], [0.07, 0.17, 0.33]][pi], 0.25, 0.42, "powder_coat");
    let vpaint = mat(`M_Bench_Vise_${pi}`, [[0.45, 0.07, 0.03], [0.04, 0.14, 0.3], [0.45, 0.07, 0.03], [0.04, 0.14, 0.3]][pi], 0.3, 0.4, "enamel");
    let wood_top = dice(seed, 2) < 0.65;
    let wi = d::which(seed, 3, 2);
    let topm = if wood_top { mat(`M_Bench_Top_Wood${wi}`, [[0.33, 0.17, 0.055], [0.2, 0.095, 0.035]][wi], 0.0, 0.55, "wood") } else { mat("M_Bench_Top_Steel", [0.36, 0.38, 0.4], 0.85, 0.42, "brushed_steel") };
    let steel = d::zinc();
    let tw = (if w < 2100.0 { w } else { 2100.0 }) - 12.0;
    let td = if dp - 110.0 < 750.0 { dp - 110.0 } else { 750.0 };
    let back = dp / 2.0; let front = back - td;
    let th = 880.0; let tt = if wood_top { 50.0 } else { 38.0 };
    let m = model();
    let xl = -tw / 2.0; let xr = tw / 2.0;
    // top: planks of wood, or a steel sheet with a turned-down front
    if wood_top {
        let np = 4; let pd = td / np;
        for i in 0..np { m.add(d::bx(`plank${i}`, topm, [xl, front + i * pd, th - tt], [xr, front + (i + 1) * pd - 1.5, th], 3.0)); }
    } else {
        m.add(d::bx("top", topm, [xl, front, th - tt], [xr, back, th], 5.0));
    }
    for x in [xl + 45.0, xr - 45.0] {
        for y in [front + 55.0, back - 40.0] {
            m.add(d::bx(`leg${x}_${y}`, frame, [x - 25.0, y - 25.0, 8.0], [x + 25.0, y + 25.0, th - tt + 3.0], 0.0));
            m.add(d::bx(`foot${x}_${y}`, d::black(), [x - 34.0, y - 34.0, 0.0], [x + 34.0, y + 34.0, 10.0], 3.0));
        }
        m.add(d::bx(`side_rail${x}`, frame, [x - 15.0, front + 70.0, 160.0], [x + 15.0, back - 55.0, 200.0], 0.0));
    }
    m.add(d::bx("apron", frame, [xl + 68.0, front + 36.0, th - tt - 60.0], [xr - 68.0, front + 56.0, th - tt + 2.0], 0.0));
    m.add(d::bx("back_rail", frame, [xl + 68.0, back - 55.0, 160.0], [xr - 68.0, back - 25.0, 200.0], 0.0));
    // the drawer unit, left or right
    let side = if dice(seed, 4) < 0.5 { -1.0 } else { 1.0 };
    let uw = if tw > 1500.0 { 520.0 } else { 420.0 };
    let ux0 = if side < 0.0 { xl + 72.0 } else { xr - 72.0 - uw };
    let cupboard = dice(seed, 5) < 0.25;
    let nd = 2 + d::which(seed, 6, 3);
    let low = if dice(seed, 7) < 0.5 { th - tt - 60.0 - nd * 135.0 } else { 120.0 };
    m.add(d::bx("unit", frame, [ux0, front + 42.0, low], [ux0 + uw, back - 60.0, th - tt + 1.0], 0.0));
    m.add(d::bx("unit_gap", d::dark(), [ux0 + 14.0, front + 40.0, low + 14.0], [ux0 + uw - 14.0, front + 45.0, th - tt - 12.0], 0.0));
    let dz = (th - tt - 14.0 - low - 16.0) / nd;
    let rows = if cupboard { 1 } else { nd };
    for i in 0..rows {
        let z0 = if cupboard { low + 18.0 } else { low + 18.0 + i * dz };
        let z1 = if cupboard { th - tt - 16.0 } else { low + 18.0 + (i + 1) * dz - 6.0 };
        m.add(d::bx(`drawer${i}`, fronts, [ux0 + 19.0, front + 26.0, z0], [ux0 + uw - 19.0, front + 44.0, z1], 0.0));
        let zh = if cupboard { z1 - 70.0 } else { z1 - 36.0 };
        let hx0 = ux0 + 0.3 * uw; let hx1 = ux0 + 0.7 * uw;
        m.add(rod(`pull${i}`, steel, [hx0, front + 8.0, zh], [hx1, front + 8.0, zh], 8.0));
        for x in [hx0 + 12.0, hx1 - 12.0] { m.add(rod(`post${i}_${x}`, steel, [x, front + 8.0, zh], [x, front + 30.0, zh], 6.0)); }
        m.add(d::bx(`card${i}`, d::white(), [ux0 + uw / 2.0 - 35.0, front + 24.0, zh - 42.0], [ux0 + uw / 2.0 + 35.0, front + 28.0, zh - 18.0], 0.0));
    }
    // the other side: a low shelf with a crate or two
    let ox0 = if side < 0.0 { ux0 + uw + 6.0 } else { xl + 68.0 };
    let ox1 = if side < 0.0 { xr - 68.0 } else { ux0 - 6.0 };
    if dice(seed, 8) < 0.75 {
        m.add(d::bx("low_shelf", if wood_top { topm } else { frame }, [ox0 - 10.0, front + 70.0, 198.0], [ox1 + 10.0, back - 30.0, 222.0], 3.0));
        let cm = mat(`M_Bench_Crate_${d::which(seed, 9, 3)}`, [[0.5, 0.05, 0.03], [0.04, 0.18, 0.38], [0.14, 0.15, 0.16]][d::which(seed, 9, 3)], 0.0, 0.5, "plastic");
        let x = ox0 + 40.0;
        for k in 0..2 {
            let cw = 260.0 + 110.0 * dice(seed, 30 + k);
            if x + cw < ox1 - 20.0 && dice(seed, 32 + k) < 0.85 {
                let ch = 140.0 + 90.0 * dice(seed, 34 + k);
                m.add(d::bx(`crate${k}`, cm, [x, front + 110.0, 221.0], [x + cw, back - 70.0, 221.0 + ch], 0.0));
                m.add(d::bx(`crate_lip${k}`, cm, [x - 8.0, front + 102.0, 221.0 + ch - 26.0], [x + cw + 8.0, back - 62.0, 221.0 + ch - 8.0], 0.0));
                m.add(d::bx(`crate_grip${k}`, d::dark(), [x + cw / 2.0 - 55.0, front + 108.0, 221.0 + ch - 70.0], [x + cw / 2.0 + 55.0, front + 113.0, 221.0 + ch - 42.0], 0.0));
            }
            x += cw + 50.0;
        }
    }
    // the vise, at the end without drawers
    m.vise(if side < 0.0 { xr - 190.0 } else { xl + 190.0 }, front, th, vpaint);
    // things left on the top
    if dice(seed, 10) < 0.7 {
        let x = -side * 0.02 * tw + (dice(seed, 11) - 0.5) * 0.2 * tw; let y = front + 0.45 * td;
        m.add(d::bx("box_body", fronts, [x - 190.0, y - 95.0, th - 1.0], [x + 190.0, y + 95.0, th + 120.0], 12.0));
        m.add(d::bx("box_lid", d::black(), [x - 196.0, y - 101.0, th + 112.0], [x + 196.0, y + 101.0, th + 150.0], 0.0));
        m.add(tube("box_handle", d::chrome(), [[x - 80.0, y, th + 146.0], [x - 70.0, y, th + 180.0], [x + 70.0, y, th + 180.0], [x + 80.0, y, th + 146.0]], 8.0));
        for sx in [-90.0, 90.0] { m.add(d::bx(`latch${sx}`, d::chrome(), [x + sx - 16.0, y - 107.0, th + 92.0], [x + sx + 16.0, y - 93.0, th + 132.0], 3.0)); }
    } else {
        let x = -side * 0.05 * tw; let y = front + 0.5 * td;
        for k in 0..3 { let cx = x + (k - 1) * 95.0; let cy = y + 60.0 * dice(seed, 40 + k);
            m.add(lathe(`can${k}`, steel, [cx, cy, th - 1.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [36.0, 0.0], [36.0, 150.0], [30.0, 162.0], [12.0, 170.0], [12.0, 195.0], [0.0, 195.0]]));
            m.add(rod(`can_label${k}`, fronts, [cx, cy, th + 30.0], [cx, cy, th + 120.0], 36.8)); }
    }
    // the tool panel
    let pz0 = th + 130.0; let pz1 = if h - 6.0 < th + 920.0 { h - 6.0 } else { th + 920.0 };
    let py = back - 34.0;
    for x in [xl + 30.0, xr - 30.0] { m.add(d::bx(`upright${x}`, frame, [x - 20.0, back - 30.0, th - tt - 40.0], [x + 20.0, back, pz1], 4.0)); }
    let board = mat(`M_Bench_Board_${pi}`, [[0.5, 0.52, 0.53], [0.33, 0.2, 0.08], [0.55, 0.53, 0.44], [0.09, 0.1, 0.11]][pi], 0.1, 0.55, "print");
    let nx = ((tw - 120.0) / 200.0).to_int(); let nz = ((pz1 - pz0 - 90.0) / 200.0).to_int();
    let holes = [];
    for i in 0..(nx + 1) { for k in 1..(nz + 1) {
        let x = -nx * 100.0 + i * 200.0; let z = pz0 + 40.0 + k * 200.0;
        holes.push(d::bx("hole", board, [x - 5.0, py - 20.0, z - 5.0], [x + 5.0, py + 8.0, z + 5.0], 0.0));
    } }
    m.add(cut(d::bx("panel", board, [xl + 16.0, py, pz0], [xr - 16.0, back - 18.0, pz1 - 14.0], 3.0), holes));
    m.add(d::bx("panel_back", d::dark(), [xl + 20.0, py + 6.0, pz0 + 4.0], [xr - 20.0, py + 10.0, pz1 - 20.0], 0.0));
    m.add(d::bx("panel_cap", frame, [xl + 8.0, py - 6.0, pz1 - 22.0], [xr - 8.0, back, pz1], 5.0));
    // tools hang in a row from one line, each with its own width, in an order the seed chooses
    let grips = [d::red(), d::yellow(), mat("M_Bench_Grip_Blue", [0.02, 0.1, 0.4], 0.0, 0.4, "plastic")];
    let tz = pz1 - 70.0; let drop = tz - pz0 - 10.0;
    let kinds = [["hammer", 160.0], ["spanners", 300.0], ["drivers", 210.0], ["saw", 180.0], ["pliers", 100.0]];
    let order = [];
    let start = d::which(seed, 12, 5); let step = 1 + d::which(seed, 13, 4);
    for i in 0..5 { order.push(kinds[(start + i * step) % 5]); }
    let n = 0;
    for r in 0..1 {
        // what fits in this row, then the spare room shared out between them
        let row = []; let used = 0.0;
        for k in order {
            let what = k[0]; let kw = k[1];
            if used + kw + 30.0 > tw - 130.0 { continue; }
            row.push(k); used += kw + 30.0;
        }
        if row.len() == 0 { continue; }
        let gap = (tw - 130.0 - used) / row.len(); if gap > 150.0 { gap = 150.0; }
        let x = -(used + gap * row.len()) / 2.0 + gap / 2.0 + 15.0;
        let tz = pz1 - 70.0;
        for k in row {
            let what = k[0]; let kw = k[1];
            let cx = x + kw / 2.0;
            if what == "hammer" { m.hammer(`hammer${n}`, cx, py, tz); }
            else if what == "saw" { if drop >= 505.0 { m.saw(`saw${n}`, cx, py, tz); } else { m.hammer(`mallet${n}`, cx, py, tz); } }
            else if what == "spanners" { for j in 0..4 { let l = 290.0 - 38.0 * j; m.spanner(`spanner${n}_${j}`, cx - 100.0 + 68.0 * j - 2.0 * j * j, py, tz, l); } m.add(d::bx(`rail${n}`, d::black(), [cx - 140.0, py - 4.0, tz - 40.0], [cx + 120.0, py + 1.0, tz - 26.0], 0.0)); }
            else if what == "drivers" { for j in 0..4 { m.driver(`driver${n}_${j}`, cx - 75.0 + 50.0 * j, py, tz, 280.0 - 26.0 * j, grips[(j + r) % 3]); } }
            else { m.pliers(`pliers${n}`, cx, py, tz, grips[d::which(seed, 14 + n, 3)]); }
            x += kw + 30.0 + gap; n += 1;
        }
    }
    // a lamp over the work, on some benches
    if dice(seed, 16) < 0.4 && h >= pz1 + 130.0 {
        for x in [xl + 30.0, xr - 30.0] { m.add(rod(`lamp_arm${x}`, frame, [x, back - 15.0, pz1 - 4.0], [x, back - 15.0, pz1 + 85.0], 12.0)); m.add(rod(`lamp_reach${x}`, frame, [x, back - 15.0, pz1 + 80.0], [x, back - 180.0, pz1 + 80.0], 12.0)); }
        m.add(d::bx("task_lamp", steel, [xl + 40.0, back - 230.0, pz1 + 68.0], [xr - 40.0, back - 150.0, pz1 + 112.0], 0.0));
        m.add(d::bx("task_light", glow("M_Bench_Light", [1.0, 0.9, 0.72], 4.0), [xl + 70.0, back - 215.0, pz1 + 60.0], [xr - 70.0, back - 165.0, pz1 + 71.0], 0.0));
    }
    m
}
