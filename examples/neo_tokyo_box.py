"""Writes neo_tokyo_box.json: a scene made of generator calls only (case, plate, turned, run). No geometry is modelled here.
  python neo_tokyo_box.py > box.json && gen3d make scene box.json --out box.glb"""
import json
import math
import random

I = []
MATS = {
    "shell": {"color": "#37324e", "metallic": 0.8, "roughness": 0.36}, "panel": {"color": "#57507c", "metallic": 0.75, "roughness": 0.4},
    "dark": {"color": "#1b1926", "metallic": 0.6, "roughness": 0.45}, "steel": {"color": "#8086a0", "metallic": 1.0, "roughness": 0.28}, "violet_steel": {"color": "#6a5a96", "metallic": 1.0, "roughness": 0.24},
    "cable": {"color": "#08080c", "metallic": 0.0, "roughness": 0.55}, "cable_hot": {"color": "#d8315f", "metallic": 0.0, "roughness": 0.5}, "brass": {"color": "#c79a5a", "metallic": 1.0, "roughness": 0.3},
    "cyan": {"glow": "#00c8ff", "strength": 3.2}, "magenta": {"glow": "#ff0f6e", "strength": 3.6}, "purple": {"glow": "#a000ff", "strength": 2.6}, "violet": {"glow": "#b026ff", "strength": 1.5},
    "core": {"glow": "#b13bff", "strength": 3.4}, "amber": {"glow": "#ff8a10", "strength": 3}, "key": {"color": "#1d1a2b", "metallic": 0.3, "roughness": 0.35},
}


def add(name, gen, spec, **k):
    I.append({"name": name, "gen": gen, "spec": spec, **k})


W, D, H, LID, T, OPEN = 440, 300, 250, 80, 12, 108
add("box", "case", {"size": [W, D, H], "lid": LID, "wall": T, "corner": 28, "open": OPEN, "grooves": [20]}, material="shell",
    paint={"lid": "shell", "lock_ring": "magenta", "lock_core": "amber", "lock_base": "violet_steel", "lock_hasp": "violet_steel", "lock_dial": "steel"})
FRONT, BACK, LEFT, RIGHT, UP, DOWN = [0, -1, 0], [0, 1, 0], [-1, 0, 0], [1, 0, 0], [0, 0, 1], [0, 0, -1]
X, Y = W / 2, D / 2


# ---- outside: panels, vents, screws, feet
def panel(name, at, face, size, corner=10, bars=0, mat="panel", t=4, **k):
    add(name, "plate", {"size": size, "thickness": t, "corner": corner, "bars": bars}, at=at, face=face, material=mat, trim="steel", **k)


def screws(name, at, face, dx, dz):
    u = [1, 0, 0] if face[1] else [0, 1, 0]
    for i, (a, b) in enumerate([(1, 1), (1, -1), (-1, 1), (-1, -1)]):
        add(f"{name}{i}", "turned", {"outline": [[0, 0], [3.4, 0], [3.4, 1.6], [2.6, 2.4], [0, 2.4]], "sides": 6}, at=[at[0] + u[0] * a * dx, at[1] + u[1] * a * dx, at[2] + b * dz], face=face, material="steel")


for s, n in ((-1, "l"), (1, "r")):
    panel(f"front_{n}", [s * 122, -Y, 92], FRONT, [148, 112], 22)
    screws(f"front_screw_{n}", [s * 122, -Y - 4, 92], FRONT, 66, 38)
    panel(f"side_{n}", [s * X, 0, 88], [s, 0, 0], [212, 110], 22)
    panel(f"side_vent_{n}", [s * (X + 4), 92, 88], [s, 0, 0], [22, 70], 5, 7, "dark", 3)
    screws(f"side_screw_{n}", [s * (X + 4), 0, 88], [s, 0, 0], 98, 36)
    panel(f"lid_side_{n}", [s * X, 0, 208], [s, 0, 0], [206, 52], 14, on="box.lid")
panel("lid_top", [0, -6, H], UP, [352, 206], 34, on="box.lid")
panel("lid_top_mid", [0, -6, H + 4], UP, [190, 92], 24, 6, "dark", 4, on="box.lid")
add("foot", "turned", {"outline": [[0, 0], [17, 0], [20, 4], [20, 10], [14, 14], [0, 14]], "teeth": 20, "depth": 1.5, "teeth_from": 18}, at=[X - 46, Y - 46, -13], material="dark", repeat={"count": 4, "turn": 90, "about": [0, 0, 0]})
I[-1]["at"] = [105, 105, -13]
add("led", "turned", {"outline": [[0, 0], [2.6, 0], [2.6, 1.5], [1.6, 2.8], [0, 3]], "sides": 20}, at=[-88, -Y - 12, 139], face=FRONT, material="amber", snap="front_l", repeat={"count": 3, "step": [-11, 0, 0]})


