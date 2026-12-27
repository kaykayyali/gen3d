"""Bake a gen3d model: the shared texture-bake skill (Blender UVs, TextureCraft bake and wear), then the textures go
back on the model the engine made (its parts, names, ports and places are kept).

  python bake.py scene.json model.glb out.glb [--size N] [--exact-uv] [--full-check] [--keep work_dir] [--worn 0..1]

UVs are packed the fast way, with a warning; --exact-uv packs them the original way, for a picture-perfect model.

Before the bake one quick check runs, on the packed UVs: packing happens after the generator, so the generator cannot vouch
for it. What the generator does vouch for (closed, right way out, no empty triangles, nothing moving cuts in) it checks on every
build. --full-check adds the slow proof of the mesh (surfaces crossing themselves, faces in one plane, folded or
overlapping UVs): run it when a generator is new or has changed, not for every model it makes (Kay, 2026-12-22).

The finish of each material comes from the scene ("finish" on a material), else from the recipe gen3d wrote into the model:
what it is made of (crates/shape/src/materials.yaml) and the condition it is in (conditions.yaml). The skill is found at TEXTURE_BAKE, else in the installed
skills (~/.claude/skills/texture-bake), else in the agent-base checkout. Needs numpy, scipy and
Pillow, as the skill's scrape.py does.

Wear is painted from the shape of the part, with one setting, --worn: wear.py, described in WEAR.md.
"""
import argparse, array, json, os, shutil, subprocess, sys, tempfile, time
from pathlib import Path


def skill_dir():
    for d in (os.environ.get("TEXTURE_BAKE"), Path.home() / ".claude/skills/texture-bake", Path.home() / "projects/agent-base/skills/texture-bake"):
        if d and (Path(d) / "tc.py").exists():
            return Path(d)
    sys.exit("the texture-bake skill is not installed: set TEXTURE_BAKE to its folder")


SKILL = skill_dir()
sys.path.insert(0, str(SKILL))
import glb, tc  # noqa: E402
import scrape, wear  # noqa: E402  (numpy and scipy, as the skill's own scrape.py)

KEPT = ("scratches", "oil", "dust", "stains", "watermarks")   # marks of the material, not of the shape


def finishes(mats, scene_mats, worn):
    """A finish per glTF material: the scene's own (M_<name>), else the recipe the model carries (materials.yaml, with the
    room's condition worked in); the skill fills the rest."""
    out = {}
    for m in mats:
        n = m["name"]
        s = scene_mats.get(n[2:]) if n.startswith("M_") else None
        if s and "finish" in s: out[n] = dict(s["finish"])
        elif (m.get("extras") or {}).get("finish"):
            f = dict(m["extras"]["finish"]); w = f.get("wear", {})
            # wear.py lays chips, rust, dirt and grime by the shape; of the recipe's own marks the rest stays
            f["marks"] = {k: v for k, v in w.items() if k in KEPT and not (k == "scratches" and f.get("under"))}
            out[n] = f
        # The numbers come from the engine's own file. The UV step goes through Blender, which leaves out a value that is glTF's
        # default (metallicFactor 1.0), and the skill takes a missing one for 0: every bare metal was baked as paint.
        pbr = m.get("pbrMetallicRoughness", {})
        f = out.setdefault(n, {"under": "steel"})
        for k, v in (("color", pbr.get("baseColorFactor", [1.0] * 4)[:3]), ("roughness", pbr.get("roughnessFactor", 1.0)), ("metallic", pbr.get("metallicFactor", 1.0))): f.setdefault(k, v)
        f["wear"] = {k: 1.0 for k in LAYERS[stuff(f)]} if worn > 0 else {}
    return out


# what the engine's conditions (conditions.yaml) stand for here
WORN = {"new": 0.0, "kept": 0.2, "dusty": 0.3, "greasy": 0.4, "worn": 0.5, "wet": 0.6, "filthy": 0.8, "rusted_out": 1.0}


def how_worn(asked, scene):
    c = scene.get("condition"); c = c.get("like") if isinstance(c, dict) else c
    return max(0.0, min(1.0, float(next(v for v in (asked, scene.get("worn"), WORN.get(c), 0.5) if v is not None))))


