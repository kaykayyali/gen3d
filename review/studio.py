"""blender -b --python studio.py -- model.glb out_dir [close-up names, comma separated starts] [shots.json] [room=pale|dark|auto]
Review pictures for people: soft studio light with reflections so metal and roughness read, all six sides, and close-ups.
Writes front, back, left, right, top, bottom, close_<name>.png, and join_<k>_a/b.png: every place two parts touch, and
every point in shots.json ([x, y, z] in the engine's mm, z up), seen close from two sides, where a seam or a gap
of a few pixels shows. An entry {"name": "corner", "at": [x, y, z], "from": [x, y, z], "width": mm} in shots.json is a
camera of your own: close_<name>.png, looking at that place from that side, about that wide. Then face_<k>.png: every part over a tenth of the model seen square-on from its three largest
sides that nothing stands in front of, in plain light, where a halo, a fold or an inside-out face shows; and uv_<k>.png: the same views with every
material swapped for a UV grid, where stretch, seams and flipped islands show."""
import json
import math
import os
import struct
import sys

from mathutils.bvhtree import BVHTree

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from render_device import device  # noqa: E402

a = sys.argv[sys.argv.index("--") + 1:]
want = next((x[5:] for x in a if x.startswith("room=")), "pale"); a = [x for x in a if not x.startswith("room=")]
# The soft-light rooms. floor: its grey; sky: the colour at the horizon and above; look and stop: contrast and exposure.
# pale: even light, for shapes and paint. dark: a dark room with bright lamps, for metal and glass: metal shows itself by
# what it mirrors, and in an evenly pale room brass looks dull and flat. auto: dark when
# over a tenth of the surface is bare metal or glass.
ROOMS = {"pale": {"floor": (.36, .37, .39), "sky": ((.18, .19, .21), (.95, .97, 1)), "look": "None", "stop": 0},
         "dark": {"floor": (.2, .205, .215), "sky": ((.035, .036, .04), (.62, .63, .65)), "look": "AgX - Medium High Contrast", "stop": 0.4},
         "studio": {"floor": (.32, .33, .36), "sky": ((.20, .21, .24), (1.15, 1.18, 1.22)), "look": "AgX - Medium High Contrast", "stop": 0.15},
         # Hero dark cyclorama: 0.015 linear floor (renders sRGB ~55-75), glossy-only studio.exr reflections, narrow 5.8:1 strip lights.
         "hero": {"floor": (.015, .016, .018), "sky": ((.016, .017, .020), (.022, .024, .028)), "look": "AgX - Medium High Contrast", "stop": 0.0},
         # Night HDRI keeps a deep midnight-blue floor/sky (#0e1324 -> #1a2540) bright enough to avoid >30% near-black clipping.
         "night": {"floor": (.045, .055, .085), "sky": ((.028, .036, .072), (.072, .105, .195)), "look": "AgX - Medium High Contrast", "stop": 0.35}}
glb, out, focus = a[0], a[1], [x for x in (a[2].split(",") if len(a) > 2 else []) if x]
given = json.load(open(a[3])) if len(a) > 3 and a[3] else []
marks, own = [m for m in given if isinstance(m, list)], [m for m in given if isinstance(m, dict)]
raw = open(glb, "rb").read(); doc = json.loads(raw[20:20 + struct.unpack("<I", raw[12:16])[0]])
marks += doc["asset"].get("extras", {}).get("joins", [])   # where the engine welded or merged: no two parts touch there any more
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
bpy.ops.import_scene.gltf(filepath=glb)
for o in [o for o in list(sc.objects) if o.name.endswith("-colonly")]: bpy.data.objects.remove(o, do_unlink=True)
obs = [o for o in sc.objects if o.type == "MESH"]
if want == "auto":
    # what mirrors or lets light through: bake.py names it in the file, for the maps hide it; an unbaked file shows it itself
    bare = set(doc["asset"].get("extras", {}).get("bare") or [m["name"] for m in doc["materials"] if m.get("pbrMetallicRoughness", {}).get("metallicFactor", 1) > .5 or "KHR_materials_transmission" in m.get("extensions", {})])
    area = [(p.area, o.material_slots[p.material_index].name.split(".")[0] in bare) for o in obs if o.material_slots for p in o.data.polygons]
    want = "dark" if sum(x for x, b in area if b) > .1 * sum(x for x, _ in area) else "pale"
