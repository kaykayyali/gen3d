//! Finished sub-assemblies. Each lies on z = 0, centred, fills exactly the `size` asked for, and works out its own details from that size, so a designer only says what and how big.
//! On a wall its y points up; on a floor its lower edge faces the front. Every solid in one touches the rest of it.
mod kit;
mod machines;
mod panels;
use kit::*;
pub use kit::ROLES;
use serde::Deserialize;
use serde_json::{json, Value};
use shape::*;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// Width and height (depth, when it lies on a floor), mm.
    pub size: [f64; 2],
    /// How far it stands out from what it is on, mm. Default in proportion.
    #[serde(default)]
    pub high: Option<f64>,
    /// How many rows of keys, dials, rotors, cells, fans or sockets. Default what fits well.
    #[serde(default)]
    pub count: Option<usize>,
    #[serde(default)]
    pub style: Option<String>,
    /// Controls only: what is in each row, from the top.
    #[serde(default)]
    pub rows: Vec<String>,
    #[serde(default = "one")]
    pub seed: u64,
}
fn one() -> u64 { 1 }
/// What a sub-assembly knows when it draws itself; `m` is the short side.
pub(crate) struct Ask<'a> { w: f64, h: f64, m: f64, high: f64, count: Option<usize>, style: &'a str, rows: &'a [String], dice: Dice }

struct Entry {
    name: &'static str,
    makes: &'static str,
    /// What `count` counts, and the most.
    count: Option<(&'static str, usize)>,
    styles: &'static [&'static str],
    /// Default height for a width and height.
    high: fn(f64, f64) -> f64,
    /// Round ones take the short side both ways.
    round: bool,
    draw: fn(&mut Kit, &mut Ask),
}
const ALL: &[Entry] = &[
    Entry { name: "keyboard", makes: "keys in staggered rows on a tray, with a space bar, lit legends and status lamps", count: Some(("rows of keys", 7)), styles: &[], high: |w, h| 0.16 * h.min(0.5 * w), round: false, draw: panels::keyboard },
    Entry { name: "rotors", makes: "a bank of toothed, numbered rotors on an axle along the width, between two bearings: a cipher drum, a counter, a motor", count: Some(("rotors", 14)), styles: &[], high: |w, h| 0.95 * h.min(0.7 * w), round: false, draw: machines::rotors },
    Entry { name: "gauges", makes: "round dials with bezel, lit ticks and a needle on a plate", count: Some(("dials", 40)), styles: &[], high: |w, h| 0.14 * h.min(w), round: false, draw: panels::gauges },
    Entry { name: "battery", makes: "power cells in a cradle with straps, screws, charge lamps and two terminals; plug cables into its sites plus and minus", count: Some(("cells", 16)), styles: &[], high: |w, h| 0.4 * h.min(0.75 * w), round: false, draw: machines::battery },
    Entry { name: "display", makes: "a screen with frame, buttons and a lit picture", count: None, styles: &["wave", "bars", "text", "radar"], high: |w, h| 0.11 * h.min(w), round: false, draw: panels::display },
    Entry { name: "controls", makes: "a control panel; rows lists what is in each row from the top: knobs, switches, buttons, sliders, lamps", count: Some(("columns", 24)), styles: &[], high: |w, h| (0.2 * h.min(w)).min(0.07 * h.max(w)), round: false, draw: panels::controls },
    Entry { name: "cooler", makes: "cooling fins with fans and guards on top; style fins leaves the fans out", count: Some(("fans", 8)), styles: &["fans", "fins"], high: |w, h| 0.32 * h.min(w), round: false, draw: machines::cooler },
    Entry { name: "core", makes: "a standing power core: glowing middle in a cage of posts between two round ends", count: Some(("posts", 12)), styles: &["rod", "orb", "coil"], high: |w, h| 1.15 * h.min(w), round: true, draw: machines::core },
    Entry { name: "hatch", makes: "an access hatch: frame, door with ribs, hinges, handle, screws", count: None, styles: &[], high: |w, h| 0.13 * h.min(w), round: false, draw: machines::hatch },
    Entry { name: "sockets", makes: "round connectors with pins on a plate; plug cables into its sites socket0, socket1 and so on", count: Some(("sockets", 40)), styles: &[], high: |w, h| 0.25 * h.min(w), round: false, draw: panels::sockets },
    Entry { name: "handle", makes: "a grab handle along the width, with grip and screwed feet", count: None, styles: &[], high: |w, h| (0.3 * w).min(2.2 * h), round: false, draw: machines::handle },
    Entry { name: "board", makes: "a circuit board on stand-offs with chips, capacitors, traces, pins and lamps", count: None, styles: &[], high: |w, h| 0.16 * h.min(w), round: false, draw: panels::board },
    Entry { name: "lens", makes: "a camera eye, lamp head or porthole: barrel, focus ring, lit iris, glass dome", count: None, styles: &[], high: |w, h| 0.6 * h.min(w), round: true, draw: machines::lens },
];
pub fn names() -> Vec<&'static str> { ALL.iter().map(|e| e.name).collect() }
pub fn is_kit(name: &str) -> bool { ALL.iter().any(|e| e.name == name) }