# ---- the neon: three tubes that jog their way round the box
def neon(name, pts, mat, r=4.0, bend=13, to="box", every=120, **k):
    k["mount"] = {"to": to, "every": every, "material": "steel"}
    add(name, "run", {"kind": "neon", "radius": r, "points": pts, "bend_radius": bend, "start": "cap", "end": "cap"}, material=mat, trim="steel", **k)


N, F = X + 12, -Y - 12
neon("neon_a", [[-84, 184, 100], [-N, 184, 100], [-N, 62, 100], [-N, 22, 60], [-N, -58, 60], [-N, -112, 124], [-N, F, 124], [-132, F, 124], [-72, F, 64], [72, F, 64], [112, F, 104], [186, F, 104]], "cyan")
neon("neon_b", [[84, 184, 60], [N, 184, 60], [N, 66, 60], [N, 18, 108], [N, -46, 108], [N, -112, 38], [N, F, 38], [-142, F, 38], [-176, F, 72], [-212, F, 72]], "magenta")
neon("neon_lid", [[-N, 118, 196], [-N, 40, 196], [-N, 10, 226], [-N, -90, 226], [-N, -116, 200], [-N, F, 200], [-104, F, 200], [-64, F, 239], [64, F, 239], [104, F, 200], [N, F, 200], [N, -116, 200], [N, -90, 226], [N, 10, 226],
                  [N, 40, 196], [N, 118, 196]], "magenta", on="box.lid")
neon("neon_lid_top", [[-150, 84, H + 10], [-150, -50, H + 10], [-120, -86, H + 10], [120, -86, H + 10], [150, -50, H + 10], [150, 84, H + 10]], "cyan", 3.2, on="box.lid")


# ---- the power pack on the back, its cells, the hinge motors and the cables
AY, AZ = 159, 169.3                                         # the hinge axis the case reports
panel("pack", [0, Y - 1, 72], BACK, [172, 108], 18, 0, "shell", 58)
panel("pack_cover", [0, Y + 57, 72], BACK, [150, 88], 14, 0, "panel", 6)
for i, x in enumerate((-46, 0, 46)):
    add(f"cell{i}", "turned", {"outline": [[0, 0], [13, 0], [14, 2], [14, 12], [11, 14], [11, 62], [14, 64], [14, 74], [13, 76], [0, 76]], "sides": 32}, at=[x, Y + 66, 34], material="steel")
    add(f"cell_glow{i}", "turned", {"outline": [[11.1, 16], [12.6, 16], [12.6, 60], [11.1, 60], [11.1, 16]], "sides": 32}, at=[x, Y + 66, 34], material="violet")
panel("pack_vent_l", [-86, Y + 28, 72], LEFT, [34, 70], 5, 8, "dark", 3)
panel("pack_vent_r", [86, Y + 28, 72], RIGHT, [34, 70], 5, 8, "dark", 3)
for s, n in ((-1, "l"), (1, "r")):
    face = [s, 0, 0]
    add(f"motor_{n}", "turned", {"outline": [[0, 0], [13, 0], [13, 5], [11, 7], [11, 30], [13, 32], [13, 37], [8, 40], [0, 40]], "teeth": 18, "depth": 1.2, "teeth_from": 12}, at=[s * 172, AY + 2, AZ], face=face, material="violet_steel")
    add(f"motor_ring_{n}", "turned", {"outline": [[11, 12], [12.4, 12], [12.4, 25], [11, 25], [11, 12]]}, at=[s * 172, AY + 2, AZ], face=face, material="magenta")


def swing(p):
    """Where a point of the closed lid is now."""
    a = math.radians(-OPEN)
    y, z = p[1] - AY, p[2] - AZ
    return [p[0], round(AY + y * math.cos(a) - z * math.sin(a), 2), round(AZ + y * math.sin(a) + z * math.cos(a), 2)]


def cable(name, pts, r, sag, mat="cable", ends=("connector", "connector"), kind="cable", **k):
    add(name, "run", {"kind": kind, "radius": r, "points": pts, "sag": sag, "start": ends[0], "end": ends[1], **({"ribbed": True} if kind == "hose" else {})}, material=mat, trim="steel", **k)


