//! Post-merge material identity, Palette Gradient Atlas generation (for styled/cartoony exports),
//! and per-corner geometry shader masks for Godot 4 (`TEXCOORD_2` / `TEXCOORD_3`, keeping `COLOR_0`
//! clean and `TEXCOORD_1` free for LightmapGI).
use crate::{add, bounds, cross, dot, len, materials, style::ArtStyle, sub, unit, Material, Part, V3};
use std::collections::HashMap;

/// Full resolved material key so two distinct materials sharing a name never overwrite each other in GLB.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MatKey {
    pub name: &'static str,
    pub color: [u64; 3],
    pub metallic: u64,
    pub roughness: u64,
    pub emissive: [u64; 3],
    pub strength: u64,
    pub of: &'static str,
}

impl MatKey {
    pub fn of(m: &Material) -> Self {
        Self {
            name: m.name,
            color: m.color.map(f64::to_bits),
            metallic: m.metallic.to_bits(),
            roughness: m.roughness.to_bits(),
            emissive: m.emissive.map(f64::to_bits),
            strength: m.strength.to_bits(),
            of: m.of,
        }
    }
}

/// Assigns deterministic unique glTF material names when two distinct Material definitions share a name.
#[derive(Default)]
pub struct MatNames {
    used: HashMap<String, usize>,
}
impl MatNames {
    pub fn assign(&mut self, base: &str) -> String {
        let count = self.used.entry(base.to_string()).or_insert(0);
        *count += 1;
        if *count == 1 { base.to_string() } else { format!("{base}_{count}") }
    }
}

/// Whether a material should be kept out of the opaque palette atlas (transparent glass or emissive glow).
pub fn is_special(m: &Material) -> bool {
    if m.strength > 0.0 { return true; }
    let f = materials::finished(m);
    f["clear"].as_f64().is_some_and(|c| c > 0.0)
}

/// Quantize linear roughness into clean artistic tiers.
fn style_roughness(r: f64, art: ArtStyle) -> f64 {
    match art {
        ArtStyle::Realistic => r,
        ArtStyle::Styled => {
            if r < 0.35 { 0.25 } else if r < 0.55 { 0.45 } else if r < 0.75 { 0.65 } else { 0.88 }
        }
        ArtStyle::Cartoony => {
            if r < 0.55 { 0.35 } else { 0.78 }
        }
    }
}