R = ROOMS[want]; print("RENDER room:", want)
bpy.context.view_layer.update()


def node(t, kind): return next(n for n in t.nodes if n.type == kind)


for m in {s.material for o in obs for s in o.material_slots if s.material}:
    b = node(m.node_tree, "BSDF_PRINCIPLED"); e = b.inputs["Emission Strength"]
    if e.default_value > 0 and max(b.inputs["Emission Color"].default_value[:3]) > 0: e.default_value = min(e.default_value, 2.0)
    if b.inputs["Transmission Weight"].default_value > 0:   # a pane throws no black shadow: Cycles would keep the lamps off what stands behind it
        t = m.node_tree; o = node(t, "OUTPUT_MATERIAL"); ray, clear, mix = (t.nodes.new("ShaderNode" + k) for k in ("LightPath", "BsdfTransparent", "MixShader"))
        t.links.new(ray.outputs["Is Shadow Ray"], mix.inputs[0]); t.links.new(b.outputs[0], mix.inputs[1]); t.links.new(clear.outputs[0], mix.inputs[2]); t.links.new(mix.outputs[0], o.inputs["Surface"])

# Wire tiling micro-detail normal + roughness maps (kaykayyali/gen3d#20) stored in glTF `extras.micro_detail`.
_doc_mats = {mt.get("name"): mt for mt in doc.get("materials", [])}
_md_mats = {n: mt["extras"]["micro_detail"] for n, mt in _doc_mats.items() if (mt.get("extras") or {}).get("micro_detail")}
if _md_mats:
    import atexit, shutil, tempfile
    _md_dir = tempfile.mkdtemp(prefix="gen3d-md-")
    atexit.register(lambda: shutil.rmtree(_md_dir, ignore_errors=True))
    _bin_off = 20 + struct.unpack("<I", raw[12:16])[0] + 8
    _img_cache = {}
    def _load_glb_tex(tex_idx):
        if tex_idx in _img_cache:
            return _img_cache[tex_idx]
        img_idx = doc["textures"][tex_idx]["source"]
        im_meta = doc["images"][img_idx]
        bv = doc["bufferViews"][im_meta["bufferView"]]
        start = _bin_off + bv.get("byteOffset", 0)
        p = os.path.join(_md_dir, f"tex_{tex_idx}.png")
        with open(p, "wb") as fh:
            fh.write(raw[start:start + bv["byteLength"]])
        bim = bpy.data.images.load(p, check_existing=True)
        bim.colorspace_settings.name = "Non-Color"
        bim.pack()
        _img_cache[tex_idx] = bim
        return bim
    for o in obs:
        uv_layers = list(o.data.uv_layers)
        if len(uv_layers) < 2:
            continue
        uv1_name = uv_layers[1].name
        for slot in o.material_slots:
            mat = slot.material
            if not mat or mat.get("_gen3d_md_wired"):
                continue
            spec = _md_mats.get(mat.name) or _md_mats.get(mat.name.split(".")[0])
            if not spec:
                continue
            t = mat.node_tree
            b = node(t, "BSDF_PRINCIPLED")
            rep = float(spec.get("repeat", 1.0))
            uvm = t.nodes.new("ShaderNodeUVMap"); uvm.uv_map = uv1_name
            mapping = t.nodes.new("ShaderNodeMapping")
            mapping.inputs["Scale"].default_value = (rep, rep, 1.0)
            t.links.new(uvm.outputs["UV"], mapping.inputs["Vector"])
            # Micro normal map (blended with existing macro normal when linked).
            ntex_info = spec.get("normalTexture")
            if ntex_info and "index" in ntex_info:
                nim = t.nodes.new("ShaderNodeTexImage")
                nim.image = _load_glb_tex(int(ntex_info["index"]))
                nim.extension = "REPEAT"
                t.links.new(mapping.outputs["Vector"], nim.inputs["Vector"])
                nmap = t.nodes.new("ShaderNodeNormalMap")
                nmap.uv_map = uv1_name
                n_scale = 1.0 if spec.get("calibrated") else float(ntex_info.get("scale", spec.get("strength", 0.5)))
                nmap.inputs["Strength"].default_value = n_scale
                t.links.new(nim.outputs["Color"], nmap.inputs["Color"])
                n_in = b.inputs["Normal"]
                if n_in.is_linked:
                    prev_sock = n_in.links[0].from_socket
                    for ln in list(n_in.links):
                        t.links.remove(ln)
                    geom_n = t.nodes.new("ShaderNodeNewGeometry")
                    vadd = t.nodes.new("ShaderNodeVectorMath"); vadd.operation = "ADD"
                    vsub = t.nodes.new("ShaderNodeVectorMath"); vsub.operation = "SUBTRACT"
                    vnorm = t.nodes.new("ShaderNodeVectorMath"); vnorm.operation = "NORMALIZE"
                    t.links.new(prev_sock, vadd.inputs[0])
                    t.links.new(nmap.outputs["Normal"], vadd.inputs[1])
                    t.links.new(vadd.outputs["Vector"], vsub.inputs[0])
                    t.links.new(geom_n.outputs["Normal"], vsub.inputs[1])
                    t.links.new(vsub.outputs["Vector"], vnorm.inputs[0])
                    t.links.new(vnorm.outputs["Vector"], n_in)
                else:
                    t.links.new(nmap.outputs["Normal"], n_in)
            # Micro roughness delta centered at 0.5 (= 0.0).
            rtex_info = spec.get("roughnessTexture")
            if rtex_info and "index" in rtex_info:
                rim = t.nodes.new("ShaderNodeTexImage")
                rim.image = _load_glb_tex(int(rtex_info["index"]))
                rim.extension = "REPEAT"
                t.links.new(mapping.outputs["Vector"], rim.inputs["Vector"])
                sub_n = t.nodes.new("ShaderNodeMath"); sub_n.operation = "SUBTRACT"
                sub_n.inputs[1].default_value = 0.5
                t.links.new(rim.outputs["Color"], sub_n.inputs[0])
                mul_n = t.nodes.new("ShaderNodeMath"); mul_n.operation = "MULTIPLY"
                mul_n.inputs[1].default_value = 2.0 * float(spec.get("rough_delta", 0.08))
                t.links.new(sub_n.outputs["Value"], mul_n.inputs[0])
                r_in = b.inputs["Roughness"]
                add_n = t.nodes.new("ShaderNodeMath"); add_n.operation = "ADD"
                if r_in.is_linked:
                    prev_r = r_in.links[0].from_socket
                    for ln in list(r_in.links):
                        t.links.remove(ln)
                    t.links.new(prev_r, add_n.inputs[0])
                else:
                    add_n.inputs[0].default_value = r_in.default_value
                t.links.new(mul_n.outputs["Value"], add_n.inputs[1])
                clamp_n = t.nodes.new("ShaderNodeClamp")
                fin_cls = ((_doc_mats.get(mat.name) or _doc_mats.get(mat.name.split(".")[0]) or {}).get("extras", {}).get("finish", {}).get("class") or "").lower()
                clamp_n.inputs["Min"].default_value = 0.88 if fin_cls == "textile" else 0.04
                clamp_n.inputs["Max"].default_value = 1.0
                t.links.new(add_n.outputs["Value"], clamp_n.inputs["Value"])
                t.links.new(clamp_n.outputs["Result"], r_in)
            mat["_gen3d_md_wired"] = True
    print("RENDER micro_detail mats:", sorted(_md_mats.keys()))


