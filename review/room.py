"""blender -b --python room.py -- room.glb out_dir [views, comma separated]
Pictures of a generated room, to judge it as a place: `cut`, from above with the two near walls and the ceiling taken off,
and `eye1`..`eye4`, from a person's eyes (1.6 m) in each corner with every wall in place. Default: cut,eye1,eye3.
Reads the walls and what hangs on them by name (room.wall_s..., room.ceiling, <box>.<part>) and from <room>.blockout.json next to
the model when it is there. An unbaked model gets its paint, dirt and scuffs from the position in the room, so nothing
repeats; those pictures are stamped PREVIEW. A baked model is shown as it is."""
import json
import math
import os
import struct
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from render_device import device  # noqa: E402

a = sys.argv[sys.argv.index("--") + 1:]
glb, out = a[0], a[1]
views = [x for x in (a[2].split(",") if len(a) > 2 else []) if x] or ["cut", "eye1", "eye3"]
raw = open(glb, "rb").read(); doc = json.loads(raw[20:20 + struct.unpack("<I", raw[12:16])[0]])
baked = bool(doc["asset"].get("extras", {}).get("baked"))
side = glb[:-4] + ".blockout.json"
plan = json.load(open(side)) if os.path.exists(side) else {"boxes": []}
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
bpy.ops.import_scene.gltf(filepath=glb)
obs = [o for o in sc.objects if o.type == "MESH"]
bpy.context.view_layer.update()


def hull(os_):
    p = [o.matrix_world @ Vector(c) for o in os_ for c in o.bound_box]
    return Vector(min(v[i] for v in p) for i in range(3)), Vector(max(v[i] for v in p) for i in range(3))


floor = [o for o in obs if o.name.startswith("room.floor")]
lo, hi = hull(floor or obs); top = hull(obs)[1].z
wall = 0.15
x0, x1, y0, y1 = lo.x + wall, hi.x - wall, lo.y + wall, hi.y - wall
H = plan["room"][2] / 1000 if "room" in plan else top


def node(t, kind): return next(n for n in t.nodes if n.type == kind)


def aged(m):
    """Colour and roughness that vary by the place in the room: broad fading, fine grain, dirt low down and in corners, scuffed edges."""
    t = m.node_tree; b = node(t, "BSDF_PRINCIPLED"); n, k = t.nodes, t.links
    if b.inputs["Emission Strength"].default_value > 0 and max(b.inputs["Emission Color"].default_value[:3]) > 0: return
    for i in ("Base Color", "Roughness", "Metallic"):
        for l in list(b.inputs[i].links): k.remove(l)
    f = next((x for x in doc["materials"] if x["name"] == m.name.split(".")[0]), {}).get("pbrMetallicRoughness", {})
    col = f.get("baseColorFactor", [.5, .5, .5, 1]); met = f.get("metallicFactor", 0); rou = f.get("roughnessFactor", .6)
    geo = n.new("ShaderNodeNewGeometry"); xyz = n.new("ShaderNodeSeparateXYZ"); k.new(geo.outputs["Position"], xyz.inputs[0])

    def noise(scale, detail=4, rough=.6):
        q = n.new("ShaderNodeTexNoise"); q.inputs["Scale"].default_value = scale; q.inputs["Detail"].default_value = detail; q.inputs["Roughness"].default_value = rough
        k.new(geo.outputs["Position"], q.inputs["Vector"]); return q.outputs[0]

    def span(v, a0, a1, b0, b1):
        q = n.new("ShaderNodeMapRange"); q.inputs[1].default_value, q.inputs[2].default_value, q.inputs[3].default_value, q.inputs[4].default_value = a0, a1, b0, b1; k.new(v, q.inputs[0]); return q.outputs[0]

    def op(kind, p, q):
        o = n.new("ShaderNodeMath"); o.operation = kind; o.use_clamp = True
        for i, v in enumerate((p, q)):
            if isinstance(v, (int, float)): o.inputs[i].default_value = v
            else: k.new(v, o.inputs[i])
        return o.outputs[0]

    def mix(fac, p, q):
        o = n.new("ShaderNodeMix"); o.data_type = "RGBA"; k.new(fac, o.inputs[0])
        for i, v in ((6, p), (7, q)):
            if isinstance(v, (tuple, list)): o.inputs[i].default_value = (*v[:3], 1)
            else: k.new(v, o.inputs[i])
        return o.outputs[2]
    broad, mid, fine = noise(.9, 3), noise(7, 5), noise(90, 3)
    ao = n.new("ShaderNodeAmbientOcclusion"); ao.inputs["Distance"].default_value = .12; ao.samples = 4
    nook = span(ao.outputs["AO"], .35, .85, 1, 0)
    low = span(xyz.outputs[2], 0.0, .5, 1, 0)
    pale = tuple(min(1, c * 1.12 + .015) for c in col[:3]); deep = tuple(c * .78 for c in col[:3])
    c1 = mix(span(broad, .35, .65, 0, 1), deep, pale)
    dirt = op("MULTIPLY", op("ADD", op("MULTIPLY", nook, .7), op("MULTIPLY", low, .35)), span(mid, .35, .65, .25, 1))
    c2 = mix(op("MULTIPLY", dirt, .6 if met < .5 else .45), c1, (.055, .045, .035))
    if met < .5 and not m.name.startswith("M_Room"):   # painted: bare steel where edges are knocked
        bev = n.new("ShaderNodeBevel"); bev.samples = 4; bev.inputs["Radius"].default_value = .004
        d = n.new("ShaderNodeVectorMath"); d.operation = "DOT_PRODUCT"; k.new(bev.outputs[0], d.inputs[0]); k.new(geo.outputs["Normal"], d.inputs[1])
        edge = op("MULTIPLY", span(d.outputs["Value"], .985, .9, 0, 1), span(noise(28, 6, .7), .52, .60, 0, 1))
        c2 = mix(edge, c2, (.42, .42, .43)); k.new(op("MULTIPLY", edge, .9), b.inputs["Metallic"])
    else: b.inputs["Metallic"].default_value = met
    k.new(c2, b.inputs["Base Color"])
    k.new(op("ADD", span(fine, .3, .7, rou - .06, rou + .06), op("MULTIPLY", dirt, .3)), b.inputs["Roughness"])
    bump = n.new("ShaderNodeBump"); bump.inputs["Strength"].default_value = .25 if m.name.startswith("M_Room") else .06; bump.inputs["Distance"].default_value = .002
    k.new(noise(160 if m.name.startswith("M_Room") else 400, 2), bump.inputs["Height"]); k.new(bump.outputs[0], b.inputs["Normal"])


