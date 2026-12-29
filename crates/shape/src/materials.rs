//! What things are made of (materials.yaml) and the state they are in (conditions.yaml). A generator names a material and a
//! colour; the recipe, with the condition laid over it, is written into the glb with each material, so that the bake and the
//! pictures read the file and nothing else.
use crate::Material;
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::sync::Mutex;

struct Book { materials: Map<String, Value>, conditions: Map<String, Value> }
static BOOK: Mutex<Option<Book>> = Mutex::new(None);
thread_local! {
    static NOW: RefCell<Option<Value>> = const { RefCell::new(None) };
}

fn yaml(text: &str, from: &str) -> Result<Map<String, Value>, String> { yaml_serde::from_str(text).map_err(|e| format!("{from}: {e}")) }
fn with<T>(f: impl FnOnce(&mut Book) -> T) -> T {
    let mut g = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| Book { materials: yaml(include_str!("materials.yaml"), "materials.yaml").unwrap(), conditions: yaml(include_str!("conditions.yaml"), "conditions.yaml").unwrap() }))
}

const WEAR: [&str; 11] = ["edges", "chips", "scratches", "crevices", "dirt", "grime", "dust", "stains", "watermarks", "rust", "oil"];
/// what lies on everything, whatever it is made of
const ANYWHERE: [&str; 4] = ["crevices", "dirt", "grime", "dust"];
fn amount(v: &Value) -> Option<f64> { v.as_f64().or(v["amount"].as_f64()) }
/// How much, with the settings that came with it kept.
fn laid(old: &Value, new: &Value, much: f64) -> Value {
    let mut o = old.as_object().cloned().unwrap_or_default();
    for (k, v) in new.as_object().into_iter().flatten() { o.insert(k.clone(), v.clone()); }
    o.insert("amount".into(), json!((much.clamp(0.0, 1.0) * 1000.0).round() / 1000.0));
    Value::Object(o)
}
const PATTERNS: [&str; 11] = ["noise", "clouds", "grunge", "scratches", "smudges", "brushed", "cells", "stripes", "weave", "woodGrain", "hammered"];
const CLASSES: [&str; 14] = ["paint", "ferrous", "nonferrous", "anodized", "optical", "mineral", "stone", "wood", "textile", "rubber", "concrete", "foliage", "polymer", "paper"];
const KEYS: [&str; 13] = ["what", "from", "base", "under", "clear", "wear", "bump", "vary", "also_vary", "class", "corrosion", "ior", "detail_scale_mm"];

