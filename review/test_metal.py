"""python test_metal.py <gen3d program> [work_dir] : metalness and glass through the whole route, on the test piece metal_glass
(crates/gen3d/tests/proto). The program makes it, bake.py bakes it, and the baked file is measured: the plate at 1.0 stays metal,
0.9 nearly so, 0.0 stays paint, the pane still lets light through. Needs what bake.py needs (Blender, TextureCraft) and Pillow."""
import io, json, os, subprocess, sys, tempfile
from pathlib import Path
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import bake  # noqa: E402
from PIL import Image  # noqa: E402


def metalness(path):
    """The median of the baked metalness map times its factor, for each material, over the texels that its triangles use."""
    j, b = bake.glb.read(path); out = {}
    for i, m in enumerate(j["materials"]):
        p = m["pbrMetallicRoughness"]; t = p.get("metallicRoughnessTexture")
        if not t: out[m["name"]] = p.get("metallicFactor", 1.0); continue
        v = j["bufferViews"][j["images"][j["textures"][t["index"]]["source"]]["bufferView"]]; o = v.get("byteOffset", 0)
        im = Image.open(io.BytesIO(b[o:o + v["byteLength"]])).convert("RGB"); w, h = im.size; px = im.load(); seen = []
        for mesh in j["meshes"]:
            for q in (q for q in mesh["primitives"] if q["material"] == i):
                U, I = bake.glb.get(j, b, q["attributes"]["TEXCOORD_0"]), bake.glb.get(j, b, q["indices"])
                for k in range(0, len(I), 3):
                    u, v_ = (sum(U[I[k + c]][a] for c in range(3)) / 3 for a in (0, 1)); seen.append(px[min(w - 1, int(u % 1 * w)), min(h - 1, int(v_ % 1 * h))][2] / 255)
        out[m["name"]] = sorted(seen)[len(seen) // 2] * p.get("metallicFactor", 1.0)
    return out


def roughness(path):
    """The median of the baked roughness map times its factor, for each material, over the texels that its triangles use."""
    j, b = bake.glb.read(path); out = {}
    for i, m in enumerate(j["materials"]):
        p = m["pbrMetallicRoughness"]; t = p.get("metallicRoughnessTexture")
        if not t: out[m["name"]] = p.get("roughnessFactor", 1.0); continue
        v = j["bufferViews"][j["images"][j["textures"][t["index"]]["source"]]["bufferView"]]; o = v.get("byteOffset", 0)
        im = Image.open(io.BytesIO(b[o:o + v["byteLength"]])).convert("RGB"); w, h = im.size; px = im.load(); seen = []
        for mesh in j["meshes"]:
            for q in (q for q in mesh["primitives"] if q["material"] == i):
                U, I = bake.glb.get(j, b, q["attributes"]["TEXCOORD_0"]), bake.glb.get(j, b, q["indices"])
                for k in range(0, len(I), 3):
                    u, v_ = (sum(U[I[k + c]][a] for c in range(3)) / 3 for a in (0, 1)); seen.append(px[min(w - 1, int(u % 1 * w)), min(h - 1, int(v_ % 1 * h))][1] / 255)
        out[m["name"]] = sorted(seen)[len(seen) // 2] * p.get("roughnessFactor", 1.0)
    return out


def main():
    work = Path(sys.argv[2] if len(sys.argv) > 2 else tempfile.mkdtemp(prefix="gen3d-metal-")); work.mkdir(parents=True, exist_ok=True); model, done = work / "test.glb", work / "baked.glb"
    if sys.argv[1] != "-":
        env = {**os.environ, "GEN3D_SCRIPTS": f"{HERE.parent / 'crates/gen3d/tests/proto'};{HERE.parent / 'scripts'}"}
        spec = work / "spec.json"; spec.write_text('{"size": 400}')
        r = subprocess.run([sys.argv[1], "make", "metal_glass", str(spec), "--out", str(model)], capture_output=True, text=True, env=env)
        if r.returncode: sys.exit(r.stdout + r.stderr)
    r = subprocess.run([sys.executable, str(HERE / "bake.py"), "-", str(model), str(done), "--size", "1024", "--keep", str(work / "bake")], capture_output=True, text=True)
    if r.returncode: sys.exit(r.stdout + r.stderr)
    j_src, _ = bake.glb.read(model)
    j_done, _ = bake.glb.read(done)
    got = metalness(done); rough = roughness(done)
    clear = {m["name"]: m.get("extensions", {}).get("KHR_materials_transmission", {}).get("transmissionFactor", 0) for m in j_done["materials"]}
    # the steel post stands in the box, where dirt gathers and covers part of the metal
    bad = [f"{n}: metalness {got[n]:.2f}, wanted {lo} to {hi}" for n, lo, hi in (("M_Test_Brass_100", .75, 1), ("M_Test_Brass_090", .65, .95), ("M_Test_Brass_000", 0, .2), ("M_Test_Steel", .3, 1), ("M_Test_Glass", 0, .2)) if not lo <= got[n] <= hi]
    bad += [f"{n}: lets {c} of the light through" for n, c in clear.items() if (c > .5) != (n == "M_Test_Glass")]
    bad += [f"{n}: glass roughness {rough[n]:.2f} too high" for n in ("M_Test_Glass",) if rough.get(n, 0) > .25]
    src_fin = {m["name"]: (m.get("extras") or {}).get("finish") for m in j_src["materials"]}
    done_fin = {m["name"]: (m.get("extras") or {}).get("finish") for m in j_done["materials"]}
    bad += [f"{n}: extras.finish dropped by retarget" for n, f in src_fin.items() if f and not done_fin.get(n)]
    rep_path = work / "bake" / "tc" / "report.json"
    if rep_path.exists():
        tc_rep = json.loads(rep_path.read_text(encoding="utf-8"))
        for n in ("M_Test_Brass_100", "M_Test_Brass_090", "M_Test_Glass"):
            if (tc_rep.get("finishes", {}).get(n, {}).get("wear") or {}).get("rust", 0) > 0:
                bad.append(f"{n}: nonferrous/optical received rust layer")
    print(json.dumps({"ok": not bad, "wrong": bad, "metalness": {k: round(v, 2) for k, v in got.items()}, "roughness": {k: round(v, 2) for k, v in rough.items()}, "clear": clear, "baked": str(done)}, indent=1)); sys.exit(bool(bad))


if __name__ == "__main__":
    main()
