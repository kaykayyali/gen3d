//! Optional headless GPU PBR renderer (`--features gpu`, `wgpu 24`).
//! Renders 4x MSAA 6-view PBR contact sheets with procedural equirectangular HDRI (`studio` / `night`) + 3-point lights
//! plus a 1x `Rgba32Uint` part-ID/depth diagnostic pass reporting visible parts, coverage, and screen-space z-fight pixels.
use crate::render::{
    build_hdri_rgba32f, camera_basis, lights_for, stamp_banner, stitch_3x2, GpuScreenDiag,
    LightingPreset, FOV_Y_RAD, VIEWS,
};
use crate::*;
use bytemuck::{Pod, Zeroable};
use std::collections::HashSet;
use wgpu::util::DeviceExt;

const HDRI_W: usize = 256;
const HDRI_H: usize = 128;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    pos: [f32; 3],
    nrm: [f32; 3],
    color: [f32; 3],
    metal_rough: [f32; 2],
    emissive: [f32; 3],
    part_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    eye: [f32; 4],       // xyz = eye, w = preset (0=studio, 1=night)
    fwd: [f32; 4],       // xyz = fwd, w = show_floor (0/1)
    right: [f32; 4],     // xyz = right, w = tan_half_x
    up: [f32; 4],        // xyz = up, w = tan_half_y
    box_lo: [f32; 4],    // xyz = lo, w = floor_z
    box_hi: [f32; 4],    // xyz = hi, w = model_size
    l0_dir: [f32; 4],    // xyz = dir, w = intensity
    l0_col: [f32; 4],    // rgb = color, w = hdri_w
    l1_dir: [f32; 4],    // xyz = dir, w = intensity
    l1_col: [f32; 4],    // rgb = color, w = hdri_h
    l2_dir: [f32; 4],    // xyz = dir, w = intensity
    l2_col: [f32; 4],    // rgb = color, w = far
}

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
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var hdri_tex: texture_2d<f32>;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) mr: vec2<f32>,
    @location(4) emissive: vec3<f32>,
    @location(5) part_id: u32,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) mr: vec2<f32>,
    @location(4) emissive: vec3<f32>,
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

fn sample_hdri_bilinear(dir: vec3<f32>) -> vec3<f32> {
    let d = normalize(dir);
    // Avoid atan2(0.0, 0.0) NaN on DX12 HLSL for exact +/-Z normals (flat floors & undersides!).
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

fn pow_safe(x: f32, y: f32) -> f32 {
    return pow(max(x, 0.0), y);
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

fn shade_pbr(n_in: vec3<f32>, v: vec3<f32>, base: vec3<f32>, metal_in: f32, rough_in: f32, emissive: vec3<f32>) -> vec3<f32> {
    var n = normalize(n_in);
    if (dot(n, v) < 0.0) { n = -n; }
    let ndotv = clamp(dot(n, v), 1e-4, 1.0);
    let rough = clamp(rough_in, 0.06, 1.0);
    let alpha = rough * rough;
    let a2 = alpha * alpha;
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let metal = clamp(metal_in, 0.0, 1.0);
    let f0 = mix(vec3<f32>(0.04), base, metal);
    let kd_base = 1.0 - metal;

    var lo = emissive;
    let dirs = array<vec4<f32>, 3>(u.l0_dir, u.l1_dir, u.l2_dir);
    let cols = array<vec4<f32>, 3>(u.l0_col, u.l1_col, u.l2_col);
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
        lo += (diff + spec) * cols[i].rgb * inten * ndotl;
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
            let fade = clamp(t / (size * 18.0), 0.0, 1.0);
            let fbase = select(vec3<f32>(0.28, 0.29, 0.31), vec3<f32>(0.045, 0.055, 0.085), is_night);
            let frough = select(0.88, 0.40, is_night);
            let fcol = shade_pbr(vec3<f32>(0.0, 0.0, 1.0), -ray, fbase * ao, 0.0, frough, vec3<f32>(0.0));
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
    return out;
}

@fragment
fn fs_mesh(in: VsOut) -> @location(0) vec4<f32> {
    let v = normalize(u.eye.xyz - in.world_pos);
    let lin = shade_pbr(in.nrm, v, in.color, in.mr.x, in.mr.y, in.emissive);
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
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) mr: vec2<f32>,
    @location(4) emissive: vec3<f32>,
    @location(5) part_id: u32,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) part_id: u32,
    @location(1) zc: f32,
};

@vertex
fn vs_diag(in: VsIn) -> VsOut {
    let rel = in.pos - u.eye.xyz;
    let zc = dot(rel, u.fwd.xyz);
    let xc = dot(rel, u.right.xyz);
    let yc = dot(rel, u.up.xyz);
    let near = u.box_hi.w * 0.002;
    let far = u.l2_col.w;
    let depth_ndc = (far * (zc - near)) / ((far - near) * max(zc, 1e-4));
    var out: VsOut;
    out.clip = vec4<f32>(xc / u.right.w, yc / u.up.w, depth_ndc * zc, zc);
    out.part_id = in.part_id + 1u;
    out.zc = zc;
    return out;
}

