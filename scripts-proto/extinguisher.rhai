// PROTOTYPE dressing: a fire extinguisher on a wall bracket with its sign above. The box's bottom is the bottom of
// the extinguisher; the room hangs it (z 900 or so).
import "_dress" as d;
fn help() {
    #{ makes: "PROTOTYPE: a fire extinguisher on a wall bracket with a sign above",
       fits: #{ kind: "wallitem", min: [280, 210, 900], max: [700, 400, 1500], clear: 500, styles: ["industrial"], ports: [] },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number: powder, CO2 or foam" },
       example: #{ box: [350, 250, 1000], seed: 1 } }
}
fn make(s) {
    let w = num(s.box[0]); let dp = num(s.box[1]); let h = num(s.box[2]);
    let seed = if s.contains("seed") && s.seed != () { num(s.seed) } else { 1.0 };
    let kind = d::which(seed, 1, 4);                          // 0 powder 6 kg, 1 CO2 5 kg, 2 foam 9 l, 3 powder 2 kg
    let r = [80.0, 76.0, 92.0, 55.0][kind];
    let body_h = [430.0, 560.0, 480.0, 300.0][kind];
    let back = dp / 2.0;
    let cy = back - 14.0 - r;                                 // the cylinder stands off the wall on its bracket
    let red = d::red(); let black = d::black(); let steel = d::zinc();
    let m = model();
    let shoulder = if kind == 1 { 0.85 * r } else { 0.45 * r };
    let z0 = 12.0; let zs = z0 + body_h;
    m.add(lathe("cylinder", red, [0.0, cy, z0], [0.0, 0.0, 1.0], [[0.0, 0.0], [r - 10.0, 0.0], [r - 2.0, 4.0], [r, 14.0], [r, body_h - shoulder], [0.94 * r, body_h - 0.6 * shoulder], [0.75 * r, body_h - 0.25 * shoulder], [0.42 * r, body_h - 0.04 * shoulder], [22.0, body_h], [0.0, body_h]]));
    m.add(lathe("foot_ring", black, [0.0, cy, z0 - 12.0], [0.0, 0.0, 1.0], [[0.0, 4.0], [r - 8.0, 4.0], [r - 6.0, 0.0], [r + 1.0, 0.0], [r + 1.0, 26.0], [r - 3.0, 26.0], [r - 8.0, 13.0], [0.0, 13.0]]));
    // the label: a white field with a red rule and pictograms
    let lz = z0 + 0.18 * body_h; let lh = 0.5 * body_h;
    m.add(lathe("label", d::white(), [0.0, cy, lz], [0.0, 0.0, 1.0], [[r - 3.0, 0.0], [r + 0.8, 0.0], [r + 0.8, lh], [r - 3.0, lh]]));
    m.add(lathe("label_band", [mat("M_Ext_Band_Powder", [0.02, 0.1, 0.45], 0.0, 0.4, "print"), black, mat("M_Ext_Band_Foam", [0.75, 0.55, 0.25], 0.0, 0.4, "print"), mat("M_Ext_Band_Powder", [0.02, 0.1, 0.45], 0.0, 0.4, "print")][kind], [0.0, cy, lz + 0.68 * lh], [0.0, 0.0, 1.0], [[r - 2.0, 0.0], [r + 1.6, 0.0], [r + 1.6, 0.2 * lh], [r - 2.0, 0.2 * lh]]));
    // the fire classes: three pictograms on the curve of the label, each a coloured tile with a white mark
    let tiles = [mat("M_Ext_Class_A", [0.02, 0.3, 0.06], 0.0, 0.4, "print"), black, mat("M_Ext_Class_C", [0.02, 0.08, 0.4], 0.0, 0.4, "print")];
    for k in 0..3 {
        let q = 0.34 * r; let a = 27.0 * (k - 1);
        let tile = d::bx(`picto${k}`, tiles[k], [-q / 2.0, cy - r - 2.2, lz + 0.1 * lh], [q / 2.0, cy - r + 9.0, lz + 0.1 * lh + q], 0.0);
        m.add(tile.turned([0.0, cy, 0.0], [0.0, 0.0, 1.0], a));
        let mark = d::prism_y(`mark${k}`, d::white(), [[-0.32 * q, lz + 0.1 * lh + 0.2 * q], [0.32 * q, lz + 0.1 * lh + 0.2 * q], [0.08 * q, lz + 0.1 * lh + 0.82 * q]], cy - r - 3.0, cy - r - 1.8);
        m.add(mark.turned([0.0, cy, 0.0], [0.0, 0.0, 1.0], a));
    }
    for j in 0..3 {
        for a in [-24.0, -12.0, 0.0, 12.0, 24.0] {
            if j == 2 && a > 0.0 { continue; }
            let z = lz + 0.36 * lh + 0.09 * lh * j;
            m.add(d::bx(`text${j}_${a}`, black, [-0.09 * r, cy - r - 1.7, z], [0.09 * r, cy - r + 5.0, z + 0.035 * lh], 0.0).turned([0.0, cy, 0.0], [0.0, 0.0, 1.0], a));
        }
    }
    // the valve: neck, body, carry handle and squeeze lever, pin
    m.add(rod("neck", steel, [0.0, cy, zs - 6.0], [0.0, cy, zs + 26.0], 24.0));
    m.add(d::bx("valve", black, [-22.0, cy - 22.0, zs + 20.0], [22.0, cy + 22.0, zs + 62.0], 6.0));
    m.add(d::prism_x("carry", black, [[cy - 20.0, zs + 34.0], [cy - 20.0, zs + 48.0], [cy - 92.0, zs + 58.0], [cy - 96.0, zs + 46.0]], -12.0, 12.0));
    m.add(d::prism_x("lever", red, [[cy + 6.0, zs + 62.0], [cy + 6.0, zs + 76.0], [cy - 90.0, zs + 96.0], [cy - 94.0, zs + 85.0]], -13.0, 13.0));
    m.add(d::bx("lever_post", black, [-9.0, cy - 2.0, zs + 56.0], [9.0, cy + 16.0, zs + 75.0], 2.0));
    let ring = []; for k in 0..14 { let a = 2.0 * PI() * k / 14.0; ring.push([33.0 + 13.0 * a.cos(), cy - 4.0, zs + 62.0 + 13.0 * a.sin()]); }
    m.add(loop_tube("pin_ring", d::chrome(), ring, 2.5));
    m.add(rod("pin", d::chrome(), [-4.0, cy - 4.0, zs + 66.0], [26.0, cy - 4.0, zs + 66.0], 2.5));
    if kind != 1 {
        // the gauge looks to the front
        m.add(rod("gauge_case", d::chrome(), [-20.0, cy - 30.0, zs + 36.0], [-20.0, cy - 14.0, zs + 36.0], 17.0));
        m.add(rod("gauge_face", d::white(), [-20.0, cy - 31.5, zs + 36.0], [-20.0, cy - 28.0, zs + 36.0], 14.0));
        m.add(d::prism_y("gauge_green", mat("M_Ext_Gauge_Green", [0.02, 0.4, 0.05], 0.0, 0.4, "print"), [[-20.0, zs + 36.0], [-27.0, zs + 46.0], [-13.0, zs + 46.0]], cy - 32.5, cy - 30.0));
        m.add(d::bx("needle", black, [-21.0, cy - 33.4, zs + 35.0], [-19.0, cy - 31.0, zs + 47.0], 0.0));
    }
    // hose from the valve down the side; a nozzle, or the CO2 horn
    let hx = r + 16.0;
    m.add(tube("hose", d::rubber(), [[14.0, cy, zs + 40.0], [40.0, cy, zs + 44.0], [0.8 * hx, cy - 8.0, zs + 24.0], [hx, cy - 14.0, zs - 30.0], [hx + 4.0, cy - 20.0, z0 + 0.62 * body_h], [hx - 4.0, cy - 28.0, z0 + 0.46 * body_h]], 9.0));
    let nz = z0 + 0.46 * body_h;
    if kind == 1 {
        m.add(lathe("horn", black, [hx - 4.0, cy - 28.0, nz + 6.0], [0.0, 0.0, -1.0], [[0.0, 0.0], [13.0, 0.0], [15.0, 60.0], [36.0, 190.0], [31.0, 190.0], [0.0, 70.0]]));
    } else {
        m.add(lathe("nozzle", black, [hx - 4.0, cy - 28.0, nz + 6.0], [0.0, 0.0, -1.0], [[0.0, 0.0], [11.0, 0.0], [11.0, 30.0], [15.0, 72.0], [9.0, 74.0], [0.0, 74.0]]));
    }
    m.add(d::bx("hose_clip", black, [r - 6.0, cy - 30.0, z0 + 0.6 * body_h], [hx + 10.0, cy - 8.0, z0 + 0.6 * body_h + 16.0], 2.0));
    // wall bracket: a back plate, a hook over the neck, a strap round the body
    m.add(d::bx("back_plate", steel, [-28.0, back - 6.0, z0 + 0.3 * body_h], [28.0, back, zs + 70.0], 2.0));
    m.add(d::bx("hook", steel, [-16.0, cy + 18.0, zs + 8.0], [16.0, back - 3.0, zs + 18.0], 2.0));
    m.add(d::bx("stand_off", steel, [-20.0, cy + r - 8.0, z0 + 0.7 * body_h], [20.0, back - 3.0, z0 + 0.7 * body_h + 30.0], 2.0));
    m.add(lathe("strap", black, [0.0, cy, z0 + 0.7 * body_h + 2.0], [0.0, 0.0, 1.0], [[r - 3.0, 0.0], [r + 3.0, 0.0], [r + 3.0, 24.0], [r - 3.0, 24.0]]));
    // the sign: red, white rim, a white extinguisher and flame, an arrow down
    let sw = if w - 12.0 < 250.0 { w - 12.0 } else { 250.0 }; let sz = h - sw; let f = back - 4.0;
    m.add(d::bx("sign", d::white(), [-sw / 2.0, f, sz], [sw / 2.0, back, h], 1.5));
    m.add(d::bx("sign_field", red, [-0.46 * sw, f - 1.2, sz + 0.04 * sw], [0.46 * sw, f + 1.0, h - 0.04 * sw], 0.0));
    let wp = d::white();
    let px = |u| u * sw; let pz = |v| sz + v * sw;
    m.add(d::bx("sign_body", wp, [px.call(-0.19), f - 2.4, pz.call(0.29)], [px.call(0.01), f, pz.call(0.68)], 0.0));
    m.add(d::prism_y("sign_shoulder", wp, [[px.call(-0.19), pz.call(0.679)], [px.call(0.01), pz.call(0.679)], [px.call(-0.05), pz.call(0.75)], [px.call(-0.13), pz.call(0.75)]], f - 2.3, f));
    m.add(d::bx("sign_neck", wp, [px.call(-0.12), f - 2.2, pz.call(0.74)], [px.call(-0.06), f, pz.call(0.8)], 0.0));
    m.add(d::bx("sign_lever", wp, [px.call(-0.21), f - 2.0, pz.call(0.79)], [px.call(-0.02), f, pz.call(0.83)], 0.0));
    m.add(d::prism_y("sign_flame", wp, [[px.call(0.1), pz.call(0.4)], [px.call(0.18), pz.call(0.29)], [px.call(0.29), pz.call(0.38)], [px.call(0.27), pz.call(0.5)], [px.call(0.17), pz.call(0.72)], [px.call(0.14), pz.call(0.56)]], f - 2.6, f));
    m.add(d::bx("sign_arrow_shaft", wp, [px.call(-0.035), f - 2.2, pz.call(0.17)], [px.call(0.035), f, pz.call(0.25)], 0.0));
    m.add(d::prism_y("sign_arrow", wp, [[px.call(-0.09), pz.call(0.18)], [px.call(0.0), pz.call(0.075)], [px.call(0.09), pz.call(0.18)]], f - 2.5, f));
    m
}
