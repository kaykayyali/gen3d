"""Where a model is worn, worked out from its shape alone: one picture per material and kind of wear, in the model's UVs.

  python wear.py uv.glb out_dir [--size 2048] [--worn 0.5]      (needs numpy, scipy, Pillow and the texture-bake skill)

One setting, `worn`: 0 is new, 0.5 is years of use, 1 is neglected. Everything else follows from the shape:

  edge      the surface turns sharply within the width of one chip. A tube turns as far, but slowly: it is no edge.
  foot      the lowest strip of the whole model, where boots and brooms meet it
  fastener  a small compact piece sitting on a larger one (bolt, screw, rivet): paint breaks around it
  handle    a slim piece of a hand's size that stands clear of the rest: worn smooth, and the paint around it soiled
  joint     where two pieces meet, and inner corners: water stays, dirt stays

Paint chips where these are strong and a 3D noise agrees. Rust starts at chips where water stays and runs down the surface
from there. Dirt lies low, in joints and on ledges. Lengths grow with the root of the model's size: a tag has 1 mm chips, a
tank 5 mm. Nothing depends on names, UVs or triangle count; the noise is read in space, so no seam shows. y is up (glTF).
"""
import argparse, json, os, sys, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
from PIL import Image
from scipy import ndimage, sparse
from scipy.sparse import csgraph
from scipy.spatial import ConvexHull, cKDTree

import glb, scrape                                          # the skill's reader and its UV raster; bake.py puts them on the path

KINDS = ("bare", "dirt", "polish", "rim", "rust", "stain")           # sorted: the skill asks for them in this order
DOWN = np.array([0.0, -1.0, 0.0])


def smooth(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-15)


def lengths(size):
    """A chip in metres for a model of this diagonal in metres."""
    return float(np.clip(0.0011 * (size / 0.1) ** 0.5, 0.0006, 0.009))


def fbm(x, cell, seed, octaves=3):
    """Noise at points x, mean 0, spread about 1, largest cells `cell` wide."""
    c = np.asarray(cell, float)
    if c.ndim == 1:
        c = c[:, None]
    v, a, s = 0, 1.0, 0
    for i in range(octaves):
        v = v + a * (scrape.noise(x / (c / 2.1 ** i) + 31.7 * (i + seed), np.random.default_rng(seed * 101 + i)) - .5)
        s += a * a; a *= .6
    return v / (.165 * s ** .5)


def _read_model(path):
    """Read glTF triangles grouped by material while preserving per-(node, primitive) region boundaries."""
    j, b = glb.read(path)
    w = glb.world(j)
    per_mat, reg_map = {}, {}
    for ni, nd in enumerate(j.get("nodes", [])):
        if "mesh" not in nd:
            continue
        m = np.array(w[ni], float)
        inv_m3 = np.linalg.inv(m[:3, :3])
        for pi, p in enumerate(j["meshes"][nd["mesh"]]["primitives"]):
            if p.get("mode", 4) != 4:
                continue
            a = p["attributes"]
            P = np.array(glb.get(j, b, a["POSITION"]), float)
            N = np.array(glb.get(j, b, a["NORMAL"]), float)
            U = np.array(glb.get(j, b, a["TEXCOORD_0"]), float) if "TEXCOORD_0" in a else np.zeros((len(P), 2), float)
            I = np.array(glb.get(j, b, p["indices"]), int).reshape(-1, 3) if "indices" in p else np.arange(len(P)).reshape(-1, 3)
            P = P @ m[:3, :3].T + m[:3, 3]
            N = N @ inv_m3
            N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-12)
            mat = j["materials"][p["material"]].get("name", f"material{p['material']}") if "material" in p else "(none)"
            Pt, Nt, Ut = P[I], N[I], U[I]
            rid = reg_map.setdefault((ni, pi), len(reg_map))
            per_mat.setdefault(mat, []).append((Pt, Nt, Ut, np.full(len(Pt), rid, dtype=np.int64)))
    tris, P_list, N_list, R_list, M_list = {}, [], [], [], []
    for mat, chunks in per_mat.items():
        Pt = np.concatenate([c[0] for c in chunks])
        Nt = np.concatenate([c[1] for c in chunks])
        Ut = np.concatenate([c[2] for c in chunks])
        Rt = np.concatenate([c[3] for c in chunks])
        tris[mat] = (Pt, Nt, Ut)
        P_list.append(Pt); N_list.append(Nt); R_list.append(Rt)
        M_list.extend([mat] * len(Pt))
    P_all = np.concatenate(P_list) if P_list else np.zeros((0, 3, 3), float)
    N_all = np.concatenate(N_list) if N_list else np.zeros((0, 3, 3), float)
    R_all = np.concatenate(R_list) if R_list else np.zeros(0, np.int64)
    return tris, P_all, N_all, R_all, np.array(M_list, dtype=object)