def stuff(f):
    """What wear can do to a material: paint chips, metal rubs bright and rusts or tarnishes, anything else only gets dirty."""
    if f["metallic"] > 0.5: return "steel" if f.get("made_of", "steel") in ("steel", "cast_iron", "iron") else "metal"
    return "paint" if f.get("under") else "other"


# kind of wear -> colour, roughness, metalness, opacity, step in the surface; bottom layer first
BARE, RUST, DIRT = ("#3a342f", 0.6, 0.55, 1.0, -0.004), ("#80491f", 0.88, 0.0, 0.95, -0.004), ("#241c13", 0.9, 0.0, 0.8, 0.0)
FILM = (*DIRT[:3], 0.45, 0.0)      # on bare metal dirt is a film: the metal still shows through (test_metal.py)
STAIN = ("stained", 0.75, 0.0, 0.75, 0.0)      # the paint itself, browned: tan on cream, dark on red
LAYERS = {"paint": {"stain": STAIN, "rim": ("#a58a62", 0.8, 0.0, 0.8, -0.002), "rust": RUST, "bare": BARE, "dirt": ("#3a2614", 0.9, 0.0, 0.75, 0.0)},
          "steel": {"polish": ("#a4a6a8", 0.3, 1.0, 0.6, 0.0), "rust": RUST, "dirt": FILM},
          "metal": {"polish": (None, 0.25, 1.0, 0.7, 0.0), "dirt": FILM},
          "other": {"dirt": DIRT}}


def on_last_effect(run):
    """Session.run, where the effect "@last" is the one the step before it made: its number is not known beforehand."""
    def step(self, cid, params, *a, **k):
        if params.get("effect") == "@last": params = {**params, "effect": self.last_effect}
        got = run(self, cid, params, *a, **k)
        if isinstance(got, dict) and got.get("effect") is not None: self.last_effect = got["effect"]
        return got
    return step


