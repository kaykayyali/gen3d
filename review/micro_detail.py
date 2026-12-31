"""Seamless physical-scale tiling micro-detail PBR generator and GLB injector (kaykayyali/gen3d#20).

Decouples the unique macro AO/curvature/wear atlas (`TEXCOORD_0`) from repeatable toroidal micro-detail normal and
roughness-delta maps (`TEXCOORD_1` in metric metres, `KHR_texture_transform`). Generates deterministic 512x512 tiles
in pure NumPy + Pillow (~10-30 ms/tile) so every material meets Nyquist feature density at a 2048 macro atlas size.
"""
import array, hashlib, io, json, math
from pathlib import Path
import numpy as np
from PIL import Image

TILEABLE_PATTERNS = frozenset({
    "weave", "brushed", "noise", "woodGrain", "cells", "spangle",
    "stripes", "grunge", "clouds", "smudges", "hammered",
    "cast_iron", "anodized", "orange_peel", "rubber", "mill_scale",
})
DEFAULT_TILE_PX = 512

# Target physical p90 tangent-space normal tilt (degrees) per pattern so micro-detail strength is applied once.
TARGET_P90_TILT_DEG = {
    "orange_peel": 2.0,
    "anodized":    3.0,
    "brushed":     3.0,
    "mill_scale":  2.2,
    "hammered":    6.0,
    "woodGrain":   6.0,
    "cast_iron":   6.5,
    "rubber":      3.5,
    "noise":       4.0,
    "weave":       7.0,
    "stripes":     5.0,
}

# Hero close-up finishes always receive crisp physical-scale micro-normal and micro-roughness detail even on
# compact 150-300 mm plates, collars, and fittings where macro 2048 atlas Nyquist is already satisfied.
HERO_DETAIL_SPECS = {
    "galvanized":          {"pattern": "spangle",     "tile_mm": 52.0,  "cycles": 11, "strength": 0.36, "rough_delta": 0.14},
    "cast_iron":           {"pattern": "cast_iron",   "tile_mm": 44.0,  "cycles": 12, "strength": 0.42, "rough_delta": 0.15},
    "forged_steel":        {"pattern": "hammered",    "tile_mm": 64.0,  "cycles": 8,  "strength": 0.26, "rough_delta": 0.12},
    "anodized_aluminum":   {"pattern": "anodized",    "tile_mm": 36.0,  "cycles": 10, "strength": 0.22, "rough_delta": 0.08},
    "powder_coat":         {"pattern": "orange_peel", "tile_mm": 28.0,  "cycles": 11, "strength": 0.18, "rough_delta": 0.06},
    "painted_sheet_steel": {"pattern": "orange_peel", "tile_mm": 28.0,  "cycles": 10, "strength": 0.16, "rough_delta": 0.06},
    "enamel":              {"pattern": "orange_peel", "tile_mm": 32.0,  "cycles": 10, "strength": 0.18, "rough_delta": 0.06},
    "safety_paint":        {"pattern": "orange_peel", "tile_mm": 28.0,  "cycles": 10, "strength": 0.18, "rough_delta": 0.06},
    "wood":                {"pattern": "noise",       "tile_mm": 32.0,  "cycles": 14, "strength": 0.22, "rough_delta": 0.08},
    "sealed_hardwood":     {"pattern": "noise",       "tile_mm": 32.0,  "cycles": 14, "strength": 0.22, "rough_delta": 0.08},
    "brushed_steel":       {"pattern": "brushed",     "tile_mm": 56.0,  "cycles": 10, "strength": 0.22, "rough_delta": 0.08},
    "ground_steel":        {"pattern": "brushed",     "tile_mm": 40.0,  "cycles": 12, "strength": 0.18, "rough_delta": 0.07},
    "steel":               {"pattern": "mill_scale",  "tile_mm": 96.0,  "cycles": 8,  "strength": 0.22, "rough_delta": 0.07},
    "brass":               {"pattern": "brushed",     "tile_mm": 48.0,  "cycles": 10, "strength": 0.20, "rough_delta": 0.08},
    "copper":              {"pattern": "brushed",     "tile_mm": 48.0,  "cycles": 10, "strength": 0.20, "rough_delta": 0.08},
    "rubber":              {"pattern": "rubber",      "tile_mm": 28.0,  "cycles": 10, "strength": 0.26, "rough_delta": 0.06},
    "tire_rubber":         {"pattern": "rubber",      "tile_mm": 32.0,  "cycles": 10, "strength": 0.28, "rough_delta": 0.07},
    "concrete":            {"pattern": "noise",       "tile_mm": 96.0,  "cycles": 10, "strength": 0.35, "rough_delta": 0.11},
    "precast_concrete":    {"pattern": "noise",       "tile_mm": 96.0,  "cycles": 10, "strength": 0.35, "rough_delta": 0.11},
    "granite":             {"pattern": "noise",       "tile_mm": 110.0, "cycles": 10, "strength": 0.58, "rough_delta": 0.14},
    "basalt":              {"pattern": "noise",       "tile_mm": 96.0,  "cycles": 11, "strength": 0.56, "rough_delta": 0.14},
    "slate":               {"pattern": "grunge",      "tile_mm": 120.0, "cycles": 10, "strength": 0.54, "rough_delta": 0.13},
    "sandstone":           {"pattern": "grunge",      "tile_mm": 130.0, "cycles": 10, "strength": 0.62, "rough_delta": 0.15},
    "limestone":           {"pattern": "grunge",      "tile_mm": 125.0, "cycles": 10, "strength": 0.58, "rough_delta": 0.14},
}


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