if not baked:
    for m in {s.material for o in obs for s in o.material_slots if s.material}: aged(m)

w = bpy.data.worlds.new("w"); sc.world = w; w.use_nodes = True; bg = node(w.node_tree, "BACKGROUND"); bg.inputs[0].default_value = (.75, .82, .95, 1)
cd = bpy.data.cameras.new("c"); cam = bpy.data.objects.new("c", cd); sc.collection.objects.link(cam); sc.camera = cam; cd.clip_start = .02; cd.clip_end = 200
sc.render.engine = "CYCLES"; sc.cycles.device = device(); sc.cycles.samples = 64; sc.cycles.use_denoising = True; sc.cycles.max_bounces = 6
sc.render.use_persistent_data = True; sc.render.resolution_x, sc.render.resolution_y = 1600, 1000; sc.view_settings.view_transform = "AgX"
# light from under each of the room's own lamps; a room without any gets a row under the ceiling
lamps = {}
for o in obs:
    if o.name.startswith("room.lamp"): lamps.setdefault(o.name.split(".")[1], []).append(o)
spots = [((p + q) / 2, p.z, q - p) for p, q in map(hull, lamps.values())] or [(Vector((x0 + (i + .5) * (x1 - x0) / 3, (y0 + y1) / 2, 0)), H, Vector((.2, 1.2, 0))) for i in range(3)]
for c, z, s in spots:
    l = bpy.data.lights.new("a", "AREA"); l.shape = "RECTANGLE"; l.size, l.size_y = max(s.x, .15), max(s.y, .15); l.energy = 55; l.color = (1, .96, .9)
    o = bpy.data.objects.new("a", l); o.location = (c.x, c.y, z - .02); o.visible_camera = False; sc.collection.objects.link(o)
sun = bpy.data.lights.new("s", "SUN"); sun.energy = 2.2; sun.angle = .5; so = bpy.data.objects.new("s", sun); so.rotation_euler = (Vector((.5, .7, -1.3))).to_track_quat("-Z", "Y").to_euler(); sc.collection.objects.link(so)


def shoot(name): sc.render.filepath = f"{out}/{name}.png"; bpy.ops.render.render(write_still=True)


def look(at, to): cam.location = at; cam.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()


hung = {b["id"]: b.get("wall") for b in plan["boxes"] if b.get("wall")}
flat = {b["id"] for b in plan["boxes"] if b["kind"] in ("door", "panel", "wallitem")}


def hide(walls, roof):
    for o in obs:
        n = o.name; box = n.split(".")[0]
        o.hide_render = (roof and n.startswith(("room.ceiling", "room.lamp"))) or any(n.startswith(f"room.{part}_{s}") for s in walls for part in ("wall", "skirt", "dado")) or (hung.get(box) in walls and box in flat) or any(n.startswith(f"sys.{s}_") for s in walls)


mid = Vector(((x0 + x1) / 2, (y0 + y1) / 2, 0)); size = math.hypot(x1 - x0, y1 - y0)
if "cut" in views:
    # take off the two walls with the least standing against them on opposite pairs, so that the camera sees faces and not backs
    n_on = lambda s: sum(1 for b in plan["boxes"] if b.get("wall") == s and b["kind"] not in ("door", "panel", "wallitem"))
    ns = "s" if n_on("s") <= n_on("n") else "n"; ew = "w" if n_on("w") <= n_on("e") else "e"
    hide((ns, ew), True); bg.inputs[1].default_value = .9; sun.energy = 2.2; cd.lens = 50
    d = Vector((-.8 if ew == "w" else .8, -1.05 if ns == "s" else 1.05, .85)).normalized()
    so.rotation_euler = (Vector((-d.x * .4, -d.y * .9, -1.3))).to_track_quat("-Z", "Y").to_euler()
    look(mid + Vector((0, 0, .7)) + d * size * 1.62, mid + Vector((0, 0, .75))); shoot("cut")
cd.lens = 19; sun.energy = 0; bg.inputs[1].default_value = .25
for k, (sx, sy) in enumerate(((-1, -1), (1, -1), (1, 1), (-1, 1)), 1):
    if f"eye{k}" not in views: continue
    hide((), False)
    at = Vector((x0 + .35 if sx < 0 else x1 - .35, y0 + .35 if sy < 0 else y1 - .35, 1.65))
    # stand where nothing is in the face: slide out of a corner that is taken
    solid = [hull([o]) for o in obs if not o.name.startswith("room.")]
    for step in range(12):
        if not any(p.x - .3 < at.x < q.x + .3 and p.y - .3 < at.y < q.y + .3 and q.z > 1.2 for p, q in solid): break
        at += (mid + Vector((0, 0, 1.65)) - at) * .1
    look(at, mid + (mid - Vector((at.x, at.y, 0))) * .35 + Vector((0, 0, 1.05))); shoot(f"eye{k}")