def grained(reach):
    """tc.py's layers with a recipe's `bump` and `vary` put between the base and the wear. The patterns are laid through the
    model from three sides, not along its UVs, so they cross a seam unbroken and are as large as the recipe says on every part.
    A pattern may say how it is laid instead ("lay", the settings of TextureCraft's layer.fill.projection): the grain of a
    barrel's staves runs along them only when it goes round the barrel (cylindrical), whatever side is looked at.
    reach: half the model's diagonal in mm, the size TextureCraft gives one mark at scale 1."""
    plain = tc.layer_steps
    def steps(f, base_dir, work, scraped=None):
        bare = {k: v for k, v in f.items() if k != "wear"}
        out = plain(bare, base_dir, work)
        def pattern(p, floor=2.0): return {"procedural": p["pattern"], "scale": round(reach / max(p["mm"], floor), 3)}
        b = f.get("bump")
        if b:
            a = b.get("amount", 0.2) * 0.02
            out.append(("layer.fill.set", {"channel": "height", **pattern(b), "low": -a, "high": a}))
            out.append(("layer.fill.projection", {"projection": "triplanar", **(b.get("lay") or {})}))
        for i, p in enumerate(f.get("vary") or []):
            c = [max(0.0, min(1.0, x * p.get("shade", 1.0))) for x in f["color"]]
            r = max(0.04, min(1.0, f["roughness"] + p.get("rough", 0.0)))
            out += [("layer.add.fill", {"name": f"{p['pattern']} {i + 1}", "color": c, "roughness": r, "metallic": f["metallic"]}),
                    ("_mask", [("effect.add.fill", {"target": "mask", "projection": "triplanar", "contrast": 0.35, **pattern(p)}),
                               *([("layer.fill.projection", {"effect": "@last", **p["lay"]})] if p.get("lay") else []),
                               *([("effect.add.filter", {"target": "mask", "filter": "histogramScan", "position": 0.6, "contrast": p["patchy"]})] if p.get("patchy") else [])]),
                    ("layer.blend", {"channel": "all", "opacity": p.get("amount", 0.3)})]
        for kind, (color, rough, metal, opacity, step) in LAYERS[stuff(f)].items():      # wear.py's pictures
            if kind not in (scraped or {}): continue
            if color == "stained": color = [round(0.55 * x * k + 0.45 * r, 4) for x, k, r in zip(f["color"], (0.75, 0.55, 0.32), (0.36, 0.13, 0.035))]
            color = color or [min(1.0, 1.25 * x) for x in f["color"]]
            out += [("layer.add.fill", {"name": kind, "color": color, "roughness": rough, "metallic": metal}),
                    *([("layer.fill.set", {"channel": "height", "value": step})] if step else []),
                    ("_mask", [("effect.add.fill", {"target": "mask", "image": scraped[kind]})]), ("layer.blend", {"channel": "all", "opacity": opacity})]
        ao = {"generator": "ambientOcclusion", "sectionInvert": True}
        def cut(at): return ("effect.add.filter", {"target": "mask", "filter": "histogramScan", "position": at, "contrast": 0.7})
        for kind, w in (f.get("marks") or {}).items():
            a = w["amount"]
            def grain(p, mm=None): return ("effect.add.fill", {"target": "mask", "projection": "triplanar", "contrast": 0.3, **pattern({"pattern": p, "mm": mm or w["mm"]})})
            mask = {"scratches": [grain("scratches")],
                    "crevices": [("effect.add.generator", {**ao, "sectionContrast": 0.5})],
                    "grime": [("effect.add.generator", {**ao, "sectionContrast": 0.15})],
                    "dirt": [grain("grunge"), cut(0.35 + 0.3 * a)],
                    "dust": [("effect.add.generator", {"generator": "direction"})],
                    "stains": [("effect.add.generator", {"generator": "drippingRust", "dripsAxis": "y", "rustSpreading": 0.15, "dripsIntensity": 0.8})],
                    "rust": [("effect.add.generator", {"generator": "drippingRust", "dripsAxis": "y", "rustSpreading": round(0.15 + 0.4 * a, 3), "dripsIntensity": 1.0})],
                    "watermarks": [grain("clouds"), cut(0.5), ("effect.add.filter", {"target": "mask", "filter": "edgeDetect"})],
                    "oil": [grain("clouds"), cut(0.15 + 0.25 * a)]}[kind]
            c = w.get("color", "under")
            col, rough, met = (tc.METALS.get(f.get("under", "steel"), (f.get("under"), 0.5, 0.0))) if c == "under" else (c, w.get("rough", 0.8), f["metallic"] if kind == "scratches" else 0.0)
            out += [("layer.add.fill", {"name": kind, "color": col, "roughness": rough, "metallic": met}), ("_mask", mask),
                    ("layer.blend", {"channel": "all", "opacity": round(min(1.0, a * (1.0 if kind in ("rust", "oil", "scratches") else 0.85)), 3)})]
        return out
    return steps


Q = 1e-5   # 10 micrometres: the same point in both files


def key(p): return (round(p[0] / Q), round(p[1] / Q), round(p[2] / Q))