def _periodic_voronoi(n, rng, count=28):
    """Exact toroidally seamless Voronoi diagram returning `(cell_id, d2 - d1)`."""
    pts = rng.uniform(0.0, 1.0, (count, 2))
    ys = (np.arange(n) + 0.5) / n
    xs = (np.arange(n) + 0.5) / n
    gy, gx = np.meshgrid(ys, xs, indexing="ij")
    d1 = np.full((n, n), 1e9, dtype=np.float64)
    d2 = np.full((n, n), 1e9, dtype=np.float64)
    cid = np.zeros((n, n), dtype=np.int32)
    for idx, (py, px) in enumerate(pts):
        dy = np.abs(gy - py)
        dy = np.minimum(dy, 1.0 - dy)
        dx = np.abs(gx - px)
        dx = np.minimum(dx, 1.0 - dx)
        d = np.sqrt(dx * dx + dy * dy)
        swap = d < d1
        d2 = np.where(swap, d1, np.minimum(d2, d))
        d1 = np.where(swap, d, d1)
        cid = np.where(swap, idx, cid)
    return cid, (d2 - d1)


def _periodic_cells(n, rng, count=24):
    """Exact toroidally seamless Voronoi flat crystal facets with crisp boundaries."""
    cid, edge = _periodic_voronoi(n, rng, count=count)
    # Assign each cell a distinct flat height level + subtle grain boundary groove (not wormy ridges).
    levels = rng.uniform(-0.85, 0.85, size=count)
    h = levels[cid]
    seam = np.clip(edge / 0.012, 0.0, 1.0)
    return np.clip(h * seam - (1.0 - seam) * 0.25, -1.0, 1.0)


