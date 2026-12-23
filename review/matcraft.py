"""A recipe with `structure` -> a MaterialCraft graph (.sbs), a published material (.mcmat) and its maps.

  python matcraft.py <recipe name | recipe.json | '{"structure": {...}}'> --out dir [--condition filthy] [--color "#8f4a36"]
                     [--size 2048] [--set dirt=0.8]... [--render] [--check]

The structure (bricks, tiles, lugs, corrugations ...) is worked out per pixel from the recipe's millimetres, inside the graph:
nothing is painted or imported, so the .mcmat is small and its parameters stay live in MaterialCraft and TextureCraft:
  color, joint_color, under_color, dirt_color   relief (mm)   roughness, metallic, variation   dirt, stains, wear (0..1)   seed
One tile is square and holds a whole number of bricks both ways, so it repeats without a seam; its real size in mm is in
<name>.json next to the files (tile_mm), with what one full step of the height map is in mm (height_mm).
--condition lays a condition (conditions.yaml) over the recipe; its wear becomes dirt, stains and wear of the material.
--check proves the maps repeat: the step across each edge is no larger than the steps inside.
A name is looked up by the gen3d program (GEN3D, else the newest gen3d under CARGO_TARGET_DIR). Python 3 stdlib only.
"""
import argparse, hashlib, json, math, os, queue, struct, subprocess, sys, threading, time, zlib
from pathlib import Path

MC = os.environ.get("MATERIALCRAFT") or (r"C:\Program Files\MaterialCraft\materialcraft-cli.exe" if os.name == "nt" else "materialcraft-cli")

# What each kind is when the recipe does not say: sizes in mm. `fine` is the smallest thing that has to be seen, which
# decides how large one tile may be; `on` says which way dirt runs (down a wall, in patches on a floor).
KINDS = {
    "brick":      dict(size=[215, 65], joint=10, bond="running", relief=4, vary=0.25, color="#8a4b38", joint_color="#9c968a", rough=0.86, joint_rough=0.95, on="wall"),
    "tile":       dict(size=[150, 150], joint=3, bond="stack", relief=1.2, vary=0.05, color="#e4e2d9", joint_color="#7d7a73", rough=0.14, joint_rough=0.9, on="wall"),
    "block":      dict(size=[440, 215], joint=10, bond="running", relief=2.5, vary=0.05, color="#c4c3ba", joint_color=None, rough=0.7, joint_rough=0.75, on="wall"),
    "planks":     dict(size=[1200, 140], joint=3, bond="random", relief=2.0, vary=0.3, color="#7b5b3d", joint_color="#17120d", rough=0.62, joint_rough=0.9, on="floor"),
    "formwork":   dict(size=[2440, 1220], joint=4, bond="stack", ties=[610, 610], hole=22, relief=3, vary=0.12, color="#8f8d86", joint_color="#5f5d57", rough=0.8, joint_rough=0.9, on="wall"),
    "checker":    dict(lug=[28, 8], pitch=30, relief=1.6, vary=0.0, color="#8c8f93", joint_color="#8c8f93", rough=0.4, metal=1.0, on="floor"),
    "corrugated": dict(pitch=76.2, sheet=762, relief=18, run="vertical", vary=0.1, color="#a4a7a3", joint_color="#3b3a37", rough=0.42, metal=1.0, on="wall"),
    "stripes":    dict(width=100, angle=45, relief=0.3, vary=0.0, color="#d2a106", joint_color="#141414", rough=0.55, joint_rough=0.55, on="floor"),
    "perforated": dict(hole=8, pitch=12, pattern="staggered", relief=1.5, vary=0.0, color="#9a9d9f", joint_color="#050505", rough=0.45, metal=1.0, on="wall"),
    "grating":    dict(bar=5, pitch=[30, 100], relief=6, vary=0.05, color="#8d9092", joint_color="#050505", rough=0.5, metal=1.0, on="floor"),
}
BONDS = {"stack": 1, "running": 2, "third": 3, "random": 1}
PARAMS = ("relief", "roughness", "metallic", "variation", "dirt", "stains", "wear", "seed")
UNDERS = {"steel": "#8c8f93", "zinc": "#a9aba6", "aluminium": "#b9bbbe", "brass": "#b08d4a", "primer": "#5d5a52", "black": "#1a1a1a"}


def die(m): sys.exit("matcraft: " + m)


def rgb(c):
    if isinstance(c, str):
        c = UNDERS.get(c, c).lstrip("#")
        if len(c) != 6: die(f"a colour is #rrggbb or [r, g, b], not {c}")
        return [round(x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4, 5) for x in (int(c[i:i + 2], 16) / 255 for i in (0, 2, 4))]   # linear
    return [float(x) for x in c[:3]]


# ---------------------------------------------------------------------------------------------------------------------
# A function graph written as arithmetic: E is one node, numbers become constants, equal nodes are made once.
class Fn:
    def __init__(self): self.nodes, self.memo = [], {}

    def n(self, op, ins=(), value=None):
        key = (op, tuple(i.id for i in ins), json.dumps(value))
        if key not in self.memo:
            nd = {"id": len(self.nodes) + 1, "inputs": [i.id for i in ins], "op": op}
            if value is not None: nd["value"] = value
            self.nodes.append(nd); self.memo[key] = E(self, nd["id"])
        return self.memo[key]

    def c(self, v): return v if isinstance(v, E) else self.n("const_float1", (), {"t": "float", "v": float(v)})
    def var(self, name): return self.n("get_float1", (), {"t": "text", "v": name})
    def colour(self, name): v = self.n("get_float4", (), {"t": "text", "v": name}); return [self.n("swizzle1", (v,), {"t": "int", "v": i}) for i in range(3)]
    def uv(self): p = self.n("get_float2", (), {"t": "text", "v": "$pos"}); return [self.n("swizzle1", (p,), {"t": "int", "v": i}) for i in range(2)]
    def sample(self, k): p = self.n("get_float2", (), {"t": "text", "v": "$pos"}); v = self.n("samplecol", (p,), {"t": "int", "v": k}); return [self.n("swizzle1", (v,), {"t": "int", "v": i}) for i in range(3)]
    def f(self, op, *a): return self.n(op, tuple(self.c(x) for x in a))
    def gray(self, e): return {"t": "function", "v": {"nodes": self.nodes, "output": self.c(e).id}}
    def rgba(self, r, g, b): return {"t": "function", "v": {"nodes": self.nodes, "output": self.f("vector4", self.f("vector3", self.f("vector2", r, g), b), 1.0).id}}