def retarget(engine_glb, tc_glb, out, size):
    """The engine's model with TextureCraft's UVs and materials: each corner of each triangle takes the UV that
    TextureCraft gave the same corner of the same triangle."""
    ji, bi = glb.read(engine_glb)
    jo, bo = glb.read(tc_glb)
    # TextureCraft's triangles, by material and corner positions
    wo = glb.world(jo)
    uvs = {}
    for ni, nd in enumerate(jo["nodes"]):
        if "mesh" not in nd: continue
        m = wo[ni]
        for p in jo["meshes"][nd["mesh"]]["primitives"]:
            P, U = glb.get(jo, bo, p["attributes"]["POSITION"]), glb.get(jo, bo, p["attributes"]["TEXCOORD_0"])
            I = glb.get(jo, bo, p["indices"])
            mat = jo["materials"][p["material"]]["name"]
            W = [key([sum(m[r][c] * v[c] for c in range(3)) + m[r][3] for r in range(3)]) for v in P]
            for t in range(0, len(I), 3):
                c = (W[I[t]], W[I[t + 1]], W[I[t + 2]])
                uvs[(mat, frozenset(c))] = {c[k]: U[I[t + k]] for k in range(3)}
    # the engine's own parts, rebuilt with the new UVs
    wi = glb.world(ji)
    new = bytearray()
    views, accs = [], []
    def put(data, target, comp, typ, count, mn=None, mx=None):
        o = len(new); new.extend(data)
        while len(new) % 4: new.append(0)
        views.append({"buffer": 0, "byteOffset": o, "byteLength": len(data), "target": target})
        a = {"bufferView": len(views) - 1, "componentType": comp, "count": count, "type": typ}
        if mn is not None: a["min"], a["max"] = mn, mx
        accs.append(a); return len(accs) - 1
    missing = 0
    meshes = []
    for mi, mesh in enumerate(ji["meshes"]):
        node = next(i for i, n in enumerate(ji["nodes"]) if n.get("mesh") == mi)
        m = wi[node]
        prims = []
        for p in mesh["primitives"]:
            P, N, I = glb.get(ji, bi, p["attributes"]["POSITION"]), glb.get(ji, bi, p["attributes"]["NORMAL"]), glb.get(ji, bi, p["indices"])
            extras = [(k, glb.get(ji, bi, a), ji["accessors"][a]["type"]) for k, a in p["attributes"].items() if k not in ("POSITION", "NORMAL", "TEXCOORD_0")]
            mat = ji["materials"][p["material"]]["name"]
            W = [key([sum(m[r][c] * v[c] for c in range(3)) + m[r][3] for r in range(3)]) for v in P]
            verts, idx, seen = [], [], {}
            for t in range(0, len(I), 3):
                c = (W[I[t]], W[I[t + 1]], W[I[t + 2]])
                hit = uvs.get((mat, frozenset(c)))
                if hit is None: missing += 1
                for k in range(3):
                    uv = hit[c[k]] if hit else (0.0, 0.0)
                    vk = (I[t + k], round(uv[0], 6), round(uv[1], 6))
                    if vk not in seen:
                        seen[vk] = len(verts); verts.append((P[I[t + k]], N[I[t + k]], uv, [vals[I[t + k]] for _, vals, _ in extras]))
                    idx.append(seen[vk])
            pos = array.array("f", [x for v in verts for x in v[0]])
            nor = array.array("f", [x for v in verts for x in v[1]])
            tex = array.array("f", [x for v in verts for x in v[2]])
            ind = array.array("I", idx)
            mn = [min(v[0][i] for v in verts) for i in range(3)]; mx = [max(v[0][i] for v in verts) for i in range(3)]
            q = dict(p)
            q["attributes"] = {"POSITION": put(pos.tobytes(), 34962, 5126, "VEC3", len(verts), mn, mx),
                               "NORMAL": put(nor.tobytes(), 34962, 5126, "VEC3", len(verts)),
                               "TEXCOORD_0": put(tex.tobytes(), 34962, 5126, "VEC2", len(verts))}
            for ei, (k, _, typ) in enumerate(extras):
                flat = array.array("f", [x for v in verts for x in (v[3][ei] if isinstance(v[3][ei], (tuple, list)) else (v[3][ei],))])
                q["attributes"][k] = put(flat.tobytes(), 34962, 5126, typ, len(verts))
            q["indices"] = put(ind.tobytes(), 34963, 5125, "SCALAR", len(idx))
            prims.append(q)
        meshes.append({**mesh, "primitives": prims})
    # TextureCraft's materials and pictures; the glow or the clearness the engine gave a material stays
    images = []
    for im in jo.get("images", []):
        v = jo["bufferViews"][im["bufferView"]]
        data = bo[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]]
        o = len(new); new.extend(data)
        while len(new) % 4: new.append(0)
        views.append({"buffer": 0, "byteOffset": o, "byteLength": len(data)})
        images.append({"bufferView": len(views) - 1, "mimeType": im.get("mimeType", "image/png")})
    by_name = {mt["name"]: mt for mt in jo["materials"]}
    mats = []
    for mt in ji["materials"]:
        t = dict(by_name.get(mt["name"], mt))
        if any(mt.get("emissiveFactor", [0, 0, 0])):
            t["emissiveFactor"] = mt["emissiveFactor"]
            if "extensions" in mt: t.setdefault("extensions", {}).update({k: v for k, v in mt["extensions"].items() if k == "KHR_materials_emissive_strength"})
        if "KHR_materials_transmission" in mt.get("extensions", {}): t.setdefault("extensions", {})["KHR_materials_transmission"] = mt["extensions"]["KHR_materials_transmission"]
        mats.append(t)
    j = dict(ji)
    j["meshes"], j["materials"], j["images"] = meshes, mats, images
    j["textures"], j["samplers"] = jo.get("textures", []), jo.get("samplers", [])
    j["accessors"], j["bufferViews"], j["buffers"] = accs, views, [{"byteLength": len(new)}]
    used = sorted({e for m in mats for e in m.get("extensions", {})})
    if used: j["extensionsUsed"] = used
    else: j.pop("extensionsUsed", None)
    j.pop("extensionsRequired", None)
    # the mark studio.sh looks for: only a model that went through the texture-bake route is shown as a result
    j.setdefault("asset", {}).setdefault("extras", {}).update(baked="texture-bake", baked_size=size,
        bare=[m["name"] for m in ji["materials"] if m.get("pbrMetallicRoughness", {}).get("metallicFactor", 1.0) > 0.5 or "KHR_materials_transmission" in m.get("extensions", {})])   # for studio.py room=auto
    glb.write(out, j, bytes(new))
    return missing


