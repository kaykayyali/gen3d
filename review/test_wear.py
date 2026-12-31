"""python test_wear.py : wear.py on simple shapes whose answer is known. Needs numpy, scipy, Pillow and the texture-bake skill
(TEXTURE_BAKE); no Blender, no TextureCraft. About half a minute."""
import array, sys, tempfile, unittest
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bake, wear  # noqa: E402  (bake.py finds the skill)

glb = bake.glb


def box(lo, hi, n=4):
    lo, hi, T = np.array(lo, float), np.array(hi, float), []
    for a in range(3):
        b, c = (a + 1) % 3, (a + 2) % 3
        for side in (0, 1):
            for i in range(n):
                for j in range(n):
                    q = np.zeros((4, 3)); q[:, a] = (lo, hi)[side][a]
                    for k, (u, v) in enumerate(((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))):
                        q[k, b], q[k, c] = lo[b] + (hi - lo)[b] * u / n, lo[c] + (hi - lo)[c] * v / n
                    q = q if side else q[::-1]; T += [q[[0, 1, 2]], q[[0, 2, 3]]]
    T = np.array(T); return T, np.repeat(wear.unit(np.cross(T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]))[:, None], 3, 1)


def tube(r, h, seg=48, at=(0, 0, 0), axis=1, rows=8):
    a = np.linspace(0, 2 * np.pi, seg + 1)[:-1]; ring = np.stack([np.cos(a), 0 * a, -np.sin(a)], 1); T, N = [], []
    for i in range(seg):
        j = (i + 1) % seg
        for k in range(rows):
            y0, y1 = np.array([0, h * k / rows, 0]), np.array([0, h * (k + 1) / rows, 0])
            p = [ring[i] * r + y0, ring[j] * r + y0, ring[j] * r + y1, ring[i] * r + y1]; n = [ring[i], ring[j], ring[j], ring[i]]
            T += [[p[0], p[1], p[2]], [p[0], p[2], p[3]]]; N += [[n[0], n[1], n[2]], [n[0], n[2], n[3]]]
        for y, s in ((0, -1), (h, 1)):
            c, u = np.array([0, y, 0.]), np.array([0, s, 0.]); t = [c, ring[i] * r + c, ring[j] * r + c]; T.append(t if s > 0 else t[::-1]); N.append([u] * 3)
    turn = {1: np.eye(3), 2: np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0.]])}[axis]
    return np.array(T) @ turn.T + np.array(at), np.array(N) @ turn.T


def model(path, *pieces):
    """One material; every triangle has its own square of the map."""
    T, N = (np.concatenate([p[i] for p in pieces]).astype(np.float32) for i in (0, 1)); n = len(T); k = int(np.ceil(n ** .5))
    c = np.stack([np.arange(n) % k, np.arange(n) // k], 1)[:, None]; U = ((c + np.array([[.1, .1], [.9, .1], [.1, .9]])) / k).astype(np.float32)
    data, views, accs = b"", [], []
    for a, typ in ((T, "VEC3"), (N, "VEC3"), (U, "VEC2")):
        a = a.reshape(n * 3, -1); views.append({"buffer": 0, "byteOffset": len(data), "byteLength": a.nbytes}); accs.append({"bufferView": len(views) - 1, "componentType": 5126, "count": n * 3, "type": typ, "min": a.min(0).tolist(), "max": a.max(0).tolist()}); data += a.tobytes()
    i = array.array("I", range(n * 3)).tobytes(); views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(i)}); accs.append({"bufferView": 3, "componentType": 5125, "count": n * 3, "type": "SCALAR"}); data += i
    glb.write(path, {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}], "materials": [{"name": "M_Paint"}], "buffers": [{"byteLength": len(data)}], "bufferViews": views, "accessors": accs,
                     "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}]}, data)
    return path


