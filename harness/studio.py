"""blender -b --python studio.py -- model.glb out_dir [close-up names, comma separated starts]
Review pictures for people: soft studio light with reflections so metal and roughness read, all six sides, and close-ups.
Writes front, back, left, right, top, bottom and close_<name>.png."""
import math
import sys

import bpy
from mathutils import Vector

a = sys.argv[sys.argv.index("--") + 1:]
glb, out, focus = a[0], a[1], [x for x in (a[2].split(",") if len(a) > 2 else []) if x]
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