class Shape:
    """What the whole model says about each place on its surface, with region-local scale per component."""

    def __init__(self, path, seed=7):
        self.tris, self.P, self.N, self.tri_region, self.tri_mat = _read_model(path)
        P = self.P
        self.lo, self.hi = P.reshape(-1, 3).min(0), P.reshape(-1, 3).max(0)
        self.size = float(np.linalg.norm(self.hi - self.lo)); self.c = lengths(self.size)
        cr = np.cross(P[:, 1] - P[:, 0], P[:, 2] - P[:, 0])
        self.area = np.linalg.norm(cr, axis=1) / 2; self.fn = unit(cr)
        self.rng = np.random.default_rng(seed)
        self.pieces(); self.kinds(); self.cloud(); self.edges(); self.joints()
        self.hull = np.unique(np.round(ConvexHull(P.reshape(-1, 3)).equations, 5), axis=0)
        far = 10 * self.size
        self._edge_tree = cKDTree(np.c_[self.edge[0], self.edge[2] * far]) if len(self.edge[0]) else None
        self._inner_tree = cKDTree(np.c_[self.inner[0], self.inner[2] * far]) if len(self.inner[0]) else None
        bolt_pts = self.p[self.fastener[self.of]]
        self._bolt_tree = cKDTree(bolt_pts) if len(bolt_pts) else None
        held_pts = self.p[self.handle[self.of]]
        self._held_tree = cKDTree(held_pts) if len(held_pts) else None
        self._joint_tree = cKDTree(self.joint) if len(self.joint) else None

    def pieces(self):
        """Closed pieces: triangles that share corners within the same glTF node/primitive."""
        q = np.round(self.P.reshape(-1, 3) / 2e-5).astype(np.int64)
        reg = np.repeat(self.tri_region, 3)[:, None]
        k = np.hstack([reg, q])
        _, v = np.unique(k, axis=0, return_inverse=True); self.v = v = v.reshape(-1, 3)
        n = int(v.max()) + 1
        g = sparse.coo_matrix((np.ones(2 * len(v)), (np.r_[v[:, 0], v[:, 1]], np.r_[v[:, 1], v[:, 2]])), shape=(n, n))
        _, label = csgraph.connected_components(g, directed=False)
        _, self.piece = np.unique(label[v[:, 0]], return_inverse=True); self.count = int(self.piece.max()) + 1
        self.piece_area = np.bincount(self.piece, weights=self.area, minlength=self.count)
        self._tri_order = np.argsort(self.piece, kind="mergesort")
        piece_lo = np.full((self.count, 3), np.inf)
        piece_hi = np.full((self.count, 3), -np.inf)
        np.minimum.at(piece_lo, self.piece, self.P.min(axis=1))
        np.maximum.at(piece_hi, self.piece, self.P.max(axis=1))
        self.piece_size = np.linalg.norm(piece_hi - piece_lo, axis=1)
        first_idx = np.zeros(self.count, dtype=np.int64)
        first_idx[self.piece[::-1]] = np.arange(len(self.piece) - 1, -1, -1)
        self.piece_mat = self.tri_mat[first_idx]
        self.piece_c = np.array([lengths(sz) for sz in self.piece_size], float)
        self.region_size = self.piece_size.copy()
        self.region_c = self.piece_c.copy()
        self.c_max = float(self.region_c.max()) if self.count else self.c

    def _sample_pieces(self, c_per_piece, min_per_piece=48, min_total=20_000, max_total=220_000):
        """Sample surface points per piece at local density `c_per_piece`, bounded globally."""
        eff_min = min(min_per_piece, max(4, max_total // (4 * max(self.count, 1))))
        raw = np.maximum(eff_min, np.round(self.piece_area / (0.8 * c_per_piece) ** 2).astype(int))
        tot = int(raw.sum())
        if tot > max_total:
            scale = max_total / max(tot, 1)
            counts = np.maximum(eff_min, np.round(raw * scale).astype(int))
        elif tot < min_total:
            scale = min_total / max(tot, 1)
            counts = np.maximum(eff_min, np.round(raw * scale).astype(int))
        else:
            counts = raw
        order = self._tri_order
        p_sorted = self.piece[order]
        starts = np.searchsorted(p_sorted, np.arange(self.count))
        ends = np.append(starts[1:], len(order))
        p_l, q_l, of_l, step_p = [], [], [], np.zeros(self.count, float)
        for i in range(self.count):
            idx = order[starts[i]:ends[i]]
            ni = int(counts[i])
            areas = self.area[idx]
            tot_a = float(areas.sum())
            step_p[i] = float((tot_a / max(ni, 1)) ** 0.5)
            if tot_a <= 0:
                t = np.repeat(idx[:1], ni)
            else:
                t = idx[np.searchsorted(np.cumsum(areas), (np.arange(ni) + self.rng.random(ni)) * tot_a / ni).clip(0, len(idx) - 1)]
            r1, r2 = np.sqrt(self.rng.random(ni)), self.rng.random(ni)
            b = np.stack([1 - r1, r1 * (1 - r2), r1 * r2], 1)[:, :, None]
            p_l.append((self.P[t] * b).sum(1))
            q_l.append(unit((self.N[t] * b).sum(1)))
            of_l.append(np.full(ni, i, dtype=int))
        return np.vstack(p_l), np.vstack(q_l), np.concatenate(of_l), step_p

    def cloud(self):
        """Points spread over the surface at each region's own scale."""
        self.p, self.q, self.of, self.region_step = self._sample_pieces(self.region_c)
        self.step = float((self.area.sum() / max(len(self.p), 1)) ** .5)
        self.p_step = self.region_step[self.of]
        self.p_c = self.region_c[self.of]
        self.p_mat = self.piece_mat[self.of]
        self.tree = cKDTree(self.p)

    def edges(self):
        """Points along real edges and inner corners, with how sharp they are."""
        v, P, fn = self.v, self.P, self.fn
        e = np.sort(np.concatenate([v[:, [0, 1]], v[:, [1, 2]], v[:, [2, 0]]]), 1); t = np.tile(np.arange(len(v)), 3)
        a, b = np.concatenate([P[:, 0], P[:, 1], P[:, 2]]), np.concatenate([P[:, 1], P[:, 2], P[:, 0]])
        o = np.lexsort(e.T[::-1]); e, t, a, b = e[o], t[o], a[o], b[o]
        s = np.nonzero((e[1:] == e[:-1]).all(1))[0]; t1, t2, a, b = t[s], t[s + 1], a[s], b[s]
        n1, n2 = fn[t1], fn[t2]
        angle = np.degrees(np.arccos(np.clip((n1 * n2).sum(1), -1, 1)))
        out = ((P[t2].mean(1) - P[t1].mean(1)) * n1).sum(1) < 0                                        # convex: the other side falls away
        keep = angle > 8; n1, n2, a, b, out, t1 = n1[keep], n2[keep], a[keep], b[keep], out[keep], t1[keep]
        c_edge = self.region_c[self.piece[t1]]
        k = np.ceil(np.linalg.norm(b - a, axis=1) / (.6 * c_edge)).astype(int).clip(1, 4000); i = np.repeat(np.arange(len(k)), k)
        f = (np.arange(len(i)) - np.repeat(np.cumsum(k) - k, k) + .5) / k[i]
        x = a[i] + (b - a)[i] * f[:, None]; pc = self.piece[t1][i]; out = out[i]; n1, n2 = n1[i], n2[i]
        self.edge = self.turning(x[out], n1[out], n2[out], pc[out]); self.inner = self.turning(x[~out], n1[~out], n2[~out], pc[~out])

    def turning(self, x, n1, n2, pc):
        """How far the surface turns within one chip's width of each point, on the same piece; 30 degrees is none, 60 is all."""
        if not len(x):
            return np.zeros((0, 3)), np.zeros(0), np.zeros(0, int)
        d, j = cKDTree(np.c_[x, pc * 10 * self.size]).query(np.c_[x, pc * 10 * self.size], k=min(24, len(x)), distance_upper_bound=.9 * self.c_max, workers=-1)
        d, j = d.reshape(len(x), -1), j.reshape(len(x), -1)
        ok = np.isfinite(d) & (d <= .9 * self.region_c[pc][:, None])
        j = np.where(ok, j, 0); low = (n1 * n2).sum(1)
        for m in (n1, n2):
            for k in (n1, n2):
                low = np.minimum(low, np.where(ok, np.einsum("nc,nkc->nk", m, k[j]), 1).min(1))
        s = smooth(np.degrees(np.arccos(np.clip(low, -1, 1))), 30, 60)
        return x[s > .02], s[s > .02], pc[s > .02]

    def joints(self):
        """Per cloud point, the distance to the nearest other piece."""
        r = 6 * self.c_max; self.gap = np.full(len(self.p), np.inf)
        d, j = self.tree.query(self.p, k=min(48, len(self.p)), distance_upper_bound=r, workers=-1); ok = np.isfinite(d)
        j_safe = np.where(ok, j, 0)
        other = ok & (self.of[j_safe] != self.of[:, None]) & (d <= 6 * self.p_c[:, None])
        self.gap = np.where(other, d, np.inf).min(1)
        best_j = np.argmin(np.where(other, d, np.inf), axis=1)
        other_step = self.p_step[j_safe[np.arange(len(self.p)), best_j]]
        self.joint = self.p[self.gap < 1.3 * np.maximum(self.p_step, other_step)]

    def kinds(self):
        """Fasteners and handles, by size, slimness and how they sit; inherits host piece's scale."""
        self.fastener, self.handle = np.zeros(self.count, bool), np.zeros(self.count, bool)
        if self.count <= 1:
            return
        c_init = np.array([lengths(max(sz, 0.1)) for sz in self.piece_size], float)
        p0, _, of0, step0 = self._sample_pieces(c_init, min_per_piece=48, min_total=15_000, max_total=140_000)
        p0_tree = cKDTree(p0)
        p0_ord = np.argsort(of0, kind="mergesort")
        p0_sorted = of0[p0_ord]
        p0_starts = np.searchsorted(p0_sorted, np.arange(self.count))
        p0_ends = np.append(p0_starts[1:], len(p0_ord))
        tri_ord = self._tri_order
        tri_sorted = self.piece[tri_ord]
        tri_starts = np.searchsorted(tri_sorted, np.arange(self.count))
        tri_ends = np.append(tri_starts[1:], len(tri_ord))
        cr_all = np.cross(self.P[:, 1] - self.P[:, 0], self.P[:, 2] - self.P[:, 0])
        host = np.full(self.count, -1, dtype=int)
        k_q = min(64, len(p0))
        for i in range(self.count):
            t_idx = tri_ord[tri_starts[i]:tri_ends[i]]
            x = self.P[t_idx].reshape(-1, 3); mid = x.mean(0)
            area, vol = self.piece_area[i], abs(((self.P[t_idx][:, 0] - mid) * cr_all[t_idx]).sum()) / 6
            w = np.sort(np.linalg.svd(x - mid, full_matrices=False)[2] @ (x - mid).T, axis=1); w = np.sort(np.ptp(w, axis=1))
            if w[2] >= .5:
                continue
            mine = p0[p0_ord[p0_starts[i]:p0_ends[i]]]
            pts_q = mine[:: max(1, len(mine) // 400)] if len(mine) else x[:1]
            d, j = p0_tree.query(pts_q, k=k_q)
            d = d.reshape(len(pts_q), -1); j = j.reshape(len(pts_q), -1)
            other = of0[j] != i
            all_self = ~other.any(axis=1)
            need_fb = not other.any()
            if not need_fb:
                d_other = np.where(other, d, np.inf)
                d_min = float(d_other.min())
                if all_self.any() and float(d[all_self, -1].min()) < d_min:
                    need_fb = True
            if need_fb:
                rest_mask = of0 != i
                if not rest_mask.any():
                    continue
                rest = p0[rest_mask]; rest_of = of0[rest_mask]
                d_fb, j_fb = cKDTree(rest).query(pts_q, k=min(16, len(rest)))
                d_fb = d_fb.reshape(len(pts_q), -1); j_fb = j_fb.reshape(len(pts_q), -1)
                d_min = float(d_fb[:, 0].min())
                near_h = rest_of[j_fb]
                cand = np.unique(near_h[d_fb < np.maximum(d_min + 0.004, 2.5 * np.maximum(step0[i], step0[near_h]))])
                h_piece = int(max(cand, key=lambda h: self.piece_size[h])) if len(cand) else int(rest_of[j_fb[int(np.argmin(d_fb[:, 0])), 0]])
                med_d = float(np.median(d_fb[:, 0]))
            else:
                best_col = np.argmin(d_other, axis=1)
                d_nearest_per_q = d_other[np.arange(len(pts_q)), best_col]
                j_nearest_per_q = j[np.arange(len(pts_q)), best_col]
                near_h = of0[j]
                cand = np.unique(near_h[other & (d < np.maximum(d_min + 0.004, 2.5 * np.maximum(step0[i], step0[near_h])))])
                h_piece = int(max(cand, key=lambda h: self.piece_size[h])) if len(cand) else int(of0[j_nearest_per_q[int(np.argmin(d_nearest_per_q))]])
                med_d = float(np.median(d_nearest_per_q))
            host[i] = h_piece
            host_sz = max(self.piece_size[h_piece], self.piece_size[i])
            local_step = max(step0[i], step0[h_piece])
            slim = 4 * vol / max(area, 1e-12)
            self.fastener[i] = w[2] < min(.07, .12 * host_sz) and w[1] > .35 * w[2] and d_min < 2.2 * local_step
            self.handle[i] = not self.fastener[i] and .004 < slim < .045 and .05 < w[2] < .5 and w[2] > 4 * slim and med_d > .8 * slim and d_min < 3.2 * local_step
        # Fasteners and handles inherit their non-fastener/non-handle host's scale (one hop through fastener feet if needed)
        for _ in range(2):
            for i in range(self.count):
                if (self.fastener[i] or self.handle[i]) and host[i] >= 0 and self.region_size[host[i]] > self.region_size[i]:
                    self.region_size[i] = self.region_size[host[i]]
                    self.region_c[i] = lengths(self.region_size[i])
        self.c_max = float(self.region_c.max())

    # ---- fields, read at any points of the surface

    def near(self, x, pts, reach, value=None, tree=None, workers=-1):
        """1 at the points, falling to 0 over about `reach`; times each point's value."""
        if not len(pts) or not len(x):
            return np.zeros(len(x), np.float32)
        reach_arr = np.asarray(reach, float)
        max_r = float(reach_arr.max()) if reach_arr.ndim else float(reach_arr)
        t = tree if tree is not None else cKDTree(pts)
        d, j = t.query(x, distance_upper_bound=5 * max_r, workers=workers)
        ok = np.isfinite(d) & (d <= 5 * reach_arr)
        r = np.where(ok, np.exp(-np.where(ok, d, 0) / np.maximum(reach_arr, 1e-12)), 0)
        return (r if value is None else r * value[np.where(ok, j, 0)]).astype(np.float32)

    def outer(self, x, n, r_size=None):
        """1 on the outside of the whole model, less where the model itself is in the way."""
        x32 = np.asarray(x, np.float32)
        n32 = np.asarray(n, np.float32)
        far = np.full(len(x32), np.inf, dtype=np.float32)
        hull = self.hull if len(self.hull) < 400 else self.hull[:: len(self.hull) // 400 + 1]
        hn = np.ascontiguousarray(hull[:, :3].T, dtype=np.float32)
        hd = hull[:, 3].astype(np.float32)
        for i in range(0, len(hull), 32):
            sl = slice(i, i + 32)
            c = n32 @ hn[:, sl]
            d = -(x32 @ hn[:, sl] + hd[sl])
            np.maximum(d, 0.0, out=d)
            ok = c > .05
            cand = np.where(ok, d / np.where(ok, c, 1.0), np.inf)
            far = np.minimum(far, cand.min(axis=1))
        sz = np.asarray(self.size if r_size is None else r_size, np.float32)
        return (.35 + .65 * np.exp(-far / (.08 * np.maximum(sz, 1e-6)))).astype(np.float32)

    def look(self, x, n, pc, workers=-1, fields=None):
        """The fields at points x with normals n on pieces pc."""
        c = self.region_c[pc]
        r_size = self.region_size[pc]
        model_h = max(float(self.hi[1] - self.lo[1]), 0.04)
        h_scale = np.minimum(r_size, model_h)
        far = 10 * self.size
        need = fields
        want = lambda k: need is None or k in need
        own = lambda s, tr, reach: self.near(np.c_[x, pc * far], np.c_[s[0], s[2] * far], reach, s[1], tree=tr, workers=workers)      # an edge wears its own piece only
        f = {"_c": c}
        if want("edge"): f["edge"] = own(self.edge, self._edge_tree, 1.5 * c)
        if want("inner"): f["inner"] = own(self.inner, self._inner_tree, 1.6 * c)
        if want("foot"): f["foot"] = np.exp(-(x[:, 1] - self.lo[1]) / (.022 * np.maximum(h_scale, 1e-6)))
        if want("bolt"): f["bolt"] = np.maximum(self.near(x, self.p[self.fastener[self.of]], 1.3 * c, tree=self._bolt_tree, workers=workers), 0)
        if want("held"): f["held"] = np.maximum(self.near(x, self.p[self.handle[self.of]], .022, tree=self._held_tree, workers=workers), 0)
        if want("handle"): f["handle"] = self.handle[pc].astype(np.float32)
        if want("joint"): f["joint"] = self.near(x, self.joint, 1.6 * c, tree=self._joint_tree, workers=workers)
        if want("ledge"): f["ledge"] = smooth(n[:, 1], .55, .95)
        if want("under"): f["under"] = smooth(-n[:, 1], .55, .95)
        if want("low"): f["low"] = np.exp(-(x[:, 1] - self.lo[1]) / (.16 * np.maximum(h_scale, 1e-6)))
        if want("outer"): f["outer"] = self.outer(x, n, r_size)
        return f

    def chips(self, x, f, worn):
        """Above 0 the paint is gone; the number is how far inside the chip, in noise units."""
        c = f.get("_c", self.c)
        c_chip = np.minimum(c, 0.0022)
        press = 2.7 * f["edge"] * f["outer"] + 2.1 * f["foot"] * f["outer"] + 1.6 * f["bolt"] + 1.3 * f["handle"] + .7 * f["held"] + .9 * f["joint"] + 1.1 * f["inner"] + 1.0 * f["low"]
        n = .62 * fbm(x, 12 * c_chip, 1, 2) + .62 * fbm(x, 3.6 * c_chip, 2, 3)
        return np.minimum(press, 3.4) + n - (4.45 - 2.4 * worn)


def runs(s, worn):
    """Rust running down from chips where water stays: points along each run, their strength and width."""
    f = s.look(s.p, s.q, s.of); h = s.chips(s.p, f, worn)
    wet = f["joint"] + f["bolt"] + .8 * f["inner"] + .5 * f["edge"] + .7 * f["under"]
    start = np.nonzero((h > -.45) & (wet > .3))[0]; s.rng.shuffle(start); picked = []
    if len(start):                                          # not two runs within a few chips of each other
        t = cKDTree(s.p[start]); free = np.ones(len(start), bool)
        for i in range(len(start)):
            if free[i]:
                picked.append(start[i]); free[t.query_ball_point(s.p[start[i]], 6 * s.p_c[start[i]])] = False
    picked = np.array(picked, int); picked = picked[s.rng.random(len(picked)) < .3 + .7 * worn]
    if not len(picked):
        return np.zeros((0, 3)), np.zeros(0), np.zeros(0)
    x, n = s.p[picked].copy(), s.q[picked].copy()
    pc_pick = s.of[picked]
    c_pick = s.region_c[pc_pick]
    sz_pick = s.region_size[pc_pick]
    hop_pick = 1.1 * s.region_step[pc_pick]
    power = (.55 + .45 * s.rng.random(len(x))) * np.clip(wet[picked], .4, 1)
    reach = sz_pick * (.06 + .24 * worn) * s.rng.random(len(x)) ** 1.6 + 6 * c_pick; gone, live, out = np.zeros(len(x)), np.ones(len(x), bool), []
    side = s.rng.normal(0, .12, len(x))
    while live.any():
        out.append((x[live].copy(), (power * np.clip(1 - gone / reach, 0, 1) ** .8)[live], (c_pick * (.6 + .9 * power) * (1 - .5 * gone / reach))[live]))
        along = DOWN - (n @ DOWN)[:, None] * n; steep = np.linalg.norm(along, axis=1); along = unit(along)
        side = .8 * side + s.rng.normal(0, .05, len(x)); y = x + hop_pick[:, None] * (along + side[:, None] * np.cross(n, along))
        d, j = s.tree.query(y, k=4, workers=-1); m = unit((s.q[j] / (d + .1 * s.p_step[j])[..., None]).sum(1)); o = s.p[j[:, 0]]
        y = y - ((y - o) * m).sum(1)[:, None] * m; gone = gone + hop_pick
        live &= (steep > .12) & (d[:, 0] < 1.8 * s.p_step[j[:, 0]]) & (y[:, 1] < x[:, 1] + .1 * hop_pick) & (gone < .98 * reach)
        x, n = np.where(live[:, None], y, x), np.where(live[:, None], m, n)
    return tuple(np.concatenate(z) for z in zip(*out))


def paint(s, x, n, pc, worn, run, only_kinds=None, run_tree=None, workers=-1, raw_chips=False):
    """The kinds of wear at points x, 0 to 1 each (or raw pre-threshold float chip field when raw_chips=True)."""
    want = set(KINDS) if only_kinds is None else set(only_kinds)
    if not len(x) or not want:
        z = np.zeros(0, float)
        return {k: z for k in KINDS if k in want}
    need_chips = bool(want & {"bare", "rim", "rust", "stain"})
    fields = set()
    if need_chips:
        fields |= {"edge", "inner", "foot", "bolt", "handle", "held", "joint", "low", "outer"}
    if "dirt" in want:
        fields |= {"joint", "inner", "ledge", "low", "held", "handle"}
        if s.fastener[pc].any():
            fields.add("outer")
    if "polish" in want:
        fields |= {"edge", "outer", "handle"}
    f = s.look(x, n, pc, workers=workers, fields=fields); c = s.region_c[pc]
    out = {}
    h = s.chips(x, f, worn) if need_chips else None
    if "bare" in want:
        if raw_chips:
            out["bare"] = np.clip((h + 2.5) / 5.0, 0.0, 1.0)
        else:
            out["bare"] = smooth(h + .25 * fbm(x, 2.0 * np.minimum(c, 0.0022), 4, 2), .47, .53)
    if "rim" in want:
        if raw_chips:
            out["rim"] = np.clip((h + 2.5) / 5.0, 0.0, 1.0)
        else:
            out["rim"] = smooth(h, -.26, -.14)             # a chip: primer round it, rust in it, dark metal at its heart
    need_rust_stain = bool(want & {"rust", "stain"})
    drip = wash = 0
    if need_rust_stain and len(run[0]):
        rt = run_tree if run_tree is not None else cKDTree(run[0])
        d, j = rt.query(x, k=6, distance_upper_bound=7 * float(c.max()), workers=workers)
        ok = np.isfinite(d) & (d <= 7 * c[:, None]); j = np.where(ok, j, 0); d = np.where(ok, d, 1)
        if "rust" in want:
            drip = np.where(ok, run[1][j] * np.exp(-(d / run[2][j]) ** 2), 0).max(1)
        if "stain" in want:
            wash = np.where(ok, run[1][j] * np.exp(-(d / (3.2 * run[2][j])) ** 2), 0).max(1)
    if "rust" in want:
        rust = .75 * smooth(h, -.9, .5) * smooth(fbm(x, 6 * c, 5, 2), -.9, 1.2) * np.clip(.35 + f["joint"] + f["bolt"] + f["foot"] + f["inner"], 0, 1)
        rust = np.maximum(np.maximum(rust, smooth(h, -.05, .05)), .55 * f["foot"] * worn * smooth(fbm(x, 9 * c, 6, 3), -.6, 1.4))
        if len(run[0]):
            rust = np.maximum(rust, drip * np.clip(.75 + .22 * fbm(x, 3 * c, 8, 2), 0, 1))
        out["rust"] = np.clip(rust, 0, 1) * min(1, .5 + worn)
    cloud = fbm(x * np.array([1, .45, 1]), 40 * c, 9, 3) if (want & {"stain", "dirt"}) else None
    if "stain" in want:
        halo = smooth(h, -2.0, .2) * smooth(fbm(x, 11 * c, 12, 3), -1.6, .8) * np.clip(.45 + f["joint"] + f["bolt"] + f["foot"] + f["inner"] + .6 * f["edge"], 0, 1)
        old = smooth(cloud, .1, 1.8) * (.18 + .5 * f["low"])
        out["stain"] = np.clip(np.maximum(.95 * halo, .95 * wash) + 2.6 * old * worn, 0, 1) * np.clip(.8 + .25 * fbm(x, 8 * c, 13, 3), 0, 1) * min(1, .5 + worn)
    if "dirt" in want:
        dirt = .75 * f["joint"] + .75 * f["inner"] + .4 * f["ledge"] + .34 * f["low"] * np.clip(.6 + .4 * cloud, 0, 1.5) + .3 * f["held"] * (1 - f["handle"]) + .06 * np.clip(.5 + cloud, 0, 1.5)
        if s.fastener[pc].any():
            dirt = dirt * (1.0 - 0.65 * s.fastener[pc] * f["outer"])
        out["dirt"] = np.clip(dirt * (.35 + 1.1 * worn) * np.clip(.8 + .25 * fbm(x, 7 * c, 10, 3), 0, 1.4), 0, 1)
    if "polish" in want:
        out["polish"] = np.clip(.9 * f["edge"] * f["outer"] + .8 * f["handle"], 0, 1) * np.clip(.7 + .3 * fbm(x, 5 * c, 11, 2), 0, 1) * min(1, .4 + worn)
    return out


def masks(path, out_dir, size=2048, worn=0.5, seed=7, only=None, report=None, only_kinds=None):
    """Writes <material>_<kind>.png for every material and requested kind; returns {kind: {material: (file, share)}}."""
    if only_kinds is not None:
        check_mats = list(only) if only is not None else (list(only_kinds.keys()) if isinstance(only_kinds, dict) else None)
        if check_mats is not None and not any((only_kinds.get(m, ()) if isinstance(only_kinds, dict) else only_kinds) for m in check_mats):
            return {k: {} for k in KINDS}
        if not isinstance(only_kinds, dict) and not only_kinds:
            return {k: {} for k in KINDS}
    s = Shape(path, seed)
    def kinds_for(m):
        if only_kinds is None:
            return KINDS
        req = only_kinds.get(m, ()) if isinstance(only_kinds, dict) else only_kinds
        return tuple(k for k in KINDS if k in req)
    selected_mats = [m for m in s.tris if (only is None or m in only)]
    active_mats = [(m, kinds_for(m)) for m in selected_mats]
    active_mats = [(m, ks) for m, ks in active_mats if ks]
    need_runs = any(k in ("rust", "stain") for _, ks in active_mats for k in ks)
    run = runs(s, worn) if need_runs else (np.zeros((0, 3)), np.zeros(0), np.zeros(0))
    run_tree = cKDTree(run[0]) if len(run[0]) else None
    done = {k: {} for k in KINDS}

    max_wear_size = int(os.environ.get("GEN3D_WEAR_MAX_SIZE", "1024"))
    work_size = max_wear_size if (max_wear_size > 0 and size > max_wear_size) else size

    def _full_res_fine_noise(sz, seed):
        rng = np.random.default_rng(seed)
        fy = np.fft.fftfreq(sz)[:, None] * sz
        fx = np.fft.fftfreq(sz)[None, :] * sz
        r = np.sqrt(fx * fx + fy * fy)
        lo_f, hi_f = max(8.0, sz / 16.0), max(32.0, sz / 3.0)
        amp = np.where((r >= lo_f) & (r <= hi_f), 1.0 / np.maximum(r, 1.0) ** 0.9, 0.0)
        ph = rng.uniform(0.0, 2.0 * np.pi, (sz, sz))
        fld = np.fft.ifft2(amp * (np.cos(ph) + 1j * np.sin(ph))).real.astype(np.float32)
        fld -= fld.mean()
        return fld / max(float(fld.std()), 1e-6)

    def process_material(item, workers):
        m, ks = item
        t = s.tris[m]
        mat_idx = np.nonzero(s.p_mat == m)[0]
        if not len(mat_idx):
            mat_idx = np.arange(len(s.p))
        mat_step = float(np.median(s.p_step[mat_idx]))
        lift = cKDTree(np.c_[s.p[mat_idx], s.q[mat_idx] * 3 * mat_step])
        upsample = work_size != size
        at, x, n = scrape.texels(*t, work_size)
        got = {k: np.empty(len(at), np.float32 if (upsample and k in ("bare", "rim")) else np.uint8) for k in ks}
        for i in range(0, len(at), 600_000):
            j = slice(i, i + 600_000); a, b = x[j].astype(float), unit(n[j].astype(float))
            pc = s.of[mat_idx[lift.query(np.c_[a, b * 3 * mat_step], workers=workers)[1]]]
            painted = paint(s, a, b, pc, worn, run, only_kinds=ks, run_tree=run_tree, workers=workers, raw_chips=upsample)
            for k in ks:
                if upsample and k in ("bare", "rim"):
                    got[k][j] = painted[k].astype(np.float32)
                else:
                    got[k][j] = np.round(255 * painted[k])
        mine = np.zeros(work_size * work_size, bool); mine[at] = True
        near = ndimage.distance_transform_edt(~mine.reshape(work_size, work_size), return_distances=False, return_indices=True)
        res = []
        fine = None
        for k in ks:
            v = got[k]
            f = Path(out_dir) / f"{m}_{k}.png"
            if upsample and k in ("bare", "rim"):
                if fine is None:
                    fine = 0.16 * _full_res_fine_noise(size, seed + (hash(m) & 0xFFFF))
                im_f = np.zeros(work_size * work_size, np.float32); im_f[at] = v
                pad_f = im_f.reshape(work_size, work_size)[near[0], near[1]]
                up_f = np.asarray(Image.fromarray(pad_f, mode="F").resize((size, size), Image.Resampling.BILINEAR), dtype=np.float32)
                h_up = up_f * 5.0 - 2.5
                if k == "bare":
                    mask_f = smooth(h_up + fine, 0.47, 0.53)
                else:
                    mask_f = smooth(h_up + 0.5 * fine, -0.26, -0.14)
                out_u8 = np.round(mask_f * 255.0).astype(np.uint8)
                Image.fromarray(out_u8).save(f)
                mine_up = np.asarray(Image.fromarray(mine.reshape(work_size, work_size).astype(np.uint8) * 255).resize((size, size), Image.Resampling.NEAREST)) > 127
                share = float(mask_f[mine_up].mean()) if mine_up.any() else float(mask_f.mean())
            else:
                im = np.zeros(work_size * work_size, np.uint8); im[at] = v
                padded = Image.fromarray(im.reshape(work_size, work_size)[near[0], near[1]])
                if upsample:
                    padded = padded.resize((size, size), Image.Resampling.BILINEAR)
                padded.save(f)
                share = float(v.mean() / 255)
            res.append((k, m, f, share))
        return res

    # Sequential per-material execution with cKDTree(workers=-1) avoids Windows C-extension/scipy
    # thread-safety races and bounds peak DRAM to one material's 2048x2048 buffers at a time.
    wear_workers = max(1, int(os.environ.get("GEN3D_WEAR_WORKERS", "1")))
    if wear_workers > 1 and len(active_mats) > 1:
        max_w = min(len(active_mats), wear_workers)
        with ThreadPoolExecutor(max_workers=max_w) as pool:
            results = list(pool.map(lambda item: process_material(item, 1), active_mats))
    else:
        results = [process_material(item, -1) for item in active_mats]
    for res in results:
        for k, m, f, share in res:
            done[k][m] = (f, share)
    if report is not None:
        report.update(size_mm=round(s.size * 1000), chip_mm=round(s.c * 1000, 2), pieces=s.count, fasteners=int(s.fastener.sum()), handles=int(s.handle.sum()), runs=int((run[1] > 0).sum()))
    return done


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("glb"); ap.add_argument("out"); ap.add_argument("--size", type=int, default=2048); ap.add_argument("--worn", type=float, default=0.5)
    a = ap.parse_args(); t = time.time(); Path(a.out).mkdir(parents=True, exist_ok=True); r = {}
    d = masks(a.glb, a.out, a.size, a.worn, report=r)
    print(json.dumps({**r, "share": {m: {k: round(d[k][m][1], 3) for k in KINDS} for m in d["bare"]}, "seconds": round(time.time() - t, 1)}))