fn linear_to_srgb_u8(x: f64) -> u8 {
    let c = x.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Boost saturation slightly in linear RGB (for cartoony midtones).
fn saturate(rgb: [f64; 3], factor: f64) -> [f64; 3] {
    let l = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    [0, 1, 2].map(|i| (l + (rgb[i] - l) * factor).clamp(0.0, 1.0))
}

#[derive(Clone, Copy, Debug)]
pub struct CellRect {
    pub u0: f64,
    pub v0: f64,
    pub u1: f64,
    pub v1: f64,
}

/// Optional colorway theme override applied when generating a shared pack Palette Gradient Atlas.
/// Every theme built from the same material list keeps identical UV `CellRect`s so a single mesh set
/// can swap themes purely by changing texture/material.
#[derive(Clone, Debug, Default)]
pub struct ThemeSpec {
    pub saturation: Option<f64>,
    pub brightness: Option<f64>,
    /// Linear RGB overrides keyed by material name (`M_NIND_Oxblood`) or substance (`concrete`, `wood`).
    pub overrides: HashMap<String, [f64; 3]>,
    /// Keep every material's own colour: no saturation lift and no light-to-dark run up the asset, for a
    /// program that shades the model itself (toon).
    pub exact: bool,
}

#[derive(Clone)]
pub struct PaletteAtlas {
    pub size: usize,
    pub albedo_png: Vec<u8>,
    pub mr_png: Vec<u8>,
    pub cells: HashMap<MatKey, CellRect>,
    pub entries: Vec<(String, Material, CellRect)>,
}

/// Build a Palette Gradient Atlas from an explicit slice of materials (deduplicated & sorted
/// deterministically so multiple themes share identical UV `CellRect` coordinates).
pub fn build_palette_atlas_from_materials(
    mats: &[Material],
    art: ArtStyle,
    size: usize,
    theme: Option<&ThemeSpec>,
) -> Option<PaletteAtlas> {
    let mut keys: Vec<(MatKey, Material)> = vec![];
    let mut seen: HashMap<MatKey, usize> = HashMap::new();
    for &m in mats {
        if is_special(&m) { continue; }
        let k = MatKey::of(&m);
        if !seen.contains_key(&k) {
            seen.insert(k.clone(), keys.len());
            keys.push((k, m));
        }
    }
    if keys.is_empty() { return None; }
    keys.sort_by(|(ka, ma), (kb, mb)| {
        ma.name.cmp(mb.name)
            .then_with(|| ma.of.cmp(mb.of))
            .then_with(|| ka.color.cmp(&kb.color))
            .then_with(|| ka.metallic.cmp(&kb.metallic))
            .then_with(|| ka.roughness.cmp(&kb.roughness))
    });
    let cols = (keys.len() as f64).sqrt().ceil().max(1.0) as usize;
    let rows = (keys.len() + cols - 1) / cols;
    let cw = (size / cols).max(12);
    let ch = (size / rows).max(12);
    let pad = 4usize.min(cw / 4).min(ch / 4).max(1);

    let mut albedo = vec![128u8; size * size * 3];
    let mut mr = vec![0u8; size * size * 3];
    let mut cells = HashMap::new();
    let mut entries = Vec::new();
    let mut names = MatNames::default();

    let sat_mul = theme.and_then(|t| t.saturation).unwrap_or(1.0);
    let bri_mul = theme.and_then(|t| t.brightness).unwrap_or(1.0);

    for (idx, (k, m)) in keys.into_iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let x0 = col * cw;
        let y0 = row * ch;
        let x1 = ((col + 1) * cw).min(size);
        let y1 = ((row + 1) * ch).min(size);
        let inner_x0 = x0 + pad;
        let inner_y0 = y0 + pad;
        let inner_x1 = x1.saturating_sub(pad).max(inner_x0 + 1);
        let inner_y1 = y1.saturating_sub(pad).max(inner_y0 + 1);

        let rough = style_roughness(m.roughness, art);
        let r_u8 = (rough.clamp(0.0, 1.0) * 255.0).round() as u8;
        let m_u8 = (m.metallic.clamp(0.0, 1.0) * 255.0).round() as u8;

        let base_col = theme
            .and_then(|t| t.overrides.get(m.name).or_else(|| if !m.of.is_empty() { t.overrides.get(m.of) } else { None }))
            .copied()
            .unwrap_or(m.color);

        for y in y0..y1 {
            // t = 0 at top of cell (v = v0, high z -> bright), t = 1 at bottom of cell (v = v1, low z -> grounded shadow)
            let ty = ((y.saturating_sub(inner_y0)) as f64 / (inner_y1 - inner_y0).max(1) as f64).clamp(0.0, 1.0);
            let h = 1.0 - ty; // 0 at bottom (low z), 1 at top (high z)
            let rgb = match art {
                _ if theme.is_some_and(|t| t.exact) => base_col,
                ArtStyle::Cartoony => {
                    let base = saturate(base_col, 1.18 * sat_mul);
                    let scale = (if h < 0.28 { 0.72 } else if h < 0.74 { 1.03 } else { 1.18 }) * bri_mul;
                    base.map(|c| (c * scale).clamp(0.0, 1.0))
                }
                ArtStyle::Styled | ArtStyle::Realistic => {
                    let base = saturate(base_col, 1.08 * sat_mul);
                    let scale = (0.80 + 0.34 * h) * bri_mul;
                    base.map(|c| (c * scale).clamp(0.0, 1.0))
                }
            };
            let srgb = rgb.map(linear_to_srgb_u8);
            for x in x0..x1 {
                let o = (y * size + x) * 3;
                albedo[o] = srgb[0];
                albedo[o + 1] = srgb[1];
                albedo[o + 2] = srgb[2];
                mr[o] = 255; // R unused (AO = 1)
                mr[o + 1] = r_u8;
                mr[o + 2] = m_u8;
            }
        }
        let rect = CellRect {
            u0: (inner_x0 as f64 + 0.5) / size as f64,
            v0: (inner_y0 as f64 + 0.5) / size as f64,
            u1: (inner_x1 as f64 - 0.5) / size as f64,
            v1: (inner_y1 as f64 - 0.5) / size as f64,
        };
        let nm = names.assign(m.name);
        cells.insert(k, rect);
        entries.push((nm, m, rect));
    }

    Some(PaletteAtlas {
        size,
        albedo_png: crate::png_rgb(size, size, &albedo),
        mr_png: crate::png_rgb(size, size, &mr),
        cells,
        entries,
    })
}

/// Build an embedded Palette Gradient Atlas (512x512 RGB PNGs for baseColor and metallicRoughness)
/// from all opaque materials present in `parts`. Each material gets a padded vertical gradient cell
/// with 4-pixel clamped gutters on all sides so linear filtering never bleeds across cells.
pub fn build_palette_atlas(parts: &[Part], art: ArtStyle, size: usize, exact: bool) -> Option<PaletteAtlas> {
    let mats: Vec<Material> = parts.iter().map(|p| p.material).collect();
    build_palette_atlas_from_materials(&mats, art, size, Some(&ThemeSpec { exact, ..Default::default() }))
}