class E:
    def __init__(self, fn, id): self.fn, self.id = fn, id
    def __add__(self, o): return self.fn.f("add", self, o)
    def __radd__(self, o): return self.fn.f("add", o, self)
    def __sub__(self, o): return self.fn.f("sub", self, o)
    def __rsub__(self, o): return self.fn.f("sub", o, self)
    def __mul__(self, o): return self.fn.f("mul", self, o)
    def __rmul__(self, o): return self.fn.f("mul", o, self)
    def __truediv__(self, o): return self.fn.f("div", self, o)
    def __neg__(self): return self.fn.f("neg", self)


def floor(x): return x.fn.f("floor", x)
def fmin(a, b): return (a if isinstance(a, E) else b).fn.f("min", a, b)
def fmax(a, b): return (a if isinstance(a, E) else b).fn.f("max", a, b)
def fabs(x): return x.fn.f("abs", x)
def clamp(x): return fmin(fmax(x, 0.0), 1.0)
def ramp(x, w): return clamp(x / w)                       # 0 at 0, 1 at w
def smooth(t): return t * t * (3.0 - 2.0 * t)
def mix(a, b, t): return t.fn.f("lerp", a, b, t)
def wrap(x, p): return x - floor(x / p) * p               # x in 0..p, also for a negative x
def frac(x): return x - floor(x)


def rnd(F, i, j, salt):
    """0..1 from two whole numbers; the material's seed moves all of them."""
    s = F.f("sin", i * 12.9898 + j * 78.233 + F.var("seed") * 3.7173 + salt % 97.0) * 43758.5453
    return frac(s)


def noise(F, x, y, px, py, salt):
    """Value noise on a lattice that repeats after px, py cells."""
    ix, iy = floor(x), floor(y)
    sx, sy = smooth(x - ix), smooth(y - iy)
    i0, i1, j0, j1 = wrap(ix, px), wrap(ix + 1.0, px), wrap(iy, py), wrap(iy + 1.0, py)
    return mix(mix(rnd(F, i0, j0, salt), rnd(F, i1, j0, salt), sx), mix(rnd(F, i0, j1, salt), rnd(F, i1, j1, salt), sx), sy)


def clouds(F, u, v, fx, fy, octaves, salt):
    """Layered noise, fx by fy cells across the tile at its coarsest."""
    fx, fy = max(1, round(fx)), max(1, round(fy))
    out, amp, total = None, 1.0, 0.0
    for o in range(octaves):
        k = 2 ** o
        t = noise(F, u * (fx * k), v * (fy * k), fx * k, fy * k, salt + 13.7 * o) * amp
        out = t if out is None else out + t
        total += amp; amp *= 0.5
    return out / total


def spots(F, u, v, f, salt, share=0.25):
    """Round marks, one in some of the f by f cells of the tile: 1 at its middle, 0 outside. Never across a cell's edge."""
    f = max(1, round(f))
    x, y = u * f, v * f
    ix, iy = floor(x), floor(y)
    i, j = wrap(ix, f), wrap(iy, f)
    rad = 0.12 + 0.2 * rnd(F, i, j, salt + 1.0)
    cx, cy = rad + (1.0 - 2.0 * rad) * rnd(F, i, j, salt + 2.0), rad + (1.0 - 2.0 * rad) * rnd(F, i, j, salt + 3.0)
    a, b = x - ix - cx, y - iy - cy
    return clamp(1.0 - F.f("sqrt", a * a + b * b) / rad) * clamp((rnd(F, i, j, salt) - (1.0 - share)) * 1000.0)


def cells(F, x, y, cw, ch, nx, ny, bond, joint, salt=1.0):
    """Bricks: which one a point is in, where in it, and how far inside its edge (mm, negative in the joint)."""
    row = floor(y / ch)
    shift = {"stack": 0.0, "running": wrap(row, 2.0) * 0.5, "third": wrap(row, 3.0) / 3.0}.get(bond)
    if shift is None: shift = rnd(F, wrap(row, ny), F.c(7.0), salt + 31.0)
    xs = x + shift * cw
    col = floor(xs / cw)
    fx, fy = xs - col * cw, y - row * ch
    cw_, rw_ = wrap(col, nx), wrap(row, ny)
    dx, dy = fmin(fx, cw - fx), fmin(fy, ch - fy)
    return dict(fx=fx, fy=fy, dx=dx, dy=dy, d=fmin(dx, dy) - joint / 2.0, id=rnd(F, cw_, rw_, salt), id2=rnd(F, cw_, rw_, salt + 5.3), row=rw_, col=cw_)


def fit(px, py, even, fine, size):
    """A square tile of nx by ny cells: as large as the pixels allow, and as true to the cell's shape as possible.
    Returns T (mm), nx, ny and how much the cell is stretched in y."""
    most = max(300.0, min(2600.0, size * fine / 9.0))
    best = None
    for nx in range(1, 4000):
        T = nx * px
        if T > most and best: break
        ny = max(even, round(T / py / even) * even)
        err = abs(ny * py - T) / T
        score = err * 40.0 - min(T, most) / most        # true first, then large
        if best is None or score < best[0]: best = (score, T, nx, ny, ny * py / T)
        if T > most: break
    return best[1:]


