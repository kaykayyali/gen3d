"""Per-piece 3D solid wood evaluator for gen3d timber materials (Step 6, #54).

Evaluates true 3D annual growth rings (around a per-piece offset pith), trunk wobble, branch knots,
18:1 longitudinally stretched vessel pores, radial drying checks/splits, and automatic cross-cut
end-grain rings along each connected timber piece's own SVD principal axis — eliminating flat
triplanar grain, shared-axis A-tongue streaks, and side-grain stripes on cut beam horns.
"""
import math
import zlib
from pathlib import Path
import numpy as np
from PIL import Image
from scipy import ndimage, sparse
from scipy.sparse import csgraph

import glb, scrape  # noqa: E402  (review/bake.py puts texture-bake skill on sys.path)


def _linear_to_srgb_u8(lin):
    x = np.clip(lin, 0.0, 1.0)
    s = np.where(x <= 0.0031308, x * 12.92, 1.055 * (np.maximum(x, 1e-12) ** (1.0 / 2.4)) - 0.055)
    return np.clip(np.round(s * 255.0), 0.0, 255.0).astype(np.uint8)


def _trig_fbm3(x, y, z, seed):
    """Fast deterministic smooth 3D FBM using irrational-angle trigonometric harmonics (pure vectorized NumPy)."""
    rng = np.random.default_rng(seed)
    val = np.zeros_like(x, dtype=np.float32)
    amp = 0.55
    freq = 1.0
    norm = 0.0
    for _ in range(3):
        kx, ky, kz = rng.normal(0.0, 1.0, (3, 3)).astype(np.float32)
        ph = rng.uniform(0.0, 2.0 * math.pi, 3).astype(np.float32)
        # Normalize harmonic wavevectors so scale is isotropic in 3D space.
        for j in range(3):
            v = math.sqrt(float(kx[j] ** 2 + ky[j] ** 2 + kz[j] ** 2)) + 1e-6
            a = np.sin((kx[j] / v) * x * freq + (ky[j] / v) * y * freq + (kz[j] / v) * z * freq + ph[j])
            val += amp * a
        norm += amp * 2.1
        amp *= 0.52
        freq *= 2.07
    return val / max(norm, 1e-6)


def _connected_pieces(Pt, Nt, Ut, reg_ids):
    """Split triangles into connected timber pieces within each (node, primitive) region."""
    n_tri = len(Pt)
    if n_tri == 0:
        return []
    q = np.round(Pt.reshape(-1, 3) / 2e-5).astype(np.int64)
    reg = np.repeat(reg_ids, 3)[:, None]
    key = np.hstack([reg, q])
    _, v = np.unique(key, axis=0, return_inverse=True)
    v = v.reshape(-1, 3)
    n_v = int(v.max()) + 1
    g = sparse.coo_matrix(
        (np.ones(2 * len(v), dtype=np.float32), (np.r_[v[:, 0], v[:, 1]], np.r_[v[:, 1], v[:, 2]])),
        shape=(n_v, n_v),
    )
    _, comp = csgraph.connected_components(g, directed=False)
    _, piece = np.unique(comp[v[:, 0]], return_inverse=True)
    n_pieces = int(piece.max()) + 1
    out = []
    for pid in range(n_pieces):
        idx = np.nonzero(piece == pid)[0]
        p_sub, n_sub, u_sub = Pt[idx], Nt[idx], Ut[idx]
        pts = p_sub.reshape(-1, 3)
        lo, hi = pts.min(axis=0), pts.max(axis=0)
        span_x = float(hi[0] - lo[0])
        span_yz = max(float(hi[1] - lo[1]), float(hi[2] - lo[2]))
        if lo[0] < -0.04 and hi[0] > 0.04 and span_x > 0.25 and abs(float(lo[0] + hi[0])) < 0.15 * span_x and span_yz > 0.45 * span_x:
            _, svals, _ = np.linalg.svd(pts - pts.mean(axis=0), full_matrices=False)
            is_branched_v = len(svals) >= 2 and (float(svals[1]) / max(float(svals[0]), 1e-9)) > 0.30
        else:
            is_branched_v = False
        if is_branched_v:
            tri_cx = p_sub[:, :, 0].mean(axis=1)
            for msk in (tri_cx < 0.0, tri_cx >= 0.0):
                if msk.any():
                    out.append((p_sub[msk], n_sub[msk], u_sub[msk]))
        else:
            out.append((p_sub, n_sub, u_sub))
    return out