@fragment
fn fs_diag(in: VsOut) -> @location(0) vec4<u32> {
    return vec4<u32>(in.part_id, bitcast<u32>(in.zc), 0u, 1u);
}
"#;

fn build_vertices(parts: &[Part]) -> Vec<GpuVertex> {
    let total: usize = parts.iter().map(|p| p.t.len() * 3).sum();
    let mut out = Vec::with_capacity(total);
    for (pi, p) in parts.iter().enumerate() {
        let m = p.material;
        let col = [m.color[0] as f32, m.color[1] as f32, m.color[2] as f32];
        let mr = [m.metallic as f32, m.roughness as f32];
        let em_s = m.strength.min(4.0) as f32;
        let em = [m.emissive[0] as f32 * em_s, m.emissive[1] as f32 * em_s, m.emissive[2] as f32 * em_s];
        let nrms = p.normals();
        for (tri, tns) in p.t.iter().zip(&nrms) {
            for k in 0..3 {
                let v = p.v[tri[k] as usize];
                let n = tns[k];
                out.push(GpuVertex {
                    pos: [v[0] as f32, v[1] as f32, v[2] as f32],
                    nrm: [n[0] as f32, n[1] as f32, n[2] as f32],
                    color: col,
                    metal_rough: mr,
                    emissive: em,
                    part_id: pi as u32,
                });
            }
        }
    }
    out
}

fn make_uniforms(lo: V3, hi: V3, dir: V3, show_floor: bool, preset: LightingPreset) -> Uniforms {
    let mid = mul(add(lo, hi), 0.5);
    let size = len(sub(hi, lo)).max(1.0);
    let radius = size * 0.5;
    let floor_z = lo[2] - size * 0.001;
    let (eye, fwd, right, up) = camera_basis(mid, dir, radius);
    let tan_half = (FOV_Y_RAD * 0.5).tan() as f32;
    let lights = lights_for(preset);
    let pv = if preset == LightingPreset::Night { 1.0f32 } else { 0.0f32 };
    Uniforms {
        eye: [eye[0] as f32, eye[1] as f32, eye[2] as f32, pv],
        fwd: [fwd[0] as f32, fwd[1] as f32, fwd[2] as f32, if show_floor { 1.0 } else { 0.0 }],
        right: [right[0] as f32, right[1] as f32, right[2] as f32, tan_half],
        up: [up[0] as f32, up[1] as f32, up[2] as f32, tan_half],
        box_lo: [lo[0] as f32, lo[1] as f32, lo[2] as f32, floor_z as f32],
        box_hi: [hi[0] as f32, hi[1] as f32, hi[2] as f32, size as f32],
        l0_dir: [lights[0].dir[0] as f32, lights[0].dir[1] as f32, lights[0].dir[2] as f32, lights[0].intensity as f32],
        l0_col: [lights[0].color[0] as f32, lights[0].color[1] as f32, lights[0].color[2] as f32, HDRI_W as f32],
        l1_dir: [lights[1].dir[0] as f32, lights[1].dir[1] as f32, lights[1].dir[2] as f32, lights[1].intensity as f32],
        l1_col: [lights[1].color[0] as f32, lights[1].color[1] as f32, lights[1].color[2] as f32, HDRI_H as f32],
        l2_dir: [lights[2].dir[0] as f32, lights[2].dir[1] as f32, lights[2].dir[2] as f32, lights[2].intensity as f32],
        l2_col: [lights[2].color[0] as f32, lights[2].color[1] as f32, lights[2].color[2] as f32, (size * 60.0) as f32],
    }
}