def hull(os):
    p = [o.matrix_world @ Vector(c) for o in os for c in o.bound_box]
    return Vector(min(v[i] for v in p) for i in range(3)), Vector(max(v[i] for v in p) for i in range(3))


lo, hi = hull(obs); mid, size = (lo + hi) / 2, (hi - lo).length
bpy.ops.mesh.primitive_plane_add(size=size * 30, location=(mid.x, mid.y, lo.z - size * 0.001)); fl = bpy.context.object
m = bpy.data.materials.new("floor"); m.use_nodes = True; b = node(m.node_tree, "BSDF_PRINCIPLED"); b.inputs["Base Color"].default_value = (*R["floor"], 1); b.inputs["Roughness"].default_value = .92 if want == "hero" else .9; fl.data.materials.append(m)
w = bpy.data.worlds.new("w"); sc.world = w; w.use_nodes = True; t = w.node_tree
if want == "hero":
    # Dark diffuse world + Blender's bundled studio.exr visible to glossy rays only.
    w_out = node(t, "OUTPUT_WORLD")
    bg_diff = node(t, "BACKGROUND")
    bg_diff.inputs[0].default_value = (0.014, 0.015, 0.018, 1.0)
    bg_diff.inputs[1].default_value = 1.0
    env_path = os.path.join(bpy.utils.resource_path("LOCAL"), "datafiles", "studiolights", "world", "studio.exr")
    lp = t.nodes.new("ShaderNodeLightPath")
    mix_w = t.nodes.new("ShaderNodeMixShader")
    bg_gloss = t.nodes.new("ShaderNodeBackground")
    if os.path.isfile(env_path):
        env_tex = t.nodes.new("ShaderNodeTexEnvironment")
        env_tex.image = bpy.data.images.load(env_path, check_existing=True)
        t.links.new(env_tex.outputs["Color"], bg_gloss.inputs[0])
        bg_gloss.inputs[1].default_value = 0.62
    else:
        bg_gloss.inputs[0].default_value = (0.20, 0.22, 0.25, 1.0)
        bg_gloss.inputs[1].default_value = 0.62
    t.links.new(lp.outputs["Is Glossy Ray"], mix_w.inputs[0])
    t.links.new(bg_diff.outputs["Background"], mix_w.inputs[1])
    t.links.new(bg_gloss.outputs["Background"], mix_w.inputs[2])
    t.links.new(mix_w.outputs["Shader"], w_out.inputs["Surface"])
    strip_spec = (
        ((-0.65, -0.75, 0.82), 1150, (1.0, 0.98, 0.95)),
        ((0.40, 0.95, 0.72), 820, (0.96, 0.98, 1.0)),
        ((0.95, -0.35, 0.42), 200, (0.88, 0.93, 1.0)),
    )
    for d, e, col in strip_spec:
        l = bpy.data.lights.new("strip", "AREA"); l.shape = "RECTANGLE"
        l.energy = e * 0.03 * size ** 2; l.size = 1.5 * size; l.size_y = 0.22 * size; l.color = col
        o = bpy.data.objects.new("strip", l)
        o.location = mid + Vector(d).normalized() * size * 1.6
        o.rotation_euler = (mid - o.location).to_track_quat("-Z", "Y").to_euler()
        sc.collection.objects.link(o)