def _read_wood_materials(glb_path, target_mats):
    j, b = glb.read(glb_path)
    w = glb.world(j)
    per_mat = {m: [] for m in target_mats}
    reg_counter = 0
    for ni, nd in enumerate(j.get("nodes", [])):
        if "mesh" not in nd:
            continue
        m_mat = np.array(w[ni], dtype=np.float64)
        inv_m3 = np.linalg.inv(m_mat[:3, :3])
        for p in j["meshes"][nd["mesh"]].get("primitives", []):
            if p.get("mode", 4) != 4 or "material" not in p:
                continue
            mat_name = j["materials"][p["material"]].get("name", "")
            if mat_name not in per_mat:
                continue
            a = p["attributes"]
            if "TEXCOORD_0" not in a:
                continue
            P = np.array(glb.get(j, b, a["POSITION"]), dtype=np.float64)
            N = np.array(glb.get(j, b, a["NORMAL"]), dtype=np.float64)
            U = np.array(glb.get(j, b, a["TEXCOORD_0"]), dtype=np.float64)
            I = (
                np.array(glb.get(j, b, p["indices"]), dtype=np.int64).reshape(-1, 3)
                if "indices" in p
                else np.arange(len(P), dtype=np.int64).reshape(-1, 3)
            )
            P = P @ m_mat[:3, :3].T + m_mat[:3, 3]
            N = N @ inv_m3
            N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)
            per_mat[mat_name].append((P[I], N[I], U[I], np.full(len(I), reg_counter, dtype=np.int64)))
            reg_counter += 1
    out = {}
    for mat_name, chunks in per_mat.items():
        if not chunks:
            continue
        Pt = np.concatenate([c[0] for c in chunks], axis=0)
        Nt = np.concatenate([c[1] for c in chunks], axis=0)
        Ut = np.concatenate([c[2] for c in chunks], axis=0)
        Rt = np.concatenate([c[3] for c in chunks], axis=0)
        out[mat_name] = _connected_pieces(Pt, Nt, Ut, Rt)
    return out


