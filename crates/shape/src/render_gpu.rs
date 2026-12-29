//! Optional headless GPU PBR renderer (`--features gpu`, `wgpu 24`).
//! Renders 4x MSAA 6-view PBR contact sheets with baked glTF PBR textures + `#20` `TEXCOORD_1` micro-detail,
//! procedural equirectangular HDRI (`studio` / `night`) + 3-point lights, 1024x1024 PCF key-light shadow map,
//! depth-buffer Vogel-disk SSAO crevice darkening, `Rgba32Uint` part-ID/depth screen diagnostics, and
//! 3 diagnostic sheets (`uv_checker.png`, `normals.png`, `materials.png` with legend).
use crate::render::{
    append_material_legend, build_hdri_rgba32f, camera_basis, collect_material_legend,
    compute_tri_tangent, lights_for, stamp_banner, stitch_3x2, GpuScreenDiag, LightingPreset,
    RgbaImage, SceneExtras, ViewMode, FOV_Y_RAD, VIEWS,
};
use crate::*;
use bytemuck::{Pod, Zeroable};
use std::collections::{HashMap, HashSet};
use wgpu::util::DeviceExt;

const HDRI_W: usize = 256;
const HDRI_H: usize = 128;
const SHADOW_SIZE: u32 = 1024;

pub struct GpuRenderBundle {
    pub sheet_png: Vec<u8>,
    pub uv_checker_png: Option<Vec<u8>>,
    pub normals_png: Option<Vec<u8>>,
    pub materials_png: Option<Vec<u8>>,
    pub diag: GpuScreenDiag,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    pos: [f32; 3],
    nrm: [f32; 3],
    color: [f32; 3],
    metal_rough: [f32; 2],
    emissive: [f32; 3],
    part_id: u32,
    uv0: [f32; 2],
    uv1: [f32; 2],
    tangent: [f32; 4],
    mat_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    eye: [f32; 4],           // xyz = eye, w = preset (0=studio, 1=night)
    fwd: [f32; 4],           // xyz = fwd, w = show_floor (0/1)
    right: [f32; 4],         // xyz = right, w = tan_half_x
    up: [f32; 4],            // xyz = up, w = tan_half_y
    box_lo: [f32; 4],        // xyz = lo, w = floor_z
    box_hi: [f32; 4],        // xyz = hi, w = model_size
    l0_dir: [f32; 4],        // xyz = dir, w = intensity
    l0_col: [f32; 4],        // rgb = color, w = hdri_w
    l1_dir: [f32; 4],        // xyz = dir, w = intensity
    l1_col: [f32; 4],        // rgb = color, w = hdri_h
    l2_dir: [f32; 4],        // xyz = dir, w = intensity
    l2_col: [f32; 4],        // rgb = color, w = far
    shadow_right: [f32; 4],  // xyz = ortho right, w = half_extent
    shadow_up: [f32; 4],     // xyz = ortho up, w = view_mode (0..3)
    shadow_dir: [f32; 4],    // xyz = toward light0, w = shadow_size
    shadow_center: [f32; 4], // xyz = model center, w = z_half_extent
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MatParams {
    // x = normal_scale, y = micro_repeat, z = micro_strength, w = micro_rough_delta
    p0: [f32; 4],
    // x = is_textile, y = has_base, z = has_mr, w = has_micro
    p1: [f32; 4],
}

struct MatBatch {
    name: String,
    first: u32,
    count: u32,
}

const SHADOW_WGSL: &str = r#"
struct Uniforms {
    eye: vec4<f32>,
    fwd: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    box_lo: vec4<f32>,
    box_hi: vec4<f32>,
    l0_dir: vec4<f32>,
    l0_col: vec4<f32>,
    l1_dir: vec4<f32>,
    l1_col: vec4<f32>,
    l2_dir: vec4<f32>,
    l2_col: vec4<f32>,
    shadow_right: vec4<f32>,
    shadow_up: vec4<f32>,
    shadow_dir: vec4<f32>,
    shadow_center: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

@vertex
fn vs_shadow(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
    let rel = pos - u.shadow_center.xyz;
    let s_fwd = -u.shadow_dir.xyz;
    let sx = dot(rel, u.shadow_right.xyz) / u.shadow_right.w;
    let sy = dot(rel, u.shadow_up.xyz) / u.shadow_right.w;
    let sz = (dot(rel, s_fwd) / u.shadow_center.w) * 0.5 + 0.5;
    return vec4<f32>(sx, sy, clamp(sz, 0.0, 1.0), 1.0);
}
"#;

const PBR_WGSL: &str = r#"
const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;

struct Uniforms {
    eye: vec4<f32>,
    fwd: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    box_lo: vec4<f32>,
    box_hi: vec4<f32>,
    l0_dir: vec4<f32>,
    l0_col: vec4<f32>,
    l1_dir: vec4<f32>,
    l1_col: vec4<f32>,
    l2_dir: vec4<f32>,
    l2_col: vec4<f32>,
    shadow_right: vec4<f32>,
    shadow_up: vec4<f32>,
    shadow_dir: vec4<f32>,
    shadow_center: vec4<f32>,
};

struct MatParams {
    p0: vec4<f32>,
    p1: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var hdri_tex: texture_2d<f32>;
@group(0) @binding(2) var shadow_tex: texture_depth_2d;

@group(1) @binding(0) var<uniform> mp: MatParams;
@group(1) @binding(1) var base_tex: texture_2d<f32>;
@group(1) @binding(2) var mr_tex: texture_2d<f32>;
@group(1) @binding(3) var nrm_tex: texture_2d<f32>;
@group(1) @binding(4) var micro_nrm_tex: texture_2d<f32>;
@group(1) @binding(5) var micro_rough_tex: texture_2d<f32>;
@group(1) @binding(6) var lin_samp: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) mr: vec2<f32>,
    @location(4) emissive: vec3<f32>,
    @location(5) part_id: u32,
    @location(6) uv0: vec2<f32>,
    @location(7) uv1: vec2<f32>,
    @location(8) tangent: vec4<f32>,
    @location(9) mat_id: u32,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) mr: vec2<f32>,
    @location(4) emissive: vec3<f32>,
    @location(5) uv0: vec2<f32>,
    @location(6) uv1: vec2<f32>,
    @location(7) tangent: vec4<f32>,
    @location(8) @interpolate(flat) mat_id: u32,
};

struct BgOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

