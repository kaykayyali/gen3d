#!/usr/bin/env python3
"""wing.py <rooms.json> <out.json> [--room <id>]: every service route of hall and wing that plant.py does not draw, as a spec for
`gen3d make works_room`. With --room Hall, Commons, Locker, Washroom, Decon or Lounge: only what lies inside that room, cut at
its walls with a plate at each cut. With --lane: only what lies in the Lane, with its frames; --shell adds stand-in walls
for a picture. In the Lane every pipe gets a gate valve and a tag (DESIGN: "each with its valve and tag"). Frame: file mm (x, y, z) = room cm (-X, Y, Z) x 10, origin at the rooms file's origin; in
Unreal the mesh stands at (0, 0, 0) with yaw 180 (Gallery's rule). Every centre line is Gallery's. Left out, and said
in the print: what lies under the floor, and what lies inside the Plant (plant.py has it)."""
import json, sys, math
rooms = json.load(open(sys.argv[1])); import pathlib; HP = pathlib.Path(sys.argv[1]).parent / "hall" / "hall_layout_placements.json"
FRAMES = [(-e["file_cm"][0], e["file_cm"][1]) for v in (json.load(open(HP)).values() if HP.exists() else []) if isinstance(v, list) for e in v if isinstance(e, dict) and "Hall_Frame" in e.get("mesh", "")]
rad_end = {}
LANE = "--lane" in sys.argv; SHELL = "--shell" in sys.argv; V = lambda v: [-v[0], v[1], v[2]]; T = lambda p: [round(-p[0] * 10, 1), round(p[1] * 10, 1), round(p[2] * 10, 1)]
CEIL = 300
ROOM = "Lane" if LANE else sys.argv[sys.argv.index("--room") + 1] if "--room" in sys.argv else None
RECTS = [] if ROOM in (None, "Lane", "Hall") else next(r for r in rooms["wing"]["rooms"] if r["id"] == ROOM)["rects"]; HB = rooms["hall"]["inside"]
KIND = {"fire main": ("pipe", "oxblood"), "heating": ("pipe", "bone"), "cooling water": ("pipe", "copper"), "cold water": ("pipe", "oxblood"), "hot water": ("pipe", "bone"), "waste water": ("pipe", "iron"), "engine exhaust": ("pipe", "iron"),
        "stove flue": ("pipe", "iron"), "exhaust air": ("duct", "galv"), "power": ("conduit", "steel"), "conduit": ("conduit", "steel"), "power tray": ("tray", "steel")}
NICHES = next(r for r in rooms["wing"]["rooms"] if r["id"] == "Lane").get("niches", []); INWALL = [False]
in_niche = lambda p: any(all(n["min"][i] - 1e-6 <= p[i] <= n["max"][i] + 1e-6 for i in range(3)) for n in NICHES)
in_lane = lambda p: in_niche(p) or (-800 - 1e-6 <= p[0] <= -700 + 1e-6 and 510 - 1e-6 <= p[1] <= 930 + 1e-6) or (-700 <= p[0] <= -100 + 1e-6 and 830 - 1e-6 <= p[1] <= 930 + 1e-6)
in_plant = lambda p: p[0] >= 240 - 1e-6 and p[1] >= 510 - 1e-6
in_room = lambda p: ROOM is None or (in_lane(p) and p[2] <= 300 + 1e-6 if LANE else all(HB["min"][i] - 1e-6 <= p[i] <= HB["max"][i] + 1e-6 for i in range(3)) if ROOM == "Hall" else p[2] <= 300 + 1e-6 and any(a[0] - 1e-6 <= p[0] <= a[2] + 1e-6 and a[1] - 1e-6 <= p[1] <= a[3] + 1e-6 for a in RECTS))
shown = lambda p: (not INWALL[0] or in_niche(p)) and p[2] >= -1e-6 and p[2] <= (340 if p[1] >= 500 else 750) + 1e-6 and not in_plant(p) and in_room(p)
def pieces(pts):
    """The stretches of a line that are shown: cut where it goes under the floor, above the slab, or into the Plant."""
    out, cur = [], []
    for a, b in zip(pts, pts[1:]):
        n = max(2, int(max(abs(b[i] - a[i]) for i in range(3)) / 0.5) + 1)          # walk it in 5 mm steps: no geometry lesson needed
        prev = None
        for k in range(n + 1):
            q = [a[i] + (b[i] - a[i]) * k / n for i in range(3)]
            if shown(q):
                if not cur: cur = [q]
                prev = q
            else:
                if cur:
                    if prev is not None and prev != cur[-1]: cur.append(prev)
                    if len(cur) > 1: out.append(cur)
                    cur = []
                prev = None
        if cur and prev is not None and prev != cur[-1]: cur.append(prev)
    if len(cur) > 1: out.append(cur)
    clean = []
    for c in out:
        d = [c[0]]
        for q in c[1:]:
            if math.dist(q, d[-1]) > 0.2: d.append([round(v, 2) for v in q])
        d[0] = [round(v, 2) for v in d[0]]
        if len(d) > 1 and sum(math.dist(x, y) for x, y in zip(d, d[1:])) > 3: clean.append(d)
    return clean
