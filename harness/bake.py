"""Bake a gen3d model with TextureCraft: unwrap, bake mesh maps, layer each material's finish, and put the textures
back on the model the engine made (its parts, names, ports and places are kept).

  python bake.py scene.json model.glb out.glb [--size 2048] [--keep work_dir]

The finish of each material comes from the scene ("finish" on a material) or, for the engine's own materials
(screws, bolts, lamp trim, lens ...), from DEFAULTS below. Python 3 stdlib only.
"""
import argparse, array, json, math, os, shutil, struct, subprocess, sys, tempfile, time
from pathlib import Path

TC = os.environ.get("TEXTURECRAFT", r"C:\Program Files\TextureCraft\texturecraft-cli.exe")

# what each kind of wear looks like: the TextureCraft smart mask it uses, and what shows there
# (TextureCraft 0.7.3 headless hangs on scratches, edge_scratches, dust_top, ground_dirt, dirt_streaks and rust_cavities:
# they are left out until that is fixed)
MASKS = {
    "edges": "edge_wear", "chips": "paint_chips", "dirt": "dirt_cavities", "dust": "dust_cavities",
    "grime": "grunge", "rust": "rust_leaks", "stains": "water_stains",
}
UNDER = {"edges", "chips"}                        # these uncover what is under the finish; the rest lie on top of it
ON_TOP = {"dirt": ("#2e2a22", 0.92, 0.0), "dust": ("#8a8172", 0.95, 0.0), "grime": ("#3a352c", 0.85, 0.0),
          "rust": ("#6b2f12", 0.9, 0.0), "stains": ("#4a4438", 0.8, 0.0)}
METALS = {"steel": ("#8c8f93", 0.32, 1.0), "zinc": ("#a9aba6", 0.38, 1.0), "aluminium": ("#b9bbbe", 0.3, 1.0),
          "brass": ("#b08d4a", 0.35, 1.0), "primer": ("#5d5a52", 0.7, 0.0), "black": ("#1a1a1a", 0.5, 0.0)}

# TextureCraft's smart materials: a folder of layers with their own wear, put on whole
SMART = {"steel_painted_worn", "steel_painted_rust", "military_paint", "iron_rusted", "aluminium_scratched", "copper_patina",
         "bronze_statue", "brass_tarnished", "gold_dirty", "chrome_smudged", "wood_weathered", "wood_chipped_paint", "concrete_dirty",
         "brick_mossy", "plastic_dusty", "plastic_scuffed", "leather_worn", "stone_mossy", "paint_sun_faded", "steel_water_stained", "plastic_grimy"}

# the engine's own materials, by glTF material name: a finish like a scene's
DEFAULTS = {
    "M_Screw_BlackOxide": {"base": "steel_dark", "wear": {"edges": 0.5}},
    "M_Bolt_Zinc": {"base": "galvanized", "wear": {"dirt": 0.4}},
    "M_Rivet": {"base": "aluminium", "wear": {"dirt": 0.3}},
    "M_Lamp_Trim": {"base": "steel_stainless", "wear": {"dirt": 0.3, "grime": 0.2}},
    "M_Lamp_Lens": {"base": "glass_frosted", "wear": {}},
    "M_Fitting_Steel": {"base": "steel", "wear": {"dirt": 0.4}},
}


def finish_of(name, mat, scene_mats):
    """The finish for a glTF material: the scene's own (M_<name>), else the engine's default, else one from its colour."""
    s = scene_mats.get(name[2:]) if name.startswith("M_") else None
    if s and "finish" in s:
        f = dict(s["finish"])
    elif name in DEFAULTS:
        f = json.loads(json.dumps(DEFAULTS[name]))
    else:
        pbr = mat.get("pbrMetallicRoughness", {})
        metal = pbr.get("metallicFactor", 0) > 0.5
        f = {"wear": {"dirt": 0.35, "grime": 0.2} if metal else {"edges": 0.4, "dirt": 0.4}}
    pbr = mat.get("pbrMetallicRoughness", {})
    c = pbr.get("baseColorFactor", [0.5, 0.5, 0.5, 1])[:3]
    f.setdefault("color", c)
    f.setdefault("roughness", pbr.get("roughnessFactor", 0.5))
    f.setdefault("metallic", pbr.get("metallicFactor", 0.0))
    f.setdefault("under", "steel" if f["metallic"] < 0.5 else "black")
    return f