DENSITY = 4.0   # texels a millimetre: a scratch half a millimetre wide is two texels, not a smear


def density(path):
    """For each material, texels a millimetre of surface on a map one texel a side."""
    j, b = glb.read(path)
    area = {}
    for ni, nd in enumerate(j["nodes"]):
        if "mesh" not in nd: continue
        m = glb.world(j)[ni]
        for p in j["meshes"][nd["mesh"]]["primitives"]:
            P, U, I = (glb.get(j, b, x) for x in (p["attributes"]["POSITION"], p["attributes"]["TEXCOORD_0"], p["indices"]))
            W = [[sum(m[r][c] * v[c] for c in range(3)) for r in range(3)] for v in P]
            a = area.setdefault(j["materials"][p["material"]]["name"], [0.0, 0.0])
            for t in range(0, len(I), 3):
                (x, y, z), (u, v, w) = (W[i] for i in I[t:t + 3]), (U[i] for i in I[t:t + 3])
                e, g = [y[k] - x[k] for k in range(3)], [z[k] - x[k] for k in range(3)]
                n = (e[1] * g[2] - e[2] * g[1], e[2] * g[0] - e[0] * g[2], e[0] * g[1] - e[1] * g[0])
                a[0] += sum(q * q for q in n) ** 0.5; a[1] += abs((v[0] - u[0]) * (w[1] - u[1]) - (w[0] - u[0]) * (v[1] - u[1]))
    return {m: (uv / (g * 1e6)) ** 0.5 for m, (g, uv) in area.items() if g > 0}