def square(pts):
    for a, b, c in zip(pts, pts[1:], pts[2:]):
        u = [b[i] - a[i] for i in range(3)]; v = [c[i] - b[i] for i in range(3)]
        if abs(sum(x * y for x, y in zip(u, v))) > 1e-3 * math.hypot(*u) * math.hypot(*v) + 1e-6: return False
    return all(sum(1 for i in range(3) if abs(b[i] - a[i]) > 0.05) == 1 for a, b in zip(pts, pts[1:])) if len(pts) > 2 else True
runs, left = [], []
for r in rooms["routes"]:
    kind, paint = KIND[r["medium"]]; tray = kind == "tray"; size = [250, 80] if tray else r["size"] * 10; rr = 0 if tray else r["size"] / 2
    INWALL[0] = bool(r.get("in_wall")); ps0 = pieces(r["points"]); INWALL[0] = False
    if not ps0: left.append(r["id"]); continue
    ps = []
    for pts in ps0:                                                                 # a jog too short for two elbows becomes a flanged offset piece with mitred corners
        legs = [math.dist(a, b) for a, b in zip(pts, pts[1:])]; short = [i for i in range(1, len(legs) - 1) if legs[i] < 2.2 * rr] if kind == "pipe" and square(pts) else []
        if not short: ps.append((pts, None, None, False)); continue
        groups = []
        for i in short:
            if groups and groups[-1][1] == i - 1: groups[-1][1] = i
            else: groups.append([i, i])
        cur = list(pts[:groups[0][0] + 1]); sf = None; cc = max(1.3 * rr, 14)
        for gi, (i0, i1) in enumerate(groups):
            a, b = pts[i0], pts[i1 + 1]; ua = [(pts[i0][j] - pts[i0 - 1][j]) / legs[i0 - 1] for j in range(3)]; ub = [(pts[i1 + 2][j] - pts[i1 + 1][j]) / legs[i1 + 1] for j in range(3)]
            a0 = [a[j] - ua[j] * cc for j in range(3)]; b0 = [b[j] + ub[j] * cc for j in range(3)]
            cur[-1] = a0; ps.append((cur, sf, "flange", False)); ps.append(([a0] + pts[i0:i1 + 2] + [b0], "flange", "flange", True)); sf = "flange"
            nxt = groups[gi + 1][0] if gi + 1 < len(groups) else len(pts) - 1; cur = [b0] + list(pts[i1 + 2:nxt + 1])
        ps.append((cur, sf, None, False))
    for n, (pts, sf_, ef_, sharp_) in enumerate(ps):
        d = {"name": r["id"].replace(".", "_") + (f"_p{n + 1}" if len(ps) > 1 else ""), "kind": kind, "size": size, "paint": paint, "points": [T(p) for p in pts], "ceiling": CEIL * 10}
        if sf_: d["start"] = sf_
        if ef_: d["end"] = ef_
        if sharp_: d["corners"] = "sharp"
        bend = {"pipe": 3 * rr, "conduit": 8 * rr, "duct": 2 * rr}.get(kind, 0)
        legs = [math.dist(a, b) for a, b in zip(pts, pts[1:])]
        if kind != "tray" and len(pts) > 2 and not sharp_:
            if not square(pts): d["corners"] = "sharp"; d["kind"] = "conduit" if kind == "duct" else kind
            else:                                                                    # an elbow needs its radius on both sides of a corner
                room_ = min(min(legs[0], legs[-1]), min(legs[1:-1] or [1e9]) / 2)
                if bend > room_: d["bend"] = round(max(room_ * 10 * 0.98, rr * 10 * 1.05), 1)
                if room_ < rr * 1.05: d["corners"] = "sharp"; d["kind"] = "conduit" if kind == "duct" else kind
        if kind == "pipe" and "Radiator" in str(r.get("end", "")) and math.dist(pts[-1], r["points"][-1]) < 0.1:   # ends on a radiator's angle valve, 4 above its top
            import re; rad_end["Radiator_" + re.findall(r"\d+", r["end"])[-1]] = pts[-1]
        if (r.get("brackets") or r["id"] == "H2") and kind == "pipe":            # H2: coordinator, 23 December: brackets like F1                                    # an arm out of every hall frame the pipe passes
            bl = []
            for p, q in zip(pts, pts[1:]):
                if abs(q[2] - p[2]) > 0.05 or p[1] > 495: continue
                for fx_, fy_ in FRAMES:
                    ax = 0 if abs(abs(fx_) - 600) < 1 else 1; o = 1 - ax; wall = (fx_, fy_)[ax]; pos = (fx_, fy_)[o]
                    if abs(q[ax] - p[ax]) < 0.05 and abs(p[ax] - wall) < 60 and min(p[o], q[o]) + 15 < pos < max(p[o], q[o]) - 15:
                        h = [0, 0, p[2]]; h[ax] = p[ax]; h[o] = pos; w = [0, 0, 0]; w[ax] = 1 if wall > 0 else -1
                        if all(math.dist(h, [-v[0][0] / 10, v[0][1] / 10, v[0][2] / 10]) > 45 for v in d.get("valves", [])): bl.append([T(h), V(w), abs(wall - p[ax]) * 10, 0 if r["id"] == "F1" else 1])   # F1 lies over H2: its arm has no strut, H2's below carries it
            if bl: d["brackets"] = bl
        for nc in NICHES:                                                         # tees where the niche's branches leave the feed and join the drain; the feed's end capped
            tl = []
            for v in nc["valves"]:
                for key, zz, way in (("takes_from", v["branch_z"][1], [0, 0, -1]), ("lets_into", v["branch_z"][0], [0, 0, 1])):
                    a = [v["at"][0], v["at"][1], zz]
                    if v[key] == r["id"] and any(abs(math.dist(p, a) + math.dist(a, q) - math.dist(p, q)) < 0.3 for p, q in zip(pts, pts[1:])): tl.append([T(a), way, v["branch"] * 10])
            if tl: d["tees"] = tl
            if tl and "niche" in str(r.get("end", "")): d["end"] = "cap"
        if "bare" in r: d["paint"] = "lagging"; d["lagged"] = True
        for f in rooms["hall"].get("fittings", []):                               # Gallery's gate valves in the hall, each with a chain wheel
            if f.get("on") != r["id"] or "at" not in f: continue
            a = f["at"]
            if "chain" not in f:
                if math.dist(a, pts[-1]) < 1: d["end"] = "flange" if kind == "pipe" else "plain"
                continue
            for p, q in zip(pts, pts[1:]):
                L = math.dist(p, q)
                if L > 1 and abs(math.dist(p, a) + math.dist(a, q) - L) < 0.5:
                    u = [(q[j] - p[j]) / L for j in range(3)]; c = f["chain"]["at"]; w = [c[0] - a[0], c[1] - a[1], 0]; wl = math.hypot(*w); w = [x / wl for x in w]
                    d.setdefault("valves", []).append([T(a), V(u), V(w), f["chain"]["down_to"] * 10])
        if tray: d["cables"] = 6 + sum(map(ord, r["id"])) % 4
        hang, sl = [], []; vpos = None
        if kind == "pipe" and d.get("corners") != "sharp" and "niche" not in str(r.get("end", "")) + str(r.get("start", "")):                          # the Lane's rule: a gate valve and a tag on every pipe
            rp = rr * 10; vl = (3.84 * rp + 76) / 10; bu = d.get("bend", bend * 10) / 10; best = None
            for i, (p, q) in enumerate(zip(pts, pts[1:])):
                L = math.dist(p, q); need = vl + (bu if i > 0 else 0) + (bu if i < len(pts) - 2 else 0) + 3
                if in_lane(p) and in_lane(q) and L >= need and (best is None or L > best[0]): best = (L, i, p, q)
            if best:
                L, i, p, q = best; u = [(q[j] - p[j]) / L for j in range(3)]; s0 = min(L / 2, (bu if i > 0 else 0) + vl / 2 + 30)
                vpos = [p[j] + u[j] * s0 for j in range(3)]; w = [0, 0, -1] if abs(u[2]) < 0.5 else [0, -1, 0] if abs(p[1] - 880) < 50 and p[0] > -700 else [1 if p[0] < -750 else -1, 0, 0]
                d["valves"] = [[T(vpos), V(u), V(w)]]
                if L - s0 - vl / 2 - (bu if i < len(pts) - 2 else 0) > 40: d["tags"] = [[T([p[j] + u[j] * (s0 + vl / 2 + 22) for j in range(3)]), V(u), V(w)]]
        for s in r["sleeves"]:
            a = s["at"]; ax = "xyz".index(s["axis"])
            for i, (p, q) in enumerate(zip(pts, pts[1:])):
                if abs(q[ax] - p[ax]) > 1 and min(p[ax], q[ax]) - 1e-6 <= a[ax] <= max(p[ax], q[ax]) + 1e-6 and all(abs(a[j] - p[j]) < 1 for j in range(3) if j != ax):
                    sg = 1 if q[ax] > p[ax] else -1
                    for face, way in ((-10, sg), (10, -sg)):                        # a plate on each face of a wall 20 thick
                        o = list(a); o[ax] += face * sg; w = [0, 0, 0]; w[ax] = way
                        if min(p[ax], q[ax]) <= o[ax] <= max(p[ax], q[ax]) and shown(o): sl.append([T(o), [-w[0], w[1], w[2]], 200])
        if ROOM and kind != "conduit":                                              # a plate where a line leaves the room through wall or rock, unless Gallery gave a sleeve there
            for e, o in ((0, 1), (-1, -2)):
                if math.dist(pts[e], r["points"][e]) < 0.1 or in_niche(pts[e]): continue
                u = [pts[e][k] - pts[o][k] for k in range(3)]; ln = math.hypot(*u); u = [x / ln for x in u]
                if ln > 12 and all(math.dist(pts[e], [-s_[0][0] / 10, s_[0][1] / 10, s_[0][2] / 10]) > 30 for s_ in sl): sl.append([T(pts[e]), V(u), 200])
        for p, q in zip(pts, pts[1:]):                                              # hangers: level stretches in the wing, under its slab
            L = math.dist(p, q)
            if abs(q[2] - p[2]) > 0.05 or p[2] < 230 or p[1] < 510 or L < 90 or d.get("corners") == "sharp": continue
            step = 150 if kind in ("pipe", "conduit") else 200; k = max(1, round(L / step))
            for j in range(k):
                h = [p[i] + (q[i] - p[i]) * (j + 0.5) / k for i in range(3)]
                if all(math.dist(h, [x / 10 * (-1 if i == 0 else 1) for i, x in enumerate(s[0])]) > 35 for s in sl) and (vpos is None or math.dist(h, vpos) > 45): hang.append(T(h))
        if hang and kind != "conduit": d["hangers"] = hang
        if sl: d["sleeves"] = sl
        runs.append(d)
