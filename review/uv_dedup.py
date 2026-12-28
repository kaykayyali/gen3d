"""Pose-invariant UV deduplication for small repeating hardware parts (bolts, nuts, rivets, lugs, pins, knobs, etc.).

Hero panels, tires, wheels, canopies, walls, rocks, and trees are NEVER deduplicated so world-space wear and AO stay
unique on every hero surface. Eligible hardware must match an explicit allowlist token, have world bounding diagonal
<= 250 mm, have a single primitive/material, and rigidly align within <= 0.05 mm with identical oriented topology.
"""
import json, math, re
from pathlib import Path
import numpy as np

HARDWARE_TOKENS = frozenset({
    "bolt", "nut", "screw", "rivet", "washer", "lug", "stud", "pin", "clip", "fastener",
    "flange", "bracket", "hinge", "knob", "toggle", "btn", "button", "switch", "led", "lamp",
    "grommet",
})
HARDWARE_SUBSTRINGS = ("cap_bolt", "hex_head", "lug_nut", "lug_bolt")
MAX_HARDWARE_DIAG_M = 0.25   # 250 mm
MATCH_TOL_M = 5e-5           # 0.05 mm


def _is_hardware_name(name):
    if not name:
        return False
    low = name.lower()
    if any(sub in low for sub in HARDWARE_SUBSTRINGS):
        return True
    for raw in re.split(r"[^a-z0-9]+", low):
        tok = re.sub(r"\d+$", "", raw)
        if not tok:
            continue
        if tok in HARDWARE_TOKENS:
            return True
        if tok.endswith("s") and tok[:-1] in HARDWARE_TOKENS:
            return True
    return False


def _transform_pts(mat, pts):
    m = np.asarray(mat, dtype=np.float64)
    return pts @ m[:3, :3].T + m[:3, 3]


def _tri_multiset(tris, vert_map=None):
    out = []
    for a, b, c in tris:
        if vert_map is not None:
            a, b, c = vert_map[a], vert_map[b], vert_map[c]
        # Canonicalize oriented triangle up to cyclic permutation.
        if a <= b and a <= c:
            out.append((a, b, c))
        elif b <= a and b <= c:
            out.append((b, c, a))
        else:
            out.append((c, a, b))
    out.sort()
    return out


def _build_vert_map(src_pts, dst_pts, tol=MATCH_TOL_M):
    """Exact 1-to-1 bijection from src_pts[i] -> dst_pts[j] within `tol` metres, else None."""
    n = len(src_pts)
    if n != len(dst_pts) or n == 0:
        return None
    if n <= 512:
        diff = src_pts[:, None, :] - dst_pts[None, :, :]
        d2 = np.sum(diff * diff, axis=2)
        idx = np.argmin(d2, axis=1)
        min_d2 = d2[np.arange(n), idx]
        if float(min_d2.max()) > tol * tol:
            return None
        vmap = idx.tolist()
        return vmap if len(set(vmap)) == n else None
    from scipy.spatial import cKDTree
    tree = cKDTree(dst_pts)
    dists, idx = tree.query(src_pts, k=1)
    if float(np.max(dists)) > tol:
        return None
    vmap = idx.tolist()
    return vmap if len(set(vmap)) == n else None


def _basis_from_vec_and_anchor(axis, anchor):
    u = axis / np.linalg.norm(axis)
    p = anchor - np.dot(anchor, u) * u
    pn = np.linalg.norm(p)
    if pn < 1e-9:
        return None
    v = p / pn
    w = np.cross(u, v)
    return np.stack([u, v, w], axis=1)


