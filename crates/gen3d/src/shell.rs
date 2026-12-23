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
    // what the ask says a surface is built of takes the place of the paint ({"surfaces": {"wall": "white_tile"}})
    let pick = |m: Material, key: &str| b.surfaces.get(key).and_then(|n| shape::materials::surface(m, n).ok()).unwrap_or(m);
    let (m_floor, m_wall, m_dado, m_skirt, m_ceiling) = (pick(FLOOR, "floor"), pick(WALL, "wall"), pick(DADO, "dado"), pick(SKIRT, "skirting"), pick(CEILING, "ceiling"));
    let one_wall = b.surfaces.get("wall").is_some() && b.surfaces.get("wall") == b.surfaces.get("dado");      // no band where nothing changes
    let mut out = vec![cuboid("room.floor", m_floor, [-w / 2.0 - t, -d / 2.0 - t, -100.0], [w / 2.0 + t, d / 2.0 + t, 0.0])];
    let high = top.unwrap_or(h).min(h);
    for (i, (wn, turn)) in WALLS.iter().enumerate() {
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
            put(format!("room.dado_{wn}{k}"), m_dado, [a, half, 0.0], [z, half + t, split]);
            put(format!("room.wall_{wn}{k}"), m_wall, [a, half, split], [z, half + t, high]);
            let (ia, iz) = (a.max(-inner), z.min(inner));
            put(format!("room.skirt_{wn}{k}"), m_skirt, [ia, half - 14.0, 0.0], [iz, half + 1.0, 110.0]);
            if high > DADO_H + 40.0 && !one_wall { put(format!("room.dado_{wn}{k}_band"), BAND, [ia, half - 2.0, DADO_H - 20.0], [iz, half + 1.0, DADO_H + 20.0]); }
        }
        for (k, g) in gaps.iter().enumerate() { put(format!("room.wall_{wn}{k}_over"), m_wall, [g.0, half, g.2], [g.1, half + t, high]); }
    }
    lines(b, &mut out);
    if top.is_none() {
        out.push(cuboid("room.ceiling", m_ceiling, [-w / 2.0 - t, -d / 2.0 - t, h], [w / 2.0 + t, d / 2.0 + t, h + 120.0]));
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
        let lamp = crate::compose::fit(&serde_json::json!({"kind": "lamp", "box": [1300.0, 300.0, (h - 2300.0).clamp(150.0, 900.0)], "style": b.style, "seed": b.seed}));
        for (k, j, p) in lamps {
            let x = Xf::shift([p[0], p[1], 0.0]).after(&Xf::turn([0.0, 0.0, if long_x { 90.0 } else { 0.0 }]));
            let Ok(m) = &lamp else { continue };
            let up = h - bounds(&m.parts).1[2];
            for q in &m.parts { let mut q = q.clone(); for v in &mut q.v { *v = x.p(add(*v, [0.0, 0.0, up])); } q.name = format!("room.lamp{k}_{j}.{}", q.name); out.push(q); }
        }
    }
    out
}

/// A yellow line on the floor round what needs room in front of it: neighbours share one outline, the wall side stays open.
fn lines(b: &Block, out: &mut Vec<Part>) {
    let [w, d, _] = b.room;
    let near = |a: &Rect, c: &Rect| a[0] < c[2] + 250.0 && c[0] < a[2] + 250.0 && a[1] < c[3] + 250.0 && c[1] < a[3] + 250.0;
    let mut zones: Vec<Rect> = b.boxes.iter().filter(|s| s.at[2] < 1.0 && s.kind != "door").map(|s| { let f = s.foot(); [f[0] - 150.0, f[1] - 150.0, f[2] + 150.0, f[3] + 150.0] }).collect();
    while let Some((i, j)) = (0..zones.len()).flat_map(|i| (i + 1..zones.len()).map(move |j| (i, j))).find(|&(i, j)| near(&zones[i], &zones[j]) && {
        // two become one only when that adds little floor: a corner pair would fence off the middle of the room
        let (a, c) = (zones[i], zones[j]);
        let area = |r: Rect| (r[2] - r[0]) * (r[3] - r[1]);
        area([a[0].min(c[0]), a[1].min(c[1]), a[2].max(c[2]), a[3].max(c[3])]) < 1.25 * (area(a) + area(c))
    }) {
        let c = zones.swap_remove(j); let a = zones[i];
        zones[i] = [a[0].min(c[0]), a[1].min(c[1]), a[2].max(c[2]), a[3].max(c[3])];
    }
    const W: f64 = 60.0;
    for (k, z) in zones.iter().enumerate() {
        let r = [z[0].max(-w / 2.0), z[1].max(-d / 2.0), z[2].min(w / 2.0), z[3].min(d / 2.0)];
        let mut bar = |n: &str, a: Rect| if a[2] - a[0] > 1.0 && a[3] - a[1] > 1.0 { out.push(cuboid(&format!("room.line{k}{n}"), LINE, [a[0], a[1], -1.0], [a[2], a[3], 1.2])); };
        if z[1] > -d / 2.0 { bar("s", [r[0], r[1], r[2], r[1] + W]); }
        if z[3] < d / 2.0 { bar("n", [r[0], r[3] - W, r[2], r[3]]); }
        let (y0, y1) = (r[1] + if z[1] > -d / 2.0 { W } else { 15.0 }, r[3] - if z[3] < d / 2.0 { W } else { 15.0 });
        if z[0] > -w / 2.0 { bar("w", [r[0], y0, r[0] + W, y1]); }
        if z[2] < w / 2.0 { bar("e", [r[2] - W, y0, r[2], y1]); }
    }
}