def _spangle_maps(tile_px=DEFAULT_TILE_PX, cycles=10, slope_scale=1.0, seed=1337):
    """Hot-dip galvanized zinc crystalline spangle: flat polygonal crystal facets with distinct tilt normals
    and per-crystal specular roughness alternation + razor-thin grain boundaries."""
    n = int(tile_px)
    rng = np.random.default_rng(_seed_from("spangle", float(cycles), seed))
    count = max(18, min(64, int(cycles) * 4))
    cid, edge = _periodic_voronoi(n, rng, count=count)
    # Add a secondary sub-crystal layer at half scale for authentic feathery zinc crystal breakup.
    cid2, _ = _periodic_voronoi(n, rng, count=count * 2)
    # Each crystal gets a subtle constant tilted surface normal (flat facet!) so grazing light shimmers
    # gently across zinc crystals without reading as high-contrast camouflage.
    tilt_amp = 0.064 * min(1.3, max(0.6, slope_scale * 0.65))
    tx_tbl = rng.uniform(-tilt_amp, tilt_amp, size=count)
    ty_tbl = rng.uniform(-tilt_amp, tilt_amp, size=count)
    tx2_tbl = rng.uniform(-tilt_amp * 0.35, tilt_amp * 0.35, size=count * 2)
    ty2_tbl = rng.uniform(-tilt_amp * 0.35, tilt_amp * 0.35, size=count * 2)
    nx = tx_tbl[cid] + tx2_tbl[cid2]
    ny = ty_tbl[cid] + ty2_tbl[cid2]
    # Very faint fine crystalline dendrite shimmer across each flat facet.
    fine = _fft_periodic_noise(n, rng, power=1.0, aniso=(1.0, 1.0), min_freq=10.0, max_freq=n * 0.4) * 0.014
    nx = nx + fine
    ny = ny - np.roll(fine, 5, axis=0)
    # Subtle thin grain boundary groove where crystal facets meet.
    boundary = np.exp(-((edge / 0.0045) ** 2))
    bx = (np.roll(boundary, -1, axis=1) - np.roll(boundary, 1, axis=1)) * 0.08
    by = (np.roll(boundary, -1, axis=0) - np.roll(boundary, 1, axis=0)) * 0.08
    nx = nx - bx
    ny = ny + by
    nz = np.ones((n, n), dtype=np.float64)
    inv_len = 1.0 / np.sqrt(nx * nx + ny * ny + nz * nz)
    nrgb = np.stack([(nx * inv_len * 0.5 + 0.5), (ny * inv_len * 0.5 + 0.5), (nz * inv_len * 0.5 + 0.5)], axis=2)
    nimg = Image.fromarray(np.clip(np.round(nrgb * 255.0), 0, 255).astype(np.uint8), mode="RGB")

    # Refined alternating crystalline roughness: subtle shimmering satin-vs-matte zinc facets.
    r_tbl = rng.uniform(-0.58, 0.58, size=count)
    r2_tbl = rng.uniform(-0.14, 0.14, size=count * 2)
    r_raw = 0.5 + 0.36 * (r_tbl[cid] + r2_tbl[cid2]) + 0.08 * boundary
    rd = np.clip(np.round(r_raw * 255.0), 0, 255).astype(np.uint8)
    rimg = Image.fromarray(np.stack([rd, rd, rd], axis=2), mode="RGB")

    nb, rb = io.BytesIO(), io.BytesIO()
    nimg.save(nb, format="PNG")
    rimg.save(rb, format="PNG")
    return nb.getvalue(), rb.getvalue()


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
        # Strong directional micro-grooves along V (vertical rows): in Fourier space, larger aniso[0] (fy)
        # attenuates vertical frequencies so energy concentrates along fx (rapid X variation = long V streaks).
        fine = _fft_periodic_noise(n, rng, power=0.85, aniso=(3.8, 0.08), min_freq=2.0, max_freq=n * 0.46)
        mid = _fft_periodic_noise(n, rng, power=1.25, aniso=(2.4, 0.18), min_freq=1.0, max_freq=n * 0.28)
        out = 0.74 * fine + 0.26 * mid
    elif pattern == "woodGrain":
        # Realistic asymmetric earlywood/latewood cathedral grain + fine longitudinal fiber pores strictly along V.
        c = max(4, int(cycles))
        warp_lo = _fft_periodic_noise(n, rng, power=2.4, aniso=(1.8, 0.18), min_freq=1.0, max_freq=8.0)
        warp_hi = _fft_periodic_noise(n, rng, power=1.8, aniso=(2.6, 0.35), min_freq=2.0, max_freq=18.0)
        phase = (c * xx + 2.1 * warp_lo + 0.42 * warp_hi) / (2.0 * math.pi)
        frac = np.mod(phase, 1.0)
        # Wide gentle earlywood plateau with sharp recessed latewood growth-ring bands.
        latewood = np.exp(-((frac - 0.84) / 0.085) ** 2)
        secondary = 0.28 * np.exp(-((frac - 0.62) / 0.14) ** 2)
        earlywood = 0.16 * np.sin(2.0 * math.pi * frac)
        # Crisp hair-thin longitudinal vessel/fiber pores along V (aniso[0] >> aniso[1] in Fourier space!).
        pores_raw = _fft_periodic_noise(n, rng, power=0.8, aniso=(4.6, 0.06), min_freq=4.0, max_freq=n * 0.44)
        pores = -np.clip(pores_raw - 1.15, 0.0, 2.5) * 0.34
        fibers = 0.14 * _fft_periodic_noise(n, rng, power=1.0, aniso=(3.6, 0.10), min_freq=3.0, max_freq=n * 0.38)
        out = earlywood - 0.78 * latewood - secondary + pores + fibers
    elif pattern == "cells" or pattern == "spangle":
        c = _periodic_cells(n, rng, count=max(14, min(48, int(cycles) * 3)))
        fine = 0.08 * _fft_periodic_noise(n, rng, power=1.2, min_freq=6.0, max_freq=n * 0.35)
        out = 0.92 * c + fine
    elif pattern == "cast_iron":
        # Dense foundry sand-cast micro-pitting: sharp recessed sand pits over subtle undulating casting skin.
        skin = _fft_periodic_noise(n, rng, power=1.8, min_freq=2.0, max_freq=n * 0.14)
        sand = _fft_periodic_noise(n, rng, power=0.9, min_freq=10.0, max_freq=n * 0.44)
        pits_raw = _fft_periodic_noise(n, rng, power=0.75, min_freq=14.0, max_freq=n * 0.48)
        pits = -np.clip(pits_raw - 0.85, 0.0, 2.6) * 0.75
        out = 0.30 * skin + 0.42 * sand + 0.58 * pits
    elif pattern == "anodized":
        # Ultra-fine isotropic bead-blasted micro-stipple with subtle directional satin sheen along V.
        bead = _fft_periodic_noise(n, rng, power=0.65, min_freq=18.0, max_freq=n * 0.48)
        satin = _fft_periodic_noise(n, rng, power=1.0, aniso=(3.2, 0.10), min_freq=3.0, max_freq=n * 0.32)
        out = 0.72 * bead + 0.28 * satin
    elif pattern == "orange_peel":
        # Smooth band-limited baked powder-coat / enamel orange-peel dimpling.
        peel = _fft_periodic_noise(n, rng, power=1.4, min_freq=max(6.0, cycles * 0.9), max_freq=max(18.0, cycles * 3.2))
        fine = _fft_periodic_noise(n, rng, power=1.6, min_freq=max(14.0, cycles * 2.0), max_freq=n * 0.36)
        out = 0.78 * peel + 0.22 * fine
    elif pattern == "rubber":
        # Crisp matte EPDM elastomer micro-grain / mold stipple.
        grain = _fft_periodic_noise(n, rng, power=0.75, min_freq=12.0, max_freq=n * 0.46)
        mold = _fft_periodic_noise(n, rng, power=1.5, min_freq=4.0, max_freq=n * 0.18)
        out = 0.68 * grain + 0.32 * mold
    elif pattern == "stripes":
        c = max(4, int(cycles))
        ribs = np.sin(c * xx) + 0.18 * np.sin(2 * c * xx)
        micro = 0.12 * _fft_periodic_noise(n, rng, power=1.4, min_freq=2.0, max_freq=n * 0.35)
        out = 0.88 * ribs + micro
    elif pattern == "mill_scale":
        # Hot-rolled structural steel: gentle rolling undulation + low-relief matte oxide scale islands, zero brushing.
        roll = _fft_periodic_noise(n, rng, power=2.2, min_freq=1.0, max_freq=max(6.0, n * 0.06))
        scale_raw = _fft_periodic_noise(n, rng, power=1.5, min_freq=4.0, max_freq=max(14.0, n * 0.18))
        scale_plate = np.tanh(scale_raw * 1.4) * 0.35
        fine = _fft_periodic_noise(n, rng, power=1.0, min_freq=14.0, max_freq=n * 0.36) * 0.10
        out = 0.55 * roll + scale_plate + fine
    elif pattern == "hammered":
        # Broad forged fuller hammer flats: low-frequency shallow depressions, minimal high-frequency noise.
        lo = _fft_periodic_noise(n, rng, power=2.4, min_freq=1.0, max_freq=max(7.0, n * 0.06))
        mid = _fft_periodic_noise(n, rng, power=2.0, min_freq=3.0, max_freq=max(10.0, n * 0.10))
        out = 0.78 * lo + 0.22 * mid
    elif pattern in ("clouds", "smudges", "grunge"):
        lo = _fft_periodic_noise(n, rng, power=2.0, min_freq=1.0, max_freq=max(8.0, n * 0.12))
        hi = _fft_periodic_noise(n, rng, power=1.2, min_freq=max(4.0, n * 0.08), max_freq=n * 0.35)
        out = 0.6 * lo + 0.4 * hi
    else:  # "noise" default: multi-octave powder-coat / plastic / concrete / cast-iron micro-grain
        lo = _fft_periodic_noise(n, rng, power=1.7, min_freq=2.0, max_freq=n * 0.12)
        hi = _fft_periodic_noise(n, rng, power=1.1, min_freq=n * 0.10, max_freq=n * 0.42)
        out = 0.45 * lo + 0.55 * hi

    mx = max(float(np.abs(out).max()), 1e-6)
    return np.clip(out / mx, -1.0, 1.0)