def _eval_piece_wood(x, n, Pt_piece, base_rgb, base_rough, ring_mm, seed):
    """Evaluate 3D solid wood linear RGB, roughness, and height [-1..1] for one connected timber piece."""
    rng = np.random.default_rng(seed)
    pts_all = Pt_piece.reshape(-1, 3)
    ctr = pts_all.mean(axis=0)
    centered = pts_all - ctr
    _, _, vt = np.linalg.svd(centered, full_matrices=False)
    u_long, u_r1, u_r2 = vt[0], vt[1], vt[2]
    if float(np.dot(np.cross(u_r1, u_r2), u_long)) < 0.0:
        u_r2 = -u_r2

    s_all = centered @ u_long
    r1_all = centered @ u_r1
    r2_all = centered @ u_r2
    half_len = max(float(0.5 * np.ptp(s_all)), 0.02)
    hw1 = max(float(0.5 * np.ptp(r1_all)), 0.015)
    hw2 = max(float(0.5 * np.ptp(r2_all)), 0.015)

    # Offset pith into diagonal off-corner quadrants so every top, side, and cut end-grain face crosses 8-15 rings.
    ang_p = float(rng.choice([0.24, 0.76, 1.24, 1.76]) * math.pi + rng.uniform(-0.10, 0.10) * math.pi)
    off_mag = float(rng.uniform(0.82, 1.18))
    o1 = math.cos(ang_p) * hw1 * off_mag
    o2 = math.sin(ang_p) * hw2 * off_mag

    dx = (x - ctr).astype(np.float32)
    s = dx @ u_long.astype(np.float32)
    r1 = dx @ u_r1.astype(np.float32) - np.float32(o1)
    r2 = dx @ u_r2.astype(np.float32) - np.float32(o2)
    r = np.sqrt(r1 * r1 + r2 * r2 + 1e-10)
    theta = np.arctan2(r2, r1)

    # Organic 3D trunk wobble along length and cross-section.
    wob_lo = _trig_fbm3(s * 2.2, r1 * 8.0, r2 * 8.0, seed + 11)
    wob_hi = _trig_fbm3(s * 6.5, r1 * 22.0, r2 * 22.0, seed + 23)
    wobble = (ring_mm * 3.4) * wob_lo + (ring_mm * 1.1) * wob_hi

    # Subtle 3D branch knots (1-2 per meter of timber length).
    n_knots = max(1, min(3, int(round((2.0 * half_len) * 1.2))))
    knot_deflect = np.zeros_like(r)
    knot_dark = np.zeros_like(r)
    for ki in range(n_knots):
        ks = float(rng.uniform(-0.72, 0.72) * half_len)
        ka = float(rng.uniform(0.0, 2.0 * math.pi))
        kr_rad = float(rng.uniform(0.008, 0.015))
        kd_dir1, kd_dir2 = math.cos(ka), math.sin(ka)
        # Distance from texel to radial branch axis running outward from pith at (ks, ka).
        proj = np.maximum(0.0, r1 * kd_dir1 + r2 * kd_dir2)
        perp_r = r1 * (-kd_dir2) + r2 * kd_dir1
        ds = (s - ks) * 1.35  # slightly oval along grain
        d_axis = np.sqrt(ds * ds + perp_r * perp_r + 1e-10)
        on_branch = (proj > 0.008)
        infl = np.where(on_branch, np.exp(-((d_axis / (kr_rad * 2.8)) ** 2)), 0.0)
        knot_deflect += infl * (ring_mm * 4.8)
        core = np.where(on_branch, np.exp(-((d_axis / kr_rad) ** 2)), 0.0)
        knot_dark = np.maximum(knot_dark, core)

    # Annual growth rings: wide warm earlywood plateau + sharp dense dark latewood band.
    r_eff = r + wobble + knot_deflect
    frac = np.mod(r_eff / np.float32(ring_mm), 1.0)
    latewood = np.exp(-(((frac - 0.86) / 0.075) ** 2))
    mid_band = 0.28 * np.exp(-(((frac - 0.62) / 0.13) ** 2))
    early_mod = 0.5 + 0.5 * np.sin(2.0 * math.pi * frac)
    ring_dark = np.clip(0.88 * latewood + mid_band, 0.0, 1.0)

    # Longitudinally stretched 3D vessel pores (~18:1 aspect ratio: 1.4 mm across x 24 mm along).
    pore_n = _trig_fbm3(s / 0.024, r1 / 0.0016, r2 / 0.0016, seed + 47)
    pore_fine = _trig_fbm3(s / 0.048, r1 / 0.0032, r2 / 0.0032, seed + 61)
    pores = np.clip((pore_n - 0.34) * 3.0, 0.0, 1.0) * 0.72 + np.clip((pore_fine - 0.40) * 2.4, 0.0, 1.0) * 0.28

    # Narrow radial drying checks / splits radiating from pith.
    n_checks = 2
    check_mask = np.zeros_like(r)
    for ci in range(n_checks):
        ca = float(rng.uniform(-math.pi, math.pi))
        da = np.abs(np.mod(theta - ca + math.pi, 2.0 * math.pi) - math.pi)
        ang_w = float(rng.uniform(0.028, 0.055))
        cs0 = float(rng.uniform(-0.98, 0.35) * half_len)
        cs1 = cs0 + float(rng.uniform(0.45, 1.15) * half_len)
        env_s = np.clip((s - cs0) / 0.06, 0.0, 1.0) * np.clip((cs1 - s) / 0.06, 0.0, 1.0)
        cm = np.exp(-((da / ang_w) ** 2)) * env_s * (r > 0.008)
        check_mask = np.maximum(check_mask, np.clip(cm, 0.0, 1.0))

    # Macro weathering, heartwood tint, medullary rays, and side vs end-grain balance.
    weath = _trig_fbm3(s * 3.6, r1 * 12.0, r2 * 12.0, seed + 89)
    rays = np.clip(np.abs(np.sin(theta * 34.0 + wob_lo * 2.4)) ** 10.0, 0.0, 1.0)
    ray_fleck = rays * np.clip(_trig_fbm3(s * 18.0, r1 * 24.0, r2 * 24.0, seed + 101) + 0.35, 0.0, 1.0)
    tint = np.float32(rng.uniform(0.86, 1.14))
    end_dot = np.abs(n[:, 0] * u_long[0] + n[:, 1] * u_long[1] + n[:, 2] * u_long[2]).astype(np.float32)
    end_ness = np.clip(end_dot, 0.0, 1.0) ** 2.2
    side_w = 1.0 - end_ness

    # Side faces lead with longitudinal vessel pores, cathedral rings & checks;
    # cut end-grain boosts crisp concentric annual rings, radial pith checks, and ray lines.
    ring_eff = ring_dark * (0.88 * side_w + 1.18 * end_ness)
    ring_eff = np.clip(ring_eff, 0.0, 1.0)
    pore_eff = pores * (1.15 * side_w + 0.72 * end_ness)
    check_eff = np.clip(check_mask * (0.85 * side_w + 1.25 * end_ness), 0.0, 1.0)

    # High-contrast physical albedo mapping: target >= 60 sRGB p5-p95 luminance span.
    tone = (2.30 * (1.0 - 0.14 * early_mod)) * (1.0 - 0.91 * ring_eff)
    tone *= (1.0 - 0.32 * pore_eff)
    tone *= (1.0 + 0.09 * ray_fleck * (0.45 * side_w + 1.0 * end_ness))
    tone *= np.clip(0.92 + 0.38 * weath, 0.62, 1.30)
    tone *= tint
    # Deepen cross-cut end-grain porous darkening.
    tone = np.where(end_ness > 0.05, tone * (1.0 - 0.34 * end_ness), tone)
    # Resinous dark knots and deep radial splits override cleanly.
    tone = tone * (1.0 - 0.82 * knot_dark)
    tone = tone * (1.0 - 0.92 * check_eff)
    tone = np.clip(tone, 0.06, 2.65)

    rgb = np.asarray(base_rgb, dtype=np.float32)[None, :] * tone[:, None]
    # Shift dark latewood/checks slightly cooler/deeper brown (authentic aged oak).
    rgb[:, 1] *= (1.0 - 0.12 * ring_eff - 0.18 * check_eff)
    rgb[:, 2] *= (1.0 - 0.18 * ring_eff - 0.25 * check_eff)
    rgb = np.clip(rgb, 0.0, 1.0)

    rough = np.float32(base_rough) + 0.16 * ring_eff + 0.12 * pore_eff + 0.16 * end_ness + 0.18 * check_eff - 0.06 * (1.0 - ring_eff) - 0.08 * knot_dark
    rough = np.clip(rough, 0.34, 0.98)

    height = 0.25 - 0.52 * ring_eff - 0.36 * pore_eff - 0.82 * check_eff - 0.14 * knot_dark + 0.08 * weath
    height = np.clip(height, -1.0, 1.0)
    return rgb, rough, height