/// Remaps a part's UVs inside a padded PaletteAtlas cell:
/// - V tracks world Z height (bottom of asset -> dark grounded shadow, top -> lifted highlight),
///   perturbed slightly on flat horizontal triangles so UV area is strictly non-zero everywhere.
/// - U spans a small valid portion of the cell width from triangle tangent coordinates so every
///   triangle passes UV-area validation while sampling cleanly inside the cell's padded interior.
pub fn remap_uvs_to_cell(p: &Part, cell: CellRect, z_min: f64, z_max: f64) -> Vec<[[f64; 2]; 3]> {
    let z_span = (z_max - z_min).max(1.0);
    let du = (cell.u1 - cell.u0).max(1e-4);
    let dv = (cell.v1 - cell.v0).max(1e-4);
    let u_mid = 0.5 * (cell.u0 + cell.u1);
    let u_half = 0.35 * du;
    let v_eps = 0.04 * dv;

    p.t.iter().map(|t| {
        let q = t.map(|i| p.v[i as usize]);
        // Normalize heights to [0, 1] -> glTF V goes 0 (top/bright) to 1 (bottom/dark)
        let mut vs = q.map(|v| {
            let h = ((v[2] - z_min) / z_span).clamp(0.0, 1.0);
            cell.v0 + (1.0 - h) * dv
        });
        // Local planar projection for U spread inside cell
        let e1 = sub(q[1], q[0]);
        let e2 = sub(q[2], q[0]);
        let n = unit(cross(e1, e2));
        // U runs level, so on any face that is not level V alone carries height and the two triangles of one
        // flat face get the same tint. An edge of the triangle would do only while no edge stands upright.
        let level = cross([0.0, 0.0, 1.0], n);
        let u_axis = if len(level) > 1e-3 { unit(level) } else if len(e1) > 1e-9 { unit(e1) } else { [1.0, 0.0, 0.0] };
        let v_axis = unit(cross(n, u_axis));
        let pu = q.map(|v| dot(sub(v, q[0]), u_axis));
        let pv = q.map(|v| dot(sub(v, q[0]), v_axis));
        let span_u = pu.iter().fold(0.0f64, |a, &b| a.max(b.abs())).max(1e-6);
        let span_v = pv.iter().fold(0.0f64, |a, &b| a.max(b.abs())).max(1e-6);
        let us = pu.map(|x| (u_mid + u_half * (x / span_u)).clamp(cell.u0, cell.u1));

        // If triangle is nearly horizontal (all three V equal), spread V slightly inside cell so det != 0
        let v_spread = vs[0].max(vs[1]).max(vs[2]) - vs[0].min(vs[1]).min(vs[2]);
        if v_spread < 1e-4 * dv {
            let v_base = vs[0].clamp(cell.v0 + v_eps, cell.v1 - v_eps);
            vs = pv.map(|y| (v_base + v_eps * (y / span_v)).clamp(cell.v0, cell.v1));
        }

        let mut uv = [[us[0], vs[0]], [us[1], vs[1]], [us[2], vs[2]]];
        let det = (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1]);
        if det.abs() < 1e-10 {
            // Guaranteed non-degenerate tiny triangle strictly inside the padded cell
            let vc = vs[0].clamp(cell.v0 + v_eps, cell.v1 - v_eps);
            uv = [
                [cell.u0 + 0.2 * du, vc],
                [cell.u0 + 0.8 * du, vc],
                [cell.u0 + 0.5 * du, (vc + v_eps).min(cell.v1)],
            ];
        }
        uv
    }).collect()
}

