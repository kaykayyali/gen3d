//! What things are made of (materials.yaml) and the state they are in (conditions.yaml). A generator names a material and a
//! colour; the recipe, with the condition laid over it, is written into the glb with each material, so that the bake and the
//! pictures read the file and nothing else.
use serde_json::{json, Map, Value};
use std::sync::Mutex;

struct Book { materials: Map<String, Value>, conditions: Map<String, Value>, now: Option<Value> }
static BOOK: Mutex<Option<Book>> = Mutex::new(None);

fn yaml(text: &str, from: &str) -> Result<Map<String, Value>, String> { yaml_serde::from_str(text).map_err(|e| format!("{from}: {e}")) }
fn with<T>(f: impl FnOnce(&mut Book) -> T) -> T {
    let mut g = BOOK.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| Book { materials: yaml(include_str!("materials.yaml"), "materials.yaml").unwrap(), conditions: yaml(include_str!("conditions.yaml"), "conditions.yaml").unwrap(), now: None }))
}

const WEAR: [&str; 7] = ["edges", "chips", "dirt", "grime", "dust", "stains", "rust"];
const PATTERNS: [&str; 11] = ["noise", "clouds", "grunge", "scratches", "smudges", "brushed", "cells", "stripes", "weave", "woodGrain", "hammered"];
const KEYS: [&str; 9] = ["what", "from", "rusts", "base", "under", "wear", "bump", "vary", "also_vary"];

fn check(name: &str, m: &Value) -> Vec<String> {
    let mut bad = vec![];
    let Some(o) = m.as_object() else { return vec![format!("{name}: it is a list of settings, such as from, wear and vary")] };
    for k in o.keys() { if !KEYS.contains(&k.as_str()) { bad.push(format!("{name}: there is no {k}; there are {}", KEYS.join(", "))); } }
    for (k, v) in m["wear"].as_object().into_iter().flatten() {
        if !WEAR.contains(&k.as_str()) { bad.push(format!("{name}: there is no wear {k}; there are {}", WEAR.join(", "))); }
        else if !v.as_f64().is_some_and(|x| (-1.0..=1.0).contains(&x)) { bad.push(format!("{name}: wear {k} is a number from 0 to 1")); }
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
        "wear" => { if out["wear"].is_null() { out["wear"] = json!({}); } for (w, x) in v.as_object().into_iter().flatten() { out["wear"][w] = x.clone(); } }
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
    with(|b| b.now = now);
    Ok(())
}
/// What goes into the file for one material.
pub fn finished(of: &str, metallic: f64, roughness: f64) -> Value {
    // nobody said what it is made of: bare metal, something glossy, or painted steel
    let name = if !of.is_empty() { of } else if metallic > 0.5 { "steel" } else if roughness < 0.2 { "print" } else { "powder_coat" };
    let Ok(mut r) = recipe(name) else { return Value::Null };
    r["made_of"] = json!(name);
    if let Some(c) = with(|b| b.now.clone()) {
        if r["wear"].is_null() { r["wear"] = json!({}); }
        for (k, v) in c["wear"].as_object().into_iter().flatten() {
            let had = r["wear"][k].as_f64().unwrap_or(0.0);
            if (k == "edges" || k == "chips") && had == 0.0 || k == "rust" && r["rusts"] != true { continue; }
            r["wear"][k] = json!(((had + v.as_f64().unwrap_or(0.0)).clamp(0.0, 1.0) * 1000.0).round() / 1000.0);
        }
        if let Some(l) = c["vary"].as_array() { if r["vary"].is_null() { r["vary"] = json!([]); } r["vary"].as_array_mut().unwrap().extend(l.iter().cloned()); }
    }
    if let Some(w) = r["wear"].as_object_mut() { w.retain(|_, v| v.as_f64().unwrap_or(0.0) > 0.0); }
    for k in ["what", "rusts"] { r.as_object_mut().unwrap().remove(k); }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    // one test: the condition is one for the whole program
    #[test]
    fn a_recipe_builds_on_another_and_a_condition_lies_over_it() {
        for n in names() { let r = recipe(&n).unwrap(); assert!(check(&n, &r).is_empty(), "{:?}", check(&n, &r)); }
        learn("greasy: {from: enamel, wear: {grime: 0.9}, also_vary: [{pattern: smudges, mm: 200, shade: 0.4, amount: 0.6}]}", "t", false).unwrap();
        let (a, b) = (recipe("enamel").unwrap(), recipe("greasy").unwrap());
        assert_eq!((b["wear"]["grime"].as_f64(), &b["wear"]["edges"]), (Some(0.9), &a["wear"]["edges"]));
        assert_eq!(b["vary"].as_array().unwrap().len(), a["vary"].as_array().unwrap().len() + 1);
        assert!(learn("x: {wear: {mud: 0.4}}", "t", false).unwrap_err()[0].contains("there is no wear mud; there are edges"));
        assert!(learn("x: {from: velvet}", "t", false).unwrap_err()[0].contains("there is no material velvet"));
        with(|b| { b.materials.remove("x"); });
        condition(&json!("rusted_out")).unwrap();
        assert!(finished("steel", 1.0, 0.4)["wear"]["rust"].as_f64().unwrap() > 0.7);
        assert!(finished("rubber", 0.0, 0.7)["wear"]["rust"].is_null() && finished("rubber", 0.0, 0.7)["wear"]["edges"].is_null());
        condition(&json!({"like": "new", "dust": 0.5})).unwrap();
        assert_eq!(finished("enamel", 0.2, 0.5)["wear"]["dust"], json!(0.5));
        assert!(finished("enamel", 0.2, 0.5)["wear"]["edges"].is_null());
        assert!(condition(&json!("sparkling")).unwrap_err()[0].contains("there are dusty"));
        condition(&Value::Null).unwrap();
    }
}
