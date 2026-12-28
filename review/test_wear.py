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


if __name__ == "__main__":
    unittest.main()
