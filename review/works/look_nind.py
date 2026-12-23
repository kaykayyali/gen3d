"""look_nind.py <model.glb> <out_dir> <shots.json>: pictures of a gen3d model, Cycles on the processor. Miner (big-red/t30).
shots.json: {"samples": 48, "size": [1536, 1024], "world": 0.02, "lamps": [{"at": [x,y,z], "watts": 60, "rgb": [1,.8,.55], "r": 0.05}],
             "shots": [{"name": "a", "eye": [x,y,z], "at": [x,y,z], "lens": 24}]}   metres, z up, gen3d's own frame / 1000."""
import bpy, sys, json, math, mathutils
glb, out, spec = sys.argv[-3:]
spec = json.load(open(spec))
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=glb)
for extra in spec.get('also_fbx', []):          # others' kit beside it: FBX files on the render host, in centimetres, the same frame
    before = set(bpy.data.objects); bpy.ops.import_scene.fbx(filepath=extra, use_custom_normals=True, global_scale=1.0)
    new = [o for o in bpy.data.objects if o not in before and o.type == 'MESH']
    pts = [o.matrix_world @ mathutils.Vector(c) for o in new for c in o.bound_box]
    print('RENDER also', extra.split('/')[-1], len(new), 'meshes', [round(min(q[i] for q in pts), 2) for i in range(3)], [round(max(q[i] for q in pts), 2) for i in range(3)])
lo = [min((o.matrix_world @ mathutils.Vector(c))[i] for o in bpy.data.objects if o.type == 'MESH' for c in o.bound_box) for i in range(3)]
hi = [max((o.matrix_world @ mathutils.Vector(c))[i] for o in bpy.data.objects if o.type == 'MESH' for c in o.bound_box) for i in range(3)]
tris = sum(len(o.data.loop_triangles) or sum(len(p.vertices) - 2 for p in o.data.polygons) for o in bpy.data.objects if o.type == 'MESH')
print('RENDER bounds', [round(v, 3) for v in lo], [round(v, 3) for v in hi], 'triangles', tris, 'objects', len(bpy.data.objects))
s = bpy.context.scene
s.render.engine = 'CYCLES'; s.cycles.device = 'CPU'; s.cycles.samples = spec.get('samples', 48); s.cycles.use_denoising = True
s.render.resolution_x, s.render.resolution_y = spec.get('size', [1536, 1024]); s.render.image_settings.file_format = 'PNG'
s.view_settings.view_transform = 'Filmic' if 'Filmic' in [i.identifier for i in type(s.view_settings).bl_rna.properties['view_transform'].enum_items] else 'AgX'
w = bpy.data.worlds.new('w'); s.world = w; w.use_nodes = True
w.node_tree.nodes['Background'].inputs[0].default_value = (0.6, 0.65, 0.7, 1); w.node_tree.nodes['Background'].inputs[1].default_value = spec.get('world', 0.02)
if spec.get('floor'):
    bpy.ops.mesh.primitive_plane_add(size=40, location=(0, 0, spec['floor'] - 0.001))
    m = bpy.data.materials.new('floor'); m.diffuse_color = (0.2, 0.2, 0.2, 1); bpy.context.object.data.materials.append(m)
for k, l in enumerate(spec.get('lamps', [])):
    d = bpy.data.lights.new(f'l{k}', l.get('kind', 'POINT')); d.energy = l['watts']; d.color = l.get('rgb', [1, 0.8, 0.55])
    if d.type == 'POINT': d.shadow_soft_size = l.get('r', 0.05)
    if d.type == 'AREA': d.size = l.get('r', 1.0)
    o = bpy.data.objects.new(f'l{k}', d); o.location = l['at']; s.collection.objects.link(o)
    if 'to' in l: o.rotation_euler = (mathutils.Vector(l['to']) - mathutils.Vector(l['at'])).to_track_quat('-Z', 'Y').to_euler()
for sh in spec['shots']:
    c = bpy.data.cameras.new(sh['name']); c.lens = sh.get('lens', 24); c.clip_start = 0.02
    o = bpy.data.objects.new(sh['name'], c); s.collection.objects.link(o); o.location = sh['eye']
    o.rotation_euler = (mathutils.Vector(sh['at']) - mathutils.Vector(sh['eye'])).to_track_quat('-Z', 'Y').to_euler()
    s.camera = o; s.render.filepath = f"{out}/{sh['name']}.png"; bpy.ops.render.render(write_still=True); print('RENDER wrote', s.render.filepath)
