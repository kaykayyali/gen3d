"""Bake a gen3d model: the shared texture-bake skill (Blender UVs, TextureCraft bake and wear), then the textures go
back on the model the engine made (its parts, names, ports and places are kept).

  python bake.py scene.json model.glb out.glb [--size N] [--exact-uv] [--full-check] [--keep work_dir] [--worn 0..1]

UVs are packed the fast way, with a warning; --exact-uv packs them the original way, for a picture-perfect model.

Before the bake one quick check runs, on the packed UVs: packing happens after the generator, so the generator cannot vouch
for it. What the generator does vouch for (closed, right way out, no empty triangles, nothing moving cuts in) it checks on every
build. --full-check adds the slow proof of the mesh (surfaces crossing themselves, faces in one plane, folded or
overlapping UVs): run it when a generator is new or has changed, not for every model it makes.

The finish of each material comes from the scene ("finish" on a material), else from the recipe gen3d wrote into the model:
what it is made of (crates/shape/src/materials.yaml) and the condition it is in (conditions.yaml). The skill is found at TEXTURE_BAKE, else in the installed
skills (~/.local/share/texture-bake). Needs numpy, scipy and
Pillow, as the skill's scrape.py does.

Wear is painted from the shape of the part, with one setting, --worn: wear.py, described in WEAR.md.
"""
import argparse, array, contextlib, hashlib, json, os, shutil, subprocess, sys, tempfile, time
from pathlib import Path


def skill_dir():
    for d in (os.environ.get("TEXTURE_BAKE"), Path.home() / ".local/share/texture-bake"):
        if d and (Path(d) / "tc.py").exists():
            return Path(d)
    sys.exit("the texture-bake skill is not installed: set TEXTURE_BAKE to its folder")


SKILL = skill_dir()
sys.path.insert(0, str(SKILL))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import glb, tc  # noqa: E402
import scrape, wear  # noqa: E402  (numpy and scipy, as the skill's own scrape.py)
import micro_detail, solid_wood, uv_dedup  # noqa: E402

KEPT = ("scratches", "crevices", "grime", "oil", "dust", "stains", "watermarks")   # material + AO cavity marks
MARK_DEFAULTS = {
    "crevices": ("#221b14", 0.92),
    "grime": ("#1f1a14", 0.68),
    "dirt": ("#3a3024", 0.92),
    "dust": ("#8f8676", 0.97),
    "stains": ("#4a3d2c", 0.80),
    "watermarks": ("#8d8672", 0.75),
    "oil": ("#100d0a", 0.18),
}
NONFERROUS_NAMES = {"brass", "copper", "galvanized", "zinc", "chrome", "brushed_steel", "aluminium", "aluminum", "anodized_aluminum", "anodized"}
FERROUS_NAMES = {"steel", "cast_iron", "iron", "forged_steel", "ground_steel", "brake_disc"}
OPTICAL_NAMES = {"glass", "automotive_glass", "optical_polycarbonate", "retroreflector"}
OTHER_NAMES = {"wood", "sealed_hardwood", "cardboard", "plastic", "rubber", "tire_rubber", "cloth", "canvas_heavy", "burlap_jute", "cord_hemp",
               "concrete", "precast_concrete", "bark", "bark_fissured", "foliage", "leaf_broad", "needle_evergreen", "stone", "granite", "basalt", "slate", "crystal", "print"}
TEXTILE_NAMES = {"cloth", "canvas_heavy", "burlap_jute", "cord_hemp"}
PASSIVATED_TOKENS = ("blackoxide", "black_oxide", "stainless", "passivated", "brightsteel", "bright_steel")
MACRO_DENSITY = 0.5   # minimum texels/mm for macro-only surfaces without sub-mm authored detail


def _amt(v):
    if isinstance(v, dict):
        v = v.get("amount", 0.0)
    return max(0.0, min(1.0, float(v)))


def _is_textile(f):
    return (f.get("class") or "").lower() == "textile" or (f.get("made_of") or "").lower() in TEXTILE_NAMES


def _is_corroding(f):
    if f.get("corrosion") is False:
        return False
    cls = (f.get("class") or "").lower()
    if cls in ("nonferrous", "anodized", "optical", "mineral", "stone", "wood", "textile", "rubber", "concrete", "foliage", "polymer", "paper"):
        return False
    under = (f.get("under") or "").lower()
    if under in NONFERROUS_NAMES or (under.startswith("#") and f.get("corrosion") is not True and cls != "paint"):
        return False
    made = (f.get("made_of") or "").lower()
    if made in NONFERROUS_NAMES or made in OPTICAL_NAMES or made in OTHER_NAMES:
        return False
    return True


def _allowed_marks(f, st):
    cls = (f.get("class") or "").lower()
    made = (f.get("made_of") or "").lower()
    if st == "optical" or cls == "optical" or made in OPTICAL_NAMES:
        return set()
    allowed = set(KEPT)
    if st not in ("paint", "steel"):
        allowed.discard("stains")   # stains runs drippingRust in TextureCraft
    if _is_textile(f) or cls in ("mineral", "foliage", "paper") or made in (*TEXTILE_NAMES, "crystal", "bark", "bark_fissured", "foliage", "leaf_broad", "needle_evergreen", "cardboard"):
        allowed.discard("oil")
    return allowed


def finishes(mats, scene_mats, worn):
    """A finish per glTF material: the scene's own (M_<name>), else the recipe the model carries (materials.yaml, with the
    room's condition worked in); enforces semantic filtering and preserves authored 0 wear amounts."""
    out = {}
    for m in mats:
        n = m["name"]
        s = scene_mats.get(n[2:]) if n.startswith("M_") else None
        is_emissive = any(x > 0 for x in m.get("emissiveFactor", [0, 0, 0]))
        is_transmissive = "KHR_materials_transmission" in (m.get("extensions") or {})
        if s and "finish" in s:
            f = json.loads(json.dumps(s["finish"]))
        elif (m.get("extras") or {}).get("finish"):
            f = json.loads(json.dumps(m["extras"]["finish"]))
        elif is_emissive or is_transmissive:
            # Unclassified emissive or transmissive materials never fall back to steel corrosion
            f = {"class": "optical", "corrosion": False}
        else:
            # Preserve minimal fallback for standard unclassified materials (and test_wear.py)
            f = {"under": "steel"}
        pbr = m.get("pbrMetallicRoughness", {})
        for k, v in (("color", pbr.get("baseColorFactor", [1.0] * 4)[:3]),
                     ("roughness", pbr.get("roughnessFactor", 1.0)),
                     ("metallic", pbr.get("metallicFactor", 1.0))):
            f.setdefault(k, v)
        if not (s and "finish" in s):
            cls_bin = (f.get("class") or "").lower()
            if cls_bin in ("paint", "wood", "polymer", "rubber", "textile", "paper", "concrete", "stone", "foliage", "optical", "mineral"):
                f["metallic"] = 0.0
            elif cls_bin in ("ferrous", "anodized", "nonferrous") and 0.25 <= float(f["metallic"]) < 0.85:
                f["metallic"] = 1.0
        if not f.get("class") and not f.get("made_of") and (is_emissive or is_transmissive):
            f["class"] = "optical"
            f["corrosion"] = False
        w = dict(f.get("wear") or {})
        if not (s and "finish" in s):
            made_l = (f.get("made_of") or "").lower()
            n_l = n.lower()
            if made_l == "ground_steel" or any(tok in n_l for tok in PASSIVATED_TOKENS):
                f["corrosion"] = False
                w.pop("rust", None)
        st = stuff(f)
        if worn <= 0:
            f["wear"] = {}
            f["marks"] = {}
        else:
            allowed_m = _allowed_marks(f, st)
            marks = {}
            for k, v in w.items():
                if k not in KEPT or k not in allowed_m or (k == "scratches" and f.get("under")):
                    continue
                amt = _amt(v)
                if amt <= 0.0:
                    continue
                marks[k] = dict(v) if isinstance(v, dict) else {"amount": amt, "mm": 180}
            f["marks"] = marks
            wear_out = {}
            if w:
                cls_l = (f.get("class") or "").lower()
                made_l = (f.get("made_of") or "").lower()
                only_explicit_dirt = cls_l in ("foliage", "mineral", "optical") or made_l in ("foliage", "leaf_broad", "needle_evergreen", "crystal")
                chip_amt = max(_amt(w.get("edges", 0.0)), _amt(w.get("chips", 0.0)))
                if only_explicit_dirt and "dirt" not in w:
                    dirt_amt = 0.0
                else:
                    dirt_amt = max(_amt(w.get("dirt", 0.0)), 0.75 * _amt(w.get("crevices", 0.0)), 0.60 * _amt(w.get("grime", 0.0)))
                polish_amt = _amt(w["polish"]) if "polish" in w else max(_amt(w.get("edges", 0.0)), _amt(w.get("scratches", 0.0)), 0.35 if any(x in w for x in ("edges", "scratches", "crevices", "dirt")) else 0.0)
                is_primer_under = (f.get("under") or "").lower() == "primer"
                for k in LAYERS[st]:
                    if k in w:
                        wear_out[k] = _amt(w[k])
                    elif k == "bare":
                        wear_out[k] = 0.0 if st in ("anodized", "steel") else chip_amt
                    elif k == "rim":
                        wear_out[k] = chip_amt if is_primer_under else 0.0
                    elif k == "rust":
                        wear_out[k] = _amt(w.get("rust", 0.0))
                    elif k == "stain":
                        wear_out[k] = _amt(w.get("stains", w.get("stain", 0.0)))
                    elif k == "dirt":
                        wear_out[k] = dirt_amt
                    elif k == "polish":
                        wear_out[k] = polish_amt
                    else:
                        wear_out[k] = 0.0
            else:
                # Missing wear keys scale with requested `worn` (and respect corrosion=False), never force 1.0
                for k in LAYERS[st]:
                    wear_out[k] = 0.0 if (k == "rust" and not _is_corroding(f)) else round(worn, 3)
            f["wear"] = wear_out
        out[n] = f
    return out


