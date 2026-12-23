//! The small parts every sub-assembly is put together from. A part's name starts with its role (body, metal, dark, accent, light, screen), and a scene paints by role.
use shape::*;
use std::collections::HashMap;
use std::f64::consts::TAU;

pub const BODY: &str = "body";
pub const METAL: &str = "metal";
pub const DARK: &str = "dark";
pub const ACCENT: &str = "accent";
pub const LIGHT: &str = "light";
pub const SCREEN: &str = "screen";
pub const ROLES: [&str; 6] = [BODY, METAL, DARK, ACCENT, LIGHT, SCREEN];
fn paint(role: &str) -> Material {
    match role {
        BODY => Material::new("M_Kit_Body", [0.09, 0.11, 0.14], 0.6, 0.45).of("enamel"), DARK => Material::new("M_Kit_Dark", [0.015, 0.016, 0.02], 0.1, 0.55).of("powder_coat"),
        ACCENT => Material::new("M_Kit_Accent", [0.62, 0.36, 0.1], 1.0, 0.3).of("brass"), LIGHT => Material::glow("M_Kit_Light", [0.02, 0.75, 1.0], 2.5),
        SCREEN => Material::new("M_Kit_Screen", [0.01, 0.02, 0.03], 0.2, 0.12), _ => Material { name: "M_Kit_Metal", ..FITTING },
    }
}
pub const UP: V3 = [0.0, 0.0, 1.0];