pub fn make(name: &str, s: &Spec) -> Result<Made, Vec<String>> {
    let e = ALL.iter().find(|e| e.name == name).ok_or_else(|| vec![format!("there is no sub-assembly {name}; there are {}", names().join(", "))])?;
    let [w, h] = s.size;
    let mut bad = vec![];
    if ![w, h].iter().all(|v| (10.0..=20000.0).contains(v)) { return Err(vec!["size must be 10 to 20000 mm each way".into()]); }
    if w.max(h) > 12.0 * w.min(h) { bad.push(format!("{w} x {h} is too narrow; the long side may be at most 12 x the short one")); }
    let m = w.min(h);
    let usual = (e.high)(w, h);
    let high = s.high.unwrap_or(usual);
    if !(0.35 * usual..=3.0 * usual).contains(&high) { bad.push(format!("high {high} must be between {:.0} and {:.0} for this size; leave it out for {usual:.0}", 0.35 * usual, 3.0 * usual)); }
    match (s.count, e.count) {
        (Some(c), Some((what, most))) if c == 0 || c > most => bad.push(format!("count is the number of {what}: 1 to {most}")),
        (Some(_), None) => bad.push(format!("{name} has no count")),
        _ => {}
    }
    let style = s.style.as_deref().unwrap_or(e.styles.first().copied().unwrap_or(""));
    if !e.styles.contains(&style) && !(e.styles.is_empty() && style.is_empty()) { bad.push(if e.styles.is_empty() { format!("{name} has no style") } else { format!("style must be one of {}", e.styles.join(", ")) }); }
    if !s.rows.is_empty() && name != "controls" { bad.push("rows is only for controls".into()); }
    if s.rows.len() > 12 { bad.push("rows: at most 12".into()); }
    for r in &s.rows { if !panels::ROWS.contains(&r.as_str()) { bad.push(format!("there is no row of {r}; there are {}", panels::ROWS.join(", "))); } }
    if !bad.is_empty() { return Err(bad); }
    let (w, h) = if e.round { (m, m) } else { (w, h) };
    let mut k = Kit::default();
    let mut dice = Dice(s.seed.wrapping_mul(7919).wrapping_add(17));
    for _ in 0..4 { dice.next(); }
    (e.draw)(&mut k, &mut Ask { w, h, m, high, count: s.count, style, rows: &s.rows, dice });
    if !k.sites.iter().any(|s| s.name == "back" || s.name == "base") {
        k.sites.push(Site::new("back", [0.0, 0.0, -1.0], [0.0, 0.0, 0.0], [w, h]));
    }
    Ok(finish(k.parts, vec![], vec![])?.with(k.sites))
}
pub fn help() -> Value {
    let one = |e: &Entry| format!("{}{}{}", e.makes, e.count.map_or(String::new(), |c| format!(". count: {}", c.0)), if e.styles.is_empty() { String::new() } else { format!(". style: {}", e.styles.join(", ")) });
    json!({"name": "library", "role": "kit", "makes": "FINISHED SUB-ASSEMBLIES, each a generator of its own: use its name as gen. They bring their own detail, so place these first and add bare plates and turned pieces only for what is missing",
        "units": "mm; each lies on z = 0, centred, and fills exactly its size; on a wall its y points up, on a floor its lower edge is towards the front",
        "spec of every one": "size: [width, height] (needed); high: how far it stands out, leave it out for good proportions; count; style; seed: another number gives other needle positions and the like",
        "gens": ALL.iter().map(|e| (e.name.to_string(), json!(one(e)))).collect::<serde_json::Map<_, _>>(),
        "colours": format!("paint by role, for example paint {{\"accent\": \"brass\", \"light\": \"cyan\"}}; roles are {}. material paints body, trim paints metal; light takes the first glowing material when it is not painted", ROLES.join(", ")),
        "example items": [{"name": "keys", "gen": "keyboard", "spec": {"size": [220, 90]}, "to": "deck.top", "pos": [0.5, 0.2], "material": "shell", "paint": {"accent": "brass", "light": "cyan"}},
            {"name": "panel", "gen": "controls", "spec": {"size": [120, 80], "rows": ["lamps", "knobs", "switches"]}, "to": "deck.lower"}]})
}