def layers_for(f):
    """TextureCraft steps for one texture set (already selected)."""
    steps = []
    if f.get("base", "").endswith((".mcmat", ".mcraft", ".tcmat")):
        steps.append({"id": "material.load", "params": {"path": Path(f["base"]).resolve().as_posix(), "top": True}})
    elif f.get("base") in SMART:
        steps.append({"id": "material.apply", "params": {"material": f["base"], "top": True}})
    elif f.get("base"):
        steps += [{"id": "layer.add.fill", "params": {"name": "base"}},
                  {"id": "layer.fill.material", "params": {"material": f["base"]}}]
        if "color" in f and f.get("tint", False):
            steps.append({"id": "layer.fill.set", "params": {"channel": "baseColor", "color": f["color"]}})
    else:
        steps.append({"id": "layer.add.fill", "params": {"name": "base", "color": f["color"], "roughness": f["roughness"], "metallic": f["metallic"]}})
    for kind, amount in (f.get("wear") or {}).items():
        if kind not in MASKS:
            raise SystemExit(f"finish: there is no wear {kind}; there are {', '.join(MASKS)}")
        if kind in UNDER:
            u = f["under"]
            col, rough, met = METALS.get(u, (u, 0.4, 1.0)) if isinstance(u, str) else (u, 0.4, 1.0)
        else:
            col, rough, met = ON_TOP[kind]
        steps += [{"id": "layer.add.fill", "params": {"name": kind, "color": col, "roughness": rough, "metallic": met}},
                  {"id": "mask.smart.apply", "params": {"name": MASKS[kind]}},
                  {"id": "layer.blend", "params": {"channel": "all", "opacity": max(0.0, min(1.0, float(amount)))}}]
    return steps


# ---- GLB in and out ----
def read_glb(p):
    b = Path(p).read_bytes()
    n = struct.unpack("<I", b[12:16])[0]
    j = json.loads(b[20:20 + n])
    rest = b[20 + n:]
    bn = rest[8:8 + struct.unpack("<I", rest[:4])[0]] if rest else b""
    return j, bn


def write_glb(p, j, bn):
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * (-len(js) % 4)
    bn += b"\0" * (-len(bn) % 4)
    out = struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(bn)) + struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(bn), 0x004E4942) + bn
    Path(p).write_bytes(out)


def get(j, bn, i):
    a = j["accessors"][i]
    v = j["bufferViews"][a["bufferView"]]
    k = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    t = {5126: "f", 5125: "I", 5123: "H", 5121: "B"}[a["componentType"]]
    arr = array.array(t)
    o = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    arr.frombytes(bn[o:o + a["count"] * k * arr.itemsize])
    return [tuple(arr[i * k:(i + 1) * k]) for i in range(a["count"])] if k > 1 else list(arr)


def matrix(nd):
    if "matrix" in nd:
        m = nd["matrix"]
        return [[m[c * 4 + r] for c in range(4)] for r in range(4)]
    tx, ty, tz = nd.get("translation", [0, 0, 0])
    x, y, z, w = nd.get("rotation", [0, 0, 0, 1])
    sx, sy, sz = nd.get("scale", [1, 1, 1])
    r = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
         [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
         [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]
    return [[r[0][0] * sx, r[0][1] * sy, r[0][2] * sz, tx], [r[1][0] * sx, r[1][1] * sy, r[1][2] * sz, ty],
            [r[2][0] * sx, r[2][1] * sy, r[2][2] * sz, tz], [0, 0, 0, 1]]


def mul(a, b): return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]


