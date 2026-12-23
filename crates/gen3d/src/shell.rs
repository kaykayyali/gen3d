//! PROTOTYPE: the room itself, around what stands in it: floor with safety lines, walls with a painted dado and a skirting,
//! ceiling with beams and rows of lamps. Names say which wall a piece is on (room.wall_n0, room.dado_n0 ...), so that a
//! picture or a game can take a wall off.
use crate::compose::{cuboid, Block, WALLS};
use shape::*;

const FLOOR: Material = Material::new("M_Room_Floor", [0.20, 0.215, 0.22], 0.0, 0.7).of("floor_paint");
const WALL: Material = Material::new("M_Room_Wall", [0.60, 0.59, 0.54], 0.0, 0.88).of("wall_paint");
const DADO: Material = Material::new("M_Room_Dado", [0.16, 0.27, 0.25], 0.0, 0.6).of("wall_paint");
const BAND: Material = Material::new("M_Room_Band", [0.05, 0.055, 0.06], 0.0, 0.6).of("wall_paint");
const SKIRT: Material = Material::new("M_Room_Skirting", [0.04, 0.04, 0.045], 0.0, 0.75).of("wall_paint");
const CEILING: Material = Material::new("M_Room_Ceiling", [0.66, 0.66, 0.63], 0.0, 0.9).of("wall_paint");
const BEAM: Material = Material::new("M_Room_Beam", [0.30, 0.32, 0.33], 0.3, 0.6).of("enamel");
const LINE: Material = Material::new("M_Room_Line", [0.78, 0.55, 0.04], 0.0, 0.55).of("floor_paint");

const DADO_H: f64 = 1200.0;
type Rect = [f64; 4];

