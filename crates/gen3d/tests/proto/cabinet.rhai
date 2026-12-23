// PROTOTYPE dressing: an electrical control cabinet: door(s) on two hinges with a swing handle in a dark frame gap,
// operator panel, ventilation grille, warning plate, plinth, lifting eyes, a cable gland on top (port "cable").
import "_dress" as d;
fn help() {
    #{ makes: "PROTOTYPE: an electrical control cabinet that fits a box",
       fits: #{ kind: "cabinet", min: [500, 350, 1100], max: [1200, 700, 2200], clear: 800, styles: ["industrial"], ports: ["cable"] },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number, another cabinet" },
       example: #{ box: [800, 500, 1900], seed: 5 } }
}
fn make(s) {
    let w = num(s.box[0]); let dp = num(s.box[1]); let h = num(s.box[2]);
    let seed = if s.contains("seed") && s.seed != () { num(s.seed) } else { 1.0 };
    let pi = d::which(seed, 1, 4);
    let paint = mat(`M_Cabinet_Paint_${pi}`, [[0.52, 0.53, 0.5], [0.33, 0.36, 0.37], [0.55, 0.5, 0.38], [0.09, 0.17, 0.27]][pi], 0.2, 0.42, "powder_coat");
    let steel = d::zinc();
    let cw = (if w < 1200.0 { w } else { 1200.0 }) - 16.0;
    let reach = 66.0;                                        // what stands out of the door
    let cd = if dp - reach - 24.0 < 560.0 { dp - reach - 24.0 } else { 560.0 };
    let back = dp / 2.0; let face = back - cd;               // the front of the enclosure
    let base = d::pick(seed, 2, [100.0, 100.0, 200.0]);
    let eye = 62.0;
    let top = h - eye;
    let m = model();
    m.add(d::bx("plinth", d::black(), [-cw / 2.0 + 6.0, face + 14.0, 0.0], [cw / 2.0 - 6.0, back - 4.0, base + 2.0], 3.0));
    for sx in [-1.0, 1.0] { m.add(d::screw(`plinth_bolt${sx}`, sx * (cw / 2.0 - 36.0), face + 14.0, base / 2.0, 7.0)); }
    m.add(d::bx("enclosure", paint, [-cw / 2.0, face, base], [cw / 2.0, back, top - 14.0], 7.0));
    m.add(d::bx("roof", paint, [-cw / 2.0 - 7.0, face - 24.0, top - 16.0], [cw / 2.0 + 7.0, back, top], 5.0));
    let two = cw >= 880.0 || (cw >= 760.0 && dice(seed, 3) < 0.4);
    let dz0 = base + 26.0; let dz1 = top - 42.0;
    m.add(d::bx("gap", d::dark(), [-cw / 2.0 + 17.0, face - 1.5, dz0 - 7.0], [cw / 2.0 - 17.0, face + 3.0, dz1 + 7.0], 0.0));
    let f = face - 22.0;                                     // the door face
    let leaves = if two { [[-cw / 2.0 + 23.0, -3.0, -1.0], [3.0, cw / 2.0 - 23.0, 1.0]] } else { [[-cw / 2.0 + 23.0, cw / 2.0 - 23.0, if dice(seed, 4) < 0.5 { -1.0 } else { 1.0 }]] };
    let n = 0;
    for l in leaves {
        let x0 = l[0]; let x1 = l[1]; let side = l[2];       // side: where its hinges are
        m.add(d::bx(`door${n}`, paint, [x0, f, dz0], [x1, face - 4.0, dz1], 5.0));
        let hx = if side < 0.0 { x0 - 2.0 } else { x1 + 2.0 };
        let hl = if dz1 - dz0 > 1300.0 { 120.0 } else { 90.0 };
        for z in [dz0 + 0.12 * (dz1 - dz0), dz0 + 0.88 * (dz1 - dz0) - hl] {
            m.add(rod(`hinge${n}_${z}`, steel, [hx, f - 3.0, z], [hx, f - 3.0, z + hl], 11.0));
            m.add(rod(`hinge_pin${n}_${z}`, d::black(), [hx, f - 3.0, z - 6.0], [hx, f - 3.0, z + hl + 6.0], 5.0));
            m.add(d::bx(`hinge_leaf${n}_${z}`, steel, [if side < 0.0 { hx } else { hx - 26.0 }, f - 4.0, z + 4.0], [if side < 0.0 { hx + 26.0 } else { hx }, f + 2.0, z + hl - 4.0], 1.5));
        }
        n += 1;
    }
    // the swing handle, on the leading edge of the first door
    let l = leaves[leaves.len() - 1]; let lside = l[2];
    let hx = if lside < 0.0 { l[1] - 42.0 } else { l[0] + 42.0 };
    let hz = dz0 + 0.5 * (dz1 - dz0);
    m.add(d::bx("handle_base", d::black(), [hx - 21.0, f - 13.0, hz - 105.0], [hx + 21.0, f + 2.0, hz + 105.0], 0.0));
    m.add(d::bx("handle_lever", d::chrome(), [hx - 11.0, f - 36.0, hz - 80.0], [hx + 11.0, f - 20.0, hz + 72.0], 7.0));
    m.add(rod("handle_hub", d::chrome(), [hx, f - 30.0, hz + 55.0], [hx, f - 10.0, hz + 55.0], 15.0));
    m.add(rod("handle_lock", d::red(), [hx, f - 18.0, hz - 90.0], [hx, f - 11.0, hz - 90.0], 9.0));
    // operator panel: across the leaf without the handle (or the only one), in the upper third
    let o = leaves[0];
    let ox0 = o[0] + 45.0; let ox1 = o[1] - 45.0;
    if !two { if lside < 0.0 { ox1 = hx - 40.0; } else { ox0 = hx + 40.0; } }
    let pw = if ox1 - ox0 > 460.0 { 460.0 } else { ox1 - ox0 }; let px = (ox0 + ox1) / 2.0;
    let kind = d::which(seed, 5, 3);
    let zt = dz1 - 80.0;
    let sh = if kind == 1 { 0.6 * pw } else { 0.7 * pw }; if sh > 280.0 { sh = 280.0; }
    let top_gen = if kind == 1 { gen("gauges", #{ size: [pw, sh], count: 1, seed: seed }) } else { gen("display", #{ size: [pw, sh], style: "wave", seed: seed, high: 34.0 }) };
    m.place("screen", top_gen.faced([0.0, -1.0, 0.0], [px, f + 1.0, zt - sh / 2.0]));
    // the operator panel: a plate with pilot lamps, push buttons and a selector, each with its legend plate
    let ch = 200.0;
    let cz = zt - sh - 40.0 - ch / 2.0;
    let pz = cz - ch / 2.0; let ow = if pw > 340.0 { 340.0 } else { pw };
    m.add(d::bx("op_plate", steel, [px - ow / 2.0, f - 4.0, pz], [px + ow / 2.0, f + 2.0, pz + ch], 1.5));
    let lamps = [glow("M_Cabinet_Lamp_Green", [0.05, 1.0, 0.2], 3.0), glow("M_Cabinet_Lamp_Amber", [1.0, 0.55, 0.02], 3.0), glow("M_Cabinet_Lamp_Red", [1.0, 0.05, 0.02], 3.0)];
    let push = [mat("M_Cabinet_Button_Green", [0.02, 0.35, 0.07], 0.0, 0.35, "plastic"), d::red(), d::black()];
    for k in 0..3 {
        let x = px + (k - 1) * 0.3 * ow;
        for row in [[pz + 148.0, 0], [pz + 62.0, 1]] {
            let z = row[0]; let kind = row[1];
            m.add(rod(`bezel${kind}_${k}`, d::chrome(), [x, f - 9.0, z], [x, f - 3.0, z], 23.0));
            if kind == 0 { m.add(lathe(`lamp${k}`, lamps[(k + d::which(seed, 7, 3)) % 3], [x, f - 8.0, z], [0.0, -1.0, 0.0], [[0.0, 0.0], [16.0, 0.0], [15.0, 7.0], [9.0, 12.0], [0.0, 13.0]])); }
            else if k == 1 && dice(seed, 8) < 0.7 {
                m.add(rod("selector", d::black(), [x, f - 18.0, z], [x, f - 8.0, z], 17.0));
                m.add(d::bx("selector_grip", d::black(), [x - 6.0, f - 32.0, z - 18.0], [x + 6.0, f - 16.0, z + 18.0], 0.0));
            } else { m.add(rod(`button${k}`, push[(k + d::which(seed, 9, 3)) % 3], [x, f - 17.0, z], [x, f - 8.0, z], 16.0)); }
            m.add(d::bx(`legend${kind}_${k}`, d::white(), [x - 32.0, f - 5.5, z - 45.0], [x + 32.0, f - 3.0, z - 29.0], 0.0));
            m.add(d::bx(`word${kind}_${k}`, d::black(), [x - 22.0, f - 6.3, z - 40.0], [x + 22.0 - 10.0 * dice(seed, 60 + k), f - 5.0, z - 34.0], 0.0));
        }
    }
    // emergency stop under them: yellow collar, red mushroom
    let ez = cz - ch / 2.0 - 75.0;
    if ez > dz0 + 0.42 * (dz1 - dz0) - 80.0 {
        m.add(rod("estop_collar", d::yellow(), [px, f - 6.0, ez], [px, f + 2.0, ez], 44.0));
        m.add(lathe("estop", d::red(), [px, f - 5.0, ez], [0.0, -1.0, 0.0], [[0.0, 0.0], [13.0, 0.0], [13.0, 18.0], [28.0, 20.0], [30.0, 28.0], [23.0, 38.0], [0.0, 42.0]]));
    }
    // warning plate and ventilation grille
    let wz = dz0 + 0.37 * (dz1 - dz0);
    m.add(d::warning("warn", px, f, wz, if pw > 260.0 { 170.0 } else { 0.6 * pw }));
    let gw = if pw > 340.0 { 340.0 } else { pw };
    let gz = dz0 + 70.0; let gh = 0.17 * (dz1 - dz0); if gh > 230.0 { gh = 230.0; }
    for l in leaves {
        let gx = if two { (l[0] + l[1]) / 2.0 } else { px };
        let g = if gw > l[1] - l[0] - 90.0 { l[1] - l[0] - 90.0 } else { gw };
        m.add(d::bx(`grille_back${gx}`, d::dark(), [gx - g / 2.0 + 8.0, f - 2.0, gz + 8.0], [gx + g / 2.0 - 8.0, f + 2.0, gz + gh - 8.0], 0.0));
        for e in [[-g / 2.0, -g / 2.0 + 12.0, 0.0, gh], [g / 2.0 - 12.0, g / 2.0, 0.0, gh], [-g / 2.0 + 10.0, g / 2.0 - 10.0, 0.0, 12.0], [-g / 2.0 + 10.0, g / 2.0 - 10.0, gh - 12.0, gh]] {
            m.add(d::bx(`grille_frame${gx}_${e[0]}_${e[2]}`, steel, [gx + e[0], f - 9.0, gz + e[2]], [gx + e[1], f + 2.0, gz + e[3]], 0.0));
        }
        let slats = ((gh - 24.0) / 24.0).to_int();
        let step = (gh - 26.0) / slats;
        for k in 0..slats {
            let z = gz + 13.0 + step * k;
            m.add(d::prism_x(`slat${gx}_${k}`, steel, [[f - 8.0, z + 2.0], [f - 6.0, z], [f, z + 0.65 * step], [f - 2.0, z + 0.65 * step + 2.0]], gx - g / 2.0 + 7.0, gx + g / 2.0 - 7.0));
        }
    }
    // lifting eyes
    for sx in [-1.0, 1.0] {
        let x = sx * (cw / 2.0 - 60.0); let y = back - 0.5 * cd;
        m.add(rod(`eye_foot${sx}`, steel, [x, y, top - 2.0], [x, y, top + 11.0], 20.0));
        let ring = []; for k in 0..8 { let a = 2.0 * PI() * k / 8.0; ring.push([x + 19.0 * a.cos(), y, top + 33.0 + 19.0 * a.sin()]); }
        m.add(loop_tube(`eye${sx}`, steel, ring, 7.0));
    }
    // the cable: a gland on the roof, the port at its mouth
    let gx = 0.2 * cw; let gy = back - 0.3 * cd;
    m.add(rod("gland_body", d::zinc(), [gx, gy, top - 2.0], [gx, gy, top + 18.0], 26.0));
    m.add(lathe("gland_nut", d::black(), [gx, gy, top + 16.0], [0.0, 0.0, 1.0], [[0.0, 0.0], [23.0, 0.0], [23.0, 26.0], [17.0, eye - 18.0], [0.0, eye - 18.0]]));
    m.port("cable", [gx, gy, h - 2.0], [0.0, 0.0, 1.0], #{ kind: "cable", size: 28.0 });
    m
}
