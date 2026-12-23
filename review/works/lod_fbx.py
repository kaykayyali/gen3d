"""lod_fbx.py <jobs.json> <out_dir>: each job {"fbx": LOD0 file with its UV layers, "name": SM_..., "lods": {"LOD1": ratio, "LOD2": ratio}}
gives <out_dir>/<name>_LODn.fbx, each thinned from LOD0 by edge collapse (Blender's Decimate; materials and UV layers kept),
in centimetres, UnitScaleFactor 1, Lcl Scaling 1. LOD0 itself is not written again. Every file is read back and measured
(audit.json, with the LOD0 files for comparison). "look": {"file.glb": [fbx names]} joins made files into a glb for looking.
Runs in Blender's Python (bpy)."""
import bpy, sys, json, pathlib
from mathutils import Vector
spec = json.load(open(sys.argv[-2])); out = pathlib.Path(sys.argv[-1]); here = pathlib.Path(sys.argv[-2]).parent; audit = {}; made = []
for job in spec["jobs"]:
    for lod, ratio in job["lods"].items():
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.context.scene.unit_settings.system = 'METRIC'; bpy.context.scene.unit_settings.scale_length = 0.01
        bpy.ops.import_scene.fbx(filepath=str(here / job["fbx"]), use_custom_normals=True, global_scale=1.0)
        ms = [o for o in bpy.data.objects if o.type == 'MESH']; assert len(ms) == 1, job["fbx"]; o = ms[0]
        o.scale = (1.0, 1.0, 1.0)                                              # the mesh's numbers are centimetres already
        bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active = o
        md = o.modifiers.new("lod", 'DECIMATE'); md.ratio = ratio; md.use_collapse_triangulate = True
        bpy.ops.object.modifier_apply(modifier=md.name)
        nm = job["name"] + "_" + lod; o.name = nm; o.data.name = nm
        bpy.ops.export_scene.fbx(filepath=str(out / (nm + ".fbx")), use_selection=True, object_types={'MESH'}, global_scale=1.0, apply_unit_scale=True,
                                 apply_scale_options='FBX_SCALE_NONE', axis_forward='Y', axis_up='Z', bake_anim=False, add_leaf_bones=False, mesh_smooth_type='FACE')
        made.append(out / (nm + ".fbx"))
from io_scene_fbx import parse_fbx
for fp in [here / j["fbx"] for j in spec["jobs"]] + made:
    root, _ = parse_fbx.parse(str(fp)); unit = None; bad = []
    for el in root.elems:
        if el.id == b"GlobalSettings":
            for sub in el.elems:
                if sub.id == b"Properties70":
                    for p in sub.elems:
                        if p.props and p.props[0] == b"UnitScaleFactor": unit = float(p.props[4])
        elif el.id == b"Objects":
            for ob in el.elems:
                if ob.id == b"Model":
                    for sub in ob.elems:
                        if sub.id == b"Properties70":
                            for p in sub.elems:
                                if p.props and p.props[0] == b"Lcl Scaling":
                                    sc = [float(p.props[4]), float(p.props[5]), float(p.props[6])]
                                    if any(abs(v - 1.0) > 1e-4 for v in sc): bad.append(sc)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = 'METRIC'; bpy.context.scene.unit_settings.scale_length = 1.0
    bpy.ops.import_scene.fbx(filepath=str(fp), use_custom_normals=True, global_scale=1.0)
    ms = [o for o in bpy.data.objects if o.type == 'MESH']; mo = ms[0]
    pts = [mo.matrix_world @ Vector(c) for c in mo.bound_box]
    lo = [round(min(p[i] for p in pts) * 100.0, 2) for i in range(3)]; hi = [round(max(p[i] for p in pts) * 100.0, 2) for i in range(3)]
    tris = sum(len(p.vertices) - 2 for p in mo.data.polygons)
    uvs = {}
    for u in mo.data.uv_layers:
        xs = [d.uv[0] for d in u.data]; ys = [d.uv[1] for d in u.data]; uvs[u.name] = [round(min(xs), 4), round(min(ys), 4), round(max(xs), 4), round(max(ys), 4)]
    ok = unit is not None and abs(unit - 1.0) < 1e-4 and not bad and len(ms) == 1 and all(abs(v - 0.01) < 1e-4 for v in mo.scale)
    audit[fp.name] = {"ok": ok, "object": mo.name, "fbx_unit_scale_factor": unit, "bad_lcl_scaling": bad, "min_cm": lo, "max_cm": hi, "triangles": tris,
                      "materials": sorted(s.material.name for s in mo.material_slots if s.material), "uv_layers": uvs}
    print("FBX", "OK" if ok else "FAILED", fp.name, "unit", unit, "min", lo, "max", hi, "tris", tris, "uv", list(uvs))
json.dump(audit, open(out / "audit.json", "w"), indent=1)
for glb, names in spec.get("look", {}).items():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for nm in names: bpy.ops.import_scene.fbx(filepath=str(out / nm), use_custom_normals=True, global_scale=1.0)
    bpy.ops.export_scene.gltf(filepath=str(out / glb), export_format='GLB')
    print("FBX look", glb, len(names))