# ---------------------------------------------------------------------------------------------------------------------
def structure(F, k, T, lay):
    """The shape of one kind at a point of the tile: h height 0..1, id a random number per brick, cav where dirt stays,
    m the joint (or second colour, or hole), edge where wear starts, aux a fine pattern that darkens (wood grain)."""
    u, v = F.uv()
    x, y = u * T, v * T
    kind = k["kind"]
    zero, one = F.c(0.0), F.c(1.0)
    aux, hole = zero, None
    if kind in ("brick", "tile", "block", "planks", "formwork"):
        cw, ch = lay["cw"], lay["ch"]
        c = cells(F, x, y, cw, ch, lay["nx"], lay["ny"], k["bond"], k["joint"])
        wob = {"brick": 2.2, "block": 1.2, "tile": 0.0, "planks": 0.25, "formwork": 0.5}[kind]
        d = c["d"]
        if wob: d = d + (clouds(F, u, v, T / 14.0, T / 14.0, 2, 3.0) - 0.5) * 2.0 * wob
        bevel = {"brick": 3.0, "block": 3.5, "tile": 1.6, "planks": 1.2, "formwork": 1.5}[kind]
        face = smooth(ramp(d, bevel))
        m = clamp(0.5 - d / 0.8)
        cav = clamp(1.0 - d / {"brick": 14.0, "block": 14.0, "tile": 7.0, "planks": 9.0, "formwork": 18.0}[kind])
        edge = clamp(1.0 - d / 9.0) * (1.0 - m)
        if kind == "brick":
            h = face * (0.8 + 0.2 * c["id2"]) + m * 0.1 * clamp(-d / (k["joint"] / 2.0))     # mortar a little proud in the middle
        elif kind == "block":
            h = face * (0.92 + 0.08 * c["id2"]) + (1.0 - face) * 0.25                        # a tooled joint, not a gap
        elif kind == "tile":
            tilt = ((c["fx"] / cw - 0.5) * (c["id"] - 0.5) + (c["fy"] / ch - 0.5) * (c["id2"] - 0.5)) * 0.22
            h = face * (0.86 + tilt + 0.06 * (c["id2"] - 0.5))
        elif kind == "planks":
            # grain along the plank, each plank cut from another place in the tree
            gu, gv = u + c["id"] * 0.37, v + c["id2"] * 0.61
            fine_ = clouds(F, gu, gv, T / 260.0, T / 2.4, 3, 11.0)
            wave = clouds(F, gu, gv, T / 600.0, T / 70.0, 2, 17.0)
            rings = F.f("sin", (c["fy"] / 11.0 + wave * 9.0) * 6.2832) * 0.5 + 0.5
            aux = clamp(fine_ * 0.55 + smooth(rings) * 0.45) * (1.0 - m)
            cup = (c["fy"] / ch - 0.5); cup = cup * cup * 0.3
            h = face * (0.88 - cup + 0.06 * (c["id2"] - 0.5))
        else:   # formwork: panels a hair out of line, a fin of grout at each joint, and the holes of the ties
            tx, ty = lay["tx"], lay["ty"]
            gx, gy = wrap(x, tx) - tx / 2.0, wrap(y, ty) - ty / 2.0
            r = F.f("sqrt", gx * gx + gy * gy)
            rr = k["hole"] / 2.0
            cone = clamp((r - rr * 0.35) / (rr * 0.65))                # 0 at the bottom, 1 at the rim
            hole = clamp((rr - r) / 1.2 + 0.5)
            fin = clamp(1.0 - fabs(d + 0.5) / 2.0)
            h = 0.62 + 0.1 * (c["id2"] - 0.5) + fin * 0.1
            h = mix(h, 0.1 + 0.5 * cone, hole)
            m = fmax(m * 0.6, hole * (1.0 - cone * 0.6))
            cav = fmax(cav * 0.7, clamp(1.0 - (r - rr) / 30.0))
            edge = fmax(edge, clamp(1.0 - fabs(r - rr) / 6.0))
        return dict(h=h, id=c["id"], cav=cav, m=m, edge=edge, aux=aux)
    if kind == "checker":
        p = lay["cw"]
        col, row = floor(x / p), floor(y / p)
        a, b = x - col * p - p / 2.0, y - row * p - p / 2.0
        s, t = (a + b) * 0.70711, (a - b) * 0.70711
        par = wrap(col + row, 2.0)
        s, t = mix(s, t, par), mix(t, s, par)
        L, W = k["lug"]
        e = F.f("sqrt", (s / (L / 2.0)) * (s / (L / 2.0)) + (t / (W / 2.0)) * (t / (W / 2.0)))
        top = clamp((1.0 - e) / 0.45)
        h = 0.12 + 0.8 * F.f("sqrt", clamp(top * (2.0 - top)))            # a rounded lug
        return dict(h=h, id=F.c(0.5), cav=clamp(1.9 - e) * (1.0 - top), m=zero, edge=clamp(top * 1.5), aux=zero)
    if kind == "corrugated":
        if k["run"] == "horizontal": x, y = y, x
        p = lay["cw"]
        wave = 0.5 - 0.5 * F.f("cos", x / p * 6.28318)
        sx = wrap(x, lay["sheet"])
        lap = clamp(1.0 - fabs(sx - p * 0.25) / 1.5)                       # the edge of the next sheet, on the flank
        over = clamp((p * 0.25 - sx) / 1.0 + 0.5) * 0.05                   # that sheet is one thickness higher
        gx, gy = wrap(x, 2.0 * p) - p / 2.0, wrap(y, T / 2.0) - T / 4.0    # a fixing on every other crest, two rows a tile
        r = F.f("sqrt", gx * gx + gy * gy)
        head = clamp((7.0 - r) / 1.5)
        sheet = rnd(F, wrap(floor(x / lay["sheet"]), lay["nsheet"]), F.c(3.0), 2.0)
        h = 0.05 + 0.85 * wave + over + head * 0.06
        return dict(h=h, id=sheet, cav=fmax((1.0 - wave) * 0.55, clamp(1.0 - (r - 7.0) / 10.0) * 0.9), m=fmax(lap * 0.8, clamp((10.0 - r) / 1.5) * (1.0 - head) * 0.7),
                    edge=fmax(wave * 0.5, head), aux=zero)
    if kind == "stripes":
        per = lay["cw"]
        a = k["angle"]
        s = {45: x + y, -45: x - y, 0: y, 90: x}[a]
        band = frac(s / per)
        m = clamp((fabs(band - 0.5) - 0.25) * (per / 1.6) + 0.5)
        return dict(h=F.c(0.5) + m * 0.0, id=F.c(0.5), cav=zero, m=m, edge=F.c(0.55), aux=zero)
    if kind == "perforated":
        cw, ch = lay["cw"], lay["ch"]
        c = cells(F, x, y, cw, ch, lay["nx"], lay["ny"], "running" if k["pattern"] == "staggered" else "stack", 0.0)
        a, b = c["fx"] - cw / 2.0, (c["fy"] - ch / 2.0) * lay["true_y"]
        r = F.f("sqrt", a * a + b * b)
        hole = clamp((k["hole"] / 2.0 - r) / 0.9 + 0.5)
        rim = clamp(1.0 - (r - k["hole"] / 2.0) / 2.5) * (1.0 - hole)
        return dict(h=0.85 * (1.0 - hole) - rim * 0.12, id=F.c(0.5), cav=rim, m=hole, edge=rim, aux=zero, open=1.0 - hole)
    if kind == "grating":
        cw, ch = lay["cw"], lay["ch"]
        c = cells(F, x, y, cw, ch, lay["nx"], lay["ny"], "stack", k["bar"])
        hole = clamp(c["d"] / 0.9 + 0.5)
        cross = clamp((c["dx"] - k["bar"] / 2.0) / 0.9 + 0.5) * (1.0 - hole)       # the cross rods sit lower than the bearing bars
        serr = F.f("sin", y / 12.0 * 6.2832) * 0.5 + 0.5
        h = (1.0 - hole) * (0.9 - cross * 0.3 - (1.0 - cross) * serr * 0.1)
        rim = clamp(1.0 - c["d"] / 3.0) * hole
        return dict(h=h, id=c["id"], cav=fmax(cross * 0.7, rim), m=hole, edge=(1.0 - hole) * (1.0 - cross), aux=zero, open=1.0 - hole)
    die(f"there is no structure kind {kind}; there are {', '.join(KINDS)}")


