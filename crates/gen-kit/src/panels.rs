//! Flat sub-assemblies: keyboard, gauges, display, controls, sockets, circuit board.
use crate::kit::*;
use crate::{cells, Ask};
use shape::*;
use std::f64::consts::{PI, TAU};

/// A frame lying flat at x, y, turned by g.
fn flat(x: f64, y: f64, z: f64, g: f64) -> Xf { Xf { x: [g.cos(), g.sin(), 0.0], y: [-g.sin(), g.cos(), 0.0], z: UP, t: [x, y, z] } }
const CORNERS: [[f64; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];

pub fn keyboard(k: &mut Kit, a: &mut Ask) {
    let (w, h, t) = (a.w, a.h, a.high);
    let g = 0.045 * a.m;
    let top = 0.13 * h;
    k.slab(BODY, "tray", [0.0, 0.0], [w, h], [0.0, 0.4 * t], 0.06 * a.m);
    k.frame(BODY, "rim", [0.0, 0.0], [w, h], [0.35 * t, 0.68 * t], g, 0.06 * a.m);
    let (aw, ah) = (w - 2.6 * g, h - 2.6 * g - top);
    let y0 = -h / 2.0 + 1.3 * g;
    k.slab(DARK, "deck", [0.0, y0 + ah / 2.0], [w - 2.0 * g, ah + 0.4 * g], [0.35 * t, 0.46 * t], 0.0);
    let ry = h / 2.0 - g - top / 2.0;
    k.slab(METAL, "strip", [0.0, ry], [w - 2.0 * g, top], [0.35 * t, 0.6 * t], 0.1 * top);
    for i in 0..3 { k.lamp([w / 2.0 - g - top * (0.7 + 0.9 * i as f64), ry, 0.59 * t], (0.24 * top).min(0.4 * t)); }
    let badge = (2.2 * top).min(0.3 * w);
    k.slab(ACCENT, "badge", [-w / 2.0 + g + 0.4 * top + badge / 2.0, ry], [badge, 0.42 * top], [0.55 * t, 0.66 * t], 0.1 * top);
    let rows = a.count.unwrap_or(((ah / (w / 13.0)).round() as usize).clamp(3, 6));
    let py = ah / rows as f64;
    let cols = (aw / py).round().clamp(5.0, 18.0);
    let px = aw / cols;
    for r in 0..rows {
        // widths in keys; the last row has the space bar, the rows between are staggered
        let ws: Vec<f64> = if r == rows - 1 && rows > 1 {
            let s = (0.46 * cols).round();
            let n = (((cols - s) / 2.5).floor() as usize).max(1);
            let q = (cols - s) / 2.0 / n as f64;
            [vec![q; n], vec![s], vec![q; n]].concat()
        } else if r == 0 { vec![1.0; cols as usize] } else {
            let f = 1.0 + [0.0, 0.5, 0.75, 1.25][r.min(3)];
            let n = (cols - f - 1.0).floor();
            [vec![f], vec![1.0; n as usize], vec![cols - f - n]].concat()
        };
        let y = y0 + ah - (r as f64 + 0.5) * py;
        let mut x = -aw / 2.0;
        let last = ws.len() - 1;
        for (i, q) in ws.iter().enumerate() {
            let (kw, cx) = (q * px, x + q * px / 2.0);
            let space = r == rows - 1 && *q > 1.9;
            let role = if (r == 0 && i == 0) || (r == rows / 2 && i == last) { ACCENT } else if *q > 1.01 && !space { DARK } else { BODY };
            k.taper(role, "key", [cx, y], [0.9 * kw, 0.88 * py], [0.44 * t, 0.97 * t], 0.74);
            let s = 0.16 * px.min(py);
            if space { k.slab(LIGHT, "legend", [cx, y], [0.3 * kw, 0.5 * s], [0.95 * t, t], 0.0); } else { k.slab(LIGHT, "legend", [cx - 0.1 * px, y + 0.1 * py], [s * a.dice.between(0.7, 1.3), s], [0.95 * t, t], 0.0); }
            x += kw;
        }
    }
}

fn dial(k: &mut Kit, [x, y]: [f64; 2], z: f64, r: f64, up: f64, v: f64) {
    let at = [x, y, z];
    k.disc(DARK, "face", at, UP, 0.88 * r, [-0.1 * up, 0.3 * up]);
    k.ring(METAL, "bezel", at, UP, [0.84 * r, r], [-0.1 * up, up]);
    let ang = |q: f64| (225.0 - 270.0 * q).to_radians();
    for i in 0..=12 {
        let (g, big) = (ang(i as f64 / 12.0), i % 3 == 0);
        let l = if big { 0.17 } else { 0.1 } * r;
        let q = 0.78 * r - l / 2.0;
        k.slab_on(if i >= 10 { ACCENT } else { LIGHT }, "tick", &flat(x + q * g.cos(), y + q * g.sin(), z, g), [l, if big { 0.055 } else { 0.035 } * r], [0.2 * up, 0.38 * up], 0.0);
    }
    let (l, a, b) = (0.7 * r, 0.055 * r, 0.015 * r);
    let o = vec![[-0.2 * l, -a], [l, -b], [l, b], [-0.2 * l, a]];
    k.add(ACCENT, "needle", Part::loft("", FITTING, &[(o.clone(), 0.42 * up), (o, 0.54 * up)]), &flat(x, y, z, ang(v)));
    k.disc(METAL, "cap", at, UP, 0.13 * r, [0.2 * up, 0.72 * up]);
    k.slab(LIGHT, "readout", [x, y - 0.5 * r], [0.36 * r, 0.14 * r], [z + 0.2 * up, z + 0.38 * up], 0.0);
}
pub fn gauges(k: &mut Kit, a: &mut Ask) {
    let (w, h, t) = (a.w, a.h, a.high);
    let e = 0.05 * a.m;
    let n = a.count.unwrap_or(((w.max(h) / a.m).round() as usize).max(1));
    let (at, s) = cells(w - 2.0 * e, h - 2.0 * e, n);
    k.slab(BODY, "plate", [0.0, 0.0], [w, h], [0.0, 0.35 * t], 0.1 * a.m);
    for q in at { let v = a.dice.between(0.12, 0.8); dial(k, q, 0.35 * t, 0.46 * s, 0.65 * t, v); }
    k.screws([w - 2.6 * e, h - 2.6 * e], 0.35 * t, 0.5 * e);
}

pub fn display(k: &mut Kit, a: &mut Ask) {
    let (w, h, t) = (a.w, a.h, a.high);
    let rim = 0.065 * a.m;
    let chin = 0.12 * h.min(w);
    let (gw, gh, gy) = (w - 2.0 * rim, h - chin - 2.0 * rim, chin / 2.0);
    let cy = -(h - chin) / 2.0;
    k.slab(BODY, "back", [0.0, 0.0], [w, h], [0.0, 0.5 * t], 0.06 * a.m);
    k.frame(BODY, "bezel", [0.0, gy], [w, h - chin], [0.45 * t, t], rim, 0.06 * a.m);
    k.slab(BODY, "chin", [0.0, cy], [0.94 * w, 0.82 * chin], [0.45 * t, 0.8 * t], 0.2 * chin);
    for i in 0..4 { k.taper(DARK, "button", [-0.4 * w + chin * (0.3 + 0.75 * i as f64), cy], [0.55 * chin, 0.34 * chin], [0.75 * t, 0.96 * t], 0.8); }
    k.lamp([0.4 * w, cy, 0.79 * t], 0.17 * chin);
    k.slab(SCREEN, "glass", [0.0, gy], [gw, gh], [0.45 * t, 0.62 * t], 0.0);
    let z = [0.6 * t, 0.62 * t + (0.05 * t).max(0.15)];
    let (pw, ph) = (0.9 * gw, 0.86 * gh);
    let s = gw.min(gh);
    let line = |k: &mut Kit, role, what, x: f64, y: f64, lw: f64, lh: f64| k.slab(role, what, [x, gy + y], [lw, lh], z, 0.0);
    match a.style {
        "text" => {
            let n = ((ph / (0.1 * s)).round() as usize).clamp(4, 14);
            let p = ph / n as f64;
            for i in 0..n {
                let y = ph / 2.0 - (i as f64 + 0.5) * p;
                let mut x = -pw / 2.0;
                let end = a.dice.between(0.35, 1.0) * pw - pw / 2.0;
                while x < end {
                    let l = (a.dice.between(0.6, 2.6) * p).min(pw / 2.0 - x);
                    if l > 0.3 * p { line(k, if i == 0 { ACCENT } else { LIGHT }, "word", x + l / 2.0, y, l, 0.42 * p); }
                    x += l + 0.5 * p;
                }
            }
        }
        "bars" => {
            let n = ((pw / (0.09 * s)).round() as usize).clamp(5, 24);
            let p = pw / n as f64;
            line(k, METAL, "axis", 0.0, -ph / 2.0 + 0.01 * s, pw, 0.02 * s);
            for i in 0..n {
                let q = (0.35 + 0.3 * (i as f64 * 0.7).sin() + a.dice.between(-0.1, 0.3)).clamp(0.08, 0.95) * ph;
                line(k, if q > 0.75 * ph { ACCENT } else { LIGHT }, "bar", (i as f64 + 0.5) * p - pw / 2.0, -ph / 2.0 + 0.03 * s + q / 2.0, 0.6 * p, q);
            }
        }
        "radar" => {
            let r = 0.45 * s;
            for q in [0.36, 0.68, 1.0] { k.ring(LIGHT, "range", [0.0, gy, 0.0], UP, [q * r - 0.018 * s, q * r], z); }
            line(k, LIGHT, "cross", 0.0, 0.0, 2.0 * r, 0.01 * s);
            line(k, LIGHT, "cross", 0.0, 0.0, 0.01 * s, 2.0 * r);
            for _ in 0..5 { let (g, q) = (a.dice.next() * TAU, a.dice.between(0.2, 0.9) * r); k.disc(ACCENT, "blip", [q * g.cos(), gy + q * g.sin(), 0.0], UP, 0.03 * s, [z[0], z[1] + 0.02 * t]); }
            if pw > 2.8 * r { for i in 0..6 { let l = a.dice.between(0.4, 1.0) * (pw / 2.0 - 1.15 * r); for x in [-1.0, 1.0] { line(k, LIGHT, "word", x * (pw / 2.0 - l / 2.0), (i as f64 - 2.5) * 0.12 * s, l, 0.04 * s); } } }
        }
        _ => {
            for i in 0..5 { line(k, METAL, "grid", 0.0, (i as f64 / 4.0 - 0.5) * ph, pw, 0.006 * s); }
            let (f, c) = (a.dice.between(2.0, 3.6), a.dice.between(0.0, TAU));
            let path: Vec<V3> = (0..=90).map(|i| {
                let q = i as f64 / 90.0;
                let env = 0.25 + 0.75 * (PI * q).sin();
                [(q - 0.5) * pw, gy + 0.36 * ph * env * (0.75 * (f * TAU * q + c).sin() + 0.25 * (2.7 * f * TAU * q).sin()), z[1] - 0.1]
            }).collect();
            k.bar(LIGHT, "trace", &path, 0.012 * s, 0.0);
        }
    }
}

pub const ROWS: [&str; 5] = ["knobs", "switches", "buttons", "sliders", "lamps"];
pub fn controls(k: &mut Kit, a: &mut Ask) {
    let (w, h, t) = (a.w, a.h, a.high);
    let e = 0.05 * a.m;
    let kinds: Vec<String> = if !a.rows.is_empty() { a.rows.to_vec() } else {
        let n = ((h / (w / 5.0).min(a.m / 2.0)).round() as usize).clamp(1, 5);
        let all = ["lamps", "knobs", "switches", "buttons", "sliders"];
        (0..n).map(|i| all[(i + (n == 1) as usize) % 5].to_string()).collect()
    };
    // a row of lamps needs less height than a row of sliders
    let share: Vec<f64> = kinds.iter().map(|x| match x.as_str() { "lamps" => 0.6, "buttons" => 0.85, "sliders" => 1.35, _ => 1.0 }).collect();
    let (iw, ih, sum) = (w - 2.0 * e, h - 2.0 * e, share.iter().sum::<f64>());
    let p = 0.28 * t;
    k.slab(BODY, "plate", [0.0, 0.0], [w, h], [0.0, p], 0.07 * a.m);
    k.screws([w - 1.5 * e, h - 1.5 * e], p, 0.35 * e);
    let up = t - p;
    let mut y = ih / 2.0;
    for (r, kind) in kinds.iter().enumerate() {
        let rh = ih * share[r] / sum;
        let cy = y - rh / 2.0;
        if r > 0 { k.slab(DARK, "line", [0.0, y], [0.94 * iw, 0.02 * a.m], [0.9 * p, p + 0.04 * t], 0.0); }
        y -= rh;
        let wide = match kind.as_str() { "lamps" => 1.2, "buttons" => 1.25, "sliders" => 0.55, "switches" => 0.85, _ => 1.05 };
        let c = a.count.unwrap_or(((iw / (wide * rh)).round() as usize).clamp(1, 24));
        let cw = iw / c as f64;
        let s = cw.min(rh);
        for i in 0..c {
            let x = (i as f64 + 0.5 - c as f64 / 2.0) * cw;
            let at = [x, cy + 0.05 * rh, p];
            if kind != "sliders" { k.slab(METAL, "label", [x, cy - 0.41 * rh], [0.45 * s, 0.05 * rh], [0.9 * p, p + 0.05 * t], 0.0); }
            match kind.as_str() {
                "knobs" => {
                    let v = a.dice.between(0.1, 0.9);
                    let ang = |q: f64| (225.0 - 270.0 * q).to_radians();
                    for j in 0..=8 { let q = j as f64 / 8.0; let g = ang(q); k.slab_on(if q <= v { LIGHT } else { DARK }, "tick", &flat(x + 0.4 * s * g.cos(), at[1] + 0.4 * s * g.sin(), 0.0, g), [0.07 * s, 0.03 * s], [0.9 * p, p + 0.06 * t], 0.0); }
                    k.disc(DARK, "skirt", at, UP, 0.33 * s, [-0.1 * p, 0.22 * up]);
                    k.gear(METAL, "knob", at, UP, &[(0.0, 0.1 * up), (0.27 * s, 0.1 * up), (0.25 * s, 0.86 * up), (0.21 * s, 0.94 * up), (0.0, 0.94 * up)], 20, 0.02 * s, 0.23 * s);
                    let g = ang(v);
                    k.slab_on(ACCENT, "pointer", &flat(x + 0.12 * s * g.cos(), at[1] + 0.12 * s * g.sin(), p, g), [0.17 * s, 0.045 * s], [0.9 * up, up], 0.0);
                }
                "switches" => {
                    let on = a.dice.next() > 0.45;
                    k.turned(METAL, "nut", at, UP, &[(0.24 * s, -0.1 * p), (0.24 * s, 0.14 * up), (0.2 * s, 0.2 * up)], 6);
                    k.turned(DARK, "boot", at, UP, &[(0.15 * s, 0.1 * up), (0.15 * s, 0.28 * up), (0.08 * s, 0.4 * up)], 20);
                    let rt = (0.085 * s).min(0.12 * up);
                    let lean = (0.2 * s).min(0.45 * up) * if on { 1.0 } else { -1.0 };
                    let tip = [x, at[1] + lean, p + up - 1.1 * rt];
                    k.rod(METAL, "lever", [x, at[1], p + 0.2 * up], tip, 0.7 * rt);
                    k.ball(ACCENT, "tip", tip, rt);
                    k.disc(if on { LIGHT } else { DARK }, "state", [x + 0.34 * s, at[1], p], UP, 0.05 * s, [-0.1 * p, 0.1 * up]);
                }
                "buttons" => {
                    let q = [0.72 * cw.min(1.5 * s), 0.62 * rh.min(1.5 * s)];
                    k.frame(METAL, "surround", [x, at[1]], q, [0.9 * p, p + 0.42 * up], 0.1 * s, 0.1 * s);
                    let on = a.dice.next();
                    k.taper(if on > 0.6 { LIGHT } else if on > 0.4 { ACCENT } else { DARK }, "button", [x, at[1]], [q[0] - 0.21 * s, q[1] - 0.21 * s], [0.9 * p, p + up], 0.86);
                }
                "sliders" => {
                    let l = 0.8 * rh;
                    k.slab(DARK, "slot", [x, cy], [0.14 * s, l], [0.8 * p, p + 0.04 * up], 0.06 * s);
                    for j in 0..=6 { for q in [-1.0, 1.0] { k.slab(METAL, "mark", [x + q * 0.22 * s, cy + (j as f64 / 6.0 - 0.5) * 0.92 * l], [if j % 3 == 0 { 0.14 } else { 0.08 } * s, 0.02 * s], [0.9 * p, p + 0.05 * t], 0.0); } }
                    let v = (a.dice.next() - 0.5) * 0.7 * l;
                    k.slab(METAL, "stem", [x, cy + v], [0.1 * s, 0.14 * s], [0.9 * p, p + 0.4 * up], 0.0);
                    k.taper(ACCENT, "cap", [x, cy + v], [0.46 * s, 0.24 * s], [p + 0.3 * up, p + 0.95 * up], 0.75);
                    k.slab(LIGHT, "cue", [x, cy + v], [0.3 * s, 0.03 * s], [p + 0.9 * up, p + up], 0.0);
                }
                _ => k.lamp([x, cy + 0.04 * rh, p], (0.3 * s).min(1.2 * up)),
            }
        }
    }
}

pub fn sockets(k: &mut Kit, a: &mut Ask) {
    let (w, h, t) = (a.w, a.h, a.high);
    let n = a.count.unwrap_or(((w.max(h) / a.m).round() as usize).max(1));
    let (at, c) = cells(0.95 * w, 0.95 * h, n);
    let p = 0.2 * t;
    let up = t - p;
    k.slab(BODY, "plate", [0.0, 0.0], [w, h], [0.0, p], 0.1 * a.m);
    for (i, [x, y]) in at.into_iter().enumerate() {
        let q = [x, y, p];
        k.slab(METAL, "flange", [x, y], [0.84 * c, 0.84 * c], [0.9 * p, 1.6 * p], 0.16 * c);
        for [sx, sy] in CORNERS { k.screw([x + sx * 0.3 * c, y + sy * 0.3 * c, 1.6 * p], UP, 0.045 * c); }
        k.gear(METAL, "shell", q, UP, &[(0.25 * c, 0.0), (0.34 * c, 0.0), (0.34 * c, 0.6 * up), (0.31 * c, 0.64 * up), (0.31 * c, up), (0.25 * c, up), (0.25 * c, 0.0)], 22, 0.018 * c, 0.33 * c);
        let z = 0.5 * up;
        k.disc(DARK, "insert", q, UP, 0.255 * c, [0.0, z]);
        k.ring(LIGHT, "ring", q, UP, [0.335 * c, 0.385 * c], [0.5 * p, 0.6 * p + 0.06 * up]);
        for j in 0..6 { let g = TAU * j as f64 / 5.0; let r = if j == 5 { 0.0 } else { 0.15 * c }; let (px, py) = (x + r * g.cos(), y + r * g.sin()); k.rod(ACCENT, "pin", [px, py, p + 0.8 * z], [px, py, p + 1.5 * z], 0.025 * c); }
        k.sites.push(Site::new(&format!("socket{i}"), UP, [x, y, p + z], [0.34 * c, 0.34 * c]));
    }
}

pub fn board(k: &mut Kit, a: &mut Ask) {
    let (w, h, t, m) = (a.w, a.h, a.high, a.m);
    let (z0, z) = (0.28 * t, 0.4 * t);
    k.slab(BODY, "board", [0.0, 0.0], [w, h], [z0, z], 0.05 * m);
    let (e, r) = (0.07 * m, 0.035 * m);
    let mut full: Vec<[f64; 4]> = vec![];
    for [x, y] in CORNERS {
        let (x, y) = (x * (w / 2.0 - e), y * (h / 2.0 - e));
        k.turned(METAL, "standoff", [x, y, 0.0], UP, &[(r, 0.0), (r, z0 + 0.02 * t)], 6);
        k.screw([x, y, z], UP, 0.8 * r);
        full.push([x - 1.4 * r, y - 1.4 * r, x + 1.4 * r, y + 1.4 * r]);
    }
    // takes the room for a rectangle with these half sizes when it is free
    let mut room = |x: f64, y: f64, hx: f64, hy: f64| {
        let ok = x.abs() + hx < w / 2.0 - 0.02 * m && y.abs() + hy < h / 2.0 - 0.02 * m && !full.iter().any(|q| x + hx > q[0] && x - hx < q[2] && y + hy > q[1] && y - hy < q[3]);
        let g = 0.025 * m;
        if ok { full.push([x - hx - g, y - hy - g, x + hx + g, y + hy + g]); }
        ok
    };
    // a connector along the lower edge, a main chip near the middle, then smaller things where there is room
    let (cw, cy) = (0.55 * w, -h / 2.0 + 0.09 * m);
    room(0.0, cy, cw / 2.0, 0.05 * m);
    k.slab(DARK, "connector", [0.0, cy], [cw, 0.09 * m], [0.98 * z, z + 0.3 * t], 0.0);
    let pins = ((cw / (0.05 * m)) as usize).min(40);
    for i in 0..pins { k.slab(ACCENT, "pin", [(i as f64 + 0.5 - pins as f64 / 2.0) * cw / pins as f64, cy], [0.018 * m, 0.04 * m], [z + 0.25 * t, z + 0.38 * t], 0.0); }
    let mut chip = |k: &mut Kit, x: f64, y: f64, cw: f64, ch: f64, main: bool| {
        if !room(x, y, cw / 2.0 + 0.03 * m, ch / 2.0 + 0.005 * m) { return; }
        let up = if main { 0.2 } else { 0.16 } * t;
        k.slab(DARK, "chip", [x, y], [cw, ch], [0.98 * z, z + up], 0.03 * cw.min(ch));
        let n = ((ch / (0.035 * m)) as usize).clamp(2, 24);
        for i in 0..n { for s in [-1.0, 1.0] { k.slab(METAL, "leg", [x + s * (cw / 2.0 + 0.012 * m), y + (i as f64 + 0.5 - n as f64 / 2.0) * 0.94 * ch / n as f64], [0.034 * m, 0.013 * m], [0.99 * z, z + 0.07 * t], 0.0); } }
        if main { k.slab(METAL, "lid", [x, y], [0.66 * cw, 0.66 * ch], [z + 0.9 * up, z + up + 0.06 * t], 0.06 * cw); k.slab(LIGHT, "die", [x, y], [0.3 * cw, 0.3 * ch], [z + up, z + up + 0.1 * t], 0.0); }
        else { k.disc(METAL, "dot", [x - 0.33 * cw, y + 0.38 * ch, 0.0], UP, 0.05 * cw.min(ch), [z + 0.9 * up, z + up + 0.015 * t]); }
    };
    let (mx, my) = (a.dice.between(-0.1, 0.1) * w, 0.06 * h);
    chip(k, mx, my, 0.3 * m, 0.3 * m, true);
    let area = (w * h / (m * m)).min(8.0);
    for _ in 0..(14.0 * area) as usize {
        let (x, y) = (a.dice.between(-0.5, 0.5) * w, a.dice.between(-0.45, 0.5) * h);
        let (cw, ch) = [(0.11, 0.17), (0.09, 0.26), (0.14, 0.14)][a.dice.pick(3)];
        chip(k, x, y, cw * m, ch * m, false);
    }
    let mut tallest = true;
    for n in 0..(34.0 * area) as usize {
        let (x, y) = (a.dice.between(-0.5, 0.5) * w, a.dice.between(-0.5, 0.5) * h);
        match a.dice.pick(5) {
            // the first capacitor is the tallest thing on the board
            0 | 1 => { let q = a.dice.between(0.028, 0.05) * m; let up = if tallest { 0.6 } else { a.dice.between(0.3, 0.58) } * t; if room(x, y, q, q) { tallest = false; k.disc(if q > 0.04 * m { ACCENT } else { DARK }, "capacitor", [x, y, 0.0], UP, q, [0.98 * z, z + 0.9 * up]); k.disc(METAL, "cap", [x, y, 0.0], UP, 0.82 * q, [z + 0.85 * up, z + up]); } }
            2 if n % 2 == 0 => if room(x, y, 0.016 * m, 0.016 * m) { k.slab(LIGHT, "lamp", [x, y], [0.026 * m, 0.026 * m], [0.98 * z, z + 0.1 * t], 0.0); },
            _ => if room(x, y, 0.03 * m, 0.014 * m) { k.slab(METAL, "resistor", [x, y], [0.055 * m, 0.024 * m], [0.98 * z, z + 0.07 * t], 0.0); k.slab(DARK, "resistor", [x, y], [0.032 * m, 0.025 * m], [0.98 * z, z + 0.08 * t], 0.0); },
        }
    }
    // traces leave the main chip in bundles, with one 45 degree bend
    for [sx, sy] in CORNERS { for i in 0..5 {
        let (y0, g) = (my + sy * (0.02 + 0.026 * i as f64) * m, (0.06 + 0.03 * i as f64) * m);
        let (x0, x1) = (mx + sx * 0.16 * m, mx + sx * (0.23 + 0.026 * (5 - i) as f64) * m);
        let end = [sx * (0.5 * w - 0.05 * m), y0 + sy * g];
        if (end[0] - x1 - sx * g) * sx < 0.02 * m || end[1].abs() > 0.45 * h { continue; }
        for (p, q) in [([x0, y0], [x1, y0]), ([x1, y0], [x1 + sx * g, y0 + sy * g]), ([x1 + sx * g, y0 + sy * g], end)] {
            let d = [q[0] - p[0], q[1] - p[1]];
            k.slab_on(ACCENT, "trace", &flat((p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, 0.0, d[1].atan2(d[0])), [d[0].hypot(d[1]) + 0.006 * m, 0.008 * m], [0.99 * z, z + 0.025 * t], 0.0);
        }
    } }
}
