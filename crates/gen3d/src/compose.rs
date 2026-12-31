//! PROTOTYPE (compose): rooms from a short ask, in two steps with a file an agent can read in between.
//! `block`: {room, topic, seed} -> a block-out, boxes with a kind, a place and a size, laid out so that every door and every
//! box's front can be walked to. `fill`: each box is given to a generator that declares it fits that kind (`fit`); a box no
//! generator fits stays a gray box, with the reason. A generator declares itself in its help: `fits: {kind, min, max, clear}`.
//! Its spec is then {box: [w, d, h], style, seed} and it builds inside x +-w/2, y +-d/2, z 0..h, its back at +y, its front at -y.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use shape::*;
use std::time::Instant;

pub struct Dice(pub u64);
impl Dice {
    pub fn of(seed: u64, k: u64) -> Dice { let mut d = Dice(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ k.wrapping_mul(0xD1B54A32D192ED03)); d.next(); d.next(); d }
    pub fn next(&mut self) -> f64 { self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15); let mut z = self.0; z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB); ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn pick(&mut self, n: usize) -> usize { ((self.next() * n as f64) as usize).min(n.max(1) - 1) }
    pub fn between(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.next() }
    /// a size on a 50 mm grid
    pub fn size(&mut self, r: [f64; 2]) -> f64 { (self.between(r[0], r[1]) / 50.0).round() * 50.0 }
}

// ---------------------------------------------------------------- what fits a box

#[derive(Clone, Debug)]
struct Decl { name: String, kind: String, min: V3, max: V3, clear: f64, styles: Vec<String>, ports: Vec<String>, /** moving parts may reach into the clear space in front */ swings: bool, /** how far a face trim may lap onto the wall round the box: left, right and top */ trim: f64, kit: bool }

/// Every generator that says what box it fits. Scripts say it in their help; the Rust panels of `library` are listed here.
fn catalog() -> Vec<Decl> {
    let v3 = |v: &Value| -> Option<V3> { serde_json::from_value(v.clone()).ok() };
    let strs = |v: &Value| -> Vec<String> { serde_json::from_value(v.clone()).unwrap_or_default() };
    let mut all: Vec<Decl> = gen_script::names().into_iter().filter_map(|n| {
        let h = gen_script::help(&n);
        let f = h.get("fits")?;
        Some(Decl { kind: f["kind"].as_str()?.into(), min: v3(&f["min"])?, max: v3(&f["max"])?, clear: f["clear"].as_f64().unwrap_or(0.0), styles: strs(&f["styles"]), ports: strs(&f["ports"]), swings: f["swings"].as_bool().unwrap_or(false), trim: f["trim"].as_f64().unwrap_or(0.0).clamp(0.0, 60.0), kit: false, name: n })
    }).collect();
    for n in ["controls", "gauges", "display", "sockets", "hatch"] {
        all.push(Decl { name: n.into(), kind: "panel".into(), min: [250.0, 30.0, 250.0], max: [1600.0, 400.0, 1600.0], clear: 600.0, styles: vec![], ports: vec![], swings: false, trim: 0.0, kit: true });
    }
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}
pub fn kinds() -> Value {
    let mut m = serde_json::Map::new();
    for d in catalog() { m.entry(d.kind.clone()).or_insert(json!([])).as_array_mut().unwrap().push(json!({"gen": d.name, "min": d.min, "max": d.max, "clear": d.clear, "styles": d.styles, "ports": d.ports})); }
    Value::Object(m)
}

