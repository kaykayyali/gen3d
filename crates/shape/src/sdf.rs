//! Pure-Rust 3D Signed Distance Field (SDF) primitives, smooth combinators, and
//! 2-level narrow-band Kuhn 6-Tetrahedra isosurface extraction (`extract_sdf_mesh`).
//! Produces closed, watertight, edge-manifold triangle meshes directly from implicit fields —
//! eliminating internal overlapping geometry and boolean block seams by construction.
use crate::{add, cross, dot, len, mul, sub, Material, Part, UV_TILE_MM, V3};
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Smooth CSG combinators
// ---------------------------------------------------------------------------

/// Polynomial smooth minimum (smooth union) with blend radius `k` mm.
#[inline]
pub fn smin(a: f64, b: f64, k: f64) -> f64 {
    if k <= 1e-9 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Polynomial smooth maximum (smooth intersection) with blend radius `k` mm.
#[inline]
pub fn smax(a: f64, b: f64, k: f64) -> f64 {
    -smin(-a, -b, k)
}

/// Smooth subtraction: carves `cut` out of `base` with blend radius `k` mm.
#[inline]
pub fn ssub(base: f64, cut: f64, k: f64) -> f64 {
    smax(base, -cut, k)
}

// ---------------------------------------------------------------------------
// Analytic SDF primitives (millimetres, centered at origin unless noted)
// ---------------------------------------------------------------------------

/// Axis-aligned box SDF with half-extents `half`.
#[inline]
pub fn sd_box(p: V3, half: V3) -> f64 {
    let qx = p[0].abs() - half[0];
    let qy = p[1].abs() - half[1];
    let qz = p[2].abs() - half[2];
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    let oz = qz.max(0.0);
    (ox * ox + oy * oy + oz * oz).sqrt() + qx.max(qy.max(qz)).min(0.0)
}

/// Rounded axis-aligned box SDF with half-extents `half` and corner radius `r`.
#[inline]
pub fn sd_round_box(p: V3, half: V3, r: f64) -> f64 {
    let inner = [
        (half[0] - r).max(0.0),
        (half[1] - r).max(0.0),
        (half[2] - r).max(0.0),
    ];
    sd_box(p, inner) - r
}

/// Approximate (gradient-normalized) ellipsoid SDF with semi-axes `r`.
#[inline]
pub fn sd_ellipsoid(p: V3, r: V3) -> f64 {
    let rx = r[0].max(1e-6);
    let ry = r[1].max(1e-6);
    let rz = r[2].max(1e-6);
    let q0x = p[0] / rx;
    let q0y = p[1] / ry;
    let q0z = p[2] / rz;
    let k0 = (q0x * q0x + q0y * q0y + q0z * q0z).sqrt();
    if k0 < 1e-12 {
        return -rx.min(ry.min(rz));
    }
    let q1x = p[0] / (rx * rx);
    let q1y = p[1] / (ry * ry);
    let q1z = p[2] / (rz * rz);
    let k1 = (q1x * q1x + q1y * q1y + q1z * q1z).sqrt().max(1e-12);
    k0 * (k0 - 1.0) / k1
}

/// Capsule SDF between endpoints `a` and `b` with radius `r`.
#[inline]
pub fn sd_capsule(p: V3, a: V3, b: V3, r: f64) -> f64 {
    let pa = sub(p, a);
    let ba = sub(b, a);
    let denom = dot(ba, ba);
    let h = if denom > 1e-12 {
        (dot(pa, ba) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    len(sub(pa, mul(ba, h))) - r
}

/// Vertical capped cylinder SDF spanning `z0..=z1` with radius `r`.
#[inline]
pub fn sd_cylinder_z(p: V3, z0: f64, z1: f64, r: f64) -> f64 {
    let h = 0.5 * (z1 - z0).max(1e-6);
    let zc = 0.5 * (z0 + z1);
    let d_r = p[0].hypot(p[1]) - r;
    let d_z = (p[2] - zc).abs() - h;
    d_r.max(0.0).hypot(d_z.max(0.0)) + d_r.max(d_z).min(0.0)
}

/// Exact vertical capped cone (frustum) SDF spanning `z0..=z1` with radii `r0` at `z0` and `r1` at `z1`.
#[inline]
pub fn sd_capped_cone_z(p: V3, z0: f64, z1: f64, r0: f64, r1: f64) -> f64 {
    let h = 0.5 * (z1 - z0).max(1e-6);
    let zc = 0.5 * (z0 + z1);
    let qx = p[0].hypot(p[1]);
    let qy = p[2] - zc;
    let k1x = r1;
    let k1y = h;
    let k2x = r1 - r0;
    let k2y = 2.0 * h;
    let cax = qx - qx.min(if qy < 0.0 { r0 } else { r1 });
    let cay = qy.abs() - h;
    let k2_dot = (k2x * k2x + k2y * k2y).max(1e-12);
    let t = (((k1x - qx) * k2x + (k1y - qy) * k2y) / k2_dot).clamp(0.0, 1.0);
    let cbx = qx - k1x + k2x * t;
    let cby = qy - k1y + k2y * t;
    let s = if cbx < 0.0 && cay < 0.0 { -1.0 } else { 1.0 };
    s * (cax * cax + cay * cay).min(cbx * cbx + cby * cby).sqrt()
}

// ---------------------------------------------------------------------------
// Positive-winding box UV assignment (self-contained inside sdf.rs)
// ---------------------------------------------------------------------------

fn assign_box_uvs(p: &mut Part) {
    p.uv.clear();
    p.uv.reserve(p.t.len());
    for tri in &p.t {
        let [a, b, c] = tri.map(|i| p.v[i as usize]);
        let n = cross(sub(b, a), sub(c, a));
        let k = (0..3)
            .max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))
            .unwrap_or(2);
        let (u_ax, v_ax) = ((k + 1) % 3, (k + 2) % 3);
        let sign = if n[k] >= 0.0 { 1.0 } else { -1.0 };
        p.uv.push([a, b, c].map(|q| [sign * q[u_ax] / UV_TILE_MM, q[v_ax] / UV_TILE_MM]));
    }
}

// ---------------------------------------------------------------------------
// 2-Level Narrow-Band Kuhn 6-Tetrahedra isosurface extractor
// ---------------------------------------------------------------------------

// 6 positive-volume tetrahedra tiling the unit cube along main diagonal (000 -> 111).
// Corner bit layout: ix | (iy << 1) | (iz << 2).
const KUHN_TETS: [[usize; 4]; 6] = [
    [0, 1, 3, 7], // 000, 100, 110, 111
    [0, 3, 2, 7], // 000, 110, 010, 111
    [0, 2, 6, 7], // 000, 010, 011, 111
    [0, 6, 4, 7], // 000, 011, 001, 111
    [0, 4, 5, 7], // 000, 001, 101, 111
    [0, 5, 1, 7], // 000, 101, 100, 111
];

const CORNER_OFFS: [[usize; 3]; 8] = [
    [0, 0, 0],
    [1, 0, 0],
    [0, 1, 0],
    [1, 1, 0],
    [0, 0, 1],
    [1, 0, 1],
    [0, 1, 1],
    [1, 1, 1],
];

/// Extract a closed, watertight, edge-manifold triangle mesh for the zero-isosurface `f(p) = 0`
/// inside `[lo, hi]` (automatically padded by `2.5 * cell_mm` on all 6 sides).
///
/// Uses a 2-level coarse-block narrow-band filter (`BLOCK = 4`) when the grid exceeds `75,000`
/// nodes, Kuhn 6-tetrahedra cube decomposition for guaranteed crack-free manifoldness, optional
/// tangential Laplacian smoothing (`smooth_steps`), and damped Newton projection (`project_steps`)
/// with automatic rollback if refinement creates any mesh fault or self-intersection.
#[allow(clippy::too_many_arguments)]
pub fn extract_sdf_mesh(
    name: &str,
    mat: Material,
    lo: V3,
    hi: V3,
    cell_mm: f64,
    project_steps: usize,
    smooth_steps: usize,
    f: &impl Fn(V3) -> f64,
) -> Result<Part, String> {
    if !cell_mm.is_finite() || cell_mm <= 0.0 {
        return Err(format!("extract_sdf_mesh {name}: cell_mm must be > 0, got {cell_mm}"));
    }
    let pad = 2.5 * cell_mm;
    let origin = [lo[0] - pad, lo[1] - pad, lo[2] - pad];
    let ext = [
        (hi[0] - lo[0] + 2.0 * pad).max(cell_mm * 2.0),
        (hi[1] - lo[1] + 2.0 * pad).max(cell_mm * 2.0),
        (hi[2] - lo[2] + 2.0 * pad).max(cell_mm * 2.0),
    ];
    let nx = (ext[0] / cell_mm).ceil() as usize;
    let ny = (ext[1] / cell_mm).ceil() as usize;
    let nz = (ext[2] / cell_mm).ceil() as usize;
    let sx = nx + 1;
    let sy = ny + 1;
    let sz = nz + 1;
    let n_nodes = sx * sy * sz;

    let gid = |ix: usize, iy: usize, iz: usize| -> usize { (iz * sy + iy) * sx + ix };
    let pos_of = |ix: usize, iy: usize, iz: usize| -> V3 {
        [
            origin[0] + ix as f64 * cell_mm,
            origin[1] + iy as f64 * cell_mm,
            origin[2] + iz as f64 * cell_mm,
        ]
    };
    let eval_node = |ix: usize, iy: usize, iz: usize| -> f64 {
        let v = f(pos_of(ix, iy, iz));
        // Guarantee the 6 outer grid faces are strictly positive so zero-isosurface never leaves open boundary holes.
        if ix == 0 || ix == nx || iy == 0 || iy == ny || iz == 0 || iz == nz {
            v.max(1e-3)
        } else {
            v
        }
    };

    // Grid values (evaluated lazily for large grids using a 2-level coarse block filter).
    let mut vals: Vec<f64> = Vec::new();
    let mut active_cells: Vec<(usize, usize, usize)> = Vec::new();

    if n_nodes <= 75_000 {
        vals.resize(n_nodes, 1.0);
        for iz in 0..sz {
            for iy in 0..sy {
                for ix in 0..sx {
                    vals[gid(ix, iy, iz)] = eval_node(ix, iy, iz);
                }
            }
        }
        // Only visit cubes whose 8 corners straddle 0.0
        for iz in 0..nz {
            for iy in 0..ny {
                for ix in 0..nx {
                    let mut has_in = false;
                    let mut has_out = false;
                    for &[dx, dy, dz] in &CORNER_OFFS {
                        let v = vals[gid(ix + dx, iy + dy, iz + dz)];
                        if v < 0.0 {
                            has_in = true;
                        } else {
                            has_out = true;
                        }
                    }
                    if has_in && has_out {
                        active_cells.push((ix, iy, iz));
                    }
                }
            }
        }
    } else {
        const BLOCK: usize = 4;
        let bnx = (nx + BLOCK - 1) / BLOCK;
        let bny = (ny + BLOCK - 1) / BLOCK;
        let bnz = (nz + BLOCK - 1) / BLOCK;
        let c_sx = bnx + 1;
        let c_sy = bny + 1;
        let c_sz = bnz + 1;
        let c_gid = |bx: usize, by: usize, bz: usize| (bz * c_sy + by) * c_sx + bx;

        // Evaluate coarse lattice vertices
        let mut c_vals = vec![0.0_f64; c_sx * c_sy * c_sz];
        for bz in 0..c_sz {
            let iz = (bz * BLOCK).min(nz);
            for by in 0..c_sy {
                let iy = (by * BLOCK).min(ny);
                for bx in 0..c_sx {
                    let ix = (bx * BLOCK).min(nx);
                    c_vals[c_gid(bx, by, bz)] = eval_node(ix, iy, iz);
                }
            }
        }

        let block_diag = (BLOCK as f64) * cell_mm * 3.0_f64.sqrt();
        let band = 2.5 * block_diag;
        vals.resize(n_nodes, f64::NAN);

        // Seed coarse values into fine array
        for bz in 0..c_sz {
            let iz = (bz * BLOCK).min(nz);
            for by in 0..c_sy {
                let iy = (by * BLOCK).min(ny);
                for bx in 0..c_sx {
                    let ix = (bx * BLOCK).min(nx);
                    vals[gid(ix, iy, iz)] = c_vals[c_gid(bx, by, bz)];
                }
            }
        }

        for bz in 0..bnz {
            let z0 = bz * BLOCK;
            let z1 = (z0 + BLOCK).min(nz);
            for by in 0..bny {
                let y0 = by * BLOCK;
                let y1 = (y0 + BLOCK).min(ny);
                for bx in 0..bnx {
                    let x0 = bx * BLOCK;
                    let x1 = (x0 + BLOCK).min(nx);
                    let mut cmin = f64::INFINITY;
                    let mut cmax = f64::NEG_INFINITY;
                    for &[dx, dy, dz] in &CORNER_OFFS {
                        let cv = c_vals[c_gid(bx + dx, by + dy, bz + dz)];
                        cmin = cmin.min(cv);
                        cmax = cmax.max(cv);
                    }
                    if cmin > band || cmax < -band {
                        continue;
                    }
                    // Active block: populate fine nodes inside this block
                    for iz in z0..=z1 {
                        for iy in y0..=y1 {
                            for ix in x0..=x1 {
                                let id = gid(ix, iy, iz);
                                if vals[id].is_nan() {
                                    vals[id] = eval_node(ix, iy, iz);
                                }
                            }
                        }
                    }
                    for iz in z0..z1 {
                        for iy in y0..y1 {
                            for ix in x0..x1 {
                                let mut has_in = false;
                                let mut has_out = false;
                                for &[dx, dy, dz] in &CORNER_OFFS {
                                    let v = vals[gid(ix + dx, iy + dy, iz + dz)];
                                    if v < 0.0 {
                                        has_in = true;
                                    } else {
                                        has_out = true;
                                    }
                                }
                                if has_in && has_out {
                                    active_cells.push((ix, iy, iz));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if active_cells.is_empty() {
        return Err(format!("extract_sdf_mesh {name}: SDF has no surface crossings in bounds"));
    }

    // Extract triangles across active Kuhn tetrahedra with a shared grid-edge vertex cache
    let mut verts: Vec<V3> = Vec::new();
    let mut tris: Vec<[u32; 3]> = Vec::new();
    let mut edge_cache: HashMap<(u64, u64), u32> = HashMap::new();

    let edge_vert = |verts: &mut Vec<V3>,
                     edge_cache: &mut HashMap<(u64, u64), u32>,
                     ga: usize,
                     gb: usize,
                     pa: V3,
                     pb: V3,
                     fa: f64,
                     fb: f64|
     -> u32 {
        let key = if ga < gb { (ga as u64, gb as u64) } else { (gb as u64, ga as u64) };
        if let Some(&vid) = edge_cache.get(&key) {
            return vid;
        }
        let denom = fb - fa;
        let t = if denom.abs() > 1e-12 {
            (-fa / denom).clamp(0.02, 0.98)
        } else {
            0.5
        };
        let p = [
            pa[0] + (pb[0] - pa[0]) * t,
            pa[1] + (pb[1] - pa[1]) * t,
            pa[2] + (pb[2] - pa[2]) * t,
        ];
        let vid = verts.len() as u32;
        verts.push(p);
        edge_cache.insert(key, vid);
        vid
    };

    let push_oriented = |tris: &mut Vec<[u32; 3]>, verts: &[V3], a: u32, b: u32, c: u32, out_dir: V3| {
        if a == b || b == c || c == a {
            return;
        }
        let pa = verts[a as usize];
        let pb = verts[b as usize];
        let pc = verts[c as usize];
        let n = cross(sub(pb, pa), sub(pc, pa));
        if dot(n, out_dir) >= 0.0 {
            tris.push([a, b, c]);
        } else {
            tris.push([a, c, b]);
        }
    };

    for (ix, iy, iz) in active_cells {
        let mut c_gid = [0usize; 8];
        let mut c_pos = [[0.0; 3]; 8];
        let mut c_val = [0.0; 8];
        for (k, &[dx, dy, dz]) in CORNER_OFFS.iter().enumerate() {
            let g = gid(ix + dx, iy + dy, iz + dz);
            c_gid[k] = g;
            c_pos[k] = pos_of(ix + dx, iy + dy, iz + dz);
            // Guarantee outer boundary is positive even if a coarse block missed a grazing corner
            let v = vals[g];
            c_val[k] = if v.is_nan() { 1.0 } else { v };
        }

        for tet in &KUHN_TETS {
            let mut inside = [0usize; 4];
            let mut outside = [0usize; 4];
            let mut ni = 0usize;
            let mut no = 0usize;
            for &ci in tet {
                if c_val[ci] < 0.0 {
                    inside[ni] = ci;
                    ni += 1;
                } else {
                    outside[no] = ci;
                    no += 1;
                }
            }
            if ni == 0 || ni == 4 {
                continue;
            }
            let mut avg_in = [0.0; 3];
            for &ci in &inside[..ni] {
                avg_in = add(avg_in, c_pos[ci]);
            }
            avg_in = mul(avg_in, 1.0 / ni as f64);
            let mut avg_out = [0.0; 3];
            for &co in &outside[..no] {
                avg_out = add(avg_out, c_pos[co]);
            }
            avg_out = mul(avg_out, 1.0 / no as f64);
            let out_dir = sub(avg_out, avg_in);

            match (ni, no) {
                (1, 3) => {
                    let i0 = inside[0];
                    let v0 = edge_vert(&mut verts, &mut edge_cache, c_gid[i0], c_gid[outside[0]], c_pos[i0], c_pos[outside[0]], c_val[i0], c_val[outside[0]]);
                    let v1 = edge_vert(&mut verts, &mut edge_cache, c_gid[i0], c_gid[outside[1]], c_pos[i0], c_pos[outside[1]], c_val[i0], c_val[outside[1]]);
                    let v2 = edge_vert(&mut verts, &mut edge_cache, c_gid[i0], c_gid[outside[2]], c_pos[i0], c_pos[outside[2]], c_val[i0], c_val[outside[2]]);
                    push_oriented(&mut tris, &verts, v0, v1, v2, out_dir);
                }
                (3, 1) => {
                    let o0 = outside[0];
                    let v0 = edge_vert(&mut verts, &mut edge_cache, c_gid[o0], c_gid[inside[0]], c_pos[o0], c_pos[inside[0]], c_val[o0], c_val[inside[0]]);
                    let v1 = edge_vert(&mut verts, &mut edge_cache, c_gid[o0], c_gid[inside[1]], c_pos[o0], c_pos[inside[1]], c_val[o0], c_val[inside[1]]);
                    let v2 = edge_vert(&mut verts, &mut edge_cache, c_gid[o0], c_gid[inside[2]], c_pos[o0], c_pos[inside[2]], c_val[o0], c_val[inside[2]]);
                    push_oriented(&mut tris, &verts, v0, v1, v2, out_dir);
                }
                (2, 2) => {
                    let (i0, i1) = (inside[0], inside[1]);
                    let (o0, o1) = (outside[0], outside[1]);
                    // Quad vertices in cyclic order: (i0,o0) -> (i0,o1) -> (i1,o1) -> (i1,o0)
                    let v00 = edge_vert(&mut verts, &mut edge_cache, c_gid[i0], c_gid[o0], c_pos[i0], c_pos[o0], c_val[i0], c_val[o0]);
                    let v01 = edge_vert(&mut verts, &mut edge_cache, c_gid[i0], c_gid[o1], c_pos[i0], c_pos[o1], c_val[i0], c_val[o1]);
                    let v11 = edge_vert(&mut verts, &mut edge_cache, c_gid[i1], c_gid[o1], c_pos[i1], c_pos[o1], c_val[i1], c_val[o1]);
                    let v10 = edge_vert(&mut verts, &mut edge_cache, c_gid[i1], c_gid[o0], c_pos[i1], c_pos[o0], c_val[i1], c_val[o0]);
                    let d0 = len(sub(verts[v00 as usize], verts[v11 as usize]));
                    let d1 = len(sub(verts[v01 as usize], verts[v10 as usize]));
                    if d0 <= d1 {
                        push_oriented(&mut tris, &verts, v00, v01, v11, out_dir);
                        push_oriented(&mut tris, &verts, v00, v11, v10, out_dir);
                    } else {
                        push_oriented(&mut tris, &verts, v00, v01, v10, out_dir);
                        push_oriented(&mut tris, &verts, v01, v11, v10, out_dir);
                    }
                }
                _ => {}
            }
        }
    }

    if tris.len() < 4 {
        return Err(format!("extract_sdf_mesh {name}: degenerate extraction ({} tris)", tris.len()));
    }

    // Build initial clean part and drop tiny disconnected noise speckles (< 1% of largest component)
    let mut base_part = Part::from_tris(name, mat, verts, tris).outward();
    let comps = base_part.connected_components();
    if comps.len() > 1 {
        let max_vol = comps.iter().map(|c| c.volume().max(0.0)).fold(0.0_f64, f64::max);
        let min_keep = max_vol * 0.01;
        let kept: Vec<Part> = comps.into_iter().filter(|c| c.volume().max(0.0) >= min_keep).collect();
        if kept.len() == 1 {
            base_part = kept.into_iter().next().unwrap();
            base_part.name = name.into();
        } else if kept.len() > 1 {
            let mut merged_v = Vec::new();
            let mut merged_t = Vec::new();
            for c in kept {
                let off = merged_v.len() as u32;
                merged_v.extend(c.v);
                for [a, b, c_i] in c.t {
                    merged_t.push([a + off, b + off, c_i + off]);
                }
            }
            base_part = Part::from_tris(name, mat, merged_v, merged_t).outward();
        }
    }
    assign_box_uvs(&mut base_part);

    // Optional crease-preserving tangential Laplacian smoothing + damped Newton projection onto f(p) = 0
    if smooth_steps > 0 || project_steps > 0 {
        let smoothed_verts = if smooth_steps > 0 {
            tangential_smooth(&base_part.v, &base_part.t, smooth_steps, 0.16)
        } else {
            base_part.v.clone()
        };
        let mut refined_verts = smoothed_verts.clone();
        if project_steps > 0 {
            newton_project(&mut refined_verts, cell_mm, project_steps, f);
        }

        let make_cand = |vs: Vec<V3>| -> Part {
            let mut p = Part::from_tris(name, mat, vs, base_part.t.clone()).outward();
            assign_box_uvs(&mut p);
            p
        };

        let cand_full = make_cand(refined_verts);
        if cand_full.faults().is_empty()
            && crate::verify::check_self_intersections(std::slice::from_ref(&cand_full)).same_mesh_crossings == 0
        {
            base_part = cand_full;
        } else if smooth_steps > 0 {
            let cand_smooth = make_cand(smoothed_verts);
            if cand_smooth.faults().is_empty()
                && crate::verify::check_self_intersections(std::slice::from_ref(&cand_smooth)).same_mesh_crossings == 0
            {
                base_part = cand_smooth;
            }
        }
    }

    let faults = base_part.faults();
    if !faults.is_empty() {
        return Err(format!("extract_sdf_mesh {name}: {}", faults.join("; ")));
    }
    Ok(base_part)
}

fn tangential_smooth(orig: &[V3], tris: &[[u32; 3]], steps: usize, weight: f64) -> Vec<V3> {
    // Lock vertices lying on sharp geological creases (~28 deg or sharper: dot < 0.88).
    const CREASE_COS: f64 = 0.88;
    let n = orig.len();
    let mut nbrs: Vec<Vec<u32>> = vec![Vec::new(); n];
    for &[a, b, c] in tris {
        nbrs[a as usize].push(b);
        nbrs[a as usize].push(c);
        nbrs[b as usize].push(a);
        nbrs[b as usize].push(c);
        nbrs[c as usize].push(a);
        nbrs[c as usize].push(b);
    }
    for list in &mut nbrs {
        list.sort_unstable();
        list.dedup();
    }
    let mut cur = orig.to_vec();
    let mut next = cur.clone();
    let mut nrms = vec![[0.0; 3]; n];
    let mut inc_nrms: Vec<Vec<V3>> = vec![Vec::new(); n];
    let mut locked = vec![false; n];
    for _ in 0..steps {
        for vn in &mut nrms {
            *vn = [0.0; 3];
        }
        for list in &mut inc_nrms {
            list.clear();
        }
        for &[a, b, c] in tris {
            let fn_w = cross(sub(cur[b as usize], cur[a as usize]), sub(cur[c as usize], cur[a as usize]));
            let fl = len(fn_w);
            if fl > 1e-12 {
                let fn_u = mul(fn_w, 1.0 / fl);
                inc_nrms[a as usize].push(fn_u);
                inc_nrms[b as usize].push(fn_u);
                inc_nrms[c as usize].push(fn_u);
            }
            nrms[a as usize] = add(nrms[a as usize], fn_w);
            nrms[b as usize] = add(nrms[b as usize], fn_w);
            nrms[c as usize] = add(nrms[c as usize], fn_w);
        }
        for i in 0..n {
            let nl = len(nrms[i]);
            if nl <= 1e-12 || inc_nrms[i].len() < 2 {
                locked[i] = true;
                continue;
            }
            let vn = mul(nrms[i], 1.0 / nl);
            let mut min_dot = 1.0_f64;
            for &fn_u in &inc_nrms[i] {
                min_dot = min_dot.min(dot(fn_u, vn));
            }
            locked[i] = min_dot < CREASE_COS;
        }
        for i in 0..n {
            if locked[i] || nbrs[i].is_empty() {
                next[i] = cur[i];
                continue;
            }
            let mut avg = [0.0; 3];
            for &j in &nbrs[i] {
                avg = add(avg, cur[j as usize]);
            }
            avg = mul(avg, 1.0 / nbrs[i].len() as f64);
            let lap = sub(avg, cur[i]);
            let nl = len(nrms[i]);
            let disp = if nl > 1e-12 {
                let vn = mul(nrms[i], 1.0 / nl);
                sub(lap, mul(vn, dot(lap, vn)))
            } else {
                lap
            };
            next[i] = add(cur[i], mul(disp, weight));
        }
        std::mem::swap(&mut cur, &mut next);
    }
    cur
}

fn newton_project(verts: &mut [V3], cell_mm: f64, steps: usize, f: &impl Fn(V3) -> f64) {
    let eps = (0.15 * cell_mm).max(0.5);
    let max_step = 0.26 * cell_mm;
    for _ in 0..steps {
        for p in verts.iter_mut() {
            let d = f(*p);
            if d.abs() < 0.05 {
                continue;
            }
            let gx = f([p[0] + eps, p[1], p[2]]) - f([p[0] - eps, p[1], p[2]]);
            let gy = f([p[0], p[1] + eps, p[2]]) - f([p[0], p[1] - eps, p[2]]);
            let gz = f([p[0], p[1], p[2] + eps]) - f([p[0], p[1], p[2] - eps]);
            let inv_2e = 0.5 / eps;
            let grad = [gx * inv_2e, gy * inv_2e, gz * inv_2e];
            let gl2 = dot(grad, grad);
            if gl2 < 1e-8 {
                continue;
            }
            let step_len = (d / gl2.sqrt()).clamp(-max_step, max_step);
            let dir = mul(grad, 1.0 / gl2.sqrt());
            *p = sub(*p, mul(dir, step_len));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn sdf_sphere_and_box_volume_watertight_zero_crossings() {
        let r = 100.0;
        let sphere = extract_sdf_mesh(
            "sphere",
            crate::FITTING,
            [-r, -r, -r],
            [r, r, r],
            12.0,
            2,
            2,
            &|p| len(p) - r,
        )
        .unwrap();
        assert!(sphere.faults().is_empty(), "{:?}", sphere.faults());
        let expected_s = 4.0 / 3.0 * PI * r * r * r;
        let err_s = (sphere.volume() - expected_s).abs() / expected_s;
        assert!(err_s < 0.05, "sphere vol err = {err_s:.4}");
        let sr = crate::verify::check_self_intersections(std::slice::from_ref(&sphere));
        assert_eq!(sr.same_mesh_crossings, 0);

        let b = extract_sdf_mesh(
            "box",
            crate::FITTING,
            [-80.0, -60.0, -40.0],
            [80.0, 60.0, 40.0],
            10.0,
            2,
            1,
            &|p| sd_round_box(p, [80.0, 60.0, 40.0], 8.0),
        )
        .unwrap();
        assert!(b.faults().is_empty(), "{:?}", b.faults());
        let sr_b = crate::verify::check_self_intersections(std::slice::from_ref(&b));
        assert_eq!(sr_b.same_mesh_crossings, 0);
    }

    #[test]
    fn sdf_narrow_band_smooth_union_is_single_manifold() {
        // Large enough grid to trigger 2-level coarse block filter (>75k nodes)
        let lo = [-160.0, -100.0, -100.0];
        let hi = [160.0, 100.0, 100.0];
        let m = extract_sdf_mesh(
            "blob_union",
            crate::FITTING,
            lo,
            hi,
            6.5,
            2,
            2,
            &|p| {
                let d0 = len(sub(p, [-70.0, 0.0, 0.0])) - 70.0;
                let d1 = len(sub(p, [70.0, 0.0, 0.0])) - 70.0;
                smin(d0, d1, 35.0)
            },
        )
        .unwrap();
        assert!(m.faults().is_empty(), "{:?}", m.faults());
        assert_eq!(m.connected_components().len(), 1);
        let sr = crate::verify::check_self_intersections(std::slice::from_ref(&m));
        assert_eq!(sr.same_mesh_crossings, 0);
    }

    #[test]
    fn sdf_sharp_step_preserves_crease_edges() {
        let m = extract_sdf_mesh(
            "step_block",
            crate::FITTING,
            [-120.0, -80.0, -10.0],
            [120.0, 80.0, 140.0],
            10.0,
            2,
            2,
            &|p| {
                let lower = sd_box([p[0], p[1], p[2] - 35.0], [100.0, 60.0, 35.0]);
                let upper = sd_box([p[0] + 25.0, p[1], p[2] - 95.0], [70.0, 50.0, 30.0]);
                lower.min(upper)
            },
        )
        .unwrap();
        assert!(m.faults().is_empty(), "{:?}", m.faults());
        let sr = crate::verify::check_self_intersections(std::slice::from_ref(&m));
        assert_eq!(sr.same_mesh_crossings, 0);
        // Verify sharp ~90 deg edges survived (adjacent face normals with dot < 0.35 exist)
        let mut edge_nrm: HashMap<(u32, u32), V3> = HashMap::new();
        let mut sharp_edges = 0usize;
        for &[a, b, c] in &m.t {
            let fn_w = cross(sub(m.v[b as usize], m.v[a as usize]), sub(m.v[c as usize], m.v[a as usize]));
            let fl = len(fn_w);
            if fl <= 1e-12 {
                continue;
            }
            let fn_u = mul(fn_w, 1.0 / fl);
            for (u, v) in [(a, b), (b, c), (c, a)] {
                if let Some(&other) = edge_nrm.get(&(v, u)) {
                    if dot(fn_u, other) < 0.35 {
                        sharp_edges += 1;
                    }
                } else {
                    edge_nrm.insert((u, v), fn_u);
                }
            }
        }
        assert!(sharp_edges >= 20, "expected crisp step crease edges, got {sharp_edges}");
    }
}