/// n cells in a w x h field, as square as possible: their middles, and the side of the square that fits in each.
pub(crate) fn cells(w: f64, h: f64, n: usize) -> (Vec<[f64; 2]>, f64) {
    let fit = |c: usize| (w / c as f64).min(h / n.div_ceil(c) as f64) - 1e-6 * (c * n.div_ceil(c) - n) as f64;
    let c = (1..=n).max_by(|&a, &b| fit(a).total_cmp(&fit(b))).unwrap();
    let r = n.div_ceil(c);
    let at = |i: usize| { let (x, y) = (i % c, i / c); let here = if y == r - 1 { n - c * (r - 1) } else { c }; [(x as f64 + 0.5 - here as f64 / 2.0) * w / c as f64, (r as f64 / 2.0 - 0.5 - y as f64) * h / r as f64] };
    ((0..n).map(at).collect(), (w / c as f64).min(h / r as f64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use shape::touch::touch;
    fn spec(size: [f64; 2]) -> Spec { Spec { size, high: None, count: None, style: None, rows: vec![], seed: 3 } }
    /// Every solid closed (that is checked by `finish`), all of it one piece, and exactly as big as asked for.
    fn sound(name: &str, s: &Spec) -> Vec<String> {
        let m = match make(name, s) { Ok(m) => m, Err(e) => return vec![format!("{name} {s:?}: {:?}", &e[..e.len().min(4)])] };
        let mut bad = vec![];
        let mut left: Vec<usize> = (1..m.parts.len()).collect();
        let mut todo = vec![0];
        while let Some(i) = todo.pop() { let (on, off): (Vec<usize>, Vec<usize>) = left.into_iter().partition(|&j| touch(&m.parts[i], &m.parts[j])); left = off; todo.extend(on); }
        if !left.is_empty() { bad.push(format!("{name} {s:?}: loose {:?}", left.iter().take(5).map(|&i| &m.parts[i].name).collect::<Vec<_>>())); }
        let (lo, hi) = bounds(&m.parts);
        let e = ALL.iter().find(|e| e.name == name).unwrap();
        let want = if e.round { [s.size[0].min(s.size[1]); 2] } else { s.size };
        for i in 0..2 { if (hi[i] - lo[i] - want[i]).abs() > 0.02 * want[i] || (hi[i] + lo[i]).abs() > 0.02 * want[i] { bad.push(format!("{name} {s:?}: size {lo:?} {hi:?}")); } }
        let high = s.high.unwrap_or((e.high)(s.size[0], s.size[1]));
        if lo[2].abs() > 0.01 || hi[2] > 1.04 * high + 0.2 || hi[2] < 0.8 * high { bad.push(format!("{name} {s:?}: from {} to {}, asked for {high}", lo[2], hi[2])); }
        bad
    }
    fn none(bad: Vec<String>) { assert!(bad.is_empty(), "{} faults\n{}", bad.len(), bad.join("\n")); }
    #[test]
    fn every_one_holds_at_every_size() {
        let mut bad = vec![];
        for e in ALL { for size in [[30.0, 30.0], [200.0, 90.0], [70.0, 180.0], [420.0, 60.0], [1500.0, 900.0]] {
            bad.extend(sound(e.name, &spec(size)));
            for st in e.styles { bad.extend(sound(e.name, &Spec { style: Some(st.to_string()), ..spec(size) })); }
        } }
        none(bad);
    }
    #[test]
    fn counts_heights_and_rows_work() {
        let mut bad = vec![];
        for e in ALL {
            let usual = (e.high)(160.0, 100.0);
            for q in [0.5, 2.0] { bad.extend(sound(e.name, &Spec { high: Some(q * usual), ..spec([160.0, 100.0]) })); }
            if let Some((_, most)) = e.count { for c in [1, 4, most] { bad.extend(sound(e.name, &Spec { count: Some(c), ..spec([300.0, 120.0]) })); } }
        }
        for r in panels::ROWS { bad.extend(sound("controls", &Spec { rows: vec![r.into()], ..spec([160.0, 50.0]) })); }
        bad.extend(sound("controls", &Spec { rows: panels::ROWS.map(String::from).to_vec(), ..spec([160.0, 200.0]) }));
        none(bad);
    }
    #[test]
    fn a_refusal_says_what_would_work() {
        assert!(make("core", &Spec { style: Some("plasma".into()), ..spec([50.0, 50.0]) }).err().unwrap()[0].contains("rod, orb, coil"));
        assert!(make("board", &Spec { count: Some(3), ..spec([50.0, 50.0]) }).is_err());
    }
}
