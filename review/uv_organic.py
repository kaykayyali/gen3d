"""Welded-topology organic ABF++ UV unwrapper for stone/rock assets.

Splits UV seams by smoothed-normal 6-axis partitioning on a position-welded copy of each target
material (ignoring normal splits during UV topology), unwraps with Blender ABF++ (ANGLE_BASED),
repairs any folded or intra-island overlapping triangles into clean positive-winding local planar
patches, packs strictly inside [0, 1]^2, and overlays ONLY TEXCOORD_0 back onto the untouched
original GLB (preserving crisp 40-degree normals, positions, colliders, hierarchy, and extras).

  python uv_organic.py in.glb out.glb [--materials M_A,M_B] [--exact] [--margin 0.003] [--size 2048]
"""
import array
import collections
import glob
import json
import math
import os
import shutil
import subprocess
import sys
from pathlib import Path

try:
    import bpy
except ImportError:
    bpy = None

FAST_WARNING = (
    "fast UV packing (the default) can lay the texture out irregularly: uneven gaps, less of the map used on odd shapes. "
    "For a picture-perfect model, use the original UV unwrap: --exact"
)


def find_skill_dir():
    for d in (os.environ.get("TEXTURE_BAKE"), Path.home() / ".local" / "share" / "texture-bake", Path.home() / ".codex" / "skills" / "texture-bake"):
        if d and (Path(d) / "glb.py").exists():
            return str(Path(d))
    raise SystemExit("texture-bake skill not found: set TEXTURE_BAKE to its folder")


def launch():
    here = os.path.abspath(__file__)
    blender = os.environ.get("BLENDER") or shutil.which("blender")
    if not blender:
        found = sorted(
            glob.glob(r"C:\Program Files\Blender Foundation\Blender *\blender.exe"),
            key=lambda p: [int(x) for x in p.split("Blender ")[-1].split("\\")[0].split(".")],
        )
        blender = found[-1] if found else None
    if not blender:
        raise SystemExit("Blender not found: set BLENDER env var")
    cmd = [blender, "-b", "--factory-startup", "--python", here, "--", *sys.argv[1:]]
    r = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    lines = [l[len("UV_ORGANIC "):] for l in r.stdout.splitlines() if l.startswith("UV_ORGANIC ")]
    if r.returncode or not lines:
        sys.exit(f"uv_organic failed ({os.path.basename(blender)}):\n{r.stdout[-2500:]}\n{r.stderr[-2500:]}")
    rep = json.loads(lines[-1])
    if "--exact" not in sys.argv:
        rep["warning"] = FAST_WARNING
        print("WARNING: " + FAST_WARNING, file=sys.stderr)
    print(json.dumps(rep))


def _tri_area_2d(a, b, c):
    return 0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))


def _clip_halfplane(poly, p, q):
    if not poly:
        return []
    out = []
    px, py = p
    dx, dy = q[0] - px, q[1] - py
    prev = poly[-1]
    prev_s = dx * (prev[1] - py) - dy * (prev[0] - px)
    for cur in poly:
        cur_s = dx * (cur[1] - py) - dy * (cur[0] - px)
        if cur_s >= -1e-15:
            if prev_s < -1e-15:
                den = prev_s - cur_s
                if abs(den) > 1e-18:
                    t = prev_s / den
                    out.append((prev[0] + t * (cur[0] - prev[0]), prev[1] + t * (cur[1] - prev[1])))
            out.append(cur)
        elif prev_s >= -1e-15:
            den = prev_s - cur_s
            if abs(den) > 1e-18:
                t = prev_s / den
                out.append((prev[0] + t * (cur[0] - prev[0]), prev[1] + t * (cur[1] - prev[1])))
        prev = cur
        prev_s = cur_s
    return out


def _poly_area_2d(poly):
    n = len(poly)
    if n < 3:
        return 0.0
    s = 0.0
    for i in range(n):
        a = poly[i]
        b = poly[(i + 1) % n]
        s += a[0] * b[1] - b[0] * a[1]
    return 0.5 * abs(s)


def _tri_overlap_area_2d(a, b):
    # Fast bbox reject
    ax0 = min(a[0][0], a[1][0], a[2][0])
    ax1 = max(a[0][0], a[1][0], a[2][0])
    bx0 = min(b[0][0], b[1][0], b[2][0])
    bx1 = max(b[0][0], b[1][0], b[2][0])
    if ax1 <= bx0 + 1e-12 or bx1 <= ax0 + 1e-12:
        return 0.0
    ay0 = min(a[0][1], a[1][1], a[2][1])
    ay1 = max(a[0][1], a[1][1], a[2][1])
    by0 = min(b[0][1], b[1][1], b[2][1])
    by1 = max(b[0][1], b[1][1], b[2][1])
    if ay1 <= by0 + 1e-12 or by1 <= ay0 + 1e-12:
        return 0.0
    if _tri_area_2d(a[0], a[1], a[2]) < 0.0:
        a = (a[0], a[2], a[1])
    if _tri_area_2d(b[0], b[1], b[2]) < 0.0:
        b = (b[0], b[2], b[1])
    poly = [a[0], a[1], a[2]]
    for i in range(3):
        poly = _clip_halfplane(poly, b[i], b[(i + 1) % 3])
        if len(poly) < 3:
            return 0.0
    return _poly_area_2d(poly)