def layout(k, size):
    """How many of the kind fit in one square tile, T mm a side."""
    kind = k["kind"]
    if kind in ("brick", "tile", "block", "planks", "formwork"):
        px, py = k["size"][0] + k["joint"], k["size"][1] + k["joint"]
        fine = {"brick": k["joint"] * 1.1, "block": k["joint"] * 1.1, "tile": k["joint"] * 3.2, "planks": k["joint"] * 4.0, "formwork": 14.0}[kind]
        T, nx, ny, st = fit(px, py, BONDS.get(k["bond"]) or die(f"bond is one of {', '.join(BONDS)}"), fine, size)
        lay = dict(T=T, nx=nx, ny=ny, cw=px, ch=T / ny, stretch=st)
        if kind == "formwork":
            lay["tx"], lay["ty"] = T / max(1, round(T / k["ties"][0])), T / max(1, round(T / k["ties"][1]))
        return lay
    if kind == "checker":
        p = k["pitch"]; n = max(2, round(min(2600.0, size * k["lug"][1] / 9.0) / p / 2) * 2)
        return dict(T=n * p, nx=n, ny=n, cw=p, ch=p, stretch=1.0)
    if kind == "corrugated":
        per = round(k["sheet"] / k["pitch"]); n = max(1, round(2400.0 / (per * k["pitch"])))
        return dict(T=n * per * k["pitch"], nx=n * per, ny=1, cw=k["pitch"], ch=0, sheet=per * k["pitch"], nsheet=n, stretch=1.0)
    if kind == "stripes":
        if k["angle"] not in (45, -45, 0, 90): die("stripes run at 45, -45, 0 or 90 degrees")
        per = 2.0 * k["width"] * (math.sqrt(2.0) if abs(k["angle"]) == 45 else 1.0)
        n = max(1, round(2000.0 / per))
        return dict(T=n * per, nx=n, ny=n, cw=per, ch=per, stretch=1.0)
    if kind == "perforated":
        p = k["pitch"]; stag = k["pattern"] == "staggered"
        T, nx, ny, st = fit(p, p * (0.8660254 if stag else 1.0), 2 if stag else 1, k["hole"] * 1.1, size)
        return dict(T=T, nx=nx, ny=ny, cw=p, ch=T / ny, stretch=st, true_y=1.0)
    if kind == "grating":
        px, py = k["pitch"]
        T, nx, ny, st = fit(px, py, 1, k["bar"] * 1.6, size)
        return dict(T=T, nx=nx, ny=ny, cw=px, ch=T / ny, stretch=st)
    die(f"there is no structure kind {kind}; there are {', '.join(KINDS)}")