def world(j):
    """Each node's world matrix."""
    out = {}
    def walk(i, m):
        m = mul(m, matrix(j["nodes"][i])); out[i] = m
        for c in j["nodes"][i].get("children", []): walk(c, m)
    eye = [[1 if r == c else 0 for c in range(4)] for r in range(4)]
    roots = set(range(len(j["nodes"]))) - {c for n in j["nodes"] for c in n.get("children", [])}
    for r in sorted(roots): walk(r, eye)
    return out


Q = 1e-5   # 10 micrometres: the same point in both files


def key(p): return (round(p[0] / Q), round(p[1] / Q), round(p[2] / Q))


def retarget(engine_glb, tc_glb, out):
    """The engine's model with TextureCraft's UVs and materials: each corner of each triangle takes the UV that
    TextureCraft gave the same corner of the same triangle."""
    ji, bi = read_glb(engine_glb)
    jo, bo = read_glb(tc_glb)
    # TextureCraft's triangles, by material and corner positions
    wo = world(jo)
    uvs = {}
    for ni, nd in enumerate(jo["nodes"]):
        if "mesh" not in nd: continue
        m = wo[ni]
        for p in jo["meshes"][nd["mesh"]]["primitives"]:
            P, U = get(jo, bo, p["attributes"]["POSITION"]), get(jo, bo, p["attributes"]["TEXCOORD_0"])
            I = get(jo, bo, p["indices"])
            mat = jo["materials"][p["material"]]["name"]
            W = [key([sum(m[r][c] * v[c] for c in range(3)) + m[r][3] for r in range(3)]) for v in P]
            for t in range(0, len(I), 3):
                c = (W[I[t]], W[I[t + 1]], W[I[t + 2]])
                uvs[(mat, frozenset(c))] = {c[k]: U[I[t + k]] for k in range(3)}
    # the engine's own parts, rebuilt with the new UVs
    wi = world(ji)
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
            P, N, I = get(ji, bi, p["attributes"]["POSITION"]), get(ji, bi, p["attributes"]["NORMAL"]), get(ji, bi, p["indices"])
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
                        seen[vk] = len(verts); verts.append((P[I[t + k]], N[I[t + k]], uv))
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
            q["indices"] = put(ind.tobytes(), 34963, 5125, "SCALAR", len(idx))
            prims.append(q)
        meshes.append({**mesh, "primitives": prims})
    # TextureCraft's materials and pictures; a glow the engine gave a material stays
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
        mats.append(t)
    j = dict(ji)
    j["meshes"], j["materials"], j["images"] = meshes, mats, images
    j["textures"], j["samplers"] = jo.get("textures", []), jo.get("samplers", [])
    j["accessors"], j["bufferViews"], j["buffers"] = accs, views, [{"byteLength": len(new)}]
    used = sorted({e for m in mats for e in m.get("extensions", {})})
    if used: j["extensionsUsed"] = used
    else: j.pop("extensionsUsed", None)
    j.pop("extensionsRequired", None)
    write_glb(out, j, bytes(new))
    return missing


def batch(path, script, in_place=False):
    path.write_text(json.dumps(script, indent=1))
    try:
        # one worker thread: with more, TextureCraft 0.7.3 now and then stops for good while it cooks a smart mask after a bake
        r = subprocess.run([TC, "batch", str(path), "--no-prefs", "--threads", "1", *(["--in-place"] if in_place else [])],
                           capture_output=True, text=True, encoding="utf-8", timeout=900)
    except subprocess.TimeoutExpired:
        sys.exit(f"TextureCraft did not finish {path.name} in 15 minutes")
    try:
        res = json.JSONDecoder().raw_decode(r.stdout)[0]
    except ValueError:
        sys.exit(f"TextureCraft gave no result for {path.name}: {r.stdout[-800:]} {r.stderr[-800:]}")
    if res.get("failed"):
        sys.exit(f"TextureCraft failed in {path.name}: {json.dumps(res['failed'])[:1500]}")
    return res


