#!/usr/bin/env python3
"""plant.py <rooms.json> <out.json> [--shell]: the Plant room of the crew wing as a spec for `gen3d make works_room`.
Reads Gallery's rooms file (cm, +X on the left of somebody coming in) and writes mm in the file frame the rooms file
asks for: file (x, y, z) = room (-X, Y, Z), origin at the Plant's corner X 260, Y 530, floor. Every centre line is
Gallery's; what is ours is named OURS below. In Unreal the mesh stands at room (260, 530, 0) with yaw 180."""
import json, sys
rooms = json.load(open(sys.argv[1])); routes = {r["id"]: r for r in rooms["routes"]}
OX, OY = 260, 530
T = lambda p: [round(-(p[0] - OX) * 10, 1), round((p[1] - OY) * 10, 1), round(p[2] * 10, 1)]
WEST, SOUTH, CEIL, SLAB = 240, 510, 300, 340        # far faces of the walls a run goes through; ceiling; top of the slab
def line(rid, lo=None, hi=None):
    """Gallery's points of a route, cut to the Plant (X >= 240, Y >= 510) and to the slab top."""
    out = []
    for p in routes[rid]["points"]:
        q = [max(p[0], WEST), max(p[1], SOUTH), min(p[2], SLAB)]
        if out and q == out[-1]: continue
        out.append(q)
        if q != list(p): break
    return out
def run(name, kind, size, pts, **kw):
    d = {"name": name, "kind": kind, "size": size if isinstance(size, list) else size * 10, "points": [T(p) for p in pts], "ceiling": CEIL * 10}
    for k in ("hangers",): 
        if k in kw: kw[k] = [T(p) for p in kw[k]]
    d.update(kw); return d