#[derive(Default)]
pub struct Kit { pub parts: Vec<Part>, pub sites: Vec<Site>, n: HashMap<String, usize> }
impl Kit {
    pub fn add(&mut self, role: &str, what: &str, mut p: Part, f: &Xf) {
        let n = self.n.entry(format!("{role}_{what}")).or_default();
        p.name = format!("{role}_{what}{n}");
        *n += 1;
        p.material = paint(role);
        for v in &mut p.v { *v = f.p(*v); }
        self.parts.push(p);
    }
    /// A slab with cut corners and a bevelled top, from z0 to z1.
    pub fn slab(&mut self, role: &str, what: &str, at: [f64; 2], size: [f64; 2], z: [f64; 2], cut: f64) { self.slab_on(role, what, &Xf::shift([at[0], at[1], 0.0]), size, z, cut) }
    pub fn slab_on(&mut self, role: &str, what: &str, f: &Xf, [x, y]: [f64; 2], [a, b]: [f64; 2], cut: f64) {
        let m = x.min(y);
        let c = cut.clamp(0.02 * m, 0.45 * m);
        let e = (0.14 * (b - a)).min(0.09 * m).min(0.6 * c + 0.02 * m);
        self.add(role, what, Part::loft("", FITTING, &[(cut_rect(x, y, c), a), (cut_rect(x, y, c), b - e), (inset(x, y, c, e), b)]), f);
    }
    /// A slab that gets smaller to the top: a key, a button, a fairing.
    pub fn taper(&mut self, role: &str, what: &str, at: [f64; 2], [x, y]: [f64; 2], [a, b]: [f64; 2], top: f64) {
        let m = x.min(y);
        let (c, d, h) = (0.12 * m, 0.5 * (1.0 - top) * m, b - a);
        self.add(role, what, Part::loft("", FITTING, &[(cut_rect(x, y, c), a), (cut_rect(x, y, c), a + 0.25 * h), (inset(x, y, c, d), b - 0.08 * h), (inset(x, y, c, d + 0.06 * m), b)]), &Xf::shift([at[0], at[1], 0.0]));
    }
    /// A frame: a slab with a window in it, `rim` wide, its inner edge sloped.
    pub fn frame(&mut self, role: &str, what: &str, at: [f64; 2], [x, y]: [f64; 2], [a, b]: [f64; 2], rim: f64, cut: f64) {
        let c = cut.max(0.03 * x.min(y));
        let e = 0.16 * (b - a).min(rim);
        self.add(role, what, Part::hoop("", FITTING, &[(cut_rect(x, y, c), a), (cut_rect(x, y, c), b - e), (inset(x, y, c, e), b), (inset(x, y, c, 0.72 * rim), b), (inset(x, y, c, rim), b - 0.28 * rim.min(b - a)), (inset(x, y, c, rim), a)]), &Xf::shift([at[0], at[1], 0.0]));
    }
    /// Turned about an axis through `at`: [(radius, height)]; closed at the axis, or a ring when the first point is repeated at the end.
    pub fn turned(&mut self, role: &str, what: &str, at: V3, axis: V3, o: &[(f64, f64)], sides: usize) {
        let ring = o.len() > 3 && o[0] == o[o.len() - 1];
        let top = o.iter().map(|p| p.0).fold(0.0, f64::max);
        let o: Vec<_> = o[..o.len() - ring as usize].iter().map(|&(r, h)| ((0..sides).map(|k| { let t = TAU * k as f64 / sides as f64; let r = r.max(2e-3 * top); [r * t.cos(), r * t.sin()] }).collect::<Vec<_>>(), h)).collect();
        let p = if ring { Part::hoop("", FITTING, &o) } else { Part::loft("", FITTING, &o) };
        self.add(role, what, p, &Xf { t: at, ..Xf::face(axis) });
    }
    /// A plain disc with a bevel, from height a to b along the axis.
    pub fn disc(&mut self, role: &str, what: &str, at: V3, axis: V3, r: f64, [a, b]: [f64; 2]) { let e = (0.15 * (b - a)).min(0.12 * r); self.turned(role, what, at, axis, &[(r, a), (r, b - e), (r - e, b)], if r < 4.0 { 16 } else if r < 12.0 { 28 } else { 44 }); }
    pub fn ring(&mut self, role: &str, what: &str, at: V3, axis: V3, [i, r]: [f64; 2], [a, b]: [f64; 2]) { let e = (0.2 * (b - a)).min(0.25 * (r - i)); self.turned(role, what, at, axis, &[(i, a), (r, a), (r, b - e), (r - e, b), (i + 0.5 * e, b), (i, b - 0.5 * e), (i, a)], if r < 6.0 { 24 } else { 48 }); }
    /// Something turned with teeth.
    pub fn gear(&mut self, role: &str, what: &str, at: V3, axis: V3, o: &[(f64, f64)], teeth: usize, depth: f64, from: f64) {
        let s = gen_turned::Spec { outline: o.iter().map(|p| [p.0, p.1]).collect(), teeth, depth, teeth_from: from, sides: None };
        if let Ok(mut m) = gen_turned::make(&s) { self.add(role, what, m.parts.remove(0), &Xf { t: at, ..Xf::face(axis) }); }
    }
    pub fn rod(&mut self, role: &str, what: &str, a: V3, b: V3, r: f64) { self.add(role, what, Part::rod("", FITTING, Frame::at(a, sub(b, a)), r, 0.0, len(sub(b, a)), if r < 2.0 { 12 } else { 24 }), &Xf::ID); }
    /// A round bar along points, with round bends; bend 0 takes the points as they are.
    pub fn bar(&mut self, role: &str, what: &str, p: &[V3], r: f64, bend: f64) {
        if bend <= 0.0 { self.add(role, what, Part::sweep("", FITTING, &frames(p), 8, None, |_, _| r), &Xf::ID); return; }
        let mut q = vec![p[0]];
        for i in 1..p.len() - 1 {
            let (a, b) = (unit(sub(p[i - 1], p[i])), unit(sub(p[i + 1], p[i])));
            let d = bend.min(0.45 * len(sub(p[i - 1], p[i]))).min(0.45 * len(sub(p[i + 1], p[i])));
            let (s, e) = (add(p[i], mul(a, d)), add(p[i], mul(b, d)));
            for k in 0..=8 { let t = k as f64 / 8.0; q.push(lerp(lerp(s, p[i], t), lerp(p[i], e, t), t)); }
        }
        q.push(p[p.len() - 1]);
        self.add(role, what, Part::sweep("", FITTING, &frames(&q), 16, None, |_, _| r), &Xf::ID);
    }
    /// Socket head screw; it starts a little below the surface.
    pub fn screw(&mut self, at: V3, axis: V3, r: f64) { self.turned(METAL, "screw", at, axis, &[(r, -0.25 * r), (r, 0.5 * r), (0.85 * r, 0.68 * r), (0.5 * r, 0.68 * r), (0.46 * r, 0.25 * r)], 14); }
    /// A screw in each corner of a rectangle.
    pub fn screws(&mut self, [x, y]: [f64; 2], z: f64, r: f64) { for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { self.screw([a * x / 2.0, b * y / 2.0, z], UP, r); } }
    /// A small lamp with a collar.
    pub fn lamp(&mut self, at: V3, r: f64) { self.ring(METAL, "collar", at, UP, [0.72 * r, r], [-0.3 * r, 0.35 * r]); self.turned(LIGHT, "lamp", at, UP, &[(0.74 * r, -0.2 * r), (0.74 * r, 0.3 * r), (0.5 * r, 0.62 * r), (0.2 * r, 0.75 * r)], 18); }
    pub fn ball(&mut self, role: &str, what: &str, at: V3, r: f64) {
        let o: Vec<(f64, f64)> = if r < 6.0 { (0..=8).map(|i| 0.25 + (TAU / 2.0 - 0.5) * i as f64 / 8.0).collect::<Vec<_>>() } else { (0..=20).map(|i| TAU / 2.0 * i as f64 / 20.0).collect() }.into_iter().map(|g: f64| (r * g.sin(), -r * g.cos())).collect();
        self.turned(role, what, at, UP, &o, if r < 6.0 { 16 } else { 48 });
    }
}
/// A steady little source of variety: the same seed gives the same part.
pub struct Dice(pub u64);
impl Dice {
    pub fn next(&mut self) -> f64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((self.0 >> 33) as f64) / (1u64 << 31) as f64 }
    pub fn pick(&mut self, n: usize) -> usize { (self.next() * n as f64) as usize % n }
    pub fn between(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.next() }
}