MED = {"cold water": "oxblood", "hot water": "bone"}; NM = []
for nc in (NICHES if ROOM in (None, "Lane") else []):                              # the valve niche: a branch with a valve and a hanging tag for each line, in a steel frame
    lo_, hi_ = nc["min"], nc["max"]
    NM.append({"name": nc["id"].lower() + "_frame", "gen": "niche_frame", "spec": {"size": [(hi_[0] - lo_[0]) * 10, (hi_[2] - lo_[2]) * 10], "depth": (hi_[1] - lo_[1]) * 10}, "at": T([(lo_[0] + hi_[0]) / 2, lo_[1], lo_[2]]), "turn": 0})
    for v in nc["valves"]:
        a = v["at"]; z0, z1 = v["branch_z"]
        runs.append({"name": v["id"], "kind": "pipe", "size": v["branch"] * 10, "paint": MED.get(v["medium"], "oxblood"), "points": [T([a[0], a[1], z1]), T([a[0], a[1], z0])], "valves": [[T(a), [0, 0, -1], [0, -1, 0]]]})
        NM.append({"name": v["id"].lower() + "_tag", "gen": "valve_tag", "spec": {"size": [70, 45], "pipe": 50, "drop": 62, "front": 26}, "at": T([a[0], a[1], z1]), "turn": 0})