/// "Make something of kind K in this box": {kind, box: [w, d, h], style?, seed?, gen?: one generator by name}.
/// The answer stands on z = 0, centred on x, its back on the box's back (+y). Or the reasons, one a generator tried.
pub fn fit(ask: &Value) -> Result<Made, Vec<String>> {
    let kind = ask["kind"].as_str().ok_or_else(|| vec!["fit: kind is needed".to_string()])?;
    let bx: V3 = serde_json::from_value(ask["box"].clone()).map_err(|_| vec!["fit: box is [width, depth, height] in mm".to_string()])?;
    let seed = ask["seed"].as_f64().unwrap_or(1.0) as u64;
    let style = ask["style"].as_str().filter(|s| !s.is_empty());
    let all = catalog();
    let mut of_kind: Vec<&Decl> = all.iter().filter(|d| d.kind == kind).collect();
    if let Some(g) = ask["gen"].as_str() { of_kind.retain(|d| d.name == g); }
    if of_kind.is_empty() { let mut k: Vec<&str> = all.iter().map(|d| d.kind.as_str()).collect(); k.dedup(); k.sort(); k.dedup(); return Err(vec![format!("no generator makes a {kind}{}; the kinds are {}", ask["gen"].as_str().map_or(String::new(), |g| format!(" under the name {g}")), k.join(", "))]); }
    let mut why = vec![];
    let mut can: Vec<&Decl> = vec![];
    for d in of_kind {
        if let Some(i) = (0..3).find(|&i| bx[i] + 0.5 < d.min[i]) { why.push(format!("{}: the box is {} mm {}, it needs {} or more", d.name, bx[i], ["wide", "deep", "high"][i], d.min[i])); }
        else if style.is_some_and(|s| !d.styles.is_empty() && !d.styles.iter().any(|x| x == s)) { why.push(format!("{}: it has no style {}; it has {}", d.name, style.unwrap(), d.styles.join(", "))); }
        else { can.push(d); }
    }
    if can.is_empty() { return Err(why); }
    let first = Dice::of(seed, 77).pick(can.len());
    for k in 0..can.len() {
        let d = can[(first + k) % can.len()];
        let inner = [bx[0].min(d.max[0]), bx[1].min(d.max[1]), bx[2].min(d.max[2])];
        let made = if d.kit { kit_panel(&d.name, inner, seed) } else { { let mut spec = json!({"box": inner, "style": style, "seed": seed}); for (k, v) in ask["with"].as_object().into_iter().flatten() { spec[k] = v.clone(); } crate::scene::call(&d.name, &spec) } };
        let mut m = match made { Ok(m) => m, Err(e) => { why.extend(e.into_iter().map(|x| format!("{}: {x}", d.name))); continue; } };
        // the parent knows nothing of the child, so it measures it: nothing may leave the box (but what swings, to the front)
        let (lo, hi) = bounds(&m.parts);
        let front = if d.swings { d.clear } else { 0.0 };
        let out = [-inner[0] / 2.0 - d.trim - lo[0], hi[0] - inner[0] / 2.0 - d.trim, -inner[1] / 2.0 - front - lo[1], hi[1] - inner[1] / 2.0, -lo[2], hi[2] - inner[2] - d.trim];
        if let Some(i) = (0..6).find(|&i| out[i] > 1.0) { why.push(format!("{}: generator fault, please report: it leaves its box by {:.0} mm to the {}", d.name, out[i], ["left", "right", "front", "back", "bottom", "top"][i])); continue; }
        m.apply(&Xf::shift([0.0, (bx[1] - inner[1]) / 2.0, 0.0]));
        m.report["gen"] = json!(d.name);
        m.report["fit"] = json!({"kind": kind, "box": bx, "used": inner, "clear": d.clear, "ports": m.ports.iter().map(|p| p.name.clone()).collect::<Vec<_>>()});
        return Ok(m);
    }
    Err(why)
}
/// A Rust generator behind the same contract: a library panel stood up against the back of its box.
fn kit_panel(name: &str, b: V3, seed: u64) -> Result<Made, Vec<String>> {
    let spec = |high: Option<f64>| -> Result<Made, Vec<String>> { crate::scene::call(name, &match high { Some(h) => json!({"size": [b[0], b[2]], "seed": seed, "high": h}), None => json!({"size": [b[0], b[2]], "seed": seed}) }) };
    let mut m = spec(None)?;
    if bounds(&m.parts).1[2] > b[1] { m = spec(Some(b[1] * 0.98))?; }
    m.apply(&Xf { t: [0.0, b[1] / 2.0, b[2] / 2.0], ..Xf::face([0.0, -1.0, 0.0]) });
    Ok(m)
}

