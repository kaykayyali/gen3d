//! A scene: materials and a list of generator calls, each with a place. Nothing here makes geometry; it only calls generators and puts the results in position.
use serde::Deserialize;
use serde_json::{json, Value};
use shape::touch::{apart, touch, TOUCH_MM};
use shape::*;
use std::collections::HashMap;

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Scene { #[serde(default)] pub materials: HashMap<String, Mat>, pub items: Vec<Item>, /** false only reports loose parts instead of refusing */ #[serde(default = "yes")] pub strict: bool }
fn yes() -> bool { true }
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Mat { #[serde(default)] pub color: Option<String>, #[serde(default)] pub metallic: f64, #[serde(default)] pub roughness: Option<f64>, #[serde(default)] pub glow: Option<String>, #[serde(default)] pub strength: Option<f64>, /** how it is worn, for the bake (review/bake.py): {"base"?: a TextureCraft material, "under"?: what shows through worn paint, "wear": {"edges"|"chips"|"dirt"|"dust"|"grime"|"rust"|"stains": 0..1}} */ #[serde(default)] pub finish: Option<Value> }
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub name: String,
    pub gen: String,
    pub spec: Value,
    /// Material of the main part (the first one the generator makes).
    #[serde(default)]
    pub material: Option<String>,
    /// Material of everything else it makes.
    #[serde(default)]
    pub trim: Option<String>,
    /// Material of single parts, by part name.
    #[serde(default)]
    pub paint: HashMap<String, String>,
    /// Turn about x, y, z in degrees, before it is laid against `face`.
    #[serde(default)]
    pub turn: V3,
    /// The direction its top points to; default up.
    #[serde(default)]
    pub face: Option<V3>,
    #[serde(default)]
    pub at: V3,
    /// "<item>.<place>", such as "box.lid".
    #[serde(default)]
    pub on: Option<String>,
    #[serde(default)]
    pub repeat: Option<Repeat>,
    /// Move the item along the way it faces until it sits on this item.
    #[serde(default)]
    pub snap: Option<String>,
    /// For a run: clips with posts that hold it to this item.
    #[serde(default)]
    pub mount: Option<Mount>,
    /// Attach it to a site of another item, "<item>.<site>": it is laid on that surface and must fit there.
    #[serde(default)]
    pub to: Option<String>,
    /// Where on the site, as shares of its width and height from the lower left; [0.5, 0.5] is the middle.
    #[serde(default)]
    pub pos: Option<[f64; 2]>,
    /// Attach copies in a grid of [columns, rows] spread over the site, or over the part of it that `area` [x0, y0, x1, y1] names.
    #[serde(default)]
    pub grid: Option<[usize; 2]>,
    #[serde(default)]
    pub area: Option<[f64; 4]>,
    /// Why this item may hang in the air: only for energy, light or something held by magnetism.
    #[serde(default)]
    pub hover: Option<String>,
    /// With `to`: size it to this share of its cell (or of the site), 0.1 to 1. Plates and sub-assemblies take the cell's shape;
    /// anything else keeps its own proportions and is scaled.
    #[serde(default)]
    pub fill: Option<f64>,
    /// With `to`: what holds it on: screws, rivets, bolts or none. Default screws for a plate, none for anything else.
    #[serde(default)]
    pub fix: Option<String>,
}
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Mount { #[serde(default)] pub to: Option<String>, /** default: bracket for a pipe or neon tube, clip for anything that bends */ #[serde(default)] pub style: Option<gen_mount::Style>, /** mm between clips */ #[serde(default = "every")] pub every: f64, #[serde(default)] pub material: Option<String> }
fn every() -> f64 { 240.0 }
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Repeat { pub count: usize, #[serde(default)] pub step: V3, /** Degrees about the upright line through `about` per copy. */ #[serde(default)] pub turn: f64, #[serde(default)] pub about: V3 }

/// sRGB hex to linear, as glTF wants it.
fn hex(s: &str) -> Result<V3, String> {
    let h = s.trim_start_matches('#');
    if h.len() != 6 { return Err(format!("{s} is not a colour like #19e3ff")); }
    let mut o = [0.0; 3];
    for i in 0..3 { let v = u8::from_str_radix(h.get(2 * i..2 * i + 2).unwrap_or("x"), 16).map_err(|_| format!("{s} is not a colour like #19e3ff"))? as f64 / 255.0; o[i] = if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }; }
    Ok(o)
}
pub fn call(gen: &str, spec: &Value) -> Result<Made, Vec<String>> {
    fn read<T: serde::de::DeserializeOwned>(v: &Value) -> Result<T, Vec<String>> { serde_json::from_value(v.clone()).map_err(|e| vec![format!("the spec is not valid: {e}")]) }
    match gen {
        "run" => gen_run::make(&read(spec)?), "plate" => gen_plate::make(&read(spec)?), "turned" => gen_turned::make(&read(spec)?), "case" => gen_case::make(&read(spec)?), "body" => gen_body::make(&read(spec)?), "lamp" => gen_lamp::make(&read(spec)?), "cut" => crate::cuts::make(&read(spec)?),
        g if gen_kit::is_kit(g) => gen_kit::make(g, &read(spec)?),
        g if gen_script::is_script(g) => gen_script::make(g, spec),
        _ => Err(vec![format!("there is no generator {gen}; there are run, plate, turned, case, body, lamp, cut, {}, {}", gen_kit::names().join(", "), gen_script::names().join(", "))]),
    }
}
/// A bundle is several cables laid as one: each becomes a run of its own, and the scene keeps them side by side
/// at a fixed pitch for as long as they go the same way, holds them with shared clips, and lets each break out
/// to its own end. name -> (bundle, place in it, how many, gap between cables in mm)
fn bundles(s: &Scene) -> Result<(Scene, HashMap<String, (String, usize, usize, f64)>), Vec<String>> {
    let mut out = s.clone();
    out.items.clear();
    let mut of = HashMap::new();
    let mut bad = vec![];
    for it in &s.items {
        if it.gen != "bundle" { out.items.push(it.clone()); continue; }
        let Some(cables) = it.spec["cables"].as_array() else { bad.push(format!("{}: a bundle needs cables: [{{\"name\": ..., \"points\": [...]}}, ...]", it.name)); continue };
        if !(2..=6).contains(&cables.len()) { bad.push(format!("{}: a bundle holds 2 to 6 cables", it.name)); continue; }
        let gap = it.spec["gap"].as_f64().unwrap_or(1.0);
        if !(0.0..=20.0).contains(&gap) { bad.push(format!("{}: gap is 0 to 20 mm", it.name)); continue; }
        let mut common = it.spec.clone();
        if let Some(o) = common.as_object_mut() { o.remove("cables"); o.remove("gap"); o.entry("kind").or_insert(json!("cable")); }
        for (j, c) in cables.iter().enumerate() {
            let Some(name) = c["name"].as_str() else { bad.push(format!("{}: cable {j} needs a name", it.name)); continue };
            let mut spec = common.clone();
            spec["points"] = c["points"].clone();
            // the lead bends wide enough for every cable on the inside of its bends
            let r = common["radius"].as_f64().unwrap_or(1.0);
            if j == 0 { spec["min_bend"] = json!(4.0 * r + (cables.len() as f64 - 1.0) * (2.0 * r + gap)); }
            let mut x = it.clone();
            x.name = name.to_string();
            x.gen = "run".into();
            x.spec = spec;
            if let Some(m) = c["material"].as_str() { x.material = Some(m.to_string()); }
            of.insert(x.name.clone(), (it.name.clone(), j, cables.len(), gap));
            out.items.push(x);
        }
    }
    if bad.is_empty() { Ok((out, of)) } else { Err(bad) }
}

pub fn make(s: &Scene) -> Result<Made, Vec<String>> { assemble(s, true) }
/// The scene; `whole`: each item merged into one skin a material, else every part as its generator made it.
fn assemble(s: &Scene, whole_items: bool) -> Result<Made, Vec<String>> {
    let (s, bundle) = bundles(s)?;
    let s = &s;
    let mut bad = vec![];
    let mut mats: HashMap<&str, Material> = HashMap::new();
    for (n, m) in &s.materials {
        let c = |x: &Option<String>| x.as_deref().map(hex).transpose();
        match (c(&m.color), c(&m.glow)) {
            (Ok(a), Ok(g)) => { mats.insert(n, Material { name: Box::leak(format!("M_{n}").into_boxed_str()), color: a.unwrap_or([0.02; 3]), metallic: m.metallic, roughness: m.roughness.unwrap_or(0.4), emissive: g.unwrap_or([0.0; 3]), strength: if g.is_some() { m.strength.unwrap_or(5.0) } else { 0.0 }, of: "" }); }
            (a, g) => bad.extend([a.err(), g.err()].into_iter().flatten().map(|e| format!("material {n}: {e}"))),
        }
    }
    // lit details of a sub-assembly take the scene's own glow colour when nothing is said about them
    let glow = s.materials.iter().filter(|(_, m)| m.glow.is_some()).map(|(n, _)| n).min().and_then(|n| mats.get(n.as_str()).copied());
    let (mut parts, mut ports, mut motions, mut places, mut rows, mut traces) = (Vec::<Part>::new(), vec![], vec![], HashMap::<String, Xf>::new(), vec![], Vec::<AffinityTrace>::new());
    let mut item_motions: Vec<Vec<csg::Motion>> = vec![vec![]; s.items.len()];
    let mut item_separables: Vec<Vec<String>> = vec![vec![]; s.items.len()];
    let mut item_regions: Vec<HashMap<String, String>> = vec![HashMap::new(); s.items.len()];
    let mut sites: HashMap<String, (Site, String)> = HashMap::new();
    let mut owners: HashMap<String, Vec<([f64; 4], String)>> = HashMap::new();     // who took which part of a site
    let mut moved: Vec<String> = vec![];                                                  // items put at the nearest free place
    let mut runs: Vec<(usize, f64, Vec<V3>, [End; 2])> = vec![];        // for the check that no run goes through something
    let mut owner: Vec<usize> = vec![];                                // which item each part belongs to
    let mut range: HashMap<&str, std::ops::Range<usize>> = HashMap::new();
    let mut welds: Vec<V3> = vec![];                                    // where parts of an item run into each other
    let mut failed: std::collections::HashSet<String> = Default::default();   // refused items, so that what stands on them is not a second fault
    let mut faults = 0;
    let mut cable_ends: Vec<(String, [f64; 4], String)> = vec![];          // the places on sites that cable ends have taken
    let gens: HashMap<&str, &str> = s.items.iter().map(|i| (i.name.as_str(), i.gen.as_str())).collect();
    for (no, it) in s.items.iter().enumerate() {
        if bad.len() > faults { failed.insert(s.items[no - 1].name.clone()); faults = bad.len(); }
        let mut pick = |n: &String| { let m = mats.get(n.as_str()).copied(); if m.is_none() { bad.push(format!("{}: there is no material {n}", it.name)); } m };
        let (main, trim) = (it.material.as_ref().and_then(&mut pick), it.trim.as_ref().and_then(&mut pick));
        let paint: HashMap<&str, Material> = it.paint.iter().filter_map(|(k, v)| pick(v).map(|m| (k.as_str(), m))).collect();
        let base = match &it.on { None => Xf::ID, Some(p) => match places.get(p) { Some(f) => *f, None => { bad.push(format!("{}: there is no place {p} yet", it.name)); continue; } } };
        // a point may be given on a place or on a site, so that a run needs no coordinates
        let mut spec = it.spec.clone();
        // the space between this cable and one it runs beside
        let gap = bundle.get(&it.name).map(|b| b.3).or(spec["gap"].as_f64()).unwrap_or(3.0);
        if let Some(o) = spec.as_object_mut() { o.remove("gap"); }
        let mut hosts: Vec<String> = vec![];
        let mut ends = [End::Free; 2];
        let mut glands: Vec<(V3, V3, V3, f64)> = vec![];
        if it.gen == "run" { match route(&mut spec, &places, &sites, &ports, &mut hosts, &range, &parts, &mut glands, &gens, &mut cable_ends, &it.name) { Ok(e) => { ends = e; for (k, t, w) in cable_ends.iter().filter(|c| c.2 == it.name) { if let Some((site, _)) = sites.get_mut(k) { site.taken.push(*t); } owners.entry(k.clone()).or_default().push((*t, w.clone())); } }, Err(e) => { bad.push(format!("{}: {e}", it.name)); continue; } } }
        // a cable that would lie on one laid before it runs beside it instead: a lane on the surface, on the side it leaves to
        if it.gen == "run" && !runs.is_empty() {
            let host: Vec<&Part> = hosts.iter().filter_map(|h| range.get(h.as_str())).flat_map(|r| parts[r.clone()].iter()).collect();
            if let (Some(pts), false) = (spec["points"].as_array().map(|a| a.iter().filter_map(|v| serde_json::from_value::<V3>(v.clone()).ok()).collect::<Vec<V3>>()), host.is_empty()) {
                let r = spec["radius"].as_f64().unwrap_or(1.0);
                let mut pts = pts;
                let mine = bundle.get(&it.name).cloned();
                let group = |no: usize| bundle.get(&s.items[no].name).map(|b| b.0.clone());
                // a cable of a bundle: where it goes the way the first one goes, it is laid at its pitch beside it, point for point
                if let Some((g, j, _, gap)) = mine.clone().filter(|b| b.1 > 0) {
                    if let Some((_, ra, lead, _)) = runs.iter().find(|x| bundle.get(&s.items[x.0].name).is_some_and(|b| b.0 == g && b.1 == 0)) {
                        let normal = |q: V3| { let (c, n) = host.iter().map(|h| h.nearest(q)).min_by(|a, b| len(sub(a.0, q)).total_cmp(&len(sub(b.0, q)))).unwrap(); if dot(n, sub(q, c)) < 0.0 { mul(n, -1.0) } else { n } };
                        // the lead's side, carried along it so that it never flips
                        let mut side: Vec<V3> = vec![];
                        for i in 0..lead.len() { let t = unit(sub(lead[(i + 1).min(lead.len() - 1)], lead[i.saturating_sub(1)])); let mut sd = unit(cross(t, normal(lead[i]))); if let Some(l) = side.last() { if dot(sd, *l) < 0.0 { sd = mul(sd, -1.0); } } side.push(sd); }
                        let arc: Vec<f64> = std::iter::once(0.0).chain(lead.windows(2).scan(0.0, |a, w| { *a += len(sub(w[1], w[0])); Some(*a) })).collect();
                        let proj = |q: V3| (0..lead.len() - 1).map(|i| { let d = sub(lead[i + 1], lead[i]); let k = (dot(sub(q, lead[i]), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0); (len(sub(q, add(lead[i], mul(d, k)))), arc[i] + k * len(d)) }).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                        let pitch = ra + r + gap;
                        let reach = (j as f64 + 1.5) * pitch + 10.0;
                        let n = pts.len();
                        let hits: Vec<usize> = (1..n.saturating_sub(2)).filter(|&i| proj(pts[i]).0 < reach).collect();
                        if let (Some(&a), Some(&b)) = (hits.first(), hits.last()) {
                            // it joins and leaves the bundle at an easy slant, not with a step sideways
                            let ease = 4.0 * pitch + 4.0 * r;
                            let (sa, sb) = (proj(pts[a]).1, proj(pts[b]).1);
                            let (sa, sb) = if sb - sa > 3.0 * ease { (sa, sb - ease) } else { (sa, sb) };
                            let at = |sv: f64| { let i = arc.partition_point(|&x| x < sv).clamp(1, lead.len() - 1); let k = ((sv - arc[i - 1]) / (arc[i] - arc[i - 1]).max(1e-9)).clamp(0.0, 1.0); (lerp(lead[i - 1], lead[i], k), unit(lerp(side[i - 1], side[i], k))) };
                            // which side: the one it breaks out to, so that it never crosses the others; then the side it came from
                            let (qb, sdb) = at(sb);
                            let out_side = if b + 1 < n { dot(sub(pts[b + 1], qb), sdb) } else { 0.0 };
                            let (qa, sda) = at(sa);
                            let in_side = if a > 0 { dot(sub(pts[a - 1], qa), sda) } else { 0.0 };
                            let sg = if out_side.abs() > pitch { out_side.signum() } else if in_side.abs() > 0.5 { in_side.signum() } else { 1.0 };
                            let same = runs.iter().filter(|x| group(x.0).as_deref() == Some(g.as_str()) && bundle[&s.items[x.0].name].1 > 0).count();
                            let off = sg * (same as f64 + 1.0).min(j as f64) * pitch;
                            let step = (6.0 * r).max(20.0);
                            let k = (((sb - sa) / step).floor() as usize).max(1);
                            let laid: Vec<V3> = (0..=k).map(|q| { let (c, sd) = at(sa + (sb - sa) * q as f64 / k as f64); add(c, mul(sd, off)) }).collect();
                            pts = pts[..a].iter().copied().chain(laid).chain(pts[b + 1..].iter().copied()).collect();
                        }
                    }
                }
                let n = pts.len();
                // each earlier run's side, carried along it so that it never flips at a corner: the lane keeps one side all the way
                let sided: Vec<(f64, Vec<(V3, V3, V3)>)> = runs.iter().filter(|x| mine.is_none() || group(x.0) != mine.as_ref().map(|b| b.0.clone())).map(|(_, ra, path, _)| {
                    let mut out: Vec<(V3, V3, V3)> = vec![];
                    let mut last: Option<V3> = None;
                    for w in path.windows(2) {
                        let t = unit(sub(w[1], w[0]));
                        let (sp, sn) = host.iter().map(|h| h.nearest(w[0])).min_by(|a, b| len(sub(a.0, w[0])).total_cmp(&len(sub(b.0, w[0])))).unwrap();
                        let sn = if dot(sn, sub(w[0], sp)) < 0.0 { mul(sn, -1.0) } else { sn };
                        let mut side = unit(cross(t, sn));
                        if let Some(l) = last { if dot(side, l) < 0.0 { side = mul(side, -1.0); } }
                        last = Some(side);
                        out.push((w[0], t, side));
                    }
                    (*ra, out)
                }).collect();
                let near = |p: V3, a: &[(V3, V3, V3)]| -> Option<(V3, V3, V3)> { a.windows(2).map(|w| { let d = sub(w[1].0, w[0].0); let k = (dot(sub(p, w[0].0), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0); (add(w[0].0, mul(d, k)), w[0].1, w[0].2) }).min_by(|x, y| len(sub(x.0, p)).total_cmp(&len(sub(y.0, p)))) };
                for (ra, a) in &sided {
                    let need = ra + r + gap;
                    // which side: the side it breaks out to where they part, so that it never has to cross the other on the way out;
                    // where they part with no side to it, the side it was on when it came near
                    let hits: Vec<usize> = (2..n.saturating_sub(2)).filter(|&i| near(pts[i], a).map_or(false, |(q, _, _)| len(sub(pts[i], q)) < need)).collect();
                    let Some(&last) = hits.last() else { continue };
                    let k = {
                        let (q, _, side) = near(pts[last], a).unwrap();
                        let out = dot(sub(pts[last + 1], q), side);
                        let (qb, _, sb) = near(pts[hits[0] - 1], a).unwrap();
                        let came = dot(sub(pts[hits[0] - 1], qb), sb);
                        if out.abs() > need { out.signum() } else if came.abs() > 1.0 { came.signum() } else { 1.0 }
                    };
                    for &i in &hits {
                        let p = pts[i];
                        let (q, _, side) = near(p, a).unwrap();
                        let sn = unit(cross(side, near(p, a).unwrap().1));
                        let h = dot(sub(p, q), sn);
                        pts[i] = add(add(q, mul(side, k * need)), mul(sn, h));
                    }
                    // a turn next to the other run is cut short until the stretch after it clears that run: the inner lane turns first
                    for i in 1..n.saturating_sub(2) {
                        let clear = |pts: &[V3]| (1..10).all(|s| { let c = lerp(pts[i], pts[i + 1], s as f64 / 10.0); near(c, a).map_or(true, |(q, _, _)| len(sub(c, q)) >= need - 0.5) });
                        if clear(&pts) { continue; }
                        // the inner lane turns sooner, the outer one later: try both, keep the smaller move that clears
                        let back = unit(sub(pts[i - 1], pts[i]));
                        let room = 0.6 * len(sub(pts[i - 1], pts[i]));
                        let start = pts[i];
                        let found = (1..=(3.0 * need).ceil() as usize).flat_map(|m| [m as f64, -(m as f64)]).filter(|m| *m <= room).find(|m| { let mut t = pts.clone(); t[i] = add(start, mul(back, *m)); clear(&t) });
                        if let Some(m) = found { pts[i] = add(start, mul(back, m)); }
                    }
                }
                // a lane on the inside of a bend is shorter: points that came too close together go
                let mut kept: Vec<V3> = vec![pts[0]];
                for i in 1..pts.len() - 1 { if len(sub(pts[i], kept[kept.len() - 1])) >= 4.2 * r && len(sub(pts[i], pts[pts.len() - 1])) >= 4.2 * r { kept.push(pts[i]); } }
                kept.push(pts[pts.len() - 1]);
                let pts = kept;
                if std::env::var("H3D_ROUTE").is_ok() { eprintln!("lanes {} {:?}", it.name, pts.iter().map(|p| p.map(|v| v.round())).collect::<Vec<_>>()); }
                spec["points"] = json!(pts);
            }
        }
        // fill: the room the item is given on its site, w x h mm
        let room = match (&it.fill, &it.to) {
            (Some(f), Some(key)) => {
                if !(0.1..=1.0).contains(f) { bad.push(format!("{}: fill must be 0.1 to 1", it.name)); continue; }
                let Ok((k, cell)) = crate::slots::parse(key) else { bad.push(format!("{}: {key} is not a site or cell", it.name)); continue };
                match sites.get(&k) {
                    Some((st, _)) => {
                        let a = match &cell { Some(c) => match crate::slots::area(c, st.size, &k) { Ok(a) => a, Err(e) => { bad.push(format!("{}: {e}", it.name)); continue } }, None => [0.0, 0.0, 1.0, 1.0] };
                        let g = it.grid.unwrap_or([1, 1]);
                        Some([f * (a[2] - a[0]) * st.size[0] / g[0] as f64, f * (a[3] - a[1]) * st.size[1] / g[1] as f64])
                    }
                    None => None,                                   // the site check below says what is wrong
                }
            }
            (Some(_), None) => { bad.push(format!("{}: fill needs to: a site or cell", it.name)); continue }
            _ => None,
        };
        let flat = it.gen == "plate" || it.gen == "cut" || gen_kit::is_kit(&it.gen);
        if let (Some(r), true) = (room, flat) {
            // a flat thing takes the shape of the cell, or keeps the proportions it was given and grows or shrinks to fit
            let size = match spec.get("size").and_then(|v| serde_json::from_value::<[f64; 2]>(v.clone()).ok()) {
                Some([w, h]) if w > 0.0 && h > 0.0 => { let k = (r[0] / w).min(r[1] / h); [w * k, h * k] }
                _ => r,
            };
            let q = (it.turn[2].to_radians().sin()).abs() > 0.7;    // turned a quarter on the wall: width and height swap
            spec["size"] = json!(if q { [size[1], size[0]] } else { size });
        }
        let made = match call(&it.gen, &spec) { Ok(m) => m, Err(e) => { bad.extend(e.into_iter().map(|x| format!("{}: {x}", it.name))); continue; } };
        let made = match (room, flat) {
            (Some(r), false) => {
                let t = Xf::turn(it.turn);
                let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
                for p in &made.parts { for v in &p.v { let q = t.p(*v); for i in 0..2 { lo[i] = lo[i].min(q[i]); hi[i] = hi[i].max(q[i]); } } }
                let k = (r[0] / (hi[0] - lo[0])).min(r[1] / (hi[1] - lo[1]));
                let mut m = made;
                m.apply(&Xf { x: [k, 0.0, 0.0], y: [0.0, k, 0.0], z: [0.0, 0.0, k], t: [0.0; 3] });
                for q in &mut m.sites { q.size = q.size.map(|v| v * k); q.at.x = unit(q.at.x); q.at.y = unit(q.at.y); q.at.z = unit(q.at.z); q.taken.iter_mut().for_each(|t| *t = t.map(|v| v * k)); }
                for q in &mut m.frames { q.1.x = unit(q.1.x); q.1.y = unit(q.1.y); q.1.z = unit(q.1.z); }
                for q in &mut m.ports { q.dir = unit(q.dir); q.radius *= k; q.size *= k; }
                m
            }
            _ => made,
        };
        // fixings: the turn is baked in first, so that they sit on its top as it will lie
        let style = it.fix.clone().or(if it.gen == "plate" && it.to.is_some() { Some("screws".into()) } else { None });
        let mut baked = false;
        let made = match (style, &it.to) {
            (Some(st), Some(_)) if st != "none" => {
                let mut m = made;
                m.apply(&Xf::turn(it.turn));
                baked = true;
                match gen_mount::fix::fix(&st, &mut m.parts, it.gen == "plate") { Ok(()) => m, Err(e) => { bad.push(format!("{}: {e}", it.name)); continue } }
            }
            (Some(st), None) if st != "none" => { bad.push(format!("{}: fix needs to: a site or cell", it.name)); continue }
            _ => made,
        };
        let kit = gen_kit::is_kit(&it.gen) || it.gen == "lamp";
        if kit { if let Some(k) = paint.keys().find(|k| !gen_kit::ROLES.contains(k)) { bad.push(format!("{}: paint names a role {k} that is not there; roles are {}", it.name, gen_kit::ROLES.join(", "))); } }
        else { for k in paint.keys() { if !made.parts.iter().any(|p| p.name == *k) { bad.push(format!("{}: paint names a part {k} that is not there; parts are {}", it.name, made.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))); } } }
        // on a site: work out every spot, check that it fits and that nothing else is there
        let mut spots: Vec<Xf> = vec![];
        let mut spot_traces: Vec<(String, String, [f64; 2], [f64; 4], [f64; 2])> = vec![];
        let mut host_item: Option<String> = None;
        if let Some(key) = &it.to {
            if it.gen == "run" { bad.push(format!("{}: a run goes along sites with its points, as in {{\"to\": \"box.front\", \"pos\": [0.2, 0.5]}}", it.name)); continue; }
            let (key, cell) = match crate::slots::parse(key) { Ok(x) => x, Err(e) => { bad.push(format!("{}: {e}", it.name)); continue } };
            let key = &key;
            let Some((site, hi_)) = sites.get_mut(key) else { let h = key.split('.').next().unwrap_or(""); bad.push(if failed.contains(h) { format!("{}: waits for {h}, which was refused", it.name) } else { format!("{}: {}", it.name, no_site(key, &sites, &range)) }); continue };
            host_item = Some(hi_.clone());
            let turned = if baked { Xf::ID } else { Xf::turn(it.turn) };
            let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
            for p in &made.parts { for v in &p.v { let q = turned.p(*v); for i in 0..3 { lo[i] = lo[i].min(q[i]); hi[i] = hi[i].max(q[i]); } } }
            let (hx, hy, mx, my) = ((hi[0] - lo[0]) / 2.0, (hi[1] - lo[1]) / 2.0, (hi[0] + lo[0]) / 2.0, (hi[1] + lo[1]) / 2.0);
            let g = it.grid.unwrap_or([1, 1]);
            let slot = match &cell { Some(c) => match crate::slots::area(c, site.size, key) { Ok(a) => Some(a), Err(e) => { bad.push(format!("{}: {e}", it.name)); continue } }, None => None };
            let a = it.area.or(slot).unwrap_or([0.0, 0.0, 1.0, 1.0]);
            if g[0] * g[1] == 0 || g[0] * g[1] > 600 { bad.push(format!("{}: grid must make 1 to 600 copies", it.name)); continue; }
            let mut wrong = None;
            for r in 0..g[1] { for c in 0..g[0] {
                let q = match it.pos.or(if it.grid.is_none() { slot.map(|a| [(a[0] + a[2]) / 2.0, (a[1] + a[3]) / 2.0]) } else { None }) { Some(p) if it.grid.is_none() => p, _ => [a[0] + (a[2] - a[0]) * (c as f64 + 0.5) / g[0] as f64, a[1] + (a[3] - a[1]) * (r as f64 + 0.5) / g[1] as f64] };
                let (mut x, mut y) = ((q[0] - 0.5) * site.size[0], (q[1] - 0.5) * site.size[1]);
                // one item asked for a taken place: it goes to the nearest free one, and the report says where
                if it.grid.is_none() && !site.free(x, y, hx, hy) {
                    if let Some(f) = site.nearest_free(x, y, hx, hy) {
                        moved.push(format!("{} on {key}: pos [{:.2}, {:.2}] was taken, put at the nearest free place, pos [{:.2}, {:.2}]", it.name, q[0], q[1], f[0], f[1]));
                        (x, y) = ((f[0] - 0.5) * site.size[0], (f[1] - 0.5) * site.size[1]);
                    }
                }
                if !site.free(x, y, hx, hy) && wrong.is_none() {
                    let why = if 2.0 * hx > site.size[0] || 2.0 * hy > site.size[1] { format!("it is {:.0} x {:.0} mm and the site only {:.0} x {:.0}; make it smaller", 2.0 * hx, 2.0 * hy, site.size[0], site.size[1]) }
                        else if it.grid.is_none() && site.nearest_free(x, y, hx, hy).is_none() {
                            match (1..20).map(|i| 1.0 - 0.05 * i as f64).find_map(|k| site.nearest_free(x, y, k * hx, k * hy).map(|f| (k, f))) {
                                Some((k, f)) => format!("no place on this site is free for {:.0} x {:.0} mm; in this shape at most {:.0} x {:.0} mm fits, at pos [{:.2}, {:.2}]", 2.0 * hx, 2.0 * hy, 2.0 * k * hx, 2.0 * k * hy, f[0], f[1]),
                                None => "this site is full; use another".into() } }
                        else if let (Some(f), None) = (site.nearest_free(x, y, hx, hy), it.grid) { format!("there is no room at pos [{:.2}, {:.2}] (edge, hinge, lock or another item); the nearest free place is pos [{:.2}, {:.2}]", q[0], q[1], f[0], f[1]) }
                        else { format!("copy {c},{r} has no room at [{:.2}, {:.2}]; it needs {:.0} x {:.0} mm; use fewer or smaller copies, or an area that is free", q[0], q[1], 2.0 * hx, 2.0 * hy) };
                    wrong = Some(why);
                }
                let rect = [x - hx, y - hy, x + hx, y + hy];
                site.taken.push(rect);
                owners.entry(key.clone()).or_default().push((rect, it.name.clone()));
                spots.push(site.at.after(&Xf::shift([x - mx, y - my, -lo[2] - 0.3])).after(&turned));
                spot_traces.push((key.clone(), it.gen.clone(), [(x / site.size[0]) + 0.5, (y / site.size[1]) + 0.5], rect, [2.0 * hx, 2.0 * hy]));
            } }
            if let Some(w) = wrong { bad.push(format!("{} on {key}: {w}", it.name)); continue; }
        }
        let own = Xf::shift(it.at).after(&Xf::face(it.face.unwrap_or([0.0, 0.0, 1.0]))).after(&Xf::turn(it.turn));
        let one = Repeat { count: 1, step: [0.0; 3], turn: 0.0, about: [0.0; 3] };
        let many = Repeat { count: spots.len(), step: [0.0; 3], turn: 0.0, about: [0.0; 3] };
        let rep = if spots.is_empty() { it.repeat.as_ref().unwrap_or(&one) } else { &many };
        if rep.count == 0 || rep.count > 1000 { bad.push(format!("{}: repeat count must be 1 to 1000", it.name)); continue; }
        let first = parts.len();
        for k in 0..rep.count {
            let kf = k as f64;
            let round = Xf::shift(rep.about).after(&Xf::turn([0.0, 0.0, rep.turn * kf])).after(&Xf::shift(mul(rep.about, -1.0)));
            let f = if spots.is_empty() { base.after(&Xf::shift(mul(rep.step, kf))).after(&round).after(&own) } else { spots[k] };
            let tag = if rep.count > 1 { format!("{}{k}", it.name) } else { it.name.clone() };
            let mut f = f;
            if let Some(h) = &it.snap {
                let Some(host) = range.get(h.as_str()) else { bad.push(format!("{}: snap names {h}, which is not there yet", it.name)); continue };
                // shoot from the item's foot against the way it faces, and from outside, and take the nearest surface
                let (o, d) = (f.t, mul(f.dir([0.0, 0.0, 1.0]), -1.0));
                let best = parts[host.clone()].iter().flat_map(|p| [(p.shoot(o, d), 1.0), (p.shoot(o, mul(d, -1.0)), -1.0)]).filter_map(|(x, s)| x.map(|(t, _)| t * s)).min_by(|a: &f64, b| a.abs().total_cmp(&b.abs()));
                match best { Some(t) if t.abs() < 400.0 => f.t = add(o, mul(d, t + 0.3)), _ => bad.push(format!("{}: there is nothing of {h} behind or before it to snap to; move it in front of a surface of {h} and let it face away from that surface", it.name)) }
            }
            let mut m = Made { parts: made.parts.clone(), ports: made.ports.clone(), frames: made.frames.clone(), sites: made.sites.clone(), path: made.path.clone(), motions: made.motions.clone(), traces: made.traces.clone(), report: made.report.clone() };
            m.apply(&f);
            for mut tr in m.traces.drain(..) {
                tr.step = traces.len() + 1;
                tr.child = format!("{tag}.{}", tr.child);
                tr.host_endpoint = format!("{tag}.{}", tr.host_endpoint);
                traces.push(tr);
            }
            if let Some((ref skey, ref cgen, uv, rect, fp)) = spot_traces.get(k) {
                let host_fp = sites.get(skey).map(|(sq, _)| sq.size);
                traces.push(AffinityTrace {
                    step: traces.len() + 1,
                    op: "on_site".into(),
                    child: tag.clone(),
                    child_gen: cgen.clone(),
                    child_endpoint: "base".into(),
                    host_endpoint: skey.clone(),
                    kind: "site_mount".into(),
                    gender_pair: "child->site".into(),
                    child_size: fp[0].min(fp[1]),
                    host_size: host_fp.map(|s| s[0].min(s[1])).unwrap_or(0.0),
                    size_delta_pct: 0.0,
                    child_footprint: Some(*fp),
                    host_footprint: host_fp,
                    child_bolt_span: None,
                    bolt_margin_mm: None,
                    flange_margin_mm: host_fp.map(|s| [0.5 * (s[0] - fp[0]), 0.5 * (s[1] - fp[1])]),
                    world_pos: f.t,
                    host_dir: unit(f.dir([0.0, 0.0, 1.0])),
                    roll_deg: it.turn[2],
                    site_uv: Some(*uv),
                    taken_rect: Some(*rect),
                });
            }
            welds.extend(joins(&made.report).into_iter().map(|p| f.p(p)));
            if it.gen == "cut" {
                // a cut lies with z = 0 on the surface: it was set down on its deepest point, so it goes back in by that much; then it is taken out of the host
                let Some(h) = &host_item else { bad.push(format!("{}: a cut needs to: a site or cell of the item it cuts", it.name)); continue };
                let d = -bounds(&made.parts).0[2] - 0.3;
                m.apply(&Xf::shift(mul(f.dir([0.0, 0.0, 1.0]), -d)));
                let (cutters, keep): (Vec<Part>, Vec<Part>) = std::mem::take(&mut m.parts).into_iter().partition(|p| p.name.starts_with("cutter"));
                m.parts = keep;
                let Some(r) = range.get(h.as_str()).cloned() else { bad.push(format!("{}: {h} is not there yet", it.name)); continue };
                let (c0, c1) = bounds(&cutters);
                let mut hit = false;
                for i in r {
                    let (p0, p1) = parts[i].bounds();
                    if (0..3).any(|k| p1[k] < c0[k] || p0[k] > c1[k]) || parts[i].name.contains("_mount_") { continue; }
                    match csg::cut(&parts[i], &cutters) { Ok(q) => { if q.v.len() != parts[i].v.len() || q.t.len() != parts[i].t.len() { hit = true; } parts[i] = q; } Err(e) => bad.push(format!("{}: the cut failed on {}: {e}", it.name, parts[i].name)) }
                }
                if !hit { bad.push(format!("{}: cuts nothing of {h}; is it on {h}'s surface?", it.name)); }
            }
            // a run that follows sites is mounted on them by itself
            let auto = Mount { to: None, style: None, every: every(), material: None };
            let mt = it.mount.as_ref().or(if hosts.is_empty() { None } else { Some(&auto) });
            if let Some(mt) = mt {
                let to: Vec<String> = match &mt.to { Some(t) => vec![t.clone()], None => hosts.clone() };
                let mut host: Vec<&Part> = vec![];
                for t in &to { match range.get(t.as_str()) { Some(r) => host.extend(&parts[r.clone()]), None => bad.push(format!("{}: mount names {t}, which is not there yet", it.name)) } }
                if host.is_empty() { bad.push(format!("{}: mount needs \"to\": the item that holds it", it.name)); continue; }
                // a bundle is clipped once all its cables are laid: by its last cable, for all of them
                let mine = bundle.get(&it.name).cloned();
                let members: Vec<(Vec<V3>, usize, [End; 2])> = match &mine {
                    None => vec![(m.path.clone(), no, ends)],
                    Some((_, j, count, _)) if j + 1 < *count => vec![],
                    Some((g, _, _, _)) => runs.iter().filter(|x| bundle.get(&s.items[x.0].name).is_some_and(|b| &b.0 == g)).map(|x| (x.2.clone(), x.0, x.3)).chain([(m.path.clone(), no, ends)]).collect(),
                };
                let all: Vec<Vec<V3>> = members.iter().map(|x| x.0.clone()).collect();
                let got: Result<Vec<Part>, String> = members.iter().enumerate().map(|(i, (path, who, e))| {
                    let others: Vec<Vec<V3>> = if mine.is_some() { all.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, p)| p.clone()).collect() } else { vec![] };
                    clips(path, &s.items[*who], &host, mt.every, mt.style, *e, &others, i == 0).map(|c| c.into_iter().map(|mut p| { p.name = format!("{}{}", if i == 0 { String::new() } else { format!("c{i}") }, p.name); p }).collect::<Vec<_>>())
                }).collect::<Result<Vec<_>, _>>().map(|v| v.concat());
                match got { Ok(c) => { let x = mt.material.as_ref().or(it.trim.as_ref()).and_then(|n| mats.get(n.as_str()).copied()); m.parts.extend(c.into_iter().map(|mut p| { if let (Some(x), false) = (x, p.name == "screw") { p.material = x; } p })); } Err(e) => bad.push(format!("{}: {e}", it.name)) }
            }
            for (at, n, d, o) in &glands { for (i, mut g) in gen_mount::elbow(spec["radius"].as_f64().unwrap_or(1.0), f.p(*at), f.dir(*n), f.dir(*d), *o).into_iter().enumerate() { g.name = format!("mount_gland_{}{i}", g.name); m.parts.push(g); } }
            if it.gen == "run" { runs.push((no, spec["radius"].as_f64().unwrap_or(1.0), m.path.clone(), ends)); }
            // a part named after the first with a suffix (frame_weld_..) is part of the body: it takes the item's material
            let body = m.parts.first().map(|p| format!("{}_", p.name)).unwrap_or_default();
            for (i, p) in m.parts.iter_mut().enumerate() {
                let role = p.name.split('_').next().unwrap_or("");
                let i = if !kit && i > 0 && !body.is_empty() && p.name.starts_with(&body) { 0 } else { i };
                if let Some(x) = if kit { paint.get(role).copied().or(match role { "body" => main, "metal" => trim, "light" => glow, _ => None }) } else { paint.get(p.name.as_str()).copied() }.or(if kit { None } else if i == 0 { main } else if p.name.starts_with("mount") { None } else { trim }) { p.material = x; }
                p.name = format!("{tag}_{}", p.name);
            }
            for q in &mut m.ports { q.name = format!("{tag}_{}", q.name); }
            for mo in &mut m.motions { mo.parts = mo.parts.iter().map(|pn| format!("{tag}_{pn}")).collect(); }
            for sp in m.separables() { item_separables[no].push(format!("{tag}_{sp}")); }
            for (pn, reg) in m.regions() { item_regions[no].insert(format!("{tag}_{pn}"), reg); }
            for q in &m.sites { let mut q = q.clone(); q.name = format!("{tag}.{}", q.name); sites.insert(q.name.clone(), (q, it.name.clone())); }
            for (n, x) in &m.frames { places.insert(format!("{tag}.{n}"), *x); }
            parts.extend(m.parts); ports.extend(m.ports); item_motions[no].extend(m.motions.clone()); motions.extend(m.motions);
        }
        owner.resize(parts.len(), no);
        range.insert(&it.name, first..parts.len());
        let (lo, hi) = if parts.len() > first { bounds(&parts[first..]) } else { ([0.0; 3], [0.0; 3]) };
        let r1 = |x: f64| (x * 10.0).round() / 10.0;
        rows.push(json!({"name": it.name, "gen": it.gen, "copies": rep.count, "box": [lo.map(r1), hi.map(r1)], "triangles": made.parts.iter().map(|p| p.t.len()).sum::<usize>() * rep.count}));
    }
    if !bad.is_empty() { return Err(bad); }
    let through = goes_through(s, &parts, &owner, &runs);
    if s.strict && !through.is_empty() { return Err(through); }
    let (loose, pairs) = holds_together(s, &parts, &owner);
    if s.strict && !loose.is_empty() { return Err(loose); }
    // the parts of one item are one rigid thing: it leaves here with one skin a material per motion group, and nothing buried under it
    let (mut whole, mut apart) = (vec![], vec![]);
    let mut final_motions = vec![];
    let mut final_regions: HashMap<String, String> = HashMap::new();
    let moves: Vec<bool> = s.items.iter().map(|i| gen_script::moves(&i.gen)).collect();
    let mut left = parts.into_iter().zip(owner.iter().copied()).peekable();
    while let Some((p, no)) = left.next() {
        let mut of = vec![p];
        while let Some((p, _)) = left.next_if(|x| x.1 == no) { of.push(p); }
        let legacy_moves = moves[no] && item_motions[no].is_empty();
        if whole_items && !legacy_moves {
            let mr = csg::merge_with_identity(of, &item_motions[no], &item_separables[no], &item_regions[no])
                .map_err(|e| vec![format!("{}: {e}", s.items[no].name)])?;
            whole.extend(mr.parts);
            apart.extend(mr.not_merged);
            welds.extend(mr.seams);
            final_motions.extend(mr.motions);
            final_regions.extend(mr.regions);
        } else {
            csg::validate_motions(&of, &item_motions[no]).map_err(|e| vec![format!("{}: {e}", s.items[no].name)])?;
            whole.extend(of);
            final_motions.extend(item_motions[no].clone());
            final_regions.extend(item_regions[no].clone());
        }
    }
    let _ = motions;
    let mut m = finish(whole, ports, vec![])?;
    m.motions = final_motions;
    m.sites = sites.values().map(|(q, _)| q.clone()).collect();
    m.sites.sort_by(|a, b| a.name.cmp(&b.name));
    m.traces = traces;
    if !m.traces.is_empty() { m.report["affinity_traces"] = json!(m.traces); }
    if !final_regions.is_empty() { m.report["_regions"] = json!(final_regions); }
    m.report["not_merged"] = json!(apart);
    m.report["joins"] = json!(welds);
    m.report["loose"] = json!(loose);
    m.report["moved"] = json!(moved);
    m.report["through"] = json!(through);
    m.report["contacts"] = json!(pairs);
    m.report["hovering_on_purpose"] = json!(s.items.iter().filter_map(|i| i.hover.as_ref().map(|w| format!("{}: {w}", i.name))).collect::<Vec<_>>());
    m.report["items"] = json!(rows);
    let mut lines: Vec<String> = sites.values().filter(|(q, _)| q.size[0] >= 30.0 && q.size[1] >= 30.0 && !q.name.split('.').next().unwrap_or("").chars().last().is_some_and(|c| c.is_ascii_digit()))
        .map(|(q, _)| crate::slots::line(q, owners.get(&q.name).map(|v| v.as_slice()).unwrap_or(&[]))).collect();
    lines.sort();
    m.report["slots"] = json!(lines);
    m.report["sites"] = sites.values().map(|(q, _)| (q.name.clone(), json!(q.size.map(f64::round)))).collect::<serde_json::Map<_, _>>().into();
    let n = m.parts.len();
    m.report["parts"] = json!(n);
    m.report.as_object_mut().unwrap().remove("ports");
    Ok(m)
}
/// Where a generator welded its own parts together, from its report.
pub fn joins(report: &Value) -> Vec<V3> { serde_json::from_value(report["joins"].clone()).unwrap_or_default() }
fn names(sites: &HashMap<String, (Site, String)>) -> String {
    let mut n: Vec<String> = sites.values().map(|(s, _)| format!("{} {:.0}x{:.0}", s.name, s.size[0], s.size[1])).collect();
    n.sort();
    let big: Vec<String> = sites.values().filter(|(s, _)| s.size[0] * s.size[1] > 300.0).map(|(s, _)| format!("{} {:.0}x{:.0}", s.name, s.size[0], s.size[1])).collect();
    if big.len() >= 3 { n.retain(|x| big.contains(x)); }
    n.truncate(30);
    n.join(", ")
}
fn no_site(key: &str, sites: &HashMap<String, (Site, String)>, range: &HashMap<&str, std::ops::Range<usize>>) -> String {
    let h = key.split('.').next().unwrap_or("");
    let mut own: Vec<String> = sites.values().filter(|(_, i)| i == h).map(|(s, _)| format!("{} {:.0}x{:.0}", s.name, s.size[0], s.size[1])).collect();
    own.sort();
    own.truncate(20);
    if !own.is_empty() { format!("there is no site {key}; {h} offers only {}", own.join(", ")) }
    else if range.contains_key(h) { format!("there is no site {key}; {h} offers none (a plate with bars and a turned piece without a flat top have no top). Put a plain plate there to build on") }
    else { format!("there is no site {key}; sites are {}", names(sites)) }
}
/// Where an end of a run is: on a surface, plugged into something, or free.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End { Site, Into, Free }
/// The line where two surfaces, both moved outwards, meet, at the height of `keep`. `a` and `b` are outward directions, `pa` and `pb` points of them.
fn edge(a: V3, pa: V3, b: V3, pb: V3, keep: V3) -> V3 {
    let (da, db, c) = (dot(a, pa), dot(b, pb), dot(a, b));
    let k = 1.0 / (1.0 - c * c);
    let base = add(mul(a, (da - db * c) * k), mul(b, (db - da * c) * k));
    let u = unit(cross(a, b));
    add(base, mul(u, dot(u, sub(keep, base))))
}
/// Turns points on sites, places and ports into coordinates, and leads the run round the edges where it changes from one surface to the next:
/// along the cut corner between them where the item has one, so that it never swings away from what carries it.
fn route(spec: &mut Value, places: &HashMap<String, Xf>, sites: &HashMap<String, (Site, String)>, ports: &[Port], hosts: &mut Vec<String>, range: &HashMap<&str, std::ops::Range<usize>>, parts: &[Part], glands: &mut Vec<(V3, V3, V3, f64)>, gens: &HashMap<&str, &str>, taken: &mut Vec<(String, [f64; 4], String)>, name: &str) -> Result<[End; 2], String> {
    let mut into: Vec<(usize, String, Option<[f64; 2]>)> = vec![];         // ends that go into a surface: the site, and the place if one was named
    let r = spec["radius"].as_f64().unwrap_or(1.0);
    let off = spec.as_object_mut().and_then(|o| o.remove("off")).and_then(|v| v.as_f64()).unwrap_or(1.5 * r + 6.0);
    let Some(ps) = spec.get("points").and_then(Value::as_array).cloned() else { return Ok([End::Free; 2]) };
    let mut out: Vec<V3> = vec![];
    let mut ends: Vec<End> = vec![];
    let mut last: Option<(&Site, &String, f64)> = None;                 // the surface the run is on
    for q in ps {
        let vec = |v: &Value| serde_json::from_value::<V3>(v.clone()).map_err(|_| format!("{v} is not [x, y, z]"));
        let mut here = None;
        let mut lead = None;                                              // a port lets the run out straight, along its own direction
        let (mut p, e) = if let Some(k) = q.get("to").and_then(Value::as_str) {
            let (k, cell) = crate::slots::parse(k)?;
            let k = k.as_str();
            let Some((s, item)) = sites.get(k) else { return Err(no_site(k, sites, range)) };
            let mid = match &cell { Some(c) => { let a = crate::slots::area(c, s.size, k)?; Some([(a[0] + a[2]) / 2.0, (a[1] + a[3]) / 2.0]) } None => None };
            let u: [f64; 2] = serde_json::from_value(q["pos"].clone()).ok().or(mid).ok_or_else(|| format!("a point on {k} needs \"pos\": [0 to 1, 0 to 1] or a cell, as in {k}:2,2"))?;
            if u.iter().any(|x| !(-0.001..=1.001).contains(x)) { return Err(format!("pos {u:?} on {k} must lie between 0 and 1")); }
            if !hosts.contains(item) { hosts.push(item.clone()); }
            let o = q.get("off").and_then(Value::as_f64).unwrap_or(off);
            here = Some((s, item, o));
            (s.at.p([(u[0] - 0.5) * s.size[0], (u[1] - 0.5) * s.size[1], o]), End::Site)
        } else if let Some(k) = q.get("into").and_then(Value::as_str) { // an end that plugs into a surface
            let (k, cell) = crate::slots::parse(k)?;
            let k = k.as_str();
            let Some((s, _)) = sites.get(k) else { return Err(no_site(k, sites, range)) };
            let mid = match &cell { Some(c) => { let a = crate::slots::area(c, s.size, k)?; Some([(a[0] + a[2]) / 2.0, (a[1] + a[3]) / 2.0]) } None => None };
            let want: Option<[f64; 2]> = serde_json::from_value(q["pos"].clone()).ok().or(mid);
            let u = want.unwrap_or([0.5, 0.5]);
            let (it_, o) = (&sites.get(k).unwrap().1, off);
            // a cable ends on something it serves: a lamp, a box, a plate; never in the bare skin of a body or a case
            if matches!(gens.get(it_.as_str()).copied(), Some("body" | "case" | "cut")) {
                let near: Vec<&str> = sites.iter().filter(|(_, (_, i))| !matches!(gens.get(i.as_str()).copied(), Some("body" | "case" | "cut" | "run"))).map(|(n, _)| n.as_str()).filter(|n| n.ends_with(".top")).collect();
                return Err(format!("{k}: a run ends on what it serves (a lamp's port, a box or a plate), not in the skin of {it_}; put a plate there or end it on {}", if near.is_empty() { "a plate you add".into() } else { near.join(", ") }));
            }
            here = Some((s, it_, o));
            into.push((out.len(), k.to_string(), want));
            (s.at.p([(u[0] - 0.5) * s.size[0], (u[1] - 0.5) * s.size[1], o]), End::Into)
        } else if let Some(k) = q.get("port").and_then(Value::as_str) {
            let Some(x) = ports.iter().find(|x| x.name == k) else { return Err(format!("there is no port {k}; if the item it belongs to was refused, mend that item first")) };
            lead = Some(add(x.pos, mul(unit(x.dir), 8.0 * r + 14.0)));
            (x.pos, End::Into)
        } else if let Some(k) = q.get("on").and_then(Value::as_str) {
            let Some(f) = places.get(k) else { return Err(format!("there is no place {k} yet")) };
            (f.p(vec(&q["at"])?), End::Free)
        } else { (vec(&q)?, End::Free) };
        if let (Some((sa, ia, oa)), Some((sb, ib, ob))) = (last, here) {
            let (a, b, p0) = (sa.at.z, sb.at.z, out[out.len() - 1]);
            let (pa, pb) = (sa.at.p([0.0, 0.0, oa]), sb.at.p([0.0, 0.0, ob]));
            if dot(a, b) < -0.95 { return Err("it jumps to the opposite side; add a point on the surface between them".into()); }
            if len(cross(a, b)) > 0.2 {
                let between = |s: &Site| { let c = s.at.z; dot(c, a).min(dot(c, b)) - dot(a, b) };
                // the corner between them: the one of this item that faces between the two and lies nearest the line where they would meet;
                // a round corner's site is only the narrow flat at its middle, so nearness counts against the sides, not against its own width
                let sharp = edge(a, pa, b, pb, p0);
                let reach = 0.3 * if ia == ib { sa.size[0].min(sb.size[0]) } else { sa.size[0] }.max(60.0);   // a site on a plate says nothing of the corner of the body under it
                let corner = sites.values().filter(|(_, i)| i == ia && i == ib).map(|(s, _)| s).filter(|s| between(s) > 0.1)
                    .map(|s| { let d = sub(s.at.p([0.0, 0.0, off]), sharp); let u = unit(cross(a, b)); (len(sub(d, mul(u, dot(u, d)))), s) })
                    .filter(|(d, s)| *d < reach && { let h = dot(sub(sharp, s.at.t), s.at.y); h.abs() <= s.size[1] / 2.0 + 2.0 * off })
                    .min_by(|x, y| x.0.total_cmp(&y.0).then(x.1.name.cmp(&y.1.name))).map(|x| x.1);
                let way = match corner {
                    Some(c) => { let pc = c.at.p([0.0, 0.0, off]); let e = edge(a, pa, c.at.z, pc, p0); vec![e, edge(c.at.z, pc, b, pb, e)] }
                    // no corner site (a round corner too narrow to build on): follow the item's own surface round it, at the run's distance
                    None => {
                        let host = range.get(ia.as_str()).map(|r| &parts[r.clone()]).unwrap_or(&[]);
                        let along = |t: f64| -> Option<V3> {
                            let n = unit(add(mul(a, 1.0 - t), mul(b, t)));
                            let inner = sub(sharp, mul(unit(add(a, b)), reach));     // about where a round corner's middle is: rays from there meet it square
                            let from = add(inner, mul(n, 600.0));
                            // off the surface along its own normal where the ray meets it, so the run keeps its distance on the curve too
                            host.iter().filter_map(|q| q.shoot(from, mul(n, -1.0))).min_by(|x, y| x.0.total_cmp(&y.0)).map(|(d, m)| { let m = if dot(m, n) < 0.0 { mul(m, -1.0) } else { m }; add(add(from, mul(n, -d)), mul(m, off)) })
                        };
                        let arc: Option<Vec<V3>> = (0..=8).map(|k| along(k as f64 / 8.0)).collect();
                        // thin it to points 4.2 radii apart, keeping both ends: they are where it meets the flat sides
                        arc.map(|a| { let mut o = vec![a[0]]; for &q in &a[1..a.len() - 1] { if len(sub(q, o[o.len() - 1])) > 4.2 * r && len(sub(q, a[a.len() - 1])) > 4.2 * r { o.push(q); } } o.push(a[a.len() - 1]); o }).unwrap_or_else(|| vec![sharp])
                    }
                };
                // a point right at the edge leaves no room to bend: it moves back from the edge on its own surface
                let back = |q: V3, e: V3, n: V3, other: V3| { let d = unit(sub(mul(n, dot(n, other)), other)); let have = dot(sub(q, e), d); if have < 6.0 * r { add(q, mul(d, 6.0 * r - have)) } else { q } };
                let near = out.len() - 1;
                out[near] = back(p0, way[0], a, corner.map(|c| c.at.z).unwrap_or(b));
                p = back(p, way[way.len() - 1], b, corner.map(|c| c.at.z).unwrap_or(a));
                for e in way { if len(sub(e, out[out.len() - 1])) > 4.2 * r { out.push(e); } }
                while out.len() > near + 1 && len(sub(p, out[out.len() - 1])) < 4.2 * r { out.pop(); }
            }
        }
        last = here;
        ends.push(e);
        match lead { Some(l) if !out.is_empty() => { out.push(l); out.push(p); } Some(l) => { out.push(p); out.push(l); } None => out.push(p) }
    }
    // an elbow gland stands on the surface at the cable's height and turns its mouth towards where the cable comes from
    for (k, key, want) in into {
        let i = if k == 0 { 0 } else { out.len() - 1 };
        let nb = if i == 0 { out.get(1) } else { out.get(i - 1) }.copied().ok_or("a run needs two points")?;
        // where on the site: the place named, if it is free; else the free cell nearest to where the cable arrives
        let s = &sites.get(&key).unwrap().0;
        let hf = 2.4 * r;                                                  // the gland nut; its nose may reach past the edge, towards the cable
        // a terminal or a socket is smaller than a gland: it takes one cable, in its middle
        let small = s.size[0] < 2.0 * hf || s.size[1] < 2.0 * hf;
        let busy = |x: f64, y: f64| (!small && !s.free(x, y, hf, hf)) || taken.iter().any(|(k2, t, _)| *k2 == key && x + hf > t[0] && x - hf < t[2] && y + hf > t[1] && y - hf < t[3]);
        let [cols, rows] = crate::slots::grid(s.size, 2);
        let cells: Vec<(String, f64, f64)> = (1..=rows).flat_map(|rr| (1..=cols).map(move |cc| (rr, cc))).map(|(rr, cc)| {
            let a = crate::slots::area(&crate::slots::Cell { level: 2, from: [rr, cc], to: [rr, cc] }, s.size, &key).unwrap();
            (format!("{rr},{cc}"), ((a[0] + a[2]) / 2.0 - 0.5) * s.size[0], ((a[1] + a[3]) / 2.0 - 0.5) * s.size[1])
        }).collect();
        let cells = if small { vec![("1,1".to_string(), 0.0, 0.0)] } else { cells };
        let free: Vec<&(String, f64, f64)> = cells.iter().filter(|c| !busy(c.1, c.2)).collect();
        let arrive = { let d = sub(nb, s.at.t); [dot(d, s.at.x), dot(d, s.at.y)] };
        if std::env::var("H3D_ROUTE").is_ok() { eprintln!("  end {key}: arrive {:?} from {:?} site at {:?} x {:?}; free {:?}", arrive.map(f64::round), nb.map(f64::round), s.at.t.map(f64::round), s.at.x, free); }
        let (x, y) = match want {
            Some(u) => {
                let (x, y) = ((u[0] - 0.5) * s.size[0], (u[1] - 0.5) * s.size[1]);
                if busy(x, y) {
                    let who = taken.iter().find(|(k2, t, _)| *k2 == key && x + hf > t[0] && x - hf < t[2] && y + hf > t[1] && y - hf < t[3]).map(|t| format!(" by the end of {}", t.2)).unwrap_or_default();
                    return Err(format!("{key}: that place is taken{who}; free cells there: {}; or leave the cell out and the nearest free one is taken", if free.is_empty() { "none".into() } else { free.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join(" ") }));
                }
                (x, y)
            }
            None => match free.iter().min_by(|a, b| (a.1 - arrive[0]).hypot(a.2 - arrive[1]).total_cmp(&(b.1 - arrive[0]).hypot(b.2 - arrive[1]))) {
                Some(c) => (c.1, c.2),
                None => match s.nearest_free(arrive[0], arrive[1], hf, hf) { Some(u) => ((u[0] - 0.5) * s.size[0], (u[1] - 0.5) * s.size[1]), None => return Err(format!("{key}: no room is left for another cable end; end it on another plate")) },
            },
        };
        taken.push((key.clone(), [x - hf, y - hf, x + hf, y + hf], name.to_string()));
        let (at, n) = (s.at.p([x, y, 0.0]), s.at.z);
        let w = sub(nb, at);
        let d = sub(w, mul(n, dot(w, n)));
        // coming from above (a terminal, a socket) it plugs straight in; only a cable that lies along the surface needs the elbow
        if len(d) < dot(w, n) { out[i] = add(at, mul(n, -0.5)); continue; }
        if len(d) < 3.0 * r { return Err("an end that goes into a surface needs its next point further along that surface".into()); }
        let d = unit(d);
        let h = dot(w, n).clamp(off, off + 60.0);                          // in a recess it stands up to where the cable comes in
        out[i] = add(add(at, mul(n, h)), mul(d, 4.6 * r));
        glands.push((at, n, d, h));
    }
    if std::env::var("H3D_ROUTE").is_ok() { eprintln!("route {:?}", out.iter().map(|p| p.map(|v| v.round())).collect::<Vec<_>>()); }
    spec["points"] = json!(out);
    Ok([ends.first().copied().unwrap_or(End::Free), ends.last().copied().unwrap_or(End::Free)])
}

/// Runs that go through another solid, with where and how big that is, so that the next try can lead them round it.
fn goes_through(s: &Scene, parts: &[Part], owner: &[usize], runs: &[(usize, f64, Vec<V3>, [End; 2])]) -> Vec<String> {
    let hull: Vec<(V3, V3)> = parts.iter().map(|p| p.bounds()).collect();
    let mut out: Vec<String> = vec![];
    for (no, r, path, ends) in runs {
        let total: f64 = path.windows(2).map(|w| len(sub(w[1], w[0]))).sum();
        // what it plugs into at an end is no fault
        let (from, to) = (if ends[0] == End::Site { 0.0 } else { 6.0 * r }, total - if ends[1] == End::Site { 0.0 } else { 6.0 * r });
        if s.items[*no].hover.is_some() { continue; }
        // a part that an end sits in is what it plugs into
        let mut hits: Vec<usize> = (0..parts.len()).filter(|&j| owner[j] != *no && ((ends[0] != End::Site && parts[j].holds(path[0])) || (ends[1] != End::Site && parts[j].holds(path[path.len() - 1])))).map(|j| owner[j]).collect();
        let mut at = 0.0;
        for w in path.windows(2) {
            let l = len(sub(w[1], w[0]));
            let n = (l / r).ceil().max(1.0) as usize;
            for k in 0..n {
                let x = at + l * k as f64 / n as f64;
                if x < from || x > to { continue; }
                let p = lerp(w[0], w[1], k as f64 / n as f64);
                for j in 0..parts.len() {
                    if owner[j] == *no || s.items[owner[j]].hover.is_some() || hits.contains(&owner[j]) || (0..3).any(|i| p[i] < hull[j].0[i] - 0.3 * r || p[i] > hull[j].1[i] + 0.3 * r) { continue; }
                    if parts[j].holds(p) || len(sub(parts[j].nearest(p).0, p)) < 0.5 * r {
                        hits.push(owner[j]);
                        let (lo, hi) = hull[j];
                        out.push(format!("{} goes through {} ({}) near {:?}. That part reaches from {:?} to {:?} mm; lead the run round it with more points, or end it before that part",
                            s.items[*no].name, s.items[owner[j]].name, parts[j].name, p.map(f64::round), lo.map(f64::round), hi.map(f64::round)));
                    }
                }
            }
            at += l;
        }
    }
    out
}

/// Clips along a run: a ring round the tube, a post to the nearest surface of the host, and a foot on it.
/// Clips along a run. `others` are the other cables of its bundle: where they lie beside it, the lead holds them all
/// in one clip, and the others hold nothing there.
fn clips(mid: &[V3], it: &Item, host: &[&Part], every: f64, style: Option<gen_mount::Style>, ends: [End; 2], others: &[Vec<V3>], lead: bool) -> Result<Vec<Part>, String> {
    if it.gen != "run" { return Err("mount is for a run; use snap for other items".into()); }
    if !(5.0..=1e5).contains(&every) { return Err("mount every must be at least 5 mm".into()); }
    let r = it.spec["radius"].as_f64().unwrap_or(1.0);
    let stiff = matches!(it.spec["kind"].as_str(), Some("pipe" | "neon"));
    let style = style.unwrap_or(if stiff { gen_mount::Style::Bracket } else { gen_mount::Style::Clip });
    let touching = |p: V3| host.iter().map(|h| h.nearest(p).0).min_by(|a, b| len(sub(*a, p)).total_cmp(&len(sub(*b, p)))).unwrap();
    let mut out = vec![];
    // an end that lies on a surface sits in a block screwed to it, so no run just stops in the air
    let mut held = [false; 2];
    let long = mid.windows(2).map(|w| len(sub(w[1], w[0]))).sum::<f64>() > 14.0 * r;
    for (k, (p, next)) in [(mid[0], mid[1]), (mid[mid.len() - 1], mid[mid.len() - 2])].into_iter().enumerate() {
        let q = touching(p);
        let neon = it.spec["kind"] == "neon" && ends[k] == End::Free;
        if long && (ends[k] == End::Site || neon) && (1.05 * r..=6.0 * r + 12.0).contains(&len(sub(q, p))) && dot(unit(sub(q, p)), unit(sub(p, next))).abs() < 0.5 {
            held[k] = true;
            for (i, mut x) in gen_mount::holder(r, p, unit(sub(p, next)), q).into_iter().enumerate() { x.name = format!("mount_end{k}_{}{i}", x.name); out.push(x); }
        }
    }
    // spots: evenly along every straight stretch that has room for a clip clear of the bends; a flexible run is held evenly along its length
    let mut spots: Vec<(V3, V3)> = vec![];
    if stiff {
        let runs: Vec<(V3, V3)> = mid.windows(2).map(|w| (w[0], w[1])).collect();
        // every straight stretch gets its own, so that each side of a corner is held; the blocks at the ends already hold a short first or last one
        for (i, &(a, b)) in runs.iter().enumerate() {
            let l = len(sub(b, a));
            let spare = (i == 0 && held[0]) || (i == runs.len() - 1 && held[1]);
            if l < if spare { 12.0 * r } else { 3.2 * r } { continue; }
            let k = ((l / every).round() as usize).max(1);
            for q in 0..k { spots.push((lerp(a, b, (q as f64 + 0.5) / k as f64), unit(sub(b, a)))); }
        }
        if spots.is_empty() && !held[0] && !held[1] { if let Some(&(a, b)) = runs.iter().max_by(|x, y| len(sub(x.1, x.0)).total_cmp(&len(sub(y.1, y.0)))) { if len(sub(b, a)) >= 2.2 * r { spots.push((lerp(a, b, 0.5), unit(sub(b, a)))); } } }
    } else {
        let s: Vec<f64> = mid.windows(2).scan(0.0, |a, w| { *a += len(sub(w[1], w[0])); Some(*a) }).collect();
        let total = s[s.len() - 1];
        let k = ((total / every).round() as usize).max(2);
        for q in 0..k { let w = total * (q as f64 + 0.5) / k as f64; let i = s.partition_point(|&x| x < w).min(s.len() - 1); let (a, b) = (mid[i], mid[i + 1]); let l = len(sub(b, a)); spots.push((lerp(a, b, 1.0 - (s[i] - w) / l), unit(sub(b, a)))); }
    }
    if spots.is_empty() && !held[0] && !held[1] { return Err("it has no straight stretch to clip on; make one at least 2.2 x radius long".into()); }
    // a clip is screwed to flat ground: where the surface under it bends (a lip, the edge of a cut, a round corner) it slides along the run
    let near_n = |p: V3| host.iter().map(|h| h.nearest(p)).min_by(|a, b| len(sub(a.0, p)).total_cmp(&len(sub(b.0, p)))).unwrap();
    let flat = |p: V3, dir: V3| {
        let (c, n) = near_n(p);
        let n = if dot(n, sub(p, c)) < 0.0 { mul(n, -1.0) } else { n };
        let side = unit(cross(dir, n));
        [mul(dir, 2.5 * r), mul(dir, -2.5 * r), mul(side, 2.5 * r), mul(side, -2.5 * r)].iter().all(|o| { let (c2, n2) = near_n(add(p, *o)); dot(n2, n).abs() > 0.99 && dot(sub(c2, c), n).abs() < 1.0 })
    };
    let spots: Vec<(V3, V3)> = spots.into_iter().filter_map(|(p, dir)| (0..=12).flat_map(|m| [m as f64, -(m as f64)]).map(|m| add(p, mul(dir, m * r))).find(|q| flat(*q, dir)).map(|q| (q, dir))).collect();
    let reach = (others.len() as f64 + 1.0) * 3.0 * r + 12.0;
    let beside = |p: V3| -> Vec<V3> { others.iter().filter_map(|o| o.iter().copied().min_by(|a, b| len(sub(*a, p)).total_cmp(&len(sub(*b, p))))).filter(|q| len(sub(*q, p)) < reach).collect() };
    for (k, (p, dir)) in spots.into_iter().enumerate() {
        let near = beside(p);
        if !near.is_empty() && !lead { continue; }
        // one clip round the whole bundle: centred between the cables, as wide as they lie
        let (p, r) = if near.is_empty() { (p, r) } else {
            let c = mul(near.iter().fold(p, |a, q| add(a, *q)), 1.0 / (near.len() as f64 + 1.0));
            let far = near.iter().chain([&p]).map(|q| len(sub(*q, c))).fold(0.0, f64::max);
            (c, far + r)
        };
        let (q, _) = (touching(p), ());
        let away = len(sub(q, p));
        if away < 0.9 * r { return Err(format!("it runs through the surface of its host near {:?} (surface at {:?}); keep its middle at least {:.1} mm away", p.map(f64::round), q.map(f64::round), r + 2.0)); }
        if away > 12.0 * r + 40.0 { return Err(format!("near {:?} it is {away:.0} mm away from its host, too far for a clip; run it closer along the surface", p.map(f64::round))); }
        for (i, mut q) in gen_mount::make(style, r, p, dir, q).into_iter().enumerate() { q.name = format!("mount{k}_{}{i}", q.name); out.push(q); }
    }
    Ok(out)
}

/// Follows real contact from the first item (and the floor) outwards; everything that is not reached hangs in the air.
fn holds_together(s: &Scene, parts: &[Part], owner: &[usize]) -> (Vec<String>, usize) {
    let n = parts.len();
    let mut reached: Vec<bool> = (0..n).map(|i| owner[i] == 0 || parts[i].bounds().0[2].abs() <= TOUCH_MM).collect();
    let mut todo: Vec<usize> = (0..n).filter(|&i| reached[i]).collect();
    let mut pairs = 0;
    while let Some(i) = todo.pop() { for j in 0..n { if !reached[j] && touch(&parts[i], &parts[j]) { reached[j] = true; pairs += 1; todo.push(j); } } }
    // things that hold on to each other but to nothing else are one problem with one fix
    let mut out = vec![];
    let mut seen = reached.clone();
    let held: Vec<usize> = (0..n).filter(|&i| reached[i]).collect();
    let hull: Vec<(V3, V3)> = parts.iter().map(|p| p.bounds()).collect();
    let gap = |a: usize, b: usize| (0..3).map(|k| (hull[a].0[k] - hull[b].1[k]).max(hull[b].0[k] - hull[a].1[k]).max(0.0).powi(2)).sum::<f64>().sqrt();
    for start in 0..n {
        if seen[start] { continue; }
        let (mut group, mut todo) = (vec![start], vec![start]);
        seen[start] = true;
        while let Some(i) = todo.pop() { for j in 0..n { if !seen[j] && touch(&parts[i], &parts[j]) { seen[j] = true; group.push(j); todo.push(j); } } }
        if group.iter().any(|&i| s.items[owner[i]].hover.is_some()) { continue; }
        let mut cand: Vec<(f64, usize, usize)> = group.iter().flat_map(|&a| held.iter().map(move |&b| (a, b))).map(|(a, b)| (gap(a, b), a, b)).collect();
        cand.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut best = (f64::MAX, start, held[0]);
        for &(g, a, b) in cand.iter().take(24) { if g < best.0 { let d = apart(&parts[a], &parts[b]).min(apart(&parts[b], &parts[a])); if d < best.0 { best = (d, a, b); } } }
        let (it, host) = (&s.items[owner[best.1]], s.items[owner[best.2]].name.as_str());
        let mut names: Vec<&str> = vec![];
        for &i in &group { let m = s.items[owner[i]].name.as_str(); if m != it.name && !names.contains(&m) { names.push(m); } }
        let with = match names.len() { 0 => String::new(), k if k <= 6 => format!(", and with it {}", names.join(", ")), k => format!(", and with it {} and {} more", names[..6].join(", "), k - 6) };
        let of = owner.iter().filter(|&&o| o == owner[best.1]).count();
        let copy = if it.repeat.is_some() || of > 1 { format!(" (its part {})", parts[best.1].name) } else { String::new() };
        let fix = if it.gen == "run" { format!("give it mount {{\"to\": \"{host}\"}}, or let its ends go into something") } else { format!("give it snap \"{host}\", move it {:.1} mm towards {host}, or put a post between them", best.0.max(0.1)) };
        out.push(format!("{}{copy} hangs in the air{with}: the nearest thing that is held is {host}, {:.1} mm away. Fix: {fix}", it.name, best.0));
    }
    (out, pairs)
}
pub fn help() -> Value {
    json!({"name": "scene", "role": "scene", "makes": "many generator calls put together so that they hold", "fields": {
        "materials": "{name: {color: '#rrggbb', metallic, roughness, finish?} or {glow: '#rrggbb', strength}}; finish says how it is worn when the model is baked: {base?: a TextureCraft material such as steel_painted_worn or galvanized, under?: what worn paint shows (steel, zinc, aluminium, brass, primer, black or '#rrggbb'), wear: {edges, chips, dirt, dust, grime, rust, stains: 0..1 each}}; paint wears at edges and chips, dirt and dust gather in corners, metal gets grime",
        "items": "[{name, gen, spec, material, trim, paint: {part: material}, ...one way to place it}]",
        "place it 1: on a site (best)": "to: '<item>.<site>:<row>,<col>' puts it on a cell (3 x 3 per site, row 1 at the top seen from outside; '@3:' for 5 x 5; '1,1-1,3' spans cells), fill: 0.1 to 1 sizes it to that share of the cell; fix: screws, rivets, bolts or none holds it on (default screws for a plate; anything else gets two lugs); or to: '<item>.<site>' with pos: [across, up] as shares 0 to 1 of the site, default the middle; grid: [columns, rows] for many copies, with area: [x0, y0, x1, y1] for a part of the site; turn: [x, y, z] degrees. It is laid on that surface, always touches it, and is refused where there is no room. Items make new sites: a plate has top, left, right, upper, lower; a turned piece with a flat top has top; battery has plus and minus, sockets has socket0 and on, core has top",
        "place it 2: free": "at: [x, y, z], face: direction its top points to, turn, repeat: {count, step, turn, about}, snap: '<item>' moves it onto that item, on: 'box.lid' as if the lid were closed",
        "points of a run": "each point is {to: '<item>.<site>', pos: [across, up]}: along that surface at a small distance; or {into: '<item>.<site>', pos}: an end that plugs into it; or {on: 'box.lid', at: [x, y, z]}; or [x, y, z]. Where it goes from one surface to the next it is led round the edge by itself. off: distance of its middle from the surface",
        "mount": "for runs: {style: 'clip' | 'block' | 'bracket', every: mm, material}. A run that follows sites is held by itself: a mount on every straight stretch and a screwed block at each end; mount only changes them. Mounts are part of the look: give them a material that stands out from what they sit on. With free points also to: '<item>'",
        "hover": "a reason why it may float: only for energy, light or magnetism"},
        "rule": "Everything must really touch something that is held by the first item or stands on the floor, and no run may go through another part, else the scene is refused.",
        "mount styles": gen_mount::STYLES,
        "example items": [{"name": "panel", "gen": "plate", "spec": {"size": [120, 70], "thickness": 4, "corner": 12}, "to": "box.front", "pos": [0.2, 0.5], "material": "dark"},
            {"name": "led", "gen": "turned", "spec": {"outline": [[0, 0], [3, 0], [3, 2], [0, 3]]}, "to": "panel.top", "grid": [5, 1], "area": [0.1, 0.8, 0.9, 1.0], "material": "cyan"},
            {"name": "tube", "gen": "run", "spec": {"kind": "neon", "radius": 4, "points": [{"to": "box.left", "pos": [0.1, 0.3]}, {"to": "box.left", "pos": [0.8, 0.3]}, {"to": "box.front", "pos": [0.3, 0.3]}, {"to": "box.front", "pos": [0.4, 0.15]}, {"to": "box.front", "pos": [0.9, 0.15]}], "start": "cap", "end": "cap"}, "material": "cyan", "mount": {"style": "bracket", "every": 90}}]})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_run_round_a_cut_corner_stays_close_and_ends_in_a_block() {
        let s: Scene = serde_json::from_value(json!({"items": [{"name": "box", "gen": "case", "spec": {"size": [440, 300, 250], "lid": 80, "wall": 12, "corner": 30, "lock": false}},
            {"name": "t", "gen": "run", "spec": {"kind": "neon", "radius": 4, "points": [{"to": "box.left", "pos": [0.5, 0.3]}, {"to": "box.front", "pos": [0.5, 0.2]}, {"to": "box.right", "pos": [0.5, 0.3]}, {"to": "box.back", "pos": [0.5, 0.3]}]}}]})).unwrap();
        let m = make(&s).unwrap();
        let body: Vec<&Part> = m.parts.iter().filter(|p| p.name.starts_with("box_")).collect();
        let tube = m.parts.iter().find(|p| p.name == "t_neon_body").unwrap();
        let far = tube.v.iter().map(|&v| body.iter().map(|b| len(sub(b.nearest(v).0, v))).fold(f64::MAX, f64::min)).fold(0.0, f64::max);
        assert!(far < 16.5, "{far:.1} mm from the box");               // off 8.8 + radius 4, a little more where it bends
        assert_eq!(m.parts.iter().filter(|p| p.name.contains("mount_end") && p.name.contains("block")).count(), 2);
    }
    #[test]
    fn a_refusal_says_what_fits_and_names_one_fault_once() {
        let s: Scene = serde_json::from_value(json!({"items": [{"name": "box", "gen": "case", "spec": {"size": [440, 300, 250], "lid": 80, "wall": 12, "corner": 30}},
            {"name": "pack", "gen": "plate", "spec": {"size": [300, 150], "thickness": 10}, "to": "box.back"}, {"name": "led", "gen": "plate", "spec": {"size": [20, 10], "thickness": 2}, "to": "pack.top"}]})).unwrap();
        let e = make(&s).err().unwrap();
        assert!(e.len() == 2 && e[0].contains("at most") && e[1].contains("waits for pack"), "{e:?}");
    }
    #[test]
    fn a_run_that_starts_at_the_edge_still_clears_the_corner() {
        for x in [0.0, 0.02, 0.05, 0.1] {
            let s: Scene = serde_json::from_value(json!({"items": [{"name": "box", "gen": "case", "spec": {"size": [440, 300, 250], "lid": 80, "wall": 12, "corner": 30, "lock": false}},
                {"name": "t", "gen": "run", "spec": {"kind": "neon", "radius": 5, "points": [{"to": "box.front", "pos": [x, 0.1]}, {"to": "box.left", "pos": [1.0 - x, 0.08]}, {"to": "box.left", "pos": [0.5, 0.08]}, {"to": "box.back", "pos": [0.5, 0.1]}]}}]})).unwrap();
            make(&s).unwrap_or_else(|e| panic!("{x}: {e:?}"));
        }
    }
    #[test]
    fn sub_assemblies_are_painted_by_role_and_cables_plug_into_them() {
        let s = |role: &str| serde_json::from_value::<Scene>(json!({"materials": {"red": {"color": "#ff0000"}, "b_glow": {"glow": "#00ff00"}, "a_glow": {"glow": "#ff00ff"}}, "items": [{"name": "deck", "gen": "plate", "spec": {"size": [400, 300], "thickness": 10}},
            {"name": "bat", "gen": "battery", "spec": {"size": [120, 90]}, "to": "deck.top", "pos": [0.2, 0.5], "material": "red", "paint": {role: "red"}},
            {"name": "plug", "gen": "sockets", "spec": {"size": [80, 40]}, "to": "deck.top", "pos": [0.8, 0.5]},
            {"name": "wire", "gen": "run", "spec": {"kind": "cable", "radius": 2, "sag": 0, "points": [{"into": "bat.plus"}, [-80, 35, 90], [80, 5, 90], {"into": "plug.socket0"}]}}]})).unwrap();
        let m = make(&s("accent")).unwrap_or_else(|e| panic!("{e:?}"));
        let of = |n: &str| m.parts.iter().find(|p| p.name.starts_with(n)).unwrap().material.name;
        assert_eq!((of("bat_body"), of("bat_accent"), of("bat_light"), of("bat_metal")), ("M_red", "M_red", "M_a_glow", "M_Kit_Metal"));
        assert!(make(&s("keys")).err().unwrap()[0].contains("roles are body"));
    }
    #[test]
    fn fill_sizes_a_plate_to_its_cell_and_scales_a_knob_keeping_it_round() {
        let s: Scene = serde_json::from_value(json!({"items": [{"name": "b", "gen": "body", "spec": {"size": [400, 600, 300]}},
            {"name": "p", "gen": "plate", "spec": {"thickness": 5}, "to": "b.back:1,1", "fill": 0.8},
            {"name": "q", "gen": "plate", "spec": {"size": [40, 10], "thickness": 5}, "to": "b.back:1,2", "fill": 1.0},
            {"name": "k", "gen": "turned", "spec": {"outline": [[0, 0], [10, 0], [10, 8], [0, 8]]}, "to": "b.back:2,2", "fill": 0.5},
            {"name": "w", "gen": "run", "spec": {"kind": "cable", "radius": 4, "points": [{"to": "b.left:3,1"}, {"to": "b.left:3,3"}]}}]})).unwrap();
        let m = make(&s).unwrap();
        let bx = |n: &str| { let r = m.report["items"].as_array().unwrap().iter().find(|r| r["name"] == n).unwrap(); let b: [[f64; 3]; 2] = serde_json::from_value(r["box"].clone()).unwrap(); b };
        let (p, q, k) = (bx("p"), bx("q"), bx("k"));
        let cell = |b: [[f64; 3]; 2]| [b[1][0] - b[0][0], b[1][2] - b[0][2]];
        let (cp, cq, ck) = (cell(p), cell(q), cell(k));
        // the back of a 400 wide body: cells are a third of its flat width, the plate takes 80 % of one
        assert!((cp[0] / cq[0] - 0.8).abs() < 0.02, "{cp:?} {cq:?}");
        assert!((cq[0] / cq[1] - 4.0).abs() < 0.05, "keeps 40 x 10: {cq:?}");
        assert!((ck[0] - ck[1]).abs() < 0.5 && (ck[0] - 0.5 * cp[1] / 0.8).abs() < 1.0, "round and half the cell: {ck:?} {cp:?}");
        assert!(m.report["slots"].as_array().unwrap().iter().any(|l| l.as_str().unwrap().starts_with("b.back") && l.as_str().unwrap().contains("2,2 k")));
    }
    #[test]
    fn a_run_through_a_part_is_refused() {
        let s = |y: f64| serde_json::from_value::<Scene>(json!({"items": [{"name": "box", "gen": "case", "spec": {"size": [440, 300, 250], "lid": 80, "wall": 12, "corner": 30, "lock": false}},
            {"name": "knob", "gen": "turned", "spec": {"outline": [[0, 0], [15, 0], [15, 30], [0, 30]]}, "to": "box.front", "pos": [0.5, 0.5]},
            {"name": "t", "gen": "run", "spec": {"kind": "neon", "radius": 4, "points": [{"to": "box.front", "pos": [0.1, y]}, {"to": "box.front", "pos": [0.9, y]}]}}]})).unwrap();
        assert!(make(&s(0.5)).err().unwrap()[0].contains("goes through knob"));
        assert!(make(&s(0.1)).is_ok());
    }
    #[test]
    fn mounts_sit_exactly_on_the_middle_of_the_run() {
        for (kind, extra) in [("neon", json!({"bend_radius": 14})), ("pipe", json!({"bend_radius": 14, "sides": 48})), ("cable", json!({"sag": 0}))] {
            let mut spec = json!({"kind": kind, "radius": 4, "points": [{"to": "box.left", "pos": [0.1, 0.3]}, {"to": "box.left", "pos": [0.5, 0.3]}, {"to": "box.left", "pos": [0.7, 0.6]}, {"to": "box.front", "pos": [0.2, 0.2]}, {"to": "box.front", "pos": [0.9, 0.2]}]});
            for (k, v) in extra.as_object().unwrap() { spec[k] = v.clone(); }
            let s: Scene = serde_json::from_value(json!({"items": [{"name": "box", "gen": "case", "spec": {"size": [440, 300, 250], "lid": 80, "wall": 12, "corner": 30, "lock": false}}, {"name": "t", "gen": "run", "spec": spec}]})).unwrap();
            let m = assemble(&s, false).unwrap_or_else(|e| panic!("{kind}: {e:?}"));
            let tube = m.parts.iter().find(|p| p.name.starts_with("t_") && p.name.ends_with("_body")).unwrap();
            let rings: Vec<&Part> = m.parts.iter().filter(|p| p.name.contains("_mount") && p.name.contains("ring")).collect();
            assert!(rings.len() >= 3, "{kind}: {}", rings.len());
            for q in rings {
                let c = mul(q.v.iter().fold([0.0; 3], |a, &v| add(a, v)), 1.0 / q.v.len() as f64);
                let d = len(sub(tube.nearest(c).0, c));                 // from the ring's middle to the tube's skin: the tube's radius
                let skin = if kind == "pipe" { 4.0 - 0.12 * 4.0 } else { 4.0 };     // a pipe is hollow: its nearest skin is the bore
                assert!((d - skin).abs() < 0.12, "{kind}: {} is {:.2} mm off the middle", q.name, (d - skin).abs());
            }
        }
    }
    #[test]
    fn scene_scales_port_size_alongside_radius() {
        let s: Scene = serde_json::from_value(json!({
            "items": [
                {"name": "host", "gen": "plate", "spec": {"size": [400, 400], "thickness": 20}},
                {"name": "el", "gen": "electrical_box", "spec": {"size": [150, 195, 68]}, "to": "host.top", "fill": 0.5}
            ]
        })).unwrap();
        let m = make(&s).unwrap();
        let p = m.ports.iter().find(|p| p.name == "el_conduit_bottom").unwrap();
        // electrical_box bbox (~190x247 with ears+glands) scaled down to 0.5*400=200 => k ≈ 0.81 => size ≈ 20.2 (< 25.0)
        assert!((p.size - 2.0 * p.radius).abs() < 1e-6, "size={} radius={}", p.size, p.radius);
        assert!(p.size < 24.0 && p.size > 15.0, "expected Port.size to scale with radius, got {}", p.size);
    }
}