# what the engine's conditions (conditions.yaml) stand for here
WORN = {"new": 0.0, "kept": 0.2, "dusty": 0.3, "greasy": 0.4, "worn": 0.5, "wet": 0.6, "filthy": 0.8, "rusted_out": 1.0}


def how_worn(asked, scene):
    c = scene.get("condition"); c = c.get("like") if isinstance(c, dict) else c
    return max(0.0, min(1.0, float(next(v for v in (asked, scene.get("worn"), WORN.get(c), 0.5) if v is not None))))


def stuff(f):
    """Semantic wear routing: paint (ferrous/clean), steel (ferrous), metal (nonferrous/anodized), optical, or other."""
    cls = (f.get("class") or "").lower()
    made = (f.get("made_of") or "").lower()
    under = (f.get("under") or "").lower()
    if cls == "optical" or made in OPTICAL_NAMES or (not cls and not made and f.get("clear", 0) > 0):
        return "optical"
    if cls == "ferrous":
        return "steel" if _is_corroding(f) else "metal"
    if cls == "anodized" or made in ("anodized_aluminum", "anodized"):
        return "anodized"
    if cls == "nonferrous":
        return "metal"
    if cls == "paint":
        if f.get("under"):
            return "paint" if _is_corroding(f) else "paint_clean"
        return "other"
    if cls in ("mineral", "stone", "wood", "textile", "rubber", "concrete", "foliage", "polymer", "paper"):
        return "other"
    if made in NONFERROUS_NAMES:
        return "metal"
    if made in FERROUS_NAMES:
        return "steel" if _is_corroding(f) else "metal"
    if made in OTHER_NAMES:
        return "other"
    if f.get("metallic", 0.0) > 0.5:
        return "steel" if under in ("", *FERROUS_NAMES) and _is_corroding(f) and f.get("made_of", "steel") in FERROUS_NAMES else "metal"
    if f.get("under"):
        return "paint" if _is_corroding(f) else "paint_clean"
    return "other"


# kind of wear -> colour, roughness, metalness, opacity, step in the surface; bottom layer first
BARE, RUST, DIRT = ("#7c8288", 0.34, 1.0, 1.0, -0.004), ("#5e2b11", 0.92, 0.0, 0.94, -0.004), ("#241c13", 0.9, 0.0, 0.92, 0.0)
FILM = ("#3d342b", 0.92, 0.0, 0.78, 0.0)      # thin cavity film: multiplied onto baseColor, metallic untouched
STAIN = ("stained", 0.75, 0.0, 0.75, 0.0)      # the paint itself, browned: tan on cream, dark on red
LAYERS = {"paint": {"stain": STAIN, "rim": ("#6e7276", 0.72, 0.0, 0.75, -0.002), "rust": RUST, "bare": BARE, "dirt": ("#3a2614", 0.9, 0.0, 0.90, 0.0)},
          "paint_clean": {"stain": STAIN, "rim": ("#6e7276", 0.72, 0.0, 0.75, -0.002), "bare": BARE, "dirt": ("#3a2614", 0.9, 0.0, 0.90, 0.0)},
          "steel": {"bare": ("#7c8288", 0.32, 1.0, 0.0, 0.0), "polish": (None, 0.28, 1.0, 0.55, 0.0), "rust": RUST, "dirt": FILM},
          "anodized": {"bare": ("#cfd5dc", 0.28, 1.0, 0.0, 0.0), "polish": ("#d4dae0", 0.28, 1.0, 0.92, -0.001), "dirt": FILM},
          "metal": {"polish": (None, 0.25, 1.0, 0.62, 0.0), "dirt": FILM},
          "optical": {},
          "other": {"dirt": DIRT}}


def _prim_ext_axis(W):
    lo = [min(p[k] for p in W) for k in range(3)]
    hi = [max(p[k] for p in W) for k in range(3)]
    ext = [max(hi[k] - lo[k], 1e-6) * 1000.0 for k in range(3)]  # mm
    order = sorted(range(3), key=lambda k: ext[k], reverse=True)
    axis = order[0]
    e_max, e_mid, e_min = ext[order[0]], ext[order[1]], ext[order[2]]
    elongated = (e_max / max(e_mid, 1e-3)) >= 1.5
    cylindrical = elongated and ((e_mid / max(e_min, 1e-3)) <= 1.35)
    return {
        "axis": axis,
        "cylindrical": cylindrical,
        "radius_mm": 0.5 * 0.5 * (e_mid + e_min),
        "length_mm": e_max,
        "elongated": elongated,
        "center_mm": [0.5 * (lo[k] + hi[k]) * 1000.0 for k in range(3)],
        "span_mm": e_max,
    }


def material_lay_axes(glb_path):
    """Detect each material's dominant elongation axis in glTF world space (Y-up) for directional grain alignment.
    For multi-primitive materials whose elongated members point along different axes (e.g. horizontal timber beam +
    45 deg knee brace), derives the projection from the dominant member and flags `multi_angle: True`."""
    j, b = glb.read(glb_path)
    w = glb.world(j)
    per_prim = {}
    for ni, nd in enumerate(j.get("nodes", [])):
        if "mesh" not in nd:
            continue
        m = w[ni]
        for p in j["meshes"][nd["mesh"]]["primitives"]:
            mi = p.get("material")
            if mi is None:
                continue
            name = j["materials"][mi]["name"]
            P = glb.get(j, b, p["attributes"]["POSITION"])
            W = [tuple(sum(m[r][c] * v[c] for c in range(3)) + m[r][3] for r in range(3)) for v in P]
            if not W:
                continue
            info = _prim_ext_axis(W)
            # Detect strongly diagonal (off-axis) members via simple endpoint covariance proxy.
            cx, cy, cz = (sum(q[k] for q in W) / len(W) for k in range(3))
            cov = [[0.0] * 3 for _ in range(3)]
            for q in W:
                d = (q[0] - cx, q[1] - cy, q[2] - cz)
                for r in range(3):
                    for c in range(3):
                        cov[r][c] += d[r] * d[c]
            # Check if dominant off-diagonal component implies ~45 deg tilt between two axes.
            diag_vals = [cov[0][0], cov[1][1], cov[2][2]]
            d_ord = sorted(range(3), key=lambda k: diag_vals[k], reverse=True)
            a0, a1 = d_ord[0], d_ord[1]
            denom = max((diag_vals[a0] * diag_vals[a1]) ** 0.5, 1e-12)
            info["diagonal"] = abs(cov[a0][a1]) / denom > 0.35 and diag_vals[a1] > 0.20 * max(diag_vals[a0], 1e-12)
            per_prim.setdefault(name, []).append(info)
    out = {}
    for name, prims in per_prim.items():
        dom = max(prims, key=lambda d: d["span_mm"])
        # Multi-angle if any secondary substantial primitive has a different axis or is strongly diagonal
        # (a 45 deg diagonal brace has a roughly square world AABB, so include `diagonal` explicitly).
        sig = [pr for pr in prims if (pr["elongated"] or pr.get("diagonal")) and pr["span_mm"] >= 0.25 * dom["span_mm"]]
        axes_set = {pr["axis"] for pr in sig}
        multi_angle = len(axes_set) > 1 or any(pr.get("diagonal") for pr in sig)
        out[name] = {
            "axis": dom["axis"],
            "cylindrical": dom["cylindrical"] and not multi_angle,
            "radius_mm": dom["radius_mm"],
            "length_mm": dom["length_mm"],
            "elongated": dom["elongated"],
            "center_mm": dom["center_mm"],
            "multi_angle": multi_angle,
        }
    return out


def _auto_lay(p, mat_info, reach):
    """Return TextureCraft `layer.fill.projection` overrides so woodGrain / brushed run longitudinally."""
    if p.get("lay"):
        return dict(p["lay"])
    if p.get("pattern") not in ("woodGrain", "brushed") or not mat_info:
        return {}
    if mat_info.get("multi_angle") and p.get("pattern") == "woodGrain":
        ax = mat_info["axis"]
        rot = 90 if ax != 1 else 0
        return {"projection": "triplanar", "sharpness": 12.0, "rotation": rot}
    if mat_info["elongated"]:
        ax = mat_info["axis"]
        if p.get("pattern") == "woodGrain":
            # Align woodGrain longitudinally along any single-axis elongated member (vertical pole OR horizontal beam).
            circ = max(2.0 * 3.14159265 * mat_info["radius_mm"], 20.0)
            mm = max(float(p.get("mm", 48.0)), 10.0)
            u_tile = max(2, round(circ / (mm * 1.1)))
            v_tile = max(2, round(mat_info["length_mm"] / (mm * 7.5)))
            return {"projection": "cylindrical", "axis": ax, "rotation": 90, "tiling": [u_tile, v_tile]}
        if ax == 1:
            return {"projection": "triplanar", "rotation": 90}
    return {}


def on_last_effect(run):
    """Session.run, where the effect "@last" is the one the step before it made: its number is not known beforehand."""
    def step(self, cid, params, *a, **k):
        if cid == "bake.run":
            self.call("command.run", {"id": "bake.settings", "params": {"ts": "all", "patch": {"maps": {"ao": {"parameters": {"rays": {"max_distance": 0.035, "relative_to_bounding_box": False}}}}}}}, 120)
        if isinstance(params, dict) and isinstance(params.get("image"), dict) and "_import_path" in params["image"]:
            got_imp = self.call("resource.import", {"path": params["image"]["_import_path"]}, 300)
            res_name = got_imp.get("name") or got_imp["resources"][0]
            params = {**params, "image": res_name}
        if params.get("effect") == "@last": params = {**params, "effect": self.last_effect}
        got = run(self, cid, params, *a, **k)
        if isinstance(got, dict) and got.get("effect") is not None: self.last_effect = got["effect"]
        return got
    return step