else:
    # a sky that is lighter above than at the horizon, so metal has something to mirror
    g = node(t, "BACKGROUND"); ramp = t.nodes.new("ShaderNodeValToRGB"); geo = t.nodes.new("ShaderNodeTexCoord"); sep = t.nodes.new("ShaderNodeSeparateXYZ")
    t.links.new(geo.outputs["Generated"], sep.inputs[0]); t.links.new(sep.outputs["Z"], ramp.inputs[0]); t.links.new(ramp.outputs[0], g.inputs[0])
    ramp.color_ramp.elements[0].color = (*R["sky"][0], 1); ramp.color_ramp.elements[1].color = (*R["sky"][1], 1); ramp.color_ramp.elements[0].position = .45; g.inputs[1].default_value = 0.85 if want == "night" else 0.8
    if want == "night":
        # 3-color 3-point night lighting rig matching crates/shape/src/render.rs:
        # Warm Amber Key, Cool Cyan Fill, Magenta/Violet Rim + subtle overhead moonlight fill.
        lights_spec = (
            ((-0.65, -0.80, 0.68), 1850, 1.0, (1.0, 0.67, 0.33)),
            ((0.92, -0.32, 0.28), 950, 1.5, (0.22, 0.71, 1.0)),
            ((0.25, 0.92, 0.62), 1500, 0.9, (0.85, 0.27, 0.94)),
            ((-0.20, 0.10, 1.40), 220, 2.8, (0.45, 0.62, 0.95)),
        )
    elif want == "studio":
        lights_spec = (
            ((-0.60, -0.70, 0.70), 1250, 1.4, (1.0, 0.98, 0.95)),
            ((0.85, -0.25, 0.35), 550, 1.9, (0.88, 0.94, 1.0)),
            ((0.30, 0.85, 0.65), 760, 1.1, (0.98, 0.99, 1.0)),
            ((0.0, 0.0, 1.0), 620, 2.6, (1.0, 1.0, 1.0)),
        )
    else:
        lights_spec = (
            ((-1, -1.3, 1.4), 900, 1.4, (1.0, 1.0, 1.0)),
            ((1.4, -0.4, 0.8), 350, 1.8, (1.0, 1.0, 1.0)),
            ((0.6, 1.4, 1.2), 600, 1.0, (1.0, 1.0, 1.0)),
            ((0, 0, 1), 400, 2.5, (1.0, 1.0, 1.0)),
        )
    for d, e, s, col in lights_spec:
        l = bpy.data.lights.new("a", "AREA"); l.energy = e * 0.03 * size ** 2; l.size = s * size; l.color = col; o = bpy.data.objects.new("a", l)
        o.location = mid + Vector(d).normalized() * size * 1.6; o.rotation_euler = (mid - o.location).to_track_quat("-Z", "Y").to_euler(); sc.collection.objects.link(o)
