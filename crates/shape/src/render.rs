//! Pure-Rust CPU PBR software renderer & diagnostic PNG generator (0 external deps).
//! Shares procedural `studio` HDRI and `night` HDRI + 3-color 3-point lighting with `render_gpu.rs`.
use crate::verify::VerifyReport;
use crate::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::f64::consts::{PI, TAU};
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightingPreset {
    Studio,
    Night,
}

impl LightingPreset {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "studio" => Ok(Self::Studio),
            "night" => Ok(Self::Night),
            other => Err(format!("unknown lighting preset '{other}': expected studio or night")),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Studio => "studio",
            Self::Night => "night",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RendererMode {
    Auto,
    Cpu,
    Gpu,
}

impl RendererMode {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Ok(Self::Auto),
            "cpu" => Ok(Self::Cpu),
            "gpu" => Ok(Self::Gpu),
            other => Err(format!("unknown renderer '{other}': expected auto, cpu, or gpu")),
        }
    }
}

#[derive(Clone, Debug)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl RgbaImage {
    /// Decode PNG bytes to RGBA8 (RGB/RGBA/Gray/GrayAlpha/Indexed) and 2x2 box-downsample until `<= max_dim`.
    pub fn decode_png_max(bytes: &[u8], max_dim: u32) -> Result<Self, String> {
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = dec.read_info().map_err(|e| format!("png decode header failed: {e}"))?;
        let buf_len = reader.output_buffer_size();
        let mut buf = vec![0u8; buf_len];
        let info = reader.next_frame(&mut buf).map_err(|e| format!("png decode frame failed: {e}"))?;
        let src = &buf[..info.buffer_size()];
        let w = info.width;
        let h = info.height;
        let px_count = (w as usize) * (h as usize);
        let mut rgba = Vec::with_capacity(px_count * 4);
        match info.color_type {
            png::ColorType::Rgba => {
                if src.len() < px_count * 4 {
                    return Err("truncated RGBA png buffer".into());
                }
                rgba.extend_from_slice(&src[..px_count * 4]);
            }
            png::ColorType::Rgb => {
                if src.len() < px_count * 3 {
                    return Err("truncated RGB png buffer".into());
                }
                for c in src[..px_count * 3].chunks_exact(3) {
                    rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
                }
            }
            png::ColorType::GrayscaleAlpha => {
                if src.len() < px_count * 2 {
                    return Err("truncated GrayAlpha png buffer".into());
                }
                for c in src[..px_count * 2].chunks_exact(2) {
                    rgba.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
                }
            }
            png::ColorType::Grayscale => {
                if src.len() < px_count {
                    return Err("truncated Grayscale png buffer".into());
                }
                for &g in &src[..px_count] {
                    rgba.extend_from_slice(&[g, g, g, 255]);
                }
            }
            other => return Err(format!("unsupported decoded png color type: {other:?}")),
        }
        let mut img = Self { width: w, height: h, data: rgba };
        let cap = max_dim.max(1);
        while img.width > cap || img.height > cap {
            img = img.downsample_2x();
        }
        Ok(img)
    }

    fn downsample_2x(&self) -> Self {
        let nw = (self.width / 2).max(1);
        let nh = (self.height / 2).max(1);
        let sw = self.width as usize;
        let sh = self.height as usize;
        let mut out = vec![0u8; (nw as usize) * (nh as usize) * 4];
        for y in 0..nh as usize {
            let y0 = (y * 2).min(sh - 1);
            let y1 = (y0 + 1).min(sh - 1);
            for x in 0..nw as usize {
                let x0 = (x * 2).min(sw - 1);
                let x1 = (x0 + 1).min(sw - 1);
                let i00 = (y0 * sw + x0) * 4;
                let i10 = (y0 * sw + x1) * 4;
                let i01 = (y1 * sw + x0) * 4;
                let i11 = (y1 * sw + x1) * 4;
                let d = (y * nw as usize + x) * 4;
                for c in 0..4 {
                    let sum = self.data[i00 + c] as u32
                        + self.data[i10 + c] as u32
                        + self.data[i01 + c] as u32
                        + self.data[i11 + c] as u32;
                    out[d + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        Self { width: nw, height: nh, data: out }
    }

    #[inline]
    pub fn sample_bilinear_repeat(&self, u: f64, v: f64) -> [f64; 4] {
        let w = self.width.max(1) as usize;
        let h = self.height.max(1) as usize;
        let fu = u.rem_euclid(1.0) * w as f64 - 0.5;
        let fv = v.rem_euclid(1.0) * h as f64 - 0.5;
        let ix = fu.floor() as isize;
        let iy = fv.floor() as isize;
        let tx = fu - ix as f64;
        let ty = fv - iy as f64;
        let x0 = ix.rem_euclid(w as isize) as usize;
        let x1 = (x0 + 1) % w;
        let y0 = iy.rem_euclid(h as isize) as usize;
        let y1 = (y0 + 1) % h;
        let px = |x: usize, y: usize| -> [f64; 4] {
            let i = (y * w + x) * 4;
            [
                self.data[i] as f64 / 255.0,
                self.data[i + 1] as f64 / 255.0,
                self.data[i + 2] as f64 / 255.0,
                self.data[i + 3] as f64 / 255.0,
            ]
        };
        let c00 = px(x0, y0);
        let c10 = px(x1, y0);
        let c01 = px(x0, y1);
        let c11 = px(x1, y1);
        [0, 1, 2, 3].map(|c| {
            let top = c00[c] + (c10[c] - c00[c]) * tx;
            let bot = c01[c] + (c11[c] - c01[c]) * tx;
            top + (bot - top) * ty
        })
    }
}

#[derive(Clone, Debug)]
pub struct MaterialTextures {
    pub base_color: Option<RgbaImage>,
    pub metal_rough: Option<RgbaImage>,
    pub normal: Option<RgbaImage>,
    pub normal_scale: f64,
    pub micro_normal: Option<RgbaImage>,
    pub micro_rough: Option<RgbaImage>,
    pub micro_repeat: f64,
    pub micro_strength: f64,
    pub micro_rough_delta: f64,
    pub is_textile: bool,
}

impl Default for MaterialTextures {
    fn default() -> Self {
        Self {
            base_color: None,
            metal_rough: None,
            normal: None,
            normal_scale: 1.0,
            micro_normal: None,
            micro_rough: None,
            micro_repeat: 1.0,
            micro_strength: 0.0,
            micro_rough_delta: 0.0,
            is_textile: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SceneExtras {
    pub materials: HashMap<String, MaterialTextures>,
    pub uv1: Vec<Option<Vec<[[f64; 2]; 3]>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Pbr = 0,
    UvChecker = 1,
    Normals = 2,
    MaterialGroups = 3,
}

#[inline]
pub fn srgb_to_linear(c: f64) -> f64 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

/// Deterministic high-contrast categorical color per material index (golden-ratio HSL wheel).
pub fn material_palette_color(idx: usize) -> [f64; 3] {
    let hue = ((idx as f64) * 0.61803398875).fract();
    let sat: f64 = if idx % 3 == 1 { 0.72 } else { 0.80 };
    let lit: f64 = match idx % 3 {
        0 => 0.54,
        1 => 0.48,
        _ => 0.60,
    };
    let c = (1.0 - (2.0 * lit - 1.0).abs()) * sat;
    let h6 = hue * 6.0;
    let x = c * (1.0 - ((h6 % 2.0) - 1.0).abs());
    let (r1, g1, b1) = match h6 as usize {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = lit - c * 0.5;
    [r1 + m, g1 + m, b1 + m]
}

/// Build an ordered list of unique material names and their palette colors matching `MaterialGroups`.
pub fn collect_material_legend(parts: &[Part]) -> (HashMap<String, usize>, Vec<(String, [u8; 3])>) {
    let mut name_to_id: HashMap<String, usize> = HashMap::new();
    let mut entries: Vec<(String, [u8; 3])> = Vec::new();
    for p in parts {
        let name = if p.material.name.is_empty() { "M_Unknown" } else { p.material.name };
        if !name_to_id.contains_key(name) {
            let id = entries.len();
            name_to_id.insert(name.to_string(), id);
            let lin = material_palette_color(id);
            let rgb = [
                (lin[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (lin[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (lin[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            ];
            entries.push((name.to_string(), rgb));
        }
    }
    (name_to_id, entries)
}

/// Compute tangent vector + handedness sign for a triangle given `(p0,p1,p2)`, `(uv0,uv1,uv2)`, and unit `face_n`.
pub fn compute_tri_tangent(
    p0: V3,
    p1: V3,
    p2: V3,
    uv0: [f64; 2],
    uv1: [f64; 2],
    uv2: [f64; 2],
    face_n: V3,
) -> (V3, f64) {
    let e1 = sub(p1, p0);
    let e2 = sub(p2, p0);
    let du1 = uv1[0] - uv0[0];
    let dv1 = uv1[1] - uv0[1];
    let du2 = uv2[0] - uv0[0];
    let dv2 = uv2[1] - uv0[1];
    let det = du1 * dv2 - du2 * dv1;
    let fallback = || {
        let up = if face_n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        (unit(cross(up, face_n)), 1.0)
    };
    if det.abs() < 1e-10 {
        return fallback();
    }
    let inv = 1.0 / det;
    let t_raw = mul(sub(mul(e1, dv2), mul(e2, dv1)), inv);
    let b_raw = mul(sub(mul(e2, du1), mul(e1, du2)), inv);
    let t_orth = sub(t_raw, mul(face_n, dot(face_n, t_raw)));
    if len(t_orth) < 1e-8 {
        return fallback();
    }
    let t = unit(t_orth);
    let sign = if dot(cross(face_n, t), b_raw) < 0.0 { -1.0 } else { 1.0 };
    (t, sign)
}

#[inline]
fn uv_checker_color(u: f64, v: f64) -> [f64; 3] {
    let uf = u.rem_euclid(1.0);
    let vf = v.rem_euclid(1.0);
    let u16 = uf * 16.0;
    let v16 = vf * 16.0;
    let check = (u16.floor() as i32 + v16.floor() as i32) & 1;
    let base = if check == 0 { 0.88 } else { 0.22 };
    // Subtle 4x4 quadrant tint so UV orientation and island flipping stand out immediately.
    let qu = (uf * 2.0).floor() as usize;
    let qv = (vf * 2.0).floor() as usize;
    let tint = match (qu, qv) {
        (0, 0) => [1.00, 0.86, 0.82],
        (1, 0) => [0.82, 0.98, 0.86],
        (0, 1) => [0.82, 0.90, 1.00],
        _ => [0.98, 0.94, 0.78],
    };
    let mut col = [base * tint[0], base * tint[1], base * tint[2]];
    let u4 = (uf * 4.0).fract();
    let v4 = (vf * 4.0).fract();
    let is_u_line = u4 < 0.035 || u4 > 0.965;
    let is_v_line = v4 < 0.035 || v4 > 0.965;
    if is_u_line && is_v_line {
        col = [0.98, 0.95, 0.35];
    } else if is_u_line {
        col = [0.92, 0.20, 0.18];
    } else if is_v_line {
        col = [0.18, 0.86, 0.28];
    }
    col
}

#[derive(Clone, Copy, Debug)]
pub struct Light3 {
    /// Unit direction pointing *toward* the light source.
    pub dir: V3,
    pub color: [f64; 3],
    pub intensity: f64,
}

#[derive(Clone, Debug)]
pub struct RenderOpts {
    pub preset: LightingPreset,
    pub tile_size: usize,
    pub renderer: RendererMode,
    pub tex_size: u32,
}

impl Default for RenderOpts {
    fn default() -> Self {
        Self {
            preset: LightingPreset::Studio,
            tile_size: 512,
            renderer: RendererMode::Auto,
            tex_size: 2048,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct GpuScreenDiag {
    pub adapter: String,
    pub visible_parts: usize,
    pub total_parts: usize,
    pub screen_zfight_pixels: usize,
    pub coverage_fraction: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct RenderResult {
    pub renderer_used: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renderer_fallback: Option<String>,
    pub preset: String,
    pub sheet_ms: f64,
    pub files: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_diag: Option<GpuScreenDiag>,
}

/// Canonical 6-view camera directions matching `review/studio.py` (Z-up, mm).
pub const VIEWS: [(&str, V3, bool); 6] = [
    ("FRONT", [-0.55, -1.2, 0.55], true),
    ("BACK", [0.55, 1.2, 0.5], true),
    ("LEFT", [-1.2, 0.35, 0.45], true),
    ("RIGHT", [1.2, -0.35, 0.45], true),
    ("TOP", [0.1, -0.45, 1.3], true),
    ("BOTTOM", [0.15, -0.5, -1.2], false),
];

/// Vertical field of view matching a 50 mm lens on a 24 mm sensor height (~27 deg).
pub const FOV_Y_RAD: f64 = 0.471238898; // ~27 deg

/// Return the 3-point lighting rig for `preset`.
pub fn lights_for(preset: LightingPreset) -> [Light3; 3] {
    match preset {
        LightingPreset::Studio => [
            // Soft warm-neutral key bank
            Light3 { dir: unit([-0.60, -0.70, 0.70]), color: [1.0, 0.98, 0.95], intensity: 1.55 },
            // Cool right bounce card
            Light3 { dir: unit([0.85, -0.25, 0.35]), color: [0.88, 0.94, 1.0], intensity: 0.70 },
            // Crisp rear rim strip
            Light3 { dir: unit([0.30, 0.85, 0.65]), color: [0.98, 0.99, 1.0], intensity: 0.90 },
        ],
        LightingPreset::Night => [
            // 1. Warm Amber Key — sculpts primary faces, bevels, brass/rust detail
            Light3 { dir: unit([-0.65, -0.80, 0.68]), color: [1.0, 0.67, 0.33], intensity: 2.6 },
            // 2. Cool Cyan/Teal Fill — opens shadows on crevices, fasteners, louvers
            Light3 { dir: unit([0.92, -0.32, 0.28]), color: [0.22, 0.71, 1.0], intensity: 1.35 },
            // 3. Magenta/Violet Rim — carves crisp Fresnel silhouettes & metallic edges
            Light3 { dir: unit([0.25, 0.92, 0.62]), color: [0.85, 0.27, 0.94], intensity: 2.2 },
        ],
    }
}

/// Evaluate the clean sky/cyclorama backdrop (no giant neon camera-visible specular lobes in Night mode).
pub fn sample_hdri_sky(dir: V3, preset: LightingPreset) -> [f64; 3] {
    let d = unit(dir);
    let z = d[2];
    let up = z.clamp(0.0, 1.0);
    let down = (-z).clamp(0.0, 1.0);
    match preset {
        LightingPreset::Studio => {
            let mut c = [
                0.18 + (0.48 - 0.18) * up.sqrt(),
                0.19 + (0.50 - 0.19) * up.sqrt(),
                0.22 + (0.54 - 0.22) * up.sqrt(),
            ];
            if z < 0.0 {
                let f = down.powf(0.6);
                c = [
                    c[0] * (1.0 - f) + 0.14 * f,
                    c[1] * (1.0 - f) + 0.15 * f,
                    c[2] * (1.0 - f) + 0.17 * f,
                ];
            }
            c
        }
        LightingPreset::Night => {
            let horizon = (1.0 - z.abs()).clamp(0.0, 1.0).powf(2.4);
            let mut c = [
                0.014 + 0.026 * horizon,
                0.022 + 0.044 * horizon,
                0.048 + 0.088 * horizon,
            ];
            if z < 0.0 {
                let f = down.powf(0.5);
                c = [
                    c[0] * (1.0 - f) + 0.016 * f,
                    c[1] * (1.0 - f) + 0.024 * f,
                    c[2] * (1.0 - f) + 0.042 * f,
                ];
            }
            let moon = dot(d, unit([-0.35, 0.75, 0.55])).max(0.0).powf(90.0) * 0.45;
            [c[0] + moon * 0.72, c[1] + moon * 0.84, c[2] + moon * 1.0]
        }
    }
}

/// Evaluate the procedural equirectangular HDRI environment for direction `d` (Z-up) and roughness.
pub fn sample_hdri(dir: V3, preset: LightingPreset, roughness: f64) -> [f64; 3] {
    let d = unit(dir);
    let r = roughness.clamp(0.0, 1.0);
    let sharpness = (1.0 - r * 0.82).max(0.08);
    let glow = |l: V3, pow: f64| dot(d, unit(l)).max(0.0).powf(pow * sharpness + 1.0);
    let c = sample_hdri_sky(d, preset);

    match preset {
        LightingPreset::Studio => {
            let dome = glow([0.0, 0.0, 1.0], 10.0) * 0.72;
            let k = glow([-0.60, -0.70, 0.70], 18.0) * 1.05;
            let fl = glow([0.85, -0.25, 0.35], 12.0) * 0.52;
            let rm = glow([0.30, 0.85, 0.65], 20.0) * 0.68;
            [
                c[0] + dome * 1.0 + k * 1.0 + fl * 0.88 + rm * 0.98,
                c[1] + dome * 1.02 + k * 0.98 + fl * 0.94 + rm * 0.99,
                c[2] + dome * 1.05 + k * 0.95 + fl * 1.0 + rm * 1.0,
            ]
        }
        LightingPreset::Night => {
            // Mirror lobes matching the 3-color night rig for crisp metallic Fresnel reflections
            let amber = glow([-0.65, -0.80, 0.68], 26.0) * 0.85;
            let cyan = glow([0.92, -0.32, 0.28], 20.0) * 0.52;
            let mag = glow([0.25, 0.92, 0.62], 24.0) * 0.78;
            [
                c[0] + amber * 1.0 + cyan * 0.22 + mag * 0.85,
                c[1] + amber * 0.67 + cyan * 0.71 + mag * 0.27,
                c[2] + amber * 0.33 + cyan * 1.0 + mag * 0.94,
            ]
        }
    }
}

/// Build an equirectangular HDRI RGBA32F buffer `(w * h * 4)` shared by the `wgpu` GPU renderer.
pub fn build_hdri_rgba32f(w: usize, h: usize, preset: LightingPreset) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h * 4];
    for y in 0..h {
        let v = (y as f64 + 0.5) / h as f64;
        let theta = v * PI; // 0 = +Z zenith, PI = -Z nadir
        let st = theta.sin();
        let ct = theta.cos();
        for x in 0..w {
            let u = (x as f64 + 0.5) / w as f64;
            let phi = (u - 0.5) * TAU;
            let dir = [st * phi.cos(), st * phi.sin(), ct];
            let rgb = sample_hdri(dir, preset, 0.12);
            let idx = (y * w + x) * 4;
            out[idx] = rgb[0] as f32;
            out[idx + 1] = rgb[1] as f32;
            out[idx + 2] = rgb[2] as f32;
            out[idx + 3] = 1.0;
        }
    }
    out
}

#[inline]
fn aces_tonemap(x: f64) -> f64 {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    ((x * (a * x + b)) / (x * (c * x + d) + e)).clamp(0.0, 1.0)
}

#[inline]
fn linear_to_srgb_u8(x: f64) -> u8 {
    let c = x.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[inline]
fn shade_pbr(
    n: V3,
    v: V3,
    base: [f64; 3],
    metallic: f64,
    roughness: f64,
    emissive: [f64; 3],
    preset: LightingPreset,
    lights: &[Light3; 3],
) -> [f64; 3] {
    let n = unit(n);
    let v = unit(v);
    let ndotv = dot(n, v).max(1e-4);
    let rough = roughness.clamp(0.06, 1.0);
    let alpha = rough * rough;
    let a2 = alpha * alpha;
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let metal = metallic.clamp(0.0, 1.0);
    let f0 = [0, 1, 2].map(|i| 0.04 * (1.0 - metal) + base[i] * metal);
    let kd_base = 1.0 - metal;

    let mut lo = emissive;
    for l in lights {
        let ldir = l.dir;
        let ndotl = dot(n, ldir).max(0.0);
        if ndotl <= 0.0 {
            continue;
        }
        let h = unit(add(v, ldir));
        let ndoth = dot(n, h).max(0.0);
        let vdoth = dot(v, h).max(0.0);

        // GGX NDF
        let denom_d = ndoth * ndoth * (a2 - 1.0) + 1.0;
        let d_term = a2 / (PI * denom_d * denom_d).max(1e-6);
        // Smith Schlick-GGX G
        let gv = ndotv / (ndotv * (1.0 - k) + k);
        let gl = ndotl / (ndotl * (1.0 - k) + k);
        let g_term = gv * gl;
        // Schlick Fresnel
        let omv = (1.0 - vdoth).powi(5);
        for i in 0..3 {
            let f_term = f0[i] + (1.0 - f0[i]) * omv;
            let spec = (d_term * g_term * f_term) / (4.0 * ndotv * ndotl).max(1e-4);
            let diff = (1.0 - f_term) * kd_base * base[i] / PI;
            lo[i] += (diff + spec) * l.color[i] * l.intensity * ndotl;
        }
    }

    // HDRI diffuse irradiance + glossy reflection lobe
    let env_d = sample_hdri(n, preset, 0.92);
    let rdir = sub(mul(n, 2.0 * dot(n, v)), v);
    let env_s = sample_hdri(rdir, preset, rough);
    let omv = (1.0 - ndotv).powi(5);
    let amb_scale = match preset {
        LightingPreset::Studio => 0.34,
        LightingPreset::Night => 0.38,
    };
    let spec_env_scale = match preset {
        LightingPreset::Studio => 0.52,
        LightingPreset::Night => 0.85,
    };
    for i in 0..3 {
        let f_env = f0[i] + (f0[i].max(1.0 - rough) - f0[i]) * omv;
        lo[i] += (1.0 - f_env) * kd_base * base[i] * env_d[i] * amb_scale;
        lo[i] += f_env * env_s[i] * spec_env_scale;
    }
    lo
}

fn background_and_floor(
    eye: V3,
    ray_dir: V3,
    show_floor: bool,
    floor_z: f64,
    box_lo: V3,
    box_hi: V3,
    model_size: f64,
    mesh_dist: f64,
    preset: LightingPreset,
    lights: &[Light3; 3],
) -> [f64; 3] {
    if show_floor && ray_dir[2] < -1e-4 {
        let t = (floor_z - eye[2]) / ray_dir[2];
        if t > 0.0 && t < mesh_dist && t < model_size * 22.0 {
            let hp = add(eye, mul(ray_dir, t));
            // Analytic soft contact shadow beneath the assembly AABB footprint.
            let cx = 0.5 * (box_lo[0] + box_hi[0]);
            let cy = 0.5 * (box_lo[1] + box_hi[1]);
            let rx = (0.5 * (box_hi[0] - box_lo[0])).max(model_size * 0.05);
            let ry = (0.5 * (box_hi[1] - box_lo[1])).max(model_size * 0.05);
            let nx = (hp[0] - cx) / (rx * 1.18);
            let ny = (hp[1] - cy) / (ry * 1.18);
            let d2 = nx * nx + ny * ny;
            let ao = 1.0 - 0.58 * (-d2 * 1.8).exp();
            // Subtle distance fade into horizon sky sweep so no hard plane edge appears.
            let fade_dist = match preset {
                LightingPreset::Studio => 18.0,
                LightingPreset::Night => 11.0,
            };
            let fade = (t / (model_size * fade_dist)).clamp(0.0, 1.0);
            let (base, rough) = match preset {
                LightingPreset::Studio => ([0.28, 0.29, 0.31], 0.88),
                LightingPreset::Night => ([0.022, 0.028, 0.048], 0.86),
            };
            let fc = shade_pbr([0.0, 0.0, 1.0], mul(ray_dir, -1.0), mul(base, ao), 0.0, rough, [0.0; 3], preset, lights);
            let sky = sample_hdri_sky(ray_dir, preset);
            return lerp(fc, sky, fade * fade);
        }
    }
    let sky = sample_hdri_sky(ray_dir, preset);
    match preset {
        LightingPreset::Studio => sky,
        LightingPreset::Night => [sky[0].max(0.018), sky[1].max(0.028), sky[2].max(0.058)],
    }
}

pub fn camera_basis(mid: V3, dir: V3, radius: f64) -> (V3, V3, V3, V3) {
    let d = unit(dir);
    let dist = (radius * 1.12 / (FOV_Y_RAD * 0.5).sin()).max(1.0);
    let eye = add(mid, mul(d, dist));
    let fwd = unit(sub(mid, eye));
    let world_up = if fwd[2].abs() < 0.99 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let right = unit(cross(fwd, world_up));
    let up = unit(cross(right, fwd));
    (eye, fwd, right, up)
}

/// Minimal 5x7 uppercase bitmap font for clean dependency-free PNG stamps.
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        _ => [0u8; 7],
    }
}

pub fn stamp_banner(rgb: &mut [u8], w: usize, h: usize, text: &str, bg: [u8; 3]) {
    let scale = (w / 260).max(1).min(3);
    let pad_x = 6 * scale;
    let pad_y = 4 * scale;
    let text_w = text.len() * 6 * scale;
    let box_w = (text_w + pad_x * 2).min(w);
    let box_h = (7 * scale + pad_y * 2).min(h);
    for y in 0..box_h {
        for x in 0..box_w {
            let idx = (y * w + x) * 3;
            rgb[idx] = bg[0];
            rgb[idx + 1] = bg[1];
            rgb[idx + 2] = bg[2];
        }
    }
    for (ci, ch) in text.chars().enumerate() {
        let rows = glyph_5x7(ch.to_ascii_uppercase());
        let ox = pad_x + ci * 6 * scale;
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 == 0 {
                    continue;
                }
                for sy in 0..scale {
                    let y = pad_y + ry * scale + sy;
                    if y >= h { continue; }
                    for sx in 0..scale {
                        let x = ox + rx * scale + sx;
                        if x >= w { continue; }
                        let idx = (y * w + x) * 3;
                        rgb[idx] = 250;
                        rgb[idx + 1] = 250;
                        rgb[idx + 2] = 250;
                    }
                }
            }
        }
    }
}

/// Stitch 6 equal RGB tiles `(tile_w x tile_h)` into a 3×2 contact sheet.
pub fn stitch_3x2(tiles: &[Vec<u8>], tile_w: usize, tile_h: usize) -> Vec<u8> {
    let out_w = tile_w * 3;
    let out_h = tile_h * 2;
    let mut out = vec![32u8; out_w * out_h * 3];
    for (ti, tile) in tiles.iter().take(6).enumerate() {
        let cx = ti % 3;
        let cy = ti / 3;
        for y in 0..tile_h {
            let src = y * tile_w * 3;
            let dst = ((cy * tile_h + y) * out_w + cx * tile_w) * 3;
            out[dst..dst + tile_w * 3].copy_from_slice(&tile[src..src + tile_w * 3]);
        }
    }
    out
}

/// Append a dark-slate categorical swatch + material-name legend bar beneath a 3x2 sheet.
pub fn append_material_legend(
    sheet_rgb: &[u8],
    sheet_w: usize,
    sheet_h: usize,
    mat_entries: &[(String, [u8; 3])],
) -> (Vec<u8>, usize) {
    if mat_entries.is_empty() {
        return (sheet_rgb.to_vec(), sheet_h);
    }
    let cols = 6usize;
    let rows = (mat_entries.len() + cols - 1) / cols;
    let row_h = 24usize;
    let pad_top = 8usize;
    let pad_bot = 8usize;
    let legend_h = pad_top + rows * row_h + pad_bot;
    let total_h = sheet_h + legend_h;
    let mut out = vec![24u8; sheet_w * total_h * 3];
    // Copy sheet image
    let sheet_bytes = sheet_w * sheet_h * 3;
    out[..sheet_bytes].copy_from_slice(&sheet_rgb[..sheet_bytes]);
    // Dark slate background for legend
    for y in sheet_h..total_h {
        let base = y * sheet_w * 3;
        for x in 0..sheet_w {
            let i = base + x * 3;
            out[i] = 22;
            out[i + 1] = 26;
            out[i + 2] = 32;
        }
    }
    // 1px divider line
    for x in 0..sheet_w {
        let i = sheet_h * sheet_w * 3 + x * 3;
        out[i] = 64;
        out[i + 1] = 74;
        out[i + 2] = 90;
    }
    let col_w = (sheet_w / cols).max(60);
    let max_chars = ((col_w.saturating_sub(28)) / 6).max(4);
    for (idx, (name, swatch)) in mat_entries.iter().enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let ox = col * col_w + 10;
        let oy = sheet_h + pad_top + row * row_h + 6;
        // 12x12 swatch
        for sy in 0..12 {
            let py = oy + sy;
            if py >= total_h { continue; }
            for sx in 0..12 {
                let px = ox + sx;
                if px >= sheet_w { continue; }
                let i = (py * sheet_w + px) * 3;
                out[i] = swatch[0];
                out[i + 1] = swatch[1];
                out[i + 2] = swatch[2];
            }
        }
        // Subtle 1px light border around swatch
        for sy in 0..12 {
            for sx in 0..12 {
                if sy == 0 || sy == 11 || sx == 0 || sx == 11 {
                    let px = ox + sx;
                    let py = oy + sy;
                    if px < sheet_w && py < total_h {
                        let i = (py * sheet_w + px) * 3;
                        out[i] = ((out[i] as u16 + 220) / 2) as u8;
                        out[i + 1] = ((out[i + 1] as u16 + 220) / 2) as u8;
                        out[i + 2] = ((out[i + 2] as u16 + 220) / 2) as u8;
                    }
                }
            }
        }
        // Text label (5x7, 1x scale)
        let short = name.strip_prefix("M_").unwrap_or(name);
        let label: String = short.chars().take(max_chars).collect();
        let tx = ox + 17;
        let ty = oy + 2;
        for (ci, ch) in label.chars().enumerate() {
            let bits_rows = glyph_5x7(ch.to_ascii_uppercase());
            let gx = tx + ci * 6;
            if gx + 5 >= sheet_w { break; }
            for (ry, bits) in bits_rows.iter().enumerate() {
                let py = ty + ry;
                if py >= total_h { continue; }
                for rx in 0..5 {
                    if (bits >> (4 - rx)) & 1 == 0 { continue; }
                    let i = (py * sheet_w + gx + rx) * 3;
                    out[i] = 232;
                    out[i + 1] = 236;
                    out[i + 2] = 242;
                }
            }
        }
    }
    (out, total_h)
}

/// Render a single perspective view of `parts` using a pure-CPU scanline Z-buffer rasterizer.
#[allow(clippy::too_many_arguments)]
fn render_view_cpu(
    parts: &[Part],
    extras: &SceneExtras,
    lo: V3,
    hi: V3,
    dir: V3,
    show_floor: bool,
    w: usize,
    h: usize,
    preset: LightingPreset,
    lights: &[Light3; 3],
    mode: ViewMode,
    mat_ids: Option<&HashMap<String, usize>>,
    part_override: Option<&dyn Fn(usize, &Part) -> [f64; 3]>,
) -> Vec<u8> {
    let mid = mul(add(lo, hi), 0.5);
    let size = len(sub(hi, lo)).max(1.0);
    let radius = size * 0.5;
    let floor_z = lo[2] - size * 0.001;
    let (eye, fwd, right, up) = camera_basis(mid, dir, radius);
    let aspect = w as f64 / h.max(1) as f64;
    let tan_half_y = (FOV_Y_RAD * 0.5).tan();
    let tan_half_x = tan_half_y * aspect;

    let mut depth = vec![f64::INFINITY; w * h];
    let mut rgb = vec![0u8; w * h * 3];
    let mut hit_part: Vec<u32> = vec![u32::MAX; w * h];
    let mut hit_nrm: Vec<[f32; 3]> = vec![[0.0; 3]; w * h];
    let mut hit_tan: Vec<[f32; 4]> = vec![[1.0, 0.0, 0.0, 1.0]; w * h];
    let mut hit_pos: Vec<[f32; 3]> = vec![[0.0; 3]; w * h];
    let mut hit_uv0: Vec<[f32; 2]> = vec![[0.0; 2]; w * h];
    let mut hit_uv1: Vec<[f32; 2]> = vec![[0.0; 2]; w * h];
    let need_tangents = matches!(mode, ViewMode::Pbr | ViewMode::Normals);

    let project = |p: V3| -> Option<(f64, f64, f64)> {
        let rel = sub(p, eye);
        let zc = dot(rel, fwd);
        if zc <= size * 0.001 {
            return None;
        }
        let xc = dot(rel, right);
        let yc = dot(rel, up);
        let sx = (xc / (zc * tan_half_x) * 0.5 + 0.5) * w as f64;
        let sy = (0.5 - yc / (zc * tan_half_y) * 0.5) * h as f64;
        Some((sx, sy, zc))
    };

    for (pi, p) in parts.iter().enumerate() {
        let uv1_list = extras.uv1.get(pi).and_then(|o| o.as_ref());
        let has_uv = p.uv.len() == p.t.len();
        for (ti, tri) in p.t.iter().enumerate() {
            let [a, b, c] = tri.map(|k| p.v[k as usize]);
            let cr = cross(sub(b, a), sub(c, a));
            let cl = len(cr);
            if cl < 1e-12 {
                continue;
            }
            let n = mul(cr, 1.0 / cl);
            let (Some(pa), Some(pb), Some(pc)) = (project(a), project(b), project(c)) else { continue };
            let area = (pb.0 - pa.0) * (pc.1 - pa.1) - (pb.1 - pa.1) * (pc.0 - pa.0);
            if area.abs() < 1e-4 {
                continue;
            }
            let inv_area = 1.0 / area;
            let x0 = pa.0.min(pb.0).min(pc.0).floor().max(0.0) as usize;
            let x1 = pa.0.max(pb.0).max(pc.0).ceil().min((w - 1) as f64) as usize;
            let y0 = pa.1.min(pb.1).min(pc.1).floor().max(0.0) as usize;
            let y1 = pa.1.max(pb.1).max(pc.1).ceil().min((h - 1) as f64) as usize;
            if x0 > x1 || y0 > y1 {
                continue;
            }
            let inv_za = 1.0 / pa.2;
            let inv_zb = 1.0 / pb.2;
            let inv_zc = 1.0 / pc.2;
            let tri_mid = mul(add(a, add(b, c)), 1.0 / 3.0);
            let nf = if dot(n, sub(eye, tri_mid)) < 0.0 { mul(n, -1.0) } else { n };
            let nf32 = [nf[0] as f32, nf[1] as f32, nf[2] as f32];
            let uv0 = if has_uv { p.uv[ti] } else { [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]] };
            let uv1 = uv1_list.and_then(|list| list.get(ti).copied()).unwrap_or(uv0);
            let tan4 = if need_tangents {
                let (t_vec, t_sign) = compute_tri_tangent(a, b, c, uv0[0], uv0[1], uv0[2], nf);
                [t_vec[0] as f32, t_vec[1] as f32, t_vec[2] as f32, t_sign as f32]
            } else {
                [1.0, 0.0, 0.0, 1.0]
            };
            for py in y0..=y1 {
                let fy = py as f64 + 0.5;
                let row = py * w;
                for px in x0..=x1 {
                    let fx = px as f64 + 0.5;
                    let w0 = ((pb.0 - fx) * (pc.1 - fy) - (pb.1 - fy) * (pc.0 - fx)) * inv_area;
                    let w1 = ((pc.0 - fx) * (pa.1 - fy) - (pc.1 - fy) * (pa.0 - fx)) * inv_area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                        continue;
                    }
                    let inv_z = w0 * inv_za + w1 * inv_zb + w2 * inv_zc;
                    if inv_z <= 0.0 {
                        continue;
                    }
                    let z = 1.0 / inv_z;
                    let idx = row + px;
                    if z >= depth[idx] {
                        continue;
                    }
                    depth[idx] = z;
                    hit_part[idx] = pi as u32;
                    hit_nrm[idx] = nf32;
                    hit_tan[idx] = tan4;
                    let ba = w0 * inv_za * z;
                    let bb = w1 * inv_zb * z;
                    let bc = w2 * inv_zc * z;
                    hit_pos[idx] = [
                        (ba * a[0] + bb * b[0] + bc * c[0]) as f32,
                        (ba * a[1] + bb * b[1] + bc * c[1]) as f32,
                        (ba * a[2] + bb * b[2] + bc * c[2]) as f32,
                    ];
                    hit_uv0[idx] = [
                        (ba * uv0[0][0] + bb * uv0[1][0] + bc * uv0[2][0]) as f32,
                        (ba * uv0[0][1] + bb * uv0[1][1] + bc * uv0[2][1]) as f32,
                    ];
                    hit_uv1[idx] = [
                        (ba * uv1[0][0] + bb * uv1[1][0] + bc * uv1[2][0]) as f32,
                        (ba * uv1[0][1] + bb * uv1[1][1] + bc * uv1[2][1]) as f32,
                    ];
                }
            }
        }
    }

    let diag_key = unit(add(lights[0].dir, [0.25, -0.15, 0.35]));
    for py in 0..h {
        let ny = (0.5 - (py as f64 + 0.5) / h as f64) * 2.0 * tan_half_y;
        let row = py * w;
        for px in 0..w {
            let idx = row + px;
            let o = idx * 3;
            if hit_part[idx] == u32::MAX {
                match mode {
                    ViewMode::Pbr => {
                        let nx = ((px as f64 + 0.5) / w as f64 - 0.5) * 2.0 * tan_half_x;
                        let ray = unit(add(fwd, add(mul(right, nx), mul(up, ny))));
                        let lin = background_and_floor(eye, ray, show_floor, floor_z, lo, hi, size, depth[idx], preset, lights);
                        rgb[o] = linear_to_srgb_u8(aces_tonemap(lin[0]));
                        rgb[o + 1] = linear_to_srgb_u8(aces_tonemap(lin[1]));
                        rgb[o + 2] = linear_to_srgb_u8(aces_tonemap(lin[2]));
                    }
                    ViewMode::UvChecker => { rgb[o] = 32; rgb[o + 1] = 34; rgb[o + 2] = 38; }
                    ViewMode::Normals => { rgb[o] = 28; rgb[o + 1] = 32; rgb[o + 2] = 40; }
                    ViewMode::MaterialGroups => { rgb[o] = 30; rgb[o + 1] = 34; rgb[o + 2] = 40; }
                }
                continue;
            }
            let pi = hit_part[idx] as usize;
            let p = &parts[pi];
            let mut n = hit_nrm[idx].map(f64::from);
            let wp = hit_pos[idx].map(f64::from);
            let view = unit(sub(eye, wp));
            let uv0 = hit_uv0[idx].map(f64::from);
            let uv1 = hit_uv1[idx].map(f64::from);
            let tex_opt = extras.materials.get(p.material.name);

            if need_tangents {
                if let Some(tx) = tex_opt {
                    let mut tnx = 0.0;
                    let mut tny = 0.0;
                    let mut tnz = 1.0;
                    let mut perturbed = false;
                    if let Some(ref nt) = tx.normal {
                        let s = nt.sample_bilinear_repeat(uv0[0], uv0[1]);
                        tnx = (s[0] * 2.0 - 1.0) * tx.normal_scale;
                        tny = -((s[1] * 2.0 - 1.0) * tx.normal_scale);
                        tnz = s[2] * 2.0 - 1.0;
                        perturbed = true;
                    }
                    if let Some(ref mnt) = tx.micro_normal {
                        if tx.micro_strength > 1e-4 {
                            let ms = mnt.sample_bilinear_repeat(uv1[0] * tx.micro_repeat, uv1[1] * tx.micro_repeat);
                            tnx += (ms[0] * 2.0 - 1.0) * tx.micro_strength;
                            tny += -((ms[1] * 2.0 - 1.0) * tx.micro_strength);
                            perturbed = true;
                        }
                    }
                    if perturbed {
                        let tan4 = hit_tan[idx];
                        let t_vec = unit([tan4[0] as f64, tan4[1] as f64, tan4[2] as f64]);
                        let b_vec = mul(cross(n, t_vec), tan4[3] as f64);
                        let n_new = add(add(mul(t_vec, tnx), mul(b_vec, tny)), mul(n, tnz.max(0.05)));
                        if len(n_new) > 1e-6 {
                            n = unit(n_new);
                        }
                    }
                }
            }

            match mode {
                ViewMode::Normals => {
                    let n_cam = [dot(n, right), dot(n, up), dot(n, mul(fwd, -1.0))];
                    rgb[o] = ((n_cam[0] * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                    rgb[o + 1] = ((n_cam[1] * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                    rgb[o + 2] = ((n_cam[2] * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                ViewMode::UvChecker => {
                    let ndotl = dot(n, diag_key).max(dot(n, view) * 0.65).clamp(0.0, 1.0);
                    let shade = 0.35 + 0.65 * ndotl;
                    let c = uv_checker_color(uv0[0], uv0[1]);
                    rgb[o] = (c[0] * shade * 255.0).clamp(0.0, 255.0).round() as u8;
                    rgb[o + 1] = (c[1] * shade * 255.0).clamp(0.0, 255.0).round() as u8;
                    rgb[o + 2] = (c[2] * shade * 255.0).clamp(0.0, 255.0).round() as u8;
                }
                ViewMode::MaterialGroups => {
                    let mid = mat_ids
                        .and_then(|m| m.get(p.material.name).copied())
                        .unwrap_or(0);
                    let c = material_palette_color(mid);
                    let ndotl = dot(n, diag_key).max(dot(n, view) * 0.65).clamp(0.0, 1.0);
                    let shade = 0.40 + 0.60 * ndotl;
                    rgb[o] = (c[0] * shade * 255.0).clamp(0.0, 255.0).round() as u8;
                    rgb[o + 1] = (c[1] * shade * 255.0).clamp(0.0, 255.0).round() as u8;
                    rgb[o + 2] = (c[2] * shade * 255.0).clamp(0.0, 255.0).round() as u8;
                }
                ViewMode::Pbr => {
                    let (base, metal, rough, em) = if let Some(ov) = part_override {
                        (ov(pi, p), 0.0, 0.65, [0.0; 3])
                    } else {
                        let m = p.material;
                        let mut base = m.color;
                        let mut metal = m.metallic;
                        let mut rough = m.roughness;
                        if let Some(tx) = tex_opt {
                            if let Some(ref bc) = tx.base_color {
                                let s = bc.sample_bilinear_repeat(uv0[0], uv0[1]);
                                base = [
                                    srgb_to_linear(s[0]) * m.color[0],
                                    srgb_to_linear(s[1]) * m.color[1],
                                    srgb_to_linear(s[2]) * m.color[2],
                                ];
                            }
                            if let Some(ref mr) = tx.metal_rough {
                                let s = mr.sample_bilinear_repeat(uv0[0], uv0[1]);
                                rough = (s[1] * m.roughness).clamp(0.04, 1.0);
                                metal = (s[2] * m.metallic).clamp(0.0, 1.0);
                            }
                            if let Some(ref mrt) = tx.micro_rough {
                                if tx.micro_rough_delta.abs() > 1e-5 {
                                    let ms = mrt.sample_bilinear_repeat(uv1[0] * tx.micro_repeat, uv1[1] * tx.micro_repeat);
                                    let delta = (ms[0] - 0.5) * 2.0 * tx.micro_rough_delta;
                                    let min_r = if tx.is_textile { 0.88 } else { 0.04 };
                                    rough = (rough + delta).clamp(min_r, 1.0);
                                }
                            }
                        }
                        let e = mul(m.emissive, m.strength.min(4.0));
                        (base, metal, rough, e)
                    };
                    let lin = shade_pbr(n, view, base, metal, rough, em, preset, lights);
                    rgb[o] = linear_to_srgb_u8(aces_tonemap(lin[0]));
                    rgb[o + 1] = linear_to_srgb_u8(aces_tonemap(lin[1]));
                    rgb[o + 2] = linear_to_srgb_u8(aces_tonemap(lin[2]));
                }
            }
        }
    }
    rgb
}

/// Render a 3x2 contact sheet PNG on the CPU for any `ViewMode`.
pub fn render_mode_sheet_cpu(
    parts: &[Part],
    extras: &SceneExtras,
    preset: LightingPreset,
    tile_size: usize,
    mode: ViewMode,
) -> Vec<u8> {
    let ts = tile_size.clamp(128, 1024);
    let (lo, hi) = if parts.is_empty() { ([-100.0; 3], [100.0; 3]) } else { bounds(parts) };
    let lights = lights_for(preset);
    let (mat_ids, mat_entries) = collect_material_legend(parts);
    let (prefix, bg) = match mode {
        ViewMode::Pbr => (
            format!("RUST-CPU {}", preset.as_str().to_ascii_uppercase()),
            match preset {
                LightingPreset::Studio => [35, 88, 145],
                LightingPreset::Night => [110, 42, 130],
            },
        ),
        ViewMode::UvChecker => ("UV CHECKER".to_string(), [140, 68, 24]),
        ViewMode::Normals => ("NORMALS CAM".to_string(), [68, 52, 148]),
        ViewMode::MaterialGroups => (format!("MATERIALS:{}", mat_entries.len()), [28, 108, 108]),
    };
    let mut tiles = Vec::with_capacity(6);
    for (label, dir, floor) in VIEWS {
        let show_floor = mode == ViewMode::Pbr && floor;
        let mut tile = render_view_cpu(
            parts,
            extras,
            lo,
            hi,
            dir,
            show_floor,
            ts,
            ts,
            preset,
            &lights,
            mode,
            Some(&mat_ids),
            None,
        );
        stamp_banner(&mut tile, ts, ts, &format!("{prefix} {label}"), bg);
        tiles.push(tile);
    }
    let sheet = stitch_3x2(&tiles, ts, ts);
    if mode == ViewMode::MaterialGroups {
        let (with_legend, total_h) = append_material_legend(&sheet, ts * 3, ts * 2, &mat_entries);
        crate::png_rgb(ts * 3, total_h, &with_legend)
    } else {
        crate::png_rgb(ts * 3, ts * 2, &sheet)
    }
}

/// Render a 3×2 6-view contact sheet PNG on the CPU with `studio` HDRI or `night` 3-color 3-point lighting.
pub fn render_sheet_cpu(parts: &[Part], preset: LightingPreset, tile_size: usize) -> Vec<u8> {
    render_mode_sheet_cpu(parts, &SceneExtras::default(), preset, tile_size, ViewMode::Pbr)
}

/// Rasterize UV islands of the worst-bleed (or largest) material into a 2D occupancy + mip-bleed heatmap PNG.
pub fn render_uv_map_png(parts: &[Part], tex_size: u32) -> Vec<u8> {
    let size = 512usize;
    let mut rgb = vec![0u8; size * size * 3];
    for i in 0..size * size {
        rgb[i * 3] = 20;
        rgb[i * 3 + 1] = 24;
        rgb[i * 3 + 2] = 30;
    }
    // Group triangles by material and pick the one with highest mip_bleed_cells (ties: most tris).
    let uv_rep = crate::verify::check_uvs(parts, tex_size, 0.25, 2.0);
    let target_mat = uv_rep
        .materials
        .iter()
        .max_by_key(|(_, r)| (r.mip_bleed_cells, r.triangles))
        .map(|(k, _)| k.clone());
    let Some(mat_name) = target_mat else {
        stamp_banner(&mut rgb, size, size, "UV MAP EMPTY", [80, 40, 40]);
        return crate::png_rgb(size, size, &rgb);
    };

    let mut tris: Vec<[[f64; 2]; 3]> = Vec::new();
    for p in parts {
        if p.material.name != mat_name {
            continue;
        }
        for uv in &p.uv {
            if uv.iter().all(|q| q[0] >= 0.0 && q[0] <= 1.0 && q[1] >= 0.0 && q[1] <= 1.0) {
                tris.push(*uv);
            }
        }
    }
    // Union-find islands at 1e-5 UV tolerance.
    let n = tris.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            let px = p[x];
            p[x] = p[px];
            x = px;
        }
        x
    }
    let mut vert_owner: HashMap<(i64, i64), usize> = HashMap::with_capacity(n * 2);
    for (ti, uv) in tris.iter().enumerate() {
        for q in uv {
            let key = ((q[0] * 1e5).round() as i64, (q[1] * 1e5).round() as i64);
            if let Some(&o) = vert_owner.get(&key) {
                let (ra, rb) = (find(&mut parent, ti), find(&mut parent, o));
                if ra != rb { parent[ra] = rb; }
            } else {
                vert_owner.insert(key, ti);
            }
        }
    }
    let mut owners: Vec<u32> = Vec::with_capacity(n);
    let mut map_id: HashMap<usize, u32> = HashMap::new();
    let mut next_id = 1u32;
    for ti in 0..n {
        let r = find(&mut parent, ti);
        let id = *map_id.entry(r).or_insert_with(|| { let c = next_id; next_id += 1; c });
        owners.push(id);
    }

    let mut grid = vec![0u32; size * size];
    let sf = size as f64;
    let max_i = (size - 1) as isize;
    let mut bleed_px = 0usize;
    for (ti, uv) in tris.iter().enumerate() {
        let owner = owners[ti];
        let [a, mut b, mut c] = *uv;
        let area2 = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area2.abs() <= 1e-16 { continue; }
        if area2 < 0.0 { std::mem::swap(&mut b, &mut c); }
        let lo_u = a[0].min(b[0]).min(c[0]);
        let hi_u = a[0].max(b[0]).max(c[0]);
        let lo_v = a[1].min(b[1]).min(c[1]);
        let hi_v = a[1].max(b[1]).max(c[1]);
        let x0 = ((lo_u * sf).floor() as isize).clamp(0, max_i) as usize;
        let x1 = ((hi_u * sf).ceil() as isize).clamp(0, max_i) as usize;
        let y0 = ((lo_v * sf).floor() as isize).clamp(0, max_i) as usize;
        let y1 = ((hi_v * sf).ceil() as isize).clamp(0, max_i) as usize;
        let (e0x, e0y) = (b[0] - a[0], b[1] - a[1]);
        let (e1x, e1y) = (c[0] - b[0], c[1] - b[1]);
        let (e2x, e2y) = (a[0] - c[0], a[1] - c[1]);
        let h_inv = 0.5 / sf;
        let m0 = -h_inv * (e0x.abs() + e0y.abs()) - 1e-12;
        let m1 = -h_inv * (e1x.abs() + e1y.abs()) - 1e-12;
        let m2 = -h_inv * (e2x.abs() + e2y.abs()) - 1e-12;
        for py in y0..=y1 {
            let cy = (py as f64 + 0.5) / sf;
            // Flip V for image-top-down display.
            let img_y = size - 1 - py;
            let row = img_y * size;
            for px in x0..=x1 {
                let cx = (px as f64 + 0.5) / sf;
                if e0x * (cy - a[1]) - e0y * (cx - a[0]) < m0 { continue; }
                if e1x * (cy - b[1]) - e1y * (cx - b[0]) < m1 { continue; }
                if e2x * (cy - c[1]) - e2y * (cx - c[0]) < m2 { continue; }
                let idx = row + px;
                let slot = &mut grid[idx];
                if *slot == 0 {
                    *slot = owner;
                    let hue = owner.wrapping_mul(2654435761);
                    rgb[idx * 3] = 28 + ((hue >> 8) & 0x3F) as u8;
                    rgb[idx * 3 + 1] = 120 + ((hue >> 16) & 0x6F) as u8;
                    rgb[idx * 3 + 2] = 140 + ((hue >> 24) & 0x6F) as u8;
                } else if *slot != owner && *slot != u32::MAX {
                    *slot = u32::MAX;
                    bleed_px += 1;
                    rgb[idx * 3] = 255;
                    rgb[idx * 3 + 1] = 34;
                    rgb[idx * 3 + 2] = 51;
                }
            }
        }
    }
    let badge = if bleed_px > 0 { [180, 28, 38] } else { [24, 118, 62] };
    let label = format!("UV MAP BLEED:{}", uv_rep.materials[&mat_name].mip_bleed_cells);
    stamp_banner(&mut rgb, size, size, &label, badge);
    crate::png_rgb(size, size, &rgb)
}

/// Render a 2-tile (`FRONT` + `BACK`) pastel part-ID view highlighting defect parts in bright red/orange.
pub fn render_defects_png(parts: &[Part], report: Option<&VerifyReport>, tile_size: usize) -> Vec<u8> {
    let ts = tile_size.clamp(128, 768);
    let mut flagged: HashSet<String> = HashSet::new();
    if let Some(rep) = report {
        for s in &rep.self_intersections.coplanar_samples {
            for name in s.split('|') {
                flagged.insert(name.trim().to_string());
            }
        }
        for s in &rep.self_intersections.crossing_samples {
            if let Some((name, _)) = s.split_once(':') {
                flagged.insert(name.trim().to_string());
            }
        }
        for name in rep.uvs.parts_folded_uv.keys() {
            flagged.insert(name.clone());
        }
    }
    let (lo, hi) = if parts.is_empty() { ([-100.0; 3], [100.0; 3]) } else { bounds(parts) };
    let lights = lights_for(LightingPreset::Studio);
    let color_fn = |pi: usize, p: &Part| -> [f64; 3] {
        if flagged.contains(&p.name) {
            return [0.95, 0.14, 0.14];
        }
        let h = (pi as u32).wrapping_mul(2654435761);
        [
            0.35 + ((h & 0xFF) as f64 / 255.0) * 0.40,
            0.40 + (((h >> 8) & 0xFF) as f64 / 255.0) * 0.40,
            0.45 + (((h >> 16) & 0xFF) as f64 / 255.0) * 0.35,
        ]
    };
    let empty_extras = SceneExtras::default();
    let mut front = render_view_cpu(parts, &empty_extras, lo, hi, VIEWS[0].1, true, ts, ts, LightingPreset::Studio, &lights, ViewMode::Pbr, None, Some(&color_fn));
    let mut back = render_view_cpu(parts, &empty_extras, lo, hi, VIEWS[1].1, true, ts, ts, LightingPreset::Studio, &lights, ViewMode::Pbr, None, Some(&color_fn));
    let badge = if flagged.is_empty() { [24, 118, 62] } else { [180, 28, 38] };
    stamp_banner(&mut front, ts, ts, &format!("DEFECTS:{} FRONT", flagged.len()), badge);
    stamp_banner(&mut back, ts, ts, &format!("DEFECTS:{} BACK", flagged.len()), badge);
    let mut out = vec![0u8; ts * 2 * ts * 3];
    for y in 0..ts {
        let s = y * ts * 3;
        let d = y * ts * 2 * 3;
        out[d..d + ts * 3].copy_from_slice(&front[s..s + ts * 3]);
        out[d + ts * 3..d + ts * 6].copy_from_slice(&back[s..s + ts * 3]);
    }
    crate::png_rgb(ts * 2, ts, &out)
}

const RENDER_FILES: &[&str] = &[
    "sheet.png",
    "uv_checker.png",
    "normals.png",
    "materials.png",
    "uv_map.png",
    "defects.png",
];

/// Rotate existing render outputs so only the current and immediately previous render are kept.
/// Directory mode moves prior `RENDER_FILES` into `<out>/prev/`; single-file mode renames
/// `<stem>.<ext>` to `<stem>.prev.<ext>`. Older generations are deleted; unrelated files stay untouched.
fn rotate_render_outputs(out: &Path, single_file: bool) -> Result<(), String> {
    if single_file {
        if out.exists() {
            let stem = out.file_stem().and_then(|s| s.to_str()).unwrap_or("render");
            let ext = out.extension().and_then(|s| s.to_str()).unwrap_or("png");
            let prev_path = out.with_file_name(format!("{stem}.prev.{ext}"));
            if prev_path.exists() {
                std::fs::remove_file(&prev_path)
                    .map_err(|e| format!("cannot remove {}: {e}", prev_path.display()))?;
            }
            std::fs::rename(out, &prev_path)
                .map_err(|e| format!("cannot rotate {} -> {}: {e}", out.display(), prev_path.display()))?;
        }
        return Ok(());
    }
    let existing: Vec<&str> = RENDER_FILES
        .iter()
        .copied()
        .filter(|name| out.join(name).is_file())
        .collect();
    if existing.is_empty() {
        return Ok(());
    }
    let prev = out.join("prev");
    if prev.exists() {
        std::fs::remove_dir_all(&prev)
            .map_err(|e| format!("cannot clear {}: {e}", prev.display()))?;
    }
    std::fs::create_dir_all(&prev)
        .map_err(|e| format!("cannot create {}: {e}", prev.display()))?;
    for name in existing {
        let src = out.join(name);
        let dst = prev.join(name);
        std::fs::rename(&src, &dst)
            .map_err(|e| format!("cannot rotate {} -> {}: {e}", src.display(), dst.display()))?;
    }
    Ok(())
}

/// Dispatch rendering (GPU when compiled & available under `Auto`/`Gpu`, else pure-CPU) and write PNGs.
pub fn render_outputs(
    parts: &[Part],
    opts: &RenderOpts,
    out_path: &str,
    report: Option<&VerifyReport>,
) -> Result<RenderResult, String> {
    render_outputs_with_extras(parts, &SceneExtras::default(), opts, out_path, report)
}

/// Dispatch rendering with decoded glTF PBR textures + `TEXCOORD_1` micro-detail + 3 diagnostic sheets.
pub fn render_outputs_with_extras(
    parts: &[Part],
    extras: &SceneExtras,
    opts: &RenderOpts,
    out_path: &str,
    report: Option<&VerifyReport>,
) -> Result<RenderResult, String> {
    let t0 = Instant::now();
    let out = Path::new(out_path);
    let single_file = out_path.to_ascii_lowercase().ends_with(".png");
    if single_file {
        if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    } else {
        std::fs::create_dir_all(out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    }

    let render_cpu_bundle = |label: &str| -> (Vec<u8>, Option<Vec<u8>>, Option<Vec<u8>>, Option<Vec<u8>>, String, Option<GpuScreenDiag>) {
        let pbr = render_mode_sheet_cpu(parts, extras, opts.preset, opts.tile_size, ViewMode::Pbr);
        if single_file {
            (pbr, None, None, None, label.to_string(), None)
        } else {
            let uvc = render_mode_sheet_cpu(parts, extras, opts.preset, opts.tile_size, ViewMode::UvChecker);
            let nrm = render_mode_sheet_cpu(parts, extras, opts.preset, opts.tile_size, ViewMode::Normals);
            let mat = render_mode_sheet_cpu(parts, extras, opts.preset, opts.tile_size, ViewMode::MaterialGroups);
            (pbr, Some(uvc), Some(nrm), Some(mat), label.to_string(), None)
        }
    };

    let mut renderer_fallback: Option<String> = None;
    let (sheet_png, uv_checker_png, normals_png, materials_png, renderer_used, gpu_diag) = match opts.renderer {
        RendererMode::Cpu => render_cpu_bundle("rust-cpu"),
        RendererMode::Gpu => {
            #[cfg(feature = "gpu")]
            {
                let b = crate::render_gpu::render_bundle_gpu(parts, extras, opts.preset, opts.tile_size, !single_file)?;
                let name = format!("rust-gpu ({})", b.diag.adapter);
                (b.sheet_png, b.uv_checker_png, b.normals_png, b.materials_png, name, Some(b.diag))
            }
            #[cfg(not(feature = "gpu"))]
            {
                return Err("GPU renderer not compiled into this binary; rebuild with --features gpu".into());
            }
        }
        RendererMode::Auto => {
            #[cfg(feature = "gpu")]
            {
                match crate::render_gpu::render_bundle_gpu(parts, extras, opts.preset, opts.tile_size, !single_file) {
                    Ok(b) => {
                        let name = format!("rust-gpu ({})", b.diag.adapter);
                        (b.sheet_png, b.uv_checker_png, b.normals_png, b.materials_png, name, Some(b.diag))
                    }
                    Err(e) => {
                        eprintln!("gen3d: warning: --renderer auto fell back to rust-cpu ({e})");
                        renderer_fallback = Some(format!("gpu_init_failed: {e}"));
                        render_cpu_bundle("rust-cpu (gpu fallback)")
                    }
                }
            }
            #[cfg(not(feature = "gpu"))]
            {
                eprintln!("gen3d: warning: --renderer auto fell back to rust-cpu (binary built without --features gpu; rebuild with `cargo build --release --features gpu` on GPU hosts)");
                renderer_fallback = Some("compiled_without_gpu_feature".into());
                render_cpu_bundle("rust-cpu")
            }
        }
    };

    // Rotate only after rendering succeeded so a failed render never wipes current or previous outputs.
    rotate_render_outputs(out, single_file)?;

    let mut files = Vec::new();
    let sheet_path = if single_file { out.to_path_buf() } else { out.join("sheet.png") };
    std::fs::write(&sheet_path, sheet_png).map_err(|e| format!("cannot write {}: {e}", sheet_path.display()))?;
    files.push(sheet_path.display().to_string());

    if !single_file {
        if let Some(bytes) = uv_checker_png {
            let p = out.join("uv_checker.png");
            std::fs::write(&p, bytes).map_err(|e| format!("cannot write {}: {e}", p.display()))?;
            files.push(p.display().to_string());
        }
        if let Some(bytes) = normals_png {
            let p = out.join("normals.png");
            std::fs::write(&p, bytes).map_err(|e| format!("cannot write {}: {e}", p.display()))?;
            files.push(p.display().to_string());
        }
        if let Some(bytes) = materials_png {
            let p = out.join("materials.png");
            std::fs::write(&p, bytes).map_err(|e| format!("cannot write {}: {e}", p.display()))?;
            files.push(p.display().to_string());
        }

        let uv_path = out.join("uv_map.png");
        let uv_png = render_uv_map_png(parts, opts.tex_size);
        std::fs::write(&uv_path, uv_png).map_err(|e| format!("cannot write {}: {e}", uv_path.display()))?;
        files.push(uv_path.display().to_string());

        let def_path = out.join("defects.png");
        let def_png = render_defects_png(parts, report, opts.tile_size.min(512));
        std::fs::write(&def_path, def_png).map_err(|e| format!("cannot write {}: {e}", def_path.display()))?;
        files.push(def_path.display().to_string());
    }

    Ok(RenderResult {
        renderer_used,
        renderer_fallback,
        preset: opts.preset.as_str().to_string(),
        sheet_ms: (t0.elapsed().as_secs_f64() * 100000.0).round() / 100.0,
        files,
        gpu_diag,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_box() -> Part {
        let mut p = Part::loft(
            "body",
            Material::new("M_Paint", [0.45, 0.48, 0.52], 0.25, 0.35),
            &[(cut_rect(120.0, 80.0, 0.0), 0.0), (cut_rect(120.0, 80.0, 0.0), 100.0)],
        );
        p.uv = p.t.iter().enumerate().map(|(i, _)| {
            let x = (i % 4) as f64 * 0.2;
            let y = (i / 4) as f64 * 0.2;
            [[x + 0.02, y + 0.02], [x + 0.16, y + 0.02], [x + 0.02, y + 0.16]]
        }).collect();
        p
    }

    #[test]
    fn cpu_studio_and_night_render_distinct_valid_pngs() {
        let p = test_box();
        let studio = render_sheet_cpu(std::slice::from_ref(&p), LightingPreset::Studio, 128);
        let night = render_sheet_cpu(std::slice::from_ref(&p), LightingPreset::Night, 128);
        assert_eq!(&studio[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&night[..8], b"\x89PNG\r\n\x1a\n");
        assert_ne!(studio, night, "studio and night presets must produce distinct renders");
        // Verify Night HDRI has stronger blue/magenta contrast than neutral Studio.
        let s_sky = sample_hdri([0.25, 0.92, 0.62], LightingPreset::Studio, 0.2);
        let n_sky = sample_hdri([0.25, 0.92, 0.62], LightingPreset::Night, 0.2);
        assert!(n_sky[2] > n_sky[1] * 1.4, "night rim should carry strong magenta/blue tint: {n_sky:?}");
        assert!(s_sky[0] > n_sky[0], "studio sky should be brighter overall than night");
    }

    #[test]
    fn uv_map_png_highlights_bleed_in_red() {
        let mut p = test_box();
        p.t.truncate(2);
        // 0.0002 UV gap (~0.4 px at 2048) -> non-overlapping polygons yet tight mip-bleed!
        p.uv = vec![
            [[0.10, 0.10], [0.1999, 0.10], [0.1999, 0.40]],
            [[0.2001, 0.10], [0.30, 0.10], [0.2001, 0.40]],
        ];
        let png = render_uv_map_png(&[p], 2048);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        // Uncompressed stored DEFLATE in png_rgb lets us verify exact red bleed pixels appear in IDAT!
        let has_red_bleed = png.windows(3).any(|w| w == [255, 34, 51]);
        assert!(has_red_bleed, "expected red bleed highlight pixels in uv_map.png");
    }

    #[test]
    fn cpu_diagnostic_views_produce_distinct_valid_pngs() {
        let p = test_box();
        let ex = SceneExtras::default();
        let pbr = render_mode_sheet_cpu(std::slice::from_ref(&p), &ex, LightingPreset::Studio, 128, ViewMode::Pbr);
        let uvc = render_mode_sheet_cpu(std::slice::from_ref(&p), &ex, LightingPreset::Studio, 128, ViewMode::UvChecker);
        let nrm = render_mode_sheet_cpu(std::slice::from_ref(&p), &ex, LightingPreset::Studio, 128, ViewMode::Normals);
        let mat = render_mode_sheet_cpu(std::slice::from_ref(&p), &ex, LightingPreset::Studio, 128, ViewMode::MaterialGroups);
        for png in [&pbr, &uvc, &nrm, &mat] {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        }
        assert_ne!(uvc, pbr);
        assert_ne!(nrm, pbr);
        assert_ne!(mat, pbr);
        assert_ne!(uvc, nrm);
        assert!(mat.len() > pbr.len(), "materials.png should include bottom legend bar");
    }

    #[test]
    fn rgba_decode_png_max_roundtrip_and_downsample() {
        let w = 16usize;
        let h = 16usize;
        let mut rgb = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 3;
                rgb[i] = (x * 16) as u8;
                rgb[i + 1] = (y * 16) as u8;
                rgb[i + 2] = 128;
            }
        }
        let encoded = crate::png_rgb(w, h, &rgb);
        let img = RgbaImage::decode_png_max(&encoded, 8).expect("decode_png_max failed");
        assert_eq!(img.width, 8);
        assert_eq!(img.height, 8);
        assert_eq!(img.data.len(), 8 * 8 * 4);
        let s = img.sample_bilinear_repeat(0.5, 0.5);
        assert!(s[2] > 0.45 && s[2] < 0.55 && s[3] > 0.99);
    }

    #[test]
    fn render_outputs_retains_only_current_and_last() {
        let p = test_box();
        let tmp = std::env::temp_dir().join(format!("gen3d_retain_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let dir_out = tmp.join("dir_run");
        let dir_s = dir_out.to_str().unwrap();
        let opts_studio = RenderOpts { preset: LightingPreset::Studio, tile_size: 128, renderer: RendererMode::Cpu, tex_size: 512 };
        let opts_night = RenderOpts { preset: LightingPreset::Night, tile_size: 128, renderer: RendererMode::Cpu, tex_size: 512 };

        // Run 1 (studio): no prev yet
        render_outputs(&[p.clone()], &opts_studio, dir_s, None).unwrap();
        let r1 = std::fs::read(dir_out.join("sheet.png")).unwrap();
        assert!(!dir_out.join("prev").exists(), "prev/ should not exist after first render");

        // Run 2 (night): sheet = r2, prev/sheet = r1
        render_outputs(&[p.clone()], &opts_night, dir_s, None).unwrap();
        let r2 = std::fs::read(dir_out.join("sheet.png")).unwrap();
        assert_ne!(r1, r2);
        assert_eq!(std::fs::read(dir_out.join("prev").join("sheet.png")).unwrap(), r1);

        // Run 3 (studio): sheet = r3 (== r1), prev/sheet = r2 (night); no nested prev/prev
        render_outputs(&[p.clone()], &opts_studio, dir_s, None).unwrap();
        let r3 = std::fs::read(dir_out.join("sheet.png")).unwrap();
        assert_eq!(r3, r1);
        assert_eq!(std::fs::read(dir_out.join("prev").join("sheet.png")).unwrap(), r2);
        assert!(!dir_out.join("prev").join("prev").exists(), "must never nest prev/prev");

        // Single-file mode: out.png / out.prev.png
        let file_out = tmp.join("preview.png");
        let file_prev = tmp.join("preview.prev.png");
        let file_s = file_out.to_str().unwrap();

        render_outputs(&[p.clone()], &opts_studio, file_s, None).unwrap();
        let f1 = std::fs::read(&file_out).unwrap();
        assert!(!file_prev.exists());

        render_outputs(&[p.clone()], &opts_night, file_s, None).unwrap();
        let f2 = std::fs::read(&file_out).unwrap();
        assert_ne!(f1, f2);
        assert_eq!(std::fs::read(&file_prev).unwrap(), f1);

        render_outputs(&[p], &opts_studio, file_s, None).unwrap();
        let f3 = std::fs::read(&file_out).unwrap();
        assert_eq!(f3, f1);
        assert_eq!(std::fs::read(&file_prev).unwrap(), f2);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn render_result_reports_renderer_fallback_status() {
        let p = test_box();
        let tmp = std::env::temp_dir().join(format!("gen3d_fallback_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let out_cpu = tmp.join("cpu.png");
        let opts_cpu = RenderOpts { preset: LightingPreset::Studio, tile_size: 128, renderer: RendererMode::Cpu, tex_size: 512 };
        let res_cpu = render_outputs(std::slice::from_ref(&p), &opts_cpu, out_cpu.to_str().unwrap(), None).unwrap();
        assert_eq!(res_cpu.renderer_used, "rust-cpu");
        assert!(res_cpu.renderer_fallback.is_none(), "explicit cpu must not set renderer_fallback");

        let out_auto = tmp.join("auto.png");
        let opts_auto = RenderOpts { preset: LightingPreset::Studio, tile_size: 128, renderer: RendererMode::Auto, tex_size: 512 };
        let res_auto = render_outputs(&[p], &opts_auto, out_auto.to_str().unwrap(), None).unwrap();
        if res_auto.renderer_used.starts_with("rust-gpu") {
            assert!(res_auto.renderer_fallback.is_none());
        } else {
            let fb = res_auto.renderer_fallback.as_deref().unwrap_or("");
            assert!(
                fb == "compiled_without_gpu_feature" || fb.starts_with("gpu_init_failed:"),
                "unexpected renderer_fallback: {fb:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