def _match_rigid(proto_pts, proto_tris_sorted, cand_pts, cand_tris):
    """Find exact proper rigid vertex mapping `cand_idx -> proto_idx` (det = +1, error <= 0.05 mm)."""
    if len(proto_pts) != len(cand_pts) or len(proto_tris_sorted) != len(cand_tris):
        return None
    pc = proto_pts - proto_pts.mean(axis=0)
    cc = cand_pts - cand_pts.mean(axis=0)
    if len(pc) < 3:
        return None
    ep, vp = np.linalg.eigh(pc.T @ pc)
    ec, vc = np.linalg.eigh(cc.T @ cc)
    scale = max(float(ep[-1]), 1e-12)
    if float(np.max(np.abs(ep - ec))) > 1e-3 * scale:
        return None

    # First handle distinct eigenvalues via proper signed axis flips (4 or 24 frames).
    distinct = (ep[1] - ep[0] > 1e-2 * scale) and (ep[2] - ep[1] > 1e-2 * scale)
    sign_flips = ((1, 1, 1), (1, -1, -1), (-1, 1, -1), (-1, -1, 1))
    perms = ((0, 1, 2),) if distinct else (
        (0, 1, 2), (0, 2, 1), (1, 0, 2), (1, 2, 0), (2, 0, 1), (2, 1, 0),
    )
    tried_bases = []
    for perm in perms:
        if any(abs(ep[i] - ec[perm[i]]) > 1e-2 * scale for i in range(3)):
            continue
        p_axes = vp[:, list(perm)]
        for s in ((1, 1, 1), (1, -1, -1), (-1, 1, -1), (-1, -1, 1),
                  (-1, 1, 1), (1, -1, 1), (1, 1, -1), (-1, -1, -1)):
            s_axes = p_axes * np.asarray(s, dtype=np.float64)[None, :]
            R = s_axes @ vc.T
            if np.linalg.det(R) < 0.0:
                continue
            tried_bases.append(R)

    for R in tried_bases:
        mapped = cc @ R.T
        vmap = _build_vert_map(mapped, pc)
        if vmap is not None and _tri_multiset(cand_tris, vmap) == proto_tris_sorted:
            return vmap

    # Continuous rotational symmetry fallback (cylinders / hex bolts rotated by arbitrary angle).
    # Pick unique axis (the eigenvalue farthest from the other two).
    gaps = [abs(ep[0] - ep[1]), abs(ep[1] - ep[2])]
    uniq_i = 0 if gaps[0] > gaps[1] else 2
    axis_p = vp[:, uniq_i]
    axis_c = vc[:, uniq_i]
    proj_p = pc @ axis_p
    perp_p = np.linalg.norm(pc - proj_p[:, None] * axis_p[None, :], axis=1)
    # Pick anchor vertex farthest from symmetry axis.
    p_anchor_i = int(np.argmax(perp_p))
    pr = float(perp_p[p_anchor_i])
    if pr < 1e-7:
        return None
    pz = float(proj_p[p_anchor_i])
    bp = _basis_from_vec_and_anchor(axis_p, pc[p_anchor_i])
    if bp is None:
        return None
    for sgn in (1.0, -1.0):
        ac = axis_c * sgn
        proj_c = cc @ ac
        perp_c = np.linalg.norm(cc - proj_c[:, None] * ac[None, :], axis=1)
        cands = np.where((np.abs(perp_c - pr) <= MATCH_TOL_M) & (np.abs(proj_c - pz) <= MATCH_TOL_M))[0]
        if len(cands) > 96:
            cands = cands[:96]
        for ci in cands:
            bc = _basis_from_vec_and_anchor(ac, cc[ci])
            if bc is None:
                continue
            R = bp @ bc.T
            if np.linalg.det(R) < 0.0:
                continue
            mapped = cc @ R.T
            vmap = _build_vert_map(mapped, pc)
            if vmap is not None and _tri_multiset(cand_tris, vmap) == proto_tris_sorted:
                return vmap
    return None


def _build_tri_map(proto_tris, cand_tris, vert_map):
    """Map clone tri index `ti` -> `(proto_tri_idx, (p_corner_for_c0, p_corner_for_c1, p_corner_for_c2))`."""
    lookup = {}
    for pti, (a, b, c) in enumerate(proto_tris):
        lookup[(a, b, c)] = (pti, (0, 1, 2))
        lookup[(b, c, a)] = (pti, (1, 2, 0))
        lookup[(c, a, b)] = (pti, (2, 0, 1))
    out = []
    for a, b, c in cand_tris:
        ma, mb, mc = vert_map[a], vert_map[b], vert_map[c]
        hit = lookup.get((ma, mb, mc))
        if hit is None:
            return None
        out.append([hit[0], list(hit[1])])
    return out


def _read_single_prim_geom(j, b, glb_mod, mesh_idx):
    mesh = j["meshes"][mesh_idx]
    prims = mesh.get("primitives") or []
    if len(prims) != 1:
        return None
    p = prims[0]
    if "indices" not in p or "POSITION" not in p.get("attributes", {}) or "material" not in p:
        return None
    pos = np.asarray(glb_mod.get(j, b, p["attributes"]["POSITION"]), dtype=np.float64)
    idx = np.asarray(glb_mod.get(j, b, p["indices"]), dtype=np.int64)
    if len(pos) < 3 or len(idx) < 3 or len(idx) % 3 != 0:
        return None
    tris = idx.reshape(-1, 3).tolist()
    mat_name = j["materials"][p["material"]]["name"]
    return mat_name, pos, tris


def _remove_nodes_from_gltf(j, drop_indices):
    """Remove leaf node indices from scene roots and parent children arrays while keeping all indices valid."""
    drop = set(drop_indices)
    for sc in j.get("scenes", []):
        if "nodes" in sc:
            sc["nodes"] = [i for i in sc["nodes"] if i not in drop]
    for ni, nd in enumerate(j.get("nodes", [])):
        if "children" in nd:
            nd["children"] = [i for i in nd["children"] if i not in drop]
        if ni in drop:
            nd.pop("mesh", None)