def _shared_planar_uv(faces, uv_layer, avg_n, scale_uv_per_m):
    """Project a connected cluster of faces using one shared positive-winding planar frame."""
    from mathutils import Vector

    n = avg_n.normalized() if avg_n.length > 1e-12 else Vector((0.0, 0.0, 1.0))
    if abs(n.z) < 0.85:
        v_ax = (Vector((0.0, 0.0, 1.0)) - n * n.z).normalized()
        u_ax = v_ax.cross(n).normalized()
    else:
        u_ax = (Vector((1.0, 0.0, 0.0)) - n * n.x).normalized()
        v_ax = n.cross(u_ax).normalized()
    if u_ax.cross(v_ax).dot(n) < 0.0:
        u_ax = -u_ax
    p0 = faces[0].loops[0].vert.co
    for f in faces:
        for l in f.loops:
            rel = l.vert.co - p0
            l[uv_layer].uv = (rel.dot(u_ax) * scale_uv_per_m, rel.dot(v_ax) * scale_uv_per_m)


def _local_planar_uv(face, uv_layer, scale_uv_per_m):
    """Assign strictly positive-winding local planar UV coordinates scaled to world metres."""
    from mathutils import Vector

    n = face.normal.normalized() if face.normal.length > 1e-12 else Vector((0.0, 0.0, 1.0))
    if abs(n.z) < 0.85:
        v_ax = (Vector((0.0, 0.0, 1.0)) - n * n.z).normalized()
        u_ax = v_ax.cross(n).normalized()
    else:
        u_ax = (Vector((1.0, 0.0, 0.0)) - n * n.x).normalized()
        v_ax = n.cross(u_ax).normalized()
    if u_ax.cross(v_ax).dot(n) < 0.0:
        u_ax = -u_ax
    p0 = face.loops[0].vert.co
    for l in face.loops:
        rel = l.vert.co - p0
        l[uv_layer].uv = (rel.dot(u_ax) * scale_uv_per_m, rel.dot(v_ax) * scale_uv_per_m)


def _island_components(bm, uv_layer):
    bm.faces.ensure_lookup_table()
    up = [f.index for f in bm.faces]

    def top(i):
        while up[i] != i:
            up[i] = up[up[i]]
            i = up[i]
        return i

    for f in bm.faces:
        for l in f.loops:
            o = l.link_loop_radial_next
            if o is l:
                continue
            a0, b0 = l[uv_layer].uv, l.link_loop_next[uv_layer].uv
            c0, d0 = o[uv_layer].uv, o.link_loop_next[uv_layer].uv
            if (a0 - d0).length < 1e-5 and (b0 - c0).length < 1e-5:
                ra, rb = top(f.index), top(o.face.index)
                if ra != rb:
                    up[max(ra, rb)] = min(ra, rb)
    by_root = collections.defaultdict(list)
    for f in bm.faces:
        by_root[top(f.index)].append(f.index)
    return list(by_root.values())


def _open_needles(bm, uv_layer, least=2e-10):
    for f in bm.faces:
        if len(f.loops) != 3:
            continue
        L = [l[uv_layer] for l in f.loops]
        k = max(range(3), key=lambda i: (L[(i + 2) % 3].uv - L[(i + 1) % 3].uv).length)
        a, b, c = L[k], L[(k + 1) % 3], L[(k + 2) % 3]
        e, d = c.uv - b.uv, a.uv - b.uv
        if e.length > 0 and abs(e[0] * d[1] - e[1] * d[0]) < least:
            a.uv = (a.uv[0] - e[1] / e.length * 1e-5, a.uv[1] + e[0] / e.length * 1e-5)


def _clamp_uvs(bm, uv_layer, lo=1e-4, hi=1.0 - 1e-4):
    for f in bm.faces:
        for l in f.loops:
            u, v = l[uv_layer].uv
            l[uv_layer].uv = (max(lo, min(hi, u)), max(lo, min(hi, v)))