/// `top`: walls no higher than this and no ceiling, for a look from above; none for the whole room.
pub fn make(b: &Block, top: Option<f64>) -> Vec<Part> {
    let [w, d, h] = b.room;
    let t = b.wall;
    let mut out = vec![cuboid("room.floor", FLOOR, [-w / 2.0 - t, -d / 2.0 - t, -100.0], [w / 2.0 + t, d / 2.0 + t, 0.0])];
    let high = top.unwrap_or(h).min(h);
    for (i, (wn, turn)) in WALLS.iter().enumerate() {
        if crate::connect::open_wall(wn) { continue; }                // the router's pictures leave walls out (GEN3D_OPEN)
        // in the wall's own frame: along u, its inside face at y = half, outwards from there
        let (l, half) = if i % 2 == 0 { (w + 2.0 * t, d / 2.0) } else { (d, w / 2.0) };
        let x = Xf::turn([0.0, 0.0, *turn]);
        let mut gaps: Vec<(f64, f64, f64)> = b.boxes.iter().filter(|s| s.kind == "door" && s.wall.as_deref() == Some(*wn))
            .map(|s| { let u = dot(s.at, x.dir([1.0, 0.0, 0.0])); (u - s.size[0] / 2.0, u + s.size[0] / 2.0, s.size[2]) }).collect();
        gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut put = |name: String, m: Material, lo: V3, hi: V3| if (0..3).all(|k| hi[k] - lo[k] > 1.0) {
            let mut p = cuboid(&name, m, lo, hi);
            for v in &mut p.v { *v = x.p(*v); }
            out.push(p);
        };
        let mut u = -l / 2.0;
        let inner = if i % 2 == 0 { w / 2.0 } else { d / 2.0 };       // where the inside of the wall ends
        let ends: Vec<(f64, f64)> = gaps.iter().map(|g| { let r = (u, g.0); u = g.1; r }).collect::<Vec<_>>().into_iter().chain([(gaps.last().map_or(-l / 2.0, |g| g.1), l / 2.0)]).collect();
        for (k, (a, z)) in ends.into_iter().enumerate() {
            let split = DADO_H.min(high);
            put(format!("room.dado_{wn}{k}"), DADO, [a, half, 0.0], [z, half + t, split]);
            put(format!("room.wall_{wn}{k}"), WALL, [a, half, split], [z, half + t, high]);
            let (ia, iz) = (a.max(-inner), z.min(inner));
            put(format!("room.skirt_{wn}{k}"), SKIRT, [ia, half - 14.0, 0.0], [iz, half + 1.0, 110.0]);
            if high > DADO_H + 40.0 { put(format!("room.dado_{wn}{k}_band"), BAND, [ia, half - 2.0, DADO_H - 20.0], [iz, half + 1.0, DADO_H + 20.0]); }
        }
        for (k, g) in gaps.iter().enumerate() { put(format!("room.wall_{wn}{k}_over"), WALL, [g.0, half, g.2], [g.1, half + t, high]); }
    }
    lines(b, &mut out);
    if top.is_none() {
        out.push(cuboid("room.ceiling", CEILING, [-w / 2.0 - t, -d / 2.0 - t, h], [w / 2.0 + t, d / 2.0 + t, h + 120.0]));
        // beams across the short way, lamps in rows between them
        let long_x = w >= d;
        let (long, short) = if long_x { (w, d) } else { (d, w) };
        let n = (long / 2600.0).round().max(1.0) as usize;
        let at = |a: f64, c: f64| if long_x { [a, c] } else { [c, a] };
        let mut bar = |name: String, m: Material, a: [f64; 2], c: [f64; 2], z: [f64; 2]| {
            let (p, q) = (at(a[0], c[0]), at(a[1], c[1]));
            out.push(cuboid(&name, m, [p[0].min(q[0]), p[1].min(q[1]), z[0]], [p[0].max(q[0]), p[1].max(q[1]), z[1]]));
        };
        for k in 1..n {
            let a = -long / 2.0 + long * k as f64 / n as f64;
            bar(format!("room.ceiling_beam{k}_web"), BEAM, [a - 5.0, a + 5.0], [-short / 2.0, short / 2.0], [h - 190.0, h]);
            bar(format!("room.ceiling_beam{k}_flange"), BEAM, [a - 60.0, a + 60.0], [-short / 2.0, short / 2.0], [h - 200.0, h - 189.0]);
        }
        let m = (short / 2600.0).round().max(1.0) as usize;
        let mut lamps = vec![];
        for k in 0..n { for j in 0..m {
            let (a, c) = (-long / 2.0 + long * (k as f64 + 0.5) / n as f64, -short / 2.0 + short * (j as f64 + 0.5) / m as f64);
            lamps.push((k, j, at(a, c)));
        } }
        // the same lamp all over the room, along the short way
        // but each was wired up on its own: `unit` moves its feed and its slack, not its design
        for (k, j, p) in lamps {
            let x = Xf::shift([p[0], p[1], 0.0]).after(&Xf::turn([0.0, 0.0, if long_x { 90.0 } else { 0.0 }]));
            let Ok(m) = &crate::compose::fit(&serde_json::json!({"kind": "lamp", "box": [1300.0, 300.0, (h - 2300.0).clamp(150.0, 900.0)], "style": b.style, "seed": b.seed, "with": {"unit": 1 + k * 10 + j}})) else { continue };
            let up = h - bounds(&m.parts).1[2];
            for q in &m.parts { let mut q = q.clone(); for v in &mut q.v { *v = x.p(add(*v, [0.0, 0.0, up])); } q.name = format!("room.lamp{k}_{j}.{}", q.name); out.push(q); }
        }
    }
    out
}

