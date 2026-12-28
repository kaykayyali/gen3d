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
            let fade = (t / (model_size * 18.0)).clamp(0.0, 1.0);
            let (base, rough) = match preset {
                LightingPreset::Studio => ([0.28, 0.29, 0.31], 0.88),
                LightingPreset::Night => ([0.045, 0.055, 0.085], 0.40),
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
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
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

/// Render a single perspective view of `parts` using a pure-CPU scanline Z-buffer PBR rasterizer.
fn render_view_cpu(
    parts: &[Part],
    lo: V3,
    hi: V3,
    dir: V3,
    show_floor: bool,
    w: usize,
    h: usize,
    preset: LightingPreset,
    lights: &[Light3; 3],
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
    let mut hit_pos: Vec<[f32; 3]> = vec![[0.0; 3]; w * h];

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
        for tri in &p.t {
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
            // Flip normal toward camera if backfacing (thin shells/foliage).
            let tri_mid = mul(add(a, add(b, c)), 1.0 / 3.0);
            let nf = if dot(n, sub(eye, tri_mid)) < 0.0 { mul(n, -1.0) } else { n };
            let nf32 = [nf[0] as f32, nf[1] as f32, nf[2] as f32];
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
                    let ba = w0 * inv_za * z;
                    let bb = w1 * inv_zb * z;
                    let bc = w2 * inv_zc * z;
                    hit_pos[idx] = [
                        (ba * a[0] + bb * b[0] + bc * c[0]) as f32,
                        (ba * a[1] + bb * b[1] + bc * c[1]) as f32,
                        (ba * a[2] + bb * b[2] + bc * c[2]) as f32,
                    ];
                }
            }
        }
    }

    for py in 0..h {
        let ny = (0.5 - (py as f64 + 0.5) / h as f64) * 2.0 * tan_half_y;
        let row = py * w;
        for px in 0..w {
            let idx = row + px;
            let nx = ((px as f64 + 0.5) / w as f64 - 0.5) * 2.0 * tan_half_x;
            let ray = unit(add(fwd, add(mul(right, nx), mul(up, ny))));
            let lin = if hit_part[idx] == u32::MAX {
                background_and_floor(eye, ray, show_floor, floor_z, lo, hi, size, depth[idx], preset, lights)
            } else {
                let pi = hit_part[idx] as usize;
                let p = &parts[pi];
                let n = hit_nrm[idx].map(f64::from);
                let wp = hit_pos[idx].map(f64::from);
                let view = unit(sub(eye, wp));
                let (base, metal, rough, em) = if let Some(ov) = part_override {
                    (ov(pi, p), 0.0, 0.65, [0.0; 3])
                } else {
                    let m = p.material;
                    let e = mul(m.emissive, m.strength.min(4.0));
                    (m.color, m.metallic, m.roughness, e)
                };
                shade_pbr(n, view, base, metal, rough, em, preset, lights)
            };
            let o = idx * 3;
            rgb[o] = linear_to_srgb_u8(aces_tonemap(lin[0]));
            rgb[o + 1] = linear_to_srgb_u8(aces_tonemap(lin[1]));
            rgb[o + 2] = linear_to_srgb_u8(aces_tonemap(lin[2]));
        }
    }
    rgb
}

/// Render a 3×2 6-view contact sheet PNG on the CPU with `studio` HDRI or `night` 3-color 3-point lighting.
pub fn render_sheet_cpu(parts: &[Part], preset: LightingPreset, tile_size: usize) -> Vec<u8> {
    let ts = tile_size.clamp(128, 1024);
    let (lo, hi) = if parts.is_empty() { ([-100.0; 3], [100.0; 3]) } else { bounds(parts) };
    let lights = lights_for(preset);
    let bg = match preset {
        LightingPreset::Studio => [35, 88, 145],
        LightingPreset::Night => [110, 42, 130],
    };
    let mut tiles = Vec::with_capacity(6);
    for (label, dir, floor) in VIEWS {
        let mut tile = render_view_cpu(parts, lo, hi, dir, floor, ts, ts, preset, &lights, None);
        let stamp = format!("RUST-CPU {} {}", preset.as_str().to_ascii_uppercase(), label);
        stamp_banner(&mut tile, ts, ts, &stamp, bg);
        tiles.push(tile);
    }
    let sheet = stitch_3x2(&tiles, ts, ts);
    crate::png_rgb(ts * 3, ts * 2, &sheet)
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
    let mut front = render_view_cpu(parts, lo, hi, VIEWS[0].1, true, ts, ts, LightingPreset::Studio, &lights, Some(&color_fn));
    let mut back = render_view_cpu(parts, lo, hi, VIEWS[1].1, true, ts, ts, LightingPreset::Studio, &lights, Some(&color_fn));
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

/// Dispatch rendering (GPU when compiled & available under `Auto`/`Gpu`, else pure-CPU) and write PNGs.
pub fn render_outputs(
    parts: &[Part],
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

    let (sheet_png, renderer_used, gpu_diag): (Vec<u8>, String, Option<GpuScreenDiag>) = match opts.renderer {
        RendererMode::Cpu => (render_sheet_cpu(parts, opts.preset, opts.tile_size), "rust-cpu".into(), None),
        RendererMode::Gpu => {
            #[cfg(feature = "gpu")]
            {
                let (png, diag) = crate::render_gpu::render_sheet_gpu(parts, opts.preset, opts.tile_size)?;
                let name = format!("rust-gpu ({})", diag.adapter);
                (png, name, Some(diag))
            }
            #[cfg(not(feature = "gpu"))]
            {
                return Err("GPU renderer not compiled into this binary; rebuild with --features gpu".into());
            }
        }
        RendererMode::Auto => {
            #[cfg(feature = "gpu")]
            {
                match crate::render_gpu::render_sheet_gpu(parts, opts.preset, opts.tile_size) {
                    Ok((png, diag)) => {
                        let name = format!("rust-gpu ({})", diag.adapter);
                        (png, name, Some(diag))
                    }
                    Err(_) => (render_sheet_cpu(parts, opts.preset, opts.tile_size), "rust-cpu (gpu fallback)".into(), None),
                }
            }
            #[cfg(not(feature = "gpu"))]
            {
                (render_sheet_cpu(parts, opts.preset, opts.tile_size), "rust-cpu".into(), None)
            }
        }
    };

    let mut files = Vec::new();
    let sheet_path = if single_file { out.to_path_buf() } else { out.join("sheet.png") };
    std::fs::write(&sheet_path, sheet_png).map_err(|e| format!("cannot write {}: {e}", sheet_path.display()))?;
    files.push(sheet_path.display().to_string());

    if !single_file {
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
}