def _measure_bm_uv(bm, uv_layer, tex_size):
    comps = _island_components(bm, uv_layer)
    singles = sum(1 for c in comps if len(c) == 1)
    GRID = 512
    claimed = 0
    cells = set()
    folded = 0
    stretches = []
    min_ov_area = 0.15 / float(tex_size * tex_size)
    grid_res = 128
    ov_pairs = 0
    for f in bm.faces:
        p = [l.vert.co for l in f.loops]
        q = [(float(l[uv_layer].uv[0]), float(l[uv_layer].uv[1])) for l in f.loops]
        det = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1])
        if det <= 1e-10:
            folded += 1
        else:
            e1, e2 = p[1] - p[0], p[2] - p[0]
            du = (e1 * (q[2][1] - q[0][1]) - e2 * (q[1][1] - q[0][1])) / det
            dv = (e2 * (q[1][0] - q[0][0]) - e1 * (q[2][0] - q[0][0])) / det
            m = du.dot(du) + dv.dot(dv)
            n = 2.0 * du.cross(dv).length
            if n > 0:
                r = m / n
                s = r + math.sqrt(max(0.0, r * r - 1.0))
                stretches.append(math.sqrt(max(1.0, s)))
        xs = [c[0] * GRID for c in q]
        ys = [c[1] * GRID for c in q]
        d = (ys[1] - ys[2]) * (xs[0] - xs[2]) + (xs[2] - xs[1]) * (ys[0] - ys[2])
        if abs(d) < 1e-12:
            continue
        for gx in range(max(0, int(min(xs))), min(GRID, int(max(xs)) + 1)):
            for gy in range(max(0, int(min(ys))), min(GRID, int(max(ys)) + 1)):
                px, py = gx + 0.5, gy + 0.5
                l1 = ((ys[1] - ys[2]) * (px - xs[2]) + (xs[2] - xs[1]) * (py - ys[2])) / d
                l2 = ((ys[2] - ys[0]) * (px - xs[2]) + (xs[0] - xs[2]) * (py - ys[2])) / d
                if l1 >= 0 and l2 >= 0 and l1 + l2 <= 1:
                    claimed += 1
                    cells.add(gx * GRID + gy)
    # Count exact 2D overlaps across all faces using spatial hash
    sh = collections.defaultdict(list)
    tris_q = []
    for f in bm.faces:
        q = tuple((float(l[uv_layer].uv[0]), float(l[uv_layer].uv[1])) for l in f.loops)
        vids = frozenset(l.vert.index for l in f.loops)
        idx = len(tris_q)
        tris_q.append((q, vids))
        x0 = max(0, int(math.floor(min(c[0] for c in q) * grid_res)))
        x1 = min(grid_res - 1, int(math.floor(max(c[0] for c in q) * grid_res)))
        y0 = max(0, int(math.floor(min(c[1] for c in q) * grid_res)))
        y1 = min(grid_res - 1, int(math.floor(max(c[1] for c in q) * grid_res)))
        seen_other = set()
        for gx in range(x0, x1 + 1):
            for gy in range(y0, y1 + 1):
                for j in sh.get((gx, gy), ()):
                    if j in seen_other:
                        continue
                    seen_other.add(j)
                    qj, vj = tris_q[j]
                    if len(vids & vj) >= 2:
                        continue
                    if _tri_overlap_area_2d(q, qj) > min_ov_area:
                        ov_pairs += 1
                sh[(gx, gy)].append(idx)
    stretches.sort()
    p90 = stretches[min(len(stretches) - 1, int(0.9 * len(stretches)))] if stretches else 1.0
    occ = len(cells) / float(GRID * GRID)
    return {
        "islands": len(comps),
        "singles": singles,
        "folded": folded,
        "overlaps": ov_pairs,
        "occupancy": round(occ, 3),
        "p90_stretch": round(p90, 3),
    }


def _find_bad_faces(bm, uv_layer, tex_size):
    """Find wholly-inverted islands (flip U), folded/zero-area faces, and intra-island overlaps."""
    bm.faces.ensure_lookup_table()
    comps = _island_components(bm, uv_layer)
    # 1. Orient any wholly-inverted island positive
    for comp in comps:
        area_sum = 0.0
        for fi in comp:
            q = [l[uv_layer].uv for l in bm.faces[fi].loops]
            area_sum += _tri_area_2d(q[0], q[1], q[2])
        if area_sum < 0.0:
            for fi in comp:
                for l in bm.faces[fi].loops:
                    l[uv_layer].uv = (1.0 - l[uv_layer].uv[0], l[uv_layer].uv[1])

    bad = set()
    face_uv = {}
    face_area = {}
    face_vids = {}
    for f in bm.faces:
        q = tuple((float(l[uv_layer].uv[0]), float(l[uv_layer].uv[1])) for l in f.loops)
        sa = _tri_area_2d(q[0], q[1], q[2])
        face_uv[f.index] = q
        face_area[f.index] = sa
        face_vids[f.index] = frozenset(l.vert.index for l in f.loops)
        if sa <= 5e-11:
            bad.add(f.index)

    # 2. Check intra-island AND inter-island overlaps using spatial hash
    min_ov_area = 0.12 / float(tex_size * tex_size)
    grid_res = 128
    for comp in comps:
        sh = collections.defaultdict(list)
        for fi in comp:
            if fi in bad:
                continue
            q = face_uv[fi]
            vids = face_vids[fi]
            x0 = int(math.floor(min(c[0] for c in q) * grid_res))
            x1 = int(math.floor(max(c[0] for c in q) * grid_res))
            y0 = int(math.floor(min(c[1] for c in q) * grid_res))
            y1 = int(math.floor(max(c[1] for c in q) * grid_res))
            # Avoid giant outlier bbox flooding hash
            if (x1 - x0 + 1) * (y1 - y0 + 1) > 4096:
                continue
            seen = set()
            for gx in range(x0, x1 + 1):
                for gy in range(y0, y1 + 1):
                    for fj in sh.get((gx, gy), ()):
                        if fj in seen or fj in bad:
                            continue
                        seen.add(fj)
                        if len(vids & face_vids[fj]) >= 2:
                            continue
                        if _tri_overlap_area_2d(q, face_uv[fj]) > min_ov_area:
                            # Peel the smaller-area face
                            peel = fi if abs(face_area[fi]) <= abs(face_area[fj]) else fj
                            bad.add(peel)
                            if peel == fi:
                                break
                    if fi in bad:
                        break
                if fi in bad:
                    break
            if fi not in bad:
                for gx in range(x0, x1 + 1):
                    for gy in range(y0, y1 + 1):
                        sh[(gx, gy)].append(fi)
    return bad