for s, n in ((-1, "l"), (1, "r")):
    cable(f"lid_cable_{n}", [[s * 62, 190, 128], swing([s * 92, 66, H + 6])], 5.5, 62, kind="hose")
    cable(f"lid_cable2_{n}", [[s * 40, 186, 128], swing([s * 48, 74, H + 12])], 3.2, 46, "cable_hot")
    cable(f"motor_cable_{n}", [[s * 78, 178, 126], [s * 188, AY + 16, AZ + 2]], 3.6, 16)
    cable(f"body_cable_{n}", [[s * 90, 196, 30], [s * 176, Y + 4, 34]], 5, 16, "cable_hot" if s > 0 else "cable")
    add(f"socket_{n}", "turned", {"outline": [[0, 0], [12, 0], [12, 4], [9, 7], [0, 7]], "sides": 8}, at=[s * 176, Y, 34], face=BACK, material="steel")
    add(f"lid_socket_{n}", "turned", {"outline": [[0, 0], [13, 0], [13, 5], [10, 8], [0, 8]], "sides": 8}, at=[s * 92, 66, H], on="box.lid", material="steel")

# ---- inside: the machine nobody can explain
Z = 96
panel("deck", [0, 0, Z - 8], UP, [414, 274], 20, 0, "dark", 8)
add("deck_post", "turned", {"outline": [[0, 0], [11, 0], [11, 4], [7, 8], [7, 68], [10, 76.5], [0, 76.5]], "sides": 8}, at=[170, 110, 12], material="steel", repeat={"count": 2, "step": [-340, 0, 0]})
add("deck_post_f", "turned", {"outline": [[0, 0], [11, 0], [11, 4], [7, 8], [7, 68], [10, 76.5], [0, 76.5]], "sides": 8}, at=[170, -110, 12], material="steel", repeat={"count": 2, "step": [-340, 0, 0]})
panel("deck_l", [-134, -62, Z], UP, [116, 116], 14, 0, "panel", 3)
panel("deck_r", [134, -62, Z], UP, [116, 116], 14, 0, "panel", 3)
neon("glow_rim", [[-60, 128, Z + 6], [-198, 128, Z + 6], [-198, -128, Z + 6], [198, -128, Z + 6], [198, 128, Z + 6], [60, 128, Z + 6]], "purple", 2.6, 12)
# a bank of rotors on one shaft
RY, RZ = 84, Z + 42
add("shaft", "turned", {"outline": [[0, -176], [5, -176], [5, 176], [0, 176]]}, at=[0, RY, RZ], face=RIGHT, material="steel")
for i in range(7):
    x = -138 + 46 * i
    add(f"rotor{i}", "turned", {"outline": [[0, -12], [26, -12], [33, -9], [33, 9], [26, 12], [0, 12]], "teeth": 26, "depth": 2.6, "teeth_from": 30}, at=[x, RY, RZ], turn=[0, 0, 17 * i % 14], face=RIGHT, material=("violet_steel", "steel", "brass")[(0, 1, 0, 2, 0, 1, 0)[i]])
    add(f"rotor_band{i}", "turned", {"outline": [[25, -13.2], [28.5, -13.2], [28.5, 13.2], [25, 13.2], [25, -13.2]], "sides": 40}, at=[x, RY, RZ], face=RIGHT, material="purple")
for i in range(6):
    add(f"spacer{i}", "turned", {"outline": [[0, -4], [17, -4], [17, 4], [0, 4]], "teeth": 12, "depth": 3, "teeth_from": 10}, at=[-115 + 46 * i, RY, RZ], face=RIGHT, material="dark")
for s, n in ((-1, "l"), (1, "r")):
    panel(f"cheek_{n}", [s * 160, RY, RZ - 6], [s, 0, 0], [54, 73], 16, 0, "panel", 9)
    add(f"cheek_cap_{n}", "turned", {"outline": [[0, 0], [12, 0], [12, 4], [8, 7], [0, 7]], "sides": 6}, at=[s * 169, RY, RZ], face=[s, 0, 0], material="brass")
