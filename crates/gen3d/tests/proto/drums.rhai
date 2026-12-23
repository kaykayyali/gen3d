// PROTOTYPE dressing: 200 l steel drums (585 x 880) on a spill pallet.
import "_dress" as d;
fn help() {
    #{ makes: "PROTOTYPE: 1 to 4 steel 200 l drums on a spill pallet",
       fits: #{ kind: "drums", min: [720, 720, 1100], max: [2600, 1500, 1800], clear: 600, styles: ["industrial"], ports: [] },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number, other drums" },
       example: #{ box: [1400, 800, 1200], seed: 3 } }
}
// a turned shape with 56 sides: a third of the triangles a true lathe spends on a 585 mm drum
fn turned_loft(n, m, x, y, z, profile) {
    let rings = [];
    for p in profile {
        let o = [];
        for k in 0..56 { let a = 2.0 * PI() * k / 56.0; o.push([x + p[0] * a.cos(), y + p[0] * a.sin()]); }
        rings.push([o, z + p[1]]);
    }
    loft(n, m, rings)
}
fn drum(t, x, y, z, seed, k, paint, band) {
    let r = 286.0;
    // bottom chime, two rolling hoops, top chime with the lid sunk inside it
    this.add(turned_loft(`${t}_shell`, paint, x, y, z, [
        [292.5, 0.0], [292.5, 16.0], [r, 24.0], [r, 282.0], [292.5, 297.0], [r, 312.0], [r, 568.0], [292.5, 583.0], [r, 598.0],
        [r, 856.0], [292.5, 864.0], [292.5, 880.0], [281.0, 880.0], [276.0, 866.0]]));
    let turn = 360.0 * dice(seed, k);
    for b in [[175.0, 36.0, 0.0], [175.0, 20.0, 180.0]] {
        let p = turn_point([x + b[0], y, z + 866.0], [x, y, 0.0], [0.0, 0.0, 1.0], turn + b[2]);
        this.add(rod(`${t}_collar${b[2]}`, paint, [p[0], p[1], z + 864.0], [p[0], p[1], z + 871.0], b[1] + 10.0));
        this.add(rod(`${t}_bung${b[2]}`, d::zinc(), [p[0], p[1], z + 870.0], [p[0], p[1], z + 878.0], b[1]));
        this.add(d::bx(`${t}_key${b[2]}`, d::zinc(), [p[0] - 0.6 * b[1], p[1] - 4.0, z + 877.0], [p[0] + 0.6 * b[1], p[1] + 4.0, z + 879.5], 0.0));
    }
    // a label wrapped round the front, between the hoops, with a hazard diamond
    let style = d::which(seed, k + 1, 3);
    if style > 0 {
        this.add(turned_loft(`${t}_label`, band, x, y, z, [[r - 3.0, 345.0], [r + 1.4, 345.0], [r + 1.4, 535.0], [r - 3.0, 535.0]]));
    }
    if style != 1 {
        let cz = z + 440.0;
        this.add(d::prism_y(`${t}_diamond`, d::black(), [[x, cz - 80.0], [x + 80.0, cz], [x, cz + 80.0], [x - 80.0, cz]], y - r - 4.0, y - r + 14.0));
        this.add(d::prism_y(`${t}_diamond_in`, d::pick(seed, k + 2, [d::red(), d::yellow(), d::white()]), [[x, cz - 68.0], [x + 68.0, cz], [x, cz + 68.0], [x - 68.0, cz]], y - r - 5.5, y - r - 3.0));
        this.add(d::prism_y(`${t}_mark`, d::black(), [[x - 18.0, cz - 22.0], [x + 18.0, cz - 22.0], [x, cz + 30.0]], y - r - 6.5, y - r - 4.5));
    }
}
fn make(s) {
    let w = num(s.box[0]); let dp = num(s.box[1]); let h = num(s.box[2]);
    let seed = if s.contains("seed") && s.seed != () { num(s.seed) } else { 1.0 };
    let cell = 630.0; let rim = 40.0;
    let fit = [];
    for r in [1, 2] { for c in [1, 2, 3, 4] { if r * c <= 4 && c * cell + 2.0 * rim <= w && r * cell + 2.0 * rim <= dp { fit.push([c, r]); } } }
    if fit.len() == 0 { throw `a drum on its pallet needs 710 x 710 mm`; }
    let most = 0; for f in fit { if f[0] * f[1] > most { most = f[0] * f[1]; } }
    let good = fit.filter(|f| f[0] * f[1] >= most - 1);
    let ch = d::pick(seed, 1, good);
    let cols = ch[0]; let rows = ch[1];
    // places on the pallet; sometimes one stays free
    let spots = [];
    for j in 0..rows { for i in 0..cols { spots.push([(i - (cols - 1) / 2.0) * cell, j]); } }
    let empty = if spots.len() >= 3 && dice(seed, 2) < 0.4 { d::which(seed, 3, cols) } else { -1 };
    let pw = cols * cell + 2.0 * rim; let pd = rows * cell + 2.0 * rim;
    let back = dp / 2.0; let front = back - pd;
    let steel_pal = dice(seed, 4) < 0.4;
    let pal = if steel_pal { d::zinc() } else { mat("M_Drums_Pallet_Yellow", [0.75, 0.46, 0.01], 0.0, 0.6, "safety_paint") };
    let grate = if steel_pal { mat("M_Drums_Grating", [0.2, 0.21, 0.22], 0.8, 0.45, "steel") } else { mat("M_Drums_Grating_Black", [0.035, 0.035, 0.04], 0.0, 0.6, "plastic") };
    let ph = 180.0;
    let m = model();
    let xl = -pw / 2.0; let xr = pw / 2.0;
    // a sump on feet with forklift room under it
    for x in [xl + 55.0, 0.0, xr - 55.0] { for y in [front + 55.0, back - 55.0] { m.add(d::bx(`foot${x}_${y}`, pal, [x - 50.0, y - 50.0, 0.0], [x + 50.0, y + 50.0, 74.0], 0.0)); } }
    m.add(d::bx("sump_floor", pal, [xl + 6.0, front + 6.0, 70.0], [xr - 6.0, back - 6.0, 100.0], 8.0));
    for e in [[xl, xr, front, front + rim], [xl, xr, back - rim, back], [xl, xl + rim, front + rim - 8.0, back - rim + 8.0], [xr - rim, xr, front + rim - 8.0, back - rim + 8.0]] {
        m.add(d::bx(`wall${e[0]}_${e[2]}`, pal, [e[0], e[2], 82.0], [e[1], e[3], ph + 4.0], 9.0));
    }
    m.add(d::bx("sump_dark", d::dark(), [xl + rim - 4.0, front + rim - 4.0, 98.0], [xr - rim + 4.0, back - rim + 4.0, 120.0], 0.0));
    let nb = ((pd - 2.0 * rim) / 80.0).to_int();
    let step = (pd - 2.0 * rim) / nb;
    for k in 0..nb { let y = front + rim + k * step; m.add(d::bx(`bar${k}`, grate, [xl + rim - 4.0, y + 12.0, ph - 22.0], [xr - rim + 4.0, y + step - 12.0, ph], 0.0)); }
    for i in 0..(cols + 1) { let x = xl + rim + i * (pw - 2.0 * rim) / cols; m.add(d::bx(`cross${i}`, grate, [x - 6.0, front + rim - 4.0, ph - 38.0], [x + 6.0, back - rim + 4.0, ph - 14.0], 0.0)); }
    let tones = [[0.02, 0.09, 0.3], [0.02, 0.09, 0.3], [0.025, 0.028, 0.033], [0.04, 0.17, 0.08], [0.42, 0.04, 0.02], [0.36, 0.38, 0.4]];
    let base = d::which(seed, 5, 6);
    let bands = [d::white(), d::yellow(), d::white()];
    let n = 0; let tops = [];
    for p in spots {
        let y = front + rim + cell / 2.0 + p[1] * cell;
        if n == empty { n += 1; continue; }
        let c = if dice(seed, 20 + n) < 0.6 { base } else { d::which(seed, 30 + n, 6) };
        m.drum(`drum${n}`, p[0], y, ph - 1.0, seed, 40 + 10 * n, mat(`M_Drums_Paint_${c}`, tones[c], 0.35, 0.38, "safety_paint"), bands[d::which(seed, 6, 3)]);
        tops.push([p[0], y]); n += 1;
    }
    // on some, a hand pump or a funnel in a bung
    let z = ph + 876.0;
    let t = tops[tops.len() - 1];
    if h >= 1520.0 && dice(seed, 7) < 0.6 {
        let red = d::red(); let x = t[0]; let y = t[1];
        m.add(rod("pump_stem", d::zinc(), [x, y, z - 20.0], [x, y, z + 190.0], 17.0));
        m.add(lathe("pump_body", red, [x - 40.0, y, z + 215.0], [1.0, 0.0, 0.0], [[0.0, 0.0], [62.0, 0.0], [66.0, 8.0], [66.0, 62.0], [62.0, 70.0], [0.0, 70.0]]));
        m.add(tube("pump_crank", d::zinc(), [[x + 28.0, y, z + 215.0], [x + 62.0, y, z + 215.0], [x + 62.0, y, z + 320.0]], 9.0));
        m.add(rod("pump_knob", d::black(), [x + 58.0, y, z + 320.0], [x + 120.0, y, z + 320.0], 16.0));
        m.add(tube("pump_spout", d::zinc(), [[x, y - 30.0, z + 230.0], [x, y - 150.0, z + 265.0], [x, y - 240.0, z + 250.0], [x, y - 275.0, z + 200.0]], 14.0));
    } else if h >= 1215.0 && dice(seed, 8) < 0.6 {
        m.add(lathe("funnel", d::pick(seed, 9, [d::red(), d::yellow(), d::zinc()]), [t[0] - 60.0, t[1] + 30.0, z - 11.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [28.0, 0.0], [34.0, 45.0], [110.0, 140.0], [116.0, 150.0], [102.0, 148.0], [30.0, 60.0], [0.0, 55.0]]));
    }
    m
}