def size_of(j):
    """World bounds of the model, metres."""
    w = world(j)
    lo, hi = [1e9] * 3, [-1e9] * 3
    for ni, nd in enumerate(j["nodes"]):
        if "mesh" not in nd: continue
        for p in j["meshes"][nd["mesh"]]["primitives"]:
            a = j["accessors"][p["attributes"]["POSITION"]]
            for corner in [(x, y, z) for x in (a["min"][0], a["max"][0]) for y in (a["min"][1], a["max"][1]) for z in (a["min"][2], a["max"][2])]:
                q = [sum(w[ni][r][c] * corner[c] for c in range(3)) + w[ni][r][3] for r in range(3)]
                lo = [min(u, v) for u, v in zip(lo, q)]; hi = [max(u, v) for u, v in zip(hi, q)]
    return lo, hi


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("scene"); ap.add_argument("glb"); ap.add_argument("out")
    ap.add_argument("--size", type=int, default=2048); ap.add_argument("--keep")
    ap.add_argument("--wear-scale", type=float, help="how much finer than TextureCraft's own the wear patterns are drawn (default: from the model's size)")
    A = ap.parse_args()
    t0 = time.time()
    scene = json.loads(Path(A.scene).read_text(encoding="utf-8")) if A.scene != "-" else {}
    scene_mats = scene.get("materials", {})
    ji, _ = read_glb(A.glb)
    work = Path(A.keep) if A.keep else Path(tempfile.mkdtemp(prefix="h3d-bake-"))
    work.mkdir(parents=True, exist_ok=True)
    mesh = work / "in.glb"; shutil.copy(A.glb, mesh)
    steps = [{"id": "file.new", "params": {"mesh": mesh.resolve().as_posix(), "resolution": A.size, "rebuildUvs": True}},
             {"id": "bake.run", "params": {"ts": "all"}}]
    names = [m["name"] for m in ji["materials"]]
    finishes = {}
    for ts, name in enumerate(names):
        f = finish_of(name, ji["materials"][ts], scene_mats)
        finishes[name] = f
        steps.append({"id": "textureSet.select", "params": {"ts": ts}})
        steps += layers_for(f)
    project = (work / "model.tcraft").resolve().as_posix()
    tc_out = work / "tc.glb"
    batch(work / "1_layers.json", {"steps": steps, "save": project})
    # the smart masks' patterns are drawn for things a metre or two across: drawn finer on a smaller model, so that a
    # chip is a chip and not a blotch the size of a panel
    lo, hi = size_of(ji)
    big = max(h - l for l, h in zip(lo, hi))
    tiling = A.wear_scale or max(1.0, min(12.0, 3.0 / max(big, 0.05)))
    looks = [{"id": "textureSet.select", "params": {"ts": ts}} for ts in range(len(names))]
    looks = [x for ts in range(len(names)) for x in (looks[ts], {"id": "project.inspect", "params": {}})]
    res = batch(work / "2_inspect.json", {"open": project, "steps": looks})
    fix = []
    for ts in range(len(names)):
        layers = res["results"][2 * ts + 1]["layers"]
        for l in layers:
            for e in (l.get("mask") or {}).get("effects", []):
                if e.get("kind") == "Fill" and "Triplanar" in (e.get("projectionSettings") or {}):
                    fix.append({"id": "layer.fill.projection", "params": {"effect": e["id"], "projection": "triplanar", "tiling": tiling}})
    fix.append({"id": "file.exportMesh", "params": {"path": tc_out.resolve().as_posix()}})
    batch(work / "3_scale_export.json", {"open": project, "steps": fix, "save": project}, in_place=True)
    t1 = time.time()
    missing = retarget(A.glb, tc_out, A.out)
    print(json.dumps({"ok": missing == 0, "out": A.out, "texture_sets": len(names), "finishes": finishes,
                      "triangles_without_uv": missing, "wear_scale": round(tiling, 2), "seconds": {"texturecraft": round(t1 - t0, 1), "retarget": round(time.time() - t1, 1)},
                      "project": str(work / "model.tcraft")}, indent=1))
    if not A.keep: shutil.rmtree(work, ignore_errors=True)
    sys.exit(0 if missing == 0 else 1)


if __name__ == "__main__":
    main()
