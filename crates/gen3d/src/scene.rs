//! A scene: materials and a list of generator calls, each with a place. Nothing here makes geometry; it only calls generators and puts the results in position.
use serde::Deserialize;
use serde_json::{json, Value};
use shape::*;
use std::collections::HashMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene { #[serde(default)] pub materials: HashMap<String, Mat>, pub items: Vec<Item> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mat { #[serde(default)] pub color: Option<String>, #[serde(default)] pub metallic: f64, #[serde(default)] pub roughness: Option<f64>, #[serde(default)] pub glow: Option<String>, #[serde(default)] pub strength: Option<f64> }
#[derive(Deserialize)]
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
}
#[derive(Deserialize)]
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
        "run" => gen_run::make(&read(spec)?), "plate" => gen_plate::make(&read(spec)?), "turned" => gen_turned::make(&read(spec)?), "case" => gen_case::make(&read(spec)?),
        _ => Err(vec![format!("there is no generator {gen}; there are run, plate, turned and case")]),
    }
}
pub fn make(s: &Scene) -> Result<Made, Vec<String>> {
    let mut bad = vec![];
    let mut mats: HashMap<&str, Material> = HashMap::new();
    for (n, m) in &s.materials {
        let c = |x: &Option<String>| x.as_deref().map(hex).transpose();
        match (c(&m.color), c(&m.glow)) {
            (Ok(a), Ok(g)) => { mats.insert(n, Material { name: Box::leak(format!("M_{n}").into_boxed_str()), color: a.unwrap_or([0.02; 3]), metallic: m.metallic, roughness: m.roughness.unwrap_or(0.4), emissive: g.unwrap_or([0.0; 3]), strength: if g.is_some() { m.strength.unwrap_or(5.0) } else { 0.0 } }); }
            (a, g) => bad.extend([a.err(), g.err()].into_iter().flatten().map(|e| format!("material {n}: {e}"))),
        }
    }
    let (mut parts, mut ports, mut places, mut rows) = (vec![], vec![], HashMap::<String, Xf>::new(), vec![]);
    for it in &s.items {
        let mut pick = |n: &String| { let m = mats.get(n.as_str()).copied(); if m.is_none() { bad.push(format!("{}: there is no material {n}", it.name)); } m };
        let (main, trim) = (it.material.as_ref().and_then(&mut pick), it.trim.as_ref().and_then(&mut pick));
        let paint: HashMap<&str, Material> = it.paint.iter().filter_map(|(k, v)| pick(v).map(|m| (k.as_str(), m))).collect();
        let base = match &it.on { None => Xf::ID, Some(p) => match places.get(p) { Some(f) => *f, None => { bad.push(format!("{}: there is no place {p} yet", it.name)); continue; } } };
        let made = match call(&it.gen, &it.spec) { Ok(m) => m, Err(e) => { bad.extend(e.into_iter().map(|x| format!("{}: {x}", it.name))); continue; } };
        for k in paint.keys() { if !made.parts.iter().any(|p| p.name == *k) { bad.push(format!("{}: paint names a part {k} that is not there; parts are {}", it.name, made.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "))); } }
        let own = Xf::shift(it.at).after(&Xf::face(it.face.unwrap_or([0.0, 0.0, 1.0]))).after(&Xf::turn(it.turn));
        let one = Repeat { count: 1, step: [0.0; 3], turn: 0.0, about: [0.0; 3] };
        let rep = it.repeat.as_ref().unwrap_or(&one);
        if rep.count == 0 || rep.count > 1000 { bad.push(format!("{}: repeat count must be 1 to 1000", it.name)); continue; }
        for k in 0..rep.count {
            let kf = k as f64;
            let round = Xf::shift(rep.about).after(&Xf::turn([0.0, 0.0, rep.turn * kf])).after(&Xf::shift(mul(rep.about, -1.0)));
            let f = base.after(&Xf::shift(mul(rep.step, kf))).after(&round).after(&own);
            let tag = if rep.count > 1 { format!("{}{k}", it.name) } else { it.name.clone() };
            let mut m = Made { parts: made.parts.clone(), ports: made.ports.clone(), frames: made.frames.clone(), report: Value::Null };
            m.apply(&f);
            for (i, p) in m.parts.iter_mut().enumerate() {
                if let Some(x) = paint.get(p.name.as_str()).copied().or(if i == 0 { main } else { trim }) { p.material = x; }
                p.name = format!("{tag}_{}", p.name);
            }
            for q in &mut m.ports { q.name = format!("{tag}_{}", q.name); }
            for (n, x) in &m.frames { places.insert(format!("{tag}.{n}"), *x); }
            parts.extend(m.parts); ports.extend(m.ports);
        }
        rows.push(json!({"name": it.name, "gen": it.gen, "copies": rep.count, "triangles": made.parts.iter().map(|p| p.t.len()).sum::<usize>() * rep.count}));
    }
    if !bad.is_empty() { return Err(bad); }
    let mut m = finish(parts, ports, vec![])?;
    m.report["items"] = json!(rows);
    let n = m.parts.len();
    m.report["parts"] = json!(n);
    m.report.as_object_mut().unwrap().remove("ports");
    Ok(m)
}
pub fn help() -> Value {
    json!({"name": "scene", "makes": "many generator calls put together", "fields": {
        "materials": "{name: {color: '#rrggbb', metallic, roughness, glow: '#rrggbb', strength}}",
        "items": "[{name, gen: run|plate|turned|case, spec, material, trim, paint: {part: material}, turn: [x,y,z] degrees, face: [x,y,z] where its top points, at: [x,y,z], on: 'box.lid', repeat: {count, step, turn, about}}]"}})
}
