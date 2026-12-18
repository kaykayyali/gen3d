"""A local model designs an object from a plain brief, with the generators only. The harness keeps the plan, the scene and the checks; the model sees one
group at a time in a fresh conversation (D-4). One conversation is the director, who plans; the others are workers, and with --workers 2 two of them run at once,
one per card. All start with the same two messages, so each card reads them once. Nothing here knows what is being made.
With --look the model sees what it made: after each group, and then a critic who did not build it looks at the whole, names the worst faults, the workers mend them,
and a judge who does not know which is which picks the better of before and after, so a round can never make it worse.
  python design.py brief.txt out_dir --gen3d path/to/gen3d --url http://host/v1 --model qwen38 [--seed 1]"""
import argparse
import base64
import json
import re
import shlex
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("brief"); ap.add_argument("out"); ap.add_argument("--gen3d", required=True); ap.add_argument("--url", required=True)
ap.add_argument("--model", required=True); ap.add_argument("--seed", type=int, default=1); ap.add_argument("--replies", type=int, default=6); ap.add_argument("--workers", type=int, default=1)
ap.add_argument("--look", default="", help="command that makes pictures: called with <model.glb> <out_dir> <start of the names to look at closely>"); ap.add_argument("--rounds", type=int, default=2)
ap.add_argument("--no-library", action="store_true", help="leave the finished sub-assemblies out, to measure what they bring")
ap.add_argument("--bake", action="store_true", help="texture the finished model with the materials' finishes (bake.py: the texture-bake skill) and look at it")
A = ap.parse_args()
OUT = Path(A.out); OUT.mkdir(parents=True, exist_ok=True)
BRIEF = Path(A.brief).read_text(encoding="utf-8").strip()
ST = {"replies": 0, "tokens": 0, "thinking": 0, "prompt": 0, "cached": 0, "refused": 0, "pictures": 0}
T0 = time.time()
LOCK = threading.Lock()


def gen3d(*a, stdin=None):
    return json.loads(subprocess.run([A.gen3d, *a], input=stdin, capture_output=True, text=True, encoding="utf-8").stdout)


# the generators written in Rhai (engine/scripts) come from `gen3d list`, so a new script reaches the model with no change here
SCRIPTS = [g["name"] for g in gen3d("list") if g["name"] not in ("body", "case", "plate", "turned", "lamp", "cut", "run", "library", "scene")]
MANUAL = "\n".join(json.dumps(gen3d("params", g), ensure_ascii=False) for g in ("body", "case", "plate", "turned", "lamp", "cut", "run", *SCRIPTS, *([] if A.no_library else ["library"]), "scene"))
HOW_MANY = "8 to 30 items, and use grids" if A.no_library else "with sub-assemblies from the library where they fit and 3 to 25 items in all"
LIB = "" if A.no_library else """
- Use the library: where a finished sub-assembly does the job or comes close, place it big enough to be seen and paint it to fit, instead of building it from plates and turned pieces.
  Join them with runs, and add your own plates and turned pieces for the shape of the object and for what the library does not have. Do not use one that has no reason to be there."""
