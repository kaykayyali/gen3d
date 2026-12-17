//! Sub-assemblies with depth: rotors, battery, cooler, power core, hatch, handle, lens.
use crate::kit::*;
use crate::Ask;
use shape::*;
use std::f64::consts::{PI, TAU};

const O: V3 = [0.0; 3];
const CORNERS: [[f64; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];

pub fn rotors(k: &mut Kit, a: &mut Ask) {
    let (w, d, hh) = (a.w, a.h, a.high);
    let b = 0.1 * hh;
    let c = (0.07 * w).min(0.12 * hh);
    let r = (0.47 * d).min(0.485 * (hh - b));
    let z = hh - r * 1.02;
    let x1 = w / 2.0 - 0.9 * c;                                         // outer face of the bearing plates
    k.slab(BODY, "base", [0.0, 0.0], [w, d], [0.0, b], 0.08 * a.m);
    k.rod(METAL, "axle", [-x1 - 0.3 * c, 0.0, z], [x1 + 0.3 * c, 0.0, z], 0.16 * r);
    for s in [-1.0, 1.0] {
        let top = z + 0.5 * r;
        let f = Xf { t: [s * (x1 - c), 0.0, (0.7 * b + top) / 2.0], ..Xf::face([s, 0.0, 0.0]) };
        k.slab_on(BODY, "cheek", &f, [(1.3 * r).min(0.8 * d), top - 0.7 * b], [0.0, c], 0.36 * r);
        k.disc(METAL, "bearing", [s * (x1 - 0.02 * c), 0.0, z], [s, 0.0, 0.0], 0.34 * r, [0.0, 0.3 * c]);
        k.turned(ACCENT, "nut", [s * (x1 + 0.2 * c), 0.0, z], [s, 0.0, 0.0], &[(0.22 * r, 0.0), (0.22 * r, 0.32 * c), (0.17 * r, 0.4 * c)], 6);
        for y in [-0.42, 0.42] { k.screw([s * (w / 2.0 - 0.45 * c), y * d, b], UP, 0.25 * c); }
        for t in 0..4 { let g = TAU * (t as f64 + 0.5) / 4.0; k.screw([s * x1, 0.46 * r * g.cos(), z + 0.4 * r * g.sin()], [s, 0.0, 0.0], 0.06 * r); }
    }
    let l = 2.0 * (x1 - c);
    let n = a.count.unwrap_or(((l / (0.62 * r)).round() as usize).clamp(1, 10));
    let p = l / n as f64;
    let ax = [1.0, 0.0, 0.0];
    for i in 0..n {
        let x = -l / 2.0 + p * i as f64;
        let at = |q: f64| [x + q * p, 0.0, z];
        k.disc(DARK, "hub", at(0.0), ax, 0.3 * r, [0.0, p]);
        k.gear(METAL, "wheel", at(0.1), ax, &[(0.0, 0.0), (0.93 * r, 0.0), (r, 0.03 * p), (r, 0.17 * p), (0.93 * r, 0.2 * p), (0.0, 0.2 * p)], 26, 0.07 * r, 0.9 * r);
        k.disc(if i % 2 == 0 { BODY } else { ACCENT }, "drum", at(0.29), ax, 0.88 * r, [0.0, 0.44 * p]);
        k.ring(LIGHT, "band", at(0.72), ax, [0.2 * r, 0.83 * r], [0.0, 0.07 * p]);
        k.disc(METAL, "flange", at(0.78), ax, 0.9 * r, [0.0, 0.08 * p]);
        let (marks, off) = (16, a.dice.next());
        for j in 0..marks {
            let g = TAU * (j as f64 + off) / marks as f64;
            let (out, up) = ([0.0, g.sin(), g.cos()], [0.0, g.cos(), -g.sin()]);
            let f = Xf { x: cross(up, out), y: up, z: out, t: add(at(0.51), mul(out, 0.87 * r)) };
            let lit = j % 4 == 0;
            k.slab_on(if lit { LIGHT } else { METAL }, "mark", &f, [if lit { 0.3 } else { 0.18 } * p, 0.08 * r], [0.0, 0.035 * r], 0.0);
        }
    }
}

pub fn battery(k: &mut Kit, a: &mut Ask) {
    let (w, h, t) = (a.w, a.h, a.high);
    let f = 0.075 * w.min(1.5 * h);                                     // the flange that the screws go through
    let p = 0.07 * t;
    let e = 0.13 * h;
    let iw = w - 2.0 * f;
    k.slab(METAL, "mount", [0.0, 0.0], [w, h], [0.0, p], 0.5 * f);
    for [x, y] in CORNERS { k.screw([x * (w - f) / 2.0, y * 0.33 * h, p], UP, 0.26 * f); }
    let body = 0.86 * t;
    let n = a.count.unwrap_or(((iw / body).round() as usize).clamp(1, 12));
    let r = (0.485 * iw / n as f64).min(0.44 * (body - p));
    let z = p + r;
    for s in [-1.0, 1.0] {
        let y = s * (h - e) / 2.0;
        k.slab(BODY, "wall", [0.0, y], [iw, e], [0.5 * p, body], 0.25 * e);
        k.slab(DARK, "pad", [0.0, y - s * 0.46 * e], [0.96 * iw, 0.14 * e], [0.8 * p, (z + 0.7 * r).min(0.95 * body)], 0.0);
    }
    let y = (h - 2.0 * e) / 2.0 + 0.3 * e;
    let ax = [0.0, 1.0, 0.0];
    for i in 0..n {
        let x = (i as f64 + 0.5 - n as f64 / 2.0) * iw / n as f64;
        k.disc(DARK, "cell", [x, -y, z], ax, 0.93 * r, [0.0, 2.0 * y]);
        for s in [-1.0, 1.0] { k.ring(ACCENT, "cap", [x, s * 0.82 * y - 0.06 * y, z], ax, [0.85 * r, r], [0.0, 0.12 * y]); }
        k.ring(LIGHT, "charge", [x, -0.05 * y, z], ax, [0.85 * r, 0.97 * r], [0.0, 0.1 * y]);
    }
    let top = z + 0.9 * r;
    let th = (0.13 * r).min(0.08 * t);
    for s in [-0.42, 0.42] {
        k.slab(METAL, "strap", [0.0, s * y], [iw, 0.15 * y], [top, top + th], 0.0);
        for x in [-1.0, 1.0] { k.slab(METAL, "stay", [x * (iw / 2.0 - 0.6 * th), s * y], [1.2 * th, 0.15 * y], [0.5 * p, top + 0.9 * th], 0.0); }
    }
    let (yt, rt) = ((h - e) / 2.0, (0.3 * e).min(0.09 * iw));
    for (name, x) in [("minus", -0.25 * iw), ("plus", 0.25 * iw)] {
        k.ring(METAL, "terminal", [x, yt, body], UP, [0.6 * rt, rt], [-0.05 * t, t - body]);
        k.disc(ACCENT, "pole", [x, yt, body], UP, 0.62 * rt, [-0.05 * t, 0.6 * (t - body)]);
        k.sites.push(Site::new(name, UP, [x, yt, body + 0.6 * (t - body)], [1.2 * rt, 1.2 * rt]));
    }
    let lr = (0.16 * e).min(0.03 * iw);
    for i in 0..5 { k.lamp([(i as f64 - 2.0) * 3.4 * lr, -yt, body], lr); }
}

pub fn cooler(k: &mut Kit, a: &mut Ask) {
    let (w, h, t) = (a.w, a.h, a.high);
    let fans = a.style != "fins";
    let top = if fans { 0.56 * t } else { t };
    k.slab(METAL, "base", [0.0, 0.0], [w, h], [0.0, 0.14 * t], 0.04 * a.m);
    let n = ((w / (0.075 * a.m)).round() as usize).clamp(6, 60);
    let p = w / n as f64;
    for i in 0..n { k.slab(METAL, "fin", [(i as f64 + 0.5 - n as f64 / 2.0) * p, 0.0], [0.36 * p, 0.97 * h], [0.12 * t, top], 0.0); }
    if !fans { for y in [-0.3, 0.3] { k.slab(ACCENT, "tie", [0.0, y * h], [0.97 * w, 0.06 * h], [0.5 * t, 0.62 * t], 0.0); } return; }
    let long = w >= h;
    let n = a.count.unwrap_or(((w.max(h) / a.m).round() as usize).clamp(1, 8));
    let (cw, ch) = if long { (w / n as f64, h) } else { (w, h / n as f64) };
    let s = cw.min(ch);
    let r = 0.44 * s;
    let (z0, z1) = (top - 0.02 * t, 0.94 * t);
    for i in 0..n {
        let q = (i as f64 + 0.5 - n as f64 / 2.0) * if long { cw } else { ch };
        let c = if long { [q, 0.0] } else { [0.0, q] };
        let at = [c[0], c[1], 0.0];
        let (hx, hy) = (0.495 * cw, 0.495 * ch);
        // the housing: a rectangle outside and a round bore inside, joined ray by ray, with rays through the corners of the rectangle
        let g0 = hy.atan2(hx);
        let rays: Vec<f64> = [(-g0, g0), (g0, PI - g0), (PI - g0, PI + g0), (PI + g0, TAU - g0)].iter().flat_map(|&(a, b)| (0..14).map(move |j| a + (b - a) * j as f64 / 14.0)).collect();
        let outer = |d: f64| rays.iter().map(|g| { let (x, y) = (g.cos(), g.sin()); let l = ((hx - d) / x.abs().max(1e-9)).min((hy - d) / y.abs().max(1e-9)); [l * x, l * y] }).collect::<Vec<_>>();
        let bore = |d: f64| rays.iter().map(|g| [(r + d) * g.cos(), (r + d) * g.sin()]).collect::<Vec<_>>();
        let e = (0.02 * s).min(0.3 * (z1 - z0));
        k.add(BODY, "housing", Part::hoop("", FITTING, &[(outer(0.0), z0), (outer(0.0), z1 - e), (outer(e), z1), (bore(e), z1), (bore(0.0), z1 - e), (bore(0.0), z0)]), &Xf::shift(at));
        let mid = 0.5 * (z0 + z1);
        for j in 0..7 {
            let g = TAU * (j as f64 + 0.3 * i as f64) / 7.0;
            let f = Xf { x: [-g.sin(), g.cos(), 0.0], y: UP, z: [g.cos(), g.sin(), 0.0], t: [c[0], c[1], mid] };
            // a twisted blade: steep at the hub, flatter and wider outside, never higher than the housing
            let sec = |u: f64| {
                let (l, th, b) = ((0.3 + 0.28 * u) * r, 0.035 * r, (42.0 - 18.0 * u).to_radians());
                let low = (0.8 * (z1 - z0) / (l * b.sin() + th)).min(1.0);
                [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]].map(|q| { let (x, y) = (q[0] * l, q[1] * th); [x * b.cos() - y * b.sin(), low * (x * b.sin() + y * b.cos())] }).to_vec()
            };
            k.add(DARK, "blade", Part::loft("", FITTING, &[0.0, 0.33, 0.66, 1.0].map(|u| (sec(u), (0.2 + 0.74 * u) * r))), &f);
        }
        k.disc(ACCENT, "hub", at, UP, 0.27 * r, [z0, z1 + 0.01 * t]);
        k.ring(LIGHT, "glow", at, UP, [0.965 * r, 1.04 * r], [z1 - 0.06 * t, z1 + 0.012 * t]);
        for q in [0.45, 0.72] { k.ring(METAL, "guard", at, UP, [(q - 0.018) * r, (q + 0.018) * r], [z1, t]); }
        for j in 0..4 { let g = TAU * (j as f64 + 0.5) / 4.0; let (x, y) = (g.cos(), g.sin()); k.slab_on(METAL, "spoke", &Xf { x: [x, y, 0.0], y: [-y, x, 0.0], z: UP, t: [c[0] + 0.62 * r * x, c[1] + 0.62 * r * y, 0.0] }, [0.9 * r, 0.05 * r], [z1 - 0.01 * t, t], 0.0); }
        let q = 0.06 * s;
        for [x, y] in CORNERS { k.screw([c[0] + x * (hx - 1.3 * q), c[1] + y * (hy - 1.3 * q), z1], UP, (0.6 * q).min(0.08 * t)); }
    }
}