def prepare_pack_glb(src_glb, dst_glb, glb_mod):
    """Inspect `src_glb`, collapse rigidly identical small hardware nodes into prototypes, and write `dst_glb`.

    Returns dict:
      {
        "dedup_active": bool,
        "stats": {"groups": int, "cloned_parts": int, "saved_triangles": int},
        "clones": {clone_node_idx_str: {"proto_node_idx": int, "proto_name": str, "clone_name": str,
                                        "material": str, "proto_tri_world": [...], "tri_map": [...]}},
        "groups": {proto_name: [clone_names...]},
      }
    """
    j, b = glb_mod.read(src_glb)
    w = glb_mod.world(j)
    nodes = j.get("nodes", [])
    buckets = {}
    geom_cache = {}

    for ni, nd in enumerate(nodes):
        if "mesh" not in nd or nd.get("children"):
            continue
        mesh = j["meshes"][nd["mesh"]]
        name = nd.get("name") or mesh.get("name") or ""
        if not (_is_hardware_name(name) or _is_hardware_name(mesh.get("name") or "")):
            continue
        g = _read_single_prim_geom(j, b, glb_mod, nd["mesh"])
        if g is None:
            continue
        mat_name, pos, tris = g
        # Deduplicate vertices by quantized local position so split normals/UVs don't break canonical checks.
        qpos = np.round(pos * 1e5).astype(np.int64)
        uniq_map = {}
        uniq_pts = []
        v_remap = []
        for vi, qp in enumerate(qpos.tolist()):
            key = (qp[0], qp[1], qp[2])
            if key not in uniq_map:
                uniq_map[key] = len(uniq_pts)
                uniq_pts.append(pos[vi])
            v_remap.append(uniq_map[key])
        up = np.asarray(uniq_pts, dtype=np.float64)
        ut = [[v_remap[a], v_remap[b_i], v_remap[c]] for a, b_i, c in tris]
        wp = _transform_pts(w[ni], up)
        lo, hi = wp.min(axis=0), wp.max(axis=0)
        diag = float(np.linalg.norm(hi - lo))
        if diag > MAX_HARDWARE_DIAG_M:
            continue
        centered = wp - wp.mean(axis=0)
        _, sv, _ = np.linalg.svd(centered, full_matrices=False)
        sig = tuple(round(float(x) * 1000.0, 1) for x in sorted(sv))
        bkey = (mat_name, len(ut), len(up), sig)
        geom_cache[ni] = (mat_name, wp, ut, pos, tris, w[ni], name)
        buckets.setdefault(bkey, []).append(ni)

    clones = {}
    groups = {}
    saved_tris = 0

    for bkey, nidxs in buckets.items():
        if len(nidxs) < 2:
            continue
        protos = []  # [(proto_ni, proto_pts, proto_tris, proto_tris_sorted, proto_name, proto_mat)]
        for ni in nidxs:
            mat_name, wp, ut, raw_pos, raw_tris, wmat, cname = geom_cache[ni]
            ut_sorted = _tri_multiset(ut)
            matched_proto = None
            vmap = None
            for pinfo in protos:
                vm = _match_rigid(pinfo[1], pinfo[3], wp, ut)
                if vm is not None:
                    matched_proto = pinfo
                    vmap = vm
                    break
            if matched_proto is None:
                protos.append((ni, wp, ut, ut_sorted, cname, mat_name))
                continue
            p_ni, p_wp, p_ut, _, p_name, _ = matched_proto
            tmap = _build_tri_map(p_ut, ut, vmap)
            if tmap is None:
                protos.append((ni, wp, ut, ut_sorted, cname, mat_name))
                continue
            # Also store prototype's world-space triangle corner positions (matches bake.py retarget key).
            proto_tri_world = [
                [[round(float(x), 7) for x in p_wp[p_ut[pti][k]]] for k in range(3)]
                for pti, _ in tmap
            ]
            clones[str(ni)] = {
                "proto_node_idx": p_ni,
                "proto_name": p_name,
                "clone_name": cname,
                "material": mat_name,
                "tri_map": tmap,
                "proto_tri_world": proto_tri_world,
            }
            groups.setdefault(p_name, []).append(cname)
            saved_tris += len(raw_tris)

    plan = {
        "dedup_active": bool(clones),
        "stats": {
            "groups": len(groups),
            "cloned_parts": len(clones),
            "saved_triangles": saved_tris,
        },
        "clones": clones,
        "groups": groups,
    }
    if clones:
        drop = [int(k) for k in clones]
        _remove_nodes_from_gltf(j, drop)
        Path(dst_glb).parent.mkdir(parents=True, exist_ok=True)
        glb_mod.write(dst_glb, j, b)
    return plan
