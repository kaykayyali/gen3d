"""uvfix_fbx.py <in_dir> <out_dir> <factor>: every FBX of in_dir is written to out_dir with its first UV layer (`UVMap`)
multiplied by factor and nothing else changed. Each written file is read back and compared with what was read from the
source: vertices, polygons, material slots and indices, loop normals, every other UV layer (must be equal to the float),
and UVMap (must be factor times the source). Writes out_dir/uvfix.json and prints UVFIX lines. Blender's Python."""
import bpy, sys, json, pathlib
import numpy as np
src = pathlib.Path(sys.argv[-3]); out = pathlib.Path(sys.argv[-2]); fac = float(sys.argv[-1]); rep = {}
def load(fp):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = 'METRIC'; bpy.context.scene.unit_settings.scale_length = 0.01
    bpy.ops.import_scene.fbx(filepath=str(fp), use_custom_normals=True, global_scale=1.0)
    ms = [o for o in bpy.data.objects if o.type == 'MESH']; assert len(ms) == 1, fp; return ms[0]
def arrays(o):
    m = o.data; d = {}
    v = np.empty(len(m.vertices) * 3, 'f'); m.vertices.foreach_get('co', v); d['co'] = v
    li = np.empty(len(m.loops), 'i'); m.loops.foreach_get('vertex_index', li); d['loops'] = li
    ps = np.empty(len(m.polygons), 'i'); m.polygons.foreach_get('loop_total', ps); d['poly'] = ps
    mi = np.empty(len(m.polygons), 'i'); m.polygons.foreach_get('material_index', mi); d['mat'] = mi
    nr = np.empty(len(m.loops) * 3, 'f'); m.corner_normals.foreach_get('vector', nr); d['normal'] = nr
    for u in m.uv_layers:
        a = np.empty(len(m.loops) * 2, 'f'); u.uv.foreach_get('vector', a); d['uv:' + u.name] = a
    d['slots'] = [s.material.name if s.material else '' for s in o.material_slots]; d['name'] = o.name; return d
for fp in sorted(src.glob('*.fbx')):
    o = load(fp); A = arrays(o); first = o.data.uv_layers[0].name
    a = A['uv:' + first] * np.float32(fac); o.data.uv_layers[0].uv.foreach_set('vector', a)
    o.scale = (1.0, 1.0, 1.0); bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active = o
    bpy.ops.export_scene.fbx(filepath=str(out / fp.name), use_selection=True, object_types={'MESH'}, global_scale=1.0, apply_unit_scale=True,
                             apply_scale_options='FBX_SCALE_NONE', axis_forward='Y', axis_up='Z', bake_anim=False, add_leaf_bones=False, mesh_smooth_type='FACE')
    B = arrays(load(out / fp.name)); r = {'first_layer': first, 'layers': [k[3:] for k in A if k.startswith('uv:')], 'triangles': int((A['poly'] - 2).sum())}
    same = lambda k: A[k].shape == B[k].shape and bool(np.array_equal(A[k], B[k]))
    r['name_same'] = A['name'] == B['name']; r['slots_same'] = A['slots'] == B['slots']
    for k in ('loops', 'poly', 'mat'): r[k + '_same'] = same(k)
    r['co_max_diff_cm'] = float(np.abs(A['co'] - B['co']).max()) if A['co'].shape == B['co'].shape else None
    r['normal_max_diff'] = float(np.abs(A['normal'] - B['normal']).max()) if A['normal'].shape == B['normal'].shape else None
    r['other_uv_equal'] = {k[3:]: same(k) for k in A if k.startswith('uv:') and k != 'uv:' + first}
    r['uvmap_max_diff_from_scaled'] = float(np.abs(a - B['uv:' + first]).max()) if ('uv:' + first) in B and a.shape == B['uv:' + first].shape else None
    r['ok'] = bool(r['name_same'] and r['slots_same'] and r['loops_same'] and r['poly_same'] and r['mat_same'] and r['co_max_diff_cm'] is not None and r['co_max_diff_cm'] < 1e-4
                   and r['normal_max_diff'] is not None and r['normal_max_diff'] < 1e-4 and all(r['other_uv_equal'].values()) and r['uvmap_max_diff_from_scaled'] == 0.0)
    rep[fp.name] = r; print('UVFIX', 'OK' if r['ok'] else 'FAILED', fp.name, 'co', r['co_max_diff_cm'], 'normal', r['normal_max_diff'], 'other uv equal', r['other_uv_equal'], 'uvmap diff', r['uvmap_max_diff_from_scaled'])
json.dump(rep, open(out / 'uvfix.json', 'w'), indent=1)