pub fn core(k: &mut Kit, a: &mut Ask) {
    let (r, t) = (a.m / 2.0, a.high);
    let e = (0.13 * t).min(0.5 * r);
    let (z0, z1) = (e, t - e);
    k.turned(BODY, "foot", O, UP, &[(r, 0.0), (r, 0.45 * e), (0.9 * r, 0.6 * e), (0.9 * r, 0.85 * e), (0.82 * r, e)], 56);
    // the head is open round its middle, so that the glow shows from above too
    k.turned(BODY, "head", O, UP, &[(0.56 * r, z1), (0.82 * r, z1), (0.9 * r, z1 + 0.15 * e), (0.9 * r, z1 + 0.5 * e), (0.83 * r, z1 + 0.65 * e), (0.6 * r, z1 + 0.65 * e), (0.56 * r, z1 + 0.5 * e), (0.56 * r, z1)], 56);
    k.turned(BODY, "cap", O, UP, &[(0.36 * r, z1), (0.36 * r, t - 0.15 * e), (0.3 * r, t)], 40);
    for i in 0..3 { let g = TAU * (i as f64 + 0.25) / 3.0; let (x, y) = (g.cos(), g.sin()); k.slab_on(METAL, "spoke", &Xf { x: [x, y, 0.0], y: [-y, x, 0.0], z: UP, t: [0.45 * r * x, 0.45 * r * y, 0.0] }, [0.28 * r, 0.1 * r], [z1 + 0.1 * e, z1 + 0.5 * e], 0.0); }
    k.ring(LIGHT, "halo", O, UP, [0.86 * r, 0.93 * r], [0.64 * e, 0.8 * e]);
    k.ring(LIGHT, "halo", O, UP, [0.86 * r, 0.93 * r], [z1 + 0.18 * e, z1 + 0.34 * e]);
    let n = a.count.unwrap_or(5);
    for i in 0..n {
        let g = TAU * (i as f64 + 0.25) / n as f64;
        let p = |z: f64| [0.7 * r * g.cos(), 0.7 * r * g.sin(), z];
        k.rod(METAL, "post", p(0.9 * e), p(z1 + 0.5 * e), 0.055 * r);
        for z in [z0, z1 - 0.1 * r] { k.disc(ACCENT, "collar", p(z - 0.01 * r), UP, 0.1 * r, [0.0, 0.11 * r]); }
        let q = g + 0.5 * TAU / n as f64;
        k.screw([0.74 * r * q.cos(), 0.74 * r * q.sin(), e], UP, 0.04 * r);
    }
    let l = z1 - z0;
    let mid = t / 2.0;
    let seats = |k: &mut Kit, q: f64| for z in [z0 - 0.01 * l, z1 - 0.1 * l] { k.disc(METAL, "seat", [0.0, 0.0, z], UP, if z > z0 { 0.4 * r } else { q }, [0.0, 0.11 * l]); };
    match a.style {
        "orb" => {
            let q = (0.46 * r).min(0.36 * l);
            k.ball(LIGHT, "orb", [0.0, 0.0, mid], q);
            for s in [-1.0, 1.0] {
                k.turned(METAL, "horn", [0.0, 0.0, mid + s * 0.51 * l], [0.0, 0.0, -s], &[(0.4 * r, 0.0), (0.38 * r, 0.04 * l), (0.22 * r, 0.07 * l), (0.14 * r, 0.51 * l - 0.95 * q)], 40);
                k.ring(ACCENT, "claw", [0.0, 0.0, mid + s * 0.75 * q], [0.0, 0.0, s], [0.6 * q, 0.76 * q], [0.0, 0.1 * q]);
            }
        }
        "coil" => {
            k.rod(LIGHT, "filament", [0.0, 0.0, z0 - 0.02 * l], [0.0, 0.0, z1 + 0.02 * l], 0.2 * r);
            let wire = 0.05 * r;
            let turns = (0.86 * l / (3.6 * wire)).round().clamp(3.0, 14.0);
            let m = turns as usize * 22;
            let path: Vec<V3> = (0..=m).map(|i| { let q = i as f64 / m as f64; let g = TAU * turns * q; [0.4 * r * g.cos(), 0.4 * r * g.sin(), z0 + (0.07 + 0.86 * q) * l] }).collect();
            k.bar(ACCENT, "coil", &path, wire, 0.0);
            seats(k, 0.5 * r);
        }
        _ => {
            k.rod(LIGHT, "rod", [0.0, 0.0, z0 - 0.02 * l], [0.0, 0.0, z1 + 0.02 * l], 0.3 * r);
            seats(k, 0.46 * r);
            for i in 0..3 { k.gear(ACCENT, "ring", [0.0, 0.0, z0 + (0.22 + 0.25 * i as f64) * l], UP, &[(0.29 * r, 0.0), (0.44 * r, 0.0), (0.44 * r, 0.06 * l), (0.29 * r, 0.06 * l), (0.29 * r, 0.0)], 18, 0.04 * r, 0.4 * r); }
        }
    }
    k.sites.push(Site::new("top", UP, [0.0, 0.0, t], [0.42 * r, 0.42 * r]));
}