/// Render a 4x MSAA 6-view PBR contact sheet PNG on the GPU + `Rgba32Uint` part-ID/depth screen diagnostics.
pub fn render_sheet_gpu(parts: &[Part], preset: LightingPreset, tile_size: usize) -> Result<(Vec<u8>, GpuScreenDiag), String> {
    let ts = tile_size.clamp(128, 1024);
    // Prefer native DX12 on Windows (wgpu-hal 24 Vulkan segfaults on NVIDIA driver init during headless MSAA/readback).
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

    let verts = build_vertices(parts);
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

    // Upload procedural equirectangular HDRI (Rgba32Float, non-filterable with manual bilinear sampling).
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

    let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("uniforms"),
        size: std::mem::size_of::<Uniforms>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("pbr-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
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
        ],
    });
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("pbr-bg"),
        layout: &bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&hdri_view) },
        ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("pbr-pl"),
        bind_group_layouts: &[&bgl],
        push_constant_ranges: &[],
    });

    let pbr_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("pbr-wgsl"),
        source: wgpu::ShaderSource::Wgsl(PBR_WGSL.into()),
    });
    let v_attrs = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x3,
        3 => Float32x2,
        4 => Float32x3,
        5 => Uint32
    ];
    let v_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &v_attrs,
    };

    let sample_count = 4u32;
    let bg_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("bg-pipe"),
        layout: Some(&pl),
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
        layout: Some(&pl),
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

    // Render targets (4x MSAA -> resolve Rgba8Unorm)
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
    let msaa_view = msaa_tex.create_view(&Default::default());
    let resolve_view = resolve_tex.create_view(&Default::default());
    let depth_view = depth_tex.create_view(&Default::default());

    let padded_bpr = ((ts * 4 + 255) & !255) as u32;
    let read_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback-rgba"),
        size: (padded_bpr as u64) * (ts as u64),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let badge_bg = match preset {
        LightingPreset::Studio => [24, 118, 62],
        LightingPreset::Night => [150, 42, 165],
    };
    let mut tiles = Vec::with_capacity(6);
    for (label, dir, floor) in VIEWS {
        let u = make_uniforms(lo, hi, dir, floor, preset);
        queue.write_buffer(&ubuf, 0, bytemuck::bytes_of(&u));
        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("view-enc") });
        {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pbr-pass"),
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
            rp.set_bind_group(0, &bg, &[]);
            rp.set_pipeline(&bg_pipe);
            rp.draw(0..3, 0..1);
            if let Some(ref vb) = vbuf {
                rp.set_pipeline(&mesh_pipe);
                rp.set_vertex_buffer(0, vb.slice(..));
                rp.draw(0..verts.len() as u32, 0..1);
            }
        }
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &resolve_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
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
        let stamp = format!("RUST-GPU {} {}", preset.as_str().to_ascii_uppercase(), label);
        stamp_banner(&mut tile, ts, ts, &stamp, badge_bg);
        tiles.push(tile);
    }

    // Diagnostic pass (1x Rgba32Uint part_id + depth) on FRONT and BACK.
    let diag_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("diag-bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        }],
    });
    let diag_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("diag-bg"),
        layout: &diag_bgl,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }],
    });
    let diag_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("diag-pl"),
        bind_group_layouts: &[&diag_bgl],
        push_constant_ranges: &[],
    });
    let diag_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("diag-wgsl"),
        source: wgpu::ShaderSource::Wgsl(DIAG_WGSL.into()),
    });
    let diag_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("diag-pipe"),
        layout: Some(&diag_pl),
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
    let diag_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("diag-id"),
        size: ext,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Uint,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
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
    let diag_view = diag_tex.create_view(&Default::default());
    let diag_dview = diag_depth.create_view(&Default::default());
    let diag_bpr = ((ts * 16 + 255) & !255) as u32;
    let diag_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback-diag"),
        size: (diag_bpr as u64) * (ts as u64),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut visible: HashSet<u32> = HashSet::new();
    let mut zfight_px = 0usize;
    let mut covered_px = 0usize;
    for view_idx in [0usize, 1usize] {
        let u = make_uniforms(lo, hi, VIEWS[view_idx].1, false, preset);
        queue.write_buffer(&ubuf, 0, bytemuck::bytes_of(&u));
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
                rp.set_bind_group(0, &diag_bg, &[]);
                rp.set_pipeline(&diag_pipe);
                rp.set_vertex_buffer(0, vb.slice(..));
                rp.draw(0..verts.len() as u32, 0..1);
            }
        }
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
        // Screen-space z-fight heuristic: adjacent pixels with distinct part IDs and < 0.05 mm depth separation.
        for y in 0..ts {
            for x in 0..ts - 1 {
                let i = y * ts + x;
                let j = i + 1;
                if grid_id[i] > 0 && grid_id[j] > 0 && grid_id[i] != grid_id[j] && (grid_z[i] - grid_z[j]).abs() < 0.05 {
                    zfight_px += 1;
                }
            }
        }
    }

    let sheet = stitch_3x2(&tiles, ts, ts);
    let png = crate::png_rgb(ts * 3, ts * 2, &sheet);
    let diag = GpuScreenDiag {
        adapter: adapter_name,
        visible_parts: visible.len(),
        total_parts: parts.len(),
        screen_zfight_pixels: zfight_px,
        coverage_fraction: ((covered_px as f64 / (2 * ts * ts) as f64) * 1000.0).round() / 1000.0,
    };
    Ok((png, diag))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_studio_and_night_render_valid_pngs() {
        let p = Part::loft(
            "gpu_box",
            Material::new("M_Steel", [0.65, 0.68, 0.72], 0.85, 0.25),
            &[(cut_rect(100.0, 100.0, 0.0), 0.0), (cut_rect(100.0, 100.0, 0.0), 80.0)],
        );
        let (s_png, s_diag) = render_sheet_gpu(std::slice::from_ref(&p), LightingPreset::Studio, 256).expect("GPU studio render");
        let (n_png, n_diag) = render_sheet_gpu(&[p], LightingPreset::Night, 256).expect("GPU night render");
        assert_eq!(&s_png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&n_png[..8], b"\x89PNG\r\n\x1a\n");
        assert_ne!(s_png, n_png);
        assert!(s_diag.visible_parts >= 1 && n_diag.visible_parts >= 1);
    }
}
