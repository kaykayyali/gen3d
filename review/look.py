"""blender -b --python look.py -- model.glb out_dir [names of parts to look at closely, comma separated starts]
Plain pictures to judge a model by: even light, matt floor, no mood, glow turned down so that shapes stay readable. Frames itself; knows nothing of the object.
Writes front.png, back.png, top.png and, with names, close.png."""
import math
import os
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from render_device import device  # noqa: E402

a = sys.argv[sys.argv.index("--") + 1:]
glb, out, focus = a[0], a[1], [x for x in (a[2].split(",") if len(a) > 2 else []) if x]
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
bpy.ops.import_scene.gltf(filepath=glb)
obs = [o for o in sc.objects if o.type == "MESH"]
bpy.context.view_layer.update()


def node(t, kind): return next(n for n in t.nodes if n.type == kind)


for m in {s.material for o in obs for s in o.material_slots if s.material}:
    b = node(m.node_tree, "BSDF_PRINCIPLED"); e = b.inputs["Emission Strength"]
    if e.default_value > 0 and max(b.inputs["Emission Color"].default_value[:3]) > 0: e.default_value = 0.9
    else: b.inputs["Metallic"].default_value *= 0.5                   # bare metal mirrors the empty room and reads as black


def hull(os):
    p = [o.matrix_world @ Vector(c) for o in os for c in o.bound_box]
    return Vector(min(v[i] for v in p) for i in range(3)), Vector(max(v[i] for v in p) for i in range(3))


lo, hi = hull(obs); mid, size = (lo + hi) / 2, (hi - lo).length
bpy.ops.mesh.primitive_plane_add(size=size * 30, location=(mid.x, mid.y, lo.z - size * 0.001)); fl = bpy.context.object
m = bpy.data.materials.new("floor"); m.use_nodes = True; b = node(m.node_tree, "BSDF_PRINCIPLED"); b.inputs["Base Color"].default_value = (.32, .33, .35, 1); b.inputs["Roughness"].default_value = 1; fl.data.materials.append(m)
w = bpy.data.worlds.new("w"); sc.world = w; w.use_nodes = True; g = node(w.node_tree, "BACKGROUND"); g.inputs[0].default_value = (.75, .8, .9, 1); g.inputs[1].default_value = 0.9
for d, e in (((-1, -1.4, 1.6), 3.2), ((1.3, 1.2, 1.5), 2.2)):
    l = bpy.data.lights.new("s", "SUN"); l.energy = e; l.angle = .3; o = bpy.data.objects.new("s", l); o.rotation_euler = (-Vector(d)).to_track_quat("-Z", "Y").to_euler(); sc.collection.objects.link(o)
cd = bpy.data.cameras.new("c"); cam = bpy.data.objects.new("c", cd); sc.collection.objects.link(cam); sc.camera = cam; cd.lens = 50; cd.clip_start = size * 0.002; cd.clip_end = size * 60
sc.render.engine = "CYCLES"; sc.cycles.device = device(); sc.cycles.samples = 12; sc.cycles.use_denoising = True; sc.cycles.denoising_prefilter = "FAST"; sc.cycles.max_bounces = 4
sc.render.resolution_x, sc.render.resolution_y = 896, 672; sc.view_settings.view_transform = "Standard"


def shot(name, d, box):
    c, r = (box[0] + box[1]) / 2, (box[1] - box[0]).length / 2
    cam.location = c + Vector(d).normalized() * r * 1.12 / math.sin(math.atan(12 / 50)) * 0.8
    cam.rotation_euler = (c - cam.location).to_track_quat("-Z", "Y").to_euler()
    sc.render.filepath = f"{out}/{name}.png"; bpy.ops.render.render(write_still=True)


shot("front", (-.75, -1.15, .75), (lo, hi)); shot("back", (.8, 1.15, .6), (lo, hi)); shot("top", (.12, -.55, 1.2), (lo, hi))
near = [o for o in obs if any(o.name.startswith(f) for f in focus)]
if near:
    n0, n1 = hull(near); out_ = (n0 + n1) / 2 - mid                    # from the side the new things are on
    side = Vector((out_.x, out_.y, 0)); d = Vector((-.35, -1, .55)) if side.length < 0.08 * size else side.normalized() + Vector((-.25, -.2, .5))
    shot("close", d, (n0, n1))