def normal_and_roughness_pngs(pattern, tile_px=DEFAULT_TILE_PX, cycles=8, slope_scale=1.6, seed=1337, target_p90_deg=None):
    """Return `(normal_png_bytes, roughness_delta_png_bytes)` for a seamless periodic tile."""
    if pattern == "spangle":
        return _spangle_maps(tile_px=tile_px, cycles=cycles, slope_scale=slope_scale, seed=seed)
    h = heightfield(pattern, tile_px=tile_px, cycles=cycles, seed=seed)
    # Periodic central differences (toroidal wrap).
    dx0 = (np.roll(h, -1, axis=1) - np.roll(h, 1, axis=1)) * 0.5
    dy0 = (np.roll(h, -1, axis=0) - np.roll(h, 1, axis=0)) * 0.5
    if target_p90_deg is not None:
        g_mag = np.sqrt(dx0 * dx0 + dy0 * dy0)
        p90 = float(np.percentile(g_mag, 90))
        eff_scale = (math.tan(math.radians(float(target_p90_deg))) / max(p90, 1e-6)) if p90 > 1e-6 else slope_scale
    else:
        eff_scale = slope_scale
    dx = dx0 * eff_scale
    dy = dy0 * eff_scale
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
    """Build per-material tiling micro-detail plan for every material whose macro UV falls below Nyquist
    OR that uses a close-up hero finish in `HERO_DETAIL_SPECS` (compact plates, collars, boxes)."""
    plan = {}
    for m, d in per_mm.items():
        macro = size * d
        f = finishes_map.get(m, {})
        made_l = (f.get("made_of") or "").lower()
        sm_mm, pat = _smallest_feature(f)
        if sm_mm is not None and sm_mm > 0:
            nyquist = (4.0 if pat in ("weave", "stripes", "cells") else 2.0) / sm_mm
            req = max(macro_density, nyquist)
        else:
            req = macro_density
        hero = HERO_DETAIL_SPECS.get(made_l)
        if hero is not None:
            tile_mm = float(hero["tile_mm"])
            eff_tpm = round(tile_px / tile_mm, 2)
            # If macro Nyquist demands even finer spacing, tighten tile_mm to stay above 1.25 * req.
            if eff_tpm < req:
                tile_mm = round(max(8.0, tile_px / (req * 1.25)), 2)
                eff_tpm = round(tile_px / tile_mm, 2)
            plan[m] = {
                "pattern": hero["pattern"],
                "feature_mm": round(sm_mm, 3) if sm_mm is not None else None,
                "tile_mm": tile_mm,
                "tile_px": int(tile_px),
                "texels_per_mm": eff_tpm,
                "cycles": int(hero["cycles"]),
                "strength": float(hero["strength"]),
                "rough_delta": float(hero["rough_delta"]),
                "repeat": round(1000.0 / tile_mm, 4),
                "texCoord": 1,
            }
            continue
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