// ---------------------------------------------------------------- block-out

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask { /** inside width (x), depth (y) and height, mm */ pub room: V3, pub topic: String, #[serde(default = "one")] pub seed: u64, /** the state it is in: a name in conditions.yaml, or the wear itself */ #[serde(default)] pub condition: Value }
fn one() -> u64 { 1 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Block { pub room: V3, pub topic: String, pub seed: u64, pub style: String, /** wall thickness */ pub wall: f64, pub boxes: Vec<Slot>, #[serde(default)] pub condition: Value, #[serde(default)] pub notes: Vec<String> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Slot {
    pub id: String, pub kind: String,
    /// n, e, s, w: the wall its back is on; none for an island
    #[serde(default)] pub wall: Option<String>,
    /// middle of its footprint, and its underside
    pub at: V3,
    /// degrees about z; at 0 its back faces +y (north) and its front -y
    pub turn: f64,
    /// width, depth, height
    pub size: V3,
    /// free floor kept in front of it
    pub clear: f64,
    pub seed: u64,
    /// name one generator instead of letting the fit choose
    #[serde(default, skip_serializing_if = "Option::is_none")] pub gen: Option<String>,
    /// free wall kept at each of its ends, for the pipes of ports that point along the wall
    #[serde(default, skip_serializing_if = "is_zero")] pub beside: f64,
}
fn is_zero(v: &f64) -> bool { *v == 0.0 }
#[derive(Clone, Debug, Deserialize)]
struct Entry { kind: String, #[serde(default = "onef")] weight: f64, w: [f64; 2], d: [f64; 2], h: [f64; 2], #[serde(default)] z: [f64; 2], #[serde(default)] clear: f64,
    /// one generator by name, and how many of them a room has at least and at most
    #[serde(default)] gen: Option<String>, #[serde(default)] min: usize, #[serde(default = "many")] max: usize,
    /// things of one zone stand together: `plant` gets the longest wall without a door and the wall next to it, the rest gets the others
    #[serde(default)] zone: String,
    /// `door`: next to a door, as a fire extinguisher is
    #[serde(default)] by: String,
    /// free wall kept at each of its ends: a pump's suction points along the wall and its pipe needs room to turn up
    #[serde(default)] beside: f64 }
fn many() -> usize { 99 }
fn onef() -> f64 { 1.0 }
#[derive(Clone, Debug, Deserialize)]
struct Topic { style: String, doors: [usize; 2], wall: Vec<Entry>, #[serde(default)] island: Vec<Entry>, #[serde(default)] islands: [usize; 2], /** share of wall length that is tried */ #[serde(default = "onef")] fill: f64 }

type Rect = [f64; 4];
fn hits(a: &Rect, b: &Rect) -> bool { a[0] < b[2] - 1.0 && b[0] < a[2] - 1.0 && a[1] < b[3] - 1.0 && b[1] < a[3] - 1.0 }
fn grown(r: &Rect, d: f64) -> Rect { [r[0] - d, r[1] - d, r[2] + d, r[3] + d] }
impl Slot {
    fn xf(&self) -> Xf { Xf::shift(self.at).after(&Xf::turn([0.0, 0.0, self.turn])) }
    fn front(&self) -> V3 { Xf::turn([0.0, 0.0, self.turn]).dir([0.0, -1.0, 0.0]) }
    fn rect_of(&self, y0: f64, y1: f64) -> Rect {
        let x = self.xf();
        let (a, b) = (x.p([-self.size[0] / 2.0, y0, 0.0]), x.p([self.size[0] / 2.0, y1, 0.0]));
        [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
    }
    pub fn foot(&self) -> Rect { self.rect_of(-self.size[1] / 2.0, self.size[1] / 2.0) }
    /// its footprint with the free wall at its ends
    fn wide(&self) -> Rect { let x = self.xf(); let (a, b) = (x.p([-self.size[0] / 2.0 - self.beside, -self.size[1] / 2.0, 0.0]), x.p([self.size[0] / 2.0 + self.beside, self.size[1] / 2.0, 0.0])); [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])] }
    fn space(&self) -> Rect { self.rect_of(-self.size[1] / 2.0 - self.clear, -self.size[1] / 2.0) }
    /// where someone stands to use it
    fn stand(&self) -> V3 { add(self.at, mul(self.front(), self.size[1] / 2.0 + 450.0)) }
}
pub const WALLS: [(&str, f64); 4] = [("n", 0.0), ("e", -90.0), ("s", 180.0), ("w", 90.0)];
const AISLE: f64 = 900.0;

fn topics() -> Result<serde_json::Map<String, Value>, Vec<String>> {
    let p = gen_script::dirs().into_iter().map(|d| d.join("topics.json")).find(|p| p.is_file()).ok_or_else(|| vec!["no topics.json in the script folders".to_string()])?;
    serde_json::from_str(&std::fs::read_to_string(&p).map_err(|e| vec![e.to_string()])?).map_err(|e| vec![format!("{}: {e}", p.display())])
}
pub fn block(a: &Ask) -> Result<Block, Vec<String>> {
    let ts = topics()?;
    let t: Topic = serde_json::from_value(ts.get(&a.topic).cloned().ok_or_else(|| vec![format!("there is no topic {}; there are {}", a.topic, ts.keys().cloned().collect::<Vec<_>>().join(", "))])?).map_err(|e| vec![format!("topic {}: {e}", a.topic)])?;
    let [w, d, h] = a.room;
    if w < 2500.0 || d < 2500.0 || !(2200.0..=8000.0).contains(&h) || w > 40000.0 || d > 40000.0 { return Err(vec!["room is [width, depth, height] in mm: 2500 to 40000 wide and deep, 2200 to 8000 high".into()]); }
    let wall = 150.0;
    let mut dice = Dice::of(a.seed, 1);
    let mut out = Block { room: a.room, topic: a.topic.clone(), seed: a.seed, style: t.style.clone(), wall, condition: a.condition.clone(), boxes: vec![], notes: vec![] };
    let len = |i: usize| if i % 2 == 0 { w } else { d };
    // a slot with its back on wall i, its middle u along the wall (seen from inside, left to right is -u to +u in its own frame)
    let on_wall = |i: usize, u: f64, size: V3, z: f64, sink: f64| -> (V3, f64) {
        let turn = WALLS[i].1;
        let back = (if i % 2 == 0 { d } else { w }) / 2.0 + sink - size[1] / 2.0;
        let x = Xf::turn([0.0, 0.0, turn]);
        (add(x.dir([u, back, 0.0]), [0.0, 0.0, z]), turn)
    };
    // doors first: everything else keeps out of their way
    let n_doors = t.doors[0] + dice.pick(t.doors[1].max(t.doors[0]) - t.doors[0] + 1);
    let mut door_walls: Vec<usize> = vec![];
    for k in 0..n_doors {
        let mut i = dice.pick(4);
        while door_walls.contains(&i) { i = (i + 1) % 4; }
        door_walls.push(i);
        let dw = dice.size([900.0, 1200.0]);
        let u = dice.size([-(len(i) / 2.0 - 700.0 - dw / 2.0), len(i) / 2.0 - 700.0 - dw / 2.0]);
        let size = [dw, wall, 2100.0];
        let (at, turn) = on_wall(i, u, size, 0.0, wall);
        out.boxes.push(Slot { id: format!("door{}", k + 1), kind: "door".into(), wall: Some(WALLS[i].0.into()), at, turn, size, clear: 1200.0, seed: Dice::of(a.seed, 100 + k as u64).0 % 100000, gen: None, beside: 0.0 });
    }
    let free = |boxes: &[Slot], s: &Slot| -> bool { boxes.iter().all(|o| !hits(&grown(&s.foot(), 50.0), &o.foot()) && !hits(&s.foot(), &o.space()) && !hits(&s.space(), &o.foot()) && !hits(&s.wide(), &o.foot()) && !hits(&s.foot(), &o.wide())) };
    let mut count = std::collections::HashMap::<String, usize>::new();
    let mut name = |kind: &str| { let c = count.entry(kind.to_string()).or_insert(0); *c += 1; format!("{kind}{c}") };
    let mut had = vec![0usize; t.wall.len()];
    // what belongs next to a door goes there before the walls fill up
    for (n, e) in t.wall.iter().enumerate().filter(|(_, e)| e.by == "door") {
        for (k, &i) in door_walls.iter().enumerate() {
            if had[n] >= e.max { break; }
            let door = out.boxes[k].clone();
            let du = dot(door.at, Xf::turn([0.0, 0.0, WALLS[i].1]).dir([1.0, 0.0, 0.0]));
            let size = [dice.size(e.w), dice.size(e.d), dice.size(e.h)];
            let (z, first) = (dice.size(e.z), if dice.next() < 0.5 { -1.0 } else { 1.0 });
            for side in [first, -first] {
                let u = du + side * (door.size[0] / 2.0 + 200.0 + size[0] / 2.0);
                if u.abs() + size[0] / 2.0 > len(i) / 2.0 - 50.0 { continue; }
                let (at, turn) = on_wall(i, u, size, z, 0.0);
                let s = Slot { id: String::new(), kind: e.kind.clone(), wall: Some(WALLS[i].0.into()), at, turn, size, clear: e.clear, seed: Dice::of(a.seed, 900 + k as u64).0 % 100000, gen: e.gen.clone(), beside: e.beside };
                if free(&out.boxes, &s) { had[n] += 1; out.boxes.push(Slot { id: name(&e.kind), ..s }); break; }
            }
        }
    }
    // the plant takes the longest wall without a door and one next to it; its machines stay close enough to pipe up
    let score = |i: usize| len(i) - if door_walls.contains(&i) { 2500.0 } else { 0.0 };
    let best = (0..4).max_by(|&p, &q| score(p).total_cmp(&score(q)).then(q.cmp(&p))).unwrap();
    let next = if score((best + 1) % 4) >= score((best + 3) % 4) { (best + 1) % 4 } else { (best + 3) % 4 };
    let zoned = t.wall.iter().any(|e| e.zone == "plant");
    for i in [best, next, (best + 2) % 4, (2 * best + 4 - next) % 4] {
        let l = len(i);
        let here = |e: &Entry| e.by.is_empty() && (!zoned || (e.zone == "plant") == (i == best || i == next) || (i == next && e.zone.is_empty()));
        let mut u = -l / 2.0 + dice.between(100.0, 600.0);
        let mut tries = 0;
        while u < l / 2.0 - 300.0 && tries < 60 {
            tries += 1;
            u = (u / 50.0).round() * 50.0;                 // places an agent can read and retype
            if dice.next() > t.fill { u += dice.between(600.0, 1500.0); continue; }
            // what the room must have comes first, then by weight what it may have more of
            let short: Vec<usize> = (0..t.wall.len()).filter(|&n| here(&t.wall[n]) && had[n] < t.wall[n].min).collect();
            let open: Vec<usize> = if short.is_empty() { (0..t.wall.len()).filter(|&n| here(&t.wall[n]) && had[n] < t.wall[n].max).collect() } else { short };
            if open.is_empty() { break; }
            let mut pick = dice.next() * open.iter().map(|&n| t.wall[n].weight).sum::<f64>();
            let n = open.iter().copied().find(|&n| { pick -= t.wall[n].weight; pick <= 0.0 }).unwrap_or(open[0]);
            let e = &t.wall[n];
            let mut size = [dice.size(e.w), dice.size(e.d), dice.size(e.h).min(h - 100.0)];
            u = u.max(-l / 2.0 + e.beside);
            let end = l / 2.0 - 50.0f64.max(e.beside);
            if u + size[0] > end { size[0] = ((end - u) / 50.0).floor() * 50.0; if size[0] < e.w[0] { u += 200.0; continue; } }
            let z = if e.z[1] > 0.0 { dice.size(e.z).min(h - size[2] - 100.0) } else { 0.0 };
            let (at, turn) = on_wall(i, u + size[0] / 2.0, size, z, 0.0);
            let s = Slot { id: String::new(), kind: e.kind.clone(), wall: Some(WALLS[i].0.into()), at, turn, size, clear: e.clear, seed: Dice::of(a.seed, 1000 + 100 * i as u64 + tries).0 % 100000, gen: e.gen.clone(), beside: e.beside };
            if !free(&out.boxes, &s) { u += 200.0; continue; }
            u += size[0] + dice.between(100.0, if e.zone == "plant" { 400.0 } else { 700.0 });
            had[n] += 1;
            out.boxes.push(Slot { id: name(&e.kind), ..s });
        }
    }
    for (e, n) in t.wall.iter().zip(&had) { if *n < e.min { out.notes.push(format!("room for {n} of the {} {} it should have: a longer wall or fewer doors would help", e.min, e.gen.as_ref().unwrap_or(&e.kind))); } }
    // islands: free standing, an aisle all round
    if !t.island.is_empty() {
        let want = t.islands[0] + dice.pick(t.islands[1].max(t.islands[0]) - t.islands[0] + 1);
        let (mut got, mut tries) = (0, 0);
        while got < want && tries < 40 {
            tries += 1;
            let e = &t.island[dice.pick(t.island.len())];
            let size = [dice.size(e.w), dice.size(e.d), dice.size(e.h).min(h - 100.0)];
            let turn = [0.0, 90.0, 180.0, -90.0][dice.pick(4)];
            let at = [dice.size([-w / 2.0, w / 2.0]), dice.size([-d / 2.0, d / 2.0]), 0.0];
            let s = Slot { id: String::new(), kind: e.kind.clone(), wall: None, at, turn, size, clear: AISLE, seed: Dice::of(a.seed, 5000 + tries).0 % 100000, gen: e.gen.clone(), beside: 0.0 };
            let r = grown(&s.foot(), AISLE);
            if r[0] < -w / 2.0 || r[1] < -d / 2.0 || r[2] > w / 2.0 || r[3] > d / 2.0 || out.boxes.iter().any(|o| hits(&r, &o.foot()) || hits(&s.foot(), &o.space())) { continue; }
            got += 1;
            out.boxes.push(Slot { id: name(&e.kind), ..s });
        }
        if got < want { out.notes.push(format!("{want} islands were wanted, {got} have an aisle of {AISLE} mm all round")); }
    }
    // walk it: from the first door, on a 100 mm grid, a person 600 wide; what cannot be stood in front of is taken out
    loop {
        let (reached, share) = walk(&out);
        match out.boxes.iter().position(|s| !reached(s.stand())) {
            Some(0) => return Err(vec!["generator fault in block, please report: the first door is walled in".into()]),
            Some(i) => { let s = out.boxes.remove(i); out.notes.push(format!("{} was taken out: nobody can walk to its front", s.id)); }
            None => { out.notes.push(format!("every door and every front can be walked to; {:.0}% of the floor is free to walk", 100.0 * share)); break; }
        }
    }
    Ok(out)
}
/// Which points of the floor a person reaches from the first door, and the share of the floor that is.
fn walk(b: &Block) -> (impl Fn(V3) -> bool, f64) {
    let (c, [w, d, _]) = (100.0, b.room);
    let (nx, ny) = ((w / c) as usize, (d / c) as usize);
    let cell = move |p: V3| -> Option<usize> { let (i, j) = (((p[0] + w / 2.0) / c).floor(), ((p[1] + d / 2.0) / c).floor()); (i >= 0.0 && j >= 0.0 && (i as usize) < nx && (j as usize) < ny).then(|| j as usize * nx + i as usize) };
    let feet: Vec<Rect> = b.boxes.iter().filter(|s| s.kind != "door").map(|s| grown(&s.foot(), 300.0)).collect();
    let open: Vec<bool> = (0..nx * ny).map(|k| { let (x, y) = ((k % nx) as f64 * c + c / 2.0 - w / 2.0, (k / nx) as f64 * c + c / 2.0 - d / 2.0);
        x.abs() < w / 2.0 - 300.0 + c && y.abs() < d / 2.0 - 300.0 + c && !feet.iter().any(|r| x > r[0] && x < r[2] && y > r[1] && y < r[3]) }).collect();
    let mut seen = vec![false; nx * ny];
    let mut todo: Vec<usize> = b.boxes.first().and_then(|s| cell(s.stand())).into_iter().collect();
    for &k in &todo { seen[k] = true; }
    while let Some(k) = todo.pop() {
        let (i, j) = (k % nx, k / nx);
        for (di, dj) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
            let (p, q) = (i as i64 + di, j as i64 + dj);
            if p < 0 || q < 0 || p >= nx as i64 || q >= ny as i64 { continue; }
            let n = q as usize * nx + p as usize;
            if open[n] && !seen[n] { seen[n] = true; todo.push(n); }
        }
    }
    let share = seen.iter().filter(|x| **x).count() as f64 / (nx * ny) as f64;
    (move |p: V3| cell(p).is_some_and(|k| seen[k]), share)
}

// ---------------------------------------------------------------- fill

pub fn cuboid(name: &str, m: Material, lo: V3, hi: V3) -> Part {
    let mut p = Part::loft(name, m, &[(cut_rect(hi[0] - lo[0], hi[1] - lo[1], 2.0), 0.0), (cut_rect(hi[0] - lo[0], hi[1] - lo[1], 2.0), hi[2] - lo[2])]);
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, lo[2]];
    for v in &mut p.v { *v = add(*v, c); }
    p
}
const GRAY: Material = Material::new("M_Blockout", [0.5, 0.5, 0.52], 0.0, 0.8);
const SPACE: Material = Material::new("M_Blockout_Clear", [0.75, 0.62, 0.2], 0.0, 0.9);
fn tint(kind: &str) -> Material {
    match kind { "machine" => Material::new("M_Block_Machine", [0.75, 0.38, 0.12], 0.0, 0.8), "cabinet" => Material::new("M_Block_Cabinet", [0.15, 0.35, 0.7], 0.0, 0.8),
        "panel" => Material::new("M_Block_Panel", [0.15, 0.55, 0.3], 0.0, 0.8), "door" => Material::new("M_Block_Door", [0.6, 0.12, 0.12], 0.0, 0.8), _ => GRAY }
}
fn digest(parts: &[Part]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for p in parts { for v in &p.v { for x in v { h = (h ^ (x * 100.0).round() as i64 as u64).wrapping_mul(0x100000001b3); } } }
    format!("{:08x}", h as u32)
}
pub struct How { pub gray: bool, pub only: Option<String>, pub walls: Option<f64>, pub merge: bool }

pub fn fill(b: &Block, how: &How) -> Result<Made, Vec<String>> {
    if !b.condition.is_null() { shape::materials::condition(&b.condition)?; }
    if let Some(o) = &how.only { if !b.boxes.iter().any(|s| &s.id == o) { return Err(vec![format!("there is no box {o}; there are {}", b.boxes.iter().map(|s| s.id.clone()).collect::<Vec<_>>().join(", "))]); } }
    let (mut parts, mut sites, mut ports, mut rows) = (vec![], vec![], vec![], vec![]);
    if how.only.is_none() {
        parts.extend(crate::shell::make(b, how.walls));
    }
    for s in b.boxes.iter().filter(|s| how.only.as_ref().is_none_or(|o| o == &s.id)) {
        let t0 = Instant::now();
        let gray = |m: Material| Made { parts: vec![cuboid("box", m, [-s.size[0] / 2.0, -s.size[1] / 2.0, 0.0], [s.size[0] / 2.0, s.size[1] / 2.0, s.size[2]])], ports: vec![], frames: vec![], sites: vec![], path: vec![], motions: vec![], traces: vec![], report: json!({}) };
        let (mut m, row) = if how.gray { (gray(tint(&s.kind)), json!({"id": s.id, "kind": s.kind})) } else {
            match fit(&json!({"kind": s.kind, "box": s.size, "style": b.style, "seed": s.seed, "gen": s.gen})) {
                Ok(m) => { let r = json!({"id": s.id, "kind": s.kind, "gen": m.report["gen"], "ports": m.report["fit"]["ports"]}); (m, r) }
                Err(e) => (gray(GRAY), json!({"id": s.id, "kind": s.kind, "gray": e})),
            }
        };
        let mut row = row;
        let legacy_moves = gen_script::moves(row["gen"].as_str().unwrap_or("")) && m.motions.is_empty();
        if how.merge && row.get("gen").is_some() && !legacy_moves {
            let seps = m.separables();
            let regs = m.regions();
            let mr = csg::merge_with_identity(std::mem::take(&mut m.parts), &m.motions, &seps, &regs).map_err(|e| vec![e])?;
            row["not_merged"] = json!(mr.not_merged.len());
            m.parts = mr.parts;
            m.motions = mr.motions;
        }
        if row.get("gen").is_some() { let (lo, hi) = bounds(&m.parts); row["fills"] = json!(format!("{:.0}%", 100.0 * (0..3).map(|i| hi[i] - lo[i]).product::<f64>() / s.size.iter().product::<f64>())); }
        if how.gray && s.clear > 0.0 { m.parts.push(cuboid("clear", SPACE, [-s.size[0] / 2.0, -s.size[1] / 2.0 - s.clear, -s.at[2]], [s.size[0] / 2.0, -s.size[1] / 2.0, -s.at[2] + 6.0])); }
        m.apply(&s.xf());
        row["digest"] = json!(digest(&m.parts)); row["triangles"] = json!(m.parts.iter().map(|p| p.t.len()).sum::<usize>()); row["parts"] = json!(m.parts.len()); row["ms"] = json!(t0.elapsed().as_millis() as u64);
        rows.push(row);
        for mut p in m.parts { p.name = format!("{}.{}", s.id, p.name); parts.push(p); }
        for mut q in m.sites { q.name = format!("{}.{}", s.id, q.name); sites.push(q); }
        for mut q in m.ports { q.name = format!("{}.{}", s.id, q.name); ports.push(q); }
    }
    // the systems layer: pipes and cables between the ports of what was just made (connect.rs)
    let systems = (!how.gray && how.only.is_none()).then(|| crate::connect::systems(b, &ports, &mut parts));
    let grays = rows.iter().filter(|r| r.get("gray").is_some()).count();
    let mut made = finish(parts, ports, vec![])?.with(sites);
    made.report["parts"] = json!(made.parts.len());
    made.report["boxes"] = json!(rows);
    made.report["filled"] = json!(if how.gray { 0 } else { rows.len() - grays });
    made.report["left_gray"] = json!(if how.gray { rows.len() } else { grays });
    made.report["notes"] = json!(b.notes);
    if let Some(s) = systems { made.report["systems"] = s; }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// the prototype's scripts and topics are not in `scripts/` (no briefs): the tests name both folders
    /// (one setting for all of them, set once: they run at the same time)
    fn proto() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let d = std::env::temp_dir().join("gen3d_compose_loop"); std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("ouroboros.rhai"), "fn help() { #{ makes: \"itself\" } }\nfn make(s) { let m = model(); m.place(\"again\", gen(\"ouroboros\", #{})); m }\n").unwrap();
            let r = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
            std::env::set_var("GEN3D_SCRIPTS", format!("{r}/crates/gen3d/tests/proto;{r}/scripts;{}", d.display())); gen_script::hooks(crate::scene::call, fit);
        });
    }
    fn ask(seed: u64) -> Ask { Ask { room: [7000.0, 5000.0, 2800.0], topic: "maintenance".into(), seed, condition: Value::Null } }
    #[test]
    fn a_seed_gives_the_same_room_again_and_another_seed_another() {
        proto();
        let j = |s: u64| serde_json::to_string(&block(&ask(s)).unwrap()).unwrap();
        assert_eq!(j(1), j(1));
        assert!(j(1) != j(2) && j(2) != j(3) && j(1) != j(3));
    }
    #[test]
    fn nothing_overlaps_and_every_front_is_reached_over_many_seeds() {
        proto();
        for seed in 1..=40 { for room in [[7000.0, 5000.0, 2800.0], [3000.0, 3000.0, 2400.0], [12000.0, 4000.0, 3500.0]] {
            let b = block(&Ask { room, ..ask(seed) }).unwrap_or_else(|e| panic!("{seed} {room:?}: {e:?}"));
            let (reached, _) = walk(&b);
            for (i, s) in b.boxes.iter().enumerate() {
                assert!(reached(s.stand()), "{seed} {room:?}: {} cannot be reached", s.id);
                for o in &b.boxes[i + 1..] { assert!(!hits(&s.foot(), &o.foot()) && !hits(&s.foot(), &o.space()) && !hits(&s.space(), &o.foot()), "{seed} {room:?}: {} and {}", s.id, o.id); }
                if s.kind != "door" { let f = s.foot(); assert!(f[0] > -room[0] / 2.0 - 1.0 && f[2] < room[0] / 2.0 + 1.0 && f[1] > -room[1] / 2.0 - 1.0 && f[3] < room[1] / 2.0 + 1.0, "{seed} {room:?}: {} is outside", s.id); }
            }
        } }
    }
    #[test]
    fn a_fit_answers_with_a_thing_in_its_box_or_with_the_reason() {
        proto();
        for seed in 1..=12 { for kind in ["machine", "cabinet", "panel", "door"] {
            let bx = match kind { "machine" => [1400.0, 800.0, 1500.0], "cabinet" => [900.0, 500.0, 1900.0], "panel" => [800.0, 150.0, 600.0], _ => [1000.0, 150.0, 2100.0] };
            let m = fit(&json!({"kind": kind, "box": bx, "style": "industrial", "seed": seed})).unwrap_or_else(|e| panic!("{kind} {seed}: {e:?}"));
            let (lo, hi) = bounds(&m.parts);
            let t = if kind == "door" { 60.0 } else { 0.0 };            // a door's face trim laps onto the wall
            assert!(lo[0] > -bx[0] / 2.0 - t - 1.0 && hi[0] < bx[0] / 2.0 + t + 1.0 && hi[1] < bx[1] / 2.0 + 1.0 && lo[2] > -1.0 && hi[2] < bx[2] + t + 1.0, "{kind} {seed}: {lo:?} {hi:?}");
        } }
        let no = fit(&json!({"kind": "machine", "box": [500, 300, 600]})).err().unwrap();
        // every machine there is says what it needs: the three stand-ins of the tests, and whatever scripts/ has
        assert!(no.len() >= 3 && no.iter().all(|x| x.contains("it needs")) && ["pump", "tank", "winder"].iter().all(|k| no.iter().any(|x| x.starts_with(&format!("{k}:")))), "{no:?}");
        assert!(fit(&json!({"kind": "throne", "box": [500, 300, 600]})).err().unwrap()[0].contains("the kinds are"));
    }
    #[test]
    fn a_box_changed_by_hand_changes_only_itself_and_a_box_nothing_fits_stays_gray() {
        proto();
        let b = block(&ask(1)).unwrap();
        let how = How { gray: false, only: None, walls: None, merge: false };
        let rows = |b: &Block| -> Vec<(String, String)> { fill(b, &how).unwrap().report["boxes"].as_array().unwrap().iter().map(|r| (r["id"].as_str().unwrap().to_string(), r["digest"].as_str().unwrap().to_string())).collect() };
        let before = rows(&b);
        let mut c = b.clone();
        let i = c.boxes.iter().position(|s| s.kind == "bench").unwrap();
        c.boxes[i].seed += 1; c.boxes[i].size[2] -= 100.0;
        let after = rows(&c);
        let changed: Vec<&String> = before.iter().zip(&after).filter(|(x, y)| x.1 != y.1).map(|(x, _)| &x.0).collect();
        assert_eq!(changed, vec![&c.boxes[i].id]);
        c.boxes[i].kind = "throne".into(); c.boxes[i].gen = None;
        let r = fill(&c, &how).unwrap().report;
        assert!(r["boxes"].as_array().unwrap().iter().any(|x| x["kind"] == "throne" && x["gray"][0].as_str().unwrap().contains("no generator makes a throne")), "{r}");
    }
    #[test]
    fn safety_lines_never_lie_on_each_other() {
        proto();
        for seed in 1..=40 {
            let mut l = vec![]; crate::shell::lines(&block(&ask(seed)).unwrap(), &mut l);
            let r: Vec<(V3, V3)> = l.iter().map(|p| bounds(std::slice::from_ref(p))).collect();
            for i in 0..r.len() { for j in 0..i { assert!((0..2).any(|k| r[i].1[k] <= r[j].0[k] + 0.5 || r[j].1[k] <= r[i].0[k] + 0.5), "seed {seed}: {:?} {:?}", r[i], r[j]); } }
        }
    }
    #[test]
    fn a_generator_that_calls_itself_is_stopped_with_the_reason() {
        proto();
        let e = crate::scene::call("ouroboros", &json!({})).err().unwrap();
        assert!(e[0].contains("the limit is 5"), "{e:?}");
    }
}