def _luminance(rgb):
    return 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]


def grained(reach, lay_by_mat=None, wood_maps=None):
    """tc.py's layers with a recipe's `bump` and `vary` put between the base and the wear. The patterns are laid through the
    model from three sides, not along its UVs, so they cross a seam unbroken and are as large as the recipe says on every part.
    A pattern may say how it is laid instead ("lay", the settings of TextureCraft's layer.fill.projection): the grain of a
    barrel's staves runs along them only when it goes round the barrel (cylindrical), whatever side is looked at.
    Vertical poles and beams automatically rotate directional `woodGrain` and `brushed` patterns along their elongation axis.
    When `wood_maps` provides per-piece 3D solid-wood UV PNGs, those replace flat triplanar `woodGrain` base/vary layers.
    reach: half the model's diagonal in mm, the size TextureCraft gives one mark at scale 1."""
    plain = tc.layer_steps
    lay_by_mat = lay_by_mat or {}
    wood_maps = wood_maps or {}
    def steps(f, base_dir, work, scraped=None):
        bare = {k: v for k, v in f.items() if k != "wear"}
        out = plain(bare, base_dir, work)
        mat_name = f.get("_mat_name", "")
        mat_info = lay_by_mat.get(mat_name)
        wmaps = wood_maps.get(mat_name)
        made_l = (f.get("made_of") or "").lower()
        cls_l = (f.get("class") or "").lower()

        def tc_proc_name(pat, channel="color"):
            if made_l == "galvanized" and pat == "cells":
                return "Voronoi"
            if made_l == "cast_iron" and pat == "noise" and channel == "height":
                return "Pores"
            return pat

        def pattern(p, floor=2.0, channel="color"):
            sc = max(1.0, min(1000.0, round(reach / max(p["mm"], floor), 3)))
            return {"procedural": tc_proc_name(p["pattern"], channel=channel), "scale": sc}

        b = f.get("bump")
        is_wood_base = (not f.get("base")) and (cls_l == "wood" or made_l in ("wood", "sealed_hardwood"))
        is_stone_base = (not f.get("base")) and (cls_l == "stone" or made_l in ("granite", "basalt", "slate", "sandstone", "limestone"))
        if wmaps:
            out.append(("layer.fill.set", {"channel": "baseColor", "image": {"_import_path": Path(wmaps["baseColor"]).name}}))
            out.append(("layer.fill.set", {"channel": "roughness", "image": {"_import_path": Path(wmaps["roughness"]).name}}))
            out.append(("layer.fill.set", {"channel": "height", "image": {"_import_path": Path(wmaps["height"]).name}, "low": -0.075, "high": 0.015}))
            out.append(("layer.fill.projection", {"projection": "uv"}))
        elif is_wood_base:
            w_mm = (b or {}).get("mm", 48)
            wlay = _auto_lay({"pattern": "woodGrain", "mm": w_mm}, mat_info, reach)
            if wlay.get("projection") == "cylindrical":
                wpat = {"procedural": "Wood grain", "scale": 1.0}
            else:
                wsc = max(1.5, min(11.0, round(reach / max(w_mm * 4.2, 150.0), 3)))
                wpat = {"procedural": "woodGrain", "scale": wsc}
            c_lo = [round(max(0.0, x * 0.24), 4) for x in f["color"]]
            c_hi = [round(min(1.0, x * 1.34), 4) for x in f["color"]]
            r_lo = round(min(1.0, f["roughness"] + 0.14), 4)
            r_hi = round(max(0.24, f["roughness"] - 0.10), 4)
            out.append(("layer.fill.set", {"channel": "baseColor", **wpat, "low": c_lo, "high": c_hi, "contrast": 0.90}))
            out.append(("layer.fill.set", {"channel": "roughness", **wpat, "low": r_lo, "high": r_hi, "contrast": 0.82}))
            out.append(("layer.fill.set", {"channel": "height", **wpat, "low": -0.024, "high": 0.004, "contrast": 0.85}))
            out.append(("layer.fill.projection", {"projection": "triplanar", **wlay}))
        elif is_stone_base:
            # Multi-layer geological stone PBR: mineral grunge gradient + horizontal world-space strata
            # (glTF Y-up) + deep AO crevice darkening + fractured edge highlights + top dust / basal damp.
            bc = f["color"]
            def _tint(gains):
                return [round(max(0.0, min(1.0, c * g)), 4) for c, g in zip(bc, gains)]

            if made_l == "sandstone":
                mineral_colors = [_tint((0.34, 0.28, 0.22)), _tint((0.68, 0.56, 0.46)), _tint((1.00, 1.00, 1.00)), _tint((1.30, 1.18, 0.96)), _tint((1.55, 1.44, 1.26))]
                strata_colors = [_tint((0.30, 0.22, 0.18)), _tint((0.70, 0.52, 0.40)), _tint((1.05, 0.98, 0.90)), _tint((1.38, 1.26, 1.08))]
                strata_op = 0.65
                dust_col = [0.42, 0.30, 0.19]
            else:
                mineral_colors = [_tint((0.36, 0.36, 0.38)), _tint((0.70, 0.70, 0.72)), _tint((1.00, 1.00, 1.00)), _tint((1.30, 1.32, 1.34)), _tint((1.56, 1.56, 1.58))]
                strata_colors = [_tint((0.32, 0.32, 0.34)), _tint((0.68, 0.68, 0.70)), _tint((1.04, 1.04, 1.05)), _tint((1.36, 1.36, 1.38))]
                strata_op = 0.62 if made_l in ("limestone", "slate") else 0.32
                dust_col = [0.34, 0.32, 0.28]

            base_sc = max(1.0, min(64.0, round(reach / 380.0, 3)))
            h_sc = max(1.0, min(64.0, round(reach / 240.0, 3)))
            strata_sc = max(1.0, min(32.0, round(reach / 520.0, 3)))
            r_lo = round(max(0.54, f["roughness"] - 0.24), 4)
            r_hi = round(min(0.97, f["roughness"] + 0.08), 4)

            # 1. Base mineral rock fill (color gradient + real roughness contrast + organic height)
            out.append(("layer.fill.set", {"channel": "baseColor", "procedural": "grunge", "scale": base_sc, "contrast": 0.55, "colors": mineral_colors}))
            out.append(("layer.fill.set", {"channel": "roughness", "procedural": "grunge", "scale": base_sc, "low": r_lo, "high": r_hi, "contrast": 0.72}))
            out.append(("layer.fill.set", {"channel": "height", "procedural": "grunge", "scale": h_sc, "low": -0.022, "high": 0.022, "contrast": 0.65}))
            out.append(("layer.fill.projection", {"projection": "triplanar", "sharpness": 8.0}))

            # 2. World-space horizontal sedimentary strata bands (glTF Y-up -> compress Y)
            out += [
                ("layer.add.fill", {"name": "rock_strata", "color": bc, "roughness": min(0.96, round(f["roughness"] + 0.04, 4)), "metallic": 0.0}),
                ("layer.fill.set", {"channel": "baseColor", "procedural": "clouds", "scale": strata_sc, "contrast": 0.68, "colors": strata_colors}),
                ("layer.fill.set", {"channel": "height", "procedural": "clouds", "scale": strata_sc, "low": -0.014, "high": 0.012, "contrast": 0.62}),
                ("layer.fill.projection", {"projection": "triplanar", "projectorScale": [0.22, 2.8, 0.22], "sharpness": 6.0}),
                ("layer.blend", {"channel": "all", "opacity": strata_op}),
            ]

            # 3. Deep crevice & undercut AO darkening
            crev_col = _tint((0.20, 0.18, 0.16))
            out += [
                ("layer.add.fill", {"name": "rock_crevices", "color": crev_col, "roughness": 0.96, "metallic": 0.0}),
                ("_mask", [("effect.add.generator", {"generator": "ambientOcclusion", "sectionInvert": True, "sectionContrast": 0.62, "sectionBalance": 0.48})]),
                ("layer.blend", {"channel": "all", "opacity": 0.80}),
            ]

            # 4. Fractured ridge & ledge edge highlights
            edge_col = _tint((1.45, 1.42, 1.38))
            out += [
                ("layer.add.fill", {"name": "rock_edges", "color": edge_col, "roughness": 0.66, "metallic": 0.0}),
                ("_mask", [("effect.add.generator", {"generator": "curvature", "mode": "edges", "sectionContrast": 0.52})]),
                ("layer.blend", {"channel": "all", "opacity": 0.40}),
            ]

            # 5. Upward-facing dust + ground-base damp darkening
            damp_col = _tint((0.36, 0.34, 0.32))
            out += [
                ("layer.add.fill", {"name": "rock_top_dust", "color": dust_col, "roughness": 0.97, "metallic": 0.0}),
                ("_mask", [("effect.add.generator", {"generator": "direction"})]),
                ("layer.blend", {"channel": "all", "opacity": 0.25}),
                ("layer.add.fill", {"name": "rock_base_damp", "color": damp_col, "roughness": 0.62, "metallic": 0.0}),
                ("_mask", [("effect.add.generator", {"generator": "3dLinearGradient", "gradientStart": [0.5, 0.0, 0.5], "gradientEnd": [0.5, 0.42, 0.5], "invert": True})]),
                ("layer.blend", {"channel": "all", "opacity": 0.30}),
            ]
        elif b:
            a = min(0.035, b.get("amount", 0.2) * 0.036)
            blay = _auto_lay(b, mat_info, reach)
            bpat = {"procedural": tc_proc_name(b["pattern"], channel="height"), "scale": 1.0} if blay.get("projection") == "cylindrical" else pattern(b, channel="height")
            if bpat["procedural"] == "Pores":
                out.append(("layer.fill.set", {"channel": "height", **bpat, "low": round(-a * 1.6, 5), "high": 0.0}))
            else:
                out.append(("layer.fill.set", {"channel": "height", **bpat, "low": round(-a, 5), "high": round(a, 5)}))
            out.append(("layer.fill.projection", {"projection": "triplanar", **blay}))
        min_rough = max(0.88, f["roughness"] - 0.04) if _is_textile(f) else 0.04
        for i, p in enumerate(([] if is_stone_base else (f.get("vary") or []))):
            if wmaps and p.get("pattern") == "woodGrain":
                continue
            c = [max(0.0, min(1.0, x * p.get("shade", 1.0))) for x in f["color"]]
            r = max(min_rough, min(1.0, f["roughness"] + p.get("rough", 0.0)))
            play = _auto_lay(p, mat_info, reach)
            # Cylindrical projection takes explicit `tiling`; keep `scale: 1.0` so scale never multiplies tiling into Moire.
            if play.get("projection") == "cylindrical":
                ppat = {"procedural": tc_proc_name(p["pattern"]), "scale": 1.0}
            elif p["pattern"] == "woodGrain":
                wsc = max(1.5, min(14.0, round(reach / max(p["mm"] * 3.8, 120.0), 3)))
                ppat = {"procedural": tc_proc_name(p["pattern"]), "scale": wsc}
            else:
                ppat = pattern(p)
            mask_contrast = 0.78 if p["pattern"] == "woodGrain" else (0.58 if ppat["procedural"] == "Voronoi" else 0.35)
            auto_scan = ([("effect.add.filter", {"target": "mask", "filter": "histogramScan", "position": 0.50, "contrast": 0.52})]
                         if p["pattern"] == "woodGrain" and not p.get("patchy") else [])
            out += [("layer.add.fill", {"name": f"{p['pattern']} {i + 1}", "color": c, "roughness": r, "metallic": f["metallic"]}),
                    ("_mask", [("effect.add.fill", {"target": "mask", "projection": "triplanar", "contrast": mask_contrast, **ppat}),
                               *([("layer.fill.projection", {"effect": "@last", **play})] if play else []),
                               *auto_scan,
                               *([("effect.add.filter", {"target": "mask", "filter": "histogramScan", "position": 0.58, "contrast": p["patchy"]})] if p.get("patchy") else [])]),
                    ("layer.blend", {"channel": "all", "opacity": p.get("amount", 0.3)})]
            if wmaps:
                out.append(("layer.blending.set", {"channels": {
                    "baseColor": {"mode": "multiply", "opacity": round(p.get("amount", 0.3) * 0.55, 3)},
                    "roughness": {"mode": "normal", "opacity": round(p.get("amount", 0.3), 3)},
                    "metallic": {"opacity": 0.0},
                }}))
        st = stuff(f)
        dark_casting = made_l in ("cast_iron", "forged_steel")
        for kind, (color, rough, metal, opacity, step) in LAYERS[st].items():      # wear.py's pictures
            w_amt = float((f.get("wear") or {}).get(kind, 0.0))
            if w_amt <= 0.0 or kind not in (scraped or {}): continue
            if kind == "bare" and st in ("paint", "paint_clean"):
                u = f.get("under", "steel")
                if u in tc.METALS and u != "steel":
                    color, rough, metal = tc.METALS[u]
                elif isinstance(u, str) and u.startswith("#"):
                    color, rough, metal = u, 0.6, 0.0
            if color == "stained":
                color = [round(0.55 * x * k + 0.45 * r, 4) for x, k, r in zip(f["color"], (0.75, 0.55, 0.32), (0.36, 0.13, 0.035))]
            elif color is None:
                if dark_casting:
                    # Adaptive graphitic metallic edge sheen: never bleach dark sand castings silver.
                    color = [min(1.0, max(x * 1.45, x + 0.045)) for x in f["color"]]
                    rough = max(rough, 0.36)
                    opacity = min(opacity, 0.38)
                else:
                    color = [min(1.0, 1.25 * x) for x in f["color"]]
            eff_opacity = opacity * w_amt
            if kind == "rust" and dark_casting:
                # Localized pinpoint iron-oxide tarnish rather than broad smeared orange clouds.
                eff_opacity = min(eff_opacity, 0.45)
            layer_mask = [("effect.add.fill", {"target": "mask", "image": scraped[kind]})]
            if kind == "rust" and not dark_casting:
                layer_mask.append(("effect.add.filter", {"target": "mask", "filter": "histogramScan", "position": round(0.54 + 0.22 * (1.0 - w_amt), 3), "contrast": 0.99}))
                eff_opacity = 1.0
            out += [("layer.add.fill", {"name": kind, "color": color, "roughness": max(min_rough, rough), "metallic": metal}),
                    *([("layer.fill.set", {"channel": "height", "value": step})] if step else []),
                    ("_mask", layer_mask), ("layer.blend", {"channel": "all", "opacity": round(eff_opacity, 3)})]
            if kind == "rust" and dark_casting:
                out.append(("layer.blending.set", {"channels": {"metallic": {"opacity": 0.0}}}))
            elif kind == "dirt" and st in ("steel", "anodized", "metal"):
                out.append(("layer.blending.set", {"channels": {
                    "baseColor": {"mode": "multiply", "opacity": round(eff_opacity, 3)},
                    "roughness": {"mode": "normal", "opacity": round(min(0.85, eff_opacity), 3)},
                    "metallic": {"opacity": 0.0},
                }}))
            elif kind == "dirt" and st == "wood" and wmaps:
                out.append(("layer.blending.set", {"channels": {
                    "baseColor": {"mode": "multiply", "opacity": round(0.55 * eff_opacity, 3)},
                    "roughness": {"mode": "normal", "opacity": round(min(0.85, eff_opacity), 3)},
                    "metallic": {"opacity": 0.0},
                }}))
        is_metal = f["metallic"] > 0.5
        def cut(at, con=0.7): return ("effect.add.filter", {"target": "mask", "filter": "histogramScan", "position": at, "contrast": con})
        for kind, w in (f.get("marks") or {}).items():
            if is_stone_base and kind in ("crevices", "dust"):
                continue
            a = w["amount"]
            if a <= 0.0: continue
            if wmaps and kind in ("watermarks", "scratches"): continue
            def grain(p, mm=None): return ("effect.add.fill", {"target": "mask", "projection": "triplanar", "contrast": 0.3, **pattern({"pattern": p, "mm": mm or w.get("mm", 180)})})
            mask = {"scratches": [grain("scratches"), cut(0.12, 0.86)],
                    "crevices": [("effect.add.generator", {"generator": "ambientOcclusion", "sectionInvert": True, "sectionContrast": 0.55})],
                    "grime": [("effect.add.generator", {"generator": "ambientOcclusion", "sectionInvert": True, "sectionContrast": 0.35}), cut(0.28, 0.72)],
                    "dirt": [grain("grunge"), cut(round(0.32 + 0.35 * (1.0 - a), 3), 0.99)],
                    "dust": [("effect.add.generator", {"generator": "direction"})],
                    "stains": [("effect.add.generator", {"generator": "drippingRust", "dripsAxis": "y", "rustSpreading": 0.15, "dripsIntensity": 0.8})],
                    "rust": [("effect.add.generator", {"generator": "drippingRust", "dripsAxis": "y", "rustSpreading": round(0.15 + 0.4 * a, 3), "dripsIntensity": 1.0}), cut(round(0.32 + 0.35 * (1.0 - a), 3), 0.99)],
                    "watermarks": [grain("clouds"), cut(0.5), ("effect.add.filter", {"target": "mask", "filter": "edgeDetect"}), cut(0.18, 0.80)],
                    "oil": [grain("clouds"), cut(0.15 + 0.25 * a)]}[kind]
            if kind == "scratches":
                c = w.get("color", "under")
                col, rough, met = (tc.METALS.get(f.get("under", "steel"), (f.get("under"), 0.5, 0.0))) if c == "under" else (c, w.get("rough", 0.35), f["metallic"])
            else:
                def_col, def_rough = MARK_DEFAULTS.get(kind, ("#241c13", 0.85))
                c = w.get("color", def_col)
                if c == "under":
                    col, rough, met = tc.METALS.get(f.get("under", "steel"), (def_col, def_rough, 0.0))
                else:
                    col, rough, met = c, w.get("rough", def_rough), 0.0
            if kind == "crevices":
                op = min(0.82, a * 0.92)
            elif kind == "grime":
                op = min(0.28, a * 0.35)
            elif kind in ("rust", "dirt"):
                op = 1.0
            else:
                op = min(1.0, a * (1.0 if kind in ("oil", "scratches") else 0.85))
            out += [("layer.add.fill", {"name": kind, "color": col, "roughness": max(min_rough, rough), "metallic": met}), ("_mask", mask),
                    ("layer.blend", {"channel": "all", "opacity": round(op, 3)})]
            if kind in ("crevices", "grime", "oil", "stains"):
                out.append(("layer.blending.set", {"channels": {
                    "baseColor": {"mode": "multiply", "opacity": round(op, 3)},
                    "roughness": {"mode": "normal", "opacity": round(min(0.85, op), 3)},
                    "metallic": {"opacity": 0.0},
                }}))
            elif is_metal and kind in ("dust", "watermarks"):
                out.append(("layer.blending.set", {"channels": {"metallic": {"opacity": 0.0}}}))
        return out
    return steps


