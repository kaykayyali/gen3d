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
import argparse, json, sys, time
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
    v, a, s = 0, 1.0, 0
    for i in range(octaves):
        v = v + a * (scrape.noise(x / (cell / 2.1 ** i) + 31.7 * (i + seed), np.random.default_rng(seed * 101 + i)) - .5)
        s += a * a; a *= .6
    return v / (.165 * s ** .5)


class Shape:
    """What the whole model says about each place on its surface."""

    def __init__(self, path, seed=7):
        self.tris = scrape.triangles(path)                  # per material: corners, normals, UVs
        self.P, self.N = (np.concatenate([t[i] for t in self.tris.values()]) for i in (0, 1))
        P = self.P
        self.lo, self.hi = P.reshape(-1, 3).min(0), P.reshape(-1, 3).max(0)
        self.size = float(np.linalg.norm(self.hi - self.lo)); self.c = lengths(self.size)
        cr = np.cross(P[:, 1] - P[:, 0], P[:, 2] - P[:, 0])
        self.area = np.linalg.norm(cr, axis=1) / 2; self.fn = unit(cr)
        self.rng = np.random.default_rng(seed)
        self.pieces(); self.cloud(); self.edges(); self.joints(); self.kinds()
        self.hull = np.unique(np.round(ConvexHull(P.reshape(-1, 3)).equations, 5), axis=0)

    def pieces(self):
        """Closed pieces: triangles that share corners."""
        k = np.round(self.P.reshape(-1, 3) / 2e-5).astype(np.int64)
        _, v = np.unique(k, axis=0, return_inverse=True); self.v = v = v.reshape(-1, 3)
        n = int(v.max()) + 1
        g = sparse.coo_matrix((np.ones(2 * len(v)), (np.r_[v[:, 0], v[:, 1]], np.r_[v[:, 1], v[:, 2]])), shape=(n, n))
        _, label = csgraph.connected_components(g, directed=False)
        _, self.piece = np.unique(label[v[:, 0]], return_inverse=True); self.count = int(self.piece.max()) + 1

    def cloud(self):
        """Points spread evenly over the surface."""
        n = int(np.clip(self.area.sum() / (.8 * self.c) ** 2, 20_000, 220_000)); self.step = float((self.area.sum() / n) ** .5)
        t = np.searchsorted(np.cumsum(self.area), (np.arange(n) + self.rng.random(n)) * self.area.sum() / n).clip(0, len(self.area) - 1)
        r1, r2 = np.sqrt(self.rng.random(n)), self.rng.random(n)
        b = np.stack([1 - r1, r1 * (1 - r2), r1 * r2], 1)[:, :, None]
        self.p, self.q, self.of = (self.P[t] * b).sum(1), unit((self.N[t] * b).sum(1)), self.piece[t]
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
        k = np.ceil(np.linalg.norm(b - a, axis=1) / (.6 * self.c)).astype(int).clip(1, 4000); i = np.repeat(np.arange(len(k)), k)
        f = (np.arange(len(i)) - np.repeat(np.cumsum(k) - k, k) + .5) / k[i]
        x = a[i] + (b - a)[i] * f[:, None]; pc = self.piece[t1][i]; out = out[i]; n1, n2 = n1[i], n2[i]
        self.edge = self.turning(x[out], n1[out], n2[out], pc[out]); self.inner = self.turning(x[~out], n1[~out], n2[~out], pc[~out])

    def turning(self, x, n1, n2, pc):
        """How far the surface turns within one chip's width of each point, on the same piece; 30 degrees is none, 60 is all."""
        if not len(x):
            return np.zeros((0, 3)), np.zeros(0), np.zeros(0, int)
        d, j = cKDTree(np.c_[x, pc * 10 * self.size]).query(np.c_[x, pc * 10 * self.size], k=min(24, len(x)), distance_upper_bound=.9 * self.c, workers=-1)
        d, j = d.reshape(len(x), -1), j.reshape(len(x), -1); ok = np.isfinite(d); j = np.where(ok, j, 0); low = (n1 * n2).sum(1)
        for m in (n1, n2):
            for k in (n1, n2):
                low = np.minimum(low, np.where(ok, np.einsum("nc,nkc->nk", m, k[j]), 1).min(1))
        s = smooth(np.degrees(np.arccos(np.clip(low, -1, 1))), 30, 60)
        return x[s > .02], s[s > .02], pc[s > .02]

    def joints(self):
        """Per cloud point, the distance to the nearest other piece."""
        r = 6 * self.c; self.gap = np.full(len(self.p), np.inf)
        d, j = self.tree.query(self.p, k=min(48, len(self.p)), distance_upper_bound=r, workers=-1); ok = np.isfinite(d)
        other = ok & (self.of[np.where(ok, j, 0)] != self.of[:, None])
        self.gap = np.where(other, d, np.inf).min(1)
        self.joint = self.p[self.gap < 1.3 * self.step]

    def kinds(self):
        """Fasteners and handles, by size, slimness and how they sit."""
        self.fastener, self.handle = np.zeros(self.count, bool), np.zeros(self.count, bool)
        P, cr = self.P, np.cross(self.P[:, 1] - self.P[:, 0], self.P[:, 2] - self.P[:, 0])
        for i in range(self.count if self.count > 1 else 0):
            m = self.piece == i; x = P[m].reshape(-1, 3); mid = x.mean(0)
            area, vol = self.area[m].sum(), abs(((P[m][:, 0] - mid) * cr[m]).sum()) / 6
            w = np.sort(np.linalg.svd(x - mid, full_matrices=False)[2] @ (x - mid).T, axis=1); w = np.sort(np.ptp(w, axis=1))
            mine = self.p[self.of == i]; mine = mine if len(mine) else x[:1]
            rest = self.p[self.of != i]
            d, _ = cKDTree(rest).query(mine[:: max(1, len(mine) // 400)]); slim = 4 * vol / max(area, 1e-12)
            self.fastener[i] = w[2] < min(.07, .12 * self.size) and w[1] > .35 * w[2] and d.min() < 2 * self.step
            self.handle[i] = not self.fastener[i] and .004 < slim < .045 and .05 < w[2] < .5 and w[2] > 4 * slim and np.median(d) > .8 * slim and d.min() < 3 * self.step

    # ---- fields, read at any points of the surface

    def near(self, x, pts, reach, value=None):
        """1 at the points, falling to 0 over about `reach`; times each point's value."""
        if not len(pts):
            return np.zeros(len(x), np.float32)
        d, j = cKDTree(pts).query(x, distance_upper_bound=5 * reach, workers=-1); ok = np.isfinite(d)
        r = np.where(ok, np.exp(-np.where(ok, d, 0) / reach), 0)
        return (r if value is None else r * value[np.where(ok, j, 0)]).astype(np.float32)

    def outer(self, x, n):
        """1 on the outside of the whole model, less where the model itself is in the way."""
        far = np.full(len(x), np.inf)
        for e in self.hull if len(self.hull) < 400 else self.hull[:: len(self.hull) // 400 + 1]:
            c = n @ e[:3]; far = np.minimum(far, np.where(c > .05, np.maximum(-(x @ e[:3] + e[3]), 0) / np.maximum(c, .05), np.inf))
        return .35 + .65 * np.exp(-far / (.08 * self.size))

    def look(self, x, n, pc):
        """The fields at points x with normals n on pieces pc."""
        c, far = self.c, 10 * self.size
        own = lambda s, reach: self.near(np.c_[x, pc * far], np.c_[s[0], s[2] * far], reach, s[1])      # an edge wears its own piece only
        f = dict(edge=own(self.edge, 1.5 * c), inner=own(self.inner, 1.6 * c))
        f["foot"] = np.exp(-(x[:, 1] - self.lo[1]) / (.022 * self.size))
        f["bolt"] = np.maximum(self.near(x, self.p[self.fastener[self.of]], 1.3 * c), 0)
        f["held"] = np.maximum(self.near(x, self.p[self.handle[self.of]], .022), 0); f["handle"] = self.handle[pc].astype(np.float32)
        f["joint"] = self.near(x, self.joint, 1.6 * c); f["ledge"] = smooth(n[:, 1], .55, .95); f["under"] = smooth(-n[:, 1], .55, .95)
        f["low"] = np.exp(-(x[:, 1] - self.lo[1]) / (.16 * self.size)); f["outer"] = self.outer(x, n)
        return f

    def chips(self, x, f, worn):
        """Above 0 the paint is gone; the number is how far inside the chip, in noise units."""
        c = self.c; press = 2.7 * f["edge"] * f["outer"] + 2.1 * f["foot"] * f["outer"] + 1.6 * f["bolt"] + 1.3 * f["handle"] + .7 * f["held"] + .9 * f["joint"] + 1.1 * f["inner"] + 1.0 * f["low"]
        n = .62 * fbm(x, 14 * c, 1, 2) + .62 * fbm(x, 4.2 * c, 2, 3)
        return np.minimum(press, 3.4) + n - (4.45 - 2.4 * worn)


def runs(s, worn):
    """Rust running down from chips where water stays: points along each run, their strength and width."""
    f = s.look(s.p, s.q, s.of); h = s.chips(s.p, f, worn)
    wet = f["joint"] + f["bolt"] + .8 * f["inner"] + .5 * f["edge"] + .7 * f["under"]
    start = np.nonzero((h > -.45) & (wet > .3))[0]; s.rng.shuffle(start); taken, picked = [], []
    if len(start):                                          # not two runs within a few chips of each other
        t = cKDTree(s.p[start]); free = np.ones(len(start), bool)
        for i in range(len(start)):
            if free[i]:
                picked.append(start[i]); free[t.query_ball_point(s.p[start[i]], 6 * s.c)] = False
    picked = np.array(picked, int); picked = picked[s.rng.random(len(picked)) < .3 + .7 * worn]
    if not len(picked):
        return np.zeros((0, 3)), np.zeros(0), np.zeros(0)
    x, n = s.p[picked].copy(), s.q[picked].copy(); power = (.55 + .45 * s.rng.random(len(x))) * np.clip(wet[picked], .4, 1)
    reach = s.size * (.06 + .24 * worn) * s.rng.random(len(x)) ** 1.6 + 6 * s.c; gone, live, out = np.zeros(len(x)), np.ones(len(x), bool), []
    side = s.rng.normal(0, .12, len(x)); hop = 1.1 * s.step
    while live.any():
        out.append((x[live].copy(), (power * np.clip(1 - gone / reach, 0, 1) ** .8)[live], (s.c * (.6 + .9 * power) * (1 - .5 * gone / reach))[live]))
        along = DOWN - (n @ DOWN)[:, None] * n; steep = np.linalg.norm(along, axis=1); along = unit(along)
        side = .8 * side + s.rng.normal(0, .05, len(x)); y = x + hop * (along + side[:, None] * np.cross(n, along))
        d, j = s.tree.query(y, k=4, workers=-1); m = unit((s.q[j] / (d + .1 * s.step)[..., None]).sum(1)); o = s.p[j[:, 0]]
        y = y - ((y - o) * m).sum(1)[:, None] * m; gone = gone + hop
        live &= (steep > .12) & (d[:, 0] < 1.8 * s.step) & (y[:, 1] < x[:, 1] + .1 * hop) & (gone < .98 * reach); x, n = np.where(live[:, None], y, x), np.where(live[:, None], m, n)
    return tuple(np.concatenate(z) for z in zip(*out))


def paint(s, x, n, pc, worn, run):
    """The kinds of wear at points x, 0 to 1 each."""
    f = s.look(x, n, pc); h = s.chips(x, f, worn); c = s.c
    bare = smooth(h + .25 * fbm(x, 2.2 * c, 4, 2), .42, .58); rim = smooth(h, -.26, -.14)             # a chip: primer round it, rust in it, dark metal at its heart
    rust = .75 * smooth(h, -.9, .5) * smooth(fbm(x, 6 * c, 5, 2), -.9, 1.2) * np.clip(.35 + f["joint"] + f["bolt"] + f["foot"] + f["inner"], 0, 1)
    rust = np.maximum(np.maximum(rust, smooth(h, -.05, .05)), .55 * f["foot"] * worn * smooth(fbm(x, 9 * c, 6, 3), -.6, 1.4))
    halo = smooth(h, -2.0, .2) * smooth(fbm(x, 11 * c, 12, 3), -1.6, .8) * np.clip(.45 + f["joint"] + f["bolt"] + f["foot"] + f["inner"] + .6 * f["edge"], 0, 1); wash = 0
    if len(run[0]):
        d, j = cKDTree(run[0]).query(x, k=6, distance_upper_bound=7 * c, workers=-1); ok = np.isfinite(d); j = np.where(ok, j, 0); d = np.where(ok, d, 1)
        drip = np.where(ok, run[1][j] * np.exp(-(d / run[2][j]) ** 2), 0).max(1)
        wash = np.where(ok, run[1][j] * np.exp(-(d / (3.2 * run[2][j])) ** 2), 0).max(1)
        rust = np.maximum(rust, drip * np.clip(.75 + .22 * fbm(x, 3 * c, 8, 2), 0, 1))
    cloud = fbm(x * np.array([1, .45, 1]), 40 * c, 9, 3)
    old = smooth(cloud, .1, 1.8) * (.18 + .5 * f["low"])
    stain = np.clip(np.maximum(.95 * halo, .95 * wash) + 2.6 * old * worn, 0, 1) * np.clip(.8 + .25 * fbm(x, 8 * c, 13, 3), 0, 1)
    dirt = .75 * f["joint"] + .75 * f["inner"] + .4 * f["ledge"] + .34 * f["low"] * np.clip(.6 + .4 * cloud, 0, 1.5) + .3 * f["held"] * (1 - f["handle"]) + .06 * np.clip(.5 + cloud, 0, 1.5)
    dirt = np.clip(dirt * (.35 + 1.1 * worn) * np.clip(.8 + .25 * fbm(x, 7 * c, 10, 3), 0, 1.4), 0, 1)
    polish = np.clip(.9 * f["edge"] * f["outer"] + .8 * f["handle"], 0, 1) * np.clip(.7 + .3 * fbm(x, 5 * c, 11, 2), 0, 1) * min(1, .4 + worn)
    return dict(bare=bare, rim=rim, rust=np.clip(rust, 0, 1) * min(1, .5 + worn), dirt=dirt, polish=polish, stain=stain * min(1, .5 + worn))


def masks(path, out_dir, size=2048, worn=0.5, seed=7, only=None, report=None):
    """Writes <material>_<kind>.png for every material and kind; returns {kind: {material: (file, share)}}."""
    s = Shape(path, seed); run = runs(s, worn); done = {k: {} for k in KINDS}
    lift = cKDTree(np.c_[s.p, s.q * 3 * s.step])
    for m, t in s.tris.items():
        if only is not None and m not in only:
            continue
        at, x, n = scrape.texels(*t, size); got = {k: np.empty(len(at), np.uint8) for k in KINDS}
        for i in range(0, len(at), 600_000):
            j = slice(i, i + 600_000); a, b = x[j].astype(float), unit(n[j].astype(float))
            pc = s.of[lift.query(np.c_[a, b * 3 * s.step], workers=-1)[1]]
            for k, v in paint(s, a, b, pc, worn, run).items():
                got[k][j] = np.round(255 * v)
        mine = np.zeros(size * size, bool); mine[at] = True
        near = ndimage.distance_transform_edt(~mine.reshape(size, size), return_distances=False, return_indices=True)
        for k, v in got.items():
            im = np.zeros(size * size, np.uint8); im[at] = v; f = Path(out_dir) / f"{m}_{k}.png"
            Image.fromarray(im.reshape(size, size)[near[0], near[1]]).save(f); done[k][m] = (f, float(v.mean() / 255))
    if report is not None:
        report.update(size_mm=round(s.size * 1000), chip_mm=round(s.c * 1000, 2), pieces=s.count, fasteners=int(s.fastener.sum()), handles=int(s.handle.sum()), runs=int((run[1] > 0).sum()))
    return done


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("glb"); ap.add_argument("out"); ap.add_argument("--size", type=int, default=2048); ap.add_argument("--worn", type=float, default=0.5)
    a = ap.parse_args(); t = time.time(); Path(a.out).mkdir(parents=True, exist_ok=True); r = {}
    d = masks(a.glb, a.out, a.size, a.worn, report=r)
    print(json.dumps({**r, "share": {m: {k: round(d[k][m][1], 3) for k in KINDS} for m in d["bare"]}, "seconds": round(time.time() - t, 1)}))