cd = bpy.data.cameras.new("c"); cam = bpy.data.objects.new("c", cd); sc.collection.objects.link(cam); sc.camera = cam; cd.lens = 85 if want == "hero" else 50; cd.clip_start = size * 0.002; cd.clip_end = size * 60
sc.render.engine = "CYCLES"; sc.cycles.device = device(); sc.cycles.samples = 256 if want == "hero" else 24; sc.cycles.use_denoising = True; sc.cycles.denoising_prefilter = "FAST"; sc.cycles.max_bounces = 6
sc.render.use_persistent_data = True   # the model and its 4096 maps are loaded once, not for each of fifty pictures
sc.render.resolution_x, sc.render.resolution_y = 1100, 825; sc.view_settings.view_transform = "AgX"; sc.view_settings.look = R["look"]; sc.view_settings.exposure = R["stop"]


def shot(name, d, box, floor=True):
    fl.hide_render = not floor
    c, r = (box[0] + box[1]) / 2, (box[1] - box[0]).length / 2
    mult = 0.96 if want == "hero" else 0.8
    cam.location = c + Vector(d).normalized() * r * 1.1 / math.sin(math.atan(12 / cd.lens)) * mult
    cam.rotation_euler = (c - cam.location).to_track_quat("-Z", "Y").to_euler()
    sc.render.filepath = f"{out}/{name}.png"; bpy.ops.render.render(write_still=True)


def _inside_any(eye):
    """Whether world point `eye` lies inside any closed mesh in `obs`."""
    deps = bpy.context.evaluated_depsgraph_get()
    for o in obs:
        inv = o.matrix_world.inverted()
        p_loc = inv @ eye
        bb = [Vector(c) for c in o.bound_box]
        lo_o = Vector(min(v[i] for v in bb) for i in range(3))
        hi_o = Vector(max(v[i] for v in bb) for i in range(3))
        if any(p_loc[i] < lo_o[i] - 1e-4 or p_loc[i] > hi_o[i] + 1e-4 for i in range(3)):
            continue
        m3_inv = inv.to_3x3()
        for wdir in (Vector((0, 0, 1)), Vector((1, 0, 0))):
            d_loc = (m3_inv @ wdir).normalized()
            cur, hits, first_back = p_loc, 0, False
            for step in range(32):
                ok, loc, n, _ = o.ray_cast(cur, d_loc, depsgraph=deps)
                if not ok:
                    break
                if step == 0 and n.dot(d_loc) > 0:
                    first_back = True
                hits += 1
                cur = loc + d_loc * 1e-4
            if first_back or (hits % 2 == 1):
                return True
    return False


def _sight_clear(d, box):
    """(not_buried, clear_fraction): eye is outside all meshes and sightline to `c` is unobstructed."""
    c, r = (box[0] + box[1]) / 2, (box[1] - box[0]).length / 2
    mult = 0.96 if want == "hero" else 0.8
    eye = c + Vector(d).normalized() * r * 1.1 / math.sin(math.atan(12 / cd.lens)) * mult
    if _inside_any(eye):
        return False, 0.0
    delta = c - eye
    dist = delta.length
    if dist < 1e-6:
        return True, 1.0
    way = delta / dist
    hit, loc, n, _, o, _ = bpy.context.scene.ray_cast(bpy.context.evaluated_depsgraph_get(), eye, way, distance=dist)
    if not hit or o not in obs:
        return True, 1.0
    if (o.matrix_world.to_3x3() @ n).dot(way) > 0:
        return False, 0.0
    frac = (loc - eye).length / dist
    return frac >= 0.78, frac


def buried(d, box):
    """Whether the eye of this shot sits inside a closed part or is blocked before reaching the target."""
    ok, _ = _sight_clear(d, box)
    return not ok


for n, d in (("front", (-.55, -1.2, .55)), ("back", (.55, 1.2, .5)), ("left", (-1.2, .35, .45)), ("right", (1.2, -.35, .45)), ("top", (.1, -.45, 1.3))):
    shot(n, d, (lo, hi))
