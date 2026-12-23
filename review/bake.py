"""Bake a gen3d model: the shared texture-bake skill (Blender UVs, TextureCraft bake and wear), then the textures go
back on the model the engine made (its parts, names, ports and places are kept).

  python bake.py scene.json model.glb out.glb [--size N] [--exact-uv] [--full-check] [--keep work_dir]

UVs are packed the fast way, with a warning; --exact-uv packs them the original way, for a picture-perfect model.

Before the bake one quick check runs, on the packed UVs: packing happens after the generator, so the generator cannot vouch
for it. What the generator does vouch for (closed, right way out, no empty triangles, nothing moving cuts in) it checks on every
build. --full-check adds the slow proof of the mesh (surfaces crossing themselves, faces in one plane, folded or
overlapping UVs): run it when a generator is new or has changed, not for every model it makes (Kay, 2026-12-22).

The finish of each material comes from the scene ("finish" on a material) or, for the engine's own materials
(screws, bolts, lamp trim, lens ...), from DEFAULTS below. The skill is found at TEXTURE_BAKE, else in the installed
skills (~/.claude/skills/texture-bake), else in the agent-base checkout. Python 3 stdlib only.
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

# the engine's own materials, by glTF material name: a finish like a scene's
DEFAULTS = {
    "M_Screw_BlackOxide": {"base": "steel_dark", "wear": {"edges": 0.5}},
    "M_Bolt_Zinc": {"base": "galvanized", "wear": {"dirt": 0.4}},
    "M_Rivet": {"base": "aluminium", "wear": {"dirt": 0.3}},
    "M_Lamp_Trim": {"base": "steel_stainless", "wear": {"dirt": 0.3, "grime": 0.2}},
    "M_Lamp_Lens": {"base": "glass_frosted", "wear": {}},
    "M_Fitting_Steel": {"base": "steel", "wear": {"dirt": 0.4}},
}


def finishes(names, scene_mats):
    """A finish per glTF material: the scene's own (M_<name>), else the engine's default; the skill fills the rest."""
    out = {}
    for n in names:
        s = scene_mats.get(n[2:]) if n.startswith("M_") else None
        if s and "finish" in s:
            out[n] = s["finish"]
        elif n in DEFAULTS:
            out[n] = DEFAULTS[n]
    return out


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
    # the mark studio.sh looks for: only a model that went through the texture-bake route is shown as a result
    j.setdefault("asset", {}).setdefault("extras", {}).update(baked="texture-bake", baked_size=size)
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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("scene"); ap.add_argument("glb"); ap.add_argument("out")
    ap.add_argument("--size", type=int, default=0, help="texels a side; by default as many as give every material DENSITY, 1024 to 4096"); ap.add_argument("--keep")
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
    rep = tc.bake(uv, finishes([m["name"] for m in ji["materials"]], scene.get("materials", {})), work / "tc", A.size,
                  base_dir=Path(A.scene).parent if A.scene != "-" else Path("."))
    t1 = time.time()
    missing = retarget(A.glb, rep["textured_glb"], A.out, A.size)
    have = {m: round(A.size * d, 2) for m, d in per_mm.items()}
    ok = rep["ok"] and missing == 0
    print(json.dumps({"ok": ok, "out": A.out, "texture_sets": rep["texture_sets"], "triangles_without_uv": missing,
                      "uv_gate": "pass", "mesh_gate": "pass" if A.full_check else "not run: --full-check", "size": A.size, "texels_per_mm": have, "too_coarse": {m: d for m, d in have.items() if d < DENSITY},
                      "uv_packing": packed.get("packing"), **({"warning": warning} if warning else {}), "stalls": rep["stalls"],
                      "seconds": {"uv": round(t_uv - t0, 1), **rep["seconds"], "retarget": round(time.time() - t1, 1)},
                      "project": rep["project"]}, indent=1))
    if not A.keep: shutil.rmtree(work, ignore_errors=True)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
