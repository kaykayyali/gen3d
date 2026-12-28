"""Seamless physical-scale tiling micro-detail PBR generator and GLB injector (kaykayyali/gen3d#20).

Decouples the unique macro AO/curvature/wear atlas (`TEXCOORD_0`) from repeatable toroidal micro-detail normal and
roughness-delta maps (`TEXCOORD_1` in metric metres, `KHR_texture_transform`). Generates deterministic 512x512 tiles
in pure NumPy + Pillow (~10-30 ms/tile) so every material meets Nyquist feature density at a 2048 macro atlas size.
"""
import array, hashlib, io, json, math
from pathlib import Path
import numpy as np
from PIL import Image

TILEABLE_PATTERNS = frozenset({"weave", "brushed", "noise", "woodGrain", "cells", "stripes", "grunge", "clouds", "smudges", "hammered"})
DEFAULT_TILE_PX = 512


def _seed_from(pattern, feature_mm, seed=1337):
    h = hashlib.sha256(f"{pattern}:{feature_mm:.4f}:{seed}".encode("utf-8")).digest()
    return int.from_bytes(h[:4], "little")


def _fft_periodic_noise(n, rng, power=1.5, aniso=(1.0, 1.0), min_freq=1.0, max_freq=None):
    """Exact toroidally seamless 2D noise via shaped FFT spectrum."""
    fy = np.fft.fftfreq(n)[:, None] * n * aniso[0]
    fx = np.fft.fftfreq(n)[None, :] * n * aniso[1]
    r = np.sqrt(fx * fx + fy * fy)
    mask = r >= min_freq
    if max_freq is not None:
        mask &= r <= max_freq
    amp = np.zeros((n, n), dtype=np.float64)
    amp[mask] = 1.0 / np.maximum(r[mask], 1.0) ** power
    phase = rng.uniform(0.0, 2.0 * math.pi, (n, n))
    spec = amp * (np.cos(phase) + 1j * np.sin(phase))
    field = np.fft.ifft2(spec).real
    field -= field.mean()
    std = float(field.std())
    return field / std if std > 1e-12 else field


def _periodic_cells(n, rng, count=24):
    """Exact toroidally seamless Voronoi cellular heightfield (`F2 - F1` ridges)."""
    pts = rng.uniform(0.0, 1.0, (count, 2))
    ys = (np.arange(n) + 0.5) / n
    xs = (np.arange(n) + 0.5) / n
    gy, gx = np.meshgrid(ys, xs, indexing="ij")
    d1 = np.full((n, n), 1e9, dtype=np.float64)
    d2 = np.full((n, n), 1e9, dtype=np.float64)
    for py, px in pts:
        dy = np.abs(gy - py)
        dy = np.minimum(dy, 1.0 - dy)
        dx = np.abs(gx - px)
        dx = np.minimum(dx, 1.0 - dx)
        d = np.sqrt(dx * dx + dy * dy)
        swap = d < d1
        d2 = np.where(swap, d1, np.minimum(d2, d))
        d1 = np.where(swap, d, d1)
    h = d2 - d1
    h = (h - h.min()) / max(float(h.max() - h.min()), 1e-9)
    return h * 2.0 - 1.0