SYSTEM = f"""You are a 3D designer. You make objects only by calling generators; they do all geometry. Units are mm, z is up, the floor is z = 0, the front faces -y.

THE GENERATORS
{MANUAL}

HOW TO BUILD WELL
- Stack generators. Every item offers sites; put the next item on a site with `to` and `pos`, then things on that item's own sites: a holder on a wall, a lamp on the holder.
  You need no coordinates for this, it always touches, and you are told when there is no room. Use `at` only when no site will do.
- Start from a body; a case only when the object has a lid that opens. A body has no hinge or lock, so all of its walls are free.
- A door, flap, hatch or small lid that opens is a hinged_panel, put on the wall it closes, never a plate floating beside it. A frame of round tubes (legs and rails, a rack, a stand, a bike frame) is one tube_frame with named nodes, not many runs. A wheel with spokes is one spoked_wheel; a chain or belt round sprockets or pulleys is one chain_loop; a lever, crank, pedal arm or flag arm is a lever on its pivot; a row, arc or border of bulbs is one bulb_row.
  Shape it to the object: round corners, a taper, a bulge or a profile. Skids, legs and wheels go on its bottom site; then lift the body with `at` so they stand on the floor.
- Put things on cells instead of guessing positions, and size them with "fill": 0.8 (80 % of the cell; plates and sub-assemblies take the cell's shape, other things keep theirs): every site is 3 x 3 cells, "to": "body.back:2,2" is its middle, row 1 the top row and column 1 the left
  seen from outside; on a top face row 1 is the back edge, on a bottom face the front edge. "body.back@3:1,5" uses 5 x 5 cells, "body.back:1,1-1,3" the whole top row.
  You are shown which cells are free and who has the others. Run points take cells too: {{"to": "body.right:1,3"}}.
- On a standing wall pos [0, 0] is the lower left seen from outside, [1, 1] the upper right. Inside the case things stand on box.inside_floor; first put a deck or a base there,
  then build the machine on its top.
- Runs (neon, pipes, cables) take points on sites; they are led round corners and get their mounts by themselves. A cable plugs into both ends with `into`. Keep runs clear of locks, knobs and each other.
- Surfaces are not flat slabs: cut into them. A recess (gen cut, shape recess) makes a bay, and a hatch or panel goes on its floor site; a groove marks a panel seam; a vent is a row of slots; a hole with a flange takes a cable or a pipe.
- A light is a lamp: a head (can, bell, box, dome, panel, ring) on a mount (fixed, hinge, gimbal, arm); never a glowing disc. Its cable plugs into {{"port": "<lamp>_cable"}}.
- A cable runs from what feeds to what uses it: a lamp's port, or {{"into": "<item>.<site>"}} on the box or plate it serves, never into the bare body; it lies along the surfaces between, and its clips come by themselves.
- Every plate is screwed on by itself; choose "fix": "rivets" for thin skins, "bolts" for heavy parts, "none" for a lens or a label. Anything else placed with fix gets two lugs at its foot.
- Mounts, screws and end blocks should be seen: give them a material lighter or brighter than what they sit on (in `mount`, field material).
- A turned piece lies along x with turn [0, 90, 0], along y with turn [90, 0, 0].
- Detail is made of many small items: use grid for keys, lights, screws, cells. Layer: big shape, panel on it, parts on the panel, small lights on those.
- Materials with glow are light sources: strength 1.5 to 4 reads as coloured light, more washes out to white. Use few glow colours, and dark or metal parts between them.{LIB}"""