def is_wood_finish(f):
    if not f or f.get("base"):
        return False
    cls_l = (f.get("class") or "").lower()
    made_l = (f.get("made_of") or "").lower()
    return cls_l == "wood" or made_l in ("wood", "sealed_hardwood")


def generate_maps(glb_path, finishes_map, out_dir, size=2048, seed=7):
    """Generate UV-space solid-wood BC (sRGB), roughness (linear), and height (linear) PNGs for all wood materials."""
    wood_mats = {m: f for m, f in finishes_map.items() if is_wood_finish(f)}
    if not wood_mats:
        return {}
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    pieces_by_mat = _read_wood_materials(glb_path, set(wood_mats.keys()))
    work_sz = min(int(size), 4096)
    result = {}

    for m, pieces in pieces_by_mat.items():
        if not pieces:
            continue
        f = wood_mats[m]
        made_l = (f.get("made_of") or "").lower()
        ring_mm = 0.0032 if made_l == "sealed_hardwood" else 0.0042
        base_rgb = f.get("color", [0.16, 0.095, 0.045])[:3]
        base_rough = float(f.get("roughness", 0.72))
        mat_seed = seed * 313 + (zlib.crc32(m.encode("utf-8")) & 0xFFFF)

        bc_img = np.zeros((work_sz * work_sz, 3), dtype=np.uint8)
        rg_img = np.zeros(work_sz * work_sz, dtype=np.uint8)
        ht_img = np.full(work_sz * work_sz, 128, dtype=np.uint8)
        seen = np.zeros(work_sz * work_sz, dtype=bool)

        for pid, (Pt, Nt, Ut) in enumerate(pieces):
            at, x, n = scrape.texels(Pt, Nt, Ut, work_sz)
            if not len(at):
                continue
            x = x.astype(np.float32)
            n = n.astype(np.float32)
            n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
            rgb, rough, height = _eval_piece_wood(x, n, Pt, base_rgb, base_rough, ring_mm, mat_seed + pid * 131)
            bc_img[at] = _linear_to_srgb_u8(rgb)
            rg_img[at] = np.clip(np.round(rough * 255.0), 0, 255).astype(np.uint8)
            ht_img[at] = np.clip(np.round((height * 0.5 + 0.5) * 255.0), 0, 255).astype(np.uint8)
            seen[at] = True

        if not seen.any():
            continue
        near = ndimage.distance_transform_edt(~seen.reshape(work_sz, work_sz), return_distances=False, return_indices=True)

        bc_pad = bc_img.reshape(work_sz, work_sz, 3)[near[0], near[1]]
        rg_pad = rg_img.reshape(work_sz, work_sz)[near[0], near[1]]
        ht_pad = ht_img.reshape(work_sz, work_sz)[near[0], near[1]]

        bc_p = out_dir / f"{m}_wood_bc.png"
        rg_p = out_dir / f"{m}_wood_rough.png"
        ht_p = out_dir / f"{m}_wood_height.png"
        for arr, pth, mode in ((bc_pad, bc_p, "RGB"), (rg_pad, rg_p, "L"), (ht_pad, ht_p, "L")):
            im = Image.fromarray(arr, mode=mode)
            if work_sz != size:
                im = im.resize((size, size), Image.Resampling.BILINEAR)
            im.save(pth)
        result[m] = {"baseColor": str(bc_p), "roughness": str(rg_p), "height": str(ht_p)}
    return result