def heightfield(pattern, tile_px=DEFAULT_TILE_PX, cycles=8, seed=1337):
    """Generate a deterministic, exact-periodic heightfield in `[-1, 1]` of shape `(tile_px, tile_px)`."""
    n = int(tile_px)
    rng = np.random.default_rng(_seed_from(pattern, float(cycles), seed))
    t = np.linspace(0.0, 2.0 * math.pi, n, endpoint=False)
    yy, xx = np.meshgrid(t, t, indexing="ij")

    if pattern == "weave":
        c = max(4, int(cycles))
        # Orthogonal plain-weave warp/weft interlacing + subtle yarn twist micro-harmonic.
        warp_h = np.clip(np.cos(c * xx), 0.0, 1.0) ** 0.65 * (0.65 + 0.35 * np.sin(0.5 * c * yy))
        weft_h = np.clip(np.cos(c * yy), 0.0, 1.0) ** 0.65 * (0.65 + 0.35 * np.sin(0.5 * c * xx))
        # Alternate dominant strand per cell cleanly with smooth periodic transition.
        chk = 0.5 + 0.5 * np.sin(0.5 * c * xx) * np.sin(0.5 * c * yy)
        h = chk * warp_h + (1.0 - chk) * weft_h
        twist = 0.08 * np.sin(c * 4 * xx + 2.0 * yy) + 0.08 * np.sin(c * 4 * yy + 2.0 * xx)
        micro = 0.05 * _fft_periodic_noise(n, rng, power=1.1, min_freq=c * 1.5, max_freq=n * 0.4)
        out = (h - h.mean()) / max(float(h.std()), 1e-6) * 0.65 + twist + micro
    elif pattern == "brushed":
        # Strong directional micro-grooves along X with smooth longitudinal variation.
        fine = _fft_periodic_noise(n, rng, power=0.9, aniso=(0.12, 3.0), min_freq=2.0, max_freq=n * 0.45)
        mid = _fft_periodic_noise(n, rng, power=1.3, aniso=(0.25, 2.0), min_freq=1.0, max_freq=n * 0.25)
        out = 0.72 * fine + 0.28 * mid
    elif pattern == "woodGrain":
        warp = 0.55 * _fft_periodic_noise(n, rng, power=2.2, aniso=(0.6, 1.8), min_freq=1.0, max_freq=12.0)
        c = max(4, int(cycles))
        rings = np.sin(c * xx + 2.6 * warp)
        fibers = 0.25 * _fft_periodic_noise(n, rng, power=1.0, aniso=(0.2, 2.5), min_freq=3.0, max_freq=n * 0.38)
        out = 0.78 * rings + fibers
    elif pattern == "cells":
        c = _periodic_cells(n, rng, count=max(12, min(48, int(cycles) * 3)))
        fine = 0.2 * _fft_periodic_noise(n, rng, power=1.3, min_freq=4.0, max_freq=n * 0.35)
        out = 0.85 * c + fine
    elif pattern == "stripes":
        c = max(4, int(cycles))
        ribs = np.sin(c * xx) + 0.18 * np.sin(2 * c * xx)
        micro = 0.12 * _fft_periodic_noise(n, rng, power=1.4, min_freq=2.0, max_freq=n * 0.35)
        out = 0.88 * ribs + micro
    elif pattern in ("hammered", "clouds", "smudges", "grunge"):
        lo = _fft_periodic_noise(n, rng, power=2.0, min_freq=1.0, max_freq=max(8.0, n * 0.12))
        hi = _fft_periodic_noise(n, rng, power=1.2, min_freq=max(4.0, n * 0.08), max_freq=n * 0.35)
        out = 0.6 * lo + 0.4 * hi
    else:  # "noise" default: multi-octave powder-coat / plastic / concrete / cast-iron micro-grain
        lo = _fft_periodic_noise(n, rng, power=1.7, min_freq=2.0, max_freq=n * 0.12)
        hi = _fft_periodic_noise(n, rng, power=1.1, min_freq=n * 0.10, max_freq=n * 0.42)
        out = 0.45 * lo + 0.55 * hi

    mx = max(float(np.abs(out).max()), 1e-6)
    return np.clip(out / mx, -1.0, 1.0)


