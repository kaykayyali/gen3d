"""Automated Affinity Map & Snap-Trace diagnostic renderer for gen3d GLBs.

Reads `PORT_*` nodes, `SITE_*` nodes, and `asset.extras.affinity_traces` directly from the
binary glTF 2.0 JSON chunk, renders translucent X-ray clay geometry with Blender Cycles (via
`review/render_device.py`), projects exact 3D Site quads / Port vectors / bolt-backing boxes
via `world_to_camera_view`, adds `5x JOINT ZOOM` insets for snapped joints, stamps the Teal
`#0F5473` provenance header bar, and optionally writes deterministic benchmark metrics JSON.

Works invoked either directly through system Python (with Pillow) OR through Blender's bundled
Python (which automatically delegates Pillow compositing when `PIL` is absent):

    python review/affinity.py <in.glb> --out <sheet.png> [--json <metrics.json>] [--title <label>]
    blender --background --python-exit-code 1 --python review/affinity.py -- \\
        <in.glb> --out <sheet.png> [--json <metrics.json>] [--title <label>]
"""

import argparse
import glob
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
if SCRIPT_DIR not in sys.path:
    sys.path.insert(0, SCRIPT_DIR)

HEADER_COLOR = (15, 84, 115)  # Teal #0F5473
BADGE_COLOR = (15, 84, 115, 235)
BG_DARK = (18, 24, 30)
CARD_BG = (24, 32, 41)
BORDER_COL = (48, 72, 92)
TEXT_MAIN = (232, 240, 246)
TEXT_DIM = (156, 178, 196)
COL_SITE = (56, 210, 255, 210)
COL_SITE_FILL = (56, 210, 255, 36)
COL_TAKEN = (255, 194, 71, 215)
COL_PORT = (255, 168, 52, 235)
COL_OK = (46, 229, 157)
COL_FAIL = (255, 77, 77)
COL_ACCENT = (86, 196, 245)


def read_glb_json(glb_path: str) -> dict:
    with open(glb_path, "rb") as f:
        header = f.read(20)
        if len(header) < 20:
            raise ValueError(f"{glb_path}: truncated glTF header")
        magic, _version, _length, chunk_len, chunk_type = struct.unpack_from("<4sIIII", header, 0)
        if magic != b"glTF" or chunk_type != 0x4E4F534A:
            raise ValueError(f"{glb_path}: invalid GLB container or missing JSON chunk")
        return json.loads(f.read(chunk_len).decode("utf-8"))


def extract_metadata(doc: dict) -> dict:
    nodes = doc.get("nodes", [])
    ports = []
    sites = []
    for node in nodes:
        name = node.get("name", "")
        extras = node.get("extras") or {}
        if name.startswith("PORT_"):
            pos = extras.get("pos_mm")
            dvec = extras.get("dir_mm")
            if pos is None:
                t = node.get("translation", [0.0, 0.0, 0.0])
                pos = [t[0] * 1000.0, -t[2] * 1000.0, t[1] * 1000.0]
            if dvec is None:
                d = extras.get("dir", [0.0, 1.0, 0.0])
                dvec = [d[0], -d[2], d[1]]
            ports.append({
                "name": name[5:],
                "pos_mm": pos,
                "dir_mm": dvec,
                "kind": extras.get("kind", ""),
                "gender": extras.get("gender", ""),
                "size": float(extras.get("size", 0.0) or 0.0),
                "radius_mm": float(extras.get("radius_m", 0.0) or 0.0) * 1000.0,
                "footprint_mm": extras.get("footprint_mm"),
                "bolt_span_mm": extras.get("bolt_span_mm"),
            })
        elif name.startswith("SITE_"):
            origin = extras.get("origin_mm")
            if origin is None:
                t = node.get("translation", [0.0, 0.0, 0.0])
                origin = [t[0] * 1000.0, -t[2] * 1000.0, t[1] * 1000.0]
            sites.append({
                "name": name[5:],
                "origin_mm": origin,
                "x_mm": extras.get("x_mm", [1.0, 0.0, 0.0]),
                "y_mm": extras.get("y_mm", [0.0, 1.0, 0.0]),
                "z_mm": extras.get("z_mm", [0.0, 0.0, 1.0]),
                "size_mm": extras.get("size_mm", [0.0, 0.0]),
                "taken_mm": extras.get("taken_mm", []),
            })
    traces = doc.get("asset", {}).get("extras", {}).get("affinity_traces", [])
    return {"ports": ports, "sites": sites, "traces": traces}