# the core: an orb held in three tilted rings
C = [0, -44, Z]
add("core_base", "turned", {"outline": [[0, 0], [56, 0], [56, 5], [50, 8], [44, 8], [40, 16], [30, 20], [0, 20]], "teeth": 36, "depth": 2.5, "teeth_from": 52}, at=C, material="violet_steel")
add("core_base_glow", "turned", {"outline": [[45, 7], [49, 7], [49, 10], [45, 10], [45, 7]]}, at=C, material="purple")
orb = [[round(21 * math.sin(math.pi * k / 14), 3), round(-21 * math.cos(math.pi * k / 14), 3)] for k in range(15)]
OZ = Z + 62
add("orb", "turned", {"outline": orb, "sides": 10}, at=[0, -44, OZ], material="core")
for i, (r, tilt, m) in enumerate([(29, [64, 18, 0], "violet_steel"), (36, [-38, 52, 0], "steel"), (43, [78, -40, 0], "violet_steel")]):
    add(f"gimbal{i}", "turned", {"outline": [[r, -3], [r + 3.4, -3], [r + 3.4, 3], [r, 3], [r, -3]], "teeth": 18 + 6 * i, "depth": 1.1, "teeth_from": r + 1, "sides": 64}, at=[0, -44, OZ], turn=tilt, material=m)
    add(f"gimbal_glow{i}", "turned", {"outline": [[r - 0.8, -0.9], [r + 0.4, -0.9], [r + 0.4, 0.9], [r - 0.8, 0.9], [r - 0.8, -0.9]], "sides": 64}, at=[0, -44, OZ], turn=tilt, material="violet")
def lowest(r, tilt):
    """The lowest point of a tilted ring: where its strut meets it."""
    (sx, cx), (sy, cy) = ((math.sin(math.radians(t)), math.cos(math.radians(t))) for t in tilt[:2])
    n = [sy * cx, -sx, cy * cx]                           # the ring's axis after turning about x, then y
    d = [-n[2] * n[0], -n[2] * n[1], 1 - n[2] * n[2]]
    m = math.sqrt(sum(v * v for v in d))
    return [-r * v / m for v in d]


add("orb_stem", "turned", {"outline": [[0, 0], [9, 0], [9, 3], [4, 8], [4, 18], [7, 23], [0, 23]], "sides": 12}, at=[0, -44, Z + 19], material="steel")
for i, (r, tilt) in enumerate([(30.7, [64, 18, 0]), (37.7, [-38, 52, 0]), (44.7, [78, -40, 0])]):
    q = lowest(r, tilt)
    top = [q[0], q[1] - 44, OZ + q[2]]
    foot = [q[0] * 0.9, q[1] * 0.9 - 44, Z + 3]
    add(f"strut{i}", "run", {"kind": "pipe", "radius": 1.8, "points": [[round(v, 2) for v in p] for p in (foot, top)]}, material="steel")
for k in range(4):
    a = math.radians(45 + 90 * k)
    px, py = 66 * math.cos(a), -44 + 66 * math.sin(a)
    add(f"pylon{k}", "turned", {"outline": [[0, 0], [8, 0], [8, 6], [4.5, 10], [4.5, 34], [7, 37], [7, 41], [3.5, 45], [0, 45]], "teeth": 10, "depth": 1.2, "teeth_from": 6.5}, at=[px, py, Z], material="steel")
    add(f"pylon_tip{k}", "turned", {"outline": [[0, 45], [3.6, 45], [4.6, 49], [3.6, 53], [0, 56]], "sides": 6}, at=[px, py, Z], material="core")
    rnd = random.Random(40 + k)
    tip, end = [px, py, Z + 55], [17 * math.cos(a), -44 + 17 * math.sin(a), OZ + 6]
    for j in range(2):                                    # energy jumping from the pylons to the orb
        pts = [tip] + [[tip[i] + (end[i] - tip[i]) * t + rnd.uniform(-7, 7) for i in range(3)] for t in (0.2, 0.4, 0.6, 0.8)] + [end]
        add(f"arc{k}_{j}", "run", {"kind": "string", "radius": 0.8 - 0.25 * j, "points": [[round(v, 2) for v in p] for p in pts], "sag": 0, "sides": 8}, material="core" if j == 0 else "violet", hover="an arc of energy")
# keys on the left
rnd = random.Random(7)
for r in range(4):
    for c in range(4):
        lit = rnd.random() < 0.3
        add(f"key{r}{c}", "turned", {"outline": [[0, 0], [10.6, 0], [10.6, 6], [8.6, 9], [0, 9]], "sides": 6}, at=[-173 + 24 * c + 12 * (r % 2), -98 + 21 * r, Z + 3], turn=[0, 0, 30], material="violet" if lit else "key")