def normal_and_roughness_pngs(pattern, tile_px=DEFAULT_TILE_PX, cycles=8, slope_scale=1.6, seed=1337):
    """Return `(normal_png_bytes, roughness_delta_png_bytes)` for a seamless periodic tile."""
    h = heightfield(pattern, tile_px=tile_px, cycles=cycles, seed=seed)
    # Periodic central differences (toroidal wrap).
    dx = (np.roll(h, -1, axis=1) - np.roll(h, 1, axis=1)) * 0.5 * slope_scale
    dy = (np.roll(h, -1, axis=0) - np.roll(h, 1, axis=0)) * 0.5 * slope_scale
    # OpenGL +Y tangent-space normal convention (row 0 = top -> +V points up -> negate dy).
    nx = -dx
    ny = dy
    nz = np.ones_like(h)
    inv_len = 1.0 / np.sqrt(nx * nx + ny * ny + nz * nz)
    nrgb = np.stack([(nx * inv_len * 0.5 + 0.5), (ny * inv_len * 0.5 + 0.5), (nz * inv_len * 0.5 + 0.5)], axis=2)
    nimg = Image.fromarray(np.clip(np.round(nrgb * 255.0), 0, 255).astype(np.uint8), mode="RGB")

    # Roughness delta map centered at 128 (= 0.0). Grooves/crevices get slightly rougher.
    rd = np.clip(np.round((0.5 - 0.35 * h) * 255.0), 0, 255).astype(np.uint8)
    rimg = Image.fromarray(np.stack([rd, rd, rd], axis=2), mode="RGB")

    nb, rb = io.BytesIO(), io.BytesIO()
    nimg.save(nb, format="PNG")
    rimg.save(rb, format="PNG")
    return nb.getvalue(), rb.getvalue()


def _smallest_feature(f):
    cand = []
    if f.get("detail_scale_mm"):
        cand.append((float(f["detail_scale_mm"]), (f.get("bump") or {}).get("pattern") or "noise"))
    b = f.get("bump")
    if isinstance(b, dict) and b.get("mm"):
        cand.append((float(b["mm"]), b.get("pattern", "noise")))
    for p in f.get("vary") or []:
        if isinstance(p, dict) and p.get("mm"):
            cand.append((float(p["mm"]), p.get("pattern", "noise")))
    if not cand:
        return None, None
    return min(cand, key=lambda t: t[0])


def plan_micro_detail(finishes_map, per_mm, size, tile_px=DEFAULT_TILE_PX, macro_density=0.5):
    """Build per-material tiling micro-detail plan for every material whose macro UV falls below Nyquist."""
    plan = {}
    for m, d in per_mm.items():
        macro = size * d
        f = finishes_map.get(m, {})
        sm_mm, pat = _smallest_feature(f)
        if sm_mm is not None and sm_mm > 0:
            nyquist = (4.0 if pat in ("weave", "stripes", "cells") else 2.0) / sm_mm
            req = max(macro_density, nyquist)
        else:
            req = macro_density
        if macro >= req:
            continue
        pat = pat if pat in TILEABLE_PATTERNS else "noise"
        # Ensure tile_px / tile_mm >= 1.25 * req AND preserve exact physical cycle scale (<= 32 cycles/tile).
        max_tile = min(250.0, sm_mm * 32.0) if (sm_mm is not None and sm_mm > 0) else 250.0
        tile_mm = round(min(tile_px / (req * 1.25), max(8.0, max_tile)), 2)
        tile_mm = max(tile_mm, 8.0)
        eff_tpm = round(tile_px / tile_mm, 2)
        if sm_mm is not None and sm_mm > 0:
            cycles = max(4, min(32, int(round(tile_mm / max(sm_mm, 0.5)))))
        else:
            cycles = 8
        bump = f.get("bump") if isinstance(f.get("bump"), dict) else {}
        amt = float(bump.get("amount", 0.25))
        strength = round(max(0.18, min(1.0, 0.35 + amt * 0.85)), 3)
        rough_delta = round(0.06 if (f.get("class") or "").lower() == "textile" else 0.10, 3)
        plan[m] = {
            "pattern": pat,
            "feature_mm": round(sm_mm, 3) if sm_mm is not None else None,
            "tile_mm": tile_mm,
            "tile_px": int(tile_px),
            "texels_per_mm": eff_tpm,
            "cycles": cycles,
            "strength": strength,
            "rough_delta": rough_delta,
            "repeat": round(1000.0 / tile_mm, 4),
            "texCoord": 1,
        }
    return plan


