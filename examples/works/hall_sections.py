#!/usr/bin/env python3
"""hall_sections.py <Hall.json from wing.py --room Hall> <out_dir>: the hall's fire main, heating and trays, each split by
wall section (Back, Left, Right, Front), one spec per kind and wall for `gen3d make works_room`.
File frame, mm: Front is y = -4900, Back y = +4900 (the wing's side), Left x = -6000 (room +X), Right x = +6000.
A level leg along a wall and within 80 cm of it belongs to that wall; a riser, a drop, a short jog or a leg across the
hall goes with the leg before it; a line's first such leg goes with the wall nearest its start.
A line is cut just past the bend round a corner, so the bend stays whole on the wall it comes from. Fittings (brackets,
valves, tags, hangers, sleeves, tees) go to the piece they lie on."""
import json, sys, math, pathlib
h = json.load(open(sys.argv[1])); out = pathlib.Path(sys.argv[2]); out.mkdir(parents=True, exist_ok=True)
KIND = lambda n: 'Fire' if n.startswith('F') else 'Heat' if n.startswith('H') else 'Trays' if n.startswith('E') else None
def nearest(p): return min((4900 - p[1], 'Back'), (p[1] + 4900, 'Front'), (p[0] + 6000, 'Left'), (6000 - p[0], 'Right'))[1]
def wall(a, b):
    if abs(b[2] - a[2]) > 1 or math.dist(a, b) < 600: return None
    if abs(b[0] - a[0]) < 1 and abs(a[0]) >= 5200: return 'Left' if a[0] < 0 else 'Right'
    if abs(b[1] - a[1]) < 1 and abs(a[1]) >= 4100: return 'Back' if a[1] > 0 else 'Front'
    return None
def seg_dist(p, a, b):
    ab = [b[i] - a[i] for i in range(3)]; L2 = sum(x * x for x in ab) or 1e-9; t = max(0, min(1, sum((p[i] - a[i]) * ab[i] for i in range(3)) / L2))
    return math.dist(p, [a[i] + ab[i] * t for i in range(3)])
groups = {}
for r in h['runs']:
    k = KIND(r['name'])
    if not k: continue
    P = r['points']; cls = []
    for a, b in zip(P, P[1:]):
        w = wall(a, b); cls.append(w if w else (cls[-1] if cls else nearest(P[0])))
    if r.get('corners') == 'sharp': cls = [cls[0]] * len(cls)                      # a flanged offset piece stays whole
    d = (r.get('bend', 1.5 * r['size']) if r['kind'] != 'tray' else 250) + 60
    pieces = []; cur = [P[0]]; w = cls[0]
    for i in range(1, len(P)):
        if i < len(cls) and cls[i] != w:
            a, b = P[i], P[i + 1]; L = math.dist(a, b); c = [round(a[j] + (b[j] - a[j]) * min(d, L / 2) / L, 1) for j in range(3)]
            cur += [a, c]; pieces.append((w, cur)); cur = [c]; w = cls[i]
        else: cur.append(P[i])
    pieces.append((w, cur))
    for n, (w, pts) in enumerate(pieces):
        q = {k_: v for k_, v in r.items() if k_ not in ('points', 'start', 'end', 'brackets', 'valves', 'tags', 'hangers', 'sleeves', 'tees', 'name')}
        q['name'] = r['name'] + (f'_{w.lower()}' if len(pieces) > 1 else ''); q['points'] = pts
        if n == 0 and 'start' in r: q['start'] = r['start']
        if n == len(pieces) - 1 and 'end' in r: q['end'] = r['end']
        groups.setdefault((k, w), []).append(q)
    mine = [q for (k_, w_), qs in groups.items() for q in qs if q['name'].split('_' + w_.lower())[0] == r['name'] or q['name'] == r['name']]
    for f in ('brackets', 'valves', 'tags', 'hangers', 'sleeves', 'tees'):
        for it in r.get(f, []):
            p = it if f == 'hangers' else it[0]
            best = min(mine, key=lambda q: min(seg_dist(p, a, b) for a, b in zip(q['points'], q['points'][1:])))
            best.setdefault(f, []).append(it)
for (k, w), qs in sorted(groups.items()):
    json.dump({'runs': qs}, open(out / f'Hall_{k}_{w}.json', 'w'), indent=1); print(k, w, [q['name'] for q in qs])