# dials and a small screen on the right
add("dial_big", "turned", {"outline": [[0, 0], [25, 0], [25, 4], [21, 6], [21, 15], [18, 18], [0, 18]], "teeth": 30, "depth": 1.5, "teeth_from": 19}, at=[108, -92, Z + 3], material="steel")
add("dial_mark", "plate", {"size": [2.6, 15], "thickness": 1.4, "corner": 0.5}, at=[111, -84, Z + 20.6], turn=[0, 0, -24], material="magenta")
for i in range(3):
    add(f"dial{i}", "turned", {"outline": [[0, 0], [11, 0], [11, 3], [8.5, 4.5], [8.5, 11], [0, 12]], "teeth": 16, "depth": 1, "teeth_from": 8}, at=[148 + 20 * (i % 2), -106 + 19 * i, Z + 3], material=("brass", "violet_steel", "brass")[i])
panel("screen", [136, -30, Z + 3], UP, [100, 40], 6, 0, "dark", 7)
for i in range(13):
    h = 5 + 21 * abs(math.sin(1.1 * i + 0.4)) * (0.5 + 0.5 * rnd.random())
    add(f"wave{i}", "plate", {"size": [4, round(h, 1)], "thickness": 0.8, "corner": 0.8}, at=[94 + 7 * i, -30, Z + 9.9], material="purple" if i % 4 else "cyan")
# looms inside
for i, (a, b, m) in enumerate([([-160, 48, Z + 8], [-52, -20, Z + 8], "cable"), ([160, 48, Z + 8], [52, -20, Z + 8], "cable"), ([-150, 40, Z + 7], [-44, -6, Z + 9], "cable_hot"), ([150, 40, Z + 7], [44, -6, Z + 9], "cable_hot")]):
    mid = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + (10 if i < 2 else -10), Z + (20 if i < 2 else 36)]
    cable(f"loom{i}", [a, mid, b], 3.4 if i < 2 else 2.4, 0, m)

# ---- inside the lid
IN = H - T
panel("lid_board", [0, 0, IN], DOWN, [372, 232], 30, 0, "panel", 5, on="box.lid")
for i, (r, w, m) in enumerate([(74, 2.2, "purple"), (62, 5, "violet_steel"), (50, 1.6, "violet"), (30, 3, "steel")]):
    add(f"sigil{i}", "turned", {"outline": [[r, 0], [r + w, 0], [r + w, 4], [r, 4], [r, 0]], "sides": 6 if i in (1, 3) else 72, **({"teeth": 48, "depth": 1.0, "teeth_from": r + 1} if i == 2 else {})}, at=[0, 0, IN - 4.8], face=DOWN, turn=[0, 0, 30], material=m, on="box.lid")
add("sigil_eye", "turned", {"outline": [[0, 0], [17, 0], [17, 3], [9, 7], [0, 8]], "sides": 6}, at=[0, 0, IN - 4.8], face=DOWN, material="core", on="box.lid")
for k in range(6):
    a = math.radians(60 * k)
    add(f"spoke{k}", "plate", {"size": [3, 14], "thickness": 3, "corner": 1}, at=[40 * math.cos(a), 40 * math.sin(a), IN - 4.8], face=DOWN, turn=[0, 0, 60 * k + 90], material="violet", on="box.lid")
neon("lid_circuit_l", [[-170, 96, IN - 9], [-170, 20, IN - 9], [-146, -4, IN - 9], [-96, -4, IN - 9]], "purple", 2, 8, on="box.lid")
neon("lid_circuit_r", [[170, 96, IN - 9], [170, 20, IN - 9], [146, -4, IN - 9], [96, -4, IN - 9]], "purple", 2, 8, on="box.lid")
neon("lid_circuit_t", [[-150, -96, IN - 9], [-60, -96, IN - 9], [-44, -82, IN - 9], [44, -82, IN - 9], [60, -96, IN - 9], [150, -96, IN - 9]], "cyan", 2, 8, on="box.lid")
rnd = random.Random(2077)
for s in (-1, 1):                                          # columns of made-up signs, each a few bars
    for g in range(5):
        cx, cy = s * 128, -70 + 13.5 * g
        for q, (dx, dy, w, h) in enumerate([(0, -4, 9, 1.4), (0, 0, 9, 1.4), (0, 4, 9, 1.4), (-4, 0, 1.4, 9), (0, 0, 1.4, 9), (4, 0, 1.4, 9)]):
            if rnd.random() < 0.55:
                add(f"sign{'lr'[s > 0]}{g}{q}", "plate", {"size": [w, h], "thickness": 1, "corner": 0.3}, at=[cx + dx, cy + dy, IN - 4.8], face=DOWN, material="magenta" if g == 2 else "violet", on="box.lid")

print(json.dumps({"materials": MATS, "items": I}))