/// A yellow line on the floor round what needs room in front of it. The line follows the outline of all the zones together, so
/// where two zones meet there is one line and never a crossing; the wall side stays open.
pub fn lines(b: &Block, out: &mut Vec<Part>) {
    const W: f64 = 60.0;
    const GAP: f64 = 300.0;   // zones closer than this are one: nobody walks in between
    let [w, d, _] = b.room;
    let (x1, y1) = (w / 2.0, d / 2.0);
    let mut zones: Vec<Rect> = b.boxes.iter().filter(|s| s.at[2] < 1.0 && s.kind != "door").map(|s| { let f = s.foot(); [f[0] - 150.0, f[1] - 150.0, f[2] + 150.0, f[3] + 150.0] }).collect();
    for i in 0..zones.len() { for j in 0..i {
        let (a, c) = (zones[i], zones[j]);
        let mid = |k: usize| (a[k].max(c[k]), a[k + 2].min(c[k + 2]));   // where they overlap on this axis, or the gap, back to front
        let (x, y) = (mid(0), mid(1));
        if x.0 > x.1 && x.0 - x.1 < GAP && y.1 - y.0 > 2.0 * W { zones.push([x.1, y.0, x.0, y.1]); }
        if y.0 > y.1 && y.0 - y.1 < GAP && x.1 - x.0 > 2.0 * W { zones.push([x.0, y.1, x.1, y.0]); }
    } }
    // neighbours along a wall get one straight front, not a step for every machine: the deepest of them sets it
    const STEP: f64 = 600.0;
    for k in 0..4usize {
        let wall = [-x1, -y1, x1, y1][k];                                     // zones standing at this wall ...
        let (front, s) = ((k + 2) % 4, if k < 2 { 1.0 } else { -1.0 });       // ... and the side of theirs away from it
        for _ in 0..zones.len() { for i in 0..zones.len() { for j in 0..zones.len() {
            let (a, c) = (zones[i], zones[j]);
            let o = 1 - k % 2;
            let near = a[o] < c[o + 2] + GAP && c[o] < a[o + 2] + GAP;
            let step = s * (c[front] - a[front]);
            if (a[k] - wall) * s < GAP && (c[k] - wall) * s < GAP && near && step > 0.0 && step < STEP { zones[i][front] = c[front]; }
        } } }
    }
    // a corner of the room, or a sliver at the wall, too narrow to stand in belongs to the zone as well
    for z in &mut zones { if z[0] + x1 < GAP { z[0] = -x1; } if z[1] + y1 < GAP { z[1] = -y1; } if x1 - z[2] < GAP { z[2] = x1; } if y1 - z[3] < GAP { z[3] = y1; } }
    let inside = |x: f64, y: f64| { let (x, y) = (x.clamp(-x1 + 0.1, x1 - 0.1), y.clamp(-y1 + 0.1, y1 - 0.1)); zones.iter().any(|z| x > z[0] && x < z[2] && y > z[1] && y < z[3]) };
    let cuts = |k: usize, e: f64| { let mut v: Vec<f64> = zones.iter().flat_map(|z| [z[k], z[k + 2]]).flat_map(|c| [c - W, c, c + W]).map(|c| c.clamp(-e, e)).chain([-e, e]).collect(); v.sort_by(f64::total_cmp); v.dedup_by(|a, b| (*a - *b).abs() < 0.5); v };
    let (xs, ys) = (cuts(0, x1), cuts(1, y1));
    // painted: in a zone, with the outside less than a line's width away
    let paint: Vec<Vec<bool>> = ys.windows(2).map(|y| xs.windows(2).map(|x| {
        let (u, v) = ((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0);
        inside(u, v) && (-1..=1).any(|i| (-1..=1).any(|j| !inside(u + i as f64 * W, v + j as f64 * W)))
    }).collect()).collect();
    // the cells as few long strips: across first, what is left upwards
    let mut done = vec![vec![false; xs.len()]; ys.len()];
    let mut n = 0;
    for across in [true, false] { for r in 0..paint.len() { for c in 0..paint[0].len() {
        let free = |r: usize, c: usize, done: &Vec<Vec<bool>>| r < paint.len() && c < paint[0].len() && paint[r][c] && !done[r][c];
        if !free(r, c, &done) { continue; }
        let (mut re, mut ce) = (r + 1, c + 1);
        if across { while free(r, ce, &done) { ce += 1; } if xs[ce] - xs[c] < 1.5 * W { continue; } } else { while free(re, c, &done) { re += 1; } }
        for row in &mut done[r..re] { for x in &mut row[c..ce] { *x = true; } }
        let skirt = 15.0;
        out.push(cuboid(&format!("room.line{n}"), LINE, [xs[c].max(-x1 + skirt), ys[r].max(-y1 + skirt), -1.0], [xs[ce].min(x1 - skirt), ys[re].min(y1 - skirt), 1.2]));
        n += 1;
    } } }
}

