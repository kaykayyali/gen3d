"""parts.py <model.glb> [n]: triangles per part name (digits folded), biggest first."""
import json, struct, sys, re, collections
b = open(sys.argv[1], 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; j = json.loads(b[20:20 + n])
acc = j['accessors']; tot = collections.Counter(); cnt = collections.Counter()
for node in j['nodes']:
    if 'mesh' not in node: continue
    me = j['meshes'][node['mesh']]; name = re.sub(r'[-\d.]+', '#', node.get('name') or me.get('name') or '?')
    for p in me['primitives']:
        t = acc[p['indices']]['count'] // 3 if 'indices' in p else acc[p['attributes']['POSITION']]['count'] // 3
        tot[name] += t; cnt[name] += 1
print('total', sum(tot.values()), 'parts', sum(cnt.values()))
for k, v in tot.most_common(int(sys.argv[2]) if len(sys.argv) > 2 else 25): print(f'{v:7d} {cnt[k]:4d} x {v // cnt[k]:5d}  {k}')