def ask(messages, tool, think, seed):
    b = {"model": A.model, "messages": messages, "tools": [tool], "temperature": 0.6, "top_p": 0.95, "seed": seed, "max_tokens": think + 14000, "reasoning_budget_tokens": think,
         "strata_prefix": {"messages": 2}}
    if any(isinstance(m.get("content"), list) for m in messages):
        del b["strata_prefix"]                                        # the engine cannot pin a start that is followed by pictures
    for _ in range(40):
        try:
            j = json.loads(urllib.request.urlopen(urllib.request.Request(A.url.rstrip("/") + "/chat/completions", json.dumps(b).encode(), {"Content-Type": "application/json"}), timeout=1800).read())
            break
        except urllib.error.HTTPError as e:
            if e.code not in (502, 503, 504):
                raise RuntimeError(e.read()[:500])
            time.sleep(20)                                            # no card is free: wait, never take one
    u, m = j["usage"], j["choices"][0]["message"]
    with LOCK:
        ST["replies"] += 1; ST["tokens"] += u["completion_tokens"]; ST["prompt"] += u["prompt_tokens"]
        ST["thinking"] += (u.get("completion_tokens_details") or {}).get("reasoning_tokens") or 0
        ST["cached"] += (u.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
    return {k: m[k] for k in ("role", "content", "reasoning_content", "tool_calls") if m.get(k)}


def see(glb, name, focus=""):
    """Pictures of a model as message parts: [(view, part)]; empty when there is no --look or it fails."""
    if not A.look:
        return []
    d = OUT / "looks" / name
    r = subprocess.run([*shlex.split(A.look), Path(glb).resolve().as_posix(), d.resolve().as_posix(), focus], capture_output=True, text=True)
    out = []
    for v in ("front", "back", "top", "close"):
        if (d / f"{v}.png").exists():
            out += [(v, {"type": "image_url", "image_url": {"url": "data:image/png;base64," + base64.b64encode((d / f"{v}.png").read_bytes()).decode()}})]
    if not out:
        print(f"  no pictures: {r.stderr[-300:]}", flush=True)
    with LOCK:
        ST["pictures"] += len(out)
    return out


def args_of(call):
    a = json.loads(call["function"]["arguments"])
    return {k: (json.loads(v) if isinstance(v, str) and v[:1] in "[{" else v) for k, v in a.items()}


def make(scene, out=None):
    return gen3d("make", "scene", "-", "--out", str(out or OUT / f"_try{threading.get_ident()}.glb"), stdin=json.dumps(scene))


def look(report, new):
    """Where each new item is and which sites it offers."""
    boxes = {r["name"]: r["box"] for r in report["items"]}
    rows = [f"{n}: {boxes[n][0]} to {boxes[n][1]}" for n in new]
    mine = [f"{k} {v[0]:.0f}x{v[1]:.0f}" for k, v in report["sites"].items() if any(k.startswith(n) for n in new)]
    cells = [l for l in report.get("slots", []) if any(l.startswith(n + ".") for n in new)]
    return ("Made, and everything holds. Where the new items are (lowest corner to highest, mm):\n" + "\n".join(rows) + ("\nNew sites (mm): " + ", ".join(mine[:60]) if mine else "")
            + ("\nTheir cells:\n" + "\n".join(cells[:30]) if cells else ""))


PLAN = {"type": "function", "function": {"name": "save_plan", "description": "Save the design.", "parameters": {"type": "object", "required": ["idea", "materials", "first", "groups"], "properties": {
    "idea": {"type": "string", "description": "the look in a few sentences: shapes, colours, where the light is"},
    "materials": {"type": "object", "description": "{name: {color, metallic, roughness, finish?} or {glow, strength}}, 8 to 14 of them; finish is how the surface is worn, as the scene help says", "additionalProperties": True},
    "first": {"type": "object", "description": "the main item everything else is put on, as one scene item", "additionalProperties": True},
    "groups": {"type": "array", "description": "6 to 10 groups of items to add one after another, so that together they cover every part of the brief", "items": {"type": "object", "required": ["name", "what"], "properties": {
        "name": {"type": "string"}, "what": {"type": "string", "description": "what to make, where, with rough positions, sizes and materials"}}}}}}}}
ADD = {"type": "function", "function": {"name": "add_items", "description": "Replace this group's items with these and look at the result.", "parameters": {"type": "object", "required": ["items"], "properties": {
    "items": {"type": "array", "items": {"type": "object", "additionalProperties": True}, "description": "scene items of this group"}}}}}

base = [{"role": "system", "content": SYSTEM}, {"role": "user", "content": "THE BRIEF, in the customer's words:\n" + BRIEF}]
ms = base + [{"role": "user", "content": "STEP: design. Think about what would make this striking and clear, then call save_plan. Cover everything in the brief. Choose positions that do not get in each other's way."}]
plan = None
for k in range(6):
    m = ask(ms, PLAN, 7000, 100 * A.seed + k); ms.append(m)
    if not m.get("tool_calls"):
        ms.append({"role": "user", "content": "Call save_plan."}); continue
    for c in m["tool_calls"]:
        try:
            p = args_of(c); r = make({"materials": p["materials"], "items": [p["first"]]})
        except Exception as e:  # noqa: BLE001
            p, r = None, {"ok": False, "errors": [f"cannot read that: {type(e).__name__} {e}"]}
        if r["ok"] and p["groups"]:
            plan = p
        else:
            ST["refused"] += 1
        ms.append({"role": "tool", "tool_call_id": c["id"], "content": "saved" if plan else "Not saved. The first item was refused:\n" + "\n".join(r.get("errors", []))[:2500]})
    if plan:
        break
if not plan:
    raise SystemExit("no plan")
first = plan["first"]
alone = gen3d("make", first["gen"], "-", "--out", str(OUT / "_try.glb"), stdin=json.dumps(first["spec"]))
facts = {k: alone[k] for k in ("box", "inside", "hinge_axis", "places", "sites") if k in alone}
(OUT / "plan.json").write_text(json.dumps(plan, indent=1, ensure_ascii=False), encoding="utf-8")
print(f"plan: {len(plan['groups'])} groups: {', '.join(g['name'] for g in plan['groups'])}\n  {plan['idea'][:600]}", flush=True)

GROUPS, ORDER, log = {}, [], []                                       # items per group, in the order in which the groups were finished
TAG = {gi: re.sub(r"\W+", "_", g["name"].lower()).strip("_")[:24] for gi, g in enumerate(plan["groups"])}
JUDGE = ("These pictures are in plain studio light, so judge shape, place and detail, not mood. Look for: parts that stick out or stand apart for no reason, tubes or cables that start or end nowhere, "
         "things hidden behind others or too small to see, big empty or plain faces, crowded spots, things that do not look like what they should be.")


def scene_of(groups):
    return [first] + [x for gi in ORDER for x in groups.get(gi, [])] + [x for gi, g in groups.items() if gi not in ORDER for x in g]


def build(items, out=None):
    return make({"materials": plan["materials"], "items": items}, out)


def own_names(items, tag):
    """Two workers may pick the same name: every name starts with its group."""
    new = {x["name"]: f"{tag}_{x['name']}" for x in items if not x["name"].startswith(tag)}

    def fix(k):
        h, _, t = k.partition("."); return new.get(h, h) + ("." + t if t else "")
    for x in items:
        x["name"] = new.get(x["name"], x["name"])
        for key in ("to", "snap", "on"):
            if isinstance(x.get(key), str): x[key] = fix(x[key])
        if isinstance(x.get("mount"), dict) and isinstance(x["mount"].get("to"), str): x["mount"]["to"] = fix(x["mount"]["to"])
        for q in (x["spec"].get("points") or []) if isinstance(x.get("spec"), dict) else []:
            for key in ("to", "into", "on", "port"):
                if isinstance(q, dict) and isinstance(q.get(key), str): q[key] = fix(q[key])
    return items


def work(gi, fault=None):
    """Make group gi, or mend it when a fault is given. Returns its items; the caller's copy is only changed at the end."""
    g, tag = plan["groups"][gi], TAG[gi]
    with LOCK:
        groups = {k: list(v) for k, v in GROUPS.items()}              # what is there when this worker starts
    old = groups.pop(gi, None)
    have = build(scene_of(groups))
    if not have["ok"]:                                                # others stand on this group: then show everything
        have = build(scene_of({**groups, gi: old}))
    txt = (f"STEP: {'mend' if fault else 'make'} the group \"{g['name']}\" and nothing else.\n{g['what']}\n\nThe idea of the whole: {plan['idea']}\nAll groups: " + "; ".join(f"{x['name']}" for x in plan["groups"]) +
           (f"\nBeing made by someone else right now or later, so leave room: " + "; ".join(f"{x['name']}: {x['what'][:260]}" for x in plan["groups"][gi + 1:gi + A.workers]) if A.workers > 1 and not fault else "") +
           f"\nMaterials you can use: {json.dumps(plan['materials'])}\nThe main item \"{first['name']}\" ({first['gen']}): {json.dumps(first['spec'])}; measured: {json.dumps(facts)}\nAlready there (name: lowest to highest corner, mm):\n" +
           "\n".join(f"{r['name']}: {r['box'][0]} to {r['box'][1]}" for r in have["items"]) +
           "\nSites you can build on (width x height, mm): " + ", ".join(f"{k} {v[0]:.0f}x{v[1]:.0f}" for k, v in sorted(have["sites"].items()) if (v[0] * v[1] > 300 and not re.search(r"[0-9]+\.", k)) or re.search(r"\.(plus|minus|socket\d+)$", k))
           + "\nCells of the bigger sites, free and taken:\n" + "\n".join(have.get("slots", [])[:60]))
    if fault:
        txt += (f"\n\nThe group as it is now: {json.dumps(old)}\n\nA critic looked at the whole and said about this group: {fault}\nMend that and keep what is good. Call add_items with ALL items of the group as it should be, changed and unchanged ones.")
    else:
        txt += (f"\n\nCall add_items with all items of this group; be generous with detail, {HOW_MANY}. Start names with \"{tag}_\". You get {A.replies} replies; each call replaces the group. "
                + ("After a call you see pictures of it. " if A.look else "") + "When it looks right, answer with one sentence.")
    ms, best, tried, looks, k = base + [{"role": "user", "content": txt}], None, None, 0, 0
    if fault and A.look:
        now = see(OUT / "now.glb", f"fix_{gi}_before", tag)
        ms[-1]["content"] = [{"type": "text", "text": txt + "\nIt looks like this now, " + ", ".join(v for v, _ in now) + ":"}] + [p for _, p in now]
    for k in range(A.replies):
        m = ask(ms, ADD, 5000, 100 * A.seed + 10 * (gi + 1) + k + (500 if fault else 0)); ms.append(m)
        if not m.get("tool_calls"):
            if best is not None:
                break
            ms.append({"role": "user", "content": "Call add_items."}); continue
        good = None
        for c in m["tool_calls"]:
            try:
                new = own_names(args_of(c)["items"], tag)
                tried = new
                glb = OUT / f"_try{threading.get_ident()}.glb"
                r = build(scene_of({**groups, gi: new}), glb)
            except Exception as e:  # noqa: BLE001
                new, r = None, {"ok": False, "errors": [f"cannot read that: {type(e).__name__} {e}"]}
            if r["ok"]:
                t, best, good = look(r, [i["name"] for i in new]), new, glb
            else:
                ST["refused"] += 1
                t = "Refused, nothing was changed:\n" + "\n".join(r["errors"])[:2500]
            ms.append({"role": "tool", "tool_call_id": c["id"], "content": t[:6000]})
        if good and looks < 2 and k < A.replies - 1:
            looks += 1
            pics = see(good, f"{'fix' if fault else 'make'}_{gi}_{looks}", tag)
            if pics:
                ms.append({"role": "user", "content": [{"type": "text", "text": "This is what is there now, seen from " + ", ".join("close by, with your group in the middle" if v == "close" else v for v, _ in pics) + f". {JUDGE}\n"
                           "If your group has such a fault, or could clearly be richer or better placed, call add_items again with the whole group. If it is good, answer with one sentence."}] + [p for _, p in pics]})
    dropped = 0
    if best is None and tried and not fault:                          # keep what holds, one item at a time
        best = []
        for x in tried:
            try:
                if build(scene_of({**groups, gi: best + [x]}))["ok"]: best.append(x)
            except Exception:  # noqa: BLE001
                pass
        dropped = len(tried) - len(best)
    (OUT / f"talk_{'fix' if fault else 'make'}_{gi}_{tag}.json").write_text(json.dumps([{**m, "content": [p if p["type"] == "text" else "(picture)" for p in m["content"]]} if isinstance(m.get("content"), list) else m for m in ms[2:]], indent=1, ensure_ascii=False), encoding="utf-8")
    with LOCK:
        if best is not None:
            before = GROUPS.get(gi)
            GROUPS[gi] = best
            if gi not in ORDER: ORDER.append(gi)
            if not build(scene_of(GROUPS))["ok"]:                     # the other worker took the same room meanwhile
                if fault:
                    GROUPS[gi], best = before, None
                else:
                    GROUPS[gi] = []
                    for x in best:
                        if build(scene_of({**GROUPS, gi: GROUPS[gi] + [x]}))["ok"]: GROUPS[gi].append(x)
                    dropped += len(best) - len(GROUPS[gi])
        n = len(list(OUT.glob("stage_*.glb"))) + 1
        build(scene_of(GROUPS), OUT / f"stage_{n:02d}.glb")           # a model after every group, to watch it grow
    log.append({"group": g["name"], "fix": bool(fault), "items": len(GROUPS.get(gi, [])), "replies": k + 1, "dropped": dropped})
    print(f"  {'mended ' if fault else ''}{g['name']}: {'not changed' if best is None else str(len(GROUPS.get(gi, []))) + ' items'}, {k + 1} replies, dropped {dropped}, {(time.time() - T0) / 60:.1f} min", flush=True)


REVIEW = {"type": "function", "function": {"name": "save_review", "description": "Save the faults to mend, worst first.", "parameters": {"type": "object", "required": ["faults"], "properties": {"faults": {"type": "array", "maxItems": 4, "items": {
    "type": "object", "required": ["group", "what"], "properties": {"group": {"type": "string", "enum": [g["name"] for g in plan["groups"]]}, "what": {"type": "string", "description": "what is wrong, where, and what it should be instead"}}}}}}}}
PICK = {"type": "function", "function": {"name": "pick", "description": "Say which is better.", "parameters": {"type": "object", "required": ["better", "why"], "properties": {"better": {"type": "string", "enum": ["A", "B"]}, "why": {"type": "string"}}}}}


def call_once(text, pics, tool, seed):
    ms = base + [{"role": "user", "content": [{"type": "text", "text": text}] + pics}]
    for k in range(3):
        m = ask(ms, tool, 4000, seed + k)
        try:
            return args_of(m["tool_calls"][0])
        except Exception:  # noqa: BLE001
            ms += [m, {"role": "user", "content": f"Call {tool['function']['name']}."}]
    return None


with ThreadPoolExecutor(A.workers) as ex:
    list(ex.map(work, range(len(plan["groups"]))))
build(scene_of(GROUPS), OUT / "now.glb")
for rnd in range(1, A.rounds + 1 if A.look else 1):
    was, pics = {k: list(v) for k, v in GROUPS.items()}, see(OUT / "now.glb", f"round{rnd}_before")
    rep = call_once("STEP: you are the critic. You did not build this. The pictures show it from " + ", ".join(v for v, _ in pics) + f". {JUDGE}\nCompare it with the brief and with the plan:\n" +
                    "\n".join(f"- {g['name']}: {g['what']}" + ("" if GROUPS.get(gi) else " (NOTHING OF THIS WAS BUILT)") for gi, g in enumerate(plan["groups"])) +
                    "\nCall save_review with at most 4 faults that matter most to a customer, each for a different group, with where it is and what it should be instead.", [p for _, p in pics], REVIEW, 7000 * A.seed + 10 * rnd)
    todo = {}
    for f in (rep or {}).get("faults", []):
        gi = next((i for i, g in enumerate(plan["groups"]) if g["name"] == f.get("group")), None)
        if gi is not None: todo[gi] = (todo[gi] + " " if gi in todo else "") + f["what"]
    print(f"critic, round {rnd}: " + (" | ".join(f"{plan['groups'][gi]['name']}: {w}" for gi, w in todo.items()) or "nothing to mend"), flush=True)
    if not todo:
        break
    with ThreadPoolExecutor(A.workers) as ex:
        list(ex.map(lambda q: work(*q), todo.items()))
    build(scene_of(GROUPS), OUT / "next.glb")
    new = see(OUT / "next.glb", f"round{rnd}_after")
    votes, said = 0, 0
    for v in range(2):                                                # asked twice with the places swapped: a judge likes the first or the last
        flip = v == 1
        a_, b_ = (new, pics) if flip else (pics, new)
        ans = call_once(f"STEP: you are the judge. Two versions of the same design, A first ({len(a_)} pictures) and then B ({len(b_)} pictures). {JUDGE}\nWhich one fits the brief better and is better made? Call pick.",
                        [{"type": "text", "text": "VERSION A"}] + [p for _, p in a_] + [{"type": "text", "text": "VERSION B"}] + [p for _, p in b_], PICK, 8000 * A.seed + 10 * rnd + v) or {}
        if ans.get("better") not in ("A", "B"):                       # no answer is not a vote for the old one
            print("  judge: no answer", flush=True); continue
        said += 1; votes += (ans["better"] == "A") == flip
        print(f"  judge: {'new' if (ans.get('better') == 'A') == flip else 'old'} one is better: {ans.get('why', '')[:300]}", flush=True)
    if said == 2 and votes == 0:                                                    # both times the old one
        GROUPS.clear(); GROUPS.update(was); print(f"  round {rnd} taken back", flush=True)
    else:
        (OUT / "next.glb").replace(OUT / "now.glb")
items = scene_of(GROUPS)

scene = {"materials": plan["materials"], "items": items}
(OUT / "scene.json").write_text(json.dumps(scene, indent=1, ensure_ascii=False), encoding="utf-8")
r = make(scene, OUT / "box.glb")
if A.bake:
    b = subprocess.run([sys.executable, str(Path(__file__).with_name("bake.py")), str(OUT / "scene.json"), str(OUT / "box.glb"), str(OUT / "box_baked.glb"),
                        "--keep", str(OUT / "bake")], capture_output=True, text=True)
    print("bake: " + (b.stdout.strip() or b.stderr.strip()[-1500:]), flush=True)
    if b.returncode == 0 and A.look:
        see(OUT / "box_baked.glb", "baked")
print(f"done: {len(items)} generator calls, {r.get('parts')} solids, {r.get('triangles')} triangles | {ST['replies']} replies, {ST['refused']} refused, {ST['pictures']} pictures seen, {ST['tokens']} tokens "
      f"({100 * ST['thinking'] // max(1, ST['tokens'])} % thinking), {100 * ST['cached'] // max(1, ST['prompt'])} % of the prompt from cache, {(time.time() - T0) / 60:.1f} minutes")