# How each kind takes wear and dirt. edge: how much sooner an arris wears than a face; joint_keeps: the joint does not wear;
# grain/blotch/pit: surface texture in the height (of the whole relief); aux_dark: how dark the fine pattern is;
# paint: the step where the top coat is gone; under_rough/under_metal: what shows there.
LOOK = {
    "brick":      dict(edge=0.35, joint_keeps=1.0, grain=0.10, blotch=0.10, pit=0.10, aux_dark=0.0, paint=0.05, under_rough=0.9, under_metal=0.0, ao=0.6, tone=0.22, speck=0.3, dark=0.3),
    "tile":       dict(edge=0.5, joint_keeps=1.0, grain=0.006, blotch=0.01, pit=0.0, aux_dark=0.0, paint=0.25, under_rough=0.85, under_metal=0.0, ao=0.5, tone=0.05),
    "block":      dict(edge=0.25, joint_keeps=0.0, grain=0.07, blotch=0.04, pit=0.12, aux_dark=0.0, paint=0.05, under_rough=0.9, under_metal=0.0, ao=0.45, tone=0.08),
    "planks":     dict(edge=0.3, joint_keeps=1.0, grain=0.03, blotch=0.03, pit=0.0, aux_dark=0.42, paint=0.03, under_rough=0.8, under_metal=0.0, ao=0.6, tone=0.15),
    "formwork":   dict(edge=0.2, joint_keeps=0.0, grain=0.05, blotch=0.08, pit=0.22, aux_dark=0.0, paint=0.02, under_rough=0.9, under_metal=0.0, ao=0.5, tone=0.2),
    "checker":    dict(edge=0.6, joint_keeps=0.0, grain=0.02, blotch=0.02, pit=0.0, aux_dark=0.0, paint=0.03, under_rough=0.3, under_metal=1.0, ao=0.45, tone=0.12),
    "corrugated": dict(edge=0.3, joint_keeps=0.0, grain=0.004, blotch=0.006, pit=0.0, aux_dark=0.0, paint=0.004, under_rough=0.7, under_metal=0.0, ao=0.5, tone=0.14),
    "stripes":    dict(edge=0.0, joint_keeps=0.0, grain=0.25, blotch=0.15, pit=0.2, aux_dark=0.0, paint=0.45, under_rough=0.85, under_metal=0.0, ao=0.0, tone=0.12),
    "perforated": dict(edge=0.4, joint_keeps=1.0, grain=0.01, blotch=0.01, pit=0.0, aux_dark=0.0, paint=0.03, under_rough=0.35, under_metal=1.0, ao=0.5, tone=0.1),
    "grating":    dict(edge=0.5, joint_keeps=1.0, grain=0.02, blotch=0.02, pit=0.0, aux_dark=0.0, paint=0.03, under_rough=0.35, under_metal=1.0, ao=0.6, tone=0.12),
}


def mixed(F, k):
    """What every output is worked out from: the two structure pictures, the two noise pictures and the parameters."""
    L = LOOK[k["kind"]]
    h, id_, cav = F.sample(0); m, edge, aux = F.sample(1)
    grain, pit, speck = F.sample(2); blotch, grunge, grunge2 = F.sample(3); streak = F.sample(4)[0]
    wear, dirt, stains = F.var("wear"), F.var("dirt"), F.var("stains")
    # the top coat is gone where the second grunge, helped by an arris, passes a level that sinks as wear rises
    w = clamp((grunge2 * 0.7 + grain * 0.12 + edge * L["edge"] + wear * 1.15 - 1.0) / 0.05) * (1.0 - m * L["joint_keeps"]) * clamp(wear * 50.0)
    run = smooth(clamp((streak * 0.75 + grunge * 0.25 - (1.0 - stains * 0.62)) / 0.22))
    film = smooth(clamp(grunge * 1.7 - 0.35))
    d = clamp(dirt * (cav * 1.15 + film * 0.8 + 0.1) + run * 0.75 * clamp(stains * 50.0))
    pits = smooth(pit) * (1.0 - m)
    return dict(L=L, h=h, id=id_, cav=cav, m=m, edge=edge, aux=aux, grain=grain, blotch=blotch, grunge=grunge, w=w, d=d, pits=pits, run=run, speck=speck)