out = {"runs": runs}
if ROOM in (None, "Hall"):
    fit = {f["id"]: f for f in rooms["hall"].get("fittings", []) if "min" in f}; mid = lambda f, i: (f["min"][i] + f["max"][i]) / 2; ext = lambda f, i: (f["max"][i] - f["min"][i]) * 10
    rt = {r["id"]: r for r in rooms["routes"]}; M = []
    if "Hydrant" in fit: M.append({"name": "hydrant", "gen": "hydrant", "spec": {"pipe": rt["F1.1"]["size"] * 10}, "at": T(rt["F1.1"]["points"][-1]), "turn": 0})
    if "Hose_box" in fit: f = fit["Hose_box"]; M.append({"name": "hose_box", "gen": "hose_box", "spec": {"size": [ext(f, 0), ext(f, 1), ext(f, 2)]}, "at": T([mid(f, 0), mid(f, 1), f["min"][2]]), "turn": 0})
    for k, f in fit.items():
        if not k.startswith("Radiator") or "valve" in k: continue
        alongx = ext(f, 0) > ext(f, 1); e_ = rad_end.get(k); dX, dY = ((e_[0] - mid(f, 0)) * 10, (e_[1] - mid(f, 1)) * 10) if e_ else (0, 0)
        sp = {"length": max(ext(f, 0), ext(f, 1)), "depth": min(ext(f, 0), ext(f, 1)), "height": f["max"][2] * 10 - f["min"][2] * 10}
        if e_: sp["feed"] = ([round(dX, 1), round(-dY, 1)] if alongx else [round(dY, 1), round(dX, 1)]) + [round((e_[2] - f["max"][2]) * 10, 1)]
        M.append({"name": k.lower(), "gen": "column_radiator", "spec": sp, "at": T([mid(f, 0), mid(f, 1), f["min"][2]]), "turn": 180 if alongx else 90})
    out["machines"] = M + (NM if ROOM is None else [])