fn aces(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn to_srgb(x: vec3<f32>) -> vec3<f32> {
    let lo = 12.92 * x;
    let hi = 1.055 * pow(max(x, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return clamp(select(hi, lo, x <= vec3<f32>(0.0031308)), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn pow_safe(x: f32, y: f32) -> f32 {
    return pow(max(x, 0.0), y);
}

fn sample_hdri_bilinear(dir: vec3<f32>) -> vec3<f32> {
    let d = normalize(dir);
    let phi = select(0.0, atan2(d.y, d.x), abs(d.x) + abs(d.y) > 1e-6);
    let theta = acos(clamp(d.z, -1.0, 1.0));
    let fu = fract(phi / TAU + 0.5) * u.l0_col.w - 0.5;
    let fv = clamp(theta / PI * u.l1_col.w - 0.5, 0.0, u.l1_col.w - 1.001);
    let w = i32(u.l0_col.w);
    let h = i32(u.l1_col.w);
    let x0 = ((i32(floor(fu)) % w) + w) % w;
    let x1 = (x0 + 1) % w;
    let y0 = clamp(i32(floor(fv)), 0, h - 1);
    let y1 = clamp(y0 + 1, 0, h - 1);
    let tx = fract(fu);
    let ty = clamp(fv - f32(y0), 0.0, 1.0);
    let c00 = textureLoad(hdri_tex, vec2<i32>(x0, y0), 0).rgb;
    let c10 = textureLoad(hdri_tex, vec2<i32>(x1, y0), 0).rgb;
    let c01 = textureLoad(hdri_tex, vec2<i32>(x0, y1), 0).rgb;
    let c11 = textureLoad(hdri_tex, vec2<i32>(x1, y1), 0).rgb;
    return mix(mix(c00, c10, tx), mix(c01, c11, tx), ty);
}

fn sample_shadow_pcf(world_pos: vec3<f32>, geom_n: vec3<f32>) -> f32 {
    let size = u.box_hi.w;
    let biased_pos = world_pos + geom_n * (0.004 * size);
    let rel = biased_pos - u.shadow_center.xyz;
    let s_fwd = -u.shadow_dir.xyz;
    let sx = (dot(rel, u.shadow_right.xyz) / u.shadow_right.w) * 0.5 + 0.5;
    let sy = 0.5 - (dot(rel, u.shadow_up.xyz) / u.shadow_right.w) * 0.5;
    let sz = (dot(rel, s_fwd) / u.shadow_center.w) * 0.5 + 0.5;
    if (sx < 0.0 || sx > 1.0 || sy < 0.0 || sy > 1.0 || sz < 0.0 || sz > 1.0) {
        return 1.0;
    }
    let sdim = i32(u.shadow_dir.w);
    let cx = i32(sx * f32(sdim));
    let cy = i32(sy * f32(sdim));
    let ref_z = sz - 0.004;
    var lit = 0.0;
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let tx = clamp(cx + dx, 0, sdim - 1);
            let ty = clamp(cy + dy, 0, sdim - 1);
            let sd = textureLoad(shadow_tex, vec2<i32>(tx, ty), 0);
            if (ref_z <= sd) {
                lit = lit + 1.0;
            }
        }
    }
    return lit / 9.0;
}

fn sky_backdrop(dir: vec3<f32>, is_night: bool) -> vec3<f32> {
    let d = normalize(dir);
    let up = clamp(d.z, 0.0, 1.0);
    let down = clamp(-d.z, 0.0, 1.0);
    if (!is_night) {
        var c = mix(vec3<f32>(0.18, 0.19, 0.22), vec3<f32>(0.48, 0.50, 0.54), sqrt(up));
        if (d.z < 0.0) {
            c = mix(c, vec3<f32>(0.14, 0.15, 0.17), pow_safe(down, 0.6));
        }
        return c;
    }
    let horizon = pow_safe(1.0 - abs(d.z), 2.4);
    var c = vec3<f32>(0.014, 0.022, 0.048) + vec3<f32>(0.026, 0.044, 0.088) * horizon;
    if (d.z < 0.0) {
        c = mix(c, vec3<f32>(0.016, 0.024, 0.042), pow_safe(down, 0.5));
    }
    let moon = pow_safe(max(dot(d, normalize(vec3<f32>(-0.35, 0.75, 0.55))), 0.0), 90.0) * 0.45;
    return max(c + vec3<f32>(0.72, 0.84, 1.0) * moon, vec3<f32>(0.018, 0.028, 0.058));
}

fn shade_pbr(
    n_in: vec3<f32>,
    v: vec3<f32>,
    base: vec3<f32>,
    metal_in: f32,
    rough_in: f32,
    emissive: vec3<f32>,
    l0_shadow: f32,
) -> vec3<f32> {
    var n = normalize(n_in);
    if (dot(n, v) < 0.0) { n = -n; }
    let ndotv = clamp(dot(n, v), 1e-4, 1.0);
    let rough = clamp(rough_in, 0.04, 1.0);
    let alpha = rough * rough;
    let a2 = alpha * alpha;
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let metal = clamp(metal_in, 0.0, 1.0);
    let f0 = mix(vec3<f32>(0.04), base, metal);
    let kd_base = 1.0 - metal;

    var lo = emissive;
    let dirs = array<vec4<f32>, 3>(u.l0_dir, u.l1_dir, u.l2_dir);
    let cols = array<vec4<f32>, 3>(u.l0_col, u.l1_col, u.l2_col);
    let shads = array<f32, 3>(l0_shadow, 1.0, 1.0);
    for (var i = 0; i < 3; i = i + 1) {
        let l = dirs[i].xyz;
        let inten = dirs[i].w;
        let ndotl = clamp(dot(n, l), 0.0, 1.0);
        if (ndotl <= 1e-5) { continue; }
        let h_raw = v + l;
        let h_len = length(h_raw);
        let h = select(n, h_raw / max(h_len, 1e-5), h_len > 1e-4);
        let ndoth = clamp(dot(n, h), 0.0, 1.0);
        let vdoth = clamp(dot(v, h), 0.0, 1.0);
        let denom_d = ndoth * ndoth * (a2 - 1.0) + 1.0;
        let d_term = a2 / max(PI * denom_d * denom_d, 1e-6);
        let g_term = (ndotv / (ndotv * (1.0 - k) + k)) * (ndotl / (ndotl * (1.0 - k) + k));
        let f_term = f0 + (vec3<f32>(1.0) - f0) * pow_safe(1.0 - vdoth, 5.0);
        let spec = (d_term * g_term * f_term) / max(4.0 * ndotv * ndotl, 1e-4);
        let diff = (vec3<f32>(1.0) - f_term) * kd_base * base / PI;
        lo += (diff + spec) * cols[i].rgb * inten * ndotl * shads[i];
    }

    let is_night = u.eye.w > 0.5;
    let env_sharp = sample_hdri_bilinear(reflect(-v, n));
    let env_soft = sample_hdri_bilinear(n);
    let env_avg = select(vec3<f32>(0.36, 0.38, 0.42), vec3<f32>(0.04, 0.06, 0.11), is_night);
    let env_d = mix(env_soft, env_avg, 0.55);
    let env_s = mix(env_sharp, env_avg, rough * rough * 0.72);
    let f_env = f0 + (max(f0, vec3<f32>(1.0 - rough)) - f0) * pow_safe(1.0 - ndotv, 5.0);
    let amb_s = select(0.34, 0.38, is_night);
    let sp_s = select(0.52, 0.85, is_night);
    lo += (vec3<f32>(1.0) - f_env) * kd_base * base * env_d * amb_s;
    lo += f_env * env_s * sp_s;
    return max(lo, vec3<f32>(0.0));
}

fn mat_palette_color(idx: u32) -> vec3<f32> {
    let hue = fract(f32(idx) * 0.61803398875);
    let m3 = idx % 3u;
    let sat = select(0.80, 0.72, m3 == 1u);
    let lit = select(select(0.60, 0.48, m3 == 1u), 0.54, m3 == 0u);
    let c = (1.0 - abs(2.0 * lit - 1.0)) * sat;
    let h6 = hue * 6.0;
    let x = c * (1.0 - abs((h6 % 2.0) - 1.0));
    var rgb = vec3<f32>(c, 0.0, x);
    let hi = i32(h6);
    if (hi == 0) { rgb = vec3<f32>(c, x, 0.0); }
    else if (hi == 1) { rgb = vec3<f32>(x, c, 0.0); }
    else if (hi == 2) { rgb = vec3<f32>(0.0, c, x); }
    else if (hi == 3) { rgb = vec3<f32>(0.0, x, c); }
    else if (hi == 4) { rgb = vec3<f32>(x, 0.0, c); }
    let m = lit - c * 0.5;
    return rgb + vec3<f32>(m);
}

fn uv_checker_col(uv_in: vec2<f32>) -> vec3<f32> {
    let uf = fract(uv_in.x);
    let vf = fract(uv_in.y);
    let chk = (i32(floor(uf * 16.0)) + i32(floor(vf * 16.0))) & 1;
    let base = select(0.22, 0.88, chk == 0);
    let qu = i32(floor(uf * 2.0));
    let qv = i32(floor(vf * 2.0));
    var tint = vec3<f32>(0.98, 0.94, 0.78);
    if (qu == 0 && qv == 0) { tint = vec3<f32>(1.00, 0.86, 0.82); }
    else if (qu == 1 && qv == 0) { tint = vec3<f32>(0.82, 0.98, 0.86); }
    else if (qu == 0 && qv == 1) { tint = vec3<f32>(0.82, 0.90, 1.00); }
    var col = tint * base;
    let u4 = fract(uf * 4.0);
    let v4 = fract(vf * 4.0);
    let iu = u4 < 0.035 || u4 > 0.965;
    let iv = v4 < 0.035 || v4 > 0.965;
    if (iu && iv) { col = vec3<f32>(0.98, 0.95, 0.35); }
    else if (iu) { col = vec3<f32>(0.92, 0.20, 0.18); }
    else if (iv) { col = vec3<f32>(0.18, 0.86, 0.28); }
    return col;
}

@vertex
fn vs_bg(@builtin(vertex_index) vid: u32) -> BgOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    var out: BgOut;
    out.ndc = pos[vid];
    out.clip = vec4<f32>(pos[vid], 0.9999, 1.0);
    return out;
}

@fragment
fn fs_bg(in: BgOut) -> @location(0) vec4<f32> {
    let mode = i32(round(u.shadow_up.w));
    if (mode == 1) { return vec4<f32>(vec3<f32>(32.0, 34.0, 38.0) / 255.0, 1.0); }
    if (mode == 2) { return vec4<f32>(vec3<f32>(28.0, 32.0, 40.0) / 255.0, 1.0); }
    if (mode == 3) { return vec4<f32>(vec3<f32>(30.0, 34.0, 40.0) / 255.0, 1.0); }

    let ray = normalize(u.fwd.xyz + u.right.xyz * (in.ndc.x * u.right.w) + u.up.xyz * (in.ndc.y * u.up.w));
    let is_night = u.eye.w > 0.5;
    let sky = sky_backdrop(ray, is_night);
    var col = sky;
    if (u.fwd.w > 0.5 && ray.z < -1e-4) {
        let t = (u.box_lo.w - u.eye.z) / ray.z;
        let size = u.box_hi.w;
        if (t > 0.0 && t < size * 22.0) {
            let hp = u.eye.xyz + ray * t;
            let c = 0.5 * (u.box_lo.xyz + u.box_hi.xyz);
            let rx = max(0.5 * (u.box_hi.x - u.box_lo.x), size * 0.05);
            let ry = max(0.5 * (u.box_hi.y - u.box_lo.y), size * 0.05);
            let nx = (hp.x - c.x) / (rx * 1.18);
            let ny = (hp.y - c.y) / (ry * 1.18);
            let ao = 1.0 - 0.58 * exp(-(nx * nx + ny * ny) * 1.8);
            let fade_dist = select(18.0, 11.0, is_night);
            let fade = clamp(t / (size * fade_dist), 0.0, 1.0);
            let fbase = select(vec3<f32>(0.28, 0.29, 0.31), vec3<f32>(0.022, 0.028, 0.048), is_night);
            let frough = select(0.88, 0.86, is_night);
            let fshad = sample_shadow_pcf(hp, vec3<f32>(0.0, 0.0, 1.0));
            let fcol = shade_pbr(vec3<f32>(0.0, 0.0, 1.0), -ray, fbase * ao, 0.0, frough, vec3<f32>(0.0), mix(0.28, 1.0, fshad));
            col = mix(fcol, sky, fade * fade);
        }
    }
    return vec4<f32>(to_srgb(aces(max(col, vec3<f32>(0.0)))), 1.0);
}

@vertex
fn vs_mesh(in: VsIn) -> VsOut {
    let rel = in.pos - u.eye.xyz;
    let zc = dot(rel, u.fwd.xyz);
    let xc = dot(rel, u.right.xyz);
    let yc = dot(rel, u.up.xyz);
    let near = u.box_hi.w * 0.002;
    let far = u.l2_col.w;
    let depth_ndc = (far * (zc - near)) / ((far - near) * max(zc, 1e-4));
    var out: VsOut;
    out.clip = vec4<f32>(xc / u.right.w, yc / u.up.w, depth_ndc * zc, zc);
    out.world_pos = in.pos;
    out.nrm = in.nrm;
    out.color = in.color;
    out.mr = in.mr;
    out.emissive = in.emissive;
    out.uv0 = in.uv0;
    out.uv1 = in.uv1;
    out.tangent = in.tangent;
    out.mat_id = in.mat_id;
    return out;
}

@fragment
fn fs_mesh(in: VsOut) -> @location(0) vec4<f32> {
    // Sample all textures in uniform control flow to satisfy WGSL/DX12 derivative rules.
    let s_base = textureSample(base_tex, lin_samp, in.uv0);
    let s_mr = textureSample(mr_tex, lin_samp, in.uv0);
    let s_nrm = textureSample(nrm_tex, lin_samp, in.uv0);
    let micro_uv = in.uv1 * mp.p0.y;
    let s_mnrm = textureSample(micro_nrm_tex, lin_samp, micro_uv);
    let s_mrgh = textureSample(micro_rough_tex, lin_samp, micro_uv);

    let v = normalize(u.eye.xyz - in.world_pos);
    var gn = normalize(in.nrm);
    if (dot(gn, v) < 0.0) { gn = -gn; }

    // Orthogonalize tangent against shading normal and apply macro + micro normal maps.
    let t_raw = in.tangent.xyz - gn * dot(gn, in.tangent.xyz);
    let t_len = length(t_raw);
    let t_vec = select(vec3<f32>(1.0, 0.0, 0.0), t_raw / max(t_len, 1e-6), t_len > 1e-5);
    let b_vec = cross(gn, t_vec) * in.tangent.w;

    // Screen-space derivative fade prevents Nyquist moire on dense tiling weave/noise at distance.
    let micro_fw = max(length(dpdx(micro_uv)), length(dpdy(micro_uv)));
    let micro_fade = 1.0 - smoothstep(0.015, 0.065, micro_fw);

    var tnx = (s_nrm.x * 2.0 - 1.0) * mp.p0.x;
    var tny = -((s_nrm.y * 2.0 - 1.0) * mp.p0.x);
    let tnz = max(s_nrm.z * 2.0 - 1.0, 0.05);
    if (mp.p1.w > 0.5 && mp.p0.z > 1e-4) {
        let ms = mp.p0.z * micro_fade;
        tnx = tnx + (s_mnrm.x * 2.0 - 1.0) * ms;
        tny = tny - (s_mnrm.y * 2.0 - 1.0) * ms;
    }
    var n = normalize(t_vec * tnx + b_vec * tny + gn * tnz);
    if (dot(n, v) < 0.0) { n = gn; }

    let mode = i32(round(u.shadow_up.w));
    if (mode == 2) {
        let n_cam = vec3<f32>(dot(n, u.right.xyz), dot(n, u.up.xyz), dot(n, -u.fwd.xyz));
        return vec4<f32>(clamp(n_cam * 0.5 + 0.5, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }

    let diag_key = normalize(u.l0_dir.xyz + vec3<f32>(0.25, -0.15, 0.35));
    let ndotl_diag = clamp(max(dot(gn, diag_key), dot(gn, v) * 0.65), 0.0, 1.0);
    if (mode == 1) {
        let col = uv_checker_col(in.uv0) * (0.35 + 0.65 * ndotl_diag);
        return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }
    if (mode == 3) {
        let col = mat_palette_color(in.mat_id) * (0.40 + 0.60 * ndotl_diag);
        return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }

    // Mode 0: full PBR + baked textures + micro-detail roughness + PCF shadow map
    var base = in.color;
    if (mp.p1.y > 0.5) {
        base = s_base.rgb * in.color;
    }
    var metal = in.mr.x;
    var rough = in.mr.y;
    if (mp.p1.z > 0.5) {
        rough = s_mr.g * in.mr.y;
        metal = s_mr.b * in.mr.x;
    }
    if (mp.p1.w > 0.5 && abs(mp.p0.w) > 1e-5) {
        let delta = (s_mrgh.r - 0.5) * 2.0 * mp.p0.w;
        let min_r = select(0.04, 0.88, mp.p1.x > 0.5);
        rough = clamp(rough + delta, min_r, 1.0);
    }
    let shad = sample_shadow_pcf(in.world_pos, gn);
    let lin = shade_pbr(n, v, base, metal, rough, in.emissive, mix(0.22, 1.0, shad));
    return vec4<f32>(to_srgb(aces(lin)), 1.0);
}
"#;

const DIAG_WGSL: &str = r#"
struct Uniforms {
    eye: vec4<f32>,
    fwd: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    box_lo: vec4<f32>,
    box_hi: vec4<f32>,
    l0_dir: vec4<f32>,
    l0_col: vec4<f32>,
    l1_dir: vec4<f32>,
    l1_col: vec4<f32>,
    l2_dir: vec4<f32>,
    l2_col: vec4<f32>,
    shadow_right: vec4<f32>,
    shadow_up: vec4<f32>,
    shadow_dir: vec4<f32>,
    shadow_center: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) part_id: u32,
    @location(1) zc: f32,
};

@vertex
fn vs_diag(@location(0) pos: vec3<f32>, @location(5) part_id: u32) -> VsOut {
    let rel = pos - u.eye.xyz;
    let zc = dot(rel, u.fwd.xyz);
    let xc = dot(rel, u.right.xyz);
    let yc = dot(rel, u.up.xyz);
    let near = u.box_hi.w * 0.002;
    let far = u.l2_col.w;
    let depth_ndc = (far * (zc - near)) / ((far - near) * max(zc, 1e-4));
    var out: VsOut;
    out.clip = vec4<f32>(xc / u.right.w, yc / u.up.w, depth_ndc * zc, zc);
    out.part_id = part_id + 1u;
    out.zc = zc;
    return out;
}

@fragment
fn fs_diag(in: VsOut) -> @location(0) vec4<u32> {
    return vec4<u32>(in.part_id, bitcast<u32>(in.zc), 0u, 1u);
}
"#;

const SSAO_WGSL: &str = r#"
struct SsaoParams {
    // x = width, y = height, z = model_size, w = enabled (0/1)
    p: vec4<f32>,
};

@group(0) @binding(0) var<uniform> sp: SsaoParams;
@group(0) @binding(1) var color_tex: texture_2d<f32>;
@group(0) @binding(2) var diag_tex: texture_2d<u32>;

@vertex
fn vs_fs(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(pos[vid], 0.0, 1.0);
}

@fragment
fn fs_ssao(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let w = i32(sp.p.x);
    let h = i32(sp.p.y);
    let px = clamp(i32(pos.x), 0, w - 1);
    let py = clamp(i32(pos.y), 0, h - 1);
    let col = textureLoad(color_tex, vec2<i32>(px, py), 0);
    if (sp.p.w < 0.5) {
        return col;
    }
    let center = textureLoad(diag_tex, vec2<i32>(px, py), 0);
    if (center.x == 0u) {
        return col;
    }
    let zc = bitcast<f32>(center.y);
    let size = sp.p.z;
    let eps = size * 0.0015;
    let max_range = size * 0.06;
    let radius = 14.0;
    var occ = 0.0;
    let golden = 2.399963229728653;
    for (var i = 0; i < 12; i = i + 1) {
        let fi = f32(i);
        let r = radius * sqrt((fi + 0.5) / 12.0);
        let th = fi * golden;
        let sx = clamp(px + i32(round(cos(th) * r)), 0, w - 1);
        let sy = clamp(py + i32(round(sin(th) * r)), 0, h - 1);
        let s = textureLoad(diag_tex, vec2<i32>(sx, sy), 0);
        if (s.x > 0u) {
            let zs = bitcast<f32>(s.y);
            let diff = zc - zs;
            if (diff > eps && diff < max_range) {
                occ = occ + (1.0 - smoothstep(eps, max_range, diff));
            }
        }
    }
    let ao = clamp(1.0 - (occ / 12.0) * 0.85, 0.58, 1.0);
    // Apply AO in approximate linear space so crevices stay rich without flattening highlights.
    let lin = pow(max(col.rgb, vec3<f32>(0.0)), vec3<f32>(2.2)) * ao;
    let out_rgb = clamp(pow(max(lin, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(out_rgb, 1.0);
}
"#;

fn build_batches(
    parts: &[Part],
    extras: &SceneExtras,
    mat_ids: &HashMap<String, usize>,
    mat_entries: &[(String, [u8; 3])],
) -> (Vec<GpuVertex>, Vec<MatBatch>) {
    let mut buckets: Vec<Vec<GpuVertex>> = vec![Vec::new(); mat_entries.len().max(1)];
    for (pi, p) in parts.iter().enumerate() {
        let m = p.material;
        let mname = if m.name.is_empty() { "M_Unknown" } else { m.name };
        let mid = mat_ids.get(mname).copied().unwrap_or(0);
        let col = [m.color[0] as f32, m.color[1] as f32, m.color[2] as f32];
        let mr = [m.metallic as f32, m.roughness as f32];
        let em_s = m.strength.min(4.0) as f32;
        let em = [m.emissive[0] as f32 * em_s, m.emissive[1] as f32 * em_s, m.emissive[2] as f32 * em_s];
        let nrms = p.normals();
        let has_uv = p.uv.len() == p.t.len();
        let uv1_opt = extras.uv1.get(pi).and_then(|o| o.as_ref());
        let bucket = &mut buckets[mid];
        for (ti, (tri, tns)) in p.t.iter().zip(&nrms).enumerate() {
            let p0 = p.v[tri[0] as usize];
            let p1 = p.v[tri[1] as usize];
            let p2 = p.v[tri[2] as usize];
            let uv0 = if has_uv { p.uv[ti] } else { [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]] };
            let uv1 = uv1_opt.and_then(|list| list.get(ti).copied()).unwrap_or(uv0);
            let fn_raw = cross(sub(p1, p0), sub(p2, p0));
            let face_n = if len(fn_raw) > 1e-12 { unit(fn_raw) } else { [0.0, 0.0, 1.0] };
            let (t_vec, t_sign) = compute_tri_tangent(p0, p1, p2, uv0[0], uv0[1], uv0[2], face_n);
            let tan4 = [t_vec[0] as f32, t_vec[1] as f32, t_vec[2] as f32, t_sign as f32];
            for k in 0..3 {
                let v = p.v[tri[k] as usize];
                let n = tns[k];
                bucket.push(GpuVertex {
                    pos: [v[0] as f32, v[1] as f32, v[2] as f32],
                    nrm: [n[0] as f32, n[1] as f32, n[2] as f32],
                    color: col,
                    metal_rough: mr,
                    emissive: em,
                    part_id: pi as u32,
                    uv0: [uv0[k][0] as f32, uv0[k][1] as f32],
                    uv1: [uv1[k][0] as f32, uv1[k][1] as f32],
                    tangent: tan4,
                    mat_id: mid as u32,
                });
            }
        }
    }
    let mut verts = Vec::new();
    let mut batches = Vec::new();
    for (mid, b) in buckets.into_iter().enumerate() {
        if b.is_empty() {
            continue;
        }
        let name = mat_entries
            .get(mid)
            .map(|e| e.0.clone())
            .unwrap_or_else(|| "M_Unknown".to_string());
        let first = verts.len() as u32;
        let count = b.len() as u32;
        verts.extend(b);
        batches.push(MatBatch { name, first, count });
    }
    (verts, batches)
}

fn make_uniforms(
    lo: V3,
    hi: V3,
    dir: V3,
    show_floor: bool,
    preset: LightingPreset,
    mode: ViewMode,
) -> Uniforms {
    let mid = mul(add(lo, hi), 0.5);
    let size = len(sub(hi, lo)).max(1.0);
    let radius = size * 0.5;
    let floor_z = lo[2] - size * 0.001;
    let (eye, fwd, right, up) = camera_basis(mid, dir, radius);
    let tan_half = (FOV_Y_RAD * 0.5).tan() as f32;
    let lights = lights_for(preset);
    let pv = if preset == LightingPreset::Night { 1.0f32 } else { 0.0f32 };

    // Ortho key-light basis for shadow map (fixed in world space across all 6 views).
    let l0 = unit(lights[0].dir);
    let s_fwd = mul(l0, -1.0);
    let world_up = if s_fwd[2].abs() < 0.99 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let s_right = unit(cross(s_fwd, world_up));
    let s_up = unit(cross(s_right, s_fwd));
    let s_half = (radius * 1.15) as f32;
    let s_z_half = (radius * 1.45) as f32;

    Uniforms {
        eye: [eye[0] as f32, eye[1] as f32, eye[2] as f32, pv],
        fwd: [fwd[0] as f32, fwd[1] as f32, fwd[2] as f32, if show_floor { 1.0 } else { 0.0 }],
        right: [right[0] as f32, right[1] as f32, right[2] as f32, tan_half],
        up: [up[0] as f32, up[1] as f32, up[2] as f32, tan_half],
        box_lo: [lo[0] as f32, lo[1] as f32, lo[2] as f32, floor_z as f32],
        box_hi: [hi[0] as f32, hi[1] as f32, hi[2] as f32, size as f32],
        l0_dir: [l0[0] as f32, l0[1] as f32, l0[2] as f32, lights[0].intensity as f32],
        l0_col: [lights[0].color[0] as f32, lights[0].color[1] as f32, lights[0].color[2] as f32, HDRI_W as f32],
        l1_dir: [lights[1].dir[0] as f32, lights[1].dir[1] as f32, lights[1].dir[2] as f32, lights[1].intensity as f32],
        l1_col: [lights[1].color[0] as f32, lights[1].color[1] as f32, lights[1].color[2] as f32, HDRI_H as f32],
        l2_dir: [lights[2].dir[0] as f32, lights[2].dir[1] as f32, lights[2].dir[2] as f32, lights[2].intensity as f32],
        l2_col: [lights[2].color[0] as f32, lights[2].color[1] as f32, lights[2].color[2] as f32, (size * 60.0) as f32],
        shadow_right: [s_right[0] as f32, s_right[1] as f32, s_right[2] as f32, s_half],
        shadow_up: [s_up[0] as f32, s_up[1] as f32, s_up[2] as f32, mode as u32 as f32],
        shadow_dir: [l0[0] as f32, l0[1] as f32, l0[2] as f32, SHADOW_SIZE as f32],
        shadow_center: [mid[0] as f32, mid[1] as f32, mid[2] as f32, s_z_half],
    }
}

fn upload_rgba_tex(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    w: u32,
    h: u32,
    data: &[u8],
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let tex = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        data,
    );
    tex.create_view(&Default::default())
}

fn upload_opt_img(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    img: Option<&RgbaImage>,
    format: wgpu::TextureFormat,
) -> Option<wgpu::TextureView> {
    img.map(|im| upload_rgba_tex(device, queue, label, im.width, im.height, &im.data, format))
}

fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// Render PBR + optional 3 diagnostic contact sheets on the GPU in one device session.
pub fn render_bundle_gpu(
    parts: &[Part],
    extras: &SceneExtras,
    preset: LightingPreset,
    tile_size: usize,
    include_diag_sheets: bool,
) -> Result<GpuRenderBundle, String> {
    let ts = tile_size.clamp(128, 1024);
    #[cfg(windows)]
    let default_backends = wgpu::Backends::DX12;
    #[cfg(not(windows))]
    let default_backends = wgpu::Backends::VULKAN | wgpu::Backends::METAL;
    let backends = wgpu::Backends::from_env().unwrap_or(default_backends);
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
    }))
    .ok_or_else(|| "no hardware GPU adapter available for wgpu".to_string())?;
    let adapter_name = adapter.get_info().name;
    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor { label: Some("gen3d-gpu"), ..Default::default() },
        None,
    ))
    .map_err(|e| format!("wgpu request_device failed: {e}"))?;

    let (mat_ids, mat_entries) = collect_material_legend(parts);
    let (verts, batches) = build_batches(parts, extras, &mat_ids, &mat_entries);
    let vbuf = if verts.is_empty() {
        None
    } else {
        Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh-verts"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX,
        }))
    };
    let (lo, hi) = if parts.is_empty() { ([-100.0; 3], [100.0; 3]) } else { bounds(parts) };
    let size = len(sub(hi, lo)).max(1.0) as f32;

    // Shared sampler & 1x1 fallback textures
    let lin_samp = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("mat-linear-repeat"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let fb_white_srgb = upload_rgba_tex(&device, &queue, "fb-white-srgb", 1, 1, &[255, 255, 255, 255], wgpu::TextureFormat::Rgba8UnormSrgb);
    let fb_white_lin = upload_rgba_tex(&device, &queue, "fb-white-lin", 1, 1, &[255, 255, 255, 255], wgpu::TextureFormat::Rgba8Unorm);
    let fb_flat_nrm = upload_rgba_tex(&device, &queue, "fb-flat-nrm", 1, 1, &[128, 128, 255, 255], wgpu::TextureFormat::Rgba8Unorm);
    let fb_mid_gray = upload_rgba_tex(&device, &queue, "fb-mid-gray", 1, 1, &[128, 128, 128, 255], wgpu::TextureFormat::Rgba8Unorm);

    // Upload HDRI
    let hdri_data = build_hdri_rgba32f(HDRI_W, HDRI_H, preset);
    let hdri_tex = device.create_texture_with_data(
        &queue,
        &wgpu::TextureDescriptor {
            label: Some("hdri"),
            size: wgpu::Extent3d { width: HDRI_W as u32, height: HDRI_H as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        bytemuck::cast_slice(&hdri_data),
    );
    let hdri_view = hdri_tex.create_view(&Default::default());

    // Shadow map texture (1024x1024 Depth32Float)
    let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shadow-map"),
        size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let shadow_view = shadow_tex.create_view(&Default::default());

    let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("uniforms"),
        size: std::mem::size_of::<Uniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    // @group(0) layout (global uniforms + HDRI + shadow map)
    let global_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("pbr-global-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    });
    let global_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("pbr-global-bg"),
        layout: &global_bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&hdri_view) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&shadow_view) },
        ],
    });

    // @group(1) layout (per-material textures + params)
    let mat_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("mat-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            tex_entry(1),
            tex_entry(2),
            tex_entry(3),
            tex_entry(4),
            tex_entry(5),
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let mut mat_bgs: Vec<wgpu::BindGroup> = Vec::with_capacity(batches.len());
    for batch in &batches {
        let tx = extras.materials.get(&batch.name);
        let bc_v = upload_opt_img(&device, &queue, "bc", tx.and_then(|t| t.base_color.as_ref()), wgpu::TextureFormat::Rgba8UnormSrgb);
        let mr_v = upload_opt_img(&device, &queue, "mr", tx.and_then(|t| t.metal_rough.as_ref()), wgpu::TextureFormat::Rgba8Unorm);
        let nr_v = upload_opt_img(&device, &queue, "nr", tx.and_then(|t| t.normal.as_ref()), wgpu::TextureFormat::Rgba8Unorm);
        let mn_v = upload_opt_img(&device, &queue, "mn", tx.and_then(|t| t.micro_normal.as_ref()), wgpu::TextureFormat::Rgba8Unorm);
        let mrg_v = upload_opt_img(&device, &queue, "mrg", tx.and_then(|t| t.micro_rough.as_ref()), wgpu::TextureFormat::Rgba8Unorm);
        let params = if let Some(t) = tx {
            MatParams {
                p0: [
                    t.normal_scale as f32,
                    t.micro_repeat.max(1e-4) as f32,
                    t.micro_strength as f32,
                    t.micro_rough_delta as f32,
                ],
                p1: [
                    if t.is_textile { 1.0 } else { 0.0 },
                    if t.base_color.is_some() { 1.0 } else { 0.0 },
                    if t.metal_rough.is_some() { 1.0 } else { 0.0 },
                    if t.micro_normal.is_some() || t.micro_rough.is_some() { 1.0 } else { 0.0 },
                ],
            }
        } else {
            MatParams { p0: [1.0, 1.0, 0.0, 0.0], p1: [0.0; 4] }
        };
        let mbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mat-params"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mat-bg"),
            layout: &mat_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: mbuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(bc_v.as_ref().unwrap_or(&fb_white_srgb)) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(mr_v.as_ref().unwrap_or(&fb_white_lin)) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(nr_v.as_ref().unwrap_or(&fb_flat_nrm)) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(mn_v.as_ref().unwrap_or(&fb_flat_nrm)) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(mrg_v.as_ref().unwrap_or(&fb_mid_gray)) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&lin_samp) },
            ],
        });
        mat_bgs.push(bg);
    }

    // Pipelines
    let v_attrs = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x3,
        3 => Float32x2,
        4 => Float32x3,
        5 => Uint32,
        6 => Float32x2,
        7 => Float32x2,
        8 => Float32x4,
        9 => Uint32
    ];
    let v_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &v_attrs,
    };

    // Shadow pipeline
    let shadow_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("shadow-bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        }],
    });
    let shadow_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("shadow-bg"),
        layout: &shadow_bgl,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }],
    });
    let shadow_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shadow-pl"),
        bind_group_layouts: &[&shadow_bgl],
        push_constant_ranges: &[],
    });
    let shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shadow-wgsl"),
        source: wgpu::ShaderSource::Wgsl(SHADOW_WGSL.into()),
    });
    let shadow_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shadow-pipe"),
        layout: Some(&shadow_pl),
        vertex: wgpu::VertexState { module: &shadow_shader, entry_point: Some("vs_shadow"), buffers: &[v_layout.clone()], compilation_options: Default::default() },
        fragment: None,
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState { constant: 2, slope_scale: 1.5, clamp: 0.0 },
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });

    // Main PBR + Diag-view pipelines
    let pbr_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("pbr-pl"),
        bind_group_layouts: &[&global_bgl, &mat_bgl],
        push_constant_ranges: &[],
    });
    let pbr_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("pbr-wgsl"),
        source: wgpu::ShaderSource::Wgsl(PBR_WGSL.into()),
    });
    let sample_count = 4u32;
    let bg_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("bg-pl"),
        bind_group_layouts: &[&global_bgl],
        push_constant_ranges: &[],
    });
    let bg_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("bg-pipe"),
        layout: Some(&bg_pl),
        vertex: wgpu::VertexState { module: &pbr_shader, entry_point: Some("vs_bg"), buffers: &[], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &pbr_shader,
            entry_point: Some("fs_bg"),
            targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::Always,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState { count: sample_count, ..Default::default() },
        multiview: None,
        cache: None,
    });
    let mesh_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("mesh-pipe"),
        layout: Some(&pbr_pl),
        vertex: wgpu::VertexState { module: &pbr_shader, entry_point: Some("vs_mesh"), buffers: &[v_layout.clone()], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &pbr_shader,
            entry_point: Some("fs_mesh"),
            targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState { count: sample_count, ..Default::default() },
        multiview: None,
        cache: None,
    });

    // Diag (part_id + linear depth) pipeline
    let diag_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("diag-wgsl"),
        source: wgpu::ShaderSource::Wgsl(DIAG_WGSL.into()),
    });
    let diag_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("diag-pipe"),
        layout: Some(&shadow_pl),
        vertex: wgpu::VertexState { module: &diag_shader, entry_point: Some("vs_diag"), buffers: &[v_layout], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &diag_shader,
            entry_point: Some("fs_diag"),
            targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba32Uint, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::LessEqual,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });

    // Render targets
    let ext = wgpu::Extent3d { width: ts as u32, height: ts as u32, depth_or_array_layers: 1 };
    let msaa_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("msaa"),
        size: ext,
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let resolve_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("resolve"),
        size: ext,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let ssao_out_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ssao-out"),
        size: ext,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth-msaa"),
        size: ext,
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let diag_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("diag-id"),
        size: ext,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Uint,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let diag_depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("diag-depth"),
        size: ext,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });

    let msaa_view = msaa_tex.create_view(&Default::default());
    let resolve_view = resolve_tex.create_view(&Default::default());
    let ssao_out_view = ssao_out_tex.create_view(&Default::default());
    let depth_view = depth_tex.create_view(&Default::default());
    let diag_view = diag_tex.create_view(&Default::default());
    let diag_dview = diag_depth.create_view(&Default::default());

    // SSAO pipeline
    let ssao_ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("ssao-params"),
        contents: bytemuck::bytes_of(&[ts as f32, ts as f32, size, 1.0f32]),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let ssao_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("ssao-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    });
    let ssao_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ssao-bg"),
        layout: &ssao_bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: ssao_ubuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&resolve_view) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&diag_view) },
        ],
    });
    let ssao_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ssao-pl"),
        bind_group_layouts: &[&ssao_bgl],
        push_constant_ranges: &[],
    });
    let ssao_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ssao-wgsl"),
        source: wgpu::ShaderSource::Wgsl(SSAO_WGSL.into()),
    });
    let ssao_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ssao-pipe"),
        layout: Some(&ssao_pl),
        vertex: wgpu::VertexState { module: &ssao_shader, entry_point: Some("vs_fs"), buffers: &[], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &ssao_shader,
            entry_point: Some("fs_ssao"),
            targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });

    // Pass 0: render key-light ortho shadow map ONCE for all views.
    {
        let u0 = make_uniforms(lo, hi, VIEWS[0].1, false, preset, ViewMode::Pbr);
        queue.write_buffer(&ubuf, 0, bytemuck::bytes_of(&u0));
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("shadow-enc") });
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow-pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &shadow_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if let Some(ref vb) = vbuf {
                rp.set_bind_group(0, &shadow_bg, &[]);
                rp.set_pipeline(&shadow_pipe);
                rp.set_vertex_buffer(0, vb.slice(..));
                rp.draw(0..verts.len() as u32, 0..1);
            }
        }
        queue.submit(Some(enc.finish()));
    }

    let padded_bpr = ((ts * 4 + 255) & !255) as u32;
    let read_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback-rgba"),
        size: (padded_bpr as u64) * (ts as u64),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let diag_bpr = ((ts * 16 + 255) & !255) as u32;
    let diag_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback-diag"),
        size: (diag_bpr as u64) * (ts as u64),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let read_tile_rgb = |tex: &wgpu::Texture, enc_opt: Option<wgpu::CommandEncoder>| -> Result<Vec<u8>, String> {
        let mut enc = enc_opt.unwrap_or_else(|| device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("copy-enc") }));
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &read_buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded_bpr), rows_per_image: Some(ts as u32) },
            },
            ext,
        );
        queue.submit(Some(enc.finish()));
        let slice = read_buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| { let _ = tx.send(r); });
        device.poll(wgpu::Maintain::Wait);
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| format!("map_async failed: {e}"))?;
        let data = slice.get_mapped_range();
        let mut tile = vec![0u8; ts * ts * 3];
        for y in 0..ts {
            let row = &data[y * padded_bpr as usize..y * padded_bpr as usize + ts * 4];
            for x in 0..ts {
                let d = (y * ts + x) * 3;
                tile[d] = row[x * 4];
                tile[d + 1] = row[x * 4 + 1];
                tile[d + 2] = row[x * 4 + 2];
            }
        }
        drop(data);
        read_buf.unmap();
        Ok(tile)
    };

    let mut visible: HashSet<u32> = HashSet::new();
    let mut zfight_px = 0usize;
    let mut covered_px = 0usize;

    let mut pbr_tiles = Vec::with_capacity(6);
    let mut uvc_tiles = Vec::with_capacity(if include_diag_sheets { 6 } else { 0 });
    let mut nrm_tiles = Vec::with_capacity(if include_diag_sheets { 6 } else { 0 });
    let mut mat_tiles = Vec::with_capacity(if include_diag_sheets { 6 } else { 0 });

    let pbr_badge = match preset {
        LightingPreset::Studio => [24, 118, 62],
        LightingPreset::Night => [150, 42, 165],
    };

    let modes: &[ViewMode] = if include_diag_sheets {
        &[ViewMode::Pbr, ViewMode::UvChecker, ViewMode::Normals, ViewMode::MaterialGroups]
    } else {
        &[ViewMode::Pbr]
    };

    for (vi, (label, dir, floor)) in VIEWS.iter().enumerate() {
        // Render 1x diag buffer for this view (used by SSAO + FRONT/BACK screen diagnostics).
        let u_diag = make_uniforms(lo, hi, *dir, false, preset, ViewMode::Pbr);
        queue.write_buffer(&ubuf, 0, bytemuck::bytes_of(&u_diag));
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("diag-enc") });
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("diag-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &diag_view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &diag_dview,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if let Some(ref vb) = vbuf {
                rp.set_bind_group(0, &shadow_bg, &[]);
                rp.set_pipeline(&diag_pipe);
                rp.set_vertex_buffer(0, vb.slice(..));
                rp.draw(0..verts.len() as u32, 0..1);
            }
        }
        if vi == 0 || vi == 1 {
            enc.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo { texture: &diag_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyBufferInfo {
                    buffer: &diag_buf,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(diag_bpr), rows_per_image: Some(ts as u32) },
                },
                ext,
            );
            queue.submit(Some(enc.finish()));
            let slice = diag_buf.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |r| { let _ = tx.send(r); });
            device.poll(wgpu::Maintain::Wait);
            rx.recv().map_err(|e| e.to_string())?.map_err(|e| format!("diag map_async failed: {e}"))?;
            let data = slice.get_mapped_range();
            let mut grid_id = vec![0u32; ts * ts];
            let mut grid_z = vec![0.0f32; ts * ts];
            for y in 0..ts {
                let row = &data[y * diag_bpr as usize..y * diag_bpr as usize + ts * 16];
                for x in 0..ts {
                    let id = u32::from_le_bytes(row[x * 16..x * 16 + 4].try_into().unwrap());
                    let zb = u32::from_le_bytes(row[x * 16 + 4..x * 16 + 8].try_into().unwrap());
                    let idx = y * ts + x;
                    grid_id[idx] = id;
                    grid_z[idx] = f32::from_bits(zb);
                    if id > 0 {
                        visible.insert(id - 1);
                        covered_px += 1;
                    }
                }
            }
            drop(data);
            diag_buf.unmap();
            for y in 0..ts {
                for x in 0..ts - 1 {
                    let i = y * ts + x;
                    let j = i + 1;
                    if grid_id[i] > 0 && grid_id[j] > 0 && grid_id[i] != grid_id[j] && (grid_z[i] - grid_z[j]).abs() < 0.05 {
                        zfight_px += 1;
                    }
                }
            }
        } else {
            queue.submit(Some(enc.finish()));
        }

        for &mode in modes {
            let show_floor = mode == ViewMode::Pbr && *floor;
            let u = make_uniforms(lo, hi, *dir, show_floor, preset, mode);
            queue.write_buffer(&ubuf, 0, bytemuck::bytes_of(&u));
            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("mode-enc") });
            {
                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("mode-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &msaa_view,
                        resolve_target: Some(&resolve_view),
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                rp.set_bind_group(0, &global_bg, &[]);
                rp.set_pipeline(&bg_pipe);
                rp.draw(0..3, 0..1);
                if let Some(ref vb) = vbuf {
                    rp.set_pipeline(&mesh_pipe);
                    rp.set_vertex_buffer(0, vb.slice(..));
                    for (batch, mbg) in batches.iter().zip(&mat_bgs) {
                        rp.set_bind_group(1, mbg, &[]);
                        rp.draw(batch.first..batch.first + batch.count, 0..1);
                    }
                }
            }
            let src_tex = if mode == ViewMode::Pbr {
                let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ssao-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &ssao_out_view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                rp.set_bind_group(0, &ssao_bg, &[]);
                rp.set_pipeline(&ssao_pipe);
                rp.draw(0..3, 0..1);
                &ssao_out_tex
            } else {
                &resolve_tex
            };
            let mut tile = read_tile_rgb(src_tex, Some(enc))?;
            match mode {
                ViewMode::Pbr => {
                    let stamp = format!("RUST-GPU {} {}", preset.as_str().to_ascii_uppercase(), label);
                    stamp_banner(&mut tile, ts, ts, &stamp, pbr_badge);
                    pbr_tiles.push(tile);
                }
                ViewMode::UvChecker => {
                    stamp_banner(&mut tile, ts, ts, &format!("UV CHECKER {label}"), [140, 68, 24]);
                    uvc_tiles.push(tile);
                }
                ViewMode::Normals => {
                    stamp_banner(&mut tile, ts, ts, &format!("NORMALS CAM {label}"), [68, 52, 148]);
                    nrm_tiles.push(tile);
                }
                ViewMode::MaterialGroups => {
                    stamp_banner(&mut tile, ts, ts, &format!("MATERIALS:{} {label}", mat_entries.len()), [28, 108, 108]);
                    mat_tiles.push(tile);
                }
            }
        }
    }

    let sheet_png = crate::png_rgb(ts * 3, ts * 2, &stitch_3x2(&pbr_tiles, ts, ts));
    let (uv_checker_png, normals_png, materials_png) = if include_diag_sheets {
        let uvc = crate::png_rgb(ts * 3, ts * 2, &stitch_3x2(&uvc_tiles, ts, ts));
        let nrm = crate::png_rgb(ts * 3, ts * 2, &stitch_3x2(&nrm_tiles, ts, ts));
        let mat_sheet = stitch_3x2(&mat_tiles, ts, ts);
        let (with_legend, total_h) = append_material_legend(&mat_sheet, ts * 3, ts * 2, &mat_entries);
        let mat = crate::png_rgb(ts * 3, total_h, &with_legend);
        (Some(uvc), Some(nrm), Some(mat))
    } else {
        (None, None, None)
    };

    let diag = GpuScreenDiag {
        adapter: adapter_name,
        visible_parts: visible.len(),
        total_parts: parts.len(),
        screen_zfight_pixels: zfight_px,
        coverage_fraction: ((covered_px as f64 / (2 * ts * ts) as f64) * 1000.0).round() / 1000.0,
    };
    Ok(GpuRenderBundle { sheet_png, uv_checker_png, normals_png, materials_png, diag })
}