def compute_metrics(meta: dict) -> dict:
    traces = meta["traces"]
    min_bolt = None
    min_flange = None
    overhang_failures = 0
    for tr in traces:
        bm = tr.get("bolt_margin_mm")
        if bm is not None:
            m = min(float(bm[0]), float(bm[1]))
            min_bolt = m if min_bolt is None else min(min_bolt, m)
            if m < -0.5:
                overhang_failures += 1
        fm = tr.get("flange_margin_mm")
        if fm is not None:
            m = min(float(fm[0]), float(fm[1]))
            min_flange = m if min_flange is None else min(min_flange, m)
    return {
        "trace_count": len(traces),
        "site_count": len(meta["sites"]),
        "port_count": len(meta["ports"]),
        "min_bolt_margin_mm": None if min_bolt is None else round(min_bolt, 2),
        "min_flange_margin_mm": None if min_flange is None else round(min_flange, 2),
        "overhang_failures": overhang_failures,
        "traces": traces,
    }


def blender_render_stage(glb_path: str, stage_dir: str):
    """Run inside Blender: render hero & zoom X-ray clay PNGs + write exact 2D projections JSON."""
    import bpy
    from bpy_extras.object_utils import world_to_camera_view
    from mathutils import Vector
    import render_device

    os.makedirs(stage_dir, exist_ok=True)
    doc = read_glb_json(glb_path)
    meta = extract_metadata(doc)
    metrics = compute_metrics(meta)

    def mm_to_b(v):
        return Vector((float(v[0]) * 0.001, float(v[1]) * 0.001, float(v[2]) * 0.001))

    def dir_to_b(v):
        vec = Vector((float(v[0]), float(v[1]), float(v[2])))
        if vec.length > 1e-9:
            vec.normalize()
        return vec

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=glb_path)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = render_device.device()
    scene.cycles.samples = 24
    scene.cycles.use_denoising = True
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "Standard"

    world = bpy.data.worlds.new("AffinityWorld")
    scene.world = world
    if hasattr(world, "use_nodes"):
        world.use_nodes = True
    bg = world.node_tree.nodes.get("Background")
    if bg is not None:
        bg.inputs[0].default_value = (0.075, 0.098, 0.125, 1.0)
        bg.inputs[1].default_value = 1.0

    for nm, loc, rot, energy, size, col in [
        ("Key", (4.0, -5.0, 6.0), (0.95, 0.0, 0.65), 1400.0, 4.0, (0.96, 0.98, 1.0)),
        ("Rim", (-4.0, 4.0, 4.5), (1.05, 0.0, -2.35), 900.0, 3.0, (0.72, 0.88, 1.0)),
    ]:
        ldata = bpy.data.lights.new(name=nm, type="AREA")
        ldata.energy, ldata.size, ldata.color = energy, size, col
        lobj = bpy.data.objects.new(name=nm, object_data=ldata)
        scene.collection.objects.link(lobj)
        lobj.location, lobj.rotation_euler = loc, rot

    palette = [
        (0.54, 0.64, 0.74, 1.0),
        (0.45, 0.74, 0.68, 1.0),
        (0.76, 0.62, 0.45, 1.0),
        (0.68, 0.56, 0.78, 1.0),
    ]
    mat_cache = {}
    lo = Vector((1e9, 1e9, 1e9))
    hi = Vector((-1e9, -1e9, -1e9))
    for obj in scene.objects:
        if obj.type != "MESH":
            continue
        if obj.name.endswith("-colonly"):
            obj.hide_render = True
            continue
        prefix = obj.name.split(".")[0].split("_")[0]
        if prefix not in mat_cache:
            m = bpy.data.materials.new(name=f"XRay_{prefix}")
            if hasattr(m, "use_nodes"):
                m.use_nodes = True
            nt = m.node_tree
            nt.nodes.clear()
            out_n = nt.nodes.new("ShaderNodeOutputMaterial")
            mix = nt.nodes.new("ShaderNodeMixShader")
            trans = nt.nodes.new("ShaderNodeBsdfTransparent")
            bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
            bsdf.inputs["Base Color"].default_value = palette[len(mat_cache) % len(palette)]
            bsdf.inputs["Roughness"].default_value = 0.48
            bsdf.inputs["Metallic"].default_value = 0.15
            lw = nt.nodes.new("ShaderNodeLayerWeight")
            lw.inputs["Blend"].default_value = 0.35
            mul_n = nt.nodes.new("ShaderNodeMath")
            mul_n.operation = "MULTIPLY"
            mul_n.inputs[1].default_value = 0.82
            add_n = nt.nodes.new("ShaderNodeMath")
            add_n.operation = "ADD"
            add_n.inputs[1].default_value = 0.35
            nt.links.new(lw.outputs["Facing"], mul_n.inputs[0])
            nt.links.new(mul_n.outputs[0], add_n.inputs[0])
            nt.links.new(add_n.outputs[0], mix.inputs["Fac"])
            nt.links.new(trans.outputs[0], mix.inputs[1])
            nt.links.new(bsdf.outputs[0], mix.inputs[2])
            nt.links.new(mix.outputs[0], out_n.inputs["Surface"])
            mat_cache[prefix] = m
        obj.data.materials.clear()
        obj.data.materials.append(mat_cache[prefix])
        for c in obj.bound_box:
            wc = obj.matrix_world @ Vector(c)
            lo.x, lo.y, lo.z = min(lo.x, wc.x), min(lo.y, wc.y), min(lo.z, wc.z)
            hi.x, hi.y, hi.z = max(hi.x, wc.x), max(hi.y, wc.y), max(hi.z, wc.z)

    if lo.x > hi.x:
        lo, hi = Vector((-0.5, -0.5, 0.0)), Vector((0.5, 0.5, 1.0))
    center = (lo + hi) * 0.5
    span = max(hi.x - lo.x, hi.y - lo.y, hi.z - lo.z, 0.4)

    def look_at(target, direction, dist, lens_mm):
        cd = scene.camera.data if scene.camera else bpy.data.cameras.new("AffinityCam")
        co = scene.camera if scene.camera else bpy.data.objects.new("AffinityCam", cd)
        if co.name not in scene.collection.objects:
            scene.collection.objects.link(co)
        scene.camera = co
        cd.lens, cd.clip_start, cd.clip_end = lens_mm, 0.01, 200.0
        co.location = target + direction.normalized() * dist
        co.rotation_euler = (target - co.location).to_track_quat("-Z", "Y").to_euler()
        return co

    def proj(cam_obj, pt, w, h):
        ndc = world_to_camera_view(scene, cam_obj, pt)
        if ndc.z <= 0.0:
            return None
        return [ndc.x * w, (1.0 - ndc.y) * h]

    def collect_overlays(cam_obj, w, h, label_sites):
        sites_2d = []
        for s in meta["sites"]:
            orig = mm_to_b(s["origin_mm"])
            ux, uy = dir_to_b(s["x_mm"]), dir_to_b(s["y_mm"])
            sw, sh = float(s["size_mm"][0]) * 0.0005, float(s["size_mm"][1]) * 0.0005
            corners = [
                proj(cam_obj, orig - ux * sw - uy * sh, w, h),
                proj(cam_obj, orig + ux * sw - uy * sh, w, h),
                proj(cam_obj, orig + ux * sw + uy * sh, w, h),
                proj(cam_obj, orig - ux * sw + uy * sh, w, h),
            ]
            taken = []
            for tr in s.get("taken_mm") or []:
                u0, v0, u1, v1 = [float(x) * 0.001 for x in tr]
                taken.append([
                    proj(cam_obj, orig + ux * u0 + uy * v0, w, h),
                    proj(cam_obj, orig + ux * u1 + uy * v0, w, h),
                    proj(cam_obj, orig + ux * u1 + uy * v1, w, h),
                    proj(cam_obj, orig + ux * u0 + uy * v1, w, h),
                ])
            show_lbl = label_sites and (s["name"].endswith("_front") or s["name"] in ("base", "top", "pad_front"))
            sites_2d.append({"name": s["name"], "corners": corners, "center": proj(cam_obj, orig, w, h), "taken": taken, "label": show_lbl})
        ports_2d = []
        for p in meta["ports"]:
            o = mm_to_b(p["pos_mm"])
            d = dir_to_b(p["dir_mm"])
            ports_2d.append({"name": p["name"], "p0": proj(cam_obj, o, w, h), "p1": proj(cam_obj, o + d * 0.14, w, h)})
        traces_2d = []
        for tr in meta["traces"]:
            pos = mm_to_b(tr["world_pos"])
            bm = tr.get("bolt_margin_mm")
            bad = bm is not None and (bm[0] < -0.5 or bm[1] < -0.5)
            traces_2d.append({"step": tr["step"], "pt": proj(cam_obj, pos, w, h), "bad": bad})
        return {"sites": sites_2d, "ports": ports_2d, "traces": traces_2d}

    hero_w, hero_h = 1040, 1160
    cam_hero = look_at(center, Vector((1.15, -1.65, 0.35)), span * 1.38, 42.0)
    hero_path = os.path.join(stage_dir, "hero.png")
    scene.render.resolution_x, scene.render.resolution_y = hero_w, hero_h
    scene.render.filepath = hero_path
    bpy.ops.render.render(write_still=True)
    hero_ov = collect_overlays(cam_hero, hero_w, hero_h, True)

    zoom_w, zoom_h = 900, 560
    snap_traces = [tr for tr in meta["traces"] if tr.get("op") == "snap"]
    target_trace = snap_traces[-1] if snap_traces else (meta["traces"][-1] if meta["traces"] else None)
    if target_trace is not None:
        z_target = mm_to_b(target_trace["world_pos"])
        z_dir = dir_to_b(target_trace["host_dir"])
        view_dir = (z_dir * 1.3 + Vector((0.85, -0.45, 0.32))).normalized()
        z_dist = 1.05
        z_label = f"5x JOINT ZOOM — {target_trace['child']}.{target_trace['child_endpoint']} -> {target_trace['host_endpoint']}"
    else:
        z_target, view_dir, z_dist = center, Vector((0.9, -1.4, 0.25)), span * 0.9
        z_label = "JOINT ZOOM — MODEL CENTER"
    cam_zoom = look_at(z_target, view_dir, z_dist, 50.0)
    zoom_path = os.path.join(stage_dir, "zoom.png")
    scene.render.resolution_x, scene.render.resolution_y = zoom_w, zoom_h
    scene.render.filepath = zoom_path
    bpy.ops.render.render(write_still=True)
    zoom_ov = collect_overlays(cam_zoom, zoom_w, zoom_h, False)

    payload = {
        "metrics": metrics,
        "hero_png": hero_path,
        "zoom_png": zoom_path,
        "hero_ov": hero_ov,
        "zoom_ov": zoom_ov,
        "zoom_label": z_label,
    }
    with open(os.path.join(stage_dir, "stage.json"), "w", encoding="utf-8") as f:
        json.dump(payload, f)