V = lambda x, y, z: [-x, y, z]                       # a direction, room to file
fx = {f["name"] if "name" in f else k: f for k, f in []}
machines = [
  # the set's shaft lies along X; turn 180 puts its working side to +Y (Gallery: working_side +Y) and the dynamo to the east
  {"name": "engine", "gen": "oil_engine_set", "spec": {"box": [2400, 1300, 2150], "flue": [0, 490]}, "at": T([466, 649, 0]), "turn": 180},
  {"name": "pump", "gen": "borehole_pump", "spec": {"box": [800, 610, 1850], "suction": [200, -45], "delivery": [0, -245], "dn": 100, "fire": [-260, -235, 1800, 150]}, "at": T([400, 899.5, 0]), "turn": 0},
  {"name": "fan", "gen": "extract_fan", "spec": {"box": [800, 610, 1550], "inlet": [200, 55, 400], "outlet": [-220, 55, 300]}, "at": T([560, 899.5, 0]), "turn": 0},
  {"name": "board", "gen": "slate_switchboard", "spec": {"box": [650, 120, 900], "top": [[0, -20], [-175, -20]], "feed": [-295, 20]}, "at": T([594, 797.5, 100]), "turn": 90},
  # OURS: the engine's cooling tank in the south-west corner; rooms.json has no tank and no cooling water
  # OURS (coordinator, step 3): what a fitter leaves in the room, and the plates over E0's duct in the floor
  {"name": "tool_board", "gen": "tool_board", "spec": {"size": [800, 600]}, "at": T([260, 716, 105]), "turn": -90},
  {"name": "grease_can", "gen": "grease_can", "spec": {}, "at": T([572, 688, 35]), "turn": 200},
  {"name": "rag", "gen": "rag", "spec": {"size": 260, "seed": 3}, "at": T([512, 691, 35]), "turn": 30},
  {"name": "e0_cover", "gen": "floor_duct_cover", "spec": {"length": 1340, "width": 160}, "at": T([590, 701, 0]), "turn": 90},
  {"name": "cooling_tank", "gen": "riveted_tank", "spec": {"radius": 350, "height": 2100, "nozzles": [["hot", 1735, 1, 40], ["cold", 990, 1, 40]]}, "at": T([303, 573, 0]), "turn": 180},
]
runs = [
  run("W1", "pipe", 11, line("W1"), start="flange", hangers=[[330, 875, 276]], sleeves=[[T([260, 875, 276]), V(-1, 0, 0), 200]],
      valves=[[T([400, 875, 222]), [0, 0, 1], V(0, -1, 0), 1300]], tags=[[T([300, 875, 276]), V(-1, 0, 0), V(0, -1, 0)]]),
  run("W1_4", "pipe", 5, line("W1.4"), hangers=[[455, 875, 276], [506, 700, 276]], sleeves=[[T([506, 530, 255]), V(0, -1, 0), 200]], tags=[[T([506, 700, 276]), V(0, -1, 0), V(-1, 0, 0)]]),
  run("V1", "duct", 30, [[WEST, 905, 268], [275, 905, 268]], sleeves=[[T([260, 905, 268]), V(-1, 0, 0), 200]]),
  run("V1p", "duct", 40, line("V1p"), start="cone", cone=[300, 250], end="collar"),
  run("V2", "duct", 30, line("V2"), start="collar", sleeves=[[T([582, 905, CEIL]), [0, 0, 1], 400]]),
  run("G1", "pipe", 20, line("G1"), paint="iron", start="flange", sleeves=[[T([466, 600, CEIL]), [0, 0, 1], 400]]),
  run("E1", "tray", [140, 80], line("E1"), cables=6, hangers=[[440, 847, 284]], sleeves=[[T([260, 847, 284]), V(-1, 0, 0), 200]]),
  run("E1_6", "conduit", 3, line("E1.6"), saddles=[[T([330, 818, 284]), [0, 0, -1], [0, 1, 0], 160]]),
  run("E2", "tray", [140, 80], line("E2"), cables=5, hangers=[[557, 700, 284], [557, 600, 284]], sleeves=[[T([557, 530, 266]), V(0, -1, 0), 200]]),
  # the fire main from the pump and the lagged heating line from the cooling tank, both out through the south wall into the hall
  run("F1", "pipe", 15, line("F1"), start="flange", hangers=[[426, 810, 250], [558, 640, 250]], sleeves=[[T([558, 530, 250]), V(0, -1, 0), 200]], tags=[[T([558, 690, 250]), V(0, -1, 0), V(-1, 0, 0)]]),
  run("H2", "pipe", 16, line("H2"), paint="lagging", lagged=True, bend=110, start="flange", sleeves=[[T([303, 530, 230]), V(0, -1, 0), 200]]),
  # E0 runs in the floor (Gallery: z -8). What shows: the drop from the dynamo's terminal box (OURS: Gallery starts it at
  # 520, 764, on the open working floor) and the riser into the switchboard's feed gland
  run("E0_dynamo", "conduit", 4, [[577.4, 634.1, 104.3], [590, 634.1, 104.3], [590, 634.1, -8]]),
  run("E0_board", "conduit", 4, [[596, 768, -8], [596, 768, 93]]),
  # OURS: thermosiphon cooling, engine to tank, DN40 copper with brass flanges at both ends
  run("C_hot", "pipe", 4.83, [[423, 573, 173.5], [343, 573, 173.5]], paint="copper", start="flange", end="flange"),
  run("C_cold", "pipe", 4.83, [[343, 573, 99], [423, 573, 99]], paint="copper", start="flange", end="flange"),
]
spec = {"machines": machines, "runs": runs}
if "--shell" in sys.argv:
    b = lambda p, q: T([max(p[0], q[0]), min(p[1], q[1]), min(p[2], q[2])]) + T([min(p[0], q[0]), max(p[1], q[1]), max(p[2], q[2])])
    spec["shell"] = [b([240, 510, -20], [620, 950, 0]), b([600, 510, 0], [620, 950, 300]), b([240, 930, 0], [620, 950, 300]), b([240, 510, 0], [600, 530, 300]),
                     b([240, 530, 0], [260, 810, 300]), b([240, 910, 0], [260, 930, 300]), b([240, 810, 230], [260, 910, 300])]
json.dump(spec, open(sys.argv[2], "w"), indent=1)
print(len(machines), "machines,", len(runs), "runs")