shot("bottom", (.15, -.5, -1.2), (lo, hi), floor=False)
for f in focus:
    near = [o for o in obs if o.name.startswith(f)]
    if not near: continue
    n0, n1 = hull(near); side = (n0 + n1) / 2 - mid
    side = Vector((side.x, side.y, side.z * 0.5))
    d = Vector((-.35, -1, .55)) if side.length < 0.08 * size else side.normalized() + Vector((-.2, -.25, .35))
    pad = Vector([max(n1[i] - n0[i] for i in range(3)) * 0.35] * 3)
    shot(f"close_{f}", d, (n0 - pad, n1 + pad))
for m in own:
    c, h = Vector(m["at"]) / 1000, Vector([m["width"] / 2000 / math.sqrt(3)] * 3)
    shot(f"close_{m['name']}", m["from"], (c - h, c + h), floor=m["from"][2] > 0)


# Joins: where two parts touch (their surfaces overlap or meet), and the points the caller names (welds, bends).
# Each is shot close from two sides, framed to about 12% of the model.
deps = bpy.context.evaluated_depsgraph_get()
trees = {o.name: BVHTree.FromObject(o, deps) for o in obs}
grow = 0.002 * size
def touches(p, q):
    a0, a1 = hull([p]); b0, b1 = hull([q])
    return all(a0[i] - grow <= b1[i] and b0[i] - grow <= a1[i] for i in range(3))
cell, spots = 0.08 * size, {}
for i, p in enumerate(obs):
    for q in obs[i + 1:]:
        if not touches(p, q): continue
        hits = trees[p.name].overlap(trees[q.name])
        if not hits: continue
        mp = p.matrix_world
        for f, _ in hits[:400]:
            c = mp @ p.data.polygons[f].center
            spots.setdefault((p.name, q.name) + tuple(round(c[k] / cell) for k in range(3)), []).append(c)
for m in marks:
    c = Vector([x / 1000.0 for x in m])
    spots.setdefault(("mark",) + tuple(round(c[k] / cell) for k in range(3)), []).append(c)
# named marks first, then every pair of touching parts in turn (its busiest place first), at most 10, each at least a
# fifth of the model from the others: one long contact (a hinge line, a leaf in its frame) must not take every picture
groups = {}
for k, ps in spots.items():
    groups.setdefault(k[:1] if k[0] == "mark" else k[:2], []).append(sum(ps, Vector()) / len(ps) if k[0] != "mark" else ps[0])
    groups.setdefault(("n",) + (k[:1] if k[0] == "mark" else k[:2]), []).append(len(ps))
order = []
for g in [g for g in groups if g[0] != "n"]:
    cs = [c for _, c in sorted(zip(groups[("n",) + g], groups[g]), key=lambda t: -t[0])]
    order.append((g[0] != "mark", cs))
order.sort(key=lambda t: t[0])
picked, far = [], 0.2 * size
while len(picked) < 10 and any(cs for _, cs in order):
    for _, cs in order:
        while cs:
            c = cs.pop(0)
            if all((c - o).length > far for o in picked): picked.append(c); break
        if len(picked) == 10: break
sc.cycles.samples = 24
half = Vector([0.06 * size] * 3)
for k, c in enumerate(picked):
    out_dir = c - mid; out_dir = Vector((out_dir.x, out_dir.y, 0)).normalized() if out_dir.length > 1e-9 else Vector((0, -1, 0))
    # the second side looks from behind the join; in a closed part (a cabinet, a valve body) that eye would sit inside
    # the metal and see black, so it then goes round to the side, and last comes from above
    side = Vector((-out_dir.y, out_dir.x, 0))
    front_cands = [
        out_dir + Vector((-.3, -.3, .5)),
        out_dir + Vector((.3, .3, .6)),
        side + out_dir * .5 + Vector((0, 0, .55)),
        -side + out_dir * .5 + Vector((0, 0, .55)),
        Vector((0, 0, 1)) + out_dir * .25,
    ]
    behind = [
        -out_dir + Vector((.3, .3, .25)),
        side + Vector((0, 0, .2)),
        -side + Vector((0, 0, .2)),
        out_dir + Vector((.3, .3, .9)),
        side + out_dir * .5 + Vector((0, 0, .45)),
        -side + out_dir * .5 + Vector((0, 0, .45)),
        out_dir + Vector((-.3, .3, .45)),
        Vector((0, 0, 1)) + out_dir * .25,
    ]
    def pick_view(cands):
        for v in cands:
            if not buried(v, (c - half, c + half)):
                return v
        return max(cands, key=lambda v: _sight_clear(v, (c - half, c + half))[1])
    for tag, d in (("a", pick_view(front_cands)), ("b", pick_view(behind))):
        shot(f"join_{k}_{tag}", d, (c - half, c + half), floor=tag == "a")