def _metric_box_uv(pts_world, nrm_hint=None):
    """Box-projected UV in metres (1.0 UV = 1.0 m) on the dominant normal axis of a triangle."""
    a, b, c = pts_world
    e1 = (b[0] - a[0], b[1] - a[1], b[2] - a[2])
    e2 = (c[0] - a[0], c[1] - a[1], c[2] - a[2])
    nx = e1[1] * e2[2] - e1[2] * e2[1]
    ny = e1[2] * e2[0] - e1[0] * e2[2]
    nz = e1[0] * e2[1] - e1[1] * e2[0]
    if abs(nx) + abs(ny) + abs(nz) < 1e-18 and nrm_hint is not None:
        nx, ny, nz = nrm_hint
    ax, ay, az = abs(nx), abs(ny), abs(nz)
    if ax >= ay and ax >= az:
        return tuple((p[2], p[1]) for p in pts_world), 0
    if ay >= az:
        return tuple((p[0], p[2]) for p in pts_world), 1
    return tuple((p[0], p[1]) for p in pts_world), 2


def inject_micro_detail(glb_path, plan, glb_mod):
    """Inject `TEXCOORD_1` metric UVs, embedded periodic normal/roughness PNGs, and `extras.micro_detail` into `glb_path`."""
    if not plan:
        return 0
    j, b = glb_mod.read(glb_path)
    buf = bytearray(b)
    while len(buf) % 4:
        buf.append(0)

    def push_view(data, target=None):
        off = len(buf)
        buf.extend(data)
        while len(buf) % 4:
            buf.append(0)
        v = {"buffer": 0, "byteOffset": off, "byteLength": len(data)}
        if target is not None:
            v["target"] = target
        j.setdefault("bufferViews", []).append(v)
        return len(j["bufferViews"]) - 1

    def push_acc(data, comp, typ, count, mn=None, mx=None, target=34962):
        bv = push_view(data, target=target)
        a = {"bufferView": bv, "componentType": comp, "count": count, "type": typ}
        if mn is not None:
            a["min"], a["max"] = mn, mx
        j.setdefault("accessors", []).append(a)
        return len(j["accessors"]) - 1

    # Ensure a REPEAT sampler with linear mipmap filtering exists.
    samplers = j.setdefault("samplers", [])
    rep_sampler = next(
        (i for i, s in enumerate(samplers) if s.get("wrapS", 10497) == 10497 and s.get("wrapT", 10497) == 10497),
        None,
    )
    if rep_sampler is None:
        samplers.append({"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497})
        rep_sampler = len(samplers) - 1

    images = j.setdefault("images", [])
    textures = j.setdefault("textures", [])
    tile_tex_cache = {}
    upgraded_mats = set()

    def get_pair_textures(spec):
        tkey = (spec["pattern"], spec["tile_px"], spec["cycles"], spec["strength"])
        if tkey in tile_tex_cache:
            return tile_tex_cache[tkey]
        n_png, r_png = normal_and_roughness_pngs(
            spec["pattern"], tile_px=spec["tile_px"], cycles=spec["cycles"],
            slope_scale=0.9 + 1.4 * spec["strength"],
        )
        nv = push_view(n_png)
        images.append({"bufferView": nv, "mimeType": "image/png", "name": f"micro_{spec['pattern']}_n"})
        ni = len(images) - 1
        textures.append({"sampler": rep_sampler, "source": ni})
        nt = len(textures) - 1

        rv = push_view(r_png)
        images.append({"bufferView": rv, "mimeType": "image/png", "name": f"micro_{spec['pattern']}_r"})
        ri = len(images) - 1
        textures.append({"sampler": rep_sampler, "source": ri})
        rt = len(textures) - 1

        tile_tex_cache[tkey] = (nt, rt)
        return nt, rt

    # Add TEXCOORD_1 box-projected metric UVs per primitive whose material is in `plan`.
    # Clone/rebuild only primitives that gain TEXCOORD_1 (skip if TEXCOORD_1 already exists).
    w = glb_mod.world(j)
    node_for_mesh = {}
    for ni, nd in enumerate(j.get("nodes", [])):
        if "mesh" in nd:
            node_for_mesh.setdefault(nd["mesh"], ni)

    mats = j.get("materials", [])
    for mi, mesh in enumerate(j.get("meshes", [])):
        ni = node_for_mesh.get(mi)
        m = w[ni] if ni is not None else [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]
        for p in mesh.get("primitives", []):
            mat_idx = p.get("material")
            if mat_idx is None or mat_idx >= len(mats):
                continue
            mat_name = mats[mat_idx]["name"]
            if mat_name not in plan:
                continue
            upgraded_mats.add(mat_idx)
            if "TEXCOORD_1" in p.get("attributes", {}) or "indices" not in p:
                continue
            attrs = p["attributes"]
            P = glb_mod.get(j, b, attrs["POSITION"])
            I = glb_mod.get(j, b, p["indices"])
            extra_names = [k for k in attrs if k != "POSITION"]
            extra_vals = {k: glb_mod.get(j, b, attrs[k]) for k in extra_names}
            extra_types = {k: j["accessors"][attrs[k]]["type"] for k in extra_names}
            W = [tuple(sum(m[r][c] * v[c] for c in range(3)) + m[r][3] for r in range(3)) for v in P]

            verts = []
            new_idx = []
            seen = {}
            for t in range(0, len(I), 3):
                ia, ib, ic = I[t], I[t + 1], I[t + 2]
                uvs, axis_id = _metric_box_uv((W[ia], W[ib], W[ic]))
                for k, vi in enumerate((ia, ib, ic)):
                    vk = (vi, axis_id)
                    if vk not in seen:
                        seen[vk] = len(verts)
                        verts.append((vi, uvs[k]))
                    new_idx.append(seen[vk])

            pos_flat = array.array("f", [x for vi, _ in verts for x in P[vi]])
            uv1_flat = array.array("f", [x for _, uv in verts for x in uv])
            ind_flat = array.array("I", new_idx)
            mn = [min(P[vi][k] for vi, _ in verts) for k in range(3)]
            mx = [max(P[vi][k] for vi, _ in verts) for k in range(3)]
            new_attrs = {
                "POSITION": push_acc(pos_flat.tobytes(), 5126, "VEC3", len(verts), mn, mx),
                "TEXCOORD_1": push_acc(uv1_flat.tobytes(), 5126, "VEC2", len(verts)),
            }
            for k in extra_names:
                vals = extra_vals[k]
                typ = extra_types[k]
                flat = array.array("f", [
                    x for vi, _ in verts for x in (vals[vi] if isinstance(vals[vi], (tuple, list)) else (vals[vi],))
                ])
                new_attrs[k] = push_acc(flat.tobytes(), 5126, typ, len(verts))
            p["attributes"] = new_attrs
            p["indices"] = push_acc(ind_flat.tobytes(), 5125, "SCALAR", len(new_idx), target=34963)

    if not upgraded_mats:
        return 0

    for mat_idx in sorted(upgraded_mats):
        mat = mats[mat_idx]
        spec = plan[mat["name"]]
        nt, rt = get_pair_textures(spec)
        rep = spec["repeat"]
        mat.setdefault("extras", {})["micro_detail"] = {
            **spec,
            "normalTexture": {
                "index": nt,
                "texCoord": 1,
                "scale": spec["strength"],
                "extensions": {"KHR_texture_transform": {"scale": [rep, rep]}},
            },
            "roughnessTexture": {
                "index": rt,
                "texCoord": 1,
                "extensions": {"KHR_texture_transform": {"scale": [rep, rep]}},
            },
            "godot_detail_hint": {
                "detail_uv_layer": 1,
                "detail_blend_mode": "mix",
                "uv_scale": [rep, rep, 1.0],
            },
        }

    used = set(j.get("extensionsUsed", []))
    used.add("KHR_texture_transform")
    j["extensionsUsed"] = sorted(used)
    j["buffers"] = [{"byteLength": len(buf)}]
    glb_mod.write(glb_path, j, bytes(buf))
    return len(upgraded_mats)