/// Geometry-derived per-corner masks for Godot 4 custom shader channels:
/// Returns one `[[f32; 4]; 3]` per triangle per part:
/// `[convex_edge, cavity_ao, height, wear_weight]`
/// Computed from manifold triangle adjacency BEFORE normal splitting so UV/normal seams never masquerade as edges.
pub fn compute_vertex_masks(parts: &[Part]) -> Vec<Vec<[[f32; 4]; 3]>> {
    if parts.is_empty() { return vec![]; }
    let (lo, hi) = bounds(parts);
    let z_span = (hi[2] - lo[2]).max(1.0);

    parts.iter().map(|p| {
        let face_n: Vec<V3> = p.t.iter().map(|t| {
            let [a, b, c] = t.map(|i| p.v[i as usize]);
            unit(cross(sub(b, a), sub(c, a)))
        }).collect();

        // Directed half-edge map (a, b) -> triangle index
        let mut edge: HashMap<(u32, u32), usize> = HashMap::with_capacity(p.t.len() * 3);
        for (i, t) in p.t.iter().enumerate() {
            for k in 0..3 { edge.insert((t[k], t[(k + 1) % 3]), i); }
        }

        let mut v_convex = vec![0.0f64; p.v.len()];
        let mut v_cavity = vec![0.0f64; p.v.len()];
        for (&(a, b), &ti) in &edge {
            let Some(&tj) = edge.get(&(b, a)) else { continue };
            if a > b { continue; }
            let (ni, nj) = (face_n[ti], face_n[tj]);
            let deg = dot(ni, nj).clamp(-1.0, 1.0).acos().to_degrees();
            if deg < 12.0 { continue; }
            let dir = sub(p.v[b as usize], p.v[a as usize]);
            // Positive dot((ni x nj), edge) means convex outside edge; negative means concave inner crease
            let sign = dot(cross(ni, nj), dir);
            if sign > 0.0 {
                let w = ((deg - 20.0) / 70.0).clamp(0.0, 1.0);
                v_convex[a as usize] = v_convex[a as usize].max(w);
                v_convex[b as usize] = v_convex[b as usize].max(w);
            } else if sign < 0.0 {
                let w = ((deg - 12.0) / 78.0).clamp(0.0, 1.0);
                v_cavity[a as usize] = v_cavity[a as usize].max(w);
                v_cavity[b as usize] = v_cavity[b as usize].max(w);
            }
        }

        let wear_weight: f32 = if is_special(&p.material) {
            0.0
        } else if p.material.metallic > 0.75 {
            0.35
        } else {
            1.0
        };

        p.t.iter().map(|t| {
            t.map(|vi| {
                let v = p.v[vi as usize];
                let h = ((v[2] - lo[2]) / z_span).clamp(0.0, 1.0) as f32;
                // Ground contact AO boost in lowest 8% of height
                let foot_ao = (1.0 - (h / 0.08).min(1.0)) * 0.45;
                let cavity = (v_cavity[vi as usize] as f32).max(foot_ao).clamp(0.0, 1.0);
                let convex = (v_convex[vi as usize] as f32).clamp(0.0, 1.0);
                [convex, cavity, h, wear_weight]
            })
        }).collect()
    }).collect()
}

/// Simple 8-vertex closed AABB box mesh in metres (Y-up) for Godot `-colonly` collider nodes.
pub fn box_collider_mesh(lo: V3, hi: V3) -> (Vec<[f32; 3]>, Vec<u32>) {
    let yup = |v: V3| [(v[0] * 0.001) as f32, (v[2] * 0.001) as f32, (-v[1] * 0.001) as f32];
    let vs: Vec<[f32; 3]> = (0..8).map(|i| {
        yup([
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ])
    }).collect();
    let ix: Vec<u32> = vec![
        0, 2, 1, 1, 2, 3,
        4, 5, 6, 5, 7, 6,
        0, 1, 4, 1, 5, 4,
        2, 6, 3, 3, 6, 7,
        0, 4, 2, 2, 4, 6,
        1, 3, 5, 3, 7, 5,
    ];
    (vs, ix)
}

#[allow(dead_code)]
fn _keep_add_used(a: V3, b: V3) -> V3 { add(a, b) }

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> Part {
        let material = Material { name: "paint", color: [0.5, 0.2, 0.05], metallic: 0.0, roughness: 0.8, emissive: [0.0; 3], strength: 0.0, of: "" };
        // one upright face, cut both ways: the edge each triangle starts with is level, upright and slanted in turn
        let v = vec![[0.0, 0.0, 0.0], [600.0, 0.0, 0.0], [600.0, 0.0, 400.0], [0.0, 0.0, 400.0]];
        Part { name: "wall".into(), material, v, t: vec![[0, 1, 2], [0, 2, 3], [1, 2, 0], [3, 0, 2]], uv: vec![] }
    }

    #[test]
    fn height_alone_sets_the_tint_of_an_upright_face() {
        let p = wall();
        let cell = CellRect { u0: 0.1, v0: 0.2, u1: 0.4, v1: 0.8 };
        for (t, uv) in p.t.iter().zip(remap_uvs_to_cell(&p, cell, 0.0, 400.0)) {
            let q = t.map(|i| p.v[i as usize]);
            for k in 0..3 {
                let want = cell.v0 + (1.0 - q[k][2] / 400.0) * (cell.v1 - cell.v0);
                assert!((uv[k][1] - want).abs() < 1e-9, "a corner at height {} has v {}, wanted {want}", q[k][2], uv[k][1]);
            }
        }
    }

    #[test]
    fn an_exact_atlas_is_each_material_s_own_colour() {
        let p = wall();
        let mk = |exact| build_palette_atlas(&[p.clone()], ArtStyle::Styled, 64, exact).unwrap().albedo_png;
        let own = crate::png_rgb(64, 64, &[0.5, 0.2, 0.05].map(linear_to_srgb_u8).repeat(64 * 64));
        assert!(mk(true) == own);
        assert!(mk(false) != own);
    }
}