# Faces: square-on, in a light that keeps colours true (a sun from the camera, standard view), every big part's three
# largest sides. A face seen at a slant hides a halo or a fold; the six oblique views and the joins do not look at faces.
big = sorted((o for o in obs if (hull([o])[1] - hull([o])[0]).length > 0.1 * size), key=lambda o: -(hull([o])[1] - hull([o])[0]).length)
views = []
for o in big:
    # faces grouped by the way they face (within about 25 degrees), largest groups first: a part turned on its hinge is
    # still seen square-on, which an axis view is not
    groups = []
    m3 = o.matrix_world.to_3x3()
    for p in sorted(o.data.polygons, key=lambda p: -p.area):
        n = (m3 @ p.normal).normalized()
        g = next((g for g in groups if g[0].normalized().dot(n) > 0.9), None)
        if g: g[0] += n * p.area; g[1] += p.area; g[2].append(p.center)
        else: groups.append([n * p.area, p.area, [p.center]])
    n0, n1 = hull([o]); c, r = (n0 + n1) / 2, (n1 - n0).length / 2; seen = 0
    for v, _, at in sorted(groups, key=lambda g: -g[1]):
        d = v.normalized()
        # most of the side lies behind another part (a hinge barrel's back, against its frame): no picture, or one from inside
        eye = c + d * r * 3.8; at = at[::max(1, len(at) // 40)]
        if sum(any(trees[q.name].ray_cast(p + (eye - p).normalized() * r * 1e-3, eye - p)[0] for q in obs if q != o) for p in at) > 0.6 * len(at): continue
        seen += 1
        if seen > 3: break
        if abs(d.z) > 0.99: d = (d + Vector((0, -0.02, 0))).normalized()  # a hair off the pole so the camera has an up
        views.append((o, d))
views = views[:12]
sc.view_settings.view_transform = "Standard"; sc.view_settings.look = "None"; sc.view_settings.exposure = 0; sc.cycles.samples = 24
for l in [o for o in sc.objects if o.type == "LIGHT"]: l.hide_render = True
node(w.node_tree, "BACKGROUND").inputs[1].default_value = 0.35  # sun 2 + sky 0.35: a lit face shows about its own albedo
head = bpy.data.objects.new("head", bpy.data.lights.new("head", "SUN")); head.data.energy = 2.0; head.data.angle = 0.3; sc.collection.objects.link(head)
def face_shots(prefix):
    for k, (o, d) in enumerate(views):
        n0, n1 = hull([o]); pad = Vector([0.04 * (n1 - n0).length] * 3)
        # the sun 35 degrees off the view, so a glossy face does not mirror it straight back (a white sheen, not its colour)
        side = d.cross(Vector((0, 0, 1))) if abs(d.z) < 0.9 else d.cross(Vector((1, 0, 0)))
        head.rotation_euler = (-(d + 0.7 * side.normalized() + Vector((0, 0, 0.2)))).to_track_quat("-Z", "Y").to_euler()
        shot(f"{prefix}_{k}", d, (n0 - pad, n1 + pad), floor=False)
face_shots("face")
# the same views on a UV grid: every material's base colour from a coloured grid through its UV map
grid = bpy.data.images.new("uvgrid", 1024, 1024); grid.generated_type = "COLOR_GRID"
for m in {s.material for o in obs for s in o.material_slots if s.material}:
    t = m.node_tree; b = node(t, "BSDF_PRINCIPLED"); im = t.nodes.new("ShaderNodeTexImage"); im.image = grid
    for l in list(b.inputs["Base Color"].links): t.links.remove(l)
    t.links.new(im.outputs[0], b.inputs["Base Color"]); b.inputs["Metallic"].default_value = 0.0; b.inputs["Roughness"].default_value = 0.6
    for l in list(b.inputs["Metallic"].links) + list(b.inputs["Roughness"].links) + list(b.inputs["Normal"].links): t.links.remove(l)
    b.inputs["Emission Strength"].default_value = 0.0
sc.cycles.samples = 16
face_shots("uv")
