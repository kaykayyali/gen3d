// PROTOTYPE dressing: a row of steel lockers.
import "_dress" as d;
fn help() {
    #{ makes: "PROTOTYPE: a row of 1 to 4 steel lockers with louvred doors, on a plinth or feet",
       fits: #{ kind: "locker", min: [320, 420, 1800], max: [1700, 650, 2300], clear: 700, styles: ["industrial"], ports: [] },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number, another locker" },
       example: #{ box: [900, 500, 1850], seed: 3 } }
}
fn make(s) {
    let w = num(s.box[0]); let dp = num(s.box[1]); let h = num(s.box[2]);
    let seed = if s.contains("seed") && s.seed != () { num(s.seed) } else { 1.0 };
    let pi = d::which(seed, 1, 5);
    let body = mat(`M_Locker_Body_${pi}`, [[0.33, 0.35, 0.36], [0.33, 0.35, 0.36], [0.05, 0.09, 0.15], [0.52, 0.5, 0.42], [0.05, 0.13, 0.09]][pi], 0.25, 0.45, "powder_coat");
    let door = mat(`M_Locker_Door_${pi}`, [[0.07, 0.17, 0.33], [0.42, 0.44, 0.45], [0.1, 0.2, 0.34], [0.6, 0.57, 0.47], [0.11, 0.25, 0.17]][pi], 0.25, 0.4, "powder_coat");
    let steel = d::zinc();
    // compartments are sold 300 and 400 wide
    let fit = [];
    for cw in [300.0, 400.0] { for n in 1..5 { if n * cw <= w - 4.0 && !(n == 1 && w >= 700.0) { fit.push([cw, n]); } } }
    if fit.len() == 0 { throw `a locker needs 304 mm of width at least, not ${w}`; }
    let widest = 0.0; for f in fit { let t = f[0] * f[1]; if t > widest { widest = t; } }
    let good = fit.filter(|f| f[0] * f[1] >= widest - 250.0);
    let ch = d::pick(seed, 2, good);
    let cw = ch[0]; let n = ch[1]; let tw = cw * n;
    let reach = 34.0;                                       // room for the handle and padlock
    let ld = if dp - reach < 500.0 { dp - reach } else { 500.0 };
    let back = dp / 2.0; let face = back - ld;              // the front of the body
    let feet = dice(seed, 3) < 0.4;
    let base = if feet { 150.0 } else { 100.0 };
    let slope = dice(seed, 4) < 0.5 && h >= base + 1680.0 + 120.0;
    let top = if h >= base + 1850.0 { base + 1800.0 } else if slope { h - 120.0 } else { h };
    if top > h { top = h; }
    let m = model();
    if feet {
        for i in 0..(n + 1) {
            let x = -tw / 2.0 + i * cw; if i == 0 { x += 20.0; } if i == n { x -= 20.0; }
            for y in [face + 30.0, back - 30.0] {
                m.add(d::bx(`leg${i}_${y}`, body, [x - 18.0, y - 18.0, 12.0], [x + 18.0, y + 18.0, base + 2.0], 3.0));
                m.add(rod(`foot${i}_${y}`, d::rubber(), [x, y, 0.0], [x, y, 14.0], 20.0));
            }
        }
        m.add(d::bx("rail", body, [-tw / 2.0 + 4.0, face + 14.0, base - 45.0], [tw / 2.0 - 4.0, face + 30.0, base + 2.0], 2.0));
    } else {
        m.add(d::bx("plinth", d::black(), [-tw / 2.0 + 8.0, face + 30.0, 0.0], [tw / 2.0 - 8.0, back - 4.0, base + 2.0], 3.0));
    }
    m.add(d::bx("carcass", body, [-tw / 2.0, face, base], [tw / 2.0, back, top], 4.0));
    if slope {
        let rise = if h - top < 0.34 * ld { h - top } else { 0.34 * ld };
        m.add(d::prism_x("slope", body, [[face - 2.0, top - 3.0], [back, top - 3.0], [back, top + rise], [back - 25.0, top + rise], [face - 2.0, top + 6.0]], -tw / 2.0 - 1.0, tw / 2.0 + 1.0));
    }
    let hinge_left = dice(seed, 5) < 0.6;
    let lock = d::which(seed, 6, 3);                        // 0 swing handle, 1 hasp with padlock, 2 both kinds mixed
    let pattern = d::which(seed, 7, 3);                     // short slots in a column, two columns, long slots low and high
    for i in 0..n {
        let x0 = -tw / 2.0 + i * cw + 12.0; let x1 = x0 + cw - 24.0;
        let z0 = base + 22.0; let z1 = top - 22.0; let xm = (x0 + x1) / 2.0;
        m.add(d::bx(`recess${i}`, d::dark(), [x0 - 3.5, face - 1.5, z0 - 3.5], [x1 + 3.5, face + 3.0, z1 + 3.5], 0.0));
        let leaf = d::bx(`door${i}`, door, [x0, face - 12.0, z0], [x1, face - 4.0, z1], 2.5);
        let slots = [];
        let groups = [[z1 - 230.0, 5], [z0 + 90.0, if pattern == 2 { 5 } else { 3 }]];
        for g in groups {
            for k in 0..g[1] {
                let z = g[0] + k * 26.0;
                if pattern == 1 {
                    for sx in [-1.0, 1.0] { slots.push(d::bx("slot", door, [xm + sx * 0.04 * cw + (sx - 1.0) * 0.12 * cw, face - 30.0, z], [xm + sx * 0.04 * cw + (sx + 1.0) * 0.12 * cw, face + 6.0, z + 9.0], 0.0)); }
                } else {
                    let half = if pattern == 2 { 0.33 * cw } else { 0.22 * cw };
                    slots.push(d::bx("slot", door, [xm - half, face - 30.0, z], [xm + half, face + 6.0, z + 9.0], 0.0));
                }
            }
        }
        m.add(cut(leaf, slots));
        // a stiffening swage down the middle of the door
        m.add(d::bx(`swage${i}`, door, [xm - 0.2 * cw, face - 14.0, z0 + 260.0], [xm + 0.2 * cw, face - 10.0, z1 - 420.0], 1.5));
        let hx = if hinge_left { x0 + 1.0 } else { x1 - 1.0 };
        for z in [z0 + 140.0, z1 - 220.0] {
            m.add(rod(`hinge${i}_${z}`, steel, [hx, face - 12.0, z], [hx, face - 12.0, z + 80.0], 6.0));
            m.add(rod(`pin${i}_${z}`, d::black(), [hx, face - 12.0, z + 79.0], [hx, face - 12.0, z + 85.0], 3.5));
        }
        let lx = if hinge_left { x1 - 38.0 } else { x0 + 38.0 };
        let lz = base + 0.56 * (top - base);
        let hasp = lock == 1 || (lock == 2 && dice(seed, 40 + i) < 0.5);
        if hasp {
            m.add(d::bx(`hasp${i}`, steel, [lx - 17.0, face - 15.0, lz - 8.0], [lx + 17.0, face - 11.0, lz + 30.0], 1.5));
            m.add(d::bx(`staple${i}`, steel, [lx - 4.0, face - 24.0, lz - 3.0], [lx + 4.0, face - 13.0, lz + 8.0], 1.5));
            if dice(seed, 50 + i) < 0.8 { m.add(d::padlock(`lock${i}`, lx, face - 12.0, lz + 3.0)); }
        } else {
            m.add(d::bx(`plate${i}`, steel, [lx - 17.0, face - 17.0, lz - 55.0], [lx + 17.0, face - 11.0, lz + 55.0], 0.0));
            m.add(rod(`boss${i}`, d::black(), [lx, face - 24.0, lz + 20.0], [lx, face - 15.0, lz + 20.0], 13.0));
            m.add(d::bx(`grip${i}`, d::black(), [lx - 8.0, face - 32.0, lz - 45.0], [lx + 8.0, face - 22.0, lz + 30.0], 4.0));
            m.add(rod(`key${i}`, d::chrome(), [lx, face - 20.0, lz - 40.0], [lx, face - 13.0, lz - 40.0], 6.0));
        }
        // the number plate
        let nz = z1 - 290.0;
        m.add(d::bx(`tag${i}`, d::white(), [xm - 34.0, face - 14.0, nz], [xm + 34.0, face - 11.0, nz + 34.0], 1.0));
        for k in 0..(i + 1) { m.add(d::bx(`digit${i}_${k}`, d::black(), [xm - (i + 1) * 5.0 + k * 10.0 + 2.0, face - 15.0, nz + 8.0], [xm - (i + 1) * 5.0 + k * 10.0 + 8.0, face - 13.0, nz + 26.0], 0.0)); }
    }
    if dice(seed, 8) < 0.45 {
        let i = d::which(seed, 9, n); let xm = -tw / 2.0 + (i + 0.5) * cw;
        m.add(d::warning("sign", xm, face - 14.0, base + 0.42 * (top - base), 110.0));
    }
    m
}
