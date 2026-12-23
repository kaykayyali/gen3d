#!/usr/bin/env python3
"""count.py <model.glb>: triangles in all, and with every repeated mesh counted once (same shape moved, not turned),
then per top name. BUILD.md: 'instances count once per mesh, but give both numbers'."""
import json, struct, sys, hashlib, collections
b = open(sys.argv[1], 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; j = json.loads(b[20:20 + n]); bin_ = b[20 + n + 8:]
acc, bv = j['accessors'], j['bufferViews']
def pos(a):
    v = bv[acc[a]['bufferView']]; o = v.get('byteOffset', 0) + acc[a].get('byteOffset', 0); c = acc[a]['count']
    return struct.unpack(f'<{3 * c}f', bin_[o:o + 12 * c]), acc[a]['min']
seen = set(); allt = 0; once = 0; top = collections.Counter()
for node in j['nodes']:
    if 'mesh' not in node: continue
    for p in j['meshes'][node['mesh']]['primitives']:
        t = acc[p['indices']]['count'] // 3; f, mn = pos(p['attributes']['POSITION'])
        key = hashlib.md5(struct.pack(f'<{len(f)}i', *[round((f[i] - mn[i % 3]) * 2e4) for i in range(len(f))])).hexdigest()
        allt += t; top[node.get('name', '?').split('.')[0]] += t
        if key not in seen: seen.add(key); once += t
print(f'triangles {allt}; repeated meshes counted once {once}')
print(' '.join(f'{k} {v}' for k, v in top.most_common()))
