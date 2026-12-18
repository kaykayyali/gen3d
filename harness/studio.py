"""blender -b --python studio.py -- model.glb out_dir [close-up names, comma separated starts] [joins.json]
Review pictures for people: soft studio light with reflections so metal and roughness read, all six sides, and close-ups.
Writes front, back, left, right, top, bottom, close_<name>.png, and join_<k>_a/b.png: every place two parts touch, and
every point in joins.json ([[x, y, z], ...] in the engine's mm, z up), seen close from two sides, where a seam or a gap
of a few pixels shows."""
import json
import math
import sys

from mathutils.bvhtree import BVHTree

import bpy
from mathutils import Vector

a = sys.argv[sys.argv.index("--") + 1:]
glb, out, focus = a[0], a[1], [x for x in (a[2].split(",") if len(a) > 2 else []) if x]
marks = json.load(open(a[3])) if len(a) > 3 and a[3] else []
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
bpy.ops.import_scene.gltf(filepath=glb)
obs = [o for o in sc.objects if o.type == "MESH"]
bpy.context.view_layer.update()


def node(t, kind): return next(n for n in t.nodes if n.type == kind)


for m in {s.material for o in obs for s in o.material_slots if s.material}:
    b = node(m.node_tree, "BSDF_PRINCIPLED"); e = b.inputs["Emission Strength"]
    if e.default_value > 0 and max(b.inputs["Emission Color"].default_value[:3]) > 0: e.default_value = min(e.default_value, 2.0)


def hull(os):
    p = [o.matrix_world @ Vector(c) for o in os for c in o.bound_box]
    return Vector(min(v[i] for v in p) for i in range(3)), Vector(max(v[i] for v in p) for i in range(3))


lo, hi = hull(obs); mid, size = (lo + hi) / 2, (hi - lo).length
bpy.ops.mesh.primitive_plane_add(size=size * 30, location=(mid.x, mid.y, lo.z - size * 0.001)); fl = bpy.context.object
m = bpy.data.materials.new("floor"); m.use_nodes = True; b = node(m.node_tree, "BSDF_PRINCIPLED"); b.inputs["Base Color"].default_value = (.36, .37, .39, 1); b.inputs["Roughness"].default_value = .9; fl.data.materials.append(m)
# a sky that is lighter above than at the horizon, so metal has something to mirror
w = bpy.data.worlds.new("w"); sc.world = w; w.use_nodes = True; t = w.node_tree
g = node(t, "BACKGROUND"); ramp = t.nodes.new("ShaderNodeValToRGB"); geo = t.nodes.new("ShaderNodeTexCoord"); sep = t.nodes.new("ShaderNodeSeparateXYZ")
t.links.new(geo.outputs["Generated"], sep.inputs[0]); t.links.new(sep.outputs["Z"], ramp.inputs[0]); t.links.new(ramp.outputs[0], g.inputs[0])
ramp.color_ramp.elements[0].color = (.18, .19, .21, 1); ramp.color_ramp.elements[1].color = (.95, .97, 1, 1); ramp.color_ramp.elements[0].position = .45; g.inputs[1].default_value = 0.8
for d, e, s in (((-1, -1.3, 1.4), 900, 1.4), ((1.4, -0.4, 0.8), 350, 1.8), ((0.6, 1.4, 1.2), 600, 1.0), ((0, 0, 1), 400, 2.5)):
    l = bpy.data.lights.new("a", "AREA"); l.energy = e * (size / 1000) ** 2; l.size = s * size; o = bpy.data.objects.new("a", l)
    o.location = mid + Vector(d).normalized() * size * 1.6; o.rotation_euler = (mid - o.location).to_track_quat("-Z", "Y").to_euler(); sc.collection.objects.link(o)
cd = bpy.data.cameras.new("c"); cam = bpy.data.objects.new("c", cd); sc.collection.objects.link(cam); sc.camera = cam; cd.lens = 50; cd.clip_start = size * 0.002; cd.clip_end = size * 60
sc.render.engine = "CYCLES"; sc.cycles.device = "CPU"; sc.cycles.samples = 48; sc.cycles.use_denoising = True; sc.cycles.max_bounces = 6
sc.render.resolution_x, sc.render.resolution_y = 1100, 825; sc.view_settings.view_transform = "AgX"


def shot(name, d, box, floor=True):
    fl.hide_render = not floor
    c, r = (box[0] + box[1]) / 2, (box[1] - box[0]).length / 2
    cam.location = c + Vector(d).normalized() * r * 1.1 / math.sin(math.atan(12 / 50)) * 0.8
    cam.rotation_euler = (c - cam.location).to_track_quat("-Z", "Y").to_euler()
    sc.render.filepath = f"{out}/{name}.png"; bpy.ops.render.render(write_still=True)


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


# Joins: where two parts touch (their surfaces overlap or meet), and the points the caller names (welds, bends).
# Each is shot close from two sides, framed to about 12% of the model, at more samples so a seam is not noise.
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
sc.cycles.samples = 96
half = Vector([0.06 * size] * 3)
for k, c in enumerate(picked):
    out_dir = c - mid; out_dir = Vector((out_dir.x, out_dir.y, 0)).normalized() if out_dir.length > 1e-9 else Vector((0, -1, 0))
    for tag, d in (("a", out_dir + Vector((-.3, -.3, .5))), ("b", -out_dir + Vector((.3, .3, -.2)))):
        shot(f"join_{k}_{tag}", d, (c - half, c + half), floor=tag == "a")