Q = 1e-5   # 10 micrometres: the same point in both files


def key(p): return (round(p[0] / Q), round(p[1] / Q), round(p[2] / Q))


def retarget(engine_glb, tc_glb, out, size, dedup_plan=None):
    """The engine's model with TextureCraft's UVs and materials: each corner of each triangle takes the UV that
    TextureCraft gave the same corner of the same triangle. Cloned hardware parts reuse their prototype's baked UVs."""
    ji, bi = glb.read(engine_glb)
    jo, bo = glb.read(tc_glb)
    # TextureCraft's triangles, by material and corner positions
    wo = glb.world(jo)
    uvs = {}
    for ni, nd in enumerate(jo["nodes"]):
        if "mesh" not in nd: continue
        m = wo[ni]
        for p in jo["meshes"][nd["mesh"]]["primitives"]:
            P, U = glb.get(jo, bo, p["attributes"]["POSITION"]), glb.get(jo, bo, p["attributes"]["TEXCOORD_0"])
            I = glb.get(jo, bo, p["indices"])
            mat = jo["materials"][p["material"]]["name"]
            W = [key([sum(m[r][c] * v[c] for c in range(3)) + m[r][3] for r in range(3)]) for v in P]
            for t in range(0, len(I), 3):
                c = (W[I[t]], W[I[t + 1]], W[I[t + 2]])
                uvs[(mat, frozenset(c))] = {c[k]: U[I[t + k]] for k in range(3)}
    tri_grid = None
    PERMS = ((0, 1, 2), (0, 2, 1), (1, 0, 2), (1, 2, 0), (2, 0, 1), (2, 1, 0))
    def fallback_match(mat, pts):
        nonlocal tri_grid
        if tri_grid is None:
            tri_grid = {}
            for ni, nd in enumerate(jo["nodes"]):
                if "mesh" not in nd: continue
                m = wo[ni]
                for p in jo["meshes"][nd["mesh"]]["primitives"]:
                    P, U = glb.get(jo, bo, p["attributes"]["POSITION"]), glb.get(jo, bo, p["attributes"]["TEXCOORD_0"])
                    I = glb.get(jo, bo, p["indices"])
                    mt_name = jo["materials"][p["material"]]["name"]
                    W_raw = [tuple(sum(m[r][c] * v[c] for c in range(3)) + m[r][3] for r in range(3)) for v in P]
                    for t in range(0, len(I), 3):
                        q = (W_raw[I[t]], W_raw[I[t + 1]], W_raw[I[t + 2]])
                        qu = (U[I[t]], U[I[t + 1]], U[I[t + 2]])
                        cx = (q[0][0] + q[1][0] + q[2][0]) / 3.0
                        cy = (q[0][1] + q[1][1] + q[2][1]) / 3.0
                        cz = (q[0][2] + q[1][2] + q[2][2]) / 3.0
                        cell = (int(cx // 1e-3), int(cy // 1e-3), int(cz // 1e-3))
                        tri_grid.setdefault((mt_name, cell), []).append((q, qu))
        cx = (pts[0][0] + pts[1][0] + pts[2][0]) / 3.0
        cy = (pts[0][1] + pts[1][1] + pts[2][1]) / 3.0
        cz = (pts[0][2] + pts[1][2] + pts[2][2]) / 3.0
        bx, by, bz = int(cx // 1e-3), int(cy // 1e-3), int(cz // 1e-3)
        best_d2, best_uvs = (1e-4) ** 2, None
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                for dz in (-1, 0, 1):
                    for q, qu in tri_grid.get((mat, (bx + dx, by + dy, bz + dz)), ()):
                        for perm in PERMS:
                            d2 = 0.0
                            for k in range(3):
                                a, b = pts[k], q[perm[k]]
                                dd = (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2
                                if dd > d2:
                                    d2 = dd
                                if d2 > best_d2:
                                    break
                            else:
                                best_d2 = d2
                                best_uvs = (qu[perm[0]], qu[perm[1]], qu[perm[2]])
        return best_uvs
    # the engine's own parts, rebuilt with the new UVs
    wi = glb.world(ji)
    new = bytearray()
    views, accs = [], []
    def put(data, target, comp, typ, count, mn=None, mx=None):
        o = len(new); new.extend(data)
        while len(new) % 4: new.append(0)
        views.append({"buffer": 0, "byteOffset": o, "byteLength": len(data), "target": target})
        a = {"bufferView": len(views) - 1, "componentType": comp, "count": count, "type": typ}
        if mn is not None: a["min"], a["max"] = mn, mx
        accs.append(a); return len(accs) - 1
    missing = 0
    meshes = []
    clones_map = (dedup_plan or {}).get("clones") or {}
    for mi, mesh in enumerate(ji["meshes"]):
        node = next(i for i, n in enumerate(ji["nodes"]) if n.get("mesh") == mi)
        clone_info = clones_map.get(str(node))
        m = wi[node]
        prims = []
        for p in mesh["primitives"]:
            if "material" not in p or "NORMAL" not in p.get("attributes", {}) or "indices" not in p:
                # Preserve non-textured collider primitives (-colonly) verbatim
                q = dict(p)
                def _copy_acc(ai):
                    src_a = dict(ji["accessors"][ai])
                    src_v = ji["bufferViews"][src_a["bufferView"]]
                    bo = src_v.get("byteOffset", 0)
                    raw = bi[bo:bo + src_v["byteLength"]]
                    o = len(new); new.extend(raw)
                    while len(new) % 4: new.append(0)
                    nv = {"buffer": 0, "byteOffset": o, "byteLength": len(raw)}
                    if "target" in src_v: nv["target"] = src_v["target"]
                    if "byteStride" in src_v: nv["byteStride"] = src_v["byteStride"]
                    views.append(nv)
                    src_a["bufferView"] = len(views) - 1
                    accs.append(src_a)
                    return len(accs) - 1
                q["attributes"] = {k: _copy_acc(a) for k, a in p["attributes"].items()}
                if "indices" in p:
                    q["indices"] = _copy_acc(p["indices"])
                prims.append(q)
                continue
            P, N, I = glb.get(ji, bi, p["attributes"]["POSITION"]), glb.get(ji, bi, p["attributes"]["NORMAL"]), glb.get(ji, bi, p["indices"])
            extras = [(k, glb.get(ji, bi, a), ji["accessors"][a]["type"]) for k, a in p["attributes"].items() if k not in ("POSITION", "NORMAL", "TEXCOORD_0")]
            mat = ji["materials"][p["material"]]["name"]
            W_raw = [tuple(sum(m[r][c] * v[c] for c in range(3)) + m[r][3] for r in range(3)) for v in P]
            W = [key(w) for w in W_raw]
            verts, idx, seen = [], [], {}
            for t in range(0, len(I), 3):
                tri_i = t // 3
                if clone_info is not None and tri_i < len(clone_info.get("proto_tri_world", ())):
                    pw = clone_info["proto_tri_world"][tri_i]
                    perm = clone_info["tri_map"][tri_i][1]
                    pc = (key(pw[0]), key(pw[1]), key(pw[2]))
                    hit = uvs.get((mat, frozenset(pc)))
                    if hit is not None:
                        tri_uvs = (hit[pc[perm[0]]], hit[pc[perm[1]]], hit[pc[perm[2]]])
                    else:
                        fhit = fallback_match(mat, (tuple(pw[0]), tuple(pw[1]), tuple(pw[2])))
                        if fhit is not None:
                            tri_uvs = (fhit[perm[0]], fhit[perm[1]], fhit[perm[2]])
                        else:
                            missing += 1
                            tri_uvs = ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0))
                else:
                    c = (W[I[t]], W[I[t + 1]], W[I[t + 2]])
                    hit = uvs.get((mat, frozenset(c)))
                    if hit is not None:
                        tri_uvs = (hit[c[0]], hit[c[1]], hit[c[2]])
                    else:
                        tri_uvs = fallback_match(mat, (W_raw[I[t]], W_raw[I[t + 1]], W_raw[I[t + 2]]))
                        if tri_uvs is None:
                            missing += 1
                            tri_uvs = ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0))
                for k in range(3):
                    uv = tri_uvs[k]
                    vk = (I[t + k], round(uv[0], 6), round(uv[1], 6))
                    if vk not in seen:
                        seen[vk] = len(verts); verts.append((P[I[t + k]], N[I[t + k]], uv, [vals[I[t + k]] for _, vals, _ in extras]))
                    idx.append(seen[vk])
            pos = array.array("f", [x for v in verts for x in v[0]])
            nor = array.array("f", [x for v in verts for x in v[1]])
            tex = array.array("f", [x for v in verts for x in v[2]])
            ind = array.array("I", idx)
            mn = [min(v[0][i] for v in verts) for i in range(3)]; mx = [max(v[0][i] for v in verts) for i in range(3)]
            q = dict(p)
            q["attributes"] = {"POSITION": put(pos.tobytes(), 34962, 5126, "VEC3", len(verts), mn, mx),
                               "NORMAL": put(nor.tobytes(), 34962, 5126, "VEC3", len(verts)),
                               "TEXCOORD_0": put(tex.tobytes(), 34962, 5126, "VEC2", len(verts))}
            for ei, (k, _, typ) in enumerate(extras):
                flat = array.array("f", [x for v in verts for x in (v[3][ei] if isinstance(v[3][ei], (tuple, list)) else (v[3][ei],))])
                q["attributes"][k] = put(flat.tobytes(), 34962, 5126, typ, len(verts))
            q["indices"] = put(ind.tobytes(), 34963, 5125, "SCALAR", len(idx))
            prims.append(q)
        meshes.append({**mesh, "primitives": prims})
    # TextureCraft's materials and pictures; the glow or the clearness the engine gave a material stays
    images = []
    for im in jo.get("images", []):
        v = jo["bufferViews"][im["bufferView"]]
        data = bo[v.get("byteOffset", 0):v.get("byteOffset", 0) + v["byteLength"]]
        o = len(new); new.extend(data)
        while len(new) % 4: new.append(0)
        views.append({"buffer": 0, "byteOffset": o, "byteLength": len(data)})
        images.append({"bufferView": len(views) - 1, "mimeType": im.get("mimeType", "image/png")})
    by_name = {mt["name"]: mt for mt in jo["materials"]}
    mats = []
    for mt in ji["materials"]:
        src_t = by_name.get(mt["name"])
        t = json.loads(json.dumps(src_t if src_t is not None else mt))
        t_pbr = t.setdefault("pbrMetallicRoughness", {})
        mt_pbr = mt.get("pbrMetallicRoughness") or {}
        if "baseColorTexture" not in t_pbr and "baseColorFactor" in mt_pbr:
            t_pbr["baseColorFactor"] = list(mt_pbr["baseColorFactor"])
        elif "baseColorTexture" in t_pbr:
            t_pbr.setdefault("baseColorFactor", [1.0, 1.0, 1.0, 1.0])
        if "metallicRoughnessTexture" not in t_pbr:
            if "metallicFactor" in mt_pbr:
                t_pbr["metallicFactor"] = mt_pbr["metallicFactor"]
            if "roughnessFactor" in mt_pbr:
                t_pbr["roughnessFactor"] = mt_pbr["roughnessFactor"]
        else:
            t_pbr.setdefault("metallicFactor", 1.0)
            t_pbr.setdefault("roughnessFactor", 1.0)
        if any(mt.get("emissiveFactor", [0, 0, 0])):
            t["emissiveFactor"] = list(mt["emissiveFactor"])
        mt_ext = mt.get("extensions") or {}
        t_ext = dict(t.get("extensions") or {})
        for ext_name in ("KHR_materials_emissive_strength", "KHR_materials_transmission", "KHR_materials_ior", "KHR_materials_volume"):
            if ext_name in mt_ext:
                t_ext[ext_name] = json.loads(json.dumps(mt_ext[ext_name]))
        if t_ext:
            t["extensions"] = t_ext
        if mt.get("extras"):
            t_ex = dict(t.get("extras") or {})
            t_ex.update(json.loads(json.dumps(mt["extras"])))
            t["extras"] = t_ex
        for k in ("doubleSided", "alphaMode", "alphaCutoff"):
            if k in mt:
                t[k] = mt[k]
        mats.append(t)
    j = dict(ji)
    j["meshes"], j["materials"], j["images"] = meshes, mats, images
    j["textures"], j["samplers"] = jo.get("textures", []), jo.get("samplers", [])
    j["accessors"], j["bufferViews"], j["buffers"] = accs, views, [{"byteLength": len(new)}]
    used = sorted({e for m in mats for e in m.get("extensions", {})})
    if used: j["extensionsUsed"] = used
    else: j.pop("extensionsUsed", None)
    j.pop("extensionsRequired", None)
    # the mark studio.sh looks for: only a model that went through the texture-bake route is shown as a result
    extras = j.setdefault("asset", {}).setdefault("extras", {})
    extras.update(baked="texture-bake", baked_size=size,
        bare=[m["name"] for m in ji["materials"] if m.get("pbrMetallicRoughness", {}).get("metallicFactor", 1.0) > 0.5 or "KHR_materials_transmission" in m.get("extensions", {})])   # for studio.py room=auto
    if dedup_plan and dedup_plan.get("groups"):
        extras["shared_uv_groups"] = dedup_plan["groups"]
    glb.write(out, j, bytes(new))
    return missing