/// Convenience wrapper returning only the PBR 6-view sheet PNG and screen diagnostics.
pub fn render_sheet_gpu(parts: &[Part], preset: LightingPreset, tile_size: usize) -> Result<(Vec<u8>, GpuScreenDiag), String> {
    let b = render_bundle_gpu(parts, &SceneExtras::default(), preset, tile_size, false)?;
    Ok((b.sheet_png, b.diag))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_box() -> Part {
        let mut p = Part::loft(
            "gpu_box",
            Material::new("M_Steel", [0.65, 0.68, 0.72], 0.85, 0.25),
            &[(cut_rect(100.0, 100.0, 0.0), 0.0), (cut_rect(100.0, 100.0, 0.0), 80.0)],
        );
        p.uv = p.t.iter().enumerate().map(|(i, _)| {
            let x = (i % 4) as f64 * 0.2;
            let y = (i / 4) as f64 * 0.2;
            [[x + 0.02, y + 0.02], [x + 0.16, y + 0.02], [x + 0.02, y + 0.16]]
        }).collect();
        p
    }

    #[test]
    fn gpu_studio_and_night_render_valid_pngs() {
        let p = test_box();
        let (s_png, s_diag) = render_sheet_gpu(std::slice::from_ref(&p), LightingPreset::Studio, 256).expect("GPU studio render");
        let (n_png, n_diag) = render_sheet_gpu(&[p], LightingPreset::Night, 256).expect("GPU night render");
        assert_eq!(&s_png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&n_png[..8], b"\x89PNG\r\n\x1a\n");
        assert_ne!(s_png, n_png);
        assert!(s_diag.visible_parts >= 1 && n_diag.visible_parts >= 1);
    }

    #[test]
    fn gpu_bundle_produces_all_diagnostic_sheets() {
        let p = test_box();
        let b = render_bundle_gpu(std::slice::from_ref(&p), &SceneExtras::default(), LightingPreset::Studio, 256, true)
            .expect("GPU bundle render");
        let uvc = b.uv_checker_png.expect("uv_checker_png");
        let nrm = b.normals_png.expect("normals_png");
        let mat = b.materials_png.expect("materials_png");
        for png in [&b.sheet_png, &uvc, &nrm, &mat] {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        }
        assert_ne!(uvc, b.sheet_png);
        assert_ne!(nrm, b.sheet_png);
        assert_ne!(mat, b.sheet_png);
        assert!(mat.len() > b.sheet_png.len(), "materials.png should include bottom legend bar");
    }
}