fn check(name: &str, m: &Value) -> Vec<String> {
    let mut bad = vec![];
    let Some(o) = m.as_object() else { return vec![format!("{name}: it is a list of settings, such as from, wear and vary")] };
    for k in o.keys() { if !KEYS.contains(&k.as_str()) { bad.push(format!("{name}: there is no {k}; there are {}", KEYS.join(", "))); } }
    if !m["class"].is_null() && !m["class"].as_str().is_some_and(|c| CLASSES.contains(&c)) { bad.push(format!("{name}: class {} is not known; there are {}", m["class"], CLASSES.join(", "))); }
    if !m["corrosion"].is_null() && !m["corrosion"].is_boolean() { bad.push(format!("{name}: corrosion must be true or false")); }
    if !m["ior"].is_null() && !m["ior"].as_f64().is_some_and(|x| (1.0..=2.5).contains(&x)) { bad.push(format!("{name}: ior must be a number from 1.0 to 2.5")); }
    if !m["detail_scale_mm"].is_null() && !m["detail_scale_mm"].as_f64().is_some_and(|x| x > 0.0) { bad.push(format!("{name}: detail_scale_mm must be above 0")); }
    if !m["clear"].is_null() && !m["clear"].as_f64().is_some_and(|x| (0.0..=1.0).contains(&x)) { bad.push(format!("{name}: clear is a number from 0 to 1, how much light goes through")); }
    for (k, v) in m["wear"].as_object().into_iter().flatten() {
        if !WEAR.contains(&k.as_str()) { bad.push(format!("{name}: there is no wear {k}; there are {}", WEAR.join(", "))); }
        else if !amount(v).is_some_and(|x| (-1.0..=1.0).contains(&x)) { bad.push(format!("{name}: wear {k} is a number from 0 to 1, or {{amount: 0.5, mm: 100, color: \"#403020\", rough: 0.8}}")); }
        else {
            for s in v.as_object().into_iter().flat_map(|o| o.keys()) { if !["amount", "mm", "color", "rough"].contains(&s.as_str()) { bad.push(format!("{name}: wear {k} has no {s}; it has amount, mm, color and rough")); } }
            let c = &v["color"];
            if !c.is_null() && !c.as_str().is_some_and(|c| c == "under" || c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())) { bad.push(format!("{name}: wear {k}: color is \"#rrggbb\" or under")); }
        }
    }
    for l in [&m["bump"]].into_iter().chain(m["vary"].as_array().into_iter().flatten()).chain(m["also_vary"].as_array().into_iter().flatten()).filter(|l| !l.is_null()) {
        if !l["pattern"].as_str().is_some_and(|p| PATTERNS.contains(&p)) { bad.push(format!("{name}: pattern {} is not known; there are {}", l["pattern"], PATTERNS.join(", "))); }
        if !l["mm"].as_f64().is_some_and(|x| x >= 0.2) { bad.push(format!("{name}: a {} layer needs mm, the size of one mark, 0.2 or more", l["pattern"].as_str().unwrap_or("pattern"))); }
    }
    bad
}
/// More materials and conditions, from the files of whoever uses the program.
pub fn learn(text: &str, from: &str, conditions: bool) -> Result<(), Vec<String>> {
    let new = yaml(text, from).map_err(|e| vec![e])?;
    let bad: Vec<String> = new.iter().flat_map(|(n, m)| check(n, m)).map(|e| format!("{from}: {e}")).collect();
    if !bad.is_empty() { return Err(bad); }
    with(|b| if conditions { b.conditions.extend(new) } else { b.materials.extend(new) });
    if !conditions { for n in with(|b| b.materials.keys().cloned().collect::<Vec<_>>()) { recipe(&n).map_err(|e| vec![format!("{from}: {e}")])?; } }
    Ok(())
}
pub fn names() -> Vec<String> { with(|b| b.materials.keys().cloned().collect()) }
pub fn list() -> Value { with(|b| { let say = |m: &Map<String, Value>| m.iter().map(|(k, v)| (k.clone(), v["what"].clone())).collect::<Map<_, _>>(); json!({"materials": say(&b.materials), "conditions": say(&b.conditions)}) }) }

/// The recipe with what it starts `from` worked in.
pub fn recipe(name: &str) -> Result<Value, String> {
    let (mut chain, mut n) = (vec![], name.to_string());
    loop {
        let m = with(|b| b.materials.get(&n).cloned()).ok_or_else(|| format!("there is no material {n}; there are {}", names().join(", ")))?;
        let next = m["from"].as_str().map(str::to_string);
        chain.push(m);
        if chain.len() > 8 { return Err(format!("material {name}: its `from` goes round in a circle")); }
        match next { Some(x) => n = x, None => break }
    }
    let mut out = json!({});
    for m in chain.into_iter().rev() { for (k, v) in m.as_object().unwrap() { match k.as_str() {
        "from" => {}
        "wear" => { if out["wear"].is_null() { out["wear"] = json!({}); } for (w, x) in v.as_object().into_iter().flatten() { let l = laid(&out["wear"][w], x, amount(x).unwrap_or(0.0)); out["wear"][w] = l; } }
        "also_vary" => { if out["vary"].is_null() { out["vary"] = json!([]); } out["vary"].as_array_mut().unwrap().extend(v.as_array().cloned().unwrap_or_default()); }
        _ => out[k] = v.clone(),
    } } }
    Ok(out)
}

