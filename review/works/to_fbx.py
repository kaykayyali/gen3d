"""to_fbx.py <jobs.json> <out_dir>: each job {"glb": file, "name": SM_...} becomes <out_dir>/<name>.fbx in centimetres,
UnitScaleFactor 1, Lcl Scaling 1 (the settings of Rivet's hall kit), then every file is read back in a fresh scene and
measured. Writes <out_dir>/audit.json and prints FBX lines. Runs in Blender's Python (bpy)."""
import bpy, sys, json, pathlib
from mathutils import Matrix, Vector
jobs = json.load(open(sys.argv[-2])); out = pathlib.Path(sys.argv[-1]); here = pathlib.Path(sys.argv[-2]).parent; audit = {}; made = []
for job in jobs:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(here / job["glb"]))
    ms = [o for o in bpy.data.objects if o.type == 'MESH']
    bpy.ops.object.select_all(action='DESELECT')
    for o in ms: o.select_set(True)
    bpy.context.view_layer.objects.active = ms[0]
    bpy.ops.object.parent_clear(type='CLEAR_KEEP_TRANSFORM')
    if len(ms) > 1: bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    o.data.transform(Matrix.Diagonal((100.0, 100.0, 100.0, 1.0)))          # metres to centimetre numbers
    o.name = job["name"]; o.data.name = job["name"]
    if job.get("uv_scale"):                                                # gen3d lays 1 UV unit over 150 cm; "uv_scale": 1.5 makes it 100 cm
        for d in o.data.uv_layers[0].data: d.uv = (d.uv[0] * job["uv_scale"], d.uv[1] * job["uv_scale"])
    for e in [x for x in bpy.data.objects if x.type != 'MESH']: bpy.data.objects.remove(e)
    if job.get("max_edge_cm"):                                             # no edge longer than this (UVs go along)
        import bmesh
        bm = bmesh.new(); bm.from_mesh(o.data); step = job["max_edge_cm"] * 0.55     # 1. cut across by planes: a cell's diagonal stays under the limit
        for ax in range(3):
            lo_ = min(v.co[ax] for v in bm.verts); hi_ = max(v.co[ax] for v in bm.verts); c = lo_ + step * 0.5 + 0.37
            while c < hi_:
                n_ = [0.0, 0.0, 0.0]; n_[ax] = 1.0; co_ = [0.0, 0.0, 0.0]; co_[ax] = c
                bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], dist=1e-4, plane_co=co_, plane_no=n_); c += step
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3]); bm.to_mesh(o.data); bm.free(); o.data.update()
        for _ in range(8):                                                     # 2. what is still too long is halved until nothing is left
            bm = bmesh.new(); bm.from_mesh(o.data); long = [e for e in bm.edges if e.calc_length() > job["max_edge_cm"]]
            if not long: bm.free(); break
            bmesh.ops.subdivide_edges(bm, edges=long, cuts=1, use_grid_fill=False); bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
            bm.to_mesh(o.data); bm.free(); o.data.update()
        print("CUT", job["name"], "longest edge before export", round(max((o.data.vertices[e.vertices[0]].co - o.data.vertices[e.vertices[1]].co).length for e in o.data.edges), 1))
    bpy.context.scene.unit_settings.system = 'METRIC'; bpy.context.scene.unit_settings.scale_length = 0.01
    bpy.ops.object.select_all(action='DESELECT'); o.select_set(True)
    def export(nm):
        o.name = nm; o.data.name = nm
        bpy.ops.export_scene.fbx(filepath=str(out / (nm + ".fbx")), use_selection=True, object_types={'MESH'}, global_scale=1.0, apply_unit_scale=True,
                                 apply_scale_options='FBX_SCALE_NONE', axis_forward='Y', axis_up='Z', bake_anim=False, add_leaf_bones=False, mesh_smooth_type='FACE')
        made.append(nm)
    export(job["name"])
    # LOD1 and LOD2: the same mesh thinned by edge collapse (Blender's Decimate), materials and UVs kept
    for lod, ratio in job.get("lods", {}).items():
        md = o.modifiers.new("lod", 'DECIMATE'); md.ratio = ratio; md.use_collapse_triangulate = True
        bpy.ops.object.modifier_apply(modifier=md.name); export(job["name"] + "_" + lod)
from io_scene_fbx import parse_fbx
for nm in made:
    fp = out / (nm + ".fbx"); root, _ = parse_fbx.parse(str(fp)); unit = None; bad = []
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
    per = []                                                               # centimetres of surface per UV unit, edge by edge
    if mo.data.uv_layers:
        uv = mo.data.uv_layers[0].data
        for pg in mo.data.polygons:
            ls = list(pg.loop_indices)
            for i in range(len(ls)):
                a_, b_ = ls[i], ls[(i + 1) % len(ls)]; wl = (mo.data.vertices[mo.data.loops[a_].vertex_index].co - mo.data.vertices[mo.data.loops[b_].vertex_index].co).length; ul = (uv[a_].uv - uv[b_].uv).length
                if wl > 1.0 and ul > 1e-9: per.append(wl / ul)
    longest = round(max((mo.data.vertices[e.vertices[0]].co - mo.data.vertices[e.vertices[1]].co).length for e in mo.data.edges), 1)
    per.sort(); cm_uv = round(per[len(per) // 2], 1) if per else None
    ok = unit is not None and abs(unit - 1.0) < 1e-4 and not bad and len(ms) == 1 and all(abs(v - 0.01) < 1e-4 for v in mo.scale)
    audit[fp.name] = {"ok": ok, "object": mo.name, "meshes": len(ms), "fbx_unit_scale_factor": unit, "bad_lcl_scaling": bad, "reimport_scale": [round(v, 4) for v in mo.scale],
                      "min_cm": lo, "max_cm": hi, "size_cm": [round(hi[i] - lo[i], 2) for i in range(3)], "triangles": tris,
                      "materials": sorted(s.material.name for s in mo.material_slots if s.material), "uv_layers": [u.name for u in mo.data.uv_layers], "uvmap_cm_per_unit_median": cm_uv, "longest_edge_cm": longest}
    print("FBX", "OK" if ok else "FAILED", fp.name, "unit", unit, "min", lo, "max", hi, "tris", tris, "cm/UV", cm_uv, "longest edge", longest)
    if any(j.get("glb_out") and j["name"] == nm for j in jobs): bpy.ops.export_scene.gltf(filepath=str(out / (nm + ".glb")), export_format='GLB')
json.dump(audit, open(out / "audit.json", "w"), indent=1)