DENSITY = 4.0   # texels a millimetre: a scratch half a millimetre wide is two texels, not a smear


def smallest_feature(f):
    """Smallest authored surface feature (mm, pattern) from detail_scale_mm, bump, and vary."""
    cand = []
    if f.get("detail_scale_mm"):
        cand.append((float(f["detail_scale_mm"]), (f.get("bump") or {}).get("pattern") or "detail"))
    b = f.get("bump")
    if isinstance(b, dict) and b.get("mm"):
        cand.append((float(b["mm"]), b.get("pattern", "noise")))
    for p in f.get("vary") or []:
        if isinstance(p, dict) and p.get("mm"):
            cand.append((float(p["mm"]), p.get("pattern", "noise")))
    if not cand:
        return None, None
    return min(cand, key=lambda t: t[0])


def feature_diagnostics(finishes_map, per_mm, size, micro_plan=None):
    """Report macro vs effective detail texel density, smallest represented feature, and Nyquist undersampling."""
    macro = {m: round(size * d, 2) for m, d in per_mm.items()}
    detail = {}
    for m, mac in macro.items():
        mp = (micro_plan or {}).get(m)
        detail[m] = round(max(mac, float(mp["texels_per_mm"])), 2) if mp else mac
    smallest, too_coarse, unresolved = {}, {}, {}
    for m, eff in detail.items():
        f = finishes_map.get(m, {})
        sm_mm, pat = smallest_feature(f)
        smallest[m] = round(sm_mm, 3) if sm_mm is not None else None
        if sm_mm is not None and sm_mm > 0:
            nyquist = (4.0 if pat in ("weave", "stripes", "cells") else 2.0) / sm_mm
            req = max(MACRO_DENSITY, nyquist)
        else:
            req = MACRO_DENSITY
        if eff < req:
            too_coarse[m] = eff
            unresolved[m] = {
                "effective_texels_per_mm": eff,
                "required_texels_per_mm": round(req, 3),
                "smallest_feature_mm": smallest[m],
            }
    return {
        "macro_texels_per_mm": macro,
        "wear_texels_per_mm": macro,
        "micro_tile_texels_per_mm": {m: round(float(mp["texels_per_mm"]), 2) for m, mp in (micro_plan or {}).items()},
        "effective_detail_texels_per_mm": detail,
        "smallest_represented_feature_mm": smallest,
        "too_coarse": too_coarse,
        "unresolved_undersampling": unresolved,
    }