/// The state everything is in from here on: a name, or the wear itself ({"dirt": 0.6}), or both ({"like": "worn", "rust": 0.5}).
pub fn condition(c: &Value) -> Result<(), Vec<String>> {
    let named = |n: &str| with(|b| b.conditions.get(n).cloned()).ok_or_else(|| vec![format!("there is no condition {n}; there are {}, or say it yourself: {{\"dirt\": 0.6, \"rust\": 0.4}}", with(|b| b.conditions.keys().cloned().collect::<Vec<_>>()).join(", "))]);
    let now = match c {
        Value::Null => None,
        Value::String(n) => Some(named(n)?),
        Value::Object(o) => {
            let mut base = match o.get("like").and_then(Value::as_str) { Some(n) => named(n)?, None => json!({}) };
            if base["wear"].is_null() { base["wear"] = json!({}); }
            for (k, v) in o { match k.as_str() { "like" => {} "vary" => base["vary"] = v.clone(), k => base["wear"][k] = v.clone() } }
            let bad = check("condition", &base);
            if !bad.is_empty() { return Err(bad); }
            Some(base)
        }
        _ => return Err(vec!["condition is a name or a list of wear, such as {\"dirt\": 0.6}".into()]),
    };
    NOW.with(|cell| *cell.borrow_mut() = now);
    Ok(())
}
/// What a material is made of when nobody said: emissives get a safe non-corroding, non-transmissive optical fallback;
/// a yellow bare metal is brass, another one steel; something glossy is glass if it is called so, else a print; the rest is painted steel.
fn guess(m: &Material) -> &'static str {
    if m.strength > 0.0 { return "emissive_optic"; }
    if m.metallic > 0.5 { if m.color[0] > 2.0 * m.color[2] && m.color[1] > 1.3 * m.color[2] { "brass" } else { "steel" } }
    else if m.roughness < 0.2 { if m.name.to_ascii_lowercase().contains("glass") { "glass" } else { "print" } }
    else { "powder_coat" }
}
fn infer_class(r: &Value, m: &Material) -> &'static str {
    if let Some(c) = r["class"].as_str() {
        for &known in &CLASSES { if known == c { return known; } }
    }
    if r["clear"].as_f64().is_some_and(|c| c > 0.0) || m.strength > 0.0 { "optical" }
    else if !r["under"].is_null() { "paint" }
    else if m.metallic > 0.5 { "ferrous" }
    else { "polymer" }
}
fn can_corrode(r: &Value, class: &str) -> bool {
    if let Some(b) = r["corrosion"].as_bool() { return b; }
    match class {
        "ferrous" => true,
        "paint" => matches!(r["under"].as_str(), None | Some("steel" | "primer" | "cast_iron" | "iron")),
        _ => false,
    }
}
/// What goes into the file for one material.
pub fn finished(m: &Material) -> Value {
    let name = if m.of.is_empty() { guess(m) } else { m.of };
    let Ok(mut r) = recipe(name) else { return Value::Null };
    r["made_of"] = json!(name);
    let class = infer_class(&r, m);
    let corrodes = can_corrode(&r, class);
    r["class"] = json!(class);
    r["corrosion"] = json!(corrodes);
    if let Some(c) = NOW.with(|cell| cell.borrow().clone()) {
        if r["wear"].is_null() { r["wear"] = json!({}); }
        for (k, v) in c["wear"].as_object().into_iter().flatten() {
            let had = r["wear"][k].clone();
            if had.is_null() && !ANYWHERE.contains(&k.as_str()) { continue; }
            r["wear"][k] = laid(&had, v, amount(&had).unwrap_or(0.0) + amount(v).unwrap_or(0.0));
        }
        if let Some(l) = c["vary"].as_array() { if r["vary"].is_null() { r["vary"] = json!([]); } r["vary"].as_array_mut().unwrap().extend(l.iter().cloned()); }
    }
    if let Some(w) = r["wear"].as_object_mut() {
        // Enforce semantic eligibility AFTER recipe inheritance and global condition merging
        if !corrodes { w.remove("rust"); }
        if class == "optical" || class == "mineral" {
            for k in ["edges", "chips", "rust", "oil", "stains", "watermarks"] { w.remove(k); }
        }
        w.retain(|_, v| amount(v).unwrap_or(0.0) > 0.0);
        let looks = yaml(include_str!("wear.yaml"), "wear.yaml").unwrap();
        for (k, v) in w.iter_mut() { let much = amount(v).unwrap(); *v = laid(&looks[k], v, much); }
    }
    r.as_object_mut().unwrap().remove("what");
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    // one test: the condition is one for the whole program
    fn finished(of: &'static str, metallic: f64, roughness: f64) -> Value { super::finished(&Material::new("M_T", [0.5; 3], metallic, roughness).of(of)) }
    #[test]
    fn a_material_nobody_described_is_guessed_from_its_numbers() {
        let made = |n, c, m, r| super::finished(&Material::new(n, c, m, r))["made_of"].as_str().unwrap().to_string();
        assert_eq!(made("M_A", [0.62, 0.45, 0.16], 1.0, 0.35), "brass");
        assert_eq!(made("M_A", [0.55, 0.56, 0.57], 1.0, 0.3), "steel");
        assert_eq!(made("M_A", [0.62, 0.45, 0.16], 0.0, 0.35), "powder_coat");
        assert_eq!((made("M_Sight_Glass", [0.75, 0.8, 0.78], 0.0, 0.08), made("M_Dial", [0.9; 3], 0.0, 0.1)), ("glass".into(), "print".into()));
        let glow_f = super::finished(&Material::glow("M_Glow", [1.0, 0.2, 0.1], 3.0));
        assert_eq!(glow_f["made_of"], "emissive_optic");
        assert_eq!(glow_f["corrosion"], false);
        assert!(glow_f["clear"].is_null(), "unclassified emissives must not become transmissive: {glow_f}");
        assert!(check("x", &json!({"clear": 2})).len() == 1);
    }
    #[test]
    fn a_recipe_builds_on_another_and_a_condition_lies_over_it() {
        for n in names() { let r = recipe(&n).unwrap(); assert!(check(&n, &r).is_empty(), "{n}: {:?}", check(&n, &r)); }
        learn("greasy: {from: enamel, wear: {grime: 0.9}, also_vary: [{pattern: smudges, mm: 200, shade: 0.4, amount: 0.6}]}", "t", false).unwrap();
        let (a, b) = (recipe("enamel").unwrap(), recipe("greasy").unwrap());
        assert_eq!((amount(&b["wear"]["grime"]), &b["wear"]["edges"]), (Some(0.9), &a["wear"]["edges"]));
        assert_eq!(b["vary"].as_array().unwrap().len(), a["vary"].as_array().unwrap().len() + 1);
        assert!(learn("x: {wear: {mud: 0.4}}", "t", false).unwrap_err()[0].contains("there is no wear mud; there are edges"));
        assert!(learn("x: {from: velvet}", "t", false).unwrap_err()[0].contains("there is no material velvet"));
        with(|b| { b.materials.remove("x"); });
        condition(&json!("rusted_out")).unwrap();
        assert!(amount(&finished("steel", 1.0, 0.4)["wear"]["rust"]).unwrap() > 0.7);
        assert!(finished("rubber", 0.0, 0.7)["wear"]["rust"].is_null() && finished("rubber", 0.0, 0.7)["wear"]["edges"].is_null());
        // Semantic non-corroding recipes never get rust even under rusted_out
        for safe in ["anodized_aluminum", "optical_polycarbonate", "crystal", "canvas_heavy", "leaf_broad", "brass", "galvanized", "granite", "sealed_hardwood"] {
            let f = finished(safe, 0.0, 0.5);
            assert_eq!(f["corrosion"], json!(false), "{safe} corrosion flag");
            assert!(f["wear"]["rust"].is_null(), "{safe} got rust under rusted_out: {f}");
        }
        assert!(finished("leaf_broad", 0.0, 0.5)["clear"].is_null());
        assert!(finished("canvas_heavy", 0.0, 0.92)["wear"]["oil"].is_null());
        assert!(amount(&finished("painted_sheet_steel", 0.0, 0.4)["wear"]["rust"]).unwrap() > 0.5);
        condition(&json!({"like": "new", "dust": 0.5})).unwrap();
        assert_eq!(finished("enamel", 0.2, 0.5)["wear"]["dust"], json!({"amount": 0.5, "mm": 330, "color": "#8f8676", "rough": 0.97}));
        condition(&json!({"like": "filthy", "crevices": {"amount": 0.3, "color": "#101010"}})).unwrap();
        assert_eq!(finished("floor_paint", 0.0, 0.7)["wear"]["crevices"]["color"], "#101010");
        assert_ne!(finished("floor_paint", 0.0, 0.7)["wear"]["dirt"]["color"], finished("wall_paint", 0.0, 0.7)["wear"]["dirt"]["color"]);
        assert!(condition(&json!({"dirt": {"amount": 0.3, "size": 4}})).unwrap_err()[0].contains("it has amount, mm"));
        condition(&json!({"like": "new", "dust": 0.5})).unwrap();
        assert!(finished("enamel", 0.2, 0.5)["wear"]["edges"].is_null());
        assert!(condition(&json!("sparkling")).unwrap_err()[0].contains("there are dusty"));
        condition(&Value::Null).unwrap();
    }
}