def _prim_axis_info(W):
    """Detect a primitive's principal elongation axis, roundness, and optional orthonormal SVD frame for off-axis members.
    Returns `(axis, cylindrical, center, radius, svd_frame)` where `svd_frame` is `(u_long, u_side1, u_side2)` for
    diagonal elongated members (e.g. 45 deg knee braces), else `None`."""
    if not W:
        return 1, False, (0.0, 0.0, 0.0), 0.1, None
    lo = [min(p[k] for p in W) for k in range(3)]
    hi = [max(p[k] for p in W) for k in range(3)]
    ext = [max(hi[k] - lo[k], 1e-6) for k in range(3)]
    ctr = tuple(0.5 * (lo[k] + hi[k]) for k in range(3))
    order = sorted(range(3), key=lambda k: ext[k], reverse=True)
    axis = order[0]
    e_max, e_mid, e_min = ext[order[0]], ext[order[1]], ext[order[2]]
    elongated = (e_max / max(e_mid, 1e-6)) >= 1.5
    cylindrical = elongated and ((e_mid / max(e_min, 1e-6)) <= 1.35)
    radius = 0.25 * (e_mid + e_min)
    svd_frame = None
    if len(W) >= 4:
        pts = np.asarray(W, dtype=np.float64)
        mean = pts.mean(axis=0)
        centered = pts - mean
        _, svals, vt = np.linalg.svd(centered, full_matrices=False)
        if len(svals) == 3 and (svals[0] / max(float(svals[1]), 1e-6)) >= 1.5:
            u_long = vt[0]
            if float(np.max(np.abs(u_long))) < 0.94:
                u_s1, u_s2 = vt[1], vt[2]
                # Ensure right-handed orthonormal frame.
                if float(np.dot(np.cross(u_s1, u_s2), u_long)) < 0.0:
                    u_s2 = -u_s2
                svd_frame = (tuple(float(x) for x in u_long), tuple(float(x) for x in u_s1), tuple(float(x) for x in u_s2))
                cylindrical = (float(svals[1]) / max(float(svals[2]), 1e-6)) <= 1.35
                proj_s1 = centered @ np.asarray(u_s1)
                proj_s2 = centered @ np.asarray(u_s2)
                radius = max(0.25 * (float(np.ptp(proj_s1)) + float(np.ptp(proj_s2))), 1e-4)
                ctr = tuple(float(x) for x in mean)
    return axis, cylindrical, ctr, max(radius, 1e-4), svd_frame