def density(path):
    """For each material, texels a millimetre of surface on a map one texel a side."""
    j, b = glb.read(path)
    area = {}
    for ni, nd in enumerate(j["nodes"]):
        if "mesh" not in nd: continue
        m = glb.world(j)[ni]
        for p in j["meshes"][nd["mesh"]]["primitives"]:
            if "material" not in p or "TEXCOORD_0" not in p.get("attributes", {}): continue
            P, U, I = (glb.get(j, b, x) for x in (p["attributes"]["POSITION"], p["attributes"]["TEXCOORD_0"], p["indices"]))
            W = [[sum(m[r][c] * v[c] for c in range(3)) for r in range(3)] for v in P]
            a = area.setdefault(j["materials"][p["material"]]["name"], [0.0, 0.0])
            for t in range(0, len(I), 3):
                (x, y, z), (u, v, w) = (W[i] for i in I[t:t + 3]), (U[i] for i in I[t:t + 3])
                e, g = [y[k] - x[k] for k in range(3)], [z[k] - x[k] for k in range(3)]
                n = (e[1] * g[2] - e[2] * g[1], e[2] * g[0] - e[0] * g[2], e[0] * g[1] - e[1] * g[0])
                a[0] += sum(q * q for q in n) ** 0.5; a[1] += abs((v[0] - u[0]) * (w[1] - u[1]) - (w[0] - u[0]) * (v[1] - u[1]))
    return {m: (uv / (g * 1e6)) ** 0.5 for m, (g, uv) in area.items() if g > 0}


def half_diagonal(path):
    j, b = glb.read(path)
    w = glb.world(j); lo, hi = [1e9] * 3, [-1e9] * 3
    for ni, nd in enumerate(j["nodes"]):
        for p in j["meshes"][nd["mesh"]]["primitives"] if "mesh" in nd else []:
            for v in glb.get(j, b, p["attributes"]["POSITION"]):
                q = [sum(w[ni][r][c] * v[c] for c in range(3)) + w[ni][r][3] for r in range(3)]
                lo, hi = list(map(min, lo, q)), list(map(max, hi, q))
    return 500.0 * sum((y - x) ** 2 for x, y in zip(lo, hi)) ** 0.5


@contextlib.contextmanager
def _tc_gpu_lock():
    """Cross-process lock around TextureCraft GPU bakes so concurrent runs do not multiply stalls."""
    lock_path = Path(tempfile.gettempdir()) / "gen3d_tc_gpu.lock"
    with open(lock_path, "a+", encoding="utf-8") as fh:
        if os.name == "nt":
            import msvcrt
            fh.seek(0)
            while True:
                try:
                    msvcrt.locking(fh.fileno(), msvcrt.LK_NBLCK, 1)
                    break
                except OSError:
                    time.sleep(0.5)
            try:
                yield
            finally:
                fh.seek(0)
                with contextlib.suppress(OSError):
                    msvcrt.locking(fh.fileno(), msvcrt.LK_UNLCK, 1)
        else:
            import fcntl
            fcntl.flock(fh.fileno(), fcntl.LOCK_EX)
            try:
                yield
            finally:
                fcntl.flock(fh.fileno(), fcntl.LOCK_UN)


def _find_gen3d_bin():
    env_bin = os.environ.get("GEN3D_BIN")
    if env_bin and Path(env_bin).is_file():
        return env_bin
    repo_root = Path(__file__).resolve().parent.parent
    exe = "gen3d.exe" if os.name == "nt" else "gen3d"
    for cand in (repo_root / "target" / "release" / exe, repo_root / "target" / "debug" / exe):
        if cand.is_file():
            return str(cand)
    return shutil.which("gen3d")


def _cache_dir():
    return Path(os.environ.get("GEN3D_BAKE_CACHE") or (Path.home() / ".cache" / "gen3d" / "bake"))


def _sha256_bytes(h, tag, data):
    h.update(tag.encode("utf-8"))
    h.update(b"\0")
    h.update(str(len(data)).encode("ascii"))
    h.update(b"\0")
    h.update(data)
    h.update(b"\0")


