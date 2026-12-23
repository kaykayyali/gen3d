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
    """The material's recipe (extras.finish in the glb) as a Blender material laid through the room, so that nothing repeats:
    its grain, its layers, dirt in the corners, dust on what faces up, runs down the sides, paint knocked off the edges."""
    t = m.node_tree; b = node(t, "BSDF_PRINCIPLED"); n, k = t.nodes, t.links
    if b.inputs["Emission Strength"].default_value > 0 and max(b.inputs["Emission Color"].default_value[:3]) > 0: return
    for i in ("Base Color", "Roughness", "Metallic"):
        for l in list(b.inputs[i].links): k.remove(l)
    g = next((x for x in doc["materials"] if x["name"] == m.name), None) or next((x for x in doc["materials"] if x["name"] == m.name.rsplit(".", 1)[0]), {})
    f, fin = g.get("pbrMetallicRoughness", {}), (g.get("extras") or {}).get("finish") or {}
    wear = fin.get("wear", {})
    col = f.get("baseColorFactor", [.5, .5, .5, 1])[:3]; met = f.get("metallicFactor", 0); rou = f.get("roughnessFactor", .6)
    geo = n.new("ShaderNodeNewGeometry"); xyz = n.new("ShaderNodeSeparateXYZ"); k.new(geo.outputs["Position"], xyz.inputs[0])
    up = n.new("ShaderNodeSeparateXYZ"); k.new(geo.outputs["Normal"], up.inputs[0])

    def put(sock, v):
        if isinstance(v, (int, float)): sock.default_value = v
        elif isinstance(v, (tuple, list)): sock.default_value = (*v[:3], 1)
        else: k.new(v, sock)

    def scaled(v):
        q = n.new("ShaderNodeVectorMath"); q.operation = "MULTIPLY"; k.new(geo.outputs["Position"], q.inputs[0]); q.inputs[1].default_value = v; return q.outputs[0]

    def noise(scale, detail=4, rough=.6, by=None, twist=0.0):
        q = n.new("ShaderNodeTexNoise"); q.inputs["Scale"].default_value = scale; q.inputs["Detail"].default_value = detail; q.inputs["Roughness"].default_value = rough; q.inputs["Distortion"].default_value = twist
        k.new(by or geo.outputs["Position"], q.inputs["Vector"]); return q.outputs[0]

    def span(v, a0, a1, b0, b1):
        q = n.new("ShaderNodeMapRange"); q.inputs[1].default_value, q.inputs[2].default_value, q.inputs[3].default_value, q.inputs[4].default_value = a0, a1, b0, b1; k.new(v, q.inputs[0]); return q.outputs[0]

    def op(kind, p, q, clamp=True):
        o = n.new("ShaderNodeMath"); o.operation = kind; o.use_clamp = clamp; put(o.inputs[0], p); put(o.inputs[1], q); return o.outputs[0]

    def mix(fac, p, q):
        o = n.new("ShaderNodeMix"); o.data_type = "RGBA"; put(o.inputs[0], fac); put(o.inputs[6], p); put(o.inputs[7], q); return o.outputs[2]

    def blend(fac, p, q):
        o = n.new("ShaderNodeMix"); o.data_type = "FLOAT"; put(o.inputs[0], fac); put(o.inputs[2], p); put(o.inputs[3], q); return o.outputs[0]

    def pattern(p):
        """0 to 1, one mark about p.mm large"""
        s = 1000.0 / p["mm"]; w = p["pattern"]
        if w == "clouds": return span(noise(s * .6, 3), .35, .65, 0, 1)
        if w == "grunge": return span(noise(s * .8, 10, .74, twist=.15), .48, .62, 0, 1)
        if w == "smudges": return span(noise(s * .5, 7, .6, twist=.9), .48, .66, 0, 1)
        if w == "scratches":
            a = noise(1, 2, .5, scaled((s * 9, s * 9, s * .35))); c = noise(1, 2, .5, scaled((s * .35, s * 11, s * 11)))
            return op("MAXIMUM", span(a, .66, .72, 0, 1), span(c, .67, .73, 0, 1))
        if w in ("brushed", "woodGrain"): return span(noise(1, 5, .6, scaled((s * .12, s * 3, s * 3)), .4), .35, .65, 0, 1)
        if w in ("stripes", "weave"):
            def line(axis):
                q = n.new("ShaderNodeTexWave"); q.bands_direction = axis; q.inputs["Scale"].default_value = s / 6.28 * 2; k.new(geo.outputs["Position"], q.inputs["Vector"]); return q.outputs[1]
            return line("X") if w == "stripes" else op("MULTIPLY", line("X"), line("Z"))
        if w in ("cells", "hammered"):
            q = n.new("ShaderNodeTexVoronoi"); q.inputs["Scale"].default_value = s; k.new(geo.outputs["Position"], q.inputs["Vector"])
            c = n.new("ShaderNodeSeparateColor"); k.new(q.outputs["Color"], c.inputs[0]); return c.outputs[0] if w == "cells" else q.outputs["Distance"]
        return span(noise(s, 3), .35, .65, 0, 1)
    c, r, mt = tuple(col), rou, met
    for p in fin.get("vary", []):
        fac = op("MULTIPLY", pattern(p), min(1.0, p.get("amount", .3) * 1.1)); sh = p.get("shade", 1)
        c = mix(fac, c, tuple(min(1.0, x * sh + (.01 if sh > 1 else 0)) for x in col)); r = blend(fac, r, max(.05, min(1.0, rou + p.get("rough", 0))))
    # paint gone from the edges and in chips: what is under it shows
    e, ch = wear.get("edges", 0), wear.get("chips", 0)
    if e or ch:
        bev = n.new("ShaderNodeBevel"); bev.samples = 4; bev.inputs["Radius"].default_value = .006 + .006 * e
        d = n.new("ShaderNodeVectorMath"); d.operation = "DOT_PRODUCT"; k.new(bev.outputs[0], d.inputs[0]); k.new(geo.outputs["Normal"], d.inputs[1])
        gone = op("MULTIPLY", span(d.outputs["Value"], .97, .85, 0, 1), span(noise(26, 7, .72), .62 - .2 * e, .66 - .2 * e, 0, 1))
        if ch: gone = op("MAXIMUM", gone, op("MULTIPLY", span(noise(38, 6, .7), .69 - .05 * ch, .695 - .05 * ch, 0, 1), span(noise(1.7, 2), .5 - .1 * ch, .56 - .1 * ch, 0, 1)))
        under = fin.get("under", "steel")
        uc, ur, um = {"steel": ((.27, .27, .28), .4, 1), "zinc": ((.4, .4, .38), .4, 1), "aluminium": ((.5, .5, .5), .35, 1), "brass": ((.45, .27, .07), .35, 1), "primer": ((.12, .1, .085), .75, 0), "black": ((.01, .01, .01), .5, 0)}.get(under, None) or (tuple((int(under[x:x + 2], 16) / 255) ** 2.2 for x in (1, 3, 5)), .7, 0)
        c, r, mt = mix(gone, c, uc), blend(gone, r, ur), blend(gone, mt, um)
    def lay(amount, mask, colour, rough):
        nonlocal c, r, mt
        fac = op("MULTIPLY", mask, amount); c, r, mt = mix(fac, c, colour), blend(fac, r, rough), blend(fac, mt, 0.0)
    ao = n.new("ShaderNodeAmbientOcclusion"); ao.inputs["Distance"].default_value = .15; ao.samples = 6
    nook = span(ao.outputs["AO"], .3, .9, 1, 0); low = span(xyz.outputs[2], 0.0, .7, 1, 0); patch = span(noise(5, 7, .7), .38, .62, .1, 1)
    side = span(op("ABSOLUTE", up.outputs[2], 0), .3, .7, 1, 0)
    if wear.get("rust"):
        w = wear["rust"]; lay(.95, op("MULTIPLY", op("ADD", span(noise(9, 9, .75), .66 - .2 * w, .72 - .2 * w, 0, 1), op("MULTIPLY", nook, w)), span(noise(1.3, 3), .6 - .25 * w, .7 - .25 * w, 0, 1)), mix(noise(45, 5), (.16, .045, .012), (.045, .014, .007)), .92)
    if wear.get("stains"):
        run = noise(1, 5, .65, scaled((16, 16, .7))); lay(min(1, wear["stains"] * 1.1), op("MULTIPLY", op("MULTIPLY", span(run, .5, .68, 0, 1), side), span(noise(1.1, 2), .4, .6, .1, 1)), (.075, .058, .038), .8)
    if wear.get("grime"): lay(min(1, wear["grime"]), op("MULTIPLY", op("ADD", op("MULTIPLY", nook, .8), op("MULTIPLY", low, .45)), patch), (.03, .024, .017), .7)
    if wear.get("grime") and g.get("name", "").startswith("M_Room_Floor"):   # a floor is walked on and dripped on: trodden dirt and oil spots
        w = wear["grime"]; lay(w * .75, span(noise(1.4, 8, .68), .56 - .16 * w, .72 - .12 * w, 0, 1), (.035, .03, .024), .75)
        lay(min(1, w * 1.1), op("MULTIPLY", span(noise(3.2, 4, .5), .68 - .05 * w, .71 - .05 * w, 0, 1), span(noise(.7, 2), .45, .6, 0, 1)), (.012, .01, .008), .22)
    if wear.get("dirt"): lay(min(1, wear["dirt"]), op("MULTIPLY", op("ADD", nook, op("MULTIPLY", low, .3)), span(noise(18, 6, .7), .35, .6, .2, 1)), (.055, .043, .03), .92)
    if wear.get("dust"): lay(min(1, wear["dust"]) * .7, op("MULTIPLY", span(up.outputs[2], .4, .95, 0, 1), span(noise(3, 7, .65), .42, .62, .1, 1)), (.27, .24, .19), .97)
    put(b.inputs["Base Color"], c); put(b.inputs["Roughness"], r); put(b.inputs["Metallic"], mt)
    p = fin.get("bump")
    if p:
        bump = n.new("ShaderNodeBump"); bump.inputs["Strength"].default_value = min(1, p.get("amount", .2) * 1.2); bump.inputs["Distance"].default_value = .0015
        k.new(pattern({**p, "mm": max(p["mm"], 1.5)}), bump.inputs["Height"]); k.new(bump.outputs[0], b.inputs["Normal"])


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