def build(s, k, lay, size):
    """The graph, in a serve session with an empty graph open. Returns the ids of the output nodes."""
    T, kind, L = lay["T"], k["kind"], LOOK[k["kind"]]
    wall = k["on"] == "wall"
    def expose(id, label, default, lo=0.0, hi=1.0, group="Material"):
        s.run("graph.exposed.add", {"id": id, "label": label, "group": group, "default": default, "min": lo, "max": hi})
    col = lambda c: {"t": "color", "v": [*rgb(c), 1.0]}
    second = {"brick": "Mortar", "tile": "Grout", "block": "Joint", "planks": "Gap", "formwork": "Joint and tie holes", "stripes": "Second stripe",
              "corrugated": "Lap shadow", "perforated": "Hole", "grating": "Opening", "checker": "(unused)"}[kind]
    expose("color", "Colour", col(k["color"]), group="Colour")
    expose("joint_color", second, col(k["joint_color"]), group="Colour")
    expose("under_color", "Under the top coat", col(k["under"]), group="Colour")
    expose("dirt_color", "Dirt", col(k["dirt_color"]), group="Colour")
    expose("relief", "Relief (mm)", float(k["relief"]), 0.0, max(10.0, 3.0 * k["relief"]))
    expose("roughness", "Roughness", float(k["rough"]))
    expose("metallic", "Metallic", float(k.get("metal", 0.0)))
    expose("variation", "Variation between pieces", float(k["vary"]))
    expose("dirt", "Dirt (in joints and low places)", float(k.get("dirt", 0.0)), group="State")
    expose("stains", "Stains (runs on a wall, patches on a floor)", float(k.get("stains", 0.0)), group="State")
    expose("wear", "Wear (top coat gone)", float(k.get("wear", 0.0)), group="State")
    expose("seed", "Seed", float(k.get("seed", 1)), 0.0, 1000.0, group="State")

    def pp(label, fn, color, at, ins=(), small=0):
        i = s.run("graph.node.add", {"def": "pixel_processor", "label": label, "at": at, "params": {"function": fn, "color_mode": color}})["id"]
        if small: s.run("graph.node.base", {"id": i, "param": "outputsize", "value": [-small, -small], "inheritance": "relativeToParent"})
        for port, src in enumerate(ins): s.run("graph.connect", {"from": src, "to": i, "toPort": f"input{port}"})
        return i
    F = Fn(); st = structure(F, k, T, lay)
    S1 = pp("structure: height, piece, cavity", F.rgba(clamp(st["h"]), st["id"], clamp(st["cav"])), True, [0, 0])
    F = Fn(); st = structure(F, k, T, lay)
    S2 = pp("structure: joint, arris, fine pattern", F.rgba(clamp(st["m"]), clamp(st["edge"]), clamp(st["aux"])), True, [0, 200])
    # fine noise at full size; the broad ones a quarter as large, which is all they hold
    F = Fn(); u, v = F.uv(); g1, g2 = round(T / 2.2), round(T / 7.0)
    N1 = pp("noise: grain, pits, specks", F.rgba(noise(F, u * g1, v * g1, g1, g1, 41.0) * 0.6 + noise(F, u * g2, v * g2, g2, g2, 43.0) * 0.4,
                                                  spots(F, u, v, T / 9.0, 67.0, 0.3), spots(F, u, v, T / 4.0, 71.0, 0.2)), True, [0, 400])
    F = Fn(); u, v = F.uv()
    N2 = pp("noise: blotches, grunge, wear", F.rgba(clouds(F, u, v, T / 260.0, T / 260.0, 4, 47.0), clouds(F, u, v, T / 800.0, T / 800.0, 5, 53.0), clouds(F, u, v, T / 330.0, T / 330.0, 5, 61.0)), True, [0, 600], small=2)
    F = Fn(); u, v = F.uv()
    streak = clouds(F, u, v, T / 45.0, T / 1100.0, 3, 59.0) if wall else clouds(F, u, v, T / 420.0, T / 420.0, 4, 59.0)
    N3 = pp("noise: runs down a wall, patches on a floor", F.gray(streak), False, [0, 800], small=1)
    ins = (S1, S2, N1, N2, N3)

    F = Fn(); q = mixed(F, k)
    base, joint, under, dcol = F.colour("color"), F.colour("joint_color"), F.colour("under_color"), F.colour("dirt_color")
    var = F.var("variation")
    tone = (1.0 + var * (q["id"] - 0.5) * 1.6) * (1.0 - L["tone"] + 2.0 * L["tone"] * q["blotch"]) * (0.97 + 0.06 * q["grain"]) * (1.0 - q["aux"] * L["aux_dark"]) * (1.0 - L.get("speck", 0.0) * q["speck"]) * (1.0 - L.get("dark", 0.0) * clamp((q["id"] - 0.86) * 14.0))
    warm = var * (q["id"] - 0.5) * 0.25                                  # a piece that is lighter is also a little warmer
    out = []
    for i in range(3):
        c = base[i] * tone * (1.0 + warm * (1 - i))
        c = mix(c, under[i] * (0.85 + 0.3 * q["grain"]), q["w"])
        c = mix(c, joint[i] * (0.8 + 0.4 * q["grain"]), q["m"])
        c = mix(c, dcol[i] * (0.75 + 0.5 * q["blotch"]), clamp(q["d"] * 0.92))
        out.append(clamp(c))
    C = pp("base colour", F.rgba(*out), True, [300, 0], ins)

    F = Fn(); q = mixed(F, k)
    r = mix(F.var("roughness"), F.c(k.get("joint_rough", k["rough"])), q["m"])
    r = mix(r, F.c(L["under_rough"]), q["w"])
    r = r + (q["grain"] - 0.5) * 0.1 + (q["blotch"] - 0.5) * 0.14
    R = pp("roughness", F.gray(clamp(mix(r, F.c(0.93), clamp(q["d"] * 1.1)))), False, [300, 200], ins)

    F = Fn(); q = mixed(F, k)
    mt = mix(F.var("metallic") * (1.0 - q["m"]), F.c(L["under_metal"]), q["w"] * (1.0 - q["m"]))
    M = pp("metallic", F.gray(clamp(mt * (1.0 - clamp(q["d"] * 1.3)))), False, [300, 400], ins)

    F = Fn(); q = mixed(F, k)
    hh = 0.1 + 0.8 * q["h"] + (1.0 - q["m"] * 0.5) * (L["grain"] * (q["grain"] - 0.5) + L["blotch"] * (q["blotch"] - 0.5)) + q["aux"] * -0.04 * (1.0 if L["aux_dark"] else 0.0)
    hh = hh - q["w"] * L["paint"] - q["pits"] * L["pit"] + q["d"] * q["cav"] * 0.05
    H = pp("height", F.gray(clamp(hh)), False, [300, 600], ins)

    F = Fn(); q = mixed(F, k)
    AO = pp("ambient occlusion", F.gray(clamp(1.0 - q["cav"] * L["ao"] * (1.0 - q["h"] * 0.6))), False, [300, 800], ins)

    # the slope a normal map shows is the real one: relief in mm over the tile in mm
    N = s.run("graph.node.add", {"def": "normal", "at": [600, 600], "connectFrom": {"node": H}, "params": {"opengl": True}})["id"]
    fn = Fn()
    s.run("graph.node.function", {"id": N, "param": "intensity", "function": fn.gray(fmin(fn.var("relief") * (NORMAL_K / (0.8 * T)), 10.0))["v"]})
    outs = {"basecolor": (C, 0), "normal": (N, 1), "roughness": (R, 2), "metallic": (M, 3), "height": (H, 4), "ambientocclusion": (AO, 5)}
    if kind in ("perforated", "grating"):
        F = Fn(); h1 = F.sample(1)
        outs["opacity"] = (pp("opacity", F.gray(1.0 - h1[0]), False, [300, 1000], ins), 7)
    for j, (name, (src, usage)) in enumerate(outs.items()):
        s.run("graph.node.add", {"def": "output", "at": [900, 200 * j], "params": {"identifier": name, "usage": usage}, "connectFrom": {"node": src}})
    return list(outs)


NORMAL_K = 256.0   # measured: the normal node at intensity 1 shows a slope of one height step over the tile as 1/256