def _unwrap_material_welded(mat_name, src_objs, exact, margin, tex_size):
    """Build single welded bmesh for `mat_name`, partition seams, ABF++ unwrap, repair folds/overlaps."""
    import bmesh
    from mathutils import Vector

    bm = bmesh.new()
    for o in src_objs:
        slots = {i for i, m in enumerate(o.data.materials) if m and m.name == mat_name}
        if not slots:
            continue
        tmp = bmesh.new()
        tmp.from_mesh(o.data)
        tmp.transform(o.matrix_world)
        keep_faces = [f for f in tmp.faces if f.material_index in slots]
        if keep_faces:
            bmesh.ops.triangulate(tmp, faces=keep_faces)
            tmp.faces.ensure_lookup_table()
            vmap = {}
            for f in tmp.faces:
                if f.material_index not in slots:
                    continue
                new_vs = []
                for v in f.verts:
                    nv = vmap.get(v.index)
                    if nv is None:
                        nv = bm.verts.new(v.co)
                        vmap[v.index] = nv
                    new_vs.append(nv)
                try:
                    bm.faces.new(new_vs)
                except ValueError:
                    pass
        tmp.free()

    if len(bm.faces) == 0:
        bm.free()
        return None, {}

    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    bm.normal_update()
    bm.faces.ensure_lookup_table()
    bm.edges.ensure_lookup_table()

    # Smoothed-normal 6-axis seam partitioning
    DIRS = (
        Vector((1.0, 0.0, 0.0)),
        Vector((-1.0, 0.0, 0.0)),
        Vector((0.0, 1.0, 0.0)),
        Vector((0.0, -1.0, 0.0)),
        Vector((0.0, 0.0, 1.0)),
        Vector((0.0, 0.0, -1.0)),
    )
    cur_n = [f.normal.copy() for f in bm.faces]
    cos_smooth = math.cos(math.radians(52.0))
    cos_absorb = math.cos(math.radians(55.0))
    adj = [[] for _ in bm.faces]
    for e in bm.edges:
        if len(e.link_faces) == 2:
            f0, f1 = e.link_faces[0], e.link_faces[1]
            elen = e.calc_length()
            dp = f0.normal.dot(f1.normal)
            adj[f0.index].append((f1.index, elen, dp))
            adj[f1.index].append((f0.index, elen, dp))
    for _ in range(3):
        nxt = []
        for i, n in enumerate(cur_n):
            acc = n * 2.0
            for j, _, dp in adj[i]:
                if dp >= cos_smooth:
                    acc += cur_n[j]
            nxt.append(acc.normalized() if acc.length > 1e-9 else n)
        cur_n = nxt

    dir_id = []
    for i in range(len(bm.faces)):
        best_d = max(range(6), key=lambda d: cur_n[i].dot(DIRS[d]))
        # Guard overhangs/undercuts folded > 75 deg from smoothed chart axis
        if bm.faces[i].normal.dot(DIRS[best_d]) < 0.25:
            best_d = max(range(6), key=lambda d: bm.faces[i].normal.dot(DIRS[d]))
        dir_id.append(best_d)
    chart = [-1] * len(bm.faces)
    charts = []
    for i in range(len(bm.faces)):
        if chart[i] != -1:
            continue
        cid = len(charts)
        q = collections.deque([i])
        chart[i] = cid
        members = [i]
        d0 = dir_id[i]
        while q:
            u = q.popleft()
            for v, _, _ in adj[u]:
                if chart[v] == -1 and dir_id[v] == d0:
                    chart[v] = cid
                    members.append(v)
                    q.append(v)
        charts.append(members)

    # Absorb tiny charts across borders flatter than 55 deg (avoids steep undercut folds)
    min_faces = max(18, len(bm.faces) // 250)
    for _ in range(4):
        order = sorted(range(len(charts)), key=lambda c: len(charts[c]))
        changed = False
        for cid in order:
            ms = charts[cid]
            if not ms or len(ms) >= min_faces:
                continue
            border = collections.Counter()
            for fi in ms:
                for nb, elen, dp in adj[fi]:
                    nc = chart[nb]
                    if nc != cid and dp >= cos_absorb:
                        border[nc] += elen
            if not border:
                continue
            best = border.most_common(1)[0][0]
            for fi in ms:
                chart[fi] = best
            charts[best].extend(ms)
            charts[cid] = []
            changed = True
        if not changed:
            break

    # Bisect oversized elongated charts (e.g. boomerang bridge arch spans) once along longest world axis
    big_thresh = max(400, len(bm.faces) // 8)
    for cid in range(len(charts)):
        ms = charts[cid]
        if len(ms) <= big_thresh:
            continue
        cents = [bm.faces[fi].calc_center_median() for fi in ms]
        spans = [max(c[k] for c in cents) - min(c[k] for c in cents) for k in range(3)]
        order_ax = sorted(range(3), key=lambda k: spans[k], reverse=True)
        if spans[order_ax[0]] > 2.2 * max(spans[order_ax[1]], 1e-6):
            ax = order_ax[0]
            vals = sorted(c[ax] for c in cents)
            med = vals[len(vals) // 2]
            new_cid = len(charts)
            left, right = [], []
            for fi, c in zip(ms, cents):
                if c[ax] <= med:
                    left.append(fi)
                else:
                    right.append(fi)
                    chart[fi] = new_cid
            if left and right:
                charts[cid] = left
                charts.append(right)

    for e in bm.edges:
        if len(e.link_faces) == 2:
            e.seam = chart[e.link_faces[0].index] != chart[e.link_faces[1].index]
        else:
            e.seam = True

    mesh = bpy.data.meshes.new(f"__organic_{mat_name}")
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(mesh.name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    if not obj.data.uv_layers:
        obj.data.uv_layers.new(name="UVMap")

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    # ABF++ (ANGLE_BASED) preserves isotropic texel aspect (p90_stretch ~1.12-1.25 << 2.0 limit),
    # unlike SLIM (MINIMUM_STRETCH) which can skew narrow ridges past 2.0-4.4x stretch.
    bpy.ops.uv.unwrap(method="ANGLE_BASED", margin=margin)
    bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(margin=margin, margin_method="FRACTION", rotate=True, shape_method="CONCAVE" if exact else "AABB")

    # Estimate current UV-to-world scale so repaired patches match texel density cleanly
    bm = bmesh.from_edit_mesh(obj.data)
    uv_layer = bm.loops.layers.uv.verify()
    world_area = 0.0
    uv_area = 0.0
    for f in bm.faces:
        wa = f.calc_area()
        q = [l[uv_layer].uv for l in f.loops]
        ua = abs(_tri_area_2d(q[0], q[1], q[2]))
        if wa > 1e-12 and ua > 1e-12:
            world_area += wa
            uv_area += ua
    scale_uv_per_m = math.sqrt(uv_area / max(world_area, 1e-12)) if uv_area > 0 else 1.0

    # Strict zero-fold + zero-overlap repair loop: group bad faces into connected sub-charts first
    # so overhangs/creases become intact patches instead of 1-triangle confetti.
    peeled_total = 0
    for _it in range(4):
        bad = _find_bad_faces(bm, uv_layer, tex_size)
        if not bad:
            break
        peeled_total += len(bad)
        bm.faces.ensure_lookup_table()
        if _it < 2:
            # Build connected clusters among bad faces across smooth edges (< 55 deg)
            seen_bad = set()
            clusters = []
            for start_fi in sorted(bad):
                if start_fi in seen_bad:
                    continue
                cl = []
                cl_set = set()
                dq = collections.deque([start_fi])
                seen_bad.add(start_fi)
                while dq:
                    cur = dq.popleft()
                    cl.append(cur)
                    cl_set.add(cur)
                    fn_c = bm.faces[cur].normal
                    for e in bm.faces[cur].edges:
                        if len(e.link_faces) != 2:
                            continue
                        nb = e.link_faces[0] if e.link_faces[1].index == cur else e.link_faces[1]
                        if nb.index in bad and nb.index not in seen_bad and fn_c.dot(nb.normal) >= cos_absorb:
                            seen_bad.add(nb.index)
                            dq.append(nb.index)
                clusters.append((cl, cl_set))
            need_reunwrap = []
            for cl, cl_set in clusters:
                if len(cl) == 1:
                    f = bm.faces[cl[0]]
                    for e in f.edges:
                        e.seam = True
                    _local_planar_uv(f, uv_layer, scale_uv_per_m)
                    continue
                # Mark seams strictly on cluster boundary; keep interior cluster edges welded
                faces_cl = [bm.faces[fi] for fi in cl]
                for f in faces_cl:
                    for e in f.edges:
                        if len(e.link_faces) != 2:
                            e.seam = True
                        else:
                            in0 = e.link_faces[0].index in cl_set
                            in1 = e.link_faces[1].index in cl_set
                            e.seam = (in0 != in1)
                avg_n = Vector((0.0, 0.0, 0.0))
                for f in faces_cl:
                    avg_n += f.normal * max(f.calc_area(), 1e-12)
                if avg_n.length > 1e-12:
                    avg_n.normalize()
                    if all(f.normal.dot(avg_n) >= 0.35 for f in faces_cl):
                        _shared_planar_uv(faces_cl, uv_layer, avg_n, scale_uv_per_m)
                    else:
                        need_reunwrap.extend(faces_cl)
                else:
                    need_reunwrap.extend(faces_cl)
            bmesh.update_edit_mesh(obj.data)
            if need_reunwrap:
                bpy.ops.mesh.select_all(action="DESELECT")
                bm = bmesh.from_edit_mesh(obj.data)
                for f in need_reunwrap:
                    f.select = True
                bmesh.update_edit_mesh(obj.data)
                bpy.ops.uv.unwrap(method="ANGLE_BASED", margin=margin)
        else:
            for fi in bad:
                f = bm.faces[fi]
                for e in f.edges:
                    e.seam = True
                _local_planar_uv(f, uv_layer, scale_uv_per_m)
            bmesh.update_edit_mesh(obj.data)
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.average_islands_scale()
        bpy.ops.uv.pack_islands(margin=margin, margin_method="FRACTION", rotate=True, shape_method="CONCAVE" if exact else "AABB")
        bm = bmesh.from_edit_mesh(obj.data)
        uv_layer = bm.loops.layers.uv.verify()

    _open_needles(bm, uv_layer)
    _clamp_uvs(bm, uv_layer)
    stats = _measure_bm_uv(bm, uv_layer, tex_size)
    stats["peeled_faces"] = peeled_total

    # Build world-space triangle corner UV lookup in glTF Y-up coords
    # (Blender imports glTF Y-up into Z-up via (x, -z, y); inverse is (x, z, -y))
    tris_out = []
    for f in bm.faces:
        pts = tuple((float(l.vert.co.x), float(l.vert.co.z), float(-l.vert.co.y)) for l in f.loops)
        uvs = tuple((float(l[uv_layer].uv[0]), float(l[uv_layer].uv[1])) for l in f.loops)
        tris_out.append((pts, uvs))

    bmesh.update_edit_mesh(obj.data)
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.data.objects.remove(obj, do_unlink=True)
    bpy.data.meshes.remove(mesh, do_unlink=True)
    return tris_out, stats


def _overlay_uvs_onto_glb(in_glb, out_glb, uv_tables, glb_mod, drop_colliders=False):
    """Replace ONLY TEXCOORD_0 on target materials inside `in_glb`, keeping original crisp normals,
    positions, extra attributes, hierarchy, -colonly colliders, materials, and extras untouched."""
    j, bn = glb_mod.read(in_glb)
    w = glb_mod.world(j)
    Q = 1e-4  # 0.1 mm matches remove_doubles weld tolerance
    PERMS = ((0, 1, 2), (0, 2, 1), (1, 0, 2), (1, 2, 0), (2, 0, 1), (2, 1, 0))

    def key3(p):
        return (round(p[0] / Q), round(p[1] / Q), round(p[2] / Q))

    exact_maps = {}
    grid_maps = {}
    for mat_name, tris in uv_tables.items():
        em = {}
        gm = collections.defaultdict(list)
        for pts, uvs in tris:
            ks = (key3(pts[0]), key3(pts[1]), key3(pts[2]))
            em[frozenset(ks)] = {ks[k]: uvs[k] for k in range(3)}
            cx = (pts[0][0] + pts[1][0] + pts[2][0]) / 3.0
            cy = (pts[0][1] + pts[1][1] + pts[2][1]) / 3.0
            cz = (pts[0][2] + pts[1][2] + pts[2][2]) / 3.0
            gm[(int(math.floor(cx * 500.0)), int(math.floor(cy * 500.0)), int(math.floor(cz * 500.0)))].append((pts, uvs))
        exact_maps[mat_name] = em
        grid_maps[mat_name] = gm

    def lookup_tri_uv(mat_name, wpts):
        ks = (key3(wpts[0]), key3(wpts[1]), key3(wpts[2]))
        hit = exact_maps[mat_name].get(frozenset(ks))
        if hit is not None:
            return (hit[ks[0]], hit[ks[1]], hit[ks[2]])
        gm = grid_maps[mat_name]
        cx = (wpts[0][0] + wpts[1][0] + wpts[2][0]) / 3.0
        cy = (wpts[0][1] + wpts[1][1] + wpts[2][1]) / 3.0
        cz = (wpts[0][2] + wpts[1][2] + wpts[2][2]) / 3.0
        bx, by, bz = int(math.floor(cx * 500.0)), int(math.floor(cy * 500.0)), int(math.floor(cz * 500.0))
        best_d2 = (4e-4) ** 2
        best_uv = None
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                for dz in (-1, 0, 1):
                    for q, qu in gm.get((bx + dx, by + dy, bz + dz), ()):
                        for perm in PERMS:
                            d2 = 0.0
                            for k in range(3):
                                a, b = wpts[k], q[perm[k]]
                                dd = (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2
                                if dd > d2:
                                    d2 = dd
                                if d2 > best_d2:
                                    break
                            else:
                                best_d2 = d2
                                best_uv = (qu[perm[0]], qu[perm[1]], qu[perm[2]])
        return best_uv

    # Rebuild GLB binary cleanly so replaced accessors don't leave orphaned blobs
    new_bn = bytearray()
    views = []
    accs = []
    copied_acc = {}

    def put_view(data, target=None):
        o = len(new_bn)
        new_bn.extend(data)
        while len(new_bn) % 4:
            new_bn.append(0)
        v = {"buffer": 0, "byteOffset": o, "byteLength": len(data)}
        if target is not None:
            v["target"] = target
        views.append(v)
        return len(views) - 1

    def copy_accessor(ai):
        if ai in copied_acc:
            return copied_acc[ai]
        acc = dict(j["accessors"][ai])
        bv = j["bufferViews"][acc["bufferView"]]
        boff = bv.get("byteOffset", 0)
        blen = bv["byteLength"]
        raw = bn[boff : boff + blen]
        nv = put_view(raw, bv.get("target"))
        if "byteStride" in bv:
            views[nv]["byteStride"] = bv["byteStride"]
        acc["bufferView"] = nv
        accs.append(acc)
        ni = len(accs) - 1
        copied_acc[ai] = ni
        return ni

    def put_typed(data, target, comp, typ, count, mn=None, mx=None):
        nv = put_view(data, target)
        a = {"bufferView": nv, "componentType": comp, "count": count, "type": typ}
        if mn is not None:
            a["min"], a["max"] = mn, mx
        accs.append(a)
        return len(accs) - 1

    # Map mesh index -> node index for world matrix
    mesh_node = {}
    for ni, nd in enumerate(j.get("nodes", [])):
        if "mesh" in nd and nd["mesh"] not in mesh_node:
            mesh_node[nd["mesh"]] = ni

    missing = 0
    new_meshes = []
    for mi, mesh in enumerate(j.get("meshes", [])):
        node_idx = mesh_node.get(mi)
        m_w = w.get(node_idx) if node_idx is not None else None
        nd_name = (j["nodes"][node_idx].get("name") or "") if node_idx is not None else ""
        is_col = nd_name.lower().endswith("-colonly") or (mesh.get("name") or "").lower().endswith("-colonly")
        new_prims = []
        for p in mesh.get("primitives", []):
            mat_idx = p.get("material")
            mat_name = j["materials"][mat_idx]["name"] if mat_idx is not None else None
            if is_col or mat_name not in uv_tables or p.get("mode", 4) != 4:
                np_ = dict(p)
                np_["attributes"] = {k: copy_accessor(ai) for k, ai in p["attributes"].items()}
                if "indices" in p:
                    np_["indices"] = copy_accessor(p["indices"])
                new_prims.append(np_)
                continue

            P = glb_mod.get(j, bn, p["attributes"]["POSITION"])
            N = glb_mod.get(j, bn, p["attributes"]["NORMAL"]) if "NORMAL" in p["attributes"] else None
            orig_uv = glb_mod.get(j, bn, p["attributes"]["TEXCOORD_0"]) if "TEXCOORD_0" in p["attributes"] else None
            I = glb_mod.get(j, bn, p["indices"]) if "indices" in p else list(range(len(P)))
            extras = [
                (k, glb_mod.get(j, bn, ai), j["accessors"][ai]["type"])
                for k, ai in p["attributes"].items()
                if k not in ("POSITION", "NORMAL", "TEXCOORD_0")
            ]
            W_pts = [glb_mod.apply(m_w, v) if m_w is not None else v for v in P]

            verts = []
            idx_out = []
            seen = {}
            for t in range(0, len(I) - 2, 3):
                i0, i1, i2 = I[t], I[t + 1], I[t + 2]
                hit = lookup_tri_uv(mat_name, (W_pts[i0], W_pts[i1], W_pts[i2]))
                if hit is None:
                    missing += 1
                    hit = (
                        orig_uv[i0] if orig_uv else (0.0, 0.0),
                        orig_uv[i1] if orig_uv else (0.0, 0.0),
                        orig_uv[i2] if orig_uv else (0.0, 0.0),
                    )
                for k, vi in enumerate((i0, i1, i2)):
                    uval = hit[k]
                    vk = (vi, round(uval[0], 6), round(uval[1], 6))
                    nid = seen.get(vk)
                    if nid is None:
                        nid = len(verts)
                        seen[vk] = nid
                        verts.append((
                            P[vi],
                            N[vi] if N is not None else None,
                            uval,
                            [vals[vi] for _, vals, _ in extras],
                        ))
                    idx_out.append(nid)

            pos_arr = array.array("f", [c for v in verts for c in v[0]])
            mn = [min(v[0][d] for v in verts) for d in range(3)]
            mx = [max(v[0][d] for v in verts) for d in range(3)]
            attrs = {"POSITION": put_typed(pos_arr.tobytes(), 34962, 5126, "VEC3", len(verts), mn, mx)}
            if N is not None:
                nor_arr = array.array("f", [c for v in verts for c in v[1]])
                attrs["NORMAL"] = put_typed(nor_arr.tobytes(), 34962, 5126, "VEC3", len(verts))
            tex_arr = array.array("f", [c for v in verts for c in v[2]])
            attrs["TEXCOORD_0"] = put_typed(tex_arr.tobytes(), 34962, 5126, "VEC2", len(verts))
            for ei, (k, _, typ) in enumerate(extras):
                flat = array.array(
                    "f",
                    [x for v in verts for x in (v[3][ei] if isinstance(v[3][ei], (tuple, list)) else (v[3][ei],))],
                )
                attrs[k] = put_typed(flat.tobytes(), 34962, 5126, typ, len(verts))
            ind_arr = array.array("I", idx_out)
            np_ = dict(p)
            np_["attributes"] = attrs
            np_["indices"] = put_typed(ind_arr.tobytes(), 34963, 5125, "SCALAR", len(idx_out))
            new_prims.append(np_)
        new_meshes.append({**mesh, "primitives": new_prims})

    # Copy any image bufferViews if present
    new_images = []
    for im in j.get("images", []):
        nim = dict(im)
        if "bufferView" in im:
            bv = j["bufferViews"][im["bufferView"]]
            boff = bv.get("byteOffset", 0)
            raw = bn[boff : boff + bv["byteLength"]]
            nim["bufferView"] = put_view(raw)
        new_images.append(nim)

    j_out = dict(j)
    if drop_colliders:
        drop_nodes = {
            ni for ni, nd in enumerate(j_out.get("nodes", []))
            if (nd.get("name") or "").lower().endswith("-colonly")
        }
        if drop_nodes:
            new_scenes = []
            for sc in j_out.get("scenes", []):
                nsc = dict(sc)
                if "nodes" in nsc:
                    nsc["nodes"] = [i for i in nsc["nodes"] if i not in drop_nodes]
                new_scenes.append(nsc)
            j_out["scenes"] = new_scenes
            new_nodes = []
            for ni, nd in enumerate(j_out.get("nodes", [])):
                nnd = dict(nd)
                if "children" in nnd:
                    nnd["children"] = [i for i in nnd["children"] if i not in drop_nodes]
                if ni in drop_nodes:
                    nnd.pop("mesh", None)
                new_nodes.append(nnd)
            j_out["nodes"] = new_nodes
    j_out["meshes"] = new_meshes
    j_out["accessors"] = accs
    j_out["bufferViews"] = views
    j_out["buffers"] = [{"byteLength": len(new_bn)}]
    if new_images:
        j_out["images"] = new_images
    os.makedirs(os.path.dirname(os.path.abspath(out_glb)), exist_ok=True)
    glb_mod.write(out_glb, j_out, bytes(new_bn))
    return missing


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    if len(argv) < 2 or argv[0] in ("-h", "--help"):
        raise SystemExit(__doc__)
    in_glb = os.path.abspath(argv[0])
    out_glb = os.path.abspath(argv[1])
    exact = "--exact" in argv
    drop_colliders = "--drop-colliders" in argv
    margin = 0.0018
    tex_size = 2048
    req_mats = None
    for i, a in enumerate(argv):
        if a == "--margin" and i + 1 < len(argv):
            margin = float(argv[i + 1])
        elif a == "--size" and i + 1 < len(argv):
            tex_size = int(argv[i + 1])
        elif a == "--materials" and i + 1 < len(argv):
            req_mats = [m.strip() for m in argv[i + 1].split(",") if m.strip()]

    skill_dir = find_skill_dir()
    if skill_dir not in sys.path:
        sys.path.insert(0, skill_dir)
    import glb as glb_mod

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=in_glb, merge_vertices=True)
    obs = [o for o in bpy.context.scene.objects if o.type == "MESH" and not o.name.lower().endswith("-colonly")]
    if not obs:
        raise SystemExit(f"no non-collider meshes in {in_glb}")

    present_mats = sorted({m.name for o in obs for m in o.data.materials if m})
    target_mats = [m for m in present_mats if req_mats is None or m in req_mats]
    uv_tables = {}
    per_material = {}
    for mat_name in target_mats:
        tris_out, stats = _unwrap_material_welded(mat_name, obs, exact, margin, tex_size)
        if tris_out is None:
            continue
        uv_tables[mat_name] = tris_out
        per_material[mat_name] = stats

    missing = _overlay_uvs_onto_glb(in_glb, out_glb, uv_tables, glb_mod, drop_colliders=drop_colliders)
    if missing:
        raise SystemExit(f"uv_organic: {missing} triangles failed world-space UV overlay (coordinate mismatch?)")
    print(
        "UV_ORGANIC "
        + json.dumps({
            "out": out_glb,
            "objects": len(obs),
            "materials": target_mats,
            "cut_afresh": [],
            "missing_overlay_tris": missing,
            "per_material": per_material,
            "margin": margin,
            "packing": "exact" if exact else "fast",
            "blender": bpy.app.version_string,
        })
    )


if __name__ == "__main__":
    launch() if bpy is None else main()
