#!/usr/bin/env python3
"""uv_scale.py <model.glb>...: how long is one UV unit on the surface? For every triangle edge the world length (metres in
the glb) over the UV length; prints the median and the spread per file. 1.00 m means UVMap 1 = 100 cm."""
import json, struct, sys, math
def read(path):
    b = open(path, 'rb').read(); n = struct.unpack_from('<I', b, 12)[0]; js = json.loads(b[20:20 + n]); bn = b[20 + n + 8:]
    def acc(i):
        a = js['accessors'][i]; v = js['bufferViews'][a['bufferView']]; o = v.get('byteOffset', 0) + a.get('byteOffset', 0)
        k = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3}[a['type']]; f = {5126: 'f', 5125: 'I', 5123: 'H', 5121: 'B'}[a['componentType']]; st = v.get('byteStride', 0) or struct.calcsize(f) * k
        return [struct.unpack_from('<' + f * k, bn, o + j * st) for j in range(a['count'])]
    out = []
    for m in js['meshes']:
        for p in m['primitives']:
            if 'TEXCOORD_0' not in p['attributes']: out.append(None); continue
            P = acc(p['attributes']['POSITION']); U = acc(p['attributes']['TEXCOORD_0']); I = [x[0] for x in acc(p['indices'])] if 'indices' in p else list(range(len(P)))
            for t in range(0, len(I), 3):
                for a, c in ((0, 1), (1, 2), (2, 0)):
                    i, j = I[t + a], I[t + c]; w = math.dist(P[i], P[j]); u = math.dist(U[i], U[j])
                    if w > 0.01: out.append(w / u if u > 1e-9 else float('inf'))
    return out
for f in sys.argv[1:]:
    r = read(f); none = sum(1 for x in r if x is None); v = sorted(x for x in r if x is not None and x != float('inf')); z = sum(1 for x in r if x == float('inf'))
    q = lambda p: v[int(p * (len(v) - 1))]
    print(f.split('/')[-1], 'edges', len(v), 'm per UV unit: p05 %.3f median %.3f p95 %.3f' % (q(.05), q(.5), q(.95)), 'edges with no UV length', z, 'primitives without UV', none)