def _sha256_files(paths, params=None):
    """Content-addressed SHA-256 across input files, code files, and canonical JSON params."""
    h = hashlib.sha256()
    if params is not None:
        _sha256_bytes(h, "params", json.dumps(params, sort_keys=True, separators=(",", ":")).encode("utf-8"))
    for p in paths:
        if p is None:
            continue
        pp = Path(p)
        if pp.is_file():
            _sha256_bytes(h, str(pp.name), pp.read_bytes())
        else:
            _sha256_bytes(h, str(pp.name), b"<missing>")
    return h.hexdigest()


def _atomic_write_bytes(path, data):
    rp = Path(path)
    rp.parent.mkdir(parents=True, exist_ok=True)
    tmp = rp.with_name(f".{rp.name}.{os.getpid()}.{time.time_ns()}.tmp")
    tmp.write_bytes(data)
    os.replace(tmp, rp)


def _atomic_write_json(path, payload):
    _atomic_write_bytes(path, (json.dumps(payload, sort_keys=True, indent=1) + "\n").encode("utf-8"))


def _load_json_safe(path):
    try:
        return json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError, ValueError):
        return None


def _emit_report(payload, report_path=None):
    txt = json.dumps(payload, indent=1)
    if report_path:
        rp = Path(report_path)
        rp.parent.mkdir(parents=True, exist_ok=True)
        tmp = rp.with_name(f".{rp.name}.{os.getpid()}.{time.time_ns()}.tmp")
        tmp.write_text(txt + "\n", encoding="utf-8")
        os.replace(tmp, rp)
    print(txt, flush=True)