class Wear(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory(); d = Path(cls.dir.name)
        cls.cube = wear.Shape(model(d / "cube.glb", box((0, 0, 0), (.4, .4, .4), 6)))
        cls.tube = wear.Shape(model(d / "tube.glb", tube(.025, .9)))
        door = box((0, 0, 0), (.5, .9, .03), 6)
        cls.door = wear.Shape(model(d / "door.glb", door, tube(.012, .008, 6, (.1, .6, .03), 2, 1), box((.40, .35, .055), (.415, .55, .07), 2), box((.40, .37, .028), (.415, .385, .058), 1), box((.40, .515, .028), (.415, .53, .058), 1)))
        cls.path = d / "door.glb"

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    def bare(self, s, worn=.5):
        return s.chips(s.p, s.look(s.p, s.q, s.of), worn) > 0

    def test_a_round_tube_is_no_edge(self):
        s = self.tube; e = s.look(s.p, s.q, s.of)["edge"]; mid = (s.p[:, 1] > .1) & (s.p[:, 1] < .8)
        self.assertLess(e[mid].max(), .02); self.assertGreater(e[(s.p[:, 1] > .899) & (np.hypot(s.p[:, 0], s.p[:, 2]) > .023)].mean(), .4)

    def test_the_number_of_triangles_does_not_matter(self):
        d = Path(self.dir.name)
        for seg in (16, 128):
            s = wear.Shape(model(d / f"t{seg}.glb", tube(.025, .9, seg))); mid = (s.p[:, 1] > .1) & (s.p[:, 1] < .8)
            self.assertLess(s.look(s.p, s.q, s.of)["edge"][mid].max(), .02, seg)

    def test_chips_sit_on_edges_not_on_faces(self):
        s = self.cube; b = self.bare(s); off = np.sort(np.minimum(s.p, .4 - s.p), 1)[:, 1]                    # distance to the nearest edge
        self.assertGreater(b[off < s.c].mean(), .12); self.assertLess(b[(off > .05) & (s.p[:, 1] > .06)].mean(), .004)      # the underside stands on the floor: that is foot

    def test_more_worn_is_more_bare_and_zero_is_clean(self):
        share = [self.bare(self.cube, w).mean() for w in (.1, .4, .7, 1)]
        self.assertEqual(share, sorted(share)); self.assertGreater(share[3], 3 * share[0])
        f = bake.finishes([{"name": "M_Paint", "extras": {"finish": {"under": "steel", "wear": {"edges": {"amount": .4}}}}, "pbrMetallicRoughness": {"metallicFactor": 0}}], {}, 0)
        self.assertEqual(f["M_Paint"]["wear"], {})

    def test_bolt_and_handle_are_found_by_shape(self):
        s = self.door; self.assertEqual((s.count, int(s.fastener.sum()), int(s.handle.sum())), (5, 3, 1))                # the two feet of the handle sit like bolts
        f = s.look(s.p, s.q, s.of); self.assertGreater(f["handle"][(s.p[:, 2] > .06)].min(), .9)
        round_ = np.hypot(s.p[:, 0] - .1, s.p[:, 1] - .6); self.assertGreater(f["bolt"][round_ < .014].mean(), .5); self.assertLess(f["bolt"][(round_ > .08) & (s.p[:, 0] < .3)].max(), .05)

    def test_rust_runs_down_from_where_water_stays(self):
        s = self.door; x, power, width = wear.runs(s, .9); self.assertGreater(len(x), 50)
        self.assertTrue(((power >= 0) & (power <= 1)).all() and (width > 0).all())
        d, _ = s.tree.query(x); self.assertLess(np.quantile(d, .99), 2 * s.step)                                        # on the surface
        at = [(.08 + .07 * i, .6, .03) for i in range(12)]                                                               # a row of bolts: rust below them, not above
        s = wear.Shape(model(Path(self.dir.name) / "row.glb", box((0, 0, 0), (.93, .9, .03), 6), *(tube(.012, .008, 6, a, 2, 1) for a in at)))
        self.assertEqual(int(s.fastener.sum()), 12); got = wear.paint(s, s.p, s.q, s.of, .9, wear.runs(s, .9))["rust"]
        near = (np.abs(s.p[:, :1] - np.array(at)[:, 0]).min(1) < .012) & (np.abs(s.p[:, 2] - .03) < 1e-4); y = s.p[:, 1] - .6
        self.assertGreater(got[near & (y < -.03) & (y > -.09)].mean(), 2 * got[near & (y > .03) & (y < .09)].mean())

    def test_dirt_lies_low_and_in_corners(self):
        s = self.door; d = wear.paint(s, s.p, s.q, s.of, .5, (np.zeros((0, 3)),) * 3)["dirt"]; face = (s.p[:, 2] > .0299) & (s.p[:, 2] < .0301) & (s.p[:, 0] > .15) & (s.p[:, 0] < .35)
        self.assertGreater(d[face & (s.p[:, 1] < .1)].mean(), 1.5 * d[face & (s.p[:, 1] > .6)].mean())

    def test_chips_grow_slower_than_the_part(self):
        self.assertAlmostEqual(wear.lengths(1.6) / wear.lengths(.4), 2, places=2); self.assertLess(wear.lengths(100), .0091)

    def test_the_same_file_gives_the_same_pictures(self):
        out = []
        for k in "ab":
            d = Path(self.dir.name) / k; d.mkdir(); r = wear.masks(self.path, d, 256, .5); out.append({n: r[n]["M_Paint"][0].read_bytes() for n in wear.KINDS})
        self.assertEqual(out[0], out[1])

    def test_one_setting_and_where_it_comes_from(self):
        for asked, scene, want in ((None, {}, .5), (.2, {"worn": .9}, .2), (0, {"worn": .9}, 0), (None, {"worn": .9, "condition": "new"}, .9), (None, {"condition": "filthy"}, .8),
                                   (None, {"condition": {"like": "new", "rust": .3}}, 0), (None, {"condition": {"rust": .3}}, .5), (3, {}, 1)):
            self.assertEqual(bake.how_worn(asked, scene), want, (asked, scene))

    def test_every_layer_has_a_picture_and_every_picture_a_layer(self):
        self.assertEqual({k for v in bake.LAYERS.values() for k in v}, set(wear.KINDS)); self.assertEqual(list(wear.KINDS), sorted(wear.KINDS))


def multi_model(path, groups):
    """Build a multi-node/multi-material GLB: groups = [(mat_dict, [piece_0, piece_1, ...]), ...]."""
    mats, meshes, nodes, views, accs, bin_data = [], [], [], [], [], bytearray()
    for gi, (mat_dict, pieces) in enumerate(groups):
        mats.append(mat_dict)
        T, N = (np.concatenate([p[i] for p in pieces]).astype(np.float32) for i in (0, 1))
        n = len(T); k = int(np.ceil(max(n, 1) ** .5))
        c = np.stack([np.arange(n) % k, np.arange(n) // k], 1)[:, None]
        U = ((c + np.array([[.1, .1], [.9, .1], [.1, .9]])) / k).astype(np.float32)
        a_start = len(accs)
        for a, typ in ((T, "VEC3"), (N, "VEC3"), (U, "VEC2")):
            a = a.reshape(n * 3, -1)
            views.append({"buffer": 0, "byteOffset": len(bin_data), "byteLength": a.nbytes})
            accs.append({"bufferView": len(views) - 1, "componentType": 5126, "count": n * 3, "type": typ,
                         "min": a.min(0).tolist(), "max": a.max(0).tolist()})
            bin_data.extend(a.tobytes())
        idx = array.array("I", range(n * 3)).tobytes()
        views.append({"buffer": 0, "byteOffset": len(bin_data), "byteLength": len(idx)})
        accs.append({"bufferView": len(views) - 1, "componentType": 5125, "count": n * 3, "type": "SCALAR"})
        bin_data.extend(idx)
        meshes.append({"name": f"mesh_{gi}", "primitives": [{"attributes": {"POSITION": a_start, "NORMAL": a_start + 1, "TEXCOORD_0": a_start + 2}, "indices": a_start + 3, "material": gi}]})
        nodes.append({"name": f"node_{gi}", "mesh": gi})
    glb.write(path, {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}],
                     "nodes": nodes, "materials": mats, "buffers": [{"byteLength": len(bin_data)}],
                     "bufferViews": views, "accessors": accs, "meshes": meshes}, bytes(bin_data))
    return path


class Milestone1B(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    def test_wheel_region_scale_matches_standalone_and_on_5m_vehicle(self):
        d = Path(self.dir.name)
        rim = tube(.225, .18, seg=32, at=(0, .37, 0), axis=2, rows=4)
        lugs = [tube(.014, .016, seg=8, at=(.11 * np.cos(a), .37 + .11 * np.sin(a), .18), axis=2, rows=1)
                for a in np.linspace(0, 2 * np.pi, 4, endpoint=False)]
        alone = wear.Shape(multi_model(d / "wheel_alone.glb", [({"name": "M_Rim"}, [rim, *lugs])]))
        body = box((-2.5, .25, -1.8), (2.5, 1.85, 0.0), n=4)
        on_veh = wear.Shape(multi_model(d / "wheel_on_veh.glb", [({"name": "M_Rim"}, [rim, *lugs]), ({"name": "M_Body"}, [body])]))
        rim_alone_c = alone.region_c[alone.piece_mat == "M_Rim"]
        rim_veh_c = on_veh.region_c[on_veh.piece_mat == "M_Rim"]
        body_veh_c = on_veh.region_c[on_veh.piece_mat == "M_Body"]
        self.assertEqual(len(rim_alone_c), len(rim_veh_c))
        for a, b in zip(sorted(rim_alone_c), sorted(rim_veh_c)):
            self.assertAlmostEqual(a, b, places=6)
        self.assertGreater(body_veh_c[0], 2.0 * rim_veh_c[0])
        # Verify rim bare/chip share stays consistent across standalone vs 5m vehicle (not blown up by 5m diagonal)
        out_a, out_v = d / "m_a", d / "m_v"
        out_a.mkdir(); out_v.mkdir()
        da = wear.masks(d / "wheel_alone.glb", out_a, size=128, worn=0.7, only=("M_Rim",), only_kinds={"M_Rim": {"bare"}})
        dv = wear.masks(d / "wheel_on_veh.glb", out_v, size=128, worn=0.7, only=("M_Rim",), only_kinds={"M_Rim": {"bare"}})
        self.assertAlmostEqual(da["bare"]["M_Rim"][1], dv["bare"]["M_Rim"][1], delta=0.05)

    def test_semantic_routing_under_rusted_out_and_canvas_roughness(self):
        mats = [
            {"name": "M_Steel", "extras": {"finish": {"class": "ferrous", "corrosion": True, "made_of": "steel", "wear": {"rust": 0.9, "oil": 0.2}}}, "pbrMetallicRoughness": {"metallicFactor": 1.0, "roughnessFactor": 0.35}},
            {"name": "M_Brass", "extras": {"finish": {"class": "nonferrous", "corrosion": False, "made_of": "brass", "wear": {"rust": 0.8, "stains": 0.6}}}, "pbrMetallicRoughness": {"metallicFactor": 1.0, "roughnessFactor": 0.35}},
            {"name": "M_Anodized", "extras": {"finish": {"class": "anodized", "corrosion": False, "made_of": "anodized_aluminum", "wear": {"rust": 0.9, "stains": 0.5}}}, "pbrMetallicRoughness": {"metallicFactor": 0.9, "roughnessFactor": 0.3}},
            {"name": "M_Optic", "extras": {"finish": {"class": "optical", "corrosion": False, "made_of": "optical_polycarbonate", "clear": 0.35, "wear": {"rust": 0.8, "stains": 0.5, "oil": 0.4}}}, "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.08}},
            {"name": "M_Crystal", "extras": {"finish": {"class": "mineral", "corrosion": False, "made_of": "crystal", "clear": 0.55, "wear": {"rust": 0.8, "stains": 0.5, "oil": 0.4}}}, "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.12}},
            {"name": "M_Canvas", "extras": {"finish": {"class": "textile", "corrosion": False, "made_of": "canvas_heavy", "wear": {"dirt": 0.3, "oil": 0.4, "rust": 0.9, "stains": 0.6}, "vary": [{"pattern": "weave", "mm": 4, "shade": 0.8, "rough": -0.3, "amount": 0.4}]}}, "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.92}},
        ]
        worn = bake.how_worn(None, {"condition": "rusted_out"})
        fin = bake.finishes(mats, {}, worn)
        self.assertIn("rust", fin["M_Steel"]["wear"])
        for n in ("M_Brass", "M_Anodized", "M_Optic", "M_Crystal", "M_Canvas"):
            self.assertNotIn("rust", fin[n]["wear"], n)
            self.assertNotIn("stains", fin[n]["marks"], n)
        self.assertEqual(fin["M_Optic"]["wear"], {})
        self.assertEqual(fin["M_Optic"]["marks"], {})
        self.assertNotIn("bare", fin["M_Crystal"]["wear"])
        self.assertNotIn("oil", fin["M_Crystal"]["marks"])
        self.assertNotIn("oil", fin["M_Canvas"]["marks"])
        # Verify canvas layers generated for TextureCraft keep roughness >= 0.88
        orig_layer_steps = bake.tc.layer_steps
        try:
            steps = bake.grained(500.0)(fin["M_Canvas"], Path("."), Path("."), {"dirt": "M_Canvas_dirt.png"})
            fill_roughs = [p["roughness"] for cid, p in steps if cid == "layer.add.fill" and "roughness" in p]
            self.assertTrue(fill_roughs)
            self.assertGreaterEqual(min(fill_roughs), 0.88)
        finally:
            bake.tc.layer_steps = orig_layer_steps

    def test_unclassified_emissive_and_authored_zero_wear(self):
        mats = [
            {"name": "M_LED", "emissiveFactor": [1.0, 0.2, 0.0], "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.2}},
            {"name": "M_Pane", "extensions": {"KHR_materials_transmission": {"transmissionFactor": 0.8}}, "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.05}},
            {"name": "M_Fallback", "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.5}},
            {"name": "M_ZeroRust", "extras": {"finish": {"under": "steel", "wear": {"rust": 0, "bare": 0.0, "edges": 0.5}}}, "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.4}},
            {"name": "M_NoChips", "extras": {"finish": {"under": "steel", "wear": {"edges": 0, "chips": 0}}}, "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.4}},
        ]
        fin = bake.finishes(mats, {}, 0.8)
        self.assertEqual(bake.stuff(fin["M_LED"]), "optical")
        self.assertNotIn("under", fin["M_LED"])
        self.assertNotIn("clear", fin["M_LED"])
        self.assertEqual(fin["M_LED"]["wear"], {})
        self.assertEqual(bake.stuff(fin["M_Pane"]), "optical")
        self.assertEqual(bake.stuff(fin["M_Fallback"]), "paint")
        self.assertEqual(fin["M_ZeroRust"]["wear"]["rust"], 0.0)
        self.assertEqual(fin["M_ZeroRust"]["wear"]["bare"], 0.0)
        self.assertEqual(fin["M_NoChips"]["wear"]["bare"], 0.0)
        self.assertEqual(fin["M_NoChips"]["wear"]["rim"], 0.0)

    def test_retarget_preserves_finish_ior_transmission_emissive_and_pbr(self):
        d = Path(self.dir.name)
        eng, tc_in, out = d / "eng.glb", d / "tc.glb", d / "out.glb"
        tri = box((0, 0, 0), (.2, .2, .2), n=1)
        mats_eng = [{
            "name": "M_GlowCrystal",
            "pbrMetallicRoughness": {"baseColorFactor": [0.2, 0.7, 0.9, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.12},
            "emissiveFactor": [0.1, 0.4, 0.6],
            "extensions": {
                "KHR_materials_emissive_strength": {"emissiveStrength": 1.5},
                "KHR_materials_transmission": {"transmissionFactor": 0.55},
                "KHR_materials_ior": {"ior": 1.54},
            },
            "extras": {"finish": {"class": "mineral", "corrosion": False, "made_of": "crystal"}},
        }]
        mats_tc = [{"name": "M_GlowCrystal", "pbrMetallicRoughness": {"baseColorFactor": [1.0, 1.0, 1.0, 1.0]}}]
        multi_model(eng, [(mats_eng[0], [tri])])
        multi_model(tc_in, [(mats_tc[0], [tri])])
        missing = bake.retarget(str(eng), str(tc_in), str(out), 1024)
        self.assertEqual(missing, 0)
        j_out, _ = glb.read(out)
        m = j_out["materials"][0]
        self.assertEqual(m["extras"]["finish"]["made_of"], "crystal")
        self.assertEqual(m["extensions"]["KHR_materials_ior"]["ior"], 1.54)
        self.assertEqual(m["extensions"]["KHR_materials_transmission"]["transmissionFactor"], 0.55)
        self.assertEqual(m["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"], 1.5)
        self.assertEqual(m["emissiveFactor"], [0.1, 0.4, 0.6])
        self.assertEqual(m["pbrMetallicRoughness"]["roughnessFactor"], 0.12)
        self.assertEqual(m["pbrMetallicRoughness"]["baseColorFactor"], [0.2, 0.7, 0.9, 1.0])

    def test_only_kinds_empty_masks_and_feature_diagnostics(self):
        d = Path(self.dir.name)
        mpath = multi_model(d / "two.glb", [({"name": "M_Optic"}, [box((0, 0, 0), (.1, .1, .1), n=2)]),
                                              ({"name": "M_Paint"}, [box((.2, 0, 0), (.4, .2, .2), n=2)])])
        out_m = d / "only_m"; out_m.mkdir()
        res = wear.masks(mpath, out_m, size=64, worn=0.5, only_kinds={"M_Optic": set(), "M_Paint": {"dirt"}})
        self.assertEqual(list(res["dirt"].keys()), ["M_Paint"])
        self.assertEqual(res["bare"], {})
        self.assertFalse((out_m / "M_Optic_dirt.png").exists())
        self.assertTrue((out_m / "M_Paint_dirt.png").exists())
        fin = {
            "M_Canvas": {"bump": {"pattern": "weave", "mm": 4.0}},
            "M_Macro": {},
        }
        bad = bake.feature_diagnostics(fin, {"M_Canvas": 0.75 / 1000.0, "M_Macro": 0.75 / 1000.0}, 1000)
        self.assertIn("M_Canvas", bad["too_coarse"])
        self.assertIn("M_Canvas", bad["unresolved_undersampling"])
        self.assertNotIn("M_Macro", bad["too_coarse"])
        good = bake.feature_diagnostics(fin, {"M_Canvas": 1.2 / 1000.0, "M_Macro": 0.75 / 1000.0}, 1000)
        self.assertEqual(good["too_coarse"], {})
        self.assertEqual(good["unresolved_undersampling"], {})

    def test_passivated_steel_powder_coat_and_atomic_report(self):
        d = Path(self.dir.name)
        mats = [
            {"name": "M_Screw_BlackOxide", "extras": {"finish": {"class": "ferrous", "corrosion": True, "made_of": "steel", "wear": {"crevices": 0.6, "dirt": 0.15, "rust": 0.08}}}, "pbrMetallicRoughness": {"metallicFactor": 0.85, "roughnessFactor": 0.32}},
            {"name": "M_NIND_BrightSteel", "extras": {"finish": {"class": "ferrous", "corrosion": True, "made_of": "ground_steel", "wear": {"crevices": 0.25, "dirt": 0.06, "rust": 0.03}}}, "pbrMetallicRoughness": {"metallicFactor": 1.0, "roughnessFactor": 0.30}},
            {"name": "M_Console_Steel", "extras": {"finish": {"class": "paint", "corrosion": True, "made_of": "powder_coat", "under": "steel", "wear": {"edges": 0.4, "chips": 0.15, "crevices": 0.4}}}, "pbrMetallicRoughness": {"metallicFactor": 0.02, "roughnessFactor": 0.45}},
            {"name": "M_Raw_Steel", "extras": {"finish": {"class": "ferrous", "corrosion": True, "made_of": "steel", "wear": {"crevices": 0.6, "dirt": 0.15, "rust": 0.08}}}, "pbrMetallicRoughness": {"metallicFactor": 0.9, "roughnessFactor": 0.5}},
        ]
        fin = bake.finishes(mats, {}, 0.5)
        self.assertEqual(fin["M_Screw_BlackOxide"]["wear"].get("rust", 0.0), 0.0)
        self.assertEqual(fin["M_NIND_BrightSteel"]["wear"].get("rust", 0.0), 0.0)
        self.assertEqual(fin["M_Console_Steel"]["wear"].get("rust", 0.0), 0.0)
        self.assertEqual(fin["M_Console_Steel"]["wear"].get("stain", 0.0), 0.0)
        self.assertGreater(fin["M_Raw_Steel"]["wear"].get("rust", 0.0), 0.0)
        # Foliage/mineral recipes without explicit `dirt` must not trigger wear.py masks
        fol = [
            {"name": "M_Needles", "extras": {"finish": {"class": "foliage", "corrosion": False, "made_of": "needle_evergreen", "wear": {"crevices": 0.24, "dust": 0.1}}}, "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.65}},
            {"name": "M_Bark", "extras": {"finish": {"class": "foliage", "corrosion": False, "made_of": "bark_fissured", "wear": {"crevices": 0.8, "dirt": 0.32, "dust": 0.1}}}, "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.9}},
        ]
        ffin = bake.finishes(fol, {}, 0.5)
        self.assertEqual(ffin["M_Needles"]["wear"].get("dirt", 0.0), 0.0)
        self.assertGreater(ffin["M_Bark"]["wear"].get("dirt", 0.0), 0.0)
        # Verify atomic report overwrite never leaves trailing bytes from a larger prior file
        rp = d / "bake.json"
        rp.write_text("{" + "x" * 4000 + "}", encoding="utf-8")
        bake._emit_report({"ok": True, "size": 2048}, str(rp))
        parsed = bake.json.loads(rp.read_text(encoding="utf-8"))
        self.assertEqual(parsed, {"ok": True, "size": 2048})

    def test_t4_passivated_high_rust_empty_wear_scaling_and_t6_early_exit(self):
        mats = [
            {"name": "M_Screw_BlackOxide", "extras": {"finish": {"class": "ferrous", "corrosion": True, "made_of": "steel", "wear": {"rust": 0.65, "dirt": 0.2}}}, "pbrMetallicRoughness": {"metallicFactor": 0.85, "roughnessFactor": 0.32}},
            {"name": "M_Screw_ForcedRust", "extras": {"finish": {"class": "ferrous", "corrosion": True, "made_of": "steel", "wear": {"rust": 0.65}}}, "pbrMetallicRoughness": {"metallicFactor": 0.85, "roughnessFactor": 0.32}},
            {"name": "M_Unclassified_Raw", "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.5}},
        ]
        # Force explicit scene corrosion: True on M_Screw_ForcedRust via scene_mats
        fin = bake.finishes(mats, {"Screw_ForcedRust": {"finish": {"class": "ferrous", "corrosion": True, "made_of": "steel", "wear": {"rust": 0.65}}}}, 0.4)
        self.assertEqual(fin["M_Screw_BlackOxide"]["wear"].get("rust", 0.0), 0.0)
        self.assertGreater(fin["M_Screw_ForcedRust"]["wear"].get("rust", 0.0), 0.0)
        # Empty wear dict on unclassified / bare-steel material must scale by requested `worn` (0.4), never force 1.0
        mats_empty = [
            {"name": "M_Unclassified_Raw", "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.5}},
            {"name": "M_Unclassified_Steel", "extras": {"finish": {"class": "ferrous", "corrosion": True, "made_of": "steel"}}, "pbrMetallicRoughness": {"metallicFactor": 1.0, "roughnessFactor": 0.4}},
        ]
        fin_empty = bake.finishes(mats_empty, {}, 0.4)
        self.assertEqual(fin_empty["M_Unclassified_Raw"]["wear"]["dirt"], 0.4)
        self.assertEqual(fin_empty["M_Unclassified_Steel"]["wear"]["rust"], 0.4)
        self.assertEqual(fin_empty["M_Unclassified_Steel"]["wear"]["dirt"], 0.4)
        self.assertEqual(fin["M_Unclassified_Raw"]["wear"]["dirt"], 0.4)
        # T6: empty only_kinds must short-circuit before Shape() even on a missing GLB path
        out = wear.masks("nonexistent_model_should_not_be_opened.glb", Path(self.dir.name), size=64, worn=0.5, only_kinds={"M_Optic": set()})
        self.assertEqual(out, {k: {} for k in wear.KINDS})

    def test_find_gen3d_bin_and_blender_check_flag(self):
        import os
        from unittest import mock
        d = Path(self.dir.name)
        fake_bin = d / "fake_gen3d.exe"
        fake_bin.write_bytes(b"")
        with mock.patch.dict(os.environ, {"GEN3D_BIN": str(fake_bin)}, clear=False):
            self.assertEqual(bake._find_gen3d_bin(), str(fake_bin))
        with mock.patch.dict(os.environ, {"GEN3D_BIN": str(d / "does_not_exist.exe")}, clear=False):
            with mock.patch.object(Path, "is_file", return_value=False):
                with mock.patch.object(bake.shutil, "which", return_value=None):
                    self.assertIsNone(bake._find_gen3d_bin())
        # Verify --blender-check CLI flag is accepted by bake.py argument parser.
        src = (Path(__file__).resolve().parent / "bake.py").read_text(encoding="utf-8")
        self.assertIn('"--blender-check"', src)
        self.assertIn('"--uv-packed"', src)
        self.assertIn('"--no-cache"', src)
        self.assertIn('"--no-hardware-uv-reuse"', src)
        self.assertIn('"--no-micro-detail"', src)

    def test_stage_cache_hit_invalidation_and_no_cache(self):
        import json, os
        from types import SimpleNamespace
        from unittest import mock

        d = Path(self.dir.name) / "cache_test"
        d.mkdir(parents=True, exist_ok=True)
        cache_dir = d / "cache"
        in_glb = multi_model(d / "in.glb", [({"name": "M_Paint"}, [box((0, 0, 0), (.4, .4, .4), n=1)])])
        scene_file = d / "scene.json"
        scene_file.write_text(json.dumps({"worn": 0.5}), encoding="utf-8")
        out1, out2, out3 = d / "out1.glb", d / "out2.glb", d / "out3.glb"
        rep1, rep2, rep3 = d / "r1.json", d / "r2.json", d / "r3.json"

        calls = {"uv": 0, "tc": 0, "proof": 0}

        def fake_subproc(cmd, *a, **kw):
            s = " ".join(str(x) for x in cmd)
            if "uv_pack.py" in s:
                calls["uv"] += 1
                dst = Path(cmd[3])
                dst.write_bytes(Path(cmd[2]).read_bytes())
                return SimpleNamespace(returncode=0, stdout=json.dumps({"out": str(dst), "packing": "fast"}) + "\n", stderr="")
            if "uv_report.py" in s:
                return SimpleNamespace(returncode=0, stdout=json.dumps({"M_Paint": {"pass": True}}), stderr="")
            if "--uv-packed" in s:
                calls["proof"] += 1
                return SimpleNamespace(returncode=0, stdout=json.dumps({"proof": {"self_intersections": {}, "uvs": {}}}), stderr="")
            return SimpleNamespace(returncode=0, stdout="", stderr="")

        def fake_tc_bake(uv_path, fin, tc_dir, size, base_dir=None):
            calls["tc"] += 1
            tc_dir = Path(tc_dir)
            tc_dir.mkdir(parents=True, exist_ok=True)
            tglb = tc_dir / "textured.glb"
            tglb.write_bytes(Path(uv_path).read_bytes())
            return {"ok": True, "textured_glb": str(tglb), "texture_sets": 1, "stalls": 0, "worn": {}, "seconds": {"tc": 0.1}, "project": "test"}

        def run_once(out_p, rep_p, worn=0.5, no_cache=False):
            args = SimpleNamespace(
                scene=str(scene_file), glb=str(in_glb), out=str(out_p), size=1024,
                keep=str(d / "work"), worn=worn, exact_uv=False, full_check=True,
                blender_check=False, no_cache=no_cache, no_hardware_uv_reuse=True,
                no_micro_detail=True, report=str(rep_p),
            )
            with mock.patch.dict(os.environ, {"GEN3D_BAKE_CACHE": str(cache_dir)}, clear=False):
                with mock.patch.object(bake.subprocess, "run", side_effect=fake_subproc):
                    with mock.patch.object(bake.tc, "bake", side_effect=fake_tc_bake):
                        with mock.patch.object(bake, "_find_gen3d_bin", return_value=str(in_glb)):
                            rc = bake._run_bake(args)
            self.assertEqual(rc, 0)
            return json.loads(rep_p.read_text(encoding="utf-8"))

        # Run 1: miss -> populates cache.
        r1 = run_once(out1, rep1)
        self.assertEqual((r1["cache"]["uv"], r1["cache"]["proof"], r1["cache"]["bake"]), ("miss", "miss", "miss"))
        self.assertEqual(calls, {"uv": 1, "tc": 1, "proof": 1})

        # Run 2: exact repeat -> full cache hit, byte-identical output.
        r2 = run_once(out2, rep2)
        self.assertEqual((r2["cache"]["uv"], r2["cache"]["proof"], r2["cache"]["bake"]), ("hit", "hit", "hit"))
        self.assertEqual(calls, {"uv": 1, "tc": 1, "proof": 1})
        self.assertEqual(out1.read_bytes(), out2.read_bytes())

        # Run 3: changing --worn invalidates bake stage only (uv + proof remain hit).
        r3 = run_once(out3, rep3, worn=0.9)
        self.assertEqual((r3["cache"]["uv"], r3["cache"]["proof"], r3["cache"]["bake"]), ("hit", "hit", "miss"))
        self.assertEqual(calls, {"uv": 1, "tc": 2, "proof": 1})

        # Run 4: changing 1 byte in a hashed script invalidates cache.
        orig_sha = bake._sha256_files
        def bump_script_sha(paths, params=None):
            return orig_sha(paths, {**(params or {}), "_script_bump": 1})
        with mock.patch.object(bake, "_sha256_files", side_effect=bump_script_sha):
            r4 = run_once(d / "out4.glb", d / "r4.json", worn=0.9)
        self.assertEqual((r4["cache"]["uv"], r4["cache"]["proof"], r4["cache"]["bake"]), ("miss", "miss", "miss"))

        # Run 5: --no-cache bypasses cache completely.
        r5 = run_once(d / "out5.glb", d / "r5.json", worn=0.9, no_cache=True)
        self.assertEqual((r5["cache"]["uv"], r5["cache"]["proof"], r5["cache"]["bake"]), ("disabled", "disabled", "disabled"))

    def test_hardware_uv_dedup_clones_bolts_keeps_wheels_unique(self):
        import uv_dedup
        d = Path(self.dir.name) / "dedup_test"
        d.mkdir(parents=True, exist_ok=True)

        # Build 8 translated & arbitrarily rotated lug_bolt_* parts + 4 identical wheel_tire_* parts (>250 mm / non-hardware).
        def rot_piece(piece, ang_rad, offset):
            c, s = np.cos(ang_rad), np.sin(ang_rad)
            R = np.array([[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]])
            T, N = piece
            return T @ R.T + np.asarray(offset), N @ R.T

        bolt_base = tube(0.012, 0.025, seg=6, at=(0, 0, 0), axis=1, rows=1)
        tire_base = tube(0.32, 0.24, seg=12, at=(0, 0, 0), axis=2, rows=1)
        mats, meshes, nodes, views, accs, bin_data = [{"name": "M_Bolt"}, {"name": "M_Tire"}], [], [], [], [], bytearray()

        def add_part(name, mi, piece):
            T, N = piece[0].astype(np.float32), piece[1].astype(np.float32)
            n = len(T)
            U = np.zeros((n, 3, 2), dtype=np.float32)
            for ti in range(n):
                U[ti] = [[0.0, 0.0], [0.5, 0.0], [0.0, 0.5]]
            a0 = len(accs)
            for arr, typ in ((T, "VEC3"), (N, "VEC3"), (U, "VEC2")):
                flat = arr.reshape(n * 3, -1)
                views.append({"buffer": 0, "byteOffset": len(bin_data), "byteLength": flat.nbytes})
                accs.append({"bufferView": len(views) - 1, "componentType": 5126, "count": n * 3, "type": typ,
                             "min": flat.min(0).tolist(), "max": flat.max(0).tolist()})
                bin_data.extend(flat.tobytes())
            idx = array.array("I", range(n * 3)).tobytes()
            views.append({"buffer": 0, "byteOffset": len(bin_data), "byteLength": len(idx)})
            accs.append({"bufferView": len(views) - 1, "componentType": 5125, "count": n * 3, "type": "SCALAR"})
            bin_data.extend(idx)
            meshes.append({"name": name, "primitives": [{"attributes": {"POSITION": a0, "NORMAL": a0 + 1, "TEXCOORD_0": a0 + 2}, "indices": a0 + 3, "material": mi}]})
            nodes.append({"name": name, "mesh": len(meshes) - 1})

        for i in range(8):
            add_part(f"lug_bolt_{i}", 0, rot_piece(bolt_base, i * 0.73, (0.2 * i, 0.0, 0.0)))
        for i in range(4):
            add_part(f"wheel_tire_{i}", 1, rot_piece(tire_base, 0.0, (1.5 * i, 0.0, 1.0)))

        src = d / "src.glb"
        pack_in = d / "pack_in.glb"
        out = d / "out.glb"
        glb.write(src, {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": list(range(len(nodes)))}],
                        "nodes": nodes, "materials": mats, "buffers": [{"byteLength": len(bin_data)}],
                        "bufferViews": views, "accessors": accs, "meshes": meshes}, bytes(bin_data))

        plan = uv_dedup.prepare_pack_glb(str(src), str(pack_in), glb)
        self.assertTrue(plan["dedup_active"])
        self.assertEqual(plan["stats"]["groups"], 1)
        self.assertEqual(plan["stats"]["cloned_parts"], 7)
        # Ensure all 4 wheel_tire_* stay unique (none in clones).
        clone_names = {c["clone_name"] for c in plan["clones"].values()}
        for i in range(4):
            self.assertNotIn(f"wheel_tire_{i}", clone_names)

        # Simulate tc_glb returning packed UVs only for kept nodes (1 bolt + 4 tires).
        missing = bake.retarget(str(src), str(pack_in), str(out), 1024, dedup_plan=plan)
        self.assertEqual(missing, 0)
        j_out, _ = glb.read(out)
        self.assertIn("shared_uv_groups", j_out["asset"]["extras"])
        self.assertEqual(len(j_out["meshes"]), 12)

    def test_micro_detail_periodic_tiles_and_nyquist_elimination(self):
        import io, micro_detail
        from PIL import Image

        # All 6 core periodic patterns produce valid tiles whose wrap seams match interior variance.
        for pat in ("weave", "brushed", "noise", "woodGrain", "cells", "stripes"):
            h = micro_detail.heightfield(pat, tile_px=128, cycles=8)
            self.assertEqual(h.shape, (128, 128))
            seam_x = float(np.abs(h[:, 0] - h[:, -1]).mean())
            step_x = float(np.abs(np.diff(h, axis=1)).mean())
            self.assertLess(seam_x, max(step_x * 2.5, 0.15), pat)
            n_png, r_png = micro_detail.normal_and_roughness_pngs(pat, tile_px=128, cycles=8)
            self.assertEqual(Image.open(io.BytesIO(n_png)).size, (128, 128))
            self.assertEqual(Image.open(io.BytesIO(r_png)).size, (128, 128))

        fin = {
            "M_Canvas": {"class": "textile", "bump": {"pattern": "weave", "mm": 4.0, "amount": 0.4}},
            "M_Steel": {"class": "nonferrous", "bump": {"pattern": "brushed", "mm": 12.0, "amount": 0.1}},
        }
        per_mm = {"M_Canvas": 0.2 / 2048.0, "M_Steel": 0.2 / 2048.0}
        plan = micro_detail.plan_micro_detail(fin, per_mm, 2048)
        self.assertIn("M_Canvas", plan)
        diag_before = bake.feature_diagnostics(fin, per_mm, 2048)
        self.assertIn("M_Canvas", diag_before["too_coarse"])
        diag_after = bake.feature_diagnostics(fin, per_mm, 2048, micro_plan=plan)
        self.assertEqual(diag_after["too_coarse"], {})
        self.assertEqual(diag_after["unresolved_undersampling"], {})

        # Inject into GLB and verify TEXCOORD_1 + KHR_texture_transform + extras.micro_detail.
        d = Path(self.dir.name) / "md_test"
        d.mkdir(parents=True, exist_ok=True)
        gpath = multi_model(d / "canvas.glb", [({"name": "M_Canvas"}, [box((0, 0, 0), (1.0, 1.0, 0.2), n=1)])])
        upgraded = micro_detail.inject_micro_detail(str(gpath), plan, glb)
        self.assertEqual(upgraded, 1)
        jm, _ = glb.read(gpath)
        self.assertIn("TEXCOORD_1", jm["meshes"][0]["primitives"][0]["attributes"])
        self.assertIn("KHR_texture_transform", jm["extensionsUsed"])
        md = jm["materials"][0]["extras"]["micro_detail"]
        self.assertEqual(md["texCoord"], 1)
        self.assertEqual(md["pattern"], "weave")
        self.assertIn("normalTexture", md)
        self.assertIn("roughnessTexture", md)

    def test_issue44_material_overhaul_checks(self):
        import io, micro_detail
        from PIL import Image

        # 1. Dark cast_iron keeps authored charcoal albedo (never replaced with bright pale #a4a6a8 polish or base: cast_iron).
        orig_layer_steps = bake.tc.layer_steps
        try:
            ci_mat = {"name": "M_Cast", "extras": {"finish": {"class": "ferrous", "corrosion": True, "made_of": "cast_iron", "wear": {"crevices": 0.65, "dirt": 0.18, "rust": 0.08}}}, "pbrMetallicRoughness": {"baseColorFactor": [0.10, 0.105, 0.11, 1.0], "metallicFactor": 0.72, "roughnessFactor": 0.58}}
            fin = bake.finishes([ci_mat], {}, 0.5)
            self.assertIsNone(fin["M_Cast"].get("base"), "cast_iron must not set built-in base override")
            steps = bake.grained(500.0)(fin["M_Cast"], Path("."), Path("."), {"polish": "p.png", "rust": "r.png", "dirt": "d.png"})
            polish_fills = [p for cid, p in steps if cid == "layer.add.fill" and p.get("name") == "polish"]
            self.assertEqual(len(polish_fills), 1)
            self.assertIsInstance(polish_fills[0]["color"], list)
            self.assertLess(max(polish_fills[0]["color"]), 0.25, f"dark cast_iron polish bleached: {polish_fills[0]['color']}")
            rust_blends = [p for i, (cid, p) in enumerate(steps) if cid == "layer.blend" and any(steps[j][0] == "layer.add.fill" and steps[j][1].get("name") == "rust" for j in range(i - 1, max(-1, i - 4), -1))]
            self.assertTrue(len(rust_blends) >= 1 and all(p["opacity"] <= 0.45 for p in rust_blends if p["opacity"] > 0), rust_blends)

            # 2. Vertical pole woodGrain gets longitudinal lay rotation (no horizontal zebra stripes).
            d = Path(self.dir.name) / "pole_lay"
            d.mkdir(parents=True, exist_ok=True)
            pole = multi_model(d / "pole.glb", [({"name": "M_Pole"}, [tube(0.10, 2.0, seg=12, axis=1, rows=2)])])
            axes = bake.material_lay_axes(str(pole))
            self.assertEqual(axes["M_Pole"]["axis"], 1)
            self.assertTrue(axes["M_Pole"]["cylindrical"])
            lay = bake._auto_lay({"pattern": "woodGrain", "mm": 65}, axes["M_Pole"], 1000.0)
            self.assertEqual(lay.get("rotation"), 90)
            self.assertEqual(lay.get("projection"), "cylindrical")
            self.assertEqual(lay.get("axis"), 1)
            # 2b. Horizontal elongated timber beam (axis=2) also gets longitudinal cylindrical woodGrain.
            beam = multi_model(d / "beam.glb", [({"name": "M_Beam"}, [tube(0.06, 1.2, seg=8, axis=2, rows=2)])])
            baxes = bake.material_lay_axes(str(beam))
            self.assertEqual(baxes["M_Beam"]["axis"], 2)
            blay = bake._auto_lay({"pattern": "woodGrain", "mm": 48}, baxes["M_Beam"], 1000.0)
            self.assertEqual(blay.get("projection"), "cylindrical")
            self.assertEqual(blay.get("axis"), 2)
            self.assertEqual(blay.get("rotation"), 90)
        finally:
            bake.tc.layer_steps = orig_layer_steps

        # 3. Hero finishes ALWAYS receive micro_detail even on compact 200mm plates where macro Nyquist is already met.
        compact_fin = {
            "M_Plate_Galv": {"made_of": "galvanized", "class": "nonferrous", "corrosion": False, "bump": {"pattern": "cells", "mm": 12.0}},
            "M_Plate_Anodized": {"made_of": "anodized_aluminum", "class": "anodized", "corrosion": False, "bump": {"pattern": "noise", "mm": 0.6}},
            "M_Plate_CastIron": {"made_of": "cast_iron", "class": "ferrous", "corrosion": True, "bump": {"pattern": "noise", "mm": 1.6}},
            "M_Gasket": {"made_of": "rubber", "class": "rubber", "corrosion": False, "bump": {"pattern": "noise", "mm": 0.9}},
            "M_Nameplate": {"made_of": "brass", "class": "nonferrous", "corrosion": False, "bump": {"pattern": "brushed", "mm": 24.0}},
        }
        compact_per_mm = {k: 6.0 / 2048.0 for k in compact_fin}
        hplan = micro_detail.plan_micro_detail(compact_fin, compact_per_mm, 2048)
        for k in compact_fin:
            self.assertIn(k, hplan, f"hero finish {k} skipped on compact plate")
        self.assertEqual(hplan["M_Plate_Galv"]["pattern"], "spangle")
        self.assertEqual(hplan["M_Plate_CastIron"]["pattern"], "cast_iron")
        self.assertEqual(hplan["M_Plate_Anodized"]["pattern"], "anodized")
        self.assertEqual(hplan["M_Gasket"]["pattern"], "rubber")

        # 4. Crystalline spangle maps show distinct flat facet roughness variation (not uniform gray plastic).
        sn_png, sr_png = micro_detail.normal_and_roughness_pngs("spangle", tile_px=128, cycles=10)
        sn = np.asarray(Image.open(io.BytesIO(sn_png)).convert("RGB"), dtype=np.float32)
        sr = np.asarray(Image.open(io.BytesIO(sr_png)).convert("L"), dtype=np.float32)
        self.assertGreater(float(sr.std()), 20.0, f"spangle roughness too flat: std={sr.std():.2f}")
        self.assertGreater(float(sn[:, :, 0].std()), 2.0, f"spangle crystal normal tilt too weak: std={sn[:,:,0].std():.2f}")

        # 5. Upgraded woodGrain & brushed run longitudinally along V (dx >> dy) and wrap seamlessly.
        for pat in ("woodGrain", "brushed"):
            wh = micro_detail.heightfield(pat, tile_px=128, cycles=8)
            wdx = float(np.abs(np.diff(wh, axis=1)).mean())
            wdy = float(np.abs(np.diff(wh, axis=0)).mean())
            self.assertGreater(wdx, wdy * 3.0, f"{pat} not longitudinal along V: dx={wdx:.3f} dy={wdy:.3f}")

        # 6. Zero rust on all non-corroding finishes even under rusted_out.
        for name, made in [("M_G", "galvanized"), ("M_A", "anodized_aluminum"), ("M_GS", "ground_steel"),
                           ("M_B", "brass"), ("M_R", "rubber"), ("M_W", "wood"), ("M_C", "concrete")]:
            f = bake.finishes([{"name": name, "extras": {"finish": {"made_of": made, "corrosion": False, "wear": {"rust": 0.9, "crevices": 0.5}}}, "pbrMetallicRoughness": {"metallicFactor": 0.5, "roughnessFactor": 0.5}}], {}, 1.0)
            self.assertEqual(f[name]["wear"].get("rust", 0.0), 0.0, f"{made} leaked rust")

        # 7. AO crevices and grime stay active in marks with dark deposit colors (never 'under' silver steel),
        #    while bare-metal crevices/grime cap metallic channel blend opacity to preserve metalness.
        orig_layer_steps = bake.tc.layer_steps
        try:
            g_mat = {"name": "M_Galv", "extras": {"finish": {"class": "nonferrous", "corrosion": False, "made_of": "galvanized", "bump": {"pattern": "cells", "mm": 16, "amount": 0.14}, "vary": [{"pattern": "cells", "mm": 18, "shade": 1.13, "amount": 0.42}], "wear": {"crevices": 0.58, "grime": 0.25}}}, "pbrMetallicRoughness": {"baseColorFactor": [0.48, 0.50, 0.52, 1.0], "metallicFactor": 0.90, "roughnessFactor": 0.40}}
            ci_mat2 = {"name": "M_CI", "extras": {"finish": {"class": "ferrous", "corrosion": True, "made_of": "cast_iron", "bump": {"pattern": "noise", "mm": 2.2, "amount": 0.55}, "wear": {"crevices": 0.75, "grime": 0.32}}}, "pbrMetallicRoughness": {"baseColorFactor": [0.10, 0.105, 0.11, 1.0], "metallicFactor": 0.72, "roughnessFactor": 0.58}}
            fm = bake.finishes([g_mat, ci_mat2], {}, 0.5)
            self.assertIn("crevices", fm["M_Galv"]["marks"])
            self.assertIn("grime", fm["M_Galv"]["marks"])
            g_steps = bake.grained(500.0)(fm["M_Galv"], Path("."), Path("."), {})
            ci_steps = bake.grained(500.0)(fm["M_CI"], Path("."), Path("."), {})
            # Galvanized maps 'cells' -> 'Voronoi'; cast_iron maps 'noise' height bump -> 'Pores'.
            self.assertTrue(any(cid == "layer.fill.set" and p.get("procedural") == "Voronoi" for cid, p in g_steps), g_steps)
            self.assertTrue(any(cid == "layer.fill.set" and p.get("channel") == "height" and p.get("procedural") == "Pores" for cid, p in ci_steps), ci_steps)
            crev_fills = [p for cid, p in g_steps if cid == "layer.add.fill" and p.get("name") == "crevices"]
            self.assertEqual(len(crev_fills), 1)
            self.assertEqual(crev_fills[0]["color"], "#221b14")
            self.assertEqual(crev_fills[0]["metallic"], 0.0)
            met_caps = [p for cid, p in g_steps if cid == "layer.blending.set" and "metallic" in p.get("channels", {})]
            self.assertTrue(len(met_caps) >= 2 and all(p["channels"]["metallic"]["opacity"] <= 0.25 for p in met_caps))
        finally:
            bake.tc.layer_steps = orig_layer_steps

        # 8. Multi-primitive timber (horizontal beam + 45 deg diagonal brace) flags multi_angle and uses triplanar,
        #    and micro_detail._prim_axis_info aligns TEXCOORD_1 along the 45 deg brace's SVD axis.
        d2 = Path(self.dir.name) / "multi_timber"
        d2.mkdir(parents=True, exist_ok=True)
        horiz = box((-0.04, 0.0, 0.0), (0.04, 0.08, 0.90), n=1)
        brace_raw = box((-0.035, -0.035, 0.0), (0.035, 0.035, 0.55), n=1)
        c45, s45 = np.cos(np.pi / 4.0), np.sin(np.pi / 4.0)
        R45 = np.array([[1.0, 0.0, 0.0], [0.0, c45, -s45], [0.0, s45, c45]])
        diag = (brace_raw[0] @ R45.T + np.array([0.0, -0.20, 0.10]), brace_raw[1] @ R45.T)
        mt_glb = multi_model(d2 / "arm.glb", [({"name": "M_Arm_Timber"}, [horiz]), ({"name": "M_Arm_Timber"}, [diag])])
        # Put both nodes under same material name explicitly
        taxes = bake.material_lay_axes(str(mt_glb))
        self.assertTrue(taxes["M_Arm_Timber"]["multi_angle"])
        self.assertFalse(taxes["M_Arm_Timber"]["cylindrical"])
        tlay = bake._auto_lay({"pattern": "woodGrain", "mm": 42}, taxes["M_Arm_Timber"], 800.0)
        self.assertEqual(tlay.get("projection"), "triplanar")
        diag_pts = diag[0].reshape(-1, 3)
        _, _, d_ctr, _, d_svd = micro_detail._prim_axis_info([tuple(p) for p in diag_pts])
        self.assertIsNotNone(d_svd, "45 deg diagonal brace should produce SVD frame")
        self.assertGreater(abs(np.dot(d_svd[0], np.array([0.0, -s45, c45]))), 0.98)
        # Verify TEXCOORD_1 V follows diagonal brace axis cleanly (not world Y/Z).
        b_tri = (tuple(diag[0][0][0]), tuple(diag[0][0][1]), tuple(diag[0][0][2]))
        b_uvs, axis_id = micro_detail._metric_box_uv(b_tri, center=d_ctr, svd_frame=d_svd)
        self.assertGreaterEqual(axis_id, 20)
        self.assertEqual(len(b_uvs), 3)

    def test_wear_max_size_upsample_preserves_dimensions_and_shares(self):
        import os
        from PIL import Image
        d = Path(self.dir.name) / "max_size_test"
        d_full = d / "full"
        d_half = d / "half"
        d_full.mkdir(parents=True, exist_ok=True)
        d_half.mkdir(parents=True, exist_ok=True)
        gpath = multi_model(d / "box.glb", [({"name": "M_Paint"}, [box((0, 0, 0), (0.6, 0.4, 0.3), n=1)])])
        prev = os.environ.get("GEN3D_WEAR_MAX_SIZE")
        try:
            os.environ["GEN3D_WEAR_MAX_SIZE"] = "0"
            full = wear.masks(gpath, d_full, size=512, worn=0.5, only_kinds={"M_Paint": {"dirt", "bare"}})
            os.environ["GEN3D_WEAR_MAX_SIZE"] = "256"
            half = wear.masks(gpath, d_half, size=512, worn=0.5, only_kinds={"M_Paint": {"dirt", "bare"}})
        finally:
            if prev is None:
                os.environ.pop("GEN3D_WEAR_MAX_SIZE", None)
            else:
                os.environ["GEN3D_WEAR_MAX_SIZE"] = prev
        for k in ("dirt", "bare"):
            fp, fshare = full[k]["M_Paint"]
            hp, hshare = half[k]["M_Paint"]
            self.assertEqual(Image.open(fp).size, (512, 512))
            self.assertEqual(Image.open(hp).size, (512, 512))
            self.assertAlmostEqual(fshare, hshare, delta=0.04, msg=f"{k}: full={fshare:.4f} half={hshare:.4f}")

    def test_stone_base_recipe_emits_strata_ao_and_curvature(self):
        orig_layer_steps = bake.tc.layer_steps
        try:
            bake.tc.layer_steps = lambda f, bd, w, s=None: [("layer.add.fill", {"name": "base"})]
            s_mat = {
                "name": "M_Rock_Main",
                "extras": {
                    "finish": {
                        "class": "stone",
                        "made_of": "sandstone",
                        "corrosion": False,
                        "bump": {"pattern": "grunge", "mm": 46.0, "amount": 0.56},
                        "wear": {"crevices": 0.70, "dirt": 0.28, "dust": 0.26},
                    }
                },
                "pbrMetallicRoughness": {"baseColorFactor": [0.24, 0.115, 0.055, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.84},
            }
            fm = bake.finishes([s_mat], {}, 0.5)
            steps = bake.grained(1800.0)(fm["M_Rock_Main"], Path("."), Path("."), {})
            color_fills = [p for cid, p in steps if cid == "layer.fill.set" and p.get("channel") == "baseColor" and "colors" in p]
            self.assertGreaterEqual(len(color_fills), 2, f"expected mineral + strata color gradients: {steps}")
            # Horizontal strata bands compress Y in glTF Y-up space
            self.assertTrue(any(cid == "layer.fill.projection" and p.get("projectorScale") == [0.22, 2.8, 0.22] for cid, p in steps))
            gens = {p.get("generator") for cid, p in steps if cid == "_mask" for ecid, p in p if ecid == "effect.add.generator"}
            self.assertIn("ambientOcclusion", gens)
            self.assertIn("curvature", gens)
            self.assertIn("direction", gens)
            self.assertIn("3dLinearGradient", gens)
            # Zero striped corduroy height bump
            self.assertFalse(any(cid == "layer.fill.set" and p.get("procedural") == "stripes" for cid, p in steps))
        finally:
            bake.tc.layer_steps = orig_layer_steps

    def test_solid_wood_3d_rings_endgrain_and_albedo_span(self):
        import solid_wood
        from PIL import Image

        d = Path(self.dir.name) / "solid_wood_test"
        d.mkdir(parents=True, exist_ok=True)
        # Piece 1: axis-aligned beam along Y (0.12 x 0.90 x 0.16) with exposed end-grain caps at Y=0 / Y=0.90.
        beam = box((-0.06, 0.0, -0.08), (0.06, 0.90, 0.08), n=1)
        # Piece 2: 35-deg angled hound beam along XY plane.
        raw_h = box((-0.045, 0.0, -0.055), (0.045, 0.72, 0.055), n=1)
        ang = np.radians(35.0)
        ca, sa = np.cos(ang), np.sin(ang)
        R = np.array([[ca, -sa, 0.0], [sa, ca, 0.0], [0.0, 0.0, 1.0]])
        hound = (raw_h[0] @ R.T + np.array([0.35, 0.10, 0.0]), raw_h[1] @ R.T)
        # Piece 3: truly vertex-welded V-shaped A-tongue straddling X = 0 (shares exact vertices at apex).
        v_ang = np.radians(22.0)
        vc, vs = np.cos(v_ang), np.sin(v_ang)
        v_raw = box((-0.035, 0.0, -0.045), (0.035, 0.80, 0.045), n=1)
        R_vl = np.array([[vc, -vs, 0.0], [vs, vc, 0.0], [0.0, 0.0, 1.0]])
        R_vr = np.array([[vc, vs, 0.0], [-vs, vc, 0.0], [0.0, 0.0, 1.0]])
        # Shift each leg so its inner tip vertex sits exactly at (0, -0.25, ±0.045) -> connected_components merges both legs!
        v_right = (v_raw[0] @ R_vl.T + np.array([0.80 * vs, -0.25 - 0.80 * vc, 0.0]), v_raw[1] @ R_vl.T)
        v_left = (v_raw[0] @ R_vr.T + np.array([-0.80 * vs, -0.25 - 0.80 * vc, 0.0]), v_raw[1] @ R_vr.T)
        # Bridge exact top/bottom corner vertices across X=0 with 2 weld triangles sharing corners of both legs.
        p_r_tip = v_right[0].reshape(-1, 3)
        p_l_tip = v_left[0].reshape(-1, 3)
        rp0 = p_r_tip[np.argmin(np.abs(p_r_tip[:, 0]) - p_r_tip[:, 1])]
        lp0 = p_l_tip[np.argmin(np.abs(p_l_tip[:, 0]) - p_l_tip[:, 1])]
        apex = np.array([0.0, max(rp0[1], lp0[1]) + 0.02, rp0[2]])
        bridge_p = np.array([[rp0, lp0, apex]], dtype=np.float64)
        bridge_n = np.array([[[0.0, 0.0, 1.0]] * 3], dtype=np.float64)
        v_merged = (
            np.concatenate([v_right[0], v_left[0], bridge_p], axis=0),
            np.concatenate([v_right[1], v_left[1], bridge_n], axis=0),
        )
        gpath = multi_model(d / "timber.glb", [({"name": "M_Timber"}, [beam, hound, v_merged])])
        fin = {"M_Timber": {"class": "wood", "made_of": "wood", "color": [0.16, 0.095, 0.045], "roughness": 0.72}}
        out_m = solid_wood.generate_maps(str(gpath), fin, d / "maps", size=512, seed=7)
        self.assertIn("M_Timber", out_m)
        bc = np.asarray(Image.open(out_m["M_Timber"]["baseColor"]).convert("RGB"), dtype=np.float32)
        lum = 0.2126 * bc[:, :, 0] + 0.7152 * bc[:, :, 1] + 0.0722 * bc[:, :, 2]
        # Only sample active UV texels on beam/hound/split-V-leg faces
        pieces = solid_wood._read_wood_materials(str(gpath), {"M_Timber"})["M_Timber"]
        self.assertEqual(len(pieces), 4, f"expected V-tongue to split into 2 legs (4 total), got {len(pieces)}")
        # Find the two split V-leg pieces by their Y < -0.1 center
        v_axes = []
        for Pt_p, _, _ in pieces:
            pts_p = Pt_p.reshape(-1, 3)
            if float(pts_p[:, 1].mean()) < -0.1:
                _, _, vt_p = np.linalg.svd(pts_p - pts_p.mean(0), full_matrices=False)
                v_axes.append(vt_p[0])
        self.assertEqual(len(v_axes), 2, f"expected 2 split V-legs, got {len(v_axes)}")
        exp_l = np.array([vs, vc, 0.0])
        exp_r = np.array([-vs, vc, 0.0])
        self.assertTrue(
            (abs(np.dot(v_axes[0], exp_l)) > 0.95 and abs(np.dot(v_axes[1], exp_r)) > 0.95)
            or (abs(np.dot(v_axes[0], exp_r)) > 0.95 and abs(np.dot(v_axes[1], exp_l)) > 0.95),
            f"split V-legs misaligned: {v_axes}",
        )
        side_vals, end_vals = [], []
        for Pt, Nt, Ut in pieces:
            at, _, n = solid_wood.scrape.texels(Pt, Nt, Ut, 512)
            # Determine piece long axis via SVD
            pts = Pt.reshape(-1, 3)
            _, _, vt = np.linalg.svd(pts - pts.mean(0), full_matrices=False)
            ul = vt[0]
            ed = np.abs(n @ ul)
            l_at = lum.reshape(-1)[at]
            end_vals.append(l_at[ed > 0.85])
            side_vals.append(l_at[ed < 0.2])
        all_v = np.concatenate(side_vals + end_vals)
        span = float(np.percentile(all_v, 95) - np.percentile(all_v, 5))
        self.assertGreaterEqual(span, 60.0, f"wood albedo p5-p95 span too flat: {span:.1f}")
        end_all = np.concatenate(end_vals)
        side_all = np.concatenate(side_vals)
        self.assertGreater(float(end_all.std()), 12.0, f"end-grain rings too flat: std={end_all.std():.1f}")
        self.assertLess(float(end_all.mean()), float(side_all.mean()), "end-grain should render darker than side grain")


if __name__ == "__main__":
    unittest.main()