pub fn hatch(k: &mut Kit, a: &mut Ask) {
    let (w, h, t, m) = (a.w, a.h, a.high, a.m);
    let rim = 0.12 * m;
    k.frame(BODY, "frame", [0.0, 0.0], [w, h], [0.0, 0.5 * t], rim, 0.14 * m);
    let (dw, dh) = (w - 1.94 * rim, h - 1.94 * rim);
    k.slab(DARK, "seal", [0.0, 0.0], [dw, dh], [0.0, 0.3 * t], 0.06 * m);
    let (pw, ph) = (dw - 0.06 * m, dh - 0.06 * m);
    k.slab(METAL, "door", [0.0, 0.0], [pw, ph], [0.2 * t, 0.46 * t], 0.07 * m);
    // ribs between the hinges on the left and the handle on the right
    let (left, right) = (0.12 * m, 0.24 * m);
    let n = ((ph / (0.2 * m)).round() as usize).clamp(2, 12);
    let p = 0.88 * ph / n as f64;
    for i in 0..n { k.taper(BODY, "rib", [(left - right) / 2.0, (i as f64 + 0.5 - n as f64 / 2.0) * p], [pw - left - right, 0.62 * p], [0.42 * t, 0.62 * t], 0.75); }
    for y in [-0.3, 0.3] {
        let (x, l) = (-dw / 2.0, 0.16 * h);
        k.slab(METAL, "leaf", [x, y * h], [1.5 * rim, 0.8 * l], [0.4 * t, 0.56 * t], 0.1 * rim);
        for j in 0..3 { k.disc(METAL, "knuckle", [x, y * h + (j as f64 / 3.0 - 0.5) * l, 0.62 * t], [0.0, 1.0, 0.0], 0.15 * t, [0.01 * l, 0.31 * l]); }
        k.rod(ACCENT, "pin", [x, y * h - 0.54 * l, 0.62 * t], [x, y * h + 0.54 * l, 0.62 * t], 0.08 * t);
    }
    let (hx, hl, r) = (pw / 2.0 - 0.12 * m, (0.42 * dh).min(0.7 * m), (0.09 * t).min(0.04 * m));
    for s in [-1.0, 1.0] { k.disc(METAL, "foot", [hx, s * hl / 2.0, 0.4 * t], UP, 2.0 * r, [0.0, 0.14 * t]); }
    k.bar(ACCENT, "handle", &[[hx, -hl / 2.0, 0.45 * t], [hx, -hl / 2.0, t - r], [hx, hl / 2.0, t - r], [hx, hl / 2.0, 0.45 * t]], r, 0.3 * t);
    k.lamp([hx, 0.38 * dh, 0.45 * t], (0.035 * m).min(0.4 * t));
    let r = (0.17 * rim).min(0.35 * t);
    for (l, other, along) in [(w, h, true), (h, w, false)] {
        let c = ((l / (0.36 * m)).round() as usize).max(2);
        for i in 0..c { for s in [-0.5, 0.5] {
            let (q, o) = ((i as f64 / (c - 1) as f64 - 0.5) * (l - 3.0 * rim), s * (other - 0.9 * rim));
            k.screw(if along { [q, o, 0.5 * t] } else { [o, q, 0.5 * t] }, UP, r);
        } }
    }
}

