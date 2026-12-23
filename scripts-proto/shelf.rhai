// PROTOTYPE dressing: steel shelving with slotted uprights, filled by seed.
import "_dress" as d;
fn help() {
    #{ makes: "PROTOTYPE: steel shelving filled with crates, cans, boxes, cloths and a toolbox",
       fits: #{ kind: "shelf", min: [800, 350, 1600], max: [2000, 700, 2500], clear: 700, styles: ["industrial"], ports: [] },
       fields: #{ box: "[width, depth, height]", style: "industrial", seed: "another number, another load" },
       example: #{ box: [1200, 500, 2000], seed: 6 } }
}
// each thing stands on z with its left side at x, its front at y; returns the width it took
fn tote(t, x, y, z, w, dp, h, paint, lid) {
    let o = |i| [[x + i, y + i], [x + w - i, y + i], [x + w - i, y + dp - i], [x + i, y + dp - i]];
    let mx = x + w / 2.0; let my = y + dp / 2.0;
    let ring = |i| { let pts = []; for p in round_rect_pts(w - 2.0 * i, dp - 2.0 * i) { pts.push([p[0] + mx, p[1] + my]); } pts };
    this.add(loft(`${t}_tub`, paint, [[ring.call(14.0), z], [ring.call(2.0), z + h - 16.0], [ring.call(0.0), z + h - 14.0], [ring.call(0.0), z + h], [ring.call(9.0), z + h], [ring.call(14.0), z + h - 30.0]]));
    this.add(d::bx(`${t}_fill`, d::dark(), [x + 14.0, y + 14.0, z + h - 40.0], [x + w - 14.0, y + dp - 14.0, z + h - 29.0], 0.0));
    if lid { this.add(d::bx(`${t}_lid`, paint, [x - 6.0, y - 6.0, z + h - 6.0], [x + w + 6.0, y + dp + 6.0, z + h + 16.0], 0.0)); }
    this.add(d::bx(`${t}_card`, d::white(), [mx - 45.0, y - 1.0, z + 0.3 * h], [mx + 45.0, y + 12.0, z + 0.3 * h + 40.0], 0.0));
}
fn round_rect_pts(w, h) {
    let r = 18.0; let out = [];
    for c in [[w / 2.0 - r, -h / 2.0 + r, -90.0], [w / 2.0 - r, h / 2.0 - r, 0.0], [-w / 2.0 + r, h / 2.0 - r, 90.0], [-w / 2.0 + r, -h / 2.0 + r, 180.0]] {
        for k in 0..4 { let a = (c[2] + 30.0 * k) * PI() / 180.0; out.push([c[0] + r * a.cos(), c[1] + r * a.sin()]); }
    }
    out
}
fn carton(t, x, y, z, w, dp, h) {
    let card = mat("M_Shelf_Cardboard", [0.36, 0.22, 0.1], 0.0, 0.85, "cardboard");
    this.add(d::bx(`${t}_box`, card, [x, y, z], [x + w, y + dp, z + h], 4.0));
    this.add(d::bx(`${t}_tape`, mat("M_Shelf_Tape", [0.2, 0.11, 0.04], 0.0, 0.3, "print"), [x + w / 2.0 - 25.0, y - 1.0, z + h - 70.0], [x + w / 2.0 + 25.0, y + dp + 1.0, z + h + 1.0], 0.0));
    this.add(d::bx(`${t}_label`, d::white(), [x + 25.0, y - 2.0, z + 0.2 * h], [x + 25.0 + 0.4 * w, y + 3.0, z + 0.2 * h + 0.28 * h], 0.0));
}
fn can(t, cx, cy, z, r, h, label) {
    this.add(lathe(`${t}_tin`, d::zinc(), [cx, cy, z], [0.0, 0.0, 1.0], [[0.0, 0.0], [r, 0.0], [r, h], [r - 8.0, h - 5.0], [0.0, h - 5.0]]));
    this.add(lathe(`${t}_label`, label, [cx, cy, z + 0.16 * h], [0.0, 0.0, 1.0], [[r - 4.0, 0.0], [r - 1.0, 0.0], [r - 1.0, 0.64 * h], [r - 4.0, 0.64 * h]]));
}
fn cloths(t, x, y, z, w, dp, seed, k) {
    let cols = [mat("M_Shelf_Cloth_Blue", [0.05, 0.13, 0.3], 0.0, 0.95, "cloth"), mat("M_Shelf_Cloth_Grey", [0.3, 0.3, 0.28], 0.0, 0.95, "cloth"), mat("M_Shelf_Cloth_Rag", [0.55, 0.36, 0.2], 0.0, 0.95, "cloth")];
    let n = 3 + d::which(seed, k, 3); let at = z;
    for i in 0..n {
        let jx = 16.0 * dice(seed, k + 10 + i); let jy = 14.0 * dice(seed, k + 20 + i);
        this.add(slab(`${t}_fold${i}`, cols[(d::which(seed, k + 1, 3) + (i / 2).to_int()) % 3], w - 16.0, dp - 14.0, 35.0, 22.0, 0.0).moved([x + jx + w / 2.0 - 8.0, y + jy + dp / 2.0 - 7.0, at - 1.0]));
        at += 32.0;
    }
}
fn toolbox(t, x, y, z, paint) {
    let w = 440.0; let dp = 200.0; let mx = x + w / 2.0; let my = y + dp / 2.0;
    this.add(d::bx(`${t}_body`, paint, [x, y, z], [x + w, y + dp, z + 135.0], 10.0));
    this.add(d::prism_x(`${t}_lid`, paint, [[y - 3.0, z + 137.0], [y + dp + 3.0, z + 137.0], [y + dp - 30.0, z + 195.0], [y + 30.0, z + 195.0]], x - 3.0, x + w + 3.0));
    this.add(tube(`${t}_handle`, d::black(), [[mx - 95.0, my, z + 190.0], [mx - 80.0, my, z + 228.0], [mx + 80.0, my, z + 228.0], [mx + 95.0, my, z + 190.0]], 10.0));
    for sx in [-120.0, 120.0] { this.add(d::bx(`${t}_latch${sx}`, d::chrome(), [mx + sx - 18.0, y - 9.0, z + 100.0], [mx + sx + 18.0, y + 3.0, z + 150.0], 3.0)); }
}
fn coil(t, cx, cy, z, r) {
    let orange = mat("M_Shelf_Cable_Orange", [0.75, 0.2, 0.01], 0.0, 0.45, "rubber");
    for i in 0..3 {
        let pts = []; let rr = r - 4.0 * (i % 2);
        for k in 0..12 { let a = 2.0 * PI() * k / 12.0; pts.push([cx + rr * a.cos() + 4.0 * i - 4.0, cy + rr * a.sin(), z + 12.0 + 20.0 * i]); }
        this.add(loop_tube(`${t}_turn${i}`, orange, pts, 12.0));
    }
}
fn make(s) {
    let w = num(s.box[0]); let dp = num(s.box[1]); let h = num(s.box[2]);
    let seed = if s.contains("seed") && s.seed != () { num(s.seed) } else { 1.0 };
    let pi = d::which(seed, 1, 3);
    let post = mat(`M_Shelf_Post_${pi}`, [[0.035, 0.1, 0.27], [0.2, 0.22, 0.23], [0.035, 0.1, 0.27]][pi], 0.35, 0.42, "galvanized");
    let deck = mat(`M_Shelf_Deck_${pi}`, [[0.75, 0.22, 0.01], [0.36, 0.38, 0.4], [0.4, 0.42, 0.43]][pi], 0.4, 0.45, "galvanized");
    let tw = (if w < 1900.0 { w } else { 1900.0 }) - 8.0;
    let sd = if dp - 14.0 < 600.0 { dp - 14.0 } else { 600.0 };
    let back = dp / 2.0 - 5.0; let front = back - sd;
    let th = d::pick(seed, 2, [1800.0, 2000.0, 2000.0, 2400.0]); if th > h - 6.0 { th = h - 6.0; }
    let m = model();
    let xl = -tw / 2.0; let xr = tw / 2.0;
    for x in [xl + 20.0, xr - 20.0] {
        for y in [front + 20.0, back - 20.0] {
            m.add(d::bx(`upright${x}_${y}`, post, [x - 20.0, y - 20.0, 4.0], [x + 20.0, y + 20.0, th], 0.0));
            m.add(d::bx(`foot${x}_${y}`, d::black(), [x - 24.0, y - 24.0, 0.0], [x + 24.0, y + 24.0, 7.0], 0.0));
            m.add(d::bx(`cap${x}_${y}`, d::black(), [x - 21.0, y - 21.0, th - 2.0], [x + 21.0, y + 21.0, th + 6.0], 2.0));
        }
        let z = 60.0; let k = 0;
        while z < th - 60.0 {
            m.add(d::bx(`slot${x}_${k}`, d::dark(), [x - 6.0, front - 0.8, z], [x + 6.0, front + 2.0, z + 40.0], 0.0));
            z += 200.0; k += 1;
        }
        m.add(d::bx(`tie${x}`, post, [x - 4.0, front + 30.0, th - 90.0], [x + 4.0, back - 30.0, th - 60.0], 0.0));
    }
    // cross brace at the back
    for k in [0, 1] {
        let za = if k == 0 { 250.0 } else { th - 250.0 }; let zb = if k == 0 { th - 250.0 } else { 250.0 };
        m.add(rod(`brace${k}`, d::zinc(), [xl + 25.0, back - 8.0 - 7.0 * k, za], [xr - 25.0, back - 8.0 - 7.0 * k, zb], 4.0));
    }
    let n = if th >= 1900.0 && dice(seed, 3) < 0.6 { 5 } else { 4 };
    let z0 = 130.0; let zt = th - 80.0; if zt > h - 250.0 { zt = h - 250.0; }
    let gap = (zt - z0) / (n - 1);
    for i in 0..n {
        let z = z0 + i * gap;
        m.add(d::bx(`deck${i}`, deck, [xl + 38.0, front + 6.0, z - 14.0], [xr - 38.0, back - 6.0, z], 0.0));
        for y in [front + 2.0, back - 26.0] { m.add(d::bx(`beam${i}_${y}`, deck, [xl + 36.0, y, z - 44.0], [xr - 36.0, y + 24.0, z + 2.0], 0.0)); }
    }
    // the load
    let tpi = d::which(seed, 4, 3);
    let totes = mat(`M_Shelf_Tote_${tpi}`, [[0.025, 0.14, 0.36], [0.45, 0.45, 0.42], [0.04, 0.2, 0.1]][tpi], 0.0, 0.45, "plastic");
    let totes2 = mat("M_Shelf_Tote_Red", [0.45, 0.035, 0.02], 0.0, 0.42, "plastic");
    let boxpaint = d::red();
    let labels = [mat("M_Shelf_Label_Blue", [0.02, 0.09, 0.35], 0.0, 0.5, "print"), d::yellow(), d::white(), mat("M_Shelf_Label_Green", [0.03, 0.22, 0.07], 0.0, 0.5, "print")];
    let tool_at = d::which(seed, 5, n - 1);
    let fy = front + 34.0; let room = back - 36.0 - fy;
    for i in 0..n {
        let z = z0 + i * gap;
        let head = if i < n - 1 { gap - 60.0 } else { h - z - 6.0 };
        if head > 420.0 { head = 420.0; }
        if head < 120.0 { continue; }
        let x = xl + 55.0 + 60.0 * dice(seed, 100 * i + 7); let k = 0;
        if i == tool_at && head >= 250.0 && room >= 220.0 { m.toolbox(`toolbox`, x, fy + 10.0, z - 0.5, boxpaint); x += 490.0; }
        while x < xr - 190.0 && k < 5 {
            let key = 100 * i + 10 * k + 11;
            let kind = d::which(seed, key, 12);
            if kind == 10 && i != 0 { kind = 3; }
            let t = `s${i}_${k}`;
            let left = xr - 50.0 - x; let used = 0.0;
            let tdp = if room < 420.0 { room } else { 420.0 };
            if kind <= 2 || kind == 7 {
                let cw = d::pick(seed, key + 1, [240.0, 300.0, 400.0]); if cw > left - 8.0 { cw = left - 8.0; }
                let ch = d::pick(seed, key + 2, [150.0, 210.0, 270.0]); if ch > head - 20.0 { ch = head - 20.0; }
                if cw >= 180.0 { m.tote(t, x, fy, z - 0.5, cw, tdp, ch, if dice(seed, key + 3) < 0.22 { totes2 } else { totes }, dice(seed, key + 5) < 0.6); used = cw; }
            } else if kind <= 4 || kind == 6 {
                let cw = 220.0 + 180.0 * dice(seed, key + 1); if cw > left { cw = left; }
                let ch = 140.0 + 170.0 * dice(seed, key + 2); if ch > head { ch = head; }
                if cw >= 180.0 { m.carton(t, x, fy + 40.0 * dice(seed, key + 3), z - 0.5, cw, tdp - 50.0, ch); used = cw; }
            } else if kind <= 5 {
                let r = d::pick(seed, key + 1, [55.0, 72.0, 90.0]); let ch = 2.3 * r; if ch > head { ch = head; }
                let cnt = 1 + d::which(seed, key + 2, 2);
                let lab = d::pick(seed, key + 3, labels);
                for j in 0..cnt {
                    if used + 2.0 * r <= left {
                        m.can(`${t}_${j}`, x + used + r, fy + r + 50.0 * dice(seed, key + 4 + j), z - 0.5, r, ch, lab);
                        if j == 0 && dice(seed, key + 8) < 0.4 && 2.0 * ch <= head && room >= 2.0 * r { m.can(`${t}_top`, x + r, fy + r + 50.0 * dice(seed, key + 4), z + ch - 1.5, r, ch, lab); }
                        used += 2.0 * r + 8.0;
                    }
                }
            } else if kind <= 9 {
                let cw = 260.0; if cw <= left { m.cloths(t, x, fy + 10.0, z - 0.5, cw, if room > 320.0 { 300.0 } else { room - 20.0 }, seed, key + 1); used = cw + 10.0; }
            } else if kind == 10 {
                let r = 130.0; if 2.0 * r + 20.0 <= left && 2.0 * r + 20.0 <= room { m.coil(t, x + r + 10.0, fy + r + 8.0, z - 0.5, r); used = 2.0 * r + 24.0; }
            } else { used = 110.0; }
            x += used + 25.0 + 45.0 * dice(seed, key + 9); k += 1;
        }
    }
    m
}