def half_diagonal(path):
    j, b = glb.read(path)
    w = glb.world(j); lo, hi = [1e9] * 3, [-1e9] * 3
    for ni, nd in enumerate(j["nodes"]):
        for p in j["meshes"][nd["mesh"]]["primitives"] if "mesh" in nd else []:
            for v in glb.get(j, b, p["attributes"]["POSITION"]):
                q = [sum(w[ni][r][c] * v[c] for c in range(3)) + w[ni][r][3] for r in range(3)]
                lo, hi = list(map(min, lo, q)), list(map(max, hi, q))
    return 500.0 * sum((y - x) ** 2 for x, y in zip(lo, hi)) ** 0.5


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("scene"); ap.add_argument("glb"); ap.add_argument("out")
    ap.add_argument("--size", type=int, default=0, help="texels a side; by default as many as give every material DENSITY, 1024 to 4096"); ap.add_argument("--keep")
    ap.add_argument("--worn", type=float, help="how worn: 0 new, 0.5 years of use, 1 neglected; else the scene's \"worn\", else what its \"condition\" stands for, else 0.5")
    ap.add_argument("--exact-uv", action="store_true", help="the original, slower UV packing, for a picture-perfect model")
    ap.add_argument("--full-check", action="store_true", help="also prove the mesh, slowly: for a new or changed generator")
    A = ap.parse_args()
    t0 = time.time()
    scene = json.loads(Path(A.scene).read_text(encoding="utf-8")) if A.scene != "-" else {}
    ji, _ = glb.read(A.glb)
    work = Path(A.keep) if A.keep else Path(tempfile.mkdtemp(prefix="h3d-bake-"))
    work.mkdir(parents=True, exist_ok=True)
    uv = work / "uv.glb"
    r = subprocess.run([sys.executable, str(SKILL / "uv_pack.py"), A.glb, str(uv), "--own", *(["--exact"] if A.exact_uv else [])], capture_output=True, text=True)
    if r.returncode: sys.exit(r.stdout + r.stderr)
    packed = json.loads(r.stdout.splitlines()[-1])
    warning = packed.get("warning", "").replace("--exact", "--exact-uv")
    if warning: print("WARNING: " + warning, file=sys.stderr)
    t_uv = time.time()
    per_mm = density(uv)   # texels a millimetre on a map one texel wide
    if not A.size: A.size = next((n for n in (1024, 2048) if n * min(per_mm.values()) >= DENSITY), 4096)
    gate = subprocess.run([sys.executable, str(SKILL / "uv_report.py"), str(uv), "--size", str(A.size), "--json"], capture_output=True, text=True)
    uvr = json.loads(gate.stdout)
    # HaBB's mesh and UV proof (texture-bake mesh_check.py): surfaces crossing themselves (an inside-out cap), same-facing
    # coplanar faces, degenerate or zero-UV triangles, UV overlaps over a quarter texel, folded UV triangles, stretch.
    # Only with --full-check.
    mesh, proven = {}, True
    if A.full_check:
        mc = subprocess.run([sys.executable, str(SKILL / "mesh_check.py"), "--glb", str(uv), "--self-intersections", "--strict",
                             "--texture-size", str(A.size)], capture_output=True, text=True)
        line = next((l for l in mc.stdout.splitlines() if l.startswith("GEOMETRY_REPORT ")), "")
        mesh = json.JSONDecoder().raw_decode(line[len("GEOMETRY_REPORT "):])[0] if line else {"error": (mc.stdout + mc.stderr)[-1500:]}
        proven = mc.returncode == 0
    if gate.returncode or not proven:
        keys = ("same_mesh_crossings", "coplanar_pairs", "degenerate_triangles", "zero_area_uv", "uv_overlap_pairs", "uv_folded_triangles", "truncated", "error")
        print(json.dumps({"ok": False, "out": None, "refused": "the UV or mesh gate failed; nothing was baked",
                          "uv_gate": "pass" if gate.returncode == 0 else {m: x for m, x in uvr.items() if not x["pass"]},
                          "mesh_gate": ("pass" if A.full_check else "not run") if proven else {k: (mesh.get(k) if not isinstance(mesh.get(k), list) else mesh[k][:8]) for k in keys if mesh.get(k)},
                          "uv_glb": str(uv)}, indent=1))
        sys.exit(1)
    worn = how_worn(A.worn, scene)
    tc.layer_steps, seen, pictures = grained(half_diagonal(uv)), {}, {}
    def shaped(path, out_dir, size, amounts, seed=7):      # the skill asks kind by kind; the shape is read once
        if not pictures: pictures.update(wear.masks(path, out_dir, size, worn, report=seen))
        return {m: pictures[Path(out_dir).name][m] for m in amounts}
    tc.Session.run = on_last_effect(tc.Session.run)
    tc.UNDER, scrape.masks = set(wear.KINDS), shaped
    rep = tc.bake(uv, finishes(ji["materials"], scene.get("materials", {}), worn), work / "tc", A.size,
                  base_dir=Path(A.scene).parent if A.scene != "-" else Path("."))
    t1 = time.time()
    missing = retarget(A.glb, rep["textured_glb"], A.out, A.size)
    have = {m: round(A.size * d, 2) for m, d in per_mm.items()}
    ok = rep["ok"] and missing == 0
    print(json.dumps({"ok": ok, "out": A.out, "texture_sets": rep["texture_sets"], "triangles_without_uv": missing,
                      "uv_gate": "pass", "mesh_gate": "pass" if A.full_check else "not run: --full-check", "size": A.size, "texels_per_mm": have, "too_coarse": {m: d for m, d in have.items() if d < DENSITY},
                      "uv_packing": packed.get("packing"), **({"warning": warning} if warning else {}), "stalls": rep["stalls"], "worn": {"setting": worn, **seen, "share": rep["worn"]},
                      "seconds": {"uv": round(t_uv - t0, 1), **rep["seconds"], "retarget": round(time.time() - t1, 1)},
                      "project": rep["project"]}, indent=1))
    if not A.keep: shutil.rmtree(work, ignore_errors=True)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