pub fn handle(k: &mut Kit, a: &mut Ask) {
    let (w, h, t) = (a.w, a.h, a.high);
    let r = (0.3 * h).min(0.17 * t);
    let f = (0.2 * w).min(1.3 * h);
    let p = (0.1 * t).min(0.3 * r);
    let x = (w - f) / 2.0;
    for s in [-x, x] {
        k.slab(METAL, "foot", [s, 0.0], [f, h], [0.0, p], 0.2 * h.min(f));
        for q in [-1.0, 1.0] { k.screw([s + q * 0.36 * f, 0.0, p], UP, (0.11 * f).min(0.2 * h)); }
        k.disc(ACCENT, "collar", [s, 0.0, 0.9 * p], UP, (1.35 * r).min(0.22 * f + 0.4 * r).min(0.49 * h), [0.0, 0.5 * r]);
    }
    let z = t - 1.25 * r;
    k.bar(METAL, "bar", &[[-x, 0.0, 0.5 * p], [-x, 0.0, z], [x, 0.0, z], [x, 0.0, 0.5 * p]], 0.86 * r, 0.5 * z);
    let l = 2.0 * x - 1.15 * z.min(1.8 * x);
    if l < 2.0 * r { return; }
    let n = ((l / (0.8 * r)).round() as usize).clamp(3, 40);
    let mut o = vec![(0.8 * r, 0.0)];
    for i in 0..n { let (a, q) = (l * i as f64 / n as f64, l / n as f64); o.extend([(1.12 * r, a + 0.08 * q), (1.25 * r, a + 0.25 * q), (1.25 * r, a + 0.75 * q), (1.12 * r, a + 0.92 * q)]); }
    o.extend([(0.8 * r, l), (0.8 * r, 0.0)]);
    k.turned(DARK, "grip", [-l / 2.0, 0.0, z], [1.0, 0.0, 0.0], &o, 28);
    for s in [-1.0, 1.0] { k.ring(ACCENT, "ferrule", [s * 0.49 * l, 0.0, z], [s, 0.0, 0.0], [0.8 * r, 1.25 * r], [0.0, 0.3 * r]); }
}

