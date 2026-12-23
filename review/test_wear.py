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


if __name__ == "__main__":
    unittest.main()