def composite_sheet(stage_dir: str, out_path: str, title: str, json_out: str | None):
    from PIL import Image, ImageDraw, ImageFont

    def load_font(sz, bold=False):
        cands = (
            [r"C:\Windows\Fonts\segoeuib.ttf", r"C:\Windows\Fonts\arialbd.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"]
            if bold
            else [r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\arial.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
        )
        for p in cands:
            if os.path.exists(p):
                try:
                    return ImageFont.truetype(p, sz)
                except OSError:
                    pass
        return ImageFont.load_default()

    data = json.load(open(os.path.join(stage_dir, "stage.json"), "r", encoding="utf-8"))
    metrics = data["metrics"]

    def apply_ov(img, ov):
        overlay = Image.new("RGBA", img.size, (0, 0, 0, 0))
        d = ImageDraw.Draw(overlay)
        f_tiny = load_font(12, True)
        f_step = load_font(13, True)
        for s in ov["sites"]:
            pts = s["corners"]
            if all(p is not None for p in pts):
                tpts = [tuple(p) for p in pts]
                d.polygon(tpts, fill=COL_SITE_FILL, outline=COL_SITE)
                for i in range(4):
                    d.line([tpts[i], tpts[(i + 1) % 4]], fill=COL_SITE, width=2)
                if s["label"] and s["center"] is not None:
                    d.text((s["center"][0] + 14, s["center"][1] - 7), s["name"], fill=(160, 232, 255, 255), font=f_tiny)
            for tr in s["taken"]:
                if all(p is not None for p in tr):
                    tpts = [tuple(p) for p in tr]
                    for i in range(4):
                        d.line([tpts[i], tpts[(i + 1) % 4]], fill=COL_TAKEN, width=2)
        for p in ov["ports"]:
            if p["p0"] is not None and p["p1"] is not None:
                p0, p1 = tuple(p["p0"]), tuple(p["p1"])
                d.line([p0, p1], fill=COL_PORT, width=2)
                d.ellipse([p0[0] - 4, p0[1] - 4, p0[0] + 4, p0[1] + 4], fill=COL_PORT)
        for tr in ov["traces"]:
            if tr["pt"] is None:
                continue
            x, y = tr["pt"]
            col = (*COL_FAIL, 245) if tr["bad"] else (*COL_OK, 245)
            d.ellipse([x - 12, y - 12, x + 12, y + 12], fill=(16, 22, 28, 240), outline=col, width=2)
            d.text((x - 4, y - 8), str(tr["step"]), fill=col, font=f_step)
        return Image.alpha_composite(img.convert("RGBA"), overlay).convert("RGB")

    def stamp_badge(canvas, x, y, text):
        ov = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
        d = ImageDraw.Draw(ov)
        f = load_font(14, True)
        tw = d.textlength(text, font=f)
        d.rounded_rectangle([x, y, x + tw + 18, y + 26], radius=4, fill=BADGE_COLOR)
        d.text((x + 9, y + 5), text, fill=(255, 255, 255, 255), font=f)
        canvas.paste(Image.alpha_composite(canvas.convert("RGBA"), ov).convert("RGB"))

    canvas = Image.new("RGB", (2000, 1260), BG_DARK)
    d = ImageDraw.Draw(canvas)
    d.rectangle([0, 0, 2000, 60], fill=HEADER_COLOR)
    d.text(
        (24, 17),
        title or "GEN3D AFFINITY MAP & SNAP-TRACE DIAGNOSTIC — LIVE SITE / PORT / TRANSFORM SOLVER",
        fill=(255, 255, 255),
        font=load_font(22, True),
    )

    hero_img = apply_ov(Image.open(data["hero_png"]).convert("RGB"), data["hero_ov"])
    canvas.paste(hero_img, (20, 80))
    stamp_badge(canvas, 34, 94, "GEN3D AFFINITY TRACE")

    zoom_img = apply_ov(Image.open(data["zoom_png"]).convert("RGB"), data["zoom_ov"])
    canvas.paste(zoom_img, (1080, 80))
    stamp_badge(canvas, 1094, 94, data["zoom_label"])

    d = ImageDraw.Draw(canvas)
    d.rounded_rectangle([1080, 660, 1980, 1240], radius=8, fill=CARD_BG, outline=BORDER_COL, width=2)
    f_sec = load_font(18, True)
    f_row_b = load_font(14, True)
    f_row = load_font(14, False)

    d.text((1104, 680), "LIVE SOLVER AFFINITY TRACES & BENCHMARK METRICS", fill=COL_ACCENT, font=f_sec)
    d.text(
        (1104, 712),
        f"Sites: {metrics['site_count']}    Ports: {metrics['port_count']}    Traces: {metrics['trace_count']}    Overhang failures: {metrics['overhang_failures']}",
        fill=TEXT_MAIN,
        font=f_row_b,
    )
    d.text(
        (1104, 738),
        f"Min bolt margin: {metrics['min_bolt_margin_mm']} mm    Min flange margin: {metrics['min_flange_margin_mm']} mm",
        fill=COL_FAIL if metrics["overhang_failures"] > 0 else COL_OK,
        font=f_row_b,
    )
    d.line([1104, 766, 1956, 766], fill=BORDER_COL, width=1)

    y = 782
    for tr in metrics["traces"][:10]:
        bm = tr.get("bolt_margin_mm")
        fm = tr.get("flange_margin_mm")
        bad = bm is not None and (bm[0] < -0.5 or bm[1] < -0.5)
        col = COL_FAIL if bad else COL_OK
        d.text(
            (1104, y),
            f"#{tr['step']} [{tr['op']}] {tr['child']}.{tr['child_endpoint']} -> {tr['host_endpoint']}  ({tr['kind']}, {tr['gender_pair']})",
            fill=TEXT_MAIN,
            font=f_row_b,
        )
        detail = f"    pos=({tr['world_pos'][0]:.0f}, {tr['world_pos'][1]:.0f}, {tr['world_pos'][2]:.0f}) mm  size_d={tr['size_delta_pct']:.1f}%"
        if bm is not None:
            detail += f"  bolt_margin=[{bm[0]:+.1f}, {bm[1]:+.1f}] mm"
        elif fm is not None:
            detail += f"  margin=[{fm[0]:+.1f}, {fm[1]:+.1f}] mm"
        d.text((1104, y + 19), detail, fill=col, font=f_row)
        y += 42
        if y > 1200:
            break

    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    canvas.save(out_path)
    if json_out:
        os.makedirs(os.path.dirname(os.path.abspath(json_out)), exist_ok=True)
        with open(json_out, "w", encoding="utf-8") as f:
            json.dump(metrics, f, indent=2)
    print(f"AFFINITY_OK out={out_path} sites={metrics['site_count']} ports={metrics['port_count']} traces={metrics['trace_count']} overhang_failures={metrics['overhang_failures']}")


def find_blender() -> str:
    b = shutil.which("blender")
    if b:
        return b
    for pat in [
        r"C:\Program Files\Blender Foundation\Blender *\blender.exe",
        "/Applications/Blender.app/Contents/MacOS/Blender",
    ]:
        hits = sorted(glob.glob(pat), reverse=True)
        if hits:
            return hits[0]
    raise RuntimeError("Blender not found on PATH or standard install location")


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else sys.argv[1:]
    parser = argparse.ArgumentParser(description="Render Gen3D Affinity Map & Snap-Trace diagnostic sheet")
    parser.add_argument("glb", help="Path to input .glb file")
    parser.add_argument("--out", required=True, help="Output PNG path")
    parser.add_argument("--json", default=None, help="Optional output metrics JSON path")
    parser.add_argument("--title", default="", help="Optional header title override")
    parser.add_argument("--stage-dir", default=None, help="Internal: Blender render stage output dir")
    args = parser.parse_args(argv)

    in_blender = False
    try:
        import bpy  # noqa: F401
        in_blender = True
    except ImportError:
        pass

    if in_blender:
        if args.stage_dir:
            blender_render_stage(args.glb, args.stage_dir)
            return
        with tempfile.TemporaryDirectory() as td:
            blender_render_stage(args.glb, td)
            try:
                composite_sheet(td, args.out, args.title, args.json)
            except ImportError:
                py = shutil.which("python3") or shutil.which("python")
                if not py:
                    raise RuntimeError("Pillow not installed in Blender Python and no system python found")
                cmd = [py, os.path.abspath(__file__), "--composite-only", td, "--out", args.out, "--title", args.title]
                if args.json:
                    cmd += ["--json", args.json]
                subprocess.run(cmd, check=True)
    else:
        blender = find_blender()
        with tempfile.TemporaryDirectory() as td:
            subprocess.run(
                [blender, "--background", "--python-exit-code", "1", "--python", os.path.abspath(__file__), "--",
                 args.glb, "--out", args.out, "--stage-dir", td],
                check=True,
            )
            composite_sheet(td, args.out, args.title, args.json)


if __name__ == "__main__":
    if "--composite-only" in sys.argv:
        idx = sys.argv.index("--composite-only")
        st_dir = sys.argv[idx + 1]
        p = argparse.ArgumentParser()
        p.add_argument("--out", required=True)
        p.add_argument("--json", default=None)
        p.add_argument("--title", default="")
        a = p.parse_args(sys.argv[idx + 2:])
        composite_sheet(st_dir, a.out, a.title, a.json)
    else:
        main()