def _metric_box_uv(pts_world, nrm_hint=None, axis=1, cylindrical=False, center=(0.0, 0.0, 0.0), radius=0.1, svd_frame=None):
    """Metric UV in metres (1.0 UV = 1.0 m) aligned so V follows the primitive's elongation axis `axis`
    (or its orthonormal SVD principal axis `svd_frame` for off-axis diagonal beams/braces).
    Round/polygonal axis-aligned poles unwrap cylindrically (with ±π seam continuity) so grain wraps cleanly."""
    if svd_frame is not None:
        u_long, u_s1, u_s2 = svd_frame
        cx, cy, cz = center
        a, b, c = pts_world
        e1 = (b[0] - a[0], b[1] - a[1], b[2] - a[2])
        e2 = (c[0] - a[0], c[1] - a[1], c[2] - a[2])
        nx = e1[1] * e2[2] - e1[2] * e2[1]
        ny = e1[2] * e2[0] - e1[0] * e2[2]
        nz = e1[0] * e2[1] - e1[1] * e2[0]
        if abs(nx) + abs(ny) + abs(nz) < 1e-18 and nrm_hint is not None:
            nx, ny, nz = nrm_hint
        d1 = abs(nx * u_s1[0] + ny * u_s1[1] + nz * u_s1[2])
        d2 = abs(nx * u_s2[0] + ny * u_s2[1] + nz * u_s2[2])
        dl = abs(nx * u_long[0] + ny * u_long[1] + nz * u_long[2])
        if dl >= d1 and dl >= d2:
            # End-cap face: project onto cross-section plane (u_s1, u_s2).
            return tuple((
                (p[0] - cx) * u_s1[0] + (p[1] - cy) * u_s1[1] + (p[2] - cz) * u_s1[2],
                (p[0] - cx) * u_s2[0] + (p[1] - cy) * u_s2[1] + (p[2] - cz) * u_s2[2],
            ) for p in pts_world), 20
        u_vec = u_s2 if d1 >= d2 else u_s1
        axis_id = 21 if d1 >= d2 else 22
        return tuple((
            (p[0] - cx) * u_vec[0] + (p[1] - cy) * u_vec[1] + (p[2] - cz) * u_vec[2],
            (p[0] - cx) * u_long[0] + (p[1] - cy) * u_long[1] + (p[2] - cz) * u_long[2],
        ) for p in pts_world), axis_id
    if cylindrical:
        a, b, c = pts_world
        e1 = (b[0] - a[0], b[1] - a[1], b[2] - a[2])
        e2 = (c[0] - a[0], c[1] - a[1], c[2] - a[2])
        nx = e1[1] * e2[2] - e1[2] * e2[1]
        ny = e1[2] * e2[0] - e1[0] * e2[2]
        nz = e1[0] * e2[1] - e1[1] * e2[0]
        if abs(nx) + abs(ny) + abs(nz) < 1e-18 and nrm_hint is not None:
            nx, ny, nz = nrm_hint
        nlen = math.sqrt(nx * nx + ny * ny + nz * nz)
        if nlen > 1e-18:
            n_ax = (nx, ny, nz)[axis]
            if abs(n_ax) / nlen >= 0.80:
                if axis == 1:
                    return tuple((p[0], p[2]) for p in pts_world), 13
                if axis == 0:
                    return tuple((p[1], p[2]) for p in pts_world), 14
                return tuple((p[0], p[1]) for p in pts_world), 15
    if cylindrical and axis == 1:
        cx, _, cz = center
        ang = [math.atan2(p[2] - cz, p[0] - cx) for p in pts_world]
        # Unwrap triangles straddling the atan2 ±pi seam so no triangle stretches across the whole pole.
        base = ang[0]
        unwrapped = [a + 2.0 * math.pi if a - base < -math.pi else (a - 2.0 * math.pi if a - base > math.pi else a) for a in ang]
        circ_scale = radius
        return tuple((unwrapped[k] * circ_scale, pts_world[k][1]) for k in range(3)), 10
    if cylindrical and axis == 0:
        _, cy, cz = center
        ang = [math.atan2(p[2] - cz, p[1] - cy) for p in pts_world]
        base = ang[0]
        unwrapped = [a + 2.0 * math.pi if a - base < -math.pi else (a - 2.0 * math.pi if a - base > math.pi else a) for a in ang]
        return tuple((unwrapped[k] * radius, pts_world[k][0]) for k in range(3)), 11
    if cylindrical and axis == 2:
        cx, cy, _ = center
        ang = [math.atan2(p[1] - cy, p[0] - cx) for p in pts_world]
        base = ang[0]
        unwrapped = [a + 2.0 * math.pi if a - base < -math.pi else (a - 2.0 * math.pi if a - base > math.pi else a) for a in ang]
        return tuple((unwrapped[k] * radius, pts_world[k][2]) for k in range(3)), 12

    a, b, c = pts_world
    e1 = (b[0] - a[0], b[1] - a[1], b[2] - a[2])
    e2 = (c[0] - a[0], c[1] - a[1], c[2] - a[2])
    nx = e1[1] * e2[2] - e1[2] * e2[1]
    ny = e1[2] * e2[0] - e1[0] * e2[2]
    nz = e1[0] * e2[1] - e1[1] * e2[0]
    if abs(nx) + abs(ny) + abs(nz) < 1e-18 and nrm_hint is not None:
        nx, ny, nz = nrm_hint
    ax, ay, az = abs(nx), abs(ny), abs(nz)
    # Orient U perpendicular to elongation `axis`, V strictly along `axis` on every parallel face.
    if ax >= ay and ax >= az:
        return (tuple((p[2], p[1]) for p in pts_world), 0) if axis != 2 else (tuple((p[1], p[2]) for p in pts_world), 3)
    if ay >= az:
        return (tuple((p[0], p[2]) for p in pts_world), 1) if axis != 0 else (tuple((p[2], p[0]) for p in pts_world), 4)
    return (tuple((p[0], p[1]) for p in pts_world), 2) if axis != 0 else (tuple((p[1], p[0]) for p in pts_world), 5)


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
        p90 = TARGET_P90_TILT_DEG.get(spec["pattern"])
        n_png, r_png = normal_and_roughness_pngs(
            spec["pattern"], tile_px=spec["tile_px"], cycles=spec["cycles"],
            slope_scale=0.9 + 1.4 * spec["strength"],
            target_p90_deg=p90,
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
            p_axis, p_cyl, p_ctr, p_rad, p_svd = _prim_axis_info(W)
            use_cyl = p_cyl and (p_svd is None) and plan[mat_name]["pattern"] in ("woodGrain", "brushed")

            verts = []
            new_idx = []
            seen = {}
            for t in range(0, len(I), 3):
                ia, ib, ic = I[t], I[t + 1], I[t + 2]
                uvs, axis_id = _metric_box_uv(
                    (W[ia], W[ib], W[ic]),
                    axis=p_axis, cylindrical=use_cyl, center=p_ctr, radius=p_rad, svd_frame=p_svd,
                )
                for k, vi in enumerate((ia, ib, ic)):
                    # For cylindrical seams where ±π wraps, split vertices when UV differs between triangles.
                    vk = (vi, axis_id, round(uvs[k][0], 4), round(uvs[k][1], 4)) if use_cyl else (vi, axis_id)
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
            "calibrated": True,
            "normalTexture": {
                "index": nt,
                "texCoord": 1,
                "scale": 1.0,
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
