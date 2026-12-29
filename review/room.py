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


def _mat_grain_axis(mat_name):
    """Detect dominant elongation axis (0=X, 1=Y, 2=Z in Blender Z-up space) for directional preview grain."""
    pts = []
    for o in obs:
        if any(s.material and (s.material.name == mat_name or s.material.name.rsplit(".", 1)[0] == mat_name) for s in o.material_slots):
            pts.extend(o.matrix_world @ Vector(c) for c in o.bound_box)
    if not pts:
        return 2
    ext = [max(v[k] for v in pts) - min(v[k] for v in pts) for k in range(3)]
    return max(range(3), key=lambda k: ext[k])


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
        if w in ("brushed", "woodGrain"):
            ax = _mat_grain_axis(m.name)
            aniso = (s * .12, s * 3, s * 3) if ax == 0 else ((s * 3, s * .12, s * 3) if ax == 1 else (s * 3, s * 3, s * .12))
            return span(noise(1, 5, .6, scaled(aniso), .35), .35, .65, 0, 1)
        if w in ("stripes", "weave"):
            def line(axis):
                q = n.new("ShaderNodeTexWave"); q.bands_direction = axis; q.inputs["Scale"].default_value = s / 6.28 * 2; k.new(geo.outputs["Position"], q.inputs["Vector"]); return q.outputs[1]
            return line("X") if w == "stripes" else op("MULTIPLY", line("X"), line("Z"))
        if w in ("cells", "hammered"):
            q = n.new("ShaderNodeTexVoronoi"); q.inputs["Scale"].default_value = s; k.new(geo.outputs["Position"], q.inputs["Vector"])
            c = n.new("ShaderNodeSeparateColor"); k.new(q.outputs["Color"], c.inputs[0]); return c.outputs[0] if w == "cells" else q.outputs["Distance"]
        return span(noise(s, 3), .35, .65, 0, 1)
    def rgb(h): return tuple((int(h[x:x + 2], 16) / 255) ** 2.2 for x in (1, 3, 5))

    def beneath(u): return {"steel": ((.27, .27, .28), .4, 1), "zinc": ((.4, .4, .38), .4, 1), "aluminium": ((.5, .5, .5), .35, 1), "brass": ((.45, .27, .07), .35, 1), "primer": ((.12, .1, .085), .75, 0), "black": ((.01, .01, .01), .5, 0)}.get(u) or (rgb(u), .7, 0)
    c, r, mt = tuple(col), rou, met
    for p in fin.get("vary", []):
        fac = op("MULTIPLY", pattern(p), min(1.0, p.get("amount", .3) * 1.1)); sh = p.get("shade", 1)
        c = mix(fac, c, tuple(min(1.0, x * sh + (.01 if sh > 1 else 0)) for x in col)); r = blend(fac, r, max(.05, min(1.0, rou + p.get("rough", 0))))
    # paint gone from the edges and in chips: what is under it shows
    e, ch = (wear.get(x, {}).get("amount", 0) for x in ("edges", "chips"))
    under = fin.get("under", "steel")
    gone = 0.0
    if e or ch:
        bev = n.new("ShaderNodeBevel"); bev.samples = 4; bev.inputs["Radius"].default_value = .006 + .006 * e
        d = n.new("ShaderNodeVectorMath"); d.operation = "DOT_PRODUCT"; k.new(bev.outputs[0], d.inputs[0]); k.new(geo.outputs["Normal"], d.inputs[1])
        gone = op("MULTIPLY", span(d.outputs["Value"], .97, .85, 0, 1), span(noise(26, 7, .72), .62 - .2 * e, .66 - .2 * e, 0, 1))
        if ch: gone = op("MAXIMUM", gone, op("MULTIPLY", span(noise(38, 6, .7), .69 - .05 * ch, .695 - .05 * ch, 0, 1), span(noise(1.7, 2), .5 - .1 * ch, .56 - .1 * ch, 0, 1)))
        uc, ur, um = beneath(under)
        c, r, mt = mix(gone, c, uc), blend(gone, r, ur), blend(gone, mt, um)
    ao = n.new("ShaderNodeAmbientOcclusion"); ao.samples = 6
    ao.inputs["Distance"].default_value = wear.get("crevices", {}).get("mm", 140) / 1000
    nook = span(ao.outputs["AO"], .3, .9, 1, 0); low = span(xyz.outputs[2], 0.0, .7, 1, 0)
    side = span(op("ABSOLUTE", up.outputs[2], 0), .3, .7, 1, 0); flat = span(up.outputs[2], .4, .95, 0, 1)
    ground = g.get("name", "").startswith("M_Room_Floor")

    def lay(kind, mask, colour=None, rough=None, share=1.0, metal=0.0):
        """one kind of wear over what is there: mask is a node made from (amount, marks a metre)"""
        nonlocal c, r, mt
        w = wear.get(kind)
        if not w: return
        a = w["amount"]; fac = op("MULTIPLY", mask(a, 1000.0 / w["mm"]), min(1.0, share)); h = w.get("color", "#000000")
        cc, rr, mm = beneath(under) if h == "under" else (rgb(h), w.get("rough", .8), metal)
        c, r, mt = mix(fac, c, colour(cc) if colour else cc), blend(fac, r, rr), blend(fac, mt, mm)

    flatpos = []
    def inface():
        """the position in the plane of the face it is on, so that a line across a panel stays a line"""
        if not flatpos:
            a = n.new("ShaderNodeVectorMath"); a.operation = "ABSOLUTE"; t.links.new(geo.outputs["Normal"], a.inputs[0]); a_ = n.new("ShaderNodeSeparateXYZ"); t.links.new(a.outputs[0], a_.inputs[0])
            x_, z_ = op("GREATER_THAN", a_.outputs[0], op("MAXIMUM", a_.outputs[1], a_.outputs[2])), op("GREATER_THAN", a_.outputs[2], op("MAXIMUM", a_.outputs[0], a_.outputs[1]))
            o = n.new("ShaderNodeCombineXYZ"); put(o.inputs[0], blend(x_, xyz.outputs[0], xyz.outputs[1])); put(o.inputs[1], blend(z_, xyz.outputs[2], xyz.outputs[1])); flatpos.append(o.outputs[0])
        return flatpos[0]

    def scratched(a, s):
        """thin lines, long and short, in patches: along the piece, across it and at a slant"""
        def lines(turn, k):
            q = n.new("ShaderNodeVectorRotate"); q.rotation_type = "Z_AXIS"; q.inputs["Angle"].default_value = turn; t.links.new(inface(), q.inputs["Vector"])
            m_ = n.new("ShaderNodeVectorMath"); m_.operation = "MULTIPLY"; t.links.new(q.outputs[0], m_.inputs[0]); m_.inputs[1].default_value = (s * .4, s * 40, k * 7)
            return span(noise(1, 1, .5, m_.outputs[0]), .73 - .05 * a, .76 - .05 * a, 0, 1)
        l = op("MAXIMUM", op("MAXIMUM", lines(.12, 1), lines(-.55, 2)), lines(1.3, 3))
        return op("MULTIPLY", l, span(noise(s * .35, 3), .6 - .2 * a, .72 - .2 * a, 0, 1))
    lay("scratches", scratched, share=.9, metal=met)
    def rusty(a, s):
        spots = op("MAXIMUM", span(noise(s, 10, .78), .68 - .19 * a, .72 - .17 * a, 0, 1), op("MULTIPLY", nook, span(noise(s * .6, 6, .7), .6 - .3 * a, .68 - .3 * a, 0, 1)))
        spots = op("MULTIPLY", spots, span(noise(s * .12, 4), .58 - .33 * a, .68 - .33 * a, 0, 1))
        foot = op("MULTIPLY", span(xyz.outputs[2], .02, .1 + .35 * a, 1, 0), span(noise(s * .8, 9, .75), .62 - .25 * a, .7 - .22 * a, 0, 1))
        bare = op("MULTIPLY", gone, span(noise(s * .7, 5), .5 - .35 * a, .6 - .35 * a, 0, 1))
        runs = op("MULTIPLY", op("MULTIPLY", span(noise(1, 4, .6, scaled((s * 1.6, s * 1.6, s * .06))), .6 - .1 * a, .74 - .08 * a, 0, .75), side), span(noise(s * .1, 3), .55 - .2 * a, .66 - .2 * a, 0, 1))
        return op("MAXIMUM", op("MAXIMUM", spots, foot), op("MAXIMUM", bare, runs))
    lay("rust", rusty, colour=lambda q: mix(span(noise(55, 6, .7), .4, .62, 0, 1), q, tuple(x * .3 for x in q)), share=.97)
    lay("stains", lambda a, s: op("MULTIPLY", op("MULTIPLY", span(noise(1, 5, .65, scaled((s, s, s * .045))), .5, .68, 0, 1), side), span(noise(1.1, 2), .5 - .15 * a, .65 - .15 * a, .05, 1)), share=(wear.get("stains") or {"amount": 0})["amount"] * 1.1)

    def tide(a, s):
        """where water stood or ran: rings with a dark rim, one inside the other, and a faint film within"""
        q = noise(s, 3, .45); rims = 0.0
        for at, wide in ((.56, .012), (.585, .006), (.63, .008)): rims = op("MAXIMUM", rims, span(op("ABSOLUTE", op("SUBTRACT", q, at, clamp=False), 0), 0.0, wide, 1, 0))
        return op("MULTIPLY", op("ADD", op("MULTIPLY", rims, span(noise(s * 4, 4), .35, .6, .25, 1)), op("MULTIPLY", span(q, .56, .6, 0, 1), .22)), span(noise(s * .3, 2), .62 - .25 * a, .7 - .25 * a, 0, 1))
    lay("watermarks", tide, share=.35 + (wear.get("watermarks") or {"amount": 0})["amount"] * .6)
    lay("dirt", lambda a, s: span(noise(s, 9, .7), .6 - .2 * a, .76 - .16 * a, 0, 1), share=.35 + .5 * (wear.get("dirt") or {"amount": 0})["amount"])
    lay("grime", lambda a, s: op("MULTIPLY", op("ADD", op("MULTIPLY", nook, .5), op("MULTIPLY", low, .0 if ground else .6)), span(noise(5, 7, .7), .38, .62, .1, 1)), share=(wear.get("grime") or {"amount": 0})["amount"])
    lay("crevices", lambda a, s: op("MULTIPLY", span(ao.outputs["AO"], .35 + .1 * a, .72 + .25 * a, 1, 0), span(noise(18, 6, .7), .3, .55, .35, 1)), share=.25 + .75 * (wear.get("crevices") or {"amount": 0})["amount"])
    lay("dust", lambda a, s: op("MULTIPLY", flat, span(noise(s, 7, .65), .42, .62, .15, 1)), share=.75 * (wear.get("dust") or {"amount": 0})["amount"])
    lay("oil", lambda a, s: op("MULTIPLY", op("MAXIMUM", span(noise(s, 4, .5), .7 - .06 * a, .715 - .06 * a, 0, 1), span(noise(s * 4, 2, .4), .74 - .05 * a, .75 - .05 * a, 0, 1)), op("MULTIPLY", span(noise(s * .2, 2), .56 - .2 * a, .66 - .2 * a, 0, 1), flat if ground else 1.0)), share=.9)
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