def _run_bake(A):
    t0 = time.time()
    here = Path(__file__).resolve().parent
    cache_enabled = (not A.no_cache) and (os.environ.get("GEN3D_NO_CACHE") != "1")
    cache_root = _cache_dir()
    cache_status = {"uv": "disabled", "proof": "not_run", "bake": "disabled", "dir": str(cache_root)}

    scene = json.loads(Path(A.scene).read_text(encoding="utf-8")) if A.scene != "-" else {}
    ji, _ = glb.read(A.glb)
    work = Path(A.keep) if A.keep else Path(tempfile.mkdtemp(prefix="gen3d-bake-"))
    work.mkdir(parents=True, exist_ok=True)
    uv = work / "uv.glb"
    hw_reuse = not A.no_hardware_uv_reuse

    # Stage A: content-addressed UV pack + optional hardware UV deduplication + welded organic stone ABF++ unwrap.
    uv_code = [here / "bake.py", here / "uv_dedup.py", here / "uv_organic.py", SKILL / "uv_pack.py", SKILL / "uv_report.py", SKILL / "glb.py"]
    organic_uv = not getattr(A, "no_organic_uv", False)
    uv_key = _sha256_files([A.glb, *uv_code], {"exact_uv": bool(A.exact_uv), "hardware_uv_reuse": hw_reuse, "organic_uv": organic_uv, "size": A.size or 2048})
    uv_cdir = cache_root / "uv" / uv_key[:2] / uv_key
    uv_meta = None
    if cache_enabled and (uv_cdir / "uv.glb").is_file() and (uv_cdir / "uv_meta.json").is_file():
        uv_meta = _load_json_safe(uv_cdir / "uv_meta.json")
        if uv_meta and all(k in uv_meta for k in ("packed", "warning", "per_mm", "uvr", "uv_gate_rc", "dedup_plan")):
            shutil.copy2(uv_cdir / "uv.glb", uv)
            cache_status["uv"] = "hit"
        else:
            uv_meta = None
    if uv_meta is None:
        if cache_enabled:
            cache_status["uv"] = "miss"
        dedup_plan = {"dedup_active": False, "stats": {"groups": 0, "cloned_parts": 0, "saved_triangles": 0}, "clones": {}, "groups": {}}
        pack_in = Path(A.glb)
        if hw_reuse:
            cand_in = work / "pack_in.glb"
            dedup_plan = uv_dedup.prepare_pack_glb(A.glb, str(cand_in), glb)
            if dedup_plan.get("dedup_active"):
                pack_in = cand_in
        organic_mats = []
        used_mats = set()
        if organic_uv:
            jp, _ = glb.read(pack_in)
            fin_probe = finishes(jp.get("materials", []), scene.get("materials", {}), 0.5)
            for nd in jp.get("nodes", []):
                if "mesh" not in nd or (nd.get("name") or "").lower().endswith("-colonly"):
                    continue
                for pr in jp["meshes"][nd["mesh"]].get("primitives", []):
                    mi = pr.get("material")
                    if mi is not None:
                        used_mats.add(jp["materials"][mi]["name"])
            for mn in sorted(used_mats):
                fp = fin_probe.get(mn) or {}
                if (fp.get("class") or "").lower() == "stone" or (fp.get("made_of") or "").lower() in ("stone", "granite", "basalt", "slate", "sandstone", "limestone"):
                    organic_mats.append(mn)
        if organic_mats and set(organic_mats) >= used_mats:
            org_cmd = [sys.executable, str(here / "uv_organic.py"), str(pack_in), str(uv), "--materials", ",".join(organic_mats), "--size", str(A.size or 2048), "--drop-colliders", *(["--exact"] if A.exact_uv else [])]
            r = subprocess.run(org_cmd, capture_output=True, text=True)
            if r.returncode: sys.exit(r.stdout + r.stderr)
            packed = json.loads(r.stdout.splitlines()[-1])
        else:
            pack_dst = (work / "uv_tmp.glb") if organic_mats else uv
            r = subprocess.run([sys.executable, str(SKILL / "uv_pack.py"), str(pack_in), str(pack_dst), "--own", *(["--exact"] if A.exact_uv else [])], capture_output=True, text=True)
            if r.returncode: sys.exit(r.stdout + r.stderr)
            packed = json.loads(r.stdout.splitlines()[-1])
            if organic_mats:
                org_cmd = [sys.executable, str(here / "uv_organic.py"), str(pack_dst), str(uv), "--materials", ",".join(organic_mats), "--size", str(A.size or 2048), "--drop-colliders", *(["--exact"] if A.exact_uv else [])]
                r2 = subprocess.run(org_cmd, capture_output=True, text=True)
                if r2.returncode: sys.exit(r2.stdout + r2.stderr)
                org_rep = json.loads(r2.stdout.splitlines()[-1])
                packed["organic_uv"] = org_rep.get("per_material", {})
        warning = packed.get("warning", "").replace("--exact", "--exact-uv")
        per_mm = density(uv)
        gate_size = A.size or next((n for n in (1024, 2048) if n * min(per_mm.values()) >= DENSITY), 4096)
        gate = subprocess.run([sys.executable, str(SKILL / "uv_report.py"), str(uv), "--size", str(gate_size), "--json"], capture_output=True, text=True)
        uvr = json.loads(gate.stdout)
        uv_meta = {"packed": packed, "warning": warning, "per_mm": per_mm, "uvr": uvr, "uv_gate_rc": gate.returncode, "dedup_plan": dedup_plan}
        if cache_enabled:
            uv_cdir.mkdir(parents=True, exist_ok=True)
            _atomic_write_bytes(uv_cdir / "uv.glb", uv.read_bytes())
            _atomic_write_json(uv_cdir / "uv_meta.json", uv_meta)

    packed = uv_meta["packed"]
    warning = uv_meta["warning"]
    if warning: print("WARNING: " + warning, file=sys.stderr)
    t_uv = time.time()
    per_mm = uv_meta["per_mm"]
    uvr = uv_meta["uvr"]
    uv_gate_rc = int(uv_meta["uv_gate_rc"])
    dedup_plan = uv_meta["dedup_plan"]
    if not A.size:
        A.size = next((n for n in (1024, 2048) if n * min(per_mm.values()) >= DENSITY), 4096)

    # Stage P: mesh and UV proof (8 strict gates): pure-Rust BVH (`gen3d measure --proof --uv-packed --strict`) by default,
    # falling back to legacy Blender `mesh_check.py` when `--blender-check` is set or no gen3d binary is available.
    mesh, proven, mesh_gate_label = {}, True, "not run"
    if A.full_check:
        gen3d_bin = None if A.blender_check else _find_gen3d_bin()
        proof_code = [Path(gen3d_bin)] if gen3d_bin else [SKILL / "mesh_check.py"]
        proof_key = _sha256_files([uv, *proof_code], {"size": A.size, "blender_check": bool(A.blender_check)})
        proof_cdir = cache_root / "proof" / proof_key[:2] / proof_key
        p_meta = None
        if cache_enabled and (proof_cdir / "proof_meta.json").is_file():
            p_meta = _load_json_safe(proof_cdir / "proof_meta.json")
            if p_meta and all(k in p_meta for k in ("proven", "mesh", "mesh_gate_label")):
                cache_status["proof"] = "hit"
            else:
                p_meta = None
        if p_meta is None:
            cache_status["proof"] = "miss" if cache_enabled else "disabled"
            if gen3d_bin:
                mc = subprocess.run(
                    [gen3d_bin, "measure", str(uv), "--proof", "--uv-packed", "--strict", "--size", str(A.size)],
                    capture_output=True, text=True, encoding="utf-8", errors="replace",
                )
                try:
                    rep_proof = json.loads(mc.stdout).get("proof", {})
                    si = rep_proof.get("self_intersections", {})
                    uvp = rep_proof.get("uvs", {})
                    mesh = {
                        "same_mesh_crossings": si.get("same_mesh_crossings", 0),
                        "coplanar_pairs": si.get("coplanar_pairs", 0),
                        "degenerate_triangles": si.get("degenerate_triangles", 0),
                        "zero_area_uv": uvp.get("total_zero_area_uv", 0),
                        "uv_outside_0_1": uvp.get("total_outside_0_1", 0),
                        "uv_overlap_pairs": uvp.get("total_overlap_pairs", 0),
                        "uv_folded_triangles": uvp.get("total_folded_uv", 0),
                        "max_part_p90_stretch": uvp.get("max_part_p90_stretch", 0.0),
                        "total_mip_bleed_cells": uvp.get("total_mip_bleed_cells", 0),
                        "min_uv_occupancy": uvp.get("min_uv_occupancy", 0.0),
                        "crossing_samples": si.get("crossing_samples", []),
                        "coplanar_samples": si.get("coplanar_samples", []),
                    }
                except json.JSONDecodeError:
                    mesh = {"error": (mc.stdout + mc.stderr)[-1500:]}
                proven = mc.returncode == 0
                mesh_gate_label = "pass (rust-bvh)" if proven else "fail"
            else:
                mc = subprocess.run([sys.executable, str(SKILL / "mesh_check.py"), "--glb", str(uv), "--self-intersections", "--strict",
                                     "--texture-size", str(A.size), "--coplanar-budget", "10000000"], capture_output=True, text=True)
                line = next((l for l in mc.stdout.splitlines() if l.startswith("GEOMETRY_REPORT ")), "")
                mesh = json.JSONDecoder().raw_decode(line[len("GEOMETRY_REPORT "):])[0] if line else {"error": (mc.stdout + mc.stderr)[-1500:]}
                proven = mc.returncode == 0
                mesh_gate_label = "pass (blender)" if proven else "fail"
            p_meta = {"proven": proven, "mesh": mesh, "mesh_gate_label": mesh_gate_label}
            if cache_enabled:
                proof_cdir.mkdir(parents=True, exist_ok=True)
                _atomic_write_json(proof_cdir / "proof_meta.json", p_meta)
        proven = bool(p_meta["proven"])
        mesh = p_meta["mesh"]
        mesh_gate_label = p_meta["mesh_gate_label"]

    if uv_gate_rc or not proven:
        keys = ("same_mesh_crossings", "coplanar_pairs", "degenerate_triangles", "zero_area_uv", "uv_outside_0_1", "uv_overlap_pairs", "uv_folded_triangles", "max_part_p90_stretch", "crossing_samples", "coplanar_samples", "truncated", "error")
        _emit_report({"ok": False, "out": None, "refused": "the UV or mesh gate failed; nothing was baked",
                      "uv_gate": "pass" if uv_gate_rc == 0 else {m: x for m, x in uvr.items() if not x["pass"]},
                      "mesh_gate": (mesh_gate_label if A.full_check else "not run") if proven else {k: (mesh.get(k) if not isinstance(mesh.get(k), list) else mesh[k][:8]) for k in keys if mesh.get(k)},
                      "uv_glb": str(uv), "cache": cache_status,
                      "hardware_uv_reuse": dedup_plan.get("stats", {})}, A.report)
        sys.exit(1)

    worn = how_worn(A.worn, scene)
    fin = finishes(ji["materials"], scene.get("materials", {}), worn)
    micro_enabled = not A.no_micro_detail
    # Stage B: content-addressed TextureCraft bake + wear + retarget + tiling micro-detail injection.
    bake_code = [here / "bake.py", here / "wear.py", here / "solid_wood.py", here / "micro_detail.py", SKILL / "tc.py", SKILL / "scrape.py", SKILL / "glb.py"]
    bake_params = {
        "uv_key": uv_key,
        "fin": fin,
        "size": A.size,
        "worn": worn,
        "micro_detail": micro_enabled,
        "cpu_bake": os.environ.get("TC_CPU_BAKE", ""),
    }
    bake_key = _sha256_files([uv, A.glb, *bake_code], bake_params)
    bake_cdir = cache_root / "bake" / bake_key[:2] / bake_key
    b_meta = None
    if cache_enabled and (bake_cdir / "baked.glb").is_file() and (bake_cdir / "bake_meta.json").is_file():
        b_meta = _load_json_safe(bake_cdir / "bake_meta.json")
        if b_meta and all(k in b_meta for k in ("ok", "texture_sets", "triangles_without_uv", "diag", "stalls", "worn_report", "project")):
            Path(A.out).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(bake_cdir / "baked.glb", A.out)
            cache_status["bake"] = "hit"
        else:
            b_meta = None

    if b_meta is None:
        if cache_enabled:
            cache_status["bake"] = "miss"
        only_kinds = {m: {k for k, v in f["wear"].items() if v > 0} for m, f in fin.items()}
        for m_name, f_obj in fin.items():
            f_obj["_mat_name"] = m_name
        lay_by_mat = material_lay_axes(uv)
        tc_work = work / "tc"
        tc_work.mkdir(parents=True, exist_ok=True)
        wood_maps = solid_wood.generate_maps(str(uv), fin, tc_work, size=A.size)
        tc.layer_steps, seen, pictures = grained(half_diagonal(uv), lay_by_mat=lay_by_mat, wood_maps=wood_maps), {}, {}
        def shaped(path, out_dir, size, amounts, seed=7):      # the skill asks kind by kind; the shape is read once
            if not any(only_kinds.values()):
                return {}
            if not pictures: pictures.update(wear.masks(path, out_dir, size, worn, report=seen, only_kinds=only_kinds))
            return {m: pictures[Path(out_dir).name][m] for m in amounts if m in pictures.get(Path(out_dir).name, {})}
        tc.Session.run = on_last_effect(tc.Session.run)
        tc.UNDER, scrape.masks = set(wear.KINDS), shaped
        with _tc_gpu_lock():
            rep = tc.bake(uv, fin, work / "tc", A.size,
                          base_dir=Path(A.scene).parent if A.scene != "-" else Path("."))
        t1 = time.time()
        missing = retarget(A.glb, rep["textured_glb"], A.out, A.size, dedup_plan=dedup_plan)
        micro_plan = micro_detail.plan_micro_detail(fin, per_mm, A.size) if micro_enabled else {}
        if micro_plan:
            micro_detail.inject_micro_detail(A.out, micro_plan, glb)
        diag = feature_diagnostics(fin, per_mm, A.size, micro_plan=micro_plan)
        ok = rep["ok"] and missing == 0
        b_meta = {
            "ok": ok,
            "texture_sets": rep["texture_sets"],
            "triangles_without_uv": missing,
            "stalls": rep["stalls"],
            "worn_report": {"setting": worn, **seen, "share": rep["worn"]},
            "diag": diag,
            "micro_detail": {m: {k: v for k, v in s.items() if k in ("pattern", "tile_mm", "tile_px", "texels_per_mm", "feature_mm")} for m, s in micro_plan.items()},
            "seconds": {"uv": round(t_uv - t0, 1), **rep["seconds"], "retarget": round(time.time() - t1, 1)},
            "project": rep["project"],
        }
        if cache_enabled and ok:
            bake_cdir.mkdir(parents=True, exist_ok=True)
            _atomic_write_bytes(bake_cdir / "baked.glb", Path(A.out).read_bytes())
            _atomic_write_json(bake_cdir / "bake_meta.json", b_meta)

    diag = b_meta["diag"]
    ok = bool(b_meta["ok"])
    _emit_report({
        "ok": ok, "out": A.out, "texture_sets": b_meta["texture_sets"], "triangles_without_uv": b_meta["triangles_without_uv"],
        "uv_gate": "pass", "mesh_gate": mesh_gate_label if A.full_check else "not run: --full-check", "size": A.size,
        "texels_per_mm": diag["macro_texels_per_mm"], **diag,
        "micro_detail": b_meta.get("micro_detail", {}),
        "hardware_uv_reuse": dedup_plan.get("stats", {}),
        "cache": cache_status,
        "uv_packing": packed.get("packing"), **({"warning": warning} if warning else {}),
        "stalls": b_meta["stalls"], "worn": b_meta["worn_report"],
        "seconds": {"uv": round(t_uv - t0, 1), "total": round(time.time() - t0, 2), **(b_meta.get("seconds") if cache_status["bake"] != "hit" else {"bake_cached": True})},
        "project": b_meta["project"],
    }, A.report)
    if not A.keep: shutil.rmtree(work, ignore_errors=True)
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("scene"); ap.add_argument("glb"); ap.add_argument("out")
    ap.add_argument("--size", type=int, default=0, help="texels a side; by default as many as give every material DENSITY, 1024 to 4096"); ap.add_argument("--keep")
    ap.add_argument("--worn", type=float, help="how worn: 0 new, 0.5 years of use, 1 neglected; else the scene's \"worn\", else what its \"condition\" stands for, else 0.5")
    ap.add_argument("--exact-uv", action="store_true", help="the original, slower UV packing, for a picture-perfect model")
    ap.add_argument("--full-check", action="store_true", help="also prove the mesh (pure-Rust BVH fast path by default; pass --blender-check for legacy Blender mesh_check.py)")
    ap.add_argument("--blender-check", action="store_true", help="with --full-check, force legacy Blender mesh_check.py instead of pure-Rust gen3d measure --proof")
    ap.add_argument("--no-cache", action="store_true", help="bypass the content-addressed stage cache")
    ap.add_argument("--no-hardware-uv-reuse", action="store_true", help="do not deduplicate repeated small hardware UVs before packing")
    ap.add_argument("--no-micro-detail", action="store_true", help="skip tiling micro-detail normal/roughness injection (TEXCOORD_1)")
    ap.add_argument("--no-organic-uv", action="store_true", help="skip welded-topology ABF++ organic UV unwrapping for stone materials")
    ap.add_argument("--report", help="write bake report JSON atomically to this path")
    A = ap.parse_args()
    sys.exit(_run_bake(A))


if __name__ == "__main__":
    main()