# ---------------------------------------------------------------------------------------------------------------------
class Session:
    """One `materialcraft-cli serve`, reading and writing only below root."""
    def __init__(self, root):
        self.p = subprocess.Popen([MC, "serve", "--read-root", str(root), "--write-root", str(root)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL, text=True, encoding="utf-8", cwd=root)
        self.q, self.n = queue.Queue(), 0
        threading.Thread(target=lambda: [self.q.put(l) for l in self.p.stdout], daemon=True).start()

    def call(self, method, params=None, limit=300):
        self.n += 1
        self.p.stdin.write(json.dumps({"id": self.n, "method": method, "params": params or {}}) + "\n"); self.p.stdin.flush()
        try: r = json.loads(self.q.get(timeout=limit))
        except queue.Empty: self.p.kill(); die(f"MaterialCraft gave no answer to {method} in {limit} s")
        if not r.get("ok"): self.p.kill(); die(f"{method} {json.dumps(params)[:300]}: {r.get('error')}")
        return r.get("result")

    def run(self, cid, params=None): return self.call("command.run", {"id": cid, "params": params or {}})
    def close(self):
        try: self.p.stdin.close(); self.p.wait(20)
        except Exception: self.p.kill()


def gen3d():
    g = os.environ.get("GEN3D")
    if g: return g
    t = Path(os.environ.get("CARGO_TARGET_DIR") or Path(__file__).resolve().parents[1] / "target")
    found = sorted((p for p in (t / d / ("gen3d.exe" if os.name == "nt" else "gen3d") for d in ("release", "debug")) if p.exists()), key=lambda p: -p.stat().st_mtime)
    return str(found[0]) if found else die("a recipe by name needs the gen3d program: build it, or set GEN3D to it")


def recipe(arg, condition=None):
    """The finished recipe: from a file, from JSON, or by name through gen3d (which knows materials.yaml and the user's own)."""
    if arg.lstrip().startswith("{"): r = json.loads(arg)
    elif Path(arg).is_file(): r = json.loads(Path(arg).read_text(encoding="utf-8"))
    else:
        p = subprocess.run([gen3d(), "materials", arg, *(["--condition", condition] if condition else [])], capture_output=True, text=True)
        if p.returncode: die((p.stderr or p.stdout).strip())
        r = json.loads(p.stdout); r.setdefault("made_of", arg)
    if not isinstance(r.get("structure"), dict): die(f"{r.get('made_of', 'this recipe')} has no structure: it is a plain surface, which bake.py already makes from its grain and wear")
    return r


def settle(r, color=None):
    """One flat list of settings for the compiler: the kind's defaults, the recipe's structure, its colour and its wear."""
    st = r["structure"]
    kind = st.get("kind")
    if kind not in KINDS: die(f"there is no structure kind {kind}; there are {', '.join(KINDS)}")
    unknown = [x for x in st if x not in KINDS[kind] and x not in ("kind", "joint_color", "dirt_color", "seed", "on")]
    if unknown: die(f"a {kind} has no {', '.join(unknown)}; it has {', '.join(x for x in KINDS[kind] if x not in ('color', 'rough', 'metal', 'joint_rough'))}")
    k = {**KINDS[kind], **st}
    k["color"] = rgb(color or r.get("color") or k["color"])
    for a, b in (("rough", "rough"), ("roughness", "rough"), ("metal", "metal"), ("metallic", "metal")):
        if r.get(a) is not None: k[b] = float(r[a])
    k["joint_color"] = rgb(k["joint_color"]) if k.get("joint_color") else [c * 0.9 for c in k["color"]]
    k["under"] = rgb(r.get("under") or {"block": "#8e8c86", "stripes": "#77756f", "corrugated": "#6b3a22", "tile": "#b9a48c", "planks": "#9a8468", "brick": "#a8624a"}.get(kind, "steel"))
    k["dirt_color"] = rgb(st.get("dirt_color", "#2e2a22"))
    k.update(state(r.get("wear") or {}))
    return k


def state(wear):
    """A recipe's wear as the material's three parameters: what lies in the low places, what runs or spreads, what is worn off."""
    g = lambda n: max(0.0, min(1.0, float(wear.get(n, 0.0))))
    return {"dirt": round(max(g("dirt"), 0.8 * g("grime"), 0.5 * g("dust")), 3), "stains": round(max(g("stains"), 0.6 * g("rust"), 0.4 * g("grime")), 3),
            "wear": round(max(g("edges") * 0.8, g("chips")), 3)}


def compile(r, out, name=None, size=2048, color=None, sets=None, render=False, maps=True):
    """recipe -> out/<name>.sbs, .mcmat, .json and out/<name>/<map>.png. Returns what <name>.json holds."""
    t0 = time.time()
    k = settle(r, color)
    name = name or r.get("made_of") or k["kind"]
    out = Path(out).resolve(); out.mkdir(parents=True, exist_ok=True)
    lay = layout(k, size)
    sbs, mcmat = out / f"{name}.sbs", out / f"{name}.mcmat"
    for f in (sbs, mcmat): f.unlink(missing_ok=True)
    p = subprocess.run([MC, "new", "empty", str(sbs), "--size", str(size), "--name", name], capture_output=True, text=True)
    if p.returncode: die(p.stderr or p.stdout)
    s = Session(out)
    s.call("package.open", {"path": sbs.name})
    s.run("graph.context", {"physicalSize": [lay["T"] / 10.0, lay["T"] / 10.0, k["relief"] / 8.0]})     # cm, for programs that read it
    outputs = build(s, k, lay, size)
    s.run("graph.attributes", {"description": f"{k['kind']} from a gen3d recipe; one tile is {lay['T']:.0f} mm", "tags": f"gen3d,{k['kind']}", "category": "gen3d"})
    cook = s.run("graph.cook", {"full": True})
    bad = [f"{n['def']} {n['id']}: {n['error']}" for n in cook["nodes"] if n.get("error")]
    if bad: s.close(); die("the graph does not cook: " + "; ".join(bad))
    s.call("package.save", {"path": sbs.name})
    s.call("material.export", {"path": mcmat.name})
    info = {"name": name, "kind": k["kind"], "tile_mm": round(lay["T"], 2), "pieces": [lay["nx"], lay["ny"]], "stretch": round(lay.get("stretch", 1.0), 4),
            "height_mm": round(k["relief"] / 0.8, 3), "px": size, "outputs": outputs, "structure": r["structure"],
            "values": {**{p: k.get({"roughness": "rough", "metallic": "metal", "variation": "vary"}.get(p, p), 0.0) for p in PARAMS}, "seed": k.get("seed", 1)},
            "mcmat": mcmat.name, "sbs": sbs.name, "cook_ms": round(cook["ms"])}
    if maps:
        (out / name).mkdir(exist_ok=True)
        s.call("outputs.export", {"dir": name, "format": "png", "pattern": "$(identifier)", "size": size, **({"values": sets} if sets else {})}, 600)
        info["maps"] = name
    s.close()
    (out / f"{name}.json").write_text(json.dumps(info, indent=1), encoding="utf-8")
    if render: info["pictures"] = pictures(mcmat, out, name, lay["T"], sets or {}, views=render if isinstance(render, (list, tuple)) else ("1m", "ball", "5m"), height_mm=info["height_mm"])
    info["seconds"] = round(time.time() - t0, 1)
    return info


def pictures(mcmat, out, name, T, sets, tag="", views=("1m", "ball", "5m"), height_mm=4.0):
    """One square metre on a plane, a ball, and five metres of it to look for the repeat."""
    made = []
    flags = [x for a, b in sets.items() for x in ("--set", f"{a}={json.dumps(b)}")]
    # the height moves the surface by its real share of what is shown (the plane is two radii across)
    for view, scene, tiling, extra in (("1m", "plane", 1000.0 / T, ["--pitch", "58", "--yaw", "20", "--displacement", f"{2 * height_mm / 1000.0:.5f}"]), ("ball", "material_ball", 1.0, ["--displacement", f"{height_mm / T:.5f}"]),
                                       ("5m", "plane", 5000.0 / T, ["--pitch", "82", "--yaw", "0", "--displacement", f"{2 * height_mm / 5000.0:.5f}"])):
        if view not in views: continue
        png = out / f"{name}{tag}_{view}.png"
        p = subprocess.run([MC, "render", str(mcmat), str(png), "--size", "1100x1100", "--scene", scene, "--tiling", f"{tiling:.4f}", "--full", "--hq", *extra, *flags], capture_output=True, text=True)
        if p.returncode: die(p.stderr or p.stdout)
        made.append(str(png))
    return made


# ---------------------------------------------------------------------------------------------------------------------
def png(path):
    """Width, height, channels and rows of bytes of a PNG; of 16 bits a channel the high byte."""
    b = Path(path).read_bytes(); pos, data = 8, b""
    while pos < len(b):
        n, kind = struct.unpack(">I4s", b[pos:pos + 8])
        if kind == b"IHDR": w, h, depth, ctype = struct.unpack(">IIBB", b[pos + 8:pos + 18])
        if kind == b"IDAT": data += b[pos + 8:pos + 8 + n]
        pos += 12 + n
    ch = {0: 1, 2: 3, 4: 2, 6: 4}[ctype] * (depth // 8)
    raw = zlib.decompress(data); rows, prev, step = [], bytearray(w * ch), w * ch + 1
    for y in range(h):
        f, line = raw[y * step], bytearray(raw[y * step + 1:(y + 1) * step])
        if f == 1:
            for i in range(ch, len(line)): line[i] = (line[i] + line[i - ch]) & 255
        elif f == 2:
            for i in range(len(line)): line[i] = (line[i] + prev[i]) & 255
        elif f == 3:
            for i in range(len(line)): line[i] = (line[i] + ((line[i - ch] if i >= ch else 0) + prev[i]) // 2) & 255
        elif f == 4:
            for i in range(len(line)):
                a, bb, c = (line[i - ch] if i >= ch else 0), prev[i], (prev[i - ch] if i >= ch else 0)
                pa, pb, pc = abs(bb - c), abs(a - c), abs(a + bb - 2 * c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else bb if pb <= pc else c)) & 255
        rows.append(line if depth == 8 else line[::2]); prev = line
    return w, h, ch // (depth // 8), rows


def seam(path):
    """How a map meets itself: the mean step across the left-right and top-bottom edges against the largest mean step between
    two neighbouring columns or rows anywhere inside. It repeats when neither edge steps more than the inside does."""
    w, h, ch, rows = png(path)
    def col(x): return b"".join(bytes(r[x * ch:(x + 1) * ch]) for r in rows)
    def diff(a, b): return sum(abs(p - q) for p, q in zip(a, b)) / len(a)
    inside_x = max(diff(col(x), col(x + 1)) for x in range(0, w - 1, max(1, w // 64)))
    inside_y = max(diff(rows[y], rows[y + 1]) for y in range(0, h - 1, max(1, h // 64)))
    ex, ey = diff(col(w - 1), col(0)), diff(rows[h - 1], rows[0])
    return {"edge_x": round(ex, 3), "inside_x": round(inside_x, 3), "edge_y": round(ey, 3), "inside_y": round(inside_y, 3), "repeats": ex <= inside_x * 1.05 + 0.02 and ey <= inside_y * 1.05 + 0.02}


def check(r, out, name, color=None, sets=None):
    """Cook the maps small and prove each meets itself at the edges."""
    info = compile(r, Path(out) / "_check", name, 512, color, sets)
    res = {m: seam(Path(out) / "_check" / name / f"{m}.png") for m in info["outputs"]}
    return {"repeats": all(x["repeats"] for x in res.values()), "maps": res}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("recipe"); ap.add_argument("--out", required=True); ap.add_argument("--name")
    ap.add_argument("--condition"); ap.add_argument("--color"); ap.add_argument("--size", type=int, default=2048)
    ap.add_argument("--set", action="append", default=[], help="a parameter of the material for the maps and pictures, such as dirt=0.8")
    ap.add_argument("--render", nargs="?", const="1m,ball,5m", help="pictures: 1m (a square metre on a plane), ball, 5m (five metres, to look for the repeat); all, or those named")
    ap.add_argument("--check", action="store_true", help="prove the maps repeat without a seam")
    A = ap.parse_args()
    r = recipe(A.recipe, A.condition)
    sets = {a: json.loads(b) for a, b in (x.split("=", 1) for x in A.set)}
    name = A.name or (r.get("made_of") or r["structure"]["kind"]) + (f"_{A.condition}" if A.condition else "")
    info = compile(r, A.out, name, A.size, A.color, sets, A.render.split(",") if A.render else False)
    if A.check: info["tiling"] = check(r, A.out, name, A.color, sets)
    print(json.dumps(info, indent=1))
    sys.exit(0 if not A.check or info["tiling"]["repeats"] else 1)


if __name__ == "__main__":
    main()