pub fn lens(k: &mut Kit, a: &mut Ask) {
    let (r, t) = (a.m / 2.0, a.high);
    k.turned(BODY, "barrel", O, UP, &[(r, 0.0), (r, 0.08 * t), (0.98 * r, 0.1 * t), (0.86 * r, 0.1 * t), (0.86 * r, 0.62 * t)], 56);
    for i in 0..6 { let g = TAU * (i as f64 + 0.5) / 6.0; k.screw([0.92 * r * g.cos(), 0.92 * r * g.sin(), 0.1 * t], UP, 0.04 * r); }
    k.gear(METAL, "focus", [0.0, 0.0, 0.26 * t], UP, &[(0.8 * r, 0.0), (0.92 * r, 0.0), (0.94 * r, 0.02 * t), (0.94 * r, 0.16 * t), (0.92 * r, 0.18 * t), (0.8 * r, 0.18 * t), (0.8 * r, 0.0)], 48, 0.03 * r, 0.9 * r);
    k.ring(ACCENT, "band", O, UP, [0.8 * r, 0.885 * r], [0.5 * t, 0.54 * t]);
    k.turned(BODY, "hood", O, UP, &[(0.6 * r, 0.6 * t), (0.92 * r, 0.6 * t), (0.92 * r, 0.96 * t), (0.89 * r, t), (0.8 * r, t), (0.62 * r, 0.76 * t), (0.6 * r, 0.6 * t)], 56);
    k.ring(LIGHT, "iris", [0.0, 0.0, 0.7 * t], UP, [0.5 * r, 0.64 * r], [0.0, 0.09 * t]);
    let mut o = vec![(0.53 * r, 0.0)];
    o.extend((0..=10).map(|i| { let g = PI / 2.0 * i as f64 / 10.0; (0.53 * r * g.cos(), (0.1 + 0.2 * g.sin()) * t) }));
    k.turned(SCREEN, "glass", [0.0, 0.0, 0.6 * t], UP, &o, 48);
}