if LANE:
    L = next(r for r in rooms["wing"]["rooms"] if r["id"] == "Lane"); F = L["frames"]; sp = {"span": 1000, "height": 3000, "width": F["width"] * 10, "depth": F["leg_depth"] * 10}
    out["machines"] = NM + [{"name": f"frame_y{n}", "gen": "lane_frame", "spec": sp, "at": T([-750, y, 0]), "turn": 0} for n, y in enumerate(F["leg_y"]["middle_y"])] + \
                      [{"name": f"frame_x{n}", "gen": "lane_frame", "spec": sp, "at": T([x, 880, 0]), "turn": 90} for n, x in enumerate(F["leg_x"]["middle_x"])]
    if SHELL:
        B = lambda x0, y0, z0, x1, y1, z1: [-x1 * 10, y0 * 10, z0 * 10, -x0 * 10, y1 * 10, z1 * 10]
        out["shell"] = [B(-840, 470, -20, -60, 970, 0), B(-800, 950, 0, -100, 970, 300), B(-800, 930, 0, -485, 950, 300), B(-305, 930, 0, -100, 950, 300), B(-485, 930, 0, -305, 950, 80), B(-485, 930, 160, -305, 950, 300), B(-700, 810, 0, -100, 830, 300), B(-820, 510, 0, -800, 950, 300), B(-700, 510, 0, -680, 830, 300), B(-800, 490, 0, -700, 510, 300), B(-840, 470, 300, -60, 970, 320)]
json.dump(out, open(sys.argv[2], "w"), indent=1)
print("valves:", " ".join(d["name"] for d in runs if d.get("valves")), "| pipes in the Lane without room for one:", " ".join(d["name"] for d in runs if d["kind"] == "pipe" and not d.get("valves") and any(in_lane([-q[0] / 10, q[1] / 10, q[2] / 10]) for q in d["points"])))
print(len(runs), "runs from", len(rooms["routes"]) - len(left), "routes; wholly under the floor or in the Plant:", " ".join(left))
print("sharp corners (no elbows):", " ".join(d["name"] for d in runs if d.get("corners")))
